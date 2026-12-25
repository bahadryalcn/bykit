use crate::{input, search::plural, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{BufRead, BufReader, ErrorKind, Write},
    path::{Path, PathBuf},
    sync::OnceLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub(crate) mod audit;

pub(crate) fn state_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
    }
    .map(|p| p.join("bykit"))
}

fn path() -> Option<PathBuf> {
    state_dir().map(|p| p.join("stats.jsonl"))
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    ts: u64,
    cmd: String,
    cwd_hash: String,
    exit: i32,
    out_chars: usize,
    truncated_chars: usize,
    ms: u128,
    #[serde(default)]
    page: Option<serde_json::Value>,
    /// Why a call failed (see `reason`, or a caller-supplied category); absent on success.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    /// Fixed browser operation name, never a URL, selector or other argument.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    timeout_phase: Option<String>,
    /// The bykit version that wrote the record; absent on records from before 0.2.6.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    v: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    raw_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    out_bytes: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    batch: Option<BatchMetrics>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hook_outcome: Option<String>,
    #[serde(
        default,
        deserialize_with = "read_summary_kind",
        skip_serializing_if = "Option::is_none"
    )]
    summary_kind: Option<SummaryKind>,
}

fn read_summary_kind<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<SummaryKind>, D::Error> {
    Ok(Option::<serde_json::Value>::deserialize(d)?
        .map(|value| SummaryKind::deserialize(value).unwrap_or(SummaryKind::Unknown)))
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SummaryKind {
    Plain,
    Full,
    Generic,
    Unavailable,
    Pytest,
    CargoTest,
    Tsc,
    Eslint,
    Vitest,
    Playwright,
    Jest,
    GoTest,
    NpmInstall,
    DockerBuild,
    GhLogs,
    Ruff,
    Mypy,
    Pyright,
    Dotnet,
    Gradle,
    Maven,
    Dart,
    #[serde(other)]
    Unknown,
}

impl SummaryKind {
    fn name(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Full => "full",
            Self::Generic => "generic",
            Self::Unavailable => "unavailable",
            Self::Pytest => "pytest",
            Self::CargoTest => "cargo_test",
            Self::Tsc => "tsc",
            Self::Eslint => "eslint",
            Self::Vitest => "vitest",
            Self::Playwright => "playwright",
            Self::Jest => "jest",
            Self::GoTest => "go_test",
            Self::NpmInstall => "npm_install",
            Self::DockerBuild => "docker_build",
            Self::GhLogs => "gh_logs",
            Self::Ruff => "ruff",
            Self::Mypy => "mypy",
            Self::Pyright => "pyright",
            Self::Dotnet => "dotnet",
            Self::Gradle => "gradle",
            Self::Maven => "maven",
            Self::Dart => "dart",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Copy)]
pub struct RunOutput {
    pub raw_bytes: u64,
    pub summary_kind: SummaryKind,
    /// The output was shown as the answer of a command that prints files.
    pub answered: bool,
}

/// Failure categories for every command but `edit`, checked in order against the first
/// error line; the first family with a matching (case-sensitive) needle wins.
const FAMILIES: &[(&str, &[&str])] = &[
    (
        "io",
        &[
            "os error",
            "no such database",
            "not a directory",
            "path does not exist",
            "unable to open",
            "must open or create its -wal",
            "database is locked",
            "changed during validation",
        ],
    ),
    (
        "path_syntax",
        &[
            "invalid path",
            "unclosed index",
            "index must",
            "error parsing glob",
            "regex parse error",
        ],
    ),
    (
        "not_found",
        &[
            "not found",
            "no such table",
            "no such column",
            "no such function",
            "no element matches",
            "no element matched",
            "out of bounds",
            "falls outside",
            "no data files",
            "wrong container",
            "expected object",
            "expected array",
            "matched 0 declarations",
            "not inside a declaration",
            "declarations, so",
            "with no size",
            "unknown check",
            "not a text field",
        ],
    ),
    ("multiple_matches", &["declarations; select one"]),
    ("read_only", &["read-only", "readonly"]),
    (
        "sql_syntax",
        &[
            "syntax error",
            "one statement",
            "incomplete input",
            "unrecognized token",
        ],
    ),
    (
        "timeout",
        &[
            "timed out",
            "(deadline)",
            "deadline exceeded",
            "still in use",
            "still running",
        ],
    ),
    (
        "refused",
        &[
            "refusing",
            "could not kill",
            "could not be stopped",
            "could not be checked",
            "not visible",
            "exceeds --max",
        ],
    ),
    (
        "usage",
        &[
            "expects",
            "needs",
            "takes one",
            "must be",
            "must not",
            "must satisfy",
            "requires",
            "invalid range",
            "invalid --since",
            "invalid session name",
            "invalid port",
            "invalid URL",
            "unsupported URL scheme",
            "has no page yet",
            "contains NUL",
            "empty command",
            "empty query",
            "not paged",
            "not URLs",
            "unrecognized file type",
        ],
    ),
    (
        "browser",
        &[
            "no Chromium",
            "BYKIT_BROWSER",
            "browser",
            "DevTools",
            "is busy",
            "exited at once",
            "cannot read the start time",
        ],
    ),
    ("network", &["cannot load", "net::ERR"]),
    ("script", &["page script failed"]),
    ("git", &["git exit"]),
    (
        "data",
        &[
            "at line",
            "-->",
            "not a readable PNG",
            "PNG too large",
            "indexed PNG",
            "not a database",
            "UTF-8",
            "UTF-16",
            "expected an object",
        ],
    ),
];

/// A short failure category from the first non-empty error line, so `stats` shows what to
/// improve next. Always `Some` (`other` when nothing matches); `edit` has its own table.
pub fn reason(cmd: &str, message: &str) -> Option<&'static str> {
    let first = message
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or(message);
    if cmd != "edit" {
        if cmd.starts_with("mcp.")
            && [
                "invalid batch plan:",
                "Invalid argument:",
                "Unknown argument:",
                "Missing argument:",
                "Expected an arguments object",
            ]
            .iter()
            .any(|prefix| first.starts_with(prefix))
        {
            return Some("schema");
        }
        // `invalid --click "#a["`: a CSS selector the browser rejected.
        if first.starts_with("invalid --") && first.contains(" \"") {
            return Some("path_syntax");
        }
        // `wait` gave up; the target's last error (often an os error) follows.
        if first.starts_with("not ready after") {
            return Some("timeout");
        }
        return Some(
            FAMILIES
                .iter()
                .find(|(_, needles)| needles.iter().any(|needle| first.contains(needle)))
                .map_or("other", |(name, _)| name),
        );
    }
    // Of several failed edits, the first one counts: the others can follow from it.
    let first = if first.ends_with("edits failed; nothing was written") {
        let edit = message.lines().find(|line| line.starts_with("edit "));
        edit.unwrap_or(first)
    } else {
        first
    };
    let matched = regex::Regex::new(r"matched (\d+) times").expect("constant regex");
    Some(if first.contains("os error") {
        "io"
    } else if let Some(count) = matched.captures(first) {
        if &count[1] == "0" {
            "not_found"
        } else {
            "multiple_matches"
        }
    } else if first.contains("not found") {
        "not_found"
    } else if first.contains("file exists") {
        "exists"
    } else if ["line tag", "earlier edits", "changed during validation"]
        .iter()
        .any(|needle| first.contains(needle))
    {
        "changed"
    } else if [
        "edit plan",
        "hunk",
        "fragment",
        "in patch",
        "*** End Patch",
        "needs a path",
        "cannot include",
        "need non-empty",
        "must not be empty",
        "must name a file",
        "needs new",
        "requires create",
        "invalid UTF-16",
        "expected",
        "missing field",
        "unknown field",
    ]
    .iter()
    .any(|needle| first.contains(needle))
    {
        "schema"
    } else {
        "other"
    })
}

/// `BYKIT_STATS=off` (or `0`, `false`, `no`; any case) turns logging off for one process
/// tree (tests, benchmarks).
pub(crate) fn opted_out() -> bool {
    std::env::var("BYKIT_STATS").is_ok_and(|value| {
        ["off", "0", "false", "no"]
            .iter()
            .any(|off| value.trim().eq_ignore_ascii_case(off))
    })
}

