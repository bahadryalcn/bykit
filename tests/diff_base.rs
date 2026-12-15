//! `bykit diff --base REV`: what changed since the merge base of REV and HEAD, up to and
//! including the working tree.
//!
//! Every git and bykit call ignores the user's and the system's git config and all `GIT_*`
//! variables. The repositories never assume the name of the default branch: the first one is
//! always called `trunk`.
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::{tempdir, TempDir};

struct Repo {
    root: TempDir,
    home: TempDir,
}

impl Repo {
    /// A folder that is not a repository.
    fn folder() -> Self {
        let repo = Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
        };
        fs::write(repo.home.path().join("empty.gitconfig"), "").unwrap();
        repo
    }

    /// A repository without commits whose first branch is `trunk`.
    fn new() -> Self {
        let repo = Self::folder();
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

    /// `bykit diff ARGS` must succeed with exactly `expected` (without `index` lines).
    fn check(&self, args: &[&str], expected: &[String]) {
        self.check_in("", args, expected);
    }

    fn check_in(&self, dir: &str, args: &[&str], expected: &[String]) {
        let output = self.command(dir, args).output().unwrap();
        assert_eq!(lines(&output, args), expected, "diff {args:?} in {dir:?}");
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
}

fn lines(output: &Output, args: &[&str]) -> Vec<String> {
    assert_eq!(output.status.code(), Some(0), "diff {args:?}: {output:?}");
    assert!(output.stderr.is_empty(), "diff {args:?}: {output:?}");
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

#[test]
fn diverged_branch_with_every_kind_of_change() {
    let repo = diverged();
    // a.txt: two lines committed and one unstaged; b.txt: staged; c.txt: committed and new.
    // Nothing of trunk's side.txt and trunk_only.txt, and new.txt is only counted.
    let mut expected = vec![repo.base_line("trunk")];
    expected.extend(strings(&[
        "a.txt +3 -0, b.txt +1 -0, c.txt A +3 -0",
        "untracked: 1",
    ]));
    repo.check(&["--base", "trunk"], &expected);
    // The base is the merge base, not trunk's tip.
    let trunk = repo.out(&["rev-parse", "trunk"]);
    assert!(!expected[0].contains(&trunk[..8]), "{}", expected[0]);
    // Without --base, HEAD is the base and there is no base line.
    repo.check(&[], &strings(&["a.txt +1 -0, b.txt +1 -0", "untracked: 1"]));
    // With HEAD as the base, only the staged, unstaged and untracked changes are left.
    let mut expected = vec![repo.base_line("HEAD")];
    expected.extend(strings(&["a.txt +1 -0, b.txt +1 -0", "untracked: 1"]));
    repo.check(&["--base", "HEAD"], &expected);
}

#[test]
fn paths_limit_the_rows_and_the_untracked_count() {
    let repo = diverged();
    let mut expected = vec![repo.base_line("trunk")];
    expected.extend(strings(&["a.txt +3 -0, c.txt A +3 -0", "untracked: 0"]));
    repo.check(&["--base", "trunk", "a.txt", "c.txt"], &expected);
    repo.check(&["a.txt", "--base", "trunk", "c.txt"], &expected);
}

#[test]
fn an_annotated_tag_is_a_revision() {
    let repo = diverged();
    repo.git(&["tag", "-a", "-m", "release", "v1", "trunk"]);
    let mut expected = vec![repo.base_line("v1")];
    expected.extend(strings(&[
        "a.txt +3 -0, b.txt +1 -0, c.txt A +3 -0",
        "untracked: 1",
    ]));
    repo.check(&["--base", "v1"], &expected);
    // A full commit ID works too, and so does a revision with a suffix.
    let id = repo.out(&["rev-parse", "trunk"]);
    for rev in [id.as_str(), "trunk~0", "trunk^{commit}"] {
        let mut expected = vec![repo.base_line(rev)];
        expected.extend(strings(&[
            "a.txt +3 -0, b.txt +1 -0, c.txt A +3 -0",
            "untracked: 1",
        ]));
        repo.check(&["--base", rev], &expected);
    }
}

#[test]
fn renames_are_listed_with_their_old_name() {
    let repo = Repo::new();
    repo.write("old.txt", body("old.txt"));
    repo.write("keep.txt", body("keep.txt"));
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "feature"]);
    repo.git(&["mv", "old.txt", "new.txt"]);
    repo.append("new.txt", "extra\n");
    repo.commit("rename and edit");
    let mut expected = vec![repo.base_line("trunk")];
    expected.extend(strings(&["old.txt -> new.txt R +1 -0", "untracked: 0"]));
    repo.check(&["--base", "trunk"], &expected);
}

