//! File scanning, multi-signal relevance ranking, and compact local snippet extraction.
//!
//! Reuses `crate::search::walk_globs_and_skip`, `crate::files::{display, in_parallel}`,
//! `crate::read::{declared, enclosing_blocks}`, and `crate::search::clip_around`.

use super::query::{
    first_match_span, has_exact_ident, match_term_on_line, split_ident_parts, MatchKind, Query,
};
use crate::{
    files::{display, in_parallel},
    names, read,
    search::{self, clip_around, Skipped},
    Result,
};
use aho_corasick::AhoCorasick;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
    time::Instant,
};

/// Maximum file size read into memory (1 MiB) to avoid large allocations on generated blobs/logs.
const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// Maximum candidate line hits retained per file before snippet grouping.
const MAX_LINE_HITS_PER_FILE: usize = 256;
/// Number of top-scoring lines contributing to a file's content score.
const SCORE_TOP_LINES: usize = 8;
/// Default maximum number of ranked files returned when `--max-files` and `--all` are unset.
const DEFAULT_MAX_FILES: usize = 8;
/// Safety cap on rendered files even with `--all` to avoid huge allocations on massive repos.
const MAX_ALL_FILES: usize = 200;
/// Deterministic batch size between scan-deadline checks.
const SCAN_BATCH: usize = 64;
/// Maximum characters per rendered snippet line before `clip_around` windows around the match.
const SNIPPET_LINE_CHARS: usize = 180;
/// Short declarations up to this many lines are shown whole.
const SHORT_DECL_LINES: usize = 14;
/// Maximum lines kept for a multi-line declaration signature header.
const MAX_DECL_HEADER_LINES: usize = 4;
/// Context lines kept before and after a hit inside a long declaration or outside declarations.
const CONTEXT_WINDOW: usize = 2;

#[derive(Debug, Clone)]
pub enum SnippetLine {
    /// 1-based line number, whether it is a match/declaration line (`:` vs `-`), and clipped text.
    Code {
        number: usize,
        is_match: bool,
        text: String,
    },
    /// Number of omitted lines inside a long declaration snippet.
    Gap(usize),
    /// Informational note (e.g. empty file matched by path).
    Note(String),
}

#[derive(Debug, Clone)]
pub struct Snippet {
    /// 1-based inclusive start line.
    pub start_line: usize,
    /// 1-based inclusive end line.
    pub end_line: usize,
    /// Enclosing declaration name, if known.
    pub decl_name: Option<String>,
    /// Relevance priority `(has_exact_decl, has_exact_ident, group_score)`.
    pub priority: (bool, bool, u64),
    pub lines: Vec<SnippetLine>,
}

#[derive(Debug, Clone)]
pub struct RankedFile {
    pub path: PathBuf,
    pub display_path: String,
    pub score: u64,
    pub reasons: Vec<&'static str>,
    pub snippets: Vec<Snippet>,
    pub imports: Vec<String>,
    pub imported_by: Vec<String>,
}

pub struct ScanResult {
    /// All walked files `(path, display_path)` in deterministic sorted order.
    pub scoped_files: Vec<(PathBuf, String)>,
    /// Selected ranked files with extracted snippets (in descending relevance order).
    pub ranked: Vec<RankedFile>,
    /// Total number of matching files before `max_files` truncation.
    pub total_matched: usize,
    /// Number of files skipped because they exceeded `MAX_FILE_BYTES`.
    pub skipped_large: usize,
    /// Unreadable paths or broken ignore rules encountered during walking/reading.
    pub skipped: Skipped,
    /// Whether the scan stopped early due to the deadline.
    pub stopped_early: bool,
}

#[derive(Default, Clone)]
struct PathMatch {
    hint_hits: u64,
    stem_ident_hits: u64,
    stem_term_mask: u64,
    dir_term_mask: u64,
}

impl PathMatch {
    fn is_empty(&self) -> bool {
        self.hint_hits == 0
            && self.stem_ident_hits == 0
            && self.stem_term_mask == 0
            && self.dir_term_mask == 0
    }

    fn all_term_mask(&self) -> u64 {
        self.stem_term_mask | self.dir_term_mask
    }
}

#[derive(Clone)]
struct DeclInfo {
    first: usize,
    end: usize,
    line: usize,
    name: String,
}

