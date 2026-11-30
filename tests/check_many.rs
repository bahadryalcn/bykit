//! `bykit check a b …`: several checks in one call (`--keep-going`, order, refusals, the
//! shared budget, JSON and stats). The checks run this test program again, as the fixtures
//! below, which do nothing unless bykit starts them.

use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::{json, Value};
use std::{fs, io::Write, path::PathBuf, time::Duration};
use tempfile::{tempdir, TempDir};

const GATE: &str = "BYKIT_CHECK_MANY_CHILD";

/// Leaves a marker file in the working directory, prints `lines` and exits with `code`.
fn child(name: &str, lines: &[String], code: i32) {
    if std::env::var_os(GATE).is_none() {
        return;
    }
    fs::write(format!("ran-{name}"), "").unwrap();
    {
        let mut out = std::io::stdout().lock();
        for line in lines {
            writeln!(out, "{line}").unwrap();
        }
        out.flush().unwrap();
    }
    std::process::exit(code);
}

fn lines(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn bulk(name: &str, code: i32) {
    let mut text = vec![format!("ERROR: first-{name} broke")];
    text.extend((0..300).map(|i| format!("noise line {i} for {name}")));
    text.push(format!("tail-marker-{name}"));
    child(name, &text, code);
}

#[test]
fn fixture_pass() {
    child("pass", &lines(&["all good"]), 0);
}

#[test]
fn fixture_three() {
    child("three", &lines(&["ERROR: marker-three broke"]), 3);
}

#[test]
fn fixture_five() {
    child("five", &lines(&["ERROR: marker-five broke"]), 5);
}

#[test]
fn fixture_bulk_a() {
    bulk("a", 3);
}

#[test]
fn fixture_bulk_b() {
    bulk("b", 4);
}

#[test]
fn fixture_slow() {
    if std::env::var_os(GATE).is_none() {
        return;
    }
    fs::write("ran-slow", "").unwrap();
    println!("slow start");
    std::thread::sleep(Duration::from_secs(60));
}

struct Sandbox(TempDir);

impl Sandbox {
    fn new() -> Self {
        Self(tempdir().unwrap())
    }

    fn cmd(&self) -> Command {
        let mut cmd = cargo_bin_cmd!("bykit");
        cmd.current_dir(self.0.path())
            .env_remove("BYKIT_STATS")
            .env(GATE, "1")
            .env("APPDATA", self.0.path())
            .env("LOCALAPPDATA", self.0.path())
            .env("XDG_STATE_HOME", self.0.path())
            .env("XDG_CONFIG_HOME", self.0.path())
            .env("HOME", self.0.path())
            .timeout(Duration::from_secs(60));
        cmd
    }

    /// Writes the project config: each check runs the fixture test of that name.
    fn checks(&self, list: &[(&str, &str)]) {
        let exe = std::env::current_exe().unwrap();
        let checks: serde_json::Map<String, Value> = list
            .iter()
            .map(|(name, fixture)| {
                let argv = json!([exe.to_str().unwrap(), "--exact", fixture, "--nocapture"]);
                ((*name).to_owned(), argv)
            })
            .collect();
        fs::write(
            self.0.path().join("bykit.json"),
            json!({ "checks": checks }).to_string(),
        )
        .unwrap();
    }

    /// The exit code and the text bykit printed (stdout on success, else stderr).
    fn run(&self, args: &[&str]) -> (i32, String) {
        let out = self.cmd().args(args).output().unwrap();
        let code = out.status.code().unwrap();
        let stream = if code == 0 { out.stdout } else { out.stderr };
        (code, String::from_utf8(stream).unwrap())
    }

    fn ran(&self, name: &str) -> bool {
        self.0.path().join(format!("ran-{name}")).exists()
    }
}

/// The checks of a report with their log paths, in the order of the report. Paths can be
/// relative to the directory in which bykit ran.
fn logs(s: &Sandbox, text: &str) -> Vec<(String, PathBuf)> {
    text.lines()
        .filter_map(|line| {
            let (name, rest) = line.split_once(": exit ")?;
            let (_, path) = rest.split_once("  log: ")?;
            Some((name.to_owned(), s.0.path().join(path)))
        })
        .collect()
}

#[test]
fn without_keep_going_the_first_failure_stops_the_rest() {
    let s = Sandbox::new();
    s.checks(&[
        ("a", "fixture_pass"),
        ("b", "fixture_three"),
        ("c", "fixture_pass"),
    ]);
    let (code, text) = s.run(&["check", "a", "b", "c"]);
    assert_eq!(code, 3, "{text}");
    assert!(
        text.starts_with("checks: 1 passed, 1 failed, 1 not run\n"),
        "{text}"
    );
    assert!(text.contains("\na: exit 0  log: "), "{text}");
    assert!(text.contains("\nb: exit 3  log: "), "{text}");
    assert!(text.contains("\nc: not run"), "{text}");
    assert!(text.contains("\n== b ==\n"), "{text}");
    assert!(text.contains("marker-three"), "{text}");
    assert!(!text.contains("== a =="), "{text}");
    assert!(!text.contains("all good"), "{text}");
    assert!(s.ran("pass") && s.ran("three"));
    assert_eq!(logs(&s, &text).len(), 2);
}

#[test]
fn keep_going_runs_all_with_one_log_each_and_the_first_failure_sets_the_code() {
    let s = Sandbox::new();
    s.checks(&[
        ("a", "fixture_pass"),
        ("b", "fixture_three"),
        ("c", "fixture_five"),
        ("d", "fixture_pass"),
    ]);
    let (code, text) = s.run(&["check", "a", "b", "c", "d", "--keep-going"]);
    assert_eq!(code, 3, "{text}");
    assert!(text.starts_with("checks: 2 passed, 2 failed\n"), "{text}");
    assert!(!text.contains("not run"), "{text}");
    assert!(s.ran("pass") && s.ran("three") && s.ran("five"));
    let found = logs(&s, &text);
    let names: Vec<&str> = found.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["a", "b", "c", "d"], "{text}");
    for (_, path) in &found {
        assert!(fs::metadata(path).is_ok(), "{path:?}");
    }
    let mut paths: Vec<&PathBuf> = found.iter().map(|(_, path)| path).collect();
    paths.sort();
    paths.dedup();
    assert_eq!(paths.len(), 4, "every check has its own log");
    assert!(fs::read_to_string(&found[1].1)
        .unwrap()
        .contains("marker-three"));
    assert!(fs::read_to_string(&found[2].1)
        .unwrap()
        .contains("marker-five"));
    assert!(text.contains("\nc: exit 5  log: "), "{text}");
    // The lines of all checks come first, then the output of each failed one, in order.
    let (lines_end, b, c) = (
        text.find("\nd: exit 0").unwrap(),
        text.find("\n== b ==\n").unwrap(),
        text.find("\n== c ==\n").unwrap(),
    );
    assert!(lines_end < b && b < c, "{text}");
    assert!(text.find("marker-three").unwrap() > b);
    assert!(text.find("marker-five").unwrap() > c);
}

