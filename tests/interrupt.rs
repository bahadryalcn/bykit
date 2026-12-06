//! A signal to bykit while it waits for a program it started (Unix). The program leads a
//! process group of its own, so the signal does not reach it: bykit has to stop it, with all
//! that it started, before bykit itself ends. Every process stopped here is started by
//! these tests.
#![cfg(unix)]

use std::{
    fs,
    io::{Read, Seek},
    os::unix::{
        fs::PermissionsExt,
        process::{CommandExt, ExitStatusExt},
    },
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};
use tempfile::{tempdir, tempfile, TempDir};

const SIGNALS: [(i32, &str); 3] = [
    (libc::SIGINT, "SIGINT"),
    (libc::SIGTERM, "SIGTERM"),
    (libc::SIGHUP, "SIGHUP"),
];

/// A shell with two background jobs, as a test runner or a dev server has helpers. The pid
/// of each is written to the current directory, `shell.pid` last. A shell without job
/// control makes its background jobs ignore SIGINT.
const TREE: &str = "sleep 300 & echo $! > one.pid; sleep 300 & echo $! > two.pid; \
                    echo started; echo $$ > shell.pid; wait";

/// A shell that ignores the three signals, and so does the `sleep` it starts.
const DEAF: &str = "trap '' INT TERM HUP; echo started; echo $$ > shell.pid; \
                    while :; do sleep 1; done";

/// One bykit call that a test interrupts. Its output goes to files, not to pipes: a process
/// left running would hold a pipe open.
struct Call {
    dir: TempDir,
    child: Child,
    output: [fs::File; 2],
    started: Instant,
}

