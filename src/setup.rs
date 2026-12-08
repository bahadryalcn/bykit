//! One-step project-scope agent setup (`bykit setup`): MCP config, Bash hooks, and skills.
use crate::{
    config::{plan_init_into, project_root},
    data_toml, failed,
    files::{commit, display, Document},
    hook, input, stats, Result,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(clap::Args, Default)]
pub struct Args {
    /// Target agent; repeat it or use `all`
    #[arg(long = "agent", value_enum, value_name = "AGENT")]
    pub agents: Vec<Agent>,
    /// Configure every supported project-scope agent (populated from `--all`)
    #[arg(skip)]
    pub all: bool,
    /// Show planned file changes without writing anything
    #[arg(long)]
    pub dry_run: bool,
    /// Remove Bykit's MCP entries and hooks while preserving foreign keys
    #[arg(long)]
    pub uninstall: bool,
    /// Print the MCP config snippet for one --agent without modifying files
    #[arg(long)]
    pub print: bool,
    /// Skip installing or removing Bash hooks
    #[arg(long)]
    pub no_hooks: bool,
    /// Skip installing or removing MCP server configuration
    #[arg(long)]
    pub no_mcp: bool,
    /// Skip starter bykit.json, AGENTS.md/CLAUDE.md guidance, and SKILL.md
    #[arg(long)]
    pub no_skill: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, clap::ValueEnum)]
pub enum Agent {
    Claude,
    Codex,
    Gemini,
    Cursor,
    Opencode,
    Grok,
    Antigravity,
    Windsurf,
    /// Every supported agent
    All,
}

const CONCRETE_AGENTS: [Agent; 8] = [
    Agent::Claude,
    Agent::Codex,
    Agent::Gemini,
    Agent::Cursor,
    Agent::Opencode,
    Agent::Grok,
    Agent::Antigravity,
    Agent::Windsurf,
];

#[derive(Clone, Copy)]
enum McpFormat {
    /// `mcpServers.bykit = {"command": "bykit", "args": ["mcp"]}`
    StandardJson,
    /// `mcp.bykit = {"type": "local", "command": ["bykit", "mcp"]}`
    OpencodeJson,
    /// `[mcp_servers.bykit]` with `command = "bykit"`, `args = ["mcp"]`
    CodexToml,
}

#[derive(Clone, Copy)]
struct McpTarget {
    path: &'static str,
    format: McpFormat,
}

impl Agent {
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Gemini => "gemini",
            Self::Cursor => "cursor",
            Self::Opencode => "opencode",
            Self::Grok => "grok",
            Self::Antigravity => "antigravity",
            Self::Windsurf => "windsurf",
            Self::All => "all",
        }
    }

    pub fn hook_agent(self) -> Option<hook::Agent> {
        match self {
            Self::Claude => Some(hook::Agent::Claude),
            Self::Codex => Some(hook::Agent::Codex),
            Self::Gemini => Some(hook::Agent::Gemini),
            Self::Opencode => Some(hook::Agent::Opencode),
            Self::Grok => Some(hook::Agent::Grok),
            Self::Antigravity => Some(hook::Agent::Antigravity),
            Self::Cursor | Self::Windsurf | Self::All => None,
        }
    }

    fn mcp_target(self) -> Option<McpTarget> {
        match self {
            Self::Claude => Some(McpTarget {
                path: ".mcp.json",
                format: McpFormat::StandardJson,
            }),
            Self::Codex => Some(McpTarget {
                path: ".codex/config.toml",
                format: McpFormat::CodexToml,
            }),
            Self::Gemini => Some(McpTarget {
                path: ".gemini/settings.json",
                format: McpFormat::StandardJson,
            }),
            Self::Cursor => Some(McpTarget {
                path: ".cursor/mcp.json",
                format: McpFormat::StandardJson,
            }),
            Self::Opencode => Some(McpTarget {
                path: "opencode.json",
                format: McpFormat::OpencodeJson,
            }),
            Self::Grok | Self::Antigravity | Self::Windsurf | Self::All => None,
        }
    }

    fn snippet_format(self) -> McpFormat {
        match self {
            Self::Codex => McpFormat::CodexToml,
            Self::Opencode => McpFormat::OpencodeJson,
            _ => McpFormat::StandardJson,
        }
    }
}

