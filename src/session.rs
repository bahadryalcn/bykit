//! `page --session NAME`: one detached headless browser with one tab, kept between calls.
//!
//! State lives in `<state>/bykit/sessions/NAME/`: `profile/` (the browser's user data dir),
//! `session.json` (`{pid, started, target}`) and `lock`. The lock file serializes calls
//! (an exclusive `File::try_lock`) and its modification time is the idle clock: every call
//! touches it, and the watcher (`bykit __session-watch`, started with the browser) closes
//! the browser once it is older than the idle limit. A recorded pid only counts while it
//! runs with the recorded creation time, so a reused pid is never touched.
use crate::{
    capture::{self, Browser, Tab},
    failed, files, input, page, port, Result,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    fs::{self, File, OpenOptions, TryLockError},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// Seconds without a call before the watcher closes the browser (`BYKIT_SESSION_IDLE`).
const DEFAULT_IDLE: u64 = 15 * 60;
/// How long `Browser.close` may take before the browser is killed.
const CLOSE_GRACE: Duration = Duration::from_secs(2);

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct State {
    pid: u32,
    started: u64,
    target: String,
}

pub fn check_name(name: &str) -> Result<()> {
    let valid = (1..=32).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if valid {
        Ok(())
    } else {
        Err(input(format!(
            "invalid session name `{name}`: use 1-32 of A-Z a-z 0-9 _ -"
        )))
    }
}

fn root() -> PathBuf {
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_STATE_HOME").map(PathBuf::from)
    }
    .filter(|p| !p.as_os_str().is_empty())
    .unwrap_or_else(std::env::temp_dir)
    .join("bykit")
    .join("sessions")
}

/// The per-session lock; released when dropped (the file handle closes).
struct Lock {
    file: File,
}

impl Lock {
    fn open(dir: &Path) -> std::io::Result<File> {
        fs::create_dir_all(dir)?;
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("lock"))
    }

    /// bykit never deletes the lock file (closing removes everything else under the lock),
    /// so every call contends on the same file. If it was removed or replaced anyway (the
    /// user deleted the directory), a lock on the old file guards nothing: the holder checks
    /// that its handle is still the file at `NAME/lock` and otherwise takes the lock again.
    fn still_current(file: &File, dir: &Path) -> bool {
        let path = dir.join("lock");
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let Ok(on_disk) = fs::metadata(&path) else {
                return false;
            };
            file.metadata()
                .is_ok_and(|m| m.dev() == on_disk.dev() && m.ino() == on_disk.ino())
        }
        #[cfg(windows)]
        {
            // A delete-pending file cannot be opened, so that case fails here too.
            let Ok(on_disk) = File::open(&path) else {
                return false;
            };
            file_id(file).is_some_and(|id| file_id(&on_disk) == Some(id))
        }
    }

    /// Wait for the lock until `deadline`, then `session NAME is busy`.
    fn acquire(dir: &Path, name: &str, deadline: Instant) -> Result<Self> {
        loop {
            let file = match Self::open(dir) {
                Ok(file) => file,
                // the directory was just removed by a closing call: create it again
                Err(e) if e.kind() == std::io::ErrorKind::NotFound && Instant::now() < deadline => {
                    continue
                }
                Err(e) => return Err(e.into()),
            };
            loop {
                match file.try_lock() {
                    Ok(()) if Self::still_current(&file, dir) => return Ok(Self { file }),
                    Ok(()) => break,
                    Err(TryLockError::WouldBlock) => {
                        if Instant::now() >= deadline {
                            return Err(failed(format!("session {name} is busy")));
                        }
                        std::thread::sleep(Duration::from_millis(25));
                    }
                    Err(TryLockError::Error(e)) => return Err(e.into()),
                }
            }
        }
    }

    /// The lock if it is free right now (the watcher never waits).
    fn try_acquire(dir: &Path) -> Option<Self> {
        let file = OpenOptions::new().write(true).open(dir.join("lock")).ok()?;
        file.try_lock().ok()?;
        Self::still_current(&file, dir).then_some(Self { file })
    }

    /// Restart the idle clock.
    fn touch(&self) {
        let _ = self.file.set_modified(SystemTime::now());
    }
}

