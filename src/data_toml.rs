//! Format-preserving TOML writes: text splices at positions from `toml_edit`.
//!
//! `toml_edit` only parses here. Its printer moves comments (one after an array element
//! belongs to the next element) and regroups dotted keys, so the text is edited directly
//! and everything outside the edited ranges stays as it is. `apply` reads its result back
//! with the `toml` crate before returning it.
use crate::{
    data::{self, cut_lines, line_end, line_start, same, show, slot, Edit, Mutation, Part},
    input, Result,
};
use serde_json::Value as Json;
use std::ops::Range;
use toml::Value as Toml;
use toml_edit::{ArrayOfTables, ImDocument, Item, Table, Value};

/// The only key of the object that the reader returns for a date or time.
const DATETIME: &str = "$__toml_private_datetime";

/// Far more than real files need. The parser limits brackets and the parts of one key, but
/// not both together with table headers.
const MAX_DEPTH: usize = 100;

/// Runs `work`, which reads, changes or drops TOML values. All of that is recursive, and in
/// a debug build one level can take so much stack that the main thread has too little.
pub fn with_stack<T: Send>(work: impl FnOnce() -> Result<T> + Send) -> Result<T> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(32 << 20)
            .spawn_scoped(scope, work)?
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

/// Refuses `text` when it is nested too deep to be read. Call it before every parse.
pub fn check_depth(text: &str) -> Result<()> {
    if too_deep(text.as_bytes()) {
        let message = format!("TOML is nested more than {MAX_DEPTH} levels deep");
        return Err(input(message));
    }
    Ok(())
}

/// Counts keys, arrays and inline tables without a parser. Each key of a table header counts
/// twice, because it can stand for an array of tables. For invalid TOML, only the part up to
/// the first error has to be counted correctly: the parser stops there.
fn too_deep(text: &[u8]) -> bool {
    // The levels of the current table, and those at this place.
    let (mut table, mut level) = (0, 1);
    // For each open bracket, whether it is a `{`, and the levels inside it.
    let mut open: Vec<(bool, usize)> = Vec::new();
    // Whether this is a key or a table header, not a value, and whether it is a header.
    let (mut key, mut header) = (true, false);
    let mut at = 0;
    while let Some(&byte) = text.get(at) {
        at += 1;
        match byte {
            b'"' | b'\'' => at = string_end(text, at - 1),
            b'#' => {
                while text.get(at).is_some_and(|&byte| byte != b'\n') {
                    at += 1;
                }
            }
            b'\n' if open.is_empty() => {
                if header {
                    table = level;
                }
                level = table + 1;
                (key, header) = (true, false);
            }
            b'[' if key && open.is_empty() => {
                level = 2;
                header = true;
            }
            b'[' | b'{' => {
                level += 1;
                key = byte == b'{';
                open.push((key, level));
                level += usize::from(key);
            }
            b']' | b'}' => {
                if let Some((_, inside)) = open.pop() {
                    level = inside - 1;
                    key = false;
                }
            }
            b',' => {
                if let Some(&(inline, inside)) = open.last() {
                    level = inside + usize::from(inline);
                    key = inline;
                }
            }
            b'.' if key => level += if header { 2 } else { 1 },
            b'=' if !header => key = false,
            _ => {}
        }
        if level > MAX_DEPTH {
            return true;
        }
    }
    false
}

/// Where the string that starts at `start` ends, or the line when it is not closed there.
fn string_end(text: &[u8], start: usize) -> usize {
    let quote = text[start];
    let long = text[start..].starts_with(&[quote; 3]);
    let mut at = start + if long { 3 } else { 1 };
    while let Some(&byte) = text.get(at) {
        if byte == b'\\' && quote == b'"' {
            at += 2;
            continue;
        }
        if byte == b'\n' && !long {
            return at;
        }
        if byte == quote && !long {
            return at + 1;
        }
        if byte == quote && text[at..].starts_with(&[quote; 3]) {
            // Up to two quotes can come right before the three that close it.
            let more = text[at + 3..].iter().take(2);
            return at + 3 + more.take_while(|&&byte| byte == quote).count();
        }
        at += 1;
    }
    at
}

/// `text` with `mutations` applied in order. `text` is `Document::text`: LF line endings
/// and no BOM; `Document::bytes` restores the file's own style. An error's message is the
/// reason the edit is refused.
pub fn apply(text: &str, mutations: &[Mutation]) -> Result<String> {
    with_stack(|| apply_all(text, mutations))
}

