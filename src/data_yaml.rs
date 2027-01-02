//! Format-preserving YAML writes: text splices at positions from `saphyr_parser` events.
//!
//! Spans cannot be used as splice ranges as they are (saphyr-parser 0.4.1):
//! - `Marker::index` counts chars, not bytes. Line and column can be wrong at the end of
//!   the input.
//! - A quoted scalar's span also covers the blanks and the comment after it; find the
//!   closing quote in the text instead. A flow collection's end has the same problem, but
//!   its first char is the closing bracket.
//! - A node's span starts at its anchor or tag when it has one.
//! - An empty value usually has an empty span before the `:`, but `{a, b: }` gives one that
//!   covers `, `. Empty sequence items are placed at the end of the line of their `-`.
//! - A block scalar's span runs to the next token, over trailing blank lines and even that
//!   token's indentation. A block collection's end is the start of the next token, after
//!   any comments.
//! - Duplicate keys are not reported, and some files `serde_yaml` reads are errors here
//!   (such as a `]` at the key's indentation after a quoted item).
//!
//! So a position is only used after the text there was checked. Anything unclear is an
//! error, and `apply` reads its result back with `serde_yaml` before returning it.
use crate::{
    data::{self, cut_lines, line_end, line_start, same, show, slot, Edit, Mutation, Part},
    input, Result,
};
use regex::Regex;
use saphyr_parser::{Event, Parser, ScalarStyle};
use serde_json::Value;
use std::{
    borrow::Cow,
    cmp::Reverse,
    collections::{BTreeMap, HashMap, HashSet},
    sync::LazyLock,
};

pub const SEVERAL_DOCUMENTS: &str = "it holds several YAML documents";

/// Whether the event parser finds more than one document before any error.
pub fn several_documents(text: &str) -> bool {
    Parser::new_from_str(text)
        .map_while(|event| event.ok())
        .filter(|(event, _)| matches!(event, Event::DocumentStart(_)))
        .nth(1)
        .is_some()
}

/// `text` with `mutations` applied in order. `text` is `Document::text`: LF line endings
/// and no BOM; `Document::bytes` restores the file's own style. An error's message is the
/// reason the edit is refused.
pub fn apply(text: &str, mutations: &[Mutation]) -> Result<String> {
    let mut draft = Draft {
        text: Cow::Borrowed(text),
        value: read(text)?,
        tree: None,
        batch: Batch::default(),
        checked: false,
    };
    for (path, new) in mutations {
        match (new, data::get(&draft.value, path)) {
            (Some(new), Ok(old)) if same(new, old) => {
                for (path, new) in draft.misleading(path, new)? {
                    let what = if new.is_null() {
                        "is .inf or .nan, which some YAML readers take for a number, \
                         and it cannot be changed to null safely"
                    } else {
                        "is text without quotes, which some YAML readers take for another \
                         type, and quotes cannot be added safely"
                    };
                    draft
                        .change(&path, Some(&new))
                        .map_err(|e| input(format!("{} {what}: {}", show(&path), e.message)))?;
                }
            }
            _ => draft.change(path, new.as_ref())?,
        }
    }
    draft.write()?;
    if draft.checked {
        let same_value = {
            let after = read(&draft.text)
                .map_err(|e| input(format!("the result would not parse: {}", e.message)))?;
            same(&after, &draft.value)
        };
        if !same_value || !agree(&parse(&draft.text)?, &draft.value) {
            return Err(input("the result would not read back as the new value"));
        }
    }
    Ok(draft.text.into_owned())
}

/// A document while its mutations are applied.
struct Draft<'a> {
    text: Cow<'a, str>,
    /// The value with every mutation so far.
    value: Value,
    /// The tree of `text`.
    tree: Option<Node>,
    /// Edits that `text` does not have yet. Their positions are in `text`.
    batch: Batch,
    /// Whether `check_text` accepted it.
    checked: bool,
}

impl Draft<'_> {
    /// Puts the batch into `text`.
    fn write(&mut self) -> Result<()> {
        let batch = std::mem::take(&mut self.batch);
        if !batch.edits.is_empty() {
            self.text = Cow::Owned(data::splice(&self.text, batch.edits)?);
            self.tree = None;
        }
        Ok(())
    }

    /// The tree to find `path` in. The batch can stay out of `text` when nothing in it is at,
    /// above or below `path`.
    fn tree(&mut self, path: &[Part]) -> Result<&Node> {
        if !self.batch.is_apart(path) {
            self.write()?;
        }
        let tree = match self.tree.take() {
            Some(tree) => tree,
            None => {
                let tree = parse(&self.text)?;
                if !agree(&tree, &self.value) {
                    check_text(&self.text, &tree)?;
                    return Err(input("two YAML parsers read it differently"));
                }
                tree
            }
        };
        Ok(self.tree.insert(tree))
    }

    /// The scalars at and under `path` that read as they do in `new` here, but as another
    /// value elsewhere: text without quotes that is another type in YAML 1.1 or 1.2, such
    /// as `no`, and `.inf` and `.nan`, which are null here. `new` equals the current value.
    /// Aliases are followed: changing what is behind one is refused later, with the reason.
    fn misleading(&mut self, path: &[Part], new: &Value) -> Result<Vec<(Vec<Part>, Value)>> {
        let mut found = Vec::new();
        // Most values need no look at the text.
        if can_mislead(new) {
            let root = self.tree(&absolute(&self.value, path))?;
            let mut anchors = HashMap::new();
            root.each(&mut |node| {
                if node.anchor != 0 {
                    anchors.insert(node.anchor, node);
                }
            });
            let mut target = follow(&anchors, root);
            for part in path {
                target = target
                    .and_then(|node| node.child(part))
                    .and_then(|node| follow(&anchors, node));
            }
            if let Some(node) = target {
                find_misleading(&anchors, node, new, &mut path.to_vec(), &mut found);
            }
        }
        Ok(found)
    }

    fn change(&mut self, path: &[Part], new: Option<&Value>) -> Result<()> {
        let full = absolute(&self.value, path);
        self.tree(&full)?;
        let mut change = self.edit(path, new);
        // An edit that does not fit, or fails, is tried again with all others in `text`.
        let fits = |change: &Change| self.batch.fits(change, &full);
        if !change.as_ref().is_ok_and(fits) && !self.batch.edits.is_empty() {
            self.write()?;
            self.tree(&full)?;
            change = self.edit(path, new);
        }
        let change = change?;
        data::mutate(&mut self.value, path, new.cloned())?;
        let moves_nodes = change.kind == ChangeKind::Other;
        self.batch.push(change, full);
        if moves_nodes {
            self.write()?;
        }
        Ok(())
    }

    fn edit(&mut self, path: &[Part], new: Option<&Value>) -> Result<Change> {
        let Some(root) = &self.tree else {
            return Err(unclear(&self.text, 0));
        };
        if !self.checked {
            check_text(&self.text, root)?;
            self.checked = true;
        }
        edit(&self.text, root, path, new)
    }
}

/// The edits for one mutation.
struct Change {
    edits: Vec<Edit>,
    kind: ChangeKind,
}

#[derive(PartialEq)]
enum ChangeKind {
    /// A value is replaced where it is.
    Replace,
    /// A key is added below the last line of its mapping.
    Append,
    /// Anything else.
    Other,
}