/// Prints a clean, ready-to-paste MCP configuration snippet for one agent without touching disk.
pub fn print(args: &Args) -> Result<String> {
    if args.uninstall {
        return Err(input("setup --print cannot be combined with --uninstall"));
    }
    if args.all || args.agents.len() != 1 || args.agents[0] == Agent::All {
        return Err(input(
            "setup --print requires one --agent (claude, codex, gemini, cursor, opencode, grok, antigravity, windsurf)",
        ));
    }
    let agent = args.agents[0];
    match agent.snippet_format() {
        McpFormat::StandardJson => Ok(serde_json::to_string_pretty(&json!({
            "mcpServers": {
                "bykit": {
                    "command": "bykit",
                    "args": ["mcp"]
                }
            }
        }))?),
        McpFormat::OpencodeJson => Ok(serde_json::to_string_pretty(&json!({
            "mcp": {
                "bykit": {
                    "type": "local",
                    "command": ["bykit", "mcp"]
                }
            }
        }))?),
        McpFormat::CodexToml => {
            Ok("[mcp_servers.bykit]\ncommand = \"bykit\"\nargs = [\"mcp\"]".into())
        }
    }
}

fn detect_agents(root: &Path) -> Vec<Agent> {
    let mut found = Vec::new();
    if root.join(".claude").is_dir() || root.join("CLAUDE.md").is_file() {
        found.push(Agent::Claude);
    }
    if root.join(".codex").is_dir() {
        found.push(Agent::Codex);
    }
    if root.join(".gemini").is_dir() {
        found.push(Agent::Gemini);
    }
    if root.join(".cursor").is_dir() {
        found.push(Agent::Cursor);
    }
    if root.join(".opencode").is_dir() || root.join("opencode.json").is_file() {
        found.push(Agent::Opencode);
    }
    if root.join(".grok").is_dir() {
        found.push(Agent::Grok);
    }
    if root.join(".antigravity").is_dir() {
        found.push(Agent::Antigravity);
    }
    found
}

fn resolve_agents(root: &Path, args: &Args) -> Result<Vec<Agent>> {
    if args.all || args.agents.contains(&Agent::All) {
        return Ok(CONCRETE_AGENTS.to_vec());
    }
    if !args.agents.is_empty() {
        let mut chosen = args.agents.clone();
        chosen.sort();
        chosen.dedup();
        return Ok(chosen);
    }
    let detected = detect_agents(root);
    if detected.is_empty() {
        return Err(input(
            "no agent project markers detected; pass --agent <AGENT> \
             (claude, codex, gemini, cursor, opencode, grok, antigravity, windsurf) or --all",
        ));
    }
    Ok(detected)
}