#[test]
fn passing_checks_exit_0_and_stay_short() {
    let s = Sandbox::new();
    s.checks(&[("a", "fixture_pass"), ("d", "fixture_pass")]);
    let (code, text) = s.run(&["check", "a", "d"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.starts_with("checks: 2 passed\n"), "{text}");
    assert_eq!(logs(&s, &text).len(), 2, "{text}");
    assert!(!text.contains("=="), "{text}");
    assert!(!text.contains("all good"), "{text}");
}

#[test]
fn unknown_and_repeated_names_are_refused_before_any_check_starts() {
    let s = Sandbox::new();
    s.checks(&[("a", "fixture_pass"), ("b", "fixture_three")]);
    let (code, text) = s.run(&["check", "a", "nope", "b"]);
    assert_eq!(code, 2);
    assert_eq!(text, "unknown check: nope\nchecks: a, b\n");
    for args in [
        &["check", "a", "b", "a"][..],
        &["check", "a", "a", "--keep-going"][..],
    ] {
        let (code, text) = s.run(args);
        assert_eq!(code, 2, "{text}");
        assert_eq!(text, "check given twice: a\n");
    }
    assert!(!s.ran("pass") && !s.ran("three"));
}

#[test]
fn an_empty_command_is_refused_before_any_check_starts() {
    let s = Sandbox::new();
    s.checks(&[("a", "fixture_pass")]);
    let path = s.0.path().join("bykit.json");
    let mut config: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    config["checks"]["empty"] = json!([]);
    fs::write(&path, config.to_string()).unwrap();
    let (code, text) = s.run(&["check", "a", "empty"]);
    assert_eq!(code, 2, "{text}");
    assert_eq!(text, "check empty: empty command\n");
    assert!(!s.ran("pass"));
}

#[test]
fn a_bad_option_is_reported_once_like_for_one_check() {
    let s = Sandbox::new();
    s.checks(&[("a", "fixture_pass"), ("b", "fixture_pass")]);
    let (code, text) = s.run(&["check", "a", "b", "--timeout", "0", "--keep-going"]);
    assert_eq!(code, 2, "{text}");
    assert_eq!(text, "timeout must be positive seconds\n");
    assert!(!s.ran("pass"));
}

#[test]
fn one_name_or_none_behaves_as_before() {
    let s = Sandbox::new();
    s.checks(&[
        ("changed", "fixture_pass"),
        ("a", "fixture_pass"),
        ("b", "fixture_three"),
    ]);
    for args in [
        &["check"][..],
        &["check", "a"][..],
        &["check", "a", "--keep-going"][..],
    ] {
        let (code, text) = s.run(args);
        assert_eq!(code, 0, "{text}");
        assert!(text.contains("\nlog: "), "{text}");
        assert!(text.trim_end().ends_with("exit: 0"), "{text}");
        assert!(!text.contains("checks:"), "{text}");
    }
    let (code, text) = s.run(&["check", "b", "--keep-going"]);
    assert_eq!(code, 3, "{text}");
    assert!(text.contains("marker-three"), "{text}");
    assert!(text.trim_end().ends_with("exit: 3"), "{text}");
    assert!(!text.contains("checks:") && !text.contains("=="), "{text}");
    let (code, text) = s.run(&["check", "nope", "--keep-going"]);
    assert_eq!(code, 2);
    assert_eq!(text, "unknown check: nope\nchecks: a, b, changed\n");
}

#[test]
fn failed_checks_share_the_budget_and_every_log_and_code_stays() {
    let s = Sandbox::new();
    s.checks(&[("a", "fixture_bulk_a"), ("b", "fixture_bulk_b")]);
    let (code, text) = s.run(&["check", "a", "b", "--keep-going", "--budget", "800"]);
    assert_eq!(code, 3, "{text}");
    assert!(
        text.chars().count() <= 800,
        "{} chars",
        text.chars().count()
    );
    assert!(text.contains("\na: exit 3  log: "), "{text}");
    assert!(text.contains("\nb: exit 4  log: "), "{text}");
    for name in ["a", "b"] {
        assert!(text.contains(&format!("\n== {name} ==\n")), "{text}");
        assert!(text.contains(&format!("tail-marker-{name}")), "{text}");
    }
    assert_eq!(logs(&s, &text).len(), 2);
    // With `--all`, the whole logs are there.
    let (code, text) = s.run(&["check", "a", "b", "--keep-going", "--all"]);
    assert_eq!(code, 3);
    assert!(text.contains("noise line 150 for a"), "{}", text.len());
    assert!(text.contains("noise line 150 for b"), "{}", text.len());
}

#[test]
fn json_wraps_the_same_text() {
    let s = Sandbox::new();
    s.checks(&[("a", "fixture_pass"), ("b", "fixture_three")]);
    let (code, text) = s.run(&["check", "a", "b", "--keep-going", "--json"]);
    assert_eq!(code, 3, "{text}");
    let value: Value = serde_json::from_str(&text).unwrap();
    let output = value["output"].as_str().unwrap();
    assert!(
        output.starts_with("checks: 1 passed, 1 failed\n"),
        "{output}"
    );
    assert!(output.contains("\n== b ==\n"), "{output}");
    assert_eq!(value["truncatedChars"], 0);
    let (code, text) = s.run(&[
        "check",
        "a",
        "b",
        "--keep-going",
        "--json",
        "--budget",
        "300",
    ]);
    assert_eq!(code, 3, "{text}");
    assert!(text.chars().count() <= 300, "{text}");
    let value: Value = serde_json::from_str(&text).unwrap();
    assert!(value["output"].as_str().unwrap().contains("b: exit 3"));
}

#[test]
fn stats_get_one_record_for_the_call() {
    let s = Sandbox::new();
    s.checks(&[("a", "fixture_pass"), ("b", "fixture_three")]);
    let (code, text) = s.run(&["check", "a", "b", "--keep-going"]);
    assert_eq!(code, 3, "{text}");
    let records = fs::read_to_string(s.0.path().join("bykit/stats.jsonl")).unwrap();
    assert_eq!(records.lines().count(), 1, "{records}");
    let row: Value = serde_json::from_str(records.lines().next().unwrap()).unwrap();
    assert_eq!(row["cmd"], "check");
    assert_eq!(row["exit"], 3);
    assert_eq!(row["reason"], "command_failed");
    assert_eq!(row["outChars"], json!(text.chars().count()));
    let size: u64 = logs(&s, &text)
        .iter()
        .map(|(_, path)| fs::metadata(path).unwrap().len())
        .sum();
    assert_eq!(row["rawBytes"], json!(size));
    assert!(row["summaryKind"].is_string(), "{row}");
    assert!(!records.contains("fixture"), "{records}");
    // Checks that did not run add nothing.
    let (code, text) = s.run(&["check", "b", "a"]);
    assert_eq!(code, 3, "{text}");
    let records = fs::read_to_string(s.0.path().join("bykit/stats.jsonl")).unwrap();
    let row: Value = serde_json::from_str(records.lines().last().unwrap()).unwrap();
    let first = &logs(&s, &text)[0].1;
    assert_eq!(row["rawBytes"], json!(fs::metadata(first).unwrap().len()));
}

#[test]
fn the_deadline_applies_to_each_check() {
    let s = Sandbox::new();
    s.checks(&[("slow", "fixture_slow"), ("b", "fixture_three")]);
    let (code, text) = s.run(&["check", "slow", "b", "--keep-going", "--timeout", "1"]);
    assert_eq!(code, 124, "{text}");
    assert!(
        text.contains("\nslow: exit 124 (deadline exceeded)  log: "),
        "{text}"
    );
    assert!(text.contains("\nb: exit 3  log: "), "{text}");
    assert!(s.ran("slow") && s.ran("three"));
    assert!(text.contains("timed out after 1s"), "{text}");
    let (code, text) = s.run(&["check", "slow", "b", "--timeout", "1"]);
    assert_eq!(code, 124, "{text}");
    assert!(text.contains("\nb: not run"), "{text}");
}
