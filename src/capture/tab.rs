use super::*;

/// One page of a connected browser.
pub struct Tab {
    pub(super) browser: Browser,
    pub(super) session: String,
    pub deadline: Instant,
    pub timeout: Duration,
}

impl Tab {
    /// Open a new page.
    pub(super) fn open(mut browser: Browser, timeout: Duration) -> Result<Self> {
        let target = browser.call(None, "Target.createTarget", json!({"url": "about:blank"}))?;
        let target_id = target["targetId"].as_str().unwrap_or_default().to_owned();
        Self::attach(browser, &target_id, timeout, false)
    }

    /// Attach to the page target `target_id` of a connected browser and enable page events.
    /// A crashed page is an error, or with `recover` replaced by `about:blank`.
    pub(crate) fn attach(
        mut browser: Browser,
        target_id: &str,
        timeout: Duration,
        recover: bool,
    ) -> Result<Self> {
        let attached = browser.call(
            None,
            "Target.attachToTarget",
            json!({"targetId": target_id, "flatten": true}),
        )?;
        let session = attached["sessionId"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        browser.dialogs.session.clone_from(&session);
        // The browser process answers this, and reports a crash first. On a crashed page
        // `Page.enable` is never answered, but `Page.navigate` starts a new process.
        let enabled = browser.call(Some(&session), "Inspector.enable", json!({}));
        if browser.crashed {
            if !recover {
                return Err(page::because(
                    "browser",
                    failed("the page crashed: give a URL to load it again"),
                ));
            }
            browser.crashed = false;
            let blank = json!({"url": "about:blank"});
            browser.call(Some(&session), "Page.navigate", blank)?;
            let reloaded = "Inspector.targetReloadedAfterCrash";
            if browser.wait_event(reloaded, browser.deadline)?.is_none() {
                return Err(
                    timed_out(timeout, "recovering the crashed page").in_phase("tab_recovery")
                );
            }
        } else {
            enabled?;
        }
        let mut tab = Self {
            deadline: browser.deadline,
            browser,
            session,
            timeout,
        };
        // From here on, the browser reports dialogs.
        match tab.call("Page.enable", json!({})) {
            Ok(_) => Ok(tab),
            Err(e) => Err(tab.finish_failed(e)),
        }
    }

    pub fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.browser.call(Some(&self.session), method, params)
    }

    /// Whether the last call was sent, at least in part, even if its reply never came.
    pub(crate) fn call_sent(&self) -> bool {
        self.browser.sent
    }

    /// See `Browser::call_as`.
    pub(crate) fn call_as<T: DeserializeOwned + Default>(
        &mut self,
        method: &str,
        params: Value,
    ) -> Result<T> {
        self.browser.call_as(Some(&self.session), method, params)
    }

    /// The `Runtime.evaluate` result object (`type`, `value`, `description`); promises are awaited.
    pub fn eval_raw(&mut self, expression: String) -> Result<Value> {
        self.evaluate(
            json!({"expression": expression, "returnByValue": true, "awaitPromise": true}),
        )
    }

    /// The result object of `Runtime.evaluate`, or the error that the script threw.
    fn evaluate(&mut self, params: Value) -> Result<Value> {
        let result = self.call("Runtime.evaluate", params)?;
        if let Some(exception) = result.get("exceptionDetails") {
            return Err(failed(format!(
                "page script failed: {}",
                exception["exception"]["description"]
                    .as_str()
                    .or(exception["text"].as_str())
                    .unwrap_or("exception")
            )));
        }
        Ok(result["result"].clone())
    }

    pub fn eval(&mut self, expression: String) -> Result<Value> {
        Ok(self.eval_raw(expression)?["value"].clone())
    }

    /// The value of a script, which is not awaited, in the execution context `context`.
    pub(crate) fn eval_in(&mut self, context: &Value, expression: String) -> Result<Value> {
        let params = json!({"expression": expression, "contextId": context, "returnByValue": true});
        Ok(self.evaluate(params)?["value"].clone())
    }

