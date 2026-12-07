//! `bykit map`: a compact overview of a repository in one call. File types, project
//! manifests with their entry points and scripts, and a directory tree whose dense parts are
//! folded into counts.
use crate::{
    files::{display, looked_in},
    input,
    paging::Body,
    search, Result,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::{Path, PathBuf},
};

/// Direct files listed by name on a directory line; more are summarized by type.
const LIST_FILES: usize = 8;
/// Direct files listed by name on the root line.
const LIST_ROOT_FILES: usize = 15;
/// Subdirectories shown under one directory; the smaller rest are folded into one line.
const SHOW_DIRS: usize = 12;
/// Manifests summarized; more are counted.
const SHOW_MANIFESTS: usize = 20;
/// Entry points listed; more are counted.
const SHOW_ENTRIES: usize = 15;
/// Names listed per manifest field (scripts, targets, members).
const SHOW_NAMES: usize = 12;
/// File types and languages listed.
const SHOW_TYPES: usize = 8;
/// Larger manifests are not parsed.
const MAX_MANIFEST_BYTES: u64 = 1 << 20;

pub fn map(dir: &Path, depth: usize, sizes: bool) -> Result<Body> {
    let name = match display(dir) {
        name if name.is_empty() => ".".to_owned(),
        name => name,
    };
    match dir.metadata() {
        Err(_) => {
            return Err(input(format!(
                "{name}: path does not exist{}",
                looked_in(dir)
            )))
        }
        Ok(metadata) if !metadata.is_dir() => {
            return Err(input(format!("{name}: not a directory")))
        }
        Ok(_) => {}
    }
    let (found, skipped) = search::walk_and_skip(&[dir.to_path_buf()])?;
    let short = dir.strip_prefix(".").unwrap_or(dir);
    let files: Vec<PathBuf> = found
        .into_iter()
        .map(|path| {
            path.strip_prefix(dir)
                .or_else(|_| path.strip_prefix(short))
                .map(Path::to_path_buf)
                .unwrap_or(path)
        })
        .collect();
    let mut text = if sizes {
        inventory(&name, dir, &files, depth)
    } else {
        summary(&name, dir, &files, depth)
    };
    if let Some(note) = skipped.note() {
        text.push_str(&note);
        text.push('\n');
    }
    Ok(Body {
        text,
        summary: Some(count(files.len(), "file")),
        ..Default::default()
    })
}

/// Show file sizes from metadata, leaving deep paths folded into directory counts.
fn inventory(name: &str, root: &Path, files: &[PathBuf], depth: usize) -> String {
    let mut out = format!("map: {name} · {} (bytes)\n", count(files.len(), "file"));
    let mut folded = BTreeMap::new();
    for path in files {
        if within(path, depth) {
            let shown = slash(path);
            match root.join(path).metadata() {
                Ok(file) => out.push_str(&format!("{shown}\t{} B\n", file.len())),
                Err(_) => out.push_str(&format!("{shown}\tsize unavailable\n")),
            }
        } else {
            let parent: PathBuf = path.components().take(depth.saturating_add(1)).collect();
            *folded.entry(parent).or_insert(0) += 1;
        }
    }
    for (dir, total) in folded {
        out.push_str(&format!("{}/\t{}\n", slash(&dir), count(total, "file")));
    }
    out
}

