//! `--a11y[=CSS]`: the accessibility tree as indented `role "name"` lines.

use super::*;
use serde::{Deserialize, Deserializer};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    rc::Rc,
};

/// Nodes printed.
pub(super) const MAX_NODES: usize = 5_000;
const TEXT_CHARS: usize = 120;
/// Deeper levels are not indented further.
const MAX_INDENT: usize = 40;
/// Elements outside the tree that are searched for parts that are in it.
const MAX_OUTSIDE: usize = 500;
/// Matches that `--click-role` lists if there are several; at least 2.
const MAX_MATCHES: usize = 5;
/// What browsers show for each character of a masked field (`-webkit-text-security`:
/// disc, which password fields use, circle and square).
const MASKS: [char; 3] = ['•', '◦', '■'];
/// Properties printed when they are true.
const FLAGS: [&str; 8] = [
    "focused",
    "disabled",
    "required",
    "readonly",
    "multiselectable",
    "selected",
    "modal",
    "busy",
];
/// Properties printed with their value.
const SETTINGS: [&str; 6] = [
    "checked", "pressed", "expanded", "invalid", "hasPopup", "level",
];

#[derive(Default, Deserialize)]
#[serde(default)]
struct Tree {
    nodes: Vec<Node>,
}

/// The fields of an `AXNode` that are used. Large pages have hundreds of thousands of
/// nodes, so nothing else is kept, not even while the reply is parsed.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Node {
    node_id: Box<str>,
    parent_id: Option<Box<str>>,
    child_ids: Box<[Box<str>]>,
    #[serde(rename = "backendDOMNodeId")]
    dom_id: Option<i64>,
    ignored: bool,
    #[serde(deserialize_with = "ax_text")]
    role: Option<Box<str>>,
    #[serde(deserialize_with = "ax_text")]
    name: Option<Box<str>>,
    #[serde(deserialize_with = "ax_value")]
    value: Value,
    /// Only the ones that are looked up.
    #[serde(deserialize_with = "ax_properties")]
    properties: Properties,
}

/// An `AXValue`, which wraps each value of a node.
#[derive(Deserialize)]
struct Wrapped {
    #[serde(default)]
    value: Value,
}

fn ax_value<'de, D: Deserializer<'de>>(from: D) -> std::result::Result<Value, D::Error> {
    Ok(Wrapped::deserialize(from)?.value)
}

fn ax_text<'de, D: Deserializer<'de>>(from: D) -> std::result::Result<Option<Box<str>>, D::Error> {
    Ok(match ax_value(from)? {
        Value::String(text) => Some(text.into()),
        _ => None,
    })
}

