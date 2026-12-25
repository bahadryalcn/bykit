// replace --apply across many files: a short report, and no open file per changed file.
use assert_cmd::{cargo::cargo_bin_cmd, Command};
use std::{fs, path::Path};
use tempfile::{tempdir, TempDir};

struct Tree {
    root: TempDir,
    home: TempDir,
}

impl Tree {
    fn new() -> Self {
        Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
        }
    }
    fn path(&self) -> &Path {
        self.root.path()
    }
    /// `count` files `d{n % 8}/f{n}.txt` that each say `use old` once.
    fn files(&self, count: usize) -> Vec<String> {
        let mut names: Vec<String> = (0..count).map(|n| format!("d{}/f{n}.txt", n % 8)).collect();
        for name in &names {
            let path = self.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "use old\n").unwrap();
        }
        // The report is in path order, which compares components: d0/f10.txt before d0/f8.txt.
        names.sort_by(|a, b| Path::new(a).cmp(Path::new(b)));
        names
    }
    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path().join(name)).unwrap()
    }
    #[cfg(unix)]
    fn env(&self, cmd: &mut std::process::Command) {
        for key in [
            "APPDATA",
            "LOCALAPPDATA",
            "XDG_CONFIG_HOME",
            "XDG_STATE_HOME",
            "HOME",
        ] {
            cmd.env(key, self.home.path());
        }
        cmd.current_dir(self.path());
    }
    fn cmd(&self) -> Command {
        let mut cmd = cargo_bin_cmd!("bykit");
        cmd.current_dir(self.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path());
        cmd
    }
    fn stdout(&self, args: &[&str]) -> String {
        let output = self.cmd().args(args).assert().success();
        String::from_utf8(output.get_output().stdout.clone()).unwrap()
    }
}

#[cfg(not(bykit_bench))]
#[test]
fn ordinary_build_cannot_enable_benchmark_writes() {
    let tree = Tree::new();
    fs::create_dir(tree.path().join("src")).unwrap();
    fs::write(tree.path().join("src/a.tsx"), "old").unwrap();
    tree.cmd()
        .env("BYKIT_BENCH_REPLACE_ROOT", tree.path())
        .args([
            "replace",
            "old",
            "new",
            "src",
            "--apply",
            "--bench-in-place",
        ])
        .assert()
        .code(2);
    assert_eq!(tree.read("src/a.tsx"), "old");
}

#[test]
fn literal_plan_keeps_bom_endings_and_nonoverlapping_byte_ranges() {
    let t = Tree::new();
    let file = t.path().join("mixed.txt");
    for replacement in ["", "$1", "yeni🐈🐈"] {
        let body = "şşş\r\nşşşş\nother\r\nşş";
        fs::write(&file, format!("\u{feff}{body}")).unwrap();
        let out = t.stdout(&[
            "replace",
            "şş",
            replacement,
            "mixed.txt",
            "--apply",
            "--expect",
            "4",
            "--max",
            "4",
        ]);
        assert!(out.contains("4 matches in 1 file"), "{out}");
        assert_eq!(
            t.read("mixed.txt"),
            format!("\u{feff}{}", body.replace("şş", replacement))
        );
    }
    // The BOM is metadata. Only an embedded byte order mark is a match.
    fs::write(&file, "\u{feff}abc\u{feff}def").unwrap();
    t.stdout(&[
        "replace",
        "\u{feff}",
        "!",
        "mixed.txt",
        "--apply",
        "--expect",
        "1",
    ]);
    assert_eq!(t.read("mixed.txt"), "\u{feff}abc!def");
}

#[test]
fn rejected_plans_still_count_every_match_and_report_original_lines() {
    let t = Tree::new();
    let body = "old\n".repeat(25_000);
    fs::write(t.path().join("a.txt"), &body).unwrap();
    fs::write(t.path().join("b.txt"), "old\n").unwrap();
    for (pattern, replacement, flags) in [
        ("old", "longer", &[][..]),
        ("(old)", "$1$1\n$1", &["--regex"][..]),
        ("old", "one\ntwo", &[][..]),
    ] {
        let args = [
            "replace",
            pattern,
            replacement,
            ".",
            "--apply",
            "--max",
            "0",
        ];
        let refused = t.cmd().args(args).args(flags).assert().failure();
        let error = String::from_utf8_lossy(&refused.get_output().stderr);
        assert!(error.contains("25001 matches exceeds --max 0"), "{error}");
        let mismatch = t
            .cmd()
            .args(args)
            .args(flags)
            .args(["--expect", "1"])
            .assert()
            .failure();
        let error = String::from_utf8_lossy(&mismatch.get_output().stderr);
        assert!(
            error.contains("25001 matches in 2 files, expected 1"),
            "{error}"
        );
        assert!(
            error.contains("a.txt: 25000 (first at lines 1, 2 and 3)"),
            "{error}"
        );
        assert!(error.contains("b.txt: 1 (line 1)"), "{error}");
        assert_eq!(t.read("a.txt"), body);
        assert_eq!(t.read("b.txt"), "old\n");
        assert_eq!(fs::read_dir(t.path()).unwrap().count(), 2);
    }
}