/// The whole overview for `files`, relative to `root`.
fn summary(name: &str, root: &Path, files: &[PathBuf], depth: usize) -> String {
    let tree = Dir::build(files);
    let mut out = format!(
        "map: {name} · {}, {}\n",
        count(tree.total, "file"),
        count(tree.dir_count(), "dir")
    );
    if files.is_empty() {
        return out;
    }
    let types = extension_counts(files.iter().map(PathBuf::as_path));
    out.push_str(&format!("types: {}\n", types_line(&types)));
    let languages = languages_line(&types);
    if !languages.is_empty() {
        out.push_str(&format!("languages: {languages}\n"));
    }
    let manifests: Vec<&PathBuf> = files
        .iter()
        .filter(|path| within(path, depth) && manifest_kind(path).is_some())
        .collect();
    if !manifests.is_empty() {
        out.push_str("manifests:\n");
        for path in manifests.iter().take(SHOW_MANIFESTS) {
            out.push_str(&format!(
                "  {}\n",
                describe_manifest(root, path, files).unwrap_or_else(|| slash(path))
            ));
        }
        if manifests.len() > SHOW_MANIFESTS {
            out.push_str(&format!("  … +{} more\n", manifests.len() - SHOW_MANIFESTS));
        }
    }
    let entries: Vec<String> = files
        .iter()
        .filter(|path| within(path, depth) && is_entry(path))
        .map(|path| slash(path))
        .collect();
    if !entries.is_empty() {
        let mut line = entries
            .iter()
            .take(SHOW_ENTRIES)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        if entries.len() > SHOW_ENTRIES {
            line.push_str(&format!(", +{} more", entries.len() - SHOW_ENTRIES));
        }
        out.push_str(&format!("entrypoints: {line}\n"));
    }
    out.push_str(&format!("tree (depth {depth}):\n"));
    tree.render("./", 0, depth, &mut out);
    out
}

/// Whether a file lies at most `depth` directories below the root.
fn within(path: &Path, depth: usize) -> bool {
    path.components().count().saturating_sub(1) <= depth
}

/// `1 file`, `2 files`
fn count(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

fn slash(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// A directory of the walked files.
#[derive(Default)]
struct Dir {
    files: Vec<String>,
    dirs: BTreeMap<String, Dir>,
    /// Files at or below this directory.
    total: usize,
}

impl Dir {
    fn build(files: &[PathBuf]) -> Self {
        let mut root = Dir::default();
        for path in files {
            let parts: Vec<String> = path
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            let Some((file, parents)) = parts.split_last() else {
                continue;
            };
            let mut dir = &mut root;
            dir.total += 1;
            for part in parents {
                dir = dir.dirs.entry(part.clone()).or_default();
                dir.total += 1;
            }
            dir.files.push(file.clone());
        }
        root
    }

    fn dir_count(&self) -> usize {
        self.dirs.values().map(|d| 1 + d.dir_count()).sum()
    }

    fn render(&self, name: &str, level: usize, depth: usize, out: &mut String) {
        let indent = "  ".repeat(level);
        out.push_str(&format!("{indent}{name} {}", count(self.total, "file")));
        if level >= depth {
            match self.dir_count() {
                0 => {}
                n => out.push_str(&format!(", {}", count(n, "dir"))),
            }
            out.push('\n');
            return;
        }
        let limit = if level == 0 {
            LIST_ROOT_FILES
        } else {
            LIST_FILES
        };
        match self.files.len() {
            0 => {}
            n if n <= limit => out.push_str(&format!(": {}", sorted(&self.files).join(", "))),
            n => {
                // Too many to name: only their types, and how many lie directly here.
                let types = top(&extension_counts(self.files.iter().map(Path::new)), 3);
                if self.dirs.is_empty() {
                    out.push_str(&format!(": {types}"));
                } else {
                    out.push_str(&format!("; {n} here: {types}"));
                }
            }
        }
        out.push('\n');
        let mut shown: Vec<(&String, &Dir)> = self.dirs.iter().collect();
        let mut folded = (0, 0);
        if shown.len() > SHOW_DIRS {
            shown.sort_by(|a, b| b.1.total.cmp(&a.1.total).then(a.0.cmp(b.0)));
            for (_, dir) in shown.drain(SHOW_DIRS..) {
                folded.0 += 1;
                folded.1 += dir.total;
            }
            shown.sort_by(|a, b| a.0.cmp(b.0));
        }
        for (child, dir) in shown {
            dir.render(&format!("{child}/"), level + 1, depth, out);
        }
        if folded.0 > 0 {
            out.push_str(&format!(
                "{indent}  … +{}, {}\n",
                count(folded.0, "dir"),
                count(folded.1, "file")
            ));
        }
    }
}

fn sorted(names: &[String]) -> Vec<&str> {
    let mut names: Vec<&str> = names.iter().map(String::as_str).collect();
    names.sort_unstable();
    names
}

/// File counts by lowercase extension (`""` for none), most common first.
fn extension_counts<'a>(paths: impl Iterator<Item = &'a Path>) -> Vec<(String, usize)> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for path in paths {
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        *counts.entry(ext).or_default() += 1;
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    counts
}

fn ext_label(ext: &str) -> String {
    if ext.is_empty() {
        "no ext".into()
    } else {
        format!(".{ext}")
    }
}

/// `.rs 12, .md 3, +2 other`
fn top(counts: &[(String, usize)], n: usize) -> String {
    let mut parts: Vec<String> = counts
        .iter()
        .take(n)
        .map(|(ext, count)| format!("{} {count}", ext_label(ext)))
        .collect();
    let rest: usize = counts.iter().skip(n).map(|(_, count)| count).sum();
    if rest > 0 {
        parts.push(format!("{rest} other"));
    }
    parts.join(", ")
}

fn types_line(counts: &[(String, usize)]) -> String {
    let mut parts: Vec<String> = counts
        .iter()
        .take(SHOW_TYPES)
        .map(|(ext, count)| format!("{} {count}", ext_label(ext)))
        .collect();
    let rest: usize = counts.iter().skip(SHOW_TYPES).map(|(_, c)| c).sum();
    if rest > 0 {
        parts.push(format!("{rest} other"));
    }
    parts.join(" · ")
}

fn language(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "rs" => "Rust",
        "ts" | "tsx" | "mts" | "cts" => "TypeScript",
        "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
        "py" | "pyi" => "Python",
        "go" => "Go",
        "java" => "Java",
        "kt" | "kts" => "Kotlin",
        "swift" => "Swift",
        "c" | "h" => "C",
        "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" => "C++",
        "cs" => "C#",
        "rb" => "Ruby",
        "php" => "PHP",
        "dart" => "Dart",
        "scala" => "Scala",
        "lua" => "Lua",
        "zig" => "Zig",
        "ex" | "exs" => "Elixir",
        "erl" => "Erlang",
        "hs" => "Haskell",
        "ml" | "mli" => "OCaml",
        "jl" => "Julia",
        "r" => "R",
        "sh" | "bash" | "zsh" => "Shell",
        "ps1" | "psm1" => "PowerShell",
        "html" | "htm" => "HTML",
        "css" | "scss" | "sass" | "less" => "CSS",
        "vue" => "Vue",
        "svelte" => "Svelte",
        "sql" => "SQL",
        "md" | "mdx" => "Markdown",
        _ => return None,
    })
}

