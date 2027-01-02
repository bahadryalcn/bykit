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
        "Bash|PowerShell|Grep",
    ),
    ("codex", ".codex/hooks.json", "PreToolUse", "Bash"),
    (
        "gemini",
        ".gemini/settings.json",
        "BeforeTool",
        "run_shell_command",
    ),
    ("grok", ".grok/hooks/bykit.json", "PreToolUse", "Bash"),
    (
        "antigravity",
        ".agents/hooks.json",
        "PreToolUse",
        "run_command",
    ),
];
const PLUGIN: &str = ".opencode/plugins/bykit.js";

#[test]
fn print_emits_install_fragments_without_touching_even_non_repository_directories() {
    for (agent, path, _, _) in JSON_AGENTS {
        let project = Project::new();
        fs::remove_dir(project.path().join(".git")).unwrap();
        // Invalid project config must not affect launch-time output.
        project.write("bykit.json", "{");
        let mut before: Vec<_> = fs::read_dir(project.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        before.sort();
        let output = project
            .bykit()
            .env("BYKIT_READ_ONLY", "1")
            .args(["hook", "print", "--agent", agent])
            .output()
            .unwrap();
        assert!(output.status.success(), "{agent}: {:?}", output);
        assert!(output.stderr.is_empty());
        let fragment: Value = serde_json::from_slice(&output.stdout).unwrap();
        let mut after: Vec<_> = fs::read_dir(project.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        after.sort();
        assert_eq!(before, after);
        fs::create_dir(project.path().join(".git")).unwrap();
        fs::remove_file(project.path().join("bykit.json")).unwrap();
        project.hook(&["install", "--agent", agent]);
        assert_eq!(fragment, project.json(path));
    }
    let project = Project::new();
    let source = project.hook(&["print", "--agent", "opencode"]);
    assert!(!project.exists(".opencode"));
    project.hook(&["install", "--opencode"]);
    assert_eq!(source, project.read(PLUGIN));
    project
        .bykit()
        .args(["hook", "print", "--agent", "all"])
        .assert()
        .failure();
    let output = project
        .bykit()
        .args(["--json", "hook", "print", "--agent", "all"])
        .output()
        .unwrap();
    assert!(output.stdout.is_empty());
    let error: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert!(error.to_string().contains("requires one agent"), "{error}");
}

#[test]
fn shell_first_search_and_test_rewrites_are_conservative() {
    let project = Project::new();
    let rewrite = |command: &str| {
        handle(
            &project,
            "codex",
            json!({
                "hook_event_name":"PreToolUse", "cwd":project.path(), "tool_name":"shell",
                "tool_input":{"command":command,"timeout":600001}
            }),
        )
    };
    for command in [
        "npm test",
        "pnpm test",
        "yarn test",
        "vitest run",
        "cargo test",
        "pytest",
        "playwright test",
        "npx vitest run",
        "pnpm exec vitest run src/a.test.ts",
        "yarn vitest run",
        "npx playwright test e2e/login.spec.ts",
        "python -m pytest tests/test_a.py",
        "pytest 'tests/test_a.py::test_one'",
        "cargo test parser",
        "cargo test -- --nocapture",
        "pnpm exec vp test run --config host/vitest.config.ts",
    ] {
        let response: Value = serde_json::from_str(&rewrite(command)).unwrap();
        assert_eq!(
            response["hookSpecificOutput"]["updatedInput"]["command"],
            format!("bykit run -- {command}")
        );
        for suffix in [
            " | head",
            " > out.log",
            " 2>&1",
            " && echo ok",
            "; echo ok",
            "\necho ok",
        ] {
            assert!(
                rewrite(&format!("{command}{suffix}")).is_empty(),
                "{command}{suffix}"
            );
        }
    }
    for (command, expected) in [
        ("rg needle", "bykit find -e needle --"),
        ("rg \"foo|bar\" src", "bykit find -e \"foo|bar\" -- src"),
        (
            "rg -n -i -F needle src tests",
            "bykit find -n -i -F -e needle -- src tests",
        ),
        (
            "rg 'foo|bar' src -g '*.rs' -C 3",
            "bykit find -g '*.rs' -C 3 -e 'foo|bar' -- src",
        ),
        ("rg -l needle src", "bykit find --files -e needle -- src"),
        ("rg --count needle", "bykit find --count -e needle --"),
        (
            "rg -t rust -A 2 -B 1 -- '-pattern' src",
            "bykit find -t rust -A 2 -B 1 -e '-pattern' -- src",
        ),
    ] {
        let response: Value = serde_json::from_str(&rewrite(command)).unwrap();
        assert_eq!(
            unscoped(&response["hookSpecificOutput"]["updatedInput"]["command"]),
            expected
        );
    }
    for command in [
        "rg needle | head",
        "rg needle > out",
        "rg needle < input",
        "rg needle && pytest",
        "rg --files -g '*.rs'",
        "rg -q needle",
        "rg --replace x needle",
        "rg -e one -e two",
        "rg -m 2 needle",
        "rg -C 201 needle",
        "rg -l -c needle",
        "rg -l -C 2 needle",
        "rg needle -",
        "rg \"$PATTERN\"",
        "rg $(pattern)",
        "rg \"`pattern`\"",
        "rg -g",
        "rg -i --ignore-case needle",
        "rg needle 'src/*.rs'",
        "rg",
        "npm install",
        "pnpm build",
        "vitest",
        "vitest --watch",
        "cargo clean",
        "pytest --help",
        "bykit run -- pytest",
        "'pytest'",
        "npx vitest",
        "npx vitest run --watch",
        "npx playwright test --ui",
        "npx playwright test --debug",
        "pytest --pdb",
        "cargo test -- --ignored",
        "python -m pip install pytest",
        // PowerShell ends strings at typographic quotes too.
        "rg 'a\u{2019}; echo x; \u{2018}' src",
        "rg \"a\u{201D}; echo x; \u{201C}\" src",
    ] {
        assert!(rewrite(command).is_empty(), "{command}");
    }
}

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
            .env_remove("BYKIT_HOOK_STRICT")
            .env_remove("BYKIT_DISABLE_HOOK")
            .env_remove("BYKIT_HOST_GUIDED")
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

    /// What the hook of `agent` answers to one event.
    fn event(&self, agent: &str, event: &Value) -> String {
        let output = self
            .bykit()
            .args(["hook", agent])
            .write_stdin(event.to_string())
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", all_output(&output));
        String::from_utf8(output.stdout).unwrap()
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
            if agent == "antigravity" {
                assert_eq!(list.len(), 1);
                assert_eq!(parsed["bykit"][event][0], bykit_group(agent, matcher));
                assert_eq!(
                    parsed["bykit"]["SessionStart"][0]["command"],
                    "bykit hook antigravity"
                );
            } else {
                assert_eq!(list.len(), 2, "{agent}");
                assert_eq!(list[1], bykit_group(agent, matcher));
            }
            assert_eq!(list[0], settings["hooks"][event][0]);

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
            if agent == "antigravity" {
                json!({"bykit": {event: [bykit_group(agent, matcher)], "SessionStart": [{"type":"command","command":"bykit hook antigravity"}]}})
            } else {
                let mut hooks = json!({event: [bykit_group(agent, matcher)]});
                if matches!(agent, "claude" | "grok") {
                    hooks["PostToolUse"] = hooks[event].clone();
                }
                json!({ "hooks": hooks })
            },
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
    assert!(plugin.contains(r#"ctx.tool.hook("execute.before""#));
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
    assert!(!project.exists(".grok/hooks/bykit.json"));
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
            "grok: installed (.grok/hooks/bykit.json)",
            "antigravity: not installed (.agents/hooks.json)",
        ]
    );
    assert_eq!(
        project.hook(&["status", "--grok"]).trim(),
        "grok: installed (.grok/hooks/bykit.json)"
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
    project.write(".grok/hooks/bykit.json", "[1, 2]");
    let output = project
        .bykit()
        .args(["hook", "install", "--all"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(all_output(&output).contains("must be a JSON object"));
    assert!(!project.exists(".claude/settings.local.json"));
    assert_eq!(project.read(".grok/hooks/bykit.json"), "[1, 2]");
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
fn antigravity_project_migrates_only_its_legacy_bash_handler() {
    let project = Project::new();
    let old = ".antigravity/hooks.json";
    let new = ".agents/hooks.json";
    let mut settings = user_settings("PreToolUse");
    settings["hooks"]["PreToolUse"]
        .as_array_mut()
        .unwrap()
        .push(bykit_group("antigravity", "Bash"));
    project.write(old, &settings.to_string());
    project.write(new, r#"{"other":{"enabled":false}}"#);
    project.hook(&["install", "--antigravity"]);
    assert_eq!(
        serde_json::from_str::<Value>(&project.read(old)).unwrap(),
        user_settings("PreToolUse")
    );
    let installed: Value = serde_json::from_str(&project.read(new)).unwrap();
    assert_eq!(
        installed["bykit"]["PreToolUse"][0]["matcher"],
        "run_command"
    );
    project.hook(&["uninstall", "--antigravity"]);
    assert_eq!(
        serde_json::from_str::<Value>(&project.read(new)).unwrap(),
        json!({"other":{"enabled":false}})
    );
}

#[test]
fn grok_project_hook_moves_out_of_the_file_grok_does_not_read() {
    let project = Project::new();
    let old = ".grok/settings.json";
    let new = ".grok/hooks/bykit.json";
    let mut settings = user_settings("PreToolUse");
    settings["hooks"]["PreToolUse"]
        .as_array_mut()
        .unwrap()
        .push(bykit_group("grok", "Bash"));
    project.write(old, &settings.to_string());
    project.hook(&["install", "--grok"]);
    assert_eq!(project.json(old), user_settings("PreToolUse"));
    assert_eq!(
        project.json(new),
        json!({"hooks": {
            "PreToolUse": [bykit_group("grok", "Bash")],
            "PostToolUse": [bykit_group("grok", "Bash")]
        }})
    );
    project.hook(&["uninstall", "--grok"]);
    assert_eq!(project.json(new), json!({}));

    // An uninstall also finds an entry that only the older file has.
    fs::remove_file(project.path().join(new)).unwrap();
    project.write(old, &settings.to_string());
    let out = project.hook(&["uninstall", "--grok"]);
    assert_eq!(out.trim(), "Removed Bykit Bash hook in .grok/settings.json");
    assert_eq!(project.json(old), user_settings("PreToolUse"));
}

#[test]
fn grok_events_in_their_own_field_names_are_read() {
    let project = Project::new();
    project.write("sample.txt", "hello\n");
    let event = json!({
        "hookEventName": "pre_tool_use", "hook_event_name": "PreToolUse", "sessionId": "s",
        "cwd": project.path(), "workspaceRoot": project.path(), "permissionMode": "default",
        "toolName": "run_terminal_command", "toolInputTruncated": false,
        "toolInput": {"command": "cat sample.txt", "description": "d", "block_until_ms": 5}
    });
    let reply = |event: &Value| handle(&project, "grok", event.clone());
    assert_eq!(
        serde_json::from_str::<Value>(&reply(&event)).unwrap(),
        json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "updatedInput":
            {"command": "bykit read -- sample.txt", "description": "d", "block_until_ms": 5}}})
    );
    let mut denied = event.clone();
    denied["toolInput"]["command"] = json!("sqlite3 app.db \".tables\"");
    let denied: Value = serde_json::from_str(&reply(&denied)).unwrap();
    assert_eq!(denied["hookSpecificOutput"]["permissionDecision"], "deny");
    // A shortened input must not be sent back as the whole input.
    for (field, value) in [
        ("toolInputTruncated", json!(true)),
        ("toolName", json!("read_file")),
        ("permissionMode", json!("plan")),
        ("hook_event_name", json!("PostToolUse")),
    ] {
        let mut other = event.clone();
        other[field] = value;
        assert_eq!(reply(&other), "", "{field}");
    }
}

#[test]
fn opencode_2_shell_events_follow_the_shell_that_runs_them() {
    let project = Project::new();
    project.write("sample.txt", "hello\n");
    let reply = |shell: Value, command: &str| {
        let out = handle(
            &project,
            "opencode",
            json!({"tool":"shell","shell":shell,"cwd":project.path(),"command":command}),
        );
        if out.is_empty() {
            return None;
        }
        let reply: Value = serde_json::from_str(&out).unwrap();
        reply["command"].as_str().map(str::to_owned)
    };
    for shell in [json!("pwsh"), json!("bash"), Value::Null] {
        assert_eq!(
            reply(shell.clone(), "cat sample.txt").as_deref(),
            Some("bykit read -- sample.txt"),
            "{shell}"
        );
    }
    let cmdlet = "Get-Content sample.txt -TotalCount 2";
    assert!(reply(json!("pwsh"), cmdlet).is_some());
    assert_eq!(reply(json!("bash"), cmdlet), None);
    // cmd.exe reads neither single quotes nor `;` like the other shells.
    assert_eq!(reply(json!("cmd"), "cat sample.txt"), None);
}

/// Loads the plugin as OpenCode 1 and 2 do. Skipped where Node.js is missing.
#[test]
fn opencode_plugin_works_with_both_plugin_interfaces() {
    let run = |project: &Project, args: &[&str]| {
        let bin = Path::new(env!("CARGO_BIN_EXE_bykit")).parent().unwrap();
        let path = std::env::var_os("PATH").unwrap_or_default();
        let paths = std::iter::once(bin.to_path_buf()).chain(std::env::split_paths(&path));
        std::process::Command::new("node")
            .args(args)
            .current_dir(project.path())
            .env("PATH", std::env::join_paths(paths).unwrap())
            .env("BYKIT_STATS", "off")
            .output()
    };
    let project = Project::new();
    if run(&project, &["--version"]).is_err() {
        return;
    }
    project.write("sample.txt", "hello\n");
    let plugin = project.hook(&["print", "--agent", "opencode"]);
    project.write("plugin.mjs", &plugin);
    project.write(
        "check.mjs",
        r#"
import * as module from "./plugin.mjs";
const plugin = module.default;
const out = { exports: Object.keys(module), id: plugin.id };
const directory = process.cwd();
const deny = 'sqlite3 app.db ".tables"';
const caught = async (work) => { try { await work(); } catch (error) { return error.message; } };

const listing = Array.from({ length: 40 }, (_, n) => `${directory}/src/modules/file${n}.js\n`).join("");
const hooksOne = await plugin.server({ directory });
const one = hooksOne["tool.execute.before"];
const seen = { output: listing };
await hooksOne["tool.execute.after"]({ tool: "glob", args: { pattern: "*" } }, seen);
out.oneAfter = [listing.length, seen.output];
const kept = { output: listing };
await hooksOne["tool.execute.after"]({ tool: "bash", args: { command: "cat list.txt" } }, kept);
out.oneKept = kept.output === listing;
const args = { command: "cat sample.txt" };
await one({ tool: "bash" }, { args });
out.one = args.command;
out.oneDeny = await caught(() => one({ tool: "bash" }, { args: { command: deny } }));

const hooks = {};
await plugin.setup({ location: { directory }, tool: { hook: async (name, call) => { hooks[name] = call; } } });
const hook = ["execute.before", hooks["execute.before"]];
const result = (status) => ({
  tool: "shell", status, input: { command: "Get-ChildItem -Recurse -Name" },
  result: { content: [{ type: "text", text: listing }] },
});
const done = result("completed");
await hooks["execute.after"](done);
const failed = result("error");
await hooks["execute.after"](failed);
out.twoAfter = [done.result.content[0].text, failed.result.content[0].text === listing];
const event = (tool, command) => ({
  tool, input: { command },
  info: { description: "Execute a shell command. Commands run on Windows using pwsh. Quote paths." },
});
const shell = event("shell", "Get-Content sample.txt -TotalCount 1");
await hook[1](shell);
const other = event("read", "cat sample.txt");
await hook[1](other);
out.two = [hook[0], shell.input.command, other.input.command];
out.twoDeny = await caught(() => hook[1](event("shell", deny)));
console.log(JSON.stringify(out));
"#,
    );
    let output = run(&project, &["check.mjs"]).unwrap();
    assert!(output.status.success(), "{}", all_output(&output));
    let out: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(out["exports"], json!(["default"]));
    assert_eq!(out["id"], "bykit");
    assert_eq!(out["one"], "bykit read -- sample.txt");
    assert_eq!(out["oneDeny"], SQL_REASON);
    let after = out["oneAfter"][1].as_str().unwrap();
    assert!(
        after.contains("/src/modules/ file0.js file1.js "),
        "{after}"
    );
    assert!(after.len() * 2 < out["oneAfter"][0].as_u64().unwrap() as usize);
    assert_eq!(out["oneKept"], true);
    assert_eq!(out["twoAfter"], json!([after, true]));
    let command = out["two"][1].as_str().unwrap();
    assert!(command.starts_with("bykit read "), "{command}");
    assert_eq!(out["two"][2], "cat sample.txt");
    assert_eq!(out["twoDeny"], SQL_REASON);
}

#[test]
fn grok_gets_shorter_shell_output_in_the_text_its_model_reads() {
    let project = Project::new();
    let paths: String = (0..40)
        .map(|n| format!("src/modules/billing/file{n}.js\n"))
        .collect();
    let event = |command: &str, result: Value| {
        json!({"hookEventName":"post_tool_use","hook_event_name":"PostToolUse","cwd":project.path(),
            "toolName":"run_terminal_command","toolInput":{"command":command},"toolResult":result,
            "toolInputTruncated":false,"isBackgrounded":false})
    };
    let text = format!("exit: 0\n{paths}");
    let result = json!({"type":"Bash","output":[115],"output_for_prompt":text,"exit_code":0});
    let reply = |event: Value| project.event("grok", &event);
    for result in [result.clone(), json!(text)] {
        let out: Value = serde_json::from_str(&reply(event("git ls-files", result))).unwrap();
        let shown = out["hookSpecificOutput"]["updatedToolOutput"]
            .as_str()
            .unwrap();
        assert!(
            shown.starts_with("exit: 0\nsrc/modules/billing/ file0.js file1.js "),
            "{shown}"
        );
        assert_eq!(out["hookSpecificOutput"]["hookEventName"], "PostToolUse");
    }
    // A printed file keeps its lines, and a background call has no output yet.
    assert!(reply(event("cat list.txt", result.clone())).is_empty());
    let mut background = event("git ls-files", result);
    background["isBackgrounded"] = json!(true);
    assert!(reply(background).is_empty());
}

#[test]
fn the_test_script_of_the_package_is_a_test_run() {
    let project = Project::new();
    project.write(
        "package.json",
        r#"{"scripts":{"test":"node scripts/test.js --all","start":"node server.js"}}"#,
    );
    project.write("sub/package.json", r#"{"scripts":{"test":"echo none"}}"#);
    project.write(
        "watch/package.json",
        r#"{"scripts":{"test":"node t.js --watch"}}"#,
    );
    project.write("broken/package.json", "{");
    let rewrite = |command: &str| {
        let out = project.event(
            "claude",
            &json!({"hook_event_name":"PreToolUse","cwd":project.path(),"tool_name":"Bash",
                "tool_input":{"command":command}}),
        );
        (!out.is_empty()).then(|| {
            let reply: Value = serde_json::from_str(&out).unwrap();
            reply["hookSpecificOutput"]["updatedInput"]["command"]
                .as_str()
                .unwrap()
                .to_owned()
        })
    };
    assert_eq!(
        rewrite("node scripts/test.js --all").as_deref(),
        Some("bykit run -- node scripts/test.js --all")
    );
    assert_eq!(
        rewrite("node scripts/test.js --all 2>&1 | tail -20").as_deref(),
        Some("bykit run -- node scripts/test.js --all")
    );
    for command in [
        "node scripts/test.js",
        "node server.js",
        "cd sub && echo none",
        "cd watch && node t.js --watch",
        "cd broken && node scripts/test.js --all",
        "node scripts/test.js --all; ls",
    ] {
        assert_eq!(rewrite(command), None, "{command}");
    }
}

#[test]
fn host_guidance_skips_only_the_antigravity_start_message() {
    let project = Project::new();
    project.write("sample.txt", "hello\n");
    let reply = |event: Value| {
        let output = project
            .bykit()
            .env("BYKIT_HOST_GUIDED", "1")
            .args(["hook", "antigravity"])
            .write_stdin(event.to_string())
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        output.stdout
    };
    assert!(reply(json!({"hookEventName":"SessionStart","cwd":project.path()})).is_empty());
    let event = |cmd: &str| {
        json!({"hookEventName":"PreToolUse","cwd":project.path(),
        "toolCall":{"name":"run_command","args":{"CommandLine":cmd}}})
    };
    let response: Value = serde_json::from_slice(&reply(event("cat sample.txt"))).unwrap();
    assert_eq!(
        response,
        json!({"overwrite":{"CommandLine":"bykit read -- sample.txt"}})
    );
    assert!(reply(event("cat sample.txt; ls")).is_empty());
    assert!(reply(event("bykit read sample.txt")).is_empty());
}

#[test]
fn antigravity_native_protocol_preserves_permissions_and_read_before_edit() {
    let project = Project::new();
    project.write("sample.txt", "hello\n");
    let start = handle(
        &project,
        "antigravity",
        json!({"hookEventName":"SessionStart","cwd":project.path()}),
    );
    let reply: Value = serde_json::from_str(&start).unwrap();
    let hint = reply["injectSteps"][0]["systemMessage"]["systemMessage"]
        .as_str()
        .unwrap();
    assert!(hint.len() <= 230, "{hint}");
    assert!(hint.contains("bykit CLI without discovery"));
    // The MCP server is optional, so the reminder names only commands.
    assert!(hint.contains("bykit read A B; bykit find X DIR") && !hint.contains("batch"));
    assert!(!hint.contains("One lookup, one command"));
    let event = json!({"hookEventName":"PreToolUse","cwd":project.path(),
        "toolCall":{"name":"run_command","args":{"CommandLine":"cat sample.txt","WaitMsBeforeAsync":5000,"IsDaemon":false}}});
    let reply: Value =
        serde_json::from_str(&handle(&project, "antigravity", event.clone())).unwrap();
    assert_eq!(
        reply,
        json!({"overwrite":{"CommandLine":"bykit read -- sample.txt"}})
    );
    for (key, value) in [
        ("IsDaemon", json!(true)),
        ("BypassSandbox", json!(true)),
        ("Cwd", json!("/other")),
        ("CommandLine", json!("cat sample.txt; ls")),
        ("CommandLine", json!("bykit read -- sample.txt")),
        ("CommandLine", json!("cargo test && echo a && echo b")),
    ] {
        let mut other = event.clone();
        other["toolCall"]["args"][key] = value;
        assert_eq!(handle(&project, "antigravity", other), "");
    }
    for name in ["read_file", "edit_file", "call_mcp_tool"] {
        let mut other = event.clone();
        other["toolCall"]["name"] = json!(name);
        assert_eq!(handle(&project, "antigravity", other), "");
    }
    let mut plan = event;
    plan["permissionMode"] = json!("plan");
    assert_eq!(handle(&project, "antigravity", plan), "");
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
        // Codex rejects a rewrite that does not also allow the call.
        assert_eq!(
            reply["hookSpecificOutput"]["permissionDecision"].as_str(),
            (agent == "codex").then_some("allow"),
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
            "claude",
            json!({"hook_event_name":"PreToolUse","cwd":cwd,"tool_name":"Read",
                   "tool_input":{"file_path":"sample.txt"}}),
        ),
        (
            "claude",
            json!({"hook_event_name":"PreToolUse","cwd":cwd,"tool_name":"PowerShell",
                   "tool_input":{"command":"Get-Content -LiteralPath sample.txt"}}),
        ),
        (
            "gemini",
            json!({"hook_event_name":"BeforeTool","cwd":cwd,"tool_name":"read_file",
                   "tool_input":{"file_path":"sample.txt"}}),
        ),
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

#[test]
fn handlers_leave_restricted_or_conflicting_scope_untouched() {
    let project = Project::new();
    project.write("sample.txt", "hello\n");
    project.write("other/sample.txt", "different\n");
    let cwd = project.path();
    for (agent, event_name, tool) in JSON_AGENTS
        .iter()
        .map(|(agent, _, event, tool)| (*agent, *event, *tool))
        .chain([("opencode", "", "bash")])
    {
        // Claude's matcher lists several tools; the shell tool is `Bash`.
        let tool = if matches!(agent, "claude" | "antigravity") {
            "Bash"
        } else {
            tool
        };
        let event = json!({
            "hook_event_name": event_name,
            "tool_name": tool,
            "tool": tool,
            "cwd": cwd,
            "command": "cat sample.txt",
            "tool_input": {"command": "cat sample.txt"}
        });
        assert!(
            !handle(&project, agent, event.clone()).is_empty(),
            "{agent}"
        );
        for (in_args, key, value) in [
            (false, "permission_mode", json!("plan")),
            (true, "approval_mode", json!("PLAN")),
            (false, "dangerouslyDisableSandbox", json!(true)),
            (true, "dangerouslyDisableSandbox", json!(true)),
            (true, "sandbox_permissions", json!("require_escalated")),
            (false, "sandbox", json!(false)),
            (false, "workdir", json!(cwd.join("other"))),
            (true, "cwd", json!(cwd.join("other"))),
            (true, "workdir", json!("other")),
            (true, "dir_path", json!(cwd.join("other"))),
            (true, "workdir", json!(7)),
        ] {
            let mut blocked = event.clone();
            if in_args {
                blocked["tool_input"][key] = value;
            } else {
                blocked[key] = value;
            }
            assert_eq!(handle(&project, agent, blocked), "", "{agent}: {key}");
        }
        let mut same = event;
        same["tool_input"]["workdir"] = json!(cwd.canonicalize().unwrap());
        same["tool_input"]["dir_path"] = json!(".");
        assert!(!handle(&project, agent, same).is_empty(), "{agent}");
    }
}

#[test]
fn literal_reads_rewrite_without_granting_permission() {
    let project = Project::new();
    project.write("read me.txt", "first\nsecond\nthird\n");
    project.write("binary.dat", "needle\0");
    project.write("bom.txt", "\u{feff}needle");
    let run = |agent: &str, command: &str, timeout: u64| {
        handle(
            &project,
            agent,
            json!({"hook_event_name":"PreToolUse","cwd":project.path(),"tool_name":"Bash",
                   "tool_input":{"command":command,"timeout":timeout,"description":"keep me"}}),
        )
    };
    for (command, expected, timeout) in [
        (
            "head -n 2 'read me.txt'",
            "bykit read --all --lines 1:2 -- 'read me.txt'",
            5_000,
        ),
        (
            "sed -n '2,3p' 'read me.txt'",
            "bykit read --all --lines 2:3 -- 'read me.txt'",
            5_000,
        ),
        ("npm test", "bykit run --timeout 601 -- npm test", 600_001),
        (
            "head 'read me.txt'",
            "bykit read --all --lines 1:10 -- 'read me.txt'",
            5_000,
        ),
        ("cat -- 'read me.txt'", "bykit read -- 'read me.txt'", 5_000),
    ] {
        // Claude's auto mode has reviewed the command as it is.
        let auto = json!({"hook_event_name":"PreToolUse","cwd":project.path(),"tool_name":"Bash",
                          "permission_mode":"auto","tool_input":{"command":command}});
        assert_eq!(handle(&project, "claude", auto), "", "{command}");
        let reply: Value = serde_json::from_str(&run("claude", command, timeout)).unwrap();
        assert_eq!(
            reply["hookSpecificOutput"],
            json!({
                "hookEventName":"PreToolUse",
                "updatedInput":{"command":expected,"timeout":timeout,"description":"keep me"}
            })
        );
    }
    for command in [
        "head -n 2 'read me.txt' | sort",
        "head -n 2 'read me.txt'; git status",
        "head -n 0 'read me.txt'",
        "head -q",
        "sed -n '3,2p' 'read me.txt'",
        "sed -n '1,2p;3d' 'read me.txt'",
        "head -n 2 \"$FILE\"",
        "grep -F needle binary.dat",
        "grep needle bom.txt",
    ] {
        assert_eq!(run("claude", command, 5_000), "", "{command}");
    }
    let powershell = "Get-Content -LiteralPath '.\\read me.txt' -TotalCount 2";
    let out = run("codex", powershell, 5_000);
    if cfg!(windows) {
        let reply: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            reply["hookSpecificOutput"],
            json!({
                "hookEventName":"PreToolUse",
                "permissionDecision":"allow",
                "updatedInput":{
                   "command":"bykit read --all --lines 1:2 -- '.\\read me.txt'",
                   "timeout":5000,
                   "description":"keep me"
                }
            })
        );
    } else {
        assert!(out.is_empty());
    }
    for command in [
        "Get-Content 'read me.txt' -Raw",
        "Get-Content 'read me.txt' -TotalCount 2 | Select-Object -First 1",
        "Get-Content \"$env:TEMP\" -TotalCount 2",
        "Get-Content -Path a.txt,b.txt -TotalCount 2",
    ] {
        assert_eq!(run("codex", command, 5_000), "", "{command}");
    }
}

const HANDLERS: [&str; 6] = [
    "claude",
    "codex",
    "gemini",
    "opencode",
    "grok",
    "antigravity",
];

/// A handler started as a host starts it, but with this stdin.
fn handler(project: &Project, agent: &str, stdin: std::process::Stdio) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_bykit"))
        .args(["hook", agent])
        .current_dir(project.path())
        .env("BYKIT_STATS", "off")
        .stdin(stdin)
        .output()
        .unwrap()
}

#[test]
fn a_model_that_asks_for_one_step_per_reply_gets_a_note() {
    let project = Project::new();
    project.write("sample.txt", "hello\n");
    let state = tempdir().unwrap();
    let steps = state.path().join("bykit/steps.json");
    let state = state.path().to_str().unwrap();
    let on = [
        ("BYKIT_STATS", "on"),
        ("LOCALAPPDATA", state),
        ("XDG_STATE_HOME", state),
    ];
    let ask = |agent: &str, session: &str, command: &str, env: &[(&str, &str)]| {
        // The call before was long ago, so it belongs to another reply.
        if let Ok(text) = fs::read_to_string(&steps) {
            let mut sessions: Value = serde_json::from_str(&text).unwrap();
            for session in sessions.as_array_mut().unwrap() {
                session["at"] = 0.into();
            }
            fs::write(&steps, sessions.to_string()).unwrap();
        }
        let event = json!({"hook_event_name":"PreToolUse","cwd":project.path(),"session_id":session,
            "tool_name":"Bash","tool_input":{"command":command}});
        let out = handle_env(&project, agent, &event, &[&on[..], env].concat());
        serde_json::from_str::<Value>(&out).unwrap_or_default()["hookSpecificOutput"].take()
    };
    for agent in ["claude", "codex"] {
        // Codex models rarely join steps on their own and read it with the first one.
        if agent == "claude" {
            let one = ask(agent, agent, "bykit read sample.txt", &[]);
            assert!(one["additionalContext"].is_null(), "{agent}: {one}");
        }
        let two = ask(agent, agent, "bykit find hello . | head -5", &[]);
        let note = two["additionalContext"].as_str().unwrap();
        assert!(note.contains("bykit read A B; bykit find X DIR"), "{note}");
        // The note alone: no decision about the call.
        assert_eq!(two.as_object().unwrap().len(), 2, "{two}");
    }
    // Claude Code takes it with a rewrite. Codex does not document that, so it waits.
    ask("claude", "claude rewrite", "bykit read sample.txt", &[]);
    for (agent, noted) in [("claude", true), ("codex", false)] {
        let reply = ask(agent, &format!("{agent} rewrite"), "cat sample.txt", &[]);
        assert_eq!(reply["updatedInput"]["command"], "bykit read -- sample.txt");
        assert_eq!(reply["additionalContext"].is_string(), noted, "{agent}");
    }
    let next = ask("codex", "codex rewrite", "bykit read sample.txt", &[]);
    assert!(next["additionalContext"].is_string(), "{next}");
    // Joined steps need no advice, and neither does somebody who turned it off.
    for command in [
        "bykit read a; bykit read b",
        "bykit read a && bykit read b",
        "make all",
    ] {
        ask("claude", command, command, &[]);
        assert!(ask("claude", command, command, &[]).is_null(), "{command}");
    }
    for off in [("BYKIT_HOOK_STRICT", "0"), ("BYKIT_STATS", "off")] {
        ask("claude", off.0, "bykit read a", &[off]);
        assert!(
            ask("claude", off.0, "bykit read a", &[off]).is_null(),
            "{off:?}"
        );
    }
}

/// Claude Code starts `Explore` and `Plan` without the user's `CLAUDE.md`, so without the guide.
#[test]
fn a_subagent_without_the_guide_reads_it_once_with_its_first_command() {
    let project = Project::new();
    project.write("sample.txt", "hello\n");
    let state = tempdir().unwrap();
    let state = state.path().to_str().unwrap();
    let ask = |agent: &str, kind: Value, id: &str, command: &str, env: &[(&str, &str)]| {
        let on = [
            ("BYKIT_STATS", "on"),
            ("LOCALAPPDATA", state),
            ("XDG_STATE_HOME", state),
        ];
        let event = json!({"hook_event_name":"PreToolUse","cwd":project.path(),"session_id":"s",
            "agent_id":id,"agent_type":kind,"tool_name":"Bash","tool_input":{"command":command}});
        let out = handle_env(&project, agent, &event, &[&on[..], env].concat());
        serde_json::from_str::<Value>(&out).unwrap_or_default()["hookSpecificOutput"].take()
    };
    let script = "cd src && sed -n 1,20p a.rs; grep -rn hello .";
    for kind in ["Explore", "Plan"] {
        let first = ask("claude", kind.into(), kind, script, &[]);
        let guide = first["additionalContext"].as_str().unwrap();
        assert!(guide.contains("bykit find 'A|B' DIR"), "{guide}");
        assert!(guide.len() <= 260, "{}", guide.len());
        // The guide alone: the script runs as written.
        assert_eq!(first.as_object().unwrap().len(), 2, "{first}");
        assert!(ask("claude", kind.into(), kind, script, &[]).is_null());
    }
    // A rewritten call carries it too.
    let reply = ask("claude", "Explore".into(), "b", "cat sample.txt", &[]);
    assert_eq!(reply["updatedInput"]["command"], "bykit read -- sample.txt");
    assert!(reply["additionalContext"].is_string(), "{reply}");
    // Who has the guide, uses bykit already or turned notes off gets nothing.
    for (agent, kind, id, command, env) in [
        (
            "claude",
            json!("general-purpose"),
            "c",
            "bykit map",
            &[][..],
        ),
        ("claude", Value::Null, "d", "make all", &[]),
        ("codex", json!("Explore"), "e", script, &[]),
        (
            "claude",
            json!("Explore"),
            "f",
            "bykit map; bykit read a",
            &[],
        ),
        (
            "claude",
            json!("Explore"),
            "g",
            script,
            &[("BYKIT_HOOK_STRICT", "0")],
        ),
        (
            "claude",
            json!("Explore"),
            "h",
            script,
            &[("BYKIT_STATS", "off")],
        ),
    ] {
        let reply = ask(agent, kind, id, command, env);
        assert!(reply.is_null(), "{id}: {reply}");
    }
}

/// A stopped command costs one more reply. A note costs none.
#[test]
fn a_script_that_reads_with_shell_tools_runs_and_claude_gets_a_note() {
    let project = Project::new();
    project.write("sample.txt", "hello\n");
    let state = tempdir().unwrap();
    let state = state.path().to_str().unwrap();
    let ask = |agent: &str, session: &str, command: &str, env: &[(&str, &str)]| {
        let on = [
            ("BYKIT_STATS", "on"),
            ("LOCALAPPDATA", state),
            ("XDG_STATE_HOME", state),
        ];
        let event = json!({"hook_event_name":"PreToolUse","cwd":project.path(),"session_id":session,
            "tool_name":"Bash","tool_input":{"command":command}});
        let out = handle_env(&project, agent, &event, &[&on[..], env].concat());
        serde_json::from_str::<Value>(&out).unwrap_or_default()["hookSpecificOutput"].take()
    };
    let script = "cd src && sed -n 1,20p a.rs; grep -rn hello .";
    let first = ask("claude", "a", script, &[]);
    let note = first["additionalContext"].as_str().unwrap();
    assert!(note.contains("bykit read A B:10-80"), "{note}");
    assert!(note.len() <= 300, "{}", note.len());
    // The note alone: the script is neither stopped nor changed.
    assert_eq!(first.as_object().unwrap().len(), 2, "{first}");
    // It rests for the next 19 calls.
    for _ in 0..19 {
        assert!(ask("claude", "a", script, &[]).is_null());
    }
    assert!(ask("claude", "a", script, &[])["additionalContext"].is_string());
    // A rewritten read needs none, and neither does work or somebody who turned notes off.
    let reply = ask("claude", "b", "cat sample.txt", &[]);
    assert!(reply["additionalContext"].is_null(), "{reply}");
    for (agent, session, command, env) in [
        ("claude", "c", "cargo build && make 2>&1 | tail -5", &[][..]),
        ("codex", "d", script, &[]),
        ("claude", "e", script, &[("BYKIT_HOOK_STRICT", "0")]),
        ("claude", "f", script, &[("BYKIT_STATS", "off")]),
    ] {
        let reply = ask(agent, session, command, env);
        assert!(reply.is_null(), "{session}: {reply}");
    }
}

#[test]
fn handlers_stay_silent_without_an_event() {
    let project = Project::new();
    for agent in HANDLERS {
        // An empty pipe and text that is not an event.
        for text in ["", "not json", "{}"] {
            let output = project
                .bykit()
                .args(["hook", agent])
                .write_stdin(text)
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(0), "{agent} {text:?}");
            assert_eq!(all_output(&output), "", "{agent} {text:?}");
        }
        // No stdin at all, and a file: neither is a terminal.
        project.write("event.json", "{}");
        let file = fs::File::open(project.path().join("event.json")).unwrap();
        for stdin in [std::process::Stdio::null(), file.into()] {
            let output = handler(&project, agent, stdin);
            assert_eq!(output.status.code(), Some(0), "{agent}");
            assert_eq!(all_output(&output), "", "{agent}");
        }
    }
}

/// The input side of a terminal, or `None` where the tests run without one.
#[cfg(windows)]
fn terminal() -> Option<(std::process::Stdio, Option<fs::File>)> {
    let console = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("CONIN$")
        .ok()?;
    Some((console.into(), None))
}

/// The terminal side of a new pseudo-terminal, and the side that keeps it open.
#[cfg(unix)]
fn terminal() -> Option<(std::process::Stdio, Option<fs::File>)> {
    use std::os::fd::{FromRawFd, OwnedFd};
    let (mut main, mut side) = (-1, -1);
    // SAFETY: both numbers are valid places for the two descriptors; no name, settings or
    // size is asked for.
    let made = unsafe {
        libc::openpty(
            &mut main,
            &mut side,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if made != 0 {
        return None;
    }
    // SAFETY: openpty just opened both and nothing else owns them.
    let (main, side) = unsafe { (OwnedFd::from_raw_fd(main), OwnedFd::from_raw_fd(side)) };
    Some((side.into(), Some(main.into())))
}

#[test]
fn a_handler_typed_at_a_terminal_names_the_install_command() {
    let project = Project::new();
    for agent in HANDLERS {
        let Some((stdin, _open)) = terminal() else {
            eprintln!("no terminal here: skipped");
            return;
        };
        // Nothing is typed: without the check this call would wait for input forever.
        let output = handler(&project, agent, stdin);
        assert_eq!(output.status.code(), Some(2), "{agent}");
        assert_eq!(String::from_utf8_lossy(&output.stdout), "", "{agent}");
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            format!(
                "error: bykit hook {agent} reads a hook event from the agent on stdin; \
                 to install the hook, run: bykit hook install --agent {agent}\n"
            ),
            "{agent}"
        );
    }
}

#[test]
fn all_agents_prints_no_size_line() {
    let project = Project::new();
    for (action, said) in [
        ("install", "Installed Bykit Bash hook in "),
        ("status", ": installed ("),
        ("uninstall", "Removed Bykit Bash hook in "),
    ] {
        // `--all` here is "every agent", not the global "print everything" with its size line.
        for flag in [&["--all"][..], &["--agent", "all"]] {
            let out = project.hook(&[&[action], flag].concat());
            let lines: Vec<&str> = out.lines().collect();
            assert_eq!(lines.len(), 6, "{action} {flag:?}: {out}");
            if flag == ["--all"] {
                assert!(lines.iter().all(|line| line.contains(said)), "{out}");
            }
            assert!(!out.contains("chars"), "{action} {flag:?}: {out}");
        }
        let json = project.hook(&[action, "--all", "--json"]);
        let json: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(json["page"], 1, "{action}: {json}");
        assert_eq!(json["output"].as_str().unwrap().lines().count(), 6);
    }
}

#[test]
fn rewritten_cat_actually_reads_all_files_in_order_including_empty_files() {
    let project = Project::new();
    project.write("first.ts", &"alpha\n".repeat(1500));
    project.write("empty.ts", "");
    project.write("last.ts", "omega\n");
    let reply = handle(
        &project,
        "claude",
        json!({
            "hook_event_name": "PreToolUse", "tool_name": "Bash", "cwd": project.path(),
            "tool_input": {"command": "cat first.ts empty.ts last.ts"}
        }),
    );
    let reply: Value = serde_json::from_str(&reply).unwrap();
    let command = reply["hookSpecificOutput"]["updatedInput"]["command"]
        .as_str()
        .unwrap();
    let args = command.strip_prefix("bykit ").unwrap().split_whitespace();
    let out = project.bykit().args(args).assert().success();
    let text = String::from_utf8_lossy(&out.get_output().stdout);
    assert_eq!(text.matches("alpha").count(), 1500);
    assert!(text.find("alpha").unwrap() < text.find("empty.ts").unwrap());
    assert!(text.find("empty.ts").unwrap() < text.find("omega").unwrap());
    assert!(!text.contains("0 declarations"));
    // A plain multi-file read also works, with a shared page and no line numbers.
    let direct = project
        .bykit()
        .args(["read", "first.ts", "last.ts"])
        .assert()
        .success();
    let page = String::from_utf8_lossy(&direct.get_output().stdout);
    assert!(page.starts_with("==> first.ts <==\nalpha\n"));
    assert_eq!(page.matches("alpha").count(), 1500);
    assert!(page.trim_end().ends_with("==> last.ts <==\nomega"));
    project
        .bykit()
        .args(["read", "first.ts", "last.ts", "--symbol", "alpha"])
        .assert()
        .code(2);
}

#[test]
fn cd_prefix_rewrites_safe_literal_dirs_and_rejects_escapes_and_compounds() {
    let project = Project::new();
    let lines: String = (1..=45).map(|n| format!("line {n}\n")).collect();
    project.write("file.ts", &lines);
    project.write("sub/inner.ts", "alpha\nbeta\ngamma\n");
    project.write("sub/other file.ts", "beta\n");
    project.write("sub~1/short.ts", "short name\n");
    project.write("sub dir/spaced.ts", "hello\nworld\n");
    project.write("src/app.rs", "fn main() {}\n");

    let outside = tempdir().unwrap();
    fs::write(outside.path().join("secret.txt"), "top secret\n").unwrap();

    let claude = |command: &str, timeout: u64| {
        handle(
            &project,
            "claude",
            json!({
                "hook_event_name": "PreToolUse",
                "cwd": project.path(),
                "tool_name": "Bash",
                "tool_input": {"command": command, "timeout": timeout}
            }),
        )
    };
    let rewritten = |command: &str, timeout: u64| -> String {
        let out = claude(command, timeout);
        assert!(!out.is_empty(), "expected rewrite for: {command}");
        let reply: Value = serde_json::from_str(&out).unwrap();
        reply["hookSpecificOutput"]["updatedInput"]["command"]
            .as_str()
            .unwrap()
            .to_owned()
    };

    let fwd_root = project.path().to_string_lossy().replace('\\', "/");
    let fwd_sub = project
        .path()
        .join("sub")
        .to_string_lossy()
        .replace('\\', "/");
    let fwd_outside = outside.path().to_string_lossy().replace('\\', "/");

    for (command, expected, timeout) in [
        ("cd . && pnpm test", "cd . && bykit run -- pnpm test", 5_000),
        (
            "cd sub && cat inner.ts 'other file.ts'",
            "cd sub && bykit read --all -- inner.ts 'other file.ts'",
            5000,
        ),
        (
            "cd sub && head -2 inner.ts",
            "cd sub && bykit read --all --lines 1:2 -- inner.ts",
            5000,
        ),
        (
            "cd sub && head -n2 inner.ts",
            "cd sub && bykit read --all --lines 1:2 -- inner.ts",
            5000,
        ),
        (
            "cd sub && cat inner.ts",
            "cd sub && bykit read -- inner.ts",
            5_000,
        ),
        (
            "cd sub~1 && cat short.ts",
            "cd sub~1 && bykit read -- short.ts",
            5_000,
        ),
        (
            "cd 'sub~1' && cat short.ts",
            "cd 'sub~1' && bykit read -- short.ts",
            5_000,
        ),
        (
            "cd sub && sed -n 1,2p inner.ts",
            "cd sub && bykit read --all --lines 1:2 -- inner.ts",
            5_000,
        ),
        (
            "cd 'sub dir' && cat spaced.ts",
            "cd 'sub dir' && bykit read -- spaced.ts",
            5_000,
        ),
        (
            "cd \"sub dir\" && grep -rn \"hello\" .",
            "cd \"sub dir\" && bykit find -n -F -e \"hello\" -- .",
            5_000,
        ),
        (
            &format!("cd {fwd_root} && sed -n 10,40p file.ts"),
            &format!("cd {fwd_root} && bykit read --all --lines 10:40 -- file.ts"),
            5_000,
        ),
        (
            &format!("cd {fwd_sub} && grep -rn \"alpha\" ."),
            &format!("cd {fwd_sub} && bykit find -n -F -e \"alpha\" -- ."),
            5_000,
        ),
        (
            &format!("cd {fwd_root} && pnpm test"),
            &format!("cd {fwd_root} && bykit run --timeout 601 -- pnpm test"),
            600_001,
        ),
    ] {
        assert_eq!(
            unscoped(&rewritten(command, timeout).into()),
            expected,
            "{command}"
        );
    }

    // Verify MSYS2 Git Bash `/c/...` drive syntax for Claude and backslash path for Codex on Windows.
    #[cfg(windows)]
    {
        let bytes = fwd_root.as_bytes();
        if bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && bytes[2] == b'/'
        {
            let drive = (bytes[0] as char).to_ascii_lowercase();
            let msys_root = format!("/{drive}{}", &fwd_root[2..]);
            assert_eq!(
                unscoped(
                    &rewritten(&format!("cd {msys_root} && grep -rn \"main\" src/"), 5_000).into()
                ),
                format!("cd {msys_root} && bykit find -n -F -e \"main\" -- src/")
            );
        }
        let win_root = project.path().to_string_lossy().into_owned();
        let codex_out = handle(
            &project,
            "codex",
            json!({
                "hook_event_name": "PreToolUse",
                "cwd": project.path(),
                "tool_name": "Bash",
                "tool_input": {"command": format!("cd {win_root} && pnpm test")}
            }),
        );
        let reply: Value = serde_json::from_str(&codex_out).unwrap();
        assert_eq!(
            reply["hookSpecificOutput"]["updatedInput"]["command"],
            format!("cd {win_root} && bykit run -- pnpm test")
        );
    }

    // Also works through OpenCode and Gemini handlers.
    let opencode_out = handle(
        &project,
        "opencode",
        json!({"tool": "bash", "cwd": project.path(), "command": "cd sub && pnpm test"}),
    );
    assert_eq!(
        serde_json::from_str::<Value>(&opencode_out).unwrap(),
        json!({"command": "cd sub && bykit run -- pnpm test"})
    );

    // Unsafe `cd`, escapes, compound commands, pipes, redirections, and bad inner targets must stay untouched.
    let mut blocked = vec![
        format!("cd {fwd_outside} && pnpm test"),
        format!("cd {fwd_outside} && cat secret.txt"),
        "cd .. && pnpm test".into(),
        "cd sub/.. && pnpm test".into(),
        "cd missing && pnpm test".into(),
        "cd file.ts && pnpm test".into(),
        "cd sub && cat file.ts".into(),
        "cd sub && cat inner.ts ../file.ts".into(),
        "cd sub && cat inner.ts missing.ts".into(),
        "cd sub && cat inner.ts -".into(),
        "cd sub && cat inner.ts inner.ts | head -2".into(),
        "cd sub && cat inner.ts inner.ts > out".into(),
        "cd sub && cat inner.ts inner.ts && echo ok".into(),
        "cd sub && head -0 inner.ts".into(),
        "cd - && pnpm test".into(),
        "cd ~ && pnpm test".into(),
        "cd ~/sub && pnpm test".into(),
        "cd ~user && pnpm test".into(),
        "cd '~' && pnpm test".into(),
        "cd $DIR && pnpm test".into(),
        "cd \"$DIR\" && pnpm test".into(),
        "cd $(pwd) && pnpm test".into(),
        "cd `pwd` && pnpm test".into(),
        "cd sub* && pnpm test".into(),
        "cd 'sub*' && pnpm test".into(),
        "cd 'sub; echo hi' && pnpm test".into(),
        "cd sub && pnpm test && echo ok".into(),
        "cd sub && cd . && pnpm test".into(),
        "cd sub && pnpm test; echo ok".into(),
        "cd sub; pnpm test".into(),
        "cd sub && pnpm test | head".into(),
        "cd sub && pnpm test > out.log".into(),
        "cd sub || pnpm test".into(),
        "cd sub & pnpm test".into(),
        "cd sub &&& pnpm test".into(),
        "cd sub\n&& pnpm test".into(),
        "cd sub && pnpm test --watch".into(),
        "cd sub && echo hi".into(),
    ];

    // Symlink / junction escape and link-inside-cwd checks.
    #[cfg(unix)]
    let make_dir_link =
        |target: &Path, link: &Path| std::os::unix::fs::symlink(target, link).is_ok();
    #[cfg(windows)]
    let make_dir_link = |target: &Path, link: &Path| {
        std::os::windows::fs::symlink_dir(target, link).is_ok()
            || std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(link)
                .arg(target)
                .output()
                .is_ok_and(|out| out.status.success())
    };

    let sym_out = project.path().join("sym_out");
    assert!(make_dir_link(outside.path(), &sym_out));
    blocked.push("cd sym_out && pnpm test".into());
    blocked.push("cd sym_out && cat secret.txt".into());

    let sym_in = project.path().join("sym_in");
    assert!(make_dir_link(&project.path().join("sub"), &sym_in));
    blocked.push("cd sym_in && cat inner.ts".into());
    blocked.push("cd sym_in/ && cat inner.ts".into());

    let sym_self = project.path().join("sym_self");
    assert!(make_dir_link(project.path(), &sym_self));
    blocked.push("cd sym_self && pnpm test".into());

    for command in blocked {
        assert_eq!(claude(&command, 5_000), "", "should not rewrite: {command}");
    }
}

#[test]
fn grep_rewrites_safe_flags_and_rejects_unsafe_forms() {
    let project = Project::new();
    project.write("sample.txt", "hello world\nfoo bar\n");
    project.write("binary.dat", "needle\0");
    project.write("bom.txt", "\u{feff}needle");
    project.write("src/lib.rs", "pub fn foo() {}\n");

    let run = |command: &str| {
        handle(
            &project,
            "claude",
            json!({
                "hook_event_name": "PreToolUse",
                "cwd": project.path(),
                "tool_name": "Bash",
                "tool_input": {"command": command}
            }),
        )
    };

    for (command, expected) in [
        (
            "grep -rn \"foo\" src/",
            "bykit find -n -F -e \"foo\" -- src/",
        ),
        (
            "grep -Rn \"foo\" src/",
            "bykit find -n -F -e \"foo\" -- src/",
        ),
        (
            "grep -rni \"foo\" src/",
            "bykit find -n -i -F -e \"foo\" -- src/",
        ),
        (
            "grep -rnE \"foo|bar\" src/",
            "bykit find -n -e \"foo|bar\" -- src/",
        ),
        (
            "grep -rnF \"a.b\" src/",
            "bykit find -n -F -e \"a.b\" -- src/",
        ),
        (
            "grep -rl \"foo\" src/",
            "bykit find --files -F -e \"foo\" -- src/",
        ),
        (
            "grep -rc \"foo\" src/",
            "bykit find --count -F -e \"foo\" -- src/",
        ),
        (
            "grep -r -n -i \"foo\" src tests",
            "bykit find -n -i -F -e \"foo\" -- src tests",
        ),
        (
            "grep -rn -C 3 \"foo\" src/",
            "bykit find -n -C 3 -F -e \"foo\" -- src/",
        ),
        (
            "grep -rnC3 \"foo\" src/",
            "bykit find -n -C 3 -F -e \"foo\" -- src/",
        ),
        (
            "grep -rn -A 2 -B 1 -E 'foo|bar' src",
            "bykit find -n -A 2 -B 1 -e 'foo|bar' -- src",
        ),
        (
            "grep -r --context=0 \"foo\" src",
            "bykit find -C 0 -F -e \"foo\" -- src",
        ),
        (
            "grep -r --context 20 \"foo\" src",
            "bykit find -C 20 -F -e \"foo\" -- src",
        ),
        (
            "grep -rn -- -pattern src",
            "bykit find -n -F -e -pattern -- src",
        ),
        ("grep -rn \"foo\"", "bykit find -n -F -e \"foo\" --"),
        (
            "grep -n -i hello sample.txt",
            "bykit find -n -i -F -e hello -- sample.txt",
        ),
        (
            "grep -E 'foo|bar' sample.txt",
            "bykit find -e 'foo|bar' -- sample.txt",
        ),
        (
            "grep -rnE '\\bfoo\\(\\)|\\w+\\s' src/",
            "bykit find -n -e '\\bfoo\\(\\)|\\w+\\s' -- src/",
        ),
        (
            "grep -rnE '(ab?)+c{2,3}|d{2}' src/",
            "bykit find -n -e '(ab?)+c{2,3}|d{2}' -- src/",
        ),
        (
            "grep -rnE '[[:digit:]]+[^]a-z-]' src/",
            "bykit find -n -e '[[:digit:]]+[^]a-z-]' -- src/",
        ),
        (
            "grep -l hello sample.txt",
            "bykit find --files -F -e hello -- sample.txt",
        ),
        (
            "grep -c hello sample.txt",
            "bykit find --count -F -e hello -- sample.txt",
        ),
        (
            "grep -C 2 hello sample.txt",
            "bykit find -C 2 -F -e hello -- sample.txt",
        ),
    ] {
        let out = run(command);
        assert!(!out.is_empty(), "expected rewrite for: {command}");
        let reply: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            unscoped(&reply["hookSpecificOutput"]["updatedInput"]["command"]),
            expected,
            "{command}"
        );
    }

    for command in [
        // Unsupported flags
        "grep -rn -v foo src",
        "grep -rnw foo src",
        "grep -rno foo src",
        "grep -rnP foo src",
        "grep -rnq foo src",
        "grep -rn -m 5 foo src",
        "grep -rn -e a -e b src",
        // Conflicts and duplicates
        "grep -rnFE foo src",
        "grep -rlc foo src",
        "grep -rl -C 2 foo src",
        "grep -rc -A 1 foo src",
        "grep -r -R foo src",
        "grep -i --ignore-case -r foo src",
        // Invalid/out-of-range context
        "grep -rn -C 201 foo src",
        "grep -rnC201 foo src",
        "grep -rn -C -1 foo src",
        "grep -rn -C",
        // Stdin or omitted path without -r
        "grep -n foo",
        "grep -E foo",
        "grep -rn foo -",
        "grep -rn -",
        // Globs, pipes, redirections, compounds
        "grep -rn foo 'src/*.rs'",
        "grep -rn foo src | head",
        "grep -rn foo src; echo ok",
        "grep -rn foo src > out",
        // BRE metacharacters without -F or -E
        "grep -rn \"a.b\" src/",
        "grep -rn \"^foo\" src/",
        "grep -rn \"foo*\" src/",
        // ERE backreference unsupported in Rust regex
        "grep -rnE '(foo)\\1' src/",
        // Escapes that grep reads as the plain letter, and brackets it reads literally
        "grep -rnE '\\d+' src/",
        "grep -rnE 'a\\tb' src/",
        "grep -rnE '[\\w]' src/",
        "grep -rnE '[[]' src/",
        "grep -rnE '[a&&b]' src/",
        // Repetitions that grep reads otherwise: of nothing, lazy, and `{,3}`
        "grep -rnE 'a|*b' src/",
        "grep -rnE '*a' src/",
        "grep -rnE '(+a)' src/",
        "grep -rnE '(?i)a' src/",
        "grep -rnE '(?:a)' src/",
        "grep -rnE 'a+?' src/",
        "grep -rnE 'a{1}?' src/",
        "grep -rnE 'a{,3}' src/",
        "grep -rnE 'a{b}' src/",
        "grep -rnE 'fn a{' src/",
        "grep -rnE 'a|b)' src/",
        "grep -E '\\d+' sample.txt",
        // Non-recursive directory, binary, BOM, missing
        "grep -n foo src",
        "grep -n -F needle binary.dat",
        "grep -n needle bom.txt",
        "grep -n foo missing.txt",
        // Flags after pattern
        "grep -r foo src -i",
        // Variables / subshells
        "grep -rn \"$PAT\" src",
        "grep -rn $(pat) src",
    ] {
        assert_eq!(run(command), "", "should not rewrite: {command}");
    }
}

#[test]
fn test_run_allows_safe_oneshot_flags_and_rejects_interactive_or_unknown() {
    let project = Project::new();
    let run = |command: &str| {
        handle(
            &project,
            "claude",
            json!({
                "hook_event_name": "PreToolUse",
                "cwd": project.path(),
                "tool_name": "Bash",
                "tool_input": {"command": command}
            }),
        )
    };

    for command in [
        "pnpm exec vp test run",
        "pnpm exec vp test run --config host/vitest.config.ts",
        "pnpm exec vp test run --config=host/vitest.config.ts -t \"renders header\"",
        "vitest run -c vitest.config.ts --testNamePattern \"login\" --reporter verbose --run --no-color",
        "pnpm test --filter web",
        "pnpm --filter web test",
        "pnpm --filter=web test --run",
        "npm test -- --run --no-color",
        "npx playwright test --config playwright.config.ts --reporter=list --no-color",
        "cargo test -- --nocapture",
        "cargo test parser -- --nocapture",
        "pytest -q -v -x -k \"test_auth\" tests/test_auth.py",
        "pytest -qx -k auth tests/test_auth.py",
        "python -m pytest -v -k \"login\" tests/",
    ] {
        let out = run(command);
        assert!(!out.is_empty(), "expected rewrite for: {command}");
        let reply: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            reply["hookSpecificOutput"]["updatedInput"]["command"],
            format!("bykit run -- {command}"),
            "{command}"
        );
    }

    for command in [
        // Interactive / waiting flags
        "vitest run --watch",
        "vitest run -w",
        "vitest run --watch=true",
        "pnpm exec vp test run --watch",
        "pnpm exec vp test run -w",
        "pnpm exec vp test",
        "playwright test --ui",
        "playwright test --debug",
        "playwright test --headed",
        "vitest run --inspect",
        "vitest run --inspect-brk",
        "vitest run --inspect-brk=9229",
        "npm test -- --watch",
        "npm test -- -w",
        "pnpm --filter web test --watch",
        // Unknown / unsafe flags
        "vitest run --coverage",
        "vitest run -u",
        "vitest run --unknown",
        "cargo test -- --ignored",
        "cargo test --nocapture",
        "vitest run -- --nocapture",
        "pytest --pdb",
        "pytest --help",
        "pytest -qw",
        "pnpm exec vp test run --config",
        "vitest run -t --run",
        // Pipes, compounds, env assignments
        "pnpm exec vp test run | head",
        "pnpm exec vp test run; echo ok",
        "pnpm exec vp test run > out.log",
        "CI=1 pnpm exec vp test run",
    ] {
        assert_eq!(run(command), "", "should not rewrite: {command}");
    }
}

#[test]
fn test_truncation_pipes_rewrite_to_bykit_run_and_reject_other_pipes() {
    let project = Project::new();
    project.write("sub/inner.ts", "export const x = 1;\n");

    let claude = |command: &str, timeout: u64| {
        handle(
            &project,
            "claude",
            json!({
                "hook_event_name": "PreToolUse",
                "cwd": project.path(),
                "tool_name": "Bash",
                "tool_input": {"command": command, "timeout": timeout}
            }),
        )
    };

    for (command, expected, timeout) in [
        (
            "cargo test 2>&1 | tail -n 50",
            "bykit run -- cargo test",
            5_000,
        ),
        (
            "cargo test 2>&1 | head -n 30",
            "bykit run -- cargo test",
            5_000,
        ),
        ("cargo test | tail -n 20", "bykit run -- cargo test", 5_000),
        ("cargo test | head -n 40", "bykit run -- cargo test", 5_000),
        (
            "cargo test 2>&1 | tail -50",
            "bykit run -- cargo test",
            5_000,
        ),
        ("cargo test | head -20", "bykit run -- cargo test", 5_000),
        (
            "cargo test 2>&1 | tail -n50",
            "bykit run -- cargo test",
            5_000,
        ),
        (
            "pnpm test 2>&1 | tail -n 30",
            "bykit run -- pnpm test",
            5_000,
        ),
        (
            "pytest -q tests/test_a.py 2>&1 | tail -n 25",
            "bykit run -- pytest -q tests/test_a.py",
            5_000,
        ),
        (
            "pytest -k \"a|b\" 2>&1 | tail -n 20",
            "bykit run -- pytest -k \"a|b\"",
            5_000,
        ),
        (
            "cd sub && cargo test 2>&1 | tail -n 40",
            "cd sub && bykit run -- cargo test",
            5_000,
        ),
        (
            "cd sub && pnpm test | head -30",
            "cd sub && bykit run -- pnpm test",
            5_000,
        ),
        (
            "cargo test 2>&1 | tail -n 50",
            "bykit run --timeout 601 -- cargo test",
            600_001,
        ),
        (
            "cargo test 2>&1 | grep FAIL",
            "bykit run --grep FAIL -- cargo test",
            5_000,
        ),
        (
            "cargo test | grep -i error",
            "bykit run --grep '(?i)error' -- cargo test",
            5_000,
        ),
    ] {
        let out = claude(command, timeout);
        assert!(!out.is_empty(), "expected rewrite for: {command}");
        let reply: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            unscoped(&reply["hookSpecificOutput"]["updatedInput"]["command"]),
            expected,
            "{command}"
        );
    }

    for command in [
        // Other pipe sinks must stay untouched
        "cargo test | awk '{print $1}'",
        "cargo test | tee out.log",
        "cargo test | wc -l",
        // Bare head/tail, zero/offset counts, follow mode
        "cargo test | head",
        "cargo test | tail",
        "cargo test 2>&1 | tail -n 0",
        "cargo test 2>&1 | tail -n +5",
        "cargo test 2>&1 | tail -f",
        // Multi-stage pipes, redirections, compounds
        "cargo test 2>&1 | tail -n 20 | grep err",
        "cargo test 2>&1 | tail -n 20 > out.log",
        "cargo test > out.log",
        "cargo test >> out.log",
        "cargo test > out.log 2>&1 | tail -n 20",
        "cargo test || tail -n 20",
        "cargo test 2>&1 | tail -n 20 && echo done",
        "cargo test 2>&1 | tail -n 20; echo done",
        // Interactive / non-test commands must not be rewritten
        "vitest run --watch 2>&1 | tail -n 20",
        "npm test -- -w | tail -n 20",
        "echo ok | tail -n 5",
        "cat sub/inner.ts | tail -n 5",
    ] {
        assert_eq!(claude(command, 5_000), "", "should not rewrite: {command}");
    }
}

#[test]
fn git_diff_rewrites_safe_readonly_forms_and_rejects_unsupported() {
    let project = Project::new();
    project.write("src/app.rs", "fn main() {}\n");
    project.write("sub/inner.ts", "export const a = 1;\n");
    project.write("sub dir/spaced.ts", "export const b = 2;\n");

    let run = |command: &str| {
        handle(
            &project,
            "claude",
            json!({
                "hook_event_name": "PreToolUse",
                "cwd": project.path(),
                "tool_name": "Bash",
                "tool_input": {"command": command}
            }),
        )
    };

    for (command, expected) in [
        ("git diff", "bykit diff"),
        ("git diff --staged", "bykit diff --staged"),
        ("git diff --cached", "bykit diff --staged"),
        ("git diff --stat", "bykit diff"),
        ("git diff --staged --stat", "bykit diff --staged"),
        ("git diff --cached --stat", "bykit diff --staged"),
        ("git diff --stat --staged", "bykit diff --staged"),
        (
            "git diff HEAD~1 -- src/app.rs",
            "bykit diff --base HEAD~1 --file src/app.rs",
        ),
        (
            "git diff HEAD -- src/app.rs",
            "bykit diff --base HEAD --file src/app.rs",
        ),
        (
            "git diff --staged 'HEAD^' -- src/app.rs",
            "bykit diff --staged --base 'HEAD^' --file src/app.rs",
        ),
        ("git diff '@~2^2'", "bykit diff --base '@~2^2'"),
        ("git diff main...HEAD", "bykit diff main...HEAD"),
        ("git diff -- src/app.rs", "bykit diff --file src/app.rs"),
        (
            "git diff --staged -- src/app.rs",
            "bykit diff --staged --file src/app.rs",
        ),
        ("git diff src/app.rs", "bykit diff --file src/app.rs"),
        ("git diff --stat -- src/app.rs", "bykit diff -- src/app.rs"),
        (
            "git diff main..HEAD -- src/app.rs",
            "bykit diff main..HEAD --file src/app.rs",
        ),
        ("cd sub && git diff", "cd sub && bykit diff"),
        (
            "cd sub && git diff --staged",
            "cd sub && bykit diff --staged",
        ),
        (
            "cd sub && git diff HEAD -- inner.ts",
            "cd sub && bykit diff --base HEAD --file inner.ts",
        ),
        (
            "git diff -- 'sub dir/spaced.ts'",
            "bykit diff --file 'sub dir/spaced.ts'",
        ),
        ("git --no-pager diff", "bykit diff"),
        ("git --no-pager diff --stat", "bykit diff"),
        ("git --no-pager diff --staged", "bykit diff --staged"),
        (
            "git --no-pager diff -- src/app.rs",
            "bykit diff --file src/app.rs",
        ),
        (
            "git --no-pager diff HEAD -- src/app.rs",
            "bykit diff --base HEAD --file src/app.rs",
        ),
        ("cd sub && git --no-pager diff", "cd sub && bykit diff"),
    ] {
        let out = run(command);
        assert!(!out.is_empty(), "expected rewrite for: {command}");
        let reply: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            unscoped(&reply["hookSpecificOutput"]["updatedInput"]["command"]),
            expected,
            "{command}"
        );
    }

    for command in [
        // Unsupported / formatting flags
        "git diff --name-only",
        "git diff --name-status",
        "git diff -U5",
        "git diff -U 5",
        "git diff --unified=5",
        "git diff --no-index a.txt b.txt",
        "git diff --word-diff",
        "git diff --shortstat",
        "git diff --numstat",
        "git diff -w",
        "git diff --check",
        // `bykit diff --base` compares with the merge base: only a revision that HEAD
        // holds means the same as in Git.
        "git diff main",
        "git diff origin/main -- src/app.rs",
        "git diff --staged main",
        "git diff abc1234",
        "git diff v1.0.0 -- src/app.rs",
        "git diff ORIG_HEAD",
        "git diff HEADX",
        "git diff HEAD@{1}",
        "git diff HEAD^!",
        // Conflicting / duplicate / ambiguous forms
        "git diff --staged --cached",
        "git diff --staged main..HEAD",
        "git diff a b",
        "git diff main HEAD -- src/app.rs",
        // Pipes, redirections, compounds
        "git diff | head -n 20",
        "git diff | grep foo",
        "git diff > patch.diff",
        "git diff >> patch.diff",
        "git diff && git status",
        "git diff; echo ok",
        // Globs, pathspec magic, parent traversal, variables, non-diff
        "git diff -- 'src/*.rs'",
        "git diff -- ':(exclude)Cargo.lock'",
        "git diff HEAD:src/app.rs",
        "git diff -- ../outside.rs",
        "git diff -- -weird",
        "git diff \"$REV\" -- src/app.rs",
        "git log",
        // `--no-pager` keeps every other check
        "git --no-pager diff --name-only",
        "git --no-pager diff -U5",
        "git --no-pager diff | head -n 20",
        "git --no-pager diff > patch.diff",
        "git --no-pager diff a b",
        "git --no-pager --no-pager diff",
        "git diff --no-pager",
        "git --paginate diff",
        "git -C sub diff",
        "git --no-pager log",
    ] {
        assert_eq!(run(command), "", "should not rewrite: {command}");
    }
}

