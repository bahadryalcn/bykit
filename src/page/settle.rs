//! Readiness after input. Watch before dispatch: both a synchronous mutation and
//! a navigation can precede the browser's reply to the input command.
use super::{main_frame, Action, Result, Tab};
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Started,
    Committed,
    WithinDocument,
    Ready,
}

pub(crate) struct Navigation {
    frame: String,
    phase: Phase,
    revision: u64,
}

impl Navigation {
    pub(crate) fn new(frame: &str) -> Self {
        Self {
            frame: frame.into(),
            phase: Phase::Idle,
            revision: 0,
        }
    }

    pub(crate) fn observe(&mut self, event: &Value) {
        let params = &event["params"];
        let main = params["frameId"] == self.frame;
        self.phase = match event["method"].as_str().unwrap_or_default() {
            "Page.frameStartedLoading" if main => Phase::Started,
            "Page.frameNavigated" if params["frame"]["parentId"].is_null() => {
                self.revision += 1;
                if let Some(id) = params["frame"]["id"].as_str() {
                    id.clone_into(&mut self.frame);
                }
                if params["type"] == "BackForwardCacheRestore" {
                    Phase::Ready
                } else {
                    Phase::Committed
                }
            }
            "Page.domContentEventFired" if self.phase == Phase::Committed => Phase::Ready,
            "Page.frameStoppedLoading" if main && self.phase == Phase::Committed => Phase::Ready,
            "Page.navigatedWithinDocument" if main && self.phase != Phase::Committed => {
                self.revision += 1;
                Phase::WithinDocument
            }
            // Cancelled navigation or download.
            "Page.frameStoppedLoading" if main && self.phase == Phase::Started => Phase::Idle,
            _ => self.phase,
        };
    }

    pub(crate) fn waiting(&self) -> bool {
        matches!(self.phase, Phase::Started | Phase::Committed)
    }

    pub(crate) fn ready(&self) -> bool {
        self.phase == Phase::Ready
    }

    pub(crate) fn history_ready(&self) -> bool {
        matches!(self.phase, Phase::Ready | Phase::WithinDocument)
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }
}

// The isolated world keeps page-provided implementations of Promise, timers
// and MutationObserver out of the wait. Disconnect even if the action fails.
const WATCH: &str = r#"(() => {
    globalThis.stopWatch?.();
    let changed = false, notify;
    const observer = new MutationObserver(() => {
        changed = true;
        observer.disconnect();
        notify?.();
    });
    observer.observe(document, {subtree:true, childList:true, attributes:true, characterData:true});
    const stop = () => {
        if (globalThis.stopWatch !== stop) return;
        clearTimeout(expiry);
        observer.disconnect();
        delete globalThis.stopWatch;
        delete globalThis.afterInput;
    };
    const expiry = setTimeout(stop, 1000);
    globalThis.stopWatch = stop;
    globalThis.afterInput = () => new Promise(resolve => {
        const finish = () => { clearTimeout(timer); stop(); resolve(true); };
        const frame = () => requestAnimationFrame(() => setTimeout(finish, 0));
        const timer = setTimeout(finish, 50);
        notify = () => { notify = null; frame(); };
        if (changed) notify();
    });
    return true;
})()"#;

