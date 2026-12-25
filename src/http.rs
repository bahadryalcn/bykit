//! `bykit http`: one HTTP/1.1 request to a server on this machine, with a short answer.
//!
//! Only plain `http://` to a loopback host is allowed, so a request (and any secret in it)
//! never leaves the machine. Secrets in the answer are redacted before they are printed.

use crate::{failed, input, paging::Body, wait, Error, Result};
use regex::Regex;
use serde_json::Value;
use std::{
    io::{self, Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream},
    sync::OnceLock,
    time::{Duration, Instant},
};

/// Headers larger than this are not an answer worth reading.
const MAX_HEAD: usize = 64 * 1024;
/// Body bytes kept; the rest is not read.
const MAX_BODY: usize = 8 * 1024 * 1024;
const REDACTED: &str = "[redacted]";
/// Text bodies longer than this many bytes are also saved whole to the log folder.
const KEEP_ABOVE: usize = 4 * 1024;
/// Maximum character length of the compact JSON structural summary for large JSON bodies.
const MAX_JSON_SUMMARY_CHARS: usize = 1_500;

/// Response headers shown without `--all-headers`.
const KEY_HEADERS: &[&str] = &[
    "content-type",
    "location",
    "content-encoding",
    "set-cookie",
    "www-authenticate",
    "retry-after",
    "allow",
];

pub struct Request<'a> {
    /// `[METHOD] URL`
    pub target: &'a [String],
    pub json_body: Option<&'a str>,
    pub body: Option<&'a str>,
    pub headers: &'a [String],
    pub timeout: f64,
    pub all_headers: bool,
    /// `--page N` asks for page N of a new answer: the request is sent again.
    pub paged: bool,
    /// `--all` or `--budget N` asks for the body itself, also when it is long JSON.
    pub whole: bool,
}

#[derive(Debug, PartialEq)]
struct Url {
    host: String,
    port: u16,
    /// Path and query as sent: percent-encoded, no fragment.
    target: String,
    /// `user:password` from the URL, sent as Basic authorization.
    userinfo: Option<String>,
}

impl Url {
    fn authority(&self) -> String {
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        if self.port == 80 {
            host
        } else {
            format!("{host}:{}", self.port)
        }
    }

    fn addresses(&self) -> Vec<SocketAddr> {
        match self.host.parse::<IpAddr>() {
            Ok(ip) => vec![(ip, self.port).into()],
            // `localhost` is not looked up: a hosts file must not send it elsewhere.
            Err(_) => vec![
                (Ipv4Addr::LOCALHOST, self.port).into(),
                (Ipv6Addr::LOCALHOST, self.port).into(),
            ],
        }
    }
}

fn is_loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

fn parse_url(text: &str) -> Result<Url> {
    if text.chars().any(char::is_control) {
        return Err(input(format!(
            "invalid URL: {:?} contains control characters",
            redact_url(text)
        )));
    }
    let lower = text.to_ascii_lowercase();
    let rest = if lower.starts_with("http://") {
        &text[7..]
    } else if lower.starts_with("https://") {
        return Err(input(
            "https:// is not supported: bykit http sends plain http:// to 127.0.0.1, localhost or [::1] only",
        ));
    } else if text.contains("://") {
        return Err(input(format!(
            "unsupported URL scheme: {} (use http://127.0.0.1:PORT/…)",
            redact_url(text)
        )));
    } else if let Some(port) = text.strip_prefix(':') {
        // `:5173/api` is short for http://127.0.0.1:5173/api.
        return parse_url(&format!("http://127.0.0.1:{port}"));
    } else {
        text
    };
    let (authority, path) = match rest.find(['/', '?', '#']) {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let path = path.split('#').next().unwrap_or_default();
    let target = wait::encode(&if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("/{path}")
    });
    let (userinfo, hostport) = match authority.rsplit_once('@') {
        Some((user, hostport)) => (Some(user.to_owned()), hostport),
        None => (None, authority),
    };
    let (host, port) = wait::split_host_port(hostport, 80)
        .ok_or_else(|| input(format!("invalid URL: {}", redact_url(text))))?;
    if !is_loopback(&host) {
        return Err(input(format!(
            "refusing non-loopback host {host}: bykit http only sends to 127.0.0.1, localhost or [::1], so no secret leaves this machine"
        )));
    }
    Ok(Url {
        host,
        port,
        target,
        userinfo,
    })
}

/// Whether `bykit http` sends to `url` (plain `http://` to a loopback host).
pub(crate) fn accepts_url(url: &str) -> bool {
    parse_url(url).is_ok()
}

fn is_token(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

/// Header names whose values are secrets.
fn secret_name(name: &str) -> bool {
    let name: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    name == "auth"
        || [
            "authorization",
            "cookie",
            "token",
            "secret",
            "password",
            "passwd",
            "apikey",
            "session",
            "credential",
            "privatekey",
            "signature",
        ]
        .iter()
        .any(|word| name.contains(word))
}

fn token_patterns() -> &'static [(Regex, &'static str)] {
    static PATTERNS: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        [
            (
                r"(?i)\b(bearer|basic|token)\s+(?:(authenticat|authoriz|credential|endpoint|exchange|expir|generat|introspect|mismatch|provid|refresh|requir|signature|validat|verif)([a-z]*)\b|[A-Za-z0-9\-._~+/]{8,}=*)",
                "",
            ),
            (
                r"\beyJ[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]*",
                REDACTED,
            ),
        ]
        .into_iter()
        .map(|(pattern, with)| (Regex::new(pattern).expect("constant regex"), with))
        .collect()
    })
}

