//! Edge cases of `edit` (overlapping matches, where the new text already is), `find` (line
//! ends, invalid UTF-8, unreadable paths, context) and `read` (where blocks and sections end).
use assert_cmd::{cargo::cargo_bin_cmd, Command};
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
    fn write(&self, path: &str, text: impl AsRef<[u8]>) {
        let full = self.root.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }
    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.path().join(path)).unwrap()
    }
    fn cmd(&self) -> Command {
        let mut command = cargo_bin_cmd!("bykit");
        command
            .current_dir(self.root.path())
            .env("APPDATA", self.home.path())
            .env_remove("BYKIT_STATS")
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .env_remove("BYKIT_SCAN_DEADLINE_MS");
        command
    }
    /// Runs bykit and returns (exit code, stdout + stderr).
    fn run(&self, args: &[&str]) -> (i32, String) {
        result(self.cmd().args(args))
    }
    fn edit(&self, plan: impl ToString) -> (i32, String) {
        result(self.cmd().arg("edit").write_stdin(plan.to_string()))
    }
    /// The block of `symbol` in `file`, without line numbers.
    fn symbol(&self, file: &str, symbol: &str) -> String {
        let (code, text) = self.run(&["read", file, "--line-numbers", "--symbol", symbol]);
        assert_eq!(code, 0, "{file} {symbol}: {text}");
        text.lines()
            .map(|line| format!("{}\n", line.split_once(": ").unwrap().1))
            .collect()
    }
    /// `block`, followed by other code, must be exactly what `--symbol` shows.
    fn exact(&self, file: &str, symbol: &str, block: &str) {
        self.write(file, format!("{block}\nrest();\n"));
        assert_eq!(self.symbol(file, symbol), block, "{file}");
    }
}

fn result(command: &mut Command) -> (i32, String) {
    let output = command.output().unwrap();
    (
        output.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    )
}

// ---- edit ----

#[test]
fn overlapping_matches_are_not_unique() {
    let s = Sandbox::new();
    let plan = |old: &str| json!({"edits":[{"path":"a.txt","old":old,"new":"x"}]});
    for (text, old, message) in [
        ("aaa\n", "aa", "matched 2 times (lines 1 and 1)"),
        ("\n\n\n", "\n\n", "matched 2 times (lines 1 and 2)"),
        ("éaéaé\n", "éaé", "matched 2 times (lines 1 and 1)"),
        (
            "ab\nab\nab\nab\n",
            "ab\nab\n",
            "matched 3 times (lines 1, 2 and 3)",
        ),
        (
            "x\naaaaaaaa\n",
            "aa",
            "matched 7 times (lines 2, 2, 2, 2 and 2 and 2 more)",
        ),
    ] {
        s.write("a.txt", text);
        let (code, out) = s.edit(plan(old));
        assert_eq!(code, 2, "{old:?}: {out}");
        assert!(out.contains(message), "{old:?}: {out}");
        assert_eq!(s.read("a.txt"), text);
    }
    // One match of a text that could overlap with itself is still unique.
    s.write("a.txt", "abaabab\n");
    assert_eq!(s.edit(plan("abab")).0, 0);
    assert_eq!(s.read("a.txt"), "abax\n");
}

#[test]
fn from_counts_overlapping_matches_and_all_does_not() {
    let s = Sandbox::new();
    s.write("a.txt", "aaa end\n");
    let (code, out) = s.edit(json!({"edits":[
        {"path":"a.txt","from":"aa","to":"end","new":"x"}
    ]}));
    assert_eq!(code, 2, "{out}");
    assert!(
        out.contains("from matched 2 times (lines 1 and 1)"),
        "{out}"
    );
    let (code, out) = s.edit(json!({"edits":[
        {"path":"a.txt","old":"aa","new":"b","all":true}
    ]}));
    assert_eq!(code, 0, "{out}");
    assert_eq!(s.read("a.txt"), "ba end\n");
    // A patch fragment is the same kind of edit.
    s.write("a.txt", "aaa\n");
    let (code, out) = s.edit("*** a.txt\n@@ old\naa\n@@ new\nb\n@@ end\n");
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("matched 2 times"), "{out}");
}

