//! Read a live page after optional actions: text, HTML, a script result, the accessibility
//! tree, console output and network requests.
use crate::{
    capture::{invalid_selector, one_shot, OnDialog, Tab, Theme},
    failed, input,
    search::plural,
    Error, Result,
};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    path::Path,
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
    pub extract: Option<Extraction<'a>>,
    pub annotate: Option<&'a Path>,
    pub eval: Option<&'a str>,
    pub console: bool,
    pub actions: &'a [Action],
    pub summary: bool,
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
    /// Accessibility tree changes caused by actions (`Some(None)`: whole page, `Some(Some(css))`: one element).
    pub a11y_changes: Option<Option<&'a str>>,
    pub interactive: Option<Option<&'a str>>,
    pub changes: bool,
    /// Local `axe-core` script file to run on the page.
    pub axe: Option<&'a std::path::Path>,
    pub network: bool,
    pub evidence: Option<&'a std::path::Path>,
    pub on_dialog: OnDialog,
}

impl Options<'_> {
    /// Whether this call navigates, acts, or runs a page script that can observe focus.
    /// Plain reads skip `Page.bringToFront` to avoid an extra round trip and macOS activation cost.
    fn needs_focus(&self) -> bool {
        self.url.is_some() || !self.actions.is_empty() || self.eval.is_some() || self.axe.is_some()
    }
}

pub struct Extraction<'a> {
    pub selector: &'a str,
    pub budget: Option<usize>,
}

#[derive(Debug, Default)]
pub struct Output {
    pub text: String,
    pub extract: Option<Value>,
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
    ClickRef(String),
    HoverRef(String),
    FillRef(String, String),
    SelectRef(String, String),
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
    WaitFor(String),
    WaitText(String),
    Expect(probe::Expectation),
    History(History),
    Flow(Box<Action>),
}

pub enum History {
    Back,
    Forward,
}

impl History {
    pub(crate) fn flag(&self) -> &'static str {
        match self {
            Self::Back => "--back",
            Self::Forward => "--forward",
        }
    }
}

impl Action {
    pub fn uses_ref(&self) -> bool {
        matches!(
            self.operation(),
            Self::ClickRef(_) | Self::FillRef(..) | Self::HoverRef(_) | Self::SelectRef(..)
        )
    }

    pub fn changes_history(&self) -> bool {
        matches!(self.operation(), Self::History(_))
    }

    fn operation(&self) -> &Self {
        match self {
            Self::Flow(action) => action,
            other => other,
        }
    }

    fn is_check(&self) -> bool {
        matches!(
            self.operation(),
            Self::WaitFor(_) | Self::WaitText(_) | Self::Expect(_)
        )
    }

    fn selector(&self) -> Option<&str> {
        match self.operation() {
            Self::Click(css)
            | Self::RealClick(css)
            | Self::Hover(css)
            | Self::Fill(css, _)
            | Self::Select(css, _)
            | Self::WaitFor(css)
            | Self::Expect(probe::Expectation::Selector(css)) => Some(css),
            _ => None,
        }
    }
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
        if inline.is_none() && matches!(flag, "--back" | "--forward") {
            let direction = if flag == "--back" {
                History::Back
            } else {
                History::Forward
            };
            actions.push(Action::History(direction));
        } else if flag == "--drag" {
            // Like clap, two separate values; `--drag=FROM TO` is refused.
            let pair = match inline {
                None => args.next().zip(args.next()),
                Some(_) => None,
            };
            let (from, to) = pair.ok_or_else(|| input("--drag needs two values: FROM TO"))?;
            actions.push(Action::Drag(from, to));
        } else if [
            "--click",
            "--click-ref",
            "--hover-ref",
            "--fill-ref",
            "--select-ref",
            "--click-role",
            "--real-click",
            "--hover",
            "--fill",
            "--select",
            "--press",
            "--wait-text",
            "--expect",
        ]
        .contains(&flag)
        {
            let value = inline
                .or_else(|| args.next())
                .ok_or_else(|| input(format!("{flag} needs a value")))?;
            actions.push(parse_action(flag, value)?);
        } else if inline.is_none()
            && ([
                "--session",
                "--tab",
                "--close-tab",
                "--html",
                "--extract",
                "--annotate",
                "--eval",
                "--size",
                "--theme",
                "--wait",
                "--wait-for",
                "--timeout",
                "--dialog",
                "--evidence",
                "--flow",
            ]
            .contains(&flag)
                || (flag == "--text" && args.peek().is_some_and(|s| !s.starts_with('-'))))
        {
            args.next();
        }
    }
    Ok(actions)
}

