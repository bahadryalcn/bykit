use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::Value;
use std::{fs, path::Path};

/// Keeps test calls out of the real statistics.
fn bykit() -> Command {
    let mut command = cargo_bin_cmd!("bykit");
    command.env("BYKIT_STATS", "off");
    command
}

fn read(root: &Path) -> Command {
    let mut command = bykit();
    command.current_dir(root).args(["read", "sample.py"]);
    command
}

#[test]
fn mixed_identifiers_keep_exact_member_names_and_locations() {
    let root = tempfile::tempdir().unwrap();
    for (path, source, outline, symbol, body) in [
        (
            "sample.tsx",
            r#"export class Book {
  first() {
    const start = 1;
    /[}]/.test("x");
    return <span>hey</span>;
  }
  ölç() { return 2; }
  last() { return 3; }
}
"#,
            "1: export class Book\n 2: first()\n 7: ölç() { return 2; }\n 8: last() { return 3; }\n",
            "Book.ölç",
            "7:   ölç() { return 2; }\n",
        ),
        (
            "sample.rs",
            r###"pub struct Notes;
impl Notes {
    fn before() {
        let text = br##"
    fn hidden() {}
"##;
    }
    pub fn gerçek() {}
    fn after() {}
}
"###,
            "1: pub struct Notes\n2: impl Notes\n 3: fn before()\n 8: pub fn gerçek() {}\n 9: fn after() {}\n",
            "Notes.gerçek",
            "8:     pub fn gerçek() {}\n",
        ),
        (
            "sample.py",
            "class Süre:\n    def\x0btest(self):\n        return 1\n    def ölç(self):\n        return 2\n",
            "1: class Süre:\n 2: def\x0btest(self):\n 4: def ölç(self):\n",
            "Süre.test",
            "2:     def\x0btest(self):\n3:         return 1\n",
        ),
    ] {
        fs::write(root.path().join(path), source.replace('\n', "\r\n")).unwrap();
        for (args, expected) in [(vec!["--outline"], outline), (vec!["--line-numbers", "--symbol", symbol], body)] {
            bykit()
                .current_dir(root.path())
                .args(["read", path])
                .args(args)
                .assert()
                .success()
                .stdout(expected);
        }
    }
}

#[test]
fn default_source_views_measure_invisible_text_without_altering_stdout() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("sample.py");
    let code = "def pad():\n    return '       '";
    fs::write(&path, format!("# note\n{code}\n")).unwrap();
    let note = "note: line 3, quoted whitespace: 7 spaces\n";
    for args in [["-s", "pad"], ["--at", "3"]] {
        read(root.path())
            .args(args)
            .assert()
            .success()
            .stdout(format!("2:3\n{code}\n"))
            .stderr(note);
    }
    let mut find = bykit();
    find.current_dir(root.path())
        .args(["find", "return", "sample.py"])
        .assert()
        .success()
        .stdout("sample.py\n3:     return '       '\n")
        .stderr(note);
    for flag in [
        "--json",
        "--all",
        "--line-numbers",
        "--no-line-numbers",
        "--compact",
        "--budget=300",
    ] {
        read(root.path())
            .args(["-s", "pad", flag])
            .assert()
            .success()
            .stderr("");
    }
    for text in [
        "'   '",
        "'a '      ' b'",
        "'\\t\\t\\t\\t'",
        "'      ' + '      '",
    ] {
        fs::write(&path, format!("def pad():\n    return {text}\n")).unwrap();
        read(root.path())
            .args(["-s", "pad"])
            .assert()
            .success()
            .stderr("");
    }
    fs::write(&path, "def pad():\n    return \" \t   \"\n").unwrap();
    read(root.path())
        .args(["-s", "pad"])
        .assert()
        .success()
        .stderr("note: line 2, quoted whitespace: 4 spaces, 1 tab\n");
}

