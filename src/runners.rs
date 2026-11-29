//! Runner-specific summaries for `bykit run`: pytest, `cargo test`, TypeScript `tsc`, ESLint
//! and Vitest, recognised from the shape of the log (never from argv). A summary is produced
//! only when the failures it could extract equal the runner's own failed count, so anything
//! unusual falls back to the generic selection in `process::run`.

use regex::Regex;
use std::sync::OnceLock;

/// Longest single failure line, in chars.
const LINE_CLIP: usize = 240;

/// Most message-chain continuation lines a single tsc diagnostic may carry.
const MAX_CONTINUATIONS: usize = 8;

/// Summary lines (no `log:`/`exit:` footer, each ending in `\n`) when `text` is a complete
/// pytest or cargo test log whose failures were all extracted; `None` means use the generic path.
/// `limit` is the char budget for the summary; failures beyond it are counted, not listed.
pub fn summarize(text: &str, code: i32, limit: usize) -> Option<String> {
    let lines: Vec<&str> = text.lines().map(|l| l.trim_end_matches('\r')).collect();
    pytest(&lines, code, limit)
        .or_else(|| cargo(&lines, code, limit))
        .or_else(|| {
            // The JS tools may colour their output; their shapes are matched on plain text.
            let plain = strip_ansi(text);
            let plain: Vec<&str> = plain.lines().map(|l| l.trim_end_matches('\r')).collect();
            tsc(&plain, code, limit)
                .or_else(|| eslint(&plain, code, limit))
                .or_else(|| vitest(&plain, code, limit))
        })
}

/// `text` without ANSI colour/cursor escapes (`ESC [ … letter`).
fn strip_ansi(text: &str) -> String {
    static ANSI: OnceLock<Regex> = OnceLock::new();
    ANSI.get_or_init(|| Regex::new("\u{1b}\\[[0-9;?]*[ -/]*[@-~]").expect("ansi"))
        .replace_all(text, "")
        .into_owned()
}

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_owned()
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
    for line in &lines[start + 1..total_at] {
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
    let failures: Vec<String> = entries
        .iter()
        .map(|(id, reason)| {
            let mut reason = reason.clone();
            if let Some(prefix) = reason.strip_suffix("...") {
                if let Some(found) = restore_reason(id, prefix, &full) {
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
    Some(assemble(failures, &[total_text], limit, "failures"))
}

/// The full `E` line for a summary entry (`FAILED path::Class::test`) whose reason was clipped,
/// taken from the one failure section whose title names exactly that test. Several candidate
/// sections (same test name in two modules) or none means no restoration.
fn restore_reason(id: &str, prefix: &str, sections: &[(String, Vec<String>)]) -> Option<String> {
    let (label, node) = id.split_once(' ')?;
    let name = node.split_once("::")?.1.replace("::", ".");
    let titles: Vec<String> = if label == "ERROR" {
        vec![
            format!("ERROR at setup of {name}"),
            format!("ERROR at teardown of {name}"),
        ]
    } else {
        vec![name]
    };
    let mut matching = sections.iter().filter(|(title, _)| titles.contains(title));
    let (_, list) = matching.next()?;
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
    if names.len() != failed {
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
    let mut used = vec![false; blocks.len()];
    let failures: Vec<String> = names
        .iter()
        .map(|name| {
            let slot = blocks
                .iter()
                .enumerate()
                .position(|(i, (n, _))| !used[i] && n == name);
            let reason = slot.and_then(|i| {
                used[i] = true;
                panic_reason(&blocks[i].1)
            });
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
                format!("{},{}", &c[2], &c[3]),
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
    let mut files: Vec<&str> = Vec::new();
    let mut failures: Vec<String> = Vec::new();
    for (index, (file, at, tag, message)) in diags.iter().enumerate() {
        let full = format!("  ({at}) {tag} {}", join_owned(message));
        // A long lone message is cut with a visible `…`; a continuation must never be cut away.
        if message.len() > 1 && full.chars().count() > LINE_CLIP {
            return None;
        }
        let row = clip(&full, LINE_CLIP);
        if index == 0 || diags[index - 1].0 != *file {
            failures.push(format!("{file}\n{row}"));
        } else {
            failures.push(row);
        }
        if !files.contains(&file.as_str()) {
            files.push(file);
        }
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
    let mut failures: Vec<String> = Vec::new();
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
            let body = clip(
                &format!("  {}:{} {} {text}", &c[1], &c[2], &c[3]),
                LINE_CLIP,
            );
            if rows_in_header == 0 {
                failures.push(format!("{path}\n{body}"));
            } else {
                failures.push(body);
            }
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
        || all != failures.len()
        || all == 0
        || errors != want_errors
        || warnings != want_warnings
        || (errors > 0) == (code == 0)
    {
        return None;
    }
    Some(assemble(failures, &totals_lines, limit, "problems"))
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
    let mut distinct: Vec<&str> = Vec::new();
    let mut failures: Vec<String> = Vec::new();
    for (n, &head) in heads.iter().enumerate() {
        let id = lines[head][" FAIL  ".len()..].trim();
        let file = id.split(" > ").next().unwrap_or(id).trim();
        if !distinct.contains(&file) {
            distinct.push(file);
        }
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

#[cfg(test)]
mod tests {
    use super::summarize;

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
}
