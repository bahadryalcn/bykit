use crate::{failed, input, Result};
use std::{
    io::{self, Read, Write},
    net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs},
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

/// Time from the start of one round of checks to the next: 25 ms in the first second, when
/// a starting server is most likely to come up, then growing to 100 ms after 4 s, so a long
/// wait costs little.
fn poll(elapsed: Duration) -> Duration {
    (elapsed / 40).clamp(Duration::from_millis(25), Duration::from_millis(100))
}

/// Longest single lookup, connect or read attempt, so one slow target cannot stall the
/// others.
const ATTEMPT: Duration = Duration::from_secs(1);

/// How long one attempt may take now.
fn attempt(deadline: Instant) -> Duration {
    let left = deadline.saturating_duration_since(Instant::now());
    left.clamp(Duration::from_millis(50), ATTEMPT)
}

/// How long a connect to `addrs` may take now. Windows answers a refused loopback connect
/// only after ~2 s of SYN retries, while a listening one connects at once, so there a
/// loopback attempt is cut short (and counts as refused, see `connect_error`): 50 ms at
/// first, growing to 250 ms, which no busy machine should need.
fn connect_limit(addrs: &[SocketAddr], deadline: Instant, elapsed: Duration) -> Duration {
    let limit = attempt(deadline);
    if cfg!(windows) && addrs.iter().all(|addr| addr.ip().is_loopback()) {
        limit.min((elapsed / 10).clamp(Duration::from_millis(50), Duration::from_millis(250)))
    } else {
        limit
    }
}

type Resolve = fn(&str, u16) -> io::Result<Vec<SocketAddr>>;

fn system_resolve(host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
    Ok((host, port).to_socket_addrs()?.collect())
}

/// Looks up one target's host name on a thread of its own, because the system's lookup has
/// no time limit. Each lookup that takes too long keeps running, and later checks wait for
/// it instead of starting another, so a target never has more than one such thread. Nobody
/// joins the thread, and it ends with the process.
struct Lookup {
    resolve: Resolve,
    running: Option<mpsc::Receiver<io::Result<Vec<SocketAddr>>>>,
}

impl Lookup {
    fn addresses(
        &mut self,
        host: &str,
        port: u16,
        limit: Duration,
    ) -> std::result::Result<Vec<SocketAddr>, String> {
        if let Ok(ip) = host.parse::<IpAddr>() {
            return Ok(vec![(ip, port).into()]);
        }
        let running = self.running.take().unwrap_or_else(|| {
            let (send, receive) = mpsc::channel();
            let (resolve, host) = (self.resolve, host.to_owned());
            // Without a thread, `send` is dropped and the lookup counts as failed.
            let _ = std::thread::Builder::new().spawn(move || {
                let _ = send.send(resolve(&host, port));
            });
            receive
        });
        match running.recv_timeout(limit) {
            Ok(Ok(addresses)) if !addresses.is_empty() => Ok(addresses),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                self.running = Some(running);
                Err(format!("still resolving {host}"))
            }
            _ => Err(format!("cannot resolve {host}")),
        }
    }

    fn connect(
        &mut self,
        host: &str,
        port: u16,
        start: Instant,
        deadline: Instant,
    ) -> std::result::Result<TcpStream, String> {
        let addresses = self.addresses(host, port, attempt(deadline))?;
        let limit = connect_limit(&addresses, deadline, start.elapsed());
        connect_any(addresses, limit)
    }
}

enum Target {
    Port(u16),
    Http {
        url: String,
        host: String,
        port: u16,
        path: String,
    },
    Https {
        url: String,
        host: String,
        port: u16,
    },
    Path(PathBuf),
    Log {
        path: PathBuf,
        contains: String,
    },
    /// A file with a line that matches `regex`. The file is read on from where the last check
    /// stopped; a file that got shorter is read again from its start.
    Match {
        path: PathBuf,
        regex: regex::Regex,
        seen: std::cell::RefCell<Scan>,
    },
    /// Ready once the process ends. `started` names the process seen when waiting began, so a
    /// reused pid does not count as the same process; `None` means it was not running then.
    Pid {
        pid: u32,
        started: Option<u64>,
    },
}

