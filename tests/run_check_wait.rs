//! `run --grep` / `run --tail`, `check --changed` and the `wait` targets `--match REGEX` and
//! `pid:N`. Commands that bykit runs are this test program again, as the fixtures below, which
//! do nothing unless bykit starts them.

use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tempfile::{tempdir, TempDir};

const GATE: &str = "BYKIT_RUN_CHECK_WAIT_CHILD";

fn gated() -> bool {
    std::env::var_os(GATE).is_some()
}

/// Prints `line N` for N in 1..=200, with `ERROR at N` on every 50th line, then exits 7.
#[test]
fn fixture_numbers() {
    if !gated() {
        return;
    }
    {
        let mut out = std::io::stdout().lock();
        for n in 1..=200 {
            if n % 50 == 0 {
                writeln!(out, "ERROR at {n}").unwrap();
            } else {
                writeln!(out, "line {n}").unwrap();
            }
        }
        out.flush().unwrap();
    }
    std::process::exit(7);
}

/// Prints 3000 matching lines, more than any budget holds, then exits 0.
#[test]
fn fixture_flood() {
    if !gated() {
        return;
    }
    {
        let mut out = std::io::stdout().lock();
        for n in 1..=3000 {
            writeln!(out, "hit number {n} with some padding text").unwrap();
        }
        out.flush().unwrap();
    }
    std::process::exit(0);
}

/// Prints a strong failure near the top followed by 40 passing lines and a summary, then exits 1.
#[test]
fn fixture_hidden_failure() {
    if !gated() {
        return;
    }
    {
        let mut out = std::io::stdout().lock();
        writeln!(out, "step 0 starting").unwrap();
        writeln!(out, "FAIL src/ui/Button.test.tsx").unwrap();
        writeln!(out, "  Expected: \"primary\"").unwrap();
        writeln!(out, "  Received: \"secondary\"").unwrap();
        writeln!(out, "    at src/ui/Button.test.tsx:42:10").unwrap();
        writeln!(out).unwrap();
        for n in 1..=40 {
            writeln!(out, "gate {n} passed").unwrap();
        }
        writeln!(out, "CI preflight finished").unwrap();
        out.flush().unwrap();
    }
    std::process::exit(1);
}

/// Prints a strong failure word but exits 0.
#[test]
fn fixture_pass_with_fail_word() {
    if !gated() {
        return;
    }
    {
        let mut out = std::io::stdout().lock();
        writeln!(out, "FAIL expected-negative-test").unwrap();
        for n in 1..=20 {
            writeln!(out, "step {n} ok").unwrap();
        }
        out.flush().unwrap();
    }
    std::process::exit(0);
}

/// Leaves the marker file `ran-unnamed` and exits 0.
#[test]
fn fixture_mark() {
    if !gated() {
        return;
    }
    fs::write("ran-unnamed", "").unwrap();
    std::process::exit(0);
}

struct Sandbox(TempDir);

impl Sandbox {
    fn new() -> Self {
        Self(tempdir().unwrap())
    }

    fn path(&self) -> &Path {
        self.0.path()
    }

    fn cmd(&self) -> Command {
        let mut cmd = cargo_bin_cmd!("bykit");
        cmd.current_dir(self.path())
            .env_remove("BYKIT_STATS")
            .env(GATE, "1")
            .env("APPDATA", self.path())
            .env("LOCALAPPDATA", self.path())
            .env("XDG_STATE_HOME", self.path())
            .env("XDG_CONFIG_HOME", self.path())
            .env("HOME", self.path())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.com")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.com")
            .timeout(Duration::from_secs(60));
        cmd
    }

    /// The exit code and what bykit printed (stdout on success, else stderr).
    fn run(&self, args: &[&str]) -> (i32, String) {
        let out = self.cmd().args(args).output().unwrap();
        let code = out.status.code().unwrap();
        let stream = if code == 0 { out.stdout } else { out.stderr };
        (code, String::from_utf8(stream).unwrap())
    }

    fn fixture(&self, name: &str) -> Vec<String> {
        let exe = std::env::current_exe().unwrap();
        vec![
            exe.to_str().unwrap().to_owned(),
            "--exact".into(),
            name.into(),
            "--nocapture".into(),
        ]
    }

    /// `bykit run [options] -- <fixture>`.
    fn run_fixture(&self, options: &[&str], fixture: &str) -> (i32, String) {
        let argv = self.fixture(fixture);
        let mut args: Vec<&str> = vec!["run"];
        args.extend_from_slice(options);
        args.push("--");
        args.extend(argv.iter().map(String::as_str));
        self.run(&args)
    }

    fn git(&self, args: &[&str]) {
        let status = std::process::Command::new("git")
            .current_dir(self.path())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("HOME", self.path())
            .env("XDG_CONFIG_HOME", self.path())
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .output()
            .unwrap();
        assert!(status.status.success(), "git {args:?}: {status:?}");
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn ran(&self, name: &str) -> bool {
        self.path().join(format!("ran-{name}")).exists()
    }
}

