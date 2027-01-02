use crate::{
    data_json, data_toml, data_yaml,
    files::{commit_patched, Document, Patched, Source},
    input,
    paging::Body,
    search::plural,
    Error, Result,
};

use serde_json::Value;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    fs,
    ops::Range,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Key(String),
    /// Zero-based; a negative index counts from the end (`[-1]` is the last element).
    Index(i64),
}

/// One `--set` (`Some(value)`) or `--delete` (`None`) at a path that is never empty; they
/// apply in order.
pub type Mutation = (Vec<Part>, Option<Value>);

const PATH_HELP: &str = "use a.b[0].c or ['key.with.dots']";

fn invalid(path: &str, why: &str) -> Error {
    input(format!("invalid path {path:?}: {why}"))
}

fn wildcard(path: &str) -> Error {
    invalid(
        path,
        &format!("{PATH_HELP}; no wildcards (use --keys to list)"),
    )
}

/// Parses `a.b[0].c`, `[-1]`, `a["key.with.dots"]` and `a['k']`. jq and JSONPath
/// spellings are accepted too: a leading `.` or `$` (`.a.b`, `.[0]`, `$.a`, `$[0]`), and
/// `.`, `$` or an empty path select the root. With `dollar_key`, a leading `$` is the key
/// `$` instead. Wildcards (`[]`, `[*]`, `..`) are refused.
fn parts(path: &str, dollar_key: bool, jq_quotes: bool) -> Result<Vec<Part>> {
    let mut rest = path;
    if let Some(after) = rest.strip_prefix('$').filter(|_| !dollar_key) {
        if after.is_empty() || after.starts_with(['.', '[']) {
            rest = after;
        }
    }
    if rest == "." {
        return Ok(Vec::new());
    }
    if let Some(after) = rest.strip_prefix('.') {
        if after.starts_with('.') {
            return Err(wildcard(path));
        }
        rest = after;
    }
    let bytes = rest.as_bytes();
    let mut result = Vec::new();
    let mut i = 0;
    let skip_spaces = |mut i: usize| {
        while bytes.get(i) == Some(&b' ') {
            i += 1;
        }
        i
    };
    while i < bytes.len() {
        let bracket = bytes[i] == b'[';
        if bracket || (jq_quotes && bytes[i] == b'"') {
            if bracket {
                i = skip_spaces(i + 1);
            }
            if let Some(&quote @ (b'"' | b'\'')) = bytes.get(i) {
                let start = i;
                i += 1;
                loop {
                    match bytes.get(i) {
                        None => return Err(invalid(path, "unclosed quote")),
                        Some(b'\\') => i += 2,
                        Some(&byte) if byte == quote => break,
                        Some(_) => i += 1,
                    }
                }
                let key = if quote == b'"' {
                    serde_json::from_str::<String>(&rest[start..=i])
                        .map_err(|_| invalid(path, "bad escape in quoted key"))?
                } else {
                    let mut key = String::new();
                    let mut chars = rest[start + 1..i].chars();
                    while let Some(c) = chars.next() {
                        key.push(if c == '\\' {
                            chars.next().unwrap_or(c)
                        } else {
                            c
                        });
                    }
                    key
                };
                i += 1;
                if bracket {
                    i = skip_spaces(i);
                    if bytes.get(i) != Some(&b']') {
                        return Err(invalid(path, "expected ] after the quoted key"));
                    }
                    i += 1;
                }
                result.push(Part::Key(key));
            } else {
                let end = rest[i..]
                    .find(']')
                    .map(|n| i + n)
                    .ok_or_else(|| invalid(path, &format!("unclosed [; {PATH_HELP}")))?;
                let text = rest[i..end].trim();
                if text.is_empty() || text == "*" {
                    return Err(wildcard(path));
                }
                let index = text.parse().map_err(|_| {
                    invalid(
                        path,
                        &format!(
                            "index must be an integer like [0] or [-1], or a quoted key like {}",
                            in_brackets(text)
                        ),
                    )
                })?;
                result.push(Part::Index(index));
                i = end + 1;
            }
        } else {
            let start = i;
            while i < bytes.len() && !matches!(bytes[i], b'.' | b'[' | b']') {
                i += 1;
            }
            if i == start {
                return Err(invalid(path, &format!("unexpected ]; {PATH_HELP}")));
            }
            result.push(Part::Key(rest[start..i].into()));
        }
        match bytes.get(i) {
            None | Some(b'[') => {}
            Some(b'.') => {
                i += 1;
                match bytes.get(i) {
                    None => return Err(invalid(path, &format!("ends with a dot; {PATH_HELP}"))),
                    Some(b'.') => return Err(wildcard(path)),
                    // A key follows, or `[` as in jq's `.a.[0]`.
                    _ => {}
                }
            }
            Some(b']') => return Err(invalid(path, &format!("unexpected ]; {PATH_HELP}"))),
            Some(_) => {
                return Err(invalid(
                    path,
                    &format!("expected . or [ before {:?}; {PATH_HELP}", &rest[i..]),
                ))
            }
        }
    }
    Ok(result)
}

/// `path` written back as a path (`a.b[0]`, `a["k.x"]`), for messages.
pub fn show(path: &[Part]) -> String {
    spell(path, |key| {
        format!("[{}]", serde_json::to_string(key).unwrap_or_default())
    })
}

/// `key` as `['key']`, without the `"` that Windows PowerShell 5.1 drops from arguments.
fn in_brackets(key: &str) -> String {
    format!("['{}']", key.replace('\\', r"\\").replace('\'', r"\'"))
}

/// `path` to be typed as an argument. A `.` in front keeps a leading `-` from being read as
/// an option, a key `$` from being the root, and Git Bash from turning `/key` into a Windows
/// path.
fn typed(path: &[Part]) -> String {
    let text = spell(path, in_brackets);
    if let Some(rest) = text.strip_prefix("['$']") {
        format!(".${rest}")
    } else if text.starts_with('-') || (text.contains('/') && !text.starts_with('[')) {
        format!(".{text}")
    } else {
        text
    }
}

/// `argument` in quotes that mean the same in bash, PowerShell 7 and Windows PowerShell
/// 5.1, or `None` when one of them could still change it.
fn shell_quoted(argument: &str) -> Option<String> {
    // PowerShell also takes the curly quotes as quotes. Git Bash rewrites some arguments
    // that hold a `\`, or both a `/` and a `:`.
    let odd = |c: char| {
        c.is_control()
            || matches!(
                c,
                '"' | '\\' | '\u{2018}'..='\u{201e}' | '\u{2028}' | '\u{2029}'
            )
    };
    if argument.contains(odd) || (argument.contains('/') && argument.contains(':')) {
        None
    } else if !argument.contains('\'') {
        Some(format!("'{argument}'"))
    } else if !argument.contains(['$', '`', '!']) {
        Some(format!("\"{argument}\""))
    } else {
        None
    }
}

/// `path` with `quote` for the keys that need it.
fn spell(path: &[Part], quote: impl Fn(&str) -> String) -> String {
    let mut text = String::new();
    for part in path {
        match part {
            Part::Key(key)
                if !key.is_empty()
                    && !key.contains(['.', '[', ']', '='])
                    && !(text.is_empty() && key == "$") =>
            {
                if !text.is_empty() {
                    text.push('.');
                }
                text.push_str(key);
            }
            Part::Key(key) => text.push_str(&quote(key)),
            Part::Index(index) => text.push_str(&format!("[{index}]")),
        }
    }
    text
}

