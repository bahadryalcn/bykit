use crate::{failed, files::display, input, paging::Body, Result};
use ignore::WalkBuilder;
use regex::Regex;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
};

const JS_EXTENSIONS: &[&str] = &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

#[derive(Clone, Copy, PartialEq)]
enum Language {
    JavaScript,
    Rust,
    Python,
    Go,
}

impl Language {
    fn of(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?;
        match ext {
            "rs" => Some(Self::Rust),
            "py" => Some(Self::Python),
            "go" => Some(Self::Go),
            ext if JS_EXTENSIONS.contains(&ext) => Some(Self::JavaScript),
            _ => None,
        }
    }
}

// Keep quoted literals intact so text inside them cannot be read as code.
static CODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)//[^\r\n]*|/\*.*?(?:\*/|\z)|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\\r\n])*'|`(?:\\.|[^`\\])*`|[\p{L}\p{N}_$]+|::|[^\s]"#).unwrap()
});
static PYTHON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?ms)#[^\r\n]*|""".*?(?:"""|\z)|'''.*?(?:'''|\z)|"(?:\\.|[^"\\\r\n])*"|'(?:\\.|[^'\\\r\n])*'|(?:^|;)\s*(?:from[ \t]+([.\w]+)[ \t]+import[ \t]+(\([^)]*\)|[^\r\n;#]+)|import[ \t]+([^\r\n;#]+))"#).unwrap()
});

fn quoted(token: &str) -> Option<&str> {
    let quote = token.chars().next()?;
    matches!(quote, '\'' | '"')
        .then(|| token.strip_prefix(quote)?.strip_suffix(quote))
        .flatten()
}

fn javascript<'a>(tokens: &[&'a str]) -> Vec<&'a str> {
    let mut imports = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let rest = &tokens[index + 1..];
        let spec = match (*token, rest) {
            ("require", ["(", value, ")", ..]) if index == 0 || tokens[index - 1] != "." => {
                quoted(value)
            }
            ("import", [value, ..]) if quoted(value).is_some() => quoted(value),
            ("import", ["(" | ".", ..]) => None,
            ("import", _) | ("export", ["{" | "*" | "type", ..]) => rest
                .windows(2)
                .take_while(|pair| !matches!(pair[0], ";" | "import" | "export" | "="))
                .find_map(|pair| (pair[0] == "from").then(|| quoted(pair[1])).flatten()),
            _ => None,
        };
        if let Some(spec) = spec {
            imports.push(spec);
        }
    }
    imports
}

fn existing(candidates: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    candidates.into_iter().find(|path| path.is_file())
}

fn js_file(base: &Path) -> Option<PathBuf> {
    let mut candidates = vec![base.to_path_buf()];
    let mapped: &[&str] = match base.extension().and_then(|ext| ext.to_str()) {
        Some("js") => &["ts", "tsx"],
        Some("jsx") => &["tsx"],
        Some("mjs") => &["mts"],
        Some("cjs") => &["cts"],
        _ => &[],
    };
    candidates.extend(mapped.iter().map(|ext| base.with_extension(ext)));
    candidates.extend(JS_EXTENSIONS.iter().map(|ext| {
        let mut path = base.as_os_str().to_owned();
        path.push(format!(".{ext}"));
        PathBuf::from(path)
    }));
    candidates.extend(
        JS_EXTENSIONS
            .iter()
            .map(|ext| base.join(format!("index.{ext}"))),
    );
    existing(candidates)
}

#[derive(Default)]
struct Edges {
    files: BTreeSet<PathBuf>,
    unresolved: BTreeSet<String>,
}

impl Edges {
    fn add(&mut self, file: Option<PathBuf>, spec: &str, local: bool) {
        if let Some(path) = file.and_then(|path| fs::canonicalize(path).ok()) {
            self.files.insert(path);
        } else if local {
            self.unresolved.insert(spec.replace('\\', "/"));
        }
    }
}

