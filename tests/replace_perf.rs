// replace scans files in parallel; these pin the output to what a serial, sorted scan produced.
use assert_cmd::{cargo::cargo_bin_cmd, Command};
use std::{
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
    fn write(&self, path: &str, value: impl AsRef<[u8]>) {
        let path = self.root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, value).unwrap();
    }
    fn read(&self, path: &str) -> Vec<u8> {
        fs::read(self.root.path().join(path)).unwrap()
    }
    fn cmd(&self) -> Command {
        let mut cmd = cargo_bin_cmd!("bykit");
        cmd.current_dir(self.root.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path());
        cmd
    }
    fn stdout(&self, args: &[&str]) -> String {
        let output = self
            .cmd()
            .args(args)
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let output = String::from_utf8(output).unwrap();
        // --all leads with a "~N chars" size line; the report itself follows it.
        match output.split_once('\n') {
            Some((first, rest)) if first.starts_with('~') => rest.to_owned(),
            _ => output,
        }
    }
}

#[test]
fn many_files_report_in_sorted_path_order_with_previews() {
    let t = Tree::new();
    let mut expected = Vec::new();
    for dir in 0..12 {
        for file in 0..25 {
            let path = format!("src/m{dir}/sub/f{file}.tsx");
            if (dir * 25 + file) % 3 == 0 {
                t.write(&path, "a\nconst t = useTr();\nb useTr useTr\n");
                expected.push(PathBuf::from(&path));
            } else {
                t.write(&path, "nothing here\n");
            }
        }
    }
    // Path order compares components, so m10 sorts before m2 and f10 before f2.
    expected.sort();
    let mut lines = vec![format!(
        "{} matches in {} files (dry run)",
        expected.len() * 3,
        expected.len()
    )];
    for path in &expected {
        lines.push(format!("{} (3 matches)", path.display()).replace('\\', "/"));
        lines.push("  2: const t = useTr();".into());
        lines.push("  3: b useTr useTr".into());
        lines.push("  3: b useTr useTr".into());
    }
    assert_eq!(
        t.stdout(&["replace", "useTr", "useT", "src", "--all"]),
        lines.join("\n") + "\n"
    );
    let mut applied = vec![format!(
        "{} matches in {} files (applied)",
        expected.len() * 3,
        expected.len()
    )];
    for path in &expected {
        applied.push(format!("{}: 3 (lines 2 and 3)", path.display()).replace('\\', "/"));
    }
    assert_eq!(
        t.stdout(&["replace", "useTr", "useT", "src", "--apply", "--all"]),
        applied.join("\n") + "\n"
    );
    for path in &expected {
        assert_eq!(
            t.read(path.to_str().unwrap()),
            b"a\nconst t = useT();\nb useT useT\n"
        );
    }
}

#[test]
fn overlapping_roots_and_a_file_root_name_each_file_once() {
    let t = Tree::new();
    t.write("top.txt", "x\n");
    t.write("a/one.txt", "x\n");
    t.write("a/b/two.txt", "x x\n");
    let output = t.stdout(&[
        "replace",
        "x",
        "y",
        "a",
        "a/b",
        "./a/b",
        "a/b/two.txt",
        ".",
        "--all",
    ]);
    assert!(
        output.starts_with("4 matches in 3 files (dry run)\na/b/two.txt (2 matches)\n"),
        "{output}"
    );
    assert!(output.contains("\na/one.txt (1 match)\n"), "{output}");
    assert!(output.contains("\ntop.txt (1 match)\n"), "{output}");
}

#[test]
fn binary_and_non_utf8_files_are_skipped_and_encodings_survive() {
    let t = Tree::new();
    t.write("bin.dat", b"x\0x\n");
    t.write("latin1.txt", b"x \xe9\n");
    t.write("bom_crlf.txt", b"\xef\xbb\xbfx\r\nkeep\r\nx\r\n");
    let utf16: Vec<u8> = [0xff, 0xfe]
        .into_iter()
        .chain("x\r\nz\r\n".encode_utf16().flat_map(|u| u.to_le_bytes()))
        .collect();
    t.write("wide.txt", &utf16);
    // `$` only matches before a bare \n, so this matches only because CRLF is normalized first.
    let output = t.stdout(&["replace", "--regex", "x$", "y", ".", "--all"]);
    assert!(
        output.starts_with(
            "3 matches in 2 files (dry run)\n\
             not changed: 1 matching file is binary or not UTF-8: bin.dat (NUL byte)\n\
             bom_crlf.txt (2 matches)\n"
        ),
        "{output}"
    );
    assert!(output.contains("\nwide.txt (1 match)\n"), "{output}");
    t.cmd()
        .args(["replace", "--regex", "x$", "y", ".", "--apply"])
        .assert()
        .success();
    assert_eq!(t.read("bin.dat"), b"x\0x\n");
    assert_eq!(t.read("latin1.txt"), b"x \xe9\n");
    assert_eq!(t.read("bom_crlf.txt"), b"\xef\xbb\xbfy\r\nkeep\r\ny\r\n");
    let expected: Vec<u8> = [0xff, 0xfe]
        .into_iter()
        .chain("y\r\nz\r\n".encode_utf16().flat_map(|u| u.to_le_bytes()))
        .collect();
    assert_eq!(t.read("wide.txt"), expected);
}

#[test]
fn max_and_bad_utf16_stop_before_any_write() {
    let t = Tree::new();
    for i in 0..40 {
        t.write(&format!("d/f{i}.txt"), "x\n");
    }
    t.cmd()
        .args(["replace", "x", "y", "d", "--apply", "--max", "39"])
        .assert()
        .code(2);
    // An odd-length UTF-16 file late in path order fails the whole run, so nothing is written.
    t.write("d/zz.txt", [0xff, 0xfe, b'x']);
    t.cmd()
        .args(["replace", "x", "y", "d", "--apply"])
        .assert()
        .failure();
    for i in 0..40 {
        assert_eq!(t.read(&format!("d/f{i}.txt")), b"x\n");
    }
    assert!(Path::new(t.root.path()).join("d/zz.txt").exists());
}
