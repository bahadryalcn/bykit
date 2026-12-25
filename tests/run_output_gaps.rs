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

/// `count` lines `row 1`, `row 2`, …
fn rows(range: std::ops::RangeInclusive<usize>) -> String {
    range.map(|i| format!("row {i}\n")).collect()
}

/// A successful output of `log` that was cut: `notice`, then `tail`, then the log and exit.
fn assert_cut(out: &str, notice: &str, tail: &str) {
    let start = format!("{notice}\n{tail}log: ");
    assert!(out.starts_with(&start), "{out}");
    assert!(out.ends_with("\nexit: 0\n"), "{out}");
}

#[test]
fn a_small_successful_output_prints_every_line() {
    for count in [8, 9, 11, 40] {
        let log = rows(1..=count);
        assert_eq!(run(&[], &[], &log, 0), format!("{log}exit: 0\n"));
    }
    // Trailing blank lines do not count, however many.
    let log = rows(1..=12);
    let blank = format!("{log}{}", "\n".repeat(60));
    assert_eq!(run(&[], &[], &blank, 0), format!("{log}exit: 0\n"));
    // Characters count, not bytes.
    let unicode: String = (0..40)
        .map(|i| format!("ş☃ñ {i} {}\n", "ü".repeat(40)))
        .collect();
    assert!(unicode.len() > 2000 && unicode.chars().count() <= 2000);
    assert_eq!(run(&[], &[], &unicode, 0), format!("{unicode}exit: 0\n"));
    // Lines over the clip widths of the last lines stay whole.
    let long: String = (0..5)
        .map(|i| format!("{i}{}\n", "x".repeat(350)))
        .collect();
    assert_eq!(run(&[], &[], &long, 0), format!("{long}exit: 0\n"));
    assert_eq!(run(&[], &[], "", 0), "exit: 0\n");
}

#[test]
fn a_cut_successful_output_says_how_many_lines_it_shows() {
    for count in [41, 500] {
        let out = run(&[], &[], &rows(1..=count), 0);
        let notice = format!("last 8 of {count} lines:");
        assert_cut(&out, &notice, &rows(count - 7..=count));
    }
    // Over 2,000 characters.
    let wide: String = (10..40)
        .map(|i| format!("{i} {}\n", "w".repeat(100)))
        .collect();
    let out = run(&[], &[], &wide, 0);
    assert!(out.starts_with("last 8 of 30 lines:\n32 www"), "{out}");
    // Over the budget.
    let out = run(&["--budget", "200"], &[], &rows(1..=30), 0);
    assert_cut(&out, "last 8 of 30 lines:", &rows(23..=30));
    // Blank lines at the end are no lines of the count.
    let out = run(&[], &[], &format!("{}\n\n\n", rows(1..=50)), 0);
    assert_cut(&out, "last 5 of 50 lines:", &rows(46..=50));
    // CRLF line ends are no redraws.
    let crlf = rows(1..=50).replace('\n', "\r\n");
    let out = run(&[], &[], &crlf, 0);
    assert!(out.starts_with("last 8 of 50 lines:\nrow 43"), "{out}");
}

#[test]
fn a_cut_output_without_a_meaningful_line_count_says_it_is_shortened() {
    let redrawn = format!("10%\r90%\n{}", rows(1..=50));
    let separated = "name\0".repeat(1000);
    let blank_end = format!("{}{}", rows(1..=50), "\n".repeat(10));
    for log in [redrawn, separated, blank_end] {
        let out = run(&[], &[], &log, 0);
        assert!(out.contains("output shortened:\n"), "{out}");
        assert!(!out.contains(" lines:\n"), "{out}");
    }
}

#[test]
fn failing_output_and_runner_digests_get_no_line_notice() {
    let out = run(&[], &[], &rows(1..=20), 2);
    assert!(out.starts_with(&format!("{}log: ", rows(13..=20))), "{out}");
    assert!(out.ends_with("\nexit: 2\n"), "{out}");
    let cargo = "     Running unittests src/lib.rs (target/debug/deps/x-1)\n\n\
                 running 2 tests\ntest a ... ok\ntest b ... ok\n\n\
                 test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n";
    let out = run(&[], &[], cargo, 0);
    assert!(
        out.starts_with("test result: ok. 2 passed; 0 failed; 0 ignored\nlog: "),
        "{out}"
    );
}

