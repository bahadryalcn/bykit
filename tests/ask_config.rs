//! `ask.command` through the real config lookup, and how `mv` and `ask` are logged. Every
//! `ask` and `mv` call here fails before it does anything, so no test depends on the
//! features themselves.
use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Command, Output, Stdio},
};
use tempfile::{tempdir, TempDir};

const IGNORED: &str = "warning: ask.command in a project bykit.json is ignored (user config only)";

struct Sandbox {
    root: TempDir,
    home: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
        }
    }
    /// The stats file is always in the sandbox, and written only with `stats`.
    fn cmd(&self, cwd: &Path, stats: bool) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_bykit"));
        cmd.current_dir(cwd)
            .env("BYKIT_STATS", if stats { "on" } else { "off" })
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .stdin(Stdio::null());
        cmd
    }
    fn user_config(&self, text: &str) {
        fs::create_dir_all(self.home.path().join("bykit")).unwrap();
        fs::write(self.home.path().join("bykit/bykit.json"), text).unwrap();
    }
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn project_ask_is_ignored_below_the_project_directory() {
    let s = Sandbox::new();
    fs::write(
        s.root.path().join("bykit.json"),
        r#"{"ask": {"command": ["project-tool"]}}"#,
    )
    .unwrap();
    let sub = s.root.path().join("a/b");
    fs::create_dir_all(&sub).unwrap();
    fs::write(sub.join("f.txt"), "hello\n").unwrap();
    let output = s.cmd(&sub, false).args(["read", "f.txt"]).output().unwrap();
    assert!(output.status.success());
    assert_eq!(text(&output), format!("{IGNORED}\nhello\n"));
    let output = s.cmd(&sub, false).arg("ask").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    let out = text(&output);
    assert!(out.contains(IGNORED), "{out}");
    assert!(out.contains("ask needs ask.command"), "{out}");
    assert!(out.contains("bykit/bykit.json"), "{out}");
    assert!(!out.contains("project-tool"), "{out}");
}

#[test]
fn user_config_found_as_the_project_file_gives_no_warning() {
    let s = Sandbox::new();
    s.user_config(r#"{"ask": {"command": ["user-tool"]}}"#);
    let dir = s.home.path().join("bykit");
    fs::write(dir.join("f.txt"), "hello\n").unwrap();
    let output = s.cmd(&dir, false).args(["read", "f.txt"]).output().unwrap();
    assert_eq!(text(&output), "hello\n");
}

#[test]
fn a_relative_user_config_directory_is_not_trusted() {
    // With these values the "user" file is `bykit/bykit.json` in the current directory.
    for value in ["", "."] {
        let s = Sandbox::new();
        fs::create_dir(s.root.path().join("bykit")).unwrap();
        fs::write(
            s.root.path().join("bykit/bykit.json"),
            r#"{"ask": {"command": ["checkout-tool"]}}"#,
        )
        .unwrap();
        let output = s
            .cmd(s.root.path(), false)
            .env("APPDATA", value)
            .env("XDG_CONFIG_HOME", value)
            .arg("ask")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{value:?}");
        let out = text(&output);
        assert!(out.contains("ask needs ask.command"), "{value:?}: {out}");
        assert!(out.contains(IGNORED), "{value:?}: {out}");
    }
}

#[test]
fn a_malformed_user_ask_breaks_only_ask() {
    let s = Sandbox::new();
    s.user_config(r#"{"ask": {"command": "tool"}}"#);
    let root = s.root.path();
    fs::write(root.join("f.txt"), "hello\n").unwrap();
    let output = s.cmd(root, false).args(["read", "f.txt"]).output().unwrap();
    assert!(output.status.success());
    assert_eq!(text(&output), "hello\n");
    let output = s.cmd(root, false).arg("ask").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    let out = text(&output);
    assert!(
        out.contains("ask.command must be a non-empty array of non-empty strings"),
        "{out}"
    );
}

#[test]
fn page_is_refused_before_ask_or_a_plain_mv_does_anything() {
    let s = Sandbox::new();
    s.user_config(r#"{"ask": {"command": ["user-tool"]}}"#);
    let root = s.root.path();
    fs::write(root.join("a.txt"), "x").unwrap();
    for (args, message) in [
        (&["ask", "--page", "2"][..], "ask output is not paged"),
        (
            &["mv", "a.txt", "b.txt", "--page", "2"],
            "mv output is not paged without --refs",
        ),
    ] {
        let output = s.cmd(root, false).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(text(&output).contains(message), "{}", text(&output));
    }
    assert!(root.join("a.txt").exists() && !root.join("b.txt").exists());
}

#[test]
fn mv_and_ask_are_logged_without_arguments() {
    let s = Sandbox::new();
    let root = s.root.path();
    for args in [
        &["mv", "secret-src", "secret-dst"][..],
        &["mv", "secret-src", "secret-dst", "--refs"],
        &["ask", "--file", "secret-request.json"],
    ] {
        let output = s.cmd(root, true).args(args).output().unwrap();
        assert!(!output.status.success(), "{args:?}");
    }
    let log = fs::read_to_string(s.home.path().join("bykit/stats.jsonl")).unwrap();
    let records: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let field = |name: &str| records.iter().map(|r| r[name].clone()).collect::<Vec<_>>();
    assert_eq!(field("cmd"), ["mv", "mv", "ask"]);
    assert_eq!(field("page"), [Value::Null, 1.into(), Value::Null]);
    // Set by the failing code; the message alone ("ask needs …") would be `usage`.
    assert_eq!(records[2]["reason"], "config");
    assert!(!log.contains("secret"), "{log}");

    let output = s.cmd(root, true).arg("stats").output().unwrap();
    let out = text(&output);
    assert!(out.lines().any(|l| l.starts_with("mv: 2 calls")), "{out}");
    assert!(
        out.lines()
            .any(|l| l.starts_with("ask: 1 calls") && l.ends_with("1 failures (config 1)")),
        "{out}"
    );
}
