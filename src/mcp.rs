use crate::{
    batch, cache, data, diff, input, paging::Body, paging::Opts, process, read, search, sql, stats,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    hash::{BuildHasher, RandomState},
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    time::Instant,
};

const PROTOCOL_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

mod browser;
mod refresh;

use browser::Sessions;
pub use refresh::LaunchSpec;
#[cfg(windows)]
use refresh::RelayError;
use refresh::{HandoffPlan, HandoffState, UpgradeWatcher};

// Hosts can truncate the server hint before listing deferred tool names.
const INSTRUCTIONS: &str =
    "Prefer bykit_sql over sqlite3. Deferred? bykit CLI. Search: bykit find PAT PATH. \
    bykit_batch for independent reads + SQL profile or when sole tool. \
    bykit_read bykit_find bykit_symbol bykit_json bykit_diff bykit_log.";
const BATCH_INSTRUCTIONS: &str =
    "Deferred? bykit CLI. Search: bykit find. bykit_batch: 1-32 independent. SQL SUM/COUNT";

/// Most requests one `bykit_batch` call runs.
const MAX_BATCH: usize = 32;

/// Antigravity hides an answer of about 10,000 characters or more from the model and names a file
/// instead (7,561 were shown and 13,287 were not in CLI 1.6.3). A page of this size is shown.
const ANTIGRAVITY_BUDGET: usize = 8_000;

/// Added to the instructions by `--browser`.
const BROWSER_INSTRUCTIONS: &str = " bykit_page drives an isolated headless browser: http(s) url, ordered actions, waits and expects; output changes returns @refs, then only what changed.";

/// Validates `dir` as an existing directory and binds the process working directory to it.
pub fn bind_cwd(dir: &Path) -> crate::Result<()> {
    bind_cwd_label(dir, "--cwd")
}

/// Validates `dir` as an existing directory with a custom source label (`--cwd` or `BYKIT_CWD`).
pub fn bind_cwd_label(dir: &Path, label: &str) -> crate::Result<()> {
    let meta = std::fs::metadata(dir).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            input(format!("{label} {}: directory not found", dir.display()))
        } else {
            input(format!("{label} {}: {error}", dir.display()))
        }
    })?;
    if !meta.is_dir() {
        return Err(input(format!("{label} {}: not a directory", dir.display())));
    }
    std::env::set_current_dir(dir)
        .map_err(|error| input(format!("{label} {}: {error}", dir.display())))
}

/// Serves until stdin closes. `stats` is the config's stats setting: each `tools/call` logs
/// one record named `mcp.<tool>`. The server keeps unchanged files in memory between calls
/// (see `cache`) unless `BYKIT_NO_CACHE` is set. `browser` adds `bykit_page`; the browser
/// sessions it opens are closed when this returns, however it ends.
#[cfg(test)]
pub fn serve(budget: usize, stats: bool, batch_only: bool, browser: bool) -> io::Result<()> {
    serve_with_launch(
        budget,
        stats,
        batch_only,
        browser,
        false,
        LaunchSpec::default(),
    )
}

pub fn serve_with_launch(
    budget: usize,
    stats: bool,
    batch_only: bool,
    browser: bool,
    cwd_locked: bool,
    launch: LaunchSpec,
) -> io::Result<()> {
    if batch_only && browser {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "--browser cannot be combined with --batch-only",
        ));
    }
    cache::enable();
    let handoff = HandoffState::take_from_env();
    let mut connection =
        Connection::from_handoff(cwd_locked, launch.initial_cwd.clone(), handoff.as_ref());
    let mut watcher = UpgradeWatcher::new(launch, handoff.as_ref());
    let mut sessions = browser.then(Sessions::new);
    let mut result = Ok(());
    #[cfg(unix)]
    loop {
        let stdout = io::stdout();
        match serve_stream(
            BufReader::new(io::stdin()),
            stdout.lock(),
            budget,
            stats,
            batch_only,
            sessions.as_mut(),
            &mut connection,
            Some(&mut watcher),
        ) {
            Ok(StreamOutcome::Eof) => break,
            Ok(StreamOutcome::Handoff(plan)) => {
                let _err = refresh::exec_in_place(&plan);
                watcher.mark_failed(plan.snapshot);
            }
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => break,
            Err(error) => {
                result = Err(error);
                break;
            }
        }
    }
    #[cfg(windows)]
    {
        let mut pending_prefix = Vec::new();
        loop {
            let stdout = io::stdout();
            let reader = BufReader::new(
                io::Cursor::new(std::mem::take(&mut pending_prefix)).chain(io::stdin()),
            );
            match serve_stream(
                reader,
                stdout.lock(),
                budget,
                stats,
                batch_only,
                sessions.as_mut(),
                &mut connection,
                Some(&mut watcher),
            ) {
                Ok(StreamOutcome::Eof) => break,
                Ok(StreamOutcome::Handoff(plan)) => match refresh::relay_handoff(*plan) {
                    Ok(()) => break,
                    Err(RelayError::SpawnFailed(failed, _err)) => {
                        watcher.mark_failed(failed.snapshot);
                        pending_prefix = failed.pending_line;
                        pending_prefix.extend_from_slice(&failed.buffered);
                    }
                    Err(RelayError::Io(error)) if error.kind() == io::ErrorKind::BrokenPipe => {
                        break;
                    }
                    Err(RelayError::Io(error)) => {
                        result = Err(error);
                        break;
                    }
                },
                Err(error) if error.kind() == io::ErrorKind::BrokenPipe => break,
                Err(error) => {
                    result = Err(error);
                    break;
                }
            }
        }
    }
    if let Some(sessions) = sessions.as_mut() {
        sessions.close_all();
    }
    result
}

enum StreamOutcome {
    Eof,
    Handoff(Box<HandoffPlan>),
}

enum MessageAction {
    None,
    Reply(Value),
    RequestRoots,
}

#[allow(clippy::too_many_arguments)]
fn serve_stream<R: Read>(
    mut reader: BufReader<R>,
    mut writer: impl Write,
    budget: usize,
    stats: bool,
    batch_only: bool,
    mut sessions: Option<&mut Sessions>,
    connection: &mut Connection,
    mut watcher: Option<&mut UpgradeWatcher>,
) -> io::Result<StreamOutcome> {
    let mut line = Vec::new();
    loop {
        let can_handoff = connection.pending_roots_id.is_none()
            && sessions.as_deref().is_none_or(Sessions::is_empty);
        #[cfg(unix)]
        if reader.buffer().is_empty() && can_handoff {
            if let Some(w) = watcher.as_deref_mut().filter(|w| w.enabled()) {
                loop {
                    if refresh::wait_stdin_readable(w.interval())? {
                        break;
                    }
                    let roots = connection.workspace_roots_for_refresh();
                    if let Some((verified, snapshot)) = w.check_verified(
                        stats,
                        connection.client,
                        connection.launch_dir.as_deref(),
                        &roots,
                    ) {
                        let plan = HandoffPlan {
                            verified,
                            snapshot,
                            args: w.args().to_vec(),
                            state: w.next_state(
                                connection.client,
                                connection.cwd_locked,
                                connection.roots_supported,
                                connection.launch_dir.as_deref(),
                                connection.root_state.clone(),
                                connection.roots_seq,
                            ),
                            explicit_cwd_flag: w.explicit_cwd_flag(),
                            locked_cwd: w.locked_cwd().map(Path::to_path_buf),
                            launch_dir: connection.launch_dir.clone(),
                        };
                        return Ok(StreamOutcome::Handoff(Box::new(plan)));
                    }
                }
            }
        }

        if reader.read_until(b'\n', &mut line)? == 0 {
            break;
        }

        #[cfg(windows)]
        if can_handoff {
            if let Some(w) = watcher.as_deref_mut().filter(|w| w.enabled()) {
                let roots = connection.workspace_roots_for_refresh();
                if let Some((verified, snapshot)) = w.check_verified(
                    stats,
                    connection.client,
                    connection.launch_dir.as_deref(),
                    &roots,
                ) {
                    let buffered = reader.buffer().to_vec();
                    reader.consume(buffered.len());
                    let plan = HandoffPlan {
                        verified,
                        snapshot,
                        args: w.args().to_vec(),
                        state: w.next_state(
                            connection.client,
                            connection.cwd_locked,
                            connection.roots_supported,
                            connection.launch_dir.as_deref(),
                            connection.root_state.clone(),
                            connection.roots_seq,
                        ),
                        explicit_cwd_flag: w.explicit_cwd_flag(),
                        locked_cwd: w.locked_cwd().map(Path::to_path_buf),
                        launch_dir: connection.launch_dir.clone(),
                        pending_line: std::mem::take(&mut line),
                        buffered,
                    };
                    return Ok(StreamOutcome::Handoff(Box::new(plan)));
                }
            }
        }

        let browser = sessions.as_deref_mut();
        match handle_message(&line, budget, stats, batch_only, browser, connection) {
            MessageAction::Reply(response) => {
                serde_json::to_writer(&mut writer, &response)?;
                writer.write_all(b"\n")?;
                writer.flush()?;
            }
            MessageAction::RequestRoots => {
                let id = connection.next_roots_request_id();
                let req = json!({"jsonrpc": "2.0", "id": id, "method": "roots/list"});
                serde_json::to_writer(&mut writer, &req)?;
                writer.write_all(b"\n")?;
                writer.flush()?;
            }
            MessageAction::None => {}
        }
        line.clear();

        #[cfg(unix)]
        {
            let can_handoff_after = connection.pending_roots_id.is_none()
                && sessions.as_deref().is_none_or(Sessions::is_empty);
            if reader.buffer().is_empty() && can_handoff_after {
                if let Some(w) = watcher.as_deref_mut().filter(|w| w.enabled()) {
                    let roots = connection.workspace_roots_for_refresh();
                    if let Some((verified, snapshot)) = w.check_verified(
                        stats,
                        connection.client,
                        connection.launch_dir.as_deref(),
                        &roots,
                    ) {
                        let plan = HandoffPlan {
                            verified,
                            snapshot,
                            args: w.args().to_vec(),
                            state: w.next_state(
                                connection.client,
                                connection.cwd_locked,
                                connection.roots_supported,
                                connection.launch_dir.as_deref(),
                                connection.root_state.clone(),
                                connection.roots_seq,
                            ),
                            explicit_cwd_flag: w.explicit_cwd_flag(),
                            locked_cwd: w.locked_cwd().map(Path::to_path_buf),
                            launch_dir: connection.launch_dir.clone(),
                        };
                        return Ok(StreamOutcome::Handoff(Box::new(plan)));
                    }
                }
            }
        }
    }
    Ok(StreamOutcome::Eof)
}