impl Call {
    /// Starts bykit in a new directory that `prepare` can fill and add settings for.
    fn start(args: &[&str], prepare: impl FnOnce(&Path, &mut Command)) -> Self {
        let dir = tempdir().unwrap();
        let home = dir.path();
        let output = [tempfile().unwrap(), tempfile().unwrap()];
        let mut command = Command::new(env!("CARGO_BIN_EXE_bykit"));
        command
            .current_dir(home)
            .env("XDG_CONFIG_HOME", home)
            .env("XDG_STATE_HOME", home)
            .env("HOME", home)
            .env("BYKIT_STATS", "off")
            .env_remove("BYKIT_RUN_LOG_MAX_AGE_DAYS")
            .args(args)
            .stdin(Stdio::null())
            .stdout(output[0].try_clone().unwrap())
            .stderr(output[1].try_clone().unwrap());
        // Whoever runs the tests may ignore some of the signals (`nohup`, a background job
        // of a shell), and bykit would then ignore them too.
        // SAFETY: signal is async-signal-safe.
        unsafe {
            command.pre_exec(|| {
                for (signal, _) in SIGNALS {
                    libc::signal(signal, libc::SIG_DFL);
                }
                Ok(())
            });
        }
        prepare(home, &mut command);
        let child = command.spawn().unwrap();
        Self {
            dir,
            child,
            output,
            started: Instant::now(),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// Waits until the program has written the pid file `name`, and returns the pid.
    fn pid(&self, name: &str) -> i32 {
        let limit = Instant::now() + Duration::from_secs(20);
        loop {
            let text = fs::read_to_string(self.path(name)).unwrap_or_default();
            if let Some(pid) = text.strip_suffix('\n').and_then(|pid| pid.parse().ok()) {
                return pid;
            }
            assert!(Instant::now() < limit, "{name} was never written");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn signal(&self, signal: i32) {
        // SAFETY: plain system call on the child of this test, which is not reaped yet.
        assert_eq!(unsafe { libc::kill(self.child.id() as i32, signal) }, 0);
    }

    /// How bykit ended, within `seconds` after its start, and what it printed.
    fn end(&mut self, seconds: u64) -> (ExitStatus, String, String) {
        let limit = self.started + Duration::from_secs(seconds);
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            if Instant::now() >= limit {
                let _ = self.child.kill();
                panic!("bykit did not end within {seconds}s");
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let [out, error] = [0, 1].map(|at| {
            let mut text = String::new();
            self.output[at].rewind().unwrap();
            self.output[at].read_to_string(&mut text).unwrap();
            text
        });
        (status, out, error)
    }
}

/// The processes of a test's program. Those still running at the end of the test are killed,
/// so a failed test leaves nothing behind.
struct Started(Vec<i32>);

impl Started {
    /// Fails unless all of them are gone within a few seconds.
    fn are_gone(&self) {
        let limit = Instant::now() + Duration::from_secs(5);
        loop {
            let left: Vec<i32> = self.0.iter().copied().filter(|&pid| runs(pid)).collect();
            if left.is_empty() {
                return;
            }
            assert!(Instant::now() < limit, "still running: {left:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        for &pid in &self.0 {
            // SAFETY: plain system call. The pid is still that of the test's own process,
            // or of none, so shortly after the test started it.
            unsafe {
                libc::kill(pid, libc::SIGKILL);
            }
        }
    }
}

/// Whether `pid` is a running process. One that has ended but that its new parent has not
/// waited for yet does not count.
fn runs(pid: i32) -> bool {
    // SAFETY: signal 0 is never delivered.
    if unsafe { libc::kill(pid, 0) } != 0 {
        return false;
    }
    // After the pid and the name in brackets comes the state, `Z` for such a process.
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    let ended = stat
        .rsplit_once(')')
        .is_some_and(|(_, rest)| rest.trim_start().starts_with('Z'));
    !ended
}

/// `run` stops the command and its background jobs, prints the output so far, the log and
/// the signal, and exits with 128 + signal. It does not wait out `--grace` when the command
/// ends at once: the background jobs ignore SIGINT and are killed as soon as the shell ended.
#[test]
fn a_signal_to_run_stops_the_command_and_its_group() {
    for (signal, name) in SIGNALS {
        let mut call = Call::start(&["run", "--grace", "30", "--", "sh", "-c", TREE], |_, _| {});
        let started = Started(
            ["one.pid", "two.pid", "shell.pid"]
                .map(|n| call.pid(n))
                .to_vec(),
        );
        call.signal(signal);
        let (status, out, error) = call.end(20);
        assert_eq!(
            status.code(),
            Some(128 + signal),
            "{name}: {status} {error}"
        );
        assert_eq!(out, "", "{name}");
        assert!(error.starts_with("started\nlog: "), "{name}: {error}");
        let footer = format!("\nexit: {} (interrupted by {name})\n", 128 + signal);
        assert!(error.ends_with(&footer), "{name}: {error}");
        started.are_gone();
    }
}

/// A command that ignores the signal gets the time of `--grace`, then SIGKILL.
#[test]
fn a_command_that_ignores_the_signal_is_killed_after_the_grace() {
    let mut call = Call::start(&["run", "--grace", "1", "--", "sh", "-c", DEAF], |_, _| {});
    let started = Started(vec![call.pid("shell.pid")]);
    let sent = Instant::now();
    call.signal(libc::SIGTERM);
    let (status, _, error) = call.end(20);
    assert!(
        sent.elapsed() >= Duration::from_secs(1),
        "no time was given"
    );
    assert_eq!(status.code(), Some(128 + libc::SIGTERM), "{status} {error}");
    assert!(error.contains("(interrupted by SIGTERM)"), "{error}");
    started.are_gone();
    // The group of the shell: its `sleep` is gone too.
    // SAFETY: signal 0 is never delivered.
    assert_ne!(unsafe { libc::kill(-started.0[0], 0) }, 0);
}

/// Whoever sends a second signal does not want to wait: the group is killed at once.
#[test]
fn a_second_signal_ends_the_grace() {
    let mut call = Call::start(&["run", "--grace", "60", "--", "sh", "-c", DEAF], |_, _| {});
    let started = Started(vec![call.pid("shell.pid")]);
    call.signal(libc::SIGINT);
    std::thread::sleep(Duration::from_millis(300));
    call.signal(libc::SIGINT);
    let (status, _, error) = call.end(20);
    assert_eq!(status.code(), Some(128 + libc::SIGINT), "{status} {error}");
    assert!(error.contains("(interrupted by SIGINT)"), "{error}");
    started.are_gone();
}

/// The same for a deadline with `--grace`: a signal to bykit ends the wait.
#[test]
fn a_signal_ends_the_grace_of_a_deadline() {
    let args = [
        "run",
        "--timeout",
        "1",
        "--grace",
        "60",
        "--",
        "sh",
        "-c",
        DEAF,
    ];
    let mut call = Call::start(&args, |_, _| {});
    let started = Started(vec![call.pid("shell.pid")]);
    // The deadline has passed, and the command has SIGTERM and 60 seconds.
    std::thread::sleep(Duration::from_secs(2));
    call.signal(libc::SIGTERM);
    let (status, _, error) = call.end(20);
    assert_eq!(status.code(), Some(128 + libc::SIGTERM), "{status} {error}");
    assert!(error.contains("(interrupted by SIGTERM)"), "{error}");
    started.are_gone();
}

/// `check` stops the check that runs and starts none of the others, also with `--keep-going`.
#[test]
fn a_signal_to_check_stops_the_check_and_starts_no_other() {
    let mut call = Call::start(&["check", "slow", "next", "--keep-going"], |home, _| {
        let config = serde_json::json!({"checks": {
            "slow": ["sh", "-c", TREE],
            "next": ["sh", "-c", "echo ran > next.ran"],
        }});
        fs::write(home.join("bykit.json"), config.to_string()).unwrap();
    });
    let started = Started(
        ["one.pid", "two.pid", "shell.pid"]
            .map(|n| call.pid(n))
            .to_vec(),
    );
    call.signal(libc::SIGTERM);
    let (status, _, error) = call.end(20);
    assert_eq!(status.code(), Some(128 + libc::SIGTERM), "{status} {error}");
    assert!(
        error.contains("slow: exit 143 (interrupted by SIGTERM)  log: "),
        "{error}"
    );
    assert!(error.contains("next: not run"), "{error}");
    assert!(!call.path("next.ran").exists(), "the next check ran");
    started.are_gone();
}

/// `ask` kills its program and what that started, and fails with 128 + signal.
#[test]
fn a_signal_to_ask_kills_the_program() {
    const REQUEST: &str = r#"{"model": "any", "state": {"title": "t"}, "questions": {
        "area": {"type": "choice", "instructions": "Which?", "criteria": {"A": "a", "B": "b"}}}}"#;
    let mut call = Call::start(&["ask", "--file", "request.json"], |home, command| {
        fs::write(home.join("request.json"), REQUEST).unwrap();
        fs::create_dir(home.join("bykit")).unwrap();
        // The program starts in the folder of its configuration.
        let config = serde_json::json!({"ask": {"command": ["sh", "-c", TREE]}});
        fs::write(home.join("bykit/bykit.json"), config.to_string()).unwrap();
        command.env("BYKIT_STATS", "on");
    });
    let pids = ["one.pid", "two.pid", "shell.pid"].map(|n| call.pid(&format!("bykit/{n}")));
    let started = Started(pids.to_vec());
    call.signal(libc::SIGTERM);
    let (status, out, error) = call.end(20);
    assert_eq!(status.code(), Some(128 + libc::SIGTERM), "{status} {error}");
    assert_eq!(out, "");
    assert_eq!(
        error,
        "error: the ask command was interrupted by SIGTERM and was killed\n"
    );
    let stats = fs::read_to_string(call.path("bykit/stats.jsonl")).unwrap();
    let row: serde_json::Value = serde_json::from_str(stats.lines().last().unwrap()).unwrap();
    assert_eq!(
        (&row["reason"], &row["exit"]),
        (&"interrupted".into(), &143.into())
    );
    started.are_gone();
}

/// A one-shot `page` stops its browser with the browser's children and deletes the profile.
/// The "browser" is a script that never becomes ready, so bykit waits for it to start.
#[test]
fn a_signal_to_a_one_shot_page_stops_the_browser_and_deletes_the_profile() {
    for (signal, name) in SIGNALS {
        let args = ["page", "http://127.0.0.1:1/", "--timeout", "60"];
        let mut call = Call::start(&args, |home, command| {
            let browser = home.join("browser.sh");
            let script = format!("#!/bin/sh\ncd '{}'\n{TREE}\n", home.display());
            fs::write(&browser, script).unwrap();
            fs::set_permissions(&browser, fs::Permissions::from_mode(0o755)).unwrap();
            fs::create_dir(home.join("temp")).unwrap();
            command
                .env("BYKIT_BROWSER", browser)
                .env("TMPDIR", home.join("temp"));
        });
        let started = Started(
            ["one.pid", "two.pid", "shell.pid"]
                .map(|n| call.pid(n))
                .to_vec(),
        );
        assert_eq!(
            fs::read_dir(call.path("temp")).unwrap().count(),
            1,
            "{name}"
        );
        call.signal(signal);
        let (status, out, error) = call.end(20);
        assert_eq!(
            status.code(),
            Some(128 + signal),
            "{name}: {status} {error}"
        );
        assert_eq!(out, "", "{name}");
        assert_eq!(error, format!("error: interrupted by {name}\n"));
        started.are_gone();
        let left = fs::read_dir(call.path("temp")).unwrap().count();
        assert_eq!(left, 0, "{name}: the profile was not deleted");
    }
}

/// A helper such as git is stopped too. bykit has nothing to print then: it ends by the
/// signal, as it would without a helper. A program named `git` stands in for git here.
#[test]
fn a_signal_stops_a_helper_and_ends_bykit_by_the_signal() {
    let mut call = Call::start(&["history"], |home, command| {
        let bin = home.join("bin");
        fs::create_dir(&bin).unwrap();
        let script = format!("#!/bin/sh\ncd '{}'\n{TREE}\n", home.display());
        fs::write(bin.join("git"), script).unwrap();
        fs::set_permissions(bin.join("git"), fs::Permissions::from_mode(0o755)).unwrap();
        let mut path = vec![bin];
        path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
        command.env("PATH", std::env::join_paths(path).unwrap());
    });
    let started = Started(
        ["one.pid", "two.pid", "shell.pid"]
            .map(|n| call.pid(n))
            .to_vec(),
    );
    call.signal(libc::SIGTERM);
    let (status, out, error) = call.end(20);
    assert_eq!(status.signal(), Some(libc::SIGTERM), "{status} {error}");
    assert_eq!((out.as_str(), error.as_str()), ("", ""));
    started.are_gone();
}

/// A signal that bykit's parent ignores stays ignored, as under `nohup`: the command goes on.
#[test]
fn an_ignored_signal_stays_ignored() {
    let script = "echo $$ > shell.pid; while [ ! -e go ]; do sleep 0.1; done; echo done";
    let mut call = Call::start(&["run", "--", "sh", "-c", script], |_, command| {
        // SAFETY: signal is async-signal-safe.
        unsafe {
            command.pre_exec(|| {
                libc::signal(libc::SIGHUP, libc::SIG_IGN);
                Ok(())
            });
        }
    });
    let _started = Started(vec![call.pid("shell.pid")]);
    call.signal(libc::SIGHUP);
    std::thread::sleep(Duration::from_millis(300));
    fs::write(call.path("go"), "").unwrap();
    let (status, out, error) = call.end(20);
    assert_eq!(status.code(), Some(0), "{status} {error}");
    assert_eq!(out, "done\nexit: 0\n");
}
