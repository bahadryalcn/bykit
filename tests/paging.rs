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
            .env_remove("BYKIT_STATS")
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
    let pages = pages_of(
        &s,
        &["read", "lines.txt", "--lines", "1:100", "--line-numbers"],
        "200",
    );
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
    assert!(text.starts_with("1:2\nxxx"), "{text}");
    assert!(text.lines().nth(1).unwrap().ends_with('…'));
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
fn find_page_one_starts_with_an_index_of_every_file() {
    let s = Sandbox::new();
    find_fixture(&s);
    let text = s.output(&["find", "needle", ".", "--budget", "300"]);
    assert!(
        text.starts_with(
            "13 matches in 13 files, ~344 chars with --all; where:\n\
             pkg/: 13 in 13 files, 6 subdirectories\n\n\
             pkg/alpha/f0.txt\n1: needle\n"
        ),
        "{text}"
    );
    let footer = text.lines().last().unwrap();
    assert_eq!(footer, "page 1/2 · 13 matches in 13 files · next: --page 2");
    assert!(text.chars().count() <= 300);
    // The index is on page 1 only, and the pages hold every match once.
    let pages = pages_of(&s, &["find", "needle", "."], "300");
    assert!(!pages[1].contains("where:"), "{}", pages[1]);
    let matches = pages.iter().map(|page| page.matches("1: needle").count());
    assert_eq!(matches.sum::<usize>(), 13);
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
fn find_index_counts_directories_files_and_the_files_beside_them() {
    let s = Sandbox::new();
    for (dir, count) in [("src/app/chat", 8), ("src/app/usage", 4), ("src/lib", 2)] {
        for index in 0..count {
            s.write(&format!("{dir}/f{index}.txt"), "needle\n");
        }
    }
    s.write("src/main.txt", "needle\nneedle\n");
    s.write("src/util.txt", "needle\n");
    let index = |args: &[&str]| {
        let text = s.output(args);
        text.split("\n\n").next().unwrap().to_owned()
    };
    // The page has room for the totals only, for one entry, for three, for every file.
    assert_eq!(
        index(&["find", "needle", ".", "--budget", "200"]),
        "17 matches in 16 files, ~469 chars with --all"
    );
    assert_eq!(
        index(&["find", "needle", ".", "--budget", "300"]),
        "17 matches in 16 files, ~469 chars with --all; where:\n\
         src/: 17 in 16 files, 2 subdirectories"
    );
    assert_eq!(
        index(&["find", "needle", ".", "--budget", "350"]),
        "17 matches in 16 files, ~469 chars with --all; where:\n\
         src/app/: 12 in 12 files, 2 subdirectories\n\
         src/lib/: 2 in 2 files\n\
         src/*: 3 in 2 files"
    );
    assert_eq!(
        index(&["find", "needle", ".", "--budget", "400"]),
        "17 matches in 16 files, ~469 chars with --all; where:\n\
         src/app/chat/: 8 in 8 files\n\
         src/app/usage/: 4 in 4 files\n\
         src/lib/: 2 in 2 files\n\
         src/main.txt: 2\n\
         src/util.txt: 1"
    );
    // With --files and --count, files are not entries: the result lists them.
    assert_eq!(
        index(&["find", "needle", ".", "--files", "--budget", "200"]),
        "16 files, ~299 chars with --all; where:\n\
         src/: 16 files, 2 subdirectories"
    );
}

#[test]
fn a_page_inside_a_file_starts_with_its_path() {
    let s = Sandbox::new();
    let text: String = (1..=40).map(|i| format!("needle {i}\n")).collect();
    s.write("a.txt", &text);
    s.write("b.txt", "needle\n");
    let pages = pages_of(&s, &["find", "needle", "."], "200");
    assert!(pages.len() > 3);
    for page in &pages[1..pages.len() - 1] {
        assert!(page.starts_with("a.txt\n"), "{page}");
        assert!(page.chars().count() <= 200, "{page}");
    }
    // A path never ends a page: it moves to the next one with its first match.
    for page in &pages {
        let body: Vec<_> = page.lines().collect();
        let last = body[body.len() - 2];
        assert!(last.contains(": needle"), "{page}");
    }
    let shown: usize = pages
        .iter()
        .map(|page| page.matches(": needle").count())
        .sum();
    assert_eq!(shown, 41);
}

#[test]
fn find_and_outline_print_a_result_whole_within_half_a_page_more() {
    let s = Sandbox::new();
    // About 5,000 characters: over the 4,000 page, within 6,000.
    for index in 0..100 {
        s.write(
            &format!("src/f{index:03}.txt"),
            "the needle is here\nand again a needle\n",
        );
    }
    let text = s.output(&["find", "needle", "."]);
    assert!(!text.contains("page 1/"), "{text}");
    assert_eq!(text.matches(": ").count(), 200);
    assert!(text.chars().count() > 4000);
    // --budget is a hard page size.
    let text = s.output(&["find", "needle", ".", "--budget", "4000"]);
    assert!(text.contains("page 1/2"), "{text}");
    // About 15,000 characters do not fit: it pages at 4,000 with the index first.
    for index in 100..300 {
        s.write(
            &format!("src/f{index:03}.txt"),
            "the needle is here\nand again a needle\n",
        );
    }
    let text = s.output(&["find", "needle", "."]);
    assert!(text.starts_with("600 matches in 300 files"), "{text}");
    assert!(text.contains("page 1/"), "{text}");
    assert!(text.chars().count() <= 4000);

    // An outline pages at 16,000 characters, and fits whole up to 24,000.
    let methods: String = (0..450)
        .map(|m| format!("  method{m:03}(input: string): number {{\n    return {m};\n  }}\n"))
        .collect();
    s.write("big.ts", format!("export class Big {{\n{methods}}}\n"));
    let text = s.output(&["read", "big.ts", "--outline"]);
    assert!(!text.contains("page 1/"), "{}", text.len());
    assert!(text.chars().count() > 16_000);
    assert!(
        text.ends_with(" 1349: method449(input: string): number\n"),
        "{text}"
    );
    let text = s.output(&["read", "big.ts", "--outline", "--budget", "4000"]);
    let footer = text.lines().last().unwrap();
    assert!(
        footer.starts_with("page 1/") && footer.contains(" · 451 declarations · next: --page 2"),
        "{footer}"
    );
    // Page 2 starts among the members of the class, so the class line comes again.
    let text = s.output(&[
        "read",
        "big.ts",
        "--outline",
        "--budget",
        "4000",
        "--page",
        "2",
    ]);
    assert!(text.starts_with("1: export class Big\n "), "{text}");
    let all = s.output(&["read", "big.ts", "--outline", "--all"]);
    assert!(all.starts_with("451 declarations, ~"), "{all}");
}

#[test]
fn a_directory_outline_has_an_index_on_page_one() {
    let s = Sandbox::new();
    for index in 0..30 {
        let functions: String = (0..10)
            .map(|f| format!("export function f{f}() {{}}\n"))
            .collect();
        s.write(&format!("src/m{index:02}.ts"), functions);
    }
    s.write("lib/a.ts", "export const a = 1;\n");
    let text = s.output(&["read", ".", "--outline", "--budget", "600"]);
    assert!(
        text.starts_with(
            "301 declarations in 31 files, ~8,500 chars with --all; where:\n\
             lib/a.ts: 1\nsrc/: 300 in 30 files\n\n\
             lib/a.ts\n1: export const a = 1\nsrc/m00.ts\n1: export function f0() {}\n"
        ),
        "{text}"
    );
    assert!(text.chars().count() <= 600);
    assert!(text
        .lines()
        .last()
        .unwrap()
        .contains("301 declarations in 31 files"));
}

#[test]
fn find_last_page_has_no_next_and_single_page_has_no_footer() {
    let s = Sandbox::new();
    find_fixture(&s);
    let pages = pages_of(&s, &["find", "needle", "."], "300");
    let last = pages.last().unwrap();
    let footer = last.lines().next_back().unwrap();
    assert!(!footer.contains("next:"), "{footer}");
    assert!(footer.starts_with(&format!("page {0}/{0}", pages.len())));
    let whole = s.output(&["find", "needle", ".", "--budget", "5000"]);
    assert!(!whole.contains("page 1/"));
    assert!(!whole.contains("where:"));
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
    // `outline + lines 1-K of 100 · full text: --page 1 (N pages)`
    assert!(footer.starts_with("outline + lines 1-"), "{footer}");
    assert!(
        footer.contains(" of 100 · full text: --page 1 ("),
        "{footer}"
    );
    let pages: usize = footer
        .split(" pages)")
        .next()
        .unwrap()
        .rsplit('(')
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

/// 100 lines whose numbered view has exactly `numbered` characters.
fn numbered_file(numbered: usize, c: char, eol: &str) -> String {
    // "1: " to "100: " and the newlines between the lines.
    let body = numbered - 392 - 99;
    (0..100)
        .map(|i| {
            let len = body / 100 + usize::from(i < body % 100);
            format!("{}{eol}", c.to_string().repeat(len))
        })
        .collect()
}

/// A file of exactly `chars` characters, in lines of 100.
fn sized_file(chars: usize, c: char, eol: &str) -> String {
    let line = 100 - eol.len();
    let mut text = format!("{}{eol}", c.to_string().repeat(line)).repeat(chars / 100);
    text.push_str(&c.to_string().repeat(chars % 100));
    text
}

#[test]
fn read_prints_a_file_of_up_to_12_000_characters_whole() {
    // Characters, not bytes, and the file as it is: no line numbers.
    for (c, eol) in [('x', "\n"), ('界', "\n"), ('x', "\r\n")] {
        let s = Sandbox::new();
        for size in [4600, 11_999, 12_000] {
            let text = sized_file(size, c, eol);
            s.write("near.txt", &text);
            let out = s.output(&["read", "near.txt"]);
            assert_eq!(
                out.replace('\r', "").trim_end(),
                text.replace('\r', "").trim_end(),
                "{size}"
            );
        }
        // The text counts as shown: a CRLF is one character.
        let over = if eol == "\n" { 12_001 } else { 12_200 };
        s.write("over.txt", sized_file(over, c, eol));
        let out = s.output(&["read", "over.txt"]);
        assert!(out.starts_with("Outline:"), "{out}");
        assert!(out.contains("full text: --page 1 ("), "{out}");
        assert!(out.chars().count() <= 4000);
        // A size someone asked for keeps its meaning.
        for args in [&["--budget", "4000"][..], &["--page", "1"]] {
            let out = s.output(&[&["read", "near.txt"][..], args].concat());
            assert!(out.chars().count() <= 4000, "{args:?}");
        }
    }
}

#[test]
fn find_prints_up_to_12_000_characters_whole() {
    // Path, line number and text of 100 matching lines, `size` characters in all.
    let found = |size: usize| {
        let s = Sandbox::new();
        // "a.txt\n", then "N: " and a newline for each line but the last.
        let body = size - 6 - 392 - 99;
        let text: String = (0..100)
            .map(|i| {
                let len = body / 100 + usize::from(i < body % 100);
                format!("needle{}\n", "x".repeat(len - 6))
            })
            .collect();
        s.write("a.txt", text);
        let out = s.output(&["find", "needle", "a.txt"]);
        let json = s.output(&["find", "needle", "a.txt", "--json"]);
        let json: Value = serde_json::from_str(&json).unwrap();
        assert!(json["pages"].as_u64().unwrap() > 1, "{json}");
        let budget = s.output(&["find", "needle", "a.txt", "--budget", "4000"]);
        assert!(budget.contains("page 1/"), "{budget}");
        out
    };
    let out = found(11_990);
    assert!(!out.contains("page 1/"), "{out}");
    assert!(out.chars().count() > 11_900, "{}", out.chars().count());
    let out = found(12_100);
    assert!(out.contains("page 1/"), "{out}");
    assert!(out.chars().count() <= 4000);
}

#[test]
fn read_fit_slack_leaves_chosen_views_and_limits_alone() {
    let s = Sandbox::new();
    s.write("near.txt", numbered_file(4999, 'x', "\n"));
    // --budget is a hard limit; the file itself has 4,608 characters.
    let out = s.output(&["read", "near.txt", "--budget", "4500"]);
    assert!(out.starts_with("Outline:"), "{out}");
    assert!(out.chars().count() <= 4500, "{out}");
    let out = s.output(&["read", "near.txt", "--budget", "4700"]);
    assert_eq!(out, numbered_file(4999, 'x', "\n"));
    for args in [
        &["--page", "1"][..],
        &["--line-numbers"],
        &["--no-line-numbers"],
    ] {
        let out = s.output(&[&["read", "near.txt"][..], args].concat());
        assert!(out.contains("next: --page 2"), "{args:?}: {out}");
    }
    let out = s.output(&["read", "near.txt", "--json"]);
    let value: Value = serde_json::from_str(&out).unwrap();
    assert!(value["output"].as_str().unwrap().starts_with("Outline:"));
}

#[test]
fn pages_of_a_larger_file_still_cover_every_line_once() {
    let s = Sandbox::new();
    let text: String = (1..=270)
        .map(|i| format!("row {i:03} {}\n", "x".repeat(40)))
        .collect();
    s.write("big.txt", text);
    let overview = s.output(&["read", "big.txt"]);
    assert!(
        overview.contains("full text: --page 1 (4 pages)"),
        "{overview}"
    );
    let pages =
        [1, 2, 3, 4].map(|page| s.output(&["read", "big.txt", "--page", &page.to_string()]));
    let rows: Vec<_> = pages
        .iter()
        .flat_map(|page| page.lines())
        .filter_map(|line| line.split_once(": row "))
        .map(|(number, _)| number.parse::<usize>().unwrap())
        .collect();
    assert_eq!(rows, (1..=270).collect::<Vec<_>>());
    s.stderr(&["read", "big.txt", "--page", "5"], 2);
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

/// The walk searches files as it finds them and stops doing so early. Whatever the deadline
/// leaves out, the files shown are the first ones in path order, each once.
#[test]
fn a_stopped_scan_shows_the_first_files_in_path_order() {
    let s = Sandbox::new();
    let mut every = Vec::new();
    for folder in ["a", "a/deep", "b", "c-d", "c"] {
        for index in 0..120 {
            let path = format!("{folder}/f{index:03}.txt");
            s.write(
                &path,
                if index % 7 == 0 {
                    "needle hay\n"
                } else {
                    "needle\n"
                },
            );
            every.push(path);
        }
    }
    every.sort_by(|a, b| std::path::Path::new(a).cmp(std::path::Path::new(b)));
    for roots in [
        &["."][..],
        &["a", "b", "c", "c-d"],
        &["a", "a/deep", "b", "c", "c-d", "./b"],
    ] {
        for limit in ["0", "4", "12", "40", "60000"] {
            let mut args = vec!["find", "needle"];
            args.extend(roots);
            args.extend(["--files", "--json", "--budget", "1000000"]);
            let out = s
                .cmd()
                .env("BYKIT_SCAN_DEADLINE_MS", limit)
                .args(&args)
                .output()
                .unwrap();
            let value: Value = serde_json::from_slice(&out.stdout).unwrap();
            // A stopped scan adds a line that says so.
            let shown: Vec<&str> = value["output"]
                .as_str()
                .unwrap()
                .lines()
                .filter(|line| line.ends_with(".txt"))
                .collect();
            assert!(shown.len() >= 64, "{limit} {}", shown.len());
            assert_eq!(shown, every[..shown.len()], "{limit} {roots:?}");
            assert_eq!(
                value["partial"] == true,
                shown.len() < every.len(),
                "{limit}"
            );
            let mut args = vec!["find", "-c", "-e", "needle", "-e", "hay", "--json"];
            args.extend(roots);
            let out = s
                .cmd()
                .env("BYKIT_SCAN_DEADLINE_MS", limit)
                .args(&args)
                .output()
                .unwrap();
            let value: Value = serde_json::from_slice(&out.stdout).unwrap();
            let scanned = value["scannedFiles"].as_u64().unwrap() as usize;
            let hay = every[..scanned].iter().filter(|path| {
                let index: usize = path[path.len() - 7..path.len() - 4].parse().unwrap();
                index.is_multiple_of(7)
            });
            assert_eq!(value["counts"][0]["files"], scanned, "{limit} {roots:?}");
            assert_eq!(
                value["counts"][1]["files"],
                hay.count(),
                "{limit} {roots:?}"
            );
        }
    }
}
