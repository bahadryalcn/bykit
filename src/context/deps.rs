//! Lightweight, non-failing, scope-respecting local dependency discovery for `bykit context`.
//!
//! Only resolves real local files that exist within the walked scope; never invents
//! relationships and never fails the command on unreadable or non-UTF-8 files.

use crate::files::{display, in_parallel};
use aho_corasick::AhoCorasick;
use regex::Regex;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex},
    time::Instant,
};

const JS_EXTENSIONS: &[&str] = &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];
const C_EXTENSIONS: &[&str] = &["c", "h", "cc", "cpp", "cxx", "hpp", "hh"];
const MAX_DEP_FILE_BYTES: u64 = 512 * 1024;
const DEP_SCAN_BATCH: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Language {
    JavaScript,
    Rust,
    Python,
    Go,
    CStyle,
}

impl Language {
    pub(crate) fn of(path: &Path) -> Option<Self> {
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

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::JavaScript => "js/ts",
            Self::Rust => "rust",
            Self::Python => "python",
            Self::Go => "go",
            Self::CStyle => "c/c++",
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
    let crates = CargoCrates::default();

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
            for dep in resolved_imports_with_crates(lang, &source, &canon, &root, &configs, &crates)
            {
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
            for needle in target_needles_with_crates(&canon, lang, &configs, &crates) {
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
                for dep in
                    resolved_imports_with_crates(lang, source, &canon, &root, &configs, &crates)
                {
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

#[derive(Debug)]
struct CargoCrate {
    crate_name: String,
    bin_names: Vec<String>,
    src_dir: PathBuf,
    lib_file: Option<PathBuf>,
    main_file: Option<PathBuf>,
}

fn read_cargo_crate(manifest: &Path) -> Option<CargoCrate> {
    let source = fs::read_to_string(manifest).ok()?;
    let value: toml::Value = toml::from_str(&source).ok()?;
    let package = value.get("package")?.as_table()?;
    let pkg_name = package.get("name")?.as_str()?.trim();
    if pkg_name.is_empty() {
        return None;
    }
    let lib_table = value.get("lib").and_then(toml::Value::as_table);
    let lib_name = lib_table
        .and_then(|t| t.get("name"))
        .and_then(toml::Value::as_str)
        .unwrap_or(pkg_name);
    let crate_name = lib_name.replace('-', "_");

    let mut bin_names = Vec::new();
    let mut push_bin = |name: &str| {
        if !name.is_empty() {
            let owned = name.to_owned();
            if !bin_names.contains(&owned) {
                bin_names.push(owned);
            }
            let underscored = name.replace('-', "_");
            if !bin_names.contains(&underscored) {
                bin_names.push(underscored);
            }
        }
    };
    push_bin(pkg_name);
    if let Some(bins) = value.get("bin").and_then(toml::Value::as_array) {
        for bin in bins {
            if let Some(name) = bin.get("name").and_then(toml::Value::as_str) {
                push_bin(name);
            }
        }
    }

    let dir = manifest.parent()?;
    let src_dir = dir.join("src");
    let lib_file = lib_table
        .and_then(|t| t.get("path"))
        .and_then(toml::Value::as_str)
        .map(|p| dir.join(p))
        .filter(|p| p.is_file())
        .or_else(|| existing([src_dir.join("lib.rs")]));
    let main_file = existing([src_dir.join("main.rs")]);
    Some(CargoCrate {
        crate_name,
        bin_names,
        src_dir,
        lib_file,
        main_file,
    })
}

#[derive(Default)]
struct CargoCrates(Mutex<HashMap<PathBuf, Option<Arc<CargoCrate>>>>);

impl CargoCrates {
    fn nearest(&self, dir: &Path) -> Option<Arc<CargoCrate>> {
        if let Some(found) = self.0.lock().unwrap().get(dir) {
            return found.clone();
        }
        let manifest = dir.join("Cargo.toml");
        let found = if manifest.is_file() {
            read_cargo_crate(&manifest).map(Arc::new)
        } else {
            dir.parent().and_then(|parent| self.nearest(parent))
        };
        self.0
            .lock()
            .unwrap()
            .insert(dir.to_path_buf(), found.clone());
        found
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
    let is_integration_root = parent
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| matches!(n, "tests" | "examples" | "benches"))
        && parent
            .parent()
            .is_some_and(|p| p.join("Cargo.toml").is_file());
    let module_dir = if matches!(stem.to_str(), Some("lib" | "main" | "mod")) || is_integration_root
    {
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
    cargo_crate: Option<&CargoCrate>,
    out: &mut BTreeSet<PathBuf>,
) {
    let [first, rest @ ..] = path else { return };
    let (mut base, rest, mut resolved) = match *first {
        "crate" => (crate_dir.to_path_buf(), rest, None),
        "self" => (module_dir.to_path_buf(), rest, None),
        "super" => {
            let count = path.iter().take_while(|part| **part == "super").count();
            let Some(parent) = module_dir.ancestors().nth(count) else {
                return;
            };
            let initial = if parent != crate_dir {
                rust_file(parent)
            } else {
                None
            };
            (parent.to_path_buf(), &path[count..], initial)
        }
        other => {
            let Some(crate_info) = cargo_crate.filter(|c| c.crate_name == other) else {
                return;
            };
            (
                crate_info.src_dir.clone(),
                rest,
                crate_info.lib_file.clone(),
            )
        }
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

fn python_file_with_src(root: &Path, name: &str) -> Option<PathBuf> {
    python_file(root, name).or_else(|| {
        let src = root.join("src");
        src.is_dir().then(|| python_file(&src, name)).flatten()
    })
}

fn resolved_imports_with_crates(
    language: Language,
    source: &str,
    file: &Path,
    root: &Path,
    configs: &JsConfigs,
    crates: &CargoCrates,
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
                    let package = base.and_then(|base| {
                        if dots == 0 {
                            python_file_with_src(base, name)
                        } else {
                            python_file(base, name)
                        }
                    });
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
                            let found = if dots == 0 {
                                python_file_with_src(base, &child_name)
                            } else {
                                python_file(base, &child_name)
                            };
                            push_canon(&mut out, found);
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
                        push_canon(&mut out, python_file_with_src(root, name));
                    }
                }
            }
        }
        Language::CStyle => {
            for cap in C_INCLUDE.captures_iter(source) {
                let spec = cap[1].replace('\\', "/");
                let candidate = existing([
                    parent.join(&spec),
                    root.join(&spec),
                    root.join("include").join(&spec),
                ]);
                push_canon(&mut out, candidate);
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
                    let cargo_crate = crates.nearest(parent);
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
                                    resolve_rust_use(
                                        &path,
                                        &crate_dir,
                                        &module_dir,
                                        cargo_crate.as_deref(),
                                        &mut out,
                                    );
                                }
                            }
                            _ => {
                                let is_path_root = *token == "crate"
                                    || *token == "super"
                                    || cargo_crate
                                        .as_deref()
                                        .is_some_and(|c| c.crate_name == *token);
                                if is_path_root
                                    && rest.first() == Some(&"::")
                                    && (index == 0 || tokens[index - 1] != "::")
                                {
                                    let mut segments = vec![*token];
                                    let mut i = 0;
                                    while i + 1 < rest.len() && rest[i] == "::" {
                                        let seg = rest[i + 1];
                                        if seg
                                            .chars()
                                            .next()
                                            .is_some_and(|c| c.is_alphabetic() || c == '_')
                                        {
                                            segments.push(seg);
                                            i += 2;
                                        } else {
                                            break;
                                        }
                                    }
                                    if segments.len() >= 2 {
                                        resolve_rust_use(
                                            &segments,
                                            &crate_dir,
                                            &module_dir,
                                            cargo_crate.as_deref(),
                                            &mut out,
                                        );
                                    }
                                }
                            }
                        }
                    }
                    if let Some(crate_info) = cargo_crate.as_deref() {
                        if let Some(main_file) = &crate_info.main_file {
                            let mentions_bin = crate_info.bin_names.iter().any(|name| {
                                source.contains(&format!("CARGO_BIN_EXE_{name}"))
                                    || source.contains(&format!("cargo_bin_cmd!(\"{name}\")"))
                                    || source.contains(&format!("cargo_bin_cmd!('{name}')"))
                            });
                            if mentions_bin {
                                push_canon(&mut out, Some(main_file.clone()));
                            }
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

fn target_needles_with_crates(
    file: &Path,
    language: Language,
    configs: &JsConfigs,
    crates: &CargoCrates,
) -> Vec<String> {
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
            if let Some(crate_info) = file.parent().and_then(|d| crates.nearest(d)) {
                let in_src = fs::canonicalize(&crate_info.src_dir)
                    .map(|src| file.starts_with(&src))
                    .unwrap_or_else(|_| file.starts_with(&crate_info.src_dir));
                if in_src {
                    needles.push(crate_info.crate_name.clone());
                }
                let is_main = crate_info.main_file.as_ref().is_some_and(|main_file| {
                    fs::canonicalize(main_file)
                        .map(|m| m == file)
                        .unwrap_or_else(|_| main_file == file)
                });
                if is_main {
                    needles.push("CARGO_BIN_EXE_".to_owned());
                    needles.push("cargo_bin_cmd".to_owned());
                }
            }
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

/// A single reverse-dependent file discovered via local import/module edges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReverseDependent {
    pub display: String,
    pub depth: usize,
    pub via: String,
    pub is_test: bool,
}

/// How a related test file was linked to the impacted set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum TestLinkKind {
    /// Linked directly or transitively via import/mod/include/CARGO_BIN_EXE edge.
    Import,
    /// Same Go package (`*_test.go` in the same directory as an affected `.go` file).
    SamePackage,
    /// Conservative filename/stem convention match in the same language family.
    NameMatch,
}

impl TestLinkKind {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Import => "import",
            Self::SamePackage => "same package",
            Self::NameMatch => "name match",
        }
    }
}

/// A test file likely affected by the target(s).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RelatedTest {
    pub display: String,
    pub kind: TestLinkKind,
    pub depth: Option<usize>,
}

/// Result of conservative transitive reverse-dependency discovery.
#[derive(Debug, Default)]
pub(crate) struct ReverseImpact {
    pub direct_imports: Vec<String>,
    pub dependents: Vec<ReverseDependent>,
    pub related_tests: Vec<RelatedTest>,
    pub cycles_detected: usize,
    pub depth_capped: bool,
    pub stopped_early: bool,
    pub skipped_files: usize,
}

fn norm_key(disp: &str) -> &str {
    let stripped = norm_display(disp);
    stripped.strip_prefix("./").unwrap_or(stripped)
}

fn display_rel(canon: &Path, canon_root: &Path) -> String {
    if !canon_root.as_os_str().is_empty() {
        if let Ok(rel) = canon.strip_prefix(canon_root) {
            let text = rel
                .to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/");
            return text.strip_prefix("./").unwrap_or(&text).to_owned();
        }
    }
    let text = display(canon);
    norm_key(&text).to_owned()
}

/// Whether a display path (with `/` separators) looks like a test file.
pub(crate) fn is_test_path(disp: &str) -> bool {
    let norm = norm_key(disp);
    let mut parts = norm.rsplit('/');
    let Some(file_name) = parts.next() else {
        return false;
    };
    for dir in parts {
        let lower = dir.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "tests" | "test" | "__tests__" | "spec" | "specs"
        ) {
            return true;
        }
    }
    let stem = file_name
        .rsplit_once('.')
        .map_or(file_name, |(stem, _)| stem);
    if stem.ends_with("Test") || stem.ends_with("Tests") || stem.ends_with("Spec") {
        return true;
    }
    let lower = stem.to_ascii_lowercase();
    lower.starts_with("test_")
        || lower.starts_with("spec_")
        || lower.ends_with("_test")
        || lower.ends_with("_tests")
        || lower.ends_with("_spec")
        || lower.ends_with(".test")
        || lower.ends_with(".spec")
        || lower.ends_with(".e2e")
        || lower.ends_with(".integration")
}