/// How far `Target::Match` has read its file.
#[derive(Default)]
struct Scan {
    offset: u64,
    lines: usize,
    /// The last line read so far, which has no line break yet.
    partial: Vec<u8>,
}

/// Longest matched line shown in the ready message.
const MATCH_SHOWN: usize = 200;

/// Bound a tail even when the final line has no newline and keeps growing.
const TAIL_BYTES: u64 = 64 * 1024;

fn tail_text(path: &std::path::Path, count: usize) -> io::Result<String> {
    use std::io::{Seek, SeekFrom};
    let mut file = std::fs::File::open(path)?;
    let length = file.metadata()?.len();
    let offset = length.saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(offset.saturating_sub(1)))?;
    let starts_at_line = if offset == 0 {
        true
    } else {
        let mut before = [0];
        file.read_exact(&mut before)?;
        before[0] == b'\n'
    };
    let mut bytes = Vec::new();
    file.take(length - offset).read_to_end(&mut bytes)?;
    let tail = String::from_utf8_lossy(&bytes);
    let tail = if !starts_at_line {
        // The first record can start in the middle of a line.
        tail.split_once('\n').map_or(tail.as_ref(), |(_, rest)| {
            if rest.is_empty() {
                tail.as_ref()
            } else {
                rest
            }
        })
    } else {
        tail.as_ref()
    };
    let mut lines: Vec<_> = tail.lines().rev().take(count).collect();
    lines.reverse();
    let mut shown = Vec::new();
    for line in lines {
        let mut chars = line.chars();
        let mut prefix: String = chars.by_ref().take(MATCH_SHOWN).collect();
        if chars.next().is_some() {
            prefix.push('…');
        }
        shown.push(prefix);
    }
    let label = path.to_string_lossy().replace('\\', "/");
    let count = crate::search::plural(shown.len(), "line");
    let note = if offset > 0 {
        ", limited to final 64 KiB"
    } else {
        ""
    };
    Ok(if shown.is_empty() {
        format!("tail: {label} ({count}{note})")
    } else {
        format!("tail: {label} (last {count}{note})\n{}", shown.join("\n"))
    })
}

fn scan_for(
    path: &std::path::Path,
    regex: &regex::Regex,
    seen: &mut Scan,
) -> std::result::Result<Option<String>, String> {
    use std::io::{BufRead, Seek, SeekFrom};
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            *seen = Scan::default();
            return Err("missing".into());
        }
        Err(e) => return Err(short(&e)),
    };
    let len = file.metadata().map_err(|e| short(&e))?.len();
    if len < seen.offset {
        *seen = Scan::default();
    }
    let mut reader = io::BufReader::new(file);
    reader
        .seek(SeekFrom::Start(seen.offset))
        .map_err(|e| short(&e))?;
    let found = |line: &[u8], number: usize| {
        let text = String::from_utf8_lossy(line);
        let text = text.trim_end_matches(['\r', '\n']);
        regex.is_match(text).then(|| {
            let mut shown: String = text.trim().chars().take(MATCH_SHOWN).collect();
            if shown.len() < text.trim().len() {
                shown.push('…');
            }
            format!("line {number}: {shown}")
        })
    };
    let mut chunk = Vec::new();
    loop {
        chunk.clear();
        let read = reader
            .read_until(b'\n', &mut chunk)
            .map_err(|e| short(&e))?;
        if read == 0 {
            break;
        }
        seen.offset += read as u64;
        seen.partial.extend_from_slice(&chunk);
        if seen.partial.ends_with(b"\n") {
            seen.lines += 1;
            let line = std::mem::take(&mut seen.partial);
            if let Some(hit) = found(&line, seen.lines) {
                return Ok(Some(hit));
            }
        }
    }
    // A last line without its line break may already say what is awaited.
    if !seen.partial.is_empty() {
        if let Some(hit) = found(&seen.partial, seen.lines + 1) {
            return Ok(Some(hit));
        }
    }
    Err(if seen.offset == 0 {
        "empty".into()
    } else {
        "no matching line yet".into()
    })
}

