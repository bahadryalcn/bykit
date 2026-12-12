use super::*;

/// A message from the browser: the answer to a call (with `id`) or an event (with `method`).
#[derive(Deserialize)]
struct Incoming<T> {
    id: Option<u64>,
    #[serde(default)]
    result: T,
    error: Option<Value>,
    method: Option<String>,
    #[serde(default)]
    params: Value,
}

impl<T> Incoming<T> {
    /// `{"method": …, "params": …}` of an event.
    fn event(self) -> Option<Value> {
        let mut event = Map::new();
        event.insert("method".into(), self.method?.into());
        event.insert("params".into(), self.params);
        Some(event.into())
    }
}

/// The most time that one write may take. Some systems refuse very long limits.
const MAX_WRITE: Duration = Duration::from_secs(60 * 60);
/// The least time for sending one message, also after the deadline. It is enough when the
/// browser reads at all.
const MIN_SEND: Duration = Duration::from_millis(50);

/// The socket of a connection. Reads and writes fail once `limit` has passed, also when the
/// browser reads very slowly or sends a message in many small parts.
pub(super) struct Stream {
    tcp: TcpStream,
    limit: Instant,
    /// While the connection is being set up, one read can take until `limit`. Later, it
    /// has a short timeout of its own.
    connecting: bool,
    /// A write failed. The browser can have got a part of a message, and some systems do
    /// not say how much was sent, so nothing more can be sent on this connection.
    broken: bool,
}

impl Stream {
    pub(super) fn new(tcp: TcpStream, limit: Instant) -> Self {
        Self {
            tcp,
            limit,
            connecting: false,
            broken: false,
        }
    }

    /// The time until `limit`, or an error if there is none.
    fn left(&self) -> io::Result<Duration> {
        let left = self.limit.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(left)
    }

    fn write_some(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.broken {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        loop {
            let left = self.left()?;
            self.tcp.set_write_timeout(Some(left.min(MAX_WRITE)))?;
            match self.tcp.write(bytes) {
                // A signal came before anything was sent.
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                result => return result,
            }
        }
    }
}

impl io::Read for Stream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        loop {
            // On an error, what has arrived of a message stays in the buffer of tungstenite.
            let left = self.left()?;
            if self.connecting {
                self.tcp.set_read_timeout(Some(left))?;
            }
            match self.tcp.read(buffer) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                // A blocking handshake uses the remaining deadline as its socket timeout.
                Err(e) if self.connecting && e.kind() == io::ErrorKind::WouldBlock => {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                result => return result,
            }
        }
    }
}

impl io::Write for Stream {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.write_some(bytes);
        self.broken |= written.is_err();
        written.map_err(|e| match e.kind() {
            // The name for a timeout on Unix. tungstenite would try again later.
            io::ErrorKind::WouldBlock => io::ErrorKind::TimedOut.into(),
            _ => e,
        })
    }

    fn flush(&mut self) -> io::Result<()> {
        self.tcp.flush()
    }
}

/// Dialogs listed in the output; later ones are only counted.
pub(super) const MAX_DIALOGS: usize = 20;
/// How long an answered dialog may take to close, and the most that `finish_dialogs` adds.
pub(super) const DIALOG_GRACE: Duration = Duration::from_secs(1);

/// The dialogs that opened on the page during this call. Their text can hold secrets, so
/// only the kind (`alert`, `confirm`, …) is ever kept.
#[derive(Default)]
pub(super) struct Dialogs {
    /// The page's DevTools session. Only the one that reported a dialog can answer it.
    pub(super) session: String,
    /// The kind of the dialog that is open.
    pub(super) open: Option<&'static str>,
    /// The answer to the open dialog was sent.
    pub(super) answered: bool,
    /// One opened since the last call was sent, and that call has no reply yet.
    pub(super) during_call: bool,
    /// A `beforeunload` dialog was dismissed, which cancels the navigation.
    pub(super) stayed: bool,
    pub(super) total: usize,
    /// The first ones, and once they were closed, whether they were accepted.
    pub(super) first: Vec<(&'static str, Option<bool>)>,
    /// A `beforeunload` dialog that is not in `first` was dismissed.
    pub(super) stayed_unlisted: bool,
}

impl Dialogs {
    pub(super) fn opened(&mut self, kind: Option<&str>) {
        let kind = ["alert", "confirm", "prompt", "beforeunload"]
            .into_iter()
            .find(|known| Some(*known) == kind)
            .unwrap_or("unknown");
        self.open = Some(kind);
        self.answered = false;
        self.during_call = true;
        self.total += 1;
        if self.total <= MAX_DIALOGS {
            self.first.push((kind, None));
        }
    }

