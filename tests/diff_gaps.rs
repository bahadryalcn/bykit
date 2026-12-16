//! `bykit diff`: staged changes of `--file`, a row of the list as PATH, the `.git` check, the
//! merge base with `--staged`, renames with `--base --file`, the exit code of `merge-base`, the
//! several kinds of revision, type changes and submodules.
//!
//! Every git and bykit call ignores the user's and the system's git config and all `GIT_*`
//! variables (except the one a test sets for itself). The repositories never assume the name of
//! the default branch: the first one is always called `trunk`.
use std::{
    collections::HashMap,
    fs,
    path::Path,
    process::{Command, Output},
};
use tempfile::{tempdir, TempDir};

#[test]
fn a_row_of_the_list_needs_both_names() {
    let repo = Repo::new();
    repo.write("a.txt", "one\n");
    repo.write("b.txt", "one\n");
    repo.commit("first");
    repo.write("b.txt", "two\n");
    for row in ["a.txt -> ", " -> a.txt", " -> "] {
        repo.fails(&["--file", row], 2);
    }
}

#[test]
fn a_folder_with_one_new_file_is_not_that_file() {
    let repo = Repo::new();
    let text: String = (0..8).map(|i| format!("line {i}\n")).collect();
    repo.write("old.txt", text);
    repo.write("sub/keep.txt", "keep\n");
    repo.commit("first");
    repo.git(&["branch", "side"]);
    repo.git(&["mv", "old.txt", "sub/new.txt"]);
    repo.commit("rename");
    let folder = repo.show("", &["--base", "side", "--file", "sub"]);
    assert!(folder[0].starts_with("diff --git "), "{folder:?}");
    assert!(!folder.iter().any(|line| line.contains("old.txt")));
    let file = repo.show("", &["--base", "side", "--file", "sub/new.txt"]);
    assert!(
        file[0].starts_with("note: renamed from old.txt "),
        "{file:?}"
    );
    // From another folder, with a file that is named like its own folder.
    repo.git(&["mv", "sub/new.txt", "sub/sub"]);
    repo.write("work/keep.txt", "keep\n");
    repo.commit("rename again");
    let folder = repo.show("work", &["--base", "side", "--file", "sub"]);
    assert!(folder[0].starts_with("diff --git "), "{folder:?}");
    assert!(!folder.iter().any(|line| line.contains("old.txt")));
    let file = repo.show("work", &["--base", "side", "--file", "sub/sub"]);
    assert!(
        file[0].starts_with("note: renamed from old.txt "),
        "{file:?}"
    );
}

struct Repo {
    root: TempDir,
    home: TempDir,
}

#[test]
fn status_counts_staged_and_unstaged_changes_by_folder() {
    let repo = Repo::new();
    assert_eq!(
        repo.show("", &["--status"]),
        ["branch trunk (no commits) · no changes"]
    );
    repo.write("src/old name.txt", "rename only\n");
    repo.write("src/both.txt", "original\n");
    repo.write("elsewhere/unstaged.txt", "original\n");
    repo.write(".gitignore", "ignored/\n");
    repo.commit("base");
    repo.git(&["branch", "tracking"]);
    repo.write("root.txt", "new commit\n");
    repo.commit("ahead");
    repo.git(&["branch", "--set-upstream-to=tracking"]);

    repo.git(&["mv", "src/old name.txt", "src/new name.txt"]);
    repo.write("src/both.txt", "staged\n");
    repo.git(&["add", "--", "src/both.txt"]);
    // The ordinary HEAD-to-worktree diff cannot show that this file is staged.
    repo.write("src/both.txt", "original\n");
    repo.write("elsewhere/unstaged.txt", "working tree\n");
    repo.write("src/new.txt", "untracked\n");
    repo.write("ignored/hidden.txt", "ignored\n");

    assert_eq!(
        repo.show("", &["--status"]),
        [
            "branch trunk · ahead 1 · 2 staged · 2 unstaged · 1 untracked · 1 renamed",
            "elsewhere/ 1 unstaged",
            "src/ 2 staged · 1 unstaged · 1 untracked · 1 renamed",
            "rename: src/old name.txt -> src/new name.txt"
        ]
    );
    assert_eq!(
        repo.show("", &["--status", "elsewhere"]),
        [
            "branch trunk · ahead 1 · 1 unstaged",
            "elsewhere/ 1 unstaged"
        ]
    );
    assert_eq!(repo.git_processes("", &["--status"]), 1);
    repo.fails(&["--status", "--staged"], 2);
}

#[test]
fn status_labels_a_detached_head_and_keeps_clean_counts() {
    let repo = Repo::new();
    repo.write("a", "base\n");
    repo.commit("base");
    let id = repo.out(&["rev-parse", "HEAD"]);
    repo.git(&["checkout", "-q", "--detach"]);
    assert_eq!(
        repo.show("", &["--status"]),
        [format!("detached HEAD {} · no changes", &id[..12])]
    );
}