type Properties = Box<[(&'static str, Value)]>;

fn ax_properties<'de, D: Deserializer<'de>>(from: D) -> std::result::Result<Properties, D::Error> {
    #[derive(Deserialize)]
    struct Property<'a> {
        #[serde(borrow)]
        name: Cow<'a, str>,
        value: Wrapped,
    }
    let all = Vec::<Property>::deserialize(from)?;
    Ok(all
        .into_iter()
        .filter_map(|property| {
            let mut used = FLAGS.iter().chain(&SETTINGS).chain(&["editable"]);
            let name = used.find(|name| **name == property.name)?;
            Some((*name, property.value.value))
        })
        .collect())
}

pub(super) fn section(
    tab: &mut Tab,
    selector: Option<&str>,
    redactor: Option<&flow::Redactor>,
) -> Result<Vec<String>> {
    section_with_refs(tab, selector, None, redactor)
}

pub(super) fn section_with_refs(
    tab: &mut Tab,
    selector: Option<&str>,
    mut refs: Option<&mut refs::Snapshot>,
    redactor: Option<&flow::Redactor>,
) -> Result<Vec<String>> {
    if let Some(snapshot) = &mut refs {
        snapshot.begin(refs::document(tab)?)?;
    }
    let (groups, complete) = trees(tab, selector, "--a11y")?;
    let document = refs.as_deref().and_then(refs::Snapshot::document);
    let plain = settled_values(tab, false, document)?;
    let (lines, total) = render(
        &groups,
        plain,
        redactor,
        &mut |id| is_password(tab, id),
        &mut |entry, line| {
            if let (Some(snapshot), Some(id)) = (&mut refs, entry.node.dom_id) {
                if interactive_role(entry.role) {
                    line.push_str(&snapshot.label(id));
                }
            }
        },
    )?;
    if let Some(snapshot) = refs {
        snapshot.check_document(tab)?;
    }
    let label = selector.map_or(String::new(), |selector| {
        format!(" {}", flow::redact_field(redactor, selector))
    });
    let mut section = vec![format!("--- a11y{label}: {} ---", plural(total, "node"))];
    section.extend(lines);
    if total > MAX_NODES {
        section.push(format!(
            "(+{}: narrow with --a11y=CSS)",
            plural(total - MAX_NODES, "more node")
        ));
    } else if !complete {
        section.push(format!(
            "(stopped after {MAX_OUTSIDE} elements outside the tree: choose an inner element)"
        ));
    } else if total == 0 {
        section.push("(nothing here is exposed to assistive technology)".into());
    }
    Ok(section)
}

fn interactive_role(role: &str) -> bool {
    matches!(
        role,
        "button"
            | "checkbox"
            | "combobox"
            | "link"
            | "listbox"
            | "menuitem"
            | "menuitemcheckbox"
            | "menuitemradio"
            | "option"
            | "radio"
            | "searchbox"
            | "slider"
            | "spinbutton"
            | "switch"
            | "tab"
            | "textbox"
            | "treeitem"
            | "DisclosureTriangle"
    )
}

fn trees(tab: &mut Tab, selector: Option<&str>, flag: &str) -> Result<(Vec<Vec<Node>>, bool)> {
    tab.allow_large_messages();
    let limit = format!("{flag}: the accessibility tree is too large: narrow with {flag}=CSS");
    if let Some(selector) = selector {
        return subtree(tab, selector, flag, &limit);
    }
    let tree = nodes(tab, "Accessibility.getFullAXTree", json!({}), &limit)?;
    Ok((vec![tree], true))
}

fn settled_values(
    tab: &mut Tab,
    interactive: bool,
    mut document: Option<&refs::Document>,
) -> Result<Vec<String>> {
    let since = Instant::now();
    loop {
        match plain_values(tab, interactive, document.take()) {
            // An error from the browser starts with the method: the page was just
            // replaced.
            Err(e)
                if e.reason.is_none()
                    && ["Page.", "Runtime."]
                        .iter()
                        .any(|d| e.message.starts_with(d))
                    && since.elapsed() < SETTLE
                    && Instant::now() < tab.deadline =>
            {
                tab.pause(50)?;
            }
            result => return result,
        }
    }
}

pub(super) fn interactive(
    tab: &mut Tab,
    selector: Option<&str>,
    refs: &mut refs::Snapshot,
    changes: bool,
    redactor: Option<&flow::Redactor>,
) -> Result<Vec<String>> {
    let (document, rows) = interactive_rows(tab, selector, redactor)?;
    refs.interactive(document, selector, changes, rows)
}

pub(super) fn interactive_rows(
    tab: &mut Tab,
    selector: Option<&str>,
    redactor: Option<&flow::Redactor>,
) -> Result<(refs::Document, Vec<refs::ControlRow>)> {
    let document = refs::document(tab)?;
    let (groups, complete) = trees(tab, selector, "--interactive")?;
    let plain = settled_values(tab, true, Some(&document))?;
    let rows = controls(&groups, plain, redactor, &mut |id| is_password(tab, id))?;
    // A partial tree would report omissions as removals and invalidate live refs.
    if !complete || rows.len() > MAX_NODES {
        return Err(failed(
            "--interactive: too many elements, narrow with --interactive=CSS",
        ));
    }
    if refs::document(tab)? != document {
        return Err(because(
            "not_found",
            failed("the page changed; take a new --interactive snapshot in this tab"),
        ));
    }
    Ok((document, rows))
}

fn controls(
    groups: &[Vec<Node>],
    plain: Vec<String>,
    redactor: Option<&flow::Redactor>,
    password: &mut dyn FnMut(Option<i64>) -> Result<bool>,
) -> Result<Vec<refs::ControlRow>> {
    let mut password = once(password);
    let secrets = find_secrets(groups, plain, &mut password, true)?;
    let mut rows = Vec::new();
    let mut seen = HashSet::new();
    walk(groups, &secrets, &mut |entry| {
        let hidden = entry.is_hidden(&mut password)?;
        let Some(id) = entry.node.dom_id else {
            return Ok(hidden);
        };
        if rows.len() <= MAX_NODES && interactive_role(entry.role) && seen.insert(id) {
            // Attach the toggle state to the role, before any page-supplied
            // text. An ordinary button has no suffix, even if its name is "-".
            let pressed = match property(entry.node, "pressed") {
                Value::Bool(true) => Some('+'),
                Value::Bool(false) => Some('-'),
                Value::String(value) => match value.as_str() {
                    "true" => Some('+'),
                    "false" => Some('-'),
                    "mixed" => Some('~'),
                    _ => None,
                },
                _ => None,
            };
            let row = |name: &str, redactor| {
                let mut row = entry.role.to_owned();
                if let Some(sign) = pressed {
                    row.push(sign);
                }
                if !name.is_empty() {
                    row.push(' ');
                    row.push_str(name);
                }
                row.push_str(&states_except(
                    entry.node,
                    pressed.map(|_| "pressed"),
                    redactor,
                ));
                row
            };
            let baseline = row(entry.name, None);
            let redacted = redactor.map(|redactor| {
                row(
                    &display_name(entry.node, &secrets, redactor),
                    Some(redactor),
                )
            });
            rows.push(refs::ControlRow {
                node: id,
                baseline,
                redacted,
            });
        }
        Ok(hidden)
    })?;
    Ok(rows)
}

/// Diff two password-redacted `--a11y` sections (ignoring their header lines).
pub fn changes(selector: Option<&str>, before: &[String], after: &[String]) -> Vec<String> {
    let before: Vec<&str> = before
        .get(1..)
        .unwrap_or(&[])
        .iter()
        .map(String::as_str)
        .collect();
    let after: Vec<&str> = after
        .get(1..)
        .unwrap_or(&[])
        .iter()
        .map(String::as_str)
        .collect();
    let label = selector.map_or(String::new(), |selector| format!(" {selector}"));
    let mut section = vec![format!("--- a11y changes{label} ---")];
    let diff = similar::TextDiff::from_slices(&before, &after);
    for change in diff.iter_all_changes() {
        match change.tag() {
            similar::ChangeTag::Delete => section.push(format!("- {}", change.value())),
            similar::ChangeTag::Insert => section.push(format!("+ {}", change.value())),
            similar::ChangeTag::Equal => {}
        }
    }
    if section.len() == 1 {
        section.push("(no changes)".into());
    }
    section
}

/// `too_large` is the error for a reply that is too large.
fn nodes(tab: &mut Tab, method: &str, params: Value, too_large: &str) -> Result<Vec<Node>> {
    match tab.call_as::<Tree>(method, params) {
        Ok(tree) => Ok(tree.nodes),
        Err(e) if e.message.contains("Space limit exceeded") => {
            Err(because("browser", failed(too_large)))
        }
        Err(e) => Err(e),
    }
}

/// The trees below the first match; several when the element itself is not in the
/// accessibility tree (`role=none`). `false` when the search for them stopped early.
fn subtree(
    tab: &mut Tab,
    selector: &str,
    flag: &str,
    limit: &str,
) -> Result<(Vec<Vec<Node>>, bool)> {
    let quoted = serde_json::to_string(selector)?;
    let found = tab.call(
        "Runtime.evaluate",
        json!({"expression": format!("document.querySelector({quoted})")}),
    )?;
    if let Some(exception) = found.get("exceptionDetails") {
        let text = exception["exception"]["description"]
            .as_str()
            .unwrap_or_default();
        return Err(invalid_selector(
            failed(format!("page script failed: {text}")),
            flag,
            &quoted,
        ));
    }
    let Some(object) = found["result"]["objectId"].as_str() else {
        return Err(because(
            "not_found",
            input(format!("{flag}: no element matches {selector}")),
        ));
    };
    let mut waiting = vec![json!({"objectId": object})];
    let mut groups = Vec::new();
    let mut outside = 0;
    while let Some(mut query) = waiting.pop() {
        let tree = nodes(tab, "Accessibility.queryAXTree", query.clone(), limit)?;
        if !tree.is_empty() {
            groups.push(tree);
            continue;
        }
        if outside == MAX_OUTSIDE {
            return Ok((groups, false));
        }
        outside += 1;
        query["depth"] = json!(1);
        query["pierce"] = json!(true);
        let mut described = tab.call("DOM.describeNode", query)?;
        let node = &mut described["node"];
        if hides_value(node) {
            continue;
        }
        // A shadow tree replaces the children; its slots hold the ones that show.
        let shadow = node["shadowRoots"].as_array().and_then(|roots| {
            roots
                .iter()
                .find(|root| root["shadowRootType"] != "user-agent")
        });
        let inner = match shadow {
            Some(root) => vec![root["backendNodeId"].clone()],
            None => node["children"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|child| child["backendNodeId"].clone())
                .collect(),
        };
        waiting.extend(
            inner
                .into_iter()
                .rev()
                .map(|id| json!({"backendNodeId": id})),
        );
    }
    Ok((groups, true))
}

/// Whether the value of this DOM node must not be printed. An unreadable node may be a
/// password field that was just replaced, so it counts as one.
fn is_password(tab: &mut Tab, id: Option<i64>) -> Result<bool> {
    let Some(id) = id else {
        return Ok(true);
    };
    match tab.call("DOM.describeNode", json!({"backendNodeId": id})) {
        Ok(described) => Ok(hides_value(&described["node"])),
        Err(e) if Instant::now() >= tab.deadline => Err(e),
        Err(_) => Ok(true),
    }
}

/// A password input, also while a "show password" button has made it a text input, as
/// far as `autocomplete` tells.
fn hides_value(node: &Value) -> bool {
    let attributes = node["attributes"].as_array().map_or(&[][..], Vec::as_slice);
    let has = |name: &str, wanted: &[&str]| {
        attributes.chunks(2).any(|pair| {
            pair[0] == name
                && pair.get(1).and_then(Value::as_str).is_some_and(|value| {
                    value
                        .split_ascii_whitespace()
                        .any(|word| wanted.iter().any(|w| w.eq_ignore_ascii_case(word)))
                })
        })
    };
    let name = node["nodeName"].as_str().unwrap_or_default();
    name.eq_ignore_ascii_case("input")
        && (has("type", &["password"])
            || has("autocomplete", &["current-password", "new-password"]))
}

/// `{state, values}`: the values of secret fields that the browser does not mask in the
/// tree. Those are fields that CSS masks, and inputs that are a password only by their
/// `autocomplete`. They can be anywhere, also outside the tree: the name of another
/// element can repeat a value, and so can the text below a field that is not in the
/// tree. Scripts cannot look into closed shadow roots.
pub(super) const PLAIN_VALUES: &str = r#"(interactive=>{
const get=(type,key)=>Object.getOwnPropertyDescriptor(type.prototype,key).get;
const shadowOf=get(Element,'shadowRoot'),textOf=get(Node,'textContent');
const has=Element.prototype.hasAttribute,values=new Set(),roots=[document];
const other=/^(button|checkbox|color|file|hidden|image|password|radio|range|reset|submit)$/;
const password=/(^|\s)(current|new)-password(\s|$)/i;
for(const root of roots){
 const all=(root===document?Document:DocumentFragment).prototype.querySelectorAll;
 for(const e of all.call(root,'*')){
  const inner=shadowOf.call(e);
  if(inner)roots.push(inner);
  const isInput=e instanceof HTMLInputElement;
  const isField=isInput||e instanceof HTMLTextAreaElement;
   if(interactive&&isInput&&e.type==='password'&&e.value)values.add(e.value);
  if(isInput?other.test(e.type):!isField&&!has.call(e,'contenteditable'))continue;
  const mask=getComputedStyle(e).getPropertyValue('-webkit-text-security');
  const named=isInput&&password.test(e.getAttribute('autocomplete')??'');
  if(!named&&(!mask||mask==='none'))continue;
  const value=isField?e.value:textOf.call(e);
  if(!value)continue;
  values.add(value);
  if(isInput&&e.type==='number')values.add(String(e.valueAsNumber))}}
return{state:'found',values:[...values]}})"#;

