//! Read a live page after optional actions: text, HTML, a script result, the accessibility
//! tree, console output and network requests.
use crate::{
    capture::{invalid_selector, one_shot, OnDialog, Tab, Theme},
    failed, input, Error, Result,
};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub struct Options<'a> {
    /// Always set without `--session`; `None` keeps a session tab on its current page.
    pub url: Option<&'a str>,
    pub size: (u32, u32),
    pub theme: Option<Theme>,
    /// `Some(None)` is the whole body; `Some(Some(selector))` one element.
    pub text: Option<Option<&'a str>>,
    pub html: Option<&'a str>,
    pub eval: Option<&'a str>,
    pub console: bool,
    pub actions: &'a [Action],
    pub wait_ms: u64,
    pub wait_for: Option<&'a str>,
    pub timeout: Duration,
    /// A named tab of the session. `tab`, `tabs` and `close_tab` come only with `--session`.
    pub tab: Option<&'a str>,
    /// List the session's tabs. `tabs` and `close_tab` come alone: no URL, actions or output.
    pub tabs: bool,
    pub close_tab: Option<&'a str>,
    /// `Some(None)` is the whole page; `Some(Some(selector))` one element.
    pub a11y: Option<Option<&'a str>>,
    pub network: bool,
    pub on_dialog: OnDialog,
}

/// Longest console line kept; stack-heavy messages are clipped.
const CONSOLE_CHARS: usize = 400;
/// Console lines kept: the first half and the last half of them.
const MAX_CONSOLE: usize = 5000;
/// Longest text, in bytes, that is searched for URLs and tokens. Only the start of a longer
/// console message is searched and shown.
const MAX_REDACTED: usize = 4 << 10;
/// How long a found element may stay covered, disabled or otherwise unusable, e.g. behind
/// a spinner.
const SETTLE: Duration = Duration::from_secs(1);
/// How long a dialog may take to close before a mouse button or key is released, and the
/// release of the button to be answered, if the deadline passes.
const RELEASE_GRACE: Duration = Duration::from_millis(500);

pub enum Action {
    Click(String),
    /// Role and whole name.
    ClickRole(String, String),
    RealClick(String),
    Hover(String),
    Fill(String, String),
    /// Selector, and the value or label of an option.
    Select(String, String),
    Press(String),
    /// Source and target selectors.
    Drag(String, String),
}

pub fn actions_from_args(args: impl Iterator<Item = String>) -> Result<Vec<Action>> {
    let mut args = args.peekable();
    let mut actions = Vec::new();
    while let Some(arg) = args.next() {
        if arg == "--" {
            break;
        }
        let (flag, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(a, b)| (a, Some(b.to_owned())));
        if flag == "--drag" {
            // Like clap, two separate values; `--drag=FROM TO` is refused.
            let pair = match inline {
                None => args.next().zip(args.next()),
                Some(_) => None,
            };
            let (from, to) = pair.ok_or_else(|| input("--drag needs two values: FROM TO"))?;
            actions.push(Action::Drag(from, to));
        } else if [
            "--click",
            "--click-role",
            "--real-click",
            "--hover",
            "--fill",
            "--select",
            "--press",
        ]
        .contains(&flag)
        {
            let value = inline
                .or_else(|| args.next())
                .ok_or_else(|| input(format!("{flag} needs a value")))?;
            actions.push(match flag {
                "--click" => Action::Click(value),
                "--click-role" => {
                    let (role, name) = a11y::parse_target(&value)?;
                    Action::ClickRole(role, name)
                }
                "--real-click" => Action::RealClick(value),
                "--hover" => Action::Hover(value),
                "--select" => {
                    let (selector, option) =
                        split_fill(&value).ok_or_else(|| input("--select expects CSS=VALUE"))?;
                    Action::Select(selector.into(), option.into())
                }
                "--fill" => {
                    let (selector, text) =
                        split_fill(&value).ok_or_else(|| input("--fill expects CSS=TEXT"))?;
                    Action::Fill(selector.into(), text.into())
                }
                _ => {
                    validate_key(&value)?;
                    Action::Press(value)
                }
            });
        } else if inline.is_none()
            && ([
                "--session",
                "--tab",
                "--close-tab",
                "--html",
                "--eval",
                "--size",
                "--theme",
                "--wait",
                "--wait-for",
                "--timeout",
                "--dialog",
            ]
            .contains(&flag)
                || (flag == "--text" && args.peek().is_some_and(|s| !s.starts_with('-'))))
        {
            args.next();
        }
    }
    Ok(actions)
}

/// The selector and the text of a `--fill` or `--select` value.
fn split_fill(value: &str) -> Option<(&str, &str)> {
    let mut quote = None;
    let mut brackets = 0usize;
    let mut escaped = false;
    for (i, ch) in value.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '[' => brackets += 1,
            ']' => brackets = brackets.saturating_sub(1),
            '=' if brackets == 0 => return Some((&value[..i], &value[i + 1..])),
            _ => {}
        }
    }
    None
}

fn validate_key(key: &str) -> Result<()> {
    if key.chars().count() == 1
        || [
            "Enter",
            "Tab",
            "Escape",
            "Backspace",
            "Delete",
            "Space",
            "ArrowUp",
            "ArrowDown",
            "ArrowLeft",
            "ArrowRight",
            "Home",
            "End",
            "PageUp",
            "PageDown",
        ]
        .contains(&key)
    {
        Ok(())
    } else {
        Err(input("--press expects a character or Enter, Tab, Escape, Backspace, Delete, Space, ArrowUp, ArrowDown, ArrowLeft, ArrowRight, Home, End, PageUp, PageDown"))
    }
}

fn press(tab: &mut Tab, key: &str) -> Result<()> {
    let actual = if key == "Space" { " " } else { key };
    let (code, virtual_key) = match key {
        "Enter" => ("Enter".into(), 13),
        "Tab" => ("Tab".into(), 9),
        "Escape" => ("Escape".into(), 27),
        "Backspace" => ("Backspace".into(), 8),
        "Delete" => ("Delete".into(), 46),
        "Space" | " " => ("Space".into(), 32),
        "ArrowUp" => ("ArrowUp".into(), 38),
        "ArrowDown" => ("ArrowDown".into(), 40),
        "ArrowLeft" => ("ArrowLeft".into(), 37),
        "ArrowRight" => ("ArrowRight".into(), 39),
        "Home" => ("Home".into(), 36),
        "End" => ("End".into(), 35),
        "PageUp" => ("PageUp".into(), 33),
        "PageDown" => ("PageDown".into(), 34),
        _ if key.len() == 1 && key.as_bytes()[0].is_ascii_alphabetic() => {
            let upper = key.to_ascii_uppercase();
            (format!("Key{upper}"), upper.as_bytes()[0] as u32)
        }
        _ if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() => {
            (format!("Digit{key}"), key.as_bytes()[0] as u32)
        }
        _ => (String::new(), 0),
    };
    let event_text = match key {
        "Enter" => "\r",
        "Tab" => "\t",
        _ => "",
    };
    let character = actual.chars().count() == 1;
    // A character can be a part of a password or PIN, so errors do not show it.
    let shown = if character && key != "Space" {
        "(one character)"
    } else {
        key
    };
    // One from an earlier action may still be open.
    let _ = tab.settle_dialogs();
    let down = tab.call(
        "Input.dispatchKeyEvent",
        json!({"type":"keyDown", "key":actual, "code":code, "windowsVirtualKeyCode":virtual_key, "text":event_text}),
    );
    if !tab.call_sent() {
        // Then there is nothing to release.
        let when = " before its input was sent";
        return match down {
            Err(e) => Err(step_failed(tab, "--press", shown, when, e)),
            Ok(_) => Ok(()),
        };
    }
    let mut dialog = dialog_at_reply(tab, &down);
    let typed = if down.is_ok() && dialog.is_none() && character {
        let typed = tab.call(
            "Input.dispatchKeyEvent",
            json!({"type":"char", "key":actual, "code":code, "windowsVirtualKeyCode":virtual_key, "text":actual}),
        );
        dialog = dialog_at_reply(tab, &typed);
        typed
    } else {
        Ok(Value::Null)
    };
    // The page ignores input while a dialog is open, for example one that the key opened
    // later. So the release waits for open dialogs.
    let closed = tab.with_grace(RELEASE_GRACE, Tab::catch_up);
    // Sent in any case, also after the deadline, so that the key is not left down. It is
    // never sent twice: the page could take that for another key.
    let up = tab.with_grace(Duration::ZERO, |tab| {
        tab.release(
            "Input.dispatchKeyEvent",
            json!({"type":"keyUp", "key":actual, "code":code, "windowsVirtualKeyCode":virtual_key}),
        )
    });
    let held = dialog_at_reply(tab, &up);
    let when = " after its input was sent, which can still take effect";
    match down.and(typed).and(closed).and(up) {
        Err(e) => Err(step_failed(tab, "--press", shown, when, e)),
        Ok(_) => check_taken("--press", shown, dialog, held, "key"),
    }
}

/// The kind of the dialog that was open when the browser sent `reply`, the result of the
/// last call, which was an input. If there is one, the page may have ignored the input:
/// while a dialog is open, the browser drops input and replies at once. If the input opens
/// the dialog itself, the reply comes only after the dialog was closed. The reply to input
/// that the page did get can also come after another dialog opens, so this never proves
/// that the input was ignored, and nothing is sent again because of it.
fn dialog_at_reply<T>(tab: &Tab, reply: &Result<T>) -> Option<&'static str> {
    tab.dialog().filter(|_| reply.is_ok())
}

/// Fail if the page may have ignored a part of an action. `input` and `release` are the
/// results of `dialog_at_reply` for the input before the release of `what`, and for it.
fn check_taken(
    flag: &str,
    selector: &str,
    input: Option<&str>,
    release: Option<&str>,
    what: &str,
) -> Result<()> {
    let Some(kind) = input.or(release) else {
        return Ok(());
    };
    let more = match release {
        Some(_) => format!(", and the {what} can still be down"),
        None => String::new(),
    };
    Err(because(
        "refused",
        failed(format!(
            "{flag} {selector}: a dialog ({kind}) was open, so the page may have ignored \
             the input{more}"
        )),
    ))
}

