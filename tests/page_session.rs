//! `page --session`: a detached browser kept between calls. Browser tests skip without a
//! Chromium-family browser. Every test uses its own state dir and session name and closes
//! what it starts, also when it fails (`Guard`).
use std::{
    fs,
    io::{Read, Seek},
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};
use tempfile::{tempdir, tempfile, TempDir};

const PAGE: &str = r#"<!doctype html><meta charset=utf-8><title>Session fixture</title>
<button id=go onclick="window.hits=(window.hits||0)+1;console.log('hit',window.hits)">go</button>
<p id=msg>hello</p>"#;

fn bykit(state: &Path) -> Command {
    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("bykit"));
    command
        .env("LOCALAPPDATA", state)
        .env("XDG_STATE_HOME", state)
        .env("APPDATA", state.join("config"))
        .env("XDG_CONFIG_HOME", state.join("config"))
        .env("BYKIT_STATS", "off")
        .env_remove("BYKIT_SESSION_IDLE");
    command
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
/// and its reader would never end.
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

/// Exit code, stdout followed by stderr, and how long it took.
fn result(output: Output, start: Instant) -> (i32, String, Duration) {
    (
        output.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
        start.elapsed(),
    )
}

/// Run a call that must end within a minute.
fn run_to_end(mut command: Command) -> (i32, String, Duration) {
    let start = Instant::now();
    let output = output_within(&mut command, 60);
    result(
        output.unwrap_or_else(|| panic!("{command:?} did not end")),
        start,
    )
}

/// `run_to_end` with pipes, for calls that start a browser: the pipes must be closed within
/// the time, too, which an inherited pipe would prevent. Then the call is stopped, and the
/// readers end when `Guard` closes the browser.
fn run_piped(mut command: Command) -> (i32, String, Duration) {
    let start = Instant::now();
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let pipes: [Box<dyn Read + Send>; 2] = [
        Box::new(child.stdout.take().unwrap()),
        Box::new(child.stderr.take().unwrap()),
    ];
    let (send, receive) = mpsc::channel();
    for (index, mut pipe) in pipes.into_iter().enumerate() {
        let send = send.clone();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let read = pipe.read_to_end(&mut bytes);
            let _ = send.send((index, read.map(|_| bytes)));
        });
    }
    let mut texts = [Vec::new(), Vec::new()];
    let mut closed = 0;
    while closed < texts.len() {
        let left = Duration::from_secs(60).saturating_sub(start.elapsed());
        let Ok((index, bytes)) = receive.recv_timeout(left) else {
            break;
        };
        texts[index] = bytes.unwrap();
        closed += 1;
    }
    // Only this thread waits for the child, so nothing else can get its id before that.
    if closed < texts.len() || !ends_within(&mut child, 10) {
        stop(child.id());
        ends_within(&mut child, 5);
        panic!("{command:?} did not end, or its output was still open");
    }
    let status = child.wait().unwrap();
    let [stdout, stderr] = texts;
    let output = Output {
        status,
        stdout,
        stderr,
    };
    result(output, start)
}

fn run(state: &Path, args: &[&str]) -> (i32, String, Duration) {
    run_with(state, args, run_to_end)
}

fn run_with(
    state: &Path,
    args: &[&str],
    call: fn(Command) -> (i32, String, Duration),
) -> (i32, String, Duration) {
    for attempt in 0..2 {
        let mut command = bykit(state);
        command.args(args);
        let result = call(command);
        if attempt == 1 || !result.1.contains("browser DevTools handshake failed") {
            return result;
        }
    }
    unreachable!()
}

fn unique(prefix: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos();
    format!("{prefix}-{}-{nanos}", std::process::id())
}

/// One session test at a time: several browsers starting at once on a loaded machine (or a
/// small CI runner) push calls past the short idle limits these tests use.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A test's state dir and fixture; closes the session on drop, pass or fail.
struct Guard {
    dir: TempDir,
    name: String,
    // Declared last: released only after `Drop` has closed the session and the dir is gone.
    _serial: std::sync::MutexGuard<'static, ()>,
}

impl Guard {
    fn new(prefix: &str) -> Self {
        let serial = SERIAL
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("page.html"), PAGE).unwrap();
        Self {
            dir,
            name: unique(prefix),
            _serial: serial,
        }
    }

    fn state(&self) -> PathBuf {
        self.dir.path().join("state")
    }

    fn session_dir(&self) -> PathBuf {
        self.state().join("bykit").join("sessions").join(&self.name)
    }

    fn profile(&self) -> PathBuf {
        self.session_dir().join("profile")
    }

    fn url(&self) -> String {
        let path = self.dir.path().join("page.html");
        let path = path.to_string_lossy().replace('\\', "/");
        if path.starts_with('/') {
            format!("file://{path}")
        } else {
            format!("file:///{path}")
        }
    }

    fn page(&self, args: &[&str]) -> (i32, String, Duration) {
        let mut all = vec!["page", "--session", &self.name];
        all.extend_from_slice(args);
        run(&self.state(), &all)
    }

    /// Closed: state and profile are gone; the lock file stays so every call contends on
    /// the same file.
    fn assert_closed(&self) {
        let left: Vec<_> = fs::read_dir(self.session_dir())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, ["lock"]);
    }

    fn pid(&self) -> u32 {
        let text = fs::read_to_string(self.session_dir().join("session.json")).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        value["pid"].as_u64().unwrap() as u32
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        // Not `page`: a panic here would hide the failure, or abort.
        let mut command = bykit(&self.state());
        command.args(["page", "--session", &self.name, "--close"]);
        run_quietly(&mut command, 60);
    }
}