fn apply_all(text: &str, mutations: &[Mutation]) -> Result<String> {
    // The JSON value is what bykit shows. The TOML value also tells `inf` and `nan` apart,
    // which are both null in JSON.
    let mut value = read(text)?;
    let mut json = serde_json::to_value(&value)?;
    let mut text = std::borrow::Cow::Borrowed(text);
    let mut changed = false;
    for (path, new) in mutations {
        let inside =
            (0..path.len()).find(|&n| matches!(at(&value, &path[..n]), Some(Toml::Datetime(_))));
        if let Some(depth) = inside {
            return Err(input(format!("{} is a date or time", show(&path[..depth]))));
        }
        let old = at(&value, path);
        let new = match new {
            Some(json) => Some(New {
                json,
                toml: convert(json, old, &show(path))?,
            }),
            None => None,
        };
        if let (Some(old), Some(new)) = (old, &new) {
            if same_toml(old, &new.toml) {
                continue;
            }
        }
        check_depth(&text)?;
        let document = ImDocument::parse(text.as_ref()).map_err(|e| input(e.message()))?;
        let edits = edit(&text, document.as_table(), path, new.as_ref())?;
        drop(document);
        text = std::borrow::Cow::Owned(data::splice(&text, edits)?);
        changed = true;
        let new = new.map(|new| new.toml);
        let shown = new.as_ref().map(serde_json::to_value).transpose()?;
        data::mutate(&mut json, path, shown)?;
        put(&mut value, path, new)?;
    }
    if changed {
        let after =
            read(&text).map_err(|e| input(format!("the result would not parse: {}", e.message)))?;
        let toml_ok = same_toml(&after, &value);
        drop(value);
        if !toml_ok || !same(&serde_json::to_value(&after)?, &json) {
            return Err(input("the result would not read back as the new value"));
        }
    }
    Ok(text.into_owned())
}

fn read(text: &str) -> Result<Toml> {
    check_depth(text)?;
    toml::from_str(text).map_err(|e| input(e.message()))
}

/// The value to write, as given and as TOML. `toml` does not keep the order of keys.
struct New<'a> {
    json: &'a Json,
    toml: Toml,
}

fn at<'a>(value: &'a Toml, path: &[Part]) -> Option<&'a Toml> {
    path.iter().try_fold(value, |value, part| match part {
        Part::Key(key) => value.as_table()?.get(key),
        Part::Index(index) => {
            let items = value.as_array()?;
            items.get(slot(items.len(), *index)?)
        }
    })
}

/// `data::mutate` for a TOML value.
fn put(value: &mut Toml, path: &[Part], new: Option<Toml>) -> Result<()> {
    let missing = || input("the path does not exist");
    let (last, parents) = path.split_last().ok_or_else(missing)?;
    let parent = parents.iter().try_fold(value, |value, part| match part {
        Part::Key(key) => value.as_table_mut()?.get_mut(key),
        Part::Index(index) => {
            let items = value.as_array_mut()?;
            let n = slot(items.len(), *index)?;
            items.get_mut(n)
        }
    });
    match (last, parent.ok_or_else(missing)?, new) {
        (Part::Key(key), Toml::Table(table), Some(new)) => {
            table.insert(key.clone(), new);
        }
        (Part::Key(key), Toml::Table(table), None) => {
            table.remove(key).ok_or_else(missing)?;
        }
        (Part::Index(index), Toml::Array(items), new) => {
            let n = slot(items.len(), *index).ok_or_else(missing)?;
            match new {
                Some(new) => items[n] = new,
                None => drop(items.remove(n)),
            }
        }
        _ => return Err(missing()),
    }
    Ok(())
}

/// Equality that tells `0.0` from `-0.0` and lets `nan` equal itself.
fn same_toml(a: &Toml, b: &Toml) -> bool {
    match (a, b) {
        (Toml::Float(a), Toml::Float(b)) => a.to_bits() == b.to_bits(),
        (Toml::Array(a), Toml::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_toml(a, b))
        }
        (Toml::Table(a), Toml::Table(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| same_toml(a, b)))
        }
        _ => a == b,
    }
}

/// `json` as TOML, to replace `old` or to be new at `target`. A date or time is only
/// written over another one, or when given the way the reader shows it.
fn convert(json: &Json, old: Option<&Toml>, target: &str) -> Result<Toml> {
    let date = match json {
        Json::String(text) if matches!(old, Some(Toml::Datetime(_))) => Some(text),
        Json::Object(map) if map.contains_key(DATETIME) => match (map.get(DATETIME), map.len()) {
            (Some(Json::String(text)), 1) => Some(text),
            _ => {
                return Err(input(format!(
                    "{target}: {DATETIME} can only be the one key of a date or time"
                )))
            }
        },
        _ => None,
    };
    if let Some(date) = date.and_then(|text| text.parse().ok()) {
        return Ok(Toml::Datetime(date));
    }
    if date.is_some() || matches!(old, Some(Toml::Datetime(_))) {
        return Err(input(format!(
            "{target} is a date or time; only another one can replace it, such as 2024-01-31 or 2024-01-31T10:00:00Z"
        )));
    }
    Ok(match json {
        Json::Null => return Err(input(format!("{target}: TOML has no null"))),
        Json::Bool(value) => Toml::Boolean(*value),
        Json::Number(number) => match (number.as_i64(), number.as_f64()) {
            (Some(number), _) => Toml::Integer(number),
            (None, Some(float)) if number.is_f64() => Toml::Float(float),
            _ => {
                return Err(input(format!(
                    "{target}: {number} is too large for a TOML integer"
                )))
            }
        },
        Json::String(text) => Toml::String(text.clone()),
        Json::Array(items) => Toml::Array(
            items
                .iter()
                .map(|item| convert(item, None, target))
                .collect::<Result<_>>()?,
        ),
        Json::Object(map) => Toml::Table(
            map.iter()
                .map(|(key, value)| Ok((key.clone(), convert(value, None, target)?)))
                .collect::<Result<_>>()?,
        ),
    })
}

