//! Files with both kinds of line endings, `create` in new directories, deeply nested TOML,
//! broken ignore rules, patterns that need a line break, and an incomplete `--unused-in`.
use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::{json, Value};
use std::{fs, process::Output};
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
        String::from_utf8(fs::read(self.root.path().join(path)).unwrap()).unwrap()
    }
    fn exists(&self, path: &str) -> bool {
        fs::symlink_metadata(self.root.path().join(path)).is_ok()
    }
    /// Runs bykit in `dir` below the root.
    fn cmd(&self, dir: &str) -> Command {
        let mut command = cargo_bin_cmd!("bykit");
        command
            .current_dir(self.root.path().join(dir))
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .env_remove("BYKIT_SCAN_DEADLINE_MS");
        command
    }
    /// The exit code and stdout + stderr.
    fn run(&self, args: &[&str]) -> (i32, String) {
        result(&self.cmd("").args(args).output().unwrap())
    }
    fn edit(&self, plan: impl ToString) -> (i32, String) {
        let mut command = self.cmd("");
        result(
            &command
                .arg("edit")
                .write_stdin(plan.to_string())
                .output()
                .unwrap(),
        )
    }
}

fn result(output: &Output) -> (i32, String) {
    (
        output.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    )
}

const NONE: &[&str] = &[];

// ---- line endings ----

const MIXED: &str = "one\r\ntwo\nthree\r\nfour\nfive";

#[test]
fn every_kind_of_edit_keeps_the_endings_of_other_lines() {
    let s = Sandbox::new();
    for (change, expected) in [
        (
            json!({"old": "two", "new": "2"}),
            "one\r\n2\nthree\r\nfour\nfive",
        ),
        // Text with either ending matches the lines of both kinds.
        (
            json!({"old": "one\ntwo\nthree", "new": "1\n2\n3\n3"}),
            "1\r\n2\n3\r\n3\r\nfour\nfive",
        ),
        (
            json!({"old": "two\r\nthree\r\n", "new": "two\r\nnew\r\nthree\r\n"}),
            "one\r\ntwo\nnew\nthree\r\nfour\nfive",
        ),
        // The line before a removed one is only part of the anchor.
        (
            json!({"old": "one\ntwo", "new": "one"}),
            "one\r\nthree\r\nfour\nfive",
        ),
        (
            json!({"old": "e", "new": "E", "all": true}),
            "onE\r\ntwo\nthrEE\r\nfour\nfivE",
        ),
        (
            json!({"from": "two", "to": "three", "new": "2\n3"}),
            "one\r\n2\n3\r\nfour\nfive",
        ),
        (json!({"lines": "2:3", "new": "x"}), "one\r\nx\nfour\nfive"),
        (
            json!({"append": "six\r\n"}),
            "one\r\ntwo\nthree\r\nfour\nfive\nsix\n",
        ),
        (
            json!({"create": "one\r\ntwo\r\nfour\r\n", "overwrite": true}),
            "one\r\ntwo\nfour\n",
        ),
        (
            json!({"changes": [
                {"old": "one", "new": "1\n1"},
                {"lines": "4:4", "new": ""},
                {"old": "2", "new": "two"},
                {"old": "four", "new": "4"},
            ]}),
            "",
        ),
        (
            json!({"changes": [
                {"old": "one", "new": "1\n1"},
                {"lines": "4:4", "new": ""},
                {"old": "four", "new": "4"},
            ]}),
            "1\r\n1\r\ntwo\n4\nfive",
        ),
    ] {
        s.write("a.txt", MIXED);
        let mut edit = json!({"path": "a.txt"});
        for (key, value) in change.as_object().unwrap() {
            edit[key] = value.clone();
        }
        let (code, out) = s.edit(json!({"edits": [edit]}));
        if expected.is_empty() {
            // One change does not apply, so nothing is written.
            assert_eq!((code, s.read("a.txt").as_str()), (2, MIXED), "{out}");
        } else {
            assert_eq!(code, 0, "{change}: {out}");
            assert_eq!(s.read("a.txt"), expected, "{change}");
        }
    }
    // The summary counts lines, not endings.
    s.write("a.txt", MIXED);
    assert_eq!(
        s.edit(json!({"edits": [{"path": "a.txt", "old": "two", "new": "2\n2"}]})),
        (
            0,
            "a.txt:2-3  +2 -1 lines\n\n==> a.txt:1-4 <==\n1: one\n2: 2\n3: 2\n4: three\n".into()
        )
    );
}