/// The file named on the `log:` line.
fn log_of(s: &Sandbox, text: &str) -> PathBuf {
    let line = text
        .lines()
        .find_map(|line| line.strip_prefix("log: "))
        .unwrap_or_else(|| panic!("no log line: {text}"));
    s.path().join(line)
}

// ---- run --grep / --tail ----

#[test]
fn grep_shows_numbered_matches_keeps_the_exit_code_and_the_full_log() {
    let s = Sandbox::new();
    let (code, text) = s.run_fixture(&["--grep", r"^ERROR at \d+$"], "fixture_numbers");
    assert_eq!(code, 7, "{text}");
    let shown: Vec<&str> = text.lines().filter(|l| l.contains(": ERROR at")).collect();
    assert_eq!(shown.len(), 4, "{text}");
    // Line numbers are those of the log, which starts with the test harness's own lines.
    let log = fs::read_to_string(log_of(&s, &text)).unwrap();
    for line in &shown {
        let (number, rest) = line.split_once(": ").unwrap();
        let number: usize = number.parse().unwrap();
        assert_eq!(log.lines().nth(number - 1).unwrap().trim_end(), rest);
    }
    assert!(!text.contains("line 1\n"), "{text}");
    assert!(text.contains("grep: 4 of "), "{text}");
    assert!(text.contains("\nexit: 7"), "{text}");
    // The log keeps everything.
    assert!(
        log.contains("line 1\n") && log.contains("line 199\n"),
        "{log}"
    );
}

#[test]
fn tail_shows_the_last_lines_and_keeps_the_exit_code() {
    let s = Sandbox::new();
    let (code, text) = s.run_fixture(&["--tail", "3"], "fixture_numbers");
    assert_eq!(code, 7, "{text}");
    assert!(
        text.starts_with("line 198\nline 199\nERROR at 200\ntail: last 3 of "),
        "{text}"
    );
    let log = fs::read_to_string(log_of(&s, &text)).unwrap();
    assert!(log.contains("line 1\n"), "{log}");
}

#[test]
fn grep_then_tail_keeps_the_last_matches() {
    let s = Sandbox::new();
    let (code, text) = s.run_fixture(&["--grep", "ERROR", "--tail", "2"], "fixture_numbers");
    assert_eq!(code, 7, "{text}");
    let shown: Vec<&str> = text.lines().filter(|l| l.contains(": ERROR at")).collect();
    assert_eq!(shown.len(), 2, "{text}");
    assert!(shown[0].ends_with(": ERROR at 150"), "{text}");
    assert!(shown[1].ends_with(": ERROR at 200"), "{text}");
    assert!(
        text.contains("grep: last 2 of 4 lines matching /ERROR/"),
        "{text}"
    );
}

#[test]
fn grep_without_a_match_says_so_and_a_success_stays_zero() {
    let s = Sandbox::new();
    let (code, text) = s.run_fixture(&["--grep", "never-printed"], "fixture_flood");
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("grep: no line of "), "{text}");
    assert!(text.contains("matches /never-printed/"), "{text}");
    assert!(text.contains("\nexit: 0"), "{text}");
}

