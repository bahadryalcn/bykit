use super::*;
use crate::capture::tests::{all_calls, closed, fake_tab, opening, result};
use std::thread::JoinHandle;

/// A short name for a call that asks or changes the page; other calls keep the method.
fn step(call: &Value) -> String {
    let params = &call["params"];
    let script = params["expression"].as_str().unwrap_or_default();
    match call["method"].as_str().unwrap() {
        "Runtime.evaluate" if script.ends_with(",true):{state:'lost'}") => "commit",
        // Of `--click` and `--fill`.
        "Runtime.evaluate" if script.contains("if(!true)return 'found'") => "commit",
        "Runtime.evaluate" => "check",
        "Input.dispatchMouseEvent" | "Input.dispatchKeyEvent" => params["type"].as_str().unwrap(),
        "Page.getNavigationHistory" => "catch up",
        "Page.handleJavaScriptDialog" => "answer",
        method => method,
    }
    .to_owned()
}

/// The short names among `calls`.
fn steps(calls: &[Value]) -> Vec<String> {
    let all = calls.iter().map(step);
    all.filter(|step| !step.contains('.')).collect()
}

/// A tab whose browser answers as `special` says, if it does, for a step and its call.
fn page_tab(
    seconds: u64,
    mut special: impl FnMut(&str, &Value) -> Option<Vec<Value>> + Send + 'static,
) -> (Tab, JoinHandle<Vec<Value>>) {
    let timeout = Duration::from_secs(seconds);
    fake_tab(timeout, OnDialog::Dismiss, move |call| {
        special(&step(call), call).unwrap_or_else(|| {
            let plain = match call["method"].as_str().unwrap() {
                "Page.getFrameTree" => json!({"frameTree": {"frame": {"id": "F"}}}),
                "Page.createIsolatedWorld" => json!({"executionContextId": 7}),
                _ => json!({}),
            };
            vec![result(call, plain)]
        })
    })
}

/// The reply to a script that returns `value`.
fn value(call: &Value, value: Value) -> Value {
    result(call, json!({"result": {"value": value}}))
}

/// The result of a check that finds the element with its middle at `x`.
fn found(x: u32) -> Value {
    json!({"state": "ok", "point": [x, 5], "box": [x - 1, 4, 2, 2]})
}

/// The reply to a check of an element that never moves.
fn still(call: &Value) -> Value {
    let script = call["params"]["expression"].as_str().unwrap();
    let moved = !script.ends_with(",null):{state:'lost'}");
    value(
        call,
        if moved {
            json!({"state": "ok", "there": true})
        } else {
            found(1)
        },
    )
}

#[test]
fn a_click_is_checked_after_each_move() {
    // The element moves away from the mouse once.
    let there = json!({"state": "ok", "there": true});
    let mut seen = vec![found(1), found(1), found(50), found(50), there].into_iter();
    let (mut tab, calls) = page_tab(20, move |step, call| {
        (step == "check").then(|| vec![value(call, seen.next().unwrap())])
    });
    pointer::click(&mut tab, "#a").unwrap();
    let calls = all_calls(tab, calls);
    assert_eq!(
        steps(&calls),
        [
            "check",
            "check",
            "mouseMoved",
            "check",
            "check",
            "mouseMoved",
            "check",
            "mousePressed",
            "catch up",
            "mouseReleased",
        ]
    );
    let at: Vec<f64> = calls
        .iter()
        .filter_map(|call| call["params"]["x"].as_f64())
        .collect();
    assert_eq!(at, [1.0, 50.0, 50.0, 50.0]);

    // Something covers it after the move, so nothing is pressed.
    let mut seen = vec![found(1), found(1)].into_iter();
    let covered = json!({"state": "covered", "by": "div#over"});
    let (mut tab, calls) = page_tab(20, move |step, call| {
        let next = || vec![value(call, seen.next().unwrap_or(covered.clone()))];
        (step == "check").then(next)
    });
    let error = pointer::click(&mut tab, "#a").unwrap_err();
    assert_eq!(error.message, "--real-click #a: covered by div#over");
    let steps = steps(&all_calls(tab, calls));
    assert_eq!(steps[..4], ["check", "check", "mouseMoved", "check"]);
    assert!(steps[4..].iter().all(|step| step == "check"), "{steps:?}");
}

#[test]
fn the_release_waits_until_the_dialog_of_the_press_is_closed() {
    let mut reads = 0;
    let (mut tab, calls) = page_tab(20, move |step, call| match step {
        "check" => Some(vec![still(call)]),
        "mousePressed" => Some(vec![opening("alert"), result(call, json!({}))]),
        "catch up" => {
            reads += 1;
            // Closed only after the reply.
            (reads == 1).then(|| vec![result(call, json!({})), closed(false)])
        }
        _ => None,
    });
    // The reply to the press came while the dialog was open.
    let error = pointer::click(&mut tab, "#a").unwrap_err();
    assert_eq!(
        error.message,
        "--real-click #a: a dialog (alert) was open, so the page may have ignored the input"
    );
    assert_eq!(
        steps(&all_calls(tab, calls)),
        [
            "check",
            "check",
            "mouseMoved",
            "check",
            "mousePressed",
            "answer",
            "catch up",
            "catch up",
            "mouseReleased",
        ]
    );
}

/// Neither a page nor a browser that stops answering gets a second press or release.
#[test]
fn a_press_without_an_answer_gets_one_release() {
    for browser_answers in [true, false] {
        let (mut tab, calls) = page_tab(3, move |step, call| match step {
            "check" => Some(vec![still(call)]),
            "mousePressed" | "mouseReleased" => Some(Vec::new()),
            "catch up" if !browser_answers => Some(Vec::new()),
            _ => None,
        });
        let started = Instant::now();
        let error = pointer::click(&mut tab, "#a").unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(20));
        assert_eq!(
            error.message,
            "--real-click #a: timed out after 3s after its input was sent, which can still \
             take effect: the page did not answer (raise --timeout)"
        );
        assert_eq!(error.reason, Some("timeout"));
        assert_eq!(
            steps(&all_calls(tab, calls))[4..],
            ["mousePressed", "catch up", "mouseReleased"]
        );
    }
}