#[test]
fn rg_files_and_git_log_oneline_rewrite_only_safe_literal_forms() {
    let project = Project::new();
    project.write("src/app.rs", "fn main() {}\n");
    project.write("sub/inner.ts", "export const a = 1;\n");
    project.write("sub dir/spaced.ts", "export const b = 2;\n");

    let run = |command: &str| {
        handle(
            &project,
            "claude",
            json!({
                "hook_event_name": "PreToolUse",
                "cwd": project.path(),
                "tool_name": "Bash",
                "tool_input": {"command": command}
            }),
        )
    };

    for (command, expected) in [
        ("rg --files", "bykit find --files"),
        ("rg --files src", "bykit find --files src"),
        ("rg --files .", "bykit find --files ."),
        ("rg --files 'sub dir'", "bykit find --files 'sub dir'"),
        ("cd sub && rg --files", "cd sub && bykit find --files"),
        ("git log -n 5 --oneline", "bykit history --limit 5"),
        ("git log --oneline -n 5", "bykit history --limit 5"),
        ("git log -20 --oneline", "bykit history --limit 20"),
        ("git log --oneline -3", "bykit history --limit 3"),
        (
            "git log --oneline -n 10 src/app.rs",
            "bykit history --limit 10 src/app.rs",
        ),
        (
            "git log --oneline -n 10 -- src/app.rs",
            "bykit history --limit 10 src/app.rs",
        ),
        (
            "git log -5 --oneline 'sub dir/spaced.ts'",
            "bykit history --limit 5 'sub dir/spaced.ts'",
        ),
        (
            "git --no-pager log --oneline -n 8",
            "bykit history --limit 8",
        ),
        ("git log --oneline -200", "bykit history --limit 200"),
        (
            "cd sub && git log --oneline -n 4 inner.ts",
            "cd sub && bykit history --limit 4 inner.ts",
        ),
    ] {
        let out = run(command);
        assert!(!out.is_empty(), "expected rewrite for: {command}");
        let reply: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            unscoped(&reply["hookSpecificOutput"]["updatedInput"]["command"]),
            expected,
            "{command}"
        );
    }

    for command in [
        // rg --files with other flags, missing folders, pipes and redirections
        "rg --files -g '*.rs'",
        "rg --files --hidden",
        "rg --files src sub",
        "rg --files missing",
        "rg --files src/app.rs",
        "rg --files ../outside",
        "rg --files 'src/*'",
        "rg --files | head -n 20",
        "rg --files | grep app",
        "rg --files > files.txt",
        "rg --files; echo ok",
        // git log without --oneline or a count, or with other flags
        "git log",
        "git log --oneline",
        "git log -n 5",
        "git log -n5 --oneline",
        "git log -n 0 --oneline",
        "git log -n 201 --oneline",
        "git log -0 --oneline",
        "git log -n 5 -n 6 --oneline",
        "git log --oneline --oneline -n 5",
        "git log --oneline -n 5 --format=%H",
        "git log --oneline -n 5 --grep fix",
        "git log --oneline -n 5 -S needle",
        "git log --oneline -n 5 -p",
        "git log --oneline -n 5 --stat",
        "git log --oneline -n 5 main",
        "git log --oneline -n 5 missing.rs",
        "git log --oneline -n 5 src",
        "git log --oneline -n 5 src/app.rs sub/inner.ts",
        "git log --oneline -n 5 ../outside.rs",
        "git log --oneline -n 5 'src/*.rs'",
        "git log --oneline -n 5 | head -n 3",
        "git log --oneline -n 5 > log.txt",
        "git log --oneline -n 5 && git status",
        "git log --oneline -n \"$N\"",
        "git -C sub log --oneline -n 5",
        "git --paginate log --oneline -n 5",
    ] {
        assert_eq!(run(command), "", "should not rewrite: {command}");
    }
}