/// The array position `index` names, if the array has it.
pub fn slot(len: usize, index: i64) -> Option<usize> {
    if index >= 0 {
        usize::try_from(index).ok().filter(|&n| n < len)
    } else {
        usize::try_from(index.unsigned_abs())
            .ok()
            .and_then(|back| len.checked_sub(back))
    }
}

fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        _ if data_json::raw_number(value).is_some() => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

#[derive(PartialEq)]
enum MissKind {
    /// The object exists but lacks the key.
    Absent,
    OutOfRange,
    WrongType,
}

/// Why `walk` stopped: the failing part's position and a sentence naming what is there.
struct Miss {
    depth: usize,
    kind: MissKind,
    why: String,
}

fn walk<'a>(mut value: &'a Value, path: &[Part]) -> std::result::Result<&'a Value, Miss> {
    for (depth, part) in path.iter().enumerate() {
        let here = || show(&path[..depth]);
        let subject = || {
            if depth == 0 {
                "root".to_owned()
            } else {
                here()
            }
        };
        let miss = |kind, why| Miss { depth, kind, why };
        value = match (part, value) {
            (Part::Key(key), Value::Object(map)) => match map.get(key) {
                Some(value) => value,
                None => {
                    let place = if depth == 0 {
                        "at root".to_owned()
                    } else {
                        format!("in {}", here())
                    };
                    let mut keys = map.keys().take(8).cloned().collect::<Vec<_>>().join(", ");
                    if map.is_empty() {
                        keys = "none".into();
                    } else if map.len() > 8 {
                        keys += &format!(" (+{} more)", map.len() - 8);
                    }
                    let quoted = serde_json::to_string(key).unwrap_or_default();
                    return Err(miss(
                        MissKind::Absent,
                        format!("no key {quoted} {place}; keys: {keys}"),
                    ));
                }
            },
            (Part::Index(index), Value::Array(items)) => match slot(items.len(), *index) {
                Some(n) => &items[n],
                None => {
                    let count = match items.len() {
                        1 => "1 element".to_owned(),
                        n => format!("{n} elements"),
                    };
                    return Err(miss(
                        MissKind::OutOfRange,
                        format!("{} has {count}, no [{index}]", subject()),
                    ));
                }
            },
            (part, other) => {
                let want = match part {
                    Part::Key(_) => "an object",
                    Part::Index(_) => "an array",
                };
                let mut why = format!("{} is {}, not {want}", subject(), kind(other));
                match (part, other) {
                    (Part::Key(key), Value::Array(_)) if key.parse::<i64>().is_ok() => {
                        why += &format!("; use {}[{key}]", typed(&path[..depth]));
                    }
                    (Part::Index(index), Value::Object(map))
                        if map.contains_key(&index.to_string()) =>
                    {
                        let key = Part::Key(index.to_string());
                        why += &format!("; use {}", typed(&[&path[..depth], &[key]].concat()));
                    }
                    _ => {}
                }
                return Err(miss(MissKind::WrongType, why));
            }
        };
    }
    Ok(value)
}

enum PathUse {
    Query,
    Edit { dollar_key: bool },
}

/// `text` as a path into `value`: a literal root key first, since locale keys hold dots
/// (`settings.title`, `Copy link.`), then a dotted/bracket path. Where the root holds a key
/// `$`, a leading `$` is always that key, whether the rest is found or not, so a path never
/// reads one place and writes another.
fn path_in(value: &Value, text: &str, usage: PathUse) -> Result<Vec<Part>> {
    if value.as_object().is_some_and(|map| map.contains_key(text)) {
        return Ok(vec![Part::Key(text.to_owned())]);
    }
    let dollar_key = match usage {
        PathUse::Query => value.get("$").is_some(),
        PathUse::Edit { dollar_key } => dollar_key,
    };
    let path = parts(text, dollar_key, false);
    // A jq-style quoted field is a read alias only. Existing literal keys (including
    // literal quotes) and bracket selectors always keep their original meaning.
    if text.starts_with('"') || text.contains(".\"") {
        if let Ok(quoted) = parts(text, dollar_key, true) {
            // A missing descendant of an existing quoted key must not switch branches.
            let literal = path.as_ref().is_ok_and(|p| {
                p.iter()
                    .zip(&quoted)
                    .position(|(a, b)| a != b)
                    .is_none_or(|i| walk(value, &p[..=i]).is_ok())
            });
            if !literal {
                if matches!(usage, PathUse::Edit { .. }) {
                    return Err(invalid(
                        text,
                        "use bracket notation for quoted keys in edits and checks",
                    ));
                }
                return Ok(quoted);
            }
        }
    }
    path.map_err(|mut error| {
        // A sentence is meant as a key, as in locale files.
        if value.is_object() && text.contains(' ') {
            error.message += "; no root key has exactly this name";
        }
        error
    })
}

/// The changes that `--set` arguments make: each is `path=value`, or a JSON object whose
/// entries are set as literal root keys (which may hold dots or spaces). Their paths are
/// all resolved in `value`, except that a key `$` one of them sets is there for the later
/// ones, as in separate calls. How a path is read never depends on its own change.
fn assignments(value: &Value, set: &[String]) -> Result<Vec<Mutation>> {
    let mut dollar_key = value.get("$").is_some();
    let mut mutations: Vec<Mutation> = Vec::new();
    for item in set {
        let before = mutations.len();
        if item.trim_start().starts_with('{') {
            if let Ok(Value::Object(entries)) = data_json::parse(item) {
                for (key, value) in entries {
                    mutations.push((vec![Part::Key(key)], Some(value)));
                }
                dollar_key |= mutations[before..]
                    .iter()
                    .any(|(path, _)| matches!(path.first(), Some(Part::Key(key)) if key == "$"));
                continue;
            }
        }
        let (path, text) = split_assignment(item)
            .ok_or_else(|| input("--set expects path=value or a JSON object"))?;
        mutations.push((
            path_in(value, path, PathUse::Edit { dollar_key })?,
            Some(data_json::parse(text).unwrap_or_else(|_| Value::String(text.into()))),
        ));
        dollar_key |= mutations[before..]
            .iter()
            .any(|(path, _)| matches!(path.first(), Some(Part::Key(key)) if key == "$"));
    }
    Ok(mutations)
}

/// One `--expect`: a path, the value it must hold, and for `path=value` the text after `=`,
/// which a string also matches, so `version=1.0` accepts `"1.0"` as well as `1.0`.
type Expectation = (Vec<Part>, Value, Option<String>);

/// The values that `--expect` arguments require, read like `--set`: `path=value`, or a JSON
/// object whose entries are literal root keys.
fn expectations(value: &Value, expect: &[String]) -> Result<Vec<Expectation>> {
    let mut wanted = Vec::new();
    for item in expect {
        if item.trim_start().starts_with('{') {
            if let Ok(Value::Object(entries)) = data_json::parse(item) {
                wanted.extend(
                    entries
                        .into_iter()
                        .map(|(key, value)| (vec![Part::Key(key)], value, None)),
                );
                continue;
            }
        }
        let (path, text) = split_assignment(item)
            .ok_or_else(|| input("--expect expects path=value or a JSON object"))?;
        wanted.push((
            path_in(
                value,
                path,
                PathUse::Edit {
                    dollar_key: value.get("$").is_some(),
                },
            )?,
            data_json::parse(text).unwrap_or_else(|_| Value::String(text.into())),
            Some(text.to_owned()),
        ));
    }
    Ok(wanted)
}

