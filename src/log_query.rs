//! Ranked keyword search over log lines (`bykit log --query`).
//!
//! Each line is scored with BM25 weights: a term that appears on few lines counts much more
//! than one on many (a rare error code outranks `error` or `timeout`), and the score is then
//! multiplied by how many distinct query terms the line holds. The best lines are shown with one
//! line of context on each side, in windows that do not overlap.

use crate::{input, paging::Body, search, Result};

/// Query terms beyond this many are ignored.
const MAX_TERMS: usize = 32;
/// Windows shown at most.
const MAX_WINDOWS: usize = 20;
/// Lines of context on each side of a matching line.
const CONTEXT: usize = 1;
// Each chosen window can exclude at most five centers (itself and two on either
// side). Retaining this many top scores yields exactly the same greedy result.
const MAX_CANDIDATES: usize = MAX_WINDOWS * (4 * CONTEXT + 1);
/// BM25 term frequency saturation and length normalization.
const K1: f64 = 1.2;
const B: f64 = 0.75;

/// The lowercase searchable terms of `query`: runs of letters, digits and `_`, each once.
pub(crate) fn terms(query: &str) -> Vec<String> {
    let mut terms: Vec<String> = Vec::new();
    for token in tokens(&query.to_lowercase()) {
        if !terms.iter().any(|term| term == token) {
            terms.push(token.to_owned());
            if terms.len() == MAX_TERMS {
                break;
            }
        }
    }
    terms
}

fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|token| !token.is_empty())
}

/// Whether a line token holds `term`: as its start, or as the start of a `_`-separated part.
fn holds(token: &str, term: &str) -> bool {
    token.starts_with(term) || token.split('_').skip(1).any(|part| part.starts_with(term))
}