fn rust_file(base: &Path) -> Option<PathBuf> {
    existing([base.with_extension("rs"), base.join("mod.rs")])
}

fn rust_module_dir(file: &Path, root: &Path) -> (PathBuf, PathBuf) {
    let parent = file.parent().unwrap_or(root);
    let crate_dir = parent
        .ancestors()
        .find(|dir| {
            dir.file_name().is_some_and(|name| name == "src")
                || dir.join("lib.rs").is_file()
                || dir.join("main.rs").is_file()
        })
        .unwrap_or(root);
    let stem = file.file_stem().unwrap_or_default();
    let module_dir = if matches!(stem.to_str(), Some("lib" | "main" | "mod")) {
        parent.to_path_buf()
    } else {
        parent.join(stem)
    };
    (crate_dir.to_path_buf(), module_dir)
}

fn rust_use<'a>(
    tokens: &mut std::iter::Peekable<impl Iterator<Item = &'a str>>,
    prefix: &mut Vec<&'a str>,
    paths: &mut Vec<Vec<&'a str>>,
) {
    let length = prefix.len();
    while let Some(token) = tokens.next_if(|token| !matches!(*token, "," | "}")) {
        match token {
            "{" => {
                while tokens.peek().is_some_and(|token| *token != "}") {
                    rust_use(tokens, prefix, paths);
                    if tokens.next_if_eq(&",").is_none() {
                        break;
                    }
                }
                tokens.next_if_eq(&"}");
                prefix.truncate(length);
                return;
            }
            "::" => {}
            "as" => {
                tokens.next();
                break;
            }
            segment => prefix.push(segment),
        }
    }
    if prefix.len() > length {
        paths.push(prefix.clone());
    }
    prefix.truncate(length);
}

fn resolve_rust_use(path: &[&str], crate_dir: &Path, module_dir: &Path, edges: &mut Edges) {
    let [first, rest @ ..] = path else { return };
    let (mut base, rest) = match *first {
        "crate" => (crate_dir.to_path_buf(), rest),
        "self" => (module_dir.to_path_buf(), rest),
        "super" => {
            let count = path.iter().take_while(|part| **part == "super").count();
            let Some(parent) = module_dir.ancestors().nth(count) else {
                return;
            };
            (parent.to_path_buf(), &path[count..])
        }
        _ => return,
    };
    // An item imported from a parent module can be defined in that module's file.
    let mut resolved = if *first == "super" && base != crate_dir {
        rust_file(&base)
    } else {
        None
    };
    for segment in rest
        .iter()
        .take_while(|segment| !matches!(**segment, "*" | "self"))
    {
        base.push(segment);
        if let Some(file) = rust_file(&base) {
            resolved = Some(file);
        } else if !base.is_dir() {
            break;
        }
    }
    let local = rest
        .first()
        .is_some_and(|part| !matches!(*part, "*" | "self"));
    edges.add(resolved, &path.join("::"), local);
}

fn rust(tokens: &[&str], file: &Path, root: &Path, edges: &mut Edges) {
    let (crate_dir, module_dir) = rust_module_dir(file, root);
    for (index, token) in tokens.iter().enumerate() {
        let rest = &tokens[index + 1..];
        match (*token, rest) {
            ("mod", [name, ";", ..]) => edges.add(rust_file(&module_dir.join(name)), name, true),
            ("use", _) => {
                let mut paths = Vec::new();
                let mut declaration = rest
                    .iter()
                    .copied()
                    .take_while(|token| *token != ";")
                    .peekable();
                rust_use(&mut declaration, &mut Vec::new(), &mut paths);
                for path in paths {
                    resolve_rust_use(&path, &crate_dir, &module_dir, edges);
                }
            }
            _ => {}
        }
    }
}

fn python_file(base: &Path, name: &str) -> Option<PathBuf> {
    if name.is_empty() {
        return existing([base.join("__init__.py")]);
    }
    let module = name
        .split('.')
        .filter(|part| !part.is_empty())
        .fold(base.to_path_buf(), |path, part| path.join(part));
    existing([module.join("__init__.py"), module.with_extension("py")])
}

