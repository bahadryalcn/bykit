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
    if let Some(out) = std::env::var_os("BYKIT_CLOSE_FIXTURE") {
        let ready = Path::new(&out);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::fs::write(ready, format!("{port} fixture")).unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        let stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(Instant::now() < deadline, "close did not connect");
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(e) => panic!("accept: {e}"),
            }
        };
        stream.set_nonblocking(false).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(8)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(8)))
            .unwrap();
        let mut socket = tungstenite::accept(stream).unwrap();
        let request = socket.read().unwrap();
        let request: serde_json::Value = serde_json::from_str(request.to_text().unwrap()).unwrap();
        assert_eq!(request["method"], "Browser.close");
        let reply = serde_json::json!({"id": request["id"], "result": {}});
        socket
            .send(tungstenite::Message::text(reply.to_string()))
            .unwrap();
        drop(socket);

        // A browser can answer and still need time to save its profile.
        std::thread::sleep(Duration::from_secs(3));
        std::fs::write(ready.with_file_name("saved"), "saved").unwrap();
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
        .env_remove("BYKIT_CLOSE_FIXTURE")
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

/// Take every right to a process away from everyone, with an empty access list. Handles
/// opened before keep theirs. False when this account may open any process anyway.
fn forbid_access(pid: u32) -> bool {
    use windows_sys::Win32::Security::{
        InitializeAcl, InitializeSecurityDescriptor, SetKernelObjectSecurity,
        SetSecurityDescriptorDacl, ACL, ACL_REVISION, DACL_SECURITY_INFORMATION,
        SECURITY_DESCRIPTOR,
    };
    const WRITE_DAC: u32 = 0x0004_0000;
    // SAFETY: plain-data structs filled in by the calls that initialize them, and checked
    // handles that are closed here.
    unsafe {
        let handle = OpenProcess(WRITE_DAC, 0, pid);
        assert!(!handle.is_null());
        let mut acl: ACL = std::mem::zeroed();
        let mut descriptor: SECURITY_DESCRIPTOR = std::mem::zeroed();
        let descriptor = (&raw mut descriptor).cast();
        let size = std::mem::size_of::<ACL>() as u32;
        assert_ne!(InitializeAcl(&mut acl, size, ACL_REVISION), 0);
        assert_ne!(InitializeSecurityDescriptor(descriptor, 1), 0);
        assert_ne!(SetSecurityDescriptorDacl(descriptor, 1, &acl, 0), 0);
        let set = SetKernelObjectSecurity(handle, DACL_SECURITY_INFORMATION, descriptor);
        assert_ne!(set, 0);
        CloseHandle(handle);
        let opened = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if !opened.is_null() {
            CloseHandle(opened);
        }
        opened.is_null()
    }
}

/// Creation time as 100 ns ticks, as `session.json` records it.
fn created(pid: u32) -> u64 {
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::Threading::{GetProcessTimes, PROCESS_QUERY_LIMITED_INFORMATION},
    };
    // SAFETY: a checked handle that is closed here, and plain output buffers.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        assert!(!handle.is_null());
        let mut times: [FILETIME; 4] = std::mem::zeroed();
        let [created, exited, kernel, user] = &mut times;
        assert_ne!(GetProcessTimes(handle, created, exited, kernel, user), 0);
        CloseHandle(handle);
        (u64::from(times[0].dwHighDateTime) << 32) | u64::from(times[0].dwLowDateTime)
    }
}

#[test]
fn close_leaves_time_for_profile_saves_after_the_reply() {
    let dir = tempfile::tempdir().unwrap();
    let ready = dir.path().join("ready");
    let root = spawn_self(&[("BYKIT_CLOSE_FIXTURE", ready.to_str().unwrap())]);
    let info = wait_for(&ready);
    let (port, _) = info.split_once(' ').unwrap();
    let watched = Watched::open(root.id());
    let state = dir.path().join("state");
    let session = state.join("bykit/sessions/s");
    let profile = session.join("profile");
    std::fs::create_dir_all(&profile).unwrap();
    std::fs::write(
        session.join("session.json"),
        format!(
            r#"{{"pid":{},"started":{},"target":"T"}}"#,
            root.id(),
            created(root.id())
        ),
    )
    .unwrap();
    std::fs::write(
        profile.join("DevToolsActivePort"),
        format!("{port}\n/devtools/browser/fixture\n"),
    )
    .unwrap();
    let output = cargo_bin_cmd!("bykit")
        .current_dir(dir.path())
        .env("LOCALAPPDATA", &state)
        .env("BYKIT_STATS", "off")
        .args(["page", "--session", "s", "--close"])
        .timeout(Duration::from_secs(35))
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("saved")).unwrap(),
        "saved"
    );
    assert!(watched.exits_within(Duration::ZERO));
    assert!(!session.join("session.json").exists());
    assert!(!profile.exists());
}

/// A child that cannot be stopped: every command that should stop it says so, and keeps
/// its exit code and one JSON value on stderr.
#[test]
fn a_surviving_child_is_never_reported_as_success() {
    for (session_args, code, message) in [
        (None, 1, "error: killed pid ROOT, but could not kill its children: pid CHILD still running"),
        (
            Some(&["--close"][..]),
            1,
            "error: session s was not closed completely: browser processes may still be running\npid CHILD could not be opened: access denied",
        ),
        // The recorded browser does not answer, so it is stopped. The error is the usual
        // one, with a line about the rest.
        (
            Some(&["--text"]),
            2,
            "error: session s has no page yet: give a URL\nwarning: browser processes may still be running",
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let ready = dir.path().join("ready");
        let root = spawn_self(&[("BYKIT_KILL_LISTENER", ready.to_str().unwrap())]);
        let info = wait_for(&ready);
        let (port, child) = info.split_once(' ').unwrap();
        let child_pid: u32 = child.parse().unwrap();
        let child = Watched::open(child_pid);
        if !forbid_access(child_pid) {
            eprintln!("skipped: this account may open any process");
            return;
        }
        let mut args = vec!["port", port, "--kill"];
        if let Some(session_args) = session_args {
            let session = dir.path().join("state/bykit/sessions/s");
            std::fs::create_dir_all(&session).unwrap();
            let state = format!(
                r#"{{"pid":{},"started":{},"target":"T"}}"#,
                root.id(),
                created(root.id())
            );
            std::fs::write(session.join("session.json"), state).unwrap();
            args = [&["page", "--session", "s"], session_args].concat();
        }
        let output = cargo_bin_cmd!("bykit")
            .current_dir(dir.path())
            .env("LOCALAPPDATA", dir.path().join("state"))
            .env("BYKIT_STATS", "off")
            .args(&args)
            .arg("--json")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stderr);
        let json: serde_json::Value = serde_json::from_str(&text).expect(&text);
        let message = message
            .replace("ROOT", &root.id().to_string())
            .replace("CHILD", &child_pid.to_string());
        assert_eq!(json["output"], *message, "{args:?}");
        assert_eq!(output.status.code(), Some(code), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(Watched::open(root.id()).exits_within(Duration::ZERO));
        assert!(!child.exits_within(Duration::ZERO), "{args:?}");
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
        .env("BYKIT_STATS", "off")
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
