mod fast;
mod js_spans;
pub mod lines;
mod shell_spans;

use crate::{
    failed,
    files::{clip, commit_replacements, display, in_parallel, Document, Replacement},
    input, names,
    paging::Body,
    Result,
};
use fast::{
    char_len, display_path_string, push_display_path, push_formatted_line, push_usize,
    PreparedSearch, WorkerState,
};
use globset::{Glob, GlobBuilder, GlobMatcher, GlobSet, GlobSetBuilder};
use grep_regex::{ErrorKind, RegexMatcherBuilder};
use grep_searcher::{Searcher, Sink, SinkContext, SinkFinish, SinkMatch};
use ignore::{
    overrides::{Override, OverrideBuilder},
    types::TypesBuilder,
    WalkBuilder, WalkState,
};
use regex::RegexBuilder;
use std::{
    borrow::Cow,
    cell::OnceCell,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};

/// What a search left out and why.
#[derive(Default)]
pub struct Skipped {
    /// Files and directories that could not be read.
    paths: BTreeMap<PathBuf, String>,
    /// Broken ignore rules, by file and line. Both are empty (0) for a rule that the error
    /// does not name.
    rules: BTreeMap<(PathBuf, u64), String>,
    /// The resolved directories at or below a search root whose ignore rules are broken.
    dirs: BTreeSet<PathBuf>,
    /// What `grep -r` would have searched, too.
    unlike_grep: Vec<String>,
}

impl Skipped {
    pub fn add_path(&mut self, path: &Path, reason: impl ToString) {
        let path = path.strip_prefix(".").unwrap_or(path);
        self.paths.insert(path.to_path_buf(), reason.to_string());
    }

    /// Adds an error of the walk. `false` when it says anything else than that a path could
    /// not be read or that an ignore rule is broken.
    fn add(&mut self, error: &ignore::Error) -> bool {
        self.add_at(error, Path::new(""), 0)
    }

    fn add_at(&mut self, error: &ignore::Error, path: &Path, line: u64) -> bool {
        match error {
            ignore::Error::Partial(errors) => {
                errors.iter().all(|error| self.add_at(error, path, line))
            }
            ignore::Error::WithDepth { err, .. } => self.add_at(err, path, line),
            ignore::Error::WithPath { path, err } => self.add_at(err, path, line),
            ignore::Error::WithLineNumber { line, err } => self.add_at(err, path, *line),
            ignore::Error::Io(reason) if path != Path::new("") => {
                self.add_path(path, reason);
                true
            }
            ignore::Error::Glob { .. } => {
                // Roots that overlap can name the same file in different ways.
                let dir = path.parent().map(std::fs::canonicalize);
                let file = match (dir, path.file_name()) {
                    (Some(Ok(dir)), Some(name)) => dir.join(name),
                    _ => path.to_path_buf(),
                };
                self.rules.insert((file, line), error.to_string());
                true
            }
            _ => false,
        }
    }

    /// Adds the broken ignore rules in `error`, which the walk gave with the entry of `dir`.
    fn add_rules(&mut self, dir: &Path, error: &ignore::Error) {
        let mut found = Self::default();
        found.add(error);
        if !found.rules.is_empty() {
            self.rules.extend(found.rules);
            // Every path starts with the empty one, so then the rules may apply anywhere.
            let dir = std::fs::canonicalize(dir).unwrap_or_default();
            self.dirs.insert(dir);
        }
    }

    /// Whether a broken rule at or below a search root may apply to the resolved `path`.
    fn may_apply(&self, path: &Path) -> bool {
        self.dirs.iter().any(|dir| path.starts_with(dir))
    }

    /// What was left out, with one example each. `None` when nothing was.
    pub fn note(&self) -> Option<String> {
        let mut notes = Vec::new();
        if let Some((path, reason)) = self.paths.first_key_value() {
            let name = match display(path) {
                name if name.is_empty() => ".".to_owned(),
                name => name,
            };
            notes.push(format!(
                "skipped {} unreadable {}, e.g. {}: {}",
                self.paths.len(),
                if self.paths.len() == 1 {
                    "path"
                } else {
                    "paths"
                },
                clip(&name),
                clip(reason)
            ));
        }
        if let Some(((path, line), reason)) = self.rules.first_key_value() {
            let place = if path == Path::new("") {
                String::new()
            } else {
                format!("{} line {line}: ", clip(&above(path)))
            };
            notes.push(format!(
                "skipped {} broken ignore {}, e.g. {place}{}",
                self.rules.len(),
                if self.rules.len() == 1 {
                    "rule"
                } else {
                    "rules"
                },
                clip(reason)
            ));
        }
        notes.extend(self.unlike_grep.iter().cloned());
        (!notes.is_empty()).then(|| notes.join(" · "))
    }
}

/// `display`, but with `../` for a file in a directory above the current one.
fn above(path: &Path) -> String {
    let cwd = std::env::current_dir()
        .and_then(std::fs::canonicalize)
        .unwrap_or_default();
    let below = path.parent().and_then(|dir| cwd.strip_prefix(dir).ok());
    match (below, path.file_name()) {
        (Some(below), Some(name)) => {
            "../".repeat(below.components().count()) + &name.to_string_lossy()
        }
        _ => display(path),
    }
}

/// The files below `paths`, and the broken ignore rules at or below them. Anything that
/// cannot be listed and a broken rule above a root are errors, so a caller that writes never
/// works on an incomplete list.
fn walk(paths: &[PathBuf]) -> Result<(Vec<PathBuf>, Skipped)> {
    let below = Mutex::new(Skipped::default());
    let files = walk_or_skip(paths, &[], &[], None, Some(&below))?;
    Ok((files, below.into_inner().unwrap()))
}

/// Like `walk`, but goes on without what it cannot read, for a caller that only reports. The
/// result says what was left out.
pub fn walk_and_skip(paths: &[PathBuf]) -> Result<(Vec<PathBuf>, Skipped)> {
    let skipped = Mutex::new(Skipped::default());
    let files = walk_or_skip(paths, &[], &[], Some(&skipped), Some(&skipped))?;
    Ok((files, skipped.into_inner().unwrap()))
}

/// `walk_and_skip` limited to paths that match `globs` (a leading `!` excludes).
pub fn walk_globs_and_skip(paths: &[PathBuf], globs: &[String]) -> Result<(Vec<PathBuf>, Skipped)> {
    let skipped = Mutex::new(Skipped::default());
    let files = walk_or_skip(paths, globs, &[], Some(&skipped), Some(&skipped))?;
    Ok((files, skipped.into_inner().unwrap()))
}

/// A worker merges its results once, avoiding a shared lock per file.
struct WalkResults<'a, T> {
    shared: &'a Mutex<Vec<T>>,
    local: Vec<T>,
}

impl<T> Drop for WalkResults<'_, T> {
    fn drop(&mut self) {
        if !self.local.is_empty() {
            self.shared.lock().unwrap().append(&mut self.local);
        }
    }
}

/// Prepared roots and path filters shared by two-pass walks and single-pass scans.
struct WalkPlan {
    roots: Vec<(PathBuf, bool)>,
    filters: Option<GlobSet>,
    excluded: Option<GlobSet>,
    includes: Option<GlobSet>,
    globbed: bool,
    selected: Option<ignore::types::Types>,
    existing_paths: Vec<PathBuf>,
    scope: Scope,
    /// The globs of a rewritten `rg`, with the meaning they have there.
    overrides: Option<Override>,
    /// For a rewritten `grep -r`: every path that the walk came to, and whether it is a folder.
    seen: Option<Mutex<Vec<(PathBuf, bool)>>>,
}

/// Which files a walk leaves out. By default: what ignore files name, and `.git`.
#[derive(Clone, Copy, Default)]
pub struct Scope {
    /// For a rewritten `grep -r`: name the binary files that match and the paths that were
    /// not searched.
    pub grep: bool,
    /// For a rewritten `rg`: its rules for hidden files, ignore files and globs.
    pub rg: bool,
    /// Read no ignore files.
    pub no_ignore: bool,
}

impl WalkPlan {
    // An index entry usually takes tens of bytes. Use its size only as a scheduling
    // hint at the repository root. Always walk the filesystem, including untracked
    // files. Subdirectories, worktrees and non-Git roots keep the normal limit.
    fn search_workers(&self, scan_contents: bool) -> usize {
        let limit = if scan_contents { 12 } else { 8 };
        let [(root, true)] = self.roots.as_slice() else {
            return limit;
        };
        if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
            return limit;
        }
        let Ok(index) = root.join(".git/index").symlink_metadata() else {
            return limit;
        };
        if !index.is_file() {
            return limit;
        }
        // On Linux and macOS a short walk can finish before the parallel walker
        // has started and woken its workers. Windows benefits from concurrent I/O
        // even for small trees.
        match index.len() {
            1_024..=32_768 if cfg!(windows) => 3,
            1_024..=32_768 => 1,
            2_097_152.. if cfg!(windows) && scan_contents => 16,
            _ => limit,
        }
    }

    fn new(paths: &[PathBuf], globs: &[String], types: &[String]) -> Result<Self> {
        // Globs and the names they are matched against are composed (NFC), so a typed glob also
        // finds a name that is stored decomposed.
        let glob =
            |pattern: &str| Glob::new(&names::composed(pattern)).map_err(|e| input(e.to_string()));
        let mut filters_builder = None;
        let mut excluded_builder = None;
        for pattern in globs {
            if let Some(pattern) = pattern.strip_prefix('!') {
                excluded_builder
                    .get_or_insert_with(GlobSetBuilder::new)
                    .add(glob(pattern)?);
            } else {
                filters_builder
                    .get_or_insert_with(GlobSetBuilder::new)
                    .add(glob(pattern)?);
            }
        }
        let filters = filters_builder
            .map(|b| b.build().map_err(|e| input(e.to_string())))
            .transpose()?;
        let excluded = excluded_builder
            .map(|b| b.build().map_err(|e| input(e.to_string())))
            .transpose()?;
        let mut includes_builder = None;
        let mut roots = Vec::new();
        let mut existing_paths = Vec::new();
        for path in paths {
            match path.metadata() {
                Ok(metadata) => {
                    roots.push((path.clone(), metadata.is_dir()));
                    existing_paths.push(path.clone());
                }
                Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
                    return Err(input(format!("{}: {err}", display(path))).with_reason("io"));
                }
                Err(_) if !is_missing(path) => {
                    includes_builder
                        .get_or_insert_with(GlobSetBuilder::new)
                        .add(glob(&path.to_string_lossy().replace('\\', "/"))?);
                }
                Err(_) => {
                    let place = crate::files::looked_in(path);
                    let name = display(path);
                    let hint = crate::files::elsewhere(path).unwrap_or_else(|| {
                        "; verify the path with bykit find --files in the parent directory".into()
                    });
                    return Err(input(format!("{name}: path does not exist{place}{hint}"))
                        .with_reason("not_found"));
                }
            }
        }
        let includes = includes_builder
            .map(|b| b.build().map_err(|e| input(e.to_string())))
            .transpose()?;
        let globbed = filters.is_some() || excluded.is_some() || includes.is_some();
        if roots.is_empty() || includes.is_some() {
            roots.push((PathBuf::from("."), true));
        }
        // Building default file types parses hundreds of globs; skip it when no `--type` was asked.
        let selected = if types.is_empty() {
            None
        } else {
            let mut type_builder = TypesBuilder::new();
            type_builder.add_defaults();
            let known = type_builder.definitions();
            for wanted in types {
                let name = wanted.trim_start_matches('*').trim_start_matches('.');
                if name != "all" && !known.iter().any(|kind| kind.name() == name) {
                    // `-t rs`: an extension that some type has selects only that extension.
                    let glob = format!("*.{name}");
                    // The type list does not know Astro's files.
                    let listed =
                        name == "astro" || known.iter().any(|kind| kind.globs().contains(&glob));
                    if !listed || type_builder.add(name, &glob).is_err() {
                        return Err(input(format!(
                            "unrecognized file type: {wanted}; -t takes a type or an extension, such as rust or tsx"
                        )));
                    }
                }
                type_builder.select(name);
            }
            Some(type_builder.build().map_err(|e| input(e.to_string()))?)
        };
        Ok(Self {
            roots,
            filters,
            excluded,
            includes,
            globbed,
            selected,
            existing_paths,
            scope: Scope::default(),
            overrides: None,
            seen: None,
        })
    }

    /// The plan of a search, whose scope can change what the globs mean and what is walked.
    fn of(query: &Query, paths: &[PathBuf]) -> Result<Self> {
        let scope = query.scope;
        let mut plan = Self::new(paths, if scope.rg { &[] } else { query.globs }, query.types)?;
        plan.scope = scope;
        plan.seen = scope.grep.then(Mutex::default);
        if scope.rg && !query.globs.is_empty() {
            let mut builder = OverrideBuilder::new(".");
            for glob in query.globs {
                builder.add(glob).map_err(|e| input(e.to_string()))?;
            }
            plan.overrides = Some(builder.build().map_err(|e| input(e.to_string()))?);
        }
        Ok(plan)
    }

    fn builder(&self, root: &Path) -> WalkBuilder {
        let mut builder = WalkBuilder::new(root);
        // Dot directories such as .agents, .github and .claude hold real project files;
        // only the Git directory itself is skipped. .gitignore still applies.
        let scope = self.scope;
        builder
            .require_git(scope.rg)
            .hidden(scope.rg)
            // `grep -r` reads `.git`, too.
            .filter_entry(move |entry| {
                (scope.grep && scope.no_ignore) || entry.file_name() != ".git"
            });
        if scope.rg {
            builder.add_custom_ignore_filename(".rgignore");
        }
        if let Some(overrides) = &self.overrides {
            builder.overrides(overrides.clone());
        }
        if scope.no_ignore {
            builder
                .parents(false)
                .ignore(false)
                .git_ignore(false)
                .git_global(false)
                .git_exclude(false);
        }
        if let Some(selected) = &self.selected {
            builder.types(selected.clone());
        }
        builder
    }

    fn accepts(&self, path: &Path, relative: &Path) -> bool {
        if !self.globbed {
            return true;
        }
        let name = names::composed_path(relative);
        if let Some(excluded) = &self.excluded {
            if excluded.is_match(&name)
                || name
                    .file_name()
                    .is_some_and(|n| excluded.is_match(Path::new(n)))
            {
                return false;
            }
        }
        if let Some(filters) = &self.filters {
            // The globs of `grep --include` are for the name alone.
            if (self.scope.grep || !filters.is_match(&name))
                && !name
                    .file_name()
                    .is_some_and(|n| filters.is_match(Path::new(n)))
            {
                return false;
            }
        }
        if let Some(includes) = &self.includes {
            if !includes.is_match(&name) && !self.existing_paths.iter().any(|p| path.starts_with(p))
            {
                return false;
            }
        }
        true
    }
}

/// Like `walk`, but with `skipped` it goes on after a path it cannot read or a broken ignore
/// rule above a root, and adds it there. A broken rule at or below a root never stops it and
/// is added to `below`. The other rules still apply.
fn walk_or_skip(
    paths: &[PathBuf],
    globs: &[String],
    types: &[String],
    skipped: Option<&Mutex<Skipped>>,
    below: Option<&Mutex<Skipped>>,
) -> Result<Vec<PathBuf>> {
    let plan = WalkPlan::new(paths, globs, types)?;
    walk_plan(&plan, skipped, below, 8)
}

fn walk_plan(
    plan: &WalkPlan,
    skipped: Option<&Mutex<Skipped>>,
    below: Option<&Mutex<Skipped>>,
    workers: usize,
) -> Result<Vec<PathBuf>> {
    let mut paths = collect_walk(plan, skipped, below, workers, || {
        |path: &Path| Ok(Some(path.to_owned()))
    })?;
    paths.sort_unstable();
    paths.dedup();
    Ok(paths)
}

/// Both modes apply the same path filters, ignore rules and error policy. The worker
/// either collects paths for an ordered scan or searches files as they are found.
fn collect_walk<T: Send, F: FnMut(&Path) -> Result<Option<T>> + Send>(
    plan: &WalkPlan,
    skipped: Option<&Mutex<Skipped>>,
    below: Option<&Mutex<Skipped>>,
    limit: usize,
    worker: impl Fn() -> F,
) -> Result<Vec<T>> {
    collect_walk_with_len(plan, skipped, below, limit, || {
        let mut process = worker();
        move |path: &Path, _size_hint: Option<u64>| process(path)
    })
}

fn collect_walk_with_len<T: Send, F: FnMut(&Path, Option<u64>) -> Result<Option<T>> + Send>(
    plan: &WalkPlan,
    skipped: Option<&Mutex<Skipped>>,
    below: Option<&Mutex<Skipped>>,
    limit: usize,
    worker: impl Fn() -> F,
) -> Result<Vec<T>> {
    let found = Mutex::new(Vec::new());
    let error = Mutex::new(None);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(limit)
        .max(1);
    let visit = |entry: std::result::Result<ignore::DirEntry, ignore::Error>, process: &mut F| {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) if skipped.is_some_and(|s| s.lock().unwrap().add(&e)) => return Ok(None),
            Err(e) => return Err(failed(e.to_string())),
        };
        if let (Some(below), Some(e)) = (below, entry.error()) {
            below.lock().unwrap().add_rules(entry.path(), e);
        }
        if let Some(seen) = &plan.seen {
            if let Some(kind) = entry.file_type().filter(|kind| !kind.is_symlink()) {
                let path = entry.path().to_path_buf();
                seen.lock().unwrap().push((path, kind.is_dir()));
            }
        }
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            return Ok(None);
        }
        let path = entry.path();
        let relative = path.strip_prefix(".").unwrap_or(path);
        if plan.accepts(path, relative) {
            #[cfg(windows)]
            let size_hint = entry.metadata().ok().map(|m| m.len());
            #[cfg(not(windows))]
            let size_hint = None;
            process(relative, size_hint)
        } else {
            Ok(None)
        }
    };
    for (root, directory) in &plan.roots {
        if !directory || threads == 1 {
            let mut process = worker();
            let mut local = Vec::new();
            for entry in plan.builder(root).build() {
                if let Some(item) = visit(entry, &mut process)? {
                    local.push(item);
                }
            }
            if !local.is_empty() {
                found.lock().unwrap().append(&mut local);
            }
            continue;
        }
        plan.builder(root)
            .threads(threads)
            .build_parallel()
            .run(|| {
                let mut process = worker();
                let mut results = WalkResults {
                    shared: &found,
                    local: Vec::new(),
                };
                let (visit, error) = (&visit, &error);
                Box::new(move |entry| {
                    match visit(entry, &mut process) {
                        Ok(Some(item)) => results.local.push(item),
                        Ok(None) => {}
                        Err(e) => {
                            *error.lock().unwrap() = Some(e);
                            return WalkState::Quit;
                        }
                    }
                    WalkState::Continue
                })
            });
    }
    if let Some(error) = error.into_inner().unwrap() {
        return Err(error);
    }
    Ok(found.into_inner().unwrap())
}

struct Hit {
    path: PathBuf,
    matches: usize,
    /// Packed shown lines (each terminated with `\n`); empty for `--files` / `--count`.
    shown: String,
    /// A line in binary data matches, too. It counts as one match and is not shown.
    binary: bool,
}

#[derive(Default)]
struct Dir {
    matches: usize,
    files: usize,
    direct_matches: usize,
    direct_files: usize,
    dirs: BTreeMap<String, Dir>,
    /// Only line results can expand a directory into individual files.
    names: BTreeMap<String, usize>,
}

/// One line of the index: a file, a directory, or the files directly in a directory
/// (`dir/*`).
enum Entry<'a> {
    File(String, usize),
    Dir(String, &'a Dir),
    Here(String, &'a Dir),
}

/// The tree of matching files, from `(path, matches)` pairs.
fn tree(hits: &[(String, usize)], lines: bool) -> Dir {
    tree_from(
        hits.iter().map(|(path, matches)| (path.as_str(), *matches)),
        lines,
    )
}

fn tree_from<'a>(hits: impl IntoIterator<Item = (&'a str, usize)>, lines: bool) -> Dir {
    let mut root = Dir::default();
    for (path, matches) in hits {
        let mut dir = &mut root;
        let mut path = path;
        while let Some((part, rest)) = path.split_once('/') {
            dir.matches += matches;
            dir.files += 1;
            dir = dir.dirs.entry(part.to_owned()).or_default();
            path = rest;
        }
        dir.matches += matches;
        dir.files += 1;
        dir.direct_matches += matches;
        dir.direct_files += 1;
        if lines {
            dir.names.insert(path.to_owned(), matches);
        }
    }
    root
}

/// `1 file`, `2 files`; `1 match`, `2 matches`.
pub(crate) fn plural(count: usize, what: &str) -> String {
    let more = if what.ends_with("ch") { "es" } else { "s" };
    format!("{count} {what}{}", if count == 1 { "" } else { more })
}

impl<'a> Entry<'a> {
    /// Matches, or files with `--files`: the expansion opens the biggest entry first.
    fn size(&self, files: bool) -> usize {
        match self {
            Entry::File(_, matches) => *matches,
            Entry::Dir(_, dir) if files => dir.files,
            Entry::Dir(_, dir) => dir.matches,
            Entry::Here(_, dir) => Self::here(dir, files).0,
        }
    }

    /// Matches (or files) and files directly in `dir`.
    fn here(dir: &Dir, files: bool) -> (usize, usize) {
        (
            if files {
                dir.direct_files
            } else {
                dir.direct_matches
            },
            dir.direct_files,
        )
    }

    fn line(&self, files: bool) -> String {
        let (path, size, count) = match self {
            Entry::File(path, matches) => return format!("{path}: {matches}"),
            Entry::Dir(path, dir) => (shown(path).to_owned(), dir.matches, dir.files),
            Entry::Here(path, dir) => {
                let (size, count) = Self::here(dir, files);
                (format!("{}*", shown(path)), size, count)
            }
        };
        let mut line = if files {
            format!("{path}: {}", plural(count, "file"))
        } else {
            format!("{path}: {size} in {}", plural(count, "file"))
        };
        // Left closed, a directory says how far its matches spread.
        if let Entry::Dir(_, dir) = self {
            let dirs = dir.dirs.len();
            if dirs > 1 {
                line.push_str(&format!(", {dirs} subdirectories"));
            }
        }
        line
    }

