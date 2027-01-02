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
use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap, HashSet},
    fmt,
    hash::{BuildHasher, RandomState},
    ops::Range,
    sync::OnceLock,
};

/// Marks a string that stands for a number. The random part, new in every process, keeps it
/// apart from any text that a file or an argument holds. Initialized only when a number cannot
/// be kept by `serde_json::Number` as written.
static NUMBER: OnceLock<String> = OnceLock::new();

fn number_mark() -> &'static str {
    NUMBER.get_or_init(|| format!("\u{0}{:016x}:", RandomState::new().hash_one(0)))
}

/// The limit of `serde_json`, which the reader here keeps.
const MAX_DEPTH: usize = 128;

/// Scanned value positions in one contiguous allocation for the whole document.
pub struct Tree {
    root: Node,
    items: Vec<Item>,
}

impl Tree {
    fn items(&self, node: &Node) -> &[Item] {
        let start = node.items_start as usize;
        &self.items[start..start + node.items_len as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Object,
    Array,
    Leaf,
}

/// Where a value is. A large file has very many of these, so positions take four bytes.
#[derive(Clone, Copy)]
struct Node {
    start: u32,
    end: u32,
    items_start: u32,
    items_len: u32,
    kind: Kind,
    /// Kept inside `Node`'s trailing padding so `Item` stays 32 bytes.
    plain_key: bool,
}

impl Node {
    fn span(&self) -> Range<usize> {
        self.start as usize..self.end as usize
    }
}

/// One member or element.
#[derive(Clone, Copy)]
struct Item {
    /// Where its key starts, or its value in an array.
    start: u32,
    /// Where the text of its key ends, 0 in an array.
    key_end: u32,
    /// The comma after it, 0 for none.
    comma: u32,
    value: Node,
}

const _: () = assert!(std::mem::size_of::<Item>() == 32);

impl Item {
    fn start(&self) -> usize {
        self.start as usize
    }

    fn key_end(&self) -> usize {
        self.key_end as usize
    }

    fn comma(&self) -> Option<usize> {
        (self.comma > 0).then_some(self.comma as usize)
    }

    fn plain(&self) -> bool {
        self.value.plain_key
    }

    /// The key as it is written.
    fn raw_key<'t>(&self, text: &'t str) -> &'t str {
        text.get(self.start()..self.key_end()).unwrap_or_default()
    }

    fn key<'t>(&self, text: &'t str) -> Result<Cow<'t, str>> {
        let raw = self.raw_key(text);
        if self.plain() {
            return Ok(Cow::Borrowed(&raw[1..raw.len() - 1]));
        }
        key_text(raw)
    }

    fn is(&self, text: &str, key: &str) -> bool {
        // The length tells most of them apart without a look at the text.
        if self.plain() && self.key_end() - self.start() != key.len() + 2 {
            return false;
        }
        self.key(text).is_ok_and(|found| found == key)
    }
}

/// The number as written, when `value` stands for a number that is kept as text.
pub fn raw_number(value: &Value) -> Option<&str> {
    let mark = NUMBER.get()?;
    value.as_str()?.strip_prefix(mark.as_str())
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
        _ => Value::String(format!("{}{token}", number_mark())),
    })
}

/// Builds a `Value` as `serde_json` does, but stops at a number that it may print differently:
/// one with a fraction or an exponent, `-0`, or an integer beyond 64 bits.
struct Reader;

impl<'de> DeserializeSeed<'de> for Reader {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, input: D) -> std::result::Result<Value, D::Error> {
        input.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Reader {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("any valid JSON value")
    }

    fn visit_unit<E>(self) -> std::result::Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E>(self, value: bool) -> std::result::Result<Value, E> {
        Ok(value.into())
    }

    fn visit_i64<E>(self, value: i64) -> std::result::Result<Value, E> {
        Ok(value.into())
    }

    fn visit_u64<E>(self, value: u64) -> std::result::Result<Value, E> {
        Ok(value.into())
    }

    fn visit_f64<E: serde::de::Error>(self, _: f64) -> std::result::Result<Value, E> {
        Err(E::custom("not kept as written"))
    }