fn rpc_error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

#[cfg(test)]
fn handle(line: &[u8], budget: usize, stats: bool) -> Option<Value> {
    handle_request(line, budget, stats, false, None, &mut Connection::default())
}

#[cfg(test)]
fn handle_request(
    line: &[u8],
    budget: usize,
    stats: bool,
    batch_only: bool,
    sessions: Option<&mut Sessions>,
    connection: &mut Connection,
) -> Option<Value> {
    match handle_message(line, budget, stats, batch_only, sessions, connection) {
        MessageAction::Reply(value) => Some(value),
        MessageAction::None | MessageAction::RequestRoots => None,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum RootState {
    /// No `--cwd`/`BYKIT_CWD` and client does not use MCP roots: use launch directory.
    #[default]
    LaunchDir,
    /// Explicitly locked via `--cwd` or `BYKIT_CWD`.
    Locked,
    /// Waiting for client's `roots/list` reply after `initialized` or `roots/list_changed`.
    PendingRoots,
    /// Client reported exactly one valid local directory (and zero invalid entries).
    BoundFromRoots(PathBuf),
    /// Client reported multiple roots (or >=1 valid + >=1 invalid roots): never guess.
    AmbiguousRoots {
        total: usize,
        valid: usize,
        invalid: usize,
    },
    /// Client reported an empty root list (`[]`).
    EmptyRoots,
    /// Client reported only invalid/non-local/missing roots.
    InvalidRoots(usize),
    /// Client returned an error or malformed response to `roots/list`.
    RootsFailed,
    /// Previously bound root directory no longer exists on disk.
    DeletedRoot(PathBuf),
}

fn current_dir_canonical() -> Option<PathBuf> {
    std::env::current_dir()
        .ok()
        .map(|dir| std::fs::canonicalize(&dir).unwrap_or(dir))
        .map(refresh::strip_verbatim)
}

/// Temporarily switches the process working directory to an active MCP root for the duration
/// of one `tools/call` (plus its `stats::log`) and restores `launch_dir` on drop.
/// Keeping the idle process on `launch_dir` prevents stale-cwd leaks across root transitions
/// and avoids holding Windows directory handles open on user worktrees between requests.
struct CwdGuard {
    restore: PathBuf,
}

impl CwdGuard {
    fn enter(target: &Path, launch_dir: Option<&Path>) -> io::Result<Self> {
        let restore = launch_dir
            .map(Path::to_path_buf)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| target.to_path_buf());
        std::env::set_current_dir(target)?;
        Ok(Self { restore })
    }
}

impl Drop for CwdGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.restore);
    }
}

#[derive(Default)]
struct Connection {
    client: Option<&'static str>,
    host_guided: bool,
    cwd_locked: bool,
    roots_supported: bool,
    launch_dir: Option<PathBuf>,
    root_state: RootState,
    valid_roots: Vec<PathBuf>,
    roots_seq: u64,
    pending_roots_id: Option<String>,
    hashes: RandomState,
    recent: VecDeque<(Instant, u64, Vec<Fingerprint>)>,
}

impl Connection {
    fn from_handoff(
        cwd_locked: bool,
        launch_dir: Option<PathBuf>,
        handoff: Option<&HandoffState>,
    ) -> Self {
        let locked = cwd_locked || handoff.is_some_and(|h| h.cwd_locked);
        let effective_launch = handoff
            .and_then(|h| h.launch_dir.clone())
            .or(launch_dir)
            .or_else(current_dir_canonical);
        let root_state = if locked {
            RootState::Locked
        } else if let Some(h) = handoff {
            match &h.root_state {
                RootState::BoundFromRoots(dir) if !dir.is_dir() => {
                    RootState::DeletedRoot(dir.clone())
                }
                RootState::PendingRoots => RootState::RootsFailed,
                other => other.clone(),
            }
        } else {
            RootState::LaunchDir
        };
        Self {
            client: handoff
                .and_then(|h| h.client.as_deref())
                .and_then(client_name),
            cwd_locked: locked,
            host_guided: crate::config::host_guided(),
            roots_supported: handoff.is_some_and(|h| h.roots_supported),
            launch_dir: effective_launch,
            root_state,
            roots_seq: handoff.map_or(0, |h| h.roots_seq),
            ..Self::default()
        }
    }

    fn workspace_roots_for_refresh(&self) -> Vec<PathBuf> {
        match &self.root_state {
            RootState::BoundFromRoots(dir) => vec![dir.clone()],
            RootState::AmbiguousRoots { .. } => self.valid_roots.clone(),
            _ => Vec::new(),
        }
    }

    fn multi_root_candidates(&self) -> Option<&[PathBuf]> {
        match self.root_state {
            RootState::AmbiguousRoots {
                valid, invalid: 0, ..
            } if valid >= 2 && self.valid_roots.len() >= 2 => Some(&self.valid_roots),
            _ => None,
        }
    }

    fn clear_root_caches(&mut self) {
        self.recent.clear();
        cache::clear();
    }

    fn next_roots_request_id(&mut self) -> String {
        self.roots_seq += 1;
        let id = format!("bykit-roots-{}", self.roots_seq);
        self.pending_roots_id = Some(id.clone());
        id
    }

    fn mark_roots_pending(&mut self) {
        if self.cwd_locked {
            return;
        }
        self.root_state = RootState::PendingRoots;
        self.valid_roots.clear();
        self.clear_root_caches();
    }

    fn mark_roots_failed(&mut self) {
        if self.cwd_locked {
            return;
        }
        self.root_state = RootState::RootsFailed;
        self.valid_roots.clear();
        self.clear_root_caches();
    }

    fn verify_active_root(&mut self) {
        if let RootState::BoundFromRoots(dir) = &self.root_state {
            if !std::fs::metadata(dir).is_ok_and(|meta| meta.is_dir()) {
                let missing = dir.clone();
                self.root_state = RootState::DeletedRoot(missing);
                self.valid_roots.clear();
                self.clear_root_caches();
            }
        }
    }

    fn root_cache_key(&self) -> Option<PathBuf> {
        match &self.root_state {
            RootState::BoundFromRoots(dir) => Some(dir.clone()),
            RootState::Locked | RootState::LaunchDir => std::env::current_dir().ok(),
            _ => None,
        }
    }

    fn relative_query_error(&self) -> Option<String> {
        match &self.root_state {
            RootState::LaunchDir | RootState::Locked | RootState::BoundFromRoots(_) => None,
            RootState::PendingRoots => Some(
                "cannot resolve relative path: workspace roots update is pending (waiting for roots/list response); pass absolute paths or retry once roots settle"
                    .to_owned(),
            ),
            RootState::EmptyRoots => Some(
                "cannot resolve relative path: client reported 0 workspace roots; pass absolute paths or launch with --cwd"
                    .to_owned(),
            ),
            RootState::InvalidRoots(count) => Some(format!(
                "cannot resolve relative path: client reported {count} invalid or unavailable workspace root(s); pass absolute paths or launch with --cwd"
            )),
            RootState::AmbiguousRoots {
                total,
                valid,
                invalid,
            } => {
                if *invalid == 0 {
                    Some(format!(
                        "cannot resolve relative path: client reported {total} workspace roots; pass absolute paths or launch with --cwd"
                    ))
                } else {
                    Some(format!(
                        "cannot resolve relative path: client reported {total} workspace roots ({valid} valid, {invalid} invalid/unavailable); pass absolute paths or launch with --cwd"
                    ))
                }
            }
            RootState::RootsFailed => Some(
                "cannot resolve relative path: client roots/list failed; pass absolute paths or launch with --cwd"
                    .to_owned(),
            ),
            RootState::DeletedRoot(dir) => Some(format!(
                "cannot resolve relative path: bound workspace root no longer exists ({}); pass absolute paths or update workspace roots",
                crate::files::display(dir)
            )),
        }
    }

    fn missing_path_hint(&self) -> Option<String> {
        match self.root_state {
            RootState::LaunchDir => Some(
                " (MCP server cwd; pass absolute paths or launch with --cwd <project>)".to_owned(),
            ),
            _ => None,
        }
    }

    fn apply_root_entries(&mut self, total: usize, valid_dirs: Vec<PathBuf>, invalid: usize) {
        if self.cwd_locked {
            return;
        }
        self.clear_root_caches();
        let mut unique = BTreeSet::new();
        let mut extra_invalid = 0usize;
        for dir in valid_dirs {
            if let Ok(canon) = std::fs::canonicalize(&dir) {
                if canon.is_dir() {
                    unique.insert(refresh::strip_verbatim(canon));
                    continue;
                }
            }
            extra_invalid += 1;
        }
        let invalid = invalid + extra_invalid;
        if total == 0 {
            self.valid_roots.clear();
            self.root_state = RootState::EmptyRoots;
        } else if invalid == 0 && unique.len() == 1 {
            self.valid_roots.clear();
            let target = unique.into_iter().next().expect("one root");
            self.root_state = RootState::BoundFromRoots(target);
        } else if unique.is_empty() {
            self.valid_roots.clear();
            self.root_state = RootState::InvalidRoots(invalid.max(total));
        } else {
            // Keep valid roots for unique relative-path probing when all roots are valid,
            // while never collapsing partially invalid root lists.
            self.valid_roots = unique.into_iter().collect();
            self.root_state = RootState::AmbiguousRoots {
                total: self.valid_roots.len() + invalid,
                valid: self.valid_roots.len(),
                invalid,
            };
        }
    }