/// Embedded JSON can itself be a credential document. Avoid guessing where a
/// broken or escaped value ends. Only top-level records go through the JSON parser.
fn redact_text(text: &str) -> String {
    let text = redact_tokens(text);
    if !text.contains("//") {
        return text;
    }
    let text = hide_logins(&text);
    static URL: OnceLock<Regex> = OnceLock::new();
    let url = URL.get_or_init(|| {
        Regex::new(r#"[A-Za-z][A-Za-z0-9+.-]*://[^\s"'<>]+"#).expect("url in a text")
    });
    url.replace_all(&text, |found: &regex::Captures<'_>| redact_url(&found[0]))
        .into_owned()
}

/// `redact_text` without the addresses in the text.
fn redact_tokens(text: &str) -> String {
    if text.contains('{')
        && text.contains(':')
        && text.contains(['"', '\''])
        && (text.contains("\\u") || text.split(['"', '\'']).any(secret_name))
    {
        return REDACTED.to_owned();
    }
    let mut text = text.to_owned();
    for (pattern, with) in token_patterns() {
        if pattern.is_match(&text) {
            let hidden = |found: &regex::Captures<'_>| match found.get(1) {
                // `Token signature is wrong` names no token.
                _ if found.get(2).is_some() => found[0].to_owned(),
                Some(scheme) => format!("{} {REDACTED}", scheme.as_str()),
                None => (*with).to_owned(),
            };
            text = pattern.replace_all(&text, hidden).into_owned();
        }
    }
    text
}

/// Every `//user:password@` hidden, also in an address inside another one.
fn hide_logins(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("//") {
        let (before, after) = rest.split_at(at + 2);
        out.push_str(before);
        rest = after;
        let ends = |c: char| c.is_whitespace() || matches!(c, '"' | '\'');
        let end = after.find(ends).unwrap_or(after.len());
        let end = after[..end].find("//").unwrap_or(end);
        let address = &after[..end];
        let host = &address[..address.find(['/', '?', '#']).unwrap_or(end)];
        // `[::1]:80` is an address of its own.
        let port = match host.strip_prefix('[') {
            Some(rest) => rest.rsplit_once(':'),
            None => host.split_once(':'),
        };
        let login = match (host.rfind('@'), port) {
            (Some(at), colon) => (colon.is_some() || before.ends_with("://")).then_some(at),
            // A password can hold a `/`, but `localhost:3000/@scope` has a port.
            (None, Some((_, port))) if !port.bytes().all(|b| b.is_ascii_digit()) => {
                address.rfind('@')
            }
            _ => None,
        };
        if let Some(at) = login.filter(|&at| at > 0) {
            out.push_str(REDACTED);
            rest = &after[at..];
        }
    }
    out + rest
}

/// Whether a text of an answer can hold a secret that no other rule finds.
fn may_hold_secret(text: &str) -> bool {
    static SECRET: OnceLock<Regex> = OnceLock::new();
    let named = SECRET.get_or_init(|| {
        Regex::new(r#"(?i)(passw(or)?d|passphrase|pwd|secret|key|token|credential|sig)[\w-]*["']?\s*[=:]\s*\S"#)
            .expect("constant regex")
    });
    let key = |word: &str| {
        word.len() >= 16
            && word.bytes().any(|b| b.is_ascii_digit())
            && word.bytes().any(|b| b.is_ascii_alphabetic())
            // An ID such as 123e4567-e89b-12d3-a456-426614174000.
            && !(word.len() == 36 && word.split('-').map(str::len).eq([8, 4, 4, 4, 12]))
    };
    named.is_match(text)
        || text
            .split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_')))
            .any(key)
}

/// A URL with its credentials and secret-looking query values hidden.
fn redact_url(url: &str) -> String {
    // `#access_token=...` is how some logins hand over a token.
    let (url, fragment) = match url.split_once('#') {
        Some((url, fragment)) => (url, Some(fragment)),
        None => (url, None),
    };
    let (before, query) = match url.split_once('?') {
        Some((before, query)) => (before, Some(query)),
        None => (url, None),
    };
    let mut out = match before.split_once("://") {
        Some((scheme, rest)) => {
            let end = rest.find('/').unwrap_or(rest.len());
            match rest[..end].rsplit_once('@') {
                Some((_, host)) => format!("{scheme}://{REDACTED}@{host}{}", &rest[end..]),
                None => before.to_owned(),
            }
        }
        None => before.to_owned(),
    };
    let secret = |name: &str| {
        let name = percent_decode(name);
        secret_name(&name)
            || ["key", "sig", "pwd"]
                .iter()
                .any(|word| name.eq_ignore_ascii_case(word))
    };
    let pairs = |text: &str| {
        let pairs: Vec<String> = text
            .split('&')
            .map(|pair| match pair.split_once('=') {
                Some((name, _)) if secret(name) => format!("{name}={REDACTED}"),
                _ => pair.to_owned(),
            })
            .collect();
        pairs.join("&")
    };
    if let Some(query) = query {
        out.push('?');
        out.push_str(&pairs(query));
    }
    if let Some(fragment) = fragment {
        out.push('#');
        out.push_str(&pairs(fragment));
    }
    redact_tokens(&out)
}

/// The value of a header as printed: secrets hidden, cookie names and attributes kept.
fn redact_header(name: &str, value: &str) -> String {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "set-cookie" => {
            let (pair, attributes) = value.split_once(';').unwrap_or((value, ""));
            let name = pair.split('=').next().unwrap_or_default().trim();
            let attributes = if attributes.is_empty() {
                String::new()
            } else {
                format!(";{attributes}")
            };
            format!("{name}={REDACTED}{attributes}")
        }
        "cookie" => value
            .split(';')
            .map(|pair| format!("{}={REDACTED}", pair.split('=').next().unwrap_or("").trim()))
            .collect::<Vec<_>>()
            .join("; "),
        "www-authenticate" | "proxy-authenticate" => redact_text(value),
        "authorization" | "proxy-authorization" => match value.split_once(' ') {
            Some((scheme, _)) => format!("{scheme} {REDACTED}"),
            None => REDACTED.into(),
        },
        "location" | "content-location" | "refresh" | "link" => redact_url(&hide_logins(value)),
        _ if secret_name(name) => REDACTED.into(),
        _ => redact_text(value),
    }
}

/// JSON with the values of secret-looking keys hidden.
fn redact_json(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, value) in map.iter_mut() {
                if !value.is_null() && secret_name(key) {
                    *value = REDACTED.into();
                } else {
                    redact_json(value);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(redact_json),
        Value::String(text) => {
            let redacted = redact_text(text);
            if redacted != *text {
                *text = redacted;
            }
        }
        _ => {}
    }
}

#[derive(Debug)]
struct Sent {
    method: String,
    url: Url,
    bytes: Vec<u8>,
}

fn build(request: &Request) -> Result<Sent> {
    let (method, url) = match request.target {
        [url] => (None, url),
        [method, url] => {
            if method.contains("://") && !url.contains("://") {
                return Err(input(format!(
                    "METHOD comes before URL: bykit http {url} {}",
                    redact_url(method)
                )));
            }
            (Some(method.to_ascii_uppercase()), url)
        }
        _ => return Err(input("http needs [METHOD] URL")),
    };
    if !(request.timeout.is_finite() && request.timeout > 0.0) {
        return Err(input("--timeout must be positive seconds"));
    }
    let body = match (request.json_body, request.body) {
        (Some(json), _) => {
            serde_json::from_str::<Value>(json)
                .map_err(|e| input(format!("--json-body is not valid JSON: {e}")))?;
            Some((json, "application/json"))
        }
        (None, Some(text)) => Some((text, "text/plain; charset=utf-8")),
        (None, None) => None,
    };
    let method = method.unwrap_or_else(|| if body.is_some() { "POST" } else { "GET" }.into());
    if !is_token(&method) {
        return Err(input(format!("invalid METHOD: {method:?}")));
    }
    if request.paged && !matches!(method.as_str(), "GET" | "HEAD" | "OPTIONS") {
        return Err(input(format!(
            "--page sends the {method} request again; use --all or a larger --budget"
        )));
    }
    let url = parse_url(url)?;

    let mut headers: Vec<(String, String)> = Vec::new();
    for header in request.headers {
        let Some((name, value)) = header.split_once(':') else {
            return Err(input(format!(
                "--header needs KEY:VALUE, got {:?}",
                redact_text(header)
            )));
        };
        let (name, value) = (name.trim(), value.trim());
        if !is_token(name) {
            return Err(input(format!("invalid header name: {name:?}")));
        }
        if value.chars().any(|c| c.is_control() && c != '\t') {
            return Err(input(format!(
                "invalid --header {name}: the value contains control characters"
            )));
        }
        if ["content-length", "transfer-encoding", "connection"]
            .iter()
            .any(|set| name.eq_ignore_ascii_case(set))
        {
            return Err(input(format!(
                "--header {name} is set by bykit http; leave it out"
            )));
        }
        headers.push((name.to_owned(), value.to_owned()));
    }
    let has = |headers: &[(String, String)], name: &str| {
        headers.iter().any(|(n, _)| n.eq_ignore_ascii_case(name))
    };
    let mut defaults = vec![
        ("Host".to_owned(), url.authority()),
        (
            "User-Agent".to_owned(),
            concat!("bykit/", env!("CARGO_PKG_VERSION")).to_owned(),
        ),
        ("Accept".to_owned(), "*/*".to_owned()),
        // Compressed bodies would print as binary.
        ("Accept-Encoding".to_owned(), "identity".to_owned()),
    ];
    if let Some(userinfo) = &url.userinfo {
        let basic = data_encoding::BASE64.encode(percent_decode(userinfo).as_bytes());
        defaults.push(("Authorization".into(), format!("Basic {basic}")));
    }
    if let Some((_, kind)) = body {
        defaults.push(("Content-Type".into(), kind.into()));
    }
    defaults.retain(|(name, _)| !has(&headers, name));
    defaults.extend(headers);
    let length = body.map_or(0, |(text, _)| text.len());
    if body.is_some() || matches!(method.as_str(), "POST" | "PUT" | "PATCH") {
        defaults.push(("Content-Length".into(), length.to_string()));
    }
    defaults.push(("Connection".into(), "close".into()));

    let mut bytes = format!("{method} {} HTTP/1.1\r\n", url.target);
    for (name, value) in &defaults {
        bytes.push_str(&format!("{name}: {value}\r\n"));
    }
    bytes.push_str("\r\n");
    let mut bytes = bytes.into_bytes();
    if let Some((text, _)) = body {
        bytes.extend_from_slice(text.as_bytes());
    }
    Ok(Sent { method, url, bytes })
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(a), Some(b)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((a * 16 + b) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Reads an answer within one deadline.
struct Conn<R> {
    stream: R,
    buf: Vec<u8>,
    deadline: Instant,
    timeout: f64,
    set_timeout: fn(&R, Option<Duration>) -> io::Result<()>,
}

enum Fill {
    More,
    Eof,
    Late,
}

impl<R: Read> Conn<R> {
    fn fill(&mut self) -> Result<Fill> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(Fill::Late);
        }
        (self.set_timeout)(&self.stream, Some(left))?;
        let mut chunk = [0; 16 * 1024];
        loop {
            return match self.stream.read(&mut chunk) {
                Ok(0) => Ok(Fill::Eof),
                Ok(n) => {
                    self.buf.extend_from_slice(&chunk[..n]);
                    Ok(Fill::More)
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                    ) =>
                {
                    Ok(Fill::Late)
                }
                Err(e) => Err(failed(format!("reading the response: {}", short(&e)))),
            };
        }
    }

    fn late(&self, waiting: &str) -> Error {
        failed(format!(
            "timed out after {}s waiting for {waiting}",
            self.timeout
        ))
        .with_reason("timeout")
    }
}

fn short(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::ConnectionReset => "connection reset".into(),
        io::ErrorKind::ConnectionAborted => "connection aborted".into(),
        _ => {
            let text = error.to_string();
            text.split(" (os error").next().unwrap_or(&text).to_owned()
        }
    }
}