#[derive(Clone, Copy)]
enum Node<'a> {
    Table(&'a Table),
    Tables(&'a ArrayOfTables),
    Value(&'a Value),
}

impl<'a> Node<'a> {
    fn of(item: &'a Item) -> Option<Self> {
        match item {
            Item::None => None,
            Item::Value(value) => Some(Self::Value(value)),
            Item::Table(table) => Some(Self::Table(table)),
            Item::ArrayOfTables(tables) => Some(Self::Tables(tables)),
        }
    }

    fn child(self, part: &Part) -> Option<Self> {
        match (part, self) {
            (Part::Key(key), Self::Table(table)) => Self::of(table.get(key)?),
            (Part::Key(key), Self::Value(Value::InlineTable(table))) => {
                table.get(key).map(Self::Value)
            }
            (Part::Index(index), Self::Value(Value::Array(items))) => {
                items.get(slot(items.len(), *index)?).map(Self::Value)
            }
            (Part::Index(index), Self::Tables(tables)) => {
                tables.get(slot(tables.len(), *index)?).map(Self::Table)
            }
            _ => None,
        }
    }

    /// Whether it exists only through dotted keys such as `a.b = 1`.
    fn is_dotted(self) -> bool {
        match self {
            Self::Table(table) => table.is_dotted(),
            Self::Value(Value::InlineTable(table)) => table.is_dotted(),
            _ => false,
        }
    }
}

/// The table or inline table whose text holds an entry, and the dotted keys from there to
/// the entry's parent.
struct Home<'a> {
    node: Node<'a>,
    prefix: Vec<&'a str>,
}

/// A `key = value` in a home: its keys, the start of its last key and the value's range.
struct Entry<'a> {
    keys: Vec<&'a str>,
    start: usize,
    value: Range<usize>,
}

fn unclear(target: &str) -> crate::Error {
    input(format!("the layout around {target} is unclear"))
}

fn entries<'a>(home: Node<'a>, target: &str) -> Result<Vec<Entry<'a>>> {
    let values = match home {
        Node::Table(table) => table.get_values(),
        Node::Value(Value::InlineTable(table)) => table.get_values(),
        _ => Vec::new(),
    };
    let mut entries = values
        .into_iter()
        .map(|(keys, value)| {
            let start = keys.last().and_then(|key| key.span());
            match (start, value.span()) {
                (Some(key), Some(value)) if key.end < value.start => Ok(Entry {
                    keys: keys.iter().map(|key| key.get()).collect(),
                    start: key.start,
                    value,
                }),
                _ => Err(unclear(target)),
            }
        })
        .collect::<Result<Vec<_>>>()?;
    entries.sort_by_key(|entry| entry.start);
    Ok(entries)
}

/// The edits for one mutation that `data::mutate` accepts.
fn edit<'a>(text: &str, root: &'a Table, path: &'a [Part], new: Option<&New>) -> Result<Vec<Edit>> {
    let target = show(path);
    let (last, parents) = path.split_last().ok_or_else(|| unclear("the root"))?;
    let mut node = Node::Table(root);
    let mut home = Home {
        node,
        prefix: Vec::new(),
    };
    for part in parents {
        node = node.child(part).ok_or_else(|| unclear(&target))?;
        match part {
            Part::Key(key) if node.is_dotted() => home.prefix.push(key),
            _ => {
                home = Home {
                    node,
                    prefix: Vec::new(),
                }
            }
        }
    }
    let here = if parents.is_empty() {
        "the root".to_owned()
    } else {
        show(parents)
    };
    match (node.child(last), new, last, node) {
        (Some(child), Some(new), ..) => replace(text, child, new, &target),
        (None, Some(new), Part::Key(key), Node::Table(table))
            if table.is_implicit() && !table.is_dotted() =>
        {
            add_section(text, root, parents, key, new, &here)
        }
        (None, Some(new), Part::Key(key), _) => add(text, root, &home, key, new, &here),
        (Some(child), None, Part::Key(key), _) if matches!(node, Node::Table(_)) => {
            delete_entry(text, node, child, &home, key, &here, &target)
        }
        (Some(_), None, Part::Key(key), _) => delete_pair(text, &home, key, &here, &target),
        (Some(_), None, Part::Index(index), Node::Value(Value::Array(array))) => {
            delete_item(text, array, *index, &target)
        }
        (Some(child), None, Part::Index(_), Node::Tables(tables)) => {
            if tables.len() == 1 {
                return Err(input(format!(
                    "{here} would disappear with its last [[table]]"
                )));
            }
            let mut ranges = Vec::new();
            sections(text, child, &target, &mut ranges)?;
            check_comments_after(text, &ranges, &target)?;
            Ok(cut_lines(text, ranges))
        }
        _ => Err(unclear(&target)),
    }
}