impl Target {
    fn parse(text: &str) -> Result<Self> {
        let port_text = text.strip_prefix(':').unwrap_or(text);
        if !port_text.is_empty() && port_text.bytes().all(|b| b.is_ascii_digit()) {
            return match port_text.parse::<u16>() {
                Ok(port) if port > 0 => Ok(Self::Port(port)),
                _ => Err(input(format!("invalid port: {text} (1-65535)"))),
            };
        }
        let lower = text.to_ascii_lowercase();
        if lower.starts_with("http://") || lower.starts_with("https://") {
            // CR/LF would end the request line early and add headers of their own.
            if text.chars().any(char::is_control) {
                return Err(input(format!(
                    "invalid URL: {text:?} contains control characters"
                )));
            }
            let secure = lower.starts_with("https://");
            let rest = &text[if secure { 8 } else { 7 }..];
            let (authority, path) = match rest.find(['/', '?', '#']) {
                Some(i) => (&rest[..i], &rest[i..]),
                None => (rest, "/"),
            };
            let path = path.split('#').next().unwrap_or("/");
            let path = encode(&if path.starts_with('/') {
                path.to_owned()
            } else {
                format!("/{path}")
            });
            let authority = authority.rsplit('@').next().unwrap_or(authority);
            let default = if secure { 443 } else { 80 };
            let (host, port) = split_host_port(authority, default)
                .ok_or_else(|| input(format!("invalid URL: {text}")))?;
            return Ok(if secure {
                Self::Https {
                    url: text.to_owned(),
                    host,
                    port,
                }
            } else {
                Self::Http {
                    url: text.to_owned(),
                    host,
                    port,
                    path,
                }
            });
        }
        if let Some(number) = lower.strip_prefix("pid:") {
            let pid = number
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|pid| *pid > 0)
                .ok_or_else(|| input(format!("invalid pid: {text} (pid:N with N above 0)")))?;
            if pid == std::process::id() {
                return Err(input(format!("{text} is this bykit process")));
            }
            return Ok(Self::Pid {
                pid,
                started: crate::port::process_started(pid),
            });
        }
        if text.contains("://") {
            return Err(input(format!(
                "unsupported URL scheme: {text} (http://, https://, a port or a path)"
            )));
        }
        Ok(Self::Path(PathBuf::from(text)))
    }

    fn label(&self) -> String {
        match self {
            Self::Port(port) => format!("port {port}"),
            Self::Http { url, .. } | Self::Https { url, .. } => url.clone(),
            Self::Path(path) | Self::Log { path, .. } | Self::Match { path, .. } => {
                path.to_string_lossy().replace('\\', "/")
            }
            Self::Pid { pid, .. } => format!("pid {pid}"),
        }
    }

    /// Ok(detail) when ready (`detail` is e.g. the HTTP status), Err(short reason) otherwise.
    fn check(
        &self,
        lookup: &mut Lookup,
        start: Instant,
        deadline: Instant,
    ) -> std::result::Result<Option<String>, String> {
        match self {
            Self::Port(port) => {
                let addrs = vec![
                    ([127, 0, 0, 1], *port).into(),
                    (std::net::Ipv6Addr::LOCALHOST, *port).into(),
                ];
                let limit = connect_limit(&addrs, deadline, start.elapsed());
                connect_any(addrs, limit).map(|_| None)
            }
            Self::Https { host, port, .. } => {
                lookup.connect(host, *port, start, deadline).map(|_| None)
            }
            Self::Http {
                host, port, path, ..
            } => {
                let mut stream = lookup.connect(host, *port, start, deadline)?;
                let _ = stream.set_write_timeout(Some(attempt(deadline)));
                let host_header = if *port == 80 {
                    bracket(host)
                } else {
                    format!("{}:{port}", bracket(host))
                };
                let request = format!(
                    "GET {path} HTTP/1.1\r\nHost: {host_header}\r\nUser-Agent: bykit-wait\r\nAccept: */*\r\nConnection: close\r\n\r\n"
                );
                stream
                    .write_all(request.as_bytes())
                    .map_err(|e| short(&e))?;
                let mut head = Vec::new();
                let mut buf = [0u8; 512];
                while !head.contains(&b'\n') && head.len() < 4096 {
                    // A server that sends its status line byte by byte has no more time.
                    if !head.is_empty() && Instant::now() >= deadline {
                        return Err("no complete response".into());
                    }
                    let _ = stream.set_read_timeout(Some(attempt(deadline)));
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => head.extend_from_slice(&buf[..n]),
                        Err(e) if head.is_empty() => {
                            return Err(match e.kind() {
                                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => {
                                    "no response".into()
                                }
                                _ => short(&e),
                            })
                        }
                        // Never judge a part of the line: `HTTP/1.1 20` may become `HTTP/1.1 200`.
                        Err(_) => return Err("no complete response".into()),
                    }
                }
                if head.is_empty() {
                    return Err("closed without a response".into());
                }
                let line = String::from_utf8_lossy(&head);
                let line = line.lines().next().unwrap_or_default();
                let status = line
                    .strip_prefix("HTTP/")
                    .and_then(|rest| rest.split_whitespace().nth(1))
                    .and_then(|code| code.parse::<u16>().ok())
                    .ok_or_else(|| "not an HTTP response".to_owned())?;
                if status < 500 {
                    Ok(Some(status.to_string()))
                } else {
                    Err(format!("status {status}"))
                }
            }
            Self::Path(path) => {
                if path.exists() {
                    Ok(None)
                } else {
                    Err("missing".into())
                }
            }
            Self::Log { path, contains } => match std::fs::read(path) {
                Ok(bytes) => {
                    if String::from_utf8_lossy(&bytes).contains(contains.as_str()) {
                        Ok(Some("matched".into()))
                    } else {
                        Err("text not found yet".into())
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => Err("missing".into()),
                Err(e) => Err(short(&e)),
            },
            Self::Match { path, regex, seen } => scan_for(path, regex, &mut seen.borrow_mut()),
            Self::Pid { pid, started } => match started {
                None => Ok(Some("not running".into())),
                Some(first) if crate::port::process_started(*pid) == Some(*first) => {
                    Err("still running".into())
                }
                Some(_) => Ok(Some("exited".into())),
            },
        }
    }
}

