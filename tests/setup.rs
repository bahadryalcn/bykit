use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::{json, Value};
use std::{fs, path::Path};
use tempfile::{tempdir, TempDir};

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

    let out = project.setup(&["--agent", "claude", "--agent", "codex", "--dry-run"]);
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
    ]);
    assert!(first.contains("backup: "), "expected backup line: {first}");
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
    project.setup(&[]);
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
