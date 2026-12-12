//! Task query parsing, identifier extraction (including camelCase/snake_case/qualified),
//! path hints, and Unicode-safe boundary matching.

use crate::{input, names, Result};
use std::collections::HashSet;

/// Cap distinct query terms to keep prefilters and scoring bitmasks bounded (fits in `u64`).
const MAX_TERMS: usize = 32;
/// Cap exact identifiers to bound `read::declared` lookups per candidate file.
const MAX_EXACT_IDENTS: usize = 16;

#[derive(Debug, Clone)]
pub struct Term {
    /// Lowercase NFC-normalized text.
    pub lower: String,
    /// Original casing when extracted as a code identifier.
    pub exact: Option<String>,
    /// True for compound/code identifiers (higher weight than plain words).
    pub is_ident: bool,
    /// True for sub-tokens split from camelCase, snake_case, kebab-case, or paths.
    pub is_subtoken: bool,
    /// True when the term contains non-spaced scripts (e.g. CJK) that match as substrings.
    pub non_spaced: bool,
}

#[derive(Debug, Clone)]
pub struct Query {
    pub raw: String,
    /// Exact identifiers for declaration lookup and exact-case scoring.
    pub exact_idents: Vec<String>,
    /// Distinct search terms (at most `MAX_TERMS`, indexed `0..terms.len()` for bitmasks).
    pub terms: Vec<Term>,
    /// Normalized lowercase path hints (using `/`), e.g. `src/auth.rs` or `jwt.ts`.
    pub path_hints: Vec<String>,
    /// True when the task explicitly mentions tests/specs/mocks/fixtures.
    pub wants_tests: bool,
    /// True if any term contains non-ASCII characters (disables pure-ASCII fast-skip on non-ASCII files).
    pub has_non_ascii: bool,
}

/// Whether `c` belongs to an identifier token.
fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// Whether `c` belongs to a script that does not separate words with ASCII spaces.
fn is_non_spaced_char(c: char) -> bool {
    matches!(
        c as u32,
        0x3040..=0x30FF // Hiragana & Katakana
            | 0x3400..=0x4DBF // CJK Extension A
            | 0x4E00..=0x9FFF // CJK Unified Ideographs
            | 0xAC00..=0xD7AF // Hangul Syllables
            | 0x0E00..=0x0E7F // Thai
            | 0xF900..=0xFAFF // CJK Compatibility Ideographs
    )
}

fn has_camel_case(token: &str) -> bool {
    let mut has_lower = false;
    let mut has_upper = false;
    for c in token.chars() {
        if c.is_lowercase() {
            has_lower = true;
        } else if c.is_uppercase() {
            has_upper = true;
        }
        if has_lower && has_upper {
            return true;
        }
    }
    false
}

fn is_all_caps_ident(token: &str) -> bool {
    let mut letters = 0usize;
    let mut len = 0usize;
    for c in token.chars() {
        len += 1;
        if c.is_uppercase() {
            letters += 1;
        } else if !(c.is_numeric() || c == '_') {
            return false;
        }
    }
    len >= 2 && letters >= 2
}

/// Split an identifier or path segment on `_`, `-`, `/`, `\`, `.`, `:`, `$`, and camelCase
/// transitions (including `HTTPServer` -> `HTTP`, `Server`).
pub fn split_ident_parts(token: &str) -> Vec<String> {
    let chars: Vec<char> = token.chars().collect();
    let mut parts = Vec::new();
    let mut start: Option<usize> = None;

    for (i, &c) in chars.iter().enumerate() {
        if !c.is_alphanumeric() {
            if let Some(s) = start.take() {
                parts.push(chars[s..i].iter().collect::<String>().to_lowercase());
            }
            continue;
        }
        match start {
            None => start = Some(i),
            Some(s) => {
                let prev = chars[i - 1];
                let next = chars.get(i + 1).copied();
                let lower_to_upper = prev.is_lowercase() && c.is_uppercase();
                let acronym_end =
                    prev.is_uppercase() && c.is_uppercase() && next.is_some_and(char::is_lowercase);
                if lower_to_upper || acronym_end {
                    parts.push(chars[s..i].iter().collect::<String>().to_lowercase());
                    start = Some(i);
                }
            }
        }
    }
    if let Some(s) = start {
        parts.push(chars[s..].iter().collect::<String>().to_lowercase());
    }
    parts
}

