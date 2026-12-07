//! What `run` selects from very long lines, and from any output with `--json`.
use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::Value;
use std::{fs, time::Duration};
use tempfile::tempdir;

const NOTE: &str = "… long lines may contain additional hits (see full log)\n";

/// What `bykit run FLAGS` prints for a program `gh` that gets `args`, prints `log` and exits
/// with `code`.
fn run(flags: &[&str], args: &[&str], log: &str, code: i32) -> String {
    let home = tempdir().unwrap();
    fs::write(home.path().join("fixture.log"), log).unwrap();
    let name = if cfg!(windows) { "gh.cmd" } else { "gh" };
    let program = home.path().join(name);
    let script = if cfg!(windows) {
        format!("@echo off\r\ntype \"%~dp0fixture.log\"\r\nexit /b {code}\r\n")
    } else {
        format!("#!/bin/sh\ncat \"$(dirname \"$0\")/fixture.log\"\nexit {code}\n")
    };
    fs::write(&program, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let output = cargo_bin_cmd!("bykit")
        .current_dir(home.path())
        .env("APPDATA", home.path())
        .env("LOCALAPPDATA", home.path())
        .env("XDG_STATE_HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path())
        .env("HOME", home.path())
        .env("BYKIT_STATS", "off")
        .env_remove("BYKIT_RUN_LOG_MAX_AGE_DAYS")
        .timeout(Duration::from_secs(60))
        .arg("run")
        .args(flags)
        .arg("--")
        .arg(&program)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    String::from_utf8(if code == 0 {
        output.stdout
    } else {
        output.stderr
    })
    .unwrap()
}

/// The `output` of `run --json`, which must fit in `budget` without being clipped.
fn run_json(budget: usize, args: &[&str], log: &str, code: i32) -> String {
    let size = budget.to_string();
    let out = run(&["--json", "--budget", &size], args, log, code);
    assert!(out.chars().count() <= budget, "{out}");
    let row: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(row["truncatedChars"], 0, "{out}");
    row["output"].as_str().unwrap().to_owned()
}

/// 60 different names without digits, so that similar lines do not fold.
fn names() -> impl Iterator<Item = String> {
    ('a'..='f').flat_map(|a| ('a'..='j').map(move |b| format!("{a}{b}")))
}

fn steps() -> String {
    (0..20).map(|i| format!("step {i} done\n")).collect()
}

#[test]
fn json_escapes_do_not_push_out_the_first_errors() {
    let quotes = "\"\\".repeat(10);
    let errors: String = names()
        .map(|name| format!("error: {name} {quotes}\n"))
        .collect();
    let out = run_json(2000, &[], &format!("{errors}{}", steps()), 0);
    assert!(out.starts_with(&format!("error: aa {quotes}\n")), "{out}");
    assert!(out.contains("\n… more (see full log)\n… last lines:\nstep 12"));
    assert!(out.contains("step 19 done\nlog: "), "{out}");
    // The gaps between short hits count as well.
    let spread: String = names()
        .map(|name| format!("error: {name}\n{}", "ordinary line\n".repeat(20)))
        .collect();
    let out = run_json(1500, &[], &format!("{spread}{}", steps()), 0);
    assert!(out.starts_with("error: aa\n"), "{out}");
    assert!(out.contains("step 19 done\nlog: "), "{out}");
    // `--json` of the command itself changes nothing.
    let log = format!("{errors}{}", steps());
    let flags = ["--budget", "2000"];
    let end = |out: &str| out.rfind("log: ").unwrap();
    let plain = run(&flags, &["plain"], &log, 0);
    let other = run(&flags, &["--json"], &log, 0);
    assert_eq!(plain[..end(&plain)], other[..end(&other)]);
}

#[test]
fn json_escapes_do_not_push_out_a_github_heading() {
    const STAMP: &str = "2026-07-24T09:10:11.1234567Z";
    let quotes = "\"\\".repeat(10);
    let mut log: String = names()
        .map(|name| format!("build\tCompile\t{STAMP} ##[error]{name} {quotes}\n"))
        .collect();
    for _ in 0..10 {
        log.push_str(&format!("build\tEnd\t{STAMP} still working\n"));
    }
    let out = run_json(3000, &["run", "view", "1", "--log"], &log, 0);
    let start = format!("build / Compile:\n##[error]aa {quotes}\n");
    assert!(out.starts_with(&start), "{out}");
    assert!(out.contains("still working\nlog: "), "{out}");
}

#[test]
fn json_escapes_do_not_push_out_the_first_lines_of_a_summary() {
    let mut log: String = names()
        .map(|name| {
            let kinds = "\"x\" | \"y\" | \"z\"";
            format!("src/{name}.ts(1,2): error TS2322: Type '{kinds}' is not '{kinds}'.\n")
        })
        .collect();
    log.push_str("Found 60 errors in 60 files.\n");
    let out = run_json(2000, &[], &log, 1);
    assert!(out.starts_with("src/aa.ts:1:2 TS2322 Type '\"x\""), "{out}");
    assert!(out.contains("\ntsc: 60 errors in 60 files\nlog: "), "{out}");
}

#[test]
fn later_failures_of_a_long_line_come_after_those_of_other_lines() {
    let line: String = ('a'..='l')
        .map(|c| format!("FAIL part {c} {} ", c.to_string().repeat(400)))
        .collect();
    let log = format!("{line}\nerror: in another line\n{}", steps());
    let out = run(&["--budget", "2000"], &[], &log, 0);
    assert!(out.starts_with("FAIL part a aaa"), "{out}");
    assert!(out.contains(" FAIL part b bbb"), "{out}");
    let shown = out.matches("FAIL part").count();
    assert!((2..10).contains(&shown), "{out}");
    // It keeps its context, too.
    assert!(
        out.contains("\nerror: in another line\nstep 0 done\n"),
        "{out}"
    );
    assert!(out.contains(NOTE), "{out}");
}

#[test]
fn every_state_of_a_very_long_redrawn_line_is_checked() {
    let redrawn = "working\r".repeat(10_000);
    let log = format!(
        "{redrawn}error: in the middle\r{redrawn}FAIL near the end\r{redrawn}\n{}",
        steps()
    );
    let out = run(&[], &[], &log, 0);
    assert!(
        out.starts_with("error: in the middle\nFAIL near the end\nstep 0 done\n"),
        "{out}"
    );
    assert!(out.contains(NOTE), "{out}");
}

#[test]
fn a_later_failure_in_the_last_line_is_added() {
    let log = format!("FAIL one {}FAIL two\n", "x ".repeat(20_000));
    let out = run(&[], &[], &log, 0);
    let end = format!("x FAIL two\n{NOTE}… last lines:\nFAIL one x x");
    assert!(out.contains(&end), "{out}");
    assert_eq!(out.matches("FAIL one").count(), 1, "{out}");
}

#[test]
fn short_failing_output_stays_whole_without_split_or_redundant_log() {
    let rustc = "\
error[E0425]: cannot find value `a` in this scope
 --> bad.rs:2:5
  |
2 |     a
  |     ^ not found in this scope

error[E0425]: cannot find value `b` in this scope
 --> bad.rs:3:5
  |
3 |     b
  |     ^ not found in this scope

error: aborting due to 2 previous errors

For more information about this error, try `rustc --explain E0425`.
";
    let out = run(&[], &[], rustc, 1);
    assert_eq!(out, format!("{rustc}exit: 1\n"));
    assert!(!out.contains("… last lines:"), "{out}");
    assert!(!out.contains("log: "), "{out}");

    // A noisy failing log that generic selection compresses keeps the compact selection.
    let noise: String = (0..60)
        .map(|i| format!("compiling module_{i} with lots of ordinary build chatter\n"))
        .collect();
    let noisy = format!("error[E0425]: missing x\n --> a.rs:1:1\n{noise}done\n");
    let out = run(&[], &[], &noisy, 1);
    assert!(out.contains("… last lines:\n"), "{out}");
    assert!(out.contains("log: "), "{out}");
    assert!(out.chars().count() < noisy.chars().count(), "{out}");
}

#[test]
fn consecutive_blank_lines_collapse_inside_diagnostic_context() {
    let log = format!(
        "error: boom\n\n\n\ndetail after blanks\n{}",
        (0..20)
            .map(|i| format!("step {i} done\n"))
            .collect::<String>()
    );
    let out = run(&[], &[], &log, 1);
    assert!(
        out.contains("error: boom\n\ndetail after blanks\n"),
        "{out}"
    );
    assert!(!out.contains("error: boom\n\n\n"), "{out}");
}
