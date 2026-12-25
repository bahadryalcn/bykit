//! Telemetry-driven performance and scale regression tests covering Bykit's
//! highest-volume real-world workloads (`find`, `read`, `json`, `sql`, `run`,
//! `mcp` persistent cache + 32-item `bykit_batch`, and `hook` rewrite rules).
use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command as StdCommand, Stdio},
};
use tempfile::{tempdir, TempDir};

struct Sandbox {
    root: TempDir,
    home: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
        }
    }

    fn path(&self) -> &Path {
        self.root.path()
    }

    fn write(&self, rel: &str, content: &str) {
        let full = self.path().join(rel);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }

    fn bykit(&self) -> Command {
        let mut cmd = cargo_bin_cmd!("bykit");
        cmd.current_dir(self.path())
            .env("BYKIT_STATS", "off")
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path());
        cmd
    }
}

#[test]
fn find_scales_cleanly_on_many_files_with_max_and_paging() {
    let sb = Sandbox::new();
    for dir in 0..10 {
        for file in 0..25 {
            sb.write(
                &format!("src/mod_{dir:02}/file_{file:02}.ts"),
                &format!(
                    "export function fn_{dir}_{file}() {{\n  // telemetry_needle_{dir:02}_{file:02}\n  return {file};\n}}\n"
                ),
            );
        }
    }

    // --max caps matches deterministically without dumping all 250 files.
    let out = sb
        .bykit()
        .args(["find", "-F", "telemetry_needle_", "src", "--max", "20"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.contains("(--max 20: first 20 of 250 matches)"),
        "{text}"
    );
    assert!(text.contains("src/mod_00/file_00.ts"), "{text}");

    // Tight budget pages cleanly and offers page 2.
    let paged = sb
        .bykit()
        .args(["find", "-F", "telemetry_needle_", "src", "--budget", "800"])
        .output()
        .unwrap();
    assert!(paged.status.success());
    let paged_text = String::from_utf8(paged.stdout).unwrap();
    assert!(paged_text.contains("next: --page 2"), "{paged_text}");
    assert!(paged_text.chars().count() <= 900, "{paged_text}");
}

#[test]
fn read_multi_file_inline_ranges_and_large_outline_stay_bounded() {
    let sb = Sandbox::new();
    let mut big = String::from("// large module\n");
    for i in 0..60 {
        big.push_str(&format!(
            "export function step_{i:02}(x: number): number {{\n  const a = x + {i};\n  const b = a * 2;\n  const c = b - 1;\n  if (c > 100) {{\n    return c + 10;\n  }}\n  return c;\n}}\n\n"
        ));
    }
    sb.write("src/big.ts", &big);
    for i in 0..6 {
        sb.write(
            &format!("src/part_{i}.ts"),
            &format!("line1\nline2\nexport const p{i} = {i};\nline4\nline5\n"),
        );
    }

    let outline = sb
        .bykit()
        .args(["read", "src/big.ts", "--outline"])
        .output()
        .unwrap();
    assert!(outline.status.success());
    let outline_text = String::from_utf8(outline.stdout).unwrap();
    assert!(outline_text.contains("step_00"), "{outline_text}");
    assert!(outline_text.contains("step_59"), "{outline_text}");
    assert!(outline_text.len() < big.len() / 2);

    let multi = sb
        .bykit()
        .args([
            "read",
            "src/part_0.ts:2-4",
            "src/part_1.ts:2-4",
            "src/part_2.ts:2-4",
            "src/part_3.ts:2-4",
            "src/part_4.ts:2-4",
            "src/part_5.ts:2-4",
        ])
        .output()
        .unwrap();
    assert!(multi.status.success());
    let multi_text = String::from_utf8(multi.stdout).unwrap();
    for i in 0..6 {
        assert!(
            multi_text.contains(&format!("==> src/part_{i}.ts:2-4 <==")),
            "{multi_text}"
        );
        assert!(
            multi_text.contains(&format!("export const p{i} = {i};")),
            "{multi_text}"
        );
    }
}

#[test]
fn mcp_persistent_cache_and_max_32_batch_stay_consistent() {
    let launch = tempdir().unwrap();
    let sb = Sandbox::new();
    for i in 0..32 {
        sb.write(
            &format!("src/f{i:02}.ts"),
            &format!("export const item_{i:02} = {i};\n"),
        );
    }
    sb.write("data.json", r#"{"nested":{"value":"ok-32"}}"#);

    let mut child = StdCommand::new(env!("CARGO_BIN_EXE_bykit"))
        .env_remove("BYKIT_HOST_GUIDED")
        .args(["mcp", "--cwd"])
        .arg(sb.path())
        .args(["--budget", "16000"])
        .current_dir(launch.path())
        .env("BYKIT_STATS", "off")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut send = |msg: Value| -> Value {
        writeln!(stdin, "{msg}").unwrap();
        stdin.flush().unwrap();
        let mut line = String::new();
        assert_ne!(stdout.read_line(&mut line).unwrap(), 0);
        serde_json::from_str(&line).unwrap()
    };

    // 1. Initialize exposes compact instructions mentioning bykit_batch.
    let init = send(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {"protocolVersion": "2025-11-25", "capabilities": {}}
    }));
    let instructions = init["result"]["instructions"].as_str().unwrap();
    assert!(instructions.contains("bykit_batch"));
    assert!(instructions.chars().count() <= 280);

    // 2. Full 32-request parallel batch (MAX_BATCH) succeeds in request order.
    let mut requests: Vec<Value> = (0..30)
        .map(|i| json!({"cmd": "read", "path": format!("src/f{i:02}.ts")}))
        .collect();
    requests.push(json!({"cmd": "json", "path": "data.json", "query": "nested.value"}));
    requests.push(json!({"cmd": "find", "pattern": "item_29", "paths": ["src"], "fixed": true}));
    assert_eq!(requests.len(), 32);

    let batch = send(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {"name": "bykit_batch", "arguments": {"requests": requests}}
    }));
    assert_eq!(batch["result"]["isError"], false, "{batch}");
    let batch_text = batch["result"]["content"][0]["text"].as_str().unwrap();
    assert!(batch_text.contains("=== [1] read src/f00.ts ==="));
    assert!(batch_text.contains("=== [31] json data.json ==="));
    assert!(batch_text.contains("ok-32"));
    assert!(batch_text.contains("=== [32] find item_29 ==="));

    // 3. Repeated warm reads stay fresh across same-length file edits.
    for val in ["alpha1", "beta02", "gamma3"] {
        sb.write("src/f00.ts", &format!("export const item_00 = '{val}';\n"));
        let r = send(json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": {"name": "bykit_read", "arguments": {"path": "src/f00.ts"}}
        }));
        assert_eq!(r["result"]["isError"], false);
        assert!(
            r["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains(val),
            "{r}"
        );
    }

    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[test]