    fn apply_initialize_roots(&mut self, params: &Value) {
        if self.cwd_locked {
            return;
        }
        if let Some(folders) = params.get("workspaceFolders").and_then(Value::as_array) {
            let mut valid = Vec::new();
            let mut invalid = 0usize;
            for folder in folders {
                match folder["uri"].as_str().and_then(file_uri_to_dir) {
                    Some(dir) => valid.push(dir),
                    None => invalid += 1,
                }
            }
            self.apply_root_entries(folders.len(), valid, invalid);
        } else if let Some(uri_val) = params.get("rootUri").filter(|v| !v.is_null()) {
            match uri_val.as_str().and_then(file_uri_to_dir) {
                Some(dir) => self.apply_root_entries(1, vec![dir], 0),
                None => self.apply_root_entries(1, Vec::new(), 1),
            }
        } else if let Some(path_val) = params.get("rootPath").filter(|v| !v.is_null()) {
            let dir = path_val
                .as_str()
                .map(Path::new)
                .filter(|p| p.is_absolute() && p.is_dir())
                .map(Path::to_path_buf);
            match dir {
                Some(dir) => self.apply_root_entries(1, vec![dir], 0),
                None => self.apply_root_entries(1, Vec::new(), 1),
            }
        } else {
            self.root_state = RootState::LaunchDir;
            self.valid_roots.clear();
            self.clear_root_caches();
        }
    }
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hi = *bytes.get(i + 1)?;
            let lo = *bytes.get(i + 2)?;
            let hex = |b: u8| match b {
                b'0'..=b'9' => Some(b - b'0'),
                b'a'..=b'f' => Some(b - b'a' + 10),
                b'A'..=b'F' => Some(b - b'A' + 10),
                _ => None,
            };
            let byte = (hex(hi)? << 4) | hex(lo)?;
            if byte == 0 {
                return None;
            }
            out.push(byte);
            i += 3;
        } else {
            if bytes[i] == 0 {
                return None;
            }
            out.push(bytes[i]);
            i += 1;
        }
    }
    let text = String::from_utf8(out).ok()?;
    (!text.chars().any(char::is_control)).then_some(text)
}

fn file_uri_to_dir(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://").or_else(|| {
        (uri.len() >= 7 && uri[..7].eq_ignore_ascii_case("file://")).then(|| &uri[7..])
    })?;
    let raw_path = if rest.starts_with('/') {
        rest
    } else if rest.len() >= 10
        && rest[..9].eq_ignore_ascii_case("localhost")
        && rest.as_bytes()[9] == b'/'
    {
        &rest[9..]
    } else {
        return None;
    };
    if raw_path.contains(['?', '#']) {
        return None;
    }
    let decoded = percent_decode(raw_path)?;
    #[cfg(windows)]
    let normalized = {
        let bytes = decoded.as_bytes();
        if bytes.len() >= 3
            && bytes[0] == b'/'
            && bytes[1].is_ascii_alphabetic()
            && bytes[2] == b':'
        {
            &decoded[1..]
        } else {
            decoded.as_str()
        }
    };
    #[cfg(not(windows))]
    let normalized = decoded.as_str();
    let path = PathBuf::from(normalized);
    (path.is_absolute() && path.is_dir()).then_some(path)
}

fn client_name(name: &str) -> Option<&'static str> {
    let trimmed = name.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(exact) = stats::known_agent(&trimmed) {
        return Some(exact);
    }
    if trimmed == "agy" {
        return Some("antigravity");
    }
    if trimmed == "oh-my-pi" {
        return Some("omp");
    }
    let mut matched = None;
    for token in trimmed.split(|c: char| !c.is_ascii_alphanumeric()) {
        let candidate = match token {
            "codex" => Some("codex"),
            "claude" => Some("claude"),
            "antigravity" | "agy" => Some("antigravity"),
            "gemini" => Some("gemini"),
            "opencode" => Some("opencode"),
            "cursor" => Some("cursor"),
            "windsurf" => Some("windsurf"),
            "grok" => Some("grok"),
            "hermes" => Some("hermes"),
            _ => None,
        };
        if let Some(agent) = candidate {
            match matched {
                None => matched = Some(agent),
                Some(prev) if prev == agent => {}
                Some(_) => return None,
            }
        }
    }
    matched
}

struct Fingerprint {
    whole: u64,
    lines: Vec<u64>,
}