/// The steps of `--click` and `--fill`. `script(false)` changes nothing and returns
/// `missing` or `found`. `script(true)` can change the page unless it returns `missing`,
/// and only after that answer is it sent again. Returns its result. `what` is what it does.
fn change(
    tab: &mut Tab,
    flag: &str,
    selector: &str,
    what: &str,
    script: impl Fn(bool) -> String,
) -> Result<String> {
    let quoted = serde_json::to_string(selector)?;
    // Whether the last answer was that the element exists.
    let mut found = None;
    loop {
        let commit = found == Some(true);
        match tab.eval(script(commit)) {
            Ok(Value::String(state)) => match state.as_str() {
                "found" => {
                    found = Some(true);
                    continue;
                }
                "missing" => found = Some(false),
                _ => return Ok(state),
            },
            Ok(_) => {
                return Err(because(
                    "browser",
                    failed(format!(
                        "{flag} {selector}: unexpected answer from the page"
                    )),
                ))
            }
            Err(e) if e.reason.is_some() => return Err(e),
            // The script ran, so this is an answer, also after the deadline.
            Err(e) if e.message.starts_with("page script failed: ") => {
                return Err(invalid_selector(e, flag, &quoted));
            }
            Err(e) if commit => {
                let when = if tab.call_sent() {
                    " after its script was sent, which can still take effect".into()
                } else {
                    format!(" before {what} was sent")
                };
                return Err(step_failed(tab, flag, selector, &when, e));
            }
            // The deadline can pass inside the call. Dialogs block the page's scripts, so
            // after one, nothing is known about the element.
            Err(_) if Instant::now() >= tab.deadline => {
                return Err(if tab.dialog().is_some() || tab.dialog_during_call() {
                    no_answer(tab, flag, selector, "")
                } else if found.is_some() {
                    not_matched(tab, flag, selector)
                } else if tab.call_sent() {
                    no_answer(tab, flag, selector, "")
                } else {
                    too_late(tab, flag, selector, &format!(" before {what} was sent"))
                });
            }
            Err(e) => return Err(e),
        }
        if Instant::now() >= tab.deadline {
            return Err(not_matched(tab, flag, selector));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn not_matched(tab: &Tab, flag: &str, selector: &str) -> Error {
    because(
        "not_found",
        failed(format!(
            "{flag} {selector}: no element matched within {}s",
            tab.timeout.as_secs()
        )),
    )
}

/// The error of an action when the page did not answer by the deadline.
fn no_answer(tab: &Tab, flag: &str, selector: &str, when: &str) -> Error {
    let seconds = tab.timeout.as_secs();
    let cause = match tab.dialog() {
        Some(kind) => format!("a dialog ({kind}) blocks the page"),
        None => "the page did not answer (raise --timeout)".into(),
    };
    because(
        "timeout",
        failed(format!(
            "{flag} {selector}: timed out after {seconds}s{when}: {cause}"
        )),
    )
}

/// The error of the step of an action that can change the page. `when` says whether that
/// step was sent.
fn step_failed(tab: &Tab, flag: &str, selector: &str, when: &str, error: Error) -> Error {
    if error.reason.is_some() {
        return error;
    }
    if Instant::now() >= tab.deadline {
        return if tab.call_sent() || tab.dialog().is_some() {
            no_answer(tab, flag, selector, when)
        } else {
            too_late(tab, flag, selector, when)
        };
    }
    because(
        "browser",
        failed(format!(
            "{flag} {selector}: failed{when}: {}",
            error.message
        )),
    )
}

/// The error of an action when the deadline passed, but not because of the page.
fn too_late(tab: &Tab, flag: &str, selector: &str, when: &str) -> Error {
    let seconds = tab.timeout.as_secs();
    because(
        "timeout",
        failed(format!(
            "{flag} {selector}: timed out after {seconds}s{when} (raise --timeout)"
        )),
    )
}

fn fill(tab: &mut Tab, selector: &str, value: &str) -> Result<()> {
    let quoted = serde_json::to_string(selector)?;
    let value = serde_json::to_string(value)?;
    let script = |commit: bool| {
        format!("(()=>{{const e=document.querySelector({quoted});if(!e)return 'missing';if(!{commit})return 'found';if(e instanceof HTMLInputElement&&['checkbox','radio','file','button','submit','image','reset','hidden','range','color'].includes(e.type))return 'invalid';e.scrollIntoView({{block:'nearest'}});e.focus();if(e instanceof HTMLInputElement||e instanceof HTMLTextAreaElement){{const p=e instanceof HTMLInputElement?HTMLInputElement.prototype:HTMLTextAreaElement.prototype;Object.getOwnPropertyDescriptor(p,'value').set.call(e,{value})}}else if(e.isContentEditable){{e.textContent={value}}}else return 'invalid';e.dispatchEvent(new Event('input',{{bubbles:true}}));e.dispatchEvent(new Event('change',{{bubbles:true}}));return 'ok'}})()")
    };
    match change(tab, "--fill", selector, "the change", script)?.as_str() {
        "invalid" => Err(failed(format!("--fill {selector}: not a text field"))),
        _ => Ok(()),
    }
}

pub fn run(options: &Options) -> Result<String> {
    one_shot(options.timeout, options.on_dialog, |tab| {
        read(tab, options, None, "")
    })
}

/// Everything after the tab exists: emulate, load (when a URL is given), clicks, waits and
/// the output sections. `since` (ms since the epoch) drops older console messages, which
/// `Runtime.enable` replays on a tab that was already open; `suffix` ends the header line.
pub fn read(tab: &mut Tab, options: &Options, since: Option<f64>, suffix: &str) -> Result<String> {
    let mut done = 0;
    let result = match read_sections(tab, options, since, suffix, &mut done) {
        Ok(mut sections) => {
            // Last, so that dialogs opened by `--eval` are listed too.
            sections.splice(1..1, tab.finish_dialogs());
            Ok(sections.join("\n"))
        }
        Err(mut e) => {
            e = e.in_phase("page_read");
            // Not repeating them can matter, for example for a form that was sent. The
            // first line stays the error, also for the statistics.
            if done > 0 {
                let total = options.actions.len();
                let noun = if total == 1 { "action" } else { "actions" };
                let line = format!("\n{done} of {total} {noun} completed before this error");
                e.message.push_str(&line);
            }
            Err(tab.finish_failed(e))
        }
    };
    if !options.network {
        return result;
    }
    // Script errors and the browser's own messages can quote URLs.
    result.map_err(|e| Error {
        message: network::redact_text(&e.message),
        ..e
    })
}

/// An error whose stats category is set here: messages that hold selectors or names could
/// match any word the text classifier looks for.
pub(crate) fn because(reason: &'static str, error: Error) -> Error {
    Error {
        reason: Some(reason),
        ..error
    }
}

/// Text on one line without control characters, clipped to `max` characters.
pub(crate) fn flat(text: &str, max: usize) -> String {
    let words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect();
    network::clip(&words.join(" "), max)
}

/// The header line, then the lines of each section. `done` counts the completed actions.
fn read_sections(
    tab: &mut Tab,
    options: &Options,
    since: Option<f64>,
    suffix: &str,
    done: &mut usize,
) -> Result<Vec<String>> {
    tab.emulate(options.size, options.theme, false)
        .map_err(|e| e.in_phase("tab_setup"))?;
    if options.console {
        tab.watch_console(Console::new(since, options.network))
            .map_err(|e| e.in_phase("tab_setup"))?;
    }
    if options.network {
        tab.watch_network().map_err(|e| e.in_phase("tab_setup"))?;
    }
    if let Some(url) = options.url {
        tab.load(url)?;
    }
    for action in options.actions {
        match action {
            Action::Click(selector) => click(tab, selector),
            Action::ClickRole(role, name) => click_role::run(tab, role, name),
            Action::RealClick(selector) => pointer::click(tab, selector),
            Action::Hover(selector) => pointer::hover(tab, selector),
            Action::Select(selector, option) => select(tab, selector, option),
            Action::Fill(selector, value) => fill(tab, selector, value),
            Action::Press(key) => press(tab, key),
            Action::Drag(from, to) => drag::run(tab, from, to, options.size),
        }
        .map_err(|e| e.in_phase("action"))?;
        *done += 1;
        // Let handlers and the re-render they start run before the next step. `drag::run`
        // has done that.
        if !matches!(action, Action::Fill(..) | Action::Drag(..)) {
            tab.pause(50).map_err(|e| e.in_phase("action"))?;
        }
    }
    if let Some(selector) = options.wait_for {
        tab.wait_for(selector, "--wait-for")
            .map_err(|e| e.in_phase("selector"))?;
    }
    tab.pause(options.wait_ms).map_err(|e| e.in_phase("wait"))?;
    let text_only = options.html.is_none()
        && options.eval.is_none()
        && !options.console
        && options.a11y.is_none()
        && !options.network;
    let body_only = text_only && options.text.is_none_or(|selector| selector.is_none());
    let head = tab.eval(if body_only {
        "[document.title, location.href, document.body ? document.body.innerText : null]".into()
    } else {
        "[document.title, location.href]".into()
    })?;
    let (width, height) = options.size;
    let (mut title, mut url) = (
        head[0].as_str().unwrap_or_default().to_owned(),
        head[1]
            .as_str()
            .or(options.url)
            .unwrap_or_default()
            .to_owned(),
    );
    if options.network {
        (title, url) = (network::redact_text(&title), network::redact_url(&url));
    }
    let mut sections = vec![format!(
        "{} · {url} · {width}×{height}{suffix}",
        if title.is_empty() {
            "(no title)"
        } else {
            &title
        }
    )];
    // Default when nothing is asked for: the visible text of the page.
    let text = match options.text {
        None if text_only => Some(None),
        other => other,
    };
    if let Some(console) = tab.console() {
        sections.extend(console.lines());
    }
    // Filled in last, so that requests started by `--eval` are listed too.
    let network_at = sections.len();
    if let Some(expression) = options.eval {
        let result = tab.eval_raw(expression.to_owned())?;
        sections.push("--- eval ---".into());
        sections.push(render_value(&result));
    }
    if let Some(selector) = options.html {
        let html = element_property(tab, Some(selector), "outerHTML", "--html")?;
        sections.push(format!("--- html {selector} ---"));
        sections.push(html);
    }
    if let Some(selector) = options.a11y {
        sections.extend(a11y::section(tab, selector)?);
    }
    if let Some(selector) = text {
        let body = if body_only {
            head[2]
                .as_str()
                .ok_or_else(|| input("--text: no element matches body"))?
                .trim_end()
                .to_owned()
        } else {
            element_property(tab, selector, "innerText", "--text")?
        };
        sections.push(format!("--- text {} ---", selector.unwrap_or("body")));
        sections.push(body);
    }
    if let Some(log) = tab.network() {
        sections.splice(network_at..network_at, log.lines());
    }
    Ok(sections)
}

/// Wait for `selector` to exist, then click it as a user would (scrolled into view).
fn click(tab: &mut Tab, selector: &str) -> Result<()> {
    let quoted = serde_json::to_string(selector)?;
    let script = |commit: bool| {
        format!(
            "(()=>{{const e=document.querySelector({quoted});if(!e)return 'missing';\
             if(!{commit})return 'found';\
             e.scrollIntoView({{block:'nearest'}});e.focus();e.click();return 'ok'}})()"
        )
    };
    change(tab, "--click", selector, "the click", script)?;
    Ok(())
}

fn element_property(
    tab: &mut Tab,
    selector: Option<&str>,
    property: &str,
    flag: &str,
) -> Result<String> {
    let target = match selector {
        Some(selector) => format!(
            "document.querySelector({})",
            serde_json::to_string(selector)?
        ),
        None => "document.body".into(),
    };
    let quoted = serde_json::to_string(selector.unwrap_or("body"))?;
    let value = tab
        .eval(format!(
            "(()=>{{const e={target};return e?e.{property}:null}})()"
        ))
        .map_err(|e| invalid_selector(e, flag, &quoted))?;
    match value {
        Value::String(text) => Ok(text.trim_end().to_owned()),
        _ => Err(input(format!(
            "{flag}: no element matches {}",
            selector.unwrap_or("body")
        ))),
    }
}

/// A `Runtime.evaluate` result: strings raw, other values as compact JSON.
pub fn render_value(result: &Value) -> String {
    match &result["value"] {
        Value::String(text) => text.clone(),
        Value::Null if result["type"] == "undefined" => "undefined".into(),
        Value::Null if result.get("value").is_none() => result["description"]
            .as_str()
            .unwrap_or("(not serializable)")
            .to_owned(),
        value => value.to_string(),
    }
}

/// The console output of a page. A page can log any number of messages of any size, so
/// each becomes a short line when it arrives, and only the first and last lines are kept.
pub(crate) struct Console {
    /// Older messages are skipped (ms since the epoch).
    since: Option<f64>,
    redact: bool,
    first: Vec<String>,
    last: VecDeque<String>,
    /// How many lines between these were dropped, and how many of them were errors.
    dropped: usize,
    dropped_errors: usize,
}

impl Console {
    pub(crate) fn new(since: Option<f64>, redact: bool) -> Self {
        Self {
            since,
            redact,
            first: Vec::new(),
            last: VecDeque::new(),
            dropped: 0,
            dropped_errors: 0,
        }
    }

    /// Drop all messages so far.
    pub(crate) fn clear(&mut self) {
        *self = Self::new(self.since, self.redact);
    }

    /// Take in an event.
    pub(crate) fn event(&mut self, event: &Value) {
        let times = self.since.zip(event_time(event));
        if times.is_some_and(|(since, time)| time < since) {
            return;
        }
        let Some(line) = console_line(event, self.redact) else {
            return;
        };
        if self.first.len() < MAX_CONSOLE / 2 {
            self.first.push(line);
            return;
        }
        self.last.push_back(line);
        if self.last.len() > MAX_CONSOLE / 2 {
            let dropped = self.last.pop_front().unwrap_or_default();
            let errors = ["error: ", "exception: ", "assert: "];
            self.dropped += 1;
            self.dropped_errors += usize::from(errors.iter().any(|e| dropped.starts_with(e)));
        }
    }

    /// The output section.
    pub(crate) fn lines(&self) -> Vec<String> {
        let total = self.first.len() + self.dropped + self.last.len();
        let mut lines = vec![format!("--- console: {total} ---")];
        lines.extend(self.first.iter().cloned());
        if self.dropped > 0 {
            lines.push(format!(
                "({} messages left out here, {} of them errors)",
                self.dropped, self.dropped_errors
            ));
        }
        lines.extend(self.last.iter().cloned());
        lines
    }
}

/// The line for a console call, an uncaught exception or a browser log entry (a failed
/// request, CSP, …). `redact` treats the URLs in it like those of `--network`.
fn console_line(event: &Value, redact: bool) -> Option<String> {
    let location = |url: &Value, line: &Value| match url.as_str().filter(|_| redact) {
        Some(url) => location(&json!(network::redact_url(url)), line),
        None => location(url, line),
    };
    let message = |text: String| {
        if redact {
            network::redact_start(&text)
        } else {
            text
        }
    };
    let params = &event["params"];
    let line = match event["method"].as_str() {
        Some("Runtime.consoleAPICalled") => {
            let args: Vec<String> = params["args"]
                .as_array()
                .map(|args| args.iter().map(render_value).collect())
                .unwrap_or_default();
            let frame = &params["stackTrace"]["callFrames"][0];
            format!(
                "{}: {}{}",
                params["type"].as_str().unwrap_or("log"),
                message(args.join(" ")),
                location(&frame["url"], &frame["lineNumber"])
            )
        }
        Some("Runtime.exceptionThrown") => {
            let details = &params["exceptionDetails"];
            let text = details["exception"]["description"]
                .as_str()
                .or(details["text"].as_str())
                .unwrap_or("exception");
            format!(
                "exception: {}{}",
                message(text.to_owned()).lines().next().unwrap_or_default(),
                location(&details["url"], &details["lineNumber"])
            )
        }
        Some("Log.entryAdded") => {
            let entry = &params["entry"];
            // The browser asks for a favicon on its own; its 404 says nothing about the page.
            if entry["url"]
                .as_str()
                .is_some_and(|u| u.ends_with("/favicon.ico"))
            {
                return None;
            }
            let text = message(entry["text"].as_str().unwrap_or_default().to_owned());
            // `… a status of 404 (REASON)`: the reason is free text from the server. It is
            // cut off after the redaction, which needs all of a login.
            let text = match text.split_once(" (") {
                Some((status, _)) if redact && status.contains(" with a status of ") => status,
                _ => text.as_str(),
            };
            format!(
                "{}: {}{}",
                entry["level"].as_str().unwrap_or("log"),
                text,
                location(&entry["url"], &entry["lineNumber"])
            )
        }
        _ => return None,
    };
    Some(clip(&line))
}

/// When a console event happened, in ms since the epoch (`Runtime.Timestamp`).
fn event_time(event: &Value) -> Option<f64> {
    let params = &event["params"];
    params["timestamp"]
        .as_f64()
        .or(params["entry"]["timestamp"].as_f64())
}

/// ` (app.js:12)`: the file name and 1-based line, or nothing when unknown.
fn location(url: &Value, line: &Value) -> String {
    let Some(url) = url.as_str().filter(|u| !u.is_empty()) else {
        return String::new();
    };
    let trimmed = url.trim_end_matches('/');
    let name = trimmed
        .rsplit('/')
        .next()
        .filter(|n| !n.is_empty())
        .unwrap_or(url);
    match line.as_u64() {
        Some(line) => format!(" ({name}:{})", line + 1),
        None => format!(" ({name})"),
    }
}

fn clip(line: &str) -> String {
    let line = line.replace(['\r', '\n'], " ");
    if line.chars().count() <= CONSOLE_CHARS {
        return line;
    }
    let mut clipped: String = line.chars().take(CONSOLE_CHARS).collect();
    clipped.push('…');
    clipped
}

/// The scripts of one action. They run in an isolated world in the page's main frame, like
/// those of browser extensions: it shares the page's elements and their events, but page
/// code cannot replace its functions. A new page ends it, and then the next script gets a
/// new one.
struct World {
    context: Option<Value>,
    /// Marks the current world: the id of one that has ended can mean another one in a new
    /// page. It is made of `started` and `count`, how many worlds there were.
    key: String,
    started: u128,
    count: u32,
    /// The last result of a check.
    previous: Value,
    /// What the checks that were answered say about the element: the result to report if
    /// the deadline passes before the action goes on.
    problem: Option<Value>,
}

impl World {
    fn new() -> Self {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        Self {
            context: None,
            key: String::new(),
            started: now.unwrap_or_default().as_nanos(),
            count: 0,
            previous: Value::Null,
            problem: None,
        }
    }

    /// The value of `script`, an expression with a `state`. It is `lost` if the world has
    /// ended, and then the script did not run.
    /// The first script in a new world must change nothing, as it can run elsewhere.
    fn eval(&mut self, tab: &mut Tab, script: &str) -> Result<Value> {
        // Taken out, so that after an error the next call makes a new world.
        let (context, check, page) = match self.context.take() {
            Some(context) => {
                let check = format!("globalThis.bykitWorld==={}", self.key);
                (context, check, None)
            }
            None => {
                let frame = main_frame(tab)?;
                let options = json!({"frameId": frame["id"], "worldName": "bykit"});
                let world = tab.call("Page.createIsolatedWorld", options)?;
                self.count += 1;
                self.key = format!("'{:x}-{}'", self.started, self.count);
                let check = format!("self===top&&(globalThis.bykitWorld={},true)", self.key);
                let context = world["executionContextId"].clone();
                (context, check, Some(frame["loaderId"].clone()))
            }
        };
        let seen = tab.eval_in(&context, format!("{check}?{script}:{{state:'lost'}}"))?;
        if seen["state"] == "lost" {
            return Ok(seen);
        }
        // If the page was replaced before its first script ran, the id can already have
        // meant another world, even one of page code. The old page never comes back with
        // a new world, so if it is still there, the script ran in the right one.
        if let Some(page) = page {
            if main_frame(tab)?["loaderId"] != page {
                return Ok(json!({"state": "lost"}));
            }
        }
        self.context = Some(context);
        Ok(seen)
    }
}

/// The page's main frame. Its `loaderId` changes with each new page.
fn main_frame(tab: &mut Tab) -> Result<Value> {
    let tree = tab.call("Page.getFrameTree", json!({}))?;
    Ok(tree["frameTree"]["frame"].clone())
}

/// Run `script`, which changes nothing but the scroll position and returns `{state, …}`,
/// until the state is `ok` and `done(previous result, result)` is true. An element that is
/// missing, hidden, moving or out of view has until the deadline, any other problem only
/// `SETTLE`.
fn poll(
    tab: &mut Tab,
    world: &mut World,
    flag: &str,
    selector: &str,
    script: &str,
    done: impl Fn(&Value, &Value) -> bool,
) -> Result<Value> {
    let quoted = serde_json::to_string(selector)?;
    let mut since: Option<Instant> = None;
    loop {
        let seen = match world.eval(tab, script) {
            Ok(seen) => seen,
            Err(e) if e.reason.is_some() => return Err(e),
            // The script ran, so this is an answer, also after the deadline.
            Err(e) if e.message.starts_with("page script failed: ") => {
                return Err(invalid_selector(e, flag, &quoted));
            }
            // The deadline passed before this check was sent or answered. That says nothing
            // about the element, so what earlier checks found still counts.
            Err(_) if Instant::now() >= tab.deadline => {
                return Err(match &world.problem {
                    Some(problem) if tab.dialog().is_none() => {
                        unusable(tab, flag, selector, problem)
                    }
                    _ => no_answer(tab, flag, selector, ""),
                });
            }
            // An error from the browser starts with the method: the page was just replaced.
            Err(e)
                if ["Page.", "Runtime."]
                    .iter()
                    .any(|d| e.message.starts_with(d)) =>
            {
                json!({"state": "lost", "why": e.message})
            }
            Err(e) => return Err(invalid_selector(e, flag, &quoted)),
        };
        let previous = std::mem::replace(&mut world.previous, seen.clone());
        let state = seen["state"].as_str().unwrap_or_default();
        if state == "ok" && done(&previous, &seen) {
            world.problem = Some(json!({"state": "unchecked"}));
            return Ok(seen);
        }
        world.problem = match state {
            "ok" if previous["state"] == "ok" => Some(json!({"state": "moving"})),
            // Nothing is wrong so far, but it has to be at the same place again.
            "ok" => Some(json!({"state": "unchecked"})),
            // No answer either.
            "lost" if world.problem.is_some() => world.problem.take(),
            _ => Some(seen.clone()),
        };
        if state == "ok" || until_deadline(state) {
            since = None;
        } else if since.get_or_insert_with(Instant::now).elapsed() >= SETTLE {
            return Err(unusable(tab, flag, selector, &seen));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Whether `poll` waits for this state to change until the deadline.
fn until_deadline(state: &str) -> bool {
    ["missing", "hidden", "empty", "outside", "moving"].contains(&state)
}

/// The error for an element that `poll` waited for. `seen` is a result of the script or a
/// state that `poll` made from several.
fn unusable(tab: &Tab, flag: &str, selector: &str, seen: &Value) -> Error {
    let state = seen["state"].as_str().unwrap_or_default();
    if state == "unchecked" {
        return too_late(tab, flag, selector, " before it could be checked again");
    }
    let (reason, problem) = match state {
        "missing" => ("not_found", "no element matched"),
        "hidden" => ("refused", "the element did not become visible"),
        "empty" => ("refused", "the element did not get a size"),
        "outside" => ("refused", "the element did not come into view"),
        "moving" => ("refused", "the element did not stop moving"),
        "covered" => ("refused", "covered by "),
        "disabled" => ("refused", "the element is disabled"),
        "native-list" => (
            "refused",
            "a click would open a native list, which bykit cannot use (use --select)",
        ),
        "file-input" => (
            "refused",
            "a click would open a file dialog, which bykit cannot use",
        ),
        "not-select" => ("refused", "not a select element"),
        "no-option" => ("not_found", "no option has this value or label"),
        "same-label" => (
            "multiple_matches",
            "no option has this value, and several have this label",
        ),
        "option-disabled" => ("refused", "the option is disabled"),
        "lost" => ("browser", "the page could not be checked: "),
        _ => ("browser", "unexpected answer from the page"),
    };
    let more = match state {
        "covered" => flat(seen["by"].as_str().unwrap_or_default(), 60),
        "lost" => seen["why"].as_str().unwrap_or("it was replaced").to_owned(),
        _ if until_deadline(state) => format!(" within {}s", tab.timeout.as_secs()),
        _ => String::new(),
    };
    because(
        reason,
        failed(format!("{flag} {selector}: {problem}{more}")),
    )
}

/// `(selector, wanted, commit)`: find one option and, with `commit`, choose it. No page
/// code can run between the checks and the choice, so a state other than `ok` means that
/// nothing was changed. The element gets no focus: a focus handler could change the
/// options, or replace the element.
const SELECT: &str = r#"
const e=Document.prototype.querySelector.call(document,selector);
if(!e)return{state:'missing'};
if(!(e instanceof HTMLSelectElement))return{state:'not-select'};
if(e.matches(':disabled'))return{state:'disabled'};
const all=[...e.options];
let option=all.find(o=>o.value===wanted);
if(!option){
 const named=all.filter(o=>o.label===wanted);
 if(named.length!==1)return{state:named.length?'same-label':'no-option'};
 option=named[0]}
if(option.disabled||option.closest('optgroup')?.disabled)return{state:'option-disabled'};
if(!commit)return{state:'ok'};
e.scrollIntoView({block:'nearest'});
const chosen=[...e.selectedOptions];
if(chosen.length!==1||chosen[0]!==option){
 e.selectedIndex=option.index;
 e.dispatchEvent(new Event('input',{bubbles:true}));
 e.dispatchEvent(new Event('change',{bubbles:true}))}
return{state:'ok'}"#;

/// Wait for the select element and the option, then make it the only selected one. Neither
/// the option asked for nor the page's options are ever part of an error.
fn select(tab: &mut Tab, selector: &str, option: &str) -> Result<()> {
    let flag = "--select";
    let (quoted, wanted) = (
        serde_json::to_string(selector)?,
        serde_json::to_string(option)?,
    );
    let script = |commit: bool| {
        format!("((selector,wanted,commit)=>{{{SELECT}}})({quoted},{wanted},{commit})")
    };
    let mut world = World::new();
    loop {
        poll(tab, &mut world, flag, selector, &script(false), |_, _| true)?;
        // Only this can change the page. After an error it is never sent again.
        match world.eval(tab, &script(true)) {
            Ok(seen) if seen["state"] == "ok" => return Ok(()),
            // The page has changed since the check, and the script did nothing.
            Ok(seen) if seen["state"].is_string() => {
                world.problem = Some(seen);
                tab.pause(50)?;
            }
            // Without a state, it is unknown what the script did.
            unknown => {
                let e = unknown
                    .err()
                    .unwrap_or_else(|| failed("unexpected answer from the page"));
                let when = if tab.call_sent() {
                    " after its script was sent, which can still take effect"
                } else {
                    " before the change was sent"
                };
                return Err(step_failed(tab, flag, selector, when, e));
            }
        }
    }
}

type Point = [f64; 2];

/// The parameters of `Input.dispatchMouseEvent`. `buttons` is 1 while the left button is
/// down after the event.
fn mouse_event(kind: &str, [x, y]: Point, buttons: u32) -> Value {
    let moving = kind == "mouseMoved";
    let button = if moving && buttons == 0 {
        "none"
    } else {
        "left"
    };
    json!({"type": kind, "x": x, "y": y, "button": button, "buttons": buttons,
        "clickCount": u32::from(!moving)})
}

fn mouse(tab: &mut Tab, kind: &str, point: Point, buttons: u32) -> Result<()> {
    let event = mouse_event(kind, point, buttons);
    tab.call("Input.dispatchMouseEvent", event)?;
    Ok(())
}

/// In a form or the document, an element whose name is that of a property hides it, so
/// `get` and `call` return functions that use the property or method of the prototype.
/// `up(node)`: the parent, or the host of a shadow root. `middle(element, clip)`: the
/// middle of its part in the viewport or, with `clip`, of the part that elements around it
/// do not cut off; `null` when there is none. `hitAt(point)`: the element on top, also
/// inside open shadow roots, each inside the last one, so this ends. `within(node,
/// element)`: whether `node` is `element` or inside it, also across shadow roots.
const HIT: &str = r#"
const get=(type,key)=>{
 const read=Object.getOwnPropertyDescriptor(globalThis[type].prototype,key)?.get;
 return n=>read?read.call(n):n[key]};
const call=(type,key)=>{
 const method=globalThis[type].prototype[key];
 return(n,...values)=>method.apply(n,values)};
const query=call('Document','querySelector'),matches=call('Element','matches'),closest=call('Element','closest');
const rectsOf=call('Element','getClientRects'),boxOf=call('Element','getBoundingClientRect'),reveal=call('Element','scrollIntoView');
const parentOf=get('Node','parentNode'),outerOf=get('Node','parentElement'),hostOf=get('ShadowRoot','host');
const up=n=>parentOf(n)??(n instanceof ShadowRoot?hostOf(n):null);
const tops=[get('Document','body')(document),get('Document','documentElement')(document)];
const middle=(e,clip)=>{for(const r of rectsOf(e)){
 let b=[Math.max(r.left,0),Math.max(r.top,0),Math.min(r.right,innerWidth),Math.min(r.bottom,innerHeight)];
 if(clip)for(let p=outerOf(e);p&&!tops.includes(p);p=outerOf(p)){
  if(getComputedStyle(p).overflow==='visible')continue;
  const c=boxOf(p);
  b=[Math.max(b[0],c.left),Math.max(b[1],c.top),Math.min(b[2],c.right),Math.min(b[3],c.bottom)]}
 if(b[2]-b[0]>=1&&b[3]-b[1]>=1)return[(b[0]+b[2])/2,(b[1]+b[3])/2]}
 return null};
const onPage=call('Document','elementFromPoint'),inShadow=call('ShadowRoot','elementFromPoint');
const shadowOf=get('Element','shadowRoot'),rootOf=call('Node','getRootNode');
const hitAt=([x,y])=>{
 let hit=onPage(document,x,y);
 for(let root;root=hit&&shadowOf(hit);){
  const inner=inShadow(root,x,y);
  if(!inner||rootOf(inner)!==root)break;
  hit=inner}
 return hit};
const within=(n,e)=>{for(;n;n=up(n))if(n===e)return true;return false};"#;

/// `--real-click` and `--hover`: real mouse input on one element.
mod pointer {
    use super::*;

    /// `(selector, click, at)`: `there` if the mouse, which is at the point `at`, reaches
    /// the element. Otherwise, or if `at` is null, where it can reach the element, with as
    /// little scrolling as possible, or what is in the way. A click on a label goes to its
    /// control, so for a click either may be on top of the other, unless the click would go
    /// to a link or another control inside the label. These are what HTML calls interactive
    /// content. A click that would open a native list or a file dialog is refused, also on
    /// a label: these are not part of the page, and can block it.
    const REACH: &str = r#"
const e=query(document,selector);
if(!e)return{state:'missing'};
const control=e instanceof HTMLLabelElement?e.control:null;
if([e,closest(e,'button'),control].some(n=>n&&matches(n,':disabled')))return{state:'disabled'};
const rects=[...rectsOf(e)];
if(!rects.length||getComputedStyle(e).visibility!=='visible')return{state:'hidden'};
if(!rects.some(r=>r.width>=1&&r.height>=1))return{state:'empty'};
const interactive='a[href],audio[controls],button,details,embed,iframe,img[usemap],input,label,select,textarea,video[controls]';
const slotOf=get('Element','assignedSlot');
const target=n=>{
 while(n&&n!==control&&!(n instanceof Element&&matches(n,interactive)))n=(n instanceof Element?slotOf(n):null)??up(n);
 return n};
const reaches=hit=>{
 if(click&&e instanceof HTMLLabelElement)return!!hit&&[e,control].includes(target(hit)??0);
 if(within(hit,e))return true;
 const to=click&&target(hit);
 return to instanceof HTMLLabelElement&&to.control===e};
const checked=(hit,seen)=>{
 let n=click?target(hit):null;
 if(n instanceof HTMLLabelElement)n=n.control;
 if(!n||matches(n,':disabled'))return seen;
 if(n instanceof HTMLSelectElement&&!n.multiple&&n.size<=1&&getComputedStyle(n).appearance!=='base-select')return{state:'native-list'};
 if(n instanceof HTMLInputElement&&n.type==='file')return{state:'file-input'};
 return seen};
if(at){
 const hit=hitAt(at);
 if(reaches(hit))return checked(hit,{state:'ok',there:true})}
let cover;
for(const block of['nearest','center','start','end']){
 reveal(e,{block,inline:block,behavior:'instant'});
 for(const clip of[false,true]){
  const point=middle(e,clip);
  if(!point)break;
  const hit=hitAt(point);
  if(reaches(hit)){
   const{x,y,width,height}=boxOf(e);
   return checked(hit,{state:'ok',point,box:[x,y,width,height]})}
  cover=hit}}
if(cover===undefined)return{state:'outside'};
if(!cover)return{state:'covered',by:'something'};
const id=call('Element','getAttribute')(cover,'id'),name=get('Element','classList')(cover)[0];
return{state:'covered',by:get('Element','localName')(cover)+(id?'#'+id:name?'.'+name:'')}"#;

    pub fn click(tab: &mut Tab, selector: &str) -> Result<()> {
        let flag = "--real-click";
        let point = reach(tab, flag, selector, true)?;
        let pressed = mouse(tab, "mousePressed", point, 1);
        if !tab.call_sent() {
            // Then there is nothing to release.
            let when = " before the click was sent";
            return pressed.map_err(|e| step_failed(tab, flag, selector, when, e));
        }
        let dialog = dialog_at_reply(tab, &pressed);
        // The page can ignore input while a dialog is open, for example one that the press
        // opened. So the release waits for the reply to the press and for open dialogs. It
        // is sent in any case, but never twice: if the first one did arrive after all, a
        // second one could be another click.
        let closed = tab.with_grace(RELEASE_GRACE, Tab::catch_up);
        let released = tab.with_grace(RELEASE_GRACE, |tab| {
            let event = mouse_event("mouseReleased", point, 0);
            tab.release("Input.dispatchMouseEvent", event)
        });
        let held = dialog_at_reply(tab, &released);
        let when = " after its input was sent, which can still take effect";
        match pressed.and(closed).and(released) {
            Err(e) => Err(step_failed(tab, flag, selector, when, e)),
            Ok(_) => check_taken(flag, selector, dialog, held, "mouse button"),
        }
    }

    pub fn hover(tab: &mut Tab, selector: &str) -> Result<()> {
        reach(tab, "--hover", selector, false)?;
        Ok(())
    }

    /// Move the mouse to the element and return where it is. For a click, handlers of the
    /// move can cover or move the element, so this checks again that the mouse reaches it.
    /// If it does not, the mouse follows the element until the deadline.
    fn reach(tab: &mut Tab, flag: &str, selector: &str, click: bool) -> Result<Point> {
        // A hidden tab gets no input; a popup from an earlier action would hide this one.
        if let Err(e) = tab.call("Page.bringToFront", json!({})) {
            let when = if click {
                " before the click was sent"
            } else {
                " before its input was sent"
            };
            return Err(step_failed(tab, flag, selector, when, e));
        }
        let quoted = serde_json::to_string(selector)?;
        let mut world = World::new();
        let mut at: Option<Point> = None;
        loop {
            let script = format!(
                "((selector,click,at)=>{{{HIT}{REACH}}})({quoted},{click},{})",
                json!(at)
            );
            // Twice the same: the element does not move.
            let seen = poll(
                tab,
                &mut world,
                flag,
                selector,
                &script,
                |previous, seen| seen["there"] == true || previous == seen,
            )?;
            if tab.dialog().is_some() {
                // The page would ignore the input. Wait, then check again.
                let _ = tab.settle_dialogs();
                continue;
            }
            if let Some(point) = at.filter(|_| seen["there"] == true) {
                return Ok(point);
            }
            let point = [0usize, 1].map(|axis| seen["point"][axis].as_f64().unwrap_or(0.0));
            let moved = mouse(tab, "mouseMoved", point, 0);
            let dialog = dialog_at_reply(tab, &moved);
            if let Err(e) = moved {
                let when = match (click, tab.call_sent()) {
                    (true, _) => " before the click was sent",
                    (false, true) => " after its input was sent, which can still take effect",
                    (false, false) => " before its input was sent",
                };
                return Err(step_failed(tab, flag, selector, when, e));
            }
            if !click {
                check_taken(flag, selector, dialog, None, "")?;
                return Ok(point);
            }
            // Let handlers and the re-render they start run before the next check.
            tab.pause(50)?;
            // A move that the page may have ignored is made again: nothing is pressed yet.
            at = dialog.is_none().then_some(point);
        }
    }
}

/// `--drag FROM TO`: a drag with real input events, as a pointer drag or, when the page
/// starts a native one, as HTML5 drag and drop.
mod drag {
    use super::*;

    /// How long Chrome may take to report a native drag that the page started.
    const INTERCEPT: Duration = Duration::from_secs(2);
    /// Time for cleanup, also after the deadline.
    const GRACE: Duration = Duration::from_secs(2);
    const STEPS: u32 = 10;

    /// `look(element)`: `{point}` in the middle of its visible part, `{far}` when none of it
    /// is in view, or `{covered}` when something else is on top there.
    const LOOK: &str = r#"
const look=e=>{
 const onTop=hit=>within(hit,e)||!!hit&&getComputedStyle(e).pointerEvents==='none'&&call('Node','contains')(hit,e);
 for(const clip of[false,true]){
  const point=middle(e,clip);
  if(!point)return{far:true};
  if(onTop(hitAt(point)))return{point}}
 return{covered:true}};"#;

    /// Both elements' points with as little scrolling as possible, or what is wrong (`0` is
    /// FROM, `1` is TO).
    const LOCATE: &str = r#"
const find=s=>{try{return query(document,s)}catch{return false}};
const all=[find(from),find(to)];
for(const i of[0,1])if(all[i]===false)return{invalid:i};
for(const i of[0,1])if(!all[i])return{missing:i};
for(const i of[0,1])if(![...rectsOf(all[i])].some(r=>r.width>=1&&r.height>=1))return{empty:i};
let problem={far:true};
for(const block of['nearest','center','start','end'])for(const[first,second]of[[0,1],[1,0]]){
 reveal(all[first],{block,inline:block,behavior:'instant'});
 reveal(all[second],{block:'nearest',inline:'nearest',behavior:'instant'});
 const seen=all.map(look);
 if(seen.every(s=>s.point))return{points:seen.map(s=>s.point)};
 if(!seen.some(s=>s.far))problem={covered:seen.findIndex(s=>s.covered)}}
return problem"#;

    /// What has to be undone when the drag ends early.
    #[derive(Default)]
    struct Held {
        intercepting: bool,
        pressed: bool,
        /// The release was sent, at least in part, even if it was never answered.
        released: bool,
        at: Point,
        /// The payload of a native drag that was not dropped yet.
        data: Option<Value>,
    }

    pub fn run(tab: &mut Tab, from: &str, to: &str, size: (u32, u32)) -> Result<()> {
        let label = format!("--drag {from} {to}");
        let mut held = Held::default();
        let result = tab.stop_on_dialog(|tab| {
            let points = locate(tab, [from, to], &label, size)?;
            perform(tab, to, points, &mut held)
        });
        // Also when the drag went through: with a dialog open the page ignored the input.
        let dialog = tab.dialog();
        let released = tab.with_grace(GRACE, |tab| release(tab, &mut held));
        if let Some(kind) = dialog {
            let outcome = match (tab.dialog(), tab.accepts_dialogs()) {
                (None, false) => "it was dismissed and the mouse released",
                (None, true) => "it was accepted and the mouse released",
                (Some(_), _) => "it could not be closed",
            };
            return Err(because(
                "refused",
                failed(format!(
                    "{label}: the page opened a dialog ({kind}); {outcome}"
                )),
            ));
        }
        match result.and(released) {
            Err(e) if e.reason.is_some() => Err(e),
            Err(_) if Instant::now() >= tab.deadline => Err(because(
                "timeout",
                failed(format!(
                    "{label}: timed out after {}s during the drag (raise --timeout)",
                    tab.timeout.as_secs()
                )),
            )),
            Err(e) => Err(because(
                "browser",
                failed(format!("{label}: {}", e.message)),
            )),
            Ok(()) => Ok(()),
        }
    }

    /// Wait until both elements exist and can be reached together.
    fn locate(
        tab: &mut Tab,
        selectors: [&str; 2],
        label: &str,
        (width, height): (u32, u32),
    ) -> Result<[Point; 2]> {
        let quoted = [
            serde_json::to_string(selectors[0])?,
            serde_json::to_string(selectors[1])?,
        ];
        let script = format!(
            "((from,to)=>{{{HIT}{LOOK}{LOCATE}}})({},{})",
            quoted[0], quoted[1]
        );
        let name = |index: &Value| selectors[usize::from(index == 1)];
        // What the last check that was answered found.
        let mut last = None;
        let mut found_at = None;
        loop {
            let seen = match tab.eval(script.clone()) {
                Ok(seen) => seen,
                Err(e) if e.reason.is_some() => return Err(e),
                // The script ran, so this is an answer, also after the deadline.
                Err(e) if e.message.starts_with("page script failed: ") => return Err(e),
                // As for `--click`: the deadline can pass before this check is sent or
                // answered. What an earlier one found still counts.
                Err(_) if Instant::now() >= tab.deadline => match last.take() {
                    Some(seen) => seen,
                    None => {
                        let both = selectors.join(" ");
                        return Err(if tab.call_sent() {
                            no_answer(tab, "--drag", &both, "")
                        } else {
                            too_late(tab, "--drag", &both, " before the drag was sent")
                        });
                    }
                },
                Err(e) => return Err(e),
            };
            if let Some(index) = seen.get("invalid") {
                let quoted = &quoted[usize::from(index == 1)];
                return Err(because(
                    "path_syntax",
                    input(format!("invalid --drag {quoted}")),
                ));
            }
            if let Some(index) = seen.get("missing") {
                if Instant::now() >= tab.deadline {
                    return Err(because(
                        "not_found",
                        failed(format!(
                            "{label}: no element matched {} within {}s",
                            name(index),
                            tab.timeout.as_secs()
                        )),
                    ));
                }
                found_at = None;
            } else {
                if let Some(points) = seen.get("points") {
                    let at = |i: usize, axis: usize| points[i][axis].as_f64().unwrap_or(0.0);
                    return Ok([[at(0, 0), at(0, 1)], [at(1, 0), at(1, 1)]]);
                }
                let since = *found_at.get_or_insert_with(Instant::now);
                if since.elapsed() >= SETTLE || Instant::now() >= tab.deadline {
                    let (reason, problem) = if let Some(index) = seen.get("empty") {
                        let name = name(index);
                        (
                            "not_found",
                            format!("{name} matched an element with no size"),
                        )
                    } else if let Some(index) = seen.get("covered") {
                        ("refused", format!("another element covers {}", name(index)))
                    } else {
                        let problem = format!(
                            "both elements cannot be in the {width}×{height} viewport at once (try a larger --size)"
                        );
                        ("refused", problem)
                    };
                    return Err(because(reason, failed(format!("{label}: {problem}"))));
                }
            }
            last = Some(seen);
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn perform(tab: &mut Tab, to: &str, [start, end]: [Point; 2], held: &mut Held) -> Result<()> {
        // A hidden tab gets no input; a popup from an earlier action would hide this one.
        tab.call("Page.bringToFront", json!({}))?;
        // The listener lives in its own world, out of reach of the page's scripts.
        let frame = tab.call("Page.getFrameTree", json!({}))?["frameTree"]["frame"]["id"].clone();
        let world = tab.call("Page.createIsolatedWorld", json!({"frameId": frame}))?
            ["executionContextId"]
            .clone();
        eval_in(
            tab,
            &world,
            "globalThis.started=false;addEventListener('dragstart',e=>setTimeout(()=>{\
             if(!e.defaultPrevented)started=true}),true)",
        )?;
        held.intercepting = true;
        tab.call("Input.setInterceptDrags", json!({"enabled": true}))?;
        held.at = start;
        mouse(tab, "mouseMoved", start, 0)?;
        // Nothing is pressed yet, so these are from an earlier drag. Its last input came
        // before this move, which the page has answered, so no more of them can follow.
        tab.drop_events("Input.dragIntercepted");
        let pressed = mouse(tab, "mousePressed", start, 1);
        // Not if the deadline has just passed: a release without a press could be a click.
        held.pressed = tab.call_sent();
        pressed?;
        // Small moves first: drags start only after a few pixels.
        let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
        let length = dx.hypot(dy);
        let (dx, dy) = match length {
            length if length >= 15.0 => (dx / length, dy / length),
            _ if start[0] >= 15.0 => (-1.0, 0.0),
            _ => (1.0, 0.0),
        };
        for distance in [2.0, 7.0, 15.0] {
            step(
                tab,
                held,
                [start[0] + dx * distance, start[1] + dy * distance],
            )?;
        }
        held.data = native(tab, &world)?;
        if held.data.is_none() {
            // In case a page handler kept the event from the listener.
            held.data = intercepted(tab, Duration::from_millis(50))?;
        }
        // Pages often move things when a drag starts.
        let target = serde_json::to_string(to)?;
        let moved = format!(
            "(to=>{{{HIT}{LOOK}const e=query(document,to);return e?look(e).point:null}})({target})"
        );
        let moved = eval_in(tab, &world, &moved)?;
        let end = match (moved[0].as_f64(), moved[1].as_f64()) {
            (Some(x), Some(y)) => [x, y],
            _ => end,
        };
        let from = held.at;
        for index in 1..=STEPS {
            if held.data.is_some() {
                break;
            }
            let part = f64::from(index) / f64::from(STEPS);
            let point = [0, 1].map(|axis| from[axis] + (end[axis] - from[axis]) * part);
            step(tab, held, point)?;
            held.data = intercepted(tab, Duration::ZERO)?;
        }
        if held.data.is_none() {
            held.data = native(tab, &world)?;
        }
        if let Some(data) = held.data.clone() {
            held.at = end;
            for kind in ["dragEnter", "dragOver", "dragOver", "drop"] {
                drag_event(tab, kind, end, &data)?;
                if kind != "drop" {
                    tab.pause(16)?;
                }
            }
            held.data = None;
        }
        // With a dialog open, the page would ignore the release, so cleanup closes the
        // dialog and sends it then. So let the page handle the earlier input first, which
        // can also replace the page and end this world. The browser process answers the
        // second call, which fails if a dialog is open.
        let _ = eval_in(tab, &world, "new Promise(r=>setTimeout(r))");
        tab.call("Page.getNavigationHistory", json!({}))?;
        // After a native drop too: the page must never be left with the button down.
        let released = mouse(tab, "mouseReleased", held.at, 0);
        // Never sent twice: if the first one did arrive, another could be a second click.
        held.released = tab.call_sent();
        released?;
        held.pressed = false;
        // Let handlers and the re-render they start run before the next step.
        tab.pause(50)
    }

    /// The payload of a native drag if the page has started one.
    fn native(tab: &mut Tab, world: &Value) -> Result<Option<Value>> {
        let started = eval_in(tab, world, "new Promise(r=>setTimeout(()=>r(started)))")?;
        let wait = if started == json!(true) {
            INTERCEPT
        } else {
            Duration::ZERO
        };
        intercepted(tab, wait)
    }

    fn intercepted(tab: &mut Tab, wait: Duration) -> Result<Option<Value>> {
        let event = tab.take_event("Input.dragIntercepted", wait)?;
        Ok(event.map(|event| event["params"]["data"].clone()))
    }

    fn eval_in(tab: &mut Tab, world: &Value, expression: &str) -> Result<Value> {
        let result = tab.call(
            "Runtime.evaluate",
            json!({"expression": expression, "contextId": world, "returnByValue": true,
                "awaitPromise": true}),
        )?;
        Ok(result["result"]["value"].clone())
    }

    fn step(tab: &mut Tab, held: &mut Held, point: Point) -> Result<()> {
        held.at = point;
        mouse(tab, "mouseMoved", point, 1)?;
        tab.pause(16)
    }

    fn drag_event(tab: &mut Tab, kind: &str, [x, y]: Point, data: &Value) -> Result<()> {
        tab.call(
            "Input.dispatchDragEvent",
            json!({"type": kind, "x": x, "y": y, "data": data}),
        )?;
        Ok(())
    }

    /// Undo what is still held: cancel a native drag, release the mouse and turn
    /// interception off. Each call is sent even if an earlier one failed or got no reply.
    fn release(tab: &mut Tab, held: &mut Held) -> Result<()> {
        // First, because an open dialog makes the page drop the release. It would also
        // block every later call: a new connection cannot close it.
        let _ = tab.settle_dialogs();
        let mut result = Ok(());
        // A native drag can have started even if its payload was never read: a dialog or a
        // slow handler got in the way. Unless it is cancelled, the tab ignores all later
        // keys and drags. Without a native drag the cancel does nothing.
        let unread = || json!({"items": [], "dragOperationsMask": 1});
        let data = held.data.take().or_else(|| held.pressed.then(unread));
        if let Some(data) = data {
            result = result.and(drag_event(tab, "dragCancel", held.at, &data));
        }
        if held.pressed && !held.released {
            let event = mouse_event("mouseReleased", held.at, 0);
            let released = tab.release("Input.dispatchMouseEvent", event);
            result = result.and(released.map(|_| ()));
        }
        if held.intercepting {
            let off = tab.call("Input.setInterceptDrags", json!({"enabled": false}));
            result = result.and(off.map(|_| ()));
        }
        // Closing one dialog can let a script open the next.
        let _ = tab.settle_dialogs();
        if tab.dialog().is_none() {
            // The release, if it had to wait. It can be a click that opens a dialog.
            result = result.and(tab.send_held());
            let _ = tab.settle_dialogs();
        }
        result
    }
}

/// `--click-role ROLE=NAME`: `--click` for the only node with this role and name.
mod click_role {
    use super::*;

    const FLAG: &str = "--click-role";
    const BEFORE: &str = " before the click was sent";
    const AFTER: &str = " after its script was sent, which can still take effect";
    /// Like the script of `--click`. Only `ok` means that it can have changed something.
    const CLICK: &str = "function(){if(!this.isConnected)return 'missing';\
        if(typeof this.click!=='function')return 'no-click';\
        this.scrollIntoView({block:'nearest'});this.focus();this.click();return 'ok'}";

    pub fn run(tab: &mut Tab, role: &str, name: &str) -> Result<()> {
        let target = a11y::show_target(role, name);
        // Why there is nothing to click yet, as for `unusable`; null if that is not known.
        let mut problem = Value::Null;
        // Since when the browser has refused the checks.
        let mut since: Option<Instant> = None;
        loop {
            let started = Instant::now();
            match look(tab, &target, role, name, &mut problem) {
                Ok(object) => {
                    since = None;
                    if let Some(object) = object {
                        if click(tab, &target, &object)? {
                            return Ok(());
                        }
                        problem = replaced();
                    }
                }
                Err(e) if e.reason.is_some() => return Err(e),
                Err(e) if Instant::now() >= tab.deadline => {
                    let dialog = tab.dialog().is_some() || tab.dialog_during_call();
                    return Err(if problem.is_null() || dialog {
                        step_failed(tab, FLAG, &target, BEFORE, e)
                    } else {
                        unusable(tab, FLAG, &target, &problem)
                    });
                }
                // The node was replaced, so it has until the deadline.
                Err(e) if e.message.starts_with("DOM.") => problem = replaced(),
                // An error from the browser starts with the method: the page was just
                // replaced.
                Err(e)
                    if ["Accessibility.", "Page.", "Runtime."]
                        .iter()
                        .any(|d| e.message.starts_with(d)) =>
                {
                    problem = json!({"state": "lost", "why": e.message});
                    if since.get_or_insert_with(Instant::now).elapsed() >= SETTLE {
                        return Err(unusable(tab, FLAG, &target, &problem));
                    }
                }
                Err(e) => return Err(e),
            }
            if Instant::now() >= tab.deadline {
                return Err(unusable(tab, FLAG, &target, &problem));
            }
            // The tree of a large page takes long, and the page needs time for itself.
            let rest = started.elapsed().as_millis().clamp(50, 1000);
            tab.pause(rest as u64)?;
        }
    }

    fn replaced() -> Value {
        json!({"state": "lost", "why": "the element was replaced"})
    }

    /// The id of the only match's DOM object. Without one, `problem` says why. Changes
    /// nothing.
    fn look(
        tab: &mut Tab,
        target: &str,
        role: &str,
        name: &str,
        problem: &mut Value,
    ) -> Result<Option<String>> {
        // Only the answer to a script shows that no older dialog blocks the page.
        tab.eval("0".into())?;
        let page = main_frame(tab)?["loaderId"].clone();
        let (found, total) = a11y::matches(tab, role, name)?;
        let [only] = &found[..] else {
            if total == 0 {
                *problem = json!({"state": "missing"});
                return Ok(None);
            }
            return Err(several(tab, target, &found, total));
        };
        *problem = Value::Null;
        let refused = || {
            because(
                "refused",
                failed(format!(
                    "{FLAG} {target}: the match is not an element (use --click CSS)"
                )),
            )
        };
        let id = only.dom_id.ok_or_else(refused)?;
        let query = json!({"backendNodeId": id});
        let described = tab.call("DOM.describeNode", query.clone())?;
        let resolved = tab.call("DOM.resolveNode", query)?;
        // In a new page, the id can mean another node. The id of a DOM object cannot.
        if main_frame(tab)?["loaderId"] != page {
            *problem = replaced();
            return Ok(None);
        }
        let node = &described["node"];
        // Text, the page itself, or content from CSS.
        if node["nodeType"] != 1 || node.get("pseudoType").is_some() {
            return Err(refused());
        }
        let object = resolved["object"]["objectId"].as_str().map(str::to_owned);
        if object.is_none() {
            *problem = replaced();
        }
        Ok(object)
    }

    /// Whether the element was clicked. If not, it is no longer in the page, and nothing was
    /// changed. After an error, the click must not be sent again.
    fn click(tab: &mut Tab, target: &str, object: &str) -> Result<bool> {
        let clicked = tab.call(
            "Runtime.callFunctionOn",
            json!({"objectId": object, "functionDeclaration": CLICK, "returnByValue": true}),
        );
        let answer = match clicked {
            Ok(answer) => answer,
            Err(e) => {
                let when = if tab.call_sent() { AFTER } else { BEFORE };
                return Err(step_failed(tab, FLAG, target, when, e));
            }
        };
        let (reason, problem) = match answer["result"]["value"].as_str() {
            _ if answer.get("exceptionDetails").is_some() => {
                let exception = &answer["exceptionDetails"];
                let text = exception["exception"]["description"]
                    .as_str()
                    .or(exception["text"].as_str())
                    .unwrap_or("exception");
                ("browser", format!("failed{AFTER}: {text}"))
            }
            Some("ok") => return Ok(true),
            Some("missing") => return Ok(false),
            Some("no-click") => (
                "refused",
                "the element has no click() (use --real-click CSS)".into(),
            ),
            _ => (
                "browser",
                format!("failed{AFTER}: unexpected answer from the page"),
            ),
        };
        Err(because(
            reason,
            failed(format!("{FLAG} {target}: {problem}")),
        ))
    }

    fn several(tab: &mut Tab, target: &str, found: &[a11y::Match], total: usize) -> Error {
        let mut message =
            format!("{FLAG} {target}: {total} matches, nothing was clicked (use --click CSS)");
        for one in found {
            message.push_str(&format!("\n  {}", a11y::describe(tab, one)));
        }
        if total > found.len() {
            message.push_str(&format!("\n  (+{} more)", total - found.len()));
        }
        because("multiple_matches", failed(message))
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::capture::tests::{all_calls, fake_tab, result};

        fn tree(names: &[&str]) -> Value {
            let ids: Vec<String> = (2..).take(names.len()).map(|id| id.to_string()).collect();
            let mut nodes = vec![json!({"nodeId": "1", "role": {"value": "RootWebArea"},
                "name": {"value": "Page"}, "childIds": ids, "backendDOMNodeId": 1})];
            for (id, name) in (2..).zip(names) {
                nodes.push(json!({"nodeId": id.to_string(), "parentId": "1",
                    "role": {"value": "button"}, "name": {"value": name},
                    "backendDOMNodeId": id}));
            }
            json!({ "nodes": nodes })
        }

        /// Run the action in a browser that answers as `special` says, if it does. Returns
        /// the result and the methods that were called.
        fn act(
            seconds: u64,
            mut special: impl FnMut(&str, &Value) -> Option<Vec<Value>> + Send + 'static,
        ) -> (Result<()>, Vec<String>) {
            let timeout = Duration::from_secs(seconds);
            let (mut tab, calls) = fake_tab(timeout, OnDialog::Dismiss, move |call| {
                let method = call["method"].as_str().unwrap();
                special(method, call).unwrap_or_else(|| {
                    let plain = match method {
                        "Accessibility.getFullAXTree" => tree(&["Save", "Other"]),
                        "DOM.describeNode" => json!({"node": {"nodeType": 1,
                            "nodeName": "BUTTON", "attributes": ["class", "main x"]}}),
                        "DOM.resolveNode" => json!({"object": {"objectId": "O"}}),
                        "Runtime.callFunctionOn" => json!({"result": {"value": "ok"}}),
                        // No field has a value that must be hidden.
                        "Runtime.evaluate" => {
                            json!({"result": {"value": {"state": "found", "values": []}}})
                        }
                        _ => json!({}),
                    };
                    vec![result(call, plain)]
                })
            });
            let done = run(&mut tab, "button", "Save");
            let calls = all_calls(tab, calls);
            let methods = calls.iter().map(|call| call["method"].as_str().unwrap());
            (done, methods.map(str::to_owned).collect())
        }

        fn count(methods: &[String], wanted: &str) -> usize {
            methods.iter().filter(|method| *method == wanted).count()
        }

        #[test]
        fn the_action_keeps_its_place() {
            let args = [
                "--click-role=link=a=b",
                "--click",
                "#a",
                "--click-role",
                "tab=",
            ];
            let actions = actions_from_args(args.iter().map(|arg| arg.to_string())).unwrap();
            let [Action::ClickRole(link, name), Action::Click(_), Action::ClickRole(tab, none)] =
                &actions[..]
            else {
                panic!("{} actions", actions.len());
            };
            assert_eq!([link, name, tab, none], ["link", "a=b", "tab", ""]);
            let args = ["--click-role", "button"].map(str::to_owned);
            let error = actions_from_args(args.into_iter()).err();
            assert_eq!(error.map(|e| e.code), Some(2));
        }

        #[test]
        fn a_click_without_a_clear_answer_is_sent_once() {
            let (done, methods) = act(20, |_, _| None);
            done.unwrap();
            assert_eq!(count(&methods, "Runtime.callFunctionOn"), 1);

            let silent = "timed out after 3s after its script was sent, which can still take \
                effect: the page did not answer (raise --timeout)";
            let no = "failed after its script was sent, which can still take effect: \
                Runtime.callFunctionOn: no";
            for (answers, problem) in [(false, silent), (true, no)] {
                let (done, methods) = act(3, move |method, call| {
                    let refused = json!({"id": call["id"], "error": {"message": "no"}});
                    let replies = if answers { vec![refused] } else { Vec::new() };
                    (method == "Runtime.callFunctionOn").then_some(replies)
                });
                let error = done.unwrap_err();
                let expected = format!("--click-role button=Save: {problem}");
                assert_eq!((error.code, error.message), (1, expected));
                assert_eq!(count(&methods, "Runtime.callFunctionOn"), 1);
            }
        }

        #[test]
        fn a_replaced_node_or_page_is_looked_up_again() {
            let (mut resolved, mut clicked, mut frames) = (0, 0, 0);
            let (done, methods) = act(20, move |method, call| match method {
                "DOM.resolveNode" => {
                    resolved += 1;
                    let gone = json!({"id": call["id"], "error": {"message": "no node"}});
                    (resolved == 1).then(|| vec![gone])
                }
                "Runtime.callFunctionOn" => {
                    clicked += 1;
                    let gone = json!({"result": {"value": "missing"}});
                    (clicked == 1).then(|| vec![result(call, gone)])
                }
                "Page.getFrameTree" => {
                    frames += 1;
                    // Each look has one check before the tree is read, two for the script
                    // that reads values, and one after the lookup, which the first look
                    // does not reach. Only the second look gets a new page there.
                    let page = if frames < 7 { "old" } else { "new" };
                    let frame = json!({"id": "F", "loaderId": page});
                    Some(vec![result(call, json!({"frameTree": {"frame": frame}}))])
                }
                _ => None,
            });
            done.unwrap();
            assert_eq!(count(&methods, "DOM.resolveNode"), 4);
            assert_eq!(count(&methods, "Runtime.callFunctionOn"), 2);
        }

        #[test]
        fn nothing_is_clicked_unless_one_element_matches() {
            let several = "7 matches, nothing was clicked (use --click CSS)".to_owned()
                + &"\n  button.main".repeat(5)
                + "\n  (+2 more)";
            let not_element = "the match is not an element (use --click CSS)";
            for (names, node_type, problem, reason) in [
                (vec!["Save"; 7], 1, several.as_str(), "multiple_matches"),
                (vec!["Save"], 3, not_element, "refused"),
                (
                    vec!["Save as"],
                    1,
                    "no element matched within 2s",
                    "not_found",
                ),
            ] {
                let (done, methods) = act(2, move |method, call| {
                    let reply = match method {
                        "Accessibility.getFullAXTree" => tree(&names),
                        "DOM.describeNode" if node_type != 1 => {
                            json!({"node": {"nodeType": node_type}})
                        }
                        _ => return None,
                    };
                    Some(vec![result(call, reply)])
                });
                let error = done.unwrap_err();
                assert_eq!(
                    error.message,
                    format!("--click-role button=Save: {problem}")
                );
                assert_eq!((error.code, error.reason), (1, Some(reason)));
                assert_eq!(count(&methods, "Runtime.callFunctionOn"), 0);
            }
            let (done, _) = act(2, |method, _| {
                (method == "Accessibility.getFullAXTree").then(Vec::new)
            });
            assert_eq!(
                done.unwrap_err().message,
                "--click-role button=Save: timed out after 2s before the click was sent: \
                 the page did not answer (raise --timeout)"
            );
        }
    }
}

/// `--a11y[=CSS]`: the accessibility tree as indented `role "name"` lines.
mod a11y {
    use super::*;
    use serde::{Deserialize, Deserializer};
    use std::{
        borrow::Cow,
        collections::{HashMap, HashSet},
        rc::Rc,
    };

    /// Nodes printed.
    const MAX_NODES: usize = 5_000;
    const TEXT_CHARS: usize = 120;
    /// Deeper levels are not indented further.
    const MAX_INDENT: usize = 40;
    /// Elements outside the tree that are searched for parts that are in it.
    const MAX_OUTSIDE: usize = 500;
    /// Matches that `--click-role` lists if there are several; at least 2.
    const MAX_MATCHES: usize = 5;
    const TOO_LARGE: &str = "--a11y: the accessibility tree is too large: narrow with --a11y=CSS";
    /// What browsers show for each character of a masked field (`-webkit-text-security`:
    /// disc, which password fields use, circle and square).
    const MASKS: [char; 3] = ['•', '◦', '■'];
    /// Properties printed when they are true.
    const FLAGS: [&str; 8] = [
        "focused",
        "disabled",
        "required",
        "readonly",
        "multiselectable",
        "selected",
        "modal",
        "busy",
    ];
    /// Properties printed with their value.
    const SETTINGS: [&str; 6] = [
        "checked", "pressed", "expanded", "invalid", "hasPopup", "level",
    ];

    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Tree {
        nodes: Vec<Node>,
    }

    /// The fields of an `AXNode` that are used. Large pages have hundreds of thousands of
    /// nodes, so nothing else is kept, not even while the reply is parsed.
    #[derive(Default, Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    struct Node {
        node_id: Box<str>,
        parent_id: Option<Box<str>>,
        child_ids: Box<[Box<str>]>,
        #[serde(rename = "backendDOMNodeId")]
        dom_id: Option<i64>,
        ignored: bool,
        #[serde(deserialize_with = "ax_text")]
        role: Option<Box<str>>,
        #[serde(deserialize_with = "ax_text")]
        name: Option<Box<str>>,
        #[serde(deserialize_with = "ax_value")]
        value: Value,
        /// Only the ones that are looked up.
        #[serde(deserialize_with = "ax_properties")]
        properties: Properties,
    }

    /// An `AXValue`, which wraps each value of a node.
    #[derive(Deserialize)]
    struct Wrapped {
        #[serde(default)]
        value: Value,
    }

    fn ax_value<'de, D: Deserializer<'de>>(from: D) -> std::result::Result<Value, D::Error> {
        Ok(Wrapped::deserialize(from)?.value)
    }

    fn ax_text<'de, D: Deserializer<'de>>(
        from: D,
    ) -> std::result::Result<Option<Box<str>>, D::Error> {
        Ok(match ax_value(from)? {
            Value::String(text) => Some(text.into()),
            _ => None,
        })
    }

    type Properties = Box<[(&'static str, Value)]>;

    fn ax_properties<'de, D: Deserializer<'de>>(
        from: D,
    ) -> std::result::Result<Properties, D::Error> {
        #[derive(Deserialize)]
        struct Property<'a> {
            #[serde(borrow)]
            name: Cow<'a, str>,
            value: Wrapped,
        }
        let all = Vec::<Property>::deserialize(from)?;
        Ok(all
            .into_iter()
            .filter_map(|property| {
                let mut used = FLAGS.iter().chain(&SETTINGS).chain(&["editable"]);
                let name = used.find(|name| **name == property.name)?;
                Some((*name, property.value.value))
            })
            .collect())
    }

    pub fn section(tab: &mut Tab, selector: Option<&str>) -> Result<Vec<String>> {
        tab.allow_large_messages();
        let mut complete = true;
        let groups = match selector {
            None => {
                let method = "Accessibility.getFullAXTree";
                vec![nodes(tab, method, json!({}), TOO_LARGE)?]
            }
            Some(selector) => {
                let groups;
                (groups, complete) = subtree(tab, selector)?;
                groups
            }
        };
        let since = Instant::now();
        let plain = loop {
            match plain_values(tab) {
                // An error from the browser starts with the method: the page was just
                // replaced.
                Err(e)
                    if e.reason.is_none()
                        && ["Page.", "Runtime."]
                            .iter()
                            .any(|d| e.message.starts_with(d))
                        && since.elapsed() < SETTLE
                        && Instant::now() < tab.deadline =>
                {
                    tab.pause(50)?;
                }
                result => break result?,
            }
        };
        let (lines, total) = render(&groups, plain, &mut |id| is_password(tab, id))?;
        let label = selector.map_or(String::new(), |selector| format!(" {selector}"));
        let mut section = vec![format!("--- a11y{label}: {total} nodes ---")];
        section.extend(lines);
        if total > MAX_NODES {
            section.push(format!(
                "(+{} more nodes: narrow with --a11y=CSS)",
                total - MAX_NODES
            ));
        } else if !complete {
            section.push(format!(
                "(stopped after {MAX_OUTSIDE} elements outside the tree: choose an inner element)"
            ));
        } else if total == 0 {
            section.push("(nothing here is exposed to assistive technology)".into());
        }
        Ok(section)
    }

    /// `too_large` is the error for a reply that is too large.
    fn nodes(tab: &mut Tab, method: &str, params: Value, too_large: &str) -> Result<Vec<Node>> {
        match tab.call_as::<Tree>(method, params) {
            Ok(tree) => Ok(tree.nodes),
            Err(e) if e.message.contains("Space limit exceeded") => {
                Err(because("browser", failed(too_large)))
            }
            Err(e) => Err(e),
        }
    }

    /// The trees below the first match; several when the element itself is not in the
    /// accessibility tree (`role=none`). `false` when the search for them stopped early.
    fn subtree(tab: &mut Tab, selector: &str) -> Result<(Vec<Vec<Node>>, bool)> {
        let quoted = serde_json::to_string(selector)?;
        let found = tab.call(
            "Runtime.evaluate",
            json!({"expression": format!("document.querySelector({quoted})")}),
        )?;
        if let Some(exception) = found.get("exceptionDetails") {
            let text = exception["exception"]["description"]
                .as_str()
                .unwrap_or_default();
            return Err(invalid_selector(
                failed(format!("page script failed: {text}")),
                "--a11y",
                &quoted,
            ));
        }
        let Some(object) = found["result"]["objectId"].as_str() else {
            return Err(because(
                "not_found",
                input(format!("--a11y: no element matches {selector}")),
            ));
        };
        let described = tab.call("DOM.describeNode", json!({"objectId": object}))?;
        let mut waiting = vec![described["node"]["backendNodeId"].clone()];
        let mut groups = Vec::new();
        let mut outside = 0;
        while let Some(id) = waiting.pop() {
            let query = json!({"backendNodeId": id});
            let tree = nodes(tab, "Accessibility.queryAXTree", query, TOO_LARGE)?;
            if !tree.is_empty() {
                groups.push(tree);
                continue;
            }
            if outside == MAX_OUTSIDE {
                return Ok((groups, false));
            }
            outside += 1;
            let mut described = tab.call(
                "DOM.describeNode",
                json!({"backendNodeId": id, "depth": 1, "pierce": true}),
            )?;
            let node = &mut described["node"];
            if hides_value(node) {
                continue;
            }
            // A shadow tree replaces the children; its slots hold the ones that show.
            let shadow = node["shadowRoots"].as_array().and_then(|roots| {
                roots
                    .iter()
                    .find(|root| root["shadowRootType"] != "user-agent")
            });
            let inner = match shadow {
                Some(root) => vec![root["backendNodeId"].clone()],
                None => node["children"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|child| child["backendNodeId"].clone())
                    .collect(),
            };
            waiting.extend(inner.into_iter().rev());
        }
        Ok((groups, true))
    }

    /// Whether the value of this DOM node must not be printed. An unreadable node may be a
    /// password field that was just replaced, so it counts as one.
    fn is_password(tab: &mut Tab, id: Option<i64>) -> Result<bool> {
        let Some(id) = id else {
            return Ok(true);
        };
        match tab.call("DOM.describeNode", json!({"backendNodeId": id})) {
            Ok(described) => Ok(hides_value(&described["node"])),
            Err(e) if Instant::now() >= tab.deadline => Err(e),
            Err(_) => Ok(true),
        }
    }

    /// A password input, also while a "show password" button has made it a text input, as
    /// far as `autocomplete` tells.
    fn hides_value(node: &Value) -> bool {
        let attributes = node["attributes"].as_array().map_or(&[][..], Vec::as_slice);
        let has = |name: &str, wanted: &[&str]| {
            attributes.chunks(2).any(|pair| {
                pair[0] == name
                    && pair.get(1).and_then(Value::as_str).is_some_and(|value| {
                        value
                            .split_ascii_whitespace()
                            .any(|word| wanted.iter().any(|w| w.eq_ignore_ascii_case(word)))
                    })
            })
        };
        let name = node["nodeName"].as_str().unwrap_or_default();
        name.eq_ignore_ascii_case("input")
            && (has("type", &["password"])
                || has("autocomplete", &["current-password", "new-password"]))
    }

    /// `{state, values}`: the values of secret fields that the browser does not mask in the
    /// tree. Those are fields that CSS masks, and inputs that are a password only by their
    /// `autocomplete`. They can be anywhere, also outside the tree: the name of another
    /// element can repeat a value, and so can the text below a field that is not in the
    /// tree. Scripts cannot look into closed shadow roots.
    const PLAIN_VALUES: &str = r#"(()=>{
const get=(type,key)=>Object.getOwnPropertyDescriptor(type.prototype,key).get;
const shadowOf=get(Element,'shadowRoot'),textOf=get(Node,'textContent');
const has=Element.prototype.hasAttribute,values=new Set(),roots=[document];
const other=/^(button|checkbox|color|file|hidden|image|password|radio|range|reset|submit)$/;
const password=/(^|\s)(current|new)-password(\s|$)/i;
for(const root of roots){
 const all=(root===document?Document:DocumentFragment).prototype.querySelectorAll;
 for(const e of all.call(root,'*')){
  const inner=shadowOf.call(e);
  if(inner)roots.push(inner);
  const isInput=e instanceof HTMLInputElement;
  const isField=isInput||e instanceof HTMLTextAreaElement;
  if(isInput?other.test(e.type):!isField&&!has.call(e,'contenteditable'))continue;
  const mask=getComputedStyle(e).getPropertyValue('-webkit-text-security');
  const named=isInput&&password.test(e.getAttribute('autocomplete')??'');
  if(!named&&(!mask||mask==='none'))continue;
  const value=isField?e.value:textOf.call(e);
  if(!value)continue;
  values.add(value);
  if(isInput&&e.type==='number')values.add(String(e.valueAsNumber))}}
return{state:'found',values:[...values]}})()"#;

    /// See `PLAIN_VALUES`. The values are only compared, never printed. Without a complete
    /// answer, this is an error, so that nothing is printed unchecked.
    fn plain_values(tab: &mut Tab) -> Result<Vec<String>> {
        let mut seen = World::new().eval(tab, PLAIN_VALUES)?;
        if seen["state"] != "found" {
            return Err(failed("Runtime.evaluate: the page was replaced"));
        }
        Ok(serde_json::from_value(seen["values"].take())?)
    }

    /// The values of secret fields, each on one line, the longest first.
    #[derive(Default)]
    struct Secrets(Vec<String>);

    impl Secrets {
        /// Shorter values are common in ordinary text, so only whole words are hidden.
        /// Otherwise, the gaps in the text would tell the value.
        const MIN_PART: usize = 4;

        fn new(values: Vec<String>) -> Self {
            let mut values: Vec<String> = values
                .iter()
                .map(|value| flat(value, usize::MAX))
                .filter(|value| !value.chars().all(|c| MASKS.contains(&c)))
                .collect();
            values.sort_unstable_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
            values.dedup();
            Self(values)
        }

        /// The function `text` without these values.
        fn text(&self, raw: &str) -> String {
            network::clip(&self.full(raw), TEXT_CHARS)
        }

        /// The function `full` without these values. They are looked for in the whole text,
        /// as a part of one could be left after it is shortened.
        fn full(&self, raw: &str) -> String {
            if self.0.is_empty() {
                return full(raw);
            }
            let text = flat(raw, usize::MAX);
            // All are found before any is replaced: one value can end with the start of
            // another one.
            let mut hidden = vec![false; text.len()];
            for secret in &self.0 {
                Self::mark(&text, secret, &mut hidden);
            }
            let mut out = String::new();
            let mut inside = false;
            for (at, c) in text.char_indices() {
                if !hidden[at] {
                    out.push(c);
                } else if !inside {
                    out.push_str("•••");
                }
                inside = hidden[at];
            }
            full(&out)
        }

        /// Sets `hidden` for the bytes of `text` that belong to `secret`.
        fn mark(text: &str, secret: &str, hidden: &mut [bool]) {
            let part = secret.chars().count() >= Self::MIN_PART;
            let mut from = 0;
            while let Some(at) = text[from..].find(secret).map(|found| from + found) {
                let end = at + secret.len();
                // What a longer value hides is not a part of this word.
                let in_word = |next: Option<(usize, char)>| {
                    next.is_some_and(|(at, c)| !hidden[at] && c.is_alphanumeric())
                };
                let before = text[..at].char_indices().next_back();
                let after = text[end..].chars().next().map(|c| (end, c));
                if part || !in_word(before) && !in_word(after) {
                    hidden[at..end].fill(true);
                }
                // The next one can start inside this one.
                from = at + text[at..].chars().next().map_or(1, char::len_utf8);
            }
        }
    }

    fn text(raw: &str) -> String {
        network::clip(&full(raw), TEXT_CHARS)
    }

    /// Text on one line, not shortened. A run of mask characters is a masked value, so its
    /// length and the character are hidden too.
    fn full(raw: &str) -> String {
        let mut out = String::new();
        let mut run = 0;
        for c in raw.chars() {
            run = if MASKS.contains(&c) { run + 1 } else { 0 };
            if run == 2 {
                out.pop();
                out.push_str("•••");
            } else if run < 2 {
                out.push(c);
            }
        }
        flat(&out, usize::MAX)
    }

    fn property<'a>(node: &'a Node, name: &str) -> &'a Value {
        node.properties
            .iter()
            .find(|(found, _)| *found == name)
            .map_or(&Value::Null, |(_, value)| value)
    }

    fn states(node: &Node) -> String {
        let mut out = String::new();
        for name in FLAGS {
            // The page itself is nearly always focused.
            if property(node, name) == true
                && !(name == "focused" && node.role.as_deref() == Some("RootWebArea"))
            {
                out.push_str(&format!(" {name}"));
            }
        }
        for name in SETTINGS {
            let value = match property(node, name) {
                Value::Null => continue,
                Value::String(value) => flat(value, 20),
                value => value.to_string(),
            };
            if name != "invalid" || value != "false" {
                out.push_str(&format!(" {name}={value}"));
            }
        }
        out
    }

    /// A node that is printed, with its shortened texts.
    struct Entry<'a> {
        node: &'a Node,
        depth: usize,
        role: &'a str,
        name: &'a str,
        /// ` value=…`, or nothing.
        shown: &'a str,
        /// The value may belong to a password field.
        check_value: bool,
        /// The value is shown as mask characters.
        masked: bool,
        /// There are nodes below it, unless its value is hidden.
        more: bool,
    }

    impl Entry<'_> {
        /// Whether its value and all nodes below it must be hidden. `password` tells that
        /// for the value of a DOM node.
        fn is_hidden(&self, password: &mut dyn FnMut(Option<i64>) -> Result<bool>) -> Result<bool> {
            Ok(self.check_value && (self.masked || password(self.node.dom_id)?))
        }
    }

    /// `password` that asks only once about each DOM node.
    fn once<'a>(
        password: &'a mut dyn FnMut(Option<i64>) -> Result<bool>,
    ) -> impl FnMut(Option<i64>) -> Result<bool> + 'a {
        let mut known = HashMap::new();
        move |id| {
            if let Some(&hidden) = known.get(&id) {
                return Ok(hidden);
            }
            let hidden = password(id)?;
            known.insert(id, hidden);
            Ok(hidden)
        }
    }

    /// `plain` and the hidden values in the tree, also of fields that scripts cannot see. A
    /// name can repeat the value of a later field, so this comes before any output. After
    /// `MAX_NODES` nodes, the DOM is not asked.
    fn find_secrets(
        groups: &[Vec<Node>],
        plain: Vec<String>,
        password: &mut dyn FnMut(Option<i64>) -> Result<bool>,
    ) -> Result<Secrets> {
        let mut values = plain;
        let mut seen = 0;
        walk(groups, &Secrets::default(), &mut |entry| {
            seen += 1;
            let hidden = if seen > MAX_NODES {
                entry.masked
            } else {
                entry.is_hidden(password)?
            };
            if hidden {
                match &entry.node.value {
                    Value::String(value) => values.push(value.clone()),
                    Value::Number(value) => values.push(value.to_string()),
                    _ => {}
                }
            }
            Ok(hidden)
        })?;
        Ok(Secrets::new(values))
    }

    /// The lines of the first `MAX_NODES` nodes and the number of all nodes. `groups` are
    /// separate trees. `plain` is from `plain_values`. `password` tells whether the value
    /// of a DOM node must be hidden.
    fn render(
        groups: &[Vec<Node>],
        plain: Vec<String>,
        password: &mut dyn FnMut(Option<i64>) -> Result<bool>,
    ) -> Result<(Vec<String>, usize)> {
        let mut password = once(password);
        let secrets = find_secrets(groups, plain, &mut password)?;
        let mut lines = Vec::new();
        let mut total = 0;
        walk(groups, &secrets, &mut |entry| {
            total += 1;
            if total > MAX_NODES {
                return Ok(false);
            }
            let hidden = entry.is_hidden(&mut password)?;
            let indent = "  ".repeat(entry.depth.min(MAX_INDENT));
            let mut line = format!("{indent}{}", entry.role);
            if !entry.name.is_empty() {
                line.push_str(&format!(" {}", serde_json::to_string(entry.name)?));
            }
            line.push_str(if hidden { " value hidden" } else { entry.shown });
            line.push_str(&states(entry.node));
            if entry.role == "Iframe" {
                line.push_str(" (content not shown)");
            }
            lines.push(line);
            Ok(hidden)
        })?;
        Ok((lines, total))
    }

    /// Call `visit` for each node that is printed, in order, with `secrets` hidden in its
    /// texts. If it returns `true`, the node's value is hidden, and the nodes below it are
    /// skipped.
    fn walk(
        groups: &[Vec<Node>],
        secrets: &Secrets,
        visit: &mut dyn FnMut(&Entry) -> Result<bool>,
    ) -> Result<()> {
        for group in groups {
            let by_id: HashMap<&str, &Node> =
                group.iter().map(|node| (&*node.node_id, node)).collect();
            let children = |node: &Node| -> Vec<&Node> {
                node.child_ids
                    .iter()
                    .filter_map(|child| by_id.get(&**child).copied())
                    .collect()
            };
            let top = Rc::new([String::new(), String::new()]);
            // Hidden children must never come back as trees of their own.
            let inner_ids: HashSet<&str> = group
                .iter()
                .flat_map(|node| &node.child_ids)
                .map(|child| &**child)
                .collect();
            let mut stack: Vec<(&Node, usize, Rc<[String; 2]>)> = group
                .iter()
                .rev()
                .filter(|node| {
                    !inner_ids.contains(&*node.node_id)
                        && node
                            .parent_id
                            .as_ref()
                            .is_none_or(|parent| !by_id.contains_key(&**parent))
                })
                .map(|node| (node, 0, top.clone()))
                .collect();
            let mut seen = HashSet::new();
            // A loop, not recursion: pages can nest very deeply. `said` is the name and
            // value of the line above, which text children often repeat.
            while let Some((node, depth, said)) = stack.pop() {
                let role = match node.role.as_deref() {
                    // Pieces of the text in their parent.
                    Some("InlineTextBox" | "LineBreak") => continue,
                    Some(role) => flat(role, 40),
                    None => "unknown".into(),
                };
                if !seen.insert(&*node.node_id) {
                    continue;
                }
                let name = secrets.text(node.name.as_deref().unwrap_or_default());
                let is_text = role == "StaticText";
                if is_text && (name.is_empty() || said.contains(&name)) {
                    continue;
                }
                let field = property(node, "editable") == "plaintext";
                let inner = |child: &&Node| !(field && property(child, "editable") == "plaintext");
                let mut below = children(node);
                let (mut next_depth, mut next_said) = (depth, said);
                let plain = matches!(role.as_str(), "generic" | "none") && name.is_empty();
                if !node.ignored && !plain {
                    let mut value = match &node.value {
                        Value::String(raw) => secrets.text(raw),
                        Value::Null => String::new(),
                        value => secrets.text(&value.to_string()),
                    };
                    let shown = match &node.value {
                        // The text of rich editors is in their children.
                        _ if value.is_empty() || property(node, "editable") == "richtext" => {
                            String::new()
                        }
                        Value::String(_) => format!(" value={}", serde_json::to_string(&value)?),
                        _ => format!(" value={value}"),
                    };
                    let has_text = node.value.is_string() && !shown.is_empty();
                    let check_value = has_text || (node.value.is_number() && node.dom_id.is_some());
                    // Chrome gives the plain value of a field that only CSS masks.
                    let masked = || below.iter().any(|child| shows_mask(child, &children));
                    let entry = Entry {
                        node,
                        depth,
                        role: &role,
                        name: &name,
                        shown: &shown,
                        check_value,
                        masked: check_value && field && masked(),
                        more: below.iter().any(inner),
                    };
                    if visit(&entry)? {
                        value.clear();
                        below.clear();
                    }
                    next_depth += 1;
                    next_said = Rc::new([name, value]);
                }
                // The value stands for the text inside a field.
                stack.extend(
                    below
                        .into_iter()
                        .filter(inner)
                        .rev()
                        .map(|child| (child, next_depth, next_said.clone())),
                );
            }
        }
        Ok(())
    }

    /// The printed role and the whole name of a `--click-role` value. As in the lines of
    /// `--a11y`, the name can be in quotes.
    pub fn parse_target(value: &str) -> Result<(String, String)> {
        let (role, name) = value
            .split_once('=')
            .ok_or_else(|| input("--click-role expects ROLE=NAME"))?;
        if role.is_empty() || role.contains(|c: char| c.is_whitespace() || c.is_control()) {
            return Err(input(
                "--click-role expects ROLE=NAME, with the role as one word",
            ));
        }
        let name = if name.starts_with('"') {
            let problem = "--click-role: a quoted name must be exactly as --a11y prints it";
            serde_json::from_str::<String>(name).map_err(|_| input(problem))?
        } else {
            name.to_owned()
        };
        let whole = full(&name);
        // This stands for any hidden text, so it must not match another masked name.
        if whole.contains("•••") {
            return Err(input(
                "--click-role: the name has a masked part (•••), which cannot be matched",
            ));
        }
        if whole.chars().count() == TEXT_CHARS + 1 && whole.ends_with('…') {
            return Err(input(
                "--click-role: the name was shortened by --a11y: give the whole name",
            ));
        }
        Ok((role.to_owned(), whole))
    }

    /// `ROLE=NAME` for messages.
    pub fn show_target(role: &str, name: &str) -> String {
        format!("{}={}", flat(role, 40), text(name))
    }

    /// A printed node with the role and name that `--click-role` looks for.
    pub struct Match {
        pub dom_id: Option<i64>,
        /// Its states, and the closest node around it that has a name.
        about: String,
    }

    /// The first `MAX_MATCHES` nodes of the main frame that `--a11y` would print, without
    /// its limit, with this role and whole name, and how many there are.
    pub fn matches(tab: &mut Tab, role: &str, name: &str) -> Result<(Vec<Match>, usize)> {
        tab.allow_large_messages();
        let too_large = format!(
            "--click-role {}: the accessibility tree is too large (use --click CSS)",
            show_target(role, name)
        );
        let method = "Accessibility.getFullAXTree";
        let tree = nodes(tab, method, json!({}), &too_large)?;
        let plain = plain_values(tab)?;
        find(&[tree], plain, role, name, &mut |id| is_password(tab, id))
    }

    /// `matches` in `groups`; `plain` and `password` as for `render`. Names are compared as
    /// they are printed, but not shortened. Nothing below a node with a hidden value is
    /// compared.
    fn find(
        groups: &[Vec<Node>],
        plain: Vec<String>,
        role: &str,
        name: &str,
        password: &mut dyn FnMut(Option<i64>) -> Result<bool>,
    ) -> Result<(Vec<Match>, usize)> {
        let mut password = once(password);
        let secrets = find_secrets(groups, plain, &mut password)?;
        let mut found = Vec::new();
        let mut total = 0;
        // The nodes around the current one, outermost first; empty without a name.
        let mut around: Vec<String> = Vec::new();
        walk(groups, &secrets, &mut |entry| {
            around.truncate(entry.depth);
            let whole = || secrets.full(entry.node.name.as_deref().unwrap_or_default());
            if entry.role == role && whole() == name {
                total += 1;
                if found.len() < MAX_MATCHES {
                    let mut about = states(entry.node);
                    if let Some(outer) = around.iter().rev().find(|outer| !outer.is_empty()) {
                        about.push_str(&format!(", in {outer}"));
                    }
                    found.push(Match {
                        dom_id: entry.node.dom_id,
                        about,
                    });
                }
            }
            // Everything is in the page itself, so it does not help to choose.
            let label = if entry.name.is_empty() || entry.role == "RootWebArea" {
                String::new()
            } else {
                let name = serde_json::to_string(&flat(entry.name, 60))?;
                format!("{} {name}", entry.role)
            };
            around.push(label);
            Ok(entry.more && entry.is_hidden(&mut password)?)
        })?;
        Ok((found, total))
    }

    /// The line for one of several matches: its tag with its id, or else its first class,
    /// and what else is known about it. Never its value.
    pub fn describe(tab: &mut Tab, found: &Match) -> String {
        let query = json!({"backendNodeId": found.dom_id});
        let tag = match found.dom_id.map(|_| tab.call("DOM.describeNode", query)) {
            Some(Ok(described)) => tag(&described["node"]),
            _ => "(no element)".into(),
        };
        format!("{tag}{}", found.about)
    }

    fn tag(node: &Value) -> String {
        let attributes = node["attributes"].as_array().map_or(&[][..], Vec::as_slice);
        let first_word = |name: &str| {
            let mut pairs = attributes.chunks(2);
            let pair = pairs.find(|pair| pair[0] == name)?;
            pair.get(1)?.as_str()?.split_ascii_whitespace().next()
        };
        let mut tag = node["nodeName"].as_str().unwrap_or_default().to_lowercase();
        if let Some(id) = first_word("id") {
            tag.push_str(&format!("#{id}"));
        } else if let Some(class) = first_word("class") {
            tag.push_str(&format!(".{class}"));
        }
        flat(&tag, 60)
    }

    /// Whether the text in a field is shown as mask characters.
    fn shows_mask<'a>(node: &'a Node, children: &dyn Fn(&'a Node) -> Vec<&'a Node>) -> bool {
        let mut stack = vec![(node, 0)];
        while let Some((node, depth)) = stack.pop() {
            let name = node.name.as_deref().unwrap_or_default();
            if !name.is_empty() && name.chars().all(|c| MASKS.contains(&c)) {
                return true;
            }
            // A field's text is at most a few wrappers deep.
            if depth < 4 {
                stack.extend(children(node).into_iter().map(|child| (child, depth + 1)));
            }
        }
        false
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Without values from scripts.
        fn render(
            groups: &[Vec<Node>],
            password: &mut dyn FnMut(Option<i64>) -> Result<bool>,
        ) -> Result<(Vec<String>, usize)> {
            super::render(groups, Vec::new(), password)
        }

        fn find(
            groups: &[Vec<Node>],
            role: &str,
            name: &str,
            password: &mut dyn FnMut(Option<i64>) -> Result<bool>,
        ) -> Result<(Vec<Match>, usize)> {
            super::find(groups, Vec::new(), role, name, password)
        }

        /// The names come before the fields whose values they repeat.
        #[test]
        fn names_and_texts_do_not_repeat_hidden_values() {
            let none = || json!({});
            let field = |value: &str| with(json!(value), &[("editable", json!("plaintext"))]);
            let long = format!("{}SECRET", "x".repeat(TEXT_CHARS - 2));
            let tree = vec![
                node(1, "main", "", &[2, 3, 4, 6, 9, 10, 11, 12, 13], none()),
                node(2, "checkbox", "Remember  my SECRET now", &[], none()),
                node(3, "button", "Go on", &[], none()),
                // Only CSS masks this one.
                node(4, "textbox", "Pin my SECRET", &[5], field("my\n SECRET")),
                node(5, "StaticText", "••••••", &[], none()),
                // The text of a field that is not in the tree, which only scripts know.
                node(6, "none", "", &[7], json!({"ignored": true})),
                node(7, "generic", "", &[8], none()),
                node(8, "StaticText", "SECRET", &[], none()),
                // Found by its DOM node.
                node(9, "textbox", "", &[], field("7")),
                node(10, "group", "Step 7 of 17, 7x", &[], none()),
                node(11, "spinbutton", "Code", &[], with(json!(4321), &[])),
                // Not even a part of one is left where the text is cut.
                node(12, "heading", &long, &[], none()),
                node(13, "textbox", "Email", &[], field("a@b.c")),
            ];
            let groups = [tree];
            let plain = || ["SECRET", "4321", "••••", " "].map(str::to_owned).to_vec();
            let mut password = |id: Option<i64>| -> Result<bool> { Ok(id == Some(9)) };
            let (lines, _) = super::render(&groups, plain(), &mut password).unwrap();
            let cut = format!("  heading \"{}••…\"", "x".repeat(TEXT_CHARS - 2));
            assert_eq!(
                lines,
                [
                    "main",
                    r#"  checkbox "Remember ••• now""#,
                    r#"  button "Go on""#,
                    r#"  textbox "Pin •••" value hidden"#,
                    r#"  StaticText "•••""#,
                    "  textbox value hidden",
                    r#"  group "Step ••• of 17, 7x""#,
                    r#"  spinbutton "Code" value=•••"#,
                    cut.as_str(),
                    r#"  textbox "Email" value="a@b.c""#,
                ]
            );
            for (role, name, count) in [
                ("button", "Go on", 1),
                ("checkbox", "Remember my SECRET now", 0),
                ("StaticText", "SECRET", 0),
            ] {
                let (_, total) = super::find(&groups, plain(), role, name, &mut password).unwrap();
                assert_eq!(total, count, "{role}={name}");
            }
        }

        #[test]
        fn overlapping_secrets_are_hidden_whole() {
            let secrets = Secrets::new(
                ["abcde", "defgh", "xyxy", "ü1üü", "7"]
                    .map(str::to_owned)
                    .to_vec(),
            );
            for (raw, expected) in [
                ("an abcdefgh here", "an ••• here"),
                ("xyxyxy!", "•••!"),
                ("ü1üü1üü.", "•••."),
                ("abcde7 and x7", "••• and x7"),
                ("abcd efgh 77", "abcd efgh 77"),
            ] {
                assert_eq!(secrets.full(raw), expected, "{raw}");
            }
        }

        /// A node from `(id, role, name, children)` with more fields from `extra`.
        fn node(id: u64, role: &str, name: &str, children: &[u64], extra: Value) -> Node {
            let children: Vec<String> = children.iter().map(u64::to_string).collect();
            let mut node = json!({"nodeId": id.to_string(), "ignored": false,
                "role": {"value": role}, "name": {"value": name},
                "childIds": children, "backendDOMNodeId": id});
            for (key, value) in extra.as_object().unwrap() {
                node[key] = value.clone();
            }
            serde_json::from_value(node).unwrap()
        }

        fn with(value: Value, properties: &[(&str, Value)]) -> Value {
            let properties: Vec<Value> = properties
                .iter()
                .map(|(name, value)| json!({"name": name, "value": {"value": value}}))
                .collect();
            json!({"value": {"value": value}, "properties": properties})
        }

        #[test]
        fn trees_are_flattened_and_secrets_hidden() {
            let none = || json!({});
            let field = |value: &str| with(json!(value), &[("editable", json!("plaintext"))]);
            let inside = || with(Value::Null, &[("editable", json!("plaintext"))]);
            let tree = vec![
                node(
                    1,
                    "RootWebArea",
                    "A \"page\"",
                    &[2, 20, 99],
                    with(Value::Null, &[("focused", json!(true))]),
                ),
                node(
                    2,
                    "none",
                    "",
                    &[3, 5, 8, 11, 14, 17],
                    json!({"ignored": true, "parentId": "1"}),
                ),
                // The text child repeats the heading.
                node(
                    3,
                    "heading",
                    "Sign\n in",
                    &[4],
                    with(Value::Null, &[("level", json!(1))]),
                ),
                node(4, "StaticText", " Sign in ", &[40], none()),
                node(40, "InlineTextBox", "Sign in", &[], none()),
                node(
                    5,
                    "textbox",
                    "Email",
                    &[6],
                    with(
                        json!("a@b.c"),
                        &[
                            ("editable", json!("plaintext")),
                            ("required", json!(true)),
                            ("invalid", json!("false")),
                            ("focused", json!(true)),
                        ],
                    ),
                ),
                node(6, "generic", "", &[7], inside()),
                node(7, "StaticText", "a@b.c", &[], inside()),
                // The DOM says it is a password field, whatever Chrome exposes.
                node(8, "textbox", "Password", &[9], field("SECRET")),
                node(9, "generic", "", &[10], none()),
                node(10, "StaticText", "SECRET", &[], none()),
                // Only CSS masks this one: the value is plain, its text is not.
                node(11, "textbox", "Pin", &[12], field("SECRET")),
                node(12, "generic", "", &[13], inside()),
                node(13, "StaticText", "■■■■■■", &[], inside()),
                // Masked text outside of a known field, and in a name.
                node(14, "heading", "Enter •••••• now", &[15, 16], none()),
                node(15, "StaticText", "Enter", &[], none()),
                node(16, "StaticText", "••••••••", &[], none()),
                node(17, "generic", "", &[18], none()),
                node(18, "slider", "", &[], with(json!(4), &[])),
                node(
                    20,
                    "checkbox",
                    "Remember",
                    &[20],
                    with(
                        Value::Null,
                        &[
                            ("checked", json!("mixed")),
                            ("disabled", json!(true)),
                            ("expanded", json!(false)),
                        ],
                    ),
                ),
                node(99, "Iframe", "ad", &[], none()),
            ];
            let mut asked = Vec::new();
            let (lines, total) = render(&[tree], &mut |id| {
                asked.push(id.unwrap());
                Ok(id == Some(8))
            })
            .unwrap();
            assert_eq!(
                lines,
                [
                    r#"RootWebArea "A \"page\"""#,
                    r#"  heading "Sign in" level=1"#,
                    r#"  textbox "Email" value="a@b.c" focused required"#,
                    r#"  textbox "Password" value hidden"#,
                    r#"  textbox "Pin" value hidden"#,
                    r#"  heading "Enter ••• now""#,
                    r#"    StaticText "Enter""#,
                    r#"    StaticText "•••""#,
                    "  slider value=4",
                    r#"  checkbox "Remember" disabled checked=mixed expanded=false"#,
                    r#"  Iframe "ad" (content not shown)"#,
                ]
            );
            assert_eq!(total, lines.len());
            assert_eq!(asked, [5, 8, 18]);
        }

        #[test]
        fn role_targets_are_read_as_they_are_printed() {
            let long = "é".repeat(TEXT_CHARS + 30);
            let with_long = format!("button={long}");
            for (value, role, name) in [
                ("button=Save", "button", "Save"),
                ("button=a=b", "button", "a=b"),
                ("button=  Save \n as ", "button", "Save as"),
                (r#"button="A \"b\"""#, "button", "A \"b\""),
                (r#"button=A \"b"#, "button", r#"A \"b"#),
                ("slider=", "slider", ""),
                ("slider=\"\"", "slider", ""),
                ("button=• item", "button", "• item"),
                (with_long.as_str(), "button", long.as_str()),
            ] {
                let parsed = parse_target(value).unwrap();
                assert_eq!((&*parsed.0, &*parsed.1), (role, name), "{value}");
            }
            let cut = format!("button={}", text(&long));
            for bad in [
                "button",
                "=Save",
                "button \"a=b\"",
                " button=Save",
                "button=\"Save",
                "button=\"Save\" focused",
                "button=Pin •••",
                "button=◦■",
                cut.as_str(),
            ] {
                assert_eq!(parse_target(bad).unwrap_err().code, 2, "{bad}");
            }
            assert_eq!(show_target("button", &long), cut);
        }

        #[test]
        fn roles_match_only_whole_names_that_are_printed() {
            let none = || json!({});
            let long = "x".repeat(TEXT_CHARS + 10);
            let tree = vec![
                node(
                    1,
                    "RootWebArea",
                    "Page",
                    &[2, 3, 4, 6, 8, 9, 10, 12, 14],
                    none(),
                ),
                node(2, "button", " Save\n as ", &[], none()),
                node(3, "button", "Save", &[], json!({"ignored": true})),
                node(4, "dialog", "Settings", &[5], none()),
                node(
                    5,
                    "button",
                    "Save",
                    &[],
                    with(Value::Null, &[("disabled", json!(true))]),
                ),
                // Neither a hidden value nor anything below it is compared.
                node(6, "textbox", "Password", &[7], with(json!("SECRET"), &[])),
                node(7, "StaticText", "SECRET", &[], none()),
                node(8, "button", &long, &[], none()),
                node(9, "button", "Pin ••••", &[], none()),
                // The text repeats the name above it, so it is not printed.
                node(10, "heading", "Title", &[11], none()),
                node(11, "StaticText", "Title", &[], none()),
                node(12, "generic", "", &[13], none()),
                node(13, "slider", "", &[], none()),
                node(14, "button", &format!("{long}y"), &[], none()),
            ];
            let groups = [tree];
            let look = |role: &str, name: &str| {
                let (found, total) =
                    find(&groups, role, name, &mut |id| Ok(id == Some(6))).unwrap();
                assert_eq!(found.len(), total);
                let ids = found.iter().map(|one| one.dom_id.unwrap());
                ids.collect::<Vec<_>>()
            };
            assert_eq!(look("button", "Save as"), [2]);
            assert_eq!(look("button", "Save"), [5]);
            assert_eq!(look("textbox", "Password"), [6]);
            assert_eq!(look("button", &long), [8]);
            assert_eq!(look("heading", "Title"), [10]);
            assert_eq!(look("slider", ""), [13]);
            for (role, name) in [
                ("StaticText", "SECRET"),
                ("StaticText", "Title"),
                ("generic", ""),
                ("button", "save"),
                ("button", "Pin"),
                ("Button", "Save"),
            ] {
                assert!(look(role, name).is_empty(), "{role}={name}");
            }
            let (found, _) = find(&groups, "button", "Save", &mut |_| Ok(true)).unwrap();
            assert_eq!(found[0].about, " disabled, in dialog \"Settings\"");

            // More than are printed, but all are counted.
            let ids: Vec<u64> = (2..7_002).collect();
            let mut tree = vec![node(1, "main", "", &ids, none())];
            tree.extend(ids.iter().map(|&id| node(id, "button", "Go", &[], none())));
            let (found, total) = find(&[tree], "button", "Go", &mut |_| Ok(true)).unwrap();
            assert_eq!((found.len(), total), (MAX_MATCHES, 7_000));
        }

        #[test]
        fn every_mask_hides_the_length() {
            for mask in MASKS {
                for length in [2, 3, 20] {
                    let masked = mask.to_string().repeat(length);
                    assert_eq!(text(&masked), "•••", "{masked}");
                    assert_eq!(text(&format!("a {masked} b")), "a ••• b", "{masked}");
                }
                // A bullet point.
                assert_eq!(text(&format!("{mask} item")), format!("{mask} item"));
            }
            assert_eq!(text("•◦■■ x •"), "••• x •");

            // As the text of a value, of a name and of a field.
            let field = |value: &str| with(json!(value), &[("editable", json!("plaintext"))]);
            for mask in ["••••••", "◦◦◦◦◦◦", "■■■■■■"] {
                let tree = vec![
                    node(1, "main", mask, &[2, 3, 4], json!({})),
                    node(2, "textbox", "Code", &[], field(mask)),
                    node(3, "StaticText", &format!("Pin {mask}"), &[], json!({})),
                    node(4, "textbox", "Pin", &[5], field("SECRET")),
                    node(5, "StaticText", mask, &[], json!({})),
                ];
                let (lines, _) = render(&[tree], &mut |_| Ok(false)).unwrap();
                assert_eq!(
                    lines,
                    [
                        r#"main "•••""#,
                        r#"  textbox "Code" value="•••""#,
                        r#"  StaticText "Pin •••""#,
                        r#"  textbox "Pin" value hidden"#,
                    ]
                );
            }
        }

        /// A reply as Chrome sends it, with fields that are not used.
        #[test]
        fn replies_keep_only_what_is_printed() {
            let reply = r#"{"nodes":[
                {"nodeId":"1","ignored":false,"role":{"type":"internalRole","value":"RootWebArea"},
                 "chromeRole":{"type":"internalRole","value":144},
                 "name":{"type":"computedString","value":"A\u00e9","sources":[{"type":"x"}]},
                 "properties":[{"name":"focusable","value":{"type":"booleanOrUndefined","value":true}},
                  {"name":"level","value":{"type":"integer","value":2}},
                  {"name":"b\u0075sy","value":{"type":"boolean","value":true}},
                  {"name":"url","value":{"type":"string"}}],
                 "childIds":["2"],"backendDOMNodeId":7,"frameId":"F"},
                {"nodeId":"2","ignored":true,"ignoredReasons":[{"name":"x","value":{}}],
                 "parentId":"1","childIds":[],"role":{"type":"role"},
                 "value":{"type":"number","value":1.5}}],"more":1}"#;
            let tree: Tree = serde_json::from_str(reply).unwrap();
            let [first, second] = &tree.nodes[..] else {
                panic!("{} nodes", tree.nodes.len());
            };
            assert_eq!((&*first.node_id, first.dom_id), ("1", Some(7)));
            assert_eq!(first.role.as_deref(), Some("RootWebArea"));
            assert_eq!(first.name.as_deref(), Some("Aé"));
            assert_eq!(first.child_ids, ["2".into()].into());
            let properties = [("level", json!(2)), ("busy", json!(true))];
            assert_eq!(*first.properties, properties);
            assert!(second.ignored && second.role.is_none() && second.name.is_none());
            assert_eq!(second.parent_id.as_deref(), Some("1"));
            assert_eq!((second.dom_id, &second.value), (None, &json!(1.5)));
            assert!(serde_json::from_str::<Tree>("{}").unwrap().nodes.is_empty());
        }

        #[test]
        fn long_text_and_many_nodes_are_cut() {
            let long = "é".repeat(500);
            let ids: Vec<u64> = (2..7_003).collect();
            let mut tree = vec![node(1, "main", &long, &ids, json!({}))];
            tree.extend(ids.iter().map(|&id| {
                let value = with(json!(long), &[]);
                node(id, "textbox", "", &[], value)
            }));
            let mut asked = 0;
            let (lines, total) = render(&[tree], &mut |_| {
                asked += 1;
                Ok(false)
            })
            .unwrap();
            assert_eq!((lines.len(), total), (MAX_NODES, 7_002));
            // No DOM lookups for nodes that are only counted.
            assert_eq!(asked, MAX_NODES - 1);
            let cut = format!("\"{}…\"", "é".repeat(TEXT_CHARS));
            assert_eq!(lines[0], format!("main {cut}"));
            assert_eq!(lines[1], format!("  textbox value={cut}"));

            // Deeper than serde_json or the stack could take as nested data.
            let deep: Vec<Node> = (1..=100_000)
                .map(|id| {
                    node(
                        id,
                        "group",
                        "g",
                        &[id + 1],
                        json!({"parentId": (id - 1).to_string()}),
                    )
                })
                .collect();
            let (lines, total) = render(&[deep], &mut |_| Ok(false)).unwrap();
            assert_eq!((lines.len(), total), (MAX_NODES, 100_000));
        }

        #[test]
        fn password_fields_are_known_by_their_attributes() {
            let check = |name: &str, attributes: &[&str]| {
                hides_value(&json!({"nodeName": name, "attributes": attributes}))
            };
            assert!(check("INPUT", &["id", "p", "type", "PassWord"]));
            assert!(check(
                "input",
                &["type", "text", "autocomplete", "section-a New-Password"]
            ));
            assert!(!check("INPUT", &["type", "text", "name", "password"]));
            assert!(!check("DIV", &["type", "password"]));
            assert!(!check("INPUT", &[]));
        }
    }
}