fn replace(text: &str, node: Node, new: &New, target: &str) -> Result<Vec<Edit>> {
    let (value, range) = match node {
        Node::Value(value) if !node.is_dotted() => {
            (value, value.span().ok_or_else(|| unclear(target))?)
        }
        _ => {
            return Err(input(format!(
                "{target} is a table; set or delete its keys one at a time"
            )))
        }
    };
    if has_comment(text, value) {
        return Err(input(format!("{target} holds a comment")));
    }
    if matches!(value, Value::Array(_) | Value::InlineTable(_)) && has_datetime(value) {
        return Err(input(format!(
            "{target} holds a date or time; replace its values one at a time"
        )));
    }
    let old = text.get(range.clone()).ok_or_else(|| unclear(target))?;
    Ok(vec![(range, write(new.json, &new.toml, old))])
}

/// Whether there is a comment in `value`; only an array can hold one.
fn has_comment(text: &str, value: &Value) -> bool {
    match value {
        Value::Array(items) => {
            // Comments are outside the elements, where there are no strings.
            let mut gaps = items.span().unwrap_or_default();
            let end = gaps.end;
            items.iter().any(|item| {
                let Some(span) = item.span() else { return true };
                let gap = text.get(gaps.start..span.start);
                gaps.start = span.end;
                gap.is_none_or(|gap| gap.contains('#')) || has_comment(text, item)
            }) || text
                .get(gaps.start..end)
                .is_none_or(|gap| gap.contains('#'))
        }
        Value::InlineTable(table) => table.iter().any(|(_, value)| has_comment(text, value)),
        _ => false,
    }
}

fn has_datetime(value: &Value) -> bool {
    match value {
        Value::Datetime(_) => true,
        Value::Array(items) => items.iter().any(has_datetime),
        Value::InlineTable(table) => table.iter().any(|(_, value)| has_datetime(value)),
        _ => false,
    }
}

/// Adds `key` after the last entry of its parent: on its own line in a table, and after a
/// comma in an inline table.
fn add(
    text: &str,
    root: &Table,
    home: &Home,
    key: &str,
    new: &New,
    here: &str,
) -> Result<Vec<Edit>> {
    let all = entries(home.node, here)?;
    let last = all
        .iter()
        .rfind(|entry| entry.keys.starts_with(&home.prefix));
    let keys: Vec<String> = home.prefix.iter().chain([&key]).map(|k| bare(k)).collect();
    let line = format!("{} = {}", keys.join("."), write(new.json, &new.toml, ""));
    if last.is_none() && !home.prefix.is_empty() {
        return Err(unclear(here));
    }
    match (home.node, last) {
        (Node::Value(Value::InlineTable(_)), Some(last)) => {
            Ok(vec![(last.value.end..last.value.end, format!(", {line}"))])
        }
        (Node::Value(value @ Value::InlineTable(_)), None) => {
            let inside = inside(text, value.span(), here)?;
            Ok(vec![(inside, format!(" {line} "))])
        }
        (Node::Table(_), Some(last)) => {
            check_line_end(text, last.value.end, here)?;
            Ok(after_line(text, last.start, last.value.end, &line))
        }
        (Node::Table(table), None) if std::ptr::eq(table, root) => add_first(text, root, &line),
        (Node::Table(table), None) => {
            let header = header(text, table, here)?;
            Ok(after_line(text, header, header, &line))
        }
        _ => Err(unclear(here)),
    }
}

