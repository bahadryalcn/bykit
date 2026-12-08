use super::*;

/// List reporter only. Remove completed progress rows, retain complete failure details
/// (assertion diff, stack, attachments and final counts). Retries/custom reporters fall back.
pub(super) fn playwright(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    let start = lines.iter().position(|line| !line.trim().is_empty())?;
    if !lines[start].starts_with("Running ") {
        return None;
    }
    static HEADER: OnceLock<Regex> = OnceLock::new();
    static ROW: OnceLock<Regex> = OnceLock::new();
    static TOTAL: OnceLock<Regex> = OnceLock::new();
    let header = HEADER.get_or_init(|| {
        Regex::new(r"^Running (\d+) tests? using \d+ workers?$").expect("playwright header")
    });
    // Windows consoles without UTF-8 get `ok` and `x` marks instead of `✓` and `✘`.
    let row = ROW.get_or_init(|| {
        Regex::new(r"^\s+(✓|✘|×|-|ok|x)\s+(\d+) .+ › .+$").expect("playwright row")
    });
    let total = TOTAL.get_or_init(|| {
        Regex::new(r"^\s+(\d+) (passed|failed|skipped)(?: \([\d.hms ]+\))?$")
            .expect("playwright totals")
    });
    let expected = header.captures(lines[start])?[1].parse::<usize>().ok()?;
    let mut ids = HashSet::new();
    let mut counts = [0usize; 3];
    let mut at = start + 1;
    while let Some(line) = lines.get(at) {
        if line.trim().is_empty() {
            at += 1;
            continue;
        }
        let Some(found) = row.captures(line) else {
            break;
        };
        if line.contains("retry") || !ids.insert(found[2].parse::<usize>().ok()?) {
            return None;
        }
        counts[match &found[1] {
            "✓" | "ok" => 0,
            "-" => 2,
            _ => 1,
        }] += 1;
        at += 1;
    }
    if expected == 0 || ids.len() != expected || (code == 0) != (counts[1] == 0) {
        return None;
    }
    let suffix = &lines[at..];
    let mut reported = [0usize; 3];
    // The html reporter's footer, printed next to list output.
    let footer = |line: &str| {
        let line = line.trim();
        line == "To open last HTML report run:"
            || line == "npx playwright show-report"
            || line.starts_with("npx playwright show-report ")
    };
    for line in suffix {
        if let Some(found) = total.captures(line) {
            let index = match &found[2] {
                "passed" => 0,
                "failed" => 1,
                _ => 2,
            };
            if reported[index] != 0 {
                return None;
            }
            reported[index] = found[1].parse().ok()?;
        } else if counts[1] == 0 && !line.trim().is_empty() && !footer(line) {
            return None;
        }
    }
    if reported != counts {
        return None;
    }
    if counts[1] > 0
        && !suffix
            .iter()
            .any(|line| line.trim_start().starts_with("1) "))
    {
        return None;
    }
    // No failure line is clipped or selected away. Large/unknown logs use generic selection.
    if suffix.iter().any(|line| opens_private_key(line)) {
        return None;
    }
    let safe: Vec<_> = suffix.iter().map(|line| mask(line)).collect();
    let text = format!("{}\n", safe.join("\n").trim_end());
    (text.chars().count() <= limit).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASS: &str = "Running 2 tests using 1 worker\n  ✓  1 [chromium] › a.spec.ts:1:1 › first (2ms)\n  -  2 [chromium] › a.spec.ts:2:1 › second\n  1 skipped\n  1 passed (1.2s)\n";

    fn parse(log: &str, code: i32, limit: usize) -> Option<String> {
        playwright(&log.lines().collect::<Vec<_>>(), code, limit)
    }

    #[test]
    fn skipped_tests_crlf_and_ansi_are_supported() {
        assert_eq!(
            parse(PASS, 0, 4000).as_deref(),
            Some("  1 skipped\n  1 passed (1.2s)\n")
        );
        let coloured = PASS.replace('✓', "\x1b[32m✓\x1b[0m").replace('\n', "\r\n");
        assert!(super::super::summarize(&coloured, 0, 4000, 18).is_some());
    }

    #[test]
    fn ascii_marks_and_the_html_report_footer_are_supported() {
        let ascii = PASS.replace('✓', "ok");
        assert_eq!(
            parse(&ascii, 0, 4000).as_deref(),
            Some("  1 skipped\n  1 passed (1.2s)\n")
        );
        let footer =
            format!("{PASS}\nTo open last HTML report run:\n\n  npx playwright show-report\n");
        assert!(parse(&footer, 0, 4000).is_some_and(|text| text.contains("show-report")));
        let failed = "Running 1 test using 1 worker\n  x  1 [chromium] › a.spec.ts:1:1 › first (5ms)\n\n  1) [chromium] › a.spec.ts:1:1 › first\n\n    Error: expect(received).toBe(expected)\n    at a.spec.ts:2:3\n\n  1 failed\n";
        let text = parse(failed, 1, 4000).expect("ascii failure");
        assert!(text.contains("at a.spec.ts:2:3") && !text.contains("x  1 "));
    }

    #[test]
    fn incomplete_retried_noisy_and_inconsistent_logs_stay_generic() {
        for log in [
            PASS.replace("2 tests", "3 tests"),
            PASS.replace("1 passed", "2 passed"),
            PASS.replace("-  2", "-  1"),
            PASS.replace("first (2ms)", "first (2ms) (retry #1)"),
            format!("{PASS}Error: browser disconnected\n    at launch (browser.js:2:1)\n"),
            PASS.replace("  1 passed (1.2s)", ""),
            PASS.replace("✓", "✘").replace("1 passed", "1 failed"),
        ] {
            assert!(parse(&log, 0, 4000).is_none(), "{log}");
        }
        assert!(parse(PASS, 1, 4000).is_none());
        assert!(parse(PASS, 0, 3).is_none());
        let missing_details = PASS.replace('✓', "✘").replace("1 passed", "1 failed");
        assert!(parse(&missing_details, 1, 4000).is_none());
    }
}
