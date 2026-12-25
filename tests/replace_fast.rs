// replace --apply in many files: on Windows the new texts of a batch are handed to the drive
// one by one and flushed once per volume, through a new empty file. Whatever the platform, every
// file gets its text and no staged, backup or flush file is left behind.
use assert_cmd::{cargo::cargo_bin_cmd, Command};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};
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

    fn write(&self, name: &str, text: &str) {
        let path = self.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path().join(name)).unwrap()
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

    /// Every file under the root, relative to it with `/`.
    fn files(&self) -> BTreeSet<String> {
        fn walk(folder: &Path, root: &Path, found: &mut BTreeSet<String>) {
            for entry in fs::read_dir(folder).unwrap() {
                let path: PathBuf = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, root, found);
                } else {
                    let name = path.strip_prefix(root).unwrap().to_string_lossy();
                    found.insert(name.replace('\\', "/"));
                }
            }
        }
        let mut found = BTreeSet::new();
        walk(self.path(), self.path(), &mut found);
        found
    }
}

/// `count` files in eight folders, each with `useTranslation` twice, and as many without it.
fn tree(count: usize) -> (Tree, Vec<String>, Vec<String>) {
    let t = Tree::new();
    let mut changed = Vec::new();
    let mut kept = Vec::new();
    for n in 0..count {
        let name = format!("src/d{}/c{n}.tsx", n % 8);
        t.write(
            &name,
            &format!("import {{ useTranslation }} from 'i18n';\nconst t{n} = useTranslation();\n"),
        );
        changed.push(name);
        let name = format!("src/d{}/k{n}.tsx", n % 8);
        t.write(&name, &format!("export const k{n} = {n};\n"));
        kept.push(name);
    }
    (t, changed, kept)
}

fn applied(t: &Tree, matches: usize) {
    t.cmd()
        .args(["replace", "useTranslation", "useT", "--apply", "--max"])
        .arg(matches.to_string())
        .assert()
        .success();
}

#[test]
fn a_batch_writes_every_file_and_leaves_no_temporary_file() {
    let (t, changed, kept) = tree(60);
    let before = t.files();
    applied(&t, 120);
    for (n, name) in changed.iter().enumerate() {
        assert_eq!(
            t.read(name),
            format!("import {{ useT }} from 'i18n';\nconst t{n} = useT();\n"),
            "{name}"
        );
    }
    for (n, name) in kept.iter().enumerate() {
        assert_eq!(
            t.read(name),
            format!("export const k{n} = {n};\n"),
            "{name}"
        );
    }
    // The staged texts, the old texts and the file flushed for each volume are all gone.
    assert_eq!(t.files(), before);
}

#[test]
fn one_and_two_files_are_written_and_leave_nothing_behind() {
    for count in [1, 2] {
        let (t, changed, _) = tree(count);
        let before = t.files();
        applied(&t, 2 * count);
        for name in &changed {
            assert!(!t.read(name).contains("useTranslation"), "{count}: {name}");
            assert_eq!(t.read(name).matches("useT").count(), 2, "{count}: {name}");
        }
        assert_eq!(t.files(), before, "{count} files");
    }
}

#[test]
fn a_second_run_finds_nothing_left_to_replace() {
    let (t, _, _) = tree(24);
    applied(&t, 48);
    let output = t
        .cmd()
        .args(["replace", "useTranslation", "useT", "--apply"])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&output.get_output().stdout).into_owned();
    assert!(stdout.starts_with("0 matches"), "{stdout}");
}

#[test]
fn crlf_and_bom_survive_a_batch() {
    let (t, changed, _) = tree(10);
    t.write(
        "src/crlf.tsx",
        "\u{feff}const a = useTranslation();\r\nconst b = useTranslation();\r\n",
    );
    applied(&t, 22);
    assert_eq!(
        fs::read(t.path().join("src/crlf.tsx")).unwrap(),
        "\u{feff}const a = useT();\r\nconst b = useT();\r\n".as_bytes()
    );
    assert!(!t.read(&changed[0]).contains("useTranslation"));
}