/// Edits found in one tree, so that a large file is not parsed again for every mutation.
/// They give the same text as when each is found after the one before it is written: only
/// replaced values and appended keys are collected, and only when they are apart, both in
/// the value and in the text.
#[derive(Default)]
struct Batch {
    edits: Vec<Edit>,
    /// The path each change is at, without negative indices, and where it appends a key.
    changes: Vec<(Vec<Part>, Option<usize>)>,
}

impl Batch {
    /// Whether no change is at, above or below `path`, which has no negative indices.
    fn is_apart(&self, path: &[Part]) -> bool {
        !self
            .changes
            .iter()
            .any(|(other, _)| other.starts_with(path) || path.starts_with(other))
    }

    /// Whether `change` can join the others. It must not touch their text, unless it appends
    /// a key to the same mapping as the one that it follows.
    fn fits(&self, change: &Change, path: &[Part]) -> bool {
        let touches = |a: &Edit, b: &Edit| a.0.start <= b.0.end && b.0.start <= a.0.end;
        let follows = change.kind == ChangeKind::Append
            && self.changes.iter().any(|(other, at)| {
                *at == change.appends_at() && other[..other.len() - 1] == path[..path.len() - 1]
            });
        self.edits.is_empty()
            || follows
            || (change.kind != ChangeKind::Other
                && !self
                    .edits
                    .iter()
                    .any(|old| change.edits.iter().any(|new| touches(old, new))))
    }

    fn push(&mut self, change: Change, path: Vec<Part>) {
        self.changes.push((path, change.appends_at()));
        self.edits.extend(change.edits);
    }
}

impl Change {
    fn appends_at(&self) -> Option<usize> {
        let (range, _) = self.edits.first()?;
        (self.kind == ChangeKind::Append).then_some(range.start)
    }
}

/// `path` with its indices counted from the start.
fn absolute(value: &Value, path: &[Part]) -> Vec<Part> {
    let mut full: Vec<Part> = Vec::new();
    for part in path {
        let items = data::get(value, &full).ok().and_then(Value::as_array);
        let index = match (part, items) {
            (Part::Index(index), Some(items)) => slot(items.len(), *index),
            _ => None,
        };
        full.push(match index.map(i64::try_from) {
            Some(Ok(index)) => Part::Index(index),
            _ => part.clone(),
        });
    }
    full
}

/// Whether text that reads as `new` here could read as another value elsewhere.
fn can_mislead(new: &Value) -> bool {
    match new {
        Value::Null => true,
        Value::String(text) => OTHER_TYPE.is_match(text),
        Value::Array(items) => items.iter().any(can_mislead),
        Value::Object(map) => map.values().any(can_mislead),
        _ => false,
    }
}

/// `node`, or what it stands for when it is an alias.
fn follow<'a>(anchors: &HashMap<usize, &'a Node>, node: &'a Node) -> Option<&'a Node> {
    match node.kind {
        Kind::Alias(id) => anchors.get(&id).copied(),
        _ => Some(node),
    }
}

/// See `Draft::misleading`.
fn find_misleading<'a>(
    anchors: &HashMap<usize, &'a Node>,
    node: &'a Node,
    new: &Value,
    path: &mut Vec<Part>,
    found: &mut Vec<(Vec<Part>, Value)>,
) {
    let mut under = |part, node, new| {
        if let Some(node) = follow(anchors, node) {
            path.push(part);
            find_misleading(anchors, node, new, path, found);
            path.pop();
        }
    };
    match (&node.kind, new) {
        (Kind::Map(entries), Value::Object(map)) => {
            for (key, node) in entries {
                if let Kind::Scalar(key, _) = &key.kind {
                    if let Some(new) = map.get(key) {
                        under(Part::Key(key.clone()), node, new);
                    }
                }
            }
        }
        (Kind::Seq(items), Value::Array(values)) => {
            for (n, (node, new)) in (0..).zip(items.iter().zip(values)) {
                under(Part::Index(n), node, new);
            }
        }
        (Kind::Scalar(text, ScalarStyle::Plain), _) => {
            let misleads = match new {
                Value::String(_) => !node.tag && OTHER_TYPE.is_match(text),
                _ => new.is_null() && node.is_not_finite(),
            };
            if misleads {
                found.push((path.clone(), new.clone()));
            }
        }
        _ => {}
    }
}

fn read(text: &str) -> Result<Value> {
    serde_yaml::from_str(text).map_err(|e| input(e.to_string()))
}

#[derive(Debug)]
struct Node {
    kind: Kind,
    /// The node's first byte, after any anchor and tag.
    start: usize,
    /// The end of a plain or quoted scalar, an alias or a collection in brackets. For a
    /// block scalar it is too late, and for other collections it is unset: see `end`.
    end: usize,
    /// The anchor's id, or 0.
    anchor: usize,
    tag: bool,
    /// Is a flow collection, or is inside one.
    flow: bool,
}

#[derive(Debug)]
enum Kind {
    Scalar(String, ScalarStyle),
    /// The id of the anchor it names.
    Alias(usize),
    Map(Vec<(Node, Node)>),
    Seq(Vec<Node>),
}

impl Node {
    fn has_brackets(&self) -> bool {
        matches!(self.kind, Kind::Map(_) | Kind::Seq(_)) && self.flow && self.end > self.start
    }

    /// The text of a plain or quoted scalar without anchor or tag.
    fn key(&self) -> Option<&str> {
        match &self.kind {
            Kind::Scalar(text, style)
                if !is_block(*style) && self.anchor == 0 && !self.tag && self.start < self.end =>
            {
                Some(text)
            }
            _ => None,
        }
    }

    fn child(&self, part: &Part) -> Option<&Node> {
        match (part, &self.kind) {
            (Part::Key(wanted), Kind::Map(entries)) => entries
                .iter()
                .find(|(key, _)| matches!(&key.kind, Kind::Scalar(text, _) if text == wanted))
                .map(|(_, value)| value),
            (Part::Index(index), Kind::Seq(items)) => items.get(slot(items.len(), *index)?),
            _ => None,
        }
    }

    fn has_merge(&self) -> bool {
        matches!(&self.kind, Kind::Map(entries) if entries.iter().any(|(key, _)| key.is_merge()))
    }

    fn is_merge(&self) -> bool {
        matches!(&self.kind, Kind::Scalar(text, ScalarStyle::Plain) if text == "<<")
    }

    fn is_not_finite(&self) -> bool {
        matches!(&self.kind, Kind::Scalar(text, ScalarStyle::Plain)
        if matches!(
            text.trim_start_matches(['+', '-']).to_ascii_lowercase().as_str(),
            ".inf" | ".nan"
        ))
    }

    /// Calls `visit` for this node and every node under it, keys included.
    fn each<'a>(&'a self, visit: &mut dyn FnMut(&'a Node)) {
        visit(self);
        match &self.kind {
            Kind::Map(entries) => {
                for (key, value) in entries {
                    key.each(visit);
                    value.each(visit);
                }
            }
            Kind::Seq(items) => items.iter().for_each(|item| item.each(visit)),
            _ => {}
        }
    }