#[test]
fn actions_send_nothing_after_the_deadline() {
    let (mut tab, calls) = page_tab(0, |_, _| None);
    assert!(pointer::click(&mut tab, "#a").is_err());
    assert!(pointer::hover(&mut tab, "#a").is_err());
    assert!(select(&mut tab, "#a", "b").is_err());
    assert!(click(&mut tab, "#a").is_err());
    assert!(fill(&mut tab, "#a", "b").is_err());
    assert!(drag::run(&mut tab, "#a", "#b", (800, 600)).is_err());
    assert_eq!(
        press(&mut tab, "7").unwrap_err().message,
        "--press (one character): timed out after 0s before its input was sent \
         (raise --timeout)"
    );
    assert!(all_calls(tab, calls).is_empty());
}

#[test]
fn a_click_or_fill_is_sent_once() {
    type Action = fn(&mut Tab) -> Result<()>;
    let click_it: Action = |tab| click(tab, "#refused");
    let fill_it: Action = |tab| fill(tab, "#refused", "SECRET");
    let sent = "after its script was sent, which can still take effect";
    let silent = "the page did not answer (raise --timeout)";
    for (flag, action) in [("--click", click_it), ("--fill", fill_it)] {
        // The element goes away for a moment. The first attempt changed nothing.
        let mut states = vec!["missing", "found", "missing", "found", "ok"].into_iter();
        let (mut tab, calls) = page_tab(20, move |step, call| {
            let script = step == "check" || step == "commit";
            script.then(|| vec![value(call, json!(states.next().unwrap()))])
        });
        action(&mut tab).unwrap();
        assert_eq!(
            steps(&all_calls(tab, calls)),
            ["check", "check", "commit", "check", "commit"]
        );

        for (checks, commits, problem, all) in [
            // A slow handler holds up the reply, or the page was replaced.
            (
                vec!["found"],
                Vec::new(),
                format!("timed out after 2s {sent}: {silent}"),
                vec!["check", "commit"],
            ),
            (
                vec!["found"],
                vec!["error"],
                format!("failed {sent}: Runtime.evaluate: no"),
                vec!["check", "commit"],
            ),
            // Nothing is known about the element, or it was not there.
            (
                Vec::new(),
                Vec::new(),
                format!("timed out after 2s: {silent}"),
                vec!["check"],
            ),
            (
                vec!["missing"],
                Vec::new(),
                "no element matched within 2s".into(),
                vec!["check", "check"],
            ),
            (
                vec!["missing", "dialog"],
                Vec::new(),
                "timed out after 2s: a dialog (alert) blocks the page".into(),
                vec!["check", "check", "answer"],
            ),
        ] {
            let (mut checks, mut commits) = (checks.into_iter(), commits.into_iter());
            let (mut tab, calls) = page_tab(2, move |step, call| {
                let answer = match step {
                    "check" => checks.next(),
                    "commit" => commits.next(),
                    _ => return None,
                };
                Some(match answer {
                    None => Vec::new(),
                    Some("dialog") => vec![opening("alert")],
                    Some("error") => {
                        vec![json!({"id": call["id"], "error": {"message": "no"}})]
                    }
                    Some(state) => vec![value(call, json!(state))],
                })
            });
            let error = action(&mut tab).unwrap_err();
            assert_eq!(error.message, format!("{flag} #refused: {problem}"));
            // Not from the words of the selector.
            let reason = match problem.split(' ').next() {
                Some("timed") => "timeout",
                Some("no") => "not_found",
                _ => "browser",
            };
            assert_eq!((error.code, error.reason), (1, Some(reason)));
            assert_eq!(steps(&all_calls(tab, calls)), all);
        }
    }
}

/// The key is always released if it may be down, but never twice.
#[test]
fn a_key_gets_one_release() {
    let sent = "after its input was sent, which can still take effect";
    let silent = "the page did not answer (raise --timeout)";
    for (key, shown, fails, answers, all) in [
        (
            "7",
            "(one character)",
            "char",
            true,
            &["keyDown", "char", "catch up", "keyUp"][..],
        ),
        (
            "7",
            "(one character)",
            "keyDown",
            true,
            &["keyDown", "catch up", "keyUp"],
        ),
        (
            "Enter",
            "Enter",
            "keyDown",
            false,
            &["keyDown", "catch up", "keyUp"],
        ),
        (
            "Space",
            "Space",
            "keyUp",
            false,
            &["keyDown", "char", "catch up", "keyUp"],
        ),
    ] {
        let (mut tab, calls) = page_tab(2, move |step, call| {
            let refused = json!({"id": call["id"], "error": {"message": "no"}});
            (step == fails).then(|| if answers { vec![refused] } else { Vec::new() })
        });
        let problem = if answers {
            format!("failed {sent}: Input.dispatchKeyEvent: no")
        } else {
            format!("timed out after 2s {sent}: {silent}")
        };
        let error = press(&mut tab, key).unwrap_err();
        assert_eq!(error.message, format!("--press {shown}: {problem}"));
        assert_eq!(steps(&all_calls(tab, calls)), all);
    }
    let (mut tab, calls) = page_tab(20, |_, _| None);
    press(&mut tab, "Enter").unwrap();
    assert_eq!(
        steps(&all_calls(tab, calls)),
        ["keyDown", "catch up", "keyUp"]
    );
}

/// A tab for a drag between two elements; `special` as for `page_tab`.
fn drag_tab(
    seconds: u64,
    mut special: impl FnMut(&str, &Value) -> Option<Vec<Value>> + Send + 'static,
) -> (Tab, JoinHandle<Vec<Value>>) {
    page_tab(seconds, move |step, call| {
        if step == "check" && call["params"].get("contextId").is_none() {
            let points = json!({"points": [[10, 10], [100, 10]]});
            return Some(vec![value(call, points)]);
        }
        special(step, call)
    })
}

#[test]
fn a_drag_gets_one_release() {
    let count = |calls: &[Value], wanted: &str| {
        let found = calls.iter().filter(|call| step(call) == wanted);
        found.count()
    };
    // Without an answer, the first release can still arrive.
    let (mut tab, calls) = drag_tab(5, |step, _| (step == "mouseReleased").then(Vec::new));
    let error = drag::run(&mut tab, "#a", "#b", (800, 600)).unwrap_err();
    assert_eq!(
        error.message,
        "--drag #a #b: timed out after 5s during the drag (raise --timeout)"
    );
    let calls = all_calls(tab, calls);
    assert_eq!(count(&calls, "mouseReleased"), 1);
    assert_eq!(count(&calls, "Input.setInterceptDrags"), 2);

    // With a dialog open, the page would ignore the release, so it waits.
    let (mut tab, calls) = drag_tab(20, |step, call| match step {
        "catch up" => Some(vec![opening("alert"), result(call, json!({}))]),
        "answer" => Some(vec![closed(false), result(call, json!({}))]),
        _ => None,
    });
    let error = drag::run(&mut tab, "#a", "#b", (800, 600)).unwrap_err();
    assert_eq!(
        error.message,
        "--drag #a #b: the page opened a dialog (alert); \
         it was dismissed and the mouse released"
    );
    let calls = all_calls(tab, calls);
    let steps = steps(&calls);
    let end = steps.len() - 3;
    assert_eq!(steps[end..], ["catch up", "answer", "mouseReleased"]);
    assert_eq!(count(&calls, "mouseReleased"), 1);

    let (mut tab, calls) = drag_tab(20, |_, _| None);
    drag::run(&mut tab, "#a", "#b", (800, 600)).unwrap();
    assert_eq!(count(&all_calls(tab, calls), "mouseReleased"), 1);
}

