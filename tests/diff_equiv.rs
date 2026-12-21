//! `bykit diff` output, whole and exact. The binary built before the 0.3.0 speed work printed
//! the same files, states and counts (the Unix-only names were not checked with it), in the
//! list format of that time: one row per file and Git's two-column status. The list compares
//! HEAD with the working tree since 0.4.2, one letter per file, grouped by folder. To check
//! another binary, set `BYKIT_DIFF_BIN` to its path.
//!
//! Every git and bykit call ignores the user's and the system's git config and all `GIT_*`
//! variables. Object IDs (`index` lines) are left out: they depend on git's hash and settings.
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::{tempdir, TempDir};

#[test]
fn explicit_git_binary_does_not_depend_on_path_or_fall_back_to_it() {
    let repo = Repo::new();
    repo.write("one.txt", "old\n");
    repo.commit();
    repo.write("one.txt", "new\n");
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|dir| dir.join(name))
        .find(|path| path.is_absolute() && path.is_file())
        .unwrap();
    let args = ["--name-only"];
    let expected = repo
        .command(&args)
        .env_remove("BYKIT_GIT")
        .output()
        .unwrap();
    assert!(expected.status.success());
    let actual = repo
        .command(&args)
        .env("PATH", repo.home.path())
        .env("BYKIT_GIT", &git)
        .output()
        .unwrap();
    assert!(actual.status.success(), "{actual:?}");
    assert_eq!(actual.stdout, expected.stdout);
    let outside = Repo::folder();
    let failure = outside
        .command(&args)
        .env("BYKIT_GIT", &git)
        .output()
        .unwrap();
    let default_failure = outside
        .command(&args)
        .env_remove("BYKIT_GIT")
        .output()
        .unwrap();
    assert!(!failure.status.success());
    assert_eq!(failure.stderr, default_failure.stderr);
    for bad in [PathBuf::from(name), repo.home.path().join(name)] {
        let rejected = repo.command(&args).env("BYKIT_GIT", bad).output().unwrap();
        assert!(!rejected.status.success());
    }
}

