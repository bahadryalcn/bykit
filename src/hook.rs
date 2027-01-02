//! Optional project-local agent hooks that rewrite simple shell commands into Bykit commands.
//!
//! Supported hosts: Claude Code, Codex, Gemini CLI, OpenCode, Grok and Antigravity. Every
//! host gets its own handler (`bykit hook <agent>`) so each one can speak that host's protocol.
use crate::{
    config::project_root,
    files::{commit, Document},
    input, Result,
};
use serde_json::{json, Map, Value};
use std::{
    collections::BTreeMap,
    fs,
    io::{IsTerminal, Read},
    path::{Component, Path, PathBuf},
};

#[derive(clap::Args, Default)]
pub struct HandlerArgs {
    /// Emit this binary's own path in rewritten commands when `bykit` is not on PATH
    #[arg(long = "self")]
    pub self_exe: bool,
}

#[derive(clap::Subcommand)]
pub enum Action {
    /// Add the Bash hook for the selected agents (default: Claude Code)
    Install(Targets),
    /// Remove Bykit's hook entry for the selected agents (default: Claude Code)
    Uninstall(Targets),
    /// Show where Bykit's hook is installed (default: all agents)
    Status(Targets),
    /// Print settings JSON or OpenCode plugin source without reading/writing project config
    Print {
        #[arg(long, value_enum)]
        agent: Agent,
    },
    #[command(hide = true)]
    Claude(HandlerArgs),
    #[command(hide = true)]
    Codex(HandlerArgs),
    #[command(hide = true)]
    Gemini(HandlerArgs),
    #[command(hide = true)]
    Opencode(HandlerArgs),
    #[command(hide = true)]
    Grok(HandlerArgs),
    #[command(hide = true)]
    Antigravity(HandlerArgs),
}

impl Action {
    /// The agent whose hook protocol this action answers (and whether `--self` was passed).
    pub fn handler(&self) -> Option<(Agent, bool)> {
        Some(match self {
            Self::Claude(args) => (Agent::Claude, args.self_exe),
            Self::Codex(args) => (Agent::Codex, args.self_exe),
            Self::Gemini(args) => (Agent::Gemini, args.self_exe),
            Self::Opencode(args) => (Agent::Opencode, args.self_exe),
            Self::Grok(args) => (Agent::Grok, args.self_exe),
            Self::Antigravity(args) => (Agent::Antigravity, args.self_exe),
            Self::Install(_) | Self::Uninstall(_) | Self::Status(_) | Self::Print { .. } => {
                return None
            }
        })
    }

    pub fn mutating(&self) -> bool {
        !matches!(self, Self::Status(_) | Self::Print { .. })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, clap::ValueEnum)]
pub enum Agent {
    Claude,
    Codex,
    Gemini,
    Opencode,
    Grok,
    Antigravity,
    /// Every supported agent
    All,
}

pub const AGENTS: [Agent; 6] = [
    Agent::Claude,
    Agent::Codex,
    Agent::Gemini,
    Agent::Opencode,
    Agent::Grok,
    Agent::Antigravity,
];

#[derive(clap::Args, Default)]
pub struct Targets {
    /// Target agent; repeat it or use `all`
    #[arg(long = "agent", value_enum, value_name = "AGENT")]
    agents: Vec<Agent>,
    /// Claude Code (.claude/settings.local.json)
    #[arg(long)]
    claude: bool,
    /// Codex (.codex/hooks.json)
    #[arg(long)]
    codex: bool,
    /// Gemini CLI (.gemini/settings.json)
    #[arg(long)]
    gemini: bool,
    /// OpenCode (.opencode/plugins/bykit.js)
    #[arg(long)]
    opencode: bool,
    /// Grok (.grok/hooks/bykit.json)
    #[arg(long)]
    grok: bool,
    /// Antigravity (.agents/hooks.json)
    #[arg(long)]
    antigravity: bool,
    /// Every supported agent
    #[arg(long)]
    all: bool,
}

impl Targets {
    fn resolve(&self, default: &[Agent]) -> Vec<Agent> {
        let flags = [
            (self.claude, Agent::Claude),
            (self.codex, Agent::Codex),
            (self.gemini, Agent::Gemini),
            (self.opencode, Agent::Opencode),
            (self.grok, Agent::Grok),
            (self.antigravity, Agent::Antigravity),
            (self.all, Agent::All),
        ];
        let mut chosen: Vec<Agent> = self
            .agents
            .iter()
            .copied()
            .chain(flags.into_iter().filter(|(on, _)| *on).map(|(_, a)| a))
            .collect();
        if chosen.contains(&Agent::All) {
            return AGENTS.to_vec();
        }
        if chosen.is_empty() {
            return default.to_vec();
        }
        chosen.sort();
        chosen.dedup();
        chosen
    }
}

enum Kind {
    /// A hook list in a JSON settings file: `hooks.<event>[]` of `{matcher, hooks:[command]}`.
    Json {
        event: &'static str,
        matcher: &'static str,
    },
    /// A plugin file that Bykit owns as a whole.
    Plugin,
}

struct Spec {
    name: &'static str,
    label: &'static str,
    path: &'static str,
    kind: Kind,
}

/// Claude Code's PreToolUse matcher for shell rewrites and representable Grep searches.
pub(crate) const CLAUDE_MATCHER: &str = "Bash|PowerShell|Grep";

/// Matchers that earlier Bykit versions wrote for Claude Code; install upgrades them in place and
/// uninstall still removes them.
pub(crate) const CLAUDE_LEGACY_MATCHERS: &[&str] =
    &["Bash", "Bash|PowerShell", "Bash|PowerShell|Grep|Glob"];

/// The events one agent's entry is registered for: Claude Code and Grok also get `PostToolUse`.
pub(crate) fn events(name: &str, event: &'static str) -> Vec<&'static str> {
    if matches!(name, "claude" | "grok") {
        vec![event, "PostToolUse"]
    } else {
        vec![event]
    }
}

fn spec(agent: Agent) -> Spec {
    let pre_bash = Kind::Json {
        event: "PreToolUse",
        matcher: "Bash",
    };
    match agent {
        Agent::Claude => Spec {
            name: "claude",
            label: "Claude Code",
            path: ".claude/settings.local.json",
            kind: Kind::Json {
                event: "PreToolUse",
                matcher: CLAUDE_MATCHER,
            },
        },
        Agent::Codex => Spec {
            name: "codex",
            label: "Codex",
            path: ".codex/hooks.json",
            kind: pre_bash,
        },
        Agent::Gemini => Spec {
            name: "gemini",
            label: "Gemini CLI",
            path: ".gemini/settings.json",
            kind: Kind::Json {
                event: "BeforeTool",
                matcher: "run_shell_command",
            },
        },
        Agent::Opencode => Spec {
            name: "opencode",
            label: "OpenCode",
            path: ".opencode/plugins/bykit.js",
            kind: Kind::Plugin,
        },
        Agent::Grok => Spec {
            name: "grok",
            label: "Grok",
            path: ".grok/hooks/bykit.json",
            kind: pre_bash,
        },
        Agent::Antigravity => Spec {
            name: "antigravity",
            label: "Antigravity",
            path: ".agents/hooks.json",
            kind: Kind::Json {
                event: "PreToolUse",
                matcher: "run_command",
            },
        },
        Agent::All => unreachable!("`all` is expanded before use"),
    }
}

const MAX_INPUT: u64 = 256 * 1024;
const PLUGIN_MARKER: &str = "// bykit hook plugin";
const PLUGIN: &str = r#"// bykit hook plugin: rewrites simple shell commands into compact bykit commands.
// Managed by `bykit hook install --opencode`; `bykit hook uninstall --opencode` removes it.
import { spawnSync } from "node:child_process";
import path from "node:path";

const ask = (event) => {
  const result = spawnSync("bykit", ["hook", "opencode"], {
    input: JSON.stringify(event),
    encoding: "utf8",
    timeout: 5000,
    windowsHide: true,
  });
  if (result.status !== 0 || !result.stdout) return;
  try {
    return JSON.parse(result.stdout);
  } catch {
    return;
  }
};

// Changes args.command in place. Throwing blocks the call with a reason.
const before = (directory, call, args) => {
  if (typeof args?.command !== "string") return;
  if (args.workdir != null && typeof args.workdir !== "string") return;
  const cwd = path.resolve(directory, typeof args.workdir === "string" ? args.workdir : ".");
  const reply = ask({
    ...call, cwd, command: args.command, tool_input: { ...args, workdir: cwd },
  });
  if (typeof reply?.deny === "string") throw new Error(reply.deny);
  if (typeof reply?.command === "string") args.command = reply.command;
};

// The same output in fewer characters, or the text as it is. Short texts cannot save enough.
const after = (directory, tool, args, text) => {
  if (typeof text !== "string" || text.length < 200) return text;
  const reply = ask({ tool, cwd: directory, command: args?.command, output: text });
  return typeof reply?.output === "string" ? reply.output : text;
};

// OpenCode 1
const server = async ({ directory }) => ({
  "tool.execute.before": async (input, output) => {
    if (input?.tool === "bash") before(directory, { tool: "bash" }, output?.args);
  },
  "tool.execute.after": async (input, output) => {
    if (input?.tool !== "bash" && input?.tool !== "glob") return;
    if (output) output.output = after(directory, input.tool, input.args, output.output);
  },
});

// OpenCode 2 names the tool `shell` and says in its description which shell runs it.
const setup = async (ctx) => {
  const directory = ctx.location?.directory ?? process.cwd();
  await ctx.tool.hook("execute.before", (event) => {
    if (event?.tool !== "shell") return;
    const shell = /\busing ([\w.-]+)\. /.exec(event.info?.description ?? "")?.[1];
    before(directory, { tool: "shell", shell }, event.input);
  });
  await ctx.tool.hook("execute.after", (event) => {
    if (event?.tool !== "shell" && event?.tool !== "glob") return;
    const parts = event.result?.content;
    if (event.status !== "completed" || !Array.isArray(parts)) return;
    for (const part of parts) {
      if (part?.type === "text") part.text = after(directory, event.tool, event.input, part.text);
    }
  });
};

export default { id: "bykit", server, setup };
"#;

// Antigravity's native hooks.json is a map of named definitions. Keep the
// session reminder and command matcher together so they can be disabled as one.
fn antigravity_hooks(command: &str) -> Value {
    let handler = json!({"type": "command", "command": command});
    json!({
        "SessionStart": [handler],
        "PreToolUse": [{"matcher":"run_command", "hooks":[handler]}]
    })
}

pub(crate) fn plan_antigravity_hooks(
    text: &mut String,
    command: &str,
    install: bool,
) -> Result<bool> {
    let mut settings: Value = if text.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(text).map_err(|e| input(format!("Antigravity hooks.json: {e}")))?
    };
    let groups = settings
        .as_object_mut()
        .ok_or_else(|| input("expected Antigravity hooks object"))?;
    let mut desired = antigravity_hooks(command);
    if let Some(existing) = groups.get("bykit") {
        let previous = existing["SessionStart"][0]["command"]
            .as_str()
            .unwrap_or_default();
        let mut owned = antigravity_hooks(previous);
        if let Some(enabled) = existing.get("enabled") {
            owned["enabled"] = enabled.clone();
            desired["enabled"] = enabled.clone();
        }
        if !crate::setup::is_bykit_hook_command(previous, "antigravity") || existing != &owned {
            if install {
                return Err(input(
                    "Antigravity hooks.json contains a custom bykit definition",
                ));
            }
            return Ok(false);
        }
        if install && existing == &desired {
            return Ok(false);
        }
    } else if !install {
        return Ok(false);
    }
    if install {
        groups.insert("bykit".into(), desired);
    } else {
        groups.shift_remove("bykit");
    }
    *text = format!("{}\n", serde_json::to_string_pretty(&settings)?);
    Ok(true)
}

fn group(spec: &Spec) -> Option<Value> {
    match spec.kind {
        Kind::Json { matcher, .. } => Some(json!({
            "matcher": matcher,
            "hooks": [{"type": "command", "command": format!("bykit hook {}", spec.name)}],
        })),
        Kind::Plugin => None,
    }
}

/// Launch-time fragment. The caller owns merging settings or loading plugin source.
pub fn print(agent: Agent) -> Result<String> {
    if agent == Agent::All {
        return Err(input("hook print requires one agent, not all"));
    }
    let spec = spec(agent);
    if agent == Agent::Antigravity {
        return Ok(serde_json::to_string_pretty(&json!({
            "bykit": antigravity_hooks("bykit hook antigravity")
        }))?);
    }
    match spec.kind {
        Kind::Json { event, .. } => {
            let group = group(&spec).expect("JSON hook");
            let hooks: Map<String, Value> = events(spec.name, event)
                .into_iter()
                .map(|event| (event.to_owned(), json!([group])))
                .collect();
            Ok(serde_json::to_string_pretty(&json!({ "hooks": hooks }))?)
        }
        Kind::Plugin => Ok(PLUGIN.trim_end().into()),
    }
}