impl Repo {
    /// A repository without commits whose first branch is `trunk`.
    fn new() -> Self {
        let repo = Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
        };
        fs::write(repo.home.path().join("empty.gitconfig"), "").unwrap();
        repo.git(&["init", "-q"]);
        repo.git(&["symbolic-ref", "HEAD", "refs/heads/trunk"]);
        for (key, value) in [
            ("user.name", "Test"),
            ("user.email", "test@example.invalid"),
            ("commit.gpgsign", "false"),
            ("tag.gpgsign", "false"),
            ("core.autocrlf", "false"),
            ("core.safecrlf", "false"),
        ] {
            repo.git(&["config", key, value]);
        }
        repo
    }

    fn path(&self) -> &Path {
        self.root.path()
    }

    fn write(&self, name: &str, data: impl AsRef<[u8]>) {
        let path = self.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }

    /// Adds `more` to the end of a file.
    fn append(&self, name: &str, more: &str) {
        let mut data = fs::read(self.path().join(name)).unwrap();
        data.extend_from_slice(more.as_bytes());
        self.write(name, data);
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-qm", message]);
    }

    fn isolate(&self, command: &mut Command) {
        let home = self.home.path();
        for (key, _) in std::env::vars_os() {
            if key.to_string_lossy().to_uppercase().starts_with("GIT_") {
                command.env_remove(key);
            }
        }
        let config = home.join("empty.gitconfig");
        command
            .current_dir(self.path())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_SYSTEM", &config)
            .env("GIT_CONFIG_GLOBAL", &config)
            // A repository above the temp folder must not be found.
            .env("GIT_CEILING_DIRECTORIES", self.path().parent().unwrap())
            .env("LC_ALL", "C")
            .env("LANGUAGE", "C")
            .env("BYKIT_STATS", "off")
            .env("APPDATA", home)
            .env("LOCALAPPDATA", home)
            .env("XDG_STATE_HOME", home)
            .env("XDG_CONFIG_HOME", home)
            .env("HOME", home);
    }

    /// Runs git, which must succeed, and returns its output without the final line break.
    fn out(&self, args: &[&str]) -> String {
        let mut command = Command::new("git");
        self.isolate(&mut command);
        let output = command.args(args).output().unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout)
            .unwrap()
            .trim_end()
            .to_owned()
    }

    fn git(&self, args: &[&str]) {
        self.out(args);
    }

    /// `bykit diff ARGS`, started in `dir` (a path below the repository root; empty for the root).
    fn command(&self, dir: &str, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bykit"));
        self.isolate(&mut command);
        command.current_dir(self.path().join(dir));
        command.arg("diff").args(args);
        command
    }

    /// The first line of the list: the merge base of `rev` and HEAD, as git finds it.
    fn base_line(&self, rev: &str) -> String {
        let id = self.out(&["merge-base", rev, "HEAD"]);
        format!("base: {} (merge base of {rev} and HEAD)", &id[..8])
    }

    /// What `bykit diff ARGS` prints in `dir`, which must succeed, without the `index` lines.
    fn show(&self, dir: &str, args: &[&str]) -> Vec<String> {
        let output = self.command(dir, args).output().unwrap();
        lines(&output, dir, args)
    }

    /// `bykit diff ARGS` must fail with `code` and nothing on stdout; returns the error text.
    fn fails(&self, args: &[&str], code: i32) -> String {
        let output = self.command("", args).output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(code),
            "diff {args:?}: {output:?}"
        );
        assert!(output.stdout.is_empty(), "diff {args:?}: {output:?}");
        String::from_utf8_lossy(&output.stderr)
            .trim_end()
            .to_owned()
    }

    /// How many git processes `bykit diff ARGS` starts in `dir`, as git's own trace counts them.
    fn git_processes(&self, dir: &str, args: &[&str]) -> usize {
        let trace = self.home.path().join("trace.txt");
        let _ = fs::remove_file(&trace);
        let mut command = self.command(dir, args);
        command.env("GIT_TRACE", &trace);
        command.output().unwrap();
        let text = fs::read_to_string(&trace).unwrap_or_default();
        text.lines()
            .filter(|line| line.contains("trace: built-in: git"))
            .count()
    }
}

#[test]
fn diff_does_not_start_the_repository_fsmonitor() {
    let repo = Repo::new();
    repo.write("file.txt", "before\n");
    repo.commit("initial");
    repo.write("file.txt", "after\n");
    let hook = repo.path().join(".git/fsmonitor-fixture");
    fs::write(&hook, "#!/bin/sh\nprintf called > fsmonitor-ran\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }
    repo.git(&["config", "core.fsmonitor", ".git/fsmonitor-fixture"]);
    let output = repo.command("", &["--file", "file.txt"]).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("+after"));
    assert!(repo.show("", &["--status"])[0].contains("1 unstaged"));
    assert!(!repo.path().join("fsmonitor-ran").exists());
}

fn lines(output: &Output, dir: &str, args: &[&str]) -> Vec<String> {
    assert_eq!(
        output.status.code(),
        Some(0),
        "diff {args:?} in {dir:?}: {output:?}"
    );
    assert!(
        output.stderr.is_empty(),
        "diff {args:?} in {dir:?}: {output:?}"
    );
    String::from_utf8(output.stdout.clone())
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with("index "))
        .map(String::from)
        .collect()
}

fn strings(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| String::from(*line)).collect()
}

/// Text that looks like no other file's, so git never pairs two files as a rename by accident.
fn body(name: &str) -> String {
    (1..=8)
        .map(|line| format!("{name} has its own line {line}\n"))
        .collect()
}

/// Text that shares nothing with `body`, so git does not see a rename in it.
fn unrelated() -> String {
    (1..=8)
        .map(|line| format!("zz{line} qqqq wwww eeee {line}\n"))
        .collect()
}

fn has(all: &[String], line: &str) -> bool {
    all.iter().any(|one| one == line)
}

/// `trunk` has moved on after `feature` started, and `feature` has committed, staged, unstaged
/// and untracked changes. Only trunk changed `side.txt` and added `trunk_only.txt`.
fn diverged() -> Repo {
    let repo = Repo::new();
    for name in ["a.txt", "b.txt", "side.txt", "keep.txt"] {
        repo.write(name, body(name));
    }
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "feature"]);
    repo.append("a.txt", "feature 1\nfeature 2\n");
    repo.write("c.txt", "1\n2\n3\n");
    repo.commit("feature work");
    repo.git(&["checkout", "-q", "trunk"]);
    repo.append("side.txt", "trunk only\n");
    repo.write("trunk_only.txt", "x\n");
    repo.commit("trunk work");
    repo.git(&["checkout", "-q", "feature"]);
    repo.append("b.txt", "staged\n");
    repo.git(&["add", "b.txt"]);
    repo.append("a.txt", "unstaged\n");
    repo.write("new.txt", "new\n");
    repo
}

// ------------------------------------------------------------------ G48: the exit code of git

#[test]
fn a_warning_from_git_does_not_hide_no_common_ancestor() {
    let repo = diverged();
    let tree = repo.out(&["rev-parse", "HEAD^{tree}"]);
    let lone = repo.out(&["commit-tree", "-m", "lone", tree.as_str()]);
    repo.git(&["branch", "lone", lone.as_str()]);
    for args in [
        &["--base", "lone"][..],
        &["--base", "lone", "--file", "a.txt"],
        &["--base", "lone", "--staged"],
    ] {
        // Git then writes a line to its error stream for every call, as a warning does.
        let mut command = repo.command("", args);
        command.env("GIT_TRACE", "1");
        let output = command.output().unwrap();
        assert_eq!(output.status.code(), Some(2), "diff {args:?}: {output:?}");
        assert!(output.stdout.is_empty(), "diff {args:?}: {output:?}");
        let text = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            text.trim_end(),
            "error: no common ancestor of lone and HEAD",
            "{args:?}"
        );
    }
}

// ----------------------------------------------------------- G40: staged changes of --file