#[test]
fn compact_keeps_the_range_and_all_source_whitespace() {
    let root = tempfile::tempdir().unwrap();
    let source = "def run():\n    return \"\"\"first\n1: café\n\nlast\"\"\"";
    fs::write(
        root.path().join("sample.py"),
        format!("# preface\n\n{source}\n"),
    )
    .unwrap();
    for args in [
        vec!["--symbol", "run", "--compact"],
        vec!["-cs", "run"],
        vec!["--at", "4", "-c"],
    ] {
        read(root.path())
            .args(args)
            .assert()
            .success()
            .stdout(format!("3:7\n{source}\n"));
    }
    let result = read(root.path())
        .args(["-cs", "run", "--all", "--json"])
        .assert()
        .success();
    let json: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
    assert_eq!(json["output"], format!("3:7\n{source}"));
    fs::write(root.path().join("bykit.json"), r#"{"unknown":1}"#).unwrap();
    read(root.path())
        .args(["-cs", "run"])
        .assert()
        .success()
        .stdout(format!(
            "warning: unknown config keys ignored: unknown\n3:7\n{source}\n"
        ));
}

#[test]
fn compact_pages_keep_declaration_and_page_ranges_distinct() {
    let root = tempfile::tempdir().unwrap();
    let mut source = vec!["def run():".to_string()];
    source.extend((0..50).map(|i| format!("    print('line {i} — café')")));
    fs::write(
        root.path().join("sample.py"),
        format!("# comment\n{}\n", source.join("\n")),
    )
    .unwrap();
    let mut next = 2;
    for page in 1.. {
        let result = read(root.path())
            .args(["-cs", "run", "--json", "--budget", "300", "--page"])
            .arg(page.to_string())
            .assert()
            .success();
        let stdout = String::from_utf8_lossy(&result.get_output().stdout);
        assert!(stdout.chars().count() <= 300);
        let json: Value = serde_json::from_str(&stdout).unwrap();
        let pages = json["pages"].as_u64().unwrap();
        assert!(pages > 1);
        let text = json["output"]
            .as_str()
            .unwrap()
            .strip_prefix("2:52\n")
            .unwrap();
        let (body, footer) = text.rsplit_once('\n').unwrap();
        let lines: Vec<_> = body.lines().collect();
        let end = next + lines.len() - 1;
        assert_eq!(lines, source[next - 2..end - 1]);
        assert!(
            footer.contains(&format!("lines {next}-{end} of 52")),
            "{footer}"
        );
        next = end + 1;
        if page == pages {
            assert_eq!(next, 53);
            break;
        }
    }
}

#[test]
fn compact_rejects_conflicting_or_missing_selectors() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("sample.py"), "def run(): pass\n").unwrap();
    for args in [
        vec!["--compact"],
        vec!["--compact", "--outline"],
        vec!["-cs", "run", "--line-numbers"],
        vec!["-cs", "run", "--no-line-numbers"],
        vec!["--compact", "--lines", "1:1"],
        vec!["-cs", "run", "--at", "1"],
    ] {
        read(root.path()).args(args).assert().code(2);
    }
}

#[test]
fn no_line_numbers_preserves_source_and_numbered_defaults() {
    let root = tempfile::tempdir().unwrap();
    let source = "def run():\n    return \"\"\"first\n1: real source prefix\n\nlast\"\"\"";
    fs::write(
        root.path().join("sample.py"),
        format!("# preface\n\n{source}\n"),
    )
    .unwrap();

    let numbered = read(root.path())
        .args(["--line-numbers", "--symbol", "run"])
        .assert()
        .success();
    let expected = source
        .split('\n')
        .enumerate()
        .map(|(index, line)| format!("{}: {line}\n", index + 3))
        .collect::<String>();
    numbered.stdout(expected);

    // Without a numbering flag a declaration is compact: its range once, then plain source.
    let output = |args: &[&str]| {
        let out = read(root.path()).args(args).assert().success();
        String::from_utf8(out.get_output().stdout.clone()).unwrap()
    };
    let default = output(&["--symbol", "run"]);
    assert!(default.starts_with("3:"), "{default}");
    assert!(
        default.contains(&format!("\n{}", source.lines().next().unwrap())),
        "{default}"
    );
    assert_eq!(default, output(&["-cs", "run"]));
    assert_eq!(output(&["--at", "3"]), output(&["-c", "--at", "3"]));

    read(root.path())
        .args(["--symbol", "run", "--no-line-numbers"])
        .assert()
        .success()
        .stdout(format!("{source}\n"));

    let result = read(root.path())
        .args(["--symbol", "run", "--no-line-numbers", "--all", "--json"])
        .assert()
        .success();
    let json: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
    assert_eq!(json["output"], source);
    assert_eq!(json["page"], "all");
    assert_eq!(json["pages"], 1);
    assert_eq!(json["truncatedChars"], 0);
}