    /// The entries that replace this one, or `None` when it cannot be opened further. Files
    /// are entries of their own only when the result lists matches (not `--files`/`--count`).
    fn open(&self, lines: bool, room: usize) -> Option<Vec<Entry<'a>>> {
        let (path, dir, only_files) = match self {
            Entry::File(..) => return None,
            Entry::Dir(path, dir) => (path, *dir, false),
            Entry::Here(path, dir) => (path, *dir, true),
        };
        if only_files || dir.dirs.is_empty() {
            // Even an empty name needs ": 1\n". Don't materialize thousands of
            // strings for an expansion that cannot possibly fit the page.
            if dir.names.len() > room / 4 {
                return None;
            }
            return (lines && dir.names.len() > 1).then(|| {
                dir.names
                    .iter()
                    .map(|(name, &matches)| Entry::File(format!("{path}{name}"), matches))
                    .collect()
            });
        }
        if dir.dirs.len() > room / 4 {
            return None;
        }
        let mut opened = Vec::with_capacity(dir.dirs.len() + 1);
        for (name, child) in &dir.dirs {
            opened.push(collapse(format!("{path}{name}/"), child, lines));
        }
        if dir.direct_files > 0 {
            opened.push(Entry::Here(path.clone(), dir));
        }
        (opened.len() > 1).then_some(opened)
    }
}

/// A directory with a single child stands for it: `src/` with only `features/` in it is
/// shown as `src/features/`.
fn collapse(mut path: String, mut dir: &Dir, lines: bool) -> Entry<'_> {
    while dir.direct_files == 0 && dir.dirs.len() == 1 {
        let (name, child) = dir.dirs.first_key_value().expect("one directory");
        path.push_str(name);
        path.push('/');
        dir = child;
    }
    if lines && dir.dirs.is_empty() && dir.names.len() == 1 {
        let (name, &matches) = dir.names.first_key_value().expect("one file");
        path.push_str(name);
        return Entry::File(path, matches);
    }
    Entry::Dir(path, dir)
}

/// A directory's path as shown: `./` for the current directory.
fn shown(path: &str) -> &str {
    if path.is_empty() {
        "./"
    } else {
        path
    }
}

/// `Body::index` of paths and their numbers of matches (or declarations), under the line
/// `head` with the totals. With `files` the entries count files. Files are entries of their
/// own only with `lines`, when the result shows lines of them.
pub(crate) fn index_of(
    counted: &[(String, usize)],
    head: String,
    files: bool,
    lines: bool,
) -> Box<dyn Fn(usize) -> String> {
    let root = tree(counted, lines);
    Box::new(move |room| index(&root, &head, files, lines, room))
}

/// Like `index_of`, but builds the directory tree only if paging actually asks for an index
/// (`--all` and single-page results never call the closure).
fn lazy_index_of(
    counted: Vec<(String, usize)>,
    head: impl Fn() -> String + 'static,
    files: bool,
    lines: bool,
) -> Box<dyn Fn(usize) -> String> {
    let cached = OnceCell::new();
    Box::new(move |room| {
        let (root, head) = cached.get_or_init(|| (tree(&counted, lines), head()));
        index(root, head, files, lines, room)
    })
}

/// The index in at most `room` characters: `head`, where the matches are, and a blank line.
/// It starts with one entry for all files and opens the biggest entry into its directories
/// and files for as long as the lines fit, so every matching file is counted once and the
/// parts with the most matches get the most detail.
fn index(root: &Dir, head: &str, files: bool, lines: bool, room: usize) -> String {
    let cost = |entry: &Entry| entry.line(files).chars().count() + 1;
    // The head with `; where:`, a line break, the entries, and the blank line after them.
    let room = room.saturating_sub(head.chars().count() + 9);
    // Each entry, and whether it may still open.
    let first = collapse(String::new(), root, lines);
    let mut used = cost(&first);
    if used > room {
        return format!("{head}\n");
    }
    let mut entries = vec![(first, true)];
    while let Some(at) = (0..entries.len())
        .filter(|&at| entries[at].1)
        .max_by_key(|&at| (entries[at].0.size(files), std::cmp::Reverse(at)))
    {
        let kept = used - cost(&entries[at].0);
        if let Some(opened) = entries[at].0.open(lines, room - kept) {
            let grown = kept + opened.iter().map(cost).sum::<usize>();
            if grown <= room {
                used = grown;
                entries.splice(at..=at, opened.into_iter().map(|entry| (entry, true)));
                continue;
            }
        }
        entries[at].1 = false;
    }
    let mut text = vec![format!("{head}; where:")];
    text.extend(entries.iter().map(|(entry, _)| entry.line(files)));
    text.push(String::new());
    text.join("\n")
}

pub const LINE_CHARS: usize = 200;

/// A line clipped to `width` characters. A long line (minified code) is shown as a window
/// that starts a little before the match, with `…` and the column where it was cut.
pub fn clip_around(text: &str, start: usize, end: usize, width: usize) -> String {
    if text.len() <= width {
        return text.to_owned();
    }
    if text.is_ascii() {
        let match_column = start.min(text.len());
        if match_column + (end.saturating_sub(match_column)).min(width / 2) <= width {
            return format!("{}…", &text[..width]);
        }
        // Context before the match: a third of the window, so most of it follows the match.
        let from = match_column.saturating_sub(width / 3);
        let end_col = (from + width).min(text.len());
        let more = if from + width < text.len() { "…" } else { "" };
        return format!("(col {}) …{}{more}", from + 1, &text[from..end_col]);
    }
    let total_chars = text.chars().count();
    if total_chars <= width {
        return text.to_owned();
    }
    let start = (0..=start.min(text.len()))
        .rev()
        .find(|&i| text.is_char_boundary(i))
        .unwrap_or(0);
    let match_column = text[..start].chars().count();
    if match_column + (end.saturating_sub(start)).min(width / 2) <= width {
        return format!("{}…", text.chars().take(width).collect::<String>());
    }
    // Context before the match: a third of the window, so most of it follows the match.
    let from = match_column.saturating_sub(width / 3);
    let window: String = text.chars().skip(from).take(width).collect();
    let more = if from + width < total_chars {
        "…"
    } else {
        ""
    };
    format!("(col {}) …{window}{more}", from + 1)
}

const CHUNK: usize = 8;
const BATCH_CHUNKS: usize = 64 / CHUNK;

/// Hands out chunk indices in order. The deadline is consulted only at a batch boundary, so
/// the claimed chunks are always a prefix made of whole batches of 64 files.
#[derive(Default)]
struct Claims(std::sync::Mutex<(usize, bool)>);

impl Claims {
    fn claim(&self, total: usize, expired: impl Fn() -> bool) -> Option<usize> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if state.1 || state.0 >= total {
            return None;
        }
        if state.0 > 0 && state.0.is_multiple_of(BATCH_CHUNKS) && expired() {
            state.1 = true;
            return None;
        }
        state.0 += 1;
        Some(state.0 - 1)
    }

    fn stopped(&self) -> bool {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).1
    }

    /// How many chunks were handed out.
    fn claimed(&self) -> usize {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).0
    }
}

/// What can be next to a place in the text: no character (0), a line break, another
/// character that is not part of a word (`\W`), or one that is (`\w`).
const BREAK: usize = 1;
const OTHER: usize = 2;
const WORD: usize = 3;

/// What a part of a pattern does: for each state before it, the set (as bits) of states that
/// can follow it. A state is a place in the text: `4 * before + after`, where `before` and
/// `after` are what is next to it. `after` is a guess that the next character has to confirm.
type Step = [u16; 16];

const NEVER: Step = [0; 16];

/// A part that takes no character and needs a place that `allowed(before, after)` accepts.
fn place(allowed: impl Fn(usize, usize) -> bool) -> Step {
    std::array::from_fn(|state| u16::from(allowed(state / 4, state % 4)) << state)
}

/// A part that takes nothing and matches everywhere.
fn nothing() -> Step {
    place(|_, _| true)
}

/// A part that takes one character of these `kinds`, such as `1 << WORD`.
fn one(kinds: u8) -> Step {
    std::array::from_fn(|state| {
        let taken = state % 4;
        // What comes after it can be anything.
        u16::from((kinds >> taken) & 1) * (0b1111 << (4 * taken))
    })
}

fn either(a: Step, b: Step) -> Step {
    std::array::from_fn(|state| a[state] | b[state])
}

fn then(a: Step, b: Step) -> Step {
    a.map(|states| {
        (0..16usize)
            .filter(|&state| (states >> state) & 1 == 1)
            .fold(0u16, |all, state| all | b[state])
    })
}

/// `step` once or more often.
fn repeated(step: Step) -> Step {
    let mut all = step;
    loop {
        let more = either(all, then(all, step));
        if more == all {
            return all;
        }
        all = more;
    }
}

/// `step` exactly `count` times.
fn times(step: Step, mut count: u32) -> Step {
    let (mut all, mut power) = (nothing(), step);
    while count > 0 {
        if count % 2 == 1 {
            all = then(all, power);
        }
        power = then(power, power);
        count /= 2;
    }
    all
}

/// Whether the parser refuses `pattern` when it is told that lines end in `\n`. It does so
/// for a `\n` that has to be there, so a part of one character then matches nothing else.
fn refused(pattern: &str) -> bool {
    RegexMatcherBuilder::new()
        .line_terminator(Some(b'\n'))
        .build(pattern)
        .is_err_and(|e| matches!(e.kind(), ErrorKind::NotAllowed(_)))
}

/// Whether `pattern` (a valid one) can match, but only a text with a line break. `^`, `$`,
/// `\A` and `\z` count as line anchors, with or without the `m` flag.
fn needs_line_break(pattern: &str) -> bool {
    let has = |parts: &[&str]| parts.iter().any(|part| pattern.contains(part));
    // Only these can name a line break, and then the parser refuses the whole pattern, too.
    let named = has(&["\n", "[", r"\n", r"\x", r"\u", r"\U", r"\p", r"\P"]);
    let ask = named && refused(pattern);
    // Whether `pattern` can match, and whether some part of it is not in Unicode mode.
    let read = |breaks, words| {
        let mut pattern = Pattern {
            text: pattern,
            at: 0,
            flags: String::new(),
            verbose: false,
            crlf: false,
            bytes: false,
            ask,
            breaks,
            words,
        };
        let can_match = pattern.group().iter().any(|&states| states != 0);
        (can_match, pattern.bytes)
    };
    let (mut within_line, bytes) = read(false, false);
    // Word boundaries can rule out more. That only matters if a part can match a line break,
    // and most patterns have none of these.
    let boundary = has(&[r"\b", r"\B", r"\<", r"\>"]);
    if within_line && !bytes && boundary && (named || has(&[r"\s", r"\W", r"\D", "(?"])) {
        within_line = read(false, true).0;
    }
    !within_line && read(true, !bytes).0
}

/// Reads a valid pattern the way regex-syntax does. What a part of one character can match
/// is left to the parser itself.
struct Pattern<'a> {
    text: &'a str,
    at: usize,
    /// The flags set so far, such as `(?x)(?i-s)`.
    flags: String,
    /// The flags `x` and `R`.
    verbose: bool,
    crlf: bool,
    /// The `u` flag was turned off somewhere. A part can then take one byte of a character,
    /// and words are different, so `words` must be off.
    bytes: bool,
    /// Some part may match only a line break.
    ask: bool,
    /// The text may have line breaks.
    breaks: bool,
    /// Word boundaries count. Otherwise they match everywhere, and a part that can match
    /// anything but a line break can match both kinds of characters.
    words: bool,
}

impl Pattern<'_> {
    fn peek(&self) -> Option<char> {
        self.text[self.at..].chars().next()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += c.len_utf8();
        Some(c)
    }

    fn eat(&mut self, c: char) -> bool {
        let found = self.peek() == Some(c);
        if found {
            self.next();
        }
        found
    }

    /// Skips the spaces and comments that the `x` flag allows.
    fn space(&mut self) {
        while self.verbose {
            match self.peek() {
                Some('#') => while self.next().is_some_and(|c| c != '\n') {},
                Some(c) if c.is_whitespace() => {
                    self.next();
                }
                _ => return,
            }
        }
    }

    /// Reads up to and including `end`, and returns what was before it.
    fn until(&mut self, end: char) -> String {
        let mut text = String::new();
        loop {
            self.space();
            match self.next() {
                Some(c) if c != end => text.push(c),
                _ => return text,
            }
        }
    }

    /// Reads up to the `)` of a group or the end of the pattern.
    fn group(&mut self) -> Step {
        let (mut all, mut branch) = (NEVER, nothing());
        loop {
            self.space();
            let start = self.at;
            let step = match self.next() {
                None | Some(')') => return either(all, branch),
                Some('|') => {
                    all = either(all, branch);
                    branch = nothing();
                    continue;
                }
                Some('(') => match self.open() {
                    Some(step) => step,
                    None => continue,
                },
                Some('^') => self.anchor(|before, _| before <= BREAK),
                Some('$') => self.anchor(|_, after| after <= BREAK),
                Some('[') => {
                    self.class();
                    self.ask_parser(start)
                }
                Some('.') => self.ask_parser(start),
                Some('\\') => match self.escape() {
                    Some('A') => self.anchor(|before, _| before <= BREAK),
                    Some('z') => self.anchor(|_, after| after <= BREAK),
                    Some('b') => match self.boundary_name().as_str() {
                        "start" => self.boundary(|before, after| !before && after),
                        "end" => self.boundary(|before, after| before && !after),
                        "start-half" => self.boundary(|before, _| !before),
                        "end-half" => self.boundary(|_, after| !after),
                        _ => self.boundary(|before, after| before != after),
                    },
                    Some('B') => self.boundary(|before, after| before == after),
                    Some('<') => self.boundary(|before, after| !before && after),
                    Some('>') => self.boundary(|before, after| before && !after),
                    Some(c) if c.is_ascii_alphanumeric() => self.ask_parser(start),
                    Some(c) => self.character(c),
                    None => NEVER,
                },
                Some(c) => self.character(c),
            };
            branch = then(branch, self.repeat(step));
        }
    }

    /// Reads the rest of a group after its `(`. `None` for flags such as `(?x)`, which last
    /// to the end of the group around them.
    fn open(&mut self) -> Option<Step> {
        let outer = (self.flags.clone(), self.verbose, self.crlf);
        self.space();
        if self.eat('?') {
            let rest = &self.text[self.at..];
            if rest.starts_with("P<") || rest.starts_with('<') {
                self.at += rest.find('>').map_or(rest.len(), |end| end + 1);
            } else {
                let end = rest.find([':', ')']).unwrap_or(rest.len());
                let flags = &rest[..end];
                let mut on = true;
                for flag in flags.chars() {
                    match flag {
                        '-' => on = false,
                        'x' => self.verbose = on,
                        'R' => self.crlf = on,
                        'u' => self.bytes |= !on,
                        _ => {}
                    }
                }
                if !flags.is_empty() {
                    self.flags.push_str(&format!("(?{flags})"));
                }
                self.at += end;
                if self.next() != Some(':') {
                    return None;
                }
            }
        }
        let step = self.group();
        (self.flags, self.verbose, self.crlf) = outer;
        Some(step)
    }

    /// `^`, `$`, `\A` or `\z`.
    fn anchor(&self, allowed: impl Fn(usize, usize) -> bool) -> Step {
        // With `R`, a lone `\r` is a line break, too.
        place(|before, after| self.crlf || allowed(before, after))
    }

    /// A word boundary. `allowed` gets whether there is a word before and after it.
    fn boundary(&self, allowed: impl Fn(bool, bool) -> bool) -> Step {
        place(|before, after| !self.words || allowed(before == WORD, after == WORD))
    }

    /// A character that stands for itself.
    fn character(&self, c: char) -> Step {
        one(match c {
            '\n' => u8::from(self.breaks) << BREAK,
            _ if !self.words => (1 << OTHER) | (1 << WORD),
            '_' => 1 << WORD,
            _ if c.is_ascii_alphanumeric() => 1 << WORD,
            _ if c.is_ascii() => 1 << OTHER,
            _ => self.kinds(&c.to_string()),
        })
    }

    /// The part of one character that starts at `start` and ends here. A part that is not
    /// valid on its own counts as one that matches anything but a line break.
    fn ask_parser(&self, start: usize) -> Step {
        let part = &self.text[start..self.at];
        let with_flags = format!("{}{part}", self.flags);
        let line_break = self.breaks
            && regex::bytes::Regex::new(&with_flags).is_ok_and(|part| part.is_match(b"\n"));
        let kinds = match part {
            _ if !self.words && self.ask && refused(&with_flags) => 0,
            _ if !self.words => (1 << OTHER) | (1 << WORD),
            // The common ones, without the parser.
            "." | r"\D" | r"\S" => (1 << OTHER) | (1 << WORD),
            r"\d" | r"\w" => 1 << WORD,
            r"\s" | r"\W" => 1 << OTHER,
            _ => self.kinds(part),
        };
        one(kinds | (u8::from(line_break) << BREAK))
    }

    /// What `part`, which is valid in a class, can match except a line break. With a `\n`
    /// next to it, the parser refuses exactly a class that matches nothing else.
    fn kinds(&self, part: &str) -> u8 {
        [(OTHER, r"\W"), (WORD, r"\w")]
            .into_iter()
            .filter(|(_, class)| !refused(&format!(r"{}[\n[{part}&&{class}]]", self.flags)))
            .fold(0, |kinds, (kind, _)| kinds | (1u8 << kind))
    }

    /// Reads what follows a `\` and returns its first character.
    fn escape(&mut self) -> Option<char> {
        let c = self.next();
        let length = match c {
            Some('p' | 'P') => 1,
            Some('x') => 2,
            Some('u') => 4,
            Some('U') => 8,
            _ => return c,
        };
        self.space();
        if self.eat('{') {
            self.until('}');
        } else {
            for _ in 0..length {
                self.space();
                self.next();
            }
        }
        c
    }

    /// Reads the rest of a boundary such as `\b{start}` and returns its name, which is empty
    /// for a plain `\b`; `\b{2}` is a repetition.
    fn boundary_name(&mut self) -> String {
        let start = self.at;
        if self.eat('{') {
            self.space();
            let name = |c: char| c.is_ascii_alphabetic() || c == '-';
            if self.peek().is_some_and(name) {
                return self.until('}');
            }
            self.at = start;
        }
        String::new()
    }

    /// Reads the rest of a `[…]` class, which may hold others.
    fn class(&mut self) {
        self.space();
        if self.eat('^') {
            self.space();
        }
        // A `-` at the start is a plain character, and so is a `]` right at the start.
        let start = self.at;
        while self.eat('-') {
            self.space();
        }
        if self.at == start {
            self.eat(']');
        }
        loop {
            self.space();
            let rest = &self.text[self.at..];
            if ["&&", "--", "~~"].iter().any(|op| rest.starts_with(op)) {
                self.at += 2;
                continue;
            }
            match self.next() {
                None | Some(']') => return,
                Some('[') => {
                    self.class();
                    continue;
                }
                Some('\\') => {
                    self.escape();
                }
                Some(_) => {}
            }
            // A range such as `a-z`. Its end can be a `[`.
            self.space();
            let start = self.at;
            if self.eat('-') {
                self.space();
                if matches!(self.peek(), Some(']' | '-')) {
                    self.at = start;
                } else if self.next() == Some('\\') {
                    self.escape();
                }
            }
        }
    }

    /// Reads the repetitions after a part, such as `*` or `{2,}?`, and applies them.
    fn repeat(&mut self, mut step: Step) -> Step {
        loop {
            self.space();
            step = match self.peek() {
                Some('?') => either(nothing(), step),
                Some('*') => either(nothing(), repeated(step)),
                Some('+') => repeated(step),
                Some('{') => {
                    self.next();
                    let count = self.until('}');
                    // Unlike after the others, spaces may come before the `?` of `{2}?`.
                    self.space();
                    self.eat('?');
                    let any = either(nothing(), repeated(step));
                    // Spaces around the numbers are allowed without the `x` flag, too.
                    let mut limits = count.split(',').map(|n| n.trim().parse::<u32>());
                    step = match (limits.next(), limits.next()) {
                        (Some(Ok(least)), None) => times(step, least),
                        (Some(Ok(least)), Some(Ok(most))) => {
                            let more = times(either(nothing(), step), most.saturating_sub(least));
                            then(times(step, least), more)
                        }
                        (Some(Ok(least)), Some(Err(_))) => then(times(step, least), any),
                        _ => any,
                    };
                    continue;
                }
                _ => return step,
            };
            self.next();
            self.eat('?');
        }
    }
}

/// Whether `pattern` is no regular expression at all, such as `use(` or `foo[`, so the text
/// itself is meant. Lookaround, backreferences and a `|` show that a regex was meant: those
/// stay errors.
pub fn not_a_regex(pattern: &str) -> bool {
    broken(pattern) && !pattern.contains('|')
}

/// The parts of a pattern such as `foo(|bar(`, where only the brackets that end a part are not
/// closed, so each part is meant as it stands. `\|` is the same `|` in the syntax of `grep`.
pub fn broken_choice(pattern: &str) -> Option<Vec<String>> {
    if !pattern.contains('|') || !broken(pattern) {
        return None;
    }
    let parts: Vec<String> = pattern
        .replace(r"\|", "|")
        .split('|')
        .map(str::to_owned)
        .collect();
    let clear =
        |part: &String| !part.is_empty() && (!broken(part) || part.ends_with(['(', '[', '{']));
    parts.iter().all(clear).then_some(parts)
}

/// Whether `pattern` cannot be parsed, for another reason than a feature that is missing here.
fn broken(pattern: &str) -> bool {
    if fast::is_plain_literal(pattern) {
        return false;
    }
    use regex_syntax::ast::{parse::Parser, ErrorKind};
    match Parser::new().parse(pattern) {
        Err(error) => !matches!(
            error.kind(),
            ErrorKind::UnsupportedLookAround | ErrorKind::UnsupportedBackreference
        ),
        // `G:\Projects` asks for a Unicode class, and only the full parser knows the names.
        Ok(_) => {
            pattern.to_ascii_lowercase().contains(r"\p") && regex_syntax::parse(pattern).is_err()
        }
    }
}

/// One regular expression for a line that matches any of `patterns`.
pub fn any_of(patterns: &[String], literal: bool) -> String {
    let parts: Vec<String> = patterns
        .iter()
        .map(|pattern| {
            if literal || not_a_regex(pattern) {
                regex::escape(pattern)
            } else if pattern.contains("(?") {
                // An inline flag such as `(?i)` holds for its own pattern only.
                format!("(?:{pattern})")
            } else {
                pattern.clone()
            }
        })
        .collect();
    parts.join("|")
}

pub struct Query<'a> {
    pub pattern: &'a str,
    pub paths: &'a [PathBuf],
    pub globs: &'a [String],
    pub types: &'a [String],
    pub ignore_case: bool,
    pub literal: bool,
    pub files: bool,
    pub count: bool,
    pub chars: usize,
    /// Lines shown before each match; 0 with `files` or `count`.
    pub before: usize,
    /// The same after each match.
    pub after: usize,
    /// Fail on the first path that cannot be read or matching line that is not UTF-8, and
    /// accept a pattern that cannot match within a line. Otherwise unreadable paths and
    /// broken ignore rules above a search root are skipped and reported, and such a line is
    /// shown with `�`. Broken rules at or below a root are always skipped and reported.
    pub strict: bool,
    /// `None` under `--all`.
    pub deadline: Option<Duration>,
    /// Show at most this many matches (with `files`: files), in path order.
    pub max: Option<usize>,
    pub scope: Scope,
}

