//! `page` tabs, `--drag`, `--a11y` and `--network` in a real browser; skipped without a
//! Chromium-family browser. Tests run one at a time, as in `page_session.rs`, and each ends
//! by checking that no browser process and no profile is left (`Guard::finish`).
use serde_json::Value;
use std::{
    fs,
    io::{Read, Seek, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime},
};
use tempfile::{tempdir, tempfile, TempDir};

static SERIAL: Mutex<()> = Mutex::new(());

/// A test's state, temp and fixture directories, and its session, closed on drop.
struct Guard {
    dir: TempDir,
    name: String,
    // Declared last: released only after `Drop` has closed the session and the dir is gone.
    _serial: MutexGuard<'static, ()>,
}

impl Guard {
    fn new(prefix: &str) -> Self {
        let serial = SERIAL
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let dir = tempdir().unwrap();
        for sub in ["state", "config", "temp"] {
            fs::create_dir(dir.path().join(sub)).unwrap();
        }
        Self {
            dir,
            name: format!("{prefix}-{}", std::process::id()),
            _serial: serial,
        }
    }

    /// Exit code and stdout followed by stderr, of a call that must end within two
    /// minutes. State, config and temp profiles all stay in the test's directory, and
    /// nothing is logged.
    fn run(&self, args: &[&str]) -> (i32, String) {
        for attempt in 0..2 {
            let mut command = Command::new(assert_cmd::cargo::cargo_bin!("bykit"));
            for (dir, names) in [
                ("state", &["LOCALAPPDATA", "XDG_STATE_HOME"][..]),
                ("config", &["APPDATA", "XDG_CONFIG_HOME"]),
                ("temp", &["TEMP", "TMP", "TMPDIR"]),
            ] {
                for name in names {
                    command.env(name, self.dir.path().join(dir));
                }
            }
            command
                .current_dir(self.dir.path())
                .env("BYKIT_STATS", "off")
                .env_remove("BYKIT_SESSION_IDLE")
                .args(args);
            let output =
                output_within(&mut command, 120).unwrap_or_else(|| panic!("{args:?} did not end"));
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            if attempt == 1 || !text.contains("browser DevTools handshake failed") {
                return (output.status.code().unwrap_or(-1), text);
            }
        }
        unreachable!()
    }

    fn session(&self, args: &[&str]) -> (i32, String) {
        self.run(&[&["page", "--session", &self.name], args].concat())
    }

    /// A session call that must succeed.
    fn ok(&self, args: &[&str]) -> String {
        let (code, text) = self.session(args);
        assert_eq!(code, 0, "{args:?}: {text}");
        text
    }

    fn write(&self, name: &str, html: &str) -> String {
        let path = self.dir.path().join(name);
        fs::write(&path, html).unwrap();
        file_url(&path)
    }

    fn session_dir(&self) -> PathBuf {
        self.dir
            .path()
            .join("state/bykit/sessions")
            .join(&self.name)
    }