#[test]
fn quiet_keeps_totals_and_checks_before_applying_every_file() {
    let t = Tree::new();
    let names = t.files(25);
    let args = ["replace", "old", "new", ".", "--apply", "--quiet"];
    t.cmd().args(&args[..4]).arg("--quiet").assert().code(2);
    t.cmd().args(args).arg("--all").assert().code(2);
    let mismatch = t
        .cmd()
        .args(args)
        .args(["--expect", "1"])
        .assert()
        .failure();
    let message = String::from_utf8_lossy(&mismatch.get_output().stderr);
    assert!(
        message.contains("nothing written") && message.contains("15 more files"),
        "{message}"
    );
    t.cmd().args(args).args(["--max", "24"]).assert().failure();
    assert!(names.iter().all(|path| t.read(path) == "use old\n"));
    let result = t.cmd().args(args).arg("--json").assert().success();
    let json: serde_json::Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
    assert_eq!(json["total"], 25);
    assert_eq!(json["output"], "25 matches in 25 files (applied)");
    assert!(names.iter().all(|path| t.read(path) == "use new\n"));
    assert_eq!(t.stdout(&args), "0 matches\n");
}

#[test]
fn an_applied_run_lists_the_first_files_and_counts_the_rest() {
    let t = Tree::new();
    let names = t.files(25);
    // Up to 3 files, every one is listed with its changed line numbers.
    let few = &names[..3];
    let mut args = vec!["replace", "old", "new"];
    args.extend(few.iter().map(String::as_str));
    args.push("--apply");
    let mut expected = vec!["3 matches in 3 files (applied)".to_owned()];
    expected.extend(few.iter().map(|name| format!("{name}: 1 (line 1)")));
    assert_eq!(t.stdout(&args), expected.join("\n") + "\n");
    // More than 3 files: default --apply prints only the totals header to keep output compact.
    assert_eq!(
        t.stdout(&["replace", "old", "new", ".", "--apply"]),
        "22 matches in 22 files (applied)\n"
    );
    for name in &names {
        assert_eq!(t.read(name), "use new\n");
    }
    // --all on the applied run lists every file; the size line leads, as for every --all.
    let all = t.stdout(&["replace", "new", "newer", ".", "--apply", "--all"]);
    let mut lines = all.lines().skip_while(|line| line.starts_with('~'));
    assert_eq!(lines.next(), Some("25 matches in 25 files (applied)"));
    let listed: Vec<&str> = lines.collect();
    let expected: Vec<String> = names
        .iter()
        .map(|name| format!("{name}: 1 (line 1)"))
        .collect();
    assert_eq!(listed, expected);
    // A dry run still pages through every file.
    let dry = t.stdout(&["replace", "newer", "x", "."]);
    assert!(
        dry.starts_with("25 matches in 25 files (dry run)\n"),
        "{dry}"
    );
    assert!(dry.contains(&format!("{} (1 match)", names[24])), "{dry}");
}

