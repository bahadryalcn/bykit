//! References from the latest accessibility snapshot of a session.
use super::{because, click_role, main_frame, Tab};
use crate::{failed, files, input, Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::ErrorKind,
    path::Path,
    time::Instant,
};

#[derive(Default, Deserialize, Serialize)]
pub(crate) struct Snapshot {
    // First ordinary @e reference, or the next unused number for a compact snapshot.
    first: u64,
    document: Option<Document>,
    nodes: Vec<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    compact: Option<Compact>,
}

#[derive(Deserialize, Serialize)]
struct Compact {
    scope: u64,
    // Backend node id to (reference number, fingerprint of the redacted line).
    entries: BTreeMap<i64, (u64, u64)>,
}

pub(super) struct ControlRow {
    pub node: i64,
    pub baseline: String,
    pub redacted: Option<String>,
}

// Keep page text and selectors out of the session file. Fingerprints are only
// for suppressing repeated output. Ref resolution uses exact node and document ids.
fn fingerprint(value: impl Hash) -> u64 {
    let mut hash = DefaultHasher::new();
    value.hash(&mut hash);
    hash.finish()
}

#[derive(Deserialize, Serialize, PartialEq)]
pub(super) struct Document {
    pub(super) frame: String,
    pub(super) loader: String,
}

pub(super) fn document(tab: &mut Tab) -> Result<Document> {
    let frame = main_frame(tab)?;
    let id = frame["id"].as_str();
    let loader = frame["loaderId"].as_str();
    match (id, loader) {
        (Some(frame), Some(loader)) if !frame.is_empty() && !loader.is_empty() => Ok(Document {
            frame: frame.into(),
            loader: loader.into(),
        }),
        _ => Err(failed("the browser did not identify the current document")),
    }
}

impl Snapshot {
    pub(super) fn document(&self) -> Option<&Document> {
        self.document.as_ref()
    }

    pub(super) fn frame(&self) -> Option<&str> {
        self.document().map(|document| document.frame.as_str())
    }

