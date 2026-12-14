use crate::{
    failed,
    files::{clip, commit, display, in_parallel, Document},
    input, names,
    paging::Body,
    Result,
};
use globset::{Glob, GlobBuilder, GlobMatcher, GlobSet, GlobSetBuilder};
use grep_regex::{ErrorKind, RegexMatcherBuilder};
use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder, Sink, SinkContext, SinkMatch};
use ignore::{types::TypesBuilder, WalkBuilder, WalkState};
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
    filters: GlobSet,
    excluded: GlobSet,
    includes: GlobSet,
    globbed: bool,
    selected: Option<ignore::types::Types>,
    existing_paths: Vec<PathBuf>,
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
        if !cfg!(target_os = "linux") && !(cfg!(windows) && scan_contents) {
            return limit;
        }
        let Ok(index) = root.join(".git/index").symlink_metadata() else {
            return limit;
        };
        if !index.is_file() {
            return limit;
        }
        // For short Linux walks worker startup and the walker's idle sleeps can
        // cost more than the scan. On Windows, 16 workers kept a 4,000-file
        // search close to 24 in wall time with lower CPU and peak memory.
        // Preserve the higher concurrency for very large indexes.
        match index.len() {
            1_024..=32_768 if cfg!(target_os = "linux") => 1,
            2_097_152.. if cfg!(windows) => 24,
            262_144.. if cfg!(windows) => 16,
            _ => limit,
        }
    }

    fn new(paths: &[PathBuf], globs: &[String], types: &[String]) -> Result<Self> {
        // Globs and the names they are matched against are composed (NFC), so a typed glob also
        // finds a name that is stored decomposed.
        let glob =
            |pattern: &str| Glob::new(&names::composed(pattern)).map_err(|e| input(e.to_string()));
        let mut filters = GlobSetBuilder::new();
        let mut excluded = GlobSetBuilder::new();
        for pattern in globs {
            if let Some(pattern) = pattern.strip_prefix('!') {
                excluded.add(glob(pattern)?);
            } else {
                filters.add(glob(pattern)?);
            }
        }
        let filters = filters.build().map_err(|e| input(e.to_string()))?;
        let excluded = excluded.build().map_err(|e| input(e.to_string()))?;
        let mut includes = GlobSetBuilder::new();
        let mut roots = Vec::new();
        let mut existing_paths = Vec::new();
        for path in paths {
            if let Ok(metadata) = path.metadata() {
                roots.push((path.clone(), metadata.is_dir()));
                existing_paths.push(path.clone());
            } else if !is_missing(path) {
                includes.add(glob(&path.to_string_lossy().replace('\\', "/"))?);
            } else {
                let place = crate::files::looked_in(path);
                let name = display(path);
                return Err(input(format!("{name}: path does not exist{place}")));
            }
        }
        let includes = includes.build().map_err(|e| input(e.to_string()))?;
        let globbed = !(filters.is_empty() && excluded.is_empty() && includes.is_empty());
        if roots.is_empty() || !includes.is_empty() {
            roots.push((PathBuf::from("."), true));
        }
        // Building default file types parses hundreds of globs; skip it when no `--type` was asked.
        let selected = if types.is_empty() {
            None
        } else {
            let mut type_builder = TypesBuilder::new();
            type_builder.add_defaults();
            for name in types {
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
        })
    }

    fn builder(&self, root: &Path) -> WalkBuilder {
        let mut builder = WalkBuilder::new(root);
        // Dot directories such as .agents, .github and .claude hold real project files;
        // only the Git directory itself is skipped. .gitignore still applies.
        builder
            .require_git(false)
            .hidden(false)
            .filter_entry(|entry| entry.file_name() != ".git");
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
        if !self.excluded.is_empty()
            && (self.excluded.is_match(&name)
                || name
                    .file_name()
                    .is_some_and(|n| self.excluded.is_match(Path::new(n))))
        {
            return false;
        }
        if !self.filters.is_empty()
            && !self.filters.is_match(&name)
            && !name
                .file_name()
                .is_some_and(|n| self.filters.is_match(Path::new(n)))
        {
            return false;
        }
        if !self.includes.is_empty()
            && !self.includes.is_match(&name)
            && !self.existing_paths.iter().any(|p| path.starts_with(p))
        {
            return false;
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
    let found = Mutex::new(Vec::new());
    let error = Mutex::new(None);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(limit);
    let visit = |entry: std::result::Result<ignore::DirEntry, ignore::Error>, process: &mut F| {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) if skipped.is_some_and(|s| s.lock().unwrap().add(&e)) => return Ok(None),
            Err(e) => return Err(failed(e.to_string())),
        };
        if let (Some(below), Some(e)) = (below, entry.error()) {
            below.lock().unwrap().add_rules(entry.path(), e);
        }
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            return Ok(None);
        }
        let path = entry.path();
        let relative = path.strip_prefix(".").unwrap_or(path);
        if plan.accepts(path, relative) {
            process(relative)
        } else {
            Ok(None)
        }
    };
    for (root, directory) in &plan.roots {
        if !directory || limit == 1 {
            let mut process = worker();
            for entry in plan.builder(root).build() {
                if let Some(item) = visit(entry, &mut process)? {
                    found.lock().unwrap().push(item);
                }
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

struct Hit<T> {
    path: T,
    matches: usize,
    lines: Vec<String>,
}

/// A matching file or a directory of them, for the index of a long result.
enum Node {
    File(usize),
    Dir(Dir),
}

#[derive(Default)]
struct Dir {
    matches: usize,
    files: usize,
    /// By name, so the index lists them in path order.
    children: BTreeMap<String, Node>,
}

/// One line of the index: a file, a directory, or the files directly in a directory
/// (`dir/*`).
enum Entry<'a> {
    File(String, usize),
    Dir(String, &'a Dir),
    Here(String, &'a Dir),
}

/// The tree of matching files, from `(path, matches)` pairs.
fn tree(hits: &[(String, usize)]) -> Dir {
    let mut root = Dir::default();
    for (path, matches) in hits {
        let mut dir = &mut root;
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            dir.matches += matches;
            dir.files += 1;
            if parts.peek().is_none() {
                dir.children.insert(part.to_owned(), Node::File(*matches));
                break;
            }
            let child = dir
                .children
                .entry(part.to_owned())
                .or_insert_with(|| Node::Dir(Dir::default()));
            let Node::Dir(child) = child else {
                // A file and a directory of the same name cannot both exist.
                break;
            };
            dir = child;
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
        let (matches, count) = dir
            .children
            .values()
            .filter_map(|node| match node {
                Node::File(matches) => Some((*matches, 1)),
                Node::Dir(_) => None,
            })
            .fold((0, 0), |(m, c), (matches, one)| (m + matches, c + one));
        (if files { count } else { matches }, count)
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
            let dirs = dir
                .children
                .values()
                .filter(|n| matches!(n, Node::Dir(_)))
                .count();
            if dirs > 1 {
                line.push_str(&format!(", {dirs} subdirectories"));
            }
        }
        line
    }

    /// The entries that replace this one, or `None` when it cannot be opened further. Files
    /// are entries of their own only when the result lists matches (not `--files`/`--count`).
    fn open(&self, lines: bool) -> Option<Vec<Entry<'a>>> {
        let (path, dir, only_files) = match self {
            Entry::File(..) => return None,
            Entry::Dir(path, dir) => (path, *dir, false),
            Entry::Here(path, dir) => (path, *dir, true),
        };
        let has_dirs = dir.children.values().any(|n| matches!(n, Node::Dir(_)));
        let mut opened = Vec::new();
        let mut here = false;
        for (name, node) in &dir.children {
            match node {
                Node::Dir(child) if !only_files => {
                    opened.push(collapse(format!("{path}{name}/"), child, lines));
                }
                Node::File(matches) if lines && (only_files || !has_dirs) => {
                    opened.push(Entry::File(format!("{path}{name}"), *matches));
                }
                Node::File(_) => here = true,
                Node::Dir(_) => {}
            }
        }
        if here && !only_files {
            opened.push(Entry::Here(path.clone(), dir));
        }
        (opened.len() > 1).then_some(opened)
    }
}

/// A directory with a single child stands for it: `src/` with only `features/` in it is
/// shown as `src/features/`.
fn collapse(mut path: String, mut dir: &Dir, lines: bool) -> Entry<'_> {
    while dir.children.len() == 1 {
        let (name, node) = dir.children.iter().next().expect("one child");
        match node {
            Node::Dir(child) => {
                path = format!("{path}{name}/");
                dir = child;
            }
            Node::File(matches) if lines => return Entry::File(format!("{path}{name}"), *matches),
            Node::File(_) => break,
        }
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
    let root = tree(counted);
    Box::new(move |room| index(&root, &head, files, lines, room))
}

/// Like `index_of`, but builds the directory tree only if paging actually asks for an index
/// (`--all` and single-page results never call the closure).
fn lazy_index_of(
    counted: Vec<(String, usize)>,
    head: String,
    files: bool,
    lines: bool,
) -> Box<dyn Fn(usize) -> String> {
    let root = OnceCell::new();
    Box::new(move |room| {
        let root = root.get_or_init(|| tree(&counted));
        index(root, &head, files, lines, room)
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
        if let Some(opened) = entries[at].0.open(lines) {
            let grown = used - cost(&entries[at].0) + opened.iter().map(cost).sum::<usize>();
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
    if text.chars().count() <= width {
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
    let more = if from + width < text.chars().count() {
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

/// What `find` searches for and what it shows.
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
fn keep_matches(lines: &mut Vec<String>, keep: usize, after: usize) {
    let mut seen = 0;
    let mut last = 0;
    let mut cut = lines.len();
    for (index, line) in lines.iter().enumerate() {
        let Some((number, mark)) = shown_line(line) else {
            continue;
        };
        if mark == ':' {
            if seen == keep {
                cut = index;
                break;
            }
            seen += 1;
            last = number;
        }
    }
    lines.truncate(cut);
    while lines.last().is_some_and(|line| match shown_line(line) {
        Some((number, '-')) => number > last + after as u64,
        Some(_) => false,
        None => true,
    }) {
        lines.pop();
    }
}

/// The shown lines of one file, with the lines around each match.
struct Lines<'a> {
    query: &'a Query<'a>,
    exact: &'a regex::bytes::Regex,
    /// Every line comes here as a match, and `exact` decides.
    decide: bool,
    /// The pattern names `\r`, so it may also match the one of a CRLF line break.
    names_cr: bool,
    clipped: &'a AtomicBool,
    matches: usize,
    shown: Vec<String>,
    /// Number of the last shown line and of the last match (0: none yet).
    last_shown: u64,
    last_match: u64,
    /// The last few lines that were not shown, in case a match follows.
    before: VecDeque<(u64, Vec<u8>)>,
}

/// A line without its line break (`\r\n` or `\n`), and without only its `\n`.
fn without_break(line: &[u8]) -> (&[u8], &[u8]) {
    let with_cr = line.strip_suffix(b"\n").unwrap_or(line);
    (line.strip_suffix(b"\r\n").unwrap_or(with_cr), with_cr)
}

impl Lines<'_> {
    fn is_match(&self, line: &[u8]) -> bool {
        let exact = self.exact;
        let (text, with_cr) = without_break(line);
        exact.is_match(text) || (self.names_cr && exact.is_match(with_cr))
    }

    /// Where the first match starts and ends in the text shown for `line`.
    fn locate(&self, line: &[u8]) -> (usize, usize) {
        let exact = self.exact;
        let (text, with_cr) = without_break(line);
        let found = exact
            .find(text)
            .or_else(|| exact.find(with_cr))
            .map_or(0..0, |found| found.range());
        // Invalid UTF-8 is shown as `�`, which moves everything after it.
        let shown = |end: usize| String::from_utf8_lossy(&line[..end]).len();
        (shown(found.start), shown(found.end))
    }

    fn show(&mut self, number: u64, mark: char, text: &str, at: (usize, usize)) {
        let context = self.query.before + self.query.after > 0;
        if context && self.last_shown > 0 && number > self.last_shown + 1 {
            self.shown.push("--".into());
        }
        self.last_shown = number;
        let chars = self.query.chars;
        let text = text.trim_end_matches(['\r', '\n']);
        // A line of at most `chars` bytes fits whole: nothing to count or clip.
        if text.len() <= chars {
            self.shown.push(format!("{number}{mark} {text}"));
            return;
        }
        if text.chars().count() > chars {
            self.clipped.store(true, Ordering::Relaxed);
        }
        self.shown.push(format!(
            "{number}{mark} {}",
            clip_around(text, at.0, at.1, chars)
        ));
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

impl Sink for Lines<'_> {
    type Error = std::io::Error;

    fn matched(&mut self, _: &Searcher, found: &SinkMatch<'_>) -> std::io::Result<bool> {
        let number = found.line_number().unwrap_or_default();
        let line = found.bytes();
        if self.decide && !self.is_match(line) {
            self.nearby(number, line);
            return Ok(true);
        }
        self.matches += 1;
        if self.query.count || self.query.files {
            // Only strict callers require valid text when it won't be displayed.
            if self.query.strict {
                std::str::from_utf8(line).map_err(std::io::Error::other)?;
            }
            return Ok(!self.query.files);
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

struct SearchResults<T> {
    hits: Vec<Hit<T>>,
    missing: Vec<PathBuf>,
    skipped: Skipped,
    timed_out: bool,
    clipped: bool,
}

struct SearchConfig<'a> {
    query: &'a Query<'a>,
    exact: &'a regex::bytes::Regex,
    decide: bool,
    names_cr: bool,
    clipped: &'a AtomicBool,
}

fn build_searcher(query: &Query) -> Searcher {
    SearcherBuilder::new()
        .line_number(!query.files && !query.count)
        .before_context(query.before)
        .after_context(query.after)
        .binary_detection(BinaryDetection::quit(0))
        .build()
}

fn search_one_file<T>(
    searcher: &mut Searcher,
    matcher: &grep_regex::RegexMatcher,
    config: &SearchConfig<'_>,
    skipped: &Mutex<Skipped>,
    path: &Path,
    hit_path: &(impl Fn(&Path) -> T + Sync),
) -> Result<Option<Hit<T>>> {
    let mut lines = Lines {
        query: config.query,
        exact: config.exact,
        decide: config.decide,
        names_cr: config.names_cr,
        clipped: config.clipped,
        matches: 0,
        shown: Vec::new(),
        last_shown: 0,
        last_match: 0,
        before: VecDeque::new(),
    };
    if let Err(e) = searcher.search_path(matcher, path, &mut lines) {
        if config.query.strict {
            return Err(failed(format!("{}: {e}", display(path))));
        }
        skipped.lock().unwrap().add_path(path, e);
        return Ok(None);
    }
    Ok((lines.matches > 0).then(|| Hit {
        path: hit_path(path),
        matches: lines.matches,
        lines: lines.shown,
    }))
}

fn scan<T: Send>(
    query: &Query,
    include: impl Fn(&Path) -> bool + Sync,
    hit_path: impl Fn(&Path) -> T + Sync,
) -> Result<SearchResults<T>> {
    let &Query {
        ignore_case,
        files,
        strict,
        deadline,
        ..
    } = query;
    let pattern = if query.literal {
        regex::escape(query.pattern)
    } else {
        query.pattern.to_owned()
    };
    let mut builder = RegexMatcherBuilder::new();
    builder.case_insensitive(ignore_case);
    let mut matcher = builder
        .build(&pattern)
        .map_err(|e| regex_error(&pattern, e))?;
    let flags = if ignore_case { "(?i)" } else { "" };
    if !strict && needs_line_break(&format!("{flags}{pattern}")) {
        return Err(input(
            "the pattern needs a line break, but find searches one line at a time; \
             use $ for the end of a line",
        ));
    }
    // The searcher keeps the `\r` of a CRLF line, so `foo$` would not match there. The CRLF
    // mode of the matcher is no help: it also takes a `\r` inside a line for a line end, `.`
    // no longer matches it, and after the `\r` that ends a line `^$` matches. So a pattern
    // with an end anchor gets every line and `exact` tests it without its line break.
    // An escaped `$` is no anchor, and must not cost the faster search.
    let decide = !query.literal && (pattern.contains('$') || pattern.contains(r"\z")) && {
        let anchors = pattern.replace(r"\\", "").replace(r"\$", "");
        anchors.contains('$') || anchors.contains(r"\z")
    };
    let exact = regex::bytes::RegexBuilder::new(&pattern)
        .case_insensitive(ignore_case)
        .build()
        .map_err(|e| regex_error(&pattern, e))?;
    if decide {
        matcher = RegexMatcherBuilder::new()
            .build("")
            .map_err(|e| input(e.to_string()))?;
    }
    let names_cr = [r"\r", "\r", r"\x0d", r"\x0D"]
        .iter()
        .any(|cr| pattern.contains(cr));
    let skipped = Mutex::new(Skipped::default());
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
    let plan = WalkPlan::new(&roots, query.globs, query.types)?;
    let clipped = AtomicBool::new(false);
    let config = SearchConfig {
        query,
        exact: &exact,
        decide,
        names_cr,
        clipped: &clipped,
    };
    // Without a deadline, strict error ordering, or overlapping roots, search files directly
    // during the walk so small and large repos alike avoid a second thread pool and sorting
    // non-matching paths.
    if deadline.is_none()
        && !strict
        && !(files && query.pattern.is_empty())
        && plan.roots.len() == 1
    {
        let workers = plan.search_workers(true);
        let mut hits = collect_walk(&plan, Some(&skipped), Some(&skipped), workers, || {
            let mut searcher = None;
            let (matcher, include, config, skipped, hit_path) =
                (&matcher, &include, &config, &skipped, &hit_path);
            move |path: &Path| {
                if !include(path) {
                    return Ok(None);
                }
                let searcher = searcher.get_or_insert_with(|| build_searcher(query));
                Ok(
                    search_one_file(searcher, matcher, config, skipped, path, hit_path)?
                        .map(|hit| (path.to_owned(), hit)),
                )
            }
        })?;
        hits.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        return Ok(SearchResults {
            hits: hits.into_iter().map(|(_, hit)| hit).collect(),
            missing,
            skipped: skipped.into_inner().unwrap(),
            timed_out: false,
            clipped: clipped.into_inner(),
        });
    }
    let workers = if strict {
        8
    } else {
        plan.search_workers(false)
    };
    let mut paths = walk_plan(
        &plan,
        (!strict).then_some(&skipped),
        Some(&skipped),
        workers,
    )?;
    paths.retain(|path| include(path));
    // Pure file listing (`bykit find --files [DIR]` with omitted pattern): skip opening files.
    if files && query.pattern.is_empty() {
        let hits = paths
            .into_iter()
            .map(|path| Hit {
                path: hit_path(&path),
                lines: Vec::new(),
                matches: 1,
            })
            .collect();
        return Ok(SearchResults {
            hits,
            missing,
            skipped: skipped.into_inner().expect("skipped lock"),
            timed_out: false,
            clipped: false,
        });
    }
    let started = Instant::now();
    // Workers claim chunks of 8 files in path order, so results are a deterministic prefix.
    // The deadline is checked only when a new batch of 64 files would start; a started batch
    // always finishes and the first batch is always searched.
    let chunks: Vec<&[PathBuf]> = paths.chunks(CHUNK).collect();
    let claims = Claims::default();
    let failure = AtomicBool::new(false);
    let max_threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .clamp(1, 16);
    let threads = paths
        .len()
        .div_ceil(48)
        .clamp(1, max_threads)
        .min(chunks.len().max(1));
    let work = || {
        // Each worker gets its own regex search cache.
        let matcher = matcher.clone();
        let mut searcher = build_searcher(query);
        let mut done: Vec<(usize, Result<Vec<Hit<T>>>)> = Vec::new();
        loop {
            if failure.load(Ordering::Relaxed) {
                break done;
            }
            let Some(index) = claims.claim(chunks.len(), || {
                deadline.is_some_and(|d| started.elapsed() >= d)
            }) else {
                break done;
            };
            let chunk = chunks[index];
            let result = chunk
                .iter()
                .map(|path| {
                    search_one_file(&mut searcher, &matcher, &config, &skipped, path, &hit_path)
                })
                .collect::<Result<Vec<_>>>()
                .map(|hits| hits.into_iter().flatten().collect());
            if result.is_err() {
                failure.store(true, Ordering::Relaxed);
            }
            done.push((index, result));
        }
    };
    let mut results: Vec<(usize, Result<Vec<Hit<T>>>)> = if threads <= 1 {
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
    let mut hits: Vec<Hit<T>> = Vec::new();
    for (_, result) in results {
        hits.extend(result?);
    }
    Ok(SearchResults {
        hits,
        missing,
        skipped: skipped.into_inner().unwrap(),
        timed_out: claims.stopped(),
        clipped: clipped.into_inner(),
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
    };
    let SearchResults {
        hits,
        missing,
        skipped,
        timed_out,
        ..
    } = scan(&query, include, Path::to_path_buf)?;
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
    // Preserve every valid regex as a content search.
    if RegexMatcherBuilder::new()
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

fn file_list_pages(
    hits: &[Hit<(String, Option<PathBuf>)>],
    first_char_cap: usize,
    later_char_cap: usize,
) -> Vec<(usize, usize)> {
    let mut pages = Vec::new();
    let mut i = 0;
    while i < hits.len() {
        let cap = if pages.is_empty() {
            first_char_cap
        } else {
            later_char_cap
        };
        let start = i;
        let mut used_chars = 0usize;
        let mut used_lines = 0usize;
        while i < hits.len() {
            let line_chars = hits[i].path.0.chars().count();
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

pub(crate) fn mcp_search(
    query: &Query,
    page: Option<usize>,
    full: bool,
    auto_paginate: bool,
    batch_item: bool,
) -> Result<McpSearch> {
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
    let include = |path: &Path| match &mode {
        McpPattern::FileGlob(matcher) => matches_file_glob(matcher, path, &abs_dirs),
        McpPattern::Content | McpPattern::AllFiles => true,
    };

    if !effective_query.files {
        let body = search_view_filtered(&effective_query, false, include)?;
        return Ok(McpSearch { body, saved: 0 });
    }

    if !auto_paginate && page.is_none() {
        let body = search_view_filtered(&effective_query, false, include)?;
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
    let name_of = |path: &Path| {
        let shown = cwd
            .as_deref()
            .and_then(|cwd| path.strip_prefix(cwd).ok())
            .unwrap_or(path);
        let name = shown.to_string_lossy();
        if std::path::MAIN_SEPARATOR == '/' {
            name.into_owned()
        } else {
            name.replace(std::path::MAIN_SEPARATOR, "/")
        }
    };
    let SearchResults {
        mut hits,
        missing,
        skipped,
        timed_out,
        ..
    } = scan(&effective_query, include, |path| (name_of(path), None))?;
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

    let total_path_chars: usize =
        hits.iter().map(|h| h.path.0.chars().count()).sum::<usize>() + total.saturating_sub(1);

    let needs_paging =
        !full && (total > FILE_LIST_PAGE_LINES || total_path_chars > FILE_LIST_PAGE_CHARS);

    if total == 0 || !needs_paging {
        if let Some(p) = page.filter(|&p| p > 1) {
            return Err(input(format!("page {p} out of range (1 page)")));
        }
        use std::fmt::Write;
        let mut text = String::with_capacity(total_path_chars + total);
        if let Some(line) = &missing_line {
            let _ = writeln!(text, "{line}");
        }
        for hit in &hits {
            let _ = writeln!(text, "{}", hit.path.0);
        }
        if total == 0 && partial_joined.is_some() {
            text.push_str("no matches\n");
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
            saved: 0,
        });
    }

    let counted: Vec<(String, usize)> = hits.iter().map(|h| (h.path.0.clone(), 1)).collect();
    let head = format!(
        "{summary} ({})",
        crate::paging::approx_chars(total_path_chars)
    );
    let root_tree = tree(&counted);
    let index_text = index(&root_tree, &head, true, false, FILE_LIST_PAGE_CHARS / 3);
    let missing_chars = missing_line
        .as_ref()
        .map_or(0, |line| line.chars().count() + 1);
    let index_chars = index_text.chars().count() + 1;
    let footer_reserve = 180 + partial_joined.as_ref().map_or(0, |p| p.chars().count() + 4);
    let first_cap = FILE_LIST_PAGE_CHARS
        .saturating_sub(index_chars + missing_chars + footer_reserve)
        .max(500);
    let later_cap = FILE_LIST_PAGE_CHARS.saturating_sub(footer_reserve).max(500);
    let pages = file_list_pages(&hits, first_cap, later_cap);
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
    for (offset, hit) in hits[start..end].iter().enumerate() {
        if offset > 0 {
            text.push('\n');
            shown_chars += 1;
        }
        text.push_str(&hit.path.0);
        shown_chars += hit.path.0.chars().count();
    }
    let mut footer_parts = vec![
        format!("page {page_num}/{}", pages.len()),
        format!("items {}-{} of {summary}", start + 1, end),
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

pub fn search_enclosing(query: &Query) -> Result<Body> {
    search_view(query, true)
}

fn search_view(query: &Query, enclosing: bool) -> Result<Body> {
    search_view_filtered(query, enclosing, |_| true)
}

fn search_view_filtered(
    query: &Query,
    enclosing: bool,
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
    let name_of = |path: &Path| {
        let shown = cwd
            .as_deref()
            .and_then(|cwd| path.strip_prefix(cwd).ok())
            .unwrap_or(path);
        let name = shown.to_string_lossy();
        if std::path::MAIN_SEPARATOR == '/' {
            name.into_owned()
        } else {
            name.replace(std::path::MAIN_SEPARATOR, "/")
        }
    };
    let SearchResults {
        mut hits,
        missing,
        skipped,
        timed_out,
        mut clipped,
    } = scan(query, include, |path| {
        (name_of(path), enclosing.then(|| path.to_path_buf()))
    })?;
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
                    keep_matches(&mut hit.lines, left, query.after);
                    hit.matches = left;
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
    let mut counted = Vec::new();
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
        .map(|hit| {
            hit.path.0.len()
                + 1
                + hit.lines.iter().map(|line| line.len() + 1).sum::<usize>()
                + if count { 8 } else { 0 }
        })
        .sum();
    let mut text = String::with_capacity(capacity);
    let mut lines = 0;
    if let Some(line) = missing_line {
        let _ = writeln!(text, "{line}");
        lines += 1;
    }
    if let Some(note) = skipped_note.filter(|_| deadline.is_none()) {
        // --all has no footer.
        let _ = writeln!(text, "({note})");
        lines += 1;
    }
    for hit in hits {
        let (name, path) = hit.path;
        if paged && !strict {
            counted.push((name.clone(), hit.matches));
        }
        if count {
            let _ = writeln!(text, "{name}: {}", hit.matches);
            continue;
        }
        if paged && !files {
            heads.insert(name.clone());
        }
        let _ = writeln!(text, "{name}");
        lines += 1;
        let (shown, context_only) = if let Some(path) = path {
            let shown =
                crate::enclosing::show(&path, &name, hit.lines, query.before, query.after, chars);
            units.extend(shown.starts.into_iter().map(|at| at + lines));
            clipped |= shown.clipped;
            (shown.lines, shown.context_only)
        } else {
            (hit.lines, false)
        };
        lines += shown.len();
        for line in shown {
            text.push_str(&line);
            text.push('\n');
        }
        if context_only {
            text.push_str("(declaration unavailable; showing matching lines and context)\n");
            lines += 1;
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
    let index = (!counted.is_empty()).then(|| {
        let chars = if text.is_ascii() {
            text.len()
        } else {
            text.chars().count()
        };
        let head = format!(
            "{summary}, {} with --all",
            crate::paging::approx_chars(chars)
        );
        lazy_index_of(counted, head, files, !files && !count)
    });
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

/// An applied run lists its first files without --all, each with its count and the lines
/// of its first changes. The header has the totals, and `bykit diff` lists every file.
const APPLIED_SHOWN: usize = 10;
/// Lines named for each file of an applied run.
const APPLIED_LINES: usize = 3;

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

#[cfg(test)]
mod line_list_tests {
    use super::line_list;

    #[test]
    fn names_each_line_once_and_says_when_there_are_more_matches() {
        assert_eq!(line_list(&[4], 1), "line 4");
        assert_eq!(line_list(&[2, 3, 3], 3), "lines 2 and 3");
        assert_eq!(line_list(&[4, 9, 12], 8), "first at lines 4, 9 and 12");
        assert_eq!(line_list(&[7, 7, 7], 5), "first at line 7");
    }
}

#[allow(clippy::too_many_arguments)]
pub fn replace(
    pattern: &str,
    replacement: &str,
    paths: &[PathBuf],
    regex: bool,
    apply: bool,
    max: usize,
    expect: Option<usize>,
    all: bool,
    quiet: bool,
    invocation: &mut crate::governance::Invocation,
) -> Result<Body> {
    if pattern.is_empty() {
        return Err(input("pattern must not be empty"));
    }
    let pattern = if regex {
        pattern.to_owned()
    } else {
        regex::escape(pattern)
    };
    let matcher = RegexBuilder::new(&pattern)
        .multi_line(true)
        .build()
        .map_err(|e| input(e.to_string()))?;
    let mut documents = BTreeMap::new();
    let mut previews = Vec::new();
    let mut matches = 0;
    let mut files = 0;
    // `name: count (lines ...)` for each file, for an --expect that is not met.
    let mut places = Vec::new();
    if apply {
        invocation.check_paths(
            paths
                .iter()
                .filter(|path| path.exists())
                .map(PathBuf::as_path),
        )?;
    }
    let (paths, skipped) = canonical_files(paths)?;
    // Whether a broken ignore rule may apply to a file with a match.
    let mut unsure = false;
    // Same text as files::display, with the working directory resolved once instead of per file.
    let cwd = std::env::current_dir()
        .and_then(std::fs::canonicalize)
        .unwrap_or_default();
    let scan = |path: &Path| -> Result<Option<Scanned>> {
        let bytes = std::fs::read(path)?;
        let utf16 = bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]);
        if !utf16 {
            if bytes.contains(&0) {
                return Ok(None);
            }
            let Ok(text) = std::str::from_utf8(&bytes) else {
                return Ok(None);
            };
            // Most files have no match: count on the borrowed text before building a Document.
            let text = text.strip_prefix('\u{feff}').unwrap_or(text);
            // Normalizing CRLF cannot change a single-line literal match.
            let found = if (regex || pattern.contains(['\n', '\r'])) && text.contains("\r\n") {
                matcher.is_match(&text.replace("\r\n", "\n"))
            } else {
                matcher.is_match(text)
            };
            if !found {
                return Ok(None);
            }
        }
        let mut doc = Document::from_bytes(path, bytes)?;
        let count = matcher.find_iter(&doc.text).count();
        if count == 0 {
            return Ok(None);
        }
        // Where the first changes are in the text as it will be: each replacement before
        // them may add or remove line breaks.
        let (mut at, mut changed) = (Vec::new(), Vec::new());
        let mut shift = 0isize;
        let locations = if expect.is_some() || (apply && !quiet) {
            APPLIED_LINES
        } else {
            0
        };
        for found in matcher.captures_iter(&doc.text).take(locations) {
            let hit = found.get(0).expect("the whole match");
            let breaks = |text: &str| text.bytes().filter(|&b| b == b'\n').count();
            let line = breaks(&doc.text[..hit.start()]) + 1;
            if expect.is_some() {
                at.push(line);
            }
            if !apply || quiet {
                continue;
            }
            let mut new = String::new();
            if regex {
                found.expand(replacement, &mut new);
            } else {
                new.push_str(replacement);
            }
            changed.push(line.saturating_add_signed(shift));
            shift += breaks(&new) as isize - breaks(hit.as_str()) as isize;
        }
        let mut lines = Vec::new();
        for hit in matcher.find_iter(&doc.text).take(if apply { 0 } else { 3 }) {
            let line = doc.text[..hit.start()]
                .bytes()
                .filter(|&b| b == b'\n')
                .count()
                + 1;
            let start = doc.text[..hit.start()].rfind('\n').map_or(0, |n| n + 1);
            let end = doc.text[hit.start()..]
                .find('\n')
                .map_or(doc.text.len(), |n| hit.start() + n);
            lines.push(format!(
                "  {line}: {}",
                clip_around(
                    &doc.text[start..end],
                    hit.start() - start,
                    hit.end().min(end) - start,
                    LINE_CHARS
                )
            ));
        }
        // A dry run only reports, so the replaced text is built only when it will be written.
        let doc = apply.then(|| {
            if doc.mixed() {
                let new = replacement.replace("\r\n", "\n");
                let edits: Vec<_> = matcher
                    .captures_iter(&doc.text)
                    .map(|found| {
                        let mut text = String::new();
                        if regex {
                            found.expand(&new, &mut text);
                        } else {
                            text.push_str(&new);
                        }
                        (found.get(0).expect("the whole match").range(), text)
                    })
                    .collect();
                doc.splice(&edits);
                return doc;
            }
            doc.text = if regex {
                matcher.replace_all(&doc.text, replacement).into_owned()
            } else {
                matcher
                    .replace_all(&doc.text, regex::NoExpand(replacement))
                    .into_owned()
            };
            doc
        });
        Ok(Some(Scanned {
            doc,
            count,
            lines,
            at,
            changed,
        }))
    };
    // Results come back in path order, so output and the first reported error match a serial scan.
    for (path, scanned) in paths
        .iter()
        .zip(in_parallel(paths.iter().collect(), |p| scan(p)))
    {
        let Some(scanned) = scanned? else {
            continue;
        };
        matches += scanned.count;
        files += 1;
        unsure |= skipped.may_apply(path);
        if let Some(doc) = scanned.doc {
            documents.insert(path.clone(), doc);
        }
        let show = !quiet && (!apply || all || files <= APPLIED_SHOWN);
        let diagnostic = expect.is_some() && files <= APPLIED_SHOWN;
        if !show && !diagnostic {
            continue;
        }
        let name = path
            .strip_prefix(&cwd)
            .unwrap_or(path)
            .display()
            .to_string()
            .replace(std::path::MAIN_SEPARATOR, "/");
        let count = scanned.count;
        if diagnostic {
            places.push(format!(
                "{name}: {count} ({})",
                line_list(&scanned.at, count)
            ));
        }
        if !show {
            continue;
        }
        if apply {
            // An applied run lists one line per file, not the replaced text, and only the
            // first files unless --all: another page would run the replace again.
            previews.push(format!(
                "{name}: {count} ({})",
                line_list(&scanned.changed, count)
            ));
        } else {
            previews.push(format!("{name} ({})", plural(count, "match")));
        }
        previews.extend(scanned.lines);
    }
    if let Some(expected) = expect.filter(|&expected| expected != matches) {
        let more = files - places.len();
        if more > 0 {
            places.push(format!("and {}", plural(more, "more file")));
        }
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
        // `canonical_files` resolved them.
        invocation.check_resolved_paths(documents.keys().map(PathBuf::as_path))?;
        if matches > max {
            return Err(input(format!(
                "{} exceeds --max {max}; nothing written",
                plural(matches, "match")
            )));
        }
        if let (true, Some(note)) = (unsure, skipped.note()) {
            return Err(failed(format!(
                "{note}; it may apply to files with matches, so nothing was written"
            )));
        }
        commit(&documents)?;
    }
    let note = skipped.note().map(|note| {
        let refused = if unsure { "; --apply refuses" } else { "" };
        format!("({note}{refused})")
    });
    if matches == 0 {
        let lines: Vec<String> = std::iter::once("0 matches".into()).chain(note).collect();
        return Ok(Body::text(lines.join("\n")));
    }
    let header = format!(
        "{} in {}{}",
        plural(matches, "match"),
        plural(files, "file"),
        if apply { " (applied)" } else { " (dry run)" }
    );
    if apply && !quiet && !all && files > APPLIED_SHOWN {
        previews.push(format!(
            "and {} (bykit diff lists them)",
            plural(files - APPLIED_SHOWN, "more file")
        ));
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
        ..Default::default()
    })
}

struct Scanned {
    /// The replaced document, kept only for an applied run.
    doc: Option<Document>,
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
    fn file_list_pagination_handles_69215_paths_losslessly() {
        // Synthetic reproduction of the 69,215-path (~8.98M chars) .artifacts/scratch listing.
        const TOTAL: usize = 69_215;
        let hits: Vec<Hit<(String, Option<PathBuf>)>> = (0..TOTAL)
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
                Hit {
                    path: (name, None),
                    matches: 1,
                    lines: Vec::new(),
                }
            })
            .collect();
        let total_chars: usize =
            hits.iter().map(|h| h.path.0.chars().count()).sum::<usize>() + TOTAL.saturating_sub(1);
        assert!(total_chars > 8_500_000, "raw chars: {total_chars}");

        let counted: Vec<(String, usize)> = hits.iter().map(|h| (h.path.0.clone(), 1)).collect();
        let head = format!(
            "{} ({})",
            plural(TOTAL, "file"),
            crate::paging::approx_chars(total_chars)
        );
        let root_tree = tree(&counted);
        let index_text = index(&root_tree, &head, true, false, FILE_LIST_PAGE_CHARS / 3);
        let first_cap = FILE_LIST_PAGE_CHARS
            .saturating_sub(index_text.chars().count() + 1 + 180)
            .max(500);
        let later_cap = FILE_LIST_PAGE_CHARS.saturating_sub(180).max(500);
        let pages = file_list_pages(&hits, first_cap, later_cap);

        assert!(pages.len() > 100);
        let (first_start, first_end) = pages[0];
        assert_eq!(first_start, 0);
        assert!(first_end > 0 && first_end <= FILE_LIST_PAGE_LINES);
        let page1_paths_chars: usize = hits[first_start..first_end]
            .iter()
            .map(|h| h.path.0.chars().count() + 1)
            .sum();
        let page1_total_chars = index_text.chars().count() + 1 + page1_paths_chars + 120;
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
        assert_eq!(cursor, TOTAL);
    }
}