/// One line for each expectation that `value` does not meet: what is there and what was
/// expected. `name` is the file's name.
fn unmet(value: &Value, expected: &[Expectation], name: &str) -> Vec<String> {
    expected
        .iter()
        .filter_map(|(path, want, text)| {
            let found = get(value, path).ok();
            let met = found.is_some_and(|found| {
                same(found, want) || matches!((found, text), (Value::String(s), Some(t)) if s == t)
            });
            let path = match path.as_slice() {
                [Part::Key(key)] => serde_json::to_string(key).unwrap_or_default(),
                _ => show(path),
            };
            (!met).then(|| {
                let found =
                    found.map_or_else(|| "missing".to_owned(), |v| format!("found {}", brief(v)));
                format!("{name} {path}: {found}, expected {}", brief(want))
            })
        })
        .collect()
}

/// `value` as JSON, cut after 120 characters.
fn brief(value: &Value) -> String {
    let text = data_json::render(value, None);
    match text.char_indices().nth(120) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text,
    }
}

/// The error for expectations that were not met; nothing has been written.
fn differ(unmet: &[String], checked: usize) -> Error {
    Error {
        code: 1,
        reason: Some("changed"),
        ..input(format!(
            "{} of {checked} expected value{} differ{}; nothing written\n{}",
            unmet.len(),
            if checked == 1 { "" } else { "s" },
            if unmet.len() == 1 { "s" } else { "" },
            unmet.join("\n")
        ))
    }
}

/// `N values as expected`, for the summary line.
fn as_expected(checked: usize) -> String {
    format!(
        "{checked} value{} as expected",
        if checked == 1 { "" } else { "s" }
    )
}

/// Returns the text with the mutations applied, or the reason it refuses.
type Editor = fn(&str, &[Mutation]) -> Result<String>;

#[derive(Clone, Copy, PartialEq)]
enum Format {
    Json,
    Jsonc,
    Yaml,
    Toml,
}

impl Format {
    fn of(path: &Path) -> Self {
        match path.extension().and_then(|s| s.to_str()) {
            Some("yaml" | "yml") => Self::Yaml,
            Some("toml") => Self::Toml,
            Some("jsonc") => Self::Jsonc,
            _ => Self::Json,
        }
    }

    fn parse(self, text: &str) -> Result<Value> {
        self.parse_with_source(text, true)
    }

    fn parse_with_source(self, text: &str, show_source: bool) -> Result<Value> {
        Ok(match self {
            Self::Yaml => serde_yaml::from_str(text).map_err(|e| {
                parse_diagnostic(
                    &e,
                    "YAML",
                    e.location()
                        .map(|location| (location.line(), location.column())),
                    show_source,
                )
            })?,
            Self::Toml => data_toml::with_stack(|| {
                data_toml::check_depth(text)?;
                let value: toml::Value = toml::from_str(text).map_err(|e: toml::de::Error| {
                    let location = e
                        .span()
                        .and_then(|span| text.get(..span.start))
                        .map(|before| {
                            let line = before.bytes().filter(|&byte| byte == b'\n').count() + 1;
                            let column = before
                                .rsplit('\n')
                                .next()
                                .unwrap_or_default()
                                .chars()
                                .count()
                                + 1;
                            (line, column)
                        });
                    parse_diagnostic(&e, "TOML", location, show_source)
                })?;
                serde_json::to_value(value)
                    .map_err(|e| parse_diagnostic(&e, "TOML", None, show_source))
            })?,
            Self::Jsonc => data_json::parse_jsonc(text).map_err(|e| {
                let json5::Error::Message { location, .. } = &e;
                parse_diagnostic(
                    &e,
                    "JSONC",
                    location
                        .as_ref()
                        .map(|location| (location.line, location.column)),
                    show_source,
                )
            })?,
            Self::Json => data_json::parse(text).map_err(|e| {
                let location = (e.line() > 0).then(|| (e.line(), e.column().max(1)));
                parse_diagnostic(&e, "JSON", location, show_source)
            })?,
        })
    }

    /// The editor that changes only the edited text, or `None` when the whole file is
    /// rendered again (JSONC).
    fn editor(self) -> Option<Editor> {
        match self {
            Self::Json => Some(data_json::apply),
            Self::Yaml => Some(data_yaml::apply),
            Self::Toml => Some(data_toml::apply),
            Self::Jsonc => None,
        }
    }

    /// Whether numbers keep their text (see `data_json`).
    fn json(self) -> bool {
        matches!(self, Self::Json | Self::Jsonc)
    }

    /// Expected values as this format reads them.
    fn expects(self, expected: &mut [Expectation]) {
        if !self.json() {
            for (_, want, _) in expected {
                *want = data_json::plain(want.take());
            }
        }
    }

    /// The changes as this format takes them.
    fn values(self, mutations: &[Mutation]) -> Vec<Mutation> {
        let mut mutations = mutations.to_vec();
        if !self.json() {
            for (_, value) in &mut mutations {
                *value = value.take().map(data_json::plain);
            }
        }
        mutations
    }
}

fn parse_diagnostic(
    error: &impl std::fmt::Display,
    format: &str,
    location: Option<(usize, usize)>,
    show_source: bool,
) -> Error {
    if show_source {
        return input(error.to_string());
    }
    // Parser messages can contain a full source line or a value quoted in the error itself.
    input(match location {
        Some((line, column)) => format!("invalid {format} at line {line}, column {column}"),
        None => format!("invalid {format}"),
    })
}

fn load_value(path: &Path) -> Result<(Value, Format)> {
    let source = Source::load(path)?;
    let format = Format::of(path);
    let value = format.parse(source.text())?;
    Ok((value, format))
}

/// Validate the supplied data files with the same parsers as normal reads.
/// Keep a single document in memory and report every invalid file together.
pub fn check(paths: impl IntoIterator<Item = impl AsRef<Path>>) -> Result<String> {
    let mut count = 0;
    let mut errors = Vec::new();
    for path in paths {
        let path = path.as_ref();
        count += 1;
        let checked = crate::files::with_decoded_text(path, |text| {
            Format::of(path).parse_with_source(text, false).map(|_| ())
        });
        if let Err(error) = checked {
            errors.push(format!(
                "{}: {}",
                crate::files::display(path),
                error.message
            ));
        }
    }
    if errors.is_empty() {
        Ok(format!("checked {}", plural(count, "file")))
    } else {
        Err(crate::failed(format!(
            "checked {}: {} invalid or unreadable\n{}",
            plural(count, "file"),
            errors.len(),
            errors.join("\n")
        )))
    }
}

