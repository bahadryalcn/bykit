//! `find --enclosing` renders declarations, preserves matches and respects paging.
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
    fn write(&self, path: &str, text: impl AsRef<[u8]>) {
        let full = self.root.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }
    /// The exit code, stdout and stderr.
    fn run(&self, args: &[&str]) -> (i32, String, String) {
        let output = cargo_bin_cmd!("bykit")
            .current_dir(self.root.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .env("BYKIT_STATS", "off")
            .env_remove("BYKIT_SCAN_DEADLINE_MS")
            .args(args)
            .output()
            .unwrap();
        (
            output.status.code().unwrap(),
            String::from_utf8(output.stdout).unwrap(),
            String::from_utf8(output.stderr).unwrap(),
        )
    }
    fn out(&self, args: &[&str]) -> String {
        let (code, out, err) = self.run(args);
        assert_eq!(code, 0, "{out}{err}");
        out
    }
}

/// A Rust file: a short function with two matches, a long one with one match in the middle.
fn rust_fixture(s: &Sandbox) {
    let mut text = String::from("use std::fmt;\n\n/// Adds.\nfn short(a: u32) -> u32 {\n    let b = needle(a);\n    needle(b)\n}\n\nfn long() {\n");
    for n in 0..80 {
        if n == 40 {
            text.push_str("    needle(40);\n");
        } else {
            text.push_str(&format!("    step({n});\n"));
        }
    }
    text.push_str("}\n");
    s.write("src/a.rs", text);
}

#[test]
fn a_short_declaration_prints_once_whole_with_its_matches_marked() {
    let s = Sandbox::new();
    rust_fixture(&s);
    let out = s.out(&["find", "needle", "src/a.rs", "--enclosing", "--max", "2"]);
    assert_eq!(
        out,
        "src/a.rs\n\
         3- /// Adds.\n\
         4- fn short(a: u32) -> u32 {\n\
         5:     let b = needle(a);\n\
         6:     needle(b)\n\
         7- }\n\
         (--max 2: first 2 of 3 matches)\n"
    );
}

#[test]
fn a_long_declaration_shows_its_first_line_and_the_lines_around_the_match() {
    let s = Sandbox::new();
    rust_fixture(&s);
    let out = s.out(&["find", "needle\\(40", "src/a.rs", "-W"]);
    assert_eq!(
        out,
        "src/a.rs\n\
         (long, lines 9-90: 8 of 82 shown; all: bykit read src/a.rs:9-90)\n\
         9- fn long() {\n\
         … 37 lines\n\
         47-     step(37);\n\
         48-     step(38);\n\
         49-     step(39);\n\
         50:     needle(40);\n\
         51-     step(41);\n\
         52-     step(42);\n\
         53-     step(43);\n"
    );
    // -C sets the lines around the match; --function-context is the git grep name.
    let out = s.out(&[
        "find",
        "needle\\(40",
        "src/a.rs",
        "--function-context",
        "-C",
        "1",
    ]);
    assert!(out.contains("(long, lines 9-90: 4 of 82 shown;"), "{out}");
    assert!(
        out.contains("… 39 lines\n49-     step(39);\n50:     needle(40);\n51-     step(41);\n"),
        "{out}"
    );
}

#[test]
fn a_match_outside_every_declaration_gets_context_lines() {
    let s = Sandbox::new();
    s.write(
        "notes.txt",
        "one\ntwo\nthree\nfour\nneedle\nsix\nseven\neight\nnine\n",
    );
    let out = s.out(&["find", "needle", "notes.txt", "-W"]);
    assert_eq!(
        out,
        "notes.txt\n2- two\n3- three\n4- four\n5: needle\n6- six\n7- seven\n8- eight\n"
    );
    // In a source file the context stops at the declaration next to the match.
    s.write("b.rs", "use a::needle;\nfn f() {\n    x();\n}\n");
    let out = s.out(&["find", "needle", "b.rs", "-W"]);
    assert_eq!(out, "b.rs\n1: use a::needle;\n");
}

