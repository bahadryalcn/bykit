//! `--click-role ROLE=NAME`: `--click` for the only node with this role and name.

use super::*;

const FLAG: &str = "--click-role";
const BEFORE: &str = " before the click was sent";
const AFTER: &str = " after its script was sent, which can still take effect";
/// Clicks the element `e`. Only HTML elements have a `click()`. Any other element, such as a
/// bar of an SVG chart, gets the same event, at its middle.
macro_rules! click_js {
    () => {
        "if(typeof e.click==='function')e.click();\
         else{const r=e.getBoundingClientRect();e.dispatchEvent(new MouseEvent('click',\
         {view:window,bubbles:true,cancelable:true,composed:true,\
         clientX:r.x+r.width/2,clientY:r.y+r.height/2}))}"
    };
}
pub(super) const CLICK_JS: &str = click_js!();
/// Like the script of `--click`. Only `ok` means that it can have changed something.
const CLICK: &str = concat!(
    "function(){const e=this;if(!e.isConnected)return 'missing';\
     e.scrollIntoView({block:'nearest'});e.focus?.();",
    click_js!(),
    "return 'ok'}"
);

// A reference is tied to the original element. Focus handlers can remove it
// or disable it, and a failed check must not trigger a second lookup.
const CLICK_REF: &str = concat!(
    r#"function(){
 const e=this;
 const check=()=>{
  if(!this.isConnected||this.ownerDocument!==document||self!==top)return 'missing';
  if(this.closest(':disabled,[aria-disabled="true" i]'))return 'disabled'};
 let problem=check();
 if(problem)return problem;
 this.scrollIntoView({block:'nearest'});
 this.focus?.();
 problem=check();
 if(problem)return problem;
 "#,
    click_js!(),
    "return 'ok'}"
);

pub fn run(tab: &mut Tab, role: &str, name: &str) -> Result<()> {
    let target = a11y::show_target(role, name);
    // Why there is nothing to click yet, as for `unusable`; null if that is not known.
    let mut problem = Value::Null;
    // Since when the browser has refused the checks.
    let mut since: Option<Instant> = None;
    loop {
        let started = Instant::now();
        match look(tab, &target, role, name, &mut problem) {
            Ok(object) => {
                since = None;
                if let Some(object) = object {
                    if click(tab, FLAG, &target, &object)? {
                        return Ok(());
                    }
                    problem = replaced();
                }
            }
            Err(e) if e.reason.is_some() => return Err(e),
            Err(e) if Instant::now() >= tab.deadline => {
                let dialog = tab.dialog().is_some() || tab.dialog_during_call();
                return Err(if problem.is_null() || dialog {
                    step_failed(tab, FLAG, &target, BEFORE, e)
                } else {
                    unusable(tab, FLAG, &target, &problem)
                });
            }
            // The node was replaced, so it has until the deadline.
            Err(e) if e.message.starts_with("DOM.") => problem = replaced(),
            // An error from the browser starts with the method: the page was just
            // replaced.
            Err(e)
                if ["Accessibility.", "Page.", "Runtime."]
                    .iter()
                    .any(|d| e.message.starts_with(d)) =>
            {
                problem = json!({"state": "lost", "why": e.message});
                if since.get_or_insert_with(Instant::now).elapsed() >= SETTLE {
                    return Err(unusable(tab, FLAG, &target, &problem));
                }
            }
            Err(e) => return Err(e),
        }
        if Instant::now() >= tab.deadline {
            return Err(unusable(tab, FLAG, &target, &problem));
        }
        // The tree of a large page takes long, and the page needs time for itself.
        let rest = started.elapsed().as_millis().clamp(50, 1000);
        tab.pause(rest as u64)?;
    }
}

fn replaced() -> Value {
    json!({"state": "lost", "why": "the element was replaced"})
}

/// The id of the only match's DOM object. Without one, `problem` says why. Changes
/// nothing.
fn look(
    tab: &mut Tab,
    target: &str,
    role: &str,
    name: &str,
    problem: &mut Value,
) -> Result<Option<String>> {
    // Only the answer to a script shows that no older dialog blocks the page.
    tab.eval("0".into())?;
    let page = main_frame(tab)?["loaderId"].clone();
    let (found, total) = a11y::matches(tab, role, name)?;
    let [only] = &found[..] else {
        if total == 0 {
            *problem = json!({"state": "missing"});
            return Ok(None);
        }
        return Err(several(tab, target, &found, total));
    };
    *problem = Value::Null;
    let refused = || {
        because(
            "refused",
            failed(format!(
                "{FLAG} {target}: the match is not an element (use --click CSS)"
            )),
        )
    };
    let id = only.dom_id.ok_or_else(refused)?;
    let query = json!({"backendNodeId": id});
    let described = tab.call("DOM.describeNode", query.clone())?;
    let resolved = tab.call("DOM.resolveNode", query)?;
    // In a new page, the id can mean another node. The id of a DOM object cannot.
    if main_frame(tab)?["loaderId"] != page {
        *problem = replaced();
        return Ok(None);
    }
    let node = &described["node"];
    // Text, the page itself, or content from CSS.
    if node["nodeType"] != 1 || node.get("pseudoType").is_some() {
        return Err(refused());
    }
    let object = resolved["object"]["objectId"].as_str().map(str::to_owned);
    if object.is_none() {
        *problem = replaced();
    }
    Ok(object)
}

