use super::*;

fn strip_file_uri(path: &str) -> &str {
    let Some(rest) = path.strip_prefix("file://") else {
        return path;
    };
    // `file:///C:/...` on Windows carries a leading slash before the drive letter.
    let bytes = rest.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        &rest[1..]
    } else {
        rest
    }
}

fn collapse_spaces(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------------------- gradle

/// `gradle` / `./gradlew`: failing tasks (`> Task :... FAILED`), javac/kotlinc compiler errors,
/// JUnit/Gradle test failures (`Class > test FAILED`), `* What went wrong:` causes and
/// `BUILD FAILED in ...` / `BUILD SUCCESSFUL in ...`.
pub(super) fn gradle(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static BUILD: OnceLock<Regex> = OnceLock::new();
    static TASK: OnceLock<Regex> = OnceLock::new();
    static ACTIONABLE: OnceLock<Regex> = OnceLock::new();
    static JAVAC_ERR: OnceLock<Regex> = OnceLock::new();
    static KOTLIN_ERR: OnceLock<Regex> = OnceLock::new();
    static TEST_FAIL: OnceLock<Regex> = OnceLock::new();
    static TEST_TOTAL: OnceLock<Regex> = OnceLock::new();
    static ERR_COUNT: OnceLock<Regex> = OnceLock::new();
    static CARET: OnceLock<Regex> = OnceLock::new();
    static NOISE: OnceLock<Regex> = OnceLock::new();

    if !lines
        .iter()
        .any(|l| l.starts_with("BUILD SUCCESSFUL in ") || l.starts_with("BUILD FAILED in "))
    {
        return None;
    }
    let build_re = BUILD
        .get_or_init(|| Regex::new(r"^BUILD (SUCCESSFUL|FAILED) in \S.*$").expect("gradle build"));
    let mut found_build: Option<(usize, bool)> = None;
    for (i, line) in lines.iter().enumerate() {
        if let Some(c) = build_re.captures(line) {
            if found_build.is_some() {
                return None;
            }
            found_build = Some((i, &c[1] == "FAILED"));
        }
    }
    let (build_at, failed) = found_build?;
    if failed != (code != 0) {
        return None;
    }

    let task_re = TASK.get_or_init(|| {
        Regex::new(r"^> Task (:\S+)(?: (FAILED|UP-TO-DATE|FROM-CACHE|NO-SOURCE|SKIPPED))?$")
            .expect("gradle task")
    });
    let actionable_re = ACTIONABLE
        .get_or_init(|| Regex::new(r"^\d+ actionable tasks?: .+$").expect("gradle actionable"));
    let noise_re = NOISE.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:\s*$|Starting a Gradle Daemon|To honour the JVM settings",
            r"|Daemon will be stopped|Downloading https?://|Unzipping |Welcome to Gradle ",
            r"|> Configure project |\d+ actionable tasks?: |Reusing configuration cache\.",
            r"|Calculating task graph|Configuration cache entry ",
            r"|Deprecated Gradle features were used|You can use '--warning-mode all'",
            r"|For more on this, please refer to https://docs\.gradle\.org/",
            r"|See the profiling report at:",
            r"|Note: .+ uses or overrides a deprecated API\.",
            r"|Note: Recompile with -Xlint:)",
        ))
        .expect("gradle noise")
    });

    // Only actionable counts and Gradle footer chatter may follow `BUILD ... in ...`.
    let mut actionable_line: Option<String> = None;
    for line in &lines[build_at + 1..] {
        if line.trim().is_empty() {
            continue;
        }
        if actionable_re.is_match(line) {
            if actionable_line.replace((*line).to_owned()).is_some() {
                return None;
            }
            continue;
        }
        if noise_re.is_match(line) {
            continue;
        }
        return None;
    }

    if !failed {
        for line in &lines[..build_at] {
            if line.trim().is_empty() || noise_re.is_match(line) {
                continue;
            }
            if let Some(c) = task_re.captures(line) {
                if c.get(2).is_some_and(|m| m.as_str() == "FAILED") {
                    return None;
                }
                continue;
            }
            return None;
        }
        let mut out = vec![lines[build_at].to_owned()];
        if let Some(act) = actionable_line {
            out.push(act);
        }
        return Some(out.join("\n") + "\n");
    }

    // Multiple `FAILURE:` banners mean concatenated builds.
    if lines[..build_at]
        .iter()
        .filter(|l| **l == "FAILURE: Build failed with an exception.")
        .count()
        > 1
    {
        return None;
    }

    let javac_re = JAVAC_ERR.get_or_init(|| {
        Regex::new(r"^(.+?):(\d+)(?::(\d+))?: error: (.+)$").expect("gradle javac err")
    });
    let kotlin_re = KOTLIN_ERR.get_or_init(|| {
        Regex::new(r"^e: ((?:file://)?.+?):(?:\((\d+), (\d+)\): |(\d+):(\d+)[: ]+)(.+)$")
            .expect("gradle kotlin err")
    });
    let test_fail_re =
        TEST_FAIL.get_or_init(|| Regex::new(r"^(\S.+?) > (.+?) FAILED$").expect("gradle test"));
    let test_total_re = TEST_TOTAL.get_or_init(|| {
        Regex::new(r"^(\d+) tests? completed, (\d+) failed(?:, (\d+) skipped)?$")
            .expect("gradle test total")
    });
    let err_count_re =
        ERR_COUNT.get_or_init(|| Regex::new(r"^(\d+) errors?$").expect("gradle error count"));
    let caret_re = CARET.get_or_init(|| Regex::new(r"^\s+\^\s*$").expect("gradle caret"));

    let cwd = std::env::current_dir().ok();
    let rel_path = |raw: &str| {
        let path = strip_file_uri(raw.trim());
        cwd.as_deref()
            .map_or_else(|| path.to_owned(), |base| relative_to(path, base))
    };

    let mut failed_tasks: Vec<String> = Vec::new();
    let mut compile_errors: Vec<String> = Vec::new();
    let mut test_failures: Vec<String> = Vec::new();
    let mut what_went_wrong: Vec<String> = Vec::new();
    let mut test_summary: Option<(usize, String)> = None;
    let mut javac_claimed: Option<usize> = None;

    let mut in_what = false;
    let mut in_try_or_exc = false;
    let mut in_failed_task = false;
    let mut i = 0usize;

    while i < build_at {
        let line = lines[i];
        i += 1;
        if line.trim().is_empty() {
            continue;
        }
        if line == "FAILURE: Build failed with an exception." {
            in_what = false;
            in_try_or_exc = false;
            in_failed_task = false;
            continue;
        }
        if line == "* What went wrong:" {
            in_what = true;
            in_try_or_exc = false;
            continue;
        }
        if line == "* Try:" || line == "* Exception is:" || line.starts_with("* Get more help at ")
        {
            in_what = false;
            in_try_or_exc = true;
            continue;
        }
        if in_try_or_exc {
            continue;
        }
        if in_what {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                what_went_wrong.push(trimmed.to_owned());
            }
            continue;
        }
        if let Some(c) = task_re.captures(line) {
            let is_failed = c.get(2).is_some_and(|m| m.as_str() == "FAILED");
            in_failed_task = is_failed;
            if is_failed {
                failed_tasks.push(c[1].to_owned());
            }
            continue;
        }
        if let Some(c) = kotlin_re.captures(line) {
            let path = rel_path(&c[1]);
            let (ln, col) = match (c.get(2), c.get(3)) {
                (Some(l), Some(col)) => (l.as_str(), col.as_str()),
                _ => (&c[4], &c[5]),
            };
            compile_errors.push(clip(
                &format!("{path}:{ln}:{col} {}", c[6].trim()),
                LINE_CLIP,
            ));
            continue;
        }
        if let Some(c) = javac_re.captures(line) {
            let path = rel_path(&c[1]);
            let loc = match c.get(3) {
                Some(col) => format!("{}:{}", &c[2], col.as_str()),
                None => c[2].to_owned(),
            };
            let msg = c[4].trim();
            let mut symbol: Option<String> = None;
            while i < build_at {
                let next = lines[i];
                if next.trim().is_empty()
                    || javac_re.is_match(next)
                    || kotlin_re.is_match(next)
                    || task_re.is_match(next)
                    || err_count_re.is_match(next)
                    || test_fail_re.is_match(next)
                    || test_total_re.is_match(next)
                    || next == "FAILURE: Build failed with an exception."
                {
                    break;
                }
                let is_detail = [
                    "  symbol:",
                    "  location:",
                    "  required:",
                    "  found:",
                    "  reason:",
                ]
                .iter()
                .any(|prefix| next.starts_with(prefix));
                let is_caret = caret_re.is_match(next);
                let before_caret = lines.get(i + 1).is_some_and(|l| caret_re.is_match(l));
                if is_detail || is_caret || before_caret {
                    if symbol.is_none() && next.starts_with("  symbol:") {
                        symbol = Some(collapse_spaces(next));
                    }
                    i += 1;
                } else {
                    break;
                }
            }
            let row = match symbol {
                Some(sym) => format!("{path}:{loc} {msg} ({sym})"),
                None => format!("{path}:{loc} {msg}"),
            };
            compile_errors.push(clip(&row, LINE_CLIP));
            continue;
        }
        if let Some(c) = test_fail_re.captures(line) {
            let mut details: Vec<&str> = Vec::new();
            while i < build_at && (lines[i].starts_with("    ") || lines[i].starts_with('\t')) {
                let trimmed = lines[i].trim();
                if !trimmed.is_empty() && details.len() < 2 {
                    details.push(trimmed);
                }
                i += 1;
            }
            let head = format!("FAIL {} > {}", c[1].trim(), c[2].trim());
            let row = if details.is_empty() {
                head
            } else {
                format!("{head}: {}", details.join(" | "))
            };
            test_failures.push(clip(&row, LINE_CLIP));
            continue;
        }
        if let Some(c) = test_total_re.captures(line) {
            let f: usize = c[2].parse().ok()?;
            test_summary = Some((f, line.to_owned()));
            continue;
        }
        if !compile_errors.is_empty() {
            if let Some(c) = err_count_re.captures(line) {
                let n: usize = c[1].parse().ok()?;
                *javac_claimed.get_or_insert(0) += n;
                continue;
            }
        }
        if !in_failed_task
            && !noise_re.is_match(line)
            && (exposed(lines, i - 1) || line.starts_with("$ "))
        {
            return None;
        }
    }

    if test_summary
        .as_ref()
        .is_some_and(|(want_f, _)| *want_f > 0 && test_failures.len() != *want_f)
        || javac_claimed.is_some_and(|want_e| compile_errors.len() != want_e)
    {
        return None;
    }

    let mut rows: Vec<String> = Vec::new();
    for task in &failed_tasks {
        rows.push(clip(&format!("> Task {task} FAILED"), LINE_CLIP));
    }
    rows.extend(compile_errors.iter().cloned());
    rows.extend(test_failures.iter().cloned());
    if compile_errors.is_empty() && test_failures.is_empty() {
        for cause in what_went_wrong.iter().take(4) {
            rows.push(clip(cause, LINE_CLIP));
        }
    }
    if rows.is_empty() {
        return None;
    }

    let mut totals: Vec<String> = Vec::new();
    if let Some((_, summary)) = test_summary {
        totals.push(summary);
    }
    totals.push(lines[build_at].to_owned());
    if let Some(act) = actionable_line {
        totals.push(act);
    }
    Some(assemble(rows, &totals, limit, "failure"))
}

