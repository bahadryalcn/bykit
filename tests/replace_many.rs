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
    // Up to 10 files, every one.
    let few = &names[..3];
    let mut args = vec!["replace", "old", "new"];
    args.extend(few.iter().map(String::as_str));
    args.push("--apply");
    let mut expected = vec!["3 matches in 3 files (applied)".to_owned()];
    expected.extend(few.iter().map(|name| format!("{name}: 1 (line 1)")));
    assert_eq!(t.stdout(&args), expected.join("\n") + "\n");
    // More files: the first 10, then how many more and where to see them.
    let mut expected = vec!["22 matches in 22 files (applied)".to_owned()];
    expected.extend(
        names[3..13]
            .iter()
            .map(|name| format!("{name}: 1 (line 1)")),
    );
    expected.push("and 12 more files (bykit diff lists them)".into());
    assert_eq!(
        t.stdout(&["replace", "old", "new", ".", "--apply"]),
        expected.join("\n") + "\n"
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
