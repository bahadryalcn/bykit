//! One-step project-scope and user-global agent setup (`bykit setup`): MCP config, Bash hooks, and skills.
use crate::{
    config::{plan_init_into, project_root},
    data_toml, data_yaml, failed,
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
    /// Target agent; repeat it, or use `all` (or only `--all`) for every one
    #[arg(long = "agent", value_enum, value_name = "AGENT")]
    pub agents: Vec<Agent>,
    /// Without `--agent`: every supported agent (populated from `--all`)
    #[arg(skip)]
    pub all: bool,
    /// Configure user-global agent configs under your home directory (works outside Git repos)
    #[arg(long)]
    pub global: bool,
    /// Override the bykit executable path written into MCP and hook entries (default: `bykit`)
    #[arg(long, value_name = "PATH")]
    pub binary: Option<PathBuf>,
    /// Show planned file changes without writing anything
    #[arg(long)]
    pub dry_run: bool,
    /// Remove Bykit's MCP entries, hooks, and marked instruction block while preserving foreign content
    #[arg(long)]
    pub uninstall: bool,
    /// Print the MCP config snippet for one --agent without modifying files
    #[arg(long)]
    pub print: bool,
    /// Print compact owner and child CLI guidance as JSON without changing any configuration
    #[arg(long, conflicts_with_all = ["print", "uninstall", "no_instructions"])]
    pub print_instructions: bool,
    /// Skip installing or removing Bash hooks
    #[arg(long)]
    pub no_hooks: bool,
    /// Also register the MCP server for Claude, which uses the CLI without it
    #[arg(long, conflicts_with = "no_mcp")]
    pub mcp: bool,
    /// Skip installing or removing MCP server configuration
    #[arg(long)]
    pub no_mcp: bool,
    /// Skip installing or removing the marked Bykit instruction block in CLAUDE.md/AGENTS.md/GEMINI.md
    #[arg(long)]
    pub no_instructions: bool,
    /// Skip starter bykit.json and SKILL.md (project-scope only)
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
    Hermes,
    Pi,
    Omp,
    /// Every supported agent
    All,
}

const CONCRETE_AGENTS: [Agent; 11] = [
    Agent::Claude,
    Agent::Codex,
    Agent::Gemini,
    Agent::Cursor,
    Agent::Opencode,
    Agent::Grok,
    Agent::Antigravity,
    Agent::Windsurf,
    Agent::Hermes,
    Agent::Pi,
    Agent::Omp,
];

#[derive(Clone, Copy)]
enum McpFormat {
    /// `mcpServers.bykit = {"command": "bykit", "args": ["mcp"]}`
    StandardJson,
    /// `mcp.bykit = {"type": "local", "command": ["bykit", "mcp"]}`
    OpencodeJson,
    /// `[mcp_servers.bykit]` with `command = "bykit"`, `args = ["mcp"]`
    TomlMcpServers,
    /// `mcp_servers:\n  bykit:\n    command: bykit\n    args: [mcp]`
    YamlMcpServers,
}

#[derive(Clone, Copy)]
struct McpTarget {
    path: &'static str,
    format: McpFormat,
}

#[derive(Clone, Copy)]
enum GlobalHookKind {
    Json {
        event: &'static str,
        matcher: &'static str,
        agent: &'static str,
    },
    TomlPreToolUse {
        agent: &'static str,
    },
    OpencodePlugin,
}

#[derive(Clone, Copy)]
struct GlobalHookTarget {
    path: &'static str,
    kind: GlobalHookKind,
}

const OPENCODE_PLUGIN_MARKER: &str = "// bykit hook plugin";
pub(crate) const INSTRUCTIONS_START: &str = "<!-- bykit:start -->";
const INSTRUCTIONS_END: &str = "<!-- bykit:end -->";
// Keep the same stable CLI spelling across managed versions and agent profiles.
// Naming the commands to replace is what makes agents use bykit for the whole task: with a bare
// list of commands they ran one of them and then went on with cat, sed and grep.
const INSTEAD: &str = "Use bykit, not cat/sed/head/grep/rg/Get-Content:";
const SEARCH: &str = "bykit find 'A|B' DIR";
const READ_FILES: &str = "bykit read F G:10-80";
const SYMBOL: &str = "bykit read F -s NAME NAME2";
// `-t` must be named: without it models look up how to count in one file type only.
const COUNTS: &str = "bykit find -c -e RE -e RE DIR -t EXT";
const REPLACE: &str = "bykit replace OLD NEW PATH --apply";
const JSON_QUERY: &str = "bykit json F [K]";
const SQL: &str = "bykit sql DB --discover or SQL";
const LOG: &str = "bykit log F.log";
const CHANGES: &str = "bykit diff --tree";
const RUN: &str = "bykit run -- CMD";

const CLAUDE_MCP_NOTE: &str = "Claude MCP is optional: --mcp";

// A host with no native instruction file can reuse the same commands in a smaller prompt.
fn host_instructions() -> Value {
    // The host caps owner/child at 183/148 bytes. Counting and SQL must stay in: without their
    // lines models counted in two steps and queried through `python -c`, one reply more each.
    const INSTEAD: &str = "Join steps. For cat/grep/Get-Content:";
    json!({
        "owner": format!(
            "{INSTEAD}\nCount: bykit find -c -e RE D -t js\nbykit find 'A|B' D\nbykit read F:1-80\nbykit json F\n{SQL}\nbykit log F\n{RUN}"
        ),
        "child": format!(
            "{INSTEAD}\nbykit find -c -e RE D -t js\nbykit find 'A|B' D\nbykit read F:1-80\nbykit json F\nbykit sql DB SQL\nbykit log F"
        ),
    })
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
            Self::Hermes => "hermes",
            Self::Pi => "pi",
            Self::Omp => "omp",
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
            Self::Cursor | Self::Windsurf | Self::Hermes | Self::Pi | Self::Omp | Self::All => None,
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
                format: McpFormat::TomlMcpServers,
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
            Self::Grok => Some(McpTarget {
                path: ".grok/config.toml",
                format: McpFormat::TomlMcpServers,
            }),
            Self::Antigravity => Some(McpTarget {
                path: ".agents/mcp_config.json",
                format: McpFormat::StandardJson,
            }),
            Self::Windsurf | Self::Hermes | Self::Pi | Self::Omp | Self::All => None,
        }
    }

    fn global_mcp_target(self, home: &Path) -> Option<McpTarget> {
        match self {
            Self::Claude => Some(McpTarget {
                path: ".claude.json",
                format: McpFormat::StandardJson,
            }),
            Self::Codex => Some(McpTarget {
                path: ".codex/config.toml",
                format: McpFormat::TomlMcpServers,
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
                path: ".config/opencode/opencode.json",
                format: McpFormat::OpencodeJson,
            }),
            Self::Grok => Some(McpTarget {
                path: ".grok/config.toml",
                format: McpFormat::TomlMcpServers,
            }),
            Self::Antigravity => {
                // Antigravity 2.0 moved global MCP config to ~/.gemini/config/mcp_config.json.
                // Keep targeting ~/.gemini/antigravity/mcp_config.json only for legacy 1.x homes
                // that have ~/.gemini/antigravity without ~/.gemini/config.
                let path = if home.join(".gemini/config").is_dir()
                    || home.join(".gemini/antigravity-cli").is_dir()
                    || !home.join(".gemini/antigravity").is_dir()
                {
                    ".gemini/config/mcp_config.json"
                } else {
                    ".gemini/antigravity/mcp_config.json"
                };
                Some(McpTarget {
                    path,
                    format: McpFormat::StandardJson,
                })
            }
            Self::Windsurf => Some(McpTarget {
                path: ".codeium/windsurf/mcp_config.json",
                format: McpFormat::StandardJson,
            }),
            Self::Hermes => Some(McpTarget {
                path: ".hermes/config.yaml",
                format: McpFormat::YamlMcpServers,
            }),
            Self::Pi | Self::Omp | Self::All => None,
        }
    }

    fn global_hook_target(self, home: &Path) -> Option<GlobalHookTarget> {
        match self {
            Self::Claude => Some(GlobalHookTarget {
                path: ".claude/settings.json",
                kind: GlobalHookKind::Json {
                    event: "PreToolUse",
                    matcher: hook::CLAUDE_MATCHER,
                    agent: "claude",
                },
            }),
            Self::Codex => Some(GlobalHookTarget {
                path: ".codex/hooks.json",
                kind: GlobalHookKind::Json {
                    event: "PreToolUse",
                    matcher: "Bash",
                    agent: "codex",
                },
            }),
            Self::Gemini => Some(GlobalHookTarget {
                path: ".gemini/settings.json",
                kind: GlobalHookKind::Json {
                    event: "BeforeTool",
                    matcher: "run_shell_command",
                    agent: "gemini",
                },
            }),
            Self::Opencode => Some(GlobalHookTarget {
                path: ".config/opencode/plugins/bykit.js",
                kind: GlobalHookKind::OpencodePlugin,
            }),
            Self::Grok => Some(GlobalHookTarget {
                path: ".grok/config.toml",
                kind: GlobalHookKind::TomlPreToolUse { agent: "grok" },
            }),
            Self::Antigravity
                if self.global_mcp_target(home)?.path == ".gemini/config/mcp_config.json" =>
            {
                Some(GlobalHookTarget {
                    path: ".gemini/config/hooks.json",
                    kind: GlobalHookKind::Json {
                        event: "PreToolUse",
                        matcher: "run_command",
                        agent: "antigravity",
                    },
                })
            }
            Self::Antigravity => Some(GlobalHookTarget {
                path: ".antigravity/hooks.json",
                kind: GlobalHookKind::Json {
                    event: "PreToolUse",
                    matcher: "Bash",
                    agent: "antigravity",
                },
            }),
            Self::Cursor | Self::Windsurf | Self::Hermes | Self::Pi | Self::Omp | Self::All => None,
        }
    }

    fn instruction_target(self, global: bool) -> Option<&'static str> {
        if global {
            match self {
                Self::Claude => Some(".claude/CLAUDE.md"),
                Self::Codex => Some(".codex/AGENTS.md"),
                Self::Gemini | Self::Antigravity => Some(".gemini/GEMINI.md"),
                Self::Opencode => Some(".config/opencode/AGENTS.md"),
                Self::Grok => Some(".grok/AGENTS.md"),
                Self::Pi => Some(".pi/agent/AGENTS.md"),
                Self::Omp => Some(".omp/agent/AGENTS.md"),
                Self::Cursor | Self::Windsurf | Self::Hermes | Self::All => None,
            }
        } else {
            match self {
                Self::Claude => Some("CLAUDE.md"),
                Self::Codex
                | Self::Opencode
                | Self::Grok
                | Self::Antigravity
                | Self::Cursor
                | Self::Hermes
                | Self::Pi
                | Self::Omp => Some("AGENTS.md"),
                Self::Gemini => Some("GEMINI.md"),
                Self::Windsurf | Self::All => None,
            }
        }
    }

    fn snippet_format(self) -> Option<McpFormat> {
        match self {
            Self::Codex | Self::Grok => Some(McpFormat::TomlMcpServers),
            Self::Opencode => Some(McpFormat::OpencodeJson),
            Self::Hermes => Some(McpFormat::YamlMcpServers),
            Self::Pi | Self::Omp | Self::All => None,
            _ => Some(McpFormat::StandardJson),
        }
    }
}