    /// The last scalar, alias or bracketed collection in the node.
    fn last(&self) -> &Node {
        match &self.kind {
            _ if self.has_brackets() => self,
            Kind::Map(entries) => entries.last().map_or(self, |(_, value)| value.last()),
            Kind::Seq(items) => items.last().map_or(self, Node::last),
            _ => self,
        }
    }
}

fn is_block(style: ScalarStyle) -> bool {
    matches!(style, ScalarStyle::Literal | ScalarStyle::Folded)
}

fn line_number(text: &str, at: usize) -> usize {
    let before = &text.as_bytes()[..at.min(text.len())];
    before.iter().filter(|&&b| b == b'\n').count() + 1
}

fn unclear(text: &str, at: usize) -> crate::Error {
    let line = line_number(text, at);
    input(format!("the layout at line {line} is unclear"))
}

/// The node tree of the only document in `text`.
fn parse(text: &str) -> Result<Node> {
    // `None` when every char is one byte, so char and byte positions are the same.
    let offsets: Option<Vec<usize>> = (!text.is_ascii()).then(|| {
        let starts = text.char_indices().map(|(at, _)| at);
        starts.chain([text.len()]).collect()
    });
    let offset = |index: usize| match &offsets {
        Some(offsets) => offsets.get(index).copied(),
        None => Some(index).filter(|&at| at <= text.len()),
    };
    /// A collection being read: its node, and its children so far (keys and values take
    /// turns in a mapping).
    struct Open {
        node: Node,
        brackets: bool,
        children: Vec<Node>,
    }
    let mut open: Vec<Open> = Vec::new();
    let mut root = None;
    let mut documents = 0;
    for event in Parser::new_from_str(text) {
        let (event, span) =
            event.map_err(|e| input(format!("the YAML event parser rejects it: {e}")))?;
        let bounds = offset(span.start.index()).zip(offset(span.end.index()));
        let Some((from, to)) = bounds.filter(|(from, to)| from <= to) else {
            return Err(unclear(text, 0));
        };
        let flow = open.last().is_some_and(|parent| parent.node.flow);
        let node = |kind, start, end, anchor, tag: bool| Node {
            kind,
            start,
            end,
            anchor,
            tag,
            flow,
        };
        let done = match event {
            Event::DocumentStart(_) => {
                documents += 1;
                if documents > 1 {
                    return Err(input(SEVERAL_DOCUMENTS));
                }
                continue;
            }
            Event::Alias(id) => {
                let end = from + text[from..to].trim_end().len();
                if !text[from..end].starts_with('*') {
                    return Err(unclear(text, from));
                }
                node(Kind::Alias(id), from, end, 0, false)
            }
            Event::Scalar(value, style, anchor, tag) => {
                let start = after_properties(text, from, to, anchor != 0 || tag.is_some());
                let empty = style == ScalarStyle::Plain && value.is_empty();
                let end = if empty {
                    Some(start)
                } else {
                    scalar_end(text, start, to, style, &value)
                };
                let end = end.ok_or_else(|| unclear(text, start))?;
                let kind = Kind::Scalar(value.into_owned(), style);
                node(kind, start, end, anchor, tag.is_some())
            }
            Event::SequenceStart(anchor, ref tag) | Event::MappingStart(anchor, ref tag) => {
                let start = after_properties(text, from, to, anchor != 0 || tag.is_some());
                // A block collection's span is empty after its anchor and tag, and so is
                // the one of the pair in `[a: 1]`.
                let brackets = start < to && text[start..].starts_with(['{', '[']);
                let kind = if matches!(event, Event::SequenceStart(..)) {
                    Kind::Seq(Vec::new())
                } else {
                    Kind::Map(Vec::new())
                };
                let mut node = node(kind, start, start, anchor, tag.is_some());
                node.flow |= brackets;
                open.push(Open {
                    node,
                    brackets,
                    children: Vec::new(),
                });
                continue;
            }
            Event::SequenceEnd | Event::MappingEnd => {
                let Some(Open {
                    mut node,
                    brackets,
                    children,
                }) = open.pop()
                else {
                    return Err(unclear(text, from));
                };
                if brackets {
                    if !text[from..].starts_with(['}', ']']) {
                        return Err(unclear(text, from));
                    }
                    node.end = from + 1;
                }
                let mut children = children.into_iter();
                match &mut node.kind {
                    Kind::Map(entries) => {
                        while let Some(key) = children.next() {
                            let value = children.next().ok_or_else(|| unclear(text, from))?;
                            entries.push((key, value));
                        }
                    }
                    Kind::Seq(items) => items.extend(children),
                    _ => return Err(unclear(text, from)),
                }
                node
            }
            _ => continue,
        };
        match open.last_mut() {
            Some(parent) => parent.children.push(done),
            None => root = Some(done),
        }
    }
    root.ok_or_else(|| input("it holds no YAML document"))
}

/// Skips an anchor and a tag in `text[at..limit]`, with the blanks, line breaks and
/// comments after each.
fn after_properties(text: &str, mut at: usize, limit: usize, any: bool) -> usize {
    let bytes = text.as_bytes();
    let space = |b: u8| matches!(b, b' ' | b'\t' | b'\n');
    while any && at < limit {
        match bytes[at] {
            b if space(b) => at += 1,
            b'#' => at = line_end(text, at).min(limit),
            b'&' | b'!' => {
                while at < limit && !space(bytes[at]) {
                    at += 1;
                }
            }
            _ => break,
        }
    }
    at
}

/// The end of the non-empty scalar `value` that starts at `start`, or `None` when the text
/// there does not look like it. `limit` is the end of its span.
fn scalar_end(
    text: &str,
    start: usize,
    limit: usize,
    style: ScalarStyle,
    value: &str,
) -> Option<usize> {
    let bytes = text.as_bytes();
    match style {
        ScalarStyle::Plain => {
            let token = text.get(start..limit)?.trim_end_matches([' ', '\t', '\n']);
            let same_words = token.split_whitespace().eq(value.split_whitespace());
            (same_words && !token.is_empty()).then(|| start + token.len())
        }
        ScalarStyle::SingleQuoted | ScalarStyle::DoubleQuoted => {
            let double = style == ScalarStyle::DoubleQuoted;
            let quote = if double { b'"' } else { b'\'' };
            let mut at = start + 1;
            if bytes.get(start) != Some(&quote) {
                return None;
            }
            loop {
                match *bytes.get(at)? {
                    b'\\' if double => at += 2,
                    b if b != quote => at += 1,
                    _ if !double && bytes.get(at + 1) == Some(&quote) => at += 2,
                    _ => return Some(at + 1),
                }
            }
        }
        ScalarStyle::Literal | ScalarStyle::Folded => {
            matches!(bytes.get(start), Some(b'|' | b'>')).then_some(limit)
        }
    }
}