fn browser_available() -> bool {
    let probe = tempdir().unwrap();
    let (_, text, _) = run(
        probe.path(),
        &[
            "page",
            "file:///nonexistent-bykit-probe.html",
            "--timeout",
            "1",
        ],
    );
    let available = !text.contains("no Chromium-family browser found");
    assert!(
        available || std::env::var_os("BYKIT_REQUIRE_BROWSER").is_none(),
        "BYKIT_REQUIRE_BROWSER is set but no Chromium-family browser was found"
    );
    available
}

#[test]
fn short_refs_target_the_snapshot_element_and_reject_stale_refs() {
    if !browser_available() {
        return;
    }
    let guard = Guard::new("refs");
    fs::write(
        guard.dir.path().join("page.html"),
        r#"<!doctype html><button id="first" onclick="document.body.dataset.result='first'">Save</button>
<button id="second" onclick="document.body.dataset.result='second'">Save</button>"#,
    )
    .unwrap();
    let snapshot = |args: &[&str]| {
        let (code, text, _) = guard.page(args);
        assert_eq!(code, 0, "{text}");
        let refs: Vec<String> = text
            .lines()
            .filter_map(|line| {
                line.contains("button \"Save\"")
                    .then(|| line.rsplit_once(" ["))
                    .flatten()
                    .and_then(|(_, reference)| reference.strip_suffix(']'))
                    .map(str::to_owned)
            })
            .collect();
        assert_eq!(refs.len(), 2, "{text}");
        refs
    };
    let before = snapshot(&[&guard.url(), "--a11y"]);
    let click = |reference: &str, extra: &[&str]| {
        let mut args = vec![
            "--click-ref",
            reference,
            "--eval",
            "document.body.dataset.result",
        ];
        args.extend_from_slice(extra);
        guard.page(&args)
    };
    let (code, text, _) = click(&before[1], &[]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("second"), "{text}");

    let after = snapshot(&["--a11y"]);
    let (code, text, _) = click(&before[0], &[]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("stale or unknown"), "{text}");

    let (code, text, _) = guard.page(&[&guard.url(), "--tab", "other"]);
    assert_eq!(code, 0, "{text}");
    let (code, text, _) = click(&after[0], &["--tab", "other"]);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("take a new --a11y snapshot in this tab"),
        "{text}"
    );

    let (code, text, _) = guard.page(&[&guard.url()]);
    assert_eq!(code, 0, "{text}");
    let (code, text, _) = click(&after[0], &[]);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("take a new --a11y snapshot in this tab"),
        "{text}"
    );
}

