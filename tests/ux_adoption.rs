//! Adoption fixes: the full command guide, inline and multi-file `read` ranges with a larger
//! default page, `find --max`, `replace` totals on top, and closest lines on edit misses.
use assert_cmd::cargo::cargo_bin_cmd;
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
        let path = self.root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, value).unwrap();
    }

    /// Runs bykit and returns (exit code, stdout + stderr).
    fn run(&self, args: &[&str], stdin: Option<&str>) -> (i32, String) {
        let mut cmd = cargo_bin_cmd!("bykit");
        cmd.current_dir(self.root.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .args(args);
        if let Some(input) = stdin {
            cmd.write_stdin(input);
        }
        let output = cmd.output().unwrap();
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

fn numbered(count: usize) -> String {
    (1..=count).map(|n| format!("line {n}\n")).collect()
}

#[test]
fn help_lists_every_command() {
    let s = Sandbox::new();
    let (code, text) = s.run(&["--help"], None);
    assert_eq!(code, 0, "{text}");
    for command in [
        "bykit map",
        "bykit symbol",
        "bykit deps",
        "bykit history",
        "bykit log",
        "bykit http",
        "bykit env",
        "bykit batch",
        "bykit mcp",
        "--max N",
        "a.ts:40-90 b.ts:10-30",
    ] {
        assert!(text.contains(command), "{command}: {text}");
    }
}

#[test]
fn an_inline_range_reads_like_lines() {
    let s = Sandbox::new();
    s.write("a.txt", &numbered(10));
    for spec in ["a.txt:3-4", "a.txt:3:4"] {
        let (code, text) = s.run(&["read", spec], None);
        assert_eq!(code, 0, "{text}");
        assert_eq!(text, "3: line 3\n4: line 4\n", "{spec}");
    }
    // The same as before for the flag.
    let (code, text) = s.run(&["read", "a.txt", "--lines", "3:4"], None);
    assert_eq!((code, text.as_str()), (0, "3: line 3\n4: line 4\n"));
}

#[test]
fn an_absolute_windows_style_path_keeps_its_drive_letter() {
    let s = Sandbox::new();
    s.write("dir/a.txt", &numbered(5));
    let absolute = s.root.path().join("dir").join("a.txt");
    let absolute = absolute.to_str().unwrap();
    let (code, text) = s.run(&["read", &format!("{absolute}:2-3")], None);
    assert_eq!(code, 0, "{text}");
    assert_eq!(text, "2: line 2\n3: line 3\n");
}

#[test]
fn several_files_each_get_a_section() {
    let s = Sandbox::new();
    s.write("a.txt", &numbered(10));
    s.write("src/b.txt", &numbered(5));
    let (code, text) = s.run(&["read", "a.txt:9-10", "src/b.txt:1:2"], None);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text,
        "==> a.txt:9-10 <==\n9: line 9\n10: line 10\n\n==> src/b.txt:1-2 <==\n1: line 1\n2: line 2\n"
    );
    // A file without its own range takes --lines.
    let (code, text) = s.run(&["read", "a.txt", "src/b.txt:5-5", "--lines", "1:1"], None);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text,
        "==> a.txt:1-1 <==\n1: line 1\n\n==> src/b.txt:5-5 <==\n5: line 5\n"
    );
}

#[test]
fn a_wrong_path_does_not_hide_the_other_files() {
    let s = Sandbox::new();
    s.write("a.txt", "one\n");
    s.write("src/b.txt", "two\n");
    // The wrong path first, last, as a folder and as a pattern without a match.
    let (code, text) = s.run(&["read", "A", "src/*.txt"], None);
    assert_eq!(code, 1, "{text}");
    assert_eq!(text, "not read: A (no such file)\n==> src/b.txt <==\ntwo\n");
    let (code, text) = s.run(&["read", "a.txt", ".", "no/*.txt", "src/b.txt:1-1"], None);
    assert_eq!(code, 1, "{text}");
    assert_eq!(
        text,
        "not read: no/*.txt (no file matches), . (is a directory; use --outline to list its declarations)\n\
         ==> a.txt <==\none\n\n==> src/b.txt:1-1 <==\n1: two\n"
    );
    let (code, text) = s.run(&["read", "a.txt", "gone.txt", "--json"], None);
    assert_eq!(code, 1, "{text}");
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["partial"], true, "{text}");
    assert_eq!(json["notRead"], serde_json::json!(["gone.txt"]), "{text}");
    // Every page names it, so a later page cannot look complete.
    s.write("a.txt", &numbered(800));
    for page in ["1", "2"] {
        let args = [
            "read", "a.txt", "gone.txt", "--budget", "400", "--page", page,
        ];
        let (code, text) = s.run(&args, None);
        assert_eq!(code, 1, "{text}");
        assert!(
            text.starts_with("not read: gone.txt (no such file)\n"),
            "{text}"
        );
    }
    // Nothing to show is an error that names every path once.
    let (code, text) = s.run(&["read", "gone.txt", "no/*.txt"], None);
    assert_ne!(code, 0, "{text}");
    assert!(text.starts_with("error: "), "{text}");
    assert_eq!(
        (
            text.matches("gone.txt").count(),
            text.matches("no/*.txt").count()
        ),
        (1, 1),
        "{text}"
    );
    // A bad option is not a problem of one file.
    let (code, text) = s.run(
        &["read", "a.txt", "src/b.txt", "--outline", "--match", "("],
        None,
    );
    assert_eq!(code, 2, "{text}");
    assert_eq!(text.matches("unclosed group").count(), 1, "{text}");
}

