use crate::{
    failed,
    files::{clip, commit, display, in_parallel, Document},
    input,
    paging::Body,
    Result,
};
use globset::{Glob, GlobSetBuilder};
use grep_regex::{ErrorKind, RegexMatcherBuilder};
use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder, Sink, SinkContext, SinkMatch};
use ignore::{types::TypesBuilder, WalkBuilder, WalkState};
use regex::RegexBuilder;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    ffi::OsStr,
    iter::Peekable,
    path::{Path, PathBuf},
    str::Chars,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};

/// Files and directories that could not be read, each with the reason.
type Skipped = BTreeMap<PathBuf, String>;

/// The files below `paths`. Anything that cannot be listed is an error, so a caller that
/// writes never works on an incomplete list.
pub fn walk(paths: &[PathBuf], globs: &[String], types: &[String]) -> Result<Vec<PathBuf>> {
    walk_or_skip(paths, globs, types, None)
}

/// The path that an error of the walk could not read, and the reason. `None` for anything
/// else, such as a broken ignore rule.
fn unreadable(error: &ignore::Error) -> Option<(&Path, String)> {
    match error {
        ignore::Error::WithPath { path, err } => {
            Some((path.as_path(), err.io_error()?.to_string()))
        }
        ignore::Error::WithDepth { err, .. } => unreadable(err),
        _ => None,
    }
}

/// Like `walk`, but with `skipped` it goes on after a path it cannot read and adds it there.
fn walk_or_skip(
    paths: &[PathBuf],
    globs: &[String],
    types: &[String],
    skipped: Option<&Mutex<Skipped>>,
) -> Result<Vec<PathBuf>> {
    let mut filters = GlobSetBuilder::new();
    let mut excluded = GlobSetBuilder::new();
    for glob in globs {
        if let Some(pattern) = glob.strip_prefix('!') {
            excluded.add(Glob::new(pattern).map_err(|e| input(e.to_string()))?);
        } else {
            filters.add(Glob::new(glob).map_err(|e| input(e.to_string()))?);
        }
    }
    let filters = filters.build().map_err(|e| input(e.to_string()))?;
    let excluded = excluded.build().map_err(|e| input(e.to_string()))?;
    let mut includes = GlobSetBuilder::new();
    let mut roots = Vec::new();
    for path in paths {
        if path.exists() {
            roots.push(path.clone());
        } else if path.to_string_lossy().contains(['*', '?', '[', '{']) {
            includes.add(
                Glob::new(&path.to_string_lossy().replace('\\', "/"))
                    .map_err(|e| input(e.to_string()))?,
            );
        } else {
            return Err(input(format!("{}: path does not exist", display(path))));
        }
    }
    let includes = includes.build().map_err(|e| input(e.to_string()))?;
    if roots.is_empty() || !includes.is_empty() {
        roots.push(PathBuf::from("."));
    }
    let mut type_builder = TypesBuilder::new();
    type_builder.add_defaults();
    for name in types {
        type_builder.select(name);
    }
    let selected = type_builder.build().map_err(|e| input(e.to_string()))?;
    let found = Mutex::new(BTreeSet::new());
    let error = Mutex::new(None);
    for root in roots {
        let mut builder = WalkBuilder::new(root);
        // Dot directories such as .agents, .github and .claude hold real project files;
        // only the Git directory itself is skipped. .gitignore still applies.
        builder
            .types(selected.clone())
            .require_git(false)
            .hidden(false)
            .filter_entry(|entry| entry.file_name() != ".git");
        builder.threads(8).build_parallel().run(|| {
            Box::new(|entry| {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(e) => {
                        if let (Some(skipped), Some((path, reason))) = (skipped, unreadable(&e)) {
                            let path = path.strip_prefix(".").unwrap_or(path);
                            skipped.lock().unwrap().insert(path.to_path_buf(), reason);
                            return WalkState::Continue;
                        }
                        *error.lock().unwrap() = Some(failed(e.to_string()));
                        return WalkState::Quit;
                    }
                };
                if !entry.file_type().is_some_and(|t| t.is_file()) {
                    return WalkState::Continue;
                }
                let path = entry.path();
                let relative = path.strip_prefix(".").unwrap_or(path);
                if excluded.is_match(relative)
                    || relative
                        .file_name()
                        .is_some_and(|n| excluded.is_match(Path::new(n)))
                {
                    return WalkState::Continue;
                }
                if !filters.is_empty()
                    && !filters.is_match(relative)
                    && !relative
                        .file_name()
                        .is_some_and(|n| filters.is_match(Path::new(n)))
                {
                    return WalkState::Continue;
                }
                if !includes.is_empty()
                    && !includes.is_match(relative)
                    && !paths.iter().any(|p| p.exists() && path.starts_with(p))
                {
                    return WalkState::Continue;
                }
                found.lock().unwrap().insert(relative.to_path_buf());
                WalkState::Continue
            })
        });
    }
    if let Some(error) = error.into_inner().unwrap() {
        return Err(error);
    }
    Ok(found.into_inner().unwrap().into_iter().collect())
}

