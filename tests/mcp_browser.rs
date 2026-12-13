//! `bykit mcp --browser`: the opt-in `bykit_page` tool. Input checks run without a
//! browser; the session tests skip without a Chromium-family browser (unless
//! `BYKIT_REQUIRE_BROWSER` is set). Every test uses its own state dir, and closes what it
//! starts, also when it fails.
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Seek, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    time::{Duration, Instant},
};
use tempfile::{tempdir, tempfile};

const FORM: &str = r#"<!doctype html><meta charset=utf-8><title>Fixture</title>
<p>outside text</p>
<main>
<input id=q aria-label=Query>
<button id=go onclick="this.textContent='Sent';document.querySelector('#out').textContent='Done '+q.value">Go</button>
<p id=out></p>
</main>"#;

fn bykit(state: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_bykit"));
    command
        .env("LOCALAPPDATA", state)
        .env("XDG_STATE_HOME", state)
        .env("APPDATA", state.join("config"))
        .env("XDG_CONFIG_HOME", state.join("config"))
        .env("BYKIT_STATS", "off")
        .env_remove("BYKIT_SESSION_IDLE");
    command
}

fn sessions_dir(state: &Path) -> PathBuf {
    state.join("bykit").join("sessions")
}

/// The internal names of the sessions a `--browser` server made in this state dir:
/// `mcp-` + 11 random characters + `-NAME`.
fn mcp_sessions(state: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(sessions_dir(state))
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| {
            let bytes = name.as_bytes();
            name.starts_with("mcp-")
                && bytes.len() > 16
                && bytes[15] == b'-'
                && bytes[4..15]
                    .iter()
                    .all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(b))
        })
        .collect();
    names.sort();
    names
}

/// Output of a short command, through files: a browser left running could hold a pipe.
fn run_quietly(mut command: Command, seconds: u64) -> String {
    let (mut out, mut err) = (tempfile().unwrap(), tempfile().unwrap());
    let mut child = command
        .stdin(Stdio::null())
        .stdout(out.try_clone().unwrap())
        .stderr(err.try_clone().unwrap())
        .spawn()
        .unwrap();
    let limit = Instant::now() + Duration::from_secs(seconds);
    while matches!(child.try_wait(), Ok(None)) {
        if Instant::now() >= limit {
            let _ = child.kill();
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.wait();
    let mut text = String::new();
    for file in [&mut out, &mut err] {
        file.rewind().unwrap();
        file.read_to_string(&mut text).unwrap();
    }
    text
}

fn browser_available() -> bool {
    let probe = tempdir().unwrap();
    let mut command = bykit(probe.path());
    command.args([
        "page",
        "file:///nonexistent-bykit-probe.html",
        "--timeout",
        "1",
    ]);
    let available = !run_quietly(command, 60).contains("no Chromium-family browser found");
    assert!(
        available || std::env::var_os("BYKIT_REQUIRE_BROWSER").is_none(),
        "BYKIT_REQUIRE_BROWSER is set but no Chromium-family browser was found"
    );
    available
}

/// One session test at a time: several browsers starting at once can push calls past
/// their timeouts on a small machine.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A `bykit mcp` server over stdio. Dropping it closes stdin, so the server closes its
/// sessions, and stops it if it does not end in time.
struct Client {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    next: u64,
}

impl Client {
    fn start(state: &Path, args: &[&str]) -> Self {
        let mut child = bykit(state)
            .arg("mcp")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut client = Self {
            child,
            input,
            output,
            next: 0,
        };
        let init = client.request("initialize", json!({"protocolVersion": "2025-11-25"}));
        assert!(init["result"]["instructions"].is_string(), "{init}");
        client
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let message =
            json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        let input = self.input.as_mut().unwrap();
        writeln!(input, "{message}").unwrap();
        input.flush().unwrap();
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let reply: Value = serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"));
        assert_eq!(reply["id"], self.next, "{reply}");
        reply
    }

    fn tool_names(&mut self) -> Vec<String> {
        let listed = self.request("tools/list", json!({}));
        listed["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect()
    }

    /// `(isError, text)` of a `bykit_page` call.
    fn page(&mut self, arguments: Value) -> (bool, String) {
        let reply = self.request(
            "tools/call",
            json!({"name": "bykit_page", "arguments": arguments}),
        );
        let result = &reply["result"];
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("{reply}"))
            .to_owned();
        (result["isError"].as_bool().unwrap(), text)
    }

    /// Text of a call that must succeed.
    fn ok(&mut self, arguments: Value) -> String {
        let (error, text) = self.page(arguments.clone());
        assert!(!error, "{arguments}: {text}");
        text
    }

    /// Close stdin and wait for the server to end; whether it did within `seconds`.
    fn finish(&mut self, seconds: u64) -> bool {
        self.input.take();
        let limit = Instant::now() + Duration::from_secs(seconds);
        while matches!(self.child.try_wait(), Ok(None)) {
            if Instant::now() >= limit {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        true
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        if !self.finish(90) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

/// A local web server for the fixtures: `/many` has very many buttons, anything else is
/// the form. Each connection gets its own thread, so a browser's idle preconnect cannot
/// block the next request.
fn serve_fixtures() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            std::thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                let mut request = Vec::new();
                let mut buffer = [0; 1024];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    match stream.read(&mut buffer) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => request.extend_from_slice(&buffer[..n]),
                    }
                }
                let request = String::from_utf8_lossy(&request);
                let path = request.split_whitespace().nth(1).unwrap_or("/");
                let body = if path.starts_with("/many") {
                    let buttons: String = (0..1500)
                        .map(|i| format!("<button>Button number {i}</button>\n"))
                        .collect();
                    format!("<!doctype html><title>Many</title><main>{buttons}</main>")
                } else if path.starts_with("/favicon") {
                    String::new()
                } else {
                    FORM.to_owned()
                };
                let status = if path.starts_with("/favicon") {
                    "404 Not Found"
                } else {
                    "200 OK"
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            });
        }
    });
    format!("http://{address}")
}

