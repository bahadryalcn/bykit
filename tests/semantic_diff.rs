//! `bykit diff --semantic`: the declarations that Git's changes add, remove or edit.
//!
//! Every git and bykit call ignores the user's and the system's git config and all `GIT_*`
//! variables. The first branch is always called `trunk`.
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

const OLD: &str = "fn keep() {\n    1;\n}\n\nfn edit() {\n    old();\n}\n\nfn sign(a: u8) {\n}\n\nfn gone() {\n}\n";
const NEW: &str = "fn keep() {\n    1;\n}\n\nfn edit() {\n    new();\n}\n\nfn sign(a: u16) {\n}\n\nfn fresh() {\n}\n";

impl Repo {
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

    fn bykit(&self, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bykit"));
        self.isolate(&mut command);
        command.arg("diff").arg("--semantic").args(args);
        command.output().unwrap()
    }

    /// `bykit diff --semantic ARGS`, which must succeed: its lines.
    fn lines(&self, args: &[&str]) -> Vec<String> {
        let output = self.bykit(args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// Must fail with exit code 2: the error text.
    fn rejects(&self, args: &[&str]) -> String {
        let output = self.bykit(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
        String::from_utf8_lossy(&output.stderr).into_owned()
    }
}

fn has(lines: &[String], wanted: &str) -> bool {
    lines.iter().any(|line| line == wanted)
}

fn assert_has(lines: &[String], wanted: &[&str]) {
    for want in wanted {
        assert!(has(lines, want), "missing {want:?} in {lines:#?}");
    }
}

#[test]
fn working_tree_changes_name_their_declarations() {
    let repo = Repo::new();
    repo.write("lib.rs", OLD);
    repo.commit("one");
    repo.write("lib.rs", NEW);
    let lines = repo.lines(&[]);
    assert_has(
        &lines,
        &[
            "lib.rs +3 -3",
            "  * 5-7: fn edit()",
            "  ~ 9: fn sign(a: u16)",
            "      was: fn sign(a: u8)",
            "  + 12: fn fresh()",
            "  - (was 12) fn gone()",
        ],
    );
    // `keep` did not change.
    assert!(
        !lines.iter().any(|line| line.contains("keep")),
        "{lines:#?}"
    );
    assert!(
        lines[0].contains("1 changed file · 1 added, 1 removed, 1 signature, 1 edited"),
        "{lines:#?}"
    );
}

#[test]
fn files_that_are_not_compared_say_why() {
    let repo = Repo::new();
    repo.write("img.bin", [0u8, 1, 2, 3]);
    repo.write("notes.txt", "a\nb\n");
    repo.write("lib.rs", "fn a() {}\n");
    repo.commit("one");
    repo.write("img.bin", [0u8, 1, 2, 4]);
    repo.write("notes.txt", "a\nc\n");
    repo.write("untracked.rs", "fn u() {}\n");
    let lines = repo.lines(&[]);
    assert_has(
        &lines,
        &[
            "img.bin  binary, not compared",
            "notes.txt +1 -1  no declaration rules for this file type: line counts only",
            "untracked: 1 (not compared; `git add -N FILE` includes one)",
        ],
    );
    assert!(lines[0].contains("1 not compared"), "{lines:#?}");
    // An untracked file is no added file.
    assert!(
        !lines.iter().any(|line| line.contains("fn u()")),
        "{lines:#?}"
    );
}

#[test]
fn added_and_deleted_files_list_all_their_declarations() {
    let repo = Repo::new();
    repo.write("gone.py", "def a():\n    pass\n\nclass B:\n    pass\n");
    repo.commit("one");
    fs::remove_file(repo.path().join("gone.py")).unwrap();
    repo.write("new.py", "def c():\n    pass\n");
    repo.git(&["add", "-A"]);
    let lines = repo.lines(&["--staged"]);
    assert_has(
        &lines,
        &[
            "gone.py D +0 -5",
            "  - (was 1) def a():",
            "  - (was 4) class B:",
            "new.py A +2 -0",
            "  + 1: def c():",
        ],
    );
}

#[test]
fn staged_only_shows_the_index() {
    let repo = Repo::new();
    repo.write("a.rs", "fn a() {\n    1;\n}\n");
    repo.write("b.rs", "fn b() {\n    1;\n}\n");
    repo.commit("one");
    repo.write("a.rs", "fn a() {\n    2;\n}\n");
    repo.git(&["add", "a.rs"]);
    repo.write("b.rs", "fn b() {\n    2;\n}\n");
    let staged = repo.lines(&["--staged"]);
    assert_has(&staged, &["a.rs +1 -1", "  * 1-3: fn a()"]);
    assert!(
        !staged.iter().any(|line| line.starts_with("b.rs")),
        "{staged:#?}"
    );
    // Without --staged: HEAD against the working tree, both files.
    let all = repo.lines(&[]);
    assert_has(&all, &["a.rs +1 -1", "b.rs +1 -1", "  * 1-3: fn b()"]);
}

#[test]
fn paths_limit_the_files() {
    let repo = Repo::new();
    repo.write("src/a.rs", "fn a() {}\n");
    repo.write("other/b.rs", "fn b() {}\n");
    repo.commit("one");
    repo.write("src/a.rs", "fn a(x: u8) {}\n");
    repo.write("other/b.rs", "fn b(x: u8) {}\n");
    let lines = repo.lines(&["src"]);
    assert_has(&lines, &["src/a.rs +1 -1", "  ~ 1: fn a(x: u8) {}"]);
    assert!(
        !lines.iter().any(|line| line.contains("b.rs")),
        "{lines:#?}"
    );
}

#[test]
fn a_range_and_a_base_compare_commits() {
    let repo = Repo::new();
    repo.write("lib.rs", OLD);
    repo.commit("one");
    repo.git(&["checkout", "-qb", "topic"]);
    repo.write("lib.rs", NEW);
    repo.commit("two");
    let range = repo.lines(&["trunk..topic"]);
    assert_has(&range, &["lib.rs +3 -3", "  + 12: fn fresh()"]);
    let base = repo.lines(&["--base", "trunk"]);
    assert!(base[1].starts_with("base: "), "{base:#?}");
    assert_has(&base, &["lib.rs +3 -3", "  - (was 12) fn gone()"]);
    // Nothing changed since HEAD.
    assert_eq!(repo.lines(&[]), ["no changes"]);
}

#[test]
fn a_repository_without_commits_compares_with_the_empty_tree() {
    let repo = Repo::new();
    repo.write("a.rs", "fn a() {}\n");
    repo.git(&["add", "a.rs"]);
    let lines = repo.lines(&[]);
    assert_has(&lines, &["a.rs A +1 -0", "  + 1: fn a() {}"]);
}

#[test]
fn incompatible_flags_are_rejected() {
    let repo = Repo::new();
    repo.write("a.rs", "fn a() {}\n");
    repo.commit("one");
    repo.write("a.rs", "fn a() {}\nfn b() {}\n");
    repo.commit("two");
    for args in [
        &["--file", "a.rs"][..],
        &["--name-only"],
        &["--status"],
        &["--conflicts"],
    ] {
        repo.rejects(args);
    }
    let error = repo.rejects(&["HEAD~1..HEAD", "--staged"]);
    assert!(error.contains("--staged or --base"), "{error}");
    let error = repo.rejects(&["HEAD~1..HEAD", "--base", "trunk"]);
    assert!(error.contains("--staged or --base"), "{error}");
    let error = repo.rejects(&["--base=-x"]);
    assert!(error.contains("cannot start with '-'"), "{error}");
}

/// A Rust file of about `bytes` bytes: `fn NAME(PARAM) {}` on its first line, then comments
/// that differ from those of every other file.
fn large_source(name: &str, param: &str, bytes: usize) -> String {
    let mut text = format!("fn {name}({param}) {{}}\n");
    let mut line = 0;
    while text.len() < bytes {
        text.push_str(&format!(
            "// {name} filler line {line:08} ............................\n"
        ));
        line += 1;
    }
    text
}

#[test]
fn stored_versions_past_one_batch_are_read_in_several_and_each_file_keeps_its_own() {
    // 8 files of about 1.9 MiB, both sides stored (--staged): about 30 MiB, more than one
    // `git cat-file --batch` group of 24 MiB holds. Every file must still be compared, with
    // its own two versions.
    let repo = Repo::new();
    let size = 1_900_000;
    let names: Vec<String> = (0..8).map(|n| format!("f{n}")).collect();
    for name in &names {
        repo.write(&format!("{name}.rs"), large_source(name, "a: u8", size));
    }
    repo.commit("one");
    for name in &names {
        repo.write(&format!("{name}.rs"), large_source(name, "a: u16", size));
    }
    repo.git(&["add", "-A"]);
    let lines = repo.lines(&["--staged"]);
    for name in &names {
        let head = format!("{name}.rs +1 -1");
        let at = lines
            .iter()
            .position(|line| *line == head)
            .unwrap_or_else(|| panic!("missing {head:?} in {:#?}", &lines[..lines.len().min(40)]));
        assert_eq!(lines[at + 1], format!("  ~ 1: fn {name}(a: u16) {{}}"));
        assert_eq!(lines[at + 2], format!("      was: fn {name}(a: u8) {{}}"));
    }
    assert!(
        lines[0].contains("8 changed files · 0 added, 0 removed, 8 signatures, 0 edited"),
        "{}",
        lines[0]
    );
    assert!(!lines[0].contains("not compared"), "{}", lines[0]);
}

#[test]
fn files_with_the_same_stored_version_are_each_compared() {
    // Equal content is one Git object, which is read once for both files.
    let repo = Repo::new();
    repo.write("a.rs", "fn same() {\n    1;\n}\n");
    repo.write("b.rs", "fn same() {\n    1;\n}\n");
    repo.commit("one");
    repo.write("a.rs", "fn same() {\n    2;\n}\n");
    repo.write("b.rs", "fn other() {\n    1;\n}\n");
    repo.git(&["add", "-A"]);
    for args in [&["--staged"][..], &[]] {
        let lines = repo.lines(args);
        assert_has(
            &lines,
            &[
                "a.rs +1 -1",
                "  * 1-3: fn same()",
                "b.rs +1 -1",
                "  + 1: fn other()",
                "  - (was 1) fn same()",
            ],
        );
    }
}

#[test]
fn a_stored_version_past_the_file_limit_is_not_read() {
    let repo = Repo::new();
    repo.write(
        "big.rs",
        large_source("big", "a: u8", 2 * 1024 * 1024 + 100),
    );
    repo.write("small.rs", "fn small() {}\n");
    repo.commit("one");
    repo.write(
        "big.rs",
        large_source("big", "a: u16", 2 * 1024 * 1024 + 100),
    );
    repo.write("small.rs", "fn small(a: u8) {}\n");
    repo.git(&["add", "-A"]);
    let lines = repo.lines(&["--staged"]);
    let big = lines
        .iter()
        .find(|line| line.starts_with("big.rs"))
        .unwrap_or_else(|| panic!("{lines:#?}"));
    assert!(
        big.contains("too large (") && big.ends_with("limit 2 MiB), not compared"),
        "{big}"
    );
    assert_has(&lines, &["small.rs +1 -1", "  ~ 1: fn small(a: u8) {}"]);
    assert!(lines[0].contains("1 not compared"), "{}", lines[0]);
}