#[test]
fn a_flood_of_matches_stays_within_the_budget() {
    let s = Sandbox::new();
    let (code, text) = s.run_fixture(&["--grep", "hit number"], "fixture_flood");
    assert_eq!(code, 0);
    assert!(text.chars().count() <= 4100, "{}", text.chars().count());
    assert!(text.contains(": hit number 1 with"), "{text}");
    assert!(text.contains(" more lines (see log)"), "{text}");
    assert!(text.contains("grep: 3000 of "), "{text}");
    let (_, text) = s.run_fixture(&["--tail", "2500"], "fixture_flood");
    assert!(text.chars().count() <= 4100, "{}", text.chars().count());
    assert!(text.contains("hit number 3000 with"), "{text}");
    assert!(!text.contains("hit number 1 with"), "{text}");
    assert!(text.contains(" more lines (see log)"), "{text}");
}

#[test]
fn bad_filters_are_refused_before_the_command_runs() {
    let s = Sandbox::new();
    for (options, message) in [
        (&["--grep", "("][..], "invalid --grep regex"),
        (&["--grep", ""][..], "--grep must not be empty"),
        (&["--head", "0"][..], "--head must be at least 1"),
        (&["--tail", "0"][..], "--tail must be at least 1"),
        (
            &["--all", "--head", "3"][..],
            "--all cannot be combined with --grep, --head or --tail",
        ),
        (
            &["--all", "--tail", "3"][..],
            "--all cannot be combined with --grep, --head or --tail",
        ),
        (
            &["--all", "--grep", "x"][..],
            "--all cannot be combined with --grep, --head or --tail",
        ),
    ] {
        let (code, text) = s.run_fixture(options, "fixture_mark");
        assert_eq!(code, 2, "{options:?}: {text}");
        assert!(text.contains(message), "{options:?}: {text}");
    }
    assert!(!s.ran("unnamed"), "a refused run started the command");
}

#[test]
fn tail_prepends_first_failure_when_hidden_and_keeps_exit_code_and_log() {
    let s = Sandbox::new();
    let (code, text) = s.run_fixture(&["--tail", "5"], "fixture_hidden_failure");
    assert_eq!(code, 1, "{text}");
    assert!(text.starts_with("first error, log lines "), "{text}");
    assert!(text.contains("FAIL src/ui/Button.test.tsx\n"), "{text}");
    assert!(text.contains("  Expected: \"primary\"\n"), "{text}");
    assert!(text.contains("  Received: \"secondary\"\n"), "{text}");
    assert!(!text.contains("gate 1 passed"), "{text}");
    assert!(text.contains("\n…\ngate 37 passed\n"), "{text}");
    assert!(
        text.contains("CI preflight finished\ntail: last 5 of "),
        "{text}"
    );
    assert!(text.contains("\nexit: 1"), "{text}");
    let log = fs::read_to_string(log_of(&s, &text)).unwrap();
    assert!(log.contains("gate 1 passed\n"), "{log}");

    // When the first failure is already inside the tail, do not duplicate it.
    let (code, text) = s.run_fixture(&["--tail", "55"], "fixture_hidden_failure");
    assert_eq!(code, 1, "{text}");
    assert!(!text.contains("first error, log line"), "{text}");
    assert_eq!(
        text.matches("FAIL src/ui/Button.test.tsx").count(),
        1,
        "{text}"
    );

    // Passing runs never prepend a first-error block.
    let (code, text) = s.run_fixture(&["--tail", "5"], "fixture_pass_with_fail_word");
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains("first error, log line"), "{text}");

    // Small JSON budget still stays within the budget with zero truncation.
    let out = s
        .cmd()
        .args(["run", "--tail", "5", "--json", "--budget", "600", "--"])
        .args(s.fixture("fixture_hidden_failure"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let raw = String::from_utf8(out.stderr).unwrap();
    assert!(raw.chars().count() <= 600, "{raw}");
    let row: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(row["truncatedChars"], 0, "{raw}");
    let body = row["output"].as_str().unwrap();
    assert!(body.contains("FAIL src/ui/Button.test.tsx"), "{body}");
    assert!(body.contains("CI preflight finished"), "{body}");
}

#[test]
fn head_shows_first_lines_composes_with_grep_and_keeps_hidden_failure() {
    let s = Sandbox::new();
    let (code, text) = s.run_fixture(&["--head", "4"], "fixture_numbers");
    assert_eq!(code, 7, "{text}");
    assert!(text.contains("line 1\n"), "{text}");
    assert!(!text.contains("line 199\n"), "{text}");
    assert!(text.contains("head: first 4 of "), "{text}");
    assert!(text.contains("\nexit: 7"), "{text}");

    // --grep + --head keeps the first N matches with line numbers.
    let (code, text) = s.run_fixture(&["--grep", "ERROR", "--head", "2"], "fixture_numbers");
    assert_eq!(code, 7, "{text}");
    let shown: Vec<&str> = text.lines().filter(|l| l.contains(": ERROR at")).collect();
    assert_eq!(shown.len(), 2, "{text}");
    assert!(shown[0].ends_with(": ERROR at 50"), "{text}");
    assert!(shown[1].ends_with(": ERROR at 100"), "{text}");
    assert!(
        text.contains("grep: first 2 of 4 lines matching /ERROR/"),
        "{text}"
    );

    // When --head hides the first strong failure, append that failure block so it isn't lost.
    let (code, text) = s.run_fixture(&["--head", "3"], "fixture_hidden_failure");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("step 0 starting\n"), "{text}");
    assert!(text.contains("first error, log lines "), "{text}");
    assert!(text.contains("FAIL src/ui/Button.test.tsx\n"), "{text}");
    assert!(text.contains("\nexit: 1"), "{text}");
}

