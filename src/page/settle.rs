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
}

impl Navigation {
    pub(crate) fn new(frame: &str) -> Self {
        Self {
            frame: frame.into(),
            phase: Phase::Idle,
        }
    }

    pub(crate) fn observe(&mut self, event: &Value) {
        let params = &event["params"];
        let main = params["frameId"] == self.frame;
        self.phase = match event["method"].as_str().unwrap_or_default() {
            "Page.frameStartedLoading" if main => Phase::Started,
            "Page.frameNavigated" if params["frame"]["parentId"].is_null() => {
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

pub(super) struct Render {
    observed: Option<Value>,
    explicit_frame: Option<String>,
}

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
        return Ok(Some(Render {
            observed: None,
            explicit_frame: Some(id.into()),
        }));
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
    Ok(Some(Render {
        observed,
        explicit_frame: None,
    }))
}

impl Render {
    pub(super) fn after(self, tab: &mut Tab) -> Result<()> {
        let mut signal = self.observed;
        // The next check controls readiness. Only create its render world if
        // input did not already start navigating. Tab also rechecks after the
        // create call, because that call can receive the first navigation event.
        if let Some(frame) = self
            .explicit_frame
            .filter(|_| tab.render_in_current_document())
        {
            let context = tab
                .call(
                    "Page.createIsolatedWorld",
                    json!({"frameId": frame, "worldName": "bykit-render"}),
                )
                .ok()
                .and_then(|world| world["executionContextId"].as_i64());
            signal = context.map(|context| json!({
                "contextId": context,
                "expression": "new Promise(r => { setTimeout(r, 50); requestAnimationFrame(() => setTimeout(r, 0)); })",
                "awaitPromise": true,
                "returnByValue": true
            }));
        }
        tab.wait_for_render(signal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_committed_main_frame_can_be_ready() {
        let mut nav = Navigation {
            frame: "top".into(),
            phase: Phase::Idle,
        };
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
}
