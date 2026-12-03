use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::Value;
use std::{fs, path::Path};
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
    fn path(&self) -> &Path {
        self.root.path()
    }
    fn write(&self, path: &str, text: impl AsRef<[u8]>) {
        let full = self.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }
    fn cmd(&self) -> Command {
        let mut command = cargo_bin_cmd!("bykit");
        command
            .current_dir(self.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("HOME", self.home.path());
        command
    }
    fn output(&self, args: &[&str]) -> String {
        String::from_utf8(
            self.cmd()
                .args(args)
                .assert()
                .success()
                .get_output()
                .stdout
                .clone(),
        )
        .unwrap()
    }
    fn stderr(&self, args: &[&str], code: i32) -> String {
        String::from_utf8(
            self.cmd()
                .args(args)
                .assert()
                .code(code)
                .get_output()
                .stderr
                .clone(),
        )
        .unwrap()
    }
}

fn hundred_lines(s: &Sandbox) {
    let text: String = (0..100).map(|i| format!("line {i:03}\n")).collect();
    s.write("lines.txt", text);
}

// Every page of a command, fetched with --page until it is out of range.
fn pages_of(s: &Sandbox, base: &[&str], budget: &str) -> Vec<String> {
    let mut pages = Vec::new();
    for page in 1.. {
        let number = page.to_string();
        let mut args = base.to_vec();
        args.extend(["--budget", budget, "--page", &number]);
        let result = s.cmd().args(&args).assert().get_output().clone();
        if result.status.code() == Some(2) {
            break;
        }
        pages.push(String::from_utf8(result.stdout).unwrap());
    }
    pages
}

#[test]
fn pages_break_on_lines_fit_budget_and_reassemble() {
    let s = Sandbox::new();
    hundred_lines(&s);
    let pages = pages_of(&s, &["read", "lines.txt", "--lines", "1:100"], "200");
    assert!(pages.len() > 3);
    let count = pages.len();
    let mut joined = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        assert!(page.chars().count() <= 200, "{page}");
        let (body, footer) = page.trim_end().rsplit_once('\n').unwrap();
        assert!(
            footer.starts_with(&format!("page {}/{count}", index + 1)),
            "{footer}"
        );
        assert_eq!(footer.contains("next: --page"), index + 1 < count);
        if index + 1 < count {
            assert!(footer.ends_with(&format!("next: --page {}", index + 2)));
        }
        for line in body.lines() {
            assert!(line.contains(": line "), "split line: {line:?}");
            joined.push(line.to_owned());
        }
    }
    let expected: Vec<String> = (0..100)
        .map(|i| format!("{}: line {i:03}", i + 1))
        .collect();
    assert_eq!(joined, expected);
}

#[test]
fn out_of_range_page_exits_2() {
    let s = Sandbox::new();
    hundred_lines(&s);
    let count = pages_of(&s, &["read", "lines.txt", "--lines", "1:100"], "200").len();
    let beyond = (count + 1).to_string();
    let base = ["read", "lines.txt", "--lines", "1:100", "--budget", "200"];
    let mut args = base.to_vec();
    args.extend(["--page", &beyond]);
    assert_eq!(
        s.stderr(&args, 2).trim(),
        format!("error: page {beyond} out of range ({count} pages)")
    );
    let mut args = base.to_vec();
    args.extend(["--page", "0"]);
    s.stderr(&args, 2);

    assert_eq!(
        s.stderr(&["read", "lines.txt", "--lines", "1:1", "--page", "2"], 2)
            .trim(),
        "error: page 2 out of range (1 page); use --page 1"
    );
}

#[test]
fn long_line_is_clipped_not_split() {
    let s = Sandbox::new();
    s.write("wide.txt", format!("{}\nshort\n", "x".repeat(1000)));
    let text = s.output(&["read", "wide.txt", "--lines", "1:2", "--budget", "100"]);
    assert!(text.chars().count() <= 100, "{text}");
    assert!(text.starts_with("1: xxx"));
    assert!(text.lines().next().unwrap().ends_with('…'));
    assert!(text.matches('x').count() < 100);
}

fn find_fixture(s: &Sandbox) {
    for (dir, count) in [
        ("alpha", 6),
        ("beta", 3),
        ("gamma", 1),
        ("delta", 1),
        ("eps", 1),
        ("zeta", 1),
    ] {
        for index in 0..count {
            s.write(&format!("pkg/{dir}/f{index}.txt"), "needle\n");
        }
    }
}

#[test]
fn find_footer_has_summary_and_most_grouping() {
    let s = Sandbox::new();
    find_fixture(&s);
    let text = s.output(&["find", "needle", ".", "--budget", "300"]);
    let lines: Vec<_> = text.lines().collect();
    let footer = lines[lines.len() - 2];
    assert!(footer.starts_with("page 1/"), "{text}");
    assert!(footer.contains(" · 13 matches in 13 files · next: --page 2"));
    assert_eq!(
        lines[lines.len() - 1],
        "most: pkg/alpha 6 · pkg/beta 3 · pkg/delta 1 · pkg/eps 1 · other 2"
    );
    assert!(text.chars().count() <= 300);
}