#[derive(Debug)]
struct Response {
    code: u16,
    reason: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    notes: Vec<String>,
    truncated: bool,
}

impl Response {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Status line and headers; `conn.buf` keeps what follows them.
type Head = (u16, String, Vec<(String, String)>);

fn read_head<R: Read>(conn: &mut Conn<R>) -> Result<Head> {
    let end = loop {
        if let Some(end) = find(&conn.buf, b"\r\n\r\n") {
            break end;
        }
        if conn.buf.len() > MAX_HEAD {
            return Err(failed("response headers are larger than 64 KiB"));
        }
        match conn.fill()? {
            Fill::More => {}
            Fill::Late => return Err(conn.late("the response headers")),
            Fill::Eof if conn.buf.is_empty() => {
                return Err(failed(
                    "the server closed the connection without a response",
                ));
            }
            Fill::Eof => return Err(failed("the response ended inside its headers")),
        }
    };
    let head = String::from_utf8_lossy(&conn.buf[..end]).into_owned();
    conn.buf.drain(..end + 4);
    let mut lines = head.split("\r\n");
    let status = lines.next().unwrap_or_default();
    let mut parts = status.splitn(3, ' ');
    let version = parts.next().unwrap_or_default();
    let code = parts.next().and_then(|c| c.parse::<u16>().ok());
    let (true, Some(code)) = (version.starts_with("HTTP/"), code) else {
        let shown: String = status.chars().take(60).collect();
        return Err(failed(format!("not an HTTP response: {shown:?}")));
    };
    let reason = parts.next().unwrap_or_default().trim().to_owned();
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_owned(), value.trim().to_owned()))
        .collect();
    Ok((code, reason, headers))
}

/// Reads until the buffer holds `want` bytes. Returns false if the answer ends first.
fn read_to<R: Read>(conn: &mut Conn<R>, want: usize, notes: &mut Vec<String>) -> Result<bool> {
    while conn.buf.len() < want {
        match conn.fill()? {
            Fill::More => {}
            Fill::Eof => return Ok(false),
            Fill::Late => {
                notes.push(format!(
                    "body still arriving after {}s; showing what came",
                    conn.timeout
                ));
                return Ok(false);
            }
        }
    }
    Ok(true)
}

fn read_line<R: Read>(conn: &mut Conn<R>, notes: &mut Vec<String>) -> Result<Option<String>> {
    loop {
        if let Some(end) = find(&conn.buf, b"\r\n") {
            let line = String::from_utf8_lossy(&conn.buf[..end]).into_owned();
            conn.buf.drain(..end + 2);
            return Ok(Some(line));
        }
        let want = conn.buf.len() + 1;
        if want > MAX_HEAD || !read_to(conn, want, notes)? {
            return Ok(None);
        }
    }
}

fn read_chunked<R: Read>(conn: &mut Conn<R>, notes: &mut Vec<String>) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let Some(line) = read_line(conn, notes)? else {
            if notes.is_empty() {
                notes.push("chunked body cut off before its last chunk".into());
            }
            return Ok(body);
        };
        let size = line.split(';').next().unwrap_or_default().trim();
        let Ok(size) = usize::from_str_radix(size, 16) else {
            notes.push(format!("invalid chunk size {size:?}; body cut there"));
            return Ok(body);
        };
        if size == 0 {
            // Trailers end with an empty line; a server may also just close.
            while let Some(line) = read_line(conn, notes)? {
                if line.is_empty() {
                    break;
                }
            }
            return Ok(body);
        }
        let room = MAX_BODY.saturating_sub(body.len());
        if size > room {
            // Never buffer a whole oversized chunk. A zero-sized terminator
            // after exactly MAX_BODY bytes is handled above.
            read_to(conn, room, notes)?;
            body.extend_from_slice(&conn.buf[..room.min(conn.buf.len())]);
            notes.push("body larger than 8 MiB; showing the first 8 MiB".into());
            return Ok(body);
        }
        if !read_to(conn, size + 2, notes)? {
            let got = conn.buf.len().min(size).min(room);
            body.extend(conn.buf.drain(..got));
            if notes.is_empty() {
                notes.push("chunked body cut off inside a chunk".into());
            }
            return Ok(body);
        }
        body.extend_from_slice(&conn.buf[..size]);
        conn.buf.drain(..size + 2);
    }
}