struct Hit {
    path: String,
    matches: usize,
    lines: Vec<String>,
}

// Directory buckets one level below the longest common directory of all matching files.
fn most(files: &[(String, usize)]) -> Option<String> {
    let dirs: Vec<Vec<&str>> = files
        .iter()
        .map(|(path, _)| {
            path.rsplit_once('/')
                .map(|(dir, _)| dir.split('/').collect())
                .unwrap_or_default()
        })
        .collect();
    let first = dirs.first()?;
    let common = dirs.iter().fold(first.len(), |len, dir| {
        first
            .iter()
            .zip(dir)
            .take(len)
            .take_while(|(a, b)| a == b)
            .count()
    });
    let key = |dir: &[&str], depth: usize| {
        let key = dir[..dir.len().min(depth)].join("/");
        if key.is_empty() {
            ".".to_owned()
        } else {
            key
        }
    };
    let total: usize = files.iter().map(|f| f.1).sum();
    // name -> (depth, count); a group holding more than half the matches is opened one
    // level deeper (at most three times) so the line points somewhere useful.
    let mut groups: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for (dir, (_, count)) in dirs.iter().zip(files) {
        groups
            .entry(key(dir, common + 1))
            .or_insert((common + 1, 0))
            .1 += count;
    }
    for _ in 0..3 {
        let Some((name, (depth, count))) = groups
            .iter()
            .max_by(|a, b| a.1 .1.cmp(&b.1 .1).then_with(|| b.0.cmp(a.0)))
            .map(|(n, v)| (n.clone(), *v))
        else {
            break;
        };
        if count * 2 <= total {
            break;
        }
        let mut sub: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for (dir, (_, c)) in dirs.iter().zip(files) {
            if key(dir, depth) == name && dir.len() >= depth {
                sub.entry(key(dir, depth + 1)).or_insert((depth + 1, 0)).1 += c;
            }
        }
        if sub.len() < 2 {
            break;
        }
        groups.remove(&name);
        groups.extend(sub);
    }
    let mut groups: Vec<_> = groups.into_iter().map(|(n, (_, c))| (n, c)).collect();
    groups.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let rest: usize = groups.iter().skip(4).map(|g| g.1).sum();
    let mut parts: Vec<String> = groups
        .iter()
        .take(4)
        .map(|(name, count)| format!("{name} {count}"))
        .collect();
    if rest > 0 {
        parts.push(format!("other {rest}"));
    }
    Some(format!("most: {}", parts.join(" · ")))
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

/// Whether every match of `pattern` (a valid one) includes a line break, going by its text.
/// Only a break written on its own counts (`\n`, `\x0A`, `\u{A}`, a raw one), not a class
/// such as `[\n]`. Verbose mode (`(?x)`) ignores whitespace, so then the answer is no.
fn needs_line_break(pattern: &str) -> bool {
    let verbose = pattern.split("(?").skip(1).any(|flags| {
        flags
            .chars()
            .take_while(|c| c.is_ascii_alphabetic() || *c == '-')
            .any(|c| c == 'x')
    });
    !verbose && group_needs_break(&mut pattern.chars().peekable())
}

/// Reads up to the `)` of a group or the end of the pattern: every alternative must need it.
fn group_needs_break(chars: &mut Peekable<Chars>) -> bool {
    let (mut all, mut branch) = (true, false);
    while let Some(c) = chars.next() {
        let needed = match c {
            ')' => break,
            '|' => {
                all &= branch;
                branch = false;
                false
            }
            '(' => {
                let mut flags_only = false;
                if chars.next_if_eq(&'?').is_some() {
                    // `(?:`, `(?i:`, `(?<name>`, or `(?i)`, which is not a group.
                    flags_only = chars.by_ref().find(|c| ":>)".contains(*c)) == Some(')');
                }
                !flags_only && group_needs_break(chars)
            }
            '[' => {
                skip_class(chars);
                false
            }
            '\\' => escapes_break(chars),
            c => c == '\n',
        };
        branch |= needed && !optional(chars);
    }
    all && branch
}

/// Skips the rest of a `[…]` class, which may hold others.
fn skip_class(chars: &mut Peekable<Chars>) {
    chars.next_if_eq(&'^');
    // A `]` right at the start is a plain character.
    chars.next_if_eq(&']');
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '[' => skip_class(chars),
            ']' => return,
            _ => {}
        }
    }
}