/// Adds `key` to a table that exists only because of the `[headers]` of its subtables. The
/// end of the file is the one place where a new section is always allowed and no comment
/// or key ends up in another section: an object gets its own `[parent.key]`, and any other
/// value goes under a new `[parent]`. A blank line keeps comments above it apart. Refuses
/// parents in `[[tables]]`, where a header at the end is in the last one, and dotted keys,
/// which can make a table that must not get a header.
fn add_section(
    text: &str,
    root: &Table,
    parents: &[Part],
    key: &str,
    new: &New,
    here: &str,
) -> Result<Vec<Edit>> {
    let (mut node, mut names) = (Node::Table(root), Vec::new());
    for part in parents {
        node = node.child(part).ok_or_else(|| unclear(here))?;
        match (part, node) {
            (Part::Key(name), Node::Table(table)) if !table.is_dotted() => names.push(bare(name)),
            _ => {
                return Err(input(format!(
                    "{here} has no [header] of its own, and is inside [[tables]] or dotted keys"
                )))
            }
        }
    }
    let only_sections = match node {
        Node::Table(table) => table.iter().all(|(_, item)| match item {
            Item::Table(table) => !table.is_dotted(),
            Item::ArrayOfTables(_) => true,
            _ => false,
        }),
        _ => false,
    };
    if !only_sections {
        return Err(unclear(here));
    }
    let lines = match (new.json, &new.toml) {
        (Json::Object(map), Toml::Table(table)) => {
            names.push(bare(key));
            pairs(map, table)
        }
        _ => vec![format!(
            "{} = {}",
            bare(key),
            write(new.json, &new.toml, "")
        )],
    };
    let section = [vec![format!("[{}]", names.join("."))], lines].concat();
    let section = section.join("\n");
    let section = if !text.ends_with('\n') {
        format!("\n\n{section}")
    } else if text.ends_with("\n\n") {
        format!("{section}\n")
    } else {
        format!("\n{section}\n")
    };
    Ok(vec![(text.len()..text.len(), section)])
}

/// Adds `line` below the line of `end`, indented like the line of `start`.
fn after_line(text: &str, start: usize, end: usize, line: &str) -> Vec<Edit> {
    let before = &text[line_start(text, start)..start];
    let indent = &before[..before.len() - before.trim_start_matches([' ', '\t']).len()];
    let at = line_end(text, end);
    vec![(at..at, format!("\n{indent}{line}"))]
}

/// Adds the first root key, which must be above every header: before the first header's
/// own comment, or at the end when there is no header.
fn add_first(text: &str, root: &Table, line: &str) -> Result<Vec<Edit>> {
    let mut ranges = Vec::new();
    for (_, item) in root.iter() {
        if let Some(node) = Node::of(item) {
            sections(text, node, "the root", &mut ranges)?;
        }
    }
    let Some(first) = ranges.iter().map(|range| range.start).min() else {
        let line = if text.is_empty() || text.ends_with('\n') {
            format!("{line}\n")
        } else {
            format!("\n{line}")
        };
        return Ok(vec![(text.len()..text.len(), line)]);
    };
    let mut at = line_start(text, first);
    while at > 0 {
        let above = line_start(text, at - 1);
        if !text[above..at].trim_start().starts_with('#') {
            break;
        }
        at = above;
    }
    Ok(vec![(at..at, format!("{line}\n\n"))])
}

/// The range between the brackets of an inline table or array without elements.
fn inside(text: &str, span: Option<Range<usize>>, target: &str) -> Result<Range<usize>> {
    let inside = span.map(|span| span.start + 1..span.end.saturating_sub(1));
    inside
        .filter(|range| {
            text.get(range.clone())
                .is_some_and(|gap| gap.trim().is_empty())
        })
        .ok_or_else(|| unclear(target))
}

/// The start of a table's `[header]`.
fn header(text: &str, table: &Table, target: &str) -> Result<usize> {
    let start = table.span().map(|span| span.start);
    start
        .filter(|&at| {
            text.get(at..).is_some_and(|rest| rest.starts_with('['))
                && text[line_start(text, at)..at].trim().is_empty()
        })
        .ok_or_else(|| unclear(target))
}

/// Adds the range of every section in `node`: from a `[header]` to the last value under it.
fn sections(text: &str, node: Node, target: &str, ranges: &mut Vec<Range<usize>>) -> Result<()> {
    match node {
        Node::Table(table) => {
            if !table.is_implicit() && !table.is_dotted() {
                let start = header(text, table, target)?;
                let end = match entries(node, target)?.last() {
                    Some(last) => last.value.end,
                    None => line_end(text, start),
                };
                ranges.push(start..end);
            }
            for (_, item) in table.iter() {
                if let Some(child) = Node::of(item) {
                    sections(text, child, target, ranges)?;
                }
            }
            Ok(())
        }
        Node::Tables(tables) => tables
            .iter()
            .try_for_each(|table| sections(text, Node::Table(table), target, ranges)),
        Node::Value(_) => Ok(()),
    }
}

/// Refuses a comment right below a deleted section: it can be a setting of that table that
/// is commented out, or describe what follows.
fn check_comments_after(text: &str, ranges: &[Range<usize>], target: &str) -> Result<()> {
    for range in ranges {
        let below = text.get(line_end(text, range.end) + 1..).unwrap_or("");
        if below.trim_start_matches([' ', '\t']).starts_with('#') {
            return Err(input(format!(
                "the comment right below {target} could belong to it or to what follows"
            )));
        }
    }
    Ok(())
}

