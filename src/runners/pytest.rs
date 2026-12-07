use super::*;

pub(super) fn pytest(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static TOTALS: OnceLock<Regex> = OnceLock::new();
    static COUNT: OnceLock<Regex> = OnceLock::new();
    static BANNER: OnceLock<Regex> = OnceLock::new();
    // Compiling the patterns costs more than reading a short log: a log without a line that
    // starts like a totals line and holds its ` in ` stops first.
    if !lines
        .iter()
        .any(|l| l.starts_with(|c: char| c == '=' || c.is_ascii_digit()) && l.contains(" in "))
    {
        return None;
    }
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
                list.push(strip_ansi(e).trim().to_owned());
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
            let section = find_section(id, &full, &titles);
            let mut reason = reason.clone();
            if let Some(prefix) = reason.strip_suffix("...") {
                if let Some(found) = section
                    .and_then(|list| list.iter().find(|e| e.starts_with(prefix)))
                    .cloned()
                {
                    reason = found;
                }
            }
            // When `assert expr, "msg"` fails, pytest's short summary prints only
            // `AssertionError: msg` and drops the `E   assert ...` values line. Attach that
            // assertion evidence from the test's unique failure section.
            if reason == "AssertionError"
                || (reason.starts_with("AssertionError:") && !reason.contains("assert "))
            {
                if let Some(evidence) = section.and_then(assertion_evidence) {
                    reason = format!("{reason} | {evidence}");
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
    Some(assemble(failures, &totals_lines, limit, "failure"))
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

/// The `E` lines of the ONE failure section whose title names exactly `id`
/// (`FAILED path::Class::test`). Several candidate sections (same test name in two modules)
/// or none returns `None` so evidence is never borrowed from another test.
fn find_section<'a>(
    id: &str,
    sections: &'a [(String, Vec<String>)],
    titles: &HashMap<&str, Vec<usize>>,
) -> Option<&'a [String]> {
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
    Some(list)
}

/// Extracts the `assert ...` expression and up to two immediately following `+/- where ...`
/// introspection lines from a test's `E` lines, joined with ` | `.
fn assertion_evidence(errors: &[String]) -> Option<String> {
    let start = errors.iter().position(|e| e.starts_with("assert "))?;
    let mut parts = vec![errors[start].clone()];
    for line in errors[start + 1..].iter().take(2) {
        if let Some(rest) = line.strip_prefix("+ ") {
            let rest = rest.trim_start();
            if rest.starts_with("where ") {
                parts.push(format!("+ {rest}"));
                continue;
            }
        } else if let Some(rest) = line.strip_prefix("- ") {
            let rest = rest.trim_start();
            if rest.starts_with("where ") {
                parts.push(format!("- {rest}"));
                continue;
            }
        }
        break;
    }
    Some(parts.join(" | "))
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

/// A wrapped pytest log must be exactly one session from its banner to its totals, without a
/// warnings section or any other line.
pub(super) fn pytest_framed(lines: &[&str]) -> bool {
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
