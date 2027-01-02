use super::*;
use std::sync::{Arc, Mutex, MutexGuard};

/// `BYKIT_BROWSER`, else the first installed Chromium-family browser.
pub fn find_browser() -> Result<PathBuf> {
    if let Ok(path) = std::env::var("BYKIT_BROWSER") {
        let path = PathBuf::from(path);
        return if path.is_file() {
            Ok(path)
        } else {
            Err(input(format!(
                "BYKIT_BROWSER is not a file: {}",
                path.display()
            )))
        };
    }
    let path_var = std::env::var_os("PATH");
    let env_var = |name: &str| std::env::var(name).ok();
    discover(&path_var, &env_var, Path::exists).ok_or_else(|| {
        input(
            "no Chromium-family browser found (Edge, Chrome or Chromium); \
             install one or set BYKIT_BROWSER to its executable",
        )
    })
}

/// Candidate list in preference order; `exists` and `env` are injected so tests need no browser.
pub(super) fn discover(
    path_var: &Option<std::ffi::OsString>,
    env: &dyn Fn(&str) -> Option<String>,
    exists: fn(&Path) -> bool,
) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        for root in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"] {
            if let Some(root) = env(root) {
                for rel in [
                    r"Microsoft\Edge\Application\msedge.exe",
                    r"Google\Chrome\Application\chrome.exe",
                    r"Chromium\Application\chrome.exe",
                ] {
                    candidates.push(Path::new(&root).join(rel));
                }
            }
        }
    } else if cfg!(target_os = "macos") {
        for app in [
            "Google Chrome.app/Contents/MacOS/Google Chrome",
            "Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "Chromium.app/Contents/MacOS/Chromium",
        ] {
            candidates.push(Path::new("/Applications").join(app));
            if let Some(home) = env("HOME") {
                candidates.push(Path::new(&home).join("Applications").join(app));
            }
        }
    }
    if let Some(path_var) = path_var {
        let names: &[&str] = if cfg!(windows) {
            &["msedge.exe", "chrome.exe"]
        } else {
            &[
                "google-chrome",
                "google-chrome-stable",
                "chromium",
                "chromium-browser",
                "microsoft-edge",
                "microsoft-edge-stable",
                "chrome",
            ]
        };
        for dir in std::env::split_paths(path_var) {
            for name in names {
                candidates.push(dir.join(name));
            }
        }
    }
    candidates.into_iter().find(|c| exists(c))
}

/// The flags every bykit browser runs with, for the profile at `profile`.
pub(crate) fn browser_args(profile: &Path) -> Vec<String> {
    let mut args = vec![
        "--headless=new".to_owned(),
        "--remote-debugging-port=0".to_owned(),
        format!("--user-data-dir={}", profile.display()),
    ];
    args.extend(
        [
            "--no-first-run",
            "--no-default-browser-check",
            "--hide-scrollbars",
            "--disable-extensions",
            "--disable-background-networking",
            "--allow-file-access-from-files",
            "about:blank",
        ]
        .map(String::from),
    );
    // Without a login keychain that can be opened (another HOME), Chrome waits for it before
    // its first http request. The profile is temporary, so it has nothing to protect.
    if cfg!(target_os = "macos") {
        args.insert(0, "--use-mock-keychain".into());
    }
    args
}

/// `127.0.0.1:PORT/devtools/browser/ID` from a profile's `DevToolsActivePort`, once written.
pub(crate) fn read_endpoint(profile: &Path) -> Option<String> {
    let text = fs::read_to_string(profile.join("DevToolsActivePort")).ok()?;
    let mut lines = text.lines();
    let (port, path) = (lines.next()?.trim(), lines.next()?.trim());
    (port.parse::<u16>().is_ok_and(|p| p > 0) && path.starts_with('/'))
        .then(|| format!("127.0.0.1:{port}{path}"))
}

/// How long deleting a stopped browser's profile is retried.
const PROFILE_GRACE: Duration = Duration::from_secs(3);