#[test]
fn read_around_shows_each_match_with_position_in_a_long_line() {
    let s = Sandbox::new();
    let body = format!(
        "é{}needle{}needle{}\n",
        "a".repeat(50),
        "b".repeat(10),
        "c".repeat(50)
    );
    s.write("min.js", format!("// head\n{body}"));
    let text = s.output(&["read", "min.js", "--around", "needle", "--chars", "5"]);
    assert!(
        text.contains("match 1/2 at line 2, column 52:\n…aaaaaneedlebbbbb…"),
        "{text}"
    );
    assert!(
        text.contains("match 2/2 at line 2, column 68:\n…bbbbbneedleccccc…"),
        "{text}"
    );
    assert!(s
        .stderr(&["read", "min.js", "--around", "absent"], 2)
        .contains("not found"));
}

#[test]
fn json_has_reports_keys_across_a_directory_and_unreadable_files() {
    let s = Sandbox::new();
    s.write(
        "locales/en.json",
        r#"{"Save": "Save", "a.b": "dotted", "nested": {"x": 1}}"#,
    );
    s.write("locales/de.json", r#"{"Save": "Speichern"}"#);
    s.write("locales/fr.json", "{\n<<<<<<< HEAD\n}");
    s.write("locales/notes.txt", "ignored");
    let text = s.output(&[
        "json", "locales", "--has", "Save", "--has", "a.b", "--has", "nested.x",
    ]);
    assert_eq!(
        text.trim_end(),
        "3 keys × 3 files: 0 complete, 3 missing somewhere\nfr.json: unreadable: key must be a string at line 2 column 1\n\"Save\": missing in fr.json\n\"a.b\": missing in de.json, fr.json\n\"nested.x\": missing in de.json, fr.json",
    );
}

#[test]
fn json_set_accepts_an_object_and_repeated_pairs() {
    let s = Sandbox::new();
    s.write("de.json", "{\n  \"a\": \"1\"\n}\n");
    s.output(&[
        "json",
        "de.json",
        "--set",
        r#"{"Copy branch name": "Kopieren", "v1.2": "Punkt"}"#,
        "--set",
        "b=2",
    ]);
    assert_eq!(
        s.output(&["json", "de.json", "--keys"]),
        "a\nCopy branch name\nv1.2\nb\n"
    );
    assert_eq!(s.output(&["json", "de.json", "b"]), "2\n");
}

#[test]
fn find_and_replace_include_dot_directories_but_not_git() {
    let s = Sandbox::new();
    s.write(".agents/skill.md", "needle\n");
    s.write(".git/config-copy", "needle\n");
    s.write("src/a.ts", "needle\n");
    let text = s.output(&["find", "needle", ".", "--files"]);
    assert!(text.contains(".agents/skill.md"), "{text}");
    assert!(!text.contains(".git/"), "{text}");
    let text = s.output(&["replace", "needle", "pin", "."]);
    assert!(text.contains("2 matches in 2 files"), "{text}");
}

#[test]
fn find_accepts_rg_style_path_and_pattern_flags() {
    let s = Sandbox::new();
    s.write("src/a.ts", "needle\n");
    s.write("docs/b.md", "needle\n");
    let text = s.output(&["find", "needle", "--path", "src", "--files"]);
    assert!(
        text.contains("src/a.ts") && !text.contains("docs/"),
        "{text}"
    );
    let text = s.output(&["find", "-e", "needle", "docs", "--files"]);
    assert!(
        text.contains("docs/b.md") && !text.contains("src/"),
        "{text}"
    );
    let text = s.output(&["find", "--pattern", "needle", "--files"]);
    assert!(
        text.contains("src/a.ts") && text.contains("docs/b.md"),
        "{text}"
    );
}

#[test]
fn find_most_opens_a_group_holding_more_than_half() {
    let s = Sandbox::new();
    for (dir, count) in [("src/app/chat", 8), ("src/app/usage", 4), ("src/lib", 2)] {
        for index in 0..count {
            s.write(&format!("{dir}/f{index}.txt"), "needle\n");
        }
    }
    let text = s.output(&["find", "needle", ".", "--budget", "300"]);
    assert_eq!(
        text.lines().last().unwrap(),
        "most: src/app/chat 8 · src/app/usage 4 · src/lib 2",
        "{text}"
    );
}

#[test]
fn find_last_page_has_no_next_and_single_page_has_no_footer() {
    let s = Sandbox::new();
    find_fixture(&s);
    let pages = pages_of(&s, &["find", "needle", "."], "300");
    let last = pages.last().unwrap();
    let footer = last.lines().rev().nth(1).unwrap();
    assert!(!footer.contains("next:"), "{footer}");
    assert!(footer.starts_with(&format!("page {0}/{0}", pages.len())));
    let whole = s.output(&["find", "needle", ".", "--budget", "5000"]);
    assert!(!whole.contains("page 1/"));
    assert!(!whole.contains("most:"));
}

fn deadline_run(s: &Sandbox, args: &[&str]) -> String {
    String::from_utf8(
        s.cmd()
            .env("BYKIT_SCAN_DEADLINE_MS", "0")
            .args(args)
            .assert()
            .success()
            .get_output()
            .stdout
            .clone(),
    )
    .unwrap()
}

#[test]
fn find_scan_deadline_reports_partial_scan() {
    let s = Sandbox::new();
    for index in 0..200 {
        s.write(&format!("f{index:03}.txt"), "needle\n");
    }
    let text = deadline_run(&s, &["find", "needle", ".", "--files", "--budget", "400"]);
    assert!(text.contains("page 1/≥"), "{text}");
    assert!(
        text.contains("64 files · scan stopped after 0s, narrow the query"),
        "{text}"
    );
    let json = deadline_run(
        &s,
        &[
            "find", "needle", ".", "--files", "--json", "--budget", "400",
        ],
    );
    let value: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["partial"], true);
    assert_eq!(value["total"], 64);
    // --all ignores the deadline.
    let all = deadline_run(&s, &["find", "needle", ".", "--files", "--all"]);
    assert!(all.starts_with("200 files, ~"), "{all}");
}

