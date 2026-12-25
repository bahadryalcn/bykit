//! `page --session NAME`: one detached headless browser, kept between calls with its
//! default tab and any named ones (`--tab`).
//!
//! State lives in `<state>/bykit/sessions/NAME/`: `profile/` (the browser's user data dir),
//! `session.json` (`{pid, started, target, tabs?}`) and `lock`. The lock file serializes calls
//! (an exclusive `File::try_lock`) and its modification time is the idle clock: every call
//! touches it, and the watcher (`bykit __session-watch`, started with the browser) closes
//! the browser once it is older than the idle limit. A recorded pid only counts while it
//! runs with the recorded creation time, so a reused pid is never touched.
use crate::{
    capture::{self, Browser, OnDialog, Tab},
    failed, files, input,
    page::{self, because},
    port, Error, Result,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions, TryLockError},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// Seconds without a call before the watcher closes the browser (`BYKIT_SESSION_IDLE`).
const DEFAULT_IDLE: u64 = 15 * 60;
/// Shared grace for connecting, asking the browser to close, and waiting for profile saves.
const CLOSE_GRACE: Duration = Duration::from_secs(6);
/// How long closing a new tab that could not be recorded may take, even after the deadline.
const UNDO_GRACE: Duration = Duration::from_secs(1);
/// How long a closed tab may take to disappear.
const CLOSE_TAB_GRACE: Duration = Duration::from_secs(5);
/// The name of the tab every session has; it cannot be closed on its own.
const DEFAULT_TAB: &str = "default";
/// Tabs listed by `--tabs`, and characters of a title shown there.
const MAX_TABS: usize = 50;
const TITLE_CHARS: usize = 120;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct State {
    pid: u32,
    started: u64,
    #[cfg(target_os = "macos")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    precise_start: bool,
    /// The default tab.
    target: String,
    /// Named tabs and their target ids. Left out when empty; older versions ignore it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    tabs: BTreeMap<String, String>,
}

impl State {
    /// Drop named tabs that are not among the open `pages`; whether any was dropped.
    fn forget_closed(&mut self, pages: &[PageTarget]) -> bool {
        let before = self.tabs.len();
        self.tabs
            .retain(|_, target| pages.iter().any(|page| page.id == *target));
        self.tabs.len() != before
    }

    fn name_of(&self, target: &str) -> Option<&str> {
        if self.target == target {
            return Some(DEFAULT_TAB);
        }
        self.tabs
            .iter()
            .find(|(_, id)| *id == target)
            .map(|(name, _)| name.as_str())
    }
}