/// Refuses text that the line-based edits cannot handle, wherever it is in the file.
fn check_text(text: &str, root: &Node) -> Result<()> {
    if let Some(c) = text
        .chars()
        .find(|c| matches!(c, '\u{85}' | '\u{2028}' | '\u{2029}' | '\u{feff}'))
    {
        return Err(input(format!(
            "it holds U+{:04X}, which YAML 1.1 and 1.2 read differently",
            c as u32
        )));
    }
    let mut duplicate = None;
    let mut scalars = Vec::new();
    root.each(&mut |node| match &node.kind {
        Kind::Scalar(..) if text[node.start..node.end].contains('\n') => {
            scalars.push(node.start..node.end)
        }
        Kind::Map(entries) => {
            let mut seen = HashSet::new();
            for (key, _) in entries {
                if let Kind::Scalar(text, _) = &key.kind {
                    if !seen.insert(text) {
                        duplicate.get_or_insert((text, key.start));
                    }
                }
            }
        }
        _ => {}
    });
    if let Some((key, at)) = duplicate {
        return Err(input(format!(
            "duplicate key {} at line {}",
            quoted(key),
            line_number(text, at)
        )));
    }
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
        // Tabs are content in a block scalar and in a quoted scalar's later lines.
        let content = at + indent;
        if line[..indent].contains('\t')
            && !line.trim().is_empty()
            && !scalars.iter().any(|s| s.start < content && content < s.end)
        {
            return Err(input(format!(
                "line {} is indented with a tab",
                line_number(text, at)
            )));
        }
        at += line.len();
    }
    Ok(())
}

/// Whether the node tree and the value the reader returns have the same shape.
fn agree(node: &Node, value: &Value) -> bool {
    match (&node.kind, value) {
        (Kind::Alias(_), _) => true,
        (Kind::Scalar(..), Value::Array(_) | Value::Object(_)) => false,
        (Kind::Scalar(..), _) => true,
        (Kind::Seq(items), Value::Array(values)) => {
            items.len() == values.len() && items.iter().zip(values).all(|(a, b)| agree(a, b))
        }
        (Kind::Map(entries), Value::Object(map)) => {
            entries.len() == map.len()
                && entries.iter().zip(map).all(|((key, node), (name, value))| {
                    matches!(&key.kind, Kind::Scalar(text, _) if text == name) && agree(node, value)
                })
        }
        _ => false,
    }
}

fn find<'a>(root: &'a Node, path: &[Part]) -> Option<&'a Node> {
    path.iter().try_fold(root, |node, part| node.child(part))
}

fn name(path: &[Part]) -> String {
    if path.is_empty() {
        "the root".to_owned()
    } else {
        show(path)
    }
}

/// Where a node is in its parent.
#[derive(Clone, Copy)]
enum Place<'a> {
    Root,
    /// The value of a key in a mapping.
    Value {
        map: &'a Node,
        key: &'a Node,
    },
    /// An item of a sequence.
    Item {
        seq: &'a Node,
    },
}

/// The edits for one mutation. `root` is `text`'s tree and has the same shape as the value
/// `data::mutate` accepted the mutation for.
fn edit(text: &str, root: &Node, path: &[Part], new: Option<&Value>) -> Result<Change> {
    let replaces = new.is_some() && find(root, path).is_some();
    let replaced = |edits| Change {
        edits,
        kind: ChangeKind::Replace,
    };
    let other = |edits| Change {
        edits,
        kind: ChangeKind::Other,
    };
    let (mut node, mut place) = (root, Place::Root);
    for depth in 0..path.len() {
        let here = name(&path[..depth]);
        let target = name(&path[..=depth]);
        let is_last = depth + 1 == path.len();
        check_node(node, &here)?;
        // A key written next to `<<` wins over the merged one, and it stays, so replacing
        // its value or a value under it changes nothing else.
        let goes_into_merge = matches!(&path[depth], Part::Key(key) if key == "<<");
        if node.has_merge() && (!replaces || goes_into_merge) {
            return Err(input(format!("{here} holds a merge key (<<)")));
        }
        match (&path[depth], &node.kind) {
            (Part::Key(wanted), Kind::Map(entries)) => {
                if entries.iter().any(|(key, _)| key.key().is_none()) {
                    return Err(input(format!(
                        "{here} has a key that is not plain or quoted text"
                    )));
                }
                let found = entries
                    .iter()
                    .position(|(key, _)| key.key() == Some(wanted));
                let Some(n) = found else {
                    return match new {
                        Some(new) if is_last && entries.is_empty() => {
                            let entry = entry(wanted, new, &target)?;
                            fill_empty(text, root, node, place, &entry, &here).map(other)
                        }
                        Some(new) if is_last => Ok(Change {
                            edits: add(text, node, entries, wanted, new, &here, &target)?,
                            kind: ChangeKind::Append,
                        }),
                        _ => Err(unclear(text, node.start)),
                    };
                };
                let (key, value) = &entries[n];
                if matches!(key.kind, Kind::Scalar(_, ScalarStyle::Plain))
                    && read(wanted).is_ok_and(|key| !key.is_string())
                {
                    return Err(input(format!(
                        "the key {} in {here} is not a string",
                        quoted(wanted)
                    )));
                }
                if !is_last {
                    place = Place::Value { map: node, key };
                    node = value;
                    continue;
                }
                if let Some(new) = new {
                    let gap = || Ok(colon(text, key)? + 1);
                    return replace(text, value, new, &target, gap).map(replaced);
                }
                check_delete(root, node, entries.len(), &[key, value], &here, &target)?;
                let end = entry_end(text, key, value)?;
                return match &entries[n..] {
                    [_, (next, _), ..] if n == 0 && follows_dash(text, key) => {
                        delete_first(text, key, end, next, &target)
                    }
                    _ => delete(text, key.start, end, &target),
                }
                .map(other);
            }
            (Part::Index(index), Kind::Seq(items)) => {
                let item = slot(items.len(), *index).and_then(|n| items.get(n));
                let item = item.ok_or_else(|| unclear(text, node.start))?;
                if !is_last {
                    place = Place::Item { seq: node };
                    node = item;
                    continue;
                }
                if let Some(new) = new {
                    let gap = || Ok(dash(text, item)? + 1);
                    return replace(text, item, new, &target, gap).map(replaced);
                }
                check_delete(root, node, items.len(), &[item], &here, &target)?;
                return delete(text, dash(text, item)?, item_end(text, item)?, &target).map(other);
            }
            _ => return Err(unclear(text, node.start)),
        }
    }
    Err(unclear(text, root.start))
}

/// Refuses a node whose own text is not the whole story.
fn check_node(node: &Node, at: &str) -> Result<()> {
    let what = match &node.kind {
        Kind::Alias(_) => "is an alias",
        _ if node.anchor != 0 => "has an anchor",
        _ if node.tag => "has a tag",
        _ => return Ok(()),
    };
    Err(input(format!("{at} {what}")))
}

/// Refuses to delete `doomed` (an entry's key and value, or an item) from `parent`, which
/// has `count` children.
fn check_delete(
    root: &Node,
    parent: &Node,
    count: usize,
    doomed: &[&Node],
    here: &str,
    target: &str,
) -> Result<()> {
    if parent.flow {
        return Err(in_flow(here));
    }
    if count == 1 {
        return Err(input(format!(
            "{here} would be left empty, which YAML reads as null"
        )));
    }
    let (mut under, mut everywhere) = (Vec::new(), Vec::new());
    for node in doomed {
        node.each(&mut |node| under.push(node));
    }
    root.each(&mut |node| everywhere.push(node));
    let aliases = |nodes: &[&Node], id| {
        let same = |node: &&&Node| matches!(node.kind, Kind::Alias(other) if other == id);
        nodes.iter().filter(same).count()
    };
    for node in &under {
        if node.anchor != 0 && aliases(&everywhere, node.anchor) > aliases(&under, node.anchor) {
            return Err(input(format!(
                "{target} holds an anchor that an alias elsewhere uses"
            )));
        }
    }
    if under
        .iter()
        .any(|node| node.has_merge() || check_node(node, target).is_err())
    {
        return Err(input(format!(
            "{target} is or holds an anchor, alias, tag or merge key (<<)"
        )));
    }
    Ok(())
}