fn looks_like_path(token: &str) -> bool {
    if !token.chars().any(char::is_alphanumeric) {
        return false;
    }
    if token.contains('/') || token.contains('\\') {
        return true;
    }
    // Recognize `name.ext` for common source/config extensions without misclassifying `Engine.run`.
    if let Some((_, ext)) = token
        .rsplit_once('.')
        .filter(|(stem, _)| !stem.is_empty() && stem.chars().any(char::is_alphanumeric))
    {
        let ext_lower = ext.to_ascii_lowercase();
        return matches!(
            ext_lower.as_str(),
            "rs" | "ts"
                | "tsx"
                | "mts"
                | "cts"
                | "js"
                | "jsx"
                | "mjs"
                | "cjs"
                | "py"
                | "go"
                | "java"
                | "kt"
                | "swift"
                | "rb"
                | "php"
                | "cs"
                | "c"
                | "h"
                | "cc"
                | "cpp"
                | "hpp"
                | "css"
                | "scss"
                | "html"
                | "json"
                | "toml"
                | "yaml"
                | "yml"
                | "md"
                | "sql"
                | "sh"
        );
    }
    false
}

fn is_stopword(word: &str) -> bool {
    matches!(
        word,
        "a" | "an"
            | "the"
            | "and"
            | "or"
            | "but"
            | "in"
            | "on"
            | "at"
            | "to"
            | "for"
            | "of"
            | "with"
            | "by"
            | "from"
            | "as"
            | "is"
            | "are"
            | "was"
            | "were"
            | "be"
            | "been"
            | "being"
            | "it"
            | "its"
            | "this"
            | "that"
            | "these"
            | "those"
            | "we"
            | "you"
            | "my"
            | "our"
            | "not"
            | "no"
            | "if"
            | "then"
            | "else"
            | "when"
            | "where"
            | "what"
            | "how"
            | "why"
            | "can"
            | "could"
            | "should"
            | "would"
            | "will"
            | "do"
            | "does"
            | "did"
            | "has"
            | "have"
            | "had"
            | "all"
            | "any"
            | "into"
            | "about"
            | "only"
            | "also"
            | "just"
            | "more"
            | "most"
            | "some"
            | "such"
            | "fix"
            | "add"
            | "update"
            | "change"
            | "make"
            | "need"
            | "want"
            | "use"
            | "using"
            | "used"
            | "code"
            | "file"
            | "files"
            | "bug"
            | "issue"
            | "task"
            | "please"
            | "help"
    )
}

fn is_test_word(word: &str) -> bool {
    matches!(
        word,
        "test"
            | "tests"
            | "testing"
            | "spec"
            | "specs"
            | "mock"
            | "mocks"
            | "fixture"
            | "fixtures"
            | "assert"
            | "snapshot"
    )
}

fn trim_edge_punct(token: &str) -> &str {
    token.trim_matches(|c: char| {
        matches!(
            c,
            '(' | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | ','
                | ';'
                | '?'
                | '!'
                | '\''
                | '"'
                | '`'
                | '<'
                | '>'
        )
    })
}

/// Extract backticked single tokens such as `` `parseCommand` `` or `` `run` ``.
fn extract_backticked(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('`') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('`') else {
            break;
        };
        let inside = after[..end].trim();
        if !inside.is_empty()
            && inside.len() <= 128
            && !inside.chars().any(char::is_whitespace)
            && inside.chars().any(char::is_alphanumeric)
        {
            out.push(inside.to_owned());
        }
        rest = &after[end + 1..];
    }
    out
}