// ---------------------------------------------------------------------------- maven

/// `mvn` (Maven): `[INFO] BUILD SUCCESS` / `[INFO] BUILD FAILURE`, compiler `[ERROR]`
/// diagnostics, Surefire `Tests run: ..., Failures: ..., Errors: ...` failures and
/// plugin execution errors.
pub(super) fn maven(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static TOTAL_TIME: OnceLock<Regex> = OnceLock::new();
    static SUREFIRE_TOTAL: OnceLock<Regex> = OnceLock::new();
    static COMPILE_ERR: OnceLock<Regex> = OnceLock::new();
    static SUREFIRE_CASE: OnceLock<Regex> = OnceLock::new();
    static SUREFIRE_ITEM: OnceLock<Regex> = OnceLock::new();
    static ERR_COUNT: OnceLock<Regex> = OnceLock::new();
    static BOILERPLATE: OnceLock<Regex> = OnceLock::new();

    if !lines
        .iter()
        .any(|l| *l == "[INFO] BUILD SUCCESS" || *l == "[INFO] BUILD FAILURE")
    {
        return None;
    }
    let mut found_build: Option<(usize, bool)> = None;
    for (i, line) in lines.iter().enumerate() {
        if *line == "[INFO] BUILD SUCCESS" || *line == "[INFO] BUILD FAILURE" {
            if found_build.is_some() {
                return None;
            }
            found_build = Some((i, *line == "[INFO] BUILD FAILURE"));
        }
    }
    let (build_at, failed) = found_build?;
    if failed != (code != 0) {
        return None;
    }

    let time_re =
        TOTAL_TIME.get_or_init(|| Regex::new(r"^\[INFO\] Total time:\s+(.+)$").expect("mvn time"));
    let surefire_total_re = SUREFIRE_TOTAL.get_or_init(|| {
        Regex::new(r"^\[(?:INFO|ERROR)\] Tests run: (\d+), Failures: (\d+), Errors: (\d+), Skipped: (\d+)$")
            .expect("mvn surefire total")
    });

    if !failed {
        let mut surefire: Option<String> = None;
        let mut total_time: Option<String> = None;
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            if !line.starts_with("[INFO]") {
                return None;
            }
            if let Some(c) = surefire_total_re.captures(line) {
                let f: usize = c[2].parse().ok()?;
                let e: usize = c[3].parse().ok()?;
                if f != 0 || e != 0 {
                    return None;
                }
                surefire = Some(line["[INFO] ".len()..].to_owned());
            } else if let Some(c) = time_re.captures(line) {
                total_time = Some(c[1].trim().to_owned());
            }
        }
        let mut out = Vec::new();
        if let Some(sf) = surefire {
            out.push(sf);
        }
        out.push(match total_time {
            Some(t) => format!("BUILD SUCCESS (Total time: {t})"),
            None => "BUILD SUCCESS".to_owned(),
        });
        return Some(out.join("\n") + "\n");
    }

    // After `BUILD FAILURE`, only Maven's own prefixed lines may appear.
    for line in &lines[build_at + 1..] {
        if !line.trim().is_empty()
            && !line.starts_with("[INFO]")
            && !line.starts_with("[ERROR]")
            && !line.starts_with("[WARNING]")
        {
            return None;
        }
    }

    let compile_re = COMPILE_ERR.get_or_init(|| {
        Regex::new(r"^\[ERROR\] (.+?):\[(\d+),(\d+)\]\s*(.+)$").expect("mvn compile error")
    });
    let case_re = SUREFIRE_CASE.get_or_init(|| {
        Regex::new(r"^\[ERROR\] (\S+?)\s+--\s+Time elapsed: .+? <<< (FAILURE|ERROR)!$")
            .expect("mvn surefire case")
    });
    let item_re = SUREFIRE_ITEM
        .get_or_init(|| Regex::new(r"^\[ERROR\]\s{2,}(\S.+)$").expect("mvn surefire item"));
    let err_count_re =
        ERR_COUNT.get_or_init(|| Regex::new(r"^\[INFO\] (\d+) errors?$").expect("mvn err count"));
    let boilerplate_re = BOILERPLATE.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:COMPILATION ERROR\s*:|-> \[Help \d+\]",
            r"|To see the full stack trace of the errors",
            r"|Re-run Maven with the -X switch",
            r"|For more information about the errors and possible solutions",
            r"|\[Help \d+\] https?://",
            r"|Please refer to .+ for the individual test results\.",
            r"|Please refer to dump files ",
            r"|Tests run: \d+, Failures: \d+, Errors: \d+, Skipped: \d+)",
        ))
        .expect("mvn boilerplate")
    });

    let cwd = std::env::current_dir().ok();
    let mut compile_errors: Vec<String> = Vec::new();
    let mut seen_compile: HashSet<String> = HashSet::new();
    let mut surefire_items: Vec<String> = Vec::new();
    let mut surefire_cases: Vec<String> = Vec::new();
    let mut other_errors: Vec<String> = Vec::new();
    let mut seen_other: HashSet<String> = HashSet::new();
    let mut surefire_total: Option<(usize, String)> = None;
    let mut total_time: Option<String> = None;
    let mut javac_claimed: Option<usize> = None;

    let mut in_results = false;
    let mut result_kind: Option<&str> = None;
    let mut in_case_trace = false;
    let mut i = 0usize;

    while i < lines.len() {
        let line = lines[i];
        i += 1;
        if line.trim().is_empty() {
            continue;
        }
        if line == "[INFO] Results:" {
            in_results = true;
            result_kind = None;
            in_case_trace = false;
            continue;
        }
        if let Some(c) = time_re.captures(line) {
            total_time = Some(c[1].trim().to_owned());
            continue;
        }
        if let Some(c) = surefire_total_re.captures(line) {
            let f: usize = c[2].parse().ok()?;
            let e: usize = c[3].parse().ok()?;
            let stripped = line
                .strip_prefix("[ERROR] ")
                .or_else(|| line.strip_prefix("[INFO] "))
                .unwrap_or(line);
            surefire_total = Some((f + e, stripped.to_owned()));
            in_results = false;
            result_kind = None;
            in_case_trace = false;
            continue;
        }
        if i <= build_at {
            if let Some(c) = err_count_re.captures(line) {
                let n: usize = c[1].parse().ok()?;
                *javac_claimed.get_or_insert(0) += n;
                continue;
            }
        }
        if let Some(c) = compile_re.captures(line) {
            in_case_trace = false;
            let raw_path = c[1].trim();
            let rel = cwd
                .as_deref()
                .map_or_else(|| raw_path.to_owned(), |b| relative_to(raw_path, b));
            let msg = c[4].trim();
            let mut symbol: Option<String> = None;
            while i < lines.len() {
                let next = lines[i];
                let inner = next.strip_prefix("[ERROR] ").unwrap_or(next);
                let is_detail = [
                    "  symbol:",
                    "  location:",
                    "  required:",
                    "  found:",
                    "  reason:",
                ]
                .iter()
                .any(|p| inner.starts_with(p));
                if is_detail {
                    if symbol.is_none() && inner.starts_with("  symbol:") {
                        symbol = Some(collapse_spaces(inner));
                    }
                    i += 1;
                } else {
                    break;
                }
            }
            let row = match symbol {
                Some(sym) => format!("{rel}:{}:{} {msg} ({sym})", &c[2], &c[3]),
                None => format!("{rel}:{}:{} {msg}", &c[2], &c[3]),
            };
            let clipped = clip(&row, LINE_CLIP);
            if seen_compile.insert(clipped.clone()) {
                compile_errors.push(clipped);
            }
            continue;
        }
        if let Some(c) = case_re.captures(line) {
            let name = &c[1];
            let label = if &c[2] == "ERROR" { "ERROR" } else { "FAIL" };
            let mut reason: Option<&str> = None;
            if i < lines.len()
                && !lines[i].starts_with("[INFO]")
                && !lines[i].starts_with("[ERROR]")
                && !lines[i].starts_with("[WARNING]")
                && !lines[i].trim().is_empty()
            {
                reason = Some(lines[i].trim());
                i += 1;
            }
            let row = match reason {
                Some(r) => format!("{label} {name}: {r}"),
                None => format!("{label} {name}"),
            };
            surefire_cases.push(clip(&row, LINE_CLIP));
            in_case_trace = true;
            continue;
        }
        if in_results {
            if line == "[ERROR] Failures:" {
                result_kind = Some("FAIL");
                continue;
            }
            if line == "[ERROR] Errors:" {
                result_kind = Some("ERROR");
                continue;
            }
            if let Some(kind) = result_kind {
                if let Some(c) = item_re.captures(line) {
                    surefire_items.push(clip(&format!("{kind} {}", c[1].trim()), LINE_CLIP));
                    continue;
                }
            }
        }
        if let Some(rest) = line.strip_prefix("[ERROR]") {
            in_case_trace = false;
            let body = rest.trim();
            if body.is_empty() || boilerplate_re.is_match(body) {
                continue;
            }
            if body == "Failures:" || body == "Errors:" {
                continue;
            }
            let clipped = clip(body, LINE_CLIP);
            if seen_other.insert(clipped.clone()) {
                other_errors.push(clipped);
            }
            continue;
        }
        if line.starts_with("[INFO]") || line.starts_with("[WARNING]") {
            in_case_trace = false;
            continue;
        }
        // Unprefixed line before `BUILD FAILURE`: allowed only as Surefire stacktrace/exception
        // output or indented javac snippet lines.
        if in_case_trace || line.starts_with('\t') || line.starts_with("  ") {
            continue;
        }
        if exposed(lines, i - 1) || line.starts_with("$ ") {
            return None;
        }
    }

    if javac_claimed.is_some_and(|claimed| compile_errors.len() != claimed) {
        return None;
    }

    let sf_failures = if !surefire_items.is_empty() {
        surefire_items
    } else {
        surefire_cases
    };
    if surefire_total
        .as_ref()
        .is_some_and(|(want_sf, _)| *want_sf > 0 && sf_failures.len() != *want_sf)
    {
        return None;
    }

    let mut rows: Vec<String> = Vec::new();
    rows.extend(compile_errors);
    rows.extend(sf_failures);
    if rows.is_empty() {
        rows = other_errors;
    }
    if rows.is_empty() {
        return None;
    }

    let mut totals: Vec<String> = Vec::new();
    if let Some((_, sf)) = surefire_total {
        totals.push(sf);
    }
    totals.push(match total_time {
        Some(t) => format!("BUILD FAILURE (Total time: {t})"),
        None => "BUILD FAILURE".to_owned(),
    });
    Some(assemble(rows, &totals, limit, "error"))
}