#[derive(Default, Clone, Copy, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct BatchMetrics {
    pub ok: usize,
    pub no_matches: usize,
    pub partial: usize,
    pub errors: usize,
    pub unchanged: usize,
    pub changed: usize,
    pub suppressed: usize,
    pub duplicates: usize,
    pub symbol_items: usize,
    pub auto_outlines: usize,
}

pub enum Measurement {
    Mcp(Option<&'static str>, Option<BatchMetrics>),
    Run(RunOutput, usize),
    /// The agent, the outcome and, for shortened output, its bytes before and after.
    Hook(&'static str, &'static str, Option<(u64, usize)>),
}

pub(crate) fn known_agent(value: &str) -> Option<&'static str> {
    [
        "claude",
        "codex",
        "gemini",
        "opencode",
        "grok",
        "antigravity",
        "cursor",
        "windsurf",
        "hermes",
        "pi",
        "omp",
        "fx",
        "generic-acp",
    ]
    .into_iter()
    .find(|name| value.eq_ignore_ascii_case(name))
}

const ENV_AGENT_MARKERS: &[(&str, &str)] = &[
    ("CLAUDECODE", "claude"),
    ("CLAUDE_CODE_ENTRYPOINT", "claude"),
    ("CLAUDE_CODE_SSE_PORT", "claude"),
    ("CODEX_THREAD_ID", "codex"),
    ("CODEX_SANDBOX", "codex"),
    ("CODEX_CI", "codex"),
    ("CODEX_MANAGED_BY_NPM", "codex"),
    ("ANTIGRAVITY_AGENT", "antigravity"),
    ("ANTIGRAVITY_CONVERSATION_ID", "antigravity"),
    ("ANTIGRAVITY_LS_ADDRESS", "antigravity"),
    ("AGY_ACP_FORCE_FILE_STORAGE", "antigravity"),
    ("OPENCODE", "opencode"),
    ("OPENCODE_CLIENT", "opencode"),
    ("GEMINI_CLI", "gemini"),
    ("CURSOR_AGENT", "cursor"),
    ("CURSOR_TRACE_ID", "cursor"),
    ("WINDSURF_AGENT", "windsurf"),
];

fn env_marker_set(key: &str) -> bool {
    std::env::var(key).is_ok_and(|s| !s.is_empty() && s != "0" && s != "false")
}

fn agent_from_env_markers() -> Option<&'static str> {
    let mut found = None;
    for &(key, agent) in ENV_AGENT_MARKERS {
        if !env_marker_set(key) {
            continue;
        }
        match found {
            None => found = Some(agent),
            Some(prev) if prev == agent => {}
            Some(_) => return None,
        }
    }
    found
}

fn exe_stem(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name).trim();
    let lower = base.to_ascii_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_owned()
}

pub(crate) fn agent_from_exe_name(name: &str) -> Option<&'static str> {
    let stem = exe_stem(name);
    let matches_prefix = |prefix: &str| {
        stem == prefix
            || stem
                .strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with('-') || rest.starts_with('_'))
    };
    if matches_prefix("agy") || matches_prefix("antigravity") {
        Some("antigravity")
    } else if matches_prefix("codex") {
        Some("codex")
    } else if matches_prefix("claude") {
        Some("claude")
    } else if matches_prefix("opencode") {
        Some("opencode")
    } else if matches_prefix("gemini") {
        Some("gemini")
    } else if matches_prefix("cursor") {
        Some("cursor")
    } else if matches_prefix("windsurf") {
        Some("windsurf")
    } else if matches_prefix("grok") {
        Some("grok")
    } else if matches_prefix("hermes") {
        Some("hermes")
    } else {
        None
    }
}

fn is_launcher_wrapper(name: &str) -> bool {
    matches!(
        exe_stem(name).as_str(),
        "cmd"
            | "pwsh"
            | "powershell"
            | "sh"
            | "bash"
            | "zsh"
            | "dash"
            | "fish"
            | "nu"
            | "node"
            | "nodejs"
            | "npm"
            | "npx"
            | "pnpm"
            | "bun"
            | "deno"
            | "bykit"
            | "env"
            | "conhost"
    )
}

#[cfg(windows)]
fn detect_parent_agent() -> Option<&'static str> {
    use std::collections::HashMap;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    let mut table: HashMap<u32, (u32, String)> = HashMap::new();
    // SAFETY: snapshot handle is checked before use and closed; `entry` is zeroed with `dwSize` set.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let exe = String::from_utf16_lossy(&entry.szExeFile[..len]);
            table.insert(entry.th32ProcessID, (entry.th32ParentProcessID, exe));
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    let mut pid = table.get(&std::process::id())?.0;
    for _ in 0..6 {
        if pid == 0 {
            return None;
        }
        let (ppid, exe) = table.get(&pid)?;
        if let Some(agent) = agent_from_exe_name(exe) {
            return Some(agent);
        }
        if !is_launcher_wrapper(exe) || *ppid == pid {
            return None;
        }
        pid = *ppid;
    }
    None
}

#[cfg(target_os = "linux")]
fn detect_parent_agent() -> Option<&'static str> {
    fn proc_parent_and_comm(pid: u32) -> Option<(u32, String)> {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let after = stat.rsplit_once(')')?.1;
        let ppid = after.split_whitespace().nth(1)?.parse::<u32>().ok()?;
        let comm = fs::read_to_string(format!("/proc/{pid}/comm"))
            .ok()?
            .trim()
            .to_owned();
        Some((ppid, comm))
    }
    let (mut pid, _) = proc_parent_and_comm(std::process::id())?;
    for _ in 0..6 {
        if pid <= 1 {
            return None;
        }
        let (ppid, comm) = proc_parent_and_comm(pid)?;
        if let Some(agent) = agent_from_exe_name(&comm) {
            return Some(agent);
        }
        if !is_launcher_wrapper(&comm) || ppid == pid {
            return None;
        }
        pid = ppid;
    }
    None
}

#[cfg(target_os = "macos")]
fn detect_parent_agent() -> Option<&'static str> {
    fn ps_parent_and_comm(pid: u32) -> Option<(u32, String)> {
        let out = std::process::Command::new("ps")
            .args(["-o", "ppid=,comm=", "-p", &pid.to_string()])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let line = std::str::from_utf8(&out.stdout).ok()?.trim();
        let (ppid_s, comm) = line.split_once(char::is_whitespace)?;
        let ppid = ppid_s.trim().parse::<u32>().ok()?;
        Some((ppid, comm.trim().to_owned()))
    }
    let (mut pid, _) = ps_parent_and_comm(std::process::id())?;
    for _ in 0..6 {
        if pid <= 1 {
            return None;
        }
        let (ppid, comm) = ps_parent_and_comm(pid)?;
        if let Some(agent) = agent_from_exe_name(&comm) {
            return Some(agent);
        }
        if !is_launcher_wrapper(&comm) || ppid == pid {
            return None;
        }
        pid = ppid;
    }
    None
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn detect_parent_agent() -> Option<&'static str> {
    None
}

fn agent_from_parent() -> Option<&'static str> {
    static PARENT_AGENT: OnceLock<Option<&'static str>> = OnceLock::new();
    *PARENT_AGENT.get_or_init(detect_parent_agent)
}