fn languages_line(counts: &[(String, usize)]) -> String {
    let mut languages: BTreeMap<&str, usize> = BTreeMap::new();
    for (ext, count) in counts {
        if let Some(name) = language(ext) {
            *languages.entry(name).or_default() += count;
        }
    }
    let mut languages: Vec<_> = languages.into_iter().collect();
    languages.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    languages
        .iter()
        .take(SHOW_TYPES)
        .map(|(name, count)| format!("{name} {count}"))
        .collect::<Vec<_>>()
        .join(" · ")
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Manifest {
    Cargo,
    Package,
    Pyproject,
    GoMod,
    Make,
    /// Only its presence is reported.
    Other,
}

fn manifest_kind(path: &Path) -> Option<Manifest> {
    let name = path.file_name()?.to_str()?;
    Some(match name {
        "Cargo.toml" => Manifest::Cargo,
        "package.json" => Manifest::Package,
        "pyproject.toml" => Manifest::Pyproject,
        "go.mod" => Manifest::GoMod,
        "Makefile" | "makefile" | "GNUmakefile" => Manifest::Make,
        "requirements.txt"
        | "setup.py"
        | "setup.cfg"
        | "Pipfile"
        | "Dockerfile"
        | "docker-compose.yml"
        | "docker-compose.yaml"
        | "compose.yml"
        | "compose.yaml"
        | "pom.xml"
        | "build.gradle"
        | "build.gradle.kts"
        | "Gemfile"
        | "composer.json"
        | "deno.json"
        | "deno.jsonc"
        | "justfile"
        | "CMakeLists.txt"
        | "pubspec.yaml"
        | "mix.exs" => Manifest::Other,
        _ => return None,
    })
}

fn read_manifest(path: &Path) -> Option<String> {
    let metadata = fs::metadata(path).ok()?;
    if metadata.len() > MAX_MANIFEST_BYTES {
        return None;
    }
    fs::read_to_string(path).ok()
}

/// One line for the manifest at `path` (relative to `root`).
fn describe_manifest(root: &Path, path: &Path, files: &[PathBuf]) -> Option<String> {
    let kind = manifest_kind(path)?;
    let shown = slash(path);
    if kind == Manifest::Other {
        return Some(shown);
    }
    let text = read_manifest(&root.join(path));
    let detail = text.and_then(|text| match kind {
        Manifest::Cargo => cargo(&text, path.parent().unwrap_or(Path::new("")), files),
        Manifest::Package => package_json(&text),
        Manifest::Pyproject => pyproject(&text),
        Manifest::GoMod => go_mod(&text),
        Manifest::Make => make_targets(&text),
        Manifest::Other => None,
    });
    Some(match detail {
        Some(detail) if !detail.is_empty() => format!("{shown}: {detail}"),
        Some(_) => shown,
        None => format!("{shown}: (unreadable)"),
    })
}

fn names<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    let mut text = names
        .iter()
        .take(SHOW_NAMES)
        .copied()
        .collect::<Vec<_>>()
        .join(", ");
    if names.len() > SHOW_NAMES {
        text.push_str(&format!(", +{}", names.len() - SHOW_NAMES));
    }
    text
}

