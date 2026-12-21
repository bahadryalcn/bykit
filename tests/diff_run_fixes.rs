//! `diff --file` paths, failures that `run` must find in coloured, redrawn and long lines, the
//! names an unknown check lists, and the refresh of the 0.3.0 `init` block.
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::{tempdir, TempDir};

/// bykit in `dir`, with its config, logs and stats below `home`.
fn bykit(dir: &Path, home: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_bykit"));
    command
        .current_dir(dir)
        .env("BYKIT_STATS", "off")
        .env("APPDATA", home)
        .env("LOCALAPPDATA", home)
        .env("XDG_STATE_HOME", home)
        .env("XDG_CONFIG_HOME", home)
        .env("HOME", home);
    command
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

// ------------------------------------------------------------------------------- diff --file

struct Repo {
    root: TempDir,
    home: TempDir,
}

impl Repo {
    /// Commits `files`, each with its own name as its only line.
    fn new(files: &[&str]) -> Self {
        let repo = Self::empty();
        for name in files {
            repo.write(name, &format!("{name}\n"));
        }
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-qm", "initial"]);
        repo
    }

    fn empty() -> Self {
        let repo = Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
        };
        fs::write(repo.home.path().join("empty.gitconfig"), "").unwrap();
        repo.git(&["init", "-q"]);
        for (key, value) in [
            ("user.name", "Test"),
            ("user.email", "test@example.invalid"),
            ("commit.gpgsign", "false"),
            ("core.autocrlf", "false"),
        ] {
            repo.git(&["config", key, value]);
        }
        repo
    }

    fn path(&self) -> &Path {
        self.root.path()
    }

    fn write(&self, name: &str, data: &str) {
        let path = self.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }

    /// No `GIT_*` variable and no config of the user or the system reaches git, and no
    /// repository above the temp folders is found.
    fn isolate(&self, command: &mut Command) {
        let config = self.home.path().join("empty.gitconfig");
        for (key, _) in std::env::vars_os() {
            if key.to_string_lossy().to_uppercase().starts_with("GIT_") {
                command.env_remove(key);
            }
        }
        command
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_SYSTEM", &config)
            .env("GIT_CONFIG_GLOBAL", &config)
            .env("GIT_CEILING_DIRECTORIES", self.path().parent().unwrap())
            .env("LC_ALL", "C")
            .env("LANGUAGE", "C");
    }

    fn git(&self, args: &[&str]) {
        let mut command = Command::new("git");
        self.isolate(&mut command);
        let output = command
            .current_dir(self.path())
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
    }

    fn diff_in(&self, dir: &Path, args: &[&str]) -> Output {
        let mut command = bykit(dir, self.home.path());
        self.isolate(&mut command);
        command.arg("diff").args(args).output().unwrap()
    }

    /// What `bykit diff` prints in the folder `dir` of the repository; it must succeed.
    fn diff(&self, dir: &str, args: &[&str]) -> String {
        let output = self.diff_in(&self.path().join(dir), args);
        assert_eq!(output.status.code(), Some(0), "{dir} {args:?}: {output:?}");
        assert!(output.stderr.is_empty(), "{dir} {args:?}: {output:?}");
        text(&output.stdout)
    }

    /// The error of a `bykit diff` that must fail with `code`.
    fn error(&self, dir: &str, args: &[&str], code: i32) -> String {
        let output = self.diff_in(&self.path().join(dir), args);
        assert_eq!(
            output.status.code(),
            Some(code),
            "{dir} {args:?}: {output:?}"
        );
        assert!(output.stdout.is_empty(), "{dir} {args:?}: {output:?}");
        text(&output.stderr)
    }
}

/// `out` is the diff of the file `name`, which is relative to the root, and of no other.
#[track_caller]
fn only(out: &str, name: &str) {
    let header = format!("diff --git a/{name} b/{name}\n");
    assert!(out.starts_with(&header), "{name}:\n{out}");
    assert_eq!(out.matches("diff --git ").count(), 1, "{name}:\n{out}");
}