// ---- check --changed ----

fn checks_config(s: &Sandbox, checks: Value) {
    s.write("bykit.json", &json!({ "checks": checks }).to_string());
}

/// A check that runs `fixture_mark_<name>`, which leaves the file `ran-<name>`.
fn mark_check(name: &str, paths: Option<&[&str]>) -> (String, Value) {
    let argv = json!([
        std::env::current_exe().unwrap().to_str().unwrap(),
        "--exact",
        format!("fixture_mark_{name}"),
        "--nocapture"
    ]);
    let value = match paths {
        Some(paths) => json!({ "command": argv, "paths": paths }),
        None => argv,
    };
    (name.to_owned(), value)
}

macro_rules! mark_fixture {
    ($fn:ident, $name:literal) => {
        #[test]
        fn $fn() {
            if !gated() {
                return;
            }
            fs::write(concat!("ran-", $name), "").unwrap();
            std::process::exit(0);
        }
    };
}
mark_fixture!(fixture_mark_lint, "lint");
mark_fixture!(fixture_mark_test, "test");
mark_fixture!(fixture_mark_docs, "docs");
mark_fixture!(fixture_mark_full, "full");

fn repo_with_checks(checks: &[(String, Value)]) -> Sandbox {
    let s = Sandbox::new();
    let map: serde_json::Map<String, Value> = checks.iter().cloned().collect();
    checks_config(&s, Value::Object(map));
    s.write("src/lib.rs", "fn a() {}\n");
    s.write("tests/t.rs", "\n");
    s.write("docs/guide.md", "# guide\n");
    s.write(".gitignore", "ran-*\n");
    s.git(&["init", "-q"]);
    s.git(&["add", "-A"]);
    s.git(&["commit", "-q", "-m", "init"]);
    s
}

fn standard_checks() -> Vec<(String, Value)> {
    vec![
        mark_check("lint", Some(&["src/**"])),
        mark_check("test", Some(&["src/**", "tests/**"])),
        mark_check("docs", Some(&["*.md"])),
        mark_check("full", None),
    ]
}