pub fn configure(
    action: &Action,
    invocation: &mut crate::governance::Invocation,
) -> Result<String> {
    let (mode, targets) = match action {
        Action::Install(targets) => (Mode::Install, targets.resolve(&[Agent::Claude])),
        Action::Uninstall(targets) => (Mode::Uninstall, targets.resolve(&[Agent::Claude])),
        Action::Status(targets) => (Mode::Status, targets.resolve(&AGENTS)),
        _ => unreachable!("the hook protocol is handled before config"),
    };
    let root = project_root("hook")?.canonicalize()?;
    let specs: Vec<Spec> = targets.into_iter().map(spec).collect();
    let paths: Vec<PathBuf> = specs.iter().map(|spec| root.join(spec.path)).collect();
    if mode == Mode::Status {
        for path in &paths {
            invocation.observe(path);
        }
        return Ok(specs
            .iter()
            .map(|spec| {
                let state = match installed(&root, spec) {
                    Ok(true) => "installed",
                    Ok(false) => "not installed",
                    Err(_) => "unreadable",
                };
                format!("{}: {state} ({})", spec.name, spec.path)
            })
            .collect::<Vec<_>>()
            .join("\n"));
    }
    invocation.check_paths(paths.iter().map(PathBuf::as_path))?;
    let install = mode == Mode::Install;
    // Plan every change first so one bad file leaves all agents untouched.
    let mut writes = BTreeMap::new();
    let mut removals = Vec::new();
    let mut lines = Vec::new();
    for (spec, path) in specs.iter().zip(&paths) {
        let mut cleaned = None;
        if let Some(old) = legacy_path(spec.name).filter(|old| root.join(old).is_file()) {
            invocation.check_paths([root.join(old).as_path()])?;
            if remove_legacy(&root, spec.name, &mut writes)? {
                cleaned = Some(old);
            }
        }
        let line = match plan(&root, spec, path, install)? {
            Change::Same if install => {
                format!("Bykit Bash hook already installed for {}", spec.label)
            }
            Change::Same => match cleaned {
                Some(old) => format!("Removed Bykit Bash hook in {old}"),
                None => format!("No Bykit Bash hook installed for {}", spec.label),
            },
            Change::Write(doc) => {
                writes.insert(path.clone(), doc);
                format!(
                    "{} Bykit Bash hook in {}",
                    if install { "Installed" } else { "Removed" },
                    spec.path
                )
            }
            Change::Remove => {
                removals.push(path.clone());
                format!("Removed Bykit Bash hook in {}", spec.path)
            }
        };
        lines.push(line);
    }
    if !writes.is_empty() {
        for path in writes.keys() {
            fs::create_dir_all(path.parent().expect("settings path has a parent"))?;
        }
        commit(&writes)?;
    }
    for path in removals {
        fs::remove_file(path)?;
    }
    // A single Claude Code target keeps the messages of earlier versions.
    if specs.len() == 1 && specs[0].name == "claude" {
        lines[0] = lines[0].replace(" for Claude Code", "");
    }
    Ok(lines.join("\n"))
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Mode {
    Install,
    Uninstall,
    Status,
}

enum Change {
    Same,
    Write(Document),
    Remove,
}

/// Rejects settings that are links or that resolve outside the repository.
fn guard(root: &Path, path: &Path) -> Result<()> {
    let outside = || input("hook settings must be a regular file inside the repository");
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

pub(crate) fn path_for(root: &Path, agent: Agent) -> PathBuf {
    root.join(spec(agent).path)
}

/// The project file an earlier Bykit version wrote for this agent. The agent does not read it.
pub(crate) fn legacy_path(name: &str) -> Option<&'static str> {
    match name {
        "antigravity" => Some(".antigravity/hooks.json"),
        "grok" => Some(".grok/settings.json"),
        _ => None,
    }
}

/// Plans the removal of Bykit's own entry from the older file. True if there was one.
fn remove_legacy(
    root: &Path,
    name: &'static str,
    writes: &mut BTreeMap<PathBuf, Document>,
) -> Result<bool> {
    let Some(path) = legacy_path(name).filter(|path| root.join(path).is_file()) else {
        return Ok(false);
    };
    let legacy = Spec {
        name,
        label: name,
        path,
        kind: Kind::Json {
            event: "PreToolUse",
            matcher: "Bash",
        },
    };
    let path = root.join(path);
    if let Change::Write(doc) = plan(root, &legacy, &path, false)? {
        writes.insert(path, doc);
        return Ok(true);
    }
    Ok(false)
}

/// Plan one agent's hook change into an in-memory map of pending documents, reusing any
/// already-planned `Document` at the same path (e.g. `.gemini/settings.json` shared with MCP).
pub(crate) fn plan_into(
    root: &Path,
    agent: Agent,
    install: bool,
    writes: &mut BTreeMap<PathBuf, Document>,
    removals: &mut Vec<PathBuf>,
) -> Result<bool> {
    let spec = spec(agent);
    let path = root.join(spec.path);
    let cleaned = remove_legacy(root, spec.name, writes)?;
    if !install && !writes.contains_key(&path) && !path.exists() {
        return Ok(cleaned);
    }
    guard(root, &path)?;
    let Kind::Json { event, .. } = spec.kind else {
        return match plan_plugin(&path, install)? {
            Change::Same => Ok(false),
            Change::Write(doc) => {
                writes.insert(path, doc);
                Ok(true)
            }
            Change::Remove => {
                removals.push(path);
                Ok(true)
            }
        };
    };
    let group = group(&spec).expect("JSON hooks have a group");
    let had_entry = writes.contains_key(&path);
    let mut doc = if let Some(existing) = writes.remove(&path) {
        existing
    } else if path.exists() {
        Document::load(&path)?
    } else {
        Document::new("{}".into())
    };
    let changed = apply_events(&spec, event, &group, &mut doc.text, install)?;
    if changed || had_entry {
        writes.insert(path, doc);
    }
    Ok(changed)
}

fn apply_events(
    spec: &Spec,
    event: &'static str,
    group: &Value,
    text: &mut String,
    install: bool,
) -> Result<bool> {
    let mut changed = false;
    for event in events(spec.name, event) {
        changed |= apply_json_hook(spec, event, group, text, install)?;
    }
    Ok(changed)
}

fn apply_json_hook(
    spec: &Spec,
    event: &str,
    group: &Value,
    text: &mut String,
    install: bool,
) -> Result<bool> {
    if spec.path == ".agents/hooks.json" {
        return plan_antigravity_hooks(text, "bykit hook antigravity", install);
    }
    let mut settings: Value = if text.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(text).map_err(|error| input(format!("{}: {error}", spec.path)))?
    };
    let object = settings
        .as_object_mut()
        .ok_or_else(|| input(format!("{} must be a JSON object", spec.path)))?;
    if !install && object.get("hooks").and_then(|h| h.get(event)).is_none() {
        return Ok(false);
    }
    let hooks = object
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| input(format!("{}: hooks must be an object", spec.path)))?;
    let list = hooks
        .entry(event)
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(|| input(format!("{}: hooks.{event} must be an array", spec.path)))?;
    let matcher = group["matcher"].as_str().expect("generated matcher");
    let entry = &group["hooks"][0];
    let mut placed = false;
    let mut changed = false;
    list.retain_mut(|hook| {
        let current = hook["matcher"] == matcher;
        let legacy = spec.name == "claude"
            && hook["matcher"]
                .as_str()
                .is_some_and(|m| CLAUDE_LEGACY_MATCHERS.contains(&m));
        if !current && !legacy {
            return true;
        }
        let Some(entries) = hook.get_mut("hooks").and_then(Value::as_array_mut) else {
            return true;
        };
        if !entries.contains(entry) {
            return true;
        }
        if install && !placed && (current || entries.len() == 1) {
            let mut seen = false;
            let before = entries.len();
            entries.retain(|item| item != entry || !std::mem::replace(&mut seen, true));
            changed |= before != entries.len() || legacy;
            if legacy {
                hook["matcher"] = json!(matcher);
            }
            placed = true;
            return true;
        }
        changed = true;
        entries.retain(|item| item != entry);
        !entries.is_empty()
    });
    if install && !placed {
        list.push(group.clone());
        changed = true;
    }
    if !changed {
        return Ok(false);
    }
    if !install {
        prune(object, event);
    }
    *text = format!("{}\n", serde_json::to_string_pretty(&settings)?);
    Ok(true)
}

fn plan(root: &Path, spec: &Spec, path: &Path, install: bool) -> Result<Change> {
    if !install && !path.exists() {
        return Ok(Change::Same);
    }
    guard(root, path)?;
    let Kind::Json { event, .. } = spec.kind else {
        return plan_plugin(path, install);
    };
    let group = group(spec).expect("JSON hooks have a group");
    let mut doc = if path.exists() {
        Document::load(path)?
    } else {
        Document::new("{}".into())
    };
    if !apply_events(spec, event, &group, &mut doc.text, install)? {
        return Ok(Change::Same);
    }
    Ok(Change::Write(doc))
}

/// Drops the containers Bykit's entry leaves empty.
fn prune(object: &mut Map<String, Value>, event: &str) {
    let Some(hooks) = object.get_mut("hooks").and_then(Value::as_object_mut) else {
        return;
    };
    if hooks
        .get(event)
        .and_then(Value::as_array)
        .is_some_and(Vec::is_empty)
    {
        hooks.remove(event);
    }
    if hooks.is_empty() {
        object.remove("hooks");
    }
}

fn plan_plugin(path: &Path, install: bool) -> Result<Change> {
    let current = if path.exists() {
        Some(fs::read_to_string(path)?)
    } else {
        None
    };
    let ours = current
        .as_deref()
        .is_some_and(|text| text.starts_with(PLUGIN_MARKER));
    if install {
        if current.as_deref().map(|t| t.replace("\r\n", "\n")) == Some(PLUGIN.into()) {
            return Ok(Change::Same);
        }
        if current.is_some() && !ours {
            return Err(input(format!(
                "{} exists and was not written by bykit",
                path.display()
            )));
        }
        let mut doc = match current {
            Some(_) => Document::load(path)?,
            None => Document::new(String::new()),
        };
        doc.text = PLUGIN.into();
        return Ok(Change::Write(doc));
    }
    Ok(if ours { Change::Remove } else { Change::Same })
}

fn installed(root: &Path, spec: &Spec) -> Result<bool> {
    hook_health(root, spec).map(|(present, _)| present)
}

fn hook_health(root: &Path, spec: &Spec) -> Result<(bool, &'static str)> {
    let path = root.join(spec.path);
    if !path.try_exists()? {
        return Ok((false, "missing"));
    }
    if !path.is_file() {
        return Err(input("expected a hook configuration file"));
    }
    let text = fs::read_to_string(&path)?;
    let (mut incomplete, mut orphan) = (false, false);
    let (matches, stale) = match spec.kind {
        Kind::Json { event, matcher } => {
            let settings: Value = serde_json::from_str(&text).map_err(|e| input(e.to_string()))?;
            if spec.name == "antigravity" {
                let Some(definition) = settings.get("bykit") else {
                    return Ok((false, "missing"));
                };
                let mut expected = antigravity_hooks("bykit hook antigravity");
                if let Some(enabled) = definition.get("enabled") {
                    expected["enabled"] = enabled.clone();
                }
                if definition != &expected {
                    return Ok((false, "outdated"));
                }
                if definition["enabled"] == false || hook_disabled() {
                    return Ok((true, "disabled"));
                }
                return Ok((
                    true,
                    if bykit_on_path() {
                        "configured"
                    } else {
                        "binary_missing"
                    },
                ));
            }
            if !settings.is_object() || settings.get("hooks").is_some_and(|v| !v.is_object()) {
                return Err(input("expected hook settings object"));
            }
            let command = format!("bykit hook {}", spec.name);
            // Per event: the entries as expected, and whether another shape of one exists.
            let mut found = Vec::new();
            for event in events(spec.name, event) {
                let mut matches = 0;
                let mut stale = false;
                if let Some(groups) = settings["hooks"].get(event) {
                    let groups = groups
                        .as_array()
                        .ok_or_else(|| input("expected hook groups"))?;
                    for group in groups {
                        let entries = group["hooks"]
                            .as_array()
                            .ok_or_else(|| input("expected hooks"))?;
                        for entry in entries {
                            if entry["command"] == command {
                                if group["matcher"] == matcher && entry["type"] == "command" {
                                    matches += 1;
                                } else {
                                    stale = true;
                                }
                            }
                        }
                    }
                }
                found.push((matches, stale));
            }
            let (matches, mut stale) = found[0];
            let mut duplicate = false;
            // A later event that is missing or different makes the install an outdated one.
            for &(count, other) in &found[1..] {
                stale |= other;
                duplicate |= count > 1;
                incomplete |= count == 0 && matches > 0;
                orphan |= count > 0 && matches == 0;
            }
            (if duplicate { 2 } else { matches }, stale || orphan)
        }
        Kind::Plugin => (usize::from(text.starts_with(PLUGIN_MARKER)), false),
    };
    let health = match matches {
        0 if stale => "outdated",
        0 => "missing",
        _ if stale || matches > 1 => "duplicate",
        _ if incomplete => "outdated",
        _ if hook_disabled() => "disabled",
        _ if !bykit_on_path() => "binary_missing",
        _ => "configured",
    };
    Ok((matches > 0, health))
}

/// Project hook configuration, independent of whether the host loaded it.
pub fn status(root: &Path) -> Vec<crate::setup::AgentStatus> {
    AGENTS
        .into_iter()
        .map(|agent| {
            let spec = spec(agent);
            let (present, health) = hook_health(root, &spec)
                .map(|(present, health)| (Some(present), health))
                .unwrap_or((None, "invalid_config"));
            crate::setup::AgentStatus {
                agent: spec.name,
                path: spec.path,
                present,
                health,
            }
        })
        .collect()
}

fn hook_disabled() -> bool {
    std::env::var("BYKIT_DISABLE_HOOK").is_ok_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

fn bykit_on_path() -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    let names: &[&str] = if cfg!(windows) {
        &["bykit.exe", "bykit.cmd", "bykit.bat", "bykit"]
    } else {
        &["bykit"]
    };
    for dir in std::env::split_paths(&path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        for name in names {
            if dir.join(name).is_file() {
                return true;
            }
        }
    }
    false
}

fn resolve_rewrite_bin(self_exe: bool, powershell: bool) -> Option<String> {
    if !self_exe || bykit_on_path() {
        return Some("bykit".into());
    }
    let exe = std::env::current_exe().ok()?;
    let raw = exe.to_string_lossy();
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let normalized = if cfg!(windows) {
        stripped.replace('\\', "/")
    } else {
        stripped.to_owned()
    };
    if normalized.is_empty()
        || normalized.chars().any(|c| {
            c.is_control()
                || matches!(
                    c,
                    '"' | '\'' | '$' | '`' | ';' | '&' | '|' | '<' | '>' | '*' | '?' | '(' | ')'
                )
        })
    {
        return None;
    }
    if normalized.chars().any(char::is_whitespace) {
        if powershell {
            Some(format!("& \"{normalized}\""))
        } else {
            Some(format!("\"{normalized}\""))
        }
    } else {
        Some(normalized)
    }
}

/// Answers one hook event from `agent` on stdin. Prints JSON only when it rewrites a command,
/// redirects it or shortens its output.
pub fn handle(agent: Agent, self_exe: bool) -> Result<()> {
    let stdin = std::io::stdin();
    // A host sends the event through a pipe. At a terminal a person typed the handler's
    // name, and no event will come.
    if stdin.is_terminal() {
        return Err(typed(agent));
    }
    if hook_disabled() {
        return Ok(());
    }
    let mut bytes = Vec::new();
    let read = stdin.lock().take(MAX_INPUT + 1).read_to_end(&mut bytes);
    // A host may start the hook long before it sends the event, and waiting is no work.
    let started = std::time::Instant::now();
    let rewritten = read
        .ok()
        .filter(|read| (*read as u64) <= MAX_INPUT)
        .and_then(|_| serde_json::from_slice(&bytes).ok())
        .and_then(|event: Value| {
            let event = if agent == Agent::Grok {
                grok_event(event)?
            } else {
                event
            };
            if agent == Agent::Antigravity && event.get("hookEventName").is_some() {
                return antigravity_reply(&event, self_exe, started);
            }
            if event["hook_event_name"] == "PostToolUse"
                || (agent == Agent::Opencode && event["output"].is_string())
            {
                let compacted = match agent {
                    Agent::Claude => crate::compact::reply(&event)?,
                    Agent::Grok => crate::compact::grok(&event)?,
                    Agent::Opencode => crate::compact::opencode(&event)?,
                    _ => return None,
                };
                return Some(compact_reply(agent, &event, compacted, started));
            }
            let (response, outcome) = if let Some(reply) = rewrite_reply(agent, &event, self_exe) {
                (Some(reply), "rewrite")
            } else if let Some(reply) = strict_reply(agent, &event) {
                (Some(reply), "redirect")
            } else {
                (None, passthrough(agent, &event)?)
            };
            let (response, outcome) = noted(agent, &event, response, outcome);
            if let Some(cwd) = checked_cwd(&event) {
                crate::stats::hook(spec(agent).name, outcome, started.elapsed(), cwd, None);
            }
            response
        });
    if let Some(response) = rewritten {
        println!("{response}");
    }
    Ok(())
}

/// The reply with a note for a model that asks for one step per reply, or that has not read the
/// guide (see `steps`).
fn noted(
    agent: Agent,
    event: &Value,
    reply: Option<Value>,
    outcome: &'static str,
) -> (Option<Value>, &'static str) {
    // Denied calls already carry a reason. The note needs a file, so it follows the choice about
    // statistics, and it is advice, so it follows the one about redirects.
    if !matches!(agent, Agent::Claude | Agent::Codex)
        || outcome == "redirect"
        || crate::stats::opted_out()
        || !strict_enabled()
    {
        return (reply, outcome);
    }
    let Some(session) = event["session_id"].as_str() else {
        return (reply, outcome);
    };
    // A subagent has its own conversation under the session of its parent.
    let session = format!(
        "{session}{}",
        event["agent_id"].as_str().unwrap_or_default()
    );
    let single = match event["tool_input"]["command"].as_str() {
        Some(command) => single_step(command, runs_powershell(agent, event)),
        None => event["tool_name"] == "Grep",
    };
    // Codex does not say that a changed command may carry a note, so that call does not count.
    if agent == Agent::Codex && reply.is_some() {
        return (reply, outcome);
    }
    // Codex models rarely join steps on their own, so they read it with the first single one.
    let steps = if agent == Agent::Codex { 1 } else { 2 };
    let plain = agent == Agent::Claude
        && reply.is_none()
        && event["tool_input"]["command"]
            .as_str()
            .is_some_and(reads_with_shell_tools);
    let call = crate::steps::call(&session, single, plain, steps);
    // Claude Code starts these two without the user's `CLAUDE.md`, which holds the guide.
    let unguided = agent == Agent::Claude
        && matches!(event["agent_type"].as_str(), Some("Explore" | "Plan"))
        && !event["tool_input"]["command"]
            .as_str()
            .is_some_and(|command| command.contains("bykit"));
    let (note, outcome) = match call {
        crate::steps::Call { first: true, .. } if unguided => (crate::steps::GUIDE, "guide_note"),
        crate::steps::Call { reads: true, .. } => (crate::steps::READS, "reads_note"),
        crate::steps::Call { due: true, .. } => (crate::steps::NOTE, "join_note"),
        _ => return (reply, outcome),
    };
    let mut reply =
        reply.unwrap_or_else(|| json!({"hookSpecificOutput": {"hookEventName": "PreToolUse"}}));
    reply["hookSpecificOutput"]["additionalContext"] = note.into();
    (Some(reply), outcome)
}