#[test]
fn a_hunk_changes_no_line_that_it_only_names_as_context() {
    let s = Sandbox::new();
    for (patch, expected) in [
        ("*** a.txt\n-x\n x\n y\n", "x\ny\r\nz"),
        ("*** a.txt\n x\n-x\n y\n", "x\r\ny\r\nz"),
        ("*** a.txt\r\n x\r\n+new\r\n x\r\n", "x\r\nnew\r\nx\ny\r\nz"),
        ("*** a.txt\n y\n-z\n+end\n+\n", "x\r\nx\ny\r\nend\r\n"),
        ("*** a.txt\n y\n-z\n", "x\r\nx\ny"),
        ("*** a.txt\n y\n z\n+more\n", "x\r\nx\ny\r\nz\r\nmore"),
    ] {
        s.write("a.txt", "x\r\nx\ny\r\nz");
        let (code, out) = s.edit(patch);
        assert_eq!(code, 0, "{patch:?}: {out}");
        assert_eq!(s.read("a.txt"), expected, "{patch:?}");
    }
}

#[test]
fn a_mixed_file_keeps_its_bom_encoding_and_single_crs() {
    let s = Sandbox::new();
    s.write("bom.txt", "\u{feff}a\r\nold\nb\r\r\nc\rd\n");
    let mut wide = vec![0xff, 0xfe];
    wide.extend("a\r\nold\nb\r\n".encode_utf16().flat_map(u16::to_le_bytes));
    s.write("wide.txt", &wide);
    let edit = |path: &str| json!({"path": path, "old": "old", "new": "new"});
    let (code, out) = s.edit(json!({"edits": [edit("bom.txt"), edit("wide.txt")]}));
    assert_eq!(code, 0, "{out}");
    assert_eq!(s.read("bom.txt"), "\u{feff}a\r\nnew\nb\r\r\nc\rd\n");
    let mut expected = vec![0xff, 0xfe];
    expected.extend("a\r\nnew\nb\r\n".encode_utf16().flat_map(u16::to_le_bytes));
    assert_eq!(fs::read(s.root.path().join("wide.txt")).unwrap(), expected);
}

#[test]
fn files_with_one_kind_of_ending_are_written_as_before() {
    let s = Sandbox::new();
    for (raw, expected) in [
        ("a\r\nb\r\n", "a\r\nx\r\ny\r\n"),
        ("a\nb\n", "a\nx\ny\n"),
        ("a\r\nb", "a\r\nx\r\ny"),
        ("b", "x\ny"),
    ] {
        for new in ["x\ny", "x\r\ny"] {
            s.write("a.txt", raw);
            let plan = json!({"edits": [{"path": "a.txt", "old": "b", "new": new}]});
            let (code, out) = s.edit(plan);
            assert_eq!(code, 0, "{out}");
            assert_eq!(s.read("a.txt"), expected, "{raw:?} {new:?}");
        }
    }
}

