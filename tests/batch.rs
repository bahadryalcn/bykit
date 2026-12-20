use assert_cmd::{cargo::cargo_bin_cmd, Command};
use libsqlite3_sys as ffi;
use serde_json::{json, Value};
use std::{ffi::CString, fs, path::Path};
use tempfile::tempdir;

fn create_database(path: &Path, sql: &str) {
    let name = CString::new(path.to_string_lossy().as_bytes()).unwrap();
    let script = CString::new(sql).unwrap();
    let mut db = std::ptr::null_mut();
    // SAFETY: test-only setup with valid C strings; the handle is closed below.
    unsafe {
        assert_eq!(ffi::sqlite3_open(name.as_ptr(), &mut db), ffi::SQLITE_OK);
        let code = ffi::sqlite3_exec(
            db,
            script.as_ptr(),
            None,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        ffi::sqlite3_close(db);
        assert_eq!(code, ffi::SQLITE_OK);
    }
}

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
        r#"{"calls":[{"tool":"bykit_read","args":{"file":"data.json"}}]}"#,
        r#"{"cmd":"find","path":"data.json","pattern":"example"}"#,
        r#"{"cmd":"read","file":"data.json"}"#,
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

#[test]
fn mixes_sql_and_log_with_reads_and_isolates_item_errors() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    create_database(
        &root.join("app.db"),
        "CREATE TABLE users(id INTEGER, name TEXT); INSERT INTO users VALUES (1,'ada'),(2,'bob');",
    );
    fs::write(root.join("items.csv"), "name,qty\nwidget,3\ngadget,5\n").unwrap();
    fs::write(
        root.join("events.jsonl"),
        "{\"level\":\"warn\",\"n\":1}\n{\"level\":\"error\",\"n\":2}\n",
    )
    .unwrap();
    fs::write(root.join("app.log"), "INFO boot\nERROR disk full\n").unwrap();
    fs::write(root.join("config.json"), r#"{"port":8080}"#).unwrap();
    let plan = json!([
        {"cmd":"read","path":"app.log","lines":"1:1"},
        {"cmd":"json","path":"config.json","query":"port"},
        {"cmd":"sql","database":"app.db","query":"SELECT name FROM users ORDER BY id"},
        {"cmd":"sql","database":"app.db","query":"SELEC broken"},
        {"cmd":"sql","path":"items.csv","query":"SELECT sum(qty) AS total FROM data"},
        {"cmd":"sql","database":"events.jsonl","query":"SELECT n FROM data WHERE level = 'error'"},
        {"cmd":"sql","database":"app.db","query":"DELETE FROM users"},
        {"cmd":"sql","database":"app.db","schema":true},
        {"cmd":"log","paths":["app.log"],"match":"disk"},
        {"cmd":"log","path":"missing.log"}
    ]);
    let assertion = batch(root)
        .arg("--json")
        .write_stdin(plan.to_string())
        .assert()
        .code(1);
    let items: Vec<Value> = serde_json::from_slice(&assertion.get_output().stdout).unwrap();
    assert_eq!(items.len(), 10);
    for (at, item) in items.iter().enumerate() {
        assert_eq!(item["index"], at + 1);
    }
    let cmds: Vec<&str> = items
        .iter()
        .map(|item| item["cmd"].as_str().unwrap())
        .collect();
    assert_eq!(
        cmds,
        ["read", "json", "sql", "sql", "sql", "sql", "sql", "sql", "log", "log"]
    );
    let text = |at: usize| items[at]["text"].as_str().unwrap();
    let error = |at: usize| items[at]["error"].as_str();
    assert!(text(0).contains("INFO boot"));
    assert_eq!(text(1), "8080");
    assert!(text(2).contains("ada\nbob"), "{}", text(2));
    assert!(error(3).unwrap().contains("syntax error"), "{:?}", error(3));
    assert!(text(4).contains("total\n8"), "{}", text(4));
    assert_eq!(items[4]["target"], "items.csv");
    assert!(text(5).contains("n\n2"), "{}", text(5));
    assert!(error(6).unwrap().contains("read-only"), "{:?}", error(6));
    assert!(text(7).contains("CREATE TABLE users"));
    assert!(text(8).contains("ERROR disk full"));
    assert!(error(9).unwrap().contains("missing.log"));
    for ok in [0, 1, 2, 4, 5, 7, 8] {
        assert!(items[ok].get("error").is_none(), "{}", items[ok]);
    }

    // The rejected DELETE left the table whole.
    let count = batch(root)
        .write_stdin(
            r#"{"cmd":"sql","database":"app.db","query":"SELECT count(*) AS n FROM users"}"#,
        )
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let count = String::from_utf8(count).unwrap();
    assert!(
        count.starts_with("=== [1] sql app.db ===\nn\n2\n"),
        "{count}"
    );
}

#[test]
fn sql_inspect_scopes_the_table_and_leaves_sibling_queries_intact() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    create_database(
        &root.join("app.db"),
        "CREATE TABLE sales(amount INTEGER); INSERT INTO sales VALUES (3),(5); CREATE TABLE notes(title TEXT);",
    );
    let plan = json!([
        {"cmd":"sql","database":"app.db","inspect":true,"query":"sales"},
        {"cmd":"sql","path":"app.db","inspect":true,"schema":true},
        {"cmd":"sql","path":"app.db","query":"SELECT sum(amount) AS total FROM sales"}
    ]);
    let assertion = batch(root)
        .arg("--json")
        .write_stdin(plan.to_string())
        .assert()
        .code(1);
    let items: Vec<Value> = serde_json::from_slice(&assertion.get_output().stdout).unwrap();
    let profile = items[0]["text"].as_str().unwrap();
    assert!(
        profile.contains("2 rows")
            && profile.contains("amount")
            && profile.contains("distinct")
            && !profile.contains("title"),
        "{profile}"
    );
    assert!(items[1]["error"]
        .as_str()
        .unwrap()
        .contains("multiple tables"));
    assert_eq!(items[2]["text"], "total\n8\n1 row");
}

