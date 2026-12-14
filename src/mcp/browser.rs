//! `bykit mcp --browser`: the opt-in `bykit_page` tool. It drives `page --session`
//! sessions in process (no `bykit` subprocess), under names of their own,
//! `mcp-<RANDOM>-<NAME>`: each server picks 11 random characters that no session in the
//! state directory starts with yet, so it never touches a session started on the command
//! line, by another server, or by an earlier server with the same process id. The server
//! closes every session it opened when it stops. A server that is killed leaves them to
//! the session watcher, which closes them after the idle limit.
//!
//! On purpose there is no script evaluation, no axe or evidence files, and no `file:` or
//! other non-web URL. Errors and the header line go through the `--network` redaction.
use crate::{capture::OnDialog, input, page, session, Error, Result};
use serde_json::{Map, Value};
use std::{
    collections::BTreeSet,
    hash::{BuildHasher, RandomState},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// What `output` can ask for; the first is the default.
pub const OUTPUTS: &[&str] = &["changes", "interactive", "summary", "text"];
/// Most steps one call runs.
pub const MAX_STEPS: usize = 32;
/// Most browsers one server keeps open at once.
const MAX_SESSIONS: usize = 4;
const DEFAULT_SESSION: &str = "default";
const DEFAULT_TIMEOUT: u64 = 20;
/// Per session, when the server stops.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(10);
const SIZE: (u32, u32) = (1280, 900);
/// Random characters in a server's session prefix: `mcp-` + 11 + `-` leaves 16 of the 32
/// characters of a session name for the client's name. 55 random bits.
const RANDOM_CHARS: usize = 11;
/// Lowercase letters and digits that `page --session` accepts in a name.
const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
/// Room kept for the note that says how much of a long result was left out.
const NOTE_CHARS: usize = 64;
/// Step names refused before the flow parser sees them.
const DENIED: &[&str] = &[
    "js", "axe", "evidence", "html", "upload", "file", "files", "path",
];
/// Step names whose value would be a page to open.
const NAVIGATE: &[&str] = &["goto", "navigate", "open", "url", "load", "visit"];

/// The sessions one server opened, by the name the client gave.
pub struct Sessions {
    prefix: String,
    open: BTreeSet<String>,
}

impl Default for Sessions {
    fn default() -> Self {
        Self::new()
    }
}

impl Sessions {
    /// A prefix that no session in the state directory has. Without a state directory,
    /// randomness alone keeps it apart.
    pub fn new() -> Self {
        let taken: Vec<String> = crate::process::state_directory("sessions")
            .ok()
            .and_then(|root| std::fs::read_dir(root).ok())
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .collect();
        let mut prefix = random_prefix();
        for _ in 0..8 {
            if !taken.iter().any(|name| name.starts_with(&prefix)) {
                break;
            }
            prefix = random_prefix();
        }
        Self::with_prefix(prefix)
    }

    pub(super) fn with_prefix(prefix: String) -> Self {
        Self {
            prefix,
            open: BTreeSet::new(),
        }
    }

    /// The `page --session` name; at most 4 + 11 + 1 + 16 = 32 characters.
    fn internal(&self, name: &str) -> String {
        format!("{}{name}", self.prefix)
    }

    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    #[cfg(test)]
    pub(super) fn mark_open_for_test(&mut self, name: &str) {
        self.open.insert(name.to_owned());
    }

    #[cfg(test)]
    pub(super) fn clear_open_for_test(&mut self) {
        self.open.clear();
    }

    /// Close every session this server opened. Failures are dropped: the watcher of a
    /// session still closes it after the idle limit.
    pub fn close_all(&mut self) {
        for name in std::mem::take(&mut self.open) {
            let _ = session::close(&self.internal(&name), CLOSE_TIMEOUT);
        }
    }
}

impl Drop for Sessions {
    fn drop(&mut self) {
        self.close_all();
    }
}

/// One `bykit_page` call. `args` already has the field types of the tool's schema.
pub fn run(args: &Map<String, Value>, sessions: &mut Sessions, budget: usize) -> Result<String> {
    let text = |key: &str| args.get(key).and_then(Value::as_str);
    let flag = |key: &str| args.get(key).and_then(Value::as_bool).unwrap_or(false);
    let name = text("session").unwrap_or(DEFAULT_SESSION);
    check_name(name)?;
    let internal = sessions.internal(name);
    session::check_name(&internal)?;
    let timeout = Duration::from_secs(
        args.get("timeout")
            .and_then(Value::as_u64)
            .unwrap_or(DEFAULT_TIMEOUT),
    );
    if flag("close") {
        if let Some(other) = args
            .keys()
            .find(|key| !matches!(key.as_str(), "session" | "close" | "timeout"))
        {
            return Err(input(format!(
                "close takes only session and timeout, not {other}"
            )));
        }
        if !sessions.open.contains(name) {
            return Ok(format!("session {name}: not running"));
        }
        let closed = session::close(&internal, timeout);
        if closed.is_ok() {
            sessions.open.remove(name);
        }
        return tidy(closed, &internal, name, budget);
    }
    let url = text("url");
    if let Some(url) = url {
        check_url("url", url)?;
    }
    // The flow parser wants 1 or more steps; `[]` is a call without actions.
    let steps = match args
        .get("actions")
        .filter(|value| value.as_array().is_none_or(|steps| !steps.is_empty()))
    {
        Some(value) => {
            check_steps(value)?;
            page::actions_from_flow(value).map_err(|error| Error {
                message: format!("actions: {}", page::network::redact_text(&error.message)),
                ..error
            })?
        }
        None => Vec::new(),
    };
    // A reference names an element of the page the last snapshot saw; a URL loads a new
    // page first, so the reference could only be stale, or land on another element.
    if url.is_some() && steps.iter().any(page::Action::uses_ref) {
        return Err(input(
            "*_ref steps use @refs of the current page: leave out url, or use CSS steps",
        ));
    }
    let output = text("output").unwrap_or(OUTPUTS[0]);
    if !OUTPUTS.contains(&output) {
        return Err(input(format!(
            "output: expected one of {}",
            OUTPUTS.join(", ")
        )));
    }
    let scope = match text("scope") {
        Some(scope) if scope.trim().is_empty() => {
            return Err(input("scope: expected a CSS selector"))
        }
        Some(_) if output == "summary" => {
            return Err(input(
                "scope applies to output changes, interactive and text",
            ))
        }
        scope => scope,
    };
    let wait_for = match text("wait_for") {
        Some(selector) if selector.trim().is_empty() => {
            return Err(input("wait_for: expected a CSS selector"))
        }
        selector => selector,
    };
    if !sessions.open.contains(name) {
        // Nothing of this server can be running under that name yet: say so without
        // touching the state directory.
        if url.is_none() {
            return Err(input(format!("session {name} has no page yet: give a url")));
        }
        if sessions.open.len() >= MAX_SESSIONS {
            return Err(input(format!(
                "at most {MAX_SESSIONS} browser sessions: close one first (close: true)"
            )));
        }
    }
    let options = page::Options {
        url,
        size: SIZE,
        theme: None,
        text: (output == "text").then_some(scope),
        html: None,
        extract: None,
        annotate: None,
        eval: None,
        console: flag("console"),
        actions: &steps,
        wait_ms: args.get("wait_ms").and_then(Value::as_u64).unwrap_or(0),
        wait_for,
        timeout,
        tab: None,
        tabs: false,
        close_tab: None,
        a11y: None,
        a11y_changes: None,
        interactive: matches!(output, "changes" | "interactive").then_some(scope),
        changes: output == "changes",
        axe: None,
        network: false,
        evidence: None,
        on_dialog: OnDialog::Dismiss,
        summary: output == "summary",
    };
    // Recorded first: a browser that started before a later step failed is still closed.
    sessions.open.insert(name.to_owned());
    tidy(session::run(&internal, &options), &internal, name, budget)
}

/// `mcp-` and `RANDOM_CHARS` characters from a hasher that the standard library seeds
/// from the system's random source, mixed with the process id and the time.
fn random_prefix() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut bits = RandomState::new().hash_one((std::process::id(), now));
    let mut prefix = String::from("mcp-");
    for _ in 0..RANDOM_CHARS {
        prefix.push(char::from(ALPHABET[(bits & 31) as usize]));
        bits >>= 5;
    }
    prefix.push('-');
    prefix
}