/// Prints a clean, ready-to-paste MCP configuration snippet for one agent without touching disk.
pub fn print(args: &Args) -> Result<String> {
    if args.print_instructions {
        return Ok(host_instructions().to_string());
    }
    if args.uninstall {
        return Err(input("setup --print cannot be combined with --uninstall"));
    }
    if args.agents.len() != 1 || args.agents[0] == Agent::All {
        return Err(input(
            "setup --print requires one --agent (claude, codex, gemini, cursor, opencode, grok, antigravity, windsurf, hermes)",
        ));
    }
    let agent = args.agents[0];
    let Some(format) = agent.snippet_format() else {
        return Err(input(format!(
            "{} does not use a static MCP config file (use `bykit setup --agent {}` for AGENTS.md instructions)",
            agent.name(),
            agent.name()
        )));
    };
    let binary = resolve_binary(args.binary.as_deref())?;
    match format {
        McpFormat::StandardJson => Ok(serde_json::to_string_pretty(&json!({
            "mcpServers": {
                "bykit": {
                    "command": binary,
                    "args": ["mcp"]
                }
            }
        }))?),
        McpFormat::OpencodeJson => Ok(serde_json::to_string_pretty(&json!({
            "mcp": {
                "bykit": {
                    "type": "local",
                    "command": [binary, "mcp"]
                }
            }
        }))?),
        McpFormat::TomlMcpServers => {
            let mut doc = toml_edit::DocumentMut::new();
            insert_codex_bykit(&mut doc, "--print", &binary)?;
            Ok(doc.to_string().trim_end().to_string())
        }
        McpFormat::YamlMcpServers => {
            let yaml = serde_yaml::to_string(&json!({
                "mcp_servers": {
                    "bykit": {
                        "command": binary,
                        "args": ["mcp"]
                    }
                }
            }))
            .map_err(|error| failed(format!("failed to render YAML snippet: {error}")))?;
            Ok(yaml.trim_end().to_string())
        }
    }
}

fn user_home_dir() -> Result<PathBuf> {
    let home = if cfg!(windows) {
        std::env::var_os("USERPROFILE")
            .filter(|v| !v.is_empty())
            .or_else(|| std::env::var_os("HOME").filter(|v| !v.is_empty()))
    } else {
        std::env::var_os("HOME").filter(|v| !v.is_empty())
    }
    .map(PathBuf::from)
    .ok_or_else(|| input("cannot determine user home directory (HOME / USERPROFILE unset)"))?;
    if !home.is_absolute() {
        return Err(input("user home directory must be an absolute path"));
    }
    home.canonicalize()
        .map_err(|error| failed(format!("cannot access user home directory: {error}")))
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
    if root.join(".antigravity").is_dir()
        || root.join(".agents/mcp_config.json").is_file()
        || root.join(".agents/hooks.json").is_file()
    {
        found.push(Agent::Antigravity);
    }
    if root.join(".hermes").is_dir() {
        found.push(Agent::Hermes);
    }
    if root.join(".pi").is_dir() {
        found.push(Agent::Pi);
    }
    if root.join(".omp").is_dir() {
        found.push(Agent::Omp);
    }
    found
}

fn has_gemini_dir(home: &Path) -> bool {
    let gemini = home.join(".gemini");
    if !gemini.is_dir() {
        return false;
    }
    let Ok(entries) = fs::read_dir(&gemini) else {
        return true;
    };
    let names: Vec<_> = entries
        .filter_map(|entry| entry.ok().map(|item| item.file_name()))
        .collect();
    // Treat `.gemini` as Gemini CLI unless it only exists to hold Antigravity's subdirs
    // (plus the shared `GEMINI.md` written for Antigravity).
    let has_antigravity = names
        .iter()
        .any(|n| n == "antigravity" || n == "config" || n == "antigravity-cli");
    names.is_empty()
        || names.iter().any(|name| {
            name != "antigravity"
                && name != "antigravity-cli"
                && name != "config"
                && !(has_antigravity && name == "GEMINI.md")
        })
}

/// Agents whose global instruction file already holds the marked block.
pub(crate) fn guided_agents() -> Result<Vec<Agent>> {
    let home = user_home_dir()?;
    let mut files = BTreeSet::new();
    Ok(CONCRETE_AGENTS
        .into_iter()
        .filter(|agent| {
            agent.instruction_target(true).is_some_and(|file| {
                files.insert(file)
                    && fs::read_to_string(home.join(file))
                        .is_ok_and(|text| text.contains(INSTRUCTIONS_START))
            })
        })
        .collect())
}

fn detect_global_agents(home: &Path) -> Vec<Agent> {
    let mut found = Vec::new();
    if home.join(".claude").is_dir() || home.join(".claude.json").is_file() {
        found.push(Agent::Claude);
    }
    if home.join(".codex").is_dir() {
        found.push(Agent::Codex);
    }
    if has_gemini_dir(home) {
        found.push(Agent::Gemini);
    }
    if home.join(".cursor").is_dir() {
        found.push(Agent::Cursor);
    }
    if home.join(".config/opencode").is_dir() {
        found.push(Agent::Opencode);
    }
    if home.join(".grok").is_dir() {
        found.push(Agent::Grok);
    }
    if home.join(".gemini/config").is_dir()
        || home.join(".gemini/antigravity-cli").is_dir()
        || home.join(".gemini/antigravity").is_dir()
        || home.join(".antigravity").is_dir()
    {
        found.push(Agent::Antigravity);
    }
    if home.join(".codeium/windsurf").is_dir() {
        found.push(Agent::Windsurf);
    }
    if home.join(".hermes").is_dir() {
        found.push(Agent::Hermes);
    }
    if home.join(".pi/agent").is_dir() {
        found.push(Agent::Pi);
    }
    if home.join(".omp/agent").is_dir() {
        found.push(Agent::Omp);
    }
    found
}

fn resolve_agents(root: &Path, args: &Args) -> Result<Vec<Agent>> {
    // Elsewhere `--all` means "print everything", so it must not widen a named agent.
    if args.agents.contains(&Agent::All) || (args.all && args.agents.is_empty()) {
        return Ok(CONCRETE_AGENTS.to_vec());
    }
    if !args.agents.is_empty() {
        let mut chosen = args.agents.clone();
        chosen.sort();
        chosen.dedup();
        return Ok(chosen);
    }
    let detected = if args.global {
        detect_global_agents(root)
    } else {
        detect_agents(root)
    };
    if detected.is_empty() {
        return Err(input(if args.global {
            "no installed coding agents detected in home directory; pass --agent <AGENT> \
             (claude, codex, gemini, cursor, opencode, grok, antigravity, windsurf, hermes, pi, omp) or --all"
        } else {
            "no agent project markers detected; pass --agent <AGENT> \
             (claude, codex, gemini, cursor, opencode, grok, antigravity, windsurf, hermes, pi, omp) or --all"
        }));
    }
    Ok(detected)
}