#[test]
fn several_files_with_outline() {
    let s = Sandbox::new();
    s.write("a.rs", "fn alpha() {}\n");
    s.write("b.rs", "struct Beta;\n");
    let (code, text) = s.run(&["read", "a.rs", "b.rs", "--outline"], None);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text,
        "==> a.rs <==\n1: fn alpha() {}\n\n==> b.rs <==\n1: struct Beta\n"
    );
}

#[test]
fn several_files_share_one_page_stream_without_forcing_all() {
    let s = Sandbox::new();
    s.write("a.txt", "one\ntwo\n");
    s.write("b.txt", "three\n");
    let (code, text) = s.run(&["read", "a.txt", "b.txt"], None);
    assert_eq!(code, 0, "{text}");
    assert_eq!(text, "==> a.txt <==\none\ntwo\n\n==> b.txt <==\nthree\n");
    let (code, text) = s.run(&["read", "a.txt:2-2", "b.txt"], None);
    assert_eq!(code, 0, "{text}");
    assert_eq!(text, "==> a.txt:2-2 <==\n2: two\n\n==> b.txt <==\nthree\n");
    s.write("b.txt", "three\n\n");
    let (code, plain) = s.run(&["read", "a.txt", "b.txt"], None);
    assert_eq!(code, 0, "{plain}");
    assert!(plain.ends_with("three\n\n"));
    assert_eq!(
        plain,
        s.run(&["read", "a.txt", "b.txt", "--no-line-numbers"], None)
            .1
    );
    s.write("a.txt", &numbered(800));
    let (code, first) = s.run(&["read", "a.txt", "b.txt", "--budget", "400"], None);
    assert_eq!(code, 0, "{first}");
    assert!(
        first.contains("--page 2") && !first.contains("three"),
        "{first}"
    );
    let (code, explicit) = s.run(
        &["read", "a.txt", "b.txt", "--budget", "400", "--page", "1"],
        None,
    );
    assert_eq!(code, 0, "{explicit}");
    assert_eq!(first, explicit);
    let (code, whole) = s.run(&["read", "a.txt", "b.txt", "--all"], None);
    assert_eq!(code, 0, "{whole}");
    assert!(whole.contains("three"));
}

#[test]
fn inline_ranges_refuse_other_modes() {
    let s = Sandbox::new();
    s.write("a.txt", &numbered(3));
    s.write("b.txt", &numbered(3));
    for args in [
        &["read", "a.txt:1-2", "--lines", "1:2"][..],
        &["read", "a.txt:1-2", "--symbol", "x"],
        &["read", "a.txt:1-2", "--outline"],
        &["read", "a.txt:1-2", "b.txt:1-2", "--at", "1"],
        &["read", "a.txt", "--tag"],
    ] {
        let (code, text) = s.run(args, None);
        assert_eq!(code, 2, "{args:?}: {text}");
        assert!(text.starts_with("error: "), "{args:?}: {text}");
    }
    let (code, text) = s.run(&["read", "a.txt:2-2", "--tag"], None);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.starts_with("tag: ") && text.ends_with("2: line 2\n"),
        "{text}"
    );
}

#[test]
fn an_explicit_range_is_not_cut_at_the_default_page() {
    let s = Sandbox::new();
    // 200 lines of about 60 characters: about 12,000 characters in all.
    let text: String = (1..=200)
        .map(|n| format!("{n:04} {}\n", "x".repeat(55)))
        .collect();
    s.write("big.txt", &text);
    for args in [
        &["read", "big.txt", "--lines", "1:200"][..],
        &["read", "big.txt:1-200"],
        &["read", "big.txt:1-200", "big.txt:1-1"],
    ] {
        let (code, output) = s.run(args, None);
        assert_eq!(code, 0, "{output}");
        assert!(!output.contains("next: --page 2"), "{args:?}: {output}");
        assert!(output.contains("200: 0200 "), "{args:?}");
    }
    // --budget still wins.
    let (code, output) = s.run(&["read", "big.txt:1-200", "--budget", "4000"], None);
    assert_eq!(code, 0, "{output}");
    assert!(output.contains("next: --page 2"), "{output}");
    // Without a range, the whole file is still paged at the default.
    let (_, output) = s.run(&["read", "big.txt"], None);
    assert!(output.contains("Outline:"), "{output}");
}

