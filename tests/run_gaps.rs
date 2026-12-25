use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, Write},
    path::Path,
    process::Output,
    time::{Duration, SystemTime},
};
use tempfile::tempdir;

const INPUT: &str = "BYKIT_RUN_GAPS_INPUT";
const FIXTURE: [&str; 3] = ["--exact", "run_gaps_fixture", "--nocapture"];

#[test]
fn run_gaps_fixture() {
    let Some(path) = std::env::var_os(INPUT) else {
        return;
    };
    let mut out = io::stdout().lock();
    out.write_all(&fs::read(path).unwrap()).unwrap();
    out.flush().unwrap();
    if std::env::var_os("BYKIT_RUN_GAPS_PAUSE").is_some() {
        drop(out);
        std::thread::sleep(Duration::from_secs(5));
    }
    std::process::exit(0);
}

fn bykit(home: &Path) -> Command {
    let mut command = cargo_bin_cmd!("bykit");
    command
        .current_dir(home)
        .env("APPDATA", home)
        .env("LOCALAPPDATA", home)
        .env("XDG_CONFIG_HOME", home)
        .env("XDG_STATE_HOME", home)
        .env("HOME", home)
        .env("BYKIT_STATS", "off")
        .env_remove("BYKIT_RUN_LOG_MAX_AGE_DAYS")
        .timeout(Duration::from_secs(30));
    command
}

fn run(command: &mut Command, home: &Path, bytes: &[u8]) -> Output {
    let input = home.join("input.txt");
    fs::write(&input, bytes).unwrap();
    command
        .env(INPUT, input)
        .arg("--")
        .arg(std::env::current_exe().unwrap())
        .args(FIXTURE)
        .output()
        .unwrap()
}

fn only_log(home: &Path) -> std::path::PathBuf {
    let mut entries = fs::read_dir(home.join("bykit/logs")).unwrap();
    let path = entries.next().unwrap().unwrap().path();
    assert!(entries.next().is_none());
    path
}

#[test]
fn json_budget_counts_escapes_and_keeps_last_lines_and_footer() {
    let home = tempdir().unwrap();
    let escaped = "\"\\\t☃".repeat(40);
    let lines = format!("{}\nfinal check\n2 failed, 3 passed\n", escaped.repeat(3));
    let output = run(
        bykit(home.path()).args(["run", "--json", "--budget", "300"]),
        home.path(),
        lines.as_bytes(),
    );
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.chars().count() <= 300, "{stdout}");
    let row: Value = serde_json::from_str(&stdout).unwrap();
    let shown = row["output"].as_str().unwrap();
    assert!(shown.contains("final check\n2 failed, 3 passed\nlog: "));
    assert!(shown.ends_with("exit: 0"), "{shown}");
    assert!(row["truncatedChars"].as_u64().is_some_and(|n| n > 0));

    for (budget, expected) in [
        ("50", json!({"output":"exit: 0"})),
        ("3", json!({})),
        ("1", json!(0)),
    ] {
        let output = run(
            bykit(home.path()).args(["run", "--json", "--budget", budget]),
            home.path(),
            b"",
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.chars().count() <= budget.parse::<usize>().unwrap());
        let result: Value = serde_json::from_str(&stdout).unwrap();
        if expected.get("output").is_some() {
            assert_eq!(result["output"], expected["output"]);
        } else {
            assert_eq!(result, expected);
        }
    }
}