/// The file to write: behind a link, the file it leads to, so that the link stays.
fn target(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// `load` for a write; `name` is the file's name in errors. Unlike `load_value`, it says in
/// the usual refusal that a YAML file holds several documents. With `only`, the value of a
/// JSON object may lack root keys that are not named there: a large file is then read much
/// faster and without building a full `Value` tree.
fn load_source_for_edit(
    path: &Path,
    name: &str,
    only: Option<&[&str]>,
) -> Result<(Source, Value, Format, Option<data_json::Tree>)> {
    let source = Source::load(path)?;
    let format = Format::of(path);
    if let (Format::Json, Some(only)) = (format, only) {
        if let Some((value, tree)) = data_json::members_with_tree(source.text(), only) {
            return Ok((source, value, format, Some(tree)));
        }
    }
    match format.parse(source.text()) {
        Ok(value) => Ok((source, value, format, None)),
        Err(_) if format == Format::Yaml && data_yaml::several_documents(source.text()) => {
            Err(refusal(name, data_yaml::SEVERAL_DOCUMENTS))
        }
        Err(error) => Err(error),
    }
}

/// Candidate root keys that `--set` or `--expect` arguments can inspect on a JSON object.
/// Returns `None` if any argument could inspect or select the root object itself or an index.
fn candidate_root_keys(set: &[String], expect: &[String]) -> Option<Vec<String>> {
    let mut names = vec!["$".to_owned()];
    for item in set.iter().chain(expect) {
        if item.trim_start().starts_with('{') {
            let Ok(Value::Object(entries)) = data_json::parse(item) else {
                return None;
            };
            names.extend(entries.into_iter().map(|(key, _)| key));
            continue;
        }
        let (path, _) = split_assignment(item)?;
        if path.is_empty() {
            return None;
        }
        names.push(path.to_owned());
        for dollar in [false, true] {
            for quoted in [false, true] {
                if let Ok(parsed) = parts(path, dollar, quoted) {
                    let Some(Part::Key(first)) = parsed.first() else {
                        return None;
                    };
                    names.push(first.clone());
                }
            }
        }
    }
    names.sort_unstable();
    names.dedup();
    Some(names)
}

fn refusal(name: &str, why: &str) -> Error {
    Error {
        reason: Some("refused"),
        ..input(format!("cannot edit {name} safely: {why}; nothing written"))
    }
}

/// Whether two values are equal, telling `1` from `1.0` and `0.0` from `-0.0`. Key order
/// does not count, because the TOML reader does not keep it.
pub fn same(a: &Value, b: &Value) -> bool {
    if let (Some(a), Some(b)) = (data_json::number_text(a), data_json::number_text(b)) {
        return data_json::exact(&a) == data_json::exact(&b);
    }
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b)))
        }
        _ => a == b,
    }
}

/// A byte range and its new text; the range is empty for an insertion.
pub type Edit = (Range<usize>, String);

/// Where the line holding byte `at` starts.
pub fn line_start(text: &str, at: usize) -> usize {
    let before = &text.as_bytes()[..at];
    before
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |n| n + 1)
}

/// Where the line holding byte `at` ends, before its line break.
pub fn line_end(text: &str, at: usize) -> usize {
    let after = &text.as_bytes()[at..];
    after
        .iter()
        .position(|&b| b == b'\n')
        .map_or(text.len(), |n| at + n)
}

/// Deletes every line `ranges` touch. When the last line goes and the file has no final
/// line break, the break before the deleted lines goes instead of the one after them.
pub fn cut_lines(text: &str, mut ranges: Vec<Range<usize>>) -> Vec<Edit> {
    ranges.sort_by_key(|range| range.start);
    let mut cuts: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        let start = line_start(text, range.start);
        let end = (line_end(text, range.end) + 1).min(text.len());
        match cuts.last_mut() {
            Some(last) if start <= last.end => last.end = last.end.max(end),
            _ => cuts.push(start..end),
        }
    }
    if let Some(last) = cuts.last_mut() {
        if last.end == text.len() && !text.ends_with('\n') {
            last.start = last.start.saturating_sub(1);
        }
    }
    cuts.into_iter().map(|cut| (cut, String::new())).collect()
}

/// `text` with every edit applied; the bytes outside the ranges are copied as they are.
pub fn splice(text: &str, mut edits: Vec<Edit>) -> Result<String> {
    let unclear = || input("the position of the edit is unclear");
    edits.sort_by_key(|(range, _)| range.start);
    let capacity = edits
        .iter()
        .try_fold(text.len(), |len, (range, new)| {
            len.checked_sub(range.len())?.checked_add(new.len())
        })
        .unwrap_or(text.len());
    let (mut result, mut at) = (String::with_capacity(capacity), 0);
    // Each untouched part of `text` and where it must be in `result`.
    let mut kept = Vec::new();
    for (range, new) in &edits {
        let before = text.get(at..range.start).ok_or_else(unclear)?;
        text.get(range.clone()).ok_or_else(unclear)?;
        kept.push((result.len(), before));
        result.push_str(before);
        result.push_str(new);
        at = range.end;
    }
    let after = text.get(at..).ok_or_else(unclear)?;
    kept.push((result.len(), after));
    result.push_str(after);
    let untouched = kept
        .iter()
        .all(|(at, part)| result.get(*at..at + part.len()) == Some(*part));
    if !untouched || !result.ends_with(after) {
        return Err(input("text outside the edit would change"));
    }
    Ok(result)
}

/// Which of `wanted` each file has: a literal root key first (locale keys hold dots and
/// spaces), then a `a.b[0]` path. `target` is one file or a directory of data files.
pub fn has(target: &Path, wanted: &[String]) -> Result<String> {
    let files: Vec<_> = if target.is_dir() {
        let mut files: Vec<_> = std::fs::read_dir(target)?
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| matches!(e, "json" | "jsonc" | "yaml" | "yml" | "toml"))
            })
            .collect();
        files.sort();
        files
    } else {
        vec![target.to_path_buf()]
    };
    if files.is_empty() {
        return Err(input(format!(
            "{}: no data files",
            crate::files::display(target)
        )));
    }
    let name = |p: &Path| {
        p.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let mut lines = Vec::new();
    let mut loaded = Vec::new();
    for file in &files {
        match load_value(file) {
            Ok((value, _)) => loaded.push((name(file), Some(value))),
            Err(error) => {
                // An unreadable file (for example one left with merge markers) holds nothing.
                lines.push(format!("{}: unreadable: {}", name(file), error.message));
                loaded.push((name(file), None));
            }
        }
    }
    let mut complete = 0;
    for key in wanted {
        let missing: Vec<&str> = loaded
            .iter()
            .filter(|(_, value)| {
                value.as_ref().is_none_or(|value| {
                    path_in(value, key, PathUse::Query)
                        .and_then(|p| get(value, &p).map(|_| ()))
                        .is_err()
                })
            })
            .map(|(file, _)| file.as_str())
            .collect();
        if missing.is_empty() {
            complete += 1;
            lines.push(format!("{key:?}: all {}", loaded.len()));
        } else {
            lines.push(format!("{key:?}: missing in {}", missing.join(", ")));
        }
    }
    lines.insert(
        0,
        format!(
            "{} × {}: {complete} complete, {} missing somewhere",
            plural(wanted.len(), "key"),
            plural(files.len(), "file"),
            wanted.len() - complete
        ),
    );
    Ok(lines.join("\n"))
}

pub fn get<'a>(value: &'a Value, path: &[Part]) -> Result<&'a Value> {
    walk(value, path).map_err(|miss| input(format!("path not found: {}", miss.why)))
}

/// The container `path` leads to; call only after `walk` found the whole path.
fn parent<'a>(mut value: &'a mut Value, path: &[Part]) -> Result<&'a mut Value> {
    for part in path {
        value = match part {
            Part::Key(key) => value.as_object_mut().and_then(|v| v.get_mut(key)),
            Part::Index(index) => value.as_array_mut().and_then(|items| {
                let n = slot(items.len(), *index)?;
                items.get_mut(n)
            }),
        }
        .ok_or_else(|| input("parent path not found"))?;
    }
    Ok(value)
}

fn keys(value: &Value, prefix: &str, output: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                output.insert(path.clone());
                keys(value, &path, output);
            }
        }
        Value::Array(array) => {
            for (index, value) in array.iter().enumerate() {
                let path = format!("{prefix}[{index}]");
                output.insert(path.clone());
                keys(value, &path, output);
            }
        }
        _ => {}
    }
}