    pub(crate) fn load(path: &Path) -> Result<Self> {
        match fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error.into()),
        }
    }

    pub(crate) fn save(&self, path: &Path) -> Result<()> {
        files::atomic(path, &serde_json::to_vec(self)?)?
            .persist(path)
            .map_err(|error| failed(format!("{}: {}", files::display(path), error.error)))?;
        Ok(())
    }

    pub(super) fn begin(&mut self, document: Document) -> Result<()> {
        self.invalidate()?;
        self.document = Some(document);
        Ok(())
    }

    pub(super) fn invalidate(&mut self) -> Result<()> {
        self.first = self
            .first
            .max(1)
            .checked_add(self.nodes.len() as u64)
            .filter(|first| *first <= u64::MAX - super::a11y::MAX_NODES as u64)
            .ok_or_else(|| failed("the session ran out of references; open a new session"))?;
        self.document = None;
        self.nodes.clear();
        self.compact = None;
        Ok(())
    }

    pub(super) fn interactive(
        &mut self,
        document: Document,
        selector: Option<&str>,
        changes: bool,
        rows: Vec<ControlRow>,
    ) -> Result<Vec<String>> {
        self.compact_rows(document, selector, changes, false, rows)
    }

    pub(super) fn annotated(
        &mut self,
        document: Document,
        selector: Option<&str>,
        rows: Vec<ControlRow>,
    ) -> Result<Vec<String>> {
        self.compact_rows(document, selector, false, true, rows)
    }

    pub(super) fn compact_labels(&self) -> Vec<(u64, i64)> {
        let mut labels: Vec<_> = self
            .compact
            .iter()
            .flat_map(|compact| &compact.entries)
            .map(|(&node, &(number, _))| (number, node))
            .collect();
        labels.sort_unstable();
        labels
    }

    fn compact_rows(
        &mut self,
        document: Document,
        selector: Option<&str>,
        changes: bool,
        keep_ids: bool,
        rows: Vec<ControlRow>,
    ) -> Result<Vec<String>> {
        let scope = fingerprint(selector);
        let previous = self.compact.take().filter(|old| {
            (changes || keep_ids) && self.document.as_ref() == Some(&document) && old.scope == scope
        });
        self.begin(document)?;
        let delta = changes && previous.is_some();
        let mut old = previous
            .map(|snapshot| snapshot.entries)
            .unwrap_or_default();
        let mut entries = BTreeMap::new();
        let mut lines = Vec::new();
        for ControlRow {
            node,
            baseline,
            redacted,
        } in rows
        {
            let digest = fingerprint(&baseline);
            let (id, prefix) = match old.remove(&node) {
                Some((id, before)) if delta && digest == before => {
                    entries.insert(node, (id, digest));
                    continue;
                }
                Some((id, _)) => (id, if delta { "~ " } else { "" }),
                None => {
                    let id = self.first;
                    self.first += 1; // begin reserved MAX_NODES consecutive numbers
                    (id, if delta { "+ " } else { "" })
                }
            };
            entries.insert(node, (id, digest));
            let row = redacted.unwrap_or(baseline);
            lines.push(format!("{prefix}@{id} {row}"));
        }
        if delta {
            for (id, _) in old.into_values() {
                lines.push(format!("- @{id}"));
            }
        }
        if lines.is_empty() {
            lines.push(if delta {
                "(no changes)".into()
            } else {
                "(no interactive elements)".into()
            });
        }
        if changes && !delta {
            lines.insert(0, "(full snapshot)".into());
        }
        self.compact = Some(Compact { scope, entries });
        Ok(lines)
    }

    fn node_id(&self, reference: &str) -> Result<i64> {
        let id = parse(reference)?;
        let node = match &self.compact {
            Some(compact) => compact
                .entries
                .iter()
                .find_map(|(&node, &(number, _))| (number == id).then_some(node)),
            None => id
                .checked_sub(self.first)
                .and_then(|n| usize::try_from(n).ok())
                .and_then(|index| self.nodes.get(index).copied()),
        };
        node.ok_or_else(|| missing(reference))
    }

    pub(super) fn label(&mut self, node: i64) -> String {
        let id = self.first + self.nodes.len() as u64;
        self.nodes.push(node);
        format!(" [@e{id}]")
    }

    pub(super) fn check_document(&self, tab: &mut Tab) -> Result<()> {
        if self.document.as_ref() != Some(&document(tab)?) {
            let flag = if self.compact.is_some() {
                "--interactive"
            } else {
                "--a11y"
            };
            return Err(because(
                "not_found",
                failed(format!(
                    "the page changed; take a new {flag} snapshot in this tab"
                )),
            ));
        }
        Ok(())
    }

    /// Resolve first, verify the snapshot's frame and loader immediately before
    /// use. Resolution alone cannot change the page. The resulting object id
    /// cannot retarget a replacement node, even if its backend id is reused.
    fn resolve(&self, tab: &mut Tab, reference: &str, isolated: bool) -> Result<Element> {
        let stale = || missing(reference);
        let node = self.node_id(reference)?;
        let mut query = json!({"backendNodeId": node});
        let described = tab
            .call("DOM.describeNode", query.clone())
            .map_err(|error| node_error(error, reference))?;
        let node = &described["node"];
        if node["nodeType"] != 1 || node.get("pseudoType").is_some() {
            return Err(stale());
        }
        if isolated {
            // Use the browser's own hit tests and form control prototypes, even
            // when page scripts have replaced them in the default world.
            let document = self.document.as_ref().ok_or_else(stale)?;
            let options = json!({"frameId": document.frame, "worldName": "bykit"});
            let world = tab
                .call("Page.createIsolatedWorld", options)
                .map_err(|error| node_error(error, reference))?;
            let id = world["executionContextId"].as_i64().ok_or_else(stale)?;
            query["executionContextId"] = json!(id);
        }
        let resolved = tab
            .call("DOM.resolveNode", query)
            .map_err(|error| node_error(error, reference))?;
        let object = resolved["object"]["objectId"].as_str().ok_or_else(stale)?;
        self.check_document(tab)?;
        Ok(Element {
            reference: reference.into(),
            object: object.into(),
        })
    }

    pub(super) fn click(&self, tab: &mut Tab, reference: &str) -> Result<()> {
        let element = self.resolve(tab, reference, false)?;
        if click_role::click(tab, "--click-ref", reference, &element.object)? {
            Ok(())
        } else {
            Err(missing(reference))
        }
    }

    pub(super) fn hover(&self, tab: &mut Tab, reference: &str) -> Result<()> {
        let element = self.resolve(tab, reference, true)?;
        super::pointer::hover_ref(tab, reference, element)
    }

    pub(super) fn fill(&self, tab: &mut Tab, reference: &str, value: &str) -> Result<()> {
        let element = self.resolve(tab, reference, true)?;
        // In a background tab focus() can change activeElement without firing
        // focus handlers. Activate only the verified tab, then use the same
        // object even if a handler has since replaced the field.
        if let Err(error) = tab.call("Page.bringToFront", json!({})) {
            return Err(super::step_failed(
                tab,
                "--fill-ref",
                reference,
                " before the change was sent",
                error,
            ));
        }
        let script = format!("const byRef=true;{}", super::FILL);
        let answer = element.change(tab, "--fill-ref", &script, value)?;
        let problem = match answer.as_str().or_else(|| answer["state"].as_str()) {
            Some("ok") => return Ok(()),
            Some("invalid") => "not a text field",
            Some("readonly") => "the field is read-only",
            Some("disabled") => "the element is disabled",
            _ => return Err(element.unexpected("--fill-ref")),
        };
        Err(because(
            "refused",
            failed(format!("--fill-ref {reference}: {problem}")),
        ))
    }

    pub(super) fn select(&self, tab: &mut Tab, reference: &str, value: &str) -> Result<()> {
        let flag = "--select-ref";
        let element = self.resolve(tab, reference, true)?;
        let script = format!("const wanted=value,commit=true;{}", super::SELECT);
        let started = Instant::now();
        loop {
            let seen = element.change(tab, flag, &script, value)?;
            match seen["state"].as_str() {
                Some("ok") => return Ok(()),
                // SELECT returns these only before any change. A late reply,
                // exception or unknown outcome must never resend a change.
                Some("disabled" | "option-disabled" | "same-label" | "no-option")
                    if started.elapsed() < super::SETTLE && Instant::now() < tab.deadline =>
                {
                    tab.pause(50)?;
                }
                Some(_) => return Err(super::unusable(tab, flag, reference, &seen)),
                None => return Err(element.unexpected(flag)),
            }
        }
    }
}

