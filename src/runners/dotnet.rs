use super::*;

/// `dotnet build` (MSBuild) and `dotnet test` (VSTest), recognised from their summary lines.
/// Every diagnostic or failing test must reconcile with the reported counts, the exit code
/// must agree and no unknown lines may appear outside failing test blocks.
pub(super) fn dotnet(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    let has_vstest = lines.iter().any(|l| {
        l.starts_with("Passed!  - ")
            || l.starts_with("Failed!  - ")
            || l.starts_with("Passed! - ")
            || l.starts_with("Failed! - ")
    });
    if has_vstest {
        return dotnet_test(lines, code, limit);
    }
    if lines
        .iter()
        .any(|l| *l == "Build succeeded." || *l == "Build FAILED.")
    {
        return dotnet_build(lines, code, limit);
    }
    None
}

struct MsbuildDiag {
    file: String,
    loc: String,
    is_error: bool,
    code: String,
    msg: String,
}

/// `FILE(LINE,COLUMN): error CODE: TEXT [PROJECT]`. The codes of analyzers such as `xUnit2020`
/// have small letters.
fn file_diag() -> &'static Regex {
    static FILE_DIAG: OnceLock<Regex> = OnceLock::new();
    FILE_DIAG.get_or_init(|| {
        Regex::new(concat!(
            r"^\s*(.+?)\((\d+),(\d+)(?:,\d+,\d+)?\): (error|warning) ([A-Za-z]\w*\d+): ",
            r"(.+?)(?:\s+\[[^\]]+\.[a-zA-Z]*proj\])?$",
        ))
        .expect("msbuild file diag")
    })
}