#[test]
fn changed_runs_only_checks_whose_paths_match() {
    let s = repo_with_checks(&standard_checks());
    s.write("tests/t.rs", "// changed\n");
    let (code, text) = s.run(&["check", "--changed"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.starts_with("changed: 1 file\n"), "{text}");
    assert!(text.contains("lint: skipped (no changed file matches its paths)"));
    assert!(text.contains("docs: skipped (no changed file matches its paths)"));
    assert!(text.contains("full: skipped (no paths set)"), "{text}");
    assert!(text.contains("test: exit 0"), "{text}");
    assert!(s.ran("test") && !s.ran("lint") && !s.ran("docs") && !s.ran("full"));
}

#[test]
fn changed_sees_staged_untracked_and_nested_files() {
    let s = repo_with_checks(&standard_checks());
    // Staged change under src, and a new untracked markdown file deep below docs.
    s.write("src/lib.rs", "fn b() {}\n");
    s.git(&["add", "src/lib.rs"]);
    s.write("docs/deep/more/new.md", "new\n");
    let (code, text) = s.run(&["check", "--changed", "--keep-going"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.starts_with("changed: 2 files\n"), "{text}");
    assert!(s.ran("lint") && s.ran("test") && s.ran("docs"), "{text}");
    assert!(!s.ran("full"), "{text}");
}

#[test]
fn changed_with_nothing_changed_runs_nothing() {
    let s = repo_with_checks(&standard_checks());
    let (code, text) = s.run(&["check", "--changed"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.starts_with("changed: 0 files\n"), "{text}");
    assert!(text.trim_end().ends_with("checks: none to run"), "{text}");
    assert!(!s.ran("lint") && !s.ran("test") && !s.ran("docs") && !s.ran("full"));
}

#[test]
fn changed_limits_named_checks_too() {
    let s = repo_with_checks(&standard_checks());
    s.write("src/lib.rs", "fn c() {}\n");
    let (code, text) = s.run(&["check", "--changed", "docs", "lint"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("docs: skipped"), "{text}");
    assert!(s.ran("lint") && !s.ran("docs") && !s.ran("test"));
}

#[test]
fn changed_without_any_paths_runs_every_candidate() {
    let s = repo_with_checks(&[mark_check("full", None)]);
    let (code, text) = s.run(&["check", "--changed"]);
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains("skipped"), "{text}");
    assert!(s.ran("full"), "{text}");
}

/// `paths` typed in one Unicode form match a changed file that is stored in the other:
/// composed (NFC, `ö` as one character) or decomposed (NFD, `o` and U+0308).
#[test]
fn changed_matches_paths_in_the_other_unicode_form() {
    // "görüş" composed and decomposed, and "ölçü" decomposed and composed.
    let (typed, stored) = ("g\u{f6}r\u{fc}\u{15f}", "go\u{308}ru\u{308}s\u{327}");
    let (typed_nfd, stored_nfc) = ("o\u{308}lc\u{327}u\u{308}", "\u{f6}l\u{e7}\u{fc}");
    let s = repo_with_checks(&[
        mark_check("lint", Some(&[&format!("{typed}/**")])),
        mark_check("docs", Some(&[typed_nfd])),
        mark_check("test", Some(&["gorus/**", "olcu"])),
    ]);
    s.write(&format!("{stored}/a.txt"), "new\n");
    let (code, text) = s.run(&["check", "--changed", "--keep-going"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.starts_with("changed: 1 file\n"), "{text}");
    assert!(s.ran("lint") && !s.ran("docs") && !s.ran("test"), "{text}");
    s.write(&format!("{stored_nfc}/deep/b.txt"), "new\n");
    let (code, text) = s.run(&["check", "--changed", "--keep-going"]);
    assert_eq!(code, 0, "{text}");
    assert!(s.ran("docs") && !s.ran("test"), "{text}");
}

#[test]
fn changed_outside_git_and_bad_config_are_errors() {
    let s = Sandbox::new();
    checks_config(&s, json!({"lint": {"command": ["x"], "paths": ["src/**"]}}));
    let (code, text) = s.run(&["check", "--changed"]);
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("check --changed needs git"), "{text}");

    checks_config(&s, json!({"lint": {"command": ["x"], "paths": "src/**"}}));
    let (code, text) = s.run(&["check", "lint"]);
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("checks.lint.paths must be an array"),
        "{text}"
    );

    checks_config(&s, json!({"lint": {"paths": ["src/**"]}}));
    let (code, text) = s.run(&["check", "lint"]);
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("checks.lint.command must be an array"),
        "{text}"
    );
}

#[test]
fn object_checks_still_run_without_changed() {
    let s = repo_with_checks(&standard_checks());
    let (code, text) = s.run(&["check", "lint"]);
    assert_eq!(code, 0, "{text}");
    assert!(s.ran("lint"));
}

// ---- wait --match / pid:N ----

fn wait(s: &Sandbox, args: &[&str]) -> (i32, String, Duration) {
    let start = Instant::now();
    let mut all = vec!["wait"];
    all.extend_from_slice(args);
    let (code, text) = s.run(&all);
    (code, text, start.elapsed())
}

#[test]
fn match_waits_for_a_matching_line_and_shows_it() {
    let s = Sandbox::new();
    let path = s.path().join("server.log");
    let writer = {
        let path = path.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            fs::write(&path, "booting\nListening soon\n").unwrap();
            std::thread::sleep(Duration::from_millis(400));
            let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
            file.write_all(b"Listening on http://127.0.0.1:5173\n")
                .unwrap();
        })
    };
    let (code, text, took) = wait(
        &s,
        &[
            "server.log",
            "--match",
            r"Listening on \S+:\d+",
            "--timeout",
            "20",
        ],
    );
    writer.join().unwrap();
    assert_eq!(code, 0, "{text}");
    assert!(
        text.starts_with("ready: server.log (line 3: Listening on http://127.0.0.1:5173) after "),
        "{text}"
    );
    assert!(took >= Duration::from_millis(700), "{took:?}");
}

