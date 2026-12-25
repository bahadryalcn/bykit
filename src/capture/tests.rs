use super::*;
use std::thread::JoinHandle;

type Socket = WebSocket<TcpStream>;

/// A connection that can be used for `timeout`, and the browser's end of it, which
/// waits at most 20 seconds for a message.
fn connection(timeout: Duration) -> (Browser, Socket) {
    use tungstenite::protocol::Role;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (other, _) = listener.accept().unwrap();
    for (stream, limit) in [(&stream, 50), (&other, 20_000)] {
        let limit = Some(Duration::from_millis(limit));
        stream.set_read_timeout(limit).unwrap();
    }
    let deadline = from_now(timeout);
    let stream = Stream::new(stream, deadline);
    let socket = WebSocket::from_raw_socket(stream, Role::Client, None);
    let mut browser = Browser::new(socket, deadline, timeout);
    browser.dialogs.session = "S".into();
    let other = WebSocket::from_raw_socket(other, Role::Server, None);
    (browser, other)
}

/// The next call that arrives; `None` once the connection is closed.
fn next_call(socket: &mut Socket) -> Option<Value> {
    loop {
        match socket.read() {
            Ok(Message::Text(text)) => return Some(serde_json::from_str(&text).unwrap()),
            Ok(_) => {}
            Err(_) => return None,
        }
    }
}

fn reply(socket: &mut Socket, message: &Value) -> tungstenite::Result<()> {
    socket.send(Message::text(message.to_string()))
}

/// A connection that can be used for `timeout`, to a browser that answers each call
/// with the messages from `answers`. Its thread returns all calls that it read, once
/// the connection is closed.
pub(crate) fn fake_browser(
    timeout: Duration,
    on_dialog: OnDialog,
    mut answers: impl FnMut(&Value) -> Vec<Value> + Send + 'static,
) -> (Browser, JoinHandle<Vec<Value>>) {
    let (mut browser, mut socket) = connection(timeout);
    browser.on_dialog = on_dialog;
    let calls = std::thread::spawn(move || {
        let mut calls = Vec::new();
        while let Some(call) = next_call(&mut socket) {
            for message in answers(&call) {
                // Fails once the connection is closed.
                let _ = reply(&mut socket, &message);
            }
            calls.push(call);
        }
        calls
    });
    (browser, calls)
}

/// A tab of `fake_browser`.
pub(crate) fn fake_tab(
    timeout: Duration,
    on_dialog: OnDialog,
    answers: impl FnMut(&Value) -> Vec<Value> + Send + 'static,
) -> (Tab, JoinHandle<Vec<Value>>) {
    let (browser, calls) = fake_browser(timeout, on_dialog, answers);
    (tab(browser), calls)
}

#[test]
fn a_navigation_reply_and_a_load_event_have_distinct_timeout_phases() {
    for (replied, phase) in [(false, "navigation"), (true, "load")] {
        let (mut tab, calls) =
            fake_tab(Duration::from_millis(300), OnDialog::Dismiss, move |call| {
                if replied {
                    vec![json!({"id": call["id"], "result": {"loaderId": "new"}})]
                } else {
                    Vec::new()
                }
            });
        let error = tab.load("https://example.invalid/private").unwrap_err();
        assert_eq!(error.phase, Some(phase), "{}", error.message);
        drop(tab);
        assert_eq!(calls.join().unwrap()[0]["method"], "Page.navigate");
    }
}

#[test]
fn dom_readiness_only_uses_the_document_that_committed() {
    for ready in [false, true] {
        let (mut tab, calls) =
            fake_tab(Duration::from_millis(350), OnDialog::Dismiss, move |call| {
                let mut replies = vec![
                    json!({"id": call["id"], "result": {"loaderId": "new"}}),
                    json!({"method": "Page.domContentEventFired"}),
                    json!({"method": "Page.frameNavigated", "params": {
                        "frame": {"id": "F", "loaderId": "new"}
                    }}),
                ];
                if ready {
                    replies.push(json!({"method": "Page.domContentEventFired"}));
                }
                replies
            });
        let result = tab.load_dom("http://example.invalid/");
        if ready {
            result.unwrap();
        } else {
            let error = result.unwrap_err();
            assert_eq!(error.phase, Some("load"), "{}", error.message);
        }
        drop(tab);
        assert_eq!(methods(&calls.join().unwrap()), ["Page.navigate"]);
    }
}

fn tab(browser: Browser) -> Tab {
    Tab {
        deadline: browser.deadline,
        timeout: browser.timeout,
        browser,
        session: "S".into(),
    }
}

