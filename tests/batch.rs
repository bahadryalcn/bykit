use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::{json, Value};
use std::{fs, path::Path};
use tempfile::tempdir;

fn batch(dir: &Path) -> Command {
    let mut command = cargo_bin_cmd!("bykit");
    command
        .current_dir(dir)
        .env("BYKIT_STATS", "off")
        .arg("batch");
    command
}

#[test]
fn runs_all_four_operations_in_order_from_stdin() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("one.rs"), "fn example() {\n    // a.b\n}\n").unwrap();
    fs::write(dir.path().join("two.json"), r#"{"value":42}"#).unwrap();
    let plan = json!([
        {"cmd":"read","path":"one.rs","lines":"2:2"},
        {"cmd":"symbol","name":"example","paths":["one.rs"],"body":true},
        {"cmd":"json","path":"two.json","query":"value"},
        {"cmd":"find","pattern":"a.b","paths":["one.rs"],"fixed":true,"count":true}
    ]);
    let output = batch(dir.path())
        .write_stdin(plan.to_string())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let output = String::from_utf8(output).unwrap();
    let mut previous = 0;
    for heading in [
        "=== [1] read one.rs ===",
        "=== [2] symbol example ===",
        "=== [3] json two.json ===",
        "=== [4] find a.b ===",
    ] {
        let index = output.find(heading).unwrap();
        assert!(index >= previous);
        previous = index;
    }
    assert!(output.contains("// a.b"));
    assert!(output.contains("fn example()"));
    assert!(output.contains("\n42\n"));
}

#[test]
fn jsonl_file_preserves_failures_and_later_successes_as_json() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("data.json"), r#"{"name":"example"}"#).unwrap();
    fs::write(
        dir.path().join("plan.jsonl"),
        concat!(
            "{\"cmd\":\"read\",\"path\":\"missing.rs\"}\n\n",
            "{\"cmd\":\"find\",\"pattern\":\"absent\",\"paths\":[\"data.json\"]}\n",
            "{\"cmd\":\"json\",\"path\":\"data.json\",\"keys\":true}\n",
        ),
    )
    .unwrap();
    let assertion = batch(dir.path())
        .args(["--file", "plan.jsonl", "--json"])
        .assert()
        .code(1);
    assert!(assertion.get_output().stderr.is_empty());
    let results: Vec<Value> = serde_json::from_slice(&assertion.get_output().stdout).unwrap();
    assert_eq!(results.len(), 3);
    assert_eq!(results[0]["index"], 1);
    assert!(results[0]["error"].as_str().unwrap().contains("missing.rs"));
    assert_eq!(results[1]["error"], "no matches");
    assert_eq!(results[2]["text"], "name");
    assert!(results[2].get("error").is_none());
}

#[test]
fn invalid_plan_produces_no_item_results_or_mutations() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("data.json");
    let original = r#"{"name":"example"}"#;
    fs::write(&file, original).unwrap();
    for bad in [
        r#"{"cmd":"replace","apply":true}"#,
        r#"{"cmd":"port","kill":true}"#,
        r#"{"cmd":"json","path":"data.json","set":["name=changed"]}"#,
        "{broken",
    ] {
        let plan = format!("{{\"cmd\":\"read\",\"path\":\"data.json\"}}\n{bad}");
        let assertion = batch(dir.path()).write_stdin(plan).assert().code(2);
        assert!(assertion.get_output().stdout.is_empty());
        assert!(String::from_utf8_lossy(&assertion.get_output().stderr).contains("line 2"));
        assert_eq!(fs::read_to_string(&file).unwrap(), original);
    }
}

#[test]
fn each_call_logs_one_stats_record() {
    let dir = tempdir().unwrap();
    let state = tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), "alpha\n").unwrap();
    for (plan, code) in [
        (r#"{"cmd":"read","path":"a.txt"}"#, 0),
        (r#"{"cmd":"read","path":"missing.txt"}"#, 1),
        (r#"{"cmd":"edit"}"#, 2),
    ] {
        batch(dir.path())
            .env("BYKIT_STATS", "on")
            .env("APPDATA", state.path())
            .env("LOCALAPPDATA", state.path())
            .env("XDG_STATE_HOME", state.path())
            .env("XDG_CONFIG_HOME", state.path())
            .env("HOME", state.path())
            .write_stdin(plan)
            .assert()
            .code(code);
    }
    let log = fs::read_to_string(state.path().join("bykit/stats.jsonl")).unwrap();
    let records: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 3);
    assert!(records.iter().all(|record| record["cmd"] == "batch"));
    assert_eq!(
        records
            .iter()
            .map(|record| record["exit"].clone())
            .collect::<Vec<_>>(),
        [json!(0), json!(1), json!(2)]
    );
    assert!(records[0]["outChars"].as_u64().unwrap() > 0);
    assert_eq!(records[1]["reason"], "partial");
    assert_eq!(records[2]["reason"], "schema");
}