#[test]
fn match_times_out_with_the_reason() {
    let s = Sandbox::new();
    s.write("server.log", "booting\n");
    let (code, text, _) = wait(
        &s,
        &["server.log", "--match", "Listening", "--timeout", "0.5"],
    );
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("not ready after 0.5s: server.log (no matching line yet)"),
        "{text}"
    );
    let (code, text, _) = wait(&s, &["missing.log", "--match", "x", "--timeout", "0.3"]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("missing.log (missing)"), "{text}");
}

#[test]
fn match_matches_a_last_line_without_a_line_break() {
    let s = Sandbox::new();
    s.write("out.log", "a\nready to serve");
    let (code, text, _) = wait(&s, &["out.log", "--match", "^ready", "--timeout", "5"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("(line 2: ready to serve)"), "{text}");
}

#[test]
fn match_needs_a_file_target_and_a_valid_regex() {
    let s = Sandbox::new();
    let (code, text, _) = wait(&s, &["5173", "--match", "x"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("--match needs a file target"), "{text}");
    let (code, text, _) = wait(&s, &["a.log", "--match", "("]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("invalid --match regex"), "{text}");
}

#[test]
fn pid_waits_until_the_process_ends() {
    let s = Sandbox::new();
    // A child that lives about a second and a half: this test program, sleeping.
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "fixture_sleep", "--nocapture"])
        .env(GATE, "1")
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id().to_string();
    let reaper = std::thread::spawn(move || child.wait().unwrap());
    let (code, text, took) = wait(&s, &[&format!("pid:{pid}"), "--timeout", "30"]);
    reaper.join().unwrap();
    assert_eq!(code, 0, "{text}");
    assert!(
        text.starts_with(&format!("ready: pid {pid} (exited) after ")),
        "{text}"
    );
    assert!(took >= Duration::from_millis(800), "{took:?}");
}

#[test]
fn fixture_sleep() {
    if !gated() {
        return;
    }
    std::thread::sleep(Duration::from_millis(1500));
}

#[test]
fn pid_of_a_running_process_times_out_and_bad_pids_are_refused() {
    let s = Sandbox::new();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "fixture_long_sleep", "--nocapture"])
        .env(GATE, "1")
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    let (code, text, _) = wait(&s, &[&format!("pid:{pid}"), "--timeout", "0.5"]);
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains(&format!("pid {pid} (still running)")),
        "{text}"
    );
    for bad in ["pid:0", "pid:abc", "pid:"] {
        let (code, text, _) = wait(&s, &[bad]);
        assert_eq!(code, 2, "{bad}: {text}");
        assert!(text.contains("invalid pid"), "{bad}: {text}");
    }
}

#[test]
fn fixture_long_sleep() {
    if !gated() {
        return;
    }
    std::thread::sleep(Duration::from_secs(60));
}

#[test]
fn pid_that_is_not_running_is_ready_at_once() {
    let s = Sandbox::new();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "fixture_mark", "--nocapture"])
        .current_dir(s.path())
        .env(GATE, "1")
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    child.wait().unwrap();
    let (code, text, took) = wait(&s, &[&format!("pid:{pid}"), "--timeout", "5"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.starts_with(&format!("ready: pid {pid} (")), "{text}");
    assert!(took < Duration::from_secs(4), "{took:?}");
}