/// `gone.txt` is deleted on the branch. `short_lived.txt` is added and deleted again on it.
fn with_deletions() -> Repo {
    let repo = Repo::new();
    repo.write("gone.txt", body("gone.txt"));
    repo.write("keep.txt", body("keep.txt"));
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "feature"]);
    repo.write("short_lived.txt", body("short_lived.txt"));
    repo.git(&["rm", "-q", "gone.txt"]);
    repo.commit("add one file and delete another");
    repo.git(&["rm", "-q", "short_lived.txt"]);
    repo.commit("delete the new file again");
    repo
}

#[test]
fn a_file_deleted_on_the_branch() {
    let repo = with_deletions();
    let mut expected = vec![repo.base_line("trunk")];
    expected.extend(strings(&["gone.txt D +0 -8", "untracked: 0"]));
    repo.check(&["--base", "trunk"], &expected);
    let mut expected = strings(&[
        "diff --git a/gone.txt b/gone.txt",
        "deleted file mode 100644",
        "--- a/gone.txt",
        "+++ /dev/null",
        "@@ -1,8 +0,0 @@",
    ]);
    expected.extend((1..=8).map(|line| format!("-gone.txt has its own line {line}")));
    repo.check(&["--base", "trunk", "--file", "gone.txt"], &expected);
    // A file that is the same as in the merge base.
    repo.check(
        &["--base", "trunk", "--file", "keep.txt"],
        &strings(&["no changes"]),
    );
}

#[test]
fn a_file_added_and_deleted_again_on_the_branch_has_no_changes() {
    let repo = with_deletions();
    repo.check(
        &["--base", "trunk", "--file", "short_lived.txt"],
        &strings(&["no changes"]),
    );
    let text = repo.fails(&["--base", "trunk", "--file", "never.txt"], 2);
    assert_eq!(
        text,
        "error: file not found in this Git repository: never.txt"
    );
}

#[test]
fn files_of_the_other_side_are_not_known() {
    let repo = diverged();
    // Unchanged since the merge base, and changed only on trunk.
    for name in ["keep.txt", "side.txt"] {
        repo.check(
            &["--base", "trunk", "--file", name],
            &strings(&["no changes"]),
        );
    }
    repo.check(
        &["--base", "trunk", "--file", "new.txt"],
        &strings(&["untracked file, no diff: new.txt"]),
    );
    // Added on trunk after the merge base: not in the base, not here, never on this branch.
    let text = repo.fails(&["--base", "trunk", "--file", "trunk_only.txt"], 2);
    assert_eq!(
        text,
        "error: file not found in this Git repository: trunk_only.txt"
    );
}

#[test]
fn file_diff_covers_commits_staged_and_unstaged_changes() {
    let repo = diverged();
    let output = repo
        .command("", &["--base", "trunk", "--file", "a.txt"])
        .output()
        .unwrap();
    let all = lines(&output, &[]);
    assert_eq!(all[0], "diff --git a/a.txt b/a.txt");
    for added in ["+feature 1", "+feature 2", "+unstaged"] {
        assert!(all.iter().any(|line| line == added), "{added}: {all:?}");
    }
    let output = repo
        .command("", &["--base", "trunk", "--file", "b.txt"])
        .output()
        .unwrap();
    let all = lines(&output, &[]);
    assert!(all.iter().any(|line| line == "+staged"), "{all:?}");
    // Nothing of trunk's changes is in the diff.
    let output = repo
        .command("", &["--base", "trunk", "--file", "c.txt"])
        .output()
        .unwrap();
    assert_eq!(
        lines(&output, &[]),
        strings(&[
            "diff --git a/c.txt b/c.txt",
            "new file mode 100644",
            "--- /dev/null",
            "+++ b/c.txt",
            "@@ -0,0 +1,3 @@",
            "+1",
            "+2",
            "+3",
        ])
    );
}