/// Delete the profile of a stopped browser before bykit exits. Helper processes that were
/// just stopped can hold its files for a moment, so this retries briefly.
pub(crate) fn remove_profile(profile: &Path) {
    let limit = Instant::now() + PROFILE_GRACE;
    while profile.exists() && fs::remove_dir_all(profile).is_err() && Instant::now() < limit {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Tell when a browser could not be stopped completely: as a line of the error if the call
/// failed (with `--json`, stderr holds only the JSON error), else as a line on stderr.
pub(crate) fn report_leftovers<T>(result: Result<T>, stopped: bool) -> Result<T> {
    const LEFT: &str = "warning: browser processes may still be running";
    match result {
        Err(e) if !stopped => Err(Error {
            message: format!("{}\n{LEFT}", e.message),
            ..e
        }),
        result => {
            if !stopped {
                output::print(LEFT, 1);
            }
            result
        }
    }
}

/// The browser of a one-shot call and its profile. Each is put here as soon as it exists,
/// so however the call ends, the browser is stopped with its children and the profile is
/// deleted.
#[derive(Default)]
struct OneShot {
    child: Option<Child>,
    profile: Option<tempfile::TempDir>,
    #[cfg(windows)]
    job: Option<crate::process::RunJob>,
    /// Processes may still be running.
    left: bool,
}

impl OneShot {
    /// Stop the browser and its children. `child` still has its pid here: on Windows it is
    /// a handle, and on Unix it is waited for only afterwards.
    fn stop_browser(&mut self) -> Option<ExitStatus> {
        let mut child = self.child.take()?;
        #[cfg(windows)]
        if let Some(job) = self.job.take() {
            let previous_status = child.try_wait().ok().flatten();
            let _ = job.terminate();
            if job.wait_empty() {
                return previous_status.or_else(|| child.try_wait().ok().flatten());
            }
        }
        let stopped = port::kill_own(child.id());
        let _ = child.kill();
        #[cfg(windows)]
        // `kill_own` has waited already; waiting without a limit could hang.
        let status = child.try_wait().ok().flatten();
        #[cfg(unix)]
        let status = child.wait().ok();
        self.left |= !stopped || status.is_none();
        status
    }

    /// Stop the browser and delete the profile; false when processes may still be running.
    fn clean_up(&mut self) -> bool {
        self.stop_browser();
        if let Some(profile) = self.profile.take() {
            remove_profile(profile.path());
        }
        !self.left
    }
}

/// The `OneShot` of a call. On Unix the thread of `stop_on_signal` uses it too. It is locked
/// only for a moment at a time, so that thread never waits long for it.
#[derive(Default)]
struct Started(Arc<Mutex<OneShot>>);

impl Started {
    fn state(&self) -> MutexGuard<'_, OneShot> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn launch(&self, program: &Path, deadline: Instant, timeout: Duration) -> Result<Browser> {
        let profile = tempfile::tempdir()?;
        let path = profile.path().to_owned();
        self.state().profile = Some(profile);
        let mut command = Command::new(program);
        command
            .args(browser_args(&path))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        #[cfg(unix)]
        {
            // Its own process group, so helpers are stopped with it.
            use std::os::unix::process::CommandExt;
            command.process_group(0);
            // SAFETY: `no_core_dumps` only makes system calls, with no allocation or lock.
            unsafe {
                command.pre_exec(|| {
                    crate::process::no_core_dumps();
                    Ok(())
                });
            }
        }
        crate::process::keep_own_handles();
        {
            // Locked from the start of the browser until it is put here: the thread of
            // `stop_on_signal` either stops it or has left a signal to see before the start.
            let mut state = self.state();
            interrupted()?;
            let child = command
                .spawn()
                .map_err(|e| failed(format!("cannot start {}: {e}", program.display())))?;
            #[cfg(windows)]
            {
                state.job = crate::process::RunJob::new().filter(|job| job.assign(&child));
            }
            state.child = Some(child);
        }
        let endpoint = loop {
            if let Some(endpoint) = read_endpoint(&path) {
                break endpoint;
            }
            interrupted()?;
            let mut state = self.state();
            if state.child.as_mut().is_some_and(exited) {
                let status = state
                    .stop_browser()
                    .map_or_else(|| "unknown status".into(), |status| status.to_string());
                return Err(failed(format!(
                    "browser exited before it was ready ({status}); is another instance holding the profile?"
                )));
            }
            drop(state);
            if Instant::now() >= deadline {
                return Err(timed_out(timeout, "starting the browser").in_phase("browser_start"));
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        Browser::connect(&endpoint, deadline, timeout)
    }

    /// Stop the browser and delete the profile; false when processes may still be running.
    fn clean_up(&self) -> bool {
        self.state().clean_up()
    }

    /// Unix: starts a thread that stops the browser and deletes the profile as soon as a
    /// signal has come that a `signals::Watch` took note of, whatever the call is doing
    /// then. The call itself fails soon after: its browser is gone. The thread ends when
    /// the returned value is dropped.
    #[cfg(unix)]
    fn stop_on_signal(&self) -> std::sync::mpsc::Sender<()> {
        use std::sync::mpsc::{channel, RecvTimeoutError};
        let (call, ended) = channel::<()>();
        let state = Arc::clone(&self.0);
        std::thread::spawn(move || {
            // Nothing is ever sent: the wait ends when the call drops its side.
            let pause = Duration::from_millis(20);
            while ended.recv_timeout(pause) == Err(RecvTimeoutError::Timeout) {
                if crate::signals::received().is_some() {
                    state.lock().unwrap_or_else(|e| e.into_inner()).clean_up();
                    return;
                }
            }
        });
        call
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        self.clean_up();
    }
}

/// Unix: the error of a call that a signal to bykit interrupted, if one came.
fn interrupted() -> Result<()> {
    #[cfg(unix)]
    if let Some(signal) = crate::signals::received() {
        return Err(crate::signals::error(signal));
    }
    Ok(())
}

/// Whether `child` has exited, without giving up its pid (`try_wait` does, on Unix).
fn exited(child: &mut Child) -> bool {
    #[cfg(windows)]
    {
        matches!(child.try_wait(), Ok(Some(_)))
    }
    #[cfg(unix)]
    {
        crate::process::exited_unreaped(child)
    }
}

/// Times are cut to about ten years. Longer ones have the same effect, but the time that
/// many years from now may not exist for the system's clock.
const MAX_TIME: Duration = Duration::from_secs(10 * 365 * 24 * 60 * 60);

/// The moment after `time`, for times of any length.
pub(crate) fn from_now(time: Duration) -> Instant {
    Instant::now() + time.min(MAX_TIME)
}

/// Run `use_tab` on a page of a fresh headless browser, which is stopped afterwards, also
/// when a signal interrupts bykit (Unix).
pub(crate) fn one_shot<T>(
    timeout: Duration,
    on_dialog: OnDialog,
    use_tab: impl FnOnce(&mut Tab) -> Result<T>,
) -> Result<T> {
    let program = find_browser()?;
    // The browser leads its own process group, so a signal to bykit does not reach it. From
    // here on such a signal does not end bykit at once. Dropped last, after the browser has
    // been stopped.
    let _watch = crate::signals::Watch::start();
    let started = Started::default();
    #[cfg(unix)]
    let _thread = started.stop_on_signal();
    let result = started
        .launch(&program, from_now(timeout), timeout)
        .and_then(|mut browser| {
            browser.on_dialog = on_dialog;
            Tab::open(browser, timeout).map_err(|e| e.in_phase("tab_setup"))
        })
        .and_then(|mut tab| use_tab(&mut tab));
    let stopped = started.clean_up();
    // Whatever the call made of its lost browser, the signal is why it ends.
    #[cfg(unix)]
    let result = match interrupted() {
        Err(error) => {
            crate::signals::reported();
            Err(error)
        }
        Ok(()) => result,
    };
    report_leftovers(result, stopped)
}