fn resolve_agent(mcp_client: Option<&'static str>) -> Option<&'static str> {
    if let Ok(value) = std::env::var("BYKIT_AGENT") {
        return known_agent(value.trim());
    }
    mcp_client
        .or_else(agent_from_env_markers)
        .or_else(agent_from_parent)
}

pub fn hook(
    agent: &'static str,
    outcome: &'static str,
    elapsed: Duration,
    cwd: &std::path::Path,
    sizes: Option<(u64, usize)>,
) {
    // Never apply the host's consent to an event from a different project. Antigravity starts
    // the hook outside the workspace, so move there: consent and the hash then come from the
    // project the event names.
    let here = std::env::current_dir().is_ok_and(|p| {
        p == cwd
            || p.canonicalize()
                .is_ok_and(|p| cwd.canonicalize().is_ok_and(|c| c == p))
    });
    if opted_out()
        || !(here || std::env::set_current_dir(cwd).is_ok())
        || !crate::config::load().is_ok_and(|cfg| cfg.stats_enabled)
    {
        return;
    }
    log(
        "hook",
        0,
        0,
        0,
        elapsed,
        true,
        None,
        None,
        None,
        Some(Measurement::Hook(agent, outcome, sizes)),
    );
}

// One flat record per invocation; a parameter struct would only rename these fields.
// `reason` may be any short category: `reason()` output or one the caller chose.
#[allow(clippy::too_many_arguments)]
pub fn log(
    cmd: &str,
    exit: i32,
    out_chars: usize,
    truncated_chars: usize,
    elapsed: Duration,
    enabled: bool,
    page: Option<serde_json::Value>,
    reason: Option<&str>,
    timeout_phase: Option<&str>,
    measurement: Option<Measurement>,
) {
    if !enabled || opted_out() {
        return;
    }
    let attempt = || -> std::io::Result<()> {
        let Some(path) = path() else {
            return Ok(());
        };
        let cwd = std::env::current_dir()?.to_string_lossy().into_owned();
        // Stable FNV-1a; only a one-way directory identifier is logged.
        let hash = cwd.bytes().fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
        let mut batch = None;
        let mut hook_sizes = None;
        let (run_output, out_bytes, agent, hook_outcome) = match measurement {
            Some(Measurement::Mcp(client, counts)) => {
                batch = counts;
                (None, None, resolve_agent(client), None)
            }
            Some(Measurement::Run(run, bytes)) => {
                (Some(run), Some(bytes), resolve_agent(None), None)
            }
            Some(Measurement::Hook(agent, outcome, sizes)) => {
                hook_sizes = sizes;
                let shown = sizes.map(|(_, shown)| shown);
                (None, shown, known_agent(agent), Some(outcome.to_owned()))
            }
            None => (None, None, resolve_agent(None), None),
        };
        let entry = Entry {
            batch,
            out_bytes,
            agent: agent.map(str::to_owned),
            hook_outcome,
            ts: now(),
            cmd: cmd.into(),
            cwd_hash: format!("{hash:016x}"),
            exit,
            out_chars,
            truncated_chars,
            ms: elapsed.as_millis(),
            page,
            reason: reason.map(str::to_owned),
            timeout_phase: timeout_phase.map(str::to_owned),
            v: Some(env!("CARGO_PKG_VERSION").into()),
            raw_bytes: run_output
                .map(|data| data.raw_bytes)
                .or(hook_sizes.map(|(raw, _)| raw)),
            summary_kind: run_output.map(|data| data.summary_kind),
        };
        let mut line = serde_json::to_vec(&entry)?;
        line.push(b'\n');
        let open = || OpenOptions::new().create(true).append(true).open(&path);
        // The folder is only missing the first time; creating it on every call would cost
        // file system calls on every invocation.
        let mut file = match open() {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                fs::create_dir_all(path.parent().expect("stats parent"))?;
                open()?
            }
            file => file?,
        };
        file.write_all(&line)
    };
    let _ = attempt();
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Totals {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    agents: BTreeMap<String, AgentTotals>,
    count: usize,
    out_chars: usize,
    truncated_chars: usize,
    failures: usize,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    reasons: BTreeMap<String, usize>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    timeout_phases: BTreeMap<String, usize>,
    /// Per writing version (`unversioned` for records without `v`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    versions: BTreeMap<String, VersionTotals>,
    /// Requested page buckets: `1`, `2+` or `all`; commands that never page are absent.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pages: BTreeMap<String, usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    run_output: Option<RunTotals>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct RunTotals {
    count: usize,
    raw_bytes: u128,
    out_chars: usize,
    kinds: BTreeMap<String, usize>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct AgentTotals {
    #[serde(skip_serializing_if = "Option::is_none")]
    routing: Option<Routing>,
    #[serde(skip_serializing_if = "Option::is_none")]
    batch: Option<BatchMetrics>,
    mcp_calls: usize,
    calls: usize,
    measured: usize,
    raw_bytes: u128,
    out_bytes: u128,
    saved_bytes: i128,
    outcomes: BTreeMap<String, usize>,
}

/// Derived only at report time. A rewrite decision is not proof that a command
/// ran. CLI records include both explicit and rewritten invocations; there is
/// no pairing identifier, so never infer provenance from timestamps.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Routing {
    invocations: usize,
    cli: usize,
    mcp_specialist: usize,
    mcp_batch: usize,
    mcp_other: usize,
    hook_events: usize,
    other_events: usize,
}

impl Routing {
    fn enabled() -> bool {
        std::env::var("BYKIT_STATS").is_ok_and(|v| v.trim().eq_ignore_ascii_case("routing"))
    }

    fn record(&mut self, entry: &Entry) {
        match entry.cmd.as_str() {
            "hook" if entry.hook_outcome.is_some() => self.hook_events += 1,
            "hook" | "stats" | "mcp" | "mcp.refresh" => self.other_events += 1,
            "mcp.batch" => self.mcp_batch += 1,
            "mcp.diff" | "mcp.find" | "mcp.json" | "mcp.log" | "mcp.read" | "mcp.sql"
            | "mcp.symbol" => self.mcp_specialist += 1,
            "mcp.page" => self.mcp_other += 1,
            cmd if cmd.starts_with("mcp.") => self.other_events += 1,
            _ => self.cli += 1,
        }
        self.invocations = self.cli + self.mcp_specialist + self.mcp_batch + self.mcp_other;
    }
}

fn agent_name(entry: &Entry) -> &'static str {
    entry
        .agent
        .as_deref()
        .and_then(known_agent)
        .unwrap_or("unknown")
}

fn track_agent(agents: &mut BTreeMap<String, AgentTotals>, entry: &Entry, routing: bool) {
    let total = agents.entry(agent_name(entry).into()).or_default();
    if routing {
        total
            .routing
            .get_or_insert_with(Routing::default)
            .record(entry);
    }
    total.calls += 1;
    if entry.cmd.starts_with("mcp.") {
        total.mcp_calls += 1;
    }
    if let Some(b) = entry.batch {
        let t = total.batch.get_or_insert_with(BatchMetrics::default);
        t.ok += b.ok;
        t.no_matches += b.no_matches;
        t.partial += b.partial;
        t.errors += b.errors;
        t.unchanged += b.unchanged;
        t.changed += b.changed;
        t.suppressed += b.suppressed;
        t.duplicates += b.duplicates;
        t.symbol_items += b.symbol_items;
        t.auto_outlines += b.auto_outlines;
    }
    if let Some(outcome) = &entry.hook_outcome {
        *total.outcomes.entry(outcome.clone()).or_default() += 1;
    }
    if !matches!(entry.cmd.as_str(), "run" | "check") {
        return;
    }
    if let (Some(raw), Some(out)) = (entry.raw_bytes, entry.out_bytes) {
        total.measured += 1;
        total.raw_bytes += u128::from(raw);
        total.out_bytes += out as u128;
        total.saved_bytes += i128::from(raw) - out as i128;
    }
}
#[derive(Default, Serialize)]
struct VersionTotals {
    count: usize,
    failures: usize,
}
const UNVERSIONED: &str = "unversioned";

/// Oldest first: `unversioned`, then numeric version order (0.2.10 after 0.2.9).
fn version_key(version: &str) -> (bool, Vec<u64>, String) {
    let numbers = version
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().unwrap_or(u64::MAX))
        .collect();
    (version != UNVERSIONED, numbers, version.to_owned())
}

fn page_bucket(page: &serde_json::Value) -> Option<&'static str> {
    match page {
        serde_json::Value::String(s) if s == "all" => Some("all"),
        serde_json::Value::Number(n) => Some(if n.as_u64() == Some(1) { "1" } else { "2+" }),
        _ => None,
    }
}
pub(crate) fn parse_since(since: Option<&str>) -> Result<u64> {
    let seconds = if let Some(since) = since {
        let (number, multiplier) = if let Some(n) = since.strip_suffix('d') {
            (n, 86400u64)
        } else if let Some(n) = since.strip_suffix('h') {
            (n, 3600)
        } else if let Some(n) = since.strip_suffix('m') {
            (n, 60)
        } else {
            return Err(input("--since expects a duration such as 7d, 24h or 30m"));
        };
        number
            .parse::<u64>()
            .ok()
            .and_then(|n| n.checked_mul(multiplier))
            .ok_or_else(|| input("invalid --since duration"))?
    } else {
        u64::MAX
    };
    Ok(now().saturating_sub(seconds))
}

