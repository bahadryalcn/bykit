//! Raw patch input of `bykit edit`: unescaped hunks, context written once.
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
        fs::write(self.root.path().join(path), value).unwrap();
    }
    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.path().join(path)).unwrap()
    }
    fn exists(&self, path: &str) -> bool {
        self.root.path().join(path).exists()
    }
    fn edit(&self, patch: &str) -> (i32, String) {
        let output = cargo_bin_cmd!("bykit")
            .current_dir(self.root.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .arg("edit")
            .write_stdin(patch)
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
fn single_hunk_replaces_lines_and_keeps_context() {
    let s = Sandbox::new();
    s.write("a.ts", "one\ntwo\nthree\nfour\n");
    let (code, text) = s.edit("*** a.ts\n one\n-two\n+TWO\n+2b\n three\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "one\nTWO\n2b\nthree\nfour\n");
    assert!(text.contains("+2 -1 lines"), "{text}");
}

#[test]
fn crlf_file_keeps_its_line_ends() {
    let s = Sandbox::new();
    s.write("a.ts", "one\r\ntwo\r\nthree\r\n");
    let (code, text) = s.edit("*** a.ts\n one\n-two\n+TWO\n three\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "one\r\nTWO\r\nthree\r\n");
}

#[test]
fn crlf_patch_text_is_accepted() {
    let s = Sandbox::new();
    s.write("a.ts", "one\ntwo\n");
    let (code, text) = s.edit("*** a.ts\r\n-one\r\n+ONE\r\n two\r\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "ONE\ntwo\n");
}

#[test]
fn several_hunks_in_one_file_apply_in_order() {
    let s = Sandbox::new();
    s.write("a.ts", "a\nb\nc\nd\ne\nf\n");
    let (code, text) = s.edit("*** a.ts\n a\n-b\n+B\n@@\n e\n-f\n+F\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "a\nB\nc\nd\ne\nF\n");
}

#[test]
fn several_files_and_create_in_one_patch() {
    let s = Sandbox::new();
    s.write("a.ts", "x\ny\n");
    s.write("b.ts", "p\nq\n");
    let (code, text) =
        s.edit("*** a.ts\n-x\n+X\n*** b.ts\n p\n-q\n*** create new.ts\nfirst\n\nlast\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "X\ny\n");
    assert_eq!(s.read("b.ts"), "p\n");
    assert_eq!(s.read("new.ts"), "first\n\nlast\n");
}

#[test]
fn create_refuses_an_existing_file() {
    let s = Sandbox::new();
    s.write("a.ts", "keep\n");
    let (code, text) = s.edit("*** create a.ts\nnew\n");
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("file exists"), "{text}");
    assert_eq!(s.read("a.ts"), "keep\n");
}

#[test]
fn removing_every_line_of_a_block_removes_the_lines() {
    let s = Sandbox::new();
    s.write("a.ts", "a\nb\nc\n");
    let (code, text) = s.edit("*** a.ts\n a\n-b\n c\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "a\nc\n");
}

#[test]
fn ambiguous_hunk_is_reported_with_lines_and_nothing_is_written() {
    let s = Sandbox::new();
    s.write("a.ts", "x\ndup\ny\ndup\nz\n");
    s.write("b.ts", "ok\n");
    let (code, text) = s.edit("*** b.ts\n-ok\n+OK\n*** a.ts\n-dup\n+DUP\n");
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("1 of 2 edits failed; nothing was written"),
        "{text}"
    );
    assert!(text.contains("edit 2: "), "{text}");
    assert!(text.contains("hunk matched 2 times (line 2, 4)"), "{text}");
    assert_eq!(s.read("b.ts"), "ok\n");
    assert_eq!(s.read("a.ts"), "x\ndup\ny\ndup\nz\n");
}

#[test]
fn missing_hunks_are_all_reported_with_hints() {
    let s = Sandbox::new();
    s.write("a.ts", "alpha\nbeta\ngamma\n");
    let (code, text) = s.edit("*** a.ts\n-alpha\n-BETA\n+x\n@@\n-nothing like it\n+y\n");
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("2 of 2 edits failed"), "{text}");
    assert!(
        text.contains("edit 1: a.ts: hunk matched 0 times"),
        "{text}"
    );
    assert!(text.contains("anchor line 2 differs"), "{text}");
    assert!(text.contains("edit 2: "), "{text}");
    assert_eq!(s.read("a.ts"), "alpha\nbeta\ngamma\n");
}

#[test]
fn a_hunk_matches_whole_lines_only() {
    let s = Sandbox::new();
    s.write("a.ts", "  }\n}\n");
    let (code, text) = s.edit("*** a.ts\n-}\n+END\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "  }\nEND\n");
}

#[test]
fn empty_lines_inside_a_hunk_are_blank_context() {
    let s = Sandbox::new();
    s.write("a.ts", "a\n\nb\nc\n\nb\n");
    let (code, text) = s.edit("*** a.ts\n a\n\n-b\n+B\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "a\n\nB\nc\n\nb\n");
}

#[test]
fn content_lines_that_start_with_marker_characters() {
    let s = Sandbox::new();
    s.write("a.md", "*** title\n- item\n+ plus\n@@ keep\n");
    let (code, text) =
        s.edit("*** a.md\n-*** title\n+*** new title\n - item\n-+ plus\n++ plus!\n @@ keep\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.md"), "*** new title\n- item\n+ plus!\n@@ keep\n");
}

#[test]
fn malformed_line_is_named() {
    let s = Sandbox::new();
    s.write("a.ts", "x\n");
    let (code, text) = s.edit("*** a.ts\n-x\nbad line\n");
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("line 3:"), "{text}");
    assert!(text.contains("must start with"), "{text}");
    let (code, text) = s.edit("stray\n*** a.ts\n-x\n");
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("line 1:"), "{text}");
    assert_eq!(s.read("a.ts"), "x\n");
}

#[test]
fn hunk_without_locating_lines_is_rejected() {
    let s = Sandbox::new();
    s.write("a.ts", "x\n");
    let (code, text) = s.edit("*** a.ts\n+added\n");
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("at least one context"), "{text}");
}

#[test]
fn json_plans_still_work_and_edit_missing_file_fails() {
    let s = Sandbox::new();
    s.write("a.ts", "x\n");
    let (code, text) = s.edit(r#"{"edits":[{"path":"a.ts","old":"x","new":"y"}]}"#);
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "y\n");
    let (code, _) = s.edit("*** nope.ts\n-x\n+y\n");
    assert_ne!(code, 0);
    assert!(!s.exists("nope.ts"));
}

#[test]
fn fragment_renames_inside_a_line() {
    let s = Sandbox::new();
    s.write("a.ts", "const itemList = [];\nuse(items);\n");
    let (code, text) = s.edit("*** a.ts\n@@ old\nitemList\n@@ new\nentries\n@@ end\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "const entries = [];\nuse(items);\n");
}

#[test]
fn fragment_spans_lines_and_has_no_trailing_newline() {
    let s = Sandbox::new();
    s.write("a.ts", "a\nfoo(1,\n    2);\nz\n");
    // Lines are joined with \n; the text ends where the last line ends.
    let (code, text) = s.edit("*** a.ts\n@@ old\nfoo(1,\n    2);\n@@ new\nbar(1, 2);\n@@ end\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "a\nbar(1, 2);\nz\n");
    // An empty line before the marker adds a trailing newline to the text.
    let (code, text) = s.edit("*** a.ts\n@@ old\nbar(1, 2);\n\n@@ new\n\n@@ end\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "a\nz\n");
}

#[test]
fn fragment_all_replaces_every_match_and_plain_requires_one() {
    let s = Sandbox::new();
    s.write("a.ts", "x x\nx\n");
    let (code, text) = s.edit("*** a.ts\n@@ old\nx\n@@ new\ny\n@@ end\n");
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("matched 3 times"), "{text}");
    assert_eq!(s.read("a.ts"), "x x\nx\n");
    let (code, text) = s.edit("*** a.ts\n@@ old all\nx\n@@ new\ny\n@@ end\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "y y\ny\n");
}

#[test]
fn fragments_mix_with_line_hunks_in_one_file() {
    let s = Sandbox::new();
    s.write("a.ts", "one\ntwo\nthree\nlet itemList = 1;\nfive\n");
    let patch = "*** a.ts\n one\n-two\n+TWO\n@@ old\nitemList\n@@ new\nentries\n@@ end\n three\n let entries = 1;\n-five\n+FIVE\n";
    let (code, text) = s.edit(patch);
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "one\nTWO\nthree\nlet entries = 1;\nFIVE\n");
}

#[test]
fn fragment_may_contain_non_marker_at_lines_and_headers() {
    let s = Sandbox::new();
    s.write("a.ts", "a\n@@ old\n@@ new again\n*** x\nb\n");
    let patch =
        "*** a.ts\n@@ old\n@@ old\n@@ new again\n*** x\n@@ new\n@@ end again\n*** x\n@@ end\n";
    let (code, text) = s.edit(patch);
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "a\n@@ end again\n*** x\nb\n");
}

#[test]
fn fragment_in_crlf_file_and_crlf_patch() {
    let s = Sandbox::new();
    s.write("a.ts", "a\r\nfoo(1,\r\n  2);\r\nz\r\n");
    let (code, text) =
        s.edit("*** a.ts\r\n@@ old\r\nfoo(1,\r\n  2)\r\n@@ new\r\nbar()\r\n@@ end\r\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "a\r\nbar();\r\nz\r\n");
}

#[test]
fn unterminated_or_empty_fragment_is_rejected_and_nothing_written() {
    let s = Sandbox::new();
    s.write("a.ts", "abc\n");
    let (code, text) = s.edit("*** a.ts\n@@ old\nabc\n@@ new\nX\n");
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("@@ end"), "{text}");
    let (code, text) = s.edit("*** a.ts\n@@ old\n@@ new\nX\n@@ end\n");
    assert_eq!(code, 2, "{text}");
    assert_eq!(s.read("a.ts"), "abc\n");
}

#[test]
fn leading_at_header_before_first_hunk_is_ignored() {
    let s = Sandbox::new();
    s.write("a.ts", "one\ntwo\nthree\n");
    for header in ["@@", "@@ -1,3 +1,3 @@"] {
        s.write("a.ts", "one\ntwo\nthree\n");
        let (code, text) = s.edit(&format!("*** a.ts\n{header}\n one\n-two\n+TWO\n"));
        assert_eq!(code, 0, "{header}: {text}");
        assert_eq!(s.read("a.ts"), "one\nTWO\nthree\n");
    }
    s.write("a.ts", "one\ntwo\nthree\n");
    let (code, text) = s.edit("*** a.ts\n@@\n@@ -3 +3 @@\n-three\n+3\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "one\ntwo\n3\n");
}

#[test]
fn bare_plus_line_is_a_blank_added_line() {
    let s = Sandbox::new();
    s.write("a.ts", "one\ntwo\n");
    let (code, text) = s.edit("*** a.ts\n one\n+\n+new\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "one\n\nnew\ntwo\n");
}

#[test]
fn append_section_adds_text_at_the_end() {
    let s = Sandbox::new();
    s.write("a.ts", "one\ntwo");
    s.write("b.ts", "b\n");
    let (code, text) = s.edit("*** append a.ts\nthree\n\nfour\n*** b.ts\n-b\n+B\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.ts"), "one\ntwo\nthree\n\nfour\n");
    assert_eq!(s.read("b.ts"), "B\n");
}

#[test]
fn append_needs_a_path_and_an_existing_file() {
    let s = Sandbox::new();
    let (code, _) = s.edit("*** append \nx\n");
    assert_eq!(code, 2);
    let (code, _) = s.edit("*** append missing.ts\nx\n");
    assert_ne!(code, 0);
    assert!(!s.exists("missing.ts"));
}

#[test]
fn a_fragment_without_end_is_closed_by_the_next_old() {
    let s = Sandbox::new();
    s.write("a.txt", "v = 1\nx = aaa\ny = bbb\n");
    let (code, out) = s.edit(
        "*** a.txt\n@@ old\nv = 1\n@@ new\nv = 2\n@@ old\naaa\n@@ new\nAAA\n@@ old all\nbbb\n@@ new\nBBB\n@@ end\n",
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(s.read("a.txt"), "v = 2\nx = AAA\ny = BBB\n");
}

#[test]
fn a_fragment_without_any_end_still_fails() {
    let s = Sandbox::new();
    s.write("a.txt", "v = 1\n");
    let (code, out) = s.edit("*** a.txt\n@@ old\nv = 1\n@@ new\nv = 2\n");
    assert_ne!(code, 0);
    assert!(out.contains("@@ end"), "{out}");
    assert_eq!(s.read("a.txt"), "v = 1\n");
}

#[test]
fn a_hunk_may_cut_what_cannot_change_its_meaning() {
    let s = Sandbox::new();
    let file = "fn a() {\n    let total = read(x);\n    done(); // keep\n}\n";
    // A context line at either end places the hunk and stays whole.
    s.write("a.rs", file);
    let (code, text) =
        s.edit("*** a.rs\n total = read(x);\n-    done(); // keep\n+    stop(); // keep\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.rs"), file.replace("done", "stop"));
    assert!(
        text.contains("a.rs:3  +1 -1 lines (part of the line)"),
        "{text}"
    );
    s.write("a.rs", file);
    let (code, text) =
        s.edit("*** a.rs\n-    let total = read(x);\n+    let total = 1;\n     done();\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.rs"), file.replace("read(x)", "1"));

    // The replacement of a line without its indentation gets it.
    s.write("a.rs", file);
    let (code, text) = s.edit("*** a.rs\n-done(); // keep\n+stop();\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(s.read("a.rs"), file.replace("done(); // keep", "stop();"));

    // A whole line says nothing extra.
    s.write("a.rs", file);
    let (code, text) = s.edit("*** a.rs\n-    done(); // keep\n+    stop();\n");
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains("part of the line"), "{text}");
}

#[test]
fn cut_hunks_keep_line_ends_and_follow_each_other() {
    let s = Sandbox::new();
    s.write(
        "a.ts",
        "f {\r\n  a = 1;\r\n\tb = 2;\r\n  c = 3;\r\n  d = 4;",
    );
    let (code, text) =
        s.edit("*** a.ts\n-a = 1;\n+a = 10;\n@@\n-b = 2;\n+b = 20;\n@@\n-d = 4;\n+d = 40;\n");
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        s.read("a.ts"),
        "f {\r\n  a = 10;\r\n\tb = 20;\r\n  c = 3;\r\n  d = 40;"
    );
    assert_eq!(text.matches("(part of the line)").count(), 2, "{text}");
}

#[test]
fn a_cut_line_that_is_not_certain_stays_an_error() {
    let s = Sandbox::new();
    for (file, patch) in [
        // The same patch once more: the rest of the line would come twice.
        ("    return a + b\n", "-    return a\n+    return a + b\n"),
        ("import x as y\n", "-import x\n+import x as y\n"),
        (
            "retries = 3  # max\n",
            "-retries = 3\n+retries = 3  # max\n",
        ),
        // Whether the rest should stay is not said.
        ("x = foo(a, b)\n", "-x = foo(\n+x = bar(c)\n"),
        ("let total = read(x);\n", "-read(x)\n+read(z)\n"),
        ("x = 1.5\n", "-x = 1\n+x = 2\n"),
        ("x = a-b\n", "-x = a\n+x = c\n"),
        ("v = $foo\n", "-foo\n+bar\n"),
        ("a = -5\n", "--5\n+-6\n"),
        // The new lines have an indentation, or it is not known how many lack it.
        ("f:\n    return x\n", "-return x\n+    return y\n"),
        ("f:\n    x = 1\n", "-x = 1\n+y = 0\n+x = 2\n"),
        ("\t\tfoo()\n", "-\tfoo()\n+\tbar()\n"),
        ("f:\n    x = 1\n", "-x = 1\n"),
        ("f:\n    x = 1\n", "-x = 1\n+\n"),
        // One cut context line alone is no place for a new line.
        ("max = 1\n", " x = 1\n+y = 2\n"),
        ("f:\n    x = 1\n", " x = 1\n+y = 2\n"),
        ("f:\n    x = 1\n", "+y = 2\n x = 1\n"),
        // Something is added beyond the cut line, or the cut splits a word.
        ("a\nfoo(b, c)\n", " a\n foo(\n+  d\n"),
        ("if a: b()\nc\n", "+d\n b()\n c\n"),
        ("a\nx = 10\n", "-a\n+b\n x = 1\n"),
        ("max = 1\nb\n", " x = 1\n-b\n+c\n"),
        // The text occurs twice, or with other spacing or case.
        ("  a();\n  a();\n", "-a();\n+b();\n"),
        ("  a = 1;\n", "-a  = 1;\n+b;\n"),
        ("  a = 1;\n", "-A = 1;\n+b;\n"),
        // A blank context line is no part of another line.
        ("x\nif a {\n    b();\n}\n", " \n-if a {\n-    b();\n+c();\n"),
        // Only the first line may lack a start, only the last one an end.
        ("if a {\n    b();\n}\n", " if a\n-    b();\n+    c();\n"),
    ] {
        s.write("a.txt", file);
        let (code, text) = s.edit(&format!("*** a.txt\n{patch}"));
        assert_eq!(code, 2, "{file:?} {patch:?}: {text}");
        assert!(text.contains("hunk matched"), "{patch:?}: {text}");
        assert_eq!(s.read("a.txt"), file, "{patch:?}");
        // The same rules in the other formats.
        let (code, text) = s.edit(&format!(
            "*** Begin Patch\n*** Update File: a.txt\n{patch}*** End Patch\n"
        ));
        assert_eq!(code, 2, "{file:?} {patch:?}: {text}");
        assert_eq!(s.read("a.txt"), file, "{patch:?}");
    }
}

#[test]
fn an_empty_hunk_is_skipped_when_the_patch_changes_something() {
    let s = Sandbox::new();
    for patch in [
        "*** a.ts\n-one\n+ONE\n@@\n",
        "*** a.ts\n@@\n*** b.ts\n-one\n+ONE\n",
        "*** Begin Patch\n*** Update File: a.ts\n-one\n+ONE\n@@\n*** End Patch\n",
    ] {
        s.write("a.ts", "one\n");
        s.write("b.ts", "one\n");
        let (code, text) = s.edit(patch);
        assert_eq!(code, 0, "{patch:?}: {text}");
        assert_eq!(text.matches("skipped an empty hunk").count(), 1, "{text}");
        assert!(s.read("a.ts") == "ONE\n" || s.read("b.ts") == "ONE\n");
    }
    // Nothing but empty hunks is still an error.
    let (code, text) = s.edit("*** a.ts\n@@\n");
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("empty hunk"), "{text}");
}

#[test]
fn lines_without_a_prefix_are_named_before_an_empty_header() {
    let s = Sandbox::new();
    s.write("a.ts", "one\ntwo\n");
    // Indented lines read as context: they change nothing, so the first of them is wrong.
    let (code, text) = s.edit("*** a.ts\n  one\n  two\n@@\n");
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("line 2: "), "{text}");
    assert!(text.contains("starts with '-' or '+'"), "{text}");
    assert!(!text.contains("empty hunk"), "{text}");
}
