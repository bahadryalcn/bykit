//! `check` with several names: one result and one log for each check, and one output budget
//! that all of them share.

use crate::{
    config::Config,
    input, names, process,
    stats::{self, RunOutput},
    Error, Result,
};

pub struct Options {
    /// Go on after a failed check.
    pub keep_going: bool,
    pub timeout: u64,
    pub grace: Option<u64>,
    pub budget: usize,
    pub all: bool,
    pub json: bool,
}

/// Output of a failed check that would get fewer characters than this is left out.
const MIN_DETAIL: usize = 40;

struct Outcome<'a> {
    name: &'a str,
    code: i32,
    reason: Option<&'static str>,
    /// What follows `exit: ` in the footer of the run (`1`, `124 (deadline exceeded)`), or the
    /// code if the run has no such line.
    exit: String,
    log: Option<String>,
    /// What a failed check printed, without its footer.
    detail: String,
}

impl<'a> Outcome<'a> {
    fn new(name: &'a str, result: Result<String>) -> Self {
        let (text, code, reason) = match result {
            Ok(text) => (text, 0, None),
            Err(error) => {
                let reason = error
                    .reason
                    .or_else(|| stats::reason("check", &error.message));
                (error.message, error.code, reason)
            }
        };
        let (body, log, tail) = split_footer(&text);
        let (exit, hint) = tail.split_once('\n').unwrap_or((tail, ""));
        let exit = exit
            .strip_prefix("exit: ")
            .map_or_else(|| code.to_string(), str::to_owned);
        let detail = if code == 0 {
            String::new()
        } else if log.is_some() {
            let mut detail = body.trim_end().to_owned();
            if !hint.is_empty() {
                if !detail.is_empty() {
                    detail.push('\n');
                }
                detail.push_str(hint.trim_end());
            }
            detail
        } else {
            // It never started, so there is no footer: the whole text is the message.
            text.trim_end().to_owned()
        };
        Self {
            name,
            code,
            reason,
            exit,
            log: log.map(str::to_owned),
            detail,
        }
    }

    fn failed(&self) -> bool {
        self.code != 0
    }
}

/// Splits the text of one `process::run` into what comes before the `log:` line, the log path
/// and what follows that line (the `exit:` line and a hint). Without a `log:` line it is the
/// whole text.
fn split_footer(text: &str) -> (&str, Option<&str>, &str) {
    let end = text.rfind("\nexit: ").map_or(text.len(), |at| at + 1);
    let Some(start) = text[..end]
        .rfind("\nlog: ")
        .map(|at| at + 1)
        .or_else(|| text.starts_with("log: ").then_some(0))
    else {
        return (text, None, "");
    };
    let line_end = text[start..].find('\n').map_or(text.len(), |at| start + at);
    (
        &text[..start],
        Some(&text[start + "log: ".len()..line_end]),
        text[line_end..].strip_prefix('\n').unwrap_or(""),
    )
}

/// An error of a run that never started, such as a bad `--timeout`: it has no log.
fn is_usage_error(error: &Error) -> bool {
    error.code == 2 && split_footer(&error.message).1.is_none()
}

/// Runs the named checks one after another, in the given order. Every name is looked up first,
/// so an unknown or repeated name is refused before any check starts. Fails with the exit code
/// of the first failed check.
///
/// Stats get one record for the call: the log sizes of all checks that started added up, and
/// the output kind of the first failed check (else of the first check).
pub fn run(
    config: &Config,
    names: &[String],
    options: &Options,
    run_output: &mut Option<RunOutput>,
) -> Result<String> {
    let mut commands = Vec::with_capacity(names.len());
    for (index, name) in names.iter().enumerate() {
        let command = config.check(name)?;
        if names[..index].contains(name) {
            return Err(Error {
                reason: Some("usage"),
                ..input(format!("check given twice: {name}"))
            });
        }
        if command.first().is_none_or(String::is_empty) {
            return Err(input(format!("check {name}: empty command")));
        }
        commands.push(command);
    }
    let mut done: Vec<Outcome> = Vec::new();
    let mut measured: Option<RunOutput> = None;
    let mut kind_of_failure = false;
    for (name, command) in names.iter().zip(commands) {
        let mut one = None;
        let result = process::run_with_format(
            command,
            options.timeout,
            options.grace,
            options.budget,
            options.all,
            false,
            &mut one,
        );
        // A usage error of the first check (bad `--timeout` or `--grace`) is the same for
        // all of them and is reported as it is, like for a single check.
        if let Err(error) = &result {
            if done.is_empty() && is_usage_error(error) {
                return result;
            }
        }
        let outcome = Outcome::new(name, result);
        if let Some(one) = one {
            let total = measured.get_or_insert(RunOutput {
                raw_bytes: 0,
                summary_kind: one.summary_kind,
            });
            total.raw_bytes = total.raw_bytes.saturating_add(one.raw_bytes);
            if outcome.failed() && !kind_of_failure {
                total.summary_kind = one.summary_kind;
                kind_of_failure = true;
            }
        }
        // After a signal to bykit no further check starts, also with `--keep-going`.
        let interrupted = crate::signals::received().is_some();
        let stop = (outcome.failed() && !options.keep_going) || interrupted;
        done.push(outcome);
        if stop {
            break;
        }
    }
    *run_output = measured;
    let skipped: Vec<&str> = names[done.len()..].iter().map(String::as_str).collect();
    let text = render(&done, &skipped, options, &config.warning);
    match done.iter().find(|outcome| outcome.failed()) {
        None => Ok(text),
        Some(first) => Err(Error {
            message: text,
            code: first.code,
            reason: first.reason,
            phase: None,
        }),
    }
}