#[cfg(windows)]
#[test]
fn git_for_windows_keeps_home_filters_and_helper_settings() {
    let repo = Repo::new();
    repo.write("one.txt", "old\n");
    repo.commit();
    repo.write("one.txt", "dirty and changed\n");
    repo.write(".gitattributes", "*.txt filter=sample\n");
    let home = repo.home.path().join("özel kullanıcı");
    fs::create_dir(&home).unwrap();
    fs::write(
        home.join(".gitconfig"),
        "[filter \"sample\"]\n\tclean = test $PLINK_PROTOCOL = custom && sed s/dirty/FILTERED/\n\trequired = true\n",
    )
    .unwrap();
    let launcher = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|dir| dir.join("git.exe"))
        .find(|path| path.is_absolute() && path.is_file())
        .unwrap();
    let run = |explicit: bool| {
        let mut command = repo.command(&["--file", "one.txt", "--all"]);
        command
            .env_remove("GIT_CONFIG_GLOBAL")
            .env_remove("BYKIT_GIT")
            .env("HOME", &home)
            .env("PLINK_PROTOCOL", "custom");
        if explicit {
            command.env("BYKIT_GIT", &launcher);
        }
        let out = command.output().unwrap();
        assert!(out.status.success(), "{out:?}");
        assert!(String::from_utf8_lossy(&out.stdout).contains("+FILTERED and changed"));
        (out.stdout, out.stderr)
    };
    assert_eq!(run(false), run(true));
}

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

    fn new() -> Self {
        let repo = Self::folder();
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

    fn remove(&self, name: &str) {
        fs::remove_file(self.path().join(name)).unwrap();
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-qm", "initial"]);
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

    fn git(&self, args: &[&str]) {
        let mut command = Command::new("git");
        self.isolate(&mut command);
        let output = command.args(args).output().unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn command(&self, args: &[&str]) -> Command {
        let binary = std::env::var_os("BYKIT_DIFF_BIN")
            .map_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_bykit")), PathBuf::from);
        let mut command = Command::new(binary);
        self.isolate(&mut command);
        command.arg("diff").args(args);
        command
    }

    /// Runs `bykit diff`, which must succeed with exactly `expected`.
    fn check(&self, args: &[&str], expected: &[&str]) {
        check(&self.command(args).output().unwrap(), args, expected);
    }
}

fn check(output: &Output, args: &[&str], expected: &[&str]) {
    let text = String::from_utf8(output.stdout.clone()).unwrap();
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.starts_with("index "))
        .collect();
    assert_eq!(output.status.code(), Some(0), "diff {args:?}: {output:?}");
    assert_eq!(lines, expected, "diff {args:?}");
    assert!(output.stderr.is_empty(), "diff {args:?}: {output:?}");
}

#[test]
fn tree_preserves_git_order_index_boundary_and_unambiguous_paths() {
    let repo = Repo::new();
    let names = [
        "README.md",
        "src/features/accounts/a file.ts",
        "src/features/accounts/café.ts",
        "src/features/billing/invoice.ts",
        "src/features/billing/total.ts",
    ];
    for name in names {
        repo.write(name, "initial\n");
    }
    repo.commit();
    repo.check(&["--tree"], &["no changes"]);
    for name in names {
        repo.append(name, "added\n");
    }
    repo.write("src/features/billing/untracked.ts", "ignored\n");
    let tree = [
        "README.md",
        "src/features/",
        "  accounts/",
        "    a file.ts",
        "    café.ts",
        "  billing/",
        "    invoice.ts",
        "    total.ts",
    ];
    repo.check(&["--name-only"], &names);
    repo.check(&["--tree"], &tree);
    repo.check(&["--name-only", "--tree"], &tree);
    repo.check(
        &["--tree", "src/features/accounts"],
        &["src/features/accounts/", "  a file.ts", "  café.ts"],
    );
    repo.check(&["--tree", "src/features/billing/total.ts"], &[names[4]]);
    repo.git(&["add", "-u"]);
    repo.check(&["--tree"], &["no changes"]);
    repo.check(&["--tree", "--staged"], &tree);
    for flag in ["--status", "--conflicts", "--semantic", "HEAD..HEAD"] {
        assert_eq!(
            repo.command(&["--tree", flag])
                .output()
                .unwrap()
                .status
                .code(),
            Some(2)
        );
    }
}

#[test]
fn tree_can_lift_a_short_parent_without_losing_subdirectories() {
    let repo = Repo::new();
    let names = [
        "api/client.rs",
        "api/server.rs",
        "api/state.rs",
        "api/util.rs",
        "docs/setup.md",
        "docs/start.md",
        "docs/tests.md",
        "docs/tools.md",
        "docs/usage.md",
        "src/accounts/create.ts",
        "src/accounts/remove.ts",
        "src/billing/invoice.ts",
        "src/billing/total.ts",
        "src/main.ts",
    ];
    for name in names {
        repo.write(name, "old\n");
    }
    repo.commit();
    for name in names {
        repo.append(name, "added\n");
    }
    repo.check(&["--name-only"], &names);
    repo.check(
        &["--tree"],
        &[
            "api/client.rs",
            "api/server.rs",
            "api/state.rs",
            "api/util.rs",
            "docs/",
            "  setup.md",
            "  start.md",
            "  tests.md",
            "  tools.md",
            "  usage.md",
            "src/accounts/",
            "  create.ts",
            "  remove.ts",
            "src/billing/",
            "  invoice.ts",
            "  total.ts",
            "src/main.ts",
        ],
    );
}

#[test]
fn tree_uses_flat_pages_when_a_parent_would_be_on_another_page() {
    let repo = Repo::new();
    let names: Vec<_> = (0..60)
        .map(|n| format!("src/long-directory/file{n:02}.ts"))
        .collect();
    for name in &names {
        repo.write(name, "old\n");
    }
    repo.commit();
    for name in &names {
        repo.append(name, "new\n");
    }
    for page in ["1", "2"] {
        for json in [true, false] {
            let run = |mode| {
                let mut cmd = repo.command(&[mode, "--budget", "220", "--page", page]);
                if json {
                    cmd.arg("--json");
                }
                let result = cmd.output().unwrap();
                assert!(result.status.success(), "{result:?}");
                result.stdout
            };
            assert_eq!(run("--tree"), run("--name-only"));
        }
    }
    let result = repo
        .command(&["--tree", "--all", "--json"])
        .output()
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let tree = value["output"].as_str().unwrap();
    let mut lines = tree.lines();
    assert_eq!(lines.next(), Some("src/long-directory/"));
    let actual: Vec<_> = lines
        .map(|s| format!("src/long-directory/{}", s.strip_prefix("  ").unwrap()))
        .collect();
    assert_eq!(actual, names);
}

/// Text that looks like no other file's, so git never pairs two files as a rename by accident.
fn body(name: &str) -> String {
    (1..=8)
        .map(|line| format!("{name} has its own line {line}\n"))
        .collect()
}

#[test]
fn name_only_compares_the_index_and_preserves_git_paths() {
    let repo = Repo::new();
    repo.write("staged.txt", "a\n");
    repo.write("dir/café file.txt", "b\n");
    repo.commit();
    repo.write("staged.txt", "new\n");
    repo.git(&["add", "staged.txt"]);
    repo.write("dir/café file.txt", "other\n");
    repo.write("untracked.txt", "other\n");
    repo.check(&["--name-only"], &["dir/café file.txt"]);
    repo.check(&["--name-only", "--staged"], &["staged.txt"]);
    repo.check(&["--name-only", "staged.txt"], &["no changes"]);
    repo.check(&["--name-only", "dir"], &["dir/café file.txt"]);
    for args in [
        vec!["--name-only", "--file", "staged.txt"],
        vec!["--name-only", "HEAD..HEAD"],
    ] {
        assert_eq!(repo.command(&args).output().unwrap().status.code(), Some(2));
    }
}

#[test]
fn summary_and_mixed_patch_with_short_object_ids() {
    let repo = Repo::new();
    repo.git(&["config", "core.abbrev", "4"]);
    repo.write("old.txt", body("rename"));
    repo.write("café.txt", "original\n");
    repo.commit();
    repo.git(&["mv", "old.txt", "renamed.txt"]);
    repo.append("café.txt", "staged\n");
    repo.git(&["add", "café.txt"]);
    repo.append("café.txt", "unstaged\n");
    repo.write("new.txt", "untracked\n");

    repo.check(
        &[],
        &[
            "café.txt +2 -0",
            "old.txt -> renamed.txt R +0 -0",
            "untracked: 1",
        ],
    );
    repo.check(
        &["--file", "café.txt"],
        &[
            "note: café.txt also has staged changes (--staged: only those, --base HEAD: all changes since HEAD)",
            "diff --git a/café.txt b/café.txt",
            "--- a/café.txt",
            "+++ b/café.txt",
            "@@ -1,2 +1,3 @@",
            " original",
            " staged",
            "+unstaged",
        ],
    );
}

#[test]
fn mixed_patch_before_first_commit_has_no_base_hint() {
    let repo = Repo::new();
    repo.write("file.txt", "staged\n");
    repo.git(&["add", "file.txt"]);
    repo.append("file.txt", "unstaged\n");
    repo.check(
        &["--file", "file.txt"],
        &[
            "note: file.txt also has staged changes (--staged: only those)",
            "diff --git a/file.txt b/file.txt",
            "--- a/file.txt",
            "+++ b/file.txt",
            "@@ -1 +1,2 @@",
            " staged",
            "+unstaged",
        ],
    );
}

#[test]
fn unstaged_staged_deleted_binary_and_untracked() {
    let repo = Repo::new();
    for name in ["tree.txt", "index.txt", "gone.txt", "removed.txt"] {
        repo.write(name, body(name));
    }
    repo.write("tree.bin", b"\0one\n");
    repo.write("index.bin", b"\0two\n");
    repo.write("same.txt", "same\n");
    repo.write(".gitignore", "ignored/\n");
    repo.commit();
    repo.append("tree.txt", "more\nlines\n");
    repo.append("index.txt", "more\n");
    repo.append("index.bin", "more\n");
    repo.write("added.txt", "1\n2\n3\n");
    repo.git(&["add", "index.txt", "index.bin", "added.txt"]);
    repo.git(&["rm", "-q", "removed.txt"]);
    repo.append("tree.bin", "more\n");
    repo.remove("gone.txt");
    repo.write("new.txt", "new\n");
    repo.write("folder/a.txt", "a\n");
    repo.write("folder/deep/b.txt", "b\n");
    repo.write("ignored/c.txt", "c\n");
    repo.check(
        &[],
        &[
            "added.txt A +3 -0, gone.txt D +0 -8, index.bin +0 -0, index.txt +1 -0, removed.txt D +0 -8, tree.bin +0 -0",
            "tree.txt +2 -0",
            "untracked: 3",
        ],
    );
    repo.check(
        &["--staged"],
        &[
            "added.txt A +3 -0, index.bin +0 -0, index.txt +1 -0, removed.txt D +0 -8",
            "untracked: 3",
        ],
    );
    repo.check(
        &["--file", "tree.bin"],
        &[
            "diff --git a/tree.bin b/tree.bin",
            "Binary files a/tree.bin and b/tree.bin differ",
        ],
    );
    // A file whose changes are all staged: the 0.3.0 binary printed `no changes`; now it shows
    // the staged diff, the same text as with --staged.
    if std::env::var_os("BYKIT_DIFF_BIN").is_some() {
        repo.check(&["--file", "index.txt"], &["no changes"]);
    } else {
        let plain = repo.command(&["--file", "index.txt"]).output().unwrap();
        let staged = repo
            .command(&["--staged", "--file", "index.txt"])
            .output()
            .unwrap();
        assert_eq!(plain.status.code(), Some(0), "{plain:?}");
        assert_eq!(plain.stdout, staged.stdout);
        let text = String::from_utf8(plain.stdout).unwrap();
        assert!(
            text.starts_with("diff --git a/index.txt b/index.txt\n"),
            "{text}"
        );
        assert!(text.lines().any(|line| line == "+more"), "{text}");
    }
    // The one answer that changed after 0.3.0, so it is not checked for other binaries.
    if std::env::var_os("BYKIT_DIFF_BIN").is_none() {
        let untracked = "untracked file, no diff: new.txt";
        repo.check(&["--file", "new.txt"], &[untracked]);
    }
}

#[test]
fn both_columns_and_renames() {
    let repo = Repo::new();
    for name in ["both.txt", "old name.txt", "before.txt", "back.txt"] {
        repo.write(name, body(name));
    }
    repo.commit();
    repo.append("both.txt", "staged\n");
    repo.append("back.txt", "staged\n");
    repo.git(&["add", "both.txt", "back.txt"]);
    repo.append("both.txt", "unstaged\n");
    // The working tree is the same as HEAD again; only the index differs.
    repo.write("back.txt", body("back.txt"));
    repo.git(&["mv", "old name.txt", "new name.txt"]);
    repo.git(&["mv", "before.txt", "after.txt"]);
    repo.append("after.txt", "edited after the rename\n");
    // Against HEAD, back.txt has no change: only --staged shows it. A rename has a line of
    // its own, after the other files of its folder.
    repo.check(
        &[],
        &[
            "both.txt +2 -0",
            "before.txt -> after.txt R +1 -0",
            "old name.txt -> new name.txt R +0 -0",
            "untracked: 0",
        ],
    );
    repo.check(
        &["--staged"],
        &[
            "back.txt +1 -0, both.txt +1 -0",
            "before.txt -> after.txt R +0 -0",
            "old name.txt -> new name.txt R +0 -0",
            "untracked: 0",
        ],
    );
}

#[test]
fn paths_and_file() {
    let repo = Repo::new();
    repo.write("top.txt", "1\n2\n3\n");
    repo.write("sub/inner.txt", "a\nb\n");
    repo.commit();
    repo.write("top.txt", "1\ntwo\n3\n");
    repo.write("sub/inner.txt", "a\nb\nstaged\n");
    repo.git(&["add", "sub/inner.txt"]);
    repo.write("sub/new.txt", "new\n");
    repo.write("new.txt", "new\n");
    repo.check(&["sub"], &["sub/ inner.txt +1 -0", "untracked: 1"]);
    repo.check(
        &["top.txt", "sub/inner.txt"],
        &["top.txt +1 -1", "sub/ inner.txt +1 -0", "untracked: 0"],
    );
    repo.check(
        &["*.txt", "--staged"],
        &["sub/ inner.txt +1 -0", "untracked: 2"],
    );
    repo.check(&["absent"], &["untracked: 0"]);
    repo.check(
        &["--file", "top.txt"],
        &[
            "diff --git a/top.txt b/top.txt",
            "--- a/top.txt",
            "+++ b/top.txt",
            "@@ -1,3 +1,3 @@",
            " 1",
            "-2",
            "+two",
            " 3",
        ],
    );
    // --file wins over the path filter.
    repo.check(
        &["top.txt", "--staged", "--file", "sub/inner.txt"],
        &[
            "diff --git a/sub/inner.txt b/sub/inner.txt",
            "--- a/sub/inner.txt",
            "+++ b/sub/inner.txt",
            "@@ -1,2 +1,3 @@",
            " a",
            " b",
            "+staged",
        ],
    );
}

#[test]
fn unusual_names() {
    let repo = Repo::new();
    let mut names = vec![
        "two  spaces.txt",
        "çğış-日本.txt",
        "it's.txt",
        "#hash & semi;colon.txt",
        "-dash.txt",
    ];
    if cfg!(unix) {
        names.extend(["double\"quote.txt", "back\\slash.txt", "tab\there.txt"]);
    }
    for name in &names {
        repo.write(name, body(name));
    }
    repo.commit();
    for name in &names {
        repo.append(name, "more\n");
    }
    repo.write("yeni klasör/ö.txt", "new\n");
    // A name with a control character stands on a line of its own, quoted.
    let mut plain: Vec<&str> = names
        .iter()
        .copied()
        .filter(|n| !n.contains('\t'))
        .collect();
    plain.sort();
    // A line holds up to 120 characters.
    let mut expected: Vec<String> = Vec::new();
    for name in plain {
        let entry = format!("{name} +1 -0");
        match expected.last_mut() {
            Some(line) if line.chars().count() + 2 + entry.chars().count() <= 120 => {
                line.push_str(", ");
                line.push_str(&entry);
            }
            _ => expected.push(entry),
        }
    }
    if cfg!(unix) {
        expected.push("\"tab\\there.txt\" +1 -0".into());
    }
    expected.push("untracked: 1".into());
    let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
    repo.check(&[], &expected);
    repo.check(&["çğış-日本.txt"], &["çğış-日本.txt +1 -0", "untracked: 0"]);
    repo.check(&["--", "-dash.txt"], &["-dash.txt +1 -0", "untracked: 0"]);
}

#[test]
fn no_commits_yet() {
    let repo = Repo::new();
    repo.check(&[], &["untracked: 0"]);
    repo.write("staged.txt", "1\n2\n");
    repo.git(&["add", "staged.txt"]);
    repo.append("staged.txt", "3\n");
    repo.write("new.txt", "new\n");
    // Before the first commit, the list compares the empty tree with the working tree.
    repo.check(&[], &["staged.txt A +3 -0", "untracked: 1"]);
    repo.check(&["--staged"], &["staged.txt A +2 -0", "untracked: 1"]);
}

#[test]
fn nothing_changed() {
    let repo = Repo::new();
    repo.write("same.txt", "same\n");
    repo.commit();
    repo.check(&[], &["untracked: 0"]);
    repo.check(&["--staged"], &["untracked: 0"]);
    repo.check(&["--file", "same.txt"], &["no changes"]);
}

#[test]
fn git_errors_outside_a_repository() {
    let repo = Repo::folder();
    for (args, start) in [
        (&[][..], "error: git exit 128: fatal: not a git repository"),
        (
            &["--staged"][..],
            "error: git exit 128: fatal: not a git repository",
        ),
        (&["--file", "a.txt"][..], "error: git exit "),
    ] {
        let output = repo.command(args).output().unwrap();
        let text = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "diff {args:?}: {text}");
        assert!(output.stdout.is_empty(), "diff {args:?}: {output:?}");
        assert!(text.starts_with(start), "diff {args:?}: {text}");
    }
}

