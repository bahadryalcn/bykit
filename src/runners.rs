//! Runner-specific summaries for `bykit run`: pytest, `cargo test`, TypeScript `tsc`, ESLint,
//! Vitest, jest and `go test` (also when run through npm, pnpm or yarn v1 scripts),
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

/// Summary lines (no `log:`/`exit:` footer, each ending in `\n`) when `text` is a complete log
/// of a known tool whose failures were all extracted; `None` means use the generic path.
/// `limit` is the char budget for the summary; failures beyond it are counted, not listed.
pub fn summarize(text: &str, code: i32, limit: usize) -> Option<(String, SummaryKind)> {
    // Escapes never span lines, so `raw` and `plain` have the same line numbers.
    let stripped = strip_ansi(text);
    let raw: Vec<&str> = text.lines().map(|l| l.trim_end_matches('\r')).collect();
    let plain: Vec<&str> = stripped.lines().map(|l| l.trim_end_matches('\r')).collect();
    let (scripts, body) = unwrap_scripts(&plain, code)?;
    if scripts.is_empty() {
        // Script lines inside an unwrapped log mean that more than one command ran.
        return (!has_wrapper_lines(&plain))
            .then(|| test_tools(&raw, &plain, code, limit, false))
            .flatten()
            .or_else(|| {
                npm_install(&plain, code, limit)
                    .map(|text| (text, SummaryKind::NpmInstall))
                    .or_else(|| {
                        docker(&plain, code, limit).map(|text| (text, SummaryKind::DockerBuild))
                    })
                    .filter(|(summary, _)| saves(summary, &raw, &plain))
            });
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
    test_tools(&raw[body.clone()], &plain[body], code, limit - used, true)
        .map(|(summary, kind)| (head + &summary, kind))
        .filter(|(summary, _)| saves(summary, &raw, &plain))
}

/// False when `summary` is known to be no shorter than the generic output. That output is
/// exactly the last lines of the log (`TAIL_LINES` in `process`, each clipped to 200 chars) when
/// its rules can match no line before them and none of them that is clipped; `HIT` is broader
/// than those rules. Otherwise its size is unknown and the summary is used.
fn saves(summary: &str, raw: &[&str], plain: &[&str]) -> bool {
    static HIT: OnceLock<Regex> = OnceLock::new();
    let hit = HIT.get_or_init(|| {
        Regex::new(concat!(
            r"(?i)error|fail|fatal|exception|panicked|traceback|not ok|[✖✗]|exit(?:ed with)? ?code",
            r#"|"(?:success|ok)":|deadline|timed out|baseline|regression|increases"#,
        ))
        .expect("generic hit")
    });
    let (before, tail) = raw.split_at(raw.len().saturating_sub(TAIL));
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
    let generic: usize = tail[..shown]
        .iter()
        .map(|l| l.chars().take(200).count() + 1)
        .sum();
    summary.chars().count() < generic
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
) -> Option<(String, SummaryKind)> {
    pytest(raw, code, limit)
        .filter(|_| !wrapped || pytest_framed(raw))
        .map(|text| (text, SummaryKind::Pytest))
        .or_else(|| {
            cargo(raw, code, limit)
                .filter(|_| !wrapped || cargo_framed(raw))
                .map(|text| (text, SummaryKind::CargoTest))
        })
        .or_else(|| tsc(plain, code, limit).map(|text| (text, SummaryKind::Tsc)))
        .or_else(|| eslint(plain, code, limit).map(|text| (text, SummaryKind::Eslint)))
        .or_else(|| vitest(plain, code, limit).map(|text| (text, SummaryKind::Vitest)))
        .or_else(|| jest(plain, code, limit).map(|text| (text, SummaryKind::Jest)))
        .or_else(|| gotest(plain, code, limit).map(|text| (text, SummaryKind::GoTest)))
}

/// `text` without terminal escapes: colours and cursor moves (`ESC [ … letter`), titles and
/// link targets (`ESC ] … BEL` or `ESC ] … ESC \`) and short ones such as `ESC ( B`. Of any
/// other or unfinished sequence only the `ESC` goes, so its text stays.
pub(crate) fn strip_ansi(text: &str) -> Cow<'_, str> {
    static ANSI: OnceLock<Regex> = OnceLock::new();
    ANSI.get_or_init(|| {
        Regex::new(concat!(
            r"\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x00-\x1f]*(?:\x07|\x1b\\)",
            r"|[ -/]+[0-~]|[0-OQ-WYZ\\`-~])?",
        ))
        .expect("ansi")
    })
    .replace_all(text, "")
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
            "… {} more {noun} in the log\n",
            failures.len() - shown
        ));
    }
    for total in totals {
        out.push_str(total);
        out.push('\n');
    }
    out
}

// ---------------------------------------------------------------------------- pytest

fn pytest(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static TOTALS: OnceLock<Regex> = OnceLock::new();
    static COUNT: OnceLock<Regex> = OnceLock::new();
    static BANNER: OnceLock<Regex> = OnceLock::new();
    let totals = TOTALS.get_or_init(|| {
        Regex::new(r"^(?:=+\s+)?((?:\d+ [a-z]+(?:, )?)+ in [\d.]+s(?: \([\d:]+\))?)(?:\s+=+)?$")
            .expect("pytest totals")
    });
    let count = COUNT.get_or_init(|| Regex::new(r"(\d+) ([a-z]+)").expect("pytest count"));
    let banner = BANNER.get_or_init(|| Regex::new(r"^=+ (.+?) =+$").expect("pytest banner"));
    let mut found = lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| totals.captures(l).map(|c| (i, c[1].to_owned())));
    let (total_at, total_text) = found.next()?;
    // Several totals lines or session headers mean several pytest runs (`pytest a; pytest b`):
    // one summary would hide or misattribute a session, so the generic path decides.
    if found.next().is_some()
        || lines
            .iter()
            .filter(|l| {
                banner
                    .captures(l)
                    .is_some_and(|c| c[1].trim() == "test session starts")
            })
            .count()
            > 1
    {
        return None;
    }
    // Collection problems surface as errors with no test id worth reporting: generic path.
    if lines.iter().any(|l| {
        l.starts_with("ERROR collecting ")
            || (l.starts_with('_') && l.contains(" ERROR collecting "))
            || (l.starts_with("Interrupted:") && l.contains("during collection"))
            || l.contains("errors during collection")
            || l.contains("error during collection")
    }) {
        return None;
    }
    let (mut failed, mut errors) = (0usize, 0usize);
    for c in count.captures_iter(&total_text) {
        let n: usize = c[1].parse().ok()?;
        match &c[2] {
            "failed" => failed += n,
            "error" | "errors" => errors += n,
            _ => {}
        }
    }
    let expected = failed + errors;
    if expected == 0 {
        // A clean run: just the totals. A nonzero exit with nothing failed is unexplained.
        // Only when every other line is pytest's own header/progress chatter.
        if code != 0
            || !lines
                .iter()
                .enumerate()
                .all(|(i, l)| i == total_at || pytest_noise(l))
        {
            return None;
        }
        return Some(format!("{total_text}\n"));
    }
    let start = lines.iter().position(|l| {
        banner
            .captures(l)
            .is_some_and(|c| c[1].trim() == "short test summary info")
    })?;
    let mut entries: Vec<(String, String)> = Vec::new(); // (id, reason)
    for line in lines.get(start + 1..total_at)? {
        if line.starts_with('=') {
            break;
        }
        let label = if line.starts_with("ERROR ") {
            "ERROR"
        } else {
            "FAILED"
        };
        let rest = line
            .strip_prefix("FAILED ")
            .or_else(|| line.strip_prefix("ERROR "));
        let Some(rest) = rest else { continue };
        let (id, reason) = rest.split_once(" - ").unwrap_or((rest, ""));
        entries.push((format!("{label} {}", id.trim()), reason.trim().to_owned()));
    }
    if entries.len() != expected {
        return None;
    }
    if pytest_hides(lines, start, total_at) {
        return None;
    }
    // pytest clips the reason to the terminal width ("…is not sub..."); the `E   ` line in the
    // test's own failure section has the whole message. Sections are matched by exact title
    // only; anything ambiguous keeps the clipped reason as printed.
    let mut full: Vec<(String, Vec<String>)> = Vec::new(); // (section title, E-lines)
    let mut open = false;
    for line in &lines[..start] {
        let inner = line.trim_matches('_');
        if line.starts_with('_')
            && line.ends_with('_')
            && inner.starts_with(' ')
            && inner.ends_with(' ')
            && !inner.trim().is_empty()
        {
            full.push((inner.trim().to_owned(), Vec::new()));
            open = true;
        } else if line.starts_with('=') {
            open = false;
        } else if let Some(e) = line.strip_prefix("E ") {
            if let (true, Some((_, list))) = (open, full.last_mut()) {
                list.push(e.trim().to_owned());
            }
        }
    }
    let mut titles: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, (title, _)) in full.iter().enumerate() {
        titles.entry(title).or_default().push(index);
    }
    let failures: Vec<String> = entries
        .iter()
        .map(|(id, reason)| {
            let mut reason = reason.clone();
            if let Some(prefix) = reason.strip_suffix("...") {
                if let Some(found) = restore_reason(id, prefix, &full, &titles) {
                    reason = found;
                }
            }
            let head = id.clone();
            clip(
                &if reason.is_empty() {
                    head
                } else {
                    format!("{head} - {reason}")
                },
                LINE_CLIP,
            )
        })
        .collect();
    // `-x` and `--maxfail` leave tests unrun, which the totals do not say.
    let mut totals_lines: Vec<String> = lines[start..total_at]
        .iter()
        .filter(|l| pytest_stopped(l))
        .map(|l| l.trim_matches('!').trim().to_owned())
        .collect();
    totals_lines.push(total_text);
    Some(assemble(failures, &totals_lines, limit, "failures"))
}

/// `!!! stopping after 1 failures !!!`, pytest's line for `-x` and `--maxfail`.
fn pytest_stopped(line: &str) -> bool {
    static STOPPED: OnceLock<Regex> = OnceLock::new();
    STOPPED
        .get_or_init(|| {
            Regex::new(r"^!+ (?:xdist\.dsession\.Interrupted: )?stopping after \d+ failures? !+$")
                .expect("pytest stopped")
        })
        .is_match(line)
}

/// Whether the summary of a failing run would leave out a line the generic output shows. Only
/// the reports of the failing tests and pytest's own lines may be left out: not another
/// program's lines before the session or after its totals, output of passing tests (`-s`,
/// `-rP`) or a plugin's failure. `start` is the `short test summary info` line.
fn pytest_hides(lines: &[&str], start: usize, total_at: usize) -> bool {
    static TITLE: OnceLock<Regex> = OnceLock::new();
    static PLUGIN: OnceLock<Regex> = OnceLock::new();
    static PROGRESS: OnceLock<Regex> = OnceLock::new();
    static OWN: OnceLock<Regex> = OnceLock::new();
    static QUIET: OnceLock<Regex> = OnceLock::new();
    let title = TITLE.get_or_init(|| {
        Regex::new(concat!(
            r"^=+ (test session starts|FAILURES|ERRORS|PASSES|XFAILURES|XPASSES",
            r"|warnings summary(?: \(final\))?|slowest .*durations|tests coverage",
            r"|rerun test summary info|short test summary info) =+$",
        ))
        .expect("pytest section")
    });
    // pytest-cov, JUnit XML and other plugins print such titles after the last failure report.
    let plugin = PLUGIN.get_or_init(|| Regex::new(r"^-{4,} (.+?) -{4,}$").expect("plugin title"));
    let progress = PROGRESS
        .get_or_init(|| Regex::new(r"^[.FEsxXR]+\s+\[\s*\d+%\]$").expect("pytest progress"));
    // Result rows, durations and coverage rows hold test and file names, so a word such as
    // "error" in them means nothing.
    let own = OWN.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:(?:\S+ )?[.FEsxXR]+(?:\s+\[[\s\d/%.smh]+\])?$",
            r"|\S+::.+ (?:PASSED|FAILED|ERROR|XFAIL|XPASS)(?: \(.*\))?(?:\s+\[[\s\d/%.smh]+\])?$",
            r"|\[gw\d+\] (?:\[\s*\d+%\] )?(?:PASSED|FAILED|ERROR|SKIPPED|XFAIL|XPASS|RERUN) \S+::",
            r"|\S+::.+ $|(?:PASSED|XFAIL|XPASS) \S+::|\d+\.\d+s (?:call|setup|teardown)\s+\S+::",
            r"|\S+\s+\d+\s+\d+(?:\s+\d+\s+\d+)?\s+\d+(?:\.\d+)?%(?:\s+[-\d, >exit]+)?$)",
        ))
        .expect("pytest rows")
    });
    // Lines that can carry a message of their own, so they are fine only while they are no hit.
    let quiet = QUIET.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:SKIPPED |RERUN |\S+::.+ SKIPPED|created: \d+/\d+ workers?$|\d+ workers? \[",
            r"|scheduling tests via |bringing up nodes|-- Docs: https://docs\.pytest\.org/",
            r"|-{4,}$|Name\s+Stmts\s|_+ \S.* _+$|-+ (?:Captured|coverage:|generated xml file:) .* -+$",
            r"|Coverage [\w ]+ written to |Required test coverage of \S+ reached",
            r"|\d+ files? skipped due to |\(\d+ durations < )",
        ))
        .expect("pytest quiet lines")
    });
    // Reasons of several lines (`CI` set, `-vv`) repeat the `E` lines of the failure report.
    let reported: HashSet<&str> = lines[..start]
        .iter()
        .filter_map(|l| l.strip_prefix("E "))
        .map(str::trim)
        .collect();
    let opened = lines.iter().position(|l| {
        title
            .captures(l)
            .is_some_and(|c| &c[1] == "test session starts")
    });
    let mut warnings = pytest_warnings(lines, total_at);
    // As above: before the progress of `-q` it is another program's.
    warnings.retain(|section| {
        opened.is_some()
            || !lines[section.end..total_at]
                .iter()
                .any(|l| progress.is_match(l))
    });
    let mut reports = HashSet::new();
    let (mut report, mut listing) = (false, false);
    for (at, &line) in lines.iter().enumerate() {
        let outside = at > total_at || opened.is_some_and(|first| at < first);
        if outside {
            if exposed(lines, at) || line.starts_with("$ ") {
                return true;
            }
            continue;
        }
        if at == total_at {
            continue;
        }
        if let Some(found) = title.captures(line) {
            listing = at == start;
            report = matches!(&found[1], "FAILURES" | "ERRORS");
            // pytest prints each section once; another one is not pytest's.
            if report && !reports.insert(found[1].to_owned()) {
                return true;
            }
            continue;
        }
        if report {
            if plugin
                .captures(line)
                .is_some_and(|c| !c[1].starts_with("Captured ") && &c[1] != "Hypothesis")
            {
                report = false;
            } else if opened.is_none() && progress.is_match(line) {
                // `-q` prints no header: a section before the progress is another program's.
                return true;
            } else {
                continue;
            }
        }
        let known = pytest_noise(line)
            || own.is_match(line)
            || pytest_stopped(line)
            || warnings.iter().any(|section| section.contains(&at))
            || (listing
                && (line.starts_with("FAILED ")
                    || line.starts_with("ERROR ")
                    || reported.contains(line.trim())))
            || (quiet.is_match(line) && !hit(line));
        if !known && (exposed(lines, at) || line.starts_with("$ ")) {
            return true;
        }
    }
    false
}

