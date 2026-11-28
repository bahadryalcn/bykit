//! `bykit port --kill` stops a listener and the children it started, and nothing else.
//! Every process killed here is started by this test: the test binary re-runs itself as
//! the listener (`BYKIT_KILL_LISTENER`) and as that listener's child (`BYKIT_KILL_CHILD`).
#![cfg(windows)]

use assert_cmd::cargo::cargo_bin_cmd;
use std::{
    net::TcpListener,
    path::Path,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
    System::Threading::{
        OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    },
};

/// Helper roles; a normal test run passes straight through.
#[test]
fn helper_role() {
    if std::env::var_os("BYKIT_KILL_CHILD").is_some() {
        std::thread::sleep(Duration::from_secs(120));
    }
    if let Some(out) = std::env::var_os("BYKIT_KILL_LISTENER") {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut child = spawn_self(&[("BYKIT_KILL_CHILD", "1")]);
        let port = listener.local_addr().unwrap().port();
        std::fs::write(&out, format!("{port} {}", child.id())).unwrap();
        // the child sleeps as long as this process; both are killed long before
        child.wait();
    }
}

/// A helper process started by this test; killed and reaped on drop.
struct Started(Child);

impl Started {
    fn id(&self) -> u32 {
        self.0.id()
    }
    fn wait(&mut self) {
        let _ = self.0.wait();
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn spawn_self(envs: &[(&str, &str)]) -> Started {
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.args(["--exact", "helper_role", "--test-threads=1"])
        .env_remove("BYKIT_KILL_CHILD")
        .env_remove("BYKIT_KILL_LISTENER")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (key, value) in envs {
        cmd.env(key, value);
    }
    Started(cmd.spawn().unwrap())
}

/// A process handle that keeps the pid from being reused and terminates it on drop.
struct Watched(HANDLE);

impl Watched {
    fn open(pid: u32) -> Self {
        // SAFETY: plain OpenProcess; the handle is checked and owned by the result.
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, 0, pid) };
        assert!(!handle.is_null(), "open pid {pid}");
        Self(handle)
    }
    fn exits_within(&self, wait: Duration) -> bool {
        // SAFETY: `self.0` is a valid handle with SYNCHRONIZE access.
        unsafe { WaitForSingleObject(self.0, wait.as_millis() as u32) == WAIT_OBJECT_0 }
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        // SAFETY: the handle is owned here and closed once; terminating an exited
        // process this test started is harmless.
        unsafe {
            TerminateProcess(self.0, 1);
            CloseHandle(self.0);
        }
    }
}

fn wait_for(file: &Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Ok(text) = std::fs::read_to_string(file) {
            if text.contains(' ') {
                return text;
            }
        }
        assert!(Instant::now() < deadline, "listener did not start");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn kill_stops_the_listener_and_its_child_but_not_a_bystander() {
    let dir = tempfile::tempdir().unwrap();
    let ready = dir.path().join("ready");
    let ready_text = ready.to_str().unwrap().to_owned();
    let listener = spawn_self(&[("BYKIT_KILL_LISTENER", &ready_text)]);
    let root = Watched::open(listener.id());
    let bystander = spawn_self(&[("BYKIT_KILL_CHILD", "1")]);
    let bystander_handle = Watched::open(bystander.id());
    let info = wait_for(&ready);
    let (port, child) = info.split_once(' ').unwrap();
    let child = Watched::open(child.parse().unwrap());
    let name = std::env::current_exe()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();

    let output = cargo_bin_cmd!("bykit")
        .current_dir(dir.path())
        .env("LOCALAPPDATA", dir.path().join("state"))
        .args(["port", port, "--kill"])
        .output()
        .unwrap();

    let pid = listener.id();
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!(
            "port {port}: pid {pid} {name}\nkilled pid {pid} and its children\nport {port}: free\n"
        ),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(0));
    assert!(
        root.exits_within(Duration::from_secs(5)),
        "listener survived"
    );
    assert!(child.exits_within(Duration::from_secs(5)), "child survived");
    assert!(
        !bystander_handle.exits_within(Duration::from_millis(200)),
        "an unrelated process was killed"
    );
}
