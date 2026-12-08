#![cfg(windows)]

use assert_cmd::Command as AssertCommand;
use std::{
    env, fs, io,
    os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    process::{self, Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{ERROR_SHARING_VIOLATION, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::{
        OpenProcess, TerminateProcess, WaitForMultipleObjects, WaitForSingleObject,
        PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    },
};

const BYKIT: &str = env!("CARGO_BIN_EXE_bykit");
const FIXTURE_ARGS: [&str; 3] = ["--exact", "job_fixture", "--nocapture"];
const ROLE: &str = "BYKIT_TEST_JOB_GUARD_ROLE";
const JOB_NAME: &str = "BYKIT_TEST_JOB_GUARD_NAME";
const FIXTURE_LIMIT: Duration = Duration::from_secs(20);

fn bykit(home: &Path) -> Command {
    let mut command = Command::new(BYKIT);
    command
        .current_dir(home)
        .env("APPDATA", home)
        .env("LOCALAPPDATA", home)
        .env("BYKIT_JOBS_DIR", home.join("jobs"))
        .env("BYKIT_STATS", "off")
        .env_remove("BYKIT_RUN_LOG_MAX_AGE_DAYS");
    command
}

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(Some(_))) {
            return;
        }
        let _ = self.0.kill();
        // SAFETY: Child owns this process handle.
        unsafe { WaitForSingleObject(self.0.as_raw_handle(), 5_000) };
    }
}

struct ProcessGuard(OwnedHandle);

impl ProcessGuard {
    fn from_pid_file(path: &Path) -> Self {
        let start = Instant::now();
        let pid = loop {
            match fs::read_to_string(path) {
                Ok(pid) => break pid.parse().unwrap(),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    assert!(start.elapsed() < Duration::from_secs(5), "{path:?} missing");
                    thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("read {path:?}: {error}"),
            }
        };
        // SAFETY: OpenProcess returns a new owned handle on success.
        unsafe {
            let handle = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, 0, pid);
            assert!(
                !handle.is_null(),
                "open pid {pid}: {}",
                io::Error::last_os_error()
            );
            Self(OwnedHandle::from_raw_handle(handle))
        }
    }
}

impl Drop for ProcessGuard {
    fn drop(&mut self) {
        // SAFETY: We own a handle to the fixture process throughout these calls.
        unsafe {
            let handle = self.0.as_raw_handle();
            if WaitForSingleObject(handle, 0) == WAIT_TIMEOUT {
                TerminateProcess(handle, 1);
                WaitForSingleObject(handle, 5_000);
            }
        }
    }
}

struct DetachedJob<'a> {
    home: &'a Path,
    name: &'a str,
}

impl Drop for DetachedJob<'_> {
    fn drop(&mut self) {
        let mut command = bykit(self.home);
        command.args(["run", "--stop", self.name]);
        let _ = AssertCommand::from_std(command)
            .timeout(Duration::from_secs(10))
            .ok();
    }
}

fn write_pid(role: &str) {
    let pending = format!("{role}.tmp");
    fs::write(&pending, process::id().to_string()).unwrap();
    fs::rename(pending, format!("{role}.pid")).unwrap();
}

#[test]
fn job_fixture() {
    match env::var(ROLE).as_deref() {
        Ok("root") => {
            write_pid("root");
            // Match the other Windows tree fixture: give bykit time to assign the job.
            thread::sleep(Duration::from_millis(300));
            let _leaf = ChildGuard(
                Command::new(env::current_exe().unwrap())
                    .args(FIXTURE_ARGS)
                    .env(ROLE, "leaf")
                    .spawn()
                    .unwrap(),
            );
            thread::sleep(FIXTURE_LIMIT);
        }
        Ok("leaf") => {
            write_pid("leaf");
            thread::sleep(FIXTURE_LIMIT);
        }
        Ok("detach") => {
            // The outer run assigns its job after spawn.
            thread::sleep(Duration::from_millis(300));
            let status = Command::new(BYKIT)
                .args([
                    "run",
                    "--detach",
                    "--name",
                    &env::var(JOB_NAME).unwrap(),
                    "--",
                ])
                .arg(env::current_exe().unwrap())
                .args(FIXTURE_ARGS)
                .env(ROLE, "detached")
                .status()
                .unwrap();
            assert!(status.success(), "{status}");
            thread::sleep(FIXTURE_LIMIT);
        }
        Ok("detached") => thread::sleep(FIXTURE_LIMIT),
        _ => {}
    }
}

#[test]
fn forced_stop_ends_tree_and_releases_log() {
    let home = tempfile::tempdir().unwrap();
    let mut outer = ChildGuard(
        bykit(home.path())
            .args(["run", "--timeout", "30", "--"])
            .arg(env::current_exe().unwrap())
            .args(FIXTURE_ARGS)
            .env(ROLE, "root")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let root = ProcessGuard::from_pid_file(&home.path().join("root.pid"));
    let leaf = ProcessGuard::from_pid_file(&home.path().join("leaf.pid"));
    let mut logs = fs::read_dir(home.path().join("bykit/logs")).unwrap();
    let log = logs.next().unwrap().unwrap().path();
    assert!(logs.next().is_none());
    assert!(log
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("run-kept-"));
    let open_log = || fs::OpenOptions::new().read(true).share_mode(0).open(&log);
    assert_eq!(
        open_log().unwrap_err().raw_os_error(),
        Some(ERROR_SHARING_VIOLATION as i32),
    );

    outer.0.kill().unwrap();
    let handles = [root.0.as_raw_handle(), leaf.0.as_raw_handle()];
    // SAFETY: Both fixture handles remain open for the wait.
    let result =
        unsafe { WaitForMultipleObjects(handles.len() as u32, handles.as_ptr(), 1, 5_000) };
    assert_eq!(
        result, WAIT_OBJECT_0,
        "fixture tree did not exit: wait status {result}"
    );
    open_log().expect("retained log should open exclusively after the tree exits");
}

#[test]
fn detached_job_survives_outer_timeout() {
    let home = tempfile::Builder::new()
        .prefix("breakaway-")
        .tempdir()
        .unwrap();
    let name = home.path().file_name().unwrap().to_str().unwrap();
    let list = |status| {
        let mut command = bykit(home.path());
        command.args(["run", "--ps"]);
        let result = AssertCommand::from_std(command)
            .timeout(Duration::from_secs(10))
            .assert()
            .success();
        let stdout = String::from_utf8_lossy(&result.get_output().stdout);
        assert!(
            stdout
                .lines()
                .any(|line| line.starts_with(&format!("{status} · {name} · "))),
            "{stdout}"
        );
    };
    {
        let _job = DetachedJob {
            home: home.path(),
            name,
        };
        let mut command = bykit(home.path());
        command
            .args(["run", "--timeout", "3", "--"])
            .arg(env::current_exe().unwrap())
            .args(FIXTURE_ARGS)
            .env(ROLE, "detach")
            .env(JOB_NAME, name);
        AssertCommand::from_std(command)
            .timeout(Duration::from_secs(10))
            .assert()
            .code(124);
        list("running");
    }
    list("exited");
}