const GENERIC_STEMS: &[&str] = &[
    "lib",
    "main",
    "mod",
    "index",
    "__init__",
    "app",
    "src",
    "test",
    "tests",
    "spec",
    "specs",
    "utils",
    "util",
    "common",
    "helpers",
    "helper",
    "types",
    "type",
    "config",
    "constants",
    "errors",
    "error",
    "models",
    "model",
    "core",
    "base",
    "shared",
    "internal",
    "pkg",
    "cmd",
    "bin",
    "api",
    "cli",
    "server",
    "client",
    "data",
];

fn is_meaningful_stem(stem: &str) -> bool {
    stem.len() >= 3 && !GENERIC_STEMS.contains(&stem)
}

fn source_module_stem(disp: &str) -> Option<String> {
    let norm = norm_key(disp);
    let (parent, file_name) = norm.rsplit_once('/').map_or(("", norm), |(p, f)| (p, f));
    let raw_stem = file_name
        .rsplit_once('.')
        .map_or(file_name, |(s, _)| s)
        .to_ascii_lowercase();
    let candidate = if matches!(raw_stem.as_str(), "mod" | "index" | "__init__") {
        parent
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
    } else {
        raw_stem
    };
    is_meaningful_stem(&candidate).then_some(candidate)
}

fn test_base_stem(disp: &str) -> Option<String> {
    let norm = norm_key(disp);
    let file_name = norm.rsplit('/').next().unwrap_or(norm);
    let mut stem = file_name
        .rsplit_once('.')
        .map_or(file_name, |(s, _)| s)
        .to_ascii_lowercase();
    loop {
        let before = stem.clone();
        for suffix in [
            ".integration",
            ".e2e",
            ".test",
            ".spec",
            "_integration",
            "_e2e",
            "_tests",
            "_test",
            "_spec",
        ] {
            if let Some(stripped) = stem.strip_suffix(suffix) {
                stem = stripped.to_owned();
            }
        }
        for prefix in ["test_", "spec_"] {
            if let Some(stripped) = stem.strip_prefix(prefix) {
                stem = stripped.to_owned();
            }
        }
        if stem == before {
            break;
        }
    }
    is_meaningful_stem(&stem).then_some(stem)
}

