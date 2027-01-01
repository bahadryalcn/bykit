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

#[test]
fn repeated_patterns_count_files_and_lines_independently() {
    let s = Sandbox::new();
    s.write("src/a.js", "a+ a+\nboth a+\nBOTH\n");
    s.write("src/b.js", "both\n");
    s.write("src/extra.txt", "both a+\n");
    let args = [
        "find", "-ciF", "-e", "a+", "-e", "both", "-e", "absent", "-g", "*.js", "--", "src",
        "src/a.js",
    ];
    let (code, text) = s.run(&args);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text.trim(),
        "\"a+\": 1 file, 2 lines, 3 matches, e.g. src/a.js:1: a+ a+\n\"both\": 2 files, 3 lines, 3 matches, e.g. src/a.js:2: both a+\n\"absent\": 0 files, 0 lines, 0 matches\nnote: scanned 2 text files for all patterns"
    );
    let (_, json) = s.run(&[&["--json"][..], &args].concat());
    let parsed: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed["scannedFiles"], 2);
    assert_eq!(parsed["binaryFiles"], 0);
    assert_eq!(
        parsed["counts"],
        serde_json::json!([
            {"pattern":"a+", "files":1, "lines":2,"matches":3},
            {"pattern":"both", "files":2, "lines":3,"matches":3},
            {"pattern":"absent", "files":0, "lines":0,"matches":0}
        ]),
        "{json}"
    );
}

#[test]
fn repeated_counts_distinguish_regex_occurrences_from_matching_lines() {
    let s = Sandbox::new();
    s.write(
        "src/one.js",
        "function example_a(){} function example_b(){}\r\nend\r\n",
    );
    s.write("src/two.txt", "function example_c(){}\n");
    let (code, text) = s.run(&[
        "find",
        "-c",
        "-e",
        r"function\s+example_\w+",
        "-e",
        "^end$",
        "-g",
        "*.js",
        "src",
        "--json",
    ]);
    assert_eq!(code, 0, "{text}");
    let json: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["counts"][0]["files"], 1);
    assert_eq!(json["counts"][0]["lines"], 1);
    assert_eq!(json["counts"][0]["matches"], 2);
    assert_eq!(json["counts"][1]["matches"], 1);
    assert_eq!(json["total"], 2);
}

#[test]
fn repeated_patterns_preserve_search_encoding_and_line_semantics() {
    let s = Sandbox::new();
    s.write(
        "big",
        &format!("{}\nbeta\nbeta alpha\n", "alpha\n".repeat(12000)),
    );
    s.write("bom", "\u{feff}alpha beta\n");
    let wide: Vec<_> = "\u{feff}alpha\nbeta\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    fs::write(s.root.path().join("wide"), wide).unwrap();
    s.write("binary", "alpha beta\0\n");
    let (code, text) = s.run(&[
        "rg", "-c", "-e", "^alpha", "-e", "beta$", "-e", "^alpha", ".",
    ]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text.lines().collect::<Vec<_>>(),
        [
            "\"^alpha\": 3 files, 12002 lines, 12002 matches, e.g. big:1: alpha",
            "\"beta$\": 3 files, 3 lines, 3 matches, e.g. big:12002: beta",
            "\"^alpha\": 3 files, 12002 lines, 12002 matches, e.g. big:1: alpha",
            "note: scanned 3 text files for all patterns, 1 binary"
        ]
    );
}

#[test]
fn language_counts_include_js_modules_without_extra_scans() {
    let s = Sandbox::new();
    for name in [
        "src/test.js",
        "src/lib/a.cjs",
        "src/lib/b.mjs",
        "src/ignored.ts",
    ] {
        s.write(name, "function work(x) { return work(x); }\n");
    }
    s.write("src/extra.js", "const y = 1;\n");
    let (code, text) = s.run(&[
        "find", "-c", "-e", "function", "-e", "work", "src", "-t", "js", "--json",
    ]);
    assert_eq!(code, 0, "{text}");
    let data: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(data["scannedFiles"], 4);
    assert_eq!(data["counts"][0]["files"], 3);
    assert_eq!(data["counts"][1]["matches"], 6);
}

