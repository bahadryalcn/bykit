//! Problems that agents had in real use, and gaps in how files are found and written.
use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::json;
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

    fn write(&self, path: &str, text: &str) {
        let path = self.root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.path().join(path)).unwrap()
    }

    fn run_with(&self, args: &[&str], stdin: &str) -> (i32, String) {
        let output = cargo_bin_cmd!("bykit")
            .current_dir(self.root.path())
            .env_remove("BYKIT_STATS")
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .args(args)
            .write_stdin(stdin)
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

    fn run(&self, args: &[&str]) -> (i32, String) {
        self.run_with(args, "")
    }

    fn edit(&self, patch: &str) -> (i32, String) {
        self.run_with(&["edit"], patch)
    }
}

// -------------------------------------------------------------------------------------- edit

#[test]
fn a_header_inside_a_fragment_is_refused() {
    let s = Sandbox::new();
    s.write("a.txt", "one\ntwo\n");
    s.write("b.txt", "two\n");
    // Without `@@ end`, the second fragment would change a.txt.
    let patch = |end: &str| {
        format!(
            "*** a.txt\n@@ old\none\n@@ new\nONE\n{end}*** b.txt\n@@ old\ntwo\n@@ new\nTWO\n@@ end\n"
        )
    };
    let (code, text) = s.edit(&patch(""));
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("line 6: `*** b.txt` is inside the new text of a fragment"),
        "{text}"
    );
    assert!(text.contains("before line 7"), "{text}");
    assert_eq!(s.read("a.txt"), "one\ntwo\n");
    let (code, text) = s.edit(&patch("@@ end\n"));
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.txt"), "ONE\ntwo\n");
    assert_eq!(s.read("b.txt"), "TWO\n");
    // With `@@ end`, such a line is text.
    let (code, text) =
        s.edit("*** a.txt\n@@ old\nONE\n@@ new\n*** x\n@@ end\n@@ old\ntwo\n@@ new\nTWO\n@@ end\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.txt"), "*** x\nTWO\n");
}

#[test]
fn a_cut_line_is_named_with_the_rest_of_it() {
    let s = Sandbox::new();
    let file = "import x;\n\nconst css = read(\"a\");\nlast\n";
    s.write("a.ts", file);
    let cases = [
        (
            "*** a.ts\n-import x;\n \n const css\n",
            "line 3 of the file goes on with \" = read(\\\"a\\\");\"",
        ),
        (
            "*** a.ts\n-css = read(\"a\");\n+new\n last\n",
            "that line of the file starts with \"const \"",
        ),
        (
            "*** a.ts\n-const css = read(\"a\");\n \n",
            "does not have the line break or blank line after line 3",
        ),
    ];
    for (patch, expected) in cases {
        let (code, text) = s.edit(patch);
        assert_eq!(code, 2, "{text}");
        assert!(text.contains(expected), "{expected}: {text}");
        assert_eq!(s.read("a.ts"), file);
    }
    s.write("b.ts", "a\r\r\nb\r\n");
    let (code, text) = s.edit("*** b.ts\n-a\n+c\n b\n");
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("the file has an extra \\r"), "{text}");
}

#[test]
fn missing_files_are_named_with_the_directory() {
    let s = Sandbox::new();
    let (code, text) = s.run(&["edit", "--file", "no-plan.patch"]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("--file no-plan.patch: "), "{text}");
    assert!(text.contains("; looked in "), "{text}");
    for patch in [
        "*** no.txt\n-a\n+b\n",
        "*** gone/no.txt\n-a\n+b\n",
        r#"{"edits": [{"path": "no.txt", "old": "a", "new": "b"}]}"#,
    ] {
        let (code, text) = s.edit(patch);
        assert_ne!(code, 0, "{text}");
        assert!(text.contains("no.txt: "), "{text}");
        assert_eq!(text.matches("; looked in ").count(), 1, "{text}");
    }
}

