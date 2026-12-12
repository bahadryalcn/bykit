//! `bykit read FILE --changes`: the whole file once, then only the lines that changed since
//! the read before, from a baseline of line digests that never holds the text.
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};
use tempfile::{tempdir, TempDir};

struct Sandbox {
    root: TempDir,
    home: TempDir,
}

/// What a call printed.
struct Answer {
    code: i32,
    out: String,
    err: String,
}

impl Sandbox {
    fn new() -> Self {
        Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
        }
    }

    fn write(&self, name: &str, data: impl AsRef<[u8]>) {
        fs::write(self.root.path().join(name), data).unwrap();
    }

    fn command(&self, args: &[&str]) -> Command {
        let home = self.home.path();
        let mut command = Command::new(env!("CARGO_BIN_EXE_bykit"));
        command
            .current_dir(self.root.path())
            .env("BYKIT_STATS", "off")
            .env("APPDATA", home)
            .env("LOCALAPPDATA", home)
            .env("XDG_CONFIG_HOME", home)
            .env("XDG_STATE_HOME", home)
            .env("HOME", home)
            .arg("read")
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    /// `bykit read ARGS`, killed after a minute so that a read that blocks fails the test.
    fn read(&self, args: &[&str]) -> Answer {
        let mut child = self.command(args).spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs(60);
        while child.try_wait().unwrap().is_none() {
            if Instant::now() > deadline {
                let _ = child.kill();
                panic!("bykit read {args:?} did not finish");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        answer(child.wait_with_output().unwrap())
    }

    /// Must succeed: stdout.
    fn ok(&self, args: &[&str]) -> String {
        let answer = self.read(args);
        assert_eq!(answer.code, 0, "{args:?}: {}{}", answer.out, answer.err);
        answer.out
    }

    /// Must fail with exit code 2: stderr.
    fn rejects(&self, args: &[&str]) -> String {
        let answer = self.read(args);
        assert_eq!(answer.code, 2, "{args:?}: {}{}", answer.out, answer.err);
        answer.err
    }

    /// Where the baselines are: `bykit/read-changes` below LOCALAPPDATA or XDG_STATE_HOME.
    fn state(&self) -> PathBuf {
        self.home.path().join("bykit").join("read-changes")
    }

    fn state_files(&self) -> Vec<PathBuf> {
        match fs::read_dir(self.state()) {
            Ok(entries) => entries.map(|entry| entry.unwrap().path()).collect(),
            Err(_) => Vec::new(),
        }
    }
}

fn answer(output: Output) -> Answer {
    Answer {
        code: output.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&output.stdout).into_owned(),
        err: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// Every file below `dir`, however deep.
fn all_files(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return found;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(all_files(&path));
        } else {
            found.push(path);
        }
    }
    found
}

#[test]
fn the_first_read_is_whole_and_later_ones_only_show_changed_lines() {
    let sandbox = Sandbox::new();
    sandbox.write("a.txt", "one\ntwo\nthree\n");
    let first = sandbox.ok(&["a.txt", "--changes"]);
    assert!(first.contains("baseline saved, 3 lines"), "{first}");
    for line in ["1: one", "2: two", "3: three"] {
        assert!(first.contains(line), "{first}");
    }

    let same = sandbox.ok(&["a.txt", "--changes"]);
    assert!(same.contains("no changes"), "{same}");
    assert!(!same.contains("1: one"), "{same}");

    sandbox.write("a.txt", "one\nTWO\nthree\nfour\n");
    let changed = sandbox.ok(&["a.txt", "--changes"]);
    for want in [
        "@@ 2 changed (was 2)",
        "2: TWO",
        "@@ 4 added",
        "4: four",
        "read 3",
    ] {
        assert!(changed.contains(want), "{want:?} in {changed}");
    }
    // Unchanged lines are not shown again.
    assert!(!changed.contains("1: one"), "{changed}");
    assert!(!changed.contains("3: three"), "{changed}");

    sandbox.write("a.txt", "one\nfour\n");
    let removed = sandbox.ok(&["a.txt", "--changes"]);
    assert!(
        removed.contains("@@ 2 lines removed (was 2-3), now after line 1"),
        "{removed}"
    );
}

#[test]
fn a_plain_read_keeps_no_state() {
    let sandbox = Sandbox::new();
    sandbox.write("a.txt", "one\n");
    sandbox.ok(&["a.txt"]);
    sandbox.ok(&["a.txt", "--lines", "1:1"]);
    assert!(!sandbox.state().exists());
    assert!(
        !all_files(sandbox.home.path())
            .iter()
            .any(|path| path.to_string_lossy().contains("read-changes")),
        "a plain read made --changes state"
    );
}

#[test]
fn the_baseline_holds_no_text_path_or_scope() {
    let sandbox = Sandbox::new();
    let secret = "API_KEY=hunter2-very-secret-value";
    sandbox.write("secret.env", format!("{secret}\nPLAIN=1\n"));
    sandbox.ok(&[
        "secret.env",
        "--changes",
        "--changes-scope",
        "agent-scope-name",
    ]);
    sandbox.write(
        "secret.env",
        format!("{secret}\nPLAIN=2\nTOKEN=another-secret-token\n"),
    );
    let changed = sandbox.ok(&[
        "secret.env",
        "--changes",
        "--changes-scope",
        "agent-scope-name",
    ]);
    assert!(
        changed.contains("3: TOKEN=another-secret-token"),
        "{changed}"
    );
    let files = sandbox.state_files();
    assert!(!files.is_empty());
    let root = sandbox.root.path().to_string_lossy().into_owned();
    for path in &files {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            name.ends_with(".json") || name.ends_with(".lock"),
            "unexpected state file {name}"
        );
        let data = String::from_utf8_lossy(&fs::read(path).unwrap()).into_owned();
        for private in [
            "hunter2",
            "API_KEY",
            "another-secret-token",
            "PLAIN",
            "secret.env",
            "agent-scope-name",
            root.as_str(),
        ] {
            assert!(!data.contains(private), "{name} holds {private:?}: {data}");
            assert!(!name.contains(private), "{name} names {private:?}");
        }
    }
}