fn dotnet_build(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static TOOL_DIAG: OnceLock<Regex> = OnceLock::new();
    static WARNINGS: OnceLock<Regex> = OnceLock::new();
    static ERRORS: OnceLock<Regex> = OnceLock::new();
    static NOISE: OnceLock<Regex> = OnceLock::new();

    let mut status_at: Option<(usize, bool)> = None;
    for (i, line) in lines.iter().enumerate() {
        if *line == "Build succeeded." || *line == "Build FAILED." {
            if status_at.is_some() {
                return None;
            }
            status_at = Some((i, *line == "Build FAILED."));
        }
    }
    let (status_idx, failed) = status_at?;
    if failed != (code != 0) {
        return None;
    }

    let file_diag = file_diag();
    let tool_diag = TOOL_DIAG.get_or_init(|| {
        Regex::new(concat!(
            r"^\s*(.+?)\s*:\s*(error|warning) ([A-Z][A-Z0-9]*\d+): ",
            r"(.+?)(?:\s+\[[^\]]+\.[a-zA-Z]*proj\])?$",
        ))
        .expect("msbuild tool diag")
    });
    let warnings_re =
        WARNINGS.get_or_init(|| Regex::new(r"^\s+(\d+) Warning\(s\)$").expect("msbuild warnings"));
    let errors_re =
        ERRORS.get_or_init(|| Regex::new(r"^\s+(\d+) Error\(s\)$").expect("msbuild errors"));
    let noise_re = NOISE.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:\s*$|MSBuild version |Microsoft \(R\) Build Engine",
            r"|Copyright \([cC]\) Microsoft Corporation",
            r"|\s*Determining projects to restore\.\.\.",
            r"|\s*All projects are up-to-date for restore\.",
            r"|\s*Restored .+",
            r"|\s*Nothing to do\. None of the projects specified contain packages to restore\.",
            r"|\s*\S.* -> \S.*",
            r"|Time Elapsed [\d:.]+$)",
        ))
        .expect("msbuild noise")
    });

    let mut before_diags: Vec<MsbuildDiag> = Vec::new();
    let mut after_diags: Vec<MsbuildDiag> = Vec::new();
    let mut want_warnings: Option<usize> = None;
    let mut want_errors: Option<usize> = None;

    for (i, line) in lines.iter().enumerate() {
        if i == status_idx || line.trim().is_empty() {
            continue;
        }
        if i > status_idx {
            if let Some(c) = warnings_re.captures(line) {
                if want_warnings.replace(c[1].parse().ok()?).is_some() {
                    return None;
                }
                continue;
            }
            if let Some(c) = errors_re.captures(line) {
                if want_errors.replace(c[1].parse().ok()?).is_some() {
                    return None;
                }
                continue;
            }
        }
        if let Some(c) = file_diag.captures(line) {
            let entry = MsbuildDiag {
                file: c[1].trim().to_owned(),
                loc: format!("{}:{}", &c[2], &c[3]),
                is_error: &c[4] == "error",
                code: c[5].to_owned(),
                msg: c[6].trim().to_owned(),
            };
            if i < status_idx {
                before_diags.push(entry);
            } else {
                after_diags.push(entry);
            }
            continue;
        }
        if let Some(c) = tool_diag.captures(line) {
            let target = c[1].trim();
            let entry = MsbuildDiag {
                file: if target.eq_ignore_ascii_case("CSC")
                    || target.eq_ignore_ascii_case("MSBUILD")
                {
                    String::new()
                } else {
                    target.to_owned()
                },
                loc: String::new(),
                is_error: &c[2] == "error",
                code: c[3].to_owned(),
                msg: c[4].trim().to_owned(),
            };
            if i < status_idx {
                before_diags.push(entry);
            } else {
                after_diags.push(entry);
            }
            continue;
        }
        if noise_re.is_match(line) {
            continue;
        }
        return None;
    }

    let want_warnings = want_warnings?;
    let want_errors = want_errors?;
    if failed && want_errors == 0 {
        return None;
    }
    if !failed && want_errors > 0 {
        return None;
    }

    let cwd = std::env::current_dir().ok();
    let format_list = |items: &[&MsbuildDiag]| -> Vec<String> {
        let mut rows = Vec::with_capacity(items.len());
        for (idx, d) in items.iter().enumerate() {
            if d.file.is_empty() {
                rows.push(clip(&format!("{} {}", d.code, d.msg), LINE_CLIP));
                continue;
            }
            let rel = cwd
                .as_deref()
                .map_or_else(|| d.file.clone(), |base| relative_to(&d.file, base));
            let first = idx == 0 || items[idx - 1].file != d.file;
            let alone = first && items.get(idx + 1).is_none_or(|next| next.file != d.file);
            if alone {
                let row = if d.loc.is_empty() {
                    format!("{rel} {} {}", d.code, d.msg)
                } else {
                    format!("{rel}:{} {} {}", d.loc, d.code, d.msg)
                };
                rows.push(clip(&row, LINE_CLIP));
            } else {
                let body = if d.loc.is_empty() {
                    format!("{} {}", d.code, d.msg)
                } else {
                    format!("{} {} {}", d.loc, d.code, d.msg)
                };
                let body = clip(&body, LINE_CLIP);
                if first {
                    rows.push(format!("{rel}\n  {body}"));
                } else {
                    rows.push(format!("  {body}"));
                }
            }
        }
        rows
    };

    if !failed {
        let total = format!("Build succeeded. ({want_warnings} Warning(s), 0 Error(s))");
        if want_warnings == 0 {
            if !before_diags.is_empty() || !after_diags.is_empty() {
                return None;
            }
            return Some(format!("{total}\n"));
        }
        let after_warns: Vec<&MsbuildDiag> = after_diags.iter().filter(|d| !d.is_error).collect();
        let chosen = if after_warns.is_empty() {
            before_diags
                .iter()
                .filter(|d| !d.is_error)
                .collect::<Vec<_>>()
        } else {
            after_warns
        };
        if chosen.len() != want_warnings {
            return None;
        }
        let rows = format_list(&chosen);
        return Some(assemble(rows, &[total], limit, "warning"));
    }

    let after_errs: Vec<&MsbuildDiag> = after_diags.iter().filter(|d| d.is_error).collect();
    let chosen = if after_errs.is_empty() {
        before_diags
            .iter()
            .filter(|d| d.is_error)
            .collect::<Vec<_>>()
    } else {
        after_errs
    };
    if chosen.len() != want_errors {
        return None;
    }
    let rows = format_list(&chosen);
    let total = format!("Build FAILED. ({want_warnings} Warning(s), {want_errors} Error(s))");
    Some(assemble(rows, &[total], limit, "error"))
}