#[test]
fn a_file_with_only_staged_changes_shows_them_without_staged() {
    let repo = diverged();
    fs::create_dir_all(repo.path().join("sub")).unwrap();
    for dir in ["", "sub"] {
        let plain = repo.show(dir, &["--file", "b.txt"]);
        assert_eq!(plain[0], "diff --git a/b.txt b/b.txt", "{dir:?}");
        assert!(has(&plain, "+staged"), "{dir:?}: {plain:?}");
        assert_eq!(
            plain,
            repo.show(dir, &["--staged", "--file", "b.txt"]),
            "{dir:?}"
        );
    }
    // A file with unstaged changes still shows those.
    let all = repo.show("", &["--file", "a.txt"]);
    assert!(has(&all, "+unstaged"), "{all:?}");
    assert!(!has(&all, "+feature 1"), "{all:?}");
    // A file without any change is still `no changes`.
    for dir in ["", "sub"] {
        assert_eq!(
            repo.show(dir, &["--file", "keep.txt"]),
            strings(&["no changes"])
        );
    }
}

/// The note and the first header, without which a diff must not start.
fn both(path: &str, real: &str) -> Vec<String> {
    let note =
        "also has staged changes (--staged: only those, --base HEAD: all changes since HEAD)";
    vec![
        format!("note: {path} {note}"),
        format!("diff --git a/{real} b/{real}"),
    ]
}

#[test]
fn an_unstaged_diff_says_that_there_are_staged_changes_too() {
    let repo = Repo::new();
    // Before the first commit, `--base HEAD` would fail.
    repo.write("a.txt", "a = 22\n");
    repo.git(&["add", "a.txt"]);
    repo.write("a.txt", "a = 333\n");
    let first = repo.show("", &["--file", "a.txt"]);
    assert_eq!(
        first[0],
        "note: a.txt also has staged changes (--staged: only those)"
    );
    repo.write("a.txt", "a = 1\n");
    repo.write("sub/b.txt", body("b"));
    repo.write("sub/a.txt", body("a"));
    repo.commit("base");
    let plain = |dir: &str, file: &str| repo.show(dir, &["--file", file]);

    repo.write("a.txt", "a = 22\n");
    assert_eq!(plain("", "a.txt")[0], "diff --git a/a.txt b/a.txt");
    repo.git(&["add", "a.txt"]);
    assert_eq!(plain("", "a.txt")[0], "diff --git a/a.txt b/a.txt");
    repo.write("a.txt", "a = 333\n");
    let all = plain("", "a.txt");
    assert_eq!(all[..2], both("a.txt", "a.txt"));
    for (args, old, new) in [
        (&["--file", "a.txt"][..], "-a = 22", "+a = 333"),
        (&["--staged", "--file", "a.txt"], "-a = 1", "+a = 22"),
        (&["--base", "HEAD", "--file", "a.txt"], "-a = 1", "+a = 333"),
    ] {
        let all = repo.show("", args);
        assert!(has(&all, old) && has(&all, new), "{args:?}: {all:?}");
        let notes = all.iter().filter(|line| line.starts_with("note: "));
        assert_eq!(notes.count(), usize::from(args.len() == 2), "{args:?}");
    }

    // The file at the root, read from another folder, and a folder.
    repo.append("sub/b.txt", "staged\n");
    repo.git(&["add", "sub/b.txt"]);
    repo.append("sub/b.txt", "unstaged\n");
    let path = "sub/b.txt";
    assert_eq!(plain("sub", path)[..2], both(path, path));
    assert_eq!(plain("", "sub")[..2], both("sub", path));
    assert_eq!(plain("sub", "b.txt")[..2], both("b.txt", path));
    // Only the other file with this name has staged changes.
    repo.append("sub/a.txt", "unstaged\n");
    let all = plain("sub", "./a.txt");
    assert_eq!(all[0], "diff --git a/sub/a.txt b/sub/a.txt");
    let all = plain("sub", "a.txt");
    assert!(all[0].contains("at the repository root has changes"));
    assert_eq!(all[1], "diff --git a/sub/a.txt b/sub/a.txt");
}

#[test]
fn a_conflict_is_no_staged_change() {
    let repo = Repo::new();
    repo.write("a.txt", "base\n");
    repo.write("sub/keep.txt", "keep\n");
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "side"]);
    repo.write("a.txt", "side\n");
    repo.commit("side");
    repo.git(&["checkout", "-q", "trunk"]);
    repo.write("a.txt", "trunk\n");
    repo.commit("trunk");
    let mut merge = Command::new("git");
    merge.args(["merge", "-q", "side"]);
    repo.isolate(&mut merge);
    assert!(!merge.output().unwrap().status.success());
    assert_eq!(
        repo.show("", &["--status"]),
        [
            "branch trunk · 1 conflicted",
            ". 1 conflicted",
            "conflict: a.txt"
        ]
    );
    for dir in ["", "sub"] {
        let all = repo.show(dir, &["--file", "a.txt"]);
        assert_eq!(all[0], "diff --cc a.txt", "{dir:?}: {all:?}");
    }
}

#[test]
fn a_directory_with_a_staged_deletion() {
    let repo = Repo::new();
    for name in ["d/a.txt", "d/b.txt", "e/c.txt"] {
        repo.write(name, body(name));
    }
    repo.commit("base");
    repo.git(&["rm", "-q", "d/a.txt"]);
    let at_root = repo.show("", &["--file", "d"]);
    assert_eq!(
        at_root[..2],
        strings(&["diff --git a/d/a.txt b/d/a.txt", "deleted file mode 100644"])
    );
    // The same from another folder, where the path starts at the repository root.
    assert_eq!(repo.show("e", &["--file", "d"]), at_root);
    assert_eq!(repo.show("", &["--staged", "--file", "d"]), at_root);
    // A directory without changes.
    assert_eq!(repo.show("", &["--file", "e"]), strings(&["no changes"]));
    // A staged deletion of a file is shown as before.
    assert_eq!(repo.show("", &["--file", "d/a.txt"])[..2], at_root[..2]);
}