/// Whether a step of the command only shows files to the model in a way `bykit read` and
/// `bykit find` cover. It decides about a note, never about running or changing the command.
fn reads_with_shell_tools(command: &str) -> bool {
    // A here-document is work, and its body is not shell. Who uses bykit needs no note.
    if command.len() > 16 * 1024 || command.contains("<<") || command.contains("bykit") {
        return false;
    }
    shell_steps(command).iter().any(|step| {
        // Text after a pipe comes from a program, not from a file.
        let first = step.split('|').next().unwrap_or(step);
        let mut words = first
            .split_whitespace()
            .skip_while(|word| matches!(*word, "do" | "then" | "else" | "{" | "(" | "!"));
        let tool = words.next().unwrap_or_default();
        let (flags, files): (Vec<&str>, Vec<&str>) = words
            .filter(|word| !word.starts_with("2>"))
            .partition(|word| word.starts_with('-'));
        // `head -n 5` names no file.
        let files = files
            .iter()
            .filter(|word| !word.bytes().all(|byte| byte.is_ascii_digit()))
            .count();
        let short = |letters: &[char]| {
            flags
                .iter()
                .any(|flag| !flag.starts_with("--") && flag.contains(letters))
        };
        let writes = step.replace("2>&1", "").replace("2>/dev/null", "");
        !writes.contains('>')
            && match head_word(tool) {
                "cat" | "nl" | "Get-Content" => files > 0,
                "head" | "tail" => files > 0 && !short(&['f', 'F']),
                "sed" => files > 1 && short(&['n']) && !short(&['i']),
                "rg" => files > 0 && !short(&['q']),
                "grep" => (files > 1 || short(&['r', 'R'])) && !short(&['q']),
                _ => false,
            }
    })
}

/// The steps of a script with every quoted text shortened to `''`, so that its spaces, pipes and
/// `>` do not count. Pipes stay inside their step.
fn shell_steps(command: &str) -> Vec<String> {
    let mut steps = vec![String::new()];
    let mut quote = None;
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        let step = steps.last_mut().expect("starts with one step");
        match (quote, c) {
            (Some('"') | None, '\\') => {
                // A Windows path or an escaped character: neither ends anything.
                chars.next();
                if quote.is_none() {
                    step.push('_');
                }
            }
            (Some(open), _) => {
                if c == open {
                    quote = None;
                }
            }
            (None, '\'' | '"') => {
                quote = Some(c);
                step.push_str("''");
            }
            (None, ';' | '\n' | '\r') => steps.push(String::new()),
            // `2>&1` holds an `&` that ends nothing.
            (None, '&') if step.ends_with('>') => step.push(c),
            (None, '&') => steps.push(String::new()),
            (None, '|') if chars.peek() == Some(&'|') => {
                chars.next();
                steps.push(String::new());
            }
            (None, _) => step.push(c),
        }
    }
    steps
}

/// One read, search, edit or test, with nothing joined to it. A pipe is still one step.
fn single_step(command: &str, powershell: bool) -> bool {
    let command = parse_cd_prefix(command, powershell).map_or(command, |(_, _, rest)| rest);
    let first = command.split(" | ").next().unwrap_or(command).trim();
    !command.contains("&&")
        && !unquoted_operator(command, &[';', '\r', '\n'])
        && !matches!(
            classify_command(first, powershell),
            "pass_compound" | "pass_other"
        )
}

/// Shorter output for the model after a call. Only a change is logged.
fn compact_reply(
    agent: Agent,
    event: &Value,
    compacted: crate::compact::Compacted,
    started: std::time::Instant,
) -> Value {
    if let Some(cwd) = checked_cwd(event) {
        let sizes = Some((compacted.raw, compacted.shown));
        let name = spec(agent).name;
        crate::stats::hook(name, "compact_output", started.elapsed(), cwd, sizes);
    }
    compacted.reply
}

/// What `bykit hook <agent>` says to a person at a terminal.
fn typed(agent: Agent) -> crate::Error {
    let name = spec(agent).name;
    input(format!(
        "bykit hook {name} reads a hook event from the agent on stdin; \
         to install the hook, run: bykit hook install --agent {name}"
    ))
}

/// Grok's own event in the field names of Claude Code's protocol, which the rest of this file reads.
fn grok_event(mut event: Value) -> Option<Value> {
    let Some(name) = event["toolName"].as_str() else {
        return Some(event);
    };
    // `updatedInput` replaces the whole input, so a shortened copy must never be sent back.
    if event["toolInputTruncated"] == true {
        return None;
    }
    let name = match name {
        "run_terminal_command" | "run_terminal_cmd" => "Bash",
        other => other,
    }
    .to_owned();
    let input = event["toolInput"].take();
    if event["hook_event_name"].is_null() && event["hookEventName"] == "pre_tool_use" {
        event["hook_event_name"] = "PreToolUse".into();
    }
    event["tool_name"] = name.into();
    event["tool_input"] = input;
    Some(event)
}

/// OpenCode 1 calls its shell tool `bash`, OpenCode 2 `shell`.
fn opencode_shell(event: &Value) -> bool {
    event["tool"] == "bash" || event["tool"] == "shell"
}

/// The shell that runs the command, as far as the event or the host tells.
fn runs_powershell(agent: Agent, event: &Value) -> bool {
    match agent {
        Agent::Opencode => matches!(event["shell"].as_str(), Some("pwsh" | "powershell")),
        Agent::Codex | Agent::Grok | Agent::Antigravity => cfg!(windows),
        _ => event["tool_name"] == "PowerShell",
    }
}

/// Classify potential coverage gaps, never assume a passthrough could safely be rewritten.
fn passthrough(agent: Agent, event: &Value) -> Option<&'static str> {
    let command = match agent {
        Agent::Opencode if opencode_shell(event) => event["command"].as_str()?,
        Agent::Gemini
            if event["hook_event_name"] == "BeforeTool"
                && event["tool_name"] == "run_shell_command" =>
        {
            event["tool_input"]["command"].as_str()?
        }
        Agent::Claude
            if event["hook_event_name"] == "PreToolUse" && event["tool_name"] == "Grep" =>
        {
            return Some("pass_search")
        }
        _ if event["hook_event_name"] == "PreToolUse" && shell_tool(agent, event) => {
            event["tool_input"]["command"].as_str()?
        }
        _ => return None,
    };
    // Classify the actual invocation even when cd leaves the allowed rewrite
    // root. This is telemetry only. Never use it to authorize a rewrite.
    Some(classify_command(command, runs_powershell(agent, event)))
}

fn classify_command(command: &str, powershell: bool) -> &'static str {
    let command = parse_cd_prefix(command, powershell).map_or(command, |(_, _, rest)| rest);
    if matches!(head_word(command), "for" | "while" | "until" | "foreach")
        || unquoted_operator(command, &[';', '|', '&', '<', '>', '\r', '\n'])
    {
        return "pass_compound";
    }
    match head_word(command) {
        "cat" | "head" | "tail" | "sed" | "Get-Content" => "pass_read",
        "grep" | "rg" => "pass_search",
        "git" if command.split_whitespace().nth(1) == Some("diff") => "pass_diff",
        "cargo" | "npm" | "pnpm" | "yarn" | "go"
            if command.split_whitespace().nth(1) == Some("test") =>
        {
            "pass_test"
        }
        "node" if command.split_whitespace().nth(1) == Some("--test") => "pass_test",
        "pytest" | "vitest" | "jest" => "pass_test",
        "bykit" => "already_bykit",
        _ => "pass_other",
    }
}

/// Antigravity merges `overwrite` into the existing arguments. Never approve a
/// call, change the tool name, or replace a native read required before editing.
fn antigravity_reply(event: &Value, self_exe: bool, started: std::time::Instant) -> Option<Value> {
    let cwd = checked_cwd(event)?;
    if event["hookEventName"] == "SessionStart" {
        if crate::config::host_guided() {
            return None;
        }
        // The shared CLI card already lives in GEMINI.md. Only add the
        // Antigravity-specific field reminder that avoids schema file lookups.
        let hint = r#"Use bykit CLI without discovery. Every reply rereads the whole conversation: join steps that do not need each other's result in one run_command: bykit read A B; bykit find X DIR; bykit run -- TEST. Reuse results."#;
        return Some(json!({"injectSteps":[{"systemMessage":{"systemMessage":hint}}]}));
    }
    if event["hookEventName"] != "PreToolUse" || event["toolCall"]["name"] != "run_command" {
        return None;
    }
    let args = &event["toolCall"]["args"];
    if restricted_scope(args)
        || args.as_object()?.keys().any(|key| {
            !matches!(
                key.as_str(),
                "CommandLine"
                    | "WaitMsBeforeAsync"
                    | "IsDaemon"
                    | "BypassSandbox"
                    | "NotificationTimeoutSeconds"
                    | "toolSummary"
            )
        })
        || ["IsDaemon", "BypassSandbox"]
            .iter()
            .any(|key| args.get(key).is_some_and(|v| v != false))
    {
        return None;
    }
    let raw = args["CommandLine"].as_str()?;
    let (response, outcome) =
        if let Some(command) = rewrite(raw, cwd, cfg!(windows), None, self_exe) {
            (
                Some(json!({"overwrite":{"CommandLine":command}})),
                "rewrite",
            )
        } else if let Some(reason) = strict_enabled().then(|| strict_redirect(raw)).flatten() {
            (Some(json!({"decision":"deny","reason":reason})), "redirect")
        } else {
            (None, classify_command(raw, cfg!(windows)))
        };
    crate::stats::hook("antigravity", outcome, started.elapsed(), cwd, None);
    response
}

/// Hosts that adopted Claude Code's protocol also name the shell tool `bash` or `shell`.
fn shell_tool(agent: Agent, event: &Value) -> bool {
    match agent {
        Agent::Claude => matches!(event["tool_name"].as_str(), Some("Bash" | "PowerShell")),
        _ => ["Bash", "bash", "shell"]
            .iter()
            .any(|name| event["tool_name"] == *name),
    }
}

fn rewrite_reply(agent: Agent, event: &Value, self_exe: bool) -> Option<Value> {
    // In auto mode, Claude Code has reviewed the command before the hook runs, and can deny
    // one that the hook changed: a lost reply.
    if agent == Agent::Claude && event["permission_mode"] == "auto" {
        return None;
    }
    let cwd = checked_cwd(event)?;
    match agent {
        Agent::Opencode => {
            if !opencode_shell(event) || event["shell"] == "cmd" {
                return None;
            }
            let powershell = runs_powershell(agent, event);
            let command = rewrite(event["command"].as_str()?, cwd, powershell, None, self_exe)?;
            // A quoted program path is a call in bash and only a string in PowerShell.
            if event["tool"] == "shell" && event["shell"].is_null() && command.starts_with('"') {
                return None;
            }
            Some(json!({ "command": command }))
        }
        Agent::Gemini => {
            if event["hook_event_name"] != "BeforeTool" || event["tool_name"] != "run_shell_command"
            {
                return None;
            }
            let mut input = event["tool_input"].as_object()?.clone();
            let command = rewrite(input.get("command")?.as_str()?, cwd, false, None, self_exe)?;
            input.insert("command".into(), command.into());
            Some(json!({"hookSpecificOutput":{"hookEventName":"BeforeTool","tool_input":input}}))
        }
        _ => {
            // Claude Code and the hosts that adopted its PreToolUse protocol.
            if event["hook_event_name"] != "PreToolUse" || !shell_tool(agent, event) {
                return None;
            }
            let mut input = event["tool_input"].as_object()?.clone();
            // Only explicit cmdlet forms get PowerShell parsing; POSIX commands keep their
            // strict word grammar.
            let powershell = runs_powershell(agent, event);
            let timeout = matches!(agent, Agent::Claude)
                .then(|| input.get("timeout").and_then(Value::as_u64))
                .flatten();
            let raw = input.get("command")?.as_str()?;
            let command = if agent == Agent::Claude && event["tool_name"] == "PowerShell" {
                rewrite_claude_powershell(raw, cwd, timeout, self_exe)?
            } else {
                rewrite(raw, cwd, powershell, timeout, self_exe)?
            };
            input.insert("command".into(), command.into());
            // The full input object preserves fields like timeout.
            let mut output = json!({"hookEventName":"PreToolUse","updatedInput":input});
            // Codex accepts `updatedInput` only next to `permissionDecision: "allow"`: any other
            // shape fails the hook run and the original command runs. The other hosts take the
            // rewrite alone, which leaves approval to them.
            if agent == Agent::Codex {
                output["permissionDecision"] = "allow".into();
            }
            Some(json!({"hookSpecificOutput": output}))
        }
    }
}

/// Denies an unambiguous read-only anti-pattern with a reason that names the Bykit tool to use
/// instead. On by default; `BYKIT_HOOK_STRICT=0` turns it off.
fn strict_reply(agent: Agent, event: &Value) -> Option<Value> {
    if !strict_enabled() {
        return None;
    }
    match agent {
        Agent::Opencode => {
            if !opencode_shell(event) {
                return None;
            }
            let reason = strict_redirect(event["command"].as_str()?)?;
            Some(json!({ "deny": reason }))
        }
        Agent::Gemini => {
            if event["hook_event_name"] != "BeforeTool" || event["tool_name"] != "run_shell_command"
            {
                return None;
            }
            let reason = strict_redirect(event["tool_input"]["command"].as_str()?)?;
            Some(json!({"decision": "deny", "reason": reason}))
        }
        _ => {
            if event["hook_event_name"] != "PreToolUse" {
                return None;
            }
            let reason = if agent == Agent::Claude && event["tool_name"] == "Grep" {
                claude_grep_redirect(&event["tool_input"])?
            } else if shell_tool(agent, event) && event["tool_name"] != "PowerShell" {
                strict_redirect(event["tool_input"]["command"].as_str()?)?.to_owned()
            } else {
                return None;
            };
            Some(json!({"hookSpecificOutput":{
                "hookEventName": "PreToolUse",
                "permissionDecision": "deny",
                "permissionDecisionReason": reason,
            }}))
        }
    }
}

fn strict_enabled() -> bool {
    !std::env::var("BYKIT_HOOK_STRICT").is_ok_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "0" | "false" | "no" | "off"
        )
    })
}

fn claude_grep_redirect(input: &Value) -> Option<String> {
    let input = input.as_object()?;
    if input.keys().any(|key| {
        !matches!(
            key.as_str(),
            "pattern" | "path" | "output_mode" | "-i" | "multiline"
        )
    }) || ["-i", "multiline"].iter().any(|key| {
        input
            .get(*key)
            .is_some_and(|value| value.as_bool() != Some(false))
    }) || input
        .get("output_mode")
        .is_some_and(|mode| mode != "files_with_matches")
    {
        return None;
    }
    let pattern = input.get("pattern")?.as_str()?;
    if pattern.is_empty() || pattern.len() > 4096 || pattern.chars().any(char::is_control) {
        return None;
    }
    regex::Regex::new(pattern).ok()?;
    let mut request = json!({"pattern": pattern, "files": true});
    if let Some(path) = input.get("path") {
        let path = path
            .as_str()
            .filter(|path| !path.is_empty() && !path.starts_with('-'))?;
        request["paths"] = json!([path]);
    }
    Some(format!(
        "bykit: Use loaded bykit_find with {request} or bykit_batch with cmd=\"find\" and those fields in requests. If neither is loaded, quote each argument in `bykit find --files -e PATTERN -- PATH`. (Set BYKIT_HOOK_STRICT=0 to bypass.)"
    ))
}
const STRICT_SQL: &str = "bykit: Combine totals in `bykit sql DB 'SELECT ...'` (CSV/JSONL FROM data) or loaded bykit_sql. For SQLite use --discover for columns and sampled labels, --schema for definitions only. Quote paths. (Set BYKIT_HOOK_STRICT=0 to bypass.)";
const STRICT_AWK: &str = "bykit: For CSV/JSONL use `bykit sql FILE 'SELECT ... FROM data'` or already loaded bykit_sql. Quote paths. (Set BYKIT_HOOK_STRICT=0 to bypass.)";

/// Commands a read-only pipeline may pass output through.
const STRICT_FILTERS: &[&str] = &[
    "head", "tail", "wc", "grep", "sort", "uniq", "cut", "column", "cat", "nl",
];

