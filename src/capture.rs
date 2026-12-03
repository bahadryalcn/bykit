//! Screenshot a URL with an installed Chromium-family browser over the DevTools protocol.
//!
//! Transport is a websocket on `--remote-debugging-port=0` (the browser writes the chosen port
//! to `DevToolsActivePort` in the profile), not `--remote-debugging-pipe`: the pipe needs
//! inherited fds 3 and 4, which `std::process::Command` cannot hand over on Windows. The port
//! listens on 127.0.0.1 only and lives as long as the throwaway profile.
use crate::{failed, files, input, output, page, page::network, port, Error, Result};
use serde::{
    de::{DeserializeOwned, IgnoredAny},
    Deserialize,
};
use serde_json::{json, Map, Value};
use std::{
    fs,
    io::{self, Write as _},
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};
use tungstenite::{Message, Utf8Bytes, WebSocket};

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    pub fn name(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

/// What to do with a JavaScript dialog that opens on the page.
#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub enum OnDialog {
    #[default]
    Leave,
    Dismiss,
    Accept,
}

pub struct Options<'a> {
    pub url: Option<&'a str>,
    pub out: &'a Path,
    pub sizes: Vec<(u32, u32)>,
    pub themes: Vec<Theme>,
    pub selector: Option<&'a str>,
    pub wait_ms: u64,
    pub wait_for: Option<&'a str>,
    pub full_page: bool,
    pub reduced_motion: bool,
    pub timeout: Duration,
}

pub fn is_url(text: &str) -> bool {
    ["http://", "https://", "file://"].iter().any(|scheme| {
        text.len() > scheme.len() && text[..scheme.len()].eq_ignore_ascii_case(scheme)
    })
}

/// `1280x900,800x900`; a bare width keeps the default 900 px height.
pub fn parse_sizes(spec: &str) -> Result<Vec<(u32, u32)>> {
    let bad = || input("--size expects WIDTHxHEIGHT[,WIDTHxHEIGHT…], e.g. 1280x900,800x900");
    let mut sizes = Vec::new();
    for part in spec.split(',') {
        let part = part.trim().to_ascii_lowercase();
        let (width, height) = match part.split_once('x') {
            Some((w, h)) => (w, h),
            None => (part.as_str(), "900"),
        };
        let (width, height): (u32, u32) = (
            width.parse().map_err(|_| bad())?,
            height.parse().map_err(|_| bad())?,
        );
        if !(1..=16384).contains(&width) || !(1..=16384).contains(&height) {
            return Err(input("--size width and height must be 1-16384 px"));
        }
        if !sizes.contains(&(width, height)) {
            sizes.push((width, height));
        }
    }
    Ok(sizes)
}

/// `light,dark`; empty means "leave the browser default".
pub fn parse_themes(spec: &str) -> Result<Vec<Theme>> {
    let mut themes = Vec::new();
    for part in spec.split(',') {
        let theme = match part.trim().to_ascii_lowercase().as_str() {
            "light" => Theme::Light,
            "dark" => Theme::Dark,
            other => {
                return Err(input(format!(
                    "--theme expects light or dark (comma separated), got `{other}`"
                )))
            }
        };
        if !themes.contains(&theme) {
            themes.push(theme);
        }
    }
    Ok(themes)
}

/// One file per theme × size: `a.png` alone, else `a-dark-1280.png`. The size part is the
/// width, or `WxH` when two sizes share a width.
pub fn output_names(
    out: &Path,
    sizes: &[(u32, u32)],
    themes: &[Theme],
) -> Vec<(PathBuf, Option<Theme>, (u32, u32))> {
    let stem = out
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "shot".into());
    let widths_unique = sizes
        .iter()
        .all(|a| sizes.iter().filter(|b| b.0 == a.0).count() == 1);
    let mut names = Vec::new();
    let theme_options: Vec<Option<Theme>> = if themes.is_empty() {
        vec![None]
    } else {
        themes.iter().copied().map(Some).collect()
    };
    for theme in theme_options {
        for &(width, height) in sizes {
            let mut name = stem.clone();
            if themes.len() > 1 {
                name.push('-');
                name.push_str(theme.map_or("", Theme::name));
            }
            if sizes.len() > 1 {
                name.push_str(&if widths_unique {
                    format!("-{width}")
                } else {
                    format!("-{width}x{height}")
                });
            }
            let file = format!("{name}.png");
            names.push((out.with_file_name(file), theme, (width, height)));
        }
    }
    names
}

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
fn discover(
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
    /// Processes may still be running.
    left: bool,
}

