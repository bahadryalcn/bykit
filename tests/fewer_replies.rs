//! Calls that agents make and that used to fail, each of them a lost reply.
use std::{fs, io::Write, path::Path, process::Command, process::Stdio};

fn bykit(folder: &Path, args: &[&str], stdin: &str) -> (i32, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_bykit"))
        .args(args)
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let text = [out.stdout, out.stderr].concat();
    let text = String::from_utf8(text).unwrap().replace("\r\n", "\n");
    (out.status.code().unwrap(), text.trim_end().to_owned())
}

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in [
        (
            "app/src/one.ts",
            "import a from \"x\";\nconst b = 2;\nconst c = b + b;\nend\n",
        ),
        ("app/src/two.ts", "nothing\n"),
        ("docs/page.astro", "const b = 1;\n"),
    ] {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fs::create_dir(dir.path().join(".git")).unwrap();
    dir
}

#[test]
fn find_reads_a_pipe() {
    let dir = project();
    let text = "M a.ts\n?? b.ts\nM c.ts\n";
    let find = |args: &[&str]| bykit(dir.path(), &[&["find"], args].concat(), text);
    assert_eq!(find(&["^M", "-"]), (0, "1: M a.ts\n3: M c.ts".into()));
    assert_eq!(find(&["-v", "^M", "-"]), (0, "2: ?? b.ts".into()));
    assert_eq!(find(&["-o", r"\w\.ts", "-"]).1, "1: a.ts\n2: b.ts\n3: c.ts");
    assert_eq!(find(&["-c", "^M", "-"]).1, "2");
    assert_eq!(find(&["-c", "-e", "^M", "-e", "b", "-"]).1, "^M: 2\nb: 1");
    assert_eq!(
        find(&["-i", "-m", "1", "^m", "-"]).1,
        "1: M a.ts\n(--max 1: first 1 of 2 matches)"
    );
    assert_eq!(find(&["-F", "??", "-"]).1, "2: ?? b.ts");
    assert_eq!(
        find(&["-C", "1", "b", "-"]).1,
        "1- M a.ts\n2: ?? b.ts\n3- M c.ts"
    );
    assert_eq!(find(&["zzz", "-"]), (1, "no matches".into()));
}

#[test]
fn find_shows_matched_text_and_other_lines_of_files() {
    let dir = project();
    let (code, text) = bykit(dir.path(), &["find", "-o", "b", "app"], "");
    assert_eq!(
        (code, text.as_str()),
        (0, "app/src/one.ts\n2: b\n3: b\n3: b")
    );
    let (_, text) = bykit(
        dir.path(),
        &["find", "-v", "const|import", "app", "-t", "ts"],
        "",
    );
    assert_eq!(text, "app/src/one.ts\n4: end\napp/src/two.ts\n1: nothing");
    let (_, text) = bykit(dir.path(), &["find", "const", "-t", "astro"], "");
    assert!(text.contains("docs/page.astro"), "{text}");
    // What is missing is named, and the call fails, as in any other search.
    let (code, text) = bykit(dir.path(), &["find", "-o", "end", "app", "gone"], "");
    assert_eq!(code, 2);
    assert!(text.contains("4: end") && text.contains("gone"), "{text}");
}

#[test]
fn read_takes_several_ranges_of_one_file() {
    let dir = project();
    let (code, text) = bykit(dir.path(), &["read", "app/src/one.ts:1-1,3-4"], "");
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("one.ts:1-1") && text.contains("one.ts:3-4"),
        "{text}"
    );
    assert!(text.contains("import a") && text.contains("b + b") && !text.contains("b = 2"));
    let (code, _) = bykit(dir.path(), &["read", "app/src/one.ts:1-1,x"], "");
    assert_ne!(code, 0);
}

#[test]
fn a_missing_file_is_named_where_it_is() {
    let dir = project();
    let (code, text) = bykit(dir.path(), &["read", "src/one.ts"], "");
    assert_ne!(code, 0);
    assert!(text.contains("; found app/src/one.ts"), "{text}");
    let (_, text) = bykit(dir.path(), &["find", "b", "lib/one.ts"], "");
    assert!(text.contains("; found app/src/one.ts"), "{text}");
    // From a folder below, with the path of the repository root.
    let (_, text) = bykit(&dir.path().join("app"), &["read", "docs/page.astro"], "");
    assert!(text.contains("; it is ../docs/page.astro"), "{text}");
    let (_, text) = bykit(dir.path(), &["read", "app/src/two.ts", "one.ts"], "");
    assert!(
        text.contains("nothing") && text.contains("found app/src/one.ts"),
        "{text}"
    );
    // Too many files of one name are no answer.
    for name in ["a", "b", "c", "d"] {
        fs::create_dir(dir.path().join(name)).unwrap();
        fs::write(dir.path().join(name).join("index.ts"), "").unwrap();
    }
    let (_, text) = bykit(dir.path(), &["read", "index.ts"], "");
    assert!(!text.contains("found a/index.ts"), "{text}");
}

