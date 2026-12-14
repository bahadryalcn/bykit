//! On-demand only. Keep matching metadata in the dashboard process, never prompts or results.
use super::now;
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    fs::{self, File},
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_PENDING_BYTES: usize = 8 * 1024 * 1024;
const MAX_PENDING_RESULTS: usize = 128;

pub(crate) fn enabled() -> bool {
    super::state_dir().is_some_and(|dir| {
        let marker = dir.join("session-audit.sha256");
        fs::symlink_metadata(&marker).is_ok_and(|m| m.is_file() && m.len() <= 66)
            && fs::read_to_string(marker).is_ok_and(|s| {
                let value = s.trim();
                value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
            })
    })
}

#[derive(Clone, Copy, Hash, Eq, PartialEq, Ord, PartialOrd, Debug)]
enum Tool {
    Batch,
    Diff,
    Find,
    Json,
    Log,
    Read,
    Sql,
    Symbol,
}

impl Tool {
    fn from_stats_cmd(cmd: &str) -> Option<Self> {
        match cmd {
            "mcp.batch" => Some(Self::Batch),
            "mcp.diff" => Some(Self::Diff),
            "mcp.find" => Some(Self::Find),
            "mcp.json" => Some(Self::Json),
            "mcp.log" => Some(Self::Log),
            "mcp.read" => Some(Self::Read),
            "mcp.sql" => Some(Self::Sql),
            "mcp.symbol" => Some(Self::Symbol),
            _ => None,
        }
    }

    fn from_mcp_name(name: &str) -> Option<Self> {
        match name {
            "bykit_batch" => Some(Self::Batch),
            "bykit_diff" => Some(Self::Diff),
            "bykit_find" => Some(Self::Find),
            "bykit_json" => Some(Self::Json),
            "bykit_log" => Some(Self::Log),
            "bykit_read" => Some(Self::Read),
            "bykit_sql" => Some(Self::Sql),
            "bykit_symbol" => Some(Self::Symbol),
            _ => None,
        }
    }

    fn from_function_name(name: &str) -> Option<Self> {
        Self::from_mcp_name(name).or_else(|| {
            name.rsplit_once("__")
                .or_else(|| name.rsplit_once('/'))
                .or_else(|| name.rsplit_once(':'))
                .or_else(|| name.rsplit_once('.'))
                .and_then(|(_, tail)| Self::from_mcp_name(tail))
        })
    }

    const fn mcp_name(self) -> &'static str {
        match self {
            Self::Batch => "bykit_batch",
            Self::Diff => "bykit_diff",
            Self::Find => "bykit_find",
            Self::Json => "bykit_json",
            Self::Log => "bykit_log",
            Self::Read => "bykit_read",
            Self::Sql => "bykit_sql",
            Self::Symbol => "bykit_symbol",
        }
    }

    const fn is_batch(self) -> bool {
        matches!(self, Self::Batch)
    }
}

#[derive(Default)]
pub(crate) struct Cache {
    files: HashMap<PathBuf, Session>,
}

#[derive(Default)]
struct Session {
    skipped: bool,
    offset: u64,
    scanned_len: u64,
    modified: Option<SystemTime>,
    folder: Option<(String, String)>,
    calls: HashMap<String, (Key, String, Coverage)>,
}

#[derive(Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Coverage {
    #[default]
    Unverified,
    Partial,
    Full,
}

// Only alive while scanning. Revisit an unfinished wrapper or direct call on the next scan.
struct Wrapper {
    id: String,
    start: u64,
    results: Vec<(String, String)>,
    bytes: usize,
}

struct OpenDirect {
    start: u64,
    raw: Option<String>,
}

#[derive(Default)]
struct Pending {
    wrapper: Option<Wrapper>,
    open_direct: HashMap<String, OpenDirect>,
    open_direct_bytes: usize,
    scan_direct: VecDeque<(u64, String, String)>,
    scan_direct_bytes: usize,
    early_outputs: HashMap<String, (u64, Vec<String>)>,
    early_output_bytes: usize,
}

impl Pending {
    fn clear(&mut self) {
        *self = Self::default();
    }

