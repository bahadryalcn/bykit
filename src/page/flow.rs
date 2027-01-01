//! Ordered page actions from a JSON file or an already parsed MCP argument.
use super::{network, parse_action, Action, Tab, World};
use crate::{input, Error, Result};
use aho_corasick::{AhoCorasick, MatchKind};
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::{
    fmt::{self, Write as _},
    fs::File,
    io::Read,
    path::Path,
    time::Duration,
};

const MAX_BYTES: u64 = 1 << 20;
const MAX_STEPS: usize = 256;
const MAX_OUTPUT: usize = 32 * 1024;

// A serde_json::Value would silently collapse repeated keys. Check each file
// step while its keys are still available, then share validation with MCP.
struct FileStep(Value);

impl<'de> Deserialize<'de> for FileStep {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct Step;

        impl<'de> Visitor<'de> for Step {
            type Value = FileStep;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an object with one action")
            }

            fn visit_map<A: MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<FileStep, A::Error> {
                let mut fields = serde_json::Map::new();
                let mut multiple = false;
                while let Some((name, value)) = map.next_entry::<String, Value>()? {
                    multiple |= !fields.is_empty();
                    if !multiple {
                        fields.insert(name, value);
                    }
                }
                Ok(FileStep(if multiple {
                    Value::Null
                } else {
                    Value::Object(fields)
                }))
            }
        }

        deserializer.deserialize_map(Step)
    }
}

pub(crate) fn actions_from_file(path: &Path) -> Result<Vec<Action>> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|e| input(format!("--flow: could not read the file ({})", e.kind())))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(input("--flow: file exceeds 1 MiB"));
    }
    let steps: Vec<FileStep> = serde_json::from_slice(&bytes).map_err(|e| {
        input(format!(
            "--flow: invalid JSON array of steps at line {}, column {}",
            e.line(),
            e.column()
        ))
    })?;
    actions_from_flow(&Value::Array(
        steps.into_iter().map(|step| step.0).collect(),
    ))
}

pub(crate) fn actions_from_flow(value: &Value) -> Result<Vec<Action>> {
    let steps = value
        .as_array()
        .filter(|steps| (1..=MAX_STEPS).contains(&steps.len()))
        .ok_or_else(|| input("--flow: expected an array of 1 to 256 steps"))?;
    steps
        .iter()
        .enumerate()
        .map(|(index, step)| {
            let invalid = |message| input(format!("--flow step {}: {message}", index + 1));
            let (name, value) = step
                .as_object()
                .filter(|map| map.len() == 1)
                .and_then(|map| map.iter().next())
                .ok_or_else(|| invalid("expected exactly one action field"))?;
            let flag = match name.as_str() {
                "click" => "--click",
                "click_ref" => "--click-ref",
                "hover_ref" => "--hover-ref",
                "fill_ref" => "--fill-ref",
                "select_ref" => "--select-ref",
                "click_role" => "--click-role",
                "real_click" => "--real-click",
                "hover" => "--hover",
                "fill" => "--fill",
                "select" => "--select",
                "press" => "--press",
                "wait_for" => "--wait-for",
                "wait_text" => "--wait-text",
                "expect" => "--expect",
                _ => return Err(invalid("unknown action")),
            };
            let value = value
                .as_str()
                .filter(|value| !value.trim().is_empty())
                .ok_or_else(|| invalid("expected a nonempty string value"))?;
            let action = parse_action(flag, value.to_owned()).map_err(|_| {
                input(format!(
                    "--flow step {} ({flag}): invalid action value",
                    index + 1
                ))
            })?;
            Ok(Action::Flow(Box::new(action)))
        })
        .collect()
}

pub(super) fn step_name(action: &Action) -> &'static str {
    match action.operation() {
        Action::Click(_) => "click",
        Action::ClickRef(_) => "click_ref",
        Action::HoverRef(_) => "hover_ref",
        Action::FillRef(..) => "fill_ref",
        Action::SelectRef(..) => "select_ref",
        Action::ClickRole(..) => "click_role",
        Action::RealClick(_) => "real_click",
        Action::Hover(_) => "hover",
        Action::Fill(..) => "fill",
        Action::Select(..) => "select",
        Action::Press(_) => "press",
        Action::Drag(..) => "drag",
        Action::WaitFor(_) => "wait_for",
        Action::WaitText(_) => "wait_text",
        Action::Expect(_) => "expect",
        Action::History(direction) => direction.flag(),
        Action::Flow(_) => unreachable!(),
    }
}

