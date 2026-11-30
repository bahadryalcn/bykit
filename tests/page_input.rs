//! `page --dialog`, `--real-click`, `--hover` and `--select` in a real browser; skipped
//! without a Chromium-family browser. Tests run one at a time, as in `page_features.rs`.
use std::{
    fs,
    process::{Command, Stdio},
    sync::{mpsc, Mutex, MutexGuard},
    time::{Duration, Instant},
};
use tempfile::{tempdir, TempDir};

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
            let child = command
                .current_dir(self.dir.path())
                .env("BYKIT_STATS", "off")
                .env_remove("BYKIT_SESSION_IDLE")
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let (send, receive) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = send.send(child.wait_with_output());
            });
            let output = receive
                .recv_timeout(Duration::from_secs(120))
                .unwrap_or_else(|_| panic!("{args:?} did not end"))
                .unwrap();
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
        let _ = Command::new(assert_cmd::cargo::cargo_bin!("bykit"))
            .env("LOCALAPPDATA", self.dir.path().join("state"))
            .env("XDG_STATE_HOME", self.dir.path().join("state"))
            .env("BYKIT_STATS", "off")
            .args(["page", "--session", &self.name, "--close"])
            .stdin(Stdio::null())
            .output();
    }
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

/// The lines below the header line.
fn body(text: &str) -> Vec<&str> {
    text.lines().skip(1).collect()
}

fn last(text: &str) -> &str {
    text.lines().last().unwrap_or_default()
}

#[test]
fn argument_errors_need_no_browser() {
    let guard = Guard::new("args");
    for (args, message) in [
        (&["--dialog", "maybe"][..], "accept"),
        (&["--dialog"], "--dialog"),
        (&["--select", "#s"], "--select expects CSS=VALUE"),
        (&["--select", "[name=s]"], "--select expects CSS=VALUE"),
        (&["--real-click"], "--real-click"),
    ] {
        let (code, text) = guard.run(&[&["page", "http://127.0.0.1:1/"], args].concat());
        assert_eq!(code, 2, "{args:?}: {text}");
        assert!(text.contains(message), "{args:?}: {text}");
    }
    for manage in [&["--close"][..], &["--tabs"], &["--close-tab", "t"]] {
        for other in [
            &["--dialog", "accept"],
            &["--real-click", "#a"],
            &["--hover", "#a"],
            &["--select", "#a=b"],
        ] {
            let (code, text) = guard.session(&[manage, &other[..]].concat());
            assert_eq!(code, 2, "{manage:?} {other:?}: {text}");
            assert!(text.contains("cannot be used with"), "{text}");
        }
    }
}

const DIALOGS: &str = r#"
<button id=a onclick="alert('SECRET'); say('alert')">a</button>
<button id=c onclick="say(confirm('SECRET'))">c</button>
<button id=p onclick="say(typeof prompt('SECRET', 'SECRET'))">p</button>
<button id=endless onclick="for (;;) alert('SECRET')">endless</button>
<p id=said></p>
<script>const say = text => { document.querySelector('#said').textContent += text + ' ' }</script>"#;

