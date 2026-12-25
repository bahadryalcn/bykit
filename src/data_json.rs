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
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap, HashSet},
    hash::{BuildHasher, RandomState},
    ops::Range,
    sync::LazyLock,
};

/// Marks a string that stands for a number. The random part, new in every process, keeps it
/// apart from any text that a file or an argument holds.
static NUMBER: LazyLock<String> =
    LazyLock::new(|| format!("\u{0}{:016x}:", RandomState::new().hash_one(0)));
/// The limit of `serde_json`, which the reader here keeps.
const MAX_DEPTH: usize = 128;

struct Node<'t> {
    span: Range<usize>,
    kind: Kind<'t>,
}

enum Kind<'t> {
    Object(Vec<Item<'t>>),
    Array(Vec<Item<'t>>),
    Leaf,
}

impl<'t> Node<'t> {
    fn items(&self) -> &[Item<'t>] {
        match &self.kind {
            Kind::Object(items) | Kind::Array(items) => items,
            Kind::Leaf => &[],
        }
    }
}

/// One member or element.
struct Item<'t> {
    /// Where its key starts, or its value in an array.
    start: usize,
    /// The key and where its text ends.
    key: Option<(Cow<'t, str>, usize)>,
    value: Node<'t>,
    /// The comma after it.
    comma: Option<usize>,
}

/// The number as written, when `value` stands for a number that is kept as text.
pub fn raw_number(value: &Value) -> Option<&str> {
    value.as_str()?.strip_prefix(NUMBER.as_str())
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
    if digits.is_empty() {
        return (float, negative, String::new(), 0);
    }
    if exponent.is_empty() {
        let power = zeros as i128 - fraction.len() as i128;
        return (float, negative, digits.to_owned(), power);
    }
    match exponent.parse::<i64>() {
        Ok(exponent) => {
            let power = i128::from(exponent) - fraction.len() as i128 + zeros as i128;
            (float, negative, digits.to_owned(), power)
        }
        // Too large to count with: equal only as written.
        Err(_) => (float, negative, number.to_owned(), 0),
    }
}

/// A number token in JSON spelling.
fn number(token: &str) -> Option<Value> {
    // The usual ones, without the parser: up to 18 digits and no leading zero.
    let digits = token.as_bytes();
    if (1..=18).contains(&digits.len())
        && digits.iter().all(u8::is_ascii_digit)
        && (digits[0] != b'0' || digits.len() == 1)
    {
        return token.parse::<u64>().ok().map(Value::from);
    }
    if !token.starts_with(|c: char| c == '-' || c.is_ascii_digit())
        || serde_json::from_str::<IgnoredAny>(token).is_err()
    {
        return None;
    }
    Some(match serde_json::from_str::<serde_json::Number>(token) {
        Ok(value) if value.to_string() == token => Value::Number(value),
        _ => Value::String(format!("{}{token}", *NUMBER)),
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
            Ok((key.into_owned(), value(text, &item.value)?))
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
    let mark = serde_json::to_string(NUMBER.as_str()).expect("JSON string");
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

/// Where the white space and comments at `at` end.
fn skip(text: &str, mut at: usize) -> usize {
    let bytes = text.as_bytes();
    while matches!(bytes.get(at), Some(b' ' | b'\n' | b'\r' | b'\t')) {
        at += 1;
    }
    if bytes
        .get(at)
        .is_some_and(|c| c.is_ascii_graphic() && *c != b'/')
    {
        return at;
    }
    let breaks = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    loop {
        let rest = &text[at..];
        let Some(c) = rest.chars().next() else {
            return at;
        };
        if c.is_whitespace() || c == '\u{feff}' {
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
            while let Some(found) = bytes
                .get(end..)
                .and_then(|rest| memchr::memchr2(quote, b'\\', rest))
            {
                end += found;
                if bytes[end] == quote {
                    return end + 1;
                }
                end += 2;
            }
            bytes.len()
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
fn scan(text: &str) -> Result<Node<'_>> {
    node(text, skip(text, 0), 0)
}

fn node(text: &str, at: usize, depth: usize) -> Result<Node<'_>> {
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
    let mut next = skip(text, at + 1);
    while text.as_bytes().get(next) != Some(&close) {
        let start = next;
        let mut key = None;
        if close == b'}' {
            let end = token_end(text, start);
            key = Some((key_text(&text[start..end])?, end));
            let colon = skip(text, end);
            if text.as_bytes().get(colon) != Some(&b':') {
                return Err(unclear());
            }
            next = skip(text, colon + 1);
        }
        let value = node(text, next, depth + 1)?;
        next = skip(text, value.span.end);
        let comma = (text.as_bytes().get(next) == Some(&b',')).then_some(next);
        if comma.is_some() {
            next = skip(text, next + 1);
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

/// The text of a `"…"` string without escapes and control characters.
fn plain_string(token: &str) -> Option<&str> {
    let text = token.strip_prefix('"')?.strip_suffix('"')?;
    let odd = |byte: u8| byte == b'\\' || byte == b'"' || byte < b' ';
    (!text.bytes().any(odd)).then_some(text)
}

fn key_text(token: &str) -> Result<Cow<'_, str>> {
    if token.is_empty() {
        return Err(unclear());
    }
    if let Some(plain) = plain_string(token) {
        return Ok(Cow::Borrowed(plain));
    }
    if token.starts_with(['"', '\'']) {
        return serde_json::from_str(token)
            .or_else(|_| json5::from_str(token))
            .map(Cow::Owned)
            .map_err(|_| unclear());
    }
    // A bare JSON5 name, which may hold `\u` escapes.
    if !token.contains('\\') {
        return Ok(Cow::Borrowed(token));
    }
    let map: Map<String, Value> =
        json5::from_str(&format!("{{{token}:0}}")).map_err(|_| unclear())?;
    map.into_iter()
        .next()
        .map(|(k, _)| Cow::Owned(k))
        .ok_or_else(unclear)
}

fn value(text: &str, node: &Node) -> Result<Value> {
    Ok(match &node.kind {
        Kind::Object(items) => {
            // As both parsers: of a key that is there twice, the last value counts.
            let mut map = Map::with_capacity(items.len());
            for item in items {
                let (key, _) = item.key.as_ref().ok_or_else(unclear)?;
                map.insert(key.to_string(), value(text, &item.value)?);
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
            if let Some(plain) = plain_string(token) {
                return Ok(Value::String(plain.to_owned()));
            }
            match number(token.strip_prefix('+').unwrap_or(token)) {
                Some(number) => number,
                None => serde_json::from_str(token)
                    .or_else(|_| json5::from_str(token))
                    .map_err(|e| input(e.to_string()))?,
            }
        }
    })
}

/// Where the line holding byte `at` is indented to, in a file with the indent `unit`.
fn margin<'a>(text: &'a str, unit: Option<&str>, at: usize) -> &'a str {
    if unit.is_none() {
        return "";
    }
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
    let mut rest = mutations;
    while !rest.is_empty() {
        // One reading of the text serves as many changes as do not touch each other.
        let (edits, done) = batch(&text, rest)?;
        text = data::splice(&text, edits)?;
        rest = &rest[done..];
    }
    Ok(text)
}

/// The members that a batch adds to one object.
struct Added<'a> {
    keys: HashSet<&'a str>,
    /// Which edit holds them, and the text before and after each key.
    edit: usize,
    lead: &'a str,
    colon: &'a str,
}

/// The edits for the first of `mutations`, and how many they are: at least one.
fn batch(text: &str, mutations: &[Mutation]) -> Result<(Vec<data::Edit>, usize)> {
    let root = scan(text)?;
    let unit = unit(text);
    let mut edits: Vec<data::Edit> = Vec::new();
    // Where the replaced values start and end, and the objects with new members.
    let mut replaced: BTreeMap<usize, usize> = BTreeMap::new();
    let mut added: HashMap<usize, Added> = HashMap::new();
    let mut places: HashMap<usize, HashMap<&str, usize>> = HashMap::new();
    for (done, (path, new)) in mutations.iter().enumerate() {
        let (last, ancestors) = path.split_last().ok_or_else(unclear)?;
        let mut node = Some(&root);
        for part in ancestors {
            node = node.and_then(|node| {
                let found = place(node, part, &mut places)?;
                node.items().get(found).map(|item| &item.value)
            });
        }
        // An earlier change may have made what this one names, so it needs the new text.
        let again = |edits| {
            if done == 0 {
                Err(unclear())
            } else {
                Ok((edits, done))
            }
        };
        let Some(node) = node.filter(|node| !matches!(node.kind, Kind::Leaf)) else {
            return again(edits);
        };
        let items = node.items();
        // Whether a change of the text from `start` to `end` leaves those before it alone.
        let apart = |start: usize, end: usize| {
            replaced
                .range(..end)
                .next_back()
                .is_none_or(|(_, &other)| other <= start)
        };
        let Some(new) = new else {
            if done > 0 {
                return Ok((edits, done));
            }
            return delete_all(text, node, last, mutations, ancestors);
        };
        if let Some(at) = place(node, last, &mut places) {
            let old = &items[at].value;
            let span = old.span.clone();
            let inside = added
                .values()
                .any(|added| (span.start..span.end).contains(&edits[added.edit].0.start));
            if inside || !apart(span.start, span.end) {
                return again(edits);
            }
            if data::same(&value(text, old)?, new) {
                continue;
            }
            // A container that was on one line stays on one line.
            let one_line = !matches!(old.kind, Kind::Leaf) && !text[span.clone()].contains('\n');
            let new = placed(new, unit, margin(text, unit, span.start), !one_line);
            replaced.insert(span.start, span.end);
            edits.push((span, new));
            continue;
        }
        let Part::Key(name) = last else {
            return again(edits);
        };
        let key = serde_json::to_string(name)?;
        let Some(previous) = items.last() else {
            if done > 0 {
                return Ok((edits, done));
            }
            return Ok((vec![first_member(text, node, &key, new, unit)], 1));
        };
        let end = previous.value.span.end;
        let margin = margin(text, unit, previous.start);
        if let Some(added) = added.get_mut(&node.span.start) {
            if !added.keys.insert(name) {
                return again(edits);
            }
            let (lead, colon) = (added.lead, added.colon);
            let new = placed(new, unit, margin, lead.contains('\n'));
            edits[added.edit].1 += &format!(",{lead}{key}{colon}{new}");
            continue;
        }
        // Behind a value that was replaced is fine, inside of one is not.
        if !apart(end, end) {
            return again(edits);
        }
        // The new member is set off like the last one.
        let before = &text[..previous.start];
        let (_, key_end) = previous.key.as_ref().ok_or_else(unclear)?;
        let colon = &text[*key_end..previous.value.span.start];
        let lead = match &before[before.trim_end().len()..] {
            "" if items.len() == 1 && colon.ends_with(' ') => " ",
            lead => lead,
        };
        let new = placed(new, unit, margin, lead.contains('\n'));
        added.insert(
            node.span.start,
            Added {
                keys: HashSet::from([name.as_str()]),
                edit: edits.len(),
                lead,
                colon,
            },
        );
        edits.push((end..end, format!(",{lead}{key}{colon}{new}")));
    }
    Ok((edits, mutations.len()))
}

/// The edit that puts a member into the empty object `node`.
fn first_member(text: &str, node: &Node, key: &str, new: &Value, unit: Option<&str>) -> data::Edit {
    let inside = node.span.start + 1..node.span.end - 1;
    let outer = margin(text, unit, node.span.start);
    let member = match unit {
        Some(unit) => {
            let inner = format!("{outer}{unit}");
            let new = placed(new, Some(unit), &inner, true);
            format!("\n{inner}{key}: {new}\n{outer}")
        }
        None => format!("{key}:{}", render(new, None)),
    };
    (inside, member)
}

/// The edits for the deletions at the start of `mutations` that name `last`, a member or
/// element of `node`, and others of the same object, and how many they are.
fn delete_all(
    text: &str,
    node: &Node,
    last: &Part,
    mutations: &[Mutation],
    ancestors: &[Part],
) -> Result<(Vec<data::Edit>, usize)> {
    let items = node.items();
    let Part::Key(_) = last else {
        let at = find(node, last).ok_or_else(unclear)?;
        return Ok((delete(text, &node.span, items, &[at]), 1));
    };
    // Every member of a key that is there twice goes, or an earlier one would return.
    let mut members: HashMap<&str, Vec<usize>> = HashMap::new();
    for (at, item) in items.iter().enumerate() {
        let (key, _) = item.key.as_ref().ok_or_else(unclear)?;
        members.entry(key).or_default().push(at);
    }
    let (mut gone, mut done) = (Vec::new(), 0);
    for (path, new) in mutations {
        let Some((Part::Key(key), others)) = path.split_last() else {
            break;
        };
        if new.is_some() || others != ancestors {
            break;
        }
        let Some(found) = members.remove(key.as_str()) else {
            break;
        };
        gone.extend(found);
        done += 1;
    }
    if done == 0 {
        return Err(unclear());
    }
    gone.sort_unstable();
    Ok((delete(text, &node.span, items, &gone), done))
}

/// As `find`, with the keys of a large object kept in `places` for the next change.
fn place<'a>(
    node: &'a Node<'_>,
    part: &Part,
    places: &mut HashMap<usize, HashMap<&'a str, usize>>,
) -> Option<usize> {
    let (Kind::Object(items), Part::Key(key)) = (&node.kind, part) else {
        return find(node, part);
    };
    if items.len() < 64 {
        return find(node, part);
    }
    let keys = places.entry(node.span.start).or_insert_with(|| {
        let keys = items.iter().enumerate();
        keys.filter_map(|(at, item)| Some((item.key.as_ref()?.0.as_ref(), at)))
            .collect()
    });
    keys.get(key.as_str()).copied()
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
    let all: HashSet<usize> = gone.iter().copied().collect();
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
                let before = (0..n).rev().find(|n| !all.contains(n));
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