fn check_name(name: &str) -> Result<()> {
    let valid = (1..=16).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if valid {
        Ok(())
    } else {
        Err(input("session: use 1-16 of A-Z a-z 0-9 _ -"))
    }
}

/// Only web pages; the URL itself is never part of the error.
fn check_url(field: &str, url: &str) -> Result<()> {
    let web = ["http://", "https://"].iter().any(|scheme| {
        url.len() > scheme.len()
            && url
                .get(..scheme.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    });
    if web && !url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        Ok(())
    } else {
        Err(input(format!("{field}: expected an http(s) URL")))
    }
}

/// Refuse steps that would run scripts, read local files or open a non-web page, before
/// the flow parser sees them. The schema already checked one string per step.
fn check_steps(value: &Value) -> Result<()> {
    let steps = value.as_array().map(Vec::as_slice).unwrap_or_default();
    if steps.len() > MAX_STEPS {
        return Err(input(format!("actions: at most {MAX_STEPS} steps")));
    }
    for (index, step) in steps.iter().enumerate() {
        let Some((key, value)) = step
            .as_object()
            .filter(|step| step.len() == 1)
            .and_then(|step| step.iter().next())
            .filter(|(_, value)| value.is_string())
        else {
            return Err(input(format!(
                "actions[{index}]: expected one key with a string value"
            )));
        };
        let lower = key.to_ascii_lowercase();
        if DENIED.contains(&lower.as_str())
            || ["eval", "script", "javascript"]
                .iter()
                .any(|word| lower.contains(word))
        {
            return Err(input(format!(
                "actions[{index}]: {} is not available in bykit_page",
                page::flat(key, 40)
            )));
        }
        if NAVIGATE.contains(&lower.as_str()) {
            check_url(
                &format!("actions[{index}]"),
                value.as_str().unwrap_or_default(),
            )?;
        }
    }
    Ok(())
}