#[test]
fn a_row_of_the_list_is_a_path() {
    let repo = Repo::new();
    for name in ["old name.txt", "keep.txt", "sub/other.txt"] {
        repo.write(name, body(name));
    }
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "feature"]);
    repo.git(&["mv", "old name.txt", "new name.txt"]);
    let list = repo.show("", &[]);
    assert_eq!(
        list,
        strings(&["old name.txt -> new name.txt R +0 -0", "untracked: 0"])
    );
    let row = "old name.txt -> new name.txt";
    let rename = repo.show("", &["--file", row]);
    assert_eq!(rename[0], "diff --git a/old name.txt b/new name.txt");
    assert!(has(&rename, "similarity index 100%"), "{rename:?}");
    assert!(has(&rename, "rename from old name.txt"), "{rename:?}");
    assert!(has(&rename, "rename to new name.txt"), "{rename:?}");
    // With --staged it is the same diff, and a folder below the root reads the row from the root.
    assert_eq!(repo.show("", &["--staged", "--file", row]), rename);
    assert_eq!(repo.show("sub", &["--file", row]), rename);
    assert_eq!(repo.show("sub", &["--staged", "--file", row]), rename);
    // An edit that is not staged is part of it: the row stands for the file as the list counts it.
    repo.append("new name.txt", "unstaged\n");
    let edited = repo.show("", &["--file", row]);
    assert!(has(&edited, "rename from old name.txt"), "{edited:?}");
    assert!(has(&edited, "+unstaged"), "{edited:?}");
    let staged = repo.show("", &["--staged", "--file", row]);
    assert!(has(&staged, "rename from old name.txt"), "{staged:?}");
    assert!(!has(&staged, "+unstaged"), "{staged:?}");
    // With --base, after the rename is committed.
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-qm", "rename"]);
    let list = repo.show("", &["--base", "trunk"]);
    assert_eq!(list[1], "old name.txt -> new name.txt R +1 -0", "{list:?}");
    for dir in ["", "sub"] {
        let all = repo.show(dir, &["--base", "trunk", "--file", row]);
        assert_eq!(
            all[0], "diff --git a/old name.txt b/new name.txt",
            "{dir:?}"
        );
        assert!(has(&all, "rename to new name.txt"), "{all:?}");
        let all = repo.show(dir, &["--base", "trunk", "--staged", "--file", row]);
        assert!(has(&all, "rename to new name.txt"), "{all:?}");
    }
    // A row of files that are not renamed is an unknown file.
    for dir in ["", "sub"] {
        let output = repo
            .command(dir, &["--file", "keep.txt -> sub/other.txt"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stderr).trim_end(),
            "error: file not found in this Git repository: keep.txt -> sub/other.txt"
        );
    }
}

/// A file name cannot hold `>` on Windows.
#[cfg(unix)]
#[test]
fn a_real_file_named_like_a_row_comes_first() {
    let repo = Repo::new();
    for name in ["a", "b", "a -> b"] {
        repo.write(name, body(name));
    }
    repo.commit("base");
    for name in ["a", "b", "a -> b"] {
        repo.append(name, "changed\n");
    }
    for dir in ["", "sub"] {
        fs::create_dir_all(repo.path().join(dir)).unwrap();
        let all = repo.show(dir, &["--file", "a -> b"]);
        // From a folder below the root, the file at the root is read from there.
        assert_eq!(all[0], "diff --git a/a -> b b/a -> b", "{dir:?}");
        assert_eq!(
            all.iter()
                .filter(|line| line.starts_with("diff --git "))
                .count(),
            1,
            "{dir:?}: {all:?}"
        );
    }
}

// ------------------------------------------------------------------- G41: the .git check

#[test]
fn an_empty_or_old_git_folder_below_the_root_does_not_turn_off_paths_from_the_root() {
    let repo = Repo::new();
    repo.write("top.txt", "1\n2\n3\n");
    repo.write("sub/inner.txt", "a\nb\n");
    repo.commit("base");
    repo.write("top.txt", "1\ntwo\n3\n");
    let expected = strings(&[
        "diff --git a/top.txt b/top.txt",
        "--- a/top.txt",
        "+++ b/top.txt",
        "@@ -1,3 +1,3 @@",
        " 1",
        "-2",
        "+two",
        " 3",
    ]);
    assert_eq!(repo.show("sub", &["--file", "top.txt"]), expected);
    let old = repo.path().join("sub/.git");
    // Git skips these as it goes up to the repository above.
    fs::create_dir_all(&old).unwrap();
    assert_eq!(repo.show("sub", &["--file", "top.txt"]), expected);
    fs::write(old.join("config"), "[core]\n").unwrap();
    assert_eq!(repo.show("sub", &["--file", "top.txt"]), expected);
}

#[test]
fn the_number_of_git_processes_of_a_file_lookup() {
    let repo = Repo::new();
    repo.write("top.txt", "1\n2\n3\n");
    repo.write("sub/inner.txt", "a\nb\n");
    repo.commit("base");
    repo.write("top.txt", "1\ntwo\n3\n");
    // At the root with a clean index, an unstaged file diff proves HEAD == index locally and
    // skips the parallel `git diff --cached` process.
    assert_eq!(repo.git_processes("", &["--file", "top.txt"]), 1);
    // Clean-index `--staged` skips `git diff --cached` and only counts untracked files.
    assert_eq!(repo.git_processes("", &["--staged"]), 1);
    // The diff, what is staged, and what git knows.
    assert!(repo.git_processes("", &["--file", "absent.txt"]) <= 3);
    assert!(repo.git_processes("", &["--file", "sub/inner.txt"]) <= 3);
    // Below the root, both diffs, one probe for what is staged at both places, and what git knows
    // at both places.
    assert!(repo.git_processes("sub", &["--file", "absent.txt"]) <= 5);
    assert!(repo.git_processes("sub", &["--file", "inner.txt"]) <= 4);
    assert!(repo.git_processes("sub", &["--file", "top.txt"]) <= 4);
    // With --staged nothing staged is looked up.
    assert!(repo.git_processes("", &["--staged", "--file", "absent.txt"]) <= 2);
    assert!(repo.git_processes("sub", &["--staged", "--file", "absent.txt"]) <= 4);
}

// ------------------------------------------------------------ G44: several merge bases

#[test]
fn the_base_line_counts_the_merge_bases_and_a_single_one_stays_plain() {
    let repo = Repo::new();
    repo.write("c0.txt", body("c0.txt"));
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "left"]);
    repo.write("left.txt", body("left.txt"));
    repo.commit("left");
    let left = repo.out(&["rev-parse", "HEAD"]);
    repo.git(&["checkout", "-q", "-b", "right", "trunk"]);
    repo.write("right.txt", body("right.txt"));
    repo.commit("right");
    let right = repo.out(&["rev-parse", "HEAD"]);
    // One merge base: the line is the plain one.
    let single = repo.show("", &["--base", "left"]);
    assert_eq!(single[0], repo.base_line("left"));
    repo.git(&["merge", "-q", "--no-edit", left.as_str()]);
    repo.git(&["checkout", "-q", "left"]);
    repo.git(&["merge", "-q", "--no-edit", right.as_str()]);
    repo.git(&["checkout", "-q", "right"]);
    let all = repo.out(&["merge-base", "--all", "left", "HEAD"]);
    assert_eq!(all.lines().count(), 2, "{all}");
    // The base that is used is the one that `git merge-base` prints.
    let plain = repo.out(&["merge-base", "left", "HEAD"]);
    assert_eq!(all.lines().next(), Some(plain.as_str()));
    let all = repo.show("", &["--base", "left"]);
    assert_eq!(
        all[0],
        format!(
            "base: {} (merge base of left and HEAD; the first of 2 merge bases)",
            &plain[..8]
        )
    );
}