#[test]
fn utf16_bom_decodes_selection_without_rewriting_log() {
    for (little, bom) in [(true, true), (false, true), (true, false)] {
        let home = tempdir().unwrap();
        let fixture = format!(
            "error: rejected 🚧\n{}last line ☃\n",
            "working\n".repeat(12)
        );
        let mut bytes = if !bom {
            Vec::new()
        } else if little {
            vec![0xff, 0xfe]
        } else {
            vec![0xfe, 0xff]
        };
        for unit in fixture.encode_utf16() {
            bytes.extend(if little {
                unit.to_le_bytes()
            } else {
                unit.to_be_bytes()
            });
        }
        // Use a raw writer so the BOM is the first bytes of the command's output.
        #[cfg(windows)]
        let shell = (
            "powershell.exe",
            vec![
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$b=[IO.File]::ReadAllBytes('input.txt'); [Console]::OpenStandardOutput().Write($b,0,$b.Length)",
            ],
        );
        #[cfg(unix)]
        let shell = ("cat", vec!["input.txt"]);
        fs::write(home.path().join("input.txt"), &bytes).unwrap();
        let output = bykit(home.path())
            .args(["run", "--", shell.0])
            .args(shell.1)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let shown = String::from_utf8(output.stdout).unwrap();
        assert_eq!(shown.contains("error: rejected 🚧"), bom, "{shown}");
        assert_eq!(shown.contains("last line ☃"), bom, "{shown}");
        assert_eq!(fs::read(only_log(home.path())).unwrap(), bytes);
    }
}

#[test]
fn long_line_is_checked_past_cut_color_and_reports_possible_hits() {
    let home = tempdir().unwrap();
    let suffix = "x".repeat(16 * 1024 - "FAIL after color ".len() - 2);
    let fixture = format!(
        "error: first {} error TS1: middle {} \x1b[31mFAIL after color {suffix}\n{}last\n",
        "a".repeat(20_000),
        "b".repeat(20_000),
        "working\n".repeat(12)
    );
    let output = run(
        bykit(home.path()).arg("run"),
        home.path(),
        fixture.as_bytes(),
    );
    let shown = String::from_utf8(output.stdout).unwrap();
    assert!(shown.contains("error: first"), "{shown}");
    assert!(shown.contains("FAIL after color"), "{shown}");
    assert!(shown.contains("long lines may contain additional hits"));
    assert!(shown.contains("error TS1: middle"), "{shown}");
    assert!(shown.contains("last\nlog: "));
}