/// Reads what follows a `\`: whether it stands for a line break.
fn escapes_break(chars: &mut Peekable<Chars>) -> bool {
    let digits = match chars.next() {
        Some('n') => return true,
        Some('x') => 2,
        Some('u') => 4,
        Some('U') => 8,
        _ => return false,
    };
    let code: String = if chars.next_if_eq(&'{').is_some() {
        chars.by_ref().take_while(|c| *c != '}').collect()
    } else {
        chars.by_ref().take(digits).collect()
    };
    u32::from_str_radix(&code, 16) == Ok(10)
}

/// Reads the quantifiers here: whether they allow no repetition at all.
fn optional(chars: &mut Peekable<Chars>) -> bool {
    let mut optional = false;
    while let Some(c) = chars.next_if(|c| "?*+{".contains(*c)) {
        optional |= match c {
            '+' => false,
            '{' => {
                let range: String = chars.by_ref().take_while(|c| *c != '}').collect();
                let least = range.split(',').next().unwrap_or_default().trim();
                !least.parse::<u32>().is_ok_and(|least| least > 0)
            }
            _ => true,
        };
        // `+?` repeats as little as possible, at least once.
        chars.next_if_eq(&'?');
    }
    optional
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
    /// Lines shown before and after each match; 0 with `files` or `count`.
    pub context: usize,
    /// Fail on the first path that cannot be read or matching line that is not UTF-8, and
    /// accept a pattern that cannot match within a line. Otherwise unreadable paths are
    /// skipped and reported, and such a line is shown with `�`.
    pub strict: bool,
    /// `None` under `--all`.
    pub deadline: Option<Duration>,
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
        let (text, with_cr) = without_break(line);
        self.exact.is_match(text) || (self.names_cr && self.exact.is_match(with_cr))
    }

    /// Where the first match starts and ends in the text shown for `line`.
    fn locate(&self, line: &[u8]) -> (usize, usize) {
        let (text, with_cr) = without_break(line);
        let found = self
            .exact
            .find(text)
            .or_else(|| self.exact.find(with_cr))
            .map_or(0..0, |found| found.range());
        // Invalid UTF-8 is shown as `�`, which moves everything after it.
        let shown = |end: usize| String::from_utf8_lossy(&line[..end]).len();
        (shown(found.start), shown(found.end))
    }

    fn show(&mut self, number: u64, mark: char, text: &str, at: (usize, usize)) {
        if self.query.context > 0 && self.last_shown > 0 && number > self.last_shown + 1 {
            self.shown.push("  --".into());
        }
        self.last_shown = number;
        let chars = self.query.chars;
        let text = text.trim_end_matches(['\r', '\n']);
        // A line of at most `chars` bytes fits whole: nothing to count or clip.
        if text.len() <= chars {
            self.shown.push(format!("  {number}{mark} {text}"));
            return;
        }
        if text.chars().count() > chars {
            self.clipped.store(true, Ordering::Relaxed);
        }
        self.shown.push(format!(
            "  {number}{mark} {}",
            clip_around(text, at.0, at.1, chars)
        ));
    }

    /// A line that does not match: shown after a match, else kept for the next one.
    fn nearby(&mut self, number: u64, line: &[u8]) {
        let context = self.query.context;
        if context == 0 {
            return;
        }
        if self.last_match > 0 && number <= self.last_match + context as u64 {
            self.show(number, '-', &String::from_utf8_lossy(line), (0, 0));
            return;
        }
        if self.before.len() == context {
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
        let text = match std::str::from_utf8(line) {
            Ok(text) => Cow::Borrowed(text),
            Err(e) if self.query.strict => return Err(std::io::Error::other(e)),
            Err(_) => String::from_utf8_lossy(line),
        };
        self.matches += 1;
        if !self.query.count && !self.query.files {
            for (near, line) in std::mem::take(&mut self.before) {
                if near + self.query.context as u64 >= number {
                    self.show(near, '-', &String::from_utf8_lossy(&line), (0, 0));
                }
            }
            // Only a long line has a window to place.
            let at = if line.len() > self.query.chars {
                self.locate(line)
            } else {
                (0, 0)
            };
            self.show(number, ':', &text, at);
            self.last_match = number;
        }
        Ok(!self.query.files)
    }

    fn context(&mut self, _: &Searcher, line: &SinkContext<'_>) -> std::io::Result<bool> {
        self.nearby(line.line_number().unwrap_or_default(), line.bytes());
        Ok(true)
    }
}