// ------------------------------------------------------------- G46: --base with --staged

#[test]
fn base_with_staged_lists_the_index_against_the_merge_base() {
    let repo = diverged();
    let mut expected = vec![repo.base_line("trunk")];
    expected.extend(strings(&[
        "a.txt +2 -0, b.txt +1 -0, c.txt A +3 -0",
        "untracked: 1",
    ]));
    assert_eq!(repo.show("", &["--base", "trunk", "--staged"]), expected);
    // A deletion in the index is listed, one in the working tree only is not.
    repo.git(&["rm", "-q", "keep.txt"]);
    fs::remove_file(repo.path().join("side.txt")).unwrap();
    let mut expected = vec![repo.base_line("trunk")];
    expected.extend(strings(&[
        "a.txt +2 -0, b.txt +1 -0, c.txt A +3 -0, keep.txt D +0 -8",
        "untracked: 1",
    ]));
    assert_eq!(repo.show("", &["--base", "trunk", "--staged"]), expected);
    // Against the working tree, both deletions are there.
    let tree = repo.show("", &["--base", "trunk"]);
    assert!(tree[1].contains("keep.txt D +0 -8"), "{tree:?}");
    assert!(tree[1].contains("side.txt D +0 -8"), "{tree:?}");
    // Paths filter the rows and the untracked count.
    let mut expected = vec![repo.base_line("trunk")];
    expected.extend(strings(&["c.txt A +3 -0", "untracked: 0"]));
    assert_eq!(
        repo.show("", &["--base", "trunk", "--staged", "c.txt"]),
        expected
    );
    // The summary of a list, and JSON.
    let output = repo
        .command("", &["--base", "trunk", "--staged", "--json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(value["output"]
        .as_str()
        .unwrap()
        .contains("keep.txt D +0 -8"));
}

#[test]
fn base_with_staged_and_file() {
    let repo = diverged();
    repo.git(&["rm", "-q", "keep.txt"]);
    fs::remove_file(repo.path().join("side.txt")).unwrap();
    // The unstaged line is not in the index.
    let all = repo.show("", &["--base", "trunk", "--staged", "--file", "a.txt"]);
    assert!(has(&all, "+feature 2"), "{all:?}");
    assert!(!has(&all, "+unstaged"), "{all:?}");
    let all = repo.show("", &["--base", "trunk", "--staged", "--file", "keep.txt"]);
    assert_eq!(all[1], "deleted file mode 100644", "{all:?}");
    // Deleted in the working tree only: the index still holds it, unchanged since the base.
    assert_eq!(
        repo.show("", &["--base", "trunk", "--staged", "--file", "side.txt"]),
        strings(&["no changes"])
    );
    let all = repo.show("", &["--base", "trunk", "--file", "side.txt"]);
    assert_eq!(all[1], "deleted file mode 100644", "{all:?}");
    assert_eq!(
        repo.show("", &["--base", "trunk", "--staged", "--file", "new.txt"]),
        strings(&["untracked file, no diff: new.txt"])
    );
    let text = repo.fails(
        &["--base", "trunk", "--staged", "--file", "trunk_only.txt"],
        2,
    );
    assert_eq!(
        text,
        "error: file not found in this Git repository: trunk_only.txt"
    );
}

#[test]
fn base_with_staged_marks_conflicts() {
    let repo = Repo::new();
    repo.write("a.txt", body("a"));
    repo.commit("first");
    repo.git(&["checkout", "-q", "-b", "side"]);
    repo.append("a.txt", "side\n");
    repo.write("both.txt", body("side"));
    repo.commit("side");
    repo.git(&["checkout", "-q", "trunk"]);
    repo.append("a.txt", "trunk\n");
    repo.write("both.txt", body("trunk"));
    repo.commit("trunk");
    let mut merge = Command::new("git");
    repo.isolate(&mut merge);
    let merge = merge.args(["merge", "-q", "side"]).output().unwrap();
    assert!(!merge.status.success(), "{merge:?}");
    let all = repo.show("", &["--base", "side", "--staged"]);
    assert_eq!(all[0], repo.base_line("side"));
    assert!(all[1].starts_with("a.txt U +"), "{all:?}");
    assert!(all[1].contains(", both.txt U +"), "{all:?}");
    assert_eq!(all.last().unwrap(), "untracked: 0");
}

// --------------------------------------------------------------- G45: renames with --base

fn renamed() -> Repo {
    let repo = Repo::new();
    for name in ["old name.txt", "keep.txt", "sub/old.txt"] {
        repo.write(name, body(name));
    }
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "feature"]);
    repo.git(&["mv", "old name.txt", "new name.txt"]);
    repo.git(&["mv", "sub/old.txt", "sub/new.txt"]);
    repo.append("new name.txt", "extra\n");
    repo.git(&["add", "-A"]);
    repo
}

#[test]
fn a_new_file_that_is_a_rename_is_shown_as_one() {
    let repo = renamed();
    let described = repo.base_line("trunk")["base: ".len()..].to_owned();
    // Staged and not committed; the same text with and without --staged.
    let args = ["--base", "trunk", "--file", "new name.txt"];
    let all = repo.show("", &args);
    assert_eq!(
        all[0],
        format!("note: renamed from old name.txt since the base {described}")
    );
    assert_eq!(all[1], "diff --git a/old name.txt b/new name.txt");
    assert!(all[2].starts_with("similarity index "), "{all:?}");
    assert!(has(&all, "rename from old name.txt"), "{all:?}");
    assert!(has(&all, "rename to new name.txt"), "{all:?}");
    assert!(has(&all, "+extra"), "{all:?}");
    let staged = ["--base", "trunk", "--staged", "--file", "new name.txt"];
    assert_eq!(repo.show("", &staged), all);
    // Committed, and read from a folder below the root: the old name is named from the root.
    repo.commit("renames");
    assert_eq!(repo.show("", &args), all);
    let all = repo.show("sub", &["--base", "trunk", "--file", "new.txt"]);
    assert_eq!(
        all[0],
        format!("note: renamed from sub/old.txt since the base {described}")
    );
    assert_eq!(all[1], "diff --git a/sub/old.txt b/sub/new.txt");
    // The old name alone is a deletion.
    let all = repo.show("", &["--base", "trunk", "--file", "old name.txt"]);
    assert_eq!(all[0], "diff --git a/old name.txt b/old name.txt");
    assert_eq!(all[1], "deleted file mode 100644");
}