pub(super) struct Element {
    reference: String,
    object: String,
}

impl Element {
    /// Values travel separately from JavaScript. Never echo exceptions from a
    /// field setter or an event handler, which may contain the supplied value.
    pub(super) fn eval(&self, tab: &mut Tab, script: &str, value: Option<&str>) -> Result<Value> {
        let function = format!(
            "function(value){{const e=this;
             if(self!==top||!(e instanceof Element)||!e.isConnected||e.ownerDocument!==document)return 'missing';
             if(e.closest('[aria-disabled=\"true\" i]'))return {{state:'disabled'}};
             {script}}}"
        );
        let answer = tab.call(
            "Runtime.callFunctionOn",
            json!({"objectId": self.object, "functionDeclaration": function,
                "arguments": [{"value": value}], "returnByValue": true}),
        );
        let reply = match answer {
            Err(error)
                if error.message.starts_with("Runtime.callFunctionOn:")
                    && (error.message.contains("Could not find object")
                        || error.message.contains("Cannot find context")) =>
            {
                return Err(missing(&self.reference));
            }
            result => result?,
        };
        if reply.get("exceptionDetails").is_some() {
            return Err(failed("page script failed"));
        }
        let value = &reply["result"]["value"];
        if value == "missing" {
            return Err(missing(&self.reference));
        }
        Ok(value.clone())
    }

    fn change(&self, tab: &mut Tab, flag: &str, script: &str, value: &str) -> Result<Value> {
        self.eval(tab, script, Some(value)).map_err(|error| {
            let when = if tab.call_sent() {
                " after its script was sent, which can still take effect"
            } else {
                " before the change was sent"
            };
            super::step_failed(tab, flag, &self.reference, when, error)
        })
    }

    fn unexpected(&self, flag: &str) -> Error {
        because(
            "browser",
            failed(format!(
                "{flag} {}: unexpected answer after its script was sent, which can still take effect",
                self.reference
            )),
        )
    }
}