/// Close the connection of a tab once its browser has read every call, and return them.
pub(crate) fn all_calls(mut tab: Tab, calls: JoinHandle<Vec<Value>>) -> Vec<Value> {
    let limit = Duration::from_secs(20);
    let last = tab.browser.clean_up(limit, "Test.last", json!({}));
    drop(tab);
    let mut calls = calls.join().unwrap();
    last.unwrap();
    assert_eq!(calls.pop().unwrap()["method"], "Test.last");
    calls
}

fn methods(calls: &[Value]) -> Vec<&str> {
    calls
        .iter()
        .map(|call| call["method"].as_str().unwrap())
        .collect()
}

/// The reply to `call`.
pub(crate) fn result(call: &Value, result: Value) -> Value {
    json!({"id": call["id"], "result": result})
}

pub(crate) fn opening(kind: &str) -> Value {
    json!({
        "method": "Page.javascriptDialogOpening",
        "params": {"type": kind, "message": "SECRET", "defaultPrompt": "SECRET",
            "url": "http://SECRET/"},
    })
}

pub(crate) fn closed(accepted: bool) -> Value {
    json!({
        "method": "Page.javascriptDialogClosed",
        "params": {"result": accepted, "userInput": "SECRET"},
    })
}

#[test]
fn dialogs_are_answered_while_a_call_waits() {
    for (on_dialog, accept, outcome) in [
        (OnDialog::Dismiss, false, "dismissed"),
        (OnDialog::Accept, true, "accepted"),
    ] {
        let (mut browser, mut socket) = connection(Duration::from_secs(20));
        browser.on_dialog = on_dialog;
        let other = std::thread::spawn(move || {
            let call = next_call(&mut socket).unwrap();
            for kind in ["confirm", "prompt"] {
                reply(&mut socket, &opening(kind)).unwrap();
                let answer = next_call(&mut socket).unwrap();
                assert_eq!(answer["method"], "Page.handleJavaScriptDialog");
                assert_eq!(answer["sessionId"], "S");
                // A prompt never gets a text.
                assert_eq!(answer["params"], json!({"accept": accept}));
                for message in [
                    json!({"method": "Input.dragIntercepted", "params": {}}),
                    closed(accept),
                    json!({"id": answer["id"], "result": {}}),
                ] {
                    reply(&mut socket, &message).unwrap();
                }
            }
            let message = json!({"id": call["id"], "result": {"value": 7}});
            reply(&mut socket, &message).unwrap();
            // No more calls: each dialog was answered once.
            next_call(&mut socket)
        });
        let result = browser.call(Some("S"), "Test.call", json!({})).unwrap();
        assert_eq!(result["value"], 7);
        // No other event is lost, and nothing of the dialogs is stored with them.
        assert_eq!(browser.events.len(), 2);
        let is_drag = |event: &Value| event["method"] == "Input.dragIntercepted";
        assert!(browser.events.iter().all(is_drag));
        assert_eq!(
            browser.dialogs.lines(),
            [
                "--- dialogs: 2 ---".to_owned(),
                format!("confirm: {outcome}"),
                format!("prompt: {outcome}"),
            ]
        );
        assert_eq!(browser.dialogs.open, None);
        assert!(!browser.dialogs.during_call);
        drop(browser);
        assert_eq!(other.join().unwrap(), None);
    }
}

#[test]
fn endless_dialogs_end_at_the_deadline_with_bounded_memory() {
    let (mut browser, mut socket) = connection(Duration::from_secs(1));
    browser.on_dialog = OnDialog::Dismiss;
    let other = std::thread::spawn(move || {
        // The call itself never gets a reply. Ends when the connection is closed.
        while next_call(&mut socket).is_some()
            && reply(&mut socket, &closed(false)).is_ok()
            && reply(&mut socket, &opening("alert")).is_ok()
        {}
    });
    let started = Instant::now();
    let error = browser.call(Some("S"), "Test.call", json!({})).unwrap_err();
    assert!(started.elapsed() < Duration::from_secs(10));
    assert!(error.message.starts_with("timed out after 1s"));
    assert!(browser.dialogs.during_call);
    assert!(browser.dialogs.total > 0);
    assert!(browser.dialogs.first.len() <= MAX_DIALOGS);
    assert!(browser.events.is_empty());
    drop(browser);
    other.join().unwrap();
}