    fn rewind_offset(&self) -> Option<u64> {
        // Keep only offsets between scans. An output may precede the completion
        // event, or arrive after a bare completion in the next append.
        self.wrapper
            .iter()
            .map(|w| w.start)
            .chain(self.open_direct.values().map(|d| d.start))
            .chain(self.early_outputs.values().map(|(start, _)| *start))
            .chain(self.scan_direct.front().map(|entry| entry.0))
            .min()
    }

    fn has_direct_waiting(&self) -> bool {
        !self.open_direct.is_empty() || !self.scan_direct.is_empty()
    }

    fn push_scan_direct(&mut self, start: u64, id: String, raw: String) {
        if raw.len() > MAX_PENDING_BYTES {
            return;
        }
        self.take_scan_direct(&id);
        while self.scan_direct.len() >= MAX_PENDING_RESULTS
            || self.scan_direct_bytes + raw.len() > MAX_PENDING_BYTES
        {
            let Some((_, _, evicted)) = self.scan_direct.pop_front() else {
                break;
            };
            self.scan_direct_bytes -= evicted.len();
        }
        self.scan_direct_bytes += raw.len();
        self.scan_direct.push_back((start, id, raw));
    }

    fn take_scan_direct(&mut self, id: &str) -> Option<String> {
        let index = self.scan_direct.iter().position(|entry| entry.1 == id)?;
        let (_, _, raw) = self.scan_direct.remove(index)?;
        self.scan_direct_bytes = self.scan_direct_bytes.saturating_sub(raw.len());
        Some(raw)
    }

    fn take_open_direct(&mut self, id: &str) -> Option<OpenDirect> {
        let entry = self.open_direct.remove(id)?;
        if let Some(raw) = &entry.raw {
            self.open_direct_bytes = self.open_direct_bytes.saturating_sub(raw.len());
        }
        Some(entry)
    }

    fn push_early_output(&mut self, start: u64, id: String, output: &Value) -> bool {
        let texts: Vec<String> = extract_output_texts(output)
            .into_iter()
            .map(str::to_owned)
            .collect();
        let added: usize = texts.iter().map(String::len).sum();
        if self.early_outputs.len() >= MAX_PENDING_RESULTS
            || self.early_output_bytes.saturating_add(added) > MAX_PENDING_BYTES
        {
            return false;
        }
        if let Some((_, prev)) = self.early_outputs.remove(&id) {
            let prev_len: usize = prev.iter().map(String::len).sum();
            self.early_output_bytes = self.early_output_bytes.saturating_sub(prev_len);
        }
        self.early_output_bytes += added;
        self.early_outputs.insert(id, (start, texts));
        true
    }

    fn take_early_output(&mut self, id: &str) -> Option<Vec<String>> {
        let (_, texts) = self.early_outputs.remove(id)?;
        let len: usize = texts.iter().map(String::len).sum();
        self.early_output_bytes = self.early_output_bytes.saturating_sub(len);
        Some(texts)
    }
}

fn extract_output_texts(output: &Value) -> Vec<&str> {
    let blocks = output
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_else(|| std::slice::from_ref(output));
    blocks
        .iter()
        .filter_map(|block| block.as_str().or_else(|| block["text"].as_str()))
        .collect()
}

fn coverage(raw: &str, output: &Value) -> Coverage {
    coverage_texts(raw, extract_output_texts(output))
}