pub fn run(args: &Args, invocation: &mut crate::governance::Invocation) -> Result<String> {
    if args.print {
        return print(args);
    }
    let root = project_root("setup")?.canonicalize()?;
    let agents = resolve_agents(&root, args)?;
    let install = !args.uninstall;

    // Pre-check candidate hook & MCP paths against governance before reading/modifying anything.
    let mut candidate_paths: BTreeSet<PathBuf> = BTreeSet::new();
    for &agent in &agents {
        if !args.no_hooks {
            if let Some(ha) = agent.hook_agent() {
                candidate_paths.insert(hook::path_for(&root, ha));
            }
        }
        if !args.no_mcp {
            if let Some(target) = agent.mcp_target() {
                candidate_paths.insert(root.join(target.path));
            }
        }
    }
    if !args.dry_run {
        invocation.check_paths(candidate_paths.iter().map(PathBuf::as_path))?;
    } else {
        for path in &candidate_paths {
            invocation.observe(path);
        }
    }

    // Unified atomic planning pass: nothing is written until every target validates cleanly.
    let mut writes: BTreeMap<PathBuf, Document> = BTreeMap::new();
    let mut removals: Vec<PathBuf> = Vec::new();
    let mut create_dirs: Vec<PathBuf> = Vec::new();
    let mut notes: Vec<String> = Vec::new();

    if !args.no_hooks {
        for &agent in &agents {
            if let Some(ha) = agent.hook_agent() {
                hook::plan_into(&root, ha, install, &mut writes, &mut removals)?;
            }
        }
    }

    if !args.no_mcp {
        for &agent in &agents {
            if let Some(target) = agent.mcp_target() {
                plan_mcp(&root, target, install, &mut writes, &mut notes)?;
            } else if install {
                notes.push(format!(
                    "note: {} MCP config is user-global; skipped project write (run `bykit setup --print --agent {}`)",
                    agent.name(),
                    agent.name()
                ));
            }
        }
    }

    if install && !args.no_skill {
        let include_claude = agents.contains(&Agent::Claude);
        plan_init_into(&root, true, include_claude, &mut writes, &mut create_dirs)?;
    }

    // Deduplicate removals.
    removals.sort();
    removals.dedup();

    // Check every planned write/removal (including init/skill paths) against governance.
    if !args.dry_run {
        invocation.check_paths(writes.keys().chain(removals.iter()).map(PathBuf::as_path))?;
    } else {
        for path in writes.keys().chain(removals.iter()) {
            invocation.observe(path);
        }
    }

    let mut lines = Vec::new();

    if args.dry_run {
        for path in writes.keys() {
            let verb = if path.exists() {
                "would update"
            } else {
                "would create"
            };
            lines.push(format!("{verb} {}", rel_display(&root, path)));
        }
        for path in &removals {
            lines.push(format!("would remove {}", rel_display(&root, path)));
        }
        lines.extend(notes);
        if lines.is_empty() {
            return Ok("Already configured; no changes (dry run)".into());
        }
        return Ok(lines.join("\n"));
    }

    // Back up any pre-existing files to bykit's state dir before mutating them.
    let existing_targets: Vec<&PathBuf> = writes
        .keys()
        .chain(removals.iter())
        .filter(|path| path.is_file())
        .collect();
    if !existing_targets.is_empty() {
        let backup_dir = create_backup(&root, &existing_targets)?;
        let shown = display(&backup_dir);
        lines.push(format!(
            "backup: {}",
            shown.strip_prefix("//?/").unwrap_or(&shown)
        ));
    }

    let verbs: Vec<&str> = writes
        .keys()
        .map(|path| if path.exists() { "updated" } else { "created" })
        .collect();

    for dir in create_dirs {
        fs::create_dir_all(dir)?;
    }
    for path in writes.keys() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
    }

    if !writes.is_empty() {
        commit(&writes)?;
    }
    for path in &removals {
        fs::remove_file(path)?;
    }

    for (path, verb) in writes.keys().zip(verbs) {
        lines.push(format!("{verb} {}", rel_display(&root, path)));
    }
    for path in &removals {
        lines.push(format!("removed {}", rel_display(&root, path)));
    }
    lines.extend(notes);

    if lines.is_empty() {
        Ok("Already configured; no changes".into())
    } else {
        Ok(lines.join("\n"))
    }
}

fn rel_display(root: &Path, path: &Path) -> String {
    if let Ok(rel) = path.strip_prefix(root) {
        return rel
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
    }
    let shown = display(path);
    shown.strip_prefix("//?/").unwrap_or(&shown).to_owned()
}

fn guard_regular_in_repo(root: &Path, path: &Path) -> Result<()> {
    let outside = || input("setup target must be a regular file inside the repository");
    if fs::symlink_metadata(path).is_ok_and(|meta| !meta.is_file()) {
        return Err(outside());
    }
    let existing = path
        .ancestors()
        .skip(1)
        .find(|dir| dir.exists())
        .ok_or_else(outside)?;
    if !existing.canonicalize()?.starts_with(root) {
        return Err(outside());
    }
    Ok(())
}

