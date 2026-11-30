use serde_json::Value;
use std::process::Output;
use tempfile::{tempdir, TempDir};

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
    fn run(&self, args: &[&str]) -> Output {
        self.run_env(args, &[])
    }
    fn run_env(&self, args: &[&str], vars: &[(&str, &str)]) -> Output {
        std::process::Command::new(env!("CARGO_BIN_EXE_bykit"))
            .current_dir(self.root.path())
            .env_remove("BYKIT_STATS")
            .envs(vars.iter().copied())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .args(args)
            .output()
            .unwrap()
    }
    fn rows(&self) -> Vec<Value> {
        match std::fs::read_to_string(self.home.path().join("bykit/stats.jsonl")) {
            Ok(text) => text
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect(),
            Err(_) => Vec::new(),
        }
    }
    fn only_row(&self) -> Value {
        let rows = self.rows();
        assert_eq!(rows.len(), 1, "{rows:?}");
        rows.into_iter().next().unwrap()
    }
}

#[test]
fn unknown_flag_is_logged_under_its_command() {
    let s = Sandbox::new();
    let output = s.run(&["find", "--bogus"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--bogus"), "{stderr}");
    let row = s.only_row();
    assert_eq!(row["cmd"], "find");
    assert_eq!(row["exit"], 2);
    assert_eq!(row["reason"], "usage_unknown_flag");
}

#[test]
fn help_and_version_are_not_logged() {
    let s = Sandbox::new();
    for args in [vec!["--help"], vec!["find", "--help"], vec!["--version"]] {
        let output = s.run(&args);
        assert_eq!(output.status.code(), Some(0), "{args:?}");
    }
    assert!(s.rows().is_empty(), "{:?}", s.rows());
}

#[test]
fn missing_required_argument_is_logged() {
    let s = Sandbox::new();
    let output = s.run(&["read"]);
    assert_eq!(output.status.code(), Some(2));
    let row = s.only_row();
    assert_eq!(row["cmd"], "read");
    assert_eq!(row["exit"], 2);
    assert_eq!(row["reason"], "usage_missing_arg");
}

#[test]
fn conflicts_bad_values_and_unknown_commands() {
    for (args, cmd, reason) in [
        (
            vec!["find", "x", "--files", "--count"],
            "find",
            "usage_conflict",
        ),
        (vec!["port", "notaport"], "port", "usage_bad_value"),
        (vec!["--budget", "400", "nosuchcommand"], "cli", "usage"),
    ] {
        let s = Sandbox::new();
        let output = s.run(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        let row = s.only_row();
        assert_eq!(row["cmd"], cmd, "{args:?}");
        assert_eq!(row["reason"], reason, "{args:?}");
    }
}

#[test]
fn disabled_stats_skip_parse_errors() {
    let s = Sandbox::new();
    std::fs::write(
        s.root.path().join("bykit.json"),
        r#"{"stats": {"enabled": false}}"#,
    )
    .unwrap();
    let output = s.run(&["find", "--bogus"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(s.rows().is_empty(), "{:?}", s.rows());
}

#[test]
fn option_values_and_unknown_commands_are_not_taken_for_a_subcommand() {
    for (args, cmd, reason) in [
        // `grep` is no subcommand, so the later `run` must not name the row.
        (vec!["grep", "run", "--zzz"], "cli", "usage"),
        // `read` is the value of --budget here, not a subcommand.
        (vec!["--budget", "read"], "cli", "usage_bad_value"),
        (
            vec!["--budget=5", "read", "--zzz"],
            "read",
            "usage_unknown_flag",
        ),
        (
            vec!["--page", "2", "--json", "find", "--bogus"],
            "find",
            "usage_unknown_flag",
        ),
        (vec!["--json"], "cli", "usage"),
    ] {
        let s = Sandbox::new();
        let output = s.run(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        let row = s.only_row();
        assert_eq!(row["cmd"], cmd, "{args:?}");
        assert_eq!(row["reason"], reason, "{args:?}");
    }
}

#[test]
fn config_warning_does_not_change_the_failure_reason() {
    let s = Sandbox::new();
    std::fs::write(s.root.path().join("bykit.json"), r#"{"browserPath": 1}"#).unwrap();
    let warning = "warning: unknown config keys ignored: browserPath\n";
    let lines = format!("{warning}error: missing.txt: ");
    let output = s.run(&["read", "missing.txt"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty(), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.starts_with(&lines), "{stderr}");
    assert_eq!(s.only_row()["reason"], "io");

    // With --json, stderr is still one JSON object, with the same lines.
    let output = s.run(&["read", "missing.txt", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty(), "{output:?}");
    let json: Value = serde_json::from_slice(&output.stderr).unwrap();
    let text = json["output"].as_str().unwrap();
    assert!(text.starts_with(&lines), "{text}");
    assert_eq!(s.rows()[1]["reason"], "io");

    // A wait timeout and a failed command have no `error: ` line; the warning still comes first.
    let output = s.run(&["wait", "missing.txt", "--timeout", "0.1"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let expected = format!("{warning}not ready after 0.1s: missing.txt (missing)\n");
    assert_eq!(stderr, expected);
    assert_eq!(s.rows()[2]["reason"], "timeout");
    let output = s.run(&["run", "--", "git", "no-such-command"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.starts_with(warning), "{stderr}");
    assert!(!stderr.contains("error: "), "{stderr}");
    assert!(stderr.contains("\nexit: 1\n"), "{stderr}");
    assert_eq!(s.rows()[3]["reason"], "command_failed");
}

#[test]
fn stats_opt_out_accepts_off_0_false_and_no() {
    let s = Sandbox::new();
    for value in ["off", "OFF", "0", "false", "False", "no", "NO"] {
        let output = s.run_env(&["read", "missing.txt"], &[("BYKIT_STATS", value)]);
        assert_eq!(output.status.code(), Some(1), "{value}");
    }
    assert!(s.rows().is_empty(), "{:?}", s.rows());
    // Any other value keeps logging on.
    s.run_env(&["read", "missing.txt"], &[("BYKIT_STATS", "on")]);
    assert_eq!(s.rows().len(), 1);
}
