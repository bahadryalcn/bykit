use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::{json, Value};
use std::{fs, path::Path, process::Output};
use tempfile::{tempdir, TempDir};

struct Project(TempDir);

impl Project {
    fn new() -> Self {
        let project = Self(tempdir().unwrap());
        fs::create_dir(project.path().join(".git")).unwrap();
        project
    }

    fn path(&self) -> &Path {
        self.0.path()
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.path().join(path)).unwrap()
    }

    fn bykit(&self) -> Command {
        let mut cmd = cargo_bin_cmd!();
        cmd.current_dir(self.path())
            .env_remove("BYKIT_SESSION")
            .env_remove("BYKIT_EVENTS")
            .env_remove("BYKIT_READ_ONLY")
            .env_remove("BYKIT_ALLOW_PROTECTED")
            .env("APPDATA", self.path().join("user-config"))
            .env("XDG_CONFIG_HOME", self.path().join("user-config"))
            .env("BYKIT_STATS", "off");
        cmd
    }

    fn events(&self) -> Vec<Value> {
        self.read("events.jsonl")
            .lines()
            .map(|line| {
                let event: Value = serde_json::from_str(line).unwrap();
                assert!(event["ts"].as_u64().unwrap() > 0);
                assert!(event["duration_ms"].is_u64());
                assert!(event["paths"].is_array());
                event
            })
            .collect()
    }
}

fn denied(cmd: &mut Command, message: &str) {
    let output = cmd.output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(stderr.contains(message), "{stderr}");
}