fn plan_mcp(
    root: &Path,
    target: McpTarget,
    install: bool,
    writes: &mut BTreeMap<PathBuf, Document>,
    notes: &mut Vec<String>,
) -> Result<bool> {
    let path = root.join(target.path);
    if !install && !writes.contains_key(&path) && !path.exists() {
        return Ok(false);
    }
    guard_regular_in_repo(root, &path)?;
    match target.format {
        McpFormat::StandardJson => plan_json_mcp(
            &path,
            target.path,
            "mcpServers",
            json!({"command": "bykit", "args": ["mcp"]}),
            install,
            writes,
            notes,
        ),
        McpFormat::OpencodeJson => plan_json_mcp(
            &path,
            target.path,
            "mcp",
            json!({"type": "local", "command": ["bykit", "mcp"]}),
            install,
            writes,
            notes,
        ),
        McpFormat::CodexToml => plan_codex_toml(&path, target.path, install, writes, notes),
    }
}

fn plan_json_mcp(
    path: &Path,
    rel: &str,
    container_key: &str,
    entry: Value,
    install: bool,
    writes: &mut BTreeMap<PathBuf, Document>,
    notes: &mut Vec<String>,
) -> Result<bool> {
    let had_entry = writes.contains_key(path);
    let mut doc = if let Some(existing) = writes.remove(path) {
        existing
    } else if path.exists() {
        Document::load(path)?
    } else {
        Document::new("{}".into())
    };
    let mut settings: Value = if doc.text.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(&doc.text).map_err(|error| input(format!("{rel}: {error}")))?
    };
    let object = settings
        .as_object_mut()
        .ok_or_else(|| input(format!("{rel} must be a JSON object")))?;

    let changed = if install {
        let container = object
            .entry(container_key)
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(|| input(format!("{rel}: {container_key} must be an object")))?;
        if let Some(existing) = container.get("bykit") {
            if existing == &entry {
                false
            } else if existing.is_object() {
                notes.push(format!(
                    "note: kept existing {container_key}.bykit in {rel}"
                ));
                false
            } else {
                container.insert("bykit".into(), entry);
                true
            }
        } else {
            container.insert("bykit".into(), entry);
            true
        }
    } else {
        match object.get_mut(container_key) {
            None => false,
            Some(value) => {
                let container = value
                    .as_object_mut()
                    .ok_or_else(|| input(format!("{rel}: {container_key} must be an object")))?;
                if container.shift_remove("bykit").is_none() {
                    false
                } else {
                    if container.is_empty() {
                        object.shift_remove(container_key);
                    }
                    true
                }
            }
        }
    };

    if changed {
        doc.text = format!("{}\n", serde_json::to_string_pretty(&settings)?);
    }
    if changed || had_entry {
        writes.insert(path.to_path_buf(), doc);
    }
    Ok(changed)
}

fn codex_bykit_matches(item: &toml_edit::Item) -> bool {
    let Some(table) = item.as_table_like() else {
        return false;
    };
    let command_ok = table.get("command").and_then(|v| v.as_str()) == Some("bykit");
    let args_ok = table
        .get("args")
        .and_then(|v| v.as_array())
        .is_some_and(|arr| arr.len() == 1 && arr.get(0).and_then(|v| v.as_str()) == Some("mcp"));
    command_ok && args_ok
}

