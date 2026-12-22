use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::{json, Value};
use std::{fs, io::Write, process::Output, time::Duration};
use tempfile::{tempdir, TempDir};

const PRIVATE_OUTPUT: &str = "sensitive-output-☃";
const CHILD_MODE: &str = "BYKIT_RUN_STATS_CHILD";
const FIXTURE_ARGS: [&str; 3] = ["--exact", "run_stats_fixture", "--nocapture"];

#[test]
fn run_stats_fixture() {
    let Ok(mode) = std::env::var(CHILD_MODE) else {
        return;
    };
    let code = {
        let mut out = std::io::stdout().lock();
        let mut err = std::io::stderr().lock();
        let code = match mode.as_str() {
            "plain" => {
                writeln!(out, "{PRIVATE_OUTPUT}").unwrap();
                0
            }
            "generic" => {
                writeln!(err, "TypeError: {PRIVATE_OUTPUT}").unwrap();
                for _ in 0..10 {
                    writeln!(out, "progress").unwrap();
                }
                7
            }
            "pytest" => {
                // Move the libtest banner outside the tail that pytest must account for.
                for _ in 0..8 {
                    writeln!(out, "......").unwrap();
                }
                writeln!(out, "=== short test summary info ===").unwrap();
                writeln!(
                    out,
                    "FAILED test_demo.py::test_a - AssertionError: mismatch"
                )
                .unwrap();
                writeln!(out, "=== 1 failed, 2 passed in 0.10s ===").unwrap();
                1
            }
            "timeout" => {
                writeln!(out, "{PRIVATE_OUTPUT}").unwrap();
                0
            }
            _ => unreachable!(),
        };
        out.flush().unwrap();
        err.flush().unwrap();
        code
    };
    if mode == "timeout" {
        std::thread::sleep(Duration::from_secs(15));
    }
    std::process::exit(code);
}

struct Sandbox(TempDir);

impl Sandbox {
    fn new() -> Self {
        Self(tempdir().unwrap())
    }

    fn cmd(&self) -> Command {
        let mut cmd = cargo_bin_cmd!("bykit");
        cmd.current_dir(self.0.path())
            .env_remove("BYKIT_STATS")
            .env("APPDATA", self.0.path())
            .env("LOCALAPPDATA", self.0.path())
            .env("XDG_STATE_HOME", self.0.path())
            .env("XDG_CONFIG_HOME", self.0.path())
            .env("HOME", self.0.path())
            .timeout(Duration::from_secs(20));
        cmd
    }

    fn run(&self, mode: &str, flags: &[&str]) -> Output {
        self.cmd()
            .env(CHILD_MODE, mode)
            .arg("run")
            .args(flags)
            .arg("--")
            .arg(std::env::current_exe().unwrap())
            .args(FIXTURE_ARGS)
            .output()
            .unwrap()
    }

    fn log_path(&self) -> std::path::PathBuf {
        self.0.path().join("bykit/stats.jsonl")
    }

    fn stats_log(&self) -> String {
        fs::read_to_string(self.log_path()).unwrap()
    }
}