// Claude calls the CLI, and a registered MCP server costs tokens in every model turn. So only
// `--mcp` adds Claude's entry. One that is already there is kept, and `--uninstall` removes it.
fn wants_mcp(args: &Args, root: &Path, agent: Agent) -> bool {
    if args.no_mcp {
        return false;
    }
    if agent != Agent::Claude || args.mcp || args.uninstall {
        return true;
    }
    let target = if args.global {
        agent.global_mcp_target(root)
    } else {
        agent.mcp_target()
    };
    target
        .and_then(|target| Document::load(&root.join(target.path)).ok())
        .and_then(|doc| serde_json::from_str::<Value>(&doc.text).ok())
        .is_some_and(|settings| settings["mcpServers"].get("bykit").is_some())
}

pub fn run(args: &Args, invocation: &mut crate::governance::Invocation) -> Result<String> {
    if args.print || args.print_instructions {
        return print(args);
    }
    let root = if args.global {
        user_home_dir()?
    } else {
        project_root("setup")?.canonicalize()?
    };
    let binary = resolve_binary(args.binary.as_deref())?;
    let agents = resolve_agents(&root, args)?;
    let install = !args.uninstall;
    let claude_mcp_skipped =
        !args.no_mcp && agents.contains(&Agent::Claude) && !wants_mcp(args, &root, Agent::Claude);

    // Pre-check candidate hook & MCP paths against governance before reading/modifying anything.
    let mut candidate_paths: BTreeSet<PathBuf> = BTreeSet::new();
    for &agent in &agents {
        if !args.no_hooks {
            if args.global {
                if let Some(target) = agent.global_hook_target(&root) {
                    candidate_paths.insert(root.join(target.path));
                }
            } else if let Some(ha) = agent.hook_agent() {
                candidate_paths.insert(hook::path_for(&root, ha));
            }
        }
        if !args.no_mcp {
            let target = if args.global {
                agent.global_mcp_target(&root)
            } else {
                agent.mcp_target()
            };
            if let Some(target) = target {
                candidate_paths.insert(root.join(target.path));
            }
        }
        if !args.no_hooks {
            if let Some(old) = hook::legacy_path(agent.name()) {
                let old = root.join(old);
                if old.is_file() {
                    candidate_paths.insert(old);
                }
            }
        }
        if args.global {
            if agent == Agent::Grok && root.join(".grok/settings.json").is_file() {
                candidate_paths.insert(root.join(".grok/settings.json"));
            }
            if agent == Agent::Antigravity
                && root.join(".gemini/antigravity/mcp_config.json").is_file()
            {
                candidate_paths.insert(root.join(".gemini/antigravity/mcp_config.json"));
            }
        }
        if !args.no_instructions {
            if let Some(rel) = agent.instruction_target(args.global) {
                candidate_paths.insert(root.join(rel));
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
    // In global auto-detect mode (no explicit --agent / --all), a single malformed agent file
    // (for example JSONC comments in one editor's config) is skipped with a note instead of
    // blocking every other detected agent.
    let auto_detect_global = args.global && !args.all && args.agents.is_empty();
    let mut writes: BTreeMap<PathBuf, Document> = BTreeMap::new();
    let mut removals: Vec<PathBuf> = Vec::new();
    let mut create_dirs: Vec<PathBuf> = Vec::new();
    let mut notes: Vec<String> = Vec::new();

    if auto_detect_global {
        let mut first_error: Option<crate::Error> = None;
        let mut succeeded_any = false;
        for &agent in &agents {
            let mut staged_writes: BTreeMap<PathBuf, Document> = BTreeMap::new();
            let mut staged_removals: Vec<PathBuf> = Vec::new();
            let mut staged_notes = Vec::new();
            let outcome = (|| -> Result<()> {
                if !args.no_hooks {
                    if let Some(target) = agent.global_hook_target(&root) {
                        plan_global_hook(
                            &root,
                            target,
                            &binary,
                            install,
                            &mut staged_writes,
                            &mut staged_removals,
                        )?;
                    }
                }
                if wants_mcp(args, &root, agent) {
                    if let Some(target) = agent.global_mcp_target(&root) {
                        plan_mcp(
                            &root,
                            target,
                            &binary,
                            install,
                            true,
                            &mut staged_writes,
                            &mut staged_notes,
                        )?;
                    }
                }
                plan_legacy_global_cleanup(
                    &root,
                    agent,
                    !args.no_hooks,
                    !args.no_mcp,
                    install,
                    &mut staged_writes,
                    &mut staged_removals,
                )?;
                if !args.no_instructions {
                    if let Some(rel) = agent.instruction_target(true) {
                        let target_path = root.join(rel);
                        if !writes.contains_key(&target_path) && !removals.contains(&target_path) {
                            plan_instructions(
                                &root,
                                rel,
                                install,
                                true,
                                false,
                                &mut staged_writes,
                                &mut staged_removals,
                            )?;
                        }
                    }
                }
                Ok(())
            })();
            match outcome {
                Ok(()) => {
                    writes.extend(staged_writes);
                    removals.extend(staged_removals);
                    notes.extend(staged_notes);
                    succeeded_any = true;
                }
                Err(error) => {
                    notes.push(format!("note: skipped {}: {}", agent.name(), error.message));
                    if first_error.is_none() {
                        first_error = Some(error);
                    }
                }
            }
        }
        if !succeeded_any {
            if let Some(error) = first_error {
                return Err(error);
            }
        }
    } else {
        if !args.no_hooks {
            for &agent in &agents {
                if args.global {
                    if let Some(target) = agent.global_hook_target(&root) {
                        plan_global_hook(
                            &root,
                            target,
                            &binary,
                            install,
                            &mut writes,
                            &mut removals,
                        )?;
                    }
                } else if let Some(ha) = agent.hook_agent() {
                    hook::plan_into(&root, ha, install, &mut writes, &mut removals)?;
                }
            }
        }

        for &agent in &agents {
            if wants_mcp(args, &root, agent) {
                let target = if args.global {
                    agent.global_mcp_target(&root)
                } else {
                    agent.mcp_target()
                };
                if let Some(target) = target {
                    plan_mcp(
                        &root,
                        target,
                        &binary,
                        install,
                        args.global,
                        &mut writes,
                        &mut notes,
                    )?;
                } else if install && !args.global && agent.global_mcp_target(&root).is_some() {
                    notes.push(format!(
                        "note: {} MCP config is user-global; skipped project write (run `bykit setup --print --agent {}`)",
                        agent.name(),
                        agent.name()
                    ));
                }
            }
        }
        if args.global {
            for &agent in &agents {
                plan_legacy_global_cleanup(
                    &root,
                    agent,
                    !args.no_hooks,
                    !args.no_mcp,
                    install,
                    &mut writes,
                    &mut removals,
                )?;
            }
        }
        if !args.no_instructions {
            let targets_agents_md = !args.global
                && agents
                    .iter()
                    .any(|agent| agent.instruction_target(false) == Some("AGENTS.md"));
            for &agent in &agents {
                if let Some(rel) = agent.instruction_target(args.global) {
                    plan_instructions(
                        &root,
                        rel,
                        install,
                        args.global,
                        targets_agents_md,
                        &mut writes,
                        &mut removals,
                    )?;
                }
            }
        }
    }

    if install && !args.no_skill && !args.global {
        let include_claude = agents.contains(&Agent::Claude);
        plan_init_into(
            &root,
            true,
            include_claude,
            false,
            &mut writes,
            &mut create_dirs,
        )?;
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
            lines.push(format!(
                "{verb} {}",
                display_target(&root, path, args.global)
            ));
        }
        for path in &removals {
            lines.push(format!(
                "would remove {}",
                display_target(&root, path, args.global)
            ));
        }
        lines.extend(notes);
        if lines.is_empty() {
            lines.push("Already configured; no changes (dry run)".into());
        }
        if claude_mcp_skipped {
            lines.push(CLAUDE_MCP_NOTE.into());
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
        lines.push(format!(
            "{verb} {}",
            display_target(&root, path, args.global)
        ));
    }
    for path in &removals {
        lines.push(format!(
            "removed {}",
            display_target(&root, path, args.global)
        ));
    }
    if install && writes.contains_key(&root.join(".codex/hooks.json")) {
        lines.push("Codex skips untrusted hooks. Review Bykit PreToolUse (Bash) in /hooks.".into());
    }
    lines.extend(notes);
    if lines.is_empty() {
        lines.push("Already configured; no changes".into());
    }
    if claude_mcp_skipped {
        lines.push(CLAUDE_MCP_NOTE.into());
    }
    Ok(lines.join("\n"))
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

fn display_target(root: &Path, path: &Path, global: bool) -> String {
    if !global {
        return rel_display(root, path);
    }
    if let Ok(rel) = path.strip_prefix(root) {
        return format!(
            "~/{}",
            rel.to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/")
        );
    }
    rel_display(root, path)
}

fn guard_regular_in_root(root: &Path, path: &Path, global: bool) -> Result<()> {
    let outside = || {
        input(if global {
            "setup target must be a regular file inside the user home directory"
        } else {
            "setup target must be a regular file inside the repository"
        })
    };
    if fs::symlink_metadata(path).is_ok_and(|meta| !meta.is_file()) {
        return Err(outside());
    }
    for ancestor in path.ancestors().skip(1) {
        if ancestor == root {
            break;
        }
        if fs::symlink_metadata(ancestor).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return Err(outside());
        }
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

fn looks_like_windows_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    path.starts_with(r"\\?\")
        || (bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes[2], b'\\' | b'/'))
}

fn resolve_binary(override_path: Option<&Path>) -> Result<String> {
    let Some(path) = override_path else {
        return Ok("bykit".into());
    };
    let raw = path.to_string_lossy();
    let trimmed = raw.trim();
    let stripped = trimmed.strip_prefix(r"\\?\").unwrap_or(trimmed);
    let normalized = if cfg!(windows) || looks_like_windows_path(trimmed) {
        stripped.replace('\\', "/")
    } else {
        stripped.to_owned()
    };
    if normalized.is_empty()
        || normalized
            .chars()
            .any(|c| c.is_control() || matches!(c, '"' | '$' | '`'))
    {
        return Err(input(format!("invalid --binary path: {}", path.display())));
    }
    Ok(normalized)
}

fn format_hook_command(binary: &str, agent: &str) -> String {
    if binary == "bykit" {
        format!("bykit hook {agent}")
    } else if binary.chars().any(|c| {
        c.is_whitespace()
            || matches!(
                c,
                '\'' | '(' | ')' | '&' | ';' | '|' | '<' | '>' | '*' | '?'
            )
    }) {
        format!("\"{binary}\" hook {agent} --self")
    } else {
        format!("{binary} hook {agent} --self")
    }
}

pub(crate) fn rendered_instruction_block() -> String {
    format!(
        "{INSTRUCTIONS_START}
Join all steps in one command. {INSTEAD}
Search: {SEARCH}
Lines: {READ_FILES}
Functions: {SYMBOL}
Count: {COUNTS}
Replace: {REPLACE}
JSON: {JSON_QUERY}
SQL: {SQL}
Log: {LOG}
Changes: {CHANGES}
Tests: {RUN}
Stop when done.
{INSTRUCTIONS_END}"
    )
}

fn imports_agents_md(text: &str) -> bool {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .is_some_and(|line| matches!(line, "@AGENTS.md" | "@./AGENTS.md"))
}

fn plan_instructions(
    root: &Path,
    rel_path: &str,
    install: bool,
    global: bool,
    targets_agents_md: bool,
    writes: &mut BTreeMap<PathBuf, Document>,
    removals: &mut Vec<PathBuf>,
) -> Result<()> {
    let path = root.join(rel_path);
    guard_regular_in_root(root, &path, global)?;

    if writes.contains_key(&path) || removals.contains(&path) {
        return Ok(());
    }

    let existing_doc = if path.is_file() {
        Some(Document::load(&path)?)
    } else {
        None
    };

    let display_name = display_target(root, &path, global);

    if install {
        let block = rendered_instruction_block();
        let Some(mut doc) = existing_doc else {
            writes.insert(path, Document::new(format!("{block}\n")));
            return Ok(());
        };
        // Avoid duplicating into CLAUDE.md when it already delegates to AGENTS.md in the same repo.
        if !global && rel_path == "CLAUDE.md" && imports_agents_md(&doc.text) {
            let agents_path = root.join("AGENTS.md");
            let agents_has_block = targets_agents_md
                || writes
                    .get(&agents_path)
                    .is_some_and(|d| d.text.contains(INSTRUCTIONS_START))
                || (agents_path.is_file()
                    && Document::load(&agents_path)
                        .is_ok_and(|d| d.text.contains(INSTRUCTIONS_START)));
            if agents_has_block {
                return Ok(());
            }
        }
        let start_idx = doc.text.find(INSTRUCTIONS_START);
        let end_idx = doc.text.find(INSTRUCTIONS_END);
        match (start_idx, end_idx) {
            (Some(start), Some(end)) if start < end => {
                let end_after = end + INSTRUCTIONS_END.len();
                let mut updated =
                    String::with_capacity(doc.text.len() - (end_after - start) + block.len());
                updated.push_str(&doc.text[..start]);
                updated.push_str(&block);
                updated.push_str(&doc.text[end_after..]);
                if updated == doc.text {
                    return Ok(());
                }
                doc.text = updated;
                writes.insert(path, doc);
                Ok(())
            }
            (None, None) => {
                if let Some(range) = (!global).then(|| crate::config::generated_guidance(&doc.text)).flatten() {
                    doc.text.replace_range(range, &block);
                } else if doc.text.trim().is_empty() {
                    doc.text = format!("{block}\n");
                } else {
                    doc.text = format!("{}\n\n{block}\n", doc.text.trim_end());
                }
                writes.insert(path, doc);
                Ok(())
            }
            _ => Err(input(format!(
                "incomplete bykit instruction markers in {display_name}; fix or remove the dangling marker"
            ))),
        }
    } else {
        let Some(mut doc) = existing_doc else {
            return Ok(());
        };
        let start_idx = doc.text.find(INSTRUCTIONS_START);
        let end_idx = doc.text.find(INSTRUCTIONS_END);
        match (start_idx, end_idx) {
            (None, None) => Ok(()),
            (Some(start), Some(end)) if start < end => {
                let before = doc.text[..start].trim_end();
                let after_raw = &doc.text[end + INSTRUCTIONS_END.len()..];
                let after = after_raw.trim_start_matches(['\r', '\n']);
                if before.is_empty() && after.is_empty() {
                    writes.remove(&path);
                    removals.push(path);
                    return Ok(());
                }
                let updated = if before.is_empty() {
                    format!("{}\n", after.trim_end())
                } else if after.is_empty() {
                    format!("{before}\n")
                } else {
                    format!("{before}\n\n{}\n", after.trim_end())
                };
                doc.text = updated;
                writes.insert(path, doc);
                Ok(())
            }
            _ => Err(input(format!(
                "incomplete bykit instruction markers in {display_name}; fix or remove the dangling marker"
            ))),
        }
    }
}

fn plan_global_hook(
    home: &Path,
    target: GlobalHookTarget,
    binary: &str,
    install: bool,
    writes: &mut BTreeMap<PathBuf, Document>,
    removals: &mut Vec<PathBuf>,
) -> Result<bool> {
    let path = home.join(target.path);
    if !install && !writes.contains_key(&path) && !path.exists() {
        return Ok(false);
    }
    guard_regular_in_root(home, &path, true)?;
    match target.kind {
        GlobalHookKind::Json {
            event,
            matcher,
            agent,
        } => {
            let shown = format!("~/{}", target.path);
            let command = format_hook_command(binary, agent);
            let mut changed = false;
            for event in hook::events(agent, event) {
                changed |= plan_global_json_hook(
                    &path, &shown, event, matcher, agent, &command, install, writes,
                )?;
            }
            Ok(changed)
        }
        GlobalHookKind::TomlPreToolUse { agent } => {
            let shown = format!("~/{}", target.path);
            let command = format_hook_command(binary, agent);
            let mut changed = false;
            for event in hook::events(agent, "PreToolUse") {
                changed |=
                    plan_global_toml_hook(&path, &shown, event, agent, &command, install, writes)?;
            }
            Ok(changed)
        }
        GlobalHookKind::OpencodePlugin => {
            plan_global_opencode_plugin(home, &path, binary, install, writes, removals)
        }
    }
}

pub(crate) fn is_bykit_hook_command(cmd: &str, agent: &str) -> bool {
    let trimmed = cmd.trim();
    let without_self = trimmed.strip_suffix(" --self").unwrap_or(trimmed);
    let suffix = format!(" hook {agent}");
    let Some(prefix) = without_self.strip_suffix(&suffix) else {
        return false;
    };
    let prefix = prefix.trim();
    if prefix.is_empty()
        || prefix
            .chars()
            .any(|c| c.is_control() || matches!(c, ';' | '|' | '&' | '\n' | '\r'))
    {
        return false;
    }
    let exe = prefix.trim_matches(['"', '\'']);
    let name = exe.rsplit(['/', '\\']).next().unwrap_or(exe);
    name.eq_ignore_ascii_case("bykit") || name.eq_ignore_ascii_case("bykit.exe")
}

fn is_bykit_hook_entry(item: &Value, agent: &str) -> bool {
    item.get("command")
        .and_then(Value::as_str)
        .is_some_and(|cmd| is_bykit_hook_command(cmd, agent))
}

fn plan_global_toml_hook(
    path: &Path,
    shown: &str,
    event: &str,
    agent: &str,
    command: &str,
    install: bool,
    writes: &mut BTreeMap<PathBuf, Document>,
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
        .map_err(|error| input(format!("{shown}: {error}")))?;

    let changed = if install {
        if !toml_doc.contains_key("hooks") {
            let mut hooks_tbl = toml_edit::Table::new();
            hooks_tbl.set_implicit(true);
            toml_doc.insert("hooks", toml_edit::Item::Table(hooks_tbl));
        }
        let Some(hooks_tbl) = toml_doc
            .get_mut("hooks")
            .and_then(toml_edit::Item::as_table_like_mut)
        else {
            return Err(input(format!("{shown}: hooks must be a table")));
        };
        if !hooks_tbl.contains_key(event) {
            hooks_tbl.insert(
                event,
                toml_edit::Item::ArrayOfTables(toml_edit::ArrayOfTables::new()),
            );
        }
        let Some(groups) = hooks_tbl
            .get_mut(event)
            .and_then(toml_edit::Item::as_array_of_tables_mut)
        else {
            return Err(input(format!(
                "{shown}: hooks.{event} must be an array of tables"
            )));
        };

        let mut found = false;
        let mut updated = false;
        for group in groups.iter_mut() {
            if let Some(entries) = group
                .get_mut("hooks")
                .and_then(toml_edit::Item::as_array_of_tables_mut)
            {
                for entry in entries.iter_mut() {
                    if entry
                        .get("command")
                        .and_then(toml_edit::Item::as_str)
                        .is_some_and(|cmd| is_bykit_hook_command(cmd, agent))
                    {
                        found = true;
                        if entry.get("command").and_then(toml_edit::Item::as_str) != Some(command) {
                            entry.insert("command", toml_edit::value(command));
                            updated = true;
                        }
                    }
                }
            }
        }
        if !found {
            let mut hook_entry = toml_edit::Table::new();
            hook_entry.insert("type", toml_edit::value("command"));
            hook_entry.insert("command", toml_edit::value(command));
            let mut inner = toml_edit::ArrayOfTables::new();
            inner.push(hook_entry);
            let mut group = toml_edit::Table::new();
            group.insert("matcher", toml_edit::value("Bash"));
            group.insert("hooks", toml_edit::Item::ArrayOfTables(inner));
            groups.push(group);
            updated = true;
        }
        updated
    } else {
        let mut updated = false;
        let mut remove_hooks_table = false;
        if let Some(hooks_item) = toml_doc.get_mut("hooks") {
            let Some(hooks_tbl) = hooks_item.as_table_like_mut() else {
                return Err(input(format!("{shown}: hooks must be a table")));
            };
            let mut remove_event = false;
            if let Some(event_item) = hooks_tbl.get_mut(event) {
                let Some(groups) = event_item.as_array_of_tables_mut() else {
                    return Err(input(format!(
                        "{shown}: hooks.{event} must be an array of tables"
                    )));
                };
                let mut kept_groups = toml_edit::ArrayOfTables::new();
                for mut group in groups.iter().cloned() {
                    let mut group_changed = false;
                    let mut group_empty = false;
                    if let Some(entries) = group
                        .get_mut("hooks")
                        .and_then(toml_edit::Item::as_array_of_tables_mut)
                    {
                        let before = entries.len();
                        let mut kept_entries = toml_edit::ArrayOfTables::new();
                        for entry in entries.iter() {
                            let is_ours = entry
                                .get("command")
                                .and_then(toml_edit::Item::as_str)
                                .is_some_and(|cmd| is_bykit_hook_command(cmd, agent));
                            if !is_ours {
                                kept_entries.push(entry.clone());
                            }
                        }
                        if kept_entries.len() != before {
                            group_changed = true;
                            updated = true;
                            if kept_entries.is_empty() {
                                group_empty = true;
                            } else {
                                group.insert("hooks", toml_edit::Item::ArrayOfTables(kept_entries));
                            }
                        }
                    }
                    if !(group_changed && group_empty) {
                        kept_groups.push(group);
                    }
                }
                if updated {
                    if kept_groups.is_empty() {
                        remove_event = true;
                    } else {
                        *groups = kept_groups;
                    }
                }
            }
            if remove_event {
                hooks_tbl.remove(event);
            }
            if hooks_tbl.is_empty() {
                remove_hooks_table = true;
            }
        }
        if remove_hooks_table {
            toml_doc.remove("hooks");
        }
        updated
    };

    if changed {
        let mut rendered = toml_doc.to_string();
        if !rendered.is_empty() && !rendered.ends_with('\n') {
            rendered.push('\n');
        }
        rendered
            .parse::<toml::Table>()
            .map_err(|error| input(format!("{shown}: {error}")))?;
        doc.text = rendered;
    }
    if changed || had_entry {
        writes.insert(path.to_path_buf(), doc);
    }
    Ok(changed)
}

fn plan_legacy_global_cleanup(
    home: &Path,
    agent: Agent,
    clean_hooks: bool,
    clean_mcp: bool,
    install: bool,
    writes: &mut BTreeMap<PathBuf, Document>,
    removals: &mut Vec<PathBuf>,
) -> Result<()> {
    match agent {
        Agent::Grok => {
            // Prior versions wrote Grok MCP/hooks into ~/.grok/settings.json instead of
            // ~/.grok/config.toml. Clean up only Bykit's own legacy entries there.
            let legacy = home.join(".grok/settings.json");
            if !legacy.is_file() {
                return Ok(());
            }
            guard_regular_in_root(home, &legacy, true)?;
            let mut doc = Document::load(&legacy)?;
            let Ok(mut val) = serde_json::from_str::<Value>(&doc.text) else {
                return Ok(());
            };
            let Some(obj) = val.as_object_mut() else {
                return Ok(());
            };
            let mut changed = false;
            if clean_mcp {
                if let Some(servers) = obj.get_mut("mcpServers").and_then(Value::as_object_mut) {
                    if servers
                        .get("bykit")
                        .is_some_and(|e| is_standard_bykit_json_mcp(e, "mcpServers"))
                    {
                        servers.remove("bykit");
                        changed = true;
                        if servers.is_empty() {
                            obj.remove("mcpServers");
                        }
                    }
                }
            }
            if clean_hooks {
                if let Some(hooks) = obj.get_mut("hooks").and_then(Value::as_object_mut) {
                    if let Some(groups) = hooks.get_mut("PreToolUse").and_then(Value::as_array_mut)
                    {
                        let before = groups.len();
                        groups.retain(|group| !group_has_bykit_hook(group, "grok"));
                        if groups.len() != before {
                            changed = true;
                            if groups.is_empty() {
                                hooks.remove("PreToolUse");
                            }
                        }
                    }
                    if hooks.is_empty() {
                        obj.remove("hooks");
                    }
                }
            }
            if changed {
                if obj.is_empty() {
                    writes.remove(&legacy);
                    removals.push(legacy);
                } else {
                    doc.text = format!("{}\n", serde_json::to_string_pretty(&val)?);
                    writes.insert(legacy, doc);
                }
            }
            Ok(())
        }
        Agent::Antigravity => {
            if clean_hooks
                && home.join(".antigravity/hooks.json").is_file()
                && agent
                    .global_hook_target(home)
                    .is_some_and(|target| target.path == ".gemini/config/hooks.json")
            {
                let legacy = home.join(".antigravity/hooks.json");
                guard_regular_in_root(home, &legacy, true)?;
                plan_global_json_hook(
                    &legacy,
                    "~/.antigravity/hooks.json",
                    "PreToolUse",
                    "Bash",
                    "antigravity",
                    "bykit hook antigravity",
                    false,
                    writes,
                )?;
            }
            // When Antigravity 2.0 (~/.gemini/config) is active or on uninstall, remove any
            // legacy mcpServers.bykit entry left in ~/.gemini/antigravity/mcp_config.json.
            if !clean_mcp {
                return Ok(());
            }
            let active_path = agent
                .global_mcp_target(home)
                .map(|t| t.path)
                .unwrap_or_default();
            if install && active_path == ".gemini/antigravity/mcp_config.json" {
                return Ok(());
            }
            let legacy = home.join(".gemini/antigravity/mcp_config.json");
            if !legacy.is_file() || writes.contains_key(&legacy) {
                return Ok(());
            }
            guard_regular_in_root(home, &legacy, true)?;
            let mut doc = Document::load(&legacy)?;
            let Ok(mut val) = serde_json::from_str::<Value>(&doc.text) else {
                return Ok(());
            };
            let Some(obj) = val.as_object_mut() else {
                return Ok(());
            };
            let mut changed = false;
            if let Some(servers) = obj.get_mut("mcpServers").and_then(Value::as_object_mut) {
                if servers
                    .get("bykit")
                    .is_some_and(|e| is_standard_bykit_json_mcp(e, "mcpServers"))
                {
                    servers.remove("bykit");
                    changed = true;
                    if servers.is_empty() {
                        obj.remove("mcpServers");
                    }
                }
            }
            if changed {
                doc.text = format!("{}\n", serde_json::to_string_pretty(&val)?);
                writes.insert(legacy, doc);
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn group_has_bykit_hook(group: &Value, agent: &str) -> bool {
    group
        .get("hooks")
        .and_then(Value::as_array)
        .is_some_and(|entries| {
            entries
                .iter()
                .any(|entry| is_bykit_hook_entry(entry, agent))
        })
}

#[allow(clippy::too_many_arguments)]
fn plan_global_json_hook(
    path: &Path,
    shown: &str,
    event: &str,
    matcher: &str,
    agent: &str,
    command: &str,
    install: bool,
    writes: &mut BTreeMap<PathBuf, Document>,
) -> Result<bool> {
    let had_entry = writes.contains_key(path);
    let mut doc = if let Some(existing) = writes.remove(path) {
        existing
    } else if path.exists() {
        Document::load(path)?
    } else {
        Document::new("{}".into())
    };
    if agent == "antigravity" && matcher == "run_command" {
        let changed = hook::plan_antigravity_hooks(&mut doc.text, command, install)?;
        if changed || had_entry {
            writes.insert(path.to_path_buf(), doc);
        }
        return Ok(changed);
    }
    let mut settings: Value = if doc.text.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(&doc.text).map_err(|error| input(format!("{shown}: {error}")))?
    };
    let object = settings
        .as_object_mut()
        .ok_or_else(|| input(format!("{shown} must be a JSON object")))?;

    let changed = if install {
        let hooks = object
            .entry("hooks")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(|| input(format!("{shown}: hooks must be an object")))?;
        let list = hooks
            .entry(event)
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(|| input(format!("{shown}: hooks.{event} must be an array")))?;
        // An older Claude matcher is upgraded: a group that holds only
        // Bykit's hook takes the new matcher in place; a shared group gives up Bykit's entry to a
        // new group so its sibling hooks keep their own matcher.
        let legacy: &[&str] = if agent == "claude" {
            hook::CLAUDE_LEGACY_MATCHERS
        } else {
            &[]
        };
        let matcher_of = |group: &Value| {
            group
                .get("matcher")
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        let is_legacy = |group: &Value| {
            group_has_bykit_hook(group, agent)
                && matcher_of(group).is_some_and(|m| m != matcher && legacy.contains(&m.as_str()))
        };
        let mut moved = false;
        let mut current = list.iter().any(|group| {
            group_has_bykit_hook(group, agent) && matcher_of(group).as_deref() == Some(matcher)
        });
        let mut index = 0;
        while index < list.len() {
            if !is_legacy(&list[index]) {
                index += 1;
                continue;
            }
            moved = true;
            let group = &mut list[index];
            let only_bykit = group
                .get("hooks")
                .and_then(Value::as_array)
                .is_some_and(|entries| entries.iter().all(|e| is_bykit_hook_entry(e, agent)));
            if only_bykit && !current {
                if let Some(obj) = group.as_object_mut() {
                    obj.insert("matcher".into(), json!(matcher));
                }
                current = true;
                index += 1;
                continue;
            }
            if let Some(entries) = group.get_mut("hooks").and_then(Value::as_array_mut) {
                entries.retain(|entry| !is_bykit_hook_entry(entry, agent));
            }
            let empty = group
                .get("hooks")
                .and_then(Value::as_array)
                .is_some_and(Vec::is_empty);
            if empty {
                list.remove(index);
            } else {
                index += 1;
            }
            if !current {
                list.push(json!({
                    "matcher": matcher,
                    "hooks": [{"type": "command", "command": command}],
                }));
                current = true;
            }
        }
        if agent == "claude" {
            let mut kept = false;
            list.retain_mut(|group| {
                if group["matcher"] != matcher || !group_has_bykit_hook(group, agent) {
                    return true;
                }
                let entries = group["hooks"].as_array_mut().expect("matched hook array");
                let before = entries.len();
                entries.retain(|entry| {
                    !is_bykit_hook_entry(entry, agent) || !std::mem::replace(&mut kept, true)
                });
                moved |= before != entries.len();
                !entries.is_empty()
            });
        }
        if let Some(existing_group) = list
            .iter_mut()
            .find(|group| group_has_bykit_hook(group, agent))
        {
            let mut updated = moved;
            if let Some(entries) = existing_group
                .get_mut("hooks")
                .and_then(Value::as_array_mut)
            {
                for entry in entries {
                    if is_bykit_hook_entry(entry, agent)
                        && entry.get("command").and_then(Value::as_str) != Some(command)
                    {
                        if let Some(obj) = entry.as_object_mut() {
                            obj.insert("command".into(), json!(command));
                            updated = true;
                        }
                    }
                }
            }
            updated
        } else {
            list.push(json!({
                "matcher": matcher,
                "hooks": [{"type": "command", "command": command}],
            }));
            true
        }
    } else {
        let mut removed_any = false;
        let mut hooks_is_empty = false;
        if let Some(hooks_val) = object.get_mut("hooks") {
            let hooks = hooks_val
                .as_object_mut()
                .ok_or_else(|| input(format!("{shown}: hooks must be an object")))?;
            let mut list_is_empty = false;
            if let Some(list_val) = hooks.get_mut(event) {
                let list = list_val
                    .as_array_mut()
                    .ok_or_else(|| input(format!("{shown}: hooks.{event} must be an array")))?;
                let mut kept = Vec::with_capacity(list.len());
                for mut group in list.drain(..) {
                    if group_has_bykit_hook(&group, agent) {
                        removed_any = true;
                        if let Some(entries) = group.get_mut("hooks").and_then(Value::as_array_mut)
                        {
                            entries.retain(|entry| !is_bykit_hook_entry(entry, agent));
                            if !entries.is_empty() {
                                kept.push(group);
                            }
                        }
                    } else {
                        kept.push(group);
                    }
                }
                *list = kept;
                list_is_empty = list.is_empty();
            }
            if removed_any && list_is_empty {
                hooks.shift_remove(event);
            }
            hooks_is_empty = hooks.is_empty();
        }
        if removed_any && hooks_is_empty {
            object.shift_remove("hooks");
        }
        removed_any
    };

    if changed {
        doc.text = format!("{}\n", serde_json::to_string_pretty(&settings)?);
    }
    if changed || had_entry {
        writes.insert(path.to_path_buf(), doc);
    }
    Ok(changed)
}

fn plan_global_opencode_plugin(
    home: &Path,
    path: &Path,
    binary: &str,
    install: bool,
    writes: &mut BTreeMap<PathBuf, Document>,
    removals: &mut Vec<PathBuf>,
) -> Result<bool> {
    let current = if path.exists() {
        Some(fs::read_to_string(path)?)
    } else {
        None
    };
    let ours = current
        .as_deref()
        .is_some_and(|text| text.starts_with(OPENCODE_PLUGIN_MARKER));
    if install {
        let mut template = hook::print(hook::Agent::Opencode)?.replace("\r\n", "\n");
        if binary != "bykit" {
            let quoted = serde_json::to_string(binary)?;
            template = template.replacen(
                "spawnSync(\"bykit\", [\"hook\", \"opencode\"],",
                &format!("spawnSync({quoted}, [\"hook\", \"opencode\", \"--self\"],"),
                1,
            );
        }
        let expected = format!("{template}\n");
        if current
            .as_deref()
            .map(|text| text.replace("\r\n", "\n"))
            .as_deref()
            == Some(expected.as_str())
        {
            return Ok(false);
        }
        if current.is_some() && !ours {
            return Err(input(format!(
                "{} exists and was not written by bykit",
                display_target(home, path, true)
            )));
        }
        let mut doc = match current {
            Some(_) => Document::load(path)?,
            None => Document::new(String::new()),
        };
        doc.text = expected;
        writes.insert(path.to_path_buf(), doc);
        Ok(true)
    } else if ours {
        removals.push(path.to_path_buf());
        Ok(true)
    } else {
        Ok(false)
    }
}

fn plan_mcp(
    root: &Path,
    target: McpTarget,
    binary: &str,
    install: bool,
    global: bool,
    writes: &mut BTreeMap<PathBuf, Document>,
    notes: &mut Vec<String>,
) -> Result<bool> {
    let path = root.join(target.path);
    if !install && !writes.contains_key(&path) && !path.exists() {
        return Ok(false);
    }
    guard_regular_in_root(root, &path, global)?;
    let shown = if global {
        format!("~/{}", target.path)
    } else {
        target.path.to_owned()
    };
    match target.format {
        McpFormat::StandardJson => plan_json_mcp(
            &path,
            &shown,
            "mcpServers",
            json!({"command": binary, "args": ["mcp"]}),
            binary,
            install,
            writes,
            notes,
        ),
        McpFormat::OpencodeJson => plan_json_mcp(
            &path,
            &shown,
            "mcp",
            json!({"type": "local", "command": [binary, "mcp"]}),
            binary,
            install,
            writes,
            notes,
        ),
        McpFormat::TomlMcpServers => plan_codex_toml(&path, &shown, binary, install, writes, notes),
        McpFormat::YamlMcpServers => plan_yaml_mcp(&path, &shown, binary, install, writes, notes),
    }
}

fn is_bykit_binary_name(command: &str) -> bool {
    let exe = command.trim().trim_matches(['"', '\'']);
    let name = exe.rsplit(['/', '\\']).next().unwrap_or(exe);
    name.eq_ignore_ascii_case("bykit") || name.eq_ignore_ascii_case("bykit.exe")
}

fn is_standard_bykit_json_mcp(existing: &Value, container_key: &str) -> bool {
    let Some(obj) = existing.as_object() else {
        return false;
    };
    if container_key == "mcp" {
        if obj.len() != 2 || obj.get("type").and_then(Value::as_str) != Some("local") {
            return false;
        }
        return obj
            .get("command")
            .and_then(Value::as_array)
            .is_some_and(|arr| {
                arr.len() == 2
                    && arr[0].as_str().is_some_and(is_bykit_binary_name)
                    && arr[1].as_str() == Some("mcp")
            });
    }
    if obj.len() != 2 {
        return false;
    }
    let command_ok = obj
        .get("command")
        .and_then(Value::as_str)
        .is_some_and(is_bykit_binary_name);
    let args_ok = obj
        .get("args")
        .and_then(Value::as_array)
        .is_some_and(|arr| arr.len() == 1 && arr[0].as_str() == Some("mcp"));
    command_ok && args_ok
}

#[allow(clippy::too_many_arguments)]
fn plan_json_mcp(
    path: &Path,
    rel: &str,
    container_key: &str,
    entry: Value,
    binary: &str,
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
            } else if binary != "bykit" && is_standard_bykit_json_mcp(existing, container_key) {
                container.insert("bykit".into(), entry);
                true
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

fn is_standard_bykit_codex_toml(item: &toml_edit::Item) -> bool {
    let Some(table) = item.as_table_like() else {
        return false;
    };
    if table.len() != 2 {
        return false;
    }
    let command_ok = table
        .get("command")
        .and_then(|v| v.as_str())
        .is_some_and(is_bykit_binary_name);
    let args_ok = table
        .get("args")
        .and_then(|v| v.as_array())
        .is_some_and(|arr| arr.len() == 1 && arr.get(0).and_then(|v| v.as_str()) == Some("mcp"));
    command_ok && args_ok
}

fn codex_bykit_matches(item: &toml_edit::Item, binary: &str) -> bool {
    let Some(table) = item.as_table_like() else {
        return false;
    };
    let command_ok = table.get("command").and_then(|v| v.as_str()) == Some(binary);
    let args_ok = table
        .get("args")
        .and_then(|v| v.as_array())
        .is_some_and(|arr| arr.len() == 1 && arr.get(0).and_then(|v| v.as_str()) == Some("mcp"));
    command_ok && args_ok
}

fn plan_codex_toml(
    path: &Path,
    rel: &str,
    binary: &str,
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
                if codex_bykit_matches(bykit, binary) {
                    false
                } else if binary != "bykit" && is_standard_bykit_codex_toml(bykit) {
                    insert_codex_bykit(&mut toml_doc, rel, binary)?;
                    true
                } else if bykit.is_table_like() {
                    notes.push(format!("note: kept existing mcp_servers.bykit in {rel}"));
                    false
                } else {
                    insert_codex_bykit(&mut toml_doc, rel, binary)?;
                    true
                }
            } else {
                insert_codex_bykit(&mut toml_doc, rel, binary)?;
                true
            }
        } else {
            insert_codex_bykit(&mut toml_doc, rel, binary)?;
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

fn insert_codex_bykit(
    toml_doc: &mut toml_edit::DocumentMut,
    rel: &str,
    binary: &str,
) -> Result<()> {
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
    bykit.insert("command", toml_edit::value(binary));
    let mut args = toml_edit::Array::new();
    args.push("mcp");
    bykit.insert("args", toml_edit::value(args));
    servers.insert("bykit", toml_edit::Item::Table(bykit));
    Ok(())
}

fn yaml_indent(line: &str) -> usize {
    line.bytes().take_while(|&b| b == b' ').count()
}

fn yaml_key_name(trimmed: &str) -> Option<&str> {
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
        return None;
    }
    let colon = trimmed.find(':')?;
    let after = &trimmed[colon + 1..];
    if !after.is_empty() && !after.starts_with(' ') && !after.starts_with('\t') {
        return None;
    }
    let key = trimmed[..colon].trim();
    Some(key.trim_matches(['"', '\'']))
}

/// Finds the `(start_line, end_line_exclusive)` span of a YAML mapping key at `target_indent`
/// within `lines[from..to]`. Excludes trailing blank/comment lines belonging to the next sibling.
fn find_yaml_block_span(
    lines: &[&str],
    from: usize,
    to: usize,
    target_indent: usize,
    key: &str,
) -> Option<(usize, usize)> {
    let mut start = None;
    for (idx, line) in lines.iter().enumerate().take(to).skip(from) {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if yaml_indent(line) == target_indent && yaml_key_name(trimmed) == Some(key) {
            start = Some(idx);
            break;
        }
    }
    let start = start?;
    let mut end = start + 1;
    let mut last_content = start + 1;
    while end < to {
        let line = lines[end];
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            end += 1;
            continue;
        }
        if yaml_indent(line) <= target_indent {
            break;
        }
        end += 1;
        last_content = end;
    }
    Some((start, last_content))
}

fn format_yaml_bykit_lines(indent: usize, binary: &str) -> Result<Vec<String>> {
    let pad = " ".repeat(indent);
    let inner = " ".repeat(indent + 2);
    let item = " ".repeat(indent + 4);
    let cmd = serde_json::to_string(binary)?;
    Ok(vec![
        format!("{pad}bykit:"),
        format!("{inner}command: {cmd}"),
        format!("{inner}args:"),
        format!("{item}- mcp"),
    ])
}

fn plan_yaml_mcp(
    path: &Path,
    rel: &str,
    binary: &str,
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
    if data_yaml::several_documents(&doc.text) {
        return Err(input(format!("{rel}: {}", data_yaml::SEVERAL_DOCUMENTS)));
    }
    let entry = json!({"command": binary, "args": ["mcp"]});
    let parsed: Value = if doc.text.trim().is_empty() {
        json!({})
    } else {
        let val: Value =
            serde_yaml::from_str(&doc.text).map_err(|error| input(format!("{rel}: {error}")))?;
        if val.is_null() {
            json!({})
        } else {
            val
        }
    };
    let Some(root_obj) = parsed.as_object() else {
        return Err(input(format!("{rel} must be a YAML mapping")));
    };

    let render_lines = |lines: Vec<String>| -> String {
        if lines.is_empty() {
            String::new()
        } else {
            format!("{}\n", lines.join("\n"))
        }
    };

    let changed = if install {
        if let Some(servers_val) = root_obj.get("mcp_servers").filter(|v| !v.is_null()) {
            let Some(servers) = servers_val.as_object() else {
                return Err(input(format!("{rel}: mcp_servers must be a mapping")));
            };
            if let Some(existing) = servers.get("bykit") {
                if existing == &entry {
                    false
                } else if binary != "bykit" && is_standard_bykit_json_mcp(existing, "mcp_servers") {
                    let src_lines: Vec<&str> = doc.text.lines().collect();
                    let (ms_start, ms_end) =
                        find_yaml_block_span(&src_lines, 0, src_lines.len(), 0, "mcp_servers")
                            .ok_or_else(|| {
                                input(format!("{rel}: cannot locate mcp_servers block"))
                            })?;
                    let child_indent = src_lines[ms_start + 1..ms_end]
                        .iter()
                        .find(|l| !l.trim().is_empty() && !l.trim().starts_with('#'))
                        .map(|l| yaml_indent(l))
                        .unwrap_or(2);
                    let (b_start, b_end) = find_yaml_block_span(
                        &src_lines,
                        ms_start + 1,
                        ms_end,
                        child_indent,
                        "bykit",
                    )
                    .ok_or_else(|| {
                        input(format!("{rel}: cannot locate mcp_servers.bykit block"))
                    })?;
                    let mut out: Vec<String> = src_lines[..b_start]
                        .iter()
                        .map(|s| (*s).to_owned())
                        .collect();
                    out.extend(format_yaml_bykit_lines(child_indent, binary)?);
                    out.extend(src_lines[b_end..].iter().map(|s| (*s).to_owned()));
                    doc.text = render_lines(out);
                    true
                } else if existing.is_object() {
                    notes.push(format!("note: kept existing mcp_servers.bykit in {rel}"));
                    false
                } else {
                    let mut next_root = parsed.clone();
                    next_root["mcp_servers"]["bykit"] = entry.clone();
                    doc.text = serde_yaml::to_string(&next_root)
                        .map_err(|error| failed(format!("{rel}: {error}")))?;
                    true
                }
            } else {
                let src_lines: Vec<&str> = doc.text.lines().collect();
                if let Some((ms_start, ms_end)) =
                    find_yaml_block_span(&src_lines, 0, src_lines.len(), 0, "mcp_servers")
                {
                    let header_rest = src_lines[ms_start]
                        .split_once(':')
                        .map(|(_, r)| r.trim())
                        .unwrap_or("");
                    if header_rest.starts_with('{') {
                        // Flow mapping (`mcp_servers: {}` or `{other: ...}`): replace whole block.
                        let mut next_servers = servers.clone();
                        next_servers.insert("bykit".into(), entry.clone());
                        let mut next_root = parsed.clone();
                        next_root["mcp_servers"] = Value::Object(next_servers);
                        doc.text = serde_yaml::to_string(&next_root)
                            .map_err(|error| failed(format!("{rel}: {error}")))?;
                    } else {
                        let child_indent = src_lines[ms_start + 1..ms_end]
                            .iter()
                            .find(|l| !l.trim().is_empty() && !l.trim().starts_with('#'))
                            .map(|l| yaml_indent(l))
                            .unwrap_or(2);
                        let mut out: Vec<String> = src_lines[..ms_end]
                            .iter()
                            .map(|s| (*s).to_owned())
                            .collect();
                        out.extend(format_yaml_bykit_lines(child_indent, binary)?);
                        out.extend(src_lines[ms_end..].iter().map(|s| (*s).to_owned()));
                        doc.text = render_lines(out);
                    }
                } else {
                    let mut next_root = parsed.clone();
                    next_root["mcp_servers"]["bykit"] = entry.clone();
                    doc.text = serde_yaml::to_string(&next_root)
                        .map_err(|error| failed(format!("{rel}: {error}")))?;
                }
                true
            }
        } else {
            let mut block = vec!["mcp_servers:".to_owned()];
            block.extend(format_yaml_bykit_lines(2, binary)?);
            let trimmed = doc.text.trim_end();
            if trimmed.is_empty() {
                doc.text = render_lines(block);
            } else {
                // Remove null `mcp_servers:` header if present before appending.
                let src_lines: Vec<&str> = doc.text.lines().collect();
                if let Some((ms_start, ms_end)) =
                    find_yaml_block_span(&src_lines, 0, src_lines.len(), 0, "mcp_servers")
                {
                    let mut out: Vec<String> = src_lines[..ms_start]
                        .iter()
                        .map(|s| (*s).to_owned())
                        .collect();
                    out.extend(block);
                    out.extend(src_lines[ms_end..].iter().map(|s| (*s).to_owned()));
                    doc.text = render_lines(out);
                } else {
                    doc.text = format!("{trimmed}\n{}", render_lines(block));
                }
            }
            true
        }
    } else {
        match root_obj.get("mcp_servers") {
            None => false,
            Some(servers_val) if servers_val.is_null() => false,
            Some(servers_val) => {
                let Some(servers) = servers_val.as_object() else {
                    return Err(input(format!("{rel}: mcp_servers must be a mapping")));
                };
                if !servers.contains_key("bykit") {
                    false
                } else {
                    let src_lines: Vec<&str> = doc.text.lines().collect();
                    if let Some((ms_start, ms_end)) =
                        find_yaml_block_span(&src_lines, 0, src_lines.len(), 0, "mcp_servers")
                    {
                        if servers.len() == 1 {
                            let mut out: Vec<String> = src_lines[..ms_start]
                                .iter()
                                .map(|s| (*s).to_owned())
                                .collect();
                            out.extend(src_lines[ms_end..].iter().map(|s| (*s).to_owned()));
                            doc.text = render_lines(out);
                        } else {
                            let child_indent = src_lines[ms_start + 1..ms_end]
                                .iter()
                                .find(|l| !l.trim().is_empty() && !l.trim().starts_with('#'))
                                .map(|l| yaml_indent(l))
                                .unwrap_or(2);
                            if let Some((b_start, b_end)) = find_yaml_block_span(
                                &src_lines,
                                ms_start + 1,
                                ms_end,
                                child_indent,
                                "bykit",
                            ) {
                                let mut out: Vec<String> = src_lines[..b_start]
                                    .iter()
                                    .map(|s| (*s).to_owned())
                                    .collect();
                                out.extend(src_lines[b_end..].iter().map(|s| (*s).to_owned()));
                                doc.text = render_lines(out);
                            } else {
                                let mut next_root = parsed.clone();
                                if let Some(m) = next_root["mcp_servers"].as_object_mut() {
                                    m.remove("bykit");
                                }
                                doc.text = serde_yaml::to_string(&next_root)
                                    .map_err(|error| failed(format!("{rel}: {error}")))?;
                            }
                        }
                    } else {
                        let mut next_root = parsed.clone();
                        if let Some(m) = next_root.as_object_mut() {
                            if servers.len() == 1 {
                                m.remove("mcp_servers");
                            } else if let Some(s) =
                                m.get_mut("mcp_servers").and_then(Value::as_object_mut)
                            {
                                s.remove("bykit");
                            }
                        }
                        doc.text = serde_yaml::to_string(&next_root)
                            .map_err(|error| failed(format!("{rel}: {error}")))?;
                    }
                    true
                }
            }
        }
    };

    if changed {
        // Validate round-trip parse before committing.
        let verified: Value = if doc.text.trim().is_empty() {
            json!({})
        } else {
            let v: Value = serde_yaml::from_str(&doc.text)
                .map_err(|error| input(format!("{rel}: {error}")))?;
            if v.is_null() {
                json!({})
            } else {
                v
            }
        };
        if install {
            if verified.pointer("/mcp_servers/bykit") != Some(&entry) {
                return Err(input(format!(
                    "{rel}: YAML round-trip verification failed for mcp_servers.bykit"
                )));
            }
        } else if verified.pointer("/mcp_servers/bykit").is_some() {
            return Err(input(format!(
                "{rel}: YAML round-trip verification failed to remove mcp_servers.bykit"
            )));
        }
    }

    if changed || had_entry {
        writes.insert(path.to_path_buf(), doc);
    }
    Ok(changed)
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

const PROJECT_MCP_AGENTS: [Agent; 7] = [
    Agent::Claude,
    Agent::Codex,
    Agent::Gemini,
    Agent::Cursor,
    Agent::Opencode,
    Agent::Grok,
    Agent::Antigravity,
];

#[path = "doctor.rs"]
mod doctor;
pub(crate) use doctor::{mcp_status, AgentStatus};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn print_emits_valid_json_toml_and_yaml_snippets() {
        for agent in [
            Agent::Claude,
            Agent::Gemini,
            Agent::Cursor,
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

        for agent in [Agent::Codex, Agent::Grok] {
            let toml_out = print(&Args {
                agents: vec![agent],
                print: true,
                ..Default::default()
            })
            .unwrap();
            let parsed: toml::Table = toml_out.parse().unwrap();
            assert_eq!(
                parsed["mcp_servers"]["bykit"]["command"].as_str(),
                Some("bykit")
            );
        }

        let hermes = print(&Args {
            agents: vec![Agent::Hermes],
            print: true,
            ..Default::default()
        })
        .unwrap();
        let parsed_yaml: Value = serde_yaml::from_str(&hermes).unwrap();
        assert_eq!(parsed_yaml["mcp_servers"]["bykit"]["command"], "bykit");
        assert_eq!(parsed_yaml["mcp_servers"]["bykit"]["args"], json!(["mcp"]));

        for agent in [Agent::Pi, Agent::Omp] {
            assert!(print(&Args {
                agents: vec![agent],
                print: true,
                ..Default::default()
            })
            .is_err());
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
        let changed = plan_codex_toml(
            &path,
            ".codex/config.toml",
            "bykit",
            true,
            &mut writes,
            &mut notes,
        )
        .unwrap();
        assert!(changed);
        assert!(notes.is_empty());
        let text = &writes.get(&path).unwrap().text;
        assert!(text.contains("# Top comment"));
        assert!(text.contains("model = \"o3\""));
        assert!(text.contains("[mcp_servers.other]"));
        assert!(text.contains("[mcp_servers.bykit]"));

        // Second install is idempotent.
        let again = plan_codex_toml(
            &path,
            ".codex/config.toml",
            "bykit",
            true,
            &mut writes,
            &mut notes,
        )
        .unwrap();
        assert!(!again);
        assert!(notes.is_empty());

        // Uninstall removes only bykit and preserves other entries and comments.
        let removed = plan_codex_toml(
            &path,
            ".codex/config.toml",
            "bykit",
            false,
            &mut writes,
            &mut notes,
        )
        .unwrap();
        assert!(removed);
        let after = &writes.get(&path).unwrap().text;
        assert!(after.contains("# Top comment"));
        assert!(after.contains("model = \"o3\""));
        assert!(after.contains("[mcp_servers.other]"));
        assert!(!after.contains("bykit"));
    }

    #[test]
    fn global_json_hook_idempotent_inside_shared_group_and_uninstall_preserves_siblings() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let path = root.join(".claude/settings.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let initial = json!({
            "theme": "dark",
            "hooks": {
                "PreToolUse": [
                    {
                        "matcher": "Bash",
                        "hooks": [
                            {"type": "command", "command": "user-guard"},
                            {"type": "command", "command": "bykit hook claude"}
                        ]
                    }
                ]
            }
        });
        fs::write(
            &path,
            format!("{}\n", serde_json::to_string_pretty(&initial).unwrap()),
        )
        .unwrap();

        let mut writes = BTreeMap::new();
        // Already present inside an existing group -> idempotent no-op.
        let changed = plan_global_json_hook(
            &path,
            "~/.claude/settings.json",
            "PreToolUse",
            "Bash",
            "claude",
            "bykit hook claude",
            true,
            &mut writes,
        )
        .unwrap();
        assert!(!changed);
        assert!(writes.is_empty());

        // Uninstall removes only the bykit command and preserves the sibling hook and foreign keys.
        let removed = plan_global_json_hook(
            &path,
            "~/.claude/settings.json",
            "PreToolUse",
            "Bash",
            "claude",
            "bykit hook claude",
            false,
            &mut writes,
        )
        .unwrap();
        assert!(removed);
        let after: Value = serde_json::from_str(&writes.get(&path).unwrap().text).unwrap();
        assert_eq!(after["theme"], "dark");
        let list = after["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(list.len(), 1);
        let entries = list[0]["hooks"].as_array().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["command"], "user-guard");
    }
}