pub(super) fn parse(reference: &str) -> Result<u64> {
    reference
        .strip_prefix("@e")
        .or_else(|| reference.strip_prefix('@'))
        .filter(|digits| !digits.starts_with('0') && digits.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|digits| digits.parse().ok())
        .ok_or_else(|| input("expected a reference like @e1 or @1"))
}

pub(super) fn missing(reference: &str) -> Error {
    let flag = if reference.starts_with("@e") {
        "--a11y"
    } else {
        "--interactive"
    };
    because(
        "not_found",
        failed(format!(
            "{reference} is stale or unknown; take a new {flag} snapshot in this tab"
        )),
    )
}

fn node_error(error: Error, reference: &str) -> Error {
    if error.message.starts_with("DOM.") || error.message.starts_with("Page.createIsolatedWorld:") {
        missing(reference)
    } else {
        error
    }
}

#[cfg(test)]
mod action_tests {
    use super::*;
    use crate::capture::{
        tests::{all_calls, fake_tab, result},
        OnDialog,
    };
    use std::time::Duration;

    fn action(
        node: Value,
        loader: &'static str,
        reply: Value,
        run: impl FnOnce(&Snapshot, &mut Tab) -> Result<()>,
    ) -> (Result<()>, Vec<Value>) {
        let mut snapshot = Snapshot::default();
        snapshot
            .begin(Document {
                frame: "F".into(),
                loader: "original".into(),
            })
            .unwrap();
        snapshot.label(12);
        let (mut tab, calls) = fake_tab(Duration::from_secs(5), OnDialog::Dismiss, move |call| {
            let answer = match call["method"].as_str().unwrap() {
                "DOM.describeNode" => json!({"node": node}),
                "Page.createIsolatedWorld" => json!({"executionContextId": 3}),
                "DOM.resolveNode" => json!({"object": {"objectId": "exact"}}),
                "Page.getFrameTree" => {
                    json!({"frameTree": {"frame": {"id": "F", "loaderId": loader}}})
                }
                "Runtime.evaluate" => json!({"result": {"objectId": "original-world"}}),
                "Runtime.callFunctionOn" => reply.clone(),
                _ => json!({}),
            };
            vec![result(call, answer)]
        });
        let outcome = run(&snapshot, &mut tab);
        (outcome, all_calls(tab, calls))
    }

    #[test]
    fn click_with_a_selector_wait_uses_one_live_frame_check_before_input() {
        for loader in ["original", "replacement"] {
            let (outcome, calls) = action(
                json!({"nodeType": 1}),
                loader,
                json!({"result": {"value": "ok"}}),
                |snapshot, tab| {
                    let click = super::super::Action::ClickRef("@e1".into());
                    let ready = super::super::settle::before(tab, &click, true, snapshot.frame())?;
                    assert!(ready.is_some());
                    snapshot.click(tab, "@e1")
                },
            );
            let methods: Vec<_> = calls
                .iter()
                .map(|c| c["method"].as_str().unwrap())
                .collect();
            assert_eq!(
                &methods[..5],
                [
                    "Page.createIsolatedWorld",
                    "Runtime.evaluate",
                    "DOM.describeNode",
                    "DOM.resolveNode",
                    "Page.getFrameTree",
                ]
            );
            assert_eq!(calls[3]["params"]["backendNodeId"], 12);
            if loader == "original" {
                outcome.unwrap();
                assert_eq!(&methods[5..], ["Runtime.callFunctionOn"]);
                assert_eq!(calls[5]["params"]["objectId"], "exact");
            } else {
                assert!(outcome.unwrap_err().message.contains("page changed"));
                assert_eq!(methods.len(), 5);
            }
        }
    }

    #[test]
    fn invalid_targets_cannot_receive_form_values() {
        for node in [
            json!({"nodeType": 3}),
            json!({"nodeType": 1, "pseudoType": "before"}),
        ] {
            let (outcome, calls) = action(node, "original", Value::Null, |snapshot, tab| {
                snapshot.fill(tab, "@1", "SECRET")
            });
            assert!(outcome.unwrap_err().message.contains("stale or unknown"));
            assert_eq!(calls.len(), 1);
            assert_eq!(calls[0]["method"], "DOM.describeNode");
        }
    }