/// The reply to input that opens a dialog comes after the dialog was closed.
#[test]
fn input_that_opens_a_dialog_is_complete() {
    type Action = fn(&mut Tab) -> Result<()>;
    let click: Action = |tab| pointer::click(tab, "#a");
    let hover: Action = |tab| pointer::hover(tab, "#a");
    let key: Action = |tab| press(tab, "7");
    for (action, input) in [
        (click, "mouseMoved"),
        (click, "mousePressed"),
        (click, "mouseReleased"),
        (hover, "mouseMoved"),
        (key, "keyDown"),
        (key, "char"),
        (key, "keyUp"),
    ] {
        let mut waiting = None;
        let (mut tab, calls) = page_tab(20, move |step, call| match step {
            "check" => Some(vec![still(call)]),
            "answer" => Some(vec![
                closed(false),
                result(call, json!({})),
                waiting.take().unwrap(),
            ]),
            step if step == input => {
                waiting = Some(result(call, json!({})));
                Some(vec![opening("alert")])
            }
            _ => None,
        });
        action(&mut tab).unwrap();
        let steps = steps(&all_calls(tab, calls));
        let count = steps.iter().filter(|step| *step == input).count();
        assert_eq!(count, 1, "{steps:?}");
    }
}

/// The browser drops input while a dialog is open, and replies at once.
#[test]
fn input_that_may_be_ignored_is_an_error_and_not_repeated() {
    type Action = fn(&mut Tab) -> Result<()>;
    let click: Action = |tab| pointer::click(tab, "#a");
    let hover: Action = |tab| pointer::hover(tab, "#a");
    let key: Action = |tab| press(tab, "7");
    let (real, one) = ("--real-click #a", "--press (one character)");
    let button = ", and the mouse button can still be down";
    let held = ", and the key can still be down";
    // The action, its name, the ignored input, the end of the error, the next input.
    for (action, name, input, more, next) in [
        (click, real, "mousePressed", "", Some("mouseReleased")),
        (click, real, "mouseReleased", button, None),
        (hover, "--hover #a", "mouseMoved", "", None),
        (key, one, "keyDown", "", Some("keyUp")),
        (key, one, "char", "", Some("keyUp")),
        (key, one, "keyUp", held, None),
    ] {
        let (mut tab, calls) = page_tab(20, move |step, call| match step {
            "check" => Some(vec![still(call)]),
            "answer" => Some(vec![closed(false), result(call, json!({}))]),
            step if step == input => Some(vec![opening("alert"), result(call, json!({}))]),
            _ => None,
        });
        let error = action(&mut tab).unwrap_err();
        let problem = "a dialog (alert) was open, so the page may have ignored the input";
        assert_eq!(error.message, format!("{name}: {problem}{more}"));
        assert_eq!((error.code, error.reason), (1, Some("refused")));
        // This closes the dialog.
        tab.finish_dialogs();
        let mut steps = steps(&all_calls(tab, calls));
        steps.retain(|step| !["answer", "catch up"].contains(&step.as_str()));
        let at = steps.iter().position(|step| step == input).unwrap();
        let after: Vec<&str> = steps[at + 1..].iter().map(String::as_str).collect();
        assert_eq!(after, Vec::from_iter(next));
    }
}

/// Nothing is pressed yet, so the move before a click can be made again.
#[test]
fn a_click_repeats_a_move_that_may_be_ignored() {
    let mut moves = 0;
    let (mut tab, calls) = page_tab(20, move |step, call| match step {
        "check" => Some(vec![still(call)]),
        "answer" => Some(vec![closed(false), result(call, json!({}))]),
        "mouseMoved" => {
            moves += 1;
            (moves == 1).then(|| vec![opening("alert"), result(call, json!({}))])
        }
        _ => None,
    });
    pointer::click(&mut tab, "#a").unwrap();
    let mut steps = steps(&all_calls(tab, calls));
    steps.retain(|step| step.starts_with("mouse"));
    assert_eq!(
        steps,
        ["mouseMoved", "mouseMoved", "mousePressed", "mouseReleased"]
    );
}

/// The dialog closes only during the last step, after the deadline, or never.
#[test]
fn a_release_waits_for_the_dialog_until_the_last_step() {
    type Action = fn(&mut Tab) -> Result<()>;
    let click: Action = |tab| pointer::click(tab, "#a");
    let key: Action = |tab| press(tab, "Enter");
    for (action, name, down, up) in [
        (click, "--real-click #a", "mousePressed", "mouseReleased"),
        (key, "--press Enter", "keyDown", "keyUp"),
    ] {
        for closes in [true, false] {
            let mut reads = 0;
            let (mut tab, calls) = page_tab(3, move |step, call| match step {
                "check" => Some(vec![still(call)]),
                "answer" => Some(Vec::new()),
                "catch up" => {
                    reads += 1;
                    let reply = result(call, json!({}));
                    (closes && reads == 2).then(|| vec![closed(false), reply])
                }
                step if step == down => Some(vec![opening("alert")]),
                _ => None,
            });
            let error = action(&mut tab).unwrap_err();
            assert_eq!(
                error.message,
                format!(
                    "{name}: timed out after 3s after its input was sent, which can still \
                     take effect: a dialog (alert) blocks the page"
                )
            );
            let lines = tab.finish_dialogs();
            let outcome = if closes { "dismissed" } else { "not answered" };
            assert_eq!(lines[1], format!("alert: {outcome}"));
            let steps = steps(&all_calls(tab, calls));
            let at = steps.iter().position(|step| step == down).unwrap();
            let expected = [down, "answer", "catch up", "catch up", up];
            assert_eq!(steps[at..at + expected.len()], expected);
            let count = steps.iter().filter(|step| *step == up).count();
            assert_eq!(count, 1, "{steps:?}");
        }
    }
}