#[test]
fn a_missed_edit_says_where_its_new_text_is() {
    let s = Sandbox::new();
    let text = "one\r\ntwo\r\nlet total = sum(items);\r\n";
    s.write("a.ts", text);
    let plan = |new: &str| json!({"edits":[{"path":"a.ts","old":"let total = 0;","new":new}]});
    let (code, out) = s.edit(plan("\nlet total = sum(items);\n"));
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("anchor matched 0 times; "), "{out}");
    assert!(
        out.trim_end().ends_with("; new text already at line 3"),
        "{out}"
    );
    assert!(!out.contains("applied"), "{out}");
    assert_eq!(s.read("a.ts"), text);
    let (code, out) =
        s.edit("*** a.ts\n@@ old\nlet total = 0;\n@@ new\nlet total = sum(items);\n@@ end\n");
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("; new text already at line 3"), "{out}");

    // Absent, blank or short.
    for new in [
        "let other = sum(items);",
        " \n \n          \n",
        "",
        "sum(items",
    ] {
        let (code, out) = s.edit(plan(new));
        assert_eq!(code, 2, "{new:?}: {out}");
        assert!(!out.contains("new text"), "{new:?}: {out}");
    }
    // More than once.
    s.write("a.ts", "let total = sum(items);\nlet total = sum(items);\n");
    let (code, out) = s.edit(plan("let total = sum(items);"));
    assert_eq!(code, 2, "{out}");
    assert!(!out.contains("new text"), "{out}");

    // The stats reason stays the same.
    let log = fs::read_to_string(
        ["bykit/stats.jsonl", ".local/state/bykit/stats.jsonl"]
            .iter()
            .map(|path| s.home.path().join(path))
            .find(|path| path.exists())
            .expect("stats log"),
    )
    .unwrap();
    for line in log.lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        assert_eq!(row["reason"], "not_found", "{row}");
    }
}

#[test]
fn the_place_of_the_new_text_ignores_earlier_edits_of_the_plan() {
    let s = Sandbox::new();
    let text = "head\nlet total = sum(items);\n";
    s.write("a.ts", text);
    let (code, out) = s.edit(json!({"edits":[
        {"path":"a.ts","old":"head","new":"1\n2\n3"},
        {"path":"a.ts","old":"missing","new":"let total = sum(items);"}
    ]}));
    assert_eq!(code, 2, "{out}");
    assert!(
        out.contains("; new text already at line 2 of the file on disk"),
        "{out}"
    );
    // Text that only an earlier edit would have added is not in the file.
    let (code, out) = s.edit(json!({"edits":[
        {"path":"a.ts","old":"head","new":"const added = true;"},
        {"path":"a.ts","old":"head","new":"const added = true;"}
    ]}));
    assert_eq!(code, 2, "{out}");
    assert!(!out.contains("new text"), "{out}");
    assert_eq!(s.read("a.ts"), text);
}

// ---- find ----

#[test]
fn line_ends_match_before_crlf() {
    let s = Sandbox::new();
    s.write("a.txt", "a foo\r\nfoo b\r\n\r\nfoo;\r\n");
    for (pattern, expected) in [
        ("foo$", "a.txt\n1: a foo\n"),
        ("^$", "a.txt\n3: \n"),
        ("[^;]$", "a.txt\n1: a foo\n2: foo b\n"),
        (r"foo\z", "a.txt\n1: a foo\n"),
        (r"b\r$", "a.txt\n2: foo b\n"),
        (r"b\r?$", "a.txt\n2: foo b\n"),
        ("^foo", "a.txt\n2: foo b\n4: foo;\n"),
    ] {
        assert_eq!(
            s.run(&["find", pattern, "a.txt"]),
            (0, expected.to_owned()),
            "{pattern}"
        );
    }
    assert_eq!(s.run(&["find", r"\s$", "a.txt"]).0, 1);
    assert_eq!(
        s.run(&["find", "foo$", "a.txt", "--count"]),
        (0, "a.txt: 1\n".to_owned())
    );
    assert_eq!(
        s.run(&["find", "foo$", "a.txt", "--files"]),
        (0, "a.txt\n".to_owned())
    );
}