/// Applies one mutation.
pub fn mutate(value: &mut Value, path: &[Part], replacement: Option<Value>) -> Result<()> {
    let (last, ancestors) = path
        .split_last()
        .ok_or_else(|| input("mutation requires a nonempty path"))?;
    if let Err(miss) = walk(value, path) {
        // Only a final object key may be missing, and only when setting it.
        let adding =
            replacement.is_some() && miss.kind == MissKind::Absent && miss.depth == ancestors.len();
        if !adding {
            let message = if miss.depth < ancestors.len() {
                format!("parent path not found: {}", miss.why)
            } else if replacement.is_some() && miss.kind == MissKind::OutOfRange {
                format!(
                    "path not found: {}; --set only replaces existing array elements",
                    miss.why
                )
            } else {
                format!("path not found: {}", miss.why)
            };
            return Err(input(message));
        }
    }
    let target = parent(value, ancestors)?;
    match (last, replacement, target) {
        (Part::Key(key), Some(value), Value::Object(map)) => {
            map.insert(key.clone(), value);
        }
        (Part::Key(key), None, Value::Object(map)) => {
            map.shift_remove(key);
        }
        (Part::Index(index), replacement, Value::Array(items)) => {
            let n = slot(items.len(), *index).ok_or_else(|| input("path not found"))?;
            if let Some(value) = replacement {
                items[n] = value;
            } else {
                items.remove(n);
            }
        }
        _ => return Err(input("path not found: wrong container type")),
    }
    Ok(())
}

/// Applies every mutation to `value` and `source`: JSON, YAML and TOML change only the
/// edited text, JSONC is rendered again in the file's own style (indent and trailing
/// newline). Drops `value` before running the format-preserving text editor so two full
/// representations never stay alive unnecessarily.
struct Applied {
    changes: String,
    edited_text: Option<String>,
    lines: Vec<String>,
    line_count: usize,
}

fn apply_source(
    source: &Source,
    mut value: Value,
    old_tree: Option<data_json::Tree>,
    mutations: &[Mutation],
    format: Format,
    name: &str,
    show_changes: bool,
) -> Result<Applied> {
    let editor = format.editor();
    let (mut added, mut replaced, mut deleted) = (0, 0, 0);
    let mut lines = Vec::new();
    let mut line_count = 0;
    let mutations = &format.values(mutations);
    for (path, replacement) in mutations {
        let old = get(&value, path).ok().cloned();
        match (replacement, old.is_some()) {
            (None, _) => deleted += 1,
            (Some(_), true) => replaced += 1,
            (Some(_), false) => added += 1,
        }
        if show_changes {
            if lines.len() < CHANGES_SHOWN {
                lines.push(changed(path, old.as_ref(), replacement.as_ref()));
            }
            line_count += 1;
        }
        mutate(&mut value, path, replacement.clone())?;
    }
    let changes = if show_changes {
        [
            (added, "added"),
            (replaced, "replaced"),
            (deleted, "deleted"),
        ]
        .iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, what)| format!("{count} {what}"))
        .collect::<Vec<_>>()
        .join(", ")
    } else {
        String::new()
    };
    let before = source.text();
    if let Some(edit) = editor {
        drop(value);
        let text = match format {
            Format::Json => data_json::apply_with_tree(before, old_tree, mutations),
            _ => edit(before, mutations),
        }
        .map_err(|e| refusal(name, &e.message))?;
        if text == before {
            return Ok(Applied {
                changes,
                edited_text: None,
                lines,
                line_count,
            });
        }
        if format == Format::Json {
            return Ok(Applied {
                changes,
                edited_text: Some(text),
                lines,
                line_count,
            });
        }
        if before.contains('\r') || text.contains('\r') {
            return Err(refusal(
                name,
                "it has a bare CR, which not every reader takes as a line break",
            ));
        }
        if source.mixed() || !source.roundtrips_unchanged() {
            return Err(refusal(
                name,
                "it mixes CRLF and LF line endings, so other lines would change",
            ));
        }
        return Ok(Applied {
            changes,
            edited_text: Some(text),
            lines,
            line_count,
        });
    }
    let indent = before.lines().find_map(|line| {
        let whitespace: String = line
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect();
        (!whitespace.is_empty()).then_some(whitespace)
    });
    let newline = before.ends_with('\n');
    let mut rendered = data_json::render(&value, indent.as_deref());
    drop(value);
    if newline {
        rendered.push('\n');
    }
    Ok(Applied {
        changes,
        edited_text: Some(rendered),
        lines,
        line_count,
    })
}

/// Values in a change line are cut after this many characters.
const CHANGE_CHARS: usize = 80;
/// Change lines printed for one call; the rest are counted.
const CHANGES_SHOWN: usize = 20;

/// One change as `path: old -> new`, `path: new (new)` or `path: old (deleted)`, with the
/// values as JSON, cut after `CHANGE_CHARS`.
fn changed(path: &[Part], old: Option<&Value>, new: Option<&Value>) -> String {
    let clip = |value: &Value| {
        let text = data_json::render(value, None);
        match text.char_indices().nth(CHANGE_CHARS) {
            Some((at, _)) => format!("{}…", &text[..at]),
            None => text,
        }
    };
    let path = show(path);
    match (old, new) {
        (Some(old), Some(new)) if same(old, new) => format!("{path}: {} (unchanged)", clip(new)),
        (Some(old), Some(new)) => format!("{path}: {} -> {}", clip(old), clip(new)),
        (None, Some(new)) => format!("{path}: {} (new)", clip(new)),
        (Some(old), None) => format!("{path}: {} (deleted)", clip(old)),
        (None, None) => format!("{path}: (deleted)"),
    }
}

/// The change lines below a summary, indented, at most `CHANGES_SHOWN` of them; `read`
/// is the command that shows the rest.
fn change_lines(lines: &[String], total: usize, read: &str) -> String {
    let mut text: String = lines
        .iter()
        .take(CHANGES_SHOWN)
        .map(|line| format!("\n  {line}"))
        .collect();
    if total > CHANGES_SHOWN {
        text.push_str(&format!(
            "\n  and {} more (read them with {read})",
            total - CHANGES_SHOWN
        ));
    }
    text
}

/// Split outside brackets and quoted keys. Preserve the first-equals fallback for
/// unbalanced literal names such as `a[`, but never split a complete quoted key.
fn split_assignment(item: &str) -> Option<(&str, &str)> {
    let bytes = item.as_bytes();
    let (mut depth, mut quote, mut i) = (0usize, None, 0);
    while i < bytes.len() {
        match (quote, bytes[i]) {
            (Some(_), b'\\') => i += 1,
            (Some(q), byte) if byte == q => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') if depth > 0 => quote = Some(bytes[i]),
            // Do not turn a read-only selector like a."x=y" into an edit of a."x.
            (None, b'"') if i == 0 || bytes[i - 1] == b'.' => quote = Some(b'"'),
            (None, b'[') => depth += 1,
            (None, b']') => depth = depth.saturating_sub(1),
            (None, b'=') if depth == 0 => return Some((&item[..i], &item[i + 1..])),
            (None, _) => {}
        }
        i += 1;
    }
    if depth > 0 || quote.is_some() {
        item.split_once('=')
    } else {
        None
    }
}

