//! Lightweight, non-failing, scope-respecting local dependency discovery for `bykit context`.
//!
//! Only resolves real local files that exist within the walked scope; never invents
//! relationships and never fails the command on unreadable or non-UTF-8 files.

use crate::files::{display, in_parallel};
use aho_corasick::AhoCorasick;
use regex::Regex;
use serde_json::Value;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex},
    time::Instant,
};

const JS_EXTENSIONS: &[&str] = &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];
const C_EXTENSIONS: &[&str] = &["c", "h", "cc", "cpp", "cxx", "hpp", "hh"];
const MAX_DEP_FILE_BYTES: u64 = 512 * 1024;
const DEP_SCAN_BATCH: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Language {
    JavaScript,
    Rust,
    Python,
    Go,
    CStyle,
}

impl Language {
    fn of(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "rs" => Some(Self::Rust),
            "py" => Some(Self::Python),
            "go" => Some(Self::Go),
            ext if JS_EXTENSIONS.contains(&ext) => Some(Self::JavaScript),
            ext if C_EXTENSIONS.contains(&ext) => Some(Self::CStyle),
            _ => None,
        }
    }
}

static CODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)//[^\r\n]*|/\*.*?(?:\*/|\z)|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\\r\n])*'|`(?:\\.|[^`\\])*`|[\p{L}\p{N}_$]+|::|[^\s]"#).unwrap()
});
static PYTHON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?ms)#[^\r\n]*|""".*?(?:"""|\z)|'''.*?(?:'''|\z)|"(?:\\.|[^"\\\r\n])*"|'(?:\\.|[^'\\\r\n])*'|(?:^|;)\s*(?:from[ \t]+([.\w]+)[ \t]+import[ \t]+(\([^)]*\)|[^\r\n;#]+)|import[ \t]+([^\r\n;#]+))"#).unwrap()
});
static C_INCLUDE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?m)^\s*#\s*include\s*"([^"\r\n]+)""#).unwrap());

/// Discovered local dependencies for a single target file (display paths, sorted).
#[derive(Debug, Default, Clone)]
pub struct FileDeps {
    pub imports: Vec<String>,
    pub imported_by: Vec<String>,
}

/// Result of local dependency discovery.
#[derive(Debug, Default)]
pub struct DiscoverResult {
    pub deps: HashMap<PathBuf, FileDeps>,
    pub stopped_early: bool,
}