#[test]
fn a_drag_ignores_the_events_of_an_earlier_one() {
    let event = |data: &str| json!({"method": "Input.dragIntercepted", "params": {"data": data}});
    for native in [false, true] {
        let mut new = native.then(|| event("new"));
        let (mut tab, calls) = drag_tab(20, move |step, call| {
            let moved = step == "mouseMoved";
            let pressed = call["params"]["buttons"] == 1;
            let sent = if step == "Input.setInterceptDrags" || (moved && !pressed) {
                Some(event("old"))
            } else if moved {
                new.take()
            } else {
                None
            };
            sent.map(|sent| vec![sent, result(call, json!({}))])
        });
        drag::run(&mut tab, "#a", "#b", (800, 600)).unwrap();
        let calls = all_calls(tab, calls);
        let sent: Vec<&Value> = calls
            .iter()
            .filter(|call| call["method"] == "Input.dispatchDragEvent")
            .map(|call| &call["params"]["data"])
            .collect();
        assert_eq!(sent.len(), if native { 4 } else { 0 });
        assert!(sent.iter().all(|data| **data == "new"), "{sent:?}");
    }
}

#[test]
fn a_drag_says_at_the_deadline_what_is_known() {
    let silent = "timed out after 3s: the page did not answer (raise --timeout)";
    for (answers, problem, reason) in [
        (Vec::new(), silent, "timeout"),
        (
            vec![json!({"missing": 1})],
            "no element matched #b within 3s",
            "not_found",
        ),
        (
            vec![json!({"missing": 1}), json!({"covered": 0})],
            "another element covers #a",
            "refused",
        ),
    ] {
        let mut answers = answers.into_iter();
        let (mut tab, calls) = page_tab(3, move |step, call| {
            let mut answer = || answers.next().map(|seen| value(call, seen));
            (step == "check").then(|| answer().into_iter().collect())
        });
        let error = drag::run(&mut tab, "#a", "#b", (800, 600)).unwrap_err();
        assert_eq!(error.message, format!("--drag #a #b: {problem}"));
        assert_eq!((error.code, error.reason), (1, Some(reason)));
        all_calls(tab, calls);
    }
    let (mut tab, calls) = page_tab(0, |_, _| None);
    let error = drag::run(&mut tab, "#a", "#b", (800, 600)).unwrap_err();
    assert_eq!(
        error.message,
        "--drag #a #b: timed out after 0s before the drag was sent (raise --timeout)"
    );
    all_calls(tab, calls);
}

#[test]
fn errors_name_the_action_also_before_its_first_check() {
    type Action = fn(&mut Tab) -> Result<()>;
    let click: Action = |tab| pointer::click(tab, "#a");
    let hover: Action = |tab| pointer::hover(tab, "#a");
    for (action, message) in [
        (click, "--real-click #a: failed before the click was sent"),
        (hover, "--hover #a: failed before its input was sent"),
    ] {
        let (mut tab, calls) = page_tab(20, |step, call| {
            let refused = json!({"id": call["id"], "error": {"message": "no"}});
            (step == "Page.bringToFront").then(|| vec![refused])
        });
        let error = action(&mut tab).unwrap_err();
        assert_eq!(error.message, format!("{message}: Page.bringToFront: no"));
        assert_eq!(error.reason, Some("browser"));
        assert!(steps(&all_calls(tab, calls)).is_empty());
    }
}

#[test]
fn clicks_that_open_something_native_are_refused() {
    for (state, problem) in [
        (
            "native-list",
            "a native list, which bykit cannot use (use --select)",
        ),
        ("file-input", "a file dialog, which bykit cannot use"),
    ] {
        let (mut tab, calls) = page_tab(20, move |step, call| {
            (step == "check").then(|| vec![value(call, json!({ "state": state }))])
        });
        let error = pointer::click(&mut tab, "#a").unwrap_err();
        assert_eq!(
            error.message,
            format!("--real-click #a: a click would open {problem}")
        );
        assert_eq!(error.reason, Some("refused"));
        let steps = steps(&all_calls(tab, calls));
        assert!(steps.iter().all(|step| step == "check"), "{steps:?}");
    }
}

#[test]
fn errors_count_the_actions_before_them() {
    let press = || Action::Press("7".into());
    let click = || Action::Click("#SECRET".into());
    for (actions, line) in [
        (vec![click(), press()], ""),
        (
            vec![press(), click(), press()],
            "\n1 of 3 actions completed before this error",
        ),
        // The output can fail, too.
        (vec![press()], "\n1 of 1 action completed before this error"),
    ] {
        let pressed = !line.is_empty();
        let (mut tab, calls) = page_tab(20, |step, call| match step {
            "check" => Some(vec![json!({"id": call["id"], "error": {"message": "no"}})]),
            "keyDown" => {
                let reply = result(call, json!({}));
                Some(vec![opening("alert"), closed(false), reply])
            }
            _ => None,
        });
        let options = Options {
            url: None,
            size: (800, 600),
            theme: None,
            text: None,
            html: None,
            extract: None,
            annotate: None,
            eval: None,
            console: false,
            actions: &actions,
            summary: false,
            wait_ms: 0,
            wait_for: None,
            timeout: Duration::from_secs(20),
            tab: None,
            tabs: false,
            close_tab: None,
            a11y: None,
            a11y_changes: None,
            interactive: None,
            changes: false,
            axe: None,
            network: false,
            evidence: None,
            on_dialog: OnDialog::Dismiss,
        };
        let error = read(&mut tab, &options, None, "", None).unwrap_err();
        let dialogs = if pressed {
            "\n--- dialogs: 1 ---\nalert: dismissed"
        } else {
            ""
        };
        assert_eq!(
            error.message,
            format!("Runtime.evaluate: no{line}{dialogs}")
        );
        drop(tab);
        calls.join().unwrap();
    }
}

fn read_options(actions: &[Action]) -> Options<'_> {
    Options {
        url: None,
        size: (800, 600),
        theme: None,
        text: None,
        html: None,
        extract: None,
        annotate: None,
        eval: None,
        console: false,
        actions,
        summary: false,
        wait_ms: 0,
        wait_for: None,
        timeout: Duration::from_secs(20),
        tab: None,
        tabs: false,
        close_tab: None,
        a11y: None,
        a11y_changes: None,
        interactive: None,
        changes: false,
        axe: None,
        network: false,
        evidence: None,
        on_dialog: OnDialog::Dismiss,
    }
}

