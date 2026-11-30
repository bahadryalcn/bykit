use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::Value;
use std::{fs, time::Duration};
use tempfile::tempdir;

const STAMP: &str = "2026-07-24T09:10:11.1234567Z";

fn run(program: &str, flag: &str, fixture: &str, code: i32, all: bool) -> (String, Value) {
    run_args(program, &["run", "view", "123", flag], fixture, code, all)
}

fn run_args(program: &str, args: &[&str], fixture: &str, code: i32, all: bool) -> (String, Value) {
    let home = tempdir().unwrap();
    fs::write(home.path().join("fixture.log"), fixture).unwrap();
    #[cfg(windows)]
    fs::write(
        home.path()
            .join(format!("{}.cmd", program.trim_end_matches(".cmd"))),
        format!("@echo off\r\ntype \"%~dp0fixture.log\"\r\nexit /b {code}\r\n"),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let script = home.path().join(program);
        fs::write(
            &script,
            format!("#!/bin/sh\ncat \"$(dirname \"$0\")/fixture.log\"\nexit {code}\n"),
        )
        .unwrap();
        fs::set_permissions(script, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::join_paths(
        std::iter::once(home.path().to_path_buf()).chain(std::env::split_paths(&path)),
    )
    .unwrap();
    let mut cmd = cargo_bin_cmd!("bykit");
    cmd.current_dir(home.path())
        .env("PATH", path)
        .env("APPDATA", home.path())
        .env("LOCALAPPDATA", home.path())
        .env("XDG_STATE_HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path())
        .env("HOME", home.path())
        .env_remove("BYKIT_STATS")
        .env_remove("BYKIT_RUN_LOG_MAX_AGE_DAYS")
        .timeout(Duration::from_secs(20))
        .arg("run");
    if all {
        cmd.arg("--all");
    }
    let out = cmd.args(["--", program]).args(args).output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let path = fs::read_dir(home.path().join("bykit/logs"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(fs::read(path).unwrap(), fixture.as_bytes());
    let row = fs::read_to_string(home.path().join("bykit/stats.jsonl")).unwrap();
    let row: Value = serde_json::from_str(&row).unwrap();
    assert_eq!(row["rawBytes"], fixture.len());
    let text = String::from_utf8(if code == 0 { out.stdout } else { out.stderr }).unwrap();
    (text, row)
}

#[test]
fn github_logs_show_failures_by_job_and_step_even_when_gh_exits_zero() {
    let long_job = format!("Long job {} matrix", "x".repeat(240));
    let long_step = format!("Long step {} compile", "y".repeat(240));
    let tail_hit = format!("{long_job}\t{long_step}\t{STAMP} ##[error] hidden by prefix");
    let mut fixture = format!(
        "build\tSetup\t{STAMP} ##[group]Build steps\n\
         build\tCompile\t{STAMP} \u{feff}\x1b[31mTypeError: compile broke\x1b[0m\n\
         build\tCompile\t{STAMP} ##[error]same message\n\
         build\tPackage\t{STAMP} ##[error]same message\n\
         build\tPackage\tTypeError: second line\n\
         build\tPackage\t{STAMP} Error: third line\n\
         Error: outside any GitHub step\n\
         test\tUNKNOWN STEP\t{STAMP} ##[error]same message\n"
    );
    for _ in 0..10 {
        fixture.push_str(&format!("test\tWrap up\t{STAMP} still working\n"));
    }
    fixture.push_str(&format!("{tail_hit}\n"));
    let last = format!("test\tWrap up\t{STAMP} \x1b[34mlast raw line\x1b[0m\r");
    fixture.push_str(&format!("{last}\n"));
    let (text, row) = run("gh", "--log-failed", &fixture, 0, false);
    assert_eq!(row["summaryKind"], "gh_logs");
    assert!(row.get("reason").is_none());
    assert_eq!(text.matches("build / Compile:\n").count(), 1);
    assert!(text.contains("build / Compile:\nTypeError: compile broke\n##[error]same message\n"));
    // The second line of a message has no timestamp, and the section goes on after it.
    assert!(
        text.contains(
            "build / Package:\n##[error]same message\nTypeError: second line\n\
             Error: third line\n(no job or step):\nError: outside any GitHub step\n\
             test / UNKNOWN STEP:\n"
        ),
        "{text}"
    );
    assert!(text.contains("test / UNKNOWN STEP:\n##[error]same message\n"));
    assert_eq!(text.matches("##[error]same message").count(), 3);
    assert!(!text.contains("build / Setup:"));
    assert!(!text.contains("\x1b[31m"));
    let (selection, tail) = text.split_once("… last lines:\n").unwrap();
    assert!(!selection.contains(STAMP));
    assert!(selection.contains(" matrix / Long step "));
    assert!(selection.contains(" compile:\n##[error] hidden by prefix"));
    assert!(!selection.contains(&long_job));
    assert!(tail.contains(&tail_hit.chars().take(200).collect::<String>()));
    assert!(tail.contains(&last));
    assert!(text.ends_with("exit: 0\n"));
}

#[test]
fn github_log_flag_preserves_gh_exit_and_all_mode() {
    let long_job = "j".repeat(205);
    let fixture = format!("{long_job}\tcheck\t{STAMP} ##[error]broken\n");
    let (text, row) = run("gh", "--log", &fixture, 7, false);
    assert_eq!(row["summaryKind"], "gh_logs");
    assert_eq!(row["reason"], "command_failed");
    assert!(text.contains(" / check:\n##[error]broken\n"));
    assert!(text.ends_with("exit: 7\n"));
    let (full, row) = run("gh", "--log", &fixture, 0, true);
    assert_eq!(row["summaryKind"], "plain");
    assert!(full.contains(&fixture));
    assert!(!full.contains(" / check:\n"));
}

#[test]
fn generic_fallback_requires_both_gh_arguments_and_a_timestamped_prefix() {
    for (program, flag, prefix) in [
        ("gh", "--log", "job\tstep\t"),
        ("ordinary", "--log", &format!("job\tstep\t{STAMP} ")),
        ("gh", "--verbose", &format!("job\tstep\t{STAMP} ")),
    ] {
        let fixture = format!("{prefix}TypeError: needle\n{}", "working\n".repeat(9));
        let (text, row) = run(program, flag, &fixture, 0, false);
        assert_eq!(row["summaryKind"], "plain");
        assert!(!text.contains("needle"));
        assert!(!text.contains("job / step"));
    }
}

#[test]
fn github_accepts_repository_and_boolean_log_flags() {
    let program = if cfg!(windows) { "gh.cmd" } else { "gh" };
    let fixture = format!(
        "job\tstep\t{STAMP} ##[error]broken\n{}",
        "working\n".repeat(9)
    );
    for args in [
        &["run", "-R", "owner/repo", "view", "123", "--log=true"][..],
        &[
            "run",
            "view",
            "123",
            "--repo=owner/repo",
            "--log-failed=true",
        ],
    ] {
        let (text, row) = run_args(program, args, &fixture, 0, false);
        assert_eq!(row["summaryKind"], "gh_logs");
        assert!(text.contains("job / step:\n##[error]broken"));
    }
    for args in [
        &["run", "view", "123", "--log=false"][..],
        &["run", "view", "123", "--", "--log=true"],
    ] {
        let (text, row) = run_args(program, args, &fixture, 0, false);
        // Without the groups, the line is still a hit because of its word "error".
        assert_eq!(row["summaryKind"], "generic");
        assert!(!text.contains("job / step:"));
    }
}

#[test]
fn github_headings_distinguish_different_middles_and_find_group_failures() {
    let job = |middle| format!("{}{middle}{}", "j".repeat(90), "j".repeat(90));
    let fixture = format!(
        "{}\tfirst\t{STAMP} ##[group]Error: first group\n\
         {}\tfirst\t{STAMP} ##[group]Error: second group\n\
         ordinary\tstep\t{STAMP} ##[group]Run echo FAILED\n\
         {}",
        job("alpha"),
        job("beta"),
        "working\n".repeat(10)
    );
    let (text, _) = run("gh", "--log", &fixture, 0, false);
    let mut headings = text.lines().filter(|line| line.ends_with(" / first:"));
    let (first, second) = (headings.next().unwrap(), headings.next().unwrap());
    assert_ne!(first, second);
    assert!(text.contains("##[group]Error: first group"));
    assert!(text.contains("##[group]Error: second group"));
    assert!(!text.contains("ordinary / step:"));
}

#[test]
fn github_log_reports_hits_omitted_by_block_limit() {
    let mut fixture: String = (0..401)
        .map(|i| format!("job\tstep {i}\t{STAMP} ##[error]same diagnostic\n"))
        .collect();
    fixture.push_str(&"working\n".repeat(9));
    let (text, _) = run("gh", "--log", &fixture, 0, false);
    assert!(text.contains("diagnostic block limit reached (see full log)"));
    assert!(text.contains("working\nlog: "));
}