#[test]
fn timeout_prefix_and_lint_typecheck_rewrites_are_safe() {
    let project = Project::new();
    project.write("sub/inner.ts", "export const x = 1;\n");

    let claude = |command: &str, timeout: u64| {
        handle(
            &project,
            "claude",
            json!({
                "hook_event_name": "PreToolUse",
                "cwd": project.path(),
                "tool_name": "Bash",
                "tool_input": {"command": command, "timeout": timeout}
            }),
        )
    };

    for (command, expected, timeout) in [
        (
            "timeout 300 pnpm exec oxlint src 2>&1 | tail -15",
            "bykit run --timeout 300 -- pnpm exec oxlint src",
            5_000,
        ),
        (
            "timeout 240 pnpm exec tsrs --noEmit --fast 2>&1 | tail -30",
            "bykit run --timeout 240 -- pnpm exec tsrs --noEmit --fast",
            5_000,
        ),
        (
            "timeout 300 cargo test 2>&1 | tail -n 50",
            "bykit run --timeout 300 -- cargo test",
            5_000,
        ),
        (
            "timeout 120 cargo test",
            "bykit run --timeout 120 -- cargo test",
            5_000,
        ),
        (
            "timeout 240 cargo test",
            "bykit run --timeout 240 -- cargo test",
            600_001,
        ),
        (
            "timeout 900 cargo test",
            "bykit run --timeout 900 -- cargo test",
            600_001,
        ),
        ("oxlint src", "bykit run -- oxlint src", 5_000),
        (
            "npx eslint -c eslint.config.js src",
            "bykit run -- npx eslint -c eslint.config.js src",
            5_000,
        ),
        (
            "yarn tsc --noEmit -p tsconfig.json",
            "bykit run -- yarn tsc --noEmit -p tsconfig.json",
            5_000,
        ),
        (
            "pnpm exec tsrs --noEmit --fast",
            "bykit run -- pnpm exec tsrs --noEmit --fast",
            5_000,
        ),
        (
            "pnpm exec vp lint src",
            "bykit run -- pnpm exec vp lint src",
            5_000,
        ),
        (
            "pnpm exec vp fmt --check",
            "bykit run -- pnpm exec vp fmt --check",
            5_000,
        ),
        (
            "npx prettier --check src",
            "bykit run -- npx prettier --check src",
            5_000,
        ),
        (
            "cargo clippy --all-targets --locked -- -D warnings",
            "bykit run -- cargo clippy --all-targets --locked -- -D warnings",
            5_000,
        ),
        (
            "cargo check --all-targets -q",
            "bykit run -- cargo check --all-targets -q",
            5_000,
        ),
        ("ruff check src", "bykit run -- ruff check src", 5_000),
        (
            "python3 -m ruff check --config pyproject.toml src",
            "bykit run -- python3 -m ruff check --config pyproject.toml src",
            5_000,
        ),
        (
            "python -m mypy src",
            "bykit run -- python -m mypy src",
            5_000,
        ),
        (
            "npx pyright --project pyrightconfig.json src",
            "bykit run -- npx pyright --project pyrightconfig.json src",
            5_000,
        ),
        (
            "cd sub && timeout 180 pnpm exec oxlint . 2>&1 | tail -20",
            "cd sub && bykit run --timeout 180 -- pnpm exec oxlint .",
            5_000,
        ),
    ] {
        let out = claude(command, timeout);
        assert!(!out.is_empty(), "expected rewrite for: {command}");
        let reply: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            unscoped(&reply["hookSpecificOutput"]["updatedInput"]["command"]),
            expected,
            "{command}"
        );
    }

    for command in [
        // Invalid timeout arguments
        "timeout 0 cargo test",
        "timeout -k 5 300 cargo test",
        "timeout 10s cargo test",
        "timeout 300",
        "timeout 300 'pytest'",
        "timeout 300 rg needle src",
        // Missing required read-only flags
        "tsc",
        "npx tsc -p tsconfig.json",
        "pnpm exec tsrs --fast",
        "vp fmt",
        "vp fmt src",
        "prettier src",
        // Mutating / interactive / informational / unknown flags
        "prettier --write src",
        "oxlint --fix src",
        "oxlint --fix-dangerously src",
        "eslint --fix src",
        "eslint --fix-suggestions src",
        "cargo clippy --fix",
        "cargo clippy --fix --allow-dirty",
        "cargo clippy --allow-staged",
        "cargo clippy --",
        "cargo clippy -- --fix",
        "ruff check --fix src",
        "ruff format src",
        "eslint --watch src",
        "eslint -w src",
        "oxlint --help",
        "oxlint -h",
        "oxlint --version",
        "oxlint -V",
        "oxlint --unknown-flag src",
        // Unsafe pipes / compounds
        "pnpm exec oxlint src | grep -v error",
        "timeout 300 pnpm exec oxlint src; echo ok",
    ] {
        assert_eq!(claude(command, 5_000), "", "should not rewrite: {command}");
    }
}