#[derive(Clone)]
struct LineHit {
    line_idx: usize,
    exact_ident_hits: u64,
    exact_mask: u64,
    word_mask: u64,
    part_mask: u64,
    is_comment: bool,
    is_decl_header: bool,
    exact_decl_count: u64,
    decl_name_mask: u64,
    decl: Option<DeclInfo>,
    floor: usize,
    ceiling: usize,
    line_score: u64,
}

impl LineHit {
    fn term_mask(&self) -> u64 {
        self.exact_mask | self.word_mask | self.part_mask
    }
}

struct FileCandidate {
    path: PathBuf,
    display_path: String,
    path_match: PathMatch,
    line_hits: Vec<LineHit>,
    exact_decl_total: u64,
    decl_name_mask: u64,
    all_term_mask: u64,
    has_decl_match: bool,
    has_ident_match: bool,
    has_exact_ident_content: bool,
    has_usage_match: bool,
    score: u64,
}

struct Prefilter {
    all_ac: Option<AhoCorasick>,
    ascii_ac: Option<AhoCorasick>,
}

impl Prefilter {
    fn build(query: &Query) -> Self {
        let mut all_patterns: Vec<&str> = query.terms.iter().map(|t| t.lower.as_str()).collect();
        for ident in &query.exact_idents {
            if !all_patterns.contains(&ident.as_str()) {
                all_patterns.push(ident.as_str());
            }
        }
        let all_ac = if all_patterns.is_empty() {
            None
        } else {
            AhoCorasick::builder()
                .ascii_case_insensitive(true)
                .build(&all_patterns)
                .ok()
        };
        let ascii_patterns: Vec<&str> = all_patterns.into_iter().filter(|p| p.is_ascii()).collect();
        let ascii_ac = if ascii_patterns.is_empty() {
            None
        } else {
            AhoCorasick::builder()
                .ascii_case_insensitive(true)
                .build(&ascii_patterns)
                .ok()
        };
        Self { all_ac, ascii_ac }
    }
}

enum ScanOutcome {
    Matched(FileCandidate),
    Skip,
    TooLarge,
    Unreadable(PathBuf, String),
}

pub fn scan_and_rank(
    query: &Query,
    paths: &[PathBuf],
    globs: &[String],
    deadline_at: Option<Instant>,
    max_files: Option<usize>,
    all: bool,
) -> Result<ScanResult> {
    let (walked, mut skipped) = search::walk_globs_and_skip(paths, globs)?;
    let scoped_files: Vec<(PathBuf, String)> = walked
        .into_iter()
        .map(|p| {
            let disp = display(&p);
            (p, disp)
        })
        .collect();

    let prefilter = Prefilter::build(query);
    let mut candidates: Vec<FileCandidate> = Vec::new();
    let mut skipped_large = 0usize;
    let mut stopped_early = false;

    for (batch_idx, chunk) in scoped_files.chunks(SCAN_BATCH).enumerate() {
        if batch_idx > 0 && deadline_at.is_some_and(|limit| Instant::now() >= limit) {
            stopped_early = true;
            break;
        }
        let batch: Vec<(PathBuf, String)> = chunk.to_vec();
        let outcomes = in_parallel(batch, |(path, disp)| {
            scan_file(path, disp, query, &prefilter)
        });
        for outcome in outcomes {
            match outcome {
                ScanOutcome::Matched(candidate) => candidates.push(candidate),
                ScanOutcome::Skip => {}
                ScanOutcome::TooLarge => skipped_large += 1,
                ScanOutcome::Unreadable(path, reason) => skipped.add_path(&path, reason),
            }
        }
    }

    // Compute document frequency (IDF) across all matching files using deterministic integer math.
    let mut df = [0u64; 64];
    for c in &candidates {
        for (i, count) in df.iter_mut().enumerate().take(query.terms.len()) {
            if (c.all_term_mask & (1u64 << i)) != 0 {
                *count += 1;
            }
        }
    }
    let mut idf = [10u64; 64];
    for (i, term) in query.terms.iter().enumerate() {
        let base = 10 + (100 / (1 + df[i]));
        idf[i] = if term.is_ident {
            base * 2
        } else if term.is_subtoken {
            (base * 7) / 10
        } else {
            base
        };
    }

    for c in &mut candidates {
        finalize_score(c, query, &idf);
    }

    // Total deterministic ordering: exact declarations first, then exact identifier hits,
    // then multi-signal score, exact decl count, term coverage, and display path.
    candidates.sort_by(|a, b| {
        Reverse(a.exact_decl_total > 0)
            .cmp(&Reverse(b.exact_decl_total > 0))
            .then_with(|| {
                Reverse(a.has_exact_ident_content).cmp(&Reverse(b.has_exact_ident_content))
            })
            .then_with(|| Reverse(a.score).cmp(&Reverse(b.score)))
            .then_with(|| Reverse(a.exact_decl_total).cmp(&Reverse(b.exact_decl_total)))
            .then_with(|| {
                Reverse(a.all_term_mask.count_ones()).cmp(&Reverse(b.all_term_mask.count_ones()))
            })
            .then_with(|| a.display_path.cmp(&b.display_path))
    });

    let total_matched = candidates.len();
    let keep = match max_files {
        Some(n) => n,
        None if all => MAX_ALL_FILES,
        None => DEFAULT_MAX_FILES,
    };
    let max_snippets = if all { 5 } else { 3 };

    let mut ranked = Vec::with_capacity(candidates.len().min(keep));
    for candidate in candidates.into_iter().take(keep) {
        let snippets = extract_snippets(&candidate, query, max_snippets);
        let reasons = build_reasons(&candidate);
        ranked.push(RankedFile {
            path: candidate.path,
            display_path: candidate.display_path,
            score: candidate.score,
            reasons,
            snippets,
            imports: Vec::new(),
            imported_by: Vec::new(),
        });
    }

    Ok(ScanResult {
        scoped_files,
        ranked,
        total_matched,
        skipped_large,
        skipped,
        stopped_early,
    })
}