/// See `PLAIN_VALUES`. The values are only compared, never printed. Without a complete
/// answer, this is an error, so that nothing is printed unchecked.
fn plain_values(
    tab: &mut Tab,
    interactive: bool,
    document: Option<&refs::Document>,
) -> Result<Vec<String>> {
    let mut seen = World::new().eval_with_document(
        tab,
        &format!("{PLAIN_VALUES}({interactive})"),
        document,
    )?;
    if seen["state"] != "found" {
        return Err(failed("Runtime.evaluate: the page was replaced"));
    }
    Ok(serde_json::from_value(seen["values"].take())?)
}

/// The values of secret fields, each on one line, the longest first.
#[derive(Default)]
pub(super) struct Secrets(Vec<String>);

impl Secrets {
    /// Shorter values are common in ordinary text, so only whole words are hidden.
    /// Otherwise, the gaps in the text would tell the value.
    const MIN_PART: usize = 4;

    pub(super) fn new(values: Vec<String>) -> Self {
        let mut values: Vec<String> = values
            .iter()
            .map(|value| flat(value, usize::MAX))
            .filter(|value| !value.chars().all(|c| MASKS.contains(&c)))
            .collect();
        values.sort_unstable_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        values.dedup();
        Self(values)
    }

    /// The function `text` without these values.
    fn text(&self, raw: &str) -> String {
        network::clip(&self.full(raw), TEXT_CHARS)
    }

    /// The function `full` without these values. They are looked for in the whole text,
    /// as a part of one could be left after it is shortened.
    pub(super) fn full(&self, raw: &str) -> String {
        if self.0.is_empty() {
            return full(raw);
        }
        let text = flat(raw, usize::MAX);
        // All are found before any is replaced: one value can end with the start of
        // another one.
        let mut hidden = vec![false; text.len()];
        for secret in &self.0 {
            Self::mark(&text, secret, &mut hidden);
        }
        let mut out = String::new();
        let mut inside = false;
        for (at, c) in text.char_indices() {
            if !hidden[at] {
                out.push(c);
            } else if !inside {
                out.push_str("•••");
            }
            inside = hidden[at];
        }
        full(&out)
    }

    /// Sets `hidden` for the bytes of `text` that belong to `secret`.
    fn mark(text: &str, secret: &str, hidden: &mut [bool]) {
        let part = secret.chars().count() >= Self::MIN_PART;
        let mut from = 0;
        while let Some(at) = text[from..].find(secret).map(|found| from + found) {
            let end = at + secret.len();
            // What a longer value hides is not a part of this word.
            let in_word = |next: Option<(usize, char)>| {
                next.is_some_and(|(at, c)| !hidden[at] && c.is_alphanumeric())
            };
            let before = text[..at].char_indices().next_back();
            let after = text[end..].chars().next().map(|c| (end, c));
            if part || !in_word(before) && !in_word(after) {
                hidden[at..end].fill(true);
            }
            // The next one can start inside this one.
            from = at + text[at..].chars().next().map_or(1, char::len_utf8);
        }
    }
}

fn text(raw: &str) -> String {
    network::clip(&full(raw), TEXT_CHARS)
}

/// Text on one line, not shortened. A run of mask characters is a masked value, so its
/// length and the character are hidden too.
fn full(raw: &str) -> String {
    let mut out = String::new();
    let mut run = 0;
    for c in raw.chars() {
        run = if MASKS.contains(&c) { run + 1 } else { 0 };
        if run == 2 {
            out.pop();
            out.push_str("•••");
        } else if run < 2 {
            out.push(c);
        }
    }
    flat(&out, usize::MAX)
}

fn property<'a>(node: &'a Node, name: &str) -> &'a Value {
    node.properties
        .iter()
        .find(|(found, _)| *found == name)
        .map_or(&Value::Null, |(_, value)| value)
}

fn states(node: &Node) -> String {
    states_except(node, None, None)
}

fn states_except(node: &Node, skip: Option<&str>, redactor: Option<&flow::Redactor>) -> String {
    let mut out = String::new();
    for name in FLAGS {
        // The page itself is nearly always focused.
        if property(node, name) == true
            && !(name == "focused" && node.role.as_deref() == Some("RootWebArea"))
        {
            out.push_str(&format!(" {name}"));
        }
    }
    for name in SETTINGS {
        if Some(name) == skip {
            continue;
        }
        let value = match property(node, name) {
            Value::Null => continue,
            Value::String(value) if matches!(value.as_str(), "true" | "false" | "mixed") => {
                value.clone()
            }
            Value::String(value) => flat(&flow::redact_field(redactor, value), 20),
            value => value.to_string(),
        };
        if name != "invalid" || value != "false" {
            out.push_str(&format!(" {name}={value}"));
        }
    }
    out
}

fn display_name(node: &Node, secrets: &Secrets, redactor: &flow::Redactor) -> String {
    let name = secrets.full(node.name.as_deref().unwrap_or_default());
    network::clip(&redactor.redact(name), TEXT_CHARS)
}

/// A node that is printed, with its shortened texts.
struct Entry<'a> {
    node: &'a Node,
    depth: usize,
    role: &'a str,
    name: &'a str,
    /// ` value=…`, or nothing.
    shown: &'a str,
    /// The value may belong to a password field.
    check_value: bool,
    /// The value is shown as mask characters.
    masked: bool,
    /// There are nodes below it, unless its value is hidden.
    more: bool,
}

impl Entry<'_> {
    /// Whether its value and all nodes below it must be hidden. `password` tells that
    /// for the value of a DOM node.
    fn is_hidden(&self, password: &mut dyn FnMut(Option<i64>) -> Result<bool>) -> Result<bool> {
        Ok(self.check_value && (self.masked || password(self.node.dom_id)?))
    }
}

/// `password` that asks only once about each DOM node.
fn once<'a>(
    password: &'a mut dyn FnMut(Option<i64>) -> Result<bool>,
) -> impl FnMut(Option<i64>) -> Result<bool> + 'a {
    let mut known = HashMap::new();
    move |id| {
        if let Some(&hidden) = known.get(&id) {
            return Ok(hidden);
        }
        let hidden = password(id)?;
        known.insert(id, hidden);
        Ok(hidden)
    }
}