    pub(super) fn closed(&mut self, accepted: bool) {
        let Some(kind) = self.open.take() else {
            return;
        };
        let stayed = kind == "beforeunload" && !accepted;
        self.stayed |= stayed;
        if self.total > MAX_DIALOGS {
            self.stayed_unlisted |= stayed;
        } else if let Some(last) = self.first.last_mut() {
            last.1 = Some(accepted);
        }
    }

    /// The output section; empty without dialogs.
    pub(super) fn lines(&self) -> Vec<String> {
        if self.total == 0 {
            return Vec::new();
        }
        let mut lines = vec![format!("--- dialogs: {} ---", self.total)];
        lines.extend(self.first.iter().map(|(kind, accepted)| {
            let outcome = match accepted {
                Some(true) => "accepted",
                Some(false) if *kind == "beforeunload" => "dismissed, so the page stayed open",
                Some(false) => "dismissed",
                None => "not answered",
            };
            format!("{kind}: {outcome}")
        }));
        let more = self.total - self.first.len();
        if more > 0 {
            let stayed = if self.stayed_unlisted {
                ", with a beforeunload that was dismissed, so the page stayed open"
            } else {
                ""
            };
            lines.push(format!("(+{more} more{stayed})"));
        }
        lines
    }
}

/// The most `Page.frameNavigated` events kept while a page loads; older ones are dropped.
pub(super) const MAX_NAVIGATIONS: usize = 1000;

/// A connection to a browser; dropping it leaves the browser running.
pub(crate) struct Browser {
    pub(super) socket: WebSocket<Stream>,
    pub(super) next_id: u64,
    /// The events that something can wait for; see `keep`.
    pub(super) events: Vec<Value>,
    /// `Tab::load` is running.
    pub(super) loading: bool,
    /// Main-frame events can arrive before the input command returns.
    pub(super) navigation: Option<page::settle::Navigation>,
    /// Set by `Tab::watch_console`. Console events are reduced to lines when they arrive.
    pub(super) console: Option<page::Console>,
    /// Set by `Tab::watch_network`. Network events carry headers and post data, so each is
    /// reduced to a redacted row when it arrives and never kept.
    pub(super) network: Option<network::Log>,
    /// Set before a page is attached, so that every dialog gets this answer.
    pub(crate) on_dialog: OnDialog,
    pub(super) dialogs: Dialogs,
    /// Fail calls while a dialog is open, and do not answer it yet: until it is closed the
    /// page ignores input.
    pub(super) stop_on_dialog: bool,
    /// The page's process is gone: most calls would never be answered.
    pub(super) crashed: bool,
    /// The last call was sent, at least in part. After the deadline, calls are not sent.
    pub(super) sent: bool,
    /// Cleanup is running. Its calls are sent even after the deadline.
    pub(super) cleaning: bool,
    /// The release of a button or key that waits for a dialog to close; see `Tab::release`.
    pub(super) held: Option<(&'static str, Value)>,
    /// What ends a session's tab, for errors about a page that is blocked.
    pub(crate) way_out: Option<String>,
    /// The tab is older than this connection, and its page has not answered yet. The cause
    /// can be a dialog from before: only a connection that was there when it opened knows
    /// about it and can answer it.
    pub(crate) unanswered: bool,
    pub(crate) deadline: Instant,
    pub(super) timeout: Duration,
}

impl Browser {
    /// Connect to a running browser's DevTools websocket (`127.0.0.1:PORT/PATH`).
    pub(crate) fn connect(endpoint: &str, deadline: Instant, timeout: Duration) -> Result<Self> {
        let (host, path) = endpoint.split_once('/').unwrap_or((endpoint, ""));
        let address: std::net::SocketAddr = host
            .parse()
            .map_err(|_| failed(format!("bad DevTools address {host}")))?;
        let left = deadline
            .saturating_duration_since(Instant::now())
            .max(Duration::from_millis(1));
        let stream = TcpStream::connect_timeout(&address, left.min(Duration::from_secs(2)))
            .map_err(|e| connection_error(e.kind(), e.to_string()))?;
        stream.set_nodelay(true)?;
        let limit = deadline
            .min(from_now(Duration::from_secs(10)))
            .max(from_now(Duration::from_millis(1)));
        let mut stream = Stream::new(stream, limit);
        stream.connecting = true;
        let (mut socket, _) =
            tungstenite::client(format!("ws://{host}/{path}"), stream).map_err(|e| {
                let message = format!("browser DevTools handshake failed: {e}");
                match e {
                    tungstenite::HandshakeError::Failure(tungstenite::Error::Io(e)) => {
                        connection_error(e.kind(), message)
                    }
                    _ => failed(message),
                }
            })?;
        let stream = socket.get_mut();
        stream.connecting = false;
        stream
            .tcp
            .set_read_timeout(Some(Duration::from_millis(50)))?;
        Ok(Self::new(socket, deadline, timeout))
    }