fn clip(text: &str) -> String {
    let mut chars = text.char_indices();
    match chars.nth(search::LINE_CHARS) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

struct Hit {
    file: usize,
    line: usize,
    score: f64,
    text: String,
    before: Option<String>,
    after: Option<String>,
}

/// Count term frequencies first, then score every line against those fixed statistics.
pub(crate) struct Ranker {
    query: String,
    terms: Vec<String>,
    files: Vec<String>,
    /// Lines and tokens seen in all files.
    lines: usize,
    tokens: usize,
    /// Lines holding each term.
    frequency: Vec<usize>,
    hits: Vec<Hit>,
    scoring: bool,
    pending: Option<usize>,
    matched: usize,
    /// The current file's line number and previous line.
    number: usize,
    previous: String,
}

impl Ranker {
    pub(crate) fn new(query: &str) -> Result<Self> {
        let terms = terms(query);
        if terms.is_empty() {
            return Err(input(format!(
                "query {query:?} has no searchable terms (letters, digits or _)"
            )));
        }
        Ok(Self {
            query: query.to_owned(),
            frequency: vec![0; terms.len()],
            terms,
            files: Vec::new(),
            lines: 0,
            tokens: 0,
            hits: Vec::new(),
            scoring: false,
            pending: None,
            matched: 0,
            number: 0,
            previous: String::new(),
        })
    }

    pub(crate) fn start_scoring(&mut self) {
        self.scoring = true;
    }

    /// Starts the lines of another file, shown under `name`.
    pub(crate) fn file(&mut self, name: String) {
        if self.scoring {
            self.files.push(name);
        }
        self.pending = None;
        self.number = 0;
        self.previous.clear();
    }

    pub(crate) fn line(&mut self, text: &str) {
        let lower = text.to_lowercase();
        let mut counts: Vec<(usize, u32)> = Vec::new();
        let mut length = 0;
        for token in tokens(&lower) {
            length += 1;
            for (index, term) in self.terms.iter().enumerate() {
                if holds(token, term) {
                    match counts.iter_mut().find(|(seen, _)| *seen == index) {
                        Some((_, count)) => *count += 1,
                        None => counts.push((index, 1)),
                    }
                }
            }
        }
        self.record(text, counts, length);
    }

    /// Keep only prefixes needed for matches, even for a single enormous token.
    pub(crate) fn long_line(
        &mut self,
        first: &str,
        mut next: impl FnMut() -> std::io::Result<(String, bool)>,
    ) -> std::io::Result<()> {
        let limit = self.terms.iter().map(String::len).max().unwrap_or_default();
        let mut prefix = String::new();
        let mut part = String::new();
        let mut seen = [false; MAX_TERMS];
        let mut counts = [0u32; MAX_TERMS];
        let mut length = 0;
        let mut preview = None;
        let mut recent = std::collections::VecDeque::new();
        let history = limit.max(search::LINE_CHARS / 2);
        let mut piece = first.to_owned();
        let mut more = true;
        loop {
            for (pos, raw) in piece
                .char_indices()
                .chain((!more).then_some((piece.len(), ' ')))
            {
                if self.scoring && preview.is_none() && pos < piece.len() {
                    if recent.len() == history {
                        recent.pop_front();
                    }
                    recent.push_back(raw);
                }
                for c in raw.to_lowercase() {
                    let end = !c.is_alphanumeric() && c != '_';
                    let prefix_short = prefix.len() < limit;
                    let part_short = part.len() < limit;
                    if !end && prefix.len() < limit {
                        prefix.push(c);
                    }
                    if !end && c != '_' {
                        if part.len() < limit {
                            part.push(c);
                        }
                        if !(prefix_short && prefix.len() >= limit
                            || part_short && part.len() >= limit)
                        {
                            continue;
                        }
                    }
                    if prefix.is_empty() {
                        continue;
                    }
                    for (i, term) in self.terms.iter().enumerate() {
                        if !seen[i] && (prefix.starts_with(term) || part.starts_with(term)) {
                            seen[i] = true;
                            counts[i] = counts[i].saturating_add(1);
                            if self.scoring && preview.is_none() {
                                let mut excerpt = String::from("…");
                                excerpt.extend(recent.iter());
                                if pos < piece.len() {
                                    excerpt.extend(
                                        piece[pos + raw.len_utf8()..]
                                            .chars()
                                            .take(search::LINE_CHARS / 2),
                                    );
                                }
                                preview = Some(clip(&excerpt));
                            }
                        }
                    }
                    if end || c == '_' {
                        part.clear();
                    }
                    if end {
                        length += 1;
                        seen.fill(false);
                        prefix.clear();
                    }
                }
            }
            if !more {
                break;
            }
            (piece, more) = next()?;
        }
        let counts = counts
            .into_iter()
            .enumerate()
            .filter(|(_, n)| *n > 0)
            .collect();
        self.record(preview.as_deref().unwrap_or(first), counts, length);
        Ok(())
    }

    fn record(&mut self, text: &str, counts: Vec<(usize, u32)>, length: usize) {
        self.number += 1;
        if let Some(index) = self.pending.take() {
            self.hits[index].after = Some(clip(text));
        }
        if !self.scoring {
            self.lines += 1;
            self.tokens += length;
            for (index, _) in counts {
                self.frequency[index] += 1;
            }
            return;
        }
        if !counts.is_empty() {
            self.matched += 1;
            let score = self.score(&counts, length);
            // Insert after equal scores to keep the original file and line order.
            let index = self.hits.partition_point(|hit| hit.score >= score);
            if index < MAX_CANDIDATES {
                self.hits.insert(
                    index,
                    Hit {
                        score,
                        file: self.files.len() - 1,
                        line: self.number,
                        text: clip(text),
                        before: (self.number > 1).then(|| clip(&self.previous)),
                        after: None,
                    },
                );
                self.hits.truncate(MAX_CANDIDATES);
                self.pending = Some(index);
            }
        }
        self.previous.clear();
        self.previous.push_str(text);
    }

    fn score(&self, counts: &[(usize, u32)], length: usize) -> f64 {
        let lines = self.lines.max(1) as f64;
        let average = (self.tokens as f64 / lines).max(1.0);
        let norm = K1 * (1.0 - B + B * length as f64 / average);
        let weight: f64 = counts
            .iter()
            .map(|&(index, count)| {
                let frequency = self.frequency[index] as f64;
                let rarity = (1.0 + (lines - frequency + 0.5) / (frequency + 0.5)).ln();
                let count = f64::from(count);
                rarity * count * (K1 + 1.0) / (count + norm)
            })
            .sum();
        weight * counts.len() as f64
    }

    pub(crate) fn finish(self) -> Body {
        if self.matched == 0 {
            return Body {
                text: format!("no lines matched query {:?}", self.query),
                total: Some(0),
                summary: Some("0 matching lines".into()),
                ..Default::default()
            };
        }
        let mut chosen: Vec<&Hit> = Vec::new();
        for hit in &self.hits {
            if chosen.len() == MAX_WINDOWS {
                break;
            }
            let overlaps = chosen.iter().any(|other| {
                other.file == hit.file && other.line.abs_diff(hit.line) <= 2 * CONTEXT
            });
            if !overlaps {
                chosen.push(hit);
            }
        }
        let mut lines = Vec::new();
        for (index, hit) in chosen.iter().enumerate() {
            if index > 0 {
                lines.push("--".into());
            }
            let name = &self.files[hit.file];
            if let Some(before) = &hit.before {
                lines.push(format!("{name}:{}: {before}", hit.line - 1));
            }
            lines.push(format!("{name}:{}: {}", hit.line, hit.text));
            if let Some(after) = &hit.after {
                lines.push(format!("{name}:{}: {after}", hit.line + 1));
            }
        }
        Body {
            text: lines.join("\n"),
            total: Some(self.matched),
            summary: Some(format!(
                "{}; {} by rank",
                search::plural(self.matched, "matching line"),
                search::plural(chosen.len(), "window")
            )),
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rank(query: &str, files: &[(&str, &str)]) -> Body {
        let mut ranker = Ranker::new(query).expect("terms");
        for scoring in [false, true] {
            if scoring {
                ranker.start_scoring();
            }
            for (name, text) in files {
                ranker.file((*name).to_owned());
                for line in text.lines() {
                    ranker.line(line);
                }
            }
        }
        ranker.finish()
    }

    #[test]
    fn rare_late_hit_keeps_its_context_after_dense_matches() {
        let mut log = "error\n".repeat(100_001);
        log.push_str("before\nerror invoice\nafter\n");
        let body = rank("error invoice", &[("app", &log)]);
        assert!(body
            .text
            .starts_with("app:100002: before\napp:100003: error invoice\napp:100004: after"));
        assert_eq!(body.total, Some(100_002));
        assert!(body.partial.is_none());
        assert_eq!(body.text.split("\n--\n").count(), MAX_WINDOWS);
    }

    #[test]
    fn terms_are_lowercase_unique_words() {
        assert_eq!(
            terms("Timeout INV-4417 timeout err_42"),
            ["timeout", "inv", "4417", "err_42"]
        );
        assert!(terms(" -- !! ").is_empty());
        assert!(Ranker::new("--- ...").is_err());
    }

    #[test]
    fn rare_terms_outrank_common_ones() {
        let mut log = String::new();
        for n in 0..40 {
            log.push_str(&format!("info request {n} error timeout retrying\n"));
        }
        log.push_str("warn payment failed for invoice INV-4417\n");
        log.push_str("info done\n");
        let body = rank("error invoice 4417", &[("app.log", &log)]);
        let first = body.text.lines().nth(1).expect("hit line");
        assert_eq!(
            first,
            "app.log:41: warn payment failed for invoice INV-4417"
        );
        assert!(body.text.starts_with("app.log:40: "), "{}", body.text);
        assert!(body.text.contains("app.log:42: info done"));
        assert_eq!(body.total, Some(41));
    }

    #[test]
    fn windows_do_not_overlap_and_ties_keep_file_order() {
        let body = rank(
            "boom",
            &[("b.log", "x\nboom\nboom\ny\n"), ("a.log", "boom\nz\n")],
        );
        let windows: Vec<&str> = body.text.split("\n--\n").collect();
        assert_eq!(windows.len(), 2, "{}", body.text);
        assert!(windows[1].contains("a.log:1: boom"));
        assert!(windows[0].contains("b.log:2: boom"));
        assert!(!windows[0].starts_with("b.log:0"));
    }

    #[test]
    fn no_match_is_explicit() {
        let body = rank("missing", &[("a.log", "alpha\nbeta\n")]);
        assert_eq!(body.text, "no lines matched query \"missing\"");
        assert_eq!(body.total, Some(0));
    }

    #[test]
    fn terms_match_word_starts_and_snake_case_parts() {
        assert!(holds("timeouterror", "timeout"));
        assert!(holds("payment_failed", "failed"));
        assert!(!holds("retimeout", "timeout"));
    }
}
