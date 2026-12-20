//! Read-only local stats dashboard over loopback HTTP (`127.0.0.1` only).
use crate::{
    failed, input, process,
    serve::{
        drain_error_request, exact_loopback_host, read_head, remaining, retry_accept, token,
        HeadRead,
    },
    signals, stats, Result,
};
use std::{
    collections::hash_map::RandomState,
    hash::{BuildHasher, Hasher},
    io::{self, ErrorKind, IsTerminal, Write},
    net::{Shutdown, TcpListener, TcpStream},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicU64, AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const INDEX_HTML: &str = include_str!("dashboard/index.html");
const APP_JS: &str = include_str!("dashboard/app.js");
const APP_CSS: &str = include_str!("dashboard/app.css");

const ACCEPT_RETRY: Duration = Duration::from_millis(20);
const READ_LIMIT: Duration = Duration::from_secs(10);
const WRITE_LIMIT: Duration = Duration::from_secs(10);
const IDLE_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const MAX_CONNECTIONS: usize = 32;

const SECURITY_HEADERS: &str = "\
Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; frame-ancestors 'none'\r\n\
X-Content-Type-Options: nosniff\r\n\
Cache-Control: no-store\r\n\
Referrer-Policy: no-referrer\r\n\
Cross-Origin-Resource-Policy: same-origin\r\n";

struct ConnectionSlot(Arc<AtomicUsize>);

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

struct State {
    audit: std::sync::Mutex<stats::audit::Cache>,
    port: u16,
    token: String,
    default_since: Option<String>,
}

struct Response {
    status: &'static str,
    content_type: &'static str,
    body: Vec<u8>,
    extra_headers: &'static str,
}

impl Response {
    fn plain(status: &'static str) -> Self {
        Self {
            status,
            content_type: "text/plain; charset=utf-8",
            body: status.as_bytes().to_vec(),
            extra_headers: "",
        }
    }

    fn method_not_allowed() -> Self {
        Self {
            status: "405 Method Not Allowed",
            content_type: "text/plain; charset=utf-8",
            body: b"405 Method Not Allowed".to_vec(),
            extra_headers: "Allow: GET, HEAD\r\n",
        }
    }

    fn static_asset(content_type: &'static str, body: &'static str) -> Self {
        Self {
            status: "200 OK",
            content_type,
            body: body.as_bytes().to_vec(),
            extra_headers: "",
        }
    }

    fn json(status: &'static str, value: &serde_json::Value) -> Self {
        let body = serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec());
        Self {
            status,
            content_type: "application/json; charset=utf-8",
            body,
            extra_headers: "",
        }
    }
}