/// The `--set`s that create every missing parent that stops `set`, ready to be pasted.
/// `None` unless a trial run of exactly these arguments, and then of all of `set`, works
/// and makes the changes that were meant.
fn hint(file: &Path, bytes: &[u8], set: &[String]) -> Option<String> {
    let document = Document::from_bytes(file, bytes.to_vec()).ok()?;
    let mut value = Format::of(file).parse(&document.text).ok()?;
    let mutations = assignments(&value, set).ok()?;
    // One step for each missing key, because an object with keys would need `"`. A step is
    // taken where it is first needed, so it is there for the rest of `set`.
    let mut steps: Vec<Mutation> = Vec::new();
    for (path, new) in &mutations {
        if mutate(&mut value, path, new.clone()).is_ok() {
            continue;
        }
        let miss = walk(&value, path).err()?;
        if miss.kind != MissKind::Absent {
            return None;
        }
        let mut at = miss.depth;
        while at + 1 < path.len() {
            let (container, indices) = container(&path[at + 1..])?;
            let step = path[..=at].to_vec();
            mutate(&mut value, &step, Some(container.clone())).ok()?;
            steps.push((step, Some(container)));
            at += 1 + indices;
        }
        mutate(&mut value, path, new.clone()).ok()?;
    }
    let arguments = steps
        .iter()
        .map(|(path, new)| Some(format!("{}={}", typed(path), new.as_ref()?)))
        .collect::<Option<Vec<_>>>()?;
    if steps.is_empty() {
        return None;
    }
    let (created, read) = try_set(file, bytes.to_vec(), &arguments)?;
    // A new key `x.y` or `$` can change how a path in `set` is read.
    if read != steps || try_set(file, created, set)?.1 != mutations {
        return None;
    }
    let shown = arguments
        .iter()
        .map(|argument| Some(format!("--set {}", shell_quoted(argument)?)))
        .collect::<Option<Vec<_>>>()?;
    Some(shown.join(" "))
}

/// `file`'s bytes after `set`, without writing them, and the changes `set` makes.
fn try_set(file: &Path, bytes: Vec<u8>, set: &[String]) -> Option<(Vec<u8>, Vec<Mutation>)> {
    let source = Source::from_bytes(file, bytes).ok()?;
    let format = Format::of(file);
    let value = format.parse(source.text()).ok()?;
    let mutations = assignments(&value, set).ok()?;
    let applied = apply_source(&source, value, None, &mutations, format, "", false).ok()?;
    let out = match applied.edited_text {
        Some(text) => {
            let mut doc = Document::from_bytes(file, source.original_bytes().to_vec()).ok()?;
            doc.text = text;
            doc.bytes()
        }
        None => source.original_bytes().to_vec(),
    };
    Some((out, mutations))
}

/// The value a missing key needs so that `path` can be set below it, and how many indices
/// at the start of `path` it covers: arrays that hold those slots, as `--set` only replaces
/// array elements, with `{}` for the key after them. `None` when an array would be long.
fn container(path: &[Part]) -> Option<(Value, usize)> {
    let slots: Vec<i64> = path
        .iter()
        .map_while(|part| match part {
            Part::Index(index) => Some(*index),
            Part::Key(_) => None,
        })
        .collect();
    let mut value = if slots.len() < path.len() {
        Value::Object(Default::default())
    } else {
        Value::Null
    };
    for &index in slots.iter().rev() {
        let len = if index >= 0 {
            usize::try_from(index).ok()?.checked_add(1)?
        } else {
            usize::try_from(index.unsigned_abs()).ok()?
        };
        if len > 16 {
            return None;
        }
        let mut items = vec![Value::Null; len];
        items[slot(len, index)?] = value;
        value = Value::Array(items);
    }
    Some((value, slots.len()))
}

pub fn run(
    file: &Path,
    query: Option<&str>,
    list_keys: bool,
    set: &[String],
    delete: &[String],
    expect: &[String],
    missing: Option<&Path>,
) -> Result<String> {
    let editing = !set.is_empty() || !delete.is_empty();
    let name = crate::files::display(file);
    if editing || !expect.is_empty() {
        let candidate_owned = (delete.is_empty() && Format::of(file) == Format::Json)
            .then(|| candidate_root_keys(set, expect))
            .flatten();
        let candidate_refs: Option<Vec<&str>> = candidate_owned
            .as_ref()
            .map(|keys| keys.iter().map(String::as_str).collect());
        let (source, mut value, format, mut old_tree) =
            load_source_for_edit(file, &name, candidate_refs.as_deref())?;
        let partial = old_tree.is_some();

        // Checked against the file as read, before any change.
        let mut checked = None;
        if !expect.is_empty() {
            let expected = match expectations(&value, expect) {
                Ok(expected) => expected,
                Err(_) if partial => {
                    value = format.parse(source.text())?;
                    old_tree = None;
                    expectations(&value, expect)?
                }
                Err(error) => return Err(error),
            };
            let mut expected = expected;
            format.expects(&mut expected);
            let unmet = unmet(&value, &expected, &name);
            if !unmet.is_empty() {
                return Err(differ(&unmet, expected.len()));
            }
            if !editing {
                return Ok(format!("checked {name}: {}", as_expected(expected.len())));
            }
            checked = Some(as_expected(expected.len()));
        }
        // All mutations apply, or none.
        let try_apply = |value: Value, old_tree: Option<data_json::Tree>| -> Result<Applied> {
            let mut mutations = assignments(&value, set)?;
            for path in delete {
                let dollar_key = value.get("$").is_some();
                mutations.push((path_in(&value, path, PathUse::Edit { dollar_key })?, None));
            }
            apply_source(&source, value, old_tree, &mutations, format, &name, true)
        };
        let applied = match try_apply(value, old_tree) {
            Ok(applied) => Ok(applied),
            Err(_) if partial => {
                let full_value = format.parse(source.text())?;
                try_apply(full_value, None)
            }
            Err(error) => Err(error),
        };
        let Applied {
            changes,
            edited_text,
            lines,
            line_count,
        } = applied.map_err(|mut error| {
            if let Some(hint) = hint(file, source.original_bytes(), set) {
                error.message += &format!("; create it first with {hint}");
            }
            error
        })?;
        if let Some(edited_text) = edited_text {
            let patched = source.into_patched(edited_text);
            commit_patched(&BTreeMap::from([(target(file), patched)]))?;
        }
        let lines = change_lines(&lines, line_count, &format!("bykit json {name}"));
        return Ok(match checked {
            Some(checked) => format!("updated {name}: {changes} ({checked}){lines}"),
            None => format!("updated {name}: {changes}{lines}"),
        });
    }

    let (value, _) = load_value(file)?;
    if let Some(other) = missing {
        let (other, _) = load_value(other)?;
        let (mut left, mut right) = (BTreeSet::new(), BTreeSet::new());
        keys(&value, "", &mut left);
        keys(&other, "", &mut right);
        return Ok(left
            .difference(&right)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n"));
    }
    let value = get(
        &value,
        &path_in(&value, query.unwrap_or(""), PathUse::Query)?,
    )?;
    if list_keys {
        return match value {
            Value::Object(map) => Ok(map.keys().cloned().collect::<Vec<_>>().join("\n")),
            Value::Array(array) => Ok((0..array.len())
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join("\n")),
            _ => Err(input("--keys requires an object or array")),
        };
    }
    Ok(data_json::render(value, Some("  ")))
}

/// Leaf keys (strings, numbers, arrays) under `prefix`; objects are walked, not listed.
fn leaf_keys(value: &Value, prefix: &str, output: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                leaf_keys(value, &path, output);
            }
        }
        _ if !prefix.is_empty() => output.push(prefix.to_owned()),
        _ => {}
    }
}

