//! One-hop static context. Never execute a module or open a path supplied by code.
use crate::read;
use regex::Regex;
use std::{
    path::{Component, Path, PathBuf},
    sync::LazyLock,
};

const CONTEXT_BYTES: usize = 1024;

fn push_row(out: &mut String, row: String) {
    if row.len() <= 320 && out.len() + row.len() <= CONTEXT_BYTES && !out.contains(&row) {
        out.push_str(&row);
    }
}

static BINDING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:import|const|let|var)\s*(?:\{([^}]+)\}|([a-zA-Z_$][\w$]*))").unwrap()
});
static SPEC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?:\bfrom\s*|\brequire\(\s*|(?P<cwd>\breadFileSync\(\s*)|\bpath\.join\(\s*__dirname\s*,\s*)['"](?P<path>[^'"\\:]+)['"]\s*[,);]?\s*$"#).unwrap()
});

// Match only simple static bindings. A dynamic import or ambiguous path provides no context.
fn specifier(line: &str) -> Option<(&str, bool)> {
    let import = line.trim_end_matches([';', ' ', ')']);
    let spec = import
        .split_once(", 'utf8'")
        .or_else(|| import.split_once(", \"utf8\""))
        .map_or(import, |(first, _)| first.trim_end_matches(')'));
    let found = SPEC.captures(spec)?;
    Some((found.name("path")?.as_str(), found.name("cwd").is_some()))
}

fn target<'a>(
    scope: &'a [(PathBuf, String)],
    source: &Path,
    spec: &str,
) -> Option<&'a (PathBuf, String)> {
    if source.is_absolute() || Path::new(spec).is_absolute() {
        return None;
    }
    let mut rel = PathBuf::new();
    for part in source.parent()?.join(spec).components() {
        match part {
            Component::Normal(name) => rel.push(name),
            Component::CurDir => (),
            Component::ParentDir if rel.pop() => (),
            _ => return None,
        }
    }
    let mut matches = scope.iter().filter(|(_, name)| {
        let path = Path::new(name);
        path == rel
            || (rel.extension().is_none()
                && matches!(
                    path.extension().and_then(|v| v.to_str()),
                    Some("js" | "ts" | "cjs" | "mjs")
                )
                && path.parent() == rel.parent()
                && path.file_stem() == rel.file_name())
    });
    let hit = matches.next()?;
    matches.next().is_none().then_some(hit)
}

fn is_script(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|v| v.to_str()),
        Some("js" | "ts" | "jsx" | "tsx" | "mjs" | "cjs")
    )
}

pub(super) fn append(
    out: &mut String,
    scope: &[(PathBuf, String)],
    path: &Path,
    import: &str,
    body: &str,
) {
    if out.len() >= CONTEXT_BYTES || !is_script(path) {
        return;
    }
    let (Some(binding), Some((spec, cwd_relative))) = (BINDING.captures(import), specifier(import))
    else {
        return;
    };
    if !spec.starts_with("./") && !spec.starts_with("../") && !import.contains("readFileSync(") {
        return;
    }
    // A bare file read uses the runtime working directory. Only resolve it
    // when the source is at the scan's working directory. Nested files must
    // anchor the path to __dirname, unlike a module-relative import.
    if cwd_relative && path.parent().is_some_and(|dir| !dir.as_os_str().is_empty()) {
        return;
    }
    let Some((file, name)) = target(scope, path, spec) else {
        return;
    };
    let Ok(meta) = file.symlink_metadata() else {
        return;
    };
    if !meta.is_file() || meta.len() > 64 * 1024 {
        return;
    }
    let Ok(source) = std::fs::read_to_string(file) else {
        return;
    };
    if name.ends_with(".json") {
        let Some(var) = binding.get(2) else { return };
        let Ok(serde_json::Value::Object(data)) = serde_json::from_str(&source) else {
            return;
        };
        // Only directly referenced numeric and boolean settings. Never dump strings or arrays.
        let Some(access) = Regex::new(&format!(
            r"(?:^|[^\w$.]){}\.([\w$]+)",
            regex::escape(var.as_str())
        ))
        .ok() else {
            return;
        };
        for cap in access.captures_iter(body).take(6) {
            let key = &cap[1];
            let Some(value) = data.get(key) else { continue };
            if let Some(map) = value.as_object() {
                if map.is_empty()
                    || map.len() > 16
                    || !map.values().all(|v| v.is_number() || v.is_boolean())
                {
                    continue;
                }
            } else if !value.is_number() && !value.is_boolean() {
                continue;
            }
            push_row(out, format!("  {name} {key} = {value}\n"));
        }
    } else if let Some(names) = binding.get(1) {
        let Some(spans) = read::declaration_spans(&source, file) else {
            return;
        };
        for word in names
            .as_str()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .take(8)
        {
            if !body
                .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '$')
                .any(|s| s == word)
            {
                continue;
            }
            let mut defs = spans.iter().filter(|s| s.depth == 0 && s.name == word);
            let Some(span) = defs.next() else { continue };
            if defs.next().is_some() || span.end - span.first > 8 {
                continue;
            }
            let snippet = source
                .lines()
                .skip(span.first)
                .take(span.end - span.first)
                .map(str::trim)
                .collect::<Vec<_>>()
                .join(" ");
            push_row(out, format!("  {name}:{}  {snippet}\n", span.line + 1));
        }
    }
}

/// The local modules that a whole file imports: the helpers and settings `append` finds for
/// an import, else the module's path.
pub(super) fn file_context(
    out: &mut String,
    scope: &[(PathBuf, String)],
    path: &Path,
    lines: &[&str],
    imports: &[(usize, String)],
) {
    if !is_script(path) {
        return;
    }
    let body = lines
        .iter()
        .enumerate()
        .filter(|(i, _)| imports.iter().all(|(at, _)| at != i))
        .map(|(_, line)| *line)
        .collect::<Vec<_>>()
        .join("\n");
    for (_, import) in imports {
        let before = out.len();
        append(out, scope, path, import, &body);
        if out.len() > before {
            continue;
        }
        let Some((spec, false)) = specifier(import) else {
            continue;
        };
        if !spec.starts_with("./") && !spec.starts_with("../") {
            continue;
        }
        if let Some((_, name)) = target(scope, path, spec) {
            push_row(out, format!("  {name}\n"));
        }
    }
}