/// Volume serial number and file index: one file on one volume.
#[cfg(windows)]
fn file_id(file: &File) -> Option<(u32, u64)> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };
    // SAFETY: the handle is a live file handle owned by `file`; the struct is an output
    // buffer of plain integers, read only after a successful call.
    unsafe {
        let mut info: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
        (GetFileInformationByHandle(file.as_raw_handle(), &mut info) != 0).then(|| {
            (
                info.dwVolumeSerialNumber,
                (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
            )
        })
    }
}

/// Refreshes the idle clock when dropped, so a call restarts it however it ends.
struct Touch<'a>(&'a Lock);

impl Drop for Touch<'_> {
    fn drop(&mut self) {
        self.0.touch();
    }
}

fn idle_for(dir: &Path) -> Option<Duration> {
    let modified = fs::metadata(dir.join("lock")).ok()?.modified().ok()?;
    Some(modified.elapsed().unwrap_or_default())
}

fn read_state(dir: &Path) -> Option<State> {
    serde_json::from_slice(&fs::read(dir.join("session.json")).ok()?).ok()
}

fn write_state(dir: &Path, state: &State) -> Result<()> {
    let path = dir.join("session.json");
    files::atomic(&path, serde_json::to_string(state)?.as_bytes())?
        .persist(&path)
        .map_err(|e| failed(format!("{}: {}", files::display(&path), e.error)))?;
    Ok(())
}

fn alive(state: &State) -> bool {
    port::process_started(state.pid) == Some(state.started)
}

/// The DevTools endpoint from the profile's port file, only if the recorded browser itself
/// listens on that port. A stale file (the browser crashed, another program took the port,
/// possibly another Chromium) must never lead bykit to drive or close someone else's browser.
/// The pid is checked again afterwards: still running with the recorded creation time
/// means it was the same process throughout, so the listener pid was not a reused one.
fn owned_endpoint(dir: &Path, state: &State) -> Option<String> {
    let endpoint = capture::read_endpoint(&dir.join("profile"))?;
    let port = endpoint
        .split_once('/')?
        .0
        .rsplit_once(':')?
        .1
        .parse()
        .ok()?;
    (port::listens_on(state.pid, port) && alive(state)).then_some(endpoint)
}

/// A connection to the recorded browser if it is the same process, owns the DevTools port
/// and its websocket answers; `None` means relaunch.
fn connect_live(
    dir: &Path,
    state: &State,
    deadline: Instant,
    timeout: Duration,
) -> Option<Browser> {
    if !alive(state) {
        return None;
    }
    let endpoint = owned_endpoint(dir, state)?;
    let probe = deadline.min(Instant::now() + Duration::from_secs(3));
    let mut browser = Browser::connect(&endpoint, probe, timeout).ok()?;
    browser
        .call(None, "Browser.getVersion", json!({}))
        .ok()?
        .get("product")?;
    browser.deadline = deadline;
    Some(browser)
}