fn read_response<R: Read>(conn: &mut Conn<R>, method: &str) -> Result<Response> {
    let (mut code, mut reason, mut headers) = read_head(conn)?;
    // 100 Continue and other interim answers come before the real one.
    while (100..200).contains(&code) && code != 101 {
        (code, reason, headers) = read_head(conn)?;
    }
    let mut response = Response {
        code,
        reason,
        headers,
        body: Vec::new(),
        notes: Vec::new(),
        truncated: false,
    };
    if method == "HEAD" || code < 200 || code == 204 || code == 304 {
        return Ok(response);
    }
    let chunked = response
        .header("transfer-encoding")
        .and_then(|te| te.rsplit(',').next())
        .is_some_and(|last| last.trim().eq_ignore_ascii_case("chunked"));
    let notes = &mut Vec::new();
    if chunked {
        response.body = read_chunked(conn, notes)?;
        response.notes = std::mem::take(notes);
        response.truncated = !response.notes.is_empty();
        return Ok(response);
    }
    let length = response
        .header("content-length")
        .map(|n| n.trim().parse::<usize>());
    match length {
        Some(Ok(length)) => {
            let want = length.min(MAX_BODY);
            if !read_to(conn, want, notes)? && notes.is_empty() {
                notes.push(format!(
                    "body cut off: got {} of {}",
                    conn.buf.len(),
                    crate::search::plural(length, "byte")
                ));
            }
            conn.buf.truncate(want);
            if length > MAX_BODY {
                notes.push(format!("body is {length} bytes; showing the first 8 MiB"));
            }
        }
        Some(Err(_)) => {
            return Err(failed(format!(
                "invalid Content-Length: {:?}",
                response.header("content-length").unwrap_or_default()
            )));
        }
        // No length: the body ends when the server closes the connection.
        None => {
            if read_to(conn, MAX_BODY + 1, notes)? {
                notes.push("body larger than 8 MiB; showing the first 8 MiB".into());
            }
            conn.buf.truncate(MAX_BODY);
        }
    }
    response.body = std::mem::take(&mut conn.buf);
    response.notes = std::mem::take(notes);
    response.truncated = !response.notes.is_empty();
    Ok(response)
}

fn is_json_type(kind: &str) -> bool {
    let kind = kind.split(';').next().unwrap_or_default().trim();
    kind.eq_ignore_ascii_case("application/json") || kind.to_ascii_lowercase().ends_with("+json")
}

fn clip_chars(text: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn json_scalar_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn json_array_elem_shape(items: &[Value], depth: usize) -> String {
    let sample: Vec<&Value> = items.iter().take(32).collect();
    if sample.iter().all(|v| v.is_object()) {
        const MAX_KEYS: usize = 8;
        let mut keys: Vec<String> = Vec::new();
        let mut key_kinds: Vec<Vec<&'static str>> = Vec::new();
        let mut seen = std::collections::HashSet::<&str>::new();
        let mut extra = 0usize;
        for item in &sample {
            if let Value::Object(map) = item {
                for (k, v) in map {
                    let kind = json_scalar_kind(v);
                    if let Some(pos) = keys.iter().position(|existing| existing == k) {
                        if !key_kinds[pos].contains(&kind) {
                            key_kinds[pos].push(kind);
                        }
                    } else if seen.insert(k.as_str()) {
                        if keys.len() < MAX_KEYS {
                            keys.push(k.clone());
                            key_kinds.push(vec![kind]);
                        } else {
                            extra += 1;
                        }
                    }
                }
            }
        }
        if keys.is_empty() {
            return "object{}".into();
        }
        let mut fields = Vec::with_capacity(keys.len());
        for (idx, key) in keys.iter().enumerate() {
            let ty = if key_kinds[idx].len() == 1 {
                let first_val = sample
                    .iter()
                    .find_map(|item| item.as_object().and_then(|m| m.get(key)));
                match first_val {
                    Some(v) if depth < 2 => json_value_shape(v, depth),
                    _ => key_kinds[idx][0].to_owned(),
                }
            } else {
                key_kinds[idx].join("|")
            };
            fields.push(format!("{}: {}", clip_chars(key, 24), clip_chars(&ty, 36)));
        }
        if extra > 0 {
            fields.push(format!("... (+{extra})"));
        }
        return format!("{{{}}}", fields.join(", "));
    }
    let mut kinds: Vec<&'static str> = Vec::new();
    for item in sample {
        let kind = json_scalar_kind(item);
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    kinds.join("|")
}

fn json_value_shape(value: &Value, depth: usize) -> String {
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {
            json_scalar_kind(value).to_owned()
        }
        Value::Array(items) => {
            if items.is_empty() {
                "array[0]".into()
            } else if depth < 2 {
                format!(
                    "array[{}] of {}",
                    items.len(),
                    json_array_elem_shape(items, depth + 1)
                )
            } else {
                format!("array[{}]", items.len())
            }
        }
        Value::Object(map) => {
            if map.is_empty() {
                "object{}".into()
            } else if depth < 2 {
                const MAX_INLINE_KEYS: usize = 6;
                let mut fields = Vec::new();
                let mut len = 2usize;
                for (k, v) in map.iter().take(MAX_INLINE_KEYS) {
                    let field = format!(
                        "{}: {}",
                        clip_chars(k, 24),
                        clip_chars(&json_value_shape(v, depth + 1), 36)
                    );
                    if !fields.is_empty() && len + 2 + field.chars().count() > 100 {
                        break;
                    }
                    len += field.chars().count() + if fields.is_empty() { 0 } else { 2 };
                    fields.push(field);
                }
                let omitted = map.len().saturating_sub(fields.len());
                if omitted > 0 {
                    fields.push(format!("... (+{omitted})"));
                }
                format!("{{{}}}", fields.join(", "))
            } else {
                format!(
                    "object({} {})",
                    map.len(),
                    if map.len() == 1 { "key" } else { "keys" }
                )
            }
        }
    }
}

fn compact_sample_value(value: &Value, depth: usize) -> Value {
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) => value.clone(),
        Value::String(s) => Value::String(clip_chars(s, 48)),
        Value::Array(items) => {
            if depth >= 2 {
                Value::String(format!("[{} items]", items.len()))
            } else {
                let mut out: Vec<Value> = items
                    .iter()
                    .take(3)
                    .map(|item| compact_sample_value(item, depth + 1))
                    .collect();
                if items.len() > 3 {
                    out.push(Value::String(format!("... (+{} more)", items.len() - 3)));
                }
                Value::Array(out)
            }
        }
        Value::Object(map) => {
            if depth >= 2 {
                Value::String(format!("{{{} keys}}", map.len()))
            } else {
                let mut out = serde_json::Map::new();
                for (k, v) in map.iter().take(6) {
                    out.insert(clip_chars(k, 32), compact_sample_value(v, depth + 1));
                }
                if map.len() > 6 {
                    out.insert(
                        "...".into(),
                        Value::String(format!("+{} more keys", map.len() - 6)),
                    );
                }
                Value::Object(out)
            }
        }
    }
}