#[test]
fn interactive_refs_follow_actions_and_report_only_changed_controls() {
    if !browser_available() {
        return;
    }
    let guard = Guard::new("controls");
    fs::write(guard.dir.path().join("page.html"), r#"<!doctype html>
<p>unrelated paragraph</p>
<main>
<input id="q" aria-label="Query">
<input type="password" value="hidden-value" aria-label="Password">
<select id="s" aria-label="Plan"><option value="f">Free</option><option value="p">Pro</option></select>
<button onmouseenter="document.body.dataset.over='yes'">Preview</button>
<button id="submit" onclick="this.textContent='Done';document.querySelector('#remove').remove();document.querySelector('main').insertAdjacentHTML('beforeend','<button>New</button>')">Save</button>
<button id="remove">Remove</button>
</main><button>Outside</button>"#).unwrap();
    let page = |args: &[&str]| {
        let (code, text, _) = guard.page(args);
        assert_eq!(code, 0, "{text}");
        text
    };
    let first = page(&[&guard.url(), "--interactive=main", "--changes"]);
    assert!(first.contains("(full snapshot)"), "{first}");
    for absent in ["unrelated paragraph", "hidden-value", "Outside"] {
        assert!(!first.contains(absent), "{first}");
    }
    let reference = |name: &str| {
        first
            .lines()
            .find(|l| l.starts_with('@') && l.contains(name))
            .unwrap_or_else(|| panic!("missing {name}: {first}"))
            .split_whitespace()
            .next()
            .unwrap()
            .to_string()
    };
    let query = reference("Query");
    let save = reference("Save");
    let remove = reference("Remove");
    assert!(query[1..].parse::<u64>().is_ok());
    let delta = page(&[
        "--fill-ref",
        &format!("{query}=a=b"),
        "--select-ref",
        &format!("{}=Pro", reference("Plan")),
        "--hover-ref",
        &reference("Preview"),
        "--click-ref",
        &save,
        "--interactive=main",
        "--changes",
        "--eval",
        "q.value + ':' + s.value + ':' + document.body.dataset.over",
    ]);
    assert!(delta.contains("a=b:p:yes"), "{delta}");
    assert!(delta.contains(&format!("~ {save} button Done")), "{delta}");
    assert!(delta.contains(&format!("- {remove}")), "{delta}");
    assert!(
        delta.contains("+ @") && delta.contains("button New"),
        "{delta}"
    );
    assert!(
        !delta.contains("Password") && !delta.contains("Preview"),
        "{delta}"
    );
    let unchanged = page(&["--interactive=main", "--changes"]);
    assert!(unchanged.contains("(no changes)"), "{unchanged}");
    let (code, text, _) = guard.page(&["--click-ref", &remove]);
    assert_eq!(code, 1, "{text}");
    let cleared = page(&[
        "--fill-ref",
        &format!("{query}="),
        "--eval",
        "q.value.length",
    ]);
    assert!(cleared.trim_end().ends_with('0'), "{cleared}");
    let reset = page(&["--changes"]);
    assert!(
        reset.contains("(full snapshot)") && reset.contains("Outside"),
        "{reset}"
    );
    let state = fs::read_to_string(guard.session_dir().join("a11y-refs.json")).unwrap();
    for absent in ["hidden-value", "Query", "Preview"] {
        assert!(!state.contains(absent));
    }
    for args in [
        vec!["--fill-ref".to_string(), format!("{query}=bad")],
        vec![
            "--select-ref".to_string(),
            format!("{}=Free", reference("Plan")),
        ],
        vec!["--hover-ref".to_string(), reference("Preview")],
    ] {
        let (code, text, _) = guard.page(&[&args[0], &args[1]]);
        assert_eq!(code, 1, "{text}");
        assert!(text.contains("stale or unknown"), "{text}");
    }
}

#[test]
fn reference_fill_never_retargets_or_leaks_values_on_failure() {
    if !browser_available() {
        return;
    }
    let guard = Guard::new("ref-fill");
    fs::write(guard.dir.path().join("page.html"), r#"<!doctype html>
<input aria-label="Field" disabled>
<input aria-label="Field" readonly>
<input aria-label="Field" aria-disabled="true">
<input aria-label="Field" onfocus="this.replaceWith(this.cloneNode())">
<input aria-label="Field" type="password" oninput="document.title+='I'" onchange="document.title+='C'">"#).unwrap();
    let (code, text, _) = guard.page(&[&guard.url(), "--a11y"]);
    assert_eq!(code, 0, "{text}");
    let fields: Vec<_> = text
        .lines()
        .filter(|line| line.contains("textbox \"Field\""))
        .filter_map(|line| line.rsplit_once(" [")?.1.strip_suffix(']'))
        .collect();
    assert_eq!(fields.len(), 5, "{text}");
    for (r, reason) in fields
        .iter()
        .zip(["disabled", "read-only", "disabled", "stale"])
    {
        let (code, msg, _) = guard.page(&["--fill-ref", &format!("{r}=private-value")]);
        assert_eq!(code, 1, "{r} should fail with {reason}: {msg}");
        assert!(
            msg.contains(reason) && !msg.contains("private-value"),
            "{msg}"
        );
    }
    let (code, text, _) = guard.page(&[
        "--fill-ref", &format!("{}=private-value", fields[4]), "--interactive", "--eval",
        "document.title + ':' + [...document.querySelectorAll('input')].map(e => e.value.length).join(',')",
    ]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("IC:0,0,0,0,13") && !text.contains("private-value"),
        "{text}"
    );
}

#[test]
fn interactive_changes_reset_on_navigation_and_wait_for_late_content() {
    if !browser_available() {
        return;
    }
    let guard = Guard::new("ref-navigation");
    fs::write(
        guard.dir.path().join("page.html"),
        r#"<a href="next.html">Next</a>"#,
    )
    .unwrap();
    fs::write(
        guard.dir.path().join("next.html"),
        r#"<button>Other</button><script>
        setTimeout(() => document.body.insertAdjacentHTML('beforeend',
            '<button id="ready">Ready</button>'), 120)
        </script>"#,
    )
    .unwrap();
    let (code, text, _) = guard.page(&[&guard.url(), "--interactive"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("@1 link Next"), "{text}");
    let (code, text, _) = guard.page(&["--click-ref", "@1", "--wait-for", "#ready", "--changes"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("(full snapshot)") && text.contains("button Ready"),
        "{text}"
    );
    let (code, text, _) = guard.page(&["--click-ref", "@1"]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("stale or unknown"), "{text}");
}

#[test]
fn actions_and_screenshot_share_session() {
    if !browser_available() {
        return;
    }
    let guard = Guard::new("actions-shot");
    fs::write(guard.dir.path().join("page.html"), r##"<!doctype html><input name="q"><button id="go" onclick="document.body.dataset.result=document.querySelector('input').value">go</button>"##).unwrap();
    let (code, text, _) = guard.page(&[
        &guard.url(),
        "--fill",
        "[name=\"q\"]=a=b",
        "--press",
        "x",
        "--click",
        "#go",
        "--eval",
        "document.body.dataset.result",
    ]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("a=bx"), "{text}");
    let output = guard.dir.path().join("screen.png");
    let (code, text, _) = run(
        &guard.state(),
        &[
            "shot",
            "--session",
            &guard.name,
            "--out",
            output.to_str().unwrap(),
        ],
    );
    assert_eq!(code, 0, "{text}");
    assert!(output.is_file());
    assert!(text.contains(&format!("session {}", guard.name)), "{text}");
}

/// Many calls of one page share a process, and the browser stays when it ends.
#[cfg(feature = "daemon")]
#[test]
fn a_worker_runs_page_and_shot_calls_of_a_session() {
    use std::io::{BufRead, BufReader, Write};
    if !browser_available() {
        return;
    }
    let guard = Guard::new("worker");
    let mut child = bykit(&guard.state())
        .args(["daemon", "--stdio", "--memory-mib", "1024"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut replies = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut request = |args: &[&str]| {
        writeln!(input, "{}", serde_json::json!({ "args": args })).unwrap();
        let reply: serde_json::Value =
            serde_json::from_str(&replies.next().unwrap().unwrap()).unwrap();
        assert!(reply.get("rejected").is_none(), "{reply}");
        (
            reply["code"].as_i64().unwrap(),
            format!("{}{}", reply["stdout"], reply["stderr"]),
        )
    };
    let session = ["page", "--session", &guard.name];
    let (code, text) = request(&[&session[..], &[&guard.url(), "--click", "#go"]].concat());
    assert_eq!(code, 0, "{text}");
    let png = guard.dir.path().join("worker.png");
    let shot = [
        "shot",
        "--session",
        &guard.name,
        "--out",
        png.to_str().unwrap(),
    ];
    let (code, text) = request(&shot);
    assert_eq!(code, 0, "{text}");
    assert!(png.is_file());
    // A failed call ends neither the worker nor the page.
    let missing = ["--click", "#missing", "--timeout", "1"];
    let (code, text) = request(&[&session[..], &missing].concat());
    assert_eq!(code, 1, "{text}");
    drop(input);
    assert!(ends_within(&mut child, 10));

    let (code, text, _) = guard.page(&["--eval", "window.hits"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.trim_end().ends_with("\n1"), "{text}");
}

#[test]
fn enter_submits_form() {
    if !browser_available() {
        return;
    }
    let guard = Guard::new("enter-submit");
    fs::write(guard.dir.path().join("page.html"), r#"<form onsubmit="event.preventDefault();document.body.dataset.submitted=this.q.value"><input name="q"></form>"#).unwrap();
    let (code, text, _) = guard.page(&[
        &guard.url(),
        "--fill",
        "[name=q]=bykit",
        "--press",
        "Enter",
        "--eval",
        "document.body.dataset.submitted",
    ]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("--- eval ---\nbykit"), "{text}");
}

#[test]
fn fill_rejects_non_text_input_types() {
    if !browser_available() {
        return;
    }
    let guard = Guard::new("fill-types");
    let types = [
        "checkbox", "radio", "file", "button", "submit", "image", "reset", "hidden", "range",
        "color",
    ];
    let html = types
        .iter()
        .map(|t| format!("<input id='{t}' type='{t}'>"))
        .collect::<String>();
    fs::write(guard.dir.path().join("page.html"), html).unwrap();
    let (code, text, _) = guard.page(&[&guard.url()]);
    assert_eq!(code, 0, "{text}");
    for kind in types {
        let selector = format!("#{kind}=x");
        let (code, text, _) = guard.page(&["--fill", &selector]);
        assert_eq!(code, 1, "{kind}: {text}");
        assert!(text.contains("not a text field"), "{kind}: {text}");
    }
}

#[test]
fn click_focuses_before_typing() {
    if !browser_available() {
        return;
    }
    let guard = Guard::new("click-focus");
    fs::write(guard.dir.path().join("page.html"), "<input id=q>").unwrap();
    let (code, text, _) = guard.page(&[
        &guard.url(),
        "--click",
        "#q",
        "--press",
        "a",
        "--eval",
        "document.querySelector('#q').value",
    ]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("--- eval ---\na"), "{text}");
}

#[test]
fn key_events_have_codes_and_tab_moves_focus() {
    if !browser_available() {
        return;
    }
    let guard = Guard::new("key-codes");
    fs::write(guard.dir.path().join("page.html"), r#"<input id=q><input id=next><script>window.keys=[];document.addEventListener('keydown',e=>keys.push([e.key,e.code,e.keyCode]));</script>"#).unwrap();
    let (code, text, _) = guard.page(&[
        &guard.url(),
        "--click",
        "#q",
        "--press",
        "a",
        "--press",
        "A",
        "--press",
        "1",
        "--press",
        "ArrowLeft",
        "--press",
        "Tab",
        "--eval",
        "JSON.stringify([keys,document.activeElement.id])",
    ]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains(r#"[["a","KeyA",65],["A","KeyA",65],["1","Digit1",49],["ArrowLeft","ArrowLeft",37],["Tab","Tab",9]],"next""#), "{text}");
}

#[test]
fn a_page_has_focus_and_keys_take_modifiers() {
    if !browser_available() {
        return;
    }
    let guard = Guard::new("page-focus");
    fs::write(guard.dir.path().join("page.html"), r#"<input id=q><button id=b>B</button><script>window.seen=[];b.onfocus=()=>seen.push('focus');document.addEventListener('keydown',e=>seen.push([e.key,e.code,e.ctrlKey,e.shiftKey,e.altKey,e.metaKey].join()));</script>"#).unwrap();
    // A script's focus() fires its handlers, in the first call and in a later one.
    let focus = "(b.blur(), b.focus(), JSON.stringify([document.hasFocus(), seen.splice(0)]))";
    for url in [Some(guard.url()), None] {
        let mut args: Vec<&str> = url.iter().map(String::as_str).collect();
        args.extend(["--eval", focus]);
        let (code, text, _) = guard.page(&args);
        assert_eq!(code, 0, "{text}");
        assert!(text.contains(r#"[true,["focus"]]"#), "{text}");
    }
    let (code, text, _) = guard.page(&[
        "--click",
        "#q",
        "--press",
        "Control+k",
        "--press",
        "Shift+Tab",
        "--press",
        "Alt+Meta+ArrowUp",
        "--press",
        "+",
        "--eval",
        "JSON.stringify([seen, q.value])",
    ]);
    assert_eq!(code, 0, "{text}");
    for key in [
        "k,KeyK,true,false,false,false",
        "Tab,Tab,false,true,false,false",
        "ArrowUp,ArrowUp,false,false,true,true",
        "+,,false,false,false,false",
    ] {
        assert!(text.contains(key), "{key}: {text}");
    }
    // A shortcut types nothing.
    assert!(text.contains(r#"],""]"#), "{text}");
    for key in ["Hyper+k", "Control+", "Control+Nope"] {
        let (code, text, _) = guard.page(&["--press", key]);
        assert_eq!(code, 2, "{text}");
    }

    // Loading a page whose own script calls focus() fires its handler, and switching to a
    // second tab does not break plain reads, actions, flows, or --eval focus on the first tab.
    fs::write(
        guard.dir.path().join("load.html"),
        r#"<input id=q><button id=b>B</button><div id=out></div><script>
            window.seen=[];
            const mark=(tag)=>{seen.push(tag);out.textContent=seen.join(',');};
            b.onfocus=()=>mark('b-focus');
            q.onfocus=()=>mark('q-focus');
            b.focus();
        </script>"#,
    )
    .unwrap();
    let load_url = format!(
        "file:///{}",
        guard
            .dir
            .path()
            .join("load.html")
            .to_string_lossy()
            .replace('\\', "/")
    );
    let (code, text, _) = guard.page(&[&load_url, "--text"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("b-focus"), "{text}");

    // Bring another tab to the front so the default tab is now a background tab.
    let (code, text, _) = guard.page(&["--tab", "other", &guard.url(), "--text"]);
    assert_eq!(code, 0, "{text}");

    // A plain read on the background default tab succeeds, and subsequent actions (--fill,
    // --flow) and --eval still fire focus handlers on it.
    let (code, text, _) = guard.page(&["--text"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("b-focus"), "{text}");

    let (code, text, _) = guard.page(&["--fill", "#q=hi", "--text"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.lines()
            .last()
            .is_some_and(|line| line.ends_with(",q-focus")),
        "{text}"
    );

    // Background the default tab again and verify --flow and --eval both fire focus handlers.
    let (code, text, _) = guard.page(&["--tab", "other", "--eval", "document.hasFocus()"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("true"), "{text}");

    let flow_path = guard.dir.path().join("focus-flow.json");
    fs::write(&flow_path, r##"[{"click":"#b"}]"##).unwrap();
    let (code, text, _) = guard.page(&["--flow", flow_path.to_str().unwrap(), "--text"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.lines()
            .last()
            .is_some_and(|line| line.ends_with(",b-focus")),
        "{text}"
    );

    let (code, text, _) = guard.page(&["--tab", "other", "--eval", "document.hasFocus()"]);
    assert_eq!(code, 0, "{text}");
    let (code, text, _) = guard.page(&[
        "--eval",
        "(q.blur(), q.focus(), JSON.stringify([document.hasFocus(), seen.at(-1)]))",
    ]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains(r#"[true,"q-focus"]"#), "{text}");
}

/// Processes whose command line mentions `needle` (the profile path: browser and helpers).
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
        .map(|line| line.chars().take(120).collect())
        .collect()
}

/// Poll until no process uses `profile` (helpers exit a moment after the browser).
fn assert_no_browser(profile: &Path) {
    let limit = Instant::now() + Duration::from_secs(10);
    loop {
        let left = processes_with(profile);
        if left.is_empty() {
            return;
        }
        assert!(Instant::now() < limit, "still running: {left:?}");
        std::thread::sleep(Duration::from_millis(300));
    }
}

#[test]
fn session_keeps_the_tab_between_calls_and_closes() {
    if !browser_available() {
        eprintln!("skipped: no Chromium-family browser");
        return;
    }
    let guard = Guard::new("keep");
    let url = guard.url();
    // First call, as an agent would run it: piped output must reach EOF when bykit exits.
    let args = ["page", "--session", &guard.name, &url];
    let args = [&args[..], &["--click", "#go", "--eval", "window.hits"]].concat();
    let (code, text, cold) = run_with(&guard.state(), &args, run_piped);
    assert_eq!(code, 0, "{text}");
    let mut lines = text.lines();
    let header = lines.next().unwrap();
    assert!(
        header.starts_with("Session fixture · file://")
            && header.ends_with(&format!(" · 1280×900 · session {} (new)", guard.name)),
        "{header}"
    );
    assert_eq!(lines.collect::<Vec<_>>(), ["--- eval ---", "1"]);
    let pid = guard.pid();

    // Later calls: no URL, same page state (no reload), same browser.
    let (code, text, warm) = guard.page(&["--click", "#go", "--eval", "window.hits", "--console"]);
    assert_eq!(code, 0, "{text}");
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines[0].ends_with(&format!(" · session {}", guard.name)),
        "{text}"
    );
    // Runtime.enable replays the first call's `hit 1`; only this call's message is shown.
    assert_eq!(
        lines[1..],
        [
            "--- console: 1 ---",
            "log: hit 2 (page.html:2)",
            "--- eval ---",
            "2"
        ]
    );
    let (code, text, warm_text) = guard.page(&["--text", "#msg", "--size", "800x600"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.lines()
            .next()
            .unwrap()
            .contains(" · 800×600 · session "),
        "{text}"
    );
    assert!(
        text.trim_end().ends_with("--- text #msg ---\nhello"),
        "{text}"
    );
    assert_eq!(guard.pid(), pid);
    eprintln!("cold {cold:?}, warm {warm:?} (click+eval+console), {warm_text:?} (text)");

    // A page error leaves the session running.
    let (code, text, _) = guard.page(&["--eval", "missing()"]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("page script failed"), "{text}");
    let (code, text, _) = guard.page(&["--eval", "window.hits"]);
    assert_eq!((code, text.lines().last()), (0, Some("2")), "{text}");

    let (code, text, _) = guard.page(&["--close"]);
    assert_eq!(
        (code, text.trim()),
        (0, format!("session {} closed", guard.name).as_str())
    );
    guard.assert_closed();
    #[cfg(windows)]
    {
        // The watcher can still be asleep. A closed browser must not prevent moving
        // the session directory tree when the owner cleans up the test state.
        let sessions = guard.state().join("bykit/sessions");
        let moved = sessions.with_file_name("sessions-moved");
        fs::rename(&sessions, &moved).expect("closed session root can be moved");
        fs::rename(&moved, &sessions).unwrap();
    }
    assert_no_browser(&guard.profile());
    let (code, text, _) = guard.page(&["--close"]);
    assert_eq!(
        (code, text.trim()),
        (0, format!("session {}: not running", guard.name).as_str())
    );
}

#[test]
fn stale_session_state_relaunches() {
    if !browser_available() {
        eprintln!("skipped: no Chromium-family browser");
        return;
    }
    let guard = Guard::new("stale");
    let url = guard.url();
    fs::create_dir_all(guard.profile()).unwrap();
    // A pid that certainly exited, and a port file a crashed browser could have left.
    let mut gone = Command::new(if cfg!(windows) { "cmd" } else { "true" });
    if cfg!(windows) {
        gone.args(["/C", "exit"]);
    }
    let mut gone = gone.spawn().unwrap();
    let dead = gone.id();
    assert!(ends_within(&mut gone, 60));
    gone.wait().unwrap();
    let write_state = |pid: u32| {
        fs::write(
            guard.session_dir().join("session.json"),
            format!(r#"{{"pid":{pid},"started":1,"precise_start":true,"target":"gone"}}"#),
        )
        .unwrap();
    };
    write_state(dead);
    fs::write(
        guard.profile().join("DevToolsActivePort"),
        "9\n/devtools/browser/stale\n",
    )
    .unwrap();
    let (code, text, _) = guard.page(&[&url, "--text", "#msg"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.lines().next().unwrap().ends_with(" (new)"), "{text}");
    assert!(text.trim_end().ends_with("hello"), "{text}");
    let first = guard.pid();
    assert_ne!(first, dead);

    // A live pid with another creation time (a reused pid: here the test itself) is not
    // ours: relaunch without touching it.
    let (code, text, _) = guard.page(&["--close"]);
    assert_eq!(code, 0, "{text}");
    assert_no_browser(&guard.profile());
    fs::create_dir_all(guard.session_dir()).unwrap();
    write_state(std::process::id());
    let (code, text, _) = guard.page(&[&url, "--eval", "1+1"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.lines().next().unwrap().ends_with(" (new)"), "{text}");
    assert_ne!(guard.pid(), std::process::id());

    let (code, text, _) = guard.page(&["--close"]);
    assert_eq!(
        (code, text.trim()),
        (0, format!("session {} closed", guard.name).as_str())
    );
    assert_no_browser(&guard.profile());
    let (_, text, _) = guard.page(&["--close"]);
    assert!(text.contains("not running"), "{text}");
}

#[test]
fn idle_watcher_closes_the_browser() {
    if !browser_available() {
        eprintln!("skipped: no Chromium-family browser");
        return;
    }
    let guard = Guard::new("idle");
    let url = guard.url();
    let mut command = bykit(&guard.state());
    command
        .env("BYKIT_SESSION_IDLE", "3")
        .args(["page", "--session", &guard.name, &url]);
    let (code, text, _) = run_piped(command);
    assert_eq!(code, 0, "{text}");
    // A call within the idle limit keeps it open and restarts the clock.
    std::thread::sleep(Duration::from_secs(2));
    let (code, text, _) = guard.page(&["--eval", "1"]);
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains("(new)"), "{text}");
    let limit = Instant::now() + Duration::from_secs(20);
    while guard.session_dir().join("session.json").exists() {
        assert!(Instant::now() < limit, "the idle session was not closed");
        std::thread::sleep(Duration::from_millis(200));
    }
    assert_no_browser(&guard.profile());
    let limit = Instant::now() + Duration::from_secs(5);
    while guard.profile().exists() {
        assert!(
            Instant::now() < limit,
            "the idle session's profile was not removed"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    guard.assert_closed();
    let (_, text, _) = guard.page(&["--close"]);
    assert!(text.contains("not running"), "{text}");
}

#[test]
fn session_argument_errors_need_no_browser() {
    let guard = Guard::new("args");
    let state = guard.state();
    let url = guard.url();
    for bad in ["", "a b", "x/y", &"n".repeat(33)] {
        let (code, text, _) = run(&state, &["page", "--session", bad, &url]);
        assert_eq!(code, 2, "{bad}: {text}");
    }
    for extra in [
        &[url.as_str()][..],
        &["--text"],
        &["--timeout", "5"],
        &["--size", "800x600"],
    ] {
        let mut args = vec!["page", "--session", &guard.name, "--close"];
        args.extend_from_slice(extra);
        let (code, text, _) = run(&state, &args);
        assert_eq!(code, 2, "{extra:?}: {text}");
    }
    let (code, text, _) = run(&state, &["page", "--close"]);
    assert_eq!(code, 2, "{text}");
    let (code, text, _) = run(&state, &["page"]);
    assert_eq!(code, 2, "{text}");
    // A fresh session without a URL has nothing to read; nothing is launched.
    let (code, text, _) = guard.page(&["--text"]);
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains(&format!(
            "session {} has no page yet: give a URL",
            guard.name
        )),
        "{text}"
    );
    assert!(!guard.session_dir().join("session.json").exists());

    // Another call holding the lock: this one waits for its --timeout, then gives up.
    fs::create_dir_all(guard.session_dir()).unwrap();
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(guard.session_dir().join("lock"))
        .unwrap();
    lock.lock().unwrap();
    let (code, text, took) = guard.page(&[&url, "--timeout", "1"]);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains(&format!("session {} is busy", guard.name)),
        "{text}"
    );
    assert!(took >= Duration::from_millis(900), "{took:?}");
    drop(lock);
    let (code, text, _) = guard.page(&["--close"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("not running"), "{text}");
}

/// A lock taken on a file that is no longer `NAME/lock` guards nothing: the waiting call
/// must notice and wait on the current file instead of running next to its holder.
#[test]
fn a_lock_on_a_replaced_lock_file_is_taken_again() {
    let guard = Guard::new("relock");
    fs::create_dir_all(guard.session_dir()).unwrap();
    let path = guard.session_dir().join("lock");
    let open = || {
        fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .unwrap()
    };
    let old = open();
    old.lock().unwrap();
    let mut command = bykit(&guard.state());
    command.args(["page", "--session", &guard.name, "--text", "--timeout", "3"]);
    let waiter = std::thread::spawn(move || run_to_end(command));
    std::thread::sleep(Duration::from_millis(800));
    // Someone replaces the lock file and holds the new one, then the old lock is released.
    fs::rename(&path, guard.session_dir().join("lock.old")).unwrap();
    let new = open();
    new.lock().unwrap();
    drop(old);
    let (code, text, _) = waiter.join().unwrap();
    // Without the check it would have run: `has no page yet` (exit 2).
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains(&format!("session {} is busy", guard.name)),
        "{text}"
    );
    drop(new);
}

/// A port file that names a port the recorded browser does not own (here: the test's own
/// listener) is never connected to: a call relaunches and `--close` only kills.
#[test]
fn a_port_file_not_owned_by_the_browser_is_not_used() {
    if !browser_available() {
        eprintln!("skipped: no Chromium-family browser");
        return;
    }
    let guard = Guard::new("owner");
    let url = guard.url();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let foreign = format!(
        "{}\n/devtools/browser/foreign\n",
        listener.local_addr().unwrap().port()
    );
    let untouched = |listener: &std::net::TcpListener| {
        assert!(
            matches!(listener.accept(), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock),
            "bykit connected to a port the session browser does not own"
        );
    };
    let (code, text, _) = guard.page(&[&url, "--eval", "1"]);
    assert_eq!(code, 0, "{text}");
    let first = guard.pid();

    fs::write(guard.profile().join("DevToolsActivePort"), &foreign).unwrap();
    let (code, text, _) = guard.page(&[&url, "--eval", "2"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.lines().next().unwrap().ends_with(" (new)"), "{text}");
    untouched(&listener);
    let second = guard.pid();
    assert_ne!(second, first);

    fs::write(guard.profile().join("DevToolsActivePort"), &foreign).unwrap();
    let (code, text, _) = guard.page(&["--close"]);
    assert_eq!(
        (code, text.trim()),
        (0, format!("session {} closed", guard.name).as_str())
    );
    untouched(&listener);
    assert_no_browser(&guard.profile());
}

/// A browser that cannot be recorded (here `session.json` is a directory, so writing the
/// state fails) is killed, not left running without an owner.
#[test]
fn a_browser_that_cannot_be_recorded_is_killed() {
    if !browser_available() {
        eprintln!("skipped: no Chromium-family browser");
        return;
    }
    let guard = Guard::new("orphan");
    let url = guard.url();
    fs::create_dir_all(guard.session_dir().join("session.json")).unwrap();
    let (code, text, _) = guard.page(&[&url, "--eval", "1"]);
    assert_eq!(code, 1, "{text}");
    assert_no_browser(&guard.profile());
    fs::remove_dir(guard.session_dir().join("session.json")).unwrap();
}

/// The idle clock restarts when a call ends, also when it fails: here the call's script
/// keeps the page busy past `--timeout`, and the clock set back while it ran must be fresh
/// afterwards.
#[test]
fn a_failed_call_refreshes_the_idle_clock() {
    if !browser_available() {
        eprintln!("skipped: no Chromium-family browser");
        return;
    }
    let guard = Guard::new("clock");
    let url = guard.url();
    let (code, text, _) = guard.page(&[&url, "--eval", "1"]);
    assert_eq!(code, 0, "{text}");
    let mut command = bykit(&guard.state());
    let busy = "const t = Date.now(); while (Date.now() - t < 5000) {} 2";
    command.args([
        "page",
        "--session",
        &guard.name,
        "--eval",
        busy,
        "--timeout",
        "2",
    ]);
    let call = std::thread::spawn(move || run_to_end(command));
    // After the call took the lock and touched the clock at its start.
    std::thread::sleep(Duration::from_millis(800));
    let lock = guard.session_dir().join("lock");
    fs::File::options()
        .write(true)
        .open(&lock)
        .unwrap()
        .set_modified(std::time::SystemTime::now() - Duration::from_secs(3600))
        .unwrap();
    let (code, text, _) = call.join().unwrap();
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("timed out"), "{text}");
    let age = fs::metadata(&lock)
        .unwrap()
        .modified()
        .unwrap()
        .elapsed()
        .unwrap_or_default();
    assert!(
        age < Duration::from_secs(60),
        "idle clock not refreshed: {age:?}"
    );
}

/// A caller whose job forbids breakaway (and kills its processes when closed) takes the
/// session with it; the next call finds the dead pid and relaunches.
#[cfg(windows)]
#[test]
fn a_session_killed_with_the_callers_job_relaunches() {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, GetExitCodeProcess, ResumeThread, WaitForSingleObject, CREATE_SUSPENDED,
        CREATE_UNICODE_ENVIRONMENT, INFINITE, PROCESS_INFORMATION, STARTUPINFOW,
    };
    if !browser_available() {
        eprintln!("skipped: no Chromium-family browser");
        return;
    }
    let guard = Guard::new("job");
    let url = guard.url();
    let exe = assert_cmd::cargo::cargo_bin!("bykit");
    let line = format!(
        "\"{}\" page --session {} \"{url}\"",
        exe.display(),
        guard.name
    );
    let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
    // The same environment as `bykit()`: this test's state dir, the default idle limit.
    let mut env: Vec<u16> = Vec::new();
    for (key, value) in std::env::vars_os() {
        let upper = key.to_string_lossy().to_ascii_uppercase();
        let replaced = [
            "LOCALAPPDATA",
            "XDG_STATE_HOME",
            "APPDATA",
            "XDG_CONFIG_HOME",
            "BYKIT_STATS",
            "BYKIT_SESSION_IDLE",
        ];
        if replaced.contains(&upper.as_str()) {
            continue;
        }
        env.extend(key.encode_wide());
        env.push(u16::from(b'='));
        env.extend(value.encode_wide());
        env.push(0);
    }
    for name in ["LOCALAPPDATA=", "APPDATA="] {
        env.extend(std::ffi::OsStr::new(name).encode_wide());
        env.extend(guard.state().as_os_str().encode_wide());
        env.push(0);
    }
    env.extend(std::ffi::OsStr::new("BYKIT_STATS=off").encode_wide());
    env.extend([0, 0]);
    // SAFETY: Win32 calls on handles this test creates and closes; the structs are plain
    // data zeroed before use; the command line and environment are NUL-terminated buffers
    // that outlive the calls.
    let job: HANDLE = unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        assert!(!job.is_null());
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        // No JOB_OBJECT_LIMIT_BREAKAWAY_OK: CREATE_BREAKAWAY_FROM_JOB is refused.
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        assert_ne!(
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            ),
            0
        );
        let mut startup: STARTUPINFOW = std::mem::zeroed();
        startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        let mut info: PROCESS_INFORMATION = std::mem::zeroed();
        assert_ne!(
            CreateProcessW(
                std::ptr::null(),
                line.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                CREATE_SUSPENDED | CREATE_UNICODE_ENVIRONMENT,
                env.as_ptr().cast(),
                std::ptr::null(),
                &startup,
                &mut info,
            ),
            0,
            "{}",
            std::io::Error::last_os_error()
        );
        assert_ne!(AssignProcessToJobObject(job, info.hProcess), 0);
        ResumeThread(info.hThread);
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 1u32;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hThread);
        CloseHandle(info.hProcess);
        assert_eq!(code, 0, "the call inside the job failed");
        job
    };
    let first = guard.pid();
    assert!(!processes_with(&guard.profile()).is_empty());
    // Closing the job kills the browser and the watcher, which could not break away.
    // SAFETY: the job handle created above, closed once.
    unsafe { CloseHandle(job) };
    assert_no_browser(&guard.profile());

    let (code, text, _) = guard.page(&["--eval", "1"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("has no page yet"), "{text}");
    let (code, text, _) = guard.page(&[&url, "--text", "#msg"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.lines().next().unwrap().ends_with(" (new)"), "{text}");
    assert_ne!(guard.pid(), first);
}

/// A viewport override ends with the call that set it. With another window size behind it,
/// each call resized the page twice, and the next screenshot waited for the way back.
#[test]
fn calls_at_the_default_size_do_not_resize_the_session_page() {
    if !browser_available() {
        return;
    }
    let guard = Guard::new("window");
    fs::write(
        guard.dir.path().join("page.html"),
        r#"<!doctype html><script>window.seen=[];
addEventListener('resize',()=>seen.push(innerWidth+'x'+innerHeight))</script><p id=msg>hello</p>"#,
    )
    .unwrap();
    // Two frames, so that a pending resize has reached the page.
    let read = "new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => \
                done(`${innerWidth}x${innerHeight} ${seen.join()}`))))";
    let later = || std::thread::sleep(Duration::from_millis(200));
    let (code, text, _) = guard.page(&[&guard.url(), "--eval", read]);
    assert_eq!(code, 0, "{text}");
    for _ in 0..2 {
        later();
        let (code, text, _) = guard.page(&["--eval", read]);
        assert_eq!(code, 0, "{text}");
        assert_eq!(text.lines().last(), Some("1280x900 "), "{text}");
    }
    // A tab of its own starts at the same size.
    let url = guard.url();
    let (code, text, _) = guard.page(&["--tab", "other", &url, "--eval", read]);
    assert_eq!(code, 0, "{text}");
    later();
    let (code, text, _) = guard.page(&["--tab", "other", "--eval", read]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(text.lines().last(), Some("1280x900 "), "{text}");
}