#[test]
fn grep_include_and_search_truncation_pipes_rewrite_safely() {
    let project = Project::new();
    project.write("src/lib.rs", "pub fn foo() {}\n");
    project.write("sub/inner.ts", "export const alpha = 1;\n");

    let run = |agent: &str, command: &str| {
        handle(
            &project,
            agent,
            json!({
                "hook_event_name": "PreToolUse",
                "cwd": project.path(),
                "tool_name": "Bash",
                "tool_input": {"command": command}
            }),
        )
    };

    for (command, expected) in [
        (
            "grep -rn --include=\"*.ts\" \"foo\" src/",
            "bykit find -n -g \"*.ts\" -F -e \"foo\" -- src/",
        ),
        (
            "grep -rn --include='*.rs' foo src/",
            "bykit find -n -g '*.rs' -F -e foo -- src/",
        ),
        (
            "grep -rn --include '*.ts' --include '*.tsx' \"foo\" src/",
            "bykit find -n -g '*.ts' -g '*.tsx' -F -e \"foo\" -- src/",
        ),
        (
            "grep -rn --include=Cargo.toml foo src/",
            "bykit find -n -g Cargo.toml -F -e foo -- src/",
        ),
        (
            "grep -rn \"foo\" src/ | head -n 60",
            "bykit find -n -F --max 60 -e \"foo\" -- src/",
        ),
        (
            "grep -rn \"foo\" src/ | head -40",
            "bykit find -n -F --max 40 -e \"foo\" -- src/",
        ),
        (
            "grep -rn \"foo\" src/ | head -n25",
            "bykit find -n -F --max 25 -e \"foo\" -- src/",
        ),
        (
            "grep -rn --include=\"*.ts\" \"foo\" src/ | head -n 30",
            "bykit find -n -g \"*.ts\" -F --max 30 -e \"foo\" -- src/",
        ),
        (
            "grep -rn \"foo\" --include='*.ts' src/ | head -5",
            "bykit find -n -g '*.ts' -F --max 5 -e \"foo\" -- src/",
        ),
        (
            "rg \"foo|bar\" src | head -n 20",
            "bykit find --max 20 -e \"foo|bar\" -- src",
        ),
        (
            "rg -n -i needle src | head -15",
            "bykit find -n -i --max 15 -e needle -- src",
        ),
        (
            "rg -l needle src | head -n10",
            "bykit find --files --max 10 -e needle -- src",
        ),
        (
            "rg -- \"--count\" src | head -n 5",
            "bykit find --max 5 -e \"--count\" -- src",
        ),
        (
            "cd sub && rg \"alpha\" . | head -n 12",
            "cd sub && bykit find --max 12 -e \"alpha\" -- .",
        ),
        (
            "cd sub && grep -rn --include=\"*.ts\" \"alpha\" . | head -20",
            "cd sub && bykit find -n -g \"*.ts\" -F --max 20 -e \"alpha\" -- .",
        ),
    ] {
        let out = run("claude", command);
        assert!(!out.is_empty(), "expected rewrite for: {command}");
        let reply: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            unscoped(&reply["hookSpecificOutput"]["updatedInput"]["command"]),
            expected,
            "{command}"
        );
    }

    // PowerShell `Select-Object -First N` only rewrites on Windows PowerShell hosts.
    for (command, expected) in [
        (
            "rg \"foo\" src | Select-Object -First 25",
            "bykit find --max 25 -e \"foo\" -- src",
        ),
        (
            "grep -rn \"foo\" src/ | select-object -first 15",
            "bykit find -n -F --max 15 -e \"foo\" -- src/",
        ),
    ] {
        assert_eq!(
            run("claude", command),
            "",
            "claude must not rewrite: {command}"
        );
        let out = run("codex", command);
        if cfg!(windows) {
            let reply: Value = serde_json::from_str(&out).unwrap();
            assert_eq!(
                unscoped(&reply["hookSpecificOutput"]["updatedInput"]["command"]),
                expected,
                "{command}"
            );
        } else {
            assert!(out.is_empty(), "{command}");
        }
    }

    for command in [
        "grep -rn --include='' foo src/",
        "grep -rn --include= foo src/",
        "grep -rn --include -bad foo src/",
        "grep -rn --include='-bad' foo src/",
        "grep -rn --include='!*.test.ts' foo src/",
        "grep -rn --include=\"*.ts\"",
        "grep -rn --include=\"$GLOB\" foo src/",
        "grep -rn --include=*.ts foo src/",
        "rg needle | head",
        "grep -rn foo src | head",
        "rg needle | head -n 0",
        "rg needle | tail -n 10",
        "rg --count needle src | head -n 10",
        "rg -c needle src | head -n 10",
        "grep -rc foo src | head -n 10",
        "grep -rn --count foo src | head -n 10",
        "rg needle src 2>&1 | head -n 10",
        "rg needle src | head -n 10 | grep x",
        "rg needle src | head -n 10 > out.txt",
        "rg needle src | Select-Object -First 0",
        "rg needle src | Select-Object -First 10 -Skip 2",
    ] {
        assert_eq!(run("codex", command), "", "should not rewrite: {command}");
    }
}