#[test]
fn line_ends_in_lf_files_are_unchanged() {
    let s = Sandbox::new();
    // A `\r` inside a line is an ordinary character.
    s.write("a.txt", "foo\nfoo\rbar\n\nlast");
    for (pattern, expected) in [
        ("foo$", "a.txt\n1: foo\n"),
        ("foo.bar$", "a.txt\n2: foo\rbar\n"),
        ("^$", "a.txt\n3: \n"),
        ("last$", "a.txt\n4: last\n"),
    ] {
        assert_eq!(
            s.run(&["find", pattern, "a.txt"]),
            (0, expected.to_owned()),
            "{pattern}"
        );
    }
    s.write("b.txt", "cost $5\n");
    assert_eq!(
        s.run(&["find", "$5", "b.txt", "-F"]),
        (0, "b.txt\n1: cost $5\n".to_owned())
    );
}

#[test]
fn the_window_of_a_long_crlf_line_is_on_the_match() {
    let s = Sandbox::new();
    s.write("a.txt", format!("foo {}foo\r\n", "x".repeat(500)));
    let (code, out) = s.run(&["find", "foo$", "a.txt", "--chars", "30"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("a.txt\n1: (col 495) …xxxxxxxxxxfoo\n"),
        "{out}"
    );
    assert!(!out.contains('\r'), "{out:?}");
}

#[test]
fn a_pattern_that_needs_a_line_break_is_an_error() {
    let s = Sandbox::new();
    s.write("a.txt", "foo bar\nbar\n");
    for args in [
        &[r"foo\nbar"][..],
        &[r"foo.*\r?\n\s*bar"],
        &[r"(?i)FOO\x0Abar"],
        &[r"foo\x{a}"],
        &[r"foo\u000Abar"],
        &[r"(a\n|b\nc)+x"],
        &[r"foo\n{2,}?bar"],
        &[r"[]\[]?(?:\n)"],
        &["foo\nbar"],
        &["foo\nbar", "-F"],
        &["foo\nbar", "--count"],
    ] {
        let (code, out) = s.run(&[&["find"], args].concat());
        assert_eq!(code, 2, "{args:?}: {out}");
        assert!(out.contains("needs a line break"), "{args:?}: {out}");
    }
    for pattern in [
        r"foo\s+bar",
        r"foo[^x]bar",
        r"foo\n?",
        r"foo\n*",
        r"foo\n{0,2}",
        r"foo\n+?? bar",
        r"foo(\n|$| )",
        r"foo|a\nb",
        r"(?:\nx)?foo",
        r"foo[ \n]bar",
        "(?x) foo \n \\s bar",
    ] {
        let (code, out) = s.run(&["find", pattern, "a.txt"]);
        assert_eq!(code, 0, "{pattern:?}: {out}");
        assert!(out.contains("a.txt\n1: foo bar\n"), "{pattern:?}: {out}");
    }
    // An escaped backslash before an `n` is no line break; neither is `\n` with -F.
    s.write("b.txt", "a\\nb\n");
    for args in [&[r"a\\nb"][..], &[r"a\nb", "-F"]] {
        let (code, out) = s.run(&[&["find"], args, &["--files"]].concat());
        assert_eq!((code, out.as_str()), (0, "b.txt\n"), "{args:?}");
    }
    // Not a regular expression: the text itself is searched, and is not there.
    assert_eq!(s.run(&["find", r"(foo\n"]).0, 1);
}

#[test]
fn invalid_utf8_is_shown_lossily() {
    let s = Sandbox::new();
    s.write("a.txt", b"caf\xe9 needle\n\xff\nneedle\n");
    s.write("b.txt", "needle\n");
    assert_eq!(
        s.run(&["find", "needle", "-C", "1"]),
        (
            0,
            "a.txt\n1: caf\u{fffd} needle\n2- \u{fffd}\n3: needle\nb.txt\n1: needle\n".to_owned()
        )
    );
    // The window counts the characters that are shown.
    let long = [&b"\xff".repeat(50)[..], &b"x".repeat(450)[..], b"needle\n"].concat();
    s.write("a.txt", long);
    let (code, out) = s.run(&["find", "needle", "a.txt", "--chars", "30"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("a.txt\n1: (col 491) …xxxxxxxxxxneedle\n"),
        "{out}"
    );
}

#[cfg(unix)]
mod unreadable {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn mode(s: &Sandbox, path: &str, mode: u32) {
        let full = s.root.path().join(path);
        fs::set_permissions(full, fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn unreadable_paths_are_skipped_and_reported_everywhere() {
        let s = Sandbox::new();
        s.write("b/secret.txt", "needle\n");
        s.write("closed/inner.txt", "needle\n");
        for n in 0..20 {
            s.write(&format!("open/{n:02}.txt"), "needle\n");
        }
        mode(&s, "b/secret.txt", 0);
        mode(&s, "closed", 0);
        // Root can read them anyway.
        let blocked = fs::read(s.root.path().join("b/secret.txt")).is_err()
            && fs::read_dir(s.root.path().join("closed")).is_err();
        if blocked {
            check(&s);
        }
        // So that the directory can be deleted.
        mode(&s, "closed", 0o755);
    }

    const NONE: &[&str] = &[];

    fn check(s: &Sandbox) {
        let note = "skipped 2 unreadable paths, e.g. b/secret.txt: Permission denied";
        for mode in [NONE, &["--files"], &["--count"]] {
            let args = [&["find", "needle"], mode].concat();
            let (code, out) = s.run(&args);
            assert_eq!(code, 0, "{args:?}: {out}");
            assert!(out.contains("open/19.txt"), "{args:?}: {out}");
            assert!(out.contains(note), "{args:?}: {out}");
            let small = [&args[..], &["--budget", "300"]].concat();
            for page in ["1", "2"] {
                let (code, out) = s.run(&[&small[..], &["--page", page]].concat());
                assert_eq!(code, 0, "{small:?} {page}: {out}");
                assert!(out.contains(note), "{small:?} {page}: {out}");
            }
            let (code, out) = s.run(&[&args[..], &["--all"]].concat());
            assert_eq!(code, 0, "{args:?}: {out}");
            let line = out.lines().nth(1).unwrap();
            assert!(line.starts_with(&format!("({note}")), "{args:?}: {out}");
            for all in [&["--json"][..], &["--json", "--all"]] {
                let (code, out) = s.run(&[&args[..], all].concat());
                let value: Value = serde_json::from_str(&out).unwrap();
                assert_eq!((code, &value["partial"]), (0, &json!(true)), "{out}");
                assert_eq!(value["total"], 20, "{out}");
                assert!(value["output"].as_str().unwrap().contains(note), "{out}");
            }
        }

        // Nothing found is not a complete answer.
        for all in [NONE, &["--all"]] {
            let (code, out) = s.run(&[&["find", "absent"], all].concat());
            assert_eq!(code, 1, "{out}");
            assert!(out.contains("no matches"), "{out}");
            assert!(out.contains(note), "{out}");
        }
        let (code, out) = s.run(&["find", "absent", "--json"]);
        let value: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((code, &value["partial"]), (1, &json!(true)), "{out}");
        assert_eq!(
            s.run(&["find", "absent", "open"]),
            (1, "no matches\n".into())
        );
        assert_eq!(s.run(&["find", "needle", "missing"]).0, 2);

        // `replace` must not write after an incomplete walk.
        let (code, out) = s.run(&["replace", "needle", "pin", "--apply"]);
        assert_ne!(code, 0, "{out}");
        assert_eq!(s.read("open/00.txt"), "needle\n");
    }
}

#[test]
fn no_matches_in_a_stopped_scan_is_partial() {
    let s = Sandbox::new();
    for n in 0..100 {
        s.write(&format!("{n:03}.txt"), "text\n");
    }
    let (code, out) = result(
        s.cmd()
            .env("BYKIT_SCAN_DEADLINE_MS", "0")
            .args(["find", "absent"]),
    );
    assert_eq!(code, 1, "{out}");
    assert!(out.starts_with("no matches\npage 1/≥1"), "{out}");
    assert!(out.contains("scan stopped after 0s"), "{out}");
    let (code, out) = s.run(&["find", "absent", "--json"]);
    let value: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, value.get("partial")), (1, None), "{out}");
}

#[test]
fn context_lines_are_merged_and_separated() {
    let s = Sandbox::new();
    let text: String = (1..=14)
        .map(|n| match n {
            2 | 5 | 11 => format!("hit {n}\n"),
            _ => format!("line {n}\n"),
        })
        .collect();
    s.write("a.txt", &text);
    s.write("b.txt", "hit\n");
    let expected = "a.txt
1- line 1
2: hit 2
3- line 3
4- line 4
5: hit 5
6- line 6
--
10- line 10
11: hit 11
12- line 12
b.txt
1: hit
";
    assert_eq!(s.run(&["find", "hit", "-C", "1"]), (0, expected.to_owned()));
    // A pattern with a line end finds its lines in another way; the result is the same.
    s.write("a.txt", text.replace('\n', "\r\n"));
    assert_eq!(
        s.run(&["find", r"^hit( \d+)?$", "--context", "1"]),
        (0, expected.to_owned())
    );
    // Without context there are no separators.
    for args in [&["find", "hit"][..], &["find", "hit", "-C", "0"]] {
        assert_eq!(
            s.run(args),
            (
                0,
                "a.txt\n2: hit 2\n5: hit 5\n11: hit 11\nb.txt\n1: hit\n".to_owned()
            )
        );
    }
    // Only matches count.
    let (code, out) = s.run(&["find", "hit", "-C", "20", "--json"]);
    let value: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, &value["total"]), (0, &json!(4)), "{out}");
    let (_, out) = s.run(&["find", "hit", "-C", "20", "--all"]);
    assert!(out.starts_with("4 matches in 2 files, "), "{out}");
    let args = ["find", "hit", "-C", "2", "--budget", "100", "--page", "2"];
    let (code, out) = s.run(&args);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("4 matches in 2 files"), "{out}");
}