/// Redirect only standalone read-only data queries. Leave compound scripts untouched.
fn strict_redirect(command: &str) -> Option<&'static str> {
    let command = command.trim();
    if command.is_empty() || command.len() > 16 * 1024 || has_write_signal(command) {
        return None;
    }
    let body = strip_loose_cd(command)?;
    if command.contains("<<") {
        return None;
    }
    let segments = pipe_segments(body)?;
    // Every stage but the one that queries must be a plain line filter. `awk` may also read
    // its input from a `cat`/`head` stage before it.
    let query = segments
        .iter()
        .position(|segment| !STRICT_FILTERS.contains(&head_word(segment)))?;
    if segments[query + 1..]
        .iter()
        .any(|segment| !STRICT_FILTERS.contains(&head_word(segment)))
    {
        return None;
    }
    let stage = segments[query];
    let data_file = |exts: &str| {
        regex::Regex::new(&format!(r#"[\w\-/\\]\.({exts})(['"\s)]|$)"#))
            .is_ok_and(|re| segments.iter().any(|segment| re.is_match(segment)))
    };
    match head_word(stage) {
        "sqlite3" if query == 0 && data_file("db|sqlite|sqlite3|db3") => Some(STRICT_SQL),
        "python" | "python3" | "py"
            if query == 0 && python_inline(stage).is_some_and(reads_data_in_python) =>
        {
            Some(STRICT_SQL)
        }
        "awk" | "gawk" | "mawk" => {
            let program = stage;
            let print_redirect = regex::Regex::new(r"\bprintf?\b[^;}\n]*>").ok()?;
            if program.contains('|')
                || program.contains("system(")
                || program.contains("getline")
                || print_redirect.is_match(program)
            {
                return None;
            }
            data_file("csv|jsonl|ndjson").then_some(STRICT_AWK)
        }
        _ => None,
    }
}

/// The first word of a shell segment, without a Windows `.exe` suffix.
fn head_word(segment: &str) -> &str {
    let word = segment.split_whitespace().next().unwrap_or("");
    word.strip_suffix(".exe").unwrap_or(word)
}

/// Drops a leading `cd <dir> &&`, refusing a directory with shell syntax.
fn strip_loose_cd(command: &str) -> Option<&str> {
    let Some(rest) = command.strip_prefix("cd ") else {
        return Some(command);
    };
    let (dir, after) = rest.split_once("&&")?;
    let dir = dir.trim();
    (!dir.is_empty() && !dir.contains([';', '|', '&', '<', '>', '`', '$', '\n']))
        .then(|| after.trim())
        .filter(|after| !after.is_empty())
}

/// Any sign the command writes, deletes, installs, commits or runs something unproven.
fn has_write_signal(command: &str) -> bool {
    let mut text = command.to_owned();
    for benign in [
        "2>&1",
        "1>&2",
        ">&2",
        "2>/dev/null",
        "2> /dev/null",
        "2>nul",
        "2>NUL",
    ] {
        text = text.replace(benign, " ");
    }
    // A heredoc body is stdin text, not shell; only its command line can redirect.
    let shell_text = if text.contains("<<") {
        text.lines().next().unwrap_or("")
    } else {
        &text
    };
    if unquoted_redirect(shell_text) {
        return true;
    }
    const SUBSTRINGS: &[&str] = &[
        "sed -i",
        ".write(",
        ".writelines(",
        "write_text(",
        "write_bytes(",
        "os.system",
        "os.popen",
        "subprocess",
        "shutil",
        "os.remove",
        "os.unlink",
        "os.rename",
        "os.replace",
        "os.makedirs",
        "os.mkdir",
        ".unlink(",
        ".rename(",
        ".mkdir(",
        ".touch(",
        ".to_csv(",
        ".to_json(",
        ".to_sql(",
        ".to_parquet(",
        ".to_excel(",
        ".commit(",
        "executescript",
        "json.dump(",
        "pickle.dump",
        "exec(",
        "eval(",
        "urllib",
        "requests.",
        "-init",
        "-cmd",
    ];
    if SUBSTRINGS.iter().any(|needle| text.contains(needle)) {
        return true;
    }
    const PATTERNS: &[&str] = &[
        // `open(..., 'w')`, `'a'`, `'x'`, `'r+'`, `"wb"` and keyword modes.
        r#"open\([^)]*(['"][rbt]*[wax+][rbtwax+]*['"]|mode\s*=)"#,
        r"(?i)\b(insert|update|delete|drop|alter|create|replace|attach|detach|vacuum|reindex|truncate|pragma)\s",
        r#"(^|[\s'";])\.(import|output|once|save|backup|restore|clone|shell|system|read|excel|load|open|cd)\b"#,
        r"(^|[\s;&|(`])(rm|mv|cp|mkdir|rmdir|touch|chmod|chown|ln|dd|truncate|tee|curl|wget|install)(\s|$)",
        r"\bgit\s+(commit|checkout|add|push|pull|reset|rebase|merge|stash|restore|clean|rm|mv|switch|apply|cherry-pick|tag|branch)\b",
        r"\b(npm|pnpm|yarn|bun)\s+(install|i|ci|add|remove|uninstall|update|publish|link)\b",
        r"\bpip3?\s+install\b",
        r"\bcargo(\s|$)",
    ];
    PATTERNS
        .iter()
        .any(|pattern| regex::Regex::new(pattern).is_ok_and(|re| re.is_match(&text)))
}

/// A `>` outside quotes, or an unclosed quote.
fn unquoted_redirect(text: &str) -> bool {
    unquoted_operator(text, &['>'])
}

// Unknown quoting is treated conservatively. The telemetry caller never grants a rewrite.
fn unquoted_operator(text: &str, operators: &[char]) -> bool {
    let mut quote = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if q == '"' && c == '\\' {
                    chars.next();
                } else if c == q {
                    quote = None;
                }
            }
            None => match c {
                '\\' => {
                    chars.next();
                }
                '\'' | '"' => quote = Some(c),
                op if operators.contains(&op) => return true,
                _ => {}
            },
        }
    }
    quote.is_some()
}

/// Splits on unquoted `|`, refusing `||`, `|&`, `;`, `&`, newlines, backquotes, `$(`, `<(`
/// and backslashes outside quotes, and unclosed quotes.
fn pipe_segments(command: &str) -> Option<Vec<&str>> {
    let mut quote = None;
    let mut segments = Vec::new();
    let mut start = 0;
    let mut chars = command.char_indices().peekable();
    while let Some((index, c)) = chars.next() {
        if let Some(q) = quote {
            if q == '"' && c == '\\' {
                chars.next();
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' => quote = Some(c),
            '|' => {
                if matches!(chars.peek(), Some(&(_, '|' | '&'))) {
                    return None;
                }
                segments.push(command[start..index].trim());
                start = index + 1;
            }
            ';' | '&' | '\n' | '\r' | '`' | '\\' => return None,
            '$' | '<' if matches!(chars.peek(), Some(&(_, '('))) => return None,
            _ => {}
        }
    }
    if quote.is_some() {
        return None;
    }
    segments.push(command[start..].trim());
    (!segments.iter().any(|segment| segment.is_empty())).then_some(segments)
}

/// The code of `python -c '<code>'` (optionally with flags such as `-u` before `-c`).
fn python_inline(segment: &str) -> Option<&str> {
    let after = segment.split_once(" -c ")?.1.trim_start();
    let q = after.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let end = after[1..].find(q)? + 1;
    Some(&after[1..end])
}

/// Python code that reads a SQLite, CSV or JSONL file named in a string literal.
fn reads_data_in_python(code: &str) -> bool {
    let module = regex::Regex::new(
        r"\bsqlite3\b|\bcsv\.|DictReader|\bjson\.loads?\b|read_csv|read_json|\bpandas\b|\bpd\.",
    );
    let file = regex::Regex::new(r#"['"][^'"\n]*\.(db|sqlite|sqlite3|db3|csv|jsonl|ndjson)['"]"#);
    matches!((module, file), (Ok(module), Ok(file)) if module.is_match(code) && file.is_match(code))
}

fn restricted_scope(value: &Value) -> bool {
    [
        "permission_mode",
        "permissionMode",
        "approval_mode",
        "approvalMode",
        "mode",
    ]
    .iter()
    .any(|field| {
        value[field]
            .as_str()
            .is_some_and(|mode| mode.eq_ignore_ascii_case("plan"))
    }) || value["dangerouslyDisableSandbox"] == true
        || value["dangerously_disable_sandbox"] == true
        || value["sandbox"] == false
        || value["sandbox_permissions"] == "require_escalated"
        || ["sandbox_mode", "sandboxMode"].iter().any(|field| {
            matches!(
                value[field].as_str(),
                Some("danger-full-access" | "disabled")
            )
        })
}

fn checked_cwd(event: &Value) -> Option<&Path> {
    let input = &event["tool_input"];
    if restricted_scope(event) || restricted_scope(input) {
        return None;
    }
    let cwd = Path::new(event["cwd"].as_str()?);
    if !cwd.is_absolute() {
        return None;
    }
    // Validate the same directory the shell will use for the unchanged arguments.
    // Gemini's dir_path is relative to its workspace; a different directory,
    // even one the event legitimately names, falls outside this rewrite's proof.
    for value in [
        &event["workdir"],
        &event["dir_path"],
        &input["cwd"],
        &input["workdir"],
        &input["dir_path"],
    ] {
        if value.is_null() {
            continue;
        }
        let path = Path::new(value.as_str()?);
        if path.as_os_str().is_empty() || (path.has_root() && !path.is_absolute()) {
            return None;
        }
        if !path.is_absolute() && matches!(path.components().next(), Some(Component::Prefix(_))) {
            return None;
        }
        let resolved = cwd.join(path);
        if resolved != cwd && resolved.canonicalize().ok()? != cwd.canonicalize().ok()? {
            return None;
        }
    }
    Some(cwd)
}

/// A literal token and its original spelling for re-emission.
type Word<'a> = (&'a str, &'a str);

/// `powershell` is the host shell; `cmdlet` selects the strict grammar of cmdlet forms.
fn literal_words(mut command: &str, powershell: bool, cmdlet: bool) -> Option<Vec<Word<'_>>> {
    let mut words = Vec::new();
    let allow = |byte: u8| {
        byte.is_ascii_alphanumeric() || b"_./:,-".contains(&byte) || (cmdlet && byte == b'\\')
    };
    // PowerShell also ends strings at typographic quotes; refuse them in every shell.
    let smart = |c: char| matches!(c, '\u{2018}'..='\u{201E}');
    loop {
        command = command.trim_start_matches([' ', '\t']);
        let Some(first) = command.as_bytes().first().copied() else {
            return Some(words);
        };
        let (literal, consumed) = if matches!(first, b'\'' | b'"') {
            let end = command[1..].find(char::from(first))? + 1;
            let literal = &command[1..end];
            let safe = if cmdlet {
                literal.bytes().all(|byte| allow(byte) || byte == b' ')
            } else if first == b'\'' {
                !literal.chars().any(|c| c.is_control() || smart(c))
            } else {
                // `$`, backquote and backslash expand or escape inside double quotes.
                !literal
                    .chars()
                    .any(|c| c.is_control() || smart(c) || matches!(c, '$' | '`' | '\\'))
            };
            if literal.is_empty() || !safe {
                return None;
            }
            (literal, end + 1)
        } else {
            let mut quoted_flag_eq = None;
            if !cmdlet && command.starts_with("--") {
                let prefix_end = command
                    .find([' ', '\t', '=', '\'', '"'])
                    .unwrap_or(command.len());
                if command.as_bytes().get(prefix_end) == Some(&b'=') {
                    let flag = &command[..prefix_end];
                    let after_eq = &command[prefix_end + 1..];
                    if let Some(&q) = after_eq
                        .as_bytes()
                        .first()
                        .filter(|&&b| matches!(b, b'\'' | b'"'))
                    {
                        let end = after_eq[1..].find(char::from(q))? + 1;
                        let val = &after_eq[1..end];
                        let safe = if q == b'\'' {
                            !val.chars().any(|c| c.is_control() || smart(c))
                        } else {
                            !val.chars().any(|c| {
                                c.is_control() || smart(c) || matches!(c, '$' | '`' | '\\')
                            })
                        };
                        if flag.len() <= 2
                            || !flag.bytes().all(allow)
                            || (powershell && flag.contains(','))
                            || val.is_empty()
                            || !safe
                        {
                            return None;
                        }
                        let consumed = prefix_end + 1 + end + 1;
                        quoted_flag_eq = Some((&command[..consumed], consumed));
                    }
                }
            }
            if let Some((literal, consumed)) = quoted_flag_eq {
                (literal, consumed)
            } else {
                let end = command.find([' ', '\t']).unwrap_or(command.len());
                let literal = &command[..end];
                let allow_word = |word: &str| {
                    !word.starts_with('~')
                        && !word.contains(":~")
                        && !word.contains("=~")
                        && word.bytes().all(|b| allow(b) || (!cmdlet && b == b'~'))
                };
                let ok = allow_word(literal)
                    || (!cmdlet
                        && literal.starts_with("--")
                        && literal.split_once('=').is_some_and(|(flag, val)| {
                            !val.is_empty() && flag.bytes().all(allow) && allow_word(val)
                        }));
                if !ok || (powershell && literal.contains(',')) {
                    return None;
                }
                (literal, end)
            }
        };
        let (original, rest) = command.split_at(consumed);
        if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
            return None;
        }
        words.push((literal, original));
        command = rest;
    }
}

/// Whether `path` is a file with a NUL byte in its first 64 KB, except UTF-16 with its mark.
fn starts_binary(path: &Path) -> bool {
    let mut bytes = Vec::new();
    path.is_file()
        && fs::File::open(path)
            .is_ok_and(|file| file.take(64 * 1024).read_to_end(&mut bytes).is_ok())
        && bytes.contains(&0)
        && !bytes.starts_with(b"\xff\xfe")
        && !bytes.starts_with(b"\xfe\xff")
}

fn plain_text(cwd: &Path, path: &str) -> bool {
    if path.starts_with('-') || path.contains(':') {
        return false;
    }
    let mut candidate = cwd.to_path_buf();
    for component in Path::new(path).components() {
        match component {
            Component::CurDir => continue,
            Component::Normal(part) => candidate.push(part),
            _ => return false,
        }
        if !fs::symlink_metadata(&candidate)
            .is_ok_and(|meta| !(meta.is_symlink() || (!meta.is_dir() && !meta.is_file())))
        {
            return false;
        }
    }
    // Keep hook work bounded and refuse inputs whose decoding or binary search differs.
    const MAX_TEXT: u64 = 256 * 1024;
    if !fs::metadata(&candidate).is_ok_and(|meta| meta.is_file() && meta.len() <= MAX_TEXT) {
        return false;
    }
    let mut bytes = Vec::new();
    fs::File::open(candidate).is_ok_and(|file| {
        file.take(MAX_TEXT + 1).read_to_end(&mut bytes).is_ok()
            && bytes.len() as u64 <= MAX_TEXT
            && !bytes.contains(&0)
            && !bytes.starts_with(b"\xef\xbb\xbf")
            && std::str::from_utf8(&bytes).is_ok()
    })
}

fn positive(word: &str) -> Option<usize> {
    word.parse().ok().filter(|n| *n > 0)
}

fn positive_digits(word: &str) -> Option<usize> {
    (!word.is_empty() && word.bytes().all(|b| b.is_ascii_digit()))
        .then(|| positive(word))
        .flatten()
}

fn unquote_word(word: &str) -> &str {
    if word.len() >= 2
        && ((word.starts_with('\'') && word.ends_with('\''))
            || (word.starts_with('"') && word.ends_with('"')))
    {
        &word[1..word.len() - 1]
    } else {
        word
    }
}