#[test]
fn replace_and_json_keep_the_endings_of_a_mixed_file() {
    let s = Sandbox::new();
    s.write("a.txt", "a one\r\nb\na one two\r\nc\n");
    let (code, out) = s.run(&["replace", "one", "1", "a.txt", "--apply"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(s.read("a.txt"), "a 1\r\nb\na 1 two\r\nc\n");
    let pattern = r"^(\w) 1$";
    let (code, out) = s.run(&["replace", pattern, "${1}!", "a.txt", "--regex", "--apply"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(s.read("a.txt"), "a!\r\nb\na 1 two\r\nc\n");
    // Not a pattern, so `$1` is plain text.
    let (code, out) = s.run(&["replace", "b", "$1", "a.txt", "--apply"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(s.read("a.txt"), "a!\r\n$1\na 1 two\r\nc\n");

    s.write("a.json", "{\r\n  \"a\": 1,\n  \"b\": 2\r\n}\n");
    let (code, out) = s.run(&["json", "a.json", "--set", "b=3"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(s.read("a.json"), "{\r\n  \"a\": 1,\n  \"b\": 3\r\n}\n");
}

// ---- create ----

#[test]
fn create_makes_the_missing_directories() {
    let s = Sandbox::new();
    s.write("old.txt", "old\n");
    let (code, out) = s.edit(json!({"edits": [
        {"path": "new/deep/a.txt", "create": "one\n"},
        {"path": "new/b.txt", "create": "b\n"},
        {"path": "new/deep/a.txt", "old": "one", "new": "two"},
        {"path": "old.txt", "old": "old", "new": "new"},
    ]}));
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            "new/b.txt:1  +1 -0 lines\nnew/deep/a.txt:1  +1 -0 lines\nold.txt:1  +1 -1 lines\n"
        )
    );
    assert_eq!(s.read("new/deep/a.txt"), "two\n");
    assert_eq!(s.read("new/b.txt"), "b\n");
    let (code, out) = s.edit("*** create patch/c.txt\nc\n");
    assert_eq!(code, 0, "{out}");
    assert_eq!(s.read("patch/c.txt"), "c\n");
    // A file that exists is still refused.
    let plan = json!({"edits": [{"path": "new/b.txt", "create": "no"}]});
    let (code, out) = s.edit(plan);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("new/b.txt: file exists"), "{out}");
    assert_eq!(s.read("new/b.txt"), "b\n");
}

#[test]
fn a_plan_that_fails_makes_no_directories() {
    let s = Sandbox::new();
    s.write("a.txt", "a\n");
    for other in [
        json!({"path": "a.txt", "old": "missing", "new": "x"}),
        json!({"path": "new/dir/a.txt", "create": "again"}),
        json!({"path": "new/dir/other.txt", "old": "a", "new": "b"}),
        json!({"path": "a.txt/dir/b.txt", "create": "a file is in the way"}),
    ] {
        let create = json!({"path": "new/dir/a.txt", "create": "a"});
        let (code, out) = s.edit(json!({"edits": [create, other]}));
        assert_eq!(code, 2, "{out}");
        assert!(!s.exists("new"), "{out}");
        assert_eq!(s.read("a.txt"), "a\n");
    }
    // Only `create` makes directories.
    for edit in [
        json!({"path": "new/a.txt", "append": "a"}),
        json!({"path": "new/a.txt", "old": "a", "new": "b"}),
    ] {
        let (code, out) = s.edit(json!({"edits": [edit]}));
        assert_eq!(code, 2, "{out}");
        assert!(!s.exists("new"), "{out}");
    }
}

#[cfg(windows)]
#[test]
fn create_refuses_directory_names_that_windows_would_change() {
    let s = Sandbox::new();
    for path in ["new./a.txt", "new /a.txt", "new/a:b/c.txt"] {
        let (code, out) = s.edit(json!({"edits": [{"path": path, "create": "a"}]}));
        assert_eq!(code, 2, "{path}: {out}");
        assert!(!s.exists("new"), "{path}: {out}");
    }
}

#[cfg(unix)]
#[test]
fn create_never_writes_through_a_broken_link_or_out_of_a_missing_directory() {
    let s = Sandbox::new();
    let link = |target: &str, name: &str| {
        std::os::unix::fs::symlink(target, s.root.path().join(name)).unwrap();
    };
    link("nowhere", "gone");
    link("outside", "leak");
    s.write("outside", "theirs");
    for path in ["gone/a.txt", "gone/dir/a.txt", "missing/../leak"] {
        let plan = json!({"edits": [{"path": path, "create": "a", "overwrite": true}]});
        let (code, out) = s.edit(plan);
        assert_eq!(code, 2, "{path}: {out}");
    }
    // The file itself is a broken link: it is not replaced.
    let (code, out) = s.edit(json!({"edits": [
        {"path": "dir/a.txt", "create": "a"},
        {"path": "gone", "create": "a"},
    ]}));
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("rollback errors: []"), "{out}");
    assert!(fs::symlink_metadata(s.root.path().join("gone"))
        .unwrap()
        .is_symlink());
    for path in ["nowhere", "missing", "dir"] {
        assert!(!s.exists(path), "{path}");
    }
    assert_eq!(s.read("outside"), "theirs");
    // A link to a directory is followed, as for every edit.
    fs::create_dir(s.root.path().join("real")).unwrap();
    link("real", "link");
    let plan = json!({"edits": [{"path": "link/new/a.txt", "create": "a"}]});
    let (code, out) = s.edit(plan);
    assert_eq!(code, 0, "{out}");
    assert_eq!(s.read("real/new/a.txt"), "a");
}

// ---- nested TOML ----

#[test]
fn toml_that_is_nested_too_deep_is_an_error() {
    let s = Sandbox::new();
    let keys = |count| vec!["k"; count].join(".");
    let arrays = |count| format!("{}{}", "[".repeat(count), "]".repeat(count));
    let inline = |count| format!("{}1{}", "{ a = ".repeat(count), " }".repeat(count));
    for text in [
        format!("a = {}", "[".repeat(20_000)),
        format!("a = {}", arrays(1_000)),
        format!("a = {}", inline(1_000)),
        format!("[{}]\n{} = {}", keys(70), keys(70), arrays(70)),
        format!("[[{}]]\na = 1", keys(60)),
    ] {
        for args in [&["json", "a.toml"][..], &["json", "a.toml", "--set", "b=1"]] {
            s.write("a.toml", &text);
            let (code, out) = s.run(args);
            assert_eq!(code, 2, "{args:?} {text:.60}: {out:.300}");
            assert!(
                out.contains("TOML is nested more than 100 levels deep"),
                "{args:?} {text:.60}: {out:.300}"
            );
            assert_eq!(s.read("a.toml"), text);
        }
    }
    // Brackets and dots in strings and comments do not count. Values below the limit can
    // be read and edited, also where the main thread's stack was too small.
    let many = "[".repeat(500);
    for text in [
        format!("# {many}\na = \"{many}\"\nc = '''\n{many}'''\n"),
        format!("\"{}\" = 1.5\n", keys(500)),
        format!("a = {}\n", arrays(70)),
        format!("a = {}\n", inline(35)),
        format!("[{}]\n{} = {}\n", keys(10), keys(10), arrays(20)),
    ] {
        s.write("a.toml", &text);
        let (code, out) = s.run(&["json", "a.toml"]);
        assert_eq!(code, 0, "{text:.60}: {out:.300}");
    }
    s.write("a.toml", format!("b = 0\na = {}\n", arrays(70)));
    let (code, out) = s.run(&["json", "a.toml", "--set", "b=1"]);
    assert_eq!(code, 0, "{out:.300}");
    assert_eq!(s.read("a.toml"), format!("b = 1\na = {}\n", arrays(70)));
}

// ---- find ----

#[test]
fn a_broken_ignore_rule_above_the_search_root_is_skipped_and_reported() {
    let s = Sandbox::new();
    s.write(".gitignore", "*.log\n[z-a].txt\n*.tmp\n");
    s.write("sub/a.txt", "needle\n");
    // The rules around the broken one still apply.
    s.write("sub/b.log", "needle\n");
    s.write("sub/c.tmp", "needle\n");
    let rule = "line 2: error parsing glob '[z-a].txt': invalid range";
    let note = format!("skipped 1 broken ignore rule, e.g. .gitignore {rule}");
    for mode in [NONE, &["--files"], &["--count"]] {
        let args = [&["find", "needle", "sub"], mode].concat();
        let (code, out) = s.run(&args);
        assert_eq!(code, 0, "{args:?}: {out}");
        assert!(out.starts_with("sub/a.txt"), "{args:?}: {out}");
        assert!(out.contains(&note), "{args:?}: {out}");
        assert!(!out.contains("b.log") && !out.contains("c.tmp"), "{out}");
    }
    let (code, out) = s.run(&["find", "needle", "sub", "--all"]);
    assert_eq!(code, 0, "{out}");
    let line = out.lines().nth(1).unwrap();
    assert!(line.starts_with(&format!("({note}")), "{out}");
    let (code, out) = s.run(&["find", "needle", "sub", "--json"]);
    let value: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, &value["partial"]), (0, &json!(true)), "{out}");
    assert_eq!(value["total"], 1, "{out}");
    let (code, out) = s.run(&["find", "absent", "sub"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("no matches") && out.contains(&note), "{out}");

    // In the directory itself, the rule is in the one above.
    let output = s.cmd("sub").args(["find", "needle"]).output().unwrap();
    let (code, out) = result(&output);
    assert_eq!(code, 0, "{out}");
    let note = format!("skipped 1 broken ignore rule, e.g. ../.gitignore {rule}");
    assert!(out.starts_with("a.txt\n") && out.contains(&note), "{out}");

    s.write(".gitignore", "[z-a].txt\n[9-0]\n*.log\n*.tmp\n");
    let (code, out) = s.run(&["find", "needle", "sub"]);
    assert_eq!(code, 0, "{out}");
    let note = "skipped 2 broken ignore rules, e.g. .gitignore line 1: ";
    assert!(out.contains(note), "{out}");
    assert!(!out.contains("b.log") && !out.contains("c.tmp"), "{out}");

    // `replace` must not write when it does not know what is ignored.
    let (code, out) = s.run(&["replace", "needle", "pin", "sub", "--apply"]);
    assert_ne!(code, 0, "{out}");
    assert_eq!(s.read("sub/a.txt"), "needle\n");

    s.write(".gitignore", "*.log\n*.tmp\n");
    let (code, out) = s.run(&["find", "needle", "sub"]);
    assert_eq!((code, out.contains("skipped")), (0, false), "{out}");
}

#[test]
fn a_pattern_that_needs_a_line_break_is_found_in_every_notation() {
    let s = Sandbox::new();
    s.write("a.txt", "foo bar\nbar\n");
    for pattern in [
        r"foo[\n]bar",
        r"(?x) foo \n bar",
        r"(?m)r$\s^b",
        r"bar$\n",
        r"[A-[]\n",
        r"(?m)(^.+\n?){2}",
        r"(?m)(^.+\n?){ 2, 3 }",
        r"(?m)(^.+\n?){2,}",
    ] {
        let (code, out) = s.run(&["find", pattern]);
        assert_eq!(code, 2, "{pattern:?}: {out}");
        assert!(out.contains("needs a line break"), "{pattern:?}: {out}");
    }
    for pattern in [
        r"foo\sbar",
        r"foo[^a]bar",
        r"foo|\n",
        r"foo(\n|\s)bar",
        r"(?x) foo \s \n? bar",
        r"foo[ -[]bar",
        r"(?m)(^.+\n?){1,2}",
        r"(?m)(^.+\n?){1}",
        r"fo{2} bar\n{0,1}",
    ] {
        let (code, out) = s.run(&["find", pattern]);
        assert_eq!(code, 0, "{pattern:?}: {out}");
        assert!(out.contains("a.txt\n1: foo bar\n"), "{pattern:?}: {out}");
    }
    // This can never match, with or without a line break.
    for pattern in ["a^b", r"(?m)r$\s{0}^b", r"(?m)r$\s{0,0}^b"] {
        let none = (1, "no matches\n".into());
        assert_eq!(s.run(&["find", pattern]), none, "{pattern:?}");
    }
}

// ---- json --unused-in ----

/// A locale file with a used and an unused key.
fn locale() -> Sandbox {
    let s = Sandbox::new();
    s.write("locales/en.json", r#"{"used": "a", "gone": "b"}"#);
    s.write("src/app.js", "t('used');\n");
    s
}

const UNUSED: &[&str] = &["json", "locales/en.json", "--unused-in", "src"];
const COUNT: &str = "1 of 2 keys unused in 1 file (only quoted literals count; \
                     keys built at runtime show as unused)\ngone";

/// An incomplete result names the reason, fails and leaves stdout empty.
fn incomplete(s: &Sandbox, note: &str) {
    for mode in [NONE, &["--all"], &["--json"], &["--json", "--all"]] {
        let args = [UNUSED, mode].concat();
        let output = s.cmd("").args(&args).output().unwrap();
        let (code, out) = result(&output);
        assert_eq!(code, 1, "{args:?}: {out}");
        assert!(output.stdout.is_empty(), "{args:?}: {out}");
        let text = if mode.contains(&"--json") {
            let value: Value = serde_json::from_str(&out).unwrap();
            assert_eq!(value["partial"], true, "{out}");
            value["output"].as_str().unwrap().to_owned()
        } else {
            out
        };
        let first = text.lines().find(|line| !line.starts_with('~')).unwrap();
        let start = format!("incomplete, keys may be used in what was skipped ({note}");
        assert!(first.starts_with(&start), "{args:?}: {text}");
        assert!(text.contains(COUNT), "{args:?}: {text}");
    }
}

#[test]
fn unused_in_is_incomplete_after_a_broken_ignore_rule() {
    let s = locale();
    assert_eq!(s.run(UNUSED), (0, format!("{COUNT}\n")));
    s.write(".gitignore", "[z-a]\n");
    incomplete(&s, "skipped 1 broken ignore rule, e.g. .gitignore line 1: ");
}

#[test]
fn unused_in_says_nothing_about_files_that_are_left_out_on_purpose() {
    let s = locale();
    s.write(".gitignore", "*.log\n");
    s.write("src/ignored.log", "t('gone');\n");
    s.write("src/binary.bin", b"t('gone')\0");
    assert_eq!(s.run(UNUSED), (0, format!("{COUNT}\n")));
    let (code, out) = s.run(&[UNUSED, &["--json"]].concat());
    let value: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, value.get("partial")), (0, None), "{out}");
}

#[cfg(unix)]
#[test]
fn unused_in_is_incomplete_after_an_unreadable_path() {
    use std::os::unix::fs::PermissionsExt;
    let s = locale();
    s.write("src/secret.js", "t('gone');\n");
    s.write("src/zone/inner.js", "t('gone');\n");
    let mode = |path: &str, mode| {
        let full = s.root.path().join(path);
        fs::set_permissions(full, fs::Permissions::from_mode(mode)).unwrap();
    };
    mode("src/secret.js", 0);
    mode("src/zone", 0);
    // Root can read them anyway.
    let blocked = fs::read(s.root.path().join("src/secret.js")).is_err()
        && fs::read_dir(s.root.path().join("src/zone")).is_err();
    if blocked {
        incomplete(
            &s,
            "skipped 2 unreadable paths, e.g. src/secret.js: Permission denied",
        );
    }
    // So that the directory can be deleted.
    mode("src/zone", 0o755);
}