#[test]
fn a_dialog_that_cannot_be_answered_is_named() {
    let (mut browser, mut socket) = connection(Duration::from_secs(3));
    browser.on_dialog = OnDialog::Dismiss;
    let other = std::thread::spawn(move || {
        next_call(&mut socket).unwrap();
        reply(&mut socket, &opening("alert")).unwrap();
        let answer = next_call(&mut socket).unwrap();
        let refused = json!({"id": answer["id"], "error": {"message": "no"}});
        reply(&mut socket, &refused).unwrap();
        // It is tried once.
        next_call(&mut socket)
    });
    let error = browser.call(Some("S"), "Test.call", json!({})).unwrap_err();
    assert_eq!(
        error.message,
        "timed out after 3s while waiting for the browser: a dialog (alert) blocks the page"
    );
    assert_eq!(
        browser.dialogs.lines(),
        ["--- dialogs: 1 ---", "alert: not answered"]
    );
    drop(browser);
    assert_eq!(other.join().unwrap(), None);
}

#[test]
fn only_cleanup_calls_are_sent_after_the_deadline() {
    let timeout = Duration::from_secs(20);
    let (mut tab, calls) = fake_tab(timeout, OnDialog::Dismiss, |call| {
        if call["method"] == "Test.unanswered" {
            return Vec::new();
        }
        vec![result(call, json!({}))]
    });
    tab.call("Test.first", json!({})).unwrap();
    assert!(tab.call_sent());

    tab.browser.deadline = Instant::now();
    // A pause can reach the deadline, which is not an error.
    tab.browser.pump().unwrap();
    let error = tab.call("Test.late", json!({})).unwrap_err();
    assert_eq!(
        error.message,
        timed_out(timeout, "waiting for the browser").message
    );
    assert!(!tab.call_sent());
    tab.browser.crashed = true;
    let error = tab.call("Test.late", json!({})).unwrap_err();
    assert_eq!(error.message, "the page crashed");
    assert!(!tab.call_sent());
    tab.browser.forget_crash();

    // The first one uses up the time, and the second one is sent anyway.
    tab.with_grace(Duration::from_millis(100), |tab| {
        for _ in 0..2 {
            assert!(tab.call("Test.unanswered", json!({})).is_err());
            assert!(tab.call_sent());
        }
    });
    assert!(tab.call("Test.late", json!({})).is_err());
    assert!(!tab.call_sent());
    assert_eq!(
        methods(&all_calls(tab, calls)),
        ["Test.first", "Test.unanswered", "Test.unanswered"]
    );
}

#[test]
fn the_last_step_finds_and_answers_dialogs_after_the_deadline() {
    for late in [false, true] {
        let mut dialogs = vec![opening("prompt"), opening("confirm")];
        let timeout = Duration::from_secs(20);
        let (mut tab, calls) = fake_tab(timeout, OnDialog::Dismiss, move |call| {
            let mut messages = Vec::new();
            if call["method"] == "Page.handleJavaScriptDialog" {
                messages.push(closed(false));
            }
            // Each one arrives before a reply, and the second one only after the
            // first one was closed.
            let first = dialogs.len() == 2 && call["method"] == "Page.getNavigationHistory";
            let second = dialogs.len() == 1 && !messages.is_empty();
            if first || second {
                messages.extend(dialogs.pop());
            }
            messages.push(result(call, json!({})));
            messages
        });
        if late {
            tab.browser.deadline = Instant::now();
        }
        let deadline = tab.browser.deadline;
        let error = tab.finish_failed(page::because("timeout", input("too late")));
        assert_eq!(
            error.message,
            "too late\n--- dialogs: 2 ---\nconfirm: dismissed\nprompt: dismissed"
        );
        assert_eq!((error.code, error.reason), (2, Some("timeout")));
        assert_eq!(tab.browser.deadline, deadline);
        let (read, answer) = ("Page.getNavigationHistory", "Page.handleJavaScriptDialog");
        assert_eq!(
            methods(&all_calls(tab, calls)),
            [read, answer, read, answer, read]
        );
    }
}

#[test]
fn the_last_step_does_not_wait_without_a_dialog() {
    // A busy machine can be slow, so one quick try is enough.
    let quick = (0..5).any(|_| {
        let timeout = Duration::from_secs(20);
        let (mut tab, calls) = fake_tab(timeout, OnDialog::Dismiss, |call| {
            vec![result(call, json!({}))]
        });
        let started = Instant::now();
        let lines = tab.finish_dialogs();
        let quick = started.elapsed() < DIALOG_GRACE / 2;
        assert!(lines.is_empty(), "{lines:?}");
        let calls = all_calls(tab, calls);
        assert_eq!(methods(&calls), ["Page.getNavigationHistory"]);
        quick
    });
    assert!(quick);
}

