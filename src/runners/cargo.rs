use super::*;

pub(super) fn cargo(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static RESULT: OnceLock<Regex> = OnceLock::new();
    static BLOCK: OnceLock<Regex> = OnceLock::new();
    // Compiling the patterns costs more than reading a short log: a log without a result line
    // stops first.
    if !lines.iter().any(|l| l.starts_with("test result: ")) {
        return None;
    }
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

pub(super) fn join(parts: &[&str]) -> String {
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

/// A wrapped `cargo test` log may hold only cargo's and libtest's own lines outside the
/// `---- name stdout ----` blocks (no compiler warnings, no other command).
pub(super) fn cargo_framed(lines: &[&str]) -> bool {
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
