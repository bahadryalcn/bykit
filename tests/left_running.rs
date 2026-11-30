//! A process that a command leaves running must not keep bykit's own output open: whoever
//! reads that output would wait for it. `tests/ask.rs` checks the same for `ask`.
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};
use tempfile::{tempdir, TempDir};

/// How long the process that is left running waits to be released.
const LEFT_SECONDS: u64 = 60;
/// Far below that, but enough for a slow machine.
const LIMIT: Duration = Duration::from_secs(30);
const LINES: usize = 500;

struct Sandbox {
    root: TempDir,
    home: TempDir,
}

impl Sandbox {
    /// With two scripts: `start` prints `LINES` lines to stdout and to stderr, leaves `left`
    /// running, prints a last line and exits 3. `left` waits for the file `release` (with
    /// bykit itself) and then writes the file `released`.
    fn new() -> Self {
        let s = Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
        };
        if cfg!(windows) {
            s.write(
                "start.cmd",
                &format!(
                    "@echo off\r\n\
                     for /L %%i in (1,1,{LINES}) do (echo out %%i& echo err %%i>&2)\r\n\
                     start \"\" /b /d \"%SystemRoot%\" cmd /d /c \"%LEFT%\" >nul 2>&1\r\n\
                     echo last>&2\r\n\
                     exit /b 3\r\n"
                ),
            );
            s.write(
                "left.cmd",
                &format!(
                    "@\"%BYKIT%\" wait \"%DIR%\\release\" --timeout {LEFT_SECONDS} && echo x>\"%DIR%\\released\"\r\n"
                ),
            );
        } else {
            s.write(
                "start.sh",
                &format!(
                    "#!/bin/sh\n\
                     i=1; while [ $i -le {LINES} ]; do echo \"out $i\"; echo \"err $i\" >&2; i=$((i+1)); done\n\
                     sh \"$LEFT\" &\n\
                     echo last >&2\n\
                     exit 3\n"
                ),
            );
            s.write(
                "left.sh",
                &format!(
                    "\"$BYKIT\" wait \"$DIR/release\" --timeout {LEFT_SECONDS} >/dev/null 2>&1 && echo x >\"$DIR/released\"\n"
                ),
            );
        }
        s
    }
    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }
    fn script(&self, name: &str) -> String {
        let name = format!("{name}.{}", if cfg!(windows) { "cmd" } else { "sh" });
        self.path(&name).to_str().unwrap().to_owned()
    }
    fn write(&self, name: &str, text: &str) {
        fs::write(self.path(name), text).unwrap();
    }
    /// The command that runs the `start` script.
    fn start(&self) -> Vec<String> {
        let script = self.script("start");
        if cfg!(windows) {
            vec![script]
        } else {
            vec!["sh".into(), script]
        }
    }
    /// Runs bykit with pipes and waits until they are closed.
    fn run(&self, args: &[&str]) -> Output {
        let start = Instant::now();
        let output = Command::new(env!("CARGO_BIN_EXE_bykit"))
            .current_dir(self.root.path())
            .env("BYKIT_STATS", "off")
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .env("BYKIT", env!("CARGO_BIN_EXE_bykit"))
            .env("LEFT", self.script("left"))
            .env("DIR", self.root.path())
            .stdin(Stdio::null())
            .args(args)
            .output()
            .unwrap();
        let took = start.elapsed();
        assert!(took < LIMIT, "{args:?} held its output for {took:?}");
        self.release();
        output
    }
    /// The process left behind must still be running now: it sees the file made here.
    fn release(&self) {
        assert!(!self.path("released").exists());
        fs::write(self.path("release"), "").unwrap();
        let start = Instant::now();
        while !self.path("released").exists() {
            assert!(start.elapsed() < LIMIT, "nothing was left running");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// Every line of the script's output to the given streams, whole and in order.
fn check_lines(text: &str, streams: &[&str]) {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    for stream in streams {
        let prefix = format!("{stream} ");
        let found: Vec<&str> = lines
            .iter()
            .filter(|line| line.starts_with(&prefix))
            .copied()
            .collect();
        let expected: Vec<String> = (1..=LINES).map(|n| format!("{stream} {n}")).collect();
        assert_eq!(found, expected, "{stream}");
    }
    assert!(lines.contains(&"last"), "{text}");
}

#[test]
fn run_and_check() {
    for check in [false, true] {
        let s = Sandbox::new();
        let start = s.start();
        let start: Vec<&str> = start.iter().map(String::as_str).collect();
        let output = if check {
            let config = serde_json::json!({"checks": {"changed": start}});
            s.write("bykit.json", &config.to_string());
            s.run(&["check", "--all"])
        } else {
            s.run(&[&["run", "--all", "--"], &start[..]].concat())
        };
        let out = text(&output);
        assert_eq!(output.status.code(), Some(3), "{out}");
        assert!(out.trim_end().ends_with("\nexit: 3"), "{out}");
        check_lines(&out, &["out", "err"]);
        let (_, log) = out.rsplit_once("log: ").unwrap();
        let log = Path::new(log.lines().next().unwrap());
        check_lines(&fs::read_to_string(log).unwrap(), &["out", "err"]);
    }
}

#[test]
fn the_formatter_of_edit() {
    let s = Sandbox::new();
    let config = serde_json::json!({
        "format": {"command": s.start(), "extensions": ["txt"]}
    });
    s.write("bykit.json", &config.to_string());
    s.write("a.txt", "one\n");
    s.write("plan", "*** a.txt\n-one\n+two\n");
    let output = s.run(&["edit", "--file", "plan", "--budget", "100000"]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(
        out.starts_with("error: edits written; formatter failed: err 1"),
        "{out}"
    );
    // Only stderr is shown.
    assert!(!out.contains("out 1"), "{out}");
    let out = out.replacen("error: edits written; formatter failed: ", "", 1);
    check_lines(&out, &["err"]);
    assert_eq!(fs::read_to_string(s.path("a.txt")).unwrap(), "two\n");
}
