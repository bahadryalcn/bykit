//! Runner-specific summaries for `bykit run`: pytest, `cargo test`, TypeScript `tsc`, ESLint,
//! Vitest, Playwright, jest, `go test`, Ruff, mypy, Pyright/basedpyright, `dotnet build`/`test`,
//! Gradle, Maven, `dart analyze`/`flutter test` (also through npm, pnpm or yarn scripts),
//! `npm install`/`npm ci` and BuildKit's plain `docker build` output, recognised from the shape
//! of the log (never from argv). A summary is produced only when every check on the whole log
//! agrees; anything unusual falls back to the generic selection in `process::run`.

use crate::{process::hit_tier, stats::SummaryKind};
use regex::{Captures, Regex};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::sync::OnceLock;

/// Longest single failure line, in chars.
const LINE_CLIP: usize = 240;

/// How many lines at the end of a log the generic output always shows (`TAIL_LINES` in
/// `process`).
const TAIL: usize = 8;

/// Most message-chain continuation lines a single tsc diagnostic may carry.
const MAX_CONTINUATIONS: usize = 8;

/// A summary of a known tool's log.
pub struct Summary {
    /// Its lines, each ending in `\n`, without the `log:`/`exit:` footer.
    pub text: String,
    pub kind: SummaryKind,
    /// The lines say all that the log says, only shorter, so its path adds nothing.
    pub whole: bool,
}

/// The summary when `text` is a complete log of a known tool whose failures were all
/// extracted; `None` means use the generic path. `limit` is the char budget for the summary;
/// failures beyond it are counted, not listed. `log_line` is the size of the `log:` line in
/// `tokens`.
pub fn summarize(text: &str, code: i32, limit: usize, log_line: usize) -> Option<Summary> {
    // Escapes never span lines, so `raw` and `plain` have the same line numbers.
    let stripped = strip_ansi(text);
    let raw: Vec<&str> = text.lines().map(|l| l.trim_end_matches('\r')).collect();
    let without_escapes;
    let plain = match &stripped {
        Cow::Borrowed(_) => raw.as_slice(),
        Cow::Owned(text) => {
            without_escapes = text
                .lines()
                .map(|l| l.trim_end_matches('\r'))
                .collect::<Vec<_>>();
            without_escapes.as_slice()
        }
    };
    let (scripts, body) = unwrap_scripts(plain, code)?;
    let summary = |text, kind| Summary {
        text,
        kind,
        whole: false,
    };
    if scripts.is_empty() {
        // Script lines inside an unwrapped log mean that more than one command ran.
        let tool = (!has_wrapper_lines(plain))
            .then(|| test_tools(&raw, plain, code, limit, false))
            .flatten();
        // A tool's summary gives way only to a generic output that shows the whole log, so
        // that no line of the tool's goes missing.
        if let Some(found) = tool {
            return saves(&found, &raw, plain, log_line, true).then_some(found);
        }
        return npm_install(plain, code, limit)
            .map(|text| summary(text, SummaryKind::NpmInstall))
            .or_else(|| {
                docker(plain, code, limit).map(|text| summary(text, SummaryKind::DockerBuild))
            })
            .filter(|found| saves(found, &raw, plain, log_line, false));
    }
    let mut head = String::new();
    let mut package = "";
    for script in &scripts {
        head.push_str(&script.label(package));
        head.push('\n');
        package = script.package;
    }
    let used = head.chars().count();
    // The script lines may never push the failures out of a small budget.
    if used * 3 > limit {
        return None;
    }
    // Not whole: the package manager's own lines are left out.
    test_tools(&raw[body.clone()], &plain[body], code, limit - used, true)
        .map(|found| summary(head + &found.text, found.kind))
        .filter(|found| saves(found, &raw, plain, log_line, false))
}

