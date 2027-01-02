use super::{
    clip_around, display, failed, needs_line_break, regex_error, Hit, Lines, Query, Skipped,
};
use crate::Result;
use grep_regex::RegexMatcherBuilder;
use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder};
use memchr::{memchr, memchr_iter, memmem::Finder, memrchr};
use std::{
    borrow::Cow,
    collections::VecDeque,
    fs::File,
    io::{ErrorKind, Read, Seek, SeekFrom},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, OnceLock,
    },
};

/// Upper bound for the direct single-read small-file fast path.
/// Matches `grep-searcher`'s default 64 KiB `LineBuffer` chunk so binary
/// detection (`BinaryDetection::quit(0)`) behaves identically.
pub(super) const FAST_READ_LIMIT: usize = 64 * 1024;

/// Initial reusable buffer size when a file's size is not already known from
/// directory metadata (non-Windows or explicit file roots).
const INITIAL_UNKNOWN_BUF: usize = 8 * 1024;

#[inline]
fn has_nul(data: &[u8]) -> bool {
    memchr(0, data).is_some()
}

#[inline]
fn find_nl(data: &[u8]) -> Option<usize> {
    memchr(b'\n', data)
}

#[inline]
fn rfind_nl(data: &[u8]) -> Option<usize> {
    memrchr(b'\n', data)
}

#[inline]
fn count_newlines(data: &[u8]) -> u64 {
    memchr_iter(b'\n', data).count() as u64
}

#[inline]
pub(super) fn push_u64(out: &mut String, mut n: u64) {
    let mut digits = [0u8; 20];
    let mut i = digits.len();
    loop {
        i -= 1;
        digits[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    out.push_str(std::str::from_utf8(&digits[i..]).expect("decimal digits are ASCII"));
}

#[inline]
pub(super) fn push_usize(out: &mut String, n: usize) {
    push_u64(out, n as u64);
}

#[inline]
pub(super) fn char_len(s: &str) -> usize {
    if s.is_ascii() {
        s.len()
    } else {
        s.chars().count()
    }
}

/// Appends the forward-slash display form of `path` (relative to `cwd` if inside it)
/// directly to `out` without allocating an intermediate `String`.
pub(super) fn push_display_path(out: &mut String, path: &Path, cwd: Option<&Path>) {
    let shown = cwd
        .and_then(|cwd| path.strip_prefix(cwd).ok())
        .unwrap_or(path);
    match shown.to_str() {
        Some(s) => {
            if std::path::MAIN_SEPARATOR == '/' || !s.contains(std::path::MAIN_SEPARATOR) {
                out.push_str(s);
            } else {
                for (i, part) in s.split(std::path::MAIN_SEPARATOR).enumerate() {
                    if i > 0 {
                        out.push('/');
                    }
                    out.push_str(part);
                }
            }
        }
        None => {
            let lossy = shown.to_string_lossy();
            if std::path::MAIN_SEPARATOR == '/' {
                out.push_str(&lossy);
            } else {
                for (i, part) in lossy.split(std::path::MAIN_SEPARATOR).enumerate() {
                    if i > 0 {
                        out.push('/');
                    }
                    out.push_str(part);
                }
            }
        }
    }
}

pub(super) fn display_path_string(path: &Path, cwd: Option<&Path>) -> String {
    let mut out = String::with_capacity(path.as_os_str().len());
    push_display_path(&mut out, path, cwd);
    out
}

/// Whether `pattern` contains no regex metacharacters and no line breaks, so an
/// exact byte search is 100% equivalent to regex search when case-sensitive.
pub(super) fn is_plain_literal(pattern: &str) -> bool {
    !pattern.is_empty()
        && !pattern.contains('\n')
        && !pattern.bytes().any(|b| {
            matches!(
                b,
                b'\\'
                    | b'.'
                    | b'+'
                    | b'*'
                    | b'?'
                    | b'('
                    | b')'
                    | b'|'
                    | b'['
                    | b']'
                    | b'{'
                    | b'}'
                    | b'^'
                    | b'$'
            )
        })
}

/// Conservatively checks whether a regex pattern cannot match `\n`, uses no
/// line/text anchors (`^`, `$`, `\A`, `\z`) or inline flags, and therefore
/// produces identical line matches when run on a whole-file slice vs line-by-line.
pub(super) fn is_single_line_safe(pattern: &str) -> bool {
    if pattern.is_empty() {
        return false;
    }
    let bytes = pattern.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b < 0x20 {
            return false;
        }
        match b {
            b'^' | b'$' => return false,
            b'\\' => {
                i += 1;
                if i >= bytes.len() {
                    return false;
                }
                let next = bytes[i];
                match next {
                    b'd' | b'w' | b'S' => {}
                    b'b' => {
                        if bytes.get(i + 1) == Some(&b'{') {
                            return false;
                        }
                    }
                    c if c.is_ascii_punctuation() => {}
                    _ => return false,
                }
            }
            b'(' => {
                if bytes.get(i + 1) == Some(&b'?') {
                    if bytes.get(i + 2) != Some(&b':') {
                        return false;
                    }
                    i += 2;
                }
            }
            b'[' => {
                i += 1;
                if bytes.get(i) == Some(&b'^') {
                    return false;
                }
                let mut closed = false;
                let mut first = true;
                while i < bytes.len() {
                    let cb = bytes[i];
                    if cb < 0x20 || cb == b'[' {
                        return false;
                    }
                    if cb == b']' && !first {
                        closed = true;
                        break;
                    }
                    if cb == b'\\' {
                        i += 1;
                        if i >= bytes.len() {
                            return false;
                        }
                        let next = bytes[i];
                        if !matches!(next, b'd' | b'w' | b'S') && !next.is_ascii_punctuation() {
                            return false;
                        }
                    }
                    first = false;
                    i += 1;
                }
                if !closed {
                    return false;
                }
            }
            _ => {}
        }
        i += 1;
    }
    true
}

enum FastMatcher<'a> {
    Literal(Box<Finder<'a>>),
    Regex(regex::bytes::Regex),
}

impl FastMatcher<'_> {
    fn binary_miss(&self, bytes: &[u8]) -> bool {
        // UTF-16 must be decoded before binary detection. The streaming
        // searcher may report a match *before* the first NUL, so keep that
        // path when the prefix could match, including at a word boundary.
        if bytes.starts_with(b"\xff\xfe") || bytes.starts_with(b"\xfe\xff") {
            return false;
        }
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        memchr(0, bytes).is_some_and(|i| self.find(&bytes[..i]).is_none())
    }

    #[inline]
    fn find(&self, haystack: &[u8]) -> Option<(usize, usize)> {
        match self {
            Self::Literal(finder) => finder
                .find(haystack)
                .map(|start| (start, start + finder.needle().len())),
            Self::Regex(re) => re.find(haystack).map(|m| (m.start(), m.end())),
        }
    }
}