#[test]
fn a_new_file_that_is_no_detected_rename_stays_new() {
    let repo = Repo::new();
    repo.write("old.txt", body("old.txt"));
    repo.write("keep.txt", body("keep.txt"));
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "feature"]);
    // Nothing of the old file is left, so this is not a rename; and a copy is not looked for.
    fs::remove_file(repo.path().join("old.txt")).unwrap();
    repo.write("new.txt", unrelated());
    repo.write("copy.txt", body("keep.txt"));
    repo.commit("work");
    for name in ["new.txt", "copy.txt"] {
        let all = repo.show("", &["--base", "trunk", "--file", name]);
        assert_eq!(all[0], format!("diff --git a/{name} b/{name}"), "{all:?}");
        assert_eq!(all[1], "new file mode 100644", "{all:?}");
        assert!(
            !all.iter()
                .any(|line| line.starts_with("note:") || line.contains("rename")),
            "{all:?}"
        );
    }
}

// --------------------------------------------------------------------- G47: the revision

#[test]
fn an_ambiguous_short_id_is_told_from_an_unknown_one() {
    let repo = diverged();
    // Blobs whose IDs start alike, so that git cannot tell which one is meant.
    let names: Vec<String> = (0..2000).map(|index| format!("o/{index}")).collect();
    for name in &names {
        repo.write(name, format!("blob {name}\n"));
    }
    let mut args = vec!["hash-object"];
    args.extend(names.iter().map(String::as_str));
    let ids = repo.out(&args);
    let mut seen: HashMap<&str, usize> = HashMap::new();
    let mut pair = None;
    for (index, id) in ids.lines().enumerate() {
        if let Some(&earlier) = seen.get(&id[..4]) {
            pair = Some((earlier, index));
            break;
        }
        seen.insert(&id[..4], index);
    }
    let (first, second) = pair.expect("2000 blobs have two IDs that start alike");
    repo.git(&[
        "hash-object",
        "-w",
        names[first].as_str(),
        names[second].as_str(),
    ]);
    fs::remove_dir_all(repo.path().join("o")).unwrap();
    let prefix = ids.lines().nth(first).unwrap()[..4].to_owned();
    let option = format!("--disambiguate={prefix}");
    let matches = repo.out(&["rev-parse", option.as_str()]).lines().count();
    assert!(matches >= 2, "{prefix}");
    for args in [
        &["--base", prefix.as_str()][..],
        &["--base", prefix.as_str(), "--file", "a.txt"],
    ] {
        let text = repo.fails(args, 2);
        assert_eq!(
            text,
            format!("error: ambiguous short ID: {prefix} matches {matches} objects"),
            "{args:?}"
        );
    }
    // An ID that matches nothing is unknown, whatever its length.
    for unknown in ["eeeeeeee", "eeee"] {
        let text = repo.fails(&["--base", unknown], 2);
        assert_eq!(
            text,
            format!("error: unknown or ambiguous revision: {unknown}")
        );
    }
}

#[test]
fn a_search_for_a_commit_message_is_a_revision() {
    let repo = diverged();
    let mut expected = vec![repo.base_line(":/trunk work")];
    expected.extend(strings(&[
        "a.txt +3 -0, b.txt +1 -0, c.txt A +3 -0",
        "untracked: 1",
    ]));
    assert_eq!(repo.show("", &["--base", ":/trunk work"]), expected);
    let all = repo.show("", &["--base", ":/trunk work", "--file", "c.txt"]);
    assert_eq!(all[0], "diff --git a/c.txt b/c.txt");
    // Nothing found is unknown, and is no commit of another kind.
    let text = repo.fails(&["--base", ":/no such message"], 2);
    assert_eq!(
        text,
        "error: unknown or ambiguous revision: :/no such message"
    );
}

#[test]
fn a_path_in_a_revision_is_never_read_as_a_commit() {
    let repo = diverged();
    // A file whose name is the name of another file with `^{commit}` after it.
    let other = repo.home.path().join("other.txt");
    fs::write(&other, "other\n").unwrap();
    let blob = repo.out(&["hash-object", "-w", other.to_str().unwrap()]);
    let entry = format!("100644,{blob},keep.txt^{{commit}}");
    repo.git(&["update-index", "--add", "--cacheinfo", entry.as_str()]);
    repo.git(&["commit", "-qm", "odd name"]);
    for rev in [
        "HEAD:keep.txt",
        "HEAD:keep.txt^{commit}",
        ":keep.txt",
        ":0:keep.txt",
        "HEAD:",
    ] {
        for args in [
            &["--base", rev][..],
            &["--base", rev, "--file", "a.txt"],
            &["--base", rev, "--staged"],
        ] {
            let text = repo.fails(args, 2);
            assert_eq!(text, format!("error: {rev} is not a commit"), "{args:?}");
        }
    }
    let text = repo.fails(&["--base", "HEAD:no_such_file.txt"], 2);
    assert_eq!(
        text,
        "error: unknown or ambiguous revision: HEAD:no_such_file.txt"
    );
    // A colon inside braces is part of a pattern, not of a path.
    let text = repo.fails(&["--base", "HEAD^{/nothing: here}"], 2);
    assert_eq!(
        text,
        "error: unknown or ambiguous revision: HEAD^{/nothing: here}"
    );
}

#[test]
fn a_type_change_is_marked_t() {
    let repo = Repo::new();
    repo.write("link.txt", body("link.txt"));
    repo.write("plain.txt", body("plain.txt"));
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "feature"]);
    // A symbolic link, written to the index directly: no support of the file system is needed.
    let target = repo.home.path().join("target.txt");
    fs::write(&target, "plain.txt").unwrap();
    let blob = repo.out(&["hash-object", "-w", target.to_str().unwrap()]);
    let entry = format!("120000,{blob},link.txt");
    repo.git(&["update-index", "--add", "--cacheinfo", entry.as_str()]);
    repo.git(&["commit", "-qm", "link"]);
    let all = repo.show("", &["--base", "trunk", "--staged"]);
    assert_eq!(all.len(), 3, "{all:?}");
    assert!(all[1].starts_with("link.txt T +"), "{all:?}");
    assert_eq!(all[2], "untracked: 0");
    let all = repo.show("", &["--base", "trunk", "--staged", "--file", "link.txt"]);
    assert!(has(&all, "deleted file mode 100644"), "{all:?}");
    assert!(has(&all, "new file mode 120000"), "{all:?}");
}

