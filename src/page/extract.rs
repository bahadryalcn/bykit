use super::{because, flow, Extraction, Tab, World};
use crate::{failed, input, Result};
use serde_json::Value;

// Run in the isolated world. Read text nodes and structural metadata only.
// In particular, form field values and editable subtrees never enter the reply.
const EXTRACT: &str = r#"(selector => {
    let matches;
    try { matches = document.querySelectorAll(selector); }
    catch (error) {
        if (error.name === 'SyntaxError') return {state: 'invalid'};
        throw error;
    }
    if (!matches.length) return {state: 'missing'};
    if (matches.length !== 1) return {state: 'ambiguous', count: matches.length};
    const root = matches[0];
    if (!/^(table|ul|ol|dl)$/.test(root.localName) ||
        root.namespaceURI !== 'http://www.w3.org/1999/xhtml') return {state: 'unsupported'};

    const limit = {};
    let remainingNodes = 100000, remainingText = 1000000;
    function visit(depth) {
        if (--remainingNodes < 0 || depth > 64) throw limit;
    }
    function excluded(node) {
        const style = getComputedStyle(node);
        const mask = style.getPropertyValue('-webkit-text-security');
        return node.matches('input,textarea,select,option,datalist,script,style,noscript,template,[contenteditable],[hidden],[aria-hidden="true" i]') ||
            style.display === 'none' || (mask && mask !== 'none');
    }
    function content(element, depth, nested) {
        if (excluded(element)) return '';
        const parts = [];
        function walk(parent, level) {
            const visible = getComputedStyle(parent).visibility === 'visible';
            for (const node of parent.childNodes) {
                visit(level);
                if (node.nodeType === Node.TEXT_NODE && visible) {
                    remainingText -= node.data.length;
                    if (remainingText < 0) throw limit;
                    parts.push(node.data);
                }
                if (node.nodeType !== Node.ELEMENT_NODE || excluded(node)) continue;
                if (/^(ol|ul|dl)$/.test(node.localName)) {
                    if (nested) nested.push(list(node, level));
                } else if (node.localName === 'br') {
                    if (visible) parts.push('\n');
                } else if (node.localName !== 'table') {
                    walk(node, level + 1);
                }
            }
        }
        walk(element, depth + 1);
        return parts.join('').trim();
    }
    function list(element, depth) {
        visit(depth);
        if (element.localName === 'dl') {
            const entries = [];
            function entry(node, level) {
                visit(level);
                if (excluded(node)) return;
                if (node.localName === 'dt' || node.localName === 'dd') {
                    entries.push({kind: node.localName, text: content(node, level)});
                } else if (node.localName === 'div') {
                    for (const child of node.children) entry(child, level + 1);
                }
            }
            for (const child of element.children) entry(child, depth + 1);
            return {kind: 'dl', entries};
        }
        const ordered = element.localName === 'ol';
        const items = [];
        for (const child of element.children) {
            visit(depth + 1);
            if (child.localName !== 'li' || excluded(child)) continue;
            const children = [];
            const text = content(child, depth + 1, children);
            const item = {text, children};
            if (ordered && child.hasAttribute('value')) item.value = child.value;
            items.push(item);
        }
        if (!ordered) return {kind: 'ul', items};
        const start = element.reversed && !element.hasAttribute('start')
            ? Array.from(element.children).filter(child => child.localName === 'li').length
            : element.start;
        return {kind: 'ol', start, reversed: element.reversed, items};
    }
    function table(element) {
        const headers = [], rows = [];
        const hasHeader = !!element.tHead?.rows.length && !excluded(element.tHead);
        for (const row of element.rows) {
            visit(1);
            if (excluded(row) || excluded(row.parentElement)) continue;
            const cells = [];
            let allColumnHeaders = row.cells.length > 0;
            for (const cell of row.cells) {
                visit(2);
                const header = cell.localName === 'th';
                allColumnHeaders &&= header && cell.scope !== 'row' && cell.scope !== 'rowgroup';
                cells.push({text: content(cell, 2), header, colSpan: cell.colSpan, rowSpan: cell.rowSpan});
            }
            const heading = hasHeader ? row.parentElement === element.tHead : !rows.length && allColumnHeaders;
            (heading ? headers : rows).push(cells);
        }
        return {kind: 'table', caption: element.caption ? content(element.caption, 1) : null, headers, rows};
    }
    try {
        for (let node = root; node; node = node.parentElement) {
            visit(0);
            if (excluded(node)) return {state: 'hidden'};
        }
        const data = root.localName === 'table' ? table(root) : list(root, 0);
        return {state: 'found', data};
    } catch (error) {
        if (error === limit) return {state: 'large'};
        throw error;
    }
})"#;

pub(super) fn read(
    tab: &mut Tab,
    request: &Extraction,
    redactor: Option<&flow::Redactor>,
) -> Result<Value> {
    let quoted = serde_json::to_string(request.selector)?;
    let mut answer = World::new().eval(tab, &format!("{EXTRACT}({quoted})"))?;
    let error = match answer["state"].as_str() {
        Some("found") => {
            let mut data = answer["data"].take();
            if let Some(redactor) = redactor {
                redact(&mut data, redactor);
            }
            if request
                .budget
                .is_some_and(|budget| data.to_string().chars().count() > budget.saturating_sub(256))
            {
                return Err(input(
                    "--extract: result exceeds the output budget; use --all",
                ));
            }
            return Ok(data);
        }
        Some("invalid") => input("--extract: invalid CSS selector"),
        Some("missing") => because(
            "not_found",
            input("--extract: no element matches the selector"),
        ),
        Some("ambiguous") => input(format!(
            "--extract: selector matches {} elements; select exactly one table or list",
            answer["count"]
        )),
        Some("unsupported") => input("--extract: select one HTML table, ul, ol or dl"),
        Some("hidden") => input("--extract: the selected table or list is hidden or editable"),
        Some("large") => {
            input("--extract: selected table or list is too large; select a smaller one")
        }
        _ => failed("--extract: the page changed while reading"),
    };
    Err(error)
}

fn redact(value: &mut Value, redactor: &flow::Redactor) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(|item| redact(item, redactor)),
        Value::Object(fields) => {
            for (key, value) in fields {
                if let Value::String(text) = value {
                    if matches!(key.as_str(), "text" | "caption") {
                        *text = flow::redact_field(Some(redactor), text);
                    }
                } else {
                    redact(value, redactor);
                }
            }
        }
        _ => {}
    }
}