fn python_name(item: &str) -> &str {
    item.split_whitespace().next().unwrap_or_default()
}

fn python(source: &str, parent: &Path, root: &Path, edges: &mut Edges) {
    for captures in PYTHON.captures_iter(source) {
        if let Some(module) = captures.get(1) {
            let spec = module.as_str();
            let name = spec.trim_start_matches('.');
            let dots = spec.len() - name.len();
            let base = if dots == 0 {
                Some(root)
            } else {
                parent.ancestors().nth(dots - 1)
            };
            let package = base.and_then(|base| python_file(base, name));
            if let Some(base) = base {
                let children = captures[2]
                    .trim_matches(['(', ')'])
                    .lines()
                    .map(|line| line.split_once('#').map_or(line, |(code, _)| code))
                    .collect::<Vec<_>>()
                    .join("\n");
                for child in children
                    .split(',')
                    .map(python_name)
                    .filter(|child| !child.is_empty() && *child != "*")
                {
                    let child_name = if name.is_empty() {
                        child.to_owned()
                    } else {
                        format!("{name}.{child}")
                    };
                    if let Some(file) = python_file(base, &child_name) {
                        edges.add(Some(file), "", false);
                    } else if dots > 0 && name.is_empty() && package.is_none() {
                        edges.add(None, &format!("{spec}{child}"), true);
                    }
                }
            }
            edges.add(
                package,
                spec,
                dots > 0 && (!name.is_empty() || base.is_none()),
            );
        } else if let Some(list) = captures.get(3) {
            for name in list
                .as_str()
                .split(',')
                .map(python_name)
                .filter(|name| !name.is_empty())
            {
                edges.add(python_file(root, name), name, false);
            }
        }
    }
}

fn go_module(parent: &Path) -> Option<(&Path, String)> {
    for dir in parent.ancestors() {
        if let Ok(source) = fs::read_to_string(dir.join("go.mod")) {
            let module = source.lines().find_map(|line| {
                let mut fields = line.split_whitespace();
                (fields.next()? == "module")
                    .then(|| fields.next())
                    .flatten()
            })?;
            return Some((dir, quoted(module).unwrap_or(module).to_owned()));
        }
    }
    None
}

fn go_literal(token: &str) -> Option<&str> {
    token
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .or_else(|| token.strip_prefix('`')?.strip_suffix('`'))
}

fn go(tokens: &[&str], parent: &Path, edges: &mut Edges) {
    let module = go_module(parent);
    for (index, token) in tokens.iter().enumerate() {
        if *token != "import" {
            continue;
        }
        let rest = &tokens[index + 1..];
        let specs = match rest {
            ["(", block @ ..] => {
                &block[..block
                    .iter()
                    .position(|token| *token == ")")
                    .unwrap_or(block.len())]
            }
            [value, ..] if go_literal(value).is_some() => &rest[..1],
            [_, value, ..] if go_literal(value).is_some() => &rest[1..2],
            _ => continue,
        };
        for spec in specs.iter().filter_map(|token| go_literal(token)) {
            let dir = if spec.starts_with("./") || spec.starts_with("../") {
                parent.join(spec)
            } else if let Some((dir, name)) = &module {
                if spec == name {
                    dir.to_path_buf()
                } else if let Some(suffix) = spec
                    .strip_prefix(name)
                    .and_then(|suffix| suffix.strip_prefix('/'))
                {
                    dir.join(suffix)
                } else {
                    continue;
                }
            } else {
                continue;
            };
            let mut found = false;
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if Language::of(&path) == Some(Language::Go)
                        && !entry.file_name().to_string_lossy().ends_with("_test.go")
                        && path.is_file()
                    {
                        edges.add(Some(path), spec, true);
                        found = true;
                    }
                }
            }
            if !found {
                edges.add(None, spec, true);
            }
        }
    }
}