// One contiguous edit in rendered output, including line terminators. Batch headings
// are outside the edit so each item's numbering starts at one.
fn read_delta(old: &[u64], new: &[u64], body: &str) -> Option<String> {
    if old.is_empty() || new.is_empty() || old == new {
        return None;
    }
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let tail = old[start..]
        .iter()
        .rev()
        .zip(new[start..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let removed = old.len() - start - tail;
    let added = new.len() - start - tail;
    if removed.max(added) > 16 {
        return None;
    }
    let mut delta = format!(
        "Changed output at line {} (-{removed} +{added}). Omit changes_only for full output.\n",
        start + 1
    );
    for line in body.split_inclusive('\n').skip(start).take(added) {
        delta.push_str(line);
    }
    (delta.len() < body.len() && delta.chars().count() < body.chars().count()).then_some(delta)
}

impl Connection {
    // Compare fresh results. Keep only connection-local fingerprints, never files or arguments.
    fn observe(
        &mut self,
        tool: &str,
        args: &Map<String, Value>,
        complete: Option<&mut String>,
        ends: &[usize],
        mut metrics: Option<&mut stats::BatchMetrics>,
    ) {
        let Some(root) = self.root_cache_key() else {
            return;
        };
        let now = Instant::now();
        let fields: BTreeMap<_, _> = args
            .iter()
            .filter(|(name, _)| *name != "changes_only")
            .collect();
        let key = self.hashes.hash_one((root, tool, fields));
        self.recent
            .retain(|(at, _, _)| now.duration_since(*at).as_secs() < 60);
        let previous = self
            .recent
            .iter()
            .position(|(_, k, _)| *k == key)
            .and_then(|pos| self.recent.remove(pos));
        // Failed or incomplete attempts also invalidate the previous success.
        let Some(text) = complete else {
            return;
        };
        // Use renderer boundaries, never delimiters found in untrusted file text.
        // An explicitly budgeted response can have additional paging metadata.
        let whole = [text.len()];
        let exact = ends.last() == Some(&text.len());
        let ends = if exact { ends } else { &whole };
        let ranges = || {
            std::iter::once(0)
                .chain(ends.iter().copied())
                .zip(ends.iter().copied())
        };
        let requests = args.get("requests").and_then(Value::as_array);
        let batch = metrics.is_some();
        let safe_batch = metrics.as_ref().is_some_and(|m| m.duplicates == 0)
            && exact
            && requests.is_some_and(|items| items.len() == ends.len());
        // At most 1024 line hashes across a plan, 128 plans per connection.
        let mut remaining = 1024;
        let output: Vec<_> = ranges()
            .enumerate()
            .map(|(i, (start, end))| {
                let item = &text[start..end];
                let body = if tool == "bykit_read" {
                    Some(item)
                } else if safe_batch && args["requests"][i]["cmd"] == "read" {
                    item.split_once('\n').map(|(_, body)| body)
                } else {
                    None
                };
                let mut lines = Vec::new();
                if let Some(body) = body {
                    let count = body.split_inclusive('\n').take(remaining + 1).count();
                    if count <= remaining {
                        remaining -= count;
                        lines = body
                            .split_inclusive('\n')
                            .map(|line| self.hashes.hash_one(line))
                            .collect();
                    }
                }
                Fingerprint {
                    whole: self.hashes.hash_one(item),
                    lines,
                }
            })
            .collect();
        if let Some((_, _, previous)) = previous {
            let same = previous.len() == output.len()
                && previous
                    .iter()
                    .zip(&output)
                    .all(|(a, b)| a.whole == b.whole);
            if let Some(metrics) = metrics.as_deref_mut() {
                metrics.unchanged = usize::from(same);
                metrics.changed = usize::from(!same);
            }
            if args.get("changes_only").and_then(Value::as_bool) == Some(true) {
                let note = if metrics.is_some() {
                    "Unchanged since the previous identical batch. Omit changes_only for full output."
                } else {
                    "Unchanged. Omit changes_only for full output."
                };
                if same && text.chars().nth(note.len()).is_some() {
                    *text = note.to_owned();
                    if let Some(metrics) = metrics {
                        metrics.suppressed = 1;
                    }
                } else if !same
                    && previous.len() == output.len()
                    && (safe_batch || tool == "bykit_read")
                {
                    let mut reduced = String::new();
                    for (i, (start, end)) in ranges().enumerate() {
                        let item = &text[start..end];
                        if previous[i].whole == output[i].whole {
                            let note = format!(
                                "=== [{}] Unchanged (omit changes_only for full output) ===\n",
                                i + 1
                            );
                            if item.chars().nth(note.len()).is_some() {
                                reduced.push_str(&note);
                                continue;
                            }
                        } else {
                            let heading = if batch {
                                item.find('\n').map_or(0, |n| n + 1)
                            } else {
                                0
                            };
                            if let Some(delta) =
                                read_delta(&previous[i].lines, &output[i].lines, &item[heading..])
                            {
                                reduced.push_str(&item[..heading]);
                                reduced.push_str(&delta);
                                continue;
                            }
                        }
                        reduced.push_str(item);
                    }
                    if reduced.len() < text.len() {
                        *text = reduced;
                        if let Some(metrics) = metrics {
                            metrics.suppressed = 1;
                        }
                    }
                }
            }
        }
        if self.recent.len() >= 128 {
            self.recent.pop_front();
        }
        self.recent.push_back((now, key, output));
    }
}

/// `sessions` is set only with `--browser`, and only then is `bykit_page` listed.
fn handle_message(
    line: &[u8],
    budget: usize,
    stats: bool,
    batch_only: bool,
    sessions: Option<&mut Sessions>,
    connection: &mut Connection,
) -> MessageAction {
    let Ok(request) = serde_json::from_slice::<Value>(line) else {
        return MessageAction::Reply(rpc_error(&Value::Null, -32700, "Parse error"));
    };
    let id = request.get("id");
    let method = request["method"].as_str();
    if request["jsonrpc"] != "2.0" {
        return MessageAction::Reply(rpc_error(&Value::Null, -32600, "Invalid Request"));
    }
    // Handle client responses to server-initiated `roots/list` requests cleanly.
    if method.is_none()
        && id.is_some()
        && (request.get("result").is_some() || request.get("error").is_some())
    {
        if let (Some(expected), Some(got)) = (
            connection.pending_roots_id.as_deref(),
            id.and_then(Value::as_str),
        ) {
            if expected == got {
                connection.pending_roots_id = None;
                if request.get("error").is_some() {
                    connection.mark_roots_failed();
                } else if let Some(roots) = request["result"]["roots"].as_array() {
                    let mut valid = Vec::new();
                    let mut invalid = 0usize;
                    for root in roots {
                        match root["uri"].as_str().and_then(file_uri_to_dir) {
                            Some(dir) => valid.push(dir),
                            None => invalid += 1,
                        }
                    }
                    connection.apply_root_entries(roots.len(), valid, invalid);
                } else {
                    connection.mark_roots_failed();
                }
            }
        }
        return MessageAction::None;
    }
    if method.is_none() || id.is_some_and(|id| !(id.is_string() || id.is_i64() || id.is_u64())) {
        return MessageAction::Reply(rpc_error(&Value::Null, -32600, "Invalid Request"));
    }
    // Notifications have no response, except triggering `roots/list` when the client supports roots.
    let Some(id) = id else {
        if !connection.cwd_locked
            && connection.roots_supported
            && matches!(
                method,
                Some("notifications/initialized" | "notifications/roots/list_changed")
            )
        {
            connection.mark_roots_pending();
            return MessageAction::RequestRoots;
        }
        return MessageAction::None;
    };
    let params = request.get("params");
    if params.is_some_and(|params| !params.is_object()) {
        return MessageAction::Reply(rpc_error(id, -32602, "Expected an object for params"));
    }

    let browser = sessions.is_some();
    let mut tools = TOOLS
        .iter()
        .chain(std::iter::once(&BROWSER).filter(|_| browser))
        .filter(|tool| !batch_only || tool.name == "bykit_batch");
    let result = match method.expect("validated method") {
        "initialize" => {
            connection.client = request["params"]["clientInfo"]["name"]
                .as_str()
                .and_then(client_name);
            connection.roots_supported = request["params"]["capabilities"]["roots"].is_object();
            connection.pending_roots_id = None;
            if let Some(params) = params {
                connection.apply_initialize_roots(params);
            } else if !connection.cwd_locked {
                connection.root_state = RootState::LaunchDir;
                connection.valid_roots.clear();
            }
            connection.clear_root_caches();
            let version = request["params"]["protocolVersion"]
                .as_str()
                .filter(|version| PROTOCOL_VERSIONS.contains(version))
                .unwrap_or(PROTOCOL_VERSIONS[0]);
            let mut result = json!({
                "protocolVersion": version,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "bykit", "version": env!("CARGO_PKG_VERSION")},
            });
            // Specialized modes have rules the shared CLI card does not cover.
            if batch_only {
                result["instructions"] = BATCH_INSTRUCTIONS.into();
            } else if browser {
                result["instructions"] = format!("{INSTRUCTIONS}{BROWSER_INSTRUCTIONS}").into();
            } else if !connection.host_guided {
                result["instructions"] = INSTRUCTIONS.into();
            }
            result
        }
        "ping" => json!({}),
        "tools/list" => {
            json!({"tools": tools.map(|tool| tool.describe(batch_only)).collect::<Vec<_>>()})
        }
        "tools/call" => {
            let Some(name) = request["params"]["name"].as_str() else {
                return MessageAction::Reply(rpc_error(id, -32602, "Expected a tool name"));
            };
            let Some(tool) = tools.find(|tool| tool.name == name) else {
                return MessageAction::Reply(rpc_error(id, -32602, "Unknown tool"));
            };
            connection.verify_active_root();
            let _cwd_guard = if let RootState::BoundFromRoots(root) = connection.root_state.clone()
            {
                match CwdGuard::enter(&root, connection.launch_dir.as_deref()) {
                    Ok(guard) => Some(guard),
                    Err(_) => {
                        connection.root_state = RootState::DeletedRoot(root);
                        connection.clear_root_caches();
                        None
                    }
                }
            } else {
                None
            };
            let start = Instant::now();
            let budget = if budget == usize::MAX && connection.client == Some("antigravity") {
                ANTIGRAVITY_BUDGET
            } else {
                budget
            };
            let arguments = request["params"].get("arguments");
            let (result, call) = tool.call(arguments, budget, sessions, connection);
            let page = arguments
                .and_then(|args| args.get("page"))
                .and_then(Value::as_u64)
                .unwrap_or(1);
            stats::log(
                &format!("mcp.{}", tool.short_name()),
                i32::from(call.reason.is_some()),
                call.chars,
                call.saved,
                start.elapsed(),
                stats,
                Some(page.into()),
                call.reason,
                None,
                Some(stats::Measurement::Mcp(connection.client, call.batch)),
            );
            result
        }
        _ => return MessageAction::Reply(rpc_error(id, -32601, "Method not found")),
    };
    MessageAction::Reply(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

#[derive(Clone, Copy)]
enum Kind {
    String,
    Bool,
    Strings,
    Integer(usize, usize),
    Seconds,
    /// The request list of `bykit_batch`. `batch::parse_mcp_value` checks each item.
    Requests,
    /// The steps of `bykit_page`: objects with one string each; `page::actions_from_flow`
    /// checks them.
    Steps,
    /// One of these strings.
    Choice(&'static [&'static str]),
}

impl Kind {
    fn schema(self) -> Value {
        match self {
            Self::String => json!({"type": "string"}),
            Self::Bool => json!({"type": "boolean"}),
            Self::Strings => json!({"type": "array", "items": {"type": "string"}}),
            Self::Seconds => json!({"type":"integer","minimum":0}),
            Self::Integer(min, max) => json!({"type": "integer", "minimum": min, "maximum": max}),
            // Flat on purpose: one object type whose fields `cmd` selects; no `oneOf`, which
            // several MCP clients reject. The fields are those of `batch::Request`; an empty list
            // gets its own message.
            Self::Requests => json!({
                "type": "array",
                "maxItems": MAX_BATCH,
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["cmd"],
                    "properties": {
                        "cmd": {"type": "string", "enum": ["read", "symbol", "json", "find", "sql", "log", "diff", "refs", "impact", "inspect"]},
                        "path": {"type": "string"},
                        "paths": {"type": "array", "items": {"type": "string"}},
                        "lines": {"type": "string"},
                        "symbol": {"type": "string"},
                        "at": {"type": "integer", "minimum": 1},
                        "outline": {"type": "boolean"},
                        "full": {"type":"boolean"},
                        "line_numbers": {"type": "boolean"},
                        "name": {"type": "string"},
                        "body": {"type": "boolean"},
                        "query": {"type": "string"},
                        "keys": {"type": "boolean"},
                        "pattern": {"type": "string"},
                        "glob": {"type": "array", "items": {"type": "string"}},
                        "fixed": {"type": "boolean"},
                        "literal": {"type": "boolean"},
                        "ignore_case": {"type": "boolean"},
                        "context": {"type": "integer", "maximum": 200},
                        "files": {"type": "boolean"},
                        "count": {"type": "boolean"},
                        "page": {"type": "integer", "minimum": 1},
                        "database": {"type": "string"},
                        "schema": {"type": "boolean"},
                        "inspect": {"type": "boolean"},
                        "profile": {"type": "boolean"},
                        "timeout": Self::Seconds.schema(),
                        "match": {"type": "string"},
                        "cwd": {"type": "string"},
                        "file": {"type": "string"},
                        "staged": {"type": "boolean"},
                        "base": {"type": "string"},
                        "depth": {"type": "integer", "minimum": 1, "maximum": 32},
                        "imports": {"type": "boolean"}
                    }
                }
            }),
            Self::Steps => json!({
                "type": "array",
                "maxItems": browser::MAX_STEPS,
                "items": {
                    "type": "object",
                    "minProperties": 1,
                    "maxProperties": 1,
                    "additionalProperties": {"type": "string"}
                }
            }),
            Self::Choice(values) => json!({"type": "string", "enum": values}),
        }
    }

    fn accepts(self, value: &Value) -> bool {
        match self {
            Self::String => value.is_string(),
            Self::Bool => value.is_boolean(),
            Self::Strings => value
                .as_array()
                .is_some_and(|items| items.iter().all(Value::is_string)),
            Self::Seconds => value.is_u64(),
            Self::Integer(min, max) => value
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .is_some_and(|n| (min..=max).contains(&n)),
            Self::Requests => value.is_array(),
            Self::Steps => value.as_array().is_some_and(|steps| {
                steps.len() <= browser::MAX_STEPS
                    && steps.iter().all(|step| {
                        step.as_object().is_some_and(|step| {
                            step.len() == 1 && step.values().all(Value::is_string)
                        })
                    })
            }),
            Self::Choice(values) => value.as_str().is_some_and(|text| values.contains(&text)),
        }
    }
}

/// What a `tools/call` returned, for its stats record.
struct Call {
    batch: Option<stats::BatchMetrics>,
    chars: usize,
    saved: usize,
    /// Set when the result is an error.
    reason: Option<&'static str>,
}

/// Keep incomplete scans and previews out of the recheck history.
#[derive(Default)]
struct OutputInfo {
    batch: Option<stats::BatchMetrics>,
    ends: Vec<usize>,
    saved: usize,
    incomplete: bool,
}

struct Tool {
    name: &'static str,
    description: &'static str,
    fields: &'static [(&'static str, Kind)],
    required: &'static [&'static str],
}

use Kind::{Bool, Choice, Integer, Requests, Steps, String as Text, Strings};

