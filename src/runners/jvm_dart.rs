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
    static WARNING: OnceLock<Regex> = OnceLock::new();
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
            r"|Note: Recompile with -Xlint:|\[Incubating\] Problems report is available at: )",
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
    let warning_re = WARNING.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:(\S.*?):(\d+(?::\d+)?): warning: ",
            r"|w: ((?:file://)?.+?):(\d+:\d+)[: ]+)(.+)$",
        ))
        .expect("gradle warning")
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
    // Shown only where `-Werror` makes them the reason.
    let mut warnings: Vec<String> = Vec::new();
    let mut warnings_fail = false;
    let mut test_failures: Vec<String> = Vec::new();
    // One list of lines for each failure of the build; `--continue` can end with several.
    let mut what_went_wrong: Vec<Vec<String>> = Vec::new();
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
        if line.starts_with("FAILURE: Build completed with ") {
            in_what = false;
            // `1: Task failed with an exception.` and a rule follow.
            in_try_or_exc = true;
            in_failed_task = false;
            continue;
        }
        if line == "* What went wrong:" {
            what_went_wrong.push(Vec::new());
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
            what_went_wrong.last_mut()?.push(line.trim().to_owned());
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
        if line.starts_with("error: ") || line == "e: warnings found and -Werror specified" {
            warnings_fail |= line.contains("-Werror");
            compile_errors.push(clip(line, LINE_CLIP));
            continue;
        }
        if let Some(c) = warning_re.captures(line) {
            let path = rel_path(c.get(1).or(c.get(3)).map_or("", |m| m.as_str()));
            let place = c.get(2).or(c.get(4)).map_or("", |m| m.as_str());
            let row = format!("{path}:{place} warning: {}", c[5].trim());
            warnings.push(clip(&row, LINE_CLIP));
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
    let shown = !compile_errors.is_empty() || !test_failures.is_empty();
    rows.append(&mut compile_errors);
    rows.append(&mut test_failures);
    let mut totals: Vec<String> = Vec::new();
    // What a compiler or a test says is above; other causes, such as a dependency that was not
    // found, are only here.
    what_went_wrong.retain(|lines| {
        !shown
            || !lines.iter().any(|line| {
                [
                    "> Compilation ",
                    "> There were failing tests",
                    "> Test process ",
                ]
                .iter()
                .any(|start| line.starts_with(start))
            })
    });
    let mut left_out = 0;
    for mut lines in what_went_wrong {
        // Below a dependency that was not found are the places that were searched and who
        // needs it, up to the next cause.
        let all = lines.len();
        let mut places = false;
        lines.retain(|line| {
            places = !line.starts_with('>')
                && (places
                    || line == "Searched in the following locations:"
                    || line == "Required by:");
            !places
        });
        lines.truncate(12);
        left_out += all - lines.len();
        rows.extend(lines.iter().map(|cause| clip(cause, LINE_CLIP)));
    }
    if left_out > 0 {
        let more = crate::search::plural(left_out, "more line");
        totals.push(format!("… {more} on what went wrong in the log"));
    }
    if warnings_fail {
        // Last, as there can be many of them, and a failed test must not go for them.
        const WARNINGS: usize = 10;
        if warnings.len() > WARNINGS {
            let more = crate::search::plural(warnings.len() - WARNINGS, "more warning");
            totals.push(format!("… {more} in the log"));
        }
        warnings.truncate(WARNINGS);
        rows.append(&mut warnings);
    }
    if rows.is_empty() {
        return None;
    }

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

/// The totals that Surefire and Failsafe print for each module, added up.
#[derive(Default)]
struct Surefire {
    totals: usize,
    /// Tests, failures, errors, skipped and flakes.
    counts: [usize; 5],
}

impl Surefire {
    fn add(&mut self, found: &regex::Captures<'_>) -> Option<()> {
        for (sum, count) in self.counts.iter_mut().zip(1..) {
            *sum += match found.get(count) {
                Some(count) => count.as_str().parse::<usize>().ok()?,
                None => 0,
            };
        }
        self.totals += 1;
        Some(())
    }

    fn failed(&self) -> usize {
        self.counts[1] + self.counts[2]
    }

    fn text(&self) -> Option<String> {
        let [tests, failures, errors, skipped, flakes] = self.counts;
        let mut text = format!(
            "Tests run: {tests}, Failures: {failures}, Errors: {errors}, Skipped: {skipped}"
        );
        if flakes > 0 {
            text += &format!(", Flakes: {flakes}");
        }
        if self.totals > 1 {
            text += &format!(" (sum of {} totals)", self.totals);
        }
        (self.totals > 0).then_some(text)
    }
}

/// A failed test in the `Results:` of Surefire.
struct SurefireItem {
    kind: &'static str,
    text: String,
    /// The lines added to the first one.
    lines: usize,
    /// With reruns, the runs listed below the name.
    runs: Option<usize>,
}

impl SurefireItem {
    fn new(kind: &'static str, text: &str, runs: Option<usize>) -> Self {
        Self {
            kind,
            text: text.to_owned(),
            lines: 0,
            runs,
        }
    }

    fn row(&self) -> String {
        clip(&format!("{} {}", self.kind, self.text), LINE_CLIP)
    }
}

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
        // `[WARNING]` when a test was skipped.
        Regex::new(concat!(
            r"^\[(?:INFO|ERROR|WARNING)\] Tests run: (\d+), Failures: (\d+), Errors: (\d+), ",
            r"Skipped: (\d+)(?:, Flakes: (\d+))?$",
        ))
        .expect("mvn surefire total")
    });

    if !failed {
        let mut surefire = Surefire::default();
        let mut total_time: Option<String> = None;
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            if !line.starts_with("[INFO]") && !line.starts_with("[WARNING] Tests run: ") {
                return None;
            }
            if let Some(c) = surefire_total_re.captures(line) {
                surefire.add(&c)?;
                if surefire.failed() != 0 {
                    return None;
                }
            } else if let Some(c) = time_re.captures(line) {
                total_time = Some(c[1].trim().to_owned());
            }
        }
        let mut out = Vec::new();
        out.extend(surefire.text());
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
        // Surefire 2 has no `--`.
        Regex::new(r"^\[ERROR\] (\S.*?)\s+(?:--\s+)?Time elapsed: .+? <<< (FAILURE|ERROR)!$")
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
    let mut surefire_items: Vec<SurefireItem> = Vec::new();
    let mut surefire_cases: Vec<String> = Vec::new();
    let mut other_errors: Vec<String> = Vec::new();
    let mut seen_other: HashSet<String> = HashSet::new();
    let mut goal_errors: Vec<String> = Vec::new();
    let mut surefire_total = Surefire::default();
    let mut total_time: Option<String> = None;
    let mut javac_claimed: Option<usize> = None;

    let mut in_results = false;
    let mut result_kind: Option<&'static str> = None;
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
            surefire_total.add(&c)?;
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
            // Surefire 3 leaves a space at the end.
            if line.trim_end() == "[ERROR] Failures:" {
                result_kind = Some("FAIL");
                continue;
            }
            if line.trim_end() == "[ERROR] Errors:" {
                result_kind = Some("ERROR");
                continue;
            }
            // A test that passed in a later run.
            if line.trim_end() == "[WARNING] Flakes:" {
                result_kind = Some("FLAKY");
                continue;
            }
            if let Some(kind) = result_kind {
                if let Some(c) = item_re.captures(line) {
                    let text = c[1].trim();
                    match (surefire_items.last_mut(), text.strip_prefix("Run ")) {
                        // The runs of the test that is named above them; one says enough.
                        (
                            Some(SurefireItem {
                                text: named,
                                runs: Some(runs),
                                ..
                            }),
                            Some(run),
                        ) => {
                            *runs += 1;
                            if *runs == 1 {
                                let run = run.split_once(": ").map_or(run, |(_, text)| text);
                                *named = run.to_owned();
                            }
                        }
                        _ => surefire_items.push(SurefireItem::new(kind, text, None)),
                    }
                    continue;
                }
                let unmarked = ["[INFO]", "[ERROR]", "[WARNING]"]
                    .iter()
                    .all(|mark| !line.starts_with(mark));
                // A message of several lines goes on without a mark.
                if let (true, Some(item)) = (unmarked, surefire_items.last_mut()) {
                    if item.lines < 3 && item.runs.is_none_or(|runs| runs == 1) {
                        item.lines += 1;
                        item.text.push(' ');
                        item.text.push_str(line.trim());
                    }
                    continue;
                }
                let name = line
                    .strip_prefix("[ERROR] ")
                    .or_else(|| line.strip_prefix("[WARNING] "));
                if let Some(name) = name.filter(|name| !name.trim().is_empty()) {
                    surefire_items.push(SurefireItem::new(kind, name.trim(), Some(0)));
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
                if body.starts_with("Failed to execute goal ") {
                    goal_errors.push(clipped.clone());
                }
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

    let (flaky, failed): (Vec<_>, Vec<_>) = surefire_items
        .into_iter()
        .partition(|item| item.kind == "FLAKY");
    let sf_failures = if failed.is_empty() {
        surefire_cases
    } else {
        failed.iter().map(SurefireItem::row).collect()
    };
    if surefire_total.failed() > 0 && sf_failures.len() != surefire_total.failed() {
        return None;
    }

    let mut rows: Vec<String> = Vec::new();
    rows.extend(compile_errors);
    rows.extend(sf_failures);
    // One module that failed for the reason above needs no line of its own.
    let explained = |error: &String| {
        ["There are test failures", "Compilation failure"]
            .iter()
            .any(|reason| error.contains(reason))
    };
    if rows.is_empty() {
        rows = other_errors;
    } else if goal_errors.len() > 1 || !goal_errors.iter().all(explained) {
        rows.append(&mut goal_errors);
    }
    if rows.is_empty() {
        return None;
    }
    rows.extend(flaky.iter().map(SurefireItem::row));

    let mut totals: Vec<String> = Vec::new();
    totals.extend(surefire_total.text());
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