/// `plain` and the hidden values in the tree, also of fields that scripts cannot see. A
/// name can repeat the value of a later field, so this comes before any output. After
/// `MAX_NODES` nodes, the full tree stops asking the DOM. Compact output may
/// include controls much farther down the page, so it checks all candidate fields.
fn find_secrets(
    groups: &[Vec<Node>],
    plain: Vec<String>,
    password: &mut dyn FnMut(Option<i64>) -> Result<bool>,
    interactive: bool,
) -> Result<Secrets> {
    let mut values = plain;
    let mut seen = 0;
    walk(groups, &Secrets::default(), &mut |entry| {
        seen += 1;
        let hidden = if !interactive && seen > MAX_NODES {
            entry.masked
        } else {
            entry.is_hidden(password)?
        };
        if hidden {
            match &entry.node.value {
                Value::String(value) => values.push(value.clone()),
                Value::Number(value) => values.push(value.to_string()),
                _ => {}
            }
        }
        Ok(hidden)
    })?;
    Ok(Secrets::new(values))
}

/// The lines of the first `MAX_NODES` nodes and the number of all nodes. `groups` are
/// separate trees. `plain` is from `plain_values`. `password` tells whether the value
/// of a DOM node must be hidden.
fn render(
    groups: &[Vec<Node>],
    plain: Vec<String>,
    redactor: Option<&flow::Redactor>,
    password: &mut dyn FnMut(Option<i64>) -> Result<bool>,
    annotate: &mut dyn FnMut(&Entry, &mut String),
) -> Result<(Vec<String>, usize)> {
    let mut password = once(password);
    let secrets = find_secrets(groups, plain, &mut password, false)?;
    let mut lines = Vec::new();
    let mut total = 0;
    walk(groups, &secrets, &mut |entry| {
        total += 1;
        if total > MAX_NODES {
            return Ok(false);
        }
        let hidden = entry.is_hidden(&mut password)?;
        let indent = "  ".repeat(entry.depth.min(MAX_INDENT));
        let mut line = format!("{indent}{}", entry.role);
        let name = redactor.map(|redactor| display_name(entry.node, &secrets, redactor));
        let name = name.as_deref().unwrap_or(entry.name);
        if !name.is_empty() {
            line.push_str(&format!(" {}", serde_json::to_string(name)?));
        }
        if hidden {
            line.push_str(" value hidden");
        } else if let Some(redactor) = redactor.filter(|_| !entry.shown.is_empty()) {
            let raw = match &entry.node.value {
                Value::String(value) => secrets.full(value),
                other => secrets.full(&other.to_string()),
            };
            let value = network::clip(&redactor.redact(raw), TEXT_CHARS);
            if entry.node.value.is_string() {
                line.push_str(&format!(" value={}", serde_json::to_string(&value)?));
            } else {
                line.push_str(&format!(" value={value}"));
            }
        } else {
            line.push_str(entry.shown);
        }
        line.push_str(&states_except(entry.node, None, redactor));
        if entry.role == "Iframe" {
            line.push_str(" (content not shown)");
        }
        annotate(entry, &mut line);
        lines.push(line);
        Ok(hidden)
    })?;
    Ok((lines, total))
}

/// Call `visit` for each node that is printed, in order, with `secrets` hidden in its
/// texts. If it returns `true`, the node's value is hidden, and the nodes below it are
/// skipped.
fn walk(
    groups: &[Vec<Node>],
    secrets: &Secrets,
    visit: &mut dyn FnMut(&Entry) -> Result<bool>,
) -> Result<()> {
    for group in groups {
        let by_id: HashMap<&str, &Node> = group.iter().map(|node| (&*node.node_id, node)).collect();
        let children = |node: &Node| -> Vec<&Node> {
            node.child_ids
                .iter()
                .filter_map(|child| by_id.get(&**child).copied())
                .collect()
        };
        let top = Rc::new([String::new(), String::new()]);
        // Hidden children must never come back as trees of their own.
        let inner_ids: HashSet<&str> = group
            .iter()
            .flat_map(|node| &node.child_ids)
            .map(|child| &**child)
            .collect();
        let mut stack: Vec<(&Node, usize, Rc<[String; 2]>)> = group
            .iter()
            .rev()
            .filter(|node| {
                !inner_ids.contains(&*node.node_id)
                    && node
                        .parent_id
                        .as_ref()
                        .is_none_or(|parent| !by_id.contains_key(&**parent))
            })
            .map(|node| (node, 0, top.clone()))
            .collect();
        let mut seen = HashSet::new();
        // A loop, not recursion: pages can nest very deeply. `said` is the name and
        // value of the line above, which text children often repeat.
        while let Some((node, depth, said)) = stack.pop() {
            let role = match node.role.as_deref() {
                // Pieces of the text in their parent.
                Some("InlineTextBox" | "LineBreak") => continue,
                Some(role) => flat(role, 40),
                None => "unknown".into(),
            };
            if !seen.insert(&*node.node_id) {
                continue;
            }
            let name = secrets.text(node.name.as_deref().unwrap_or_default());
            let is_text = role == "StaticText";
            if is_text && (name.is_empty() || said.contains(&name)) {
                continue;
            }
            let field = property(node, "editable") == "plaintext";
            let inner = |child: &&Node| !(field && property(child, "editable") == "plaintext");
            let mut below = children(node);
            let (mut next_depth, mut next_said) = (depth, said);
            let plain = matches!(role.as_str(), "generic" | "none") && name.is_empty();
            if !node.ignored && !plain {
                let mut value = match &node.value {
                    Value::String(raw) => secrets.text(raw),
                    Value::Null => String::new(),
                    value => secrets.text(&value.to_string()),
                };
                let shown = match &node.value {
                    // The text of rich editors is in their children.
                    _ if value.is_empty() || property(node, "editable") == "richtext" => {
                        String::new()
                    }
                    Value::String(_) => format!(" value={}", serde_json::to_string(&value)?),
                    _ => format!(" value={value}"),
                };
                let has_text = node.value.is_string() && !shown.is_empty();
                let check_value = has_text || (node.value.is_number() && node.dom_id.is_some());
                // Chrome gives the plain value of a field that only CSS masks.
                let masked = || below.iter().any(|child| shows_mask(child, &children));
                let entry = Entry {
                    node,
                    depth,
                    role: &role,
                    name: &name,
                    shown: &shown,
                    check_value,
                    masked: check_value && field && masked(),
                    more: below.iter().any(inner),
                };
                if visit(&entry)? {
                    value.clear();
                    below.clear();
                }
                next_depth += 1;
                next_said = Rc::new([name, value]);
            }
            // The value stands for the text inside a field.
            stack.extend(
                below
                    .into_iter()
                    .filter(inner)
                    .rev()
                    .map(|child| (child, next_depth, next_said.clone())),
            );
        }
    }
    Ok(())
}

/// The printed role and the whole name of a `--click-role` value. As in the lines of
/// `--a11y`, the name can be in quotes.
pub fn parse_target(value: &str) -> Result<(String, String)> {
    let (role, name) = value
        .split_once('=')
        .ok_or_else(|| input("--click-role expects ROLE=NAME"))?;
    if role.is_empty() || role.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return Err(input(
            "--click-role expects ROLE=NAME, with the role as one word",
        ));
    }
    let name = if name.starts_with('"') {
        let problem = "--click-role: a quoted name must be exactly as --a11y prints it";
        serde_json::from_str::<String>(name).map_err(|_| input(problem))?
    } else {
        name.to_owned()
    };
    let whole = full(&name);
    // This stands for any hidden text, so it must not match another masked name.
    if whole.contains("•••") {
        return Err(input(
            "--click-role: the name has a masked part (•••), which cannot be matched",
        ));
    }
    if whole.chars().count() == TEXT_CHARS + 1 && whole.ends_with('…') {
        return Err(input(
            "--click-role: the name was shortened by --a11y: give the whole name",
        ));
    }
    Ok((role.to_owned(), whole))
}

/// `ROLE=NAME` for messages.
pub fn show_target(role: &str, name: &str) -> String {
    format!("{}={}", flat(role, 40), text(name))
}