/// How the line about a binary file with a match starts, as in grep.
const BINARY: &str = "Binary file ";
/// Skipped paths that the note about a rewritten `grep -r` names; the rest are counted.
const SKIPPED_NAMED: usize = 5;

/// What `grep -r` would have searched and the walk of `plan`, which has ended, did not: the
/// ignored paths and the links. `in_git` tells whether a file directly in `.git` holds a match.
fn unlike_grep(plan: &WalkPlan, in_git: impl Fn(&Path) -> bool + Sync) -> Vec<String> {
    let Some(seen) = &plan.seen else {
        return Vec::new();
    };
    let seen = std::mem::take(&mut *seen.lock().unwrap());
    let folders: Vec<&Path> = seen
        .iter()
        .filter(|(_, folder)| *folder)
        .map(|(path, _)| path.as_path())
        .collect();
    let known: HashSet<&Path> = seen.iter().map(|(path, _)| path.as_path()).collect();
    let name = |path: &Path| display(path.strip_prefix(".").unwrap_or(path));
    let found = in_parallel(folders, |folder| {
        let (mut skipped, mut links) = (Vec::new(), Vec::new());
        let mut searched = false;
        for child in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let (path, Ok(kind)) = (child.path(), child.file_type()) else {
                continue;
            };
            if known.contains(path.as_path()) {
                searched = true;
                continue;
            }
            if kind.is_symlink() {
                links.push(name(&path));
            } else if child.file_name() == ".git" {
                // In nearly every repository and often large, so only its own few files are
                // looked at, without the list of file names in `index`.
                let files = std::fs::read_dir(&path).into_iter().flatten().flatten();
                if files
                    .filter(|file| file.file_name() != "index")
                    .filter(|file| {
                        file.metadata()
                            .is_ok_and(|m| m.is_file() && m.len() < 1 << 20)
                    })
                    .any(|file| in_git(&file.path()))
                {
                    skipped.push(format!("{}/", name(&path)));
                }
            } else if kind.is_dir() {
                if std::fs::read_dir(&path).is_ok_and(|mut inside| inside.next().is_some()) {
                    skipped.push(format!("{}/", name(&path)));
                }
            } else if plan.accepts(&path, path.strip_prefix(".").unwrap_or(&path)) {
                skipped.push(name(&path));
            }
        }
        // One name for a folder of which nothing was searched.
        let whole = name(folder);
        if !searched && skipped.len() > 1 && !matches!(whole.as_str(), "" | ".") {
            skipped = vec![format!("{whole}/")];
        }
        (skipped, links)
    });
    let listed = |names: Vec<String>| {
        // Roots that overlap come to a path twice.
        let names: BTreeSet<String> = names.into_iter().collect();
        let more = names.len().saturating_sub(SKIPPED_NAMED);
        let mut text = names
            .into_iter()
            .take(SKIPPED_NAMED)
            .collect::<Vec<_>>()
            .join(", ");
        if more > 0 {
            text.push_str(&format!(" and {more} more"));
        }
        text
    };
    let (skipped, links): (Vec<_>, Vec<_>) = found.into_iter().unzip();
    let (skipped, links) = (skipped.concat(), links.concat());
    let mut notes = Vec::new();
    if !plan.scope.no_ignore && !skipped.is_empty() {
        notes.push(format!(
            "not searched, unlike grep: {}; add --no-ignore to include them",
            listed(skipped)
        ));
    }
    if !links.is_empty() {
        notes.push(format!(
            "links not followed (search one by naming it): {}",
            listed(links)
        ));
    }
    notes
}

/// The line number and mark of a shown line `12: text` (`:` match, `-` context), if it is one.
fn shown_line(line: &str) -> Option<(u64, char)> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let number = line[..digits].parse().ok()?;
    let mark = line[digits..].chars().next()?;
    matches!(mark, ':' | '-').then_some((number, mark))
}

/// Keeps the first `keep` matches of a file's shown lines, with the context after the last
/// one; the context before the first dropped match goes with it.
fn keep_matches_str(lines: &mut String, keep: usize, after: usize) {
    let mut seen = 0usize;
    let mut last = 0u64;
    let mut cut = lines.len();
    let mut offset = 0usize;
    for line in lines.split_inclusive('\n') {
        let trimmed = line.strip_suffix('\n').unwrap_or(line);
        if let Some((number, mark)) = shown_line(trimmed) {
            if mark == ':' {
                if seen == keep {
                    cut = offset;
                    break;
                }
                seen += 1;
                last = number;
            }
        }
        offset += line.len();
    }
    lines.truncate(cut);
    while !lines.is_empty() {
        let body = lines.strip_suffix('\n').unwrap_or(lines);
        let line_start = body.rfind('\n').map_or(0, |i| i + 1);
        let tail = &body[line_start..];
        let drop_tail = match shown_line(tail) {
            Some((number, '-')) => number > last + after as u64,
            Some(_) => false,
            None => true,
        };
        if drop_tail {
            lines.truncate(line_start);
        } else {
            break;
        }
    }
}

/// The shown lines of one file, with the lines around each match.
struct Lines<'a> {
    reuse_searcher: bool,
    query: &'a Query<'a>,
    prepared: &'a PreparedSearch<'a>,
    /// Every line comes here as a match, and `exact` decides.
    decide: bool,
    /// The pattern names `\r`, so it may also match the one of a CRLF line break.
    names_cr: bool,
    clipped: &'a AtomicBool,
    matches: usize,
    shown: String,
    /// Number of the last shown line and of the last match (0: none yet).
    last_shown: u64,
    last_match: u64,
    /// The last few lines that were not shown, in case a match follows.
    before: VecDeque<(u64, Vec<u8>)>,
    /// The search came to a NUL byte and went on, and a line after it matches.
    in_binary: bool,
    binary: bool,
}

/// A line without its line break (`\r\n` or `\n`), and without only its `\n`.
fn without_break(line: &[u8]) -> (&[u8], &[u8]) {
    let with_cr = line.strip_suffix(b"\n").unwrap_or(line);
    (line.strip_suffix(b"\r\n").unwrap_or(with_cr), with_cr)
}

impl Lines<'_> {
    fn is_match(&self, line: &[u8]) -> bool {
        let Some(exact) = self.prepared.exact_regex() else {
            return false;
        };
        let (text, with_cr) = without_break(line);
        exact.is_match(text) || (self.names_cr && exact.is_match(with_cr))
    }

    /// Where the first match starts and ends in the text shown for `line`.
    fn locate(&self, line: &[u8]) -> (usize, usize) {
        let (text, with_cr) = without_break(line);
        let found = self.prepared.locate_in_line(text, with_cr);
        if std::str::from_utf8(line).is_ok() {
            return (found.start, found.end);
        }
        // Invalid UTF-8 is shown as `�`, which moves everything after it.
        let shown = |end: usize| String::from_utf8_lossy(&line[..end]).len();
        (shown(found.start), shown(found.end))
    }

    fn show(&mut self, number: u64, mark: char, text: &str, at: (usize, usize)) {
        let context = self.query.before + self.query.after > 0;
        if context && self.last_shown > 0 && number > self.last_shown + 1 {
            self.shown.push_str("--\n");
        }
        self.last_shown = number;
        let text = text.trim_end_matches(['\r', '\n']);
        push_formatted_line(
            &mut self.shown,
            number,
            mark,
            text,
            at,
            self.query.chars,
            self.clipped,
        );
    }

    /// A line that does not match: shown after a match, else kept for the next one.
    fn nearby(&mut self, number: u64, line: &[u8]) {
        let after = self.query.after as u64;
        if self.last_match > 0 && number <= self.last_match + after {
            self.show(number, '-', &String::from_utf8_lossy(line), (0, 0));
            return;
        }
        if self.query.before == 0 {
            return;
        }
        if self.before.len() == self.query.before {
            self.before.pop_front();
        }
        self.before.push_back((number, line.to_vec()));
    }
}

// A grown search buffer can change whether a late NUL hides an earlier match.
fn can_reuse_searcher(end: &SinkFinish) -> bool {
    let limit = fast::FAST_READ_LIMIT as u64;
    end.byte_count() < limit && end.binary_byte_offset().is_none_or(|n| n < limit)
}

impl Sink for Lines<'_> {
    type Error = std::io::Error;

    fn finish(&mut self, _: &Searcher, end: &SinkFinish) -> std::io::Result<()> {
        self.reuse_searcher = can_reuse_searcher(end);
        Ok(())
    }

    fn binary_data(&mut self, _: &Searcher, _: u64) -> std::io::Result<bool> {
        self.in_binary = self.query.scope.grep && !self.query.count && !self.query.files;
        Ok(true)
    }

    fn matched(&mut self, _: &Searcher, found: &SinkMatch<'_>) -> std::io::Result<bool> {
        let number = found.line_number().unwrap_or_default();
        let line = found.bytes();
        if self.decide && !self.is_match(line) {
            if !self.in_binary {
                self.nearby(number, line);
            }
            return Ok(true);
        }
        self.matches += 1;
        if self.in_binary {
            self.binary = true;
            return Ok(false);
        }
        if self.query.count || self.query.files {
            // Only strict callers require valid text when it won't be displayed.
            if self.query.strict {
                std::str::from_utf8(line).map_err(std::io::Error::other)?;
            }
            return Ok(!self.query.files);
        }
        if self.query.max.is_some_and(|limit| self.matches > limit)
            && self.query.before == 0
            && self.query.after == 0
            && !self.query.strict
        {
            self.prepared.note_omitted_line(line);
            return Ok(true);
        }
        let text = match std::str::from_utf8(line) {
            Ok(text) => Cow::Borrowed(text),
            Err(e) if self.query.strict => return Err(std::io::Error::other(e)),
            Err(_) => String::from_utf8_lossy(line),
        };
        for (near, line) in std::mem::take(&mut self.before) {
            if near + self.query.before as u64 >= number {
                self.show(near, '-', &String::from_utf8_lossy(&line), (0, 0));
            }
        }
        // Only a long line has a window to place.
        let at = if text.trim_end_matches(['\r', '\n']).len() > self.query.chars {
            self.locate(line)
        } else {
            (0, 0)
        };
        self.show(number, ':', &text, at);
        self.last_match = number;
        Ok(true)
    }

    fn context(&mut self, _: &Searcher, line: &SinkContext<'_>) -> std::io::Result<bool> {
        if self.in_binary {
            return Ok(true);
        }
        self.nearby(line.line_number().unwrap_or_default(), line.bytes());
        Ok(true)
    }
}

/// The strict search, for `mv --refs`. It has no index: `mv` puts its own lines first.
#[allow(clippy::too_many_arguments)]
pub fn find(
    pattern: &str,
    paths: &[PathBuf],
    globs: &[String],
    types: &[String],
    ignore_case: bool,
    literal: bool,
    files: bool,
    count: bool,
    chars: usize,
    deadline: Option<Duration>,
) -> Result<Body> {
    let body = search(&Query {
        pattern,
        paths,
        globs,
        types,
        ignore_case,
        literal,
        files,
        count,
        chars,
        before: 0,
        after: 0,
        strict: true,
        deadline,
        max: None,
        scope: Scope::default(),
    })?;
    Ok(Body {
        index: None,
        ..body
    })
}

/// How the text starts when some of several paths do not exist. The call then fails.
pub const NOT_SEARCHED: &str = "path does not exist, not searched: ";

/// Whether `path` neither exists nor can be a pattern for paths.
fn is_missing(path: &Path) -> bool {
    !path.exists() && !path.to_string_lossy().contains(['*', '?', '[', '{'])
}

/// How `partial` starts when the deadline ended the scan.
pub fn stopped(deadline: Option<Duration>) -> String {
    format!(
        "scan stopped after {}s, narrow the query",
        deadline.unwrap_or_default().as_secs_f64()
    )
}

struct SearchResults {
    hits: Vec<Hit>,
    missing: Vec<PathBuf>,
    skipped: Skipped,
    timed_out: bool,
    /// The first file in path order that a stopped scan did not search.
    unsearched: Option<PathBuf>,
    clipped: bool,
}

/// Explicit file roots bypass ignore rules in the walker. For one batch of
/// regular files we can use the same ordering without building a walker per
/// path. The first batch always runs to completion, even with a deadline.
fn explicit_files<'a>(query: &'a Query<'_>) -> Option<Vec<(&'a Path, u64)>> {
    if query.paths.is_empty()
        || query.paths.len() > CHUNK * BATCH_CHUNKS
        || !query.globs.is_empty()
        || !query.types.is_empty()
    {
        return None;
    }
    let mut files = Vec::with_capacity(query.paths.len());
    for path in query.paths {
        if path.file_name().is_none() || path == Path::new("-") {
            return None;
        }
        // Leave links, directories, missing paths and special files to the
        // walker. Do not start reading until every root has been checked.
        let meta = path.symlink_metadata().ok()?;
        if !meta.is_file() {
            return None;
        }
        files.push((path.strip_prefix(".").unwrap_or(path), meta.len()));
    }
    files.sort_unstable_by_key(|&(path, _)| path);
    files.dedup_by_key(|(path, _)| *path);
    Some(files)
}

/// What the walk did with a file it came to: a hit, or left for the scan in path order.
enum Met {
    Hit(Hit),
    Left(PathBuf, Option<u64>),
}

/// Whether no file is below two of these folders, so none can be found twice.
fn apart(roots: &[(PathBuf, bool)]) -> bool {
    let mut folders: Vec<&Path> = roots
        .iter()
        .map(|(path, _)| path.strip_prefix(".").unwrap_or(path))
        .collect();
    // Paths sort by component, so a folder comes right before what is below it.
    folders.sort_unstable();
    roots.iter().all(|&(_, directory)| directory)
        && folders.windows(2).all(|two| !two[1].starts_with(two[0]))
}

fn scan(query: &Query, include: impl Fn(&Path) -> bool + Sync) -> Result<SearchResults> {
    let clipped = AtomicBool::new(false);
    let prepared = (!(query.files && query.pattern.is_empty()))
        .then(|| PreparedSearch::new(query, &clipped))
        .transpose()?;
    let mut result = scan_files(query, include, |state, skipped, path, len| {
        state.search_file(
            prepared.as_ref().expect("content search"),
            skipped,
            path,
            len,
        )
    })?;
    result.clipped = clipped.into_inner();
    Ok(result)
}

const MAX_PATTERNS: usize = 32;

struct PatternCount<'a> {
    regex: &'a regex::bytes::Regex,
    names_cr: bool,
}

/// What one file adds to the counts: whether it is binary, and the pattern, lines and matches of
/// each pattern that it holds.
type Counted = (bool, Vec<(usize, usize, usize)>);

#[derive(Default)]
struct PatternTotals {
    /// Files, lines and matches of each pattern.
    patterns: [(usize, usize, usize); MAX_PATTERNS],
    /// The first file of each pattern, in path order.
    first: [Option<PathBuf>; MAX_PATTERNS],
    scanned: usize,
    binary: usize,
    /// With a deadline: the walk may count files that come after the first one that is left
    /// unsearched, and those must not be in the totals.
    files: Vec<(PathBuf, Counted)>,
}

impl PatternTotals {
    fn add(&mut self, path: &Path, (binary, found): Counted) {
        *if binary {
            &mut self.binary
        } else {
            &mut self.scanned
        } += 1;
        for (pattern, lines, matches) in found {
            let total = &mut self.patterns[pattern];
            total.0 += 1;
            total.1 += lines;
            total.2 += matches;
            let first = &mut self.first[pattern];
            if first.as_deref().is_none_or(|first| path < first) {
                *first = Some(path.to_path_buf());
            }
        }
    }
}

struct CountLines<'a> {
    counts: &'a [PatternCount<'a>],
    hits: [(usize, usize); MAX_PATTERNS],
    reuse_searcher: bool,
    binary: bool,
}

impl Sink for CountLines<'_> {
    type Error = std::io::Error;

    fn matched(&mut self, _: &Searcher, found: &SinkMatch<'_>) -> std::io::Result<bool> {
        let (text, with_cr) = without_break(found.bytes());
        for (pattern, (lines, hits)) in self.counts.iter().zip(&mut self.hits) {
            let mut n = pattern.regex.find_iter(text).count();
            if pattern.names_cr && with_cr.len() != text.len() {
                n = n.max(pattern.regex.find_iter(with_cr).count());
            }
            *lines += usize::from(n > 0);
            *hits += n;
        }
        Ok(true)
    }

    fn finish(&mut self, _: &Searcher, end: &SinkFinish) -> std::io::Result<()> {
        self.reuse_searcher = can_reuse_searcher(end);
        self.binary = end.binary_byte_offset().is_some();
        Ok(())
    }
}