fn compact_sample(value: &Value, max_chars: usize) -> String {
    let preview = compact_sample_value(value, 0);
    let serialized = serde_json::to_string(&preview).unwrap_or_default();
    clip_chars(&serialized, max_chars)
}

fn push_bounded_line(
    lines: &mut Vec<String>,
    used: &mut usize,
    budget: usize,
    line: String,
) -> bool {
    let extra = usize::from(!lines.is_empty());
    let cost = line.chars().count();
    if *used + extra + cost > budget {
        return false;
    }
    *used += extra + cost;
    lines.push(line);
    true
}

/// A top-level number or flag as it is, and in an error answer also a short text, there or in an
/// object such as `error`: it says what went wrong. Anything else as its type.
fn json_field(value: &Value, error: bool) -> String {
    const TEXT_CHARS: usize = 200;
    match value {
        Value::Object(map) if error && !map.is_empty() && map.len() <= 8 => {
            let field = |(key, value): (&String, &Value)| {
                let value = match value {
                    Value::Object(_) => json_field(value, false),
                    _ => json_field(value, true),
                };
                format!("{}: {value}", clip_chars(key, 48))
            };
            let fields: Vec<String> = map.iter().map(field).collect();
            clip_chars(&format!("{{ {} }}", fields.join(", ")), 2 * TEXT_CHARS)
        }
        Value::Bool(_) | Value::Number(_) => value.to_string(),
        Value::String(text) if error && text != REDACTED && !may_hold_secret(text) => {
            clip_chars(&value.to_string(), TEXT_CHARS)
        }
        _ => clip_chars(&json_value_shape(value, 0), 120),
    }
}

/// Builds a strictly bounded structural summary for a large, ALREADY-REDACTED JSON value.
fn summarize_json(value: &Value, error: bool, hint: Option<&str>) -> String {
    let hint_cost = hint.map_or(0, |h| h.chars().count() + 1);
    let body_budget = MAX_JSON_SUMMARY_CHARS.saturating_sub(hint_cost);
    let mut lines: Vec<String> = Vec::new();
    let mut used = 0usize;
    match value {
        Value::Object(map) => {
            let header = format!(
                "json shape: object ({} {})",
                map.len(),
                if map.len() == 1 { "key" } else { "keys" }
            );
            push_bounded_line(
                &mut lines,
                &mut used,
                body_budget,
                clip_chars(&header, body_budget),
            );
            const MAX_PREVIEW_KEYS: usize = 16;
            let mut shown = 0usize;
            for (idx, (key, val)) in map.iter().enumerate().take(MAX_PREVIEW_KEYS) {
                let line = format!("  {}: {}", clip_chars(key, 48), json_field(val, error));
                let more_after = idx + 1 < map.len();
                let reserve = if more_after { 32 } else { 0 };
                if used + 1 + line.chars().count() + reserve > body_budget {
                    break;
                }
                push_bounded_line(&mut lines, &mut used, body_budget, line);
                shown += 1;
            }
            let omitted = map.len().saturating_sub(shown);
            if omitted > 0 {
                let _ = push_bounded_line(
                    &mut lines,
                    &mut used,
                    body_budget,
                    format!(
                        "  ... (+{omitted} more {})",
                        if omitted == 1 { "key" } else { "keys" }
                    ),
                );
            }
        }
        Value::Array(items) => {
            let header = if items.is_empty() {
                "json shape: array[0]".to_owned()
            } else {
                format!(
                    "json shape: array[{}] of {}",
                    items.len(),
                    json_array_elem_shape(items, 1)
                )
            };
            push_bounded_line(
                &mut lines,
                &mut used,
                body_budget,
                clip_chars(&header, body_budget.min(200)),
            );
            for (idx, item) in items.iter().take(2).enumerate() {
                let remaining = body_budget.saturating_sub(used + 1);
                if remaining < 24 {
                    break;
                }
                let sample_cap = remaining.saturating_sub(14).min(240);
                let line = format!("  sample[{idx}]: {}", compact_sample(item, sample_cap));
                if !push_bounded_line(&mut lines, &mut used, body_budget, line) {
                    break;
                }
            }
        }
        _ => {
            push_bounded_line(
                &mut lines,
                &mut used,
                body_budget,
                clip_chars(
                    &format!("json shape: {}", json_scalar_kind(value)),
                    body_budget,
                ),
            );
            let remaining = body_budget.saturating_sub(used + 1);
            if remaining >= 20 {
                let sample_cap = remaining.saturating_sub(10).min(240);
                let _ = push_bounded_line(
                    &mut lines,
                    &mut used,
                    body_budget,
                    format!("  sample: {}", compact_sample(value, sample_cap)),
                );
            }
        }
    }
    let mut out = clip_chars(&lines.join("\n"), body_budget);
    if let Some(hint) = hint {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(hint);
    }
    out
}

/// Saves the redacted capture and returns its path on success.
type Keep = fn(&str, &str) -> Option<std::path::PathBuf>;