/// The lines of pytest's warnings sections, if the totals count the warnings. Each section is
/// printed once and holds only tests or files with indented messages below them, up to a blank
/// line and the `-- Docs:` line. A section with any other line, or with a hit, is left out.
fn pytest_warnings(lines: &[&str], total_at: usize) -> Vec<Range<usize>> {
    static ROW: OnceLock<Regex> = OnceLock::new();
    let row = ROW.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:\s*|  .*|\S+\.py::.+",
            r"|(?:\S+\.py|<[\w. ]+>)(?::\d+|: \d+ warnings?)?)$",
        ))
        .expect("pytest warning rows")
    });
    if !lines[total_at].contains(" warning") {
        return Vec::new();
    }
    [" warnings summary ", " warnings summary (final) "]
        .iter()
        .filter_map(|title| {
            let is_title =
                |l: &str| l.starts_with('=') && l.ends_with('=') && l.trim_matches('=') == *title;
            let mut titles = (0..total_at).filter(|&at| is_title(lines[at]));
            let first = titles.next()? + 1;
            let rows = lines[first..total_at].iter();
            let end = first + rows.take_while(|l| row.is_match(l) && !hit(l)).count();
            (titles.next().is_none()
                && lines[end - 1].trim().is_empty()
                && lines[end].starts_with("-- Docs: https://docs.pytest.org/"))
            .then_some(first..end)
        })
        .collect()
}

/// The full `E` line for a summary entry (`FAILED path::Class::test`) whose reason was clipped,
/// taken from the one failure section whose title names exactly that test. Several candidate
/// sections (same test name in two modules) or none means no restoration.
fn restore_reason(
    id: &str,
    prefix: &str,
    sections: &[(String, Vec<String>)],
    titles: &HashMap<&str, Vec<usize>>,
) -> Option<String> {
    let (label, node) = id.split_once(' ')?;
    let name = node.split_once("::")?.1.replace("::", ".");
    let wanted: Vec<String> = if label == "ERROR" {
        vec![
            format!("ERROR at setup of {name}"),
            format!("ERROR at teardown of {name}"),
        ]
    } else {
        vec![name]
    };
    let mut matching = wanted
        .iter()
        .filter_map(|title| titles.get(title.as_str()))
        .flatten();
    let (_, list) = &sections[*matching.next()?];
    if matching.next().is_some() {
        return None;
    }
    list.iter().find(|e| e.starts_with(prefix)).cloned()
}

/// Lines pytest prints around a passing run.
fn pytest_noise(line: &str) -> bool {
    static NOISE: OnceLock<Regex> = OnceLock::new();
    let noise = NOISE.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:\s*$",
            r"|=+ test session starts =+$",
            r"|platform \S+ -- Python ",
            r"|(?:rootdir|configfile|inifile|testpaths|cachedir|plugins|collecting|asyncio):? ",
            r"|collected \d+ items?",
            r"|\S+\.py [.sxXFE]+(?:\s+\[\s*\d+%\])?$",
            r"|[.sxX]+(?:\s+\[\s*\d+%\])?$",
            r"|\S+\.py::\S+ (?:PASSED|SKIPPED|XFAIL|XPASS)(?:\s+\[\s*\d+%\])?$)",
        ))
        .expect("pytest noise")
    });
    noise.is_match(line)
}

// ---------------------------------------------------------------------------- cargo test

fn cargo(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static RESULT: OnceLock<Regex> = OnceLock::new();
    static BLOCK: OnceLock<Regex> = OnceLock::new();
    let result = RESULT.get_or_init(|| {
        Regex::new(r"^test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored")
            .expect("cargo result")
    });
    let block =
        BLOCK.get_or_init(|| Regex::new(r"^---- (.+) stdout ----$").expect("cargo failure block"));
    let (mut passed, mut failed, mut ignored, mut binaries) = (0usize, 0usize, 0usize, 0usize);
    for line in lines {
        if let Some(c) = result.captures(line) {
            passed += c[1].parse::<usize>().ok()?;
            failed += c[2].parse::<usize>().ok()?;
            ignored += c[3].parse::<usize>().ok()?;
            binaries += 1;
        }
    }
    if binaries == 0 {
        return None;
    }
    // A test binary that crashed (overflow, abort, segfault) prints no `test result:` line, so
    // its failure would be missing from the sums; these shapes mean the totals cannot be trusted.
    static TARGETS: OnceLock<Regex> = OnceLock::new();
    let targets =
        TARGETS.get_or_init(|| Regex::new(r"^error: \d+ targets? failed").expect("cargo targets"));
    if lines
        .iter()
        .filter(|l| l.starts_with("error: test failed"))
        .count()
        > 1
        || lines
            .iter()
            .any(|l| targets.is_match(l) || l.contains("process didn't exit successfully"))
        || (code != 0 && failed == 0)
    {
        return None;
    }
    let totals = format!(
        "test result: {}. {passed} passed; {failed} failed; {ignored} ignored{}",
        if failed == 0 { "ok" } else { "FAILED" },
        if binaries > 1 {
            format!(" ({binaries} test binaries)")
        } else {
            String::new()
        }
    );
    if failed == 0 {
        // A clean run is reduced to its totals only when every other line is cargo/libtest
        // chatter; stray output (warnings, a program's own prints) takes the generic path.
        if !lines.iter().all(|l| libtest_noise(l)) {
            return None;
        }
        return (code == 0).then(|| format!("{totals}\n"));
    }
    // Names from every `failures:` list (the indented names closing each binary's output).
    let mut names: Vec<String> = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        if lines[index] == "failures:" {
            let mut next = index + 1;
            let mut listed = Vec::new();
            while next < lines.len() && lines[next].starts_with("    ") {
                listed.push(lines[next].trim().to_owned());
                next += 1;
            }
            names.extend(listed);
            index = next;
        } else {
            index += 1;
        }
    }
    if names.len() != failed || cargo_hides(lines, &names, block) {
        return None;
    }
    // `---- name stdout ----` blocks hold the panic message. The same name can recur in
    // another test binary, so blocks are consumed in log order, one per listed name.
    let mut blocks: Vec<(String, Vec<&str>)> = Vec::new();
    for line in lines {
        if let Some(c) = block.captures(line) {
            blocks.push((c[1].to_owned(), Vec::new()));
        } else if *line == "failures:" || line.starts_with("test result:") {
            blocks.push((String::new(), Vec::new()));
        } else if let Some((_, body)) = blocks.last_mut() {
            body.push(line);
        }
    }
    let mut slots: HashMap<&str, VecDeque<&[&str]>> = HashMap::new();
    for (name, body) in &blocks {
        slots.entry(name).or_default().push_back(body);
    }
    let failures: Vec<String> = names
        .iter()
        .map(|name| {
            let reason = slots
                .get_mut(name.as_str())
                .and_then(VecDeque::pop_front)
                .and_then(panic_reason);
            let head = format!("FAILED {name}");
            clip(
                &match reason {
                    Some(r) => format!("{head}: {r}"),
                    None => head,
                },
                LINE_CLIP,
            )
        })
        .collect();
    let mut totals_lines = vec![totals];
    if let Some(line) = lines.iter().find(|l| l.starts_with("error: test failed")) {
        totals_lines.push((*line).to_owned());
    }
    Some(assemble(failures, &totals_lines, limit, "failed tests"))
}

/// Whether the summary of a failing run would leave out a line the generic output shows. Only
/// the output blocks of the failing tests and cargo's and libtest's own lines may be left out:
/// not another program's lines, output of passing tests, uncaptured output (`--nocapture`) or
/// a compiler warning the generic output would pick.
fn cargo_hides(lines: &[&str], names: &[String], block: &Regex) -> bool {
    static OWN: OnceLock<Regex> = OnceLock::new();
    let own = OWN.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:test .+ \.\.\. FAILED(?: <.*>)?$|test .+ has been running for over \d+ seconds$",
            r"|error: (?:test|doctest) failed, to rerun pass |test result: FAILED\. |\s*Adding )",
        ))
        .expect("cargo failure lines")
    });
    let names: HashSet<&str> = names.iter().map(String::as_str).collect();
    let (mut failing, mut listing) = (false, false);
    for (at, &line) in lines.iter().enumerate() {
        if let Some(found) = block.captures(line) {
            failing = names.contains(&found[1]);
            listing = false;
        } else if line == "failures:" || line == "successes:" {
            (failing, listing) = (false, line == "failures:");
        } else if line.starts_with("test result: ") {
            (failing, listing) = (false, false);
        } else if !failing && !(listing && line.starts_with("    ")) {
            listing &= !line.trim().is_empty();
            // `cargo test -q` names a failing test as `name --- FAILED`.
            let known = libtest_noise(line)
                || own.is_match(line)
                || line
                    .strip_suffix(" --- FAILED")
                    .is_some_and(|name| names.contains(name));
            if !known && (exposed(lines, at) || line.starts_with("$ ")) {
                return true;
            }
        }
    }
    false
}

/// The panic message of one failure block, with `left:`/`right:` lines folded in.
fn panic_reason(body: &[&str]) -> Option<String> {
    let panic = body.iter().position(|l| l.contains("panicked at"));
    let message: Vec<&str> = match panic {
        Some(at) => {
            let line = body[at];
            // Pre-1.73: `panicked at 'msg', src/lib.rs:1:2` carries the message inline.
            if let Some((_, rest)) = line.split_once("panicked at '") {
                let inline = rest.rsplit_once("', ").map_or(rest, |(m, _)| m);
                let mut parts = vec![inline];
                parts.extend(
                    body[at + 1..]
                        .iter()
                        .take_while(|l| {
                            !l.starts_with("note:") && !l.starts_with("stack backtrace")
                        })
                        .filter(|l| !l.trim().is_empty())
                        .take(4),
                );
                return Some(join(&parts));
            }
            body[at + 1..]
                .iter()
                .take_while(|l| !l.starts_with("note:") && !l.starts_with("stack backtrace"))
                .filter(|l| !l.trim().is_empty())
                .take(5)
                .copied()
                .collect()
        }
        // Doctests and harness failures: no panic line, so the first output lines say it.
        None => body
            .iter()
            .filter(|l| !l.trim().is_empty() && !l.starts_with("note:"))
            .take(2)
            .copied()
            .collect(),
    };
    (!message.is_empty()).then(|| join(&message))
}

fn join(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|p| p.trim())
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Lines cargo and libtest print around a passing run.
fn libtest_noise(line: &str) -> bool {
    static NOISE: OnceLock<Regex> = OnceLock::new();
    let noise = NOISE.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:\s*$",
            r"|\s*(?:Compiling|Finished|Running|Doc-tests|Downloading|Downloaded|Fresh|Blocking|Updating|Locking) ",
            r"|running \d+ tests?$",
            r"|test .+ \.\.\. (?:ok|ignored)(?:, .*)?$",
            r"|[.i]+(?:\s+\[\s*\d+%\])?$",
            r"|all doctests ran in [\d.]+s; merged doctests compilation took [\d.]+s$",
            r"|test result: ok\. )",
        ))
        .expect("libtest noise")
    });
    noise.is_match(line)
}

// ---------------------------------------------------------------------------- tsc

/// `tsc` (plain, the format used when output is not a terminal): `file(line,col): error TSnnnn:
/// message`, with indented continuation lines. Every non-blank line must be a diagnostic or a
/// continuation, otherwise something else is in the log (a crash, `error TS5058:` with no file,
/// another command) and the generic path decides. A `Found N errors` line, when present, must
/// equal the diagnostics extracted.
fn tsc(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static DIAG: OnceLock<Regex> = OnceLock::new();
    static FOUND: OnceLock<Regex> = OnceLock::new();
    static FOREIGN: OnceLock<Regex> = OnceLock::new();
    static STRAY_POS: OnceLock<Regex> = OnceLock::new();
    let diag = DIAG.get_or_init(|| {
        Regex::new(r"^(.+?)\((\d+),(\d+)\): error (TS\d+): (.*)$").expect("tsc diagnostic")
    });
    let found = FOUND.get_or_init(|| Regex::new(r"^Found (\d+) errors?\b").expect("tsc found"));
    // Lines that read as another tool's error (`Error: …`, `TypeError: …`, `error: …`,
    // `… error …:`, `panic`, `Traceback`) rather than a message-chain continuation.
    let foreign = FOREIGN.get_or_init(|| {
        Regex::new(
            r"(?i)^(?:\w+\.)*\w*(?:error|exception)\b|^(?:fatal|panic|warning|traceback)\b|\berror\b[^:]*:",
        )
        .expect("tsc foreign")
    });
    // `path:line:col`, the shape of stack frames and most other tools' locations.
    let stray_pos = STRAY_POS
        .get_or_init(|| Regex::new(r"\S:\d+(?::\d+)?\)?$|\S:\d+:\d+\b").expect("tsc position"));
    if code == 0 {
        return None;
    }
    // (file, "line,col", code, message parts)
    let mut diags: Vec<(String, String, String, Vec<String>)> = Vec::new();
    let mut claimed: Option<usize> = None;
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            // A message-chain continuation: two-space-indented text under a diagnostic. Stack
            // frames, another tool's errors and runaway chains are not tsc's, so they bail out.
            let text = line.trim();
            if !line.starts_with("  ")
                || text.starts_with("at ")
                || foreign.is_match(text)
                || (!text.contains("): ") && stray_pos.is_match(text))
            {
                return None;
            }
            let parts = &mut diags.last_mut()?.3;
            if parts.len() > MAX_CONTINUATIONS {
                return None;
            }
            parts.push(text.to_owned());
        } else if let Some(c) = diag.captures(line) {
            diags.push((
                c[1].to_owned(),
                format!("{}:{}", &c[2], &c[3]),
                c[4].to_owned(),
                vec![c[5].trim().to_owned()],
            ));
        } else {
            let c = found.captures(line)?;
            if claimed.replace(c[1].parse().ok()?).is_some() {
                return None;
            }
        }
    }
    if diags.is_empty() || claimed.is_some_and(|n| n != diags.len()) {
        return None;
    }
    let mut files: HashSet<&str> = HashSet::new();
    let mut failures: Vec<String> = Vec::new();
    for (index, (file, at, tag, message)) in diags.iter().enumerate() {
        let full = format!("{at} {tag} {}", join_owned(message));
        // A long lone message is cut with a visible `…`; a continuation must never be cut away.
        if message.len() > 1 && full.chars().count() > LINE_CLIP {
            return None;
        }
        let row = clip(&full, LINE_CLIP);
        let first = index == 0 || diags[index - 1].0 != *file;
        let alone = first && diags.get(index + 1).is_none_or(|next| next.0 != *file);
        if alone {
            // A file with one diagnostic is one line, `file:line:col TSnnnn message`.
            failures.push(format!("{file}:{row}"));
        } else if first {
            failures.push(format!("{file}\n  {row}"));
        } else {
            failures.push(format!("  {row}"));
        }
        files.insert(file);
    }
    let total = format!(
        "tsc: {} error{} in {} file{}",
        diags.len(),
        if diags.len() == 1 { "" } else { "s" },
        files.len(),
        if files.len() == 1 { "" } else { "s" }
    );
    Some(assemble(failures, &[total], limit, "errors"))
}

fn join_owned(parts: &[String]) -> String {
    parts
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" | ")
}

// ---------------------------------------------------------------------------- eslint