#[test]
fn browser_cannot_be_combined_with_batch_only() {
    let state = tempdir().unwrap();
    let output = bykit(state.path())
        .args(["mcp", "--browser", "--batch-only"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--batch-only") || stderr.contains("--browser"),
        "{stderr}"
    );
}

#[test]
fn page_tool_is_opt_in_and_wrong_input_starts_nothing() {
    let state = tempdir().unwrap();
    let mut plain = Client::start(state.path(), &[]);
    let names = plain.tool_names();
    assert!(!names.iter().any(|name| name == "bykit_page"), "{names:?}");
    let refused = plain.request(
        "tools/call",
        json!({"name": "bykit_page", "arguments": {"url": "http://127.0.0.1:9/"}}),
    );
    assert_eq!(refused["error"]["code"], -32602, "{refused}");
    assert!(plain.finish(30));

    let mut client = Client::start(state.path(), &["--browser"]);
    let with_browser = client.tool_names();
    assert_eq!(with_browser.len(), names.len() + 1);
    assert!(with_browser.iter().any(|name| name == "bykit_page"));
    for (arguments, message) in [
        (
            json!({"url": "file:///C:/secret.txt?token=TOPSECRET"}),
            "url: expected an http(s) URL",
        ),
        (json!({"url": "javascript:alert('TOPSECRET')"}), "http(s)"),
        (json!({"url": "data:text/html,TOPSECRET"}), "http(s)"),
        (
            json!({"url": "http://127.0.0.1:9/", "session": "../escape"}),
            "session: use 1-16",
        ),
        (
            json!({"url": "http://127.0.0.1:9/", "actions": [{"eval": "document.cookie"}]}),
            "not available",
        ),
        (
            json!({"url": "http://127.0.0.1:9/", "actions": [{"goto": "file:///TOPSECRET"}]}),
            "expected an http(s) URL",
        ),
        (
            json!({"url": "http://127.0.0.1:9/", "actions": [{"click": "#a", "fill": "#b=c"}]}),
            "Invalid argument: actions",
        ),
        (
            json!({"url": "http://127.0.0.1:9/", "actions": "click #a"}),
            "Invalid argument: actions",
        ),
        (
            json!({"url": "http://127.0.0.1:9/", "output": "html"}),
            "Invalid argument: output",
        ),
        (
            json!({"url": "http://127.0.0.1:9/", "timeout": 61}),
            "Invalid argument: timeout",
        ),
        (
            json!({"url": "http://127.0.0.1:9/", "page": 2}),
            "Unknown argument: page",
        ),
        (
            json!({"url": "http://127.0.0.1:9/", "eval": "1"}),
            "Unknown argument: eval",
        ),
        (
            json!({"close": true, "url": "http://127.0.0.1:9/"}),
            "close takes only",
        ),
        (
            json!({"actions": [{"click": "#a"}]}),
            "session default has no page yet",
        ),
    ] {
        let (error, text) = client.page(arguments.clone());
        assert!(error, "{arguments}: {text}");
        assert!(text.contains(message), "{arguments}: {text}");
        assert!(!text.contains("TOPSECRET"), "{arguments}: {text}");
    }
    let (error, text) = client.page(json!({"close": true}));
    assert!(!error && text == "session default: not running", "{text}");
    assert!(client.finish(30));
    // Nothing reached a browser or the session state.
    assert!(!sessions_dir(state.path()).exists());
}

#[test]
fn browser_returns_the_last_control_without_an_explicit_budget() {
    if !browser_available() {
        return;
    }
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let state = tempdir().unwrap();
    let base = serve_fixtures();
    let mut client = Client::start(state.path(), &["--browser"]);
    let many = client.ok(json!({"url": format!("{base}/many"), "output": "interactive"}));
    assert!(many.chars().count() > 4000 && many.contains("Button number 1499"));
    assert!(client.finish(90));
}

#[test]
fn drives_an_isolated_session_in_process_and_closes_it() {
    if !browser_available() {
        return;
    }
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let state = tempdir().unwrap();
    let base = serve_fixtures();

    // A command-line session with the default name must survive the MCP server.
    let cli = CliSession::start(state.path(), "default", &format!("{base}/cli"));

    let mut client = Client::start(state.path(), &["--browser", "--budget", "4000"]);
    // First call: full snapshot of the controls inside the scope, with @refs.
    let first =
        client.ok(json!({"url": format!("{base}/form?token=TOPSECRET#frag"), "scope": "main"}));
    let made = mcp_sessions(state.path());
    let [internal_default] = made.as_slice() else {
        panic!("{made:?}")
    };
    assert!(internal_default.ends_with("-default"), "{made:?}");
    let prefix = internal_default.trim_end_matches("default").to_owned();
    let internal = move |name: &str| format!("{prefix}{name}");
    let default_dir = sessions_dir(state.path()).join(internal("default"));
    let other_dir = sessions_dir(state.path()).join(internal("other"));
    let head = first.lines().next().unwrap();
    assert!(head.starts_with("Fixture · http://127.0.0.1:"), "{first}");
    assert!(head.contains("session default"), "{first}");
    assert!(
        !first.contains("TOPSECRET") && !first.contains("frag"),
        "{first}"
    );
    assert!(!first.contains(&internal("default")), "{first}");
    assert!(first.contains("(full snapshot)"), "{first}");
    assert!(
        first.contains("Query") && !first.contains("outside text"),
        "{first}"
    );
    assert!(default_dir.join("session.json").is_file());

    // Ordered steps with a wait and an assertion; then only what changed.
    let changed = client.ok(json!({
        "actions": [
            {"fill": "#q=abc"},
            {"click": "#go"},
            {"wait_text": "Done abc"},
            {"expect": "text=Done abc"}
        ],
        "wait_for": "#out",
        "scope": "main",
        "timeout": 20
    }));
    assert!(changed.contains("Sent"), "{changed}");
    assert!(!changed.contains("(full snapshot)"), "{changed}");
    let text = client.ok(json!({"output": "text", "scope": "#out"}));
    assert!(text.contains("Done abc"), "{text}");

    // A URL loads a new page, so refs of the last snapshot cannot apply: refused before
    // anything is loaded.
    let (error, refused) = client.page(json!({
        "url": format!("{base}/many"),
        "actions": [{"click_ref": "@1"}]
    }));
    assert!(error && refused.contains("leave out url"), "{refused}");
    let still = client.ok(json!({"output": "text", "scope": "#out"}));
    assert!(still.contains("Done abc"), "{still}");

    // A failing assertion is a tool error that names neither the internal session nor
    // anything but the client's session name.
    let (error, failure) =
        client.page(json!({"actions": [{"expect": "text=Never there"}], "timeout": 2}));
    assert!(error, "{failure}");
    assert!(!failure.contains(&internal("default")), "{failure}");

    let summary = client.ok(json!({"output": "summary"}));
    assert!(summary.starts_with("Fixture · "), "{summary}");

    // A big page is bounded to the budget with a note, never paged.
    let many = client.ok(json!({"url": format!("{base}/many"), "output": "interactive"}));
    assert!(
        many.chars().count() <= 4000,
        "{} chars",
        many.chars().count()
    );
    assert!(
        many.ends_with("more lines; narrow with scope or output)"),
        "{many}"
    );

    // Sessions are separate browsers; close ends one at once.
    let other =
        client.ok(json!({"session": "other", "url": format!("{base}/form"), "output": "summary"}));
    assert!(other.contains("session other"), "{other}");
    assert!(other_dir.join("session.json").is_file());

    // Unix only: a browser that dies while the server runs must be reaped by the server.
    // A zombie keeps its pid, start time and process group, so it would look like a
    // running browser that cannot be stopped. The next call starts a new one.
    #[cfg(unix)]
    {
        let crashed = recorded_pid(&other_dir);
        kill_browser_group(crashed);
        assert!(
            gone(crashed),
            "browser {crashed} was not reaped by the server"
        );
        let restarted = client
            .ok(json!({"session": "other", "url": format!("{base}/form"), "output": "summary"}));
        assert!(restarted.contains("session other (new)"), "{restarted}");
        assert_ne!(recorded_pid(&other_dir), crashed);
    }

    #[cfg(unix)]
    let default_pid = recorded_pid(&default_dir);
    let closed = client.ok(json!({"close": true}));
    assert_eq!(closed, "session default closed");
    assert!(!default_dir.join("session.json").exists());
    // Unix only: closed and reaped while the server keeps running.
    #[cfg(unix)]
    {
        assert!(
            gone(default_pid),
            "browser {default_pid} was not reaped by the server"
        );
    }

    // Closing stdin ends the server, which closes the sessions it still has.
    assert!(client.finish(90), "the server did not end");
    assert!(!other_dir.join("session.json").exists());

    // The command-line session was never touched.
    let tabs = cli.page(&["--tabs"]);
    assert!(tabs.contains("session default: 1 tab"), "{tabs}");
}

#[cfg(unix)]
fn recorded_pid(dir: &Path) -> u32 {
    let state: Value =
        serde_json::from_slice(&fs::read(dir.join("session.json")).unwrap()).unwrap();
    u32::try_from(state["pid"].as_u64().unwrap()).unwrap()
}

/// Stop a session browser as a crash would: its whole process group. Only a real pid that
/// leads its own group is signalled, so the test can never reach another group.
#[cfg(unix)]
fn kill_browser_group(pid: u32) {
    let raw = i32::try_from(pid).unwrap();
    assert!(raw > 1, "recorded browser pid {pid}");
    // SAFETY: getpgid(2) only queries the process.
    let group = unsafe { libc::getpgid(raw) };
    assert_eq!(
        group,
        raw,
        "browser {pid} does not lead its own process group: {}",
        std::io::Error::last_os_error()
    );
    // SAFETY: kill(2) only sends a signal, to the group the browser leads (checked above).
    let sent = unsafe { libc::kill(-raw, libc::SIGKILL) };
    assert_eq!(sent, 0, "{}", std::io::Error::last_os_error());
}

/// Whether `pid` is gone within 10 seconds. A zombie still answers signal 0, so only a
/// reaped process counts.
#[cfg(unix)]
fn gone(pid: u32) -> bool {
    let raw = i32::try_from(pid).unwrap();
    assert!(raw > 1, "recorded browser pid {pid}");
    let limit = Instant::now() + Duration::from_secs(10);
    loop {
        // SAFETY: signal 0 only checks that the process exists.
        if unsafe { libc::kill(raw, 0) } != 0
            && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
        {
            return true;
        }
        if Instant::now() >= limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A `page --session` started on the command line; closed on drop.
struct CliSession {
    state: PathBuf,
    name: String,
}

impl CliSession {
    fn start(state: &Path, name: &str, url: &str) -> Self {
        let session = Self {
            state: state.to_owned(),
            name: name.to_owned(),
        };
        let started = session.page(&[url]);
        assert!(started.contains(&format!("session {name}")), "{started}");
        session
    }

    fn page(&self, args: &[&str]) -> String {
        let mut command = bykit(&self.state);
        command.args(["page", "--session", &self.name]).args(args);
        run_quietly(command, 90)
    }
}

impl Drop for CliSession {
    fn drop(&mut self) {
        self.page(&["--close"]);
    }
}

#[test]
fn ending_the_server_without_close_leaves_no_browser() {
    if !browser_available() {
        return;
    }
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let state = tempdir().unwrap();
    let base = serve_fixtures();
    let mut client = Client::start(state.path(), &["--browser"]);
    client.ok(json!({"url": format!("{base}/form"), "output": "summary"}));
    let made = mcp_sessions(state.path());
    let [name] = made.as_slice() else {
        panic!("{made:?}")
    };
    let dir = sessions_dir(state.path()).join(name);
    let recorded: Value =
        serde_json::from_slice(&fs::read(dir.join("session.json")).unwrap()).unwrap();
    assert!(recorded["pid"].as_u64().is_some());
    assert!(client.finish(90), "the server did not end");
    // Closed with its state: only the lock file stays.
    let left: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(left, ["lock"]);
}