#[test]
fn all_prints_header_and_conflicts_with_page() {
    let s = Sandbox::new();
    find_fixture(&s);
    let text = s.output(&["find", "needle", ".", "--all", "--budget", "50"]);
    let first = text.lines().next().unwrap();
    assert!(first.starts_with("13 matches in 13 files, ~"), "{first}");
    assert!(first.ends_with(" chars"));
    assert_eq!(text.lines().count(), 1 + 13 * 2);
    s.stderr(&["find", "needle", ".", "--all", "--page", "2"], 2);
    hundred_lines(&s);
    let read = s.output(&["read", "lines.txt", "--all"]);
    assert!(read.starts_with('~'));
    assert!(read.contains("line 099"));
    assert!(!read.contains("page "));
    let json = s.output(&["read", "lines.txt", "--all", "--json"]);
    let value: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["page"], "all");
    assert_eq!(value["pages"], 1);
}

#[test]
fn read_default_gives_page_count_and_page_reads_whole_file() {
    let s = Sandbox::new();
    hundred_lines(&s);
    let default = s.output(&["read", "lines.txt", "--budget", "300"]);
    assert!(default.contains("Outline:"));
    assert!(default.contains("First lines"));
    let footer = default.lines().last().unwrap();
    let pages: usize = footer
        .split(" pages")
        .next()
        .unwrap()
        .rsplit(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(pages > 3, "{footer}");
    assert_eq!(pages_of(&s, &["read", "lines.txt"], "300").len(), pages);
    let second = s.output(&["read", "lines.txt", "--budget", "300", "--page", "2"]);
    assert!(!second.contains("Outline:"));
    assert!(second.starts_with(|c: char| c.is_ascii_digit()));
    assert!(second.contains(&format!("page 2/{pages}")));
}

#[test]
fn json_output_has_page_pages_total() {
    let s = Sandbox::new();
    find_fixture(&s);
    let out = s.output(&[
        "find", "needle", ".", "--budget", "400", "--json", "--page", "2",
    ]);
    assert!(out.chars().count() <= 400, "{out}");
    let value: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(value["page"], 2);
    assert!(value["pages"].as_u64().unwrap() > 1);
    assert_eq!(value["total"], 13);
    assert!(value["truncatedChars"].as_u64().unwrap() > 0);
    let small = s.output(&["find", "needle", ".", "--json"]);
    let value: Value = serde_json::from_str(&small).unwrap();
    assert_eq!(value["page"], 1);
    assert_eq!(value["pages"], 1);
}

#[test]
fn replace_dry_run_and_json_data_page() {
    let s = Sandbox::new();
    find_fixture(&s);
    let text = s.output(&["replace", "needle", "pin", ".", "--budget", "300"]);
    assert!(
        text.starts_with("13 matches in 13 files (dry run)"),
        "{text}"
    );
    assert!(text.contains("next: --page 2"), "{text}");
    let keys: String = (0..200).map(|i| format!("\"key{i:03}\":{i},")).collect();
    s.write("data.json", format!("{{{keys}\"end\":0}}"));
    let text = s.output(&["json", "data.json", "--budget", "300", "--page", "2"]);
    assert!(text.contains("page 2/"), "{text}");
}

#[test]
fn stats_record_requested_page() {
    let s = Sandbox::new();
    find_fixture(&s);
    s.output(&["find", "needle", ".", "--budget", "300", "--page", "2"]);
    s.output(&["find", "needle", ".", "--all"]);
    s.output(&["find", "needle", "."]);
    let log = fs::read_to_string(s.home.path().join("bykit/stats.jsonl")).unwrap();
    let pages: Vec<Value> = log
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap()["page"].clone())
        .collect();
    assert_eq!(
        pages,
        vec![Value::from(2), Value::from("all"), Value::from(1)]
    );
    assert!(!log.contains("pkg/"));
}
