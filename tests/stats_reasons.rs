//! `stats` records a failure category for every command, the writing version and the
//! requested page; `BYKIT_STATS=off` turns logging off. `reason` lives in the binary, so
//! these tests trigger real errors and read the log back.
use assert_cmd::cargo::cargo_bin_cmd;
use assert_cmd::Command;
use libsqlite3_sys as ffi;
use serde_json::Value;
use std::{ffi::CString, fs, path::Path};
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
    fn cmd(&self) -> Command {
        let mut cmd = cargo_bin_cmd!("bykit");
        cmd.current_dir(self.path())
            .env_remove("BYKIT_STATS")
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path());
        cmd
    }
    fn log_path(&self) -> std::path::PathBuf {
        self.home.path().join("bykit/stats.jsonl")
    }
    fn records(&self) -> Vec<Value> {
        fs::read_to_string(self.log_path())
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }
    fn stats(&self, args: &[&str]) -> String {
        let out = self.cmd().arg("stats").args(args).output().unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap()
    }
}

fn create_db(path: &Path) {
    let name = CString::new(path.to_string_lossy().as_bytes()).unwrap();
    let script = CString::new("CREATE TABLE t(x); INSERT INTO t VALUES (1);").unwrap();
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
fn real_errors_of_each_family_get_a_reason() {
    let s = Sandbox::new();
    let root = s.path();
    fs::write(root.join("a.txt"), "hello\nworld\n").unwrap();
    fs::write(root.join("a.json"), r#"{"a":{"b":[1]}}"#).unwrap();
    fs::write(root.join("bad.json"), r#"{"a":"#).unwrap();
    fs::write(root.join("a.yaml"), "a: 1\n").unwrap();
    fs::write(root.join("notpng.png"), "x").unwrap();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(root.join("src/.gitignore"), "junk\n![z-a].txt\n").unwrap();
    fs::write(root.join("src/ok.txt"), "\"a\"\n").unwrap();
    create_db(&root.join("t.db"));

    let cases: &[(&[&str], &str)] = &[
        (&["read", "missing.txt"], "io"),
        (&["sql", "missing.db", "SELECT 1"], "io"),
        (&["serve", "a.txt"], "io"),
        (&["find", "x", "no-such-dir"], "not_found"),
        (&["find", "absent", "a.txt", "--all"], "no_matches"),
        (&["find", "absent", "a.txt", "no-such-dir"], "not_found"),
        (&["find", "absent", "src"], "partial"),
        (&["json", "a.json", "--unused-in", "src"], "partial"),
        (&["json", "a.json", "a["], "path_syntax"),
        (&["find", "(?=a)", ".", "--regex"], "path_syntax"),
        (&["json", "a.json", "a.zz"], "not_found"),
        (&["json", "a.json", "a.b[5]"], "not_found"),
        (&["read", "a.txt", "--around", "zzz"], "not_found"),
        (&["sql", "t.db", "SELECT nope FROM t"], "not_found"),
        (&["sql", "t.db", "SELECT * FROM nope"], "not_found"),
        (&["sql", "t.db", "DELETE FROM t"], "read_only"),
        (&["json", "a.yaml", "--set", "a=[2]"], "refused"),
        (&["sql", "t.db", "SELEC 1"], "sql_syntax"),
        (&["sql", "t.db", "SELECT 1; SELECT 2"], "sql_syntax"),
        (&["sql", "t.db", "SELECT"], "sql_syntax"),
        (&["read", "a.txt", "--lines", "bad"], "usage"),
        (&["port", "0"], "usage"),
        (&["stats", "--since", "bad"], "usage"),
        (&["wait", "ftp://example.invalid/"], "usage"),
        (&["wait", "no-such-file", "--timeout", "1"], "timeout"),
        (&["json", "bad.json", "a"], "data"),
        (&["shot", "notpng.png"], "data"),
    ];
    let mut expected = Vec::new();
    for (args, reason) in cases {
        let out = s.cmd().args(*args).output().unwrap();
        assert!(!out.status.success(), "{args:?} should fail");
        expected.push((args.join(" "), *reason));
    }
    // A missing browser override fails before any browser starts.
    let out = s
        .cmd()
        .env("BYKIT_BROWSER", root.join("no-such-browser.exe"))
        .args(["shot", "http://127.0.0.1:9/", "--out", "o.png"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    expected.push(("shot <url> with a missing BYKIT_BROWSER".into(), "browser"));

    let records = s.records();
    assert_eq!(records.len(), expected.len());
    for (record, (call, reason)) in records.iter().zip(&expected) {
        assert_eq!(record["reason"], *reason, "{call}: {record}");
        assert_ne!(record["exit"], 0, "{call}");
    }
    // Reasons are categories only: no paths, arguments or file contents.
    let log = fs::read_to_string(s.log_path()).unwrap();
    for private in [
        "missing.txt",
        "no-such-dir",
        "zzz",
        "nope",
        "SELEC",
        "hello",
    ] {
        assert!(!log.contains(private), "{private} leaked into {log}");
    }
}

#[test]
fn records_carry_the_version_and_successes_no_reason() {
    let s = Sandbox::new();
    fs::write(s.path().join("a.txt"), "hello\n").unwrap();
    s.cmd().args(["read", "a.txt"]).assert().success();
    let records = s.records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["v"], env!("CARGO_PKG_VERSION"));
    assert!(records[0].get("reason").is_none(), "{}", records[0]);
}

#[test]
fn old_unversioned_and_new_lines_both_summarize() {
    let s = Sandbox::new();
    fs::create_dir_all(s.home.path().join("bykit")).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let version = env!("CARGO_PKG_VERSION");
    let line = |page: &str, exit: i32, v: Option<&str>, reason: Option<&str>| {
        let mut record = format!(
            r#"{{"ts":{now},"cmd":"find","cwdHash":"abc","exit":{exit},"outChars":5,"truncatedChars":0,"ms":1,"page":{page}"#
        );
        if let Some(reason) = reason {
            record.push_str(&format!(r#","reason":"{reason}""#));
        }
        if let Some(v) = v {
            record.push_str(&format!(r#","v":"{v}""#));
        }
        record + "}\n"
    };
    let content = [
        line("1", 2, None, Some("io")),
        line("2", 0, None, None),
        line("\"all\"", 0, Some(version), None),
        line("1", 2, Some(version), Some("usage_unknown_flag")),
        line("1", 0, Some(version), None),
    ]
    .concat();
    fs::write(s.log_path(), content).unwrap();

    let text = s.stats(&[]);
    assert_eq!(
        text.trim_end(),
        format!(
            "find: 5 calls, 25 output chars, 0 truncated chars saved, 2 failures \
             (io 1 · usage_unknown_flag 1) [unversioned: 1/2 failed · {version}: 1/3 failed]; \
             pages: 2+ ×1 · all ×1"
        )
    );

    let out = s.cmd().args(["stats", "--json"]).output().unwrap();
    let envelope: Value = serde_json::from_slice(&out.stdout).unwrap();
    let totals: Value = serde_json::from_str(envelope["output"].as_str().unwrap()).unwrap();
    let find = &totals["find"];
    assert_eq!(find["count"], 5);
    assert_eq!(find["versions"]["unversioned"]["count"], 2);
    assert_eq!(find["versions"]["unversioned"]["failures"], 1);
    assert_eq!(find["versions"][version]["count"], 3);
    assert_eq!(find["versions"][version]["failures"], 1);
    assert_eq!(find["pages"]["1"], 3);
    assert_eq!(find["pages"]["2+"], 1);
    assert_eq!(find["pages"]["all"], 1);
    assert_eq!(find["reasons"]["usage_unknown_flag"], 1);
}

#[test]
fn single_version_window_keeps_the_plain_line() {
    let s = Sandbox::new();
    fs::write(s.path().join("a.txt"), "hello\n").unwrap();
    s.cmd().args(["read", "a.txt"]).assert().success();
    let text = s.stats(&[]);
    let line = text.lines().find(|l| l.starts_with("read:")).unwrap();
    assert!(line.ends_with("0 failures"), "{line}");
}

#[test]
fn stats_off_writes_nothing() {
    let s = Sandbox::new();
    fs::write(s.path().join("a.txt"), "hello\n").unwrap();
    s.cmd()
        .env("BYKIT_STATS", "off")
        .args(["read", "a.txt"])
        .assert()
        .success();
    s.cmd()
        .env("BYKIT_STATS", "off")
        .args(["read", "missing.txt"])
        .assert()
        .failure();
    assert!(!s.log_path().exists());
}

#[test]
fn cli_rows_with_a_reason_are_shown_and_legacy_ones_hidden() {
    let s = Sandbox::new();
    fs::create_dir_all(s.home.path().join("bykit")).unwrap();
    // A pre-0.2.6 `cli` line has no reason and stays hidden.
    fs::write(
        s.log_path(),
        "{\"ts\":1,\"cmd\":\"cli\",\"cwdHash\":\"abc\",\"exit\":2,\"outChars\":5,\"truncatedChars\":0,\"ms\":1}\n",
    )
    .unwrap();
    s.cmd().arg("nosuchcommand").assert().code(2);
    s.cmd().args(["--budget", "read"]).assert().code(2);
    let text = s.stats(&[]);
    let line = text.lines().find(|l| l.starts_with("cli:")).unwrap();
    assert!(
        line.starts_with("cli: 2 calls,")
            && line.ends_with("2 failures (usage 1 · usage_bad_value 1)"),
        "{text}"
    );
    let out = s.cmd().args(["stats", "--json"]).output().unwrap();
    let envelope: Value = serde_json::from_slice(&out.stdout).unwrap();
    let totals: Value = serde_json::from_str(envelope["output"].as_str().unwrap()).unwrap();
    assert_eq!(totals["cli"]["count"], 2);
    assert_eq!(totals["cli"]["reasons"]["usage"], 1);
    assert_eq!(totals["cli"]["reasons"]["usage_bad_value"], 1);
}