pub(super) struct Render(Option<(&'static str, Value)>);

// Use the original document's object, even if its numeric context id is
// subsequently reused. A navigation can destroy it but cannot retarget it.
const EXPLICIT_RENDER: &str = r#"function () {
    return new Promise(resolve => {
        setTimeout(resolve, 50);
        requestAnimationFrame(() => setTimeout(resolve, 0));
    });
}"#;

pub(super) fn before(
    tab: &mut Tab,
    action: &Action,
    selector_wait: bool,
    ref_frame: Option<&str>,
) -> Result<Option<Render>> {
    if matches!(
        action,
        Action::Fill(..) | Action::FillRef(..) | Action::Drag(..)
    ) {
        return Ok(None);
    }
    // Use the snapshot's frame only to observe events. Resolving the click
    // still verifies the live frame and loader before sending any input.
    let frame;
    let id = match ref_frame.filter(|_| selector_wait && matches!(action, Action::ClickRef(_))) {
        Some(id) => id,
        None => {
            frame = main_frame(tab)?;
            frame["id"].as_str().unwrap_or_default()
        }
    };
    if selector_wait {
        tab.watch_navigation(Navigation::new(id));
        // Before input, querying the existing document does not compete with
        // committing the one that input can navigate to. After input only the
        // best-effort render evaluation is sent, and it is already bounded.
        let signal = explicit_signal(tab, id);
        return Ok(Some(Render(signal)));
    }
    // A missing or replaced context only disables the early return. The
    // actual input still performs its own checks and is never replayed.
    let params = json!({"frameId": id, "worldName": "bykit-render"});
    let context = tab
        .call("Page.createIsolatedWorld", params)
        .ok()
        .and_then(|world| world["executionContextId"].as_i64())
        .map(Value::from)
        .filter(|ctx| tab.eval_in(ctx, WATCH.into()).is_ok_and(|ok| ok == true));
    tab.watch_navigation(Navigation::new(id));
    let observed = context.map(|context| {
        json!({
            "contextId": context,
            "expression": "globalThis.afterInput?.() ?? new Promise(r => setTimeout(r, 50))",
            "awaitPromise": true,
            "returnByValue": true
        })
    });
    Ok(Some(Render(
        observed.map(|params| ("Runtime.evaluate", params)),
    )))
}

fn explicit_signal(tab: &mut Tab, frame: &str) -> Option<(&'static str, Value)> {
    let world = tab
        .call(
            "Page.createIsolatedWorld",
            json!({"frameId": frame, "worldName": "bykit-render"}),
        )
        .ok()?;
    // Navigation events can arrive during the create call.
    if !tab.render_in_current_document() {
        return None;
    }
    let context = world["executionContextId"].as_i64()?;
    let object = tab
        .call(
            "Runtime.evaluate",
            json!({"contextId": context, "expression": "globalThis"}),
        )
        .ok()?;
    let object = object["result"]["objectId"].as_str()?;
    Some((
        "Runtime.callFunctionOn",
        json!({
            "objectId": object,
            "functionDeclaration": EXPLICIT_RENDER,
            "awaitPromise": true,
            "returnByValue": true
        }),
    ))
}

impl Render {
    pub(super) fn after(self, tab: &mut Tab, keep_navigation: bool) -> Result<()> {
        tab.wait_for_render(self.0, keep_navigation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::{
        tests::{all_calls, fake_tab, result},
        OnDialog,
    };
    use std::time::Duration;

    #[test]
    fn only_a_committed_main_frame_can_be_ready() {
        let mut nav = Navigation::new("top");
        let event = |method, id| json!({"method": method, "params": {"frameId": id}});
        nav.observe(&event("Page.frameStartedLoading", "child"));
        assert!(!nav.waiting());
        nav.observe(&event("Page.frameStartedLoading", "top"));
        nav.observe(&json!({"method": "Page.frameNavigated", "params": {
            "frame": {"id": "child", "parentId": "top"}
        }}));
        nav.observe(&json!({"method": "Page.domContentEventFired"}));
        assert!(nav.waiting());
        nav.observe(&event("Page.navigatedWithinDocument", "top"));
        assert!(!nav.waiting() && !nav.ready() && nav.history_ready());
        nav.observe(&json!({"method": "Page.frameNavigated", "params": {
            "frame": {"id": "new"}
        }}));
        nav.observe(&event("Page.frameStoppedLoading", "top"));
        assert!(nav.waiting());
        nav.observe(&json!({"method": "Page.domContentEventFired"}));
        assert!(nav.ready());
    }

    #[test]
    fn explicit_render_is_prepared_before_input_and_skipped_during_navigation() {
        for navigates in [false, true] {
            let (mut tab, calls) = fake_tab(
                Duration::from_secs(5),
                OnDialog::Dismiss,
                move |call| {
                    let reply = match call["method"].as_str().unwrap() {
                        "Page.createIsolatedWorld" => json!({"executionContextId": 3}),
                        "Runtime.evaluate" => json!({"result": {"objectId": "original-world"}}),
                        "Test.input" if navigates => {
                            return vec![
                                json!({"method":"Page.frameStartedLoading","params":{"frameId":"top"}}),
                                result(call, json!({})),
                                json!({"method":"Page.frameNavigated","params":{"frame":{"id":"top"}}}),
                                json!({"method":"Page.domContentEventFired"}),
                            ];
                        }
                        "Runtime.callFunctionOn" => {
                            assert!(!navigates);
                            assert_eq!(call["params"]["objectId"], "original-world");
                            assert_eq!(call["params"]["awaitPromise"], true);
                            json!({"result":{"value": true}})
                        }
                        _ => json!({}),
                    };
                    vec![result(call, reply)]
                },
            );
            let action = Action::ClickRef("@1".into());
            let ready = before(&mut tab, &action, true, Some("top"))
                .unwrap()
                .unwrap();
            tab.call("Test.input", json!({})).unwrap();
            ready.after(&mut tab, false).unwrap();
            let calls = all_calls(tab, calls);
            let methods: Vec<_> = calls
                .iter()
                .map(|call| call["method"].as_str().unwrap())
                .collect();
            assert_eq!(
                &methods[..3],
                ["Page.createIsolatedWorld", "Runtime.evaluate", "Test.input"]
            );
            assert_eq!(
                &methods[3..],
                if navigates {
                    &[][..]
                } else {
                    &["Runtime.callFunctionOn"][..]
                }
            );
        }
    }

    #[test]
    fn combined_selector_and_header_discards_a_reply_from_before_navigation() {
        let mut probes = 0;
        let (mut tab, calls) = fake_tab(Duration::from_secs(5), OnDialog::Dismiss, move |call| {
            if call["method"] != "Runtime.evaluate" {
                return vec![result(call, json!({}))];
            }
            let script = call["params"]["expression"].as_str().unwrap();
            assert!(
                script.contains("querySelector(\"#ready\")") && script.contains("document.title")
            );
            probes += 1;
            if probes == 1 {
                return vec![
                    json!({"method":"Page.frameStartedLoading","params":{"frameId":"top"}}),
                    result(
                        call,
                        json!({"result":{"value":["Old","https://example.test/old"]}}),
                    ),
                    json!({"method":"Page.frameNavigated","params":{"frame":{"id":"top"}}}),
                    json!({"method":"Page.domContentEventFired"}),
                ];
            }
            vec![result(
                call,
                json!({"result":{"value":["New","https://example.test/new"]}}),
            )]
        });
        tab.watch_navigation(Navigation::new("top"));
        let value = tab
            .wait_for_value("#ready", "--wait-for", "[document.title, location.href]")
            .unwrap();
        assert_eq!(value, json!(["New", "https://example.test/new"]));
        let calls = all_calls(tab, calls);
        assert_eq!(calls.len(), 2);
        assert!(calls
            .iter()
            .all(|call| call["method"] == "Runtime.evaluate"));
    }
}