#[test]
fn scopes_are_separate_and_a_reset_starts_again() {
    let sandbox = Sandbox::new();
    sandbox.write("a.txt", "one\ntwo\n");
    sandbox.ok(&["a.txt", "--changes"]);
    sandbox.write("a.txt", "one\nTWO\n");
    let other = sandbox.ok(&["a.txt", "--changes", "--changes-scope", "other"]);
    assert!(other.contains("baseline saved"), "{other}");
    assert!(other.contains("(scope other)"), "{other}");
    let default = sandbox.ok(&["a.txt", "--changes"]);
    assert!(default.contains("@@ 2 changed (was 2)"), "{default}");
    let reset = sandbox.ok(&["a.txt", "--changes", "--changes-reset"]);
    assert!(reset.contains("baseline saved"), "{reset}");
    assert!(
        reset.contains("1: one") && reset.contains("2: TWO"),
        "{reset}"
    );
    let after = sandbox.ok(&["a.txt", "--changes"]);
    assert!(
        after.contains("no changes") && after.contains("read 2"),
        "{after}"
    );
}

#[test]
fn a_page_shows_the_same_answer_and_never_moves_the_baseline() {
    let sandbox = Sandbox::new();
    let text: String = (1..=200)
        .map(|n| format!("line {n:03} with some text to fill the page\n"))
        .collect();
    sandbox.write("big.txt", &text);
    let error = sandbox.rejects(&["big.txt", "--changes", "--page", "1"]);
    assert!(error.contains("no --changes baseline"), "{error}");
    assert!(sandbox
        .state_files()
        .iter()
        .all(|path| !path.to_string_lossy().ends_with(".json")));

    let first = sandbox.ok(&["big.txt", "--changes", "--budget", "1000"]);
    assert!(first.contains("1: line 001"), "{first}");
    assert!(!first.contains("200: line 200"), "{first}");
    let second = sandbox.ok(&["big.txt", "--changes", "--budget", "1000", "--page", "2"]);
    assert!(!second.contains("1: line 001"), "{second}");
    assert!(second.contains("first read of this baseline"), "{second}");

    let changed_text = text.replace("line 005 with", "line 005 now with");
    sandbox.write("big.txt", &changed_text);
    let changed = sandbox.ok(&["big.txt", "--changes"]);
    assert!(changed.contains("@@ 5 changed (was 5)"), "{changed}");
    // A page of that answer, twice: the baseline did not move.
    for _ in 0..2 {
        let again = sandbox.ok(&["big.txt", "--changes", "--page", "1"]);
        assert!(again.contains("@@ 5 changed (was 5)"), "{again}");
        assert!(again.contains("5: line 005 now with"), "{again}");
    }

    // A file that changed since: no page of an answer that no longer fits it.
    let newer = changed_text.replace("line 007 with", "line 007 now with");
    sandbox.write("big.txt", &newer);
    let error = sandbox.rejects(&["big.txt", "--changes", "--page", "1"]);
    assert!(
        error.contains("changed since its last --changes read"),
        "{error}"
    );
    let next = sandbox.ok(&["big.txt", "--changes"]);
    assert!(next.contains("@@ 7 changed (was 7)"), "{next}");
    assert!(!next.contains("@@ 5 changed"), "{next}");
    let error = sandbox.rejects(&["big.txt", "--changes", "--changes-reset", "--page", "1"]);
    assert!(
        error.contains("--changes-reset cannot be combined with --page"),
        "{error}"
    );
}

#[test]
fn a_failed_read_keeps_the_baseline() {
    let sandbox = Sandbox::new();
    sandbox.write("a.txt", "a\nb\n");
    sandbox.ok(&["a.txt", "--changes"]);
    sandbox.write("a.txt", b"a\n\xc3\x28\n");
    let failed = sandbox.read(&["a.txt", "--changes"]);
    assert_ne!(failed.code, 0, "{}", failed.out);
    sandbox.write("a.txt", "a\nB\n");
    let changed = sandbox.ok(&["a.txt", "--changes"]);
    assert!(changed.contains("read 2,"), "{changed}");
    assert!(changed.contains("@@ 2 changed (was 2)"), "{changed}");
}