fn render(
    response: &Response,
    elapsed: Duration,
    all_headers: bool,
    whole: bool,
    keep: Option<Keep>,
) -> Body {
    let reason = if response.reason.is_empty() {
        String::new()
    } else {
        format!(" {}", response.reason)
    };
    let size = response.body.len();
    let unit = if size == 1 { "byte" } else { "bytes" };
    let mut lines = vec![format!(
        "HTTP {}{reason} · {} ms · {size} {unit}",
        response.code,
        elapsed.as_millis()
    )];
    for (name, value) in &response.headers {
        let lower = name.to_ascii_lowercase();
        if all_headers || KEY_HEADERS.contains(&lower.as_str()) {
            lines.push(format!("{lower}: {}", redact_header(name, value)));
        }
    }
    let kind = response.header("content-type").unwrap_or_default();
    let mut text = None;
    let mut json_value = None;
    let mut json = false;
    let mut binary = false;
    let mut partial = response.truncated;
    if !response.body.is_empty() {
        let utf8 = std::str::from_utf8(&response.body)
            .ok()
            .filter(|text| !text.contains('\0'));
        let looks_json = utf8.is_some_and(|t| {
            let t = t.trim_start_matches(['\u{feff}', ' ', '\r', '\t', '\n']);
            // Keep bracketed log prefixes such as [INFO] readable.
            t.starts_with('{')
                || t.strip_prefix('[').is_some_and(|rest| {
                    rest.trim_start()
                        .starts_with(['{', '[', ']', '"', '-', 't', 'f', 'n'])
                        || rest.trim_start().starts_with(|c: char| c.is_ascii_digit())
                        || rest.contains('{')
                })
        });
        if is_json_type(kind) || looks_json {
            match serde_json::from_slice::<Value>(&response.body) {
                Ok(mut value) => {
                    redact_json(&mut value);
                    text = Some(serde_json::to_string_pretty(&value).unwrap_or_default());
                    json_value = Some(value);
                    json = true;
                }
                Err(_) => {
                    // A truncated object may contain *any* secret, even an array or
                    // a broken escape. Never fall back to printing its raw bytes.
                    // For NDJSON, retain only complete top-level records.
                    let mut records = String::new();
                    let stream =
                        serde_json::Deserializer::from_slice(&response.body).into_iter::<Value>();
                    for record in stream {
                        let Ok(mut value @ (Value::Object(_) | Value::Array(_))) = record else {
                            partial = true;
                            break;
                        };
                        redact_json(&mut value);
                        if !records.is_empty() {
                            records.push('\n');
                        }
                        records.push_str(&value.to_string());
                    }
                    if records.is_empty() {
                        lines.push("note: body is not valid JSON; content withheld".into());
                    } else if partial {
                        lines.push("note: incomplete JSON records withheld".into());
                    }
                    text = Some(records);
                }
            }
        }
        if text.is_none() {
            text = Some(match utf8 {
                Some(body) => redact_text(body.trim_end_matches(['\r', '\n'])),
                None => {
                    binary = true;
                    format!(
                        "[binary body: {size} {unit}{}]",
                        if kind.is_empty() {
                            String::new()
                        } else {
                            format!(", {kind}")
                        }
                    )
                }
            });
        }
    }
    lines.extend(response.notes.iter().map(|note| format!("note: {note}")));
    let text = text.map(|text| text.replace("\r\n", "\n"));
    // Text only, as shown (secrets redacted): a binary body is shown as its size and type.
    let kept = match (&text, keep) {
        (Some(text), Some(keep)) if !binary && text.len() > KEEP_ABOVE => {
            keep(text, if json { ".json" } else { ".log" })
        }
        _ => None,
    };
    let mut summary = format!("HTTP {}", response.code);
    let kept_display = kept.as_ref().map(|path| crate::files::display(path));
    if let Some(path) = &kept_display {
        let label = if partial { "partial body" } else { "full body" };
        lines.push(format!("note: {label} saved: {path}"));
        summary.push_str(&format!(" · {label}: {path}"));
    }
    if let (Some(value), Some(raw_text)) = (&json_value, &text) {
        if !whole && raw_text.len() > KEEP_ABOVE {
            let hint = kept_display.as_ref().map(|path| {
                let label = if partial { "partial body" } else { "full body" };
                let cli_path = if path.chars().any(char::is_whitespace) {
                    format!("\"{path}\"")
                } else {
                    path.clone()
                };
                let query = match value {
                    Value::Object(_) => " --keys",
                    Value::Array(_) => " '[0]'",
                    _ => "",
                };
                format!("{label}: {path} · bykit json {cli_path}{query}")
            });
            lines.push(String::new());
            lines.push(summarize_json(value, response.code >= 400, hint.as_deref()));
            if kept_display.is_none() {
                lines.push(String::new());
                lines.push(raw_text.clone());
            }
        } else {
            lines.push(String::new());
            lines.push(raw_text.clone());
        }
    } else if let Some(text) = text {
        lines.push(String::new());
        lines.push(text);
    }
    let mut body = Body::text(lines.join("\n"));
    body.summary = Some(summary);
    body
}

fn set_read_timeout(stream: &TcpStream, limit: Option<Duration>) -> io::Result<()> {
    stream.set_read_timeout(limit)
}