/// Every pattern sees the same set of files, even if the walk hits its deadline.
pub fn count_patterns(query: &Query, patterns: &[String]) -> Result<Body> {
    if patterns.len() > MAX_PATTERNS {
        return Err(input("--count accepts at most 32 patterns"));
    }
    let clipped = AtomicBool::new(false);
    let queries: Vec<_> = patterns
        .iter()
        .map(|pattern| Query {
            pattern,
            literal: query.literal || not_a_regex(pattern),
            ..*query
        })
        .collect();
    let prepared = queries
        .iter()
        .map(|q| PreparedSearch::new(q, &clipped))
        .collect::<Result<Vec<_>>>()?;
    let counts = prepared
        .iter()
        .map(|search| {
            Ok(PatternCount {
                regex: search
                    .exact_regex()
                    .ok_or_else(|| input("cannot compile expression for counting"))?,
                names_cr: search.names_cr,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let every_line = RegexMatcherBuilder::new()
        .build("")
        .expect("empty regular expression");
    let totals = Mutex::new(PatternTotals::default());
    let result = scan_files(
        query,
        |_| true,
        |state, skipped, path, _| {
            if let Some(counted) = state.count_file(&counts, &every_line, skipped, path)? {
                let mut totals = totals.lock().unwrap_or_else(|e| e.into_inner());
                if query.deadline.is_some() {
                    totals.files.push((path.to_path_buf(), counted));
                } else {
                    totals.add(path, counted);
                }
            }
            Ok(None)
        },
    )?;
    let mut totals = totals.into_inner().unwrap_or_else(|e| e.into_inner());
    for (path, counted) in std::mem::take(&mut totals.files) {
        if result.unsearched.as_ref().is_none_or(|first| path < *first) {
            totals.add(&path, counted);
        }
    }
    let mut partial = Vec::new();
    if result.timed_out {
        partial.push(stopped(query.deadline));
    }
    if let Some(note) = result.skipped.note() {
        partial.push(note);
    }
    if let Some(first) = result.missing.first() {
        let names: Vec<_> = result.missing.iter().map(|p| display(p)).collect();
        partial.push(format!(
            "{NOT_SEARCHED}{}{}",
            clip(&names.join(", ")),
            crate::files::looked_in(first)
        ));
    }
    let mut rows = Vec::new();
    let mut text = Vec::new();
    if !partial.is_empty() {
        text.push(format!("Partial counts: {}", partial.join(" · ")));
    }
    let mut matched = 0;
    let found = totals.patterns.into_iter().zip(&totals.first);
    for (pattern, ((files, lines, occurrences), first)) in patterns.iter().zip(found) {
        matched += usize::from(files > 0);
        let example = first
            .as_deref()
            .and_then(|first| lines::example(pattern, query.ignore_case, query.literal, first));
        let example = example.map(|line| format!(", e.g. {line}"));
        let example = example.unwrap_or_default();
        text.push(format!(
            "{pattern:?}: {}, {}, {}{example}",
            plural(files, "file"),
            plural(lines, "line"),
            plural(occurrences, "match")
        ));
        rows.push(serde_json::json!({"pattern":pattern,"files":files,"lines":lines,"matches":occurrences}));
    }
    Ok(Body {
        text: text.join("\n"),
        // Overlapping patterns can match the same lines. Never add those totals.
        total: Some(matched),
        fields: Some(serde_json::Map::from_iter([
            ("counts".into(), rows.into()),
            ("scannedFiles".into(), totals.scanned.into()),
            ("binaryFiles".into(), totals.binary.into()),
        ])),
        partial: (!partial.is_empty()).then(|| partial.join(" · ")),
        ..Default::default()
    })
}

fn scan_files(
    query: &Query,
    include: impl Fn(&Path) -> bool + Sync,
    search_file: impl Fn(&mut WorkerState, &Mutex<Skipped>, &Path, Option<u64>) -> Result<Option<Hit>>
        + Sync,
) -> Result<SearchResults> {
    let &Query {
        files,
        strict,
        mut deadline,
        ..
    } = query;
    let pure_file_list = files && query.pattern.is_empty();
    let skipped = Mutex::new(Skipped::default());
    if let Some(entries) = explicit_files(query) {
        let mut state = WorkerState::default();
        let mut hits = Vec::new();
        for (path, len) in entries {
            if !include(path) {
                continue;
            }
            if !pure_file_list {
                if let Some(hit) = search_file(&mut state, &skipped, path, Some(len))? {
                    hits.push(hit);
                }
            } else {
                hits.push(Hit {
                    path: path.to_path_buf(),
                    matches: 1,
                    shown: String::new(),
                    binary: false,
                });
            }
        }
        return Ok(SearchResults {
            hits,
            missing: Vec::new(),
            skipped: skipped.into_inner().unwrap(),
            timed_out: false,
            unsearched: None,
            clipped: false,
        });
    }
    // One wrong path must not cost the results of the others. With no other path, the walk
    // below refuses it.
    let (mut roots, mut missing) = (Vec::new(), Vec::new());
    for path in query.paths {
        if is_missing(path) {
            missing.push(path.clone());
        } else {
            roots.push(path.clone());
        }
    }
    if strict || roots.is_empty() {
        roots.append(&mut missing);
    }
    let plan = WalkPlan::of(query, &roots)?;
    let unlike_grep = || {
        let ignored = Mutex::new(Skipped::default());
        unlike_grep(&plan, |path| {
            search_file(&mut WorkerState::default(), &ignored, path, None)
                .is_ok_and(|hit| hit.is_some())
        })
    };

    // Pure file listing (`bykit find --files [DIR]` with omitted pattern): skip opening files
    // and avoid compiling any regex engine.
    if pure_file_list {
        let workers = if strict {
            8
        } else {
            plan.search_workers(false)
        };
        let mut hits = collect_walk_with_len(
            &plan,
            (!strict).then_some(&skipped),
            Some(&skipped),
            workers,
            || {
                let include = &include;
                move |path: &Path, _size_hint: Option<u64>| {
                    if !include(path) {
                        return Ok(None);
                    }
                    Ok(Some(Hit {
                        path: path.to_path_buf(),
                        matches: 1,
                        shown: String::new(),
                        binary: false,
                    }))
                }
            },
        )?;
        hits.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        if plan.roots.len() > 1 {
            hits.dedup_by(|a, b| a.path == b.path);
        }
        return Ok(SearchResults {
            hits,
            missing,
            skipped: skipped.into_inner().expect("skipped lock"),
            timed_out: false,
            unsearched: None,
            clipped: false,
        });
    }

    // Search files while the walk finds them, which needs one pool of threads instead of two
    // and does not sort paths without a match. Strict error ordering and overlapping roots
    // need the whole list first. With a deadline, the walk stops searching after a quarter of
    // it and only lists the rest for the scan in path order below.
    let mut early = Vec::new();
    let mut entries: Vec<(PathBuf, Option<u64>)> = Vec::new();
    let listed = strict || !(plan.roots.len() == 1 || apart(&plan.roots));
    if !listed {
        let started = Instant::now();
        let until = deadline.map(|limit| limit / 4);
        // What the walk spends on searching, the scan below no longer has.
        deadline = deadline.map(|limit| limit - limit / 4);
        let met = collect_walk_with_len(
            &plan,
            Some(&skipped),
            Some(&skipped),
            plan.search_workers(true),
            || {
                let mut state = WorkerState::default();
                let (search_file, include, skipped) = (&search_file, &include, &skipped);
                move |path: &Path, size_hint: Option<u64>| {
                    if !include(path) {
                        return Ok(None);
                    }
                    if until.is_some_and(|until| started.elapsed() >= until) {
                        return Ok(Some(Met::Left(path.to_path_buf(), size_hint)));
                    }
                    Ok(search_file(&mut state, skipped, path, size_hint)?.map(Met::Hit))
                }
            },
        )?;
        for met in met {
            match met {
                Met::Hit(hit) => early.push(hit),
                Met::Left(path, size_hint) => entries.push((path, size_hint)),
            }
        }
        early.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        skipped.lock().unwrap().unlike_grep = unlike_grep();
        if entries.is_empty() {
            return Ok(SearchResults {
                hits: early,
                missing,
                skipped: skipped.into_inner().unwrap(),
                timed_out: false,
                unsearched: None,
                clipped: false,
            });
        }
    }

    let workers = if strict {
        8
    } else {
        plan.search_workers(false)
    };
    if listed {
        entries = collect_walk_with_len(
            &plan,
            (!strict).then_some(&skipped),
            Some(&skipped),
            workers,
            || {
                let include = &include;
                move |path: &Path, size_hint: Option<u64>| {
                    if !include(path) {
                        return Ok(None);
                    }
                    Ok(Some((path.to_path_buf(), size_hint)))
                }
            },
        )?;
        skipped.lock().unwrap().unlike_grep = unlike_grep();
    }
    entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    if plan.roots.len() > 1 {
        entries.dedup_by(|a, b| a.0 == b.0);
    }

    let started = Instant::now();
    // Workers claim chunks of 8 files in path order, so results are a deterministic prefix.
    // The deadline is checked only when a new batch of 64 files would start; a started batch
    // always finishes and the first batch is always searched.
    let chunks: Vec<&[(PathBuf, Option<u64>)]> = entries.chunks(CHUNK).collect();
    let claims = Claims::default();
    let failure = AtomicBool::new(false);
    let max_threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .clamp(1, 12);
    let threads = entries
        .len()
        .div_ceil(96)
        .clamp(1, max_threads)
        .min(chunks.len().max(1));
    let work = || {
        let mut state = WorkerState::default();
        let mut done: Vec<(usize, Result<Vec<Hit>>)> = Vec::new();
        loop {
            if failure.load(std::sync::atomic::Ordering::Relaxed) {
                break done;
            }
            let Some(index) = claims.claim(chunks.len(), || {
                deadline.is_some_and(|d| started.elapsed() >= d)
            }) else {
                break done;
            };
            let chunk = chunks[index];
            let mut chunk_hits = Vec::new();
            let mut err = None;
            for (path, size_hint) in chunk {
                match search_file(&mut state, &skipped, path, *size_hint) {
                    Ok(Some(hit)) => chunk_hits.push(hit),
                    Ok(None) => {}
                    Err(e) => {
                        err = Some(e);
                        break;
                    }
                }
            }
            let result = match err {
                Some(e) => {
                    failure.store(true, std::sync::atomic::Ordering::Relaxed);
                    Err(e)
                }
                None => Ok(chunk_hits),
            };
            done.push((index, result));
        }
    };
    let mut results: Vec<(usize, Result<Vec<Hit>>)> = if threads <= 1 {
        work()
    } else {
        std::thread::scope(|scope| {
            let handles: Vec<_> = (1..threads).map(|_| scope.spawn(work)).collect();
            let mut results = work();
            for handle in handles {
                results.extend(handle.join().unwrap());
            }
            results
        })
    };
    results.sort_by_key(|r| r.0);
    let mut hits: Vec<Hit> = Vec::new();
    for (_, result) in results {
        hits.extend(result?);
    }
    let timed_out = claims.stopped();
    let unsearched = timed_out.then(|| entries[claims.claimed() * CHUNK].0.clone());
    if !early.is_empty() {
        // The walk also searched files after the first one that was never searched.
        if let Some(first) = &unsearched {
            early.retain(|hit| hit.path < *first);
        }
        hits.append(&mut early);
        hits.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    }
    Ok(SearchResults {
        hits,
        missing,
        skipped: skipped.into_inner().unwrap(),
        timed_out,
        unsearched,
        clipped: false,
    })
}

pub(crate) fn declaration_candidates(
    name: &str,
    paths: &[PathBuf],
    deadline: Option<Duration>,
    include: impl Fn(&Path) -> bool + Sync,
) -> Result<(Vec<PathBuf>, Skipped, Vec<String>)> {
    let query = Query {
        pattern: name,
        paths,
        globs: &[],
        types: &[],
        ignore_case: false,
        literal: true,
        files: true,
        count: false,
        chars: 0,
        before: 0,
        after: 0,
        strict: false,
        deadline,
        max: None,
        scope: Scope::default(),
    };
    let SearchResults {
        hits,
        missing,
        skipped,
        timed_out,
        ..
    } = scan(&query, include)?;
    let mut partial = Vec::new();
    if timed_out {
        partial.push(stopped(deadline));
    }
    if !missing.is_empty() {
        let names: Vec<_> = missing.iter().map(|path| display(path)).collect();
        partial.push(format!("{NOT_SEARCHED}{}", clip(&names.join(", "))));
    }
    Ok((
        hits.into_iter().map(|hit| hit.path).collect(),
        skipped,
        partial,
    ))
}

/// Rust regex does not support lookaround; a pattern that uses it gets a hint on what to do.
const LOOKAROUND_HINT: &str =
    "Rust regex does not support lookaround ((?=)/(?!)); rewrite without lookaround or pass --fixed";

/// The input error for a pattern that does not compile, with `LOOKAROUND_HINT` when it uses
/// lookaround.
fn regex_error(pattern: &str, error: impl std::fmt::Display) -> crate::Error {
    let lookaround = ["(?=", "(?!", "(?<=", "(?<!"]
        .iter()
        .any(|open| pattern.contains(open));
    if lookaround {
        input(format!("{error}\n{LOOKAROUND_HINT}"))
    } else {
        input(error.to_string())
    }
}

/// Default per-page limits for smart MCP file-list (`files: true`) pagination.
pub(crate) const FILE_LIST_PAGE_CHARS: usize = 8_000;
pub(crate) const FILE_LIST_PAGE_LINES: usize = 200;

/// Result of an MCP `find` query, including smart file-list pagination stats.
pub(crate) struct McpSearch {
    pub body: Body,
    pub saved: usize,
}

enum McpPattern {
    Content,
    AllFiles,
    FileGlob(GlobMatcher),
}

fn classify_mcp_pattern(
    pattern: &str,
    files: bool,
    literal: bool,
    ignore_case: bool,
) -> McpPattern {
    if !files || literal || pattern.is_empty() {
        return McpPattern::Content;
    }
    if matches!(pattern, "*" | "**" | "**/*") {
        return McpPattern::AllFiles;
    }
    if pattern.starts_with('!') {
        return McpPattern::Content;
    }
    // Preserve every valid regex as a content search. Leading `*` or `?` is never a valid
    // Rust regex (missing repetition target), so skip regex compilation for common globs.
    if !pattern.starts_with(['*', '?'])
        && RegexMatcherBuilder::new()
            .case_insensitive(ignore_case)
            .build(pattern)
            .is_ok()
    {
        return McpPattern::Content;
    }
    // Auto-recognize filename/path globs such as `*sample*`, `*relation*`, `*.ts`, `**/*.tsx`,
    // without swallowing broken regexes such as `(?!foo)bar` or `a*+b`.
    let has_glob_wildcard = pattern.contains('*') || pattern.starts_with('?');
    let has_regex_syntax = pattern
        .chars()
        .any(|c| c.is_control() || matches!(c, '\\' | '+' | '|' | '^' | '$' | '(' | ')'));
    if !has_glob_wildcard || has_regex_syntax {
        return McpPattern::Content;
    }
    match GlobBuilder::new(&names::composed(pattern))
        .case_insensitive(ignore_case)
        .build()
    {
        Ok(glob) => McpPattern::FileGlob(glob.compile_matcher()),
        Err(_) => McpPattern::Content,
    }
}

fn matches_file_glob(matcher: &GlobMatcher, path: &Path, abs_dirs: &[PathBuf]) -> bool {
    let rel = abs_dirs
        .iter()
        .find_map(|dir| path.strip_prefix(dir).ok())
        .unwrap_or(path);
    let target = if rel.is_absolute() {
        rel.file_name().map(Path::new).unwrap_or(rel)
    } else {
        rel
    };
    let composed = names::composed_path(target);
    matcher.is_match(&composed)
        || composed
            .file_name()
            .is_some_and(|name| matcher.is_match(Path::new(name)))
}

/// One line of a file list: its text, characters and number of files.
struct ListRow {
    text: String,
    chars: usize,
    files: usize,
}

/// The files of one folder on one line, `folder/ name name`, as `inspect` prints them.
/// A short or `full` list, or one with a space or quote in a path, keeps one path per line.
fn list_rows(paths: &[(String, usize)], full: bool) -> Vec<ListRow> {
    const MIN_FILES: usize = 6;
    const ROW_CHARS: usize = 1_000;
    let one = |(path, chars): &(String, usize)| ListRow {
        text: path.clone(),
        chars: *chars,
        files: 1,
    };
    let ambiguous = |c: char| c.is_whitespace() || c == '\'' || c == '"';
    if full || paths.len() < MIN_FILES || paths.iter().any(|(path, _)| path.contains(ambiguous)) {
        return paths.iter().map(one).collect();
    }
    let mut rows: Vec<ListRow> = Vec::new();
    let mut open = HashMap::<&str, usize>::new();
    for item in paths {
        let (path, chars) = item;
        let folder = path.rfind('/').map_or("", |end| &path[..=end]);
        let row = open.get(folder).map(|&at| &mut rows[at]);
        match row.filter(|row| !folder.is_empty() && row.chars < ROW_CHARS) {
            Some(row) => {
                if row.files == 1 {
                    row.text.insert(folder.len(), ' ');
                    row.chars += 1;
                }
                row.text.push(' ');
                row.text.push_str(&path[folder.len()..]);
                row.chars += 1 + chars - char_len(folder);
                row.files += 1;
            }
            None => {
                open.insert(folder, rows.len());
                rows.push(one(item));
            }
        }
    }
    rows
}

fn file_list_pages(
    rows: &[ListRow],
    first_char_cap: usize,
    later_char_cap: usize,
) -> Vec<(usize, usize)> {
    let mut pages = Vec::new();
    let mut i = 0;
    while i < rows.len() {
        let cap = if pages.is_empty() {
            first_char_cap
        } else {
            later_char_cap
        };
        let start = i;
        let mut used_chars = 0usize;
        let mut used_lines = 0usize;
        while i < rows.len() {
            let line_chars = rows[i].chars;
            let extra = usize::from(used_lines > 0);
            if used_lines > 0
                && (used_lines >= FILE_LIST_PAGE_LINES || used_chars + extra + line_chars > cap)
            {
                break;
            }
            used_chars += extra + line_chars;
            used_lines += 1;
            i += 1;
        }
        pages.push((start, i));
    }
    pages
}

/// More text than this from a pattern that matches every line is a file list instead.
const MATCH_ALL_CHARS: usize = 20_000;

/// Models ask for `.` when they want to see which files there are.
fn matches_every_line(query: &Query) -> bool {
    !query.count
        && !query.literal
        && matches!(query.pattern, "" | "." | ".*" | ".+" | "^" | "$" | "^.*$")
}

pub(crate) fn mcp_search(
    query: &Query,
    page: Option<usize>,
    full: bool,
    auto_paginate: bool,
    batch_item: bool,
) -> Result<McpSearch> {
    // A bare `*` is no regex. Without `files` it can only ask for the file list.
    let listing = Query {
        files: true,
        ..*query
    };
    let query = if !query.files
        && !query.count
        && !query.literal
        && matches!(query.pattern, "*" | "**" | "**/*")
    {
        &listing
    } else {
        query
    };
    if page == Some(0) {
        return Err(input(
            "Invalid argument: page (expected a positive integer)",
        ));
    }
    if full {
        if page.is_some() {
            return Err(input("full conflicts with page"));
        }
        if !query.files {
            return Err(input("full is only supported with files:true"));
        }
    } else if !query.files && batch_item && page.is_some() {
        return Err(input("find page requires files:true"));
    }

    let mode = classify_mcp_pattern(query.pattern, query.files, query.literal, query.ignore_case);
    let effective_query = Query {
        pattern: match mode {
            McpPattern::Content => query.pattern,
            McpPattern::AllFiles | McpPattern::FileGlob(_) => "",
        },
        ..*query
    };
    let abs_dirs: Vec<PathBuf> = match mode {
        McpPattern::FileGlob(_) => effective_query
            .paths
            .iter()
            .filter(|p| p.is_absolute() && p.is_dir())
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    // A plain basename is still a content regex. Remember one exact filename
    // from the filtered walk so a miss can explain the difference without a rescan.
    let suggest_name = auto_paginate
        && query.files
        && !query.literal
        && query
            .pattern
            .split_once('.')
            .is_some_and(|(stem, ext)| !stem.is_empty() && !ext.is_empty())
        && query
            .pattern
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    let filename = Mutex::new(None::<PathBuf>);
    let include = |path: &Path| match &mode {
        McpPattern::FileGlob(matcher) => matches_file_glob(matcher, path, &abs_dirs),
        McpPattern::Content if suggest_name => {
            if path.file_name() == Some(std::ffi::OsStr::new(query.pattern)) {
                let mut first = filename.lock().unwrap();
                if first.as_deref().is_none_or(|old| path < old) {
                    *first = Some(path.to_owned());
                }
            }
            true
        }
        McpPattern::Content | McpPattern::AllFiles => true,
    };

    if !effective_query.files {
        let body = search_view_filtered(&effective_query, false, None, 0, include)?;
        if matches_every_line(query) && body.text.len() > MATCH_ALL_CHARS {
            let mut list = mcp_search(
                &Query {
                    pattern: "*",
                    files: true,
                    ..*query
                },
                None,
                false,
                auto_paginate,
                batch_item,
            )?;
            list.body.text = format!(
                "`{}` matches every line of these files ({} characters), so this is their list (files:true gives it too):\n{}",
                query.pattern,
                body.text.len(),
                list.body.text
            );
            return Ok(list);
        }
        return Ok(McpSearch { body, saved: 0 });
    }

    if !auto_paginate && page.is_none() {
        let body = search_view_filtered(&effective_query, false, None, 0, include)?;
        return Ok(McpSearch { body, saved: 0 });
    }

    let cwd = effective_query
        .paths
        .iter()
        .any(|path| path.is_absolute())
        .then(|| {
            std::env::current_dir()
                .and_then(std::fs::canonicalize)
                .unwrap_or_default()
        });
    let SearchResults {
        mut hits,
        missing,
        skipped,
        timed_out,
        ..
    } = scan(&effective_query, include)?;
    if let Some(max) = effective_query.max.filter(|&max| hits.len() > max) {
        hits.truncate(max);
    }
    let total = hits.len();
    let summary = plural(total, "file");
    let mut partial = Vec::new();
    if timed_out {
        partial.push(stopped(effective_query.deadline));
    }
    let skipped_note = skipped.note();
    if let Some(note) = &skipped_note {
        partial.push(note.clone());
    }
    let missing_line = (!missing.is_empty()).then(|| {
        let names: Vec<String> = missing.iter().map(|path| display(path)).collect();
        let note = format!("{NOT_SEARCHED}{}", clip(&names.join(", ")));
        let place = crate::files::looked_in(&missing[0]);
        let line = format!("{note}{place}");
        partial.push(note);
        line
    });
    let partial_joined = (!partial.is_empty()).then(|| partial.join(" · "));

    let mut path_chars_sum = 0usize;
    let paths: Vec<(String, usize)> = hits
        .into_iter()
        .map(|h| {
            let name = display_path_string(&h.path, cwd.as_deref());
            let chars = char_len(&name);
            path_chars_sum += chars;
            (name, chars)
        })
        .collect();
    let total_path_chars = path_chars_sum + total.saturating_sub(1);

    let rows = list_rows(&paths, full);
    let row_chars = rows.iter().map(|row| row.chars + 1).sum::<usize>();

    let needs_paging =
        !full && (rows.len() > FILE_LIST_PAGE_LINES || row_chars > FILE_LIST_PAGE_CHARS);

    if total == 0 || !needs_paging {
        if let Some(p) = page.filter(|&p| p > 1) {
            return Err(input(format!("page {p} out of range (1 page)")));
        }
        let mut text = String::with_capacity(
            row_chars + missing_line.as_ref().map_or(0, |l| l.len() + 1) + 16,
        );
        if let Some(line) = &missing_line {
            text.push_str(line);
            text.push('\n');
        }
        for row in &rows {
            text.push_str(&row.text);
            text.push('\n');
        }
        if total == 0 && partial_joined.is_some() {
            text.push_str("no matches\n");
        } else if total == 0 && suggest_name {
            if let Some(path) = filename.into_inner().unwrap() {
                text.push_str("no matches in content; filename example: ");
                text.push_str(&display_path_string(&path, cwd.as_deref()));
                text.push('\n');
            }
        }
        text.pop();
        return Ok(McpSearch {
            body: Body {
                text,
                summary: Some(summary),
                total: Some(total),
                partial: partial_joined,
                ..Default::default()
            },
            saved: (total_path_chars + 1).saturating_sub(row_chars),
        });
    }

    let head = format!(
        "{summary} ({})",
        crate::paging::approx_chars(total_path_chars)
    );
    let root_tree = tree_from(paths.iter().map(|(name, _)| (name.as_str(), 1)), false);
    let index_text = index(&root_tree, &head, true, false, FILE_LIST_PAGE_CHARS / 3);
    let missing_chars = missing_line.as_ref().map_or(0, |line| char_len(line) + 1);
    let index_chars = char_len(&index_text) + 1;
    let footer_reserve = 180 + partial_joined.as_ref().map_or(0, |p| char_len(p) + 4);
    let first_cap = FILE_LIST_PAGE_CHARS
        .saturating_sub(index_chars + missing_chars + footer_reserve)
        .max(500);
    let later_cap = FILE_LIST_PAGE_CHARS.saturating_sub(footer_reserve).max(500);
    let pages = file_list_pages(&rows, first_cap, later_cap);
    let page_num = page.unwrap_or(1);
    if page_num > pages.len() {
        return Err(input(format!(
            "page {page_num} out of range ({} page{})",
            pages.len(),
            if pages.len() == 1 { "" } else { "s" }
        )));
    }
    let (start, end) = pages[page_num - 1];
    let mut text = String::with_capacity(FILE_LIST_PAGE_CHARS);
    if page_num == 1 {
        if let Some(line) = &missing_line {
            text.push_str(line);
            text.push('\n');
        }
        text.push_str(&index_text);
        text.push('\n');
    }
    let mut shown_chars = 0usize;
    for (offset, row) in rows[start..end].iter().enumerate() {
        if offset > 0 {
            text.push('\n');
            shown_chars += 1;
        }
        text.push_str(&row.text);
        shown_chars += row.chars;
    }
    let files = |rows: &[ListRow]| rows.iter().map(|row| row.files).sum::<usize>();
    let before = files(&rows[..start]);
    let mut footer_parts = vec![
        format!("page {page_num}/{}", pages.len()),
        format!(
            "items {}-{} of {summary}",
            before + 1,
            before + files(&rows[start..end])
        ),
    ];
    if let Some(note) = &partial_joined {
        footer_parts.push(note.clone());
    }
    if page_num < pages.len() {
        if batch_item {
            footer_parts.push(format!(
                "next: set page:{} on this find request",
                page_num + 1
            ));
        } else {
            footer_parts.push(format!("next: page {}", page_num + 1));
        }
    }
    if page_num == 1 {
        footer_parts.push("narrow with paths/glob or pass full:true".into());
    }
    text.push('\n');
    text.push_str(&footer_parts.join(" · "));

    Ok(McpSearch {
        body: Body {
            text,
            summary: None,
            total: Some(total),
            partial: partial_joined,
            ..Default::default()
        },
        saved: total_path_chars.saturating_sub(shown_chars),
    })
}

pub fn search(query: &Query) -> Result<Body> {
    search_view(query, false)
}

pub fn search_with_limit(query: &Query, single_limit: usize) -> Result<Body> {
    search_view_filtered(query, false, None, single_limit, |_| true)
}

pub fn search_enclosing(query: &Query) -> Result<Body> {
    search_view(query, true)
}

/// As `search`, but a name with few matches, one of them its declaration, comes with the
/// declarations around the matches: an agent reads them in its next call anyway, and that
/// call sends the whole conversation again. They never take more than a page of `budget`.
/// `single_limit` is the size below which the result is one page and needs no index.
pub fn search_name_with_limit(query: &Query, budget: usize, single_limit: usize) -> Result<Body> {
    search_view_filtered(
        query,
        false,
        Some(budget.min(NAME_CHARS)),
        single_limit,
        |_| true,
    )
}

/// Most matches and characters of a `search_name` answer with declarations.
const NAME_MATCHES: usize = 6;
const NAME_CHARS: usize = 1500;

/// Whether `pattern` can only be the name of something in code.
pub fn is_name(pattern: &str) -> bool {
    pattern.len() >= 3
        && !pattern.starts_with(|c: char| c.is_ascii_digit())
        && pattern.bytes().all(is_ident_byte)
}

/// The declarations around `hits`, by file, if they are short and one of them declares `name`.
fn declared(
    name: &str,
    hits: &[Hit],
    cwd: Option<&Path>,
    chars: usize,
    mut left: usize,
) -> Option<Vec<crate::enclosing::Shown>> {
    if hits.iter().map(|hit| hit.matches).sum::<usize>() > NAME_MATCHES {
        return None;
    }
    let mut found = false;
    let mut all = Vec::with_capacity(hits.len());
    for hit in hits {
        if hit.binary {
            return None;
        }
        let mut path = String::new();
        push_display_path(&mut path, &hit.path, cwd);
        let lines = hit.shown.lines().map(str::to_owned).collect();
        let shown = crate::enclosing::show(&hit.path, &path, lines, 0, 0, chars);
        left = left.checked_sub(path.len() + 1)?;
        for line in &shown.lines {
            left = left.checked_sub(line.len() + 1)?;
        }
        found |= shown.declares.iter().any(|declared| declared == name);
        all.push(shown);
    }
    found.then_some(all)
}

fn search_view(query: &Query, enclosing: bool) -> Result<Body> {
    search_view_filtered(query, enclosing, None, 0, |_| true)
}

fn search_view_filtered(
    query: &Query,
    enclosing: bool,
    name: Option<usize>,
    single_limit: usize,
    include: impl Fn(&Path) -> bool + Sync,
) -> Result<Body> {
    let &Query {
        files,
        count,
        chars,
        strict,
        deadline,
        ..
    } = query;
    // Same text as files::display, skipping cwd canonicalization when all inputs are relative.
    let cwd = query.paths.iter().any(|path| path.is_absolute()).then(|| {
        std::env::current_dir()
            .and_then(std::fs::canonicalize)
            .unwrap_or_default()
    });
    let SearchResults {
        mut hits,
        missing,
        skipped,
        timed_out,
        mut clipped,
        ..
    } = scan(query, include)?;
    let found = if files {
        hits.len()
    } else {
        hits.iter().map(|hit| hit.matches).sum()
    };
    // `--max N`: the first N matches (files with --files) in path order.
    let limit = query.max.filter(|&max| !count && found > max);
    if let Some(max) = limit {
        if files {
            hits.truncate(max);
        } else {
            let mut left = max;
            hits.retain_mut(|hit| {
                if left == 0 {
                    return false;
                }
                if hit.matches > left {
                    keep_matches_str(&mut hit.shown, left, query.after);
                    hit.matches = left;
                    // The match in binary data is the last one of its file.
                    hit.binary = false;
                }
                left -= hit.matches;
                true
            });
        }
    }
    let matched_files = hits.len();
    let total = if files {
        matched_files
    } else {
        hits.iter().map(|hit| hit.matches).sum()
    };
    // --all never consults the page index or repeats headings at page boundaries.
    let paged = deadline.is_some();
    let mut spans: Vec<(usize, usize, usize, bool)> = Vec::new();
    let mut heads = BTreeSet::new();
    let mut units = Vec::new();
    let mut partial = Vec::new();
    if timed_out {
        partial.push(stopped(deadline));
    }
    let skipped_note = skipped.note();
    if let Some(note) = &skipped_note {
        partial.push(note.clone());
    }
    let missing_line = (!missing.is_empty()).then(|| {
        let names: Vec<String> = missing.iter().map(|path| display(path)).collect();
        let note = format!("{NOT_SEARCHED}{}", clip(&names.join(", ")));
        let place = crate::files::looked_in(&missing[0]);
        let line = format!("{note}{place}");
        partial.push(note);
        line
    });
    let summary = if files {
        plural(matched_files, "file")
    } else {
        format!(
            "{} in {}",
            plural(total, "match"),
            plural(matched_files, "file")
        )
    };
    // Write each line once. Track its index separately for enclosing declaration pages.
    use std::fmt::Write;
    let capacity = hits
        .iter()
        .map(|hit| hit.path.as_os_str().len() + 1 + hit.shown.len() + if count { 8 } else { 0 })
        .sum();
    let mut text = String::with_capacity(capacity);
    let mut lines = 0;
    if let Some(line) = missing_line {
        text.push_str(&line);
        text.push('\n');
        lines += 1;
    }
    if let Some(note) = skipped_note.filter(|_| deadline.is_none()) {
        // --all has no footer.
        text.push('(');
        text.push_str(&note);
        text.push_str(")\n");
        lines += 1;
    }
    let mut declared = name
        .and_then(|room| declared(query.pattern, &hits, cwd.as_deref(), chars, room))
        .map(Vec::into_iter);
    for hit in hits {
        if !count && hit.binary && hit.shown.is_empty() {
            text.push_str(BINARY);
            let name_start = text.len();
            push_display_path(&mut text, &hit.path, cwd.as_deref());
            let name_end = text.len();
            if paged && !strict {
                spans.push((name_start, name_end, hit.matches, false));
            }
            text.push_str(" matches\n");
            lines += 1;
            continue;
        }
        let name_start = text.len();
        push_display_path(&mut text, &hit.path, cwd.as_deref());
        let name_end = text.len();
        if count {
            if paged && !strict {
                spans.push((name_start, name_end, hit.matches, false));
            }
            text.push_str(": ");
            push_usize(&mut text, hit.matches);
            text.push('\n');
            continue;
        }
        let is_head = paged && !files;
        if (paged && !strict) || is_head {
            spans.push((name_start, name_end, hit.matches, is_head));
        }
        text.push('\n');
        lines += 1;
        let short = declared.as_mut().and_then(Iterator::next);
        if enclosing || short.is_some() {
            let shown = short.unwrap_or_else(|| {
                let hit_lines: Vec<String> = hit.shown.lines().map(str::to_owned).collect();
                crate::enclosing::show(
                    &hit.path,
                    &text[name_start..name_end],
                    hit_lines,
                    query.before,
                    query.after,
                    chars,
                )
            });
            units.extend(shown.starts.into_iter().map(|at| at + lines));
            clipped |= shown.clipped;
            lines += shown.lines.len();
            for line in shown.lines {
                text.push_str(&line);
                text.push('\n');
            }
            if shown.context_only && enclosing {
                text.push_str("(declaration unavailable; showing matching lines and context)\n");
                lines += 1;
            }
        } else if !hit.shown.is_empty() {
            text.push_str(&hit.shown);
            if hit.binary {
                text.push_str(BINARY);
                push_display_path(&mut text, &hit.path, cwd.as_deref());
                text.push_str(" matches\n");
            }
        }
    }
    if !units.is_empty() {
        units.push(lines);
    }
    if let Some(max) = limit {
        let what = if files { "files" } else { "matches" };
        let _ = writeln!(text, "(--max {max}: first {max} of {found} {what})");
    }
    if clipped {
        let _ = writeln!(
            text,
            "(long lines clipped to {} around the match; --chars N widens it)",
            plural(chars, "char")
        );
    }
    if matched_files == 0 && !partial.is_empty() && !strict {
        text.push_str("no matches\n");
    }
    // Strip only the separator we added, preserving any trailing empty line.
    text.pop();
    let total_chars = char_len(&text);
    let fits_single = single_limit > 0 && partial.is_empty() && total_chars < single_limit;
    let index = if fits_single {
        let mut only_head = None;
        let mut head_count = 0usize;
        for &(start, end, _, is_head) in &spans {
            if is_head {
                head_count += 1;
                if head_count > 1 {
                    break;
                }
                only_head = Some(start..end);
            }
        }
        if head_count == 1 {
            if let Some(range) = only_head {
                heads.insert(text[range].to_owned());
            }
        }
        None
    } else {
        let mut counted = Vec::with_capacity(if paged && !strict { spans.len() } else { 0 });
        for (start, end, matches, is_head) in spans {
            let name = &text[start..end];
            if paged && !strict {
                counted.push((name.to_owned(), matches));
            }
            if is_head {
                heads.insert(name.to_owned());
            }
        }
        (!counted.is_empty()).then(|| {
            let summary_for_index = summary.clone();
            lazy_index_of(
                counted,
                move || {
                    format!(
                        "{summary_for_index}, {} with --all",
                        crate::paging::approx_chars(total_chars)
                    )
                },
                files,
                !files && !count,
            )
        })
    };
    Ok(Body {
        text,
        summary: Some(summary),
        total: Some(total),
        partial: (!partial.is_empty()).then(|| partial.join(" · ")),
        index,
        heads,
        units,
        ..Default::default()
    })
}

/// An applied run without --all or --quiet lists files only up to this many: all of them,
/// or none. The header always has the totals, and `--all` or `bykit diff` lists every file.
const APPLIED_SHOWN: usize = 3;
/// Files named in an `--expect` mismatch diagnostic before summarizing the rest.
const EXPECT_SHOWN: usize = 10;
/// Lines named for each listed file of an applied run or `--expect` diagnostic.
const APPLIED_LINES: usize = 3;
/// Parallel walk+scan workers for `replace`: tuned per OS to overlap file I/O without
/// oversubscribing small runs or contending in the kernel.
const REPLACE_WORKERS: usize = if cfg!(target_vendor = "apple") {
    4
} else if cfg!(windows) {
    12
} else {
    8
};
/// Maximum capacity retained by a worker's reusable file-read buffer.
const REPLACE_BUF_MAX: usize = 256 * 1024;

/// `line 4`, `lines 4 and 9`, or `first at lines 4, 9 and 12` when `lines`, the lines of the
/// first matches, are not all `count` of them.
fn line_list(lines: &[usize], count: usize) -> String {
    let first = if count > lines.len() { "first at " } else { "" };
    let mut shown: Vec<String> = lines.iter().map(usize::to_string).collect();
    shown.dedup();
    match shown.split_last() {
        Some((one, [])) => format!("{first}line {one}"),
        Some((last, rest)) => format!("{first}lines {} and {last}", rest.join(", ")),
        None => String::new(),
    }
}

enum ReplaceMatcher {
    Literal {
        finder: Box<memchr::memmem::Finder<'static>>,
        /// Whether the literal contains `\r` or `\n`, so CRLF normalization can affect matches.
        multiline: bool,
    },
    Regex {
        re: regex::Regex,
        /// Whether `replacement` contains `$` and requires capture expansion.
        expands: bool,
    },
}

impl ReplaceMatcher {
    fn new(pattern: &str, replacement: &str, regex: bool) -> Result<Self> {
        if regex {
            let re = RegexBuilder::new(pattern)
                .multi_line(true)
                .build()
                .map_err(|e| input(e.to_string()))?;
            Ok(Self::Regex {
                re,
                expands: replacement.contains('$'),
            })
        } else {
            Ok(Self::Literal {
                finder: Box::new(memchr::memmem::Finder::new(pattern).into_owned()),
                multiline: pattern.contains(['\n', '\r']),
            })
        }
    }

    fn is_match_str(&self, text: &str) -> bool {
        match self {
            Self::Literal { finder, .. } => finder.find(text.as_bytes()).is_some(),
            Self::Regex { re, .. } => re.is_match(text),
        }
    }
}

#[inline]
fn count_newlines(text: &str) -> usize {
    memchr::memchr_iter(b'\n', text.as_bytes()).count()
}

fn read_into(path: &Path, buf: &mut Vec<u8>) -> std::io::Result<()> {
    use std::io::Read;
    if buf.capacity() > REPLACE_BUF_MAX {
        *buf = Vec::new();
    }
    buf.clear();
    if buf.capacity() == 0 {
        buf.reserve(16 * 1024);
    }
    std::fs::File::open(path)?.read_to_end(buf)?;
    Ok(())
}

/// Language lexical rules used by `replace --code-only` to locate non-code spans
/// (comments and string/char literals) so matches inside them are skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CodeLang {
    Rust,
    JsTs {
        jsx: bool,
    },
    Go,
    CSharp,
    CFamily {
        nested_block_comments: bool,
        triple_double: bool,
        triple_single: bool,
        line_comments: bool,
        /// An unclosed quote hides the rest of its line, as strings may go on in the next one.
        open_quotes: bool,
    },
    Python,
    Toml,
    Shell,
    Ruby,
    Yaml,
    Sql,
    Lua,
}

impl CodeLang {
    fn from_path(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "rs" => Some(Self::Rust),
            "js" | "mjs" | "cjs" | "jsx" | "tsx" => Some(Self::JsTs { jsx: true }),
            "ts" | "mts" | "cts" => Some(Self::JsTs { jsx: false }),
            "go" => Some(Self::Go),
            "cs" => Some(Self::CSharp),
            "c" | "h" | "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" | "scss" | "less" | "zig"
            | "proto" | "jsonc" => Some(Self::CFamily {
                nested_block_comments: false,
                triple_double: false,
                triple_single: false,
                line_comments: true,
                open_quotes: false,
            }),
            "php" => Some(Self::CFamily {
                nested_block_comments: false,
                triple_double: false,
                triple_single: false,
                line_comments: true,
                open_quotes: true,
            }),
            "css" => Some(Self::CFamily {
                nested_block_comments: false,
                triple_double: false,
                triple_single: false,
                line_comments: false,
                open_quotes: false,
            }),
            "java" | "scala" => Some(Self::CFamily {
                nested_block_comments: false,
                triple_double: true,
                triple_single: false,
                line_comments: true,
                open_quotes: false,
            }),
            "kt" | "kts" | "swift" => Some(Self::CFamily {
                nested_block_comments: true,
                triple_double: true,
                triple_single: false,
                line_comments: true,
                open_quotes: false,
            }),
            "dart" => Some(Self::CFamily {
                nested_block_comments: false,
                triple_double: true,
                triple_single: true,
                line_comments: true,
                open_quotes: false,
            }),
            "py" | "pyi" | "pyw" => Some(Self::Python),
            "toml" => Some(Self::Toml),
            "sh" | "bash" | "zsh" | "ksh" => Some(Self::Shell),
            "rb" => Some(Self::Ruby),
            "yml" | "yaml" => Some(Self::Yaml),
            "sql" => Some(Self::Sql),
            "lua" => Some(Self::Lua),
            _ => None,
        }
    }
}

#[inline]
fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Advances past a backslash escape at `i` (where `text.as_bytes()[i] == b'\\'`), always
/// landing on a UTF-8 char boundary.
#[inline]
fn skip_escape(text: &str, i: usize) -> usize {
    let bytes = text.as_bytes();
    if i + 1 >= bytes.len() {
        return bytes.len();
    }
    if bytes[i + 1] == b'\r' && bytes.get(i + 2) == Some(&b'\n') {
        return i + 3;
    }
    let ch_len = text[i + 1..].chars().next().map_or(1, char::len_utf8);
    i + 1 + ch_len
}

fn scan_line_comment(bytes: &[u8], start: usize) -> usize {
    let mut i = start;
    while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
        i += 1;
    }
    i
}

fn scan_block_comment(bytes: &[u8], start: usize, nested: bool) -> usize {
    let mut i = start + 2;
    let mut depth = 1usize;
    while i < bytes.len() && depth > 0 {
        if nested && i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            depth += 1;
            i += 2;
        } else if i + 1 < bytes.len() && bytes[i] == b'*' && bytes[i + 1] == b'/' {
            depth -= 1;
            i += 2;
        } else {
            i += 1;
        }
    }
    i
}

/// How a quoted string goes on until its closing quote.
#[derive(Clone, Copy)]
struct Quote {
    /// A backslash escapes the next character.
    backslash: bool,
    /// Two quotes stand for one.
    doubled: bool,
    /// The string may go over several lines.
    multiline: bool,
}

impl Quote {
    const LINE: Self = Self::new(true, false, false);
    const RAW_LINE: Self = Self::new(false, false, false);
    const LINES: Self = Self::new(true, false, true);
    const RAW_LINES: Self = Self::new(false, false, true);
    const DOUBLED: Self = Self::new(false, true, true);

    const fn new(backslash: bool, doubled: bool, multiline: bool) -> Self {
        Self {
            backslash,
            doubled,
            multiline,
        }
    }

    /// The end of the string whose opening quote is at `start`. `None` if it is never closed:
    /// then the quote is an apostrophe or another sign, and what follows is no string.
    fn end(self, text: &str, start: usize, quote: u8) -> Option<usize> {
        let bytes = text.as_bytes();
        let mut i = start + 1;
        while i < bytes.len() {
            let b = bytes[i];
            if self.backslash && b == b'\\' {
                i = skip_escape(text, i);
            } else if b == quote {
                if self.doubled && bytes.get(i + 1) == Some(&quote) {
                    i += 2;
                } else {
                    return Some(i + 1);
                }
            } else if !self.multiline && (b == b'\n' || b == b'\r') {
                return None;
            } else {
                i += 1;
            }
        }
        None
    }
}

/// Adds the string with its opening quote at `start` and a prefix from `from`, and returns
/// where to go on.
fn quoted(
    text: &str,
    spans: &mut Vec<std::ops::Range<usize>>,
    from: usize,
    start: usize,
    quote: u8,
    rules: Quote,
) -> usize {
    let Some(end) = rules.end(text, start, quote) else {
        return start + 1;
    };
    spans.push(from..end);
    end
}

fn scan_triple_quoted(text: &str, start: usize, quote: u8, backslash_escape: bool) -> usize {
    let bytes = text.as_bytes();
    let mut i = start + 3;
    while i < bytes.len() {
        if backslash_escape && bytes[i] == b'\\' {
            i = skip_escape(text, i);
        } else if i + 2 < bytes.len()
            && bytes[i] == quote
            && bytes[i + 1] == quote
            && bytes[i + 2] == quote
        {
            return i + 3;
        } else {
            i += 1;
        }
    }
    bytes.len()
}

/// Parses a Rust raw string (`r"..."`, `r#"..."#`, `br#"..."#`, `cr#"..."#`) starting at `i`.
fn try_rust_raw_string(bytes: &[u8], i: usize) -> Option<usize> {
    if i > 0 && is_ident_byte(bytes[i - 1]) {
        return None;
    }
    let prefix = if bytes[i] == b'r' {
        1
    } else if (bytes[i] == b'b' || bytes[i] == b'c') && bytes.get(i + 1) == Some(&b'r') {
        2
    } else {
        return None;
    };
    let mut hashes = 0usize;
    while bytes.get(i + prefix + hashes) == Some(&b'#') {
        hashes += 1;
    }
    if bytes.get(i + prefix + hashes) != Some(&b'"') {
        return None;
    }
    let mut j = i + prefix + hashes + 1;
    while j < bytes.len() {
        if bytes[j] == b'"'
            && bytes
                .get(j + 1..j + 1 + hashes)
                .is_some_and(|tail| tail.iter().all(|&b| b == b'#'))
        {
            return Some(j + 1 + hashes);
        }
        j += 1;
    }
    Some(bytes.len())
}

/// Parses a closed Rust char/byte literal (`'a'`, `'\n'`, `'\x7f'`, `'\u{1F600}'`) at `i`,
/// returning `None` for lifetimes such as `'a` or `'static`.
fn try_rust_char_literal(text: &str, i: usize) -> Option<usize> {
    let rest = &text[i + 1..];
    if let Some(after_bs) = rest.strip_prefix('\\') {
        let after = after_bs.as_bytes();
        if after.len() >= 2
            && matches!(after[0], b'n' | b'r' | b't' | b'\\' | b'0' | b'\'' | b'"')
            && after[1] == b'\''
        {
            return Some(i + 4);
        }
        if after.len() >= 4
            && after[0] == b'x'
            && after[1].is_ascii_hexdigit()
            && after[2].is_ascii_hexdigit()
            && after[3] == b'\''
        {
            return Some(i + 6);
        }
        if after.len() >= 4 && after[0] == b'u' && after[1] == b'{' {
            let mut k = 2;
            let mut hex_digits = 0;
            while k < after.len() && (after[k].is_ascii_hexdigit() || after[k] == b'_') {
                if after[k].is_ascii_hexdigit() {
                    hex_digits += 1;
                }
                k += 1;
            }
            if (1..=6).contains(&hex_digits)
                && after.get(k) == Some(&b'}')
                && after.get(k + 1) == Some(&b'\'')
            {
                return Some(i + 2 + k + 2);
            }
        }
        return None;
    }
    let ch = rest.chars().next()?;
    if ch == '\'' || ch == '\n' || ch == '\r' {
        return None;
    }
    let after_ch = i + 1 + ch.len_utf8();
    (text.as_bytes().get(after_ch) == Some(&b'\'')).then_some(after_ch + 1)
}

/// The end of a PostgreSQL dollar quote (`$$`, `$body$`) that opens at `i`.
fn dollar_tag(bytes: &[u8], i: usize) -> Option<usize> {
    if i > 0 && (is_ident_byte(bytes[i - 1]) || bytes[i - 1] == b'$') {
        return None;
    }
    let name = bytes[i + 1..]
        .iter()
        .take_while(|b| is_ident_byte(**b) && **b != b'$')
        .count();
    let digit = bytes.get(i + 1).is_some_and(u8::is_ascii_digit);
    (!digit && bytes.get(i + 1 + name) == Some(&b'$')).then_some(i + name + 2)
}

/// Whether the dollar quote at `i` holds code: the body after `AS` or `DO [LANGUAGE name]`.
fn is_sql_body(text: &str, i: usize) -> bool {
    let mut words = text[..i].split_ascii_whitespace().rev();
    let mut is = |names: &[&str]| {
        words
            .next()
            .is_some_and(|word| names.iter().any(|name| word.eq_ignore_ascii_case(name)))
    };
    if is(&["as", "do"]) {
        return true;
    }
    // The name of the language was the last word.
    is(&["language"]) && is(&["do"])
}

/// The end of a Ruby percent literal (`%q(...)`, `%w[...]`, `%(...)`) that starts at `i`.
/// `a % b` and `a %b` stay operators.
fn ruby_percent(text: &str, i: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let before = i.checked_sub(1).map(|at| bytes[at]);
    if before.is_some_and(|b| is_ident_byte(b) || matches!(b, b')' | b']' | b'}' | b'"' | b'\'')) {
        return None;
    }
    let typed = matches!(
        bytes.get(i + 1),
        Some(b'q' | b'Q' | b'w' | b'W' | b'i' | b'I' | b'r' | b'x' | b's')
    );
    let at = i + 1 + usize::from(typed);
    let open = *bytes.get(at)?;
    let close = match open {
        b'(' => b')',
        b'[' => b']',
        b'{' => b'}',
        b'<' => b'>',
        b'|' | b'!' | b'/' => open,
        b'-' | b'^' | b'~' | b'@' | b'+' | b'*' | b',' | b'.' | b':' | b';' if typed => open,
        _ => return None,
    };
    let mut depth = 1;
    let mut j = at + 1;
    while j < bytes.len() {
        if bytes[j] == b'\\' {
            j = skip_escape(text, j);
            continue;
        }
        if bytes[j] == close {
            depth -= 1;
            if depth == 0 {
                return Some(j + 1);
            }
        } else if bytes[j] == open {
            depth += 1;
        }
        j += 1;
    }
    None
}

fn try_lua_long_bracket(bytes: &[u8], i: usize) -> Option<usize> {
    if bytes.get(i) != Some(&b'[') {
        return None;
    }
    let mut eq = 0usize;
    while bytes.get(i + 1 + eq) == Some(&b'=') {
        eq += 1;
    }
    if bytes.get(i + 1 + eq) != Some(&b'[') {
        return None;
    }
    let mut j = i + 2 + eq;
    while j < bytes.len() {
        if bytes[j] == b']'
            && bytes
                .get(j + 1..j + 1 + eq)
                .is_some_and(|tail| tail.iter().all(|&b| b == b'='))
            && bytes.get(j + 1 + eq) == Some(&b']')
        {
            return Some(j + 2 + eq);
        }
        j += 1;
    }
    Some(bytes.len())
}

/// Whether the `'` at `i` separates digits, as in the C++ number `1'000`.
fn in_number(bytes: &[u8], i: usize) -> bool {
    // No number is longer.
    let from = i.saturating_sub(64);
    let start = bytes[from..i]
        .iter()
        .rposition(|b| !is_ident_byte(*b) && *b != b'\'')
        .map_or(from, |at| from + at + 1);
    start < i
        && bytes[start].is_ascii_digit()
        && bytes.get(i + 1).is_some_and(u8::is_ascii_hexdigit)
}

// Nested f-strings and format fields share a stack to avoid recursion.
enum PyPart {
    Literal(u8, usize),
    Expression(usize),
    Format,
}

fn py_fstring(b: &[u8], i: usize) -> Option<(u8, usize, usize)> {
    if i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_' || !b[i - 1].is_ascii()) {
        return None;
    }
    let j = i + match (b[i], b.get(i + 1)) {
        (b'f' | b'F', Some(b'r' | b'R')) | (b'r' | b'R', Some(b'f' | b'F')) => 2,
        (b'f' | b'F', _) => 1,
        _ => return None,
    };
    let q = *b.get(j)?;
    if !matches!(q, b'\'' | b'"') {
        return None;
    }
    let w = if b[j..].starts_with(&[q; 3]) { 3 } else { 1 };
    Some((q, w, j + w))
}

