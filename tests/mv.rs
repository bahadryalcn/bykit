//! `bykit mv`. What happens when DST appears during the move, and the copy used across
//! drives, are unit tests in `src/mv.rs`.
use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};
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
    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }
    fn write(&self, name: &str, text: impl AsRef<[u8]>) {
        let path = self.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap()
    }
    fn cmd(&self, cwd: &Path, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_bykit"));
        cmd.current_dir(cwd)
            .env("BYKIT_STATS", "off")
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .env_remove("BYKIT_SCAN_DEADLINE_MS")
            .stdin(Stdio::null())
            .args(args);
        cmd
    }
    fn mv(&self, args: &[&str]) -> Output {
        let args = [&["mv"], args].concat();
        self.cmd(self.root.path(), &args).output().unwrap()
    }
    /// Runs `mv`, which must work, and returns its output.
    fn ok(&self, args: &[&str]) -> String {
        let output = self.mv(args);
        assert!(output.status.success(), "{args:?}: {}", text(&output));
        assert!(output.stderr.is_empty(), "{args:?}: {}", text(&output));
        String::from_utf8(output.stdout).unwrap().trim_end().into()
    }
    /// Runs `mv` in `cwd`, which must fail and change nothing.
    fn refuse_in(&self, cwd: &Path, args: &[&str], code: i32, reason: &str, message: &str) {
        let before = self.tree();
        let args = [&["mv"], args].concat();
        let output = self
            .cmd(cwd, &args)
            .env("BYKIT_STATS", "on")
            .output()
            .unwrap();
        let out = text(&output);
        assert_eq!(output.status.code(), Some(code), "{args:?}: {out}");
        assert!(out.starts_with("error: "), "{args:?}: {out}");
        assert!(out.contains(message), "{args:?}: {out}");
        self.check_tree(&before, &format!("{args:?}: {out}"));
        let log = fs::read_to_string(self.home.path().join("bykit/stats.jsonl")).unwrap();
        let last: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
        assert_eq!(last["reason"], reason, "{args:?}: {out}");
    }
    fn refuse(&self, args: &[&str], code: i32, reason: &str, message: &str) {
        self.refuse_in(self.root.path(), args, code, reason, message);
    }
    /// Every entry below the root, with the content of files and the target of links.
    fn scan(&self) -> io::Result<Vec<String>> {
        fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) -> io::Result<()> {
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
                let kind = entry.file_type()?;
                if kind.is_symlink() {
                    let target = fs::read_link(entry.path())?;
                    out.push(format!("{name} -> {}", target.display()));
                } else if kind.is_dir() {
                    out.push(format!("{name}/"));
                    walk(&entry.path(), &format!("{name}/"), out)?;
                } else {
                    let text = fs::read(entry.path())?;
                    out.push(format!("{name}: {}", String::from_utf8_lossy(&text)));
                }
            }
            Ok(())
        }
        let mut out = Vec::new();
        walk(self.root.path(), "", &mut out)?;
        out.sort();
        Ok(out)
    }
    /// Scans again for up to 2 s while a scan fails or `accept` refuses its names, and
    /// returns the last scan. Antivirus software may add its own file for a moment after a
    /// rename. Only names decide, so wrong content is never retried.
    fn scan_until(&self, mut accept: impl FnMut(Vec<String>) -> bool) -> Vec<String> {
        let start = Instant::now();
        loop {
            let late = start.elapsed() >= Duration::from_secs(2);
            match self.scan() {
                Ok(tree) if accept(names(&tree)) || late => return tree,
                Err(e) if late => panic!("{e}"),
                _ => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    }
    /// The tree to compare a later one with: two scans in a row found the same names.
    fn tree(&self) -> Vec<String> {
        let mut last = None;
        self.scan_until(|names| last.replace(names.clone()) == Some(names))
    }
    /// The names may take up to 2 s to match; the content must then match at once.
    #[track_caller]
    fn check_tree<T: AsRef<str>>(&self, expected: &[T], context: &str) {
        let expected: Vec<&str> = expected.iter().map(T::as_ref).collect();
        let tree = self.scan_until(|found| found == names(&expected));
        assert_eq!(tree, expected, "{context}");
    }
}

/// The paths alone, from lines of `Sandbox::scan`.
fn names<T: AsRef<str>>(tree: &[T]) -> Vec<String> {
    tree.iter()
        .map(|line| {
            let line = line.as_ref();
            let end = line.find(": ").or_else(|| line.find(" -> "));
            line[..end.unwrap_or(line.len())].to_owned()
        })
        .collect()
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// Creates a link, or prints a note and returns false where the system does not allow it.
fn link(target: &str, link: &Path, directory: bool) -> bool {
    #[cfg(unix)]
    let result = {
        let _ = directory;
        std::os::unix::fs::symlink(target, link)
    };
    #[cfg(windows)]
    let result = if directory {
        std::os::windows::fs::symlink_dir(target, link)
    } else {
        std::os::windows::fs::symlink_file(target, link)
    };
    if let Err(e) = &result {
        eprintln!("note: cannot create symbolic links here, part of the test is skipped: {e}");
    }
    result.is_ok()
}

/// Whether the temp folder finds a file by a name in another letter case.
fn ignores_case() -> bool {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("probe"), "").unwrap();
    dir.path().join("PROBE").exists()
}

#[test]
fn moves_files_and_directories() {
    let s = Sandbox::new();
    s.write("a.txt", "one");
    s.write("dir/sub/x.txt", "two");
    assert_eq!(s.ok(&["a.txt", "b.txt"]), "moved a.txt -> b.txt");
    assert_eq!(s.ok(&["dir", "other"]), "moved dir -> other");
    assert_eq!(s.ok(&["other/sub", "sub"]), "moved other/sub -> sub");
    s.check_tree(&["b.txt: one", "other/", "sub/", "sub/x.txt: two"], "");
    // Missing folders are created; a trailing slash is fine for a directory.
    assert_eq!(
        s.ok(&["./b.txt", "new/deep/c.txt"]),
        "moved ./b.txt -> new/deep/c.txt"
    );
    assert_eq!(s.ok(&["sub/", "new/sub/"]), "moved sub -> new/sub");
    assert_eq!(
        s.ok(&["new/../new/deep/c.txt", "none/../d.txt"]),
        "moved new/../new/deep/c.txt -> none/../d.txt"
    );
    s.check_tree(
        &[
            "d.txt: one",
            "new/",
            "new/deep/",
            "new/sub/",
            "new/sub/x.txt: two",
            "other/",
        ],
        "",
    );
    let from = s.path("d.txt");
    let to = s.path("abs/d.txt");
    let out = s.ok(&[from.to_str().unwrap(), to.to_str().unwrap()]);
    assert!(
        out.starts_with("moved ") && out.ends_with("abs/d.txt"),
        "{out}"
    );
    assert_eq!(s.read("abs/d.txt"), "one");
    if cfg!(windows) {
        assert_eq!(
            s.ok(&["abs\\d.txt", "abs\\e.txt"]),
            "moved abs/d.txt -> abs/e.txt"
        );
    }
}

#[test]
fn never_overwrites() {
    let s = Sandbox::new();
    s.write("a.txt", "one");
    s.write("b.txt", "two");
    s.write("dir/x.txt", "three");
    fs::create_dir(s.path("empty")).unwrap();
    let exists = "already exists; mv never overwrites";
    for args in [
        ["a.txt", "b.txt"],
        ["a.txt", "./dir/../b.txt"],
        ["dir", "a.txt"],
    ] {
        s.refuse(&args, 1, "refused", exists);
    }
    let hint = "or moves into a directory; give the full path, such as ";
    s.refuse(&["a.txt", "dir"], 1, "refused", &format!("{hint}dir/a.txt"));
    s.refuse(
        &["a.txt", "empty/"],
        1,
        "refused",
        &format!("{hint}empty/a.txt"),
    );
    s.refuse(&["dir", "empty"], 1, "refused", &format!("{hint}empty/dir"));
    s.refuse(&["a.txt", "."], 1, "refused", hint);
    // Two hard links are two entries: POSIX rename would do nothing and report success.
    if fs::hard_link(s.path("a.txt"), s.path("linked.txt")).is_ok() {
        s.refuse(&["a.txt", "linked.txt"], 1, "refused", exists);
    }
    if link("missing", &s.path("broken"), false) {
        s.refuse(&["a.txt", "broken"], 1, "refused", exists);
    }
}

#[test]
fn bad_arguments_change_nothing() {
    let s = Sandbox::new();
    s.write("a.txt", "one");
    s.write("dir/sub/x.txt", "two");
    s.refuse(
        &["none.txt", "new/b.txt"],
        2,
        "not_found",
        "none.txt: not found",
    );
    s.refuse(&["none/a.txt", "b.txt"], 2, "not_found", "not found");
    s.refuse(&["a.txt", "a.txt"], 2, "usage", "are the same path");
    s.refuse(&["a.txt", "dir/../a.txt"], 2, "usage", "are the same path");
    s.refuse(&["dir", "dir/"], 2, "usage", "are the same path");
    let inside = "cannot move dir into itself: ";
    s.refuse(&["dir", "dir/new"], 2, "usage", inside);
    s.refuse(&["dir", "dir/sub/new/deep"], 2, "usage", inside);
    s.refuse(&["dir", "none/../dir/sub/new"], 2, "usage", inside);
    s.refuse(&["a.txt", "a.txt/b.txt"], 2, "io", "a.txt: not a directory");
    s.refuse(
        &["a.txt/", "b.txt"],
        2,
        "usage",
        "a.txt is not a directory; drop the slash",
    );
    s.refuse(
        &["a.txt", "new/"],
        2,
        "usage",
        "give the full path, such as new/a.txt",
    );
    s.refuse(&["a.txt", "new/."], 2, "usage", "such as new/a.txt");
    let page_0 = &["a.txt", "b.txt", "--refs", "--page", "0"];
    s.refuse(page_0, 2, "page_range", "page 0 is out of range");
    if cfg!(windows) {
        for name in ["nul", "new/COM1.txt", "b.", "b.txt:stream", "b?.txt"] {
            s.refuse(&["a.txt", name], 2, "path_syntax", ": a name ");
        }
        s.refuse(&["a.txt:stream", "b.txt"], 2, "not_found", "not found");
    }
}

#[test]
fn refuses_roots_and_the_current_directory() {
    let s = Sandbox::new();
    s.write("a/b/x.txt", "one");
    let cwd = s.path("a/b");
    let current = "it is the current directory or one of its parents";
    let parent = s.path("a");
    for src in [".", "..", "../../a", "../b", parent.to_str().unwrap()] {
        s.refuse_in(&cwd, &[src, "../../new"], 2, "refused", current);
    }
    let root = cwd.ancestors().last().unwrap().to_str().unwrap();
    s.refuse_in(&cwd, &[root, "new"], 2, "refused", "a file system root");
    // Anything else can be moved from below.
    s.write("other/y.txt", "two");
    let output = s
        .cmd(&cwd, &["mv", "../../other", "../../moved"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", text(&output));
    assert_eq!(s.read("moved/y.txt"), "two");
}

#[test]
fn created_folders_are_removed_when_the_move_fails() {
    let s = Sandbox::new();
    s.write("a.txt", "one");
    fs::create_dir(s.path("kept")).unwrap();
    // Longer than any common file system allows.
    let long = format!("kept/new/deep/{}", "n".repeat(300));
    let before = s.tree();
    let output = s.mv(&["a.txt", &long]);
    assert_eq!(output.status.code(), Some(1), "{}", text(&output));
    s.check_tree(&before, "");
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Others may read the file but not rename it, so the rename itself fails.
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(s.path("a.txt"))
            .unwrap();
        s.refuse(
            &["a.txt", "kept/new/deep/a.txt"],
            1,
            "io",
            "cannot move a.txt to kept/new/deep/a.txt",
        );
        drop(held);
    }
    s.ok(&["a.txt", "kept/new/deep/a.txt"]);
}

#[test]
fn a_rename_can_change_only_the_letter_case() {
    let s = Sandbox::new();
    s.write("note.txt", "see note.txt");
    s.write("dir/x.txt", "two");
    assert_eq!(
        s.ok(&["note.txt", "Note.txt"]),
        "moved note.txt -> Note.txt"
    );
    assert_eq!(s.ok(&["dir", "DIR"]), "moved dir -> DIR");
    let tree = ["DIR/", "DIR/x.txt: two", "Note.txt: see note.txt"];
    s.check_tree(&tree, "");
    if !ignores_case() {
        eprintln!("note: names are case-sensitive here, so the rest does not apply");
        return;
    }
    let same = "are the same path";
    s.refuse(&["note.txt", "Note.txt"], 2, "usage", same);
    s.refuse(&["DIR/x.txt", "dir/x.txt"], 2, "usage", same);
    s.refuse(
        &["DIR", "dir/new"],
        2,
        "usage",
        "cannot move DIR into itself",
    );
    s.refuse_in(
        &s.path("DIR"),
        &["../dir", "../new"],
        2,
        "refused",
        "it is the current directory",
    );
    // The folder of the new name may be spelled differently too.
    assert_eq!(
        s.ok(&["DIR/x.txt", "dir/X.txt"]),
        "moved DIR/x.txt -> dir/X.txt"
    );
    // The old name can still be opened, yet the second call must only list references.
    s.write("note.md", "note.txt\n");
    s.ok(&["Note.txt", "note.TXT"]);
    let before = s.tree();
    let out = s.mv(&["Note.txt", "note.TXT", "--refs", "--page", "2"]);
    let out = text(&out);
    assert!(
        out.contains("page 2 out of range (1 page); use --page 1"),
        "{out}"
    );
    s.check_tree(&before, "");
    // The search needs the stored spelling, so a different one is refused up front.
    s.refuse(
        &["NOTE.txt", "b.txt", "--refs"],
        2,
        "usage",
        "--refs needs the name exactly as it is stored (note.TXT)",
    );
    assert_eq!(s.ok(&["NOTE.txt", "b.txt"]), "moved NOTE.txt -> b.txt");
}

#[test]
fn a_hard_link_is_another_entry_in_any_spelling() {
    let s = Sandbox::new();
    s.write("A.TXT", "one");
    if !ignores_case() || fs::hard_link(s.path("A.TXT"), s.path("hl.txt")).is_err() {
        eprintln!("note: needs case-insensitive names and hard links, so this is skipped");
        return;
    }
    let exists = "already exists; mv never overwrites";
    for args in [
        ["a.txt", "hl.txt"],
        ["A.TXT", "HL.TXT"],
        ["a.txt", "HL.TXT"],
        ["hl.txt", "a.txt"],
    ] {
        s.refuse(&args, 1, "refused", exists);
    }
    s.refuse(&["a.txt", "A.TXT"], 2, "usage", "are the same path");
    // Not the hard link, which is the same file under another name.
    s.refuse(
        &["a.TXT", "b.txt", "--refs"],
        2,
        "usage",
        "--refs needs the name exactly as it is stored (A.TXT)",
    );
    // A rename that changes only the case still works next to a hard link.
    assert_eq!(s.ok(&["A.TXT", "a.txt"]), "moved A.TXT -> a.txt");
    assert_eq!(s.ok(&["HL.TXT", "Hl.txt"]), "moved HL.TXT -> Hl.txt");
    s.check_tree(&["Hl.txt: one", "a.txt: one"], "");
}

#[cfg(windows)]
#[test]
fn a_short_name_is_not_taken_for_a_hard_link() {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;
    let s = Sandbox::new();
    s.write("a long name.txt", "one");
    fs::hard_link(s.path("a long name.txt"), s.path("hl.txt")).unwrap();
    let long = s.path("a long name.txt");
    let wide: Vec<u16> = long.as_os_str().encode_wide().chain([0]).collect();
    let mut buffer = [0; 1024];
    // SAFETY: the path ends in NUL, and the call writes at most the buffer's length.
    let length = unsafe { GetShortPathNameW(wide.as_ptr(), buffer.as_mut_ptr(), 1024) };
    let short = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..length as usize]));
    let short = short.file_name().unwrap().to_str().unwrap();
    if !short.contains('~') {
        eprintln!("note: this drive has no short names, so this test is skipped");
        return;
    }
    let exists = "already exists; mv never overwrites";
    s.refuse(&[short, "hl.txt"], 1, "refused", exists);
    s.refuse(&["hl.txt", short], 1, "refused", exists);
    let same = "are the same path";
    s.refuse(&[short, "a long name.txt"], 2, "usage", same);
    s.refuse(&["a long name.txt", short], 2, "usage", same);
}