    fn visit_str<E>(self, value: &str) -> std::result::Result<Value, E> {
        Ok(value.into())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> std::result::Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element_seed(Reader)? {
            items.push(item);
        }
        Ok(Value::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> std::result::Result<Value, A::Error> {
        let mut members = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            members.insert(key, map.next_value_seed(Reader)?);
        }
        Ok(Value::Object(members))
    }
}

/// The value of `text` in one reading, unless `parse` has to look closer.
fn read(text: &str) -> Option<Value> {
    let mut input = serde_json::Deserializer::from_str(text);
    let value = Reader.deserialize(&mut input).ok()?;
    input.end().ok()?;
    Some(value)
}

/// The value of `text`, a JSON (or with `jsonc`, JSON5) document, with numbers as written.
/// The errors for invalid text are those of the parser.
pub fn parse(text: &str) -> std::result::Result<Value, serde_json::Error> {
    if let Some(value) = read(text) {
        return Ok(value);
    }
    serde_json::from_str::<IgnoredAny>(text)?;
    scan(text)
        .and_then(|tree| value(text, &tree, &tree.root))
        // What only the full parser rejects, such as nesting that is too deep.
        .or_else(|_| serde_json::from_str(text))
}

/// As `parse` for JSONC.
pub fn parse_jsonc(text: &str) -> std::result::Result<Value, json5::Error> {
    let Ok(tree) = scan(text) else {
        return json5::from_str(text);
    };
    // `json5` refuses integers beyond 64 bits, so it checks the text with each number as 0.
    let mut checked = text.to_owned();
    blank_numbers(&tree, &tree.root, &mut checked);
    if let Err(error) = json5::from_str::<IgnoredAny>(&checked) {
        // The message can quote the line, which has to show the numbers of the file. An error
        // at another place is only about an integer that is too large for `json5`.
        let json5::Error::Message { location, .. } = &error;
        return Err(match json5::from_str::<IgnoredAny>(text) {
            Err(json5::Error::Message { msg, location: at }) if at == *location => {
                json5::Error::Message { msg, location: at }
            }
            _ => error,
        });
    }
    value(text, &tree, &tree.root).or_else(|_| json5::from_str(text))
}

/// Puts `0` and spaces, the same length, where `text` has a number in JSON spelling.
fn blank_numbers(tree: &Tree, node: &Node, text: &mut String) {
    match node.kind {
        Kind::Object | Kind::Array => {
            for item in tree.items(node) {
                blank_numbers(tree, &item.value, text);
            }
        }
        Kind::Leaf => {
            if number(&text[node.span()]).is_some() {
                let zero = format!("{:<1$}", 0, node.span().len());
                text.replace_range(node.span(), &zero);
            }
        }
    }
}

/// The object in `text` with only those of its members that `keys` name, for a change of
/// these in a large file, along with the scanned position tree so `apply_with_tree` need not
/// scan `text` again. `None` when `parse` has to look at the text.
pub fn members_with_tree(text: &str, keys: &[&str]) -> Option<(Value, Tree)> {
    serde_json::from_str::<IgnoredAny>(text).ok()?;
    // Half of a surrogate pair, which only the full parser refuses.
    let half = |start| memchr::memmem::find(text.as_bytes(), start).is_some();
    if half(b"\\u") && (half(b"\\ud") || half(b"\\uD")) {
        return None;
    }
    let tree = scan(text).ok()?;
    if tree.root.kind != Kind::Object {
        return None;
    }
    let items = tree.items(&tree.root);
    let (mut places, mut members) = (HashMap::new(), Map::new());
    for key in keys {
        let key = (*key).to_owned();
        let part = Part::Key(key.clone());
        if let Some(at) = place(text, &tree, &tree.root, &part, &mut places, keys.len()) {
            members.insert(key, value(text, &tree, &items[at].value).ok()?);
        }
    }
    Some((Value::Object(members), tree))
}

#[cfg(test)]
pub fn members(text: &str, keys: &[&str]) -> Option<Value> {
    members_with_tree(text, keys).map(|(value, _)| value)
}

/// The members of the object that `text`, already parsed, is, in order. Unlike a map, this
/// keeps a key that is there twice.
pub fn entries(text: &str) -> Result<Vec<(String, Value)>> {
    let tree = scan(text)?;
    if tree.root.kind != Kind::Object {
        return Err(unclear());
    }
    tree.items(&tree.root)
        .iter()
        .map(|item| {
            Ok((
                item.key(text)?.into_owned(),
                value(text, &tree, &item.value)?,
            ))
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
    let Some(raw_mark) = NUMBER.get() else {
        return text;
    };
    // The mark as it is printed, after the opening quote.
    let mark = serde_json::to_string(raw_mark.as_str()).expect("JSON string");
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

/// Where the string or bare word at `at` ends, and whether it is a string without escapes.
fn token_end(text: &str, at: usize) -> (usize, bool) {
    let bytes = text.as_bytes();
    match bytes.get(at) {
        Some(&quote @ (b'"' | b'\'')) => {
            let (mut end, mut plain) = (at + 1, true);
            while let Some(found) = bytes
                .get(end..)
                .and_then(|rest| memchr::memchr2(quote, b'\\', rest))
            {
                end += found;
                if bytes[end] == quote {
                    return (end + 1, plain);
                }
                (end, plain) = (end + 2, false);
            }
            (bytes.len(), false)
        }
        _ => {
            let ends = |c: char| {
                c.is_whitespace()
                    || matches!(c, ',' | ':' | '{' | '}' | '[' | ']' | '/' | '\u{feff}')
            };
            (text[at..].find(ends).map_or(text.len(), |n| at + n), false)
        }
    }
}

fn unclear() -> crate::Error {
    input("the position of the edit is unclear")
}

/// The positions of every value in `text`, which a parser has accepted or will check.
fn scan(text: &str) -> Result<Tree> {
    if u32::try_from(text.len()).is_err() {
        return Err(unclear());
    }
    let mut items = Vec::new();
    let mut scratch = Vec::new();
    let root = node(text, skip(text, 0), 0, &mut items, &mut scratch)?;
    if items.capacity().saturating_sub(items.len()) > 256 {
        items.shrink_to_fit();
    }
    Ok(Tree { root, items })
}

fn node(
    text: &str,
    at: usize,
    depth: usize,
    items: &mut Vec<Item>,
    scratch: &mut Vec<Item>,
) -> Result<Node> {
    let close = match text.as_bytes().get(at) {
        Some(b'{') => b'}',
        Some(b'[') => b']',
        _ => {
            let (end, _) = token_end(text, at);
            if end == at {
                return Err(unclear());
            }
            return Ok(Node {
                start: at as u32,
                end: end as u32,
                items_start: 0,
                items_len: 0,
                kind: Kind::Leaf,
                plain_key: false,
            });
        }
    };
    if depth + 1 >= MAX_DEPTH {
        return Err(unclear());
    }
    let scratch_base = scratch.len();
    let mut next = skip(text, at + 1);
    while text.as_bytes().get(next) != Some(&close) {
        let start = next;
        let (mut key_end, mut plain) = (0, false);
        if close == b'}' {
            (key_end, plain) = token_end(text, start);
            let colon = skip(text, key_end);
            if text.as_bytes().get(colon) != Some(&b':') {
                return Err(unclear());
            }
            next = skip(text, colon + 1);
        }
        let mut value = node(text, next, depth + 1, items, scratch)?;
        value.plain_key = plain;
        next = skip(text, value.end as usize);
        let mut comma = 0;
        if text.as_bytes().get(next) == Some(&b',') {
            comma = next;
            next = skip(text, next + 1);
        } else if text.as_bytes().get(next) != Some(&close) {
            return Err(unclear());
        }
        scratch.push(Item {
            start: start as u32,
            key_end: key_end as u32,
            comma: comma as u32,
            value,
        });
    }
    let items_start = u32::try_from(items.len()).map_err(|_| unclear())?;
    let items_len = u32::try_from(scratch.len() - scratch_base).map_err(|_| unclear())?;
    items.extend(scratch.drain(scratch_base..));
    Ok(Node {
        start: at as u32,
        end: next as u32 + 1,
        items_start,
        items_len,
        kind: if close == b'}' {
            Kind::Object
        } else {
            Kind::Array
        },
        plain_key: false,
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

fn value(text: &str, tree: &Tree, node: &Node) -> Result<Value> {
    Ok(match node.kind {
        Kind::Object => {
            // As both parsers: of a key that is there twice, the last value counts.
            let items = tree.items(node);
            let mut map = Map::with_capacity(items.len());
            for item in items {
                map.insert(
                    item.key(text)?.into_owned(),
                    value(text, tree, &item.value)?,
                );
            }
            Value::Object(map)
        }
        Kind::Array => Value::Array(
            tree.items(node)
                .iter()
                .map(|item| value(text, tree, &item.value))
                .collect::<Result<_>>()?,
        ),
        Kind::Leaf => {
            let token = &text[node.span()];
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
/// deleted ones differs. The result is read back: it must hold the edited value.
pub fn apply(before: &str, mutations: &[Mutation]) -> Result<String> {
    apply_with_tree(before, None, mutations)
}

pub fn apply_with_tree(before: &str, old: Option<Tree>, mutations: &[Mutation]) -> Result<String> {
    let old = match old {
        Some(old) => old,
        None => scan(before)?,
    };
    // One reading of the text serves as many changes as do not touch each other.
    let (edits, mut done) = batch(before, &old, mutations)?;
    let mut text = data::splice(before, edits)?;
    while done < mutations.len() {
        let next_tree = scan(&text)?;
        let (edits, more) = batch(&text, &next_tree, &mutations[done..])?;
        drop(next_tree);
        text = data::splice(&text, edits)?;
        done += more;
    }
    if !only_changed(before, &old, &text, mutations) {
        drop(old);
        let mut value = parse(before)?;
        for (path, new) in mutations {
            data::mutate(&mut value, path, new.clone())?;
        }
        if !parse(&text).is_ok_and(|after| data::same(&after, &value)) {
            return Err(input("the edited text would not read as meant"));
        }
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
fn batch(text: &str, tree: &Tree, mutations: &[Mutation]) -> Result<(Vec<data::Edit>, usize)> {
    let unit = unit(text);
    let mut edits: Vec<data::Edit> = Vec::new();
    // Where the replaced values start and end, and the objects with new members.
    let mut replaced: BTreeMap<usize, usize> = BTreeMap::new();
    let mut added: HashMap<u32, Added> = HashMap::new();
    let mut places = HashMap::new();
    for (done, (path, new)) in mutations.iter().enumerate() {
        let (last, ancestors) = path.split_last().ok_or_else(unclear)?;
        let mut node = Some(&tree.root);
        for part in ancestors {
            node = node.and_then(|node| {
                let found = place(text, tree, node, part, &mut places, mutations.len())?;
                tree.items(node).get(found).map(|item| &item.value)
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
        let Some(node) = node.filter(|node| node.kind != Kind::Leaf) else {
            return again(edits);
        };
        let items = tree.items(node);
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
            return delete_all(text, tree, node, last, mutations, ancestors);
        };
        if let Some(at) = place(text, tree, node, last, &mut places, mutations.len()) {
            let old = &items[at].value;
            let span = old.span();
            let inside = added
                .values()
                .any(|added| (span.start..span.end).contains(&edits[added.edit].0.start));
            if inside || !apart(span.start, span.end) {
                return again(edits);
            }
            if data::same(&value(text, tree, old)?, new) {
                continue;
            }
            // A container that was on one line stays on one line.
            let one_line = old.kind != Kind::Leaf && !text[span.clone()].contains('\n');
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
        let end = previous.value.span().end;
        let margin = margin(text, unit, previous.start());
        if let Some(added) = added.get_mut(&node.start) {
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
        let before = &text[..previous.start()];
        let colon = &text[previous.key_end()..previous.value.span().start];
        let lead = match &before[before.trim_end().len()..] {
            "" if items.len() == 1 && colon.ends_with(' ') => " ",
            lead => lead,
        };
        let new = placed(new, unit, margin, lead.contains('\n'));
        added.insert(
            node.start,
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
    let Range { start, end } = node.span();
    let inside = start + 1..end - 1;
    let outer = margin(text, unit, start);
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
    tree: &Tree,
    node: &Node,
    last: &Part,
    mutations: &[Mutation],
    ancestors: &[Part],
) -> Result<(Vec<data::Edit>, usize)> {
    let items = tree.items(node);
    let Part::Key(_) = last else {
        let at = find(text, tree, node, last).ok_or_else(unclear)?;
        return Ok((delete(text, &node.span(), items, &[at]), 1));
    };
    // Every member of a key that is there twice goes, or an earlier one would return.
    let mut members: HashMap<Cow<str>, Vec<usize>> = HashMap::new();
    for (at, item) in items.iter().enumerate() {
        members.entry(item.key(text)?).or_default().push(at);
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
    Ok((delete(text, &node.span(), items, &gone), done))
}

/// As `find`, with the keys of a large object kept in `places` for the next of many `lookups`.
fn place<'t>(
    text: &'t str,
    tree: &Tree,
    node: &Node,
    part: &Part,
    places: &mut HashMap<u32, HashMap<Cow<'t, str>, usize>>,
    lookups: usize,
) -> Option<usize> {
    if node.kind != Kind::Object {
        return find(text, tree, node, part);
    }
    let Part::Key(key) = part else {
        return find(text, tree, node, part);
    };
    let items = tree.items(node);
    if items.len() < 64 || lookups < 16 {
        return find(text, tree, node, part);
    }
    let keys = places.entry(node.start).or_insert_with(|| {
        let keys = items.iter().enumerate();
        keys.filter_map(|(at, item)| Some((item.key(text).ok()?, at)))
            .collect()
    });
    keys.get(key.as_str()).copied()
}

/// The position of the member or element `part` names, the last one of a key.
fn find(text: &str, tree: &Tree, node: &Node, part: &Part) -> Option<usize> {
    match (node.kind, part) {
        (Kind::Object, Part::Key(key)) => {
            tree.items(node).iter().rposition(|item| item.is(text, key))
        }
        (Kind::Array, Part::Index(index)) => slot(tree.items(node).len(), *index),
        _ => None,
    }
}

/// Whether `after` is valid and reads as `before`, scanned as `old`, with just `mutations`
/// made. Told from the texts, without the values of both. `false` also where that is not
/// simple to tell.
fn only_changed(before: &str, old: &Tree, after: &str, mutations: &[Mutation]) -> bool {
    let changes: Vec<Change> = mutations
        .iter()
        .map(|(path, new)| (path.as_slice(), new.as_ref()))
        .collect();
    serde_json::from_str::<IgnoredAny>(after).is_ok()
        && scan(after)
            .is_ok_and(|new| follows((before, old, &old.root), (after, &new, &new.root), &changes))
}

/// The rest of a path below a container, and what is there afterwards.
type Change<'a> = (&'a [Part], Option<&'a Value>);

fn follows(before: (&str, &Tree, &Node), after: (&str, &Tree, &Node), changes: &[Change]) -> bool {
    let ((old_text, old_tree, old), (new_text, new_tree, new)) = (before, after);
    if old.kind != new.kind {
        return false;
    }
    let mut places = HashMap::new();
    let mut inside: HashMap<usize, Vec<Change>> = HashMap::new();
    let mut added: Vec<(&str, &Value)> = Vec::new();
    let mut gone: HashSet<&str> = HashSet::new();
    for (path, value) in changes {
        let Some((first, rest)) = path.split_first() else {
            return false;
        };
        if let (Part::Key(key), [], None) = (first, rest, value) {
            gone.insert(key);
        }
        let at = place(old_text, old_tree, old, first, &mut places, changes.len());
        match (at, first, value) {
            // The elements after it move, so another index may mean another one.
            (Some(_), Part::Index(_), None) if rest.is_empty() && changes.len() > 1 => {
                return false
            }
            (Some(at), ..) => inside.entry(at).or_default().push((rest, *value)),
            (None, Part::Key(key), Some(value)) if rest.is_empty() => added.push((key, value)),
            _ => return false,
        }
    }
    let reads = |item: &Item, want: &Value| {
        value(new_text, new_tree, &item.value).is_ok_and(|found| data::same(&found, want))
    };
    let mut others = new_tree.items(new).iter();
    for (at, item) in old_tree.items(old).iter().enumerate() {
        let changes = inside.get(&at).map(Vec::as_slice);
        if let Some([([], None)]) = changes {
            continue;
        }
        // One more of a key that is deleted: every one has to go, which the values tell.
        if !gone.is_empty() && item.key(old_text).is_ok_and(|key| gone.contains(&*key)) {
            return false;
        }
        let Some(other) = others.next() else {
            return false;
        };
        let kept = item.raw_key(old_text) == other.raw_key(new_text)
            && match changes {
                None => old_text[item.value.span()] == new_text[other.value.span()],
                Some([([], Some(want))]) => reads(other, want),
                Some(changes) => follows(
                    (old_text, old_tree, &item.value),
                    (new_text, new_tree, &other.value),
                    changes,
                ),
            };
        if !kept {
            return false;
        }
    }
    added.len() == others.len()
        && added
            .iter()
            .zip(others)
            .all(|((key, want), item)| item.is(new_text, key) && reads(item, want))
}

/// The edits that take `gone`, in order, out of the container at `span`.
fn delete(text: &str, span: &Range<usize>, items: &[Item], gone: &[usize]) -> Vec<data::Edit> {
    if gone.len() == items.len() {
        let inside = span.start + 1..span.end - 1;
        let first = items[0].start();
        let last = &items[items.len() - 1];
        let end = last.comma().map_or(last.value.span().end, |c| c + 1);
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
        match item.comma() {
            // With its comma and the space up to what follows.
            Some(comma) if n + 1 < items.len() => {
                let rest = &text[comma + 1..];
                cuts.push(item.start()..comma + 1 + rest.len() - rest.trim_start().len());
            }
            // The last one: its own text and the comma before it.
            comma => {
                let end = comma.map_or(item.value.span().end, |c| c + 1);
                cuts.push(blank(item.start())..end);
                let before = (0..n).rev().find(|n| !all.contains(n));
                if let (Some(comma), None) = (before.and_then(|n| items[n].comma()), comma) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn key(names: &[&str]) -> Vec<Part> {
        names.iter().map(|n| Part::Key((*n).to_owned())).collect()
    }

    fn follows_text(before: &str, after: &str, mutations: &[Mutation]) -> bool {
        only_changed(before, &scan(before).unwrap(), after, mutations)
    }

    #[test]
    fn one_reading_gives_the_value_of_the_exact_one() {
        for text in [
            r#"{"b": [1, -2, 18446744073709551615], "a": {"x": null, "x": true}, "": "\u00e9\ud83d\ude00"}"#,
            "[]",
            " 7 ",
            r#""text""#,
        ] {
            let tree = scan(text).unwrap();
            let exact = value(text, &tree, &tree.root).unwrap();
            assert_eq!(read(text), Some(exact), "{text}");
        }
        // Left to the exact reading, which keeps their text, or to its errors.
        for text in [
            "1.0",
            "-0",
            "[1, 1e5]",
            "18446744073709551616",
            "1e999",
            r#""\ud800""#,
            "[1,]",
            "1 2",
            "",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn members_are_only_those_named() {
        let text = r#"{"a": 1.50, "b\u0031": [2], "c": 3, "a": 1e400}"#;
        let found = members(text, &["b1", "a", "missing"]).unwrap();
        assert_eq!(render(&found, None), r#"{"b1":[2],"a":1e400}"#);
        for text in ["[1]", "{", r#"{"a": 1, "b": "\ud800"}"#, r#"{"a": 1,}"#] {
            assert_eq!(members(text, &["a"]), None, "{text}");
        }
        let many: String = (0..100).map(|n| format!("\"k{n}\": {n}, ")).collect();
        let text = format!("{{{many}\"k7\": \"last\"}}");
        let names: Vec<String> = (0..40).map(|n| format!("k{n}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let found = members(&text, &names).unwrap();
        assert_eq!(found.as_object().unwrap().len(), 40);
        assert_eq!((&found["k7"], &found["k39"]), (&json!("last"), &json!(39)));
    }

    #[test]
    fn an_edit_is_told_from_any_other_change() {
        let before = r#"{"a": {"b": [1, {"c": 2}], "d": 3}, "e": "x"}"#;
        let set = |path: &[&str], value: Value| (key(path), Some(value));
        let edits = [
            set(&["a", "d"], json!(4)),
            set(&["e"], json!([1.5, "y"])),
            set(&["a", "new"], json!({"f": null})),
            set(&["last"], json!("z")),
        ];
        let after = apply(before, &edits).unwrap();
        assert!(follows_text(before, &after, &edits), "{after}");
        let gone = [(key(&["a", "b"]), None), (key(&["e"]), None)];
        let after_gone = apply(before, &gone).unwrap();
        assert!(follows_text(before, &after_gone, &gone), "{after_gone}");
        // One change more, one less, another value, another place, or no JSON at all.
        for wrong in [
            after.replace("\"c\": 2", "\"c\": 5"),
            after.replace("\"c\"", "\"C\""),
            after.replace("1.5", "1.50001"),
            after.replace("\"last\"", "\"lost\""),
            after.replace("\"d\": 4", "\"d\": 3"),
            after.replace("[1, {", "[1, 1, {"),
            after.replace("\"z\"", "\"z\", \"more\": 1"),
            after.replacen('}', "", 1),
            before.to_owned(),
        ] {
            assert_ne!(wrong, after);
            assert!(!follows_text(before, &wrong, &edits), "{wrong}");
        }
        assert!(!follows_text(before, &after_gone, &gone[..1]));
        let twice = [(key(&["a"]), None)];
        assert_eq!(
            apply(r#"{"a":1,"b":3,"a":2}"#, &twice).unwrap(),
            r#"{"b":3}"#
        );
        assert!(!follows_text(r#"{"a":1,"a":2}"#, r#"{"a":1}"#, &twice));
    }

    #[test]
    fn a_jsonc_error_quotes_the_file_as_it_is() {
        for (text, line) in [
            ("{\n  \"id\": 12345678,\n  : 1\n}", "  : 1"),
            ("{\"a\": 12345, : 1}", "{\"a\": 12345, : 1}"),
            (
                "{\"a\": 12345678901234567890123, : 2}",
                "12345678901234567890123, : 2}",
            ),
            (
                "{\"id\": 12345678, \"s\": \"\\x4\"}",
                "12345678, \"s\": \"\\x4\"}",
            ),
        ] {
            let error = parse_jsonc(text).unwrap_err().to_string();
            assert!(error.contains(line), "{error}");
        }
        assert!(parse_jsonc("{a: 12345678901234567890123, /* c */ b: 1.50,}").is_ok());
    }

    #[test]
    fn changes_that_build_on_each_other_are_checked_by_value() {
        let before = r#"{"a": [1, 2, 3], "b": 1}"#;
        let at = |index| vec![Part::Key("a".into()), Part::Index(index)];
        for (edits, want) in [
            (
                vec![(at(0), None), (at(1), None)],
                json!({"a": [2], "b": 1}),
            ),
            (
                vec![
                    (key(&["n"]), Some(json!({}))),
                    (key(&["n", "x"]), Some(json!(1))),
                ],
                json!({"a": [1, 2, 3], "b": 1, "n": {"x": 1}}),
            ),
            (
                vec![(key(&["b"]), Some(json!(2))), (key(&["b"]), Some(json!(3)))],
                json!({"a": [1, 2, 3], "b": 3}),
            ),
        ] {
            let after = apply(before, &edits).unwrap();
            assert!(!follows_text(before, &after, &edits), "{after}");
            assert_eq!(parse(&after).unwrap(), want);
        }
    }
}