#[test]
fn powershell_get_content_slice_rewrites_on_windows_only() {
    let project = Project::new();
    project.write("read me.txt", "first\nsecond\nthird\n");
    project.write("sub/inner.ts", "alpha\nbeta\ngamma\n");
    project.write("binary.dat", "needle\0");

    let run = |agent: &str, command: &str| {
        handle(
            &project,
            agent,
            json!({
                "hook_event_name": "PreToolUse",
                "cwd": project.path(),
                "tool_name": "Bash",
                "tool_input": {"command": command}
            }),
        )
    };

    for (command, expected) in [
        (
            "(Get-Content 'read me.txt')[0..9]",
            "bykit read --all --lines 1:10 -- 'read me.txt'",
        ),
        (
            "(Get-Content -LiteralPath '.\\read me.txt')[410..427]",
            "bykit read --all --lines 411:428 -- '.\\read me.txt'",
        ),
        (
            "(get-content -path sub\\inner.ts)[0..0]",
            "bykit read --all --lines 1:1 -- sub\\inner.ts",
        ),
        (
            "( Get-Content sub\\inner.ts )[1..2]",
            "bykit read --all --lines 2:3 -- sub\\inner.ts",
        ),
        (
            "cd sub && (Get-Content inner.ts)[0..1]",
            "cd sub && bykit read --all --lines 1:2 -- inner.ts",
        ),
    ] {
        assert_eq!(
            run("claude", command),
            "",
            "claude must not rewrite: {command}"
        );
        let out = run("codex", command);
        if cfg!(windows) {
            let reply: Value = serde_json::from_str(&out).unwrap();
            assert_eq!(
                unscoped(&reply["hookSpecificOutput"]["updatedInput"]["command"]),
                expected,
                "{command}"
            );
        } else {
            assert!(out.is_empty(), "{command}");
        }
    }

    for command in [
        "(Get-Content 'read me.txt')[-5..-1]",
        "(Get-Content 'read me.txt')[5..2]",
        "(Get-Content \"$env:TEMP\")[0..5]",
        "(Get-Content -Path a.txt,b.txt)[0..5]",
        "(Get-Content 'read me.txt')[0..5] | Select-Object -First 2",
        "(Get-Content 'read me.txt')[0..5]; echo hi",
        "(Get-Content binary.dat)[0..5]",
        "(Get-Content 'read me.txt' -Raw)[0..5]",
        "('Get-Content' 'read me.txt')[0..5]",
    ] {
        assert_eq!(run("codex", command), "", "should not rewrite: {command}");
    }
}