#[test]
fn links_are_moved_themselves() {
    let s = Sandbox::new();
    s.write("real/x.txt", "one");
    if !link("real", &s.path("folder"), true) {
        return;
    }
    assert!(link("real/x.txt", &s.path("file"), false));
    assert!(link("missing", &s.path("broken"), false));
    s.refuse(
        &["folder/", "moved"],
        2,
        "usage",
        "folder is a link; drop the slash to move the link itself",
    );
    // The same paths through a link.
    let same = "are the same path";
    s.refuse(&["real/x.txt", "folder/x.txt"], 2, "usage", same);
    let inside = "cannot move real into itself";
    s.refuse(&["real", "folder/new"], 2, "usage", inside);
    s.refuse(
        &["real/x.txt", "broken/x.txt"],
        2,
        "io",
        "broken: the link is broken",
    );
    s.refuse_in(
        &s.path("folder"),
        &["../real", "../new"],
        2,
        "refused",
        "it is the current directory",
    );
    for name in ["folder", "file", "broken"] {
        let target = fs::read_link(s.path(name)).unwrap();
        let moved = format!("{name}-moved");
        s.ok(&[name, &moved]);
        assert!(fs::symlink_metadata(s.path(name)).is_err(), "{name}");
        assert_eq!(fs::read_link(s.path(&moved)).unwrap(), target);
    }
    assert_eq!(s.read("real/x.txt"), "one");
}

