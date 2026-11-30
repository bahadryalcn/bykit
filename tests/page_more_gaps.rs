//! `page` actions and dialogs that open around their input, and `--drag` on a page that
//! does not answer. In a real browser; skipped without a Chromium-family browser. Tests run
//! one at a time, as in `page_features.rs`.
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
            // No dialog text is ever shown.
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

    fn write(&self, name: &str, body: &str) -> String {
        let html = format!("<!doctype html><meta charset=utf-8><title>{name}</title>\n{body}");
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

/// Logs every mouse and key event. `?press=MS` and `?keydown=MS` open a dialog that long
/// after the event, or in its handler if there is no number.
const INPUT: &str = r#"
<button id=go>go</button>
<script>
  const log = [];
  for (const type of ['mousedown', 'mouseup', 'click', 'keydown', 'keyup'])
    addEventListener(type, () => log.push(type), true);
  const query = new URLSearchParams(location.search);
  for (const type of ['mousedown', 'keydown']) {
    const delay = query.get(type);
    if (delay !== null) addEventListener(type, () => {
      if (delay === '') alert('SECRET');
      else setTimeout(() => alert('SECRET'), Number(delay));
    });
  }
</script>"#;

/// A dialog that opens at any time must not turn lost input into a success, and must not
/// repeat any input. Which of the two results it is depends on the time.
#[test]
fn input_around_a_dialog_is_complete_or_an_error() {
    let guard = Guard::new("around");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write("input", INPUT);
    for (event, action, value, all) in [
        // It is up to the browser whether a click follows.
        ("mousedown", "--real-click", "#go", "mousedown mouseup"),
        ("keydown", "--press", "k", "keydown keyup"),
    ] {
        for delay in ["0", "2", "5"] {
            let url = format!("{url}?{event}={delay}");
            // Each call has its own browser. The wait lets the page handle late input.
            let args = ["page", &url, action, value, "--wait", "500"];
            let more = ["--eval", "log.join(' ')", "--timeout", "60"];
            let (code, text) = guard.run(&[&args[..], &more].concat());
            if code == 0 {
                let events = last(&text);
                assert_eq!(events.trim_end_matches(" click"), all, "{delay}: {text}");
            } else {
                assert_eq!(code, 1, "{delay}: {text}");
                let problem = "a dialog (alert) was open, so the page may have ignored the input";
                assert!(text.contains(problem), "{delay}: {text}");
            }
            assert!(text.contains("alert: dismissed"), "{delay}: {text}");
        }
    }
}

/// The key that opens a dialog is released after it was closed.
#[test]
fn a_key_that_opens_a_dialog_is_released_once() {
    let guard = Guard::new("key");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write("input", INPUT) + "?keydown";
    let text = guard.ok(&[
        &url,
        "--press",
        "Escape",
        "--wait",
        "500",
        "--eval",
        "log.join(' ')",
    ]);
    assert!(
        text.contains("\n--- dialogs: 1 ---\nalert: dismissed\n"),
        "{text}"
    );
    assert_eq!(last(&text), "keydown keyup");
    guard.finish();
}

/// The elements exist, but the page is busy before the first check.
#[test]
fn a_drag_on_a_busy_page_does_not_say_that_nothing_matched() {
    let guard = Guard::new("busy");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write(
        "busy",
        "<button id=go onclick=\"setTimeout(() => { for (const end = Date.now() + 20000; \
         Date.now() < end;); })\">go</button><p id=to>to</p>",
    );
    guard.ok(&[&url]);
    let args = ["--click", "#go", "--drag", "#go", "#to", "--timeout", "8"];
    let (code, text) = guard.session(&args);
    assert_eq!(code, 1, "{text}");
    let lines = "--drag #go #to: timed out after 8s: the page did not answer (raise --timeout)\n\
                 1 of 2 actions completed before this error";
    assert!(text.contains(lines), "{text}");
    guard.finish();
}
