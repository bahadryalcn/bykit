//! Format-preserving JSON and JSONC: reads keep every number as written, and writes change
//! only the edited text.
//!
//! `serde_json` and `json5` only check the text and decode strings here. A `serde_json::Value`
//! holds numbers as 64-bit, so a number it would print differently (`1e400`, `1.50`, a long
//! integer or fraction) is kept as a marked string with its text; `kind` and `same` see it as
//! the number it is and `render` prints it as written. YAML and TOML never get such a value.
use crate::{
    data::{self, slot, Mutation, Part},
    input, Result,
};
use serde::de::IgnoredAny;
use serde_json::{Map, Value};
use std::ops::Range;

/// Marks a string that stands for a number. NUL keeps it apart from real text.
const NUMBER: &str = "\u{0}bykit-number:";
/// The limit of `serde_json`, which the reader here keeps.
const MAX_DEPTH: usize = 128;

struct Node {
    span: Range<usize>,
    kind: Kind,
}

enum Kind {
    Object(Vec<Item>),
    Array(Vec<Item>),
    Leaf,
}

/// One member or element.
struct Item {
    /// Where its key starts, or its value in an array.
    start: usize,
    /// The key and where its text ends.
    key: Option<(String, usize)>,
    value: Node,
    /// The comma after it.
    comma: Option<usize>,
}

/// The number as written, when `value` stands for a number that is kept as text.
pub fn raw_number(value: &Value) -> Option<&str> {
    value.as_str()?.strip_prefix(NUMBER)
}

/// The text of a number, in either form.
pub fn number_text(value: &Value) -> Option<String> {
    match value {
        Value::Number(number) => Some(number.to_string()),
        _ => raw_number(value).map(str::to_owned),
    }
}

/// A number's exact value: whether it is written as a float, its sign, its significant digits
/// and the power of ten of the last one. `1e5` and `100000.0` are equal, `1` and `1.0` not.
pub fn exact(number: &str) -> (bool, bool, String, i128) {
    let (negative, rest) = match number.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, number),
    };
    let (mantissa, exponent) = rest.split_once(['e', 'E']).unwrap_or((rest, ""));
    let float = !exponent.is_empty() || mantissa.contains('.');
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all = format!("{whole}{fraction}");
    let digits = all.trim_start_matches('0').trim_end_matches('0');
    let zeros = all.len() - all.trim_end_matches('0').len();
    let power = if digits.is_empty() {
        0
    } else {
        exponent
            .parse::<i128>()
            .unwrap_or(0)
            .saturating_sub(fraction.len() as i128)
            .saturating_add(zeros as i128)
    };
    (float, negative, digits.to_owned(), power)
}

/// A number token in JSON spelling.
fn number(token: &str) -> Option<Value> {
    if !token.starts_with(|c: char| c == '-' || c.is_ascii_digit())
        || serde_json::from_str::<IgnoredAny>(token).is_err()
    {
        return None;
    }
    Some(match serde_json::from_str::<serde_json::Number>(token) {
        Ok(value) if value.to_string() == token => Value::Number(value),
        _ => Value::String(format!("{NUMBER}{token}")),
    })
}

/// The value of `text`, a JSON (or with `jsonc`, JSON5) document, with numbers as written.
/// The errors for invalid text are those of the parser.
pub fn parse(text: &str) -> std::result::Result<Value, serde_json::Error> {
    serde_json::from_str::<IgnoredAny>(text)?;
    scan(text)
        .and_then(|root| value(text, &root))
        // What only the full parser rejects, such as nesting that is too deep.
        .or_else(|_| serde_json::from_str(text))
}

/// As `parse` for JSONC.
pub fn parse_jsonc(text: &str) -> std::result::Result<Value, json5::Error> {
    let Ok(root) = scan(text) else {
        return json5::from_str(text);
    };
    // `json5` refuses integers beyond 64 bits, so it checks the text with each number as 0.
    let mut checked = text.to_owned();
    blank_numbers(&root, &mut checked);
    json5::from_str::<IgnoredAny>(&checked)?;
    value(text, &root).or_else(|_| json5::from_str(text))
}

/// Puts `0` and spaces, the same length, where `text` has a number in JSON spelling.
fn blank_numbers(node: &Node, text: &mut String) {
    match &node.kind {
        Kind::Object(items) | Kind::Array(items) => {
            for item in items {
                blank_numbers(&item.value, text);
            }
        }
        Kind::Leaf => {
            if number(&text[node.span.clone()]).is_some() {
                let zero = format!("{:<1$}", 0, node.span.len());
                text.replace_range(node.span.clone(), &zero);
            }
        }
    }
}