#[test]
fn repeated_patterns_without_count_find_lines_with_any_of_them() {
    let s = Sandbox::new();
    s.write("a.js", "const alpha = 1;\nconst Beta = 2;\nf(x);\nBETA\n");
    let (code, text) = s.run(&["find", "-e", "alpha", "-e", "Beta", "."]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(text, "a.js\n1: const alpha = 1;\n2: const Beta = 2;\n");
    // -F keeps each pattern as text.
    let (code, text) = s.run(&["find", "-F", "-e", "f(x)", "-e", "alpha =", "."]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("1: const alpha") && text.contains("3: f(x);") && !text.contains("2:"),
        "{text}"
    );
    // An inline flag holds for its own pattern.
    let (_, text) = s.run(&["find", "-e", "(?i)ALPHA", "-e", "Beta", "."]);
    assert!(
        text.contains("1: const alpha") && text.contains("2: const Beta") && !text.contains("4:"),
        "{text}"
    );
    let (code, text) = s.run(&["find", "-l", "-e", "alpha", "-e", "nothing"]);
    assert_eq!((code, text.as_str()), (0, "a.js\n"));
    assert_eq!(s.run(&["find", "-e", "none", "-e", "nothing"]).0, 1);
    assert_eq!(s.run(&["find", "-e", "alpha", "-e", r"(o)\1"]).0, 2);
}

#[test]
fn a_type_can_be_an_extension() {
    let s = Sandbox::new();
    for name in ["a.rs", "b.jsx", "c.js", "d.mjs", "e.txt"] {
        s.write(name, "word\n");
    }
    for (kind, files) in [
        ("rs", &["a.rs"][..]),
        ("rust", &["a.rs"]),
        (".rs", &["a.rs"]),
        ("*.jsx", &["b.jsx"]),
        ("mjs", &["d.mjs"]),
        // The name of a type keeps all its extensions.
        ("js", &["b.jsx", "c.js", "d.mjs"]),
    ] {
        let (code, text) = s.run(&["find", "-c", "-e", "word", ".", "-t", kind, "--json"]);
        assert_eq!(code, 0, "{kind}: {text}");
        let data: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(data["total"], files.len(), "{kind}: {text}");
        let (_, listed) = s.run(&["find", "word", "-t", kind]);
        for file in files {
            assert!(listed.contains(file), "{kind}: {listed}");
        }
    }
    // A limit or a misspelled type is an error, not a search without files.
    for kind in ["100", "rustt", ""] {
        let (code, text) = s.run(&["find", "word", "-t", kind]);
        assert_eq!(code, 2, "{kind}: {text}");
        assert!(
            text.contains("unrecognized file type") && text.contains("such as rust or tsx"),
            "{kind}: {text}"
        );
    }
}

#[test]
fn zero_counts_distinguish_empty_selection_from_no_matches() {
    let s = Sandbox::new();
    s.write("src/a.js", "const price = 2;\n");
    let start = &["find", "-c", "-e", "missing", "-e", "absent"][..];
    let (code, no_selection) = s.run(&[start, &["-g", "src"]].concat());
    assert_eq!(code, 1);
    assert!(no_selection.contains("no files selected"), "{no_selection}");
    let (code, no_hits) = s.run(&[start, &["src", "-g", "*.js"]].concat());
    assert_eq!(code, 1);
    assert!(
        no_hits.contains("scanned 1 text file for all patterns"),
        "{no_hits}"
    );
    let (_, machine) = s.run(&[start, &["src", "--json"]].concat());
    let data: Value = serde_json::from_str(&machine).unwrap();
    assert_eq!(data["scannedFiles"], 1);
    assert_eq!(data["total"], 0);
}

#[test]
fn repeated_patterns_validate_and_report_partial_counts() {
    let s = Sandbox::new();
    s.write("a", "ok\n");
    let (code, text) = s.run(&["find", "-c", "-e", "ok", "-e", "no", "a", "missing"]);
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("missing") && text.contains("1 file, 1 line"),
        "{text}"
    );
    assert!(!text.contains("note: scanned"));
    let (code, text) = s.run(&["find", "-c", "-e", "no", "-e", "none", "a"]);
    assert_eq!(code, 1, "{text}");
    assert_eq!(text.matches("0 files, 0 lines").count(), 2);
    assert_eq!(s.run(&["find", "-c", "-e", "ok", "-e", r"(o)\1"]).0, 2);
    let mut many = vec!["find", "-c"];
    for _ in 0..33 {
        many.extend(["-e", "ok"]);
    }
    assert_eq!(s.run(&many).0, 2);
}

#[test]
fn multi_file_counts_show_matching_line_total_without_altering_stdout() {
    let s = Sandbox::new();
    s.write("a.rs", "needle needle\nneedle\nno\n");
    s.write("b.rs", "needle\n");
    let result = cargo_bin_cmd!("bykit")
        .current_dir(s.root.path())
        .env("BYKIT_STATS", "off")
        .args(["find", "-c", "-e", "needle", "--", "."])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(result.stdout, b"a.rs: 2\nb.rs: 1\n");
    assert_eq!(
        result.stderr,
        b"note: 3 matching lines total, e.g. a.rs:1: needle needle\n"
    );
    for flags in [
        &["--json"][..],
        &["--all"],
        &["--page", "1"],
        &["--budget", "1000"],
        &["a.rs"],
        &["a.rs", "b.rs", "missing.rs"],
    ] {
        let (_, output) = s.run(&[&["find", "-c", "needle"][..], flags].concat());
        assert!(
            !output.contains("matching lines total"),
            "{flags:?}: {output}"
        );
    }
}