#[test]
fn dialogs_are_dismissed_unless_they_are_to_be_accepted() {
    let guard = Guard::new("dialogs");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write("dialogs", DIALOGS);
    // A dismissed prompt returns null, an accepted one a string.
    for (flags, outcome, said, result) in [
        (&[][..], "dismissed", "alert false object", "false"),
        (
            &["--dialog", "dismiss"],
            "dismissed",
            "alert false object",
            "false",
        ),
        (
            &["--dialog", "accept"],
            "accepted",
            "alert true string",
            "true",
        ),
    ] {
        let section = [
            "--- dialogs: 3 ---".to_owned(),
            format!("alert: {outcome}"),
            format!("confirm: {outcome}"),
            format!("prompt: {outcome}"),
        ];
        for click in ["--click", "--real-click"] {
            let args = [
                url.as_str(),
                click,
                "#a",
                click,
                "#c",
                click,
                "#p",
                "--text",
                "#said",
            ];
            let text = guard.ok(&[&args[..], flags].concat());
            let lines = body(&text);
            assert_eq!(lines[..4], section, "{text}");
            assert_eq!(lines[4..], ["--- text #said ---", said], "{text}");
        }
        // Opened by the last step, and while a script waits for something else.
        let script = "new Promise(r => setTimeout(() => r(confirm('SECRET')), 300))";
        for script in ["confirm('SECRET')", script] {
            let text = guard.ok(&[&["--eval", script], flags].concat());
            assert_eq!(
                body(&text),
                [
                    "--- dialogs: 1 ---",
                    &format!("confirm: {outcome}"),
                    "--- eval ---",
                    result,
                ]
            );
        }
        let json = ["--eval", "confirm('SECRET')", "--json"];
        let text = guard.ok(&[&json[..], flags].concat());
        assert!(text.contains(&format!(r"\nconfirm: {outcome}\n")), "{text}");
    }
    // Without a dialog there is no section, and an error lists dialogs, too.
    assert!(!guard.ok(&[&url]).contains("--- dialogs"));
    let (code, text) = guard.session(&["--click", "#c", "--html", "#absent"]);
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains(
            "--html: no element matches #absent\n--- dialogs: 1 ---\nconfirm: dismissed\n"
        ),
        "{text}"
    );
    guard.finish();
}

#[test]
fn repeated_dialogs_are_limited_in_output_and_time() {
    let guard = Guard::new("repeated");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write("repeated", DIALOGS);
    let many = "for (let i = 0; i < 25; i++) alert('SECRET'); 'done'";
    let text = guard.ok(&[&url, "--eval", many]);
    let lines = body(&text);
    assert_eq!(lines[0], "--- dialogs: 25 ---", "{text}");
    assert!(lines[1..21].iter().all(|line| *line == "alert: dismissed"));
    assert_eq!(lines[21..], ["(+5 more)", "--- eval ---", "done"], "{text}");

    // This call has its own browser, which is stopped with it.
    let started = Instant::now();
    let args = ["page", &url, "--click", "#endless", "--timeout", "15"];
    let (code, text) = guard.run(&args);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("--click #endless: timed out after 15s"),
        "{text}"
    );
    assert!(!text.contains("no element matched"), "{text}");
    assert!(text.contains("\n--- dialogs: "), "{text}");
    assert!(text.lines().count() < 30, "{text}");
    assert!(started.elapsed() < Duration::from_secs(60));
    guard.finish();
}

/// The real click matters: browsers show a `beforeunload` dialog only after one.
#[test]
fn a_page_with_unsaved_changes_is_left_only_when_dialogs_are_accepted() {
    let guard = Guard::new("unsaved");
    if !browser_available(&guard) {
        return;
    }
    let other = guard.write("other", "<p>other");
    let unsaved = guard.write(
        "unsaved",
        r#"<button id=edit onclick="window.draft = 'kept'">edit</button>
<a id=away href="other.html">away</a>
<script>addEventListener('beforeunload', e => { e.preventDefault(); e.returnValue = 'SECRET' })</script>"#,
    );
    guard.ok(&[&unsaved, "--real-click", "#edit"]);
    let stayed = "--- dialogs: 1 ---\nbeforeunload: dismissed, so the page stayed open";

    // Not loaded, and said so long before the timeout. The URL with a fragment leaves the
    // page through `about:blank`, which the error must not name.
    for url in [&other, &format!("{unsaved}#part")] {
        let started = Instant::now();
        let (code, text) = guard.session(&[url, "--timeout", "60"]);
        assert_eq!(code, 1, "{text}");
        let message = format!("cannot load {url}: the open page asked to stay (beforeunload)");
        assert!(text.contains(&message), "{text}");
        assert!(text.contains(stayed), "{text}");
        assert!(started.elapsed() < Duration::from_secs(45), "{text}");
        assert_eq!(guard.eval("draft"), "kept");
    }
    // The page's own navigation.
    let text = guard.ok(&["--real-click", "#away", "--wait", "1000", "--eval", "draft"]);
    assert!(text.starts_with("unsaved · "), "{text}");
    assert!(text.contains(stayed), "{text}");
    assert_eq!(last(&text), "kept");

    let text = guard.ok(&[&other, "--dialog", "accept"]);
    assert!(text.starts_with("other · "), "{text}");
    assert_eq!(
        body(&text)[..2],
        ["--- dialogs: 1 ---", "beforeunload: accepted"]
    );

    // Closing a tab or the session does not ask.
    guard.ok(&["--tab", "side", &unsaved, "--real-click", "#edit"]);
    let text = guard.ok(&["--close-tab", "side"]);
    assert!(text.contains("tab side of session"), "{text}");
    assert!(text.contains(" closed"), "{text}");
    guard.ok(&[&unsaved, "--real-click", "#edit"]);
    guard.finish();
}