/// The members of the object that `text`, already parsed, is, in order. Unlike a map, this
/// keeps a key that is there twice.
pub fn entries(text: &str) -> Result<Vec<(String, Value)>> {
    let Kind::Object(items) = scan(text)?.kind else {
        return Err(unclear());
    };
    items
        .into_iter()
        .map(|item| {
            let (key, _) = item.key.ok_or_else(unclear)?;
            Ok((key, value(text, &item.value)?))
        })
        .collect()
}

/// `value` with each number that was kept as text turned into what YAML, TOML and the plain
/// JSON reader make of it.
pub fn plain(value: Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.into_iter().map(plain).collect()),
        Value::Object(map) => Value::Object(map.into_iter().map(|(k, v)| (k, plain(v))).collect()),
        other => match raw_number(&other) {
            Some(raw) => serde_json::from_str(raw).unwrap_or_else(|_| Value::String(raw.into())),
            None => other,
        },
    }
}

/// `value` as JSON text, numbers as written; `indent` for one entry per line.
pub fn render(value: &Value, indent: Option<&str>) -> String {
    let text = match indent {
        Some(indent) => {
            let mut bytes = Vec::new();
            let formatter = serde_json::ser::PrettyFormatter::with_indent(indent.as_bytes());
            let mut serializer = serde_json::Serializer::with_formatter(&mut bytes, formatter);
            serde::Serialize::serialize(value, &mut serializer).expect("JSON value");
            String::from_utf8(bytes).expect("JSON UTF-8")
        }
        None => value.to_string(),
    };
    // The mark as it is printed, after the opening quote.
    let mark = serde_json::to_string(NUMBER).expect("JSON string");
    let mark = &mark[..mark.len() - 1];
    if !text.contains(mark) {
        return text;
    }
    let mut parts = text.split(mark);
    let mut result = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        // A number holds no quote, so the first one closes the string.
        match part.split_once('"') {
            Some((raw, rest)) => {
                result.push_str(raw);
                result.push_str(rest);
            }
            None => result.push_str(part),
        }
    }
    result
}

/// Where the white space and comments at `at` end; with `line`, before a line break.
fn skip(text: &str, mut at: usize, line: bool) -> usize {
    let breaks = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    loop {
        let rest = &text[at..];
        let Some(c) = rest.chars().next() else {
            return at;
        };
        if (c.is_whitespace() || c == '\u{feff}') && !(line && breaks(c)) {
            at += c.len_utf8();
        } else if rest.starts_with("//") {
            at += rest.find(breaks).unwrap_or(rest.len());
        } else if let Some(body) = rest.strip_prefix("/*") {
            at += body.find("*/").map_or(rest.len(), |end| end + 4);
        } else {
            return at;
        }
    }
}

/// Where the string or bare word at `at` ends.
fn token_end(text: &str, at: usize) -> usize {
    let bytes = text.as_bytes();
    match bytes.get(at) {
        Some(&quote @ (b'"' | b'\'')) => {
            let mut end = at + 1;
            while end < bytes.len() && bytes[end] != quote {
                end += if bytes[end] == b'\\' { 2 } else { 1 };
            }
            (end + 1).min(bytes.len())
        }
        _ => text[at..]
            .find(|c: char| {
                c.is_whitespace()
                    || matches!(c, ',' | ':' | '{' | '}' | '[' | ']' | '/' | '\u{feff}')
            })
            .map_or(text.len(), |end| at + end),
    }
}

fn unclear() -> crate::Error {
    input("the position of the edit is unclear")
}

/// The positions of every value in `text`, which a parser has accepted or will check.
fn scan(text: &str) -> Result<Node> {
    node(text, skip(text, 0, false), 0)
}

fn node(text: &str, at: usize, depth: usize) -> Result<Node> {
    let close = match text.as_bytes().get(at) {
        Some(b'{') => b'}',
        Some(b'[') => b']',
        _ => {
            let end = token_end(text, at);
            if end == at {
                return Err(unclear());
            }
            return Ok(Node {
                span: at..end,
                kind: Kind::Leaf,
            });
        }
    };
    if depth + 1 >= MAX_DEPTH {
        return Err(unclear());
    }
    let mut items = Vec::new();
    let mut next = skip(text, at + 1, false);
    while text.as_bytes().get(next) != Some(&close) {
        let start = next;
        let mut key = None;
        if close == b'}' {
            let end = token_end(text, start);
            key = Some((key_text(&text[start..end])?, end));
            let colon = skip(text, end, false);
            if text.as_bytes().get(colon) != Some(&b':') {
                return Err(unclear());
            }
            next = skip(text, colon + 1, false);
        }
        let value = node(text, next, depth + 1)?;
        next = skip(text, value.span.end, false);
        let comma = (text.as_bytes().get(next) == Some(&b',')).then_some(next);
        if comma.is_some() {
            next = skip(text, next + 1, false);
        } else if text.as_bytes().get(next) != Some(&close) {
            return Err(unclear());
        }
        items.push(Item {
            start,
            key,
            value,
            comma,
        });
    }
    Ok(Node {
        span: at..next + 1,
        kind: if close == b'}' {
            Kind::Object(items)
        } else {
            Kind::Array(items)
        },
    })
}