/// False when `summary` is known to be no shorter than the generic output, which then shows
/// the tool's own lines instead. That output is exactly the last lines of the log
/// (`TAIL_LINES` in `process`, each clipped to 200 chars) when its rules can match no line
/// before them and none of them that is clipped; `HIT` is broader than those rules. Otherwise
/// its size is unknown and the summary is used. When those lines are the whole log, the generic
/// output has no `log:` line (`log_line` tokens), so a summary that is not whole pays for it.
/// Sizes are compared in `tokens`.
/// With `only_whole`, the summary is used whenever those lines are not the whole log.
fn saves(
    summary: &Summary,
    raw: &[&str],
    plain: &[&str],
    log_line: usize,
    only_whole: bool,
) -> bool {
    static HIT: OnceLock<Regex> = OnceLock::new();
    let hit = HIT.get_or_init(|| {
        Regex::new(concat!(
            r"(?i)error|fail|fatal|exception|panicked|traceback|not ok|[✖✗]|exit(?:ed with)? ?code",
            r#"|"(?:success|ok)":|deadline|timed out|baseline|regression|increases"#,
        ))
        .expect("generic hit")
    });
    let (before, tail) = raw.split_at(raw.len().saturating_sub(TAIL));
    let generic_whole = before.is_empty() && tail.iter().all(|l| l.chars().nth(200).is_none());
    if only_whole && !generic_whole {
        return true;
    }
    // `plain` lacks the last line of `raw` if that holds only escapes.
    let mut lines = raw.iter().zip(plain).enumerate();
    if lines.any(|(at, (raw, plain))| {
        (at < before.len() || raw.chars().nth(200).is_some()) && hit.is_match(plain)
    }) {
        return true;
    }
    let shown = tail
        .iter()
        .rposition(|l| !l.trim().is_empty())
        .map_or(0, |last| last + 1);
    let generic: String = tail[..shown]
        .iter()
        .flat_map(|l| l.chars().take(200).chain(['\n']))
        .collect();
    let footer = if generic_whole && !summary.whole {
        log_line
    } else {
        0
    };
    tokens(&summary.text) + footer < tokens(&generic)
}

/// About how many tokens a model reads in `text`: the pieces that GPT-4o's tokenizer
/// (`o200k_base`) cuts text into before it merges them, without the merges. Words with the
/// space or sign before them, up to three digits, runs of signs, line breaks. Long and rare
/// words are one piece here, so the count is a little low, but the same words cost the same in
/// two forms of one output, so comparing two counts says which form costs fewer tokens.
/// Characters are a poor measure there: ` error` is six chars and one token, `(2,7):` six chars
/// and five tokens. The count depends only on the text, so it is the same on every machine.
pub(crate) fn tokens(text: &str) -> usize {
    #[derive(Clone, Copy, PartialEq)]
    enum Class {
        Upper,
        Lower,
        Digit,
        Break,
        Space,
        Sign,
    }
    let class = |c: char| {
        if c == '\r' || c == '\n' {
            Class::Break
        } else if c.is_whitespace() {
            Class::Space
        } else if c.is_alphabetic() {
            if c.is_uppercase() {
                Class::Upper
            } else {
                Class::Lower
            }
        } else if c.is_numeric() {
            Class::Digit
        } else {
            Class::Sign
        }
    };
    let chars: Vec<(char, Class)> = text.chars().map(|c| (c, class(c))).collect();
    let is = |at: usize, wanted: &[Class]| chars.get(at).is_some_and(|(_, c)| wanted.contains(c));
    let letter = [Class::Upper, Class::Lower];
    let (mut count, mut at) = (0, 0);
    while at < chars.len() {
        let (c, kind) = chars[at];
        count += 1;
        if letter.contains(&kind)
            || (matches!(kind, Class::Space | Class::Sign) && is(at + 1, &letter))
        {
            // A word: capitals, then small letters, with one space or sign before it.
            if !letter.contains(&kind) {
                at += 1;
            }
            while is(at, &[Class::Upper]) {
                at += 1;
            }
            while is(at, &[Class::Lower]) {
                at += 1;
            }
        } else if kind == Class::Digit {
            let start = at;
            while is(at, &[Class::Digit]) {
                at += 1;
            }
            count += (at - start - 1) / 3;
        } else if kind == Class::Sign || (c == ' ' && is(at + 1, &[Class::Sign])) {
            // Signs, with one space before them, and the line breaks or slashes after them. A
            // long run of one ASCII sign (`=====`) is a piece for about 16 of them, any other
            // sign often more than one.
            let start = at + usize::from(c == ' ');
            at += 1;
            while is(at, &[Class::Sign]) {
                at += 1;
            }
            let ascii = chars[start..at]
                .iter()
                .filter(|(c, _)| c.is_ascii())
                .count();
            count += (ascii.div_ceil(16) + (at - start - ascii)).max(1) - 1;
            while chars
                .get(at)
                .is_some_and(|&(c, kind)| kind == Class::Break || c == '/')
            {
                at += 1;
            }
        } else {
            // White space: up to its last line break, then the rest, whose last space goes with
            // a word or sign after it.
            let start = at;
            while is(at, &[Class::Space, Class::Break]) {
                at += 1;
            }
            let end = at;
            at = start;
            if let Some(last) = (start..end).rev().find(|&i| chars[i].1 == Class::Break) {
                at = last + 1;
                if at == end {
                    continue;
                }
                count += 1;
            }
            let spaces = end - at;
            if is(end, &letter) || (is(end, &[Class::Sign]) && chars[end - 1].0 == ' ') {
                // The last space starts the next piece, which counts itself.
                count -= usize::from(spaces == 1);
                at = end - 1;
                continue;
            }
            count += usize::from(end < chars.len() && spaces > 1);
            at = end;
        }
    }
    count
}