/// Whether the element was clicked. If not, it is no longer in the page, and nothing was
/// changed. After an error, the click must not be sent again.
pub(super) fn click(tab: &mut Tab, flag: &str, target: &str, object: &str) -> Result<bool> {
    let script = if flag == FLAG { CLICK } else { CLICK_REF };
    let clicked = tab.call(
        "Runtime.callFunctionOn",
        json!({"objectId": object, "functionDeclaration": script, "returnByValue": true}),
    );
    let answer = match clicked {
        Ok(answer) => answer,
        Err(e) => {
            let when = if tab.call_sent() { AFTER } else { BEFORE };
            return Err(step_failed(tab, flag, target, when, e));
        }
    };
    let (reason, problem) = match answer["result"]["value"].as_str() {
        _ if answer.get("exceptionDetails").is_some() => {
            let exception = &answer["exceptionDetails"];
            let text = exception["exception"]["description"]
                .as_str()
                .or(exception["text"].as_str())
                .unwrap_or("exception");
            ("browser", format!("failed{AFTER}: {text}"))
        }
        Some("ok") => return Ok(true),
        Some("missing") => return Ok(false),
        Some("disabled") => ("refused", "the element is disabled".into()),
        _ => (
            "browser",
            format!("failed{AFTER}: unexpected answer from the page"),
        ),
    };
    Err(because(
        reason,
        failed(format!("{flag} {target}: {problem}")),
    ))
}