fn key_text(token: &str) -> Result<String> {
    if token.is_empty() {
        return Err(unclear());
    }
    if token.starts_with(['"', '\'']) {
        return serde_json::from_str(token)
            .or_else(|_| json5::from_str(token))
            .map_err(|_| unclear());
    }
    // A bare JSON5 name, which may hold `\u` escapes.
    if !token.contains('\\') {
        return Ok(token.to_owned());
    }
    let map: Map<String, Value> =
        json5::from_str(&format!("{{{token}:0}}")).map_err(|_| unclear())?;
    map.into_iter().next().map(|(k, _)| k).ok_or_else(unclear)
}

fn value(text: &str, node: &Node) -> Result<Value> {
    Ok(match &node.kind {
        Kind::Object(items) => {
            // As both parsers: of a key that is there twice, the last value counts.
            let mut map = Map::new();
            for item in items {
                let (key, _) = item.key.as_ref().ok_or_else(unclear)?;
                map.insert(key.clone(), value(text, &item.value)?);
            }
            Value::Object(map)
        }
        Kind::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| value(text, &item.value))
                .collect::<Result<_>>()?,
        ),
        Kind::Leaf => {
            let token = &text[node.span.clone()];
            match number(token.strip_prefix('+').unwrap_or(token)) {
                Some(number) => number,
                None => serde_json::from_str(token)
                    .or_else(|_| json5::from_str(token))
                    .map_err(|e| input(e.to_string()))?,
            }
        }
    })
}

/// Where the line holding byte `at` is indented to.
fn margin(text: &str, at: usize) -> &str {
    let line = &text[data::line_start(text, at)..];
    let end = line.len() - line.trim_start_matches([' ', '\t']).len();
    &line[..end]
}

/// `value` as it goes into `text` on a line indented by `margin`: one entry per line when the
/// file has an indent and `lines` allows it.
fn placed(value: &Value, unit: Option<&str>, margin: &str, lines: bool) -> String {
    match unit {
        Some(unit) if lines => render(value, Some(unit)).replace('\n', &format!("\n{margin}")),
        _ => render(value, None),
    }
}

/// The indent of the first indented line.
fn unit(text: &str) -> Option<&str> {
    text.lines().find_map(|line| {
        let end = line.len() - line.trim_start_matches([' ', '\t']).len();
        (end > 0).then(|| &line[..end])
    })
}

/// Applies every mutation to the text. Only the text of the changed values, added members and
/// deleted ones differs.
pub fn apply(text: &str, mutations: &[Mutation]) -> Result<String> {
    let mut text = text.to_owned();
    for (path, new) in mutations {
        let edits = edits(&text, path, new.as_ref())?;
        text = data::splice(&text, edits)?;
    }
    Ok(text)
}

