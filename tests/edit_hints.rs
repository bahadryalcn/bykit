//! Failure reporting of `bykit edit`: every failed edit in one reply, labelled, with hints
//! precise enough to fix the plan without reading the file again.
use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::{json, Value};
use std::fs;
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
    fn write(&self, path: &str, value: &str) {
        fs::write(self.root.path().join(path), value).unwrap();
    }
    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.path().join(path)).unwrap()
    }
    /// Runs the plan and returns (exit code, stdout + stderr).
    fn edit(&self, plan: Value) -> (i32, String) {
        let output = cargo_bin_cmd!("bykit")
            .current_dir(self.root.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .arg("edit")
            .write_stdin(plan.to_string())
            .output()
            .unwrap();
        (
            output.status.code().unwrap_or(-1),
            format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ),
        )
    }
}

#[test]
fn every_failed_edit_is_reported_once_with_its_label_and_nothing_is_written() {
    let s = Sandbox::new();
    s.write("a.ts", "alpha\nbeta\ngamma\n");
    let (code, text) = s.edit(json!({"edits":[
        {"path":"a.ts","old":"alpha","new":"A"},
        {"path":"a.ts","old":"absent one","new":"x"},
        {"path":"a.ts","changes":[{"old":"beta","new":"B"},{"old":"absent two","new":"y"}]}
    ]}));
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("2 of 4 edits failed; nothing was written"),
        "{text}"
    );
    assert!(
        text.contains("edit 2: a.ts: anchor matched 0 times"),
        "{text}"
    );
    assert!(
        text.contains("edit 3, change 2: a.ts: anchor matched 0 times"),
        "{text}"
    );
    assert!(!text.contains("edit 1:"), "{text}");
    assert_eq!(s.read("a.ts"), "alpha\nbeta\ngamma\n");
}

#[test]
fn a_single_edit_plan_keeps_the_unlabelled_message() {
    let s = Sandbox::new();
    s.write("a.ts", "alpha\n");
    let (code, text) = s.edit(json!({"edits":[{"path":"a.ts","old":"zzz","new":"x"}]}));
    assert_eq!(code, 2);
    assert!(
        text.starts_with("error: a.ts: anchor matched 0 times"),
        "{text}"
    );
}

#[test]
fn several_matches_name_their_lines() {
    let s = Sandbox::new();
    s.write("a.ts", "one\ntwo\none\nthree\none\n");
    let (code, text) = s.edit(json!({"edits":[{"path":"a.ts","old":"one","new":"1"}]}));
    assert_eq!(code, 2);
    assert!(
        text.contains("anchor matched 3 times (lines 1, 3 and 5)"),
        "{text}"
    );
    assert!(text.contains("use \"lines\""), "{text}");
    let (_, text) = s.edit(json!({"edits":[{"path":"a.ts","from":"one","to":"three","new":"x"}]}));
    assert!(
        text.contains("from matched 3 times (lines 1, 3 and 5)"),
        "{text}"
    );
}

#[test]
fn leading_blank_lines_no_longer_hide_the_hint() {
    let s = Sandbox::new();
    s.write("a.ts", "a\n\n  foo();\n  bar();\n");
    let (_, text) =
        s.edit(json!({"edits":[{"path":"a.ts","old":"\n  foo();\n  baz();","new":"z"}]}));
    assert!(
        text.contains("first line found at line 3, but anchor line 3 differs: \"  baz();\"; the file has \"  bar();\""),
        "{text}"
    );
    s.write("b.ts", "a\n  foo();\n");
    let (_, text) = s.edit(json!({"edits":[{"path":"b.ts","old":"\n\n  foo();","new":"z"}]}));
    assert!(
        text.contains("matches from line 2 without its 2 leading blank line(s)"),
        "{text}"
    );
    let (_, text) = s.edit(json!({"edits":[{"path":"b.ts","old":"\n \n","new":"z"}]}));
    assert!(text.contains("old has only blank lines"), "{text}");
}

#[test]
fn an_absent_first_line_points_at_the_closest_line() {
    let s = Sandbox::new();
    s.write(
        "a.ts",
        "import x from \"x\";\n\nconst value = compute(first, second);\nexport default value;\n",
    );
    let (_, text) = s.edit(
        json!({"edits":[{"path":"a.ts","old":"const valeu = compute(first, second);","new":"z"}]}),
    );
    assert!(
        text.contains("its first line is not in the file; closest is line 3: \"const value = compute(first, second);\""),
        "{text}"
    );
    let (_, text) = s
        .edit(json!({"edits":[{"path":"a.ts","old":"completely unrelated words here","new":"z"}]}));
    assert!(text.contains("its first line is not in the file"), "{text}");
    assert!(!text.contains("closest"), "{text}");
}

#[test]
fn whitespace_differences_are_named_precisely() {
    let s = Sandbox::new();
    s.write("a.ts", "start\n  foo();\n\tbar();\n");
    let (_, text) = s.edit(json!({"edits":[{"path":"a.ts","old":"  foo(); ","new":"z"}]}));
    assert!(
        text.contains("differs only in trailing whitespace (line 2)"),
        "{text}"
    );
    let (_, text) = s.edit(json!({"edits":[{"path":"a.ts","old":"    bar();","new":"z"}]}));
    assert!(
        text.contains("differs only in indentation (tabs versus spaces) (line 3)"),
        "{text}"
    );
    let (_, text) = s.edit(json!({"edits":[{"path":"a.ts","old":"      foo();","new":"z"}]}));
    assert!(
        text.contains("differs only in indentation (line 2)"),
        "{text}"
    );
}

#[test]
fn changes_accept_block_and_line_forms() {
    let s = Sandbox::new();
    s.write("a.ts", "head\nfunction f() {\n  old();\n}\nmiddle\ntail\n");
    let (code, text) = s.edit(json!({"edits":[{"path":"a.ts","changes":[
        {"from":"function f() {","to":"\n}\n","new":"function f() {}\n"},
        {"lines":"1:1","new":"HEAD"},
        {"old":"tail","new":"TAIL"}
    ]}]}));
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "HEAD\nfunction f() {}\nmiddle\nTAIL\n");
}

#[test]
fn a_crlf_anchor_matches_a_lf_file() {
    let s = Sandbox::new();
    s.write("a.ts", "one\ntwo\nthree\n");
    let (code, text) = s.edit(json!({"edits":[{"path":"a.ts","old":"one\r\ntwo","new":"1\r\n2"}]}));
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "1\n2\nthree\n");
}

#[test]
fn a_missing_to_reports_file_line_numbers() {
    let s = Sandbox::new();
    s.write("a.ts", "one\ntwo\nstart\nmiddle\nlast thing here\n");
    let (_, text) =
        s.edit(json!({"edits":[{"path":"a.ts","from":"start","to":"last thing hare","new":"x"}]}));
    assert!(
        text.contains("to not found after from (from is at line 3)"),
        "{text}"
    );
    assert!(text.contains("closest is line 5"), "{text}");
}