const POINTER: &str = r#"
<style>
  .box { position: relative; width: 120px; height: 40px }
  .box > * { position: absolute; inset: 0; width: 120px; height: 40px; margin: 0 }
  #away { position: fixed; left: -500px; width: 50px; height: 50px }
  #host { display: inline-block }
  #item { display: none }
  #menu:hover #item { display: block }
  #space { height: 4000px }
</style>
<button id=go>go</button>
<button id=ask onclick="confirm('SECRET')">ask</button>
<button id=slow onclick="for (const end = Date.now() + 9000; Date.now() < end;);">slow</button>
<div class=box><button id=covered>covered</button><div id=cover class=veil>SECRET</div></div>
<div class=box><button id=veiled>veiled</button><div class="veil SECRET">SECRET</div></div>
<button id=hidden style="display: none">hidden</button>
<button id=unseen style="visibility: hidden">unseen</button>
<div id=away>away</div>
<button id=off disabled>off</button>
<button disabled><span id=inner>inner</span></button>
<fieldset disabled><button id=grouped>grouped</button></fieldset>
<div id=host></div>
<div class=box><input type=checkbox id=check><label for=check><span>label</span></label></div>
<div class=box><label id=name for=field style="pointer-events: none">name</label><input id=field></div>
<div id=menu>menu<button id=item>item</button></div>
<p><button id=late style="display: none">late</button></p>
<p><button id=moving style="position: relative">moving</button></p>
<div id=space></div>
<button id=far>far</button>
<script>
  const $ = id => document.getElementById(id);
  $('host').attachShadow({ mode: 'open' }).innerHTML = '<button id=shadow>shadow</button>';
  $('menu').addEventListener('mouseenter', e => log.push('enter:' + e.isTrusted));
  setTimeout(() => { $('late').style.display = '' }, 1500);
  const started = Date.now();
  const move = setInterval(() => {
    const age = Date.now() - started;
    $('moving').style.left = Math.min(age, 1500) / 2 + 'px';
    if (age > 1500) clearInterval(move);
  }, 10);
</script>"#;

/// The log of one real click on the element `id`.
fn clicked(id: &str) -> String {
    format!("mousedown:{id}:true mouseup:{id}:true click:{id}:true")
}