/// Deletes the lines of a table's entry: a value, the dotted keys under `key`, or the
/// sections of a subtable.
fn delete_entry(
    text: &str,
    parent: Node,
    child: Node,
    home: &Home,
    key: &str,
    here: &str,
    target: &str,
) -> Result<Vec<Edit>> {
    if let Node::Table(table) = parent {
        if table.is_implicit() && table.iter().count() == 1 {
            return Err(input(format!("{here} would disappear with its last key")));
        }
    }
    let mut doomed = home.prefix.clone();
    doomed.push(key);
    let mut ranges = Vec::new();
    sections(text, child, target, &mut ranges)?;
    check_comments_after(text, &ranges, target)?;
    for entry in entries(home.node, target)? {
        if entry.keys.starts_with(&doomed) {
            check_line_end(text, entry.value.end, target)?;
            ranges.push(entry.start..entry.value.end);
        }
    }
    if ranges.is_empty() {
        return Err(unclear(target));
    }
    Ok(cut_lines(text, ranges))
}

/// Deletes `key` and one comma from an inline table.
fn delete_pair(text: &str, home: &Home, key: &str, here: &str, target: &str) -> Result<Vec<Edit>> {
    let all = entries(home.node, target)?;
    if all.iter().any(|entry| entry.keys.len() > 1) {
        return Err(input(format!(
            "{here} is part of an inline table with dotted keys"
        )));
    }
    let n = all.iter().position(|entry| entry.keys == [key]);
    let (n, Node::Value(table)) = (n.ok_or_else(|| unclear(target))?, home.node) else {
        return Err(unclear(target));
    };
    let pairs: Vec<_> = all.iter().map(|e| e.start..e.value.end).collect();
    delete_listed(text, table.span(), &pairs, n, target)
}

/// Deletes an array element: its lines when it has them to itself, otherwise the element
/// and one comma.
fn delete_item(
    text: &str,
    array: &toml_edit::Array,
    index: i64,
    target: &str,
) -> Result<Vec<Edit>> {
    let items = array.iter().map(|item| item.span());
    let items: Option<Vec<_>> = items.collect();
    let (items, n) = items
        .zip(slot(array.len(), index))
        .ok_or_else(|| unclear(target))?;
    let item = &items[n];
    let before = &text[line_start(text, item.start)..item.start];
    let after = text[item.end..line_end(text, item.end)].trim_start();
    let comma = after.strip_prefix(',');
    let rest = comma.unwrap_or(after).trim_start();
    let alone = before.trim().is_empty() && (rest.is_empty() || rest.starts_with('#'));
    if alone && (comma.is_some() || n + 1 == items.len()) {
        return Ok(cut_lines(text, std::iter::once(item.clone()).collect()));
    }
    delete_listed(text, array.span(), &items, n, target)
}

/// Deletes element `n` of the comma-separated `items` in `span`, with one comma. Refuses
/// when a comment is between it and the element next to it.
fn delete_listed(
    text: &str,
    span: Option<Range<usize>>,
    items: &[Range<usize>],
    n: usize,
    target: &str,
) -> Result<Vec<Edit>> {
    let item = &items[n];
    let gap_has_comment = |gap: Range<usize>| text.get(gap).is_none_or(|gap| gap.contains('#'));
    let commented = || {
        input(format!(
            "a comment next to {target} could belong to another value"
        ))
    };
    let cut = if let Some(next) = items.get(n + 1) {
        if gap_has_comment(item.end..next.start) {
            return Err(commented());
        }
        let gap = &text[item.end..next.start];
        match gap.find(',') {
            // The next element stays on its own line.
            Some(comma) if gap.contains('\n') => item.start..item.end + comma + 1,
            _ => item.start..next.start,
        }
    } else if let Some(previous) = n.checked_sub(1).map(|n| &items[n]) {
        if gap_has_comment(previous.end..item.start) {
            return Err(commented());
        }
        previous.end..item.end
    } else {
        let span = span.ok_or_else(|| unclear(target))?;
        if gap_has_comment(span.start..item.start) || gap_has_comment(item.end..span.end) {
            return Err(commented());
        }
        span.start + 1..span.end - 1
    };
    Ok(vec![(cut, String::new())])
}

/// Only blanks and a comment may follow `at` on its line.
fn check_line_end(text: &str, at: usize, target: &str) -> Result<()> {
    let rest = text[at..line_end(text, at)].trim_start();
    if rest.is_empty() || rest.starts_with('#') {
        Ok(())
    } else {
        Err(unclear(target))
    }
}

/// The new value as TOML text on one line, unless it replaces a multi-line string `old`.
/// Objects become inline tables, in the order they were given.
fn write(json: &Json, toml: &Toml, old: &str) -> String {
    match (json, toml) {
        (_, Toml::Datetime(date)) => date.to_string(),
        (Json::String(text), _) => string(text, old),
        (Json::Array(items), Toml::Array(values)) => {
            let items = items.iter().zip(values);
            let items: Vec<_> = items.map(|(json, toml)| write(json, toml, "")).collect();
            format!("[{}]", items.join(", "))
        }
        (Json::Object(map), Toml::Table(table)) => {
            let pairs = pairs(map, table);
            if pairs.is_empty() {
                "{}".to_owned()
            } else {
                format!("{{ {} }}", pairs.join(", "))
            }
        }
        _ => json.to_string(),
    }
}

