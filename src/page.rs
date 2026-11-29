//! Read a live page: text, HTML, a script result and console output, after optional clicks.
use crate::{
    capture::{invalid_selector, Tab, Theme},
    failed, input, Result,
};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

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
}

/// Longest console line kept; stack-heavy messages are clipped.
const CONSOLE_CHARS: usize = 400;

pub enum Action {
    Click(String),
    Fill(String, String),
    Press(String),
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
        if ["--click", "--fill", "--press"].contains(&flag) {
            let value = inline
                .or_else(|| args.next())
                .ok_or_else(|| input(format!("{flag} needs a value")))?;
            actions.push(match flag {
                "--click" => Action::Click(value),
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
                "--html",
                "--eval",
                "--size",
                "--theme",
                "--wait",
                "--wait-for",
                "--timeout",
            ]
            .contains(&flag)
                || (flag == "--text" && args.peek().is_some_and(|s| !s.starts_with('-'))))
        {
            args.next();
        }
    }
    Ok(actions)
}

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
    tab.call(
        "Input.dispatchKeyEvent",
        json!({"type":"keyDown", "key":actual, "code":code, "windowsVirtualKeyCode":virtual_key, "text":event_text}),
    )?;
    if actual.chars().count() == 1 {
        tab.call(
            "Input.dispatchKeyEvent",
            json!({"type":"char", "key":actual, "code":code, "windowsVirtualKeyCode":virtual_key, "text":actual}),
        )?;
    }
    tab.call(
        "Input.dispatchKeyEvent",
        json!({"type":"keyUp", "key":actual, "code":code, "windowsVirtualKeyCode":virtual_key}),
    )?;
    tab.pause(50)
}