#[test]
fn edit_accepts_apply() {
    let dir = project();
    let plan = r#"{"edits":[{"path":"app/src/two.ts","old":"nothing","new":"all"}]}"#;
    let (code, text) = bykit(dir.path(), &["edit", "--apply"], plan);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        fs::read_to_string(dir.path().join("app/src/two.ts")).unwrap(),
        "all\n"
    );
}

#[test]
fn a_count_shows_what_the_pattern_found() {
    let dir = project();
    let find = |args: &[&str]| bykit(dir.path(), &[&["find", "-c"], args].concat(), "");
    let (code, text) = find(&["-e", "const [bc]", "-e", "absent", "-e", "END", "-i", "."]);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        lines[..3],
        [
            "\"const [bc]\": 2 files, 3 lines, 3 matches, e.g. app/src/one.ts:2: const b = 2;",
            "\"absent\": 0 files, 0 lines, 0 matches",
            "\"END\": 1 file, 1 line, 1 match, e.g. app/src/one.ts:4: end",
        ],
        "{text}"
    );
    let note = "note: 3 matching lines total, e.g. app/src/one.ts:2: const b = 2;";
    assert!(find(&["-e", "const", "."]).1.ends_with(note));
    // Without `-e` and for a pipe the output is as before.
    assert_eq!(find(&["const", "docs"]).1, "docs/page.astro: 1");
}

#[test]
fn inverted_and_matched_text_read_marked_unicode() {
    let dir = tempfile::tempdir().unwrap();
    let text = "foo\r\nbar\r\n";
    let utf16: Vec<u8> = [0xfeff]
        .into_iter()
        .chain(text.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    fs::write(dir.path().join("a.txt"), utf16).unwrap();
    fs::write(dir.path().join("b.txt"), format!("\u{feff}{text}")).unwrap();
    fs::write(dir.path().join("c.txt"), "foo\0\n").unwrap();
    let find = |args: &[&str]| bykit(dir.path(), &[&["find"], args].concat(), "");
    assert_eq!(
        find(&["-o", "^foo", "."]),
        (0, "a.txt\n1: foo\nb.txt\n1: foo".into())
    );
    assert_eq!(
        find(&["-v", "^foo", "."]),
        (0, "a.txt\n2: bar\nb.txt\n2: bar".into())
    );
}

#[test]
fn line_searches_count_and_limit_what_they_show() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), "foo foo\nbar\nfoo\n").unwrap();
    fs::write(dir.path().join("b.txt"), "foo\n").unwrap();
    let find = |args: &[&str]| bykit(dir.path(), &[&["find"], args].concat(), "");
    let counts = ["-v", "-c", "-e", "foo", "-e", "bar"];
    assert_eq!(
        find(&[&counts[..], &["."]].concat()),
        (0, "foo: 1\nbar: 3".into())
    );
    assert_eq!(
        find(&["-o", "-m", "1", "foo", "."]).1,
        "a.txt\n1: foo\n(--max 1: first 1 of 4 matches)"
    );
    assert_eq!(
        find(&["-o", "-m", "4", "foo", "."]).1,
        "a.txt\n1: foo\n1: foo\n3: foo\nb.txt\n1: foo"
    );
    assert!(find(&["-o", "foo", ".", "--json"])
        .1
        .contains("\"total\":4"));
    assert_eq!(
        find(&["-v", "--files", "-m", "1", "zzz", "."]).1,
        "a.txt\n(--max 1: first 1 of 2 files)"
    );
}

#[test]
fn forms_from_other_tools_work() {
    let dir = project();
    let plan = r#"[{"cmd":"read","path":"app/src/one.ts:2-3"}]"#;
    let (code, text) = bykit(dir.path(), &["batch"], plan);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("b = 2") && text.contains("b + b") && !text.contains("import"));
    let (_, text) = bykit(dir.path(), &["diff", "--cached"], "");
    assert!(!text.contains("unexpected argument"), "{text}");
}

#[test]
fn sql_keeps_large_ids_apart_and_reads_a_marked_file() {
    let dir = tempfile::tempdir().unwrap();
    let text = "\u{feff}{\"id\":9223372036854775808}\n{\"id\":9223372036854775809}\n{\"id\":7}\n";
    fs::write(dir.path().join("ids.jsonl"), text).unwrap();
    let sql = |query| bykit(dir.path(), &["sql", "ids.jsonl", query], "");
    let (code, text) = sql("SELECT COUNT(DISTINCT id) FROM data");
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("\n3\n"), "{text}");
    assert!(sql("SELECT id FROM data WHERE id = 7").1.contains("1 row"));
}

#[test]
fn logs_show_go_panics_and_matches_late_in_a_line() {
    let dir = tempfile::tempdir().unwrap();
    let log = format!(
        "step\npanic: connection refused\n\nerror: {} ENOENT here\ndone\n",
        "x".repeat(350)
    );
    fs::write(dir.path().join("a.log"), log).unwrap();
    let (_, text) = bykit(dir.path(), &["log", "a.log"], "");
    assert!(text.contains("panic: connection refused"), "{text}");
    let (_, text) = bykit(dir.path(), &["log", "a.log", "--match", "ENOENT"], "");
    assert!(
        text.contains("ENOENT here") && !text.contains("panic"),
        "{text}"
    );
}