#[test]
fn context_is_checked_and_clipped() {
    let s = Sandbox::new();
    s.write("a.txt", format!("{}\nhit\n", "y".repeat(60)));
    let (code, out) = s.run(&["find", "hit", "-C", "1", "--chars", "20"]);
    assert_eq!(code, 0, "{out}");
    let clipped = format!("1- {}…\n2: hit\n(long lines clipped", "y".repeat(20));
    assert!(out.contains(&clipped), "{out}");
    let (_, out) = s.run(&["find", "hit", "--chars", "20"]);
    assert!(!out.contains("clipped"), "{out}");
    for args in [
        &["-C", "201"][..],
        &["-C", "x"],
        &["--context=-1"],
        &["-C", "1", "--files"],
        &["-C", "1", "--count"],
    ] {
        let (code, out) = s.run(&[&["find", "hit"], args].concat());
        assert_eq!(code, 2, "{args:?}: {out}");
    }
}

// ---- read ----

#[test]
fn script_blocks_are_not_cut() {
    let s = Sandbox::new();
    for (symbol, block) in [
        (
            "f",
            "export function f(\n  options = {},\n  { a }: { a: string } = {},\n): void {\n  go();\n}\n",
        ),
        (
            "g",
            "function g(id: string): { a: string } {\n  return { a: id };\n}\n",
        ),
        (
            "h",
            "function h(): {\n  a: string;\n} {\n  return x;\n}\n",
        ),
        (
            "p",
            "async function p<\n  T = {},\n>(a: T): Promise<{ a: T }> {\n  return { a };\n}\n",
        ),
        (
            "U",
            "export type U =\n  | { kind: 'a' }\n  | { kind: 'b' }\n  // a comment {\n  | { kind: 'c' };\n",
        ),
        ("V", "type V = { a: 1 }\n  | { b: 2 }\n"),
        (
            "list",
            "const list: Item[] = [\n  { a: 1 },\n  { a: 2 },\n];\n",
        ),
        ("bare", "const bare = [\n  { a: 1 },\n  { a: 2 },\n]\n"),
        (
            "map",
            "export const map = {\n  a: {},\n  b: { c: 1 },\n} as const satisfies Map;\n",
        ),
        ("chain", "const chain = make({\n  a: 1,\n})\n  .then((x) => {\n    go(x);\n  });\n"),
        ("arrow", "const arrow = (a: A = {}): B =>\n  make({ a });\n"),
        ("early", "const early = async () => {\n  go({});\n};\n"),
        ("one", "const one = { a: 1 };\n"),
        ("Alias", "type Alias = string;\n"),
        (
            "Box",
            "class Box extends mixin({}) {\n  a = {};\n  run() {}\n}\n",
        ),
    ] {
        s.exact("a.ts", symbol, block);
    }
}