#[test]
fn file_from_a_subdirectory() {
    let repo = Repo::new();
    repo.write("top.txt", "1\n2\n3\n");
    repo.write("x.txt", "1\n2\n");
    repo.write("sub/inner.txt", "a\nb\n");
    repo.write("sub/x.txt", "1\n2\n");
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "feature"]);
    repo.write("top.txt", "1\ntwo\n3\n");
    repo.write("x.txt", "1\n2\n3\n");
    repo.write("sub/inner.txt", "a\nB\n");
    repo.write("sub/x.txt", "1\ntwo\n");
    repo.commit("feature work");
    let inner = strings(&[
        "diff --git a/sub/inner.txt b/sub/inner.txt",
        "--- a/sub/inner.txt",
        "+++ b/sub/inner.txt",
        "@@ -1,2 +1,2 @@",
        " a",
        "-b",
        "+B",
    ]);
    // From the current directory, and from the root of the repository.
    for name in ["inner.txt", "sub/inner.txt"] {
        repo.check_in("sub", &["--base", "trunk", "--file", name], &inner);
    }
    repo.check_in(
        "sub",
        &["--base", "trunk", "--file", "top.txt"],
        &strings(&[
            "diff --git a/top.txt b/top.txt",
            "--- a/top.txt",
            "+++ b/top.txt",
            "@@ -1,3 +1,3 @@",
            " 1",
            "-2",
            "+two",
            " 3",
        ]),
    );
    // Both exist and have changes: the current directory wins, and a note says so.
    repo.check_in(
        "sub",
        &["--base", "trunk", "--file", "x.txt"],
        &strings(&[
            "note: x.txt was read from the current directory; x.txt at the repository root \
             has changes (run there to see them)",
            "diff --git a/sub/x.txt b/sub/x.txt",
            "--- a/sub/x.txt",
            "+++ b/sub/x.txt",
            "@@ -1,2 +1,2 @@",
            " 1",
            "-2",
            "+two",
        ]),
    );
    // The list names every file from the root, wherever it is run.
    let mut expected = vec![repo.base_line("trunk")];
    expected.extend(strings(&[
        "top.txt +1 -1, x.txt +1 -0",
        "sub/ inner.txt +1 -1, x.txt +1 -1",
        "untracked: 0",
    ]));
    repo.check_in("sub", &["--base", "trunk"], &expected);
}

#[test]
fn line_ends_that_git_converts_are_no_change() {
    let repo = Repo::new();
    repo.git(&["config", "core.autocrlf", "true"]);
    repo.write("crlf.txt", "one\r\ntwo\r\n");
    repo.write("same.txt", "one\r\ntwo\r\n");
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "feature"]);
    repo.write("crlf.txt", "one\r\ntwo\r\nthree\r\n");
    repo.commit("one more line");
    let mut expected = vec![repo.base_line("trunk")];
    expected.extend(strings(&["crlf.txt +1 -0", "untracked: 0"]));
    repo.check(&["--base", "trunk"], &expected);
    repo.check(
        &["--base", "trunk", "--file", "crlf.txt"],
        &strings(&[
            "diff --git a/crlf.txt b/crlf.txt",
            "--- a/crlf.txt",
            "+++ b/crlf.txt",
            "@@ -1,2 +1,3 @@",
            " one",
            " two",
            "+three",
        ]),
    );
    repo.check(
        &["--base", "trunk", "--file", "same.txt"],
        &strings(&["no changes"]),
    );
}

#[test]
fn json_has_the_same_text_as_the_plain_output() {
    let repo = diverged();
    let plain = repo.command("", &["--base", "trunk"]).output().unwrap();
    let plain = String::from_utf8(plain.stdout).unwrap();
    let output = repo
        .command("", &["--base", "trunk", "--json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["output"].as_str().unwrap(), plain.trim_end());
    assert_eq!(value["page"], 1);
    assert_eq!(value["pages"], 1);
    assert!(value.get("truncatedChars").is_some(), "{value}");
    // The shape of the output without --base is the same, without the base line.
    let output = repo.command("", &["--json"]).output().unwrap();
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        value["output"].as_str().unwrap(),
        "a.txt +1 -0, b.txt +1 -0\nuntracked: 1"
    );
    // A file diff in JSON is the text of the diff.
    let output = repo
        .command("", &["--base", "trunk", "--file", "keep.txt", "--json"])
        .output()
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["output"], "no changes");
}