#[cfg(unix)]
#[test]
fn a_file_replaced_by_a_symbolic_link() {
    let repo = Repo::new();
    repo.write("link.txt", body("link.txt"));
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "feature"]);
    fs::remove_file(repo.path().join("link.txt")).unwrap();
    std::os::unix::fs::symlink("elsewhere", repo.path().join("link.txt")).unwrap();
    repo.commit("link");
    let all = repo.show("", &["--base", "trunk"]);
    assert_eq!(all.len(), 3, "{all:?}");
    assert!(all[1].starts_with("link.txt T +"), "{all:?}");
    let all = repo.show("", &["--base", "trunk", "--file", "link.txt"]);
    assert!(has(&all, "new file mode 120000"), "{all:?}");
}

#[test]
fn a_submodule_entry() {
    let repo = Repo::new();
    repo.write("a.txt", body("a.txt"));
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "feature"]);
    // An entry of mode 160000, written to the index directly: no clone is needed. Its folder is
    // empty, as that of a submodule that is not checked out.
    let id = repo.out(&["rev-parse", "HEAD"]);
    let entry = format!("160000,{id},sub");
    repo.git(&["update-index", "--add", "--cacheinfo", entry.as_str()]);
    fs::create_dir_all(repo.path().join("sub")).unwrap();
    repo.git(&["commit", "-qm", "submodule"]);
    for staged in [false, true] {
        let mut args = vec!["--base", "trunk"];
        args.extend(staged.then_some("--staged"));
        let all = repo.show("", &args);
        assert_eq!(all.len(), 3, "{all:?}");
        assert!(all[1].starts_with("sub A +"), "{all:?}");
        assert_eq!(all[2], "untracked: 0");
        args.extend(["--file", "sub"]);
        let all = repo.show("", &args);
        assert!(has(&all, "new file mode 160000"), "{all:?}");
        assert!(has(&all, &format!("+Subproject commit {id}")), "{all:?}");
    }
}

#[test]
fn old_timestamps_do_not_decide_if_a_file_is_tracked_or_changed() {
    let repo = Repo::new();
    repo.write("clean", "base\n");
    repo.write("modified", "base\n");
    repo.write("both", "base\n");
    repo.commit("base");
    repo.write("both", "stage\n");
    repo.git(&["add", "both"]);
    repo.write("both", "work\n");
    repo.write("modified", "more text\n");
    repo.write("unknown", "new\n");
    for file in ["clean", "modified", "both", "unknown"] {
        fs::File::options()
            .write(true)
            .open(repo.path().join(file))
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000))
            .unwrap();
    }
    assert_eq!(
        repo.show("", &["--file", "clean"]),
        strings(&["no changes"])
    );
    assert_eq!(
        repo.show("", &["--file", "unknown"]),
        strings(&["untracked file, no diff: unknown"])
    );
    assert!(has(&repo.show("", &["--file", "modified"]), "+more text"));
    let both = repo.show("", &["--file", "both"]);
    assert!(both[0].contains("also has staged changes"));
    assert!(has(&both, "+work"));
    assert!(has(&both, "-stage"));
}

#[test]
fn reduced_git_processes_across_file_base_conflicts_and_range() {
    let repo = diverged();
    // Staged-only file at root: single parallel wave (diff + cached raw/patch), no 2nd cached call.
    repo.write("staged_only.txt", "before\n");
    repo.commit("add staged_only");
    repo.write("staged_only.txt", "after\n");
    repo.git(&["add", "staged_only.txt"]);
    assert_eq!(repo.git_processes("", &["--file", "staged_only.txt"]), 2);
    let plain = repo.show("", &["--file", "staged_only.txt"]);
    let staged = repo.show("", &["--staged", "--file", "staged_only.txt"]);
    assert_eq!(plain, staged);

    // Newly added file with both staged and unstaged changes after first commit: HEAD commit is
    // proven locally so no extra `rev-parse HEAD` process is needed.
    repo.write("added_both.txt", "staged\n");
    repo.git(&["add", "added_both.txt"]);
    repo.append("added_both.txt", "unstaged\n");
    assert_eq!(repo.git_processes("", &["--file", "added_both.txt"]), 2);
    let added = repo.show("", &["--file", "added_both.txt"]);
    assert_eq!(
        added[0],
        "note: added_both.txt also has staged changes (--staged: only those, --base HEAD: all changes since HEAD)"
    );

    // Subdirectory file lookups: combined ls-files + classified staged list cut serial waves.
    fs::create_dir_all(repo.path().join("sub")).unwrap();
    repo.write("sub/both.txt", "one\n");
    repo.commit("add sub/both");
    repo.append("sub/both.txt", "staged\n");
    repo.git(&["add", "sub/both.txt"]);
    repo.append("sub/both.txt", "unstaged\n");
    assert_eq!(repo.git_processes("sub", &["--file", "both.txt"]), 3);
    assert!(repo.git_processes("sub", &["--file", "a.txt"]) <= 4);
    assert!(repo.git_processes("sub", &["--file", "absent.txt"]) <= 4);
    assert!(repo.git_processes("sub", &["--staged", "--file", "absent.txt"]) <= 3);

    // `--base` merges rev-parse + merge-base into one Git process on the happy path.
    assert_eq!(repo.git_processes("", &["--base", "trunk"]), 3);
    assert_eq!(
        repo.git_processes("", &["--base", "trunk", "--file", "a.txt"]),
        2
    );

    // Range file lookup at root does not repeat the diff for `:(top,literal)`.
    assert_eq!(
        repo.git_processes("", &["HEAD~1..HEAD", "--file", "keep.txt"]),
        1
    );
    assert_eq!(
        repo.show("", &["HEAD~1..HEAD", "--file", "keep.txt"]),
        strings(&["no changes"])
    );
}

#[test]
fn staged_only_binary_deleted_and_empty_files_match_staged_flag() {
    let repo = Repo::new();
    repo.write("bin.dat", b"\0one\n");
    repo.write("del.txt", "gone\n");
    repo.commit("base");
    repo.write("bin.dat", b"\0two\n");
    repo.git(&["add", "bin.dat"]);
    repo.git(&["rm", "-q", "del.txt"]);
    repo.write("empty.txt", "");
    repo.git(&["add", "empty.txt"]);
    for name in ["bin.dat", "del.txt", "empty.txt"] {
        assert_eq!(
            repo.show("", &["--file", name]),
            repo.show("", &["--staged", "--file", name]),
            "{name}"
        );
        assert_eq!(repo.git_processes("", &["--file", name]), 2, "{name}");
    }
}

