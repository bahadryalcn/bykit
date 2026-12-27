//! Git history, blame, revision reads, and diffs in temporary repositories that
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
        repo.git(&["init", "-q", "-b", "main"]);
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

#[test]
fn read_at_revision_uses_the_requested_blob_for_every_view() {
    let repo = Repo::new();
    let old = "fn historical() {\r\n    println!(\"old\");\r\n}\r\n";
    repo.write("src/old file.rs", old);
    let tagged = repo.ok(&["read", "src/old file.rs", "--lines", "2:2", "--tag"]);
    repo.commit("Add old file", "Ada", "2026-11-01");
    repo.git(&["mv", "src/old file.rs", "src/live.rs"]);
    repo.write("src/live.rs", "fn live() {}\n");
    repo.commit("Replace old file", "Bo", "2026-11-02");

    let line = repo.ok(&[
        "read",
        "src/old file.rs",
        "--rev",
        "HEAD~1",
        "--lines",
        "2:2",
        "--line-numbers",
    ]);
    assert_eq!(&line[..], &tagged[1..]);
    assert_eq!(
        repo.ok(&["read", "src/old file.rs", "--rev", ":/Add old file"]),
        old.lines().collect::<Vec<_>>()
    );
    assert!(repo
        .ok(&[
            "read",
            "src/old file.rs",
            "--rev",
            "HEAD~1",
            "--around",
            "println"
        ])
        .join("\n")
        .contains("match 1/1 at line 2"));
    assert_eq!(
        repo.ok_in(
            "src",
            &[
                "read",
                "./old file.rs",
                "--rev",
                "HEAD~1",
                "--lines",
                "2:2",
                "--tag"
            ]
        ),
        tagged
    );
    assert_eq!(
        repo.ok_in(
            "src",
            &[
                "read",
                "../src/old file.rs",
                "--rev",
                "HEAD~1",
                "--line-numbers",
                "--symbol",
                "historical"
            ]
        )
        .len(),
        3
    );
    let absolute = repo.path().join("src/old file.rs");
    for path in [absolute.to_str().unwrap(), "src/old file.rs"] {
        let lines = repo.ok(&["read", path, "--rev", "HEAD~1", "--outline"]);
        assert!(lines.join("\n").contains("historical"), "{lines:?}");
    }
    // A file that still exists, by an absolute path that only matches Git's root once its
    // folders are resolved: the root through a link (macOS temp folders are under the `/var`
    // link, too) or, on Windows, by its short name.
    #[cfg(unix)]
    let outside = tempdir().unwrap();
    #[cfg(unix)]
    let linked = {
        let link = outside.path().join("repo");
        std::os::unix::fs::symlink(repo.path(), &link).unwrap();
        Some(link.join("src/live.rs"))
    };
    #[cfg(not(unix))]
    let linked: Option<std::path::PathBuf> = None;
    for path in std::iter::once(repo.path().join("src/live.rs")).chain(linked) {
        let lines = repo.ok(&["read", path.to_str().unwrap(), "--rev", "HEAD"]);
        assert_eq!(lines, ["fn live() {}"], "{path:?}");
    }
    #[cfg(windows)]
    assert_eq!(
        repo.ok(&[
            "read",
            "src\\old file.rs",
            "--rev",
            "HEAD~1",
            "--lines",
            "2:2",
            "--line-numbers"
        ]),
        line
    );
    for (file, rev) in [
        ("src/live.rs", "missing-ref"),
        ("missing.txt", "HEAD"),
        ("src", "HEAD"),
    ] {
        let message = repo.usage(&["read", file, "--rev", rev]);
        assert!(
            message.contains("no file") && message.contains(rev),
            "{message}"
        );
    }
}

#[test]
fn read_at_revision_preserves_non_utf8_blob_bytes() {
    let repo = Repo::new();
    let bytes = [0xff, 0xfe, b'x', 0, b'\r', 0, b'\n', 0, b'y', 0];
    fs::write(repo.path().join("utf16.txt"), bytes).unwrap();
    repo.commit("Add UTF-16 file", "Ada", "2026-11-01");
    let args = ["read", "utf16.txt", "--lines", "1:2", "--tag"];
    let tagged = repo.ok(&args);
    assert_eq!(
        repo.ok(&[args.as_slice(), &["--rev", "HEAD"]].concat()),
        tagged
    );
}

#[test]
fn diff_double_and_triple_dot_compare_the_right_trees() {
    let repo = Repo::new();
    repo.write("src/shared.txt", "base\n");
    repo.commit("Base", "Ada", "2026-11-01");
    repo.git(&["branch", "topic"]);
    repo.write("main only.txt", "main\n");
    repo.commit("Main", "Ada", "2026-11-02");
    repo.git(&["switch", "topic"]);
    repo.write("src/shared.txt", "base\ntopic\n");
    repo.commit("Topic", "Bo", "2026-11-03");
    repo.write("src/shared.txt", "uncommitted\n");
    repo.write("untracked.txt", "untracked\n");

    assert_eq!(
        repo.ok(&["diff", "main..HEAD"]),
        ["main only.txt D +0 -1", "src/ shared.txt +1 -0"],
    );
    assert_eq!(repo.ok(&["diff", "main...HEAD"]), ["src/ shared.txt +1 -0"]);
    assert_eq!(
        repo.ok(&["diff", "main..HEAD", "src"]),
        ["src/ shared.txt +1 -0"]
    );
    let patch = repo.ok_in("src", &["diff", "main..HEAD", "--file", "shared.txt"]);
    assert_eq!(patch[0], "diff --git a/src/shared.txt b/src/shared.txt");
    assert!(patch.iter().any(|line| line == "+topic"), "{patch:?}");
    assert!(
        patch.iter().all(|line| !line.contains("uncommitted")),
        "{patch:?}"
    );
    assert_eq!(repo.ok(&["diff", "HEAD..HEAD"]), ["no changes"]);
    for option in ["--base", "--staged", "--conflicts"] {
        let mut args = vec!["diff", "main..HEAD", option];
        if option == "--base" {
            args.push("main");
        }
        assert!(repo
            .usage(&args)
            .contains("a diff range cannot be combined"));
    }
}