/// The `key = value`s of an object, in the order they were given.
fn pairs(map: &serde_json::Map<String, Json>, table: &toml::Table) -> Vec<String> {
    map.iter()
        .filter_map(|(key, json)| {
            let value = write(json, table.get(key)?, "");
            Some(format!("{} = {value}", bare(key)))
        })
        .collect()
}

/// A key, quoted when it has to be.
fn bare(key: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    if !key.is_empty() && key.chars().all(plain) {
        key.to_owned()
    } else {
        string(key, "")
    }
}

/// A string in the quotes of `old` when they can hold it, otherwise in plain `"` quotes.
fn string(text: &str, old: &str) -> String {
    let fits = |also: &[char]| {
        text.chars()
            .all(|c| !c.is_control() || c == '\t' || also.contains(&c))
    };
    // A line break right after the opening quotes is not part of the string.
    let first = |quotes: &str| {
        let on_own_line = old[quotes.len()..].starts_with('\n') || text.starts_with('\n');
        if on_own_line {
            "\n"
        } else {
            ""
        }
    };
    if old.starts_with("'''") {
        if fits(&['\n'])
            && !text.contains("'''")
            && !text.starts_with('\'')
            && !text.ends_with('\'')
        {
            return format!("'''{}{text}'''", first("'''"));
        }
    } else if old.starts_with("\"\"\"") {
        return format!("\"\"\"{}{}\"\"\"", first("\"\"\""), escape(text, true));
    } else if old.starts_with('\'') && fits(&[]) && !text.contains('\'') {
        return format!("'{text}'");
    }
    format!("\"{}\"", escape(text, false))
}

