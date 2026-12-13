#![cfg(feature = "daemon")]

use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant, SystemTime},
};
use tempfile::tempdir;

const DEADLINE: Duration = Duration::from_secs(10);

fn bykit(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_bykit"));
    let home = root.join("home");
    fs::create_dir_all(&home).unwrap();
    command
        .current_dir(root)
        .env("BYKIT_STATS", "off")
        .env("HOME", &home)
        .env("APPDATA", &home)
        .env("LOCALAPPDATA", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("XDG_STATE_HOME", &home)
        .env_remove("BYKIT_NO_CACHE");
    command
}

struct Worker {
    child: Child,
    lines: Receiver<String>,
}

impl Worker {
    fn start(root: &Path, idle: &str) -> Self {
        Self::start_with_limit(root, idle, "1024")
    }

    fn start_with_limit(root: &Path, idle: &str, memory: &str) -> Self {
        let mut child = bykit(root)
            .args(["daemon", "--stdio", "--idle-seconds", idle])
            .args(["--memory-mib", memory])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let (send, lines) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if send.send(line.unwrap()).is_err() {
                    break;
                }
            }
        });
        Self { child, lines }
    }

    fn raw(&mut self, line: &[u8]) -> Value {
        let input = self.child.stdin.as_mut().unwrap();
        input.write_all(line).unwrap();
        input.write_all(b"\n").unwrap();
        input.flush().unwrap();
        serde_json::from_str(&self.lines.recv_timeout(DEADLINE).unwrap()).unwrap()
    }

    fn request(&mut self, args: &[&str]) -> Value {
        self.raw(&serde_json::to_vec(&json!({ "args": args })).unwrap())
    }

    fn stopped(&mut self) {
        let start = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success(), "{status}");
                break;
            }
            assert!(start.elapsed() < DEADLINE, "worker did not stop");
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            self.lines.recv_timeout(DEADLINE),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
        let mut stderr = Vec::new();
        self.child
            .stderr
            .take()
            .unwrap()
            .read_to_end(&mut stderr)
            .unwrap();
        assert!(stderr.is_empty(), "{stderr:?}");
    }
}

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
#[test]
fn memory_limit_preserves_final_reply_and_exits_successfully() {
    let root = tempdir().unwrap();
    fs::write(root.path().join("value.txt"), "final reply\n").unwrap();
    let args = ["read", "value.txt"];
    let normal = bykit(root.path()).args(args).output().unwrap();
    let mut worker = Worker::start_with_limit(root.path(), "30", "1");
    assert_eq!(
        worker.request(&args),
        json!({
            "code": normal.status.code().unwrap(),
            "stdout": String::from_utf8(normal.stdout).unwrap(),
            "stderr": String::from_utf8(normal.stderr).unwrap(),
            "recycle": true,
        }),
    );
    worker.stopped();
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn replies_match_cli_bytes_and_codes() {
    let root = tempdir().unwrap();
    let path = root.path();
    fs::write(
        path.join("main.rs"),
        "fn sample() {\n    let café = 1;\n}\n",
    )
    .unwrap();
    fs::write(path.join("data.json"), r#"{"sample":42}"#).unwrap();
    let mut worker = Worker::start(path, "30");
    let cases: &[&[&str]] = &[
        &["read", "main.rs"],
        &["read", "main.rs", "--all"],
        &["read", "main.rs", "--json", "--budget", "20", "--page", "1"],
        &["read", "main.rs", "--page", "99"],
        &["read", "missing.txt", "--json"],
        &["read", "--budget", "invalid"],
        &["find", "café", "main.rs"],
        &["find", "absent", "main.rs"],
        &["symbol", "sample", "main.rs"],
        &["diff"],
        &["json", "data.json", "sample", "--json"],
    ];
    for args in cases {
        let expected = bykit(path).args(*args).output().unwrap();
        let reply = worker.request(args);
        assert_eq!(
            reply,
            json!({
                "code": expected.status.code().unwrap(),
                "stdout": String::from_utf8(expected.stdout).unwrap(),
                "stderr": String::from_utf8(expected.stderr).unwrap(),
            }),
            "{args:?}"
        );
    }
    drop(worker.child.stdin.take());
    worker.stopped();
}

#[test]
fn reads_see_same_size_rewrites_with_preserved_mtime_and_recreated_files() {
    let root = tempdir().unwrap();
    let file = root.path().join("value.txt");
    let past = SystemTime::now() - Duration::from_secs(3600);
    let write_with_preserved_mtime = |value: &str| {
        let mut output = fs::File::create(&file).unwrap();
        output.write_all(value.as_bytes()).unwrap();
        output.set_modified(past).unwrap();
    };
    write_with_preserved_mtime("first\n");
    let mut worker = Worker::start(root.path(), "30");
    assert_eq!(worker.request(&["read", "value.txt"])["stdout"], "first\n");
    for value in ["other\n", "third\n"] {
        write_with_preserved_mtime(value);
        assert_eq!(worker.request(&["read", "value.txt"])["stdout"], value);
    }
    fs::remove_file(&file).unwrap();
    let missing = worker.request(&["read", "value.txt"]);
    assert_eq!(missing["stdout"], "");
    assert_ne!(missing["code"], 0);
    assert!(missing.get("rejected").is_none());
    fs::write(&file, "again\n").unwrap();
    assert_eq!(worker.request(&["read", "value.txt"])["stdout"], "again\n");
}

fn rejected(reply: Value) {
    assert_eq!(reply["code"], 2);
    assert_eq!(reply["stdout"], "");
    assert_eq!(reply["rejected"], true);
    let stderr = reply["stderr"].as_str().unwrap();
    assert!(stderr.starts_with("error: ") && stderr.ends_with('\n'));
    assert!(!stderr.contains("secret"));
}

#[test]
fn rejects_bad_frames_and_forbidden_variants_then_recovers() {
    let root = tempdir().unwrap();
    let file = root.path().join("data.json");
    fs::write(&file, r#"{"key":1}"#).unwrap();
    let mut worker = Worker::start(root.path(), "30");
    for line in [b"{secret".as_slice(), br#"{"args":[42]}"#, b"\xff"] {
        rejected(worker.raw(line));
    }
    let mut boundary = br#"{"args":["json","data.json","key"]}"#.to_vec();
    boundary.resize(64 * 1024, b' ');
    assert_eq!(worker.raw(&boundary)["code"], 0);
    boundary.push(b' ');
    rejected(worker.raw(&boundary));
    let forbidden: &[&[&str]] = &[
        &["run", "secret"],
        &["--json", "read", "data.json"],
        &["read", "data.json", "--changes"],
        &["read", "--changes-scope=secret"],
        &["json", "data.json", "--set=key=secret"],
        &["json", "data.json", "--delete", "key"],
        &["json", "data.json", "--set-each", "-"],
        &["json", "-"],
    ];
    for args in forbidden {
        rejected(worker.request(args));
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), r#"{"key":1}"#);
    assert_eq!(
        worker.request(&["json", "data.json", "key"])["stdout"],
        "1\n"
    );
}

#[test]
fn idle_stops_with_stdin_open() {
    let root = tempdir().unwrap();
    let mut worker = Worker::start(root.path(), "1");
    worker.stopped();
}