/// No file has the same size at first, so git sees every change.
const CHANGED: &str = "one changed line\n";
const NOTE: &str = "note: a.txt was read from the current directory; a.txt at the repository root has changes (run there to see them)\n";

/// The paths of the files of a list, as a reader puts them together: a line starts with its
/// folder (`DIR/ `) unless its files are at the root, and each file is `NAME[ STATUS] +A -R`.
fn paths(list: &str) -> Vec<String> {
    let mut paths = Vec::new();
    for line in list.lines().filter(|line| !line.starts_with("untracked: ")) {
        let (dir, files) = match line.split_once("/ ") {
            Some((dir, files)) => (format!("{dir}/"), files),
            None => (String::new(), line),
        };
        for file in files.split(", ") {
            let mut words: Vec<&str> = file.split(' ').collect();
            words.truncate(words.len() - 2);
            if words.len() > 1 && words[words.len() - 1].len() == 1 {
                words.pop();
            }
            paths.push(format!("{dir}{}", words.join(" ")));
        }
    }
    paths
}

#[test]
fn every_listed_path_works_from_every_folder() {
    let names = [
        "app/[id]/page.txt",
        "gone-top.txt",
        "sub/deep/keep.txt",
        "sub/gone.txt",
        "sub/inner.txt",
        "sub/removed.txt",
        "top.txt",
        "removed-top.txt",
    ];
    let repo = Repo::new(&names);
    for name in ["app/[id]/page.txt", "sub/inner.txt", "top.txt"] {
        repo.write(name, CHANGED);
    }
    for name in ["gone-top.txt", "sub/gone.txt"] {
        fs::remove_file(repo.path().join(name)).unwrap();
    }
    repo.git(&["rm", "-q", "removed-top.txt", "sub/removed.txt"]);
    let list = repo.diff("", &[]);
    let listed = paths(&list);
    assert_eq!(listed.len(), 7, "{list}");
    for dir in ["", "app", "sub", "sub/deep"] {
        assert_eq!(repo.diff(dir, &[]), list, "{dir}");
        for path in &listed {
            let out = repo.diff(dir, &["--file", path]);
            only(&out, path);
            assert_eq!(
                out.contains("deleted file mode"),
                path.contains("gone") || path.contains("removed"),
                "{dir} {path}:\n{out}"
            );
        }
        let staged = repo.diff(dir, &["--staged", "--file", "sub/removed.txt"]);
        only(&staged, "sub/removed.txt");
    }
}

#[test]
fn the_list_marks_conflicts_and_counts_every_untracked_file() {
    let repo = Repo::new(&["a.txt", "sub/b.txt"]);
    repo.git(&["checkout", "-q", "-b", "side"]);
    repo.write("a.txt", "side\n");
    repo.git(&["commit", "-qam", "side"]);
    repo.git(&["checkout", "-q", "-"]);
    repo.write("a.txt", "main\n");
    repo.git(&["commit", "-qam", "main"]);
    let mut merge = Command::new("git");
    repo.isolate(&mut merge);
    let output = merge
        .current_dir(repo.path())
        .args(["merge", "-q", "side"])
        .output()
        .unwrap();
    assert!(!output.status.success(), "{output:?}");
    repo.write("new.txt", "new\n");
    repo.write("sub/deep/new.txt", "new\n");
    // Below the root, the untracked files of the whole repository count, also when git reads
    // every pathspec literally.
    for dir in ["", "sub", "sub/deep"] {
        assert_eq!(
            repo.diff(dir, &[]),
            "a.txt U +4 -0\nuntracked: 2\n",
            "{dir}"
        );
        let mut command = bykit(&repo.path().join(dir), repo.home.path());
        repo.isolate(&mut command);
        let output = command
            .env("GIT_LITERAL_PATHSPECS", "1")
            .arg("diff")
            .output()
            .unwrap();
        assert_eq!(text(&output.stdout), "a.txt U +4 -0\nuntracked: 2\n");
        assert_eq!(
            repo.diff(dir, &["--staged"]),
            "a.txt U +0 -0\nuntracked: 2\n"
        );
    }
    // A path limits both.
    assert_eq!(repo.diff("", &["sub"]), "untracked: 1\n");
}