pub fn run(request: &Request) -> Result<Body> {
    let sent = build(request)?;
    let timeout = Duration::from_secs_f64(request.timeout.min(86_400.0));
    let start = Instant::now();
    let deadline = start + timeout;
    let authority = sent.url.authority();
    let mut stream = wait::connect_any(sent.url.addresses(), timeout).map_err(|e| {
        let error = failed(format!("cannot connect to {authority}: {e}"));
        if e == "timed out" {
            error.with_reason("timeout")
        } else {
            error
        }
    })?;
    stream.set_write_timeout(Some(
        deadline
            .saturating_duration_since(Instant::now())
            .max(Duration::from_millis(1)),
    ))?;
    if let Err(e) = stream.write_all(&sent.bytes) {
        // A server may answer (413, 401, …) and close before reading the whole body.
        if !matches!(
            e.kind(),
            io::ErrorKind::ConnectionReset
                | io::ErrorKind::ConnectionAborted
                | io::ErrorKind::BrokenPipe
        ) {
            return Err(failed(format!("sending the request: {}", short(&e))));
        }
    }
    let mut conn = Conn {
        stream,
        buf: Vec::new(),
        deadline,
        timeout: request.timeout,
        set_timeout: set_read_timeout,
    };
    let response = read_response(&mut conn, &sent.method)?;
    Ok(render(
        &response,
        start.elapsed(),
        request.all_headers,
        request.whole,
        Some(crate::process::keep_body),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request<'a>(target: &'a [String], headers: &'a [String]) -> Request<'a> {
        Request {
            target,
            json_body: None,
            body: None,
            headers,
            timeout: 10.0,
            all_headers: false,
            paged: false,
            whole: false,
        }
    }

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    fn answer(raw: &[u8], method: &str) -> Response {
        let mut conn = Conn {
            stream: io::Cursor::new(raw.to_vec()),
            buf: Vec::new(),
            deadline: Instant::now() + Duration::from_secs(5),
            timeout: 5.0,
            set_timeout: |_, _| Ok(()),
        };
        read_response(&mut conn, method).unwrap()
    }

    #[test]
    fn loopback_hosts_are_allowed() {
        for (text, host, port, target) in [
            (
                "http://127.0.0.1:5173/api?q=1#top",
                "127.0.0.1",
                5173,
                "/api?q=1",
            ),
            ("http://localhost/", "localhost", 80, "/"),
            ("http://LOCALHOST:8080", "LOCALHOST", 8080, "/"),
            ("http://[::1]:3000/a b", "::1", 3000, "/a%20b"),
            ("localhost:9000/x", "localhost", 9000, "/x"),
            (":4000/health", "127.0.0.1", 4000, "/health"),
            ("http://127.0.0.2:1/", "127.0.0.2", 1, "/"),
        ] {
            let url = parse_url(text).unwrap_or_else(|e| panic!("{text}: {}", e.message));
            assert_eq!(
                (url.host.as_str(), url.port, url.target.as_str()),
                (host, port, target)
            );
        }
    }

    #[test]
    fn other_hosts_and_schemes_are_refused() {
        for text in [
            "http://example.com/",
            "http://10.0.0.1:80/",
            "http://192.168.1.2/",
            "http://localhost.evil.com/",
            "http://127.0.0.1@evil.com/",
            "http://[::ffff:8.8.8.8]/",
            "http://0.0.0.0:80/",
        ] {
            let error = parse_url(text).unwrap_err();
            assert_eq!(error.code, 2, "{text}");
            assert!(
                error.message.contains("refusing non-loopback host"),
                "{text}: {}",
                error.message
            );
        }
        let error = parse_url("https://127.0.0.1/").unwrap_err();
        assert_eq!(error.code, 2);
        assert!(error.message.contains("https:// is not supported"));
        assert_eq!(parse_url("ftp://127.0.0.1/").unwrap_err().code, 2);
        assert!(parse_url("http://127.0.0.1/\r\nX: 1")
            .unwrap_err()
            .message
            .contains("control"));
    }

    #[test]
    fn requests_have_defaults_and_user_headers() {
        let target = strings(&["post", "http://u:p%40ss@127.0.0.1:81/x"]);
        let headers = strings(&["X-Trace: 1", "accept: application/json"]);
        let mut req = request(&target, &headers);
        req.json_body = Some(r#"{"a":1}"#);
        let sent = build(&req).unwrap();
        let text = String::from_utf8(sent.bytes).unwrap();
        assert!(
            text.starts_with("POST /x HTTP/1.1\r\nHost: 127.0.0.1:81\r\n"),
            "{text}"
        );
        assert!(
            text.contains("Content-Type: application/json\r\n"),
            "{text}"
        );
        assert!(text.contains("Content-Length: 7\r\n"), "{text}");
        assert!(text.contains("accept: application/json\r\n"), "{text}");
        assert!(!text.contains("Accept: */*"), "{text}");
        let basic = data_encoding::BASE64.encode(b"u:p@ss");
        assert!(
            text.contains(&format!("Authorization: Basic {basic}\r\n")),
            "{text}"
        );
        assert!(
            text.ends_with("Connection: close\r\n\r\n{\"a\":1}"),
            "{text}"
        );
    }

    #[test]
    fn a_body_defaults_to_post_and_bad_input_exits_2() {
        let target = strings(&["http://127.0.0.1:81/"]);
        let mut req = request(&target, &[]);
        req.body = Some("hi");
        assert_eq!(build(&req).unwrap().method, "POST");
        req.body = None;
        req.json_body = Some("{nope");
        assert!(build(&req).unwrap_err().message.contains("not valid JSON"));
        for header in ["NoColon", "Bad Name: x", "Content-Length: 3"] {
            let headers = strings(&[header]);
            assert_eq!(
                build(&request(&target, &headers)).unwrap_err().code,
                2,
                "{header}"
            );
        }
        let mut req = request(&target, &[]);
        req.timeout = 0.0;
        assert_eq!(build(&req).unwrap_err().code, 2);
        let target = strings(&["DELETE", "http://127.0.0.1:81/"]);
        let mut req = request(&target, &[]);
        req.paged = true;
        assert!(build(&req).unwrap_err().message.contains("--page sends"));
        let swapped = strings(&["http://127.0.0.1:81/", "GET"]);
        assert!(build(&request(&swapped, &[]))
            .unwrap_err()
            .message
            .contains("METHOD comes before URL"));
    }

    #[test]
    fn texts_lose_every_form_of_a_login_and_keep_their_words() {
        for (text, shown) in [
            (
                "no http://h1,http://u:S9@h2 up",
                "no http://h1,http://[redacted]@h2 up",
            ),
            (
                "at http://a/login?next=http://u:S9@h2/x",
                "at http://a/login?next=http://[redacted]@h2/x",
            ),
            ("postgres://app:S9?a/b@db/x", "postgres://[redacted]@db/x"),
            ("//app:S9@h/x", "//[redacted]@h/x"),
            ("https://key9@h/x", "https://[redacted]@h/x"),
            (
                "http://h/cb#access_token=S9&a=1",
                "http://h/cb#access_token=[redacted]&a=1",
            ),
            (
                "http://h/?api%5Fkey=S9&sig=S9&b=2",
                "http://h/?api%5Fkey=[redacted]&sig=[redacted]&b=2",
            ),
        ] {
            assert_eq!(redact_text(text), shown);
        }
        for text in [
            "http://localhost:4873/@scope/pkg is missing",
            "https://registry.npmjs.org/@scope/pkg?a=1#readme",
            "http://[::1]:80/a@b",
            "//@ts-ignore",
            "see //host/share or mail a@b.c",
            "Token signature verification failed",
            "Bearer authentication required",
        ] {
            assert_eq!(redact_text(text), text);
        }
        for text in ["Password=x;", "key sk-live-FakeKey9zz", "token: abc"] {
            assert!(may_hold_secret(text), "{text}");
        }
        for text in [
            "duplicate key value violates unique constraint \"users_email_key\"",
            "order 123e4567-e89b-12d3-a456-426614174000 is missing",
            "column \"a\" of relation \"b\" does not exist",
        ] {
            assert!(!may_hold_secret(text), "{text}");
        }
    }

    #[test]
    fn secrets_are_redacted() {
        assert_eq!(
            redact_text("login at https://bob:S3@h/x?access_token=S4&page=2, or http://h/y"),
            "login at https://[redacted]@h/x?access_token=[redacted]&page=2, or http://h/y"
        );
        assert_eq!(
            redact_header("Set-Cookie", "sid=abc123; Path=/; HttpOnly"),
            "sid=[redacted]; Path=/; HttpOnly"
        );
        assert_eq!(
            redact_header("Cookie", "a=1; b=2"),
            "a=[redacted]; b=[redacted]"
        );
        assert_eq!(
            redact_header("Authorization", "Bearer abc.def"),
            "Bearer [redacted]"
        );
        assert_eq!(redact_header("X-Api-Key", "k123"), "[redacted]");
        assert_eq!(redact_header("X-Auth-Token", "k123"), "[redacted]");
        assert_eq!(redact_header("Content-Type", "text/plain"), "text/plain");
        assert_eq!(
            redact_header(
                "Location",
                "http://u:pw@127.0.0.1/cb?code=1&access_token=xyz"
            ),
            "http://[redacted]@127.0.0.1/cb?code=1&access_token=[redacted]"
        );
        assert_eq!(
            redact_text("use Bearer abcdefghijkl now"),
            "use Bearer [redacted] now"
        );
        assert_eq!(
            redact_text("jwt eyJhbGciOiJ.eyJzdWIiOiIx.c2lnbmF0dXJl end"),
            "jwt [redacted] end"
        );
        let mut value: Value = serde_json::from_str(
            r#"{"user":"ann","access_token":"t","nested":{"password":"p","apiKey":1},"list":[{"sessionId":"s"}],"author":"x"}"#,
        )
        .unwrap();
        redact_json(&mut value);
        assert_eq!(
            value.to_string(),
            r#"{"user":"ann","access_token":"[redacted]","nested":{"password":"[redacted]","apiKey":"[redacted]"},"list":[{"sessionId":"[redacted]"}],"author":"x"}"#
        );
    }

    #[test]
    fn content_length_body() {
        let r = answer(
            b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhelloEXTRA",
            "GET",
        );
        assert_eq!((r.code, r.body.as_slice()), (200, &b"hello"[..]));
        assert!(r.notes.is_empty());
        let r = answer(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nhello", "GET");
        assert_eq!(r.body, b"hello");
        assert_eq!(r.notes, ["body cut off: got 5 of 9 bytes"]);
    }

    #[test]
    fn chunked_body() {
        let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4;x=1\r\nWiki\r\n5\r\npedia\r\n0\r\nX-T: 1\r\n\r\n";
        let r = answer(raw, "GET");
        assert_eq!(r.body, b"Wikipedia");
        assert!(r.notes.is_empty(), "{:?}", r.notes);
        let r = answer(
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nWi",
            "GET",
        );
        assert_eq!(r.body, b"Wi");
        assert_eq!(r.notes, ["chunked body cut off inside a chunk"]);
    }

    #[test]
    fn close_delimited_interim_and_empty_bodies() {
        let r = answer(b"HTTP/1.0 200 OK\r\n\r\nuntil close", "GET");
        assert_eq!(r.body, b"until close");
        let r = answer(
            b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 201 Created\r\nContent-Length: 2\r\n\r\nok",
            "POST",
        );
        assert_eq!(
            (r.code, r.reason.as_str(), r.body.as_slice()),
            (201, "Created", &b"ok"[..])
        );
        let r = answer(b"HTTP/1.1 204 No Content\r\n\r\nignored", "GET");
        assert!(r.body.is_empty());
        let r = answer(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n", "HEAD");
        assert!(r.body.is_empty() && r.notes.is_empty());
    }

    #[test]
    fn rendering_pretty_prints_json_and_lists_key_headers() {
        let r = answer(
            b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nX-Other: 1\r\nSet-Cookie: s=1; Path=/\r\nContent-Length: 27\r\n\r\n{\"a\":[1,2],\"token\":\"zzzzz\"}",
            "GET",
        );
        let body = render(&r, Duration::from_millis(12), false, false, None);
        assert_eq!(
            body.text,
            "HTTP 200 OK · 12 ms · 27 bytes\ncontent-type: application/json\nset-cookie: s=[redacted]; Path=/\n\n{\n  \"a\": [\n    1,\n    2\n  ],\n  \"token\": \"[redacted]\"\n}"
        );
        let all = render(&r, Duration::from_millis(12), true, false, None);
        assert!(all.text.contains("x-other: 1"));
        let r = answer(
            b"HTTP/1.1 200 OK\r\nContent-Type: image/png\r\n\r\n\x89PNG\0\xff",
            "GET",
        );
        assert!(render(&r, Duration::ZERO, false, false, None)
            .text
            .ends_with("\n\n[binary body: 6 bytes, image/png]"));
    }

    #[test]
    fn not_http_is_an_error() {
        let mut conn = Conn {
            stream: io::Cursor::new(b"SSH-2.0-OpenSSH\r\n\r\n".to_vec()),
            buf: Vec::new(),
            deadline: Instant::now() + Duration::from_secs(5),
            timeout: 5.0,
            set_timeout: |_, _| Ok(()),
        };
        let error = read_response(&mut conn, "GET").unwrap_err();
        assert!(
            error.message.starts_with("not an HTTP response"),
            "{}",
            error.message
        );
    }

    #[test]
    fn chunk_limit_requires_an_extra_byte_to_mark_partial() {
        let mut raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n800000\r\n".to_vec();
        raw.resize(raw.len() + MAX_BODY, b'x');
        raw.extend_from_slice(b"\r\n0\r\n\r\n");
        let complete = answer(&raw, "GET");
        assert_eq!(complete.body.len(), MAX_BODY);
        assert!(!complete.truncated);
        raw.truncate(raw.len() - 5);
        raw.extend_from_slice(b"1\r\ny\r\n0\r\n\r\n");
        let partial = answer(&raw, "GET");
        assert_eq!(partial.body.len(), MAX_BODY);
        assert!(partial.truncated);
    }

    #[test]
    fn bracketed_text_logs_are_readable() {
        let response = answer(b"HTTP/1.1 200 OK\r\n\r\n[INFO] connected", "GET");
        let body = render(&response, Duration::ZERO, false, false, None);
        assert!(body.text.contains("[INFO] connected"));
    }

    #[test]
    fn malformed_records_do_not_reach_output_or_storage() {
        for text in [
            r#"{"access_token":"dummy","other":"#,
            r#"{"pass\u0077ord":["dummy"],"other":"#,
            r#"{"apiKey":"dummy\"#,
            r#"{"session": {"field":"dummy"}}"#,
            r#"{"credentials":["dummy"]}"#,
            r#"{"nested":"{\"password\":\"dummy\"}"}"#,
            r#"log: {"auth":"dummy"}"#,
            r#"log: {"pass\u0077ord":"dummy"}"#,
            r#"{"password": dummy value}"#,
            r#"{'access_token':'dummy'}"#,
            r#"{"password":"dummy" junk"#,
        ] {
            let input = format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\n\r\n{text}");
            let response = answer(input.as_bytes(), "GET");
            let body = render(&response, Duration::ZERO, false, false, None);
            assert!(!body.text.contains("dummy"), "{}", body.text);
            assert!(body.text.contains("withheld") || body.text.contains(REDACTED));
        }
    }

    #[test]
    fn large_json_summary_is_bounded_and_redacted() {
        fn fake_keep(_text: &str, ext: &str) -> Option<std::path::PathBuf> {
            Some(std::path::PathBuf::from(format!("logs/http-kept-1{ext}")))
        }

        // Object root with many keys and secrets.
        let mut obj = serde_json::Map::new();
        obj.insert("access_token".into(), "super-secret-obj-token".into());
        for i in 0..80 {
            obj.insert(
                format!("field_{i:02}_with_a_long_descriptive_name"),
                Value::String(format!("Bearer tokenvalue{i:010} {}", "x".repeat(80))),
            );
        }
        let raw_obj = Value::Object(obj).to_string();
        assert!(raw_obj.len() > KEEP_ABOVE);
        let http = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{raw_obj}",
            raw_obj.len()
        );
        let body = render(
            &answer(http.as_bytes(), "GET"),
            Duration::ZERO,
            false,
            false,
            Some(fake_keep),
        );
        assert!(
            body.text.contains("json shape: object (81 keys)"),
            "{}",
            body.text
        );
        assert!(
            body.text
                .contains("bykit json logs/http-kept-1.json --keys"),
            "{}",
            body.text
        );
        assert!(
            !body.text.contains("super-secret-obj-token"),
            "{}",
            body.text
        );
        assert!(!body.text.contains("tokenvalue0000000000"), "{}", body.text);
        let shape_part = body.text.split("\n\n").nth(1).unwrap();
        assert!(
            shape_part.chars().count() <= MAX_JSON_SUMMARY_CHARS,
            "summary exceeded cap: {} chars\n{shape_part}",
            shape_part.chars().count()
        );

        // Array root with secrets inside elements.
        let items: Vec<Value> = (0..120)
            .map(|i| {
                serde_json::json!({
                    "id": i,
                    "name": format!("user-{i}"),
                    "password": format!("secret-pw-{i}"),
                    "note": format!("Bearer arrsecret{i:08}"),
                    "padding": "z".repeat(40),
                })
            })
            .collect();
        let raw_arr = Value::Array(items).to_string();
        assert!(raw_arr.len() > KEEP_ABOVE);
        let http = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{raw_arr}",
            raw_arr.len()
        );
        let body = render(
            &answer(http.as_bytes(), "GET"),
            Duration::ZERO,
            false,
            false,
            Some(fake_keep),
        );
        assert!(
            body.text.contains("json shape: array[120] of {"),
            "{}",
            body.text
        );
        assert!(body.text.contains("sample[0]:"), "{}", body.text);
        assert!(body.text.contains("sample[1]:"), "{}", body.text);
        assert!(body.text.contains("[redacted]"), "{}", body.text);
        assert!(!body.text.contains("secret-pw-0"), "{}", body.text);
        assert!(!body.text.contains("arrsecret00000000"), "{}", body.text);
        assert!(
            body.text.contains("bykit json logs/http-kept-1.json '[0]'"),
            "{}",
            body.text
        );
        let shape_part = body.text.split("\n\n").nth(1).unwrap();
        assert!(
            shape_part.chars().count() <= MAX_JSON_SUMMARY_CHARS,
            "summary exceeded cap: {} chars\n{shape_part}",
            shape_part.chars().count()
        );
    }
}
