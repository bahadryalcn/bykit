use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::{json, Value};
use std::{fs, path::Path};
use tempfile::{tempdir, TempDir};

#[test]
fn host_guidance_is_a_read_only_subset_of_installed_instructions() {
    let p = Project::new();
    let out = p
        .bykit()
        .env("BYKIT_READ_ONLY", "1")
        .args(["setup", "--print-instructions"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(!p.exists("AGENTS.md"));
    let guidance: Value = serde_json::from_slice(&out.stdout).unwrap();
    p.bykit()
        .args(["setup", "--agent", "codex"])
        .assert()
        .success();
    let installed = p.read("AGENTS.md");
    for (role, limit) in [("owner", 183), ("child", 148)] {
        let hint = guidance[role].as_str().unwrap();
        assert!(hint.len() <= limit);
        assert!(hint.contains("bykit find -c -e RE -e RE DIR"));
        assert!(hint.contains("bykit json F [K]"));
        assert!(hint.contains("bykit run -- CMD"));
        assert!(hint.contains("bykit log F.log\nbykit sql DB --discover or SQL"));
        assert!(hint.contains("\nbykit diff --tree\n"));
        // `inspect` is for a function name already known: it does not open the guidance.
        assert!(hint.contains("\nbykit inspect FN -d\n"));
        assert!(!hint.contains("Code 1st"));
        assert!(hint.lines().all(|line| installed.contains(line)));
    }
    let owner = guidance["owner"].as_str().unwrap();
    assert!(owner.starts_with(
        "Count: bykit find -c -e RE -e RE DIR -t EXT\nbykit read F 'D/*/F'\nbykit inspect FN -d\n"
    ));
    assert!(owner.contains("bykit sql DB --discover or SQL\nbykit diff --tree"));
    p.bykit()
        .args(["setup", "--print-instructions", "--uninstall"])
        .assert()
        .failure();
    assert_eq!(p.read("AGENTS.md"), installed);
}

#[test]
fn setup_init_and_doctor_agree_on_one_managed_instruction_block() {
    for init_first in [false, true] {
        let project = Project::new();
        project.write("AGENTS.md", "Owner rules\n");
        project.write("CLAUDE.md", "@AGENTS.md\n");
        if init_first {
            project.bykit().arg("init").assert().success();
        }
        project
            .bykit()
            .args(["setup", "--agent", "codex", "--agent", "claude"])
            .assert()
            .success();
        let text = project.read("AGENTS.md");
        assert!(text.starts_with("Owner rules\n"));
        assert_eq!(text.matches("bykit find -c -e RE -e RE DIR").count(), 1);
        assert_eq!(text.matches("<!-- bykit:start -->").count(), 1);
        project.bykit().arg("init").assert().success();
        assert_eq!(project.read("AGENTS.md"), text);
        assert_eq!(project.read("CLAUDE.md"), "@AGENTS.md\n");
        let doctor = project.bykit().args(["doctor", "--json"]).output().unwrap();
        assert!(doctor.status.success());
        let report: Value = serde_json::from_slice(&doctor.stdout).unwrap();
        for file in ["AGENTS.md", "CLAUDE.md"] {
            assert_eq!(
                report["instructions"][file],
                json!({"present":true, "current":true})
            );
        }
    }
}

struct Project {
    repo: TempDir,
    state: TempDir,
}

impl Project {
    fn new() -> Self {
        let repo = tempdir().unwrap();
        let state = tempdir().unwrap();
        fs::create_dir(repo.path().join(".git")).unwrap();
        Self { repo, state }
    }

    fn path(&self) -> &Path {
        self.repo.path()
    }

    fn state_path(&self) -> &Path {
        self.state.path()
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.path().join(rel)).unwrap()
    }

    fn json(&self, rel: &str) -> Value {
        serde_json::from_str(&self.read(rel)).unwrap()
    }

    fn exists(&self, rel: &str) -> bool {
        self.path().join(rel).exists()
    }

    fn bykit(&self) -> Command {
        let mut cmd = cargo_bin_cmd!("bykit");
        cmd.current_dir(self.path())
            .env_remove("BYKIT_SESSION")
            .env_remove("BYKIT_EVENTS")
            .env_remove("BYKIT_READ_ONLY")
            .env_remove("BYKIT_ALLOW_PROTECTED")
            .env_remove("BYKIT_NO_CACHE")
            .env("LOCALAPPDATA", self.state_path())
            .env("XDG_STATE_HOME", self.state_path())
            .env("APPDATA", self.state_path().join("config"))
            .env("XDG_CONFIG_HOME", self.state_path().join("config"))
            .env("HOME", self.state_path().join("home"))
            .env("USERPROFILE", self.state_path().join("home"))
            .env("BYKIT_STATS", "off");
        cmd
    }

    fn setup(&self, args: &[&str]) -> String {
        let out = self.bykit().arg("setup").args(args).output().unwrap();
        assert!(
            out.status.success(),
            "setup {args:?} failed: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }
}

#[test]
fn dry_run_writes_nothing_and_creates_no_backups() {
    let project = Project::new();
    project.write(".mcp.json", r#"{"mcpServers":{"other":{"command":"x"}}}"#);

    let out = project.setup(&[
        "--agent",
        "claude",
        "--agent",
        "codex",
        "--mcp",
        "--dry-run",
    ]);
    assert!(out.contains("would update .mcp.json"), "{out}");
    assert!(out.contains("would create .codex/config.toml"), "{out}");
    assert!(
        out.contains("would create .claude/settings.local.json"),
        "{out}"
    );
    assert!(!project.exists(".codex/config.toml"));
    assert!(!project.exists(".claude/settings.local.json"));
    assert!(!project.exists("bykit.json"));
    assert!(!project.state_path().join("bykit/backups").exists());
    assert_eq!(
        project.read(".mcp.json"),
        r#"{"mcpServers":{"other":{"command":"x"}}}"#
    );
}

#[test]
fn install_is_idempotent_and_backs_up_preexisting_files_outside_repo() {
    let project = Project::new();
    project.write(
        ".codex/config.toml",
        "# Keep my comment\nmodel = \"o3\"\n\n[mcp_servers.other]\ncommand = \"other\"\n",
    );

    let first = project.setup(&[
        "--agent", "claude", "--agent", "codex", "--agent", "cursor", "--agent", "opencode",
        "--mcp",
    ]);
    assert!(first.contains("backup: "), "expected backup line: {first}");
    assert!(first.contains("Review Bykit PreToolUse (Bash) in /hooks"));
    // No .bak files inside repo.
    assert!(!project.exists(".codex/config.toml.bak"));
    // Backup exists in state dir.
    let backup_line = first
        .lines()
        .find(|line| line.starts_with("backup: "))
        .unwrap();
    let backup_dir = Path::new(backup_line.strip_prefix("backup: ").unwrap());
    assert!(backup_dir.join(".codex/config.toml").is_file());

    // Verify files written.
    assert_eq!(
        project.json(".mcp.json")["mcpServers"]["bykit"],
        json!({"command": "bykit", "args": ["mcp"]})
    );
    assert_eq!(
        project.json(".cursor/mcp.json")["mcpServers"]["bykit"],
        json!({"command": "bykit", "args": ["mcp"]})
    );
    assert_eq!(
        project.json("opencode.json")["mcp"]["bykit"],
        json!({"type": "local", "command": ["bykit", "mcp"]})
    );
    assert!(project.exists(".opencode/plugins/bykit.js"));
    assert!(project.exists(".agents/skills/bykit/SKILL.md"));
    assert!(project.exists(".claude/skills/bykit/SKILL.md"));
    let codex_toml = project.read(".codex/config.toml");
    assert!(codex_toml.contains("# Keep my comment"));
    assert!(codex_toml.contains("[mcp_servers.other]"));
    assert!(codex_toml.contains("[mcp_servers.bykit]"));

    let mcp_before = project.read(".mcp.json");
    let codex_before = project.read(".codex/config.toml");

    // Second run is idempotent and makes no changes.
    let second = project.setup(&[
        "--agent", "claude", "--agent", "codex", "--agent", "cursor", "--agent", "opencode",
        "--mcp",
    ]);
    assert!(
        second.contains("Already configured; no changes"),
        "{second}"
    );
    assert!(!second.contains("backup: "), "{second}");
    assert_eq!(project.read(".mcp.json"), mcp_before);
    assert_eq!(project.read(".codex/config.toml"), codex_before);
}

#[test]
fn uninstall_removes_only_bykit_entries_and_preserves_foreign_keys() {
    let project = Project::new();
    project.write(
        ".mcp.json",
        &serde_json::to_string_pretty(&json!({
            "keep": true,
            "mcpServers": {
                "foreign": {"command": "foreign-mcp", "args": []}
            }
        }))
        .unwrap(),
    );
    project.write(
        ".codex/config.toml",
        "# Header comment\nmodel = \"o3\"\n\n[mcp_servers.foreign]\ncommand = \"foreign\"\n",
    );
    project.write(
        "opencode.json",
        &serde_json::to_string_pretty(&json!({
            "theme": "dark",
            "mcp": {
                "foreign": {"type": "local", "command": ["foreign"]}
            }
        }))
        .unwrap(),
    );

    project.setup(&[
        "--agent", "claude", "--agent", "codex", "--agent", "cursor", "--agent", "opencode",
        "--mcp",
    ]);

    project.setup(&[
        "--uninstall",
        "--agent",
        "claude",
        "--agent",
        "codex",
        "--agent",
        "cursor",
        "--agent",
        "opencode",
    ]);

    let claude_mcp = project.json(".mcp.json");
    assert_eq!(claude_mcp["keep"], true);
    assert!(claude_mcp["mcpServers"].get("bykit").is_none());
    assert_eq!(
        claude_mcp["mcpServers"]["foreign"]["command"],
        "foreign-mcp"
    );

    // Cursor had only bykit -> empty mcpServers container pruned.
    assert_eq!(project.json(".cursor/mcp.json"), json!({}));

    let opencode = project.json("opencode.json");
    assert_eq!(opencode["theme"], "dark");
    assert!(opencode["mcp"].get("bykit").is_none());
    assert_eq!(opencode["mcp"]["foreign"]["type"], "local");
    assert!(!project.exists(".opencode/plugins/bykit.js"));

    let codex_toml = project.read(".codex/config.toml");
    assert!(codex_toml.contains("# Header comment"));
    assert!(codex_toml.contains("model = \"o3\""));
    assert!(codex_toml.contains("[mcp_servers.foreign]"));
    assert!(!codex_toml.contains("bykit"));
}

#[test]
fn gemini_single_settings_file_holds_both_hook_and_mcp_atomically() {
    let project = Project::new();
    project.write(
        ".gemini/settings.json",
        &serde_json::to_string_pretty(&json!({
            "theme": "dark",
            "mcpServers": {
                "other": {"command": "other"}
            }
        }))
        .unwrap(),
    );

    project.setup(&["--agent", "gemini"]);

    let settings = project.json(".gemini/settings.json");
    assert_eq!(settings["theme"], "dark");
    assert_eq!(settings["mcpServers"]["other"]["command"], "other");
    assert_eq!(
        settings["mcpServers"]["bykit"],
        json!({"command": "bykit", "args": ["mcp"]})
    );
    assert_eq!(
        settings["hooks"]["BeforeTool"][0]["matcher"],
        "run_shell_command"
    );
    assert_eq!(
        settings["hooks"]["BeforeTool"][0]["hooks"][0]["command"],
        "bykit hook gemini"
    );

    // Idempotent second run.
    let again = project.setup(&["--agent", "gemini"]);
    assert!(again.contains("Already configured; no changes"), "{again}");

    // Uninstall removes both hook and MCP, preserving theme and other MCP server.
    project.setup(&["--uninstall", "--agent", "gemini"]);
    let after = project.json(".gemini/settings.json");
    assert_eq!(after["theme"], "dark");
    assert!(after.get("hooks").is_none());
    assert!(after["mcpServers"].get("bykit").is_none());
    assert_eq!(after["mcpServers"]["other"]["command"], "other");
}

#[test]
fn invalid_json_or_toml_aborts_atomically_without_writing_anything() {
    // Invalid JSON aborts all agents.
    let project = Project::new();
    project.write("opencode.json", "{ broken json");
    let out = project.bykit().args(["setup", "--all"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(!project.exists(".mcp.json"));
    assert!(!project.exists(".codex/config.toml"));
    assert!(!project.exists(".gemini/settings.json"));
    assert!(!project.exists(".cursor/mcp.json"));
    assert!(!project.exists("bykit.json"));
    assert_eq!(project.read("opencode.json"), "{ broken json");

    // Invalid TOML aborts all agents.
    let project2 = Project::new();
    project2.write(".codex/config.toml", "[broken toml");
    let out2 = project2
        .bykit()
        .args(["setup", "--agent", "claude", "--agent", "codex"])
        .output()
        .unwrap();
    assert_eq!(out2.status.code(), Some(2), "{out2:?}");
    assert!(!project2.exists(".mcp.json"));
    assert!(!project2.exists(".claude/settings.local.json"));
    assert!(!project2.exists("bykit.json"));
    assert_eq!(project2.read(".codex/config.toml"), "[broken toml");
}

#[test]
fn governance_protected_paths_and_read_only_are_enforced() {
    let project = Project::new();
    project.write(".bykit.toml", "[policy]\nprotected_paths = ['.gemini']\n");

    let out = project
        .bykit()
        .args(["setup", "--agent", "claude", "--agent", "gemini"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("protected path"),
        "{out:?}"
    );
    assert!(!project.exists(".mcp.json"));
    assert!(!project.exists(".claude/settings.local.json"));
    assert!(!project.exists(".gemini/settings.json"));

    // BYKIT_READ_ONLY=1 blocks mutating setup, but allows --dry-run and --print.
    let project2 = Project::new();
    let ro = project2
        .bykit()
        .env("BYKIT_READ_ONLY", "1")
        .args(["setup", "--agent", "claude"])
        .output()
        .unwrap();
    assert_eq!(ro.status.code(), Some(2), "{ro:?}");
    assert!(
        String::from_utf8_lossy(&ro.stderr).contains("read-only mode is active"),
        "{ro:?}"
    );
    assert!(!project2.exists(".mcp.json"));

    project2
        .bykit()
        .env("BYKIT_READ_ONLY", "1")
        .args(["setup", "--agent", "claude", "--dry-run"])
        .assert()
        .success();

    project2
        .bykit()
        .env("BYKIT_READ_ONLY", "1")
        .args(["setup", "--print", "--agent", "windsurf"])
        .assert()
        .success();
}

#[test]
fn print_emits_clean_snippet_without_touching_disk() {
    let dir = tempdir().unwrap();
    let state = tempdir().unwrap();
    // Deliberately no .git directory and invalid bykit.json to verify zero disk/config side effects.
    fs::write(dir.path().join("bykit.json"), "{").unwrap();

    let out = cargo_bin_cmd!("bykit")
        .current_dir(dir.path())
        .env("BYKIT_STATS", "off")
        .env("BYKIT_READ_ONLY", "1")
        .env("LOCALAPPDATA", state.path())
        .env("XDG_STATE_HOME", state.path())
        .args(["setup", "--print", "--agent", "windsurf", "--budget", "1"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(out.stderr.is_empty());
    let snippet: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        snippet,
        json!({"mcpServers": {"bykit": {"command": "bykit", "args": ["mcp"]}}})
    );
    // Only bykit.json exists in dir.
    let entries: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
    assert_eq!(entries.len(), 1);

    // Normal install for user-global windsurf skips MCP write with clear note pointing to --print.
    let project = Project::new();
    let note = project.setup(&["--agent", "windsurf", "--no-skill"]);
    assert!(note.contains("--print --agent windsurf"), "{note}");
}

#[test]
fn doctor_checks_local_mcp_and_ignores_untrusted_commands() {
    let project = Project::new();
    let binary = env!("CARGO_BIN_EXE_bykit");
    project.write(
        ".mcp.json",
        &json!({"mcpServers":{"bykit":{
            "command":binary, "args":["mcp","--batch-only","--cwd","."]
        }}})
        .to_string(),
    );
    project.write(
        ".codex/config.toml",
        "[mcp_servers.bykit]\ncommand = 'bykit'\nargs = ['mcp']\nenabled = false\n",
    );
    project.write(
        "opencode.json",
        r#"{"mcp":{"bykit":{"type":"local","command":["./not-here","mcp"]}}}"#,
    );
    project.write(
        ".gemini/settings.json",
        r#"{"mcpServers":{"bykit":{"command":"bykit","args":["run","secret-value"]}}}"#,
    );
    project.write(
        ".cursor/mcp.json",
        r#"{"mcpServers":{"bykit":{"command":"bykit","args":["mcp","--cwd","not-a-dir"]}}}"#,
    );
    project.write(".grok/config.toml", "[broken");
    let other = if cfg!(windows) {
        "./other.cmd"
    } else {
        "./other"
    };
    project.write(
        other,
        if cfg!(windows) {
            "@echo bad>invoked"
        } else {
            "#!/bin/sh\ntouch invoked\n"
        },
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            project.path().join(other),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }
    project.write(
        ".agents/mcp_config.json",
        &json!({"mcpServers":{"bykit":{
            "command":other, "args":["mcp"]
        }}})
        .to_string(),
    );
    let out = project.bykit().args(["doctor", "--json"]).output().unwrap();
    assert!(out.status.success());
    assert!(!project.exists("invoked"));
    assert!(!String::from_utf8_lossy(&out.stdout).contains("secret-value"));
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    for (agent, expected) in [
        ("claude", "local_handshake_ok"),
        ("codex", "disabled"),
        ("opencode", "binary_missing"),
        ("gemini", "invalid_args"),
        ("cursor", "invalid_cwd"),
        ("grok", "invalid_config"),
        ("antigravity", "unverified"),
    ] {
        assert_eq!(
            report["mcp"][agent]["health"], expected,
            "{agent}: {report}"
        );
    }
}

#[test]
fn doctor_reports_shared_disabled_duplicate_and_stale_hooks() {
    let project = Project::new();
    project.write(".claude/settings.local.json", r#"{"hooks":{"PreToolUse":[
        {"matcher":"Bash|PowerShell|Grep","hooks":[{"type":"command","command":"something else"},{"type":"command","command":"bykit hook claude","timeout":10}]}
    ],"PostToolUse":[
        {"matcher":"Bash|PowerShell|Grep","hooks":[{"type":"command","command":"bykit hook claude"}]}
    ]}}"#);
    project.write(".codex/hooks.json", r#"{"hooks":{"PreToolUse":[
        {"matcher":"Bash","hooks":[{"type":"command","command":"bykit hook codex"},{"type":"command","command":"bykit hook codex"}]}
    ]}}"#);
    project.write(
        ".grok/hooks/bykit.json",
        r#"{"hooks":{"PreToolUse":[
        {"matcher":"Other","hooks":[{"type":"command","command":"bykit hook grok"}]}
    ]}}"#,
    );
    let out = project
        .bykit()
        .env("BYKIT_DISABLE_HOOK", "1")
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["hooks"]["claude"]["installed"], true);
    assert_eq!(report["hooks"]["claude"]["health"], "disabled");
    assert_eq!(report["hooks"]["codex"]["health"], "duplicate");
    assert_eq!(report["hooks"]["grok"]["health"], "outdated");
    assert_eq!(report["hooks"]["gemini"]["health"], "missing");
    let out = project
        .bykit()
        .env_remove("BYKIT_DISABLE_HOOK")
        .env("PATH", "")
        .arg("doctor")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("project claude hook: binary_missing"));
}