/// Discover local `imports` and `imported_by` for `targets` strictly within `scoped_files`.
///
/// Honors `deadline_at` and avoids rescanning all scoped files when `scan_stopped_early` is true.
pub fn discover(
    targets: &[PathBuf],
    scoped_files: &[(PathBuf, String)],
    deadline_at: Option<Instant>,
    scan_stopped_early: bool,
) -> DiscoverResult {
    let mut deps: HashMap<PathBuf, FileDeps> = HashMap::new();
    if targets.is_empty() || scoped_files.is_empty() {
        return DiscoverResult {
            deps,
            stopped_early: false,
        };
    }

    // In-memory lookup of normalized display paths in scope (no upfront per-file syscalls).
    let scoped_displays: HashMap<&str, &str> = scoped_files
        .iter()
        .map(|(_, d)| (norm_display(d), d.as_str()))
        .collect();

    let root = std::env::current_dir()
        .and_then(fs::canonicalize)
        .unwrap_or_default();
    let configs = JsConfigs::default();

    // Map canonical target path -> original target PathBuf.
    let mut target_canons: HashMap<PathBuf, PathBuf> = HashMap::new();
    let mut outgoing_map: HashMap<PathBuf, BTreeSet<String>> = HashMap::new();
    let mut incoming_map: HashMap<PathBuf, BTreeSet<String>> = HashMap::new();
    let mut all_needles: Vec<String> = Vec::new();
    let mut needle_seen: HashSet<String> = HashSet::new();
    let mut stopped_early = false;

    for target in targets {
        if deadline_at.is_some_and(|limit| Instant::now() >= limit) {
            stopped_early = true;
            break;
        }
        let Some(lang) = Language::of(target) else {
            continue;
        };
        let Ok(canon) = fs::canonicalize(target) else {
            continue;
        };
        target_canons.insert(canon.clone(), target.clone());
        let mut out_set = BTreeSet::new();
        if let Some(source) = read_small_utf8(&canon) {
            for dep in resolved_imports(lang, &source, &canon, &root, &configs) {
                if dep == canon {
                    continue;
                }
                let disp = display(&dep);
                if let Some(&scoped) = scoped_displays.get(norm_display(&disp)) {
                    out_set.insert(scoped.to_owned());
                }
            }
        }
        outgoing_map.insert(target.clone(), out_set);
        incoming_map.insert(target.clone(), BTreeSet::new());

        if !scan_stopped_early {
            for needle in target_needles(&canon, lang, &configs) {
                if needle_seen.insert(needle.to_ascii_lowercase()) {
                    all_needles.push(needle);
                }
            }
        }
    }

    if target_canons.is_empty() {
        return DiscoverResult {
            deps,
            stopped_early,
        };
    }

    // Batched parallel pass across scoped source files to find `imported_by`, honoring `deadline_at`.
    // Skipped completely when the main scan already stopped early due to the deadline.
    let finder = (!scan_stopped_early && !stopped_early && !all_needles.is_empty())
        .then(|| {
            AhoCorasick::builder()
                .ascii_case_insensitive(true)
                .build(&all_needles)
                .ok()
        })
        .flatten();
    if let Some(finder) = finder {
        let candidates: Vec<(PathBuf, String, Language)> = scoped_files
            .iter()
            .filter_map(|(path, disp)| Some((path.clone(), disp.clone(), Language::of(path)?)))
            .collect();

        for chunk in candidates.chunks(DEP_SCAN_BATCH) {
            if deadline_at.is_some_and(|limit| Instant::now() >= limit) {
                stopped_early = true;
                break;
            }
            let batch = chunk.to_vec();
            let edges: Vec<Vec<(PathBuf, String)>> = in_parallel(batch, |(path, disp, lang)| {
                let Ok(meta) = fs::metadata(&path) else {
                    return Vec::new();
                };
                if !meta.is_file() || meta.len() > MAX_DEP_FILE_BYTES {
                    return Vec::new();
                }
                let Ok(bytes) = fs::read(&path) else {
                    return Vec::new();
                };
                if bytes.contains(&0) || !finder.is_match(&bytes) {
                    return Vec::new();
                }
                let Ok(source) = std::str::from_utf8(&bytes) else {
                    return Vec::new();
                };
                let Ok(canon) = fs::canonicalize(&path) else {
                    return Vec::new();
                };
                let mut hits = Vec::new();
                for dep in resolved_imports(lang, source, &canon, &root, &configs) {
                    if dep == canon {
                        continue;
                    }
                    if let Some(target_orig) = target_canons.get(&dep) {
                        hits.push((target_orig.clone(), disp.clone()));
                    }
                }
                hits
            });

            for list in edges {
                for (target_orig, importer_disp) in list {
                    if let Some(set) = incoming_map.get_mut(&target_orig) {
                        set.insert(importer_disp);
                    }
                }
            }
        }
    }

    for target in targets {
        let imports: Vec<String> = outgoing_map
            .remove(target)
            .map_or_else(Vec::new, |s| s.into_iter().collect());
        let imported_by: Vec<String> = incoming_map
            .remove(target)
            .map_or_else(Vec::new, |s| s.into_iter().collect());
        if !imports.is_empty() || !imported_by.is_empty() {
            deps.insert(
                target.clone(),
                FileDeps {
                    imports,
                    imported_by,
                },
            );
        }
    }
    DiscoverResult {
        deps,
        stopped_early,
    }
}

fn norm_display(disp: &str) -> &str {
    disp.strip_prefix("//?/").unwrap_or(disp)
}