#[test]
fn real_clicks_are_trusted_and_happen_once() {
    let guard = Guard::new("real-click");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write("pointer", POINTER);
    let log = "log.splice(0).join(' ')";
    // Each page is new, so `#late` is still hidden and `#moving` still moves.
    for (selector, id) in [
        ("#late", "late"),
        ("#moving", "moving"),
        ("#far", "far"),
        ("button", "go"),
        ("#host", "shadow"),
    ] {
        let text = guard.ok(&[&url, "--real-click", selector, "--eval", log]);
        assert_eq!(last(&text), clicked(id), "{selector}");
    }
    // The order on the command line counts. A scripted click is not trusted.
    let text = guard.ok(&[
        "--real-click",
        "#go",
        "--click",
        "#go",
        "--real-click",
        "#far",
        "--eval",
        log,
    ]);
    let expected = format!("{} click:go:false {}", clicked("go"), clicked("far"));
    assert_eq!(last(&text), expected);

    // Labels and their controls, whichever is on top.
    let clicks = ["--real-click", "#check", "--real-click", "#name"];
    guard.ok(&[&clicks[..], &["--eval", "1"]].concat());
    let state = "[document.querySelector('#check').checked, document.activeElement.id].join()";
    assert_eq!(guard.eval(state), "true,field");
    guard.eval(log);

    // A dialog does not repeat the click, and neither does an answer that is too late.
    let text = guard.ok(&["--real-click", "#ask", "--eval", log]);
    assert_eq!(last(&text), clicked("ask"));
    assert!(text.contains("\nconfirm: dismissed\n"), "{text}");
    let (code, text) = guard.session(&["--real-click", "#slow", "--timeout", "6"]);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains(
            "--real-click #slow: timed out after 6s after its input was sent, which can still take effect"
        ),
        "{text}"
    );
    assert_eq!(guard.eval(log), clicked("slow"));
    // The button is not down, so the next click is complete.
    let text = guard.ok(&["--real-click", "#go", "--eval", log]);
    assert_eq!(last(&text), clicked("go"));
    guard.finish();
}

#[test]
fn hovering_is_real_and_stays_for_the_next_action() {
    let guard = Guard::new("hover");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write("pointer", POINTER);
    let state = "log.join(' ') + ' ' + document.querySelector('#menu').matches(':hover')";
    let text = guard.ok(&[&url, "--hover", "#menu", "--eval", state]);
    assert_eq!(last(&text), "enter:true true");
    // The menu item can only be clicked while the mouse is over the menu.
    guard.ok(&["--hover", "#go", "--eval", "log.length = 0"]);
    let text = guard.ok(&[
        "--hover",
        "#menu",
        "--real-click",
        "#item",
        "--eval",
        "log.join(' ')",
    ]);
    assert_eq!(last(&text), format!("enter:true {}", clicked("item")));
    guard.finish();
}

#[test]
fn elements_the_mouse_cannot_reach_get_no_input() {
    let guard = Guard::new("unreachable");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write("pointer", POINTER);
    guard.ok(&[&url, "--eval", "1"]);
    let hidden = "the element did not become visible within 6s";
    let outside = "the element did not come into view within 6s";
    for (flag, selector, problem) in [
        ("--real-click", "#covered", "covered by div#cover\n"),
        ("--hover", "#covered", "covered by div#cover\n"),
        ("--real-click", "#veiled", "covered by div.veil\n"),
        ("--real-click", "#off", "the element is disabled"),
        ("--hover", "#off", "the element is disabled"),
        ("--real-click", "#inner", "the element is disabled"),
        ("--real-click", "#grouped", "the element is disabled"),
        ("--real-click", "#hidden", hidden),
        ("--hover", "#unseen", hidden),
        ("--real-click", "#away", outside),
        ("--real-click", "#absent", "no element matched within 6s"),
    ] {
        let (code, text) = guard.session(&[flag, selector, "--timeout", "6"]);
        assert_eq!(code, 1, "{text}");
        let message = format!("{flag} {selector}: {problem}");
        assert!(text.contains(&message), "{message}: {text}");
    }
    for (flag, value) in [
        ("--real-click", "p:::"),
        ("--hover", "p:::"),
        ("--select", "p:::=b"),
    ] {
        let (code, text) = guard.session(&[flag, value, "--timeout", "30"]);
        assert_eq!(code, 2, "{text}");
        let message = format!("invalid {flag} \"p:::\"");
        assert!(text.contains(&message), "{text}");
    }
    assert_eq!(guard.eval("log.length"), "0");
    guard.finish();
}