/// The strict search, for `mv --refs`.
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
    search(&Query {
        pattern,
        paths,
        globs,
        types,
        ignore_case,
        literal,
        files,
        count,
        chars,
        context: 0,
        strict: true,
        deadline,
    })
}

pub fn search(query: &Query) -> Result<Body> {
    let &Query {
        ignore_case,
        files,
        count,
        chars,
        context,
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
    let mut matcher = builder.build(&pattern).map_err(|e| input(e.to_string()))?;
    // The same pattern for a single line: it places the visible window of a long line on its
    // match, and decides about line ends (below).
    let exact = regex::bytes::RegexBuilder::new(&pattern)
        .case_insensitive(ignore_case)
        .build()
        .map_err(|e| input(e.to_string()))?;
    if !strict && needs_line_break(&pattern) {
        // The parser has to agree: told that lines end in `\n`, it refuses a literal one.
        let parsed = builder.line_terminator(Some(b'\n')).build(&pattern);
        if parsed.is_err_and(|e| matches!(e.kind(), ErrorKind::NotAllowed(_))) {
            return Err(input(
                "the pattern needs a line break, but find searches one line at a time; \
                 use $ for the end of a line",
            ));
        }
    }
    // The searcher keeps the `\r` of a CRLF line, so `foo$` would not match there. The CRLF
    // mode of the matcher is no help: it also takes a `\r` inside a line for a line end, `.`
    // no longer matches it, and after the `\r` that ends a line `^$` matches. So a pattern
    // with an end anchor gets every line and `exact` tests it without its line break.
    // An escaped `$` is no anchor, and must not cost the faster search.
    let anchors = pattern.replace(r"\\", "").replace(r"\$", "");
    let decide = !query.literal && (anchors.contains('$') || anchors.contains(r"\z"));
    if decide {
        matcher = RegexMatcherBuilder::new()
            .build("")
            .map_err(|e| input(e.to_string()))?;
    }
    let names_cr = [r"\r", "\r", r"\x0d", r"\x0D"]
        .iter()
        .any(|cr| pattern.contains(cr));
    let skipped = Mutex::new(Skipped::new());
    let paths = walk_or_skip(
        query.paths,
        query.globs,
        query.types,
        (!strict).then_some(&skipped),
    )?;
    let clipped = AtomicBool::new(false);
    let started = Instant::now();
    // Same text as files::display, with the working directory resolved once instead of per file.
    let cwd = std::env::current_dir()
        .and_then(std::fs::canonicalize)
        .unwrap_or_default();
    let name_of = |path: &Path| {
        path.strip_prefix(&cwd)
            .unwrap_or(path)
            .display()
            .to_string()
            .replace(std::path::MAIN_SEPARATOR, "/")
    };
    // Workers claim chunks of 8 files in path order, so results are a deterministic prefix.
    // The deadline is checked only when a new batch of 64 files would start; a started batch
    // always finishes and the first batch is always searched.
    let chunks: Vec<&[PathBuf]> = paths.chunks(CHUNK).collect();
    let claims = Claims::default();
    let failure = AtomicBool::new(false);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .clamp(1, 16)
        .min(chunks.len().max(1));
    let work = || {
        let mut searcher = SearcherBuilder::new()
            .line_number(true)
            .before_context(context)
            .after_context(context)
            .binary_detection(BinaryDetection::quit(0))
            .build();
        let mut done: Vec<(usize, Result<Vec<Hit>>)> = Vec::new();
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
                .map(|path| -> Result<Option<Hit>> {
                    let mut lines = Lines {
                        query,
                        exact: &exact,
                        decide,
                        names_cr,
                        clipped: &clipped,
                        matches: 0,
                        shown: Vec::new(),
                        last_shown: 0,
                        last_match: 0,
                        before: VecDeque::new(),
                    };
                    if let Err(e) = searcher.search_path(&matcher, path, &mut lines) {
                        if strict {
                            return Err(failed(format!("{}: {e}", name_of(path))));
                        }
                        skipped.lock().unwrap().insert(path.clone(), e.to_string());
                        return Ok(None);
                    }
                    Ok((lines.matches > 0).then(|| Hit {
                        path: name_of(path),
                        matches: lines.matches,
                        lines: lines.shown,
                    }))
                })
                .collect::<Result<Vec<_>>>()
                .map(|hits| hits.into_iter().flatten().collect());
            if result.is_err() {
                failure.store(true, Ordering::Relaxed);
            }
            done.push((index, result));
        }
    };
    let mut results: Vec<(usize, Result<Vec<Hit>>)> = if threads <= 1 {
        work()
    } else {
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap())
                .collect()
        })
    };
    results.sort_by_key(|r| r.0);
    let mut hits: Vec<Hit> = Vec::new();
    for (_, result) in results {
        hits.extend(result?);
    }
    let matched: Vec<(String, usize)> = hits
        .iter()
        .map(|h| (h.path.clone(), if files { 1 } else { h.matches }))
        .collect();
    let total: usize = matched.iter().map(|m| m.1).sum();
    let mut text = Vec::new();
    for hit in hits {
        if count {
            text.push(format!("{}: {}", hit.path, hit.matches));
        } else {
            text.push(hit.path);
            text.extend(hit.lines);
        }
    }
    let summary = if files {
        format!("{} files", matched.len())
    } else {
        format!("{total} matches in {} files", matched.len())
    };
    if clipped.into_inner() {
        text.push(format!(
            "(long lines clipped to {chars} chars around the match; --chars N widens it)"
        ));
    }
    let mut partial = Vec::new();
    if claims.stopped() {
        partial.push(format!(
            "scan stopped after {}s, narrow the query",
            deadline.unwrap_or_default().as_secs_f64()
        ));
    }
    let skipped = skipped.into_inner().unwrap();
    if let Some((path, reason)) = skipped.first_key_value() {
        let name = match name_of(path) {
            name if name.is_empty() => ".".to_owned(),
            name => name,
        };
        let note = format!(
            "skipped {} unreadable {}, e.g. {}: {}",
            skipped.len(),
            if skipped.len() == 1 { "path" } else { "paths" },
            clip(&name),
            clip(reason)
        );
        if deadline.is_none() {
            // `--all` has no footer.
            text.insert(0, format!("({note})"));
        }
        partial.push(note);
    }
    if matched.is_empty() && !partial.is_empty() && !strict {
        // With text of its own, the result keeps what `partial` says.
        text.push("no matches".into());
    }
    Ok(Body {
        text: text.join("\n"),
        summary: Some(summary),
        extra: most(&matched),
        total: Some(total),
        partial: (!partial.is_empty()).then(|| partial.join(" · ")),
        overview: None,
    })
}