    pub fn emulate(
        &mut self,
        (width, height): (u32, u32),
        theme: Option<Theme>,
        reduced_motion: bool,
    ) -> Result<()> {
        self.call(
            "Emulation.setDeviceMetricsOverride",
            json!({"width": width, "height": height, "deviceScaleFactor": 1, "mobile": false}),
        )?;
        let mut features = Vec::new();
        if let Some(theme) = theme {
            features.push(json!({"name": "prefers-color-scheme", "value": theme.name()}));
        }
        if reduced_motion {
            features.push(json!({"name": "prefers-reduced-motion", "value": "reduce"}));
        }
        self.call("Emulation.setEmulatedMedia", json!({"features": features}))?;
        Ok(())
    }

    /// Navigate and wait for `load`. Events from before the navigation are dropped.
    pub fn load(&mut self, url: &str) -> Result<()> {
        self.load_until(url, false)
    }

    /// Navigate through DOM readiness so an explicit selector can set the remaining wait.
    pub(crate) fn load_dom(&mut self, url: &str) -> Result<()> {
        self.load_until(url, true)
    }

    fn load_until(&mut self, url: &str, dom: bool) -> Result<()> {
        self.browser.loading = true;
        let loaded = self.load_page(url, dom);
        self.browser.loading = false;
        loaded.map_err(|e| e.in_phase("load"))
    }

    fn load_page(&mut self, url: &str, dom: bool) -> Result<()> {
        // With network output on, no error may bring the raw URL back.
        let shown = match &self.browser.network {
            Some(_) => network::redact_url(url),
            None => url.to_owned(),
        };
        let mut navigated = self.navigate(url, &shown)?;
        if navigated.get("loaderId").is_none() && navigated["isDownload"] != true {
            // The current URL with a fragment only scrolls the old page and never fires
            // `load`. Reloading could send a form again, so leave the page and come back.
            let left = self.navigate("about:blank", &shown)?;
            let blank = self.browser.wait_position(self.deadline, |event| {
                event["method"] == "Page.frameNavigated"
                    && event["params"]["frame"]["loaderId"] == left["loaderId"]
            })?;
            let timeout = || timed_out(self.timeout, &format!("loading {shown}"));
            // A `load` from before this event is the old page's.
            let blank = blank.ok_or_else(timeout)?;
            self.browser.events.drain(..=blank);
            self.browser
                .wait_event("Page.loadEventFired", self.deadline)?
                .ok_or_else(timeout)?;
            navigated = self.navigate(url, &shown)?;
            if navigated.get("loaderId").is_none() {
                return Err(failed(format!("cannot load {shown}")));
            }
        }
        let event = if dom {
            let Some(loader) = navigated["loaderId"].as_str() else {
                return Err(failed(format!(
                    "cannot load {shown}: the navigation started a download"
                )));
            };
            // A queued DOM-ready event from the previous document cannot satisfy this wait.
            let committed = self.browser.wait_position(self.deadline, |event| {
                event["method"] == "Page.frameNavigated"
                    && event["params"]["frame"]["loaderId"] == loader
            })?;
            let Some(committed) = committed else {
                return Err(self.browser.out_of_time(&format!("loading {shown}")));
            };
            self.browser.events.drain(..=committed);
            "Page.domContentEventFired"
        } else {
            "Page.loadEventFired"
        };
        if self.browser.wait_event(event, self.deadline)?.is_none() {
            return Err(self.browser.out_of_time(&format!("loading {shown}")));
        }
        Ok(())
    }

    /// Drop earlier events, messages and requests, then start loading `url` (`shown` in
    /// errors).
    fn navigate(&mut self, url: &str, shown: &str) -> Result<Value> {
        self.navigate_page(url, shown)
            .map_err(|e| e.in_phase("navigation"))
    }