fn str_at<'a>(value: &'a toml::Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .try_fold(value, |value, key| value.get(key))?
        .as_str()
}

fn cargo(text: &str, dir: &Path, files: &[PathBuf]) -> Option<String> {
    let value: toml::Value = toml::from_str(text).ok()?;
    let has = |relative: &str| files.iter().any(|f| f.as_path() == dir.join(relative));
    let mut parts = Vec::new();
    if let Some(name) = str_at(&value, &["package", "name"]) {
        match str_at(&value, &["package", "version"]) {
            Some(version) => parts.push(format!("{name} {version}")),
            None => parts.push(name.to_owned()),
        }
        let mut bins: BTreeSet<String> = value
            .get("bin")
            .and_then(|b| b.as_array())
            .into_iter()
            .flatten()
            .filter_map(|bin| bin.get("name").and_then(|n| n.as_str()).map(str::to_owned))
            .collect();
        if has("src/main.rs") {
            bins.insert(name.to_owned());
        }
        let bin_dir = dir.join("src").join("bin");
        for file in files {
            if file.parent() == Some(bin_dir.as_path())
                && file.extension().is_some_and(|e| e == "rs")
            {
                if let Some(stem) = file.file_stem() {
                    bins.insert(stem.to_string_lossy().into_owned());
                }
            }
        }
        if !bins.is_empty() {
            parts.push(format!("bin: {}", names(bins.iter().map(String::as_str))));
        }
        if value.get("lib").is_some() || has("src/lib.rs") {
            parts.push("lib".into());
        }
    }
    if let Some(workspace) = value.get("workspace") {
        let members: Vec<&str> = workspace
            .get("members")
            .and_then(|m| m.as_array())
            .into_iter()
            .flatten()
            .filter_map(|m| m.as_str())
            .collect();
        parts.push(if members.is_empty() {
            "workspace".into()
        } else {
            format!("workspace: {}", names(members.into_iter()))
        });
    }
    Some(parts.join(" · "))
}

fn package_json(text: &str) -> Option<String> {
    let value: serde_json::Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let mut parts = Vec::new();
    if let Some(name) = value.get("name").and_then(|n| n.as_str()) {
        match value.get("version").and_then(|v| v.as_str()) {
            Some(version) => parts.push(format!("{name} {version}")),
            None => parts.push(name.to_owned()),
        }
    }
    if let Some(main) = value.get("main").and_then(|m| m.as_str()) {
        parts.push(format!("main: {main}"));
    }
    match value.get("bin") {
        Some(serde_json::Value::String(bin)) => parts.push(format!("bin: {bin}")),
        Some(serde_json::Value::Object(bins)) if !bins.is_empty() => {
            parts.push(format!("bin: {}", names(bins.keys().map(String::as_str))));
        }
        _ => {}
    }
    if let Some(scripts) = value.get("scripts").and_then(|s| s.as_object()) {
        if !scripts.is_empty() {
            parts.push(format!(
                "scripts: {}",
                names(scripts.keys().map(String::as_str))
            ));
        }
    }
    let workspaces = value.get("workspaces").and_then(|w| {
        w.as_array()
            .or_else(|| w.get("packages").and_then(|p| p.as_array()))
    });
    if let Some(workspaces) = workspaces {
        parts.push(format!(
            "workspaces: {}",
            names(workspaces.iter().filter_map(|w| w.as_str()))
        ));
    }
    Some(parts.join(" · "))
}