#[test]
fn json_output_keeps_its_fields_for_whole_and_cut_output() {
    for (log, start) in [
        (rows(1..=11), "row 1\n"),
        (rows(1..=60), "last 8 of 60 lines:\nrow 53\n"),
    ] {
        let out = run(&["--json"], &[], &log, 0);
        let row: Value = serde_json::from_str(&out).unwrap();
        let fields: Vec<&String> = row.as_object().unwrap().keys().collect();
        assert_eq!(fields, ["output", "truncatedChars"], "{out}");
        assert_eq!(row["truncatedChars"], 0, "{out}");
        let shown = row["output"].as_str().unwrap();
        assert!(shown.starts_with(start), "{out}");
        assert!(shown.contains("\nlog: "), "{out}");
    }
}

const LINES: &str = "BYKIT_RUN_OUTPUT_LINES";

#[test]
fn run_output_fixture() {
    if let Some(count) = std::env::var_os(LINES) {
        for i in 1..=count.to_str().unwrap().parse().unwrap() {
            println!("src/error_{i}.rs: error: row {i}");
            if i % 2 == 0 {
                eprintln!("warning {i}");
            }
        }
        std::process::exit(0);
    }
}

/// What `bykit run FLAGS` prints for a copy of this test binary named `name` that prints
/// `count` rows on stdout and half as many on stderr.
fn run_as(name: &str, flags: &[&str], count: usize) -> String {
    let home = tempdir().unwrap();
    let program = home
        .path()
        .join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
    let output = cargo_bin_cmd!("bykit")
        .current_dir(home.path())
        .env("APPDATA", home.path())
        .env("LOCALAPPDATA", home.path())
        .env("XDG_STATE_HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path())
        .env("HOME", home.path())
        .env("BYKIT_STATS", "off")
        .env_remove("BYKIT_RUN_LOG_MAX_AGE_DAYS")
        .env(LINES, count.to_string())
        .timeout(Duration::from_secs(60))
        .arg("run")
        .args(flags)
        .arg("--")
        .arg(&program)
        .args(["--exact", "run_output_fixture", "--nocapture"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn a_search_or_listing_prints_whole_when_it_fits_the_budget() {
    for name in ["rg", "grep", "ls", "find", "fd", "dir"] {
        let out = run_as(name, &[], 60);
        for i in 1..=60 {
            assert!(
                out.contains(&format!(": error: row {i}\n")),
                "{name}: {out}"
            );
        }
        assert!(out.ends_with("warning 60\nexit: 0\n"), "{name}: {out}");
        assert!(!out.contains("log: "), "{name}: {out}");
    }
    // Over the budget: its first lines.
    let out = run_as("rg", &["--budget", "400"], 60);
    assert!(
        out.contains(": error: row 1\n") && !out.contains("row 60") && out.contains("log: "),
        "{out}"
    );
    assert!(out.chars().count() <= 400, "{out}");
    // Any other program: a merged count of both streams and the libtest heading.
    let out = run_as("lister", &[], 0);
    assert!(out.contains("running 1 test"), "{out}");
}

#[test]
fn git_listings_print_whole() {
    let home = tempdir().unwrap();
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .current_dir(home.path())
            .args(args)
            .status()
            .unwrap();
        assert!(status.success());
    };
    git(&["init", "-q"]);
    for i in 100..200 {
        fs::write(home.path().join(format!("file{i}.txt")), "needle\n").unwrap();
    }
    git(&["add", "."]);
    for args in [
        &["git", "ls-files"][..],
        &["git", "-c", "core.quotePath=false", "grep", "-l", "needle"],
    ] {
        let output = cargo_bin_cmd!("bykit")
            .current_dir(home.path())
            .env("APPDATA", home.path())
            .env("LOCALAPPDATA", home.path())
            .env("XDG_STATE_HOME", home.path())
            .env("BYKIT_STATS", "off")
            .args(["run", "--"])
            .args(args)
            .output()
            .unwrap();
        let out = String::from_utf8(output.stdout).unwrap();
        assert!(out.starts_with("file100.txt\n"), "{out}");
        assert!(out.ends_with("file199.txt\nexit: 0\n"), "{out}");
        assert_eq!(out.lines().count(), 101, "{out}");
    }
}

/// `bykit run FLAGS -- COMMAND` in `dir`.
fn bykit_in(dir: &std::path::Path, flags: &[&str], command: &[&str]) -> std::process::Output {
    cargo_bin_cmd!("bykit")
        .current_dir(dir)
        .env("APPDATA", dir)
        .env("LOCALAPPDATA", dir)
        .env("XDG_STATE_HOME", dir)
        .env("XDG_CONFIG_HOME", dir)
        .env("HOME", dir)
        .env("BYKIT_STATS", "off")
        .env_remove("BYKIT_RUN_LOG_MAX_AGE_DAYS")
        .timeout(Duration::from_secs(60))
        .arg("run")
        .args(flags)
        .arg("--")
        .args(command)
        .output()
        .unwrap()
}

/// A shell script that prints `file`, after `before` in the same script.
fn print_file(before: &str, file: &str) -> Vec<String> {
    let words: &[&str] = if cfg!(windows) {
        &["powershell", "-NoProfile", "-NonInteractive", "-Command"]
    } else {
        &["sh", "-c"]
    };
    let mut command: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    command.push(format!("{before}cat {file}"));
    command
}

fn printed(flags: &[&str], before: &str, content: &str) -> (tempfile::TempDir, String) {
    // A space in the path of the log, which the hint must still name.
    let home = tempfile::Builder::new().prefix("a b ").tempdir().unwrap();
    fs::write(home.path().join("source.txt"), content).unwrap();
    let command = print_file(before, "source.txt");
    let command: Vec<&str> = command.iter().map(String::as_str).collect();
    let output = bykit_in(home.path(), flags, &command);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let out = String::from_utf8(output.stdout)
        .unwrap()
        .replace("\r\n", "\n");
    (home, out)
}

fn source(lines: usize) -> String {
    (1..=lines)
        .map(|i| format!("    throw new Error(`failed {i}`);\n"))
        .collect()
}

#[test]
fn printed_files_show_whole_up_to_a_read_page() {
    let content = source(300);
    assert!(content.len() > 4_000);
    let (_home, out) = printed(&[], "", &content);
    assert_eq!(out, format!("{content}exit: 0\n"));
    // A budget that was asked for stays.
    let (_home, out) = printed(&["--budget", "2000"], "", &content);
    assert!(out.chars().count() <= 2000, "{out}");
    assert!(
        out.starts_with("    throw new Error(`failed 1`);\n"),
        "{out}"
    );
    assert!(out.contains(" of 300 · rest: bykit read "), "{out}");
}

#[test]
fn a_long_printed_file_gives_its_first_lines_and_a_command_for_the_rest() {
    let content = source(2000);
    let (home, out) = printed(&[], "", &content);
    assert!(out.chars().count() <= 16_000, "{}", out.len());
    let (shown, end) = out.split_once("lines 1-").unwrap();
    assert!(content.starts_with(shown), "{shown}");
    let last = shown.lines().count();
    assert!(last > 300);
    let mut end = end.lines();
    let hint = end.next().unwrap();
    let start = format!("{last} of 2000 · rest: bykit read ");
    assert!(hint.starts_with(&start), "{hint}");
    assert!(end.next().unwrap().starts_with("log: "), "{out}");
    assert_eq!(end.next(), Some("exit: 0"));
    // The command as printed. Its path has quotes only when it needs them.
    let (_, rest) = hint.split_once("bykit read ").unwrap();
    let (log, range) = rest.split_once(" --lines ").unwrap();
    assert_eq!(log.starts_with('\''), log.contains(' '), "{hint}");
    let log = log.trim_matches('\'');
    assert_eq!(range, format!("{}:2000", last + 1));
    let read = cargo_bin_cmd!("bykit")
        .current_dir(home.path())
        .env("BYKIT_STATS", "off")
        .args(["read", log, "--lines", range])
        .output()
        .unwrap();
    let read = String::from_utf8(read.stdout).unwrap();
    assert!(read.contains(&format!("failed {}`", last + 1)), "{read}");
}

#[test]
fn scripts_that_do_more_and_credentials_show_as_before() {
    let content = source(300);
    let (_home, out) = printed(&[], "echo start; unknown-program-x 2>&1; ", &content);
    assert!(!out.contains("failed 150`"), "{out}");
    assert!(out.contains("log: "), "{out}");
    let secret = format!("{content}password = \"hunter2hunter2\"\n{content}");
    let (_home, out) = printed(&[], "", &secret);
    assert!(out.contains("log: ") && !out.contains("rest: "), "{out}");
}