impl OneShot {
    fn launch(&mut self, program: &Path, deadline: Instant, timeout: Duration) -> Result<Browser> {
        let profile = self.profile.insert(tempfile::tempdir()?).path().to_owned();
        let mut command = Command::new(program);
        command
            .args(browser_args(&profile))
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
        let child = command
            .spawn()
            .map_err(|e| failed(format!("cannot start {}: {e}", program.display())))?;
        let child = self.child.insert(child);
        let endpoint = loop {
            if let Some(endpoint) = read_endpoint(&profile) {
                break endpoint;
            }
            if exited(child) {
                let status = self
                    .stop_browser()
                    .map_or_else(|| "unknown status".into(), |status| status.to_string());
                return Err(failed(format!(
                    "browser exited before it was ready ({status}); is another instance holding the profile?"
                )));
            }
            if Instant::now() >= deadline {
                return Err(timed_out(timeout, "starting the browser").in_phase("browser_start"));
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        Browser::connect(&endpoint, deadline, timeout)
    }

    /// Stop the browser and its children. `child` still has its pid here: on Windows it is
    /// a handle, and on Unix it is waited for only afterwards.
    fn stop_browser(&mut self) -> Option<ExitStatus> {
        let mut child = self.child.take()?;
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

impl Drop for OneShot {
    fn drop(&mut self) {
        self.clean_up();
    }
}

/// Whether `child` has exited, without giving up its pid (`try_wait` does, on Unix).
fn exited(child: &mut Child) -> bool {
    #[cfg(windows)]
    {
        matches!(child.try_wait(), Ok(Some(_)))
    }
    #[cfg(unix)]
    {
        // SAFETY: `info` is a plain output buffer; WNOWAIT leaves the child waitable.
        unsafe {
            let mut info: libc::siginfo_t = std::mem::zeroed();
            let flags = libc::WEXITED | libc::WNOHANG | libc::WNOWAIT;
            libc::waitid(libc::P_PID, child.id() as libc::id_t, &mut info, flags) == 0
                && info.si_signo == libc::SIGCHLD
        }
    }
}

/// Times are cut to about ten years. Longer ones have the same effect, but the time that
/// many years from now may not exist for the system's clock.
const MAX_TIME: Duration = Duration::from_secs(10 * 365 * 24 * 60 * 60);

/// The moment after `time`, for times of any length.
pub(crate) fn from_now(time: Duration) -> Instant {
    Instant::now() + time.min(MAX_TIME)
}

/// Run `use_tab` on a page of a fresh headless browser, which is stopped afterwards.
pub(crate) fn one_shot(
    timeout: Duration,
    on_dialog: OnDialog,
    use_tab: impl FnOnce(&mut Tab) -> Result<String>,
) -> Result<String> {
    let program = find_browser()?;
    let mut started = OneShot::default();
    let result = started
        .launch(&program, from_now(timeout), timeout)
        .and_then(|mut browser| {
            browser.on_dialog = on_dialog;
            Tab::open(browser, timeout).map_err(|e| e.in_phase("tab_setup"))
        })
        .and_then(|mut tab| use_tab(&mut tab));
    report_leftovers(result, started.clean_up())
}

/// A message from the browser: the answer to a call (with `id`) or an event (with `method`).
#[derive(Deserialize)]
struct Incoming<T> {
    id: Option<u64>,
    #[serde(default)]
    result: T,
    error: Option<Value>,
    method: Option<String>,
    #[serde(default)]
    params: Value,
}

impl<T> Incoming<T> {
    /// `{"method": …, "params": …}` of an event.
    fn event(self) -> Option<Value> {
        let mut event = Map::new();
        event.insert("method".into(), self.method?.into());
        event.insert("params".into(), self.params);
        Some(event.into())
    }
}

/// The most time that one write may take. Some systems refuse very long limits.
const MAX_WRITE: Duration = Duration::from_secs(60 * 60);
/// The least time for sending one message, also after the deadline. It is enough when the
/// browser reads at all.
const MIN_SEND: Duration = Duration::from_millis(50);

/// The socket of a connection. Reads and writes fail once `limit` has passed, also when the
/// browser reads very slowly or sends a message in many small parts.
struct Stream {
    tcp: TcpStream,
    limit: Instant,
    /// While the connection is being set up, one read can take until `limit`. Later, it
    /// has a short timeout of its own.
    connecting: bool,
    /// A write failed. The browser can have got a part of a message, and some systems do
    /// not say how much was sent, so nothing more can be sent on this connection.
    broken: bool,
}

impl Stream {
    fn new(tcp: TcpStream, limit: Instant) -> Self {
        Self {
            tcp,
            limit,
            connecting: false,
            broken: false,
        }
    }

    /// The time until `limit`, or an error if there is none.
    fn left(&self) -> io::Result<Duration> {
        let left = self.limit.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(left)
    }

    fn write_some(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.broken {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        loop {
            let left = self.left()?;
            self.tcp.set_write_timeout(Some(left.min(MAX_WRITE)))?;
            match self.tcp.write(bytes) {
                // A signal came before anything was sent.
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                result => return result,
            }
        }
    }
}

impl io::Read for Stream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        loop {
            // On an error, what has arrived of a message stays in the buffer of tungstenite.
            let left = self.left()?;
            if self.connecting {
                self.tcp.set_read_timeout(Some(left))?;
            }
            match self.tcp.read(buffer) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                // A blocking handshake uses the remaining deadline as its socket timeout.
                Err(e) if self.connecting && e.kind() == io::ErrorKind::WouldBlock => {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                result => return result,
            }
        }
    }
}

impl io::Write for Stream {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.write_some(bytes);
        self.broken |= written.is_err();
        written.map_err(|e| match e.kind() {
            // The name for a timeout on Unix. tungstenite would try again later.
            io::ErrorKind::WouldBlock => io::ErrorKind::TimedOut.into(),
            _ => e,
        })
    }

    fn flush(&mut self) -> io::Result<()> {
        self.tcp.flush()
    }
}

/// Dialogs listed in the output; later ones are only counted.
const MAX_DIALOGS: usize = 20;
/// How long an answered dialog may take to close, and the most that `finish_dialogs` adds.
const DIALOG_GRACE: Duration = Duration::from_secs(1);

/// The dialogs that opened on the page during this call. Their text can hold secrets, so
/// only the kind (`alert`, `confirm`, …) is ever kept.
#[derive(Default)]
struct Dialogs {
    /// The page's DevTools session. Only the one that reported a dialog can answer it.
    session: String,
    /// The kind of the dialog that is open.
    open: Option<&'static str>,
    /// The answer to the open dialog was sent.
    answered: bool,
    /// One opened since the last call was sent, and that call has no reply yet.
    during_call: bool,
    /// A `beforeunload` dialog was dismissed, which cancels the navigation.
    stayed: bool,
    total: usize,
    /// The first ones, and once they were closed, whether they were accepted.
    first: Vec<(&'static str, Option<bool>)>,
    /// A `beforeunload` dialog that is not in `first` was dismissed.
    stayed_unlisted: bool,
}

impl Dialogs {
    fn opened(&mut self, kind: Option<&str>) {
        let kind = ["alert", "confirm", "prompt", "beforeunload"]
            .into_iter()
            .find(|known| Some(*known) == kind)
            .unwrap_or("unknown");
        self.open = Some(kind);
        self.answered = false;
        self.during_call = true;
        self.total += 1;
        if self.total <= MAX_DIALOGS {
            self.first.push((kind, None));
        }
    }

    fn closed(&mut self, accepted: bool) {
        let Some(kind) = self.open.take() else {
            return;
        };
        let stayed = kind == "beforeunload" && !accepted;
        self.stayed |= stayed;
        if self.total > MAX_DIALOGS {
            self.stayed_unlisted |= stayed;
        } else if let Some(last) = self.first.last_mut() {
            last.1 = Some(accepted);
        }
    }

    /// The output section; empty without dialogs.
    fn lines(&self) -> Vec<String> {
        if self.total == 0 {
            return Vec::new();
        }
        let mut lines = vec![format!("--- dialogs: {} ---", self.total)];
        lines.extend(self.first.iter().map(|(kind, accepted)| {
            let outcome = match accepted {
                Some(true) => "accepted",
                Some(false) if *kind == "beforeunload" => "dismissed, so the page stayed open",
                Some(false) => "dismissed",
                None => "not answered",
            };
            format!("{kind}: {outcome}")
        }));
        let more = self.total - self.first.len();
        if more > 0 {
            let stayed = if self.stayed_unlisted {
                ", with a beforeunload that was dismissed, so the page stayed open"
            } else {
                ""
            };
            lines.push(format!("(+{more} more{stayed})"));
        }
        lines
    }
}

/// The most `Page.frameNavigated` events kept while a page loads; older ones are dropped.
const MAX_NAVIGATIONS: usize = 1000;

/// A connection to a browser; dropping it leaves the browser running.
pub(crate) struct Browser {
    socket: WebSocket<Stream>,
    next_id: u64,
    /// The events that something can wait for; see `keep`.
    events: Vec<Value>,
    /// `Tab::load` is running.
    loading: bool,
    /// Set by `Tab::watch_console`. Console events are reduced to lines when they arrive.
    console: Option<page::Console>,
    /// Set by `Tab::watch_network`. Network events carry headers and post data, so each is
    /// reduced to a redacted row when it arrives and never kept.
    network: Option<network::Log>,
    /// Set before a page is attached, so that every dialog gets this answer.
    pub(crate) on_dialog: OnDialog,
    dialogs: Dialogs,
    /// Fail calls while a dialog is open, and do not answer it yet: until it is closed the
    /// page ignores input.
    stop_on_dialog: bool,
    /// The page's process is gone: most calls would never be answered.
    crashed: bool,
    /// The last call was sent, at least in part. After the deadline, calls are not sent.
    sent: bool,
    /// Cleanup is running. Its calls are sent even after the deadline.
    cleaning: bool,
    /// The release of a button or key that waits for a dialog to close; see `Tab::release`.
    held: Option<(&'static str, Value)>,
    /// What ends a session's tab, for errors about a page that is blocked.
    pub(crate) way_out: Option<String>,
    /// The tab is older than this connection, and its page has not answered yet. The cause
    /// can be a dialog from before: only a connection that was there when it opened knows
    /// about it and can answer it.
    pub(crate) unanswered: bool,
    pub(crate) deadline: Instant,
    timeout: Duration,
}

impl Browser {
    /// Connect to a running browser's DevTools websocket (`127.0.0.1:PORT/PATH`).
    pub(crate) fn connect(endpoint: &str, deadline: Instant, timeout: Duration) -> Result<Self> {
        let (host, path) = endpoint.split_once('/').unwrap_or((endpoint, ""));
        let address: std::net::SocketAddr = host
            .parse()
            .map_err(|_| failed(format!("bad DevTools address {host}")))?;
        let left = deadline
            .saturating_duration_since(Instant::now())
            .max(Duration::from_millis(1));
        let stream = TcpStream::connect_timeout(&address, left.min(Duration::from_secs(2)))
            .map_err(|e| connection_error(e.kind(), e.to_string()))?;
        stream.set_nodelay(true)?;
        let limit = deadline
            .min(from_now(Duration::from_secs(10)))
            .max(from_now(Duration::from_millis(1)));
        let mut stream = Stream::new(stream, limit);
        stream.connecting = true;
        let (mut socket, _) =
            tungstenite::client(format!("ws://{host}/{path}"), stream).map_err(|e| {
                let message = format!("browser DevTools handshake failed: {e}");
                match e {
                    tungstenite::HandshakeError::Failure(tungstenite::Error::Io(e)) => {
                        connection_error(e.kind(), message)
                    }
                    _ => failed(message),
                }
            })?;
        let stream = socket.get_mut();
        stream.connecting = false;
        stream
            .tcp
            .set_read_timeout(Some(Duration::from_millis(50)))?;
        Ok(Self::new(socket, deadline, timeout))
    }

    fn new(socket: WebSocket<Stream>, deadline: Instant, timeout: Duration) -> Self {
        Self {
            socket,
            next_id: 0,
            events: Vec::new(),
            loading: false,
            console: None,
            network: None,
            on_dialog: OnDialog::default(),
            dialogs: Dialogs::default(),
            stop_on_dialog: false,
            crashed: false,
            sent: false,
            cleaning: false,
            held: None,
            way_out: None,
            unanswered: false,
            deadline,
            timeout,
        }
    }

    /// Take in an event that arrived while waiting for something else. A page can cause
    /// any number of events of any size, so only what is needed of them is kept.
    fn keep(&mut self, event: Value) {
        let params = &event["params"];
        match event["method"].as_str().unwrap_or_default() {
            // Not stored: they hold the dialog's text.
            "Page.javascriptDialogOpening" => self.dialogs.opened(params["type"].as_str()),
            "Page.javascriptDialogClosed" => self.dialogs.closed(params["result"] == true),
            "Inspector.targetCrashed" => self.crashed = true,
            "Inspector.targetReloadedAfterCrash" => {
                self.crashed = false;
                self.events.push(event);
            }
            // The result of bykit's own mouse input.
            "Input.dragIntercepted" => self.events.push(event),
            // For `Tab::load`, which needs only the order of these two.
            "Page.frameNavigated" if self.loading && params["frame"]["parentId"].is_null() => {
                let is_navigation = |event: &Value| event["method"] == "Page.frameNavigated";
                let count = self.events.iter().filter(|e| is_navigation(e)).count();
                if count >= MAX_NAVIGATIONS {
                    if let Some(oldest) = self.events.iter().position(is_navigation) {
                        self.events.remove(oldest);
                    }
                }
                let frame = json!({"loaderId": params["frame"]["loaderId"]});
                let params = json!({ "frame": frame });
                let event = json!({"method": "Page.frameNavigated", "params": params});
                self.events.push(event);
            }
            "Page.loadEventFired" if self.loading => {
                // A second one directly after the first adds nothing.
                let last = self.events.last();
                if last.is_none_or(|last| last["method"] != "Page.loadEventFired") {
                    self.events.push(json!({"method": "Page.loadEventFired"}));
                }
            }
            "Runtime.consoleAPICalled" | "Runtime.exceptionThrown" | "Log.entryAdded" => {
                if let Some(console) = &mut self.console {
                    console.event(&event);
                }
            }
            method if method.starts_with("Network.") => {
                if let Some(log) = &mut self.network {
                    log.event(&event);
                }
            }
            _ => {}
        }
    }

    /// `timed_out`, but an open dialog is named instead: it holds up the page until it is
    /// closed, however long the timeout is.
    fn out_of_time(&self, doing: &str) -> Error {
        match self.dialogs.open {
            Some(kind) => failed(format!(
                "timed out after {}s while {doing}: a dialog ({kind}) blocks the page",
                self.timeout.as_secs()
            )),
            None => timed_out(self.timeout, doing),
        }
    }

    /// Answer the open dialog, once. This only sends, so it is safe while a call waits for
    /// its reply: `Page.javascriptDialogClosed` tells the outcome, and the reply to the
    /// answer is skipped. If that is an error, the dialog still counts as open.
    fn answer_dialog(&mut self) -> Result<()> {
        if self.dialogs.open.is_none() || self.dialogs.answered || self.stop_on_dialog {
            return Ok(());
        }
        let accept = match self.on_dialog {
            OnDialog::Leave => return Ok(()),
            OnDialog::Dismiss => false,
            OnDialog::Accept => true,
        };
        self.dialogs.answered = true;
        let session = self.dialogs.session.clone();
        let answer = json!({"accept": accept});
        self.send(Some(&session), "Page.handleJavaScriptDialog", answer)?;
        Ok(())
    }

    /// Fail if the deadline has passed.
    fn check_time(&self) -> Result<()> {
        if Instant::now() >= self.deadline {
            return Err(self.out_of_time("waiting for the browser"));
        }
        Ok(())
    }

    /// `read` unless the deadline has passed.
    fn receive(&mut self) -> Result<Option<Utf8Bytes>> {
        self.check_time()?;
        self.read()
    }

    /// Answer an open dialog, then read one message if any arrives within the socket's
    /// short read timeout.
    fn read(&mut self) -> Result<Option<Utf8Bytes>> {
        self.answer_dialog()?;
        self.check_connection()?;
        // Reading also answers the browser's pings.
        self.limit_io();
        match self.socket.read() {
            Ok(Message::Text(text)) => Ok(Some(text)),
            Ok(Message::Close(_)) => Err(failed("browser closed the connection")),
            Ok(_) => Ok(None),
            Err(tungstenite::Error::Io(e))
                if !self.broken()
                    && matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
            {
                Ok(None)
            }
            Err(e) => Err(failed(format!("browser connection lost: {e}"))),
        }
    }

    /// Take in one message, if any arrives soon, while no call waits for its reply. The
    /// caller checks the time.
    fn pump(&mut self) -> Result<()> {
        let event = self.read()?.and_then(|text| {
            let message = serde_json::from_str::<Incoming<IgnoredAny>>(&text).ok()?;
            message.event()
        });
        if let Some(event) = event {
            self.keep(event);
        }
        Ok(())
    }

    /// Whether an earlier message was not sent completely.
    fn broken(&self) -> bool {
        self.socket.get_ref().broken
    }

    /// Fail if nothing more can be sent.
    fn check_connection(&self) -> Result<()> {
        if self.broken() {
            let problem = "browser connection lost: an earlier message was not sent completely";
            return Err(page::because("browser", failed(problem)));
        }
        Ok(())
    }

    /// Limit the next reads and writes. During cleanup, `deadline` is its own limit.
    fn limit_io(&mut self) {
        let limit = self.deadline.max(Instant::now() + MIN_SEND);
        self.socket.get_mut().limit = limit;
    }

    /// Send a call without waiting for its reply. Returns the id that the reply will have.
    fn send(&mut self, session: Option<&str>, method: &str, params: Value) -> Result<u64> {
        self.check_connection()?;
        self.next_id += 1;
        let id = self.next_id;
        let mut request = json!({"id": id, "method": method, "params": params});
        if let Some(session) = session {
            request["sessionId"] = json!(session);
        }
        self.limit_io();
        match self.socket.send(Message::text(request.to_string())) {
            Ok(()) => Ok(id),
            Err(e) => {
                self.socket.get_mut().broken = true;
                Err(match e {
                    tungstenite::Error::Io(e) if e.kind() == io::ErrorKind::TimedOut => {
                        self.out_of_time("sending to the browser")
                    }
                    e => failed(format!("browser connection lost: {e}")),
                })
            }
        }
    }

    pub(crate) fn call(
        &mut self,
        session: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<Value> {
        self.call_as(session, method, params)
    }

    /// `call` that parses the result straight into `T`. A large result takes many times its
    /// size as a `Value`, so `T` should hold only the fields that are needed.
    fn call_as<T: DeserializeOwned + Default>(
        &mut self,
        session: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<T> {
        self.dialogs.during_call = false;
        self.sent = false;
        if !self.cleaning && Instant::now() >= self.deadline {
            self.check_crashed()?;
            return Err(self.out_of_time("waiting for the browser"));
        }
        self.check_connection()?;
        self.sent = true;
        let id = self.send(session, method, params)?;
        loop {
            if let Some(kind) = self.dialogs.open.filter(|_| self.stop_on_dialog) {
                return Err(failed(format!("the page opened a dialog ({kind})")));
            }
            self.check_crashed()?;
            let Some(text) = self.receive()? else {
                continue;
            };
            let Ok(message) = serde_json::from_str::<Incoming<T>>(&text) else {
                // Skipping the answer itself would mean waiting for it until the deadline.
                let answer = serde_json::from_str::<Incoming<IgnoredAny>>(&text);
                if answer.is_ok_and(|message| message.id == Some(id)) {
                    return Err(failed(format!("{method}: unexpected answer")));
                }
                continue;
            };
            drop(text);
            if message.id == Some(id) {
                self.dialogs.during_call = false;
                if ["Runtime.evaluate", "Page.navigate"].contains(&method) {
                    self.unanswered = false;
                }
                return match message.error {
                    Some(error) => Err(call_failed(method, &error)),
                    None => Ok(message.result),
                };
            }
            if let Some(event) = message.event() {
                self.keep(event);
            }
        }
    }

    /// Start cleanup with at least `grace` to finish, even after the deadline. Each of its
    /// calls is sent, even if earlier ones used up the time. Returns the deadline for
    /// `end_cleanup`.
    fn start_cleanup(&mut self, grace: Duration) -> Instant {
        self.cleaning = true;
        let limit = self.deadline.max(from_now(grace));
        std::mem::replace(&mut self.deadline, limit)
    }

    fn end_cleanup(&mut self, deadline: Instant) {
        self.cleaning = false;
        self.deadline = deadline;
    }

    /// One cleanup call to the browser itself; see `start_cleanup`.
    pub(crate) fn clean_up(
        &mut self,
        grace: Duration,
        method: &str,
        params: Value,
    ) -> Result<Value> {
        let deadline = self.start_cleanup(grace);
        let result = self.call(None, method, params);
        self.end_cleanup(deadline);
        result
    }

    /// Go on after a crash of a page that this connection no longer uses.
    pub(crate) fn forget_crash(&mut self) {
        self.crashed = false;
    }

    fn check_crashed(&self) -> Result<()> {
        if self.crashed {
            return Err(page::because("browser", failed("the page crashed")));
        }
        Ok(())
    }

    /// Wait for a page event and take it; `None` when `limit` passes first.
    fn wait_event(&mut self, method: &str, limit: Instant) -> Result<Option<Value>> {
        let found = self.wait_position(limit, |event| event["method"] == method)?;
        Ok(found.map(|at| self.events.remove(at)))
    }

    /// Wait for an event and return its position; `None` when `limit`, which is not after
    /// the deadline, passes first.
    fn wait_position(
        &mut self,
        limit: Instant,
        wanted: impl Fn(&Value) -> bool,
    ) -> Result<Option<usize>> {
        loop {
            if let Some(at) = self.events.iter().position(&wanted) {
                return Ok(Some(at));
            }
            self.check_crashed()?;
            if Instant::now() >= limit {
                return Ok(None);
            }
            self.pump()?;
        }
    }
}

/// The error for a call that the browser answered with an error.
fn call_failed(method: &str, error: &Value) -> Error {
    failed(format!(
        "{method}: {}",
        error["message"].as_str().unwrap_or("browser error")
    ))
}

fn connection_error(kind: io::ErrorKind, message: String) -> Error {
    let error = failed(message);
    if matches!(kind, io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) {
        return error.with_reason("timeout").in_phase("browser_connect");
    }
    error
}

pub(crate) fn timed_out(timeout: Duration, doing: &str) -> crate::Error {
    failed(format!(
        "timed out after {}s while {doing} (raise --timeout)",
        timeout.as_secs()
    ))
}

/// One page of a connected browser.
pub struct Tab {
    browser: Browser,
    session: String,
    pub deadline: Instant,
    pub timeout: Duration,
}

impl Tab {
    /// Open a new page.
    fn open(mut browser: Browser, timeout: Duration) -> Result<Self> {
        let target = browser.call(None, "Target.createTarget", json!({"url": "about:blank"}))?;
        let target_id = target["targetId"].as_str().unwrap_or_default().to_owned();
        Self::attach(browser, &target_id, timeout, false)
    }

    /// Attach to the page target `target_id` of a connected browser and enable page events.
    /// A crashed page is an error, or with `recover` replaced by `about:blank`.
    pub(crate) fn attach(
        mut browser: Browser,
        target_id: &str,
        timeout: Duration,
        recover: bool,
    ) -> Result<Self> {
        let attached = browser.call(
            None,
            "Target.attachToTarget",
            json!({"targetId": target_id, "flatten": true}),
        )?;
        let session = attached["sessionId"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        browser.dialogs.session.clone_from(&session);
        // The browser process answers this, and reports a crash first. On a crashed page
        // `Page.enable` is never answered, but `Page.navigate` starts a new process.
        let enabled = browser.call(Some(&session), "Inspector.enable", json!({}));
        if browser.crashed {
            if !recover {
                return Err(page::because(
                    "browser",
                    failed("the page crashed: give a URL to load it again"),
                ));
            }
            browser.crashed = false;
            let blank = json!({"url": "about:blank"});
            browser.call(Some(&session), "Page.navigate", blank)?;
            let reloaded = "Inspector.targetReloadedAfterCrash";
            if browser.wait_event(reloaded, browser.deadline)?.is_none() {
                return Err(
                    timed_out(timeout, "recovering the crashed page").in_phase("tab_recovery")
                );
            }
        } else {
            enabled?;
        }
        let mut tab = Self {
            deadline: browser.deadline,
            browser,
            session,
            timeout,
        };
        // From here on, the browser reports dialogs.
        match tab.call("Page.enable", json!({})) {
            Ok(_) => Ok(tab),
            Err(e) => Err(tab.finish_failed(e)),
        }
    }

    pub fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.browser.call(Some(&self.session), method, params)
    }

    /// Whether the last call was sent, at least in part, even if its reply never came.
    pub(crate) fn call_sent(&self) -> bool {
        self.browser.sent
    }

    /// See `Browser::call_as`.
    pub(crate) fn call_as<T: DeserializeOwned + Default>(
        &mut self,
        method: &str,
        params: Value,
    ) -> Result<T> {
        self.browser.call_as(Some(&self.session), method, params)
    }

    /// The `Runtime.evaluate` result object (`type`, `value`, `description`); promises are awaited.
    pub fn eval_raw(&mut self, expression: String) -> Result<Value> {
        self.evaluate(
            json!({"expression": expression, "returnByValue": true, "awaitPromise": true}),
        )
    }

    /// The result object of `Runtime.evaluate`, or the error that the script threw.
    fn evaluate(&mut self, params: Value) -> Result<Value> {
        let result = self.call("Runtime.evaluate", params)?;
        if let Some(exception) = result.get("exceptionDetails") {
            return Err(failed(format!(
                "page script failed: {}",
                exception["exception"]["description"]
                    .as_str()
                    .or(exception["text"].as_str())
                    .unwrap_or("exception")
            )));
        }
        Ok(result["result"].clone())
    }

    pub fn eval(&mut self, expression: String) -> Result<Value> {
        Ok(self.eval_raw(expression)?["value"].clone())
    }

    /// The value of a script, which is not awaited, in the execution context `context`.
    pub(crate) fn eval_in(&mut self, context: &Value, expression: String) -> Result<Value> {
        let params = json!({"expression": expression, "contextId": context, "returnByValue": true});
        Ok(self.evaluate(params)?["value"].clone())
    }

    pub fn emulate(
        &mut self,
        (width, height): (u32, u32),
        theme: Option<Theme>,
        reduced_motion: bool,
    ) -> Result<()> {
        self.call(
            "Emulation.setDeviceMetricsOverride",
            json!({"width": width, "height": height, "deviceScaleFactor": 1, "mobile": false}),
        )?;
        let mut features = Vec::new();
        if let Some(theme) = theme {
            features.push(json!({"name": "prefers-color-scheme", "value": theme.name()}));
        }
        if reduced_motion {
            features.push(json!({"name": "prefers-reduced-motion", "value": "reduce"}));
        }
        self.call("Emulation.setEmulatedMedia", json!({"features": features}))?;
        Ok(())
    }

    /// Navigate and wait for `load`. Events from before the navigation are dropped.
    pub fn load(&mut self, url: &str) -> Result<()> {
        self.browser.loading = true;
        let loaded = self.load_page(url);
        self.browser.loading = false;
        loaded.map_err(|e| e.in_phase("load"))
    }

    fn load_page(&mut self, url: &str) -> Result<()> {
        // With network output on, no error may bring the raw URL back.
        let shown = match &self.browser.network {
            Some(_) => network::redact_url(url),
            None => url.to_owned(),
        };
        let mut navigated = self.navigate(url, &shown)?;
        if navigated.get("loaderId").is_none() && navigated["isDownload"] != true {
            // The current URL with a fragment only scrolls the old page and never fires
            // `load`. Reloading could send a form again, so leave the page and come back.
            let left = self.navigate("about:blank", &shown)?;
            let blank = self.browser.wait_position(self.deadline, |event| {
                event["method"] == "Page.frameNavigated"
                    && event["params"]["frame"]["loaderId"] == left["loaderId"]
            })?;
            let timeout = || timed_out(self.timeout, &format!("loading {shown}"));
            // A `load` from before this event is the old page's.
            let blank = blank.ok_or_else(timeout)?;
            self.browser.events.drain(..=blank);
            self.browser
                .wait_event("Page.loadEventFired", self.deadline)?
                .ok_or_else(timeout)?;
            navigated = self.navigate(url, &shown)?;
            if navigated.get("loaderId").is_none() {
                return Err(failed(format!("cannot load {shown}")));
            }
        }
        if self
            .browser
            .wait_event("Page.loadEventFired", self.deadline)?
            .is_none()
        {
            return Err(self.browser.out_of_time(&format!("loading {shown}")));
        }
        Ok(())
    }

    /// Drop earlier events, messages and requests, then start loading `url` (`shown` in
    /// errors).
    fn navigate(&mut self, url: &str, shown: &str) -> Result<Value> {
        self.navigate_page(url, shown)
            .map_err(|e| e.in_phase("navigation"))
    }

    fn navigate_page(&mut self, url: &str, shown: &str) -> Result<Value> {
        self.browser.events.clear();
        if let Some(console) = &mut self.browser.console {
            console.clear();
        }
        if let Some(log) = &mut self.browser.network {
            *log = network::Log::default();
        }
        self.browser.dialogs.stayed = false;
        let navigated = self.call("Page.navigate", json!({"url": url}))?;
        let error = navigated["errorText"].as_str();
        if error.is_some() || navigated.get("loaderId").is_none() {
            // The reply can come before the event that tells how the dialog was answered.
            self.settle_dialogs()?;
            if self.browser.dialogs.stayed {
                return Err(page::because(
                    "refused",
                    failed(format!(
                        "cannot load {shown}: the open page asked to stay (beforeunload) and \
                         its dialog was dismissed, so it is still open (page --dialog accept leaves it)"
                    )),
                ));
            }
        }
        match error {
            Some(error) => Err(failed(format!("cannot load {shown}: {error}"))),
            None => Ok(navigated),
        }
    }

    /// Record console output from now on. A tab that was already open first repeats its
    /// older messages. A page can log very long text, and a message above the limit ends
    /// the connection.
    pub(crate) fn watch_console(&mut self, console: page::Console) -> Result<()> {
        self.allow_large_messages();
        self.browser.console = Some(console);
        self.call("Runtime.enable", json!({}))?;
        self.call("Log.enable", json!({}))?;
        Ok(())
    }

    pub(crate) fn console(&self) -> Option<&page::Console> {
        self.browser.console.as_ref()
    }

    /// Record requests from now on; the browser keeps no response bodies for it.
    pub(crate) fn watch_network(&mut self) -> Result<()> {
        self.browser.network = Some(network::Log::default());
        self.call(
            "Network.enable",
            json!({"maxTotalBufferSize": 0, "maxResourceBufferSize": 0}),
        )?;
        Ok(())
    }

    pub(crate) fn network(&self) -> Option<&network::Log> {
        self.browser.network.as_ref()
    }

    /// Accept messages of up to 128 MiB: the accessibility tree of a large page is more
    /// than the default 16 MiB frame. This much is a tree of about 100,000 printed nodes,
    /// and reading it takes about 300 MiB of memory.
    pub(crate) fn allow_large_messages(&mut self) {
        self.browser.socket.set_config(|config| {
            config.max_message_size = Some(128 << 20);
            config.max_frame_size = Some(128 << 20);
        });
    }

    /// Take the first event named `method`, waiting for it for at most `wait`.
    pub(crate) fn take_event(&mut self, method: &str, wait: Duration) -> Result<Option<Value>> {
        let limit = from_now(wait).min(self.deadline);
        self.browser.wait_event(method, limit)
    }

    /// Drop the events named `method` that were read so far.
    pub(crate) fn drop_events(&mut self, method: &str) {
        self.browser
            .events
            .retain(|event| event["method"] != method);
    }

    /// Send the release of a button or key. While a dialog is open, the page would ignore
    /// it. Then this is an error, and `send_held` sends it later, at the latest as a part of
    /// `finish_dialogs`. It is sent once in any case.
    pub(crate) fn release(&mut self, method: &'static str, params: Value) -> Result<Value> {
        // A dialog that gets no answer stays open, so waiting would not help.
        if self.dialog().is_some() && self.browser.on_dialog != OnDialog::Leave {
            self.browser.held = Some((method, params));
            return Err(self.browser.out_of_time("closing a dialog"));
        }
        self.call(method, params)
    }

    /// Send the release that still waits, if there is one.
    pub(crate) fn send_held(&mut self) -> Result<()> {
        if let Some((method, params)) = self.browser.held.take() {
            self.call(method, params)?;
        }
        Ok(())
    }

    /// The kind of dialog that is open on the page, if any.
    pub(crate) fn dialog(&self) -> Option<&'static str> {
        self.browser.dialogs.open
    }

    /// Whether the last call got no reply and a dialog opened while it waited.
    pub(crate) fn dialog_during_call(&self) -> bool {
        self.browser.dialogs.during_call
    }

    pub(crate) fn accepts_dialogs(&self) -> bool {
        self.browser.on_dialog == OnDialog::Accept
    }

    /// If dialogs are answered, wait for a short time until the open one is closed.
    pub(crate) fn settle_dialogs(&mut self) -> Result<()> {
        let limit = Instant::now() + DIALOG_GRACE;
        while self.browser.on_dialog != OnDialog::Leave
            && self.browser.dialogs.open.is_some()
            && Instant::now() < limit
        {
            self.browser.check_crashed()?;
            self.browser.check_time()?;
            self.browser.pump()?;
        }
        Ok(())
    }

    /// Read every event that the browser has sent. If dialogs are answered, also wait until
    /// none is open. Closing one can let a script open the next, so this looks again.
    pub(crate) fn catch_up(&mut self) -> Result<()> {
        loop {
            // Events that were sent before its reply are read first. The browser process
            // answers it, even while a dialog blocks the page.
            let read = self.call("Page.getNavigationHistory", json!({}));
            if self.browser.on_dialog == OnDialog::Leave || self.browser.dialogs.open.is_none() {
                return read.map(|_| ());
            }
            // After an error, the dialog can still close. The first error is the one to report.
            let settled = self.settle_dialogs();
            read?;
            settled?;
        }
    }

    /// The last step of a call that answers dialogs, also of a failed one: answer a dialog
    /// that is still open, which would block a session's tab, and return the output section
    /// about dialogs. It has its own time limit, also when the deadline has passed.
    pub(crate) fn finish_dialogs(&mut self) -> Vec<String> {
        if self.browser.on_dialog == OnDialog::Leave {
            return Vec::new();
        }
        let before = self.browser.dialogs.total;
        // Not the rest of the timeout: the browser may have stopped answering.
        let limit = Instant::now() + DIALOG_GRACE;
        let deadline = std::mem::replace(&mut self.browser.deadline, limit);
        let mut finished = self.catch_up();
        if self.browser.held.is_some() {
            // Also if the time is up: nothing that comes later could send it.
            let released = self.with_grace(Duration::ZERO, Tab::send_held);
            // It can be a click that opens another dialog.
            finished = finished.and(released).and_then(|()| self.catch_up());
        }
        self.browser.deadline = deadline;
        let mut lines = self.browser.dialogs.lines();
        let in_time = finished.is_ok() || Instant::now() < limit;
        if !in_time && !self.browser.crashed && !self.browser.broken() {
            let several = self.browser.dialogs.total > before + 1;
            let problem = match (self.browser.dialogs.open, several) {
                (Some(kind), true) => {
                    format!("the page keeps opening dialogs, and the last one ({kind}) blocks it")
                }
                (Some(kind), false) => {
                    format!("the last dialog ({kind}) is still open and blocks the page")
                }
                (None, true) => {
                    "the page keeps opening dialogs, so another one can block it".into()
                }
                (None, false) => return lines,
            };
            lines.push(problem + &self.way_out());
        }
        lines
    }

    /// `; --close-tab NAME ends the tab` or similar, or nothing without a session.
    fn way_out(&self) -> String {
        match &self.browser.way_out {
            Some(way_out) => format!("; {way_out}"),
            None => String::new(),
        }
    }

    /// `finish_dialogs` after a failure. The error gets the section, as an accepted dialog
    /// can have changed something.
    pub(crate) fn finish_failed(&mut self, error: Error) -> Error {
        // Checked first: the browser process answers the call of the last step.
        let silent = self.browser.unanswered
            && self.browser.sent
            && !self.browser.crashed
            && !self.browser.broken()
            && Instant::now() >= self.browser.deadline;
        let mut lines = vec![error.message];
        lines.extend(self.finish_dialogs());
        if silent && lines.len() == 1 {
            lines.push(format!(
                "the page did not answer: the cause can be a dialog from before this call, \
                 which bykit cannot see or close{}",
                self.way_out()
            ));
        }
        Error {
            message: lines.join("\n"),
            ..error
        }
    }

    /// Run `work`; its calls fail as soon as a dialog is open, which is not answered yet.
    pub(crate) fn stop_on_dialog<T>(&mut self, work: impl FnOnce(&mut Self) -> T) -> T {
        self.browser.stop_on_dialog = true;
        let result = work(self);
        self.browser.stop_on_dialog = false;
        result
    }

    /// Run cleanup calls; see `Browser::start_cleanup`.
    pub(crate) fn with_grace<T>(
        &mut self,
        grace: Duration,
        work: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let deadline = self.browser.start_cleanup(grace);
        let result = work(self);
        self.browser.end_cleanup(deadline);
        result
    }

    /// Poll until `selector` matches; `flag` names the option in error messages.
    pub fn wait_for(&mut self, selector: &str, flag: &str) -> Result<()> {
        let quoted = serde_json::to_string(selector)?;
        let mut answered = false;
        loop {
            match self.eval(format!("!!document.querySelector({quoted})")) {
                Ok(Value::Bool(true)) => return Ok(()),
                Ok(_) => answered = true,
                Err(e) if e.reason.is_some() => return Err(e),
                // The script ran, so this is an answer, also after the deadline.
                Err(e) if e.message.starts_with("page script failed: ") => {
                    return Err(invalid_selector(e, flag, &quoted));
                }
                // The deadline can pass inside the call; name the selector.
                Err(_) if Instant::now() >= self.deadline => {
                    let silent = !answered && self.browser.sent && self.dialog().is_none();
                    return Err(self.not_found_in_time(selector, silent));
                }
                Err(e) => return Err(invalid_selector(e, flag, &quoted)),
            }
            if Instant::now() >= self.deadline {
                return Err(self.not_found_in_time(selector, false));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The error of `wait_for` at the deadline. With `silent`, the page never answered.
    fn not_found_in_time(&self, selector: &str, silent: bool) -> Error {
        let doing = format!("waiting for {selector}");
        let error = if silent {
            failed(format!(
                "timed out after {}s while {doing}: the page did not answer (raise --timeout)",
                self.timeout.as_secs()
            ))
        } else {
            self.browser.out_of_time(&doing)
        };
        error.with_reason("timeout").in_phase("selector")
    }

    /// Sleep `ms` (capped by the deadline) while draining events so the socket never backs up.
    pub fn pause(&mut self, ms: u64) -> Result<()> {
        if ms > 0 {
            let limit = from_now(Duration::from_millis(ms)).min(self.deadline);
            self.browser.wait_event("bykit.never", limit)?;
        }
        Ok(())
    }
}

pub fn invalid_selector(error: crate::Error, flag: &str, quoted: &str) -> crate::Error {
    if error.message.contains("not a valid selector") || error.message.contains("SyntaxError") {
        input(format!("invalid {flag} {quoted}"))
    } else {
        error
    }
}

/// Element box in page CSS pixels, or `None` when the selector matches nothing.
fn element_box(tab: &mut Tab, selector: &str) -> Result<Option<[f64; 4]>> {
    let selector = serde_json::to_string(selector)?;
    let value = tab
        .eval(format!(
            "(()=>{{const e=document.querySelector({selector});if(!e)return null;\
             e.scrollIntoView({{block:'nearest',inline:'nearest'}});\
             const r=e.getBoundingClientRect();\
             return [r.x+scrollX,r.y+scrollY,r.width,r.height]}})()"
        ))
        .map_err(|e| invalid_selector(e, "--selector", &selector))?;
    Ok(value.as_array().map(|a| {
        let n = |i: usize| a[i].as_f64().unwrap_or(0.0);
        [n(0), n(1), n(2), n(3)]
    }))
}

/// Longest side of one captured piece. Beyond the graphics texture limit, usually 16,384
/// px, Chromium repeats the start of the page without an error; some limits are lower.
const MAX_PIECE: f64 = 8192.0;

/// Start and length of the pieces that cover `length` from `start`. All but the last are
/// whole pixels long, so their edges meet exactly, and none is tiny.
fn pieces(start: f64, length: f64) -> Vec<(f64, f64)> {
    let count = (length / MAX_PIECE).ceil().max(1.0);
    let step = (length / count).ceil();
    (0..count as usize)
        .map(|n| {
            let offset = n as f64 * step;
            (start + offset, step.min(length - offset))
        })
        .collect()
}

/// A PNG of the viewport or, with `clip` (`[x, y, width, height]`), of that part of the page.
fn screenshot(tab: &mut Tab, clip: Option<[f64; 4]>) -> Result<Vec<u8>> {
    let mut take = |params: Value| -> Result<Vec<u8>> {
        let shot = tab.call("Page.captureScreenshot", params)?;
        data_encoding::BASE64
            .decode(shot["data"].as_str().unwrap_or_default().as_bytes())
            .map_err(|e| failed(format!("browser returned an invalid screenshot: {e}")))
    };
    let Some([x, y, width, height]) = clip else {
        return take(json!({"format": "png"}));
    };
    let most = crate::shot::MAX_PIXELS;
    let too_large = |width: f64, height: f64| {
        page::because(
            "refused",
            failed(format!(
                "a capture of {width}×{height} px is too large (at most {most} pixels): \
                 capture a smaller part with --selector"
            )),
        )
    };
    // Before any part is taken, as each can need a lot of memory.
    let (whole_width, whole_height) = (width.ceil(), height.ceil());
    if whole_width * whole_height > most as f64 {
        return Err(too_large(whole_width, whole_height));
    }
    let mut rows = Vec::new();
    for (y, height) in pieces(y, height) {
        let mut row = Vec::new();
        for (x, width) in pieces(x, width) {
            row.push(take(json!({
                "format": "png",
                "clip": {"x": x, "y": y, "width": width, "height": height, "scale": 1},
                "captureBeyondViewport": true,
            }))?);
        }
        rows.push(row);
    }
    let png = if rows.len() == 1 && rows[0].len() == 1 {
        rows.remove(0).remove(0)
    } else {
        crate::shot::join(rows)?
    };
    // The browser can round the size up further, and `shot` must be able to read its files.
    let (width, height) = png_size(&png);
    if u64::from(width) * u64::from(height) > most {
        return Err(too_large(f64::from(width), f64::from(height)));
    }
    Ok(png)
}

pub(crate) fn png_size(bytes: &[u8]) -> (u32, u32) {
    let at = |i: usize| u32::from_be_bytes(bytes[i..i + 4].try_into().unwrap_or([0; 4]));
    if bytes.len() >= 24 {
        (at(16), at(20))
    } else {
        (0, 0)
    }
}

pub fn run(options: &Options) -> Result<String> {
    one_shot(options.timeout, OnDialog::Dismiss, |tab| {
        capture(tab, options, false)
    })
}

/// Take the screenshots. The output is a line for each file, then the section about
/// dialogs if any opened.
pub fn capture(tab: &mut Tab, options: &Options, session: bool) -> Result<String> {
    let mut written = Vec::new();
    match capture_files(tab, options, session, &mut written) {
        Ok(mut lines) => {
            lines.extend(tab.finish_dialogs());
            Ok(lines.join("\n"))
        }
        Err(mut e) => {
            if !written.is_empty() {
                e.message.push_str("\nwritten before the error: ");
                e.message.push_str(&written.join(", "));
            }
            Err(tab.finish_failed(e))
        }
    }
}

/// The output lines. `written` gets the path of each file once it is in place, so that a
/// later error can name them.
fn capture_files(
    tab: &mut Tab,
    options: &Options,
    session: bool,
    written: &mut Vec<String>,
) -> Result<Vec<String>> {
    let names = output_names(options.out, &options.sizes, &options.themes);
    let grouped = names.len() > 1
        && names
            .iter()
            .all(|(path, _, _)| path.parent() == names[0].0.parent());
    let directory = names
        .first()
        .and_then(|(path, _, _)| path.parent())
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut lines = if grouped {
        vec![format!(
            "{} files in {}",
            names.len(),
            files::display(directory)
        )]
    } else {
        Vec::new()
    };
    if let Some(parent) = options.out.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    for (index, (path, theme, (width, height))) in names.into_iter().enumerate() {
        tab.emulate((width, height), theme, options.reduced_motion)
            .map_err(|e| e.in_phase("tab_setup"))?;
        if let Some(url) = options.url.filter(|_| !session || index == 0) {
            tab.load(url)?;
        }
        if let Some(wait_for) = options.wait_for {
            tab.wait_for(wait_for, "--wait-for")
                .map_err(|e| e.in_phase("selector"))?;
        }
        tab.pause(options.wait_ms).map_err(|e| e.in_phase("wait"))?;
        let mut clip = None;
        let mut boxed = None;
        if let Some(selector) = options.selector {
            let Some([x, y, w, h]) =
                element_box(tab, selector).map_err(|e| e.in_phase("selector"))?
            else {
                return Err(failed(format!(
                    "selector not found: {selector} (page: {})",
                    options.url.unwrap_or("current page")
                )));
            };
            if w < 1.0 || h < 1.0 {
                return Err(failed(format!(
                    "selector {selector} matched an element with no size ({w}×{h})"
                )));
            }
            boxed = Some([x, y, w, h]);
            clip = boxed;
        } else if options.full_page {
            let metrics = tab
                .call("Page.getLayoutMetrics", json!({}))
                .map_err(|e| e.in_phase("capture"))?;
            let size = &metrics["cssContentSize"];
            let (w, h) = (
                size["width"].as_f64().unwrap_or(width as f64).ceil(),
                size["height"].as_f64().unwrap_or(height as f64).ceil(),
            );
            clip = Some([0.0, 0.0, w, h]);
        }
        let bytes = screenshot(tab, clip).map_err(|e| e.in_phase("capture"))?;
        files::atomic_shared(&path, &bytes)?
            .persist(&path)
            .map_err(|e| failed(format!("{}: {}", files::display(&path), e.error)))?;
        written.push(files::display(&path));
        let (w, h) = png_size(&bytes);
        let shown = if grouped {
            Path::new(path.file_name().unwrap_or_default())
        } else {
            &path
        };
        let mut line = format!("{}: {w}×{h} px", files::display(shown));
        if let Some([x, y, bw, bh]) = boxed {
            line.push_str(&format!(
                " · {} at x {}, y {}, {}×{}",
                options.selector.unwrap_or_default(),
                x.round(),
                y.round(),
                bw.round(),
                bh.round()
            ));
        }
        lines.push(line);
    }
    Ok(lines)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::thread::JoinHandle;

    type Socket = WebSocket<TcpStream>;

    /// A connection that can be used for `timeout`, and the browser's end of it, which
    /// waits at most 20 seconds for a message.
    fn connection(timeout: Duration) -> (Browser, Socket) {
        use tungstenite::protocol::Role;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (other, _) = listener.accept().unwrap();
        for (stream, limit) in [(&stream, 50), (&other, 20_000)] {
            let limit = Some(Duration::from_millis(limit));
            stream.set_read_timeout(limit).unwrap();
        }
        let deadline = from_now(timeout);
        let stream = Stream::new(stream, deadline);
        let socket = WebSocket::from_raw_socket(stream, Role::Client, None);
        let mut browser = Browser::new(socket, deadline, timeout);
        browser.dialogs.session = "S".into();
        let other = WebSocket::from_raw_socket(other, Role::Server, None);
        (browser, other)
    }

    /// The next call that arrives; `None` once the connection is closed.
    fn next_call(socket: &mut Socket) -> Option<Value> {
        loop {
            match socket.read() {
                Ok(Message::Text(text)) => return Some(serde_json::from_str(&text).unwrap()),
                Ok(_) => {}
                Err(_) => return None,
            }
        }
    }

    fn reply(socket: &mut Socket, message: &Value) -> tungstenite::Result<()> {
        socket.send(Message::text(message.to_string()))
    }

    /// A connection that can be used for `timeout`, to a browser that answers each call
    /// with the messages from `answers`. Its thread returns all calls that it read, once
    /// the connection is closed.
    fn fake_browser(
        timeout: Duration,
        on_dialog: OnDialog,
        mut answers: impl FnMut(&Value) -> Vec<Value> + Send + 'static,
    ) -> (Browser, JoinHandle<Vec<Value>>) {
        let (mut browser, mut socket) = connection(timeout);
        browser.on_dialog = on_dialog;
        let calls = std::thread::spawn(move || {
            let mut calls = Vec::new();
            while let Some(call) = next_call(&mut socket) {
                for message in answers(&call) {
                    // Fails once the connection is closed.
                    let _ = reply(&mut socket, &message);
                }
                calls.push(call);
            }
            calls
        });
        (browser, calls)
    }

    /// A tab of `fake_browser`.
    pub(crate) fn fake_tab(
        timeout: Duration,
        on_dialog: OnDialog,
        answers: impl FnMut(&Value) -> Vec<Value> + Send + 'static,
    ) -> (Tab, JoinHandle<Vec<Value>>) {
        let (browser, calls) = fake_browser(timeout, on_dialog, answers);
        (tab(browser), calls)
    }

    #[test]
    fn a_navigation_reply_and_a_load_event_have_distinct_timeout_phases() {
        for (replied, phase) in [(false, "navigation"), (true, "load")] {
            let (mut tab, calls) =
                fake_tab(Duration::from_millis(300), OnDialog::Dismiss, move |call| {
                    if replied {
                        vec![json!({"id": call["id"], "result": {"loaderId": "new"}})]
                    } else {
                        Vec::new()
                    }
                });
            let error = tab.load("https://example.invalid/private").unwrap_err();
            assert_eq!(error.phase, Some(phase), "{}", error.message);
            drop(tab);
            assert_eq!(calls.join().unwrap()[0]["method"], "Page.navigate");
        }
    }

    fn tab(browser: Browser) -> Tab {
        Tab {
            deadline: browser.deadline,
            timeout: browser.timeout,
            browser,
            session: "S".into(),
        }
    }

    /// Close the connection of a tab once its browser has read every call, and return them.
    pub(crate) fn all_calls(mut tab: Tab, calls: JoinHandle<Vec<Value>>) -> Vec<Value> {
        let limit = Duration::from_secs(20);
        let last = tab.browser.clean_up(limit, "Test.last", json!({}));
        drop(tab);
        let mut calls = calls.join().unwrap();
        last.unwrap();
        assert_eq!(calls.pop().unwrap()["method"], "Test.last");
        calls
    }

    fn methods(calls: &[Value]) -> Vec<&str> {
        calls
            .iter()
            .map(|call| call["method"].as_str().unwrap())
            .collect()
    }

    /// The reply to `call`.
    pub(crate) fn result(call: &Value, result: Value) -> Value {
        json!({"id": call["id"], "result": result})
    }

    pub(crate) fn opening(kind: &str) -> Value {
        json!({
            "method": "Page.javascriptDialogOpening",
            "params": {"type": kind, "message": "SECRET", "defaultPrompt": "SECRET",
                "url": "http://SECRET/"},
        })
    }

    pub(crate) fn closed(accepted: bool) -> Value {
        json!({
            "method": "Page.javascriptDialogClosed",
            "params": {"result": accepted, "userInput": "SECRET"},
        })
    }

    #[test]
    fn dialogs_are_answered_while_a_call_waits() {
        for (on_dialog, accept, outcome) in [
            (OnDialog::Dismiss, false, "dismissed"),
            (OnDialog::Accept, true, "accepted"),
        ] {
            let (mut browser, mut socket) = connection(Duration::from_secs(20));
            browser.on_dialog = on_dialog;
            let other = std::thread::spawn(move || {
                let call = next_call(&mut socket).unwrap();
                for kind in ["confirm", "prompt"] {
                    reply(&mut socket, &opening(kind)).unwrap();
                    let answer = next_call(&mut socket).unwrap();
                    assert_eq!(answer["method"], "Page.handleJavaScriptDialog");
                    assert_eq!(answer["sessionId"], "S");
                    // A prompt never gets a text.
                    assert_eq!(answer["params"], json!({"accept": accept}));
                    for message in [
                        json!({"method": "Input.dragIntercepted", "params": {}}),
                        closed(accept),
                        json!({"id": answer["id"], "result": {}}),
                    ] {
                        reply(&mut socket, &message).unwrap();
                    }
                }
                let message = json!({"id": call["id"], "result": {"value": 7}});
                reply(&mut socket, &message).unwrap();
                // No more calls: each dialog was answered once.
                next_call(&mut socket)
            });
            let result = browser.call(Some("S"), "Test.call", json!({})).unwrap();
            assert_eq!(result["value"], 7);
            // No other event is lost, and nothing of the dialogs is stored with them.
            assert_eq!(browser.events.len(), 2);
            let is_drag = |event: &Value| event["method"] == "Input.dragIntercepted";
            assert!(browser.events.iter().all(is_drag));
            assert_eq!(
                browser.dialogs.lines(),
                [
                    "--- dialogs: 2 ---".to_owned(),
                    format!("confirm: {outcome}"),
                    format!("prompt: {outcome}"),
                ]
            );
            assert_eq!(browser.dialogs.open, None);
            assert!(!browser.dialogs.during_call);
            drop(browser);
            assert_eq!(other.join().unwrap(), None);
        }
    }

    #[test]
    fn endless_dialogs_end_at_the_deadline_with_bounded_memory() {
        let (mut browser, mut socket) = connection(Duration::from_secs(1));
        browser.on_dialog = OnDialog::Dismiss;
        let other = std::thread::spawn(move || {
            // The call itself never gets a reply. Ends when the connection is closed.
            while next_call(&mut socket).is_some()
                && reply(&mut socket, &closed(false)).is_ok()
                && reply(&mut socket, &opening("alert")).is_ok()
            {}
        });
        let started = Instant::now();
        let error = browser.call(Some("S"), "Test.call", json!({})).unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(10));
        assert!(error.message.starts_with("timed out after 1s"));
        assert!(browser.dialogs.during_call);
        assert!(browser.dialogs.total > 0);
        assert!(browser.dialogs.first.len() <= MAX_DIALOGS);
        assert!(browser.events.is_empty());
        drop(browser);
        other.join().unwrap();
    }

    #[test]
    fn a_dialog_that_cannot_be_answered_is_named() {
        let (mut browser, mut socket) = connection(Duration::from_secs(3));
        browser.on_dialog = OnDialog::Dismiss;
        let other = std::thread::spawn(move || {
            next_call(&mut socket).unwrap();
            reply(&mut socket, &opening("alert")).unwrap();
            let answer = next_call(&mut socket).unwrap();
            let refused = json!({"id": answer["id"], "error": {"message": "no"}});
            reply(&mut socket, &refused).unwrap();
            // It is tried once.
            next_call(&mut socket)
        });
        let error = browser.call(Some("S"), "Test.call", json!({})).unwrap_err();
        assert_eq!(
            error.message,
            "timed out after 3s while waiting for the browser: a dialog (alert) blocks the page"
        );
        assert_eq!(
            browser.dialogs.lines(),
            ["--- dialogs: 1 ---", "alert: not answered"]
        );
        drop(browser);
        assert_eq!(other.join().unwrap(), None);
    }

    #[test]
    fn only_cleanup_calls_are_sent_after_the_deadline() {
        let timeout = Duration::from_secs(20);
        let (mut tab, calls) = fake_tab(timeout, OnDialog::Dismiss, |call| {
            if call["method"] == "Test.unanswered" {
                return Vec::new();
            }
            vec![result(call, json!({}))]
        });
        tab.call("Test.first", json!({})).unwrap();
        assert!(tab.call_sent());

        tab.browser.deadline = Instant::now();
        // A pause can reach the deadline, which is not an error.
        tab.browser.pump().unwrap();
        let error = tab.call("Test.late", json!({})).unwrap_err();
        assert_eq!(
            error.message,
            timed_out(timeout, "waiting for the browser").message
        );
        assert!(!tab.call_sent());
        tab.browser.crashed = true;
        let error = tab.call("Test.late", json!({})).unwrap_err();
        assert_eq!(error.message, "the page crashed");
        assert!(!tab.call_sent());
        tab.browser.forget_crash();

        // The first one uses up the time, and the second one is sent anyway.
        tab.with_grace(Duration::from_millis(100), |tab| {
            for _ in 0..2 {
                assert!(tab.call("Test.unanswered", json!({})).is_err());
                assert!(tab.call_sent());
            }
        });
        assert!(tab.call("Test.late", json!({})).is_err());
        assert!(!tab.call_sent());
        assert_eq!(
            methods(&all_calls(tab, calls)),
            ["Test.first", "Test.unanswered", "Test.unanswered"]
        );
    }

    #[test]
    fn the_last_step_finds_and_answers_dialogs_after_the_deadline() {
        for late in [false, true] {
            let mut dialogs = vec![opening("prompt"), opening("confirm")];
            let timeout = Duration::from_secs(20);
            let (mut tab, calls) = fake_tab(timeout, OnDialog::Dismiss, move |call| {
                let mut messages = Vec::new();
                if call["method"] == "Page.handleJavaScriptDialog" {
                    messages.push(closed(false));
                }
                // Each one arrives before a reply, and the second one only after the
                // first one was closed.
                let first = dialogs.len() == 2 && call["method"] == "Page.getNavigationHistory";
                let second = dialogs.len() == 1 && !messages.is_empty();
                if first || second {
                    messages.extend(dialogs.pop());
                }
                messages.push(result(call, json!({})));
                messages
            });
            if late {
                tab.browser.deadline = Instant::now();
            }
            let deadline = tab.browser.deadline;
            let error = tab.finish_failed(page::because("timeout", input("too late")));
            assert_eq!(
                error.message,
                "too late\n--- dialogs: 2 ---\nconfirm: dismissed\nprompt: dismissed"
            );
            assert_eq!((error.code, error.reason), (2, Some("timeout")));
            assert_eq!(tab.browser.deadline, deadline);
            let (read, answer) = ("Page.getNavigationHistory", "Page.handleJavaScriptDialog");
            assert_eq!(
                methods(&all_calls(tab, calls)),
                [read, answer, read, answer, read]
            );
        }
    }

    #[test]
    fn the_last_step_does_not_wait_without_a_dialog() {
        // A busy machine can be slow, so one quick try is enough.
        let quick = (0..5).any(|_| {
            let timeout = Duration::from_secs(20);
            let (mut tab, calls) = fake_tab(timeout, OnDialog::Dismiss, |call| {
                vec![result(call, json!({}))]
            });
            let started = Instant::now();
            let lines = tab.finish_dialogs();
            let quick = started.elapsed() < DIALOG_GRACE / 2;
            assert!(lines.is_empty(), "{lines:?}");
            let calls = all_calls(tab, calls);
            assert_eq!(methods(&calls), ["Page.getNavigationHistory"]);
            quick
        });
        assert!(quick);
    }

    /// Without an answer, the last step must not use up the rest of the timeout.
    #[test]
    fn the_last_step_is_short_if_the_browser_is_gone() {
        let timeout = Duration::from_secs(60);
        let crash = || json!({"method": "Inspector.targetCrashed", "params": {}});
        let (silent, silent_calls) = fake_tab(timeout, OnDialog::Accept, |_| Vec::new());
        let (crashed, crashed_calls) = fake_tab(timeout, OnDialog::Accept, move |_| vec![crash()]);
        let (gone, socket) = connection(timeout);
        drop(socket);
        let mut gone = tab(gone);
        gone.browser.on_dialog = OnDialog::Accept;
        for mut tab in [silent, crashed, gone] {
            let deadline = tab.browser.deadline;
            let started = Instant::now();
            let error = page::because("browser", failed("the page crashed"));
            let error = tab.finish_failed(error);
            assert!(started.elapsed() < timeout / 3);
            assert_eq!(error.message, "the page crashed");
            assert_eq!((error.code, error.reason), (1, Some("browser")));
            assert_eq!(tab.browser.deadline, deadline);
        }
        silent_calls.join().unwrap();
        crashed_calls.join().unwrap();
    }

    #[test]
    fn a_dialog_while_attaching_is_answered_only_if_dialogs_are() {
        for (on_dialog, message) in [
            (
                OnDialog::Dismiss,
                "Page.enable: no\n--- dialogs: 1 ---\nalert: dismissed",
            ),
            (OnDialog::Leave, "Page.enable: no"),
        ] {
            let timeout = Duration::from_secs(20);
            let (browser, calls) = fake_browser(timeout, on_dialog, |call| {
                match call["method"].as_str().unwrap() {
                    "Target.attachToTarget" => vec![result(call, json!({"sessionId": "S"}))],
                    "Page.enable" => {
                        let refused = json!({"id": call["id"], "error": {"message": "no"}});
                        vec![opening("alert"), refused]
                    }
                    "Page.handleJavaScriptDialog" => {
                        vec![closed(false), result(call, json!({}))]
                    }
                    _ => vec![result(call, json!({}))],
                }
            });
            let error = Tab::attach(browser, "T", timeout, false).err().unwrap();
            assert_eq!(error.message, message);
            let calls = calls.join().unwrap();
            let last_step = methods(&calls).contains(&"Page.getNavigationHistory");
            assert_eq!(last_step, on_dialog == OnDialog::Dismiss);
        }
    }

    #[test]
    fn dialogs_are_listed_up_to_a_limit() {
        let mut dialogs = Dialogs::default();
        // Without an open dialog this changes nothing.
        dialogs.closed(false);
        assert!(dialogs.lines().is_empty());
        dialogs.opened(Some("beforeunload"));
        assert_eq!(
            dialogs.lines(),
            ["--- dialogs: 1 ---", "beforeunload: not answered"]
        );
        dialogs.closed(true);
        assert!(!dialogs.stayed);
        dialogs.opened(Some("SECRET"));
        dialogs.closed(false);
        dialogs.opened(Some("beforeunload"));
        dialogs.closed(false);
        assert!(dialogs.stayed);
        assert_eq!(
            dialogs.lines(),
            [
                "--- dialogs: 3 ---",
                "beforeunload: accepted",
                "unknown: dismissed",
                "beforeunload: dismissed, so the page stayed open",
            ]
        );
        for _ in 3..MAX_DIALOGS + 4 {
            dialogs.opened(Some("alert"));
            dialogs.closed(false);
        }
        let lines = dialogs.lines();
        assert_eq!(lines.len(), 1 + MAX_DIALOGS + 1);
        assert_eq!(lines[0], format!("--- dialogs: {} ---", MAX_DIALOGS + 4));
        assert_eq!(lines[MAX_DIALOGS + 1], "(+4 more)");
        // A cancelled navigation is reported even if its dialog is not listed.
        dialogs.opened(Some("beforeunload"));
        dialogs.closed(false);
        assert_eq!(
            dialogs.lines()[MAX_DIALOGS + 1],
            "(+5 more, with a beforeunload that was dismissed, so the page stayed open)"
        );
    }

    #[test]
    fn only_an_open_dialog_is_named_when_time_runs_out() {
        let timeout = Duration::from_secs(3);
        let (mut browser, _other) = connection(timeout);
        browser.deadline = Instant::now();
        let plain = timed_out(timeout, "waiting for the browser").message;
        assert_eq!(browser.receive().unwrap_err().message, plain);
        for kind in ["alert", "beforeunload"] {
            browser.keep(opening(kind));
            let error = browser.receive().unwrap_err();
            assert_eq!(
                error.message,
                format!("timed out after 3s while waiting for the browser: a dialog ({kind}) blocks the page")
            );
            let reason = crate::stats::reason("page", &error.message);
            assert_eq!((error.code, reason), (1, Some("timeout")));
            browser.keep(closed(false));
            assert_eq!(browser.receive().unwrap_err().message, plain);
        }
    }

    #[test]
    fn a_page_that_never_stops_opening_dialogs_is_reported() {
        // A busy machine can be slow, so one try with several dialogs is enough.
        let reported = (0..5).any(|_| {
            let timeout = Duration::from_secs(20);
            let (mut tab, calls) = fake_tab(timeout, OnDialog::Dismiss, |call| {
                if call["method"] == "Page.handleJavaScriptDialog" {
                    vec![closed(false), opening("alert")]
                } else {
                    vec![opening("alert"), result(call, json!({}))]
                }
            });
            tab.browser.way_out = Some("--close-tab a ends the tab".into());
            let started = Instant::now();
            let lines = tab.finish_dialogs();
            assert!(started.elapsed() < Duration::from_secs(15));
            let last = lines.last().unwrap().clone();
            drop(tab);
            calls.join().unwrap();
            last.starts_with("the page keeps opening dialogs, ")
                && last.ends_with("; --close-tab a ends the tab")
        });
        assert!(reported);
    }

    #[test]
    fn a_dialog_that_stays_open_is_reported() {
        let timeout = Duration::from_secs(20);
        let (mut tab, calls) = fake_tab(timeout, OnDialog::Dismiss, |call| {
            if call["method"] == "Page.handleJavaScriptDialog" {
                return vec![json!({"id": call["id"], "error": {"message": "no"}})];
            }
            vec![opening("alert"), result(call, json!({}))]
        });
        assert_eq!(
            tab.finish_dialogs()[2..],
            ["the last dialog (alert) is still open and blocks the page"]
        );
        drop(tab);
        calls.join().unwrap();
    }

    #[test]
    fn an_older_tab_that_never_answers_may_have_an_open_dialog() {
        for answers in [false, true] {
            let mut evaluated = false;
            let (mut tab, calls) =
                fake_tab(Duration::from_secs(3), OnDialog::Dismiss, move |call| {
                    if call["method"] == "Runtime.evaluate" {
                        if evaluated || !answers {
                            return Vec::new();
                        }
                        evaluated = true;
                    }
                    vec![result(call, json!({}))]
                });
            tab.browser.unanswered = true;
            tab.browser.way_out = Some("--close ends the session".into());
            if answers {
                tab.eval("1".into()).unwrap();
            }
            let error = tab.eval("1".into()).unwrap_err();
            let error = tab.finish_failed(error);
            let mut lines = error.message.lines();
            let first = lines.next().unwrap();
            assert!(first.starts_with("timed out after 3s"), "{first}");
            let more = lines.next();
            if answers {
                assert_eq!(more, None);
            } else {
                let line = "the page did not answer: the cause can be a dialog from before this \
                            call, which bykit cannot see or close; --close ends the session";
                assert_eq!(more, Some(line));
            }
            assert_eq!(lines.next(), None);
            drop(tab);
            calls.join().unwrap();
        }
    }

    /// The buffers of a socket take some messages, even if the browser never reads.
    #[test]
    fn sending_is_limited_and_breaks_the_connection() {
        let (done, results) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut browser, _other) = connection(Duration::from_secs(1));
            let text = "x".repeat(8 << 20);
            let error = (0..16).find_map(|_| {
                let params = json!({ "text": text });
                browser.send(None, "Test.large", params).err()
            });
            let again = browser.clean_up(Duration::from_secs(5), "Test.last", json!({}));
            let read = browser.read();
            let messages = [error, again.err(), read.err()].map(|e| e.map(|e| e.message));
            let _ = done.send((messages, browser.sent));
        });
        let (messages, sent) = results.recv_timeout(Duration::from_secs(90)).unwrap();
        let lost = "browser connection lost: an earlier message was not sent completely";
        assert_eq!(
            messages.each_ref().map(Option::as_deref),
            [
                Some("timed out after 1s while sending to the browser (raise --timeout)"),
                Some(lost),
                Some(lost),
            ]
        );
        assert!(!sent);
    }

    /// The message is more than the 16 MiB that a websocket frame may hold by default.
    #[test]
    fn a_very_long_console_message_keeps_the_connection() {
        let timeout = Duration::from_secs(90);
        let (mut tab, calls) = fake_tab(timeout, OnDialog::Leave, |call| {
            let mut messages = Vec::new();
            if call["method"] == "Runtime.enable" {
                let args = json!([{"type": "string", "value": "x".repeat(17 << 20)}]);
                let params = json!({"type": "log", "args": args});
                messages.push(json!({"method": "Runtime.consoleAPICalled", "params": params}));
            }
            messages.push(result(call, json!({})));
            messages
        });
        let console = page::Console::new(None, false);
        tab.watch_console(console).unwrap();
        let lines = tab.console().unwrap().lines();
        assert_eq!(lines[0], "--- console: 1 ---");
        let line = &lines[1];
        assert!(line.starts_with("log: xxx") && line.ends_with("x…"));
        let calls = all_calls(tab, calls);
        assert_eq!(methods(&calls), ["Runtime.enable", "Log.enable"]);
    }

    #[test]
    fn very_long_times_do_not_overflow() {
        let now = Instant::now();
        assert!(from_now(Duration::MAX) > now + Duration::from_secs(1 << 20));
        assert!(from_now(Duration::ZERO) < now + Duration::from_secs(1 << 20));
        let (mut tab, calls) = fake_tab(Duration::MAX, OnDialog::Leave, |call| {
            vec![result(call, json!({}))]
        });
        tab.with_grace(Duration::MAX, |tab| tab.call("Test.call", json!({})))
            .unwrap();
        let wait = Duration::from_millis(100);
        assert!(tab.take_event("Test.event", wait).unwrap().is_none());
        // Both end at the deadline.
        tab.deadline = Instant::now();
        assert!(tab
            .take_event("Test.event", Duration::MAX)
            .unwrap()
            .is_none());
        tab.pause(u64::MAX).unwrap();
        assert_eq!(methods(&all_calls(tab, calls)), ["Test.call"]);
    }

    #[test]
    fn only_needed_events_are_kept() {
        let (mut browser, _other) = connection(Duration::from_secs(20));
        let event = |method: &str| json!({"method": method, "params": {"large": "x"}});
        let navigated = |loader: usize| {
            let frame = json!({"id": "F", "loaderId": loader, "url": "http://h/"});
            json!({"method": "Page.frameNavigated", "params": {"frame": frame}})
        };
        let console = json!({"method": "Runtime.consoleAPICalled", "params": {"type": "log",
            "args": [{"type": "string", "value": "hi"}]}});
        let unneeded = [
            console.clone(),
            event("Page.frameStartedLoading"),
            event("Runtime.executionContextCreated"),
            event("Network.requestWillBeSent"),
            event("Other.event"),
        ];
        for event in unneeded.clone().into_iter().chain([
            // Only for `load`.
            event("Page.loadEventFired"),
            navigated(1),
        ]) {
            browser.keep(event);
        }
        assert!(browser.events.is_empty());

        browser.loading = true;
        browser.console = Some(page::Console::new(None, false));
        let mut iframe = navigated(1);
        iframe["params"]["frame"]["parentId"] = json!("F");
        let load = || json!({"method": "Page.loadEventFired"});
        let small = |loader: usize| {
            let params = json!({"frame": {"loaderId": loader}});
            json!({"method": "Page.frameNavigated", "params": params})
        };
        for event in unneeded.into_iter().chain([
            event("Page.loadEventFired"),
            event("Page.loadEventFired"),
            navigated(1),
            iframe,
            event("Page.loadEventFired"),
            event("Input.dragIntercepted"),
        ]) {
            browser.keep(event);
        }
        let drag = event("Input.dragIntercepted");
        assert_eq!(browser.events, [load(), small(1), load(), drag.clone()]);
        let lines = browser.console.as_ref().unwrap().lines();
        assert_eq!(lines, ["--- console: 1 ---", "log: hi"]);

        // Only old navigations are dropped.
        for loader in 2..MAX_NAVIGATIONS + 3 {
            browser.keep(navigated(loader));
        }
        assert_eq!(browser.events.len(), MAX_NAVIGATIONS + 3);
        assert_eq!(browser.events[..3], [load(), load(), drag]);
        assert_eq!(browser.events[3], small(3));
        assert_eq!(browser.events.last(), Some(&small(MAX_NAVIGATIONS + 2)));

        // A crash is always noticed, and so is the end of its recovery.
        browser.loading = false;
        browser.keep(event("Inspector.targetCrashed"));
        assert!(browser.crashed);
        let reloaded = "Inspector.targetReloadedAfterCrash";
        browser.keep(event(reloaded));
        assert!(!browser.crashed);
        assert_eq!(browser.events.last().unwrap()["method"], reloaded);
    }

    #[test]
    fn waiting_for_an_element_names_it_when_time_runs_out() {
        let found = |call: &Value, found: bool| {
            let found = json!({"type": "boolean", "value": found});
            result(call, json!({ "result": found }))
        };
        for (answer, message) in [
            ("missing", " (raise --timeout)"),
            ("missing, then nothing", " (raise --timeout)"),
            ("nothing", ": the page did not answer (raise --timeout)"),
            ("dialog", ": a dialog (alert) blocks the page"),
        ] {
            let mut first = true;
            let (mut tab, calls) = fake_tab(Duration::from_secs(1), OnDialog::Leave, move |call| {
                let first = std::mem::take(&mut first);
                match answer {
                    "missing" => vec![found(call, false)],
                    "missing, then nothing" if first => vec![found(call, false)],
                    "dialog" if first => vec![opening("alert")],
                    _ => Vec::new(),
                }
            });
            // A selector can hold any word that the statistics look for.
            let error = tab.wait_for("#refused", "--wait-for").unwrap_err();
            assert_eq!(
                error.message,
                format!("timed out after 1s while waiting for #refused{message}")
            );
            assert_eq!((error.code, error.reason), (1, Some("timeout")));
            drop(tab);
            calls.join().unwrap();
        }
    }

    #[test]
    fn a_screenshot_reports_dialogs_after_its_files() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("a.png");
        // Only the size in the header is read.
        let mut png = vec![0u8; 24];
        (png[18], png[19], png[23]) = (1, 2, 3);
        let data = data_encoding::BASE64.encode(&png);
        for fails in [false, true] {
            let data = data.clone();
            let timeout = Duration::from_secs(20);
            let (mut tab, calls) = fake_tab(timeout, OnDialog::Dismiss, move |call| {
                match call["method"].as_str().unwrap() {
                    "Page.captureScreenshot" if fails => {
                        vec![json!({"id": call["id"], "error": {"message": "no"}})]
                    }
                    "Page.captureScreenshot" => vec![result(call, json!({ "data": data }))],
                    "Page.handleJavaScriptDialog" => vec![closed(false)],
                    "Emulation.setEmulatedMedia" => {
                        vec![opening("confirm"), result(call, json!({}))]
                    }
                    _ => vec![result(call, json!({}))],
                }
            });
            let options = Options {
                url: None,
                out: &out,
                sizes: vec![(800, 600)],
                themes: Vec::new(),
                selector: None,
                wait_ms: 0,
                wait_for: None,
                full_page: false,
                reduced_motion: false,
                timeout,
            };
            let dialogs = "--- dialogs: 1 ---\nconfirm: dismissed";
            let (text, first) = match capture(&mut tab, &options, false) {
                Ok(text) => (text, format!("{}: 258×3 px", files::display(&out))),
                Err(e) => (e.message, "Page.captureScreenshot: no".into()),
            };
            assert_eq!(text, format!("{first}\n{dialogs}"));
            assert_eq!(first.ends_with(": no"), fails);
            drop(tab);
            calls.join().unwrap();
        }
    }

    #[test]
    fn a_capture_that_is_too_large_is_refused_first() {
        let (mut tab, calls) = fake_tab(Duration::from_secs(20), OnDialog::Leave, |_| Vec::new());
        let error = screenshot(&mut tab, Some([0.0, 0.0, 1280.0, 300_000.5])).unwrap_err();
        assert_eq!(
            error.message,
            "a capture of 1280×300001 px is too large (at most 268435456 pixels): \
             capture a smaller part with --selector"
        );
        assert_eq!((error.code, error.reason), (1, Some("refused")));
        drop(tab);
        assert!(calls.join().unwrap().is_empty());
    }

    #[test]
    fn rounding_cannot_make_a_capture_too_large() {
        let refused = |error: Error| {
            assert_eq!(
                error.message,
                "a capture of 16385×16384 px is too large (at most 268435456 pixels): \
                 capture a smaller part with --selector"
            );
            assert_eq!((error.code, error.reason), (1, Some("refused")));
        };
        let timeout = Duration::from_secs(20);
        // The size itself is just below the limit.
        let (mut tab, calls) = fake_tab(timeout, OnDialog::Leave, |_| Vec::new());
        refused(screenshot(&mut tab, Some([0.0, 0.0, 16384.001, 16383.999])).unwrap_err());
        drop(tab);
        assert!(calls.join().unwrap().is_empty());
        // A browser that returns a larger image. Only the size in the header is read.
        let mut png = vec![0u8; 24];
        (png[18], png[19], png[22]) = (0x40, 1, 0x40);
        let data = data_encoding::BASE64.encode(&png);
        let (mut tab, calls) = fake_tab(timeout, OnDialog::Leave, move |call| {
            vec![result(call, json!({ "data": data }))]
        });
        refused(screenshot(&mut tab, Some([0.0, 0.0, 10.0, 10.0])).unwrap_err());
        drop(tab);
        assert_eq!(calls.join().unwrap().len(), 1);
    }

    #[test]
    fn leftovers_keep_the_error_and_add_a_line() {
        let error = || Error {
            reason: Some("timeout"),
            ..input("bad")
        };
        for (stopped, message) in [
            (true, "bad"),
            (
                false,
                "bad\nwarning: browser processes may still be running",
            ),
        ] {
            let error = report_leftovers::<()>(Err(error()), stopped).unwrap_err();
            assert_eq!(error.message, message);
            assert_eq!((error.code, error.reason), (2, Some("timeout")));
        }
    }

    #[test]
    fn pieces_cover_a_length_without_gaps() {
        assert_eq!(pieces(3.5, 8192.0), [(3.5, 8192.0)]);
        assert_eq!(pieces(0.0, 0.4), [(0.0, 0.4)]);
        assert_eq!(pieces(0.5, 8192.5), [(0.5, 4097.0), (4097.5, 4095.5)]);
        for length in [8193.0, 16384.0, 16384.5, 25000.0, 100_000.25] {
            let all = pieces(10.25, length);
            let mut at = 10.25;
            for &(start, length) in &all {
                assert_eq!(start, at);
                assert!((4000.0..=MAX_PIECE).contains(&length), "{all:?}");
                at += length;
            }
            assert_eq!(at, 10.25 + length);
        }
    }

    #[test]
    fn urls_are_recognised_by_scheme() {
        assert!(is_url("http://127.0.0.1:1/a"));
        assert!(is_url("HTTPS://example.com"));
        assert!(is_url("file:///tmp/a.html"));
        assert!(!is_url("shot.png"));
        assert!(!is_url("http://"));
    }

    #[test]
    fn sizes_parse_and_validate() {
        assert_eq!(
            parse_sizes("1280x900, 800").unwrap(),
            vec![(1280, 900), (800, 900)]
        );
        assert_eq!(parse_sizes("800x600,800x600").unwrap(), vec![(800, 600)]);
        for bad in ["", "axb", "0x10", "1280x", "99999x10", "1x2x3"] {
            assert!(parse_sizes(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn themes_parse_and_validate() {
        assert_eq!(
            parse_themes("Light,dark,light").unwrap(),
            vec![Theme::Light, Theme::Dark]
        );
        assert!(parse_themes("sepia").unwrap_err().message.contains("sepia"));
        assert!(parse_themes("").is_err());
    }

    #[test]
    fn output_names_follow_theme_then_size() {
        let out = Path::new("shots/a.png");
        let one = output_names(out, &[(1280, 900)], &[]);
        assert_eq!(one[0].0, Path::new("shots/a.png"));
        let many = output_names(
            out,
            &[(1280, 900), (800, 900)],
            &[Theme::Light, Theme::Dark],
        );
        let names: Vec<_> = many
            .iter()
            .map(|n| n.0.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            [
                "a-light-1280.png",
                "a-light-800.png",
                "a-dark-1280.png",
                "a-dark-800.png"
            ]
        );
        let themes_only = output_names(out, &[(1280, 900)], &[Theme::Dark, Theme::Light]);
        assert_eq!(themes_only[0].0, Path::new("shots/a-dark.png"));
        let same_width = output_names(out, &[(800, 600), (800, 900)], &[Theme::Dark]);
        assert_eq!(same_width[1].0, Path::new("shots/a-800x900.png"));
        assert_eq!(same_width[0].0, Path::new("shots/a-800x600.png"));
    }

    #[test]
    fn discovery_prefers_listed_paths_and_reports_none() {
        let path_var = std::env::join_paths(["/nowhere/bin"]).ok();
        let env = |_: &str| None;
        assert_eq!(discover(&path_var, &env, |_| false), None);
        let found = discover(&path_var, &env, |p| {
            p.file_name().is_some_and(|n| {
                n.to_string_lossy().starts_with("chrom") || n.to_string_lossy() == "chrome.exe"
            })
        });
        assert!(found.is_some());
    }
}