/// ESLint's default `stylish` formatter: a file path line, indented `line:col  severity
/// message  rule` rows, then `✖ N problems (E errors, W warnings)`. A summary needs every row to
/// parse, rows to equal both the problem total and the error/warning split, and no other
/// output anywhere (a header without rows is a stray line).
fn eslint(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static TOTAL: OnceLock<Regex> = OnceLock::new();
    static FIXABLE: OnceLock<Regex> = OnceLock::new();
    static ROW: OnceLock<Regex> = OnceLock::new();
    let total = TOTAL.get_or_init(|| {
        Regex::new(r"^✖ (\d+) problems? \((\d+) errors?, (\d+) warnings?\)$").expect("eslint total")
    });
    let fixable = FIXABLE.get_or_init(|| {
        Regex::new(
            r"^\s+\d+ (?:errors?|warnings?)(?: and \d+ (?:errors?|warnings?))? potentially fixable with the `--fix` option\.$",
        )
        .expect("eslint fixable")
    });
    let row = ROW.get_or_init(|| {
        Regex::new(r"^\s+(\d+):(\d+)\s+(error|warning)\s+(.*\S)\s*$").expect("eslint row")
    });
    let mut totals: Option<(usize, usize, usize)> = None;
    let mut totals_lines: Vec<String> = Vec::new();
    let mut header: Option<&str> = None;
    let mut rows_in_header = 0usize;
    let mut groups: Vec<(&str, Vec<String>)> = Vec::new(); // (file line, rows)
    let (mut errors, mut warnings) = (0usize, 0usize);
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        if let Some(c) = total.captures(line) {
            if totals.is_some() || header.is_some() && rows_in_header == 0 {
                return None;
            }
            totals = Some((c[1].parse().ok()?, c[2].parse().ok()?, c[3].parse().ok()?));
            totals_lines.push((*line).to_owned());
        } else if fixable.is_match(line) {
            totals?;
            totals_lines.push(line.trim().to_owned());
        } else if totals.is_some() {
            return None;
        } else if line.starts_with(' ') || line.starts_with('\t') {
            let c = row.captures(line)?;
            let path = header?;
            let rest = &c[4];
            // The rule id is the last token after a run of spaces; parse errors have none.
            let text = match rest.rsplit_once("  ") {
                Some((msg, rule)) if !rule.trim().contains(' ') && !msg.trim().is_empty() => {
                    format!("{} ({})", msg.trim(), rule.trim())
                }
                _ => rest.trim().to_owned(),
            };
            let body = clip(&format!("{}:{} {} {text}", &c[1], &c[2], &c[3]), LINE_CLIP);
            if rows_in_header == 0 {
                groups.push((path, Vec::new()));
            }
            groups.last_mut()?.1.push(body);
            rows_in_header += 1;
            if &c[3] == "error" {
                errors += 1;
            } else {
                warnings += 1;
            }
        } else {
            if header.is_some() && rows_in_header == 0 {
                return None;
            }
            header = Some(line);
            rows_in_header = 0;
        }
    }
    let (all, want_errors, want_warnings) = totals?;
    if header.is_some() && rows_in_header == 0
        || all != errors + warnings
        || all == 0
        || errors != want_errors
        || warnings != want_warnings
        || (errors > 0) == (code == 0)
    {
        return None;
    }
    // stylish prints absolute paths; inside the working directory they are shown relative to it.
    // A file with one problem is one line, `file:line:col severity message (rule)`.
    let cwd = std::env::current_dir().ok();
    let mut failures: Vec<String> = Vec::new();
    for (path, rows) in &groups {
        let path = cwd
            .as_deref()
            .map_or_else(|| (*path).to_owned(), |base| relative_to(path, base));
        if rows.len() == 1 {
            failures.push(format!("{path}:{}", rows[0]));
            continue;
        }
        for (n, row) in rows.iter().enumerate() {
            failures.push(if n == 0 {
                format!("{path}\n  {row}")
            } else {
                format!("  {row}")
            });
        }
    }
    Some(assemble(failures, &totals_lines, limit, "problems"))
}

/// `path` relative to `base` when it lies inside it (either separator; ASCII case is ignored on
/// Windows), otherwise unchanged.
fn relative_to(path: &str, base: &std::path::Path) -> String {
    let fold = |s: &str| -> String {
        let s = s.replace('\\', "/");
        if cfg!(windows) {
            s.to_ascii_lowercase()
        } else {
            s
        }
    };
    let base = fold(&base.to_string_lossy());
    let base = base.trim_end_matches('/');
    let folded = fold(path);
    // Same byte length as `path`: only `\` and ASCII letters were mapped.
    if !base.is_empty()
        && folded.len() > base.len() + 1
        && folded.starts_with(base)
        && folded.as_bytes()[base.len()] == b'/'
    {
        if let Some(rest) = path.get(base.len() + 1..) {
            return rest.to_owned();
        }
    }
    path.to_owned()
}

// ---------------------------------------------------------------------------- vitest

/// Vitest's default reporter: a `Failed Tests N` section of ` FAIL  file > suite > test` blocks,
/// then `Test Files …` and `Tests  F failed | P passed (T)`. The summary needs the FAIL blocks to
/// equal both the `Tests` failed count and the section banner, and their distinct files to
/// equal the `Test Files` failed count; failed suites, unhandled errors and any other banner
/// (or a clean run with any other output) take the generic path.
fn vitest(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static FILES: OnceLock<Regex> = OnceLock::new();
    static TESTS: OnceLock<Regex> = OnceLock::new();
    static BANNER: OnceLock<Regex> = OnceLock::new();
    static FAILED: OnceLock<Regex> = OnceLock::new();
    static AT: OnceLock<Regex> = OnceLock::new();
    let files_re =
        FILES.get_or_init(|| Regex::new(r"^\s+Test Files\s+(.+)$").expect("vitest files"));
    let tests_re = TESTS.get_or_init(|| Regex::new(r"^\s+Tests\s+(.+)$").expect("vitest tests"));
    let banner = BANNER.get_or_init(|| Regex::new(r"^⎯+ (.+?) ⎯+$").expect("vitest banner"));
    let failed_re = FAILED.get_or_init(|| Regex::new(r"(\d+) failed").expect("vitest failed"));
    let at_re = AT.get_or_init(|| Regex::new(r"^ ❯ (.+?):(\d+):(\d+)$").expect("vitest location"));
    let mut files_at = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| files_re.is_match(l));
    let mut tests_at = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| tests_re.is_match(l));
    let (files_index, files_line) = files_at.next()?;
    let (tests_index, tests_line) = tests_at.next()?;
    if files_at.next().is_some() || tests_at.next().is_some() || files_index > tests_index {
        return None;
    }
    let files_value = files_re.captures(files_line)?[1].to_owned();
    let tests_value = tests_re.captures(tests_line)?[1].to_owned();
    let count = |re: &Regex, text: &str| -> Option<usize> {
        re.captures(text).map_or(Some(0), |c| c[1].parse().ok())
    };
    if !tests_value.contains('(') || !files_value.contains('(') {
        return None; // `Tests  no tests`
    }
    let failed_tests = count(failed_re, &tests_value)?;
    let failed_files = count(failed_re, &files_value)?;
    let totals = vec![
        format!("Test Files  {}", files_value.trim()),
        format!("Tests  {}", tests_value.trim()),
    ];
    let mut section: Option<(usize, usize)> = None; // (line index, N in the banner)
    for (index, line) in lines.iter().enumerate() {
        if let Some(c) = banner.captures(line) {
            let title = c[1].trim();
            let n = title
                .strip_prefix("Failed Tests ")
                .and_then(|n| n.parse().ok());
            match (n, section) {
                (Some(n), None) => section = Some((index, n)),
                _ => return None, // failed suites, unhandled errors, a second section
            }
        }
    }
    if failed_tests == 0 {
        static NOISE: OnceLock<Regex> = OnceLock::new();
        let noise = NOISE.get_or_init(|| {
            Regex::new(concat!(
                r"^(?:\s*$",
                r"|\s*RUN\s+v\S+",
                r"|\s*✓ .*\(\d+ tests?.*\)(?: \d+ms)?$",
                r"|\s+Start at\s",
                r"|\s+Duration\s)",
            ))
            .expect("vitest noise")
        });
        let clean = code == 0
            && failed_files == 0
            && section.is_none()
            && lines
                .iter()
                .enumerate()
                .all(|(i, l)| i == files_index || i == tests_index || noise.is_match(l));
        return clean.then(|| format!("{}\n{}\n", totals[0], totals[1]));
    }
    let (start, banner_count) = section?;
    if code == 0 || banner_count != failed_tests || start >= files_index {
        return None;
    }
    // Everything outside the FAIL blocks must be known reporter output.
    static ROWS: OnceLock<Regex> = OnceLock::new();
    static TAIL: OnceLock<Regex> = OnceLock::new();
    static SEP: OnceLock<Regex> = OnceLock::new();
    let rows = ROWS.get_or_init(|| {
        Regex::new(r"^(?:\s*$|\s*RUN\s+v\S+.*|\s*[✓❯×↓] \S.*)$").expect("vitest rows")
    });
    let tail = TAIL.get_or_init(|| {
        Regex::new(r"^(?:\s*$|\s+Start at\s+\S.*|\s+Duration\s+\S.*)$").expect("vitest tail")
    });
    let sep = SEP.get_or_init(|| Regex::new(r"^⎯+\[(\d+)/(\d+)\]⎯*$").expect("vitest separator"));
    // Before the section: the RUN header and file/suite/test rows.
    if !lines[..start].iter().all(|l| rows.is_match(l)) {
        return None;
    }
    // After `Test Files`: blanks only up to `Tests`, then only Start at / Duration.
    if !lines[files_index + 1..tests_index]
        .iter()
        .all(|l| l.trim().is_empty())
        || !lines[tests_index + 1..].iter().all(|l| tail.is_match(l))
    {
        return None;
    }
    // Inside the section each FAIL block ends with its `[k/N]` separator, in order; only
    // blank lines may sit between the banner and the first block or after the last separator.
    let mut seps: Vec<usize> = Vec::new();
    for (i, line) in lines.iter().enumerate().take(files_index).skip(start + 1) {
        if let Some(c) = sep.captures(line) {
            let (k, n): (usize, usize) = (c[1].parse().ok()?, c[2].parse().ok()?);
            if k != seps.len() + 1 || n != failed_tests {
                return None;
            }
            seps.push(i);
        }
    }
    let heads: Vec<usize> = (start + 1..files_index)
        .filter(|&i| lines[i].starts_with(" FAIL  "))
        .collect();
    if heads.len() != failed_tests || seps.len() != failed_tests {
        return None;
    }
    let mut floor = start;
    for (&head, &end) in heads.iter().zip(&seps) {
        if head <= floor
            || head >= end
            || !lines[floor + 1..head].iter().all(|l| l.trim().is_empty())
        {
            return None;
        }
        floor = end;
    }
    if !lines[floor + 1..files_index]
        .iter()
        .all(|l| l.trim().is_empty())
    {
        return None;
    }
    let mut distinct: HashSet<&str> = HashSet::new();
    let mut failures: Vec<String> = Vec::new();
    for (n, &head) in heads.iter().enumerate() {
        let id = lines[head][" FAIL  ".len()..].trim();
        let file = id.split(" > ").next().unwrap_or(id).trim();
        distinct.insert(file);
        let body = &lines[head + 1..seps[n]];
        let message: Vec<&str> = body
            .iter()
            .take_while(|l| !l.trim().is_empty() && !l.starts_with(" ❯ "))
            .take(3)
            .copied()
            .collect();
        let at = body
            .iter()
            .take_while(|l| !l.starts_with('⎯'))
            .find_map(|l| at_re.captures(l))
            .filter(|c| c[1].replace('\\', "/").ends_with(&file.replace('\\', "/")))
            .map(|c| format!(" ({}:{})", &c[2], &c[3]))
            .unwrap_or_default();
        let head = format!("FAIL {id}{at}");
        failures.push(clip(
            &if message.is_empty() {
                head
            } else {
                format!("{head}: {}", join(&message))
            },
            LINE_CLIP,
        ));
    }
    if distinct.len() != failed_files {
        return None;
    }
    Some(assemble(failures, &totals, limit, "failed tests"))
}

// ---------------------------------------------------------------------------- jest

/// One `  ● title` failure block of a jest suite.
struct JestBlock<'a> {
    suite: usize,
    title: &'a str,
    body: Vec<&'a str>,
    repeat: bool, // inside `Summary of all failing tests`
}

/// Jest's default reporter (29/30, piped): `PASS|FAIL file` suite headers, `  ● suite › test`
/// failure blocks with a four-space-indented body, then `Test Suites: …`, `Tests: …`,
/// `Snapshots:`, `Time:` and `Ran all test suites`. The summary needs the blocks to equal the
/// `Tests` failed count, the FAIL suites the `Test Suites` failed count (each with a block), and
/// every line to be the reporter's own; anything else takes the generic path. A describe name
/// has no marker, so one that reads like a failure must appear in a failure's title.
fn jest(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static SUITE: OnceLock<Regex> = OnceLock::new();
    static FAILED: OnceLock<Regex> = OnceLock::new();
    static TOTAL: OnceLock<Regex> = OnceLock::new();
    static TAIL: OnceLock<Regex> = OnceLock::new();
    static AT: OnceLock<Regex> = OnceLock::new();
    static SNAPSHOT: OnceLock<Regex> = OnceLock::new();
    let snapshot_re = SNAPSHOT.get_or_init(|| {
        Regex::new(r"^ › \d+ snapshots? (?:files? )?(?:written|failed|updated|removed|obsolete)\b")
            .expect("jest snapshot summary")
    });
    let suite_re = SUITE.get_or_init(|| {
        Regex::new(r"^(PASS|FAIL) +(\S.*?)(?: \(\d+(?:\.\d+)? m?s\))?$").expect("jest suite")
    });
    let failed_re = FAILED.get_or_init(|| Regex::new(r"\b(\d+) failed\b").expect("jest failed"));
    let total_re = TOTAL.get_or_init(|| Regex::new(r"\b(\d+) total$").expect("jest total"));
    let tail = TAIL.get_or_init(|| {
        Regex::new(r"^(?:\s*|Snapshots: +\S.*|Time: +\S.*|Ran all test suites.*)$")
            .expect("jest tail")
    });
    let at_re = AT.get_or_init(|| {
        Regex::new(r"^\s+at (?:.*? \()?(.+?):(\d+):(\d+)\)?$").expect("jest frame")
    });
    let one = |prefix: &str| -> Option<usize> {
        let mut found = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.starts_with(prefix));
        let (index, _) = found.next()?;
        found.next().is_none().then_some(index)
    };
    let suites_at = one("Test Suites:")?;
    let tests_at = one("Tests:")?;
    if tests_at < suites_at
        || !lines[suites_at + 1..tests_at]
            .iter()
            .all(|l| l.trim().is_empty())
        || !lines[tests_at + 1..].iter().all(|l| tail.is_match(l))
    {
        return None;
    }
    let suites_value = lines[suites_at]["Test Suites:".len()..].trim();
    let tests_value = lines[tests_at]["Tests:".len()..].trim();
    let count = |text: &str| -> Option<usize> {
        failed_re
            .captures(text)
            .map_or(Some(0), |c| c[1].parse().ok())
    };
    let failed_tests = count(tests_value)?;
    let failed_suites = count(suites_value)?;
    let total: usize = total_re.captures(tests_value)?[1].parse().ok()?;
    total_re.captures(suites_value)?;
    let mut totals = vec![
        format!("Test Suites: {suites_value}"),
        format!("Tests: {tests_value}"),
    ];
    // `Snapshots:` is kept unless nothing happened to them (`0 total`, `2 passed, 2 total`).
    let mut snapshots = lines[tests_at + 1..]
        .iter()
        .filter_map(|l| l.strip_prefix("Snapshots:"))
        .map(str::trim);
    if let Some(value) = snapshots.next() {
        let passed = value.split_once(" passed, ").map_or(value, |(n, rest)| {
            if n.bytes().all(|b| b.is_ascii_digit()) {
                rest
            } else {
                value
            }
        });
        let normal = passed
            .strip_suffix(" total")
            .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()));
        if !normal {
            totals.push(format!("Snapshots: {value}"));
        }
    }
    if snapshots.next().is_some() {
        return None;
    }
    // Suite sections, failure blocks, the optional repeat section and snapshot summary.
    let region = &lines[..suites_at];
    let mut suites: Vec<(&str, bool, bool)> = Vec::new(); // (file, failed, repeat)
    let mut blocks: Vec<JestBlock> = Vec::new();
    let (mut repeat, mut snapshot, mut in_block) = (false, false, false);
    let mut doubtful: Vec<(usize, usize, &str)> = Vec::new(); // (suite, depth, describe name)
    let mut crosses = 0usize;
    for (i, line) in region.iter().enumerate() {
        if line.trim().is_empty() {
            if in_block {
                blocks.last_mut()?.body.push(line);
            }
            continue;
        }
        if *line == "Summary of all failing tests" {
            if repeat || snapshot {
                return None;
            }
            (repeat, in_block) = (true, false);
            suites.push(("", false, true)); // no suite open until the next header
            continue;
        }
        if *line == "Snapshot Summary" {
            (snapshot, in_block) = (true, false);
            continue;
        }
        if snapshot {
            if snapshot_re.is_match(line) {
                continue;
            }
            return None;
        }
        if let Some(c) = suite_re.captures(line) {
            suites.push((c.get(2)?.as_str(), &c[1] == "FAIL", repeat));
            in_block = false;
            continue;
        }
        if let Some(title) = line.strip_prefix("  ● ") {
            let (file, failed, _) = *suites.last()?;
            if !failed || file.is_empty() || title.trim() == "Test suite failed to run" {
                return None;
            }
            blocks.push(JestBlock {
                suite: suites.len() - 1,
                title: title.trim(),
                body: Vec::new(),
                repeat,
            });
            in_block = true;
            continue;
        }
        if in_block {
            if line.starts_with("    ") {
                blocks.last_mut()?.body.push(line);
                continue;
            }
            return None; // console output, another tool, a crash
        }
        // A suite's verbose rows: `✓`/`✕`/`○`/`✎` tests and the describe names above them.
        let (file, _, _) = *suites.last()?;
        let text = line.trim_start();
        let indent = line.len() - text.len();
        if file.is_empty() || indent < 2 {
            return None;
        }
        if ["✓ ", "✕ ", "○ ", "✎ ", "√ ", "× "]
            .iter()
            .any(|m| text.starts_with(m))
        {
            crosses += usize::from(text.starts_with(['✕', '×']));
            continue;
        }
        let deeper = region[i + 1..]
            .iter()
            .find(|l| !l.trim().is_empty())
            .is_some_and(|next| next.len() - next.trim_start().len() > indent);
        if indent % 2 != 0 || text.starts_with("console.") || !deeper {
            return None;
        }
        if hit(line) || (in_tail(lines, i) && states_warning(line)) {
            doubtful.push((suites.len() - 1, indent / 2 - 1, text.trim_end()));
        }
    }
    if !doubtful.is_empty() {
        // A failure's title names the describe blocks around its test: `outer › inner › test`.
        let mut groups: HashSet<(usize, usize, &str)> = HashSet::new();
        for block in &blocks {
            let parts: Vec<&str> = block.title.split(" › ").collect();
            for (depth, part) in parts[..parts.len() - 1].iter().enumerate() {
                groups.insert((block.suite, depth, part));
            }
        }
        if !doubtful.iter().all(|name| groups.contains(name)) {
            return None;
        }
    }
    // More failed rows than failed tests, or a snapshot summary that no total repeats.
    if crosses > failed_tests || (snapshot && totals.len() == 2) {
        return None;
    }
    let main: Vec<&JestBlock> = blocks.iter().filter(|b| !b.repeat).collect();
    let failing: Vec<usize> = (0..suites.len())
        .filter(|&s| suites[s].1 && !suites[s].2)
        .collect();
    if failed_tests == 0 {
        let clean = code == 0
            && failed_suites == 0
            && total > 0
            && blocks.is_empty()
            && !repeat
            && !snapshot
            && suites.iter().any(|s| !s.2);
        return clean.then(|| totals.join("\n") + "\n");
    }
    let explained: HashSet<usize> = main.iter().map(|b| b.suite).collect();
    if code == 0
        || main.len() != failed_tests
        || failing.len() != failed_suites
        || failing.iter().any(|s| !explained.contains(s))
    {
        return None;
    }
    if repeat {
        // The repeated section must name exactly the same failures.
        let ids = |repeat: bool| {
            let mut ids: Vec<(&str, &str)> = blocks
                .iter()
                .filter(|b| b.repeat == repeat)
                .map(|b| (suites[b.suite].0, b.title))
                .collect();
            ids.sort_unstable();
            ids
        };
        if ids(false) != ids(true) {
            return None;
        }
    }
    let failures: Vec<String> = main
        .iter()
        .map(|block| {
            let file = suites[block.suite].0;
            let wanted = file.replace('\\', "/");
            let at = block
                .body
                .iter()
                .find_map(|l| at_re.captures(l))
                .filter(|c| c[1].replace('\\', "/").ends_with(&wanted))
                .map(|c| format!(" ({}:{})", &c[2], &c[3]))
                .unwrap_or_default();
            let message = jest_message(&block.body);
            let head = format!("FAIL {file} > {}{at}", block.title);
            clip(
                &if message.is_empty() {
                    head
                } else {
                    format!("{head}: {}", join(&message))
                },
                LINE_CLIP,
            )
        })
        .collect();
    Some(assemble(failures, &totals, limit, "failed tests"))
}