#[test]
fn sql_and_log_plans_reject_unknown_fields_before_running() {
    let dir = tempdir().unwrap();
    for bad in [
        r#"{"cmd":"sql","database":"app.db","query":"SELECT 1","write":true}"#,
        r#"{"cmd":"sql","query":"SELECT 1"}"#,
        r#"{"cmd":"log","paths":["app.log"],"pattern":"ERROR"}"#,
        r#"{"cmd":"log","paths":["app.log"],"follow":true}"#,
    ] {
        let plan = format!("{{\"cmd\":\"read\",\"path\":\"a.txt\"}}\n{bad}");
        let assertion = batch(dir.path()).write_stdin(plan).assert().code(2);
        assert!(assertion.get_output().stdout.is_empty(), "{bad}");
        assert!(
            String::from_utf8_lossy(&assertion.get_output().stderr).contains("line 2"),
            "{bad}"
        );
    }
}

#[test]
fn grouped_diffs_match_single_file_answers_in_request_order() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .current_dir(&repo)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgSign=false",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
    };
    git(&["init", "-q"]);
    git(&["config", "core.autocrlf", "false"]);
    for name in [
        "work.txt",
        "both.txt",
        "stage only.txt",
        "same.txt",
        "binary",
    ] {
        fs::write(repo.join(name), "first\n").unwrap();
    }
    git(&["add", "."]);
    git(&["commit", "-qm", "initial"]);
    fs::write(repo.join("stage only.txt"), "staged\n").unwrap();
    fs::write(repo.join("both.txt"), "partial\n").unwrap();
    git(&["add", "stage only.txt", "both.txt"]);
    fs::write(repo.join("both.txt"), "last\n").unwrap();
    fs::write(repo.join("work.txt"), "diff --git a/fake b/fake\n").unwrap();
    fs::write(repo.join("binary"), b"\0binary").unwrap();
    fs::write(repo.join("other.txt"), "untracked\n").unwrap();
    let trace = root.join("git-trace.jsonl");
    let run = |requests: &[Value]| -> Vec<Value> {
        let output = batch(root)
            .env_remove("BYKIT_GIT")
            .env_remove("GIT_ICASE_PATHSPECS")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", root.join("no-global-config"))
            .env("GIT_TRACE2_EVENT", &trace)
            .arg("--json")
            .write_stdin(json!(requests).to_string())
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        serde_json::from_slice(&output).unwrap()
    };
    let requests: Vec<_> = [
        "work.txt",
        "stage only.txt",
        "both.txt",
        "same.txt",
        "binary",
        "other.txt",
        "both.txt",
    ]
    .iter()
    .map(|file| json!({"cmd":"diff","file":file,"cwd":"repo"}))
    .collect();
    let grouped = run(&requests);
    assert_eq!(grouped.len(), requests.len());
    // Parity alone also passes if every group falls back to one call per file.
    // Count only diff commands. Clean and untracked paths need ls-files too.
    let diffs = fs::read_to_string(&trace)
        .unwrap()
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|event| event["event"] == "cmd_name" && event["name"] == "diff")
        .count();
    assert_eq!(diffs, 2);
    for (index, request) in requests.iter().enumerate() {
        let mut single = run(std::slice::from_ref(request)).remove(0);
        single["index"] = json!(index + 1);
        assert_eq!(grouped[index], single);
    }
    assert!(grouped[2]["text"]
        .as_str()
        .unwrap()
        .contains("also has staged changes"));
    assert_eq!(grouped[3]["text"], "no changes");
    assert_eq!(grouped[5]["text"], "untracked file, no diff: other.txt");
    // Nonstandard patch headers must fall back without rewriting the prefix.
    git(&["config", "diff.noprefix", "true"]);
    let no_prefix = run(&requests[..2]);
    assert_eq!(no_prefix[0]["text"], run(&requests[..1])[0]["text"]);
    assert_eq!(no_prefix[1]["text"], run(&requests[1..2])[0]["text"]);
}