fn plan_codex_toml(
    path: &Path,
    rel: &str,
    install: bool,
    writes: &mut BTreeMap<PathBuf, Document>,
    notes: &mut Vec<String>,
) -> Result<bool> {
    let had_entry = writes.contains_key(path);
    let mut doc = if let Some(existing) = writes.remove(path) {
        existing
    } else if path.exists() {
        Document::load(path)?
    } else {
        Document::new(String::new())
    };
    data_toml::check_depth(&doc.text)?;
    let mut toml_doc: toml_edit::DocumentMut = doc
        .text
        .parse()
        .map_err(|error| input(format!("{rel}: {error}")))?;

    let changed = if install {
        if let Some(existing) = toml_doc.get("mcp_servers") {
            let Some(table) = existing.as_table_like() else {
                return Err(input(format!("{rel}: mcp_servers must be a table")));
            };
            if let Some(bykit) = table.get("bykit") {
                if codex_bykit_matches(bykit) {
                    false
                } else if bykit.is_table_like() {
                    notes.push(format!("note: kept existing mcp_servers.bykit in {rel}"));
                    false
                } else {
                    insert_codex_bykit(&mut toml_doc, rel)?;
                    true
                }
            } else {
                insert_codex_bykit(&mut toml_doc, rel)?;
                true
            }
        } else {
            insert_codex_bykit(&mut toml_doc, rel)?;
            true
        }
    } else {
        match toml_doc.get_mut("mcp_servers") {
            None => false,
            Some(item) => {
                let Some(table) = item.as_table_like_mut() else {
                    return Err(input(format!("{rel}: mcp_servers must be a table")));
                };
                if table.remove("bykit").is_none() {
                    false
                } else {
                    if table.is_empty() {
                        toml_doc.remove("mcp_servers");
                    }
                    true
                }
            }
        }
    };

    if changed {
        let mut rendered = toml_doc.to_string();
        if !rendered.is_empty() && !rendered.ends_with('\n') {
            rendered.push('\n');
        }
        // Validate round-trip parse before committing.
        rendered
            .parse::<toml::Table>()
            .map_err(|error| input(format!("{rel}: {error}")))?;
        doc.text = rendered;
    }
    if changed || had_entry {
        writes.insert(path.to_path_buf(), doc);
    }
    Ok(changed)
}

fn insert_codex_bykit(toml_doc: &mut toml_edit::DocumentMut, rel: &str) -> Result<()> {
    if !toml_doc.contains_key("mcp_servers") {
        let mut parent = toml_edit::Table::new();
        parent.set_implicit(true);
        toml_doc.insert("mcp_servers", toml_edit::Item::Table(parent));
    }
    let Some(servers) = toml_doc
        .get_mut("mcp_servers")
        .and_then(toml_edit::Item::as_table_like_mut)
    else {
        return Err(input(format!("{rel}: mcp_servers must be a table")));
    };
    let mut bykit = toml_edit::Table::new();
    bykit.insert("command", toml_edit::value("bykit"));
    let mut args = toml_edit::Array::new();
    args.push("mcp");
    bykit.insert("args", toml_edit::value(args));
    servers.insert("bykit", toml_edit::Item::Table(bykit));
    Ok(())
}