/// Computes sorted, non-overlapping byte spans covering strings and comments in `text`.
fn non_code_spans(text: &str, lang: CodeLang) -> Vec<std::ops::Range<usize>> {
    match lang {
        CodeLang::JsTs { jsx } => return js_spans::spans(text, jsx),
        CodeLang::Shell => return shell_spans::shell(text),
        CodeLang::Yaml => return shell_spans::yaml(text),
        _ => {}
    }
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut spans = Vec::new();
    let mut i = 0usize;
    let mut py = Vec::new();
    // The tags of the open dollar quotes that hold SQL code.
    let mut sql_bodies: Vec<&str> = Vec::new();

    while i < len {
        match lang {
            CodeLang::JsTs { .. } | CodeLang::Shell | CodeLang::Yaml => return spans,
            CodeLang::Rust => match bytes[i] {
                b'/' if bytes.get(i + 1) == Some(&b'/') => {
                    let end = scan_line_comment(bytes, i + 2);
                    spans.push(i..end);
                    i = end;
                }
                b'/' if bytes.get(i + 1) == Some(&b'*') => {
                    let end = scan_block_comment(bytes, i, true);
                    spans.push(i..end);
                    i = end;
                }
                b'r' | b'b' | b'c' => {
                    if let Some(end) = try_rust_raw_string(bytes, i) {
                        spans.push(i..end);
                        i = end;
                    } else if (bytes[i] == b'b' || bytes[i] == b'c')
                        && (i == 0 || !is_ident_byte(bytes[i - 1]))
                        && bytes.get(i + 1) == Some(&b'"')
                    {
                        i = quoted(text, &mut spans, i, i + 1, b'"', Quote::LINES);
                    } else if bytes[i] == b'b'
                        && (i == 0 || !is_ident_byte(bytes[i - 1]))
                        && bytes.get(i + 1) == Some(&b'\'')
                    {
                        if let Some(end) = try_rust_char_literal(text, i + 1) {
                            spans.push(i..end);
                            i = end;
                        } else {
                            i += 1;
                        }
                    } else {
                        i += 1;
                    }
                }
                b'"' => {
                    i = quoted(text, &mut spans, i, i, b'"', Quote::LINES);
                }
                b'\'' => {
                    if let Some(end) = try_rust_char_literal(text, i) {
                        spans.push(i..end);
                        i = end;
                    } else {
                        i += 1;
                    }
                }
                _ => i += 1,
            },
            CodeLang::Go => match bytes[i] {
                b'/' if bytes.get(i + 1) == Some(&b'/') => {
                    let end = scan_line_comment(bytes, i + 2);
                    spans.push(i..end);
                    i = end;
                }
                b'/' if bytes.get(i + 1) == Some(&b'*') => {
                    let end = scan_block_comment(bytes, i, false);
                    spans.push(i..end);
                    i = end;
                }
                b'"' => {
                    i = quoted(text, &mut spans, i, i, b'"', Quote::LINE);
                }
                b'\'' => {
                    i = quoted(text, &mut spans, i, i, b'\'', Quote::LINE);
                }
                b'`' => {
                    i = quoted(text, &mut spans, i, i, b'`', Quote::RAW_LINES);
                }
                _ => i += 1,
            },
            CodeLang::CSharp => match bytes[i] {
                b'/' if bytes.get(i + 1) == Some(&b'/') => {
                    let end = scan_line_comment(bytes, i + 2);
                    spans.push(i..end);
                    i = end;
                }
                b'/' if bytes.get(i + 1) == Some(&b'*') => {
                    let end = scan_block_comment(bytes, i, false);
                    spans.push(i..end);
                    i = end;
                }
                b'@' if bytes.get(i + 1) == Some(&b'"') => {
                    i = quoted(text, &mut spans, i, i + 1, b'"', Quote::DOUBLED);
                }
                b'@' if bytes[i + 1..].starts_with(b"$\"") => {
                    i = quoted(text, &mut spans, i, i + 2, b'"', Quote::DOUBLED);
                }
                // A raw string ends at as many quotes as it starts with.
                b'"' if bytes[i..].starts_with(b"\"\"\"") => {
                    let quotes = bytes[i..].iter().take_while(|b| **b == b'"').count();
                    let inner = i + quotes;
                    if let Some(at) = text[inner..].find(&text[i..inner]) {
                        let end = inner + at + quotes;
                        spans.push(i..end);
                        i = end;
                    } else {
                        i = inner;
                    }
                }
                b'"' => {
                    i = quoted(text, &mut spans, i, i, b'"', Quote::LINE);
                }
                b'\'' => {
                    i = quoted(text, &mut spans, i, i, b'\'', Quote::LINE);
                }
                _ => i += 1,
            },
            CodeLang::CFamily {
                nested_block_comments,
                triple_double,
                triple_single,
                line_comments,
                open_quotes,
            } => match bytes[i] {
                b'/' if line_comments && bytes.get(i + 1) == Some(&b'/') => {
                    let end = scan_line_comment(bytes, i + 2);
                    spans.push(i..end);
                    i = end;
                }
                b'/' if bytes.get(i + 1) == Some(&b'*') => {
                    let end = scan_block_comment(bytes, i, nested_block_comments);
                    spans.push(i..end);
                    i = end;
                }
                b'"' if triple_double
                    && bytes.get(i + 1) == Some(&b'"')
                    && bytes.get(i + 2) == Some(&b'"') =>
                {
                    let end = scan_triple_quoted(text, i, b'"', true);
                    spans.push(i..end);
                    i = end;
                }
                b'\''
                    if triple_single
                        && bytes.get(i + 1) == Some(&b'\'')
                        && bytes.get(i + 2) == Some(&b'\'') =>
                {
                    let end = scan_triple_quoted(text, i, b'\'', true);
                    spans.push(i..end);
                    i = end;
                }
                b'\'' if in_number(bytes, i) => i += 1,
                quote @ (b'"' | b'\'')
                    if open_quotes && Quote::LINE.end(text, i, quote).is_none() =>
                {
                    let end = scan_line_comment(bytes, i + 1);
                    spans.push(i..end);
                    i = end;
                }
                quote @ (b'"' | b'\'') => {
                    i = quoted(text, &mut spans, i, i, quote, Quote::LINE);
                }
                _ => i += 1,
            },
            CodeLang::Python if matches!(py.last(), Some(PyPart::Literal(..) | PyPart::Format)) => {
                let start = i;
                while i < len {
                    if let Some(PyPart::Literal(q, w)) = py.last() {
                        if bytes[i..].starts_with(&[*q; 3][..*w]) {
                            i += *w;
                            py.pop();
                            break;
                        }
                        if bytes[i] == b'\\'
                            && matches!(bytes.get(i + 1), Some(b'\\' | b'\'' | b'"'))
                        {
                            i += 2;
                            continue;
                        }
                        if matches!(bytes[i], b'{' | b'}') && bytes.get(i + 1) == Some(&bytes[i]) {
                            i += 2;
                            continue;
                        }
                    } else if bytes[i] == b'}' {
                        i += 1;
                        py.pop();
                        break;
                    }
                    if bytes[i] == b'{' {
                        i += 1;
                        py.push(PyPart::Expression(0));
                        break;
                    }
                    i += 1;
                }
                spans.push(start..i);
            }
            CodeLang::Python => match bytes[i] {
                b'f' | b'F' | b'r' | b'R' => {
                    if let Some((q, w, end)) = py_fstring(bytes, i) {
                        spans.push(i..end);
                        py.push(PyPart::Literal(q, w));
                        i = end;
                    } else {
                        i += 1;
                    }
                }
                b'{' | b'[' | b'(' => {
                    if let Some(PyPart::Expression(d)) = py.last_mut() {
                        *d += 1;
                    }
                    i += 1;
                }
                b':' if matches!(py.last(), Some(PyPart::Expression(0))) => {
                    py.pop();
                    py.push(PyPart::Format);
                }
                b'}' if matches!(py.last(), Some(PyPart::Expression(0))) => {
                    py.pop();
                    spans.push(i..i + 1);
                    i += 1;
                }
                b'}' | b']' | b')' => {
                    if let Some(PyPart::Expression(d)) = py.last_mut() {
                        *d = d.saturating_sub(1);
                    }
                    i += 1;
                }

                b'#' => {
                    let end = scan_line_comment(bytes, i + 1);
                    spans.push(i..end);
                    i = end;
                }
                b'"' if bytes.get(i + 1) == Some(&b'"') && bytes.get(i + 2) == Some(&b'"') => {
                    let end = scan_triple_quoted(text, i, b'"', true);
                    spans.push(i..end);
                    i = end;
                }
                b'\'' if bytes.get(i + 1) == Some(&b'\'') && bytes.get(i + 2) == Some(&b'\'') => {
                    let end = scan_triple_quoted(text, i, b'\'', true);
                    spans.push(i..end);
                    i = end;
                }
                b'"' => {
                    i = quoted(text, &mut spans, i, i, b'"', Quote::LINE);
                }
                b'\'' => {
                    i = quoted(text, &mut spans, i, i, b'\'', Quote::LINE);
                }
                _ => i += 1,
            },
            CodeLang::Toml => match bytes[i] {
                b'#' => {
                    let end = scan_line_comment(bytes, i + 1);
                    spans.push(i..end);
                    i = end;
                }
                b'"' if bytes.get(i + 1) == Some(&b'"') && bytes.get(i + 2) == Some(&b'"') => {
                    let end = scan_triple_quoted(text, i, b'"', true);
                    spans.push(i..end);
                    i = end;
                }
                b'\'' if bytes.get(i + 1) == Some(&b'\'') && bytes.get(i + 2) == Some(&b'\'') => {
                    let end = scan_triple_quoted(text, i, b'\'', false);
                    spans.push(i..end);
                    i = end;
                }
                b'"' => {
                    i = quoted(text, &mut spans, i, i, b'"', Quote::LINE);
                }
                b'\'' => {
                    i = quoted(text, &mut spans, i, i, b'\'', Quote::RAW_LINE);
                }
                _ => i += 1,
            },
            CodeLang::Ruby => match bytes[i] {
                b'#' => {
                    let end = scan_line_comment(bytes, i + 1);
                    spans.push(i..end);
                    i = end;
                }
                b'"' => {
                    i = quoted(text, &mut spans, i, i, b'"', Quote::LINES);
                }
                b'\'' => {
                    i = quoted(text, &mut spans, i, i, b'\'', Quote::LINES);
                }
                b'%' => match ruby_percent(text, i) {
                    Some(end) => {
                        spans.push(i..end);
                        i = end;
                    }
                    None => i += 1,
                },
                _ => i += 1,
            },
            CodeLang::Sql => match bytes[i] {
                b'-' if bytes.get(i + 1) == Some(&b'-') => {
                    let end = scan_line_comment(bytes, i + 2);
                    spans.push(i..end);
                    i = end;
                }
                b'/' if bytes.get(i + 1) == Some(&b'*') => {
                    let end = scan_block_comment(bytes, i, false);
                    spans.push(i..end);
                    i = end;
                }
                b'\'' => {
                    i = quoted(text, &mut spans, i, i, b'\'', Quote::DOUBLED);
                }
                b'$' => {
                    let Some(body) = dollar_tag(bytes, i) else {
                        i += 1;
                        continue;
                    };
                    let tag = &text[i..body];
                    if sql_bodies.last() == Some(&tag) {
                        sql_bodies.pop();
                        i = body;
                    } else if let Some(length) = text[body..].find(tag) {
                        if is_sql_body(text, i) {
                            sql_bodies.push(tag);
                            i = body;
                        } else {
                            let end = body + length + tag.len();
                            spans.push(i..end);
                            i = end;
                        }
                    } else {
                        i = body;
                    }
                }
                b'"' => {
                    i = quoted(text, &mut spans, i, i, b'"', Quote::DOUBLED);
                }
                _ => i += 1,
            },
            CodeLang::Lua => match bytes[i] {
                b'-' if bytes.get(i + 1) == Some(&b'-') => {
                    if let Some(end) = try_lua_long_bracket(bytes, i + 2) {
                        spans.push(i..end);
                        i = end;
                    } else {
                        let end = scan_line_comment(bytes, i + 2);
                        spans.push(i..end);
                        i = end;
                    }
                }
                b'[' => {
                    if let Some(end) = try_lua_long_bracket(bytes, i) {
                        spans.push(i..end);
                        i = end;
                    } else {
                        i += 1;
                    }
                }
                b'"' => {
                    i = quoted(text, &mut spans, i, i, b'"', Quote::LINE);
                }
                b'\'' => {
                    i = quoted(text, &mut spans, i, i, b'\'', Quote::LINE);
                }
                _ => i += 1,
            },
        }
    }
    spans
}