fn coverage_texts<'a>(raw: &str, texts: impl IntoIterator<Item = &'a str>) -> Coverage {
    if raw.is_empty() {
        return Coverage::Unverified;
    }
    let mut found = Coverage::Unverified;
    for text in texts {
        if text == raw || (raw.len() >= 32 && text.contains(raw)) {
            return Coverage::Full;
        }
        // A client can select an interior slice or keep only the two ends.
        // Avoid inferring delivery from short headers, call IDs or filenames.
        const MIN: usize = 96;
        if text.len() >= MIN
            && raw.len() >= MIN
            && (raw.contains(text)
                || raw.get(..MIN).is_some_and(|s| text.contains(s))
                || raw.get(raw.len() - MIN..).is_some_and(|s| text.contains(s)))
        {
            found = Coverage::Partial;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn sliced_and_unrelated_outputs_are_not_complete_matches() {
        let middle = "interior fragment ".repeat(10);
        let raw = format!("first line\n{middle}\nend");
        assert_eq!(coverage(&raw, &json!([{"text":middle}])), Coverage::Partial);
        assert_eq!(
            coverage(&raw, &json!([{"text":"first line"}])),
            Coverage::Unverified
        );
        assert_eq!(
            coverage(&raw, &json!([{"text":format!("header\n{raw}")}])),
            Coverage::Full
        );
    }

    #[test]
    fn recognizes_only_the_eight_read_only_mcp_tools() {
        for (cmd, mcp, tool) in [
            ("mcp.batch", "bykit_batch", Tool::Batch),
            ("mcp.diff", "bykit_diff", Tool::Diff),
            ("mcp.find", "bykit_find", Tool::Find),
            ("mcp.json", "bykit_json", Tool::Json),
            ("mcp.log", "bykit_log", Tool::Log),
            ("mcp.read", "bykit_read", Tool::Read),
            ("mcp.sql", "bykit_sql", Tool::Sql),
            ("mcp.symbol", "bykit_symbol", Tool::Symbol),
        ] {
            assert_eq!(Tool::from_stats_cmd(cmd), Some(tool));
            assert_eq!(Tool::from_mcp_name(mcp), Some(tool));
            assert_eq!(Tool::from_function_name(mcp), Some(tool));
            assert_eq!(
                Tool::from_function_name(&format!("mcp__bykit__{mcp}")),
                Some(tool)
            );
            assert_eq!(tool.mcp_name(), mcp);
        }
        assert_eq!(Tool::from_stats_cmd("mcp.page"), None);
        assert_eq!(Tool::from_mcp_name("bykit_page"), None);
        assert_eq!(Tool::from_function_name("mcp__bykit__bykit_page"), None);
        assert_eq!(Tool::from_stats_cmd("read"), None);
        assert_eq!(Tool::from_stats_cmd("run"), None);
        assert_eq!(Tool::from_mcp_name("bykit_unknown"), None);
    }

    #[test]
    fn a_late_output_needs_the_same_wrapper_id() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("log.jsonl");
        let mut log = File::create(&path).unwrap();
        writeln!(
            log,
            "{}",
            json!({"type":"session_meta","payload":{"cwd":"workspace"}})
        )
        .unwrap();
        let mut s = Session::default();
        let mut budget = 1000000;
        for (id, returned, state) in [
            ("a", "other", Coverage::Unverified),
            ("b", "b", Coverage::Full),
        ] {
            writeln!(
                log,
                "{}",
                json!({"type":"response_item","payload":{"type":"custom_tool_call","call_id":id}})
            )
            .unwrap();
            writeln!(log,"{}",json!({"type":"event_msg","payload":{"type":"item_completed","completed_at_ms":1000,"turn_id":"turn","item":{"type":"McpToolCall","tool":"bykit_batch","id":id,"result":{"content":[{"text":"sample"}]}}}})).unwrap();
            s.scan(&path, &mut budget).unwrap();
            assert_eq!(s.calls[id].2, Coverage::Unverified);
            writeln!(log,"{}",json!({"type":"response_item","payload":{"type":"custom_tool_call_output","call_id":returned,"output":[{"text":"sample"}]}})).unwrap();
            s.scan(&path, &mut budget).unwrap();
            assert_eq!(s.calls[id].2, state);
        }
        assert_eq!(s.calls.len(), 2);
    }

    #[test]
    fn direct_function_call_outputs_match_by_call_id_across_scans_and_parallel_order() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("direct.jsonl");
        let mut log = File::create(&path).unwrap();
        writeln!(
            log,
            "{}",
            json!({"type":"session_meta","payload":{"cwd":"workspace"}})
        )
        .unwrap();
        writeln!(
            log,
            "{}",
            json!({"type":"response_item","payload":{"type":"function_call","name":"mcp__bykit__bykit_read","call_id":"c1","arguments":"{}"}})
        )
        .unwrap();
        writeln!(
            log,
            "{}",
            json!({"type":"response_item","payload":{"type":"function_call","name":"mcp__bykit__bykit_find","call_id":"c2","arguments":"{}"}})
        )
        .unwrap();
        writeln!(
            log,
            "{}",
            json!({"type":"event_msg","payload":{"type":"item_completed","completed_at_ms":2000,"turn_id":"turn-1","item":{"type":"McpToolCall","tool":"bykit_read","id":"c1","result":{"content":[{"text":"read-body"}]}}}})
        )
        .unwrap();
        writeln!(
            log,
            "{}",
            json!({"type":"event_msg","payload":{"type":"item_completed","completed_at_ms":2000,"turn_id":"turn-1","item":{"type":"McpToolCall","tool":"bykit_find","id":"c2","result":{"content":[{"text":"find-body"}]}}}})
        )
        .unwrap();
        let mut s = Session::default();
        let mut budget = 1_000_000;
        assert!(s.scan(&path, &mut budget).unwrap());
        assert_eq!(s.calls["c1"].0.tool, Tool::Read);
        assert_eq!(s.calls["c2"].0.tool, Tool::Find);
        assert_eq!(s.calls["c1"].2, Coverage::Unverified);
        assert_eq!(s.calls["c2"].2, Coverage::Unverified);

        // Wrong call_id cannot verify c1; out-of-order c2 verifies only c2.
        writeln!(
            log,
            "{}",
            json!({"type":"response_item","payload":{"type":"function_call_output","call_id":"unrelated","output":"read-body"}})
        )
        .unwrap();
        writeln!(
            log,
            "{}",
            json!({"type":"response_item","payload":{"type":"function_call_output","call_id":"c2","output":"find-body"}})
        )
        .unwrap();
        assert!(s.scan(&path, &mut budget).unwrap());
        assert_eq!(s.calls["c1"].2, Coverage::Unverified);
        assert_eq!(s.calls["c2"].2, Coverage::Full);

        // Late c1 output arrives on a later scan; c2 remains Full and c1 becomes Full.
        writeln!(
            log,
            "{}",
            json!({"type":"response_item","payload":{"type":"function_call_output","call_id":"c1","output":[{"type":"input_text","text":"read-body"}]}})
        )
        .unwrap();
        assert!(s.scan(&path, &mut budget).unwrap());
        assert_eq!(s.calls["c1"].2, Coverage::Full);
        assert_eq!(s.calls["c2"].2, Coverage::Full);
        assert_eq!(s.calls.len(), 2);
    }

    #[test]
    fn early_function_call_output_and_bare_direct_calls_are_handled_without_skip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("early.jsonl");
        let mut log = File::create(&path).unwrap();
        writeln!(
            log,
            "{}",
            json!({"type":"session_meta","payload":{"cwd":"workspace"}})
        )
        .unwrap();
        // Output before McpToolCall
        writeln!(
            log,
            "{}",
            json!({"type":"response_item","payload":{"type":"function_call","name":"bykit_diff","call_id":"d1","arguments":"{}"}})
        )
        .unwrap();
        writeln!(
            log,
            "{}",
            json!({"type":"response_item","payload":{"type":"function_call_output","call_id":"d1","output":"diff-text"}})
        )
        .unwrap();
        let mut s = Session::default();
        let mut budget = 1_000_000;
        assert!(s.scan(&path, &mut budget).unwrap());
        assert!(s.calls.is_empty());
        writeln!(
            log,
            "{}",
            json!({"type":"event_msg","payload":{"type":"item_completed","completed_at_ms":3000,"turn_id":"turn-1","item":{"type":"McpToolCall","tool":"bykit_diff","id":"d1","result":{"content":[{"text":"diff-text"}]}}}})
        )
        .unwrap();
        // Bare McpToolCall followed by function_call_output in a later append.
        writeln!(
            log,
            "{}",
            json!({"type":"event_msg","payload":{"type":"item_completed","completed_at_ms":3000,"turn_id":"turn-1","item":{"type":"McpToolCall","tool":"bykit_sql","id":"s1","result":{"content":[{"text":"sql-text"}]}}}})
        )
        .unwrap();
        assert!(s.scan(&path, &mut budget).unwrap());
        assert_eq!(s.calls["d1"].2, Coverage::Full);
        assert_eq!(s.calls["s1"].2, Coverage::Unverified);
        writeln!(
            log,
            "{}",
            json!({"type":"response_item","payload":{"type":"function_call_output","call_id":"s1","output":"sql-text"}})
        )
        .unwrap();
        // Non-read-only browser tool is ignored
        writeln!(
            log,
            "{}",
            json!({"type":"event_msg","payload":{"type":"item_completed","completed_at_ms":3000,"turn_id":"turn-1","item":{"type":"McpToolCall","tool":"bykit_page","id":"p1","result":{"content":[{"text":"page-text"}]}}}})
        )
        .unwrap();
        assert!(s.scan(&path, &mut budget).unwrap());
        assert_eq!(s.calls.len(), 2);
        assert_eq!(s.calls["d1"].2, Coverage::Full);
        assert_eq!(s.calls["s1"].2, Coverage::Full);
        assert!(!s.calls.contains_key("p1"));

        // A code-mode result reported after wait has no enclosing wrapper.
        writeln!(
            log,
            "{}",
            json!({"type":"event_msg","payload":{"type":"item_completed","completed_at_ms":4000,"turn_id":"turn-1","item":{"type":"McpToolCall","tool":"bykit_log","id":"exec-detached","result":{"content":[{"text":"log-text"}]}}}})
        )
        .unwrap();
        assert!(s.scan(&path, &mut budget).unwrap());
        assert_eq!(s.calls["exec-detached"].2, Coverage::Unverified);
        assert_eq!(s.offset, log.metadata().unwrap().len());
        let remaining = budget;
        assert!(s.scan(&path, &mut budget).unwrap());
        assert_eq!(remaining, budget);
    }
}