#[test]
fn committed_diff_and_pathless_history_share_paging() {
    let repo = Repo::new();
    repo.write("base.txt", "base\n");
    repo.commit("Base", "Ada", "2026-11-01");
    for index in 1..=8 {
        repo.write(
            &format!("long file for pagination number {index}.txt"),
            "text\n",
        );
        repo.commit(
            &format!("Commit with a long description {index}"),
            "Ada",
            "2026-11-02",
        );
    }
    for (args, total) in [(&["diff", "HEAD~8..HEAD"][..], 8), (&["history"][..], 9)] {
        let output = repo.bykit(
            "",
            &[&["--json", "--budget", "220", "--page", "2"][..], args].concat(),
        );
        assert!(output.status.success(), "{output:?}");
        let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(result["page"], 2, "{result}");
        assert_eq!(result["total"], total, "{result}");
    }
}

#[test]
fn diff_conflicts_reports_each_hunk_and_markerless_files() {
    let repo = Repo::new();
    repo.git(&["config", "merge.conflictstyle", "diff3"]);
    repo.write(".gitattributes", "src/*.txt conflict-marker-size=10\n");
    let content = |word: &str| {
        (1..=30)
            .map(|line| {
                if matches!(line, 2 | 22) {
                    format!("{word}\n")
                } else {
                    format!("line {line}\n")
                }
            })
            .collect::<String>()
    };
    repo.write("src/with space.txt", &content("base"));
    repo.write("markerless.txt", "base\n");
    repo.commit("Base", "Ada", "2026-11-01");
    assert_eq!(repo.ok(&["diff", "--conflicts"]), ["no conflicts"]);

    repo.git(&["switch", "-c", "topic"]);
    repo.write("src/with space.txt", &content("topic"));
    repo.git(&["rm", "markerless.txt"]);
    repo.commit("Topic", "Ada", "2026-11-02");
    repo.git(&["switch", "main"]);
    repo.write("src/with space.txt", &content("main"));
    repo.write("markerless.txt", "main\n");
    repo.commit("Main", "Bo", "2026-11-03");
    let mut merge = Command::new("git");
    repo.isolate(&mut merge);
    let output = merge.args(["merge", "topic"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");

    let hunks = "src/with space.txt  U  L2-L8, L28-L34";
    let markerless = "markerless.txt  U  no conflict markers";
    assert_eq!(
        repo.ok_in("src", &["diff", "--conflicts"]),
        [markerless, hunks]
    );
    assert_eq!(
        repo.ok_in("src", &["diff", "--conflicts", "--file", "with space.txt"]),
        [hunks]
    );
    repo.git(&["add", "src/with space.txt"]);
    assert_eq!(repo.ok(&["diff", "--conflicts"]), [markerless]);
}

#[test]
fn repo_wide_history_sums_all_files_even_from_a_subdirectory() {
    let repo = sample();
    repo.write("notes.txt", "one\ntwo\n");
    repo.write("src/app.txt", "one\nTWO\nthree\nfour\n");
    repo.commit("Update app and notes", "Ada", "2026-12-01");
    let rows = repo.ok_in("src", &["history"]);
    assert_eq!(rows.len(), 4, "{rows:?}");
    assert_eq!(
        rows[0],
        format!(
            "{} · 2026-12-01 · Ada · Update app and notes · +2/-1",
            repo.short("HEAD")
        )
    );
    repo.usage(&["history", "--blame"]);
    repo.usage(&["history", "--lines", "1:2"]);
    assert_eq!(Repo::new().ok(&["history"]), ["0 commits for repository"]);
}

#[test]
fn history_pickaxe_tracks_literal_count_changes_and_path_filters() {
    let repo = Repo::new();
    repo.write("src/app.txt", "keep\n--literal.*\n");
    repo.commit("Add literal", "Ada", "2026-11-01");
    repo.write("src/app.txt", "change surrounding text\n--literal.*\n");
    repo.write("notes.txt", "--literal.*\n");
    repo.commit("Add literal to notes", "Ada", "2026-11-02");
    repo.write("src/app.txt", "change surrounding text\n");
    repo.commit("Remove literal from app", "Ada", "2026-11-03");
    repo.git(&["rm", "src/app.txt"]);
    repo.commit("Delete app", "Ada", "2026-11-04");
    let rows = repo.ok(&["history", "-S", "--literal.*"]);
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(
        rows[0].contains("Remove literal from app · +0/-1"),
        "{rows:?}"
    );
    assert!(rows[1].contains("Add literal to notes"), "{rows:?}");
    assert!(rows[2].contains("Add literal"), "{rows:?}");
    assert_eq!(
        repo.ok(&["history", "src/app.txt", "--search", "--literal.*"]),
        [rows[0].as_str(), rows[2].as_str()]
    );
    assert_eq!(
        repo.ok(&["history", "src/app.txt", "-S", "absent"]),
        ["0 commits for src/app.txt"]
    );
    assert!(repo
        .usage(&["history", "missing.txt", "-S", "absent"])
        .contains("no such path"));
    let renamed = sample();
    let rows = renamed.ok(&["history", "src/app.txt", "-S", "one"]);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("Add app"), "{rows:?}");
}