pub fn replace(
    pattern: &str,
    replacement: &str,
    paths: &[PathBuf],
    regex: bool,
    apply: bool,
    max: usize,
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
    let paths = canonical_files(paths)?;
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
            let found = if text.contains("\r\n") {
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
            doc.text = if regex {
                matcher.replace_all(&doc.text, replacement).into_owned()
            } else {
                matcher
                    .replace_all(&doc.text, regex::NoExpand(replacement))
                    .into_owned()
            };
            doc
        });
        Ok(Some(Scanned { doc, count, lines }))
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
        let name = path
            .strip_prefix(&cwd)
            .unwrap_or(path)
            .display()
            .to_string()
            .replace(std::path::MAIN_SEPARATOR, "/");
        let count = scanned.count;
        if apply {
            // an applied run lists one line per file, not the replaced text
            previews.push(format!("{name}: {count}"));
        } else {
            previews.push(format!("{name} ({count} matches)"));
        }
        previews.extend(scanned.lines);
        if let Some(doc) = scanned.doc {
            documents.insert(path.clone(), doc);
        }
    }
    if apply {
        if matches > max {
            return Err(input(format!(
                "{matches} matches exceeds --max {max}; nothing written"
            )));
        }
        commit(&documents)?;
    }
    if matches == 0 {
        return Ok(Body::text("0 matches"));
    }
    let header = format!(
        "{matches} matches in {files} files{}",
        if apply { " (applied)" } else { " (dry run)" }
    );
    Ok(Body {
        text: std::iter::once(header)
            .chain(previews)
            .collect::<Vec<_>>()
            .join("\n"),
        total: Some(matches),
        ..Default::default()
    })
}

struct Scanned {
    /// The replaced document, kept only for an applied run.
    doc: Option<Document>,
    count: usize,
    lines: Vec<String>,
}

/// Walked files as sorted, deduplicated canonical paths, so overlapping roots name each file once.
/// Each directory is canonicalized once and the file name joined on: the walk never follows links,
/// so a file below a root is a plain file whose own name needs no resolving. A file passed as a
/// root may be a link, so any walked path sharing a file root's name is canonicalized in full.
fn canonical_files(roots: &[PathBuf]) -> Result<BTreeSet<PathBuf>> {
    let file_roots: HashSet<&OsStr> = roots
        .iter()
        .filter(|p| p.is_file())
        .filter_map(|p| p.file_name())
        .collect();
    let mut dirs: HashMap<PathBuf, PathBuf> = HashMap::new();
    let mut canonical = BTreeSet::new();
    for path in walk(roots, &[], &[])? {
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
    Ok(canonical)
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
}