// ---------------------------------------------------------------------------- dart / flutter

/// `dart analyze` / `flutter analyze` and `flutter test` / `dart test`.
pub(super) fn dart(lines: &[&str], code: i32, limit: usize) -> Option<(String, bool)> {
    dart_analyze(lines, code, limit)
        .or_else(|| flutter_test(lines, code, limit).map(|text| (text, false)))
}

fn dart_analyze(lines: &[&str], code: i32, limit: usize) -> Option<(String, bool)> {
    static HEADER: OnceLock<Regex> = OnceLock::new();
    static PASS: OnceLock<Regex> = OnceLock::new();
    static COUNT: OnceLock<Regex> = OnceLock::new();
    static ROW_BULLET: OnceLock<Regex> = OnceLock::new();
    static ROW_DASH: OnceLock<Regex> = OnceLock::new();

    if !lines.iter().any(|l| {
        l.starts_with("No issues found!")
            || l.contains(" issue found.")
            || l.contains(" issues found.")
    }) {
        return None;
    }

    let header_re =
        HEADER.get_or_init(|| Regex::new(r"^Analyzing .+\.\.\.$").expect("dart analyze header"));
    let pass_re = PASS.get_or_init(|| {
        Regex::new(r"^No issues found!(?: \(ran in [\d.]+s\))?$").expect("dart analyze pass")
    });
    let count_re = COUNT.get_or_init(|| {
        Regex::new(r"^(\d+) issues? found\.(?: \(ran in [\d.]+s\))?$").expect("dart analyze count")
    });
    let bullet_re = ROW_BULLET.get_or_init(|| {
        Regex::new(r"^\s*(error|warning|info) • (.+?) • (.+?):(\d+):(\d+) • (\S+)$")
            .expect("dart analyze bullet row")
    });
    let dash_re = ROW_DASH.get_or_init(|| {
        Regex::new(r"^\s*(error|warning|info) - (.+?) - (.+?):(\d+):(\d+) - (\S+)$")
            .expect("dart analyze dash row")
    });

    let mut had_header = false;
    let mut pass_line: Option<String> = None;
    let mut count_footer: Option<(usize, String)> = None;
    let mut diags: Vec<(String, String, String)> = Vec::new();
    let mut errors = 0usize;

    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        if pass_line.is_some() || count_footer.is_some() {
            return None;
        }
        if header_re.is_match(line) {
            if had_header || !diags.is_empty() {
                return None;
            }
            had_header = true;
            continue;
        }
        if pass_re.is_match(line) {
            if !diags.is_empty() {
                return None;
            }
            pass_line = Some((*line).to_owned());
            continue;
        }
        if let Some(c) = count_re.captures(line) {
            count_footer = Some((c[1].parse().ok()?, (*line).to_owned()));
            continue;
        }
        if let Some(c) = bullet_re.captures(line).or_else(|| dash_re.captures(line)) {
            let sev = &c[1];
            if sev == "error" {
                errors += 1;
            }
            let msg = c[2].trim();
            let file = c[3].trim().to_owned();
            let loc = format!("{}:{}", &c[4], &c[5]);
            let rule = &c[6];
            diags.push((file, loc, format!("{sev} {msg} ({rule})")));
            continue;
        }
        return None;
    }

    if let Some(ok) = pass_line {
        return (code == 0 && diags.is_empty()).then(|| (format!("{ok}\n"), !had_header));
    }
    let (want, footer) = count_footer?;
    if want == 0 || diags.len() != want || (errors > 0 && code == 0) {
        return None;
    }

    let cwd = std::env::current_dir().ok();
    let mut rows: Vec<String> = Vec::with_capacity(diags.len());
    let mut unchanged = true;
    for (idx, (file, loc, body)) in diags.iter().enumerate() {
        let rel = cwd
            .as_deref()
            .map_or_else(|| file.clone(), |b| relative_to(file, b));
        let first = idx == 0 || diags[idx - 1].0 != *file;
        let alone = first && diags.get(idx + 1).is_none_or(|n| n.0 != *file);
        if alone {
            let full = format!("{rel}:{loc} {body}");
            let row = clip(&full, LINE_CLIP);
            unchanged &= row == full;
            rows.push(row);
        } else {
            let full = format!("{loc} {body}");
            let row = clip(&full, LINE_CLIP);
            unchanged &= row == full;
            if first {
                rows.push(format!("{rel}\n  {row}"));
            } else {
                rows.push(format!("  {row}"));
            }
        }
    }
    let (text, all) = assemble_all(rows, &[footer], limit, "issue");
    Some((text, all && unchanged && !had_header))
}