/// Without an answer, the last step must not use up the rest of the timeout.
#[test]
fn the_last_step_is_short_if_the_browser_is_gone() {
    let timeout = Duration::from_secs(60);
    let crash = || json!({"method": "Inspector.targetCrashed", "params": {}});
    let (silent, silent_calls) = fake_tab(timeout, OnDialog::Accept, |_| Vec::new());
    let (crashed, crashed_calls) = fake_tab(timeout, OnDialog::Accept, move |_| vec![crash()]);
    let (gone, socket) = connection(timeout);
    drop(socket);
    let mut gone = tab(gone);
    gone.browser.on_dialog = OnDialog::Accept;
    for mut tab in [silent, crashed, gone] {
        let deadline = tab.browser.deadline;
        let started = Instant::now();
        let error = page::because("browser", failed("the page crashed"));
        let error = tab.finish_failed(error);
        assert!(started.elapsed() < timeout / 3);
        assert_eq!(error.message, "the page crashed");
        assert_eq!((error.code, error.reason), (1, Some("browser")));
        assert_eq!(tab.browser.deadline, deadline);
    }
    silent_calls.join().unwrap();
    crashed_calls.join().unwrap();
}

#[test]
fn a_dialog_while_attaching_is_answered_only_if_dialogs_are() {
    for (on_dialog, message) in [
        (
            OnDialog::Dismiss,
            "Page.enable: no\n--- dialogs: 1 ---\nalert: dismissed",
        ),
        (OnDialog::Leave, "Page.enable: no"),
    ] {
        let timeout = Duration::from_secs(20);
        let (browser, calls) = fake_browser(timeout, on_dialog, |call| {
            match call["method"].as_str().unwrap() {
                "Target.attachToTarget" => vec![result(call, json!({"sessionId": "S"}))],
                "Page.enable" => {
                    let refused = json!({"id": call["id"], "error": {"message": "no"}});
                    vec![opening("alert"), refused]
                }
                "Page.handleJavaScriptDialog" => {
                    vec![closed(false), result(call, json!({}))]
                }
                _ => vec![result(call, json!({}))],
            }
        });
        let error = Tab::attach(browser, "T", timeout, false).err().unwrap();
        assert_eq!(error.message, message);
        let calls = calls.join().unwrap();
        let last_step = methods(&calls).contains(&"Page.getNavigationHistory");
        assert_eq!(last_step, on_dialog == OnDialog::Dismiss);
    }
}

#[test]
fn dialogs_are_listed_up_to_a_limit() {
    let mut dialogs = Dialogs::default();
    // Without an open dialog this changes nothing.
    dialogs.closed(false);
    assert!(dialogs.lines().is_empty());
    dialogs.opened(Some("beforeunload"));
    assert_eq!(
        dialogs.lines(),
        ["--- dialogs: 1 ---", "beforeunload: not answered"]
    );
    dialogs.closed(true);
    assert!(!dialogs.stayed);
    dialogs.opened(Some("SECRET"));
    dialogs.closed(false);
    dialogs.opened(Some("beforeunload"));
    dialogs.closed(false);
    assert!(dialogs.stayed);
    assert_eq!(
        dialogs.lines(),
        [
            "--- dialogs: 3 ---",
            "beforeunload: accepted",
            "unknown: dismissed",
            "beforeunload: dismissed, so the page stayed open",
        ]
    );
    for _ in 3..MAX_DIALOGS + 4 {
        dialogs.opened(Some("alert"));
        dialogs.closed(false);
    }
    let lines = dialogs.lines();
    assert_eq!(lines.len(), 1 + MAX_DIALOGS + 1);
    assert_eq!(lines[0], format!("--- dialogs: {} ---", MAX_DIALOGS + 4));
    assert_eq!(lines[MAX_DIALOGS + 1], "(+4 more)");
    // A cancelled navigation is reported even if its dialog is not listed.
    dialogs.opened(Some("beforeunload"));
    dialogs.closed(false);
    assert_eq!(
        dialogs.lines()[MAX_DIALOGS + 1],
        "(+5 more, with a beforeunload that was dismissed, so the page stayed open)"
    );
}