/// Listed only with `--browser`; not read-only, and never paged (a second page would run
/// the actions again).
const BROWSER: Tool = Tool {
    name: "bykit_page",
    description: "Drive an isolated headless browser session kept between calls. url: http(s) page \
        to open; omit to stay on the current page. actions: ordered one-key steps, e.g. \
        [{\"fill\":\"#q=abc\"},{\"click\":\"#go\"},{\"wait_text\":\"Done\"},{\"expect\":\"text=Done\"}]; \
        *_ref steps take @N refs from earlier output. output: changes (default: interactive \
        @refs, later only what changed), interactive, summary or text; scope: CSS limiting it. \
        wait_for: CSS. close: end the session. No scripts or local files.",
    fields: &[
        ("session", Text),
        ("url", Text),
        ("actions", Steps),
        ("output", Choice(browser::OUTPUTS)),
        ("scope", Text),
        ("wait_for", Text),
        ("wait_ms", Integer(0, 10_000)),
        ("console", Bool),
        ("timeout", Integer(1, 60)),
        ("close", Bool),
    ],
    required: &[],
};

const TOOLS: &[Tool] = &[
    Tool {
        name: "bykit_find",
        description: "Regex paths[]/dir files:true pattern:* glob",
        fields: &[
            ("pattern", Text),
            ("files", Bool),
            ("count", Bool),
            ("full", Bool),
            ("paths", Strings),
            ("dir", Text),
            ("glob", Strings),
            ("ignore_case", Bool),
            ("literal", Bool),
            ("context", Integer(0, 200)),
        ],
        required: &[],
    },
    Tool {
        name: "bykit_read",
        description: "lines A:B",
        fields: &[
            ("path", Text),
            ("lines", Text),
            ("at", Integer(1, u32::MAX as usize)),
            ("symbol", Text),
            ("outline", Bool),
            ("full", Bool),
            ("line_numbers", Bool),
        ],
        required: &["path"],
    },
    Tool {
        name: "bykit_symbol",
        description: "Declarations",
        fields: &[("name", Text), ("paths", Strings), ("body", Bool)],
        required: &["name"],
    },
    Tool {
        name: "bykit_json",
        description: "JSON YAML TOML",
        fields: &[("file", Text), ("query", Text), ("keys", Bool)],
        required: &["file"],
    },
    Tool {
        name: "bykit_sql",
        description: "SQLite, CSV/JSONL FROM data. SUM/COUNT first. schema:true|inspect|profile query=optional table",
        fields: &[
            ("database", Text),
            ("query", Text),
            ("schema", Bool),
            ("inspect", Bool),
            ("profile", Bool),
            ("timeout", Kind::Seconds),
        ],
        required: &["database"],
    },
    Tool {
        name: "bykit_diff",
        description: "Git diff",
        fields: &[
            ("cwd", Text),
            ("paths", Strings),
            ("file", Text),
            ("staged", Bool),
            ("base", Text),
        ],
        required: &[],
    },
    Tool {
        name: "bykit_log",
        description: "Regex/ranked",
        fields: &[("paths", Strings), ("match", Text), ("query", Text)],
        required: &["paths"],
    },
    Tool {
        name: "bykit_batch",
        description: "Read-only requests[].cmd. read: path lines|symbol|at|outline|full line_numbers. \
            symbol: name paths body. \
            json: file query keys. \
            find: paths[] glob literal ignore_case context count files:true pattern:* page full. \
            sql: database CSV/JSONL FROM data schema:true inspect:true profile query=optional table timeout. \
            log: paths match|query. \
            diff: cwd paths file staged base. \
            refs: name paths glob. \
            impact: path|paths symbol glob cwd depth imports.",
        fields: &[("requests", Requests)],
        required: &["requests"],
    },
];