/// A printed node with the role and name that `--click-role` looks for.
pub struct Match {
    pub dom_id: Option<i64>,
    /// Its states, and the closest node around it that has a name.
    about: String,
}

/// The first `MAX_MATCHES` nodes of the main frame that `--a11y` would print, without
/// its limit, with this role and whole name, and how many there are.
pub fn matches(tab: &mut Tab, role: &str, name: &str) -> Result<(Vec<Match>, usize)> {
    tab.allow_large_messages();
    let too_large = format!(
        "--click-role {}: the accessibility tree is too large (use --click CSS)",
        show_target(role, name)
    );
    let method = "Accessibility.getFullAXTree";
    let tree = nodes(tab, method, json!({}), &too_large)?;
    let plain = plain_values(tab, false, None)?;
    find(&[tree], plain, role, name, &mut |id| is_password(tab, id))
}

/// `matches` in `groups`; `plain` and `password` as for `render`. Names are compared as
/// they are printed, but not shortened. Nothing below a node with a hidden value is
/// compared.
fn find(
    groups: &[Vec<Node>],
    plain: Vec<String>,
    role: &str,
    name: &str,
    password: &mut dyn FnMut(Option<i64>) -> Result<bool>,
) -> Result<(Vec<Match>, usize)> {
    let mut password = once(password);
    let secrets = find_secrets(groups, plain, &mut password, false)?;
    let mut found = Vec::new();
    let mut total = 0;
    // The nodes around the current one, outermost first; empty without a name.
    let mut around: Vec<String> = Vec::new();
    walk(groups, &secrets, &mut |entry| {
        around.truncate(entry.depth);
        let whole = || secrets.full(entry.node.name.as_deref().unwrap_or_default());
        if entry.role == role && whole() == name {
            total += 1;
            if found.len() < MAX_MATCHES {
                let mut about = states(entry.node);
                if let Some(outer) = around.iter().rev().find(|outer| !outer.is_empty()) {
                    about.push_str(&format!(", in {outer}"));
                }
                found.push(Match {
                    dom_id: entry.node.dom_id,
                    about,
                });
            }
        }
        // Everything is in the page itself, so it does not help to choose.
        let label = if entry.name.is_empty() || entry.role == "RootWebArea" {
            String::new()
        } else {
            let name = serde_json::to_string(&flat(entry.name, 60))?;
            format!("{} {name}", entry.role)
        };
        around.push(label);
        Ok(entry.more && entry.is_hidden(&mut password)?)
    })?;
    Ok((found, total))
}

/// The line for one of several matches: its tag with its id, or else its first class,
/// and what else is known about it. Never its value.
pub fn describe(tab: &mut Tab, found: &Match) -> String {
    let query = json!({"backendNodeId": found.dom_id});
    let tag = match found.dom_id.map(|_| tab.call("DOM.describeNode", query)) {
        Some(Ok(described)) => tag(&described["node"]),
        _ => "(no element)".into(),
    };
    format!("{tag}{}", found.about)
}

fn tag(node: &Value) -> String {
    let attributes = node["attributes"].as_array().map_or(&[][..], Vec::as_slice);
    let first_word = |name: &str| {
        let mut pairs = attributes.chunks(2);
        let pair = pairs.find(|pair| pair[0] == name)?;
        pair.get(1)?.as_str()?.split_ascii_whitespace().next()
    };
    let mut tag = node["nodeName"].as_str().unwrap_or_default().to_lowercase();
    if let Some(id) = first_word("id") {
        tag.push_str(&format!("#{id}"));
    } else if let Some(class) = first_word("class") {
        tag.push_str(&format!(".{class}"));
    }
    flat(&tag, 60)
}