#[test]
fn no_line_numbers_pages_report_original_file_offsets() {
    let root = tempfile::tempdir().unwrap();
    let mut source = vec!["def run():".into(), "    return \"\"\"".into()];
    for index in 0..24 {
        source.push(format!(
            "{index}: textbook example with non-ASCII text, café"
        ));
        source.push(String::new());
    }
    source.push("last\"\"\"".into());
    let text = format!("# preface\n\n{}\n", source.join("\n"));
    fs::write(root.path().join("sample.py"), text).unwrap();

    let mut next_line = 3;
    for page in 1.. {
        let result = read(root.path())
            .args([
                "--symbol",
                "run",
                "--no-line-numbers",
                "--json",
                "--budget",
                "300",
                "--page",
            ])
            .arg(page.to_string())
            .assert()
            .success();
        let stdout = String::from_utf8_lossy(&result.get_output().stdout);
        assert!(stdout.chars().count() <= 300);
        let json: Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!(json["page"], page);
        let pages = json["pages"].as_u64().unwrap();
        assert!(pages > 1);
        let (body, footer) = json["output"].as_str().unwrap().rsplit_once('\n').unwrap();
        let lines: Vec<&str> = body.split('\n').collect();
        let last = next_line + lines.len() - 1;
        assert_eq!(lines, source[next_line - 3..last - 2]);
        assert!(footer.contains(&format!("lines {next_line}-{last} of {}", source.len() + 2)));
        next_line = last + 1;
        if page == pages {
            assert_eq!(next_line, source.len() + 3);
            break;
        }
        assert!(footer.ends_with(&format!("next: --page {}", page + 1)));
    }
}

#[test]
fn numbering_flags_conflict_and_keep_existing_selection_rules() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("sample.py"), "def run(): pass\n").unwrap();
    for args in [
        vec!["--line-numbers", "--no-line-numbers"],
        vec!["--tag", "--no-line-numbers"],
        vec!["--symbol", "run", "--outline", "--no-line-numbers"],
        vec!["second.py", "--at", "1", "--no-line-numbers"],
    ] {
        read(root.path()).args(args).assert().code(2);
    }
    bykit()
        .current_dir(root.path())
        .args([
            "read",
            "sample.py:1-2",
            "--symbol",
            "run",
            "--no-line-numbers",
        ])
        .assert()
        .code(2);
}

#[test]
fn file_and_range_numbering_preserve_blank_lines_and_real_prefixes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("sample.py"), "alpha\r\n1: café\r\n\r\n").unwrap();
    for args in [vec![], vec!["--no-line-numbers"]] {
        read(root)
            .args(args)
            .assert()
            .success()
            .stdout("alpha\n1: café\n\n");
    }
    read(root)
        .arg("--line-numbers")
        .assert()
        .success()
        .stdout("1: alpha\n2: 1: café\n3: \n");
    for args in [
        vec!["--lines", "2:3", "--no-line-numbers"],
        vec!["--start", "2", "--no-line-numbers"],
    ] {
        read(root)
            .args(args)
            .assert()
            .success()
            .stdout("1: café\n\n");
    }
    read(root)
        .args(["--lines", "3:3", "--no-line-numbers"])
        .assert()
        .success()
        .stdout("\n");
    read(root)
        .args(["--lines", "2:2", "--line-numbers"])
        .assert()
        .success()
        .stdout("2: 1: café\n");
    let result = read(root)
        .args(["--line-numbers", "--all", "--json"])
        .assert()
        .success();
    let json: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
    assert_eq!(json["output"], "1: alpha\n2: 1: café\n3: ");
    bykit()
        .current_dir(root)
        .args([
            "read",
            "sample.py:1-1",
            "sample.py:2-3",
            "--no-line-numbers",
        ])
        .assert()
        .success()
        .stdout("==> sample.py:1-1 <==\nalpha\n\n==> sample.py:2-3 <==\n1: café\n\n");
}