    #[test]
    fn failed_form_scripts_do_not_leak_or_resend_the_value() {
        let (outcome, calls) = action(
            json!({"nodeType": 1}),
            "original",
            json!({"exceptionDetails": {"text": "SECRET"}}),
            |snapshot, tab| snapshot.select(tab, "@1", "SECRET"),
        );
        let message = outcome.unwrap_err().message;
        assert!(!message.contains("SECRET"));
        assert!(message.contains("after its script was sent"));
        let mut scripts = calls
            .iter()
            .filter(|c| c["method"] == "Runtime.callFunctionOn");
        let params = &scripts.next().unwrap()["params"];
        assert_eq!(params["objectId"], "exact");
        assert_eq!(params["arguments"][0]["value"], "SECRET");
        assert!(!params["functionDeclaration"]
            .as_str()
            .unwrap()
            .contains("SECRET"));
        assert!(scripts.next().is_none());
    }
}

#[cfg(test)]
mod compact_tests {
    use super::*;

    fn document(loader: &str) -> Document {
        Document {
            frame: "frame".into(),
            loader: loader.into(),
        }
    }

    fn row(node: i64, text: &str) -> ControlRow {
        ControlRow {
            node,
            baseline: text.into(),
            redacted: None,
        }
    }

    #[test]
    fn deltas_keep_live_ids_and_expire_removed_nodes_after_reload() {
        let mut snapshot = Snapshot::default();
        let scope = Some("#account");
        let rows = || vec![row(8, "link Home"), row(7, "button Save")];
        let full = snapshot
            .interactive(document("a"), scope, false, rows())
            .unwrap();
        assert_eq!(full, ["@1 link Home", "@2 button Save"]);
        let saved = serde_json::to_string(&snapshot).unwrap();
        assert!(!saved.contains("Save") && !saved.contains("account"));
        let mut snapshot: Snapshot = serde_json::from_str(&saved).unwrap();
        let same = snapshot
            .interactive(document("a"), scope, true, rows())
            .unwrap();
        assert_eq!(same, ["(no changes)"]);
        let delta = snapshot
            .interactive(
                document("a"),
                scope,
                true,
                vec![row(7, "button Save disabled"), row(9, "link Help")],
            )
            .unwrap();
        assert_eq!(
            delta,
            ["~ @2 button Save disabled", "+ @3 link Help", "- @1"]
        );
        assert!(snapshot.node_id("@1").is_err());
        assert_eq!(snapshot.node_id("@2").unwrap(), 7);
        assert_eq!(snapshot.node_id("@3").unwrap(), 9);
        let restored = snapshot
            .interactive(document("a"), scope, true, rows())
            .unwrap();
        assert_eq!(restored[0], "+ @4 link Home");
        assert!(snapshot.node_id("@1").is_err());
    }

    #[test]
    fn new_scope_document_or_full_snapshot_never_reuses_ids() {
        let mut snapshot: Snapshot = serde_json::from_str(
            r#"{"first":1,"document":{"frame":"frame","loader":"a"},"nodes":[7]}"#,
        )
        .unwrap();
        assert_eq!(snapshot.node_id("@e1").unwrap(), 7);
        for (loader, scope, id) in [
            ("a", None, 2),
            ("a", Some("main"), 3),
            ("b", Some("main"), 4),
        ] {
            let lines = snapshot
                .interactive(document(loader), scope, true, vec![row(7, "link")])
                .unwrap();
            assert_eq!(lines[0], "(full snapshot)");
            assert_eq!(lines[1], format!("@{id} link"));
            assert!(snapshot.node_id(&format!("@{}", id - 1)).is_err());
        }
        snapshot
            .interactive(document("b"), Some("main"), false, vec![row(7, "link")])
            .unwrap();
        assert!(snapshot.node_id("@4").is_err());
        assert_eq!(snapshot.node_id("@5").unwrap(), 7);
        snapshot.begin(document("b")).unwrap();
        assert_eq!(snapshot.label(7), " [@e6]");
        assert!(snapshot.node_id("@5").is_err());
        assert!(snapshot.node_id("@e1").is_err());
    }
}