/// Leaf keys of `file` that no file under `paths` holds as a quoted literal (`"key"`,
/// `'key'` or `` `key` ``). Files in the locale file's own directory are skipped, since the
/// other locales hold every key too. Keys built at runtime cannot be seen and show as unused.
/// The result is partial when something could not be read: a key can be used there.
pub fn unused(file: &Path, paths: &[PathBuf]) -> Result<Body> {
    let (value, _) = load_value(file)?;
    let mut leaves = Vec::new();
    leaf_keys(&value, "", &mut leaves);
    let locale_dir = fs::canonicalize(file)?.parent().map(Path::to_path_buf);
    // Each key as written raw and as escaped inside a JS/JSON string (`\"`, `\n`, `\'`).
    let mut patterns: Vec<String> = Vec::new();
    let mut owners: Vec<usize> = Vec::new();
    for (index, key) in leaves.iter().enumerate() {
        let json = serde_json::to_string(key)?;
        let mut variants = vec![
            key.clone(),
            json[1..json.len() - 1].to_owned(),
            key.replace('\\', "\\\\").replace('\'', "\\'"),
        ];
        variants.sort();
        variants.dedup();
        for variant in variants {
            patterns.push(variant);
            owners.push(index);
        }
    }
    let matcher = aho_corasick::AhoCorasick::new(&patterns).map_err(|e| input(e.to_string()))?;
    let mut used = vec![false; leaves.len()];
    let quote = |byte: Option<&u8>| matches!(byte, Some(b'"' | b'\'' | b'`'));
    let mut scanned = 0usize;
    let (sources, mut skipped) = crate::search::walk_and_skip(paths)?;
    for source in sources {
        let parent = fs::canonicalize(&source)
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        if parent.is_some() && parent == locale_dir {
            continue;
        }
        let bytes = match fs::read(&source) {
            Ok(bytes) => bytes,
            Err(e) => {
                skipped.add_path(&source, e);
                continue;
            }
        };
        if bytes.contains(&0) {
            continue;
        }
        scanned += 1;
        for found in matcher.find_overlapping_iter(&bytes) {
            let before = found.start().checked_sub(1).and_then(|i| bytes.get(i));
            if quote(before) && quote(bytes.get(found.end())) {
                used[owners[found.pattern().as_usize()]] = true;
            }
        }
    }
    let unused: Vec<&str> = leaves
        .iter()
        .zip(&used)
        .filter(|(_, used)| !**used)
        .map(|(key, _)| key.as_str())
        .collect();
    let mut text = format!(
        "{} of {} unused in {} (only quoted literals count; keys built at runtime show as unused)",
        unused.len(),
        plural(leaves.len(), "key"),
        plural(scanned, "file")
    );
    let partial = skipped.note();
    if let Some(note) = &partial {
        // Also under `--all`, which has no footer: someone may delete these keys.
        text = format!("incomplete, keys may be used in what was skipped ({note})\n{text}");
    }
    for key in unused {
        text.push('\n');
        text.push_str(key);
    }
    Ok(Body {
        text,
        partial,
        ..Default::default()
    })
}

/// Which file a path leads to. Every spelling, link, junction and hard link has the same
/// id. The real path, which hard links do not share, is for file systems without ids.
struct Identity {
    id: Option<(u64, u64)>,
    path: PathBuf,
}

impl Identity {
    fn of(path: &Path) -> Self {
        Self {
            id: file_id(path),
            path: fs::canonicalize(path).unwrap_or_else(|_| path.to_owned()),
        }
    }

    fn same(&self, other: &Self) -> bool {
        (self.id.is_some() && self.id == other.id) || self.path == other.path
    }
}

/// Device and inode, links followed.
#[cfg(unix)]
fn file_id(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(path).ok().map(|m| (m.dev(), m.ino()))
}

/// As above: volume serial number and file index.
#[cfg(windows)]
fn file_id(path: &Path) -> Option<(u64, u64)> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };
    // No access rights are needed to ask for the id.
    let file = fs::OpenOptions::new().access_mode(0).open(path).ok()?;
    // SAFETY: the handle is live; the struct is an output buffer of plain integers, read
    // only after a successful call.
    let info = unsafe {
        let mut info: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
        if GetFileInformationByHandle(file.as_raw_handle(), &mut info) == 0 {
            return None;
        }
        info
    };
    let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    // File systems without ids return one of these two for every file.
    (index != 0 && index != u64::MAX).then_some((u64::from(info.dwVolumeSerialNumber), index))
}

/// One call, many files: `plan` is `{"de.json": {"Key": "text"}, ...}` (or `-` to read it
/// from stdin) with file names relative to the directory `dir`. Each entry's keys are
/// literal root keys, as in a JSON-object `--set`. Every file is validated and rendered
/// before any is written, and the writes roll back together. A file that is named twice
/// is refused, because only the changes of one entry would be kept.
pub fn set_each(
    dir: &Path,
    plan: &str,
    expect: Option<&str>,
    invocation: &mut crate::governance::Invocation,
) -> Result<String> {
    if plan == "-" && expect == Some("-") {
        return Err(input("--set-each and --expect-each cannot both read stdin"));
    }
    let files = read_plan(plan, "--set-each")?;
    if !dir.is_dir() {
        return Err(input(
            "--set-each needs a directory to resolve file names in",
        ));
    }
    let mut expected: Vec<(String, Vec<Expectation>)> = Vec::new();
    for (name, entries) in expect
        .map(|e| read_plan(e, "--expect-each"))
        .transpose()?
        .unwrap_or_default()
    {
        inside(dir, &name)?;
        let Value::Object(entries) = entries else {
            return Err(input(format!(
                "{name}: expected an object of keys to values"
            )));
        };
        let wanted = entries
            .into_iter()
            .map(|(key, value)| (vec![Part::Key(key)], value, None));
        expected.push((name, wanted.collect()));
    }
    let mut named: Vec<(&str, Identity)> = Vec::new();
    let paths = files
        .iter()
        .map(|(name, _)| dir.join(name))
        .collect::<Vec<_>>();
    invocation.check_paths(paths.iter().map(PathBuf::as_path))?;
    for (name, _) in &files {
        let relative = inside(dir, name)?;
        let identity = Identity::of(&dir.join(relative));
        if let Some((other, _)) = named.iter().find(|(_, other)| other.same(&identity)) {
            return Err(input(format!(
                "--set-each names one file twice: {other:?} and {name:?}; nothing written"
            )));
        }
        named.push((name, identity));
    }
    let (mut documents, mut totals) = (BTreeMap::<PathBuf, Patched>::new(), [0usize; 3]);
    let (mut checked, mut misses) = (0, Vec::new());
    let count = files.len();
    for (name, entries) in files {
        let Value::Object(entries) = entries else {
            return Err(input(format!(
                "{name}: expected an object of keys to values"
            )));
        };
        let path = dir.join(&name);
        let wanted = expected.iter().position(|(other, _)| *other == name);
        let mut wanted = wanted.map_or_else(Vec::new, |at| expected.remove(at).1);
        let mut named: Vec<&str> = entries.keys().map(String::as_str).collect();
        for (path, ..) in &wanted {
            if let [Part::Key(key)] = path.as_slice() {
                named.push(key);
            }
        }
        let (source, value, format, old_tree) = load_source_for_edit(&path, &name, Some(&named))?;
        drop(named);
        // Checked against the file as read, before its changes.
        if !wanted.is_empty() {
            format.expects(&mut wanted);
            checked += wanted.len();
            misses.extend(unmet(&value, &wanted, &name));
        }
        let mutations = entries
            .into_iter()
            .map(|(key, value)| (vec![Part::Key(key)], Some(value)))
            .collect::<Vec<_>>();
        for (path, _) in &mutations {
            totals[usize::from(get(&value, path).is_ok())] += 1;
        }
        let applied = apply_source(&source, value, old_tree, &mutations, format, &name, false)?;
        if let Some(edited_text) = applied.edited_text {
            documents.insert(target(&path), source.into_patched(edited_text));
        }
    }
    // Files that are only checked.
    for (name, mut wanted) in expected {
        let (value, format) = load_value(&dir.join(&name))?;
        format.expects(&mut wanted);
        checked += wanted.len();
        misses.extend(unmet(&value, &wanted, &name));
    }
    if !misses.is_empty() {
        return Err(differ(&misses, checked));
    }
    if count == 0 {
        return Ok(match expect {
            Some(_) => format!("0 files ({})", as_expected(checked)),
            None => "0 files".to_owned(),
        });
    }
    invocation.check_paths(documents.keys().map(PathBuf::as_path))?;
    commit_patched(&documents)?;
    let [added, replaced, _] = totals;
    let mut changes = [(added, "added"), (replaced, "replaced")]
        .iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, what)| format!("{count} {what}"))
        .collect::<Vec<_>>()
        .join(", ");
    if expect.is_some() {
        let note = format!("({})", as_expected(checked));
        if changes.is_empty() {
            changes = note;
        } else {
            changes.push(' ');
            changes.push_str(&note);
        }
    }
    Ok(format!(
        "updated {count} file{}: {changes}",
        if count == 1 { "" } else { "s" }
    ))
}