/// Start the read-only local stats dashboard on `127.0.0.1:<port>`.
pub fn run(since: Option<&str>, port: u16, no_open: bool, seconds: Option<u64>) -> Result<String> {
    // Validate --since before binding a port or printing the URL.
    stats::parse_since(since)?;
    let deadline = seconds
        .map(|s| {
            Instant::now()
                .checked_add(Duration::from_secs(s))
                .ok_or_else(|| input("--for is too large"))
        })
        .transpose()?;

    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|e| failed(format!("cannot listen on 127.0.0.1:{port}: {e}")))?;
    listener.set_nonblocking(true)?;
    let bound_port = listener.local_addr()?.port();
    let session_token = generate_token();
    let url = format!("http://127.0.0.1:{bound_port}/#t={session_token}");

    {
        let mut out = io::stdout().lock();
        let _ = writeln!(out, "{url}");
        let _ = writeln!(
            out,
            "serving bykit stats dashboard ({})",
            seconds.map_or("stops after 15m idle or Ctrl-C".to_owned(), |s| {
                format!("for {s}s")
            })
        );
        let _ = out.flush();
    }

    if !no_open && io::stdout().is_terminal() {
        open_browser(&url);
    }

    let _watch = signals::Watch::start();
    let started = Instant::now();
    let last_activity = Arc::new(AtomicU64::new(0));
    let served = Arc::new(AtomicUsize::new(0));
    let active = Arc::new(AtomicUsize::new(0));
    let state = Arc::new(State {
        audit: Default::default(),
        port: bound_port,
        token: session_token,
        default_since: since.map(str::to_owned),
    });

    let stop_reason = loop {
        if let Some(sig) = signals::received() {
            #[cfg(unix)]
            signals::reported();
            break format!("stopped by {}", signals::name(sig));
        }
        if deadline.is_some_and(|d| Instant::now() >= d) {
            break format!("stopped after {}s", seconds.unwrap_or_default());
        }
        let elapsed_secs = started.elapsed().as_secs();
        let last_secs = last_activity.load(Ordering::Relaxed);
        if elapsed_secs.saturating_sub(last_secs) >= IDLE_TIMEOUT.as_secs() {
            break "stopped after 15m idle".to_owned();
        }
        if active.load(Ordering::Relaxed) >= MAX_CONNECTIONS {
            std::thread::sleep(ACCEPT_RETRY);
            continue;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                last_activity.store(started.elapsed().as_secs(), Ordering::Relaxed);
                active.fetch_add(1, Ordering::Relaxed);
                let slot = ConnectionSlot(Arc::clone(&active));
                let state = Arc::clone(&state);
                let served = Arc::clone(&served);
                let accepted = Instant::now();
                let worker = std::thread::Builder::new().spawn(move || {
                    let _slot = slot;
                    if handle(stream, &state, accepted).unwrap_or(false) {
                        served.fetch_add(1, Ordering::Relaxed);
                    }
                });
                if worker.is_err() {
                    std::thread::sleep(ACCEPT_RETRY);
                }
            }
            Err(e) if retry_accept(&e) => {
                std::thread::sleep(ACCEPT_RETRY);
            }
            Err(e) => return Err(failed(format!("accept failed: {e}"))),
        }
    };

    Ok(format!(
        "{stop_reason}: {}",
        crate::search::plural(served.load(Ordering::Relaxed), "request")
    ))
}

fn handle(mut stream: TcpStream, state: &State, accepted: Instant) -> io::Result<bool> {
    match read_head(&mut stream, accepted, READ_LIMIT)? {
        HeadRead::Empty => Ok(false),
        HeadRead::Incomplete => {
            send_response(&mut stream, Response::plain("400 Bad Request"), false)
        }
        HeadRead::TooLarge => send_response(
            &mut stream,
            Response::plain("431 Request Header Fields Too Large"),
            false,
        ),
        HeadRead::Complete(head) => {
            let (response, head_only) = route_request(&head, state);
            send_response(&mut stream, response, head_only)
        }
    }
}

fn route_request(head: &[u8], state: &State) -> (Response, bool) {
    let bad = || (Response::plain("400 Bad Request"), false);
    let Some(line_end) = head.windows(2).position(|w| w == b"\r\n") else {
        return bad();
    };
    let line = &head[..line_end];
    let mut parts = line.split(|byte| *byte == b' ');
    let (Some(method), Some(target), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return bad();
    };
    let head_only = method == b"HEAD";
    if !token(method)
        || !matches!(version, b"HTTP/1.0" | b"HTTP/1.1")
        || !target.starts_with(b"/")
        || target.iter().any(u8::is_ascii_control)
    {
        return (Response::plain("400 Bad Request"), head_only);
    }
    let Ok(target_str) = std::str::from_utf8(target) else {
        return (Response::plain("400 Bad Request"), head_only);
    };
    let headers_str = String::from_utf8_lossy(&head[line_end + 2..]);
    let mut host_header: Option<&str> = None;
    let mut auth_token: Option<&str> = None;

    for raw_line in headers_str.split("\r\n").take_while(|l| !l.is_empty()) {
        let Some((name, value)) = raw_line.split_once(':') else {
            return (Response::plain("400 Bad Request"), head_only);
        };
        if !token(name.as_bytes()) || value.bytes().any(|b| b.is_ascii_control() && b != b'\t') {
            return (Response::plain("400 Bad Request"), head_only);
        }
        let value = value.trim_matches([' ', '\t']);
        if name.eq_ignore_ascii_case("host") {
            if host_header.is_some() {
                return (Response::plain("400 Bad Request"), head_only);
            }
            host_header = Some(value);
        } else if name.eq_ignore_ascii_case("x-bykit-token") {
            if auth_token.is_some() {
                return (Response::plain("403 Forbidden"), head_only);
            }
            auth_token = Some(value);
        }
    }

    let Some(host) = host_header else {
        return (Response::plain("403 Forbidden"), head_only);
    };
    if !exact_loopback_host(host, state.port) {
        return (Response::plain("403 Forbidden"), head_only);
    }

    if method != b"GET" && method != b"HEAD" {
        return (Response::method_not_allowed(), head_only);
    }

    let target_no_hash = target_str.split('#').next().unwrap_or_default();
    let (path, query) = match target_no_hash.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (target_no_hash, None),
    };

    let response = match path {
        "/" | "/index.html" => Response::static_asset("text/html; charset=utf-8", INDEX_HTML),
        "/app.js" => Response::static_asset("text/javascript; charset=utf-8", APP_JS),
        "/app.css" => Response::static_asset("text/css; charset=utf-8", APP_CSS),
        "/api/stats" | "/api/audit" => {
            handle_api_stats(auth_token, query, state, path == "/api/audit")
        }
        _ => Response::plain("404 Not Found"),
    };
    (response, head_only)
}