pub(super) fn failure(
    mut error: Error,
    actions: &[Action],
    step: Option<usize>,
    done: usize,
) -> Error {
    if error.reason.is_none() && error.message.starts_with("timed out after ") {
        error.reason = Some("timeout");
    }
    let cause = match error.reason {
        Some("assertion") => match error.message.as_str() {
            "--expect: text was absent" => "assertion failed: text was absent",
            "--expect: URL differed" => "assertion failed: URL differed",
            _ => "assertion failed: no element matched",
        },
        Some("selector") => "invalid CSS selector",
        Some("timeout") => "timed out",
        Some("not_found") if step.is_some_and(|i| actions[i].uses_ref()) => {
            "reference is stale or unknown; take a new snapshot in this tab"
        }
        Some("not_found") => "no matching element or option was found",
        _ if error.code == 2 => "invalid input",
        _ => "browser operation failed",
    };
    error.message = match step {
        Some(i) => format!("flow step {} ({}): {cause}", i + 1, step_name(&actions[i])),
        None => format!("flow: {cause}"),
    };
    if done != 0 {
        let total = actions.len();
        let _ = write!(error.message, "\n{done} of {total} flow steps completed");
    }
    if step.is_some_and(|i| !actions[i].is_check()) && error.code != 2 {
        error
            .message
            .push_str("\nThe failed action may have changed the page. No step was replayed.");
    }
    error
}

fn supplied_value(action: &Action) -> Option<&str> {
    match action.operation() {
        Action::Fill(_, value)
        | Action::FillRef(_, value)
        | Action::Select(_, value)
        | Action::SelectRef(_, value) => Some(value),
        _ => None,
    }
}

#[derive(Clone, Default)]
pub(super) enum Redactor {
    #[default]
    None,
    Match(AhoCorasick),
    Withhold,
}

impl Redactor {
    pub(super) fn new(actions: &[Action]) -> Self {
        let mut patterns = Vec::new();
        for value in actions
            .iter()
            .filter_map(supplied_value)
            .filter(|value| !value.is_empty())
        {
            patterns.push(value.to_owned());
            if let Ok(quoted) = serde_json::to_string(value) {
                patterns.push(quoted[1..quoted.len() - 1].to_owned());
            }
            patterns.push(
                value
                    .replace('&', "&amp;")
                    .replace('"', "&quot;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;"),
            );
            let mut encoded = String::new();
            for byte in value.bytes() {
                if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                    encoded.push(char::from(byte));
                } else {
                    let _ = write!(encoded, "%{byte:02X}");
                }
            }
            patterns.push(encoded.replace("%20", "+"));
            patterns.push(encoded);
        }
        if patterns.is_empty() {
            return Self::None;
        }
        match AhoCorasick::builder()
            .match_kind(MatchKind::LeftmostLongest)
            .build(patterns)
        {
            Ok(matcher) => Self::Match(matcher),
            Err(_) => Self::Withhold,
        }
    }

    pub(super) fn redact(&self, output: String) -> String {
        let matcher = match self {
            Self::None => return output,
            Self::Withhold => {
                return "flow output withheld because entered values could not be redacted".into()
            }
            Self::Match(matcher) => matcher,
        };
        let mut matches = matcher.find_iter(&output).peekable();
        if matches.peek().is_none() {
            drop(matches);
            return output;
        }
        let mut redacted = String::with_capacity(output.len());
        let mut end = 0;
        for found in matches {
            redacted.push_str(&output[end..found.start()]);
            redacted.push_str("[redacted]");
            end = found.end();
        }
        redacted.push_str(&output[end..]);
        redacted
    }
}

pub(super) fn limit_output(output: &str) -> String {
    network::clip(output, MAX_OUTPUT)
}

pub(super) fn redact_field(redactor: Option<&Redactor>, value: &str) -> String {
    match redactor {
        Some(redactor) => redactor.redact(value.to_owned()),
        None => value.to_owned(),
    }
}

const SAFE_VIEWPORT: &str = r#"!document.querySelector('frame,iframe,object,embed') &&
    !Array.from(document.querySelectorAll('input,textarea')).some(e =>
        e.type === 'password' || /(^|\s)(current|new)-password(\s|$)/i.test(e.autocomplete) ||
        !['', 'none'].includes(getComputedStyle(e).webkitTextSecurity ?? ''))"#;

pub(super) fn evidence(tab: &mut Tab, path: &Path, actions: &[Action]) -> &'static str {
    if actions.iter().any(|action| supplied_value(action).is_some()
        || matches!(action.operation(), Action::Press(key) if super::split_key(key).1.chars().count() == 1 || key.ends_with("Space")))
    {
        return "evidence skipped because the flow contains an input value";
    }
    let result = tab.with_grace(Duration::from_secs(1), |tab| {
        tab.stop_on_dialog(|tab| {
            match World::new().eval(tab, SAFE_VIEWPORT)? {
                Value::Bool(true) => {}
                Value::Bool(false) => return Ok(false),
                _ => return Err(crate::failed("evidence viewport changed during inspection")),
            }
            crate::capture::save_evidence_png(tab, path)?;
            Ok::<_, Error>(true)
        })
    });
    match result {
        Ok(true) => "evidence PNG saved",
        Ok(false) => {
            "evidence skipped because the viewport contains a sensitive field or embedded document"
        }
        Err(_) => "evidence PNG could not be saved safely",
    }
}
