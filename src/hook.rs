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
    Claude,
    #[command(hide = true)]
    Codex,
    #[command(hide = true)]
    Gemini,
    #[command(hide = true)]
    Opencode,
    #[command(hide = true)]
    Grok,
    #[command(hide = true)]
    Antigravity,
}

impl Action {
    /// The agent whose hook protocol this action answers, if it is a protocol handler.
    pub fn handler(&self) -> Option<Agent> {
        Some(match self {
            Self::Claude => Agent::Claude,
            Self::Codex => Agent::Codex,
            Self::Gemini => Agent::Gemini,
            Self::Opencode => Agent::Opencode,
            Self::Grok => Agent::Grok,
            Self::Antigravity => Agent::Antigravity,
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
    /// Grok (.grok/settings.json)
    #[arg(long)]
    grok: bool,
    /// Antigravity (.antigravity/hooks.json)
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
            kind: pre_bash,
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
            path: ".grok/settings.json",
            kind: pre_bash,
        },
        Agent::Antigravity => Spec {
            name: "antigravity",
            label: "Antigravity",
            path: ".antigravity/hooks.json",
            kind: pre_bash,
        },
        Agent::All => unreachable!("`all` is expanded before use"),
    }
}

const MAX_INPUT: u64 = 256 * 1024;
const PLUGIN_MARKER: &str = "// bykit hook plugin";
const PLUGIN: &str = r#"// bykit hook plugin: rewrites simple bash commands into compact bykit commands.
// Managed by `bykit hook install --opencode`; `bykit hook uninstall --opencode` removes it.
import { spawnSync } from "node:child_process";
import path from "node:path";

export const BykitHook = async ({ directory }) => ({
  "tool.execute.before": async (input, output) => {
    const args = output?.args;
    if (input?.tool !== "bash" || typeof args?.command !== "string") return;
    if (args.workdir != null && typeof args.workdir !== "string") return;
    const cwd = path.resolve(directory, typeof args.workdir === "string" ? args.workdir : ".");
    const result = spawnSync("bykit", ["hook", "opencode"], {
      input: JSON.stringify({
        ...input, cwd, command: args.command, tool_input: { ...args, workdir: cwd },
      }),
      encoding: "utf8",
      timeout: 5000,
    });
    if (result.status !== 0 || !result.stdout) return;
    try {
      const reply = JSON.parse(result.stdout);
      if (typeof reply.command === "string") args.command = reply.command;
    } catch {}
  },
});
"#;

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
    match spec.kind {
        Kind::Json { event, .. } => Ok(serde_json::to_string_pretty(
            &json!({"hooks": {event: [group(&spec).expect("JSON hook")]}}),
        )?),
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
        let line = match plan(&root, spec, path, install)? {
            Change::Same => {
                if install {
                    format!("Bykit Bash hook already installed for {}", spec.label)
                } else {
                    format!("No Bykit Bash hook installed for {}", spec.label)
                }
            }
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
    if !install && !writes.contains_key(&path) && !path.exists() {
        return Ok(false);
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
    let changed = apply_json_hook(&spec, event, &group, &mut doc.text, install)?;
    if changed || had_entry {
        writes.insert(path, doc);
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
    if install == list.contains(group) {
        return Ok(false);
    }
    if install {
        list.push(group.clone());
    } else {
        list.retain(|hook| hook != group);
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
    if !apply_json_hook(spec, event, &group, &mut doc.text, install)? {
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
    let path = root.join(spec.path);
    if !path.is_file() {
        return Ok(false);
    }
    let text = fs::read_to_string(&path)?;
    Ok(match spec.kind {
        Kind::Json { event, .. } => {
            let settings: Value = serde_json::from_str(&text).map_err(|e| input(e.to_string()))?;
            let group = group(spec).expect("JSON hooks have a group");
            settings
                .pointer(&format!("/hooks/{event}"))
                .and_then(Value::as_array)
                .is_some_and(|list| list.contains(&group))
        }
        Kind::Plugin => text.starts_with(PLUGIN_MARKER),
    })
}

/// `(agent, settings path, installed)` for every supported agent; used by `bykit doctor`.
pub fn status(root: &Path) -> Vec<(&'static str, &'static str, Option<bool>)> {
    AGENTS
        .into_iter()
        .map(|agent| {
            let spec = spec(agent);
            (spec.name, spec.path, installed(root, &spec).ok())
        })
        .collect()
}

/// Answers one hook event from `agent` on stdin. Prints JSON only when it rewrites a command.
pub fn handle(agent: Agent) -> Result<()> {
    let stdin = std::io::stdin();
    // A host sends the event through a pipe. At a terminal a person typed the handler's
    // name, and no event will come.
    if stdin.is_terminal() {
        return Err(typed(agent));
    }
    let mut bytes = Vec::new();
    let rewritten = stdin
        .lock()
        .take(MAX_INPUT + 1)
        .read_to_end(&mut bytes)
        .ok()
        .filter(|read| (*read as u64) <= MAX_INPUT)
        .and_then(|_| serde_json::from_slice(&bytes).ok())
        .and_then(|event| reply(agent, event));
    if let Some(response) = rewritten {
        println!("{response}");
    }
    Ok(())
}

/// What `bykit hook <agent>` says to a person at a terminal.
fn typed(agent: Agent) -> crate::Error {
    let name = spec(agent).name;
    input(format!(
        "bykit hook {name} reads a hook event from the agent on stdin; \
         to install the hook, run: bykit hook install --agent {name}"
    ))
}

fn reply(agent: Agent, event: Value) -> Option<Value> {
    let cwd = checked_cwd(&event)?;
    match agent {
        Agent::Opencode => {
            if event["tool"] != "bash" {
                return None;
            }
            Some(json!({"command": rewrite(event["command"].as_str()?, cwd, false, None)?}))
        }
        Agent::Gemini => {
            if event["hook_event_name"] != "BeforeTool" || event["tool_name"] != "run_shell_command"
            {
                return None;
            }
            let mut input = event["tool_input"].as_object()?.clone();
            let command = rewrite(input.get("command")?.as_str()?, cwd, false, None)?;
            input.insert("command".into(), command.into());
            Some(json!({"hookSpecificOutput":{"hookEventName":"BeforeTool","tool_input":input}}))
        }
        _ => {
            // Claude Code and the hosts that adopted its PreToolUse protocol.
            let shell = match agent {
                Agent::Claude => event["tool_name"] == "Bash",
                _ => ["Bash", "bash", "shell"]
                    .iter()
                    .any(|name| event["tool_name"] == *name),
            };
            if event["hook_event_name"] != "PreToolUse" || !shell {
                return None;
            }
            let mut input = event["tool_input"].as_object()?.clone();
            // These hosts use PowerShell on Windows. Only explicit cmdlet forms get
            // PowerShell parsing; POSIX commands keep their strict word grammar.
            let powershell = cfg!(windows) && matches!(agent, Agent::Codex | Agent::Antigravity);
            let timeout = matches!(agent, Agent::Claude)
                .then(|| input.get("timeout").and_then(Value::as_u64))
                .flatten();
            let command = rewrite(input.get("command")?.as_str()?, cwd, powershell, timeout)?;
            input.insert("command".into(), command.into());
            // Leave approval to the host. The full input object preserves fields like timeout.
            Some(json!({"hookSpecificOutput":{"hookEventName":"PreToolUse","updatedInput":input}}))
        }
    }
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
            let end = command.find([' ', '\t']).unwrap_or(command.len());
            let literal = &command[..end];
            let ok = literal.bytes().all(allow)
                || (!cmdlet
                    && literal.starts_with("--")
                    && literal.split_once('=').is_some_and(|(flag, val)| {
                        !val.is_empty() && flag.bytes().all(allow) && val.bytes().all(allow)
                    }));
            if !ok || (powershell && literal.contains(',')) {
                return None;
            }
            (literal, end)
        };
        let (original, rest) = command.split_at(consumed);
        if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
            return None;
        }
        words.push((literal, original));
        command = rest;
    }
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

/// Only flags with matching find semantics; reject stdin, unknown flags and conflicts.
fn rewrite_rg(parsed: &[Word<'_>]) -> Option<String> {
    let mut flags = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut pattern = None;
    let mut paths = Vec::new();
    let (mut index, mut positional, mut files, mut count, mut context) =
        (1, false, false, false, false);
    while index < parsed.len() {
        let (word, original) = parsed[index];
        if !positional && word == "--" {
            positional = true;
        } else if !positional && word.starts_with('-') {
            let key = match word {
                "-n" | "--line-number" => "n",
                "-i" | "--ignore-case" => "i",
                "-F" | "--fixed-strings" => "F",
                "-l" | "--files-with-matches" => "l",
                "-c" | "--count" => "c",
                "-C" | "--context" => "C",
                "-A" | "--after-context" => "A",
                "-B" | "--before-context" => "B",
                _ => "",
            };
            if !key.is_empty() && !seen.insert(key) {
                return None;
            }
            match word {
                "-n" | "--line-number" | "-i" | "--ignore-case" | "-F" | "--fixed-strings" => {
                    flags.push(original)
                }
                "-l" | "--files-with-matches" => {
                    files = true;
                    flags.push("--files");
                }
                "-c" | "--count" => {
                    count = true;
                    flags.push("--count");
                }
                "-g" | "--glob" | "-t" | "--type" | "-C" | "--context" | "-A"
                | "--after-context" | "-B" | "--before-context" => {
                    index += 1;
                    let (value, spelling) = *parsed.get(index)?;
                    if matches!(
                        word,
                        "-C" | "--context" | "-A" | "--after-context" | "-B" | "--before-context"
                    ) {
                        context = true;
                        if value.parse::<u8>().ok()? > 20 {
                            return None;
                        }
                    } else if value.starts_with('-') {
                        return None;
                    }
                    flags.extend([original, spelling]);
                }
                _ => return None,
            }
        } else if pattern.is_none() {
            pattern = Some(original);
        } else {
            if word == "-" || word.contains(['*', '?', '[', ']']) {
                return None;
            }
            paths.push(original);
        }
        index += 1;
    }
    if (files && count) || (context && (files || count)) {
        return None;
    }
    let mut args = vec!["bykit find"];
    args.extend(flags);
    args.extend(["-e", pattern?, "--"]);
    args.extend(paths);
    Some(args.join(" "))
}

fn context_count(value: &str) -> Option<&str> {
    if !value.is_empty()
        && value.bytes().all(|b| b.is_ascii_digit())
        && value.parse::<u8>().ok()? <= 20
    {
        Some(value)
    } else {
        None
    }
}

fn has_ere_backref(pattern: &str) -> bool {
    let bytes = pattern.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\\' {
            if let Some(&next) = bytes.get(index + 1) {
                if matches!(next, b'1'..=b'9') {
                    return true;
                }
                index += 2;
                continue;
            }
        }
        index += 1;
    }
    false
}

/// Only flags with matching find semantics; reject stdin, unknown flags and conflicts.
fn rewrite_grep(parsed: &[Word<'_>], cwd: &Path) -> Option<String> {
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
            // Avoid GNU-vs-BSD ambiguity by refusing flags after the pattern.
            if pattern.is_some() {
                return None;
            }
            if word.starts_with("--") {
                if let Some((flag, val)) = word.split_once('=') {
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
                } else {
                    match word {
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

    if (fixed && extended) || (files && count) || (context && (files || count)) {
        return None;
    }
    let (pat_value, pat_original) = pattern?;
    if extended {
        if has_ere_backref(pat_value) {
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

    let mut args = vec!["bykit find"];
    args.extend(flags);
    args.extend(["-e", pat_original, "--"]);
    args.extend(paths.into_iter().map(|(_, original)| original));
    Some(args.join(" "))
}

fn forbidden_test_flag(word: &str) -> bool {
    let flag = word.split_once('=').map_or(word, |(name, _)| name);
    matches!(
        flag,
        "--watch" | "-w" | "--ui" | "--debug" | "--headed" | "--inspect" | "--inspect-brk"
    )
}

/// A one-shot test run: a known runner, optionally through `npx`, `pnpm exec`, `yarn` or
/// `python -m`, followed by test paths, name filters or allowlisted one-shot flags.
/// Interactive or unknown flags stay unrewritten because some (`--watch`, `-w`, `--ui`,
/// `--debug`, `--headed`, `--inspect`, `--inspect-brk`) wait for a person.
fn test_run(words: &[&str]) -> bool {
    let (is_cargo, runner) = match words {
        ["npm" | "pnpm" | "yarn", "test", rest @ ..] => (false, rest),
        ["pnpm", "--filter", pkg, "test", rest @ ..]
            if !pkg.is_empty() && !pkg.starts_with('-') =>
        {
            (false, rest)
        }
        ["pnpm", filter, "test", rest @ ..]
            if filter
                .strip_prefix("--filter=")
                .is_some_and(|pkg| !pkg.is_empty() && !pkg.starts_with('-')) =>
        {
            (false, rest)
        }
        ["cargo", "test", rest @ ..] => (true, rest),
        ["npx" | "yarn", "vitest", "run", rest @ ..]
        | ["pnpm", "exec", "vitest", "run", rest @ ..]
        | ["vitest", "run", rest @ ..] => (false, rest),
        ["npx" | "yarn", "vp", "test", "run", rest @ ..]
        | ["pnpm", "exec", "vp", "test", "run", rest @ ..]
        | ["vp", "test", "run", rest @ ..] => (false, rest),
        ["npx" | "yarn", "playwright", "test", rest @ ..]
        | ["pnpm", "exec", "playwright", "test", rest @ ..]
        | ["playwright", "test", rest @ ..] => (false, rest),
        ["python" | "python3" | "py", "-m", "pytest", rest @ ..] | ["pytest", rest @ ..] => {
            (false, rest)
        }
        _ => return false,
    };

    let mut index = 0;
    let mut after_double_dash = false;
    while index < runner.len() {
        let word = runner[index];
        if word == "--" {
            if after_double_dash {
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
            if matches!(
                flag,
                "--config" | "--testNamePattern" | "--filter" | "--reporter"
            ) && !value.is_empty()
                && !value.starts_with('-')
            {
                index += 1;
                continue;
            }
            return false;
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
            "--run" | "--no-color" => {
                index += 1;
            }
            "--nocapture" if is_cargo && after_double_dash => {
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

fn rewrite(command: &str, cwd: &Path, powershell: bool, timeout: Option<u64>) -> Option<String> {
    if let Some((dir_literal, dir_original, rest)) = parse_cd_prefix(command, powershell) {
        let target_cwd = resolve_cd_dir(cwd, dir_literal, powershell)?;
        let rewritten = rewrite_single(rest, &target_cwd, powershell, timeout)?;
        return Some(format!("cd {dir_original} && {rewritten}"));
    }
    rewrite_single(command, cwd, powershell, timeout)
}

fn format_test_run(command: &str, timeout: Option<u64>) -> String {
    // Claude's timeout is milliseconds. Its outer deadline stays in the
    // input, but bykit must not impose a shorter 300-second default.
    let timeout = timeout
        .filter(|&ms| ms > 300_000)
        .map(|ms| ms.div_ceil(1000));
    match timeout {
        Some(seconds) => format!("bykit run --timeout {seconds} -- {}", command.trim()),
        None => format!("bykit run -- {}", command.trim()),
    }
}

/// Strips a single trailing output-truncation pipe (`[2>&1] | tail|head -n N|-N`)
/// from a command string. Returns `None` for any other pipe, redirection, or compound.
fn strip_test_truncation_pipe(command: &str) -> Option<&str> {
    if command.contains(['\n', '\r']) {
        return None;
    }
    let mut quote: Option<char> = None;
    let mut pipe_at: Option<usize> = None;
    let mut chars = command.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '|' => {
                if pipe_at.is_some() || matches!(chars.peek(), Some(&(_, '|' | '&'))) {
                    return None;
                }
                pipe_at = Some(index);
            }
            _ => {}
        }
    }
    if quote.is_some() {
        return None;
    }
    let pipe = pipe_at?;
    let (left, right) = (&command[..pipe], &command[pipe + 1..]);
    let tokens: Vec<&str> = right
        .split([' ', '\t'])
        .filter(|token| !token.is_empty())
        .collect();
    let positive_digits = |word: &str| {
        !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit()) && positive(word).is_some()
    };
    let valid_sink = match tokens.as_slice() {
        ["tail" | "head", "-n", count] => positive_digits(count),
        ["tail" | "head", flag] => flag
            .strip_prefix("-n")
            .or_else(|| flag.strip_prefix('-'))
            .is_some_and(positive_digits),
        _ => false,
    };
    if !valid_sink {
        return None;
    }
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
fn rewrite_git_diff(parsed: &[Word<'_>], cwd: &Path) -> Option<String> {
    if parsed.len() < 2 || parsed[0].0 != "git" || parsed[1].0 != "diff" {
        return None;
    }
    let mut staged = false;
    let mut stat = false;
    let mut saw_double_dash = false;
    let mut pre: Vec<Word<'_>> = Vec::new();
    let mut post: Vec<Word<'_>> = Vec::new();

    for &(word, original) in &parsed[2..] {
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
    if let Some((_, original)) = rev {
        if is_range {
            args.push(original);
        } else {
            args.extend(["--base", original]);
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

fn rewrite_single(
    command: &str,
    cwd: &Path,
    powershell: bool,
    timeout: Option<u64>,
) -> Option<String> {
    if let Some(inner) = strip_test_truncation_pipe(command) {
        let parsed = literal_words(inner, powershell, false)?;
        if parsed
            .first()
            .is_some_and(|(value, original)| value != original)
        {
            return None;
        }
        let words: Vec<_> = parsed.iter().map(|&(value, _)| value).collect();
        return test_run(&words).then(|| format_test_run(inner, timeout));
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
        _ if test_run(&words) => Some(format_test_run(command, timeout)),
        ["rg", ..] => rewrite_rg(&parsed),
        ["grep", ..] => rewrite_grep(&parsed, cwd),
        ["git", "diff", ..] => rewrite_git_diff(&parsed, cwd),
        ["cat", path] if file(path) => Some(format!("bykit read -- {}", parsed[1].1)),
        ["head", "-n", count, _] => range(3, 1, positive(count)?),
        ["sed", "-n", address, _] => {
            let (first, last) = address.strip_suffix('p')?.split_once(',')?;
            range(3, positive(first)?, positive(last)?)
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

#[cfg(test)]
mod tests {
    use super::*;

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
