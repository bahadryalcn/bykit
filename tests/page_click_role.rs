//! `page --click-role` in a real browser; skipped without a Chromium-family browser. Tests
//! run one at a time, as in `page_features.rs`.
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

    /// A page with `body`, whose handlers add to `log` with `say`.
    fn write(&self, name: &str, body: &str) -> String {
        let html = format!(
            "<!doctype html><meta charset=utf-8><title>{name}</title>
<script>
  const log = [];
  const say = text => log.push(text);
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

#[test]
fn argument_errors_need_no_browser() {
    let guard = Guard::new("role-args");
    let shortened = format!("button={}…", "x".repeat(120));
    for (value, message) in [
        ("button", "--click-role expects ROLE=NAME"),
        ("=Save", "with the role as one word"),
        ("button \"a=b\"", "with the role as one word"),
        ("button=\"Save", "a quoted name must be exactly"),
        ("button=Pin •••", "the name has a masked part"),
        (shortened.as_str(), "the name was shortened by --a11y"),
    ] {
        let (code, text) = guard.run(&["page", "http://127.0.0.1:1/", "--click-role", value]);
        assert_eq!(code, 2, "{value}: {text}");
        assert!(text.contains(message), "{value}: {text}");
    }
    for manage in [&["--close"][..], &["--tabs"], &["--close-tab", "t"]] {
        let (code, text) = guard.session(&[manage, &["--click-role", "button=a"]].concat());
        assert_eq!(code, 2, "{manage:?}: {text}");
        assert!(text.contains("cannot be used with"), "{text}");
    }
}

const PAGE: &str = r#"
<button id=save onclick="say('save ' + (document.activeElement === this))">  Save
  it </button>
<button onclick="say('longer')">Save it now</button>
<button style="display: none" onclick="say('hidden')">Save it</button>
<button style="visibility: hidden" onclick="say('invisible')">Save it</button>
<button onclick="say('quoted')">Say "a=b"</button>
<button onclick="say('off')" disabled>Off</button>
<button onclick="say(confirm('SECRET'))">Ask</button>
<button onclick="setTimeout(add, 500)">Later</button>
<div role=dialog aria-label=Settings><button id=one class=x>Twice</button></div>
<div role=dialog aria-label=Account><button class="two x" disabled>Twice</button></div>
<p>Only text</p>
<label>Password <input type=password value=SECRET></label>
<div id=open></div><div id=closed></div>
<svg width=100 height=50><rect id=bar role=button aria-label=Bar width=40 height=30
  onclick="say('bar ' + (this === document.elementFromPoint(event.clientX, event.clientY)))" /></svg>
<iframe title=Frame srcdoc="<button>Framed</button>"></iframe>
<script>
  for (const mode of ['open', 'closed']) {
    const root = document.querySelector('#' + mode).attachShadow({ mode });
    root.innerHTML = `<button>In ${mode}</button>`;
    root.firstChild.onclick = () => say(mode);
  }
  function add() {
    const button = document.createElement('button');
    button.textContent = 'Added';
    button.onclick = () => say('added');
    document.body.append(button);
  }
</script>"#;

#[test]
fn the_only_element_with_the_role_and_name_is_clicked() {
    let guard = Guard::new("role");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write("roles", PAGE);
    let text = guard.ok(&[
        &url,
        "--click-role",
        "button=Save it",
        // The name as it is printed.
        r#"--click-role=button="Say \"a=b\"""#,
        // Like `--click`, this does nothing to a disabled button.
        "--click-role",
        "button=Off",
        "--click-role",
        "button=In open",
        "--click-role",
        "button=In closed",
        "--click-role",
        "button=Later",
        "--click-role",
        "button=Added",
        "--eval",
        "log.join()",
    ]);
    assert_eq!(last(&text), "save true,quoted,open,closed,added", "{text}");

    // An SVG element has no click() of its own.
    let text = guard.ok(&[
        "--click",
        "#bar",
        "--click-role",
        "button=Bar",
        "--eval",
        "log.slice(-2).join()",
    ]);
    assert_eq!(last(&text), "bar true,bar true", "{text}");

    for (flags, outcome, result) in [
        (&[][..], "dismissed", "false"),
        (&["--dialog", "accept"], "accepted", "true"),
    ] {
        let args = ["--click-role", "button=Ask", "--eval", "log.at(-1)"];
        let text = guard.ok(&[&args[..], flags].concat());
        assert!(text.contains(&format!("\nconfirm: {outcome}\n")), "{text}");
        assert_eq!(last(&text), result, "{text}");
    }
    guard.finish();
}

#[test]
fn nothing_else_is_clicked() {
    let guard = Guard::new("role-errors");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write("roles", PAGE);
    guard.ok(&[&url]);
    for (target, problem) in [
        (
            "button=Twice",
            "2 matches, nothing was clicked (use --click CSS)\n  \
             button#one, in dialog \"Settings\"\n  \
             button.two disabled, in dialog \"Account\"\n",
        ),
        (
            "StaticText=Only text",
            "the match is not an element (use --click CSS)\n",
        ),
    ] {
        let (code, text) = guard.session(&["--click-role", target, "--timeout", "60"]);
        assert_eq!(code, 1, "{text}");
        let expected = format!("--click-role {target}: {problem}");
        assert!(text.contains(&expected), "{text}");
    }

    // Part of a name, another case, and what is in an iframe.
    for target in ["button=Save", "button=save it", "button=Framed"] {
        let (code, text) = guard.session(&["--click-role", target, "--timeout", "6"]);
        assert_eq!(code, 1, "{text}");
        let problem = format!("--click-role {target}: no element matched within 6s");
        assert!(text.contains(&problem), "{text}");
        // The page did answer.
        assert!(!text.contains("did not answer"), "{text}");
    }
    assert_eq!(guard.eval("log.length"), "0");
    guard.finish();
}