/// The first paragraph of a jest failure (at most three lines); for a matcher failure
/// (`expect(received).toBe(expected)`) also the `Expected …`/`Received …` lines that follow.
fn jest_message<'a>(body: &[&'a str]) -> Vec<&'a str> {
    let mut paragraphs = body
        .split(|l| l.trim().is_empty())
        .filter(|p| !p.is_empty());
    let Some(first) = paragraphs.next() else {
        return Vec::new();
    };
    let mut message: Vec<&str> = first.iter().take(3).map(|l| l.trim()).collect();
    if message[0].starts_with("expect(") {
        if let Some(next) = paragraphs.next() {
            message.extend(
                next.iter()
                    .map(|l| l.trim())
                    .filter(|l| l.starts_with("Expected") || l.starts_with("Received"))
                    .take(2),
            );
        }
    }
    message
}

// ---------------------------------------------------------------------------- go test

/// What one package's test output has said so far (reset at its `ok`/`FAIL` line).
#[derive(Default)]
struct GoPackage {
    failed: Vec<String>,
    /// The names in `failed`.
    failing: HashSet<String>,
    /// A test's own lines, each with its index in the log.
    output: HashMap<String, Vec<(usize, String)>>,
    current: Option<String>,
    last_failed: Option<String>,
    panic: Option<(Option<String>, Vec<String>)>,
    touched: bool,
}

/// `go test` (plain or `-v`): `--- FAIL: Test (0.00s)` results with their indented output,
/// `panic:` traces, `# pkg` build-error blocks and `ok`/`FAIL`/`?` package lines. go prints no
/// test count, so the summary needs every FAIL package to be explained by a failing test, a
/// panic or a build failure, no failure outside a FAIL package, no package without tests to run,
/// no unknown line, no output of a passing test that reads like a failure and an exit code that
/// agrees; otherwise the generic path decides.
fn gotest(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static PKG: OnceLock<Regex> = OnceLock::new();
    static RESULT: OnceLock<Regex> = OnceLock::new();
    static EVENT: OnceLock<Regex> = OnceLock::new();
    static NOISE: OnceLock<Regex> = OnceLock::new();
    let pkg_re = PKG.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:(ok)\s+(\S+)\s+(?:\d+(?:\.\d+)?s|\(cached\))(?:\s.*)?",
            r"|(FAIL)\s+(\S+)\s+(?:(\d+(?:\.\d+)?s)(?:\s.*)?|\[(?:build|setup) failed\])",
            r"|(\?)\s+(\S+)\s+\[no test files\])$",
        ))
        .expect("go package")
    });
    let result = RESULT.get_or_init(|| {
        Regex::new(r"^\s*--- (FAIL|PASS|SKIP): (\S+) \(\d+(?:\.\d+)?s\)$").expect("go result")
    });
    let event = EVENT.get_or_init(|| {
        Regex::new(r"^=== (?:RUN|PAUSE|CONT|NAME)(?:\s+(\S+))?\s*$").expect("go event")
    });
    let noise = NOISE.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:FAIL|PASS|exit status \d+",
            r"|go: downloading \S+ \S+|coverage: \S.*|\t\S+\t+coverage: \S.*)$",
        ))
        .expect("go noise")
    });
    let cwd = std::env::current_dir().ok();
    let mut pkg = GoPackage::default();
    let mut failures: Vec<String> = Vec::new();
    let (mut found, mut build_failed, mut failed_pkgs, mut tested) = (0, 0, 0, 0);
    let mut open_builds = 0usize; // `# pkg` blocks not yet followed by `[build failed]`
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        index += 1;
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with("# ") {
            // A build-error block: the header (go vet adds a `# [pkg]` line), then compile
            // errors up to the next go line.
            let mut block = vec![clip(line, LINE_CLIP)];
            while index < lines.len() && lines[index].starts_with("# [") {
                block[0] = clip(&format!("{}\n{}", block[0], lines[index]), 2 * LINE_CLIP);
                index += 1;
            }
            while index < lines.len()
                && !lines[index].trim().is_empty()
                && !lines[index].starts_with("# ")
                && !pkg_re.is_match(lines[index])
                && !noise.is_match(lines[index])
                && !result.is_match(lines[index])
                && !event.is_match(lines[index])
            {
                let text = lines[index];
                let text = match text.strip_prefix('\t') {
                    Some(rest) => format!("    {}", rest.trim()),
                    None => text.trim_end().to_owned(),
                };
                block.push(clip(&text, LINE_CLIP));
                index += 1;
            }
            if block.len() < 2 {
                return None;
            }
            failures.push(format!("{}\n{}", block[0], block[1]));
            failures.extend(block.drain(2..));
            open_builds += 1;
            continue;
        }
        if line.starts_with("panic: ") {
            let parts = go_panic(lines, &mut index, pkg_re, cwd.as_deref())?;
            if pkg.panic.is_some() {
                return None;
            }
            pkg.panic = Some((pkg.last_failed.clone(), parts));
            pkg.touched = true;
            continue;
        }
        if let Some(c) = pkg_re.captures(line) {
            let (status, name) = if c.get(1).is_some() {
                ("ok", &c[2])
            } else if c.get(3).is_some() {
                ("FAIL", &c[4])
            } else {
                ("?", &c[7])
            };
            let done = std::mem::take(&mut pkg);
            if line.contains("[no tests to run]") || go_hides(&done, lines) {
                return None;
            }
            if status == "FAIL" && c.get(5).is_none() {
                // `[build failed]` / `[setup failed]`: explained by the `# pkg` blocks above.
                if done.touched || (open_builds == 0 && build_failed == 0) {
                    return None;
                }
                open_builds = 0;
                build_failed += 1;
                failed_pkgs += 1;
                tested += 1;
                let reason = &line[line.rfind('[')?..];
                failures.push(clip(
                    &format!("FAIL {name} {}", reason.trim_end()),
                    LINE_CLIP,
                ));
                continue;
            }
            if status != "FAIL" {
                if !done.failed.is_empty() || done.panic.is_some() {
                    return None;
                }
                tested += usize::from(status == "ok");
                continue;
            }
            let rows = go_rows(&done, lines)?;
            if rows.is_empty() {
                return None; // a FAIL package nothing explains (os.Exit, TestMain)
            }
            found += rows.len();
            failed_pkgs += 1;
            tested += 1;
            for (n, row) in rows.into_iter().enumerate() {
                failures.push(if n == 0 {
                    format!("FAIL {name}\n{row}")
                } else {
                    row
                });
            }
            continue;
        }
        if let Some(c) = result.captures(line) {
            let name = c[2].to_owned();
            pkg.touched = true;
            pkg.current = Some(name.clone());
            if &c[1] == "FAIL" {
                if pkg.failing.insert(name.clone()) {
                    pkg.failed.push(name.clone());
                }
                pkg.last_failed = Some(name);
            } else {
                pkg.last_failed = None;
            }
            continue;
        }
        if let Some(c) = event.captures(line) {
            pkg.touched = true;
            pkg.last_failed = None;
            if let Some(name) = c.get(1) {
                pkg.current = Some(name.as_str().to_owned());
            }
            continue;
        }
        if noise.is_match(line) {
            continue;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            // A test's own output (`    x_test.go:12: message`).
            let name = pkg.current.clone()?;
            pkg.output
                .entry(name)
                .or_default()
                .push((index - 1, line.trim().to_owned()));
            continue;
        }
        return None; // another tool's line, a program's own print, a data race report
    }
    let incomplete = pkg.touched || !pkg.failed.is_empty() || pkg.panic.is_some();
    if incomplete || open_builds > 0 || tested == 0 || (failed_pkgs > 0) == (code == 0) {
        return None;
    }
    let packages = |n: usize| if n == 1 { "package" } else { "packages" };
    if failed_pkgs == 0 {
        return Some(format!("go test: ok in {tested} {}\n", packages(tested)));
    }
    let mut counts = Vec::new();
    // Counts the rows: a parent whose subtest failed has none, a panic outside any test has one.
    if found > 0 {
        counts.push(format!(
            "{found} failure{}",
            if found == 1 { "" } else { "s" }
        ));
    }
    if build_failed > 0 {
        counts.push(format!("{build_failed} build failed"));
    }
    let total = format!(
        "go test: {} in {failed_pkgs} of {tested} {}",
        counts.join(", "),
        packages(tested)
    );
    Some(assemble(failures, &[total], limit, "failures"))
}

/// Whether a test that did not fail printed a line the generic output would show as a failure
/// or, near the end of the log, as a warning. The `file_test.go:12: ` in front is not read.
fn go_hides(pkg: &GoPackage, lines: &[&str]) -> bool {
    static AT: OnceLock<Regex> = OnceLock::new();
    let at_re = AT.get_or_init(|| Regex::new(r"^\S+\.go:\d+: ").expect("go output location"));
    pkg.output
        .iter()
        .filter(|(name, _)| !pkg.failing.contains(*name))
        .flat_map(|(_, output)| output)
        .any(|(at, text)| {
            let text = at_re.replace(text, "");
            hit(&text) || (in_tail(lines, *at) && states_warning(&text))
        })
}

/// One row per failing test of a finished package. A parent whose only failure is a failing
/// subtest is implied by the subtest's `Parent/child` name and left out; a panic outside any
/// test gets its own row. `None` when a row would hide something.
fn go_rows(pkg: &GoPackage, lines: &[&str]) -> Option<Vec<String>> {
    let mut sorted: Vec<&str> = pkg.failed.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    let mut rows = Vec::new();
    for name in &pkg.failed {
        let own = pkg.output.get(name).map_or(&[][..], Vec::as_slice);
        let panic = match &pkg.panic {
            Some((Some(owner), lines)) if owner == name => lines.as_slice(),
            _ => &[],
        };
        let children = format!("{name}/");
        let parent = sorted
            .get(sorted.partition_point(|other| *other < children.as_str()))
            .is_some_and(|other| other.starts_with(&children));
        if !(parent && own.is_empty() && panic.is_empty()) {
            rows.push(go_row(name, own, panic, lines)?);
        }
    }
    if let Some((None, lines)) = &pkg.panic {
        let parts: Vec<&str> = lines.iter().map(String::as_str).collect();
        rows.push(clip(&format!("  {}", join(&parts)), LINE_CLIP));
    }
    Some(rows)
}

/// `  Name: output | output`, then the panic: at most five output lines and only whole ones,
/// followed by the number left out. `None` when one of those could be a failure or is in the
/// generic output anyway, or when not even one line fits. A single line may be cut (`…`).
fn go_row(name: &str, own: &[(usize, String)], panic: &[String], lines: &[&str]) -> Option<String> {
    let mut shown = own.len().min(5);
    loop {
        let left = own.len() - shown;
        let more = format!(
            "… {left} more line{} in the log",
            if left == 1 { "" } else { "s" }
        );
        let mut parts: Vec<&str> = own[..shown].iter().map(|(_, l)| l.as_str()).collect();
        if left > 0 {
            parts.push(&more);
        }
        parts.extend(panic.iter().map(String::as_str));
        let row = if parts.is_empty() {
            format!("  {name}")
        } else {
            format!("  {name}: {}", join(&parts))
        };
        if row.chars().count() <= LINE_CLIP || own.is_empty() || parts.len() == 1 {
            let risky = |(at, text): &(usize, String)| {
                in_tail(lines, *at) || hit(text) || output_trouble(text)
            };
            return (!own[shown..].iter().any(risky)).then(|| clip(&row, LINE_CLIP));
        }
        if shown <= 1 {
            return None;
        }
        shown -= 1;
    }
}