#[derive(Clone, Hash, Eq, PartialEq)]
struct Key {
    dir: String,
    tool: Tool,
    ts: u64,
    chars: usize,
    page: u64,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct McpTotals {
    calls: usize,
    later_pages: usize,
    matched: usize,
    transcript_full: usize,
    transcript_partial: usize,
}

impl McpTotals {
    fn record_call(&mut self, later: usize) {
        self.calls += 1;
        self.later_pages += later;
    }

    fn record_match(&mut self, state: Coverage) {
        self.matched += 1;
        self.transcript_full += usize::from(state == Coverage::Full);
        self.transcript_partial += usize::from(state == Coverage::Partial);
    }
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Totals {
    agents: BTreeMap<String, usize>,
    batches: usize,
    later_pages: usize,
    matched: usize,
    transcript_full: usize,
    transcript_partial: usize,
    mcp: McpTotals,
    direct: McpTotals,
    tools: BTreeMap<String, McpTotals>,
    runs: usize,
    measured: usize,
    raw: u64,
    printed: u64,
}

impl Totals {
    fn record_call(&mut self, tool: Tool, later: usize) {
        self.mcp.record_call(later);
        if tool.is_batch() {
            self.batches += 1;
            self.later_pages += later;
        } else {
            self.direct.record_call(later);
        }
        self.tools
            .entry(tool.mcp_name().to_owned())
            .or_default()
            .record_call(later);
    }