#[test]
fn auto_detection_and_doctor_mcp_status() {
    let project = Project::new();
    // No markers -> exit 2 listing valid --agent choices.
    let no_markers = project.bykit().arg("setup").output().unwrap();
    assert_eq!(no_markers.status.code(), Some(2), "{no_markers:?}");
    let err = String::from_utf8_lossy(&no_markers.stderr);
    assert!(err.contains("--agent"), "{err}");
    assert!(err.contains("claude"), "{err}");

    // Create .claude marker -> auto-detects Claude.
    fs::create_dir(project.path().join(".claude")).unwrap();
    project.setup(&["--mcp"]);
    assert!(project.exists(".mcp.json"));
    assert!(project.exists(".claude/settings.local.json"));

    // Verify `bykit doctor` reports MCP status and BYKIT_NO_CACHE.
    let doc_json = project
        .bykit()
        .env("BYKIT_NO_CACHE", "1")
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    assert!(doc_json.status.success(), "{doc_json:?}");
    let report: Value = serde_json::from_slice(&doc_json.stdout).unwrap();
    assert_eq!(report["mcp"]["claude"]["configured"], true);
    assert_eq!(report["mcp"]["claude"]["path"], ".mcp.json");
    assert_eq!(report["mcp"]["codex"]["configured"], false);
    assert_eq!(report["no_cache"], true);

    let doc_text = project
        .bykit()
        .env("BYKIT_NO_CACHE", "1")
        .arg("doctor")
        .output()
        .unwrap();
    assert!(doc_text.status.success());
    let text = String::from_utf8_lossy(&doc_text.stdout);
    assert!(text.contains("hooks: claude"), "{text}");
    assert!(text.contains("mcp: claude (BYKIT_NO_CACHE)"), "{text}");

    // BYKIT_NO_CACHE=0 does not disable the cache, so doctor must not report no_cache.
    let doc_zero = project
        .bykit()
        .env("BYKIT_NO_CACHE", "0")
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    assert!(doc_zero.status.success());
    let report_zero: Value = serde_json::from_slice(&doc_zero.stdout).unwrap();
    assert!(report_zero.get("no_cache").is_none(), "{report_zero}");
}