#[test]
fn several_merge_bases_use_the_one_git_prints() {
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
    // Each branch merges the other one's old tip, so both tips have two merge bases.
    repo.git(&["merge", "-q", "--no-edit", left.as_str()]);
    repo.git(&["checkout", "-q", "left"]);
    repo.git(&["merge", "-q", "--no-edit", right.as_str()]);
    repo.git(&["checkout", "-q", "right"]);
    let all = repo.out(&["merge-base", "--all", "left", "HEAD"]);
    assert_eq!(all.lines().count(), 2, "{all}");
    let tip = repo.out(&["rev-parse", "left"]);
    let chosen = repo.out(&["merge-base", tip.as_str(), "HEAD"]);
    let output = repo.command("", &["--base", "left"]).output().unwrap();
    let all = lines(&output, &[]);
    // The base line says that there are two, and names the one that git prints first.
    assert_eq!(
        all[0],
        format!(
            "base: {} (merge base of left and HEAD; the first of 2 merge bases)",
            &chosen[..8]
        )
    );
    let first = repo.out(&["merge-base", "--all", tip.as_str(), "HEAD"]);
    assert_eq!(first.lines().next(), Some(chosen.as_str()));
    assert_eq!(all.len(), 3, "{all:?}");
    assert_eq!(all[2], "untracked: 0");
}

#[test]
fn unknown_revisions_and_things_that_are_not_commits() {
    let repo = diverged();
    for args in [
        &["--base", "nope"][..],
        &["--base", "nope", "--file", "a.txt"],
    ] {
        let text = repo.fails(args, 2);
        assert_eq!(
            text, "error: unknown or ambiguous revision: nope",
            "{args:?}"
        );
    }
    // Git accepts every full ID, also one of an object that is not here.
    let absent = "1".repeat(40);
    let text = repo.fails(&["--base", absent.as_str()], 2);
    assert_eq!(
        text,
        format!("error: unknown or ambiguous revision: {absent}")
    );
    // Git resolves `^REV` to `^ID`, which is not one commit.
    let text = repo.fails(&["--base", "^HEAD"], 2);
    assert_eq!(text, "error: unknown or ambiguous revision: ^HEAD");
    for rev in ["HEAD:a.txt", "HEAD^{tree}"] {
        let text = repo.fails(&["--base", rev], 2);
        assert_eq!(text, format!("error: {rev} is not a commit"));
    }
    // A tag of a file is no commit either.
    let blob = repo.out(&["rev-parse", "HEAD:keep.txt"]);
    repo.git(&["tag", "-a", "-m", "file", "filetag", blob.as_str()]);
    let text = repo.fails(&["--base", "filetag"], 2);
    assert_eq!(text, "error: filetag is not a commit");
}

#[test]
fn ranges_are_refused() {
    let repo = diverged();
    for rev in ["trunk..HEAD", "trunk...HEAD", "HEAD..", "..HEAD"] {
        let text = repo.fails(&["--base", rev], 2);
        assert_eq!(
            text,
            format!("error: --base {rev}: give one revision, not a range")
        );
    }
}

#[test]
fn a_revision_is_never_read_as_an_option() {
    let repo = diverged();
    let text = repo.fails(&["--base=-x"], 2);
    assert_eq!(text, "error: --base -x: a revision cannot start with '-'");
    for rev in ["--output=pwned.txt", "--help", "-"] {
        let argument = format!("--base={rev}");
        let text = repo.fails(&[argument.as_str()], 2);
        assert!(text.starts_with("error: --base "), "{rev}: {text}");
        assert!(text.ends_with("cannot start with '-'"), "{rev}: {text}");
    }
    assert!(!repo.path().join("pwned.txt").exists());
    // The same with --file, which resolves the revision first.
    let text = repo.fails(&["--base=--output=pwned.txt", "--file", "a.txt"], 2);
    assert!(text.ends_with("cannot start with '-'"), "{text}");
    assert!(!repo.path().join("pwned.txt").exists());
    // Without the `=`, the command line parser takes it for another option.
    repo.fails(&["--base", "-x"], 2);
    // An empty revision is no revision.
    let text = repo.fails(&["--base", ""], 2);
    assert_eq!(text, "error: --base needs a revision");
}