    fn navigate_page(&mut self, url: &str, shown: &str) -> Result<Value> {
        self.browser.events.clear();
        if let Some(console) = &mut self.browser.console {
            console.clear();
        }
        if let Some(log) = &mut self.browser.network {
            *log = network::Log::default();
        }
        self.browser.dialogs.stayed = false;
        let navigated = self.call("Page.navigate", json!({"url": url}))?;
        let error = navigated["errorText"].as_str();
        if error.is_some() || navigated.get("loaderId").is_none() {
            // The reply can come before the event that tells how the dialog was answered.
            self.settle_dialogs()?;
            if self.browser.dialogs.stayed {
                return Err(page::because(
                    "refused",
                    failed(format!(
                        "cannot load {shown}: the open page asked to stay (beforeunload) and \
                         its dialog was dismissed, so it is still open (page --dialog accept leaves it)"
                    )),
                ));
            }
        }
        match error {
            Some(error) => Err(failed(format!("cannot load {shown}: {error}"))),
            None => Ok(navigated),
        }
    }

    pub(crate) fn history_entry(&mut self, direction: &page::History) -> Result<i64> {
        let history = self.call("Page.getNavigationHistory", json!({}))?;
        let index = history["currentIndex"]
            .as_i64()
            .filter(|index| *index >= 0)
            .ok_or_else(|| failed("the browser did not report the current history entry"))?;
        let next = match direction {
            page::History::Back => index.checked_sub(1),
            page::History::Forward => index.checked_add(1),
        };
        next.and_then(|index| usize::try_from(index).ok())
            .and_then(|index| history["entries"].get(index))
            .and_then(|entry| entry["id"].as_i64())
            .ok_or_else(|| {
                page::because(
                    "not_found",
                    failed(format!(
                        "{}: no history entry in that direction",
                        direction.flag()
                    )),
                )
            })
    }

    pub(crate) fn navigate_history(&mut self, direction: &page::History, entry: i64) -> Result<()> {
        let tree = self.call("Page.getFrameTree", json!({}))?;
        let id = tree["frameTree"]["frame"]["id"]
            .as_str()
            .ok_or_else(|| failed("the browser did not identify the main frame"))?;
        self.watch_navigation(page::settle::Navigation::new(id));
        self.browser.dialogs.stayed = false;
        let result = self.traverse_history(direction.flag(), entry);
        self.browser.navigation = None;
        result.map_err(|error| error.in_phase("navigation"))
    }

    fn traverse_history(&mut self, flag: &str, entry: i64) -> Result<()> {
        self.call("Page.navigateToHistoryEntry", json!({"entryId": entry}))?;
        loop {
            if self.browser.dialogs.stayed {
                return Err(page::because(
                    "refused",
                    failed(format!(
                        "{flag}: the open page asked to stay (beforeunload) and its dialog was dismissed"
                    )),
                ));
            }
            if self
                .browser
                .navigation
                .as_ref()
                .is_some_and(page::settle::Navigation::history_ready)
            {
                let history = self.call("Page.getNavigationHistory", json!({}))?;
                let current = history["currentIndex"]
                    .as_u64()
                    .and_then(|index| usize::try_from(index).ok())
                    .and_then(|index| history["entries"].get(index))
                    .and_then(|current| current["id"].as_i64());
                return if current == Some(entry) {
                    Ok(())
                } else {
                    Err(failed(format!(
                        "{flag}: the tab navigated to a different history entry"
                    )))
                };
            }
            self.browser.check_crashed()?;
            if Instant::now() >= self.deadline {
                return Err(self
                    .browser
                    .out_of_time(&format!("{flag} waiting for the history entry")));
            }
            self.browser.pump()?;
        }
    }

    /// Record console output from now on. A tab that was already open first repeats its
    /// older messages. A page can log very long text, and a message above the limit ends
    /// the connection.
    pub(crate) fn watch_console(&mut self, console: page::Console) -> Result<()> {
        self.allow_large_messages();
        self.browser.console = Some(console);
        self.call("Runtime.enable", json!({}))?;
        self.call("Log.enable", json!({}))?;
        Ok(())
    }

    pub(crate) fn console(&self) -> Option<&page::Console> {
        self.browser.console.as_ref()
    }

    /// Record requests from now on; the browser keeps no response bodies for it.
    pub(crate) fn watch_network(&mut self) -> Result<()> {
        self.browser.network = Some(network::Log::default());
        self.call(
            "Network.enable",
            json!({"maxTotalBufferSize": 0, "maxResourceBufferSize": 0}),
        )?;
        Ok(())
    }