pub(crate) fn split_host_port(authority: &str, default: u16) -> Option<(String, u16)> {
    let (host, port) = if let Some(rest) = authority.strip_prefix('[') {
        let end = rest.find(']')?;
        let after = &rest[end + 1..];
        let port = match after.strip_prefix(':') {
            Some(p) => Some(p),
            None if after.is_empty() => None,
            None => return None,
        };
        (rest[..end].to_owned(), port)
    } else {
        match authority.rsplit_once(':') {
            Some((host, port)) => (host.to_owned(), Some(port)),
            None => (authority.to_owned(), None),
        }
    };
    if host.is_empty() {
        return None;
    }
    let port = match port {
        None | Some("") => default,
        Some(p) => p.parse::<u16>().ok().filter(|p| *p > 0)?,
    };
    Some((host, port))
}

/// Percent-encodes every byte of a path and query outside the URL-safe set (unreserved,
/// sub-delims, `:@/?`); an existing `%XX` escape is kept, a lone `%` becomes `%25`.
pub(crate) fn encode(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = String::with_capacity(path.len());
    for (i, &byte) in bytes.iter().enumerate() {
        let escape = byte == b'%'
            && bytes.get(i + 1).is_some_and(u8::is_ascii_hexdigit)
            && bytes.get(i + 2).is_some_and(u8::is_ascii_hexdigit);
        if escape || byte.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@/?".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn bracket(host: &str) -> String {
    if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_owned()
    }
}

/// Connect to every address at once (localhost may listen on 127.0.0.1 or [::1] only);
/// the first connection wins, otherwise the first address's error is reported.
pub(crate) fn connect_any(
    addrs: Vec<SocketAddr>,
    limit: Duration,
) -> std::result::Result<TcpStream, String> {
    let attempt = move |addr: SocketAddr| {
        TcpStream::connect_timeout(&addr, limit).map_err(|e| connect_error(&e, addr))
    };
    if let [addr] = addrs[..] {
        return attempt(addr);
    }
    let (send, receive) = mpsc::channel();
    for (index, addr) in addrs.iter().copied().enumerate() {
        let send = send.clone();
        // A losing attempt ends by itself within `limit`; nobody waits for it.
        std::thread::spawn(move || {
            let _ = send.send((index, attempt(addr)));
        });
    }
    drop(send);
    let mut errors: Vec<Option<String>> = vec![None; addrs.len()];
    let give_up = Instant::now() + limit + Duration::from_millis(100);
    while let Ok((index, result)) =
        receive.recv_timeout(give_up.saturating_duration_since(Instant::now()))
    {
        match result {
            Ok(stream) => return Ok(stream),
            Err(e) => errors[index] = Some(e),
        }
    }
    Err(errors
        .into_iter()
        .flatten()
        .next()
        .unwrap_or_else(|| "timed out".into()))
}