#[test]
fn script_text_is_not_code() {
    let s = Sandbox::new();
    for block in [
        "function f() {\n  // }\n  /* } */\n  a('}', \"\\\"}\", '\\'}');\n  go();\n}\n",
        "function f() {\n  a(`} ${b({ c: `}${d}` })} \\` }`);\n  go();\n}\n",
        "function f() {\n  a(/[/}]\\/}/g, b / c);\n  return /}/;\n}\n",
        "function f() {\n  const half = (a) / 2, rest = a / b / c; // }\n  go();\n}\n",
        "const f = `\nconst inner = 1;\n}\n`;\n",
    ] {
        s.exact("a.ts", "f", block);
    }
    s.exact(
        "a.jsx",
        "View",
        "function View() {\n  return (\n    <p title=\"}\">\n      it's {a}, don't http://x.y/ <br /> {b}\n    </p>\n  );\n}\n",
    );
}

#[test]
fn rust_blocks_are_not_cut() {
    let s = Sandbox::new();
    for block in [
        "fn f<'a>(x: &'a str) -> char {\n    let c = ('}', '\\'', '\\u{7d}', b'{', 'é');\n    'outer: loop {\n        break 'outer;\n    }\n    c.0\n}\n",
        "fn f() {\n    /* } /* } */ } */\n    let a = r#\"} \" }\"#;\n    let b = br\"\\\";\n    let c = \"}\n} \\\" }\";\n    let r#type = a;\n}\n",
        "pub fn f(\n    a: [u8; { 1 + 1 }],\n) -> Foo<{ N }>\nwhere\n    T: Fn() -> bool,\n{\n    go();\n}\n",
        "const f: &[Item] = &[\n    Item { a: 1 },\n    Item { a: 2 },\n];\n",
        "static f: Item = Item {\n    a: 1,\n}\n.build();\n",
        "struct f(u8);\n",
        "struct f {\n    a: u8,\n}\n",
    ] {
        s.exact("a.rs", "f", block);
    }
    let block = "impl<T> Tr<Cfg<{ N }>>\n    for Thing<T>\n{\n    fn go() {}\n}\n";
    s.exact("a.rs", "Tr", block);
}