#[test]
fn subdir_known_priority_and_nested_same_name_folder() {
    let repo = Repo::new();
    repo.write("top.txt", "root\n");
    repo.write("only_top.txt", "root\n");
    repo.write("a/root_file.txt", "base\n");
    repo.write("a/a/inner.txt", "base\n");
    repo.commit("base");
    fs::create_dir_all(repo.path().join("sub")).unwrap();
    // Untracked local `sub/top.txt` must beat clean tracked root `top.txt`.
    repo.write("sub/top.txt", "local untracked\n");
    assert_eq!(
        repo.show("sub", &["--file", "top.txt"]),
        strings(&["untracked file, no diff: top.txt"])
    );
    // Absent local `sub/only_top.txt` falls back to clean tracked root `only_top.txt`.
    assert_eq!(
        repo.show("sub", &["--file", "only_top.txt"]),
        strings(&["no changes"])
    );
    // Absent local `sub/root_untracked.txt` falls back to untracked root `root_untracked.txt`.
    repo.write("root_untracked.txt", "root\n");
    assert_eq!(
        repo.show("sub", &["--file", "root_untracked.txt"]),
        strings(&["untracked file, no diff: root_untracked.txt"])
    );
    // Nested same-name directory (`cwd = a/`, `--file a`): root `a/root_file.txt` staged must
    // NOT falsely trigger a staged note for local `a/a/inner.txt` (unstaged only).
    repo.append("a/root_file.txt", "staged\n");
    repo.git(&["add", "a/root_file.txt"]);
    repo.append("a/a/inner.txt", "unstaged\n");
    let nested = repo.show("a", &["--file", "a"]);
    assert!(
        !nested.iter().any(|l| l.contains("also has staged changes")),
        "{nested:?}"
    );
    assert!(has(&nested, "+unstaged"), "{nested:?}");
}

#[test]
fn conflicts_at_root_takes_one_git_process() {
    let repo = Repo::new();
    repo.write("a.txt", "base\n");
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "side"]);
    repo.write("a.txt", "side\n");
    repo.commit("side");
    repo.git(&["checkout", "-q", "trunk"]);
    repo.write("a.txt", "trunk\n");
    repo.commit("trunk");
    let mut merge = Command::new("git");
    merge.args(["merge", "-q", "side"]);
    repo.isolate(&mut merge);
    assert!(!merge.output().unwrap().status.success());
    assert_eq!(repo.git_processes("", &["--conflicts"]), 1);
    let rows = repo.show("", &["--conflicts"]);
    assert!(rows[0].starts_with("a.txt  U  L1-L"), "{rows:?}");
}

#[test]
fn clean_index_fast_path_falls_back_for_staged_replace_packed_split_and_custom_index() {
    let repo = Repo::new();
    repo.write("a.txt", "one\n");
    repo.write("b.txt", "keep\n");
    repo.commit("first");
    let first = repo.out(&["rev-parse", "HEAD"]);
    repo.write("a.txt", "two\n");
    repo.commit("second");
    repo.write("a.txt", "three\n");

    // Clean index at repo root: 1 git process for `--file`, exact diff body.
    assert_eq!(repo.git_processes("", &["--file", "a.txt"]), 1);
    assert_eq!(
        repo.show("", &["--file", "a.txt"]),
        strings(&[
            "diff --git a/a.txt b/a.txt",
            "--- a/a.txt",
            "+++ b/a.txt",
            "@@ -1 +1 @@",
            "-two",
            "+three",
        ])
    );
    assert_eq!(
        repo.show("", &[]),
        strings(&["a.txt +1 -1", "untracked: 0"])
    );

    // Version 4 compresses paths even when the index lacks an EOIE extension.
    repo.git(&[
        "-c",
        "index.skipHash=true",
        "update-index",
        "--index-version",
        "4",
    ]);
    assert_eq!(repo.git_processes("", &["-f", "a.txt"]), 1);
    assert_eq!(
        repo.show("", &["-f", "a.txt"]),
        repo.show("", &["--file", "a.txt"])
    );
    repo.git(&["update-index", "--index-version", "2"]);

    // Detached HEAD with a clean index also uses 1 git process for a newly edited file.
    repo.git(&["checkout", "-q", "--detach"]);
    repo.write("a.txt", "three\n");
    assert_eq!(repo.git_processes("", &["--file", "a.txt"]), 1);
    repo.git(&["checkout", "-q", "trunk"]);
    repo.write("a.txt", "three\n");

    // Intent-to-add (`git add -N`) invalidates the clean-index proof.
    repo.write("intent.txt", "hello\n");
    repo.git(&["add", "-N", "intent.txt"]);
    assert_eq!(repo.git_processes("", &["--file", "a.txt"]), 2);
    assert_eq!(
        repo.show("", &[]),
        strings(&["a.txt +1 -1, intent.txt A +1 -0", "untracked: 0"])
    );
    repo.git(&["rm", "-f", "-q", "intent.txt"]);
    // `git rm` invalidates Git's cache-tree until the next commit/reset --hard.
    repo.git(&["reset", "--hard", "-q"]);
    repo.write("a.txt", "three\n");
    assert_eq!(repo.git_processes("", &["--file", "a.txt"]), 1);

    // `GIT_INDEX_FILE` pointing to a staged index must never be bypassed.
    let alt_index = repo.home.path().join("alt.index");
    fs::copy(repo.path().join(".git/index"), &alt_index).unwrap();
    let mut add = Command::new("git");
    repo.isolate(&mut add);
    add.env("GIT_INDEX_FILE", &alt_index).args(["add", "a.txt"]);
    assert!(add.output().unwrap().status.success());
    let out = repo
        .command("", &["--file", "a.txt"])
        .env("GIT_INDEX_FILE", &alt_index)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("+three"), "{text}");

    // `git replace` on HEAD must invalidate the clean-index proof so the replaced HEAD is used.
    repo.git(&["replace", "HEAD", &first]);
    assert_eq!(repo.git_processes("", &["--file", "a.txt"]), 2);
    let replaced = repo.show("", &["--file", "a.txt"]);
    assert!(
        replaced[0].starts_with("note: a.txt also has staged changes"),
        "{replaced:?}"
    );
    repo.git(&["replace", "-d", "HEAD"]);
    assert_eq!(repo.git_processes("", &["--file", "a.txt"]), 1);

    // Split index (`LINK` extension) must fall back cleanly.
    repo.git(&["update-index", "--split-index"]);
    assert_eq!(repo.git_processes("", &["--file", "a.txt"]), 2);
    assert_eq!(
        repo.show("", &[]),
        strings(&["a.txt +1 -1", "untracked: 0"])
    );
    repo.git(&["update-index", "--no-split-index"]);

    // Packed refs & objects (`git gc`) must fall back cleanly when loose commit/ref disappear.
    repo.git(&["gc", "-q", "--prune=now"]);
    repo.write("a.txt", "three\n");
    assert_eq!(repo.git_processes("", &["--file", "a.txt"]), 2);
    assert_eq!(
        repo.show("", &[]),
        strings(&["a.txt +1 -1", "untracked: 0"])
    );
}
