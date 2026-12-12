//! Read-only conditions for flows and ordered command-line actions.
use super::{because, Action, Tab, World};
use crate::{failed, input, Error, Result};
use serde_json::Value;
use std::time::{Duration, Instant};

pub(crate) enum Expectation {
    Text(String),
    Url(String),
    Selector(String),
}

impl Expectation {
    pub(super) fn parse(value: String) -> Result<Self> {
        let usage = || input("--expect expects text=TEXT, url=URL or selector=CSS");
        let (kind, value) = value.split_once('=').ok_or_else(usage)?;
        if value.trim().is_empty() {
            return Err(usage());
        }
        match kind {
            "text" => Ok(Self::Text(value.into())),
            "url" => Ok(Self::Url(value.into())),
            "selector" => Ok(Self::Selector(value.into())),
            _ => Err(usage()),
        }
    }

    pub(super) fn run(&self, tab: &mut Tab) -> Result<()> {
        let (script, condition) = match self {
            Self::Text(text) => (text_check(text)?, "text was absent"),
            Self::Url(url) => (
                format!("location.href==={}", serde_json::to_string(url)?),
                "URL differed",
            ),
            Self::Selector(css) => (selector_check(css)?, "no element matched"),
        };
        if check(tab, &script, false, "--expect")? {
            return Ok(());
        }
        Err(because(
            "assertion",
            failed(format!("--expect: {condition}")),
        ))
    }
}

fn text_check(text: &str) -> Result<String> {
    let quoted = serde_json::to_string(text)?;
    Ok(format!("(document.body?.innerText??'').includes({quoted})"))
}

fn selector_check(selector: &str) -> Result<String> {
    Ok(format!(
        "!!document.querySelector({})",
        serde_json::to_string(selector)?
    ))
}

pub(super) fn wait_text(tab: &mut Tab, text: &str) -> Result<()> {
    check(tab, &text_check(text)?, true, "--wait-text").map(|_| ())
}

pub(super) fn wait_selector(tab: &mut Tab, selector: &str) -> Result<()> {
    check(tab, &selector_check(selector)?, true, "--wait-for").map(|_| ())
}

fn check(tab: &mut Tab, script: &str, wait: bool, flag: &str) -> Result<bool> {
    let mut world = World::new();
    let mut delay = Duration::from_millis(2);
    loop {
        match world.eval(tab, script) {
            Ok(Value::Bool(true)) => return Ok(true),
            Ok(Value::Bool(false)) if !wait => return Ok(false),
            Ok(Value::Bool(false)) => {}
            Ok(value) if value["state"] == "lost" => {}
            Ok(_) => {
                return Err(because(
                    "browser",
                    failed(format!("{flag}: unexpected browser reply")),
                ))
            }
            Err(_) if Instant::now() >= tab.deadline => return Err(timeout(flag)),
            Err(e) if context_lost(&e) => {}
            Err(e) => return Err(browser_error(flag, e)),
        }
        let remaining = tab.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(timeout(flag));
        }
        std::thread::sleep(delay.min(remaining));
        delay = (delay * 2).min(Duration::from_millis(50));
    }
}

fn context_lost(e: &Error) -> bool {
    e.reason.is_none()
        && e.message.starts_with("Runtime.evaluate")
        && [
            "Cannot find context",
            "Execution context was destroyed",
            "Cannot find default execution context",
        ]
        .iter()
        .any(|message| e.message.contains(message))
}

fn browser_error(flag: &str, mut e: Error) -> Error {
    if e.message.starts_with("page script failed: ") {
        return because("selector", input(format!("{flag}: invalid CSS selector")));
    }
    e.message = format!("{flag}: browser could not check the condition");
    e
}

fn timeout(flag: &str) -> Error {
    because(
        "timeout",
        failed(format!(
            "{flag}: condition did not match before the deadline"
        )),
    )
}

/// Catch malformed CSS before any flow input is dispatched. A missing match is valid.
pub(super) fn invalid_selector(tab: &mut Tab, actions: &[Action]) -> Result<Option<usize>> {
    let selectors: Vec<_> = actions
        .iter()
        .enumerate()
        .filter_map(|(index, action)| action.selector().map(|css| (index + 1, css)))
        .collect();
    if selectors.is_empty() {
        return Ok(None);
    }
    let selectors = serde_json::to_string(&selectors)?;
    let script = format!("(()=>{{for(const [step,css] of {selectors}){{try{{document.querySelector(css)}}catch{{return step}}}}return 0}})()");
    let mut world = World::new();
    loop {
        match world.eval(tab, &script) {
            Ok(value) if value["state"] == "lost" => {}
            Ok(value) => match value.as_u64() {
                Some(0) => return Ok(None),
                Some(step) if step <= actions.len() as u64 => return Ok(Some(step as usize)),
                _ => return Err(failed("--flow: browser could not validate selectors")),
            },
            Err(e) if context_lost(&e) => {}
            Err(e) => return Err(e),
        }
        let remaining = tab.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(timeout("--flow selector validation"));
        }
        std::thread::sleep(Duration::from_millis(10).min(remaining));
    }
}