/// Replaces `node`. `gap` finds where the text of an empty node would start: after its `:`
/// or `-`.
fn replace(
    text: &str,
    node: &Node,
    new: &Value,
    target: &str,
    gap: impl Fn() -> Result<usize>,
) -> Result<Vec<Edit>> {
    check_node(node, target)?;
    let style = match &node.kind {
        Kind::Scalar(value, ScalarStyle::Plain) if value.is_empty() => {
            let new = write(new, ScalarStyle::Plain, node.flow, target)?;
            let at = gap()?;
            let rest = &text[at..];
            let blanks = rest.len() - rest.trim_start_matches([' ', '\t']).len();
            let after = rest[blanks..].chars().next();
            return match (blanks, after) {
                (0, None | Some('\n')) => Ok(vec![(at..at, format!(" {new}"))]),
                // Use the blank that is already there, unless a comment needs it.
                (1, None | Some('\n')) if rest.starts_with(' ') => Ok(vec![(at + 1..at + 1, new)]),
                (0, _) => Err(input(format!(
                    "{target} is empty, with no blank where its value would go"
                ))),
                _ => Ok(vec![(at..at, format!(" {new}"))]),
            };
        }
        Kind::Scalar(_, style) if is_block(*style) => {
            return Err(input(format!("{target} is a block scalar (| or >)")));
        }
        Kind::Scalar(_, style) => *style,
        Kind::Map(entries) if !entries.is_empty() => {
            return Err(input(format!("{target} is a mapping that is not empty")));
        }
        Kind::Seq(items) if !items.is_empty() => {
            return Err(input(format!("{target} is a sequence that is not empty")));
        }
        _ if !node.has_brackets() || !text[node.start + 1..node.end - 1].trim().is_empty() => {
            return Err(input(format!("{target} holds a comment")));
        }
        _ => ScalarStyle::Plain,
    };
    let new = write(new, style, node.flow, target)?;
    Ok(vec![(node.start..node.end, new)])
}

/// Adds `key` on its own line, right after the last line of the last entry's value.
fn add(
    text: &str,
    map: &Node,
    entries: &[(Node, Node)],
    key: &str,
    new: &Value,
    here: &str,
    target: &str,
) -> Result<Vec<Edit>> {
    if map.flow {
        return Err(in_flow(here));
    }
    let ([(first, _), rest @ ..], Some((last, value))) = (entries, entries.last()) else {
        return Err(unclear(text, map.start));
    };
    // The first key can follow the `- ` of its item; every other key starts its line.
    let column = key_column(text, first);
    let aligned = |(key, _): &(Node, Node)| {
        let indent = &text[line_start(text, key.start)..key.start];
        Some(indent.len()) == column && indent.bytes().all(|b| b == b' ')
    };
    let column = column.filter(|_| rest.iter().all(aligned)).ok_or_else(|| {
        input(format!(
            "the keys of {here} do not all start their lines at the same column"
        ))
    })?;
    if let Kind::Scalar(_, style) = value.last().kind {
        let start = value.last().start;
        if is_block(style) && block_header(text, start).contains('+') {
            return Err(input(format!(
                "{here} ends with a block scalar that keeps its final line breaks (+)"
            )));
        }
    }
    let end = entry_end(text, last, value)?;
    check_line_end(text, end)?;
    let entry = entry(key, new, target)?;
    Ok(vec![line_below(text, end, column, &entry)])
}

/// A new `key: value` of a block mapping.
fn entry(key: &str, new: &Value, target: &str) -> Result<String> {
    let key = string(key, ScalarStyle::Plain, false);
    let new = write(new, ScalarStyle::Plain, false, target)?;
    Ok(format!("{key}: {new}"))
}

fn line_below(text: &str, at: usize, column: usize, entry: &str) -> Edit {
    let at = line_end(text, at);
    (at..at, format!("\n{}{entry}", " ".repeat(column)))
}

fn in_flow(here: &str) -> crate::Error {
    input(format!(
        "{here} is a flow collection ({{}} or []), which can only have values replaced"
    ))
}

/// The column of a key that starts its line, or that follows only the `- ` of items.
fn key_column(text: &str, key: &Node) -> Option<usize> {
    let before = &text[line_start(text, key.start)..key.start];
    let dashes = before.trim_start_matches(' ');
    let is_clear = dashes.bytes().all(|b| matches!(b, b'-' | b' '))
        && !dashes.contains("--")
        && (dashes.is_empty() || dashes.ends_with(' '));
    is_clear.then_some(before.len())
}

fn follows_dash(text: &str, key: &Node) -> bool {
    key_column(text, key).is_some() && text[line_start(text, key.start)..key.start].contains('-')
}

/// Adds the first `entry` of the mapping `node`, which is `{}`. It becomes a block mapping
/// below its key or `-`, so a comment after the `{}` stays on its line. Without one, an
/// entry in an item or at the root takes the place of the `{}`.
fn fill_empty(
    text: &str,
    root: &Node,
    node: &Node,
    place: Place,
    entry: &str,
    here: &str,
) -> Result<Vec<Edit>> {
    let in_block = match place {
        Place::Root => true,
        Place::Value { map: parent, .. } | Place::Item { seq: parent } => !parent.flow,
    };
    if !in_block {
        return Err(in_flow(here));
    }
    let blank = |text: &str| text.bytes().all(|b| b == b' ');
    if !node.has_brackets() || !blank(&text[node.start + 1..node.end - 1]) {
        return Err(input(format!("{here} is not written as {{}} on one line")));
    }
    check_line_end(text, node.end)?;
    let has_comment = !text[node.end..line_end(text, node.end)].trim().is_empty();
    // The end of what comes before the `{}`, and the column of the new line.
    let (before, column) = match place {
        Place::Value { map, key } => {
            let column = key_column(text, key).ok_or_else(|| unclear(text, key.start))?;
            (colon(text, key)? + 1, column + indentation(text, root, map))
        }
        Place::Item { .. } => {
            let dash = dash(text, node)?;
            (dash + 1, dash - line_start(text, dash) + 2)
        }
        Place::Root => (line_start(text, node.start), 0),
    };
    let on_one_line = text.get(before..node.start).is_some_and(blank);
    if !on_one_line || (has_comment && matches!(place, Place::Root)) {
        return Err(unclear(text, node.start));
    }
    if has_comment || matches!(place, Place::Value { .. }) {
        Ok(vec![
            (before..node.end, String::new()),
            line_below(text, node.end, column, entry),
        ])
    } else {
        Ok(vec![(node.start..node.end, entry.to_owned())])
    }
}