/// A `panic:` trace starting at `lines[*index - 1]`, consumed up to its `exit status N` (or the
/// package's FAIL line, which is left for the caller): the panic line, up to three tab-indented
/// detail lines (`running tests:` of a timeout; not the `[recovered]` repeat) and the first
/// frame outside the Go runtime and standard library, `pkg.Func at file:line`. A trace that
/// never ends is an incomplete log.
fn go_panic(
    lines: &[&str],
    index: &mut usize,
    pkg_re: &Regex,
    cwd: Option<&std::path::Path>,
) -> Option<Vec<String>> {
    const STD: [&str; 10] = [
        "runtime.",
        "testing.",
        "panic(",
        "time.",
        "sync.",
        "reflect.",
        "os.",
        "internal/",
        "created by ",
        "goroutine ",
    ];
    let mut parts = vec![lines[*index - 1].trim().to_owned()];
    while *index < lines.len() && lines[*index].starts_with('\t') {
        let detail = lines[*index].trim();
        if parts.len() < 4 && !detail.starts_with("panic: ") {
            parts.push(detail.to_owned());
        }
        *index += 1;
    }
    let start = *index;
    let end = (start..lines.len()).find(|&i| {
        lines[i].starts_with("exit status ") || lines[i] == "FAIL" || pkg_re.is_match(lines[i])
    })?;
    let frame = (start..end.saturating_sub(1)).find_map(|i| {
        let func = lines[i];
        let at = lines[i + 1];
        if func.starts_with('\t')
            || func.trim().is_empty()
            || !at.starts_with('\t')
            || !at.contains(".go:")
            || at.contains("_testmain.go:")
            || STD.iter().any(|s| func.starts_with(s))
        {
            return None;
        }
        let func = match func.rfind('(') {
            Some(open) if func.ends_with(')') => &func[..open],
            _ => func,
        };
        let func = func.rsplit('/').next().unwrap_or(func);
        let at = at.trim();
        let at = at.split(" +0x").next().unwrap_or(at);
        let at = cwd.map_or_else(|| at.to_owned(), |base| relative_to(at, base));
        Some(format!("{func} at {at}"))
    });
    parts.extend(frame);
    *index = if lines[end].starts_with("exit status ") {
        end + 1
    } else {
        end
    };
    Some(parts)
}

// ---------------------------------------------------------------------------- script wrappers

/// Deepest chain of scripts that call each other.
const MAX_SCRIPTS: usize = 3;

#[derive(Clone, Copy, PartialEq)]
enum ScriptKind {
    /// npm 7+: `> pkg@1.0.0 test`, `> jest`; prints nothing after a failure.
    Banner,
    /// npm 6 and pnpm up to 10: the same banner with the package folder after the script name.
    PathBanner,
    /// yarn v1: `yarn run v1.22.22`, `$ jest`.
    Yarn,
    /// pnpm 12, or a yarn v1 script called from a yarn script: `$ jest`.
    Dollar,
}

/// One script level: what the package manager printed before the output of its command.
struct Script<'a> {
    kind: ScriptKind,
    package: &'a str,
    name: &'a str, // empty for `$` headers, which do not name the script
    command: &'a str,
}

impl Script<'_> {
    /// The line printed before the summary. The package is named once while it stays the same.
    fn label(&self, package_above: &str) -> String {
        let command = mask(self.command);
        let text = match (self.kind, self.package) {
            (ScriptKind::Yarn | ScriptKind::Dollar, _) => format!("$ {command}"),
            (_, package) if package == package_above => format!("> {}: {command}", self.name),
            (_, package) => format!("> {package} {}: {command}", self.name),
        };
        clip(&text, LINE_CLIP)
    }
}

fn banner_re() -> &'static Regex {
    static BANNER: OnceLock<Regex> = OnceLock::new();
    BANNER.get_or_init(|| {
        Regex::new(r"^> (?:(\S+@\S+) ([\w:./@-]+)(?: ((?:[A-Za-z]:[\\/]|/).*))?|([\w:][\w:.-]*))$")
            .expect("script banner")
    })
}

/// The script header at `lines[at]` and the index of the line after it. Only the exact layout
/// counts, so a command of several lines (several `> ` lines) is not a header.
fn script_header<'a>(lines: &[&'a str], at: usize) -> Option<(Script<'a>, usize)> {
    static YARN: OnceLock<Regex> = OnceLock::new();
    let yarn =
        YARN.get_or_init(|| Regex::new(r"^yarn run v1\.\d+\.\d+$").expect("yarn run header"));
    let get = |i: usize| lines.get(i).copied();
    let first = get(at)?;
    let dollar = |i: usize, kind| {
        let command = get(i)?.strip_prefix("$ ")?;
        (!command.trim().is_empty()).then_some((
            Script {
                kind,
                package: "",
                name: "",
                command,
            },
            i + 1,
        ))
    };
    if yarn.is_match(first) {
        return dollar(at + 1, ScriptKind::Yarn);
    }
    if first.starts_with("$ ") {
        return dollar(at, ScriptKind::Dollar);
    }
    if !first.is_empty() || !get(at + 3)?.is_empty() {
        return None;
    }
    let found = banner_re().captures(get(at + 1)?)?;
    let command = get(at + 2)?.strip_prefix("> ")?;
    let text = |i: usize| found.get(i).map_or("", |m| m.as_str());
    let script = Script {
        kind: if found.get(3).is_some() {
            ScriptKind::PathBanner
        } else {
            ScriptKind::Banner
        },
        package: text(1),
        name: if text(2).is_empty() { text(4) } else { text(2) },
        command,
    };
    Some((script, at + 4))
}

/// `(manager, script)` when a script's command does nothing but run one other script. A
/// chain, a pipe, or any option before `--` (a workspace or filter option, for instance) is not
/// one, so scripts that run one after another are never taken for nested ones.
fn calls_script(command: &str) -> Option<(&str, &str)> {
    static CALL: OnceLock<Regex> = OnceLock::new();
    let found = CALL
        .get_or_init(|| {
            Regex::new(
                r#"^(npm|pnpm|yarn) (?:run(?:-script)? ([\w@][\w:./@-]*)|(test|start))(?: -- [^;&|<>`$()%^"'\\]*)?$"#,
            )
            .expect("script call")
        })
        .captures(command.trim())?;
    let script = found.get(2).or_else(|| found.get(3))?;
    Some((found.get(1)?.as_str(), script.as_str()))
}

/// Whether `lines` holds lines that only a package manager prints around a script.
fn has_wrapper_lines(lines: &[&str]) -> bool {
    static WRAPPER: OnceLock<Regex> = OnceLock::new();
    let wrapper = WRAPPER.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:> \S+@\S+ [\w:./@-]+(?: .*)?$|yarn run v\d|npm (?:ERR!|error)(?: |$)",
            r"|\s*\[?ELIFECYCLE\]?\s|error Command failed with exit code \d",
            r"|info Visit https://yarnpkg\.com/)",
        ))
        .expect("wrapper line")
    });
    lines.iter().any(|l| wrapper.is_match(l))
        || lines
            .windows(2)
            .any(|w| w[1].starts_with("> ") && banner_re().is_match(w[0]))
}

/// Whether a wrapped tool's output holds another script, a package manager's warning or a
/// workspace prefix (`packages/a test$ jest`).
fn has_foreign_lines(lines: &[&str]) -> bool {
    static FOREIGN: OnceLock<Regex> = OnceLock::new();
    let foreign = FOREIGN.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:\$ \S|Done in [\d.]+m?s\.?$|npm (?:warn|WARN|notice)(?: |$)|warning ",
            r"|\s*(?:\[WARN\]|WARN)\s|.*ERR_PNPM_|Scope: \d|\S+ [\w:.-]+\$ \S)",
        ))
        .expect("foreign line")
    });
    has_wrapper_lines(lines) || lines.iter().any(|l| foreign.is_match(l))
}

/// The scripts a package manager wrapped around the log, outermost first, and the lines between
/// their headers and their trailers. No script means the log is not wrapped; `None` means the
/// wrapper is doubtful, so no summary may be used. Each script must be called by the one
/// before it, and must end with exactly the trailer its manager prints for this exit code.
fn unwrap_scripts<'a>(
    lines: &[&'a str],
    code: i32,
) -> Option<(Vec<Script<'a>>, std::ops::Range<usize>)> {
    let mut scripts: Vec<Script> = Vec::new();
    let mut start = 0;
    while let Some((script, next)) = script_header(lines, start) {
        // A pre or post script belongs to a run of several scripts.
        if scripts.len() == MAX_SCRIPTS
            || script.name.starts_with("pre")
            || script.name.starts_with("post")
        {
            return None;
        }
        if let Some(parent) = scripts.last() {
            let (manager, called) = calls_script(parent.command)?;
            let named = matches!(script.kind, ScriptKind::Banner | ScriptKind::PathBanner);
            let fits = match manager {
                "npm" => named,
                "pnpm" => matches!(script.kind, ScriptKind::PathBanner | ScriptKind::Dollar),
                _ => matches!(script.kind, ScriptKind::Yarn | ScriptKind::Dollar),
            };
            if !fits || (named && script.name != called) {
                return None;
            }
        }
        scripts.push(script);
        start = next;
    }
    let Some(innermost) = scripts.last() else {
        return Some((scripts, 0..lines.len()));
    };
    // The innermost command must be the tool itself; codes from 124 up mean a timeout, a
    // signal or a crash, which a list of failed tests would not explain.
    if calls_script(innermost.command).is_some() || !(0..124).contains(&code) {
        return None;
    }
    let mut end = lines.len();
    let mut parent = None;
    for script in &scripts {
        while end > start && lines[end - 1].trim().is_empty() {
            end -= 1;
        }
        end = script_trailer(&lines[start..end], script, parent, code)? + start;
        parent = Some(script.command);
    }
    let body = &lines[start..end];
    // A tool that printed nothing may not have run, so it stays generic.
    if body.iter().all(|l| l.trim().is_empty()) || has_foreign_lines(body) {
        return None;
    }
    Some((scripts, start..end))
}

/// How many of `lines` are left once the trailer of `script` is taken off the end; `None` when
/// the trailer is missing, unknown or reports another exit code. `parent` is the command of the
/// script that called this one.
fn script_trailer(
    lines: &[&str],
    script: &Script,
    parent: Option<&str>,
    code: i32,
) -> Option<usize> {
    static DONE: OnceLock<Regex> = OnceLock::new();
    static PNPM: OnceLock<Regex> = OnceLock::new();
    let end = lines.len();
    let last = lines.last().copied().unwrap_or_default();
    let yarn_failed = || {
        let error = format!("error Command failed with exit code {code}.");
        let info =
            "info Visit https://yarnpkg.com/en/docs/cli/run for documentation about this command.";
        lines.ends_with(&[error.as_str(), info]).then(|| end - 2)
    };
    let pnpm_failed = || {
        let found = PNPM
            .get_or_init(|| {
                Regex::new(concat!(
                    r"^\s*(?:\[ELIFECYCLE\]|ELIFECYCLE)\s+(?:Command failed with exit code (\d+)\.",
                    r"|Test failed\. See above for more details\.)$",
                ))
                .expect("pnpm trailer")
            })
            .captures(last)?;
        match found.get(1) {
            Some(n) => n.as_str().parse() == Ok(code),
            None => script.name.is_empty() || script.name == "test",
        }
        .then(|| end - 1)
    };
    match (script.kind, code) {
        (ScriptKind::Banner, _) => Some(end),
        (ScriptKind::Yarn, 0) => DONE
            .get_or_init(|| Regex::new(r"^Done in \d+(?:\.\d+)?s\.$").expect("yarn done"))
            .is_match(last)
            .then(|| end - 1),
        (_, 0) => Some(end),
        (ScriptKind::Yarn, _) => yarn_failed(),
        (ScriptKind::Dollar, _) => match parent.and_then(calls_script) {
            Some(("yarn", _)) => yarn_failed(),
            _ => pnpm_failed(),
        },
        (ScriptKind::PathBanner, _) => {
            if script.name == "test" && last == "npm ERR! Test failed.  See above for more details."
            {
                return Some(end - 1);
            }
            let id = format!("{} {}", script.package, script.name);
            let npm6 = [
                "npm ERR! code ELIFECYCLE",
                &format!("npm ERR! errno {code}"),
                &format!("npm ERR! {id}: `{}`", script.command),
                &format!("npm ERR! Exit status {code}"),
                "npm ERR!",
                &format!("npm ERR! Failed at the {id} script."),
                "npm ERR! This is probably not a problem with npm. There is likely additional logging output above.",
                "",
                "npm ERR! A complete log of this run can be found in:",
            ];
            let at = end.checked_sub(npm6.len() + 1);
            at.filter(|&at| {
                last.starts_with("npm ERR!     ")
                    && npm6
                        .iter()
                        .zip(&lines[at..])
                        .all(|(w, l)| *w == l.trim_end())
            })
            .or_else(pnpm_failed)
        }
    }
}

/// A wrapped pytest log must be exactly one session from its banner to its totals, without a
/// warnings section or any other line.
fn pytest_framed(lines: &[&str]) -> bool {
    static TOTALS: OnceLock<Regex> = OnceLock::new();
    let totals = TOTALS.get_or_init(|| {
        Regex::new(r"^=+ .* in [\d.]+s(?: \([\d:]+\))? =+$").expect("framed pytest totals")
    });
    let body: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| !l.trim().is_empty())
        .collect();
    let [first, inner @ .., last] = body.as_slice() else {
        return false;
    };
    let head = inner.iter().take_while(|l| !l.starts_with("=="));
    let listed = inner
        .iter()
        .skip_while(|l| !l.contains(" short test summary info "))
        .skip(1);
    first.contains(" test session starts ")
        && totals.is_match(last)
        && head.into_iter().all(|l| pytest_noise(l))
        && listed
            .into_iter()
            .all(|l| l.starts_with("FAILED ") || l.starts_with("ERROR "))
        && !inner.iter().any(|l| l.contains(" warnings summary "))
}

/// A wrapped `cargo test` log may hold only cargo's and libtest's own lines outside the
/// `---- name stdout ----` blocks (no compiler warnings, no other command).
fn cargo_framed(lines: &[&str]) -> bool {
    let (mut block, mut names) = (false, false);
    lines.iter().all(|line| {
        if line.starts_with("---- ") && line.ends_with(" stdout ----") {
            (block, names) = (true, false);
        } else if *line == "failures:" {
            (block, names) = (false, true);
        } else if line.starts_with("test result: ") {
            (block, names) = (false, false);
        } else if !block {
            return libtest_noise(line)
                || (names && line.starts_with("    "))
                || (line.starts_with("test ") && line.ends_with(" ... FAILED"))
                || line.starts_with("error: test failed, to rerun pass ");
        }
        true
    })
}

/// `text` with tokens of well-known formats hidden.
fn mask_tokens(text: &str) -> std::borrow::Cow<'_, str> {
    static TOKENS: OnceLock<Regex> = OnceLock::new();
    let tokens = TOKENS.get_or_init(|| {
        Regex::new(concat!(
            r"(gh[pousr]_)[A-Za-z0-9]{16,}|(github_pat_|glpat-)[\w-]{10,}",
            r"|\b(?:(sk_(?:live|test)_)\w{8,}|(sk[_-])[\w-]{16,}|(AKIA|ASIA)[A-Z0-9]{12,}",
            r"|(xox[a-z]-)[\w-]{8,}|(npm_)[A-Za-z0-9]{20,}|(eyJ)[\w-]{8,}\.[\w.-]+)",
            r"|(?m:(-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----)",
            r".*?(?:-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----|$))",
        ))
        .expect("token formats")
    });
    tokens.replace_all(text, |found: &Captures| {
        let kept = found.iter().skip(1).flatten().next();
        let kept = kept.map_or("", |m| m.as_str());
        // `sk-` and `sk_` also start ordinary names; keys have digits in them.
        if matches!(kept, "sk-" | "sk_") && !found[0].contains(|c: char| c.is_ascii_digit()) {
            found[0].to_owned()
        } else {
            format!("{kept}***")
        }
    })
}

/// Whether `text` opens a private key block that it does not close.
fn opens_private_key(text: &str) -> bool {
    text.rfind("-----BEGIN ")
        .is_some_and(|at| text[at..].contains("PRIVATE KEY") && !text[at..].contains("-----END "))
}