#[test]
fn git_show_rewrites_only_repo_root_files_and_git_status_is_left_untouched() {
    let project = Project::new();
    project.write("src/app.rs", "fn main() {}\n");
    project.write("sub/inner.ts", "export const a = 1;\n");

    let run_in = |cwd: &Path, command: &str| {
        handle(
            &project,
            "claude",
            json!({
                "hook_event_name": "PreToolUse",
                "cwd": cwd,
                "tool_name": "Bash",
                "tool_input": {"command": command}
            }),
        )
    };
    let run = |command: &str| run_in(project.path(), command);

    for (command, expected) in [
        (
            "git show HEAD:src/app.rs",
            "bykit read --all --rev HEAD -- src/app.rs",
        ),
        (
            "git show HEAD~1:src/app.rs",
            "bykit read --all --rev HEAD~1 -- src/app.rs",
        ),
        (
            "git show 'HEAD:sub dir/spaced.ts'",
            "bykit read --all --rev HEAD -- 'sub dir/spaced.ts'",
        ),
        (
            "git show \"main:sub dir/spaced.ts\"",
            "bykit read --all --rev main -- \"sub dir/spaced.ts\"",
        ),
        (
            "git show HEAD:src/app.rs | sed -n 10,40p",
            "bykit read --all --rev HEAD --lines 10:40 -- src/app.rs",
        ),
        (
            "git show HEAD:src/app.rs | sed -n '10,40p'",
            "bykit read --all --rev HEAD --lines 10:40 -- src/app.rs",
        ),
        (
            "git show HEAD:src/app.rs | head -n 25",
            "bykit read --all --rev HEAD --lines 1:25 -- src/app.rs",
        ),
        (
            "git show HEAD:src/app.rs | head -25",
            "bykit read --all --rev HEAD --lines 1:25 -- src/app.rs",
        ),
        (
            "git show HEAD:src/app.rs | head -n25",
            "bykit read --all --rev HEAD --lines 1:25 -- src/app.rs",
        ),
    ] {
        let out = run(command);
        assert!(!out.is_empty(), "expected rewrite for: {command}");
        let reply: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            unscoped(&reply["hookSpecificOutput"]["updatedInput"]["command"]),
            expected,
            "{command}"
        );
    }

    // Running `git show REV:PATH` from a subdirectory must NOT be rewritten because git resolves
    // `REV:PATH` from repo root while `bykit read --rev` resolves relative to cwd.
    assert_eq!(
        run_in(&project.path().join("sub"), "git show HEAD:src/app.rs"),
        ""
    );
    assert_eq!(
        run_in(&project.path().join("sub"), "git show HEAD:inner.ts"),
        ""
    );

    for command in [
        // git status is intentionally left untouched so file paths and exit codes are preserved.
        "git status",
        "git status -s",
        "git status --short",
        "git status -sb",
        "cd sub && git status -sb",
        "git status --porcelain",
        "git status | head -n 10",
        "git status > out.txt",
        // Subdirectory cd + git show or tree/directory targets must not be rewritten.
        "cd sub && git show HEAD:inner.ts | sed -n '1,2p'",
        "git show HEAD:src",
        "git show HEAD:sub",
        // Unsupported / unsafe git show forms
        "git show HEAD",
        "git show --stat HEAD:src/app.rs",
        "git show HEAD:src/",
        "git show HEAD:.",
        "git show :src/app.rs",
        "git show HEAD:",
        "git show HEAD:../outside.rs",
        "git show HEAD:src/*.rs",
        "git show HEAD:src/a:b.rs",
        "git show main..HEAD:src/app.rs",
        "git show 'HEAD;echo hi:src/app.rs'",
        "git show 'HEAD:src/app.rs;echo hi'",
        "git show HEAD:src/app.rs | head",
        "git show HEAD:src/app.rs | head -n 0",
        "git show HEAD:src/app.rs | tail -n 10",
        "git show HEAD:src/app.rs | sed -n '40,10p'",
        "git show HEAD:src/app.rs | sed -n '0,10p'",
        "git show HEAD:src/app.rs | sed -n '1,10p;2d'",
        "git show HEAD:src/app.rs | grep main",
        "git show HEAD:src/app.rs 2>&1 | head -n 10",
        "git show HEAD:src/app.rs > old.rs",
    ] {
        assert_eq!(run(command), "", "should not rewrite: {command}");
    }
}

#[test]
fn hook_self_emits_exe_when_off_path_and_disable_env_suppresses_rewrites() {
    let project = Project::new();
    project.write("note.txt", "hello\n");
    let event = json!({
        "hook_event_name": "PreToolUse",
        "cwd": project.path(),
        "tool_name": "Bash",
        "tool_input": {"command": "cat note.txt"}
    })
    .to_string();

    // BYKIT_DISABLE_HOOK=1 makes the hook a silent pass-through.
    let disabled = project
        .bykit()
        .env("BYKIT_DISABLE_HOOK", "1")
        .args(["hook", "claude"])
        .write_stdin(event.clone())
        .output()
        .unwrap();
    assert!(disabled.status.success());
    assert!(disabled.stdout.is_empty());

    // `--self` with empty PATH emits the absolute executable path instead of bare `bykit`.
    let off_path = project
        .bykit()
        .env("PATH", "")
        .args(["hook", "claude", "--self"])
        .write_stdin(event)
        .output()
        .unwrap();
    assert!(off_path.status.success());
    let reply: Value = serde_json::from_slice(&off_path.stdout).unwrap();
    let rewritten = reply["hookSpecificOutput"]["updatedInput"]["command"]
        .as_str()
        .unwrap();
    assert!(
        rewritten.ends_with(" read -- note.txt"),
        "expected read rewrite: {rewritten}"
    );
    assert!(
        !rewritten.starts_with("bykit "),
        "expected absolute exe path when off PATH: {rewritten}"
    );
    assert!(
        rewritten.to_ascii_lowercase().contains("bykit"),
        "{rewritten}"
    );
}

#[test]
fn compound_scripts_are_never_rewritten_or_denied() {
    let project = Project::new();
    project.write("a.txt", "alpha\nbeta\ngamma\n");
    project.write("b.txt", "one\ntwo\nthree\n");
    project.write("src/app.rs", "pub fn foo() {}\npub fn bar() {}\n");

    let run = |command: &str| {
        handle(
            &project,
            "claude",
            json!({
                "hook_event_name": "PreToolUse",
                "cwd": project.path(),
                "tool_name": "Bash",
                "tool_input": {"command": command}
            }),
        )
    };

    for command in [
        "cat a.txt; cat b.txt",
        "grep -rn foo src; grep -rn bar src",
        "cd . && sed -n 1,2p a.txt; echo ----; sed -n 2,3p b.txt",
        "for f in a.txt b.txt; do cat $f; done",
        "cd . && for f in *.txt; do cat $f; done",
        "python3 - <<'EOF'\nimport csv\nprint(list(csv.DictReader(open('data.csv'))))\nEOF",
        "cd . && cat a.txt && cat b.txt",
    ] {
        assert!(run(command).is_empty(), "{command}");
    }
    let canon = project.path().canonicalize().unwrap();
    let canon_str = canon.to_string_lossy();
    let stripped = canon_str.strip_prefix(r"\\?\").unwrap_or(&canon_str);
    let cd_same = if cfg!(windows) && stripped.as_bytes().get(1) == Some(&b':') {
        let drive = (stripped.as_bytes()[0] as char).to_ascii_lowercase();
        let rest = stripped[2..].replace('\\', "/");
        format!("/{drive}{rest}")
    } else {
        stripped.replace('\\', "/")
    };
    let msys_cmd = format!("cd {cd_same} && cat a.txt | head -2; echo ----; grep -rn foo src");
    assert!(run(&msys_cmd).is_empty());
    // Unsafe, side-effecting, trailing-echo, test-run, cd-mixed, or too-long chains stay untouched.
    for command in [
        "cat a.txt; echo ok",
        "echo ----; cat a.txt; cat b.txt",
        "cat a.txt; echo ----; echo ====; cat b.txt",
        "cat a.txt; echo -n sep; cat b.txt",
        "cat a.txt; echo $SECRET; cat b.txt",
        "cat a.txt; rm b.txt; cat a.txt",
        "cat a.txt; git status",
        "cargo test; cat a.txt",
        "cat a.txt; cargo test",
        "cd src && cat app.rs; cat app.rs",
        "cat a.txt;; cat b.txt",
        "cat a.txt; cat b.txt;",
        "cat a.txt; cat b.txt > out.txt",
        "cat a.txt; cat a.txt; cat a.txt; cat a.txt; cat a.txt; cat a.txt; cat a.txt",
    ] {
        assert_eq!(run(command), "", "should not rewrite: {command}");
    }

    // Resolving the executable via --self must not change compound script handling.
    let event = json!({
        "hook_event_name": "PreToolUse",
        "cwd": project.path(),
        "tool_name": "Bash",
        "tool_input": {"command": "cat a.txt; echo ----; cat b.txt"}
    })
    .to_string();
    let off_path = project
        .bykit()
        .env("PATH", "")
        .args(["hook", "claude", "--self"])
        .write_stdin(event)
        .output()
        .unwrap();
    assert!(off_path.status.success());
    assert!(off_path.stdout.is_empty());
}

fn claude_event(project: &Project, command: &str) -> Value {
    json!({
        "hook_event_name": "PreToolUse",
        "cwd": project.path(),
        "tool_name": "Bash",
        "tool_input": {"command": command}
    })
}

fn handle_env(project: &Project, agent: &str, event: &Value, env: &[(&str, &str)]) -> String {
    let mut cmd = project.bykit();
    for (key, value) in env {
        cmd.env(key, value);
    }
    let output = cmd
        .args(["hook", agent])
        .write_stdin(event.to_string())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn test_grep_pipes_rewrite_but_exit_echo_chains_pass_through() {
    let project = Project::new();
    project.write("sub/inner.ts", "export const x = 1;\n");
    for (command, expected) in [
        (
            "npm test 2>&1 | grep -E \"Error|fail\" | head -80",
            "bykit run --grep 'Error|fail' --head 80 -- npm test",
        ),
        (
            "npm test 2>&1 | grep -E 'Error|fail' | head -n 80",
            "bykit run --grep 'Error|fail' --head 80 -- npm test",
        ),
        (
            "cargo test 2>&1 | grep FAIL | tail -5",
            "bykit run --grep FAIL --tail 5 -- cargo test",
        ),
        (
            "npm test 2>&1 | grep -iE \"error|warn\"",
            "bykit run --grep '(?i)error|warn' -- npm test",
        ),
        (
            "npm test 2>&1 | grep -F \"a.b(\" | tail -n 3",
            "bykit run --grep 'a\\.b\\(' --tail 3 -- npm test",
        ),
        (
            "cd sub && npm test 2>&1 | grep -E \"FAIL|Error\" | head -40",
            "cd sub && bykit run --grep 'FAIL|Error' --head 40 -- npm test",
        ),
        (
            "pnpm exec oxlint src | grep error",
            "bykit run --grep error -- pnpm exec oxlint src",
        ),
    ] {
        let out = handle(&project, "claude", claude_event(&project, command));
        assert!(!out.is_empty(), "expected rewrite for: {command}");
        let reply: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            unscoped(&reply["hookSpecificOutput"]["updatedInput"]["command"]),
            expected,
            "{command}"
        );
    }
    for command in [
        // Unsupported grep flags, file operands, BRE syntax, multiple patterns.
        "npm test 2>&1 | grep -v FAIL",
        "npm test 2>&1 | grep -n FAIL",
        "npm test 2>&1 | grep -c FAIL",
        "npm test 2>&1 | grep FAIL log.txt",
        "npm test 2>&1 | grep -e FAIL",
        "npm test 2>&1 | grep \"a|b\"",
        "npm test 2>&1 | grep 'a\\|b'",
        "npm test 2>&1 | grep -E 'a\\1'",
        "npm test 2>&1 | grep -EF a",
        "npm test 2>&1 | grep -E \"it's\"",
        "npm test 2>&1 | grep --color=never FAIL",
        // Output redirection, other sinks, non-test commands, interactive runs.
        "npm test 2>&1 | grep FAIL > out.log",
        "npm test 2>&1 | grep FAIL | wc -l",
        "npm test 2>&1 | grep FAIL | head",
        "npm test 2>&1 | grep FAIL | head -n 0",
        "npm test 2>&1 | grep FAIL | head -5 | tail -2",
        "echo hi | grep hi",
        "cat sub/inner.ts | grep x",
        "vitest --watch 2>&1 | grep FAIL",
        "npm test; echo $?",
        "npm test 2>&1; echo \"EXIT=$?\"",
        "cargo test 2>&1 | tail -n 30; echo \"EXIT=$?\"",
        "cd sub && npm test 2>&1; echo \"EXIT=$?\"",
        "npm test; echo done",
        "npm test; echo $HOME",
        "npm test; echo '$?'",
        "npm test; echo $?; echo again",
        "npm run build; echo $?",
        "npm test 2>&1 | wc -l; echo $?",
    ] {
        let out = handle(&project, "claude", claude_event(&project, command));
        let rewritten = serde_json::from_str::<Value>(&out)
            .ok()
            .and_then(|reply| reply["hookSpecificOutput"].get("updatedInput").cloned());
        assert_eq!(rewritten, None, "should not rewrite: {command}");
    }
}

const SQL_REASON: &str = "bykit: Combine totals in `bykit sql DB 'SELECT ...'` (CSV/JSONL FROM data) or loaded bykit_sql. For SQLite use --discover for columns and sampled labels, --schema for definitions only. Quote paths. (Set BYKIT_HOOK_STRICT=0 to bypass.)";
const AWK_REASON: &str = "bykit: For CSV/JSONL use `bykit sql FILE 'SELECT ... FROM data'` or already loaded bykit_sql. Quote paths. (Set BYKIT_HOOK_STRICT=0 to bypass.)";

fn strict_cases() -> Vec<(&'static str, &'static str)> {
    vec![
        ("sqlite3 app.db \".tables\"", SQL_REASON),
        (
            "sqlite3 -header -column data/app.sqlite \"SELECT * FROM users LIMIT 5;\" | head -20",
            SQL_REASON,
        ),
        (
            "python3 -c \"import csv; print(list(csv.DictReader(open('data.csv')))[:3])\"",
            SQL_REASON,
        ),
        (
            "python -c \"import json; rows=[json.loads(l) for l in open('events.jsonl')]; print(len(rows))\"",
            SQL_REASON,
        ),
        (
            "python3 -c \"import sqlite3; c=sqlite3.connect('app.db'); print(c.execute('select count(*) from t').fetchall())\"",
            SQL_REASON,
        ),
        ("awk -F, '{print $2}' data.csv | head", AWK_REASON),
        ("awk -F, '$3 > 100 {print $1}' data.csv", AWK_REASON),
        (
            "cat data.csv | awk -F, '{s+=$2} END {print s}'",
            AWK_REASON,
        ),
    ]
}

#[test]
fn codex_unified_exec_uses_bash_and_preserves_compound_commands() {
    let project = Project::new();
    let run = |command: &str| {
        handle(
            &project,
            "codex",
            json!({"hook_event_name":"PreToolUse","cwd":project.path(),
                "tool_name":"Bash","tool_input":{"command":command}}),
        )
    };
    let query = r#"sqlite3 -readonly ledger.db ".schema sales" "SELECT COUNT(*) FROM sales;""#;
    let reply: Value = serde_json::from_str(&run(query)).unwrap();
    let hook = &reply["hookSpecificOutput"];
    assert_eq!(hook["permissionDecision"], "deny");
    assert_eq!(hook["permissionDecisionReason"], SQL_REASON);
    assert!(hook.get("updatedInput").is_none());
    assert_eq!(run(&format!("Get-Content settings.json; {query}")), "");
    assert_eq!(run("bykit sql ledger.db --profile sales"), "");
    assert_eq!(run("sqlite3 ledger.db 'DELETE FROM sales'"), "");
}

#[test]
fn strict_mode_denies_read_only_anti_patterns_for_each_protocol() {
    let project = Project::new();
    for (command, reason) in strict_cases() {
        let out = handle(&project, "claude", claude_event(&project, command));
        let reply: Value = serde_json::from_str(&out)
            .unwrap_or_else(|_| panic!("expected deny for: {command}: {out}"));
        assert_eq!(
            reply,
            json!({"hookSpecificOutput":{
                "hookEventName": "PreToolUse",
                "permissionDecision": "deny",
                "permissionDecisionReason": reason,
            }}),
            "{command}"
        );
    }
    let command = "sqlite3 app.db \".tables\"";
    for agent in ["codex", "grok", "antigravity"] {
        for tool in ["Bash", "shell"] {
            let mut event = claude_event(&project, command);
            event["tool_name"] = json!(tool);
            let reply: Value = serde_json::from_str(&handle(&project, agent, event)).unwrap();
            assert_eq!(
                reply["hookSpecificOutput"]["permissionDecision"], "deny",
                "{agent}"
            );
            assert_eq!(
                reply["hookSpecificOutput"]["permissionDecisionReason"], SQL_REASON,
                "{agent}"
            );
        }
    }
    let gemini = handle(
        &project,
        "gemini",
        json!({"hook_event_name":"BeforeTool","cwd":project.path(),
               "tool_name":"run_shell_command","tool_input":{"command":command}}),
    );
    assert_eq!(
        serde_json::from_str::<Value>(&gemini).unwrap(),
        json!({"decision": "deny", "reason": SQL_REASON})
    );
    let opencode = handle(
        &project,
        "opencode",
        json!({"tool":"bash","cwd":project.path(),"command":command}),
    );
    assert_eq!(
        serde_json::from_str::<Value>(&opencode).unwrap(),
        json!({ "deny": SQL_REASON })
    );
    // The OpenCode plugin turns a deny into a thrown error that blocks the tool.
    let plugin = project.hook(&["print", "--agent", "opencode"]);
    assert!(plugin.contains("throw new Error(reply.deny)"), "{plugin}");
    // Other tools and events stay silent.
    let mut read_tool = claude_event(&project, command);
    read_tool["tool_name"] = json!("Read");
    assert_eq!(handle(&project, "claude", read_tool), "");
    let mut post = claude_event(&project, command);
    post["hook_event_name"] = json!("PostToolUse");
    assert_eq!(handle(&project, "claude", post), "");
}

fn claude_tool_event(project: &Project, tool: &str, input: Value) -> Value {
    json!({
        "hook_event_name": "PreToolUse",
        "cwd": project.path(),
        "tool_name": tool,
        "tool_input": input,
    })
}

#[test]
fn claude_redirects_only_supported_grep_searches() {
    let project = Project::new();
    for (tool, input) in [("Grep", json!({"pattern": "needle", "path": "src"}))] {
        let event = claude_tool_event(&project, tool, input);
        let reply: Value = serde_json::from_str(&handle(&project, "claude", event.clone()))
            .unwrap_or_else(|e| panic!("{tool}: {e}"));
        assert_eq!(
            reply,
            json!({"hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "deny",
                "permissionDecisionReason": format!(
                    "bykit: Use loaded bykit_find with {} or bykit_batch with cmd=\"find\" and those fields in requests. If neither is loaded, quote each argument in `bykit find --files -e PATTERN -- PATH`. (Set BYKIT_HOOK_STRICT=0 to bypass.)",
                    json!({"pattern": "needle", "files": true, "paths": ["src"]})
                ),
            }}),
            "{tool}"
        );
        // Strict mode on by default; any value but an off word keeps it on.
        assert!(
            !handle_env(&project, "claude", &event, &[("BYKIT_HOOK_STRICT", "1")]).is_empty(),
            "{tool}"
        );
        for env in [
            ("BYKIT_HOOK_STRICT", "0"),
            ("BYKIT_HOOK_STRICT", "off"),
            ("BYKIT_HOOK_STRICT", "false"),
            ("BYKIT_HOOK_STRICT", "no"),
            ("BYKIT_DISABLE_HOOK", "1"),
        ] {
            assert_eq!(
                handle_env(&project, "claude", &event, &[env]),
                "",
                "{tool} {env:?}"
            );
        }
        // Only on PreToolUse, and only for Claude Code.
        let mut post = event.clone();
        post["hook_event_name"] = json!("PostToolUse");
        assert_eq!(handle(&project, "claude", post), "", "{tool}");
        for agent in ["codex", "grok", "antigravity"] {
            assert_eq!(handle(&project, agent, event.clone()), "", "{agent} {tool}");
        }
    }
    for (tool, input) in [
        ("Glob", json!({"pattern": "**/*.rs"})),
        ("Grep", json!({"pattern": "needle", "glob": "*.rs"})),
        (
            "Grep",
            json!({"pattern": "needle", "output_mode": "content"}),
        ),
        ("Grep", json!({"pattern": "needle", "head_limit": 1})),
        ("Grep", json!({"pattern": "needle", "-i": true})),
        ("Grep", json!({"pattern": "needle", "multiline": true})),
        ("Grep", json!({"pattern": "(?<=prefix)needle"})),
        ("Grep", json!({})),
        ("Read", json!({"file_path": "src/main.rs"})),
        (
            "Edit",
            json!({"file_path": "a.rs", "old_string": "a", "new_string": "b"}),
        ),
        ("Write", json!({"file_path": "a.rs", "content": "x"})),
        ("MultiEdit", json!({"file_path": "a.rs", "edits": []})),
        ("NotebookEdit", json!({"notebook_path": "a.ipynb"})),
        ("WebFetch", json!({"url": "https://example.com"})),
        ("grep", json!({"pattern": "needle"})),
        ("glob", json!({"pattern": "*.rs"})),
    ] {
        let event = claude_tool_event(&project, tool, input);
        assert_eq!(handle(&project, "claude", event), "", "{tool}");
    }
}