#[test]
fn no_common_ancestor() {
    let repo = diverged();
    let tree = repo.out(&["rev-parse", "HEAD^{tree}"]);
    let lone = repo.out(&["commit-tree", "-m", "lone", tree.as_str()]);
    repo.git(&["branch", "lone", lone.as_str()]);
    for args in [
        &["--base", "lone"][..],
        &["--base", "lone", "--file", "a.txt"],
    ] {
        let text = repo.fails(args, 2);
        // Not a shallow clone, so it does not say so.
        assert_eq!(
            text, "error: no common ancestor of lone and HEAD",
            "{args:?}"
        );
    }
}

#[test]
fn a_shallow_clone_may_hide_the_merge_base() {
    let repo = Repo::new();
    repo.write("a.txt", body("a.txt"));
    repo.commit("first");
    repo.write("b.txt", body("b.txt"));
    repo.commit("second");
    repo.git(&["checkout", "-q", "-b", "feature", "HEAD~1"]);
    repo.write("c.txt", body("c.txt"));
    repo.commit("third");
    // Both tips lose their parents, as after a shallow fetch of two branches.
    let shallow = format!(
        "{}\n{}\n",
        repo.out(&["rev-parse", "trunk"]),
        repo.out(&["rev-parse", "HEAD"])
    );
    fs::write(repo.path().join(".git/shallow"), shallow).unwrap();
    assert_eq!(repo.out(&["rev-parse", "--is-shallow-repository"]), "true");
    let text = repo.fails(&["--base", "trunk"], 2);
    assert_eq!(
        text,
        "error: no common ancestor of trunk and HEAD (shallow clone: the common history may be missing)"
    );
}

#[test]
fn a_file_that_only_a_merged_branch_had() {
    let repo = Repo::new();
    repo.write("a.txt", body("a"));
    repo.commit("first");
    repo.git(&["checkout", "-q", "-b", "topic"]);
    repo.write("x.txt", body("x"));
    repo.commit("add x");
    fs::remove_file(repo.path().join("x.txt")).unwrap();
    repo.commit("delete x");
    repo.git(&["checkout", "-q", "-b", "feature", "trunk"]);
    repo.write("f.txt", body("f"));
    repo.commit("feature");
    repo.git(&["merge", "-q", "--no-ff", "--no-edit", "topic"]);
    repo.check(
        &["--base", "trunk", "--file", "x.txt"],
        &strings(&["no changes"]),
    );
}

#[test]
fn conflicts_are_marked() {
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

    let rows = |repo: &Repo| {
        let output = repo.command("", &["--base", "side"]).output().unwrap();
        lines(&output, &[])
    };
    let all = rows(&repo);
    assert_eq!(all.len(), 3, "{all:?}");
    assert!(all[1].starts_with("a.txt U +"), "{all:?}");
    assert!(all[1].contains(", both.txt U +"), "{all:?}");
    assert_eq!(all[2], "untracked: 0");
    // The same text as in the merge base is still a conflict.
    repo.write("a.txt", body("a"));
    let all = rows(&repo);
    assert_eq!(all.len(), 3, "{all:?}");
    assert!(all[1].starts_with("a.txt U +0 -0, both.txt U +"), "{all:?}");
}

#[test]
fn a_branch_without_commits() {
    let repo = Repo::new();
    repo.write("a.txt", body("a"));
    repo.commit("first");
    repo.git(&["checkout", "-q", "--orphan", "new"]);
    let text = repo.fails(&["--base", "trunk"], 2);
    assert_eq!(text, "error: HEAD has no commits yet");
}

#[test]
fn a_repository_without_commits() {
    let repo = Repo::new();
    repo.write("new.txt", "new\n");
    for args in [
        &["--base", "trunk"][..],
        &["--base", "HEAD"],
        &["--base", "trunk", "--file", "new.txt"],
    ] {
        let text = repo.fails(args, 2);
        assert_eq!(text, "error: HEAD has no commits yet", "{args:?}");
    }
    // Without --base it still works as before.
    repo.check(&[], &strings(&["untracked: 1"]));
}

#[test]
fn outside_a_repository_it_fails_like_the_other_modes() {
    let repo = Repo::folder();
    for args in [
        &["--base", "trunk"][..],
        &["--base", "trunk", "--file", "a.txt"],
    ] {
        let text = repo.fails(args, 1);
        assert!(text.starts_with("error: git exit "), "{args:?}: {text}");
    }
}