// A junction needs no special rights on Windows, unlike a symbolic link.
#[cfg(windows)]
#[test]
fn junctions_are_moved_themselves() {
    let s = Sandbox::new();
    s.write("real/x.txt", "one");
    let made = Command::new("cmd")
        .args(["/d", "/c", "mklink", "/J", "joined", "real"])
        .current_dir(s.root.path())
        .output()
        .unwrap();
    assert!(made.status.success(), "{}", text(&made));
    let same = "are the same path";
    s.refuse(&["real/x.txt", "joined/x.txt"], 2, "usage", same);
    let inside = "cannot move real into itself";
    s.refuse(&["real", "joined/new"], 2, "usage", inside);
    s.refuse(&["joined/", "moved"], 2, "usage", "joined is a link");
    // Windows lets a process work below a junction, whose name is then part of its path.
    let current = "it is the current directory or one of its parents";
    let joined = s.path("joined");
    s.refuse_in(&joined, &["../joined", "../new"], 2, "refused", current);
    s.ok(&["joined", "moved"]);
    assert!(!joined.exists());
    assert_eq!(s.read("moved/x.txt"), "one");
    assert_eq!(s.read("real/x.txt"), "one");
    fs::remove_dir(s.path("moved")).unwrap();
    assert_eq!(s.read("real/x.txt"), "one");
}