#[test]
fn explicit_formatting_for_declarations_and_match_context() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("sample.py"),
        "class C:\n    def run(self):\n        pass\n",
    )
    .unwrap();
    read(root)
        .args(["--at", "3", "--no-line-numbers"])
        .assert()
        .success()
        .stdout("    def run(self):\n        pass\n");
    read(root)
        .args(["--outline", "--no-line-numbers"])
        .assert()
        .success()
        .stdout("class C:\n def run(self):\n");
    bykit()
        .current_dir(root)
        .args([
            "read",
            ".",
            "--outline",
            "--match",
            "^ 2: def",
            "--no-line-numbers",
        ])
        .assert()
        .success()
        .stdout("sample.py\n def run(self):\n");
    read(root)
        .args(["--around", "pass", "--line-numbers"])
        .assert()
        .success()
        .stdout(
            "match 1/1 at line 3, column 9:\n1: class C:\n2:     def run(self):\n3:         pass\n",
        );
    read(root)
        .args(["--around", "pass", "--no-line-numbers"])
        .assert()
        .success()
        .stdout("match 1/1:\nclass C:\n    def run(self):\n        pass\n");
}

#[test]
fn unnumbered_pages_count_only_source_lines_even_with_tag() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let lines = (1..=32)
        .map(|n| format!("999: sample text on line {n}"))
        .collect::<Vec<_>>();
    fs::write(root.join("sample.py"), lines.join("\n")).unwrap();
    for (args, first) in [(vec![], 1), (vec!["--lines", "4:32", "--tag"], 4)] {
        let mut next = first;
        for page in 1.. {
            let result = read(root)
                .args(&args)
                .args(["--no-line-numbers", "--json", "--budget", "300", "--page"])
                .arg(page.to_string())
                .assert()
                .success();
            let json: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
            let (text, footer) = json["output"].as_str().unwrap().rsplit_once('\n').unwrap();
            let text = if first == 4 && page == 1 {
                assert!(text.starts_with("tag: "));
                text.split_once('\n').unwrap().1
            } else {
                text
            };
            let last = next + text.lines().count() - 1;
            assert_eq!(text, lines[next - 1..last].join("\n"));
            assert!(
                footer.contains(&format!("lines {next}-{last} of 32")),
                "{footer}"
            );
            next = last + 1;
            if json["pages"] == page {
                break;
            }
        }
        assert_eq!(next, 33);
    }
}

#[test]
fn several_symbols_or_files_in_one_call() {
    let root = tempfile::tempdir().unwrap();
    let a = "def one():\n    return 1\n\ndef two():\n    return 2\n";
    fs::write(root.path().join("a.py"), a).unwrap();
    fs::write(root.path().join("b.py"), "def one():\n    return 3\n").unwrap();
    let run = |args: &[&str]| {
        let output = cargo_bin_cmd!("bykit")
            .current_dir(root.path())
            .env("BYKIT_STATS", "off")
            .arg("read")
            .args(args)
            .output()
            .unwrap();
        (
            output.status.code().unwrap(),
            String::from_utf8([output.stdout, output.stderr].concat()).unwrap(),
        )
    };
    let one = "==> a.py:1-2 <==\ndef one():\n    return 1";
    let two = "==> a.py:4-5 <==\ndef two():\n    return 2";
    for args in [
        &["a.py", "-s", "one", "-s", "two"][..],
        &["a.py", "-s", "one", "two"],
    ] {
        assert_eq!(run(args), (0, format!("{one}\n\n{two}\n")), "{args:?}");
    }
    let (code, text) = run(&["a.py", "b.py", "-s", "one"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains(one), "{text}");
    assert!(
        text.contains("==> b.py:1-2 <==\ndef one():\n    return 3"),
        "{text}"
    );
    // What is not found is named first, and the call fails.
    for (args, missing) in [
        (
            &["a.py", "b.py", "-s", "two"][..],
            "b.py (symbol \"two\" matched 0 declarations)",
        ),
        (
            &["a.py", "-s", "two", "-s", "nope"],
            "a.py (symbol \"nope\" matched 0 declarations)",
        ),
        (&["a.py", "gone.py", "-s", "two"], "gone.py (no such file)"),
    ] {
        let (code, text) = run(args);
        assert_eq!(code, 1, "{text}");
        assert!(
            text.starts_with(&format!("not read: {missing}\n")),
            "{text}"
        );
        assert!(text.contains(two), "{text}");
    }
    // One symbol of one file is as before.
    let single = "1:2\ndef one():\n    return 1\n";
    assert_eq!(run(&["a.py", "-s", "one"]), (0, single.to_owned()));
}