/// A plan of `{"file": {...}, ...}` given to `flag`, or read from stdin for `-`; entries keep
/// their order.
fn read_plan(plan: &str, flag: &str) -> Result<Vec<(String, Value)>> {
    let text: Cow<'_, str> = if plan == "-" {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)?;
        Cow::Owned(text)
    } else {
        Cow::Borrowed(plan)
    };
    let invalid = |e| input(format!("{flag} expects a JSON object: {e}"));
    serde_json::from_str::<serde::de::IgnoredAny>(&text).map_err(invalid)?;
    let half = |start| memchr::memmem::find(text.as_bytes(), start).is_some();
    if half(b"\\u") && (half(b"\\ud") || half(b"\\uD")) {
        data_json::parse(&text).map_err(invalid)?;
    }
    if !text.trim_start().starts_with('{') {
        return Err(input(format!(
            r#"{flag} expects {{"file.json": {{"Key": "value"}}, ...}}"#
        )));
    }
    // Unlike the map, the entries keep a file that is named twice.
    data_json::entries(&text)
}

/// `name` as a path below `dir`: no `..`, root or drive.
fn inside<'a>(dir: &Path, name: &'a str) -> Result<&'a Path> {
    let relative = Path::new(name);
    if relative
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)))
    {
        Ok(relative)
    } else {
        Err(input(format!(
            "{name}: must be a path inside {}",
            dir.display()
        )))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    /// A small deterministic generator for the writers' tests.
    pub struct Random(pub u64);

    impl Random {
        pub fn below(&mut self, limit: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % limit.max(1) as u64) as usize
        }

        /// A set, add or delete somewhere in `value`.
        pub fn mutation(&mut self, value: &Value) -> Mutation {
            let (mut path, mut here) = (Vec::new(), value);
            loop {
                let part = match here {
                    Value::Object(map) if !map.is_empty() => {
                        let n = self.below(map.len());
                        Part::Key(map.keys().nth(n).unwrap().clone())
                    }
                    Value::Array(items) if !items.is_empty() => {
                        let len = items.len() as i64;
                        Part::Index(self.below(2 * items.len()) as i64 - len)
                    }
                    _ => break,
                };
                here = get(here, std::slice::from_ref(&part)).unwrap();
                path.push(part);
                if self.below(4) == 0 {
                    break;
                }
            }
            if here.is_object() && self.below(2) == 0 {
                path.push(Part::Key(format!("new {}", self.below(3))));
            } else if self.below(3) == 0 && !path.is_empty() {
                return (path, None);
            }
            let values = [
                json!("metin: 😀"),
                json!("plain"),
                json!(12),
                json!(1.5),
                json!(true),
                json!({}),
                json!([]),
                json!("a\n'b' \"c\""),
            ];
            let n = self.below(values.len());
            (path, Some(values[n].clone()))
        }
    }

    #[test]
    fn splice_copies_everything_outside_the_ranges() {
        let text = "ağb😀c";
        let edits = vec![(8..9, "X".to_owned()), (1..3, String::new())];
        assert_eq!(splice(text, edits).unwrap(), "ab😀X");
        // Overlapping, outside the text, or in the middle of a char.
        for ranges in [vec![0..3, 1..4], vec![0..1, 3..99], vec![0..1, 2..3]] {
            let edits = ranges.into_iter().map(|range| (range, String::new()));
            assert!(splice(text, edits.collect()).is_err());
        }
    }

    #[test]
    fn cut_lines_keeps_a_missing_final_line_break() {
        let cut =
            |text: &str, ranges: Vec<Range<usize>>| splice(text, cut_lines(text, ranges)).unwrap();
        assert_eq!(cut("a\nb\nc\n", std::iter::once(2..3).collect()), "a\nc\n");
        assert_eq!(cut("a\nb\nc\n", std::iter::once(4..5).collect()), "a\nb\n");
        assert_eq!(cut("a\nb\nc", std::iter::once(4..5).collect()), "a\nb");
        assert_eq!(cut("a\nb\nc", vec![4..5, 2..3]), "a");
        assert_eq!(cut("a\nb\nc", vec![0..1, 4..5]), "b");
        assert_eq!(cut("a", std::iter::once(0..1).collect()), "");
    }

    #[test]
    fn same_tells_number_types_apart_but_not_key_order() {
        assert!(same(&json!({"a": 1, "b": [2]}), &json!({"b": [2], "a": 1})));
        for (a, b) in [
            (json!(1), json!(1.0)),
            (json!(0.0), json!(-0.0)),
            (json!("1"), json!(1)),
            (json!({"a": null}), json!({})),
            (json!([1, 2]), json!([2, 1])),
        ] {
            assert!(!same(&a, &b), "{a} {b}");
        }
    }

    #[test]
    fn partial_root_edit_matches_full_semantics_and_errors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.json");
        let initial = "{\n  \"alpha\": 1,\n  \"a.b\": \"dotted\",\n  \"nested\": { \"x\": 10 },\n  \"omega\": 99\n}\n";
        fs::write(&path, initial).unwrap();

        // Root-level expectation `.={}` must not match a partial empty map.
        let err = run(&path, None, false, &[], &[], &[".={}".to_owned()], None).unwrap_err();
        assert!(err.message.contains("expected value"), "{}", err.message);

        // Literal dotted root key wins over dotted path traversal.
        run(
            &path,
            None,
            false,
            &["a.b=updated".to_owned(), "nested.x=20".to_owned()],
            &[],
            &["alpha=1".to_owned()],
            None,
        )
        .unwrap();
        let after = fs::read_to_string(&path).unwrap();
        assert_eq!(
            after,
            "{\n  \"alpha\": 1,\n  \"a.b\": \"updated\",\n  \"nested\": { \"x\": 20 },\n  \"omega\": 99\n}\n"
        );

        // Setting a root `$` key makes subsequent `$.child` mutations target that `$` object.
        run(
            &path,
            None,
            false,
            &[r#"{"$": {"k": 1}}"#.to_owned(), "$.k=2".to_owned()],
            &[],
            &[],
            None,
        )
        .unwrap();
        let parsed: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(parsed["$"]["k"], json!(2));
        assert_eq!(parsed["omega"], json!(99));

        // Missing root parent still reports full root sibling keys and creation hint.
        let err = run(
            &path,
            None,
            false,
            &["missing_parent.child=1".to_owned()],
            &[],
            &[],
            None,
        )
        .unwrap_err();
        assert!(err.message.contains("alpha"), "{}", err.message);
        assert!(
            err.message.contains("create it first with --set"),
            "{}",
            err.message
        );
    }
}