fn create_backup(root: &Path, existing: &[&PathBuf]) -> Result<PathBuf> {
    let base = stats::state_dir()
        .ok_or_else(|| failed("cannot locate bykit state directory for backups"))?
        .join("backups");
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let stamp = format!(
        "{}-{}-{}",
        dur.as_secs(),
        std::process::id(),
        dur.subsec_nanos()
    );
    let backup_dir = base.join(stamp);
    fs::create_dir_all(&backup_dir)?;
    for path in existing {
        let rel = path.strip_prefix(root).unwrap_or_else(|_| {
            path.file_name()
                .map(Path::new)
                .unwrap_or_else(|| Path::new("file"))
        });
        let dest = backup_dir.join(rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(path, dest)?;
    }
    Ok(backup_dir)
}

const PROJECT_MCP_AGENTS: [Agent; 5] = [
    Agent::Claude,
    Agent::Codex,
    Agent::Gemini,
    Agent::Cursor,
    Agent::Opencode,
];

/// `(agent, config path, configured)` for every project-scope MCP agent; used by `bykit doctor`.
pub fn mcp_status(root: &Path) -> Vec<(&'static str, &'static str, Option<bool>)> {
    PROJECT_MCP_AGENTS
        .into_iter()
        .map(|agent| {
            let target = agent.mcp_target().expect("project MCP agent has target");
            (
                agent.name(),
                target.path,
                check_mcp_configured(root, target),
            )
        })
        .collect()
}

fn check_mcp_configured(root: &Path, target: McpTarget) -> Option<bool> {
    let path = root.join(target.path);
    if !path.exists() {
        return Some(false);
    }
    if !path.is_file() {
        return None;
    }
    let text = fs::read_to_string(&path).ok()?;
    match target.format {
        McpFormat::StandardJson => {
            let value: Value = serde_json::from_str(&text).ok()?;
            Some(
                value
                    .pointer("/mcpServers/bykit")
                    .is_some_and(Value::is_object),
            )
        }
        McpFormat::OpencodeJson => {
            let value: Value = serde_json::from_str(&text).ok()?;
            Some(value.pointer("/mcp/bykit").is_some_and(Value::is_object))
        }
        McpFormat::CodexToml => {
            data_toml::check_depth(&text).ok()?;
            let doc: toml_edit::DocumentMut = text.parse().ok()?;
            Some(
                doc.get("mcp_servers")
                    .and_then(|item| item.as_table_like())
                    .and_then(|tbl| tbl.get("bykit"))
                    .is_some_and(|item| item.is_table_like()),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn print_emits_valid_json_and_toml_snippets() {
        for agent in [
            Agent::Claude,
            Agent::Gemini,
            Agent::Cursor,
            Agent::Grok,
            Agent::Antigravity,
            Agent::Windsurf,
        ] {
            let args = Args {
                agents: vec![agent],
                print: true,
                ..Default::default()
            };
            let out = print(&args).unwrap();
            let parsed: Value = serde_json::from_str(&out).unwrap();
            assert_eq!(parsed["mcpServers"]["bykit"]["command"], "bykit");
            assert_eq!(parsed["mcpServers"]["bykit"]["args"], json!(["mcp"]));
        }

        let opencode = print(&Args {
            agents: vec![Agent::Opencode],
            print: true,
            ..Default::default()
        })
        .unwrap();
        let parsed: Value = serde_json::from_str(&opencode).unwrap();
        assert_eq!(parsed["mcp"]["bykit"]["type"], "local");
        assert_eq!(parsed["mcp"]["bykit"]["command"], json!(["bykit", "mcp"]));

        let codex = print(&Args {
            agents: vec![Agent::Codex],
            print: true,
            ..Default::default()
        })
        .unwrap();
        let parsed: toml::Table = codex.parse().unwrap();
        assert_eq!(
            parsed["mcp_servers"]["bykit"]["command"].as_str(),
            Some("bykit")
        );
    }

    #[test]
    fn codex_toml_preserves_comments_and_foreign_tables() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let path = root.join(".codex/config.toml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let original =
            "# Top comment\nmodel = \"o3\"\n\n[mcp_servers.other]\ncommand = \"other\"\n";
        fs::write(&path, original).unwrap();

        let mut writes = BTreeMap::new();
        let mut notes = Vec::new();
        let changed =
            plan_codex_toml(&path, ".codex/config.toml", true, &mut writes, &mut notes).unwrap();
        assert!(changed);
        assert!(notes.is_empty());
        let text = &writes.get(&path).unwrap().text;
        assert!(text.contains("# Top comment"));
        assert!(text.contains("model = \"o3\""));
        assert!(text.contains("[mcp_servers.other]"));
        assert!(text.contains("[mcp_servers.bykit]"));

        // Second install is idempotent.
        let again =
            plan_codex_toml(&path, ".codex/config.toml", true, &mut writes, &mut notes).unwrap();
        assert!(!again);
        assert!(notes.is_empty());

        // Uninstall removes only bykit and preserves other entries and comments.
        let removed =
            plan_codex_toml(&path, ".codex/config.toml", false, &mut writes, &mut notes).unwrap();
        assert!(removed);
        let after = &writes.get(&path).unwrap().text;
        assert!(after.contains("# Top comment"));
        assert!(after.contains("model = \"o3\""));
        assert!(after.contains("[mcp_servers.other]"));
        assert!(!after.contains("bykit"));
    }
}
