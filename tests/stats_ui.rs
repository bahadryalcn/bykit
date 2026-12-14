use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{Shutdown, SocketAddr, TcpStream},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::tempdir;

const TIMEOUT: Duration = Duration::from_secs(10);

struct Dashboard {
    child: Child,
    address: SocketAddr,
    token: String,
}

impl Dashboard {
    fn start(state_dir: &Path, extra_args: &[&str]) -> Self {
        let mut child = Command::new(assert_cmd::cargo::cargo_bin!("bykit"))
            .current_dir(state_dir)
            .env("BYKIT_STATS", "off")
            .env("CODEX_HOME", state_dir.join(".codex"))
            .env("LOCALAPPDATA", state_dir)
            .env("XDG_STATE_HOME", state_dir)
            .env("APPDATA", state_dir)
            .env("XDG_CONFIG_HOME", state_dir)
            .env("HOME", state_dir)
            .args(["stats", "--ui", "--no-open", "--for", "3"])
            .args(extra_args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut line = String::new();
            let res = BufReader::new(stdout).read_line(&mut line);
            let _ = tx.send(res.map(|_| line));
        });
        let first_line = rx.recv_timeout(TIMEOUT).unwrap().unwrap();
        let trimmed = first_line.trim();
        let rest = trimmed
            .strip_prefix("http://")
            .unwrap_or_else(|| panic!("unexpected url line: {trimmed:?}"));
        let (host_port, frag) = rest
            .split_once("/#t=")
            .unwrap_or_else(|| panic!("missing #t= token in {trimmed:?}"));
        let address: SocketAddr = host_port.parse().unwrap();
        assert_eq!(frag.len(), 32, "expected 128-bit hex token, got {frag:?}");
        Self {
            child,
            address,
            token: frag.to_owned(),
        }
    }

    fn request(&self, raw: &[u8]) -> String {
        let mut stream = TcpStream::connect_timeout(&self.address, TIMEOUT).unwrap();
        stream.set_read_timeout(Some(TIMEOUT)).unwrap();
        stream.set_write_timeout(Some(TIMEOUT)).unwrap();
        stream.write_all(raw).unwrap();
        let _ = stream.shutdown(Shutdown::Write);
        let mut out = String::new();
        stream.read_to_string(&mut out).unwrap();
        out
    }

    fn host(&self) -> String {
        format!("127.0.0.1:{}", self.address.port())
    }
}

impl Drop for Dashboard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn split_http(response: &str) -> (&str, &str) {
    response
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("malformed HTTP response: {response:?}"))
}

fn assert_security_headers(headers: &str) {
    let expected = [
        "Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; frame-ancestors 'none'",
        "X-Content-Type-Options: nosniff",
        "Cache-Control: no-store",
        "Referrer-Policy: no-referrer",
        "Cross-Origin-Resource-Policy: same-origin",
    ];
    for header in expected {
        assert!(
            headers.contains(header),
            "missing header {header:?} in:\n{headers}"
        );
    }
}