fn handle_api_stats(
    auth_token: Option<&str>,
    query: Option<&str>,
    state: &State,
    audit: bool,
) -> Response {
    let Some(provided) = auth_token else {
        return Response::plain("403 Forbidden");
    };
    if !constant_time_eq(provided.as_bytes(), state.token.as_bytes()) {
        return Response::plain("403 Forbidden");
    }

    if audit {
        if !stats::audit::enabled() {
            return Response::plain("403 Forbidden");
        }
        let Ok(mut cache) = state.audit.try_lock() else {
            return Response::plain("503 Service Unavailable");
        };
        return match cache.report() {
            Ok(value) => Response::json("200 OK", &value),
            Err(_) => Response::plain("500 Internal Server Error"),
        };
    }
    let since = match parse_since_query(query, state.default_since.as_deref()) {
        Ok(value) => value,
        Err(message) => {
            return Response::json("400 Bad Request", &serde_json::json!({ "error": message }));
        }
    };

    match stats::report(since.as_deref()).and_then(|mut value| {
        let savings = stats::compute_savings(since.as_deref())?;
        value["savings"] = serde_json::to_value(savings)?;
        value["auditEnabled"] = serde_json::json!(stats::audit::enabled());
        Ok(value)
    }) {
        Ok(value) => Response::json("200 OK", &value),
        Err(err) => {
            let status = if err.code == 2 {
                "400 Bad Request"
            } else {
                "500 Internal Server Error"
            };
            Response::json(status, &serde_json::json!({ "error": err.message }))
        }
    }
}

fn parse_since_query(
    query: Option<&str>,
    default_since: Option<&str>,
) -> std::result::Result<Option<String>, &'static str> {
    let Some(query) = query else {
        return Ok(default_since.map(str::to_owned));
    };
    let mut found: Option<&str> = None;
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        if key == "since" {
            if found.is_some() {
                return Err("duplicate since parameter");
            }
            found = Some(value);
        }
    }
    match found {
        None | Some("") => Ok(default_since.map(str::to_owned)),
        Some("all") => Ok(None),
        Some(raw) => {
            if raw.len() > 16 || !raw.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Err("invalid since parameter");
            }
            Ok(Some(raw.to_owned()))
        }
    }
}

fn send_response(stream: &mut TcpStream, response: Response, head_only: bool) -> io::Result<bool> {
    let client_error = response.status.starts_with('4');
    let head = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n{}{}Connection: close\r\n\r\n",
        response.status,
        response.content_type,
        response.body.len(),
        SECURITY_HEADERS,
        response.extra_headers,
    );
    write_all_timeout(stream, head.as_bytes(), WRITE_LIMIT)?;
    if !head_only && !response.body.is_empty() {
        write_all_timeout(stream, &response.body, WRITE_LIMIT)?;
    }
    if client_error && stream.shutdown(Shutdown::Write).is_ok() {
        drain_error_request(stream);
    }
    Ok(true)
}

