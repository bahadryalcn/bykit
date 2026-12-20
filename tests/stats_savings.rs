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

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn bykit_in(state_dir: &Path) -> assert_cmd::Command {
    let mut cmd = cargo_bin_cmd!("bykit");
    cmd.current_dir(state_dir)
        .env("BYKIT_STATS", "off")
        .env("LOCALAPPDATA", state_dir)
        .env("XDG_STATE_HOME", state_dir)
        .env("APPDATA", state_dir)
        .env("XDG_CONFIG_HOME", state_dir)
        .env("HOME", state_dir);
    cmd
}

/// Supports both standard `bykit --json` envelope (`{"output":"..."}`) and raw JSON output.
fn parse_json_payload(stdout: &[u8]) -> Value {
    let v: Value = serde_json::from_slice(stdout).expect("stdout should be valid JSON");
    if let Some(inner) = v.get("output").and_then(Value::as_str) {
        serde_json::from_str(inner).expect("envelope output should contain valid JSON")
    } else {
        v
    }
}

fn write_seed_log(state_dir: &Path) {
    let ts = now_secs();
    let old_ts = ts.saturating_sub(10 * 86_400);
    let stats_dir = state_dir.join("bykit");
    fs::create_dir_all(&stats_dir).unwrap();

    let rows = [
        // 1. Measured run via rawBytes + outBytes (codex) -> raw=12_000, emitted=2_000, saved=10_000
        json!({
            "ts": ts.saturating_sub(120),
            "cmd": "run",
            "cwdHash": "0123456789abcdef",
            "exit": 0,
            "outChars": 1_900,
            "truncatedChars": 0,
            "ms": 120,
            "rawBytes": 12_000,
            "outBytes": 2_000,
            "summaryKind": "cargo_test",
            "agent": "codex",
            "v": env!("CARGO_PKG_VERSION")
        }),
        // 2. Measured via paired bytes (claude) -> raw=1_000+5_000=6_000, emitted=1_000, saved=5_000
        json!({
            "ts": ts.saturating_sub(90),
            "cmd": "find",
            "cwdHash": "0123456789abcdef",
            "exit": 0,
            "outChars": 1_000,
            "truncatedChars": 5_000,"rawBytes":6000,"outBytes":1000,
            "ms": 40,
            "page": 1,
            "agent": "claude",
            "v": env!("CARGO_PKG_VERSION")
        }),
        // 3. Measured via paired bytes (antigravity) -> raw=4_000, emitted=outChars=500, saved=3_500
        json!({
            "ts": ts.saturating_sub(60),
            "cmd": "run",
            "cwdHash": "0123456789abcdef",
            "exit": 1,
            "outChars": 500,
            "truncatedChars": 0,
            "ms": 80,
            "rawBytes": 4_000,"outBytes":500,
            "agent": "antigravity",
            "v": env!("CARGO_PKG_VERSION")
        }),
        // 4. Unmeasured call (codex) -> counts toward totalCalls/medianMs/errorRatePct, zero savings
        json!({
            "ts": ts.saturating_sub(30),
            "cmd": "read",
            "cwdHash": "0123456789abcdef",
            "exit": 0,
            "outChars": 600,"rawBytes": 1200,
            "truncatedChars": 0,
            "ms": 20,
            "agent": "codex",
            "v": env!("CARGO_PKG_VERSION")
        }),
        // 5. Unmeasured failure without agent -> mapped to "unknown"
        json!({
            "ts": ts.saturating_sub(15),
            "cmd": "edit",
            "cwdHash": "0123456789abcdef",
            "exit": 2,
            "outChars": 90,
            "truncatedChars": 150,
            "ms": 10,
            "reason": "not_found",
            "v": env!("CARGO_PKG_VERSION")
        }),
        // 6. Older than 7d (opencode, mcp.batch) -> excluded by --since 7d, included when unfiltered
        json!({
            "ts": old_ts,
            "cmd": "mcp.batch",
            "cwdHash": "0123456789abcdef",
            "exit": 0,
            "outChars": 2_000,
            "truncatedChars": 18_000,"rawBytes":20000,"outBytes":2000,
            "ms": 50,
            "agent": "opencode",
            "v": env!("CARGO_PKG_VERSION")
        }),
    ];

    let body = rows
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    fs::write(stats_dir.join("stats.jsonl"), body).unwrap();
}