/// Requests as redacted rows (`--network`), and the URL redaction `--tabs` shares.
pub(crate) mod network {
    use regex::Regex;
    use serde_json::Value;
    use std::{
        collections::{BTreeMap, HashMap},
        sync::OnceLock,
    };

    /// Rows printed.
    const MAX_ROWS: usize = 2_000;
    /// Requests kept in memory. Once full, the newest finished request without a failure
    /// makes room, so a failure after a flood of requests is still reported.
    const MAX_TRACKED: usize = 4_000;
    const URL_CHARS: usize = 200;

    /// `text`, or its first `max` characters and `…`.
    pub fn clip(text: &str, max: usize) -> String {
        match text.char_indices().nth(max) {
            Some((at, _)) => format!("{}…", &text[..at]),
            None => text.to_owned(),
        }
    }

    /// How often text can be percent-encoded and still be searched for a login. After
    /// that, it counts as one.
    const MAX_ENCODED: usize = 5;

    /// Closing punctuation of the sentence around a URL, as in `'URL'` or `(URL)`.
    const CLOSING: [char; 7] = ['\'', ')', ']', ',', '.', ';', ':'];

    /// `text` with each `%XX` decoded once, or `None` if there is none. Control characters
    /// are left out: browsers drop some of them.
    fn decode(text: &[u8]) -> Option<Vec<u8>> {
        let hex = |at: usize| char::from(*text.get(at)?).to_digit(16);
        let mut decoded = Vec::with_capacity(text.len());
        let (mut at, mut any) = (0, false);
        while at < text.len() {
            let escape = hex(at + 1).zip(hex(at + 2));
            let byte = match escape.filter(|_| text[at] == b'%') {
                Some((high, low)) => {
                    any = true;
                    at += 3;
                    (high * 16 + low) as u8
                }
                None => {
                    at += 1;
                    text[at - 1]
                }
            };
            if !byte.is_ascii_control() {
                decoded.push(byte);
            }
        }
        any.then_some(decoded)
    }