fn overlaps_span(spans: &[std::ops::Range<usize>], start: usize, end: usize) -> bool {
    if spans.is_empty() {
        return false;
    }
    let idx = spans.partition_point(|s| s.end <= start);
    let Some(span) = spans.get(idx) else {
        return false;
    };
    if start == end {
        span.start <= start && start < span.end
    } else {
        span.start < end
    }
}

/// Counts matches and captures up to 3 preview lines (and match lines for `--expect`) in one pass.
fn scan_dry_run(
    text: &str,
    matcher: &ReplaceMatcher,
    expect: bool,
    non_code: &[std::ops::Range<usize>],
) -> Option<Scanned<'static>> {
    let mut count = 0usize;
    let mut lines = Vec::new();
    let mut at = Vec::new();
    let mut line = 1usize;
    let mut line_pos = 0usize;
    let mut on_hit = |m_start: usize, m_end: usize| {
        if overlaps_span(non_code, m_start, m_end) {
            return;
        }
        count += 1;
        if count <= 3 {
            line += count_newlines(&text[line_pos..m_start]);
            line_pos = m_start;
            if expect {
                at.push(line);
            }
            let start = text[..m_start].rfind('\n').map_or(0, |n| n + 1);
            let end = text[m_start..]
                .find('\n')
                .map_or(text.len(), |n| m_start + n);
            lines.push(format!(
                "  {line}: {}",
                clip_around(
                    &text[start..end],
                    m_start - start,
                    m_end.min(end) - start,
                    LINE_CHARS
                )
            ));
        }
    };
    match matcher {
        ReplaceMatcher::Literal { finder, .. } => {
            for start in finder.find_iter(text.as_bytes()) {
                on_hit(start, start + finder.needle().len());
            }
        }
        ReplaceMatcher::Regex { re, .. } => {
            for hit in re.find_iter(text) {
                on_hit(hit.start(), hit.end());
            }
        }
    }
    (count > 0).then_some(Scanned {
        unchanged: None,
        doc: None,
        count,
        lines,
        at,
        changed: Vec::new(),
    })
}

/// Counts matches, records first changed/original line numbers when needed, and applies
/// replacements to `doc` in a single pass. Returns `None` if there were no matches.
#[allow(clippy::too_many_arguments)]
fn apply_to_doc(
    doc: &mut Document,
    matcher: &ReplaceMatcher,
    replacement: &str,
    need_at: bool,
    need_changed: bool,
    limit: usize,
    non_code: &[std::ops::Range<usize>],
) -> Option<(usize, Vec<usize>, Vec<usize>)> {
    let mut count = 0usize;
    let mut at = Vec::new();
    let mut changed = Vec::new();
    let mut line = 1usize;
    let mut line_pos = 0usize;
    let mut shift = 0isize;
    let mixed = doc.mixed();
    let replacement = if mixed && replacement.contains("\r\n") {
        Cow::Owned(replacement.replace("\r\n", "\n"))
    } else {
        Cow::Borrowed(replacement)
    };
    let text = &doc.text;
    let mut edits = Vec::new();
    let mut out = String::new();
    let mut last_end = 0;
    // Mixed line endings need original byte ranges for Document::splice. Otherwise
    // expand captures directly into the output, with no allocation per match.
    let mut record = |range: std::ops::Range<usize>, captures: Option<regex::Captures<'_>>| {
        let start = range.start;
        let end = range.end;
        if overlaps_span(non_code, start, end) {
            return;
        }
        count += 1;
        // A rejected plan still needs exact totals and --expect diagnostics.
        if count <= APPLIED_LINES && (need_at || need_changed) {
            line += count_newlines(&text[line_pos..start]);
            line_pos = start;
            if need_at {
                at.push(line);
            }
        }
        if count > limit {
            return;
        }
        let inserted = if mixed {
            let value = if let Some(caps) = captures {
                let mut expanded = String::new();
                caps.expand(&replacement, &mut expanded);
                Cow::Owned(expanded)
            } else {
                Cow::Borrowed(replacement.as_ref())
            };
            edits.push((range, value));
            edits.last().unwrap().1.as_ref()
        } else {
            if count == 1 {
                out.reserve(text.len());
            }
            out.push_str(&text[last_end..start]);
            let before = out.len();
            if let Some(caps) = captures {
                caps.expand(&replacement, &mut out);
            } else {
                out.push_str(&replacement);
            }
            last_end = end;
            &out[before..]
        };
        if count <= APPLIED_LINES && need_changed {
            changed.push(line.saturating_add_signed(shift));
            shift += count_newlines(inserted) as isize - count_newlines(&text[start..end]) as isize;
        }
    };
    match matcher {
        ReplaceMatcher::Literal { finder, .. } => {
            for start in finder.find_iter(text.as_bytes()) {
                record(start..start + finder.needle().len(), None);
            }
        }
        ReplaceMatcher::Regex { re, expands: false } => {
            for hit in re.find_iter(text) {
                record(hit.range(), None);
            }
        }
        ReplaceMatcher::Regex { re, expands: true } => {
            for caps in re.captures_iter(text) {
                record(caps.get(0).expect("the whole match").range(), Some(caps));
            }
        }
    }
    if count == 0 {
        return None;
    }
    if count > limit {
        return Some((count, at, Vec::new()));
    }
    if mixed {
        doc.splice(&edits);
    } else {
        // A longer replacement can put the last append just over capacity.
        // Keep only the bytes we need while the entire plan awaits validation.
        out.reserve_exact(text.len() - last_end);
        out.push_str(&text[last_end..]);
        doc.text = out;
    }
    Some((count, at, changed))
}

#[allow(clippy::too_many_arguments)]
fn scan_bytes<'a>(
    path: &Path,
    buf: &[u8],
    matcher: &'a ReplaceMatcher,
    replacement: &'a str,
    apply: bool,
    code_only: bool,
    expect: bool,
    need_changed: impl FnOnce() -> bool,
    limit: usize,
) -> Result<Option<Scanned<'a>>> {
    let lang = code_only.then(|| CodeLang::from_path(path)).flatten();
    let utf16 = buf.starts_with(&[0xff, 0xfe]) || buf.starts_with(&[0xfe, 0xff]);
    if !utf16 {
        // For a single-line literal, non-matching files can be rejected directly on raw bytes
        // before NUL scanning, UTF-8 validation or Document allocation.
        if let ReplaceMatcher::Literal {
            finder,
            multiline: false,
        } = matcher
        {
            if finder.find(buf).is_none() {
                return Ok(None);
            }
        }
        let nul = memchr::memchr(0, buf).is_some();
        let Some(raw) = std::str::from_utf8(buf).ok().filter(|_| !nul) else {
            // Not editable as text; a file with a match is reported.
            let text = buf.strip_prefix(b"\xef\xbb\xbf").unwrap_or(buf);
            let text = String::from_utf8_lossy(text).replace("\r\n", "\n");
            let spans = lang.map(|l| non_code_spans(&text, l)).unwrap_or_default();
            let why = if nul { "NUL byte" } else { "not UTF-8" };
            return Ok(
                scan_dry_run(&text, matcher, false, &spans).map(|_| Scanned {
                    unchanged: Some(why),
                    doc: None,
                    count: 0,
                    lines: Vec::new(),
                    at: Vec::new(),
                    changed: Vec::new(),
                }),
            );
        };
        let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
        if !apply {
            let text: Cow<'_, str> = if raw.contains("\r\n") {
                Cow::Owned(raw.replace("\r\n", "\n"))
            } else {
                Cow::Borrowed(raw)
            };
            if lang.is_some() && !matcher.is_match_str(&text) {
                return Ok(None);
            }
            let spans = lang.map(|l| non_code_spans(&text, l)).unwrap_or_default();
            return Ok(scan_dry_run(&text, matcher, expect, &spans));
        }
        let found = match matcher {
            ReplaceMatcher::Literal {
                finder,
                multiline: false,
            } => {
                // A single-line edit leaves LF and CRLF bytes untouched. Bare CR,
                // inserted line breaks, and `--code-only` span filtering use `Document`.
                if lang.is_none()
                    && !replacement.contains(['\r', '\n'])
                    && memchr::memchr_iter(b'\r', buf).all(|i| buf.get(i + 1) == Some(&b'\n'))
                {
                    let bom = buf.len() - raw.len();
                    let mut starts = finder.find_iter(raw.as_bytes());
                    let Some(first) = starts.next() else {
                        return Ok(None);
                    };
                    let mut count = 0;
                    let mut at = Vec::new();
                    let mut changed = Vec::new();
                    let want_lines = need_changed();
                    let (mut line, mut last) = (1, 0);
                    for start in std::iter::once(first).chain(starts) {
                        count += 1;
                        if count <= APPLIED_LINES && (expect || want_lines) {
                            line += count_newlines(&raw[last..start]);
                            last = start;
                            if expect {
                                at.push(line);
                            }
                            if want_lines {
                                changed.push(line);
                            }
                        }
                    }
                    return Ok(Some(Scanned {
                        unchanged: None,
                        doc: (count <= limit).then(|| Replacement::Literal {
                            original: buf.to_vec(),
                            first: first + bom,
                            count,
                            finder,
                            insert: replacement,
                        }),
                        count,
                        lines: Vec::new(),
                        at,
                        changed,
                    }));
                }
                !buf.starts_with(&[0xef, 0xbb, 0xbf]) || finder.find(raw.as_bytes()).is_some()
            }
            _ => {
                if raw.contains("\r\n") {
                    matcher.is_match_str(&raw.replace("\r\n", "\n"))
                } else {
                    matcher.is_match_str(raw)
                }
            }
        };
        if !found {
            return Ok(None);
        }
    }
    let mut doc = Document::from_bytes(path, buf.to_vec())?;
    let spans = lang
        .map(|l| non_code_spans(&doc.text, l))
        .unwrap_or_default();
    if !apply {
        return Ok(scan_dry_run(&doc.text, matcher, expect, &spans));
    }
    let want_changed = need_changed();
    let Some((count, at, changed)) = apply_to_doc(
        &mut doc,
        matcher,
        replacement,
        expect,
        want_changed,
        limit,
        &spans,
    ) else {
        return Ok(None);
    };
    Ok(Some(Scanned {
        unchanged: None,
        doc: (count <= limit).then_some(Replacement::Ready(doc)),
        count,
        lines: Vec::new(),
        at,
        changed,
    }))
}