#[test]
fn plain_reads_skip_bring_to_front_round_trip() {
    let head = json!(["Title", "http://example.invalid/", "Body"]);
    let methods_of = |calls: &[Value]| -> Vec<String> {
        calls
            .iter()
            .map(|call| call["method"].as_str().unwrap().to_owned())
            .collect()
    };

    // Default body read and explicit `--text` take 4 sequential calls on the tab, with no
    // `Page.bringToFront`.
    for text in [None, Some(None)] {
        let head = head.clone();
        let (mut tab, calls) = page_tab(20, move |step, call| {
            (step == "check").then(|| vec![value(call, head.clone())])
        });
        let mut options = read_options(&[]);
        options.text = text;
        let output = read(&mut tab, &options, None, "", None).unwrap();
        assert!(output.text.contains("Body"), "{}", output.text);
        let called = methods_of(&all_calls(tab, calls));
        assert_eq!(
            called,
            [
                "Emulation.setDeviceMetricsOverride",
                "Emulation.setEmulatedMedia",
                "Runtime.evaluate",
                "Page.getNavigationHistory",
            ]
        );
    }

    // Console-only and HTML-only reads also omit `Page.bringToFront`.
    let head_pair = json!(["Title", "http://example.invalid/"]);
    let (mut tab, calls) = page_tab(20, move |step, call| {
        (step == "check").then(|| vec![value(call, head_pair.clone())])
    });
    let mut options = read_options(&[]);
    options.console = true;
    read(&mut tab, &options, None, "", None).unwrap();
    let called = methods_of(&all_calls(tab, calls));
    assert!(
        !called.iter().any(|m| m == "Page.bringToFront"),
        "{called:?}"
    );
}

#[test]
fn navigation_actions_and_scripts_bring_tab_to_front_in_tab_setup() {
    let methods_of = |calls: &[Value]| -> Vec<String> {
        calls
            .iter()
            .map(|call| call["method"].as_str().unwrap().to_owned())
            .collect()
    };

    // Navigation brings the tab to front before `Page.navigate`, so load scripts have focus.
    let (mut tab, calls) = page_tab(20, |step, call| match step {
        "Page.navigate" => Some(vec![
            result(call, json!({"loaderId": "L1"})),
            json!({"method": "Page.loadEventFired"}),
        ]),
        "check" => Some(vec![value(
            call,
            json!(["Title", "http://example.invalid/", "Body"]),
        )]),
        _ => None,
    });
    let mut options = read_options(&[]);
    options.url = Some("http://example.invalid/");
    read(&mut tab, &options, None, "", None).unwrap();
    let called = methods_of(&all_calls(tab, calls));
    let front = called.iter().position(|m| m == "Page.bringToFront");
    let nav = called.iter().position(|m| m == "Page.navigate");
    assert!(front.is_some() && front < nav, "{called:?}");

    // Actions (`--click`, `--fill`, `--press`, `--flow`), `--eval`, and `--axe` all require
    // `Page.bringToFront` in `tab_setup`, and any error from it keeps phase `tab_setup`.
    let action_cases: Vec<Vec<Action>> = vec![
        vec![Action::Click("#b".into())],
        vec![Action::Fill("#q".into(), "v".into())],
        vec![Action::Press("Tab".into())],
        vec![Action::Flow(Box::new(Action::Click("#b".into())))],
    ];
    for actions in &action_cases {
        let (mut tab, calls) = page_tab(20, |step, call| {
            let refused = json!({"id": call["id"], "error": {"message": "no"}});
            (step == "Page.bringToFront").then(|| vec![refused])
        });
        let options = read_options(actions);
        let error = read(&mut tab, &options, None, "", None).unwrap_err();
        assert_eq!(error.phase, Some("tab_setup"), "{}", error.message);
        let expected = if matches!(actions.first(), Some(Action::Flow(_))) {
            "flow: browser operation failed"
        } else {
            "Page.bringToFront: no"
        };
        assert_eq!(error.message, expected);
        let called = methods_of(&all_calls(tab, calls));
        assert_eq!(
            called,
            [
                "Emulation.setDeviceMetricsOverride",
                "Emulation.setEmulatedMedia",
                "Page.bringToFront",
                "Page.getNavigationHistory",
            ]
        );
    }

    for (eval, axe) in [(Some("1"), None), (None, Some(Path::new("axe.js")))] {
        let (mut tab, calls) = page_tab(20, |step, call| {
            let refused = json!({"id": call["id"], "error": {"message": "no"}});
            (step == "Page.bringToFront").then(|| vec![refused])
        });
        let mut options = read_options(&[]);
        options.eval = eval;
        options.axe = axe;
        let error = read(&mut tab, &options, None, "", None).unwrap_err();
        assert_eq!(error.phase, Some("tab_setup"), "{}", error.message);
        assert_eq!(error.message, "Page.bringToFront: no");
        let called = methods_of(&all_calls(tab, calls));
        assert!(
            called.iter().any(|m| m == "Page.bringToFront"),
            "{called:?}"
        );
        assert!(
            !called.iter().any(|m| m == "Runtime.evaluate"),
            "{called:?}"
        );
    }
}

#[test]
fn a_select_is_changed_once() {
    // The option is missing for a moment. The first attempt changed nothing.
    let mut attempts = 0;
    let (mut tab, calls) = page_tab(20, move |step, call| {
        let state = match step {
            "check" => "ok",
            "commit" => {
                attempts += 1;
                ["no-option", "ok"][usize::from(attempts > 1)]
            }
            _ => return None,
        };
        Some(vec![value(call, json!({ "state": state }))])
    });
    select(&mut tab, "#s", "SECRET").unwrap();
    assert_eq!(
        steps(&all_calls(tab, calls)),
        ["check", "commit", "check", "commit"]
    );

    // Nobody knows whether these attempts changed something, so there is only one.
    for (answers, problem) in [
        (true, "failed after its script was sent, which can still take effect: Runtime.evaluate: no context"),
        (false, "timed out after 3s after its script was sent, which can still take effect: the page did not answer (raise --timeout)"),
    ] {
        let (mut tab, calls) = page_tab(3, move |step, call| match step {
            "check" => Some(vec![value(call, json!({"state": "ok"}))]),
            "commit" => {
                let refused = json!({"id": call["id"], "error": {"message": "no context"}});
                Some(if answers { vec![refused] } else { Vec::new() })
            }
            _ => None,
        });
        let error = select(&mut tab, "#s", "SECRET").unwrap_err();
        assert_eq!(error.message, format!("--select #s: {problem}"));
        assert_eq!(steps(&all_calls(tab, calls)), ["check", "commit"]);
    }
    let (mut tab, calls) = page_tab(20, |step, call| match step {
        "check" => Some(vec![value(call, json!({"state": "ok"}))]),
        "commit" => Some(vec![value(call, Value::Null)]),
        _ => None,
    });
    let error = select(&mut tab, "#s", "SECRET").unwrap_err();
    assert_eq!(
        error.message,
        "--select #s: failed after its script was sent, which can still take effect: \
         unexpected answer from the page"
    );
    assert_eq!(steps(&all_calls(tab, calls)), ["check", "commit"]);
}