    fn record_match(&mut self, tool: Tool, state: Coverage) {
        self.mcp.record_match(state);
        if tool.is_batch() {
            self.matched += 1;
            self.transcript_full += usize::from(state == Coverage::Full);
            self.transcript_partial += usize::from(state == Coverage::Partial);
        } else {
            self.direct.record_match(state);
        }
        self.tools
            .entry(tool.mcp_name().to_owned())
            .or_default()
            .record_match(state);
    }
}

#[derive(Default)]
struct TurnInfo {
    dir: String,
    last: u64,
    count: usize,
    later: usize,
    mcp_count: usize,
    mcp_later: usize,
    direct_count: usize,
    direct_later: usize,
    tools: BTreeMap<String, usize>,
}

fn collect(dir: &Path, depth: u8, cutoff: u64, paths: &mut Vec<(u64, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for item in entries.flatten() {
        let Ok(kind) = item.file_type() else { continue };
        if kind.is_dir() && depth > 0 {
            collect(&item.path(), depth - 1, cutoff, paths);
        } else if kind.is_file() && item.path().extension().is_some_and(|ext| ext == "jsonl") {
            if let Some(t) = item
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            {
                if t.as_secs() >= cutoff {
                    paths.push((t.as_secs(), item.path()));
                }
            }
        }
    }
}

impl Session {
    fn parse(&mut self, line: &[u8], pending: &mut Pending) -> Option<()> {
        let line = std::str::from_utf8(line).ok()?;
        let direct_call = line.contains("function_call") && line.contains("bykit_");
        let direct_output = pending.has_direct_waiting() && line.contains("function_call_output");
        if !line.contains("session_meta")
            && !line.contains("custom_tool_call")
            && !line.contains("turn_context")
            && !direct_call
            && !direct_output
            && !(line.contains("McpToolCall") && line.contains("bykit_"))
        {
            return None;
        }
        let event: Value = serde_json::from_str(line).ok()?;
        let p = &event["payload"];
        if event["type"] == "turn_context" {
            pending.clear();
            return Some(());
        }
        if event["type"] == "response_item" {
            match p["type"].as_str()? {
                "custom_tool_call" => {
                    pending.wrapper = p["call_id"].as_str().map(|id| Wrapper {
                        id: id.to_owned(),
                        start: self.offset,
                        results: Vec::new(),
                        bytes: 0,
                    });
                }
                "custom_tool_call_output" => {
                    let wrapper = pending.wrapper.take()?;
                    if p["call_id"] == wrapper.id {
                        for (id, raw) in wrapper.results {
                            if let Some((_, _, state)) = self.calls.get_mut(&id) {
                                *state = (*state).max(coverage(&raw, &p["output"]));
                            }
                        }
                    }
                }
                "function_call" => {
                    let Some(name) = p["name"].as_str() else {
                        return Some(());
                    };
                    if Tool::from_function_name(name).is_some() {
                        if let Some(call_id) = p["call_id"].as_str() {
                            if pending.open_direct.contains_key(call_id)
                                || pending.open_direct.len() < MAX_PENDING_RESULTS
                            {
                                pending.open_direct.entry(call_id.to_owned()).or_insert(
                                    OpenDirect {
                                        start: self.offset,
                                        raw: None,
                                    },
                                );
                            } else {
                                self.skipped = true;
                            }
                        }
                    }
                }
                "function_call_output" => {
                    let Some(call_id) = p["call_id"].as_str() else {
                        return Some(());
                    };
                    if let Some(direct) = pending.take_open_direct(call_id) {
                        if let Some(raw) = direct.raw {
                            if let Some((_, _, state)) = self.calls.get_mut(call_id) {
                                *state = (*state).max(coverage(&raw, &p["output"]));
                            }
                        } else if !pending.push_early_output(
                            direct.start,
                            call_id.to_owned(),
                            &p["output"],
                        ) {
                            self.skipped = true;
                        }
                    } else if let Some(raw) = pending.take_scan_direct(call_id) {
                        if let Some((_, _, state)) = self.calls.get_mut(call_id) {
                            *state = (*state).max(coverage(&raw, &p["output"]));
                        }
                    }
                }
                _ => {}
            }
            return Some(());
        }
        if event["type"] == "session_meta" {
            let cwd = p["cwd"].as_str()?;
            let hash = cwd.bytes().fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
            let label = Path::new(cwd).file_name()?.to_str()?.to_owned();
            self.folder = Some((format!("{hash:016x}"), label));
            return Some(());
        }
        let item = &p["item"];
        if p["type"] != "item_completed" || item["type"] != "McpToolCall" {
            return None;
        }
        let tool = Tool::from_mcp_name(item["tool"].as_str()?)?;
        let content = item["result"]["content"]
            .as_array()
            .or_else(|| item["result"]["Ok"]["content"].as_array())?;
        if content.len() != 1 {
            return None;
        }
        let raw = content[0]["text"].as_str()?;
        let key = Key {
            dir: self.folder.as_ref()?.0.clone(),
            tool,
            ts: p["completed_at_ms"].as_u64()? / 1000,
            chars: raw.chars().count(),
            page: item["arguments"]["page"].as_u64().unwrap_or(1),
        };
        let id = item["id"].as_str()?.to_owned();
        let turn = p["turn_id"].as_str()?.to_owned();
        match self.calls.get_mut(&id) {
            Some((existing_key, existing_turn, _))
                if *existing_key == key && *existing_turn == turn => {}
            _ => {
                self.calls
                    .insert(id.clone(), (key, turn, Coverage::Unverified));
            }
        }
        if let Some(early) = pending.take_early_output(&id) {
            if let Some((_, _, state)) = self.calls.get_mut(&id) {
                *state = (*state).max(coverage_texts(raw, early.iter().map(String::as_str)));
            }
        } else if let Some(direct) = pending.open_direct.get_mut(&id) {
            let prev = direct.raw.as_ref().map_or(0, String::len);
            let next_bytes = pending
                .open_direct_bytes
                .saturating_sub(prev)
                .saturating_add(raw.len());
            if next_bytes <= MAX_PENDING_BYTES {
                pending.open_direct_bytes = next_bytes;
                direct.raw = Some(raw.to_owned());
            } else {
                self.skipped = true;
            }
        } else if let Some(wrapper) = pending.wrapper.as_mut() {
            wrapper.bytes = wrapper.bytes.saturating_add(raw.len());
            if wrapper.bytes <= MAX_PENDING_BYTES && wrapper.results.len() < MAX_PENDING_RESULTS {
                wrapper.results.push((id, raw.to_owned()));
            } else {
                self.skipped = true;
            }
        } else if !id.starts_with("exec-") {
            // A code-mode completion without its wrapper (e.g. after wait)
            // has no direct function output to join. Leave it unverified
            // without replaying that entire turn on every append.
            pending.push_scan_direct(self.offset, id, raw.to_owned());
        }
        Some(())
    }

    fn scan(&mut self, path: &Path, budget: &mut u64) -> std::io::Result<bool> {
        let mut file = File::open(path)?;
        let meta = file.metadata()?;
        let modified = meta.modified().ok();
        // The resume offset may precede the end while a call is pending.
        // An unchanged file needs no more work until the next append.
        if meta.len() == self.scanned_len && modified.is_some() && self.modified == modified {
            return Ok(!self.skipped);
        }
        if meta.len() <= self.scanned_len {
            *self = Self::default();
        }
        let len = meta.len() - self.offset;
        if len == 0 {
            return Ok(!self.skipped);
        }
        if len > *budget {
            return Ok(false);
        }
        *budget -= len;
        file.seek(SeekFrom::Start(self.offset))?;
        let mut reader = BufReader::new(file.take(len));
        const MAX_LINE: usize = 8 * 1024 * 1024;
        let mut line = Vec::new();
        let mut pending = Pending::default();
        loop {
            line.clear();
            let n = reader
                .by_ref()
                .take(MAX_LINE as u64)
                .read_until(b'\n', &mut line)?;
            if n == 0 {
                break;
            }
            if !line.ends_with(b"\n") {
                // An active writer may still be appending this record.
                if n < MAX_LINE {
                    break;
                }
                let skipped = reader.skip_until(b'\n')?;
                self.offset += (n + skipped) as u64;
                self.skipped = true;
                pending.clear();
                continue;
            }
            self.parse(&line, &mut pending);
            self.offset += n as u64;
        }
        if let Some(start) = pending.rewind_offset() {
            self.offset = start;
        }
        self.scanned_len = meta.len();
        self.modified = modified;
        Ok(!self.skipped)
    }
}

impl Cache {
    pub(crate) fn report(&mut self) -> crate::Result<Value> {
        let cutoff = now().saturating_sub(86400);
        let mut paths = Vec::new();
        if let Some(home) = std::env::var_os("CODEX_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::home_dir().map(|p| p.join(".codex")))
        {
            collect(&home.join("sessions"), 3, cutoff, &mut paths);
            collect(&home.join("archived_sessions"), 0, cutoff, &mut paths);
        }
        paths.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
        let mut budget = 1024 * 1024 * 1024;
        let mut active = HashSet::new();
        let mut partial = false;
        for (_, path) in paths {
            let session = self.files.entry(path.clone()).or_default();
            partial |= !session.scan(&path, &mut budget).unwrap_or(false);
            session.calls.retain(|_, (key, _, _)| key.ts >= cutoff);
            active.insert(path);
        }
        self.files.retain(|p, _| active.contains(p));
        let mut ordered_files: Vec<_> = self.files.iter().collect();
        ordered_files.sort_unstable_by(|a, b| a.0.cmp(b.0));
        let mut labels = HashMap::new();
        let mut calls: HashMap<&Key, HashMap<&str, (&str, Coverage)>> = HashMap::new();
        for (_, file) in ordered_files {
            if let Some((hash, name)) = &file.folder {
                labels.insert(hash, name);
            }
            for (id, (key, turn, state)) in &file.calls {
                calls
                    .entry(key)
                    .or_default()
                    .entry(id.as_str())
                    .and_modify(|(existing_turn, existing_state)| {
                        if *existing_turn == turn.as_str() {
                            *existing_state = (*existing_state).max(*state);
                        }
                    })
                    .or_insert((turn.as_str(), *state));
            }
        }
        let mut rows = BTreeMap::<String, Totals>::new();
        let mut candidates = HashMap::<Key, (usize, bool)>::new();
        let version = env!("CARGO_PKG_VERSION");
        super::read_entries(Some("24h"), |e| {
            let current = e.v.as_deref() == Some(version);
            if let Some(tool) = Tool::from_stats_cmd(&e.cmd) {
                let page = e.page.as_ref().and_then(Value::as_u64).unwrap_or(1);
                let later = usize::from(page > 1);
                if current {
                    let row = rows.entry(e.cwd_hash.clone()).or_default();
                    row.record_call(tool, later);
                }
                let key = Key {
                    dir: e.cwd_hash,
                    tool,
                    ts: e.ts,
                    chars: e.out_chars,
                    page,
                };
                let count = candidates.entry(key).or_default();
                count.0 += 1;
                count.1 = current;
            } else if current && e.cmd == "run" {
                let row = rows.entry(e.cwd_hash).or_default();
                row.runs += 1;
                let agent = e
                    .agent
                    .as_deref()
                    .and_then(super::known_agent)
                    .unwrap_or("unknown");
                *row.agents.entry(agent.to_owned()).or_default() += 1;
                if let (Some(raw), Some(out)) = (e.raw_bytes, e.out_bytes) {
                    row.measured += 1;
                    row.raw = row.raw.saturating_add(raw);
                    row.printed = row.printed.saturating_add(out as u64);
                }
            }
        })?;
        let mut turns = BTreeMap::<&str, TurnInfo>::new();
        for (key, (n, current)) in candidates {
            if current && n == 1 {
                if let Some(ids) = calls.get(&key).filter(|ids| ids.len() == 1) {
                    let row = rows.get_mut(&key.dir).unwrap();
                    let later = usize::from(key.page > 1);
                    for &(turn, state) in ids.values() {
                        row.record_match(key.tool, state);
                        let info = turns.entry(turn).or_insert_with(|| TurnInfo {
                            dir: key.dir.clone(),
                            last: key.ts,
                            ..Default::default()
                        });
                        info.last = info.last.max(key.ts);
                        info.mcp_count += 1;
                        info.mcp_later += later;
                        if key.tool.is_batch() {
                            info.count += 1;
                            info.later += later;
                        } else {
                            info.direct_count += 1;
                            info.direct_later += later;
                        }
                        *info
                            .tools
                            .entry(key.tool.mcp_name().to_owned())
                            .or_default() += 1;
                    }
                }
            }
        }
        let projects: Vec<_> = rows
            .into_iter()
            .map(|(dir, totals)| {
                json!({
                    "folder": labels.get(&dir),
                    "hash": dir.chars().take(8).collect::<String>(),
                    "totals": totals
                })
            })
            .collect();
        let turns: Vec<_> = turns
            .into_iter()
            .map(|(id, info)| {
                json!({
                    "hash": info.dir.chars().take(8).collect::<String>(),
                    "id": id.chars().rev().take(8).collect::<String>().chars().rev().collect::<String>(),
                    "folder": labels.get(&info.dir),
                    "last": info.last,
                    "count": info.count,
                    "later": info.later,
                    "mcpCount": info.mcp_count,
                    "mcpLater": info.mcp_later,
                    "directCount": info.direct_count,
                    "directLater": info.direct_later,
                    "tools": info.tools
                })
            })
            .collect();
        Ok(json!({
            "version": version,
            "projects": projects,
            "turns": turns,
            "partial": partial,
            "files": self.files.len(),
            "generatedAt": now()
        }))
    }
}