    pub(super) fn new(socket: WebSocket<Stream>, deadline: Instant, timeout: Duration) -> Self {
        Self {
            socket,
            next_id: 0,
            events: Vec::new(),
            loading: false,
            navigation: None,
            console: None,
            network: None,
            on_dialog: OnDialog::default(),
            dialogs: Dialogs::default(),
            stop_on_dialog: false,
            crashed: false,
            sent: false,
            cleaning: false,
            held: None,
            way_out: None,
            unanswered: false,
            deadline,
            timeout,
        }
    }

    /// Take in an event that arrived while waiting for something else. A page can cause
    /// any number of events of any size, so only what is needed of them is kept.
    pub(super) fn keep(&mut self, event: Value) {
        let params = &event["params"];
        if let Some(navigation) = &mut self.navigation {
            navigation.observe(&event);
        }
        match event["method"].as_str().unwrap_or_default() {
            // Not stored: they hold the dialog's text.
            "Page.javascriptDialogOpening" => self.dialogs.opened(params["type"].as_str()),
            "Page.javascriptDialogClosed" => self.dialogs.closed(params["result"] == true),
            "Inspector.targetCrashed" => self.crashed = true,
            "Inspector.targetReloadedAfterCrash" => {
                self.crashed = false;
                self.events.push(event);
            }
            // The result of bykit's own mouse input.
            "Input.dragIntercepted" => self.events.push(event),
            // For `Tab::load`, which needs only the order of these two.
            "Page.frameNavigated" if self.loading && params["frame"]["parentId"].is_null() => {
                let is_navigation = |event: &Value| event["method"] == "Page.frameNavigated";
                let count = self.events.iter().filter(|e| is_navigation(e)).count();
                if count >= MAX_NAVIGATIONS {
                    if let Some(oldest) = self.events.iter().position(is_navigation) {
                        self.events.remove(oldest);
                    }
                }
                let frame = json!({"loaderId": params["frame"]["loaderId"]});
                let params = json!({ "frame": frame });
                let event = json!({"method": "Page.frameNavigated", "params": params});
                self.events.push(event);
            }
            method @ ("Page.loadEventFired" | "Page.domContentEventFired") if self.loading => {
                // A second one directly after the first adds nothing.
                let last = self.events.last();
                if last.is_none_or(|last| last["method"] != method) {
                    self.events.push(json!({"method": method}));
                }
            }
            "Runtime.consoleAPICalled" | "Runtime.exceptionThrown" | "Log.entryAdded" => {
                if let Some(console) = &mut self.console {
                    console.event(&event);
                }
            }
            method if method.starts_with("Network.") => {
                if let Some(log) = &mut self.network {
                    log.event(&event);
                }
            }
            _ => {}
        }
    }

    /// `timed_out`, but an open dialog is named instead: it holds up the page until it is
    /// closed, however long the timeout is.
    pub(super) fn out_of_time(&self, doing: &str) -> Error {
        match self.dialogs.open {
            Some(kind) => failed(format!(
                "timed out after {}s while {doing}: a dialog ({kind}) blocks the page",
                self.timeout.as_secs()
            )),
            None => timed_out(self.timeout, doing),
        }
    }

    /// Answer the open dialog, once. This only sends, so it is safe while a call waits for
    /// its reply: `Page.javascriptDialogClosed` tells the outcome, and the reply to the
    /// answer is skipped. If that is an error, the dialog still counts as open.
    pub(super) fn answer_dialog(&mut self) -> Result<()> {
        if self.dialogs.open.is_none() || self.dialogs.answered || self.stop_on_dialog {
            return Ok(());
        }
        let accept = match self.on_dialog {
            OnDialog::Leave => return Ok(()),
            OnDialog::Dismiss => false,
            OnDialog::Accept => true,
        };
        self.dialogs.answered = true;
        let session = self.dialogs.session.clone();
        let answer = json!({"accept": accept});
        self.send(Some(&session), "Page.handleJavaScriptDialog", answer)?;
        Ok(())
    }