fn score_path(display_path: &str, query: &Query) -> PathMatch {
    let mut pm = PathMatch::default();
    let norm = names::composed(display_path).to_lowercase();

    for hint in &query.path_hints {
        if norm == *hint
            || norm.ends_with(&format!("/{hint}"))
            || (hint.contains('/') && norm.contains(hint.as_str()))
        {
            pm.hint_hits += 1;
        }
    }

    let file_name = display_path.rsplit('/').next().unwrap_or(display_path);
    let stem = file_name.rsplit_once('.').map_or(file_name, |(s, _)| s);
    let stem_lower = names::composed(stem).to_lowercase();
    let stem_parts = split_ident_parts(stem);

    for ident in &query.exact_idents {
        let ident_lower = ident.to_lowercase();
        if stem == ident || stem_lower == ident_lower {
            pm.stem_ident_hits += 1;
        }
    }

    let dir_part = display_path.rsplit_once('/').map_or("", |(dir, _)| dir);
    let dir_parts: Vec<String> = dir_part
        .split('/')
        .filter(|s| !s.is_empty())
        .flat_map(split_ident_parts)
        .collect();

    for (i, term) in query.terms.iter().enumerate() {
        let bit = 1u64 << i;
        let in_stem = stem_lower == term.lower
            || stem_parts.iter().any(|p| p == &term.lower)
            || (term.non_spaced && stem_lower.contains(&term.lower));
        if in_stem {
            pm.stem_term_mask |= bit;
        }
        let in_dir = dir_parts.iter().any(|p| p == &term.lower)
            || (term.non_spaced
                && names::composed(dir_part)
                    .to_lowercase()
                    .contains(&term.lower));
        if in_dir {
            pm.dir_term_mask |= bit;
        }
    }
    pm
}

fn is_test_path(display_path: &str) -> bool {
    let lower = display_path.to_ascii_lowercase();
    let file_name = lower.rsplit('/').next().unwrap_or(&lower);
    lower.starts_with("tests/")
        || lower.starts_with("test/")
        || lower.starts_with("__tests__/")
        || lower.contains("/tests/")
        || lower.contains("/test/")
        || lower.contains("/__tests__/")
        || file_name.contains(".test.")
        || file_name.contains(".spec.")
        || file_name.ends_with("_test.go")
        || file_name.ends_with("_test.rs")
        || file_name.ends_with("_test.py")
        || file_name.starts_with("test_")
}

fn is_comment_line(trimmed: &str) -> bool {
    trimmed.starts_with("//")
        || trimmed.starts_with("/*")
        || trimmed.starts_with('*')
        || trimmed.starts_with("--")
        || trimmed.starts_with("<!--")
        || trimmed
            .strip_prefix('#')
            .is_some_and(|rest| !rest.starts_with('[') && !rest.starts_with('!'))
}