#[test]
fn an_unclear_block_goes_up_to_the_next_declaration() {
    let s = Sandbox::new();
    let first = "function f() {\n  a(]);\n}\nrest();\n";
    s.write("a.ts", format!("{first}function next() {{}}\n"));
    assert_eq!(s.symbol("a.ts", "f"), first);
    let first = "function f() {\n  a({);\n}\nrest();\n";
    s.write("a.ts", format!("{first}function next() {{}}\n"));
    assert_eq!(s.symbol("a.ts", "f"), first);
}

#[test]
fn members_end_where_they_did() {
    let s = Sandbox::new();
    s.write(
        "a.ts",
        "export interface Api {
  a: { b: string },
  // about c
  c(x: number): void
}

class Box {
  x = {}
  run(a = {}): { b: string } {
    return { b: '}' };
  }

  // about get
  get(id: string): string;
  get(id: number): string;
  get(id: unknown) {
    return '';
  }
}
",
    );
    for (symbol, block) in [
        ("Api.a", "  a: { b: string },\n"),
        ("Api.c", "  c(x: number): void\n"),
        ("Box.x", "  x = {}\n"),
        (
            "Box.run",
            "  run(a = {}): { b: string } {\n    return { b: '}' };\n  }\n",
        ),
        (
            "Box.get",
            "  get(id: string): string;\n  get(id: number): string;\n  get(id: unknown) {\n    return '';\n  }\n",
        ),
    ] {
        assert_eq!(s.symbol("a.ts", symbol), block, "{symbol}");
    }
    s.write(
        "a.py",
        "def first():\n    return {}\n\n\ndef second():\n    pass\n",
    );
    assert_eq!(s.symbol("a.py", "first"), "def first():\n    return {}\n");
}