/// What `check --changed` runs and leaves out.
#[derive(Debug, Default, PartialEq)]
pub struct Selection {
    /// Checks to run, in order.
    pub run: Vec<String>,
    /// Checks left out, each with the reason.
    pub skipped: Vec<(String, &'static str)>,
    /// Number of changed files found.
    pub changed: usize,
}

impl Selection {
    /// The lines printed above the results of the checks that run.
    pub fn header(&self) -> String {
        let mut text = format!(
            "changed: {} file{}\n",
            self.changed,
            if self.changed == 1 { "" } else { "s" }
        );
        for (name, why) in &self.skipped {
            text.push_str(&format!("{name}: skipped ({why})\n"));
        }
        if self.run.is_empty() {
            text.push_str("checks: none to run\n");
        }
        text
    }
}

const UNCHANGED: &str = "no changed file matches its paths";
const NO_PATHS: &str = "no paths set";

/// `check --changed`: the given checks, or all configured ones, that `paths` ties to a changed
/// file. When none of them sets `paths`, all of them run.
pub fn select_changed(config: &Config, names: &[String]) -> Result<Selection> {
    if config.checks.is_empty() {
        return Err(input(
            "check --changed: no checks are configured (`checks` in bykit.json)",
        ));
    }
    let candidates: Vec<String> = if names.is_empty() {
        config.checks.keys().cloned().collect()
    } else {
        for name in names {
            config.check(name)?;
        }
        names.to_vec()
    };
    let entry = |name: &str| &config.checks[name];
    let root = match &config.project_dir {
        Some(dir) => dir.clone(),
        None => std::env::current_dir()?,
    };
    let changed = changed_files(&root)?;
    let mut selection = Selection {
        changed: changed.len(),
        ..Selection::default()
    };
    if candidates.iter().all(|name| entry(name).paths.is_empty()) {
        selection.run = candidates;
        return Ok(selection);
    }
    for name in candidates {
        let paths = &entry(&name).paths;
        if paths.is_empty() {
            selection.skipped.push((name, NO_PATHS));
            continue;
        }
        let set = glob_set(&name, paths)?;
        if changed
            .iter()
            .any(|file| set.is_match(&*names::composed(file)))
        {
            selection.run.push(name);
        } else {
            selection.skipped.push((name, UNCHANGED));
        }
    }
    Ok(selection)
}

/// The patterns of one check. `src` and `src/` also match everything below `src`; a pattern
/// without `/` matches in any directory, like in .gitignore. They are composed (NFC), and so
/// must be the names they are matched against.
fn glob_set(name: &str, paths: &[String]) -> Result<globset::GlobSet> {
    let mut builder = globset::GlobSetBuilder::new();
    for path in paths {
        let path = names::composed(path);
        let path = path.trim().trim_start_matches("./").trim_end_matches('/');
        let mut patterns = vec![path.to_owned()];
        if !path.ends_with("**") {
            patterns.push(format!("{path}/**"));
        }
        if !path.contains('/') {
            let anywhere: Vec<String> = patterns.iter().map(|p| format!("**/{p}")).collect();
            patterns.extend(anywhere);
        }
        for pattern in patterns {
            let glob = globset::GlobBuilder::new(&pattern)
                .literal_separator(true)
                .build()
                .map_err(|e| input(format!("checks.{name}.paths: {e}")))?;
            builder.add(glob);
        }
    }
    builder
        .build()
        .map_err(|e| input(format!("checks.{name}.paths: {e}")))
}

/// Files that differ from HEAD, staged or not, and untracked files that are not ignored, as
/// paths relative to `root` with `/`. Files outside `root` are left out.
fn changed_files(root: &std::path::Path) -> Result<Vec<String>> {
    let dir = root.to_string_lossy().into_owned();
    let run = |args: &[&str]| -> Result<String> {
        let mut all = vec!["-C".to_owned(), dir.clone()];
        all.extend(args.iter().map(|arg| (*arg).to_owned()));
        process::git(&all)
            .map(|captured| captured.text)
            .map_err(|e| Error {
                message: format!("check --changed needs git: {}", e.message.trim_end()),
                ..e
            })
    };
    let mut files = std::collections::BTreeSet::new();
    for args in [
        &[
            "diff",
            "--cached",
            "--name-only",
            "--no-renames",
            "--relative",
            "-z",
        ][..],
        &["diff", "--name-only", "--no-renames", "--relative", "-z"][..],
        &["ls-files", "--others", "--exclude-standard", "-z"][..],
    ] {
        for file in run(args)?.split('\0') {
            let file = file.trim_matches(['\r', '\n']);
            if !file.is_empty() {
                files.insert(file.replace('\\', "/"));
            }
        }
    }
    Ok(files.into_iter().collect())
}

/// Whether `main` prints the whole text within the limit. With `--json`, the wrapper counts,
/// too.
fn fits(text: &str, limit: usize, json: bool) -> bool {
    let rendered = crate::paging::render_plain(text, limit, json);
    rendered.saved == 0 && rendered.chars <= limit
}

/// The report of the call. The lines of all checks come first and are kept whole; what is
/// left of the budget is divided between the failed checks by one limit for each of them, so
/// a short output leaves its room to the others and none can use up all of it.
fn render(done: &[Outcome], skipped: &[&str], options: &Options, warning: &str) -> String {
    let limit = if options.all {
        usize::MAX
    } else {
        options.budget
    };
    // main prepends this warning to either result before encoding it.
    let fits = |text: &str| {
        if warning.is_empty() {
            fits(text, limit, options.json)
        } else {
            fits(&format!("{warning}\n{text}"), limit, options.json)
        }
    };
    let longest = done
        .iter()
        .map(|outcome| outcome.detail.chars().count())
        .max()
        .unwrap_or(0);
    let full = build(done, skipped, longest, false);
    if fits(&full) {
        return full;
    }
    let (mut low, mut high) = (0, longest);
    while low < high {
        let middle = low + (high - low).div_ceil(2);
        if fits(&build(done, skipped, middle, false)) {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    let text = build(done, skipped, if low < MIN_DETAIL { 0 } else { low }, false);
    if fits(&text) {
        text
    } else {
        // Not even the lines fit: exit codes before log paths.
        build(done, skipped, 0, true)
    }
}

/// `cap` is the most characters of the output of one failed check; 0 leaves the output out.
/// `compact` leaves out the summary row and the log paths.
fn build(done: &[Outcome], skipped: &[&str], cap: usize, compact: bool) -> String {
    let mut text = String::new();
    if !compact {
        let failed = done.iter().filter(|outcome| outcome.failed()).count();
        let mut parts = Vec::new();
        if done.len() > failed {
            parts.push(format!("{} passed", done.len() - failed));
        }
        if failed > 0 {
            parts.push(format!("{failed} failed"));
        }
        if !skipped.is_empty() {
            parts.push(format!("{} not run", skipped.len()));
        }
        text = format!("checks: {}", parts.join(", "));
        if cap == 0 && done.iter().any(|outcome| !outcome.detail.is_empty()) {
            text.push_str(" (output left out, see the logs)");
        }
        text.push('\n');
    }
    for outcome in done {
        text.push_str(&format!("{}: exit {}", outcome.name, outcome.exit));
        if let Some(log) = outcome.log.as_ref().filter(|_| !compact) {
            text.push_str(&format!("  log: {log}"));
        }
        text.push('\n');
    }
    for name in skipped {
        text.push_str(&format!("{name}: not run\n"));
    }
    if cap > 0 {
        for outcome in done.iter().filter(|outcome| !outcome.detail.is_empty()) {
            text.push_str(&format!(
                "\n== {} ==\n{}\n",
                outcome.name,
                shrink(&outcome.detail, cap)
            ));
        }
    }
    text.truncate(text.trim_end().len());
    text
}

/// At most `limit` characters of `text`: its first lines and its last lines, which carry the
/// diagnostics and the totals, with `…` between them.
fn shrink(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let lines: Vec<&str> = text.lines().collect();
    let room = limit.saturating_sub(2);
    let (mut head, mut used) = (0, 0);
    while head < lines.len() {
        let cost = lines[head].chars().count() + 1;
        if used + cost > room * 3 / 5 {
            break;
        }
        used += cost;
        head += 1;
    }
    let mut tail = lines.len();
    while tail > head {
        let cost = lines[tail - 1].chars().count() + 1;
        if used + cost > room {
            break;
        }
        used += cost;
        tail -= 1;
    }
    if head == 0 && tail == lines.len() {
        // Not even one line fits.
        let mut cut: String = text.chars().take(limit.saturating_sub(1)).collect();
        cut.push('…');
        return cut;
    }
    let mut out = String::new();
    for line in &lines[..head] {
        out.push_str(line);
        out.push('\n');
    }
    out.push('…');
    for line in &lines[tail..] {
        out.push('\n');
        out.push_str(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failed(name: &str, detail: String) -> Outcome<'_> {
        Outcome {
            name,
            code: 1,
            reason: None,
            exit: "1".into(),
            log: Some(format!("/logs/{name}.log")),
            detail,
        }
    }

    fn options(budget: usize, json: bool) -> Options {
        Options {
            keep_going: true,
            timeout: 1,
            grace: None,
            budget,
            all: false,
            json,
        }
    }

    #[test]
    fn splits_the_footer_of_a_run() {
        let text = "ERROR: x\nlog: /tmp/a.log\nexit: 124 (deadline exceeded)\ntimed out after 1s";
        assert_eq!(
            split_footer(text),
            (
                "ERROR: x\n",
                Some("/tmp/a.log"),
                "exit: 124 (deadline exceeded)\ntimed out after 1s"
            )
        );
        assert_eq!(split_footer("git: not found"), ("git: not found", None, ""));
        assert_eq!(split_footer("log: p\nexit: 0"), ("", Some("p"), "exit: 0"));
        assert_eq!(split_footer("oops\nlog: p"), ("oops\n", Some("p"), ""));
    }

    #[test]
    fn shrink_keeps_both_ends_within_the_limit() {
        let text: String = (0..50).map(|i| format!("line {i}\n")).collect();
        let short = shrink(text.trim_end(), 100);
        assert!(short.chars().count() <= 100, "{short}");
        assert!(short.starts_with("line 0\n"));
        assert!(short.ends_with("line 49"));
        assert!(short.contains('…'));
        assert_eq!(shrink("short", 100), "short");
        let cut = shrink(&"x".repeat(500), 50);
        assert_eq!(cut.chars().count(), 50);
        assert!(cut.ends_with('…'));
    }

    #[test]
    fn every_failed_check_gets_a_share_of_the_budget() {
        let lines = |name: &str| {
            let mut text: String = (0..200).map(|i| format!("noise {i} of {name}\n")).collect();
            text.push_str(&format!("end-{name}"));
            text
        };
        let done = [
            failed("a", lines("a")),
            failed("b", lines("b")),
            Outcome {
                code: 0,
                exit: "0".into(),
                detail: String::new(),
                ..failed("c", String::new())
            },
        ];
        for json in [false, true] {
            let text = render(&done, &["d"], &options(700, json), "");
            assert!(fits(&text, 700, json), "{text}");
            for name in ["a", "b"] {
                assert!(text.contains(&format!("== {name} ==")), "{text}");
                assert!(text.contains(&format!("end-{name}")), "{text}");
                assert!(text.contains(&format!("{name}: exit 1  log: /logs/{name}.log")));
            }
            assert!(text.contains("c: exit 0  log: /logs/c.log"));
            assert!(text.contains("d: not run"));
            assert!(text.starts_with("checks: 1 passed, 2 failed, 1 not run\n"));
        }
    }

    #[test]
    fn json_budget_reserves_the_config_warning() {
        let warning = format!("warning: {}", "\"\\".repeat(80));
        let done = [
            failed("a", "first a\n".repeat(60)),
            failed("b", "first b\n".repeat(60)),
        ];
        let options = options(700, true);
        let text = render(&done, &[], &options, &warning);
        let unreserved = render(&done, &[], &options, "");
        assert!(fits(&format!("{warning}\n{text}"), 700, true));
        assert!(!fits(&format!("{warning}\n{unreserved}"), 700, true));
        assert!(text.contains("== a ==") && text.contains("== b =="));
    }

    #[test]
    fn a_tiny_budget_keeps_the_exit_codes_before_the_logs() {
        let done = [
            failed("a", "boom".repeat(20)),
            failed("b", "boom".repeat(20)),
        ];
        let text = render(&done, &[], &options(30, false), "");
        assert_eq!(text, "a: exit 1\nb: exit 1");
        let text = render(&done, &[], &options(150, false), "");
        assert!(text.contains("(output left out, see the logs)"), "{text}");
        assert!(text.contains("/logs/a.log") && text.contains("/logs/b.log"));
        assert!(!text.contains("=="));
    }
}
