//! `bykit diff --file`: where the root of the working tree is (`core.worktree`, `GIT_COMMON_DIR`,
//! a `.git` folder that Git skips), and renames with `--base` under other prefix settings, quoted
//! names, and folders that are named like their one file.
//!
//! Every git and bykit call ignores the user's and the system's git config and all `GIT_*`
//! variables (except the ones a test sets for itself). The repositories never assume the name of
//! the default branch: the first one is always called `trunk`.
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use tempfile::{tempdir, TempDir};

struct Repo {
    root: TempDir,
    home: TempDir,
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

    /// `bykit diff ARGS`, started in `dir` (a path below the repository root; empty for the root),
    /// with the variables `set`.
    fn command(&self, dir: &str, args: &[&str], set: &[(&str, &Path)]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bykit"));
        self.isolate(&mut command);
        command.current_dir(self.path().join(dir));
        command.arg("diff").args(args);
        for (name, value) in set {
            command.env(name, value);
        }
        command
    }

    /// What `bykit diff ARGS` prints in `dir`, which must succeed, without the `index` lines.
    fn show(&self, dir: &str, args: &[&str]) -> Vec<String> {
        self.show_with(dir, args, &[])
    }

    fn show_with(&self, dir: &str, args: &[&str], set: &[(&str, &Path)]) -> Vec<String> {
        let output = self.command(dir, args, set).output().unwrap();
        lines(&output, dir, args)
    }