fn json_large_locale_query_compresses_and_reports_missing_keys_cleanly() {
    let sb = Sandbox::new();
    let mut map = serde_json::Map::new();
    for section in 0..30 {
        let mut inner = serde_json::Map::new();
        for key in 0..50 {
            inner.insert(
                format!("k_{key:02}"),
                json!(format!("Message {section}:{key} with realistic copy")),
            );
        }
        map.insert(format!("sec_{section:02}"), Value::Object(inner));
    }
    let raw = serde_json::to_string_pretty(&Value::Object(map)).unwrap();
    sb.write("locales/en.json", &raw);

    let hit = sb
        .bykit()
        .args(["json", "locales/en.json", "sec_14.k_25"])
        .output()
        .unwrap();
    assert!(hit.status.success());
    let hit_text = String::from_utf8(hit.stdout).unwrap();
    assert!(hit_text.contains("Message 14:25"), "{hit_text}");
    assert!(hit_text.len() * 100 < raw.len());

    let keys = sb
        .bykit()
        .args(["json", "locales/en.json", "--keys"])
        .output()
        .unwrap();
    assert!(keys.status.success());
    let keys_text = String::from_utf8(keys.stdout).unwrap();
    assert!(keys_text.contains("sec_00") && keys_text.contains("sec_29"));

    // Missing key fails with exit code 2 (not_found).
    sb.bykit()
        .args(["json", "locales/en.json", "sec_14.does_not_exist"])
        .assert()
        .code(2);
}

#[test]
fn sql_large_csv_aggregates_and_enforces_readonly() {
    let sb = Sandbox::new();
    let mut csv = String::from("id,cmd,ok\n");
    let cmds = ["find", "read", "json", "edit"];
    for i in 0..2_000 {
        csv.push_str(&format!(
            "{i},{},{}\n",
            cmds[i % 4],
            usize::from(i % 5 != 0)
        ));
    }
    sb.write("events.csv", &csv);

    let out = sb
        .bykit()
        .args([
            "sql",
            "events.csv",
            "SELECT cmd, COUNT(*) AS n FROM data WHERE ok='0' GROUP BY cmd ORDER BY cmd",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("find") && text.contains("100"), "{text}");
    assert!(text.len() * 50 < csv.len());

    // Write SQL is refused.
    sb.bykit()
        .args(["sql", "events.csv", "DELETE FROM data"])
        .assert()
        .code(2);
}

#[test]
fn hook_covers_latest_rewrites_and_stays_fail_open_on_unsafe_commands() {
    let sb = Sandbox::new();
    fs::create_dir(sb.path().join(".git")).unwrap();
    sb.write("src/app.rs", "fn main() {}\n");
    sb.write("sub~1/app.rs", "fn main() {}\n");

    let run_hook = |command: &str| -> String {
        let payload = json!({
            "hook_event_name": "PreToolUse",
            "cwd": sb.path(),
            "tool_name": "Bash",
            "tool_input": {"command": command}
        });
        let out = sb
            .bykit()
            .args(["hook", "claude"])
            .write_stdin(payload.to_string())
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap()
    };

    for (cmd, expected) in [
        ("cargo test 2>&1 | tail -n 50", "bykit run -- cargo test"),
        ("pytest -q | head -20", "bykit run -- pytest -q"),
        ("git diff --staged", "bykit diff --staged"),
        (
            "git diff HEAD~1 -- src/app.rs",
            "bykit diff --base HEAD~1 --file src/app.rs",
        ),
        ("cd sub~1 && cat app.rs", "cd sub~1 && bykit read -- app.rs"),
        (
            "cargo test 2>&1 | grep FAIL",
            "bykit run --grep FAIL -- cargo test",
        ),
    ] {
        let out = run_hook(cmd);
        let parsed: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{cmd}: {e}"));
        assert_eq!(
            parsed["hookSpecificOutput"]["updatedInput"]["command"], expected,
            "{cmd}"
        );
    }

    for blocked in [
        "cargo test 2>&1 | grep -v FAIL",
        "git diff --name-only",
        // `--base` would compare with the merge base instead.
        "git diff main -- src/app.rs",
        "git diff -U5",
        "cd ~/sub && cargo test",
        "vitest run --watch | tail -n 20",
        "cargo test && echo done",
    ] {
        assert_eq!(run_hook(blocked), "", "must stay untouched: {blocked}");
    }
}