/// How far block mappings are indented below their key: as next to the new one if there are
/// some in `map`, otherwise as in the rest of the file, otherwise as its sequences are, and
/// 2 when there is nothing to go by. Where it varies, the most common indentation counts.
fn indentation(text: &str, root: &Node, map: &Node) -> usize {
    let column = |at| at - line_start(text, at);
    let steps = |node: &Node, sequences: bool, counts: &mut BTreeMap<usize, usize>| {
        let Kind::Map(entries) = &node.kind else {
            return;
        };
        for (key, value) in entries {
            let first = match &value.kind {
                Kind::Map(entries) if !sequences => entries.first().map(|(key, _)| key.start),
                Kind::Seq(items) if sequences => {
                    items.first().and_then(|item| dash(text, item).ok())
                }
                _ => None,
            };
            let Some(first) = first.filter(|_| !value.flow) else {
                continue;
            };
            if line_start(text, first) > key.start && column(first) > column(key.start) {
                *counts.entry(column(first) - column(key.start)).or_default() += 1;
            }
        }
    };
    let mut near = BTreeMap::new();
    steps(map, false, &mut near);
    let (mut maps, mut sequences) = (BTreeMap::new(), BTreeMap::new());
    root.each(&mut |node| {
        steps(node, false, &mut maps);
        steps(node, true, &mut sequences);
    });
    [near, maps, sequences]
        .iter()
        .find_map(|counts| {
            let most = counts.iter().max_by_key(|(&step, &n)| (n, Reverse(step)));
            most.map(|(&step, _)| step)
        })
        .unwrap_or(2)
}

/// Deletes the first entry of an item, from its `key` to `end`, when `key` follows the `- `.
/// The `next` key moves up into its place and so stays in its column. A comment on these
/// lines could be about the whole item, and nothing may be between them and `next`.
fn delete_first(
    text: &str,
    key: &Node,
    end: usize,
    next: &Node,
    target: &str,
) -> Result<Vec<Edit>> {
    let first_line = colon(text, key)?..line_end(text, key.end);
    let last_line = end..line_end(text, end);
    // A `#` in a string that continues on the next line counts too.
    let comment = |line: &str| line.contains(" #") || line.contains("\t#");
    if !text[last_line.clone()].trim().is_empty()
        || (first_line.end < last_line.end && comment(&text[first_line]))
    {
        return Err(input(format!(
            "a comment next to {target} could belong to the whole item"
        )));
    }
    // Only the indentation of `next`, which goes away with the line break before it.
    let indent = text.get(last_line.end + 1..next.start);
    let moves_up = indent.is_some_and(|indent| {
        Some(indent.len()) == key_column(text, key) && indent.bytes().all(|b| b == b' ')
    });
    if !moves_up {
        return Err(input(format!(
            "the key after {target} is not in the same column on the next line"
        )));
    }
    colon(text, next)?;
    Ok(vec![(key.start..next.start, String::new())])
}

/// Deletes the lines from `start` (a key or a `-`) to `end`, both included.
fn delete(text: &str, start: usize, end: usize, target: &str) -> Result<Vec<Edit>> {
    let before = &text[line_start(text, start)..start];
    if !before.bytes().all(|b| b == b' ') {
        return Err(input(format!(
            "{target} does not start its line, so whole lines cannot be deleted"
        )));
    }
    check_line_end(text, end)?;
    Ok(cut_lines(text, std::iter::once(start..end).collect()))
}

/// Only blanks and a comment may follow `at` on its line.
fn check_line_end(text: &str, at: usize) -> Result<()> {
    let rest = &text[at..line_end(text, at)];
    let trimmed = rest.trim_start_matches([' ', '\t']);
    if trimmed.is_empty() || (trimmed.len() < rest.len() && trimmed.starts_with('#')) {
        Ok(())
    } else {
        Err(unclear(text, at))
    }
}

/// The `:` after a key written as `key:` on one line.
fn colon(text: &str, key: &Node) -> Result<usize> {
    let rest = &text[key.end..];
    let at = key.end + (rest.len() - rest.trim_start_matches([' ', '\t']).len());
    if text[at..].starts_with(':') {
        Ok(at)
    } else {
        Err(input(format!(
            "the key at line {} is not followed by a : on its line",
            line_number(text, key.start)
        )))
    }
}

/// The `-` of a block sequence item: before the item on its line, or on a line of its own
/// above, with only blank lines and comments between them.
fn dash(text: &str, item: &Node) -> Result<usize> {
    let missing = || {
        input(format!(
            "the - of the item at line {} was not found",
            line_number(text, item.start)
        ))
    };
    let mut start = line_start(text, item.start);
    let mut before = &text[start..item.start];
    let empty = matches!(&item.kind, Kind::Scalar(value, ScalarStyle::Plain) if value.is_empty());
    let above = !empty && before.bytes().all(|b| b == b' ');
    if above {
        loop {
            let end = start.checked_sub(1).ok_or_else(missing)?;
            start = line_start(text, end);
            before = &text[start..end];
            let line = before.trim_start_matches(' ');
            if !line.is_empty() && !line.starts_with('#') {
                break;
            }
        }
    }
    // The position of an empty item is at the end of the line of its `-`.
    let ends_line = empty || above;
    if ends_line {
        before = before.split(" #").next().unwrap_or_default();
    }
    let marker = before.trim_end_matches(' ');
    let alone = marker == "-" || marker.ends_with(" -");
    let only_dashes = marker.bytes().all(|b| matches!(b, b'-' | b' '));
    let spaced = ends_line || marker.len() < before.len();
    let in_flow = item.flow && !item.has_brackets();
    if in_flow || item.anchor != 0 || item.tag || !alone || !only_dashes || !spaced {
        return Err(missing());
    }
    Ok(start + marker.len() - 1)
}

fn entry_end(text: &str, key: &Node, value: &Node) -> Result<usize> {
    match end(text, value)? {
        Some(end) => Ok(end),
        None => Ok(colon(text, key)? + 1),
    }
}

fn item_end(text: &str, item: &Node) -> Result<usize> {
    match end(text, item)? {
        Some(end) => Ok(end),
        None => Ok(dash(text, item)? + 1),
    }
}

/// Where `node`'s text ends, or `None` for an empty node, which has no text.
fn end(text: &str, node: &Node) -> Result<Option<usize>> {
    match &node.kind {
        _ if node.has_brackets() => Ok(Some(node.end)),
        Kind::Scalar(value, style) if is_block(*style) => {
            block_end(text, node.start, *style, value)
                .map(Some)
                .ok_or_else(|| {
                    input(format!(
                        "the end of the block scalar at line {} is unclear",
                        line_number(text, node.start)
                    ))
                })
        }
        Kind::Scalar(..) if node.start == node.end => {
            if node.anchor != 0 || node.tag {
                return Err(unclear(text, node.start));
            }
            Ok(None)
        }
        Kind::Scalar(..) | Kind::Alias(_) => Ok(Some(node.end)),
        Kind::Map(entries) => match entries.last() {
            Some((key, value)) => entry_end(text, key, value).map(Some),
            None => Err(unclear(text, node.start)),
        },
        Kind::Seq(items) => match items.last() {
            Some(item) => item_end(text, item).map(Some),
            None => Err(unclear(text, node.start)),
        },
    }
}

/// A block scalar's indicators, such as `|-`.
fn block_header(text: &str, start: usize) -> &str {
    let line = &text[start..line_end(text, start)];
    line.split([' ', '\t', '#']).next().unwrap_or_default()
}