/// Prepared matchers shared across worker threads without compiling redundant
/// regex engines.
pub(super) struct PreparedSearch<'a> {
    pub(super) query: &'a Query<'a>,
    fast: Option<FastMatcher<'a>>,
    fallback_matcher: OnceLock<std::result::Result<grep_regex::RegexMatcher, String>>,
    exact: OnceLock<Option<regex::bytes::Regex>>,
    pattern_for_regex: Cow<'a, str>,
    pub(super) decide: bool,
    pub(super) names_cr: bool,
    pub(super) clipped: &'a AtomicBool,
}

impl<'a> PreparedSearch<'a> {
    pub(super) fn new(query: &'a Query<'a>, clipped: &'a AtomicBool) -> Result<Self> {
        let ignore_case = query.ignore_case;
        let strict = query.strict;

        // Fast path 1: case-sensitive plain literal (zero regex engines compiled!).
        if !ignore_case
            && !query.pattern.is_empty()
            && !query.pattern.contains('\n')
            && (query.literal || is_plain_literal(query.pattern))
        {
            return Ok(Self {
                query,
                fast: Some(FastMatcher::Literal(Box::new(Finder::new(
                    query.pattern.as_bytes(),
                )))),
                fallback_matcher: OnceLock::new(),
                exact: OnceLock::new(),
                pattern_for_regex: Cow::Borrowed(query.pattern),
                decide: false,
                names_cr: query.pattern.contains('\r'),
                clipped,
            });
        }

        // Literal containing a newline: reject immediately when non-strict.
        if query.literal && query.pattern.contains('\n') && !strict {
            return Err(crate::input(
                "the pattern needs a line break, but find searches one line at a time; \
                 use $ for the end of a line",
            ));
        }

        let pattern: Cow<'a, str> = if query.literal {
            Cow::Owned(regex::escape(query.pattern))
        } else {
            Cow::Borrowed(query.pattern)
        };

        // Fast path 2: single-line-safe regex (compile ONE regex::bytes::Regex;
        // defer grep_regex::RegexMatcher until a >64KB or UTF-16 file is seen).
        if !query.pattern.contains('\n') && (query.literal || is_single_line_safe(&pattern)) {
            // Leave invalid patterns to the regular matcher for consistent diagnostics.
            if let Some(re) = regex::bytes::RegexBuilder::new(&pattern)
                .case_insensitive(ignore_case)
                .build()
                .ok()
                .filter(|re| !re.is_match(b""))
            {
                return Ok(Self {
                    query,
                    fast: Some(FastMatcher::Regex(re)),
                    fallback_matcher: OnceLock::new(),
                    exact: OnceLock::new(),
                    pattern_for_regex: pattern,
                    decide: false,
                    names_cr: false,
                    clipped,
                });
            }
        }