fn read_small_utf8(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_DEP_FILE_BYTES {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    if bytes.contains(&0) {
        return None;
    }
    String::from_utf8(bytes).ok()
}

fn quoted(token: &str) -> Option<&str> {
    let quote = token.chars().next()?;
    matches!(quote, '\'' | '"')
        .then(|| token.strip_prefix(quote)?.strip_suffix(quote))
        .flatten()
}

fn literal(token: &str) -> Option<&str> {
    quoted(token).or_else(|| {
        token
            .strip_prefix('`')?
            .strip_suffix('`')
            .filter(|value| !value.contains("${"))
    })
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
struct JsConfig {
    base_url: Option<PathBuf>,
    paths_base: PathBuf,
    paths: Vec<(String, Vec<String>)>,
}

fn read_jsconfig(file: &Path, depth: usize) -> Option<JsConfig> {
    let source = fs::read_to_string(file).ok()?;
    let value: Value = json5::from_str(source.trim_start_matches('\u{feff}')).ok()?;
    let dir = file.parent()?;
    let mut config = value
        .get("extends")
        .and_then(Value::as_str)
        .filter(|parent| depth < 8 && (parent.starts_with("./") || parent.starts_with("../")))
        .and_then(|parent| {
            let path = dir.join(parent);
            let path = if path.extension().is_some_and(|ext| ext == "json") {
                path
            } else {
                path.with_extension("json")
            };
            read_jsconfig(&path, depth + 1)
        })
        .unwrap_or_default();
    let options = value.get("compilerOptions");
    if let Some(base) = options
        .and_then(|options| options.get("baseUrl"))
        .and_then(Value::as_str)
    {
        config.base_url = Some(dir.join(base));
    }
    if let Some(paths) = options
        .and_then(|options| options.get("paths"))
        .and_then(Value::as_object)
    {
        config.paths_base = config.base_url.clone().unwrap_or_else(|| dir.to_path_buf());
        config.paths = paths
            .iter()
            .map(|(pattern, targets)| {
                let targets = targets
                    .as_array()
                    .map(|targets| {
                        targets
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                (pattern.clone(), targets)
            })
            .collect();
        config
            .paths
            .sort_by_key(|(pattern, _)| std::cmp::Reverse(pattern.find('*').unwrap_or(usize::MAX)));
    } else if config.paths_base.as_os_str().is_empty() {
        config.paths_base = config.base_url.clone().unwrap_or_else(|| dir.to_path_buf());
    }
    Some(config)
}

impl JsConfig {
    fn resolve(&self, spec: &str) -> Option<PathBuf> {
        for (pattern, targets) in &self.paths {
            let star = match pattern.split_once('*') {
                Some((prefix, suffix)) => spec
                    .strip_prefix(prefix)
                    .and_then(|rest| rest.strip_suffix(suffix)),
                None => (spec == pattern).then_some(""),
            };
            let Some(star) = star else { continue };
            return targets
                .iter()
                .find_map(|target| js_file(&self.paths_base.join(target.replacen('*', star, 1))));
        }
        self.base_url
            .as_ref()
            .and_then(|base| js_file(&base.join(spec)))
    }
}

#[derive(Default)]
struct JsConfigs(Mutex<HashMap<PathBuf, Option<Arc<JsConfig>>>>);

impl JsConfigs {
    fn nearest(&self, dir: &Path) -> Option<Arc<JsConfig>> {
        if let Some(found) = self.0.lock().unwrap().get(dir) {
            return found.clone();
        }
        let found = ["tsconfig.json", "jsconfig.json"]
            .iter()
            .map(|name| dir.join(name))
            .find(|path| path.is_file())
            .map(|path| read_jsconfig(&path, 0).map(Arc::new))
            .unwrap_or_else(|| dir.parent().and_then(|parent| self.nearest(parent)));
        self.0
            .lock()
            .unwrap()
            .insert(dir.to_path_buf(), found.clone());
        found
    }
}

fn javascript<'a>(tokens: &[&'a str]) -> Vec<&'a str> {
    let mut imports = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let rest = &tokens[index + 1..];
        let spec = match (*token, rest) {
            ("require", ["(", value, ")", ..]) if index == 0 || tokens[index - 1] != "." => {
                literal(value)
            }
            ("import", [value, ..]) if quoted(value).is_some() => quoted(value),
            ("import", ["(", value, ")" | ",", ..]) if index == 0 || tokens[index - 1] != "." => {
                literal(value)
            }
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

fn resolve_rust_use(
    path: &[&str],
    crate_dir: &Path,
    module_dir: &Path,
    out: &mut BTreeSet<PathBuf>,
) {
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
    if let Some(canon) = resolved.and_then(|p| fs::canonicalize(p).ok()) {
        out.insert(canon);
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

fn go_module(parent: &Path) -> Option<(PathBuf, String)> {
    for dir in parent.ancestors() {
        if let Ok(source) = fs::read_to_string(dir.join("go.mod")) {
            let module = source.lines().find_map(|line| {
                let mut fields = line.split_whitespace();
                (fields.next()? == "module")
                    .then(|| fields.next())
                    .flatten()
            })?;
            return Some((
                dir.to_path_buf(),
                quoted(module).unwrap_or(module).to_owned(),
            ));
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

fn push_canon(out: &mut BTreeSet<PathBuf>, candidate: Option<PathBuf>) {
    if let Some(canon) = candidate.and_then(|p| fs::canonicalize(p).ok()) {
        out.insert(canon);
    }
}

fn resolved_imports(
    language: Language,
    source: &str,
    file: &Path,
    root: &Path,
    configs: &JsConfigs,
) -> BTreeSet<PathBuf> {
    let mut out = BTreeSet::new();
    let parent = file.parent().unwrap_or(root);

    match language {
        Language::Python => {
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
                            push_canon(&mut out, python_file(base, &child_name));
                        }
                    }
                    push_canon(&mut out, package);
                } else if let Some(list) = captures.get(3) {
                    for name in list
                        .as_str()
                        .split(',')
                        .map(python_name)
                        .filter(|name| !name.is_empty())
                    {
                        push_canon(&mut out, python_file(root, name));
                    }
                }
            }
        }
        Language::CStyle => {
            for cap in C_INCLUDE.captures_iter(source) {
                let spec = cap[1].replace('\\', "/");
                let candidate = parent.join(&spec);
                if candidate.is_file() {
                    push_canon(&mut out, Some(candidate));
                }
            }
        }
        Language::JavaScript | Language::Rust | Language::Go => {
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
                            push_canon(&mut out, js_file(&parent.join(path)));
                        } else if let Some(config) = configs.nearest(parent) {
                            push_canon(&mut out, config.resolve(&path));
                        }
                    }
                }
                Language::Rust => {
                    let (crate_dir, module_dir) = rust_module_dir(file, root);
                    for (index, token) in tokens.iter().enumerate() {
                        let rest = &tokens[index + 1..];
                        match (*token, rest) {
                            ("mod", [name, ";", ..]) => {
                                push_canon(&mut out, rust_file(&module_dir.join(name)));
                            }
                            ("use", _) => {
                                let mut paths = Vec::new();
                                let mut declaration = rest
                                    .iter()
                                    .copied()
                                    .take_while(|token| *token != ";")
                                    .peekable();
                                rust_use(&mut declaration, &mut Vec::new(), &mut paths);
                                for path in paths {
                                    resolve_rust_use(&path, &crate_dir, &module_dir, &mut out);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Language::Go => {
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
                                    dir.clone()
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
                            if let Ok(entries) = fs::read_dir(&dir) {
                                for entry in entries.flatten() {
                                    let path = entry.path();
                                    if Language::of(&path) == Some(Language::Go)
                                        && !entry
                                            .file_name()
                                            .to_string_lossy()
                                            .ends_with("_test.go")
                                        && path.is_file()
                                    {
                                        push_canon(&mut out, Some(path));
                                    }
                                }
                            }
                        }
                    }
                }
                Language::Python | Language::CStyle => unreachable!(),
            }
        }
    }
    out
}

fn target_needles(file: &Path, language: Language, configs: &JsConfigs) -> Vec<String> {
    let stem = file
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let dir = file
        .parent()
        .and_then(Path::file_name)
        .map(|s| s.to_string_lossy().into_owned());
    let mut needles = vec![stem.clone()];
    match language {
        Language::JavaScript => {
            if stem == "index" {
                needles.extend(dir);
                needles.extend(["'.", "\".", "`."].map(str::to_owned));
            }
            if let Some(config) = file.parent().and_then(|dir| configs.nearest(dir)) {
                needles.extend(
                    config
                        .paths
                        .iter()
                        .filter(|(pattern, _)| !pattern.contains('*'))
                        .map(|(pattern, _)| pattern.clone()),
                );
            }
        }
        Language::Rust => {
            if matches!(stem.as_str(), "mod" | "lib" | "main") {
                needles.extend(dir);
            }
            needles.push("super".to_owned());
        }
        Language::Python => {
            if stem == "__init__" {
                needles.extend(dir);
                needles.push("import".to_owned());
            }
        }
        Language::Go => {
            needles = dir.into_iter().collect();
            if let Some((_, module)) = file.parent().and_then(go_module) {
                needles.push(module);
            }
            needles.extend(["\"./", "\"../", "`./", "`../"].map(str::to_owned));
        }
        Language::CStyle => {
            if let Some(name) = file.file_name() {
                needles.push(name.to_string_lossy().into_owned());
            }
        }
    }
    needles.retain(|n| !n.is_empty());
    needles
}