fn pyproject(text: &str) -> Option<String> {
    let value: toml::Value = toml::from_str(text).ok()?;
    let mut parts = Vec::new();
    let project = value
        .get("project")
        .or_else(|| value.get("tool").and_then(|t| t.get("poetry")));
    if let Some(project) = project {
        if let Some(name) = project.get("name").and_then(|n| n.as_str()) {
            match project.get("version").and_then(|v| v.as_str()) {
                Some(version) => parts.push(format!("{name} {version}")),
                None => parts.push(name.to_owned()),
            }
        }
        if let Some(scripts) = project.get("scripts").and_then(|s| s.as_table()) {
            if !scripts.is_empty() {
                parts.push(format!(
                    "scripts: {}",
                    names(scripts.keys().map(String::as_str))
                ));
            }
        }
    }
    if let Some(backend) = str_at(&value, &["build-system", "build-backend"]) {
        parts.push(format!("build: {backend}"));
    }
    Some(parts.join(" · "))
}

fn go_mod(text: &str) -> Option<String> {
    let mut parts = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(module) = line.strip_prefix("module ") {
            parts.push(module.trim().trim_matches('"').to_owned());
        } else if let Some(version) = line.strip_prefix("go ") {
            parts.push(format!("go {}", version.trim()));
        }
    }
    Some(parts.join(" · "))
}

/// The explicit targets of a Makefile, in order: no pattern rules, special targets or
/// variable assignments.
fn make_targets(text: &str) -> Option<String> {
    let mut targets: Vec<&str> = Vec::new();
    for line in text.lines() {
        if line.starts_with(['\t', ' ', '#', '.']) {
            continue;
        }
        let Some(colon) = line.find(':') else {
            continue;
        };
        let (head, rest) = line.split_at(colon);
        if rest.starts_with(":=") || rest.starts_with("::=") || head.contains('=') {
            continue;
        }
        for target in head.split_whitespace() {
            if !target.contains(['%', '$', '(']) && !targets.contains(&target) {
                targets.push(target);
            }
        }
    }
    if targets.is_empty() {
        return Some(String::new());
    }
    Some(format!("targets: {}", names(targets.into_iter())))
}

