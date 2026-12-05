use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::{json, Value};
use std::{fs, path::Path};
use tempfile::{tempdir, TempDir};

struct Project(TempDir);

const JSON_AGENTS: [(&str, &str, &str, &str); 5] = [
    (
        "claude",
        ".claude/settings.local.json",
        "PreToolUse",
        "Bash",
    ),
    ("codex", ".codex/hooks.json", "PreToolUse", "Bash"),
    (
        "gemini",
        ".gemini/settings.json",
        "BeforeTool",
        "run_shell_command",
    ),
    ("grok", ".grok/settings.json", "PreToolUse", "Bash"),
    (
        "antigravity",
        ".antigravity/hooks.json",
        "PreToolUse",
        "Bash",
    ),
];
const PLUGIN: &str = ".opencode/plugins/bykit.js";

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

    fn json(&self, path: &str) -> Value {
        serde_json::from_str(&self.read(path)).unwrap()
    }

    fn exists(&self, path: &str) -> bool {
        self.path().join(path).exists()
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
            .env("HOME", self.path().join("home"))
            .env("USERPROFILE", self.path().join("home"))
            .env("BYKIT_STATS", "off");
        cmd
    }

    fn hook(&self, args: &[&str]) -> String {
        let output = self.bykit().arg("hook").args(args).output().unwrap();
        assert!(
            output.status.success(),
            "hook {args:?} failed: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    }
}

fn all_output(output: &std::process::Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn user_settings(event: &str) -> Value {
    json!({
        "model": "keep-me",
        "nested": {"a": [1, 2, 3]},
        "hooks": {
            event: [{"matcher": "Read", "hooks": [{"type": "command", "command": "user-hook"}]}],
            "Other": [{"hooks": [{"type": "command", "command": "other"}]}]
        }
    })
}

fn bykit_group(agent: &str, matcher: &str) -> Value {
    json!({"matcher": matcher, "hooks": [{"type": "command", "command": format!("bykit hook {agent}")}]})
}

#[test]
fn every_json_agent_installs_idempotently_and_uninstalls_only_its_entry() {
    for (agent, path, event, matcher) in JSON_AGENTS {
        for style in [
            vec![format!("--{agent}")],
            vec!["--agent".into(), agent.into()],
        ] {
            let project = Project::new();
            let settings = user_settings(event);
            project.write(path, &serde_json::to_string_pretty(&settings).unwrap());
            let mut args = vec!["install"];
            args.extend(style.iter().map(String::as_str));
            project.hook(&args);
            let installed = project.read(path);
            let parsed: Value = serde_json::from_str(&installed).unwrap();
            assert_eq!(parsed["model"], "keep-me", "{agent}");
            assert_eq!(parsed["nested"], settings["nested"], "{agent}");
            assert_eq!(parsed["hooks"]["Other"], settings["hooks"]["Other"]);
            let list = parsed["hooks"][event].as_array().unwrap();
            assert_eq!(list.len(), 2, "{agent}");
            assert_eq!(list[0], settings["hooks"][event][0]);
            assert_eq!(list[1], bykit_group(agent, matcher));

            let again = project.hook(&args);
            assert!(again.contains("already installed"), "{agent}: {again}");
            assert_eq!(
                project.read(path),
                installed,
                "{agent} install is idempotent"
            );

            args[0] = "uninstall";
            project.hook(&args);
            assert_eq!(project.json(path), settings, "{agent} uninstall restores");
            let again = project.hook(&args);
            assert!(again.contains("No Bykit Bash hook installed"), "{again}");
            assert_eq!(project.json(path), settings);
        }
    }
}

#[test]
fn install_creates_missing_settings_and_uninstall_prunes_empty_containers() {
    let project = Project::new();
    project.hook(&["install", "--all"]);
    for (agent, path, event, matcher) in JSON_AGENTS {
        assert_eq!(
            project.json(path),
            json!({"hooks": {event: [bykit_group(agent, matcher)]}}),
            "{agent}"
        );
    }
    assert!(project.read(PLUGIN).contains(r#"["hook", "opencode"]"#));
    project.hook(&["uninstall", "--agent", "all"]);
    for (_, path, _, _) in JSON_AGENTS {
        assert_eq!(project.json(path), json!({}), "{path}");
    }
    assert!(!project.exists(PLUGIN));
}

#[test]
fn opencode_plugin_is_idempotent_and_never_overwrites_a_user_file() {
    let project = Project::new();
    project.write(".opencode/opencode.json", r#"{"theme":"dark"}"#);
    project.hook(&["install", "--opencode"]);
    let plugin = project.read(PLUGIN);
    assert!(plugin.starts_with("// bykit hook plugin"));
    assert!(plugin.contains("tool.execute.before"));
    let again = project.hook(&["install", "--opencode"]);
    assert!(again.contains("already installed"), "{again}");
    assert_eq!(project.read(PLUGIN), plugin);
    project.hook(&["uninstall", "--opencode"]);
    assert!(!project.exists(PLUGIN));
    assert_eq!(
        project.read(".opencode/opencode.json"),
        r#"{"theme":"dark"}"#
    );

    project.write(PLUGIN, "export const Mine = async () => ({});\n");
    let output = project
        .bykit()
        .args(["hook", "install", "--opencode"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(all_output(&output).contains("not written by bykit"));
    project.hook(&["uninstall", "--opencode"]);
    assert_eq!(
        project.read(PLUGIN),
        "export const Mine = async () => ({});\n"
    );
}

#[test]
fn default_target_stays_claude_and_flags_combine() {
    let project = Project::new();
    let out = project.hook(&["install"]);
    assert_eq!(
        out.trim(),
        "Installed Bykit Bash hook in .claude/settings.local.json"
    );
    for (_, path, _, _) in &JSON_AGENTS[1..] {
        assert!(!project.exists(path), "{path}");
    }
    assert!(!project.exists(PLUGIN));
    project.hook(&[
        "install", "--codex", "--agent", "gemini", "--agent", "codex",
    ]);
    assert!(project.exists(".codex/hooks.json"));
    assert!(project.exists(".gemini/settings.json"));
    assert!(!project.exists(".grok/settings.json"));
    project.hook(&["uninstall"]);
    assert_eq!(project.json(".claude/settings.local.json"), json!({}));
    assert!(project
        .read(".codex/hooks.json")
        .contains("bykit hook codex"));
}

#[test]
fn status_lists_all_agents_and_respects_filters() {
    let project = Project::new();
    project.hook(&["install", "--grok", "--opencode"]);
    let status = project.hook(&["status"]);
    let lines: Vec<_> = status.lines().collect();
    assert_eq!(
        lines,
        [
            "claude: not installed (.claude/settings.local.json)",
            "codex: not installed (.codex/hooks.json)",
            "gemini: not installed (.gemini/settings.json)",
            "opencode: installed (.opencode/plugins/bykit.js)",
            "grok: installed (.grok/settings.json)",
            "antigravity: not installed (.antigravity/hooks.json)",
        ]
    );
    assert_eq!(
        project.hook(&["status", "--grok"]).trim(),
        "grok: installed (.grok/settings.json)"
    );
}

#[test]
fn read_only_blocks_install_and_uninstall_but_not_status() {
    let project = Project::new();
    for args in [&["install", "--all"][..], &["uninstall", "--codex"]] {
        let output = project
            .bykit()
            .env("BYKIT_READ_ONLY", "1")
            .arg("hook")
            .args(args)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(all_output(&output).contains("read-only mode is active"));
    }
    for (_, path, _, _) in JSON_AGENTS {
        assert!(!project.exists(path));
    }
    project
        .bykit()
        .env("BYKIT_READ_ONLY", "1")
        .args(["hook", "status"])
        .assert()
        .success();
}

#[test]
fn protected_path_for_one_agent_leaves_every_agent_untouched() {
    let project = Project::new();
    project.write(".bykit.toml", "[policy]\nprotected_paths = ['.gemini']\n");
    let output = project
        .bykit()
        .args(["hook", "install", "--all"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(all_output(&output).contains("protected path"));
    for (_, path, _, _) in JSON_AGENTS {
        assert!(!project.exists(path), "{path}");
    }
    assert!(!project.exists(PLUGIN));
}

#[test]
fn invalid_settings_abort_before_any_agent_is_written() {
    let project = Project::new();
    project.write(".grok/settings.json", "[1, 2]");
    let output = project
        .bykit()
        .args(["hook", "install", "--all"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(all_output(&output).contains("must be a JSON object"));
    assert!(!project.exists(".claude/settings.local.json"));
    assert_eq!(project.read(".grok/settings.json"), "[1, 2]");
}

#[test]
fn events_log_records_hook_install_paths() {
    let project = Project::new();
    let log = project.path().join("events.jsonl");
    project
        .bykit()
        .env("BYKIT_EVENTS", &log)
        .args(["hook", "install", "--codex"])
        .assert()
        .success();
    let event: Value = serde_json::from_str(fs::read_to_string(&log).unwrap().trim()).unwrap();
    assert_eq!(event["command"], "hook");
    assert_eq!(event["mutating"], true);
    assert!(event["paths"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p.as_str().unwrap().ends_with(".codex/hooks.json")));
}

#[test]
fn doctor_reports_hooks_across_agents() {
    let project = Project::new();
    project.hook(&["install", "--gemini"]);
    let output = project.bykit().args(["doctor", "--json"]).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["hooks"]["gemini"]["installed"], true);
    assert_eq!(report["hooks"]["claude"]["installed"], false);
    assert_eq!(report["hooks"]["opencode"]["path"], PLUGIN);
    let text = project.bykit().arg("doctor").output().unwrap();
    assert!(String::from_utf8_lossy(&text.stdout).contains("hooks: gemini"));
}

fn handle(project: &Project, agent: &str, event: Value) -> String {
    let output = project
        .bykit()
        .args(["hook", agent])
        .write_stdin(event.to_string())
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn handlers_speak_each_agent_protocol() {
    let project = Project::new();
    project.write("sample.txt", "hello\n");
    let cwd = project.path().to_string_lossy().into_owned();
    for agent in ["codex", "grok", "antigravity"] {
        let out = handle(
            &project,
            agent,
            json!({"hook_event_name":"PreToolUse","cwd":cwd,"tool_name":"Bash",
                   "tool_input":{"command":"cat sample.txt","timeout":5}}),
        );
        let reply: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            reply["hookSpecificOutput"]["updatedInput"],
            json!({"command":"bykit read -- sample.txt","timeout":5}),
            "{agent}"
        );
    }
    let out = handle(
        &project,
        "gemini",
        json!({"hook_event_name":"BeforeTool","cwd":cwd,"tool_name":"run_shell_command",
               "tool_input":{"command":"grep hello sample.txt","description":"d"}}),
    );
    let reply: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        reply["hookSpecificOutput"],
        json!({"hookEventName":"BeforeTool","tool_input":
            {"command":"bykit find -F -e hello -- sample.txt","description":"d"}})
    );
    let out = handle(
        &project,
        "opencode",
        json!({"tool":"bash","cwd":cwd,"command":"npm test"}),
    );
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({"command":"bykit run -- npm test"})
    );
    // Unsupported commands, tools and events pass through silently.
    for (agent, event) in [
        (
            "opencode",
            json!({"tool":"bash","cwd":cwd,"command":"cat a | b"}),
        ),
        (
            "opencode",
            json!({"tool":"read","cwd":cwd,"command":"npm test"}),
        ),
        (
            "gemini",
            json!({"hook_event_name":"AfterTool","cwd":cwd,"tool_name":"run_shell_command",
                   "tool_input":{"command":"npm test"}}),
        ),
        (
            "codex",
            json!({"hook_event_name":"PreToolUse","cwd":cwd,"tool_name":"apply_patch",
                   "tool_input":{"command":"npm test"}}),
        ),
    ] {
        assert_eq!(handle(&project, agent, event), "", "{agent}");
    }
}