/// Step output (`0.123 text`) with credentials hidden, also in private key blocks of several
/// lines; `None` when such a block holds anything else or never ends.
fn mask_output(lines: &[&str]) -> Option<Vec<String>> {
    static BODY: OnceLock<Regex> = OnceLock::new();
    let body = BODY.get_or_init(|| {
        Regex::new(r"^(?:[A-Za-z0-9+/=]*|(?:Proc-Type|DEK-Info|Version|Comment): .*)$")
            .expect("private key line")
    });
    let mut open = false;
    let mut out = Vec::new();
    for line in lines {
        let text = line.split_once(' ').map_or("", |(_, text)| text);
        if !open {
            open = opens_private_key(text);
            out.push(mask(text));
        } else if text.contains("-----END ") {
            open = false;
            out.push("***".to_owned());
        } else if body.is_match(text.trim()) && !hit(text) {
            out.push("***".to_owned());
        } else {
            return None;
        }
    }
    (!open).then_some(out)
}

/// A value in double, escaped double or single quotes; a missing closing quote means the rest.
const QUOTED: &str = r#"\\".*?(?:\\"|$)|"(?:\\.|[^"\\])*(?:"|\\?$)|'[^']*(?:'|$)"#;

fn quoted_re() -> &'static Regex {
    static VALUE: OnceLock<Regex> = OnceLock::new();
    VALUE.get_or_init(|| Regex::new(&format!("^(?:{QUOTED})")).expect("quoted value"))
}

/// A quoted or bare value, with quoted parts inside it (`ab"c d"e`). It never starts with a
/// character that ends a word or makes another operator (`==`, `=>`).
fn value_re() -> &'static Regex {
    static VALUE: OnceLock<Regex> = OnceLock::new();
    VALUE.get_or_init(|| {
        let first = r#"(?:\\[^"'\s]|[^\s"'`\\=>&|;<,)\]}])"#;
        let rest = r#"(?:\\[^"']|[^\s"'`\\])*"#;
        let part = r#"[^\s"',;:)\]}&|<>\\]"#;
        Regex::new(&format!(
            r#"^(?:{QUOTED}|{first}{rest}(?:(?:"{part}[^"]*"|'{part}[^']*'|\\?["']{part}){rest})*)"#
        ))
        .expect("value")
    })
}

/// Whether a variable, option or header called `name` holds a credential. The word may be a
/// part of the name (`apiKey`, `PGPASSWORD`) but not of an ordinary word (`author`, `monkey`).
fn secret_name(name: &str) -> bool {
    static CAMEL: OnceLock<Regex> = OnceLock::new();
    static ORDINARY: OnceLock<Regex> = OnceLock::new();
    let name = CAMEL
        .get_or_init(|| Regex::new("([a-z0-9])([A-Z])").expect("camel case"))
        .replace_all(name, "${1} ${2}")
        .replace(['_', '-', '.'], " ")
        .to_lowercase();
    let name = ORDINARY
        .get_or_init(|| {
            Regex::new(concat!(
                r"monkey|donkey|turkey|hockey|jockey|whiskey",
                r"|key(?:board|word|frame|note|stone|stroke|press|pad\b)",
                r"|tokeni[sz]\w*|secretar\w*|author(?:s|ed|ing|ship|ity|ities)?\b",
            ))
            .expect("ordinary words")
        })
        .replace_all(&name, "");
    [
        "key",
        "token",
        "secret",
        "password",
        "passwd",
        "passphrase",
        "credential",
        "auth",
    ]
    .iter()
    .any(|word| name.contains(word))
}

/// `text` with the value after each match of `name` hidden, for the matches that `len` accepts:
/// it gets the match, the text before it and the text after it, and returns the value's length.
fn mask_after(
    text: &str,
    name: &Regex,
    len: impl Fn(&Captures, &str, &str) -> Option<usize>,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(found) = name.captures_at(text, at) {
        let (start, end) = found.get(0).map_or((at, at), |m| (m.start(), m.end()));
        out.push_str(&text[at..end]);
        at = end;
        let value = len(&found, &text[..start], &text[end..])
            .map(|n| &text[end..end + n])
            .filter(|v| v.contains(|c: char| !matches!(c, '"' | '\'' | '\\' | ' ' | '\t')));
        if let Some(value) = value {
            out.push_str("***");
            at += value.len();
        }
    }
    out.push_str(&text[at..]);
    out
}

/// `text` with credentials hidden: logins in URLs, tokens of well-known formats, authorization
/// headers of any scheme, and the values of variables and options whose name says so.
fn mask(text: &str) -> String {
    static USER: OnceLock<Regex> = OnceLock::new();
    static AUTHORIZATION: OnceLock<Regex> = OnceLock::new();
    static SCHEME: OnceLock<Regex> = OnceLock::new();
    static HEADER: OnceLock<Regex> = OnceLock::new();
    static HEADER_VALUE: OnceLock<Regex> = OnceLock::new();
    static ASSIGN: OnceLock<Regex> = OnceLock::new();
    static COLON: OnceLock<Regex> = OnceLock::new();
    static OPTION: OnceLock<Regex> = OnceLock::new();
    let user = USER.get_or_init(|| Regex::new(r"(\w://)[^\s/]+@").expect("url user"));
    let authorization = AUTHORIZATION.get_or_init(|| {
        Regex::new(r#"(?i)[\w-]*authorization(\\?["'])?\s*(:|=>?)\s*"#).expect("authorization")
    });
    // Without quotes: `scheme credentials`, or all that follows a scheme with parameters.
    let scheme = SCHEME.get_or_init(|| {
        Regex::new(concat!(
            r"^(?i:(?:digest|aws4-hmac-sha256|hawk|oauth|signature)\s.*",
            r#"|[a-z][\w-]*\s+[\w-]+=["\w].*|[a-z][\w-]*\s+[^\s"']+|[^\s"']+)"#,
        ))
        .expect("authorization scheme")
    });
    let header = HEADER.get_or_init(|| {
        Regex::new(r#"(?:-H|--header)[\s=]*\\?["']([\w-]+)\s*:\s*"#).expect("header option")
    });
    let header_value =
        HEADER_VALUE.get_or_init(|| Regex::new(r#"^[^"'\\]+"#).expect("header value"));
    let assign = ASSIGN.get_or_init(|| {
        Regex::new(r#"([A-Za-z_][\w.-]*)(?:\\?["'])?(?:\s+[:+?]?=\s+|[:+?]?=)"#).expect("assign")
    });
    let colon = COLON.get_or_init(|| {
        Regex::new(r#"(\\?["'])?([A-Za-z_][\w.-]*)(\\?["'])?\s*:\s*"#).expect("colon")
    });
    let option = OPTION.get_or_init(|| {
        Regex::new(r#"--?([A-Za-z](?:[\w.-]*\w)?)(?:\s+|\\?["']\s*,\s*)"#).expect("option")
    });
    let value = |rest: &str| value_re().find(rest).map(|m| m.end());
    let quoted = |rest: &str| quoted_re().find(rest).map(|m| m.end());

    let text = user.replace_all(text, "${1}***@");
    let text = mask_tokens(&text);
    let text = mask_after(&text, authorization, |found, before, rest| {
        if let Some(len) = quoted(rest) {
            return Some(len);
        }
        if found.get(1).is_some() {
            return value(rest); // `"authorization": value`
        }
        // A quoted header (`-H 'Authorization: token x'`) ends at its closing quote.
        let close = ["\\\"", "\"", "'"].iter().find(|q| before.ends_with(**q));
        if let Some(close) = close {
            return Some(rest.find(close).unwrap_or(rest.len()));
        }
        // `AUTHORIZATION=x jest` is a variable, `authorization=Bearer x` is not.
        let word = rest.split_whitespace().next()?.to_ascii_lowercase();
        let known = ["bearer", "basic", "token", "digest", "negotiate", "ntlm"];
        if &found[2] == ":" || known.contains(&word.as_str()) {
            scheme.find(rest).map(|m| m.end())
        } else {
            value(rest)
        }
    });
    let text = mask_after(&text, header, |found, _, rest| {
        secret_name(&found[1]).then(|| header_value.find(rest).map(|m| m.end()))?
    });
    let text = mask_after(&text, assign, |found, _, rest| {
        secret_name(&found[1]).then(|| value(rest))?
    });
    // After a colon only a quoted value counts, and not after a plain word as in
    // `unexpected token: 'x'`.
    let text = mask_after(&text, colon, |found, _, rest| {
        let name = &found[2];
        let word = name.trim_end_matches('s').to_ascii_lowercase();
        let plain = match word.as_str() {
            "key" => true,
            "token" | "auth" => found.get(1).is_none() || found.get(3).is_none(),
            _ => false,
        };
        (!plain && secret_name(name)).then(|| quoted(rest))?
    });
    mask_after(&text, option, |found, before, rest| {
        // Words after an option that a message names (`--token is required`) or that has no
        // value (`--no-auth jest`).
        const PROSE: [&str; 24] = [
            "is", "are", "was", "to", "or", "and", "for", "with", "must", "not", "has", "may",
            "can", "cannot", "needs", "requires", "required", "missing", "option", "flag", "in",
            "from", "if", "when",
        ];
        let word = rest.split_whitespace().next().unwrap_or_default();
        let starts = before
            .chars()
            .next_back()
            .is_none_or(|c| c.is_whitespace() || "\"'`([=,".contains(c));
        (starts
            && !found[1].starts_with("no-")
            && !word.starts_with('-')
            && !PROSE.contains(&word)
            && secret_name(&found[1]))
        .then(|| value(rest))?
    })
}

/// Whether the path of a URL in `text` may hold a token, as with some private registries. The
/// public hosts have none; elsewhere, words, versions and dates are fine.
fn path_token(text: &str) -> bool {
    static URL: OnceLock<Regex> = OnceLock::new();
    static GUID: OnceLock<Regex> = OnceLock::new();
    const PUBLIC: [&str; 7] = [
        "registry.npmjs.org",
        "registry.yarnpkg.com",
        "www.npmjs.com",
        "npmjs.com",
        "docs.npmjs.com",
        "github.com",
        "codeload.github.com",
    ];
    let url = URL
        .get_or_init(|| Regex::new(r#"\w://([^\s/?#"'`]+)([^\s?#"'`]*)"#).expect("url with path"));
    let guid = GUID.get_or_init(|| {
        Regex::new("(?i)[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}").expect("guid")
    });
    let random = |part: &str| {
        let (mut digits, mut uppers, mut lowers, mut switches, mut humps) = (0, 0, 0, 0, 0);
        let mut previous = None;
        for c in part.chars() {
            digits += usize::from(c.is_ascii_digit());
            uppers += usize::from(c.is_uppercase());
            lowers += usize::from(c.is_lowercase());
            if let Some(p) = previous.replace(c) {
                switches += usize::from(char::is_ascii_digit(&p) != c.is_ascii_digit());
                humps += usize::from(p.is_lowercase() && c.is_uppercase());
            }
        }
        let len = part.chars().count();
        len >= 24
            || (len >= 16 && digits > 0)
            || (len >= 8 && uppers > 0 && (lowers == 0 || digits > 0))
            || (len >= 8 && switches >= 3)
            || (len >= 12 && humps >= 3)
    };
    let mixed = |segment: &str| {
        let count = |test: fn(&char) -> bool| segment.chars().filter(test).count();
        segment.len() >= 16
            && !segment.contains('.')
            && count(char::is_ascii_digit) > 1
            && count(char::is_ascii_uppercase) > 1
            && count(char::is_ascii_lowercase) > 1
    };
    url.captures_iter(text).any(|found| {
        let host = found[1].rsplit('@').next().unwrap_or_default();
        let host = host.split(':').next().unwrap_or_default();
        if PUBLIC.contains(&host) {
            return false;
        }
        // Scoped packages are written `@scope%2fname`.
        let path = found[2].replace("%2f", "/").replace("%2F", "/");
        path.split('/').any(|segment| {
            guid.is_match(segment)
                || mixed(segment)
                || segment.split(|c: char| !c.is_alphanumeric()).any(random)
        })
    })
}

// ---------------------------------------------------------------------------- npm install

/// Most distinct npm warnings listed.
const MAX_WARNINGS: usize = 10;

/// `npm install` and `npm ci` (npm 7 and later). Success: the distinct warnings, the totals line
/// and the vulnerability line. Failure: every npm error line and the path of npm's own log.
/// Install script output, notices other than npm's update notice, a URL path that may hold a
/// token and any unknown line take the generic path.
fn npm_install(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static TOTAL: OnceLock<Regex> = OnceLock::new();
    static AUDIT: OnceLock<Regex> = OnceLock::new();
    static ADVICE: OnceLock<Regex> = OnceLock::new();
    static TROUBLE: OnceLock<Regex> = OnceLock::new();
    static QUERY: OnceLock<Regex> = OnceLock::new();
    let total = TOTAL.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:up to date|(?:added|removed|changed) \d+ packages?",
            r"(?:, (?:and )?(?:removed|changed) \d+ packages?)*)",
            r"(?:, (?:and )?audited \d+ packages?)? in \d+(?:\.\d+)?(?:ms|s|m|h)$",
        ))
        .expect("npm totals")
    });
    let audit = AUDIT.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:found 0 vulnerabilities",
            r"|\d+ (?:low|moderate|high|critical) severity vulnerabilit(?:y|ies)",
            r"|\d+ vulnerabilities \(\d+ \w+(?:, \d+ \w+)*\))$",
        ))
        .expect("npm audit")
    });
    // npm's funding note, audit advice and update notice: nothing that went wrong.
    let advice = ADVICE.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:\d+ packages? (?:is|are) looking for funding|  run `npm fund` for details",
            r"|To address (?:all issues(?: possible)?|issues that do not require attention)",
            r"(?: \(including breaking changes\))?, run:|  npm audit fix(?: --force)?",
            r"|Some issues need review, and may require choosing|a different dependency\.",
            r"|Run `npm audit` for details\.|npm notice",
            r"|npm notice New (?:major|minor|patch) version of npm available! \S+ -> \S+",
            r"|npm notice Changelog: https://github\.com/npm/cli/releases/tag/v[\d.]+",
            r"|npm notice To update run: npm install -g npm@[\d.]+)$",
        ))
        .expect("npm advice")
    });
    let trouble = TROUBLE.get_or_init(|| {
        Regex::new(r"(?i:error|fail|exception|denied|corrupt)|\bE[A-Z]{4,}\b").expect("npm trouble")
    });
    // Registry URLs can carry a token as a query value.
    let query =
        QUERY.get_or_init(|| Regex::new(r#"(\w://[^\s?"'`]+)\?[^\s"'`]*"#).expect("url query"));
    let after = |line: &str, levels: [&str; 2]| -> Option<String> {
        let line = line.strip_prefix("npm ")?;
        let rest = levels.iter().find_map(|level| line.strip_prefix(level))?;
        (rest.is_empty() || rest.starts_with(' '))
            .then(|| query.replace_all(&mask(rest), "${1}?***").into_owned())
    };
    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut last: HashSet<String> = HashSet::new(); // warnings the generic output always shows
    let mut totals: Vec<String> = Vec::new();
    let mut audits: Vec<String> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if line.chars().any(|c| c.is_control() && c != '\t') || opens_private_key(line) {
            return None;
        }
        let text = line.trim_end();
        if text.is_empty() || advice.is_match(text) {
            continue;
        }
        if let Some(rest) = after(text, ["error", "ERR!"]) {
            if path_token(&rest) {
                return None;
            }
            if !rest.is_empty() {
                errors.push(rest);
            }
        } else if let Some(rest) = after(text, ["warn", "WARN"]) {
            // A deprecation text comes from the package; others may name the registry.
            if !rest.starts_with(" deprecated ") && path_token(&rest) {
                return None;
            }
            if in_tail(lines, at) {
                last.insert(rest.clone());
            }
            if !rest.is_empty() && seen.insert(rest.clone()) {
                warnings.push(rest);
            }
        } else if total.is_match(text) {
            totals.push(text.to_owned());
        } else if audit.is_match(text) {
            audits.push(text.to_owned());
        } else {
            return None;
        }
    }
    // Deprecations come last, so they are the first to be counted instead of listed.
    warnings.sort_by_key(|w| w.starts_with(" deprecated "));
    let hidden = warnings.split_off(warnings.len().min(MAX_WARNINGS));
    if hidden
        .iter()
        .any(|w| trouble.is_match(w) || hit(w) || last.contains(w))
    {
        return None;
    }
    let mut rows: Vec<String> = warnings
        .iter()
        .map(|w| clip(&format!("npm warn{w}"), LINE_CLIP))
        .collect();
    if !hidden.is_empty() {
        rows.push(format!("… {} more npm warnings in the log", hidden.len()));
    }
    let Some(log) = errors.pop() else {
        if code != 0 || totals.len() != 1 || audits.len() > 1 {
            return None;
        }
        rows.append(&mut totals);
        rows.append(&mut audits);
        let out = rows.join("\n") + "\n";
        return (out.chars().count() <= limit).then_some(out);
    };
    // One failed npm command: its `code` line first, the path of its log last. `command` lines
    // mean a script or git failed, whose own output npm repeats in its error lines.
    if code == 0
        || !totals.is_empty()
        || !audits.is_empty()
        || !errors.first()?.starts_with(" code ")
        || errors.iter().filter(|e| e.starts_with(" code ")).count() != 1
        || !log.starts_with(" A complete log of this run can be found in: ")
        || errors
            .iter()
            .any(|e| e.starts_with(" command ") || e.starts_with(" Lifecycle script "))
    {
        return None;
    }
    rows.push(log.trim().to_owned());
    if rows.iter().map(|r| r.chars().count() + 1).sum::<usize>() * 2 > limit {
        return None;
    }
    let errors = errors
        .iter()
        .enumerate()
        .map(|(n, e)| format!("{}{e}", if n == 0 { "npm error" } else { " " }))
        .collect();
    Some(assemble(errors, &rows, limit, "npm error lines"))
}

