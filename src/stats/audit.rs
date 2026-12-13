//! On-demand only. Keep matching metadata in the dashboard process, never prompts or results.
use super::now;
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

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

#[derive(Default)]
pub(crate) struct Cache {
    files: HashMap<PathBuf, Session>,
}

#[derive(Default)]
struct Session {
    skipped: bool,
    offset: u64,
    modified: Option<SystemTime>,
    folder: Option<(String, String)>,
    calls: HashMap<String, (Key, String, Coverage)>,
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Coverage {
    Full,
    Partial,
    #[default]
    Unverified,
}

// Only alive while scanning. Revisit an unfinished wrapper on the next incremental scan.
struct Wrapper {
    id: String,
    start: u64,
    results: Vec<(String, String)>,
    bytes: usize,
}

fn coverage(raw: &str, output: &Value) -> Coverage {
    let mut found = Coverage::Unverified;
    let blocks = output
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_else(|| std::slice::from_ref(output));
    for block in blocks {
        let Some(text) = block.as_str().or_else(|| block["text"].as_str()) else {
            continue;
        };
        if raw.is_empty() {
            continue;
        }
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
    fn a_late_output_needs_the_same_wrapper_id() {
        use std::io::Write;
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
}

#[derive(Clone, Hash, Eq, PartialEq)]
struct Key {
    dir: String,
    ts: u64,
    chars: usize,
    page: u64,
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
    runs: usize,
    measured: usize,
    raw: u64,
    printed: u64,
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
    fn parse(&mut self, line: &[u8], pending: &mut Option<Wrapper>) -> Option<()> {
        let line = std::str::from_utf8(line).ok()?;
        if !line.contains("session_meta")
            && !line.contains("custom_tool_call")
            && !line.contains("turn_context")
            && !(line.contains("McpToolCall") && line.contains("bykit_batch"))
        {
            return None;
        }
        let event: Value = serde_json::from_str(line).ok()?;
        let p = &event["payload"];
        if event["type"] == "turn_context" {
            *pending = None;
            return Some(());
        }
        if event["type"] == "response_item" {
            match p["type"].as_str()? {
                "custom_tool_call" => {
                    *pending = p["call_id"].as_str().map(|id| Wrapper {
                        id: id.to_owned(),
                        start: self.offset,
                        results: Vec::new(),
                        bytes: 0,
                    });
                }
                "custom_tool_call_output" => {
                    let wrapper = pending.take()?;
                    if p["call_id"] == wrapper.id {
                        for (id, raw) in wrapper.results {
                            if let Some((_, _, state)) = self.calls.get_mut(&id) {
                                *state = coverage(&raw, &p["output"]);
                            }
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
        if p["type"] != "item_completed"
            || item["type"] != "McpToolCall"
            || item["tool"] != "bykit_batch"
        {
            return None;
        }
        let content = item["result"]["content"].as_array()?;
        if content.len() != 1 {
            return None;
        }
        let key = Key {
            dir: self.folder.as_ref()?.0.clone(),
            ts: p["completed_at_ms"].as_u64()? / 1000,
            chars: content[0]["text"].as_str()?.chars().count(),
            page: item["arguments"]["page"].as_u64().unwrap_or(1),
        };
        let id = item["id"].as_str()?.to_owned();
        self.calls.insert(
            id.clone(),
            (key, p["turn_id"].as_str()?.to_owned(), Coverage::Unverified),
        );
        if let Some(wrapper) = pending {
            let raw = content[0]["text"].as_str()?;
            wrapper.bytes += raw.len();
            if wrapper.bytes <= 8 * 1024 * 1024 && wrapper.results.len() < 128 {
                wrapper.results.push((id, raw.to_owned()));
            } else {
                self.skipped = true;
            }
        }
        Some(())
    }

    fn scan(&mut self, path: &Path, budget: &mut u64) -> std::io::Result<bool> {
        let mut file = File::open(path)?;
        let meta = file.metadata()?;
        let modified = meta.modified().ok();
        if meta.len() < self.offset || (meta.len() == self.offset && self.modified != modified) {
            *self = Self::default();
        }
        self.modified = modified;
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
        let mut pending = None;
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
                pending = None;
                continue;
            }
            self.parse(&line, &mut pending);
            self.offset += n as u64;
        }
        if let Some(wrapper) = pending {
            self.offset = wrapper.start;
        }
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
        let mut labels = HashMap::new();
        let mut calls: HashMap<&Key, HashMap<&str, (&str, Coverage)>> = HashMap::new();
        for file in self.files.values() {
            if let Some((hash, name)) = &file.folder {
                labels.insert(hash, name);
            }
            for (id, (key, turn, state)) in &file.calls {
                calls.entry(key).or_default().insert(id, (turn, *state));
            }
        }
        let mut rows = BTreeMap::<String, Totals>::new();
        let mut candidates = HashMap::<Key, (usize, bool)>::new();
        let version = env!("CARGO_PKG_VERSION");
        super::read_entries(Some("24h"), |e| {
            let current = e.v.as_deref() == Some(version);
            if e.cmd == "mcp.batch" {
                let page = e.page.as_ref().and_then(Value::as_u64).unwrap_or(1);
                if current {
                    let row = rows.entry(e.cwd_hash.clone()).or_default();
                    row.batches += 1;
                    row.later_pages += usize::from(page > 1);
                }
                let key = Key {
                    dir: e.cwd_hash,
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
        let mut turns = BTreeMap::new();
        for (key, (n, current)) in candidates {
            if current && n == 1 {
                if let Some(ids) = calls.get(&key).filter(|ids| ids.len() == 1) {
                    let row = rows.get_mut(&key.dir).unwrap();
                    row.matched += 1;
                    for &(turn, state) in ids.values() {
                        row.transcript_full += usize::from(state == Coverage::Full);
                        row.transcript_partial += usize::from(state == Coverage::Partial);
                        let info = turns.entry(turn).or_insert((key.dir.clone(), key.ts, 0, 0));
                        info.1 = info.1.max(key.ts);
                        info.2 += 1;
                        info.3 += usize::from(key.page > 1);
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
        let turns: Vec<_> = turns.into_iter().map(|(id, (dir, last, count, later))| {
            json!({
                "hash": dir.chars().take(8).collect::<String>(),
                "id": id.chars().rev().take(8).collect::<String>().chars().rev().collect::<String>(),
                "folder": labels.get(&dir), "last": last, "count": count, "later": later
            })
        }).collect();
        Ok(json!({
            "version": version, "projects": projects, "turns": turns,
            "partial": partial, "files": self.files.len(), "generatedAt": now()
        }))
    }
}