#[test]
fn a_broken_baseline_is_replaced_and_said_so() {
    let sandbox = Sandbox::new();
    sandbox.write("a.txt", "a\n");
    sandbox.ok(&["a.txt", "--changes"]);
    let states: Vec<_> = sandbox
        .state_files()
        .into_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    assert_eq!(states.len(), 1);
    fs::write(&states[0], "{broken").unwrap();
    let again = sandbox.ok(&["a.txt", "--changes"]);
    assert!(again.contains("baseline saved"), "{again}");
    assert!(
        again.contains("could not be read and was replaced"),
        "{again}"
    );
    assert!(again.contains("1: a"), "{again}");
}

#[test]
fn invalid_input_is_rejected_without_state() {
    let sandbox = Sandbox::new();
    sandbox.write("a.txt", "a\nb\n");
    sandbox.write("b.txt", "b\n");
    fs::create_dir(sandbox.root.path().join("dir")).unwrap();
    let error = sandbox.rejects(&["dir", "--changes"]);
    assert!(error.contains("is a directory"), "{error}");
    let error = sandbox.rejects(&["a.txt", "b.txt", "--changes"]);
    assert!(error.contains("--changes reads one FILE"), "{error}");
    let error = sandbox.rejects(&["a.txt:1-2", "--changes"]);
    assert!(error.contains("line range"), "{error}");
    let error = sandbox.rejects(&["missing.txt", "--changes"]);
    assert!(error.contains("file not found"), "{error}");
    for scope in ["../x", ".hidden", "a b", ""] {
        let error = sandbox.rejects(&["a.txt", "--changes", "--changes-scope", scope]);
        assert!(
            error.contains("--changes-scope needs"),
            "{scope:?}: {error}"
        );
    }
    // Flags that select another view, and the --changes flags without it.
    for args in [
        &["a.txt", "--changes", "--lines", "1:2"][..],
        &["a.txt", "--changes", "--symbol", "x"],
        &["a.txt", "--changes", "--outline"],
        &["a.txt", "--changes", "--rev", "HEAD"],
        &["a.txt", "--changes", "--tag"],
        &["a.txt", "--changes", "--around", "a"],
        &["a.txt", "--changes", "--no-line-numbers"],
        &["a.txt", "--changes-reset"],
        &["a.txt", "--changes-scope", "x"],
    ] {
        sandbox.rejects(args);
    }
    assert!(
        sandbox.state_files().is_empty(),
        "{:?}",
        sandbox.state_files()
    );
}

#[test]
fn a_file_past_the_limit_is_refused() {
    let sandbox = Sandbox::new();
    let big = vec![b'a'; 8 * 1024 * 1024 + 1];
    sandbox.write("big.txt", big);
    let error = sandbox.rejects(&["big.txt", "--changes"]);
    assert!(error.contains("more than --changes reads"), "{error}");
    assert!(sandbox.state_files().is_empty());
}

#[cfg(unix)]
#[test]
fn a_device_or_fifo_is_refused_before_it_is_opened() {
    let sandbox = Sandbox::new();
    let error = sandbox.rejects(&["/dev/null", "--changes"]);
    assert!(error.contains("not a regular file"), "{error}");
    // Opening a FIFO without a writer would block: it must be refused, not read.
    let fifo = sandbox.root.path().join("pipe");
    let made = Command::new("mkfifo").arg(&fifo).status();
    if made.is_ok_and(|status| status.success()) {
        let error = sandbox.rejects(&["pipe", "--changes"]);
        assert!(error.contains("not a regular file"), "{error}");
    }
    assert!(sandbox.state_files().is_empty());
}

#[test]
fn reads_at_the_same_time_lose_no_update() {
    let sandbox = Sandbox::new();
    sandbox.write("a.txt", "a\nb\n");
    sandbox.ok(&["a.txt", "--changes"]);
    sandbox.write("a.txt", "a\nB\n");
    let children: Vec<_> = (0..6)
        .map(|_| sandbox.command(&["a.txt", "--changes"]).spawn().unwrap())
        .collect();
    let answers: Vec<Answer> = children
        .into_iter()
        .map(|child| answer(child.wait_with_output().unwrap()))
        .collect();
    for answer in &answers {
        assert_eq!(answer.code, 0, "{}{}", answer.out, answer.err);
    }
    // The first one to get the lock sees the change; the others see none.
    let changed = answers
        .iter()
        .filter(|answer| answer.out.contains("@@ 2 changed (was 2)"))
        .count();
    let unchanged = answers
        .iter()
        .filter(|answer| answer.out.contains("no changes"))
        .count();
    assert_eq!((changed, unchanged), (1, 5));
    let last = sandbox.ok(&["a.txt", "--changes"]);
    assert!(
        last.contains("no changes") && last.contains("read 8,"),
        "{last}"
    );
}