#[test]
fn only_an_open_dialog_is_named_when_time_runs_out() {
    let timeout = Duration::from_secs(3);
    let (mut browser, _other) = connection(timeout);
    browser.deadline = Instant::now();
    let plain = timed_out(timeout, "waiting for the browser").message;
    assert_eq!(browser.receive().unwrap_err().message, plain);
    for kind in ["alert", "beforeunload"] {
        browser.keep(opening(kind));
        let error = browser.receive().unwrap_err();
        assert_eq!(
            error.message,
            format!("timed out after 3s while waiting for the browser: a dialog ({kind}) blocks the page")
        );
        let reason = crate::stats::reason("page", &error.message);
        assert_eq!((error.code, reason), (1, Some("timeout")));
        browser.keep(closed(false));
        assert_eq!(browser.receive().unwrap_err().message, plain);
    }
}

#[test]
fn a_page_that_never_stops_opening_dialogs_is_reported() {
    // A busy machine can be slow, so one try with several dialogs is enough.
    let reported = (0..5).any(|_| {
        let timeout = Duration::from_secs(20);
        let (mut tab, calls) = fake_tab(timeout, OnDialog::Dismiss, |call| {
            if call["method"] == "Page.handleJavaScriptDialog" {
                vec![closed(false), opening("alert")]
            } else {
                vec![opening("alert"), result(call, json!({}))]
            }
        });
        tab.browser.way_out = Some("--close-tab a ends the tab".into());
        let started = Instant::now();
        let lines = tab.finish_dialogs();
        assert!(started.elapsed() < Duration::from_secs(15));
        let last = lines.last().unwrap().clone();
        drop(tab);
        calls.join().unwrap();
        last.starts_with("the page keeps opening dialogs, ")
            && last.ends_with("; --close-tab a ends the tab")
    });
    assert!(reported);
}

#[test]
fn a_dialog_that_stays_open_is_reported() {
    let timeout = Duration::from_secs(20);
    let (mut tab, calls) = fake_tab(timeout, OnDialog::Dismiss, |call| {
        if call["method"] == "Page.handleJavaScriptDialog" {
            return vec![json!({"id": call["id"], "error": {"message": "no"}})];
        }
        vec![opening("alert"), result(call, json!({}))]
    });
    assert_eq!(
        tab.finish_dialogs()[2..],
        ["the last dialog (alert) is still open and blocks the page"]
    );
    drop(tab);
    calls.join().unwrap();
}

#[test]
fn an_older_tab_that_never_answers_may_have_an_open_dialog() {
    for answers in [false, true] {
        let mut evaluated = false;
        let (mut tab, calls) = fake_tab(Duration::from_secs(3), OnDialog::Dismiss, move |call| {
            if call["method"] == "Runtime.evaluate" {
                if evaluated || !answers {
                    return Vec::new();
                }
                evaluated = true;
            }
            vec![result(call, json!({}))]
        });
        tab.browser.unanswered = true;
        tab.browser.way_out = Some("--close ends the session".into());
        if answers {
            tab.eval("1".into()).unwrap();
        }
        let error = tab.eval("1".into()).unwrap_err();
        let error = tab.finish_failed(error);
        let mut lines = error.message.lines();
        let first = lines.next().unwrap();
        assert!(first.starts_with("timed out after 3s"), "{first}");
        let more = lines.next();
        if answers {
            assert_eq!(more, None);
        } else {
            let line = "the page did not answer: the cause can be a dialog from before this \
                        call, which bykit cannot see or close; --close ends the session";
            assert_eq!(more, Some(line));
        }
        assert_eq!(lines.next(), None);
        drop(tab);
        calls.join().unwrap();
    }
}

/// The buffers of a socket take some messages, even if the browser never reads.
#[test]
fn sending_is_limited_and_breaks_the_connection() {
    let (done, results) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let (mut browser, _other) = connection(Duration::from_secs(1));
        let text = "x".repeat(8 << 20);
        let error = (0..16).find_map(|_| {
            let params = json!({ "text": text });
            browser.send(None, "Test.large", params).err()
        });
        let again = browser.clean_up(Duration::from_secs(5), "Test.last", json!({}));
        let read = browser.read();
        let messages = [error, again.err(), read.err()].map(|e| e.map(|e| e.message));
        let _ = done.send((messages, browser.sent));
    });
    let (messages, sent) = results.recv_timeout(Duration::from_secs(90)).unwrap();
    let lost = "browser connection lost: an earlier message was not sent completely";
    assert_eq!(
        messages.each_ref().map(Option::as_deref),
        [
            Some("timed out after 1s while sending to the browser (raise --timeout)"),
            Some(lost),
            Some(lost),
        ]
    );
    assert!(!sent);
}