        // General / complex regex path (anchors, `\s`, negated classes, flags, empty-matchable).
        let decide = !query.literal && (pattern.contains('$') || pattern.contains(r"\z")) && {
            let anchors = pattern.replace(r"\\", "").replace(r"\$", "");
            anchors.contains('$') || anchors.contains(r"\z")
        };
        let names_cr = [r"\r", "\r", r"\x0d", r"\x0D"]
            .iter()
            .any(|cr| pattern.contains(cr));

        let fallback_matcher = OnceLock::new();
        let exact = OnceLock::new();

        if decide {
            let compiled_exact = regex::bytes::RegexBuilder::new(&pattern)
                .case_insensitive(ignore_case)
                .build()
                .map_err(|e| regex_error(&pattern, e))?;
            if !strict {
                check_line_break(&pattern, ignore_case)?;
            }
            let trivial = RegexMatcherBuilder::new()
                .build("")
                .map_err(|e| crate::input(e.to_string()))?;
            let _ = exact.set(Some(compiled_exact));
            let _ = fallback_matcher.set(Ok(trivial));
        } else {
            let mut builder = RegexMatcherBuilder::new();
            builder.case_insensitive(ignore_case);
            if query.literal {
                builder.fixed_strings(true);
            }
            let raw_pat = if query.literal {
                query.pattern
            } else {
                &pattern
            };
            let matcher = builder
                .build(raw_pat)
                .map_err(|e| regex_error(&pattern, e))?;
            if !strict {
                check_line_break(&pattern, ignore_case)?;
            }
            let _ = fallback_matcher.set(Ok(matcher));
        }

        Ok(Self {
            query,
            fast: None,
            fallback_matcher,
            exact,
            pattern_for_regex: pattern,
            decide,
            names_cr,
            clipped,
        })
    }

    // The first N global matches cannot include match N+1 of any one file.
    // Still report clipping exactly as an uncapped scan followed by truncation.
    pub(super) fn note_omitted_line(&self, line: &[u8]) {
        if line.len() > self.query.chars && !self.clipped.load(Ordering::Relaxed) {
            let text = String::from_utf8_lossy(line);
            if char_len(text.trim_end_matches(['\r', '\n'])) > self.query.chars {
                self.clipped.store(true, Ordering::Relaxed);
            }
        }
    }

    fn fallback_matcher(&self) -> Result<&grep_regex::RegexMatcher> {
        self.fallback_matcher
            .get_or_init(|| {
                let mut builder = RegexMatcherBuilder::new();
                builder
                    .case_insensitive(self.query.ignore_case)
                    .fixed_strings(self.query.literal)
                    .build(self.query.pattern)
                    .map_err(|e| e.to_string())
            })
            .as_ref()
            .map_err(|e| regex_error(self.query.pattern, e))
    }

    /// Lazily compiles `regex::bytes::Regex` only when needed (`decide` or locating
    /// a match inside a line longer than `query.chars` on the `Searcher` fallback path).
    pub(super) fn exact_regex(&self) -> Option<&regex::bytes::Regex> {
        if let Some(FastMatcher::Regex(re)) = &self.fast {
            return Some(re);
        }
        self.exact
            .get_or_init(|| {
                let pat = if self.query.literal {
                    Cow::Owned(regex::escape(self.query.pattern))
                } else {
                    Cow::Borrowed(self.pattern_for_regex.as_ref())
                };
                regex::bytes::RegexBuilder::new(&pat)
                    .case_insensitive(self.query.ignore_case)
                    .build()
                    .ok()
            })
            .as_ref()
    }

    /// Finds the first match byte range within `text` (falling back to `with_cr`
    /// when `names_cr` or CRLF anchor matching applies).
    pub(super) fn locate_in_line(&self, text: &[u8], with_cr: &[u8]) -> std::ops::Range<usize> {
        if let Some(FastMatcher::Literal(finder)) = &self.fast {
            return finder
                .find(text)
                .or_else(|| finder.find(with_cr))
                .map_or(0..0, |start| start..start + finder.needle().len());
        }
        if let Some(exact) = self.exact_regex() {
            return exact
                .find(text)
                .or_else(|| exact.find(with_cr))
                .map_or(0..0, |m| m.range());
        }
        0..0
    }
}

fn check_line_break(pattern: &str, ignore_case: bool) -> Result<()> {
    let needs = if ignore_case {
        needs_line_break(&format!("(?i){pattern}"))
    } else {
        needs_line_break(pattern)
    };
    if needs {
        return Err(crate::input(
            "the pattern needs a line break, but find searches one line at a time; \
             use $ for the end of a line",
        ));
    }
    Ok(())
}

