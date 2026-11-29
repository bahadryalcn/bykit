use crate::{
    failed,
    files::{commit, display, in_parallel, Document},
    input,
    paging::Body,
    Result,
};
use globset::{Glob, GlobSetBuilder};
use grep_regex::RegexMatcherBuilder;
use grep_searcher::{sinks::UTF8, BinaryDetection, SearcherBuilder};
use ignore::{types::TypesBuilder, WalkBuilder, WalkState};
use regex::RegexBuilder;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

pub fn walk(paths: &[PathBuf], globs: &[String], types: &[String]) -> Result<Vec<PathBuf>> {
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
    let pattern = if literal {
        regex::escape(pattern)
    } else {
        pattern.to_owned()
    };
    let matcher = RegexMatcherBuilder::new()
        .case_insensitive(ignore_case)
        .build(&pattern)
        .map_err(|e| input(e.to_string()))?;
    // Same pattern, used only to place the visible window of a long line on its match.
    let locate = regex::RegexBuilder::new(&pattern)
        .case_insensitive(ignore_case)
        .build()
        .map_err(|e| input(e.to_string()))?;
    let paths = walk(paths, globs, types)?;
    let clipped = std::sync::atomic::AtomicBool::new(false);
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
    let failure = std::sync::atomic::AtomicBool::new(false);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .clamp(1, 16)
        .min(chunks.len().max(1));
    let work = || {
        let mut searcher = SearcherBuilder::new()
            .line_number(true)
            .binary_detection(BinaryDetection::quit(0))
            .build();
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
            let result = chunk
                .iter()
                .map(|path| -> Result<Option<Hit>> {
                    let mut lines = Vec::new();
                    let mut matches = 0;
                    searcher
                        .search_path(
                            &matcher,
                            path,
                            UTF8(|line, text| {
                                matches += 1;
                                if !count && !files {
                                    let text = text.trim_end_matches(['\r', '\n']);
                                    // A line of at most `chars` bytes fits whole: no window to place.
                                    if text.len() <= chars {
                                        lines.push(format!("  {line}: {text}"));
                                    } else {
                                        let at = locate
                                            .find(text)
                                            .map_or((0, 0), |m| (m.start(), m.end()));
                                        if text.chars().count() > chars {
                                            clipped
                                                .store(true, std::sync::atomic::Ordering::Relaxed);
                                        }
                                        lines.push(format!(
                                            "  {line}: {}",
                                            clip_around(text, at.0, at.1, chars)
                                        ));
                                    }
                                }
                                Ok(!files)
                            }),
                        )
                        .map_err(|e| failed(format!("{}: {e}", name_of(path))))?;
                    Ok((matches > 0).then(|| Hit {
                        path: name_of(path),
                        matches,
                        lines,
                    }))
                })
                .collect::<Result<Vec<_>>>()
                .map(|hits| hits.into_iter().flatten().collect());
            if result.is_err() {
                failure.store(true, std::sync::atomic::Ordering::Relaxed);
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
    let mut stopped = false;
    for (_, result) in results {
        hits.extend(result?);
    }
    stopped |= claims.stopped();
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
    Ok(Body {
        text: text.join("\n"),
        summary: Some(summary),
        extra: most(&matched),
        total: Some(total),
        partial: stopped.then(|| {
            format!(
                "scan stopped after {}s, narrow the query",
                deadline.unwrap_or_default().as_secs_f64()
            )
        }),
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