#[test]
fn fenced_lines_are_not_headings() {
    let s = Sandbox::new();
    let section = "## Setup
```sh
# install
~~~
``` not a closing fence
```
   ~~~~ `info`
# more
~~~
# and more
~~~~~
### Details
``` a`b ```
    ```
text
";
    s.write(
        "a.md",
        format!("# Top\n{section}## Usage\n```\n# open to the end\n## here\n"),
    );
    let (code, out) = s.run(&["read", "a.md", "--outline"]);
    assert_eq!(
        (code, out.as_str()),
        (0, "1: # Top\n2: ## Setup\n13: ### Details\n17: ## Usage\n")
    );
    assert_eq!(s.symbol("a.md", "Setup"), section);
    assert_eq!(
        s.symbol("a.md", "Details"),
        "### Details\n``` a`b ```\n    ```\ntext\n"
    );
    assert_eq!(
        s.symbol("a.md", "Usage"),
        "## Usage\n```\n# open to the end\n## here\n"
    );
}

#[test]
fn project_symbol_finds_declarations_and_refuses_ambiguous_bodies() {
    let s = Sandbox::new();
    s.write(
        "src/first.ts",
        "// Details\nexport function buildThing() {\n  return 1;\n}\n",
    );
    s.write("src/caller.ts", "buildThing();\n");
    s.write("src/.ignore", "ignored/\n");
    s.write(
        "src/ignored/test.ts",
        "function buildThing() { return 3; }\n",
    );
    let (code, text) = s.run(&["symbol", "buildThing", "src", "--body"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("src/first.ts:2-4 buildThing"), "{text}");
    assert!(text.contains("3:   return 1;"), "{text}");
    assert!(
        !text.contains("ignored") && !text.contains("caller"),
        "{text}"
    );

    s.write(
        "src/second.rs",
        "pub fn buildThing() {\n    do_work();\n}\n",
    );
    let (code, text) = s.run(&["symbol", "buildThing", "src", "--body"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("src/first.ts:2-4 buildThing"), "{text}");
    assert!(text.contains("src/second.rs:1-3 buildThing"), "{text}");
    assert!(
        !text.contains("return 1") && !text.contains("do_work"),
        "{text}"
    );

    let (code, text) = s.run(&["symbol", "missingThing", "src"]);
    assert_eq!(code, 1, "{text}");

    s.write(
        "members.ts",
        "function task() { return 1; }\nclass Worker {\n    task() { return 2; }\n}\n",
    );
    let (code, text) = s.run(&["symbol", "task", "members.ts", "--body"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("members.ts:1-1 task"), "{text}");
    assert!(text.contains("members.ts:3-3 Worker.task"), "{text}");
    assert!(!text.contains("return "), "{text}");

    let (code, text) = s.run(&[
        "symbol",
        "Worker.task",
        "members.ts",
        "missing",
        "--body",
        "--all",
    ]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("members.ts:3-3 Worker.task"), "{text}");
    assert!(text.contains("not searched: missing"), "{text}");
    assert!(!text.contains("return "), "{text}");
}

#[test]
fn project_symbol_accepts_utf16_and_rust_raw_identifiers() {
    let s = Sandbox::new();
    s.write("src/used.rs", "fn used() { item::r#match(); }\n");
    let mut encoded = vec![0xff, 0xfe];
    for unit in "struct Item;\nimpl Item {\n    fn r#match() {\n        do_work();\n    }\n}\n"
        .encode_utf16()
    {
        encoded.extend_from_slice(&unit.to_le_bytes());
    }
    s.write("src/encoded.rs", encoded);
    let (code, text) = s.run(&["symbol", "Item::r#match", "src", "--body"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("src/encoded.rs:3-5 Item.match"), "{text}");
    assert!(text.contains("do_work();"), "{text}");
}