    /// Fail if the deadline has passed.
    pub(super) fn check_time(&self) -> Result<()> {
        if Instant::now() >= self.deadline {
            return Err(self.out_of_time("waiting for the browser"));
        }
        Ok(())
    }

    /// `read` unless the deadline has passed.
    pub(super) fn receive(&mut self) -> Result<Option<Utf8Bytes>> {
        self.check_time()?;
        self.read()
    }

    /// Answer an open dialog, then read one message if any arrives within the socket's
    /// short read timeout.
    pub(super) fn read(&mut self) -> Result<Option<Utf8Bytes>> {
        self.answer_dialog()?;
        self.check_connection()?;
        // Reading also answers the browser's pings.
        self.limit_io();
        match self.socket.read() {
            Ok(Message::Text(text)) => Ok(Some(text)),
            Ok(Message::Close(_)) => Err(failed("browser closed the connection")),
            Ok(_) => Ok(None),
            Err(tungstenite::Error::Io(e))
                if !self.broken()
                    && matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
            {
                Ok(None)
            }
            Err(e) => Err(failed(format!("browser connection lost: {e}"))),
        }
    }

    /// Take in one message, if any arrives soon, while no call waits for its reply. The
    /// caller checks the time.
    pub(super) fn pump(&mut self) -> Result<()> {
        self.pump_reply().map(|_| ())
    }

    /// Like `pump`, also reporting the id of a successful call, if any.
    /// A destroyed execution context during navigation is not a render signal.
    pub(super) fn pump_reply(&mut self) -> Result<Option<u64>> {
        let Some(text) = self.read()? else {
            return Ok(None);
        };
        let Ok(message) = serde_json::from_str::<Incoming<IgnoredAny>>(&text) else {
            return Ok(None);
        };
        if message.id.is_some() && message.error.is_none() {
            return Ok(message.id);
        }
        if let Some(event) = message.event() {
            self.keep(event);
        }
        Ok(None)
    }

    /// A best-effort render wait should not start another full socket read slice
    /// when only a fraction of that slice remains.
    pub(super) fn pump_reply_until(&mut self, limit: Instant) -> Result<Option<u64>> {
        let left = limit.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(None);
        }
        let socket = &self.socket.get_ref().tcp;
        let previous = socket.read_timeout()?;
        let timeout = Some(
            previous
                .map_or(left, |duration| duration.min(left))
                .max(Duration::from_millis(1)),
        );
        if previous == timeout {
            return self.pump_reply();
        }
        socket.set_read_timeout(timeout)?;
        let reply = self.pump_reply();
        let restored = self.socket.get_ref().tcp.set_read_timeout(previous);
        let reply = reply?;
        restored?;
        Ok(reply)
    }

    /// Whether an earlier message was not sent completely.
    pub(super) fn broken(&self) -> bool {
        self.socket.get_ref().broken
    }

    /// Fail if nothing more can be sent.
    fn check_connection(&self) -> Result<()> {
        if self.broken() {
            let problem = "browser connection lost: an earlier message was not sent completely";
            return Err(page::because("browser", failed(problem)));
        }
        Ok(())
    }

    /// Limit the next reads and writes. During cleanup, `deadline` is its own limit.
    fn limit_io(&mut self) {
        let limit = self.deadline.max(Instant::now() + MIN_SEND);
        self.socket.get_mut().limit = limit;
    }