#[cfg(test)]
mod line_list_tests {
    use super::{
        apply_to_doc, line_list, non_code_spans, replace_code_only, CodeLang, ReplaceMatcher,
    };
    use crate::files::Document;

    #[test]
    fn names_each_line_once_and_says_when_there_are_more_matches() {
        assert_eq!(line_list(&[4], 1), "line 4");
        assert_eq!(line_list(&[2, 3, 3], 3), "lines 2 and 3");
        assert_eq!(line_list(&[4, 9, 12], 8), "first at lines 4, 9 and 12");
        assert_eq!(line_list(&[7, 7, 7], 5), "first at line 7");
    }

    #[test]
    fn single_pass_apply_tracks_line_shifts_for_literal_and_regex() {
        let mut doc = Document::new("a\nfoo\nb\nfoo\nfoo\nfoo\n".into());
        let matcher = ReplaceMatcher::new("foo", "x\ny", false).unwrap();
        let (count, at, changed) =
            apply_to_doc(&mut doc, &matcher, "x\ny", true, true, 4, &[]).unwrap();
        assert_eq!(count, 4);
        assert_eq!(at, vec![2, 4, 5]);
        assert_eq!(changed, vec![2, 5, 7]);
        assert_eq!(doc.text, "a\nx\ny\nb\nx\ny\nx\ny\nx\ny\n");

        let mut doc = Document::new("v1\nv2\nv3\n".into());
        let matcher = ReplaceMatcher::new(r"v(\d+)", "n$1\n+", true).unwrap();
        let (count, at, changed) =
            apply_to_doc(&mut doc, &matcher, "n$1\n+", true, true, 3, &[]).unwrap();
        assert_eq!(count, 3);
        assert_eq!(at, vec![1, 2, 3]);
        assert_eq!(changed, vec![1, 3, 5]);
        assert_eq!(doc.text, "n1\n+\nn2\n+\nn3\n+\n");
    }

    #[test]
    fn code_only_handles_rust_lifetimes_raw_strings_chars_and_nested_comments() {
        let src = concat!(
            "// foo in line comment\n",
            "/* outer /* inner foo */ still foo */\n",
            "fn f<'a>(foo: &'a str, s: &'static str) -> &'a str {\n",
            "    let raw = r#\"foo \"nested\" 'a \"#;\n",
            "    let raw2 = br##\"foo \"# still raw\"##;\n",
            "    let c = 'f';\n",
            "    let esc = '\\'';\n",
            "    let msg = \"foo in string\";\n",
            "    let _ = (raw, raw2, c, esc, msg, s);\n",
            "    foo\n",
            "}\n",
        );
        let spans = non_code_spans(src, CodeLang::Rust);
        let mut doc = Document::new(src.into());
        let matcher = ReplaceMatcher::new("foo", "bar", false).unwrap();
        let (count, _, _) =
            apply_to_doc(&mut doc, &matcher, "bar", false, false, 100, &spans).unwrap();
        assert_eq!(count, 2);
        assert!(doc.text.contains("// foo in line comment\n"));
        assert!(doc.text.contains("/* outer /* inner foo */ still foo */\n"));
        assert!(doc
            .text
            .contains("fn f<'a>(bar: &'a str, s: &'static str) -> &'a str {"));
        assert!(doc.text.contains("r#\"foo \"nested\" 'a \"#"));
        assert!(doc.text.contains("br##\"foo \"# still raw\"##"));
        assert!(doc.text.contains("\"foo in string\""));
        assert!(doc.text.ends_with("    bar\n}\n"));
    }

    #[test]
    fn code_only_handles_js_ts_comments_strings_and_template_expressions() {
        let src = concat!(
            "// foo comment\n",
            "/* block foo */\n",
            "const a = \"foo\";\n",
            "const b = 'foo';\n",
            "const c = `prefix foo ${foo + `inner foo ${foo}`} suffix foo`;\n",
            "export const out = foo;\n",
        );
        let spans = non_code_spans(src, CodeLang::JsTs { jsx: false });
        let mut doc = Document::new(src.into());
        let matcher = ReplaceMatcher::new("foo", "bar", false).unwrap();
        let (count, _, _) =
            apply_to_doc(&mut doc, &matcher, "bar", false, false, 100, &spans).unwrap();
        assert_eq!(count, 3);
        assert!(doc.text.contains("// foo comment\n"));
        assert!(doc.text.contains("/* block foo */\n"));
        assert!(doc.text.contains("const a = \"foo\";\n"));
        assert!(doc.text.contains("const b = 'foo';\n"));
        assert!(doc
            .text
            .contains("const c = `prefix foo ${bar + `inner foo ${bar}`} suffix foo`;\n"));
        assert!(doc.text.contains("export const out = bar;\n"));
    }

    #[test]
    fn regex_literals_division_and_interpolated_python() {
        for (lang, src, expected) in [
            (
                CodeLang::JsTs { jsx: true },
                r"const x = /foo[a/b]\/foo/gi; foo / foo / 2; return /foo/;",
                r"const x = /foo[a/b]\/foo/gi; bar / bar / 2; return /foo/;",
            ),
            (
                CodeLang::Python,
                r#"foo = rf"{{foo}} {foo!r:foo>{foo}} {foo['foo']} {f'{foo}'}""#,
                r#"bar = rf"{{foo}} {bar!r:foo>{bar}} {bar['foo']} {f'{bar}'}""#,
            ),
            (
                CodeLang::Python,
                "F\"\"\"foo {foo + 1}\"\"\"",
                "F\"\"\"foo {bar + 1}\"\"\"",
            ),
        ] {
            let mut doc = Document::new(src.into());
            let matcher = ReplaceMatcher::new("foo", "bar", false).unwrap();
            apply_to_doc(
                &mut doc,
                &matcher,
                "bar",
                false,
                false,
                100,
                &non_code_spans(src, lang),
            )
            .unwrap();
            assert_eq!(doc.text, expected);
        }
    }

    #[test]
    fn an_apostrophe_in_text_hides_no_code() {
        let path = |name: &str| CodeLang::from_path(std::path::Path::new(name)).unwrap();
        for (name, text, expected) in [
            (
                "a.yml",
                "title: Don't panic\nfoo: 'it''s foo' # foo\nn: \"foo\n  foo\"\nfoo: [ 'foo', foo ]\n",
                "title: Don't panic\nbar: 'it''s foo' # foo\nn: \"foo\n  foo\"\nbar: [ 'foo', bar ]\n",
            ),
            (
                "a.yaml",
                "run: |\n  don't foo\n  echo 'foo' foo \"foo\"\n'foo': !t 'foo\n  foo'\nfoo: x\n",
                "run: |\n  don't bar\n  echo 'foo' bar \"foo\"\n'foo': !t 'foo\n  foo'\nbar: x\n",
            ),
            (
                "a.sh",
                "echo it\\'s foo\nx=$'it\\'s foo' foo\ncat <<-'EOF' | f 'foo'\n\tDon't\n\tEOF\nfoo 'foo\nfoo' $((1<<2)) foo\n",
                "echo it\\'s bar\nx=$'it\\'s foo' bar\ncat <<-'EOF' | f 'foo'\n\tDon't\n\tEOF\nbar 'foo\nfoo' $((1<<2)) bar\n",
            ),
            // A block of YAML is a script most of the time.
            (
                "a.yml",
                "- run: |  # foo\n    cut -d'/' -f3 foo | sed 's/a/foo/'\n    y=$a'/'; foo 'foo'\n  foo: x\n",
                "- run: |  # foo\n    cut -d'/' -f3 bar | sed 's/a/foo/'\n    y=$a'/'; bar 'foo'\n  bar: x\n",
            ),
            (
                "a.yml",
                "run: >-\n  [ \"$(node -p \"require('./${f}').foo\")\" = \"${v}\" ] || { echo foo \"foo\"; }\nfoo: 1\n",
                "run: >-\n  [ \"$(node -p \"require('./${f}').foo\")\" = \"${v}\" ] || { echo bar \"foo\"; }\nbar: 1\n",
            ),
            (
                "a.yml",
                "a:\n  - |\n    jq '\n    foo '\n\n    foo --body \"done\n    foo\"\n    cat <<X\n    it's\n    X\n    foo 'foo'\n  - foo\n",
                "a:\n  - |\n    jq '\n    foo '\n\n    bar --body \"done\n    foo\"\n    cat <<X\n    it's\n    X\n    bar 'foo'\n  - bar\n",
            ),
            (
                "a.yml",
                "run: cut -d'/' -f foo | sed 's/foo/'\nt: users' foo, John's foo\nx: a | b > foo\n",
                "run: cut -d'/' -f bar | sed 's/foo/'\nt: users' bar, John's bar\nx: a | b > bar\n",
            ),
            (
                "a.sh",
                "cat <<'!'\nit's\n!\nfoo\necho 'foo' foo\ncat <<'  END'\n'\n  END\nfoo\n",
                "cat <<'!'\nit's\n!\nbar\necho 'foo' bar\ncat <<'  END'\n'\n  END\nbar\n",
            ),
            (
                "a.sh",
                "x=$((a << n)); y='foo'\necho 'foo' # foo\nn\n((foo<<1)); (foo; b) 'foo'\n",
                "x=$((a << n)); y='foo'\necho 'foo' # foo\nn\n((bar<<1)); (bar; b) 'foo'\n",
            ),
            (
                "a.sh",
                "git commit -m \"$(cat <<'EOF'\nit's \"foo\" foo\nEOF\n)\" foo\necho \"foo $(foo \"foo\" (foo)) foo\" foo\n",
                "git commit -m \"$(cat <<'EOF'\nit's \"foo\" bar\nEOF\n)\" bar\necho \"foo $(bar \"foo\" (bar)) foo\" bar\n",
            ),
            (
                "a.sh",
                "echo \"foo $(foo\" foo\necho 'foo' \"foo\" foo\n",
                "echo \"foo $(foo\" bar\necho 'foo' \"foo\" bar\n",
            ),
            (
                "a.cpp",
                "int a = 1'000 + foo; auto h = 0xAB'CD; char c = 'f', d = L'f'; foo(\"foo\");",
                "int a = 1'000 + bar; auto h = 0xAB'CD; char c = 'f', d = L'f'; bar(\"foo\");",
            ),
            (
                "a.cs",
                "var a = \"\"\"\n  \"foo\" foo\n  \"\"\"; foo(\"\"); b = $@\"foo\\\"; c = @$\"foo\\\"; foo();",
                "var a = \"\"\"\n  \"foo\" foo\n  \"\"\"; bar(\"\"); b = $@\"foo\\\"; c = @$\"foo\\\"; bar();",
            ),
            (
                "a.rb",
                "foo 'foo'\n# foo\n?' ; foo\n",
                "bar 'foo'\n# foo\n?' ; bar\n",
            ),
            (
                "a.php",
                "$a = 'foo\nfoo'; foo\nfoo",
                "$a = 'foo\nbar'; foo\nbar",
            ),
        ] {
            let mut doc = Document::new(text.into());
            let matcher = ReplaceMatcher::new("foo", "bar", false).unwrap();
            let spans = non_code_spans(text, path(name));
            apply_to_doc(&mut doc, &matcher, "bar", false, false, 100, &spans).unwrap();
            assert_eq!(doc.text, expected, "{name}");
        }
    }

    #[test]
    fn code_only_stays_fast_on_odd_texts() {
        for (name, part) in [
            ("a.sh", "echo $((1<<n)) foo\n"),
            ("a.sh", "cat <<n\n"),
            ("a.sh", "\"$("),
            ("a.sh", "(("),
            ("a.sh", "a'b"),
            ("a.yml", "a'b"),
            ("a.yml", ": | "),
            ("a.yml", "- \"x\" y\n"),
            ("a.yml", "a: |\n  \"$(\n"),
            ("a.cpp", "1'"),
            ("a.tsx", "x = <a>{"),
            ("a.tsx", "(<a<"),
            ("a.ts", "=/["),
            ("a.ts", "(/"),
            ("a.tsx", "(<a b={/["),
        ] {
            let text = part.repeat(500_000 / part.len());
            let lang = CodeLang::from_path(std::path::Path::new(name)).unwrap();
            let started = std::time::Instant::now();
            non_code_spans(&text, lang);
            let took = started.elapsed();
            assert!(took.as_secs() < 10, "{name} {part:?}: {took:?}");
        }
    }

    #[test]
    fn code_only_handles_python_docstrings_comments_and_strings() {
        let src = concat!(
            "# foo in comment\n",
            "def foo(x):\n",
            "    \"\"\"docstring mentioning foo\n",
            "    and another foo\"\"\"\n",
            "    s = '''single triple foo'''\n",
            "    a = \"foo\"\n",
            "    b = 'foo'\n",
            "    return foo(x)\n",
        );
        let spans = non_code_spans(src, CodeLang::Python);
        let mut doc = Document::new(src.into());
        let matcher = ReplaceMatcher::new("foo", "bar", false).unwrap();
        let (count, _, _) =
            apply_to_doc(&mut doc, &matcher, "bar", false, false, 100, &spans).unwrap();
        assert_eq!(count, 2);
        assert!(doc.text.contains("# foo in comment\n"));
        assert!(doc.text.contains("def bar(x):\n"));
        assert!(doc
            .text
            .contains("\"\"\"docstring mentioning foo\n    and another foo\"\"\""));
        assert!(doc.text.contains("'''single triple foo'''"));
        assert!(doc.text.contains("a = \"foo\"\n"));
        assert!(doc.text.contains("b = 'foo'\n"));
        assert!(doc.text.contains("return bar(x)\n"));
    }

    #[test]
    fn code_only_handles_sql_comments_and_quoted_strings() {
        let src = concat!(
            "-- foo line comment\n",
            "/* foo block comment */\n",
            "SELECT foo, 'foo''s value', \"foo\" FROM foo WHERE x = 'foo';\n",
        );
        let spans = non_code_spans(src, CodeLang::Sql);
        let mut doc = Document::new(src.into());
        let matcher = ReplaceMatcher::new("foo", "bar", false).unwrap();
        let (count, _, _) =
            apply_to_doc(&mut doc, &matcher, "bar", false, false, 100, &spans).unwrap();
        assert_eq!(count, 2);
        assert!(doc.text.contains("-- foo line comment\n"));
        assert!(doc.text.contains("/* foo block comment */\n"));
        assert!(doc
            .text
            .contains("SELECT bar, 'foo''s value', \"foo\" FROM bar WHERE x = 'foo';\n"));
    }

    #[test]
    fn code_only_handles_dollar_quotes_and_percent_literals() {
        let renamed = |src: &str, lang| {
            let mut doc = Document::new(src.into());
            let matcher = ReplaceMatcher::new("foo", "bar", false).unwrap();
            let spans = non_code_spans(src, lang);
            apply_to_doc(&mut doc, &matcher, "bar", false, false, 100, &spans).unwrap();
            doc.text.to_string()
        };
        for (src, expected) in [
            ("SELECT foo, $$foo$$, foo;", "SELECT bar, $$foo$$, bar;"),
            ("SELECT $a$foo $$ foo$a$, foo;", "SELECT $a$foo $$ foo$a$, bar;"),
            // The body of a function is code, and its strings are not.
            (
                "CREATE FUNCTION f() RETURNS int AS $$ SELECT foo, 'foo' $$ LANGUAGE sql; SELECT $$foo$$, foo;",
                "CREATE FUNCTION f() RETURNS int AS $$ SELECT bar, 'foo' $$ LANGUAGE sql; SELECT $$foo$$, bar;",
            ),
            (
                "DO LANGUAGE plpgsql $x$ BEGIN PERFORM foo($$foo$$); END $x$; SELECT foo",
                "DO LANGUAGE plpgsql $x$ BEGIN PERFORM bar($$foo$$); END $x$; SELECT bar",
            ),
            ("SELECT foo WHERE a = $1 AND b = $2 AND foo", "SELECT bar WHERE a = $1 AND b = $2 AND bar"),
            ("SELECT foo, $$foo", "SELECT bar, $$bar"),
        ] {
            assert_eq!(renamed(src, CodeLang::Sql), expected);
        }
        for (src, expected) in [
            (
                "foo = %q(foo (foo) \\) foo) + foo",
                "bar = %q(foo (foo) \\) foo) + bar",
            ),
            ("foo = %w[foo é foo]; foo", "bar = %w[foo é foo]; bar"),
            ("puts %(foo), %|foo|, foo", "puts %(foo), %|foo|, bar"),
            (
                "x = foo % foo; y = foo%(foo); z = 5 %foo",
                "x = bar % bar; y = bar%(bar); z = 5 %bar",
            ),
            ("x = %q(foo", "x = %q(bar"),
        ] {
            assert_eq!(renamed(src, CodeLang::Ruby), expected);
        }
    }

    #[test]
    fn code_only_preserves_crlf_and_respects_dry_run_vs_apply() {
        let dir = tempfile::tempdir().unwrap();
        let rs_file = dir.path().join("sample.rs");
        let unknown_file = dir.path().join("notes.unknownext");
        let original_rs =
            "// foo comment\r\nfn work<'a>(foo: &'a str) -> &'a str {\r\n    let s = \"foo\";\r\n    let _ = s;\r\n    foo\r\n}\r\n";
        let original_unknown = "// foo\r\nfoo\r\n";
        std::fs::write(&rs_file, original_rs.as_bytes()).unwrap();
        std::fs::write(&unknown_file, original_unknown.as_bytes()).unwrap();

        let paths = vec![rs_file.clone(), unknown_file.clone()];
        let mut inv = crate::governance::Invocation::new(std::time::Instant::now());

        // Dry run: counts code matches (2 in .rs + 2 in unknown fallback = 4), writes nothing.
        let dry = replace_code_only(
            "foo",
            "bar",
            &paths,
            false,
            false,
            #[cfg(bykit_bench)]
            false,
            100,
            Some(4),
            false,
            false,
            &mut inv,
        )
        .unwrap();
        assert_eq!(dry.total, Some(4));
        assert_eq!(std::fs::read(&rs_file).unwrap(), original_rs.as_bytes());
        assert_eq!(
            std::fs::read(&unknown_file).unwrap(),
            original_unknown.as_bytes()
        );

        // Apply: updates only code in .rs, preserves exact CRLF bytes, falls back on unknown ext.
        let applied = replace_code_only(
            "foo",
            "bar",
            &paths,
            false,
            true,
            #[cfg(bykit_bench)]
            false,
            100,
            Some(4),
            false,
            false,
            &mut inv,
        )
        .unwrap();
        assert_eq!(applied.total, Some(4));
        let expected_rs =
            "// foo comment\r\nfn work<'a>(bar: &'a str) -> &'a str {\r\n    let s = \"foo\";\r\n    let _ = s;\r\n    bar\r\n}\r\n";
        let expected_unknown = "// bar\r\nbar\r\n";
        assert_eq!(std::fs::read(&rs_file).unwrap(), expected_rs.as_bytes());
        assert_eq!(
            std::fs::read(&unknown_file).unwrap(),
            expected_unknown.as_bytes()
        );
    }