#[test]
fn claude_powershell_rewrites_only_supported_single_commands() {
    let project = Project::new();
    project.write("sample file.txt", "one\ntwo\nthree\n");
    let run = |command: &str| {
        handle(
            &project,
            "claude",
            claude_tool_event(
                &project,
                "PowerShell",
                json!({"command": command, "timeout": 420_000}),
            ),
        )
    };
    for (command, expected) in [
        (
            r#"rg -n "SPACES|write_branches" src/diff.rs"#,
            r#"bykit find -n -e "SPACES|write_branches" -- src/diff.rs"#,
        ),
        (
            "cargo test -- --nocapture",
            "bykit run --timeout 420 -- cargo test -- --nocapture",
        ),
        (
            "Get-Content -LiteralPath './sample file.txt' -TotalCount 2",
            "bykit read --all --lines 1:2 -- './sample file.txt'",
        ),
    ] {
        let reply: Value = serde_json::from_str(&run(command))
            .unwrap_or_else(|error| panic!("{command}: {error}"));
        assert_eq!(
            unscoped(&reply["hookSpecificOutput"]["updatedInput"]),
            json!({"command": expected, "timeout": 420_000})
        );
    }
    for command in [
        "rg 'a|b' src | Select-Object -First 2",
        "rg 'a|b' src | head -n 2",
        "rg a|b src",
        "rg 'a|b' src; rg c",
        "rg 'a|b' src && rg c && rg d",
        "rg 'a|b' src > out",
        "cargo test; cargo test",
        "cargo test && cargo test",
        "cargo test | Select-Object -First 2",
        "cargo test\nWrite-Output done",
        "cargo test 2>&1",
        "cargo test -- \"$env:TEST_NAME\"",
        "cargo test -- `$env:TEST_NAME",
        "cargo test --% something",
        "& 'cargo' test",
        "'cargo' test",
        "Get-Content a.txt,b.txt -TotalCount 2",
        "cat 'sample file.txt'",
        "curl -s http://localhost:5173",
        "sqlite3 app.db 'select * from users'",
    ] {
        assert_eq!(run(command), "", "{command}");
    }
}

#[test]
fn claude_hook_upgrades_legacy_matchers_in_place_and_uninstalls_them() {
    const PATH: &str = ".claude/settings.local.json";
    let user = json!({"matcher": "Read", "hooks": [{"type": "command", "command": "user-hook"}]});
    let sibling = json!({"matcher": "Bash", "hooks": [{"type": "command", "command": "other"}]});
    for legacy in [
        vec!["Bash"],
        vec!["Bash|PowerShell"],
        vec!["Bash|PowerShell|Grep|Glob"],
        vec!["Bash", "Bash|PowerShell", "Bash|PowerShell|Grep|Glob"],
    ] {
        let project = Project::new();
        let mut list = vec![user.clone()];
        list.extend(legacy.iter().map(|m| bykit_group("claude", m)));
        list.push(sibling.clone());
        let settings = json!({"model": "keep-me", "hooks": {"PreToolUse": list}});
        project.write(PATH, &serde_json::to_string_pretty(&settings).unwrap());

        let out = project.hook(&["install", "--claude"]);
        assert!(out.contains("Installed"), "{legacy:?}: {out}");
        let parsed = project.json(PATH);
        assert_eq!(parsed["model"], "keep-me");
        assert_eq!(
            parsed["hooks"]["PreToolUse"],
            json!([user, bykit_group("claude", "Bash|PowerShell|Grep"), sibling]),
            "{legacy:?}: upgraded in place, no duplicate"
        );
        let installed = project.read(PATH);
        let again = project.hook(&["install", "--claude"]);
        assert!(again.contains("already installed"), "{again}");
        assert_eq!(project.read(PATH), installed);
        let status = project.hook(&["status", "--claude"]);
        assert!(status.contains("claude: installed"), "{status}");

        project.hook(&["uninstall", "--claude"]);
        assert_eq!(
            project.json(PATH),
            json!({"model": "keep-me", "hooks": {"PreToolUse": [user, sibling]}}),
            "{legacy:?}"
        );
    }
    // Uninstall also removes a legacy entry that was never upgraded.
    for legacy in ["Bash", "Bash|PowerShell", "Bash|PowerShell|Grep|Glob"] {
        let project = Project::new();
        let settings = json!({"hooks": {"PreToolUse": [user, bykit_group("claude", legacy)]}});
        project.write(PATH, &serde_json::to_string_pretty(&settings).unwrap());
        let out = project.hook(&["uninstall", "--claude"]);
        assert!(out.contains("Removed"), "{legacy}: {out}");
        assert_eq!(
            project.json(PATH),
            json!({"hooks": {"PreToolUse": [user]}}),
            "{legacy}"
        );
    }
}

#[test]
fn strict_mode_is_opt_outable() {
    let project = Project::new();
    for (command, _) in strict_cases() {
        let event = claude_event(&project, command);
        for env in [
            ("BYKIT_HOOK_STRICT", "0"),
            ("BYKIT_HOOK_STRICT", "off"),
            ("BYKIT_HOOK_STRICT", "false"),
            ("BYKIT_DISABLE_HOOK", "1"),
        ] {
            assert_eq!(
                handle_env(&project, "claude", &event, &[env]),
                "",
                "{env:?}: {command}"
            );
        }
        // Any other value keeps strict mode on.
        assert!(
            !handle_env(&project, "claude", &event, &[("BYKIT_HOOK_STRICT", "1")]).is_empty(),
            "{command}"
        );
    }
    // Safe rewrites still apply with strict mode off.
    let rewrite = handle_env(
        &project,
        "claude",
        &claude_event(&project, "npm test 2>&1 | grep FAIL"),
        &[("BYKIT_HOOK_STRICT", "0")],
    );
    let reply: Value = serde_json::from_str(&rewrite).unwrap();
    assert_eq!(
        reply["hookSpecificOutput"]["updatedInput"]["command"],
        "bykit run --grep FAIL -- npm test"
    );
}

#[test]
fn strict_mode_never_blocks_writes_builds_or_unknown_commands() {
    let project = Project::new();
    for command in [
        // Writes inside otherwise matching shapes.
        "for f in a.txt b.txt; do cat $f > out.txt; done",
        "for f in a.txt b.txt; do cat $f >> all.txt; done",
        "for f in a.txt b.txt; do cat $f | tee -a all.txt; done",
        "for f in a.txt b.txt; do cat $f; rm $f; done",
        "for f in a.txt b.txt; do cat $f; git add $f; done",
        "for f in *.rs; do sed -i 's/a/b/' $f; cat $f; done",
        "for f in a.txt b.txt; do mv $f $f.bak; cat $f.bak; done",
        "for f in a.txt; do cat $f; npm run build; done",
        "for f in a.txt; do echo $f; done",
        "for f in a.txt; do cat $f; done && cargo build",
        "for f in a.txt; do cat $f; done; git commit -m x",
        "sqlite3 app.db \"DELETE FROM users\"",
        "sqlite3 app.db \"INSERT INTO users VALUES (1)\"",
        "sqlite3 app.db \"UPDATE users SET a = 1\"",
        "sqlite3 app.db \"DROP TABLE users\"",
        "sqlite3 app.db \"CREATE TABLE t (a)\"",
        "sqlite3 app.db \"ALTER TABLE t ADD b\"",
        "sqlite3 app.db \"REPLACE INTO t VALUES (1)\"",
        "sqlite3 app.db \".import data.csv t\"",
        "sqlite3 app.db \".output out.txt\" \"SELECT 1\"",
        "sqlite3 app.db .dump > backup.sql",
        "sqlite3 app.db \".tables\" && npm run build",
        "sqlite3 app.db \".tables\"; cargo test",
        "sqlite3 --version",
        "python3 -c \"import csv; w = csv.writer(open('data.csv', 'w')); w.writerow([1])\"",
        "python3 -c \"import csv; f = open('data.csv', 'a'); f.write('x')\"",
        "python3 -c \"import csv; open('out.csv', 'x')\"",
        "python3 -c \"import json; rows=[json.loads(l) for l in open('e.jsonl')]; open('o.json','w').write(str(rows))\"",
        "python3 -c \"from pathlib import Path; import csv; Path('o.csv').write_text('a')\"",
        "python3 -c \"import pandas as pd; pd.read_csv('a.csv').to_csv('b.csv')\"",
        "python3 -c \"import sqlite3; c=sqlite3.connect('app.db'); c.execute('DELETE FROM t'); c.commit()\"",
        "python3 -c \"import sqlite3, os; os.remove('app.db')\"",
        "python3 -c \"import csv, subprocess; subprocess.run(['ls', 'a.csv'])\"",
        "python3 -c \"import csv; print(1)\" > out.txt",
        "python3 -c \"print(1)\"",
        "python3 -c \"import json; print(json.load(open('package.json')))\"",
        "python3 script.py data.csv",
        "python3 -m pytest tests",
        "python3 - <<'EOF'\nimport csv\nopen('o.csv', 'w').write('a')\nEOF",
        "python3 - <<'EOF'\nimport csv\nprint(list(csv.reader(open('a.csv'))))\nEOF\nnpm run build",
        "cat <<'EOF' > notes.txt\nsqlite3 app.db\nEOF",
        "awk -F, '{print $1 > \"out.txt\"}' data.csv",
        "awk -F, '{print $1}' data.csv > out.txt",
        "awk -F, '{system(\"rm \" $1)}' data.csv",
        "awk -F, '{print $1 | \"sort\"}' data.csv",
        "awk '{print $1}' notes.txt",
        "awk -F, '{print $1}' data.csv && npm install",
        "npm install",
        "cargo build",
        "git commit -m 'add data.csv'",
        "git checkout main",
        "mkdir out && cat a.csv",
        "cat data.csv",
    ] {
        let out = handle(&project, "claude", claude_event(&project, command));
        let decision = serde_json::from_str::<Value>(&out)
            .ok()
            .and_then(|reply| reply["hookSpecificOutput"].get("permissionDecision").cloned());
        assert_eq!(decision, None, "must not deny: {command}: {out}");
    }
}

#[test]
fn curl_get_rewrites_only_quiet_loopback_requests() {
    let project = Project::new();
    project.write("sub/keep.txt", "x\n");
    let run = |command: &str| {
        handle(
            &project,
            "claude",
            json!({
                "hook_event_name": "PreToolUse",
                "cwd": project.path(),
                "tool_name": "Bash",
                "tool_input": {"command": command}
            }),
        )
    };

    for (command, expected) in [
        (
            "curl http://localhost:3000/health",
            "bykit http http://localhost:3000/health",
        ),
        (
            "curl -s http://127.0.0.1:8080/api/items",
            "bykit http http://127.0.0.1:8080/api/items",
        ),
        (
            "curl -sS http://localhost:5173/",
            "bykit http http://localhost:5173/",
        ),
        (
            "curl -s 'http://localhost:3000/api?page=2&limit=5'",
            "bykit http 'http://localhost:3000/api?page=2&limit=5'",
        ),
        (
            "curl -s \"http://[::1]:3000/api?q=a\"",
            "bykit http \"http://[::1]:3000/api?q=a\"",
        ),
        (
            "cd sub && curl -s http://localhost:3000/health",
            "cd sub && bykit http http://localhost:3000/health",
        ),
    ] {
        let out = run(command);
        assert!(!out.is_empty(), "expected rewrite for: {command}");
        let reply: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            unscoped(&reply["hookSpecificOutput"]["updatedInput"]["command"]),
            expected,
            "{command}"
        );
    }

    for command in [
        // Hosts and schemes `bykit http` refuses
        "curl -f http://localhost:5173",
        "curl -L http://localhost:5173",
        "curl -fsS http://localhost:5173",
        "curl -sL http://localhost:5173",
        "curl -fsSL http://localhost:5173",
        "curl --fail http://localhost:5173",
        "curl --location http://localhost:5173",
        "curl --silent http://localhost:5173 --location",
        "curl -s 'http://localhost:3000/items/[1-3]'",
        "curl -s 'http://localhost:3000/{one,two}'",
        "curl -s https://localhost:3000/health",
        "curl -s https://example.com/",
        "curl -s http://example.com/",
        "curl -s http://10.0.0.5:8080/",
        "curl -s localhost:3000/health",
        "curl -s ftp://localhost/file",
        // No URL, two URLs, or expansions in the URL
        "curl -s",
        "curl",
        "curl -s http://localhost:3000/a http://localhost:3000/b",
        "curl -s \"http://localhost:$PORT/health\"",
        "curl -s 'http://localhost:3000/$x'",
        "curl -s http://localhost:`cat port`/",
        "curl -s 'http://localhost:3000/a b'",
        // Writing, sending or other flags
        "curl -X POST http://localhost:3000/api",
        "curl --request DELETE http://localhost:3000/api/1",
        "curl -XPOST http://localhost:3000/api",
        "curl -d a=1 http://localhost:3000/api",
        "curl --data a=1 http://localhost:3000/api",
        "curl --data-raw x http://localhost:3000/api",
        "curl --data-binary @f http://localhost:3000/api",
        "curl -F f=@a http://localhost:3000/upload",
        "curl --form f=@a http://localhost:3000/upload",
        "curl -H 'Accept: text/html' http://localhost:3000/",
        "curl --header 'X-A: 1' http://localhost:3000/",
        "curl -u a:b http://localhost:3000/",
        "curl --user a:b http://localhost:3000/",
        "curl -b c=1 http://localhost:3000/",
        "curl -c jar http://localhost:3000/",
        "curl -o out.html http://localhost:3000/",
        "curl --output out.html http://localhost:3000/",
        "curl -O http://localhost:3000/file.txt",
        "curl -T f http://localhost:3000/",
        "curl -I http://localhost:3000/",
        "curl --head http://localhost:3000/",
        "curl -i http://localhost:3000/",
        "curl --include http://localhost:3000/",
        "curl -v http://localhost:3000/",
        "curl -k http://localhost:3000/",
        "curl --insecure http://localhost:3000/",
        "curl -sv http://localhost:3000/",
        "curl -s -- http://localhost:3000/",
        "curl --silent=1 http://localhost:3000/",
        // Pipes, redirections and compound commands
        "curl -s http://localhost:3000/api | jq .",
        "curl -s http://localhost:3000/api | head -n 5",
        "curl -s http://localhost:3000/api > out.json",
        "curl -s http://localhost:3000/api >> out.json",
        "curl -s http://localhost:3000/api < in.txt",
        "curl -s http://localhost:3000/api 2>&1",
        "curl -s http://localhost:3000/a; curl -s http://localhost:3000/b",
        "curl -s http://localhost:3000/a && echo ok",
        "curl -s http://localhost:3000/a || echo down",
        "curl -s http://localhost:3000/a &",
        "cd sub && curl -s http://localhost:3000/a | jq .",
        "cd sub && curl -X POST http://localhost:3000/a",
        "\"curl\" -s http://localhost:3000/",
        "sudo curl -s http://localhost:3000/",
    ] {
        let out = run(command);
        assert!(
            !out.contains("bykit http"),
            "should not rewrite to bykit http: {command}: {out}"
        );
    }
}

