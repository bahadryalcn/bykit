//! Runner-specific summaries for `bykit run`: pytest and `cargo test`, recognised from the
//! shape of the log (never from argv). A summary is produced only when the failures it could
//! extract equal the runner's own failed count, so anything unusual falls back to the generic
//! selection in `process::run`.

use regex::Regex;
use std::sync::OnceLock;

/// Longest single failure line, in chars.
const LINE_CLIP: usize = 240;

/// Summary lines (no `log:`/`exit:` footer, each ending in `\n`) when `text` is a complete
/// pytest or cargo test log whose failures were all extracted; `None` means use the generic path.
/// `limit` is the char budget for the summary; failures beyond it are counted, not listed.
pub fn summarize(text: &str, code: i32, limit: usize) -> Option<String> {
    let lines: Vec<&str> = text.lines().map(|l| l.trim_end_matches('\r')).collect();
    pytest(&lines, code, limit).or_else(|| cargo(&lines, code, limit))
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
}