#[test]
fn rg_alias_handles_provider_searches_without_external_ripgrep() {
    let s = Sandbox::new();
    s.write(
        "src/diff.rs",
        "fn write_branches() {}\nconst SPACES: usize = 16;\n",
    );
    s.write("src/sql.rs", "rows_label rows_label\nrows_label\n");
    s.write(
        "lock.json",
        "\"node_modules/astro\": {\n  \"version\": \"7.5.1\"\n}\n",
    );
    for (args, evidence) in [
        (
            &["-n", "SPACES|write_branches", "src/diff.rs"][..],
            "SPACES",
        ),
        (&["-c", "rows_label", "src"][..], "sql.rs: 2"),
        (
            &["-n", "-A", "5", "\"node_modules/astro\"", "lock.json"][..],
            "7.5.1",
        ),
        (&["-e", "-missing", "--", "src"][..], "no matches"),
    ] {
        let expected = s.run(&[&["find"][..], args].concat());
        let output = cargo_bin_cmd!("bykit")
            .current_dir(s.root.path())
            .env("PATH", "")
            .env("BYKIT_STATS", "off")
            .arg("rg")
            .args(args)
            .output()
            .unwrap();
        let text = String::from_utf8([output.stdout, output.stderr].concat()).unwrap();
        assert_eq!(
            (output.status.code().unwrap(), text.as_str()),
            (expected.0, expected.1.as_str())
        );
        assert!(text.contains(evidence), "{text}");
    }
}