#[test]
fn audit_matches_only_unique_current_calls_and_refreshes_appended_sessions() {
    let root = tempdir().unwrap();
    let sessions = root.path().join(".codex/sessions/2026/12/13");
    let state = root.path().join("bykit");
    fs::create_dir_all(&sessions).unwrap();
    fs::create_dir_all(&state).unwrap();
    let cwd = root.path().join("private-parent").join("app");
    let hash = cwd
        .to_str()
        .unwrap()
        .bytes()
        .fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        - 30;
    let version = env!("CARGO_PKG_VERSION");
    let batch = |page, v: &str| {
        json!({"ts":ts,"cmd":"mcp.batch","cwdHash":format!("{hash:016x}"),
        "exit":0,"ms":1,"outChars":2,"truncatedChars":42,"page":page,"v":v})
    };
    let mut run = batch(1, version);
    run["cmd"] = json!("run");
    run["rawBytes"] = json!(500);
    run["outBytes"] = json!(100);
    run["agent"] = json!("codex");
    let rows = [
        batch(1, version),
        batch(2, version),
        batch(3, version),
        batch(3, "old"),
        run,
    ];
    fs::write(
        state.join("stats.jsonl"),
        rows.iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    )
    .unwrap();
    let path = sessions.join("rollout.jsonl");
    let meta = json!({"type":"session_meta","payload":{"cwd":cwd}});
    let wrapper =
        json!({"type":"response_item","payload":{"type":"custom_tool_call","call_id":"outer"}});
    let output = json!({"type":"response_item","payload":{"type":"custom_tool_call_output","call_id":"outer","output":[{"type":"input_text","text":"é!"}]}});
    let event = |page| {
        json!({"type":"event_msg","payload":{"type":"item_completed","turn_id":"turn-00000001",
        "completed_at_ms":ts*1000,"item":{"id":format!("call-{page}"),"type":"McpToolCall","tool":"bykit_batch",
        "arguments":{"page":page,"secret":"test-private-input"},"result":{"content":[{"text":"é!"}]}}}})
    };
    fs::write(
        &path,
        format!(
            "{meta}\n{wrapper}\n{}\n{output}\n{}\n{}",
            event(1),
            event(3),
            event(2)
        ),
    )
    .unwrap();
    let server = Dashboard::start(root.path(), &[]);
    let host = server.host();
    let denied =
        server.request(format!("GET /api/audit HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes());
    assert!(denied.starts_with("HTTP/1.1 403"));
    let check = || {
        let req = format!(
            "GET /api/audit HTTP/1.1\r\nHost: {host}\r\nX-Bykit-Token: {}\r\n\r\n",
            server.token
        );
        let resp = server.request(req.as_bytes());
        let (headers, body) = split_http(&resp);
        assert_security_headers(headers);
        assert!(!body.contains("private") && !body.contains("é!"));
        serde_json::from_str::<Value>(body).unwrap()
    };
    let disabled = server.request(
        format!(
            "GET /api/audit HTTP/1.1\r\nHost: {host}\r\nX-Bykit-Token: {}\r\n\r\n",
            server.token
        )
        .as_bytes(),
    );
    assert!(disabled.starts_with("HTTP/1.1 403"));
    let audit = || {
        let mut command = cargo_bin_cmd!("bykit");
        command
            .env("LOCALAPPDATA", root.path())
            .env("XDG_STATE_HOME", root.path())
            .env("CODEX_HOME", root.path().join(".codex"))
            .args(["stats", "--audit", "--json"]);
        command
    };
    audit().assert().code(2);
    fs::write(state.join("session-audit.sha256"), "a".repeat(64)).unwrap();
    let first = check();
    let cli = audit().assert().success();
    let cli_report: Value = serde_json::from_slice(&cli.get_output().stdout).unwrap();
    assert_eq!(cli_report["projects"], first["projects"]);
    let row = &first["projects"][0];
    assert_eq!(row["folder"], "app");
    assert_eq!(row["totals"]["matched"], 1);
    assert_eq!(row["totals"]["transcriptFull"], 1);
    assert_eq!(row["totals"]["transcriptPartial"], 0);
    assert_eq!(row["totals"]["laterPages"], 2);
    assert_eq!(row["totals"]["batches"], 3);
    assert_eq!(row["totals"]["raw"], 500);
    assert_eq!(row["totals"]["printed"], 100);
    assert_eq!(row["totals"]["agents"]["codex"], 1);
    let mut file = fs::OpenOptions::new().append(true).open(path).unwrap();
    writeln!(file).unwrap();
    for _ in 0..2 {
        let report = check();
        assert_eq!(report["turns"][0]["count"], 2);
        assert_eq!(report["turns"][0]["later"], 1);
        assert_eq!(report["turns"][0]["mcpCount"], 2);
        assert_eq!(report["turns"][0]["mcpLater"], 1);
        assert_eq!(report["turns"][0]["directCount"], 0);
        assert_eq!(report["projects"][0]["totals"]["matched"], 2);
        assert_eq!(report["projects"][0]["totals"]["mcp"]["matched"], 2);
        assert_eq!(report["projects"][0]["totals"]["direct"]["calls"], 0);
    }
}

#[test]
fn audit_covers_all_eight_read_only_mcp_tools_with_ambiguity_and_run_constraints() {
    let root = tempdir().unwrap();
    let sessions = root.path().join(".codex/sessions/2026/12/14");
    let archived = root.path().join(".codex/archived_sessions");
    let state = root.path().join("bykit");
    fs::create_dir_all(&sessions).unwrap();
    fs::create_dir_all(&archived).unwrap();
    fs::create_dir_all(&state).unwrap();

    let fnv_hash = |p: &Path| {
        let h = p
            .to_str()
            .unwrap()
            .bytes()
            .fold(0xcbf29ce484222325u64, |acc, b| {
                (acc ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
        format!("{h:016x}")
    };

    let app_cwd = root.path().join("private-parent").join("app");
    let direct_cwd = root.path().join("private-parent").join("direct-only");
    let app_hash = fnv_hash(&app_cwd);
    let direct_hash = fnv_hash(&direct_cwd);

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        - 60;
    let version = env!("CARGO_PKG_VERSION");

    let batch_text = "batch-result-body-with-32-chars!";
    let read_text = "same-len-payload-aaaa-1234567890";
    let find_text = "same-len-payload-bbbb-0987654321";
    assert_eq!(read_text.chars().count(), find_text.chars().count());
    let partial_middle = "interior-segment-".repeat(8);
    let json_text = format!("head-line\n{partial_middle}\ntail-line");
    let log_text = "ERROR: sample diagnostic entry 01";
    let symbol_text = "fn ambiguous_symbol() -> usize {}";
    let sql_text = "id|name\n1|alpha-beta-gamma-delta";
    let diff_text = "src/main.rs +4 -1 modified lines";
    let page_text = "browser page output ignored here";
    let direct_only_text = "direct-only-read-body-32-chars!!";

    let mcp_entry = |hash: &str, cmd: &str, at: u64, page: u64, chars: usize, v: &str| {
        json!({
            "ts": at,
            "cmd": cmd,
            "cwdHash": hash,
            "exit": 0,
            "ms": 2,
            "outChars": chars,
            "truncatedChars": 0,
            "page": page,
            "v": v
        })
    };

    let mut batch_row = mcp_entry(
        &app_hash,
        "mcp.batch",
        ts,
        1,
        batch_text.chars().count(),
        version,
    );
    batch_row["batch"] = json!({"ok": 3, "noMatches": 0, "errors": 0, "partial": 0});

    let rows = vec![
        // 1. Batch with 3 items (counts once)
        batch_row,
        // 2-3. Same (dir, ts, chars, page), different tools -> both uniquely match via tool identity
        mcp_entry(
            &app_hash,
            "mcp.read",
            ts,
            1,
            read_text.chars().count(),
            version,
        ),
        mcp_entry(
            &app_hash,
            "mcp.find",
            ts,
            1,
            find_text.chars().count(),
            version,
        ),
        // 4. Direct later page with partial transcript coverage
        mcp_entry(
            &app_hash,
            "mcp.json",
            ts + 1,
            2,
            json_text.chars().count(),
            version,
        ),
        // 5. Direct tool inside custom_tool_call wrapper with unverified output
        mcp_entry(
            &app_hash,
            "mcp.log",
            ts + 2,
            1,
            log_text.chars().count(),
            version,
        ),
        // 6-7. Duplicate (dir, tool, ts, chars, page) -> ambiguous, neither matches
        mcp_entry(
            &app_hash,
            "mcp.symbol",
            ts + 3,
            1,
            symbol_text.chars().count(),
            version,
        ),
        mcp_entry(
            &app_hash,
            "mcp.symbol",
            ts + 3,
            1,
            symbol_text.chars().count(),
            version,
        ),
        // 8-9. Current + old version collision -> ambiguous across versions, not matched
        mcp_entry(
            &app_hash,
            "mcp.sql",
            ts + 4,
            1,
            sql_text.chars().count(),
            version,
        ),
        mcp_entry(
            &app_hash,
            "mcp.sql",
            ts + 4,
            1,
            sql_text.chars().count(),
            "0.4.24",
        ),
        // 10. Single stats entry vs two distinct Codex call IDs -> ambiguous, not matched
        mcp_entry(
            &app_hash,
            "mcp.diff",
            ts + 5,
            1,
            diff_text.chars().count(),
            version,
        ),
        // 11-13. Non-read-only MCP tool and non-run CLI commands -> excluded
        mcp_entry(
            &app_hash,
            "mcp.page",
            ts + 6,
            1,
            page_text.chars().count(),
            version,
        ),
        mcp_entry(
            &app_hash,
            "read",
            ts + 6,
            1,
            read_text.chars().count(),
            version,
        ),
        json!({
            "ts": ts + 6, "cmd": "check", "cwdHash": app_hash, "exit": 0, "ms": 5,
            "outChars": 50, "truncatedChars": 0, "rawBytes": 900, "outBytes": 100,
            "agent": "codex", "v": version
        }),
        // 14-16. Run constraints: measured current, unmeasured current (unknown agent), old version
        json!({
            "ts": ts + 7, "cmd": "run", "cwdHash": app_hash, "exit": 0, "ms": 10,
            "outChars": 250, "truncatedChars": 0, "rawBytes": 1000, "outBytes": 250,
            "agent": "codex", "v": version
        }),
        json!({
            "ts": ts + 7, "cmd": "run", "cwdHash": app_hash, "exit": 0, "ms": 10,
            "outChars": 120, "truncatedChars": 0, "rawBytes": 400,
            "agent": "mystery-agent", "v": version
        }),
        json!({
            "ts": ts + 7, "cmd": "run", "cwdHash": app_hash, "exit": 0, "ms": 10,
            "outChars": 50, "truncatedChars": 0, "rawBytes": 5000, "outBytes": 50,
            "agent": "codex", "v": "0.4.24"
        }),
        // Direct-only project (0 batches, 1 direct later-page read)
        mcp_entry(
            &direct_hash,
            "mcp.read",
            ts + 10,
            2,
            direct_only_text.chars().count(),
            version,
        ),
    ];
    fs::write(
        state.join("stats.jsonl"),
        rows.iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n",
    )
    .unwrap();

    let mcp_item = |turn: &str, at: u64, id: &str, tool: &str, page: u64, text: &str| {
        json!({
            "type": "event_msg",
            "payload": {
                "type": "item_completed",
                "turn_id": turn,
                "completed_at_ms": at * 1000,
                "item": {
                    "id": id,
                    "type": "McpToolCall",
                    "tool": tool,
                    "arguments": {"page": page, "secret": "never-leak-this-secret"},
                    "result": {"content": [{"text": text}]}
                }
            }
        })
    };

    let app_log_lines = vec![
        json!({"type": "session_meta", "payload": {"cwd": app_cwd}}),
        // Wrapped batch (Full)
        json!({"type": "response_item", "payload": {"type": "custom_tool_call", "call_id": "outer-batch"}}),
        mcp_item(
            "turn-app-0001",
            ts,
            "call-batch-1",
            "bykit_batch",
            1,
            batch_text,
        ),
        json!({"type": "response_item", "payload": {"type": "custom_tool_call_output", "call_id": "outer-batch", "output": [{"type": "input_text", "text": batch_text}]}}),
        // Parallel direct read + find with identical (ts, chars, page)
        json!({"type": "response_item", "payload": {"type": "function_call", "name": "mcp__bykit__bykit_read", "call_id": "call-read-1", "arguments": "{}"}}),
        json!({"type": "response_item", "payload": {"type": "function_call", "name": "mcp__bykit__bykit_find", "call_id": "call-find-1", "arguments": "{}"}}),
        mcp_item(
            "turn-app-0001",
            ts,
            "call-read-1",
            "bykit_read",
            1,
            read_text,
        ),
        mcp_item(
            "turn-app-0001",
            ts,
            "call-find-1",
            "bykit_find",
            1,
            find_text,
        ),
        json!({"type": "response_item", "payload": {"type": "function_call_output", "call_id": "call-find-1", "output": [{"type": "input_text", "text": find_text}]}}),
        json!({"type": "response_item", "payload": {"type": "function_call_output", "call_id": "call-read-1", "output": read_text}}),
        // Direct json later page (Partial)
        json!({"type": "response_item", "payload": {"type": "function_call", "name": "mcp__bykit__bykit_json", "call_id": "call-json-p2", "arguments": "{\"page\":2}"}}),
        mcp_item(
            "turn-app-0001",
            ts + 1,
            "call-json-p2",
            "bykit_json",
            2,
            &json_text,
        ),
        json!({"type": "response_item", "payload": {"type": "function_call_output", "call_id": "call-json-p2", "output": [{"text": partial_middle}]}}),
        // Direct log inside custom_tool_call wrapper with unrelated output (Unverified)
        json!({"type": "response_item", "payload": {"type": "custom_tool_call", "call_id": "outer-log"}}),
        mcp_item(
            "turn-app-0001",
            ts + 2,
            "call-log-1",
            "bykit_log",
            1,
            log_text,
        ),
        json!({"type": "response_item", "payload": {"type": "custom_tool_call_output", "call_id": "outer-log", "output": "ok"}}),
        // Ambiguous symbol (1 Codex event vs 2 stats entries)
        mcp_item(
            "turn-app-0001",
            ts + 3,
            "call-sym-1",
            "bykit_symbol",
            1,
            symbol_text,
        ),
        // Ambiguous sql across versions (1 Codex event vs current + old stats)
        mcp_item(
            "turn-app-0001",
            ts + 4,
            "call-sql-1",
            "bykit_sql",
            1,
            sql_text,
        ),
        // Ambiguous diff on Codex side (2 distinct Codex call IDs vs 1 stats entry)
        mcp_item(
            "turn-app-0001",
            ts + 5,
            "call-diff-a",
            "bykit_diff",
            1,
            diff_text,
        ),
        mcp_item(
            "turn-app-0001",
            ts + 5,
            "call-diff-b",
            "bykit_diff",
            1,
            diff_text,
        ),
        // Non-read-only browser tool (must be ignored)
        mcp_item(
            "turn-app-0001",
            ts + 6,
            "call-page-1",
            "bykit_page",
            1,
            page_text,
        ),
    ];
    fs::write(
        sessions.join("app.jsonl"),
        app_log_lines
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n",
    )
    .unwrap();

    // Forked/archived copy repeating the exact same batch call ID -> must not double count
    let archived_copy = [
        json!({"type": "session_meta", "payload": {"cwd": app_cwd}}),
        mcp_item(
            "turn-app-0001",
            ts,
            "call-batch-1",
            "bykit_batch",
            1,
            batch_text,
        ),
    ];
    fs::write(
        archived.join("app-copy.jsonl"),
        archived_copy
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n",
    )
    .unwrap();

    // Direct-only project session
    let direct_log = [
        json!({"type": "session_meta", "payload": {"cwd": direct_cwd}}),
        json!({"type": "response_item", "payload": {"type": "function_call", "name": "mcp__bykit__bykit_read", "call_id": "call-dir-1", "arguments": "{\"page\":2}"}}),
        mcp_item(
            "turn-dir-0002",
            ts + 10,
            "call-dir-1",
            "bykit_read",
            2,
            direct_only_text,
        ),
        json!({"type": "response_item", "payload": {"type": "function_call_output", "call_id": "call-dir-1", "output": direct_only_text}}),
    ];
    fs::write(
        sessions.join("direct.jsonl"),
        direct_log
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n",
    )
    .unwrap();

    fs::write(state.join("session-audit.sha256"), "b".repeat(64)).unwrap();

    let server = Dashboard::start(root.path(), &[]);
    let host = server.host();
    let req = format!(
        "GET /api/audit HTTP/1.1\r\nHost: {host}\r\nX-Bykit-Token: {}\r\n\r\n",
        server.token
    );
    let resp = server.request(req.as_bytes());
    let (headers, body) = split_http(&resp);
    assert!(headers.starts_with("HTTP/1.1 200 OK\r\n"));
    assert_security_headers(headers);
    // Privacy: no full paths, secrets, or tool contents leak
    for forbidden in [
        "private-parent",
        "never-leak-this-secret",
        batch_text,
        read_text,
        find_text,
        &partial_middle,
        log_text,
        direct_only_text,
    ] {
        assert!(!body.contains(forbidden), "leaked {forbidden:?} in audit");
    }
    let report: Value = serde_json::from_str(body).unwrap();

    // Repeated /api/audit calls are idempotent (no double count)
    let resp2 = server.request(req.as_bytes());
    let (_, body2) = split_http(&resp2);
    let report2: Value = serde_json::from_str(body2).unwrap();
    assert_eq!(report2["projects"], report["projects"]);
    assert_eq!(report2["turns"], report["turns"]);

    // CLI and HTTP /api/audit agree
    let cli = cargo_bin_cmd!("bykit")
        .env("LOCALAPPDATA", root.path())
        .env("XDG_STATE_HOME", root.path())
        .env("CODEX_HOME", root.path().join(".codex"))
        .args(["stats", "--audit", "--json"])
        .assert()
        .success();
    let cli_report: Value = serde_json::from_slice(&cli.get_output().stdout).unwrap();
    assert_eq!(cli_report["projects"], report["projects"]);
    assert_eq!(cli_report["turns"], report["turns"]);

    // Verify Bycoda backward-compatibility invariants across every project row
    let projects = report["projects"].as_array().unwrap();
    assert_eq!(projects.len(), 2);
    for project in projects {
        let t = &project["totals"];
        let batches = t["batches"].as_u64().unwrap();
        let matched = t["matched"].as_u64().unwrap();
        let full = t["transcriptFull"].as_u64().unwrap();
        let partial = t["transcriptPartial"].as_u64().unwrap();
        assert!(matched <= batches, "matched > batches breaks Bycoda: {t}");
        assert!(
            full + partial <= matched,
            "coverage > matched breaks Bycoda: {t}"
        );
        assert_eq!(
            t["mcp"]["calls"].as_u64().unwrap(),
            batches + t["direct"]["calls"].as_u64().unwrap()
        );
        assert_eq!(
            t["mcp"]["matched"].as_u64().unwrap(),
            matched + t["direct"]["matched"].as_u64().unwrap()
        );
        assert_eq!(
            t["mcp"]["transcriptFull"].as_u64().unwrap(),
            full + t["direct"]["transcriptFull"].as_u64().unwrap()
        );
        assert_eq!(
            t["mcp"]["transcriptPartial"].as_u64().unwrap(),
            partial + t["direct"]["transcriptPartial"].as_u64().unwrap()
        );
    }

    let app = projects.iter().find(|p| p["folder"] == "app").unwrap();
    let t = &app["totals"];
    // Legacy batch-only counters
    assert_eq!(t["batches"], 1);
    assert_eq!(t["laterPages"], 0);
    assert_eq!(t["matched"], 1);
    assert_eq!(t["transcriptFull"], 1);
    assert_eq!(t["transcriptPartial"], 0);
    // Additive total MCP counters
    assert_eq!(t["mcp"]["calls"], 9);
    assert_eq!(t["mcp"]["laterPages"], 1);
    assert_eq!(t["mcp"]["matched"], 5);
    assert_eq!(t["mcp"]["transcriptFull"], 3);
    assert_eq!(t["mcp"]["transcriptPartial"], 1);
    // Additive direct counters
    assert_eq!(t["direct"]["calls"], 8);
    assert_eq!(t["direct"]["laterPages"], 1);
    assert_eq!(t["direct"]["matched"], 4);
    assert_eq!(t["direct"]["transcriptFull"], 2);
    assert_eq!(t["direct"]["transcriptPartial"], 1);
    // Per-tool breakdown covers all 8 read-only MCP tools and excludes bykit_page
    let tools = t["tools"].as_object().unwrap();
    assert_eq!(tools.len(), 8);
    assert!(!tools.contains_key("bykit_page"));
    assert_eq!(tools["bykit_batch"]["matched"], 1);
    assert_eq!(tools["bykit_batch"]["transcriptFull"], 1);
    assert_eq!(tools["bykit_read"]["matched"], 1);
    assert_eq!(tools["bykit_read"]["transcriptFull"], 1);
    assert_eq!(tools["bykit_find"]["matched"], 1);
    assert_eq!(tools["bykit_find"]["transcriptFull"], 1);
    assert_eq!(tools["bykit_json"]["laterPages"], 1);
    assert_eq!(tools["bykit_json"]["matched"], 1);
    assert_eq!(tools["bykit_json"]["transcriptPartial"], 1);
    assert_eq!(tools["bykit_log"]["matched"], 1);
    assert_eq!(tools["bykit_log"]["transcriptFull"], 0);
    assert_eq!(tools["bykit_log"]["transcriptPartial"], 0);
    assert_eq!(tools["bykit_symbol"]["calls"], 2);
    assert_eq!(tools["bykit_symbol"]["matched"], 0);
    assert_eq!(tools["bykit_sql"]["calls"], 1);
    assert_eq!(tools["bykit_sql"]["matched"], 0);
    assert_eq!(tools["bykit_diff"]["calls"], 1);
    assert_eq!(tools["bykit_diff"]["matched"], 0);
    // Run constraints
    assert_eq!(t["runs"], 2);
    assert_eq!(t["measured"], 1);
    assert_eq!(t["raw"], 1000);
    assert_eq!(t["printed"], 250);
    assert_eq!(t["agents"]["codex"], 1);
    assert_eq!(t["agents"]["unknown"], 1);

    // Direct-only project
    let dir_only = projects
        .iter()
        .find(|p| p["folder"] == "direct-only")
        .unwrap();
    let dt = &dir_only["totals"];
    assert_eq!(dt["batches"], 0);
    assert_eq!(dt["matched"], 0);
    assert_eq!(dt["transcriptFull"], 0);
    assert_eq!(dt["transcriptPartial"], 0);
    assert_eq!(dt["direct"]["calls"], 1);
    assert_eq!(dt["direct"]["laterPages"], 1);
    assert_eq!(dt["direct"]["matched"], 1);
    assert_eq!(dt["direct"]["transcriptFull"], 1);
    assert_eq!(dt["mcp"]["calls"], 1);
    assert_eq!(dt["mcp"]["matched"], 1);
    assert_eq!(dt["tools"]["bykit_read"]["matched"], 1);

    // Turns preserve legacy batch-only count/later and add total/direct/per-tool counts
    let turns = report["turns"].as_array().unwrap();
    assert_eq!(turns.len(), 2);
    let app_turn = turns.iter().find(|x| x["folder"] == "app").unwrap();
    assert_eq!(app_turn["count"], 1);
    assert_eq!(app_turn["later"], 0);
    assert_eq!(app_turn["mcpCount"], 5);
    assert_eq!(app_turn["mcpLater"], 1);
    assert_eq!(app_turn["directCount"], 4);
    assert_eq!(app_turn["directLater"], 1);
    assert_eq!(app_turn["tools"]["bykit_batch"], 1);
    assert_eq!(app_turn["tools"]["bykit_read"], 1);
    assert_eq!(app_turn["tools"]["bykit_find"], 1);
    assert_eq!(app_turn["tools"]["bykit_json"], 1);
    assert_eq!(app_turn["tools"]["bykit_log"], 1);

    let dir_turn = turns.iter().find(|x| x["folder"] == "direct-only").unwrap();
    assert_eq!(dir_turn["count"], 0);
    assert_eq!(dir_turn["later"], 0);
    assert_eq!(dir_turn["mcpCount"], 1);
    assert_eq!(dir_turn["mcpLater"], 1);
    assert_eq!(dir_turn["directCount"], 1);
    assert_eq!(dir_turn["directLater"], 1);
    assert_eq!(dir_turn["tools"]["bykit_read"], 1);
}

#[test]
fn cli_flag_validation_rejects_invalid_combinations() {
    let dir = tempdir().unwrap();
    let run = |args: &[&str]| {
        cargo_bin_cmd!("bykit")
            .current_dir(dir.path())
            .env("BYKIT_STATS", "off")
            .env("LOCALAPPDATA", dir.path())
            .env("XDG_STATE_HOME", dir.path())
            .args(args)
            .output()
            .unwrap()
    };

    for args in [
        &["stats", "--port", "0"][..],
        &["stats", "--no-open"],
        &["stats", "--for", "3"],
        &["stats", "--ui", "--json", "--no-open", "--for", "3"],
        &["stats", "--ui", "--page", "1", "--no-open", "--for", "3"],
        &[
            "stats",
            "--ui",
            "--since",
            "bogus",
            "--no-open",
            "--for",
            "3",
        ],
    ] {
        let out = run(args);
        assert_eq!(
            out.status.code(),
            Some(2),
            "expected exit 2 for {args:?}, got {out:?}"
        );
    }
}

#[test]
fn rejects_bad_host_wrong_port_missing_or_wrong_token_and_post() {
    let dir = tempdir().unwrap();
    let server = Dashboard::start(dir.path(), &[]);
    let port = server.address.port();
    let wrong_port = if port == u16::MAX { port - 1 } else { port + 1 };

    // Bad Host
    let resp =
        server.request(format!("GET / HTTP/1.1\r\nHost: evil.com:{port}\r\n\r\n").as_bytes());
    assert!(resp.starts_with("HTTP/1.1 403 Forbidden\r\n"), "{resp}");
    assert_security_headers(split_http(&resp).0);

    // Wrong port in Host
    let resp = server
        .request(format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{wrong_port}\r\n\r\n").as_bytes());
    assert!(resp.starts_with("HTTP/1.1 403 Forbidden\r\n"), "{resp}");

    // Missing port in Host
    let resp = server.request(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n");
    assert!(resp.starts_with("HTTP/1.1 403 Forbidden\r\n"), "{resp}");

    // Missing X-Bykit-Token on /api/stats
    let resp = server
        .request(format!("GET /api/stats HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").as_bytes());
    assert!(resp.starts_with("HTTP/1.1 403 Forbidden\r\n"), "{resp}");
    assert_security_headers(split_http(&resp).0);

    // Wrong X-Bykit-Token on /api/stats
    let resp = server.request(
        format!(
            "GET /api/stats HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Bykit-Token: 00000000000000000000000000000000\r\n\r\n"
        )
        .as_bytes(),
    );
    assert!(resp.starts_with("HTTP/1.1 403 Forbidden\r\n"), "{resp}");

    // POST rejected with 405
    let resp = server.request(
        format!(
            "POST /api/stats HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Bykit-Token: {}\r\nContent-Length: 2\r\n\r\n{{}}",
            server.token
        )
        .as_bytes(),
    );
    assert!(
        resp.starts_with("HTTP/1.1 405 Method Not Allowed\r\n"),
        "{resp}"
    );
    assert_security_headers(split_http(&resp).0);
}

#[test]
fn serves_static_assets_and_seeded_api_stats_with_security_headers() {
    let dir = tempdir().unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let today = now.saturating_sub(60);
    let three_days_ago = now.saturating_sub(3 * 86_400);

    let stats_dir = dir.path().join("bykit");
    fs::create_dir_all(&stats_dir).unwrap();
    let lines = [
        json!({
            "ts": today,
            "cmd": "find",
            "cwdHash": "0123456789abcdef",
            "exit": 0,
            "outChars": 1200,
            "truncatedChars": 8800,
            "ms": 40,
            "page": 1,
            "v": "0.4.8"
        }),
        json!({
            "ts": today,
            "cmd": "edit",
            "cwdHash": "0123456789abcdef",
            "exit": 1,
            "outChars": 120,
            "truncatedChars": 0,
            "ms": 10,
            "page": 1,
            "reason": "not_found",
            "v": "0.4.8"
        }),
        json!({
            "ts": today,
            "cmd": "run",
            "cwdHash": "0123456789abcdef",
            "exit": 0,
            "outChars": 450,
            "truncatedChars": 0,
            "ms": 200,
            "page": null,
            "rawBytes": 12000,
            "summaryKind": "cargo_test",
            "v": "0.4.8"
        }),
        json!({
            "ts": three_days_ago,
            "cmd": "mcp.batch",
            "agent": "codex",
            "batch": {"ok": 2, "noMatches": 1, "errors": 1, "partial": 1},
            "cwdHash": "0123456789abcdef",
            "exit": 0,
            "outChars": 3000,
            "truncatedChars": 5000,
            "ms": 20,
            "page": 2,
            "v": "0.4.8"
        }),
    ];
    let seeded = lines
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    fs::write(stats_dir.join("stats.jsonl"), seeded).unwrap();

    let server = Dashboard::start(dir.path(), &[]);
    let host = server.host();

    // GET /, /app.js, /app.css
    for (path, content_type, needle) in [
        (
            "/",
            "text/html; charset=utf-8",
            "<script src=\"/app.js\"></script>",
        ),
        ("/app.js", "text/javascript; charset=utf-8", "X-Bykit-Token"),
        (
            "/app.css",
            "text/css; charset=utf-8",
            "prefers-color-scheme",
        ),
    ] {
        let resp =
            server.request(format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes());
        let (headers, body) = split_http(&resp);
        assert!(
            headers.starts_with("HTTP/1.1 200 OK\r\n"),
            "{path}: {headers}"
        );
        assert!(
            headers.contains(&format!("Content-Type: {content_type}")),
            "{path}: {headers}"
        );
        assert_security_headers(headers);
        assert!(body.contains(needle), "{path} missing {needle:?}");
    }

    // HEAD / returns headers and empty body
    let head_resp = server.request(format!("HEAD / HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes());
    let (head_headers, head_body) = split_http(&head_resp);
    assert!(head_headers.starts_with("HTTP/1.1 200 OK\r\n"));
    assert_security_headers(head_headers);
    assert!(head_body.is_empty());

    // GET /api/stats with valid token and localhost:<port> Host
    let api_resp = server.request(
        format!(
            "GET /api/stats HTTP/1.1\r\nHost: localhost:{}\r\nX-Bykit-Token: {}\r\n\r\n",
            server.address.port(),
            server.token
        )
        .as_bytes(),
    );
    let (api_headers, api_body) = split_http(&api_resp);
    assert!(
        api_headers.starts_with("HTTP/1.1 200 OK\r\n"),
        "{api_headers}"
    );
    assert!(api_headers.contains("Content-Type: application/json; charset=utf-8"));
    assert_security_headers(api_headers);

    let report: Value = serde_json::from_str(api_body).unwrap();
    assert_eq!(report["totals"]["calls"], 4);
    let codex = &report["agents"]["codex"];
    assert_eq!(codex["mcpCalls"], 1);
    assert_eq!(codex["batch"]["ok"], 2);
    assert_eq!(codex["batch"]["noMatches"], 1);
    assert_eq!(codex["batch"]["errors"], 1);
    assert_eq!(codex["batch"]["partial"], 1);
    assert_eq!(report["totals"]["failures"], 1);
    assert_eq!(report["totals"]["outChars"], 1200 + 120 + 450 + 3000);
    assert_eq!(report["totals"]["truncatedChars"], 8800 + 5000);
    assert_eq!(report["totals"]["totalMs"], 40 + 10 + 200 + 20);
    // sorted latencies: [10, 20, 40, 200] -> median = (20 + 40) / 2 = 30
    assert_eq!(report["totals"]["medianMs"], 30);
    assert_eq!(report["totals"]["runOutput"]["count"], 1);
    assert_eq!(report["totals"]["runOutput"]["rawBytes"], 12000);
    assert_eq!(report["totals"]["runOutput"]["outChars"], 450);
    assert_eq!(report["totals"]["runOutput"]["kinds"]["cargo_test"], 1);

    let commands = report["commands"].as_array().unwrap();
    assert_eq!(commands.len(), 4);
    let find_cmd = commands.iter().find(|c| c["cmd"] == "find").unwrap();
    assert_eq!(find_cmd["truncatedChars"], 8800);
    assert_eq!(find_cmd["outChars"], 1200);

    let daily = report["daily"].as_array().unwrap();
    assert_eq!(daily.len(), 2);
    let total_daily_raw: u64 = daily.iter().map(|d| d["rawBytes"].as_u64().unwrap()).sum();
    assert_eq!(total_daily_raw, 12000);

    let reasons = report["reasons"].as_array().unwrap();
    assert_eq!(reasons.len(), 1);
    assert_eq!(reasons[0]["reason"], "not_found");
    assert_eq!(reasons[0]["count"], 1);

    // Filter with ?since=24h excludes the 3-day-old entry
    let filtered_resp = server.request(
        format!(
            "GET /api/stats?since=24h HTTP/1.1\r\nHost: {host}\r\nX-Bykit-Token: {}\r\n\r\n",
            server.token
        )
        .as_bytes(),
    );
    let (_, filtered_body) = split_http(&filtered_resp);
    let filtered: Value = serde_json::from_str(filtered_body).unwrap();
    assert_eq!(filtered["totals"]["calls"], 3);
    assert!(filtered["agents"].get("codex").is_none());
    assert_eq!(filtered["totals"]["truncatedChars"], 8800);
    assert_eq!(filtered["daily"].as_array().unwrap().len(), 1);

    // Invalid since parameter returns 400
    let bad_since = server.request(
        format!(
            "GET /api/stats?since=invalid! HTTP/1.1\r\nHost: {host}\r\nX-Bykit-Token: {}\r\n\r\n",
            server.token
        )
        .as_bytes(),
    );
    assert!(
        bad_since.starts_with("HTTP/1.1 400 Bad Request\r\n"),
        "{bad_since}"
    );
}
