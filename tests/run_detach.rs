use serde_json::Value;
use std::{
    fs,
    io::{self, Read},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

const WAIT: Duration = Duration::from_secs(10);

struct Jobs {
    root: tempfile::TempDir,
}

impl Jobs {
    fn new() -> Self {
        Self {
            root: tempfile::tempdir().unwrap(),
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_bykit"));
        cmd.current_dir(self.root.path())
            .env("BYKIT_JOBS_DIR", self.root.path().join("jobs"))
            .env("LOCALAPPDATA", self.root.path())
            .env("XDG_STATE_HOME", self.root.path())
            .env("BYKIT_STATS", "off")
            .env_remove("BYKIT_READ_ONLY")
            .args(["run"])
            .args(args);
        cmd
    }

    fn run(&self, args: &[&str]) -> String {
        success(self.command(args).output().unwrap())
    }

    fn launch(&self, flags: &[&str], address: Option<&str>) -> Command {
        let mut cmd = self.command(flags);
        cmd.arg("--")
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", "job_child", "--nocapture"])
            .env("BYKIT_TEST_JOB_CHILD", address.unwrap_or("short"))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd
    }

    fn record(&self, name: &str) -> PathBuf {
        self.root
            .path()
            .join("jobs")
            .join(format!("job-{name}.json"))
    }
}

impl Drop for Jobs {
    fn drop(&mut self) {
        if let Ok(entries) = fs::read_dir(self.root.path().join("jobs")) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let Some(name) = name
                    .to_str()
                    .and_then(|name| name.strip_prefix("job-"))
                    .and_then(|name| name.strip_suffix(".json"))
                else {
                    continue;
                };
                let _ = self.command(&["--stop", name]).output();
            }
        }
    }
}

fn success(out: Output) -> String {
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn wait_for(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting for job");
        thread::sleep(Duration::from_millis(20));
    }
}

fn listener() -> TcpListener {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    listener
}

fn connect(listener: &TcpListener) -> TcpStream {
    let mut socket = None;
    wait_for(|| match listener.accept() {
        Ok((stream, _)) => {
            socket = Some(stream);
            true
        }
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => false,
        Err(error) => panic!("{error}"),
    });
    let socket = socket.unwrap();
    socket.set_read_timeout(Some(WAIT)).unwrap();
    socket
}

fn assert_disconnected(socket: &mut TcpStream) {
    match socket.read(&mut [0]) {
        Ok(0) => {}
        Err(error) if error.kind() == io::ErrorKind::ConnectionReset => {}
        other => panic!("child connection stayed open: {other:?}"),
    }
}

// The same test binary acts as a portable fixture. If a test fails, closing the
// socket (or the fixture's timeout) still releases the child.
#[test]
fn job_child() {
    let Ok(address) = std::env::var("BYKIT_TEST_JOB_CHILD") else {
        return;
    };
    println!("literal stdout");
    for line in 0..40 {
        println!("page-line-{line:02} with text for the output budget");
    }
    eprintln!("marker one");
    println!("marker two");
    println!("literal end");
    if address != "short" {
        let mut socket = TcpStream::connect(address).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        let _ = socket.read(&mut [0]);
    }
}

fn start_details(output: &str) -> (&str, &str, &Path) {
    assert_eq!(output.lines().count(), 1, "{output}");
    let (name, rest) = output
        .trim()
        .strip_prefix("started: ")
        .unwrap()
        .split_once(" · pid ")
        .unwrap();
    let (pid, log) = rest.split_once(" · log: ").unwrap();
    assert!(pid.parse::<u32>().unwrap() > 1);
    (name, pid, Path::new(log))
}

#[test]
fn detached_job_lifecycle_and_log_filters() {
    let jobs = Jobs::new();
    let listener = listener();
    assert_eq!(jobs.run(&["--ps"]).trim(), "no tracked jobs");
    let mut launch = jobs
        .launch(
            &["--detach", "--name", "worker"],
            Some(&listener.local_addr().unwrap().to_string()),
        )
        .spawn()
        .unwrap();
    // If the background job inherits bykit's pipes, waiting for output hangs here.
    wait_for(|| launch.try_wait().unwrap().is_some());
    let started = success(launch.wait_with_output().unwrap());
    let (name, pid, log) = start_details(&started);
    assert_eq!(name, "worker");
    assert!(log.is_file());
    let mut socket = connect(&listener);

    let listed = jobs.run(&["--ps"]);
    assert!(
        listed.contains(&format!("running · worker · pid {pid} · ")),
        "{listed}"
    );
    assert!(listed.contains(log.to_str().unwrap()));

    let record: Value = serde_json::from_slice(&fs::read(jobs.record("worker")).unwrap()).unwrap();
    assert_eq!(record["name"], "worker");
    assert_eq!(record["pid"], pid.parse::<u32>().unwrap());
    assert!(record["started_at"].is_u64());
    assert_eq!(
        Path::new(record["cwd"].as_str().unwrap())
            .canonicalize()
            .unwrap(),
        jobs.root.path().canonicalize().unwrap()
    );
    assert_eq!(record["log"], log.to_str().unwrap());
    assert_eq!(record["cmd"][1], "--exact");

    let duplicate = jobs
        .launch(&["--detach", "--name", "Worker"], None)
        .output()
        .unwrap();
    assert_eq!(duplicate.status.code(), Some(2), "{duplicate:?}");
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("job already running: worker"));

    assert_eq!(
        jobs.run(&["--logs", "worker", "--tail", "2"]),
        "marker two\nliteral end\n"
    );
    let filtered = jobs.run(&["--logs", "worker", "--grep", "^marker", "--tail", "1"]);
    assert!(filtered.trim().ends_with(": marker two"), "{filtered}");
    assert!(!filtered.contains("marker one"));
    let filtered_all = jobs.run(&["--logs", "worker", "--all", "--grep", "^marker"]);
    assert!(filtered_all.contains("marker one") && filtered_all.contains("marker two"));
    let all = jobs.run(&["--logs", "worker", "--all"]);
    assert!(all.contains("literal stdout") && all.contains("literal end"));
    let first = jobs.run(&["--logs", "worker", "--budget", "350", "--page", "1"]);
    let second = jobs.run(&["--logs", "worker", "--budget", "350", "--page", "2"]);
    assert!(first.contains("page-line-00") && !second.contains("page-line-00"));
    assert!(second.contains("page-line-"));

    assert_eq!(
        jobs.run(&["--stop", pid]).trim(),
        format!("stopped: worker (pid {pid})")
    );
    assert_disconnected(&mut socket);
    assert!(jobs.run(&["--ps"]).contains("exited · worker"));
    assert!(jobs.run(&["--logs", "worker"]).contains("marker one"));
}