fn connect_error(error: &std::io::Error, addr: SocketAddr) -> String {
    // Windows answers a refused loopback connect only after ~2 s of SYN retries, so an
    // attempt cut short on loopback means nothing is listening there.
    if cfg!(windows)
        && addr.ip().is_loopback()
        && matches!(
            error.kind(),
            std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
        )
    {
        return "connection refused".into();
    }
    short(error)
}

fn short(error: &std::io::Error) -> String {
    use std::io::ErrorKind::*;
    match error.kind() {
        ConnectionRefused => "connection refused".into(),
        ConnectionReset => "connection reset".into(),
        ConnectionAborted => "connection aborted".into(),
        TimedOut | WouldBlock => "timed out".into(),
        AddrNotAvailable => "address not available".into(),
        _ => {
            let text = error.to_string();
            // Drop the platform's " (os error N)" tail and keep the message short.
            let text = text.split(" (os error").next().unwrap_or(&text).trim();
            text.chars().take(80).collect()
        }
    }
}

fn seconds(duration: Duration) -> String {
    format!("{:.1}s", duration.as_secs_f64())
}

pub fn run(
    targets: &[String],
    log: Option<&std::path::Path>,
    contains: Option<&str>,
    pattern: Option<&str>,
    tail: Option<usize>,
    timeout: f64,
) -> Result<String> {
    if !timeout.is_finite() || timeout <= 0.0 || timeout > 1e9 {
        return Err(input("--timeout must be positive seconds"));
    }
    if tail.is_some_and(|count| !(1..=100).contains(&count)) {
        return Err(input("--tail must be between 1 and 100 lines"));
    }
    let mut parsed = targets
        .iter()
        .map(|t| Target::parse(t))
        .collect::<Result<Vec<_>>>()?;
    if let Some(pattern) = pattern {
        if pattern.is_empty() {
            return Err(input("--match must not be empty"));
        }
        let regex =
            regex::Regex::new(pattern).map_err(|e| input(format!("invalid --match regex: {e}")))?;
        let mut files = 0;
        for target in &mut parsed {
            if let Target::Path(path) = target {
                files += 1;
                *target = Target::Match {
                    path: std::mem::take(path),
                    regex: regex.clone(),
                    seen: Default::default(),
                };
            }
        }
        if files == 0 {
            return Err(input(
                "--match needs a file target, such as: bykit wait server.log --match \"Listening on\"",
            ));
        }
    }
    if let (Some(path), Some(text)) = (log, contains) {
        if text.is_empty() {
            return Err(input("--contains must not be empty"));
        }
        parsed.push(Target::Log {
            path: path.to_path_buf(),
            contains: text.to_owned(),
        });
    }
    run_targets(parsed, timeout, system_resolve, tail)
}

#[cfg(test)]
fn run_with(targets: &[String], timeout: f64, resolve: Resolve) -> Result<String> {
    if !timeout.is_finite() || timeout <= 0.0 || timeout > 1e9 {
        return Err(input("--timeout must be positive seconds"));
    }
    let parsed = targets
        .iter()
        .map(|t| Target::parse(t))
        .collect::<Result<Vec<_>>>()?;
    run_targets(parsed, timeout, resolve, None)
}