#[test]
fn claude_hook_rewrites_common_safe_commands_and_leaves_compound_untouched() {
    let project = Project::new();
    project.write("note.txt", "line1\nline2\nline3\n");
    project.write("sub/mod.rs", "fn needle() {}\n");

    let run = |command: &str| {
        handle(
            &project,
            "claude",
            json!({
                "hook_event_name": "PreToolUse",
                "cwd": project.path(),
                "tool_name": "Bash",
                "tool_input": {"command": command}
            }),
        )
    };

    for (command, expected) in [
        (
            "cargo test --locked --no-fail-fast",
            "bykit run -- cargo test --locked --no-fail-fast",
        ),
        (
            "cargo test --test mcp -- --exact",
            "bykit run -- cargo test --test mcp -- --exact",
        ),
        (
            "cargo test -p bykit --lib",
            "bykit run -- cargo test -p bykit --lib",
        ),
        ("go test ./...", "bykit run -- go test ./..."),
        (
            "go test -v -run TestAuth ./pkg/...",
            "bykit run -- go test -v -run TestAuth ./pkg/...",
        ),
        ("jest src/a.test.ts", "bykit run -- jest src/a.test.ts"),
        ("node --test", "bykit run -- node --test"),
        (
            "node --test --test-name-pattern='adds up' sub/a.test.js",
            "bykit run -- node --test --test-name-pattern='adds up' sub/a.test.js",
        ),
        ("npm run test", "bykit run -- npm run test"),
        (
            "cargo clippy --workspace --all-targets --locked -- -D warnings",
            "bykit run -- cargo clippy --workspace --all-targets --locked -- -D warnings",
        ),
        ("rg -in needle sub", "bykit find -i -n -e needle -- sub"),
        ("rg -C3 needle sub", "bykit find -C 3 -e needle -- sub"),
        (
            "rg --glob='*.rs' needle sub",
            "bykit find --glob '*.rs' -e needle -- sub",
        ),
        (
            "sed -n '2p' note.txt",
            "bykit read --all --lines 2:2 -- note.txt",
        ),
    ] {
        let out = run(command);
        assert!(!out.is_empty(), "expected rewrite for: {command}");
        let reply: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            unscoped(&reply["hookSpecificOutput"]["updatedInput"]["command"]),
            expected,
            "{command}"
        );
    }

    // Never rewrite compound `;`, `for`, heredocs, multi `&&`, or risky/interactive flags.
    for command in [
        "cargo test --locked; echo done",
        "for f in *.rs; do cat $f; done",
        "cat <<'EOF'\nhello\nEOF",
        "cd sub && cargo test --locked && echo done",
        "cargo test --locked || echo failed",
        "cargo test --locked > out.log",
        "jest --watch",
        "jest --watchAll",
        "jest -u",
        "node --test --watch",
        "node --test --inspect-brk",
        "node --test --test-reporter=tap",
        "node --test --test-update-snapshots",
        "node sub/a.test.js",
        "go test ./... | jq .",
        "rm -rf sub",
    ] {
        let out = run(command);
        assert!(out.is_empty(), "must not rewrite: {command}: {out}");
    }
}

fn post_event(project: &Project, tool: &str, command: &str, response: Value) -> Value {
    json!({
        "hook_event_name": "PostToolUse",
        "cwd": project.path(),
        "tool_name": tool,
        "tool_input": {"command": command},
        "tool_response": response,
    })
}

#[test]
fn claude_post_tool_use_shortens_bash_powershell_and_grep_output() {
    let project = Project::new();
    let lines: String = (1..=30)
        .map(|n| format!("src/modules/billing/view.js:{n}:value\r\n"))
        .collect();
    let grouped: String = (1..=30).map(|n| format!("{n}:value\n")).collect();
    let grouped = format!("src/modules/billing/view.js\n{grouped}");
    let bash = json!({"stdout": lines, "stderr": "", "interrupted": false, "isImage": false,
        "noOutputExpected": false});
    let powershell =
        json!({"stdout": lines, "stderr": "w", "interrupted": false, "isImage": false});
    let grep = json!({"mode": "content", "numFiles": 0, "filenames": [], "content": lines,
        "numLines": 30, "totalLines": 30});
    for (tool, command, field, response) in [
        ("Bash", "cd x && grep -rn value src", "stdout", &bash),
        (
            "PowerShell",
            "Select-String value src\\*",
            "stdout",
            &powershell,
        ),
        ("Grep", "", "content", &grep),
    ] {
        let out = handle_env(
            &project,
            "claude",
            &post_event(&project, tool, command, response.clone()),
            &[],
        );
        let out: Value = serde_json::from_str(&out).unwrap();
        let mut expected = response.clone();
        expected[field] = grouped.clone().into();
        assert_eq!(
            out,
            json!({"hookSpecificOutput": {"hookEventName": "PostToolUse",
                "updatedToolOutput": expected}}),
            "{tool}"
        );
    }
    let event = post_event(&project, "Bash", "grep -rn value src", bash.clone());
    let off = [("BYKIT_DISABLE_HOOK", "1")];
    assert_eq!(handle_env(&project, "claude", &event, &off), "");
    // Only Claude Code has this event.
    assert_eq!(handle_env(&project, "codex", &event, &[]), "");
    for response in [
        json!("Exit code 1"),
        json!({"stdout": lines}),
        json!({"stdout": lines, "stderr": "", "interrupted": true, "isImage": false}),
        json!({"stdout": lines, "stderr": "", "interrupted": false, "isImage": true}),
        json!({"stdout": lines, "stderr": "", "interrupted": false, "isImage": false,
            "persistedOutputPath": "x"}),
        json!({"stdout": "short", "stderr": "", "interrupted": false, "isImage": false}),
    ] {
        let event = post_event(&project, "Bash", "grep -rn value src", response.clone());
        assert_eq!(
            handle_env(&project, "claude", &event, &[]),
            "",
            "{response}"
        );
    }
    let event = post_event(&project, "Read", "grep", bash);
    assert_eq!(handle_env(&project, "claude", &event, &[]), "");
}

/// Hosts may start the hook before they send the event. That wait is not the hook's time.
#[test]
fn waiting_for_the_event_does_not_count_as_hook_time() {
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    let mut hook = std::process::Command::new(env!("CARGO_BIN_EXE_bykit"))
        .args(["hook", "claude"])
        .current_dir(dir.path())
        .env_remove("BYKIT_STATS")
        .env("LOCALAPPDATA", dir.path())
        .env("XDG_STATE_HOME", dir.path())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = hook.stdin.take().unwrap();
    std::thread::sleep(std::time::Duration::from_secs(3));
    let event = json!({"hook_event_name": "PreToolUse", "tool_name": "Bash",
        "cwd": dir.path(), "tool_input": {"command": "grep -rn needle src"}});
    stdin.write_all(event.to_string().as_bytes()).unwrap();
    drop(stdin);
    assert!(hook.wait().unwrap().success());
    let log = std::fs::read_to_string(dir.path().join("bykit/stats.jsonl")).unwrap();
    let record: Value = serde_json::from_str(log.lines().next().unwrap()).unwrap();
    assert!(record["ms"].as_u64().unwrap() < 2_500, "{log}");
}

/// A reply without the flags that say which tool a `find` stands in for; the tests below
/// look at them.
fn unscoped(value: &Value) -> Value {
    match value {
        Value::String(text) => text
            .replace(" --as-grep", "")
            .replace(" --as-rg", "")
            .into(),
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| (key.clone(), unscoped(value)))
            .collect::<serde_json::Map<_, _>>()
            .into(),
        other => other.clone(),
    }
}

/// The command the hook turns `command` into, and what running it prints.
fn rewritten_run(project: &Project, command: &str, extra: &[&str]) -> (String, i32, String) {
    let out = handle(project, "claude", claude_event(project, command));
    let reply: Value = serde_json::from_str(&out).expect(command);
    let rewritten = reply["hookSpecificOutput"]["updatedInput"]["command"]
        .as_str()
        .unwrap()
        .to_owned();
    // No word of these commands holds a space.
    let bare = rewritten.replace('\'', "");
    let mut words: Vec<&str> = bare.split(' ').skip(1).collect();
    let at = words
        .iter()
        .position(|word| *word == "--")
        .unwrap_or(words.len());
    words.splice(at..at, extra.iter().copied());
    let output = project.bykit().args(words).output().unwrap();
    let text = [output.stdout, output.stderr].concat();
    let text = String::from_utf8_lossy(&text).replace('\\', "/");
    (rewritten, output.status.code().unwrap(), text)
}

#[test]
fn a_rewritten_grep_says_what_it_did_not_search() {
    let project = Project::new();
    project.write("src/a.txt", "needle\n");
    project.write("data.bin", "needle\0");
    // Nothing is skipped: no note, and `.git` without a match is not named.
    project.write(".git/config", "[core]\n");
    let (command, code, text) = rewritten_run(&project, "grep -rn needle .", &[]);
    assert!(command.starts_with("bykit find --as-grep "), "{command}");
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("src/a.txt"), "{text}");
    assert!(text.contains("Binary file data.bin matches"), "{text}");
    assert!(!text.contains("not searched"), "{text}");

    project.write(".gitignore", "/out/\n*.log\n");
    project.write("out/b.txt", "needle\n");
    project.write("x.log", "needle\n");
    project.write(".git/packed-refs", "needle\n");
    let (_, code, text) = rewritten_run(&project, "grep -rn needle .", &[]);
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains("out/b.txt"), "{text}");
    assert!(
        text.contains(
            "not searched, unlike grep: .git/, out/, x.log; add --no-ignore to include them"
        ),
        "{text}"
    );
    let (_, _, all) = rewritten_run(&project, "grep -rn needle .", &["--no-ignore"]);
    for found in ["out/b.txt", "x.log", ".git/packed-refs", "data.bin matches"] {
        assert!(all.contains(found), "{found}: {all}");
    }
    assert!(!all.contains("not searched"), "{all}");
    // A folder of which nothing was searched has one name.
    project.write("cache/.gitignore", "*\n");
    project.write("cache/a/b.txt", "needle\n");
    project.write("cache/c.txt", "needle\n");
    let (_, _, text) = rewritten_run(&project, "grep -rn needle .", &[]);
    assert!(text.contains(".git/, cache/, out/, x.log;"), "{text}");
    fs::remove_dir_all(project.path().join("cache")).unwrap();
    // Without pages, too.
    let (_, _, every) = rewritten_run(&project, "grep -rn needle .", &["--all"]);
    assert!(
        every.contains("not searched, unlike grep: .git/"),
        "{every}"
    );
    // A miss says so, too.
    let (_, code, text) = rewritten_run(&project, "grep -rl absent .", &[]);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("not searched, unlike grep: out/, x.log;"),
        "{text}"
    );
}

#[test]
fn a_rewritten_grep_treats_binary_files_as_grep_does() {
    let project = Project::new();
    project.write("a.bin", "needle\0\nneedle\n");
    project.write("b.txt", "needle\n");
    // Text for more than one read, a NUL byte and one more match.
    let line = "needle or not, this line is text\n";
    project.write(
        "c.log",
        &format!("needle\n{}\0\nneedle\n", "x\n".repeat(200_000)),
    );
    project.write("d.bin", &format!("{line}\0"));
    project.write("e.bin", "nothing\0");
    let (_, code, text) = rewritten_run(&project, "grep -rn needle .", &[]);
    assert_eq!(code, 0, "{text}");
    let found: Vec<&str> = text.lines().filter(|line| line.contains("a.bin")).collect();
    assert_eq!(found, ["Binary file a.bin matches"], "{text}");
    assert!(text.contains("b.txt\n1: needle\n"), "{text}");
    // The text before the NUL byte is shown, as grep does.
    assert!(
        text.contains("c.log\n1: needle\nBinary file c.log matches\n"),
        "{text}"
    );
    assert!(text.contains("Binary file d.bin matches"), "{text}");
    assert!(!text.contains("e.bin"), "{text}");
    // Lists and counts name them like any other file.
    let (_, _, text) = rewritten_run(&project, "grep -rl needle .", &[]);
    assert_eq!(text.lines().next(), Some("a.bin"), "{text}");
    assert!(
        text.contains("c.log\nd.bin\n") || text.contains("c.log\nd.bin"),
        "{text}"
    );
    assert!(!text.contains("Binary"), "{text}");
    let (_, _, text) = rewritten_run(&project, "grep -rc needle .", &[]);
    for count in ["a.bin: 2", "b.txt: 1", "c.log: 2", "d.bin: 1"] {
        assert!(text.contains(count), "{count}: {text}");
    }
    // In path order, so that `| head` keeps the first ones.
    let (_, _, text) = rewritten_run(&project, "grep -rn needle . | head -1", &[]);
    assert!(text.contains("Binary file a.bin matches"), "{text}");
    assert!(!text.contains("b.txt"), "{text}");
}

#[test]
fn a_rewritten_grep_counts_lines_that_end_at_a_nul() {
    let project = Project::new();
    // Small enough to be read at once, where the lines are counted without the searcher.
    project.write("a.bin", "a needle\0needle b");
    project.write("b.bin", "x\0needle\0\0needle\n");
    for (pattern, counts) in [
        ("needle", ["a.bin: 2", "b.bin: 2"]),
        // Only after a NUL byte does a line of these files start with it,
        ("^needle", ["a.bin: 1", "b.bin: 2"]),
        // and only before one does a line end with it.
        ("needle$", ["a.bin: 1", "b.bin: 2"]),
    ] {
        let args = ["find", "--as-grep", "-c", "-e", pattern, "--", "."];
        let output = project.bykit().args(args).output().unwrap();
        let text = String::from_utf8_lossy(&output.stdout);
        for count in counts {
            assert!(text.contains(count), "{pattern} {count}: {text}");
        }
    }
}

#[test]
fn a_rewritten_grep_matches_included_names_alone() {
    let project = Project::new();
    project.write(".hidden/plain.txt", "needle\n");
    project.write("sub/.dotted", "needle\n");
    let (_, _, text) = rewritten_run(&project, "grep -rn needle . --include='.*'", &[]);
    assert!(text.contains("sub/.dotted"), "{text}");
    assert!(!text.contains("plain.txt"), "{text}");
}

#[test]
fn a_rewritten_rg_searches_what_rg_searches() {
    let project = Project::new();
    project.write("src/a.txt", "needle\n");
    project.write(".env.example", "needle\n");
    project.write(".github/ci.yml", "needle\n");
    project.write("out/b.txt", "needle\n");
    project.write(".gitignore", "out/\n");
    for command in ["rg needle", "rg --files"] {
        let (rewritten, code, text) = rewritten_run(&project, command, &[]);
        assert!(rewritten.contains("--as-rg"), "{rewritten}");
        assert_eq!(code, 0, "{text}");
        assert!(text.contains("src/a.txt"), "{text}");
        for unread in [".env.example", "ci.yml", "out/"] {
            assert!(!text.contains(unread), "{unread}: {text}");
        }
    }
    // As in rg, a glob brings back a hidden file and an ignored one.
    let (_, _, text) = rewritten_run(&project, "rg -g .env.example needle", &[]);
    assert!(text.contains(".env.example"), "{text}");
    let (_, _, text) = rewritten_run(&project, "rg -g b.txt needle out", &[]);
    assert!(text.contains("out/b.txt"), "{text}");
    // So does an ignore file that names one with `!`.
    project.write(".gitignore", "out/\n!.env.example\n!.github/\n");
    let (_, _, text) = rewritten_run(&project, "rg needle", &[]);
    for found in [".env.example", ".github/ci.yml"] {
        assert!(text.contains(found), "{found}: {text}");
    }
    // A file that is named is searched whatever the glob says, and a binary one stays with rg.
    let (_, _, text) = rewritten_run(&project, "rg -g no.txt needle src/a.txt", &[]);
    assert!(text.contains("needle"), "{text}");
    project.write("data.bin", "needle\0");
    let event = claude_event(&project, "rg needle data.bin");
    assert_eq!(handle(&project, "claude", event), "");
    // Outside a Git repository rg does not read `.gitignore`.
    fs::remove_dir(project.path().join(".git")).unwrap();
    let (_, _, text) = rewritten_run(&project, "rg needle", &[]);
    assert!(text.contains("out/b.txt"), "{text}");
}