fn parse_action(flag: &str, value: String) -> Result<Action> {
    let action = match flag {
        "--click" => Action::Click(value),
        "--click-ref" | "--hover-ref" => {
            refs::parse(&value)?;
            if flag == "--click-ref" {
                Action::ClickRef(value)
            } else {
                Action::HoverRef(value)
            }
        }
        "--fill-ref" | "--select-ref" => {
            let (reference, text) = value
                .split_once('=')
                .ok_or_else(|| input(format!("{flag} expects REF=VALUE")))?;
            refs::parse(reference)?;
            if flag == "--fill-ref" {
                Action::FillRef(reference.into(), text.into())
            } else {
                Action::SelectRef(reference.into(), text.into())
            }
        }
        "--click-role" => {
            let (role, name) = a11y::parse_target(&value)?;
            Action::ClickRole(role, name)
        }
        "--real-click" => Action::RealClick(value),
        "--hover" => Action::Hover(value),
        "--select" | "--fill" => {
            let format = if flag == "--fill" {
                "CSS=TEXT"
            } else {
                "CSS=VALUE"
            };
            let (selector, text) = split_fill(&value)
                .filter(|(selector, _)| !selector.trim().is_empty())
                .ok_or_else(|| input(format!("{flag} expects {format}")))?;
            if flag == "--select" {
                Action::Select(selector.into(), text.into())
            } else {
                Action::Fill(selector.into(), text.into())
            }
        }
        "--press" => {
            validate_key(&value)?;
            Action::Press(value)
        }
        "--wait-for" => Action::WaitFor(value),
        "--wait-text" if !value.trim().is_empty() => Action::WaitText(value),
        "--wait-text" => return Err(input("--wait-text expects nonempty text")),
        "--expect" => Action::Expect(probe::Expectation::parse(value)?),
        _ => unreachable!("unknown page action"),
    };
    Ok(action)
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

/// The CDP modifier bits and the key of `Control+Shift+k`. `+` alone is a character.
pub(super) fn split_key(shortcut: &str) -> (u32, &str) {
    let (mut modifiers, mut key) = (0, shortcut);
    while let Some((name, rest)) = key.split_once('+') {
        let bit = match name {
            "Alt" => 1,
            "Control" => 2,
            "Meta" => 4,
            "Shift" => 8,
            _ => break,
        };
        (modifiers, key) = (modifiers | bit, rest);
    }
    (modifiers, key)
}

fn validate_key(shortcut: &str) -> Result<()> {
    let (_, key) = split_key(shortcut);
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
        Err(input("--press expects a character or Enter, Tab, Escape, Backspace, Delete, Space, ArrowUp, ArrowDown, ArrowLeft, ArrowRight, Home, End, PageUp, PageDown, optionally after Control+, Shift+, Alt+ or Meta+"))
    }
}

