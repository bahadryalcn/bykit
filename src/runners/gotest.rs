use super::*;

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
pub(super) fn gotest(lines: &[&str], code: i32, limit: usize) -> Option<String> {
    static PKG: OnceLock<Regex> = OnceLock::new();
    static RESULT: OnceLock<Regex> = OnceLock::new();
    static EVENT: OnceLock<Regex> = OnceLock::new();
    static NOISE: OnceLock<Regex> = OnceLock::new();
    // Compiling the patterns costs more than reading a short log: a first line that none of the
    // rules below can take stops first. Indented output needs a test above it.
    const STARTS: [&str; 11] = [
        "# ",
        "panic: ",
        "ok",
        "FAIL",
        "?",
        "=== ",
        "PASS",
        "exit status ",
        "go: downloading ",
        "coverage: ",
        "\t",
    ];
    let first = lines.iter().find(|l| !l.trim().is_empty())?;
    if !STARTS.iter().any(|start| first.starts_with(start))
        && !first.trim_start().starts_with("--- ")
    {
        return None;
    }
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