#[test]
fn diff_requests_run_in_their_cwd_without_moving_other_requests() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    fs::write(root.join("note.txt"), "outside\n").unwrap();
    fs::write(repo.join("a.txt"), "alpha\n").unwrap();
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .current_dir(&repo)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CEILING_DIRECTORIES", root)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}");
    };
    git(&["init", "-q"]);
    git(&["add", "a.txt"]);
    git(&["commit", "-q", "-m", "one"]);
    fs::write(repo.join("a.txt"), "alpha\nbeta\n").unwrap();
    let plan = json!([
        {"cmd":"read","path":"note.txt"},
        {"cmd":"diff","cwd":"repo"},
        {"cmd":"diff","cwd":"repo","file":"a.txt"},
        {"cmd":"diff","cwd":"missing"},
        {"cmd":"read","path":"note.txt"}
    ]);
    let assertion = batch(root)
        .env("GIT_CEILING_DIRECTORIES", root)
        .arg("--json")
        .write_stdin(plan.to_string())
        .assert()
        .code(1);
    let items: Vec<Value> = serde_json::from_slice(&assertion.get_output().stdout).unwrap();
    let text = |at: usize| items[at]["text"].as_str().unwrap();
    assert!(text(0).contains("outside"), "{}", items[0]);
    assert_eq!(items[1]["cmd"], "diff");
    assert_eq!(items[1]["target"], "repo");
    assert!(text(1).contains("a.txt +1 -0"), "{}", items[1]);
    assert!(text(2).contains("+beta"), "{}", items[2]);
    assert!(items[3]["error"]
        .as_str()
        .unwrap()
        .contains("directory not found"));
    assert!(text(4).contains("outside"), "{}", items[4]);
    for ok in [0, 1, 2, 4] {
        assert!(items[ok].get("error").is_none(), "{}", items[ok]);
    }
}