/// Whether a file is a conventional program entry point.
fn is_entry(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let parent = path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|p| p.to_str())
        .unwrap_or("");
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    match ext {
        "rs" => {
            (parent == "src" && (stem == "main" || stem == "lib"))
                || (parent == "bin" && path.components().count() >= 3)
        }
        "go" => stem == "main",
        "py" => matches!(
            stem,
            "main" | "__main__" | "app" | "manage" | "wsgi" | "asgi"
        ),
        "js" | "ts" | "mjs" | "cjs" | "jsx" | "tsx" | "mts" => {
            matches!(stem, "index" | "main" | "server" | "app" | "cli")
                && !path
                    .components()
                    .any(|c| c.as_os_str() == "node_modules" || c.as_os_str() == "dist")
        }
        "cs" => stem == "Program",
        "java" | "kt" => stem == "Main" || stem == "Application",
        "c" | "cc" | "cpp" | "swift" | "dart" => stem == "main",
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn tree_folds_dense_directories_and_stops_at_depth() {
        let mut list = vec!["README.md".to_owned(), "src/main.rs".to_owned()];
        for i in 0..30 {
            list.push(format!("src/gen/file{i}.rs"));
        }
        list.push("src/a/b/c/deep.rs".into());
        let files: Vec<PathBuf> = list.iter().map(PathBuf::from).collect();
        let tree = Dir::build(&files);
        let mut out = String::new();
        tree.render("./", 0, 2, &mut out);
        assert_eq!(
            out,
            "./ 33 files: README.md\n\
             \x20 src/ 32 files: main.rs\n\
             \x20   a/ 1 file, 2 dirs\n\
             \x20   gen/ 30 files\n"
        );
        let mut out = String::new();
        tree.render("./", 0, 3, &mut out);
        assert!(out.contains("    gen/ 30 files: .rs 30\n"), "{out}");
    }

    #[test]
    fn many_subdirectories_keep_the_largest() {
        let mut list = Vec::new();
        for i in 0..20 {
            for j in 0..=i {
                list.push(format!("pkgs/p{i:02}/f{j}.ts"));
            }
        }
        let files: Vec<PathBuf> = list.iter().map(PathBuf::from).collect();
        let mut out = String::new();
        Dir::build(&files).render("./", 0, 2, &mut out);
        assert!(out.contains("    p19/ 20 files"), "{out}");
        assert!(!out.contains("p00/"), "{out}");
        assert!(out.contains("  … +8 dirs, 36 files\n"), "{out}");
    }

    #[test]
    fn types_and_languages() {
        let files = paths(&["a.rs", "b.rs", "c.ts", "d.tsx", "Makefile", "e.json"]);
        let counts = extension_counts(files.iter().map(PathBuf::as_path));
        assert_eq!(
            types_line(&counts),
            ".rs 2 · no ext 1 · .json 1 · .ts 1 · .tsx 1"
        );
        assert_eq!(languages_line(&counts), "Rust 2 · TypeScript 2");
    }

    #[test]
    fn make_targets_skip_patterns_and_assignments() {
        let text = "CC := gcc\nX = 1\n.PHONY: all test\nall: build\nbuild test: deps\n\t@echo hi\n%.o: %.c\nlint::\n";
        assert_eq!(
            make_targets(text).unwrap(),
            "targets: all, build, test, lint"
        );
    }

    #[test]
    fn manifests_summaries() {
        let cargo_toml = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n[[bin]]\nname = \"tool\"\n[workspace]\nmembers = [\"crates/a\"]\n";
        let files = paths(&[
            "Cargo.toml",
            "src/main.rs",
            "src/lib.rs",
            "src/bin/extra.rs",
        ]);
        assert_eq!(
            cargo(cargo_toml, Path::new(""), &files).unwrap(),
            "demo 0.1.0 · bin: demo, extra, tool · lib · workspace: crates/a"
        );
        let package = r#"{"name":"web","version":"1.0.0","scripts":{"dev":"vite","test":"vitest"},"workspaces":["packages/*"]}"#;
        assert_eq!(
            package_json(package).unwrap(),
            "web 1.0.0 · scripts: dev, test · workspaces: packages/*"
        );
        let py = "[project]\nname = \"pkg\"\n[project.scripts]\npkg = \"pkg:main\"\n[build-system]\nbuild-backend = \"hatchling.build\"\n";
        assert_eq!(
            pyproject(py).unwrap(),
            "pkg · scripts: pkg · build: hatchling.build"
        );
        assert_eq!(
            go_mod("module example.com/x\n\ngo 1.22\n").unwrap(),
            "example.com/x · go 1.22"
        );
        assert!(package_json("{not json").is_none());
    }

    #[test]
    fn entry_points() {
        for yes in [
            "src/main.rs",
            "crates/a/src/lib.rs",
            "src/bin/tool.rs",
            "cmd/x/main.go",
            "app/__main__.py",
            "src/index.ts",
        ] {
            assert!(is_entry(Path::new(yes)), "{yes}");
        }
        for no in [
            "src/map.rs",
            "lib.rs",
            "node_modules/x/index.js",
            "README.md",
        ] {
            assert!(!is_entry(Path::new(no)), "{no}");
        }
    }

    #[test]
    fn depth_limits_manifests_and_entries() {
        assert!(within(Path::new("Cargo.toml"), 0));
        assert!(within(Path::new("a/b/c/package.json"), 3));
        assert!(!within(Path::new("a/b/c/d/package.json"), 3));
    }
}