#[test]
fn nested_matches_merge_into_the_outer_declaration() {
    let s = Sandbox::new();
    s.write(
        "c.py",
        "class needleBox:\n    amount = 1\n\n    def get(self):\n        return self.needle\n",
    );
    let out = s.out(&["find", "needle", "c.py", "-W"]);
    assert_eq!(
        out,
        "c.py\n1: class needleBox:\n2-     amount = 1\n3- \n4-     def get(self):\n5:         return self.needle\n"
    );
}

#[test]
fn a_page_ends_before_a_declaration_that_does_not_fit_and_the_next_one_starts_with_it() {
    let s = Sandbox::new();
    let mut text = String::new();
    for f in 0..12 {
        text.push_str(&format!("fn f{f}() {{\n"));
        for n in 0..8 {
            text.push_str(&format!("    let value_{n} = compute_something({n});\n"));
        }
        text.push_str("    needle();\n}\n\n");
    }
    s.write("d.rs", text);
    let mut page = 1;
    let mut seen = 0;
    loop {
        let (code, out, err) = s.run(&[
            "find",
            "needle",
            "d.rs",
            "-W",
            "--budget",
            "1200",
            "--page",
            &page.to_string(),
        ]);
        assert_eq!(code, 0, "{err}");
        let body: Vec<&str> = out
            .lines()
            .skip_while(|line| page == 1 && !line.is_empty())
            .filter(|line| !line.is_empty() && !line.starts_with("page "))
            .collect();
        // Every page holds whole functions: from `fn` to `}`, after the path.
        assert_eq!(body[0], "d.rs", "{out}");
        assert!(body[1].ends_with("() {"), "{out}");
        assert!(body.last().unwrap().ends_with("- }"), "{out}");
        seen += body.iter().filter(|line| line.contains(": ")).count();
        if !out.contains("next: --page") {
            break;
        }
        page += 1;
    }
    assert_eq!(seen, 12);
}

#[test]
fn the_flag_conflicts_with_output_modes_without_lines() {
    let s = Sandbox::new();
    s.write("f.txt", "needle\n");
    for flag in ["--files", "--count"] {
        let (code, out, err) = s.run(&["find", "needle", flag, "--enclosing"]);
        assert_eq!((code, out.as_str()), (2, ""));
        assert!(err.contains(flag) && err.contains("--enclosing"), "{err}");
    }
}

#[test]
fn a_large_file_keeps_the_exact_matches_instead_of_scanning_declarations() {
    let s = Sandbox::new();
    let mut text = "fn big() {\n    needle();\n".to_owned();
    for _ in 0..15_000 {
        text.push_str("    let value = f();\n");
    }
    text.push_str("}\n");
    s.write("big.rs", text);
    let out = s.out(&["find", "needle", "big.rs", "--enclosing", "-C", "0"]);
    assert_eq!(
        out,
        "big.rs\n2:     needle();\n(declaration unavailable; showing matching lines and context)\n"
    );
}

#[test]
fn a_name_with_few_matches_comes_with_its_declaration() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("tax.js"), "// rates\nfunction taxOf(cents, region) {\n  const rate = region === 'EU' ? 21 : 0;\n  return cents * rate / 100;\n}\nmodule.exports = { taxOf };\n").unwrap();
    std::fs::write(root.join("order.js"), "const { taxOf } = require('./tax');\nfunction total(subtotal) {\n  const tax = taxOf(subtotal, 'EU');\n  return subtotal + tax;\n}\n").unwrap();
    let find = |args: &[&str]| {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_bykit"))
            .arg("find")
            .args(args)
            .current_dir(root)
            .env("BYKIT_STATS", "off")
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let shown = find(&["taxOf", "."]);
    assert!(shown.contains("return cents * rate / 100;"), "{shown}");
    assert!(shown.contains("2- function total(subtotal) {"), "{shown}");
    // Only a use, or a view that was asked for: the bare lines.
    for args in [
        &["taxOf", "order.js"][..],
        &["subtotal", "."],
        &["taxOf", ".", "-C", "0"],
        &["taxOf", ".", "--all"],
        &["taxOf", ".", "-F"],
        &["taxOf", ".", "--budget", "200"],
        &["taxOf\\(", "."],
    ] {
        let shown = find(args);
        assert!(!shown.contains("- "), "{args:?}: {shown}");
    }
}