#[test]
fn a_path_still_starts_at_the_current_directory() {
    let repo = Repo::new(&["top.txt", "sub/inner.txt", "sub/deep/keep.txt"]);
    repo.write("top.txt", CHANGED);
    repo.write("sub/inner.txt", CHANGED);
    only(&repo.diff("sub", &["--file", "inner.txt"]), "sub/inner.txt");
    only(
        &repo.diff("sub", &["--file", "./inner.txt"]),
        "sub/inner.txt",
    );
    only(&repo.diff("sub", &["--file", "../top.txt"]), "top.txt");
    only(
        &repo.diff("sub/deep", &["--file", "../inner.txt"]),
        "sub/inner.txt",
    );
    if cfg!(windows) {
        only(&repo.diff("sub", &["--file", "..\\top.txt"]), "top.txt");
        only(
            &repo.diff("sub", &["--file", "sub\\inner.txt"]),
            "sub/inner.txt",
        );
    }
    // git prints Windows paths without 8.3 names such as `RUNNER~1`.
    let root: PathBuf = if cfg!(windows) {
        let root = repo.path().canonicalize().unwrap().display().to_string();
        root.trim_start_matches(r"\\?\").into()
    } else {
        repo.path().into()
    };
    let top = root.join("top.txt").display().to_string();
    only(&repo.diff("sub", &["--file", &top]), "top.txt");
    // The config would make git name files, and leave others out, by the current directory.
    repo.git(&["config", "diff.relative", "true"]);
    only(&repo.diff("sub", &["--file", "top.txt"]), "top.txt");
    only(&repo.diff("sub", &["--file", "inner.txt"]), "sub/inner.txt");
}

#[test]
fn the_current_directory_wins_and_the_other_file_is_named() {
    let repo = Repo::new(&["a.txt", "sub/a.txt"]);
    assert_eq!(repo.diff("sub", &["--file", "a.txt"]), "no changes\n");

    // Only the other file has changes.
    repo.write("a.txt", CHANGED);
    assert_eq!(
        repo.diff("sub", &["--file", "a.txt"]),
        format!("{NOTE}no changes\n")
    );
    assert_eq!(repo.diff("sub", &["--file", "./a.txt"]), "no changes\n");
    let staged = ["--staged", "--file", "a.txt"];
    assert_eq!(repo.diff("sub", &staged), "no changes\n");

    // Both have.
    repo.write("sub/a.txt", "changed too\n");
    let out = repo.diff("sub", &["--file", "a.txt"]);
    only(out.strip_prefix(NOTE).unwrap(), "sub/a.txt");
    only(&repo.diff("sub", &["--file", "./a.txt"]), "sub/a.txt");
    only(&repo.diff("", &["--file", "a.txt"]), "a.txt");

    // The file here is untracked.
    let repo = Repo::new(&["a.txt", "sub/b.txt"]);
    repo.write("a.txt", CHANGED);
    repo.write("sub/a.txt", "new\n");
    assert_eq!(
        repo.diff("sub", &["--file", "a.txt"]),
        format!("{NOTE}untracked file, no diff: a.txt\n")
    );

    // The other one is deleted, in the index too.
    let repo = Repo::new(&["a.txt", "sub/a.txt"]);
    repo.git(&["rm", "-q", "a.txt"]);
    assert_eq!(
        repo.diff("sub", &["--file", "a.txt"]),
        format!("{NOTE}no changes\n")
    );
}

#[test]
fn unchanged_untracked_and_unknown_files_differ() {
    let repo = Repo::new(&["same.txt", "staged.txt", "sub/same.txt"]);
    repo.write(".git/info/exclude", "ignored.txt\n");
    repo.write("staged.txt", CHANGED);
    repo.git(&["add", "staged.txt"]);
    for name in ["new.txt", "ignored.txt", "fresh/new.txt"] {
        repo.write(name, "new\n");
    }
    for dir in ["", "sub"] {
        for path in ["same.txt", "sub/same.txt"] {
            assert_eq!(repo.diff(dir, &["--file", path]), "no changes\n");
        }
        // Everything is staged: the staged diff is shown, as with --staged.
        let staged = repo.diff(dir, &["--file", "staged.txt"]);
        only(&staged, "staged.txt");
        assert_eq!(
            staged,
            repo.diff(dir, &["--staged", "--file", "staged.txt"])
        );
        for path in ["new.txt", "ignored.txt", "fresh/new.txt"] {
            let expected = format!("untracked file, no diff: {path}\n");
            assert_eq!(repo.diff(dir, &["--file", path]), expected);
            assert_eq!(repo.diff(dir, &["--staged", "--file", path]), expected);
        }
        for path in ["absent.txt", "sub/absent.txt", "absent/a.txt", "./absent"] {
            assert_eq!(
                repo.error(dir, &["--file", path], 2),
                format!("error: file not found in this Git repository: {path}\n")
            );
            repo.error(dir, &["--staged", "--file", path], 2);
        }
        // Positional paths are patterns, so one without a match stays an empty list.
        assert_eq!(repo.diff(dir, &["absent.txt"]), "untracked: 0\n");
    }
    assert!(repo
        .error("", &["--file", "../outside.txt"], 1)
        .starts_with("error: git exit 128: "));
}

#[test]
fn folders_stay_as_they_were() {
    let repo = Repo::new(&["sub/a.txt", "sub/b.txt", "same/c.txt"]);
    repo.write("sub/a.txt", CHANGED);
    repo.write("sub/b.txt", CHANGED);
    repo.write("new/d.txt", "new\n");
    for (dir, path) in [("", "sub"), ("", "sub/"), ("", "."), ("sub", ".")] {
        let out = repo.diff(dir, &["--file", path]);
        assert_eq!(out.matches("diff --git ").count(), 2, "{path}:\n{out}");
    }
    for path in ["same", "new"] {
        assert_eq!(repo.diff("", &["--file", path]), "no changes\n");
    }
}

#[test]
fn names_come_before_patterns() {
    let mut names = vec!["a1.txt", "a[1].txt", "sub/keep.txt"];
    if cfg!(unix) {
        names.extend(["a*.txt", ":colon.txt"]);
    }
    let repo = Repo::new(&names);
    repo.write("a1.txt", CHANGED);
    assert_eq!(repo.diff("", &["--file", "a[1].txt"]), "no changes\n");
    repo.write("a[1].txt", CHANGED);
    for dir in ["", "sub"] {
        only(&repo.diff(dir, &["--file", "a[1].txt"]), "a[1].txt");
    }
    if cfg!(unix) {
        assert_eq!(repo.diff("", &["--file", "a*.txt"]), "no changes\n");
        repo.write(":colon.txt", CHANGED);
        for dir in ["", "sub"] {
            only(&repo.diff(dir, &["--file", ":colon.txt"]), ":colon.txt");
        }
    }
    // No file has these names.
    let out = repo.diff("", &["--file", "a?.txt"]);
    only(&out, "a1.txt");
    only(&repo.diff("sub", &["--file", ":/a1.txt"]), "a1.txt");
    assert_eq!(repo.diff("", &["--file", "sub/k*"]), "no changes\n");
    repo.error("", &["--file", "z*.txt"], 2);
    // The pathspec settings of git do not matter for a name.
    let mut command = bykit(&repo.path().join("sub"), repo.home.path());
    repo.isolate(&mut command);
    let output = command
        .env("GIT_LITERAL_PATHSPECS", "1")
        .args(["diff", "--file", "a1.txt"])
        .output()
        .unwrap();
    only(&text(&output.stdout), "a1.txt");
}

#[test]
fn files_before_the_first_commit_and_renamed_files() {
    let repo = Repo::empty();
    repo.write("sub/staged.txt", "one\n");
    repo.write("new.txt", "new\n");
    repo.git(&["add", "sub/staged.txt"]);
    for dir in ["", "sub"] {
        let file = ["--file", "sub/staged.txt"];
        // Only staged: the staged diff is shown, as with --staged.
        let plain = repo.diff(dir, &file);
        only(&plain, "sub/staged.txt");
        let staged = repo.diff(dir, &["--staged", "--file", "sub/staged.txt"]);
        only(&staged, "sub/staged.txt");
        assert_eq!(plain, staged);
        assert_eq!(
            repo.diff(dir, &["--file", "new.txt"]),
            "untracked file, no diff: new.txt\n"
        );
        repo.error(dir, &["--file", "absent.txt"], 2);
    }

    let repo = Repo::new(&["old.txt", "sub/keep.txt"]);
    repo.git(&["mv", "old.txt", "new.txt"]);
    for dir in ["", "sub"] {
        // The new name is only staged: the diff of that path is shown, as with --staged.
        let staged = repo.diff(dir, &["--staged", "--file", "new.txt"]);
        only(&staged, "new.txt");
        assert_eq!(repo.diff(dir, &["--file", "new.txt"]), staged);
        only(&repo.diff(dir, &["--file", "old.txt"]), "old.txt");
    }
}

#[test]
fn worktrees_and_bare_repositories() {
    let repo = Repo::new(&["top.txt", "sub/inner.txt"]);
    let tree = repo.home.path().join("tree");
    repo.git(&["worktree", "add", "-q", tree.to_str().unwrap()]);
    fs::write(tree.join("top.txt"), CHANGED).unwrap();
    for dir in [tree.clone(), tree.join("sub")] {
        let output = repo.diff_in(&dir, &["--file", "top.txt"]);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        only(&text(&output.stdout), "top.txt");
    }
    assert_eq!(repo.diff("sub", &["--file", "top.txt"]), "no changes\n");

    let bare = repo.home.path().join("bare");
    repo.git(&["init", "-q", "--bare", bare.to_str().unwrap()]);
    let output = repo.diff_in(&bare, &["--file", "top.txt"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(text(&output.stderr).starts_with("error: git exit 128: "));
}

// --------------------------------------------------------------------------------------- run

/// What `bykit run` prints before its `log:` and `exit:` lines for a program that prints
/// `log`. The log file must have the same bytes.
fn shown(log: &str) -> String {
    let home = tempdir().unwrap();
    fs::write(home.path().join("log.txt"), log).unwrap();
    let (program, args): (PathBuf, Vec<String>) = if cfg!(windows) {
        let script = home.path().join("print.cmd");
        fs::write(&script, "@echo off\r\ntype \"%~dp0log.txt\"\r\n").unwrap();
        (script, Vec::new())
    } else {
        let script = home.path().join("print.sh");
        fs::write(&script, "cat \"$(dirname \"$0\")/log.txt\"\n").unwrap();
        (PathBuf::from("sh"), vec![script.display().to_string()])
    };
    let output = bykit(home.path(), home.path())
        .args(["run", "--"])
        .arg(&program)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let out = text(&output.stdout);
    let (at, kept) = match out.rfind("log: ") {
        Some(at) => {
            let path = out[at..].lines().next().unwrap();
            let path = path.strip_prefix("log: ").unwrap();
            // The path may be relative to the current directory.
            (at, fs::read(home.path().join(path)).unwrap())
        }
        // An output that shows the whole log leaves out its path.
        None => {
            let mut logs = fs::read_dir(home.path().join("bykit").join("logs")).unwrap();
            let kept = fs::read(logs.next().unwrap().unwrap().path()).unwrap();
            assert!(logs.next().is_none(), "{out}");
            // Complete one-line successes have no footer. Check the entire
            // line, even when the child itself printed "exit: ".
            let end = if out == log {
                out.len()
            } else {
                out.strip_suffix("exit: 0\n").expect("success footer").len()
            };
            (end, kept)
        }
    };
    assert!(kept == log.as_bytes(), "the log file differs:\n{out}");
    out[..at].to_owned()
}

/// `line` far enough from the end that only its words can show it.
fn early(line: &str) -> String {
    let steps: String = (0..60).map(|i| format!("step {i} done\n")).collect();
    shown(&format!("{line}\n{steps}"))
}

/// `line` is no hit: only the last eight lines print, after a note if the line is long.
#[track_caller]
fn no_hit(line: &str) {
    const NOTE: &str = "… long lines may contain additional hits (see full log)\n";
    let note = if line.chars().count() > 300 { NOTE } else { "" };
    // A redraw leaves the lines uncounted.
    let cut = if line.trim_end_matches('\r').contains('\r') {
        "output shortened:\n"
    } else {
        "last 8 of 61 lines:\n"
    };
    let last: String = (52..60).map(|i| format!("step {i} done\n")).collect();
    assert_eq!(early(line), format!("{note}{cut}{last}"), "{line:?}");
}

#[test]
fn escapes_hide_no_failure_and_are_not_printed() {
    for (line, expected) in [
        (
            "\u{1b}[1m\u{1b}[31mFAIL\u{1b}[0m src/a.test",
            "FAIL src/a.test",
        ),
        ("\u{1b}[31merror\u{1b}[39m: it broke", "error: it broke"),
        ("\u{1b}[38:2::200:0:0mnot\u{1b}[0m ok", "not ok"),
        (
            "\u{1b}]8;;https://example.invalid/E1\u{1b}\\error[E0308]\u{1b}]8;;\u{1b}\\: types",
            "error[E0308]: types",
        ),
        (
            "\u{1b}]0;building\u{7}error: after a title",
            "error: after a title",
        ),
        ("\u{1b}(B\u{1b}[mFAILED in tput colours", "FAILED in tput"),
        // An unfinished sequence takes no text with it.
        ("\u{1b}]0;no end FAIL here", "]0;no end FAIL here"),
    ] {
        let out = early(line);
        assert!(out.starts_with(expected), "{line:?}:\n{out}");
        assert!(
            out.contains("\nstep 5 done\n… last lines:\n"),
            "{line:?}:\n{out}"
        );
        assert!(!out.contains('\u{1b}'), "{line:?}:\n{out}");
    }
    no_hit("\u{1b}[32m✓\u{1b}[39m handles the error path");
    no_hit("\u{1b}[32m0\u{1b}[39m errors");
}

#[test]
fn every_state_of_a_redrawn_line_is_checked() {
    let out = early("10%\rerror: first broke\r20%\r\u{1b}[KFAIL second\r100% done");
    assert!(
        out.starts_with("error: first broke\nFAIL second\nstep 0 done\n"),
        "{out}"
    );
    // The same state again is no new failure; similar ones fold as lines do.
    let out = early("FAIL a\rFAIL a\rFAIL a");
    assert!(out.starts_with("FAIL a\nstep 0 done\n"), "{out}");
    let out = early("1 failed\r2 failed\r2 failed");
    assert!(
        out.starts_with("1 failed\n2 failed\n… last lines:\n"),
        "{out}"
    );
    // Without a failure, a line is context and shows its last state.
    let out = early("error: it broke\n10%\r100% done\r");
    assert!(
        out.starts_with("error: it broke\n100% done\nstep 0 done\n"),
        "{out}"
    );
    no_hit("10%\r✓ handles the error path\r100%");
    // CRLF is the end of a line, not a redraw.
    let out = early("before\r\nerror: it broke\r\nafter\r");
    assert!(
        out.starts_with("before\nerror: it broke\nafter\nstep 0 done\n"),
        "{out}"
    );
    let out = early("error: case 1\r\nerror: case 2\r\nerror: case 2\r");
    assert!(
        out.starts_with("error: case 1  (×3 similar, 1 more in log)\nerror: case 2\n"),
        "{out}"
    );
}

#[test]
fn a_failure_far_into_a_line_is_shown_in_a_window() {
    let (x, y) = ("x".repeat(1000), "y".repeat(1000));
    let out = early(&format!("{x} error TS2322: wrong type {y}"));
    let line = out.lines().next().unwrap();
    assert!(line.starts_with("…x") && line.ends_with("y…"), "{line}");
    assert!(line.contains("x error TS2322: wrong type y"), "{line}");
    assert_eq!(line.chars().count(), 300, "{line}");

    let out = early(&format!("{}{} FAIL at the end", "ç".repeat(1000), x));
    let line = out.lines().next().unwrap();
    assert!(line.starts_with("…x"), "{line}");
    assert!(line.ends_with("x FAIL at the end"), "{line}");
    assert!(line.chars().count() <= 300, "{line}");

    // In the visible part, the start of the line prints as before.
    let out = early(&format!("error: {x} FAIL"));
    assert_eq!(
        out.lines().next().unwrap(),
        format!("error: {}", &x[..293]),
        "{out}"
    );

    // A harmless phrase elsewhere in a long line hides nothing, in a short one it still does.
    let gap = "x ".repeat(400);
    let out = early(&format!("0 errors so far {gap}upload failure here"));
    assert!(out.contains("x upload failure here\n"), "{out}");
    let out = early(&format!("upload failure here {gap}0 errors so far"));
    assert!(out.starts_with("upload failure here x"), "{out}");
    no_hit(&format!("0 errors so far {gap}error handling is on"));
    no_hit("0 errors so far, upload failure here");
    no_hit(&format!("✓ {gap} handles error: broken"));
}

#[test]
fn all_of_a_very_long_line_is_checked() {
    let (a, b) = ("a".repeat(20_000), "b".repeat(20_000));
    let out = early(&format!("{a} error TS1: kept {}", &b[..1000]));
    assert!(out.contains("a error TS1: kept b"), "{out}");
    let out = early(&format!("{a} error TS1: in the middle {b} FAIL last"));
    let mut lines = out.lines();
    let line = lines.next().unwrap();
    assert!(line.contains("a error TS1: in the middle b"), "{line}");
    let line = lines.next().unwrap();
    assert!(line.starts_with("…b"), "{line}");
    assert!(line.ends_with("b FAIL last"), "{line}");
    // The place where the line is cut does not count as the start of a line.
    let cut = "fatal: cut".to_owned() + &"b".repeat(17 * 1024 - 11);
    no_hit(&format!("{a}{cut}"));
}

#[test]
fn the_last_lines_stay_as_they_are() {
    for log in [
        "\u{1b}[31mFAIL\u{1b}[0m near\n",
        "FAIL near\r100%\n",
        "error: near\r\nnext\r\n",
    ] {
        assert_eq!(shown(log), log);
    }
    // What their first 200 characters lack is added above them.
    let x = "x".repeat(250);
    assert_eq!(
        shown(&format!("start\n{x} FAIL far\nend\n")),
        format!("{x} FAIL far\n… last lines:\nstart\n{}\nend\n", &x[..200])
    );
    assert_eq!(
        shown(&format!("{x}\rerror: later\rdone\n")),
        format!("error: later\n… last lines:\n{}\n", &x[..200])
    );
    // It folds with earlier hits, and a visible hit is not counted again. Both folded hits
    // print, so no count is added.
    let steps: String = (0..20).map(|i| format!("step {i} done\n")).collect();
    let out = shown(&format!(
        "FAIL case 1\n{steps}FAIL case 2\n{x}\rFAIL case 3\n"
    ));
    assert!(out.starts_with("FAIL case 1\nstep 0 done\n"), "{out}");
    assert!(out.contains("…\nFAIL case 3\n… last lines:\n"), "{out}");
    assert_eq!(out.matches("FAIL case 2").count(), 1, "{out}");
}

// ------------------------------------------------------------------------------------- check

#[test]
fn an_unknown_check_lists_the_known_ones() {
    let (root, home) = (tempdir().unwrap(), tempdir().unwrap());
    let error = |names: &[String], args: &[&str]| {
        let checks: serde_json::Map<String, serde_json::Value> = names
            .iter()
            .map(|name| (name.clone(), serde_json::json!(["tool"])))
            .collect();
        let config = serde_json::json!({ "checks": checks });
        fs::write(root.path().join("bykit.json"), config.to_string()).unwrap();
        let output = bykit(root.path(), home.path())
            .env_remove("BYKIT_STATS")
            .arg("check")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        text(&output.stderr)
    };
    assert_eq!(
        error(&[], &[]),
        "unknown check: changed\nno checks are configured (`checks` in bykit.json)\n"
    );
    // A name that reads like another kind of error does not change the stats reason.
    let names = ["web", "full", "os error"].map(String::from);
    assert_eq!(
        error(&names, &["absent"]),
        "unknown check: absent\nchecks: full, os error, web\n"
    );
    let names: Vec<String> = (0..25).rev().map(|i| format!("c{i:02}")).collect();
    let first: Vec<String> = (0..20).map(|i| format!("c{i:02}")).collect();
    assert_eq!(
        error(&names, &["absent"]),
        format!(
            "unknown check: absent\nchecks: {} and 5 more\n",
            first.join(", ")
        )
    );
    let stats = fs::read_to_string(home.path().join("bykit/stats.jsonl")).unwrap();
    assert_eq!(stats.lines().count(), 3, "{stats}");
    for line in stats.lines() {
        let entry: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!(entry["reason"], "not_found", "{line}");
    }
}

// -------------------------------------------------------------------------------------- init

#[test]
fn init_refreshes_the_0_3_0_block_once() {
    let (root, home) = (tempdir().unwrap(), tempdir().unwrap());
    fs::create_dir(root.path().join(".git")).unwrap();
    let released = r#"Never write files with Python, Node or shell scripts or heredocs: they change line endings.
Edit with your own edit tool or `bykit edit`/`bykit replace`.
Use bykit for searches with many results (`find`), big files (`read`), JSON and locale keys
(`json`, `--has` checks keys across files), SQLite (`sql`), long command output (`run -- <cmd>`),
long diffs (`diff`), PNGs (`shot`), moving files (`mv`, `--refs` lists mentions of the old path)
and waiting for a port, URL or file (`wait`, not `sleep`).
Use `ask` for typed decisions only when the user says it is set up.
Read-only scripts only when no bykit command fits; name the gap in your report.
Output is paged: narrow by path first, then `--page N`; `--all` only when needed."#;
    // The block that the current version writes.
    let refreshed = r#"Never write files with Python, Node or shell scripts or heredocs: they change line endings.
Edit with your own edit tool or `bykit edit`/`bykit replace`. See `bykit edit -h` for patch examples.
Bykit first. Search with `bykit find -e PAT -- PATH` (-c counts matching lines). Read with `bykit read FILE`, `--outline` or `bykit read a.ts:40-90 b.ts:10-30`.
Orient with `map`, `symbol NAME`, `refs NAME`, `deps FILE`, `history FILE` or `diff`.
Start tests and builds with `bykit run -- CMD`. `bykit log` finds diagnostics in its saved `log:`.
Use `json` (`--has` for locale keys), `sql`, `http :PORT/path`, `env`, `shot`, `mv` (`--refs`) or `wait`.
Use `ask` only when the user says it is set up. See `bykit --help` for `batch`, `mcp` and other commands.
Narrow output or use `--page N`; pipes into `tail`, `head` or `grep` can hide the exit code. Use `--all` for complete output.
Read-only scripts only when no bykit command fits; name the gap."#;
    let (agents, claude) = (root.path().join("AGENTS.md"), root.path().join("CLAUDE.md"));
    let around = |block: &str| format!("Owner\n\n{block}\n\nTail\n").replace('\n', "\r\n");
    fs::write(&agents, around(released)).unwrap();
    // A block the user changed stays as it is.
    let custom = released.replace("not `sleep`).", "not `sleep`). Custom.");
    fs::write(&claude, &custom).unwrap();
    for _ in 0..2 {
        let output = bykit(root.path(), home.path())
            .arg("init")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(fs::read_to_string(&agents).unwrap(), around(refreshed));
        assert_eq!(fs::read_to_string(&claude).unwrap(), custom);
    }
    let spec = include_str!("../SPEC.md").replace("\r\n", "\n");
    assert!(spec.contains(&format!("```\n{refreshed}\n```")));
}