/// Parse a task description into exact identifiers, normalized search terms, and path hints.
pub fn parse(task: &str) -> Result<Query> {
    let trimmed = task.trim();
    if trimmed.is_empty() {
        return Err(input("context needs a task description"));
    }
    let normalized = names::composed(trimmed).into_owned();
    let backticked: HashSet<String> = extract_backticked(&normalized).into_iter().collect();

    let mut exact_idents: Vec<String> = Vec::new();
    let mut exact_seen: HashSet<String> = HashSet::new();
    let mut path_hints: Vec<String> = Vec::new();
    let mut path_seen: HashSet<String> = HashSet::new();
    let mut wants_tests = false;

    // Candidate terms grouped by priority so exact identifiers and primary words are never
    // evicted by lower-priority sub-tokens if the prompt is long.
    let mut primary_terms: Vec<Term> = Vec::new();
    let mut sub_terms: Vec<Term> = Vec::new();
    let mut fallback_words: Vec<String> = Vec::new();

    let mut push_exact = |ident: &str| {
        let cleaned = ident.trim_matches([':', '.']);
        if cleaned.is_empty() || cleaned.len() > 128 || !cleaned.chars().any(char::is_alphanumeric)
        {
            return;
        }
        if exact_idents.len() < MAX_EXACT_IDENTS && exact_seen.insert(cleaned.to_owned()) {
            exact_idents.push(cleaned.to_owned());
        }
    };

    // Prioritize explicitly backticked identifiers first.
    for bt in extract_backticked(&normalized) {
        if looks_like_path(&bt) {
            let norm = bt
                .replace('\\', "/")
                .trim_start_matches("./")
                .to_lowercase();
            if path_seen.insert(norm.clone()) {
                path_hints.push(norm);
            }
        } else {
            push_exact(&bt);
        }
    }

    for raw_tok in normalized.split_whitespace() {
        let cleaned = trim_edge_punct(raw_tok).trim_end_matches(['.', ':']);
        if cleaned.is_empty() {
            continue;
        }
        let is_bt = backticked.contains(cleaned);
        let lower_whole = cleaned.to_lowercase();
        if is_test_word(&lower_whole) {
            wants_tests = true;
        }

        if looks_like_path(cleaned) {
            let norm = cleaned
                .replace('\\', "/")
                .trim_start_matches("./")
                .to_lowercase();
            if !norm.is_empty() && path_seen.insert(norm.clone()) {
                path_hints.push(norm.clone());
            }
            // Add meaningful path components & stem sub-tokens.
            for seg in norm.split('/') {
                let stem = seg.rsplit_once('.').map_or(seg, |(s, _)| s);
                for part in split_ident_parts(stem) {
                    if is_test_word(&part) {
                        wants_tests = true;
                    }
                    if part.len() >= 2 && !is_stopword(&part) {
                        sub_terms.push(Term {
                            non_spaced: part.chars().any(is_non_spaced_char),
                            lower: part,
                            exact: None,
                            is_ident: false,
                            is_subtoken: true,
                        });
                    }
                }
            }
            continue;
        }

        // Qualified identifier such as `Engine::run` or `Router.parseCommand`.
        let qualified = cleaned.contains("::")
            || (cleaned.contains('.')
                && cleaned
                    .split('.')
                    .all(|seg| !seg.is_empty() && seg.chars().all(is_ident_char)));
        if qualified {
            push_exact(cleaned);
            primary_terms.push(Term {
                non_spaced: lower_whole.chars().any(is_non_spaced_char),
                lower: lower_whole.clone(),
                exact: Some(cleaned.to_owned()),
                is_ident: true,
                is_subtoken: false,
            });
            for seg in cleaned.split(['.', ':']).filter(|s| !s.is_empty()) {
                if seg.chars().all(is_ident_char)
                    && (has_camel_case(seg) || seg.contains('_') || seg.len() >= 3)
                {
                    push_exact(seg);
                    primary_terms.push(Term {
                        non_spaced: seg.chars().any(is_non_spaced_char),
                        lower: seg.to_lowercase(),
                        exact: Some(seg.to_owned()),
                        is_ident: true,
                        is_subtoken: false,
                    });
                }
                for part in split_ident_parts(seg) {
                    if is_test_word(&part) {
                        wants_tests = true;
                    }
                    if part.len() >= 2 && !is_stopword(&part) {
                        sub_terms.push(Term {
                            non_spaced: part.chars().any(is_non_spaced_char),
                            lower: part,
                            exact: None,
                            is_ident: false,
                            is_subtoken: true,
                        });
                    }
                }
            }
            continue;
        }

        let ident_like = is_bt
            || cleaned.contains('_')
            || cleaned.contains('$')
            || has_camel_case(cleaned)
            || is_all_caps_ident(cleaned)
            || (cleaned.contains('-')
                && cleaned
                    .split('-')
                    .all(|seg| !seg.is_empty() && seg.chars().all(is_ident_char)));

        if ident_like && cleaned.chars().any(char::is_alphanumeric) {
            push_exact(cleaned);
            primary_terms.push(Term {
                non_spaced: lower_whole.chars().any(is_non_spaced_char),
                lower: lower_whole.clone(),
                exact: Some(cleaned.to_owned()),
                is_ident: true,
                is_subtoken: false,
            });
            for part in split_ident_parts(cleaned) {
                if is_test_word(&part) {
                    wants_tests = true;
                }
                if part != lower_whole
                    && (part.chars().count() >= 2 || part.chars().any(is_non_spaced_char))
                    && !is_stopword(&part)
                {
                    sub_terms.push(Term {
                        non_spaced: part.chars().any(is_non_spaced_char),
                        lower: part,
                        exact: None,
                        is_ident: false,
                        is_subtoken: true,
                    });
                }
            }
            continue;
        }

        // Plain word (possibly with punctuation inside, e.g. `foo/bar` already handled above).
        for word in cleaned
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
        {
            let lower = word.to_lowercase();
            if is_test_word(&lower) {
                wants_tests = true;
            }
            fallback_words.push(lower.clone());
            let non_spaced = lower.chars().any(is_non_spaced_char);
            if (lower.chars().count() >= 2 || non_spaced) && !is_stopword(&lower) {
                primary_terms.push(Term {
                    lower,
                    exact: None,
                    is_ident: false,
                    is_subtoken: false,
                    non_spaced,
                });
            }
        }
    }

    // Merge terms deterministically: primary terms first, then sub-tokens, deduplicated by `lower`.
    let mut terms: Vec<Term> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for term in primary_terms.into_iter().chain(sub_terms) {
        if terms.len() >= MAX_TERMS {
            break;
        }
        if seen.insert(term.lower.clone()) {
            terms.push(term);
        }
    }

    // If every word was a stopword (e.g. "fix the code"), keep the raw alphanumeric words so we
    // still produce sensible results rather than an empty query.
    if terms.is_empty() {
        for word in fallback_words {
            if terms.len() >= MAX_TERMS {
                break;
            }
            if seen.insert(word.clone()) {
                terms.push(Term {
                    non_spaced: word.chars().any(is_non_spaced_char),
                    lower: word,
                    exact: None,
                    is_ident: false,
                    is_subtoken: false,
                });
            }
        }
    }

    // Last resort: punctuation-only query such as "---" -> treat as literal unknown term.
    if terms.is_empty() {
        let lower = normalized.to_lowercase();
        terms.push(Term {
            non_spaced: true,
            lower,
            exact: Some(normalized.clone()),
            is_ident: false,
            is_subtoken: false,
        });
    }

    let has_non_ascii = terms.iter().any(|t| !t.lower.is_ascii())
        || exact_idents.iter().any(|id| !id.is_ascii())
        || path_hints.iter().any(|p| !p.is_ascii());

    Ok(Query {
        raw: normalized,
        exact_idents,
        terms,
        path_hints,
        wants_tests,
        has_non_ascii,
    })
}

