//! Writes keep every `\r` outside a CRLF, and new files get the usual permissions on Unix.
//! Unit tests in `src/files.rs` cover directories that are replaced meanwhile.
use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::json;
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
        fs::write(self.root.path().join(path), text).unwrap();
    }
    fn read(&self, path: &str) -> Vec<u8> {
        fs::read(self.root.path().join(path)).unwrap()
    }
    fn assert_text(&self, path: &str, expected: &str, context: &str) {
        let text = String::from_utf8(self.read(path)).unwrap();
        assert_eq!(text, expected, "{context}");
    }
    /// Sets the directories of `command`, which starts bykit.
    fn inside(&self, mut command: Command) -> Command {
        command
            .current_dir(self.root.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .env_remove("BYKIT_SCAN_DEADLINE_MS");
        command
    }
    fn cmd(&self) -> Command {
        self.inside(cargo_bin_cmd!("bykit"))
    }
    fn edit(&self, change: serde_json::Value) {
        let plan = json!({ "edits": [change] }).to_string();
        self.cmd().arg("edit").write_stdin(plan).assert().success();
    }
}

#[test]
fn edits_of_a_file_with_one_ending_keep_other_returns() {
    let s = Sandbox::new();
    for (change, expected) in [
        (
            json!({"path": "a.txt", "old": "b", "new": "x\ny"}),
            "\u{feff}a\r\r\nx\r\ny\r\nc\rd\r\n",
        ),
        (
            json!({"path": "a.txt", "old": "b\r\nc", "new": "x\r\ny"}),
            "\u{feff}a\r\r\nx\r\ny\rd\r\n",
        ),
        (
            json!({"path": "a.txt", "lines": "2:2", "new": "x"}),
            "\u{feff}a\r\r\nx\r\nc\rd\r\n",
        ),
        (
            json!({"path": "a.txt", "append": "e\n"}),
            "\u{feff}a\r\r\nb\r\nc\rd\r\ne\r\n",
        ),
        (
            json!({"path": "a.txt", "create": "a\nnew\n", "overwrite": true}),
            "\u{feff}a\r\r\nnew\r\n",
        ),
    ] {
        s.write("a.txt", "\u{feff}a\r\r\nb\r\nc\rd\r\n");
        let context = change.to_string();
        s.edit(change);
        s.assert_text("a.txt", expected, &context);
    }
}

#[test]
fn a_utf16_file_keeps_other_returns() {
    let s = Sandbox::new();
    for units in [u16::to_le_bytes, u16::to_be_bytes] {
        let encode = |text: &str| -> Vec<u8> { text.encode_utf16().flat_map(units).collect() };
        s.write("wide.txt", encode("\u{feff}a\r\r\nold\r\nc\rd\r\n"));
        s.edit(json!({"path": "wide.txt", "old": "old", "new": "new"}));
        assert_eq!(s.read("wide.txt"), encode("\u{feff}a\r\r\nnew\r\nc\rd\r\n"));
    }
}

#[test]
fn replace_keeps_other_returns_and_can_remove_them() {
    let s = Sandbox::new();
    for raw in ["a x\r\r\nb x\rc\r\nd\r\r\n", "x\rx\nx\n"] {
        s.write("a.txt", raw);
        let args = ["replace", "x", "y", "a.txt", "--apply"];
        s.cmd().args(args).assert().success();
        s.assert_text("a.txt", &raw.replace('x', "y"), raw);
    }
    s.write("a.txt", "a\r\r\nb\r\n");
    let args = ["replace", r"\r+\n", "\n", "a.txt", "--regex", "--apply"];
    s.cmd().args(args).assert().success();
    s.assert_text("a.txt", "a\r\nb\r\n", "removed");
}

#[test]
fn json_keeps_the_returns_of_lines_that_stay() {
    let s = Sandbox::new();
    s.write(
        "a.json",
        "{\r\r\n  \"a\": 1,\r\n  \"b\": 2,\r\r\n  \"c\": 3\r\n}\r\r\n",
    );
    let args = ["json", "a.json", "--set", "a=9"];
    s.cmd().args(args).assert().success();
    s.assert_text(
        "a.json",
        "{\r\r\n  \"a\": 9,\r\n  \"b\": 2,\r\r\n  \"c\": 3\r\n}\r\r\n",
        "json",
    );
}

#[cfg(unix)]
#[test]
fn new_files_follow_the_umask_and_others_keep_their_mode() {
    use std::os::unix::fs::PermissionsExt;
    for (umask, expected) in [("022", 0o644), ("027", 0o640), ("077", 0o600)] {
        let s = Sandbox::new();
        let full = |path: &str| s.root.path().join(path);
        let mode = |path: &str| fs::metadata(full(path)).unwrap().permissions().mode() & 0o777;
        let run = |args: &[&str], input: &str| {
            let mut command = Command::new("sh");
            let script = format!("umask {umask} && exec \"$0\" \"$@\"");
            command
                .args(["-c", script.as_str()])
                .arg(assert_cmd::cargo::cargo_bin!("bykit"))
                .args(args)
                .write_stdin(input.to_owned());
            s.inside(command).assert().success();
        };
        fs::create_dir(full(".git")).unwrap();
        for (path, old) in [("CLAUDE.md", 0o600), ("old.sh", 0o755)] {
            s.write(path, "old\n");
            fs::set_permissions(full(path), fs::Permissions::from_mode(old)).unwrap();
        }
        run(&["init"], "");
        assert_eq!(mode("bykit.json"), expected, "{umask}");
        assert_eq!(mode("CLAUDE.md"), 0o600, "{umask}");
        let plan = json!({"edits": [
            {"path": "new.txt", "create": "new\n"},
            {"path": "a/b/new.txt", "create": "new\n"},
            {"path": "old.sh", "old": "old", "new": "new"},
        ]});
        run(&["edit"], &plan.to_string());
        assert_eq!(mode("new.txt"), expected, "{umask}");
        assert_eq!(mode("a/b/new.txt"), expected, "{umask}");
        assert_eq!(mode("old.sh"), 0o755, "{umask}");
    }
}