/// `--base` with `--staged` used to be a usage error; it compares the merge base with the
/// index now (more of it in tests/diff_gaps.rs).
#[test]
fn base_and_staged_compare_the_merge_base_with_the_index() {
    let repo = diverged();
    // The unstaged line of a.txt is not in the index.
    let mut expected = vec![repo.base_line("trunk")];
    expected.extend(strings(&[
        "a.txt +2 -0, b.txt +1 -0, c.txt A +3 -0",
        "untracked: 1",
    ]));
    repo.check(&["--base", "trunk", "--staged"], &expected);
    repo.check(&["--staged", "--base", "trunk"], &expected);
    let output = repo
        .command("", &["--base", "trunk", "--staged", "--file", "a.txt"])
        .output()
        .unwrap();
    let all = lines(&output, &[]);
    assert!(all.iter().any(|line| line == "+feature 2"), "{all:?}");
    assert!(!all.iter().any(|line| line == "+unstaged"), "{all:?}");
}

#[test]
fn annotated_head_uses_the_commit_confirmed_by_git() {
    let repo = Repo::new();
    repo.write("a.txt", "old\n");
    repo.commit("base");
    let id = repo.out(&["rev-parse", "HEAD"]);
    // The loose ref holds a tag object ID, but Git peels it to the commit.
    repo.git(&["tag", "-a", "-m", "annotated", "snapshot"]);
    repo.git(&["symbolic-ref", "HEAD", "refs/tags/snapshot"]);
    assert_ne!(repo.out(&["rev-parse", "HEAD"]), id);
    repo.write("a.txt", "new\n");
    let header = format!("base: {} (merge base of HEAD and HEAD)", &id[..8]);
    repo.check(
        &["--base", "HEAD"],
        &strings(&[&header, "a.txt +1 -1", "untracked: 0"]),
    );
}

#[test]
fn head_base_matches_a_pinned_commit_for_loose_packed_and_detached_heads() {
    let repo = Repo::new();
    repo.write("a.txt", "old\n");
    repo.commit("initial");
    let id = repo.out(&["rev-parse", "HEAD"]);
    repo.write("a.txt", "staged\n");
    repo.git(&["add", "a.txt"]);
    repo.append("a.txt", "work\n");
    let check = || {
        for staged in [false, true] {
            let mut flags = vec!["--base", "HEAD"];
            if staged {
                flags.push("--staged");
            }
            let mut expected = vec![repo.base_line("HEAD")];
            expected.push(if staged { "a.txt +1 -1" } else { "a.txt +2 -1" }.into());
            expected.push("untracked: 0".into());
            repo.check(&flags, &expected);
            flags.extend(["--file", "a.txt"]);
            let head = repo.command("", &flags).output().unwrap();
            flags[1] = &id;
            let pinned = repo.command("", &flags).output().unwrap();
            assert!(head.status.success() && pinned.status.success());
            assert_eq!(head.stdout, pinned.stdout);
            assert!(String::from_utf8_lossy(&head.stdout).contains("+staged"));
            assert_eq!(
                String::from_utf8_lossy(&head.stdout).contains("+work"),
                !staged
            );
        }
    };
    check();
    repo.git(&["pack-refs", "--all", "--prune"]);
    check();
    repo.git(&["update-ref", "--no-deref", "HEAD", &id]);
    check();
}

#[test]
fn without_base_head_is_the_base() {
    let repo = diverged();
    repo.check(&[], &strings(&["a.txt +1 -0, b.txt +1 -0", "untracked: 1"]));
    repo.check(&["--staged"], &strings(&["b.txt +1 -0", "untracked: 1"]));
    // b.txt has only staged changes: the file diff shows them, as with --staged.
    let output = repo.command("", &["--file", "b.txt"]).output().unwrap();
    let all = lines(&output, &[]);
    assert_eq!(all[0], "diff --git a/b.txt b/b.txt");
    assert!(all.iter().any(|line| line == "+staged"), "{all:?}");
    let staged = repo
        .command("", &["--staged", "--file", "b.txt"])
        .output()
        .unwrap();
    assert_eq!(lines(&staged, &[]), all);
    // Starting in another directory does not matter either.
    let sub: PathBuf = repo.path().join("sub");
    fs::create_dir_all(&sub).unwrap();
    repo.check_in(
        "sub",
        &[],
        &strings(&["a.txt +1 -0, b.txt +1 -0", "untracked: 1"]),
    );
}