enum CandidateOutcome {
    Match {
        disp: String,
        lang: Language,
        canon: PathBuf,
        via: Vec<String>,
        deps: BTreeSet<PathBuf>,
    },
    Skipped(String),
    None,
}

/// Conservative, cycle-safe, deterministic transitive reverse-dependency discovery.
///
/// Traverses incoming local import/module/include edges up to `max_depth` hops strictly
/// within `scoped_files`, honoring `deadline_at`. Also surfaces same-package Go `*_test.go`
/// files and conservative language-matched test filename matches.
pub(crate) fn reverse_impact(
    targets: &[PathBuf],
    scoped_files: &[(PathBuf, String)],
    root: &Path,
    max_depth: usize,
    deadline_at: Option<Instant>,
) -> ReverseImpact {
    let mut result = ReverseImpact::default();
    if targets.is_empty() {
        return result;
    }

    let canon_root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let scoped_displays: HashMap<&str, &str> = scoped_files
        .iter()
        .map(|(_, d)| (norm_key(d), d.as_str()))
        .collect();

    let configs = JsConfigs::default();
    let crates = CargoCrates::default();

    let mut visited_canons: HashSet<PathBuf> = HashSet::new();
    let mut visited_displays: HashSet<String> = HashSet::new();
    let mut visited_outgoing: HashMap<PathBuf, BTreeSet<PathBuf>> = HashMap::new();
    let mut direct_imports_set: BTreeSet<String> = BTreeSet::new();
    let mut frontier: Vec<(PathBuf, Language, String)> = Vec::new();
    let mut go_pkg_dirs: HashSet<PathBuf> = HashSet::new();
    let mut affected_stems: HashSet<(Language, String)> = HashSet::new();

    for target in targets {
        if deadline_at.is_some_and(|limit| Instant::now() >= limit) {
            result.stopped_early = true;
            break;
        }
        let Some(lang) = Language::of(target) else {
            continue;
        };
        let Ok(canon) = fs::canonicalize(target) else {
            result.skipped_files += 1;
            continue;
        };
        if !visited_canons.insert(canon.clone()) {
            continue;
        }
        let rel = display_rel(&canon, &canon_root);
        let target_disp = scoped_displays
            .get(norm_key(&rel))
            .copied()
            .map(str::to_owned)
            .unwrap_or(rel);
        visited_displays.insert(norm_key(&target_disp).to_owned());

        if lang == Language::Go && !target_disp.ends_with("_test.go") {
            if let Some(parent) = canon.parent() {
                go_pkg_dirs.insert(parent.to_path_buf());
            }
        }
        if !is_test_path(&target_disp) {
            if let Some(stem) = source_module_stem(&target_disp) {
                affected_stems.insert((lang, stem));
            }
        }

        if let Some(source) = read_small_utf8(&canon) {
            let deps =
                resolved_imports_with_crates(lang, &source, &canon, &canon_root, &configs, &crates);
            for dep in &deps {
                if dep == &canon {
                    continue;
                }
                let dep_rel = display_rel(dep, &canon_root);
                if let Some(&scoped) = scoped_displays.get(norm_key(&dep_rel)) {
                    direct_imports_set.insert(scoped.to_owned());
                } else if !canon_root.as_os_str().is_empty() && dep.starts_with(&canon_root) {
                    direct_imports_set.insert(dep_rel);
                }
            }
            visited_outgoing.insert(canon.clone(), deps);
        } else {
            result.skipped_files += 1;
            visited_outgoing.insert(canon.clone(), BTreeSet::new());
        }

        frontier.push((canon, lang, target_disp));
    }

    result.direct_imports = direct_imports_set.into_iter().collect();
    if frontier.is_empty() || result.stopped_early {
        return result;
    }
    frontier.sort_by(|a, b| a.2.cmp(&b.2));

    let mut remaining: Vec<(PathBuf, String, Language)> = scoped_files
        .iter()
        .filter_map(|(path, disp)| {
            let lang = Language::of(path)?;
            if visited_displays.contains(norm_key(disp)) {
                return None;
            }
            Some((path.clone(), disp.clone(), lang))
        })
        .collect();
    remaining.sort_by(|a, b| a.1.cmp(&b.1));

    if max_depth == 0 {
        result.depth_capped = !remaining.is_empty();
        return result;
    }

    let mut bad_displays: HashSet<String> = HashSet::new();

    for current_depth in 0..max_depth {
        if frontier.is_empty() || remaining.is_empty() {
            break;
        }
        if deadline_at.is_some_and(|limit| Instant::now() >= limit) {
            result.stopped_early = true;
            break;
        }

        let frontier_map: HashMap<PathBuf, String> = frontier
            .iter()
            .map(|(canon, _, disp)| (canon.clone(), disp.clone()))
            .collect();
        let mut all_needles: Vec<String> = Vec::new();
        let mut needle_seen: HashSet<String> = HashSet::new();
        for (canon, lang, _) in &frontier {
            for needle in target_needles_with_crates(canon, *lang, &configs, &crates) {
                if needle_seen.insert(needle.to_ascii_lowercase()) {
                    all_needles.push(needle);
                }
            }
        }
        if all_needles.is_empty() {
            break;
        }
        let Ok(finder) = AhoCorasick::builder()
            .ascii_case_insensitive(true)
            .build(&all_needles)
        else {
            break;
        };

        let mut next_candidates: BTreeMap<
            PathBuf,
            (String, Language, BTreeSet<String>, BTreeSet<PathBuf>),
        > = BTreeMap::new();

        for chunk in remaining.chunks(DEP_SCAN_BATCH) {
            if deadline_at.is_some_and(|limit| Instant::now() >= limit) {
                result.stopped_early = true;
                break;
            }
            let batch = chunk.to_vec();
            let outcomes = in_parallel(batch, |(path, disp, lang)| {
                let Ok(meta) = fs::metadata(&path) else {
                    return CandidateOutcome::Skipped(disp);
                };
                if !meta.is_file() || meta.len() > MAX_DEP_FILE_BYTES {
                    return CandidateOutcome::Skipped(disp);
                }
                let Ok(bytes) = fs::read(&path) else {
                    return CandidateOutcome::Skipped(disp);
                };
                if bytes.contains(&0) {
                    return CandidateOutcome::Skipped(disp);
                }
                if !finder.is_match(&bytes) {
                    return CandidateOutcome::None;
                }
                let Ok(source) = std::str::from_utf8(&bytes) else {
                    return CandidateOutcome::Skipped(disp);
                };
                let Ok(canon) = fs::canonicalize(&path) else {
                    return CandidateOutcome::Skipped(disp);
                };
                if visited_canons.contains(&canon) {
                    return CandidateOutcome::None;
                }
                let deps = resolved_imports_with_crates(
                    lang,
                    source,
                    &canon,
                    &canon_root,
                    &configs,
                    &crates,
                );
                let mut via = Vec::new();
                for dep in &deps {
                    if dep == &canon {
                        continue;
                    }
                    if let Some(via_disp) = frontier_map.get(dep) {
                        via.push(via_disp.clone());
                    }
                }
                if via.is_empty() {
                    CandidateOutcome::None
                } else {
                    CandidateOutcome::Match {
                        disp,
                        lang,
                        canon,
                        via,
                        deps,
                    }
                }
            });

            for outcome in outcomes {
                match outcome {
                    CandidateOutcome::Match {
                        disp,
                        lang,
                        canon,
                        via,
                        deps,
                    } => {
                        let entry = next_candidates
                            .entry(canon)
                            .or_insert_with(|| (disp, lang, BTreeSet::new(), deps));
                        for v in via {
                            entry.2.insert(v);
                        }
                    }
                    CandidateOutcome::Skipped(disp) => {
                        if bad_displays.insert(norm_key(&disp).to_owned()) {
                            result.skipped_files += 1;
                        }
                    }
                    CandidateOutcome::None => {}
                }
            }
        }

        if result.stopped_early {
            break;
        }

        let mut next_frontier: Vec<(PathBuf, Language, String)> = Vec::new();
        for (canon, (disp, lang, via_set, deps)) in next_candidates {
            if !visited_canons.insert(canon.clone()) {
                continue;
            }
            if visited_outgoing
                .values()
                .any(|outgoing| outgoing.contains(&canon))
            {
                result.cycles_detected += 1;
            }
            let via = via_set.into_iter().next().unwrap_or_default();
            visited_displays.insert(norm_key(&disp).to_owned());
            visited_outgoing.insert(canon.clone(), deps);

            let is_test = is_test_path(&disp);
            if lang == Language::Go && !disp.ends_with("_test.go") {
                if let Some(parent) = canon.parent() {
                    go_pkg_dirs.insert(parent.to_path_buf());
                }
            }
            if !is_test {
                if let Some(stem) = source_module_stem(&disp) {
                    affected_stems.insert((lang, stem));
                }
            }

            result.dependents.push(ReverseDependent {
                display: disp.clone(),
                depth: current_depth + 1,
                via,
                is_test,
            });
            next_frontier.push((canon, lang, disp));
        }

        remaining.retain(|(_, disp, _)| {
            let key = norm_key(disp);
            !visited_displays.contains(key) && !bad_displays.contains(key)
        });

        next_frontier.sort_by(|a, b| a.2.cmp(&b.2));
        frontier = next_frontier;

        if current_depth + 1 == max_depth && !frontier.is_empty() && !remaining.is_empty() {
            result.depth_capped = true;
        }
    }

    result.dependents.sort_by(|a, b| {
        a.depth
            .cmp(&b.depth)
            .then_with(|| a.display.cmp(&b.display))
    });

    let mut seen_tests: HashSet<String> = HashSet::new();
    for dep in &result.dependents {
        if dep.is_test && seen_tests.insert(norm_key(&dep.display).to_owned()) {
            result.related_tests.push(RelatedTest {
                display: dep.display.clone(),
                kind: TestLinkKind::Import,
                depth: Some(dep.depth),
            });
        }
    }

    if !go_pkg_dirs.is_empty() {
        for (path, disp) in scoped_files {
            if !disp.ends_with("_test.go") || visited_displays.contains(norm_key(disp)) {
                continue;
            }
            if let Ok(canon) = fs::canonicalize(path) {
                if canon
                    .parent()
                    .is_some_and(|parent| go_pkg_dirs.contains(parent))
                    && seen_tests.insert(norm_key(disp).to_owned())
                {
                    result.related_tests.push(RelatedTest {
                        display: disp.clone(),
                        kind: TestLinkKind::SamePackage,
                        depth: Some(1),
                    });
                }
            }
        }
    }

    if !affected_stems.is_empty() {
        for (path, disp) in scoped_files {
            let key = norm_key(disp);
            if visited_displays.contains(key) || seen_tests.contains(key) || !is_test_path(disp) {
                continue;
            }
            let Some(lang) = Language::of(path) else {
                continue;
            };
            if let Some(stem) = test_base_stem(disp) {
                if affected_stems.contains(&(lang, stem)) && seen_tests.insert(key.to_owned()) {
                    result.related_tests.push(RelatedTest {
                        display: disp.clone(),
                        kind: TestLinkKind::NameMatch,
                        depth: None,
                    });
                }
            }
        }
    }

    result
        .related_tests
        .sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.display.cmp(&b.display)));

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn write_file(root: &Path, rel: &str, contents: &str) -> (PathBuf, String) {
        let full = root.join(rel);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(&full, contents).unwrap();
        (full, rel.replace('\\', "/"))
    }

    #[test]
    fn transitive_reverse_impact_is_cycle_safe_and_deterministic() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let a = write_file(
            root,
            "src/a.ts",
            "import { c } from './c';\nexport const a = c;\n",
        );
        let b = write_file(
            root,
            "src/b.ts",
            "import { a } from './a';\nexport const b = a;\n",
        );
        let c = write_file(
            root,
            "src/c.ts",
            "import { b } from './b';\nexport const c = b;\n",
        );
        let t = write_file(root, "tests/c.test.ts", "import { c } from '../src/c';\n");
        let scoped = vec![a.clone(), b, c, t];

        let impact = reverse_impact(std::slice::from_ref(&a.0), &scoped, root, 8, None);
        let deps: Vec<(&str, usize, &str)> = impact
            .dependents
            .iter()
            .map(|d| (d.display.as_str(), d.depth, d.via.as_str()))
            .collect();
        assert_eq!(
            deps,
            vec![
                ("src/b.ts", 1, "src/a.ts"),
                ("src/c.ts", 2, "src/b.ts"),
                ("tests/c.test.ts", 3, "src/c.ts"),
            ]
        );
        assert!(impact.cycles_detected >= 1);
        assert!(!impact.depth_capped);
        assert_eq!(
            impact.related_tests,
            vec![RelatedTest {
                display: "tests/c.test.ts".into(),
                kind: TestLinkKind::Import,
                depth: Some(3),
            }]
        );
    }

    #[test]
    fn rust_crate_name_and_bin_tests_link_reverse_impact() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        write_file(
            root,
            "Cargo.toml",
            "[package]\nname = \"demo-app\"\nversion = \"0.1.0\"\n",
        );
        let lib = write_file(root, "src/lib.rs", "pub mod auth;\n");
        let main = write_file(root, "src/main.rs", "mod auth;\nfn main() {}\n");
        let auth = write_file(root, "src/auth.rs", "pub fn check() -> bool { true }\n");
        let lib_test = write_file(
            root,
            "tests/auth_integration.rs",
            "use demo_app::auth::check;\n",
        );
        let bin_test = write_file(
            root,
            "tests/cli.rs",
            "const BIN: &str = env!(\"CARGO_BIN_EXE_demo-app\");\n",
        );
        let scoped = vec![lib, main, auth.clone(), lib_test, bin_test];

        let impact = reverse_impact(std::slice::from_ref(&auth.0), &scoped, root, 4, None);
        let displays: Vec<&str> = impact
            .dependents
            .iter()
            .map(|d| d.display.as_str())
            .collect();
        assert!(displays.contains(&"src/lib.rs"), "{displays:?}");
        assert!(displays.contains(&"src/main.rs"), "{displays:?}");
        assert!(
            displays.contains(&"tests/auth_integration.rs"),
            "{displays:?}"
        );
        assert!(displays.contains(&"tests/cli.rs"), "{displays:?}");
    }

    #[test]
    fn go_same_package_whitebox_tests_are_linked() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        write_file(root, "go.mod", "module example.org/demo\n");
        let calc = write_file(
            root,
            "pkg/calc.go",
            "package pkg\nfunc Add(a, b int) int { return a + b }\n",
        );
        let test = write_file(root, "pkg/calc_test.go", "package pkg\nfunc TestAdd() {}\n");
        let scoped = vec![calc.clone(), test];

        let impact = reverse_impact(std::slice::from_ref(&calc.0), &scoped, root, 4, None);
        assert_eq!(
            impact.related_tests,
            vec![RelatedTest {
                display: "pkg/calc_test.go".into(),
                kind: TestLinkKind::SamePackage,
                depth: Some(1),
            }]
        );
    }

    #[test]
    fn test_path_and_stem_detection_avoid_false_positives() {
        assert!(is_test_path("tests/auth.rs"));
        assert!(is_test_path("src/auth.test.ts"));
        assert!(is_test_path("src/__tests__/auth.tsx"));
        assert!(is_test_path("pkg/auth_test.go"));
        assert!(is_test_path("tests/test_auth.py"));
        assert!(!is_test_path("src/contest.rs"));
        assert!(!is_test_path("src/latest.ts"));

        assert_eq!(
            source_module_stem("src/auth/mod.rs").as_deref(),
            Some("auth")
        );
        assert_eq!(source_module_stem("src/lib.rs"), None);
        assert_eq!(
            test_base_stem("tests/test_auth.py").as_deref(),
            Some("auth")
        );
        assert_eq!(test_base_stem("src/auth.spec.ts").as_deref(), Some("auth"));
        assert_eq!(test_base_stem("tests/common.rs"), None);
    }
}
