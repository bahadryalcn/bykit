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
        assert_eq!(report["projects"][0]["totals"]["matched"], 2);
    }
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