pub(super) fn build_searcher(query: &Query) -> Searcher {
    SearcherBuilder::new()
        .line_number(!query.files && !query.count)
        .before_context(query.before)
        .after_context(query.after)
        // `grep` reads on and says that the file matches.
        .binary_detection(if query.scope.grep {
            BinaryDetection::convert(0)
        } else {
            BinaryDetection::quit(0)
        })
        .build()
}

/// Per-worker reusable buffers. `Searcher` (which allocates 72 KiB upfront) is
/// initialized lazily only if a file needs fallback (UTF-16, >64 KiB, or complex regex).
#[derive(Default)]
pub(super) struct WorkerState {
    buf: Vec<u8>,
    searcher: Option<Searcher>,
}

enum SmallRead {
    Fits(usize),
    TooLarge,
}

impl WorkerState {
    /// Reads up to `FAST_READ_LIMIT` bytes from `file` into `self.buf`.
    /// When `size_hint` is known (free from Windows `FindNextFileW`), reads in a
    /// single `ReadFile` syscall without a trailing EOF syscall.
    fn read_small(
        &mut self,
        file: &mut File,
        size_hint: Option<u64>,
        probe: Option<&FastMatcher<'_>>,
    ) -> std::io::Result<SmallRead> {
        if let Some(hint) = size_hint {
            let hint = hint as usize;
            if hint > FAST_READ_LIMIT {
                return Ok(SmallRead::TooLarge);
            }
            let want = hint + 1;
            if self.buf.len() < want {
                self.buf.resize(want, 0);
            }
            let mut total = 0usize;
            loop {
                match file.read(&mut self.buf[total..want]) {
                    Ok(0) => return Ok(SmallRead::Fits(total)),
                    Ok(n) => {
                        total += n;
                        #[cfg(windows)]
                        if total < want {
                            return Ok(SmallRead::Fits(total));
                        }
                        if total == want {
                            // File grew past `size_hint` (or stale hardlink metadata):
                            // continue reading up to `FAST_READ_LIMIT + 1`.
                            return self.read_rest(file, total, None);
                        }
                    }
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e),
                }
            }
        }
        if self.buf.len() < INITIAL_UNKNOWN_BUF {
            self.buf.resize(INITIAL_UNKNOWN_BUF, 0);
        }
        self.read_rest(file, 0, probe)
    }

    fn read_rest(
        &mut self,
        file: &mut File,
        mut total: usize,
        probe: Option<&FastMatcher<'_>>,
    ) -> std::io::Result<SmallRead> {
        let cap = FAST_READ_LIMIT + 1;
        loop {
            if total >= cap {
                return Ok(SmallRead::TooLarge);
            }
            if total == self.buf.len() {
                let next = (self.buf.len().max(INITIAL_UNKNOWN_BUF) * 2).min(cap);
                self.buf.resize(next, 0);
            }
            // Unix walks don't supply lengths. Check only a full first block
            // so binaries don't grow the buffer and trigger a second pass.
            match file.read(&mut self.buf[total..]) {
                Ok(0) => return Ok(SmallRead::Fits(total)),
                Ok(n) if n == self.buf.len() && probe.is_some_and(|m| m.binary_miss(&self.buf)) => {
                    return Ok(SmallRead::Fits(0))
                }
                Ok(n) => total += n,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
    }

    /// One streaming read per file, including for UTF-16 and large inputs.
    pub(super) fn count_file(
        &mut self,
        counts: &[super::PatternCount<'_>],
        every_line: &grep_regex::RegexMatcher,
        skipped: &Mutex<Skipped>,
        path: &Path,
    ) -> Result<Option<super::Counted>> {
        let searcher = self.searcher.get_or_insert_with(|| {
            SearcherBuilder::new()
                .line_number(false)
                .binary_detection(BinaryDetection::quit(0))
                .build()
        });
        let mut sink = super::CountLines {
            counts,
            hits: [(0, 0); super::MAX_PATTERNS],
            reuse_searcher: false,
            binary: false,
        };
        let result = searcher.search_path(every_line, path, &mut sink);
        if !sink.reuse_searcher {
            self.searcher = None;
        }
        if let Err(e) = result {
            handle_io_error(false, skipped, path, e)?;
            return Ok(None);
        }
        let found = sink.hits[..counts.len()].iter().enumerate();
        let found = found.filter(|(_, (lines, _))| *lines > 0);
        let found = found.map(|(pattern, &(lines, matches))| (pattern, lines, matches));
        Ok(Some((sink.binary, found.collect())))
    }

    pub(super) fn search_file(
        &mut self,
        prepared: &PreparedSearch<'_>,
        skipped: &Mutex<Skipped>,
        path: &Path,
        size_hint: Option<u64>,
    ) -> Result<Option<Hit>> {
        let Some(fast) = &prepared.fast else {
            return self.search_via_searcher_path(prepared, skipped, path);
        };
        if size_hint.is_some_and(|len| len > FAST_READ_LIMIT as u64) {
            return self.search_via_searcher_path(prepared, skipped, path);
        }
        let mut file = match File::open(path) {
            Ok(file) => file,
            Err(e) => return handle_io_error(prepared.query.strict, skipped, path, e),
        };
        // Strict scans must still observe any read error after the first block.
        let probe = (!prepared.query.strict && !prepared.query.scope.grep).then_some(fast);
        let len = match self.read_small(&mut file, size_hint, probe) {
            Ok(SmallRead::Fits(len)) => len,
            Ok(SmallRead::TooLarge) => {
                if let Err(e) = file.seek(SeekFrom::Start(0)) {
                    return handle_io_error(prepared.query.strict, skipped, path, e);
                }
                return self.search_via_searcher_file(prepared, skipped, path, &file);
            }
            Err(e) => return handle_io_error(prepared.query.strict, skipped, path, e),
        };
        if len == 0 {
            return Ok(None);
        }
        // UTF-16 BOM: hand the already-read buffer straight to `Searcher::search_slice`
        // (which transcodes UTF-16) without re-opening or re-reading the file.
        if self.buf[..len].starts_with(&[0xFF, 0xFE]) || self.buf[..len].starts_with(&[0xFE, 0xFF])
        {
            let searcher = self
                .searcher
                .get_or_insert_with(|| build_searcher(prepared.query));
            let matcher = prepared.fallback_matcher()?;
            let mut lines = make_lines(prepared);
            let slice = &self.buf[..len];
            let result = searcher.search_slice(matcher, slice, &mut lines);
            if !lines.reuse_searcher {
                self.searcher = None;
            }
            if let Err(e) = result {
                return handle_io_error(prepared.query.strict, skipped, path, e);
            }
            return Ok((lines.matches > 0).then(|| Hit {
                path: path.to_path_buf(),
                matches: lines.matches,
                shown: lines.shown,
                binary: lines.binary,
            }));
        }
        let raw = &self.buf[..len];
        let data = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(raw);
        if data.is_empty() {
            return Ok(None);
        }
        match scan_slice(fast, data, prepared, path) {
            Ok(hit) => Ok(hit),
            Err(e) => handle_io_error(prepared.query.strict, skipped, path, e),
        }
    }

    fn search_via_searcher_path(
        &mut self,
        prepared: &PreparedSearch<'_>,
        skipped: &Mutex<Skipped>,
        path: &Path,
    ) -> Result<Option<Hit>> {
        let searcher = self
            .searcher
            .get_or_insert_with(|| build_searcher(prepared.query));
        let matcher = prepared.fallback_matcher()?;
        let mut lines = make_lines(prepared);
        let result = searcher.search_path(matcher, path, &mut lines);
        if !lines.reuse_searcher {
            self.searcher = None;
        }
        if let Err(e) = result {
            return handle_io_error(prepared.query.strict, skipped, path, e);
        }
        Ok((lines.matches > 0).then(|| Hit {
            path: path.to_path_buf(),
            matches: lines.matches,
            shown: lines.shown,
            binary: lines.binary,
        }))
    }

    fn search_via_searcher_file(
        &mut self,
        prepared: &PreparedSearch<'_>,
        skipped: &Mutex<Skipped>,
        path: &Path,
        file: &File,
    ) -> Result<Option<Hit>> {
        let searcher = self
            .searcher
            .get_or_insert_with(|| build_searcher(prepared.query));
        let matcher = prepared.fallback_matcher()?;
        let mut lines = make_lines(prepared);
        let result = searcher.search_file(matcher, file, &mut lines);
        if !lines.reuse_searcher {
            self.searcher = None;
        }
        if let Err(e) = result {
            return handle_io_error(prepared.query.strict, skipped, path, e);
        }
        Ok((lines.matches > 0).then(|| Hit {
            path: path.to_path_buf(),
            matches: lines.matches,
            shown: lines.shown,
            binary: lines.binary,
        }))
    }
}

fn make_lines<'a>(prepared: &'a PreparedSearch<'a>) -> Lines<'a> {
    Lines {
        reuse_searcher: false,
        query: prepared.query,
        prepared,
        decide: prepared.decide,
        names_cr: prepared.names_cr,
        clipped: prepared.clipped,
        matches: 0,
        shown: String::new(),
        last_shown: 0,
        last_match: 0,
        before: VecDeque::new(),
        in_binary: false,
        binary: false,
    }
}

fn handle_io_error(
    strict: bool,
    skipped: &Mutex<Skipped>,
    path: &Path,
    e: std::io::Error,
) -> Result<Option<Hit>> {
    if strict {
        return Err(failed(format!("{}: {e}", display(path))));
    }
    skipped.lock().unwrap().add_path(path, e);
    Ok(None)
}

fn scan_slice(
    fast: &FastMatcher<'_>,
    data: &[u8],
    prepared: &PreparedSearch<'_>,
    path: &Path,
) -> std::io::Result<Option<Hit>> {
    let query = prepared.query;
    // `grep -c` ends a line at a NUL in a binary file, as the searcher of the larger files
    // does. It is done before the first search, because this changes what `^` and `$` match.
    let converted: Vec<u8>;
    let data = if query.count && query.scope.grep && has_nul(data) {
        converted = data
            .iter()
            .map(|&b| if b == 0 { b'\n' } else { b })
            .collect();
        &converted[..]
    } else {
        data
    };
    // Scan for the first match BEFORE binary detection: non-matching files
    // (typically the vast majority) only touch memory once.
    let Some((first_start, first_end)) = fast.find(data) else {
        return Ok(None);
    };
    // Exact `BinaryDetection::quit(0)` parity for files <= 64 KiB:
    // if any NUL byte appears anywhere in the buffer, quit with 0 matches.
    if has_nul(data) {
        if !query.scope.grep {
            return Ok(None);
        }
        if !query.files && !query.count {
            return Ok(Some(Hit {
                path: path.to_path_buf(),
                matches: 1,
                shown: String::new(),
                binary: true,
            }));
        }
    }

    // Mode 1: `--files`
    if query.files {
        if query.strict {
            let line_start = rfind_nl(&data[..first_start]).map_or(0, |i| i + 1);
            let line_end = find_nl(&data[first_end..]).map_or(data.len(), |i| first_end + i + 1);
            std::str::from_utf8(&data[line_start..line_end]).map_err(std::io::Error::other)?;
        }
        return Ok(Some(Hit {
            path: path.to_path_buf(),
            matches: 1,
            shown: String::new(),
            binary: false,
        }));
    }

    // Mode 2: `--count`
    if query.count {
        let mut matches = 0usize;
        let mut pos = 0usize;
        let mut m = (first_start, first_end);
        loop {
            let abs_start = pos + m.0;
            let abs_end = pos + m.1;
            let line_end = find_nl(&data[abs_end..]).map_or(data.len(), |i| abs_end + i + 1);
            if query.strict {
                let line_start = rfind_nl(&data[pos..abs_start]).map_or(pos, |i| pos + i + 1);
                std::str::from_utf8(&data[line_start..line_end]).map_err(std::io::Error::other)?;
            }
            matches += 1;
            pos = line_end;
            if pos >= data.len() {
                break;
            }
            match fast.find(&data[pos..]) {
                Some(next) => m = next,
                None => break,
            }
        }
        return Ok(Some(Hit {
            path: path.to_path_buf(),
            matches,
            shown: String::new(),
            binary: false,
        }));
    }

    // Mode 3: Matching lines (with or without context).
    let mut shown = String::with_capacity(128);
    let mut matches = 0usize;
    let mut pos = 0usize;
    let mut counted_pos = 0usize;
    let mut line_num: u64 = 1;
    let mut m = (first_start, first_end);

    if query.before == 0 && query.after == 0 {
        let limit = if query.strict {
            usize::MAX
        } else {
            query.max.unwrap_or(usize::MAX)
        };
        loop {
            let abs_start = pos + m.0;
            let abs_end = pos + m.1;
            let line_start = rfind_nl(&data[pos..abs_start]).map_or(pos, |i| pos + i + 1);
            let line_end = find_nl(&data[abs_end..]).map_or(data.len(), |i| abs_end + i + 1);
            let line = &data[line_start..line_end];
            if matches < limit {
                line_num += count_newlines(&data[counted_pos..line_start]);
                counted_pos = line_start;
                push_matched_line(
                    &mut shown,
                    line_num,
                    line,
                    abs_start - line_start,
                    abs_end - line_start,
                    query.chars,
                    query.strict,
                    prepared.clipped,
                )?;
            } else {
                prepared.note_omitted_line(line);
            }
            matches += 1;
            pos = line_end;
            if pos >= data.len() {
                break;
            }
            match fast.find(&data[pos..]) {
                Some(next) => m = next,
                None => break,
            }
        }
        return Ok(Some(Hit {
            path: path.to_path_buf(),
            matches,
            shown,
            binary: false,
        }));
    }

    // Context mode (`before > 0 || after > 0`).
    let mut last_shown_line: u64 = 0;
    let mut last_shown_end: usize = 0;
    let mut pending_after_pos: usize = 0;
    let mut pending_after_line: u64 = 0;
    let mut pending_after_left: usize = 0;

    loop {
        let abs_start = pos + m.0;
        let abs_end = pos + m.1;
        let line_start = rfind_nl(&data[pos..abs_start]).map_or(pos, |i| pos + i + 1);
        let line_end = find_nl(&data[abs_end..]).map_or(data.len(), |i| abs_end + i + 1);
        line_num += count_newlines(&data[counted_pos..line_start]);
        counted_pos = line_start;

        // 1. Flush any after-context lines from the previous match that precede `line_start`.
        while pending_after_left > 0 && pending_after_pos < line_start {
            let next_end = find_nl(&data[pending_after_pos..line_start])
                .map_or(line_start, |i| pending_after_pos + i + 1);
            if last_shown_line > 0 && pending_after_line > last_shown_line + 1 {
                shown.push_str("--\n");
            }
            push_context_line(
                &mut shown,
                pending_after_line,
                &data[pending_after_pos..next_end],
                query.chars,
                prepared.clipped,
            );
            last_shown_line = pending_after_line;
            last_shown_end = next_end;
            pending_after_pos = next_end;
            pending_after_line += 1;
            pending_after_left -= 1;
        }
        pending_after_left = 0;

        // 2. Emit up to `query.before` lines immediately before `line_start`, not repeating
        //    anything already shown (`last_shown_end`).
        if query.before > 0 && line_start > last_shown_end {
            let mut before_start = line_start;
            let mut before_count = 0usize;
            while before_count < query.before && before_start > last_shown_end {
                let search_end = before_start - 1; // byte before the `\n` ending that line
                before_start = rfind_nl(&data[last_shown_end..search_end])
                    .map_or(last_shown_end, |i| last_shown_end + i + 1);
                before_count += 1;
            }
            let mut ctx_line = line_num - before_count as u64;
            if last_shown_line > 0 && ctx_line > last_shown_line + 1 {
                shown.push_str("--\n");
            }
            let mut cursor = before_start;
            while cursor < line_start {
                let next_end =
                    find_nl(&data[cursor..line_start]).map_or(line_start, |i| cursor + i + 1);
                push_context_line(
                    &mut shown,
                    ctx_line,
                    &data[cursor..next_end],
                    query.chars,
                    prepared.clipped,
                );
                cursor = next_end;
                ctx_line += 1;
            }
        } else if last_shown_line > 0 && line_num > last_shown_line + 1 {
            shown.push_str("--\n");
        }

        // 3. Emit the matching line itself.
        let line = &data[line_start..line_end];
        push_matched_line(
            &mut shown,
            line_num,
            line,
            abs_start - line_start,
            abs_end - line_start,
            query.chars,
            query.strict,
            prepared.clipped,
        )?;
        last_shown_line = line_num;
        last_shown_end = line_end;
        matches += 1;

        if query.after > 0 {
            pending_after_pos = line_end;
            pending_after_line = line_num + 1;
            pending_after_left = query.after;
        }

        pos = line_end;
        if pos >= data.len() {
            break;
        }
        match fast.find(&data[pos..]) {
            Some(next) => m = next,
            None => break,
        }
    }

    // Flush trailing after-context after the final match.
    while pending_after_left > 0 && pending_after_pos < data.len() {
        let next_end =
            find_nl(&data[pending_after_pos..]).map_or(data.len(), |i| pending_after_pos + i + 1);
        push_context_line(
            &mut shown,
            pending_after_line,
            &data[pending_after_pos..next_end],
            query.chars,
            prepared.clipped,
        );
        pending_after_pos = next_end;
        pending_after_line += 1;
        pending_after_left -= 1;
    }

    Ok(Some(Hit {
        path: path.to_path_buf(),
        matches,
        shown,
        binary: false,
    }))
}

#[allow(clippy::too_many_arguments)]
fn push_matched_line(
    shown: &mut String,
    number: u64,
    line: &[u8],
    rel_start: usize,
    rel_end: usize,
    chars: usize,
    strict: bool,
    clipped: &AtomicBool,
) -> std::io::Result<()> {
    match std::str::from_utf8(line) {
        Ok(text) => {
            let trimmed = text.trim_end_matches(['\r', '\n']);
            push_formatted_line(
                shown,
                number,
                ':',
                trimmed,
                (rel_start.min(trimmed.len()), rel_end.min(trimmed.len())),
                chars,
                clipped,
            );
            Ok(())
        }
        Err(e) if strict => Err(std::io::Error::other(e)),
        Err(_) => {
            let text = String::from_utf8_lossy(line);
            let trimmed = text.trim_end_matches(['\r', '\n']);
            let at = if trimmed.len() > chars {
                let s = String::from_utf8_lossy(&line[..rel_start.min(line.len())]).len();
                let e = String::from_utf8_lossy(&line[..rel_end.min(line.len())]).len();
                (s.min(trimmed.len()), e.min(trimmed.len()))
            } else {
                (0, 0)
            };
            push_formatted_line(shown, number, ':', trimmed, at, chars, clipped);
            Ok(())
        }
    }
}

fn push_context_line(
    shown: &mut String,
    number: u64,
    line: &[u8],
    chars: usize,
    clipped: &AtomicBool,
) {
    let text = String::from_utf8_lossy(line);
    let trimmed = text.trim_end_matches(['\r', '\n']);
    push_formatted_line(shown, number, '-', trimmed, (0, 0), chars, clipped);
}

#[inline]
pub(super) fn push_formatted_line(
    shown: &mut String,
    number: u64,
    mark: char,
    trimmed: &str,
    at: (usize, usize),
    chars: usize,
    clipped: &AtomicBool,
) {
    push_u64(shown, number);
    shown.push(mark);
    shown.push(' ');
    if trimmed.len() <= chars {
        shown.push_str(trimmed);
        shown.push('\n');
        return;
    }
    if char_len(trimmed) > chars {
        clipped.store(true, Ordering::Relaxed);
        shown.push_str(&clip_around(trimmed, at.0, at.1, chars));
    } else {
        shown.push_str(trimmed);
    }
    shown.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::keep_matches_str;

    #[test]
    fn binary_probe_reads_one_block_without_hiding_text_or_earlier_hits() {
        use std::io::Write;
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(b"SQLite format 3\0").unwrap();
        file.write_all(&vec![0; FAST_READ_LIMIT * 2]).unwrap();
        let mut worker = WorkerState::default();
        let literal = FastMatcher::Literal(Box::new(Finder::new(b"needle")));
        for matcher in [
            literal,
            FastMatcher::Regex(regex::bytes::Regex::new(r"\bneedle\b").unwrap()),
        ] {
            file.rewind().unwrap();
            assert!(matches!(
                worker.read_small(&mut file, None, Some(&matcher)).unwrap(),
                SmallRead::Fits(0)
            ));
            assert_eq!(file.stream_position().unwrap(), INITIAL_UNKNOWN_BUF as u64);
            assert_eq!(worker.buf.len(), INITIAL_UNKNOWN_BUF);
            assert!(matcher.binary_miss(b"header\0needle"));
            assert!(!matcher.binary_miss(b"needle\0payload"));
            assert!(!matcher.binary_miss(b"\xef\xbb\xbfneedle\n\0"));
            assert!(!matcher.binary_miss(b"\xff\xfen\0e\0"));
            assert!(!matcher.binary_miss(b"\xfe\xff\0n\0e"));
            assert!(!matcher.binary_miss(b"ordinary text"));
        }
        file.rewind().unwrap();
        assert!(matches!(
            worker.read_small(&mut file, None, None).unwrap(),
            SmallRead::TooLarge
        ));
    }

    #[test]
    fn single_line_safety_classifier_is_sound() {
        for safe in [
            "useTranslation",
            r"export function C[0-9]*[37]\(",
            r"\buseTranslation\b",
            r"(?:foo|bar)\d+",
            r"[a-zA-Z0-9_]+",
            r"[]a]",
            r"[\]]",
            r"foo\$bar",
            "café",
            r"\w+\S+",
        ] {
            assert!(is_single_line_safe(safe), "expected safe: {safe:?}");
        }
        for unsafe_pat in [
            "",
            "^foo",
            "foo$",
            r"foo\\$",
            r"a\nb",
            "a\nb",
            "a\rb",
            r"foo\s+bar",
            r"[^a]",
            r"(?s)a.b",
            r"(?i)foo",
            r"[[:space:]]",
            r"foo\r",
            r"\b{start}foo",
            r"\Bfoo",
            r"\Afoo",
            r"foo\z",
            "a[b\nc]",
            r"[\n]",
            r"\W",
            r"\D",
            r"\p{L}",
            "[unclosed",
        ] {
            assert!(
                !is_single_line_safe(unsafe_pat),
                "expected unsafe: {unsafe_pat:?}"
            );
        }
    }

    #[test]
    fn push_u64_formats_boundaries_exactly() {
        for n in [0u64, 1, 9, 10, 42, 999, 1_000_000, u64::MAX] {
            let mut buf = String::new();
            push_u64(&mut buf, n);
            assert_eq!(buf, n.to_string());
        }
    }

    #[test]
    fn keep_matches_str_preserves_after_context_and_drops_later_before_context() {
        let mut lines = String::from("1: first\n2- after1\n--\n4- before2\n5: second\n6- after2\n");
        keep_matches_str(&mut lines, 1, 1);
        assert_eq!(lines, "1: first\n2- after1\n");

        let mut adjacent = String::from("1- before1\n2: first\n3: second\n");
        keep_matches_str(&mut adjacent, 1, 0);
        assert_eq!(adjacent, "1- before1\n2: first\n");
    }
}