/// Windows refuses to replace a read-only file. The files replaced before it get their old
/// text back, and no staged file, old text or flush marker stays.
#[cfg(windows)]
#[test]
#[allow(clippy::permissions_set_readonly_false)]
fn a_failed_batch_rolls_back_and_leaves_no_temporary_file() {
    let (t, changed, kept) = tree(20);
    let before = t.files();
    let originals: Vec<String> = changed.iter().map(|name| t.read(name)).collect();
    // In path order, src/d1/c1.tsx comes after the files of src/d0.
    let locked = t.path().join("src/d1/c1.tsx");
    let set_readonly = |readonly: bool| {
        let mut permissions = fs::metadata(&locked).unwrap().permissions();
        permissions.set_readonly(readonly);
        fs::set_permissions(&locked, permissions).unwrap();
    };
    set_readonly(true);
    let output = t
        .cmd()
        .args([
            "replace",
            "useTranslation",
            "useT",
            "--apply",
            "--max",
            "40",
        ])
        .assert()
        .failure();
    set_readonly(false);
    let stderr = String::from_utf8_lossy(&output.get_output().stderr).into_owned();
    assert!(stderr.contains("c1.tsx"), "{stderr}");
    for (name, original) in changed.iter().zip(&originals) {
        assert_eq!(&t.read(name), original, "{name}");
    }
    for (n, name) in kept.iter().enumerate() {
        assert_eq!(
            t.read(name),
            format!("export const k{n} = {n};\n"),
            "{name}"
        );
    }
    assert_eq!(t.files(), before);
}

#[cfg(windows)]
#[test]
fn hidden_files_stay_hidden_in_a_batch() {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN: u32 = 0x2;
    let (t, changed, _) = tree(12);
    let hidden = t.path().join(&changed[3]);
    let status = std::process::Command::new("attrib")
        .arg("+h")
        .arg(&hidden)
        .status()
        .unwrap();
    assert!(status.success());
    applied(&t, 24);
    assert!(!t.read(&changed[3]).contains("useTranslation"));
    let attributes = fs::metadata(&hidden).unwrap().file_attributes();
    assert_ne!(attributes & HIDDEN, 0, "{attributes:#x}");
}

#[test]
fn files_with_a_match_that_cannot_be_edited_are_named() {
    let t = Tree::new();
    t.write("a.txt", "foo\n");
    fs::write(t.path().join("nul.dat"), b"foo\n\0rest\n").unwrap();
    fs::write(t.path().join("latin.txt"), b"foo caf\xe9\n").unwrap();
    // Skipped kinds without a match are not mentioned.
    fs::write(t.path().join("other.bin"), b"bar\0\xff").unwrap();
    let why = "not changed: 2 matching files are binary or not UTF-8: \
               latin.txt (not UTF-8), nul.dat (NUL byte)";
    for extra in [None, Some("--regex"), Some("--apply")] {
        let output = t
            .cmd()
            .args(["replace", "foo", "X", "."])
            .args(extra)
            .assert()
            .success();
        let text = String::from_utf8_lossy(&output.get_output().stdout).into_owned();
        assert!(text.starts_with("1 match in 1 file ("), "{extra:?}: {text}");
        assert!(text.contains(why), "{extra:?}: {text}");
        assert!(!text.contains("other.bin"), "{text}");
    }
    assert_eq!(t.read("a.txt"), "X\n");
    assert_eq!(
        fs::read(t.path().join("nul.dat")).unwrap(),
        b"foo\n\0rest\n"
    );
    // With no file that can be changed, and in JSON.
    let output = t
        .cmd()
        .args(["replace", "foo", "X", ".", "--apply", "--quiet", "--json"])
        .assert()
        .success();
    let reply: serde_json::Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
    assert!(reply["output"].as_str().unwrap().contains(why), "{reply}");
    assert_eq!(reply["notChanged"][1]["path"], "nul.dat", "{reply}");
    assert_eq!(reply["notChangedFiles"], 2, "{reply}");
    // The start of the text comes after the byte order mark.
    fs::write(t.path().join("mark.txt"), b"\xef\xbb\xbffoo \xe9").unwrap();
    let args = ["replace", "--regex", "^foo \\S$", "x", "mark.txt"];
    let output = t.cmd().args(args).output().unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(text.contains("mark.txt (not UTF-8)"), "{text}");
}