#[test]
fn many_processes_moving_to_one_name_lose_nothing() {
    let s = Sandbox::new();
    let count = 8;
    for n in 0..count {
        s.write(&format!("source-{n}"), format!("content {n}"));
    }
    let children: Vec<_> = (0..count)
        .map(|n| {
            s.cmd(
                s.root.path(),
                &["mv", &format!("source-{n}"), "new/deep/target"],
            )
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
        })
        .collect();
    let mut winners = Vec::new();
    for (n, child) in children.into_iter().enumerate() {
        let output = child.wait_with_output().unwrap();
        let source = s.path(&format!("source-{n}"));
        assert_eq!(source.exists(), !output.status.success(), "{n}");
        if output.status.success() {
            winners.push(n);
        }
    }
    assert_eq!(winners.len(), 1, "{winners:?}");
    assert_eq!(s.read("new/deep/target"), format!("content {}", winners[0]));
}

const NOTE: &str = "(text search of the current directory; it can miss or over-report references)";

#[test]
fn refs_lists_lines_that_mention_the_old_path() {
    let s = Sandbox::new();
    s.write("src/util/old.ts", "export const x = 1;\n");
    s.write("src/app.ts", "// first\nimport { x } from './util/old';\n");
    s.write("docs/a.md", "See `src/util/old.ts`.\n\nAnd ./old.\n");
    s.write("win.txt", "src\\util\\old.ts\n");
    s.write("tests/t.ts", "import '../src/util/old.js';\n");
    s.write("none.ts", "import './older'; import 'old'; // old.ts\n");
    s.write(".gitignore", "dist\n");
    s.write("dist/out.js", "require('./util/old')\n");
    let out = s.ok(&["src/util/old.ts", "src/new.ts", "--refs"]);
    assert_eq!(
        out,
        format!(
            "moved src/util/old.ts -> src/new.ts\n\
             4 matches in 4 files for src/util/old.ts or a quoted path ending in /old {NOTE}\n\
             docs/a.md\n  1: See `src/util/old.ts`.\n\
             src/app.ts\n  2: import {{ x }} from './util/old';\n\
             tests/t.ts\n  1: import '../src/util/old.js';\n\
             win.txt\n  1: src\\util\\old.ts"
        )
    );
    // Nothing found, and a directory.
    let out = s.ok(&["src/new.ts", "src/newer.ts", "--refs"]);
    assert_eq!(
        out,
        format!(
            "moved src/new.ts -> src/newer.ts\n\
             0 matches in 0 files for src/new.ts or a quoted path ending in /new {NOTE}"
        )
    );
    let out = s.ok(&["src/util", "lib", "--refs"]);
    assert!(
        out.contains("4 files for src/util or a quoted path with /util "),
        "{out}"
    );
    assert!(out.contains("src/app.ts\n  2: "), "{out}");
    // From a folder next to the moved file: the path below the folder both share.
    s.write("pkg-b/one.ts", "");
    s.write("pkg-a/use.ts", "import '../pkg-b/one';\n// pkg-b/one.ts\n");
    let args = [
        "mv",
        "../pkg-b/one.ts",
        "../pkg-b/two.ts",
        "--refs",
        "--json",
    ];
    let output = s.cmd(&s.path("pkg-a"), &args).output().unwrap();
    let json: Value = serde_json::from_slice(&output.stdout).unwrap();
    let out = json["output"].as_str().unwrap();
    assert!(
        out.contains("2 matches in 1 files for pkg-b/one.ts or "),
        "{out}"
    );
    assert_eq!(json["total"], 2);
}