#[test]
fn bulk_applied_run_keeps_warnings_and_quiet_omits_small_file_lists() {
    let t = Tree::new();
    let names = t.files(6);
    // --quiet omits the per-file lines even for <= 3 files.
    let mut quiet_small = vec!["replace", "old", "mid"];
    quiet_small.extend(names[..2].iter().map(String::as_str));
    quiet_small.extend(["--apply", "--quiet"]);
    assert_eq!(t.stdout(&quiet_small), "2 matches in 2 files (applied)\n");

    // A broken ignore rule in an unrelated directory is still reported on a bulk (> 3 files) apply.
    let vendor = t.path().join("vendor");
    fs::create_dir_all(&vendor).unwrap();
    fs::write(vendor.join(".gitignore"), "[z-a].txt\n").unwrap();
    fs::write(vendor.join("clean.txt"), "unrelated\n").unwrap();

    let out = t.stdout(&["replace", "old", "new", ".", "--apply"]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert_eq!(lines[0], "4 matches in 4 files (applied)");
    assert!(
        lines[1].starts_with("(skipped 1 broken ignore rule, e.g. vendor/.gitignore line 1:"),
        "{out}"
    );
    // And --json keeps total and warning in compact bulk apply.
    let json_out = t
        .cmd()
        .args(["replace", "new", "done", ".", "--apply", "--json"])
        .assert()
        .success();
    let json: serde_json::Value = serde_json::from_slice(&json_out.get_output().stdout).unwrap();
    assert_eq!(json["total"], 4);
    let output = json["output"].as_str().unwrap();
    assert!(
        output.starts_with("4 matches in 4 files (applied)\n(skipped 1 broken ignore rule"),
        "{output}"
    );
}

#[test]
fn single_pass_replace_handles_multiline_regex_and_bom_files() {
    let t = Tree::new();
    let write = |rel: &str, bytes: &[u8]| {
        let path = t.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    };
    write("src/a.txt", b"\xef\xbb\xbfa1\r\nb1\r\na2\r\nb2\r\n");
    write("src/b.txt", b"a3\nb3\n");
    write("src/bin.dat", b"a1\0b1\n");
    write("src/latin1.txt", b"a1\nb1 \xe9\n");

    // Multiline literal across CRLF and LF.
    let out = t.stdout(&["replace", "a1\nb1", "X\nY\nZ", "src", "--apply"]);
    // `latin1.txt` matches and is left alone, and says so; `bin.dat` does not match.
    assert_eq!(
        out,
        "1 match in 1 file (applied)\n\
         not changed: 1 matching file is binary or not UTF-8: src/latin1.txt (not UTF-8)\n\
         src/a.txt: 1 (line 1)\n"
    );
    assert_eq!(
        fs::read(t.path().join("src/a.txt")).unwrap(),
        b"\xef\xbb\xbfX\r\nY\r\nZ\r\na2\r\nb2\r\n"
    );
    assert_eq!(fs::read(t.path().join("src/bin.dat")).unwrap(), b"a1\0b1\n");

    // Regex without captures ($) and with captures ($1).
    let out = t.stdout(&[
        "replace", r"a(\d+)", "k$1", "src", "--regex", "--apply", "--all",
    ]);
    assert!(
        out.contains(
            "2 matches in 2 files (applied)\n\
             not changed: 2 matching files are binary or not UTF-8: src/bin.dat (NUL byte), \
             src/latin1.txt (not UTF-8)\nsrc/a.txt: 1 (line 4)\nsrc/b.txt: 1 (line 1)"
        ),
        "{out}"
    );
    assert_eq!(
        fs::read(t.path().join("src/a.txt")).unwrap(),
        b"\xef\xbb\xbfX\r\nY\r\nZ\r\nk2\r\nb2\r\n"
    );
    assert_eq!(fs::read(t.path().join("src/b.txt")).unwrap(), b"k3\nb3\n");
    assert_eq!(
        fs::read(t.path().join("src/latin1.txt")).unwrap(),
        b"a1\nb1 \xe9\n"
    );
}

/// Runs bykit under `ulimit LIMIT`, e.g. `-n 64`: 64 open files, far fewer than two per file.
/// The output is stdout, then stderr.
#[cfg(unix)]
fn with_few_files(t: &Tree, limit: &str, args: &[&str]) -> (bool, String) {
    let mut cmd = std::process::Command::new("sh");
    cmd.args(["-c", &format!(r#"ulimit {limit} && exec "$0" "$@""#)])
        .arg(assert_cmd::cargo::cargo_bin!("bykit"))
        .args(args);
    t.env(&mut cmd);
    let output = cmd.output().unwrap();
    let text = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    (output.status.success(), text.into_owned())
}

#[cfg(unix)]
#[test]
fn replace_apply_changes_more_files_than_it_may_open() {
    let t = Tree::new();
    let names = t.files(300);
    // `-n` also sets the hard limit, so bykit cannot raise it: no file may stay open per file.
    let (ok, output) = with_few_files(&t, "-n 64", &["replace", "old", "new", ".", "--apply"]);
    assert!(ok, "{output}");
    assert!(
        output.starts_with("300 matches in 300 files (applied)\n"),
        "{output}"
    );
    for name in &names {
        assert_eq!(t.read(name), "use new\n", "{name}");
    }
    // No temporary file is left behind.
    let left: usize = (0..8)
        .map(|n| {
            fs::read_dir(t.path().join(format!("d{n}")))
                .unwrap()
                .count()
        })
        .sum();
    assert_eq!(left, 300);
}

#[cfg(unix)]
#[test]
fn edit_creates_more_files_than_it_may_open() {
    let t = Tree::new();
    let edits: Vec<_> = (0..150)
        .map(|n| serde_json::json!({"path": format!("new{}/f{n}.txt", n % 8), "create": "made\n"}))
        .collect();
    fs::write(
        t.path().join("plan.json"),
        serde_json::json!({ "edits": edits }).to_string(),
    )
    .unwrap();
    // A new file stays open until the call is done, so bykit raises the soft limit.
    let (ok, output) = with_few_files(&t, "-S -n 64", &["edit", "--file", "plan.json"]);
    assert!(ok, "{output}");
    for n in 0..150 {
        assert_eq!(t.read(&format!("new{}/f{n}.txt", n % 8)), "made\n");
    }
}