/// Decode bytes as UTF-8 (optional BOM) or BOM-marked UTF-16, returning `None` for binary files.
fn decode_text_bytes(bytes: &[u8]) -> Option<String> {
    if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
        let body = &bytes[2..];
        if !body.len().is_multiple_of(2) {
            return None;
        }
        let le = bytes[0] == 0xff;
        let units = body.as_chunks::<2>().0.iter().map(|pair| {
            if le {
                u16::from_le_bytes(*pair)
            } else {
                u16::from_be_bytes(*pair)
            }
        });
        let text: String = char::decode_utf16(units)
            .collect::<std::result::Result<_, _>>()
            .ok()?;
        return Some(if text.contains("\r\r\n") {
            text.replace("\r\n", "\n")
        } else {
            text
        });
    }
    if bytes.contains(&0) {
        return None;
    }
    let body = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    let raw = std::str::from_utf8(body).ok()?;
    Some(if raw.contains("\r\r\n") {
        raw.replace("\r\n", "\n")
    } else {
        raw.to_owned()
    })
}

fn scan_file(
    path: PathBuf,
    display_path: String,
    query: &Query,
    prefilter: &Prefilter,
) -> ScanOutcome {
    let meta = match fs::metadata(&path) {
        Ok(meta) => meta,
        Err(e) => return ScanOutcome::Unreadable(path, e.to_string()),
    };
    if !meta.is_file() {
        return ScanOutcome::Skip;
    }
    if meta.len() > MAX_FILE_BYTES {
        return ScanOutcome::TooLarge;
    }

    let path_match = score_path(&display_path, query);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) => return ScanOutcome::Unreadable(path, e.to_string()),
    };

    let utf16 = bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]);
    if !utf16 {
        if bytes.contains(&0) {
            return ScanOutcome::Skip;
        }
        if path_match.is_empty() {
            if !query.has_non_ascii
                && prefilter
                    .all_ac
                    .as_ref()
                    .is_some_and(|ac| !ac.is_match(&bytes))
            {
                return ScanOutcome::Skip;
            }
            if query.has_non_ascii
                && bytes.is_ascii()
                && prefilter
                    .ascii_ac
                    .as_ref()
                    .is_none_or(|ac| !ac.is_match(&bytes))
            {
                return ScanOutcome::Skip;
            }
        }
    }

    let Some(text) = decode_text_bytes(&bytes) else {
        return ScanOutcome::Skip;
    };
    drop(bytes);

    let lines: Vec<&str> = text.lines().collect();
    let mut raw_hits: Vec<LineHit> = Vec::new();

    for (line_idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Quick ASCII prefilter per line when query is pure ASCII.
        if !query.has_non_ascii
            && prefilter
                .all_ac
                .as_ref()
                .is_some_and(|ac| !ac.is_match(line.as_bytes()))
        {
            continue;
        }
        let line_lower = if line.is_ascii() {
            line.to_ascii_lowercase()
        } else {
            names::composed(line).to_lowercase()
        };

        let mut exact_mask = 0u64;
        let mut word_mask = 0u64;
        let mut part_mask = 0u64;
        for (i, term) in query.terms.iter().enumerate() {
            let bit = 1u64 << i;
            match match_term_on_line(line, &line_lower, term) {
                MatchKind::ExactIdent => exact_mask |= bit,
                MatchKind::Word => word_mask |= bit,
                MatchKind::Part => part_mask |= bit,
                MatchKind::None => {}
            }
        }
        let mut exact_ident_hits = 0u64;
        for ident in &query.exact_idents {
            if has_exact_ident(line, ident) {
                exact_ident_hits += 1;
            }
        }
        if exact_mask == 0 && word_mask == 0 && part_mask == 0 && exact_ident_hits == 0 {
            continue;
        }

        let is_comment = is_comment_line(trimmed);
        let preliminary = exact_ident_hits * 100
            + (exact_mask.count_ones() as u64) * 60
            + (word_mask.count_ones() as u64) * 30
            + (part_mask.count_ones() as u64) * 15;
        let preliminary = if is_comment {
            preliminary / 2
        } else {
            preliminary
        };

        raw_hits.push(LineHit {
            line_idx,
            exact_ident_hits,
            exact_mask,
            word_mask,
            part_mask,
            is_comment,
            is_decl_header: false,
            exact_decl_count: 0,
            decl_name_mask: 0,
            decl: None,
            floor: 0,
            ceiling: lines.len(),
            line_score: preliminary,
        });
    }

    // Reuse `read::declared` for exact symbol declarations in the query.
    let mut exact_declared: BTreeMap<usize, u64> = BTreeMap::new();
    for ident in &query.exact_idents {
        for (decl_line, _) in read::declared(&text, &path, ident) {
            if decl_line < lines.len() {
                *exact_declared.entry(decl_line).or_insert(0) += 1;
            }
        }
    }

    // Cap retained hits before calling `enclosing_blocks` so huge repetitive files stay fast.
    if raw_hits.len() > MAX_LINE_HITS_PER_FILE {
        raw_hits.sort_by(|a, b| {
            Reverse(a.line_score)
                .cmp(&Reverse(b.line_score))
                .then_with(|| a.line_idx.cmp(&b.line_idx))
        });
        raw_hits.truncate(MAX_LINE_HITS_PER_FILE);
        raw_hits.sort_by_key(|h| h.line_idx);
    }

    // Ensure every exact declaration line is present in `raw_hits`.
    for (&decl_line, &count) in &exact_declared {
        match raw_hits.binary_search_by_key(&decl_line, |h| h.line_idx) {
            Ok(pos) => {
                raw_hits[pos].exact_decl_count = count;
                raw_hits[pos].is_decl_header = true;
            }
            Err(pos) => {
                raw_hits.insert(
                    pos,
                    LineHit {
                        line_idx: decl_line,
                        exact_ident_hits: count,
                        exact_mask: 0,
                        word_mask: 0,
                        part_mask: 0,
                        is_comment: false,
                        is_decl_header: true,
                        exact_decl_count: count,
                        decl_name_mask: 0,
                        decl: None,
                        floor: 0,
                        ceiling: lines.len(),
                        line_score: count * 100,
                    },
                );
            }
        }
    }

    if raw_hits.is_empty() && path_match.is_empty() {
        return ScanOutcome::Skip;
    }

    let mut decl_name_mask = 0u64;
    let mut all_term_mask = path_match.all_term_mask();
    let mut has_decl_match = !exact_declared.is_empty();
    let mut has_ident_match = path_match.stem_ident_hits > 0;
    let mut has_exact_ident_content = !exact_declared.is_empty();
    let mut has_usage_match = false;

    if !raw_hits.is_empty() {
        let targets: Vec<usize> = raw_hits.iter().map(|h| h.line_idx).collect();
        let blocks = read::enclosing_blocks(&lines, &path, &targets);
        for (hit, block_at) in raw_hits.iter_mut().zip(blocks) {
            hit.floor = block_at.floor;
            hit.ceiling = block_at.ceiling;
            if let Some(block) = block_at.block {
                let name_mask = match_decl_name(&block.name, query);
                hit.decl_name_mask = name_mask;
                decl_name_mask |= name_mask;
                if hit.line_idx >= block.first && hit.line_idx <= block.line {
                    hit.is_decl_header = true;
                }
                if hit.is_decl_header || name_mask != 0 {
                    has_decl_match = true;
                }
                hit.decl = Some(DeclInfo {
                    first: block.first.min(lines.len().saturating_sub(1)),
                    end: block.end.min(lines.len()),
                    line: block.line.min(lines.len().saturating_sub(1)),
                    name: block.name,
                });
            }
            all_term_mask |= hit.term_mask() | hit.decl_name_mask;
            if hit.exact_ident_hits > 0 || hit.exact_mask != 0 {
                has_ident_match = true;
                has_exact_ident_content = true;
            }
            if !hit.is_decl_header {
                has_usage_match = true;
            }
        }
    }

    let exact_decl_total: u64 = exact_declared.values().copied().sum();
    ScanOutcome::Matched(FileCandidate {
        path,
        display_path,
        path_match,
        line_hits: raw_hits,
        exact_decl_total,
        decl_name_mask,
        all_term_mask,
        has_decl_match,
        has_ident_match,
        has_exact_ident_content,
        has_usage_match,
        score: 0,
    })
}