#[test]
fn a_check_goes_on_in_a_new_world_when_the_page_was_replaced() {
    let mut checks = 0;
    let (mut tab, calls) = page_tab(20, move |step, call| {
        if step == "commit" {
            return Some(vec![value(call, json!({"state": "ok"}))]);
        }
        if step != "check" {
            return None;
        }
        checks += 1;
        Some(vec![match checks {
            1 | 3 => value(call, json!({"state": "missing"})),
            // The old world is gone, or its id means another one.
            2 => json!({"id": call["id"], "error": {"message": "no context"}}),
            4 => value(call, json!({"state": "lost"})),
            _ => value(call, json!({"state": "ok"})),
        }])
    });
    select(&mut tab, "#s", "b").unwrap();
    let calls = all_calls(tab, calls);
    let is_new: Vec<bool> = calls
        .iter()
        .filter_map(|call| call["params"]["expression"].as_str())
        .map(|script| script.starts_with("self===top&&(globalThis.bykitWorld="))
        .collect();
    assert_eq!(is_new, [true, false, true, false, true, false]);
    let new = |call: &&Value| call["method"] == "Page.createIsolatedWorld";
    assert_eq!(calls.iter().filter(new).count(), 3);
}

/// The page is replaced after its world was made and before its first script ran. Then
/// the id of the world can mean one of page code.
#[test]
fn a_world_is_used_only_if_the_page_stayed_the_same() {
    let mut pages = vec!["old", "new", "new", "new"].into_iter();
    let (mut tab, calls) = page_tab(20, move |step, call| match step {
        "Page.getFrameTree" => {
            let frame = json!({"id": "F", "loaderId": pages.next().unwrap()});
            Some(vec![result(call, json!({"frameTree": {"frame": frame}}))])
        }
        "check" | "commit" => Some(vec![value(call, json!({"state": "ok"}))]),
        _ => None,
    });
    select(&mut tab, "#s", "b").unwrap();
    let calls = all_calls(tab, calls);
    assert_eq!(steps(&calls), ["check", "check", "commit"]);
    // Each world has its own mark, and the commit asks for the last one.
    let marks: Vec<&str> = calls
        .iter()
        .filter_map(|call| call["params"]["expression"].as_str())
        .map(|script| script.split('\'').nth(1).unwrap())
        .collect();
    assert_ne!(marks[0], marks[1]);
    assert_eq!(marks[1], marks[2]);
}

/// The error must not depend on when the last check runs: here, all checks are
/// answered, or only the first two.
#[test]
fn the_deadline_reports_what_the_answered_checks_found() {
    type Action = fn(&mut Tab) -> Result<()>;
    let click: Action = |tab| pointer::click(tab, "#a");
    let hover: Action = |tab| pointer::hover(tab, "#a");
    let choose: Action = |tab| select(tab, "#a", "SECRET");
    let mut cases = Vec::new();
    for (flag, action) in [("--real-click", click), ("--hover", hover)] {
        for (state, problem) in [
            ("missing", "no element matched"),
            ("hidden", "the element did not become visible"),
            ("empty", "the element did not get a size"),
            ("outside", "the element did not come into view"),
            ("moving", "the element did not stop moving"),
        ] {
            cases.push((flag, action, state, problem));
        }
    }
    cases.push(("--select", choose, "missing", "no element matched"));
    std::thread::scope(|scope| {
        for (flag, action, state, problem) in cases {
            for answered in [u32::MAX, 2] {
                scope.spawn(move || {
                    let mut checks = 0;
                    let (mut tab, calls) = page_tab(3, move |step, call| {
                        if step != "check" {
                            return None;
                        }
                        checks += 1;
                        if checks > answered {
                            return Some(Vec::new());
                        }
                        let seen = match state {
                            "moving" => found(checks),
                            state => json!({ "state": state }),
                        };
                        Some(vec![value(call, seen)])
                    });
                    let error = action(&mut tab).unwrap_err();
                    assert_eq!(error.message, format!("{flag} #a: {problem} within 3s"));
                    // Nothing was sent that could change the page.
                    let steps = steps(&all_calls(tab, calls));
                    assert!(steps.iter().all(|step| step == "check"), "{steps:?}");
                });
            }
        }
    });
}

#[test]
fn a_page_that_stops_answering_is_named_only_if_nothing_else_is_known() {
    type Action = fn(&mut Tab) -> Result<()>;
    let click: Action = |tab| pointer::click(tab, "#a");
    let hover: Action = |tab| pointer::hover(tab, "#a");
    let choose: Action = |tab| select(tab, "#a", "SECRET");
    let silent = "timed out after 3s: the page did not answer (raise --timeout)";
    let again = "timed out after 3s before it could be checked again (raise --timeout)";
    let cases = [
        // The action, how many checks are answered, whether the move is, the error.
        ("--real-click", click, 0, true, silent),
        ("--hover", hover, 0, true, silent),
        ("--select", choose, 0, true, silent),
        ("--real-click", click, 1, true, again),
        ("--hover", hover, 1, true, again),
        // The check after the move has no answer.
        ("--real-click", click, 2, true, again),
        (
            "--real-click",
            click,
            2,
            false,
            "timed out after 3s before the click was sent: the page did not answer (raise --timeout)",
        ),
        (
            "--hover",
            hover,
            2,
            false,
            "timed out after 3s after its input was sent, which can still take effect: the page did not answer (raise --timeout)",
        ),
    ];
    std::thread::scope(|scope| {
        for (flag, action, answered, moves, problem) in cases {
            scope.spawn(move || {
                let mut checks = 0;
                let (mut tab, calls) = page_tab(3, move |step, call| match step {
                    "check" => {
                        checks += 1;
                        let seen = (checks <= answered).then(|| value(call, found(1)));
                        Some(seen.into_iter().collect())
                    }
                    "mouseMoved" if !moves => Some(Vec::new()),
                    _ => None,
                });
                let error = action(&mut tab).unwrap_err();
                assert_eq!(error.message, format!("{flag} #a: {problem}"));
                assert_eq!(error.reason, Some("timeout"));
                let steps = steps(&all_calls(tab, calls));
                assert!(!steps.contains(&"mousePressed".to_owned()), "{steps:?}");
            });
        }
    });

    // A dialog that stays open is why the page does not answer.
    let mut checks = 0;
    let (mut tab, calls) = page_tab(3, move |step, call| {
        if step != "check" {
            return None;
        }
        checks += 1;
        Some(vec![match checks {
            1 => value(call, json!({"state": "missing"})),
            _ => opening("alert"),
        }])
    });
    let error = select(&mut tab, "#a", "SECRET").unwrap_err();
    assert_eq!(
        error.message,
        "--select #a: timed out after 3s: a dialog (alert) blocks the page"
    );
    all_calls(tab, calls);
}