/// Whether the text in a field is shown as mask characters.
fn shows_mask<'a>(node: &'a Node, children: &dyn Fn(&'a Node) -> Vec<&'a Node>) -> bool {
    let mut stack = vec![(node, 0)];
    while let Some((node, depth)) = stack.pop() {
        let name = node.name.as_deref().unwrap_or_default();
        if !name.is_empty() && name.chars().all(|c| MASKS.contains(&c)) {
            return true;
        }
        // A field's text is at most a few wrappers deep.
        if depth < 4 {
            stack.extend(children(node).into_iter().map(|child| (child, depth + 1)));
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::tests::{all_calls, fake_tab, result};

    #[test]
    fn full_a11y_with_refs_reuses_the_start_frame_and_checks_it_after_rendering() {
        for replaced in [false, true] {
            let mut frame_reads = 0;
            let (mut tab, calls) =
                fake_tab(Duration::from_secs(5), OnDialog::Dismiss, move |call| {
                    let answer = match call["method"].as_str().unwrap() {
                        "Page.getFrameTree" => {
                            frame_reads += 1;
                            let loader = if replaced && frame_reads == 3 {
                                "replacement"
                            } else {
                                "original"
                            };
                            json!({"frameTree": {"frame": {"id": "F", "loaderId": loader}}})
                        }
                        "Page.createIsolatedWorld" => {
                            assert_eq!(call["params"]["frameId"], "F");
                            json!({"executionContextId": 7})
                        }
                        "Runtime.evaluate" => {
                            json!({"result": {"value": {"state": "found", "values": []}}})
                        }
                        "Accessibility.getFullAXTree" => json!({"nodes": [{
                            "nodeId": "1", "backendDOMNodeId": 15,
                            "role": {"value": "link"}, "name": {"value": "Next"}
                        }]}),
                        "Test.last" => json!({}),
                        method => panic!("unexpected CDP call {method}"),
                    };
                    vec![result(call, answer)]
                });
            let mut snapshot = refs::Snapshot::default();
            let output = section_with_refs(&mut tab, None, Some(&mut snapshot), None);
            if replaced {
                assert!(output.unwrap_err().message.contains("the page changed"));
            } else {
                assert!(output.unwrap().iter().any(|line| line.ends_with("[@e1]")));
            }
            let calls = all_calls(tab, calls);
            let methods: Vec<_> = calls
                .iter()
                .map(|call| call["method"].as_str().unwrap())
                .collect();
            assert_eq!(
                methods,
                [
                    "Page.getFrameTree",
                    "Accessibility.getFullAXTree",
                    "Page.createIsolatedWorld",
                    "Runtime.evaluate",
                    "Page.getFrameTree",
                    "Page.getFrameTree",
                ],
            );
        }
    }

    #[test]
    fn scoped_interactive_reuses_the_start_frame_and_queries_the_selected_object() {
        for replaced in [false, true] {
            let mut frame_reads = 0;
            let (mut tab, calls) =
                fake_tab(Duration::from_secs(5), OnDialog::Dismiss, move |call| {
                    let answer = match call["method"].as_str().unwrap() {
                        "Page.getFrameTree" => {
                            frame_reads += 1;
                            let loader = if replaced && frame_reads == 3 {
                                "replacement"
                            } else {
                                "original"
                            };
                            json!({"frameTree":{"frame":{"id":"F","loaderId":loader}}})
                        }
                        "Page.createIsolatedWorld" => json!({"executionContextId": 7}),
                        "Runtime.evaluate" if call["params"].get("contextId").is_some() => {
                            json!({"result": {"value": {"state": "found", "values": []}}})
                        }
                        "Runtime.evaluate" => json!({"result": {"objectId": "scope"}}),
                        "Accessibility.queryAXTree" => {
                            assert_eq!(call["params"], json!({"objectId": "scope"}));
                            json!({"nodes": [{
                                "nodeId": "1", "backendDOMNodeId": 15,
                                "role": {"value": "link"}, "name": {"value": "Next"}
                            }]})
                        }
                        "DOM.describeNode" => json!({"node":{"backendNodeId": 15}}),
                        "Test.last" => json!({}),
                        method => panic!("unexpected CDP call {method}"),
                    };
                    vec![result(call, answer)]
                });
            let mut snapshot = refs::Snapshot::default();
            let output = interactive(&mut tab, Some("#scope"), &mut snapshot, false, None);
            if replaced {
                assert!(output.unwrap_err().message.contains("the page changed"));
            } else {
                assert_eq!(output.unwrap(), ["@1 link Next"]);
            }
            let calls = all_calls(tab, calls);
            let methods: Vec<_> = calls
                .iter()
                .map(|call| call["method"].as_str().unwrap())
                .collect();
            assert_eq!(
                methods,
                [
                    "Page.getFrameTree",
                    "Runtime.evaluate",
                    "Accessibility.queryAXTree",
                    "Page.createIsolatedWorld",
                    "Runtime.evaluate",
                    "Page.getFrameTree",
                    "Page.getFrameTree",
                ],
            );
        }
    }

    #[test]
    fn scoped_tree_descends_when_the_selected_object_has_no_ax_nodes() {
        let (mut tab, calls) = fake_tab(Duration::from_secs(5), OnDialog::Dismiss, |call| {
            let answer = match call["method"].as_str().unwrap() {
                "Runtime.evaluate" => json!({"result": {"objectId": "scope"}}),
                "Accessibility.queryAXTree" if call["params"]["objectId"] == "scope" => {
                    json!({"nodes": []})
                }
                "DOM.describeNode" => {
                    assert_eq!(
                        call["params"],
                        json!({"objectId": "scope", "depth": 1, "pierce": true})
                    );
                    json!({"node": {"children": [{"backendNodeId": 15}]}})
                }
                "Accessibility.queryAXTree" => {
                    assert_eq!(call["params"], json!({"backendNodeId": 15}));
                    json!({"nodes": [{"nodeId": "1", "backendDOMNodeId": 15}]})
                }
                "Test.last" => json!({}),
                method => panic!("unexpected CDP call {method}"),
            };
            vec![result(call, answer)]
        });
        let (groups, complete) = subtree(&mut tab, "#scope", "--interactive", "").unwrap();
        assert!(complete);
        assert_eq!(groups[0][0].dom_id, Some(15));
        assert_eq!(all_calls(tab, calls).len(), 4);
    }

    /// Without values from scripts.
    fn render(
        groups: &[Vec<Node>],
        password: &mut dyn FnMut(Option<i64>) -> Result<bool>,
    ) -> Result<(Vec<String>, usize)> {
        super::render(groups, Vec::new(), None, password, &mut |_, _| {})
    }

    fn find(
        groups: &[Vec<Node>],
        role: &str,
        name: &str,
        password: &mut dyn FnMut(Option<i64>) -> Result<bool>,
    ) -> Result<(Vec<Match>, usize)> {
        super::find(groups, Vec::new(), role, name, password)
    }

    /// The names come before the fields whose values they repeat.
    #[test]
    fn names_and_texts_do_not_repeat_hidden_values() {
        let none = || json!({});
        let field = |value: &str| with(json!(value), &[("editable", json!("plaintext"))]);
        let long = format!("{}SECRET", "x".repeat(TEXT_CHARS - 2));
        let tree = vec![
            node(1, "main", "", &[2, 3, 4, 6, 9, 10, 11, 12, 13], none()),
            node(2, "checkbox", "Remember  my SECRET now", &[], none()),
            node(3, "button", "Go on", &[], none()),
            // Only CSS masks this one.
            node(4, "textbox", "Pin my SECRET", &[5], field("my\n SECRET")),
            node(5, "StaticText", "••••••", &[], none()),
            // The text of a field that is not in the tree, which only scripts know.
            node(6, "none", "", &[7], json!({"ignored": true})),
            node(7, "generic", "", &[8], none()),
            node(8, "StaticText", "SECRET", &[], none()),
            // Found by its DOM node.
            node(9, "textbox", "", &[], field("7")),
            node(10, "group", "Step 7 of 17, 7x", &[], none()),
            node(11, "spinbutton", "Code", &[], with(json!(4321), &[])),
            // Not even a part of one is left where the text is cut.
            node(12, "heading", &long, &[], none()),
            node(13, "textbox", "Email", &[], field("a@b.c")),
        ];
        let groups = [tree];
        let plain = || ["SECRET", "4321", "••••", " "].map(str::to_owned).to_vec();
        let mut password = |id: Option<i64>| -> Result<bool> { Ok(id == Some(9)) };
        let (lines, _) =
            super::render(&groups, plain(), None, &mut password, &mut |_, _| {}).unwrap();
        let cut = format!("  heading \"{}••…\"", "x".repeat(TEXT_CHARS - 2));
        assert_eq!(
            lines,
            [
                "main",
                r#"  checkbox "Remember ••• now""#,
                r#"  button "Go on""#,
                r#"  textbox "Pin •••" value hidden"#,
                r#"  StaticText "•••""#,
                "  textbox value hidden",
                r#"  group "Step ••• of 17, 7x""#,
                r#"  spinbutton "Code" value=•••"#,
                cut.as_str(),
                r#"  textbox "Email" value="a@b.c""#,
            ]
        );
        for (role, name, count) in [
            ("button", "Go on", 1),
            ("checkbox", "Remember my SECRET now", 0),
            ("StaticText", "SECRET", 0),
        ] {
            let (_, total) = super::find(&groups, plain(), role, name, &mut password).unwrap();
            assert_eq!(total, count, "{role}={name}");
        }
    }

    #[test]
    fn overlapping_secrets_are_hidden_whole() {
        let secrets = Secrets::new(
            ["abcde", "defgh", "xyxy", "ü1üü", "7"]
                .map(str::to_owned)
                .to_vec(),
        );
        for (raw, expected) in [
            ("an abcdefgh here", "an ••• here"),
            ("xyxyxy!", "•••!"),
            ("ü1üü1üü.", "•••."),
            ("abcde7 and x7", "••• and x7"),
            ("abcd efgh 77", "abcd efgh 77"),
        ] {
            assert_eq!(secrets.full(raw), expected, "{raw}");
        }
    }

    /// A node from `(id, role, name, children)` with more fields from `extra`.
    fn node(id: u64, role: &str, name: &str, children: &[u64], extra: Value) -> Node {
        let children: Vec<String> = children.iter().map(u64::to_string).collect();
        let mut node = json!({"nodeId": id.to_string(), "ignored": false,
            "role": {"value": role}, "name": {"value": name},
            "childIds": children, "backendDOMNodeId": id});
        for (key, value) in extra.as_object().unwrap() {
            node[key] = value.clone();
        }
        serde_json::from_value(node).unwrap()
    }

    fn with(value: Value, properties: &[(&str, Value)]) -> Value {
        let properties: Vec<Value> = properties
            .iter()
            .map(|(name, value)| json!({"name": name, "value": {"value": value}}))
            .collect();
        json!({"value": {"value": value}, "properties": properties})
    }

    #[test]
    fn compact_toggle_suffix_is_separate_from_the_name() {
        let toggle = |id, value| {
            node(
                id,
                "button",
                "-",
                &[],
                with(Value::Null, &[("pressed", value)]),
            )
        };
        let tree = vec![
            node(1, "button", "-", &[], json!({})),
            toggle(2, json!("false")),
            toggle(3, json!("true")),
            toggle(4, json!("mixed")),
            toggle(5, json!(false)),
            toggle(6, json!(true)),
            toggle(7, json!("unknown")),
        ];
        assert_eq!(states(&tree[1]), " pressed=false");
        let rows = controls(&[tree], vec![], None, &mut |_| Ok(false)).unwrap();
        let rows: Vec<_> = rows
            .into_iter()
            .map(|row| (row.node, row.baseline))
            .collect();
        assert_eq!(
            rows,
            [
                (1, "button -".into()),
                (2, "button- -".into()),
                (3, "button+ -".into()),
                (4, "button~ -".into()),
                (5, "button- -".into()),
                (6, "button+ -".into()),
                (7, "button - pressed=unknown".into()),
            ]
        );
    }

    #[test]
    fn compact_controls_are_distinct_and_redacted_before_clipping() {
        let empty = || json!({});
        let tree = vec![
            node(1, "main", "Skip", &[2, 3, 4, 5, 7, 8], empty()),
            node(2, "button", "Go\nSECRET", &[], empty()),
            node(3, "button", "Go SECRET", &[], empty()),
            node(4, "link", "No DOM", &[], json!({"backendDOMNodeId": null})),
            node(5, "textbox", "Key", &[6], with(json!("SECRET"), &[])),
            node(6, "button", "Hidden child", &[], empty()),
            node(
                7,
                "checkbox",
                "Stay",
                &[],
                with(Value::Null, &[("checked", json!("true"))]),
            ),
            node(8, "textbox", "Email", &[], with(json!("a@b.c"), &[])),
        ];
        let mut calls = Vec::new();
        let rows = controls(&[tree], vec![], None, &mut |id| {
            calls.push(id);
            Ok(id == Some(5))
        })
        .unwrap();
        let rows: Vec<_> = rows
            .into_iter()
            .map(|row| (row.node, row.baseline))
            .collect();
        assert_eq!(calls, [Some(5), Some(8)]);
        assert_eq!(
            rows,
            [
                (2, "button Go •••".into()),
                (3, "button Go •••".into()),
                (5, "textbox Key".into()),
                (7, "checkbox Stay checked=true".into()),
                (8, "textbox Email".into()),
            ]
        );
    }

    #[test]
    fn trees_are_flattened_and_secrets_hidden() {
        let none = || json!({});
        let field = |value: &str| with(json!(value), &[("editable", json!("plaintext"))]);
        let inside = || with(Value::Null, &[("editable", json!("plaintext"))]);
        let tree = vec![
            node(
                1,
                "RootWebArea",
                "A \"page\"",
                &[2, 20, 99],
                with(Value::Null, &[("focused", json!(true))]),
            ),
            node(
                2,
                "none",
                "",
                &[3, 5, 8, 11, 14, 17],
                json!({"ignored": true, "parentId": "1"}),
            ),
            // The text child repeats the heading.
            node(
                3,
                "heading",
                "Sign\n in",
                &[4],
                with(Value::Null, &[("level", json!(1))]),
            ),
            node(4, "StaticText", " Sign in ", &[40], none()),
            node(40, "InlineTextBox", "Sign in", &[], none()),
            node(
                5,
                "textbox",
                "Email",
                &[6],
                with(
                    json!("a@b.c"),
                    &[
                        ("editable", json!("plaintext")),
                        ("required", json!(true)),
                        ("invalid", json!("false")),
                        ("focused", json!(true)),
                    ],
                ),
            ),
            node(6, "generic", "", &[7], inside()),
            node(7, "StaticText", "a@b.c", &[], inside()),
            // The DOM says it is a password field, whatever Chrome exposes.
            node(8, "textbox", "Password", &[9], field("SECRET")),
            node(9, "generic", "", &[10], none()),
            node(10, "StaticText", "SECRET", &[], none()),
            // Only CSS masks this one: the value is plain, its text is not.
            node(11, "textbox", "Pin", &[12], field("SECRET")),
            node(12, "generic", "", &[13], inside()),
            node(13, "StaticText", "■■■■■■", &[], inside()),
            // Masked text outside of a known field, and in a name.
            node(14, "heading", "Enter •••••• now", &[15, 16], none()),
            node(15, "StaticText", "Enter", &[], none()),
            node(16, "StaticText", "••••••••", &[], none()),
            node(17, "generic", "", &[18], none()),
            node(18, "slider", "", &[], with(json!(4), &[])),
            node(
                20,
                "checkbox",
                "Remember",
                &[20],
                with(
                    Value::Null,
                    &[
                        ("checked", json!("mixed")),
                        ("disabled", json!(true)),
                        ("expanded", json!(false)),
                    ],
                ),
            ),
            node(99, "Iframe", "ad", &[], none()),
        ];
        let mut asked = Vec::new();
        let (lines, total) = render(&[tree], &mut |id| {
            asked.push(id.unwrap());
            Ok(id == Some(8))
        })
        .unwrap();
        assert_eq!(
            lines,
            [
                r#"RootWebArea "A \"page\"""#,
                r#"  heading "Sign in" level=1"#,
                r#"  textbox "Email" value="a@b.c" focused required"#,
                r#"  textbox "Password" value hidden"#,
                r#"  textbox "Pin" value hidden"#,
                r#"  heading "Enter ••• now""#,
                r#"    StaticText "Enter""#,
                r#"    StaticText "•••""#,
                "  slider value=4",
                r#"  checkbox "Remember" disabled checked=mixed expanded=false"#,
                r#"  Iframe "ad" (content not shown)"#,
            ]
        );
        assert_eq!(total, lines.len());
        assert_eq!(asked, [5, 8, 18]);
    }

    #[test]
    fn role_targets_are_read_as_they_are_printed() {
        let long = "é".repeat(TEXT_CHARS + 30);
        let with_long = format!("button={long}");
        for (value, role, name) in [
            ("button=Save", "button", "Save"),
            ("button=a=b", "button", "a=b"),
            ("button=  Save \n as ", "button", "Save as"),
            (r#"button="A \"b\"""#, "button", "A \"b\""),
            (r#"button=A \"b"#, "button", r#"A \"b"#),
            ("slider=", "slider", ""),
            ("slider=\"\"", "slider", ""),
            ("button=• item", "button", "• item"),
            (with_long.as_str(), "button", long.as_str()),
        ] {
            let parsed = parse_target(value).unwrap();
            assert_eq!((&*parsed.0, &*parsed.1), (role, name), "{value}");
        }
        let cut = format!("button={}", text(&long));
        for bad in [
            "button",
            "=Save",
            "button \"a=b\"",
            " button=Save",
            "button=\"Save",
            "button=\"Save\" focused",
            "button=Pin •••",
            "button=◦■",
            cut.as_str(),
        ] {
            assert_eq!(parse_target(bad).unwrap_err().code, 2, "{bad}");
        }
        assert_eq!(show_target("button", &long), cut);
    }

    #[test]
    fn roles_match_only_whole_names_that_are_printed() {
        let none = || json!({});
        let long = "x".repeat(TEXT_CHARS + 10);
        let tree = vec![
            node(
                1,
                "RootWebArea",
                "Page",
                &[2, 3, 4, 6, 8, 9, 10, 12, 14],
                none(),
            ),
            node(2, "button", " Save\n as ", &[], none()),
            node(3, "button", "Save", &[], json!({"ignored": true})),
            node(4, "dialog", "Settings", &[5], none()),
            node(
                5,
                "button",
                "Save",
                &[],
                with(Value::Null, &[("disabled", json!(true))]),
            ),
            // Neither a hidden value nor anything below it is compared.
            node(6, "textbox", "Password", &[7], with(json!("SECRET"), &[])),
            node(7, "StaticText", "SECRET", &[], none()),
            node(8, "button", &long, &[], none()),
            node(9, "button", "Pin ••••", &[], none()),
            // The text repeats the name above it, so it is not printed.
            node(10, "heading", "Title", &[11], none()),
            node(11, "StaticText", "Title", &[], none()),
            node(12, "generic", "", &[13], none()),
            node(13, "slider", "", &[], none()),
            node(14, "button", &format!("{long}y"), &[], none()),
        ];
        let groups = [tree];
        let look = |role: &str, name: &str| {
            let (found, total) = find(&groups, role, name, &mut |id| Ok(id == Some(6))).unwrap();
            assert_eq!(found.len(), total);
            let ids = found.iter().map(|one| one.dom_id.unwrap());
            ids.collect::<Vec<_>>()
        };
        assert_eq!(look("button", "Save as"), [2]);
        assert_eq!(look("button", "Save"), [5]);
        assert_eq!(look("textbox", "Password"), [6]);
        assert_eq!(look("button", &long), [8]);
        assert_eq!(look("heading", "Title"), [10]);
        assert_eq!(look("slider", ""), [13]);
        for (role, name) in [
            ("StaticText", "SECRET"),
            ("StaticText", "Title"),
            ("generic", ""),
            ("button", "save"),
            ("button", "Pin"),
            ("Button", "Save"),
        ] {
            assert!(look(role, name).is_empty(), "{role}={name}");
        }
        let (found, _) = find(&groups, "button", "Save", &mut |_| Ok(true)).unwrap();
        assert_eq!(found[0].about, " disabled, in dialog \"Settings\"");

        // More than are printed, but all are counted.
        let ids: Vec<u64> = (2..7_002).collect();
        let mut tree = vec![node(1, "main", "", &ids, none())];
        tree.extend(ids.iter().map(|&id| node(id, "button", "Go", &[], none())));
        let (found, total) = find(&[tree], "button", "Go", &mut |_| Ok(true)).unwrap();
        assert_eq!((found.len(), total), (MAX_MATCHES, 7_000));
    }

    #[test]
    fn every_mask_hides_the_length() {
        for mask in MASKS {
            for length in [2, 3, 20] {
                let masked = mask.to_string().repeat(length);
                assert_eq!(text(&masked), "•••", "{masked}");
                assert_eq!(text(&format!("a {masked} b")), "a ••• b", "{masked}");
            }
            // A bullet point.
            assert_eq!(text(&format!("{mask} item")), format!("{mask} item"));
        }
        assert_eq!(text("•◦■■ x •"), "••• x •");

        // As the text of a value, of a name and of a field.
        let field = |value: &str| with(json!(value), &[("editable", json!("plaintext"))]);
        for mask in ["••••••", "◦◦◦◦◦◦", "■■■■■■"] {
            let tree = vec![
                node(1, "main", mask, &[2, 3, 4], json!({})),
                node(2, "textbox", "Code", &[], field(mask)),
                node(3, "StaticText", &format!("Pin {mask}"), &[], json!({})),
                node(4, "textbox", "Pin", &[5], field("SECRET")),
                node(5, "StaticText", mask, &[], json!({})),
            ];
            let (lines, _) = render(&[tree], &mut |_| Ok(false)).unwrap();
            assert_eq!(
                lines,
                [
                    r#"main "•••""#,
                    r#"  textbox "Code" value="•••""#,
                    r#"  StaticText "Pin •••""#,
                    r#"  textbox "Pin" value hidden"#,
                ]
            );
        }
    }

    /// A reply as Chrome sends it, with fields that are not used.
    #[test]
    fn replies_keep_only_what_is_printed() {
        let reply = r#"{"nodes":[
            {"nodeId":"1","ignored":false,"role":{"type":"internalRole","value":"RootWebArea"},
             "chromeRole":{"type":"internalRole","value":144},
             "name":{"type":"computedString","value":"A\u00e9","sources":[{"type":"x"}]},
             "properties":[{"name":"focusable","value":{"type":"booleanOrUndefined","value":true}},
              {"name":"level","value":{"type":"integer","value":2}},
              {"name":"b\u0075sy","value":{"type":"boolean","value":true}},
              {"name":"url","value":{"type":"string"}}],
             "childIds":["2"],"backendDOMNodeId":7,"frameId":"F"},
            {"nodeId":"2","ignored":true,"ignoredReasons":[{"name":"x","value":{}}],
             "parentId":"1","childIds":[],"role":{"type":"role"},
             "value":{"type":"number","value":1.5}}],"more":1}"#;
        let tree: Tree = serde_json::from_str(reply).unwrap();
        let [first, second] = &tree.nodes[..] else {
            panic!("{} nodes", tree.nodes.len());
        };
        assert_eq!((&*first.node_id, first.dom_id), ("1", Some(7)));
        assert_eq!(first.role.as_deref(), Some("RootWebArea"));
        assert_eq!(first.name.as_deref(), Some("Aé"));
        assert_eq!(first.child_ids, ["2".into()].into());
        let properties = [("level", json!(2)), ("busy", json!(true))];
        assert_eq!(*first.properties, properties);
        assert!(second.ignored && second.role.is_none() && second.name.is_none());
        assert_eq!(second.parent_id.as_deref(), Some("1"));
        assert_eq!((second.dom_id, &second.value), (None, &json!(1.5)));
        assert!(serde_json::from_str::<Tree>("{}").unwrap().nodes.is_empty());
    }

    #[test]
    fn long_text_and_many_nodes_are_cut() {
        let long = "é".repeat(500);
        let ids: Vec<u64> = (2..7_003).collect();
        let mut tree = vec![node(1, "main", &long, &ids, json!({}))];
        tree.extend(ids.iter().map(|&id| {
            let value = with(json!(long), &[]);
            node(id, "textbox", "", &[], value)
        }));
        let mut asked = 0;
        let (lines, total) = render(&[tree], &mut |_| {
            asked += 1;
            Ok(false)
        })
        .unwrap();
        assert_eq!((lines.len(), total), (MAX_NODES, 7_002));
        // No DOM lookups for nodes that are only counted.
        assert_eq!(asked, MAX_NODES - 1);
        let cut = format!("\"{}…\"", "é".repeat(TEXT_CHARS));
        assert_eq!(lines[0], format!("main {cut}"));
        assert_eq!(lines[1], format!("  textbox value={cut}"));

        // Deeper than serde_json or the stack could take as nested data.
        let deep: Vec<Node> = (1..=100_000)
            .map(|id| {
                node(
                    id,
                    "group",
                    "g",
                    &[id + 1],
                    json!({"parentId": (id - 1).to_string()}),
                )
            })
            .collect();
        let (lines, total) = render(&[deep], &mut |_| Ok(false)).unwrap();
        assert_eq!((lines.len(), total), (MAX_NODES, 100_000));
    }

    #[test]
    fn password_fields_are_known_by_their_attributes() {
        let check = |name: &str, attributes: &[&str]| {
            hides_value(&json!({"nodeName": name, "attributes": attributes}))
        };
        assert!(check("INPUT", &["id", "p", "type", "PassWord"]));
        assert!(check(
            "input",
            &["type", "text", "autocomplete", "section-a New-Password"]
        ));
        assert!(!check("INPUT", &["type", "text", "name", "password"]));
        assert!(!check("DIV", &["type", "password"]));
        assert!(!check("INPUT", &[]));
    }

    #[test]
    fn a11y_changes_diffs_redacted_trees_and_reports_no_changes() {
        let before = vec![
            "--- a11y: 2 nodes ---".into(),
            "textbox \"Password\" value=\"(hidden)\"".into(),
            "button \"Save\"".into(),
        ];
        let after = vec![
            "--- a11y: 3 nodes ---".into(),
            "textbox \"Password\" value=\"(hidden)\"".into(),
            "button \"Save\" disabled".into(),
            "status \"Saved\"".into(),
        ];
        assert_eq!(
            changes(None, &before, &after),
            vec![
                "--- a11y changes ---",
                "- button \"Save\"",
                "+ button \"Save\" disabled",
                "+ status \"Saved\"",
            ]
        );
        assert_eq!(
            changes(Some("#form"), &before, &before),
            vec!["--- a11y changes #form ---", "(no changes)"]
        );
    }
}
