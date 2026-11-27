use crate::{input, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn path() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
    }
    .map(|p| p.join("bykit/stats.jsonl"))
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
}

pub fn log(
    cmd: &str,
    exit: i32,
    out_chars: usize,
    truncated_chars: usize,
    elapsed: Duration,
    enabled: bool,
    page: Option<serde_json::Value>,
) {
    if !enabled {
        return;
    }
    let attempt = || -> std::io::Result<()> {
        let Some(path) = path() else {
            return Ok(());
        };
        fs::create_dir_all(path.parent().expect("stats parent"))?;
        let cwd = std::env::current_dir()?.to_string_lossy().into_owned();
        // Stable FNV-1a; only a one-way directory identifier is logged.
        let hash = cwd.bytes().fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
        let entry = Entry {
            ts: now(),
            cmd: cmd.into(),
            cwd_hash: format!("{hash:016x}"),
            exit,
            out_chars,
            truncated_chars,
            ms: elapsed.as_millis(),
            page,
        };
        let mut line = serde_json::to_vec(&entry)?;
        line.push(b'\n');
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?
            .write_all(&line)
    };
    let _ = attempt();
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Totals {
    count: usize,
    out_chars: usize,
    truncated_chars: usize,
    failures: usize,
}
pub fn summary(since: Option<&str>, json: bool) -> Result<String> {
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
    let cutoff = now().saturating_sub(seconds);
    let content = match path().map(fs::read_to_string) {
        Some(Ok(content)) => content,
        Some(Err(e)) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
        _ => String::new(),
    };
    let mut totals: BTreeMap<String, Totals> = BTreeMap::new();
    for line in content.lines() {
        // An interrupted append or an older record must not break the report.
        if let Ok(entry) = serde_json::from_str::<Entry>(line) {
            if entry.ts < cutoff || entry.cmd == "cli" {
                continue;
            }
            let total = totals.entry(entry.cmd).or_default();
            total.count += 1;
            total.out_chars += entry.out_chars;
            total.truncated_chars += entry.truncated_chars;
            total.failures += usize::from(entry.exit != 0);
        }
    }
    if json {
        return Ok(serde_json::to_string(&totals)?);
    }
    if totals.is_empty() {
        return Ok("No recorded invocations".into());
    }
    Ok(totals
        .into_iter()
        .map(|(cmd, t)| {
            format!(
                "{cmd}: {} calls, {} output chars, {} truncated chars saved, {} failures",
                t.count, t.out_chars, t.truncated_chars, t.failures
            )
        })
        .collect::<Vec<_>>()
        .join("\n"))
}