    /// Whether `found` is true for `text` after it was percent-decoded, once or more, or
    /// cannot be checked as it was encoded too often. Decoded text must not be printed.
    fn any_decoded(text: &str, found: impl Fn(&[u8]) -> bool) -> bool {
        let decoded = std::iter::successors(decode(text.as_bytes()), |text| decode(text));
        decoded
            .take(MAX_ENCODED + 1)
            .enumerate()
            .any(|(count, text)| count == MAX_ENCODED || found(&text))
    }

    /// Whether there is a URL with a login in `text`, or with an invalid port, which can be
    /// a part of a password.
    fn has_login(text: &[u8]) -> bool {
        static LOGIN: OnceLock<regex::bytes::Regex> = OnceLock::new();
        let login = LOGIN.get_or_init(|| {
            // Like browsers, with any number of slashes and backslashes.
            const SPECIAL: &str = r"(?:https?|ftp|file|\bwss?):[/\\]*";
            let pattern = [
                "(?i-u)(?:",
                SPECIAL,
                r"|[/\\]{2})[^/\\?#]+@|(?:",
                SPECIAL,
                r"|[a-z][a-z0-9+.-]*:[/\\]{2})[^/\\?#:@\[\]]*:[0-9]*[^/\\?#0-9]",
            ];
            regex::bytes::Regex::new(&pattern.concat()).expect("constant regex")
        });
        login.is_match(text)
    }