#[test]
fn log_pruning_is_opt_in_and_skips_open_and_unrelated_files() {
    let home = tempdir().unwrap();
    let directory = home.path().join("bykit/logs");
    fs::create_dir_all(&directory).unwrap();
    #[cfg(unix)]
    for path in [directory.parent().unwrap(), &directory] {
        use std::os::unix::fs::PermissionsExt;
        // Nothing is deleted where another user could write.
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let old = SystemTime::now() - Duration::from_secs(2 * 86_400);
    let stale = |name: &str| {
        let path = directory.join(name);
        fs::File::create(&path).unwrap().set_modified(old).unwrap();
        path
    };
    let removable = stale("run-kept-a1b2c3.log");
    let current = stale("bk-b2c3d4.log");
    let other = stale("bk-not-a-retained-log.log");
    let busy = stale("run-kept-d4e5f6.log");
    let legacy = stale("run-a1b2c3.log");
    let unrelated = stale("run-kept-not-by-kit.log");
    #[cfg(unix)]
    let link = {
        let path = directory.join("run-kept-abc123.log");
        std::os::unix::fs::symlink(&legacy, &path).unwrap();
        path
    };
    let held = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&busy)
        .unwrap();
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        assert_eq!(
            unsafe { libc::flock(held.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
            0
        );
    }
    assert!(run(bykit(home.path()).arg("run"), home.path(), b"first")
        .status
        .success());
    assert!(removable.exists());
    assert!(current.exists());
    let output = run(
        bykit(home.path())
            .env("BYKIT_RUN_LOG_MAX_AGE_DAYS", "1")
            .arg("run"),
        home.path(),
        // More than prints whole, so that the output has a `log:` line.
        "second\n".repeat(41).as_bytes(),
    );
    assert!(output.status.success());
    assert!(!removable.exists());
    assert!(!current.exists() && other.exists());
    assert!(busy.exists() && legacy.exists() && unrelated.exists());
    #[cfg(unix)]
    assert!(fs::symlink_metadata(link).unwrap().is_symlink());
    let shown = String::from_utf8(output.stdout).unwrap();
    let path = shown
        .lines()
        .find_map(|line| line.strip_prefix("log: "))
        .unwrap();
    assert!(home.path().join(path).is_file());
    assert!(Path::new(path)
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("bk-"));
    drop(held);
}

#[cfg(unix)]
#[test]
fn unix_grace_reaches_a_check_group_and_escalates_after_term() {
    let home = tempdir().unwrap();
    let config = json!({"checks":{"changed":["sh", "-c",
        "trap 'echo TERM-seen' TERM; for i in 1 2 3 4 5 6 7 8; do sleep 1; done"
    ]}});
    fs::write(home.path().join("bykit.json"), config.to_string()).unwrap();
    let output = bykit(home.path())
        .args(["check", "--timeout", "2", "--grace", "1"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(124));
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(text.contains("TERM-seen"), "{text}");
    assert!(text.contains("exit: 124 (deadline exceeded)"));
    assert_eq!(
        bykit(home.path())
            .args(["run", "--grace", "61", "--", "sh", "-c", "exit 0"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(2),
    );
    let signal = bykit(home.path())
        .args(["run", "--", "sh", "-c", "kill -TERM $$"])
        .output()
        .unwrap();
    assert_eq!(signal.status.code(), Some(128 + libc::SIGTERM));
    assert!(String::from_utf8(signal.stderr).unwrap().contains(&format!(
        "exit: {} (signal {})",
        128 + libc::SIGTERM,
        libc::SIGTERM
    )));
}

#[cfg(windows)]
#[test]
fn windows_rejects_grace_before_spawning() {
    let home = tempdir().unwrap();
    bykit(home.path())
        .args(["run", "--grace", "1", "--", "no-such-command"])
        .assert()
        .code(2)
        .stderr("--grace is supported only on Unix\n");
}

#[cfg(unix)]
#[test]
fn log_directories_are_made_private_or_replaced() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let home = tempdir().unwrap();
    let temp = home.path().join("temp");
    fs::create_dir(&temp).unwrap();
    // SAFETY: geteuid has no inputs.
    let fallback = temp.join(format!("bykit-{}", unsafe { libc::geteuid() }));
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let count = |path: &Path| fs::read_dir(path.join("logs")).unwrap().count();
    let run = |home_variable: &Path| {
        let output = bykit(home.path())
            .env_remove("XDG_STATE_HOME")
            .env("HOME", home_variable)
            .env("TMPDIR", &temp)
            .args(["run", "--", "true"])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    };
    // As an older version can have left them.
    let state = home.path().join(".local/state/bykit");
    fs::create_dir_all(state.join("logs")).unwrap();
    for (path, mode) in [(state.clone(), 0o775), (state.join("logs"), 0o755)] {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }
    run(home.path());
    assert_eq!((mode(&state), mode(&state.join("logs"))), (0o755, 0o700));
    assert_eq!(count(&state), 1);
    assert!(!fallback.exists());
    // A HOME where nothing can be created.
    let file = home.path().join("file");
    fs::write(&file, "").unwrap();
    run(&file);
    assert_eq!((mode(&fallback), count(&fallback)), (0o700, 1));
    // A link is not followed, and what it leads to stays as it is.
    let linked = home.path().join("linked");
    let target = home.path().join("target");
    fs::create_dir_all(linked.join(".local/state")).unwrap();
    fs::create_dir(&target).unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o775)).unwrap();
    symlink(&target, linked.join(".local/state/bykit")).unwrap();
    run(&linked);
    assert_eq!((mode(&target), count(&fallback)), (0o775, 2));
    assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn log_survives_forced_parent_exit_in_private_home_state() {
    use std::os::unix::fs::PermissionsExt;
    use std::process::{Command as StdCommand, Stdio};
    let home = tempdir().unwrap();
    let input = home.path().join("input.txt");
    fs::write(&input, b"early output").unwrap();
    let mut parent = StdCommand::new(env!("CARGO_BIN_EXE_bykit"))
        .current_dir(home.path())
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path())
        .env("BYKIT_STATS", "off")
        .env_remove("XDG_STATE_HOME")
        .env_remove("BYKIT_RUN_LOG_MAX_AGE_DAYS")
        .env(INPUT, input)
        .env("BYKIT_RUN_GAPS_PAUSE", "1")
        .args(["run", "--timeout", "7", "--"])
        .arg(std::env::current_exe().unwrap())
        .args(FIXTURE)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let directory = home.path().join(".local/state/bykit/logs");
    let start = std::time::Instant::now();
    let path = loop {
        let path = fs::read_dir(&directory).ok().and_then(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .find(|path| fs::read(path).is_ok_and(|bytes| bytes.ends_with(b"early output")))
        });
        if path.is_some() || start.elapsed() > Duration::from_secs(4) {
            break path;
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    parent.kill().unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    loop {
        if parent.try_wait().unwrap().is_some() {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(
        fs::metadata(directory).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert!(fs::read(path.unwrap()).unwrap().ends_with(b"early output"));
}

#[test]
fn saved_log_evidence_has_physical_lines_and_searches_explicit_history() {
    let home = tempdir().unwrap();
    let dir = home.path().join("history");
    fs::create_dir(&dir).unwrap();
    let first = b"progress 1\rprogress 2\n\x1b[31mFAIL tests/first.ts\x1b[0m\nAssertionError: first assertion\nok\n";
    fs::write(dir.join("first.log"), first).unwrap();
    fs::write(
        dir.join("second.log"),
        b"ok\nFAIL tests/second.ts\rprogress\n",
    )
    .unwrap();
    fs::write(dir.join("ignored.txt"), b"FAIL ignored\n").unwrap();
    let output = bykit(home.path())
        .args(["log", "history", "--all"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(
        text.contains("history/first.log:2: FAIL tests/first.ts"),
        "{text}"
    );
    assert!(
        text.contains("history/second.log:2: FAIL tests/second.ts"),
        "{text}"
    );
    assert!(
        !text.contains('\x1b') && !text.contains("ignored"),
        "{text}"
    );
    let output = bykit(home.path())
        .args(["log", "history", "--match", "second", "--all"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(
        text.contains("history/second.log:2: FAIL tests/second.ts"),
        "{text}"
    );
    assert!(!text.contains("first"), "{text}");
    assert_eq!(fs::read(dir.join("first.log")).unwrap(), first);

    fs::write(home.path().join("long.log"), "FAIL test\n".repeat(2_001)).unwrap();
    let output = bykit(home.path())
        .args(["log", "long.log", "--all"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("stopped after 2000 results"));
    assert!(text.contains("long.log:2000: FAIL"));
    assert!(!text.contains("long.log:2001: FAIL"));
}

#[test]
fn log_groups_before_the_cap_and_keeps_exact_locations_and_counts() {
    let home = tempdir().unwrap();
    let mut log = String::new();
    for n in 0..2_100 {
        log.push_str(&format!(
            "2026-12-21T00:00:00.{n:06}Z ERROR request_id={n:08x} src/a.ts:3 status=502 order_id=7\n"
        ));
    }
    log.push_str("ok\n");
    for detail in [
        "src/a.ts:8 status=502 order_id=7",
        "src/a.ts:3 status=503 order_id=7",
        "src/a.ts:3 status=502 order_id=8",
    ] {
        log.push_str(&format!(
            "2026-12-21T00:00:02Z ERROR request_id=deadbeef {detail}\n"
        ));
    }
    log.push_str("ERROR: root cause at lib/db.rs:88:14");
    fs::write(home.path().join("a.log"), &log).unwrap();
    fs::write(home.path().join("b.log"), log.lines().next().unwrap()).unwrap();
    let out = bykit(home.path())
        .args(["log", "a.log", "b.log", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let row: Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(row["total"], 2105);
    assert!(row.get("partial").is_none());
    let text = row["output"].as_str().unwrap();
    assert_eq!(text.lines().count(), 6, "{text}");
    assert!(
        text.starts_with(&format!(
            "a.log:1: {}  (×2100, last line 2100)\n",
            log.lines().next().unwrap()
        )),
        "{text}"
    );
    for (index, line) in log.lines().enumerate().skip(2101) {
        assert!(
            text.contains(&format!("a.log:{}: {line}", index + 1)),
            "{text}"
        );
    }
    assert!(
        text.ends_with(&format!("b.log:1: {}", log.lines().next().unwrap())),
        "{text}"
    );
}

#[test]
fn log_folds_stdin_metadata_but_preserves_individual_hits_on_request() {
    let home = tempdir().unwrap();
    let log = concat!(
        "ERROR: disk full\n",
        r#"{"time":"2026-12-01T05:04:10Z","level":"error","traceId":"abc123","userId":44}"#,
        "\n\x1b[31mERROR: disk full\x1b[0m\n",
        r#"{"time":"2026-12-01T05:04:12Z","level":"error","traceId":"def456","userId":44}"#,
    );
    let show = |flags: &[&str]| {
        let out = bykit(home.path())
            .args(["log", "-"])
            .args(flags)
            .write_stdin(log)
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        String::from_utf8(out).unwrap()
    };
    let grouped = show(&[]);
    assert_eq!(grouped.matches("stdin:").count(), 2, "{grouped}");
    assert!(grouped.contains("stdin:1: ERROR: disk full  (×2, last line 3)"));
    assert!(grouped.contains(r#""abc123","userId":44}  (×2, last line 4)"#));
    for text in [show(&["--all"]), show(&["--match", "(?i)error"])] {
        assert_eq!(text.matches("stdin:").count(), 4, "{text}");
        assert!(text.contains("stdin:3: ERROR: disk full"));
        assert!(text.contains("def456"));
    }
}

#[test]
fn log_keeps_ambiguous_ids_and_clipped_excerpts_separate() {
    let home = tempdir().unwrap();
    let prefix = format!("ERROR: {}", "x".repeat(400));
    let mut log = format!("{prefix} one\n{prefix} two\n");
    for value in [
        "request_id=missing",
        "request_id=unknown",
        "request_id=4/test.ts",
        "request_id=5/test.ts",
        "payment_request_id=7",
        "payment_request_id=8",
        "payment_id=7",
        "payment_id=8",
        "value changed from 01:02:03",
        "value changed from 01:03:04",
    ] {
        log.push_str(&format!("ERROR: {value}\n"));
    }
    let out = bykit(home.path())
        .args(["log", "-"])
        .write_stdin(log)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert_eq!(text.matches("stdin:").count(), 12, "{text}");
    assert!(!text.contains('×'), "{text}");
}

#[test]
fn generic_run_keeps_distinct_failures_after_a_trace_id_flood() {
    let home = tempdir().unwrap();
    let mut log = String::new();
    for n in 0..600 {
        log.push_str(&format!(
            "[12:34:56.{n:03}] [ERROR] trace_id={n:08x} lib/a.rs:11 status=502\n"
        ));
    }
    log.push_str("[12:34:57.000] [ERROR] trace_id=00000000 lib/a.rs:22 status=502\n");
    log.push_str("ERROR: root cause at lib/db.rs:88:14\n");
    log.push_str(&"done\n".repeat(10));
    let text = printed(home.path(), &["--budget", "900"], &log);
    assert!(
        text.contains("lib/a.rs:11 status=502  (×600 similar)"),
        "{text}"
    );
    assert!(text.contains("lib/a.rs:22 status=502"), "{text}");
    assert!(
        text.contains("ERROR: root cause at lib/db.rs:88:14"),
        "{text}"
    );
    assert!(text.matches("lib/a.rs:11").count() <= 2, "{text}");
    assert!(fs::read_to_string(only_log(home.path()))
        .unwrap()
        .ends_with(&log));
}

/// What `bykit run FLAGS` prints for a program that prints `log` (after the fixture's own two
/// lines) and exits with 0.
fn printed(home: &Path, flags: &[&str], log: &str) -> String {
    let output = run(bykit(home).arg("run").args(flags), home, log.as_bytes());
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn a_whole_short_output_leaves_out_the_log_path() {
    let home = tempdir().unwrap();
    // The fixture prints a blank line and `running 1 test` first.
    let text = printed(home.path(), &[], "all good\n");
    assert_eq!(text, "\nrunning 1 test\nall good\nexit: 0\n");
    // The log still has every line.
    let log = fs::read_to_string(only_log(home.path())).unwrap();
    assert!(log.ends_with("running 1 test\nall good\n"), "{log:?}");

    // More lines or characters than print whole, `--json`, a budget too small for the whole
    // output or a deadline keep the path.
    let lines: String = (0..39).map(|i| format!("step {i}\n")).collect();
    let long = format!("{}\n", "x".repeat(2001));
    let wide = format!("{}\n", "y".repeat(150)).repeat(6);
    let cases: [(&[&str], &str); 4] = [
        (&[], &lines),
        (&[], &long),
        (&["--json"], "all good\n"),
        (&["--budget", "300"], &wide),
    ];
    for (flags, log) in cases {
        let text = printed(home.path(), flags, log);
        assert!(text.contains("log: "), "{flags:?}: {text}");
    }
    let output = run(
        bykit(home.path())
            .env("BYKIT_RUN_GAPS_PAUSE", "1")
            .args(["run", "--timeout", "1"]),
        home.path(),
        b"all good\n",
    );
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(text.contains("\nlog: "), "{text}");
    assert!(text.contains("exit: 124 (deadline exceeded)"), "{text}");
}

#[test]
fn passing_tests_are_neither_context_nor_last_lines_below_a_failure() {
    let home = tempdir().unwrap();
    let steps: String = (0..20).map(|i| format!("step {i} done\n")).collect();
    let log = format!(
        "FAIL tests/a.test.ts\n  expected 1 to be 2\n✓ tests/b.test.ts\n  b printed this\n{steps}✓ tests/c.test.ts\n\n✓ tests/d.test.ts\n\nTests  1 failed | 3 passed (4)\n"
    );
    let text = printed(home.path(), &[], &log);
    assert!(
        text.starts_with("\nrunning 1 test\nFAIL tests/a.test.ts\n  expected 1 to be 2\n… last lines:\nstep 17 done\nstep 18 done\nstep 19 done\n\nTests  1 failed | 3 passed (4)\nlog: "),
        "{text}"
    );
    // The last line stays, even when it is a passing test.
    let text = printed(home.path(), &[], &format!("{log}✓ tests/e.test.ts\n"));
    assert!(
        text.contains("… last lines:\nstep 18 done\nstep 19 done\n\nTests  1 failed | 3 passed (4)\n✓ tests/e.test.ts\nlog: "),
        "{text}"
    );
}

/// A passing test suite often logs the same warning once per module.
#[test]
fn a_passing_run_folds_log_lines_that_differ_only_in_their_fields() {
    let home = tempdir().unwrap();
    let mut log = String::new();
    for name in ["billing", "catalog", "orders", "tax", "returns", "support"] {
        log.push_str(&format!(
            "[warn] permissions: denied permission=\"{name}:write\" stack=[\"Error: missing permission {name}:write\"]\n"
        ));
        log.push_str(&"ok module\n".repeat(4));
    }
    // The message is in a field here, or differs before the fields.
    log.push_str("level=error msg=\"disk is full\" host=a\n");
    log.push_str("level=error msg=\"lost the database\" host=a\n");
    log.push_str("ERROR while saving draft id=1\nERROR while saving order id=1\n");
    log.push_str(&"ok module\n".repeat(20));
    log.push_str("24 passed, 0 failed\n");
    let text = printed(home.path(), &[], &log);
    assert!(text.contains("billing:write"), "{text}");
    assert!(text.contains("(×6 similar, 4 more in log)"), "{text}");
    assert_eq!(text.matches("[warn]").count(), 2, "{text}");
    for kept in [
        "disk is full",
        "lost the database",
        "saving draft",
        "saving order",
    ] {
        assert!(text.contains(kept), "{kept}: {text}");
    }
    assert!(text.contains("24 passed, 0 failed"), "{text}");
}

#[test]
fn log_expands_a_pattern_also_over_ignored_logs() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("logs")).unwrap();
    fs::write(dir.path().join(".gitignore"), "*.log\n").unwrap();
    fs::write(dir.path().join("logs/a.log"), "ERROR: from a\n").unwrap();
    fs::write(dir.path().join("logs/b.log"), "ERROR: from b\n").unwrap();
    let out = cargo_bin_cmd!("bykit")
        .current_dir(dir.path())
        .env("BYKIT_STATS", "off")
        .args(["log", "logs/*.log"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("from a") && text.contains("from b"), "{text}");
}
