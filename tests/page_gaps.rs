//! `page` and `shot` when something goes wrong: slow pages, failures after an action,
//! controls that open something native, misleading names, dialogs and very long times. In
//! a real browser; skipped without a Chromium-family browser. Tests run one at a time, as
//! in `page_features.rs`.
use std::{
    fs,
    io::{Read, Seek},
    process::{Child, Command, Output, Stdio},
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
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

    /// Exit code and stdout followed by stderr, of a call that must end within two minutes.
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
            // No dialog text, and nothing else the pages mark as secret, is ever shown.
            assert!(!text.contains("SECRET"), "{args:?}: {text}");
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
        let (code, text) = self.session(&[args, &["--timeout", "60"]].concat());
        assert_eq!(code, 0, "{args:?}: {text}");
        text
    }

    /// The result of `script` on the session's page, which must fit on one line.
    fn eval(&self, script: &str) -> String {
        last(&self.ok(&["--eval", script])).to_owned()
    }

    /// A page with `body`, and `log` with every mouse, `input` and `change` event.
    fn write(&self, name: &str, body: &str) -> String {
        let html = format!(
            "<!doctype html><meta charset=utf-8><title>{name}</title>
<script>
  const log = [];
  for (const type of ['mousedown', 'mouseup', 'click'])
    addEventListener(type, e => log.push(`${{type}}:${{e.composedPath()[0].id}}:${{e.isTrusted}}`), true);
  for (const type of ['input', 'change'])
    addEventListener(type, e => log.push(`${{type}}:${{e.target.id}}:${{e.target.value}}`));
</script>
{body}"
        );
        let path = self.dir.path().join(format!("{name}.html"));
        fs::write(&path, html).unwrap();
        let path = path.to_string_lossy().replace('\\', "/");
        if path.starts_with('/') {
            format!("file://{path}")
        } else {
            format!("file:///{path}")
        }
    }

    /// Close the session, which no page may prevent.
    fn finish(&self) {
        let (code, text) = self.session(&["--close"]);
        assert_eq!(code, 0, "{text}");
        assert!(text.contains(" closed"), "{text}");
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
fn stop(pid: u32) {
    let pid = pid.to_string();
    if cfg!(windows) {
        run_quietly(
            Command::new("taskkill").args(["/T", "/F", "/PID", &pid]),
            10,
        );
    } else {
        // The children first: without their parent they cannot be found.
        run_quietly(Command::new("pkill").args(["-9", "-P", &pid]), 10);
        run_quietly(Command::new("kill").args(["-9", &pid]), 10);
    }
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
        stop(child.id());
        ends_within(&mut child, 5);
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

fn last(text: &str) -> &str {
    text.lines().last().unwrap_or_default()
}

#[test]
fn errors_say_what_was_done_before_them() {
    let guard = Guard::new("done");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write(
        "done",
        "<button id=go>go</button>
<button id=slow onclick=\"for (const end = Date.now() + 9000; Date.now() < end;);\">slow</button>",
    );
    let log = "log.splice(0).join(' ')";
    guard.ok(&[&url]);

    // Its handler takes longer than the call, so nobody knows how the click ends.
    let (code, text) = guard.session(&["--click", "#slow", "--timeout", "6"]);
    assert_eq!(code, 1, "{text}");
    let sent = "--click #slow: timed out after 6s after its script was sent, which can still take effect: the page did not answer";
    assert!(text.contains(sent), "{text}");
    assert!(!text.contains("completed before"), "{text}");
    assert_eq!(guard.eval(log), "click:slow:false");

    // A first action that was done, and one that was not.
    let args = [
        "--real-click",
        "#go",
        "--fill",
        "#absent=SECRET",
        "--click",
        "#go",
    ];
    let (code, text) = guard.session(&[&args[..], &["--timeout", "6"]].concat());
    assert_eq!(code, 1, "{text}");
    let lines =
        "--fill #absent: no element matched within 6s\n1 of 3 actions completed before this error";
    assert!(text.contains(lines), "{text}");
    assert_eq!(
        guard.eval(log),
        "mousedown:go:true mouseup:go:true click:go:true"
    );

    // The wait after the last action, also as JSON.
    let args = ["--click", "#go", "--wait-for", "#absent", "--timeout", "5"];
    let (code, text) = guard.session(&[&args[..], &["--json"]].concat());
    assert_eq!(code, 1, "{text}");
    let lines = r"timed out after 5s while waiting for #absent (raise --timeout)\n1 of 1 action completed before this error";
    assert!(text.contains(lines), "{text}");
    guard.finish();
}

/// The browser shows these outside the page, where no input reaches them.
#[test]
fn real_clicks_open_no_native_lists_or_dialogs() {
    let guard = Guard::new("native");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write(
        "native",
        "<p><select id=menu><option>one<option>two</select> <label id=menu-label for=menu>menu</label></p>
<p><input type=file id=file></p>
<p><label><input type=file hidden><span id=file-label>choose</span></label></p>
<p><select id=list size=3><option>one<option>two<option>three</select></p>",
    );
    guard.ok(&[&url]);
    let list = "a native list, which bykit cannot use (use --select)";
    let file = "a file dialog, which bykit cannot use";
    for (selector, problem) in [
        ("#menu", list),
        ("#menu-label", list),
        ("#file", file),
        ("#file-label", file),
    ] {
        let (code, text) = guard.session(&["--real-click", selector, "--timeout", "30"]);
        assert_eq!(code, 1, "{text}");
        let message = format!("--real-click {selector}: a click would open {problem}");
        assert!(text.contains(&message), "{text}");
    }
    assert_eq!(guard.eval("log.length"), "0");
    // Moving the mouse there is fine, and so is a select that is shown as a list.
    guard.ok(&["--hover", "#menu", "--real-click", "#list"]);
    let chosen = "document.querySelector('#list').selectedIndex >= 0";
    assert_eq!(guard.eval(chosen), "true");
    guard.ok(&["--select", "#menu=two"]);
    assert_eq!(guard.eval("document.querySelector('#menu').value"), "two");
    guard.finish();
}

/// In a form and in the document, elements hide the properties that they are named after.
#[test]
fn elements_named_after_properties_do_not_mislead_real_input() {
    let guard = Guard::new("names");
    if !browser_available(&guard) {
        return;
    }
    let names = [
        "parentNode",
        "parentElement",
        "host",
        "shadowRoot",
        "assignedSlot",
        "matches",
        "closest",
        "localName",
        "classList",
        "getAttribute",
        "getRootNode",
        "getClientRects",
        "getBoundingClientRect",
        "scrollIntoView",
        "contains",
    ];
    let fields = names.map(|name| format!("<input type=hidden name={name}>"));
    let fields = fields.concat();
    let body = format!(
        "<style>
  .box {{ position: relative; width: 200px; height: 60px }}
  .box > * {{ position: absolute; inset: 0; width: 200px; height: 60px; margin: 0 }}
</style>
<form name=host></form><form name=elementFromPoint></form><form name=documentElement></form>
<div class=box><form id=form>{fields}<button type=button id=send>send</button></form></div>
<div class=box><button id=under>under</button><form id=veil>{fields}</form></div>
<div class=box><div id=zone>zone</div></div>"
    );
    let url = guard.write("names", &body);
    let log = "log.splice(0).join(' ')";
    guard.ok(&[&url, "--hover", "#form", "--real-click", "#send"]);
    let clicked = "mousedown:send:true mouseup:send:true click:send:true";
    assert_eq!(guard.eval(log), clicked);
    guard.ok(&["--real-click", "#form"]);
    assert!(guard.eval(log).starts_with("mousedown:"));

    let (code, text) = guard.session(&["--real-click", "#under", "--timeout", "30"]);
    assert_eq!(code, 1, "{text}");
    let covered = "--real-click #under: covered by form#veil";
    assert!(text.contains(covered), "{text}");
    let text = guard.ok(&["--drag", "#veil", "#zone", "--eval", log]);
    assert!(last(&text).starts_with("mousedown:veil:true"), "{text}");
    guard.finish();
}

#[test]
fn screenshots_dismiss_dialogs_and_report_them() {
    let guard = Guard::new("shot");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write("shot", "<p>shot</p><script>confirm('SECRET')</script>");
    let args = [
        "shot",
        &url,
        "--out",
        "a.png",
        "--size",
        "400x300",
        "--timeout",
        "60",
    ];
    let (code, text) = guard.run(&args);
    assert_eq!(code, 0, "{text}");
    let output = "a.png: 400×300 px\n--- dialogs: 1 ---\nconfirm: dismissed";
    assert_eq!(text.trim_end(), output);
    let (code, text) = guard.run(&[&args[..], &["--json", "--session", &guard.name]].concat());
    assert_eq!(code, 0, "{text}");
    let output = format!(
        r"a.png: 400×300 px\n--- dialogs: 1 ---\nconfirm: dismissed\nsession {} (new)",
        guard.name
    );
    assert!(text.contains(&output), "{text}");
    // Nothing is left that blocks the next call.
    assert_eq!(guard.eval("1 + 1"), "2");
    guard.finish();
}

#[test]
fn very_long_times_are_accepted() {
    let guard = Guard::new("times");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write("times", "<p>times</p>");
    let long = u64::MAX.to_string();
    for args in [
        &["page", &url, "--timeout", &long][..],
        &["shot", &url, "--out", "a.png", "--timeout", &long],
        &["page", &url, "--session", &guard.name, "--timeout", &long],
        &[
            "page",
            "--session",
            &guard.name,
            "--tabs",
            "--timeout",
            &long,
        ],
    ] {
        let (code, text) = guard.run(args);
        assert_eq!(code, 0, "{args:?}: {text}");
    }
    // A pause ends with the timeout.
    let (code, text) = guard.run(&["page", &url, "--wait", &long, "--timeout", "8"]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("timed out after 8s"), "{text}");
    guard.finish();
}