/// The test and lint tools. `raw` keeps colour codes, `plain` does not (the JS tools may colour
/// their output, so their shapes are matched on plain text). The pytest and cargo summaries
/// accept other lines while the generic output would not show them either, so a `wrapped` log
/// of theirs must be framed.
fn test_tools(
    raw: &[&str],
    plain: &[&str],
    code: i32,
    limit: usize,
    wrapped: bool,
) -> Option<Summary> {
    let part = |text, kind| Summary {
        text,
        kind,
        whole: false,
    };
    pytest(raw, code, limit)
        .filter(|_| !wrapped || pytest_framed(raw))
        .map(|text| part(text, SummaryKind::Pytest))
        .or_else(|| {
            cargo(raw, code, limit)
                .filter(|_| !wrapped || cargo_framed(raw))
                .map(|text| part(text, SummaryKind::CargoTest))
        })
        .or_else(|| {
            tsc(plain, code, limit).map(|(text, whole)| Summary {
                text,
                kind: SummaryKind::Tsc,
                whole,
            })
        })
        .or_else(|| {
            eslint(plain, code, limit).map(|(text, whole)| Summary {
                text,
                kind: SummaryKind::Eslint,
                whole,
            })
        })
        .or_else(|| vitest(plain, code, limit).map(|text| part(text, SummaryKind::Vitest)))
        .or_else(|| playwright(plain, code, limit).map(|text| part(text, SummaryKind::Playwright)))
        .or_else(|| jest(plain, code, limit).map(|text| part(text, SummaryKind::Jest)))
        .or_else(|| gotest(plain, code, limit).map(|text| part(text, SummaryKind::GoTest)))
        .or_else(|| {
            ruff(plain, code, limit).map(|(text, whole)| Summary {
                text,
                kind: SummaryKind::Ruff,
                whole,
            })
        })
        .or_else(|| {
            mypy(plain, code, limit).map(|(text, whole)| Summary {
                text,
                kind: SummaryKind::Mypy,
                whole,
            })
        })
        .or_else(|| {
            pyright(plain, code, limit).map(|(text, whole)| Summary {
                text,
                kind: SummaryKind::Pyright,
                whole,
            })
        })
        .or_else(|| dotnet(plain, code, limit).map(|text| part(text, SummaryKind::Dotnet)))
        .or_else(|| gradle(plain, code, limit).map(|text| part(text, SummaryKind::Gradle)))
        .or_else(|| maven(plain, code, limit).map(|text| part(text, SummaryKind::Maven)))
        .or_else(|| {
            dart(plain, code, limit).map(|(text, whole)| Summary {
                text,
                kind: SummaryKind::Dart,
                whole,
            })
        })
}

/// Byte length of the terminal escape starting at `bytes[0] == 0x1b`:
/// colours and cursor moves (`ESC [ … letter`), titles and link targets
/// (`ESC ] … BEL` or `ESC ] … ESC \`), short sequences (`ESC ( B`, `ESC M`),
/// or just the bare `ESC` for any other or unfinished sequence.
fn ansi_escape_len(bytes: &[u8]) -> usize {
    debug_assert_eq!(bytes.first(), Some(&0x1b));
    let rest = &bytes[1..];
    let Some(&first) = rest.first() else {
        return 1;
    };
    match first {
        b'[' => {
            let mut i = 1;
            while i < rest.len() && matches!(rest[i], 0x30..=0x3f) {
                i += 1;
            }
            while i < rest.len() && matches!(rest[i], 0x20..=0x2f) {
                i += 1;
            }
            if i < rest.len() && matches!(rest[i], 0x40..=0x7e) {
                1 + i + 1
            } else {
                1
            }
        }
        b']' => {
            let mut i = 1;
            while i < rest.len() && rest[i] >= 0x20 {
                i += 1;
            }
            if i < rest.len() {
                if rest[i] == 0x07 {
                    return 1 + i + 1;
                }
                if rest[i] == 0x1b && rest.get(i + 1) == Some(&b'\\') {
                    return 1 + i + 2;
                }
            }
            1
        }
        0x20..=0x2f => {
            let mut i = 1;
            while i < rest.len() && matches!(rest[i], 0x20..=0x2f) {
                i += 1;
            }
            if i < rest.len() && matches!(rest[i], 0x30..=0x7e) {
                1 + i + 1
            } else {
                1
            }
        }
        0x30..=0x4f | 0x51..=0x57 | b'Y' | b'Z' | b'\\' | 0x60..=0x7e => 2,
        _ => 1,
    }
}