/// Match quality of an identifier or term on a single source line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchKind {
    None,
    /// Matched a camelCase or snake_case part inside a larger identifier, or non-spaced substring.
    Part,
    /// Whole word or whole identifier match (case-insensitive).
    Word,
    /// Exact case-sensitive whole identifier match.
    ExactIdent,
}

/// Check if `ident` appears in `line` as a whole identifier (case-sensitive).
pub fn has_exact_ident(line: &str, ident: &str) -> bool {
    if ident.is_empty() || !line.contains(ident) {
        return false;
    }
    line.match_indices(ident).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + ident.len()..].chars().next();
        !before.is_some_and(is_ident_char) && !after.is_some_and(is_ident_char)
    })
}

/// Check if `term` matches `line` (and its precomputed lowercase NFC form `line_lower`).
/// Never slices `line` with byte offsets from `line_lower` (Unicode-safe).
pub fn match_term_on_line(line: &str, line_lower: &str, term: &Term) -> MatchKind {
    if term
        .exact
        .as_deref()
        .is_some_and(|exact| has_exact_ident(line, exact))
    {
        return MatchKind::ExactIdent;
    }
    if term.non_spaced {
        return if line_lower.contains(&term.lower) {
            MatchKind::Word
        } else {
            MatchKind::None
        };
    }
    if !line_lower.contains(&term.lower) {
        return MatchKind::None;
    }
    // Check whole-word boundary (alphanumeric boundary, so `_` and `-` count as separators).
    for (at, _) in line_lower.match_indices(&term.lower) {
        let before = line_lower[..at].chars().next_back();
        let after = line_lower[at + term.lower.len()..].chars().next();
        if !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric) {
            return MatchKind::Word;
        }
    }
    // Check camelCase / PascalCase sub-token boundaries safely.
    if line.is_ascii() && term.lower.is_ascii() {
        let bytes = line.as_bytes();
        for (at, _) in line_lower.match_indices(&term.lower) {
            let end = at + term.lower.len();
            let left_ok = at == 0
                || !bytes[at - 1].is_ascii_alphanumeric()
                || (bytes[at - 1].is_ascii_lowercase() && bytes[at].is_ascii_uppercase());
            let right_ok = end == bytes.len()
                || !bytes[end].is_ascii_alphanumeric()
                || (bytes[end - 1].is_ascii_lowercase() && bytes[end].is_ascii_uppercase());
            if left_ok && right_ok {
                return MatchKind::Part;
            }
        }
    } else if split_ident_parts(line)
        .iter()
        .any(|part| part == &term.lower)
    {
        return MatchKind::Part;
    }
    MatchKind::None
}

