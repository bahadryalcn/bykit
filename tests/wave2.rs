use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::{json, Value};
use std::{fs, path::Path};
use tempfile::{tempdir, TempDir};

struct Sandbox {
    root: TempDir,
    home: TempDir,
}

#[test]
fn empty_file_diff_is_explicit() {
    let s = Sandbox::new();
    s.git(&["init"]);
    s.git(&["config", "user.email", "test@example.invalid"]);
    s.git(&["config", "user.name", "Test"]);
    s.write("same.txt", "same\n");
    s.git(&["add", "same.txt"]);
    s.git(&["commit", "-qm", "initial"]);
    s.cmd()
        .args(["diff", "--file", "same.txt"])
        .assert()
        .success()
        .stdout("no changes\n");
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
    fn write(&self, path: &str, text: impl AsRef<[u8]>) {
        fs::write(self.path().join(path), text).unwrap();
    }
    fn cmd(&self) -> Command {
        let mut command = cargo_bin_cmd!("bykit");
        command
            .current_dir(self.path())
            .env("APPDATA", self.home.path())
            .env_remove("BYKIT_STATS")
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("HOME", self.home.path());
        command
    }
    fn git(&self, args: &[&str]) {
        let output = std::process::Command::new("git")
            .current_dir(self.path())
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    fn output(&self, args: &[&str]) -> String {
        String::from_utf8(
            self.cmd()
                .args(args)
                .assert()
                .success()
                .get_output()
                .stdout
                .clone(),
        )
        .unwrap()
    }
}

#[test]
fn diff_status_counts_rename_untracked_staged_and_paths() {
    let s = Sandbox::new();
    s.git(&["init", "-q"]);
    s.git(&["config", "user.email", "test@example.invalid"]);
    s.git(&["config", "user.name", "Test"]);
    s.write("old name.txt", "one\ntwo\nthree\n");
    s.write("edit.txt", "old\n");
    s.git(&["add", "."]);
    s.git(&["commit", "-qm", "initial"]);
    s.git(&["mv", "old name.txt", "new name.txt"]);
    s.write("edit.txt", "new\nextra\n");
    s.write("untracked.txt", "new\n");
    let text = s.output(&["diff"]);
    assert!(
        text.contains("old name.txt -> new name.txt R +0 -0"),
        "{text}"
    );
    assert!(text.contains("edit.txt +2 -1"), "{text}");
    assert!(text.contains("untracked: 1"));
    let staged = s.output(&["diff", "--staged"]);
    assert!(!staged.contains("edit.txt"));
    assert!(staged.contains("old name.txt -> new name.txt"));
    let limited = s.output(&["diff", "edit.txt"]);
    assert!(limited.contains("edit.txt"));
    assert!(!limited.contains("new name.txt"));
    assert!(limited.contains("untracked: 0"));
    let unified = s.output(&["diff", "--file", "edit.txt"]);
    assert!(unified.contains("-old"));
    assert!(unified.contains("+extra"));
    assert!(!s
        .output(&["diff", "--file", "edit.txt", "--staged"])
        .contains("+extra"));
    s.git(&["add", "edit.txt"]);
    assert!(s
        .output(&["diff", "--file", "edit.txt", "--staged"])
        .contains("+extra"));
}

#[test]
fn diff_counts_compare_head_with_the_working_tree() {
    let s = Sandbox::new();
    s.git(&["init", "-q"]);
    s.git(&["config", "user.email", "test@example.invalid"]);
    s.git(&["config", "user.name", "Test"]);
    s.write("both.txt", "a\nb\n");
    s.git(&["add", "."]);
    s.git(&["commit", "-qm", "initial"]);
    s.write("both.txt", "a\nb\nc\n");
    s.git(&["add", "both.txt"]);
    s.write("both.txt", "a\nb\nc\nd\n");
    let text = s.output(&["diff"]);
    assert_eq!(text, "both.txt +2 -0\nuntracked: 0\n");
    // The working tree removes the staged line again: only the index differs from HEAD.
    s.write("both.txt", "a\nb\n");
    assert_eq!(s.output(&["diff"]), "untracked: 0\n");
    assert_eq!(
        s.output(&["diff", "--staged"]),
        "both.txt +1 -0\nuntracked: 0\n"
    );
}

#[test]
fn diff_pairs_a_staged_copy_and_a_deletion_in_the_working_tree_as_a_rename() {
    let s = Sandbox::new();
    s.git(&["init", "-q"]);
    s.git(&["config", "user.email", "test@example.invalid"]);
    s.git(&["config", "user.name", "Test"]);
    s.write(
        "orig.txt",
        "one
two
three
",
    );
    s.git(&["add", "."]);
    s.git(&["commit", "-qm", "initial"]);
    s.write(
        "copy.txt",
        "one
two
three
",
    );
    s.git(&["add", "copy.txt"]);
    std::fs::remove_file(s.path().join("orig.txt")).unwrap();
    let text = s.output(&["diff"]);
    // Against HEAD, that is a rename; the index alone has a new file.
    assert_eq!(text, "orig.txt -> copy.txt R +0 -0\nuntracked: 0\n");
    let staged = s.output(&["diff", "--staged"]);
    assert_eq!(staged, "copy.txt A +3 -0\nuntracked: 0\n");
}

#[test]
fn diff_unborn_and_outside_repository() {
    let s = Sandbox::new();
    s.cmd().arg("diff").assert().code(1);
    s.git(&["init", "-q"]);
    s.write("new", "hello\n");
    s.git(&["add", "new"]);
    assert!(s.output(&["diff", "--staged"]).contains("new A +1 -0"));
}

#[test]
fn json_query_keys_missing_and_formats() {
    let s = Sandbox::new();
    s.write(
        "data.json",
        r#"{"z":1,"a":{"b":[{"c":"hello"}]},"empty":{}}"#,
    );
    assert_eq!(s.output(&["json", "data.json", "a.b[0].c"]), "\"hello\"\n");
    assert_eq!(s.output(&["json", "data.json", "--keys"]), "z\na\nempty\n");
    assert_eq!(s.output(&["json", "data.json", "a.b", "--keys"]), "0\n");
    s.write("other.json", r#"{"a":{"b":[{}]}}"#);
    assert_eq!(
        s.output(&["json", "data.json", "--missing-in", "other.json"]),
        "a.b[0].c\nempty\nz\n"
    );
    s.write("data.jsonc", "// comment\n{\"a\": [1, 2,],}");
    assert_eq!(s.output(&["json", "data.jsonc", "a[1]"]), "2\n");
    s.write("data.yaml", "a:\n  b: [3, 4]\n");
    assert_eq!(s.output(&["json", "data.yaml", "a.b[1]"]), "4\n");
    s.write("data.toml", "[a]\nb = [5, 6]\n");
    assert_eq!(s.output(&["json", "data.toml", "a.b[0]"]), "5\n");
    // TOML replaces the array; YAML refuses to replace a sequence that is not empty.
    for (file, code) in [("data.yaml", 2), ("data.toml", 0)] {
        s.cmd()
            .args(["json", file, "--set", "a.b=7"])
            .assert()
            .code(code);
    }
    for query in ["a.b[9]", "a..b", "a.b[", "a.b[-9]", "a.b[]", "z.x"] {
        s.cmd().args(["json", "data.json", query]).assert().code(2);
    }
}

#[test]
fn json_mutation_preserves_order_indentation_encoding_and_no_partial_write() {
    let s = Sandbox::new();
    s.write(
        "data.json",
        b"\xef\xbb\xbf{\r\n    \"z\": 1,\r\n    \"a\": [1, 2]\r\n}\r\n",
    );
    s.output(&["json", "data.json", "--set", "z=false"]);
    s.output(&["json", "data.json", "--set", "a[0]=word"]);
    s.output(&["json", "data.json", "--set", "new={\"x\":1}"]);
    s.output(&["json", "data.json", "--delete", "a[1]"]);
    let bytes = fs::read(s.path().join("data.json")).unwrap();
    assert!(bytes.starts_with(b"\xef\xbb\xbf"));
    let text = std::str::from_utf8(&bytes[3..]).unwrap();
    assert!(text.contains("\r\n    \"z\": false,"));
    assert!(text.find("\"z\"").unwrap() < text.find("\"a\"").unwrap());
    assert!(text.find("\"a\"").unwrap() < text.find("\"new\"").unwrap());
    for args in [
        ["--set", "missing.child=1"],
        ["--delete", "absent"],
        ["--set", "a[10]=2"],
    ] {
        s.cmd()
            .args(["json", "data.json", args[0], args[1]])
            .assert()
            .code(2);
        assert_eq!(fs::read(s.path().join("data.json")).unwrap(), bytes);
    }
    s.output(&["json", "data.json", "--delete", "z"]);
    assert_eq!(s.output(&["json", "data.json", "--keys"]), "a\nnew\n");
}

// Invoked in a child test process to exercise portable output, exit and timeout handling.
#[test]
fn process_fixture() {
    let Ok(mode) = std::env::var("BYKIT_TEST_CHILD") else {
        return;
    };
    println!("noise start");
    for _ in 0..20 {
        println!("quiet output");
    }
    println!("before context\nERROR deliberate failure\nafter context");
    eprintln!("stderr captured");
    if mode == "bulk" {
        for _ in 0..5000 {
            println!("ERROR bulk diagnostic with long context");
        }
    }
    if mode == "toolchains" {
        for index in 0..250 {
            println!("✔ case {index} handles error handling path (0.02ms)");
            println!("ok {index} - error handling returns default");
        }
        println!("  0 failed, no errors, no failures in suite 3");
        println!("✖ parses invoice total (1.25ms)");
        println!("  AssertionError [ERR_ASSERTION]: Expected values to be strictly deep-equal:");
        for index in 0..100 {
            println!("warn: retrying request {index} after error handling fallback");
        }
        println!("Error: cannot open config file settings.json");
        println!("    at load (generic.js:4:24)");
        for index in 0..20 {
            println!("filler {index}");
        }
    }
    if mode == "buried" {
        for index in 0..400 {
            println!(
                "checked src/features/sessions/ui/SessionErrorNotice{index}.tsx: error handling ok"
            );
        }
        println!("src/model/settings.ts: file-lines 2735 > 2733 (baseline 2683 + 50 tolerated)");
        for index in 0..400 {
            println!("Test types: 1328 baselined errors in 413 files, 0 regressions ({index})");
        }
        println!(
            "    {{\n      \"name\": \"structure ratchet (6)\",\n      \"exitCode\": 1,\n    }}"
        );
        for index in 0..20 {
            println!("filler {index}");
        }
    }
    if mode.starts_with("folded-") {
        let fails = [75, 150, 225];
        for index in 0..300 {
            let failing = mode == "folded-many" || fails.contains(&index);
            if !failing {
                println!("  ok  tests/unit/case_{index}.test.ts > handles input {index} (3 ms)");
                continue;
            }
            println!("FAIL tests/unit/case_{index}.test.ts > handles input {index}");
            match (mode.as_str(), index) {
                ("folded-different", 150) => {
                    println!("  TypeError: Cannot read properties of undefined (reading 'id')")
                }
                ("folded-different", 225) => println!("  Error: Test timed out in 5000ms."),
                _ => println!("  AssertionError: expected {index} to equal {}", index + 1),
            }
        }
        for index in 0..10 {
            println!("filler {index}");
        }
    }
    if mode == "timeout" {
        std::thread::sleep(std::time::Duration::from_secs(10));
    }
    if mode == "fail" {
        std::process::exit(7);
    }
    // Text that would match stats families, then the timeout code without any deadline.
    if mode == "exit124" {
        println!("syntax error near token; request timed out; no such table");
        std::process::exit(124);
    }
}

fn fixture() -> Vec<String> {
    vec![
        std::env::current_exe()
            .unwrap()
            .to_string_lossy()
            .into_owned(),
        "--exact".into(),
        "process_fixture".into(),
        "--nocapture".into(),
    ]
}

#[test]
fn run_full_log_relevant_context_and_exit_passthrough() {
    let s = Sandbox::new();
    let output = s
        .cmd()
        .env("BYKIT_TEST_CHILD", "fail")
        .args(["run", "--"])
        .args(fixture())
        .assert()
        .code(7)
        .get_output()
        .stderr
        .clone();
    let text = String::from_utf8(output).unwrap();
    assert!(
        text.contains("before context\nERROR deliberate failure\nafter context"),
        "{text}"
    );
    assert!(!text.contains("noise start"));
    assert!(text.contains("exit: 7"));
    let path = text
        .lines()
        .find_map(|line| line.strip_prefix("log: "))
        .unwrap();
    let log = fs::read_to_string(path).unwrap();
    assert!(log.contains("noise start"));
    assert!(log.contains("stderr captured"));
    let json = s
        .cmd()
        .env("BYKIT_TEST_CHILD", "ok")
        .args(["run", "--json", "--"])
        .args(fixture())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let value: Value = serde_json::from_slice(&json).unwrap();
    assert!(value["output"].as_str().unwrap().contains("exit: 0"));
}

#[test]
fn check_default_named_unknown_and_timeout() {
    let s = Sandbox::new();
    s.write(
        "bykit.json",
        json!({"checks": {"changed": fixture(), "custom": fixture()}}).to_string(),
    );
    let text = s.output(&["check"]);
    assert!(text.contains("exit: 0"));
    let text = s.output(&["check", "custom"]);
    assert!(!text.contains("unknown config"));
    s.cmd()
        .env("BYKIT_TEST_CHILD", "fail")
        .args(["check", "custom"])
        .assert()
        .code(7);
    s.cmd().args(["check", "absent"]).assert().code(2);
    let output = s
        .cmd()
        .env("BYKIT_TEST_CHILD", "timeout")
        .args(["check", "--timeout", "1"])
        .assert()
        .code(124)
        .get_output()
        .stderr
        .clone();
    assert!(String::from_utf8_lossy(&output).contains("deadline exceeded"));
    s.cmd()
        .args(["run", "--timeout", "0", "--"])
        .args(fixture())
        .assert()
        .code(2);
    s.cmd()
        .args(["run", "--", "bykit-command-does-not-exist"])
        .assert()
        .code(1);
}

#[test]
fn only_a_deadline_kill_is_a_timeout_and_child_output_never_sets_the_reason() {
    let s = Sandbox::new();
    s.write(
        "bykit.json",
        json!({"checks": {"changed": fixture()}}).to_string(),
    );
    // A command that exits 124 by itself: plain exit line, no deadline notice or hint.
    let output = s
        .cmd()
        .env("BYKIT_TEST_CHILD", "exit124")
        .arg("run")
        .arg("--")
        .args(fixture())
        .assert()
        .code(124)
        .get_output()
        .stderr
        .clone();
    let text = String::from_utf8_lossy(&output);
    assert!(text.trim_end().ends_with("exit: 124"), "{text}");
    assert!(!text.contains("deadline exceeded"), "{text}");
    assert!(!text.contains("was killed"), "{text}");
    s.cmd()
        .env("BYKIT_TEST_CHILD", "fail")
        .args(["check"])
        .assert()
        .code(7);
    let output = s
        .cmd()
        .env("BYKIT_TEST_CHILD", "timeout")
        .args(["run", "--timeout", "1", "--"])
        .args(fixture())
        .assert()
        .code(124)
        .get_output()
        .stderr
        .clone();
    let text = String::from_utf8_lossy(&output);
    assert!(text.contains("exit: 124 (deadline exceeded)\ntimed out after 1s and was killed"));
    // bykit's own input errors are still classified by their text.
    s.cmd().args(["check", "absent"]).assert().code(2);
    s.cmd().args(["run", "--", ""]).assert().code(2);
    let rows: Vec<serde_json::Value> = fs::read_to_string(s.home.path().join("bykit/stats.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let got: Vec<(&str, i64, &str)> = rows
        .iter()
        .map(|row| {
            (
                row["cmd"].as_str().unwrap(),
                row["exit"].as_i64().unwrap(),
                row["reason"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            ("run", 124, "command_failed"),
            ("check", 7, "command_failed"),
            ("run", 124, "timeout"),
            ("check", 2, "not_found"),
            ("run", 2, "usage"),
        ]
    );
}

#[test]
fn run_large_output_budget_keeps_log_and_valid_json() {
    let s = Sandbox::new();
    let output = s
        .cmd()
        .env("BYKIT_TEST_CHILD", "bulk")
        .args(["run", "--budget", "300", "--json", "--"])
        .args(fixture())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(String::from_utf8_lossy(&output).chars().count() <= 300);
    let value: Value = serde_json::from_slice(&output).unwrap();
    let text = value["output"].as_str().unwrap();
    let path = text
        .lines()
        .find_map(|line| line.strip_prefix("log: "))
        .unwrap();
    assert!(text.contains("exit: 0"));
    let log = fs::read_to_string(path).unwrap();
    assert_eq!(log.matches("ERROR bulk diagnostic").count(), 5000);
}

#[test]
fn run_surfaces_a_buried_failure_before_incidental_mentions() {
    let s = Sandbox::new();
    let output = s
        .cmd()
        .env("BYKIT_TEST_CHILD", "buried")
        .args(["run", "--budget", "1500", "--"])
        .args(fixture())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).unwrap();
    assert!(text.contains("(baseline 2683 + 50 tolerated)"), "{text}");
    assert!(
        text.contains("\"name\": \"structure ratchet (6)\""),
        "{text}"
    );
    assert!(text.contains("\"exitCode\": 1"), "{text}");
    // Only as the context lines right after the strong hit, never as hits of their own.
    assert!(text.matches("0 regressions").count() <= 6, "{text}");
}

#[test]
fn run_ignores_passing_test_names_and_shows_each_toolchain_failure() {
    let s = Sandbox::new();
    let output = s
        .cmd()
        .env("BYKIT_TEST_CHILD", "toolchains")
        .args(["run", "--budget", "1500", "--"])
        .args(fixture())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).unwrap();
    assert!(text.contains("✖ parses invoice total"), "{text}");
    assert!(text.contains("AssertionError [ERR_ASSERTION]"), "{text}");
    assert!(
        text.contains("Error: cannot open config file settings.json"),
        "{text}"
    );
    assert!(text.contains("at load (generic.js:4:24)"), "{text}");
    // Passing lines appear at most as the context right before a failure, never as hits.
    assert!(!text.contains("handles error handling path"), "{text}");
    assert!(text.matches("returns default").count() <= 1, "{text}");
    // Six lines after the assertion and two before the `Error:` line; none as hits.
    assert!(
        text.matches("after error handling fallback").count() <= 8,
        "{text}"
    );
}

#[test]
fn run_folds_similar_failures_without_hiding_their_names() {
    let s = Sandbox::new();
    let run = |mode: &str| {
        let output = s
            .cmd()
            .env("BYKIT_TEST_CHILD", mode)
            .args(["run", "--"])
            .args(fixture())
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        String::from_utf8(output).unwrap()
    };
    for mode in ["folded-different", "folded-similar"] {
        let text = run(mode);
        for index in [75, 150, 225] {
            assert!(
                text.contains(&format!("FAIL tests/unit/case_{index}.test.ts")),
                "{text}"
            );
        }
        // All three print, so no count is added.
        assert!(!text.contains("similar"), "{text}");
    }
    let text = run("folded-different");
    for message in [
        "AssertionError: expected 75 to equal 76",
        "TypeError: Cannot read properties of undefined (reading 'id')",
        "Error: Test timed out in 5000ms.",
    ] {
        assert!(text.contains(message), "{text}");
    }
    let text = run("folded-similar");
    for message in ["75 to equal 76", "150 to equal 151", "225 to equal 226"] {
        assert!(text.contains(message), "{text}");
    }
    // Hundreds of similar failures stay bounded: a few shown, the rest counted.
    let text = run("folded-many");
    assert!(
        text.contains("handles input 0  (×300 similar, 294 more in log)"),
        "{text}"
    );
    assert!(text.contains("FAIL tests/unit/case_5.test.ts"), "{text}");
    assert!(!text.contains("FAIL tests/unit/case_6.test.ts"), "{text}");
    assert!(text.len() < 2000, "{}: {text}", text.len());
}

#[test]
fn run_keeps_final_summary_when_errors_overflow_budget() {
    let s = Sandbox::new();
    let output = s
        .cmd()
        .env("BYKIT_TEST_CHILD", "bulk")
        .args(["run", "--budget", "1500", "--"])
        .args(fixture())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).unwrap();
    // Identical diagnostics collapse into one line with their count (the last few are
    // shown again as the tail).
    assert!(
        text.contains("ERROR bulk diagnostic with long context  (×4996 similar)"),
        "{text}"
    );
    assert!(text.contains("… last lines:"), "{text}");
    assert!(text.contains("test result: ok"), "{text}");
    assert!(text.contains("exit: 0"), "{text}");
}

#[test]
fn json_compact_jsonc_mutation_and_root_array() {
    let s = Sandbox::new();
    s.write("data.jsonc", "// comment\n{\"z\":1,\"a\":2,}");
    s.output(&["json", "data.jsonc", "--set", "a=3"]);
    assert_eq!(
        fs::read_to_string(s.path().join("data.jsonc")).unwrap(),
        "{\"z\":1,\"a\":3}"
    );
    s.write("array.json", "[{\"a\":1}]");
    assert_eq!(s.output(&["json", "array.json", "[0].a"]), "1\n");
    s.output(&["json", "array.json", "--delete", "[0]"]);
    assert_eq!(s.output(&["json", "array.json"]), "[]\n");
    s.cmd()
        .args(["json", "array.json", "--delete", ""])
        .assert()
        .code(2);
}

#[test]
fn run_all_prints_whole_output_and_rejects_page() {
    let s = Sandbox::new();
    let output = s
        .cmd()
        .env("BYKIT_TEST_CHILD", "bulk")
        .args(["run", "--all", "--"])
        .args(fixture())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).unwrap();
    assert!(text.starts_with('~'));
    assert_eq!(text.matches("ERROR bulk diagnostic").count(), 5000);
    assert!(text.contains("test result: ok"));
    assert!(text.trim_end().ends_with("exit: 0"));
    s.cmd()
        .env("BYKIT_TEST_CHILD", "bulk")
        .args(["run", "--all", "--page", "2", "--"])
        .args(fixture())
        .assert()
        .code(2);
    s.cmd()
        .env("BYKIT_TEST_CHILD", "bulk")
        .args(["run", "--page", "2", "--"])
        .args(fixture())
        .assert()
        .code(2);
}