/// A repository whose clean filter (run by git through its own `sh`) stores upper case. Only
/// the added line counts; without the filter, all lines would differ.
fn filtered() -> Repo {
    let repo = Repo::new();
    repo.git(&["config", "filter.upper.clean", "tr a-z A-Z"]);
    repo.git(&["config", "filter.upper.required", "true"]);
    repo.write(".gitattributes", "*.up filter=upper\n");
    repo.write("a.up", "one\ntwo\n");
    repo.commit();
    repo.append("a.up", "three\n");
    repo
}

const FILTERED: [&str; 2] = ["a.up +1 -0", "untracked: 0"];

#[test]
fn clean_filter() {
    let repo = filtered();
    repo.check(&[], &FILTERED);
    repo.check(
        &["--file", "a.up"],
        &[
            "diff --git a/a.up b/a.up",
            "--- a/a.up",
            "+++ b/a.up",
            "@@ -1,2 +1,3 @@",
            " ONE",
            " TWO",
            "+THREE",
        ],
    );
}

/// The user cannot answer while bykit waits for git, and a prompt that is killed at the
/// deadline would leave the terminal hiding what is typed.
#[test]
fn git_is_told_not_to_ask_for_credentials() {
    if std::env::var_os("BYKIT_DIFF_BIN").is_some() {
        eprintln!("note: this is not about the output, so it is skipped for other binaries");
        return;
    }
    let repo = Repo::new();
    let log = r#"echo "$GIT_TERMINAL_PROMPT $GCM_INTERACTIVE" >>.git/seen; cat"#;
    repo.git(&["config", "filter.log.clean", log]);
    repo.git(&["config", "filter.log.required", "true"]);
    repo.write(".gitattributes", "*.txt filter=log\n");
    repo.write("a.txt", "one\n");
    repo.commit();
    repo.append("a.txt", "two\n");
    for args in [&[][..], &["--file", "a.txt"]] {
        repo.remove(".git/seen");
        let output = repo
            .command(args)
            .env("GIT_TERMINAL_PROMPT", "1")
            .env("GCM_INTERACTIVE", "always")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "diff {args:?}: {output:?}");
        let seen = fs::read_to_string(repo.path().join(".git/seen")).unwrap();
        assert!(!seen.is_empty(), "diff {args:?}");
        for line in seen.lines() {
            assert_eq!(line, "0 never", "diff {args:?}");
        }
    }
}

/// git uses bykit's console only if bykit has one. Hosts also start bykit with a hidden
/// console, or with none at all.
#[cfg(windows)]
#[test]
fn hidden_console_or_none() {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    let repo = filtered();
    for flags in [CREATE_NO_WINDOW, DETACHED_PROCESS] {
        let output = repo.command(&[]).creation_flags(flags).output().unwrap();
        check(&output, &[], &FILTERED);
    }
}