fn read_entries_from_path(
    file_path: Option<&Path>,
    since: Option<&str>,
    mut visit: impl FnMut(Entry),
) -> Result<()> {
    let cutoff = parse_since(since)?;
    let file = match file_path.map(fs::File::open) {
        Some(Ok(file)) => Some(file),
        Some(Err(error)) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
        _ => None,
    };
    let Some(file) = file else {
        return Ok(());
    };
    let mut reader = BufReader::new(file);
    let mut line = Vec::new();
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        // A partial append or malformed UTF-8 affects only its own record.
        let Ok(entry) = serde_json::from_slice::<Entry>(&line) else {
            continue;
        };
        // `cli` lines with a reason are argument errors outside any subcommand; older
        // `cli` lines without one stay hidden.
        if entry.ts < cutoff || (entry.cmd == "cli" && entry.reason.is_none()) {
            continue;
        }
        visit(entry);
    }
    Ok(())
}

fn read_entries(since: Option<&str>, visit: impl FnMut(Entry)) -> Result<()> {
    let p = path();
    read_entries_from_path(p.as_deref(), since, visit)
}

pub fn summary(since: Option<&str>, json: bool) -> Result<String> {
    let mut totals: BTreeMap<String, Totals> = BTreeMap::new();
    let routing = Routing::enabled();
    let mut routes = BTreeMap::<&str, Routing>::new();
    read_entries(since, |entry| {
        let is_run = matches!(entry.cmd.as_str(), "run" | "check");
        let total = totals.entry(entry.cmd.clone()).or_default();
        if routing && !json {
            routes.entry(agent_name(&entry)).or_default().record(&entry);
        }
        if (routing && json)
            || entry.agent.is_some()
            || is_run
            || entry.hook_outcome.is_some()
            || entry.cmd.starts_with("mcp.")
        {
            track_agent(&mut total.agents, &entry, routing && json);
        }
        total.count += 1;
        total.out_chars += entry.out_chars;
        total.truncated_chars += entry.truncated_chars;
        total.failures += usize::from(entry.exit != 0);
        if let (true, Some(raw_bytes), Some(kind)) = (is_run, entry.raw_bytes, entry.summary_kind) {
            let run = total.run_output.get_or_insert_with(RunTotals::default);
            run.count += 1;
            run.raw_bytes += u128::from(raw_bytes);
            run.out_chars += entry.out_chars;
            *run.kinds.entry(kind.name().into()).or_default() += 1;
        }
        if let Some(phase) = entry.timeout_phase {
            *total.timeout_phases.entry(phase).or_default() += 1;
        }
        if let Some(reason) = entry.reason {
            *total.reasons.entry(reason).or_default() += 1;
        }
        let version = entry.v.unwrap_or_else(|| UNVERSIONED.into());
        let per_version = total.versions.entry(version).or_default();
        per_version.count += 1;
        per_version.failures += usize::from(entry.exit != 0);
        if let Some(bucket) = entry.page.as_ref().and_then(page_bucket) {
            *total.pages.entry(bucket.into()).or_default() += 1;
        }
    })?;
    if json {
        return Ok(serde_json::to_string(&totals)?);
    }
    if totals.is_empty() {
        return Ok("No recorded invocations".into());
    }
    let mut window_versions: Vec<&String> =
        totals.values().flat_map(|t| t.versions.keys()).collect();
    window_versions.sort_unstable();
    window_versions.dedup();
    let mixed = window_versions.len() > 1;
    let mut output = String::new();
    if !routes.is_empty() {
        use std::fmt::Write;
        output.push_str("Routing (CLI includes rewrites, hook events counted separately)\n");
        for (agent, r) in routes {
            let _ = writeln!(
                output,
                "  {agent}: {} ({} CLI, {} specialist MCP, {} batch MCP, {} other MCP), {}, {}",
                plural(r.invocations, "invocation"),
                r.cli,
                r.mcp_specialist,
                r.mcp_batch,
                r.mcp_other,
                plural(r.hook_events, "hook event"),
                plural(r.other_events, "other event"),
            );
        }
    }
    output.push_str(&totals
        .into_iter()
        .map(|(cmd, t)| {
            let mut line = format!(
                "{cmd}: {}, {}, {} saved, {}",
                plural(t.count, "call"),
                plural(t.out_chars, "output char"),
                plural(t.truncated_chars, "truncated char"),
                plural(t.failures, "failure")
            );
            if !t.reasons.is_empty() {
                let mut reasons: Vec<_> = t.reasons.iter().collect();
                reasons.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
                let parts: Vec<String> = reasons
                    .iter()
                    .map(|(reason, count)| format!("{reason} {count}"))
                    .collect();
                line.push_str(&format!(" ({})", parts.join(" · ")));
            }
            if !t.timeout_phases.is_empty() {
                let phases: Vec<_> = t
                    .timeout_phases
                    .iter()
                    .map(|(phase, count)| format!("{phase} {count}"))
                    .collect();
                line.push_str(&format!("; timeout phases: {}", phases.join(" · ")));
            }
            if mixed {
                let mut versions: Vec<_> = t.versions.iter().collect();
                versions.sort_by_cached_key(|(version, _)| version_key(version));
                let parts: Vec<String> = versions
                    .iter()
                    .map(|(version, v)| format!("{version}: {}/{} failed", v.failures, v.count))
                    .collect();
                line.push_str(&format!(" [{}]", parts.join(" · ")));
            }
            let pages: Vec<String> = ["2+", "all"]
                .iter()
                .filter_map(|bucket| t.pages.get(*bucket).map(|n| format!("{bucket} ×{n}")))
                .collect();
            if !pages.is_empty() {
                line.push_str(&format!("; pages: {}", pages.join(" · ")));
            }
            if let Some(run) = t.run_output {
                let kinds: Vec<String> = run
                    .kinds
                    .iter()
                    .map(|(kind, count)| format!("{kind} {count}"))
                    .collect();
                line.push_str(&format!(
                    "; measured: {}, {} log bytes at wait end, {} including footer/newline/JSON ({})",
                    plural(run.count, "call"),
                    run.raw_bytes,
                    plural(run.out_chars, "printed Unicode char"),
                    kinds.join(" · ")
                ));
            }
            for (agent, stats) in t.agents {
                if stats.measured == 0 && stats.outcomes.is_empty() && stats.mcp_calls == 0 { continue; }
                line.push_str(&format!("\n  {agent}"));
                if stats.mcp_calls > 0 {
                    line.push_str(&format!(" {} MCP calls", stats.mcp_calls));
                }
                if let Some(b) = stats.batch {
                    if b.symbol_items + b.auto_outlines > 0 {
                        line.push_str(&format!(", {} symbol requests, {} automatic outlines", b.symbol_items, b.auto_outlines));
                    }
                    if b.duplicates > 0 {
                        line.push_str(&format!(", {} duplicate items shortened", b.duplicates));
                    }
                    line.push_str(&format!(", items: {} ok, {} no matches, {} partial, {} errors; repeat calls: {} unchanged, {} changed, {} shortened", b.ok, b.no_matches, b.partial, b.errors, b.unchanged, b.changed, b.suppressed));
                }
                if stats.measured > 0 {
                    line.push_str(&format!(" {} measured, {} raw bytes, {} printed bytes, {} net bytes saved", stats.measured, stats.raw_bytes, stats.out_bytes, stats.saved_bytes));
                    if stats.raw_bytes > 0 {
                        let change = 100.0 * stats.saved_bytes.unsigned_abs() as f64 / stats.raw_bytes as f64;
                        let direction = match stats.saved_bytes.cmp(&0) {
                            std::cmp::Ordering::Greater => "fewer bytes",
                            std::cmp::Ordering::Less => "more bytes",
                            std::cmp::Ordering::Equal => "change",
                        };
                        line.push_str(&format!(" ({change:.2}% {direction})"));
                    }
                }
                for (outcome, count) in stats.outcomes {
                    line.push_str(&format!(" {outcome} {count}"));
                }
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n"));
    Ok(output)
}

#[derive(Default)]
struct CommandAcc {
    calls: usize,
    failures: usize,
    out_chars: usize,
    truncated_chars: usize,
    total_ms: u128,
    latencies: Vec<u128>,
    reasons: BTreeMap<String, usize>,
    pages: BTreeMap<String, usize>,
    run_output: Option<RunTotals>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct DailyBucket {
    date: String,
    calls: usize,
    failures: usize,
    out_chars: usize,
    truncated_chars: usize,
    raw_bytes: u128,
}

#[derive(Default)]
struct ReasonAcc {
    count: usize,
    last_ts: u64,
    commands: BTreeMap<String, usize>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReasonSummary {
    reason: String,
    count: usize,
    last_ts: u64,
    commands: BTreeMap<String, usize>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RecentFailure {
    ts: u64,
    date: String,
    cmd: String,
    exit: i32,
    reason: String,
    ms: u128,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CommandReport {
    cmd: String,
    calls: usize,
    failures: usize,
    failure_rate: f64,
    out_chars: usize,
    truncated_chars: usize,
    total_ms: u128,
    median_ms: u128,
    reasons: BTreeMap<String, usize>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pages: BTreeMap<String, usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    run_output: Option<RunTotals>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReportTotals {
    calls: usize,
    failures: usize,
    failure_rate: f64,
    total_ms: u128,
    median_ms: u128,
    out_chars: usize,
    truncated_chars: usize,
    run_output: RunTotals,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    agents: BTreeMap<String, AgentTotals>,
    since: Option<String>,
    generated_at: u64,
    totals: ReportTotals,
    commands: Vec<CommandReport>,
    daily: Vec<DailyBucket>,
    reasons: Vec<ReasonSummary>,
    recent_failures: Vec<RecentFailure>,
}

fn median(values: &mut [u128]) -> u128 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        (values[mid - 1] + values[mid]) / 2
    }
}

fn failure_rate(failures: usize, calls: usize) -> f64 {
    if calls == 0 {
        0.0
    } else {
        failures as f64 / calls as f64
    }
}

/// Converts a Unix timestamp in seconds to a UTC `YYYY-MM-DD` string.
fn format_utc_date(ts: u64) -> String {
    let days = (ts / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Honest, measured metrics for the local stats dashboard.
pub fn report(since: Option<&str>) -> Result<serde_json::Value> {
    let mut agents = BTreeMap::new();
    let routing = Routing::enabled();
    let mut total_calls = 0usize;
    let mut total_failures = 0usize;
    let mut total_ms = 0u128;
    let mut total_out_chars = 0usize;
    let mut total_truncated_chars = 0usize;
    let mut all_latencies = Vec::new();
    let mut total_run_output = RunTotals::default();
    let mut by_cmd: BTreeMap<String, CommandAcc> = BTreeMap::new();
    let mut by_day: BTreeMap<String, DailyBucket> = BTreeMap::new();
    let mut by_reason: BTreeMap<String, ReasonAcc> = BTreeMap::new();
    let mut recent_failures: Vec<RecentFailure> = Vec::new();

    read_entries(since, |entry| {
        track_agent(&mut agents, &entry, routing);
        let failed = entry.exit != 0;
        let is_run = matches!(entry.cmd.as_str(), "run" | "check");
        let date = format_utc_date(entry.ts);

        total_calls += 1;
        total_failures += usize::from(failed);
        total_ms = total_ms.saturating_add(entry.ms);
        total_out_chars = total_out_chars.saturating_add(entry.out_chars);
        total_truncated_chars = total_truncated_chars.saturating_add(entry.truncated_chars);
        all_latencies.push(entry.ms);

        let day = by_day.entry(date.clone()).or_insert_with(|| DailyBucket {
            date: date.clone(),
            ..Default::default()
        });
        day.calls += 1;
        day.failures += usize::from(failed);
        day.out_chars = day.out_chars.saturating_add(entry.out_chars);
        day.truncated_chars = day.truncated_chars.saturating_add(entry.truncated_chars);

        let cmd_name = entry.cmd.clone();
        let acc = by_cmd.entry(entry.cmd).or_default();
        acc.calls += 1;
        acc.failures += usize::from(failed);
        acc.out_chars = acc.out_chars.saturating_add(entry.out_chars);
        acc.truncated_chars = acc.truncated_chars.saturating_add(entry.truncated_chars);
        acc.total_ms = acc.total_ms.saturating_add(entry.ms);
        acc.latencies.push(entry.ms);

        if let (true, Some(raw_bytes), Some(kind)) = (is_run, entry.raw_bytes, entry.summary_kind) {
            let rb = u128::from(raw_bytes);
            day.raw_bytes = day.raw_bytes.saturating_add(rb);
            total_run_output.count += 1;
            total_run_output.raw_bytes = total_run_output.raw_bytes.saturating_add(rb);
            total_run_output.out_chars = total_run_output.out_chars.saturating_add(entry.out_chars);
            *total_run_output
                .kinds
                .entry(kind.name().into())
                .or_default() += 1;

            let cmd_run = acc.run_output.get_or_insert_with(RunTotals::default);
            cmd_run.count += 1;
            cmd_run.raw_bytes = cmd_run.raw_bytes.saturating_add(rb);
            cmd_run.out_chars = cmd_run.out_chars.saturating_add(entry.out_chars);
            *cmd_run.kinds.entry(kind.name().into()).or_default() += 1;
        } else if let Some(raw_bytes) = entry.raw_bytes {
            day.raw_bytes = day.raw_bytes.saturating_add(u128::from(raw_bytes));
        }

        if let Some(bucket) = entry.page.as_ref().and_then(page_bucket) {
            *acc.pages.entry(bucket.into()).or_default() += 1;
        }

        if let Some(reason_name) = entry.reason {
            *acc.reasons.entry(reason_name.clone()).or_default() += 1;
            let r = by_reason.entry(reason_name.clone()).or_default();
            r.count += 1;
            r.last_ts = r.last_ts.max(entry.ts);
            *r.commands.entry(cmd_name.clone()).or_default() += 1;
            if failed {
                recent_failures.push(RecentFailure {
                    ts: entry.ts,
                    date,
                    cmd: cmd_name,
                    exit: entry.exit,
                    reason: reason_name,
                    ms: entry.ms,
                });
            }
        } else if failed {
            recent_failures.push(RecentFailure {
                ts: entry.ts,
                date,
                cmd: cmd_name,
                exit: entry.exit,
                reason: "unknown".into(),
                ms: entry.ms,
            });
        }
    })?;

    let mut commands: Vec<CommandReport> = by_cmd
        .into_iter()
        .map(|(cmd, mut acc)| CommandReport {
            cmd,
            calls: acc.calls,
            failures: acc.failures,
            failure_rate: failure_rate(acc.failures, acc.calls),
            out_chars: acc.out_chars,
            truncated_chars: acc.truncated_chars,
            total_ms: acc.total_ms,
            median_ms: median(&mut acc.latencies),
            reasons: acc.reasons,
            pages: acc.pages,
            run_output: acc.run_output,
        })
        .collect();
    commands.sort_by(|a, b| b.calls.cmp(&a.calls).then_with(|| a.cmd.cmp(&b.cmd)));

    let mut reasons: Vec<ReasonSummary> = by_reason
        .into_iter()
        .map(|(reason, acc)| ReasonSummary {
            reason,
            count: acc.count,
            last_ts: acc.last_ts,
            commands: acc.commands,
        })
        .collect();
    reasons.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| b.last_ts.cmp(&a.last_ts))
            .then_with(|| a.reason.cmp(&b.reason))
    });

    recent_failures.sort_by_key(|a| std::cmp::Reverse(a.ts));
    recent_failures.truncate(25);

    let report = Report {
        agents,
        since: since.map(str::to_owned),
        generated_at: now(),
        totals: ReportTotals {
            calls: total_calls,
            failures: total_failures,
            failure_rate: failure_rate(total_failures, total_calls),
            total_ms,
            median_ms: median(&mut all_latencies),
            out_chars: total_out_chars,
            truncated_chars: total_truncated_chars,
            run_output: total_run_output,
        },
        commands,
        daily: by_day.into_values().collect(),
        reasons,
        recent_failures,
    };
    Ok(serde_json::to_value(report)?)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SavingsReport {
    pub since: Option<String>,
    pub total_calls: usize,
    pub measured_calls: usize,
    pub raw_bytes: u64,
    pub emitted_bytes: u64,
    pub saved_bytes: i128,
    pub est_tokens_saved: i128,
    pub reduction_pct: f64,
    pub error_rate_pct: f64,
    pub median_ms: u128,
    pub by_agent: Vec<AgentSavings>,
    pub by_cmd: Vec<CmdSavings>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentSavings {
    pub agent: String,
    pub calls: usize,
    pub measured_calls: usize,
    pub raw_bytes: u64,
    pub emitted_bytes: u64,
    pub saved_bytes: i128,
    pub est_tokens_saved: i128,
    pub reduction_pct: f64,
    pub error_rate_pct: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CmdSavings {
    pub cmd: String,
    pub calls: usize,
    pub measured_calls: usize,
    pub raw_bytes: u64,
    pub emitted_bytes: u64,
    pub saved_bytes: i128,
    pub est_tokens_saved: i128,
    pub reduction_pct: f64,
    pub error_rate_pct: f64,
}

#[derive(Default)]
struct SavingsBucket {
    calls: usize,
    measured_calls: usize,
    failures: usize,
    raw_bytes: u64,
    emitted_bytes: u64,
    saved_bytes: i128,
}

#[derive(Default)]
struct SavingsAcc {
    total_calls: usize,
    measured_calls: usize,
    failures: usize,
    raw_bytes: u64,
    emitted_bytes: u64,
    saved_bytes: i128,
    latencies: Vec<u128>,
    by_agent: BTreeMap<String, SavingsBucket>,
    by_cmd: BTreeMap<String, SavingsBucket>,
}

fn measure_entry(entry: &Entry) -> Option<(u64, u64, i128)> {
    let raw = entry.raw_bytes?;
    let emitted = entry.out_bytes? as u64;
    Some((raw, emitted, i128::from(raw) - i128::from(emitted)))
}

fn pct_round2(part: i128, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        ((part as f64 * 100.0 / total as f64) * 100.0).round() / 100.0
    }
}

impl SavingsAcc {
    fn record(&mut self, entry: &Entry) {
        let failed = usize::from(entry.exit != 0);
        let measured = measure_entry(entry);

        self.total_calls += 1;
        self.failures += failed;
        self.latencies.push(entry.ms);
        if let Some((raw, emitted, saved)) = measured {
            self.measured_calls += 1;
            self.raw_bytes = self.raw_bytes.saturating_add(raw);
            self.emitted_bytes = self.emitted_bytes.saturating_add(emitted);
            self.saved_bytes = self.saved_bytes.saturating_add(saved);
        }

        let agent = self.by_agent.entry(agent_name(entry).into()).or_default();
        agent.calls += 1;
        agent.failures += failed;
        if let Some((raw, emitted, saved)) = measured {
            agent.measured_calls += 1;
            agent.raw_bytes = agent.raw_bytes.saturating_add(raw);
            agent.emitted_bytes = agent.emitted_bytes.saturating_add(emitted);
            agent.saved_bytes = agent.saved_bytes.saturating_add(saved);
        }

        let cmd = self.by_cmd.entry(entry.cmd.clone()).or_default();
        cmd.calls += 1;
        cmd.failures += failed;
        if let Some((raw, emitted, saved)) = measured {
            cmd.measured_calls += 1;
            cmd.raw_bytes = cmd.raw_bytes.saturating_add(raw);
            cmd.emitted_bytes = cmd.emitted_bytes.saturating_add(emitted);
            cmd.saved_bytes = cmd.saved_bytes.saturating_add(saved);
        }
    }

    fn finish(mut self, since: Option<&str>) -> SavingsReport {
        let mut by_agent: Vec<AgentSavings> = self
            .by_agent
            .into_iter()
            .map(|(agent, b)| AgentSavings {
                agent,
                calls: b.calls,
                measured_calls: b.measured_calls,
                raw_bytes: b.raw_bytes,
                emitted_bytes: b.emitted_bytes,
                saved_bytes: b.saved_bytes,
                est_tokens_saved: b.saved_bytes / 4,
                reduction_pct: pct_round2(b.saved_bytes, b.raw_bytes),
                error_rate_pct: pct_round2(b.failures as i128, b.calls as u64),
            })
            .collect();
        by_agent.sort_by(|a, b| {
            b.saved_bytes
                .cmp(&a.saved_bytes)
                .then_with(|| b.calls.cmp(&a.calls))
                .then_with(|| a.agent.cmp(&b.agent))
        });

        let mut by_cmd: Vec<CmdSavings> = self
            .by_cmd
            .into_iter()
            .map(|(cmd, b)| CmdSavings {
                cmd,
                calls: b.calls,
                measured_calls: b.measured_calls,
                raw_bytes: b.raw_bytes,
                emitted_bytes: b.emitted_bytes,
                saved_bytes: b.saved_bytes,
                est_tokens_saved: b.saved_bytes / 4,
                reduction_pct: pct_round2(b.saved_bytes, b.raw_bytes),
                error_rate_pct: pct_round2(b.failures as i128, b.calls as u64),
            })
            .collect();
        by_cmd.sort_by(|a, b| {
            b.saved_bytes
                .cmp(&a.saved_bytes)
                .then_with(|| b.calls.cmp(&a.calls))
                .then_with(|| a.cmd.cmp(&b.cmd))
        });

        SavingsReport {
            since: since.map(str::to_owned),
            total_calls: self.total_calls,
            measured_calls: self.measured_calls,
            raw_bytes: self.raw_bytes,
            emitted_bytes: self.emitted_bytes,
            saved_bytes: self.saved_bytes,
            est_tokens_saved: self.saved_bytes / 4,
            reduction_pct: pct_round2(self.saved_bytes, self.raw_bytes),
            error_rate_pct: pct_round2(self.failures as i128, self.total_calls as u64),
            median_ms: median(&mut self.latencies),
            by_agent,
            by_cmd,
        }
    }
}

pub(crate) fn compute_savings_from_path(
    file_path: &Path,
    since: Option<&str>,
) -> Result<SavingsReport> {
    let mut acc = SavingsAcc::default();
    read_entries_from_path(Some(file_path), since, |entry| acc.record(&entry))?;
    Ok(acc.finish(since))
}

pub(crate) fn compute_savings(since: Option<&str>) -> Result<SavingsReport> {
    let Some(file_path) = path() else {
        parse_since(since)?;
        return Ok(SavingsAcc::default().finish(since));
    };
    compute_savings_from_path(&file_path, since)
}

fn fmt_thousands(n: impl Into<i128>) -> String {
    let n = n.into();
    if n < 0 {
        return format!("-{}", fmt_thousands(-n));
    }
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(bytes.len() + bytes.len() / 3);
    let first = bytes.len() % 3;
    if first > 0 {
        out.push_str(&s[..first]);
    }
    for chunk in bytes[first..].chunks(3) {
        if !out.is_empty() {
            out.push(',');
        }
        out.push_str(std::str::from_utf8(chunk).expect("ascii digits"));
    }
    out
}

fn fmt_bytes(n: impl Into<i128>) -> String {
    let n = n.into();
    if n < 0 {
        return format!("-{}", fmt_bytes(-n));
    }
    if n >= 1_073_741_824 {
        format!("{:.2} GiB", n as f64 / 1_073_741_824.0)
    } else if n >= 1_048_576 {
        format!("{:.2} MiB", n as f64 / 1_048_576.0)
    } else if n >= 1024 {
        format!("{:.1} KiB", n as f64 / 1024.0)
    } else {
        format!("{n} B")
    }
}

fn fmt_ms(ms: u128) -> String {
    if ms >= 60_000 {
        format!("{:.1}m", ms as f64 / 60_000.0)
    } else if ms >= 1_000 {
        format!("{:.2}s", ms as f64 / 1_000.0)
    } else {
        format!("{ms} ms")
    }
}

fn format_savings_report(report: &SavingsReport, json: bool) -> Result<String> {
    if json {
        return Ok(serde_json::to_string(report)?);
    }
    if report.total_calls == 0 {
        return Ok(match &report.since {
            Some(window) => format!("No recorded invocations in the last {window}"),
            None => "No recorded invocations".into(),
        });
    }

    use std::fmt::Write;
    let mut out = String::new();
    let window = report
        .since
        .as_deref()
        .map_or_else(|| "all time".to_owned(), |s| format!("last {s}"));
    let unmeasured = report.total_calls.saturating_sub(report.measured_calls);

    let _ = writeln!(
        out,
        "Bykit savings ({window}) - output only, negative means growth"
    );
    let _ = writeln!(
        out,
        "  calls:     {} total, {} measured ({} unmeasured)",
        fmt_thousands(report.total_calls as u64),
        fmt_thousands(report.measured_calls as u64),
        fmt_thousands(unmeasured as u64),
    );
    if report.measured_calls > 0 {
        let _ = writeln!(
            out,
            "  measured:  {} raw -> {} emitted",
            fmt_bytes(report.raw_bytes),
            fmt_bytes(report.emitted_bytes),
        );
        let _ = writeln!(
            out,
            "  net saved: {} ({:.1}% reduction), ~{} est. tokens (~bytes/4)",
            fmt_bytes(report.saved_bytes),
            report.reduction_pct,
            fmt_thousands(report.est_tokens_saved),
        );
    } else {
        let _ = writeln!(
            out,
            "  measured:  no byte-measured calls in window (savings not fabricated)"
        );
    }
    let _ = writeln!(
        out,
        "  health:    {:.1}% error rate, median {}",
        report.error_rate_pct,
        fmt_ms(report.median_ms),
    );

    if !report.by_agent.is_empty() {
        let _ = writeln!(out, "\nBy agent:");
        let width = report
            .by_agent
            .iter()
            .map(|a| a.agent.len())
            .max()
            .unwrap_or(0)
            .clamp(7, 20);
        for a in &report.by_agent {
            if a.measured_calls > 0 {
                let _ = writeln!(
                    out,
                    "  {:<width$}  {} ({} measured)  {} saved (~{} est. tok, {:.1}%)  {:.1}% err",
                    a.agent,
                    plural(a.calls, "call"),
                    a.measured_calls,
                    fmt_bytes(a.saved_bytes),
                    fmt_thousands(a.est_tokens_saved),
                    a.reduction_pct,
                    a.error_rate_pct,
                );
            } else {
                let _ = writeln!(
                    out,
                    "  {:<width$}  {} (0 measured)  unmeasured  {:.1}% err",
                    a.agent,
                    plural(a.calls, "call"),
                    a.error_rate_pct,
                );
            }
        }
    }

    if !report.by_cmd.is_empty() {
        let _ = writeln!(out, "\nTop commands:");
        const MAX_CMDS: usize = 10;
        let shown = &report.by_cmd[..report.by_cmd.len().min(MAX_CMDS)];
        let width = shown
            .iter()
            .map(|c| c.cmd.len())
            .max()
            .unwrap_or(0)
            .clamp(7, 20);
        for c in shown {
            if c.measured_calls > 0 {
                let _ = writeln!(
                    out,
                    "  {:<width$}  {} ({} measured)  {} saved (~{} est. tok, {:.1}%)  {:.1}% err",
                    c.cmd,
                    plural(c.calls, "call"),
                    c.measured_calls,
                    fmt_bytes(c.saved_bytes),
                    fmt_thousands(c.est_tokens_saved),
                    c.reduction_pct,
                    c.error_rate_pct,
                );
            } else {
                let _ = writeln!(
                    out,
                    "  {:<width$}  {} (0 measured)  unmeasured  {:.1}% err",
                    c.cmd,
                    plural(c.calls, "call"),
                    c.error_rate_pct,
                );
            }
        }
        if report.by_cmd.len() > MAX_CMDS {
            let remaining = report.by_cmd.len() - MAX_CMDS;
            let _ = writeln!(out, "  ... and {} more", plural(remaining, "command"));
        }
    }

    Ok(out.trim_end_matches('\n').to_owned())
}

pub fn savings_report(since: Option<&str>, json: bool) -> Result<String> {
    let report = compute_savings(since)?;
    format_savings_report(&report, json)
}

#[cfg(test)]
mod tests {
    use super::{format_utc_date, median, reason};

    #[test]
    fn utc_date_and_median_helpers() {
        assert_eq!(format_utc_date(0), "1970-01-01");
        assert_eq!(format_utc_date(951_782_400), "2000-02-29");
        assert_eq!(format_utc_date(1_709_164_800), "2024-02-29");
        assert_eq!(format_utc_date(1_709_251_200), "2024-03-01");
        assert_eq!(median(&mut []), 0);
        assert_eq!(median(&mut [42]), 42);
        assert_eq!(median(&mut [10, 30, 20]), 20);
        assert_eq!(median(&mut [10, 40, 20, 30]), 25);
    }

    #[test]
    fn codex_patch_and_port_errors_keep_specific_reasons() {
        assert_eq!(reason("edit", "missing `*** End Patch`"), Some("schema"));
        assert_eq!(reason("edit", "no edits in patch"), Some("schema"));
        assert_eq!(
            reason("edit", "unexpected text after `*** End Patch`"),
            Some("schema")
        );
        assert_eq!(
            reason("port", "pid 42 could not be stopped: access denied"),
            Some("refused")
        );
        assert_eq!(reason("port", "pid 42 is still running"), Some("timeout"));
    }

    #[test]
    fn exe_name_and_wrapper_classification_stay_allowlisted() {
        use super::{agent_from_exe_name, is_launcher_wrapper};
        for (exe, expected) in [
            ("agy.exe", Some("antigravity")),
            ("/usr/local/bin/antigravity", Some("antigravity")),
            (
                "C:\\Users\\me\\AppData\\Local\\agy\\bin\\agy.exe",
                Some("antigravity"),
            ),
            ("codex.exe", Some("codex")),
            ("codex-cli", Some("codex")),
            ("claude.exe", Some("claude")),
            ("opencode.exe", Some("opencode")),
            ("cursor", Some("cursor")),
            ("windsurf.exe", Some("windsurf")),
            ("gemini", Some("gemini")),
            ("grok", Some("grok")),
            ("hermes-agent", Some("hermes")),
            ("cargo.exe", None),
            ("mcp-abcdef1234.exe", None),
            ("pwsh.exe", None),
        ] {
            assert_eq!(agent_from_exe_name(exe), expected, "{exe}");
        }
        assert!(is_launcher_wrapper("pwsh.exe"));
        assert!(is_launcher_wrapper("/bin/bash"));
        assert!(is_launcher_wrapper("node.exe"));
        assert!(!is_launcher_wrapper("cargo.exe"));
        assert!(!is_launcher_wrapper("agy.exe"));
    }

    #[test]
    fn compute_savings_handles_raw_truncated_unmeasured_and_multi_agent() {
        use super::{compute_savings_from_path, format_savings_report, now};
        use serde_json::json;

        let dir = tempfile::tempdir().unwrap();
        let log_path = dir.path().join("stats.jsonl");
        let ts = now();
        let old_ts = ts.saturating_sub(10 * 86_400);

        let lines = [
            // 1. Measured via raw_bytes + out_bytes (codex, run) -> raw=10_000, emitted=1_000, saved=9_000
            json!({
                "ts": ts.saturating_sub(60),
                "cmd": "run",
                "cwdHash": "a",
                "exit": 0,
                "outChars": 950,
                "truncatedChars": 0,
                "ms": 100,
                "rawBytes": 10_000,
                "outBytes": 1_000,
                "agent": "codex"
            }),
            // 2. Measured via paired byte counts (claude, run) -> raw=4_000, emitted=out_chars=500, saved=3_500
            json!({
                "ts": ts.saturating_sub(50),
                "cmd": "run",
                "cwdHash": "a",
                "exit": 1,
                "outChars": 500,
                "truncatedChars": 0,
                "ms": 40,
                "rawBytes": 4_000,"outBytes":500,
                "agent": "claude"
            }),
            // 3. Measured via paired bytes (antigravity, mcp.batch) -> raw=2_000+6_000=8_000, emitted=2_000, saved=6_000
            json!({
                "ts": ts.saturating_sub(40),
                "cmd": "mcp.batch",
                "cwdHash": "a",
                "exit": 0,
                "outChars": 2_000,
                "truncatedChars": 6_000,"rawBytes":8000,"outBytes":2000,
                "ms": 20,
                "agent": "antigravity"
            }),
            // 4. Unmeasured (codex, read) -> never fabricates savings; counts toward calls/median/error rate
            json!({
                "ts": ts.saturating_sub(30),
                "cmd": "read",
                "cwdHash": "a",
                "exit": 0,
                "outChars": 300,
                "truncatedChars": 0,
                "ms": 10,
                "agent": "codex"
            }),
            // 5. Unmeasured failure with unknown/unrecognized agent -> mapped to "unknown"
            json!({
                "ts": ts.saturating_sub(20),
                "cmd": "find",
                "cwdHash": "a",
                "exit": 2,
                "outChars": 80,
                "truncatedChars": 0,
                "ms": 30,
                "agent": "not-in-allowlist"
            }),
            // 6. Measured run where emitted > raw (short log with footer) -> negative savings
            json!({
                "ts": ts.saturating_sub(10),
                "cmd": "check",
                "cwdHash": "a",
                "exit": 0,
                "outChars": 200,
                "truncatedChars": 0,
                "ms": 60,
                "rawBytes": 50,
                "outBytes": 200,
                "agent": "opencode"
            }),
            // 7. Old record outside 7d window (included when since=None, excluded when since=Some("7d"))
            json!({
                "ts": old_ts,
                "cmd": "log",
                "cwdHash": "a",
                "exit": 0,
                "outChars": 1_000,
                "truncatedChars": 19_000,"rawBytes":20000,"outBytes":1000,
                "ms": 500,
                "agent": "claude"
            }),
        ];
        let mut content = lines
            .iter()
            .map(serde_json::Value::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        content.push_str("\n{not valid json}\n");
        std::fs::write(&log_path, content).unwrap();

        // Filtered to 7d: excludes record #7 (10 days old)
        let recent = compute_savings_from_path(&log_path, Some("7d")).unwrap();
        assert_eq!(recent.since.as_deref(), Some("7d"));
        assert_eq!(recent.total_calls, 6);
        assert_eq!(recent.measured_calls, 4);
        assert_eq!(recent.raw_bytes, 10_000 + 4_000 + 8_000 + 50);
        assert_eq!(recent.emitted_bytes, 1_000 + 500 + 2_000 + 200);
        assert_eq!(recent.saved_bytes, 9_000 + 3_500 + 6_000 - 150);
        assert_eq!(recent.est_tokens_saved, 18_350 / 4);
        // latencies: [10, 20, 30, 40, 60, 100] -> median = (30 + 40) / 2 = 35
        assert_eq!(recent.median_ms, 35);
        // 2 failures out of 6 -> 33.33%
        assert!((recent.error_rate_pct - 33.33).abs() < 1e-9);
        // 18_350 / 22_050 = 83.22%
        assert!((recent.reduction_pct - 83.22).abs() < 1e-9);
        // Agent order: codex (9000), antigravity (6000), claude (3500), unknown (0), opencode (-150)
        assert_eq!(recent.by_agent.len(), 5);
        assert_eq!(recent.by_agent[4].saved_bytes, -150);
        assert_eq!(recent.by_agent[4].reduction_pct, -300.0);
        assert_eq!(recent.by_cmd.last().unwrap().saved_bytes, -150);
        assert_eq!(recent.by_agent[0].agent, "codex");
        assert_eq!(recent.by_agent[0].calls, 2);
        assert_eq!(recent.by_agent[0].measured_calls, 1);
        assert_eq!(recent.by_agent[0].saved_bytes, 9_000);
        assert_eq!(recent.by_agent[1].agent, "antigravity");
        assert_eq!(recent.by_agent[1].saved_bytes, 6_000);
        assert_eq!(recent.by_agent[2].agent, "claude");
        assert_eq!(recent.by_agent[2].saved_bytes, 3_500);
        assert!((recent.by_agent[2].error_rate_pct - 100.0).abs() < 1e-9);
        // Unmeasured unknown agent never fabricates savings
        let unknown = recent
            .by_agent
            .iter()
            .find(|a| a.agent == "unknown")
            .unwrap();
        assert_eq!(unknown.calls, 1);
        assert_eq!(unknown.measured_calls, 0);
        assert_eq!(unknown.saved_bytes, 0);
        assert!(unknown.reduction_pct.abs() < 1e-9);
        assert!((unknown.error_rate_pct - 100.0).abs() < 1e-9);

        // Command order: run (12500), mcp.batch (6000), then unmeasured and expanding commands
        assert_eq!(recent.by_cmd[0].cmd, "run");
        assert_eq!(recent.by_cmd[0].saved_bytes, 12_500);
        assert_eq!(recent.by_cmd[1].cmd, "mcp.batch");
        assert_eq!(recent.by_cmd[1].saved_bytes, 6_000);

        // Text and JSON formatting
        let text = format_savings_report(&recent, false).unwrap();
        assert!(text.contains("Bykit savings (last 7d)"), "{text}");
        assert!(text.contains("~bytes/4"), "{text}");
        assert!(text.contains("By agent:"), "{text}");
        assert!(text.contains("Top commands:"), "{text}");
        assert!(text.contains("codex"), "{text}");
        assert!(text.contains("unmeasured"), "{text}");

        let json_str = format_savings_report(&recent, true).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json_str).unwrap();
        assert_eq!(parsed["totalCalls"], 6);
        assert_eq!(parsed["measuredCalls"], 4);
        assert_eq!(parsed["savedBytes"], 18_350);
        assert_eq!(parsed["estTokensSaved"], 4_587);
        assert_eq!(parsed["byAgent"][0]["agent"], "codex");
        assert_eq!(parsed["byCmd"][0]["cmd"], "run");

        // All time includes record #7 (claude gets 19_000 + 3_500 = 22_500, overtaking codex)
        let all = compute_savings_from_path(&log_path, None).unwrap();
        assert_eq!(all.total_calls, 7);
        assert_eq!(all.measured_calls, 5);
        assert_eq!(all.by_agent[0].agent, "claude");
        assert_eq!(all.by_agent[0].saved_bytes, 22_500);
        assert_eq!(all.by_cmd[0].cmd, "log");
        assert_eq!(all.by_cmd[0].saved_bytes, 19_000);
    }

    #[test]
    fn compute_savings_handles_empty_missing_and_unmeasured_only_logs() {
        use super::{compute_savings_from_path, format_savings_report, now};
        use serde_json::json;

        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("does-not-exist.jsonl");
        let empty = compute_savings_from_path(&missing, None).unwrap();
        assert_eq!(empty.total_calls, 0);
        assert_eq!(empty.measured_calls, 0);
        assert_eq!(empty.saved_bytes, 0);
        assert_eq!(empty.est_tokens_saved, 0);
        assert!(empty.reduction_pct.abs() < 1e-9);
        assert!(empty.error_rate_pct.abs() < 1e-9);
        assert!(empty.by_agent.is_empty());
        assert!(empty.by_cmd.is_empty());
        assert_eq!(
            format_savings_report(&empty, false).unwrap(),
            "No recorded invocations"
        );
        let empty_window = compute_savings_from_path(&missing, Some("24h")).unwrap();
        assert_eq!(
            format_savings_report(&empty_window, false).unwrap(),
            "No recorded invocations in the last 24h"
        );

        // Invalid --since fails even when log does not exist
        assert!(compute_savings_from_path(&missing, Some("bogus")).is_err());

        // Unmeasured-only log
        let unmeasured_path = dir.path().join("unmeasured.jsonl");
        let row = json!({
            "ts": now(),
            "cmd": "read",
            "cwdHash": "b",
            "exit": 0,
            "outChars": 120,
            "truncatedChars": 0,
            "ms": 5,
            "agent": "claude"
        });
        std::fs::write(&unmeasured_path, format!("{row}\n")).unwrap();
        let report = compute_savings_from_path(&unmeasured_path, None).unwrap();
        assert_eq!(report.total_calls, 1);
        assert_eq!(report.measured_calls, 0);
        assert_eq!(report.raw_bytes, 0);
        assert_eq!(report.emitted_bytes, 0);
        assert_eq!(report.saved_bytes, 0);
        assert_eq!(report.est_tokens_saved, 0);
        let text = format_savings_report(&report, false).unwrap();
        assert!(text.contains("savings not fabricated"), "{text}");
        assert!(text.contains("unmeasured"), "{text}");
    }
}