fn dependencies(language: Language, source: &str, file: &Path, root: &Path) -> Edges {
    let mut edges = Edges::default();
    let parent = file.parent().unwrap_or(root);
    if language == Language::Python {
        python(source, parent, root, &mut edges);
        return edges;
    }
    let tokens: Vec<_> = CODE
        .find_iter(source)
        .map(|token| token.as_str())
        .filter(|token| !token.starts_with("//") && !token.starts_with("/*"))
        .collect();
    match language {
        Language::JavaScript => {
            for spec in javascript(&tokens) {
                let path = spec.replace('\\', "/");
                if matches!(path.as_str(), "." | "..")
                    || path.starts_with("./")
                    || path.starts_with("../")
                {
                    edges.add(js_file(&parent.join(path)), spec, true);
                }
            }
        }
        Language::Rust => rust(&tokens, file, root, &mut edges),
        Language::Go => go(&tokens, parent, &mut edges),
        Language::Python => unreachable!(),
    }
    edges
}

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|error| failed(format!("{}: {error}", display(path))))
}

fn section(output: &mut Vec<String>, title: &str, paths: BTreeSet<String>) {
    output.push(format!("{title} ({})", paths.len()));
    output.extend(paths.into_iter().map(|path| format!("  {path}")));
}

pub fn run(file: &Path, root: &Path) -> Result<Body> {
    if !file.is_file() {
        return Err(input(format!(
            "{}: expected an existing file",
            display(file)
        )));
    }
    if !root.is_dir() {
        return Err(input(format!(
            "{}: expected an existing directory",
            display(root)
        )));
    }
    let canonicalize = |path: &Path| {
        fs::canonicalize(path).map_err(|error| failed(format!("{}: {error}", display(path))))
    };
    let language = Language::of(file)
        .ok_or_else(|| input(format!("{}: unsupported source type", display(file))))?;
    let file = canonicalize(file)?;
    let root = canonicalize(root)?;
    let mut outgoing = dependencies(language, &read(&file)?, &file, &root);
    outgoing.files.remove(&file);
    let mut incoming = BTreeSet::new();
    for entry in WalkBuilder::new(&root)
        .require_git(false)
        .hidden(false)
        .filter_entry(|entry| entry.file_name() != ".git")
        .build()
    {
        let entry = entry.map_err(|error| failed(error.to_string()))?;
        let path = entry.path();
        if path == file || !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        if let Some(language) = Language::of(path) {
            if dependencies(language, &read(path)?, path, &root)
                .files
                .contains(&file)
            {
                incoming.insert(display(path));
            }
        }
    }
    let mut output = Vec::new();
    section(
        &mut output,
        "imports",
        outgoing.files.iter().map(|path| display(path)).collect(),
    );
    section(&mut output, "imported by", incoming);
    if !outgoing.unresolved.is_empty() {
        section(&mut output, "unresolved", outgoing.unresolved);
    }
    Ok(Body::text(output.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn javascript_reads_declarations_without_matching_comments_or_strings() {
        let source = "
            /* require('./comment') */
            const sample = \"import './fake'\";
            obj.require('./method');
            import {
                item
            } from './item.js';
            export * from './other';
            require('./common');
            import './side-effect';
        ";
        let tokens: Vec<_> = CODE.find_iter(source).map(|token| token.as_str()).collect();
        assert_eq!(
            javascript(&tokens),
            ["./item.js", "./other", "./common", "./side-effect"]
        );
    }

    #[test]
    fn rust_use_expands_groups_and_aliases() {
        let mut tokens = [
            "crate", "::", "{", "a", "::", "{", "A", "as", "B", ",", "C", "}", ",", "b", "}", ";",
        ]
        .into_iter()
        .take_while(|token| *token != ";")
        .peekable();
        let mut paths = Vec::new();
        rust_use(&mut tokens, &mut Vec::new(), &mut paths);
        assert_eq!(
            paths,
            [
                vec!["crate", "a", "A"],
                vec!["crate", "a", "C"],
                vec!["crate", "b"]
            ]
        );
    }
}