#[test]
fn quick_exit_auto_name_and_name_reuse() {
    let jobs = Jobs::new();
    let started = success(jobs.launch(&["--detach"], None).output().unwrap());
    let (name, _, log) = start_details(&started);
    wait_for(|| jobs.run(&["--ps"]).contains(&format!("exited · {name}")));
    assert!(jobs.run(&["--logs", name]).contains("literal stdout"));
    let restarted = success(
        jobs.launch(&["--detach", "--name", name], None)
            .output()
            .unwrap(),
    );
    let (reused_name, _, new_log) = start_details(&restarted);
    assert_eq!(reused_name, name);
    assert_ne!(log, new_log);
}

#[test]
fn invalid_modes_and_failed_commands_do_not_register_jobs() {
    let jobs = Jobs::new();
    let invalid = jobs.command(&["--detach", "--ps"]).output().unwrap();
    assert_eq!(invalid.status.code(), Some(2), "{invalid:?}");
    let missing = jobs
        .command(&["--detach", "--name", "missing", "--"])
        .arg(jobs.root.path().join("absent-program"))
        .output()
        .unwrap();
    assert!(!missing.status.success(), "{missing:?}");
    assert!(!jobs.record("missing").exists());
    assert_eq!(jobs.run(&["--ps"]).trim(), "no tracked jobs");
}

#[test]
fn stale_identity_is_never_signalled_and_read_only_blocks_mutation() {
    let jobs = Jobs::new();
    let listener = listener();
    let started = success(
        jobs.launch(
            &["--detach", "--name", "live"],
            Some(&listener.local_addr().unwrap().to_string()),
        )
        .output()
        .unwrap(),
    );
    let (_, pid, _) = start_details(&started);
    let mut socket = connect(&listener);
    let mut stale: Value = serde_json::from_slice(&fs::read(jobs.record("live")).unwrap()).unwrap();
    stale["name"] = "stale".into();
    stale["started_at"] = (stale["started_at"].as_u64().unwrap() + 1).into();
    fs::write(jobs.record("stale"), serde_json::to_vec(&stale).unwrap()).unwrap();
    assert!(jobs.run(&["--ps"]).contains("exited · stale"));
    assert_eq!(
        jobs.run(&["--stop", "stale"]).trim(),
        format!("stopped: stale (pid {pid})")
    );
    assert!(jobs.run(&["--ps"]).contains("running · live"));

    let denied = jobs
        .command(&["--stop", "live"])
        .env("BYKIT_READ_ONLY", "1")
        .output()
        .unwrap();
    assert_eq!(denied.status.code(), Some(2), "{denied:?}");
    let denied = jobs
        .launch(&["--detach"], None)
        .env("BYKIT_READ_ONLY", "1")
        .output()
        .unwrap();
    assert_eq!(denied.status.code(), Some(2), "{denied:?}");
    assert!(success(
        jobs.command(&["--ps"])
            .env("BYKIT_READ_ONLY", "1")
            .output()
            .unwrap()
    )
    .contains("running · live"));

    assert_eq!(
        jobs.run(&["--stop", "live"]).trim(),
        format!("stopped: live (pid {pid})")
    );
    assert_disconnected(&mut socket);
}

#[test]
fn concurrent_start_serializes_name_reservation() {
    let jobs = Jobs::new();
    let listener = listener();
    let address = listener.local_addr().unwrap().to_string();
    let a = jobs
        .launch(&["--detach", "--name", "race"], Some(&address))
        .spawn()
        .unwrap();
    let b = jobs
        .launch(&["--detach", "--name", "race"], Some(&address))
        .spawn()
        .unwrap();
    let outcomes = [a.wait_with_output().unwrap(), b.wait_with_output().unwrap()];
    assert_eq!(
        outcomes.iter().filter(|out| out.status.success()).count(),
        1,
        "{outcomes:?}"
    );
    assert_eq!(
        outcomes
            .iter()
            .filter(|out| out.status.code() == Some(2))
            .count(),
        1,
        "{outcomes:?}"
    );
    let mut socket = connect(&listener);
    jobs.run(&["--stop", "race"]);
    assert_disconnected(&mut socket);
}