struct FailedTest {
    name: String,
    messages: Vec<String>,
    user_frame: Option<String>,
    any_frame: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TestSection {
    None,
    ErrorMessage,
    StackTrace,
    Output,
}

fn dotnet_test(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static SUMMARY: OnceLock<Regex> = OnceLock::new();
    static FAILED_TEST: OnceLock<Regex> = OnceLock::new();
    static FRAME: OnceLock<Regex> = OnceLock::new();
    static NOISE: OnceLock<Regex> = OnceLock::new();

    let summary_re = SUMMARY.get_or_init(|| {
        Regex::new(concat!(
            r"^(Passed!|Failed!)\s+-\s+Failed:\s+(\d+),\s+Passed:\s+(\d+),",
            r"\s+Skipped:\s+(\d+),\s+Total:\s+(\d+)(?:,\s+Duration:\s+(.+))?$",
        ))
        .expect("vstest summary")
    });
    let failed_re = FAILED_TEST.get_or_init(|| {
        Regex::new(concat!(
            r"^  Failed\s+(\S.*?)",
            r"(?:\s+(\[(?:<\s*)?\d+(?:\.\d+)?\s*(?:ms|s|m|h)(?:\s+\d+\s*(?:ms|s))?\]))?$",
        ))
        .expect("vstest failed test")
    });
    let frame_re = FRAME.get_or_init(|| {
        // NUnit numbers a frame of its own: `1)    at Tests.Total() in ...`.
        Regex::new(r"^(?:\d+\))?\s+at\s+(.+?)\s+in\s+(.+?):line\s+(\d+)\s*$")
            .expect("vstest stack frame")
    });
    let noise_re = NOISE.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:\s*$|MSBuild version |Microsoft \(R\) Build Engine",
            r"|Microsoft \(R\) Test Execution Command Line Tool",
            // Test projects that run at the same time can print it twice on one line.
            r"|(?:VSTest version [\d.]+ \([^)]*\))+$",
            r"|Copyright \([cC]\) Microsoft Corporation",
            r"|\s*Determining projects to restore\.\.\.",
            r"|\s*All projects are up-to-date for restore\.",
            r"|\s*Restored .+",
            r"|\s*Nothing to do\. None of the projects specified contain packages to restore\.",
            r"|\s*\S.* -> \S.*",
            r"|Test run for ",
            r"|Starting test execution, please wait\.\.\.",
            r"|A total of \d+ test files? matched the specified pattern\.",
            r"|Results File: ",
            r"|Additionally, path to test adapters",
            r"|Test Run (?:Successful|Failed)\.",
            r"|Total tests: \d+|\s+(?:Passed|Failed|Skipped): \d+|Total time: ",
            r"|\s+(?:Passed|Skipped)\s+\S",
            // xUnit names a test before its own block says why it failed.
            r"|\[xUnit\.net [\d:.]+\]\s+(?:\S.* \[(?:FAIL|SKIP)\]|\[Test .+ Cleanup Failure .+|(?:Discover|Start|Finish)\S+ .+)$",
            r"|Build succeeded\.|\s+0 Warning\(s\)|\s+0 Error\(s\)|Time Elapsed )",
        ))
        .expect("vstest noise")
    });

    let cwd = std::env::current_dir().ok();
    let mut summaries: Vec<String> = Vec::new();
    let mut tests: Vec<FailedTest> = Vec::new();
    let (mut sum_failed, mut sum_total) = (0usize, 0usize);
    // A project that does not compile stops only its own tests.
    let mut errors: Vec<String> = Vec::new();
    let mut warnings: HashSet<&str> = HashSet::new();
    let mut in_test = false;
    let mut section = TestSection::None;

    let is_framework_frame = |method: &str| {
        [
            "System.",
            "Microsoft.",
            "Xunit.",
            "NUnit.",
            "Assert.",
            "FluentAssertions.",
        ]
        .iter()
        .any(|prefix| method.starts_with(prefix))
    };

    let ends_test_block = |line: &str| {
        line.starts_with("Test run for ")
            || line.starts_with("Results File: ")
            || line.starts_with("Test Run ")
            || line.starts_with("Total tests: ")
            || line.starts_with("Time Elapsed ")
            || line.starts_with("  Passed ")
            || line.starts_with("  Skipped ")
    };

    for line in lines {
        if line.starts_with("[xUnit.net ") && noise_re.is_match(line) {
            continue;
        }
        if let Some(c) = summary_re.captures(line) {
            let is_failed = &c[1] == "Failed!";
            let f: usize = c[2].parse().ok()?;
            let p: usize = c[3].parse().ok()?;
            let s: usize = c[4].parse().ok()?;
            let t: usize = c[5].parse().ok()?;
            if is_failed != (f > 0) {
                return None;
            }
            sum_failed += f;
            sum_total += t;
            let status = &c[1];
            let compact = match c.get(6) {
                Some(dur) => format!(
                    "{status} - Failed: {f}, Passed: {p}, Skipped: {s}, Total: {t}, Duration: {}",
                    dur.as_str().trim()
                ),
                None => format!("{status} - Failed: {f}, Passed: {p}, Skipped: {s}, Total: {t}"),
            };
            summaries.push(compact);
            in_test = false;
            section = TestSection::None;
            continue;
        }
        if let Some(c) = failed_re.captures(line) {
            let name = c[1].trim();
            let has_duration = c.get(2).is_some();
            if !(in_test
                && section == TestSection::ErrorMessage
                && !has_duration
                && name.contains(' '))
            {
                tests.push(FailedTest {
                    name: name.to_owned(),
                    messages: Vec::new(),
                    user_frame: None,
                    any_frame: None,
                });
                in_test = true;
                section = TestSection::None;
                continue;
            }
        }
        if in_test {
            let trimmed = line.trim();
            if trimmed == "Error Message:" {
                section = TestSection::ErrorMessage;
                continue;
            }
            if trimmed == "Stack Trace:" {
                section = TestSection::StackTrace;
                continue;
            }
            if trimmed == "Standard Output Messages:" || trimmed == "Standard Error Messages:" {
                section = TestSection::Output;
                continue;
            }
            if trimmed.is_empty() {
                continue;
            }
            if ends_test_block(line) {
                in_test = false;
                section = TestSection::None;
                continue;
            }
            match section {
                TestSection::ErrorMessage => {
                    let cur = tests.last_mut()?;
                    // xUnit points at the place in the values: `↓ (pos 0)`.
                    let pointer = trimmed.starts_with(['↓', '↑']);
                    let value = ["Expected:", "Actual:", "But was:"]
                        .iter()
                        .any(|label| trimmed.starts_with(label));
                    if !pointer && cur.messages.len() < if value { 5 } else { 3 } {
                        cur.messages.push(trimmed.to_owned());
                    }
                    continue;
                }
                TestSection::StackTrace => {
                    if !line.starts_with([' ', '\t']) && !frame_re.is_match(line) {
                        return None;
                    }
                    if let Some(c) = frame_re.captures(line) {
                        let cur = tests.last_mut()?;
                        let rel = cwd.as_deref().map_or_else(
                            || c[2].trim().to_owned(),
                            |b| relative_to(c[2].trim(), b),
                        );
                        let loc = format!("{rel}:{}", &c[3]);
                        if cur.any_frame.is_none() {
                            cur.any_frame = Some(loc.clone());
                        }
                        if cur.user_frame.is_none() && !is_framework_frame(&c[1]) {
                            cur.user_frame = Some(loc);
                        }
                    }
                    continue;
                }
                TestSection::Output => {
                    continue;
                }
                TestSection::None => {
                    return None;
                }
            }
        }
        if line.trim().is_empty() || noise_re.is_match(line) {
            continue;
        }
        if let Some(c) = file_diag().captures(line) {
            if &c[4] == "warning" {
                warnings.insert(line.trim());
                continue;
            }
            let file = c[1].trim();
            let file = cwd
                .as_deref()
                .map_or_else(|| file.to_owned(), |base| relative_to(file, base));
            let row = format!("{file}:{}:{} {} {}", &c[2], &c[3], &c[5], c[6].trim());
            let row = clip(&row, LINE_CLIP);
            if !errors.contains(&row) {
                errors.push(row);
            }
            continue;
        }
        return None;
    }

    if summaries.is_empty()
        || sum_total == 0
        || (sum_failed > 0 || !errors.is_empty()) != (code != 0)
        || tests.len() != sum_failed
    {
        return None;
    }
    if !warnings.is_empty() {
        let count = crate::search::plural(warnings.len(), "build warning");
        summaries.push(format!("{count} in the log"));
    }
    if sum_failed == 0 && errors.is_empty() {
        return Some(summaries.join("\n") + "\n");
    }
    let noun = if errors.is_empty() {
        "failed test"
    } else {
        "failure"
    };

    let failures = tests.into_iter().map(|t| {
        let loc = t
            .user_frame
            .or(t.any_frame)
            .map(|f| format!(" ({f})"))
            .unwrap_or_default();
        let head = format!("FAIL {}{loc}", t.name);
        let full = if t.messages.is_empty() {
            head
        } else {
            format!("{head}: {}", t.messages.join(" | "))
        };
        clip(&full, LINE_CLIP)
    });
    errors.extend(failures);
    Some(assemble(errors, &summaries, limit, noun))
}