fn press(tab: &mut Tab, shortcut: &str) -> Result<()> {
    let (modifiers, key) = split_key(shortcut);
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
    // With Control, Alt or Meta it is a shortcut, which types nothing.
    let character = actual.chars().count() == 1 && modifiers & 7 == 0;
    // A character can be a part of a password or PIN, so errors do not show it.
    let shown = if character && key != "Space" {
        "(one character)"
    } else {
        shortcut
    };
    // One from an earlier action may still be open.
    let _ = tab.settle_dialogs();
    let down = tab.call(
        "Input.dispatchKeyEvent",
        json!({"type":"keyDown", "key":actual, "code":code, "windowsVirtualKeyCode":virtual_key, "text":event_text, "modifiers":modifiers}),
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
            json!({"type":"char", "key":actual, "code":code, "windowsVirtualKeyCode":virtual_key, "text":actual, "modifiers":modifiers}),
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
            json!({"type":"keyUp", "key":actual, "code":code, "windowsVirtualKeyCode":virtual_key, "modifiers":modifiers}),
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

/// `(e, value, byRef)`. A focus handler can replace a referenced field or
/// change its type, so check it again before passing the value to the setter.
const FILL: &str = r#"
const check=()=>{
 if(byRef){
  if(!e.isConnected||e.ownerDocument!==document)return 'missing';
  if(e.matches(':disabled')||e.closest('[aria-disabled="true" i]'))return 'disabled';
  if(e.readOnly||e.matches('[aria-readonly="true" i]'))return 'readonly'}
 if(e instanceof HTMLInputElement&&['checkbox','radio','file','button','submit','image','reset','hidden','range','color'].includes(e.type))return 'invalid';
 if(byRef&&!(e instanceof HTMLInputElement||e instanceof HTMLTextAreaElement||e.isContentEditable))return 'invalid'};
let problem=check();
if(problem)return problem;
e.scrollIntoView({block:'nearest'});
e.focus();
if(byRef&&(problem=check()))return problem;
if(e instanceof HTMLInputElement||e instanceof HTMLTextAreaElement){
 const p=e instanceof HTMLInputElement?HTMLInputElement.prototype:HTMLTextAreaElement.prototype;
 Object.getOwnPropertyDescriptor(p,'value').set.call(e,value)}
else if(e.isContentEditable)e.textContent=value;
else return 'invalid';
e.dispatchEvent(new Event('input',{bubbles:true}));
e.dispatchEvent(new Event('change',{bubbles:true}));
return 'ok'"#;

fn fill(tab: &mut Tab, selector: &str, value: &str) -> Result<()> {
    let quoted = serde_json::to_string(selector)?;
    let value = serde_json::to_string(value)?;
    let script = |commit: bool| {
        format!("(()=>{{const e=document.querySelector({quoted});if(!e)return 'missing';if(!{commit})return 'found';const byRef=false,value={value};{FILL}}})()")
    };
    match change(tab, "--fill", selector, "the change", script)?.as_str() {
        "invalid" => Err(failed(format!("--fill {selector}: not a text field"))),
        _ => Ok(()),
    }
}

pub fn run(options: &Options) -> Result<Output> {
    one_shot(options.timeout, options.on_dialog, |tab| {
        read(tab, options, None, "", None)
    })
}

/// Everything after the tab exists: emulate, load (when a URL is given), clicks, waits and
/// the output sections. `since` (ms since the epoch) drops older console messages, which
/// `Runtime.enable` replays on a tab that was already open; `suffix` ends the header line.
pub fn read(
    tab: &mut Tab,
    options: &Options,
    since: Option<f64>,
    suffix: &str,
    refs: Option<(&mut refs::Snapshot, &Path)>,
) -> Result<Output> {
    let redactor = matches!(options.actions.first(), Some(Action::Flow(_)))
        .then(|| flow::Redactor::new(options.actions));
    let mut progress = Progress::default();
    let result = match read_sections(
        tab,
        options,
        since,
        suffix,
        redactor.as_ref(),
        &mut progress,
        refs,
    ) {
        Ok((mut sections, extract)) => {
            // Last, so that dialogs opened by `--eval` are listed too.
            sections.splice(1..1, tab.finish_dialogs());
            if options.summary {
                sections[0] = flat(&sections[0], 320);
            }
            if redactor.is_some() || options.summary {
                let noun = if redactor.is_some() {
                    "flow steps"
                } else {
                    "actions"
                };
                sections.insert(1, format!("{noun} completed: {}", progress.done));
            }
            let text = sections.join("\n");
            Ok(Output {
                text: if redactor.is_some() {
                    flow::limit_output(&text)
                } else {
                    text
                },
                extract,
            })
        }
        Err(mut e) => {
            e = e.in_phase("page_read");
            // Not repeating them can matter, for example for a form that was sent. The
            // first line stays the error, also for the statistics.
            let capture = if redactor.is_some() {
                e = flow::failure(e, options.actions, progress.step, progress.done);
                progress.step.is_some()
            } else {
                let failed_check = progress.step.filter(|&i| options.actions[i].is_check());
                if let Some(i) = failed_check {
                    e.message = format!("action {}: {}", i + 1, e.message);
                }
                if progress.done > 0 {
                    let done = progress.done;
                    let total = options.actions.len();
                    let noun = if total == 1 { "action" } else { "actions" };
                    let line = format!("\n{done} of {total} {noun} completed before this error");
                    e.message.push_str(&line);
                }
                failed_check.is_some()
            };
            let mut e = tab.finish_failed(e);
            if let Some(path) = options.evidence.filter(|_| capture && e.code != 2) {
                e.message.push('\n');
                e.message
                    .push_str(flow::evidence(tab, path, options.actions));
            }
            Err(e)
        }
    };
    if redactor.is_some() || !options.network {
        return result;
    }
    // Script errors and the browser's own messages can quote URLs.
    result.map_err(|e| Error {
        message: network::redact_text(&e.message),
        ..e
    })
}

#[derive(Default)]
struct Progress {
    done: usize,
    step: Option<usize>,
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

/// The header line, then the lines of each section.
fn read_sections(
    tab: &mut Tab,
    options: &Options,
    since: Option<f64>,
    suffix: &str,
    redactor: Option<&flow::Redactor>,
    progress: &mut Progress,
    mut refs: Option<(&mut refs::Snapshot, &Path)>,
) -> Result<(Vec<String>, Option<Value>)> {
    let is_flow = redactor.is_some();
    tab.emulate(options.size, options.theme, false)
        .map_err(|e| e.in_phase("tab_setup"))?;
    if options.needs_focus() {
        // In a background tab, a script's focus() changes activeElement without firing handlers.
        tab.call("Page.bringToFront", json!({}))
            .map_err(|e| e.in_phase("tab_setup"))?;
    }
    if options.console {
        let mut console = Console::new(since, options.network || is_flow);
        console.flow_values = redactor.cloned().unwrap_or_default();
        tab.watch_console(console)
            .map_err(|e| e.in_phase("tab_setup"))?;
    }
    if options.network {
        tab.watch_network().map_err(|e| e.in_phase("tab_setup"))?;
    }
    if let Some(url) = options.url {
        // An explicit selector governs a read without actions. Waiting on unrelated
        // resources first would consume that selector's timeout before checking it.
        let starts_with_wait = matches!(
            options.actions.first().map(Action::operation),
            Some(Action::WaitFor(_) | Action::WaitText(_))
        );
        if !options.network
            && (starts_with_wait || (options.wait_for.is_some() && options.actions.is_empty()))
        {
            tab.load_dom(url)?;
        } else {
            tab.load(url)?;
        }
    }
    if is_flow {
        if let Some(step) = probe::invalid_selector(tab, options.actions)? {
            progress.step = Some(step - 1);
            return Err(because("selector", input("--flow: invalid CSS selector")));
        }
    }
    let a11y_before = match options.a11y_changes {
        Some(selector) => Some(a11y::section(tab, selector, redactor)?),
        None => None,
    };
    for (index, action) in options.actions.iter().enumerate() {
        progress.step = Some(index);
        let later = options.actions.get(index + 1);
        let explicit_check = later.map_or(options.wait_for.is_some(), Action::is_check);
        let action = action.operation();
        let ready = if action.is_check() || action.changes_history() {
            None
        } else {
            let ref_frame = refs.as_ref().and_then(|(snapshot, _)| snapshot.frame());
            settle::before(tab, action, explicit_check, ref_frame)
                .map_err(|e| e.in_phase("action"))?
        };
        let snapshot = |reference: &str| {
            refs.as_ref()
                .map(|(snapshot, _)| &**snapshot)
                .ok_or_else(|| refs::missing(reference))
        };
        match action {
            Action::Click(selector) => click(tab, selector),
            Action::ClickRef(r) => snapshot(r).and_then(|s| s.click(tab, r)),
            Action::HoverRef(r) => snapshot(r).and_then(|s| s.hover(tab, r)),
            Action::FillRef(r, text) => snapshot(r).and_then(|s| s.fill(tab, r, text)),
            Action::SelectRef(r, value) => snapshot(r).and_then(|s| s.select(tab, r, value)),
            Action::ClickRole(role, name) => click_role::run(tab, role, name),
            Action::RealClick(selector) => pointer::click(tab, selector),
            Action::Hover(selector) => pointer::hover(tab, selector),
            Action::Select(selector, option) => select(tab, selector, option),
            Action::Fill(selector, value) => fill(tab, selector, value),
            Action::Press(key) => press(tab, key),
            Action::Drag(from, to) => drag::run(tab, from, to, options.size),
            Action::WaitFor(selector) => {
                probe::wait_selector(tab, selector).map_err(|e| e.in_phase("selector"))
            }
            Action::WaitText(text) => probe::wait_text(tab, text).map_err(|e| e.in_phase("wait")),
            Action::Expect(expectation) => expectation.run(tab),
            Action::History(direction) => {
                let (snapshot, path) = refs
                    .as_mut()
                    .ok_or_else(|| input("--back and --forward require --session"))?;
                let entry = tab.history_entry(direction)?;
                snapshot.invalidate()?;
                snapshot.save(path)?;
                tab.navigate_history(direction, entry)
            }
            Action::Flow(_) => unreachable!(),
        }
        .map_err(|e| e.in_phase("action"))?;
        progress.done += 1;
        if let Some(ready) = ready {
            let keep_navigation = later.is_none() && options.wait_for.is_some();
            ready
                .after(tab, keep_navigation)
                .map_err(|e| e.in_phase("action"))?;
        }
        progress.step = None;
    }
    let text_only = !options.summary
        && options.html.is_none()
        && options.extract.is_none()
        && options.annotate.is_none()
        && options.eval.is_none()
        && !options.console
        && options.a11y.is_none()
        && options.a11y_changes.is_none()
        && options.interactive.is_none()
        && options.axe.is_none()
        && !options.network;
    let body_only = text_only && options.text.is_none_or(|selector| selector.is_none());
    let head_script = if body_only {
        "[document.title, location.href, document.body ? document.body.innerText : null]"
    } else {
        "[document.title, location.href]"
    };
    let mut waited_head = None;
    if let Some(selector) = options.wait_for {
        if options.wait_ms == 0 && !options.summary {
            waited_head = Some(
                tab.wait_for_value(selector, "--wait-for", head_script)
                    .map_err(|e| e.in_phase("selector"))?,
            );
        } else {
            tab.wait_for(selector, "--wait-for")
                .map_err(|e| e.in_phase("selector"))?;
        }
    }
    tab.pause(options.wait_ms).map_err(|e| e.in_phase("wait"))?;
    let redact = |text: &str| flow::redact_field(redactor, text);
    let summary = options.summary.then(|| summary::collect(tab)).transpose()?;
    let inline_values = (options.summary && !is_flow && !options.actions.is_empty())
        .then(|| flow::Redactor::new(options.actions));
    let summary_values = redactor.or(inline_values.as_ref());
    let head = if summary.is_some() {
        Value::Null
    } else if let Some(head) = waited_head {
        head
    } else {
        tab.eval(head_script.into())?
    };
    let (width, height) = options.size;
    let (mut title, mut url) = (
        head[0].as_str().unwrap_or_default().to_owned(),
        head[1]
            .as_str()
            .or(options.url)
            .unwrap_or_default()
            .to_owned(),
    );
    if let Some(summary) = &summary {
        (title, url) = summary.header(summary_values);
    } else if options.network || is_flow {
        (title, url) = (network::redact_text(&title), network::redact_url(&url));
        (title, url) = (redact(&title), redact(&url));
    }
    let mut sections = vec![format!(
        "{} · {url} · {width}×{height}{suffix}",
        if title.is_empty() {
            "(no title)"
        } else {
            &title
        }
    )];
    if let Some(summary) = &summary {
        sections.extend(summary.lines(&title, summary_values));
    }
    // Default when nothing is asked for: the visible text of the page.
    let text = match options.text {
        None if text_only => Some(None),
        other => other,
    };
    let console_at = sections.len();
    let evidence = options.evidence.filter(|_| !is_flow);
    if evidence.is_none() {
        if let Some(console) = tab.console() {
            sections.extend(console.lines());
        }
    }
    // Insert requests after the console, once script/capture events have been received.
    let network_at = sections.len();
    if let Some(expression) = options.eval {
        let result = tab.eval_raw(expression.to_owned())?;
        sections.push("--- eval ---".into());
        sections.push(redact(&render_value(&result)));
    }
    if let Some(selector) = options.html {
        let html = element_property(tab, Some(selector), "outerHTML", "--html")?;
        sections.push(format!("--- html {} ---", redact(selector)));
        sections.push(redact(&html));
    }
    let extract = options
        .extract
        .as_ref()
        .map(|request| extract::read(tab, request, redactor))
        .transpose()?;
    let mut refs = refs.map(|(snapshot, _)| snapshot);
    if options.annotate.is_none() {
        if let Some(selector) = options.interactive {
            let snapshot = refs
                .as_deref_mut()
                .ok_or_else(|| input("--interactive requires --session"))?;
            sections.extend(a11y::interactive(
                tab,
                selector,
                snapshot,
                options.changes,
                redactor,
            )?);
        } else if let Some(selector) = options.a11y {
            sections.extend(a11y::section_with_refs(
                tab,
                selector,
                refs.as_deref_mut(),
                redactor,
            )?);
        }
    }
    if let (Some(selector), Some(before)) = (options.a11y_changes, a11y_before) {
        let after = a11y::section(tab, selector, redactor)?;
        let label = selector.map(redact);
        sections.extend(a11y::changes(label.as_deref(), &before, &after));
    }
    if let Some(path) = options.axe {
        sections.extend(run_axe(tab, path, redactor)?);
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
        let subject = selector.map_or_else(|| "body".into(), redact);
        sections.push(format!("--- text {subject} ---"));
        sections.push(redact(&body));
    }
    if let Some(path) = options.annotate {
        let snapshot = refs.ok_or_else(|| input("--annotate requires --session"))?;
        sections.extend(annotate::run(
            tab,
            path,
            options.interactive.flatten(),
            snapshot,
        )?);
    }
    if let Some(path) = evidence {
        crate::capture::save_evidence_png(tab, path)?;
    }
    if let Some(log) = tab.network() {
        let lines = if evidence.is_some() {
            log.failure_lines()
        } else if let Some(redactor) = redactor {
            log.flow_lines(redactor)
        } else {
            log.lines()
        };
        sections.splice(network_at..network_at, lines);
    }
    if let Some(path) = evidence {
        if let Some(console) = tab.console() {
            sections.splice(console_at..console_at, console.lines());
        }
        sections.insert(1, format!("screenshot: {}", crate::files::display(path)));
    }
    Ok((sections, extract))
}

/// Run the user's local `axe-core` script on the page and format its violations.
fn run_axe(
    tab: &mut Tab,
    path: &std::path::Path,
    redactor: Option<&flow::Redactor>,
) -> Result<Vec<String>> {
    let script = std::fs::read_to_string(path)
        .map_err(|e| input(format!("--axe {}: {e}", path.display())))?;
    let source = serde_json::to_string(&script)?;
    let expression = format!(
        "(async()=>{{if(typeof window.axe==='undefined'||typeof window.axe.run!=='function'){{(0,eval)({source})}};\
if(typeof window.axe==='undefined'||typeof window.axe.run!=='function')throw new Error('axe-core did not define window.axe.run');\
const res=await window.axe.run();\
return (res.violations||[]).map(v=>({{\
id:String(v.id||''),\
impact:String(v.impact||'unknown'),\
help:String(v.help||''),\
nodes:(v.nodes||[]).length,\
targets:(v.nodes||[]).slice(0,3).map(n=>Array.isArray(n.target)?n.target.join(' '):String(n.target||''))\
}}))}})()"
    );
    let value = tab.eval(expression)?;
    let violations = value.as_array().map(Vec::as_slice).unwrap_or(&[]);
    let noun = if violations.len() == 1 {
        "violation"
    } else {
        "violations"
    };
    let mut lines = vec![format!("--- axe: {} {noun} ---", violations.len())];
    if violations.is_empty() {
        lines.push("(no violations)".into());
        return Ok(lines);
    }
    let redact = |text: &str| flow::redact_field(redactor, text);
    for v in violations {
        let id = redact(v["id"].as_str().unwrap_or("unknown"));
        let impact = redact(v["impact"].as_str().unwrap_or("unknown"));
        let help = flat(&redact(v["help"].as_str().unwrap_or("")), 160);
        let nodes = v["nodes"].as_u64().unwrap_or(0);
        let targets: Vec<&str> = v["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|s| !s.is_empty())
            .collect();
        let node_word = if nodes == 1 { "node" } else { "nodes" };
        let mut row = format!("[{impact}] {id} ({nodes} {node_word}): {help}");
        if !targets.is_empty() {
            row.push_str(" — ");
            row.push_str(&flat(&redact(&targets.join(", ")), 120));
        }
        lines.push(row);
    }
    Ok(lines)
}

/// Wait for `selector` to exist, then click it as a user would (scrolled into view).
fn click(tab: &mut Tab, selector: &str) -> Result<()> {
    let quoted = serde_json::to_string(selector)?;
    let script = |commit: bool| {
        format!(
            "(()=>{{const e=document.querySelector({quoted});if(!e)return 'missing';\
             if(!{commit})return 'found';\
             e.scrollIntoView({{block:'nearest'}});e.focus?.();{};return 'ok'}})()",
            click_role::CLICK_JS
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
    flow_values: flow::Redactor,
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
            flow_values: flow::Redactor::default(),
            first: Vec::new(),
            last: VecDeque::new(),
            dropped: 0,
            dropped_errors: 0,
        }
    }

    /// Drop all messages so far.
    pub(crate) fn clear(&mut self) {
        let flow_values = std::mem::take(&mut self.flow_values);
        *self = Self {
            flow_values,
            ..Self::new(self.since, self.redact)
        };
    }

    /// Take in an event.
    pub(crate) fn event(&mut self, event: &Value) {
        let times = self.since.zip(event_time(event));
        if times.is_some_and(|(since, time)| time < since) {
            return;
        }
        let Some(line) = console_line_with_values(event, self.redact, &self.flow_values) else {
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
                "({} left out here, {} of them {})",
                plural(self.dropped, "message"),
                self.dropped_errors,
                if self.dropped_errors == 1 {
                    "an error"
                } else {
                    "errors"
                }
            ));
        }
        lines.extend(self.last.iter().cloned());
        lines
    }
}

/// The line for a console call, an uncaught exception or a browser log entry (a failed
/// request, CSP, …). `redact` treats the URLs in it like those of `--network`.
fn console_line_with_values(
    event: &Value,
    redact: bool,
    flow_values: &flow::Redactor,
) -> Option<String> {
    let location = |url: &Value, line: &Value| match url.as_str().filter(|_| redact) {
        Some(url) => location(&json!(flow_values.redact(network::redact_url(url))), line),
        None => location(url, line),
    };
    let message = |text: String| {
        let text = flow_values.redact(text);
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

#[cfg(test)]
fn console_line(event: &Value, redact: bool) -> Option<String> {
    console_line_with_values(event, redact, &flow::Redactor::default())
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
    /// A reference stays bound to one object even across repeated checks.
    element: Option<refs::Element>,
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
            element: None,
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
        self.eval_with_document(tab, script, None)
    }

    fn eval_with_document(
        &mut self,
        tab: &mut Tab,
        script: &str,
        document: Option<&refs::Document>,
    ) -> Result<Value> {
        if let Some(element) = &self.element {
            return element.eval(tab, &format!("return {script}"), None);
        }
        // Taken out, so that after an error the next call makes a new world.
        let (context, check, page) = match self.context.take() {
            Some(context) => {
                let check = format!("globalThis.bykitWorld==={}", self.key);
                (context, check, None)
            }
            None => {
                let (id, loader) = if let Some(document) = document {
                    (json!(document.frame), json!(document.loader))
                } else {
                    let mut frame = main_frame(tab)?;
                    (frame["id"].take(), frame["loaderId"].take())
                };
                let options = json!({"frameId": id, "worldName": "bykit"});
                let world = tab.call("Page.createIsolatedWorld", options)?;
                self.count += 1;
                self.key = format!("'{:x}-{}'", self.started, self.count);
                let check = format!("self===top&&(globalThis.bykitWorld={},true)", self.key);
                let context = world["executionContextId"].clone();
                (context, check, Some(loader))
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

/// `(e, wanted, commit)`: find one option and, with `commit`, choose it. No page
/// code can run between the checks and the choice, so a state other than `ok` means that
/// nothing was changed. The element gets no focus: a focus handler could change the
/// options, or replace the element.
const SELECT: &str = r#"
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
        format!("((e,wanted,commit)=>{{{SELECT}}})(Document.prototype.querySelector.call(document,{quoted}),{wanted},{commit})")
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

mod a11y;
mod annotate;
mod click_role;
mod drag;
mod extract;
mod flow;
pub(crate) mod network;
mod pointer;
mod probe;
pub(crate) mod refs;
pub(crate) mod settle;
mod summary;
#[cfg(test)]
mod tests;

pub(crate) use flow::{actions_from_file, actions_from_flow};