fn write_all_timeout(stream: &mut TcpStream, mut data: &[u8], limit: Duration) -> io::Result<()> {
    let started = Instant::now();
    while !data.is_empty() {
        stream.set_write_timeout(Some(remaining(started, limit)?))?;
        match stream.write(data) {
            Ok(0) => return Err(ErrorKind::WriteZero.into()),
            Ok(n) => data = &data[n..],
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn generate_token() -> String {
    let mut bytes = [0u8; 16];
    if fill_os_random(&mut bytes).is_err() {
        fallback_random(&mut bytes);
    }
    let mut out = String::with_capacity(32);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

#[cfg(unix)]
fn fill_os_random(buf: &mut [u8]) -> io::Result<()> {
    use std::io::Read;
    let mut file = std::fs::File::open("/dev/urandom")?;
    file.read_exact(buf)
}

#[cfg(windows)]
fn fill_os_random(buf: &mut [u8]) -> io::Result<()> {
    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptGenRandom(
            algorithm: *mut std::ffi::c_void,
            buffer: *mut u8,
            length: u32,
            flags: u32,
        ) -> i32;
    }
    const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;
    // SAFETY: valid mutable buffer pointer and byte length; null algorithm with system preferred RNG.
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            buf.as_mut_ptr(),
            buf.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "BCryptGenRandom failed: {status:#x}"
        )))
    }
}

#[cfg(not(any(unix, windows)))]
fn fill_os_random(_buf: &mut [u8]) -> io::Result<()> {
    Err(io::Error::other("OS RNG unavailable"))
}

fn fallback_random(buf: &mut [u8; 16]) {
    let now_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id();
    let mut h1 = RandomState::new().build_hasher();
    h1.write_u128(now_nanos);
    h1.write_u32(pid);
    h1.write_usize(buf.as_ptr() as usize);
    let a = h1.finish();

    let mut h2 = RandomState::new().build_hasher();
    h2.write_u64(a);
    h2.write_u64(Instant::now().elapsed().as_nanos() as u64);
    let b = h2.finish();

    buf[..8].copy_from_slice(&a.to_le_bytes());
    buf[8..].copy_from_slice(&b.to_le_bytes());
}

fn open_browser(url: &str) {
    process::keep_own_handles();
    #[cfg(windows)]
    let mut cmd = {
        let mut c = Command::new("cmd");
        c.args(["/c", "start", "", url]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let _ = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_is_128_bit_hex_and_unique() {
        let a = generate_token();
        let b = generate_token();
        assert_eq!(a.len(), 32);
        assert_eq!(b.len(), 32);
        assert!(a.bytes().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }

    #[test]
    fn constant_time_eq_checks_exact_equality() {
        assert!(constant_time_eq(b"abcdef", b"abcdef"));
        assert!(!constant_time_eq(b"abcdef", b"abcdeg"));
        assert!(!constant_time_eq(b"abcdef", b"abcde"));
    }

    #[test]
    fn host_check_requires_exact_loopback_and_port() {
        assert!(exact_loopback_host("127.0.0.1:4321", 4321));
        assert!(exact_loopback_host("localhost:4321", 4321));
        assert!(exact_loopback_host("LOCALHOST:4321", 4321));
        assert!(!exact_loopback_host("127.0.0.1:4322", 4321));
        assert!(!exact_loopback_host("127.0.0.1", 4321));
        assert!(!exact_loopback_host("localhost", 4321));
        assert!(!exact_loopback_host("evil.com:4321", 4321));
        assert!(!exact_loopback_host("sub.localhost:4321", 4321));
        assert!(!exact_loopback_host("[::1]:4321", 4321));
    }

    #[test]
    fn query_since_validation() {
        assert_eq!(
            parse_since_query(None, Some("7d")).unwrap(),
            Some("7d".into())
        );
        assert_eq!(
            parse_since_query(Some("since=all"), Some("7d")).unwrap(),
            None
        );
        assert_eq!(
            parse_since_query(Some("since=30d"), None).unwrap(),
            Some("30d".into())
        );
        assert!(parse_since_query(Some("since=../etc"), None).is_err());
        assert!(parse_since_query(Some("since=7d&since=30d"), None).is_err());
    }
}