    /// Recognizable tokens, also in percent-decoded data that may not be UTF-8.
    /// Delimiters stay outside the match so adjacent tokens can share one.
    fn token_ranges(text: &[u8]) -> impl Iterator<Item = std::ops::Range<usize>> + '_ {
        static TOKEN: OnceLock<regex::bytes::Regex> = OnceLock::new();
        let token = TOKEN.get_or_init(|| {
            let kinds = [
                // GitHub, GitLab, npm
                "gh[pousr]_[A-Za-z0-9]{36,}",
                "github_pat_[A-Za-z0-9_]{40,}",
                "glpat-[A-Za-z0-9_-]{20,}",
                "npm_[A-Za-z0-9]{36}",
                // Stripe, AWS, Slack, Telegram
                "[rs]k_(?:live|test)_[A-Za-z0-9]{16,}",
                "(?:AKIA|ASIA)[A-Z0-9]{16}",
                "xox[abeoprs]-[0-9]{8,}-[A-Za-z0-9-]{8,}",
                "(?:bot)?[0-9]{6,}:[A-Za-z0-9_-]{35}",
                // Others, but also names: see below.
                "(?P<key>sk-[A-Za-z0-9_-]{32,})",
            ];
            let pattern = format!("(?-u)(?:{})", kinds.join("|"));
            regex::bytes::Regex::new(&pattern).expect("constant regex")
        });
        token.captures_iter(text).filter_map(|found| {
            let range = found.get(0).expect("whole match").range();
            if (range.start > 0 && text[range.start - 1].is_ascii_alphanumeric())
                || text.get(range.end).is_some_and(u8::is_ascii_alphanumeric)
            {
                return None;
            }
            let known = found.name("key").is_none_or(|key| {
                let has = |kind: fn(&u8) -> bool| key.as_bytes().iter().any(kind);
                has(u8::is_ascii_digit) && has(u8::is_ascii_uppercase)
            });
            known.then_some(range)
        })
    }

    fn has_token(text: &[u8]) -> bool {
        token_ranges(text).next().is_some() || has_jwt(text)
    }

    fn redact_tokens(text: &mut String) {
        let mut ranges = token_ranges(text.as_bytes());
        let Some(first) = ranges.next() else {
            return;
        };
        let mut out = String::new();
        let mut end = 0;
        for range in std::iter::once(first).chain(ranges) {
            // Token patterns match ASCII, so both indices are UTF-8 boundaries.
            out.push_str(&text[end..range.start]);
            out.push('…');
            end = range.end;
        }
        out.push_str(&text[end..]);
        *text = out;
    }

    fn has_jwt(text: &[u8]) -> bool {
        static HEADER: OnceLock<regex::bytes::Regex> = OnceLock::new();
        let header = HEADER.get_or_init(|| {
            regex::bytes::Regex::new(r"(?-u)[A-Za-z0-9_-]+\.").expect("constant regex")
        });
        header.find_iter(text).any(|part| {
            let rest = &text[part.end()..];
            let fields = rest
                .iter()
                .skip_while(|b| b.is_ascii_alphanumeric() || matches!(**b, b'-' | b'_'));
            if fields.copied().next() != Some(b'.') {
                return false;
            }
            let encoded = &text[part.start()..part.end() - 1];
            jwt_header(encoded)
                || encoded.windows(4).enumerate().any(|(at, bytes)| {
                    matches!(bytes[0], b'-' | b'_')
                        && &bytes[1..] == b"eyJ"
                        && jwt_header(&encoded[at + 1..])
                })
        })
    }

    fn jwt_header(header: &[u8]) -> bool {
        if header.len() % 4 == 1 {
            return false;
        }
        let mut decoded = Vec::with_capacity(header.len());
        let (mut buffer, mut bits) = (0_u16, 0);
        for &byte in header {
            let value = match byte {
                b'A'..=b'Z' => byte - b'A',
                b'a'..=b'z' => byte - b'a' + 26,
                b'0'..=b'9' => byte - b'0' + 52,
                b'-' => 62,
                b'_' => 63,
                _ => return false,
            };
            buffer = (buffer << 6) | u16::from(value);
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                decoded.push((buffer >> bits) as u8);
            }
        }
        serde_json::from_slice::<serde_json::Map<String, Value>>(&decoded).is_ok()
    }

    /// Hide JWTs, with all that is joined to them by the characters of a JWT. Text can touch
    /// the header, as in `\neyJ…` with a backslash, so it can begin anywhere in a part.
    fn redact_jwts(text: &str) -> String {
        static DOTTED: OnceLock<Regex> = OnceLock::new();
        let dotted = DOTTED.get_or_init(|| {
            Regex::new(r"[A-Za-z0-9_-]+(?:\.[A-Za-z0-9_-]*){2,}").expect("constant regex")
        });
        let redacted = dotted.replace_all(text, |found: &regex::Captures| {
            let run = &found[0];
            let mut parts = run.split('.');
            let hidden = has_jwt(run.as_bytes())
                || parts.any(|part| {
                    let mut starts = part.match_indices("eyJ");
                    starts.any(|(at, _)| jwt_header(&part.as_bytes()[at..]))
                });
            let safe = if hidden { "…" } else { run };
            safe.to_owned()
        });
        redacted.into_owned()
    }

    /// A URL's path. If there is a URL with a login in it, also an encoded one, all of it
    /// becomes `…`. Otherwise only segments with a certain token do.
    fn redact_path(path: &str) -> String {
        if has_login(path.as_bytes()) || any_decoded(path, has_login) {
            return "/…".into();
        }
        let slashes = ['/', '\\'];
        let segments = path.split_inclusive(slashes).map(|part| {
            let segment = part.trim_end_matches(slashes);
            if has_token(segment.as_bytes()) || any_decoded(segment, has_token) {
                format!("…{}", &part[segment.len()..])
            } else {
                part.to_owned()
            }
        });
        segments.collect()
    }

    /// Hide words that decode to a URL with a login or a recognizable token.
    fn redact_encoded(text: &str) -> String {
        if !text.contains('%') {
            return text.to_owned();
        }
        let is_end = |c: char| c.is_whitespace() || "\"<>`".contains(c);
        let words = text.split_inclusive(is_end).map(|part| {
            let word = part.trim_end_matches(is_end);
            if !any_decoded(word, |decoded| has_login(decoded) || has_token(decoded)) {
                return part.to_owned();
            }
            let bare = word.trim_start_matches(['(', '[', '\'']);
            let start = word.len() - bare.len();
            let end = start + bare.trim_end_matches(CLOSING).len();
            format!("{}…{}", &part[..start], &part[end..])
        });
        words.collect()
    }

    /// A URL that is safe to print: no userinfo or fragment, every query value replaced by
    /// `…`, `data:` as type and size, and only the scheme of other schemes whose rest is
    /// not a location. Host and path stay, except for a path with a URL that has a login
    /// and for certain tokens. So another secret in a path segment is shown.
    pub fn redact_url(raw: &str) -> String {
        if let Some(omitted) = omit_long(raw) {
            return omitted;
        }
        // Browsers drop these characters before they parse a URL.
        let raw = raw.trim_start_matches(|c: char| c <= ' ');
        let Some((scheme, rest)) = raw.split_once(':').filter(|(scheme, _)| scheme.len() <= 64)
        else {
            return if raw.is_empty() { "" } else { "…" }.into();
        };
        let scheme: String = scheme
            .chars()
            .filter(|c| !c.is_control())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        match scheme.as_str() {
            "data" => return data_url(rest),
            "about" if matches!(rest, "blank" | "srcdoc") => return format!("about:{rest}"),
            "http" | "https" | "ws" | "wss" | "file" => {}
            "about" | "blob" | "chrome" | "chrome-error" | "chrome-extension" | "devtools"
            | "edge" | "filesystem" | "javascript" | "view-source" => return format!("{scheme}:…"),
            _ => return "(other scheme):…".into(),
        }
        // Enough for the printed part: every query value shrinks to one character.
        let rest: String = rest.chars().filter(|c| !c.is_control()).collect();
        let rest = if scheme == "file" {
            let slash = ['/', '\\'];
            let host = rest.strip_prefix(slash).and_then(|r| r.strip_prefix(slash));
            host.unwrap_or(&rest)
        } else {
            // Like browsers: `http:/user:pw@host` and `http:\\host` also name a host.
            rest.trim_start_matches(['/', '\\'])
        };
        let end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
        let (authority, rest) = rest.split_at(end);
        let host = authority.rsplit('@').next().unwrap_or_default();
        // Not `host:port`: an unescaped `/`, `?` or `#` in a password ended the authority
        // early, and what is left of it would be printed.
        let port = match host.rfind(']') {
            Some(at) => &host[at + 1..],
            None => host.find(':').map_or("", |at| &host[at..]),
        };
        let digits = port.strip_prefix(':').unwrap_or(port);
        // Nor a login in which the characters around the password are encoded.
        let marks = |text: &[u8]| text.iter().filter(|b| b"@:/\\?#".contains(b)).count();
        let plain = marks(host.as_bytes());
        if !digits.bytes().all(|b| b.is_ascii_digit())
            || any_decoded(host, |text| marks(text) > plain)
        {
            return format!("{scheme}://…");
        }
        let rest = rest.split('#').next().unwrap_or_default();
        let (path, query) = match rest.split_once('?') {
            Some((path, query)) => (path, Some(query)),
            None => (rest, None),
        };
        let path = redact_path(path);
        let mut out = format!("{scheme}://{host}");
        for (index, part) in path.split(';').enumerate() {
            if index == 0 {
                out.push_str(part);
                continue;
            }
            // A path parameter (`;jsessionid=…`) up to the next segment.
            let (param, tail) = part.split_at(part.find(['/', '\\']).unwrap_or(part.len()));
            out.push(';');
            out.push_str(&if param.contains('=') {
                pair(param)
            } else {
                param.to_owned()
            });
            out.push_str(tail);
        }
        if let Some(query) = query {
            out.push('?');
            let pairs: Vec<String> = query.split('&').take(URL_CHARS).map(pair).collect();
            out.push_str(&pairs.join("&"));
        }
        clip(&out, URL_CHARS)
    }

    /// `name=value` as `name=…`. Without a plain name the whole pair may be the secret.
    fn pair(text: &str) -> String {
        let plain = |name: &str| {
            (1..=40).contains(&name.len())
                && !has_token(name.as_bytes())
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-.[]$".contains(&b))
        };
        match text.split_once('=') {
            Some((name, _)) if plain(name) => format!("{name}=…"),
            _ if text.is_empty() => String::new(),
            _ => "…".into(),
        }
    }

    fn data_url(rest: &str) -> String {
        let Some((meta, payload)) = rest.split_once(',') else {
            return "data:…".into();
        };
        let kind = meta.split(';').next().unwrap_or_default().trim();
        let known = kind.split_once('/').is_some_and(|(top, sub)| {
            [
                "application",
                "audio",
                "font",
                "image",
                "model",
                "multipart",
                "text",
                "video",
            ]
            .contains(&top)
                && (1..=40).contains(&sub.len())
                && sub
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))
        });
        let kind = match kind {
            "" => "text/plain",
            kind if known => kind,
            _ => "(unknown type)",
        };
        format!("data:{kind} ({})", size(payload.len() as f64))
    }

    /// URLs inside other text, redacted like `redact_url`, plus userinfo and the values in
    /// queries and fragments of relative URLs. Scripts can log a URL in any form that
    /// browsers accept: with any number of slashes, backslashes, and tabs or line breaks,
    /// which browsers drop, in the scheme, the slashes or the password.
    ///
    /// URLs end at whitespace, `"`, `<`, `>` or a backtick, but a raw user name or password
    /// can hold these, and `@`, too. Like browsers, this takes everything from the host's
    /// place to the last `@` before the next `/`, `\`, `?` or `#` as a login. If one of
    /// these characters is in it, the text may be ordinary and the host is not known, so
    /// all of it becomes `…`. The login can also be in a URL inside another one, as in
    /// `?next=URL`, or in one that is percent-encoded.
    fn omit_long(text: &str) -> Option<String> {
        (text.len() > super::MAX_REDACTED)
            .then(|| format!("({} characters, too long to redact)", text.chars().count()))
    }

    // A final ']' can close an IPv6 host before it closes the surrounding text.
    fn trim_url_punctuation(url: &str, start: usize) -> &str {
        let authority = url[start..]
            .split(['/', '\\', '?', '#'])
            .next()
            .unwrap_or_default();
        let host = authority.rsplit('@').next().unwrap_or_default();
        let bare = url.trim_end_matches(CLOSING);
        if let Some(address) = host.strip_prefix('[').and_then(|host| host.split_once(']')) {
            let closing = start + (authority.len() - host.len()) + address.0.len() + 2;
            if address.0.parse::<std::net::Ipv6Addr>().is_ok() && closing > bare.len() {
                return &url[..closing];
            }
        }
        // An unsigned JWT ends with a dot.
        if url[bare.len()..].starts_with('.') {
            let dotted = &url[..bare.len() + 1];
            let ends_in_token = |url: &str| {
                let segment = url.rsplit(['/', '\\']).next().unwrap_or_default();
                has_token(segment.as_bytes()) || any_decoded(segment, has_token)
            };
            if ends_in_token(dotted) && !ends_in_token(bare) {
                return dotted;
            }
        }
        bare
    }

    /// Where text that is too long can be cut so that its start is redacted in the same way
    /// as in the whole text. URLs, tokens and encoded words end before whitespace, `"`, `<`,
    /// `>` and a backtick; but line breaks and tabs can be inside a scheme, so they are not
    /// used. Only a login can go on after such a character, up to an `@` before the next
    /// `/`, `\`, `?` or `#`. So the whole text is searched for what comes first after the
    /// cut.
    fn safe_cut(text: &str) -> Option<usize> {
        let bytes = text.as_bytes();
        let (start, rest) = bytes.split_at_checked(super::MAX_REDACTED)?;
        let mut login = rest.iter().find(|b| b"@/\\?#".contains(b)) == Some(&b'@');
        for (at, byte) in start.iter().enumerate().skip(1).rev() {
            match byte {
                b'@' => login = true,
                b'/' | b'\\' | b'?' | b'#' => login = false,
                b' ' | b'"' | b'<' | b'>' | b'`' if !login => return Some(at),
                _ => {}
            }
        }
        None
    }

    /// `redact_text`, but of a text that is too long, the start is shown if there is a safe
    /// place to cut it.
    pub fn redact_start(text: &str) -> String {
        match safe_cut(text).filter(|_| text.len() > super::MAX_REDACTED) {
            Some(cut) => {
                let more = text[cut..].chars().count();
                let start = redact_text(&text[..cut]);
                format!("{start}… (+{more} characters, too long to redact)")
            }
            None => redact_text(text),
        }
    }

    pub fn redact_text(text: &str) -> String {
        if let Some(omitted) = omit_long(text) {
            return omitted;
        }
        static FOUND: OnceLock<Regex> = OnceLock::new();
        let found = FOUND.get_or_init(|| {
            // Schemes that need no slashes before the host. `ws` also ends ordinary words.
            const SPECIAL: &str = r"(?:h~t~t~p(?:~s)?|f~t~p|f~i~l~e|(?-u:\b)w~s(?:~s)?)~:";
            const OTHER: &str = r"[a-z][a-z0-9+.-]*:[/\\]{2}";
            const SLASHES: &str = r"[/\\](?:~[/\\])+";
            // All that can come before a login, and one that seems to end the URL.
            let start = format!(r"{SPECIAL}(?:~[/\\])*|{OTHER}|{SLASHES}");
            const LOGIN: &str = r#"[^/\\?#]*[\s"<>`][^/\\?#]*@[^\s"<>`]*"#;
            let pattern = [
                // A login that may go on after the URL seems to end (group 1), also in a URL
                // inside this one.
                r"(?i)((?:(?:",
                start.as_str(),
                r#"|(?:blob|javascript|filesystem|view-source|data):)[^\s"<>`]*?)?(?:"#,
                start.as_str(),
                ")",
                LOGIN,
                ")",
                // A URL.
                "|(?:(?:",
                SPECIAL,
                r"(?:~[/\\])+|",
                OTHER,
                ")|",
                SPECIAL,
                // Without slashes, only if there is something to hide: `http:500` stays.
                r#"[^\s"<>`]*?[@?#]"#,
                r"|(?:blob|javascript|filesystem|view-source):",
                r#"|data:[a-z0-9!$&^_.+%-]*[/;,])[^\s"<>`]*"#,
                // The start of a relative URL's query or fragment value (group 2), the value.
                // The value can hold a URL with such a login, too.
                r#"|([?&;#][a-z0-9_.\[\]$-]{1,40}=)(?:[^\s&"'<>`]*?(?:"#,
                start.as_str(),
                ")",
                LOGIN,
                r#"|[^\s&"'<>`]+)"#,
                // The slashes of a URL with userinfo (group 3), then the full URL.
                "|(",
                SLASHES,
                r#")[^\s"<>`/\\?#]+@[^\s"<>`]*"#,
            ];
            let pattern = pattern.concat().replace('~', r"[\t\n\r]*");
            Regex::new(&pattern).expect("constant regex")
        });
        let safe = found.replace_all(text, |found: &regex::Captures| {
            if let Some(name) = found.get(2) {
                let name = name.as_str();
                if has_token(name.as_bytes()) {
                    return format!("{}…", &name[..1]);
                }
                return format!("{name}…");
            }
            if let Some(slashes) = found.get(3) {
                let url = &found[0];
                let bare = trim_url_punctuation(url, slashes.end() - slashes.start());
                let rest = bare.strip_prefix(slashes.as_str()).unwrap_or_default();
                let safe = redact_url(&format!("https:{rest}"));
                let safe = safe.strip_prefix("https://").unwrap_or(&safe);
                return format!("{}{safe}{}", slashes.as_str(), &url[bare.len()..]);
            }
            let url = &found[0];
            let start = url.find(':').map_or(0, |at| at + 1);
            let authority = url[start..].trim_start_matches(['/', '\\', '\t', '\n', '\r']);
            let bare = trim_url_punctuation(url, url.len() - authority.len());
            let safe = if found.get(1).is_none() {
                redact_url(bare)
            } else if url.starts_with(['/', '\\']) {
                let rest = url.trim_start_matches(['/', '\\', '\t', '\n', '\r']);
                let slashes = url[..url.len() - rest.len()].trim_end_matches(['\t', '\n', '\r']);
                format!("{slashes}…")
            } else {
                // This port is invalid, so only the scheme is printed.
                let scheme = url.split(':').next().unwrap_or_default();
                redact_url(&format!("{scheme}://:…"))
            };
            format!("{safe}{}", &url[bare.len()..])
        });
        let mut safe = redact_jwts(&redact_encoded(&safe));
        redact_tokens(&mut safe);
        safe
    }

    /// Bytes as `512 B`, `1.2 kB` or `3.4 MB`.
    fn size(bytes: f64) -> String {
        if bytes < 1000.0 {
            format!("{bytes:.0} B")
        } else if bytes < 1_000_000.0 {
            format!("{:.1} kB", bytes / 1000.0)
        } else {
            format!("{:.1} MB", bytes / 1_000_000.0)
        }
    }

    /// A protocol enum value such as `Fetch` or `mixed-content`, never free text.
    fn word(value: &Value) -> Option<String> {
        value
            .as_str()
            .filter(|text| {
                (1..=60).contains(&text.len())
                    && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
            .map(str::to_owned)
    }

    /// The `net::ERR_…` code in an error text, whose other words may hold a URL.
    fn net_error(text: &str) -> &str {
        let Some(start) = text.find("net::ERR_") else {
            return "failed";
        };
        let code = &text[start..];
        let end = code["net::".len()..]
            .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
            .map_or(code.len(), |at| at + "net::".len());
        &code[..end]
    }

    struct Row {
        method: String,
        url: String,
        kind: String,
        /// Monotonic seconds, like every time here.
        start: f64,
        /// False while a WebSocket has not sent its handshake, so `start` only sorts it.
        timed: bool,
        end: Option<f64>,
        status: Option<u64>,
        error: Option<String>,
        bytes: Option<f64>,
        /// Served without the network: `cached` or `service worker`.
        source: Option<&'static str>,
    }

    impl Row {
        fn failed(&self) -> bool {
            self.error.is_some() || self.status.is_some_and(|status| status >= 400)
        }

        fn respond(&mut self, response: &Value) {
            self.status = response["status"].as_u64();
            self.bytes = response["encodedDataLength"].as_f64();
            if response["fromServiceWorker"] == true {
                self.source = Some("service worker");
            } else if response["fromDiskCache"] == true || response["fromPrefetchCache"] == true {
                self.source = Some("cached");
            }
        }

        fn line(&self) -> String {
            let mut state = Vec::new();
            state.extend(self.status.map(|status| status.to_string()));
            // After a 4xx or 5xx a load error only says that the body was dropped.
            if self.status.is_none_or(|status| status < 400) {
                state.extend(self.error.clone());
            }
            if state.is_empty() {
                state.push("pending".into());
            }
            let ended = self.end.is_some();
            let bytes = match (self.source, self.bytes) {
                (Some(source), _) => source.into(),
                (None, Some(bytes)) if ended && bytes >= 0.0 => size(bytes),
                _ => "-".into(),
            };
            let time = match self.end {
                Some(_) if !self.timed => "-".into(),
                Some(end) => format!("{:.0} ms", ((end - self.start) * 1000.0).max(0.0)),
                None if self.status.is_some() => "open".into(),
                None => "-".into(),
            };
            format!(
                "{} {} {} · {} · {bytes} · {time}",
                self.method,
                state.join(" "),
                self.url,
                self.kind
            )
        }
    }

    /// The requests of one call. Only redacted, clipped fields of an event are stored.
    #[derive(Default)]
    pub struct Log {
        /// By arrival; events can arrive out of start order.
        rows: BTreeMap<u64, Row>,
        /// The row a request id currently writes to (a redirect moves on to a new row).
        current: HashMap<String, u64>,
        total: u64,
        untracked: u64,
        /// The latest time seen, for events that carry none.
        latest: f64,
    }

    impl Log {
        /// Take in one `Network.*` event. Unknown ids belong to requests from before.
        pub fn event(&mut self, event: &Value) {
            let params = &event["params"];
            let id = params["requestId"].as_str().unwrap_or_default();
            let at = params["timestamp"].as_f64();
            self.latest = self.latest.max(at.unwrap_or(0.0));
            match event["method"].as_str().unwrap_or_default() {
                "Network.requestWillBeSent" => {
                    let at = at.unwrap_or(self.latest);
                    let redirect = &params["redirectResponse"];
                    if let Some(row) = self.row(id).filter(|_| redirect.is_object()) {
                        row.respond(redirect);
                        row.end = Some(at);
                    }
                    self.start(id, &params["request"], word(&params["type"]), at);
                }
                "Network.requestServedFromCache" => {
                    if let Some(row) = self.row(id) {
                        row.source = Some("cached");
                    }
                }
                "Network.responseReceived" => {
                    if let Some(row) = self.row(id) {
                        let source = row.source;
                        row.respond(&params["response"]);
                        row.source = row.source.or(source);
                    }
                }
                "Network.loadingFinished" => {
                    let latest = self.latest;
                    if let Some(row) = self.row(id) {
                        row.end = Some(at.unwrap_or(latest));
                        row.bytes = params["encodedDataLength"].as_f64();
                    }
                }
                "Network.loadingFailed" => {
                    let latest = self.latest;
                    if let Some(row) = self.row(id) {
                        row.end = Some(at.unwrap_or(latest));
                        let code = net_error(params["errorText"].as_str().unwrap_or_default());
                        let detail = word(&params["corsErrorStatus"]["corsError"])
                            .map(|reason| format!("CORS {reason}"))
                            .or_else(|| {
                                word(&params["blockedReason"])
                                    .map(|reason| format!("blocked: {reason}"))
                            });
                        row.error = Some(match detail {
                            Some(detail) => format!("{code} ({detail})"),
                            None if params["canceled"] == true && code == "net::ERR_ABORTED" => {
                                "canceled".into()
                            }
                            None => code.into(),
                        });
                    }
                }
                // The handshake is the request; frames are never looked at.
                "Network.webSocketCreated" => {
                    self.start(id, params, Some("WebSocket".into()), self.latest);
                }
                "Network.webSocketWillSendHandshakeRequest" => {
                    if let (Some(row), Some(at)) = (self.row(id), at) {
                        row.start = at;
                        row.timed = true;
                    }
                }
                "Network.webSocketHandshakeResponseReceived" => {
                    let latest = self.latest;
                    if let Some(row) = self.row(id) {
                        row.status = params["response"]["status"].as_u64();
                        row.end = Some(at.unwrap_or(latest));
                    }
                }
                "Network.webSocketFrameError" => {
                    let latest = self.latest;
                    if let Some(row) = self.row(id) {
                        let text = params["errorMessage"].as_str().unwrap_or_default();
                        let refused = text
                            .split_once("Unexpected response code: ")
                            .and_then(|(_, code)| code.get(..3)?.parse().ok());
                        row.end = row.end.or(Some(at.unwrap_or(latest)));
                        match refused {
                            Some(status) if row.status.is_none() => {
                                row.status = Some(status);
                                if status < 400 {
                                    row.error = Some("handshake refused".into());
                                }
                            }
                            _ => row.error = Some(net_error(text).into()),
                        }
                    }
                }
                "Network.webSocketClosed" => {
                    let latest = self.latest;
                    if let Some(row) = self.row(id).filter(|row| row.end.is_none()) {
                        row.end = Some(at.unwrap_or(latest));
                        row.error = Some("closed before the handshake".into());
                    }
                }
                _ => {}
            }
        }

        fn row(&mut self, id: &str) -> Option<&mut Row> {
            self.rows.get_mut(self.current.get(id)?)
        }

        /// `request` holds `url` and, except for a WebSocket, `method`.
        fn start(&mut self, id: &str, request: &Value, kind: Option<String>, start: f64) {
            let url = request["url"].as_str().unwrap_or_default();
            let kind = kind.unwrap_or_else(|| "Other".into());
            // The browser asks for a favicon on its own, as `console_line` says.
            if kind == "Other" && url.ends_with("/favicon.ico") {
                self.current.remove(id);
                return;
            }
            self.total += 1;
            let seq = self.total;
            if self.rows.len() >= MAX_TRACKED {
                let spare = self.rows.iter().rev().find(|(_, row)| {
                    // An open WebSocket can still fail.
                    row.end.is_some() && !row.failed() && row.kind != "WebSocket"
                });
                let Some(spare) = spare.map(|(&seq, _)| seq) else {
                    self.untracked += 1;
                    self.current.remove(id);
                    return;
                };
                self.rows.remove(&spare);
                self.current.retain(|_, seq| *seq != spare);
            }
            let method = match request["method"].as_str() {
                // Scripts can send any text as the method.
                Some(
                    method @ ("GET" | "HEAD" | "POST" | "PUT" | "DELETE" | "OPTIONS" | "PATCH"),
                ) => method,
                Some(_) => "(custom)",
                None => "GET",
            };
            let row = Row {
                method: method.into(),
                url: redact_url(url),
                kind,
                start,
                timed: request["method"].is_string(),
                end: None,
                status: None,
                error: None,
                bytes: None,
                source: None,
            };
            self.rows.insert(seq, row);
            self.current.insert(id.into(), seq);
        }

        /// The section: failures first, then the rest, each in start order.
        pub fn lines(&self) -> Vec<String> {
            let mut rows: Vec<(&u64, &Row)> = self.rows.iter().collect();
            rows.sort_by(|(a_seq, a), (b_seq, b)| {
                b.failed()
                    .cmp(&a.failed())
                    .then(a.start.total_cmp(&b.start))
                    .then(a_seq.cmp(b_seq))
            });
            let failed = rows.iter().filter(|(_, row)| row.failed()).count();
            let mut lines = vec![format!(
                "--- network: {} requests, {failed} failed ---",
                self.total
            )];
            lines.extend(rows.iter().take(MAX_ROWS).map(|(_, row)| row.line()));
            let more = self.total - rows.len().min(MAX_ROWS) as u64;
            if more > 0 {
                let mut line = format!("(+{more} more");
                if self.untracked > 0 {
                    line.push_str(&format!(
                        "; {} of them not tracked, so their failures are not counted",
                        self.untracked
                    ));
                }
                line.push(')');
                lines.push(line);
            }
            lines
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use serde_json::json;

        #[test]
        fn urls_lose_everything_that_can_be_a_secret() {
            for (raw, safe) in [
                ("http://h/p", "http://h/p"),
                ("http://h", "http://h"),
                (
                    "http://h:8080/p?a=S&b=&c[]=S#S",
                    "http://h:8080/p?a=…&b=…&c[]=…",
                ),
                // A bare value, an odd name and an encoded `=` may be secrets themselves.
                ("http://h/?S", "http://h/?…"),
                ("http://h/?a%3DS=1&x y=2", "http://h/?…&…"),
                ("http://h/?", "http://h/?"),
                ("http://h/?next=http://u:S@x/?t=S", "http://h/?next=…"),
                ("http://h/#S?x=1", "http://h/"),
                ("http://u:S@h/p", "http://h/p"),
                ("http://u@S:S@h/p", "http://h/p"),
                ("HTTPS://u:S@[::1]:8443/p", "https://[::1]:8443/p"),
                // Forms that browsers repair before they parse.
                ("http:///u:S@h/p", "http://h/p"),
                ("http:\\\\u:S@h\\p", "http://h\\p"),
                (" \nht\ntp://u:S\n@h/p?a=S\n&b=S", "http://h/p?a=…&b=…"),
                // A raw delimiter in a password makes the URL invalid.
                ("http://u:S/S@h/p", "http://…"),
                ("http://u:S#S@h/p", "http://…"),
                ("http://u:S?S@h/p", "http://…"),
                (
                    "http://h/a;jsessionid=S/b;v2?x=S",
                    "http://h/a;jsessionid=…/b;v2?x=…",
                ),
                ("ws://h/s?token=S", "ws://h/s?token=…"),
                ("file:///C:/a@b/x.html?t=S#S", "file:///C:/a@b/x.html?t=…"),
                ("file://u:S@h/x", "file://h/x"),
                ("file:\\\\u:S@h\\x", "file://h\\x"),
                ("file:/C:/x?t=S", "file:///C:/x?t=…"),
                ("about:blank", "about:blank"),
                ("about:blank#S", "about:…"),
                ("blob:http://h/S", "blob:…"),
                ("javascript:S", "javascript:…"),
                ("view-source:http://h/?S", "view-source:…"),
                ("S-app:S", "(other scheme):…"),
                ("S", "…"),
                ("", ""),
                ("data:image/png;base64,SSSS", "data:image/png (4 B)"),
                ("data:,S", "data:text/plain (1 B)"),
                ("data:S/x;p=S,S", "data:(unknown type) (1 B)"),
                ("data:S", "data:…"),
                // A login in another URL in the path, also percent-encoded, once or more.
                ("http://h/http://u:S@x/?t=S", "http://h/…?t=…"),
                ("http://h/a/http:u:S@x/b", "http://h/…"),
                ("http://h\\http:\\u:S@x", "http://h/…"),
                ("http://h/http://u:S/S@x", "http://h/…"),
                ("http://h/in/http%3A%2F%2Fu%3AS%40x%2Fp", "http://h/…"),
                ("http://h/HTTP%3a%2f%2fS%40x", "http://h/…"),
                ("http://h/http%3A%2F%2Fu%3AS%2FS%40x", "http://h/…"),
                ("http://h/ht%0Atp%3Au%3AS%40x", "http://h/…"),
                ("http://h/%2F%2Fu:S%40x;a=S", "http://h/…"),
                ("http://h/http%253A%252F%252Fu%253AS%2540x/", "http://h/…"),
                ("http://h/%25%32%46/u%3AS%40x", "http://h/…"),
                ("file:///C:/http%3A%2F%2Fu%3AS%40x", "file:///…"),
                // Encoded too often to be sure.
                ("http://h/%25252525252525", "http://h/…"),
                // In the place of the host.
                ("http://u%3AS%40h/p", "http://…"),
                ("http://u%253AS%2540h/p", "http://…"),
                ("http://S%40h", "http://…"),
                (
                    "http://[fe80::1%25eth0]:80/p",
                    "http://[fe80::1%25eth0]:80/p",
                ),
                // Ordinary paths.
                (
                    "http://h/react@18/a%20b%25.js",
                    "http://h/react@18/a%20b%25.js",
                ),
                ("http://h/@scope%2Fpkg", "http://h/@scope%2Fpkg"),
                ("http://h/http://x:80/@me/p", "http://h/http://x:80/@me/p"),
                (
                    "http://h/http%3A%2F%2Fx%3A80%2Fp",
                    "http://h/http%3A%2F%2Fx%3A80%2Fp",
                ),
                ("http://h/a.js:1:2", "http://h/a.js:1:2"),
            ] {
                assert_eq!(redact_url(raw), safe, "{raw}");
                // Text that was redacted already stays as it is.
                if !safe.starts_with("data:") {
                    assert_eq!(redact_text(&redact_url(raw)), safe, "{raw}");
                }
            }
            let long = redact_url(&format!(
                "http://h/{}?k={}",
                "p".repeat(190),
                "S".repeat(500)
            ));
            assert_eq!(long, format!("http://h/{}?…", "p".repeat(190)));
            let long = redact_url(&format!("http://h/{}", "é".repeat(500)));
            assert_eq!(long.chars().count(), URL_CHARS + 1);
        }

        #[test]
        fn only_certain_tokens_in_a_path_are_hidden() {
            let (short, long) = ("aB3x".repeat(4), "aB3x".repeat(10));
            for token in [
                format!("ghp_{long}"),
                format!("github_pat_{long}_{long}"),
                format!("glpat-{long}"),
                format!("npm_{}", &long[..36]),
                format!("sk_live_{short}"),
                format!("AKIA{}", short.to_uppercase()),
                format!("xoxb-1234567890-{short}"),
                format!("bot123456789:{}", &long[..35]),
                format!("123456789:{}", &long[..35]),
                "eyJhbGciOiJIUzI1NiJ9.eyJ4IjoxfQ.sig".into(),
                "e30.eA.sig".into(),
                "eyJhbGciOiJub25lIn0.e30.".into(),
                "eyJlbmMiOiJBMjU2R0NNIn0..a.b.c".into(),
                format!("sk-proj-{long}"),
            ] {
                for (raw, safe) in [
                    (format!("http://h/a/{token}/b"), "http://h/a/…/b"),
                    (format!("http://h/{token}"), "http://h/…"),
                    (format!("http://h/{token}?t=S"), "http://h/…?t=…"),
                    (format!("http://h/a%2F{token}"), "http://h/…"),
                    (format!("http://h\\{token}\\b"), "http://h\\…\\b"),
                ] {
                    assert_eq!(redact_url(&raw), safe, "{raw}");
                    assert_eq!(redact_text(&raw), safe, "{raw}");
                }
            }
            for same in [
                "http://h/3f2b8c1e-9d47-4c1b-8a55-0123456789ab",
                "http://h/e83c5163316f89bfbde7d9ab23ca2e25604af290/a.js",
                "http://h/sk-learn-tutorial-2023-with-a-very-long-name",
                "http://h/assets/index-Bx3kQ9aZ.js",
                "http://h/ghp_notes.md",
                "http://h/npm_config",
                "http://h/eyJhbGciOi.txt",
                "http://h/eyJxYWJjZGVm.txt.sig",
            ] {
                assert_eq!(redact_url(same), same);
            }
        }

        #[test]
        fn encoded_logins_inside_text_are_hidden() {
            for (raw, safe) in [
                ("GET /in/http%3A%2F%2Fu%3AS%40x%2Fp 404", "GET … 404"),
                ("to 'http%3A%2F%2Fu%3AS'S%40x'.", "to '…'."),
                ("(http%253A%252F%252Fu%253AS%2540x)\tend", "(…)\tend"),
                ("{\"to\":\"%2F%2Fu%3AS%40x\"}", "{\"to\":\"…\"}"),
                ("http://h/http%3A%2F%2Fu%3AS%40x, end", "http://h/…, end"),
                ("http%3A//u:S@x/ end", "http%3A//x/ end"),
                ("é%20http%3A%2F%2Fu%3AS%40x%2Fé é", "… é"),
            ] {
                assert_eq!(redact_text(raw), safe, "{raw}");
                assert_eq!(redact_text(safe), safe, "{raw}");
            }
            for same in [
                "loaded /a%20b/c@1.js, 100%25 done",
                "to http%3A%2F%2Fx%3A80%2Fp, mailto:a%40b.c",
                "100% of a%b and %zz, %, %4",
            ] {
                assert_eq!(redact_text(same), same);
            }
        }

        #[test]
        fn urls_inside_text_are_redacted() {
            for (raw, safe) in [
                (
                    "Access to fetch at 'http://u:S@h/p?a=S' from origin 'http://h' failed",
                    "Access to fetch at 'http://h/p?a=…' from origin 'http://h' failed",
                ),
                (
                    "Error: x\n    at f (https://h/app.js?v=S:1:2)",
                    "Error: x\n    at f (https://h/app.js?v=…)",
                ),
                ("GET /api?token=S&b=S 404", "GET /api?token=…&b=… 404"),
                ("img data:image/png;base64,SS.", "img data:image/png (2 B)."),
                ("open blob:http://h/S now", "open blob:… now"),
                ("nothing: here, a=b", "nothing: here, a=b"),
                ("(http://[::1])", "(http://[::1])"),
                ("[http://[::1]]", "[http://[::1]]"),
                ("(http://[::1]:80/a#secret).", "(http://[::1]:80/a)."),
                ("(http://[::1]/a).", "(http://[::1]/a)."),
                (r"(\\u:pw@[::1]\cb?bare#TOKEN)", r"(\\[::1]\cb?…)"),
                ("//u:pw@h/cb#TOKEN", "//h/cb"),
                ("// ordinary comment", "// ordinary comment"),
            ] {
                assert_eq!(redact_text(raw), safe);
            }
        }

        #[test]
        fn redaction_bounds_adversarial_input_without_printing_a_prefix() {
            let limit = super::super::MAX_REDACTED;
            let text = "http:abc".repeat(limit / "http:abc".len());
            assert_eq!(text.len(), limit);
            assert_eq!(redact_text(&text), text);
            let over = format!("{text}@h");
            let omitted = format!("({} characters, too long to redact)", limit + 2);
            assert_eq!(redact_text(&over), omitted);
            assert_eq!(redact_url(&over), omitted);
        }

        #[test]
        fn the_start_of_a_long_text_is_redacted_as_in_the_whole_text() {
            let limit = super::super::MAX_REDACTED;
            let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJ4IjoxfQ.sig";
            let fill = |end: &str| format!("failed {}{end}", "x ".repeat((limit - 20) / 2));
            for (middle, shown) in [
                // Each one goes on after the limit.
                (format!("{}{jwt}", "a".repeat(30)), true),
                (format!("//h/{}?t=SECRET", "p".repeat(30)), true),
                (format!("http://h/{}/{jwt}", "p".repeat(30)), true),
                (format!("http%3A%2F%2FSECRET{}", "%41%40h".repeat(9)), true),
                // Only a later `@` shows that these are logins.
                (format!("http://u:SECRET {}SECRET@h", "b ".repeat(30)), true),
                (format!("ht\ntp://SECRET {}SECRET@h", "b ".repeat(9)), true),
                // Without a `/` before it, the login could be all of the text.
                (format!("http:SECRET {}SECRET@h", "b ".repeat(30)), false),
                (format!("{}@h/", "b ".repeat(3 * limit)), false),
            ] {
                let text = fill(&format!("{middle} and {}", "more ".repeat(20)));
                assert!(text.len() > limit);
                let safe = redact_start(&text);
                assert!(!safe.contains("SECRET") && !safe.contains("eyJ"), "{safe}");
                assert_eq!(safe.starts_with("failed x x "), shown, "{middle}");
                assert!(safe.ends_with(" characters, too long to redact)"), "{safe}");
                if let Some(cut) = safe_cut(&text).filter(|_| shown) {
                    let more = text[cut..].chars().count();
                    let start = redact_text(&text[..cut]);
                    let note = format!("… (+{more} characters, too long to redact)");
                    assert_eq!(safe, start + &note);
                }
            }

            // A login and a token in the part that is shown.
            let long = "é ".repeat(limit);
            let text = format!("GET http://u:my S@h/ {jwt} {long}");
            assert!(redact_start(&text).starts_with("GET http://… … é é "));
            // No place to cut, also because line breaks can be inside a scheme.
            for text in ["é".repeat(limit), "h\n".repeat(limit)] {
                let omitted = format!("({} characters, too long to redact)", text.chars().count());
                assert_eq!(redact_start(&text), omitted);
            }
            // Text up to the limit is complete.
            for length in [0, 1, limit] {
                let text = " ".repeat(length);
                assert_eq!(redact_start(&text), text);
            }
        }

        #[test]
        fn jwts_in_plain_text_are_hidden() {
            let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJ4IjoxfQ.sig";
            for (raw, safe) in [
                (format!("token {jwt}, sent"), "token …, sent"),
                (format!("Bearer {jwt}"), "Bearer …"),
                (format!("{{\"jwt\":\"{jwt}\"}}"), "{\"jwt\":\"…\"}"),
                (format!("jwt={jwt}\nnext"), "jwt=…\nnext"),
                (format!("id-{jwt}"), "…"),
                (format!("a\\n{jwt}"), "a\\…"),
                (format!("auth.{jwt}"), "…"),
                ("eyJhbGciOiJub25lIn0.e30. done".into(), "… done"),
                ("eyJlbmMiOiJBMjU2R0NNIn0..a.b.c".into(), "…"),
            ] {
                assert_eq!(redact_text(&raw), safe, "{raw}");
                assert_eq!(redact_text(safe), safe, "{raw}");
            }
            for same in [
                "app.module.js 1.2.3 www.example.com ... a..b",
                "eyJxYWJjZGVm.txt.sig and eyJ.a.b",
                "eyJhbGciOiJIUzI1NiJ9 is a header",
            ] {
                assert_eq!(redact_text(same), same);
            }
        }

        #[test]
        fn known_tokens_are_hidden_in_parameter_names_and_encoded_words() {
            let token = format!("ghp_{}", "a".repeat(36));
            assert_eq!(redact_url(&format!("http://h/?{token}=1")), "http://h/?…");
            assert_eq!(redact_text(&format!("/p?{token}=1")), "/p?…");
            assert_eq!(
                redact_text(&format!("GET /p/%67{} finished", &token[1..])),
                "GET … finished"
            );
        }

        #[test]
        fn known_tokens_in_plain_text_keep_their_delimiters() {
            let github = format!("ghp_{}", "a".repeat(36));
            let npm = format!("npm_{}", "b".repeat(36));
            let text = format!("é: [{github},{npm}] & ({github})");
            assert_eq!(redact_text(&text), "é: […,…] & (…)");
            let name = "sk-a-long-ordinary-component-name-with-dashes";
            assert_eq!(redact_text(name), name);
        }

        /// Each form was checked against `new URL(form, base)` in Edge.
        #[test]
        fn urls_in_every_form_browsers_accept_are_redacted() {
            for (raw, safe) in [
                // Any number of slashes and backslashes, also none.
                ("http:/u:S@h/", "http://h/"),
                ("http:\\u:S@h/", "http://h/"),
                ("http:\\/\\u:S@h\\p?S", "http://h\\p?…"),
                ("HTTPS:////u:S@h/p", "https://h/p"),
                ("https:u:S@h:8080/p", "https://h:8080/p"),
                ("ws:/u:S@h/ wss:u:S@h/", "ws://h/ wss://h/"),
                ("ftp:/u:S@h/ ftp:u:S@h", "(other scheme):… (other scheme):…"),
                ("foo://u:S@h/", "(other scheme):…"),
                ("http:/h?S http:h#S", "http://h?… http://h"),
                ("(http:/u:S@h/), 'http:u:S@h'.", "(http://h/), 'http://h'."),
                ("file:\\\\u:S@h\\x", "file://h\\x"),
                // Tabs and line breaks, which browsers drop.
                ("ht\ntp:/u:S@h/", "http://h/"),
                ("http\r\n:/u:S@h/", "http://h/"),
                ("http:\n/\t/u:S@h/ x", "http://h/ x"),
                ("http://u:S\nS@h/ x", "http://… x"),
                // Characters in a password that would end a URL elsewhere.
                ("http://u:my S@h/ x", "http://… x"),
                ("http:/u:S\"S@h/", "http://…"),
                ("http://u:S<S>@h/", "http://…"),
                ("http://u:S`S@h/", "http://…"),
                ("http://a@b:S@h/", "http://h/"),
                // Without a scheme.
                ("//u:S@h/p?t=S", "//h/p?t=…"),
                ("at '//S@h'", "at '//h'"),
                ("/\\u:S@h/p \\/u:S@h", "/\\h/p \\/h"),
                ("///a@b:S@h/p", "///h/p"),
                ("/\t/u:S@h/", "/\t/h/"),
                ("/cb#access_token=S&b=S", "/cb#access_token=…&b=…"),
                // Any media type.
                ("data:x-a,SS", "data:(unknown type) (2 B)"),
                ("data:9/x,SS", "data:(unknown type) (2 B)"),
                ("data:%74ext/plain,SS", "data:(unknown type) (2 B)"),
            ] {
                assert_eq!(redact_text(raw), safe, "{raw}");
                assert_eq!(redact_text(safe), safe, "{raw}");
            }
            for same in [
                "GET http://localhost:8080 failed, retry later; see /help or admin@corp.com",
                "http: 404, https:443 and ws:1",
                r"open C:\app\a.js, c:/app/b.js and path:/usr/bin",
                "rows:/a news:b@c",
                "see http://h:3000/ or mail a@b.c",
                r#"{"url":"http://h:3000/","mail":"a@b.c"}"#,
                "mail a@b.c, see http://h:3000, http://[::1]:80 (http://h:80)",
                "at f (http://h/a.js:1:2)\nat g@http://h/b.js:3:4",
                "//h/react@18 and // a comment",
            ] {
                assert_eq!(redact_text(same), same);
            }
        }

        /// `new URL` takes the text up to the last `@` before the next `/`, `?` or `#` as the
        /// login, so ordinary text there looks the same as a password.
        #[test]
        fn text_that_could_be_a_password_is_hidden_and_no_host_is_made_up() {
            for (raw, safe) in [
                (
                    "server http://example.com:8080x listening; user root@box",
                    "server http://…",
                ),
                (
                    "GET http://localhost:${port} failed; contact admin@corp.com for help",
                    "GET http://… for help",
                ),
                ("(http://h:8080! failed; a@b.c), then", "(http://…), then"),
                // The last `@` ends the password, not the first.
                ("http://u:my S@S S@h/p?t=S x", "http://… x"),
                ("http://u:S@S S@h/ x", "http://… x"),
                ("http://u:S@S\r\nS@h/ x", "http://… x"),
                ("http://u:1@S\"S@h x", "http://… x"),
                ("http://u:.S@S S@h x", "http://… x"),
                ("http://me@b.c:my S@h/ x", "http://… x"),
                ("http:u:S@S S@h/ x", "http://… x"),
                ("WSS:\\\\u:my\tS@h\\p x", "wss://… x"),
                ("foo://u:S@S S@h/ x", "(other scheme):… x"),
                ("//u:S@S S@h/ x", "//… x"),
                // Here no later `@` can end the password, so the text stays.
                ("http://u:S@h/ failed; a@b.c", "http://h/ failed; a@b.c"),
                ("http://u:S@h?S failed; a@b.c", "http://h?… failed; a@b.c"),
                (
                    "http://u:S@h failed, try again",
                    "http://h failed, try again",
                ),
                (
                    "http://h:80x failed; a/b a@b.c",
                    "http://… failed; a/b a@b.c",
                ),
                // A password can start with anything, also after digits.
                ("http://u: S@h/ x", "http://… x"),
                ("http://u:\"S S@h/ x", "http://… x"),
                ("http://u:12 S@h/ x", "http://… x"),
                ("http://u:12,S S@h/ x", "http://… x"),
                ("http://u:12\nS@h/ x", "http://… x"),
                ("http://u:'S`S@h/ x", "http://… x"),
                ("http://u:1\u{1b}[0mS S@h/ x", "http://… x"),
                ("http://h:80 is up; mail a@b.c now", "http://… now"),
                ("http://u@h:80 failed; a@b.c", "http://…"),
                // So can a user name, and there may be no password.
                ("http://S S:S@h/ x", "http://… x"),
                ("http://S\"S<S>@h/ x", "http://… x"),
                ("http:// S@h/ x", "http://… x"),
                ("foo://S S@h/ x", "(other scheme):… x"),
                // Without slashes or without a scheme.
                ("http:S S@h/ x", "http://… x"),
                ("https:u:1 S@h/ x", "https://… x"),
                ("//u:S S@h/ x", "//… x"),
                ("\\\\S S@h/ x", "\\\\… x"),
                // In a URL inside another one.
                ("to https://h/in?to=https://u:my S@h/ x", "to https://… x"),
                ("http://h/http://u:my S@h/ x", "http://… x"),
                ("view-source:http://u:my S@h/ x", "view-source:… x"),
                ("blob:http://u:my S@h/ x", "blob:… x"),
                ("data: for a@b.c now", "data: for a@b.c now"),
                ("GET /in?a=1&to=//u:my S@h/ x", "GET /in?a=…&to=… x"),
                ("GET /in?to=a&http:u:my S@h/ x", "GET /in?to=…&http://… x"),
                // An inner URL that has ended hides nothing after it.
                (
                    "http://h/in?to=http://h/ failed; a@b.c",
                    "http://h/in?to=… failed; a@b.c",
                ),
                ("// a@b.c and //@scope/pkg", "//… and //@scope/pkg"),
            ] {
                assert_eq!(redact_text(raw), safe, "{raw}");
                assert_eq!(redact_text(safe), safe, "{raw}");
            }
        }

        #[test]
        fn a_line_break_in_a_password_does_not_cut_off_the_login() {
            let event = json!({"method": "Runtime.exceptionThrown", "params": {
                "exceptionDetails": {"exception": {"description":
                    "TypeError: cannot fetch http://u:12\nS@h/p\n    at f (http://h/a.js:1:2)"}}}});
            let line = super::super::console_line(&event, true).unwrap();
            assert_eq!(line, "exception: TypeError: cannot fetch http://…");
        }

        fn log(events: &[Value]) -> Vec<String> {
            let mut log = Log::default();
            for event in events {
                log.event(event);
            }
            log.lines()
        }

        fn event(method: &str, id: &str, at: f64, mut params: Value) -> Value {
            params["requestId"] = json!(id);
            params["timestamp"] = json!(at);
            json!({"method": format!("Network.{method}"), "params": params})
        }

        fn sent(id: &str, at: f64, url: &str, kind: &str) -> Value {
            let request = json!({"url": url, "method": "GET", "postData": "SECRET",
                "headers": {"Authorization": "SECRET", "Cookie": "SECRET"}});
            event(
                "requestWillBeSent",
                id,
                at,
                json!({"request": request, "type": kind}),
            )
        }

        #[test]
        fn rows_put_failures_first_and_then_start_order() {
            let mut redirect = sent("r", 1.030, "http://h/to?t=SECRET", "Image");
            redirect["params"]["redirectResponse"] =
                json!({"status": 302, "encodedDataLength": 160, "url": "SECRET"});
            let mut custom = sent("c", 1.075, "http://h/custom", "Fetch");
            custom["params"]["request"]["method"] = json!("SECRET");
            let cached = json!({"response": {"status": 200, "fromDiskCache": true,
                "encodedDataLength": 0}});
            let ok = json!({"response": {"status": 200, "statusText": "SECRET",
                "headers": {"Set-Cookie": "SECRET"}, "encodedDataLength": 100}});
            let missing = json!({"response": {"status": 404, "encodedDataLength": 138}});
            let lines = log(&[
                // The end of a request from before this call.
                event(
                    "loadingFailed",
                    "old",
                    0.9,
                    json!({"errorText": "net::ERR_FAILED"}),
                ),
                sent("late", 1.090, "blob:http://h/SECRET", "Script"),
                sent("doc", 1.0, "http://u:SECRET@h/?t=SECRET#SECRET", "Document"),
                event("responseReceived", "doc", 1.02, ok.clone()),
                event(
                    "loadingFinished",
                    "doc",
                    1.0254,
                    json!({"encodedDataLength": 1524}),
                ),
                sent("r", 1.010, "http://h/from", "Image"),
                redirect,
                event("responseReceived", "r", 1.04, missing.clone()),
                event(
                    "loadingFinished",
                    "r",
                    1.05,
                    json!({"encodedDataLength": 152}),
                ),
                sent("css", 1.005, "http://h/a.css", "Stylesheet"),
                event("responseReceived", "css", 1.02, missing),
                event(
                    "loadingFailed",
                    "css",
                    1.021,
                    json!({"errorText": "net::ERR_ABORTED", "canceled": true}),
                ),
                sent("cut", 1.06, "http://h/cut", "Fetch"),
                event("responseReceived", "cut", 1.07, ok.clone()),
                event(
                    "loadingFailed",
                    "cut",
                    1.08,
                    json!({"errorText": "net::ERR_CONTENT_LENGTH_MISMATCH at http://h/?SECRET"}),
                ),
                sent("cors", 1.07, "http://x/", "Fetch"),
                event(
                    "loadingFailed",
                    "cors",
                    1.08,
                    json!({"errorText": "net::ERR_FAILED",
                    "corsErrorStatus": {"corsError": "MissingAllowOriginHeader", "failedParameter": "SECRET"}}),
                ),
                custom,
                event(
                    "loadingFailed",
                    "c",
                    1.08,
                    json!({"errorText": "SECRET", "blockedReason": "csp"}),
                ),
                sent("abort", 1.08, "http://h/abort", "Fetch"),
                event(
                    "loadingFailed",
                    "abort",
                    1.09,
                    json!({"errorText": "net::ERR_ABORTED", "canceled": true}),
                ),
                sent("cache", 1.1, "http://h/c.png", "Image"),
                event("responseReceived", "cache", 1.101, cached),
                event(
                    "loadingFinished",
                    "cache",
                    1.1022,
                    json!({"encodedDataLength": 50}),
                ),
                sent("memory", 1.2, "http://h/m.png", "Image"),
                event("requestServedFromCache", "memory", 1.2, json!({})),
                event("responseReceived", "memory", 1.2, ok.clone()),
                event(
                    "loadingFinished",
                    "memory",
                    1.2,
                    json!({"encodedDataLength": 0}),
                ),
                sent("sse", 1.3, "http://h/sse", "EventSource"),
                event("responseReceived", "sse", 1.31, ok),
                sent("hang", 1.4, "http://h/hang", "Fetch"),
                sent("icon", 1.5, "http://h/favicon.ico", "Other"),
                event(
                    "loadingFailed",
                    "icon",
                    1.6,
                    json!({"errorText": "net::ERR_FAILED"}),
                ),
            ]);
            assert_eq!(
                lines,
                [
                    "--- network: 13 requests, 6 failed ---",
                    "GET 404 http://h/a.css · Stylesheet · 138 B · 16 ms",
                    "GET 404 http://h/to?t=… · Image · 152 B · 20 ms",
                    "GET 200 net::ERR_CONTENT_LENGTH_MISMATCH http://h/cut · Fetch · 100 B · 20 ms",
                    "GET net::ERR_FAILED (CORS MissingAllowOriginHeader) http://x/ · Fetch · - · 10 ms",
                    "(custom) failed (blocked: csp) http://h/custom · Fetch · - · 5 ms",
                    "GET canceled http://h/abort · Fetch · - · 10 ms",
                    "GET 200 http://h/?t=… · Document · 1.5 kB · 25 ms",
                    "GET 302 http://h/from · Image · 160 B · 20 ms",
                    "GET pending blob:… · Script · - · -",
                    "GET 200 http://h/c.png · Image · cached · 2 ms",
                    "GET 200 http://h/m.png · Image · cached · 0 ms",
                    "GET 200 http://h/sse · EventSource · - · open",
                    "GET pending http://h/hang · Fetch · - · -",
                ]
            );
        }

        #[test]
        fn web_sockets_show_their_handshake_only() {
            let open = |id: &str| {
                json!({"method": "Network.webSocketCreated",
                    "params": {"requestId": id, "url": format!("ws://h/{id}?t=SECRET")}})
            };
            let error = |text: &str| json!({ "errorMessage": text });
            let lines = log(&[
                sent("doc", 1.0, "http://h/", "Document"),
                open("ok"),
                event(
                    "webSocketWillSendHandshakeRequest",
                    "ok",
                    2.0,
                    json!({"request": {"headers": {"Cookie": "SECRET"}}}),
                ),
                event(
                    "webSocketHandshakeResponseReceived",
                    "ok",
                    2.004,
                    json!({"response": {"status": 101, "headersText": "SECRET"}}),
                ),
                event(
                    "webSocketFrameReceived",
                    "ok",
                    2.1,
                    json!({"response": {"payloadData": "SECRET"}}),
                ),
                event("webSocketClosed", "ok", 2.2, json!({})),
                open("refused"),
                event(
                    "webSocketWillSendHandshakeRequest",
                    "refused",
                    3.0,
                    json!({}),
                ),
                event(
                    "webSocketFrameError",
                    "refused",
                    3.005,
                    error("Error during WebSocket handshake: Unexpected response code: 403"),
                ),
                event("webSocketClosed", "refused", 3.006, json!({})),
                open("dead"),
                event(
                    "webSocketFrameError",
                    "dead",
                    4.0,
                    error("Error in connection establishment: net::ERR_CONNECTION_REFUSED"),
                ),
                open("gone"),
                event("webSocketClosed", "gone", 5.0, json!({})),
                open("waiting"),
            ]);
            assert_eq!(
                lines,
                [
                    "--- network: 6 requests, 3 failed ---",
                    "GET 403 ws://h/refused?t=… · WebSocket · - · 5 ms",
                    "GET net::ERR_CONNECTION_REFUSED ws://h/dead?t=… · WebSocket · - · -",
                    "GET closed before the handshake ws://h/gone?t=… · WebSocket · - · -",
                    "GET pending http://h/ · Document · - · -",
                    "GET 101 ws://h/ok?t=… · WebSocket · - · 4 ms",
                    "GET pending ws://h/waiting?t=… · WebSocket · - · -",
                ]
            );
        }

        #[test]
        fn a_flood_stays_bounded_and_keeps_failures() {
            let mut log = Log::default();
            for index in 0..10_000u32 {
                let (id, at) = (format!("r{index}"), f64::from(index));
                log.event(&sent(&id, at, &format!("http://h/{index}"), "Fetch"));
                let end = json!({"encodedDataLength": 1});
                log.event(&event("loadingFinished", &id, at, end));
            }
            log.event(&sent("bad", 1e6, "http://h/bad", "Fetch"));
            log.event(&event(
                "loadingFailed",
                "bad",
                1e6,
                json!({"errorText": "net::ERR_FAILED"}),
            ));
            assert_eq!(
                (log.rows.len(), log.current.len()),
                (MAX_TRACKED, MAX_TRACKED)
            );
            let lines = log.lines();
            assert_eq!(lines.len(), 1 + MAX_ROWS + 1);
            assert_eq!(lines[0], "--- network: 10001 requests, 1 failed ---");
            assert!(lines[1].starts_with("GET net::ERR_FAILED http://h/bad "));
            assert!(lines[2].contains(" http://h/0 "), "{}", lines[2]);
            assert_eq!(lines[MAX_ROWS + 1], "(+8001 more)");

            // Nothing can make room for more when every request is still pending.
            let mut log = Log::default();
            for index in 0..MAX_TRACKED + 5 {
                log.event(&sent(&format!("r{index}"), 1.0, "http://h/", "Fetch"));
            }
            assert_eq!(
                (log.rows.len(), log.current.len()),
                (MAX_TRACKED, MAX_TRACKED)
            );
            assert_eq!(
                log.lines().last().unwrap(),
                "(+2005 more; 5 of them not tracked, so their failures are not counted)"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::tests::{all_calls, closed, fake_tab, opening, result};
    use std::thread::JoinHandle;

    /// A short name for a call that asks or changes the page; other calls keep the method.
    fn step(call: &Value) -> String {
        let params = &call["params"];
        let script = params["expression"].as_str().unwrap_or_default();
        match call["method"].as_str().unwrap() {
            "Runtime.evaluate" if script.ends_with(",true):{state:'lost'}") => "commit",
            // Of `--click` and `--fill`.
            "Runtime.evaluate" if script.contains("if(!true)return 'found'") => "commit",
            "Runtime.evaluate" => "check",
            "Input.dispatchMouseEvent" | "Input.dispatchKeyEvent" => {
                params["type"].as_str().unwrap()
            }
            "Page.getNavigationHistory" => "catch up",
            "Page.handleJavaScriptDialog" => "answer",
            method => method,
        }
        .to_owned()
    }

    /// The short names among `calls`.
    fn steps(calls: &[Value]) -> Vec<String> {
        let all = calls.iter().map(step);
        all.filter(|step| !step.contains('.')).collect()
    }

    /// A tab whose browser answers as `special` says, if it does, for a step and its call.
    fn page_tab(
        seconds: u64,
        mut special: impl FnMut(&str, &Value) -> Option<Vec<Value>> + Send + 'static,
    ) -> (Tab, JoinHandle<Vec<Value>>) {
        let timeout = Duration::from_secs(seconds);
        fake_tab(timeout, OnDialog::Dismiss, move |call| {
            special(&step(call), call).unwrap_or_else(|| {
                let plain = match call["method"].as_str().unwrap() {
                    "Page.getFrameTree" => json!({"frameTree": {"frame": {"id": "F"}}}),
                    "Page.createIsolatedWorld" => json!({"executionContextId": 7}),
                    _ => json!({}),
                };
                vec![result(call, plain)]
            })
        })
    }

    /// The reply to a script that returns `value`.
    fn value(call: &Value, value: Value) -> Value {
        result(call, json!({"result": {"value": value}}))
    }

    /// The result of a check that finds the element with its middle at `x`.
    fn found(x: u32) -> Value {
        json!({"state": "ok", "point": [x, 5], "box": [x - 1, 4, 2, 2]})
    }

    /// The reply to a check of an element that never moves.
    fn still(call: &Value) -> Value {
        let script = call["params"]["expression"].as_str().unwrap();
        let moved = !script.ends_with(",null):{state:'lost'}");
        value(
            call,
            if moved {
                json!({"state": "ok", "there": true})
            } else {
                found(1)
            },
        )
    }

    #[test]
    fn a_click_is_checked_after_each_move() {
        // The element moves away from the mouse once.
        let there = json!({"state": "ok", "there": true});
        let mut seen = vec![found(1), found(1), found(50), found(50), there].into_iter();
        let (mut tab, calls) = page_tab(20, move |step, call| {
            (step == "check").then(|| vec![value(call, seen.next().unwrap())])
        });
        pointer::click(&mut tab, "#a").unwrap();
        let calls = all_calls(tab, calls);
        assert_eq!(
            steps(&calls),
            [
                "check",
                "check",
                "mouseMoved",
                "check",
                "check",
                "mouseMoved",
                "check",
                "mousePressed",
                "catch up",
                "mouseReleased",
            ]
        );
        let at: Vec<f64> = calls
            .iter()
            .filter_map(|call| call["params"]["x"].as_f64())
            .collect();
        assert_eq!(at, [1.0, 50.0, 50.0, 50.0]);

        // Something covers it after the move, so nothing is pressed.
        let mut seen = vec![found(1), found(1)].into_iter();
        let covered = json!({"state": "covered", "by": "div#over"});
        let (mut tab, calls) = page_tab(20, move |step, call| {
            let next = || vec![value(call, seen.next().unwrap_or(covered.clone()))];
            (step == "check").then(next)
        });
        let error = pointer::click(&mut tab, "#a").unwrap_err();
        assert_eq!(error.message, "--real-click #a: covered by div#over");
        let steps = steps(&all_calls(tab, calls));
        assert_eq!(steps[..4], ["check", "check", "mouseMoved", "check"]);
        assert!(steps[4..].iter().all(|step| step == "check"), "{steps:?}");
    }

    #[test]
    fn the_release_waits_until_the_dialog_of_the_press_is_closed() {
        let mut reads = 0;
        let (mut tab, calls) = page_tab(20, move |step, call| match step {
            "check" => Some(vec![still(call)]),
            "mousePressed" => Some(vec![opening("alert"), result(call, json!({}))]),
            "catch up" => {
                reads += 1;
                // Closed only after the reply.
                (reads == 1).then(|| vec![result(call, json!({})), closed(false)])
            }
            _ => None,
        });
        // The reply to the press came while the dialog was open.
        let error = pointer::click(&mut tab, "#a").unwrap_err();
        assert_eq!(
            error.message,
            "--real-click #a: a dialog (alert) was open, so the page may have ignored the input"
        );
        assert_eq!(
            steps(&all_calls(tab, calls)),
            [
                "check",
                "check",
                "mouseMoved",
                "check",
                "mousePressed",
                "answer",
                "catch up",
                "catch up",
                "mouseReleased",
            ]
        );
    }

    /// Neither a page nor a browser that stops answering gets a second press or release.
    #[test]
    fn a_press_without_an_answer_gets_one_release() {
        for browser_answers in [true, false] {
            let (mut tab, calls) = page_tab(3, move |step, call| match step {
                "check" => Some(vec![still(call)]),
                "mousePressed" | "mouseReleased" => Some(Vec::new()),
                "catch up" if !browser_answers => Some(Vec::new()),
                _ => None,
            });
            let started = Instant::now();
            let error = pointer::click(&mut tab, "#a").unwrap_err();
            assert!(started.elapsed() < Duration::from_secs(20));
            assert_eq!(
                error.message,
                "--real-click #a: timed out after 3s after its input was sent, which can still \
                 take effect: the page did not answer (raise --timeout)"
            );
            assert_eq!(error.reason, Some("timeout"));
            assert_eq!(
                steps(&all_calls(tab, calls))[4..],
                ["mousePressed", "catch up", "mouseReleased"]
            );
        }
    }

    #[test]
    fn actions_send_nothing_after_the_deadline() {
        let (mut tab, calls) = page_tab(0, |_, _| None);
        assert!(pointer::click(&mut tab, "#a").is_err());
        assert!(pointer::hover(&mut tab, "#a").is_err());
        assert!(select(&mut tab, "#a", "b").is_err());
        assert!(click(&mut tab, "#a").is_err());
        assert!(fill(&mut tab, "#a", "b").is_err());
        assert!(drag::run(&mut tab, "#a", "#b", (800, 600)).is_err());
        assert_eq!(
            press(&mut tab, "7").unwrap_err().message,
            "--press (one character): timed out after 0s before its input was sent \
             (raise --timeout)"
        );
        assert!(all_calls(tab, calls).is_empty());
    }

    #[test]
    fn a_click_or_fill_is_sent_once() {
        type Action = fn(&mut Tab) -> Result<()>;
        let click_it: Action = |tab| click(tab, "#refused");
        let fill_it: Action = |tab| fill(tab, "#refused", "SECRET");
        let sent = "after its script was sent, which can still take effect";
        let silent = "the page did not answer (raise --timeout)";
        for (flag, action) in [("--click", click_it), ("--fill", fill_it)] {
            // The element goes away for a moment. The first attempt changed nothing.
            let mut states = vec!["missing", "found", "missing", "found", "ok"].into_iter();
            let (mut tab, calls) = page_tab(20, move |step, call| {
                let script = step == "check" || step == "commit";
                script.then(|| vec![value(call, json!(states.next().unwrap()))])
            });
            action(&mut tab).unwrap();
            assert_eq!(
                steps(&all_calls(tab, calls)),
                ["check", "check", "commit", "check", "commit"]
            );

            for (checks, commits, problem, all) in [
                // A slow handler holds up the reply, or the page was replaced.
                (
                    vec!["found"],
                    Vec::new(),
                    format!("timed out after 2s {sent}: {silent}"),
                    vec!["check", "commit"],
                ),
                (
                    vec!["found"],
                    vec!["error"],
                    format!("failed {sent}: Runtime.evaluate: no"),
                    vec!["check", "commit"],
                ),
                // Nothing is known about the element, or it was not there.
                (
                    Vec::new(),
                    Vec::new(),
                    format!("timed out after 2s: {silent}"),
                    vec!["check"],
                ),
                (
                    vec!["missing"],
                    Vec::new(),
                    "no element matched within 2s".into(),
                    vec!["check", "check"],
                ),
                (
                    vec!["missing", "dialog"],
                    Vec::new(),
                    "timed out after 2s: a dialog (alert) blocks the page".into(),
                    vec!["check", "check", "answer"],
                ),
            ] {
                let (mut checks, mut commits) = (checks.into_iter(), commits.into_iter());
                let (mut tab, calls) = page_tab(2, move |step, call| {
                    let answer = match step {
                        "check" => checks.next(),
                        "commit" => commits.next(),
                        _ => return None,
                    };
                    Some(match answer {
                        None => Vec::new(),
                        Some("dialog") => vec![opening("alert")],
                        Some("error") => {
                            vec![json!({"id": call["id"], "error": {"message": "no"}})]
                        }
                        Some(state) => vec![value(call, json!(state))],
                    })
                });
                let error = action(&mut tab).unwrap_err();
                assert_eq!(error.message, format!("{flag} #refused: {problem}"));
                // Not from the words of the selector.
                let reason = match problem.split(' ').next() {
                    Some("timed") => "timeout",
                    Some("no") => "not_found",
                    _ => "browser",
                };
                assert_eq!((error.code, error.reason), (1, Some(reason)));
                assert_eq!(steps(&all_calls(tab, calls)), all);
            }
        }
    }

    /// The key is always released if it may be down, but never twice.
    #[test]
    fn a_key_gets_one_release() {
        let sent = "after its input was sent, which can still take effect";
        let silent = "the page did not answer (raise --timeout)";
        for (key, shown, fails, answers, all) in [
            (
                "7",
                "(one character)",
                "char",
                true,
                &["keyDown", "char", "catch up", "keyUp"][..],
            ),
            (
                "7",
                "(one character)",
                "keyDown",
                true,
                &["keyDown", "catch up", "keyUp"],
            ),
            (
                "Enter",
                "Enter",
                "keyDown",
                false,
                &["keyDown", "catch up", "keyUp"],
            ),
            (
                "Space",
                "Space",
                "keyUp",
                false,
                &["keyDown", "char", "catch up", "keyUp"],
            ),
        ] {
            let (mut tab, calls) = page_tab(2, move |step, call| {
                let refused = json!({"id": call["id"], "error": {"message": "no"}});
                (step == fails).then(|| if answers { vec![refused] } else { Vec::new() })
            });
            let problem = if answers {
                format!("failed {sent}: Input.dispatchKeyEvent: no")
            } else {
                format!("timed out after 2s {sent}: {silent}")
            };
            let error = press(&mut tab, key).unwrap_err();
            assert_eq!(error.message, format!("--press {shown}: {problem}"));
            assert_eq!(steps(&all_calls(tab, calls)), all);
        }
        let (mut tab, calls) = page_tab(20, |_, _| None);
        press(&mut tab, "Enter").unwrap();
        assert_eq!(
            steps(&all_calls(tab, calls)),
            ["keyDown", "catch up", "keyUp"]
        );
    }

    /// A tab for a drag between two elements; `special` as for `page_tab`.
    fn drag_tab(
        seconds: u64,
        mut special: impl FnMut(&str, &Value) -> Option<Vec<Value>> + Send + 'static,
    ) -> (Tab, JoinHandle<Vec<Value>>) {
        page_tab(seconds, move |step, call| {
            if step == "check" && call["params"].get("contextId").is_none() {
                let points = json!({"points": [[10, 10], [100, 10]]});
                return Some(vec![value(call, points)]);
            }
            special(step, call)
        })
    }

    #[test]
    fn a_drag_gets_one_release() {
        let count = |calls: &[Value], wanted: &str| {
            let found = calls.iter().filter(|call| step(call) == wanted);
            found.count()
        };
        // Without an answer, the first release can still arrive.
        let (mut tab, calls) = drag_tab(5, |step, _| (step == "mouseReleased").then(Vec::new));
        let error = drag::run(&mut tab, "#a", "#b", (800, 600)).unwrap_err();
        assert_eq!(
            error.message,
            "--drag #a #b: timed out after 5s during the drag (raise --timeout)"
        );
        let calls = all_calls(tab, calls);
        assert_eq!(count(&calls, "mouseReleased"), 1);
        assert_eq!(count(&calls, "Input.setInterceptDrags"), 2);

        // With a dialog open, the page would ignore the release, so it waits.
        let (mut tab, calls) = drag_tab(20, |step, call| match step {
            "catch up" => Some(vec![opening("alert"), result(call, json!({}))]),
            "answer" => Some(vec![closed(false), result(call, json!({}))]),
            _ => None,
        });
        let error = drag::run(&mut tab, "#a", "#b", (800, 600)).unwrap_err();
        assert_eq!(
            error.message,
            "--drag #a #b: the page opened a dialog (alert); \
             it was dismissed and the mouse released"
        );
        let calls = all_calls(tab, calls);
        let steps = steps(&calls);
        let end = steps.len() - 3;
        assert_eq!(steps[end..], ["catch up", "answer", "mouseReleased"]);
        assert_eq!(count(&calls, "mouseReleased"), 1);

        let (mut tab, calls) = drag_tab(20, |_, _| None);
        drag::run(&mut tab, "#a", "#b", (800, 600)).unwrap();
        assert_eq!(count(&all_calls(tab, calls), "mouseReleased"), 1);
    }

    /// The reply to input that opens a dialog comes after the dialog was closed.
    #[test]
    fn input_that_opens_a_dialog_is_complete() {
        type Action = fn(&mut Tab) -> Result<()>;
        let click: Action = |tab| pointer::click(tab, "#a");
        let hover: Action = |tab| pointer::hover(tab, "#a");
        let key: Action = |tab| press(tab, "7");
        for (action, input) in [
            (click, "mouseMoved"),
            (click, "mousePressed"),
            (click, "mouseReleased"),
            (hover, "mouseMoved"),
            (key, "keyDown"),
            (key, "char"),
            (key, "keyUp"),
        ] {
            let mut waiting = None;
            let (mut tab, calls) = page_tab(20, move |step, call| match step {
                "check" => Some(vec![still(call)]),
                "answer" => Some(vec![
                    closed(false),
                    result(call, json!({})),
                    waiting.take().unwrap(),
                ]),
                step if step == input => {
                    waiting = Some(result(call, json!({})));
                    Some(vec![opening("alert")])
                }
                _ => None,
            });
            action(&mut tab).unwrap();
            let steps = steps(&all_calls(tab, calls));
            let count = steps.iter().filter(|step| *step == input).count();
            assert_eq!(count, 1, "{steps:?}");
        }
    }

    /// The browser drops input while a dialog is open, and replies at once.
    #[test]
    fn input_that_may_be_ignored_is_an_error_and_not_repeated() {
        type Action = fn(&mut Tab) -> Result<()>;
        let click: Action = |tab| pointer::click(tab, "#a");
        let hover: Action = |tab| pointer::hover(tab, "#a");
        let key: Action = |tab| press(tab, "7");
        let (real, one) = ("--real-click #a", "--press (one character)");
        let button = ", and the mouse button can still be down";
        let held = ", and the key can still be down";
        // The action, its name, the ignored input, the end of the error, the next input.
        for (action, name, input, more, next) in [
            (click, real, "mousePressed", "", Some("mouseReleased")),
            (click, real, "mouseReleased", button, None),
            (hover, "--hover #a", "mouseMoved", "", None),
            (key, one, "keyDown", "", Some("keyUp")),
            (key, one, "char", "", Some("keyUp")),
            (key, one, "keyUp", held, None),
        ] {
            let (mut tab, calls) = page_tab(20, move |step, call| match step {
                "check" => Some(vec![still(call)]),
                "answer" => Some(vec![closed(false), result(call, json!({}))]),
                step if step == input => Some(vec![opening("alert"), result(call, json!({}))]),
                _ => None,
            });
            let error = action(&mut tab).unwrap_err();
            let problem = "a dialog (alert) was open, so the page may have ignored the input";
            assert_eq!(error.message, format!("{name}: {problem}{more}"));
            assert_eq!((error.code, error.reason), (1, Some("refused")));
            // This closes the dialog.
            tab.finish_dialogs();
            let mut steps = steps(&all_calls(tab, calls));
            steps.retain(|step| !["answer", "catch up"].contains(&step.as_str()));
            let at = steps.iter().position(|step| step == input).unwrap();
            let after: Vec<&str> = steps[at + 1..].iter().map(String::as_str).collect();
            assert_eq!(after, Vec::from_iter(next));
        }
    }

    /// Nothing is pressed yet, so the move before a click can be made again.
    #[test]
    fn a_click_repeats_a_move_that_may_be_ignored() {
        let mut moves = 0;
        let (mut tab, calls) = page_tab(20, move |step, call| match step {
            "check" => Some(vec![still(call)]),
            "answer" => Some(vec![closed(false), result(call, json!({}))]),
            "mouseMoved" => {
                moves += 1;
                (moves == 1).then(|| vec![opening("alert"), result(call, json!({}))])
            }
            _ => None,
        });
        pointer::click(&mut tab, "#a").unwrap();
        let mut steps = steps(&all_calls(tab, calls));
        steps.retain(|step| step.starts_with("mouse"));
        assert_eq!(
            steps,
            ["mouseMoved", "mouseMoved", "mousePressed", "mouseReleased"]
        );
    }

    /// The dialog closes only during the last step, after the deadline, or never.
    #[test]
    fn a_release_waits_for_the_dialog_until_the_last_step() {
        type Action = fn(&mut Tab) -> Result<()>;
        let click: Action = |tab| pointer::click(tab, "#a");
        let key: Action = |tab| press(tab, "Enter");
        for (action, name, down, up) in [
            (click, "--real-click #a", "mousePressed", "mouseReleased"),
            (key, "--press Enter", "keyDown", "keyUp"),
        ] {
            for closes in [true, false] {
                let mut reads = 0;
                let (mut tab, calls) = page_tab(3, move |step, call| match step {
                    "check" => Some(vec![still(call)]),
                    "answer" => Some(Vec::new()),
                    "catch up" => {
                        reads += 1;
                        let reply = result(call, json!({}));
                        (closes && reads == 2).then(|| vec![closed(false), reply])
                    }
                    step if step == down => Some(vec![opening("alert")]),
                    _ => None,
                });
                let error = action(&mut tab).unwrap_err();
                assert_eq!(
                    error.message,
                    format!(
                        "{name}: timed out after 3s after its input was sent, which can still \
                         take effect: a dialog (alert) blocks the page"
                    )
                );
                let lines = tab.finish_dialogs();
                let outcome = if closes { "dismissed" } else { "not answered" };
                assert_eq!(lines[1], format!("alert: {outcome}"));
                let steps = steps(&all_calls(tab, calls));
                let at = steps.iter().position(|step| step == down).unwrap();
                let expected = [down, "answer", "catch up", "catch up", up];
                assert_eq!(steps[at..at + expected.len()], expected);
                let count = steps.iter().filter(|step| *step == up).count();
                assert_eq!(count, 1, "{steps:?}");
            }
        }
    }

    #[test]
    fn a_drag_ignores_the_events_of_an_earlier_one() {
        let event =
            |data: &str| json!({"method": "Input.dragIntercepted", "params": {"data": data}});
        for native in [false, true] {
            let mut new = native.then(|| event("new"));
            let (mut tab, calls) = drag_tab(20, move |step, call| {
                let moved = step == "mouseMoved";
                let pressed = call["params"]["buttons"] == 1;
                let sent = if step == "Input.setInterceptDrags" || (moved && !pressed) {
                    Some(event("old"))
                } else if moved {
                    new.take()
                } else {
                    None
                };
                sent.map(|sent| vec![sent, result(call, json!({}))])
            });
            drag::run(&mut tab, "#a", "#b", (800, 600)).unwrap();
            let calls = all_calls(tab, calls);
            let sent: Vec<&Value> = calls
                .iter()
                .filter(|call| call["method"] == "Input.dispatchDragEvent")
                .map(|call| &call["params"]["data"])
                .collect();
            assert_eq!(sent.len(), if native { 4 } else { 0 });
            assert!(sent.iter().all(|data| **data == "new"), "{sent:?}");
        }
    }

    #[test]
    fn a_drag_says_at_the_deadline_what_is_known() {
        let silent = "timed out after 3s: the page did not answer (raise --timeout)";
        for (answers, problem, reason) in [
            (Vec::new(), silent, "timeout"),
            (
                vec![json!({"missing": 1})],
                "no element matched #b within 3s",
                "not_found",
            ),
            (
                vec![json!({"missing": 1}), json!({"covered": 0})],
                "another element covers #a",
                "refused",
            ),
        ] {
            let mut answers = answers.into_iter();
            let (mut tab, calls) = page_tab(3, move |step, call| {
                let mut answer = || answers.next().map(|seen| value(call, seen));
                (step == "check").then(|| answer().into_iter().collect())
            });
            let error = drag::run(&mut tab, "#a", "#b", (800, 600)).unwrap_err();
            assert_eq!(error.message, format!("--drag #a #b: {problem}"));
            assert_eq!((error.code, error.reason), (1, Some(reason)));
            all_calls(tab, calls);
        }
        let (mut tab, calls) = page_tab(0, |_, _| None);
        let error = drag::run(&mut tab, "#a", "#b", (800, 600)).unwrap_err();
        assert_eq!(
            error.message,
            "--drag #a #b: timed out after 0s before the drag was sent (raise --timeout)"
        );
        all_calls(tab, calls);
    }

    #[test]
    fn errors_name_the_action_also_before_its_first_check() {
        type Action = fn(&mut Tab) -> Result<()>;
        let click: Action = |tab| pointer::click(tab, "#a");
        let hover: Action = |tab| pointer::hover(tab, "#a");
        for (action, message) in [
            (click, "--real-click #a: failed before the click was sent"),
            (hover, "--hover #a: failed before its input was sent"),
        ] {
            let (mut tab, calls) = page_tab(20, |step, call| {
                let refused = json!({"id": call["id"], "error": {"message": "no"}});
                (step == "Page.bringToFront").then(|| vec![refused])
            });
            let error = action(&mut tab).unwrap_err();
            assert_eq!(error.message, format!("{message}: Page.bringToFront: no"));
            assert_eq!(error.reason, Some("browser"));
            assert!(steps(&all_calls(tab, calls)).is_empty());
        }
    }

    #[test]
    fn clicks_that_open_something_native_are_refused() {
        for (state, problem) in [
            (
                "native-list",
                "a native list, which bykit cannot use (use --select)",
            ),
            ("file-input", "a file dialog, which bykit cannot use"),
        ] {
            let (mut tab, calls) = page_tab(20, move |step, call| {
                (step == "check").then(|| vec![value(call, json!({ "state": state }))])
            });
            let error = pointer::click(&mut tab, "#a").unwrap_err();
            assert_eq!(
                error.message,
                format!("--real-click #a: a click would open {problem}")
            );
            assert_eq!(error.reason, Some("refused"));
            let steps = steps(&all_calls(tab, calls));
            assert!(steps.iter().all(|step| step == "check"), "{steps:?}");
        }
    }

    #[test]
    fn errors_count_the_actions_before_them() {
        let press = || Action::Press("7".into());
        let click = || Action::Click("#SECRET".into());
        for (actions, line) in [
            (vec![click(), press()], ""),
            (
                vec![press(), click(), press()],
                "\n1 of 3 actions completed before this error",
            ),
            // The output can fail, too.
            (vec![press()], "\n1 of 1 action completed before this error"),
        ] {
            let pressed = !line.is_empty();
            let (mut tab, calls) = page_tab(20, |step, call| match step {
                "check" => Some(vec![json!({"id": call["id"], "error": {"message": "no"}})]),
                "keyDown" => {
                    let reply = result(call, json!({}));
                    Some(vec![opening("alert"), closed(false), reply])
                }
                _ => None,
            });
            let options = Options {
                url: None,
                size: (800, 600),
                theme: None,
                text: None,
                html: None,
                eval: None,
                console: false,
                actions: &actions,
                wait_ms: 0,
                wait_for: None,
                timeout: Duration::from_secs(20),
                tab: None,
                tabs: false,
                close_tab: None,
                a11y: None,
                network: false,
                on_dialog: OnDialog::Dismiss,
            };
            let error = read(&mut tab, &options, None, "").unwrap_err();
            let dialogs = if pressed {
                "\n--- dialogs: 1 ---\nalert: dismissed"
            } else {
                ""
            };
            assert_eq!(
                error.message,
                format!("Runtime.evaluate: no{line}{dialogs}")
            );
            drop(tab);
            calls.join().unwrap();
        }
    }

    #[test]
    fn a_select_is_changed_once() {
        // The option is missing for a moment. The first attempt changed nothing.
        let mut attempts = 0;
        let (mut tab, calls) = page_tab(20, move |step, call| {
            let state = match step {
                "check" => "ok",
                "commit" => {
                    attempts += 1;
                    ["no-option", "ok"][usize::from(attempts > 1)]
                }
                _ => return None,
            };
            Some(vec![value(call, json!({ "state": state }))])
        });
        select(&mut tab, "#s", "SECRET").unwrap();
        assert_eq!(
            steps(&all_calls(tab, calls)),
            ["check", "commit", "check", "commit"]
        );

        // Nobody knows whether these attempts changed something, so there is only one.
        for (answers, problem) in [
            (true, "failed after its script was sent, which can still take effect: Runtime.evaluate: no context"),
            (false, "timed out after 3s after its script was sent, which can still take effect: the page did not answer (raise --timeout)"),
        ] {
            let (mut tab, calls) = page_tab(3, move |step, call| match step {
                "check" => Some(vec![value(call, json!({"state": "ok"}))]),
                "commit" => {
                    let refused = json!({"id": call["id"], "error": {"message": "no context"}});
                    Some(if answers { vec![refused] } else { Vec::new() })
                }
                _ => None,
            });
            let error = select(&mut tab, "#s", "SECRET").unwrap_err();
            assert_eq!(error.message, format!("--select #s: {problem}"));
            assert_eq!(steps(&all_calls(tab, calls)), ["check", "commit"]);
        }
        let (mut tab, calls) = page_tab(20, |step, call| match step {
            "check" => Some(vec![value(call, json!({"state": "ok"}))]),
            "commit" => Some(vec![value(call, Value::Null)]),
            _ => None,
        });
        let error = select(&mut tab, "#s", "SECRET").unwrap_err();
        assert_eq!(
            error.message,
            "--select #s: failed after its script was sent, which can still take effect: \
             unexpected answer from the page"
        );
        assert_eq!(steps(&all_calls(tab, calls)), ["check", "commit"]);
    }

    #[test]
    fn a_check_goes_on_in_a_new_world_when_the_page_was_replaced() {
        let mut checks = 0;
        let (mut tab, calls) = page_tab(20, move |step, call| {
            if step == "commit" {
                return Some(vec![value(call, json!({"state": "ok"}))]);
            }
            if step != "check" {
                return None;
            }
            checks += 1;
            Some(vec![match checks {
                1 | 3 => value(call, json!({"state": "missing"})),
                // The old world is gone, or its id means another one.
                2 => json!({"id": call["id"], "error": {"message": "no context"}}),
                4 => value(call, json!({"state": "lost"})),
                _ => value(call, json!({"state": "ok"})),
            }])
        });
        select(&mut tab, "#s", "b").unwrap();
        let calls = all_calls(tab, calls);
        let is_new: Vec<bool> = calls
            .iter()
            .filter_map(|call| call["params"]["expression"].as_str())
            .map(|script| script.starts_with("self===top&&(globalThis.bykitWorld="))
            .collect();
        assert_eq!(is_new, [true, false, true, false, true, false]);
        let new = |call: &&Value| call["method"] == "Page.createIsolatedWorld";
        assert_eq!(calls.iter().filter(new).count(), 3);
    }

    /// The page is replaced after its world was made and before its first script ran. Then
    /// the id of the world can mean one of page code.
    #[test]
    fn a_world_is_used_only_if_the_page_stayed_the_same() {
        let mut pages = vec!["old", "new", "new", "new"].into_iter();
        let (mut tab, calls) = page_tab(20, move |step, call| match step {
            "Page.getFrameTree" => {
                let frame = json!({"id": "F", "loaderId": pages.next().unwrap()});
                Some(vec![result(call, json!({"frameTree": {"frame": frame}}))])
            }
            "check" | "commit" => Some(vec![value(call, json!({"state": "ok"}))]),
            _ => None,
        });
        select(&mut tab, "#s", "b").unwrap();
        let calls = all_calls(tab, calls);
        assert_eq!(steps(&calls), ["check", "check", "commit"]);
        // Each world has its own mark, and the commit asks for the last one.
        let marks: Vec<&str> = calls
            .iter()
            .filter_map(|call| call["params"]["expression"].as_str())
            .map(|script| script.split('\'').nth(1).unwrap())
            .collect();
        assert_ne!(marks[0], marks[1]);
        assert_eq!(marks[1], marks[2]);
    }

    /// The error must not depend on when the last check runs: here, all checks are
    /// answered, or only the first two.
    #[test]
    fn the_deadline_reports_what_the_answered_checks_found() {
        type Action = fn(&mut Tab) -> Result<()>;
        let click: Action = |tab| pointer::click(tab, "#a");
        let hover: Action = |tab| pointer::hover(tab, "#a");
        let choose: Action = |tab| select(tab, "#a", "SECRET");
        let mut cases = Vec::new();
        for (flag, action) in [("--real-click", click), ("--hover", hover)] {
            for (state, problem) in [
                ("missing", "no element matched"),
                ("hidden", "the element did not become visible"),
                ("empty", "the element did not get a size"),
                ("outside", "the element did not come into view"),
                ("moving", "the element did not stop moving"),
            ] {
                cases.push((flag, action, state, problem));
            }
        }
        cases.push(("--select", choose, "missing", "no element matched"));
        std::thread::scope(|scope| {
            for (flag, action, state, problem) in cases {
                for answered in [u32::MAX, 2] {
                    scope.spawn(move || {
                        let mut checks = 0;
                        let (mut tab, calls) = page_tab(3, move |step, call| {
                            if step != "check" {
                                return None;
                            }
                            checks += 1;
                            if checks > answered {
                                return Some(Vec::new());
                            }
                            let seen = match state {
                                "moving" => found(checks),
                                state => json!({ "state": state }),
                            };
                            Some(vec![value(call, seen)])
                        });
                        let error = action(&mut tab).unwrap_err();
                        assert_eq!(error.message, format!("{flag} #a: {problem} within 3s"));
                        // Nothing was sent that could change the page.
                        let steps = steps(&all_calls(tab, calls));
                        assert!(steps.iter().all(|step| step == "check"), "{steps:?}");
                    });
                }
            }
        });
    }

    #[test]
    fn a_page_that_stops_answering_is_named_only_if_nothing_else_is_known() {
        type Action = fn(&mut Tab) -> Result<()>;
        let click: Action = |tab| pointer::click(tab, "#a");
        let hover: Action = |tab| pointer::hover(tab, "#a");
        let choose: Action = |tab| select(tab, "#a", "SECRET");
        let silent = "timed out after 3s: the page did not answer (raise --timeout)";
        let again = "timed out after 3s before it could be checked again (raise --timeout)";
        let cases = [
            // The action, how many checks are answered, whether the move is, the error.
            ("--real-click", click, 0, true, silent),
            ("--hover", hover, 0, true, silent),
            ("--select", choose, 0, true, silent),
            ("--real-click", click, 1, true, again),
            ("--hover", hover, 1, true, again),
            // The check after the move has no answer.
            ("--real-click", click, 2, true, again),
            (
                "--real-click",
                click,
                2,
                false,
                "timed out after 3s before the click was sent: the page did not answer (raise --timeout)",
            ),
            (
                "--hover",
                hover,
                2,
                false,
                "timed out after 3s after its input was sent, which can still take effect: the page did not answer (raise --timeout)",
            ),
        ];
        std::thread::scope(|scope| {
            for (flag, action, answered, moves, problem) in cases {
                scope.spawn(move || {
                    let mut checks = 0;
                    let (mut tab, calls) = page_tab(3, move |step, call| match step {
                        "check" => {
                            checks += 1;
                            let seen = (checks <= answered).then(|| value(call, found(1)));
                            Some(seen.into_iter().collect())
                        }
                        "mouseMoved" if !moves => Some(Vec::new()),
                        _ => None,
                    });
                    let error = action(&mut tab).unwrap_err();
                    assert_eq!(error.message, format!("{flag} #a: {problem}"));
                    assert_eq!(error.reason, Some("timeout"));
                    let steps = steps(&all_calls(tab, calls));
                    assert!(!steps.contains(&"mousePressed".to_owned()), "{steps:?}");
                });
            }
        });

        // A dialog that stays open is why the page does not answer.
        let mut checks = 0;
        let (mut tab, calls) = page_tab(3, move |step, call| {
            if step != "check" {
                return None;
            }
            checks += 1;
            Some(vec![match checks {
                1 => value(call, json!({"state": "missing"})),
                _ => opening("alert"),
            }])
        });
        let error = select(&mut tab, "#a", "SECRET").unwrap_err();
        assert_eq!(
            error.message,
            "--select #a: timed out after 3s: a dialog (alert) blocks the page"
        );
        all_calls(tab, calls);
    }

    #[test]
    fn fill_separator_respects_brackets_quotes_and_escapes() {
        assert_eq!(
            split_fill("[name=\"q\"]=a=b"),
            Some(("[name=\"q\"]", "a=b"))
        );
        assert_eq!(split_fill("#q="), Some(("#q", "")));
        assert_eq!(split_fill("[name=q]"), None);
        assert!(validate_key("Enter").is_ok());
        assert!(validate_key("invalid-key").is_err());
    }

    #[test]
    fn actions_keep_command_line_order() {
        let parse = |args: &[&str]| {
            actions_from_args(args.iter().map(|arg| arg.to_string())).map(|actions| {
                actions
                    .into_iter()
                    .map(|action| match action {
                        Action::Click(selector) => format!("click {selector}"),
                        Action::ClickRole(role, name) => format!("click-role {role} {name}"),
                        Action::RealClick(selector) => format!("real-click {selector}"),
                        Action::Hover(selector) => format!("hover {selector}"),
                        Action::Select(selector, option) => format!("select {selector} {option}"),
                        Action::Fill(selector, text) => format!("fill {selector} {text}"),
                        Action::Press(key) => format!("press {key}"),
                        Action::Drag(from, to) => format!("drag {from} {to}"),
                    })
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(
            parse(&[
                "page",
                "URL",
                "--session",
                "s",
                "--click",
                "#a",
                "--drag",
                "[x=\"1\"]",
                "#b",
                "--tab",
                "t",
                "--a11y",
                "--fill=#q=v",
                "--network",
                "--drag",
                "#c",
                "#d",
                "--a11y=main",
                "--press",
                "Enter",
                "--",
                "--click",
                "#no",
            ])
            .unwrap(),
            [
                "click #a",
                "drag [x=\"1\"] #b",
                "fill #q v",
                "drag #c #d",
                "press Enter",
            ]
        );
        assert_eq!(
            parse(&[
                "--select=[name=\"a\"]=x=y",
                "--dialog",
                "accept",
                "--hover",
                "#m",
                "--click",
                "#a",
                "--real-click=#b",
                "--select",
                "#s=",
                "--dialog=dismiss",
            ])
            .unwrap(),
            [
                "select [name=\"a\"] x=y",
                "hover #m",
                "click #a",
                "real-click #b",
                "select #s ",
            ]
        );
        // A value of another flag is never an action; `--a11y` takes no separate value.
        assert_eq!(
            parse(&["--tab", "--click", "--close-tab", "--drag"]).unwrap(),
            [""; 0]
        );
        assert_eq!(parse(&["--a11y", "--click", "#a"]).unwrap(), ["click #a"]);
        for bad in [
            &["--drag", "#a"][..],
            &["--drag"],
            &["--drag=#a", "#b"],
            &["--select", "#s"],
            &["--select", "[name=s]"],
            &["--hover"],
        ] {
            assert_eq!(parse(bad).unwrap_err().code, 2, "{bad:?}");
        }
    }

    #[test]
    fn values_render_compactly() {
        assert_eq!(
            render_value(&json!({"type": "string", "value": "hi"})),
            "hi"
        );
        assert_eq!(render_value(&json!({"type": "undefined"})), "undefined");
        assert_eq!(
            render_value(&json!({"type": "object", "value": {"a": [1, 2]}})),
            r#"{"a":[1,2]}"#
        );
        assert_eq!(
            render_value(&json!({"type": "object", "subtype": "null", "value": null})),
            "null"
        );
        assert_eq!(
            render_value(&json!({"type": "function", "description": "function f() {}"})),
            "function f() {}"
        );
    }

    #[test]
    fn console_events_become_one_line_each() {
        let events = vec![
            json!({"method": "Runtime.consoleAPICalled", "params": {"type": "error",
                "args": [{"type": "string", "value": "boom"}, {"type": "number", "value": 2}],
                "stackTrace": {"callFrames": [{"url": "http://x/app.js", "lineNumber": 11}]}}}),
            json!({"method": "Runtime.exceptionThrown", "params": {"exceptionDetails": {
                "text": "Uncaught", "url": "http://x/", "lineNumber": 0,
                "exception": {"description": "TypeError: x is undefined\n    at f (app.js:3)"}}}}),
            json!({"method": "Log.entryAdded", "params": {"entry": {"level": "error",
                "text": "Failed to load resource: 404", "url": "http://x/missing.css"}}}),
            json!({"method": "Page.frameNavigated", "params": {}}),
        ];
        let lines = |events: &[Value], redact| -> Vec<String> {
            let lines = events
                .iter()
                .filter_map(|event| console_line(event, redact));
            lines.collect()
        };
        assert_eq!(
            lines(&events, false),
            [
                "error: boom 2 (app.js:12)",
                "exception: TypeError: x is undefined (x:1)",
                "error: Failed to load resource: 404 (missing.css)",
            ]
        );
        let long = vec![
            json!({"method": "Runtime.consoleAPICalled", "params": {"type": "log",
            "args": [{"type": "string", "value": "y".repeat(1000)}]}}),
        ];
        assert_eq!(lines(&long, false)[0].chars().count(), CONSOLE_CHARS + 1);
        let secret = vec![
            json!({"method": "Runtime.consoleAPICalled", "params": {"type": "log",
            "args": [{"type": "string", "value": "got http://u:S@h/?t=S"}],
            "stackTrace": {"callFrames": [{"url": "http://h/app.js?t=S#S", "lineNumber": 4}]}}}),
            json!({"method": "Log.entryAdded", "params": {"entry": {"level": "error",
            "text": "Failed to load resource: the server responded with a status of 404 (S (S))",
            "url": "http://h/a.css?t=S"}}}),
        ];
        assert_eq!(
            lines(&secret, true),
            [
                "log: got http://h/?t=… (app.js?t=…:5)",
                "error: Failed to load resource: the server responded with a status of 404 (a.css?t=…)"
            ]
        );
    }

    #[test]
    fn console_output_is_limited_and_says_so() {
        let event = |kind: &str, text: String, time: usize| {
            json!({"method": "Runtime.consoleAPICalled", "params": {"type": kind,
                "timestamp": time, "args": [{"type": "string", "value": text}]}})
        };
        let mut console = Console::new(Some(1000.0), false);
        assert_eq!(console.lines(), ["--- console: 0 ---"]);
        let half = MAX_CONSOLE / 2;
        for index in 0..MAX_CONSOLE + 10 {
            // Messages from before this call are not counted.
            console.event(&event("log", "old".into(), 999));
            let kind = if index % 5 == 0 { "error" } else { "log" };
            console.event(&event(kind, index.to_string(), 1000 + index));
            if index + 1 == MAX_CONSOLE {
                let lines = console.lines();
                assert_eq!(lines.len(), 1 + MAX_CONSOLE);
                assert_eq!(lines[0], format!("--- console: {MAX_CONSOLE} ---"));
                assert_eq!(lines[1..3], ["error: 0", "log: 1"]);
            }
        }
        let lines = console.lines();
        assert_eq!(lines.len(), 1 + MAX_CONSOLE + 1);
        assert_eq!(lines[0], format!("--- console: {} ---", MAX_CONSOLE + 10));
        assert_eq!(lines[half], format!("log: {}", half - 1));
        assert_eq!(
            lines[half + 1],
            "(10 messages left out here, 2 of them errors)"
        );
        assert_eq!(lines[half + 2], format!("error: {}", half + 10));
        assert_eq!(lines.last().unwrap(), &format!("log: {}", MAX_CONSOLE + 9));

        // A new page starts again, with the same limit for old messages.
        console.clear();
        console.event(&event("log", "old".into(), 999));
        console.event(&event("log", "new".into(), 1000));
        assert_eq!(console.lines(), ["--- console: 1 ---", "log: new"]);

        // A long text can end anywhere, so no part of it is shown.
        let mut console = Console::new(None, true);
        let long = format!("http://u:SECRET{}@h/", "é".repeat(MAX_REDACTED));
        let length = long.chars().count();
        console.event(&event("log", long, 1));
        console.event(&event("log", "http://u:SECRET@h/".into(), 1));
        assert_eq!(
            console.lines()[1..],
            [
                format!("log: ({length} characters, too long to redact)"),
                "log: http://h/".into(),
            ]
        );
    }
}