/// The footer's `next: --page N`, if any.
fn next_page(out: &str) -> Option<String> {
    let (_, rest) = out.split_once("next: ")?;
    Some(rest.lines().next().unwrap().to_owned())
}

#[test]
fn later_pages_only_list_references() {
    let s = Sandbox::new();
    s.write("old.ts", "content");
    for n in 0..60 {
        s.write(
            &format!("use/{n:02}.ts"),
            format!("import './old'; // {n}\n"),
        );
    }
    let args = ["old.ts", "new/name.ts", "--refs", "--budget", "900"];
    // Before the move: refused, and nothing moves.
    let later = [&args[..], &["--page", "2"]].concat();
    s.refuse(&later, 2, "usage", "but old.ts still exists");
    s.refuse(
        &["none.ts", "new/name.ts", "--refs", "--page", "2"],
        2,
        "not_found",
        "but new/name.ts does not exist",
    );

    let mut out = s.ok(&args);
    assert!(
        out.starts_with("moved old.ts -> new/name.ts\n60 matches in 60 files"),
        "{out}"
    );
    let after = s.tree();
    let mut all = out.clone();
    let mut pages = 1;
    // Each hint works exactly as printed, added to the same command.
    while let Some(hint) = next_page(&out) {
        let hint: Vec<&str> = hint.split(' ').collect();
        out = s.ok(&[&args[..], &hint].concat());
        assert!(!out.contains("moved "), "{out}");
        s.check_tree(&after, &out);
        all.push('\n');
        all.push_str(&out);
        pages += 1;
    }
    assert!(pages > 2, "{all}");
    for n in 0..60 {
        let line = format!("use/{n:02}.ts\n");
        assert_eq!(all.matches(&line).count(), 1, "{n}: {all}");
        assert_eq!(all.matches(&format!("// {n}\n")).count(), 1, "{n}: {all}");
    }
    // Page 1 would move again, so it needs SRC.
    s.refuse(&args, 2, "not_found", "old.ts: not found");
    let first = [&args[..], &["--page", "1"]].concat();
    s.refuse(&first, 2, "not_found", "old.ts: not found");

    // With something new at SRC, a later page still must not touch it.
    s.write("old.ts", "new content");
    s.refuse(&later, 2, "usage", "but old.ts still exists");

    s.write("second.ts", "");
    let out = s.ok(&["second.ts", "third.ts", "--refs", "--page", "1"]);
    assert!(out.starts_with("moved second.ts -> third.ts\n"), "{out}");
    let out = s.ok(&["third.ts", "fourth.ts", "--refs", "--all"]);
    assert!(
        out.contains("\nmoved third.ts -> fourth.ts\n0 matches"),
        "{out}"
    );
}