fn edits(text: &str, path: &[Part], new: Option<&Value>) -> Result<Vec<data::Edit>> {
    let mut node = scan(text)?;
    let (last, ancestors) = path.split_last().ok_or_else(unclear)?;
    for part in ancestors {
        let found = find(&node, part).ok_or_else(unclear)?;
        node = match node.kind {
            Kind::Object(mut items) | Kind::Array(mut items) => items.swap_remove(found).value,
            Kind::Leaf => return Err(unclear()),
        };
    }
    let items = match &node.kind {
        Kind::Object(items) | Kind::Array(items) => items,
        Kind::Leaf => return Err(unclear()),
    };
    let unit = unit(text);
    let Some(new) = new else {
        let at = find(&node, last).ok_or_else(unclear)?;
        // Every member of a key that is there twice goes, or an earlier one would return.
        let all: Vec<usize> = match last {
            Part::Key(key) => (0..items.len())
                .filter(|&n| items[n].key.as_ref().is_some_and(|(k, _)| k == key))
                .collect(),
            Part::Index(_) => vec![at],
        };
        return Ok(delete(text, &node.span, items, &all));
    };
    if let Some(at) = find(&node, last) {
        let old = &items[at].value;
        if data::same(&value(text, old)?, new) {
            return Ok(Vec::new());
        }
        // A container that was on one line stays on one line.
        let one_line = !matches!(old.kind, Kind::Leaf) && !text[old.span.clone()].contains('\n');
        let new = placed(new, unit, margin(text, old.span.start), !one_line);
        return Ok(vec![(old.span.clone(), new)]);
    }
    let Part::Key(key) = last else {
        return Err(unclear());
    };
    let key = serde_json::to_string(key)?;
    let Some(previous) = items.last() else {
        let inside = node.span.start + 1..node.span.end - 1;
        let outer = margin(text, node.span.start);
        let member = match unit {
            // Comments in an empty object stay above the new member.
            Some(unit) => {
                let inner = format!("{outer}{unit}");
                let colon = ": ";
                let kept = text[inside.clone()].trim_end();
                format!(
                    "{kept}\n{inner}{key}{colon}{}\n{outer}",
                    placed(new, Some(unit), &inner, true)
                )
            }
            None => format!("{key}:{}", render(new, None)),
        };
        return Ok(vec![(inside, member)]);
    };
    // The new member is set off like the last one.
    let before = &text[..previous.start];
    let (_, key_end) = previous.key.as_ref().ok_or_else(unclear)?;
    let colon = &text[*key_end..previous.value.span.start];
    let colon = if colon.trim() == ":" { colon } else { ": " };
    let lead = match &before[before.trim_end().len()..] {
        "" if items.len() == 1 && colon.ends_with(' ') => " ",
        lead => lead,
    };
    let lines = lead.contains('\n');
    let margin = margin(text, previous.start);
    let mut member = format!("{lead}{key}{colon}{}", placed(new, unit, margin, lines));
    let end = match previous.comma {
        Some(comma) => {
            member.push(',');
            comma + 1
        }
        None => previous.value.span.end,
    };
    // After a comment that ends the line, which belongs to the member before.
    let after = if lines { skip(text, end, true) } else { end };
    let after = end + text[end..after].trim_end().len();
    Ok(match previous.comma {
        Some(_) => vec![(after..after, member)],
        None if after == end => vec![(end..end, format!(",{member}"))],
        None => vec![(end..end, ",".to_owned()), (after..after, member)],
    })
}

/// The position of the member or element `part` names, the last one of a key.
fn find(node: &Node, part: &Part) -> Option<usize> {
    match (&node.kind, part) {
        (Kind::Object(items), Part::Key(key)) => items
            .iter()
            .rposition(|item| item.key.as_ref().is_some_and(|(k, _)| k == key)),
        (Kind::Array(items), Part::Index(index)) => slot(items.len(), *index),
        _ => None,
    }
}

/// The edits that take `gone`, in order, out of the container at `span`.
fn delete(text: &str, span: &Range<usize>, items: &[Item], gone: &[usize]) -> Vec<data::Edit> {
    if gone.len() == items.len() {
        let inside = span.start + 1..span.end - 1;
        let first = items[0].start;
        let last = &items[items.len() - 1];
        let end = last.comma.map_or(last.value.span.end, |c| c + 1);
        let rest = [&text[inside.start..first], &text[end..inside.end]].concat();
        // Nothing but white space around them: `{}`. Comments stay.
        let range = if rest.trim().is_empty() {
            inside
        } else {
            first..end
        };
        return vec![(range, String::new())];
    }
    let blank = |at: usize| text[..at].trim_end().len();
    let mut cuts: Vec<Range<usize>> = Vec::new();
    for &n in gone {
        let item = &items[n];
        match item.comma {
            // With its comma and the space up to what follows.
            Some(comma) if n + 1 < items.len() => {
                let rest = &text[comma + 1..];
                cuts.push(item.start..comma + 1 + rest.len() - rest.trim_start().len());
            }
            // The last one: its own text and the comma before it.
            comma => {
                let end = comma.map_or(item.value.span.end, |c| c + 1);
                cuts.push(blank(item.start)..end);
                let before = (0..n).rev().find(|n| !gone.contains(n));
                if let (Some(comma), None) = (before.and_then(|n| items[n].comma), comma) {
                    cuts.push(comma..comma + 1);
                }
            }
        }
    }
    cuts.sort_by_key(|cut| cut.start);
    let mut merged: Vec<Range<usize>> = Vec::new();
    for cut in cuts {
        match merged.last_mut() {
            Some(last) if cut.start <= last.end => last.end = last.end.max(cut.end),
            _ => merged.push(cut),
        }
    }
    merged.into_iter().map(|cut| (cut, String::new())).collect()
}