    pub(crate) fn network(&self) -> Option<&network::Log> {
        self.browser.network.as_ref()
    }

    /// Accept messages of up to 128 MiB: the accessibility tree of a large page is more
    /// than the default 16 MiB frame. This much is a tree of about 100,000 printed nodes,
    /// and reading it takes about 300 MiB of memory.
    pub(crate) fn allow_large_messages(&mut self) {
        self.browser.socket.set_config(|config| {
            config.max_message_size = Some(128 << 20);
            config.max_frame_size = Some(128 << 20);
        });
    }

    /// Take the first event named `method`, waiting for it for at most `wait`.
    pub(crate) fn take_event(&mut self, method: &str, wait: Duration) -> Result<Option<Value>> {
        let limit = from_now(wait).min(self.deadline);
        self.browser.wait_event(method, limit)
    }

    /// Drop the events named `method` that were read so far.
    pub(crate) fn drop_events(&mut self, method: &str) {
        self.browser
            .events
            .retain(|event| event["method"] != method);
    }

    /// Send the release of a button or key. While a dialog is open, the page would ignore
    /// it. Then this is an error, and `send_held` sends it later, at the latest as a part of
    /// `finish_dialogs`. It is sent once in any case.
    pub(crate) fn release(&mut self, method: &'static str, params: Value) -> Result<Value> {
        // A dialog that gets no answer stays open, so waiting would not help.
        if self.dialog().is_some() && self.browser.on_dialog != OnDialog::Leave {
            self.browser.held = Some((method, params));
            return Err(self.browser.out_of_time("closing a dialog"));
        }
        self.call(method, params)
    }

    /// Send the release that still waits, if there is one.
    pub(crate) fn send_held(&mut self) -> Result<()> {
        if let Some((method, params)) = self.browser.held.take() {
            self.call(method, params)?;
        }
        Ok(())
    }

