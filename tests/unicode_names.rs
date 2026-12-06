//! Globs against file names that are stored in another Unicode form than the typed glob:
//! composed (NFC, `ö` as one character) or decomposed (NFD, `o` and U+0308).
use assert_cmd::cargo::cargo_bin_cmd;
use std::fs;
use tempfile::{tempdir, TempDir};

// "görüş" and "çalışma" are stored decomposed, "ölçü" and "üç" composed.
const DIR_NFC: &str = "g\u{f6}r\u{fc}\u{15f}";
const DIR_NFD: &str = "go\u{308}ru\u{308}s\u{327}";
const FILE_NFC: &str = "\u{e7}al\u{131}\u{15f}ma";
const FILE_NFD: &str = "c\u{327}al\u{131}s\u{327}ma";
const OTHER_NFC: &str = "\u{f6}l\u{e7}\u{fc}";
const OTHER_NFD: &str = "o\u{308}lc\u{327}u\u{308}";
const THREE_NFC: &str = "\u{fc}\u{e7}";
const THREE_NFD: &str = "u\u{308}c\u{327}";

struct Sandbox {
    root: TempDir,
    home: TempDir,
}

impl Sandbox {
    /// A decomposed and a composed directory with one file each, and a plain one.
    fn new() -> Self {
        let s = Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
        };
        s.write(&decomposed(), "needle one\n");
        s.write(&composed(), "needle two\n");
        s.write("plain/a.txt", "needle three\n");
        // The file system keeps both forms as they were written.
        let stored = |dir: &str| -> Vec<String> {
            fs::read_dir(s.root.path().join(dir))
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect()
        };
        assert!(stored(".").contains(&DIR_NFD.to_owned()));
        assert!(stored(".").contains(&OTHER_NFC.to_owned()));
        assert_eq!(stored(DIR_NFD), [format!("{FILE_NFD}.txt")]);
        s
    }
    fn write(&self, path: &str, text: &str) {
        let full = self.root.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }
    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.path().join(path)).unwrap()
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
    /// The files that `find needle --files` lists with these arguments.
    fn files(&self, args: &[&str]) -> Vec<String> {
        let (code, text) = self.run(&[&["find", "needle", "--files"], args].concat());
        match code {
            0 => text.lines().map(str::to_owned).collect(),
            _ => {
                assert_eq!((code, text.as_str()), (1, "no matches\n"));
                Vec::new()
            }
        }
    }
}

/// The path of the file that is stored decomposed, and of the one that is stored composed.
fn decomposed() -> String {
    format!("{DIR_NFD}/{FILE_NFD}.txt")
}
fn composed() -> String {
    format!("{OTHER_NFC}/{THREE_NFC}.txt")
}

#[test]
fn find_glob_matches_a_name_in_the_other_unicode_form() {
    let s = Sandbox::new();
    // Typed composed, stored decomposed. Paths are printed as they are stored.
    for glob in [
        format!("{DIR_NFC}/**"),
        format!("*{FILE_NFC}*"),
        format!("{DIR_NFC}/{FILE_NFC}.txt"),
        format!("**/{FILE_NFC}.{{txt,md}}"),
    ] {
        assert_eq!(s.files(&["--glob", &glob]), [decomposed()], "{glob}");
    }
    // Typed decomposed, stored composed.
    for glob in [
        format!("{OTHER_NFD}/**"),
        format!("{THREE_NFD}.*"),
        format!("{OTHER_NFD}/{THREE_NFD}.txt"),
    ] {
        assert_eq!(s.files(&["--glob", &glob]), [composed()], "{glob}");
    }
    // The same form still matches, and a glob for other letters does not.
    assert_eq!(
        s.files(&["--glob", &format!("{DIR_NFD}/**")]),
        [decomposed()]
    );
    assert_eq!(
        s.files(&["--glob", &format!("{OTHER_NFC}/**")]),
        [composed()]
    );
    assert_eq!(s.files(&["--glob", "gor*/**"]), [""; 0]);
    let (code, text) = s.run(&["find", "needle", "--glob", &format!("*{FILE_NFC}*")]);
    assert_eq!(
        (code, text),
        (0, format!("{}\n1: needle one\n", decomposed()))
    );
}

#[test]
fn excluding_globs_and_glob_paths_match_the_other_unicode_form() {
    let s = Sandbox::new();
    let all = s.files(&[]);
    assert_eq!(all.len(), 3, "{all:?}");
    assert_eq!(
        s.files(&["--glob", &format!("!{DIR_NFC}/**")]),
        ["plain/a.txt".to_owned(), composed()]
    );
    assert_eq!(
        s.files(&[
            "--glob",
            &format!("!*{FILE_NFC}*"),
            "--glob",
            &format!("!{THREE_NFD}.txt")
        ]),
        ["plain/a.txt"]
    );
    // A path argument that is a glob.
    assert_eq!(s.files(&[&format!("{DIR_NFC}/*.txt")]), [decomposed()]);
    assert_eq!(s.files(&[&format!("{OTHER_NFD}/*.txt")]), [composed()]);
}

#[test]
fn replace_glob_paths_and_refs_globs_match_the_other_unicode_form() {
    let s = Sandbox::new();
    let (code, text) = s.run(&[
        "replace",
        "needle",
        "thread",
        &format!("{DIR_NFC}/*.txt"),
        &format!("**/{THREE_NFD}.*"),
        "--apply",
    ]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.starts_with("2 matches in 2 files (applied)\n"),
        "{text}"
    );
    assert_eq!(s.read(&decomposed()), "thread one\n");
    assert_eq!(s.read(&composed()), "thread two\n");
    assert_eq!(s.read("plain/a.txt"), "needle three\n");

    s.write(
        &format!("{DIR_NFD}/lib.rs"),
        "fn knot() {}\nfn tie() { knot(); }\n",
    );
    s.write("plain/lib.rs", "fn other() { knot(); }\n");
    let (code, text) = s.run(&["refs", "knot", "--glob", &format!("{DIR_NFC}/*.rs")]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains(&format!("{DIR_NFD}/lib.rs")), "{text}");
    assert!(!text.contains("plain/lib.rs"), "{text}");
}