/// Start the browser detached on the session profile and connect to it.
fn launch(dir: &Path, deadline: Instant, timeout: Duration) -> Result<(Browser, u32, u64)> {
    let program = capture::find_browser()?;
    let profile = dir.join("profile");
    fs::create_dir_all(&profile)?;
    // A port file left by a crashed browser must not be mistaken for the new one.
    let _ = fs::remove_file(profile.join("DevToolsActivePort"));
    let (pid, started) = spawn_detached(&program, &capture::browser_args(&profile), dir)?;
    let endpoint = loop {
        if let Some(endpoint) = capture::read_endpoint(&profile) {
            break endpoint;
        }
        if port::process_started(pid) != Some(started) {
            return Err(failed(
                "browser exited before it was ready; is another instance holding the session profile?",
            ));
        }
        if Instant::now() >= deadline {
            port::kill_started(pid, started);
            return Err(capture::timed_out(timeout, "starting the browser"));
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    match Browser::connect(&endpoint, deadline, timeout) {
        Ok(browser) => Ok((browser, pid, started)),
        Err(e) => {
            port::kill_started(pid, started);
            Err(e)
        }
    }
}

/// The page targets of a browser, oldest first.
fn page_targets(browser: &mut Browser) -> Result<Vec<String>> {
    let targets = browser.call(None, "Target.getTargets", json!({}))?;
    Ok(targets["targetInfos"]
        .as_array()
        .map(|all| {
            all.iter()
                .filter(|t| t["type"] == "page")
                .filter_map(|t| t["targetId"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default())
}

fn new_tab(browser: &mut Browser) -> Result<String> {
    let created = browser.call(None, "Target.createTarget", json!({"url": "about:blank"}))?;
    Ok(created["targetId"].as_str().unwrap_or_default().to_owned())
}

fn epoch_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
        * 1000.0
}

pub fn run(name: &str, options: &page::Options) -> Result<String> {
    let since = epoch_ms();
    with_tab(name, options.url, options.timeout, |tab, new| {
        let suffix = if new {
            format!(" · session {name} (new)")
        } else {
            format!(" · session {name}")
        };
        page::read(tab, options, Some(since), &suffix)
    })
}

pub fn with_tab(
    name: &str,
    url: Option<&str>,
    timeout: Duration,
    use_tab: impl FnOnce(&mut Tab, bool) -> Result<String>,
) -> Result<String> {
    let deadline = Instant::now() + timeout;
    let dir = root().join(name);
    let lock = Lock::acquire(&dir, name, deadline)?;
    lock.touch();
    // Declared after `lock`, so it runs before the lock is released, on every return.
    let _touch = Touch(&lock);
    let recorded = read_state(&dir);
    let live = recorded
        .as_ref()
        .and_then(|state| connect_live(&dir, state, deadline, timeout));
    let no_page = || input(format!("session {name} has no page yet: give a URL"));
    let (mut browser, mut state, new) = match (live, recorded) {
        (Some(browser), Some(state)) => (browser, state, false),
        (_, recorded) => {
            // Stale: a recorded browser that still runs but does not answer is ours; stop it.
            if let Some(state) = &recorded {
                port::kill_started(state.pid, state.started);
            }
            if url.is_none() {
                return Err(no_page());
            }
            let (mut browser, pid, started) = launch(&dir, deadline, timeout)?;
            match adopt(name, &dir, &mut browser, pid, started) {
                Ok(state) => (browser, state, true),
                Err(e) => {
                    // Nothing owns this browser yet (no watcher, maybe no session.json).
                    port::kill_started(pid, started);
                    let _ = fs::remove_file(dir.join("session.json"));
                    return Err(e);
                }
            }
        }
    };
    if !new && !page_targets(&mut browser)?.contains(&state.target) {
        state.target = new_tab(&mut browser)?;
        write_state(&dir, &state)?;
    }
    let mut tab = Tab::attach(browser, &state.target, timeout)?;
    if url.is_none() && tab.eval("location.href".into())? == json!("about:blank") {
        return Err(no_page());
    }
    use_tab(&mut tab, new)
}

/// Make a just-launched browser the session's: pick its tab, record it, start the watcher.
fn adopt(name: &str, dir: &Path, browser: &mut Browser, pid: u32, started: u64) -> Result<State> {
    // The browser's own first tab, so a session really has one tab.
    let started_tab = page_targets(browser)
        .ok()
        .and_then(|pages| pages.into_iter().next());
    let target = match started_tab {
        Some(target) => target,
        None => new_tab(browser)?,
    };
    let state = State {
        pid,
        started,
        target,
    };
    write_state(dir, &state)?;
    start_watcher(name, &state)?;
    Ok(state)
}

pub fn close(name: &str, timeout: Duration) -> Result<String> {
    let dir = root().join(name);
    if !dir.is_dir() {
        return Ok(format!("session {name}: not running"));
    }
    let lock = Lock::acquire(&dir, name, Instant::now() + timeout)?;
    let closed = match read_state(&dir) {
        Some(state) if alive(&state) => {
            shut_down(&dir, &state);
            true
        }
        _ => false,
    };
    remove(&dir, lock);
    Ok(if closed {
        format!("session {name} closed")
    } else {
        format!("session {name}: not running")
    })
}

/// `Browser.close` (only over a port the recorded browser owns), then a guarded kill if the
/// browser still runs after `CLOSE_GRACE`, or at once when the port is not its own.
fn shut_down(dir: &Path, state: &State) {
    let asked = owned_endpoint(dir, state).is_some_and(|endpoint| {
        let limit = Instant::now() + CLOSE_GRACE;
        Browser::connect(&endpoint, limit, CLOSE_GRACE).is_ok_and(|mut browser| {
            // The browser may drop the connection before it answers.
            let _ = browser.call(None, "Browser.close", json!({}));
            true
        })
    });
    if asked {
        let limit = Instant::now() + CLOSE_GRACE;
        while alive(state) && Instant::now() < limit {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    if alive(state) {
        port::kill_started(state.pid, state.started);
    }
}

/// Remove the session's state while holding its lock. Helper processes can hold profile
/// files for a moment after the browser exits, so the profile is retried briefly. The lock
/// file itself stays: deleting it would let a call that waits on the old file and a call
/// that creates a new one run at the same time.
fn remove(dir: &Path, lock: Lock) {
    let _ = fs::remove_file(dir.join("session.json"));
    let profile = dir.join("profile");
    let limit = Instant::now() + Duration::from_secs(3);
    while profile.exists() && fs::remove_dir_all(&profile).is_err() && Instant::now() < limit {
        std::thread::sleep(Duration::from_millis(100));
    }
    drop(lock);
}

fn start_watcher(name: &str, state: &State) -> Result<()> {
    let exe = std::env::current_exe()?;
    let args = [
        "__session-watch".to_owned(),
        name.to_owned(),
        state.pid.to_string(),
        state.started.to_string(),
    ];
    // Its working directory is the sessions root, so it never pins the caller's directory.
    spawn_detached(&exe, &args, &root()).map(|_| ())
}

/// `bykit __session-watch NAME PID STARTED`: close the browser after the idle limit; exit
/// when the session ends, is relaunched (another pid) or the browser dies.
pub fn watch(name: &str, pid: u32, started: u64) {
    let dir = root().join(name);
    let idle = std::env::var("BYKIT_SESSION_IDLE")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&s| s > 0)
        .map_or(Duration::from_secs(DEFAULT_IDLE), Duration::from_secs);
    let poll = (idle / 4).clamp(Duration::from_millis(100), Duration::from_secs(1));
    let ours = |state: &Option<State>| {
        state
            .as_ref()
            .is_some_and(|s| s.pid == pid && s.started == started)
    };
    loop {
        std::thread::sleep(poll);
        let state = read_state(&dir);
        if !ours(&state) || port::process_started(pid) != Some(started) {
            return;
        }
        if idle_for(&dir).is_none_or(|t| t < idle) {
            continue;
        }
        // A call in progress holds the lock (and touches the clock when it ends).
        let Some(lock) = Lock::try_acquire(&dir) else {
            continue;
        };
        let state = read_state(&dir);
        if !ours(&state) || idle_for(&dir).is_none_or(|t| t < idle) {
            continue;
        }
        if let Some(state) = state {
            shut_down(&dir, &state);
        }
        remove(&dir, lock);
        return;
    }
}

/// Start `program` outside bykit's process group, job and console, with null stdio and no
/// inherited handles, so a caller reading bykit's pipes sees EOF when bykit exits. Returns
/// the pid and its creation time.
#[cfg(windows)]
fn spawn_detached(program: &Path, args: &[String], cwd: &Path) -> Result<(u32, u64)> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED};
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW,
        PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOW,
    };
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let application = wide(program.as_os_str());
    let directory = wide(cwd.as_os_str());
    let mut line = quote_arg(&program.to_string_lossy());
    for arg in args {
        line.push(' ');
        line.push_str(&quote_arg(arg));
    }
    let base = CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP;
    // Breaking away keeps the browser alive when the caller's job is closed; a job that
    // forbids it makes CreateProcess fail with access denied, so retry inside the job.
    for flags in [base | CREATE_BREAKAWAY_FROM_JOB, base] {
        let mut command_line: Vec<u16> = line.encode_utf16().chain([0]).collect();
        // SAFETY: plain-data structs, zero is a valid initial state; every pointer passed
        // points into a live, NUL-terminated buffer; returned handles are closed here.
        unsafe {
            let mut startup: STARTUPINFOW = std::mem::zeroed();
            startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
            // Null standard handles, and bInheritHandles = FALSE: nothing of bykit's,
            // in particular its stdout/stderr pipes, reaches the child.
            startup.dwFlags = STARTF_USESTDHANDLES;
            let mut info: PROCESS_INFORMATION = std::mem::zeroed();
            let ok = CreateProcessW(
                application.as_ptr(),
                command_line.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                flags,
                std::ptr::null(),
                directory.as_ptr(),
                &startup,
                &mut info,
            );
            if ok != 0 {
                let started = port::creation_time(info.hProcess);
                CloseHandle(info.hThread);
                CloseHandle(info.hProcess);
                return started.map(|s| (info.dwProcessId, s)).ok_or_else(|| {
                    failed(format!(
                        "cannot read the start time of {}",
                        program.display()
                    ))
                });
            }
            let code = GetLastError();
            if code != ERROR_ACCESS_DENIED || flags == base {
                return Err(failed(format!(
                    "cannot start {}: {}",
                    program.display(),
                    std::io::Error::from_raw_os_error(code as i32)
                )));
            }
        }
    }
    unreachable!("the last attempt returns")
}

#[cfg(unix)]
fn spawn_detached(program: &Path, args: &[String], cwd: &Path) -> Result<(u32, u64)> {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: setsid(2) is async-signal-safe; it gives the child its own session and
    // process group, away from the caller's terminal and signals. Other fds are CLOEXEC.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let child = command
        .spawn()
        .map_err(|e| failed(format!("cannot start {}: {e}", program.display())))?;
    let pid = child.id();
    // Not waited for: it outlives this process and is reaped by init.
    drop(child);
    port::process_started(pid)
        .map(|started| (pid, started))
        .ok_or_else(|| failed(format!("{} exited at once", program.display())))
}

/// One argument quoted for the MSVC command-line parser (`CommandLineToArgvW` rules).
#[cfg_attr(not(windows), allow(dead_code))]
fn quote_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\x0b', '"']) {
        return arg.to_owned();
    }
    let mut out = String::from('"');
    let mut backslashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    out.push_str(&"\\".repeat(backslashes * 2));
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_checked() {
        for good in ["a", "dev-1", "A_b", &"x".repeat(32)] {
            assert!(check_name(good).is_ok(), "{good}");
        }
        for bad in ["", "a b", "../x", "é", &"x".repeat(33)] {
            assert_eq!(check_name(bad).unwrap_err().code, 2, "{bad}");
        }
    }

    #[test]
    fn arguments_quote_like_msvc() {
        assert_eq!(quote_arg("plain"), "plain");
        assert_eq!(quote_arg(""), "\"\"");
        assert_eq!(quote_arg(r"C:\Program Files\x"), r#""C:\Program Files\x""#);
        assert_eq!(quote_arg(r"a dir\"), r#""a dir\\""#);
        assert_eq!(quote_arg(r#"say "hi""#), r#""say \"hi\"""#);
        assert_eq!(
            quote_arg(r#"--user-data-dir=C:\a b\"#),
            r#""--user-data-dir=C:\a b\\""#
        );
    }

    #[test]
    fn state_round_trips_as_spec_json() {
        let state = State {
            pid: 7,
            started: 9,
            target: "T".into(),
        };
        let text = serde_json::to_string(&state).unwrap();
        assert_eq!(text, r#"{"pid":7,"started":9,"target":"T"}"#);
        assert_eq!(serde_json::from_str::<State>(&text).unwrap(), state);
    }
}