#[test]
fn later_edits_match_a_new_file_with_crlf() {
    for (create, expected) in [
        ("one\r\ntwo\r\nthree\r\n", "ONE\nTWO\nthree\n"),
        ("one\r\ntwo\r\nthree\n", "ONE\nTWO\nthree\n"),
        ("one\ntwo\n", "ONE\nTWO\n"),
    ] {
        let s = Sandbox::new();
        let plan = json!({"edits": [
            {"path": "new/a.txt", "create": create},
            {"path": "new/a.txt", "old": "one\ntwo", "new": "ONE\nTWO"}
        ]});
        let (code, text) = s.edit(&plan.to_string());
        assert_eq!(code, 0, "{create:?}: {text}");
        assert_eq!(s.read("new/a.txt"), expected, "{create:?}");
        // A new file always gets LF.
        let plan = json!({"edits": [{"path": "b.txt", "create": create}]});
        let (code, text) = s.edit(&plan.to_string());
        assert_eq!(code, 0, "{text}");
        assert_eq!(s.read("b.txt"), create.replace("\r\n", "\n"));
    }
}

// ----------------------------------------------------------------------------------- replace

#[test]
fn replace_takes_text_that_starts_with_a_dash() {
    let s = Sandbox::new();
    s.write("a.md", "- old item\n--flag\n");
    s.write("--flag", "--flag\n");
    let (code, text) = s.run(&["replace", "- old", "- new", "a.md", "--apply"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.md"), "- new item\n--flag\n");
    // A mistyped option is never text.
    for args in [
        &["replace", "--flag", "--other", "a.md"][..],
        &["replace", "--aply", "new", "a.md"],
        &["replace", "new", "-x", "a.md", "--apply"],
        // Here, `--` comes too late.
        &["replace", "--apply", "new", "--regx", "--", "a.md"],
        &[
            "replace", "--apply", "--flag", "new", "--", "a.md", "--flag",
        ],
    ] {
        let (code, text) = s.run(args);
        assert_eq!(code, 2, "{args:?}: {text}");
        assert!(text.contains("unexpected option"), "{args:?}: {text}");
        assert_eq!(s.read("a.md"), "- new item\n--flag\n");
        assert_eq!(s.read("--flag"), "--flag\n");
    }
    let (code, text) = s.run(&["replace", "--apply", "--", "--flag", "--other", "a.md"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.md"), "- new item\n--other\n");
}

// -------------------------------------------------------------------------------------- json

#[test]
fn delete_takes_several_keys_at_once() {
    let s = Sandbox::new();
    let file = "{\n  \"a\": 1,\n  \"It ends. Really.\": 2,\n  \"b\": {\"c\": 3, \"d\": 4}\n}\n";
    s.write("a.json", file);
    let delete = |keys: &[&str]| {
        let mut args = vec!["json", "a.json"];
        for key in keys {
            args.extend(["--delete", *key]);
        }
        s.run(&args)
    };
    // All or nothing.
    let (code, text) = delete(&["a", "Not a key."]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("no root key has exactly this name"), "{text}");
    assert_eq!(s.read("a.json"), file);
    let (code, text) = delete(&["a", "It ends. Really.", "b.c"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("3 deleted"), "{text}");
    let value: serde_json::Value = serde_json::from_str(&s.read("a.json")).unwrap();
    assert_eq!(value, json!({"b": {"d": 4}}));
}

#[test]
fn unused_in_reports_broken_rules_below_a_path() {
    let s = Sandbox::new();
    s.write("en/en.json", "{\"Used\": \"x\"}");
    s.write("src/.gitignore", "*.ts\n![z-a].ts\n");
    s.write("src/a.ts", "t(\"Used\")");
    let (code, text) = s.run(&["json", "en/en.json", "--unused-in", "src"]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("1 broken ignore rule"), "{text}");
}

#[cfg(unix)]
#[test]
fn links_stay_links() {
    use std::os::unix::fs::symlink;
    let s = Sandbox::new();
    let root = s.root.path();
    s.write("real.json", "{\"a\": 1}\n");
    symlink("real.json", root.join("link.json")).unwrap();
    let (code, text) = s.run(&["json", "link.json", "--set", "a=2"]);
    assert_eq!(code, 0, "{text}");
    fs::create_dir(root.join(".git")).unwrap();
    s.write("AGENTS.md", "Owner\n");
    symlink("AGENTS.md", root.join("CLAUDE.md")).unwrap();
    for _ in 0..2 {
        let (code, text) = s.run(&["init"]);
        assert_eq!(code, 0, "{text}");
    }
    for link in ["link.json", "CLAUDE.md"] {
        let found = fs::symlink_metadata(root.join(link)).unwrap();
        assert!(found.file_type().is_symlink(), "{link}");
    }
    assert!(s.read("real.json").contains("2"));
    assert_eq!(s.read("AGENTS.md").matches("bykit --help").count(), 1);
}

// -------------------------------------------------------------------------------------- find

#[test]
fn find_searches_the_other_paths_but_fails() {
    let s = Sandbox::new();
    s.write("src/a.txt", "needle\n");
    for extra in [&[][..], &["--all"], &["--count"], &["--files"]] {
        let args = [&["find", "needle", "gone", "src"][..], extra].concat();
        let (code, text) = s.run(&args);
        assert_eq!(code, 2, "{args:?}: {text}");
        assert!(text.contains("not searched: gone"), "{args:?}: {text}");
        assert!(text.contains("src/a.txt"), "{args:?}: {text}");
    }
    // Without a match, it is no clean `no matches` either.
    let (code, text) = s.run(&["find", "absent", "gone", "src"]);
    assert_eq!(code, 2, "{text}");
    // Neither does a config warning above the text.
    s.write("bykit.json", "{\"unknown\": 1}");
    let (code, text) = s.run(&["find", "needle", "gone", "src"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("warning: "), "{text}");
    let (code, text) = s.run(&["find", "needle", "gone", "lost"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("error: gone: path does not exist"), "{text}");
}

#[test]
fn find_takes_the_context_options_of_rg() {
    let s = Sandbox::new();
    s.write("a.txt", "1\n2\nhit\n4\n5\n6\nhit\n8\n");
    let cases = [
        (&["-A1"][..], "  3: hit\n  4- 4\n  --\n  7: hit\n  8- 8"),
        (
            &["-B", "1", "-n"],
            "  2- 2\n  3: hit\n  --\n  6- 6\n  7: hit",
        ),
        (
            &["-C1", "-A", "0"],
            "  2- 2\n  3: hit\n  --\n  6- 6\n  7: hit",
        ),
    ];
    for (options, expected) in cases {
        let args = [&["find", "hit", "a.txt"][..], options].concat();
        let (code, text) = s.run(&args);
        assert_eq!(code, 0, "{args:?}: {text}");
        let text = text.replace("\r\n", "\n");
        assert_eq!(text.trim_end(), format!("a.txt\n{expected}"), "{args:?}");
    }
    let (code, text) = s.run(&["find", "-e", "- no", "a.txt"]);
    assert_eq!((code, text.trim_end()), (1, "no matches"));
    assert_eq!(s.run(&["find", "hit", "-A1", "--files"]).0, 2);
}

// ------------------------------------------------------------------------------ help and stats

#[test]
fn the_help_says_which_command_fits() {
    let s = Sandbox::new();
    // Help is never paged, so its last line is there, too.
    for (args, parts) in [
        (
            &["--help"][..],
            ["Which command:", "Examples: bykit COMMAND --help"],
        ),
        (
            &["edit", "--help"],
            [
                "needed before the next `*** ` line",
                "bykit edit --file plan.json",
            ],
        ),
        (
            &["page", "--help"],
            ["Examples:", "A session closes after 15 idle minutes."],
        ),
    ] {
        let (code, text) = s.run(args);
        assert_eq!(code, 0, "{text}");
        for part in parts {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(!text.contains("--page 2\n"), "{text}");
    }
}

#[test]
fn the_reason_of_several_failed_edits_is_recorded() {
    let s = Sandbox::new();
    s.write("a.txt", "one\n");
    let (code, text) = s.edit("*** a.txt\n-absent\n+x\n@@\n-gone\n+y\n");
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("2 of 2 edits failed"), "{text}");
    let mut logs = Vec::new();
    let mut folders = vec![s.home.path().to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.ends_with("stats.jsonl") {
                logs.push(fs::read_to_string(path).unwrap());
            }
        }
    }
    let row: serde_json::Value = serde_json::from_str(logs.concat().trim()).unwrap();
    assert_eq!(row["reason"], "not_found");
}