/// The end of a block scalar's last line of content, found by its indentation. Final blank
/// lines are left out, even the ones `+` keeps. `None` when the header sets the indentation
/// itself or when a literal scalar's lines do not match its value.
fn block_end(text: &str, start: usize, style: ScalarStyle, value: &str) -> Option<usize> {
    if block_header(text, start).contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let header_end = line_end(text, start);
    let content = value.trim_matches('\n');
    if content.is_empty() {
        return Some(header_end);
    }
    let body = text.get(header_end + 1..)?;
    let spaces = |line: &str| line.len() - line.trim_start_matches(' ').len();
    let indent = spaces(
        body.lines()
            .find(|line| !line.trim_matches(' ').is_empty())?,
    );
    let (mut at, mut end, mut found) = (header_end + 1, header_end, Vec::new());
    for line in body.split('\n') {
        if spaces(line) >= indent && line.len() > indent {
            end = at + line.len();
            found.push(&line[indent..]);
        } else if line.trim_matches(' ').is_empty() {
            found.push("");
        } else {
            break;
        }
        at += line.len() + 1;
    }
    let literal = found.join("\n");
    (indent > 0 && (style == ScalarStyle::Folded || literal.trim_matches('\n') == content))
        .then_some(end)
}

fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

/// `value` as YAML text. A string keeps the quote `style` when it can.
fn write(value: &Value, style: ScalarStyle, flow: bool, target: &str) -> Result<String> {
    Ok(match value {
        Value::Null => "null".to_owned(),
        Value::Bool(value) => value.to_string(),
        Value::Number(number) => {
            let text = number.to_string();
            // YAML 1.1 reads `1e100` as text; `1.0e+100` is a number in every version.
            match text.split_once('e') {
                Some((digits, power)) => format!(
                    "{digits}{}e{}{power}",
                    if digits.contains('.') { "" } else { ".0" },
                    if power.starts_with(['-', '+']) {
                        ""
                    } else {
                        "+"
                    },
                ),
                None => text,
            }
        }
        Value::String(text) => string(text, style, flow),
        Value::Array(items) if items.is_empty() => "[]".to_owned(),
        Value::Object(map) if map.is_empty() => "{}".to_owned(),
        _ => {
            return Err(input(format!(
                "the new value for {target} is not empty; only text, numbers, true, false, null, {{}} and [] can be written"
            )))
        }
    })
}

/// A string in the quote `style` when that reads back as the same string in YAML 1.1 and
/// 1.2, otherwise in double quotes.
fn string(text: &str, style: ScalarStyle, flow: bool) -> String {
    match style {
        ScalarStyle::Plain if plain_is_safe(text, flow) => text.to_owned(),
        ScalarStyle::SingleQuoted if text.chars().all(is_printable) => {
            format!("'{}'", text.replace('\'', "''"))
        }
        _ => {
            let mut result = String::from('"');
            for c in text.chars() {
                match c {
                    '"' => result += "\\\"",
                    '\\' => result += "\\\\",
                    '\n' => result += "\\n",
                    '\r' => result += "\\r",
                    '\t' => result += "\\t",
                    c if is_printable(c) => result.push(c),
                    c if (c as u32) < 0x100 => result += &format!("\\x{:02X}", c as u32),
                    c => result += &format!("\\u{:04X}", c as u32),
                }
            }
            result + "\""
        }
    }
}

/// Whether `c` can be in a one-line scalar as it is. Tabs and the line separators YAML 1.1
/// and 1.2 disagree on are not.
fn is_printable(c: char) -> bool {
    !c.is_control()
        && !matches!(
            c,
            '\u{2028}' | '\u{2029}' | '\u{feff}' | '\u{fffe}' | '\u{ffff}'
        )
}

fn plain_is_safe(text: &str, flow: bool) -> bool {
    let odd = |c: char| !is_printable(c) || (c.is_whitespace() && c != ' ');
    !(text.is_empty()
        || text.starts_with(|c| "-?:,[]{}#&*!|>'\"%@` ".contains(c))
        || text.starts_with("...")
        || text.ends_with([':', ' '])
        || text.contains(": ")
        || text.contains(" #")
        || text.contains(odd)
        || (flow && text.contains(|c| ",[]{}:?#".contains(c)))
        || reads_as_other_type(text))
}

/// Plain text that is not a string in YAML 1.1 or 1.2: null, booleans, `<<`, `=`, numbers
/// (with the `,` and the leading zeros that Ruby accepts too), and dates.
static OTHER_TYPE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?xi)^(?:
            ~ | null | true | false | yes | no | on | off | y | n | << | =
            | [-+]?(?:
                0b[01_]+ | 0o[0-7_]+ | 0x[0-9a-f_]+
                | [0-9](?:[0-9_]|,[0-9])*(?:\.[0-9_]*)?(?:e[-+]?[0-9]+)?
                | \.[0-9][0-9_]*(?:e[-+]?[0-9]+)?
                | [0-9][0-9_]*(?::[0-5]?[0-9])+(?:\.[0-9_]*)?
                | \.inf | \.nan
            )
            | [0-9]{4}-[0-9]{1,2}-[0-9]{1,2}(?:
                (?:t|[\ \t]+)[0-9]{1,2}:[0-9]{1,2}:[0-9]{1,2}(?:\.[0-9]*)?
                [\ \t]*(?:z|[-+][0-9]{1,2}(?::?[0-9]{2})?)?
            )?
        )$",
    )
    .expect("a valid pattern")
});