#[test]
fn stats_savings_cli_reports_honest_text_and_json_with_since_filtering() {
    let dir = tempdir().unwrap();
    write_seed_log(dir.path());

    // All-time JSON report
    let all_json_out = bykit_in(dir.path())
        .args(["stats", "--savings", "--json"])
        .assert()
        .success();
    let all = parse_json_payload(&all_json_out.get_output().stdout);
    assert_eq!(all["totalCalls"], 6);
    assert_eq!(all["measuredCalls"], 4);
    assert_eq!(all["rawBytes"], 12_000 + 6_000 + 4_000 + 20_000);
    assert_eq!(all["emittedBytes"], 2_000 + 1_000 + 500 + 2_000);
    assert_eq!(all["savedBytes"], 10_000 + 5_000 + 3_500 + 18_000);
    assert_eq!(all["estTokensSaved"], 36_500 / 4);
    // opencode has 18_000 saved, codex 10_000, claude 5_000, antigravity 3_500, unknown 0
    let agents = all["byAgent"].as_array().unwrap();
    assert_eq!(agents.len(), 5);
    assert_eq!(agents[0]["agent"], "opencode");
    assert_eq!(agents[1]["agent"], "codex");
    assert_eq!(agents[1]["calls"], 2);
    assert_eq!(agents[1]["measuredCalls"], 1);
    assert_eq!(agents[2]["agent"], "claude");
    assert_eq!(agents[3]["agent"], "antigravity");
    assert_eq!(agents[4]["agent"], "unknown");
    assert_eq!(agents[4]["measuredCalls"], 0);
    assert_eq!(agents[4]["savedBytes"], 0);

    // Filtered with --since 7d excludes the 10-day-old opencode entry
    let recent_json_out = bykit_in(dir.path())
        .args(["stats", "--savings", "--since", "7d", "--json"])
        .assert()
        .success();
    let recent = parse_json_payload(&recent_json_out.get_output().stdout);
    assert_eq!(recent["since"], "7d");
    assert_eq!(recent["totalCalls"], 5);
    assert_eq!(recent["measuredCalls"], 3);
    assert_eq!(recent["rawBytes"], 22_000);
    assert_eq!(recent["emittedBytes"], 3_500);
    assert_eq!(recent["savedBytes"], 18_500);
    assert_eq!(recent["estTokensSaved"], 4_625);
    // Latencies: [10, 20, 40, 80, 120] -> median = 40
    assert_eq!(recent["medianMs"], 40);
    // 2 errors out of 5 -> 40.0%
    assert!((recent["errorRatePct"].as_f64().unwrap() - 40.0).abs() < 1e-9);
    let recent_agents = recent["byAgent"].as_array().unwrap();
    assert_eq!(recent_agents.len(), 4);
    assert_eq!(recent_agents[0]["agent"], "codex");
    assert_eq!(recent_agents[0]["savedBytes"], 10_000);
    assert_eq!(recent["byCmd"][0]["cmd"], "run");
    assert_eq!(recent["byCmd"][0]["savedBytes"], 13_500);

    // Plain-text report labels estimated tokens (~bytes/4) and shows agent/command sections
    let text_out = bykit_in(dir.path())
        .args(["stats", "--savings", "--since", "7d"])
        .assert()
        .success();
    let text = String::from_utf8(text_out.get_output().stdout.clone()).unwrap();
    assert!(text.contains("Bykit savings (last 7d)"), "{text}");
    assert!(text.contains("~bytes/4"), "{text}");
    assert!(text.contains("By agent:"), "{text}");
    assert!(text.contains("Top commands:"), "{text}");
    assert!(text.contains("codex"), "{text}");
    assert!(text.contains("unmeasured"), "{text}");
}

#[test]
fn stats_savings_handles_empty_log_and_invalid_since() {
    let dir = tempdir().unwrap();

    let text_out = bykit_in(dir.path())
        .args(["stats", "--savings"])
        .assert()
        .success();
    let text = String::from_utf8(text_out.get_output().stdout.clone()).unwrap();
    assert!(text.contains("No recorded invocations"), "{text}");

    let json_out = bykit_in(dir.path())
        .args(["stats", "--savings", "--json"])
        .assert()
        .success();
    let report = parse_json_payload(&json_out.get_output().stdout);
    assert_eq!(report["totalCalls"], 0);
    assert_eq!(report["measuredCalls"], 0);
    assert_eq!(report["savedBytes"], 0);
    assert_eq!(report["byAgent"].as_array().unwrap().len(), 0);
    assert_eq!(report["byCmd"].as_array().unwrap().len(), 0);

    bykit_in(dir.path())
        .args(["stats", "--savings", "--since", "bogus"])
        .assert()
        .code(2);
}

struct Dashboard {
    child: Child,
    address: SocketAddr,
    token: String,
}

impl Dashboard {
    fn start(state_dir: &Path) -> Self {
        let mut child = Command::new(assert_cmd::cargo::cargo_bin!("bykit"))
            .current_dir(state_dir)
            .env("BYKIT_STATS", "off")
            .env("LOCALAPPDATA", state_dir)
            .env("XDG_STATE_HOME", state_dir)
            .env("APPDATA", state_dir)
            .env("XDG_CONFIG_HOME", state_dir)
            .env("HOME", state_dir)
            .args(["stats", "--ui", "--no-open", "--for", "5"])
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
        let rest = first_line.trim().strip_prefix("http://").unwrap();
        let (host_port, frag) = rest.split_once("/#t=").unwrap();
        Self {
            child,
            address: host_port.parse().unwrap(),
            token: frag.to_owned(),
        }
    }