#[test]
fn a_search_that_stops_early_says_so() {
    let s = Sandbox::new();
    s.write("old.ts", "");
    for n in 0..100 {
        s.write(&format!("use/{n:03}.ts"), "import './old';\n");
    }
    let run = |args: &[&str]| {
        s.cmd(s.root.path(), args)
            .env("BYKIT_SCAN_DEADLINE_MS", "0")
            .output()
            .unwrap()
    };
    let args = ["mv", "old.ts", "new.ts", "--refs", "--budget", "900"];
    let output = run(&args);
    let out = text(&output);
    assert!(output.status.success(), "{out}");
    assert!(out.starts_with("moved old.ts -> new.ts\n"), "{out}");
    assert!(
        out.contains("search stopped after 0s, there may be more references"),
        "{out}"
    );
    assert!(!out.contains("narrow the query"), "{out}");
    assert!(!s.path("old.ts").exists() && s.path("new.ts").exists());
    let output = run(&[&args[..], &["--page", "2", "--json"]].concat());
    let json: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["partial"], true, "{json}");
    assert_eq!(json["page"], 2, "{json}");
}

#[test]
fn a_failed_search_does_not_look_like_a_failed_move() {
    let s = Sandbox::new();
    s.write("src/old.ts", "");
    // `find` stops at a matching line that is not UTF-8.
    s.write("latin1.txt", b"src/old.ts caf\xe9\n");
    let args = ["src/old.ts", "src/new.ts", "--refs"];
    let out = s.ok(&args);
    assert!(
        out.starts_with(
            "moved src/old.ts -> src/new.ts\n\
             the move is done, but the search for references failed: latin1.txt"
        ),
        "{out}"
    );
    assert!(s.path("src/new.ts").exists() && !s.path("src/old.ts").exists());
    // A later page has nothing to report but the search.
    let output = s.mv(&[&args[..], &["--page", "2"]].concat());
    assert_eq!(output.status.code(), Some(1));
    let out = text(&output);
    assert!(out.starts_with("error: latin1.txt"), "{out}");
}