#[test]
fn cli_batch_canonicalizes_matching_aliases_and_rejects_conflicts() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("data.json"), r#"{"name":"example"}"#).unwrap();
    fs::write(
        root.join("sample.rs"),
        "const s = \"a.b\";\nconst t = \"axb\";\n",
    )
    .unwrap();
    fs::write(root.join("items.csv"), "qty\n7\n").unwrap();

    let ok_plan = json!([
        {"cmd":"json","file":"data.json","path":"data.json","query":"name"},
        {"cmd":"find","pattern":"a.b","paths":["sample.rs"],"literal":true,"fixed":true},
        {"cmd":"sql","database":"items.csv","path":"items.csv","query":"SELECT qty FROM data"}
    ]);
    let assertion = batch(root)
        .arg("--json")
        .write_stdin(ok_plan.to_string())
        .assert()
        .success();
    let items: Vec<Value> = serde_json::from_slice(&assertion.get_output().stdout).unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(items[0]["text"], "\"example\"");
    assert!(items[1]["text"].as_str().unwrap().contains("a.b"));
    assert!(!items[1]["text"].as_str().unwrap().contains("axb"));
    assert!(items[2]["text"].as_str().unwrap().contains("7"));

    for (bad, needle) in [
        (
            r#"{"cmd":"json","file":"data.json","path":"other.json"}"#,
            "conflicting file and path",
        ),
        (
            r#"{"cmd":"find","pattern":"a.b","literal":true,"fixed":false}"#,
            "conflicting literal and fixed",
        ),
        (
            r#"{"cmd":"sql","database":"items.csv","path":"other.csv"}"#,
            "conflicting database and path",
        ),
    ] {
        let plan = format!("{{\"cmd\":\"read\",\"path\":\"data.json\"}}\n{bad}");
        let assertion = batch(root).write_stdin(plan).assert().code(2);
        assert!(assertion.get_output().stdout.is_empty(), "{bad}");
        let stderr = String::from_utf8_lossy(&assertion.get_output().stderr);
        assert!(
            stderr.contains("line 2") && stderr.contains(needle),
            "{stderr}"
        );
    }
}

#[test]
fn runs_refs_and_impact_with_cwd_and_isolates_errors() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let pkg = root.join("pkg");
    fs::create_dir_all(pkg.join("src")).unwrap();
    fs::write(root.join("note.txt"), "root note\n").unwrap();
    fs::write(
        pkg.join("src/core.ts"),
        "export function compute(x: number) {\n  return x + 1;\n}\n",
    )
    .unwrap();
    fs::write(
        pkg.join("src/service.ts"),
        "import { compute } from './core';\nexport function run() {\n  return compute(5);\n}\n",
    )
    .unwrap();

    let plan = json!([
        {"cmd": "read", "path": "note.txt"},
        {"cmd": "refs", "name": "compute", "paths": ["pkg/src"], "glob": ["*.ts"]},
        {"cmd": "impact", "path": "src/core.ts", "cwd": "pkg", "depth": 3, "imports": true},
        {"cmd": "impact", "symbol": "compute", "paths": ["pkg/src"]},
        {"cmd": "impact", "path": "src/core.ts", "cwd": "missing"},
        {"cmd": "impact", "path": "src/core.ts", "cwd": "pkg", "depth": 0},
        {"cmd": "read", "path": "note.txt"}
    ]);
    let assertion = batch(root)
        .arg("--json")
        .write_stdin(plan.to_string())
        .assert()
        .code(1);
    let items: Vec<Value> = serde_json::from_slice(&assertion.get_output().stdout).unwrap();
    assert_eq!(items.len(), 7);
    let text = |at: usize| items[at]["text"].as_str().unwrap();
    assert!(text(0).contains("root note"));
    assert_eq!(items[1]["cmd"], "refs");
    assert_eq!(items[1]["target"], "compute");
    assert!(
        text(1).contains("declarations (1)") && text(1).contains("service.ts"),
        "{}",
        items[1]
    );
    assert_eq!(items[2]["cmd"], "impact");
    assert!(
        text(2).contains("direct dependents (1)")
            && text(2).contains("src/service.ts")
            && text(2).contains("direct imports (0)"),
        "{}",
        items[2]
    );
    assert_eq!(items[3]["cmd"], "impact");
    assert_eq!(items[3]["target"], "compute");
    assert!(
        text(3).contains("likely call sites") && text(3).contains("compute(5)"),
        "{}",
        items[3]
    );
    assert!(
        items[4]["error"]
            .as_str()
            .unwrap()
            .contains("directory not found"),
        "{}",
        items[4]
    );
    assert!(
        items[5]["error"]
            .as_str()
            .unwrap()
            .contains("between 1 and 32"),
        "{}",
        items[5]
    );
    assert!(text(6).contains("root note"), "{}", items[6]);
    for ok in [0, 1, 2, 3, 6] {
        assert!(items[ok].get("error").is_none(), "{}", items[ok]);
    }
}