fn match_decl_name(decl_name: &str, query: &Query) -> u64 {
    let lower = names::composed(decl_name).to_lowercase();
    let parts = split_ident_parts(decl_name);
    let mut mask = 0u64;
    for (i, term) in query.terms.iter().enumerate() {
        let matches = lower == term.lower
            || parts.iter().any(|p| p == &term.lower)
            || (term.non_spaced && lower.contains(&term.lower))
            || term
                .exact
                .as_ref()
                .is_some_and(|ex| decl_name == ex || decl_name.ends_with(&format!(".{ex}")));
        if matches {
            mask |= 1u64 << i;
        }
    }
    mask
}

fn finalize_score(candidate: &mut FileCandidate, query: &Query, idf: &[u64; 64]) {
    let mut score = 0u64;

    // 1. Exact declarations of queried identifiers rank highest.
    score += candidate.exact_decl_total * 450;

    // 2. Declaration names matching query terms.
    for (i, term) in query.terms.iter().enumerate() {
        if (candidate.decl_name_mask & (1u64 << i)) != 0 {
            score += idf[i] * 3 + if term.is_ident { 120 } else { 0 };
        }
    }

    // 3. Path matches (explicit path hints, stem identifiers, stem/directory terms).
    score += candidate.path_match.hint_hits * 380;
    score += candidate.path_match.stem_ident_hits * 200;
    for (i, &weight) in idf.iter().enumerate().take(query.terms.len()) {
        let bit = 1u64 << i;
        if (candidate.path_match.stem_term_mask & bit) != 0 {
            score += weight * 2;
        } else if (candidate.path_match.dir_term_mask & bit) != 0 {
            score += weight;
        }
    }

    // 4. Score individual lines and sum the top lines (prevents long repetitive files dominating).
    let mut line_scores: Vec<u64> = Vec::with_capacity(candidate.line_hits.len());
    for hit in &mut candidate.line_hits {
        let mut s = hit.exact_decl_count * 260 + hit.exact_ident_hits * 90;
        for (i, &weight) in idf.iter().enumerate().take(query.terms.len()) {
            let bit = 1u64 << i;
            if (hit.exact_mask & bit) != 0 {
                s += weight * 2;
            } else if (hit.word_mask & bit) != 0 {
                s += weight;
            } else if (hit.part_mask & bit) != 0 {
                s += (weight * 7) / 10;
            }
        }
        let line_terms = hit.term_mask().count_ones() as u64;
        if line_terms > 1 {
            s += (line_terms - 1) * 35;
        }
        if hit.is_decl_header {
            s += 140;
        } else if hit.decl_name_mask != 0 {
            s += 45;
        }
        if hit.is_comment && !hit.is_decl_header {
            s /= 2;
        }
        hit.line_score = s;
        line_scores.push(s);
    }
    line_scores.sort_unstable_by_key(|&s| Reverse(s));
    score += line_scores.into_iter().take(SCORE_TOP_LINES).sum::<u64>();

    // 5. Multi-term coverage across the whole file.
    let cov = candidate.all_term_mask.count_ones() as u64;
    score += cov * cov * 30;

    // 6. Dampen test files slightly unless the task asks about tests.
    if !query.wants_tests && is_test_path(&candidate.display_path) {
        score = ((score * 3) / 5).max(u64::from(score > 0));
    }

    candidate.score = score;
}