#[test]
fn run_records_raw_bytes_and_kind_on_every_exit() {
    for (mode, flags, code, kind, reason) in [
        ("plain", &[][..], 0, "plain", Value::Null),
        (
            "generic",
            &["--json"][..],
            7,
            "generic",
            json!("command_failed"),
        ),
        (
            "generic",
            &["--all"][..],
            7,
            "full",
            json!("command_failed"),
        ),
        ("pytest", &[][..], 1, "pytest", json!("command_failed")),
        (
            "timeout",
            &["--timeout", "5"][..],
            124,
            "plain",
            json!("timeout"),
        ),
    ] {
        let s = Sandbox::new();
        let out = s.run(mode, flags);
        assert_eq!(out.status.code(), Some(code));
        let raw_log = fs::read_dir(s.0.path().join("bykit/logs"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let bytes = fs::read(raw_log).unwrap();
        let shown = String::from_utf8(if code == 0 { out.stdout } else { out.stderr }).unwrap();
        let logged = s.stats_log();
        let row: Value = serde_json::from_str(&logged).unwrap();
        assert_eq!(row["rawBytes"], json!(bytes.len()));
        assert_eq!(row["outBytes"], json!(shown.len()));
        assert_eq!(row["outChars"], json!(shown.chars().count()));
        assert_eq!(row["summaryKind"], kind, "{mode}: {shown}");
        assert_eq!(row["reason"], reason);
        assert!(!logged.contains(PRIVATE_OUTPUT));
        assert!(!logged.contains("run_stats_fixture"));
        if mode == "plain" || mode == "timeout" {
            let text = std::str::from_utf8(&bytes).unwrap();
            assert!(text.contains(PRIVATE_OUTPUT));
            assert!(bytes.len() > text.chars().count());
        }
    }
}

#[test]
fn agent_savings_use_measured_bytes_and_an_allowlist() {
    let s = Sandbox::new();
    for agent in ["codex", "private-agent-name"] {
        s.cmd()
            .env("BYKIT_AGENT", agent)
            .env(CHILD_MODE, "plain")
            .args(["run", "--"])
            .arg(std::env::current_exe().unwrap())
            .args(FIXTURE_ARGS)
            .assert()
            .success();
    }
    let log = s.stats_log();
    assert!(!log.contains("private-agent-name"));
    let output = s.cmd().args(["stats", "--json"]).assert().success();
    let envelope: Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
    let totals: Value = serde_json::from_str(envelope["output"].as_str().unwrap()).unwrap();
    for (name, line) in ["codex", "unknown"].into_iter().zip(log.lines()) {
        let entry: Value = serde_json::from_str(line).unwrap();
        let expected = entry["rawBytes"].as_i64().unwrap() - entry["outBytes"].as_i64().unwrap();
        assert_eq!(totals["run"]["agents"][name]["savedBytes"], expected);
        assert_eq!(totals["run"]["agents"][name]["measured"], 1);
    }
}

#[test]
fn hook_outcomes_hide_commands_and_respect_opt_out() {
    let s = Sandbox::new();
    let event = |command: &str| {
        json!({"cwd":s.0.path(),"hook_event_name":"PreToolUse",
        "tool_name":"Bash", "tool_input":{"command":command}})
        .to_string()
    };
    let invoke = |command: &str, stats: &str| {
        s.cmd()
            .env("BYKIT_STATS", stats)
            .env("BYKIT_HOOK_STRICT", "1")
            .env_remove("BYKIT_DISABLE_HOOK")
            .args(["hook", "claude"])
            .write_stdin(event(command))
            .assert()
            .success();
    };
    invoke("cargo test", "0");
    assert!(!s.log_path().exists());
    fs::write(
        s.0.path().join("bykit.json"),
        r#"{"stats":{"enabled":false}}"#,
    )
    .unwrap();
    invoke("cargo test", "1");
    assert!(!s.log_path().exists());
    fs::write(s.0.path().join("bykit.json"), "{}").unwrap();
    invoke("cargo test", "1");
    invoke("cat private-arg; echo something", "1");
    invoke("sqlite3 private-arg.db \".tables\"", "1");
    invoke("cd other && bykit run -- cargo test", "1");
    invoke("cd 'missing dir' && cat private-arg", "1");
    invoke("cd other && rg private-arg .", "1");
    let log = s.stats_log();
    assert!(!log.contains("private-arg"));
    assert!(!log.contains("cargo test"));
    let output = s.cmd().args(["stats", "--json"]).assert().success();
    let envelope: Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
    let totals: Value = serde_json::from_str(envelope["output"].as_str().unwrap()).unwrap();
    assert_eq!(
        totals["hook"]["agents"]["claude"]["outcomes"],
        json!({"rewrite":1,"pass_read":1,"pass_compound":1,"redirect":1,"pass_search":1,"already_bykit":1})
    );
}

#[test]
fn routing_is_opt_in_and_never_counts_hook_events_as_invocations() {
    let s = Sandbox::new();
    fs::create_dir_all(s.log_path().parent().unwrap()).unwrap();
    fs::write(
        s.0.path().join("bykit.json"),
        r#"{"stats":{"enabled":false}}"#,
    )
    .unwrap();
    let mut rows = Vec::new();
    let mut add = |agent: Option<&str>, cmd: &str, outcome: Option<&str>| {
        rows.push(
            json!({
                "ts": 1, "cmd": cmd, "cwdHash": "abc", "exit": 0, "agent": agent,
                "hookOutcome": outcome, "outChars": 1, "truncatedChars": 0, "ms": 1
            })
            .to_string(),
        );
    };
    for outcome in [
        "rewrite",
        "already_bykit",
        "pass_compound",
        "pass_search",
        "pass_other",
        "redirect",
    ] {
        add(Some("codex"), "hook", Some(outcome));
    }
    // All calls share an agent, timestamp and cwd. No pairing is possible.
    for cmd in [
        "find",
        "read",
        "mcp.find",
        "mcp.symbol",
        "mcp.sql",
        "mcp.read",
        "mcp.diff",
        "mcp.json",
        "mcp.log",
        "mcp.batch",
        "mcp.page",
        "mcp.refresh",
    ] {
        add(Some("codex"), cmd, None);
    }
    add(None, "read", None);
    add(Some("private-agent-name"), "read", None);
    let input = rows.join("\n") + "\n";
    fs::write(s.log_path(), &input).unwrap();
    let summary = |setting: &str| {
        let result = s
            .cmd()
            .env("BYKIT_STATS", setting)
            .args(["stats", "--json", "--all"])
            .assert()
            .success();
        let envelope: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
        let text = envelope["output"].as_str().unwrap();
        assert!(!text.contains("private-agent-name"));
        serde_json::from_str::<Value>(text).unwrap()
    };
    let legacy = summary("1");
    assert!(legacy["read"]["agents"]["codex"].get("routing").is_none());
    let routed = summary("routing");
    assert_eq!(legacy["hook"], {
        let mut hook = routed["hook"].clone();
        hook["agents"]["codex"]
            .as_object_mut()
            .unwrap()
            .remove("routing");
        hook
    });
    let hooks = &routed["hook"]["agents"]["codex"];
    assert_eq!(hooks["routing"]["invocations"], 0);
    assert_eq!(hooks["routing"]["hookEvents"], 6);
    assert_eq!(hooks["outcomes"]["pass_compound"], 1);
    assert_eq!(routed["read"]["agents"]["unknown"]["routing"]["cli"], 2);
    assert_eq!(
        routed["mcp.batch"]["agents"]["codex"]["routing"]["mcpBatch"],
        1
    );
    assert_eq!(
        routed["mcp.find"]["agents"]["codex"]["routing"]["mcpSpecialist"],
        1
    );
    assert_eq!(
        routed["mcp.refresh"]["agents"]["codex"]["routing"]["otherEvents"],
        1
    );
    let result = s
        .cmd()
        .env("BYKIT_STATS", "Routing")
        .args(["stats", "--all"])
        .assert()
        .success();
    let text = std::str::from_utf8(&result.get_output().stdout).unwrap();
    assert!(text.contains("codex: 11 invocations (2 CLI, 7 specialist MCP, 1 batch MCP, 1 other MCP), 6 hook events, 1 other event"), "{text}");
    assert!(text.contains("unknown: 2 invocations"));
    assert_eq!(s.stats_log(), input);
}

#[test]
fn host_provider_names_are_allowlisted_without_logging_unrecognized_values() {
    let s = Sandbox::new();
    fs::write(s.0.path().join("sample.txt"), "secret text").unwrap();
    for agent in ["FX", "generic-acp", "private-agent-name"] {
        s.cmd()
            .env("BYKIT_AGENT", agent)
            .args(["read", "sample.txt"])
            .assert()
            .success();
    }
    let log = s.stats_log();
    for private in ["private-agent-name", "sample.txt", "secret text"] {
        assert!(!log.contains(private));
    }
    let rows: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows[0]["agent"], "fx");
    assert_eq!(rows[1]["agent"], "generic-acp");
    assert!(rows[2].get("agent").is_none());
}

#[test]
fn hook_started_outside_the_workspace_uses_the_consent_of_the_events_project() {
    let s = Sandbox::new();
    let elsewhere = tempfile::tempdir().unwrap();
    let invoke = || {
        s.cmd()
            .current_dir(elsewhere.path())
            .env("BYKIT_STATS", "1")
            .env_remove("BYKIT_DISABLE_HOOK")
            .args(["hook", "antigravity"])
            .write_stdin(
                json!({"cwd":s.0.path(),"hookEventName":"PreToolUse",
                "toolCall":{"name":"run_command","args":{"CommandLine":"rg private-arg src"}}})
                .to_string(),
            )
            .assert()
            .success();
    };
    fs::write(
        s.0.path().join("bykit.json"),
        r#"{"stats":{"enabled":false}}"#,
    )
    .unwrap();
    invoke();
    assert!(!s.log_path().exists());
    fs::write(s.0.path().join("bykit.json"), "{}").unwrap();
    invoke();
    let log = s.stats_log();
    assert!(!log.contains("private-arg"));
    let row: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
    assert_eq!(row["agent"], "antigravity");
    assert!(row["hookOutcome"].is_string());
}

#[test]
fn check_and_reports_keep_measured_and_legacy_totals_apart() {
    let s = Sandbox::new();
    let fixture = std::env::current_exe().unwrap();
    let mut argv = vec![fixture.to_str().unwrap().to_owned()];
    argv.extend(FIXTURE_ARGS.map(str::to_owned));
    fs::write(
        s.0.path().join("bykit.json"),
        json!({"checks": {"private-check-name": argv}}).to_string(),
    )
    .unwrap();
    fs::create_dir_all(s.log_path().parent().unwrap()).unwrap();
    fs::write(
        s.log_path(),
        concat!(
            "{\"ts\":1,\"cmd\":\"check\",\"cwdHash\":\"abc\",\"exit\":0,",
            "\"outChars\":900,\"truncatedChars\":6,\"ms\":1}\n",
            "{\"ts\":1,\"cmd\":\"run\",\"cwdHash\":\"abc\",\"exit\":0,",
            "\"outChars\":300,\"truncatedChars\":0,\"ms\":1}\n"
        ),
    )
    .unwrap();
    let out = s
        .cmd()
        .env(CHILD_MODE, "generic")
        .args(["check", "private-check-name"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(7));
    let records = s.stats_log();
    let row: Value = serde_json::from_str(records.lines().last().unwrap()).unwrap();
    assert_eq!(row["cmd"], "check");
    assert_eq!(row["summaryKind"], "generic");
    let shown = std::str::from_utf8(&out.stderr).unwrap().chars().count();
    assert_eq!(row["outChars"], json!(shown));
    assert!(!records.contains("private-check-name"));
    let report = s.cmd().args(["stats", "--json"]).assert().success();
    let envelope: Value = serde_json::from_slice(&report.get_output().stdout).unwrap();
    let result: Value = serde_json::from_str(envelope["output"].as_str().unwrap()).unwrap();
    assert_eq!(result["check"]["count"], 2);
    assert_eq!(result["check"]["outChars"], json!(900 + shown));
    assert_eq!(result["check"]["truncatedChars"], 6);
    assert_eq!(
        result["check"]["runOutput"],
        json!({"count": 1, "rawBytes": row["rawBytes"], "outChars": shown, "kinds": {"generic": 1}})
    );
    assert!(result["run"].get("runOutput").is_none());
    let report = s.cmd().arg("stats").assert().success();
    let text = std::str::from_utf8(&report.get_output().stdout).unwrap();
    assert!(text.contains(&format!(
        "; measured: 1 call, {} log bytes at wait end, {shown} printed Unicode chars including footer/newline/JSON (generic 1)",
        row["rawBytes"]
    )));
    assert!(!text
        .lines()
        .find(|line| line.starts_with("run: "))
        .unwrap()
        .contains("measured"));
}

#[test]
fn byte_change_excludes_unpaired_records_and_handles_expansion() {
    let s = Sandbox::new();
    fs::create_dir_all(s.log_path().parent().unwrap()).unwrap();
    let records = [
        ("codex", 1000, Some(15)),
        ("codex", 4000, None),
        ("claude", 10, Some(11)),
        ("unknown", 0, Some(25)),
    ]
    .map(|(agent, raw, out)| {
        json!({
            "ts": 1, "cmd": "run", "cwdHash": "abc", "exit": 0, "agent": agent,
            "outChars": 7, "truncatedChars": 0, "ms": 1, "rawBytes": raw,
            "outBytes": out, "summaryKind": "generic"
        })
        .to_string()
    })
    .join("\n");
    fs::write(s.log_path(), records).unwrap();
    let result = s.cmd().arg("stats").assert().success();
    let text = std::str::from_utf8(&result.get_output().stdout).unwrap();
    assert!(
        text.contains("985 net bytes saved (98.50% fewer bytes)"),
        "{text}"
    );
    assert!(
        text.contains("-1 net bytes saved (10.00% more bytes)"),
        "{text}"
    );
    assert_eq!(text.matches('%').count(), 2, "{text}");
}

#[test]
fn non_string_summary_kind_keeps_legacy_totals() {
    let s = Sandbox::new();
    fs::create_dir_all(s.log_path().parent().unwrap()).unwrap();
    let records = [
        json!({"unexpected": 1}),
        json!(true),
        json!("future"),
        Value::Null,
    ]
    .into_iter()
    .map(|kind| {
        json!({
            "ts": 1, "cmd": "run", "cwdHash": "abc", "exit": 7,
            "outChars": 12, "truncatedChars": 3, "ms": 1, "rawBytes": 21,
            "summaryKind": kind
        })
        .to_string()
    })
    .collect::<Vec<_>>()
    .join("\n");
    fs::write(s.log_path(), records).unwrap();
    let output = s.cmd().args(["stats", "--json"]).assert().success();
    let envelope: Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
    let totals: Value = serde_json::from_str(envelope["output"].as_str().unwrap()).unwrap();
    let run = &totals["run"];
    assert_eq!(run["count"], 4);
    assert_eq!(run["outChars"], 48);
    assert_eq!(run["truncatedChars"], 12);
    assert_eq!(run["failures"], 4);
    assert_eq!(
        run["runOutput"],
        json!({"count": 3, "rawBytes": 63, "outChars": 36, "kinds": {"unknown": 3}})
    );
}

#[test]
fn spawn_failure_has_no_measurement_and_stats_remain_best_effort() {
    let s = Sandbox::new();
    s.cmd()
        .args(["run", "--", "no-such-bykit-stats-fixture"])
        .assert()
        .code(1);
    let row: Value = serde_json::from_str(&s.stats_log()).unwrap();
    assert!(row.get("rawBytes").is_none());
    assert!(row.get("summaryKind").is_none());
    let fixture = std::env::current_exe().unwrap();
    s.cmd()
        .env("BYKIT_STATS", "off")
        .env(CHILD_MODE, "plain")
        .args(["run", "--"])
        .arg(&fixture)
        .args(FIXTURE_ARGS)
        .assert()
        .success();
    assert_eq!(s.stats_log().lines().count(), 1);
    fs::write(
        s.0.path().join("bykit.json"),
        r#"{"stats":{"enabled":false}}"#,
    )
    .unwrap();
    assert!(s.run("plain", &[]).status.success());
    assert_eq!(s.stats_log().lines().count(), 1);
    fs::remove_file(s.0.path().join("bykit.json")).unwrap();
    fs::remove_file(s.log_path()).unwrap();
    fs::create_dir(s.log_path()).unwrap();
    assert!(s.run("plain", &[]).status.success());
}

#[test]
fn a_shortened_tool_output_is_logged_with_its_sizes() {
    let s = Sandbox::new();
    let lines: String = (1..=30)
        .map(|n| format!("src/modules/billing/view.js:{n}:value\n"))
        .collect();
    for stdout in [lines.as_str(), "short"] {
        let event = json!({"cwd":s.0.path(),"hook_event_name":"PostToolUse","tool_name":"Bash",
            "tool_input":{"command":"grep -rn value ."},
            "tool_response":{"stdout":stdout,"stderr":"","interrupted":false,"isImage":false}});
        s.cmd()
            .args(["hook", "claude"])
            .write_stdin(event.to_string())
            .assert()
            .success();
    }
    // One record: the unchanged output is not logged.
    let row: Value = serde_json::from_str(&s.stats_log()).unwrap();
    assert_eq!(row["cmd"], "hook");
    assert_eq!(row["agent"], "claude");
    assert_eq!(row["hookOutcome"], "compact_output");
    assert_eq!(row["rawBytes"], lines.len());
    assert!(row["outBytes"].as_u64().unwrap() < lines.len() as u64);
}