fn valid_name(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn check_name(name: &str) -> Result<()> {
    if valid_name(name) {
        Ok(())
    } else {
        Err(input(format!(
            "invalid session name `{name}`: use 1-32 of A-Z a-z 0-9 _ -"
        )))
    }
}

fn check_tab_name(name: &str) -> Result<()> {
    if valid_name(name) {
        return Ok(());
    }
    Err(because(
        "usage",
        input(format!(
            "invalid tab name `{name}`: use 1-32 of A-Z a-z 0-9 _ -"
        )),
    ))
}

fn root() -> Result<PathBuf> {
    crate::process::state_directory("sessions")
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
                            return Err(failed(format!("session {name} is busy"))
                                .with_reason("timeout")
                                .in_phase("session_lock"));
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
    running(state) == Ok(true)
}

fn running(state: &State) -> std::result::Result<bool, String> {
    #[cfg(target_os = "macos")]
    if !state.precise_start {
        return port::running_legacy_mac(state.pid);
    }
    port::running_started(state.pid, state.started)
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
/// and its websocket answers. A failed probe of an owned endpoint preserves the browser.
fn connect_live(
    dir: &Path,
    state: &State,
    deadline: Instant,
    timeout: Duration,
) -> Result<Option<Browser>> {
    if !alive(state) {
        return Ok(None);
    }
    let Some(endpoint) = owned_endpoint(dir, state) else {
        return Ok(None);
    };
    match probe_browser(&endpoint, deadline, timeout) {
        Ok(browser) => Ok(Some(browser)),
        Err(_) if running(state) == Ok(false) && Instant::now() < deadline => Ok(None),
        Err(error) => Err(error),
    }
}

fn probe_browser(endpoint: &str, deadline: Instant, timeout: Duration) -> Result<Browser> {
    let mut browser = Browser::connect(endpoint, deadline, timeout)?;
    let version = browser
        .call(None, "Browser.getVersion", json!({}))
        .map_err(|e| e.in_phase("browser_connect"))?;
    if version.get("product").is_none() {
        return Err(failed("invalid Browser.getVersion reply"));
    }
    Ok(browser)
}

/// A browser that the session does not own yet. However a failed start ends, it is
/// stopped with its children.
#[derive(Default)]
struct Starting {
    browser: Option<Detached>,
    /// Set only if this call made the profile. One that was there before holds the
    /// session's data, and another browser could be using it, so it stays.
    profile: Option<PathBuf>,
}

impl Starting {
    /// Start the browser detached on the session profile and connect to it.
    fn launch(
        &mut self,
        dir: &Path,
        deadline: Instant,
        timeout: Duration,
    ) -> Result<(Browser, u32, u64)> {
        let program = capture::find_browser()?;
        let profile = dir.join("profile");
        match fs::create_dir(&profile) {
            Ok(()) => self.profile = Some(profile.clone()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
        // A port file left by a crashed browser must not be mistaken for the new one.
        let _ = fs::remove_file(profile.join("DevToolsActivePort"));
        let args = capture::browser_args(&profile);
        let browser = self.browser.insert(spawn_detached(&program, &args, dir)?);
        let pid = browser.pid;
        let started = browser
            .start_time(&program)?
            .ok_or_else(exited_before_ready)?;
        let endpoint = loop {
            if let Some(endpoint) = capture::read_endpoint(&profile) {
                break endpoint;
            }
            if port::process_started(pid) != Some(started) {
                return Err(exited_before_ready());
            }
            if Instant::now() >= deadline {
                return Err(
                    capture::timed_out(timeout, "starting the browser").in_phase("browser_start")
                );
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        Ok((
            Browser::connect(&endpoint, deadline, timeout)?,
            pid,
            started,
        ))
    }

    /// The session owns the browser and the profile now.
    fn keep(mut self) {
        (self.browser, self.profile) = (None, None);
    }

    /// Stop the browser and delete the profile if it is new; false when processes may
    /// still be running.
    fn clean_up(&mut self) -> bool {
        // `browser` is dropped only after the kill, so its pid is still its own.
        let stopped = self
            .browser
            .take()
            .is_none_or(|browser| port::kill_own(browser.pid));
        if let Some(profile) = self.profile.take() {
            capture::remove_profile(&profile);
        }
        stopped
    }
}

impl Drop for Starting {
    fn drop(&mut self) {
        self.clean_up();
    }
}

/// Start the session's browser, record it and start its watcher. If any of it fails,
/// nothing of it stays. `stopped` becomes false when processes may still be running.
fn start(
    name: &str,
    dir: &Path,
    deadline: Instant,
    timeout: Duration,
    stopped: &mut bool,
) -> Result<(Browser, State)> {
    let mut starting = Starting::default();
    let result = starting
        .launch(dir, deadline, timeout)
        .and_then(|(mut browser, pid, started)| {
            let state = adopt(name, dir, &mut browser, pid, started)?;
            Ok((browser, state))
        });
    match result {
        Ok(session) => {
            starting.keep();
            Ok(session)
        }
        Err(e) => {
            *stopped &= starting.clean_up();
            Err(e)
        }
    }
}

struct PageTarget {
    id: String,
    url: String,
}

/// The open pages of a browser, in the browser's own order. Prerendered pages are not
/// tabs yet.
fn page_targets(browser: &mut Browser) -> Result<Vec<PageTarget>> {
    let targets = browser
        .call(None, "Target.getTargets", json!({}))
        .map_err(|e| e.in_phase("tab_setup"))?;
    Ok(targets["targetInfos"]
        .as_array()
        .map(|all| {
            all.iter()
                .filter(|t| t["type"] == "page" && t["subtype"] != "prerender")
                .filter_map(|t| {
                    Some(PageTarget {
                        id: t["targetId"].as_str()?.to_owned(),
                        url: t["url"].as_str().unwrap_or_default().to_owned(),
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

fn new_tab(browser: &mut Browser) -> Result<String> {
    let created = browser
        .call(None, "Target.createTarget", json!({"url": "about:blank"}))
        .map_err(|e| e.in_phase("tab_setup"))?;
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
    run_output(name, options).map(|output| output.text)
}

pub fn run_output(name: &str, options: &page::Options) -> Result<page::Output> {
    let text_output = |text| page::Output {
        text,
        extract: None,
    };
    if options.tabs {
        return list_tabs(name, options.timeout).map(text_output);
    }
    if let Some(tab) = options.close_tab {
        return close_tab(name, tab, options.timeout).map(text_output);
    }
    if let Some(tab) = options.tab {
        check_tab_name(tab)?;
    }
    let since = epoch_ms();
    let history = options.actions.iter().any(page::Action::changes_history);
    with_selected(
        name,
        options.tab,
        options.url,
        history,
        options.timeout,
        options.on_dialog,
        |tab, new, origin| {
            let mut suffix = format!(" · session {name}");
            if new {
                suffix.push_str(" (new)");
            }
            if let Some(tab_name) = options.tab {
                suffix.push_str(&format!(" · tab {tab_name}"));
                suffix.push_str(match origin {
                    Origin::Known => "",
                    Origin::New => " (new)",
                    Origin::Adopted => " (adopted)",
                });
            }
            let save_refs = options.a11y.is_some()
                || options.interactive.is_some()
                || options.annotate.is_some();
            let uses_refs =
                save_refs || history || options.actions.iter().any(page::Action::uses_ref);
            if !uses_refs {
                return page::read(tab, options, Some(since), &suffix, None);
            }
            // with_selected holds the session lock through both the read and the save.
            let path = root()?.join(name).join("a11y-refs.json");
            let mut refs = page::refs::Snapshot::load(&path)?;
            let output = page::read(tab, options, Some(since), &suffix, Some((&mut refs, &path)))?;
            if save_refs {
                refs.save(&path).map_err(|mut error| {
                    if let Some(path) = options.annotate {
                        error.message.push_str(&format!(
                            "\nAnnotated screenshot saved to {} before the references could be saved.",
                            crate::files::display(path)
                        ));
                    }
                    if !options.actions.is_empty() {
                        error.message.push_str(
                            "\nAll requested actions completed before the snapshot could be saved.",
                        );
                    }
                    error
                })?;
            }
            Ok(output)
        },
    )
}

/// Run `use_tab` on the session's default tab.
pub fn with_tab(
    name: &str,
    url: Option<&str>,
    timeout: Duration,
    use_tab: impl FnOnce(&mut Tab, bool) -> Result<String>,
) -> Result<String> {
    with_selected(
        name,
        None,
        url,
        false,
        timeout,
        OnDialog::Dismiss,
        |tab, new, _| use_tab(tab, new),
    )
}

/// How a call came by its tab.
enum Origin {
    Known,
    New,
    Adopted,
}

struct Selection<'a> {
    tab_name: Option<&'a str>,
    url: Option<&'a str>,
    allow_blank: bool,
}

/// Run `use_tab` on the tab called `tab_name`, or on the default one.
fn with_selected<T>(
    name: &str,
    tab_name: Option<&str>,
    url: Option<&str>,
    allow_blank: bool,
    timeout: Duration,
    on_dialog: OnDialog,
    use_tab: impl FnOnce(&mut Tab, bool, Origin) -> Result<T>,
) -> Result<T> {
    let mut stopped = true;
    let result = select_tab(
        name,
        Selection {
            tab_name,
            url,
            allow_blank,
        },
        timeout,
        on_dialog,
        &mut stopped,
        use_tab,
    );
    capture::report_leftovers(result, stopped)
}

/// `with_selected`; `stopped` becomes false when a browser this call had to stop may still
/// be running.
fn select_tab<T>(
    name: &str,
    selection: Selection<'_>,
    timeout: Duration,
    on_dialog: OnDialog,
    stopped: &mut bool,
    use_tab: impl FnOnce(&mut Tab, bool, Origin) -> Result<T>,
) -> Result<T> {
    let Selection {
        tab_name,
        url,
        allow_blank,
    } = selection;
    let deadline = capture::from_now(timeout);
    let dir = root()?.join(name);
    let lock = Lock::acquire(&dir, name, deadline)?;
    lock.touch();
    // Declared after `lock`, so it runs before the lock is released, on every return.
    let _touch = Touch(&lock);
    let recorded = read_state(&dir);
    let live = recorded
        .as_ref()
        .map(|state| connect_live(&dir, state, deadline, timeout))
        .transpose()
        .map_err(|error| crate::Error {
            message: format!(
                "{}\nthe browser of session {name} did not answer: raise --timeout, or end it with --close",
                error.message
            ),
            ..error
        })?
        .flatten();
    let (mut browser, mut state, new) = match (live, recorded) {
        (Some(browser), Some(state)) => (browser, state, false),
        (_, recorded) => {
            let running = recorded
                .as_ref()
                .map(running)
                .transpose()
                .map_err(|reason| failed(format!("session {name}: {reason}")))?;
            // Too little time was left to tell whether a running browser answers: it and
            // its pages stay.
            if running == Some(true) && Instant::now() >= deadline {
                return Err(capture::timed_out(timeout, "connecting to the session")
                    .in_phase("browser_connect"));
            }
            // Stale: a recorded browser that still runs but does not answer is ours; stop it.
            if let Some(state) = &recorded.filter(|_| running == Some(true)) {
                *stopped = port::kill_started(state.pid, state.started);
                // Another browser could not use its profile, and it must stay recorded.
                if !*stopped && port::running_started(state.pid, state.started) != Ok(false) {
                    return Err(failed(format!(
                        "session {name}: its browser does not answer and could not be stopped"
                    )));
                }
            }
            if url.is_none() {
                return Err(no_page(name));
            }
            let (browser, state) = start(name, &dir, deadline, timeout, stopped)?;
            (browser, state, true)
        }
    };
    let named = tab_name.filter(|tab| *tab != DEFAULT_TAB);
    let mut pages = 1;
    let mut older = !new;
    let mut selected = (state.target.clone(), Origin::Known);
    if !new || named.is_some() {
        let open = page_targets(&mut browser)?;
        if state.forget_closed(&open) {
            write_state(&dir, &state)?;
        }
        pages = open.len();
        if let Some(tab) = named {
            selected = named_tab(name, tab, url, &dir, &mut browser, &mut state, &open)?;
        } else if !open.iter().any(|page| page.id == state.target) {
            state.target = new_tab(&mut browser)?;
            write_state(&dir, &state)?;
            selected.0 = state.target.clone();
            pages += 1;
            older = false;
        }
    }
    let (target, origin) = selected;
    if pages > 1 || matches!(origin, Origin::New) {
        // Only the active tab is visible; input and screenshots hang on a hidden one.
        browser
            .call(None, "Target.activateTarget", json!({"targetId": target}))
            .map_err(|e| e.in_phase("tab_setup"))?;
    }
    browser.on_dialog = on_dialog;
    browser.unanswered = older && !matches!(origin, Origin::New);
    browser.way_out = Some(match named {
        Some(tab) => format!("--close-tab {tab} closes the tab"),
        None => "--close ends the session".into(),
    });
    let mut tab = Tab::attach(browser, &target, timeout, url.is_some())
        .map_err(|e| e.in_phase("tab_setup"))?;
    if url.is_none() && !allow_blank {
        let adopted = matches!(origin, Origin::Adopted);
        if let Err(e) = check_page(&mut tab, name, named, adopted) {
            return Err(tab.finish_failed(e.in_phase("tab_setup")));
        }
    }
    use_tab(&mut tab, new, origin)
}

fn no_page(name: &str) -> Error {
    input(format!("session {name} has no page yet: give a URL"))
}

/// Fail if the tab has no page yet. `named` is its name unless it is the default one.
fn check_page(tab: &mut Tab, name: &str, named: Option<&str>, adopted: bool) -> Result<()> {
    if let Some(tab_name) = named {
        // A popup can be written to at `about:blank`, or still be loading when adopted.
        let blank = "location.href==='about:blank'&&!document.body?.childNodes.length";
        if !adopted && tab.eval(blank.into())? == json!(true) {
            return Err(because(
                "usage",
                input(format!(
                    "tab {tab_name} of session {name} has no page yet: give a URL"
                )),
            ));
        }
    } else if tab.eval("location.href".into())? == json!("about:blank") {
        return Err(no_page(name));
    }
    Ok(())
}

/// The target of the tab `tab`: the recorded one, a new one when there is a URL to load,
/// else the only open page without a name (usually a popup), which gets this name.
fn named_tab(
    name: &str,
    tab: &str,
    url: Option<&str>,
    dir: &Path,
    browser: &mut Browser,
    state: &mut State,
    open: &[PageTarget],
) -> Result<(String, Origin)> {
    if let Some(target) = state.tabs.get(tab) {
        return Ok((target.clone(), Origin::Known));
    }
    if url.is_some() {
        let target = new_tab(browser)?;
        state.tabs.insert(tab.to_owned(), target.clone());
        if let Err(e) = write_state(dir, state) {
            // Unrecorded, it would look like a popup to later calls.
            let close = json!({"targetId": target});
            let _ = browser.clean_up(UNDO_GRACE, "Target.closeTarget", close);
            return Err(e);
        }
        return Ok((target, Origin::New));
    }
    let unnamed: Vec<&PageTarget> = open
        .iter()
        .filter(|page| state.name_of(&page.id).is_none())
        .collect();
    match unnamed[..] {
        [page] => {
            let target = page.id.clone();
            state.tabs.insert(tab.to_owned(), target.clone());
            write_state(dir, state)?;
            Ok((target, Origin::Adopted))
        }
        [] => Err(because(
            "not_found",
            input(format!(
                "session {name} has no tab {tab} and no unnamed tab to adopt: \
                 give a URL to open a new one"
            )),
        )),
        _ => Err(because(
            "multiple_matches",
            input(format!(
                "session {name} has no tab {tab}, and it is unclear which of {} unnamed tabs \
                 to adopt (--tabs lists them): give a URL to open a new one",
                unnamed.len()
            )),
        )),
    }
}

/// Run `work` on a live session; never starts or stops its browser. Like every call it
/// restarts the idle clock and forgets named tabs that were closed. `work` still sees
/// those names, so it can tell "closed" from "never there".
fn with_live(
    name: &str,
    timeout: Duration,
    work: impl FnOnce(&Path, &mut Browser, &mut State, &[PageTarget]) -> Result<String>,
) -> Result<String> {
    let not_running = format!("session {name}: not running");
    let dir = root()?.join(name);
    if !dir.is_dir() {
        return Ok(not_running);
    }
    let deadline = capture::from_now(timeout);
    let lock = Lock::acquire(&dir, name, deadline)?;
    let Some(mut state) = read_state(&dir) else {
        return Ok(not_running);
    };
    if !running(&state).map_err(|reason| failed(format!("session {name}: {reason}")))? {
        return Ok(not_running);
    }
    lock.touch();
    let _touch = Touch(&lock);
    let Ok(Some(mut browser)) = connect_live(&dir, &state, deadline, timeout) else {
        return Err(because(
            "browser",
            failed(format!(
                "the browser of session {name} does not answer: end it with --close"
            )),
        ));
    };
    let open = page_targets(&mut browser)?;
    let known = state.tabs.clone();
    if state.forget_closed(&open) {
        write_state(&dir, &state)?;
        state.tabs = known;
    }
    work(&dir, &mut browser, &mut state, &open)
}

/// One line per open page: the default tab, named tabs by name, then unnamed ones.
fn list_tabs(name: &str, timeout: Duration) -> Result<String> {
    with_live(name, timeout, |_, browser, state, open| {
        let mut pages: Vec<(Option<&str>, &PageTarget)> = open
            .iter()
            .map(|page| (state.name_of(&page.id), page))
            .collect();
        // The browser promises no order, so ids settle the order of unnamed tabs.
        pages.sort_by_key(|&(tab, page)| {
            let default = tab == Some(DEFAULT_TAB);
            (!default, tab.is_none(), tab, page.id.as_str())
        });
        let count = pages.len();
        let mut rows = Vec::new();
        for (tab, page) in pages.into_iter().take(MAX_TABS) {
            let title = page_title(browser, &page.id)?;
            rows.push(tab_row(tab, &title, &page.url));
        }
        Ok(tab_list(name, count, rows))
    })
}

fn tab_row(tab: Option<&str>, title: &str, url: &str) -> String {
    let title = page::flat(&page::network::redact_text(title), TITLE_CHARS);
    format!(
        "{} · {} · {}",
        tab.unwrap_or("(unnamed)"),
        if title.is_empty() {
            "(no title)"
        } else {
            &title
        },
        page::network::redact_url(url)
    )
}

/// `rows` are those of the first `MAX_TABS` of `count` tabs.
fn tab_list(name: &str, count: usize, rows: Vec<String>) -> String {
    let noun = if count == 1 { "tab" } else { "tabs" };
    let mut lines = vec![format!("session {name}: {count} {noun}")];
    let more = count - rows.len();
    lines.extend(rows);
    if more > 0 {
        lines.push(format!("(+{more} more)"));
    }
    lines.join("\n")
}

/// A page's own title. For a page without one, `Target.getTargets` makes a title from the
/// URL, query values included, so this asks for the navigation history instead. The
/// browser process answers that, even while a dialog blocks the page.
fn page_title(browser: &mut Browser, target: &str) -> Result<String> {
    let attach = json!({"targetId": target, "flatten": true});
    let attached = match browser.call(None, "Target.attachToTarget", attach) {
        Ok(attached) => attached,
        Err(e) if Instant::now() >= browser.deadline => return Err(e),
        // The page can close at any moment.
        Err(_) => return Ok("(closed)".into()),
    };
    let session = attached["sessionId"].as_str().unwrap_or_default();
    let history = browser.call(Some(session), "Page.getNavigationHistory", json!({}));
    // A crash of this page must not end the calls for the others.
    browser.forget_crash();
    let detach = json!({"sessionId": session});
    // Sent even after the deadline, but not waited for then.
    let _ = browser.clean_up(Duration::ZERO, "Target.detachFromTarget", detach);
    let history = match history {
        Ok(history) => history,
        Err(e) if Instant::now() >= browser.deadline => return Err(e),
        Err(_) => return Ok("(closed)".into()),
    };
    let at = history["currentIndex"].as_u64().unwrap_or_default() as usize;
    let title = history["entries"][at]["title"].as_str().unwrap_or_default();
    Ok(title.to_owned())
}

/// Close a named tab; the session keeps running.
fn close_tab(name: &str, tab: &str, timeout: Duration) -> Result<String> {
    check_tab_name(tab)?;
    if tab == DEFAULT_TAB {
        return Err(because(
            "usage",
            input("the default tab cannot be closed: use --close to end the session"),
        ));
    }
    with_live(name, timeout, |dir, browser, state, open| {
        let Some(target) = state.tabs.get(tab).cloned() else {
            return Err(because(
                "not_found",
                input(format!(
                    "session {name} has no tab {tab} (--tabs lists them)"
                )),
            ));
        };
        let is_open = |pages: &[PageTarget], id: &str| pages.iter().any(|page| page.id == id);
        if !is_open(open, &target) {
            return Ok(format!("tab {tab} of session {name} was already closed"));
        }
        state.forget_closed(open);
        if !is_open(open, &state.target) {
            // A browser without any page left may exit, which would end the session.
            state.target = new_tab(browser)?;
            write_state(dir, state)?;
        }
        browser
            .call(None, "Target.closeTarget", json!({"targetId": target}))
            .map_err(|e| e.in_phase("tab_close"))?;
        let limit = browser.deadline.min(Instant::now() + CLOSE_TAB_GRACE);
        while is_open(&page_targets(browser)?, &target) {
            if Instant::now() >= limit {
                // It stays recorded, so closing it can be tried again.
                return Err(failed(format!("tab {tab} of session {name} did not close"))
                    .with_reason("timeout")
                    .in_phase("tab_close"));
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        state.tabs.remove(tab);
        write_state(dir, state)?;
        Ok(format!("tab {tab} of session {name} closed"))
    })
}

/// Make a just-launched browser the session's: pick its tab, record it, start the watcher.
/// Give the window of a new session the default `--size` of `page` and `shot`. A call's
/// viewport override ends with its connection; from another window size, each call resized
/// the page twice, and a screenshot soon after another one waited a frame for that. Best
/// effort: an older browser cannot do it and only stays slower.
fn size_window(browser: &mut Browser, target: &str) {
    let target = json!({"targetId": target});
    let Ok(window) = browser.call(None, "Browser.getWindowForTarget", target) else {
        return;
    };
    let size = json!({"windowId": window["windowId"], "width": 1280, "height": 900});
    let _ = browser.call(None, "Browser.setContentsSize", size);
}

fn adopt(name: &str, dir: &Path, browser: &mut Browser, pid: u32, started: u64) -> Result<State> {
    // The browser's own first tab, so a session really has one tab.
    let started_tab = page_targets(browser)
        .ok()
        .and_then(|pages| pages.into_iter().next())
        .map(|page| page.id);
    let target = match started_tab {
        Some(target) => target,
        None => new_tab(browser)?,
    };
    size_window(browser, &target);
    let state = State {
        pid,
        started,
        #[cfg(target_os = "macos")]
        precise_start: true,
        target,
        tabs: BTreeMap::new(),
    };
    write_state(dir, &state)?;
    if let Err(e) = start_watcher(name, &state) {
        let _ = fs::remove_file(dir.join("session.json"));
        return Err(e);
    }
    Ok(state)
}

pub fn close(name: &str, timeout: Duration) -> Result<String> {
    let dir = root()?.join(name);
    if !dir.is_dir() {
        return Ok(format!("session {name}: not running"));
    }
    let lock = Lock::acquire(&dir, name, capture::from_now(timeout))?;
    let closed = match read_state(&dir) {
        Some(state) if running(&state) != Ok(false) => {
            if let Err(reason) = shut_down(&dir, &state) {
                if running(&state) == Ok(false) {
                    remove(&dir, lock);
                }
                // Otherwise it stays recorded, so closing it can be tried again.
                return Err(because(
                    "browser",
                    failed(format!(
                        "session {name} was not closed completely: browser processes may still be running\n{reason}"
                    )),
                ));
            }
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
/// browser still runs after the shared deadline, or at once when no connection was made.
fn shut_down(dir: &Path, state: &State) -> std::result::Result<(), String> {
    if !running(state)? {
        return Ok(());
    }
    port::close_started(state.pid, state.started, || graceful_close(dir, state))
}

fn graceful_close(dir: &Path, state: &State) {
    if let Some(endpoint) = owned_endpoint(dir, state) {
        let limit = Instant::now() + CLOSE_GRACE;
        if let Ok(mut browser) = Browser::connect(&endpoint, limit, CLOSE_GRACE) {
            // The browser may drop the connection before it answers.
            let _ = browser.call(None, "Browser.close", json!({}));
            drop(browser);
            loop {
                if running(state) == Ok(false) {
                    return;
                }
                let left = limit.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                std::thread::sleep(left.min(Duration::from_millis(50)));
            }
        }
    }
}

/// Remove the session's state while holding its lock. The lock file itself stays: deleting
/// it would let a call that waits on the old file and a call that creates a new one run at
/// the same time.
fn remove(dir: &Path, lock: Lock) {
    let _ = fs::remove_file(dir.join("session.json"));
    capture::remove_profile(&dir.join("profile"));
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
    // On Windows a process's current directory holds a directory handle. The watcher
    // sleeps between checks and can outlive a successful close briefly, so give it
    // the volume root rather than pinning an otherwise removable state directory.
    let cwd = if cfg!(windows) {
        exe.ancestors().last().unwrap_or(&exe).to_path_buf()
    } else {
        root()?
    };
    let watcher = spawn_detached(&exe, &args, &cwd)?;
    watcher.started(&exe).map(|_| ())
}

/// `bykit __session-watch NAME PID STARTED`: close the browser after the idle limit; exit
/// when the session ends, is relaunched (another pid) or the browser dies.
pub fn watch(name: &str, pid: u32, started: u64) {
    let Ok(root) = root() else {
        return;
    };
    let dir = root.join(name);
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
        if !ours(&state) || port::running_started(pid, started) == Ok(false) {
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
            if shut_down(&dir, &state).is_err() && port::running_started(pid, started) != Ok(false)
            {
                // Try again after another idle period.
                lock.touch();
                continue;
            }
        }
        remove(&dir, lock);
        return;
    }
}

/// A process from `spawn_detached`, which outlives this value. Until it is dropped, the
/// pid is not reused: on Windows because of the handle, on Unix because nobody waits for
/// the process before that.
struct Detached {
    pid: u32,
    #[cfg(windows)]
    handle: std::os::windows::io::OwnedHandle,
    /// Waited for only once this value is dropped (see `Drop`).
    #[cfg(unix)]
    child: Option<std::process::Child>,
}

/// On Unix the process is bykit's child. A bykit that exits hands it to init, which
/// reaps it; a bykit that keeps running (`bykit mcp --browser`) has to reap it itself.
/// Otherwise an exited browser stays a zombie: it still has its pid and start time, so it
/// looks like it is still running, and it keeps its process group, so closing the session
/// fails with "process group could not be stopped". A thread waits for exactly this child,
/// so no other child of bykit is reaped. The wait starts only after the drop, so code that
/// signals `pid` while it holds this value never reaches a reused pid; later calls check
/// the recorded start time, as they do for a browser that init reaped.
#[cfg(unix)]
impl Drop for Detached {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            // Without a thread, the child is left to init once bykit exits, as before.
            let _ = std::thread::Builder::new()
                .name("bykit-reap".into())
                .spawn(move || {
                    let _ = child.wait();
                });
        }
    }
}

impl Detached {
    /// The creation time, as `port::process_started` gives it. `None` when the process
    /// has already exited, which only Unix can tell here: on Windows the open handle still
    /// gives the creation time, and an unreadable one is an error.
    fn start_time(&self, program: &Path) -> Result<Option<u64>> {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            port::creation_time(self.handle.as_raw_handle())
                .map(Some)
                .ok_or_else(|| {
                    failed(format!(
                        "cannot read the start time of {}",
                        program.display()
                    ))
                })
        }
        #[cfg(unix)]
        {
            let _ = program;
            Ok(port::process_started(self.pid))
        }
    }

    /// `start_time` of a process that must still run, such as the session watcher.
    fn started(&self, program: &Path) -> Result<u64> {
        self.start_time(program)?
            .ok_or_else(|| failed(format!("{} exited at once", program.display())))
    }
}

/// A session browser that exited before it wrote its DevTools port, whether that is seen
/// before or after its start time could be read.
fn exited_before_ready() -> Error {
    failed("browser exited before it was ready; is another instance holding the session profile?")
}

/// Start `program` outside bykit's process group, job and console, with null stdio and no
/// inherited handles, so a caller reading bykit's pipes sees EOF when bykit exits.
#[cfg(windows)]
fn spawn_detached(program: &Path, args: &[String], cwd: &Path) -> Result<Detached> {
    use std::os::windows::{
        ffi::OsStrExt,
        io::{FromRawHandle, OwnedHandle},
    };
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
        // points into a live, NUL-terminated buffer; of the returned handles, the thread's
        // is closed here and the process's is owned by the result.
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
                CloseHandle(info.hThread);
                return Ok(Detached {
                    pid: info.dwProcessId,
                    handle: OwnedHandle::from_raw_handle(info.hProcess),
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
fn spawn_detached(program: &Path, args: &[String], cwd: &Path) -> Result<Detached> {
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
    // `no_core_dumps` only makes system calls, too.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            crate::process::no_core_dumps();
            Ok(())
        });
    }
    let child = command
        .spawn()
        .map_err(|e| failed(format!("cannot start {}: {e}", program.display())))?;
    // It outlives this call; once the value is dropped, a thread reaps it if it exits
    // while bykit still runs, else init does.
    Ok(Detached {
        pid: child.id(),
        child: Some(child),
    })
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
    fn an_early_browser_exit_has_one_message() {
        // tests/capture.rs expects this for a fake browser that exits at once, on every
        // platform, however early the exit is seen.
        let error = exited_before_ready();
        assert_eq!(error.code, 1);
        assert!(error
            .message
            .starts_with("browser exited before it was ready; "));
    }

    #[test]
    fn a_new_session_window_gets_the_default_size() {
        use crate::capture::tests::{fake_browser, result};
        for old in [false, true] {
            let (mut browser, calls) =
                fake_browser(Duration::from_secs(5), OnDialog::Dismiss, move |call| {
                    if old {
                        let error = json!({"message": "method not found"});
                        return vec![json!({"id": call["id"], "error": error})];
                    }
                    vec![result(call, json!({"windowId": 7}))]
                });
            size_window(&mut browser, "page");
            drop(browser);
            let calls = calls.join().unwrap();
            assert_eq!(calls[0]["method"], "Browser.getWindowForTarget");
            assert_eq!(calls[0]["params"], json!({"targetId": "page"}));
            if old {
                assert_eq!(calls.len(), 1);
            } else {
                assert_eq!(calls[1]["method"], "Browser.setContentsSize");
                assert_eq!(
                    calls[1]["params"],
                    json!({"windowId": 7, "width": 1280, "height": 900})
                );
            }
        }
    }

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
    fn a_slow_version_reply_can_use_the_full_probe_budget() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let endpoint = format!("{}/devtools/browser/test", listener.local_addr().unwrap());
        let timeout = Duration::from_secs(15);
        let deadline = Instant::now() + timeout;
        let server = std::thread::spawn(move || {
            let stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(Instant::now() < deadline, "no DevTools connection");
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(e) => panic!("{e}"),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream.set_read_timeout(Some(timeout)).unwrap();
            stream.set_write_timeout(Some(timeout)).unwrap();
            let mut socket = tungstenite::accept(stream).unwrap();
            let request = socket.read().unwrap();
            let request: serde_json::Value =
                serde_json::from_str(request.to_text().unwrap()).unwrap();
            assert_eq!(request["method"], "Browser.getVersion");
            std::thread::sleep(Duration::from_millis(3200));
            let reply = json!({"id": request["id"], "result": {"product": "test"}});
            socket
                .send(tungstenite::Message::Text(reply.to_string().into()))
                .unwrap();
        });
        assert!(probe_browser(&endpoint, deadline, timeout).is_ok());
        server.join().unwrap();
    }

    #[test]
    fn state_round_trips_as_spec_json() {
        let mut state = State {
            pid: 7,
            started: 9,
            #[cfg(target_os = "macos")]
            precise_start: false,
            target: "T".into(),
            tabs: BTreeMap::new(),
        };
        let text = serde_json::to_string(&state).unwrap();
        assert_eq!(text, r#"{"pid":7,"started":9,"target":"T"}"#);
        assert_eq!(serde_json::from_str::<State>(&text).unwrap(), state);
        state.tabs.insert("admin".into(), "U".into());
        let text = serde_json::to_string(&state).unwrap();
        assert_eq!(
            text,
            r#"{"pid":7,"started":9,"target":"T","tabs":{"admin":"U"}}"#
        );
        assert_eq!(serde_json::from_str::<State>(&text).unwrap(), state);
    }

    #[test]
    fn closed_tabs_are_forgotten_but_the_default_stays() {
        let page = |id: &str| PageTarget {
            id: id.into(),
            url: String::new(),
        };
        let mut state = State {
            pid: 7,
            started: 9,
            #[cfg(target_os = "macos")]
            precise_start: false,
            target: "gone".into(),
            tabs: [("a", "A"), ("b", "B")]
                .map(|(name, id)| (name.to_owned(), id.to_owned()))
                .into(),
        };
        assert!(!state.forget_closed(&[page("A"), page("B")]));
        assert!(state.forget_closed(&[page("B"), page("C")]));
        assert_eq!(state.tabs.keys().collect::<Vec<_>>(), ["b"]);
        assert_eq!(state.target, "gone");
        assert_eq!(state.name_of("B"), Some("b"));
        assert_eq!(state.name_of("gone"), Some("default"));
        assert_eq!(state.name_of("C"), None);
    }

    #[test]
    fn tab_names_have_their_own_error() {
        assert!(check_tab_name("admin_1").is_ok());
        for bad in ["", "a b", "../x", "é", &"x".repeat(33)] {
            let error = check_tab_name(bad).unwrap_err();
            assert_eq!((error.code, error.reason), (2, Some("usage")), "{bad}");
            assert!(error.message.starts_with("invalid tab name"), "{bad}");
        }
    }

    #[test]
    fn tab_lists_are_redacted_and_limited() {
        assert_eq!(
            tab_row(Some("a"), " Two\n lines ", "http://u:S@h/p?t=S#S"),
            "a · Two lines · http://h/p?t=…"
        );
        assert_eq!(
            tab_row(None, "", "blob:http://h/S"),
            "(unnamed) · (no title) · blob:…"
        );
        let long = tab_row(None, &"t".repeat(500), "about:blank");
        assert_eq!(
            long,
            format!("(unnamed) · {}… · about:blank", "t".repeat(TITLE_CHARS))
        );
        assert_eq!(
            tab_list("s", 1, vec!["one".into()]),
            "session s: 1 tab\none"
        );
        let list = tab_list("s", MAX_TABS + 3, vec!["row".into(); MAX_TABS]);
        assert_eq!(list.lines().count(), 1 + MAX_TABS + 1);
        assert!(list.starts_with("session s: 53 tabs\nrow\n"));
        assert!(list.ends_with("row\n(+3 more)"));
    }
}