fn build_reasons(candidate: &FileCandidate) -> Vec<&'static str> {
    let mut reasons = Vec::new();
    if candidate.has_decl_match {
        reasons.push("decl");
    }
    if candidate.has_ident_match {
        reasons.push("ident");
    }
    if !candidate.path_match.is_empty() {
        reasons.push("path");
    }
    if candidate.has_usage_match && (!candidate.has_decl_match || reasons.len() < 3) {
        reasons.push("usage");
    }
    reasons
}

struct UnitGroup {
    first: usize,
    end: usize,
    decl: Option<(usize, String)>,
    /// `(line_idx, line_score, is_exact_decl, is_exact_ident)`
    hits: Vec<(usize, u64, bool, bool)>,
    has_exact_decl: bool,
    has_exact_ident: bool,
    group_score: u64,
}

fn opens_body(line: &str) -> bool {
    let line = line.trim_end();
    line.contains('{')
        || line.ends_with(':')
        || line.ends_with("=>")
        || line.ends_with('=')
        || line.ends_with(';')
}

fn extract_snippets(candidate: &FileCandidate, query: &Query, max_snippets: usize) -> Vec<Snippet> {
    let bytes = match fs::read(&candidate.path) {
        Ok(b) => b,
        Err(_) => return Vec::new(),
    };
    let Some(text) = decode_text_bytes(&bytes) else {
        return Vec::new();
    };
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        return vec![Snippet {
            start_line: 1,
            end_line: 1,
            decl_name: None,
            priority: (false, false, candidate.score),
            lines: vec![SnippetLine::Note("(path match; empty file)".into())],
        }];
    }

    // Path-only match (no line hits): show compact leading lines as an anchor.
    if candidate.line_hits.is_empty() {
        let take = lines.len().min(6);
        let snippet_lines = (0..take)
            .map(|idx| SnippetLine::Code {
                number: idx + 1,
                is_match: false,
                text: clip_around(lines[idx], 0, 0, SNIPPET_LINE_CHARS),
            })
            .collect();
        return vec![Snippet {
            start_line: 1,
            end_line: take,
            decl_name: None,
            priority: (false, false, candidate.score),
            lines: snippet_lines,
        }];
    }

    // Group line hits into declaration units and loose context windows.
    let mut decl_groups: BTreeMap<(usize, usize), UnitGroup> = BTreeMap::new();
    let mut loose_hits: Vec<(&LineHit, usize, usize)> = Vec::new();

    for hit in &candidate.line_hits {
        let is_exact_decl = hit.exact_decl_count > 0;
        let is_exact_ident = hit.exact_ident_hits > 0 || hit.exact_mask != 0;
        if let Some(decl) = &hit.decl {
            let first = decl.first.min(lines.len() - 1);
            let end = decl.end.min(lines.len()).max(first + 1);
            let entry = decl_groups
                .entry((first, end))
                .or_insert_with(|| UnitGroup {
                    first,
                    end,
                    decl: Some((decl.line.min(lines.len() - 1), decl.name.clone())),
                    hits: Vec::new(),
                    has_exact_decl: false,
                    has_exact_ident: false,
                    group_score: 0,
                });
            entry.has_exact_decl |= is_exact_decl;
            entry.has_exact_ident |= is_exact_ident;
            entry
                .hits
                .push((hit.line_idx, hit.line_score, is_exact_decl, is_exact_ident));
            entry.group_score += hit.line_score;
        } else {
            loose_hits.push((hit, hit.floor, hit.ceiling.min(lines.len())));
        }
    }

    let mut groups: Vec<UnitGroup> = decl_groups.into_values().collect();
    // Merge overlapping declaration groups (outermost wins to prevent duplicate lines).
    groups.sort_by_key(|g| (g.first, Reverse(g.end)));
    let mut merged: Vec<UnitGroup> = Vec::new();
    for g in groups {
        match merged.last_mut() {
            Some(last) if g.first < last.end => {
                last.end = last.end.max(g.end);
                last.has_exact_decl |= g.has_exact_decl;
                last.has_exact_ident |= g.has_exact_ident;
                last.hits.extend(g.hits);
                last.group_score += g.group_score;
            }
            _ => merged.push(g),
        }
    }

    // Merge adjacent loose hits into non-overlapping context windows.
    let mut loose_groups: Vec<UnitGroup> = Vec::new();
    for (hit, floor, ceiling) in loose_hits {
        let is_exact_decl = hit.exact_decl_count > 0;
        let is_exact_ident = hit.exact_ident_hits > 0 || hit.exact_mask != 0;
        let floor = merged
            .partition_point(|u| u.end <= hit.line_idx)
            .checked_sub(1)
            .map_or(floor, |at| floor.max(merged[at].end));
        let ceiling = merged
            .get(merged.partition_point(|u| u.first <= hit.line_idx))
            .map_or(ceiling, |u| ceiling.min(u.first));
        let first = hit.line_idx.saturating_sub(CONTEXT_WINDOW).max(floor);
        let end = (hit.line_idx + CONTEXT_WINDOW + 1)
            .min(lines.len())
            .min(ceiling)
            .max(hit.line_idx + 1);
        match loose_groups.last_mut() {
            Some(last) if first <= last.end => {
                last.end = last.end.max(end);
                last.has_exact_decl |= is_exact_decl;
                last.has_exact_ident |= is_exact_ident;
                last.hits
                    .push((hit.line_idx, hit.line_score, is_exact_decl, is_exact_ident));
                last.group_score += hit.line_score;
            }
            _ => loose_groups.push(UnitGroup {
                first,
                end,
                decl: None,
                hits: vec![(hit.line_idx, hit.line_score, is_exact_decl, is_exact_ident)],
                has_exact_decl: is_exact_decl,
                has_exact_ident: is_exact_ident,
                group_score: hit.line_score,
            }),
        }
    }
    merged.append(&mut loose_groups);

    // Pick top-scoring groups (exact declarations and exact identifiers first),
    // then sort chosen snippets by source line order.
    merged.sort_by(|a, b| {
        Reverse(a.has_exact_decl)
            .cmp(&Reverse(b.has_exact_decl))
            .then_with(|| Reverse(a.has_exact_ident).cmp(&Reverse(b.has_exact_ident)))
            .then_with(|| Reverse(a.group_score).cmp(&Reverse(b.group_score)))
            .then_with(|| a.first.cmp(&b.first))
    });
    merged.truncate(max_snippets);
    merged.sort_by_key(|g| g.first);

    merged
        .into_iter()
        .map(|group| render_unit(&group, &lines, query))
        .collect()
}

