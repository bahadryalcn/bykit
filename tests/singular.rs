//! A count of one takes the singular (`1 match in 1 file`), and other counts keep the plural.
use assert_cmd::cargo::cargo_bin_cmd;
use libsqlite3_sys as ffi;
use serde_json::Value;
use std::{ffi::CString, fs, path::Path, process::Command};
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
    /// The exit code and stdout + stderr.
    fn run(&self, args: &[&str]) -> (i32, String) {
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
        let text = [output.stdout, output.stderr].concat();
        (
            output.status.code().unwrap(),
            String::from_utf8(text).unwrap(),
        )
    }
    /// The output of a call that must succeed.
    fn ok(&self, args: &[&str]) -> String {
        let (code, text) = self.run(args);
        assert_eq!(code, 0, "{args:?}: {text}");
        text
    }
    fn git(&self, args: &[&str]) {
        let status = Command::new("git")
            .current_dir(self.root.path())
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args(["-c", "core.autocrlf=false"])
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

const ONE: &str = "export function helper() {\n  return 1;\n}\n";
const TWO: &str = "export function helper() {\n  return helper;\n}\n";

#[test]
fn replace_counts_matches_and_files() {
    let s = Sandbox::new();
    s.write("src/b.ts", ONE);
    assert_eq!(
        s.ok(&["replace", "helper", "x", "src"]),
        "1 match in 1 file (dry run)\nsrc/b.ts (1 match)\n  1: export function helper() {\n"
    );
    // `--json` holds the same text; no field depends on the count.
    let json: Value = serde_json::from_str(&s.ok(&["replace", "helper", "x", "src", "--json"]))
        .expect("replace --json");
    assert!(
        json["output"]
            .as_str()
            .unwrap()
            .starts_with("1 match in 1 file (dry run)\nsrc/b.ts (1 match)\n"),
        "{json}"
    );
    assert_eq!(json["total"], 1, "{json}");

    s.write("src/b.ts", TWO);
    let text = s.ok(&["replace", "helper", "x", "src"]);
    assert!(
        text.starts_with("2 matches in 1 file (dry run)\nsrc/b.ts (2 matches)\n"),
        "{text}"
    );
    s.write("src/c.ts", ONE);
    let text = s.ok(&["replace", "helper", "x", "src"]);
    assert!(
        text.starts_with("3 matches in 2 files (dry run)\nsrc/b.ts (2 matches)\n"),
        "{text}"
    );
    assert!(text.contains("\nsrc/c.ts (1 match)\n"), "{text}");
    assert_eq!(
        first_line(&s.ok(&["replace", "helper", "x", "src/c.ts", "--apply"])),
        "1 match in 1 file (applied)"
    );
    // More matches than `--max` allows.
    let (code, text) = s.run(&[
        "replace", "function", "y", "src/c.ts", "--apply", "--max", "0",
    ]);
    assert_eq!(
        (code, text.as_str()),
        (2, "error: 1 match exceeds --max 0; nothing written\n")
    );
    let (code, text) = s.run(&["replace", "helper", "y", "src", "--apply", "--max", "1"]);
    assert_eq!(
        (code, text.as_str()),
        (2, "error: 2 matches exceeds --max 1; nothing written\n")
    );
}

#[test]
fn find_and_read_summaries() {
    let s = Sandbox::new();
    s.write("src/b.ts", ONE);
    s.write("five.txt", "5");
    for (args, start) in [
        (&["find", "helper", "--all"][..], "1 match in 1 file, ~"),
        (&["find", "helper", "--files", "--all"], "1 file, ~"),
        (
            &["find", "helper", "--count", "--all"],
            "1 match in 1 file, ~",
        ),
        (
            &["read", "src/b.ts", "--outline", "--all"],
            "1 declaration, ~",
        ),
        (
            &["refs", "helper", "--all"],
            "1 declaration, 0 references, ~",
        ),
        (&["map", "--all"], "2 files, ~"),
        (&["map", "src", "--all"], "1 file, ~"),
        // One character of output.
        (&["read", "five.txt", "--all"], "~1 char"),
    ] {
        let text = s.ok(args);
        assert!(first_line(&text).starts_with(start), "{args:?}: {text}");
    }
    assert_eq!(s.ok(&["read", "five.txt", "--all"]), "~1 char\n5\n");
    assert_eq!(
        first_line(&s.ok(&["read", "src/b.ts", "--all"])),
        "~40 chars"
    );

    s.write("src/c.ts", "import { helper } from './b';\nhelper();\n");
    for (args, start) in [
        (&["find", "helper", "--all"][..], "3 matches in 2 files, ~"),
        (&["find", "helper", "--files", "--all"], "2 files, ~"),
        (
            &["refs", "helper", "--all"],
            "1 declaration, 2 references, ~",
        ),
    ] {
        let text = s.ok(args);
        assert!(first_line(&text).starts_with(start), "{args:?}: {text}");
    }
    // The footer of a paged result holds the same summary.
    let text = s.ok(&["find", "helper", "src/b.ts", "--budget", "30"]);
    assert!(
        text.contains("page 1/2 · 1 match in 1 file · next: --page 2"),
        "{text}"
    );
}

#[test]
fn json_key_counts() {
    let s = Sandbox::new();
    s.write("en.json", "{\"a\": 1}\n");
    s.write("src/b.ts", ONE);
    assert_eq!(
        s.ok(&["json", "en.json", "--has", "a"]),
        "1 key × 1 file: 1 complete, 0 missing somewhere\n\"a\": all 1\n"
    );
    assert_eq!(
        first_line(&s.ok(&["json", "en.json", "--unused-in", "src"])),
        "1 of 1 key unused in 1 file (only quoted literals count; keys built at runtime show \
         as unused)"
    );
    s.write("en.json", "{\"a\": 1, \"b\": 2}\n");
    s.write("src/c.ts", "t('a');\n");
    assert_eq!(
        first_line(&s.ok(&["json", "en.json", "--has", "a", "--has", "b"])),
        "2 keys × 1 file: 2 complete, 0 missing somewhere"
    );
    assert_eq!(
        first_line(&s.ok(&["json", "en.json", "--unused-in", "src"])),
        "1 of 2 keys unused in 2 files (only quoted literals count; keys built at runtime show \
         as unused)"
    );
}

#[test]
fn run_log_line_counts() {
    let s = Sandbox::new();
    s.write("one.txt", "hi\n");
    s.write("two.txt", "hi\nho\n");
    for (args, line) in [
        (
            &["run", "--tail", "5", "--", "bykit", "read", "one.txt"][..],
            "tail: last 1 of 1 line",
        ),
        (
            &["run", "--grep", "hi", "--", "bykit", "read", "one.txt"],
            "grep: 1 of 1 line matches /hi/",
        ),
        (
            &["run", "--tail", "5", "--", "bykit", "read", "two.txt"],
            "tail: last 2 of 2 lines",
        ),
        (
            &["run", "--grep", "hi", "--", "bykit", "read", "two.txt"],
            "grep: 1 of 2 lines match /hi/",
        ),
        (
            &["run", "--grep", "h", "--", "bykit", "read", "two.txt"],
            "grep: 2 of 2 lines match /h/",
        ),
    ] {
        // The inner call is this build too.
        let args: Vec<&str> = args
            .iter()
            .map(|arg| match *arg {
                "bykit" => env!("CARGO_BIN_EXE_bykit"),
                other => other,
            })
            .collect();
        let text = s.ok(&args);
        assert!(text.lines().any(|l| l == line), "{args:?}: {text}");
    }
}

#[test]
fn git_summaries() {
    let s = Sandbox::new();
    s.write("one.txt", "one\n");
    s.write("two.txt", "two\n");
    s.git(&["init", "-q", "-b", "main"]);
    s.git(&["add", "-A"]);
    s.git(&["commit", "-q", "-m", "first"]);
    assert!(
        first_line(&s.ok(&["history", "one.txt", "--all"])).starts_with("1 commit for one.txt, ~")
    );
    s.write("one.txt", "one\nmore\n");
    assert!(first_line(&s.ok(&["diff", "--all"])).starts_with("1 changed file, ~"));
    s.git(&["commit", "-q", "-a", "-m", "second"]);
    assert!(
        first_line(&s.ok(&["history", "one.txt", "--all"])).starts_with("2 commits for one.txt, ~")
    );
    s.write("one.txt", "one\n");
    s.write("two.txt", "two\nmore\n");
    assert!(first_line(&s.ok(&["diff", "--all"])).starts_with("2 changed files, ~"));
}

fn create(path: &Path, sql: &str) {
    let name = CString::new(path.to_string_lossy().as_bytes()).unwrap();
    let script = CString::new(sql).unwrap();
    let mut db = std::ptr::null_mut();
    // SAFETY: test-only setup with valid C strings; the handle is closed below.
    unsafe {
        assert_eq!(ffi::sqlite3_open(name.as_ptr(), &mut db), ffi::SQLITE_OK);
        let code = ffi::sqlite3_exec(
            db,
            script.as_ptr(),
            None,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        ffi::sqlite3_close(db);
        assert_eq!(code, ffi::SQLITE_OK);
    }
}

#[test]
fn sql_names_a_single_table_or_view_by_its_kind() {
    let s = Sandbox::new();
    let db = |name: &str, sql: &str| {
        create(&s.root.path().join(name), sql);
        s.ok(&["sql", name])
    };
    assert_eq!(db("empty.db", "VACUUM;"), "0 tables and views\n");
    assert_eq!(
        db(
            "table.db",
            "CREATE TABLE notes (id INTEGER); INSERT INTO notes VALUES (1);"
        ),
        "1 table\nnotes  1 row\n"
    );
    assert_eq!(
        db("view.db", "CREATE VIEW one AS SELECT 1 AS n;"),
        "1 view\none (view)  1 row\n"
    );
    assert_eq!(
        db(
            "both.db",
            "CREATE TABLE notes (id INTEGER); CREATE VIEW recent AS SELECT id FROM notes;"
        ),
        "2 tables and views\nnotes  0 rows\nrecent (view)  0 rows\n"
    );
    assert_eq!(
        db(
            "two.db",
            "CREATE TABLE a (id INTEGER); CREATE TABLE b (id INTEGER);"
        ),
        "2 tables and views\na  0 rows\nb  0 rows\n"
    );
}