/// Whether some YAML 1.1 or 1.2 reader could take plain `text` for something other than a
/// string. It accepts everything `OTHER_TYPE` does, and more: new text in quotes is always
/// right, so text that only looks like a number (`1.2.3`) counts too.
fn reads_as_other_type(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "~" | "null" | "true" | "false" | "yes" | "no" | "on" | "off" | "y" | "n" | "<<" | "="
    ) {
        return true;
    }
    let body = lower.strip_prefix(['+', '-']).unwrap_or(&lower);
    let only = |text: &str, allowed: &str| text.chars().all(|c| allowed.contains(c));
    let radix = |prefix: &str, digits: &str| {
        body.strip_prefix(prefix)
            .is_some_and(|rest| only(rest, digits))
    };
    let date = body.len() > 5
        && body.bytes().take(4).all(|b| b.is_ascii_digit())
        && body.as_bytes()[4] == b'-'
        && body.as_bytes()[5].is_ascii_digit();
    let (digits, power) = body.split_once('e').unwrap_or((body, ""));
    let power = power.strip_prefix(['+', '-']).unwrap_or(power);
    matches!(body, ".inf" | ".nan")
        || radix("0x", "0123456789abcdef_")
        || radix("0o", "01234567_")
        || radix("0b", "01_")
        || date
        || (!digits.is_empty() && only(digits, "0123456789_.,:") && only(power, "0123456789_"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn key(name: &str) -> Part {
        Part::Key(name.to_owned())
    }

    #[test]
    fn sets_and_deletes_run_in_order_with_shifting_indices() {
        let text = "# ğ\nl:\n- a # one\n- b # two\n# about c\n- c # three\n- d\nk: 1\n";
        let item = |n| vec![key("l"), Part::Index(n)];
        let mutations = [
            (item(-1), Some(json!("dört 😀"))),
            (item(0), None),
            (item(0), Some(json!("bir"))),
            (item(-2), None),
            (item(-1), Some(json!("son"))),
            (vec![key("m")], Some(json!(5))),
            (vec![key("k")], None),
            (vec![key("m")], Some(json!(true))),
        ];
        let after = apply(text, &mutations).unwrap();
        assert_eq!(after, "# ğ\nl:\n- bir # two\n# about c\n- son\nm: true\n");
    }

    #[test]
    fn a_refusal_part_way_returns_no_text() {
        let mutations = [
            (vec![key("a")], Some(json!(2))),
            (vec![key("b")], Some(json!(2))),
        ];
        let error = apply("a: 1\nb: &x 1\n", &mutations).unwrap_err();
        assert_eq!(error.message, "b has an anchor");
    }

    #[test]
    fn every_scalar_position_holds_the_scalar() {
        for text in [
            "# ğ 😀\n\"anahtar ı\" : 'it''s ş'   # x 😀\n日本: \"tır\\\"nak 😀\" # ş\n",
            "f: {ad: \"ş\", 'b' : [1, \"ğ\" , 3], c: 'x' } # son ğ\nn: 1\n",
            "a: &x !!str \"ğ\" # c\nb: !!str değer # d\nc: &y\n  # why\n  'z'\n",
            "a: one ğ\n  two\n\n  three # c\nb: \"x\n  y\" # d\n",
            "- - a\n  - 'ş'\n-   c: \"1\"\n    d: e",
        ] {
            let mut seen = 0;
            parse(text).unwrap().each(&mut |node| {
                let Kind::Scalar(value, style) = &node.kind else {
                    return;
                };
                let token = &text[node.start..node.end];
                match style {
                    ScalarStyle::Plain => {
                        assert!(token.split_whitespace().eq(value.split_whitespace()))
                    }
                    _ => assert_eq!(read(token).unwrap(), json!(value), "{token}"),
                }
                seen += 1;
            });
            assert!(seen > 3, "{text}");
        }
    }

    #[test]
    fn block_scalars_end_at_their_last_line_of_content() {
        for (text, content) in [
            ("a: |\n  x\n\n\n# c\nb: 1\n", "|\n  x"),
            ("a: |+\n  x\n\n\nb: 1\n", "|+\n  x"),
            (
                "a: >\n  x\n\n  # inside\n # outside\nb: 1\n",
                ">\n  x\n\n  # inside",
            ),
            ("a: | # ğ header\n  ş\nb: 1\n", "| # ğ header\n  ş"),
            (
                "a:\n  b: |\n\n    ğ\n      y\n\n  # sib\n  c: 1\n",
                "|\n\n    ğ\n      y",
            ),
            ("a: |\n  x", "|\n  x"),
            ("a: |\nb: 1\n", "|"),
            ("a: |\n  x\n    \nb: 1\n", "|\n  x\n    "),
        ] {
            let mut found = None;
            let root = parse(text).unwrap();
            root.each(&mut |node| {
                if matches!(&node.kind, Kind::Scalar(_, style) if is_block(*style)) {
                    found = Some(&text[node.start..end(text, node).unwrap().unwrap()]);
                }
            });
            assert_eq!(found, Some(content), "{text:?}");
        }
    }

    #[test]
    fn each_empty_item_finds_its_own_dash() {
        let text = "l:\n- # one\n# c\n\n-   # two\n-\n-\n  # ğ\n  - a\n- - x\n  -\n";
        let root = parse(text).unwrap();
        let Kind::Seq(items) = &find(&root, &[key("l")]).unwrap().kind else {
            panic!("not a sequence");
        };
        let lines = |items: &[Node]| -> Vec<usize> {
            let dashes = items.iter().map(|item| dash(text, item).unwrap());
            dashes.map(|at| line_number(text, at)).collect()
        };
        assert_eq!(lines(items), [2, 5, 6, 7, 10]);
        let Kind::Seq(nested) = &items[4].kind else {
            panic!("not a sequence");
        };
        assert_eq!(lines(nested), [10, 11]);
    }

    /// Text that is put in quotes because of `OTHER_TYPE` must not be written without them.
    #[test]
    fn other_types_are_always_written_in_quotes() {
        for text in [
            "~",
            "Null",
            "TRUE",
            "no",
            "Off",
            "y",
            "N",
            "<<",
            "=",
            "0",
            "-12",
            "+12",
            "007",
            "08",
            "0o17",
            "-0o17",
            "0x1F",
            "0b101",
            "1_000",
            "1,000",
            "1.5",
            "-.5",
            "5.",
            "1e3",
            "1E-3",
            "1_0e3",
            "1.5e+3",
            "12:34",
            "08:00",
            "190:20:30.15",
            ".inf",
            "-.INF",
            ".NaN",
            "2001-12-14",
            "2001-1-1",
            "2001-12-14t21:59:43.10-05:00",
            "2001-12-14 21:59:43",
            "2001-12-14 21:59:43.10 -5",
            "2001-12-14T21:59:43Z",
        ] {
            assert!(OTHER_TYPE.is_match(text), "{text}");
            assert!(!plain_is_safe(text, false), "{text}");
        }
        for text in [
            "",
            "a",
            "no way",
            "nope",
            "1.2.3",
            "v1",
            "1.27-alpine",
            "10m",
            "2001-12",
            "12:99",
            "1-2",
            ".",
            "-",
            "+",
            "e5",
            "0xyz",
            "0b2",
            "1,",
            "16:9:",
            "2001-12-14x",
            "...",
            "=1",
            "_1",
            "1 2",
            "127.0.0.1",
            "nulls",
            "on:",
        ] {
            assert!(!OTHER_TYPE.is_match(text), "{text}");
        }
        // Random text from the characters that such values are made of.
        let mut random = data::tests::Random(3);
        let chars: Vec<char> = "0123456789abefnotxyzINF+-_.,:~=< TZ".chars().collect();
        let mut seen = 0;
        for _ in 0..200_000 {
            let text: String = (0..1 + random.below(7))
                .map(|_| chars[random.below(chars.len())])
                .collect();
            if OTHER_TYPE.is_match(&text) {
                assert!(!plain_is_safe(&text, false), "{text}");
                seen += 1;
            }
        }
        assert!(seen > 1000, "{seen}");
    }

    /// Random sequences on the fixtures: one call gives the same text as one call per
    /// mutation, and the value `data::mutate` gives.
    #[test]
    fn random_sequences_match_mutate() {
        let mut random = data::tests::Random(7);
        let mut applied = 0;
        for text in [
            include_str!("../tests/fixtures/data/compose.yaml"),
            include_str!("../tests/fixtures/data/workflow.yml"),
            include_str!("../tests/fixtures/data/locale.yaml"),
        ] {
            let text = &text.replace("\r\n", "\n");
            for _ in 0..60 {
                let (mut value, mut steps) = (read(text).unwrap(), text.clone());
                let mut sequence = Vec::new();
                for _ in 0..12 {
                    let mutation = random.mutation(&value);
                    if let Ok(next) = apply(&steps, std::slice::from_ref(&mutation)) {
                        let (path, new) = mutation.clone();
                        data::mutate(&mut value, &path, new).unwrap();
                        assert!(same(&read(&next).unwrap(), &value));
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