    fn get(&self, path: &str, with_token: bool) -> (String, String) {
        let mut stream = TcpStream::connect_timeout(&self.address, TIMEOUT).unwrap();
        stream.set_read_timeout(Some(TIMEOUT)).unwrap();
        stream.set_write_timeout(Some(TIMEOUT)).unwrap();
        let token_hdr = if with_token {
            format!("X-Bykit-Token: {}\r\n", self.token)
        } else {
            String::new()
        };
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{token_hdr}\r\n",
            self.address.port()
        );
        stream.write_all(req.as_bytes()).unwrap();
        let _ = stream.shutdown(Shutdown::Write);
        let mut raw = String::new();
        stream.read_to_string(&mut raw).unwrap();
        let (h, b) = raw.split_once("\r\n\r\n").unwrap();
        (h.to_owned(), b.to_owned())
    }
}

impl Drop for Dashboard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn dashboard_api_and_assets_include_savings_payload() {
    let dir = tempdir().unwrap();
    write_seed_log(dir.path());

    let server = Dashboard::start(dir.path());

    let (html_headers, html_body) = server.get("/", false);
    assert!(html_headers.starts_with("HTTP/1.1 200 OK\r\n"));
    assert!(html_body.contains("id=\"savings-panel\""));
    assert!(html_body.contains("Estimated Savings"));

    let (js_headers, js_body) = server.get("/app.js", false);
    assert!(js_headers.starts_with("HTTP/1.1 200 OK\r\n"));
    assert!(js_body.contains("renderSavings"));

    let (api_headers, api_body) = server.get("/api/stats", true);
    assert!(api_headers.starts_with("HTTP/1.1 200 OK\r\n"));
    let report: Value = serde_json::from_str(&api_body).unwrap();
    // Existing keys stay intact
    assert_eq!(report["totals"]["calls"], 6);
    assert!(report.get("commands").is_some());
    assert!(report.get("daily").is_some());
    // New savings payload
    let savings = &report["savings"];
    assert_eq!(savings["totalCalls"], 6);
    assert_eq!(savings["measuredCalls"], 4);
    assert_eq!(savings["savedBytes"], 36_500);
    assert_eq!(savings["estTokensSaved"], 36_500 / 4);
    assert_eq!(savings["byAgent"][0]["agent"], "opencode");

    // Filtered ?since=24h updates savings payload too
    let (_, filtered_body) = server.get("/api/stats?since=24h", true);
    let filtered: Value = serde_json::from_str(&filtered_body).unwrap();
    assert_eq!(filtered["savings"]["since"], "24h");
    assert_eq!(filtered["savings"]["totalCalls"], 5);
    assert_eq!(filtered["savings"]["measuredCalls"], 3);
    assert_eq!(filtered["savings"]["savedBytes"], 18_500);
    assert_eq!(filtered["savings"]["byAgent"][0]["agent"], "codex");
}

#[test]
fn reports_net_growth_and_excludes_incomplete_byte_pairs() {
    let dir = tempdir().unwrap();
    let state = dir.path().join("bykit");
    fs::create_dir_all(&state).unwrap();
    let rows = [
        (Some(10), Some(30), 0),
        (Some(800), None, 0),
        (None, None, 900),
    ];
    let log=rows.map(|(raw,out,cut)|json!({"ts":now_secs()-1,"cmd":"run","exit":0,"cwdHash":"a","outChars":7,"truncatedChars":cut,"rawBytes":raw,"outBytes":out,"ms":1}).to_string()).join("\n");
    fs::write(state.join("stats.jsonl"), log + "\n").unwrap();
    let output = bykit_in(dir.path())
        .args(["stats", "--savings", "--json"])
        .assert()
        .success();
    let report = parse_json_payload(&output.get_output().stdout);
    assert_eq!(report["totalCalls"], 3);
    assert_eq!(report["measuredCalls"], 1);
    assert_eq!(report["savedBytes"], -20);
    assert_eq!(report["estTokensSaved"], -5);
    assert_eq!(report["reductionPct"], -200.0);
    let output = bykit_in(dir.path())
        .args(["stats", "--savings"])
        .assert()
        .success();
    assert!(String::from_utf8_lossy(&output.get_output().stdout).contains("-20 B"));
}

#[test]
fn large_savings_json_is_a_complete_document() {
    let dir = tempdir().unwrap();
    let state = dir.path().join("bykit");
    fs::create_dir_all(&state).unwrap();
    let log=(0..80).map(|i|json!({"ts":now_secs()-1,"cmd":format!("command{i}"),"exit":0,"cwdHash":"a","outChars":7,"truncatedChars":0,"rawBytes":12,"outBytes":7,"ms":1}).to_string()).collect::<Vec<_>>().join("\n");
    fs::write(state.join("stats.jsonl"), log + "\n").unwrap();
    let output = bykit_in(dir.path())
        .args(["stats", "--savings", "--json"])
        .assert()
        .success();
    let report = parse_json_payload(&output.get_output().stdout);
    assert_eq!(report["byCmd"].as_array().unwrap().len(), 80);
    assert_eq!(report["savedBytes"], 400);
}