    /// Send a call without waiting for its reply. Returns the id that the reply will have.
    pub(super) fn send(
        &mut self,
        session: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<u64> {
        self.check_connection()?;
        self.next_id += 1;
        let id = self.next_id;
        let mut request = json!({"id": id, "method": method, "params": params});
        if let Some(session) = session {
            request["sessionId"] = json!(session);
        }
        self.limit_io();
        match self.socket.send(Message::text(request.to_string())) {
            Ok(()) => Ok(id),
            Err(e) => {
                self.socket.get_mut().broken = true;
                Err(match e {
                    tungstenite::Error::Io(e) if e.kind() == io::ErrorKind::TimedOut => {
                        self.out_of_time("sending to the browser")
                    }
                    e => failed(format!("browser connection lost: {e}")),
                })
            }
        }
    }

    pub(crate) fn call(
        &mut self,
        session: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<Value> {
        self.call_as(session, method, params)
    }

    /// `call` that parses the result straight into `T`. A large result takes many times its
    /// size as a `Value`, so `T` should hold only the fields that are needed.
    pub(super) fn call_as<T: DeserializeOwned + Default>(
        &mut self,
        session: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<T> {
        self.dialogs.during_call = false;
        self.sent = false;
        if !self.cleaning && Instant::now() >= self.deadline {
            self.check_crashed()?;
            return Err(self.out_of_time("waiting for the browser"));
        }
        self.check_connection()?;
        self.sent = true;
        let id = self.send(session, method, params)?;
        loop {
            if let Some(kind) = self.dialogs.open.filter(|_| self.stop_on_dialog) {
                return Err(failed(format!("the page opened a dialog ({kind})")));
            }
            self.check_crashed()?;
            let Some(text) = self.receive()? else {
                continue;
            };
            let Ok(message) = serde_json::from_str::<Incoming<T>>(&text) else {
                // Skipping the answer itself would mean waiting for it until the deadline.
                let answer = serde_json::from_str::<Incoming<IgnoredAny>>(&text);
                if answer.is_ok_and(|message| message.id == Some(id)) {
                    return Err(failed(format!("{method}: unexpected answer")));
                }
                continue;
            };
            drop(text);
            if message.id == Some(id) {
                self.dialogs.during_call = false;
                if ["Runtime.evaluate", "Page.navigate"].contains(&method) {
                    self.unanswered = false;
                }
                return match message.error {
                    Some(error) => Err(call_failed(method, &error)),
                    None => Ok(message.result),
                };
            }
            if let Some(event) = message.event() {
                self.keep(event);
            }
        }
    }

    /// Start cleanup with at least `grace` to finish, even after the deadline. Each of its
    /// calls is sent, even if earlier ones used up the time. Returns the deadline for
    /// `end_cleanup`.
    pub(super) fn start_cleanup(&mut self, grace: Duration) -> Instant {
        self.cleaning = true;
        let limit = self.deadline.max(from_now(grace));
        std::mem::replace(&mut self.deadline, limit)
    }

    pub(super) fn end_cleanup(&mut self, deadline: Instant) {
        self.cleaning = false;
        self.deadline = deadline;
    }

    /// One cleanup call to the browser itself; see `start_cleanup`.
    pub(crate) fn clean_up(
        &mut self,
        grace: Duration,
        method: &str,
        params: Value,
    ) -> Result<Value> {
        let deadline = self.start_cleanup(grace);
        let result = self.call(None, method, params);
        self.end_cleanup(deadline);
        result
    }

    /// Go on after a crash of a page that this connection no longer uses.
    pub(crate) fn forget_crash(&mut self) {
        self.crashed = false;
    }

    pub(super) fn check_crashed(&self) -> Result<()> {
        if self.crashed {
            return Err(page::because("browser", failed("the page crashed")));
        }
        Ok(())
    }

    /// Wait for a page event and take it; `None` when `limit` passes first.
    pub(super) fn wait_event(&mut self, method: &str, limit: Instant) -> Result<Option<Value>> {
        let found = self.wait_position(limit, |event| event["method"] == method)?;
        Ok(found.map(|at| self.events.remove(at)))
    }

    /// Wait for an event and return its position; `None` when `limit`, which is not after
    /// the deadline, passes first.
    pub(super) fn wait_position(
        &mut self,
        limit: Instant,
        wanted: impl Fn(&Value) -> bool,
    ) -> Result<Option<usize>> {
        loop {
            if let Some(at) = self.events.iter().position(&wanted) {
                return Ok(Some(at));
            }
            self.check_crashed()?;
            if Instant::now() >= limit {
                return Ok(None);
            }
            self.pump()?;
        }
    }
}

/// The error for a call that the browser answered with an error.
fn call_failed(method: &str, error: &Value) -> Error {
    failed(format!(
        "{method}: {}",
        error["message"].as_str().unwrap_or("browser error")
    ))
}

fn connection_error(kind: io::ErrorKind, message: String) -> Error {
    let error = failed(message);
    if matches!(kind, io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) {
        return error.with_reason("timeout").in_phase("browser_connect");
    }
    error
}

pub(crate) fn timed_out(timeout: Duration, doing: &str) -> crate::Error {
    failed(format!(
        "timed out after {}s while {doing} (raise --timeout)",
        timeout.as_secs()
    ))
}