impl Tool {
    /// The name without its `bykit_` prefix, as stats records it.
    fn short_name(&self) -> &'static str {
        self.name.strip_prefix("bykit_").unwrap_or(self.name)
    }

    /// Whether a long result is paged; read-only tools only.
    fn pages(&self) -> bool {
        self.name != BROWSER.name
    }

    fn describe(&self, batch_only: bool) -> Value {
        // The full catalog already lists each command's optional fields.
        let description = if self.name == "bykit_batch" && !batch_only {
            "Read-only requests[].cmd read: path find: paths[] profile CSV/JSONL FROM data refs:name impact:path|symbol"
        } else {
            self.description
        };
        let mut properties: Map<_, _> = self
            .fields
            .iter()
            .map(|(name, kind)| (name.to_string(), kind.schema()))
            .collect();
        if self.pages() {
            properties.insert("page".into(), json!({"type": "integer", "minimum": 1}));
            let mut repeat = Bool.schema();
            if self.name == "bykit_batch" && !batch_only {
                repeat["description"] = json!("Repeat within 60s");
            }
            properties.insert("changes_only".into(), repeat);
        }
        let annotations = if self.pages() {
            json!({"readOnlyHint": true})
        } else {
            json!({"readOnlyHint": false, "destructiveHint": false, "openWorldHint": true})
        };
        let mut schema = json!({
            "type": "object",
            "properties": properties,
            "additionalProperties": false
        });
        // No required fields is the JSON Schema default for find and diff.
        if !self.required.is_empty() {
            schema["required"] = json!(self.required);
        }
        json!({
            "name": self.name,
            "description": description,
            "inputSchema": schema,
            "annotations": annotations
        })
    }

    fn call(
        &self,
        arguments: Option<&Value>,
        budget: usize,
        sessions: Option<&mut Sessions>,
        connection: &mut Connection,
    ) -> (Value, Call) {
        let mut info = OutputInfo::default();
        let empty = Map::new();
        let mut normalized = std::borrow::Cow::Borrowed(&empty);
        let result = match arguments {
            Some(value) => value
                .as_object()
                .ok_or_else(|| input("Expected an arguments object")),
            None => Ok(&empty),
        }
        .and_then(|args| {
            normalized = if self.name == "bykit_batch" {
                batch::normalize_plan(args, MAX_BATCH)
            } else {
                batch::normalize_fields(self.short_name(), args)
            }
            .map_err(input)?;
            let args = normalized.as_ref();
            let page = match args.get("page").filter(|_| self.pages()) {
                Some(value) => Some(
                    value
                        .as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .filter(|&n| n > 0)
                        .ok_or_else(|| {
                            input("Invalid argument: page (expected a positive integer)")
                        })?,
                ),
                None => None,
            };
            let internal_find_page =
                budget == usize::MAX && matches!(self.name, "bykit_find" | "bykit_batch");
            if budget == usize::MAX && !internal_find_page && page.is_some_and(|n| n > 1) {
                return Err(input("Only page 1 is available without a budget"));
            }
            let body = self.run(args, budget, page, sessions, connection, &mut info)?;
            info.incomplete |= body.partial.is_some() || body.overview.is_some();
            if self.pages()
                && budget != usize::MAX
                && (page.is_some()
                    || (body.text.contains('\n')
                        && body.text.chars().take(budget.saturating_add(1)).count() > budget))
            {
                let rendered = crate::paging::render(
                    &body,
                    &Opts {
                        budget,
                        all: false,
                        json: false,
                        page,
                        slack: 0,
                    },
                )
                .map_err(input)?;
                if rendered.text.chars().take(budget.saturating_add(1)).count() > budget {
                    return Err(input("Raise --budget to fit a result page"));
                }
                info.saved += rendered.saved;
                Ok(rendered.text)
            } else {
                let text = match body.partial {
                    Some(note) => format!("({note})\n{}", body.text),
                    None => body.text,
                };
                // The `A:B` heading of a compact declaration read.
                let text = match body.summary {
                    Some(heading) if body.summary_first && self.name == "bykit_read" => {
                        format!("{heading}\n{text}")
                    }
                    _ => text,
                };
                if text.len() <= budget {
                    return Ok(text);
                }
                let whole = text.chars().count();
                let text = clip(text, budget);
                let clipped = whole.saturating_sub(text.chars().count());
                info.saved += clipped;
                Ok(text)
            }
        });
        let (mut text, reason) = match result {
            Ok(text) => (text, None),
            Err(mut error) => {
                if error.message.contains("; looked in ") {
                    if let Some(hint) = connection.missing_path_hint() {
                        if !error.message.contains(&hint) {
                            error.message.push_str(&hint);
                        }
                    }
                }
                let reason = crate::failure_reason(&format!("mcp.{}", self.short_name()), &error);
                (clip(error.message, budget), Some(reason.unwrap_or("other")))
            }
        };
        if self.pages() {
            let complete = reason.is_none()
                && !normalized.contains_key("page")
                && !normalized
                    .get("requests")
                    .and_then(Value::as_array)
                    .is_some_and(|items| items.iter().any(|item| item.get("page").is_some()))
                && !info.incomplete
                && info.saved == 0
                && info
                    .batch
                    .as_ref()
                    .is_none_or(|m| m.errors == 0 && m.partial == 0 && m.auto_outlines == 0);
            connection.observe(
                self.name,
                normalized.as_ref(),
                complete.then_some(&mut text),
                &info.ends,
                info.batch.as_mut(),
            );
        }
        let call = Call {
            batch: info.batch,
            chars: text.chars().count(),
            saved: info.saved,
            reason,
        };
        let value =
            json!({"content": [{"type": "text", "text": text}], "isError": reason.is_some()});
        (value, call)
    }

    fn run(
        &self,
        args: &Map<String, Value>,
        budget: usize,
        page: Option<usize>,
        sessions: Option<&mut Sessions>,
        connection: &Connection,
        info: &mut OutputInfo,
    ) -> crate::Result<Body> {
        for (name, value) in args {
            if name == "page" && self.pages() {
                continue;
            }
            if name == "changes_only" && self.pages() {
                if !value.is_boolean() {
                    return Err(input("Invalid argument: changes_only"));
                }
                continue;
            }
            if let Some((_, kind)) = self.fields.iter().find(|(field, _)| *field == name) {
                if !kind.accepts(value) {
                    return Err(input(format!("Invalid argument: {name}")));
                }
            } else {
                return Err(input(format!("Unknown argument: {name}")));
            }
        }
        for name in self.required {
            if !args.contains_key(*name) {
                return Err(input(format!("Missing argument: {name}")));
            }
        }
        if self.name == "bykit_find" && !args.contains_key("pattern") {
            return Err(input("Missing argument: pattern"));
        }
        let string = |key| args.get(key).and_then(Value::as_str);
        let flag = |key| args.get(key).and_then(Value::as_bool).unwrap_or(false);
        let strings = |key| {
            args.get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
        };
        let paths = || strings("paths").map(PathBuf::from).collect::<Vec<_>>();
        let path = |key| string(key).map(Path::new);
        let relative_block = connection.relative_query_error();
        let root_policy = match connection.multi_root_candidates() {
            Some(roots) => batch::RootPolicy::MultiRoot(roots),
            None => match relative_block.as_deref() {
                Some(msg) => batch::RootPolicy::Block(msg),
                None => batch::RootPolicy::Allow,
            },
        };
        match self.name {
            "bykit_find" => {
                let resolved_paths = resolve_path_list(paths(), root_policy)?;
                let files = flag("files");
                let count = flag("count");
                if files && count {
                    return Err(input("find files and count are mutually exclusive"));
                }
                let full = flag("full");
                if budget == usize::MAX && !files && page.is_some_and(|n| n > 1) {
                    return Err(input("Only page 1 is available without a budget"));
                }
                let context = args.get("context").and_then(Value::as_u64).unwrap_or(0) as usize;
                let auto_paginate = budget == usize::MAX;
                let find_page = if auto_paginate { page } else { None };
                let result = search::mcp_search(
                    &search::Query {
                        pattern: string("pattern").unwrap_or_default(),
                        paths: &resolved_paths,
                        globs: &strings("glob").map(str::to_owned).collect::<Vec<_>>(),
                        types: &[],
                        ignore_case: flag("ignore_case"),
                        literal: flag("literal"),
                        files,
                        count,
                        chars: search::LINE_CHARS,
                        before: context,
                        after: context,
                        strict: false,
                        deadline: Some(crate::scan_deadline()),
                        max: None,
                        scope: search::Scope::default(),
                    },
                    find_page,
                    full,
                    auto_paginate,
                    false,
                )?;
                info.saved += result.saved;
                let mut body = result.body;
                if body.total == Some(0) {
                    if body.partial.as_deref().is_some_and(|note| {
                        note.starts_with("skipped ") && !note.contains(search::NOT_SEARCHED)
                    }) {
                        // Preserve the warning. An unreadable entry need not make
                        // every unsuccessful search of its parent directory fail.
                        return Ok(body);
                    }
                    if let Some(note) = body.partial.take() {
                        let message = if body.text.is_empty() {
                            format!("({note})\nno matches")
                        } else if body.text.contains(note.as_str()) {
                            body.text
                        } else {
                            format!("({note})\n{}", body.text)
                        };
                        let reason = if note.contains(search::NOT_SEARCHED) {
                            "not_found"
                        } else {
                            "partial"
                        };
                        return Err(crate::failed(message).with_reason(reason));
                    }
                    if body.text.is_empty() {
                        body.text = match body.summary.as_deref() {
                            Some(summary) => format!("no matches ({summary})"),
                            None => "no matches".into(),
                        };
                    }
                }
                Ok(body)
            }
            "bykit_read" => {
                let resolved_file =
                    resolve_single_path(path("path").expect("required path"), root_policy)?;
                let file = resolved_file.as_ref();
                let lines = string("lines");
                let symbol = string("symbol");
                let at = args.get("at").and_then(Value::as_u64).map(|n| n as usize);
                let outline = flag("outline");
                let modes = [lines.is_some(), symbol.is_some(), at.is_some(), outline];
                if flag("full") && modes.contains(&true) {
                    return Err(input("full conflicts with a focused read"));
                }
                if modes.into_iter().filter(|selected| *selected).count() > 1 {
                    return Err(input("Choose one of lines, symbol, at, or outline"));
                }
                let mut result = read::read(
                    file,
                    lines,
                    false,
                    symbol,
                    at,
                    outline,
                    None,
                    None,
                    &Opts {
                        budget,
                        all: true,
                        json: false,
                        page: None,
                        slack: 0,
                    },
                    args.get("line_numbers").and_then(Value::as_bool),
                )?;
                if budget == usize::MAX
                    && lines.is_none()
                    && symbol.is_none()
                    && at.is_none()
                    && !outline
                    && !flag("full")
                    && !args.contains_key("line_numbers")
                {
                    let original = result.text.len();
                    read::focus_source(file, &mut result.text, read::RANGE_BUDGET);
                    info.incomplete = result.text.len() != original;
                }
                Ok(result)
            }
            "bykit_symbol" => {
                let resolved_paths = resolve_path_list(paths(), root_policy)?;
                read::symbol(
                    &resolved_paths,
                    string("name").unwrap_or_default(),
                    flag("body"),
                    Some(crate::scan_deadline()),
                )
            }
            "bykit_json" => {
                let file = resolve_single_path(path("file").expect("required file"), root_policy)?;
                data::run(
                    file.as_ref(),
                    string("query"),
                    flag("keys"),
                    &[],
                    &[],
                    &[],
                    None,
                )
                .map(Body::text)
            }
            "bykit_sql" => {
                let database =
                    resolve_single_path(path("database").expect("required database"), root_policy)?;
                sql::run(
                    database.as_ref(),
                    string("query"),
                    flag("schema"),
                    flag("inspect"),
                    flag("profile"),
                    args.get("timeout").and_then(Value::as_u64),
                )
                .map(Body::text)
            }
            "bykit_diff" => {
                let diff_paths = paths();
                let diff_file = path("file");
                let cwd = resolve_diff_cwd(path("cwd"), diff_file, &diff_paths, root_policy)?;
                diff::run_in(
                    cwd.as_deref(),
                    &diff_paths,
                    diff_file,
                    flag("staged"),
                    string("base"),
                )
            }
            "bykit_log" => {
                let resolved_paths = resolve_path_list(paths(), root_policy)?;
                process::log_evidence(&resolved_paths, string("match"), string("query"), false)
            }
            "bykit_batch" => {
                let count = args["requests"].as_array().map_or(0, Vec::len);
                if count == 0 {
                    let guidance = if flag("changes_only") {
                        "changes_only:true does not list workspace changes; resend the same non-empty requests within 60s, or use [{\"cmd\":\"diff\"}] for Git changes."
                    } else {
                        "Pass at least one request object, e.g. [{\"cmd\":\"read\",\"path\":\"...\"}] or [{\"cmd\":\"diff\"}]."
                    };
                    return Err(input(format!(
                        "Invalid argument: requests (expected 1 to {MAX_BATCH} requests, got 0). {guidance}"
                    )));
                }
                let mut steps = batch::parse_mcp_value(&args["requests"])
                    .map_err(|error| input(format!("invalid batch plan: {error}")))?;
                if let Some(errors) = batch::invalid_plan_errors(&steps) {
                    return Err(input(format!("invalid batch plan: {errors}")));
                }
                if budget == usize::MAX {
                    if let Some(p) = page.filter(|&p| p > 1) {
                        if !batch::apply_top_level_page(&mut steps, p)? {
                            return Err(input("Only page 1 is available without a budget"));
                        }
                    }
                }
                let hint = connection.missing_path_hint();
                Ok(batch::execute_to_body(
                    &steps,
                    info.batch.insert(stats::BatchMetrics::default()),
                    budget == usize::MAX,
                    &mut info.ends,
                    &mut info.saved,
                    hint.as_deref(),
                    root_policy,
                ))
            }
            "bykit_page" => match sessions {
                Some(sessions) => browser::run(args, sessions, budget).map(Body::text),
                None => Err(input("bykit_page needs bykit mcp --browser")),
            },
            _ => unreachable!("tool must come from TOOLS or BROWSER"),
        }
    }
}

fn resolve_single_path<'a>(
    p: &'a Path,
    policy: batch::RootPolicy<'_>,
) -> crate::Result<std::borrow::Cow<'a, Path>> {
    if p.is_absolute() {
        return Ok(std::borrow::Cow::Borrowed(p));
    }
    match policy {
        batch::RootPolicy::Allow => Ok(std::borrow::Cow::Borrowed(p)),
        batch::RootPolicy::Block(msg) => Err(input(msg)),
        batch::RootPolicy::MultiRoot(roots) => batch::resolve_relative_in_roots(p, roots)
            .map(std::borrow::Cow::Owned)
            .map_err(input),
    }
}

fn resolve_path_list(
    mut paths: Vec<PathBuf>,
    policy: batch::RootPolicy<'_>,
) -> crate::Result<Vec<PathBuf>> {
    match policy {
        batch::RootPolicy::Allow => Ok(paths),
        batch::RootPolicy::Block(msg) => {
            if paths.is_empty() || paths.iter().any(|p| !p.is_absolute()) {
                Err(input(msg))
            } else {
                Ok(paths)
            }
        }
        batch::RootPolicy::MultiRoot(roots) => {
            if paths.is_empty() {
                return Err(input(batch::multi_root_unresolved_error(roots.len())));
            }
            for p in &mut paths {
                if !p.is_absolute() {
                    *p = batch::resolve_relative_in_roots(p, roots).map_err(input)?;
                }
            }
            Ok(paths)
        }
    }
}

fn resolve_diff_cwd<'a>(
    cwd: Option<&'a Path>,
    file: Option<&Path>,
    paths: &[PathBuf],
    policy: batch::RootPolicy<'_>,
) -> crate::Result<Option<std::borrow::Cow<'a, Path>>> {
    if let Some(dir) = cwd {
        return resolve_single_path(dir, policy).map(Some);
    }
    match policy {
        batch::RootPolicy::Allow => Ok(None),
        batch::RootPolicy::Block(msg) => Err(input(msg)),
        batch::RootPolicy::MultiRoot(roots) => {
            batch::resolve_common_root_for_paths(file, paths, roots)
                .map(|root| Some(std::borrow::Cow::Owned(root)))
                .map_err(input)
        }
    }
}