/// The message is more than the 16 MiB that a websocket frame may hold by default.
#[test]
fn a_very_long_console_message_keeps_the_connection() {
    let timeout = Duration::from_secs(90);
    let (mut tab, calls) = fake_tab(timeout, OnDialog::Leave, |call| {
        let mut messages = Vec::new();
        if call["method"] == "Runtime.enable" {
            let args = json!([{"type": "string", "value": "x".repeat(17 << 20)}]);
            let params = json!({"type": "log", "args": args});
            messages.push(json!({"method": "Runtime.consoleAPICalled", "params": params}));
        }
        messages.push(result(call, json!({})));
        messages
    });
    let console = page::Console::new(None, false);
    tab.watch_console(console).unwrap();
    let lines = tab.console().unwrap().lines();
    assert_eq!(lines[0], "--- console: 1 ---");
    let line = &lines[1];
    assert!(line.starts_with("log: xxx") && line.ends_with("x…"));
    let calls = all_calls(tab, calls);
    assert_eq!(methods(&calls), ["Runtime.enable", "Log.enable"]);
}

#[test]
fn very_long_times_do_not_overflow() {
    let now = Instant::now();
    assert!(from_now(Duration::MAX) > now + Duration::from_secs(1 << 20));
    assert!(from_now(Duration::ZERO) < now + Duration::from_secs(1 << 20));
    let (mut tab, calls) = fake_tab(Duration::MAX, OnDialog::Leave, |call| {
        vec![result(call, json!({}))]
    });
    tab.with_grace(Duration::MAX, |tab| tab.call("Test.call", json!({})))
        .unwrap();
    let wait = Duration::from_millis(100);
    assert!(tab.take_event("Test.event", wait).unwrap().is_none());
    // Both end at the deadline.
    tab.deadline = Instant::now();
    assert!(tab
        .take_event("Test.event", Duration::MAX)
        .unwrap()
        .is_none());
    tab.pause(u64::MAX).unwrap();
    assert_eq!(methods(&all_calls(tab, calls)), ["Test.call"]);
}

#[test]
fn only_needed_events_are_kept() {
    let (mut browser, _other) = connection(Duration::from_secs(20));
    let event = |method: &str| json!({"method": method, "params": {"large": "x"}});
    let navigated = |loader: usize| {
        let frame = json!({"id": "F", "loaderId": loader, "url": "http://h/"});
        json!({"method": "Page.frameNavigated", "params": {"frame": frame}})
    };
    let console = json!({"method": "Runtime.consoleAPICalled", "params": {"type": "log",
        "args": [{"type": "string", "value": "hi"}]}});
    let unneeded = [
        console.clone(),
        event("Page.frameStartedLoading"),
        event("Runtime.executionContextCreated"),
        event("Network.requestWillBeSent"),
        event("Other.event"),
    ];
    for event in unneeded.clone().into_iter().chain([
        // Only for `load`.
        event("Page.loadEventFired"),
        navigated(1),
    ]) {
        browser.keep(event);
    }
    assert!(browser.events.is_empty());

    browser.loading = true;
    browser.console = Some(page::Console::new(None, false));
    let mut iframe = navigated(1);
    iframe["params"]["frame"]["parentId"] = json!("F");
    let load = || json!({"method": "Page.loadEventFired"});
    let small = |loader: usize| {
        let params = json!({"frame": {"loaderId": loader}});
        json!({"method": "Page.frameNavigated", "params": params})
    };
    for event in unneeded.into_iter().chain([
        event("Page.loadEventFired"),
        event("Page.loadEventFired"),
        navigated(1),
        iframe,
        event("Page.loadEventFired"),
        event("Input.dragIntercepted"),
    ]) {
        browser.keep(event);
    }
    let drag = event("Input.dragIntercepted");
    assert_eq!(browser.events, [load(), small(1), load(), drag.clone()]);
    let lines = browser.console.as_ref().unwrap().lines();
    assert_eq!(lines, ["--- console: 1 ---", "log: hi"]);

    // Only old navigations are dropped.
    for loader in 2..MAX_NAVIGATIONS + 3 {
        browser.keep(navigated(loader));
    }
    assert_eq!(browser.events.len(), MAX_NAVIGATIONS + 3);
    assert_eq!(browser.events[..3], [load(), load(), drag]);
    assert_eq!(browser.events[3], small(3));
    assert_eq!(browser.events.last(), Some(&small(MAX_NAVIGATIONS + 2)));

    // A crash is always noticed, and so is the end of its recovery.
    browser.loading = false;
    browser.keep(event("Inspector.targetCrashed"));
    assert!(browser.crashed);
    let reloaded = "Inspector.targetReloadedAfterCrash";
    browser.keep(event(reloaded));
    assert!(!browser.crashed);
    assert_eq!(browser.events.last().unwrap()["method"], reloaded);
}