    fn state(&self) -> Value {
        let text = fs::read_to_string(self.session_dir().join("session.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    /// Set the idle clock back ten minutes, run the call, and check that it was restarted.
    /// Less than the 15-minute idle limit: past it, the watcher may close the browser before
    /// the call starts.
    fn assert_restarts_idle_clock(&self, args: &[&str]) {
        let lock = self.session_dir().join("lock");
        fs::File::options()
            .write(true)
            .open(&lock)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(600))
            .unwrap();
        let (_, text) = self.session(args);
        let modified = fs::metadata(&lock).unwrap().modified().unwrap();
        let age = modified.elapsed().unwrap_or_default();
        assert!(age < Duration::from_secs(60), "{args:?}: {age:?} {text}");
    }

    /// Close the session, then wait until no process uses this test's directory and no
    /// profile is left in it.
    fn finish(&self) {
        let (code, text) = self.session(&["--close"]);
        assert_eq!(code, 0, "{text}");
        let limit = Instant::now() + Duration::from_secs(15);
        loop {
            let processes = processes_with(self.dir.path());
            let profiles: Vec<PathBuf> = fs::read_dir(self.dir.path().join("temp"))
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .filter(|path| path.join("Default").exists() || path.join("Local State").exists())
                .chain([self.session_dir().join("profile")])
                .filter(|path| path.exists())
                .collect();
            if processes.is_empty() && profiles.is_empty() {
                return;
            }
            assert!(
                Instant::now() < limit,
                "left behind: {processes:?} {profiles:?}"
            );
            std::thread::sleep(Duration::from_millis(300));
        }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        // Not `run`: a panic here would hide the failure, or abort.
        let mut command = Command::new(assert_cmd::cargo::cargo_bin!("bykit"));
        command
            .env("LOCALAPPDATA", self.dir.path().join("state"))
            .env("XDG_STATE_HOME", self.dir.path().join("state"))
            .env("BYKIT_STATS", "off")
            .args(["page", "--session", &self.name, "--close"]);
        run_quietly(&mut command, 60);
    }
}

/// Whether `child` ends within `seconds`.
fn ends_within(child: &mut Child, seconds: u64) -> bool {
    let limit = Instant::now() + Duration::from_secs(seconds);
    while matches!(child.try_wait(), Ok(None)) {
        if Instant::now() >= limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

/// Run a program without output, and kill it if it does not end within `seconds`. Never
/// panics.
fn run_quietly(command: &mut Command, seconds: u64) {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Ok(mut child) = command.spawn() {
        if !ends_within(&mut child, seconds) {
            let _ = child.kill();
            ends_within(&mut child, 5);
        }
    }
}

/// Stop a process that did not end in time, and its children. Never panics.
fn stop(child: &mut Child) {
    let pid = child.id().to_string();
    if cfg!(windows) {
        run_quietly(
            Command::new("taskkill").args(["/T", "/F", "/PID", &pid]),
            10,
        );
    } else {
        // The children first: without their parent they cannot be found.
        run_quietly(Command::new("pkill").args(["-9", "-P", &pid]), 10);
    }
    let _ = child.kill();
    ends_within(child, 5);
}

/// The output of a program, or `None` if it did not end within `seconds` and was stopped.
/// It goes to files, not to pipes: a process that was left running could hold a pipe open,
/// and its reader would never end. `page_session.rs` tests that none is held open.
fn output_within(command: &mut Command, seconds: u64) -> Option<Output> {
    let (mut out, mut err) = (tempfile().unwrap(), tempfile().unwrap());
    let mut child = command
        .stdin(Stdio::null())
        .stdout(out.try_clone().unwrap())
        .stderr(err.try_clone().unwrap())
        .spawn()
        .unwrap();
    if !ends_within(&mut child, seconds) {
        stop(&mut child);
        return None;
    }
    let status = child.wait().unwrap();
    let [stdout, stderr] = [&mut out, &mut err].map(|file| {
        let mut bytes = Vec::new();
        file.rewind().unwrap();
        file.read_to_end(&mut bytes).unwrap();
        bytes
    });
    Some(Output {
        status,
        stdout,
        stderr,
    })
}

fn file_url(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    if path.starts_with('/') {
        format!("file://{path}")
    } else {
        format!("file:///{path}")
    }
}

fn fixture(name: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/page");
    file_url(&dir.join(name))
}

/// Processes whose command line mentions `needle` (the browser and its helpers).
fn processes_with(needle: &Path) -> Vec<String> {
    let needle = needle.to_string_lossy().into_owned();
    let listing = if cfg!(windows) {
        output_within(
            Command::new("powershell").args([
                "-NoProfile",
                "-Command",
                "Get-CimInstance Win32_Process | ForEach-Object { \"$($_.ProcessId) $($_.CommandLine)\" }",
            ]),
            120,
        )
    } else {
        output_within(Command::new("ps").args(["-eo", "pid=,args="]), 60)
    };
    let listing = listing.expect("the processes were not listed in time");
    String::from_utf8_lossy(&listing.stdout)
        .lines()
        .filter(|line| line.contains(&needle))
        .map(|line| line.chars().take(160).collect())
        .collect()
}

/// `false` (skip) without a browser, unless `BYKIT_REQUIRE_BROWSER` is set.
fn browser_available(guard: &Guard) -> bool {
    let probe = "file:///nonexistent-bykit-probe.html";
    let (_, text) = guard.run(&["page", probe, "--timeout", "1"]);
    let available = !text.contains("no Chromium-family browser found");
    assert!(
        available || std::env::var_os("BYKIT_REQUIRE_BROWSER").is_none(),
        "BYKIT_REQUIRE_BROWSER is set but no Chromium-family browser was found"
    );
    if !available {
        eprintln!("skipped: no Chromium-family browser");
    }
    available
}

fn header(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

/// The lines below the header line.
fn body(text: &str) -> Vec<&str> {
    text.lines().skip(1).collect()
}

const TWO: &str = "<!doctype html><title>Page NAME</title>
<button id=go onclick=\"window.hits=(window.hits||0)+1;console.log('NAME hit',hits)\">go</button>
<input id=q><p>text NAME</p>";

#[test]
fn tabs_keep_their_own_pages_console_and_input() {
    let guard = Guard::new("two-tabs");
    if !browser_available(&guard) {
        return;
    }
    let one = guard.write("one.html", &TWO.replace("NAME", "one"));
    let two = guard.write("two.html", &TWO.replace("NAME", "two"));
    let session = format!(" · session {}", guard.name);

    // Without tabs, the state file is the one older versions write. On macOS, it also says
    // that the start time is the precise one.
    let text = guard.ok(&[&one, "--click", "#go", "--eval", "hits"]);
    assert!(
        header(&text).ends_with(&format!("{session} (new)")),
        "{text}"
    );
    let old = guard.state();
    assert_eq!(
        old.as_object().unwrap().keys().collect::<Vec<_>>(),
        if cfg!(target_os = "macos") {
            &["pid", "started", "precise_start", "target"][..]
        } else {
            &["pid", "started", "target"]
        }
    );

    // That file loads, and the named tab is added to it.
    let text = guard.ok(&["--tab", "admin", &two, "--eval", "document.visibilityState"]);
    assert!(
        header(&text).starts_with("Page two · ")
            && header(&text).ends_with(&format!("{session} · tab admin (new)")),
        "{text}"
    );
    assert_eq!(body(&text), ["--- eval ---", "visible"]);
    let state = guard.state();
    for key in ["pid", "started", "target"] {
        assert_eq!(state[key], old[key]);
    }
    assert_ne!(state["tabs"]["admin"], state["target"]);

    // The default tab kept its page. Input reaches it although another tab was in front,
    // and the console shows only its messages.
    let text = guard.ok(&[
        "--click",
        "#go",
        "--click",
        "#q",
        "--press",
        "x",
        "--console",
        "--eval",
        "[hits, document.querySelector('#q').value, document.visibilityState].join()",
    ]);
    assert!(header(&text).starts_with("Page one · "), "{text}");
    assert!(header(&text).ends_with(&session), "{text}");
    assert_eq!(
        body(&text),
        [
            "--- console: 1 ---",
            "log: one hit 2 (one.html:2)",
            "--- eval ---",
            "2,x,visible"
        ]
    );
    let text = guard.ok(&["--tab", "admin", "--click", "#go", "--console"]);
    assert!(
        header(&text).ends_with(&format!("{session} · tab admin")),
        "{text}"
    );
    assert_eq!(
        body(&text),
        ["--- console: 1 ---", "log: two hit 1 (two.html:2)"]
    );
    // `default` names the tab that calls without --tab use.
    let text = guard.ok(&["--tab", "default", "--eval", "hits"]);
    assert!(
        header(&text).ends_with(&format!("{session} · tab default")),
        "{text}"
    );
    assert_eq!(body(&text), ["--- eval ---", "2"]);

    // A screenshot of the default tab after the other one was in front.
    guard.ok(&["--tab", "admin"]);
    let shot = ["shot", "--session", &guard.name, "--out", "s.png"];
    let (code, text) = guard.run(&shot);
    assert_eq!(code, 0, "{text}");

    // Loading again reuses the tab.
    let text = guard.ok(&["--tab", "admin", &one]);
    assert!(header(&text).ends_with(" · tab admin"), "{text}");
    assert_eq!(guard.state(), state);

    // A relaunch starts over without named tabs.
    guard.ok(&["--close"]);
    let (code, text) = guard.session(&["--tab", "admin"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("has no page yet: give a URL"), "{text}");
    let text = guard.ok(&["--tab", "admin", &two]);
    assert!(
        header(&text).ends_with(&format!("{session} (new) · tab admin (new)")),
        "{text}"
    );
    let (code, text) = guard.session(&["--text"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("has no page yet: give a URL"), "{text}");
    guard.finish();
}

#[test]
fn the_only_unnamed_tab_is_adopted() {
    let guard = Guard::new("popup");
    if !browser_available(&guard) {
        return;
    }
    let popup = guard.write("popup.html", &TWO.replace("NAME", "popup"));
    let opener = guard.write(
        "opener.html",
        "<!doctype html><title>Opener</title>
        <button id=open onclick=\"window.open('popup.html?token=SECRET#SECRET')\">open</button>",
    );
    guard.ok(&[&opener]);
    let (code, text) = guard.session(&["--tab", "pop"]);
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("has no tab pop and no unnamed tab to adopt"),
        "{text}"
    );
    assert!(guard.state().get("tabs").is_none());

    // A real key press, which popup blockers accept.
    let open = ["--click", "#nothing-here", "--timeout", "1"];
    let (code, _) = guard.session(&open);
    assert_eq!(code, 1);
    let focus = "document.querySelector('#open').focus()";
    guard.ok(&["--eval", focus]);
    guard.ok(&["--press", "Enter"]);
    let text = guard.ok(&["--tab", "pop", "--wait-for", "#go", "--text", "p"]);
    assert!(header(&text).starts_with("Page popup · "), "{text}");
    assert!(header(&text).ends_with(" · tab pop (adopted)"), "{text}");
    assert_eq!(body(&text), ["--- text p ---", "text popup"]);
    let text = guard.ok(&["--tab", "pop"]);
    assert!(header(&text).ends_with(" · tab pop"), "{text}");

    // With several candidates none is taken; a URL still opens a new tab.
    guard.ok(&["--press", "Enter"]);
    guard.ok(&["--press", "Enter"]);
    let before = guard.state();
    let (code, text) = guard.session(&["--tab", "other"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("which of 2 unnamed tabs to adopt"), "{text}");
    assert_eq!(guard.state(), before);
    let text = guard.ok(&["--tab", "other", &popup]);
    assert!(header(&text).ends_with(" · tab other (new)"), "{text}");
    let text = guard.ok(&["--tabs"]);
    assert_eq!(
        text.matches("(unnamed) · Page popup · ").count(),
        2,
        "{text}"
    );
    assert_eq!(text.matches("popup.html?token=…").count(), 3, "{text}");
    assert!(!text.contains("SECRET"), "{text}");

    // A tab that closed itself, as popups may, is forgotten.
    let close = "setTimeout(() => window.close(), 100)";
    guard.ok(&["--tab", "pop", "--eval", close]);
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(
        guard.ok(&["--close-tab", "pop"]).trim(),
        format!("tab pop of session {} was already closed", guard.name)
    );
    assert!(guard.state()["tabs"].get("pop").is_none());
    assert!(guard.state()["tabs"].get("other").is_some());
    guard.finish();
}

/// Connect to a browser's DevTools port. Connecting and each read and write can take 20
/// seconds.
fn connect(port: &str) -> TcpStream {
    let limit = Duration::from_secs(20);
    let address = format!("127.0.0.1:{port}").parse().unwrap();
    let stream = TcpStream::connect_timeout(&address, limit).unwrap();
    stream.set_read_timeout(Some(limit)).unwrap();
    stream.set_write_timeout(Some(limit)).unwrap();
    stream
}

/// A page with an open dialog, and the test's own connection to it, which can tell whether
/// the dialog is still open. Nobody answers it.
struct Blocked {
    socket: tungstenite::WebSocket<TcpStream>,
    session: Value,
    last_id: u64,
    /// The methods of the events that were read.
    events: Vec<String>,
}

impl Blocked {
    /// Open a dialog on the page of `target`, and wait for the browser to report it.
    fn new(guard: &Guard, target: &str) -> Self {
        let file = guard.session_dir().join("profile/DevToolsActivePort");
        let text = fs::read_to_string(file).unwrap();
        let mut lines = text.lines();
        let (port, path) = (lines.next().unwrap(), lines.next().unwrap());
        let stream = connect(port);
        let url = format!("ws://127.0.0.1:{port}{path}");
        let (socket, _) = tungstenite::client(url, stream).unwrap();
        let mut blocked = Self {
            socket,
            session: Value::Null,
            last_id: 0,
            events: Vec::new(),
        };
        let attach = serde_json::json!({"targetId": target, "flatten": true});
        let attached = blocked.call("Target.attachToTarget", attach);
        blocked.session = attached["sessionId"].clone();
        assert!(blocked.session.is_string(), "{attached}");
        blocked.call("Page.enable", serde_json::json!({}));
        let open = serde_json::json!({"expression": "void setTimeout(() => alert('blocked'))"});
        blocked.call("Runtime.evaluate", open);
        let limit = Instant::now() + Duration::from_secs(20);
        while blocked.count("Page.javascriptDialogOpening") == 0 {
            assert!(Instant::now() < limit, "no dialog: {:?}", blocked.events);
            blocked.read();
        }
        blocked
    }

    /// The next message. If it is an event, its method is kept.
    fn read(&mut self) -> Value {
        use tungstenite::Message;
        match self.socket.read() {
            Ok(Message::Text(text)) => {
                let message: Value = serde_json::from_str(&text).unwrap();
                let method = message["method"].as_str();
                self.events.extend(method.map(str::to_owned));
                message
            }
            Ok(_) => Value::Null,
            Err(error) => panic!("no message: {error}; {:?}", self.events),
        }
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        self.last_id += 1;
        let mut call = serde_json::json!({"id": self.last_id, "method": method, "params": params});
        if self.session.is_string() {
            call["sessionId"] = self.session.clone();
        }
        let call = tungstenite::Message::text(call.to_string());
        self.socket.send(call).unwrap();
        let limit = Instant::now() + Duration::from_secs(20);
        loop {
            let message = self.read();
            if message["id"] == self.last_id {
                assert!(message.get("error").is_none(), "{method}: {message}");
                return message["result"].clone();
            }
            assert!(Instant::now() < limit, "{method}: {:?}", self.events);
        }
    }

    fn count(&self, method: &str) -> usize {
        self.events.iter().filter(|event| *event == method).count()
    }

    fn assert_still_blocked(&mut self) {
        // The browser process answers this after the events that it has already sent.
        self.call("Page.getNavigationHistory", serde_json::json!({}));
        let opened = self.count("Page.javascriptDialogOpening");
        let closed = self.count("Page.javascriptDialogClosed");
        assert_eq!((opened, closed), (1, 0), "{:?}", self.events);
    }
}

#[test]
fn tabs_are_listed_and_closed() {
    let guard = Guard::new("list");
    // Nothing is started, or even created, for a session that is not running.
    let not_running = format!("session {}: not running", guard.name);
    for args in [&["--tabs"][..], &["--close-tab", "a"]] {
        assert_eq!(guard.ok(args).trim(), not_running);
    }
    assert!(!guard.session_dir().exists());
    fs::create_dir_all(guard.session_dir()).unwrap();
    let state = guard.session_dir().join("session.json");
    let other = format!(
        r#"{{"pid":{},"started":1,"precise_start":true,"target":"T","tabs":{{"a":"A"}}}}"#,
        std::process::id()
    );
    // A pid that some other process (this test) uses now.
    fs::write(&state, &other).unwrap();
    for args in [&["--tabs"][..], &["--close-tab", "a"]] {
        assert_eq!(guard.ok(args).trim(), not_running);
    }
    assert_eq!(fs::read_to_string(&state).unwrap(), other);
    assert!(!guard.session_dir().join("profile").exists());
    fs::remove_file(&state).unwrap();

    for name in ["", "a b", "../x", &"n".repeat(33)] {
        for flag in ["--tab", "--close-tab"] {
            let (code, text) = guard.session(&[flag, name]);
            assert_eq!(code, 2, "{flag} {name}: {text}");
            assert!(text.contains("invalid tab name"), "{text}");
        }
    }
    let protected = "the default tab cannot be closed: use --close to end the session";
    let (code, text) = guard.session(&["--close-tab", "default"]);
    assert_eq!((code, text.contains(protected)), (2, true), "{text}");
    if !browser_available(&guard) {
        return;
    }

    // An untitled page: the browser itself would use its URL as the title.
    let one = guard.write("one.html", &TWO.replace("NAME", "one"));
    let untitled = guard.write("untitled.html", "<p>untitled");
    let secret = format!("{untitled}?token=SECRET&SECRET#SECRET");
    guard.ok(&[&one]);
    guard.ok(&["--tab", "zed", &secret]);
    guard.ok(&["--tab", "admin", &one]);
    let expected = format!(
        "session {}: 3 tabs\ndefault · Page one · {one}\nadmin · Page one · {one}\nzed · (no title) · {untitled}?token=…&…",
        guard.name
    );
    assert_eq!(
        guard
            .ok(&["--tabs", "--all"])
            .lines()
            .skip(1)
            .collect::<Vec<_>>()
            .join("\n"),
        expected
    );
    let json: Value = serde_json::from_str(&guard.ok(&["--tabs", "--json"])).unwrap();
    assert_eq!(json["output"], expected);
    guard.assert_restarts_idle_clock(&["--tabs"]);

    let (code, text) = guard.session(&["--close-tab", "default"]);
    assert_eq!((code, text.contains(protected)), (2, true), "{text}");
    let (code, text) = guard.session(&["--close-tab", "nobody"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("has no tab nobody"), "{text}");
    guard.assert_restarts_idle_clock(&["--close-tab", "nobody"]);

    // A dialog blocks one tab. The others, the list and closing the tab still work. bykit
    // would answer the dialog, so the test opens it on its own connection, which stays open.
    let target = guard.state()["tabs"]["admin"].clone();
    let mut blocked = Blocked::new(&guard, target.as_str().unwrap());
    blocked.assert_still_blocked();
    assert_eq!(guard.ok(&["--eval", "1"]).lines().last(), Some("1"));
    assert!(guard.ok(&["--tabs"]).contains("\nadmin · Page one · "));
    // A call for the blocked tab cannot know about the dialog, only that it is possible.
    let (code, text) = guard.session(&["--tab", "admin", "--eval", "1", "--timeout", "5"]);
    assert_eq!(code, 1, "{text}");
    let hint = "\nthe page did not answer: the cause can be a dialog from before this call, \
                which bykit cannot see or close; --close-tab admin closes the tab";
    assert!(text.contains("timed out after 5s"), "{text}");
    assert!(text.contains(hint), "{text}");
    blocked.assert_still_blocked();
    assert_eq!(
        guard.ok(&["--close-tab", "admin"]).trim(),
        format!("tab admin of session {} closed", guard.name)
    );
    assert!(guard.state()["tabs"].get("admin").is_none());
    assert!(guard.state()["tabs"].get("zed").is_some());

    // The last named tab: the state file is again the one older versions write.
    guard.ok(&["--close-tab", "zed"]);
    assert!(guard.state().get("tabs").is_none());
    assert_eq!(
        guard.ok(&["--tabs"]).trim(),
        format!("session {}: 1 tab\ndefault · Page one · {one}", guard.name)
    );
    guard.finish();
}

/// `--tabs` and `--close-tab` keep the rules of other session calls: one call at a time,
/// and only the recorded browser's own port is ever connected to.
#[test]
fn tab_management_respects_the_lock_and_port_ownership() {
    let guard = Guard::new("owner");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write("one.html", &TWO.replace("NAME", "one"));
    guard.ok(&[&url]);
    let state = guard.state();
    let calls = [&["--tabs"][..], &["--close-tab", "a"]];
    let lock = fs::File::options()
        .write(true)
        .open(guard.session_dir().join("lock"))
        .unwrap();
    lock.lock().unwrap();
    for call in calls {
        let (code, text) = guard.session(&[call, &["--timeout", "1"]].concat());
        assert_eq!(code, 1, "{text}");
        assert!(text.contains("is busy"), "{text}");
    }
    drop(lock);

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port_file = guard.session_dir().join("profile/DevToolsActivePort");
    let own = fs::read_to_string(&port_file).unwrap();
    let port = listener.local_addr().unwrap().port();
    fs::write(&port_file, format!("{port}\n/devtools/browser/foreign\n")).unwrap();
    for call in calls {
        let (code, text) = guard.session(call);
        assert_eq!(code, 1, "{text}");
        assert!(
            text.contains("does not answer: end it with --close"),
            "{text}"
        );
    }
    assert!(
        matches!(listener.accept(), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock),
        "bykit connected to a port the session browser does not own"
    );
    // The browser was neither stopped nor replaced.
    assert_eq!(guard.state(), state);
    fs::write(&port_file, own).unwrap();
    assert!(guard.ok(&["--tabs"]).contains("\ndefault · Page one · "));
    guard.finish();
}

#[test]
fn drags_move_things_with_real_input() {
    let guard = Guard::new("drag");
    if !browser_available(&guard) {
        return;
    }
    let url = fixture("drag.html");
    let log = "document.querySelector('#log').textContent";

    // Native drag and drop, onto a target that moves when the drag starts. The mouse is
    // released afterwards, so a click and a pointer drag in the same call work too.
    let text = guard.ok(&[
        &url, "--drag", "#card", "#zone", "--text", "#zone", "--eval", log,
    ]);
    assert!(
        text.contains("--- text #zone ---\ngot payload-card"),
        "{text}"
    );
    assert!(
        text.contains(
            "mousedown:card dragstart:card pointercancel:card drop:zone dragend:card mouseup:"
        ),
        "{text}"
    );
    // A drop the page does not accept ends the drag without a drop event.
    let text = guard.ok(&[&url, "--drag", "#card", "#closed", "--eval", log]);
    assert!(text.contains("dragend:card"), "{text}");
    assert!(!text.contains("drop:"), "{text}");

    // Pointer drag: trusted moves with the button held, released over the target. Two
    // drags in a row keep their order, also with a native one in between.
    let text = guard.ok(&[
        &url, "--drag", "#handle", "#closed", "--drag", "#card", "#zone", "--drag", "#handle",
        "#zone", "--eval",
        "[document.querySelector('#handle').textContent, document.querySelector('#zone').textContent, Number(document.querySelector('#handle').dataset.moves) > 20].join()",
    ]);
    assert!(
        text.ends_with("--- eval ---\nmoved to zone,got payload-card,true\n"),
        "{text}"
    );

    // In a tab that was behind another one.
    guard.ok(&["--tab", "other", &url]);
    let text = guard.ok(&[&url, "--drag", "#card", "#zone", "--text", "#zone"]);
    assert!(text.ends_with("got payload-card\n"), "{text}");

    // Both far apart: a clear error, which the suggested larger viewport solves.
    let (code, text) = guard.session(&[&url, "--drag", "#card", "#far"]);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("--drag #card #far: both elements cannot be in the 1280×900 viewport at once (try a larger --size)"),
        "{text}"
    );
    let text = guard.ok(&[
        "--size",
        "1280x5000",
        "--drag",
        "#card",
        "#far",
        "--eval",
        log,
    ]);
    assert!(text.contains("dragend:card"), "{text}");
    guard.finish();
}

#[test]
fn drag_errors_leave_the_page_usable() {
    let guard = Guard::new("drag-errors");
    if !browser_available(&guard) {
        return;
    }
    let url = fixture("drag.html");
    for (from, to, code, message) in [
        ("#card", "#absent", 1, "--drag #card #absent: no element matched #absent within 8s"),
        ("#absent", "#card", 1, "--drag #absent #card: no element matched #absent within 8s"),
        ("a[", "#absent", 2, "invalid --drag \"a[\""),
        ("#absent", "b[", 2, "invalid --drag \"b[\""),
        ("#covered", "#zone", 1, "--drag #covered #zone: another element covers #covered"),
        ("#card", "#empty", 1, "--drag #card #empty: #empty matched an element with no size"),
        // A dialog from the drop handler, and one that blocks the moves after the press.
        ("#alert", "#zone", 1, "--drag #alert #zone: the page opened a dialog (alert); it was dismissed and the mouse released"),
        ("#alert-down", "#zone", 1, "--drag #alert-down #zone: the page opened a dialog (confirm); it was dismissed and the mouse released"),
    ] {
        // Keep browser startup and navigation outside the drag's own deadline.
        guard.ok(&[&url, "--timeout", "60"]);
        let start = Instant::now();
        let (found, text) = guard.session(&["--drag", from, to, "--timeout", "8"]);
        assert_eq!(found, code, "{text}");
        assert!(text.contains(message), "{text}");
        if !message.contains("within 8s") {
            assert!(start.elapsed() < Duration::from_secs(8), "{from} {to}");
        }
        // The same page still answers, has no button down, and takes the next drag,
        // which would do nothing if interception or the mouse were stuck.
        let last = "document.querySelector('#log').textContent.split(' ').pop()";
        let text = guard.ok(&["--eval", last, "--timeout", "8"]);
        assert!(!text.contains("mousedown:"), "{from} {to}: {text}");
        let text = guard.ok(&["--drag", "#card", "#zone", "--text", "#zone"]);
        assert!(text.ends_with("got payload-card\n"), "{from} {to}: {text}");
    }
    guard.finish();
}

/// A native drag that starts but whose payload bykit never gets to read: a dialog or a slow
/// handler is in the way. Left alone, it makes the tab ignore all later keys and drags.
#[test]
fn a_drag_that_fails_while_it_starts_does_not_block_the_tab() {
    let guard = Guard::new("drag-start");
    if !browser_available(&guard) {
        return;
    }
    let url = fixture("drag.html");
    let timed_out = "--drag #slow-start #zone: timed out after 5s during the drag";
    for (query, from, message) in [
        (
            "",
            "#alert-start",
            "--drag #alert-start #zone: the page opened a dialog (alert); it was dismissed and the mouse released",
        ),
        // The handler ends while the cleanup runs, and long after the call.
        ("?busy=5500", "#slow-start", timed_out),
        ("?busy=10000", "#slow-start", timed_out),
    ] {
        guard.ok(&[&format!("{url}{query}"), "--timeout", "20"]);
        let (code, text) = guard.session(&["--drag", from, "#zone", "--timeout", "5"]);
        assert_eq!(code, 1, "{query}: {text}");
        assert!(text.contains(message), "{query}: {text}");
        // Wait for the handler.
        guard.ok(&["--eval", "1", "--timeout", "30"]);
        let last = "document.querySelector('#log').textContent.split(' ').pop()";
        let text = guard.ok(&["--press", "k", "--eval", last]);
        assert!(text.ends_with("\nkey:k\n"), "{from} {query}: {text}");
        let text = guard.ok(&["--drag", "#card", "#zone", "--text", "#zone"]);
        assert!(text.ends_with("got payload-card\n"), "{from} {query}: {text}");
        let text = guard.ok(&["--press", "j", "--eval", last]);
        assert!(text.ends_with("\nkey:j\n"), "{from} {query}: {text}");
    }
    guard.finish();
}

/// A dialog no longer blocks the action that opened it: it is dismissed and named.
#[test]
fn a_dialog_that_blocks_an_action_is_named() {
    let guard = Guard::new("dialogs");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write(
        "dialogs.html",
        "<!doctype html><title>Dialogs</title>
<button id=go onclick=\"alert('SECRET')\">go</button>
<input id=q oninput=\"confirm('SECRET')\">",
    );
    for (flag, value, kind) in [
        ("--click", "#go", "alert"),
        ("--fill", "#q=HIDDEN", "confirm"),
    ] {
        let (code, text) = guard.run(&["page", &url, flag, value, "--timeout", "60"]);
        assert_eq!(code, 0, "{text}");
        let section = format!("\n--- dialogs: 1 ---\n{kind}: dismissed\n--- text body ---\n");
        assert!(text.contains(&section), "{text}");
        for unwanted in ["SECRET", "HIDDEN"] {
            assert!(!text.contains(unwanted), "{text}");
        }
    }
    guard.finish();
}

#[test]
fn masked_text_never_shows_its_length() {
    let guard = Guard::new("masks");
    if !browser_available(&guard) {
        return;
    }
    let mut html = "<!doctype html><title>Masks</title>".to_owned();
    for (length, style) in [(4, "disc"), (5, "circle"), (6, "square")] {
        let secret = "x".repeat(length);
        html.push_str(&format!(
            "<p style='-webkit-text-security: {style}'>{secret}</p>\
             <div role=textbox aria-label=Box contenteditable=plaintext-only \
             style='-webkit-text-security: {style}'>{secret}</div>\
             <button style='-webkit-text-security: {style}'>{secret}</button>\
             <input aria-label=Input value={secret} style='-webkit-text-security: {style}'>"
        ));
    }
    let url = guard.write("masks.html", &html);
    let text = guard.ok(&[&url, "--a11y"]);
    let mut expected = vec![
        "--- a11y: 16 nodes ---".to_owned(),
        r#"RootWebArea "Masks""#.to_owned(),
    ];
    for first_ref in [1, 4, 7] {
        expected.extend([
            "  paragraph".to_owned(),
            r#"    StaticText "•••""#.to_owned(),
            format!(r#"  textbox "Box" value hidden [@e{first_ref}]"#),
            format!(r#"  button "•••" [@e{}]"#, first_ref + 1),
            format!(r#"  textbox "Input" value hidden [@e{}]"#, first_ref + 2),
        ]);
    }
    assert_eq!(body(&text), expected, "{text}");
    guard.finish();
}

#[test]
fn the_accessibility_tree_hides_passwords() {
    let guard = Guard::new("a11y");
    if !browser_available(&guard) {
        return;
    }
    let url = fixture("form.html");
    let (code, text) = guard.run(&["page", &url, "--a11y"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        body(&text),
        [
            "--- a11y: 27 nodes ---",
            r#"RootWebArea "Form""#,
            "  main",
            r#"    heading "Sign in" level=1"#,
            r#"    form "Login""#,
            "      LabelText",
            r#"        StaticText "Email""#,
            r#"        textbox "Email" value="a@b.c" required"#,
            "      LabelText",
            r#"        StaticText "Password""#,
            r#"        textbox "Password" value hidden"#,
            "      LabelText",
            r#"        StaticText "Shown""#,
            r#"        textbox "Shown" value hidden"#,
            "      LabelText",
            r#"        StaticText "Styled""#,
            r#"        textbox "Styled" value hidden"#,
            r#"      button "Odd" value hidden"#,
            // The disabled role=none field: only its masked text is in the tree.
            r#"      StaticText "•••""#,
            "      LabelText",
            r#"        checkbox "Remember •••" checked=true"#,
            r#"        StaticText "Remember""#,
            "        textbox value hidden",
            r#"      button "Go" disabled expanded=false"#,
            r#"    StaticText "loose text""#,
            r#"    link "Next""#,
            r#"    textbox "Closed" value hidden"#,
            r#"    Iframe "Ad" (content not shown)"#,
        ]
    );
    let (_, all) = guard.run(&["page", &url, "--a11y", "--all", "--json"]);
    let json: Value = serde_json::from_str(&all).unwrap();
    assert_eq!(json["output"], text.trim_end());
    for output in [&text, &all] {
        assert!(!output.contains("hunter2"), "{output}");
    }

    // After the actions, in a session, and only the element asked for.
    let typed = "#password=hunter2-filled";
    let text = guard.ok(&[
        &url,
        "--fill",
        typed,
        "--fill",
        "#email=new@b.c",
        "--click",
        "#password",
        "--a11y=#login",
    ]);
    assert!(
        text.contains("--- a11y #login: 20 nodes ---\nform \"Login\"\n  LabelText\n"),
        "{text}"
    );
    assert!(
        text.contains(r#"textbox "Email" value="new@b.c" required"#),
        "{text}"
    );
    assert!(
        text.contains(r#"textbox "Password" value hidden focused"#),
        "{text}"
    );
    assert!(
        !text.contains("Sign in") && !text.contains("hunter2"),
        "{text}"
    );
    // An element that is not in the tree itself, though what it holds is.
    let text = guard.ok(&["--a11y=#wrapper"]);
    assert_eq!(
        body(&text),
        [
            "--- a11y #wrapper: 2 nodes ---",
            r#"StaticText "loose text""#,
            r#"link "Next" [@e9]"#
        ]
    );
    for selector in ["--a11y=#gone", "--a11y=#outside"] {
        let text = guard.ok(&[selector]);
        assert!(
            text.ends_with(": 0 nodes ---\n(nothing here is exposed to assistive technology)\n"),
            "{text}"
        );
    }
    let (code, text) = guard.session(&["--a11y=#absent"]);
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("--a11y: no element matches #absent"),
        "{text}"
    );
    let (code, text) = guard.session(&["--a11y=a["]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("invalid --a11y \"a[\""), "{text}");
    guard.finish();
}

/// The reply for this page is more than the 16 MiB a websocket frame may hold by default.
#[test]
fn a_large_accessibility_tree_is_cut_with_a_count() {
    let guard = Guard::new("a11y-large");
    if !browser_available(&guard) {
        return;
    }
    let url = format!("{}?buttons=20000", fixture("form.html"));
    let text = guard.ok(&[&url, "--a11y", "--all", "--timeout", "90"]);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[2], "--- a11y: 20002 nodes ---");
    assert_eq!(lines[4], r#"  button "only" [@e1]"#);
    assert_eq!(lines.len(), 3 + 5_000 + 1);
    assert_eq!(
        lines.last(),
        Some(&"(+15002 more nodes: narrow with --a11y=CSS)")
    );
    // The output pages like any other, and the hint works.
    let text = guard.ok(&["--a11y", "--page", "2", "--timeout", "90"]);
    assert!(
        text.lines().last().unwrap().starts_with("page 2/"),
        "{text}"
    );
    let text = guard.ok(&["--a11y=#first"]);
    let [heading, button]: [&str; 2] = body(&text).try_into().unwrap();
    assert_eq!(heading, "--- a11y #first: 1 node ---");
    let reference = button
        .strip_prefix(r#"button "only" [@e"#)
        .and_then(|suffix| suffix.strip_suffix(']'))
        .and_then(|number| number.parse::<usize>().ok());
    assert!(reference.is_some_and(|number| number > 1), "{text}");
    guard.finish();
}

/// Serves `network.html`, sets a cookie, and keeps every request it got.
struct Server {
    host: String,
    requests: Arc<Mutex<String>>,
}

impl Server {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = listener.local_addr().unwrap().to_string();
        let requests = Arc::new(Mutex::new(String::new()));
        let seen = requests.clone();
        // Ends with the test process; connections are handled on their own threads.
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let seen = seen.clone();
                std::thread::spawn(move || serve(stream, &seen));
            }
        });
        Self { host, requests }
    }
}

fn serve(mut stream: TcpStream, seen: &Mutex<String>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let mut start = [0; 16];
    if stream.peek(&mut start).is_ok() && start.starts_with(b"GET /socket") {
        if let Ok(mut socket) = tungstenite::accept(stream) {
            let _ = socket.send(tungstenite::Message::text("FRAME-SECRET"));
            while socket.read().is_ok() {}
        }
        return;
    }
    let mut request = Vec::new();
    let mut chunk = [0; 4096];
    // Enough for these small requests: read until the head and its body are complete.
    loop {
        let text = String::from_utf8_lossy(&request).into_owned();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length = head
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .and_then(|n| n.trim().parse().ok())
                })
                .unwrap_or(0);
            if body.len() >= length {
                break;
            }
        }
        match stream.read(&mut chunk) {
            Ok(read) if read > 0 => request.extend_from_slice(&chunk[..read]),
            _ => return,
        }
    }
    let request = String::from_utf8_lossy(&request).into_owned();
    seen.lock().unwrap().push_str(&request);
    let path = request.split(' ').nth(1).unwrap_or_default();
    let path = path.split('?').next().unwrap_or_default();
    let (status, extra, body) = match path {
        "/page" => (
            "200 OK",
            "Content-Type: text/html\r\nSet-Cookie: sid=COOKIE-SECRET\r\n",
            include_str!("fixtures/page/network.html"),
        ),
        "/redirect" => (
            "302 Found",
            "Location: /pixel?key=QUERY-SECRET#FRAGMENT-SECRET\r\n",
            "",
        ),
        "/missing.css" => ("404 REASON-SECRET", "X-Key: HEADER-SECRET\r\n", "gone"),
        "/refused" => ("403 REASON-SECRET", "", ""),
        "/evidence" => (
            "200 OK",
            "Content-Type: text/html\r\n",
            r#"<title>Evidence fixture</title><button onclick="capture()">Inspect</button>
<script>
let clicks = 0;
async function capture() {
  clicks++;
  console.error('fixture action');
  await Promise.all([fetch('/missing.css?key=PRIVATE-QUERY'), fetch('/known')]);
  const heading = document.createElement('h2');
  heading.id = 'ready';
  heading.textContent = 'Evidence ready';
  document.body.append(heading);
}
</script>"#,
        ),
        "/empty" => (
            "200 OK",
            "Content-Type: text/html\r\n",
            "<title>Empty</title>",
        ),
        "/ready-with-hanging-image" => (
            "200 OK",
            "Content-Type: text/html\r\n",
            "<title>Ready</title><p id=ready>Ready to read</p><img src=/hang-image>",
        ),
        path if path.starts_with("/hang") => {
            // Until the browser gives up on it.
            let _ = stream.set_read_timeout(Some(Duration::from_secs(120)));
            let _ = stream.read(&mut chunk);
            return;
        }
        _ => ("200 OK", "Content-Type: text/plain\r\n", "fine"),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

#[test]
fn a_wait_selector_can_be_read_before_an_image_finishes_loading() {
    let guard = Guard::new("ready");
    if !browser_available(&guard) {
        return;
    }
    let server = Server::start();
    let url = format!("http://{}/ready-with-hanging-image", server.host);
    let (code, text) = guard.run(&[
        "page",
        &url,
        "--wait-for",
        "#ready",
        "--text",
        "#ready",
        "--timeout",
        "30",
    ]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("--- text #ready ---\nReady to read"),
        "{text}"
    );
    guard.finish();
}

/// Lines of the network section, without the header line.
fn network_rows(text: &str) -> Vec<&str> {
    text.lines()
        .skip_while(|line| !line.starts_with("--- network: "))
        .skip(1)
        .take_while(|line| !line.starts_with("---"))
        .collect()
}

#[test]
fn network_output_holds_no_secrets() {
    let guard = Guard::new("network");
    if !browser_available(&guard) {
        return;
    }
    let server = Server::start();
    let host = &server.host;
    let url = format!(
        "http://user:USERINFO-SECRET@{host}/page?token=QUERY-SECRET&QUERY-SECRET#FRAGMENT-SECRET"
    );
    let mut outputs = Vec::new();
    // A first call stores the cookie, so the second one sends it. Its URL differs: a tab
    // that is already at a URL with a fragment does not load it again.
    let other = url.replace("/page?", "/page?first&");
    let (code, first) = guard.session(&[&other, "--network", "--wait-for", ".done"]);
    assert_eq!(code, 0, "{first}");
    let (code, text) = guard.session(&[
        &url,
        "--network",
        "--console",
        "--wait-for",
        ".done",
        "--wait",
        "300",
        "--all",
    ]);
    assert_eq!(code, 0, "{text}");
    let shown = format!("http://{host}/page?token=…&…");
    assert!(
        text.lines()
            .nth(1)
            .unwrap()
            .starts_with(&format!("At {shown} · {shown} · 1280×900 · session ")),
        "{text}"
    );
    let rows = network_rows(&text);
    assert!(
        rows[0].starts_with(&format!(
            "GET 404 http://{host}/missing.css?key=… · Stylesheet · "
        )),
        "{text}"
    );
    let failed = rows
        .iter()
        .take_while(|row| !row.starts_with("GET 200 ") && !row.starts_with("GET 302 "))
        .count();
    assert_eq!(failed, 4, "{text}");
    let section = format!("--- network: {} requests, 4 failed ---", rows.len());
    assert!(text.contains(&section), "{text}");
    for (index, start) in [
        (
            1,
            "GET net::ERR_UNSAFE_PORT http://localhost:1/?key=… · Fetch · - · ".to_owned(),
        ),
        (
            2,
            format!("GET 403 ws://{host}/refused?token=… · WebSocket · - · "),
        ),
        (
            3,
            format!("GET canceled http://{host}/hang-aborted · Fetch · - · "),
        ),
        (4, format!("GET 200 {shown} · Document · ")),
    ] {
        assert!(rows[index].starts_with(&start), "{start}: {text}");
    }
    for start in [
        format!("GET 302 http://{host}/redirect?key=… · Image · "),
        format!("GET 200 http://{host}/pixel?key=… · Image · "),
        format!("GET pending http://{host}/hang?key=… · Fetch · - · -"),
        format!("POST 200 http://{host}/api?token=…&… · Fetch · "),
        format!("GET 200 http://{host}/login · XHR · "),
        "GET 200 data:text/plain (11 B) · Other · ".to_owned(),
        "GET 200 blob:… · Fetch · ".to_owned(),
        format!("GET 101 ws://{host}/socket?token=… · WebSocket · - · "),
    ] {
        assert_eq!(
            rows.iter().filter(|row| row.starts_with(&start)).count(),
            1,
            "{start}: {text}"
        );
    }
    assert!(!text.contains("favicon"), "{text}");
    // Console messages and their locations go through the same redaction, and the
    // server's own words for a status are left out.
    assert!(
        text.contains("responded with a status of 404 (missing.css?key=…)"),
        "{text}"
    );
    assert!(
        text.contains(&format!(
            "log: log {shown} http://{host}/x (page?token=…&…:"
        )),
        "{text}"
    );
    assert!(text.contains("error: relative /api?token=…"), "{text}");
    assert!(
        text.contains(&format!(
            "warning: forms http://{host}/x http://{host}/x wss://{host}/x //{host}/x \
             http://… http://{host}/x ("
        )),
        "{text}"
    );
    assert!(
        text.contains(&format!("exception: Error: late {shown}")),
        "{text}"
    );
    // The secrets really were in the traffic.
    let traffic = server.requests.lock().unwrap().clone();
    for sent in [
        "COOKIE-SECRET",
        "Bearer HEADER-SECRET",
        "BODY-SECRET",
        "QUERY-SECRET",
    ] {
        assert!(traffic.contains(sent), "{sent} was never sent: {traffic}");
    }
    outputs.extend([first, text]);

    let json = [
        "page",
        &url,
        "--network",
        "--console",
        "--wait-for",
        ".done",
        "--json",
        "--all",
    ];
    let (code, text) = guard.run(&json);
    assert_eq!(code, 0, "{text}");
    let parsed: Value = serde_json::from_str(&text).unwrap();
    let output = parsed["output"].as_str().unwrap();
    assert!(network_rows(output)[0].starts_with("GET 404 "), "{output}");
    outputs.push(text);

    // Errors: a load that fails, one that never ends, and scripts that quote the URL.
    let dead = "http://user:USERINFO-SECRET@127.0.0.1:1/a?key=QUERY SECRET#FRAGMENT SECRET";
    let broken = "http://user:USERINFO/SECRET@127.0.0.1/";
    let hang = format!("http://{host}/hang?key=QUERY-SECRET#FRAGMENT-SECRET");
    let quote = "throw new Error('at ' + location.href)";
    for (args, code, message) in [
        (
            &[dead, "--network"][..],
            1,
            "cannot load http://127.0.0.1:1/a?key=…: net::ERR_UNSAFE_PORT",
        ),
        (&[broken, "--network"], 1, "Cannot navigate to invalid URL"),
        (
            &[&hang, "--network", "--timeout", "8"],
            1,
            "timed out after 8s",
        ),
        (
            &[&url, "--network", "--eval", quote],
            1,
            "page script failed: Error: at http://",
        ),
    ] {
        for json in [false, true] {
            let mut all = [&["page"], args].concat();
            all.extend(json.then_some("--json"));
            let (found, text) = guard.run(&all);
            assert_eq!(found, code, "{text}");
            assert!(text.contains(message), "{text}");
            outputs.push(text);
        }
    }
    for output in &outputs {
        assert!(!output.contains("SECRET"), "{output}");
    }
    guard.finish();
}

#[test]
fn network_covers_only_the_current_call() {
    let guard = Guard::new("network-call");
    if !browser_available(&guard) {
        return;
    }
    let server = Server::start();
    let host = &server.host;
    guard.ok(&[&format!("http://{host}/empty")]);
    let get = |path: &str| format!("fetch('{path}?id=1').then(r => r.text())");
    guard.ok(&["--eval", "void fetch('/hang-earlier').catch(() => {})"]);
    guard.ok(&["--eval", &get("/first")]);
    let text = guard.ok(&["--eval", &get("/second"), "--network"]);
    let rows = network_rows(&text);
    assert_eq!(rows.len(), 1, "{text}");
    assert!(
        rows[0].starts_with(&format!("GET 200 http://{host}/second?id=… · Fetch · ")),
        "{text}"
    );
    // The section comes before the script result, and no page text is added.
    let lines = body(&text);
    assert_eq!(lines[0], "--- network: 1 request, 0 failed ---");
    assert_eq!(lines[2..], ["--- eval ---", "fine"]);
    // Loading a page ends the hanging request of the old one; it is not listed.
    let text = guard.ok(&[&format!("http://{host}/empty"), "--network"]);
    assert_eq!(body(&text)[0], "--- network: 1 request, 0 failed ---");
    assert!(
        network_rows(&text)[0].contains("/empty · Document · "),
        "{text}"
    );
    let text = guard.ok(&["--network"]);
    assert_eq!(body(&text), ["--- network: 0 requests, 0 failed ---"]);
    guard.finish();
}

#[test]
fn opening_the_current_url_with_a_fragment_loads_it_again() {
    let guard = Guard::new("fragment");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write("f.html", "<!doctype html><title>Old</title><p id=b>old");
    let there = format!("{url}#b");
    assert!(header(&guard.ok(&[&url, "--timeout", "60"])).starts_with("Old · "));
    for text in ["new", "newer"] {
        // Only a real load shows the changed file and runs its script.
        guard.write(
            "f.html",
            &format!(
                "<!doctype html><title>T</title><p id=b>{text}</p><script>console.log('{text}')</script>"
            ),
        );
        let args = ["--text", "--console", "--network", "--timeout", "30"];
        let out = guard.ok(&[&[there.as_str()], &args[..]].concat());
        assert!(header(&out).starts_with("T · file://"), "{out}");
        assert!(out.contains("--- console: 1 ---"), "{out}");
        assert!(out.contains("--- network: 1 request"), "{out}");
        assert_eq!(body(&out).last(), Some(&text), "{out}");
        assert!(guard.ok(&["--eval", "location.hash"]).contains("#b"));
    }
    guard.finish();
}

/// The names, states (also of each thread) and core dump limits of the browser's processes
/// and of those that handle a crash, and the kernel's settings for it. Only Linux has these
/// files. Names are cut to 15 bytes there, so `systemd-coredump` ends in `coredum`.
fn crash_processes() -> String {
    let mut found = Vec::new();
    for name in ["core_pattern", "yama/ptrace_scope"] {
        let value = fs::read_to_string(format!("/proc/sys/kernel/{name}"));
        found.push(format!("{name}: {}", value.unwrap_or_default().trim()));
    }
    for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
        // `PID (NAME) STATE PARENT ...`
        let stat = fs::read_to_string(entry.path().join("stat")).unwrap_or_default();
        let Some((name, rest)) = stat.rsplit_once(") ") else {
            continue;
        };
        if ["chrom", "crash", "apport", "coredum"]
            .iter()
            .any(|part| name.contains(part))
        {
            let rest: Vec<&str> = rest.split(' ').take(2).collect();
            let threads: String = fs::read_dir(entry.path().join("task"))
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|task| {
                    let stat = fs::read_to_string(task.path().join("stat")).ok()?;
                    stat.rsplit_once(") ")?.1.chars().next()
                })
                .collect();
            let limits = fs::read_to_string(entry.path().join("limits")).unwrap_or_default();
            let core = limits
                .lines()
                .find_map(|line| line.strip_prefix("Max core file size"))
                .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "));
            found.push(format!(
                "{name}) {}, threads {threads}, core limit {}",
                rest.join(" "),
                core.unwrap_or_default()
            ));
        }
    }
    found.join("\n")
}

/// Crash the page of `target` through the session browser's own DevTools port. A failure
/// shows what the browser sent by then and in about 20 seconds after it.
fn crash(guard: &Guard, target: &str) {
    use tungstenite::{Message, WebSocket};
    let file = guard.session_dir().join("profile/DevToolsActivePort");
    let text = fs::read_to_string(file).unwrap();
    let mut lines = text.lines();
    let (port, path) = (lines.next().unwrap(), lines.next().unwrap());
    let stream = connect(port);
    let url = format!("ws://127.0.0.1:{port}{path}");
    let (mut socket, _) = tungstenite::client(url, stream).unwrap();
    let started = Instant::now();
    let mut seen: Vec<String> = Vec::new();
    type Socket = WebSocket<TcpStream>;
    let read = |socket: &mut Socket, seen: &mut Vec<String>| -> tungstenite::Result<Value> {
        loop {
            // Also when messages never stop.
            if started.elapsed() >= Duration::from_secs(60) {
                let late = std::io::Error::from(std::io::ErrorKind::TimedOut);
                return Err(late.into());
            }
            if let Message::Text(text) = socket.read()? {
                let message: Value = serde_json::from_str(&text).unwrap();
                seen.push(format!(
                    "{} ms: id {}, method {}, error {}, reason {}",
                    started.elapsed().as_millis(),
                    message["id"],
                    message["method"],
                    message["error"]["message"],
                    message["params"]["reason"],
                ));
                return Ok(message);
            }
        }
    };
    let mut next = |socket: &mut Socket, waiting: &str| -> Value {
        read(socket, &mut seen).unwrap_or_else(|error| {
            let failed = started.elapsed().as_millis();
            let processes = crash_processes();
            // Tell a late message from one that never comes.
            while started.elapsed() < Duration::from_secs(40) && read(socket, &mut seen).is_ok() {}
            let after = crash_processes();
            panic!(
                "no {waiting} after {failed} ms: {error}\n{}\n\
                 --- then\n{processes}\n--- after {} ms\n{after}",
                seen.join("\n"),
                started.elapsed().as_millis(),
            );
        })
    };
    let attach = serde_json::json!({"id": 1, "method": "Target.attachToTarget",
        "params": {"targetId": target, "flatten": true}});
    socket.send(Message::text(attach.to_string())).unwrap();
    let session = loop {
        let message = next(&mut socket, "reply to the attach call");
        if message["id"] == 1 {
            break message["result"]["sessionId"].clone();
        }
    };
    for (id, method) in [(2, "Inspector.enable"), (3, "Page.crash")] {
        let call = serde_json::json!({"id": id, "method": method, "sessionId": session});
        socket.send(Message::text(call.to_string())).unwrap();
    }
    while next(&mut socket, "crash event")["method"] != "Inspector.targetCrashed" {}
}

#[test]
fn a_crashed_tab_is_reported_and_a_url_recovers_it() {
    let guard = Guard::new("crash");
    if !browser_available(&guard) {
        return;
    }
    let one = guard.write("one.html", "<!doctype html><title>One</title><p>one");
    let two = guard.write("two.html", "<!doctype html><title>Two</title><p>two");
    guard.ok(&[&one, "--timeout", "60"]);
    guard.ok(&["--tab", "side", &two]);
    let state = guard.state();
    for (flags, target, url, title) in [
        (&[][..], &state["target"], &one, "One · "),
        (&["--tab", "side"], &state["tabs"]["side"], &two, "Two · "),
    ] {
        crash(&guard, target.as_str().unwrap());
        let started = Instant::now();
        let (code, text) = guard.session(&[flags, &["--timeout", "60"]].concat());
        assert_eq!(code, 1, "{text}");
        assert!(
            text.contains("the page crashed: give a URL to load it again"),
            "{text}"
        );
        assert!(started.elapsed() < Duration::from_secs(30), "{text}");
        let tabs = guard.ok(&["--tabs"]);
        assert!(header(&tabs).ends_with(": 2 tabs"), "{tabs}");
        assert!(tabs.contains("default · One · "), "{tabs}");
        assert!(tabs.contains("side · Two · "), "{tabs}");
        let out = guard.ok(&[flags, &[url.as_str(), "--console", "--text"]].concat());
        assert!(header(&out).starts_with(title), "{out}");
        assert!(out.contains("--- console: 0 ---"), "{out}");
        // The tab itself was recovered, so later calls find the page there.
        assert_eq!(guard.state(), state);
        assert!(header(&guard.ok(flags)).starts_with(title));
    }
    // A crashed tab can be closed, too.
    crash(&guard, state["tabs"]["side"].as_str().unwrap());
    assert!(guard.ok(&["--close-tab", "side"]).contains("closed"));

    // A crash during a call ends it at once; `--wait` keeps the call busy.
    guard.ok(&[&one]);
    let started = Instant::now();
    std::thread::scope(|scope| {
        let call = scope.spawn(|| guard.session(&["--wait", "50000", "--timeout", "60"]));
        std::thread::sleep(Duration::from_secs(3));
        crash(&guard, state["target"].as_str().unwrap());
        let (code, text) = call.join().unwrap();
        assert_eq!(code, 1, "{text}");
        assert!(text.contains("the page crashed"), "{text}");
    });
    assert!(started.elapsed() < Duration::from_secs(40));
    guard.finish();
}

#[test]
fn session_evidence_uses_the_current_tab_and_keeps_existing_files() {
    let guard = Guard::new("evidence");
    if !browser_available(&guard) {
        return;
    }
    let server = Server::start();
    let url = format!("http://{}/evidence", server.host);
    guard.ok(&[&url]);
    let text = guard.ok(&[
        "--click-role",
        "button=Inspect",
        "--wait-for",
        "#ready",
        "--evidence",
        "evidence.png",
        "--size",
        "640x400",
    ]);
    assert!(
        text.contains("screenshot: evidence.png") && text.contains("Evidence ready"),
        "{text}"
    );
    assert!(
        text.contains("fixture action") && text.contains("GET 404 "),
        "{text}"
    );
    assert!(
        text.contains("/missing.css?key=…")
            && !text.contains("PRIVATE-QUERY")
            && !text.contains("GET 200 "),
        "{text}"
    );
    let png = fs::read(guard.dir.path().join("evidence.png")).unwrap();
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_eq!(&png[16..24], &[0, 0, 2, 128, 0, 0, 1, 144]);
    let (code, message) = guard.session(&[
        "--click-role",
        "button=Inspect",
        "--evidence",
        "evidence.png",
    ]);
    assert_ne!(code, 0, "{message}");
    assert!(message.contains("already exists"), "{message}");
    assert_eq!(
        fs::read(guard.dir.path().join("evidence.png")).unwrap(),
        png
    );
    assert!(guard
        .ok(&["--eval", "clicks"])
        .lines()
        .any(|line| line == "1"));
    let requests = server.requests.lock().unwrap();
    assert_eq!(
        requests
            .lines()
            .filter(|line| line.starts_with("GET /evidence "))
            .count(),
        1
    );
    drop(requests);
    guard.finish();
}