    #[test]
    fn code_only_handles_go_raw_strings_and_regex_captures() {
        let src = concat!(
            "// item_1 in comment\n",
            "const raw = `item_1\n",
            "item_2`;\n",
            "const quoted = \"item_3\";\n",
            "var x = item_4 + item_5\n",
        );
        let spans = non_code_spans(src, CodeLang::Go);
        let mut doc = Document::new(src.into());
        let matcher = ReplaceMatcher::new(r"item_(\d+)", "elem_$1", true).unwrap();
        let (count, _, _) =
            apply_to_doc(&mut doc, &matcher, "elem_$1", false, false, 100, &spans).unwrap();
        assert_eq!(count, 2);
        assert!(doc.text.contains("// item_1 in comment\n"));
        assert!(doc.text.contains("`item_1\nitem_2`"));
        assert!(doc.text.contains("\"item_3\""));
        assert!(doc.text.contains("var x = elem_4 + elem_5\n"));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn replace(
    pattern: &str,
    replacement: &str,
    paths: &[PathBuf],
    regex: bool,
    apply: bool,
    #[cfg(bykit_bench)] bench_in_place: bool,
    max: usize,
    expect: Option<usize>,
    all: bool,
    quiet: bool,
    invocation: &mut crate::governance::Invocation,
) -> Result<Body> {
    replace_inner(
        pattern,
        replacement,
        paths,
        regex,
        apply,
        false,
        #[cfg(bykit_bench)]
        bench_in_place,
        max,
        expect,
        all,
        quiet,
        invocation,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn replace_code_only(
    pattern: &str,
    replacement: &str,
    paths: &[PathBuf],
    regex: bool,
    apply: bool,
    #[cfg(bykit_bench)] bench_in_place: bool,
    max: usize,
    expect: Option<usize>,
    all: bool,
    quiet: bool,
    invocation: &mut crate::governance::Invocation,
) -> Result<Body> {
    replace_inner(
        pattern,
        replacement,
        paths,
        regex,
        apply,
        true,
        #[cfg(bykit_bench)]
        bench_in_place,
        max,
        expect,
        all,
        quiet,
        invocation,
    )
}

#[allow(clippy::too_many_arguments)]
fn replace_inner(
    pattern: &str,
    replacement: &str,
    paths: &[PathBuf],
    regex: bool,
    apply: bool,
    code_only: bool,
    #[cfg(bykit_bench)] bench_in_place: bool,
    max: usize,
    expect: Option<usize>,
    all: bool,
    quiet: bool,
    invocation: &mut crate::governance::Invocation,
) -> Result<Body> {
    if pattern.is_empty() {
        return Err(input("pattern must not be empty"));
    }
    let matcher = ReplaceMatcher::new(pattern, replacement, regex)?;
    let mut documents = BTreeMap::new();
    let mut previews = Vec::new();
    let mut matches = 0;
    let mut files = 0;
    // `name: count (lines ...)` for each file, for an --expect that is not met.
    let mut places = Vec::new();
    // Files that hold a match and cannot be edited as text, with the reason.
    let mut unchanged: Vec<(String, &str)> = Vec::new();
    if apply {
        invocation.check_paths(
            paths
                .iter()
                .filter(|path| path.exists())
                .map(PathBuf::as_path),
        )?;
    }
    let matched_files = std::sync::atomic::AtomicUsize::new(0);
    let planned = std::sync::atomic::AtomicUsize::new(0);
    let limit = max.min(expect.unwrap_or(max));
    let scan_one = |path: &Path, buf: &mut Vec<u8>| -> Result<Option<Scanned>> {
        read_into(path, buf)?;
        let scanned = scan_bytes(
            path,
            buf,
            &matcher,
            replacement,
            apply,
            code_only,
            expect.is_some(),
            || !quiet && (all || matched_files.load(Ordering::Relaxed) < APPLIED_SHOWN),
            limit.saturating_sub(planned.load(Ordering::Relaxed)),
        )?;
        if let Some(hit) = scanned.as_ref().filter(|hit| hit.unchanged.is_none()) {
            matched_files.fetch_add(1, Ordering::Relaxed);
            if apply {
                planned.fetch_add(hit.count, Ordering::Relaxed);
            }
        }
        Ok(scanned)
    };
    let plan = WalkPlan::new(paths, &[], &[])?;
    let (scanned_files, skipped): (Vec<(PathBuf, Result<Scanned>)>, Skipped) =
        if let [(_, is_dir)] = plan.roots.as_slice() {
            let is_dir = *is_dir;
            let below = Mutex::new(Skipped::default());
            let raw = collect_walk(&plan, None, Some(&below), REPLACE_WORKERS, || {
                let mut buf = Vec::new();
                move |path: &Path| match scan_one(path, &mut buf) {
                    Ok(Some(scanned)) => Ok(Some((path.to_path_buf(), Ok(scanned)))),
                    Ok(None) => Ok(None),
                    Err(e) => Ok(Some((path.to_path_buf(), Err(e)))),
                }
            })?;
            let skipped = below.into_inner().unwrap();
            let mut dirs: HashMap<PathBuf, PathBuf> = HashMap::new();
            let mut items = Vec::with_capacity(raw.len());
            for (path, result) in raw {
                let full = if is_dir {
                    match (path.parent(), path.file_name()) {
                        (Some(parent), Some(name)) => {
                            let parent = if parent.as_os_str().is_empty() {
                                Path::new(".")
                            } else {
                                parent
                            };
                            if !dirs.contains_key(parent) {
                                dirs.insert(parent.to_path_buf(), std::fs::canonicalize(parent)?);
                            }
                            dirs[parent].join(name)
                        }
                        _ => std::fs::canonicalize(&path)?,
                    }
                } else {
                    std::fs::canonicalize(&path)?
                };
                items.push((full, result));
            }
            items.sort_unstable_by(|a, b| a.0.cmp(&b.0));
            (items, skipped)
        } else {
            let (paths, skipped) = canonical_files(paths)?;
            let paths: Vec<PathBuf> = paths.into_iter().collect();
            let results = in_parallel(paths.iter().collect(), |p| {
                let mut buf = Vec::new();
                scan_one(p, &mut buf)
            });
            let items = paths
                .into_iter()
                .zip(results)
                .filter_map(|(path, res)| match res {
                    Ok(Some(scanned)) => Some((path, Ok(scanned))),
                    Ok(None) => None,
                    Err(e) => Some((path, Err(e))),
                })
                .collect();
            (items, skipped)
        };
    // Whether a broken ignore rule may apply to a file with a match.
    let mut unsure = false;
    let over_limit = planned.into_inner() > limit;
    let mut rejected_paths = Vec::new();
    // Same text as files::display, resolved at most once and only when file lines are formatted.
    let cwd: OnceCell<PathBuf> = OnceCell::new();
    // Results are in sorted canonical path order, so output and the first reported error match a serial scan.
    let shown_name = |path: &Path| {
        let cwd = cwd.get_or_init(|| {
            std::env::current_dir()
                .and_then(std::fs::canonicalize)
                .unwrap_or_default()
        });
        path.strip_prefix(cwd)
            .unwrap_or(path)
            .display()
            .to_string()
            .replace(std::path::MAIN_SEPARATOR, "/")
    };
    for (path, scanned) in scanned_files {
        let scanned = scanned?;
        if let Some(why) = scanned.unchanged {
            unchanged.push((shown_name(&path), why));
            continue;
        }
        matches += scanned.count;
        files += 1;
        unsure |= skipped.may_apply(&path);
        let show = !quiet && (!apply || all || files <= APPLIED_SHOWN);
        let diagnostic = expect.is_some() && files <= EXPECT_SHOWN;
        if show || diagnostic {
            let name = shown_name(&path);
            let count = scanned.count;
            if diagnostic {
                places.push(format!(
                    "{name}: {count} ({})",
                    line_list(&scanned.at, count)
                ));
            }
            if show {
                if apply {
                    // An applied run lists one line per file, not the replaced text, and only
                    // for small edits (<= APPLIED_SHOWN) unless --all: another page would run
                    // the replace again.
                    previews.push(format!(
                        "{name}: {count} ({})",
                        line_list(&scanned.changed, count)
                    ));
                } else {
                    previews.push(format!("{name} ({})", plural(count, "match")));
                }
                previews.extend(scanned.lines);
            }
        }
        if apply {
            if over_limit {
                rejected_paths.push(path);
            } else {
                documents.insert(path, scanned.doc.expect("validated replacement"));
            }
        }
    }
    if let Some(expected) = expect.filter(|&expected| expected != matches) {
        let more = files - places.len();
        if more > 0 {
            places.push(format!("and {}", plural(more, "more file")));
        }
        places.extend(unchanged_note(&unchanged));
        return Err(crate::Error {
            reason: Some("changed"),
            ..failed(format!(
                "{} in {}, expected {expected}; nothing written{}",
                plural(matches, "match"),
                plural(files, "file"),
                places
                    .iter()
                    .map(|p| format!(
                        "
{p}"
                    ))
                    .collect::<String>()
            ))
        });
    }
    if apply {
        // Every path in `documents` has been canonicalized.
        if matches > max {
            invocation.check_resolved_paths(rejected_paths.iter().map(PathBuf::as_path))?;
            return Err(input(format!(
                "{} exceeds --max {max}; nothing written",
                plural(matches, "match")
            )));
        }
        invocation.check_resolved_paths(documents.keys().map(PathBuf::as_path))?;
        if let (true, Some(note)) = (unsure, skipped.note()) {
            return Err(failed(format!(
                "{note}; it may apply to files with matches, so nothing was written"
            )));
        }
        #[cfg(bykit_bench)]
        let commit_replacements = if bench_in_place {
            crate::files::overwrite_fixture
        } else {
            commit_replacements
        };
        commit_replacements(&documents)?;
    }
    let note = skipped.note().map(|note| {
        let refused = if unsure { "; --apply refuses" } else { "" };
        format!("({note}{refused})")
    });
    let fields = (!unchanged.is_empty()).then(|| {
        let mut fields = serde_json::Map::new();
        let listed: Vec<_> = unchanged
            .iter()
            .take(UNCHANGED_SHOWN)
            .map(|(path, why)| serde_json::json!({"path": path, "why": why}))
            .collect();
        fields.insert("notChanged".into(), listed.into());
        fields.insert("notChangedFiles".into(), unchanged.len().into());
        fields
    });
    let note: Vec<String> = note.into_iter().chain(unchanged_note(&unchanged)).collect();
    if matches == 0 {
        let lines: Vec<String> = std::iter::once("0 matches".into()).chain(note).collect();
        return Ok(Body {
            text: lines.join("\n"),
            fields,
            ..Default::default()
        });
    }
    let header = format!(
        "{} in {}{}",
        plural(matches, "match"),
        plural(files, "file"),
        if apply { " (applied)" } else { " (dry run)" }
    );
    if apply && !quiet && !all && files > APPLIED_SHOWN {
        previews.clear();
    }
    // The totals head every page, so no reader needs `| tail` to see them.
    Ok(Body {
        text: note
            .into_iter()
            .chain(previews)
            .collect::<Vec<_>>()
            .join("\n"),
        summary: Some(header),
        summary_first: true,
        total: Some(matches),
        fields,
        ..Default::default()
    })
}

/// Files that `replace` names when it cannot edit them; the rest are counted.
const UNCHANGED_SHOWN: usize = 10;

/// The line about the files that hold a match and were not changed, if there are any.
fn unchanged_note(files: &[(String, &str)]) -> Option<String> {
    if files.is_empty() {
        return None;
    }
    let mut listed: Vec<String> = files
        .iter()
        .take(UNCHANGED_SHOWN)
        .map(|(path, why)| format!("{path} ({why})"))
        .collect();
    if files.len() > UNCHANGED_SHOWN {
        listed.push(format!("and {} more", files.len() - UNCHANGED_SHOWN));
    }
    Some(format!(
        "not changed: {} {} binary or not UTF-8: {}",
        plural(files.len(), "matching file"),
        if files.len() == 1 { "is" } else { "are" },
        listed.join(", ")
    ))
}

struct Scanned<'a> {
    /// Why a file that holds a match cannot be edited; it then has no other fields.
    unchanged: Option<&'static str>,
    /// The replaced document, kept only for an applied run.
    doc: Option<Replacement<'a>>,
    count: usize,
    lines: Vec<String>,
    /// The lines of the first matches, and of their replacements in the replaced text.
    at: Vec<usize>,
    changed: Vec<usize>,
}

/// Walked files as sorted, deduplicated canonical paths, so overlapping roots name each file once.
/// Each directory is canonicalized once and the file name joined on: the walk never follows links,
/// so a file below a root is a plain file whose own name needs no resolving. A file passed as a
/// root may be a link, so any walked path sharing a file root's name is canonicalized in full.
/// Also returns the broken ignore rules at or below the roots.
fn canonical_files(roots: &[PathBuf]) -> Result<(BTreeSet<PathBuf>, Skipped)> {
    let file_roots: HashSet<&OsStr> = roots
        .iter()
        .filter(|p| p.is_file())
        .filter_map(|p| p.file_name())
        .collect();
    let mut dirs: HashMap<PathBuf, PathBuf> = HashMap::new();
    let mut canonical = BTreeSet::new();
    let (paths, skipped) = walk(roots)?;
    for path in paths {
        let full = match (path.parent(), path.file_name()) {
            (Some(parent), Some(name)) if !file_roots.contains(name) => {
                let parent = if parent.as_os_str().is_empty() {
                    Path::new(".")
                } else {
                    parent
                };
                if !dirs.contains_key(parent) {
                    dirs.insert(parent.to_path_buf(), std::fs::canonicalize(parent)?);
                }
                dirs[parent].join(name)
            }
            _ => std::fs::canonicalize(&path)?,
        };
        canonical.insert(full);
    }
    Ok((canonical, skipped))
}

#[cfg(test)]
mod line_break_tests {
    use super::*;

    fn valid(pattern: &str) {
        let built = RegexMatcherBuilder::new().build(pattern);
        assert!(built.is_ok(), "{pattern:?}: {built:?}");
    }

    #[test]
    fn a_pattern_that_only_matches_with_a_line_break_needs_one() {
        for pattern in [
            "\n",
            r"a\nb",
            r"[\n]",
            r"a[\n]+b",
            r"[\x0A]",
            r"[\n&&\s]",
            r"\u000A|\U0000000A|\x{0a}",
            r"a\n{2}|b\n{1}c",
            r"a\n+?",
            r"(?:\n|[\n])x",
            r"(?<n>\n)(?P<m>a?)",
            r"(?i-s)a\nb",
            // The `x` flag, also where it starts or ends inside the pattern.
            r"(?x) a \n b",
            "(?x) a # note ) |\n \\n b",
            r"(?x) [ \n ] ",
            r"(?x) a \x 0 A",
            r"(?x) a \n { 1 , } ? b",
            r"(?x: a ) \n",
            r"(?x) a (?-x) \n",
            // Anchors that only leave room for a line break.
            r"a$\n",
            r"(?m)a$\s^b",
            r"a$\s",
            r"\s\s^b",
            r"a\z[^b]",
            // The part after a class, a boundary or a group is read as such.
            r"[A-[]\n",
            r"[]]\n",
            r"[^]]\n",
            r"[--a]\n",
            r"[a~~b]\n",
            r"[[:alpha:]-]\n",
            r"[\]\x{5d}\pL\p{Lu}]\n",
            r"\b{end}\n",
            r"(a|(b|c)?)\n",
            "a\\\nb",
            // Word boundaries that only leave room for a line break.
            r"foo\b\n?bar",
            r"a\b[\nb]c",
            r"a\b[\w\n]c",
            r"a\b(?:b|\n)c",
            r"a\b\n{0,500}b",
            r"(?:a\b\n?){2}",
            r"(?:a\b\n?){2,900}",
            r"\.\B\n*a",
            r"a\>\n?b",
            r"a\n?\<b",
            r"a\b{end}\n?b",
            r"a\n?\b{start}b",
            r"\.\b{end-half}\n?b",
            r"a\n?\b{start-half}b",
            r"\u00e9\b\n?\u{e9}",
            "\u{e9}\\b\\n?\u{e9}",
        ] {
            valid(pattern);
            assert!(needs_line_break(pattern), "{pattern:?}");
        }
    }

    #[test]
    fn a_pattern_that_can_match_within_a_line_or_nowhere_needs_none() {
        for pattern in [
            "",
            r"\s",
            r"[^a]",
            r"a|\n",
            r"a|b\n",
            r"(\n|a)b",
            r"(?:\na)?b",
            r"a\n*",
            r"a\n{0,2}b",
            r"a\n+??b",
            r"[\n\r]",
            r"[ \n]",
            r"(?s)a.b",
            r"a\\nb",
            r"a\[\n?",
            "(?x) a \n b",
            r"(?x) a \n ? b",
            r"(?x) a \n | b",
            r"[A-[]",
            r"[[:alpha:]\n]",
            "^$",
            "$^",
            r"^\s*$",
            r"\ba\b$",
            r"(^|a)b($|c)",
            // A lone `\r` is a line break here.
            r"(?R)a$\s^b",
            // These match nothing at all.
            "a^b",
            "a$b",
            r"a$\S",
            r"\b{start}\n",
            r"foo\bbar\n",
            r"[a&&b]\n",
            r"(?:a\b){2}\n",
            // Word boundaries with room for other characters.
            r"foo\b\s?bar",
            r"foo\b\W*bar",
            r"a\b[\n.]b",
            r"a\b\n{0,500}\.",
            r"(?:a\b\n?){1,900}",
            r"(?s)a\b.b",
            r"\bfoo\b|\n",
            r"\b{start-half}a\b{end-half}\n?",
            r"\Ba\B\n?",
            r"(?i)a(?:[K&&k]|\n)\b",
            // Here, only ASCII characters are parts of words.
            r"(?-u:a\b)[\n\x{e9}]c",
        ] {
            valid(pattern);
            assert!(!needs_line_break(pattern), "{pattern:?}");
        }
    }

    #[test]
    fn a_counted_repeat_is_the_same_as_writing_it_out() {
        let word = one(1 << WORD);
        let end = place(|before, after| (before == WORD) != (after == WORD));
        let part = either(then(word, end), one(1 << BREAK));
        let mut written_out = nothing();
        for count in 0..40 {
            assert_eq!(times(part, count), written_out, "{count}");
            written_out = then(written_out, part);
        }
    }
}

#[cfg(test)]
mod claim_tests {
    use super::*;

    #[test]
    fn deadline_stops_only_at_batch_boundaries() {
        for expire_after in [0, 1, 5, 8, 9, 15, 16, 20] {
            let claims = Claims::default();
            let mut calls = 0;
            let mut claimed = Vec::new();
            // The clock reads "expired" from the Nth consultation onwards, whenever it is asked.
            loop {
                calls += 1;
                match claims.claim(100, || calls > expire_after) {
                    Some(i) => claimed.push(i),
                    None => break,
                }
            }
            assert_eq!(claimed, (0..claimed.len()).collect::<Vec<_>>());
            assert_eq!(
                claimed.len() % BATCH_CHUNKS,
                0,
                "expire_after {expire_after}"
            );
            assert!(claimed.len() >= BATCH_CHUNKS);
            assert!(claims.stopped());
        }
    }

    #[test]
    fn finishing_the_scan_is_not_a_stop() {
        let claims = Claims::default();
        let all: Vec<_> = std::iter::from_fn(|| claims.claim(11, || false)).collect();
        assert_eq!(all.len(), 11);
        assert!(!claims.stopped());
    }

    #[test]
    fn directory_indexes_keep_local_counts_without_per_file_names() {
        let paths = [("z", 3), ("a", 4), ("src/lib/f.rs", 8), ("src/mod.rs", 2)];
        let summary = tree_from(paths, false);
        assert!(summary.names.is_empty());
        assert!(summary.dirs["src"].names.is_empty());
        assert_eq!((summary.direct_files, summary.direct_matches), (2, 7));
        let detailed = tree_from(paths, true);
        for room in [8, 27, 55, 85, 300] {
            for files in [true, false] {
                assert_eq!(
                    index(&summary, "head", files, false, room),
                    index(&detailed, "head", files, false, room)
                );
            }
        }
        let lines = index(&detailed, "head", false, true, 300);
        assert!(
            lines.contains("src/lib/f.rs: 8\nsrc/*: 2 in 1 file\na: 4\nz: 3"),
            "{lines}"
        );
        let counts = index(&summary, "head", false, false, 300);
        assert!(
            counts.contains("src/lib/: 8 in 1 file\nsrc/*: 2 in 1 file\n./*: 7 in 2 files"),
            "{counts}"
        );
    }

    #[test]
    fn file_list_pagination_handles_69215_paths_losslessly() {
        // Synthetic reproduction of the 69,215-path (~8.98M chars) .artifacts/scratch listing.
        const TOTAL: usize = 69_215;
        let paths: Vec<(String, usize)> = (0..TOTAL)
            .map(|i| {
                let bucket = i / 1_000;
                let sub = (i / 50) % 20;
                let name = if i < 69_000 {
                    format!(
                        ".artifacts/scratch/run-2026-12-14-session-{bucket:03}/workspace-chunk-{sub:02}/generated-artifact-snapshot-record-{i:06}-payload-output-data.json"
                    )
                } else {
                    format!("src/module_{:02}/component_{i:06}.ts", i % 10)
                };
                let chars = char_len(&name);
                (name, chars)
            })
            .collect();
        let total_chars: usize =
            paths.iter().map(|(_, c)| *c).sum::<usize>() + TOTAL.saturating_sub(1);
        assert!(total_chars > 8_500_000, "raw chars: {total_chars}");

        let head = format!(
            "{} ({})",
            plural(TOTAL, "file"),
            crate::paging::approx_chars(total_chars)
        );
        let root_tree = tree_from(paths.iter().map(|(name, _)| (name.as_str(), 1)), false);
        let index_text = index(&root_tree, &head, true, false, FILE_LIST_PAGE_CHARS / 3);
        let first_cap = FILE_LIST_PAGE_CHARS
            .saturating_sub(char_len(&index_text) + 1 + 180)
            .max(500);
        let later_cap = FILE_LIST_PAGE_CHARS.saturating_sub(180).max(500);
        let rows = list_rows(&paths, false);
        let pages = file_list_pages(&rows, first_cap, later_cap);

        assert!(pages.len() > 100, "{}", pages.len());
        let (first_start, first_end) = pages[0];
        assert_eq!(first_start, 0);
        assert!(first_end > 0 && first_end <= FILE_LIST_PAGE_LINES);
        let page1_paths_chars: usize = rows[first_start..first_end]
            .iter()
            .map(|row| row.chars + 1)
            .sum();
        let page1_total_chars = char_len(&index_text) + 1 + page1_paths_chars + 120;
        assert!(
            page1_total_chars <= FILE_LIST_PAGE_CHARS + 128,
            "page 1 too big: {page1_total_chars}"
        );
        assert!(index_text.contains(".artifacts/scratch/"), "{index_text}");

        // Lossless, contiguous, duplicate-free complete recovery across all pages.
        let mut cursor = 0usize;
        for &(start, end) in &pages {
            assert_eq!(start, cursor, "gap or overlap at page boundary");
            assert!(end > start);
            assert!(end - start <= FILE_LIST_PAGE_LINES);
            cursor = end;
        }
        assert_eq!(cursor, rows.len());
        let mut listed = Vec::new();
        for row in &rows {
            assert_eq!(row.chars, char_len(&row.text));
            let (folder, names) = match row.text.split_once(' ') {
                Some((folder, names)) => (folder, names),
                None => ("", row.text.as_str()),
            };
            listed.extend(names.split(' ').map(|name| format!("{folder}{name}")));
        }
        let mut expected: Vec<&String> = paths.iter().map(|(path, _)| path).collect();
        expected.sort();
        listed.sort();
        assert!(listed.iter().eq(expected));
    }

    #[test]
    fn plain_literals_skip_ast_parser_without_changing_regex_classification() {
        assert!(!not_a_regex("useTranslation"));
        assert!(!not_a_regex("foo_bar_123"));
        assert!(not_a_regex("use("));
        assert!(not_a_regex("foo["));
        assert!(!not_a_regex("foo|bar"));
        assert_eq!(
            broken_choice("foo(|bar("),
            Some(vec!["foo(".to_owned(), "bar(".to_owned()])
        );
    }
}