fn json_output(output: &Output) -> Value {
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn events_append_once_with_session_paths_and_final_exit_code() {
    let project = Project::new();
    let cmd = || {
        let mut cmd = project.bykit();
        cmd.env("BYKIT_EVENTS", "events.jsonl");
        cmd
    };
    let patch = "*** create notes.txt\nprivate payload\n";
    cmd()
        .env("BYKIT_SESSION", "thread-42")
        .arg("edit")
        .write_stdin(patch)
        .assert()
        .success();
    cmd()
        .env("BYKIT_SESSION", "thread-42")
        .args(["read", "notes.txt"])
        .assert()
        .success();
    denied(
        cmd()
            .env("BYKIT_READ_ONLY", "1")
            .args(["mv", "notes.txt", "b.txt"]),
        "read-only mode is active",
    );
    cmd().arg("doctor").arg("--help").assert().success();
    cmd()
        .args(["json", "file.json", "--unknown"])
        .assert()
        .code(2);
    cmd()
        .arg("batch")
        .write_stdin(r#"[{"cmd":"read","path":"notes.txt","lines":"1:1"}]"#)
        .assert()
        .success();
    cmd().arg("mcp").write_stdin("").assert().success();

    let events = project.events();
    assert_eq!(events.len(), 7);
    assert_eq!(
        events
            .iter()
            .map(|event| (&event["command"], &event["exit_code"]))
            .collect::<Vec<_>>(),
        [
            (&json!("edit"), &json!(0)),
            (&json!("read"), &json!(0)),
            (&json!("mv"), &json!(2)),
            (&json!("doctor"), &json!(0)),
            (&json!("json"), &json!(2)),
            (&json!("batch"), &json!(0)),
            (&json!("mcp"), &json!(0)),
        ]
    );
    assert_eq!(events[0]["session"], "thread-42");
    assert_eq!(events[0]["mutating"], true);
    assert_eq!(events[0]["paths"], json!(["notes.txt"]));
    assert_eq!(events[1]["mutating"], false);
    assert_eq!(events[1]["paths"], json!(["notes.txt"]));
    assert!(events[2].get("session").is_none());
    assert_eq!(events[2]["mutating"], true);
    assert_eq!(events[2]["paths"], json!(["b.txt", "notes.txt"]));
    assert!(!project.read("events.jsonl").contains("private payload"));
}

#[test]
fn event_log_is_fail_open_and_parallel_appends_keep_whole_records() {
    let project = Project::new();
    project
        .bykit()
        .env("BYKIT_EVENTS", project.path())
        .arg("capabilities")
        .assert()
        .success();
    project
        .bykit()
        .env("BYKIT_EVENTS", "missing/log")
        .arg("capabilities")
        .assert()
        .success();
    std::thread::scope(|scope| {
        for index in 0..12 {
            let project = &project;
            scope.spawn(move || {
                project
                    .bykit()
                    .env("BYKIT_EVENTS", "events.jsonl")
                    .env("BYKIT_SESSION", index.to_string())
                    .arg("capabilities")
                    .assert()
                    .success();
            });
        }
    });
    let events = project.events();
    assert_eq!(events.len(), 12);
    let mut sessions: Vec<_> = events
        .iter()
        .map(|event| event["session"].as_str().unwrap().parse::<u32>().unwrap())
        .collect();
    sessions.sort_unstable();
    assert_eq!(sessions, (0..12).collect::<Vec<_>>());
}

#[test]
fn read_only_blocks_mutating_commands_and_allows_inspection() {
    let project = Project::new();
    project.write("sample.json", r#"{"value":1}"#);
    project.write(".bykit.toml", "[policy]\nread_only = false\n");
    let cmd = || {
        let mut cmd = project.bykit();
        cmd.env("BYKIT_READ_ONLY", "YeS")
            .env("BYKIT_ALLOW_PROTECTED", "1");
        cmd
    };
    for args in [
        &["edit", "--file", "missing"][..],
        &["replace", "1", "2", "sample.json", "--apply"],
        &["mv", "sample.json", "moved.json"],
        &["json", "sample.json", "--set", "value=2"],
        &["json", "sample.json", "--delete", "value"],
        &["json", ".", "--set-each", r#"{"sample.json":{"value":2}}"#],
        &["port", "0", "--kill"],
        &["init", "--skill"],
        &["hook", "install"],
        &["hook", "uninstall"],
        &["hook", "claude"],
    ] {
        denied(cmd().args(args), "read-only mode is active");
    }
    for value in ["1", "true", "on"] {
        denied(
            project.bykit().env("BYKIT_READ_ONLY", value).arg("edit"),
            "read-only mode is active",
        );
    }
    cmd()
        .args(["replace", "1", "2", "sample.json"])
        .assert()
        .success();
    cmd()
        .args(["json", "sample.json", "value"])
        .assert()
        .success();
    assert_eq!(project.read("sample.json"), r#"{"value":1}"#);
    assert!(!project.path().join("moved.json").exists());
    assert!(!project.path().join("bykit.json").exists());
    assert!(!project.path().join(".claude").exists());
}

#[test]
fn project_policy_is_inherited_and_additive() {
    let project = Project::new();
    project.write(
        ".bykit.toml",
        "[policy]\nread_only = true\nprotected_paths = ['frozen']\n",
    );
    project.write(
        "sub/.bykit.toml",
        "[policy]\nread_only = false\nprotected_paths = ['local.txt']\n",
    );
    denied(
        project
            .bykit()
            .current_dir(project.path().join("sub"))
            .env("BYKIT_READ_ONLY", "off")
            .arg("edit")
            .write_stdin("*** create new.txt\nnew\n"),
        "read-only mode is active",
    );
    project.write(
        ".bykit.toml",
        "[policy]\nprotected_paths = ['frozen', 'dir/blocked.json']\n",
    );
    let cmd = || {
        let mut cmd = project.bykit();
        cmd.current_dir(project.path().join("sub"))
            .env("BYKIT_ALLOW_PROTECTED", "1");
        cmd
    };
    for name in ["../frozen/deeper/file", "local.txt"] {
        denied(
            cmd()
                .arg("edit")
                .write_stdin(format!("*** create {name}\nnew\n")),
            "protected path",
        );
    }
    project.write("move/blocked.json", "{}");
    denied(
        project.bykit().args(["mv", "move", "dir"]),
        "protected path",
    );
    assert!(project.path().join("move/blocked.json").exists());
    cmd()
        .arg("edit")
        .write_stdin("*** create locality.txt\nnew\n")
        .assert()
        .success();
}

#[test]
fn protected_writes_are_denied_before_any_files_change() {
    let project = Project::new();
    project.write(".env", "original\n");
    project.write(".env.local", "original\n");
    project.write(".git/config.json", r#"{"value":1}"#);
    project.write("public.txt", "original\n");
    project.write("nested/.env", "original\n");
    project.write("locale/.env.json", r#"{"value":1}"#);
    project.write("locale/en.json", r#"{"value":1}"#);
    denied(
        project
            .bykit()
            .env("BYKIT_ALLOW_PROTECTED", "true")
            .arg("edit")
            .write_stdin("*** public.txt\n-original\n+changed\n*** .env\n-original\n+changed\n"),
        "protected path",
    );
    denied(
        project
            .bykit()
            .arg("edit")
            .write_stdin(r#"{"edits":[{"path":".git/new-file","create":"no"}]}"#),
        "protected path",
    );
    denied(
        project.bykit().args([
            "replace",
            "original",
            "changed",
            ".env.local",
            "public.txt",
            "--apply",
        ]),
        "protected path",
    );
    denied(
        project
            .bykit()
            .args(["json", ".git/config.json", "--set", "value=2"]),
        "protected path",
    );
    denied(
        project.bykit().args([
            "json",
            "locale",
            "--set-each",
            r#"{"en.json":{"value":2},".env.json":{"value":2}}"#,
        ]),
        "protected path",
    );
    denied(
        project.bykit().args(["mv", "public.txt", ".git/target"]),
        "protected path",
    );
    denied(
        project.bykit().args(["mv", ".env", "elsewhere"]),
        "protected path",
    );
    denied(
        project.bykit().args(["mv", "nested", "elsewhere"]),
        "protected path",
    );
    project
        .bykit()
        .env("BYKIT_EVENTS", ".env")
        .arg("capabilities")
        .assert()
        .success();
    assert_eq!(project.read("public.txt"), "original\n");
    assert_eq!(project.read(".env"), "original\n");
    assert_eq!(project.read("locale/en.json"), r#"{"value":1}"#);
    assert!(!project.path().join(".git/target").exists());
    assert!(!project.path().join(".git/new-file").exists());
    project
        .bykit()
        .env("BYKIT_ALLOW_PROTECTED", "1")
        .args(["replace", "original", "changed", ".env", "--apply"])
        .assert()
        .success();
    assert_eq!(project.read(".env"), "changed\n");
}

#[test]
fn protected_paths_apply_to_discovered_replacements_hooks_and_init() {
    let project = Project::new();
    project.write(
        ".bykit.toml",
        "[policy]\nprotected_paths = ['src/locked.txt', '.claude', 'bykit.json']\n",
    );
    project.write("src/locked.txt", "original\n");
    project.write("src/open.txt", "original\n");
    denied(
        project
            .bykit()
            .args(["replace", "original", "changed", "src", "--apply"]),
        "protected path",
    );
    denied(project.bykit().args(["hook", "install"]), "protected path");
    denied(project.bykit().args(["init", "--skill"]), "protected path");
    assert_eq!(project.read("src/open.txt"), "original\n");
    assert_eq!(project.read("src/locked.txt"), "original\n");
    assert!(!project.path().join(".claude").exists());
    assert!(!project.path().join(".agents").exists());
}

#[cfg(unix)]
#[test]
fn canonical_targets_through_links_are_protected() {
    let project = Project::new();
    project.write(".env.local", "original\n");
    std::os::unix::fs::symlink(".env.local", project.path().join("alias")).unwrap();
    std::os::unix::fs::symlink(".git", project.path().join("git-alias")).unwrap();
    denied(
        project
            .bykit()
            .arg("edit")
            .write_stdin("*** alias\n-original\n+changed\n"),
        "protected path",
    );
    denied(
        project
            .bykit()
            .arg("edit")
            .write_stdin("*** create git-alias/new/config\nnew\n"),
        "protected path",
    );
    assert_eq!(project.read(".env.local"), "original\n");
    assert!(!project.path().join(".git/new").exists());
}

#[test]
fn doctor_reports_policy_discovery_and_instruction_currency() {
    let project = Project::new();
    project.write("AGENTS.md", "# Agent guidance\n");
    project.write("CLAUDE.md", "# Claude guidance\n");
    project.bykit().args(["init", "--skill"]).assert().success();
    project.write(
        "CLAUDE.md",
        "Use bykit when available and suitable for the operation.\n",
    );
    project.write(
        ".bykit.toml",
        "[policy]\nread_only = true\nprotected_paths = ['frozen']\n",
    );
    project.write("fake-browser", "");
    let browser = project.path().join("fake-browser");
    let report = json_output(
        &project
            .bykit()
            .env("BYKIT_SESSION", "doctor-session")
            .env("BYKIT_EVENTS", "events.jsonl")
            .env("BYKIT_BROWSER", &browser)
            .args(["doctor", "--json", "--budget", "1"])
            .output()
            .unwrap(),
    );
    assert_eq!(report["version"], env!("CARGO_PKG_VERSION"));
    assert!(Path::new(report["binary"].as_str().unwrap()).is_file());
    assert_eq!(report["policy"]["read_only"], true);
    assert_eq!(report["policy"]["session"], "doctor-session");
    assert_eq!(report["policy"]["events"], "events.jsonl");
    assert!(report["git"]["available"].is_boolean());
    assert_eq!(report["browser"]["available"], true);
    assert_eq!(report["browser"]["path"], json!(browser));
    assert_eq!(report["config"]["status"], "loaded");
    assert_eq!(report["skills"][".agents/skills/bykit/SKILL.md"], true);
    assert_eq!(report["skills"][".claude/skills/bykit/SKILL.md"], true);
    assert_eq!(
        report["instructions"]["AGENTS.md"],
        json!({"present": true, "current": true})
    );
    assert_eq!(
        report["instructions"]["CLAUDE.md"],
        json!({"present": true, "current": false})
    );
    assert_eq!(project.events()[0]["command"], "doctor");
}

#[test]
fn doctor_reports_missing_and_invalid_inputs_without_failing() {
    let project = Project::new();
    let doctor = || {
        json_output(
            &project
                .bykit()
                .env("BYKIT_BROWSER", "missing")
                .args(["doctor", "--json"])
                .output()
                .unwrap(),
        )
    };
    let report = doctor();
    assert_eq!(report["config"]["status"], "missing");
    assert_eq!(report["browser"]["available"], false);
    assert_eq!(
        report["instructions"]["CLAUDE.md"],
        json!({"present": false, "current": false})
    );
    project.write(".bykit.toml", "[policy]\nread_only = 'true'\n");
    let report = doctor();
    assert_eq!(report["config"]["status"], "error");
    assert_eq!(report["config"]["files"][0]["status"], "invalid");
    denied(
        project
            .bykit()
            .arg("edit")
            .write_stdin("*** create new.txt\nnew\n"),
        "governance config",
    );
}

#[test]
fn capabilities_are_machine_readable_with_or_without_json_flag() {
    let project = Project::new();
    let report = json_output(
        &project
            .bykit()
            .args(["capabilities", "--json", "--budget", "1"])
            .output()
            .unwrap(),
    );
    let plain = json_output(&project.bykit().arg("capabilities").output().unwrap());
    assert_eq!(plain, report);
    assert_eq!(report["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        report["governance"],
        json!({"session":true,"events":true,"read_only":true,"protected_paths":true})
    );
    assert_eq!(report["protocols"]["mcp_stdio"], true);
    let commands = report["commands"].as_array().unwrap();
    for command in [
        "doctor",
        "capabilities",
        "read",
        "edit",
        "init",
        "hook",
        "mcp",
    ] {
        assert!(commands.contains(&json!(command)), "{command} missing");
    }
    assert!(!commands.contains(&json!("__session-watch")));
}
