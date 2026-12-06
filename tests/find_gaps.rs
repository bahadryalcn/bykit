//! Broken ignore rules at or below a search root, and word boundaries in patterns that need a
//! line break.
use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::Value;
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
        let full = self.root.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }
    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.path().join(path)).unwrap()
    }
    /// The exit code and stdout + stderr.
    fn run(&self, args: &[&str]) -> (i32, String) {
        let output = cargo_bin_cmd!("bykit")
            .current_dir(self.root.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .env_remove("BYKIT_SCAN_DEADLINE_MS")
            .args(args)
            .output()
            .unwrap();
        let text = [output.stdout, output.stderr].concat();
        (
            output.status.code().unwrap(),
            String::from_utf8(text).unwrap(),
        )
    }
}

const NONE: &[&str] = &[];
const RULE: &str = "error parsing glob '[z-a].txt': invalid range; 'z' > 'a'";

fn note(place: &str) -> String {
    format!("skipped 1 broken ignore rule, e.g. {place}: {RULE}")
}

#[test]
fn find_reports_a_broken_ignore_rule_at_or_below_the_root() {
    let s = Sandbox::new();
    s.write("a.txt", "needle\n");
    s.write("sub/b.txt", "needle\n");
    s.write("sub/c.log", "needle\n");
    s.write("sub/d.tmp", "needle\n");
    for (file, roots) in [
        (".gitignore", NONE),
        ("sub/.gitignore", NONE),
        ("sub/.gitignore", &["sub"][..]),
        ("sub/.ignore", &["."][..]),
        // The same rule, at one root and above the other.
        (".gitignore", &[".", "sub"][..]),
    ] {
        s.write(file, "*.log\n[z-a].txt\n*.tmp\n");
        let note = note(&format!("{file} line 2"));
        for mode in [NONE, &["--files"], &["--count"], &["--all"]] {
            let args = [&["find", "needle"], roots, mode].concat();
            let (code, out) = s.run(&args);
            assert_eq!(code, 0, "{args:?}: {out}");
            assert_eq!(out.matches(&note).count(), 1, "{args:?}: {out}");
            assert!(out.contains("sub/b.txt"), "{args:?}: {out}");
            // The rules around the broken one still apply.
            assert!(!out.contains("c.log"), "{args:?}: {out}");
            assert!(!out.contains("d.tmp"), "{args:?}: {out}");
        }
        let args = [&["find", "needle"], roots, &["--json"]].concat();
        let (code, out) = s.run(&args);
        let value: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((code, &value["partial"]), (0, &Value::Bool(true)), "{out}");
        assert!(value["output"].as_str().unwrap().contains(&note), "{out}");
        let (code, out) = s.run(&[&["find", "absent"], roots].concat());
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("no matches") && out.contains(&note), "{out}");
        fs::remove_file(s.root.path().join(file)).unwrap();
    }
    let (code, out) = s.run(&["find", "needle"]);
    assert_eq!((code, out.contains("skipped")), (0, false), "{out}");
}

