//! Screenshot a URL with an installed Chromium-family browser over the DevTools protocol.
//!
//! Transport is a websocket on `--remote-debugging-port=0` (the browser writes the chosen port
//! to `DevToolsActivePort` in the profile), not `--remote-debugging-pipe`: the pipe needs
//! inherited fds 3 and 4, which `std::process::Command` cannot hand over on Windows. The port
//! listens on 127.0.0.1 only and lives as long as the throwaway profile.
use crate::{failed, files, input, Result};
use serde_json::{json, Value};
use std::{
    fs,
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use tungstenite::{Message, WebSocket};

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

pub(crate) struct Browser {
    /// Set when this connection owns the browser: it is killed with its tree on drop.
    /// `None` for a session browser, which outlives the connection.
    child: Option<Child>,
    // Dropped after `child` is killed so the profile is not in use.
    _profile: Option<tempfile::TempDir>,
    socket: WebSocket<TcpStream>,
    next_id: u64,
    events: Vec<Value>,
    pub(crate) deadline: Instant,
    timeout: Duration,
}

impl Drop for Browser {
    fn drop(&mut self) {
        let Some(child) = self.child.as_mut() else {
            return;
        };
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = Command::new("taskkill")
                .args(["/PID", &child.id().to_string(), "/T", "/F"])
                .creation_flags(0x08000000)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        #[cfg(unix)]
        unsafe {
            // The browser leads its own process group, so helpers die with it.
            libc::kill(-(child.id() as i32), libc::SIGKILL);
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}

impl Browser {
    fn launch(program: &Path, deadline: Instant, timeout: Duration) -> Result<Self> {
        let profile = tempfile::tempdir()?;
        let mut command = Command::new(program);
        command
            .args(browser_args(profile.path()))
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
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let mut child = command
            .spawn()
            .map_err(|e| failed(format!("cannot start {}: {e}", program.display())))?;
        let endpoint = loop {
            if let Some(endpoint) = read_endpoint(profile.path()) {
                break endpoint;
            }
            if let Ok(Some(status)) = child.try_wait() {
                return Err(failed(format!(
                    "browser exited before it was ready ({status}); is another instance holding the profile?"
                )));
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Err(timed_out(timeout, "starting the browser"));
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        let mut browser = match Self::connect(&endpoint, deadline, timeout) {
            Ok(browser) => browser,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
        };
        browser.child = Some(child);
        browser._profile = Some(profile);
        Ok(browser)
    }

    /// Connect to a running browser's DevTools websocket (`127.0.0.1:PORT/PATH`) without
    /// owning it: dropping the connection leaves the browser running.
    pub(crate) fn connect(endpoint: &str, deadline: Instant, timeout: Duration) -> Result<Self> {
        let (host, path) = endpoint.split_once('/').unwrap_or((endpoint, ""));
        let address: std::net::SocketAddr = host
            .parse()
            .map_err(|_| failed(format!("bad DevTools address {host}")))?;
        let left = deadline
            .saturating_duration_since(Instant::now())
            .max(Duration::from_millis(1));
        let stream = TcpStream::connect_timeout(&address, left.min(Duration::from_secs(2)))?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(left.min(Duration::from_secs(10))))?;
        let (socket, _) = tungstenite::client(format!("ws://{host}/{path}"), stream)
            .map_err(|e| failed(format!("browser DevTools handshake failed: {e}")))?;
        socket
            .get_ref()
            .set_read_timeout(Some(Duration::from_millis(50)))?;
        Ok(Self {
            child: None,
            _profile: None,
            socket,
            next_id: 0,
            events: Vec::new(),
            deadline,
            timeout,
        })
    }

    /// Read one message if any arrives within the socket's short read timeout.
    fn pump(&mut self) -> Result<Option<Value>> {
        if Instant::now() >= self.deadline {
            return Err(timed_out(self.timeout, "waiting for the browser"));
        }
        match self.socket.read() {
            Ok(Message::Text(text)) => Ok(serde_json::from_str(text.as_str()).ok()),
            Ok(Message::Close(_)) => Err(failed("browser closed the connection")),
            Ok(_) => Ok(None),
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                Ok(None)
            }
            Err(e) => Err(failed(format!("browser connection lost: {e}"))),
        }
    }

    pub(crate) fn call(
        &mut self,
        session: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<Value> {
        self.next_id += 1;
        let id = self.next_id;
        let mut request = json!({"id": id, "method": method, "params": params});
        if let Some(session) = session {
            request["sessionId"] = json!(session);
        }
        self.socket
            .send(Message::text(request.to_string()))
            .map_err(|e| failed(format!("browser connection lost: {e}")))?;
        loop {
            let Some(message) = self.pump()? else {
                continue;
            };
            if message["id"] == id {
                if let Some(error) = message.get("error") {
                    return Err(failed(format!(
                        "{method}: {}",
                        error["message"].as_str().unwrap_or("browser error")
                    )));
                }
                return Ok(message["result"].clone());
            }
            if message.get("method").is_some() {
                self.events.push(message);
            }
        }
    }

    /// Wait for a page event; `false` when `limit` passes first.
    fn wait_event(&mut self, method: &str, limit: Instant) -> Result<bool> {
        loop {
            if let Some(at) = self.events.iter().position(|e| e["method"] == method) {
                self.events.remove(at);
                return Ok(true);
            }
            if Instant::now() >= limit {
                return Ok(false);
            }
            if let Some(message) = self.pump()? {
                if message.get("method").is_some() {
                    self.events.push(message);
                }
            }
        }
    }
}

pub(crate) fn timed_out(timeout: Duration, doing: &str) -> crate::Error {
    failed(format!(
        "timed out after {}s while {doing} (raise --timeout)",
        timeout.as_secs()
    ))
}

/// One page in a fresh headless browser; the browser dies with it.
pub struct Tab {
    browser: Browser,
    session: String,
    pub deadline: Instant,
    pub timeout: Duration,
}

impl Tab {
    pub fn open(timeout: Duration) -> Result<Self> {
        let program = find_browser()?;
        let deadline = Instant::now() + timeout;
        let mut browser = Browser::launch(&program, deadline, timeout)?;
        let target = browser.call(None, "Target.createTarget", json!({"url": "about:blank"}))?;
        let target_id = target["targetId"].as_str().unwrap_or_default().to_owned();
        Self::attach(browser, &target_id, timeout)
    }

    /// Attach to the page target `target_id` of a connected browser and enable page events.
    pub(crate) fn attach(mut browser: Browser, target_id: &str, timeout: Duration) -> Result<Self> {
        let attached = browser.call(
            None,
            "Target.attachToTarget",
            json!({"targetId": target_id, "flatten": true}),
        )?;
        let session = attached["sessionId"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        browser.call(Some(&session), "Page.enable", json!({}))?;
        Ok(Self {
            deadline: browser.deadline,
            browser,
            session,
            timeout,
        })
    }

    pub fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.browser.call(Some(&self.session), method, params)
    }

    /// The `Runtime.evaluate` result object (`type`, `value`, `description`); promises are awaited.
    pub fn eval_raw(&mut self, expression: String) -> Result<Value> {
        let result = self.call(
            "Runtime.evaluate",
            json!({"expression": expression, "returnByValue": true, "awaitPromise": true}),
        )?;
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
        self.browser.events.clear();
        let navigated = self.call("Page.navigate", json!({"url": url}))?;
        if let Some(error) = navigated["errorText"].as_str() {
            return Err(failed(format!("cannot load {url}: {error}")));
        }
        if !self
            .browser
            .wait_event("Page.loadEventFired", self.deadline)?
        {
            return Err(timed_out(self.timeout, &format!("loading {url}")));
        }
        Ok(())
    }

    /// Poll until `selector` matches; `flag` names the option in error messages.
    pub fn wait_for(&mut self, selector: &str, flag: &str) -> Result<()> {
        let quoted = serde_json::to_string(selector)?;
        loop {
            let found = self
                .eval(format!("!!document.querySelector({quoted})"))
                .map_err(|e| invalid_selector(e, flag, &quoted))?;
            if found == json!(true) {
                return Ok(());
            }
            if Instant::now() >= self.deadline {
                return Err(timed_out(self.timeout, &format!("waiting for {selector}")));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Sleep `ms` (capped by the deadline) while draining events so the socket never backs up.
    pub fn pause(&mut self, ms: u64) -> Result<()> {
        if ms > 0 {
            let limit = (Instant::now() + Duration::from_millis(ms)).min(self.deadline);
            self.browser.wait_event("bykit.never", limit)?;
        }
        Ok(())
    }

    /// Events received since the last `load`, in arrival order.
    pub fn events(&self) -> &[Value] {
        &self.browser.events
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

fn png_size(bytes: &[u8]) -> (u32, u32) {
    let at = |i: usize| u32::from_be_bytes(bytes[i..i + 4].try_into().unwrap_or([0; 4]));
    if bytes.len() >= 24 {
        (at(16), at(20))
    } else {
        (0, 0)
    }
}

pub fn run(options: &Options) -> Result<String> {
    let mut tab = Tab::open(options.timeout)?;
    capture(&mut tab, options, false)
}

pub fn capture(tab: &mut Tab, options: &Options, session: bool) -> Result<String> {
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
        tab.emulate((width, height), theme, options.reduced_motion)?;
        if let Some(url) = options.url.filter(|_| !session || index == 0) {
            tab.load(url)?;
        }
        if let Some(wait_for) = options.wait_for {
            tab.wait_for(wait_for, "--wait-for")?;
        }
        tab.pause(options.wait_ms)?;
        let mut params = json!({"format": "png"});
        let mut boxed = None;
        if let Some(selector) = options.selector {
            let Some([x, y, w, h]) = element_box(tab, selector)? else {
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
            params["clip"] = json!({"x": x, "y": y, "width": w, "height": h, "scale": 1});
            params["captureBeyondViewport"] = json!(true);
            boxed = Some([x, y, w, h]);
        } else if options.full_page {
            let metrics = tab.call("Page.getLayoutMetrics", json!({}))?;
            let size = &metrics["cssContentSize"];
            let (w, h) = (
                size["width"].as_f64().unwrap_or(width as f64).ceil(),
                size["height"].as_f64().unwrap_or(height as f64).ceil(),
            );
            params["clip"] = json!({"x": 0, "y": 0, "width": w, "height": h, "scale": 1});
            params["captureBeyondViewport"] = json!(true);
        }
        let shot = tab.call("Page.captureScreenshot", params)?;
        let data = shot["data"].as_str().unwrap_or_default();
        let bytes = data_encoding::BASE64
            .decode(data.as_bytes())
            .map_err(|e| failed(format!("browser returned an invalid screenshot: {e}")))?;
        files::atomic(&path, &bytes)?
            .persist(&path)
            .map_err(|e| failed(format!("{}: {}", files::display(&path), e.error)))?;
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
    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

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