const SELECTS: &str = r#"
<select id=one name=q>
  <option value=a>Alpha</option><option value=b>Beta</option><option value="x=y">Equals</option>
  <option value=1>Same</option><option value=2>Same</option>
  <option value=Alpha>SECRET</option>
  <option value=off disabled>Off</option>
  <optgroup label=Group disabled><option value=in-group>In group</option></optgroup>
</select>
<select id=many multiple>
  <option value=a selected>A</option><option value=b selected>B</option><option value=c>C</option>
</select>
<select id=none disabled><option value=a>A</option><option value=b>B</option></select>
<p id=text>text</p>
<button id=copy onclick="log.push('copy:' + document.querySelector('#one').value)">copy</button>"#;

#[test]
fn options_are_selected_by_value_or_unique_label() {
    let guard = Guard::new("select");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write("select", SELECTS);
    let log = "log.splice(0).join(' ')";
    guard.ok(&[&url, "--eval", "1"]);
    for (value, expected) in [
        ("#one=b", "input:one:b change:one:b"),
        // Already selected, here by its label.
        ("#one=Beta", ""),
        ("#one=Equals", "input:one:x=y change:one:x=y"),
        ("[name=\"q\"]=a", "input:one:a change:one:a"),
        ("#one=x=y", "input:one:x=y change:one:x=y"),
        // A value comes before another option's label.
        ("#one=Alpha", "input:one:Alpha change:one:Alpha"),
        ("#one=2", "input:one:2 change:one:2"),
        // The only selected one, also where several can be.
        ("#many=b", "input:many:b change:many:b"),
        ("#many=b", ""),
        ("#many=C", "input:many:c change:many:c"),
    ] {
        let text = guard.ok(&["--select", value, "--eval", log]);
        assert_eq!(
            text.split_once("--- eval ---\n").unwrap().1.trim_end(),
            expected,
            "{value}"
        );
    }
    let selected = "[...document.querySelector('#many').selectedOptions].map(o => o.value).join()";
    assert_eq!(guard.eval(selected), "c");
    // In command-line order, with the focus on the select element.
    let text = guard.ok(&[
        "--select",
        "#one=a",
        "--click",
        "#copy",
        "--select",
        "#one=b",
        "--eval",
        "log.splice(0).filter(line => !line.includes('click')).join(' ') + ' ' + document.activeElement.id",
    ]);
    assert_eq!(
        last(&text),
        "input:one:a change:one:a copy:a input:one:b change:one:b one"
    );
    guard.finish();
}

#[test]
fn an_option_that_cannot_be_selected_changes_nothing() {
    let guard = Guard::new("select-errors");
    if !browser_available(&guard) {
        return;
    }
    let url = guard.write("select", SELECTS);
    guard.ok(&[&url, "--eval", "1"]);
    for (selector, option, problem) in [
        ("#one", "HIDDEN", "no option has this value or label"),
        // Neither part of a value nor another case will do.
        ("#one", "ALPHA", "no option has this value or label"),
        (
            "#one",
            "Same",
            "no option has this value, and several have this label",
        ),
        ("#one", "off", "the option is disabled"),
        ("#one", "In group", "the option is disabled"),
        ("#none", "b", "the element is disabled"),
        ("#text", "a", "not a select element"),
    ] {
        let value = format!("{selector}={option}");
        let (code, text) = guard.session(&["--select", &value, "--timeout", "30"]);
        assert_eq!(code, 1, "{value}: {text}");
        // The whole message: it holds neither the option asked for nor those of the page.
        let message = format!("error: --select {selector}: {problem}");
        assert_eq!(text.trim_end(), message);
    }
    let state = "[log.length, ...['one', 'many', 'none'].map(id => document.getElementById(id).value)].join()";
    assert_eq!(guard.eval(state), "0,a,a,a");
    guard.finish();
}