#[test]
fn setup_preserves_customized_bykit_mcp_entries() {
    let project = Project::new();
    let custom_json = json!({
        "mcpServers": {
            "bykit": {"command": "/custom/bykit", "args": ["--budget", "8000", "mcp"]}
        }
    });
    project.write(
        ".mcp.json",
        &format!("{}\n", serde_json::to_string_pretty(&custom_json).unwrap()),
    );
    let custom_toml =
        "[mcp_servers.bykit]\ncommand = \"/custom/bykit\"\nargs = [\"--budget\", \"8000\", \"mcp\"]\n";
    project.write(".codex/config.toml", custom_toml);

    let out = project.setup(&[
        "--agent",
        "claude",
        "--agent",
        "codex",
        "--no-hooks",
        "--no-skill",
    ]);
    assert!(
        out.contains("kept existing mcpServers.bykit in .mcp.json"),
        "{out}"
    );
    assert!(
        out.contains("kept existing mcp_servers.bykit in .codex/config.toml"),
        "{out}"
    );

    let after_json: Value = serde_json::from_str(&project.read(".mcp.json")).unwrap();
    assert_eq!(after_json, custom_json);
    assert_eq!(project.read(".codex/config.toml"), custom_toml);
}

#[test]
fn claude_gets_an_mcp_entry_only_with_mcp() {
    const NOTE: &str = "Claude MCP is optional: --mcp";
    let entry = json!({"command": "bykit", "args": ["mcp"]});
    let args = ["--agent", "claude", "--agent", "cursor", "--no-skill"];

    let project = Project::new();
    let dry = project.setup(&[&args[..], &["--dry-run"]].concat());
    assert!(dry.contains(NOTE) && !dry.contains(".mcp.json"), "{dry}");
    let first = project.setup(&args);
    assert!(first.contains(NOTE), "{first}");
    assert!(!project.exists(".mcp.json"));
    assert_eq!(
        project.json(".cursor/mcp.json")["mcpServers"]["bykit"],
        entry
    );
    let again = project.setup(&args);
    assert!(again.contains("Already configured; no changes"), "{again}");
    assert!(again.contains(NOTE), "{again}");
    let dry = project.setup(&[&args[..], &["--dry-run"]].concat());
    assert!(
        dry.contains("Already configured; no changes (dry run)"),
        "{dry}"
    );
    let none = project.setup(&[&args[..], &["--no-mcp"]].concat());
    assert!(!none.contains(NOTE), "{none}");

    // A file with only other servers gets no entry.
    let other = r#"{"mcpServers":{"other":{"command":"x"}}}"#;
    project.write(".mcp.json", other);
    project.setup(&args);
    assert_eq!(project.read(".mcp.json"), other);

    let added = project.setup(&[&args[..], &["--mcp"]].concat());
    assert!(!added.contains(NOTE), "{added}");
    assert_eq!(project.json(".mcp.json")["mcpServers"]["bykit"], entry);

    // An entry that is there is kept, refreshed for a new binary and removed by uninstall.
    let kept = project.setup(&args);
    assert!(kept.contains("Already configured; no changes"), "{kept}");
    assert!(!kept.contains(NOTE), "{kept}");
    project.setup(&[&args[..], &["--binary", "/opt/bykit"]].concat());
    assert_eq!(
        project.json(".mcp.json")["mcpServers"]["bykit"]["command"],
        "/opt/bykit"
    );
    project.setup(&[&args[..], &["--uninstall"]].concat());
    assert!(project.json(".mcp.json")["mcpServers"]
        .get("bykit")
        .is_none());

    project
        .bykit()
        .args(["setup", "--agent", "claude", "--mcp", "--no-mcp"])
        .assert()
        .code(2);
}

#[test]
fn global_claude_gets_an_mcp_entry_only_with_mcp() {
    let env = GlobalEnv::new();
    env.mkdir_home(".claude");
    env.mkdir_home(".codex");
    let out = env.setup(&["--global"]);
    assert!(out.contains("Claude MCP is optional: --mcp"), "{out}");
    assert!(!env.exists_home(".claude.json"));
    assert!(env
        .read_home(".codex/config.toml")
        .contains("[mcp_servers.bykit]"));

    env.setup(&["--global", "--mcp"]);
    assert!(env.json_home(".claude.json")["mcpServers"]["bykit"].is_object());
    env.setup(&["--global", "--uninstall"]);
    assert!(env.json_home(".claude.json").get("mcpServers").is_none());
}

struct GlobalEnv {
    cwd: TempDir,
    home: TempDir,
    state: TempDir,
}

impl GlobalEnv {
    fn new() -> Self {
        Self {
            cwd: tempdir().unwrap(),
            home: tempdir().unwrap(),
            state: tempdir().unwrap(),
        }
    }

    fn cwd_path(&self) -> &Path {
        self.cwd.path()
    }

    fn home_path(&self) -> &Path {
        self.home.path()
    }

    fn state_path(&self) -> &Path {
        self.state.path()
    }

    fn mkdir_home(&self, rel: &str) {
        fs::create_dir_all(self.home_path().join(rel)).unwrap();
    }

