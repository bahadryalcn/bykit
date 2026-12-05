//! `bykit history`: compact Git history and blame summaries in temporary repositories that
//! ignore the user's and the system's git config and all `GIT_*` variables.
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

    fn write(&self, name: &str, data: &str) {
        let path = self.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }

    /// Commits everything as `author` on `date` (YYYY-MM-DD, noon UTC).
    fn commit(&self, message: &str, author: &str, date: &str) {
        self.git(&["add", "-A"]);
        let when = format!("{date}T12:00:00+0000");
        let mut command = Command::new("git");
        self.isolate(&mut command);
        let output = command
            .env("GIT_AUTHOR_DATE", &when)
            .env("GIT_COMMITTER_DATE", &when)
            .args(["commit", "-qm", message])
            .arg(format!("--author={author} <{author}@example.invalid>"))
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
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
            .env("BYKIT_STATS", "off")
            .env("APPDATA", home)
            .env("LOCALAPPDATA", home)
            .env("XDG_STATE_HOME", home)
            .env("XDG_CONFIG_HOME", home)
            .env("HOME", home);
    }

    fn git(&self, args: &[&str]) -> String {
        let mut command = Command::new("git");
        self.isolate(&mut command);
        let output = command.args(args).output().unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn short(&self, rev: &str) -> String {
        self.git(&["rev-parse", "--short", rev])
    }

    fn bykit(&self, dir: &str, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bykit"));
        self.isolate(&mut command);
        command.current_dir(self.path().join(dir)).args(args);
        command.output().unwrap()
    }

    /// `bykit ARGS` must succeed; returns its lines.
    fn ok(&self, args: &[&str]) -> Vec<String> {
        self.ok_in("", args)
    }

    fn ok_in(&self, dir: &str, args: &[&str]) -> Vec<String> {
        let output = self.bykit(dir, args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(String::from)
            .collect()
    }

    /// `bykit ARGS` must exit with 2; returns everything it printed.
    fn usage(&self, args: &[&str]) -> String {
        let output = self.bykit("", args);
        assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    }
}

/// Three commits on `src/app.txt`, the first under the name `app.txt`.
fn sample() -> Repo {
    let repo = Repo::new();
    repo.write("app.txt", "one\ntwo\nthree\n");
    repo.commit("Add app", "Ada", "2026-11-01");
    fs::create_dir(repo.path().join("src")).unwrap();
    repo.git(&["mv", "app.txt", "src/app.txt"]);
    repo.commit("Move app into src", "Bo", "2026-11-15");
    repo.write("src/app.txt", "one\nTWO\nthree\nfour\nfive\n");
    repo.commit("Change two, add four and five", "Cy", "2026-11-30");
    repo
}

#[test]
fn history_lists_commits_newest_first_and_follows_renames() {
    let repo = sample();
    let lines = repo.ok(&["history", "src/app.txt"]);
    assert_eq!(
        lines,
        [
            format!(
                "{} · 2026-11-30 · Cy · Change two, add four and five · +3/-1",
                repo.short("HEAD")
            ),
            format!(
                "{} · 2026-11-15 · Bo · Move app into src · +0/-0",
                repo.short("HEAD~1")
            ),
            format!(
                "{} · 2026-11-01 · Ada · Add app · +3/-0",
                repo.short("HEAD~2")
            ),
        ]
    );
}

#[test]
fn history_of_lines_lists_only_commits_that_touched_them() {
    let repo = sample();
    let lines = repo.ok(&["history", "src/app.txt", "--lines", "4:5"]);
    assert_eq!(
        lines,
        [format!(
            "{} · 2026-11-30 · Cy · Change two, add four and five · +2/-0",
            repo.short("HEAD")
        )]
    );
    // From a subdirectory the path is relative to it, as in other commands.
    let lines = repo.ok_in("src", &["history", "app.txt", "--lines", "1:1"]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("Add app · +1/-0"), "{lines:?}");
}

#[test]
fn limit_cuts_the_list_and_says_how_to_see_more() {
    let repo = sample();
    let lines = repo.ok(&["history", "src/app.txt", "--limit", "1"]);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].contains("· Cy ·"), "{lines:?}");
    assert_eq!(lines[1], "… older commits: --limit 2");
}

#[test]
fn blame_collapses_consecutive_lines_of_one_commit() {
    let repo = sample();
    let head = repo.short("HEAD");
    let first = repo.short("HEAD~2");
    assert_eq!(
        repo.ok(&["history", "src/app.txt", "--blame"]),
        [
            format!("L1  {first}  2026-11-01  Ada  Add app"),
            format!("L2  {head}  2026-11-30  Cy  Change two, add four and five"),
            format!("L3  {first}  2026-11-01  Ada  Add app"),
            format!("L4-L5  {head}  2026-11-30  Cy  Change two, add four and five"),
        ]
    );
    assert_eq!(
        repo.ok(&["history", "src/app.txt", "--blame", "--lines", "3:4"]),
        [
            format!("L3  {first}  2026-11-01  Ada  Add app"),
            format!("L4  {head}  2026-11-30  Cy  Change two, add four and five"),
        ]
    );
}

#[test]
fn blame_shows_uncommitted_lines() {
    let repo = sample();
    repo.write("src/app.txt", "one\nTWO\nthree\nfour\nfive\nsix\n");
    let lines = repo.ok(&["history", "src/app.txt", "--blame", "--lines", "6:6"]);
    assert_eq!(lines, ["L6  0000000  -  uncommitted  (working tree)"]);
}

#[test]
fn json_wraps_the_rows() {
    let repo = sample();
    let output = repo.bykit("", &["--json", "history", "src/app.txt", "--limit", "1"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let text = value["output"].as_str().unwrap();
    assert!(text.starts_with(&repo.short("HEAD")), "{text}");
    assert!(text.contains("+3/-1"), "{text}");
}

#[test]
fn usage_errors_exit_2() {
    let repo = sample();
    for range in ["5:2", "0:1", "x", "1:y"] {
        let text = repo.usage(&["history", "src/app.txt", "--lines", range]);
        assert!(text.contains("--lines"), "{range}: {text}");
    }
    let text = repo.usage(&["history", "src/app.txt", "--lines", "90:99"]);
    assert!(text.contains("has only 5 lines"), "{text}");
    let text = repo.usage(&["history", "missing.txt"]);
    assert!(text.contains("no such path"), "{text}");
    let text = repo.usage(&["history", "missing.txt", "--blame"]);
    assert!(text.contains("no such file"), "{text}");
    let text = repo.usage(&["history", "src"]);
    assert!(text.contains("directory"), "{text}");
    repo.write("new.txt", "x\n");
    let text = repo.usage(&["history", "new.txt", "--blame"]);
    assert!(text.contains("no such path"), "{text}");
    repo.usage(&["history", "src/app.txt", "--limit", "0"]);
}

#[test]
fn outside_a_repository_is_a_usage_error() {
    let folder = Repo::folder();
    folder.write("a.txt", "x\n");
    let text = folder.usage(&["history", "a.txt"]);
    assert!(text.contains("not inside a git working tree"), "{text}");
}

#[test]
fn untracked_file_has_no_commits() {
    let repo = sample();
    repo.write("new.txt", "x\n");
    assert_eq!(repo.ok(&["history", "new.txt"]), ["0 commits for new.txt"]);
}