fn render_unit(group: &UnitGroup, lines: &[&str], query: &Query) -> Snippet {
    let end = group.end.min(lines.len()).max(group.first + 1);
    let mut top_hits = group.hits.clone();
    top_hits.sort_by(|a, b| {
        Reverse(a.2)
            .cmp(&Reverse(b.2))
            .then_with(|| Reverse(a.3).cmp(&Reverse(b.3)))
            .then_with(|| Reverse(a.1).cmp(&Reverse(b.1)))
            .then_with(|| a.0.cmp(&b.0))
    });
    // Inside a long declaration with exact declaration/identifier matches, focus windows
    // on those exact hits so incidental subtoken lines do not bloat the snippet.
    if group.decl.is_some()
        && end - group.first > SHORT_DECL_LINES
        && (group.has_exact_decl || group.has_exact_ident)
    {
        top_hits.retain(|h| h.2 || h.3);
        top_hits.truncate(3);
    } else {
        top_hits.truncate(4);
    }
    let match_set: BTreeSet<usize> = group.hits.iter().map(|&(idx, _, _, _)| idx).collect();

    let kept: Vec<usize> = match &group.decl {
        Some(_) if end - group.first <= SHORT_DECL_LINES => (group.first..end).collect(),
        Some((decl_line, _)) => {
            let mut keep = BTreeSet::new();
            let limit = (*decl_line + MAX_DECL_HEADER_LINES).min(end);
            let header_end = (*decl_line..limit)
                .find(|&at| opens_body(lines[at]))
                .unwrap_or(*decl_line);
            keep.extend(*decl_line..=header_end);
            for &(hit_idx, _, _, _) in &top_hits {
                let lo = hit_idx.saturating_sub(CONTEXT_WINDOW).max(group.first);
                let hi = (hit_idx + CONTEXT_WINDOW + 1).min(end);
                keep.extend(lo..hi);
            }
            let mut ordered: Vec<usize> = Vec::with_capacity(keep.len());
            for idx in keep {
                if let Some(&prev) = ordered.last().filter(|&&prev| idx == prev + 2) {
                    ordered.push(prev + 1);
                }
                ordered.push(idx);
            }
            if end - group.first - ordered.len() <= 2 {
                (group.first..end).collect()
            } else {
                ordered
            }
        }
        None => {
            let mut keep = BTreeSet::new();
            for &(hit_idx, _, _, _) in &top_hits {
                let lo = hit_idx.saturating_sub(CONTEXT_WINDOW).max(group.first);
                let hi = (hit_idx + CONTEXT_WINDOW + 1).min(end);
                keep.extend(lo..hi);
            }
            keep.into_iter().collect()
        }
    };

    let first_shown = kept.first().copied().unwrap_or(group.first);
    let last_shown = kept.last().copied().unwrap_or(first_shown);
    let mut rendered = Vec::with_capacity(kept.len() + 2);
    let mut prev: Option<usize> = None;
    for idx in kept {
        if let Some(p) = prev.filter(|&p| idx > p + 1) {
            rendered.push(SnippetLine::Gap(idx - p - 1));
        }
        let raw = lines[idx];
        let is_match = match_set.contains(&idx);
        let (m_start, m_end) = if is_match {
            first_match_span(raw, query)
        } else {
            (0, 0)
        };
        rendered.push(SnippetLine::Code {
            number: idx + 1,
            is_match,
            text: clip_around(raw, m_start, m_end, SNIPPET_LINE_CHARS),
        });
        prev = Some(idx);
    }

    Snippet {
        start_line: first_shown + 1,
        end_line: last_shown + 1,
        decl_name: group.decl.as_ref().map(|(_, name)| name.clone()),
        priority: (
            group.has_exact_decl,
            group.has_exact_ident,
            group.group_score,
        ),
        lines: rendered,
    }
}