    fn write_home(&self, rel: &str, text: &str) {
        let path = self.home_path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read_home(&self, rel: &str) -> String {
        fs::read_to_string(self.home_path().join(rel)).unwrap()
    }

    fn json_home(&self, rel: &str) -> Value {
        serde_json::from_str(&self.read_home(rel)).unwrap()
    }

    fn exists_home(&self, rel: &str) -> bool {
        self.home_path().join(rel).exists()
    }

    fn bykit(&self) -> Command {
        let mut cmd = cargo_bin_cmd!("bykit");
        cmd.current_dir(self.cwd_path())
            .env_remove("BYKIT_SESSION")
            .env_remove("BYKIT_EVENTS")
            .env_remove("BYKIT_READ_ONLY")
            .env_remove("BYKIT_ALLOW_PROTECTED")
            .env_remove("BYKIT_NO_CACHE")
            .env("LOCALAPPDATA", self.state_path())
            .env("XDG_STATE_HOME", self.state_path())
            .env("APPDATA", self.state_path().join("config"))
            .env("XDG_CONFIG_HOME", self.state_path().join("config"))
            .env("HOME", self.home_path())
            .env("USERPROFILE", self.home_path())
            .env("BYKIT_STATS", "off");
        cmd
    }

    fn setup(&self, args: &[&str]) -> String {
        let out = self.bykit().arg("setup").args(args).output().unwrap();
        assert!(
            out.status.success(),
            "setup {args:?} failed: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }
}

#[test]
fn global_auto_detects_installed_agents_outside_git_repo() {
    let env = GlobalEnv::new();
    // Empty home dir -> exit 2 listing valid --agent / --all choices.
    let empty = env.bykit().args(["setup", "--global"]).output().unwrap();
    assert_eq!(empty.status.code(), Some(2), "{empty:?}");
    let err = String::from_utf8_lossy(&empty.stderr);
    assert!(err.contains("--agent"), "{err}");
    assert!(err.contains("--all"), "{err}");

    // Seed installed markers for Claude (.claude.json file), Cursor, Windsurf, and Antigravity.
    env.write_home(".claude.json", r#"{"numStartups": 3}"#);
    env.mkdir_home(".cursor");
    env.mkdir_home(".codeium/windsurf");
    env.mkdir_home(".gemini/antigravity");

    let first = env.setup(&["--global", "--mcp"]);
    assert!(first.contains("~/.claude.json"), "{first}");
    assert!(first.contains("~/.claude/settings.json"), "{first}");
    assert!(first.contains("~/.cursor/mcp.json"), "{first}");
    assert!(
        first.contains("~/.codeium/windsurf/mcp_config.json"),
        "{first}"
    );
    assert!(
        first.contains("~/.gemini/antigravity/mcp_config.json"),
        "{first}"
    );
    assert!(first.contains("~/.antigravity/hooks.json"), "{first}");

    // Project working directory stays completely untouched (no bykit.json / skills).
    let cwd_entries: Vec<_> = fs::read_dir(env.cwd_path()).unwrap().collect();
    assert!(cwd_entries.is_empty(), "{cwd_entries:?}");

    // Detected providers configured; undetected providers untouched.
    assert_eq!(env.json_home(".claude.json")["numStartups"], 3);
    assert_eq!(
        env.json_home(".claude.json")["mcpServers"]["bykit"],
        json!({"command": "bykit", "args": ["mcp"]})
    );
    assert_eq!(
        env.json_home(".claude/settings.json")["hooks"]["PreToolUse"][0]["hooks"][0]["command"],
        "bykit hook claude"
    );
    assert_eq!(
        env.json_home(".claude/settings.json")["hooks"]["PreToolUse"][0]["matcher"],
        "Bash|PowerShell|Grep"
    );
    assert_eq!(
        env.json_home(".antigravity/hooks.json")["hooks"]["PreToolUse"][0]["matcher"],
        "Bash"
    );
    assert_eq!(
        env.json_home(".cursor/mcp.json")["mcpServers"]["bykit"],
        json!({"command": "bykit", "args": ["mcp"]})
    );
    assert_eq!(
        env.json_home(".codeium/windsurf/mcp_config.json")["mcpServers"]["bykit"],
        json!({"command": "bykit", "args": ["mcp"]})
    );
    assert_eq!(
        env.json_home(".gemini/antigravity/mcp_config.json")["mcpServers"]["bykit"],
        json!({"command": "bykit", "args": ["mcp"]})
    );
    assert_eq!(
        env.json_home(".antigravity/hooks.json")["hooks"]["PreToolUse"][0]["hooks"][0]["command"],
        "bykit hook antigravity"
    );
    assert!(!env.exists_home(".codex/config.toml"));
    assert!(!env.exists_home(".gemini/settings.json"));
    assert!(!env.exists_home(".config/opencode/opencode.json"));
    assert!(!env.exists_home(".grok/settings.json"));

    // Second run is idempotent with no changes and no backup.
    let second = env.setup(&["--global", "--mcp"]);
    assert!(
        second.contains("Already configured; no changes"),
        "{second}"
    );
    assert!(!second.contains("backup: "), "{second}");
}

#[test]
fn a_named_agent_wins_over_all() {
    let env = GlobalEnv::new();
    let out = env.setup(&["--global", "--agent", "claude", "--all", "--dry-run"]);
    assert!(out.contains("~/.claude/settings.json"), "{out}");
    for other in [".codex", ".gemini", ".cursor", ".hermes"] {
        assert!(!out.contains(other), "{out}");
    }
    let every = env.setup(&["--global", "--agent", "all", "--dry-run"]);
    assert!(every.contains(".hermes"), "{every}");
}

#[test]
fn global_dry_run_writes_nothing_and_creates_no_backups() {
    let env = GlobalEnv::new();
    env.write_home(".claude.json", r#"{"keep": true}"#);
    env.write_home(".codex/config.toml", "# note\nmodel = \"o3\"\n");

    let out = env.setup(&["--global", "--all", "--mcp", "--dry-run"]);
    assert!(out.contains("would update ~/.claude.json"), "{out}");
    assert!(
        out.contains("would create ~/.claude/settings.json"),
        "{out}"
    );
    assert!(out.contains("would update ~/.codex/config.toml"), "{out}");
    assert!(out.contains("would create ~/.codex/hooks.json"), "{out}");
    assert!(
        out.contains("would create ~/.gemini/settings.json"),
        "{out}"
    );
    assert!(out.contains("would create ~/.cursor/mcp.json"), "{out}");
    assert!(
        out.contains("would create ~/.config/opencode/opencode.json"),
        "{out}"
    );
    assert!(
        out.contains("would create ~/.config/opencode/plugins/bykit.js"),
        "{out}"
    );
    assert!(out.contains("would create ~/.grok/config.toml"), "{out}");
    assert!(out.contains("would create ~/.grok/AGENTS.md"), "{out}");
    assert!(
        out.contains("would create ~/.gemini/config/mcp_config.json"),
        "{out}"
    );
    assert!(
        out.contains("would create ~/.gemini/config/hooks.json"),
        "{out}"
    );
    assert!(
        out.contains("would create ~/.codeium/windsurf/mcp_config.json"),
        "{out}"
    );
    assert!(out.contains("would create ~/.hermes/config.yaml"), "{out}");
    assert!(out.contains("would create ~/.pi/agent/AGENTS.md"), "{out}");
    assert!(out.contains("would create ~/.omp/agent/AGENTS.md"), "{out}");

    assert_eq!(env.read_home(".claude.json"), r#"{"keep": true}"#);
    assert_eq!(
        env.read_home(".codex/config.toml"),
        "# note\nmodel = \"o3\"\n"
    );
    assert!(!env.exists_home(".claude/settings.json"));
    assert!(!env.exists_home(".gemini/settings.json"));
    assert!(!env.exists_home(".config/opencode/plugins/bykit.js"));
    assert!(!env.state_path().join("bykit/backups").exists());
}

#[test]
fn global_all_installs_idempotently_and_uninstalls_preserving_foreign_state_with_backups() {
    let env = GlobalEnv::new();
    env.write_home(
        ".claude.json",
        &serde_json::to_string_pretty(&json!({
            "numStartups": 7,
            "mcpServers": {
                "other": {"command": "other-mcp", "args": []}
            }
        }))
        .unwrap(),
    );
    env.write_home(
        ".claude/settings.json",
        &serde_json::to_string_pretty(&json!({
            "theme": "dark",
            "hooks": {
                "PreToolUse": [
                    {"matcher": "Read", "hooks": [{"type": "command", "command": "user-hook"}]}
                ],
                "OtherEvent": [
                    {"hooks": [{"type": "command", "command": "other-event"}]}
                ]
            }
        }))
        .unwrap(),
    );
    env.write_home(
        ".codex/config.toml",
        "# Top comment\nmodel = \"o3\"\n\n[mcp_servers.foreign]\ncommand = \"foreign\"\n",
    );
    env.write_home(
        ".codex/hooks.json",
        &serde_json::to_string_pretty(&json!({
            "keep": 1,
            "hooks": {
                "PreToolUse": [
                    {"matcher": "Bash", "hooks": [{"type": "command", "command": "codex-sibling"}]}
                ]
            }
        }))
        .unwrap(),
    );
    env.write_home(
        ".gemini/settings.json",
        &serde_json::to_string_pretty(&json!({
            "theme": "ocean",
            "mcpServers": {
                "other": {"command": "gemini-other"}
            },
            "hooks": {
                "BeforeTool": [
                    {"matcher": "other_tool", "hooks": [{"type": "command", "command": "gemini-hook"}]}
                ]
            }
        }))
        .unwrap(),
    );
    env.write_home(
        ".cursor/mcp.json",
        &serde_json::to_string_pretty(&json!({
            "mcpServers": {
                "foreign": {"command": "cursor-other"}
            }
        }))
        .unwrap(),
    );
    env.write_home(
        ".config/opencode/opencode.json",
        &serde_json::to_string_pretty(&json!({
            "theme": "nord",
            "mcp": {
                "foreign": {"type": "local", "command": ["foreign"]}
            }
        }))
        .unwrap(),
    );
    env.write_home(
        ".grok/config.toml",
        "# Grok top comment\n[ui]\ncompact_mode = false\n\n[mcp_servers.other]\ncommand = \"grok-other\"\n",
    );
    env.write_home(
        ".gemini/config/mcp_config.json",
        &serde_json::to_string_pretty(&json!({"custom": true})).unwrap(),
    );
    env.write_home(
        ".hermes/config.yaml",
        "# Hermes comment\nmodel: hermes-4\nmcp_servers:\n  other:\n    command: hermes-other\n    args:\n      - serve\n",
    );
    env.write_home(
        ".codeium/windsurf/mcp_config.json",
        &serde_json::to_string_pretty(&json!({
            "mcpServers": {
                "other": {"command": "ws-other"}
            }
        }))
        .unwrap(),
    );

    let first = env.setup(&["--global", "--all", "--mcp"]);
    let backup_line = first
        .lines()
        .find(|line| line.starts_with("backup: "))
        .expect("expected backup line");
    let backup_dir = Path::new(backup_line.strip_prefix("backup: ").unwrap());
    assert!(backup_dir.join(".claude.json").is_file());
    assert!(backup_dir.join(".claude/settings.json").is_file());
    assert!(backup_dir.join(".codex/config.toml").is_file());
    assert!(backup_dir.join(".gemini/settings.json").is_file());
    assert!(backup_dir.join(".grok/config.toml").is_file());
    assert!(backup_dir.join(".hermes/config.yaml").is_file());

    // Verify all 8 MCP configs and 6 hook configs.
    let std_mcp = json!({"command": "bykit", "args": ["mcp"]});
    assert_eq!(
        env.json_home(".claude.json")["mcpServers"]["bykit"],
        std_mcp
    );
    assert_eq!(env.json_home(".claude.json")["numStartups"], 7);
    assert_eq!(
        env.json_home(".claude.json")["mcpServers"]["other"]["command"],
        "other-mcp"
    );

    let claude_hooks = env.json_home(".claude/settings.json");
    assert_eq!(claude_hooks["theme"], "dark");
    assert_eq!(
        claude_hooks["hooks"]["PreToolUse"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        claude_hooks["hooks"]["PreToolUse"][1]["hooks"][0]["command"],
        "bykit hook claude"
    );
    assert_eq!(
        claude_hooks["hooks"]["OtherEvent"][0]["hooks"][0]["command"],
        "other-event"
    );

    let codex_toml = env.read_home(".codex/config.toml");
    assert!(codex_toml.contains("# Top comment"));
    assert!(codex_toml.contains("model = \"o3\""));
    assert!(codex_toml.contains("[mcp_servers.foreign]"));
    assert!(codex_toml.contains("[mcp_servers.bykit]"));

    let codex_hooks = env.json_home(".codex/hooks.json");
    assert_eq!(codex_hooks["keep"], 1);
    assert_eq!(
        codex_hooks["hooks"]["PreToolUse"].as_array().unwrap().len(),
        2
    );
    assert_eq!(
        codex_hooks["hooks"]["PreToolUse"][1]["hooks"][0]["command"],
        "bykit hook codex"
    );

    let gemini = env.json_home(".gemini/settings.json");
    assert_eq!(gemini["theme"], "ocean");
    assert_eq!(gemini["mcpServers"]["other"]["command"], "gemini-other");
    assert_eq!(gemini["mcpServers"]["bykit"], std_mcp);
    assert_eq!(gemini["hooks"]["BeforeTool"].as_array().unwrap().len(), 2);
    assert_eq!(
        gemini["hooks"]["BeforeTool"][1]["matcher"],
        "run_shell_command"
    );
    assert_eq!(
        gemini["hooks"]["BeforeTool"][1]["hooks"][0]["command"],
        "bykit hook gemini"
    );

    assert_eq!(
        env.json_home(".cursor/mcp.json")["mcpServers"]["bykit"],
        std_mcp
    );
    assert_eq!(
        env.json_home(".config/opencode/opencode.json")["mcp"]["bykit"],
        json!({"type": "local", "command": ["bykit", "mcp"]})
    );
    assert!(env
        .read_home(".config/opencode/plugins/bykit.js")
        .starts_with("// bykit hook plugin"));

    let grok_toml = env.read_home(".grok/config.toml");
    assert!(grok_toml.contains("# Grok top comment"), "{grok_toml}");
    assert!(grok_toml.contains("[mcp_servers.other]"), "{grok_toml}");
    assert!(grok_toml.contains("[mcp_servers.bykit]"), "{grok_toml}");
    assert!(grok_toml.contains("bykit hook grok"), "{grok_toml}");
    assert!(env
        .read_home(".grok/AGENTS.md")
        .contains("bykit inspect FN -d"));

    assert_eq!(
        env.json_home(".gemini/config/mcp_config.json")["mcpServers"]["bykit"],
        std_mcp
    );
    assert_eq!(
        env.json_home(".gemini/config/hooks.json")["bykit"]["PreToolUse"][0]["hooks"][0]["command"],
        "bykit hook antigravity"
    );
    assert_eq!(
        env.json_home(".codeium/windsurf/mcp_config.json")["mcpServers"]["bykit"],
        std_mcp
    );
    let hermes_yaml = env.read_home(".hermes/config.yaml");
    assert!(hermes_yaml.contains("# Hermes comment"), "{hermes_yaml}");
    assert!(hermes_yaml.contains("hermes-other"), "{hermes_yaml}");
    assert!(hermes_yaml.contains("bykit"), "{hermes_yaml}");
    assert!(env
        .read_home(".pi/agent/AGENTS.md")
        .contains("<!-- bykit:start -->"));
    assert!(env
        .read_home(".omp/agent/AGENTS.md")
        .contains("<!-- bykit:start -->"));

    // Nothing created in cwd.
    assert!(fs::read_dir(env.cwd_path()).unwrap().next().is_none());

    // Idempotent second run.
    let claude_before = env.read_home(".claude.json");
    let gemini_before = env.read_home(".gemini/settings.json");
    let codex_before = env.read_home(".codex/config.toml");
    let second = env.setup(&["--global", "--all", "--mcp"]);
    assert!(
        second.contains("Already configured; no changes"),
        "{second}"
    );
    assert!(!second.contains("backup: "), "{second}");
    assert_eq!(env.read_home(".claude.json"), claude_before);
    assert_eq!(env.read_home(".gemini/settings.json"), gemini_before);
    assert_eq!(env.read_home(".codex/config.toml"), codex_before);

    // Uninstall removes only Bykit entries, keeps all foreign state & settings files, and backs up.
    let uninstall = env.setup(&["--global", "--uninstall", "--all"]);
    assert!(
        uninstall.contains("backup: "),
        "expected backup on uninstall: {uninstall}"
    );

    let claude_after = env.json_home(".claude.json");
    assert_eq!(claude_after["numStartups"], 7);
    assert!(claude_after["mcpServers"].get("bykit").is_none());
    assert_eq!(claude_after["mcpServers"]["other"]["command"], "other-mcp");

    let claude_hooks_after = env.json_home(".claude/settings.json");
    assert_eq!(claude_hooks_after["theme"], "dark");
    assert_eq!(
        claude_hooks_after["hooks"]["PreToolUse"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        claude_hooks_after["hooks"]["PreToolUse"][0]["hooks"][0]["command"],
        "user-hook"
    );
    assert_eq!(
        claude_hooks_after["hooks"]["OtherEvent"][0]["hooks"][0]["command"],
        "other-event"
    );

    let codex_after = env.read_home(".codex/config.toml");
    assert!(codex_after.contains("# Top comment"));
    assert!(codex_after.contains("model = \"o3\""));
    assert!(codex_after.contains("[mcp_servers.foreign]"));
    assert!(!codex_after.contains("bykit"));

    let codex_hooks_after = env.json_home(".codex/hooks.json");
    assert_eq!(codex_hooks_after["keep"], 1);
    assert_eq!(
        codex_hooks_after["hooks"]["PreToolUse"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        codex_hooks_after["hooks"]["PreToolUse"][0]["hooks"][0]["command"],
        "codex-sibling"
    );

    let gemini_after = env.json_home(".gemini/settings.json");
    assert_eq!(gemini_after["theme"], "ocean");
    assert!(gemini_after["mcpServers"].get("bykit").is_none());
    assert_eq!(
        gemini_after["mcpServers"]["other"]["command"],
        "gemini-other"
    );
    assert_eq!(
        gemini_after["hooks"]["BeforeTool"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        gemini_after["hooks"]["BeforeTool"][0]["hooks"][0]["command"],
        "gemini-hook"
    );

    assert!(env.json_home(".cursor/mcp.json")["mcpServers"]
        .get("bykit")
        .is_none());
    assert_eq!(
        env.json_home(".cursor/mcp.json")["mcpServers"]["foreign"]["command"],
        "cursor-other"
    );

    let opencode_after = env.json_home(".config/opencode/opencode.json");
    assert_eq!(opencode_after["theme"], "nord");
    assert!(opencode_after["mcp"].get("bykit").is_none());
    assert_eq!(opencode_after["mcp"]["foreign"]["type"], "local");
    assert!(!env.exists_home(".config/opencode/plugins/bykit.js"));

    let grok_after = env.read_home(".grok/config.toml");
    assert!(grok_after.contains("# Grok top comment"), "{grok_after}");
    assert!(grok_after.contains("[mcp_servers.other]"), "{grok_after}");
    assert!(!grok_after.contains("bykit"), "{grok_after}");
    assert!(!env.exists_home(".grok/AGENTS.md"));

    let ag_mcp_after = env.json_home(".gemini/config/mcp_config.json");
    assert_eq!(ag_mcp_after["custom"], true);
    assert!(ag_mcp_after.get("mcpServers").is_none());
    // User's hooks.json is pruned to {}, never deleted.
    assert_eq!(env.json_home(".gemini/config/hooks.json"), json!({}));

    let ws_after = env.json_home(".codeium/windsurf/mcp_config.json");
    assert!(ws_after["mcpServers"].get("bykit").is_none());
    assert_eq!(ws_after["mcpServers"]["other"]["command"], "ws-other");

    let hermes_after = env.read_home(".hermes/config.yaml");
    assert!(hermes_after.contains("# Hermes comment"), "{hermes_after}");
    assert!(hermes_after.contains("hermes-other"), "{hermes_after}");
    assert!(!hermes_after.contains("bykit"), "{hermes_after}");
    assert!(!env.exists_home(".pi/agent/AGENTS.md"));
    assert!(!env.exists_home(".omp/agent/AGENTS.md"));

    // Second uninstall is a clean no-op.
    let uninstall_again = env.setup(&["--global", "--uninstall", "--all"]);
    assert!(
        uninstall_again.contains("Already configured; no changes"),
        "{uninstall_again}"
    );
}

#[test]
fn global_refuses_foreign_opencode_plugin_atomically() {
    let env = GlobalEnv::new();
    let foreign = "export const Custom = () => {};\n";
    env.write_home(".config/opencode/plugins/bykit.js", foreign);

    let out = env
        .bykit()
        .args([
            "setup", "--global", "--agent", "opencode", "--agent", "claude",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("not written by bykit"),
        "{out:?}"
    );
    assert_eq!(env.read_home(".config/opencode/plugins/bykit.js"), foreign);
    assert!(!env.exists_home(".claude.json"));

    // Uninstall also leaves the foreign plugin untouched.
    let uninstall = env.setup(&["--global", "--uninstall", "--agent", "opencode"]);
    assert!(
        uninstall.contains("Already configured; no changes"),
        "{uninstall}"
    );
    assert_eq!(env.read_home(".config/opencode/plugins/bykit.js"), foreign);
}

#[test]
fn global_custom_binary_configures_all_agents_and_uninstalls_cleanly() {
    let env = GlobalEnv::new();
    let custom_raw = r"C:\Users\Alice Smith\.bycoda-host\bin\bykit.exe";
    let custom_norm = "C:/Users/Alice Smith/.bycoda-host/bin/bykit.exe";

    // Seed a foreign compound command ending in `bykit hook claude` that uninstall must NOT remove.
    env.write_home(
        ".claude/settings.json",
        &serde_json::to_string_pretty(&json!({
            "hooks": {
                "PreToolUse": [
                    {"matcher": "Bash", "hooks": [{"type": "command", "command": "echo ok; /x/bykit hook claude"}]}
                ]
            }
        }))
        .unwrap(),
    );

    let first = env.setup(&["--global", "--all", "--mcp", "--binary", custom_raw]);
    assert!(first.contains("~/.claude.json"), "{first}");

    let std_mcp = json!({"command": custom_norm, "args": ["mcp"]});
    assert_eq!(
        env.json_home(".claude.json")["mcpServers"]["bykit"],
        std_mcp
    );
    assert_eq!(
        env.json_home(".claude/settings.json")["hooks"]["PreToolUse"][1]["hooks"][0]["command"],
        format!("\"{custom_norm}\" hook claude --self")
    );
    assert_eq!(
        env.json_home(".codex/hooks.json")["hooks"]["PreToolUse"][0]["hooks"][0]["command"],
        format!("\"{custom_norm}\" hook codex --self")
    );
    let codex_toml = env.read_home(".codex/config.toml");
    assert!(
        codex_toml.contains(&format!("command = \"{custom_norm}\"")),
        "{codex_toml}"
    );
    assert_eq!(
        env.json_home(".config/opencode/opencode.json")["mcp"]["bykit"],
        json!({"type": "local", "command": [custom_norm, "mcp"]})
    );
    let opencode_plugin = env.read_home(".config/opencode/plugins/bykit.js");
    assert!(
        opencode_plugin.contains(&format!(
            "spawnSync(\"{custom_norm}\", [\"hook\", \"opencode\", \"--self\"],"
        )),
        "{opencode_plugin}"
    );

    // Second run with the same --binary is idempotent.
    let second = env.setup(&["--global", "--all", "--mcp", "--binary", custom_raw]);
    assert!(
        second.contains("Already configured; no changes"),
        "{second}"
    );

    // Changing --binary updates existing standard bykit MCP and hook entries in place.
    let updated_bin = "C:/Users/Alice Smith/.bycoda-prod/bin/bykit.exe";
    let moved = env.setup(&["--global", "--all", "--mcp", "--binary", updated_bin]);
    assert!(moved.contains("~/.claude.json"), "{moved}");
    assert_eq!(
        env.json_home(".claude.json")["mcpServers"]["bykit"],
        json!({"command": updated_bin, "args": ["mcp"]})
    );
    assert_eq!(
        env.json_home(".claude/settings.json")["hooks"]["PreToolUse"][1]["hooks"][0]["command"],
        format!("\"{updated_bin}\" hook claude --self")
    );
    assert!(env
        .read_home(".codex/config.toml")
        .contains(&format!("command = \"{updated_bin}\"")));

    // Uninstall removes only Bykit entries and preserves the unrelated compound hook.
    let uninstall = env.setup(&["--global", "--uninstall", "--all"]);
    assert!(!uninstall.contains("Already configured"), "{uninstall}");
    assert!(env.json_home(".claude.json").get("mcpServers").is_none());
    let claude_hooks_after = env.json_home(".claude/settings.json");
    assert_eq!(
        claude_hooks_after["hooks"]["PreToolUse"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        claude_hooks_after["hooks"]["PreToolUse"][0]["hooks"][0]["command"],
        "echo ok; /x/bykit hook claude"
    );
    assert!(env.json_home(".codex/hooks.json").get("hooks").is_none());
    assert!(!env.read_home(".codex/config.toml").contains("bykit"));
    assert!(!env.exists_home(".config/opencode/plugins/bykit.js"));

    // Reject invalid --binary containing shell-unsafe quotes or control chars.
    let bad = env
        .bykit()
        .args([
            "setup",
            "--global",
            "--all",
            "--mcp",
            "--binary",
            "bad\"path",
        ])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2), "{bad:?}");
}

#[test]
fn global_auto_detect_skips_one_malformed_agent_and_configures_others() {
    let env = GlobalEnv::new();
    env.write_home(".claude.json", r#"{"numStartups": 1}"#);
    // Malformed JSONC comment in OpenCode config must not block Claude setup in auto-detect mode.
    env.write_home(
        ".config/opencode/opencode.json",
        "{\n  // comment\n  \"theme\": \"dark\"\n}\n",
    );

    let out = env.setup(&["--global", "--mcp"]);
    assert!(out.contains("~/.claude.json"), "{out}");
    assert!(out.contains("note: skipped opencode:"), "{out}");
    assert_eq!(
        env.json_home(".claude.json")["mcpServers"]["bykit"],
        json!({"command": "bykit", "args": ["mcp"]})
    );
}

#[test]
fn global_instructions_install_upgrade_preserve_foreign_and_uninstall() {
    let env = GlobalEnv::new();
    env.write_home(".claude.json", r#"{"numStartups": 1}"#);
    env.write_home(".codex/AGENTS.md", "# My Codex rules\n\nKeep me.\n");
    env.write_home(
        ".gemini/GEMINI.md",
        "<!-- bykit:start -->\nIf neither tool is loaded, use ToolSearch.\n<!-- bykit:end -->\n\n# Gemini tail\n",
    );
    env.write_home(".config/opencode/opencode.json", r#"{"theme": "nord"}"#);

    let first = env.setup(&["--global"]);
    assert!(first.contains("created ~/.claude/CLAUDE.md"), "{first}");
    assert!(first.contains("updated ~/.codex/AGENTS.md"), "{first}");
    assert!(first.contains("updated ~/.gemini/GEMINI.md"), "{first}");
    assert!(
        first.contains("created ~/.config/opencode/AGENTS.md"),
        "{first}"
    );

    let claude_md = env.read_home(".claude/CLAUDE.md");
    // This block can be included in every session. Bound the entire rendered
    // text, including both markers, without a tokenizer dependency.
    assert!(
        claude_md.is_ascii() && claude_md.len() <= 510,
        "{claude_md}"
    );
    assert!(claude_md.starts_with("<!-- bykit:start -->\n"));
    assert!(claude_md.ends_with("<!-- bykit:end -->\n"));
    assert!(!claude_md.contains("native"));
    let json = claude_md.find("bykit json F [K]").unwrap();
    let search = claude_md.find("bykit find NAME FILE").unwrap();
    assert!(claude_md.contains("bykit find -c -e RE -e RE DIR"));
    assert!(claude_md.contains("Skip tool search. Stop when done."));
    assert!(claude_md.contains("No key = all. / literal."));
    // Joining and the one-call lookup of a function come first.
    assert!(claude_md
        .contains("Stop when done.\nJoin steps. Function: bykit inspect FN -d; bykit read A B\n"));
    assert!(!claude_md.contains("Code 1st"));
    assert!(claude_md.len() <= 450, "len={}", claude_md.len());
    let files = claude_md.find("bykit read F 'D/*/F'").unwrap();
    let body = claude_md.find("bykit read F -s NAME").unwrap();
    assert!(files < json && json < search && search < body);
    assert!(claude_md.contains("Join steps. "));
    assert!(!claude_md.contains("bykit_batch"));
    assert!(claude_md.find("bykit sql DB --discover or SQL").unwrap() < files);
    assert!(claude_md.contains("bykit diff --tree"));
    assert!(claude_md.find("bykit log F.log").unwrap() < files);
    assert!(claude_md.contains("bykit replace OLD NEW PATH --apply"));
    assert!(!claude_md.contains("bykit_sql"));
    assert!(claude_md.contains("bykit run -- CMD"));
    assert!(claude_md.contains("--detach --name N"));
    assert!(!claude_md.contains("ToolSearch"));
    assert!(!claude_md.contains("mcp__"));
    assert_eq!(
        env.read_home(".codex/AGENTS.md"),
        format!("# My Codex rules\n\nKeep me.\n\n{claude_md}")
    );
    assert_eq!(
        env.read_home(".gemini/GEMINI.md"),
        format!("{claude_md}\n# Gemini tail\n")
    );

    // Second run is completely idempotent.
    let second = env.setup(&["--global"]);
    assert!(
        second.contains("Already configured; no changes"),
        "{second}"
    );

    // Uninstall removes empty files created by bykit and restores foreign-content files cleanly.
    let uninstall = env.setup(&["--global", "--uninstall"]);
    assert!(
        uninstall.contains("removed ~/.claude/CLAUDE.md"),
        "{uninstall}"
    );
    assert!(
        uninstall.contains("updated ~/.codex/AGENTS.md"),
        "{uninstall}"
    );
    assert!(
        uninstall.contains("updated ~/.gemini/GEMINI.md"),
        "{uninstall}"
    );
    assert!(
        uninstall.contains("removed ~/.config/opencode/AGENTS.md"),
        "{uninstall}"
    );

    assert!(!env.exists_home(".claude/CLAUDE.md"));
    assert!(!env.exists_home(".config/opencode/AGENTS.md"));
    assert_eq!(
        env.read_home(".codex/AGENTS.md"),
        "# My Codex rules\n\nKeep me.\n"
    );
    assert_eq!(env.read_home(".gemini/GEMINI.md"), "# Gemini tail\n");
}

#[test]
fn global_no_instructions_and_dangling_marker_handling() {
    let env = GlobalEnv::new();
    env.write_home(".claude.json", r#"{"numStartups": 1}"#);
    env.write_home(".codex/config.toml", "model = \"o3\"\n");

    let out = env.setup(&["--global", "--mcp", "--no-instructions"]);
    assert!(out.contains("~/.claude.json"), "{out}");
    assert!(!env.exists_home(".claude/CLAUDE.md"));
    assert!(!env.exists_home(".codex/AGENTS.md"));

    // A dangling start marker in one agent skips only that agent in global auto-detect mode.
    env.write_home(".codex/AGENTS.md", "# Rules\n<!-- bykit:start -->\n");
    let auto = env.setup(&["--global"]);
    assert!(auto.contains("created ~/.claude/CLAUDE.md"), "{auto}");
    assert!(auto.contains("note: skipped codex:"), "{auto}");
    assert_eq!(
        env.read_home(".codex/AGENTS.md"),
        "# Rules\n<!-- bykit:start -->\n"
    );
}

#[test]
fn project_only_setup_manages_marked_instructions_and_uninstalls_cleanly() {
    let project = Project::new();
    project.write("AGENTS.md", "# Repo Rules\n\nExisting team guidance.\n");

    let first = project.setup(&[
        "--agent", "claude", "--agent", "codex", "--agent", "gemini", "--agent", "opencode",
    ]);
    assert!(first.contains("created CLAUDE.md"), "{first}");
    assert!(first.contains("updated AGENTS.md"), "{first}");
    assert!(first.contains("created GEMINI.md"), "{first}");

    let agents_md = project.read("AGENTS.md");
    assert!(
        agents_md.starts_with("# Repo Rules\n\nExisting team guidance.\n\n<!-- bykit:start -->")
    );
    // Codex + OpenCode both target AGENTS.md; the block must appear exactly once.
    assert_eq!(agents_md.matches("<!-- bykit:start -->").count(), 1);
    assert!(project
        .read("CLAUDE.md")
        .contains("Join steps. Function: bykit inspect FN -d; bykit read A B"));
    assert!(project
        .read("GEMINI.md")
        .contains("Join steps. Function: bykit inspect FN -d; bykit read A B"));

    // Idempotent second run.
    let second = project.setup(&[
        "--agent", "claude", "--agent", "codex", "--agent", "gemini", "--agent", "opencode",
    ]);
    assert!(
        second.contains("Already configured; no changes"),
        "{second}"
    );

    // Project uninstall cleanly removes the marked block without touching team guidance.
    let uninstall = project.setup(&[
        "--uninstall",
        "--agent",
        "claude",
        "--agent",
        "codex",
        "--agent",
        "gemini",
        "--agent",
        "opencode",
    ]);
    assert!(uninstall.contains("removed CLAUDE.md"), "{uninstall}");
    assert!(uninstall.contains("updated AGENTS.md"), "{uninstall}");
    assert!(uninstall.contains("removed GEMINI.md"), "{uninstall}");
    assert!(!project.exists("CLAUDE.md"));
    assert!(!project.exists("GEMINI.md"));
    assert_eq!(
        project.read("AGENTS.md"),
        "# Repo Rules\n\nExisting team guidance.\n"
    );
}

#[test]
fn project_claude_md_importing_agents_md_is_not_duplicated() {
    let project = Project::new();
    project.write("AGENTS.md", "# Shared rules\n");
    project.write("CLAUDE.md", "@AGENTS.md\n");

    let out = project.setup(&["--agent", "claude", "--agent", "codex", "--no-skill"]);
    assert!(out.contains("updated AGENTS.md"), "{out}");
    assert!(!out.contains("CLAUDE.md"), "{out}");
    assert_eq!(project.read("CLAUDE.md"), "@AGENTS.md\n");
    assert!(project.read("AGENTS.md").contains("<!-- bykit:start -->"));
}

#[test]
fn project_no_instructions_leaves_markdown_untouched() {
    let project = Project::new();
    let out = project.setup(&[
        "--agent",
        "claude",
        "--mcp",
        "--no-instructions",
        "--no-skill",
    ]);
    assert!(out.contains(".mcp.json"), "{out}");
    assert!(!project.exists("CLAUDE.md"));
}

#[test]
fn antigravity_cli_global_migrates_only_owned_hooks_and_keeps_disabled_state() {
    let env = GlobalEnv::new();
    env.mkdir_home(".gemini/antigravity-cli");
    env.write_home(".antigravity/hooks.json", r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"bykit hook antigravity"},{"type":"command","command":"keep"}]}]}}"#);
    env.setup(&["--global"]);
    assert!(!env.exists_home(".gemini/settings.json"));
    let path = ".gemini/config/hooks.json";
    let mut hooks = env.json_home(path);
    assert_eq!(hooks["bykit"]["PreToolUse"][0]["matcher"], "run_command");
    assert_eq!(
        hooks["bykit"]["SessionStart"][0]["command"],
        "bykit hook antigravity"
    );
    assert_eq!(
        env.json_home(".antigravity/hooks.json")["hooks"]["PreToolUse"][0]["hooks"],
        json!([{"type":"command","command":"keep"}])
    );
    assert!(env
        .read_home(".gemini/GEMINI.md")
        .contains("Skip tool search. Stop when done."));
    hooks["bykit"]["enabled"] = json!(false);
    hooks["my-hook"] = json!({"enabled":false});
    env.write_home(path, &hooks.to_string());
    env.setup(&["--global"]);
    assert_eq!(env.json_home(path), hooks);
    env.setup(&["--global", "--binary", "/opt/Bykit CLI/bykit"]);
    let updated = env.json_home(path);
    assert_eq!(updated["bykit"]["enabled"], false);
    for command in [
        &updated["bykit"]["SessionStart"][0]["command"],
        &updated["bykit"]["PreToolUse"][0]["hooks"][0]["command"],
    ] {
        assert_eq!(command, "\"/opt/Bykit CLI/bykit\" hook antigravity --self");
    }
    env.setup(&["--global", "--uninstall"]);
    assert_eq!(env.json_home(path), json!({"my-hook":{"enabled":false}}));
}

#[test]
fn global_grok_and_antigravity_migrate_legacy_files_and_detect_hermes_pi_omp() {
    let env = GlobalEnv::new();
    // Stale Grok JSON file created by earlier bykit versions (only bykit entries -> should be removed).
    env.write_home(
        ".grok/settings.json",
        &serde_json::to_string_pretty(&json!({
            "hooks": {
                "PreToolUse": [
                    {"matcher": "Bash", "hooks": [{"type": "command", "command": "C:/old/bykit.exe hook grok --self"}]}
                ]
            },
            "mcpServers": {
                "bykit": {"command": "C:/old/bykit.exe", "args": ["mcp"]}
            }
        }))
        .unwrap(),
    );
    env.write_home(".grok/config.toml", "[ui]\nyolo = false\n");

    // Antigravity 2.0 (~/.gemini/config) + legacy ~/.gemini/antigravity/mcp_config.json with foreign + bykit.
    env.write_home(
        ".gemini/config/mcp_config.json",
        &serde_json::to_string_pretty(&json!({
            "mcpServers": {
                "rea": {"command": "node", "args": ["rea.mjs"]}
            }
        }))
        .unwrap(),
    );
    env.write_home(
        ".gemini/antigravity/mcp_config.json",
        &serde_json::to_string_pretty(&json!({
            "mcpServers": {
                "firebase": {"command": "firebase", "args": ["mcp"]},
                "bykit": {"command": "C:/old/bykit.exe", "args": ["mcp"]}
            }
        }))
        .unwrap(),
    );

    // Hermes, Pi, and OMP installed markers.
    env.write_home(".hermes/config.yaml", "# keep\nmodel: hermes\n");
    env.mkdir_home(".pi/agent");
    env.mkdir_home(".omp/agent");

    let custom_bin = "C:/bycoda/bin/bykit.exe";
    let out = env.setup(&["--global", "--binary", custom_bin]);
    assert!(out.contains("updated ~/.grok/config.toml"), "{out}");
    assert!(out.contains("removed ~/.grok/settings.json"), "{out}");
    assert!(out.contains("created ~/.grok/AGENTS.md"), "{out}");
    assert!(
        out.contains("updated ~/.gemini/config/mcp_config.json"),
        "{out}"
    );
    assert!(
        out.contains("updated ~/.gemini/antigravity/mcp_config.json"),
        "{out}"
    );
    assert!(out.contains("created ~/.gemini/GEMINI.md"), "{out}");
    assert!(out.contains("updated ~/.hermes/config.yaml"), "{out}");
    assert!(out.contains("created ~/.pi/agent/AGENTS.md"), "{out}");
    assert!(out.contains("created ~/.omp/agent/AGENTS.md"), "{out}");
    // Gemini CLI must NOT be falsely detected when ~/.gemini only holds antigravity/ and config/.
    assert!(!env.exists_home(".gemini/settings.json"));

    // Verify stale Grok JSON removed & real config.toml has MCP + TOML hook.
    assert!(!env.exists_home(".grok/settings.json"));
    let grok_toml = env.read_home(".grok/config.toml");
    assert!(grok_toml.contains("[mcp_servers.bykit]"), "{grok_toml}");
    assert!(grok_toml.contains(custom_bin), "{grok_toml}");
    assert!(
        grok_toml.contains(&format!("{custom_bin} hook grok --self")),
        "{grok_toml}"
    );

    // Verify Antigravity 2.0 got bykit and legacy file preserved foreign `firebase` while dropping `bykit`.
    assert_eq!(
        env.json_home(".gemini/config/mcp_config.json")["mcpServers"]["bykit"],
        json!({"command": custom_bin, "args": ["mcp"]})
    );
    assert_eq!(
        env.json_home(".gemini/config/mcp_config.json")["mcpServers"]["rea"]["command"],
        "node"
    );
    let legacy_ag = env.json_home(".gemini/antigravity/mcp_config.json");
    assert!(legacy_ag["mcpServers"].get("bykit").is_none());
    assert_eq!(legacy_ag["mcpServers"]["firebase"]["command"], "firebase");

    // Verify Hermes YAML preserved comment and updated binary cleanly on re-run.
    let hermes_yaml = env.read_home(".hermes/config.yaml");
    assert!(hermes_yaml.contains("# keep"), "{hermes_yaml}");
    assert!(hermes_yaml.contains(custom_bin), "{hermes_yaml}");

    // Second run is idempotent.
    let second = env.setup(&["--global", "--binary", custom_bin]);
    assert!(
        second.contains("Already configured; no changes"),
        "{second}"
    );

    // Changing --binary updates Hermes YAML and Grok TOML in place.
    let newer_bin = "C:/bycoda-v2/bin/bykit.exe";
    let moved = env.setup(&["--global", "--binary", newer_bin]);
    assert!(moved.contains("updated ~/.hermes/config.yaml"), "{moved}");
    assert!(moved.contains("updated ~/.grok/config.toml"), "{moved}");
    assert!(env.read_home(".hermes/config.yaml").contains(newer_bin));
    assert!(env.read_home(".grok/config.toml").contains(newer_bin));
}

#[test]
fn project_setup_supports_grok_antigravity_cursor_hermes_pi_omp() {
    let project = Project::new();
    let out = project.setup(&[
        "--agent",
        "grok",
        "--agent",
        "antigravity",
        "--agent",
        "cursor",
        "--agent",
        "hermes",
        "--agent",
        "pi",
        "--agent",
        "omp",
        "--no-skill",
    ]);
    assert!(out.contains("created .grok/config.toml"), "{out}");
    assert!(out.contains("created .agents/mcp_config.json"), "{out}");
    assert!(out.contains("created .cursor/mcp.json"), "{out}");
    assert!(out.contains("created AGENTS.md"), "{out}");
    assert!(out.contains("--print --agent hermes"), "{out}");
    assert!(!out.contains("--print --agent pi"), "{out}");
    assert!(!out.contains("--print --agent omp"), "{out}");

    assert!(project
        .read(".grok/config.toml")
        .contains("[mcp_servers.bykit]"));
    assert_eq!(
        project.json(".agents/mcp_config.json")["mcpServers"]["bykit"],
        json!({"command": "bykit", "args": ["mcp"]})
    );
    assert_eq!(
        project
            .read("AGENTS.md")
            .matches("<!-- bykit:start -->")
            .count(),
        1
    );
}

const CLAUDE_MATCHER: &str = "Bash|PowerShell|Grep";

#[test]
fn global_claude_hook_upgrades_legacy_matchers_without_duplicates_and_uninstalls() {
    let user = json!({"matcher": "Read", "hooks": [{"type": "command", "command": "user-hook"}]});
    for legacy in ["Bash", "Bash|PowerShell", "Bash|PowerShell|Grep|Glob"] {
        // A group that holds only Bykit's hook takes the new matcher in place.
        let env = GlobalEnv::new();
        env.write_home(".claude.json", "{}");
        env.write_home(
            ".claude/settings.json",
            &serde_json::to_string_pretty(&json!({
                "theme": "dark",
                "hooks": {"PreToolUse": [
                    user,
                    {"matcher": legacy, "hooks": [{"type": "command", "command": "bykit hook claude"}]}
                ]}
            }))
            .unwrap(),
        );
        env.setup(&["--global", "--agent", "claude"]);
        let settings = env.json_home(".claude/settings.json");
        assert_eq!(settings["theme"], "dark");
        assert_eq!(
            settings["hooks"]["PreToolUse"],
            json!([
                user,
                {"matcher": CLAUDE_MATCHER, "hooks": [{"type": "command", "command": "bykit hook claude"}]}
            ]),
            "{legacy}"
        );
        let before = env.read_home(".claude/settings.json");
        let again = env.setup(&["--global", "--agent", "claude"]);
        assert!(again.contains("Already configured; no changes"), "{again}");
        assert_eq!(env.read_home(".claude/settings.json"), before);

        env.setup(&["--global", "--uninstall", "--agent", "claude"]);
        assert_eq!(
            env.json_home(".claude/settings.json"),
            json!({"theme": "dark", "hooks": {"PreToolUse": [user]}}),
            "{legacy}"
        );

        // A legacy entry that was never upgraded still uninstalls cleanly.
        let env = GlobalEnv::new();
        env.write_home(
            ".claude/settings.json",
            &serde_json::to_string_pretty(&json!({"hooks": {"PreToolUse": [
                user,
                {"matcher": legacy, "hooks": [{"type": "command", "command": "bykit hook claude"}]}
            ]}}))
            .unwrap(),
        );
        env.setup(&["--global", "--uninstall", "--agent", "claude"]);
        assert_eq!(
            env.json_home(".claude/settings.json"),
            json!({"hooks": {"PreToolUse": [user]}}),
            "{legacy}"
        );
    }

    // A shared legacy group keeps its sibling under the old matcher; Bykit moves to a new group.
    // A second stale legacy copy is dropped so only one Bykit entry remains.
    let env = GlobalEnv::new();
    env.write_home(".claude.json", "{}");
    env.write_home(
        ".claude/settings.json",
        &serde_json::to_string_pretty(&json!({"hooks": {"PreToolUse": [
            {"matcher": "Bash", "hooks": [
                {"type": "command", "command": "user-guard"},
                {"type": "command", "command": "bykit hook claude"}
            ]},
            {"matcher": "Bash|PowerShell", "hooks": [{"type": "command", "command": "bykit hook claude"}]},
            {"matcher": "Bash|PowerShell|Grep|Glob", "hooks": [{"type": "command", "command": "bykit hook claude"}]},
            {"matcher": CLAUDE_MATCHER, "hooks": [{"type": "command", "command": "bykit hook claude"}]},
            {"matcher": CLAUDE_MATCHER, "hooks": [{"type": "command", "command": "bykit hook claude"}]}
        ]}}))
        .unwrap(),
    );
    env.setup(&["--global", "--agent", "claude"]);
    let list = env.json_home(".claude/settings.json")["hooks"]["PreToolUse"].clone();
    assert_eq!(
        list,
        json!([
            {"matcher": "Bash", "hooks": [{"type": "command", "command": "user-guard"}]},
            {"matcher": CLAUDE_MATCHER, "hooks": [{"type": "command", "command": "bykit hook claude"}]}
        ])
    );
    env.setup(&["--global", "--uninstall", "--agent", "claude"]);
    assert_eq!(
        env.json_home(".claude/settings.json"),
        json!({"hooks": {"PreToolUse": [
            {"matcher": "Bash", "hooks": [{"type": "command", "command": "user-guard"}]}
        ]}})
    );
}

#[test]
fn project_claude_hook_upgrades_legacy_matchers_without_duplicates_and_uninstalls() {
    const PATH: &str = ".claude/settings.local.json";
    let user = json!({"matcher": "Read", "hooks": [{"type": "command", "command": "user-hook"}]});
    for legacy in ["Bash", "Bash|PowerShell", "Bash|PowerShell|Grep|Glob"] {
        let project = Project::new();
        project.write(
            PATH,
            &serde_json::to_string_pretty(&json!({"hooks": {"PreToolUse": [
                user,
                {"matcher": legacy, "hooks": [{"type": "command", "command": "bykit hook claude"}]}
            ]}}))
            .unwrap(),
        );
        project.setup(&["--agent", "claude"]);
        assert_eq!(
            project.json(PATH)["hooks"]["PreToolUse"],
            json!([
                user,
                {"matcher": CLAUDE_MATCHER, "hooks": [{"type": "command", "command": "bykit hook claude"}]}
            ]),
            "{legacy}"
        );
        let again = project.setup(&["--agent", "claude"]);
        assert!(again.contains("Already configured; no changes"), "{again}");

        project.setup(&["--uninstall", "--agent", "claude"]);
        assert_eq!(
            project.json(PATH),
            json!({"hooks": {"PreToolUse": [user]}}),
            "{legacy}"
        );
    }
}

/// An install from before the `PostToolUse` entry gets it from a second setup, in a project and
/// in the home folder; foreign hooks stay, and uninstall removes both entries.
#[test]
fn claude_setup_adds_the_post_tool_use_entry_to_an_older_install() {
    let bykit = json!({"matcher": CLAUDE_MATCHER, "hooks": [{"type": "command", "command": "bykit hook claude"}]});
    let user = json!({"matcher": "Bash", "hooks": [{"type": "command", "command": "user-hook"}]});
    let older = json!({"hooks": {"PreToolUse": [user, bykit], "PostToolUse": [user]}});
    let newer = json!({"hooks": {"PreToolUse": [user, bykit], "PostToolUse": [user, bykit]}});
    let without = json!({"hooks": {"PreToolUse": [user], "PostToolUse": [user]}});
    let text = serde_json::to_string_pretty(&older).unwrap();

    let env = GlobalEnv::new();
    env.write_home(".claude.json", "{}");
    env.write_home(".claude/settings.json", &text);
    env.setup(&["--global", "--agent", "claude"]);
    assert_eq!(env.json_home(".claude/settings.json"), newer);
    let before = env.read_home(".claude/settings.json");
    env.setup(&["--global", "--agent", "claude"]);
    assert_eq!(env.read_home(".claude/settings.json"), before);
    env.setup(&["--global", "--agent", "claude", "--uninstall"]);
    assert_eq!(env.json_home(".claude/settings.json"), without);

    const PATH: &str = ".claude/settings.local.json";
    let project = Project::new();
    project.write(PATH, &text);
    let doctor = || {
        let out = project.bykit().args(["doctor", "--json"]).output().unwrap();
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        report["hooks"]["claude"].clone()
    };
    assert_eq!(doctor()["health"], "outdated");
    assert_eq!(doctor()["installed"], true);
    let setup = |extra: &[&str]| {
        project
            .bykit()
            .args([
                "setup",
                "--agent",
                "claude",
                "--no-instructions",
                "--no-skill",
            ])
            .args(extra)
            .assert()
            .success();
    };
    setup(&[]);
    assert_eq!(project.json(PATH), newer);
    assert_ne!(doctor()["health"], "outdated");
    let before = project.read(PATH);
    setup(&[]);
    assert_eq!(project.read(PATH), before);
    setup(&["--uninstall"]);
    assert_eq!(project.json(PATH), without);
}
