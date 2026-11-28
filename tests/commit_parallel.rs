// commit stages files in parallel; these pin its all-or-nothing contract across many files.
use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::json;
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
    fn write(&self, path: &str, value: impl AsRef<[u8]>) {
        let path = self.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, value).unwrap();
    }
    fn read(&self, path: &str) -> Vec<u8> {
        fs::read(self.path().join(path)).unwrap()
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
    /// Every file under the root, relative and sorted, so leftover temporaries show up.
    fn listing(&self) -> Vec<String> {
        fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, root, out);
                } else {
                    let name = path.strip_prefix(root).unwrap().to_string_lossy();
                    out.push(name.replace('\\', "/"));
                }
            }
        }
        let mut out = Vec::new();
        walk(self.path(), self.path(), &mut out);
        out.sort();
        out
    }
}

/// Writes 60 files across 6 directories in LF, CRLF, BOM+CRLF and UTF-16 LE.
fn mixed_tree(t: &Tree) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    for i in 0..60 {
        let name = format!("d{}/f{i:02}.txt", i % 6);
        let bytes = match i % 4 {
            0 => b"x one\nx two\n".to_vec(),
            1 => b"x one\r\nx two\r\n".to_vec(),
            2 => b"\xef\xbb\xbfx one\r\nx two\r\n".to_vec(),
            _ => {
                let mut b = vec![0xff, 0xfe];
                for unit in "x one\r\nx two\r\n".encode_utf16() {
                    b.extend_from_slice(&unit.to_le_bytes());
                }
                b
            }
        };
        t.write(&name, &bytes);
        files.push((name, bytes));
    }
    files
}

#[test]
fn many_files_apply_keeps_every_encoding_and_leaves_no_temporaries() {
    let t = Tree::new();
    let files = mixed_tree(&t);
    let before = t.listing();
    t.cmd()
        .args(["replace", "x", "y", ".", "--apply"])
        .assert()
        .success();
    assert_eq!(t.listing(), before);
    for (name, bytes) in files {
        let expected: Vec<u8> = if bytes.starts_with(&[0xff, 0xfe]) {
            let mut b = vec![0xff, 0xfe];
            for unit in "y one\r\ny two\r\n".encode_utf16() {
                b.extend_from_slice(&unit.to_le_bytes());
            }
            b
        } else {
            bytes
                .iter()
                .map(|&c| if c == b'x' { b'y' } else { c })
                .collect()
        };
        assert_eq!(t.read(&name), expected, "{name}");
    }
}

#[test]
fn edit_and_set_each_across_many_files_write_once() {
    let t = Tree::new();
    let mut edits = Vec::new();
    let mut plan = serde_json::Map::new();
    for i in 0..24 {
        t.write(&format!("src/f{i}.txt"), "keep\nold\n");
        edits.push(json!({"path": format!("src/f{i}.txt"), "old": "old", "new": "new"}));
        t.write(&format!("locales/l{i}.json"), "{\r\n  \"a\": 1\r\n}\r\n");
        plan.insert(format!("l{i}.json"), json!({"b": i}));
    }
    let before = t.listing();
    t.cmd()
        .arg("edit")
        .write_stdin(json!({ "edits": edits }).to_string())
        .assert()
        .success();
    t.cmd()
        .args(["json", "locales", "--set-each"])
        .arg(serde_json::Value::Object(plan).to_string())
        .assert()
        .success()
        .stdout("updated 24 files: 24 added\n");
    assert_eq!(t.listing(), before);
    for i in 0..24 {
        assert_eq!(t.read(&format!("src/f{i}.txt")), b"keep\nnew\n");
        let json = String::from_utf8(t.read(&format!("locales/l{i}.json"))).unwrap();
        assert!(json.contains(&format!("\"b\": {i}\r\n")), "{json}");
        assert!(!json.replace("\r\n", "").contains('\n'), "{json}");
    }
}

#[cfg(windows)]
#[test]
fn a_late_rename_failure_restores_every_earlier_file() {
    let t = Tree::new();
    let files = mixed_tree(&t);
    // the last file in path order cannot be replaced, so 59 renames roll back
    let (last, _) = files.iter().max_by_key(|(name, _)| name.clone()).unwrap();
    let locked = t.path().join(last);
    let original = fs::metadata(&locked).unwrap().permissions();
    let mut readonly = original.clone();
    readonly.set_readonly(true);
    fs::set_permissions(&locked, readonly).unwrap();
    let before = t.listing();
    t.cmd()
        .args(["replace", "x", "y", ".", "--apply"])
        .assert()
        .code(1);
    fs::set_permissions(&locked, original).unwrap();
    assert_eq!(t.listing(), before, "temporaries must be removed");
    for (name, bytes) in files {
        assert_eq!(t.read(&name), bytes, "{name} must be restored");
    }
}

#[cfg(unix)]
#[test]
fn a_staging_failure_writes_nothing_and_removes_staged_files() {
    use std::os::unix::fs::PermissionsExt;
    let t = Tree::new();
    let files = mixed_tree(&t);
    // a directory that refuses new entries makes staging fail for its files only
    let blocked = t.path().join("d3");
    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o555)).unwrap();
    if tempfile::NamedTempFile::new_in(&blocked).is_ok() {
        // running as root ignores the mode; nothing to test
        fs::set_permissions(&blocked, fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }
    let before = t.listing();
    let result = t
        .cmd()
        .args(["replace", "x", "y", ".", "--apply"])
        .assert()
        .failure();
    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o755)).unwrap();
    drop(result);
    assert_eq!(t.listing(), before, "staged temporaries must be removed");
    for (name, bytes) in files {
        assert_eq!(t.read(&name), bytes, "{name} must be untouched");
    }
}