// ---------------------------------------------------------------------------- docker build

#[derive(Clone, Copy, PartialEq)]
enum DockerState<'a> {
    Open,
    Done,
    Cached,
    Canceled,
    Failed(&'a str),
}

/// One BuildKit step (`#5 …`), collected from all its blocks.
struct DockerStep<'a> {
    id: usize,
    title: &'a str,
    /// A Dockerfile instruction (`[stage 2/4] RUN …`), not BuildKit's own work.
    own: bool,
    output: Vec<&'a str>,
    /// Some of `output` is in the last lines of the log, so the generic output shows it.
    late: bool,
    state: DockerState<'a>,
}

/// `docker build --progress=plain` with BuildKit: blocks of `#N …` lines, grouped by step
/// number because parallel stages mix them. Every line must be known. Step output that is left
/// out must hold nothing that could be a warning or a failure, and nothing from the last lines
/// of the log, which the generic output shows whatever they say; the failing step's output is
/// listed in full, and the generic path decides when it does not fit the budget.
fn docker(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static START: OnceLock<Regex> = OnceLock::new();
    static OWN: OnceLock<Regex> = OnceLock::new();
    static TITLE: OnceLock<Regex> = OnceLock::new();
    static STATUS: OnceLock<Regex> = OnceLock::new();
    static DONE: OnceLock<Regex> = OnceLock::new();
    static OUTPUT: OnceLock<Regex> = OnceLock::new();
    let start = START.get_or_init(|| {
        Regex::new(r#"^#0 building with "[^"]+" instance using [\w-]+ driver$"#)
            .expect("docker start")
    });
    let own_re = OWN.get_or_init(|| {
        Regex::new(r"^\[(?:[^\s\]]+ ){0,2}\d+/\d+\] [A-Z]+ ").expect("docker instruction")
    });
    let title_re = TITLE.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:\[internal\] load (?:build definition from|metadata for) \S+",
            r"|\[internal\] load (?:\.dockerignore|build context)",
            r"|\[auth\] \S+ token for \S+",
            r"|resolve image config for docker-image://\S+|docker-image://\S+",
            r"|exporting to (?:image|docker image format|oci image format)|importing to docker)$",
        ))
        .expect("docker title")
    });
    // Group 1 names the result of the build.
    let status = STATUS.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:transferring (?:dockerfile|context): [\d.]+[kMG]?B|resolve \S+",
            r"|sha256:[0-9a-f]{64} [\d.]+[kMG]?B / [\d.]+[kMG]?B",
            r"|extracting sha256:[0-9a-f]{64}|exporting layers|sending tarball|unpacking to \S+",
            r"|exporting (?:attestation )?manifest sha256:[0-9a-f]{64}",
            r"|(naming to \S+|(?:writing image|exporting manifest list|exporting config) sha256:[0-9a-f]{64}))",
            r"(?: \d+\.\d+s)?(?: done)?$",
        ))
        .expect("docker status")
    });
    let done = DONE.get_or_init(|| Regex::new(r"^DONE \d+\.\d+s$").expect("docker done"));
    let output = OUTPUT.get_or_init(|| Regex::new(r"^\d+\.\d+(?: .*)?$").expect("docker output"));
    let first = lines.iter().position(|l| !l.trim().is_empty())?;
    if !start.is_match(lines[first])
        || lines
            .iter()
            .any(|l| l.chars().any(|c| c.is_control() && c != '\t'))
    {
        return None;
    }
    let mut steps: Vec<DockerStep> = Vec::new();
    let mut known: HashMap<usize, usize> = HashMap::new(); // step number to index in `steps`
    let mut warned: Vec<&str> = Vec::new(); // `#N WARN: …`
    let mut results: Vec<&str> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new(); // what `results` holds
    let mut current: Option<usize> = None; // index into `steps` while inside a block
    let mut index = first + 1;
    while let Some(&line) = lines.get(index) {
        if line.trim().is_empty() {
            current = None;
            index += 1;
            continue;
        }
        let Some((id, rest)) = line
            .strip_prefix('#')
            .and_then(|l| l.split_once(' '))
            .and_then(|(id, rest)| Some((id.parse::<usize>().ok()?, rest.trim_end())))
        else {
            break; // the footer
        };
        index += 1;
        let Some(at) = current else {
            // The first line of a block names the step. A step that was paused, or that gets
            // more status lines after `DONE`, is named again.
            let at = *known.entry(id).or_insert(steps.len());
            if at == steps.len() {
                let own = own_re.is_match(rest);
                if id == 0 || !(own || title_re.is_match(rest)) {
                    return None;
                }
                steps.push(DockerStep {
                    id,
                    title: rest,
                    own,
                    output: Vec::new(),
                    late: false,
                    state: DockerState::Open,
                });
            } else if steps[at].title != rest
                || matches!(
                    steps[at].state,
                    DockerState::Canceled | DockerState::Failed(_)
                )
            {
                return None;
            }
            steps[at].state = DockerState::Open;
            current = Some(at);
            continue;
        };
        let step = &mut steps[at];
        if step.id != id || step.state != DockerState::Open {
            return None;
        }
        if rest == "..." {
            // Paused: only a blank line may follow.
            if lines.get(index).is_some_and(|l| !l.trim().is_empty()) {
                return None;
            }
        } else if done.is_match(rest) {
            step.state = DockerState::Done;
        } else if rest == "CACHED" {
            step.state = DockerState::Cached;
        } else if rest == "CANCELED" {
            step.state = DockerState::Canceled;
        } else if let Some(message) = rest.strip_prefix("ERROR: ") {
            step.state = DockerState::Failed(message);
        } else if let Some(message) = rest.strip_prefix("WARN: ") {
            warned.push(message);
        } else if step.own && output.is_match(rest) {
            step.output.push(rest);
            // `index` is already the next line.
            step.late |= rest.contains(' ') && in_tail(lines, index - 1);
        } else {
            let found = status.captures(rest)?;
            if let Some(result) = found.get(1).map(|m| m.as_str()) {
                if step.own {
                    return None;
                }
                if seen.insert(result) {
                    results.push(result);
                }
            }
        }
    }
    // A bake or compose build names its definition step differently.
    let definitions = steps
        .iter()
        .filter(|s| s.title.starts_with("[internal] load build definition"));
    if definitions.count() != 1 || steps.iter().any(|s| s.state == DockerState::Open) {
        return None;
    }
    let footer = docker_footer(&lines[index..])?;
    // A `WARN:` line must be repeated in the list of warnings, which is printed in full.
    let listed: HashSet<&str> = footer
        .warnings
        .iter()
        .filter_map(|l| l.strip_prefix(" - "))
        .collect();
    if !warned.iter().all(|w| listed.contains(w)) {
        return None;
    }
    let total = steps.iter().filter(|s| s.own).count();
    let plural = if total == 1 { "step" } else { "steps" };
    let count = |state| steps.iter().filter(|s| s.own && s.state == state).count();
    let canceled = steps
        .iter()
        .filter(|s| s.state == DockerState::Canceled)
        .count();
    let troubled = |id: Option<usize>| {
        steps
            .iter()
            .filter(|s| Some(s.id) != id)
            .any(|s| s.late || s.output.iter().any(|l| output_trouble(l) || hit(l)))
    };
    let failed: Vec<(&DockerStep, &str)> = steps
        .iter()
        .filter_map(|s| match s.state {
            DockerState::Failed(message) => Some((s, message)),
            _ => None,
        })
        .collect();
    let mut out = String::new();
    match failed.as_slice() {
        [] => {
            let digest = [
                "writing image ",
                "exporting manifest list ",
                "exporting config ",
            ]
            .iter()
            .find_map(|kind| results.iter().find(|r| r.starts_with(kind)))?;
            if code != 0 || total == 0 || canceled > 0 || footer.recap.is_some() || troubled(None) {
                return None;
            }
            out.push_str(&format!(
                "docker build: {total} {plural}, {} cached\n",
                count(DockerState::Cached)
            ));
            for line in results.iter().filter(|r| r.starts_with("naming to ")) {
                out.push_str(&format!("{line}\n"));
            }
            // The short image id docker itself shows; the log has the full digest.
            let (kind, id) = digest.split_once("sha256:")?;
            out.push_str(&format!("{kind}sha256:{}\n", id.get(..12)?));
        }
        [(step, message)] => {
            let recap = footer.recap.as_ref()?;
            // BuildKit repeats at most the last ten output lines, so they must end this step's
            // output. When steps were cancelled, only an ordinary exit code makes the cause
            // clear. BuildKit drops output past its log limit and says so.
            if code == 0
                || !step.own
                || recap.title != step.title
                || !step.output.ends_with(&recap.output)
                || !recap.error.ends_with(message)
                || (canceled > 0 && !plain_exit(message))
                || troubled(Some(step.id))
                || step.output.iter().any(|l| l.contains("output clipped"))
            {
                return None;
            }
            out.push_str(&format!("#{} {}\n", step.id, mask(step.title)));
            for text in mask_output(&step.output)? {
                out.push_str(&format!("  {text}\n"));
            }
            out.push_str(&format!("{}\n{}\n", recap.at, mask(recap.error)));
            out.push_str(&format!("docker build: 1 of {total} {plural} failed"));
            if canceled > 0 {
                out.push_str(&format!(", {canceled} cancelled"));
            }
            out.push('\n');
        }
        _ => return None,
    }
    for line in &footer.warnings {
        out.push_str(&format!("{}\n", mask_tokens(line)));
    }
    // All or nothing: measured as JSON, so `--json` cannot cut the end off either.
    let cost = serde_json::to_string(&out).ok()?.chars().count() + 40;
    (cost <= limit).then_some(out)
}

/// `… did not complete successfully: exit code: N` with an ordinary code, not a signal or an
/// out-of-memory kill.
fn plain_exit(message: &str) -> bool {
    message
        .rsplit_once(" did not complete successfully: exit code: ")
        .and_then(|(_, code)| code.parse::<u32>().ok())
        .is_some_and(|code| (1..124).contains(&code))
}

/// Output (of a docker step or a test) that may be a warning or a failure; broader than `hit`
/// but for a few shapes, so callers check both.
fn output_trouble(line: &str) -> bool {
    static TROUBLE: OnceLock<Regex> = OnceLock::new();
    TROUBLE
        .get_or_init(|| {
            Regex::new(concat!(
                r"(?i)warn|err|fail|fatal|panic|exception|traceback|deprecat|caution|notice",
                r"|denied|refused|tim(?:ed|e)[ -]?out|deadline|unable|cannot|can't|could ?n[o']t",
                r"|not (?:found|ok)|no such|missing|invalid|unsupported|unsafe|vulnerab|abort",
                r"|kill|crash|seg(?:mentation )?fault|core dump|skip|conflict|mismatch|corrupt|leak|baseline",
                r"|regression|increases|exit(?:ed|code| code| status)|clipped",
                r#"|"(?:success|ok)":\s*false|[✖✗×✕✘❌⚠]"#,
            ))
            .expect("output trouble")
        })
        .is_match(line)
}

/// The failure report: the step, its last output lines, the Dockerfile location, the error.
struct DockerRecap<'a> {
    title: &'a str,
    output: Vec<&'a str>,
    at: &'a str,
    error: &'a str,
}

/// What BuildKit and the docker CLI print after the last step.
struct DockerFooter<'a> {
    /// The `N warnings found` line and one line per warning; empty without warnings.
    warnings: Vec<&'a str>,
    recap: Option<DockerRecap<'a>>,
}

/// Parses the lines after the last step; `None` for any unknown line.
fn docker_footer<'a>(lines: &[&'a str]) -> Option<DockerFooter<'a>> {
    const RULE: &str = "--------------------";
    static WARNINGS: OnceLock<Regex> = OnceLock::new();
    static AT: OnceLock<Regex> = OnceLock::new();
    static SOURCE: OnceLock<Regex> = OnceLock::new();
    let warnings_re = WARNINGS.get_or_init(|| {
        Regex::new(r"^ ?(\d+) warnings? found(?: \(use (?:docker )?--debug to expand\))?:$")
            .expect("docker warnings")
    });
    let at_re = AT.get_or_init(|| Regex::new(r"^\S.*:\d+$").expect("docker location"));
    let source =
        SOURCE.get_or_init(|| Regex::new(r"^ *\d+ \|(?: .*)?$").expect("docker source line"));
    let mut footer = DockerFooter {
        warnings: Vec::new(),
        recap: None,
    };
    let mut rest = lines;
    while let [line, after @ ..] = rest {
        rest = after;
        if line.trim().is_empty() || line.starts_with("View build details: docker-desktop://") {
            continue;
        }
        if let Some(found) = warnings_re.captures(line) {
            let n: usize = found[1].parse().ok()?;
            let list = rest.get(..n)?;
            if n == 0 || !footer.warnings.is_empty() || list.iter().any(|l| !l.starts_with(" - ")) {
                return None;
            }
            footer.warnings.push(line.trim());
            footer.warnings.extend(list);
            rest = &rest[n..];
            continue;
        }
        if *line != "------" || footer.recap.is_some() {
            return None;
        }
        let title = rest.first()?.strip_prefix(" > ")?.strip_suffix(':')?;
        rest = &rest[1..];
        let n = rest.iter().position(|l| *l == "------")?;
        let output = rest[..n].iter().map(|l| l.trim_end()).collect();
        rest = &rest[n + 1..];
        let at = rest.first().copied().filter(|l| at_re.is_match(l))?;
        if *rest.get(1)? != RULE {
            return None;
        }
        rest = &rest[2..];
        let n = rest.iter().position(|l| *l == RULE)?;
        if n == 0 || rest[..n].iter().any(|l| !source.is_match(l)) {
            return None;
        }
        let error = rest.get(n + 1).copied().filter(|l| {
            l.starts_with("ERROR: failed to solve: ")
                || l.starts_with("ERROR: failed to build: failed to solve: ")
        })?;
        rest = &rest[n + 2..];
        footer.recap = Some(DockerRecap {
            title,
            output,
            at,
            error,
        });
    }
    Some(footer)
}

#[cfg(test)]
mod tests {
    use super::{mask, mask_output, mask_tokens, path_token, secret_name};