#[test]
fn find_max_keeps_the_first_matches() {
    let s = Sandbox::new();
    s.write("a.txt", "hit 1\nhit 2\nmiss\nhit 3\n");
    s.write("b.txt", "hit 4\n");
    let (code, text) = s.run(&["find", "hit", ".", "--max", "2"], None);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text,
        "a.txt\n1: hit 1\n2: hit 2\n(--max 2: first 2 of 4 matches)\n"
    );
    // The context after a kept match stays; before a dropped match, it goes.
    let (code, text) = s.run(&["find", "hit", "a.txt", "--max", "2", "-C", "1"], None);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text,
        "a.txt\n1: hit 1\n2: hit 2\n3- miss\n(--max 2: first 2 of 3 matches)\n"
    );
    let (code, text) = s.run(&["find", "hit", ".", "--files", "--max", "1"], None);
    assert_eq!(code, 0, "{text}");
    assert_eq!(text, "a.txt\n(--max 1: first 1 of 2 files)\n");
    // Fewer matches than N: no note.
    let (_, text) = s.run(&["find", "hit", "b.txt", "--max", "9"], None);
    assert_eq!(text, "b.txt\n1: hit 4\n");
    for bad in [&["--max", "0"][..], &["--max", "2", "--count"]] {
        let args = [&["find", "hit", "."][..], bad].concat();
        let (code, text) = s.run(&args, None);
        assert_eq!(code, 2, "{args:?}: {text}");
    }
}

#[test]
fn replace_totals_head_every_page() {
    let s = Sandbox::new();
    for n in 0..40 {
        s.write(&format!("f{n:02}.txt"), "old one\nold two\n");
    }
    for page in ["1", "2", "3"] {
        let (code, text) = s.run(
            &[
                "replace", "old", "new", ".", "--budget", "600", "--page", page,
            ],
            None,
        );
        assert_eq!(code, 0, "{text}");
        assert!(
            text.starts_with("80 matches in 40 files (dry run)\n"),
            "page {page}: {text}"
        );
        assert_eq!(text.matches("80 matches in 40 files").count(), 1, "{text}");
        assert!(text.contains(&format!("page {page}/")), "{text}");
    }
    let (code, text) = s.run(&["replace", "old", "new", ".", "--json"], None);
    assert_eq!(code, 0, "{text}");
    let value: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
    assert!(value["output"]
        .as_str()
        .unwrap()
        .starts_with("80 matches in 40 files (dry run)\n"));
    let (code, text) = s.run(&["replace", "old", "new", ".", "--apply"], None);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.starts_with("80 matches in 40 files (applied)\n"),
        "{text}"
    );
}

#[test]
fn a_missed_edit_shows_the_closest_lines_with_numbers() {
    let s = Sandbox::new();
    s.write(
        "a.rs",
        "use std::io;\n\nfn main() {\n    let total = compute(1, 2);\n    println!(\"{}\", total);\n    finish();\n}\n",
    );
    // A first line that is nowhere in the file.
    let patch = "*** a.rs\n     let totl = compute(1, 3);\n-    println!(\"{}\", totl);\n+    println!(\"{total}\");\n";
    let (code, text) = s.run(&["edit"], Some(patch));
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains(
            "closest lines in the file:\n    4:     let total = compute(1, 2);\n    5:     println!(\"{}\", total);\n    6:     finish();"
        ),
        "{text}"
    );
    // A later line that differs.
    let patch = "*** a.rs\n     let total = compute(1, 2);\n-    println!(\"{}\", totl);\n+    println!(\"{total}\");\n";
    let (code, text) = s.run(&["edit"], Some(patch));
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("closest lines in the file:\n    4:"),
        "{text}"
    );
    // The JSON form gets the same hint.
    let plan = r#"{"edits": [{"path": "a.rs", "old": "fn mian() {\n    let total = compute(1, 2);", "new": "x"}]}"#;
    let (code, text) = s.run(&["edit"], Some(plan));
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("closest lines in the file:\n    3: fn main() {"),
        "{text}"
    );
    // Nothing alike: no window.
    let (code, text) = s.run(&["edit"], Some("*** a.rs\n zzz qqq\n"));
    assert_eq!(code, 2, "{text}");
    assert!(!text.contains("closest lines"), "{text}");
}