#[test]
fn waiting_for_an_element_names_it_when_time_runs_out() {
    let found = |call: &Value, found: bool| {
        let found = json!({"type": "boolean", "value": found});
        result(call, json!({ "result": found }))
    };
    for (answer, message) in [
        ("missing", " (raise --timeout)"),
        ("missing, then nothing", " (raise --timeout)"),
        ("nothing", ": the page did not answer (raise --timeout)"),
        ("dialog", ": a dialog (alert) blocks the page"),
    ] {
        let mut first = true;
        let (mut tab, calls) = fake_tab(Duration::from_secs(1), OnDialog::Leave, move |call| {
            let first = std::mem::take(&mut first);
            match answer {
                "missing" => vec![found(call, false)],
                "missing, then nothing" if first => vec![found(call, false)],
                "dialog" if first => vec![opening("alert")],
                _ => Vec::new(),
            }
        });
        // A selector can hold any word that the statistics look for.
        let error = tab.wait_for("#refused", "--wait-for").unwrap_err();
        assert_eq!(
            error.message,
            format!("timed out after 1s while waiting for #refused{message}")
        );
        assert_eq!((error.code, error.reason), (1, Some("timeout")));
        drop(tab);
        calls.join().unwrap();
    }
}

#[test]
fn a_screenshot_reports_dialogs_after_its_files() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("a.png");
    // Only the size in the header is read.
    let mut png = vec![0u8; 24];
    (png[18], png[19], png[23]) = (1, 2, 3);
    let data = data_encoding::BASE64.encode(&png);
    for fails in [false, true] {
        let data = data.clone();
        let timeout = Duration::from_secs(20);
        let (mut tab, calls) = fake_tab(timeout, OnDialog::Dismiss, move |call| {
            match call["method"].as_str().unwrap() {
                "Page.captureScreenshot" if fails => {
                    vec![json!({"id": call["id"], "error": {"message": "no"}})]
                }
                "Page.captureScreenshot" => vec![result(call, json!({ "data": data }))],
                "Page.handleJavaScriptDialog" => vec![closed(false)],
                "Emulation.setEmulatedMedia" => {
                    vec![opening("confirm"), result(call, json!({}))]
                }
                _ => vec![result(call, json!({}))],
            }
        });
        let options = Options {
            url: None,
            out: &out,
            sizes: vec![(800, 600)],
            themes: Vec::new(),
            selector: None,
            wait_ms: 0,
            wait_for: None,
            full_page: false,
            reduced_motion: false,
            timeout,
        };
        let dialogs = "--- dialogs: 1 ---\nconfirm: dismissed";
        let (text, first) = match capture(&mut tab, &options, false) {
            Ok(text) => (text, format!("{}: 258×3 px", files::display(&out))),
            Err(e) => (e.message, "Page.captureScreenshot: no".into()),
        };
        assert_eq!(text, format!("{first}\n{dialogs}"));
        assert_eq!(first.ends_with(": no"), fails);
        drop(tab);
        calls.join().unwrap();
    }
}

#[test]
fn a_capture_that_is_too_large_is_refused_first() {
    let (mut tab, calls) = fake_tab(Duration::from_secs(20), OnDialog::Leave, |_| Vec::new());
    let error = screenshot(&mut tab, Some([0.0, 0.0, 1280.0, 300_000.5])).unwrap_err();
    assert_eq!(
        error.message,
        "a capture of 1280×300001 px is too large (at most 268435456 pixels): \
         capture a smaller part with --selector"
    );
    assert_eq!((error.code, error.reason), (1, Some("refused")));
    drop(tab);
    assert!(calls.join().unwrap().is_empty());
}

#[test]
fn rounding_cannot_make_a_capture_too_large() {
    let refused = |error: Error| {
        assert_eq!(
            error.message,
            "a capture of 16385×16384 px is too large (at most 268435456 pixels): \
             capture a smaller part with --selector"
        );
        assert_eq!((error.code, error.reason), (1, Some("refused")));
    };
    let timeout = Duration::from_secs(20);
    // The size itself is just below the limit.
    let (mut tab, calls) = fake_tab(timeout, OnDialog::Leave, |_| Vec::new());
    refused(screenshot(&mut tab, Some([0.0, 0.0, 16384.001, 16383.999])).unwrap_err());
    drop(tab);
    assert!(calls.join().unwrap().is_empty());
    // A browser that returns a larger image. Only the size in the header is read.
    let mut png = vec![0u8; 24];
    (png[18], png[19], png[22]) = (0x40, 1, 0x40);
    let data = data_encoding::BASE64.encode(&png);
    let (mut tab, calls) = fake_tab(timeout, OnDialog::Leave, move |call| {
        vec![result(call, json!({ "data": data }))]
    });
    refused(screenshot(&mut tab, Some([0.0, 0.0, 10.0, 10.0])).unwrap_err());
    drop(tab);
    assert_eq!(calls.join().unwrap().len(), 1);
}