/// Find the byte span `(start, end)` in `line` of the best matching term for `clip_around`.
pub fn first_match_span(line: &str, query: &Query) -> (usize, usize) {
    for ident in &query.exact_idents {
        if let Some(at) = line.find(ident.as_str()) {
            return (at, at + ident.len());
        }
    }
    if line.is_ascii() {
        let lower = line.to_ascii_lowercase();
        for term in &query.terms {
            if let Some(at) = term
                .lower
                .is_ascii()
                .then(|| lower.find(term.lower.as_str()))
                .flatten()
            {
                return (at, at + term.lower.len());
            }
        }
    } else {
        // Map back by scanning original character spans safely.
        for term in &query.terms {
            if let Some(at) = line.find(term.lower.as_str()) {
                return (at, at + term.lower.len());
            }
        }
    }
    (0, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_camel_case_qualified_and_path_hints() {
        let q = parse("fix parseCommand in src/router/engine.rs using HTTPServer::start").unwrap();
        assert!(q.exact_idents.iter().any(|s| s == "parseCommand"));
        assert!(q.exact_idents.iter().any(|s| s == "HTTPServer::start"));
        assert!(q.exact_idents.iter().any(|s| s == "HTTPServer"));
        assert!(q.path_hints.iter().any(|p| p == "src/router/engine.rs"));
        let lowers: Vec<&str> = q.terms.iter().map(|t| t.lower.as_str()).collect();
        assert!(lowers.contains(&"parse"));
        assert!(lowers.contains(&"command"));
        assert!(lowers.contains(&"http"));
        assert!(lowers.contains(&"server"));
    }

    #[test]
    fn matches_camel_case_and_unicode_safely() {
        let q = parse("validate token überprüfen ユーザー設定").unwrap();
        let line = "pub fn validateUserToken(überprüfen: &str) { /* ユーザー設定 */ }";
        let lower = names::composed(line).to_lowercase();
        let kinds: Vec<MatchKind> = q
            .terms
            .iter()
            .map(|t| match_term_on_line(line, &lower, t))
            .collect();
        assert!(kinds.iter().all(|k| *k != MatchKind::None), "{kinds:?}");
    }

    #[test]
    fn handles_unicode_case_length_change_without_panicking() {
        let q = parse("token").unwrap();
        // Turkish dotted capital I expands from 2 bytes to 3 bytes on to_lowercase().
        let line = "İİİ validateToken İİİ";
        let lower = names::composed(line).to_lowercase();
        assert_eq!(
            match_term_on_line(line, &lower, &q.terms[0]),
            MatchKind::Part
        );
    }
}