fn several(tab: &mut Tab, target: &str, found: &[a11y::Match], total: usize) -> Error {
    let mut message =
        format!("{FLAG} {target}: {total} matches, nothing was clicked (use --click CSS)");
    for one in found {
        message.push_str(&format!("\n  {}", a11y::describe(tab, one)));
    }
    if total > found.len() {
        message.push_str(&format!("\n  (+{} more)", total - found.len()));
    }
    because("multiple_matches", failed(message))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::tests::{all_calls, fake_tab, result};

    fn tree(names: &[&str]) -> Value {
        let ids: Vec<String> = (2..).take(names.len()).map(|id| id.to_string()).collect();
        let mut nodes = vec![json!({"nodeId": "1", "role": {"value": "RootWebArea"},
            "name": {"value": "Page"}, "childIds": ids, "backendDOMNodeId": 1})];
        for (id, name) in (2..).zip(names) {
            nodes.push(json!({"nodeId": id.to_string(), "parentId": "1",
                "role": {"value": "button"}, "name": {"value": name},
                "backendDOMNodeId": id}));
        }
        json!({ "nodes": nodes })
    }

    /// Run the action in a browser that answers as `special` says, if it does. Returns
    /// the result and the methods that were called.
    fn act(
        seconds: u64,
        mut special: impl FnMut(&str, &Value) -> Option<Vec<Value>> + Send + 'static,
    ) -> (Result<()>, Vec<String>) {
        let timeout = Duration::from_secs(seconds);
        let (mut tab, calls) = fake_tab(timeout, OnDialog::Dismiss, move |call| {
            let method = call["method"].as_str().unwrap();
            special(method, call).unwrap_or_else(|| {
                let plain = match method {
                    "Accessibility.getFullAXTree" => tree(&["Save", "Other"]),
                    "DOM.describeNode" => json!({"node": {"nodeType": 1,
                        "nodeName": "BUTTON", "attributes": ["class", "main x"]}}),
                    "DOM.resolveNode" => json!({"object": {"objectId": "O"}}),
                    "Runtime.callFunctionOn" => json!({"result": {"value": "ok"}}),
                    // No field has a value that must be hidden.
                    "Runtime.evaluate" => {
                        json!({"result": {"value": {"state": "found", "values": []}}})
                    }
                    _ => json!({}),
                };
                vec![result(call, plain)]
            })
        });
        let done = run(&mut tab, "button", "Save");
        let calls = all_calls(tab, calls);
        let methods = calls.iter().map(|call| call["method"].as_str().unwrap());
        (done, methods.map(str::to_owned).collect())
    }

    fn count(methods: &[String], wanted: &str) -> usize {
        methods.iter().filter(|method| *method == wanted).count()
    }

    #[test]
    fn the_action_keeps_its_place() {
        let args = [
            "--click-role=link=a=b",
            "--click",
            "#a",
            "--click-role",
            "tab=",
        ];
        let actions = actions_from_args(args.iter().map(|arg| arg.to_string())).unwrap();
        let [Action::ClickRole(link, name), Action::Click(_), Action::ClickRole(tab, none)] =
            &actions[..]
        else {
            panic!("{} actions", actions.len());
        };
        assert_eq!([link, name, tab, none], ["link", "a=b", "tab", ""]);
        let args = ["--click-role", "button"].map(str::to_owned);
        let error = actions_from_args(args.into_iter()).err();
        assert_eq!(error.map(|e| e.code), Some(2));
    }

    #[test]
    fn a_click_without_a_clear_answer_is_sent_once() {
        let (done, methods) = act(20, |_, _| None);
        done.unwrap();
        assert_eq!(count(&methods, "Runtime.callFunctionOn"), 1);

        let silent = "timed out after 3s after its script was sent, which can still take \
            effect: the page did not answer (raise --timeout)";
        let no = "failed after its script was sent, which can still take effect: \
            Runtime.callFunctionOn: no";
        for (answers, problem) in [(false, silent), (true, no)] {
            let (done, methods) = act(3, move |method, call| {
                let refused = json!({"id": call["id"], "error": {"message": "no"}});
                let replies = if answers { vec![refused] } else { Vec::new() };
                (method == "Runtime.callFunctionOn").then_some(replies)
            });
            let error = done.unwrap_err();
            let expected = format!("--click-role button=Save: {problem}");
            assert_eq!((error.code, error.message), (1, expected));
            assert_eq!(count(&methods, "Runtime.callFunctionOn"), 1);
        }
    }

    #[test]
    fn a_replaced_node_or_page_is_looked_up_again() {
        let (mut resolved, mut clicked, mut frames) = (0, 0, 0);
        let (done, methods) = act(20, move |method, call| match method {
            "DOM.resolveNode" => {
                resolved += 1;
                let gone = json!({"id": call["id"], "error": {"message": "no node"}});
                (resolved == 1).then(|| vec![gone])
            }
            "Runtime.callFunctionOn" => {
                clicked += 1;
                let gone = json!({"result": {"value": "missing"}});
                (clicked == 1).then(|| vec![result(call, gone)])
            }
            "Page.getFrameTree" => {
                frames += 1;
                // Each look has one check before the tree is read, two for the script
                // that reads values, and one after the lookup, which the first look
                // does not reach. Only the second look gets a new page there.
                let page = if frames < 7 { "old" } else { "new" };
                let frame = json!({"id": "F", "loaderId": page});
                Some(vec![result(call, json!({"frameTree": {"frame": frame}}))])
            }
            _ => None,
        });
        done.unwrap();
        assert_eq!(count(&methods, "DOM.resolveNode"), 4);
        assert_eq!(count(&methods, "Runtime.callFunctionOn"), 2);
    }

    #[test]
    fn nothing_is_clicked_unless_one_element_matches() {
        let several = "7 matches, nothing was clicked (use --click CSS)".to_owned()
            + &"\n  button.main".repeat(5)
            + "\n  (+2 more)";
        let not_element = "the match is not an element (use --click CSS)";
        for (names, node_type, problem, reason) in [
            (vec!["Save"; 7], 1, several.as_str(), "multiple_matches"),
            (vec!["Save"], 3, not_element, "refused"),
            (
                vec!["Save as"],
                1,
                "no element matched within 2s",
                "not_found",
            ),
        ] {
            let (done, methods) = act(2, move |method, call| {
                let reply = match method {
                    "Accessibility.getFullAXTree" => tree(&names),
                    "DOM.describeNode" if node_type != 1 => {
                        json!({"node": {"nodeType": node_type}})
                    }
                    _ => return None,
                };
                Some(vec![result(call, reply)])
            });
            let error = done.unwrap_err();
            assert_eq!(
                error.message,
                format!("--click-role button=Save: {problem}")
            );
            assert_eq!((error.code, error.reason), (1, Some(reason)));
            assert_eq!(count(&methods, "Runtime.callFunctionOn"), 0);
        }
        let (done, _) = act(2, |method, _| {
            (method == "Accessibility.getFullAXTree").then(Vec::new)
        });
        assert_eq!(
            done.unwrap_err().message,
            "--click-role button=Save: timed out after 2s before the click was sent: \
             the page did not answer (raise --timeout)"
        );
    }
}
