use super::*;

/// `tsc` (plain, the format used when output is not a terminal): `file(line,col): error TSnnnn:
/// message`, with indented continuation lines. Every non-blank line must be a diagnostic or a
/// continuation, otherwise something else is in the log (a crash, `error TS5058:` with no file,
/// another command) and the generic path decides. A `Found N errors` line, when present, must
/// equal the diagnostics extracted. Also whether the summary is whole: nothing cut or masked.
pub(super) fn tsc(lines: &[&str], code: i32, limit: usize) -> Option<(String, bool)> {
    static DIAG: OnceLock<Regex> = OnceLock::new();
    static FOUND: OnceLock<Regex> = OnceLock::new();
    static FOREIGN: OnceLock<Regex> = OnceLock::new();
    static STRAY_POS: OnceLock<Regex> = OnceLock::new();
    // Compiling the patterns costs more than reading a short log: a log without a diagnostic
    // stops first.
    if code == 0 || !lines.iter().any(|l| l.contains("): error TS")) {
        return None;
    }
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
    let mut unchanged = true;
    for (index, (file, at, tag, message)) in diags.iter().enumerate() {
        let full = format!("{at} {tag} {}", join_owned(message));
        // A long lone message is cut with a visible `…`; a continuation must never be cut away.
        if message.len() > 1 && full.chars().count() > LINE_CLIP {
            return None;
        }
        let row = clip(&full, LINE_CLIP);
        unchanged &= row == full;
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
    // tsc prints no total when piped. A few rows of a file each are counted at a glance, and the
    // line would make the summary of a short log longer than the log.
    let totals = if diags.len() > TAIL || files.len() < diags.len() {
        vec![total]
    } else {
        Vec::new()
    };
    let (text, all) = assemble_all(failures, &totals, limit, "error");
    Some((text, all && unchanged))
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
/// output anywhere (a header without rows is a stray line). Also whether the summary is whole:
/// nothing cut or masked.
pub(super) fn eslint(lines: &[&str], code: i32, limit: usize) -> Option<(String, bool)> {
    static TOTAL: OnceLock<Regex> = OnceLock::new();
    static FIXABLE: OnceLock<Regex> = OnceLock::new();
    static ROW: OnceLock<Regex> = OnceLock::new();
    // Compiling the patterns costs more than reading a short log: a log without a total stops
    // first.
    if !lines.iter().any(|l| l.starts_with("✖ ")) {
        return None;
    }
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
    let mut unchanged = true;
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
            let full = format!("{}:{} {} {text}", &c[1], &c[2], &c[3]);
            let body = clip(&full, LINE_CLIP);
            unchanged &= body == full;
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
    let (text, all) = assemble_all(failures, &totals_lines, limit, "problem");
    Some((text, all && unchanged))
}

/// `path` relative to `base` when it lies inside it (either separator; ASCII case is ignored on
/// Windows), otherwise unchanged.
pub(super) fn relative_to(path: &str, base: &std::path::Path) -> String {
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
pub(super) fn vitest(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static FILES: OnceLock<Regex> = OnceLock::new();
    static TESTS: OnceLock<Regex> = OnceLock::new();
    static BANNER: OnceLock<Regex> = OnceLock::new();
    static FAILED: OnceLock<Regex> = OnceLock::new();
    static AT: OnceLock<Regex> = OnceLock::new();
    // Compiling the patterns costs more than reading a short log: a log without totals stops
    // first.
    if !lines.iter().any(|l| l.contains("Test Files")) {
        return None;
    }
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
        // Vitest 3 prints the message of a failed test under its row: `     → expected 4 …`.
        Regex::new(r"^(?:\s*$|\s*RUN\s+v\S+.*|\s*[✓❯×↓] \S.*|\s+→ \S.*)$").expect("vitest rows")
    });
    let tail = TAIL.get_or_init(|| {
        // On GitHub, each failure follows once more as an `::error` line.
        Regex::new(r"^(?:\s*$|\s+Start at\s+\S.*|\s+Duration\s+\S.*|::error .*::.*)$")
            .expect("vitest tail")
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
    // An `::error` line that repeats none of these failures comes from another tool.
    let repeats = |line: &&str| {
        let title = line.split_once("title=").map(|(_, rest)| rest);
        let title = title.and_then(|rest| rest.split([',', '\n']).next());
        let title = title.map(|title| title.split("::").next().unwrap_or(title));
        title.is_some_and(|title| {
            let title = title.replace("%2C", ",").replace("%3A", ":");
            let title = title.replace("%25", "%");
            !title.is_empty() && heads.iter().any(|&head| lines[head].contains(&title))
        })
    };
    if !lines[tests_index + 1..]
        .iter()
        .filter(|line| line.starts_with("::error "))
        .all(repeats)
    {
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
            .find_map(|l| at_re.captures(l).filter(|c| same_file(&c[1], file)))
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
    Some(assemble(failures, &totals, limit, "failed test"))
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
pub(super) fn jest(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static SUITE: OnceLock<Regex> = OnceLock::new();
    static FAILED: OnceLock<Regex> = OnceLock::new();
    static TOTAL: OnceLock<Regex> = OnceLock::new();
    static TAIL: OnceLock<Regex> = OnceLock::new();
    static AT: OnceLock<Regex> = OnceLock::new();
    static SNAPSHOT: OnceLock<Regex> = OnceLock::new();
    let one = |prefix: &str| -> Option<usize> {
        let mut found = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.starts_with(prefix));
        let (index, _) = found.next()?;
        found.next().is_none().then_some(index)
    };
    // Compiling the patterns costs more than reading a short log: a log without both totals
    // lines stops first.
    let suites_at = one("Test Suites:")?;
    let tests_at = one("Tests:")?;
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
            let at = block
                .body
                .iter()
                .find_map(|l| at_re.captures(l).filter(|c| same_file(&c[1], file)))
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
    Some(assemble(failures, &totals, limit, "failed test"))
}

/// Whether a stack frame's path names the suite `file`: one ends with the other at a folder
/// boundary, with either separator (jest prints frames relative to its `rootDir`).
fn same_file(frame: &str, file: &str) -> bool {
    let frame = frame.replace('\\', "/");
    let file = file.replace('\\', "/");
    let within = |long: &str, short: &str| {
        long == short
            || long
                .strip_suffix(short)
                .is_some_and(|rest| rest.ends_with('/'))
    };
    within(&frame, &file) || within(&file, &frame)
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