/// `text` escaped for `"` quotes, or for `"""` quotes when `lines` is set: those keep line
/// breaks, and quotes that do not touch another quote.
fn escape(text: &str, lines: bool) -> String {
    let mut result = String::new();
    let mut chars = text.chars().peekable();
    let mut previous = '"';
    while let Some(c) = chars.next() {
        let next = chars.peek().copied().unwrap_or('"');
        match c {
            '"' if lines && previous != '"' && next != '"' => result.push(c),
            '\n' if lines => result.push(c),
            '"' => result += "\\\"",
            '\\' => result += "\\\\",
            '\n' => result += "\\n",
            '\r' => result += "\\r",
            '\t' => result += "\\t",
            c if c.is_control() => result += &format!("\\u{:04X}", c as u32),
            c => result.push(c),
        }
        previous = c;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn key(name: &str) -> Part {
        Part::Key(name.to_owned())
    }

    #[test]
    fn the_depth_counts_headers_keys_and_brackets_but_no_strings_or_comments() {
        let deep = |text: &str| too_deep(text.as_bytes());
        let keys = |count| vec!["k"; count].join(".");
        let arrays = |count| format!("{}{}", "[".repeat(count), "]".repeat(count));
        let inline = |count| format!("{}1{}", "{a = ".repeat(count), "}".repeat(count));
        for (text, expected) in [
            // One level for the key.
            (format!("a = {}", arrays(99)), false),
            (format!("a = {}", arrays(100)), true),
            (format!("a = {}", "[".repeat(20_000)), true),
            // Two levels for each inline table: its own and its key's.
            (format!("a = {}", inline(49)), false),
            (format!("a = {}", inline(50)), true),
            (format!("{} = 1", keys(100)), false),
            (format!("{} = 1", keys(101)), true),
            (format!("[{}]", keys(50)), false),
            (format!("[{}]", keys(51)), true),
            (format!("[[{}]]", keys(51)), true),
            // All together.
            (
                format!("[{}]\n{} = {}", keys(20), keys(30), arrays(30)),
                false,
            ),
            (
                format!("[{}]\n{} = {}", keys(20), keys(30), arrays(31)),
                true,
            ),
            (format!("a = [{{ {} = 1 }}]", keys(98)), true),
            // Only what is open at the same time counts.
            (format!("a = [{}1]", "[1.5, 1], ".repeat(200)), false),
            (format!("a = [{}]", "{ b.c = 1.5 },\n".repeat(200)), false),
            (format!("[{}]\n[a]\n{} = 1", keys(45), keys(90)), false),
            ("[a.b]\nc.d = 1.5\n".repeat(200), false),
            (format!("a = {{ {}z = 1 }}", "b.c = 1, ".repeat(200)), false),
        ] {
            assert_eq!(deep(&text), expected, "{text:.200}");
        }
        let many = "[".repeat(200);
        for text in [
            format!("# {many}\na = 1 # {many}\n"),
            format!("a = \"\\\"{many}\"\nb = '\\'\n# '{many}\n"),
            format!("a = \"\"\"\n\\\"\"\"{many}\n\"\"\"\"\"\nb = ''\n"),
            format!("a = '''\n{many}''\\''''\n"),
            format!("\"{}\" = 1\n['{}']\n", keys(200), keys(199)),
        ] {
            assert!(!deep(&text), "{text:.200}");
            assert!(read(&text).is_ok(), "{text:.200}");
        }
        // Invalid text must not stop or crash the scan.
        for text in ["", "\"", "'''", "\"\"\"\\", "\"\\", "]}", "{", ",.=", "[["] {
            assert!(!deep(text), "{text:?}");
        }
    }

    #[test]
    fn a_new_value_that_is_nested_too_deep_is_an_error() {
        let nested = |depth| (0..depth).fold(json!(1), |value, _| json!([value]));
        let set = |depth| apply("b = 1\n", &[(vec![key("a")], Some(nested(depth)))]);
        assert!(set(30).is_ok());
        let error = set(110).unwrap_err();
        assert!(error.message.contains("nested more than 100"), "{error:?}");
    }

    #[test]
    fn sets_and_deletes_run_in_order_with_shifting_indices() {
        let text = "# ğ\na = [1, 2, 3, 4] # c\n[[p]]\nn = 1\n[[p]]\nn = 2 # two\n";
        let item = |n| vec![key("a"), Part::Index(n)];
        let table = |n| vec![key("p"), Part::Index(n)];
        let mutations = [
            (item(-1), Some(json!("dört 😀"))),
            (item(0), None),
            (item(0), Some(json!("bir"))),
            (item(-2), None),
            (table(0), None),
            (vec![key("p"), Part::Index(-1), key("n")], Some(json!(5))),
        ];
        let after = apply(text, &mutations).unwrap();
        assert_eq!(
            after,
            "# ğ\na = [\"bir\", \"dört 😀\"] # c\n[[p]]\nn = 5 # two\n"
        );
    }

    /// Both are null in JSON, so only the TOML value shows which one is left.
    #[test]
    fn inf_and_nan_are_told_apart() {
        let path = vec![key("a"), Part::Index(0)];
        let after = apply("a = [inf, nan]\n", &[(path, None)]).unwrap();
        assert_eq!(after, "a = [nan]\n");
        assert!(!same_toml(&Toml::Float(0.0), &Toml::Float(-0.0)));
        assert!(same_toml(&Toml::Float(f64::NAN), &Toml::Float(f64::NAN)));
    }

    #[test]
    fn strings_read_back_in_every_quote_style() {
        let texts = [
            "",
            "x",
            "it's",
            "\"q\"",
            "\"\"\"",
            "'''",
            "''",
            "a''b'",
            "'a",
            "\na\n",
            "\n\n",
            "a\\",
            "a\\\nb",
            "t\tt",
            "\r\n",
            "\0\u{1}\u{7f}\u{85}",
            "ğ 😀 \u{2028}",
            "a \n  b ",
            "#",
            "\"",
        ];
        for old in [
            "\"x\"",
            "'x'",
            "\"\"\"x\"\"\"",
            "\"\"\"\nx\"\"\"",
            "'''x'''",
            "'''\nx'''",
        ] {
            for text in texts {
                let before = format!("a = {old} # c\n");
                let set = (vec![key("a")], Some(json!(text)));
                let after = apply(&before, &[set]).unwrap();
                assert_eq!(read(&after).unwrap()["a"].as_str(), Some(text), "{after}");
                assert!(
                    after.ends_with(" # c\n") && !after.contains('\r'),
                    "{after}"
                );
            }
        }
    }

    /// Random sequences on the fixtures: one call gives the same text as one call per
    /// mutation.
    #[test]
    fn random_sequences_match_single_steps() {
        let mut random = data::tests::Random(11);
        let mut applied = 0;
        for text in [
            include_str!("../tests/fixtures/data/package.toml"),
            include_str!("../tests/fixtures/data/pyproject.toml"),
            include_str!("../tests/fixtures/data/misc.toml"),
        ] {
            let text = &text.replace("\r\n", "\n");
            for _ in 0..60 {
                let mut steps = text.clone();
                let mut sequence = Vec::new();
                for _ in 0..12 {
                    let value = serde_json::to_value(read(&steps).unwrap()).unwrap();
                    let mutation = random.mutation(&value);
                    if let Ok(next) = apply(&steps, std::slice::from_ref(&mutation)) {
                        steps = next;
                        sequence.push(mutation);
                    }
                }
                assert_eq!(apply(text, &sequence).unwrap(), steps, "{sequence:?}");
                applied += sequence.len();
            }
        }
        assert!(applied > 500, "{applied}");
    }
}