#[test]
fn replace_refuses_to_write_only_where_a_broken_rule_may_apply() {
    let s = Sandbox::new();
    s.write("src/a.txt", "needle\n");
    s.write("vendor/.gitignore", "*.log\n[z-a].txt\n");
    s.write("vendor/b.log", "needle\n");
    s.write("vendor/c.txt", "other\n");
    let note = note("vendor/.gitignore line 2");

    let (code, out) = s.run(&["replace", "absent", "pin"]);
    assert_eq!((code, out), (0, format!("0 matches\n({note})\n")));
    // The rule can't apply to a file outside its folder.
    let (code, out) = s.run(&["replace", "needle", "pin"]);
    let start = format!("1 matches in 1 files (dry run)\n({note})\nsrc/a.txt (1 matches)\n");
    assert!(code == 0 && out.starts_with(&start), "{code}: {out}");
    let (code, out) = s.run(&["replace", "needle", "pin", "--apply"]);
    let start = format!("1 matches in 1 files (applied)\n({note})\nsrc/a.txt: 1");
    assert!(code == 0 && out.starts_with(&start), "{code}: {out}");
    assert_eq!(s.read("src/a.txt"), "pin\n");
    assert_eq!(s.read("vendor/b.log"), "needle\n");

    s.write("src/a.txt", "needle\n");
    s.write("vendor/c.txt", "needle\n");
    let refuses = format!("({note}; --apply refuses)");
    let (code, out) = s.run(&["replace", "needle", "pin"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(out.lines().nth(1), Some(refuses.as_str()), "{out}");
    let (code, out) = s.run(&["replace", "needle", "pin", "--json"]);
    let value: Value = serde_json::from_str(&out).unwrap();
    let text = value["output"].as_str().unwrap();
    assert!(code == 0 && text.contains(&refuses), "{code}: {out}");
    let (code, out) = s.run(&["replace", "needle", "pin", "--apply"]);
    let error =
        format!("error: {note}; it may apply to files with matches, so nothing was written");
    assert!(code == 1 && out.starts_with(&error), "{code}: {out}");
    // Not even the file outside.
    assert_eq!(s.read("src/a.txt"), "needle\n");
    assert_eq!(s.read("vendor/c.txt"), "needle\n");

    // A file that is named itself is never ignored.
    let (code, out) = s.run(&["replace", "needle", "pin", "vendor/c.txt", "--apply"]);
    assert_eq!((code, out.contains("skipped")), (0, false), "{out}");
    assert_eq!(s.read("vendor/c.txt"), "pin\n");
}

#[test]
fn mv_refs_reports_a_broken_ignore_rule_and_goes_on() {
    let note = note(".gitignore line 1");
    for mode in [NONE, &["--all"], &["--json"]] {
        let s = Sandbox::new();
        s.write(".gitignore", "[z-a].txt\n*.log\n");
        s.write("old.ts", "export const a = 1;\n");
        s.write("user.ts", "import { a } from \"./old\";\n");
        s.write("user.log", "import { a } from \"./old\";\n");
        let (code, out) = s.run(&[&["mv", "old.ts", "new.ts", "--refs"], mode].concat());
        assert_eq!(code, 0, "{mode:?}: {out}");
        assert_eq!(s.read("new.ts"), "export const a = 1;\n");
        let text = if mode.contains(&"--json") {
            let value: Value = serde_json::from_str(&out).unwrap();
            assert_eq!(value["partial"], true, "{out}");
            value["output"].as_str().unwrap().to_owned()
        } else {
            out
        };
        assert!(text.contains("moved old.ts -> new.ts"), "{text}");
        assert!(text.contains("user.ts"), "{mode:?}: {text}");
        assert_eq!(text.matches(&note).count(), 1, "{mode:?}: {text}");
        assert!(!text.contains("user.log"), "{mode:?}: {text}");
        assert!(!text.contains("stopped after"), "{mode:?}: {text}");
    }
}

#[test]
fn word_boundaries_count_when_a_pattern_needs_a_line_break() {
    let s = Sandbox::new();
    s.write("a.txt", "foo bar\nak b\n");
    for pattern in [
        r"foo\b\n?bar",
        r"foo\b[\nb]",
        r"foo\b(?:b|\n)",
        r"(?:foo\b\n?){2,900}",
        "foo\\\nbar",
    ] {
        let (code, out) = s.run(&["find", pattern]);
        assert_eq!(code, 2, "{pattern:?}: {out}");
        assert!(out.contains("needs a line break"), "{pattern:?}: {out}");
    }
    for pattern in [
        r"foo\b\s\bbar",
        r"foo\b[\n ]bar",
        r"(?:foo\b\n?){1,900}",
        r"\bfoo\b|\n",
        r"(?-u:foo\b)[\n\x20]bar",
    ] {
        let (code, out) = s.run(&["find", pattern]);
        assert_eq!(code, 0, "{pattern:?}: {out}");
        assert!(out.contains("a.txt\n1: foo bar\n"), "{pattern:?}: {out}");
    }
    // `-i` is part of the check: without it, this class matches nothing.
    let (code, out) = s.run(&["find", "-i", r"a(?:[K&&k]|\n)\b"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("a.txt\n2: ak b\n"), "{out}");
    // These can never match, with or without a line break.
    for pattern in [r"foo\bbar\n", r"\b{start}\n"] {
        let none = (1, "no matches\n".into());
        assert_eq!(s.run(&["find", pattern]), none, "{pattern:?}");
    }
}
