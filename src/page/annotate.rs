use super::{a11y, refs, Tab};
use crate::{capture, failed, files, Result};
use serde_json::{json, Value};
use std::path::Path;

// Resolve compact snapshot nodes in an isolated world. Return the visible part
// of the first usable client rect, in viewport fractions. This does not scroll,
// focus, add styles, or insert DOM nodes.
const BOUNDS: &str = r#"function () {
    if (!(this instanceof Element) || !this.isConnected || this.ownerDocument !== document ||
        !this.checkVisibility({checkOpacity: true, checkVisibilityCSS: true, contentVisibilityAuto: true})) return null;
    const viewport = window.visualViewport;
    const {offsetLeft: left, offsetTop: top, width, height} = viewport;
    // Hit-test the content area. The bitmap includes any viewport scrollbars.
    const bitmapWidth = window.innerWidth / viewport.scale;
    const bitmapHeight = window.innerHeight / viewport.scale;
    if (!(width > 0 && height > 0 && bitmapWidth > 0 && bitmapHeight > 0)) return null;
    const hit = (x, y) => {
        let target = document.elementFromPoint(x, y);
        const roots = [];
        for (let node = this; node.getRootNode() instanceof ShadowRoot;) {
            const root = node.getRootNode();
            roots.push(root);
            node = root.host;
        }
        for (const root of roots.reverse()) {
            if (target !== root.host) break;
            target = root.elementFromPoint(x, y);
        }
        return this.contains(target);
    };
    for (const rect of this.getClientRects()) {
        const x0 = Math.max(left, rect.left), x1 = Math.min(left + width, rect.right);
        const y0 = Math.max(top, rect.top), y1 = Math.min(top + height, rect.bottom);
        if (x0 >= x1 || y0 >= y1) continue;
        const x = (x0 + x1) / 2, y = (y0 + y1) / 2;
        if (hit(x, y) || hit((x0 + x) / 2, (y0 + y) / 2) ||
            hit((x1 + x) / 2, (y0 + y) / 2) || hit((x0 + x) / 2, (y1 + y) / 2) ||
            hit((x1 + x) / 2, (y1 + y) / 2)) {
            return [(x0 - left) / bitmapWidth, (y0 - top) / bitmapHeight,
                    (x1 - left) / bitmapWidth, (y1 - top) / bitmapHeight];
        }
    }
    return null;
}"#;

pub(super) fn run(
    tab: &mut Tab,
    path: &Path,
    selector: Option<&str>,
    snapshot: &mut refs::Snapshot,
) -> Result<Vec<String>> {
    let (document, rows) = a11y::interactive_rows(tab, selector, None)?;
    let world = tab.call(
        "Page.createIsolatedWorld",
        json!({"frameId": document.frame, "worldName": "bykit-annotate"}),
    )?;
    let context = world["executionContextId"]
        .as_i64()
        .ok_or_else(|| failed("--annotate: the browser did not identify the annotation world"))?;
    let lines = snapshot.annotated(document, selector, rows)?;
    let labels = snapshot.compact_labels();
    let marks = collect_bounds(tab, context, labels);
    // The CDP objects only keep temporary references to the page's nodes.
    let _ = tab.call(
        "Runtime.releaseObjectGroup",
        json!({"objectGroup": "bykit-annotate"}),
    );
    let marks = marks?;
    snapshot.check_document(tab)?;
    let png = capture::screenshot(tab, None)?;
    snapshot.check_document(tab)?;
    let (png, placed) = capture::annotation::paint(png, &marks)?;
    capture::save_new_png(path, &png, "--annotate")?;

    let mut output = vec![format!("annotated screenshot: {}", files::display(path))];
    if marks.len() > placed.len() {
        output.push(format!(
            "{} visible controls had no space for a label",
            marks.len() - placed.len()
        ));
    }
    output.push(format!("--- annotated controls: {} ---", placed.len()));
    output.extend(lines.into_iter().filter(|line| {
        line.split_ascii_whitespace()
            .next()
            .and_then(|label| refs::parse(label).ok())
            .is_some_and(|id| placed.contains(&id))
    }));
    Ok(output)
}

fn collect_bounds(
    tab: &mut Tab,
    context: i64,
    labels: Vec<(u64, i64)>,
) -> Result<Vec<(u64, [f64; 4])>> {
    let mut marks = Vec::new();
    for (number, node) in labels {
        let resolved = match tab.call(
            "DOM.resolveNode",
            json!({"backendNodeId": node, "executionContextId": context, "objectGroup": "bykit-annotate"}),
        ) {
            Ok(resolved) => resolved,
            // A removed node is no longer a visible control.
            Err(error) if error.message.contains("No node with given id found") => continue,
            Err(error) => return Err(error),
        };
        let object = resolved["object"]["objectId"]
            .as_str()
            .ok_or_else(|| failed("--annotate: the browser did not resolve a compact reference"))?;
        let mut reply = tab.call(
            "Runtime.callFunctionOn",
            json!({"objectId": object, "functionDeclaration": BOUNDS, "returnByValue": true}),
        )?;
        if reply.get("exceptionDetails").is_some() {
            return Err(failed(
                "--annotate: could not read the control's viewport bounds",
            ));
        }
        let bounds = reply["result"]["value"].take();
        if bounds != Value::Null {
            marks.push((number, serde_json::from_value(bounds)?));
        }
    }
    Ok(marks)
}