/// The client's session name instead of the internal one, a redacted header URL, and at
/// most `budget` characters. Errors go through the `--network` redaction.
fn tidy(result: Result<String>, internal: &str, name: &str, budget: usize) -> Result<String> {
    match result {
        Ok(text) => Ok(bound(&redact_header(&text.replace(internal, name)), budget)),
        Err(error) => Err(Error {
            message: page::network::redact_text(&error.message.replace(internal, name)),
            ..error
        }),
    }
}

fn is_web(part: &str) -> bool {
    ["http://", "https://"].iter().any(|scheme| {
        part.get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })
}

/// The first line is `title · url · size · session …`: its URL loses query values,
/// fragment and login.
fn redact_header(text: &str) -> String {
    let (head, rest) = match text.split_once('\n') {
        Some((head, rest)) => (head, Some(rest)),
        None => (text, None),
    };
    let head = head
        .split(" · ")
        .map(|part| {
            if is_web(part) {
                page::network::redact_url(part)
            } else {
                part.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" · ");
    match rest {
        Some(rest) => format!("{head}\n{rest}"),
        None => head,
    }
}

/// Whole lines up to `budget` characters, then a note. The tool never pages: a second
/// page would run the actions again.
fn bound(text: &str, budget: usize) -> String {
    if text.chars().nth(budget).is_none() {
        return text.to_owned();
    }
    let limit = budget.saturating_sub(NOTE_CHARS);
    let lines: Vec<&str> = text.lines().collect();
    let mut kept = String::new();
    let mut used = 0;
    let mut count = 0;
    for line in &lines {
        let chars = line.chars().count() + 1;
        if used + chars > limit {
            break;
        }
        kept.push_str(line);
        kept.push('\n');
        used += chars;
        count += 1;
    }
    if count == 0 {
        kept.extend(lines[0].chars().take(limit));
        kept.push_str("…\n");
        count = 1;
    }
    let more = lines.len() - count;
    kept.push_str(&format!(
        "(+{more} more lines; narrow with scope or output)"
    ));
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn call(args: Value) -> Error {
        let mut sessions = Sessions::with_prefix("mcpunit-".into());
        let args = args.as_object().unwrap().clone();
        let error = run(&args, &mut sessions, 4000).unwrap_err();
        // None of these may reach a browser or record a session.
        assert!(sessions.open.is_empty(), "{}", error.message);
        error
    }

    #[test]
    fn wrong_input_fails_before_any_browser_starts() {
        for (args, message) in [
            (
                json!({"url": "file:///etc/passwd"}),
                "url: expected an http(s) URL",
            ),
            (json!({"url": "javascript:alert(1)"}), "http(s)"),
            (json!({"url": "data:text/html,x"}), "http(s)"),
            (json!({"url": "http://"}), "http(s)"),
            (json!({"url": "http://a b"}), "http(s)"),
            (
                json!({"url": "https://h/", "session": "../x"}),
                "session: use 1-16",
            ),
            (
                json!({"url": "https://h/", "session": "x".repeat(17)}),
                "session: use 1-16",
            ),
            (
                json!({"url": "https://h/", "output": "html"}),
                "output: expected one of",
            ),
            (
                json!({"url": "https://h/", "output": "summary", "scope": "main"}),
                "scope applies",
            ),
            (
                json!({"url": "https://h/", "scope": " "}),
                "scope: expected",
            ),
            (
                json!({"url": "https://h/", "wait_for": ""}),
                "wait_for: expected",
            ),
            (
                json!({"url": "https://h/", "actions": [{"eval": "1"}]}),
                "actions[0]: eval is not available",
            ),
            (
                json!({"url": "https://h/", "actions": [{"click": "#a"}, {"runScript": "x"}]}),
                "actions[1]: runScript",
            ),
            (
                json!({"url": "https://h/", "actions": [{"axe": "a.js"}]}),
                "not available",
            ),
            (
                json!({"url": "https://h/", "actions": [{"goto": "file:///C:/x"}]}),
                "actions[0]: expected an http(s) URL",
            ),
            (
                json!({"url": "https://h/", "actions": [{"click": "#a", "fill": "#b=c"}]}),
                "one key",
            ),
            (
                json!({"url": "https://h/", "actions": [{"click": 1}]}),
                "one key",
            ),
            (
                json!({"url": "https://h/", "actions": vec![json!({"click": "#a"}); MAX_STEPS + 1]}),
                "at most 32",
            ),
            (
                json!({"close": true, "url": "https://h/"}),
                "close takes only",
            ),
            (
                json!({"actions": [{"click": "#a"}]}),
                "session default has no page yet",
            ),
            (
                json!({"url": "https://h/", "actions": [{"click_ref": "@1"}]}),
                "*_ref steps use @refs",
            ),
            (
                json!({"url": "https://h/", "actions": [{"click": "#a"}, {"fill_ref": "@2=x"}]}),
                "leave out url",
            ),
            (
                json!({"url": "https://h/", "actions": [{"select_ref": "@3=Pro"}]}),
                "leave out url",
            ),
            (
                json!({"url": "https://h/", "actions": [{"hover_ref": "@4"}]}),
                "leave out url",
            ),
        ] {
            let error = call(args.clone());
            assert!(error.message.contains(message), "{args}: {}", error.message);
            assert_eq!(error.code, 2, "{args}");
        }
    }

    #[test]
    fn rejected_urls_never_echo_secrets() {
        for url in [
            "file:///C:/Users/me/secret.txt?token=TOPSECRET",
            "ftp://user:TOPSECRET@host/",
        ] {
            let error = call(json!({ "url": url }));
            assert!(!error.message.contains("TOPSECRET"), "{}", error.message);
            let error = call(json!({"url": "https://h/", "actions": [{"navigate": url}]}));
            assert!(!error.message.contains("TOPSECRET"), "{}", error.message);
        }
    }

    #[test]
    fn closing_an_unknown_session_touches_nothing() {
        let mut sessions = Sessions::with_prefix("mcpunit-".into());
        let args = json!({"close": true, "session": "never"});
        let text = run(args.as_object().unwrap(), &mut sessions, 4000).unwrap();
        assert_eq!(text, "session never: not running");
    }

    #[test]
    fn web_urls_only() {
        for good in ["http://127.0.0.1:5173/", "HTTPS://example.com/a?b=c"] {
            assert!(check_url("url", good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "http:/x",
            "file://x",
            "about:blank",
            "chrome://version",
            "é",
        ] {
            assert!(check_url("url", bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn names_stay_inside_page_session_limits() {
        let longest = "x".repeat(16);
        assert!(check_name(&longest).is_ok());
        let mut seen = BTreeSet::new();
        for _ in 0..64 {
            let prefix = random_prefix();
            assert_eq!(prefix.len(), 4 + RANDOM_CHARS + 1, "{prefix}");
            assert!(
                prefix.starts_with("mcp-") && prefix.ends_with('-'),
                "{prefix}"
            );
            let sessions = Sessions::with_prefix(prefix.clone());
            let internal = sessions.internal(&longest);
            assert_eq!(internal.len(), 32);
            assert!(session::check_name(&internal).is_ok(), "{internal}");
            seen.insert(prefix);
        }
        // Not tied to the process id: one process gets a new prefix each time.
        assert_eq!(seen.len(), 64);
    }

    #[test]
    fn output_hides_the_internal_name_and_header_secrets() {
        let text =
            "Login · https://u:pw@h/p?token=SECRET#frag · 1280×900 · session mcp9-dev (new)\n\
                    body keeps https://h/?q=1";
        let tidy = tidy(Ok(text.into()), "mcp9-dev", "dev", 4000).unwrap();
        let head = tidy.lines().next().unwrap();
        assert!(head.starts_with("Login · https://h/p"), "{head}");
        assert!(head.ends_with("· 1280×900 · session dev (new)"), "{head}");
        for secret in ["SECRET", "pw@", "frag", "mcp9"] {
            assert!(!head.contains(secret), "{head}");
        }
        assert!(tidy.ends_with("body keeps https://h/?q=1"), "{tidy}");
        let error = tidy_error("session mcp9-dev: http://x/?token=SECRET failed");
        assert!(error.starts_with("session dev: "), "{error}");
        assert!(!error.contains("SECRET"), "{error}");
    }

    fn tidy_error(message: &str) -> String {
        tidy(Err(crate::failed(message)), "mcp9-dev", "dev", 4000)
            .unwrap_err()
            .message
    }

    #[test]
    fn long_results_keep_whole_lines_and_say_what_was_left_out() {
        let text = (0..200)
            .map(|i| format!("line {i:03} {}", "x".repeat(30)))
            .collect::<Vec<_>>()
            .join("\n");
        let bounded = bound(&text, 500);
        assert!(bounded.chars().count() <= 500, "{bounded}");
        assert!(bounded.starts_with("line 000 "), "{bounded}");
        assert!(bounded.ends_with("more lines; narrow with scope or output)"));
        let kept = bounded.lines().count() - 1;
        assert!(bounded.contains(&format!("(+{} more lines", 200 - kept)));
        assert_eq!(bound("short", 500), "short");
        let one = bound(&"é".repeat(1000), 200);
        assert!(
            one.chars().count() <= 200 && one.contains("…\n(+0 more lines"),
            "{one}"
        );
    }
}