fn fill(tab: &mut Tab, selector: &str, value: &str) -> Result<()> {
    let quoted = serde_json::to_string(selector)?;
    let value = serde_json::to_string(value)?;
    loop {
        let result = tab.eval(format!("(()=>{{const e=document.querySelector({quoted});if(!e)return 'missing';if(e instanceof HTMLInputElement&&['checkbox','radio','file','button','submit','image','reset','hidden','range','color'].includes(e.type))return 'invalid';e.scrollIntoView({{block:'nearest'}});e.focus();if(e instanceof HTMLInputElement||e instanceof HTMLTextAreaElement){{const p=e instanceof HTMLInputElement?HTMLInputElement.prototype:HTMLTextAreaElement.prototype;Object.getOwnPropertyDescriptor(p,'value').set.call(e,{value})}}else if(e.isContentEditable){{e.textContent={value}}}else return 'invalid';e.dispatchEvent(new Event('input',{{bubbles:true}}));e.dispatchEvent(new Event('change',{{bubbles:true}}));return 'ok'}})()"))
            .map_err(|e| if Instant::now() >= tab.deadline { failed(format!("--fill {selector}: no element matched within {}s", tab.timeout.as_secs())) } else { invalid_selector(e, "--fill", &quoted) })?;
        match result.as_str() {
            Some("ok") => return Ok(()),
            Some("invalid") => return Err(failed(format!("--fill {selector}: not a text field"))),
            _ if Instant::now() >= tab.deadline => {
                return Err(failed(format!(
                    "--fill {selector}: no element matched within {}s",
                    tab.timeout.as_secs()
                )))
            }
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

pub fn run(options: &Options) -> Result<String> {
    let mut tab = Tab::open(options.timeout)?;
    read(&mut tab, options, None, "")
}

/// Everything after the tab exists: emulate, load (when a URL is given), clicks, waits and
/// the output sections. `since` (ms since the epoch) drops older console messages, which
/// `Runtime.enable` replays on a tab that was already open; `suffix` ends the header line.
pub fn read(tab: &mut Tab, options: &Options, since: Option<f64>, suffix: &str) -> Result<String> {
    tab.emulate(options.size, options.theme, false)?;
    if options.console {
        tab.call("Runtime.enable", json!({}))?;
        tab.call("Log.enable", json!({}))?;
    }
    if let Some(url) = options.url {
        tab.load(url)?;
    }
    for action in options.actions {
        match action {
            Action::Click(selector) => click(tab, selector)?,
            Action::Fill(selector, value) => fill(tab, selector, value)?,
            Action::Press(key) => press(tab, key)?,
        }
    }
    if let Some(selector) = options.wait_for {
        tab.wait_for(selector, "--wait-for")?;
    }
    tab.pause(options.wait_ms)?;
    let body_only = options.text.is_none_or(|selector| selector.is_none())
        && options.html.is_none()
        && options.eval.is_none()
        && !options.console;
    let head = tab.eval(if body_only {
        "[document.title, location.href, document.body ? document.body.innerText : null]".into()
    } else {
        "[document.title, location.href]".into()
    })?;
    let (width, height) = options.size;
    let mut sections = vec![format!(
        "{} · {} · {width}×{height}{suffix}",
        head[0]
            .as_str()
            .filter(|t| !t.is_empty())
            .unwrap_or("(no title)"),
        head[1].as_str().or(options.url).unwrap_or_default()
    )];
    // Default when nothing is asked for: the visible text of the page.
    let text = match options.text {
        None if options.html.is_none() && options.eval.is_none() && !options.console => Some(None),
        other => other,
    };
    if options.console {
        let lines = match since {
            None => console_lines(tab.events()),
            Some(since) => {
                let fresh: Vec<Value> = tab
                    .events()
                    .iter()
                    .filter(|e| event_time(e).is_none_or(|t| t >= since))
                    .cloned()
                    .collect();
                console_lines(&fresh)
            }
        };
        sections.push(format!("--- console: {} ---", lines.len()));
        sections.extend(lines);
    }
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
    Ok(sections.join("\n"))
}

/// Wait for `selector` to exist, then click it as a user would (scrolled into view).
fn click(tab: &mut Tab, selector: &str) -> Result<()> {
    let quoted = serde_json::to_string(selector)?;
    let missing = |tab: &Tab| {
        failed(format!(
            "--click {selector}: no element matched within {}s",
            tab.timeout.as_secs()
        ))
    };
    loop {
        let clicked = match tab.eval(format!(
            "(()=>{{const e=document.querySelector({quoted});if(!e)return false;\
             e.scrollIntoView({{block:'nearest'}});e.focus();e.click();return true}})()"
        )) {
            Ok(value) => value,
            // The deadline can pass inside the call; name the selector, not the browser.
            Err(_) if Instant::now() >= tab.deadline => return Err(missing(tab)),
            Err(e) => return Err(invalid_selector(e, "--click", &quoted)),
        };
        if clicked == json!(true) {
            // Let handlers and the re-render they start run before the next step.
            return tab.pause(50);
        }
        if Instant::now() >= tab.deadline {
            return Err(missing(tab));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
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

/// Console calls, uncaught exceptions and browser log entries (failed requests, CSP, …).
pub fn console_lines(events: &[Value]) -> Vec<String> {
    let mut lines = Vec::new();
    for event in events {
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
                    args.join(" "),
                    location(&frame["url"], &frame["lineNumber"])
                )
            }
            Some("Runtime.exceptionThrown") => {
                let details = &params["exceptionDetails"];
                let message = details["exception"]["description"]
                    .as_str()
                    .or(details["text"].as_str())
                    .unwrap_or("exception");
                format!(
                    "exception: {}{}",
                    message.lines().next().unwrap_or(message),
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
                    continue;
                }
                format!(
                    "{}: {}{}",
                    entry["level"].as_str().unwrap_or("log"),
                    entry["text"].as_str().unwrap_or_default(),
                    location(&entry["url"], &entry["lineNumber"])
                )
            }
            _ => continue,
        };
        lines.push(clip(&line));
    }
    lines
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

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(
            console_lines(&events),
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
        assert_eq!(console_lines(&long)[0].chars().count(), CONSOLE_CHARS + 1);
    }
}