fn run_targets(
    parsed: Vec<Target>,
    timeout: f64,
    resolve: Resolve,
    tail: Option<usize>,
) -> Result<String> {
    if parsed.is_empty() {
        return Err(input(
            "wait needs at least one target: PORT, :PORT, http(s)://URL, pid:N, a file path, or --log FILE --contains TEXT",
        ));
    }
    let mut lookups: Vec<Lookup> = parsed
        .iter()
        .map(|_| Lookup {
            resolve,
            running: None,
        })
        .collect();
    let start = Instant::now();
    let deadline = start + Duration::from_secs_f64(timeout);
    // Per target: Ok((elapsed, detail)) once ready, Err(last reason) until then.
    let mut state: Vec<std::result::Result<(Duration, Option<String>), String>> =
        vec![Err("not checked".into()); parsed.len()];
    let mut evidence = vec![None; parsed.len()];
    let collect_tail = |target: &Target| match (target, tail) {
        (Target::Match { path, .. }, Some(count)) => Some(
            tail_text(path, count)
                .unwrap_or_else(|error| format!("tail: {} ({})", target.label(), short(&error))),
        ),
        _ => None,
    };
    loop {
        let round = Instant::now();
        for (index, ((target, lookup), slot)) in
            parsed.iter().zip(&mut lookups).zip(&mut state).enumerate()
        {
            if slot.is_ok() {
                continue;
            }
            *slot = target
                .check(lookup, start, deadline)
                .map(|detail| (start.elapsed(), detail));
            if slot.is_ok() {
                evidence[index] = collect_tail(target);
            }
        }
        if state.iter().all(|s| s.is_ok()) {
            break;
        }
        let now = Instant::now();
        if now >= deadline {
            let mut lines: Vec<String> = parsed
                .iter()
                .zip(&state)
                .filter_map(|(target, slot)| {
                    slot.as_ref().err().map(|reason| {
                        format!("not ready after {timeout}s: {} ({reason})", target.label())
                    })
                })
                .collect();
            lines.extend(
                parsed
                    .iter()
                    .zip(evidence)
                    .filter_map(|(target, captured)| captured.or_else(|| collect_tail(target))),
            );
            return Err(failed(lines.join("\n")));
        }
        // A round that took longer than the pause is followed by the next one at once.
        let next = (round + poll(round - start)).min(deadline);
        std::thread::sleep(next.saturating_duration_since(now));
    }
    Ok(parsed
        .iter()
        .zip(state)
        .zip(evidence)
        .map(|((target, slot), evidence)| {
            let (after, detail) = slot.expect("all ready");
            let ready = match detail {
                Some(status) => format!(
                    "ready: {} ({status}) after {}",
                    target.label(),
                    seconds(after)
                ),
                None => format!("ready: {} after {}", target.label(), seconds(after)),
            };
            match evidence {
                Some(evidence) => format!("{ready}\n{evidence}"),
                None => ready,
            }
        })
        .collect::<Vec<_>>()
        .join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        net::TcpListener,
        sync::atomic::{AtomicU16, AtomicUsize, Ordering::SeqCst},
    };

    #[test]
    fn polls_are_short_at_first_and_never_slower_than_100_ms() {
        let ms = Duration::from_millis;
        assert_eq!(poll(ms(0)), ms(25));
        assert_eq!(poll(ms(1000)), ms(25));
        assert_eq!(poll(ms(2000)), ms(50));
        assert_eq!(poll(ms(4000)), ms(100));
        assert_eq!(poll(Duration::from_secs(600)), ms(100));
    }

    #[test]
    fn only_a_loopback_connect_on_windows_is_cut_short() {
        let ms = Duration::from_millis;
        let deadline = Instant::now() + Duration::from_secs(30);
        let loopback: Vec<SocketAddr> = vec![
            ([127, 0, 0, 1], 80).into(),
            (std::net::Ipv6Addr::LOCALHOST, 80).into(),
        ];
        let remote: Vec<SocketAddr> = vec![([192, 0, 2, 1], 80).into()];
        let short = |elapsed| connect_limit(&loopback, deadline, elapsed);
        if cfg!(windows) {
            assert_eq!(short(ms(0)), ms(50));
            assert_eq!(short(ms(1000)), ms(100));
            assert_eq!(short(Duration::from_secs(20)), ms(250));
        } else {
            assert_eq!(short(ms(0)), ATTEMPT);
        }
        assert_eq!(connect_limit(&remote, deadline, ms(0)), ATTEMPT);
        // Never past the deadline's own limit.
        assert_eq!(connect_limit(&remote, Instant::now(), ms(0)), ms(50));
    }

    #[test]
    fn a_stuck_lookup_keeps_the_deadline_and_one_thread() {
        static STARTED: AtomicUsize = AtomicUsize::new(0);
        fn stuck(_: &str, _: u16) -> io::Result<Vec<SocketAddr>> {
            STARTED.fetch_add(1, SeqCst);
            std::thread::sleep(Duration::from_secs(60));
            unreachable!("the test is over by now");
        }
        let start = Instant::now();
        let targets = ["http://stuck.invalid/".to_owned()];
        let error = run_with(&targets, 2.5, stuck).unwrap_err();
        let took = start.elapsed();
        assert_eq!(
            (error.code, error.message.as_str()),
            (
                1,
                "not ready after 2.5s: http://stuck.invalid/ (still resolving stuck.invalid)"
            )
        );
        assert!(took >= Duration::from_millis(2500), "{took:?}");
        assert!(took < Duration::from_secs(10), "{took:?}");
        // At least three checks, at most 1 s each, all waited for the same lookup.
        assert_eq!(STARTED.load(SeqCst), 1);
    }

    #[test]
    fn a_slow_lookup_is_used_and_does_not_hold_up_other_targets() {
        static PORT: AtomicU16 = AtomicU16::new(0);
        static STARTED: AtomicUsize = AtomicUsize::new(0);
        fn slow(host: &str, _: u16) -> io::Result<Vec<SocketAddr>> {
            assert_eq!(host, "slow.invalid");
            STARTED.fetch_add(1, SeqCst);
            std::thread::sleep(Duration::from_millis(1500));
            Ok(vec![([127, 0, 0, 1], PORT.load(SeqCst)).into()])
        }
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        PORT.store(port, SeqCst);
        // An IP address needs no lookup; `slow` would panic on it.
        let targets = [
            "https://slow.invalid/".into(),
            format!("https://127.0.0.1:{port}"),
        ];
        let out = run_with(&targets, 30.0, slow).unwrap();
        let lines: Vec<&str> = out.lines().collect();
        let after = |line: &str| -> f64 {
            let (_, text) = line.rsplit_once(" after ").unwrap();
            text.trim_end_matches('s').parse().unwrap()
        };
        assert!(after(lines[0]) >= 1.4, "{out}");
        assert!(after(lines[1]) < after(lines[0]), "{out}");
        assert_eq!(STARTED.load(SeqCst), 1);
    }

    #[test]
    fn a_failed_lookup_is_tried_again() {
        static STARTED: AtomicUsize = AtomicUsize::new(0);
        fn failing(_: &str, _: u16) -> io::Result<Vec<SocketAddr>> {
            match STARTED.fetch_add(1, SeqCst) % 2 {
                0 => Err(io::ErrorKind::NotFound.into()),
                _ => Ok(Vec::new()),
            }
        }
        let error = run_with(&["http://none.invalid/".into()], 0.5, failing).unwrap_err();
        assert!(
            error.message.ends_with("(cannot resolve none.invalid)"),
            "{}",
            error.message
        );
        assert!(STARTED.load(SeqCst) >= 2);
    }

    #[test]
    fn a_status_line_sent_byte_by_byte_keeps_the_deadline() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            while stream.write_all(b"x").is_ok() {
                std::thread::sleep(Duration::from_millis(50));
            }
        });
        let start = Instant::now();
        let targets = [format!("http://127.0.0.1:{port}/")];
        let error = run_with(&targets, 1.0, system_resolve).unwrap_err();
        let took = start.elapsed();
        assert!(
            error.message.ends_with("(no complete response)"),
            "{}",
            error.message
        );
        assert!(took < Duration::from_secs(5), "{took:?}");
    }

    #[test]
    fn a_status_line_that_stops_halfway_is_not_ready() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            // Every check gets the same part of a line, and its connection stays open.
            let mut open = Vec::new();
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let _ = stream.write_all(b"HTTP/1.1 20");
                open.push(stream);
            }
        });
        let targets = [format!("http://127.0.0.1:{port}/")];
        let error = run_with(&targets, 1.0, system_resolve).unwrap_err();
        assert!(
            error.message.ends_with("(no complete response)"),
            "{}",
            error.message
        );
    }
}