    /// The text of the summary, without its kind.
    fn summarize(text: &str, code: i32, limit: usize) -> Option<String> {
        super::summarize(text, code, limit).map(|(summary, _)| summary)
    }

    const CLEAN: &str = "\
============================= test session starts =============================
platform linux -- Python 3.12.1, pytest-8.1.1, pluggy-1.4.0
rootdir: /work
collected 3 items

tests/test_api.py ...                                                    [100%]

============================== 3 passed in 0.04s ===============================
";

    #[test]
    fn clean_pytest_run_collapses_to_totals() {
        assert_eq!(
            summarize(CLEAN, 0, 4000).as_deref(),
            Some("3 passed in 0.04s\n")
        );
    }

    #[test]
    fn clean_pytest_run_with_other_lines_does_not_collapse() {
        let warned = CLEAN.replace(
            "\n====",
            "\n=== warnings summary ===\nx.py:1: DeprecationWarning: old\n====",
        );
        assert_eq!(summarize(&warned, 0, 4000), None);
        assert_eq!(summarize(&format!("{CLEAN}deploy done\n"), 0, 4000), None);
        assert_eq!(summarize(CLEAN, 1, 4000), None);
    }

    #[test]
    fn pytest_totals_above_the_short_summary_take_the_generic_path() {
        let log = "=== 1 failed in 0.04s ===
=== short test summary info ===
FAILED a.py::b
";
        assert_eq!(summarize(log, 1, 4000), None);
    }

    const VITEST_CLEAN: &str = "\n RUN  v5.1.0 /work/app\n\n\n Test Files  1 passed (1)\n      Tests  2 passed (2)\n   Start at  02:48:56\n   Duration  273ms (import 39%)\n";

    #[test]
    fn clean_vitest_run_collapses_to_totals() {
        assert_eq!(
            summarize(VITEST_CLEAN, 0, 4000).as_deref(),
            Some("Test Files  1 passed (1)\nTests  2 passed (2)\n")
        );
        // Colour codes do not hide the shape.
        let coloured = VITEST_CLEAN.replace("RUN", "\u{1b}[7m RUN \u{1b}[0m");
        assert!(summarize(&coloured, 0, 4000).is_some());
    }

    #[test]
    fn clean_vitest_run_with_other_output_does_not_collapse() {
        let printed = VITEST_CLEAN.replace("\n\n Test", "\nstdout | a.test.js\nhello\n\n Test");
        assert_eq!(summarize(&printed, 0, 4000), None);
        assert_eq!(summarize(&format!("{VITEST_CLEAN}deploy\n"), 0, 4000), None);
        assert_eq!(summarize(VITEST_CLEAN, 1, 4000), None);
    }

    #[test]
    fn paths_are_made_relative_only_inside_the_base() {
        use super::relative_to;
        use std::path::Path;
        let base = Path::new(if cfg!(windows) {
            r"C:\work\app"
        } else {
            "/work/app"
        });
        let inside = if cfg!(windows) {
            r"C:\work\app\src\a.js"
        } else {
            "/work/app/src/a.js"
        };
        assert_eq!(
            relative_to(inside, base),
            if cfg!(windows) {
                r"src\a.js"
            } else {
                "src/a.js"
            }
        );
        // go prints forward slashes on Windows too.
        if cfg!(windows) {
            assert_eq!(relative_to("c:/work/app/x/y.go:3", base), "x/y.go:3");
        }
        // A sibling that only shares the prefix, the base itself and outside paths stay as they are.
        for path in [
            "/work/application/a.js",
            "/work/app",
            "/other/a.js",
            r"C:\work\apps\a.js",
        ] {
            assert_eq!(relative_to(path, base), path);
        }
    }

    #[test]
    fn empty_tsc_and_eslint_logs_have_nothing_to_summarize() {
        assert_eq!(summarize("", 0, 4000), None);
        assert_eq!(summarize("\n", 0, 4000), None);
    }

    #[test]
    fn tsc_summary_needs_a_failing_exit_and_only_diagnostics() {
        let log = "a.ts(1,2): error TS2322: bad\n";
        assert!(summarize(log, 2, 4000).is_some());
        assert_eq!(summarize(log, 0, 4000), None);
        assert_eq!(summarize(&format!("{log}note\n"), 2, 4000), None);
        // A continuation line with nothing above it is not a tsc log.
        assert_eq!(summarize("  detail\n", 2, 4000), None);
    }

    #[test]
    fn values_of_secret_names_are_masked() {
        for (text, masked) in [
            ("API_KEY=abc jest", "API_KEY=*** jest"),
            ("apiKey=abc,x=1", "apiKey=***"),
            ("set DB_PASSWORD=a&& jest", "set DB_PASSWORD=*** jest"),
            ("PGPASSWORD='a b' psql", "PGPASSWORD=*** psql"),
            ("MY_SECRET=\"a \\\" b\" jest", "MY_SECRET=*** jest"),
            ("TOKEN=ab\"c d\"e jest", "TOKEN=*** jest"),
            ("TOKEN=\"never closed jest", "TOKEN=***"),
            (r#"sh -c \"TOKEN=a jest\""#, r#"sh -c \"TOKEN=*** jest\""#),
            (r#"{\"token\":\"a\"}"#, r#"{\"token\":***}"#),
            (
                "{\"password\": \"a\", \"user\": \"b\"}",
                "{\"password\": ***, \"user\": \"b\"}",
            ),
            ("password: 'a'", "password: ***"),
            ("GOOGLE_CREDENTIALS := a", "GOOGLE_CREDENTIALS := ***"),
            ("_auth=YWJj", "_auth=***"),
            ("_auth: \"YWJj\"", "_auth: ***"),
            (
                "//npm.example.com/:_authToken=a",
                "//npm.example.com/:_authToken=***",
            ),
            (
                "//npm.example.com/:_password = \"a\"",
                "//npm.example.com/:_password = ***",
            ),
            ("x --api-key a y", "x --api-key *** y"),
            ("x --api-key=a y", "x --api-key=*** y"),
            ("x --password \"a b\" y", "x --password *** y"),
            ("x --auth a --passwd b", "x --auth *** --passwd ***"),
            ("[\"--token\", \"a\"]", "[\"--token\", ***]"),
            ("curl -H 'X-Api-Key: a b' u", "curl -H 'X-Api-Key: ***' u"),
            (
                "curl -H \"Private-Token: a\" u",
                "curl -H \"Private-Token: ***\" u",
            ),
        ] {
            let got = mask(text);
            assert!(
                got == masked || (masked == "apiKey=***" && got.starts_with(masked)),
                "{text}: {got}"
            );
        }
        // Ordinary words, messages without a value and names that only contain such a word.
        for text in [
            "--author me monkey=1 keyboard=us keywords=a tokenizer=bpe authority=x secretary=y",
            "git commit --author \"A B <a@example.com>\"",
            "invalid token at line 3",
            "SyntaxError: Unexpected token: 'x'",
            "key: \"name\" is missing",
            "Primary key: 'id'",
            "_auth: must be base64 encoded",
            "password: required",
            "option --token is required",
            "--no-auth jest",
            "--token --verbose",
            "if (token == null || key => x)",
            "TOKEN= jest",
            "TOKEN=\"\" jest",
            "authentication failed: no login",
            "https://example.com/a/b?x=1",
            "sk-learn-contrib-project-templates",
            "task-runner sk_",
        ] {
            assert_eq!(mask(text), text);
        }
        for name in [
            "key",
            "SSH_KEY",
            "sshKey",
            "Auth",
            "X-Auth-Token",
            "authorToken",
            "keyboardSecret",
        ] {
            assert!(secret_name(name), "{name}");
        }
        for name in [
            "author",
            "AUTHORS",
            "git-author",
            "monkey",
            "keyboard",
            "keywords",
            "tokenize",
            "user",
        ] {
            assert!(!secret_name(name), "{name}");
        }
    }

    #[test]
    fn authorization_headers_and_url_logins_are_masked() {
        for (text, masked) in [
            ("Authorization: Bearer abc", "Authorization: ***"),
            ("authorization: ApiKey abc rest", "authorization: *** rest"),
            ("Authorization: abc", "Authorization: ***"),
            (
                "Authorization: Digest username=\"a\", response=\"b\"",
                "Authorization: ***",
            ),
            (
                "Authorization: AWS4-HMAC-SHA256 Credential=a/b, Signature=c",
                "Authorization: ***",
            ),
            (
                "Authorization: Custom k=\"a\", s=\"b\"",
                "Authorization: ***",
            ),
            (
                "curl -H 'Authorization: token a b' u",
                "curl -H 'Authorization: ***' u",
            ),
            (
                r#"sh -c "curl -H \"Authorization: Basic a b\" u""#,
                r#"sh -c "curl -H \"Authorization: ***\" u""#,
            ),
            (
                "{\"Authorization\": \"Bearer a\", \"b\": 1}",
                "{\"Authorization\": ***, \"b\": 1}",
            ),
            ("Proxy-Authorization: Basic abc", "Proxy-Authorization: ***"),
            (
                "http.extraheader=Authorization: basic abc",
                "http.extraheader=Authorization: ***",
            ),
            ("AUTHORIZATION=abc jest", "AUTHORIZATION=*** jest"),
            ("authorization=Bearer abc", "authorization=***"),
            (
                "git clone https://u:p@example.com/a.git",
                "git clone https://***@example.com/a.git",
            ),
            ("redis://:p@q@host:1/0", "redis://***@host:1/0"),
        ] {
            assert_eq!(mask(text), masked, "{text}");
        }
        for text in [
            "Authorization failed",
            "https://registry.npmjs.org/@types/node",
            "https://registry.npmjs.org/@types%2fnode/-/node-1.0.0.tgz",
        ] {
            assert_eq!(mask(text), text);
        }
    }

    #[test]
    fn known_token_formats_are_masked_everywhere() {
        let long = "a1B2".repeat(9);
        for prefix in [
            "ghp_",
            "gho_",
            "ghs_",
            "github_pat_",
            "glpat-",
            "sk-",
            "sk_",
            "sk_live_",
            "sk-proj-",
            "xoxb-",
            "xoxp-",
            "npm_",
        ] {
            let got = mask_tokens(&format!("a {prefix}{long}, b")).into_owned();
            assert!(
                !got.contains(&long[..8]) && got.starts_with("a ") && got.ends_with("***, b"),
                "{got}"
            );
        }
        for (text, masked) in [
            ("AKIAIOSFODNN7EXAMPLE.", "AKIA***."),
            ("(ASIAIOSFODNN7EXAMPLE)", "(ASIA***)"),
            (
                "jwt eyJhbGciOiJI.eyJzdWIiOiIx.SflKxwRJ end",
                "jwt eyJ*** end",
            ),
            (
                "-----BEGIN RSA PRIVATE KEY----- MIIE -----END RSA PRIVATE KEY----- end",
                "-----BEGIN RSA PRIVATE KEY-----*** end",
            ),
            (
                "-----BEGIN PRIVATE KEY-----MIIE",
                "-----BEGIN PRIVATE KEY-----***",
            ),
        ] {
            assert_eq!(mask_tokens(text), masked);
        }
        for text in [
            "npm_config_registry npm_lifecycle_event",
            "-----BEGIN CERTIFICATE-----",
            "sk-learn-contrib-project-templates",
            "AKIA",
            "eyJ",
            "xox-files",
        ] {
            assert_eq!(mask_tokens(text), text);
        }
        // Rows of the test tools too, also where a row is cut in the middle of a token.
        let start = "x".repeat(215);
        let log = format!("a.ts(1,2): error TS2322: {start} ghp_{long}\n");
        let summary = summarize(&log, 2, 4000).unwrap();
        assert!(
            summary.contains('x') && !summary.contains("a1B2"),
            "{summary}"
        );
        let summary = summarize(&log.replace(&start, "bad"), 2, 4000).unwrap();
        assert!(summary.contains("TS2322 bad ghp_***\n"), "{summary}");
    }

    #[test]
    fn private_keys_in_step_output_are_masked_or_refused() {
        let lines = [
            "0.1 a",
            "0.1 -----BEGIN EC PRIVATE KEY-----",
            "0.1 Proc-Type: 4,ENCRYPTED",
            "0.1",
            "0.1 MIIE+/=",
            "0.1 -----END EC PRIVATE KEY-----",
            "0.2 b",
        ];
        let masked = [
            "a",
            "-----BEGIN EC PRIVATE KEY-----***",
            "***",
            "***",
            "***",
            "***",
            "b",
        ];
        assert_eq!(mask_output(&lines).unwrap(), masked);
        assert_eq!(mask_output(&lines[..5]), None);
        assert_eq!(mask_output(&[lines[1], "0.1 not a key", lines[5]]), None);
        assert_eq!(mask_output(&[lines[1], "0.1 Error", lines[5]]), None);
        assert_eq!(mask_output(&[]).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn url_paths_that_may_hold_a_token_are_found() {
        for path in [
            "https://npm.example.com/PATHTOKEN/x",
            "https://u:p@npm.example.com:8443/a/x7Fq2Lm9ZpR4/",
            "http://npm.example.com/9b2f6f0e-52c1-4b8e-9d3a-0f6f2f6f7a11/npm",
            "see https://dl.example.com/aBcDeFgHiJkLmNoP/basic/npm/.",
            "https://npm.example.com/t/0a1b2c3d4e5f6071/x",
            "https://registry.npmjs.org.example.com/PATHTOKEN/x",
        ] {
            assert!(path_token(path), "{path}");
        }
        for path in [
            "https://npm.example.com",
            "https://npm.example.com/repository/npm-group/@types%2freact-dom/-/react-dom-18.2.1.tgz",
            "https://npm.example.com/artifactory/api/npm/npm-local/is-arrayish/-/is-arrayish-0.3.2.tgz",
            "https://npm.example.com/babel-plugin-transform-es2015-modules-commonjs",
            "https://example.com/blog/2024-01-31/MyComponent",
            "https://registry.npmjs.org/PATHTOKEN/x7Fq2Lm9ZpR4",
            "https://github.com/a/b/commit/0a1b2c3d4e5f60718293a4b5c6d7e8f901234567",
            "PATHTOKEN/x7Fq2Lm9ZpR4 without a host",
        ] {
            assert!(!path_token(path), "{path}");
        }
    }

    /// Looking every line up in a list made 150,000 different warnings take over a minute, also
    /// in a release build; this takes a few seconds in a debug build.
    #[test]
    fn many_different_lines_take_linear_time() {
        const WARNINGS: usize = 150_000;
        const FAILURES: usize = 40_000;
        let failed = "npm error code E404\nnpm error 404 Not Found\nnpm error 404\nnpm error 404 a\nnpm error 404 b\nnpm error 404 c\nnpm error 404 d\nnpm error A complete log of this run can be found in: /l\n";
        let list = |n: usize, row: &dyn Fn(usize) -> String| (0..n).map(row).collect::<String>();
        // `error-prone` is a failure word before the last lines, so length does not decide.
        let npm = list(WARNINGS, &|i| {
            let text = if i == 0 { "error-prone" } else { "old" };
            format!("npm warn deprecated pkg{i}@1.0.0: {text}\n")
        }) + failed;
        let tsc = list(FAILURES, &|i| {
            format!("src/f{i}.ts(1,2): error TS2322: bad\n")
        });
        let tests = list(FAILURES, &|i| {
            format!("--- FAIL: Test{i} (0.00s)\n    a_test.go:{i}: bad\n")
        });
        let go = format!("{tests}FAIL\nFAIL\texample.com/a\t0.1s\nFAIL\n");
        let start = std::time::Instant::now();
        let summary = summarize(&npm, 1, 4000).unwrap();
        assert!(
            summary.contains(&format!("… {} more npm warnings", WARNINGS - 10)),
            "{summary}"
        );
        assert!(
            summarize(&tsc, 2, 4000).is_some_and(|s| s.contains(&format!("in {FAILURES} files")))
        );
        assert!(
            summarize(&go, 1, 4000).is_some_and(|s| s.contains(&format!("{FAILURES} failures")))
        );
        let took = start.elapsed();
        assert!(took.as_secs() < 40, "{took:?}");
    }
}