    /// How many git processes `bykit diff ARGS` starts in `dir`, as git's own trace counts them.
    fn git_processes(&self, dir: &str, args: &[&str], set: &[(&str, &Path)]) -> usize {
        let trace = self.home.path().join("trace.txt");
        let _ = fs::remove_file(&trace);
        let mut command = self.command(dir, args, set);
        command.env("GIT_TRACE", &trace);
        command.output().unwrap();
        let text = fs::read_to_string(&trace).unwrap_or_default();
        text.lines()
            .filter(|line| line.contains("trace: built-in: git"))
            .count()
    }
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

fn has(all: &[String], line: &str) -> bool {
    all.iter().any(|one| one == line)
}

/// A repository with `top.txt` changed in the working tree, and a folder `sub`.
fn changed() -> Repo {
    let repo = Repo::new();
    repo.write("top.txt", "1\n2\n3\n");
    repo.write("sub/inner.txt", "a\nb\n");
    repo.commit("base");
    repo.write("top.txt", "1\ntwo\n3\n");
    repo
}

fn top_diff() -> Vec<String> {
    strings(&[
        "diff --git a/top.txt b/top.txt",
        "--- a/top.txt",
        "+++ b/top.txt",
        "@@ -1,3 +1,3 @@",
        " 1",
        "-2",
        "+two",
        " 3",
    ])
}

// ----------------------------------------------------------- G77: where the root is, and G41

#[test]
fn a_worktree_above_the_git_folder_keeps_the_paths_from_the_root() {
    let repo = changed();
    // The repository now lives in `sub`, and its working tree is the folder above.
    fs::rename(repo.path().join(".git"), repo.path().join("sub/.git")).unwrap();
    repo.git(&[
        "config",
        "--file",
        "sub/.git/config",
        "core.worktree",
        "../..",
    ]);
    assert_eq!(repo.show("sub", &["--file", "top.txt"]), top_diff());
}

#[test]
fn a_worktree_setting_that_names_this_folder_changes_nothing() {
    let repo = changed();
    // Relative to the Git folder, `..` is the folder of the repository: what a submodule has.
    repo.git(&["config", "core.worktree", ".."]);
    assert_eq!(repo.show("", &["--file", "top.txt"]), top_diff());
    // Only the diff itself when the index matches HEAD, as without the setting.
    assert_eq!(repo.git_processes("", &["--file", "top.txt"], &[]), 1);
}

#[test]
fn a_variable_that_moves_the_repository_turns_off_the_shortcut() {
    let repo = changed();
    let git = repo.path().join(".git");
    let set = [("GIT_COMMON_DIR", git.as_path())];
    assert_eq!(repo.show_with("", &["--file", "top.txt"], &set), top_diff());
    // The path from the root is read too, so the folder is not trusted.
    assert!(repo.git_processes("", &["--file", "top.txt"], &set) >= 3);
    assert_eq!(repo.git_processes("", &["--file", "top.txt"], &[]), 1);
}

#[test]
fn a_git_folder_with_a_head_that_git_does_not_accept_is_skipped() {
    let repo = changed();
    let old = repo.path().join("sub/.git");
    fs::create_dir_all(old.join("objects")).unwrap();
    fs::create_dir_all(old.join("refs")).unwrap();
    for head in ["", "nonsense\n"] {
        fs::write(old.join("HEAD"), head).unwrap();
        assert_eq!(
            repo.show("sub", &["--file", "top.txt"]),
            top_diff(),
            "{head:?}"
        );
    }
}

// ------------------------------------------------------- G76: prefixes and quoted names

/// `old.txt` was renamed to `sub/NEW` on `trunk` after `side` branched off.
fn renamed(new: &str) -> Repo {
    let repo = Repo::new();
    let text: String = (0..8).map(|i| format!("old text, line {i}\n")).collect();
    repo.write("old.txt", text);
    repo.write("sub/keep.txt", "keep\n");
    repo.commit("first");
    repo.git(&["branch", "side"]);
    repo.git(&["mv", "old.txt", new]);
    repo.commit("rename");
    repo
}

fn note_of(shown: &[String]) -> &str {
    shown.first().map_or("", String::as_str)
}

#[test]
fn a_rename_is_found_with_other_prefix_settings() {
    let repo = renamed("sub/new.txt");
    for (key, header) in [
        ("diff.noprefix", "diff --git old.txt sub/new.txt"),
        ("diff.mnemonicPrefix", "diff --git c/old.txt w/sub/new.txt"),
    ] {
        repo.git(&["config", key, "true"]);
        let shown = repo.show("", &["--base", "side", "--file", "sub/new.txt"]);
        assert!(
            note_of(&shown).starts_with("note: renamed from old.txt since the base "),
            "{key}: {shown:?}"
        );
        // The diff itself keeps the setting.
        assert!(has(&shown, header), "{key}: {shown:?}");
        assert!(has(&shown, "rename from old.txt"), "{key}: {shown:?}");
        assert!(has(&shown, "rename to sub/new.txt"), "{key}: {shown:?}");
        repo.git(&["config", "--unset", key]);
    }
}

#[cfg(unix)]
#[test]
fn a_rename_is_found_when_git_quotes_the_name() {
    let repo = renamed("sub/new\tname.txt");
    let shown = repo.show("", &["--base", "side", "--file", "sub/new\tname.txt"]);
    assert!(
        note_of(&shown).starts_with("note: renamed from old.txt since the base "),
        "{shown:?}"
    );
    assert!(
        shown.iter().any(|line| line.starts_with("rename to \"")),
        "{shown:?}"
    );
}

// ------------------------------------------- G99: the whole path is compared, not the last name

#[test]
fn a_folder_that_is_named_like_its_only_new_file_is_not_that_file() {
    let repo = Repo::new();
    let text: String = (0..8).map(|i| format!("old text, line {i}\n")).collect();
    repo.write("old.txt", text);
    repo.write("keep.txt", "keep\n");
    repo.commit("first");
    repo.git(&["branch", "side"]);
    fs::create_dir(repo.path().join("x")).unwrap();
    repo.git(&["mv", "old.txt", "x/x"]);
    // The folder is gone from the disk, but its file is in the index.
    fs::remove_dir_all(repo.path().join("x")).unwrap();
    let folder = repo.show("", &["--base", "side", "--staged", "--file", "x"]);
    assert!(folder[0].starts_with("diff --git "), "{folder:?}");
    assert!(
        !folder.iter().any(|line| line.contains("rename")),
        "{folder:?}"
    );
    let file = repo.show("", &["--base", "side", "--staged", "--file", "x/x"]);
    assert!(
        note_of(&file).starts_with("note: renamed from old.txt since the base "),
        "{file:?}"
    );
}

#[test]
fn a_path_from_the_current_folder_is_placed_from_the_root() {
    let repo = renamed("sub/new.txt");
    for path in ["new.txt", "../sub/new.txt", "./new.txt"] {
        let shown = repo.show("sub", &["--base", "side", "--file", path]);
        assert!(
            note_of(&shown).starts_with("note: renamed from old.txt since the base "),
            "{path}: {shown:?}"
        );
    }
    // The extra process for the current folder runs only below the root: 2 for the base, the
    // diff, the list of renames and the diff of both names; below the root also the diff from
    // the root and the prefix.
    assert!(repo.git_processes("", &["--base", "side", "--file", "sub/new.txt"], &[]) <= 5);
    assert!(repo.git_processes("sub", &["--base", "side", "--file", "new.txt"], &[]) <= 7);
}