/// Only flags with matching find semantics; reject stdin, unknown flags and conflicts.
fn rewrite_rg(parsed: &[Word<'_>], cwd: &Path, max: Option<usize>) -> Option<String> {
    let mut flags: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut pattern = None;
    let mut paths = Vec::new();
    let (mut index, mut positional, mut files, mut count, mut context) =
        (1, false, false, false, false);
    while index < parsed.len() {
        let (word, original) = parsed[index];
        if !positional && word == "--" {
            positional = true;
        } else if !positional && word.starts_with("--") {
            if let Some((flag, val)) = word.split_once('=') {
                if !original.starts_with("--") {
                    return None;
                }
                let (_, val_orig) = original.split_once('=')?;
                let val_lit = unquote_word(val_orig);
                match flag {
                    "--glob" | "--type" => {
                        if val_lit.is_empty() || val_lit.starts_with('-') {
                            return None;
                        }
                        flags.push(flag.to_owned());
                        flags.push(val_orig.to_owned());
                    }
                    "--context" | "--after-context" | "--before-context" => {
                        let key = match flag {
                            "--context" => "C",
                            "--after-context" => "A",
                            "--before-context" => "B",
                            _ => unreachable!(),
                        };
                        if !seen.insert(key) {
                            return None;
                        }
                        context = true;
                        let n = context_count(val)?;
                        flags.push(flag.to_owned());
                        flags.push(n.to_owned());
                    }
                    _ => return None,
                }
            } else {
                let key = match word {
                    "--line-number" => "n",
                    "--ignore-case" => "i",
                    "--fixed-strings" => "F",
                    "--files-with-matches" => "l",
                    "--count" => "c",
                    "--context" => "C",
                    "--after-context" => "A",
                    "--before-context" => "B",
                    _ => "",
                };
                if !key.is_empty() && !seen.insert(key) {
                    return None;
                }
                match word {
                    "--line-number" | "--ignore-case" | "--fixed-strings" => {
                        flags.push(original.to_owned());
                    }
                    "--files-with-matches" => {
                        files = true;
                        flags.push("--files".to_owned());
                    }
                    "--count" => {
                        count = true;
                        flags.push("--count".to_owned());
                    }
                    "--glob" | "--type" | "--context" | "--after-context" | "--before-context" => {
                        index += 1;
                        let (value, spelling) = *parsed.get(index)?;
                        if matches!(word, "--context" | "--after-context" | "--before-context") {
                            context = true;
                            if value.parse::<u8>().ok()? > 20 {
                                return None;
                            }
                        } else if value.starts_with('-') {
                            return None;
                        }
                        flags.push(original.to_owned());
                        flags.push(spelling.to_owned());
                    }
                    _ => return None,
                }
            }
        } else if !positional && word.starts_with('-') && word.len() > 1 {
            if original != word {
                return None;
            }
            let short = &word[1..];
            for (offset, ch) in short.char_indices() {
                match ch {
                    'n' | 'i' | 'F' => {
                        let key = match ch {
                            'n' => "n",
                            'i' => "i",
                            'F' => "F",
                            _ => unreachable!(),
                        };
                        if !seen.insert(key) {
                            return None;
                        }
                        flags.push(format!("-{ch}"));
                    }
                    'l' => {
                        if !seen.insert("l") {
                            return None;
                        }
                        files = true;
                        flags.push("--files".to_owned());
                    }
                    'c' => {
                        if !seen.insert("c") {
                            return None;
                        }
                        count = true;
                        flags.push("--count".to_owned());
                    }
                    'g' | 't' => {
                        let rest = &short[offset + ch.len_utf8()..];
                        if !rest.is_empty() {
                            return None;
                        }
                        index += 1;
                        let (value, spelling) = *parsed.get(index)?;
                        if value.starts_with('-') {
                            return None;
                        }
                        flags.push(format!("-{ch}"));
                        flags.push(spelling.to_owned());
                        break;
                    }
                    'C' | 'A' | 'B' => {
                        let key = match ch {
                            'C' => "C",
                            'A' => "A",
                            'B' => "B",
                            _ => unreachable!(),
                        };
                        if !seen.insert(key) {
                            return None;
                        }
                        context = true;
                        let rest = &short[offset + ch.len_utf8()..];
                        let spelling = if rest.is_empty() {
                            index += 1;
                            let (value, spelling) = *parsed.get(index)?;
                            if value.parse::<u8>().ok()? > 20 {
                                return None;
                            }
                            spelling
                        } else {
                            context_count(rest)?
                        };
                        flags.push(format!("-{ch}"));
                        flags.push(spelling.to_owned());
                        break;
                    }
                    _ => return None,
                }
            }
        } else if !positional && word == "-" {
            return None;
        } else if pattern.is_none() {
            pattern = Some(original);
        } else {
            // `rg` says that a binary file it is given matches; `find` leaves it out.
            if word == "-" || word.contains(['*', '?', '[', ']']) || starts_binary(&cwd.join(word))
            {
                return None;
            }
            paths.push(original);
        }
        index += 1;
    }
    if (files && count) || (context && (files || count)) || (max.is_some() && count) {
        return None;
    }
    let limit_str = max.map(|n| n.to_string());
    // Plain `rg` leaves hidden files out, `find` does not.
    let mut args: Vec<&str> = vec!["bykit find", "--as-rg"];
    args.extend(flags.iter().map(String::as_str));
    if let Some(ref limit) = limit_str {
        args.extend(["--max", limit.as_str()]);
    }
    args.extend(["-e", pattern?, "--"]);
    args.extend(paths);
    Some(args.join(" "))
}

fn context_count(value: &str) -> Option<&str> {
    if !value.is_empty()
        && value.bytes().all(|b| b.is_ascii_digit())
        && value.parse::<u8>().ok()? <= 200
    {
        Some(value)
    } else {
        None
    }
}

/// Whether an extended regex means something else, or nothing, to the Rust regex engine:
/// back references, escapes such as `\d` and `\t` that grep reads as the plain letter,
/// brackets that hold a backslash, a `[` or a set operator, which are literal in grep, a
/// repetition of nothing (`a|*b`, `(?:a)`), a lazy one (`a+?`), braces such as `{,3}` and a
/// `)` without its `(`.
fn ere_differs(pattern: &str) -> bool {
    #[derive(PartialEq)]
    enum Before {
        Nothing,
        Part,
        Repeat,
    }
    let bytes = pattern.as_bytes();
    let mut index = 0;
    let mut before = Before::Nothing;
    let mut open = 0;
    while index < bytes.len() {
        let last = std::mem::replace(&mut before, Before::Part);
        match bytes[index] {
            byte @ (b'(' | b'|' | b'^') => {
                before = Before::Nothing;
                open += usize::from(byte == b'(');
                index += 1;
            }
            // Without its `(`, a `)` stands for itself in grep.
            b')' if open == 0 => return true,
            b')' => {
                open -= 1;
                index += 1;
            }
            byte @ (b'*' | b'+' | b'?' | b'{') => {
                if last == Before::Nothing || last == Before::Repeat && byte == b'?' {
                    return true;
                }
                before = Before::Repeat;
                index += 1;
                if byte == b'{' {
                    let Some(close) = pattern[index..].find('}') else {
                        return true;
                    };
                    let count = &pattern[index..index + close];
                    let (least, most) = count.split_once(',').unwrap_or((count, "0"));
                    let number = |n: &str| n.bytes().all(|b| b.is_ascii_digit()) && n.len() < 4;
                    if least.is_empty() || !number(least) || !number(most) {
                        return true;
                    }
                    index += close + 1;
                }
            }
            b'\\' => {
                let next = bytes.get(index + 1).copied().unwrap_or(b'\\');
                // `` \` `` and `\'` are the ends of the text to grep.
                if matches!(next, b'`' | b'\'')
                    || next.is_ascii_alphanumeric()
                        && !matches!(next, b'w' | b'W' | b's' | b'S' | b'b' | b'B')
                {
                    return true;
                }
                index += 2;
            }
            b'[' => {
                let Some(end) = bracket_end(bytes, index) else {
                    return true;
                };
                index = end;
            }
            _ => index += 1,
        }
    }
    false
}

/// Where the bracket expression that opens at `open` ends, if both engines read it alike.
fn bracket_end(bytes: &[u8], open: usize) -> Option<usize> {
    let mut index = open + 1;
    if bytes.get(index) == Some(&b'^') {
        index += 1;
    }
    let first = index;
    loop {
        match *bytes.get(index)? {
            b']' if index > first => return Some(index + 1),
            b'[' if bytes.get(index + 1) == Some(&b':') => {
                let close = bytes[index + 2..].windows(2).position(|two| two == b":]")?;
                index += close + 4;
            }
            b'\\' | b'[' => return None,
            byte @ (b'&' | b'~' | b'-') if bytes.get(index + 1) == Some(&byte) => return None,
            _ => index += 1,
        }
    }
}

/// Only flags with matching find semantics; reject stdin, unknown flags and conflicts.
fn rewrite_grep(parsed: &[Word<'_>], cwd: &Path, max: Option<usize>) -> Option<String> {
    let mut flags = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut pattern: Option<Word<'_>> = None;
    let mut paths: Vec<Word<'_>> = Vec::new();
    let (mut index, mut positional) = (1, false);
    let (mut recursive, mut fixed, mut extended, mut files, mut count, mut context) =
        (false, false, false, false, false, false);

    while index < parsed.len() {
        let (word, original) = parsed[index];
        if !positional && word == "--" {
            positional = true;
        } else if !positional && word.starts_with('-') {
            let is_include = word == "--include" || word.starts_with("--include=");
            // Avoid GNU-vs-BSD ambiguity by refusing other flags after the pattern, while still
            // supporting the common GNU `grep -rn pat --include='*.ts' .` ordering.
            if pattern.is_some() && !is_include {
                return None;
            }
            if word.starts_with("--") {
                if let Some((flag, val)) = word.split_once('=') {
                    if !original.starts_with("--") {
                        return None;
                    }
                    if flag == "--include" {
                        let (_, val_orig) = original.split_once('=')?;
                        let val_lit = unquote_word(val_orig);
                        if val_lit.is_empty()
                            || val_lit.starts_with('-')
                            || val_lit.starts_with('!')
                        {
                            return None;
                        }
                        flags.extend(["-g", val_orig]);
                    } else {
                        let (key, emitted) = match flag {
                            "--context" => ("C", "-C"),
                            "--after-context" => ("A", "-A"),
                            "--before-context" => ("B", "-B"),
                            _ => return None,
                        };
                        if !seen.insert(key) {
                            return None;
                        }
                        context = true;
                        flags.extend([emitted, context_count(val)?]);
                    }
                } else {
                    match word {
                        "--include" => {
                            index += 1;
                            let (value, spelling) = *parsed.get(index)?;
                            if value.is_empty() || value.starts_with('-') || value.starts_with('!')
                            {
                                return None;
                            }
                            flags.extend(["-g", spelling]);
                        }
                        "--recursive" | "--dereference-recursive" => {
                            if !seen.insert("r") {
                                return None;
                            }
                            recursive = true;
                        }
                        "--line-number" => {
                            if !seen.insert("n") {
                                return None;
                            }
                            flags.push("-n");
                        }
                        "--ignore-case" => {
                            if !seen.insert("i") {
                                return None;
                            }
                            flags.push("-i");
                        }
                        "--fixed-strings" => {
                            if !seen.insert("F") {
                                return None;
                            }
                            fixed = true;
                            flags.push("-F");
                        }
                        "--extended-regexp" => {
                            if !seen.insert("E") {
                                return None;
                            }
                            extended = true;
                        }
                        "--files-with-matches" => {
                            if !seen.insert("l") {
                                return None;
                            }
                            files = true;
                            flags.push("--files");
                        }
                        "--count" => {
                            if !seen.insert("c") {
                                return None;
                            }
                            count = true;
                            flags.push("--count");
                        }
                        "--context" | "--after-context" | "--before-context" => {
                            let (key, emitted) = match word {
                                "--context" => ("C", "-C"),
                                "--after-context" => ("A", "-A"),
                                "--before-context" => ("B", "-B"),
                                _ => unreachable!(),
                            };
                            if !seen.insert(key) {
                                return None;
                            }
                            index += 1;
                            let (value, _) = *parsed.get(index)?;
                            context = true;
                            flags.extend([emitted, context_count(value)?]);
                        }
                        _ => return None,
                    }
                }
            } else if word.len() > 1 {
                let short = &word[1..];
                for (offset, ch) in short.char_indices() {
                    match ch {
                        'r' | 'R' => {
                            if !seen.insert("r") {
                                return None;
                            }
                            recursive = true;
                        }
                        'n' => {
                            if !seen.insert("n") {
                                return None;
                            }
                            flags.push("-n");
                        }
                        'i' => {
                            if !seen.insert("i") {
                                return None;
                            }
                            flags.push("-i");
                        }
                        'F' => {
                            if !seen.insert("F") {
                                return None;
                            }
                            fixed = true;
                            flags.push("-F");
                        }
                        'E' => {
                            if !seen.insert("E") {
                                return None;
                            }
                            extended = true;
                        }
                        'l' => {
                            if !seen.insert("l") {
                                return None;
                            }
                            files = true;
                            flags.push("--files");
                        }
                        'c' => {
                            if !seen.insert("c") {
                                return None;
                            }
                            count = true;
                            flags.push("--count");
                        }
                        'C' | 'A' | 'B' => {
                            let (key, emitted) = match ch {
                                'C' => ("C", "-C"),
                                'A' => ("A", "-A"),
                                'B' => ("B", "-B"),
                                _ => unreachable!(),
                            };
                            if !seen.insert(key) {
                                return None;
                            }
                            context = true;
                            let rest = &short[offset + ch.len_utf8()..];
                            let count_val = if rest.is_empty() {
                                index += 1;
                                let (value, _) = *parsed.get(index)?;
                                context_count(value)?
                            } else {
                                context_count(rest)?
                            };
                            flags.extend([emitted, count_val]);
                            break;
                        }
                        _ => return None,
                    }
                }
            } else {
                // Bare `-` before pattern is invalid/stdin.
                return None;
            }
        } else if pattern.is_none() {
            pattern = Some((word, original));
        } else {
            if word == "-" || word.contains(['*', '?', '[', ']']) {
                return None;
            }
            paths.push((word, original));
        }
        index += 1;
    }

    if (fixed && extended)
        || (files && count)
        || (context && (files || count))
        || (max.is_some() && count)
    {
        return None;
    }
    let (pat_value, pat_original) = pattern?;
    if extended {
        if ere_differs(pat_value) {
            return None;
        }
    } else if !fixed {
        // Default `grep` uses POSIX BRE; only patterns free of BRE metacharacters have
        // identical fixed-string semantics in `bykit find -F`.
        if pat_value
            .bytes()
            .any(|b| matches!(b, b'.' | b'*' | b'[' | b']' | b'^' | b'$' | b'\\'))
        {
            return None;
        }
        flags.push("-F");
    }
    if !recursive {
        // Without `-r`/`-R`, omitted paths read stdin and directories fail; verify every
        // target is a plain text file inside `cwd`.
        if paths.is_empty() || !paths.iter().all(|&(path, _)| plain_text(cwd, path)) {
            return None;
        }
    }

    let limit_str = max.map(|n| n.to_string());
    let mut args = vec!["bykit find"];
    if recursive {
        // `find` leaves ignored files out; this makes it say so and list binary matches.
        args.push("--as-grep");
    }
    args.extend(flags);
    if let Some(ref limit) = limit_str {
        args.extend(["--max", limit.as_str()]);
    }
    args.extend(["-e", pat_original, "--"]);
    args.extend(paths.into_iter().map(|(_, original)| original));
    Some(args.join(" "))
}

fn forbidden_test_flag(word: &str) -> bool {
    let flag = word.split_once('=').map_or(word, |(name, _)| name);
    matches!(
        flag,
        "--watch"
            | "--watchAll"
            | "-w"
            | "--ui"
            | "--debug"
            | "--headed"
            | "--inspect"
            | "--inspect-brk"
            | "--updateSnapshot"
            | "-u"
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TestRunner {
    Generic,
    Cargo,
    Go,
    Node,
}

/// A one-shot test run: a known runner, optionally through `npx`, `pnpm exec`, `yarn` or
/// `python -m`, followed by test paths, name filters or allowlisted one-shot flags.
/// Interactive or unknown flags stay unrewritten because some (`--watch`, `-w`, `--ui`,
/// `--debug`, `--headed`, `--inspect`, `--inspect-brk`) wait for a person.
fn test_run(words: &[&str]) -> bool {
    let (kind, runner) = match words {
        ["npm" | "pnpm" | "yarn", "test", rest @ ..]
        | ["npm" | "pnpm" | "yarn", "run", "test", rest @ ..] => (TestRunner::Generic, rest),
        ["pnpm", "--filter", pkg, "test", rest @ ..]
            if !pkg.is_empty() && !pkg.starts_with('-') =>
        {
            (TestRunner::Generic, rest)
        }
        ["pnpm", filter, "test", rest @ ..]
            if filter.strip_prefix("--filter=").is_some_and(|pkg| {
                let pkg = unquote_word(pkg);
                !pkg.is_empty() && !pkg.starts_with('-')
            }) =>
        {
            (TestRunner::Generic, rest)
        }
        ["cargo", "test", rest @ ..] => (TestRunner::Cargo, rest),
        ["go", "test", rest @ ..] => (TestRunner::Go, rest),
        ["node", "--test", rest @ ..] => (TestRunner::Node, rest),
        ["npx" | "yarn", "vitest", "run", rest @ ..]
        | ["pnpm", "exec", "vitest", "run", rest @ ..]
        | ["vitest", "run", rest @ ..] => (TestRunner::Generic, rest),
        ["npx" | "yarn", "jest", rest @ ..]
        | ["pnpm", "exec", "jest", rest @ ..]
        | ["jest", rest @ ..] => (TestRunner::Generic, rest),
        ["npx" | "yarn", "vp", "test", "run", rest @ ..]
        | ["pnpm", "exec", "vp", "test", "run", rest @ ..]
        | ["vp", "test", "run", rest @ ..] => (TestRunner::Generic, rest),
        ["npx" | "yarn", "playwright", "test", rest @ ..]
        | ["pnpm", "exec", "playwright", "test", rest @ ..]
        | ["playwright", "test", rest @ ..] => (TestRunner::Generic, rest),
        ["python" | "python3" | "py", "-m", "pytest", rest @ ..] | ["pytest", rest @ ..] => {
            (TestRunner::Generic, rest)
        }
        _ => return false,
    };

    let mut index = 0;
    let mut after_double_dash = false;
    while index < runner.len() {
        let word = runner[index];
        if word == "--" {
            if after_double_dash || kind == TestRunner::Go {
                return false;
            }
            after_double_dash = true;
            index += 1;
            continue;
        }
        if !word.starts_with('-') {
            index += 1;
            continue;
        }
        if forbidden_test_flag(word) {
            return false;
        }
        if let Some((flag, value)) = word.split_once('=') {
            let val = unquote_word(value);
            let ok = match kind {
                TestRunner::Go => {
                    matches!(flag, "-run" | "-count" | "-timeout")
                        && !val.is_empty()
                        && !val.starts_with('-')
                }
                TestRunner::Cargo if !after_double_dash => {
                    matches!(flag, "--test" | "--package" | "--filter")
                        && !val.is_empty()
                        && !val.starts_with('-')
                }
                TestRunner::Cargo => flag == "--test-threads" && positive_digits(val).is_some(),
                TestRunner::Node => {
                    matches!(
                        flag,
                        "--test-name-pattern"
                            | "--test-skip-pattern"
                            | "--test-concurrency"
                            | "--test-timeout"
                    ) && !val.is_empty()
                }
                TestRunner::Generic => {
                    matches!(
                        flag,
                        "--config" | "--testNamePattern" | "--filter" | "--reporter"
                    ) && !val.is_empty()
                        && !val.starts_with('-')
                }
            };
            if ok {
                index += 1;
                continue;
            }
            return false;
        }
        if kind == TestRunner::Node {
            if word != "--test-only" {
                return false;
            }
            index += 1;
            continue;
        }
        if kind == TestRunner::Go {
            match word {
                "-v" | "-short" | "-race" => index += 1,
                "-run" | "-count" | "-timeout" => {
                    let Some(value) = runner.get(index + 1) else {
                        return false;
                    };
                    if value.is_empty() || value.starts_with('-') {
                        return false;
                    }
                    index += 2;
                }
                _ => return false,
            }
            continue;
        }
        match word {
            "--config" | "-c" | "-t" | "--testNamePattern" | "--filter" | "--reporter" | "-k" => {
                let Some(value) = runner.get(index + 1) else {
                    return false;
                };
                if value.is_empty() || value.starts_with('-') {
                    return false;
                }
                index += 2;
            }
            "--test" | "-p" | "--package" if kind == TestRunner::Cargo && !after_double_dash => {
                let Some(value) = runner.get(index + 1) else {
                    return false;
                };
                if value.is_empty() || value.starts_with('-') {
                    return false;
                }
                index += 2;
            }
            "--test-threads" if kind == TestRunner::Cargo && after_double_dash => {
                let Some(value) = runner.get(index + 1) else {
                    return false;
                };
                if positive_digits(value).is_none() {
                    return false;
                }
                index += 2;
            }
            "--locked"
            | "--no-fail-fast"
            | "--all-targets"
            | "--lib"
            | "--bins"
            | "--tests"
            | "--doc"
            | "--workspace"
            | "--all-features"
            | "--no-default-features"
                if kind == TestRunner::Cargo && !after_double_dash =>
            {
                index += 1;
            }
            "--run" | "--no-color" => {
                index += 1;
            }
            "--nocapture" | "--exact" if kind == TestRunner::Cargo && after_double_dash => {
                index += 1;
            }
            flag if flag.len() >= 2
                && flag.len() <= 4
                && !flag.starts_with("--")
                && flag[1..].bytes().all(|b| matches!(b, b'q' | b'v' | b'x')) =>
            {
                index += 1;
            }
            _ => return false,
        }
    }
    true
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LintKind {
    Oxlint,
    Eslint,
    Tsc,
    Tsrs,
    VpLint,
    VpFmt,
    Prettier,
    CargoClippy,
    CargoCheck,
    RuffCheck,
    Mypy,
    Pyright,
}

fn forbidden_lint_flag(word: &str) -> bool {
    let flag = word.split_once('=').map_or(word, |(name, _)| name);
    matches!(
        flag,
        "--fix"
            | "--fix-dangerously"
            | "--fix-suggestions"
            | "--fix-dry-run"
            | "--write"
            | "-w"
            | "--watch"
            | "--allow-dirty"
            | "--allow-staged"
            | "--ui"
            | "--debug"
            | "--inspect"
            | "--inspect-brk"
            | "--help"
            | "-h"
            | "--version"
            | "-V"
    )
}

/// Safe read-only lint or typecheck invocation. Rejects mutating, interactive, and unknown flags.
fn lint_or_typecheck_run(words: &[&str]) -> bool {
    let (kind, rest) = match words {
        ["npx" | "yarn", "oxlint", rest @ ..]
        | ["pnpm", "exec", "oxlint", rest @ ..]
        | ["oxlint", rest @ ..] => (LintKind::Oxlint, rest),

        ["npx" | "yarn", "eslint", rest @ ..]
        | ["pnpm", "exec", "eslint", rest @ ..]
        | ["eslint", rest @ ..] => (LintKind::Eslint, rest),

        ["npx" | "yarn", "tsc", rest @ ..]
        | ["pnpm", "exec", "tsc", rest @ ..]
        | ["tsc", rest @ ..] => (LintKind::Tsc, rest),

        ["npx" | "yarn", "tsrs", rest @ ..]
        | ["pnpm", "exec", "tsrs", rest @ ..]
        | ["tsrs", rest @ ..] => (LintKind::Tsrs, rest),

        ["npx" | "yarn", "vp", "lint", rest @ ..]
        | ["pnpm", "exec", "vp", "lint", rest @ ..]
        | ["vp", "lint", rest @ ..] => (LintKind::VpLint, rest),

        ["npx" | "yarn", "vp", "fmt", rest @ ..]
        | ["pnpm", "exec", "vp", "fmt", rest @ ..]
        | ["vp", "fmt", rest @ ..] => (LintKind::VpFmt, rest),

        ["npx" | "yarn", "prettier", rest @ ..]
        | ["pnpm", "exec", "prettier", rest @ ..]
        | ["prettier", rest @ ..] => (LintKind::Prettier, rest),

        ["cargo", "clippy", rest @ ..] => (LintKind::CargoClippy, rest),
        ["cargo", "check", rest @ ..] => (LintKind::CargoCheck, rest),

        ["python" | "python3" | "py", "-m", "ruff", "check", rest @ ..]
        | ["ruff", "check", rest @ ..] => (LintKind::RuffCheck, rest),

        ["python" | "python3" | "py", "-m", "mypy", rest @ ..] | ["mypy", rest @ ..] => {
            (LintKind::Mypy, rest)
        }

        ["npx" | "yarn", "pyright", rest @ ..]
        | ["pnpm", "exec", "pyright", rest @ ..]
        | ["python" | "python3" | "py", "-m", "pyright", rest @ ..]
        | ["pyright", rest @ ..] => (LintKind::Pyright, rest),

        _ => return false,
    };

    let mut index = 0;
    let mut saw_no_emit = false;
    let mut saw_check = false;
    let mut after_double_dash = false;
    let mut clippy_args_after_dd = 0usize;

    while index < rest.len() {
        let word = rest[index];
        if after_double_dash {
            if kind != LintKind::CargoClippy {
                return false;
            }
            if matches!(word, "-D" | "-W" | "-A") {
                let Some(lint) = rest.get(index + 1) else {
                    return false;
                };
                if lint.is_empty()
                    || lint.starts_with('-')
                    || !lint
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_:-".contains(&b))
                {
                    return false;
                }
                clippy_args_after_dd += 1;
                index += 2;
                continue;
            }
            return false;
        }
        if word == "--" {
            if kind != LintKind::CargoClippy {
                return false;
            }
            after_double_dash = true;
            index += 1;
            continue;
        }
        if !word.starts_with('-') {
            index += 1;
            continue;
        }
        if forbidden_lint_flag(word) {
            return false;
        }
        if let Some((flag, value)) = word.split_once('=') {
            let val = unquote_word(value);
            if matches!(flag, "--config" | "--project") && !val.is_empty() && !val.starts_with('-')
            {
                index += 1;
                continue;
            }
            return false;
        }
        match word {
            "--noEmit" if matches!(kind, LintKind::Tsc | LintKind::Tsrs) => {
                saw_no_emit = true;
                index += 1;
            }
            "--fast" if matches!(kind, LintKind::Tsrs | LintKind::Tsc) => {
                index += 1;
            }
            "--check" if matches!(kind, LintKind::VpFmt | LintKind::Prettier) => {
                saw_check = true;
                index += 1;
            }
            "--all-targets"
            | "--locked"
            | "--workspace"
            | "--lib"
            | "--bins"
            | "--tests"
            | "--all-features"
            | "--no-default-features"
                if matches!(kind, LintKind::CargoClippy | LintKind::CargoCheck) =>
            {
                index += 1;
            }
            "--package" if matches!(kind, LintKind::CargoClippy | LintKind::CargoCheck) => {
                let Some(value) = rest.get(index + 1) else {
                    return false;
                };
                if value.is_empty() || value.starts_with('-') {
                    return false;
                }
                index += 2;
            }
            "--quiet" | "-q" | "--no-color" => {
                index += 1;
            }
            "--config" | "-c" | "-p" | "--project" => {
                let Some(value) = rest.get(index + 1) else {
                    return false;
                };
                if value.is_empty() || value.starts_with('-') {
                    return false;
                }
                index += 2;
            }
            _ => return false,
        }
    }

    if after_double_dash && clippy_args_after_dd == 0 {
        return false;
    }
    match kind {
        LintKind::Tsc | LintKind::Tsrs => saw_no_emit,
        LintKind::VpFmt | LintKind::Prettier => saw_check,
        _ => true,
    }
}

fn strip_leading_timeout<'a, 'b>(
    command: &'a str,
    parsed: &'b [Word<'a>],
) -> Option<(u64, &'a str, &'b [Word<'a>])> {
    if parsed.len() < 3 || parsed[0] != ("timeout", "timeout") {
        return None;
    }
    let (secs_word, secs_orig) = parsed[1];
    if secs_word != secs_orig
        || secs_word.is_empty()
        || !secs_word.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let secs = secs_word.parse::<u64>().ok().filter(|&n| n > 0)?;
    let trimmed = command.trim_start_matches([' ', '\t']);
    let after_timeout = trimmed.strip_prefix("timeout")?;
    if !after_timeout.starts_with([' ', '\t']) {
        return None;
    }
    let after_space = after_timeout.trim_start_matches([' ', '\t']);
    let after_secs = after_space.strip_prefix(secs_orig)?;
    if !after_secs.starts_with([' ', '\t']) {
        return None;
    }
    let inner = after_secs.trim_start_matches([' ', '\t']);
    if inner.is_empty() {
        return None;
    }
    let inner_parsed = &parsed[2..];
    if inner_parsed
        .first()
        .is_some_and(|(value, original)| value != original)
    {
        return None;
    }
    Some((secs, inner, inner_parsed))
}

/// Whether the command is, word for word, what `npm test` runs in this folder. A package that
/// says `"test": "node scripts/test.js"` makes that file a test run whatever its name is.
fn project_test_script(command: &str, words: &[&str], cwd: &Path) -> bool {
    const MAX_PACKAGE: u64 = 256 * 1024;
    let [program, rest @ ..] = words else {
        return false;
    };
    // Other first words can be shell built-ins, which `bykit run` cannot start.
    if !matches!(*program, "node" | "bun" | "deno" | "tsx" | "npx")
        || rest.iter().any(|word| forbidden_test_flag(word))
    {
        return false;
    }
    let mut text = String::new();
    fs::File::open(cwd.join("package.json"))
        .is_ok_and(|file| file.take(MAX_PACKAGE).read_to_string(&mut text).is_ok())
        && serde_json::from_str::<Value>(&text).is_ok_and(|package| {
            package["scripts"]["test"].as_str().map(str::trim) == Some(command.trim())
        })
}

fn rewrite_run(
    command: &str,
    cwd: &Path,
    powershell: bool,
    timeout: Option<u64>,
) -> Option<String> {
    let parsed = literal_words(command, powershell, false)?;
    if parsed
        .first()
        .is_some_and(|(value, original)| value != original)
    {
        return None;
    }
    let (explicit_timeout, run_cmd, run_parsed) =
        if let Some((secs, inner, inner_parsed)) = strip_leading_timeout(command, &parsed) {
            (Some(secs), inner, inner_parsed)
        } else {
            (None, command, parsed.as_slice())
        };
    let words: Vec<_> = run_parsed.iter().map(|&(value, _)| value).collect();
    (test_run(&words) || lint_or_typecheck_run(&words) || project_test_script(run_cmd, &words, cwd))
        .then(|| format_test_run(run_cmd, timeout, explicit_timeout))
}

fn parse_cd_prefix(command: &str, powershell: bool) -> Option<(&str, &str, &str)> {
    let trimmed = command.trim_start_matches([' ', '\t']);
    let after_cd = trimmed.strip_prefix("cd")?;
    if !after_cd.starts_with([' ', '\t']) {
        return None;
    }
    let after_space = after_cd.trim_start_matches([' ', '\t']);
    let first = *after_space.as_bytes().first()?;
    let smart = |c: char| matches!(c, '\u{2018}'..='\u{201E}');
    let unquoted_allow = |byte: u8| {
        byte.is_ascii_alphanumeric() || b"_./:-~".contains(&byte) || (powershell && byte == b'\\')
    };
    let (literal, consumed) = if matches!(first, b'\'' | b'"') {
        let end = after_space[1..].find(char::from(first))? + 1;
        let literal = &after_space[1..end];
        if literal.is_empty() || literal.starts_with('~') {
            return None;
        }
        let unsafe_char = |c: char| {
            c.is_control()
                || smart(c)
                || matches!(
                    c,
                    '*' | '?' | '[' | ']' | ';' | '|' | '&' | '>' | '<' | '$' | '`'
                )
                || (first == b'"' && c == '\\')
        };
        if literal.chars().any(unsafe_char) {
            return None;
        }
        (literal, end + 1)
    } else {
        let end = after_space
            .find([' ', '\t', '&', ';', '|', '>', '<', '\n', '\r'])
            .unwrap_or(after_space.len());
        let literal = &after_space[..end];
        if literal.is_empty() || literal.starts_with('~') || !literal.bytes().all(unquoted_allow) {
            return None;
        }
        (literal, end)
    };
    let (original, after_dir) = after_space.split_at(consumed);
    let after_dir = after_dir.trim_start_matches([' ', '\t']);
    let rest = after_dir.strip_prefix("&&")?;
    if rest.starts_with('&') {
        return None;
    }
    let rest = rest.trim_start_matches([' ', '\t']);
    if rest.is_empty() {
        return None;
    }
    Some((literal, original, rest))
}

fn msys_drive_path(dir: &str) -> Option<PathBuf> {
    let bytes = dir.as_bytes();
    if bytes.len() >= 2 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() {
        if bytes.len() == 2 {
            return Some(PathBuf::from(format!("{}:/", bytes[1] as char)));
        }
        if bytes[2] == b'/' {
            return Some(PathBuf::from(format!("{}:{}", bytes[1] as char, &dir[2..])));
        }
    }
    None
}

fn resolve_cd_dir(cwd: &Path, dir: &str, powershell: bool) -> Option<PathBuf> {
    if dir.is_empty() || dir.starts_with('-') {
        return None;
    }
    let msys = if cfg!(windows) && !powershell {
        msys_drive_path(dir)
    } else {
        None
    };
    let path = msys.as_deref().unwrap_or_else(|| Path::new(dir));
    if path.as_os_str().is_empty() || (path.has_root() && !path.is_absolute()) {
        return None;
    }
    if !path.is_absolute() && matches!(path.components().next(), Some(Component::Prefix(_))) {
        return None;
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return None;
    }
    let raw = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    };
    // Rebuild from components so trailing slashes and `.` segments cannot mask a symlink.
    let candidate: PathBuf = raw.components().collect();
    let canon_cwd = cwd.canonicalize().ok()?;
    let canon_target = candidate.canonicalize().ok()?;
    if !canon_target.starts_with(&canon_cwd) {
        return None;
    }
    // Walk upward to `cwd`, rejecting any symlink inside `cwd`.
    let mut cursor = candidate.as_path();
    loop {
        if cursor == cwd {
            if !fs::metadata(cursor).ok()?.is_dir() {
                return None;
            }
            break;
        }
        let meta = fs::symlink_metadata(cursor).ok()?;
        if meta.is_symlink() || !meta.is_dir() {
            return None;
        }
        if cursor.canonicalize().ok()? == canon_cwd {
            break;
        }
        cursor = cursor.parent()?;
    }
    Some(canon_target)
}

fn rewrite_claude_powershell(
    command: &str,
    cwd: &Path,
    timeout: Option<u64>,
    self_exe: bool,
) -> Option<String> {
    let command = command.trim_matches([' ', '\t']);
    if command.contains(['\r', '\n', ';', '&', '>', '<', '`']) {
        return None;
    }
    // Allow regex alternation in quoted rg arguments only. Actual pipelines
    // must never reach the generic piped-read rewrite from this handler.
    if command.contains('|')
        && (command.split_ascii_whitespace().next() != Some("rg")
            || split_pipes(command)?.len() != 1)
    {
        return None;
    }
    let rewritten = if command.starts_with('(') {
        rewrite_powershell_slice(command, cwd)?
    } else {
        let name = command.split_ascii_whitespace().next()?;
        if name.eq_ignore_ascii_case("Get-Content") || matches!(name, "rg" | "git") {
            rewrite_readonly_single(command, cwd, true, false)?
        } else {
            if name == "timeout" {
                return None;
            }
            rewrite_run(command, cwd, true, timeout)?
        }
    };
    let bin = resolve_rewrite_bin(self_exe, true)?;
    Some(format!("{bin} {}", rewritten.strip_prefix("bykit ")?))
}

fn rewrite(
    command: &str,
    cwd: &Path,
    powershell: bool,
    timeout: Option<u64>,
    self_exe: bool,
) -> Option<String> {
    let bin = resolve_rewrite_bin(self_exe, powershell)?;
    let apply_bin = |rewritten: String| -> String {
        if bin == "bykit" {
            rewritten
        } else if let Some(rest) = rewritten.strip_prefix("bykit ") {
            format!("{bin} {rest}")
        } else {
            rewritten
        }
    };
    if let Some((dir_literal, dir_original, rest)) = parse_cd_prefix(command, powershell) {
        let target_cwd = resolve_cd_dir(cwd, dir_literal, powershell)?;
        let same_cwd = cwd.canonicalize().ok().is_some_and(|c| c == target_cwd);
        let rewritten = apply_bin(rewrite_single(
            rest,
            &target_cwd,
            powershell,
            timeout,
            !same_cwd,
        )?);
        return Some(format!("cd {dir_original} && {rewritten}"));
    }
    Some(apply_bin(rewrite_single(
        command, cwd, powershell, timeout, false,
    )?))
}

fn format_test_run(command: &str, timeout: Option<u64>, explicit_timeout: Option<u64>) -> String {
    // Claude's timeout is milliseconds. Its outer deadline stays in the
    // input, but bykit must not impose a shorter 300-second default. An explicit
    // `timeout N` prefix from the command always wins so it is never lengthened.
    let claude_secs = timeout
        .filter(|&ms| ms > 300_000)
        .map(|ms| ms.div_ceil(1000));
    let effective = explicit_timeout.or(claude_secs);
    match effective {
        Some(seconds) => format!("bykit run --timeout {seconds} -- {}", command.trim()),
        None => format!("bykit run -- {}", command.trim()),
    }
}

/// Splits a single-line command on unquoted `|` into its stages (one when there is no pipe),
/// rejecting `||`, `|&`, escaped quotes inside double quotes, unclosed quotes, and newlines.
fn split_pipes(command: &str) -> Option<Vec<&str>> {
    if command.contains(['\n', '\r']) {
        return None;
    }
    let mut quote: Option<char> = None;
    let mut stages = Vec::new();
    let mut start = 0usize;
    let mut chars = command.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        if let Some(q) = quote {
            if q == '"' && ch == '\\' {
                return None;
            }
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '|' => {
                if matches!(chars.peek(), Some(&(_, '|' | '&'))) {
                    return None;
                }
                stages.push(&command[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    if quote.is_some() {
        return None;
    }
    stages.push(&command[start..]);
    Some(stages)
}

/// Splits a single-line command on its sole unquoted `|`.
fn split_single_pipe(command: &str) -> Option<(&str, &str)> {
    match split_pipes(command)?.as_slice() {
        [left, right] => Some((left, right)),
        _ => None,
    }
}

fn parse_head_count(tokens: &[&str]) -> Option<usize> {
    match tokens {
        ["head", "-n", count] => positive_digits(count),
        ["head", flag] => flag
            .strip_prefix("-n")
            .or_else(|| flag.strip_prefix('-'))
            .and_then(positive_digits),
        _ => None,
    }
}

/// `head|tail -n N`, `-N` or `-nN` as Bykit's `--head N` or `--tail N`.
fn parse_line_sink(right: &str) -> Option<(&'static str, usize)> {
    let tokens: Vec<&str> = right
        .split([' ', '\t'])
        .filter(|token| !token.is_empty())
        .collect();
    let (cmd, count) = match tokens.as_slice() {
        [cmd @ ("tail" | "head"), "-n", count] => (*cmd, positive_digits(count)?),
        [cmd @ ("tail" | "head"), flag] => (
            *cmd,
            flag.strip_prefix("-n")
                .or_else(|| flag.strip_prefix('-'))
                .and_then(positive_digits)?,
        ),
        _ => return None,
    };
    Some((if cmd == "head" { "--head" } else { "--tail" }, count))
}

fn parse_test_truncation_sink(right: &str) -> bool {
    parse_line_sink(right).is_some()
}

/// The command before an optional trailing ` 2>&1`, trimmed; `None` when nothing is left or
/// the `2>&1` is glued to the previous word.
fn strip_stderr_merge(left: &str) -> Option<&str> {
    let mut left = left.trim_end_matches([' ', '\t']);
    if let Some(before) = left.strip_suffix("2>&1") {
        if !before.ends_with([' ', '\t']) {
            return None;
        }
        left = before.trim_end_matches([' ', '\t']);
    }
    let left = left.trim_start_matches([' ', '\t']);
    (!left.is_empty()).then_some(left)
}

/// The `--grep` regex for a `grep [-E|-i|-F] PATTERN` stage reading stdin, quoted for the
/// shell. Refuses other flags, file operands, BRE syntax that differs from Rust regex, and
/// patterns Rust regex rejects.
fn grep_sink_pattern(stage: &str, powershell: bool) -> Option<String> {
    let parsed = literal_words(stage, powershell, false)?;
    let (&(cmd, cmd_original), rest) = parsed.split_first()?;
    if cmd != "grep" || cmd != cmd_original {
        return None;
    }
    let (mut extended, mut ignore_case, mut fixed) = (false, false, false);
    let mut pattern = None;
    for &(value, original) in rest {
        if value == original && value.len() > 1 && value.starts_with('-') {
            for flag in value[1..].chars() {
                match flag {
                    'E' => extended = true,
                    'i' => ignore_case = true,
                    'F' => fixed = true,
                    _ => return None,
                }
            }
        } else if pattern.is_none() && !value.is_empty() {
            pattern = Some(value);
        } else {
            return None;
        }
    }
    let pattern = pattern?;
    if extended && fixed {
        return None;
    }
    let regex = if fixed {
        regex::escape(pattern)
    } else if extended {
        if ere_differs(pattern) {
            return None;
        }
        pattern.to_owned()
    } else {
        // In a basic regex these are literal or GNU escapes; Rust regex reads them otherwise.
        if pattern.contains(['\\', '|', '+', '?', '(', ')', '{', '}']) {
            return None;
        }
        pattern.to_owned()
    };
    let regex = if ignore_case {
        format!("(?i){regex}")
    } else {
        regex
    };
    regex::Regex::new(&regex).ok()?;
    if regex
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        Some(regex)
    } else if regex.contains('\'') || regex.chars().any(char::is_control) {
        None
    } else {
        Some(format!("'{regex}'"))
    }
}

/// `TEST [2>&1] | grep [-E|-i|-F] PATTERN [| head|tail -n N]` as
/// `bykit run --grep PATTERN [--head|--tail N] -- TEST`.
fn rewrite_test_grep(
    command: &str,
    cwd: &Path,
    powershell: bool,
    timeout: Option<u64>,
) -> Option<String> {
    let stages = split_pipes(command)?;
    let (left, grep, sink) = match stages.as_slice() {
        [left, grep] => (*left, *grep, None),
        [left, grep, sink] => (*left, *grep, Some(parse_line_sink(sink)?)),
        _ => return None,
    };
    let pattern = grep_sink_pattern(grep, powershell)?;
    let run = rewrite_run(strip_stderr_merge(left)?, cwd, powershell, timeout)?;
    let rest = run.strip_prefix("bykit run ")?;
    let limit = sink
        .map(|(flag, count)| format!(" {flag} {count}"))
        .unwrap_or_default();
    Some(format!("bykit run --grep {pattern}{limit} {rest}"))
}

fn parse_search_truncation_sink(right: &str, powershell: bool) -> Option<usize> {
    let tokens: Vec<&str> = right
        .split([' ', '\t'])
        .filter(|token| !token.is_empty())
        .collect();
    if let Some(count) = parse_head_count(&tokens) {
        return Some(count);
    }
    if powershell {
        if let [cmd, flag, count] = tokens.as_slice() {
            if cmd.eq_ignore_ascii_case("Select-Object") && flag.eq_ignore_ascii_case("-First") {
                return positive_digits(count);
            }
        }
    }
    None
}

fn parse_git_show_pipe_sink(right: &str, powershell: bool) -> Option<(usize, usize)> {
    let parsed = literal_words(right, powershell, false)?;
    if parsed
        .first()
        .is_some_and(|(value, original)| value != original)
    {
        return None;
    }
    let words: Vec<_> = parsed.iter().map(|&(value, _)| value).collect();
    match words.as_slice() {
        ["head", "-n", count] if parsed[1].0 == parsed[1].1 && parsed[2].0 == parsed[2].1 => {
            Some((1, positive_digits(count)?))
        }
        ["head", flag] if parsed[1].0 == parsed[1].1 => {
            let count = flag
                .strip_prefix("-n")
                .or_else(|| flag.strip_prefix('-'))
                .and_then(positive_digits)?;
            Some((1, count))
        }
        ["sed", "-n", address] if parsed[1].0 == parsed[1].1 => {
            let body = address.strip_suffix('p')?;
            if let Some((first, last)) = body.split_once(',') {
                let first = positive_digits(first)?;
                let last = positive_digits(last)?;
                (first <= last).then_some((first, last))
            } else {
                let line = positive_digits(body)?;
                Some((line, line))
            }
        }
        _ => None,
    }
}

fn rewrite_piped_readonly(
    command: &str,
    cwd: &Path,
    powershell: bool,
    from_cd: bool,
) -> Option<String> {
    let (raw_left, raw_right) = split_single_pipe(command)?;

    // 1. Single `rg` / `grep` with `| head -n N|-N|-nN` (or PowerShell `| Select-Object -First N`)
    if let Some(max) = parse_search_truncation_sink(raw_right, powershell) {
        let left = raw_left.trim_matches([' ', '\t']);
        if let Some(parsed) = literal_words(left, powershell, false) {
            if !parsed
                .first()
                .is_some_and(|(value, original)| value != original)
            {
                let rewritten = match parsed.first().map(|&(value, _)| value) {
                    Some("rg") => rewrite_rg(&parsed, cwd, Some(max)),
                    Some("grep") => rewrite_grep(&parsed, cwd, Some(max)),
                    Some("cat") if parsed.len() == 2 && plain_text(cwd, parsed[1].0) => Some(
                        format!("bykit read --all --lines 1:{max} -- {}", parsed[1].1),
                    ),
                    _ => None,
                };
                if rewritten.is_some() {
                    return rewritten;
                }
            }
        }
    }

    // 2. Single `git show REV:PATH` with `| sed -n A,Bp` or `| head -n N|-N`
    if let Some(lines) = parse_git_show_pipe_sink(raw_right, powershell) {
        let left = raw_left.trim_matches([' ', '\t']);
        if let Some(parsed) = literal_words(left, powershell, false) {
            if !parsed
                .first()
                .is_some_and(|(value, original)| value != original)
            {
                if let Some(rewritten) = rewrite_git_show(&parsed, cwd, from_cd, Some(lines)) {
                    return Some(rewritten);
                }
            }
        }
    }

    None
}

fn rewrite_piped(
    command: &str,
    cwd: &Path,
    powershell: bool,
    timeout: Option<u64>,
    from_cd: bool,
) -> Option<String> {
    let (raw_left, raw_right) = split_single_pipe(command)?;

    // 1. Test / lint / typecheck run with `[2>&1] | tail|head -n N|-N`
    if parse_test_truncation_sink(raw_right) {
        if let Some(rewritten) = strip_stderr_merge(raw_left)
            .and_then(|left| rewrite_run(left, cwd, powershell, timeout))
        {
            return Some(rewritten);
        }
    }

    rewrite_piped_readonly(command, cwd, powershell, from_cd)
}

/// Rewrites PowerShell `(Get-Content [-Path|-LiteralPath] <path>)[A..B]` (0-based inclusive)
/// into `bykit read --all --lines (A+1):(B+1) -- <path>`.
fn rewrite_powershell_slice(command: &str, cwd: &Path) -> Option<String> {
    if command.contains(['\n', '\r']) {
        return None;
    }
    let trimmed = command.trim_matches([' ', '\t']);
    let rest = trimmed.strip_prefix('(')?;
    let (inside_parens, slice_expr) = rest.split_once(")[")?;
    let slice_inner = slice_expr.strip_suffix(']')?;
    let (start_str, end_str) = slice_inner.split_once("..")?;
    if end_str.contains("..") {
        return None;
    }
    let non_neg = |s: &str| -> Option<usize> {
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<usize>().ok())
            .flatten()
    };
    let a = non_neg(start_str)?;
    let b = non_neg(end_str)?;
    if a > b {
        return None;
    }
    let first = a.checked_add(1)?;
    let last = b.checked_add(1)?;

    let inner = inside_parens.trim_matches([' ', '\t']);
    let parsed = literal_words(inner, true, true)?;
    if parsed
        .first()
        .is_some_and(|(value, original)| value != original)
    {
        return None;
    }
    let words: Vec<_> = parsed.iter().map(|&(value, _)| value).collect();
    let path_index = match words.as_slice() {
        [name, _] if name.eq_ignore_ascii_case("Get-Content") => 1,
        [name, option, _]
            if name.eq_ignore_ascii_case("Get-Content")
                && (option.eq_ignore_ascii_case("-LiteralPath")
                    || option.eq_ignore_ascii_case("-Path")) =>
        {
            2
        }
        _ => return None,
    };
    let (path_literal, path_original) = parsed[path_index];
    plain_text(cwd, path_literal)
        .then(|| format!("bykit read --all --lines {first}:{last} -- {path_original}"))
}

fn safe_git_rev(word: &str) -> bool {
    !word.is_empty()
        && !word.starts_with(['-', '/', '\\'])
        && !["./", "../", ".\\", "..\\"]
            .iter()
            .any(|prefix| word.starts_with(prefix))
        && !word.contains(':')
        && !word.contains(['*', '?', '[', ']'])
        && !word.bytes().all(|b| b == b'.')
        && !Path::new(word).is_absolute()
}

/// Whether `rev` is HEAD or one of its ancestors by its spelling: `HEAD` or `@`, then any
/// `~N` and `^N` steps.
fn ancestor_of_head(rev: &str) -> bool {
    let Some(steps) = rev.strip_prefix("HEAD").or_else(|| rev.strip_prefix('@')) else {
        return false;
    };
    (steps.is_empty() || steps.starts_with(['~', '^']))
        && steps
            .bytes()
            .all(|byte| matches!(byte, b'~' | b'^') || byte.is_ascii_digit())
}

fn safe_git_path(word: &str) -> bool {
    !word.is_empty()
        && !word.starts_with('-')
        && !word.contains(':')
        && !word.contains(['*', '?', '[', ']'])
        && !Path::new(word).is_absolute()
        && !Path::new(word)
            .components()
            .any(|c| matches!(c, Component::ParentDir))
}

fn is_dir_path(cwd: &Path, path: &str) -> bool {
    path.ends_with('/') || path.ends_with('\\') || cwd.join(path).is_dir()
}

/// Rewrites simple read-only `git diff` invocations into `bykit diff`.
/// Rejects unsupported flags (`--name-only`, `-U`, `--no-index`, etc.), multiple refs,
/// glob/magic pathspecs, and ambiguous multi-positional forms without `--`.
/// An optional `--no-pager` between `git` and `diff` is accepted (bykit never pages).
fn rewrite_git_diff(parsed: &[Word<'_>], cwd: &Path) -> Option<String> {
    let start = match parsed {
        [("git", _), ("diff", _), ..] => 2,
        [("git", _), ("--no-pager", _), ("diff", _), ..] => 3,
        _ => return None,
    };
    let mut staged = false;
    let mut stat = false;
    let mut saw_double_dash = false;
    let mut pre: Vec<Word<'_>> = Vec::new();
    let mut post: Vec<Word<'_>> = Vec::new();

    for &(word, original) in &parsed[start..] {
        if saw_double_dash {
            post.push((word, original));
        } else if word == "--" {
            saw_double_dash = true;
        } else if word.starts_with('-') {
            match word {
                "--staged" | "--cached" => {
                    if staged {
                        return None;
                    }
                    staged = true;
                }
                "--stat" => {
                    if stat {
                        return None;
                    }
                    stat = true;
                }
                _ => return None,
            }
        } else {
            pre.push((word, original));
        }
    }

    let (rev, paths): (Option<Word<'_>>, Vec<Word<'_>>) = if saw_double_dash {
        if pre.len() > 1 {
            return None;
        }
        if let Some(&(word, _)) = pre.first() {
            if !safe_git_rev(word) {
                return None;
            }
        }
        if !post.iter().all(|&(word, _)| safe_git_path(word)) {
            return None;
        }
        (pre.first().copied(), post)
    } else {
        match pre.as_slice() {
            [] => (None, Vec::new()),
            &[(word, original)] => {
                if word.contains("..") {
                    if !safe_git_rev(word)
                        || ["./", "../", ".\\", "..\\"]
                            .iter()
                            .any(|prefix| word.starts_with(prefix))
                        || Path::new(word).is_absolute()
                        || cwd.join(word).exists()
                    {
                        return None;
                    }
                    (Some((word, original)), Vec::new())
                } else if safe_git_path(word) && cwd.join(word).exists() {
                    (None, vec![(word, original)])
                } else if safe_git_rev(word) {
                    (Some((word, original)), Vec::new())
                } else {
                    return None;
                }
            }
            _ => return None,
        }
    };

    let is_range = rev.is_some_and(|(word, _)| word.contains(".."));
    if let Some((word, _)) = rev.filter(|_| is_range) {
        if staged
            || ["./", "../", ".\\", "..\\"]
                .iter()
                .any(|prefix| word.starts_with(prefix))
            || Path::new(word).is_absolute()
            || cwd.join(word).exists()
        {
            return None;
        }
    }

    let mut args: Vec<&str> = vec!["bykit", "diff"];
    if staged {
        args.push("--staged");
    }
    if let Some((word, original)) = rev {
        if is_range {
            args.push(original);
        } else if ancestor_of_head(word) {
            args.extend(["--base", original]);
        } else {
            // `--base` compares with the merge base, Git with the revision itself.
            return None;
        }
    }
    if paths.len() == 1 && !stat && !is_dir_path(cwd, paths[0].0) {
        args.extend(["--file", paths[0].1]);
    } else if !paths.is_empty() {
        if !is_range && paths[0].0.contains("..") {
            return None;
        }
        args.push("--");
        args.extend(paths.iter().map(|&(_, original)| original));
    }

    Some(args.join(" "))
}

/// Rewrites `rg --files [DIR]` into `bykit find --files [DIR]`. `DIR` must name an existing
/// directory below `cwd`: `bykit find --files X` lists the files of `X` only when it is one,
/// and would search for `X` as a pattern otherwise. Any other flag fails open.
fn rewrite_rg_files(parsed: &[Word<'_>], cwd: &Path) -> Option<String> {
    match parsed {
        [("rg", _), ("--files", _)] => Some("bykit find --as-rg --files".into()),
        [("rg", _), ("--files", _), (dir, original)]
            if safe_git_path(dir) && cwd.join(dir).is_dir() =>
        {
            Some(format!("bykit find --as-rg --files {original}"))
        }
        _ => None,
    }
}

/// Most commits a rewritten `git log --oneline` may ask for.
const MAX_LOG_COMMITS: usize = 200;

/// Rewrites short read-only history listings, `git [--no-pager] log --oneline` with a count
/// (`-n N` or `-N`, at most `MAX_LOG_COMMITS`) and at most one file, into
/// `bykit history --limit N [PATH]`. The file must exist below `cwd`, so git cannot read it
/// as a revision. Every other flag (`--format`, `--grep`, `-S`, `-p`, ...) fails open.
fn rewrite_git_log(parsed: &[Word<'_>], cwd: &Path) -> Option<String> {
    let start = match parsed {
        [("git", _), ("log", _), ..] => 2,
        [("git", _), ("--no-pager", _), ("log", _), ..] => 3,
        _ => return None,
    };
    let (mut oneline, mut count, mut path, mut positional) = (false, None, None, false);
    let mut index = start;
    while index < parsed.len() {
        let (word, original) = parsed[index];
        if !positional && word == "--" {
            positional = true;
        } else if !positional && word == "--oneline" {
            if oneline {
                return None;
            }
            oneline = true;
        } else if !positional && word.starts_with('-') {
            let digits = if word == "-n" {
                index += 1;
                parsed.get(index)?.0
            } else {
                word.strip_prefix('-')?
            };
            if count.is_some() {
                return None;
            }
            count = Some(positive_digits(digits).filter(|n| *n <= MAX_LOG_COMMITS)?);
        } else {
            if path.is_some() || !safe_git_path(word) || !cwd.join(word).is_file() {
                return None;
            }
            path = Some(original);
        }
        index += 1;
    }
    if !oneline {
        return None;
    }
    let mut out = format!("bykit history --limit {}", count?);
    if let Some(path) = path {
        out.push(' ');
        out.push_str(path);
    }
    Some(out)
}

/// Rewrites read-only `git show REV:PATH` (optionally with a line range from `| sed` / `| head`)
/// into `bykit read --all --rev <rev> [--lines A:B] -- <path>` only when `cwd` is the git repo
/// top-level (since git resolves `REV:PATH` relative to the repo root, whereas `bykit read --rev`
/// resolves relative to `cwd`) and `PATH` is not a directory/tree.
fn rewrite_git_show(
    parsed: &[Word<'_>],
    cwd: &Path,
    from_cd: bool,
    lines: Option<(usize, usize)>,
) -> Option<String> {
    if from_cd
        || !cwd.join(".git").exists()
        || parsed.len() != 3
        || parsed[0].0 != "git"
        || parsed[1].0 != "show"
    {
        return None;
    }
    let (spec_literal, spec_original) = parsed[2];
    let (rev, path) = spec_literal.split_once(':')?;
    if !safe_git_rev(rev)
        || rev.contains("..")
        || rev.starts_with('~')
        || !rev
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_./-~".contains(&b))
    {
        return None;
    }
    if !safe_git_path(path)
        || path.starts_with(['/', '\\', '~'])
        || path.ends_with(['/', '\\'])
        || path == "."
        || cwd.join(path).is_dir()
    {
        return None;
    }
    let path_out = if spec_original == spec_literal {
        path.to_owned()
    } else {
        let quote = spec_original.chars().next()?;
        if !matches!(quote, '\'' | '"') || !spec_original.ends_with(quote) {
            return None;
        }
        if !path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_./- ".contains(&b))
        {
            return None;
        }
        if path.contains(' ') {
            format!("{quote}{path}{quote}")
        } else {
            path.to_owned()
        }
    };
    match lines {
        Some((first, last)) => Some(format!(
            "bykit read --all --rev {rev} --lines {first}:{last} -- {path_out}"
        )),
        None => Some(format!("bykit read --all --rev {rev} -- {path_out}")),
    }
}

fn rewrite_readonly_single(
    command: &str,
    cwd: &Path,
    powershell: bool,
    from_cd: bool,
) -> Option<String> {
    if let Some(rewritten) = rewrite_piped_readonly(command, cwd, powershell, from_cd) {
        return Some(rewritten);
    }
    if powershell {
        if let Some(rewritten) = rewrite_powershell_slice(command, cwd) {
            return Some(rewritten);
        }
    }
    let cmdlet = powershell
        && command
            .split_ascii_whitespace()
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case("Get-Content"));
    let parsed = literal_words(command, powershell, cmdlet)?;
    let words: Vec<_> = parsed.iter().map(|&(value, _)| value).collect();
    // Quoted command names are strings in PowerShell rather than invocations.
    if parsed
        .first()
        .is_some_and(|(value, original)| value != original)
    {
        return None;
    }
    let file = |path: &str| plain_text(cwd, path);
    let range = |index: usize, first: usize, last: usize| {
        (first <= last && file(words[index])).then(|| {
            format!(
                "bykit read --all --lines {first}:{last} -- {}",
                parsed[index].1
            )
        })
    };
    match words.as_slice() {
        ["rg", "--files", ..] => rewrite_rg_files(&parsed, cwd),
        ["rg", ..] => rewrite_rg(&parsed, cwd, None),
        ["grep", ..] => rewrite_grep(&parsed, cwd, None),
        ["git", "diff", ..] | ["git", "--no-pager", "diff", ..] => rewrite_git_diff(&parsed, cwd),
        ["git", "show", ..] => rewrite_git_show(&parsed, cwd, from_cd, None),
        ["git", "log", ..] | ["git", "--no-pager", "log", ..] => rewrite_git_log(&parsed, cwd),
        ["cat", path] | ["cat", "--", path] if file(path) => {
            Some(format!("bykit read -- {}", parsed[words.len() - 1].1))
        }
        ["cat", paths @ ..] if (2..=8).contains(&paths.len()) && paths.iter().all(|p| file(p)) => {
            let files = parsed[1..].iter().map(|word| word.1).collect::<Vec<_>>();
            Some(format!("bykit read --all -- {}", files.join(" ")))
        }
        ["head", path] if !path.starts_with('-') => range(1, 1, 10),
        ["head", _, _] | ["head", "-n", _, _] => {
            let last = words.len() - 1;
            range(last, 1, parse_head_count(&words[..last])?)
        }
        ["sed", "-n", address, _] => {
            let body = address.strip_suffix('p')?;
            if let Some((first, last)) = body.split_once(',') {
                range(3, positive(first)?, positive(last)?)
            } else {
                let line = positive(body)?;
                range(3, line, line)
            }
        }
        [name, option, _, flag, count]
            if cmdlet
                && name.eq_ignore_ascii_case("Get-Content")
                && (option.eq_ignore_ascii_case("-LiteralPath")
                    || option.eq_ignore_ascii_case("-Path"))
                && flag.eq_ignore_ascii_case("-TotalCount") =>
        {
            range(2, 1, positive(count)?)
        }
        [name, _, flag, count]
            if cmdlet
                && name.eq_ignore_ascii_case("Get-Content")
                && flag.eq_ignore_ascii_case("-TotalCount") =>
        {
            range(1, 1, positive(count)?)
        }
        _ => None,
    }
}

/// Rewrites a plain read-only `curl [FLAGS] URL` GET into `bykit http URL`. Only
/// `-s`, `-S`, their clusters and their long forms are
/// accepted, with exactly one literal URL that `bykit http` itself accepts (plain `http://` to a
/// loopback host). Any other flag, a second URL, or shell syntax fails open.
fn rewrite_curl(command: &str, powershell: bool) -> Option<String> {
    // PowerShell may resolve `curl` to its own web cmdlet, whose flags differ.
    if powershell {
        return None;
    }
    let parsed = literal_words(command, false, false)?;
    let [("curl", "curl"), rest @ ..] = parsed.as_slice() else {
        return None;
    };
    let mut url = None;
    for &(word, original) in rest {
        if let Some(long) = word.strip_prefix("--") {
            if !matches!(long, "silent" | "show-error") {
                return None;
            }
        } else if let Some(short) = word.strip_prefix('-') {
            if short.is_empty() || !short.bytes().all(|b| matches!(b, b's' | b'S')) {
                return None;
            }
        } else {
            let lower = word.to_ascii_lowercase();
            let target = word
                .get(7..)
                .and_then(|rest| rest.find(['/', '?', '#']).map(|i| &rest[i..]));
            if url.is_some()
                || !lower.starts_with("http://")
                || target.is_some_and(|target| target.contains(['[', ']']))
                || word.chars().any(|c| {
                    c.is_whitespace() || c.is_control() || matches!(c, '$' | '`' | '{' | '}')
                })
                || !crate::http::accepts_url(word)
            {
                return None;
            }
            url = Some(original);
        }
    }
    Some(format!("bykit http {}", url?))
}

fn rewrite_single(
    command: &str,
    cwd: &Path,
    powershell: bool,
    timeout: Option<u64>,
    from_cd: bool,
) -> Option<String> {
    if let Some(rewritten) = rewrite_test_grep(command, cwd, powershell, timeout) {
        return Some(rewritten);
    }
    if let Some(rewritten) = rewrite_piped(command, cwd, powershell, timeout, from_cd) {
        return Some(rewritten);
    }
    if let Some(rewritten) = rewrite_run(command, cwd, powershell, timeout) {
        return Some(rewritten);
    }
    // Not in `rewrite_readonly_single`: a `;` chain of requests stays as it is.
    if let Some(rewritten) = rewrite_curl(command, powershell) {
        return Some(rewritten);
    }
    rewrite_readonly_single(command, cwd, powershell, from_cd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_reads_are_told_from_work() {
        for command in [
            "cd src && sed -n 1,20p a.rs; grep -rn hello .",
            "cat a.ts b.ts | head -50",
            "npm test; tail -40 out.log 2>&1",
            "for f in a b; do cat $f; done",
            "grep -n 'a > b; c' x.ts",
            "echo hi & head -n 5 a.txt",
            "false || rg -n hello src",
            r"cat C:\src\a.rs; ls",
        ] {
            assert!(reads_with_shell_tools(command), "{command}");
        }
        for command in [
            "git status && cargo test 2>&1 | tail -20",
            "cat a b > c",
            "cat > a.txt <<'EOF'\ncat b\nEOF",
            "sed -i 's/a/b/' a.txt",
            "tail -f out.log",
            "ps aux | grep node",
            "grep -q hello a.txt && make",
            "ssh host 'cat a; grep -rn b .'",
            "bykit read a; cat b",
            "node -e \"cat a.txt; tail b\"",
            "head -n 5",
            "",
        ] {
            assert!(!reads_with_shell_tools(command), "{command}");
        }
    }

    #[test]
    fn a_typed_handler_names_the_install_command() {
        for agent in AGENTS {
            let name = spec(agent).name;
            let error = typed(agent);
            assert_eq!(error.code, 2, "{name}");
            assert!(
                error
                    .message
                    .ends_with(&format!("run: bykit hook install --agent {name}")),
                "{}",
                error.message
            );
        }
    }
}
