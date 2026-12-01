//! `page --a11y` and `--click-role` with values that must stay hidden, and long or secret
//! console text. In a real browser; skipped without a Chromium-family browser. Tests run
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
            // Nothing that the pages mark as secret is ever shown.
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

/// The values that the browser gives in plain: of fields that CSS masks, and of a password
/// field that is shown as text. The disabled one with `role=none` is not in the tree, but
/// the text in it is.
const FIELDS: &str = r#"
<style>.mask { -webkit-text-security: disc }</style>
<label id=label><input type=checkbox> Remember <input class=mask value="SECRET one"></label>
<input role=none disabled autocomplete=current-password value="SECRET-two">
<div id=open></div>
<span id=far><input class=mask value="SECRET-three"></span>
<button id=near aria-labelledby="word far">x</button><i id=word>Send</i>
<p>Normal text</p>
<button onclick="document.title = 'clicked'">Go on</button>
<script>
  document.querySelector('#open').attachShadow({ mode: 'open' }).innerHTML =
    '<input role=none disabled autocomplete=new-password value="SECRET-four">';
</script>"#;

#[test]
fn names_and_ignored_fields_show_no_secret_values() {
    let guard = Guard::new("hidden");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write("hidden", FIELDS);
    // `run` checks that no output has a secret.
    let text = guard.ok(&[&url, "--a11y"]);
    for shown in [
        r#"checkbox "Remember •••"#,
        r#"StaticText "Normal text""#,
        r#"button "Go on""#,
    ] {
        assert!(text.contains(shown), "{shown}: {text}");
    }
    // The field that the name repeats is not in this part of the tree.
    let text = guard.ok(&["--a11y=#near"]);
    assert!(text.contains(r#"button "Send •••"#), "{text}");
    guard.ok(&["--a11y=#label"]);
    guard.ok(&["--a11y=#open"]);

    let text = guard.ok(&["--click-role", "button=Go on", "--eval", "document.title"]);
    assert!(text.trim_end().ends_with("\nclicked"), "{text}");
    guard.finish();
}

#[test]
fn numeric_password_in_a_closed_shadow_root_is_hidden() {
    let guard = Guard::new("numeric-password");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write(
        "numeric-password",
        r#"<div id=host></div><input type=number aria-label="Ordinary amount" value=42>
<script>
  document.querySelector('#host').attachShadow({ mode: 'closed' }).innerHTML =
    '<input type=number autocomplete=current-password aria-label="PIN" value=91726384>';
</script>"#,
    );
    let text = guard.ok(&[&url, "--a11y"]);
    assert!(text.contains(r#"spinbutton "PIN" value hidden"#), "{text}");
    assert!(!text.contains("91726384"), "{text}");
    assert!(
        text.contains(r#"spinbutton "Ordinary amount" value=42"#),
        "{text}"
    );
    guard.finish();
}

#[test]
fn long_console_text_shows_its_start_without_secrets() {
    let guard = Guard::new("long");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write(
        "long",
        "<script>
  const jwt = [{ alg: 'none' }, { sub: 'SECRET' }]
    .map(part => btoa(JSON.stringify(part)).replace(/=/g, '')).join('.') + '.sig';
  console.log('token ' + jwt + ' end');
  console.log('GitHub token ghp_' + 'SECRET'.repeat(6) + ', done');
  console.error('request failed ' + 'x '.repeat(2030) + 'http://u:SECRET '.repeat(9) + 'SECRET@h/');
  console.log('y'.repeat(5000));
  console.log('z'.repeat(17 * 1024 * 1024));
</script>",
    );
    let text = guard.ok(&[&url, "--console", "--network"]);
    for shown in [
        "\nlog: token … end (",
        "\nlog: GitHub token …, done (",
        "\nerror: request failed x x x ",
        "\nlog: (5000 characters, too long to redact) (",
        "\nlog: (17825792 characters, too long to redact) (",
    ] {
        assert!(text.contains(shown), "{shown}: {text}");
    }
    assert!(!text.contains("eyJ"), "{text}");
    guard.finish();
}