#[test]
fn fill_separator_respects_brackets_quotes_and_escapes() {
    assert_eq!(
        split_fill("[name=\"q\"]=a=b"),
        Some(("[name=\"q\"]", "a=b"))
    );
    assert_eq!(split_fill("#q="), Some(("#q", "")));
    assert_eq!(split_fill("[name=q]"), None);
    assert!(validate_key("Enter").is_ok());
    assert!(validate_key("invalid-key").is_err());
}

#[test]
fn actions_keep_command_line_order() {
    let parse = |args: &[&str]| {
        actions_from_args(args.iter().map(|arg| arg.to_string())).map(|actions| {
            actions
                .into_iter()
                .map(|action| match action {
                    Action::Click(selector) => format!("click {selector}"),
                    Action::ClickRef(reference) => format!("click-ref {reference}"),
                    Action::HoverRef(r) => format!("hover-ref {r}"),
                    Action::FillRef(r, text) => format!("fill-ref {r} {text}"),
                    Action::SelectRef(r, value) => format!("select-ref {r} {value}"),
                    Action::ClickRole(role, name) => format!("click-role {role} {name}"),
                    Action::RealClick(selector) => format!("real-click {selector}"),
                    Action::Hover(selector) => format!("hover {selector}"),
                    Action::Select(selector, option) => format!("select {selector} {option}"),
                    Action::Fill(selector, text) => format!("fill {selector} {text}"),
                    Action::Press(key) => format!("press {key}"),
                    Action::Drag(from, to) => format!("drag {from} {to}"),
                    Action::WaitText(text) => format!("wait-text {text}"),
                    Action::Expect(probe::Expectation::Text(text)) => format!("expect text={text}"),
                    _ => panic!("unexpected ordered action"),
                })
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(
        parse(&[
            "page",
            "URL",
            "--session",
            "s",
            "--click",
            "#a",
            "--drag",
            "[x=\"1\"]",
            "#b",
            "--tab",
            "t",
            "--a11y",
            "--fill=#q=v",
            "--network",
            "--drag",
            "#c",
            "#d",
            "--a11y=main",
            "--fill-ref=@1=a=b",
            "--select-ref",
            "@e4=",
            "--hover-ref=@3",
            "--click-ref=@e2",
            "--press",
            "Enter",
            "--wait-text=Done",
            "--expect",
            "text=Done",
            "--",
            "--click",
            "#no",
        ])
        .unwrap(),
        [
            "click #a",
            "drag [x=\"1\"] #b",
            "fill #q v",
            "drag #c #d",
            "fill-ref @1 a=b",
            "select-ref @e4 ",
            "hover-ref @3",
            "click-ref @e2",
            "press Enter",
            "wait-text Done",
            "expect text=Done",
        ]
    );
    assert_eq!(
        parse(&[
            "--select=[name=\"a\"]=x=y",
            "--dialog",
            "accept",
            "--hover",
            "#m",
            "--click",
            "#a",
            "--real-click=#b",
            "--select",
            "#s=",
            "--dialog=dismiss",
        ])
        .unwrap(),
        [
            "select [name=\"a\"] x=y",
            "hover #m",
            "click #a",
            "real-click #b",
            "select #s ",
        ]
    );
    // A value of another flag is never an action; `--a11y` takes no separate value.
    assert_eq!(
        parse(&["--tab", "--click", "--close-tab", "--drag"]).unwrap(),
        [""; 0]
    );
    assert_eq!(parse(&["--a11y", "--click", "#a"]).unwrap(), ["click #a"]);
    for bad in [
        &["--drag", "#a"][..],
        &["--drag"],
        &["--drag=#a", "#b"],
        &["--select", "#s"],
        &["--select", "[name=s]"],
        &["--hover"],
    ] {
        assert_eq!(parse(bad).unwrap_err().code, 2, "{bad:?}");
    }
}

#[test]
fn flow_parses_all_steps_without_exposing_values() {
    let actions = actions_from_flow(&json!([
        {"fill": "[name='q']=a=b"},
        {"click_ref": "@1"},
        {"fill_ref": "@e2="},
        {"hover_ref": "@3"},
        {"select_ref": "@4=X"},
        {"wait_for": "#status"},
        {"wait_text": "Ready"},
        {"expect": "url=https://example.test/?a=b"}
    ]))
    .unwrap();
    assert_eq!(
        actions.iter().map(flow::step_name).collect::<Vec<_>>(),
        [
            "fill",
            "click_ref",
            "fill_ref",
            "hover_ref",
            "select_ref",
            "wait_for",
            "wait_text",
            "expect"
        ]
    );
    assert!(
        matches!(actions[0].operation(), Action::Fill(css, text) if css == "[name='q']" && text == "a=b")
    );
    assert!(
        matches!(actions[2].operation(), Action::FillRef(id, text) if id == "@e2" && text.is_empty())
    );
    assert!(actions[1..5].iter().all(Action::uses_ref));
    for invalid in [
        json!({"private": "example"}),
        json!({"click": "#a", "expect": "text=example"}),
        json!({"expect": "private=example"}),
        json!({"fill": "=private-example"}),
        json!({"press": "private-example"}),
        json!({"wait_text": " "}),
        json!({"click": 3}),
    ] {
        let error = actions_from_flow(&json!([{"click": "#first"}, invalid]))
            .err()
            .unwrap();
        assert_eq!(error.code, 2);
        assert!(error.message.contains("step 2"), "{}", error.message);
        assert!(!error.message.contains("private") && !error.message.contains("example"));
    }
}

#[test]
fn flow_file_rejects_duplicate_keys_and_trailing_data() {
    use std::io::Write;
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(
        br##"[{"click":"#first"},{"fill":"#password=secret","fill":"#password=other"}]"##,
    )
    .unwrap();
    let error = actions_from_file(file.path()).err().unwrap();
    assert!(error.message.contains("step 2"), "{}", error.message);
    assert!(!error.message.contains("secret"));

    let mut trailing = tempfile::NamedTempFile::new().unwrap();
    trailing.write_all(br##"[{"click":"#first"}] []"##).unwrap();
    assert!(actions_from_file(trailing.path()).is_err());
}

#[test]
fn flow_output_masks_entered_values_and_common_escaped_forms() {
    let actions = actions_from_flow(&json!([{"fill_ref": "@1=s<e c&\""}])).unwrap();
    let redactor = flow::Redactor::new(&actions);
    let output =
        redactor.redact("s<e c&\" s&lt;e c&amp;&quot; s%3Ce+c%26%22 s<e c&\\\"".to_owned());
    assert_eq!(output, "[redacted] [redacted] [redacted] [redacted]");
}

#[test]
fn values_render_compactly() {
    assert_eq!(
        render_value(&json!({"type": "string", "value": "hi"})),
        "hi"
    );
    assert_eq!(render_value(&json!({"type": "undefined"})), "undefined");
    assert_eq!(
        render_value(&json!({"type": "object", "value": {"a": [1, 2]}})),
        r#"{"a":[1,2]}"#
    );
    assert_eq!(
        render_value(&json!({"type": "object", "subtype": "null", "value": null})),
        "null"
    );
    assert_eq!(
        render_value(&json!({"type": "function", "description": "function f() {}"})),
        "function f() {}"
    );
}

#[test]
fn console_events_become_one_line_each() {
    let events = vec![
        json!({"method": "Runtime.consoleAPICalled", "params": {"type": "error",
            "args": [{"type": "string", "value": "boom"}, {"type": "number", "value": 2}],
            "stackTrace": {"callFrames": [{"url": "http://x/app.js", "lineNumber": 11}]}}}),
        json!({"method": "Runtime.exceptionThrown", "params": {"exceptionDetails": {
            "text": "Uncaught", "url": "http://x/", "lineNumber": 0,
            "exception": {"description": "TypeError: x is undefined\n    at f (app.js:3)"}}}}),
        json!({"method": "Log.entryAdded", "params": {"entry": {"level": "error",
            "text": "Failed to load resource: 404", "url": "http://x/missing.css"}}}),
        json!({"method": "Page.frameNavigated", "params": {}}),
    ];
    let lines = |events: &[Value], redact| -> Vec<String> {
        let lines = events
            .iter()
            .filter_map(|event| console_line(event, redact));
        lines.collect()
    };
    assert_eq!(
        lines(&events, false),
        [
            "error: boom 2 (app.js:12)",
            "exception: TypeError: x is undefined (x:1)",
            "error: Failed to load resource: 404 (missing.css)",
        ]
    );
    let long = vec![
        json!({"method": "Runtime.consoleAPICalled", "params": {"type": "log",
        "args": [{"type": "string", "value": "y".repeat(1000)}]}}),
    ];
    assert_eq!(lines(&long, false)[0].chars().count(), CONSOLE_CHARS + 1);
    let secret = vec![
        json!({"method": "Runtime.consoleAPICalled", "params": {"type": "log",
        "args": [{"type": "string", "value": "got http://u:S@h/?t=S"}],
        "stackTrace": {"callFrames": [{"url": "http://h/app.js?t=S#S", "lineNumber": 4}]}}}),
        json!({"method": "Log.entryAdded", "params": {"entry": {"level": "error",
        "text": "Failed to load resource: the server responded with a status of 404 (S (S))",
        "url": "http://h/a.css?t=S"}}}),
    ];
    assert_eq!(
        lines(&secret, true),
        [
            "log: got http://h/?t=… (app.js?t=…:5)",
            "error: Failed to load resource: the server responded with a status of 404 (a.css?t=…)"
        ]
    );
}

#[test]
fn console_output_is_limited_and_says_so() {
    let event = |kind: &str, text: String, time: usize| {
        json!({"method": "Runtime.consoleAPICalled", "params": {"type": kind,
            "timestamp": time, "args": [{"type": "string", "value": text}]}})
    };
    let mut console = Console::new(Some(1000.0), false);
    assert_eq!(console.lines(), ["--- console: 0 ---"]);
    let half = MAX_CONSOLE / 2;
    for index in 0..MAX_CONSOLE + 10 {
        // Messages from before this call are not counted.
        console.event(&event("log", "old".into(), 999));
        let kind = if index % 5 == 0 { "error" } else { "log" };
        console.event(&event(kind, index.to_string(), 1000 + index));
        if index + 1 == MAX_CONSOLE {
            let lines = console.lines();
            assert_eq!(lines.len(), 1 + MAX_CONSOLE);
            assert_eq!(lines[0], format!("--- console: {MAX_CONSOLE} ---"));
            assert_eq!(lines[1..3], ["error: 0", "log: 1"]);
        }
    }
    let lines = console.lines();
    assert_eq!(lines.len(), 1 + MAX_CONSOLE + 1);
    assert_eq!(lines[0], format!("--- console: {} ---", MAX_CONSOLE + 10));
    assert_eq!(lines[half], format!("log: {}", half - 1));
    assert_eq!(
        lines[half + 1],
        "(10 messages left out here, 2 of them errors)"
    );
    assert_eq!(lines[half + 2], format!("error: {}", half + 10));
    assert_eq!(lines.last().unwrap(), &format!("log: {}", MAX_CONSOLE + 9));

    // A new page starts again, with the same limit for old messages.
    console.clear();
    console.event(&event("log", "old".into(), 999));
    console.event(&event("log", "new".into(), 1000));
    assert_eq!(console.lines(), ["--- console: 1 ---", "log: new"]);

    // A long text can end anywhere, so no part of it is shown.
    let mut console = Console::new(None, true);
    let long = format!("http://u:SECRET{}@h/", "é".repeat(MAX_REDACTED));
    let length = long.chars().count();
    console.event(&event("log", long, 1));
    console.event(&event("log", "http://u:SECRET@h/".into(), 1));
    assert_eq!(
        console.lines()[1..],
        [
            format!("log: ({length} characters, too long to redact)"),
            "log: http://h/".into(),
        ]
    );
}