#[test]
fn leftovers_keep_the_error_and_add_a_line() {
    let error = || Error {
        reason: Some("timeout"),
        ..input("bad")
    };
    for (stopped, message) in [
        (true, "bad"),
        (
            false,
            "bad\nwarning: browser processes may still be running",
        ),
    ] {
        let error = report_leftovers::<()>(Err(error()), stopped).unwrap_err();
        assert_eq!(error.message, message);
        assert_eq!((error.code, error.reason), (2, Some("timeout")));
    }
}

#[test]
fn pieces_cover_a_length_without_gaps() {
    assert_eq!(pieces(3.5, 8192.0), [(3.5, 8192.0)]);
    assert_eq!(pieces(0.0, 0.4), [(0.0, 0.4)]);
    assert_eq!(pieces(0.5, 8192.5), [(0.5, 4097.0), (4097.5, 4095.5)]);
    for length in [8193.0, 16384.0, 16384.5, 25000.0, 100_000.25] {
        let all = pieces(10.25, length);
        let mut at = 10.25;
        for &(start, length) in &all {
            assert_eq!(start, at);
            assert!((4000.0..=MAX_PIECE).contains(&length), "{all:?}");
            at += length;
        }
        assert_eq!(at, 10.25 + length);
    }
}

#[test]
fn urls_are_recognised_by_scheme() {
    assert!(is_url("http://127.0.0.1:1/a"));
    assert!(is_url("HTTPS://example.com"));
    assert!(is_url("file:///tmp/a.html"));
    assert!(!is_url("shot.png"));
    assert!(!is_url("http://"));
}

#[test]
fn sizes_parse_and_validate() {
    assert_eq!(
        parse_sizes("1280x900, 800").unwrap(),
        vec![(1280, 900), (800, 900)]
    );
    assert_eq!(parse_sizes("800x600,800x600").unwrap(), vec![(800, 600)]);
    for bad in ["", "axb", "0x10", "1280x", "99999x10", "1x2x3"] {
        assert!(parse_sizes(bad).is_err(), "{bad}");
    }
}

#[test]
fn themes_parse_and_validate() {
    assert_eq!(
        parse_themes("Light,dark,light").unwrap(),
        vec![Theme::Light, Theme::Dark]
    );
    assert!(parse_themes("sepia").unwrap_err().message.contains("sepia"));
    assert!(parse_themes("").is_err());
}

#[test]
fn output_names_follow_theme_then_size() {
    let out = Path::new("shots/a.png");
    let one = output_names(out, &[(1280, 900)], &[]);
    assert_eq!(one[0].0, Path::new("shots/a.png"));
    let many = output_names(
        out,
        &[(1280, 900), (800, 900)],
        &[Theme::Light, Theme::Dark],
    );
    let names: Vec<_> = many
        .iter()
        .map(|n| n.0.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        [
            "a-light-1280.png",
            "a-light-800.png",
            "a-dark-1280.png",
            "a-dark-800.png"
        ]
    );
    let themes_only = output_names(out, &[(1280, 900)], &[Theme::Dark, Theme::Light]);
    assert_eq!(themes_only[0].0, Path::new("shots/a-dark.png"));
    let same_width = output_names(out, &[(800, 600), (800, 900)], &[Theme::Dark]);
    assert_eq!(same_width[1].0, Path::new("shots/a-800x900.png"));
    assert_eq!(same_width[0].0, Path::new("shots/a-800x600.png"));
}

#[test]
fn discovery_prefers_listed_paths_and_reports_none() {
    let path_var = std::env::join_paths(["/nowhere/bin"]).ok();
    let env = |_: &str| None;
    assert_eq!(discover(&path_var, &env, |_| false), None);
    let found = discover(&path_var, &env, |p| {
        p.file_name().is_some_and(|n| {
            n.to_string_lossy().starts_with("chrom") || n.to_string_lossy() == "chrome.exe"
        })
    });
    assert!(found.is_some());
}