#[test]
fn max_keeps_exact_totals_path_order_and_clipping_after_cutoff() {
    let s = Sandbox::new();
    s.write("first.txt", "hit first\r\n");
    for (name, n) in [("short.txt", 50), ("long.txt", 12000)] {
        s.write(
            name,
            &format!("{}hit {}\n", "hit ok\r\n".repeat(n), "ş".repeat(220)),
        );
        for pattern in ["hit", "^hit"] {
            let (code, out) = s.run(&["find", pattern, name, "first.txt", "--max", "3", "--all"]);
            assert_eq!(code, 0, "{out}");
            assert!(out.contains("first.txt\n1: hit first\n"), "{out}");
            assert!(
                out.contains(&format!("{name}\n1: hit ok\n2: hit ok\n")),
                "{out}"
            );
            assert_eq!(out.matches("hit ok").count(), 2, "{out}");
            assert!(
                out.contains(&format!("first 3 of {} matches", n + 2)),
                "{out}"
            );
            assert!(out.contains("long lines clipped"), "{out}");
        }
    }
    s.write("unicode.txt", &format!("hit\nhit {}\n", "ş".repeat(150)));
    let (code, out) = s.run(&["find", "hit", "unicode.txt", "--max", "1", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("clipped"), "{out}");
}

#[test]
fn explicit_files_match_walker_order_filters_and_diagnostics() {
    let s = Sandbox::new();
    s.write(".gitignore", "ignored.txt\n");
    s.write("ignored.txt", "needle\n");
    s.write("a.txt", "önce\r\nneedle needle\r\nsonra\r\n");
    s.write("z.txt", "needle\nother\nneedle\n");
    s.write("empty.txt", "");
    let paths = ["z.txt", "./a.txt", "ignored.txt", "empty.txt", "a.txt"];
    for mode in [
        &["--all"][..],
        &["--count", "--all"],
        &["--files", "--all"],
        &["-C", "1", "--all"],
        &["--max", "2"],
    ] {
        let mut args = vec!["find", "needle"];
        args.extend(paths);
        args.extend_from_slice(mode);
        let plain = s.run(&args);
        assert_eq!(plain.0, 0, "{args:?}: {}", plain.1);
        assert!(plain.1.contains("ignored.txt"), "{}", plain.1);
        assert_eq!(plain.1.matches("a.txt").count(), 1, "{}", plain.1);
        // A matching filter forces the normal walker for the same explicit roots.
        args.extend(["--glob", "*.txt"]);
        assert_eq!(s.run(&args), plain, "{args:?}");
    }
    let (code, partial) = s.run(&["find", "needle", "missing.txt", "z.txt", "--all"]);
    assert_ne!(code, 0);
    assert!(
        partial.contains("missing.txt") && partial.contains("z.txt"),
        "{partial}"
    );
}

#[test]
fn literal_find_keeps_unicode_byte_offsets_and_line_counts() {
    let s = Sandbox::new();
    let line = format!("{}a+b😄{}", "ğ".repeat(250), "ş".repeat(250));
    s.write(
        "long.txt",
        &format!("{}{}\r\n{}", "skip\n".repeat(900), line, line),
    );
    let (code, shown) = s.run(&["find", "a+b😄", "long.txt", "--literal", "--all"]);
    assert_eq!(code, 0, "{shown}");
    assert!(shown.contains("901:") && shown.contains("902:"), "{shown}");
    assert_eq!(shown.matches("a+b😄").count(), 2, "{shown}");
    let regex = s.run(&["find", r"a\+b😄", "long.txt", "--all"]);
    assert_eq!((code, shown), regex);
}

#[test]
fn index_size_never_changes_find_results_or_ignore_diagnostics() {
    let s = Sandbox::new();
    s.write(".git/config", "needle\n");
    s.write(".gitignore", "*.tmp\n");
    s.write("ignored.tmp", "needle\n");
    s.write(".hidden/note", "needle\n");
    s.write("src/untracked.rs", "  needle\nneedle\n");
    s.write("src/.ignore", "[z-a].txt\n");
    let cases: &[&[&str]] = &[
        &["find", "needle", ".", "--all"],
        &["find", "needle", "--count", "--all", "--json"],
        &["find", "needle", "--files", "--all"],
        &["find", "needle", "--budget", "200"],
        &["find", "--files", ".", "--all"],
    ];
    let baseline: Vec<_> = cases.iter().map(|args| s.run(args)).collect();
    let (code, text) = &baseline[0];
    assert_eq!(*code, 0, "{text}");
    assert!(text.contains(".hidden/note") && text.contains("src/untracked.rs"));
    assert!(text.contains("broken ignore rule"));
    assert!(!text.contains("ignored.tmp") && !text.contains(".git/config"));
    // Index contents are deliberately invalid. Only the scheduling hint varies.
    for size in [4096, 512 * 1024] {
        s.write(".git/index", &"x".repeat(size));
        for (args, expected) in cases.iter().zip(&baseline) {
            assert_eq!(&s.run(args), expected, "index size {size}, {args:?}");
        }
    }
}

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
    let start = format!("1 match in 1 file (dry run)\n({note})\nsrc/a.txt (1 match)\n");
    assert!(code == 0 && out.starts_with(&start), "{code}: {out}");
    let (code, out) = s.run(&["replace", "needle", "pin", "--apply"]);
    let start = format!("1 match in 1 file (applied)\n({note})\nsrc/a.txt: 1");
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

#[test]
fn find_single_pass_matches_two_pass_across_modes_and_edge_cases() {
    let s = Sandbox::new();
    s.write(".gitignore", "ignored/\n*.log\n");
    s.write("ignored/skip.ts", "useTranslation()\n");
    s.write("noise.log", "useTranslation()\n");
    // Multiple nested directories to exercise parallel ordering.
    for (path, text) in [
        ("src/b/two.ts", "head\nuseTranslation()\ntail\n"),
        ("src/a/one.ts", "useTranslation()\nmid\nuseTranslation()\n"),
        ("src/a/clean.ts", "nothing here\n"),
        ("src/c/crlf.rs", "alpha\r\nuseTranslation\r\nbeta\r\n"),
        (
            "src/c/long.ts",
            &format!("{}useTranslation{}\n", "x".repeat(120), "y".repeat(120)),
        ),
    ] {
        s.write(path, text);
    }
    // Non-UTF-8 matching line (lossy display + long-line clipping).
    let long_latin1 = [
        &b"a".repeat(120)[..],
        b"caf\xe9 useTranslation ",
        &b"b".repeat(120)[..],
        b"\n",
    ]
    .concat();
    let latin1_path = s.root.path().join("src/d/latin1.txt");
    fs::create_dir_all(latin1_path.parent().unwrap()).unwrap();
    fs::write(&latin1_path, &long_latin1).unwrap();

    // Strip the `--all` header line (`N matches in M files, ~X chars`) so bodies compare directly.
    let strip_all_head = |out: &str| {
        out.split_once('\n')
            .map_or(out, |(_, rest)| rest)
            .to_owned()
    };
    let strip_summary_tail = |out: &str| {
        let mut lines: Vec<&str> = out.lines().collect();
        if lines
            .last()
            .is_some_and(|l| !l.starts_with('(') && (l.ends_with("files") || l.ends_with("file")))
        {
            lines.pop();
        }
        format!("{}\n", lines.join("\n"))
    };

    for args in [
        &["find", "useTranslation", "."][..],
        &["find", "useTranslation", ".", "--files"][..],
        &["find", "useTranslation", ".", "--count"][..],
        &["find", "useTranslation", ".", "--max", "3"][..],
        &["find", "useTranslation", ".", "-C", "1"][..],
        &["find", "useTranslation$", "."][..],
        &["find", "useTranslation", ".", "--chars", "60"][..],
        &[
            "find",
            "useTranslation",
            ".",
            "--glob",
            "*.ts",
            "--glob",
            "!*two*",
        ][..],
        &["find", "useTranslation", ".", "--type", "rust"][..],
        &["find", "useTranslation", "src/**/*.ts"][..],
    ] {
        let two_pass_args = [args, &["--budget", "100000"]].concat();
        let one_pass_args = [args, &["--all"]].concat();
        let (c2, out2) = s.run(&two_pass_args);
        let (c1, out1) = s.run(&one_pass_args);
        assert_eq!((c2, c1), (0, 0), "{args:?}\ntwo: {out2}\none: {out1}");
        assert_eq!(
            strip_summary_tail(&out2),
            strip_all_head(&out1),
            "mismatch for {args:?}"
        );
    }

    // Long-line clipping still centers around the match and reports clipping.
    let (code, clipped) = s.run(&["find", "useTranslation", ".", "--chars", "60", "--all"]);
    assert_eq!(code, 0, "{clipped}");
    assert!(clipped.contains("src/c/long.ts"), "{clipped}");
    assert!(clipped.contains("src/d/latin1.txt"), "{clipped}");
    assert!(
        clipped.contains("long lines clipped to 60 chars"),
        "{clipped}"
    );
    assert!(clipped.contains("caf\u{fffd} useTranslation"), "{clipped}");

    // Single-file search works (including an ignored file named explicitly).
    for extra in [&[][..], &["--all"][..]] {
        let args = [&["find", "useTranslation", "noise.log"], extra].concat();
        let (code, out) = s.run(&args);
        assert_eq!(code, 0, "{args:?}: {out}");
        assert!(out.contains("noise.log\n1: useTranslation()\n"), "{out}");
    }

    // Overlapping roots deduplicate cleanly under both `--all` and paged mode.
    for extra in [&[][..], &["--all"][..]] {
        let args = [&["find", "useTranslation", ".", "src/a"], extra].concat();
        let (code, out) = s.run(&args);
        assert_eq!(code, 0, "{args:?}: {out}");
        assert_eq!(out.matches("src/a/one.ts").count(), 1, "{args:?}: {out}");
    }

    // Unknown `--type` still fails even though empty `types` skips `TypesBuilder`.
    let (code, out) = s.run(&["find", "useTranslation", ".", "--type", "not_a_real_type"]);
    assert_eq!(code, 2, "{out}");

    // Lazy directory index still renders when output spans multiple pages.
    let (code, paged) = s.run(&["find", "useTranslation", ".", "--budget", "250"]);
    assert_eq!(code, 0, "{paged}");
    assert!(paged.contains("; where:\n"), "{paged}");
    assert!(paged.contains("src/"), "{paged}");
}

#[test]
fn find_preserves_prefix_order_enclosing_and_escaped_dollar() {
    let s = Sandbox::new();
    s.write(".gitignore", "[z-a].txt\n");
    s.write("src/lib.rs", "fn demo() {\n    let price = \"$10\";\n}\n");

    // Both missing path and broken ignore rule: missing note precedes skipped note in `--all`.
    let (code, out) = s.run(&["find", "demo", "missing_dir", "src", "--all"]);
    assert_eq!(code, 2, "{out}");
    let missing_at = out
        .find("path does not exist, not searched: missing_dir")
        .unwrap();
    let skipped_at = out.find("(skipped 1 broken ignore rule").unwrap();
    assert!(missing_at < skipped_at, "{out}");
    assert!(out.contains("src/lib.rs\n1: fn demo()"), "{out}");

    // Same query with zero hits keeps both notes and reports `no matches`.
    let (code, out) = s.run(&["find", "absent_token", "missing_dir", "src", "--all"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("no matches"), "{out}");

    // `--enclosing` keeps matching lines under both paged and `--all`.
    for extra in [&[][..], &["--all"][..]] {
        let args = [&["find", "price", "src", "--enclosing"], extra].concat();
        let (code, out) = s.run(&args);
        assert_eq!(code, 0, "{args:?}: {out}");
        assert!(out.contains("fn demo()"), "{args:?}: {out}");
        assert!(out.contains("let price"), "{args:?}: {out}");
    }

    // Escaped `\$` matches literally without false CRLF anchor fallback.
    s.write("src/crlf.txt", "cost $10\r\nother\r\n");
    let (code, out) = s.run(&["find", r"\$10", "src/crlf.txt", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("1: cost $10"), "{out}");
}

#[test]
fn find_fast_path_preserves_bom_utf16_binary_large_files_unicode_and_context() {
    let s = Sandbox::new();
    let write_bytes = |path: &str, bytes: &[u8]| {
        let full = s.root.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, bytes).unwrap();
    };

    // 1. Empty file and BOM-only file (must not match or panic).
    write_bytes("00_empty.txt", b"");
    write_bytes("01_bom_only.txt", b"\xEF\xBB\xBF");

    // 2. UTF-8 BOM file: BOM stripped on line 1, exact line numbers preserved.
    write_bytes(
        "02_utf8_bom.ts",
        b"\xEF\xBB\xBFimport { useTranslation } from 'i18n';\nplain\nexport function C13() { useTranslation(); useTranslation(); }\n",
    );

    // 3. UTF-16 LE & UTF-16 BE BOM files (must fall back to Searcher transcoding).
    let encode_utf16 = |text: &str, le: bool| -> Vec<u8> {
        let mut out = if le {
            vec![0xFF, 0xFE]
        } else {
            vec![0xFE, 0xFF]
        };
        for unit in text.encode_utf16() {
            out.extend_from_slice(&if le {
                unit.to_le_bytes()
            } else {
                unit.to_be_bytes()
            });
        }
        out
    };
    write_bytes(
        "03_utf16_le.ts",
        &encode_utf16(
            "head\nconst t = useTranslation();\nexport function C27() {}\n",
            true,
        ),
    );
    write_bytes(
        "04_utf16_be.ts",
        &encode_utf16("const t = useTranslation();\n", false),
    );

    // 4. Small binary file with match BEFORE NUL byte: must be skipped as binary (0 matches).
    write_bytes(
        "05_binary_small.bin",
        b"useTranslation()\nexport function C37() {}\n\x00binary payload\n",
    );

    // 5. No trailing newline + multiple matches on one line + blank context lines.
    write_bytes(
        "06_context.ts",
        b"ctx0\n\nuseTranslation() and useTranslation()\nafter1\nmiddle\nbefore2\nuseTranslation()",
    );

    // 6. Exact 64 KiB file and > 64 KiB file (~80 KiB) exercising Searcher fallback.
    let pad_line = "const filler = '0123456789abcdef0123456789abcdef';\n"; // 51 bytes
    let mut exact_64k = String::from("const a = useTranslation();\n");
    while exact_64k.len() + pad_line.len() <= 65_536 {
        exact_64k.push_str(pad_line);
    }
    while exact_64k.len() < 65_536 {
        exact_64k.push('x');
    }
    assert_eq!(exact_64k.len(), 65_536);
    write_bytes("07_exact_64k.ts", exact_64k.as_bytes());

    let mut large_80k = String::from("const start = useTranslation();\n");
    while large_80k.len() < 80_000 {
        large_80k.push_str(pad_line);
    }
    large_80k.push_str("export function C97() { return useTranslation(); }\n");
    write_bytes("08_large_80k.ts", large_80k.as_bytes());

    // 7. Unicode case-insensitive file (including Kelvin sign U+212A matching `-i k`).
    s.write("09_unicode.txt", "CAFÉ useTranslation\n\u{212a}elvin\n");

    let strip_all_head = |out: &str| {
        out.split_once('\n')
            .map_or(out, |(_, rest)| rest)
            .to_owned()
    };
    let strip_summary_tail = |out: &str| {
        let mut lines: Vec<&str> = out.lines().collect();
        if lines
            .last()
            .is_some_and(|l| !l.starts_with('(') && (l.ends_with("files") || l.ends_with("file")))
        {
            lines.pop();
        }
        format!("{}\n", lines.join("\n"))
    };

    // Single-pass (`--all`) and two-pass (`--budget 100000`) must agree across every mode.
    for args in [
        &["find", "useTranslation", "."][..],
        &["find", "useTranslation", ".", "--count"][..],
        &["find", "useTranslation", ".", "--files"][..],
        &["find", "useTranslation", ".", "-C", "1"][..],
        &["find", "useTranslation", ".", "-B", "2", "-A", "1"][..],
        &["find", "useTranslation", ".", "--max", "4", "-C", "1"][..],
        &["find", r"export function C[0-9]*[37]\(", "."][..],
        &["find", r"export function C[0-9]*[37]\(", ".", "--count"][..],
        &["find", r"\buseTranslation\b", ".", "--count"][..],
        &["find", "-i", "usetranslation", ".", "--files"][..],
        &["find", "-i", "café", "."][..],
        &["find", "-i", "kelvin", "."][..],
        &["find", "--files", "."][..],
    ] {
        let two_pass = [args, &["--budget", "100000"]].concat();
        let one_pass = [args, &["--all"]].concat();
        let (c2, out2) = s.run(&two_pass);
        let (c1, out1) = s.run(&one_pass);
        assert_eq!((c2, c1), (0, 0), "{args:?}\ntwo: {out2}\none: {out1}");
        assert_eq!(
            strip_summary_tail(&out2),
            strip_all_head(&out1),
            "single-pass vs two-pass mismatch for {args:?}"
        );
    }

    // Verify specific semantic guarantees.
    let (code, count_out) = s.run(&["find", "useTranslation", ".", "--count", "--all"]);
    assert_eq!(code, 0, "{count_out}");
    assert!(!count_out.contains("00_empty.txt"), "{count_out}");
    assert!(!count_out.contains("01_bom_only.txt"), "{count_out}");
    assert!(!count_out.contains("05_binary_small.bin"), "{count_out}");
    assert!(count_out.contains("02_utf8_bom.ts: 2\n"), "{count_out}");
    assert!(count_out.contains("03_utf16_le.ts: 1\n"), "{count_out}");
    assert!(count_out.contains("04_utf16_be.ts: 1\n"), "{count_out}");
    assert!(count_out.contains("06_context.ts: 2\n"), "{count_out}");
    assert!(count_out.contains("07_exact_64k.ts: 1\n"), "{count_out}");
    assert!(count_out.contains("08_large_80k.ts: 2\n"), "{count_out}");
    assert!(count_out.contains("09_unicode.txt: 1\n"), "{count_out}");

    // UTF-8 BOM must not appear on line 1.
    let (code, bom_out) = s.run(&["find", "useTranslation", "02_utf8_bom.ts", "--all"]);
    assert_eq!(code, 0, "{bom_out}");
    assert!(!bom_out.contains('\u{feff}'), "{bom_out:?}");
    assert!(
        bom_out.contains("1: import { useTranslation } from 'i18n';\n"),
        "{bom_out}"
    );

    // Context separators and blank lines on fast slice path.
    let (code, ctx_out) = s.run(&[
        "find",
        "useTranslation",
        "06_context.ts",
        "-C",
        "1",
        "--all",
    ]);
    assert_eq!(code, 0, "{ctx_out}");
    assert!(
        ctx_out.contains(
            "06_context.ts\n2- \n3: useTranslation() and useTranslation()\n4- after1\n--\n6- before2\n7: useTranslation()\n"
        ),
        "{ctx_out}"
    );

    // Unicode case-insensitive Kelvin sign match.
    let (code, kelvin_out) = s.run(&["find", "-i", "kelvin", "09_unicode.txt", "--all"]);
    assert_eq!(code, 0, "{kelvin_out}");
    assert!(kelvin_out.contains("2: \u{212a}elvin\n"), "{kelvin_out}");

    // Regex search on both small and >64 KiB files (including UTF-16 LE).
    let (code, regex_out) = s.run(&[
        "find",
        r"export function C[0-9]*[37]\(",
        ".",
        "--files",
        "--all",
    ]);
    assert_eq!(code, 0, "{regex_out}");
    assert!(regex_out.contains("02_utf8_bom.ts\n"), "{regex_out}");
    assert!(regex_out.contains("03_utf16_le.ts\n"), "{regex_out}");
    assert!(regex_out.contains("08_large_80k.ts\n"), "{regex_out}");
    assert!(!regex_out.contains("05_binary_small.bin"), "{regex_out}");
}

#[test]
fn long_line_does_not_change_binary_detection_in_the_next_file() {
    let s = Sandbox::new();
    // A larger initial read of b.txt after a.txt's long line would hide its first match.
    s.write("a.txt", &format!("{}\n", "z".repeat(125_000)));
    s.write("b.txt", &format!("needle\n{}\0tail", "x".repeat(65_536)));
    for pattern in ["needle", "^needle"] {
        for flag in ["--count", "--files"] {
            let alone = s.run(&["find", pattern, "b.txt", flag, "--all"]);
            assert_eq!(alone.0, 0, "{alone:?}");
            assert!(alone.1.contains("b.txt"));
            let both = s.run(&["find", pattern, "a.txt", "b.txt", flag, "--all"]);
            assert_eq!(both, alone, "{pattern} {flag}");
        }
    }
}

#[test]
fn context_reaches_two_hundred_lines() {
    let s = Sandbox::new();
    let text: String = (1..=300)
        .map(|n| {
            if n == 150 {
                "hit\n".into()
            } else {
                format!("row {n}\n")
            }
        })
        .collect();
    s.write("a.txt", &text);
    for flag in ["-A", "-B", "-C"] {
        let (code, out) = s.run(&["find", "hit", "a.txt", flag, "40"]);
        assert_eq!(code, 0, "{flag}: {out}");
        assert_eq!(out.contains("110- row 110"), flag != "-A", "{flag}: {out}");
        assert_eq!(out.contains("190- row 190"), flag != "-B", "{flag}: {out}");
        assert_eq!(s.run(&["find", "hit", "a.txt", flag, "200"]).0, 0);
        assert_eq!(s.run(&["find", "hit", "a.txt", flag, "201"]).0, 2);
    }
}

#[test]
fn a_pattern_that_is_no_regular_expression_is_searched_as_text() {
    const NOTE: &str = "note: not a regular expression, searched literally";
    let s = Sandbox::new();
    s.write("a.ts", "useThing(1)\nfoo[0] bar)\nplain\nG:\\Projects\\a\n");
    for pattern in ["useThing(", "foo[", r"G:\Projects\a"] {
        let (code, out) = s.run(&["find", pattern]);
        assert_eq!(code, 0, "{pattern}: {out}");
        assert!(out.contains("a.ts\n"), "{out}");
        assert!(out.contains(NOTE), "{pattern}: {out}");
    }
    let (code, out) = s.run(&["find", "absent("]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains(NOTE), "{out}");
    // Each pattern is judged on its own: joined, these two would be one valid group.
    let (code, out) = s.run(&["find", "-e", "useThing(", "-e", "bar)", "a.ts"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("1: useThing(1)\n2: foo[0] bar)\n"), "{out}");
    assert!(out.contains(NOTE), "{out}");
    let (code, out) = s.run(&["find", "-c", "-e", "useThing(", "-e", "plain", "a.ts"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("\"useThing(\": 1 file, 1 line"), "{out}");
    // Brackets that only end a part of an alternation leave no doubt either.
    for pattern in ["useThing(|absent(", r"absent|foo[", r"useThing(\|plain"] {
        let (code, out) = s.run(&["find", pattern, "a.ts"]);
        assert_eq!(code, 0, "{pattern}: {out}");
        assert!(out.contains(NOTE), "{pattern}: {out}");
        assert_eq!(s.run(&["find", "-c", pattern, "a.ts"]).0, 0);
    }
    for pattern in ["useThing(1|plain", "(foo|bar("] {
        assert_eq!(s.run(&["find", pattern]).0, 2, "{pattern}");
    }
    // A valid pattern, -F, lookaround and backreferences stay as they were.
    for args in [
        &["find", "plain"][..],
        &["find", "-F", "foo["],
        &["find", r"\p{Lu}"],
    ] {
        assert!(!s.run(args).1.contains(NOTE), "{args:?}");
    }
    for pattern in ["use(?=Thing)", r"(o)\1"] {
        assert_eq!(s.run(&["find", pattern]).0, 2, "{pattern}");
    }
    assert_eq!(s.run(&["replace", "useThing(", "x", "--regex"]).0, 2);
}

#[test]
fn types_take_a_comma_list_and_count_allows_files() {
    let s = Sandbox::new();
    s.write("a.ts", "x\nx\n");
    s.write("b.tsx", "x\n");
    s.write("c.js", "x\n");
    let (code, out) = s.run(&["find", "x", "-t", "ts,tsx", "-l"]);
    assert_eq!((code, out.as_str()), (0, "a.ts\nb.tsx\n"));
    let counts = s.run(&["find", "-c", "x"]);
    assert_eq!(s.run(&["find", "-c", "--files", "x"]), counts);
    assert_eq!(s.run(&["find", "--files", "-c", "x"]), counts);
    assert!(counts.1.contains("a.ts"), "{counts:?}");
}

#[test]
fn a_pattern_that_starts_with_two_dashes_and_is_no_flag_is_the_pattern() {
    let s = Sandbox::new();
    s.write("src/a.css", "--font-sans: x;\n--font-ui: y;\n--a b\n");
    for args in [
        &["find", "--font-sans|--font-ui:", "src"][..],
        &["find", "-i", "--font-sans|--font-ui:", "src"],
        &["find", "--font-sans|--font-ui:", "src", "-g", "*.css"],
    ] {
        let (code, out) = s.run(args);
        assert_eq!(code, 0, "{args:?}: {out}");
        assert!(out.contains("1: --font-sans"), "{out}");
        assert!(out.contains("2: --font-ui"), "{out}");
    }
    assert_eq!(s.run(&["find", "--a b", "src"]).0, 0);
    // What could be a flag stays an unknown flag.
    let (code, out) = s.run(&["find", "--nonsense", "src"]);
    assert_eq!(code, 2, "{out}");
}