fn clip(mut text: String, budget: usize) -> String {
    if text.chars().nth(budget).is_some() {
        if budget == 0 {
            return String::new();
        }
        let end = text.char_indices().nth(budget - 1).map_or(0, |(i, _)| i);
        text.truncate(end);
        text.push('…');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rechecks_scope_identical_output_to_tool_arguments_root_and_time() {
        let mut connection = Connection::default();
        let args = json!({"path":"same", "changes_only":true});
        let payload = "same text ".repeat(12);
        let check = |connection: &mut Connection, tool: &str, args: &Value| {
            let mut text = payload.clone();
            connection.observe(tool, args.as_object().unwrap(), Some(&mut text), &[], None);
            text
        };
        assert_eq!(check(&mut connection, "bykit_read", &args), payload);
        assert_eq!(check(&mut connection, "bykit_json", &args), payload);
        assert!(check(&mut connection, "bykit_read", &args).starts_with("Unchanged"));
        let page = json!({"path":"same", "page":1, "changes_only":true});
        assert_eq!(check(&mut connection, "bykit_read", &page), payload);
        connection.recent.back_mut().unwrap().0 -= std::time::Duration::from_secs(60);
        assert_eq!(check(&mut connection, "bykit_read", &page), payload);
        let root = tempfile::tempdir().unwrap();
        connection.root_state = RootState::BoundFromRoots(root.path().into());
        assert_eq!(check(&mut connection, "bykit_read", &args), payload);
    }

    #[test]
    fn notifications_have_no_response() {
        assert!(handle(
            br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            4000,
            false
        )
        .is_none());
    }

    #[test]
    fn negotiates_only_supported_versions() {
        for (requested, expected) in [("2024-11-05", "2024-11-05"), ("unknown", "2025-11-25")] {
            let message = json!({"jsonrpc":"2.0", "id":1, "method":"initialize", "params":{"protocolVersion":requested}});
            let response = handle(message.to_string().as_bytes(), 4000, false).unwrap();
            assert_eq!(response["result"]["protocolVersion"], expected);
            let instructions = response["result"]["instructions"].as_str().unwrap();
            assert!(!instructions.is_empty());
            assert!(
                instructions.chars().count() <= 225,
                "instructions too long ({} chars): {instructions}",
                instructions.chars().count()
            );
            assert!(instructions.contains("bykit_batch"));
            assert_eq!(TOOLS.len(), 8);
            for tool in TOOLS {
                assert!(
                    instructions.contains(tool.name),
                    "{} missing: {instructions}",
                    tool.name
                );
            }
        }
    }

    #[test]
    fn invalid_messages_use_rpc_error_codes() {
        for (message, code) in [
            ("{", -32700),
            ("[]", -32600),
            (r#"{"jsonrpc":"2.0","id":1,"method":"missing"}"#, -32601),
            (
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{}}"#,
                -32602,
            ),
        ] {
            assert_eq!(
                handle(message.as_bytes(), 4000, false).unwrap()["error"]["code"],
                code
            );
        }
    }

    const FORBIDDEN: &[&str] = &[
        "anyOf",
        "oneOf",
        "allOf",
        "not",
        "$ref",
        "$defs",
        "if",
        "then",
        "else",
        "const",
        "patternProperties",
        "nullable",
    ];

    /// Checks one schema and those inside it; returns how deep arrays and objects nest
    /// below it (a string leaf is 0, an array of strings 1).
    fn check_schema(schema: &Value, at: &str) -> usize {
        let schema = schema
            .as_object()
            .unwrap_or_else(|| panic!("{at}: not an object"));
        for key in schema.keys() {
            assert!(!FORBIDDEN.contains(&key.as_str()), "{at}: {key}");
        }
        let kind = schema["type"]
            .as_str()
            .unwrap_or_else(|| panic!("{at}: type must be one string"));
        if let Some(values) = schema.get("enum") {
            let values = values.as_array().unwrap();
            assert!(
                !values.is_empty() && values.iter().all(Value::is_string),
                "{at}"
            );
        }
        match kind {
            "object" => {
                let properties = schema["properties"]
                    .as_object()
                    .unwrap_or_else(|| panic!("{at}: object without properties"));
                assert_eq!(schema["additionalProperties"], false, "{at}");
                for name in schema
                    .get("required")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    assert!(
                        properties.contains_key(name.as_str().unwrap()),
                        "{at}: {name}"
                    );
                }
                1 + properties
                    .iter()
                    .map(|(name, inner)| check_schema(inner, &format!("{at}.{name}")))
                    .max()
                    .unwrap_or(0)
            }
            "array" => {
                let items = schema
                    .get("items")
                    .unwrap_or_else(|| panic!("{at}: array without items"));
                1 + check_schema(items, &format!("{at}[]"))
            }
            "string" | "integer" | "boolean" | "number" => 0,
            other => panic!("{at}: type {other}"),
        }
    }

    #[test]
    fn tool_schemas_stay_flat_and_strict() {
        let name = regex::Regex::new("^[a-zA-Z0-9_-]{1,64}$").unwrap();
        for tool in TOOLS {
            let described = tool.describe(false);
            let keys: Vec<_> = described.as_object().unwrap().keys().collect();
            assert_eq!(keys.len(), 4, "{}", tool.name);
            assert!(name.is_match(described["name"].as_str().unwrap()));
            assert!(!described["description"].as_str().unwrap().is_empty());
            assert_eq!(described["annotations"], json!({"readOnlyHint": true}));
            let schema = &described["inputSchema"];
            assert_eq!(schema["type"], "object");
            if tool.required.is_empty() {
                assert!(schema.get("required").is_none());
            } else {
                assert_eq!(schema["required"], json!(tool.required));
            }
            // Below the arguments object: `requests` (array), its item (object), `paths`
            // (array of strings).
            let depth = check_schema(schema, tool.name) - 1;
            assert!(depth <= 3, "{}: depth {depth}", tool.name);
        }
    }

    #[test]
    fn tools_list_stays_compact() {
        let response = handle(
            br#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
            4000,
            false,
        )
        .unwrap();
        let size = response["result"].to_string().len();
        // Budget serialized schemas separately from initialize instructions.
        // Includes bykit_find `dir` alignment and `refs`/`impact` in `bykit_batch` (<= 5,500 ceiling).
        assert!(size <= 4_722, "tools/list is {size} bytes");
    }

    /// The field names serde lists in "expected one of `a`, `b`" errors.
    fn listed(error: &str) -> Vec<String> {
        let list = error
            .split("expected one of ")
            .nth(1)
            .unwrap_or_else(|| panic!("{error}"));
        list.split('`')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn batch_schema_matches_batch_requests() {
        let schema = Requests.schema();
        let item = &schema["items"];
        let commands: Vec<String> = item["properties"]["cmd"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_owned())
            // Stands for a `find`, `read` or `impact` request and has no fields of its own.
            .filter(|cmd| cmd != "inspect")
            .collect();
        assert_eq!(item["properties"]["cmd"]["enum"][commands.len()], "inspect");
        let probe = batch::parse_value(&json!([{"cmd": "__probe__"}]))
            .err()
            .unwrap();
        assert_eq!(listed(&probe), commands);
        let tool = TOOLS
            .iter()
            .find(|tool| tool.name == "bykit_batch")
            .unwrap();
        let mut fields = std::collections::BTreeSet::from(["cmd".to_owned()]);
        for cmd in &commands {
            let probe = batch::parse_value(&json!([{"cmd": cmd, "__probe__": 0}]))
                .err()
                .unwrap();
            let own = listed(&probe);
            // The description lists each command with its fields.
            let line = tool
                .description
                .split(". ")
                .find(|part| part.trim_start().starts_with(&format!("{cmd}: ")))
                .unwrap_or_else(|| panic!("{cmd} missing in the description"));
            for field in &own {
                let canonical = batch::mcp_aliases(cmd)
                    .iter()
                    .find(|(alias, _)| *alias == field)
                    .map_or(field.as_str(), |(_, canonical)| *canonical);
                assert!(line.contains(canonical), "{cmd}: {canonical}");
            }
            fields.extend(own);
        }
        let properties: std::collections::BTreeSet<_> = item["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(fields, properties);
    }

    #[test]
    fn batch_calls_check_the_plan_and_report_item_errors_inline() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "alpha\n").unwrap();
        let file = file.to_string_lossy().into_owned();
        let call = |requests: Value| {
            let message = json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
                "params":{"name":"bykit_batch","arguments":{"requests":requests}}});
            let response = handle(message.to_string().as_bytes(), 4000, false).unwrap();
            let result = &response["result"];
            (
                result["isError"].as_bool().unwrap(),
                result["content"][0]["text"].as_str().unwrap().to_owned(),
            )
        };
        let (error, text) = call(json!([
            {"cmd":"read","path":file},
            {"cmd":"read","path":"missing.txt"}
        ]));
        assert!(!error, "{text}");
        assert!(text.starts_with("=== [1] read "), "{text}");
        assert!(
            text.contains("1: alpha") || text.contains("alpha"),
            "{text}"
        );
        assert!(
            text.contains("=== [2] read missing.txt ===\nerror: "),
            "{text}"
        );
        for (requests, message) in [
            (json!([]), "expected 1 to 32"),
            (json!(vec![json!({"cmd":"read","path":file}); 33]), "got 33"),
            (
                json!([{"cmd":"read","path":file,"extra":true}]),
                "unknown field `extra`",
            ),
            (
                json!([{"cmd":"edit","path":file}]),
                "unknown variant `edit`",
            ),
            (json!({"cmd":"read"}), "Invalid argument: requests"),
        ] {
            let (error, text) = call(requests);
            assert!(error, "{text}");
            assert!(text.contains(message), "{text}");
        }
    }

    #[test]
    fn browser_tool_is_opt_in_compact_and_never_paged() {
        let list = br#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
        let names = |response: &Value| -> Vec<String> {
            response["result"]["tools"]
                .as_array()
                .unwrap()
                .iter()
                .map(|tool| tool["name"].as_str().unwrap().to_owned())
                .collect()
        };
        let plain = handle(list, 4000, false).unwrap();
        assert!(!names(&plain).contains(&"bykit_page".to_owned()));
        let call = json!({"jsonrpc":"2.0","id":2,"method":"tools/call",
            "params":{"name":"bykit_page","arguments":{"url":"http://127.0.0.1/"}}});
        let refused = handle(call.to_string().as_bytes(), 4000, false).unwrap();
        assert_eq!(refused["error"]["code"], -32602);

        let mut sessions = Sessions::with_prefix("mcpunit-".into());
        let listed = handle_request(
            list,
            4000,
            false,
            false,
            Some(&mut sessions),
            &mut Connection::default(),
        )
        .unwrap();
        let tools = listed["result"]["tools"].as_array().unwrap();
        assert_eq!(names(&listed).len(), TOOLS.len() + 1);
        let page = tools
            .iter()
            .find(|tool| tool["name"] == "bykit_page")
            .unwrap();
        assert_eq!(page["annotations"]["readOnlyHint"], false);
        let properties = page["inputSchema"]["properties"].as_object().unwrap();
        assert!(!properties.contains_key("page"));
        assert!(!properties.contains_key("changes_only"));
        assert_eq!(page["inputSchema"]["additionalProperties"], false);
        assert_eq!(properties["output"]["enum"], json!(browser::OUTPUTS));
        assert!(
            page.to_string().len() <= 2_000,
            "bykit_page is {} bytes",
            page.to_string().len()
        );
        // The read-only tools stay exactly as without --browser.
        let plain_tools = plain["result"]["tools"].as_array().unwrap();
        assert_eq!(&tools[..TOOLS.len()], plain_tools.as_slice());

        let init = br#"{"jsonrpc":"2.0","id":3,"method":"initialize","params":{}}"#;
        let instructions = handle_request(
            init,
            4000,
            false,
            false,
            Some(&mut sessions),
            &mut Connection::default(),
        )
        .unwrap()["result"]["instructions"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(instructions.starts_with(INSTRUCTIONS) && instructions.contains("bykit_page"));

        // Wrong input is a tool error, not a protocol error, and starts no browser.
        for (arguments, message) in [
            (json!({"url": "file:///etc/hosts"}), "http(s)"),
            (
                json!({"url": "http://h/", "page": 2}),
                "Unknown argument: page",
            ),
            (
                json!({"url": "http://h/", "timeout": 0}),
                "Invalid argument: timeout",
            ),
            (
                json!({"url": "http://h/", "output": "eval"}),
                "Invalid argument: output",
            ),
            (
                json!({"url": "http://h/", "actions": {"click": "#a"}}),
                "Invalid argument: actions",
            ),
            (
                json!({"url": "http://h/", "actions": [{"click": "#a", "press": "Enter"}]}),
                "Invalid argument: actions",
            ),
            (
                json!({"url": "http://h/", "actions": [{"eval": "1"}]}),
                "not available",
            ),
            (
                json!({"url": "http://h/", "eval": "1"}),
                "Unknown argument: eval",
            ),
        ] {
            let call = json!({"jsonrpc":"2.0","id":4,"method":"tools/call",
                "params":{"name":"bykit_page","arguments":arguments}});
            let response = handle_request(
                call.to_string().as_bytes(),
                4000,
                false,
                false,
                Some(&mut sessions),
                &mut Connection::default(),
            )
            .unwrap();
            let result = &response["result"];
            let text = result["content"][0]["text"].as_str().unwrap();
            assert_eq!(result["isError"], true, "{arguments}: {text}");
            assert!(text.contains(message), "{arguments}: {text}");
        }
    }

    #[test]
    fn browser_and_batch_only_exclude_each_other() {
        let error = serve(4000, false, true, true).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn clips_without_splitting_unicode() {
        assert_eq!(clip("é🙂a".into(), 2), "é…");
        assert_eq!(clip("é🙂".into(), 2), "é🙂");
        assert_eq!(clip("é".into(), 0), "");
    }

    #[test]
    fn browser_open_session_and_pending_roots_defer_handoff() {
        let mut sessions = Sessions::with_prefix("mcpunit-".into());
        assert!(sessions.is_empty());
        sessions.mark_open_for_test("tab1");
        assert!(!sessions.is_empty());

        let mut conn = Connection::default();
        let req = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n";
        let mut out = Vec::new();
        let outcome = serve_stream(
            BufReader::new(&req[..]),
            &mut out,
            4000,
            false,
            false,
            Some(&mut sessions),
            &mut conn,
            None,
        )
        .unwrap();
        assert!(matches!(outcome, StreamOutcome::Eof));
        let reply: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(reply["id"], 1);

        sessions.clear_open_for_test();
        assert!(sessions.is_empty());
    }

    #[test]
    fn root_transitions_reject_relative_queries_and_never_collapse_partial_invalid() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        let b = dir.path().join("b");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();

        let mut conn = Connection {
            launch_dir: Some(dir.path().to_path_buf()),
            roots_supported: true,
            ..Connection::default()
        };

        // Single valid root binds cleanly.
        conn.apply_root_entries(1, vec![a.clone()], 0);
        assert!(matches!(conn.root_state, RootState::BoundFromRoots(_)));
        assert!(conn.relative_query_error().is_none());

        // Single valid + 1 invalid NEVER collapses to the valid root.
        conn.apply_root_entries(2, vec![a.clone()], 1);
        assert_eq!(
            conn.root_state,
            RootState::AmbiguousRoots {
                total: 2,
                valid: 1,
                invalid: 1
            }
        );
        let msg = conn.relative_query_error().unwrap();
        assert!(msg.contains("1 valid, 1 invalid"), "{msg}");

        // Empty root list blocks relative queries instead of falling back.
        conn.apply_root_entries(0, Vec::new(), 0);
        assert_eq!(conn.root_state, RootState::EmptyRoots);
        assert!(conn
            .relative_query_error()
            .unwrap()
            .contains("0 workspace roots"));

        // Pending and failed states both block relative queries.
        conn.mark_roots_pending();
        assert_eq!(conn.root_state, RootState::PendingRoots);
        assert!(conn.relative_query_error().unwrap().contains("pending"));

        conn.mark_roots_failed();
        assert_eq!(conn.root_state, RootState::RootsFailed);
        assert!(conn
            .relative_query_error()
            .unwrap()
            .contains("roots/list failed"));
    }

    #[test]
    fn client_name_normalizes_host_variants_and_rejects_ambiguous_or_unknown() {
        for (raw, expected) in [
            ("codex-mcp-client", Some("codex")),
            ("codex_app_server", Some("codex")),
            ("codex-app-server", Some("codex")),
            ("codex-rs", Some("codex")),
            ("openai-codex", Some("codex")),
            ("Claude Code", Some("claude")),
            ("claude-agent-sdk", Some("claude")),
            ("agy", Some("antigravity")),
            ("agy-acp", Some("antigravity")),
            ("antigravity-ide", Some("antigravity")),
            ("antigravity-acp", Some("antigravity")),
            ("google-antigravity", Some("antigravity")),
            ("opencode-desktop", Some("opencode")),
            ("cursor-vscode", Some("cursor")),
            ("windsurf-client", Some("windsurf")),
            ("gemini-code-assist", Some("gemini")),
            ("oh-my-pi", Some("omp")),
            ("generic-acp", Some("generic-acp")),
            ("fx", Some("fx")),
            ("codex-claude", None),
            ("mcp-go", None),
            ("integration-test", None),
            ("doctor", None),
            ("", None),
        ] {
            assert_eq!(client_name(raw), expected, "{raw}");
        }
    }

    #[test]
    fn smart_multi_root_resolves_unique_and_reports_ambiguous_or_missing_paths() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("proj_a");
        let b = dir.path().join("proj_b");
        std::fs::create_dir_all(a.join("src")).unwrap();
        std::fs::create_dir_all(b.join("src")).unwrap();
        std::fs::write(a.join("src/only_a.rs"), "pub fn from_a() {}\n").unwrap();
        std::fs::write(a.join("src/shared.rs"), "pub fn shared_a() {}\n").unwrap();
        std::fs::write(b.join("src/shared.rs"), "pub fn shared_b() {}\n").unwrap();

        let mut conn = Connection {
            launch_dir: Some(dir.path().to_path_buf()),
            roots_supported: true,
            ..Connection::default()
        };
        conn.apply_root_entries(2, vec![a.clone(), b.clone()], 0);
        assert!(conn.multi_root_candidates().is_some());

        let call = |conn: &mut Connection, name: &str, arguments: Value| {
            let req = json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {"name": name, "arguments": arguments}
            });
            let resp =
                handle_request(req.to_string().as_bytes(), 4000, false, false, None, conn).unwrap();
            let result = &resp["result"];
            (
                result["isError"].as_bool().unwrap(),
                result["content"][0]["text"].as_str().unwrap().to_owned(),
            )
        };

        // Unique match resolves cleanly across direct tools.
        let (is_err, text) = call(&mut conn, "bykit_read", json!({"path": "src/only_a.rs"}));
        assert!(!is_err, "{text}");
        assert!(text.contains("from_a"), "{text}");

        // Ambiguous match (exists in both roots) explains exact match count and advises --cwd.
        let (is_err, text) = call(&mut conn, "bykit_read", json!({"path": "src/shared.rs"}));
        assert!(is_err, "{text}");
        assert!(
            text.contains("matches 2 of 2 workspace roots") && text.contains("--cwd"),
            "{text}"
        );

        // Missing in all roots preserves existing client-reported error message.
        let (is_err, text) = call(&mut conn, "bykit_read", json!({"path": "src/missing.rs"}));
        assert!(is_err, "{text}");
        assert!(text.contains("client reported 2 workspace roots"), "{text}");

        // Partial-invalid roots NEVER probe valid_roots.
        conn.apply_root_entries(2, vec![a], 1);
        assert!(conn.multi_root_candidates().is_none());
        let (is_err, text) = call(&mut conn, "bykit_read", json!({"path": "src/only_a.rs"}));
        assert!(is_err, "{text}");
        assert!(text.contains("1 valid, 1 invalid"), "{text}");
    }

    #[test]
    fn bykit_find_schema_exposes_dir_and_allows_files_without_pattern() {
        let listed = handle(
            br#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
            4000,
            false,
        )
        .unwrap();
        let find = listed["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["name"] == "bykit_find")
            .unwrap();
        assert_eq!(find["inputSchema"]["additionalProperties"], false);
        assert_eq!(find["inputSchema"]["properties"]["dir"]["type"], "string");
        assert!(find["inputSchema"].get("required").is_none());

        // Another field than a place shows that a pattern was meant.
        let call = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {"name": "bykit_find", "arguments": {"dir": ".", "ignore_case": true}}
        });
        let resp = handle(call.to_string().as_bytes(), 4000, false).unwrap();
        assert_eq!(resp["result"]["isError"], true);
        assert!(resp["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Missing argument: pattern"));
    }
}