/// Like `strip_ansi`, reusing `out` when `text` contains terminal escapes.
pub(crate) fn strip_ansi_into<'a>(text: &'a str, out: &'a mut String) -> &'a str {
    let Some(first) = text.find('\x1b') else {
        return text;
    };
    let bytes = text.as_bytes();
    out.clear();
    out.reserve(text.len());
    out.push_str(&text[..first]);
    let mut i = first + ansi_escape_len(&bytes[first..]);
    while i < bytes.len() {
        match text[i..].find('\x1b') {
            Some(rel) => {
                let esc = i + rel;
                out.push_str(&text[i..esc]);
                i = esc + ansi_escape_len(&bytes[esc..]);
            }
            None => {
                out.push_str(&text[i..]);
                break;
            }
        }
    }
    out.as_str()
}

/// `text` without terminal escapes: colours and cursor moves (`ESC [ … letter`), titles and
/// link targets (`ESC ] … BEL` or `ESC ] … ESC \`) and short ones such as `ESC ( B`. Of any
/// other or unfinished sequence only the `ESC` goes, so its text stays.
pub(crate) fn strip_ansi(text: &str) -> Cow<'_, str> {
    if text.find('\x1b').is_none() {
        return Cow::Borrowed(text);
    }
    let mut out = String::new();
    strip_ansi_into(text, &mut out);
    Cow::Owned(out)
}

/// Whether the generic output would pick `line` as a possible failure, also without its
/// escapes and in any state that a carriage return ends.
fn hit(line: &str) -> bool {
    hit_tier(line).is_some()
        || (line.contains(['\u{1b}', '\r'])
            && strip_ansi(line)
                .split('\r')
                .any(|state| hit_tier(state).is_some()))
}

/// Whether `lines[at]` is one of the last lines, which the generic output always shows.
fn in_tail(lines: &[&str], at: usize) -> bool {
    at + TAIL >= lines.len()
}

/// Whether the generic output would show `lines[at]`: for what it says or where it stands.
fn exposed(lines: &[&str], at: usize) -> bool {
    !lines[at].trim().is_empty() && (in_tail(lines, at) || hit(lines[at]))
}

/// A warning or a crash that `hit` does not pick; the generic output shows it only near the end.
fn states_warning(line: &str) -> bool {
    static WARNING: OnceLock<Regex> = OnceLock::new();
    WARNING
        .get_or_init(|| {
            Regex::new(concat!(
                r"\bWARN(?:ING)?\b|(?i:\bwarn(?:ing)?:|level=warn|\bfatal\b",
                r"|segmentation fault|core dumped)",
            ))
            .expect("stated warning")
        })
        .is_match(line)
}

/// `text`, with known token formats hidden, cut to `max` chars.
fn clip(text: &str, max: usize) -> String {
    let text = mask_tokens(text);
    if text.chars().count() <= max {
        text.into_owned()
    } else {
        let head: String = text.chars().take(max.saturating_sub(1)).collect();
        format!("{head}…")
    }
}

/// Failure lines that fit in `limit`, then a count of those left out.
fn assemble(failures: Vec<String>, totals: &[String], limit: usize, noun: &str) -> String {
    assemble_all(failures, totals, limit, noun).0
}

/// `assemble`, and whether every failure is listed.
fn assemble_all(
    failures: Vec<String>,
    totals: &[String],
    limit: usize,
    noun: &str,
) -> (String, bool) {
    let reserved: usize = totals.iter().map(|t| t.chars().count() + 1).sum::<usize>() + 60;
    let mut room = limit.saturating_sub(reserved);
    let mut out = String::new();
    let mut shown = 0;
    for line in &failures {
        let cost = line.chars().count() + 1;
        // Always list the first failure, so a tiny budget still names something.
        if cost > room && shown > 0 {
            break;
        }
        room = room.saturating_sub(cost);
        out.push_str(line);
        out.push('\n');
        shown += 1;
    }
    if shown < failures.len() {
        out.push_str(&format!(
            "… {} in the log\n",
            crate::search::plural(failures.len() - shown, &format!("more {noun}"))
        ));
    }
    for total in totals {
        out.push_str(total);
        out.push('\n');
    }
    (out, shown == failures.len())
}

mod cargo;
mod docker;
mod dotnet;
mod gotest;
mod js;
mod jvm_dart;
mod mask;
mod npm;
mod playwright;
mod pytest;
mod python_lint;
use playwright::playwright;
#[cfg(test)]
mod tests;

use cargo::{cargo, cargo_framed, join};
use docker::{docker, output_trouble};
use dotnet::dotnet;
use gotest::gotest;
use js::{eslint, jest, relative_to, tsc, vitest};
use jvm_dart::{dart, gradle, maven};
pub(crate) use mask::may_hold_credentials;
#[cfg(test)]
use mask::secret_name;
use mask::{mask, mask_output, mask_tokens, opens_private_key, path_token};
use npm::{has_wrapper_lines, npm_install, unwrap_scripts};
use pytest::{pytest, pytest_framed};
use python_lint::{mypy, pyright, ruff};