struct DartFailure {
    name: String,
    messages: Vec<String>,
    user_frame: Option<String>,
    any_frame: Option<String>,
}

fn flutter_test(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static EVENT: OnceLock<Regex> = OnceLock::new();
    static FRAME: OnceLock<Regex> = OnceLock::new();

    if !lines
        .iter()
        .any(|l| l.ends_with(": All tests passed!") || l.ends_with(": Some tests failed."))
    {
        return None;
    }

    let event_re = EVENT.get_or_init(|| {
        Regex::new(r"^\d{2}:\d{2} \+(\d+)(?: ~(\d+))?(?: -(\d+))?: (.*)$")
            .expect("flutter test event")
    });
    let frame_re = FRAME.get_or_init(|| {
        Regex::new(r"^\s+((?:package:\S+|dart:\S+|\S+\.dart)\s+\d+:\d+(?:\s+.*)?|#\d+\s+\S.*)$")
            .expect("flutter test frame")
    });

    let cwd = std::env::current_dir().ok();
    let mut final_state: Option<(bool, usize, String)> = None;
    let mut failures: Vec<DartFailure> = Vec::new();
    let mut in_failure = false;

    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        if final_state.is_some() {
            return None;
        }
        if let Some(c) = event_re.captures(line) {
            in_failure = false;
            let passed = &c[1];
            let skipped = c.get(2).map(|m| m.as_str());
            let failed_n: usize = c.get(3).map_or(Some(0), |m| m.as_str().parse().ok())?;
            let body = &c[4];
            if body == "All tests passed!" {
                if failed_n != 0 {
                    return None;
                }
                let summary = match skipped {
                    Some(s) => format!("+{passed} ~{s}: All tests passed!"),
                    None => format!("+{passed}: All tests passed!"),
                };
                final_state = Some((false, 0, summary));
            } else if body == "Some tests failed." {
                if failed_n == 0 {
                    return None;
                }
                let summary = match skipped {
                    Some(s) => format!("+{passed} ~{s} -{failed_n}: Some tests failed."),
                    None => format!("+{passed} -{failed_n}: Some tests failed."),
                };
                final_state = Some((true, failed_n, summary));
            } else if let Some(name) = body.strip_suffix(" [E]") {
                failures.push(DartFailure {
                    name: name.trim().to_owned(),
                    messages: Vec::new(),
                    user_frame: None,
                    any_frame: None,
                });
                in_failure = true;
            }
            continue;
        }
        if in_failure && (line.starts_with("  ") || line.starts_with('\t')) {
            let cur = failures.last_mut()?;
            if let Some(c) = frame_re.captures(line) {
                let raw = c[1].trim();
                let is_framework = [
                    "package:matcher/",
                    "package:test_api/",
                    "package:flutter_test/",
                    "package:test/",
                    "dart:",
                ]
                .iter()
                .any(|p| raw.starts_with(p));
                let formatted = if !raw.starts_with('#') {
                    let mut parts = raw.split_whitespace();
                    match (parts.next(), parts.next()) {
                        (Some(path), Some(pos)) => {
                            let rel = cwd
                                .as_deref()
                                .map_or_else(|| path.to_owned(), |b| relative_to(path, b));
                            format!("{rel}:{pos}")
                        }
                        _ => raw.to_owned(),
                    }
                } else {
                    raw.to_owned()
                };
                if cur.any_frame.is_none() {
                    cur.any_frame = Some(formatted.clone());
                }
                if cur.user_frame.is_none() && !is_framework {
                    cur.user_frame = Some(formatted);
                }
            } else if cur.any_frame.is_none() && cur.messages.len() < 3 {
                let trimmed = line.trim();
                if !trimmed.starts_with("══") {
                    cur.messages.push(trimmed.to_owned());
                }
            }
            continue;
        }
        return None;
    }

    let (failed, want_failed, summary) = final_state?;
    if failed != (code != 0) {
        return None;
    }
    if !failed {
        return failures.is_empty().then(|| format!("{summary}\n"));
    }
    if failures.len() != want_failed {
        return None;
    }
    let rows: Vec<String> = failures
        .into_iter()
        .map(|f| {
            let loc = f
                .user_frame
                .or(f.any_frame)
                .map(|at| format!(" ({at})"))
                .unwrap_or_default();
            let head = format!("FAIL {}{loc}", f.name);
            let full = if f.messages.is_empty() {
                head
            } else {
                format!("{head}: {}", f.messages.join(" | "))
            };
            clip(&full, LINE_CLIP)
        })
        .collect();
    Some(assemble(rows, &[summary], limit, "failed test"))
}