    /// The kind of dialog that is open on the page, if any.
    pub(crate) fn dialog(&self) -> Option<&'static str> {
        self.browser.dialogs.open
    }

    /// Whether the last call got no reply and a dialog opened while it waited.
    pub(crate) fn dialog_during_call(&self) -> bool {
        self.browser.dialogs.during_call
    }

    pub(crate) fn accepts_dialogs(&self) -> bool {
        self.browser.on_dialog == OnDialog::Accept
    }

    /// If dialogs are answered, wait for a short time until the open one is closed.
    pub(crate) fn settle_dialogs(&mut self) -> Result<()> {
        let limit = Instant::now() + DIALOG_GRACE;
        while self.browser.on_dialog != OnDialog::Leave
            && self.browser.dialogs.open.is_some()
            && Instant::now() < limit
        {
            self.browser.check_crashed()?;
            self.browser.check_time()?;
            self.browser.pump()?;
        }
        Ok(())
    }

    /// Read every event that the browser has sent. If dialogs are answered, also wait until
    /// none is open. Closing one can let a script open the next, so this looks again.
    pub(crate) fn catch_up(&mut self) -> Result<()> {
        loop {
            // Events that were sent before its reply are read first. The browser process
            // answers it, even while a dialog blocks the page.
            let read = self.call("Page.getNavigationHistory", json!({}));
            if self.browser.on_dialog == OnDialog::Leave || self.browser.dialogs.open.is_none() {
                return read.map(|_| ());
            }
            // After an error, the dialog can still close. The first error is the one to report.
            let settled = self.settle_dialogs();
            read?;
            settled?;
        }
    }

    /// The last step of a call that answers dialogs, also of a failed one: answer a dialog
    /// that is still open, which would block a session's tab, and return the output section
    /// about dialogs. It has its own time limit, also when the deadline has passed.
    pub(crate) fn finish_dialogs(&mut self) -> Vec<String> {
        if self.browser.on_dialog == OnDialog::Leave {
            return Vec::new();
        }
        let before = self.browser.dialogs.total;
        // Not the rest of the timeout: the browser may have stopped answering.
        let limit = Instant::now() + DIALOG_GRACE;
        let deadline = std::mem::replace(&mut self.browser.deadline, limit);
        let mut finished = self.catch_up();
        if self.browser.held.is_some() {
            // Also if the time is up: nothing that comes later could send it.
            let released = self.with_grace(Duration::ZERO, Tab::send_held);
            // It can be a click that opens another dialog.
            finished = finished.and(released).and_then(|()| self.catch_up());
        }
        self.browser.deadline = deadline;
        let mut lines = self.browser.dialogs.lines();
        let in_time = finished.is_ok() || Instant::now() < limit;
        if !in_time && !self.browser.crashed && !self.browser.broken() {
            let several = self.browser.dialogs.total > before + 1;
            let problem = match (self.browser.dialogs.open, several) {
                (Some(kind), true) => {
                    format!("the page keeps opening dialogs, and the last one ({kind}) blocks it")
                }
                (Some(kind), false) => {
                    format!("the last dialog ({kind}) is still open and blocks the page")
                }
                (None, true) => {
                    "the page keeps opening dialogs, so another one can block it".into()
                }
                (None, false) => return lines,
            };
            lines.push(problem + &self.way_out());
        }
        lines
    }

    /// `; --close-tab NAME ends the tab` or similar, or nothing without a session.
    fn way_out(&self) -> String {
        match &self.browser.way_out {
            Some(way_out) => format!("; {way_out}"),
            None => String::new(),
        }
    }

    /// `finish_dialogs` after a failure. The error gets the section, as an accepted dialog
    /// can have changed something.
    pub(crate) fn finish_failed(&mut self, error: Error) -> Error {
        // Checked first: the browser process answers the call of the last step.
        let silent = self.browser.unanswered
            && self.browser.sent
            && !self.browser.crashed
            && !self.browser.broken()
            && Instant::now() >= self.browser.deadline;
        let mut lines = vec![error.message];
        lines.extend(self.finish_dialogs());
        if silent && lines.len() == 1 {
            lines.push(format!(
                "the page did not answer: the cause can be a dialog from before this call, \
                 which bykit cannot see or close{}",
                self.way_out()
            ));
        }
        Error {
            message: lines.join("\n"),
            ..error
        }
    }

    /// Run `work`; its calls fail as soon as a dialog is open, which is not answered yet.
    pub(crate) fn stop_on_dialog<T>(&mut self, work: impl FnOnce(&mut Self) -> T) -> T {
        self.browser.stop_on_dialog = true;
        let result = work(self);
        self.browser.stop_on_dialog = false;
        result
    }

    /// Run cleanup calls; see `Browser::start_cleanup`.
    pub(crate) fn with_grace<T>(
        &mut self,
        grace: Duration,
        work: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let deadline = self.browser.start_cleanup(grace);
        let result = work(self);
        self.browser.end_cleanup(deadline);
        result
    }

    /// Poll until `selector` matches; `flag` names the option in error messages.
    pub fn wait_for(&mut self, selector: &str, flag: &str) -> Result<()> {
        self.wait_for_value(selector, flag, "true").map(drop)
    }

    /// Read a synchronous value in the document where the selector matched.
    pub(crate) fn wait_for_value(
        &mut self,
        selector: &str,
        flag: &str,
        value: &str,
    ) -> Result<Value> {
        let result = self.wait_for_value_inner(selector, flag, value);
        self.browser.navigation = None;
        result
    }

    fn wait_for_value_inner(&mut self, selector: &str, flag: &str, value: &str) -> Result<Value> {
        use page::settle::Navigation;
        let quoted = serde_json::to_string(selector)?;
        let script = format!("document.querySelector({quoted}) ? ({value}) : false");
        let mut answered = false;
        // Content rendered just after DOMContentLoaded often misses only the
        // first probe. Back off to the usual polling rate for slower pages.
        let mut delay = Duration::from_millis(2);
        loop {
            if self
                .browser
                .navigation
                .as_ref()
                .is_some_and(Navigation::waiting)
            {
                self.wait_for_render(None, true)?;
            }
            let revision = self.browser.navigation.as_ref().map(Navigation::revision);
            let reply = self.eval(script.clone());
            // Lifecycle events can precede the reply to an evaluation from
            // the old document. Let the navigation settle and probe again.
            if self.browser.navigation.as_ref().is_some_and(|navigation| {
                navigation.waiting() || Some(navigation.revision()) != revision
            }) {
                if Instant::now() >= self.deadline {
                    return Err(self.not_found_in_time(selector, false));
                }
                answered = false;
                continue;
            }
            match reply {
                Ok(value) if value == true || value.is_array() => return Ok(value),
                Ok(_) => answered = true,
                Err(e) if e.reason.is_some() => return Err(e),
                // The script ran, so this is an answer, also after the deadline.
                Err(e) if e.message.starts_with("page script failed: ") => {
                    return Err(invalid_selector(e, flag, &quoted));
                }
                // The deadline can pass inside the call; name the selector.
                Err(_) if Instant::now() >= self.deadline => {
                    let silent = !answered && self.browser.sent && self.dialog().is_none();
                    return Err(self.not_found_in_time(selector, silent));
                }
                Err(e) => return Err(invalid_selector(e, flag, &quoted)),
            }
            let remaining = self.deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(self.not_found_in_time(selector, false));
            }
            std::thread::sleep(delay.min(remaining));
            delay = (delay * 2).min(Duration::from_millis(50));
        }
    }

    /// The error of `wait_for` at the deadline. With `silent`, the page never answered.
    fn not_found_in_time(&self, selector: &str, silent: bool) -> Error {
        let doing = format!("waiting for {selector}");
        let error = if silent {
            failed(format!(
                "timed out after {}s while {doing}: the page did not answer (raise --timeout)",
                self.timeout.as_secs()
            ))
        } else {
            self.browser.out_of_time(&doing)
        };
        error.with_reason("timeout").in_phase("selector")
    }

    pub(crate) fn watch_navigation(&mut self, navigation: page::settle::Navigation) {
        self.browser.navigation = Some(navigation);
    }

    pub(crate) fn render_in_current_document(&self) -> bool {
        self.browser
            .navigation
            .as_ref()
            .is_some_and(|nav| !nav.waiting() && !nav.ready())
    }

    /// Wait for a best-effort render signal. A busy renderer or a background tab
    /// must not spend the next action's timeout. Only an actual navigation may
    /// extend the wait, and only until the new DOM is ready.
    pub(crate) fn wait_for_render(
        &mut self,
        signal: Option<(&'static str, Value)>,
        keep_navigation: bool,
    ) -> Result<()> {
        let limit = from_now(Duration::from_millis(50)).min(self.deadline);
        // The old world's context id can be reused in a new renderer.
        let same_document = self.render_in_current_document();
        let browser = &mut self.browser;
        let id = match signal {
            Some((method, params)) if same_document && Instant::now() < limit => {
                Some(browser.send(Some(&self.session), method, params)?)
            }
            _ => None,
        };
        let mut rendered = false;
        while let Some(nav) = &browser.navigation {
            browser.check_crashed()?;
            if nav.waiting() {
                if Instant::now() >= self.deadline {
                    return Err(browser.out_of_time("waiting for the new page"));
                }
            } else if nav.ready() || rendered || Instant::now() >= limit {
                break;
            }
            let reply = if nav.waiting() {
                browser.pump_reply()?
            } else {
                browser.pump_reply_until(limit)?
            };
            if let Some(reply) = reply {
                rendered |= Some(reply) == id;
            }
        }
        if !keep_navigation {
            browser.navigation = None;
        }
        Ok(())
    }

    /// Sleep `ms` (capped by the deadline) while draining events so the socket never backs up.
    pub fn pause(&mut self, ms: u64) -> Result<()> {
        if ms > 0 {
            let limit = from_now(Duration::from_millis(ms)).min(self.deadline);
            self.browser.wait_event("bykit.never", limit)?;
        }
        Ok(())
    }
}

pub fn invalid_selector(error: crate::Error, flag: &str, quoted: &str) -> crate::Error {
    if error.message.contains("not a valid selector") || error.message.contains("SyntaxError") {
        input(format!("invalid {flag} {quoted}"))
    } else {
        error
    }
}
