//! A static file server for fixtures: 127.0.0.1 only, GET/HEAD, nothing outside the root.
use crate::{failed, files, input, Result};
use std::{
    fs::{self, File},
    io::{self, ErrorKind, Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

pub(crate) const MAX_HEAD: usize = 16 * 1024;
const FILE_CHUNK: usize = 64 * 1024;
const ACCEPT_RETRY: Duration = Duration::from_millis(20);
const ERROR_DRAIN_TIME: Duration = Duration::from_millis(100);
const ERROR_DRAIN_BYTES: usize = 64 * 1024;
const DOWNLOAD_GRACE: Duration = Duration::from_secs(300);
const DOWNLOAD_BYTES_PER_SECOND: u64 = 16 * 1024;

#[derive(Clone, Copy)]
struct Limits {
    read: Duration,
    write: Duration,
    connections: usize,
}

const LIMITS: Limits = Limits {
    read: Duration::from_secs(10),
    write: Duration::from_secs(10),
    connections: 32,
};

/// Serve `dir` until killed, or for `seconds`. The URL is printed (and flushed) at once so a
/// caller running this in the background can read it from the first line. With `spa`, page
/// navigations that find nothing get the root's `index.html`.
pub fn run(dir: &Path, port: u16, seconds: Option<u64>, spa: bool) -> Result<String> {
    let root = Root::open(dir).map_err(|e| input(format!("{}: {e}", files::display(dir))))?;
    if spa && index(&root, "").is_none() {
        return Err(input(format!(
            "--spa needs an index.html file in {}",
            files::display(dir)
        )));
    }
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|e| failed(format!("cannot listen on 127.0.0.1:{port}: {e}")))?;
    let address = listener.local_addr()?;
    let port = address.port();
    let deadline = seconds
        .map(|seconds| {
            Instant::now()
                .checked_add(Duration::from_secs(seconds))
                .ok_or_else(|| input("--for is too large"))
        })
        .transpose()?;
    {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "http://127.0.0.1:{port}/");
        let _ = writeln!(
            out,
            "serving {} {}{}",
            files::display(dir),
            seconds.map_or("until stopped".to_owned(), |s| format!("for {s}s")),
            if spa {
                " · SPA fallback index.html"
            } else {
                ""
            }
        );
        let _ = out.flush();
    }
    let served = serve(
        listener,
        Arc::new(root),
        address.ip(),
        spa,
        deadline,
        LIMITS,
    )?;
    Ok(format!(
        "stopped after {}s: {}",
        seconds.unwrap_or_default(),
        crate::search::plural(served, "request"),
    ))
}

struct ConnectionSlot(Arc<AtomicUsize>);

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

fn serve(
    listener: TcpListener,
    root: Arc<Root>,
    bound: IpAddr,
    spa: bool,
    deadline: Option<Instant>,
    limits: Limits,
) -> Result<usize> {
    let served = Arc::new(AtomicUsize::new(0));
    let active = Arc::new(AtomicUsize::new(0));
    if deadline.is_some() {
        listener.set_nonblocking(true)?;
    }
    loop {
        if deadline.is_some_and(|d| Instant::now() >= d) {
            break;
        }
        if active.load(Ordering::Relaxed) >= limits.connections {
            // Until a slot is free, the system keeps new connections waiting.
            std::thread::sleep(ACCEPT_RETRY);
            continue;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                active.fetch_add(1, Ordering::Relaxed);
                let slot = ConnectionSlot(Arc::clone(&active));
                let (root, served) = (Arc::clone(&root), Arc::clone(&served));
                let accepted = Instant::now();
                let worker = std::thread::Builder::new().spawn(move || {
                    let slot = slot;
                    let full = || slot.0.load(Ordering::Relaxed) >= limits.connections;
                    let done = handle(stream, &root, bound, spa, limits, accepted, &full);
                    if done.unwrap_or(false) {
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
    }
    Ok(served.load(Ordering::Relaxed))
}

pub(crate) fn retry_accept(error: &io::Error) -> bool {
    if matches!(
        error.kind(),
        ErrorKind::WouldBlock
            | ErrorKind::Interrupted
            | ErrorKind::ConnectionAborted
            | ErrorKind::ConnectionReset
            | ErrorKind::TimedOut
    ) {
        return true;
    }
    #[cfg(unix)]
    {
        if matches!(
            error.raw_os_error(),
            Some(libc::EMFILE | libc::ENFILE | libc::ENOBUFS | libc::ENOMEM | libc::EPROTO)
        ) {
            return true;
        }
    }
    #[cfg(target_os = "linux")]
    {
        // Linux can report network errors of a pending connection from accept itself.
        if matches!(
            error.raw_os_error(),
            Some(
                libc::ENETDOWN
                    | libc::ENOPROTOOPT
                    | libc::EHOSTDOWN
                    | libc::ENONET
                    | libc::EHOSTUNREACH
                    | libc::ENETUNREACH
            )
        ) {
            return true;
        }
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Networking::WinSock::{WSAEMFILE, WSAENOBUFS};
        if matches!(error.raw_os_error(), Some(WSAEMFILE | WSAENOBUFS)) {
            return true;
        }
    }
    false
}

pub(crate) fn remaining(started: Instant, limit: Duration) -> io::Result<Duration> {
    limit
        .checked_sub(started.elapsed())
        .filter(|left| !left.is_zero())
        .ok_or_else(|| ErrorKind::TimedOut.into())
}

pub(crate) enum HeadRead {
    Complete(Vec<u8>),
    Empty,
    Incomplete,
    TooLarge,
}

pub(crate) fn read_head(
    stream: &mut TcpStream,
    accepted: Instant,
    limit: Duration,
) -> io::Result<HeadRead> {
    stream.set_nonblocking(false)?;
    let mut request = Vec::new();
    let mut buffer = [0u8; 4096];
    while request.len() < MAX_HEAD {
        let capacity = buffer.len().min(MAX_HEAD - request.len());
        stream.set_read_timeout(Some(remaining(accepted, limit)?))?;
        let read = match stream.read(&mut buffer[..capacity]) {
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            result => result?,
        };
        if read == 0 {
            return Ok(if request.is_empty() {
                HeadRead::Empty
            } else {
                HeadRead::Incomplete
            });
        }
        remaining(accepted, limit)?;
        let search = request.len().saturating_sub(3);
        request.extend_from_slice(&buffer[..read]);
        if let Some(end) = request[search..].windows(4).position(|w| w == b"\r\n\r\n") {
            request.truncate(search + end + 4);
            return Ok(HeadRead::Complete(request));
        }
    }
    Ok(HeadRead::TooLarge)
}

/// `full` tells whether all connections are in use, so that others can be waiting.
fn handle(
    mut stream: TcpStream,
    root: &Root,
    bound: IpAddr,
    spa: bool,
    limits: Limits,
    accepted: Instant,
    full: &dyn Fn() -> bool,
) -> io::Result<bool> {
    match read_head(&mut stream, accepted, limits.read)? {
        HeadRead::Empty => Ok(false),
        HeadRead::Incomplete => {
            let response = plain("400 Bad Request");
            send_response(&mut stream, response, false, limits.write, full)
        }
        HeadRead::Complete(head) => {
            let (response, head_only) = request_response(&head, root, spa, bound);
            send_response(&mut stream, response, head_only, limits.write, full)
        }
        HeadRead::TooLarge => send_response(
            &mut stream,
            plain("431 Request Header Fields Too Large"),
            false,
            limits.write,
            full,
        ),
    }
}

fn request_response(head: &[u8], root: &Root, spa: bool, bound: IpAddr) -> (Response, bool) {
    let bad = || (plain("400 Bad Request"), false);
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
        return (plain("400 Bad Request"), head_only);
    }
    let path = target
        .split(|byte| matches!(*byte, b'?' | b'#'))
        .next()
        .unwrap_or_default();
    if std::str::from_utf8(path).is_err() {
        return (plain("400 Bad Request"), head_only);
    }
    if !allowed_headers(&String::from_utf8_lossy(&head[line_end + 2..]), bound) {
        return (plain("400 Bad Request"), head_only);
    }
    let method = std::str::from_utf8(method).expect("HTTP token is ASCII");
    let target = String::from_utf8_lossy(target);
    let fallback = spa && accepts_html(&String::from_utf8_lossy(head));
    (respond(method, &target, root, fallback), head_only)
}

pub(crate) fn token(word: &[u8]) -> bool {
    !word.is_empty()
        && word
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^`_|~".contains(byte))
}

fn allowed_headers(headers: &str, bound: IpAddr) -> bool {
    let mut host = false;
    for line in headers.split("\r\n").take_while(|line| !line.is_empty()) {
        let Some((name, value)) = line.split_once(':') else {
            return false;
        };
        if !token(name.as_bytes()) || value.bytes().any(|b| b.is_ascii_control() && b != b'\t') {
            return false;
        }
        if name.eq_ignore_ascii_case("host") {
            if host || !allowed_host(value.trim_matches([' ', '\t']), bound) {
                return false;
            }
            host = true;
        }
    }
    host
}

fn allowed_host(authority: &str, bound: IpAddr) -> bool {
    if let Some(bracketed) = authority.strip_prefix('[') {
        let Some((ip, rest)) = bracketed.split_once(']') else {
            return false;
        };
        if !ip
            .parse::<Ipv6Addr>()
            .is_ok_and(|ip| ip.is_loopback() || bound == IpAddr::V6(ip))
        {
            return false;
        }
        if rest.is_empty() {
            return true;
        }
        return rest.strip_prefix(':').is_some_and(valid_port);
    }
    let name = match authority.split_once(':') {
        Some((name, port)) if valid_port(port) => name,
        Some(_) => return false,
        None => authority,
    };
    if let Ok(ip) = name.parse::<Ipv4Addr>() {
        return ip.is_loopback() || bound == IpAddr::V4(ip);
    }
    let name = name.to_ascii_lowercase();
    name == "localhost"
        || name.strip_suffix(".localhost").is_some_and(|labels| {
            labels.split('.').all(|label| {
                label.starts_with(|c: char| c.is_ascii_alphanumeric())
                    && label.ends_with(|c: char| c.is_ascii_alphanumeric())
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
        })
}

/// Strict loopback host check requiring exact `127.0.0.1:<port>` or `localhost:<port>`.
pub(crate) fn exact_loopback_host(authority: &str, port: u16) -> bool {
    let Some((name, host_port)) = authority.split_once(':') else {
        return false;
    };
    if !valid_port(host_port) || host_port.parse::<u16>().ok() != Some(port) {
        return false;
    }
    name == "127.0.0.1" || name.eq_ignore_ascii_case("localhost")
}

fn valid_port(port: &str) -> bool {
    port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok()
}

/// `same-site` keeps pages of other sites from loading the files, for example as scripts,
/// but not local pages on another port.
fn send_response(
    stream: &mut TcpStream,
    response: Response,
    head_only: bool,
    limit: Duration,
    full: &dyn Fn() -> bool,
) -> io::Result<bool> {
    let client_error = response.status.starts_with('4');
    let mut bytes = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nCross-Origin-Resource-Policy: same-site\r\nConnection: close\r\n",
        response.status,
        response.content_type,
        response.body.len()
    );
    // Only for files: for a missing one, browsers would report its type, not the 404.
    if matches!(response.body, Body::File(..)) {
        bytes.push_str("X-Content-Type-Options: nosniff\r\n");
    }
    if let Some(location) = &response.location {
        bytes.push_str(&format!("Location: {location}\r\n"));
    }
    bytes.push_str("\r\n");
    write_chunk(stream, bytes.as_bytes(), limit, None)?;
    if !head_only {
        match response.body {
            Body::Text(text) => write_chunk(stream, text.as_bytes(), limit, None)?,
            Body::File(mut file, size) => {
                let mut download = Download {
                    started: Instant::now(),
                    sent: 0,
                    full,
                };
                copy_file(&mut file, size, |chunk| {
                    write_chunk(stream, chunk, limit, Some(&mut download))
                })?;
            }
        }
    }
    if client_error && stream.shutdown(Shutdown::Write).is_ok() {
        drain_error_request(stream);
    }
    Ok(true)
}

pub(crate) fn drain_error_request(stream: &mut TcpStream) {
    let started = Instant::now();
    let mut left = ERROR_DRAIN_BYTES;
    let mut buffer = [0; 4096];
    while left != 0 {
        let Ok(timeout) = remaining(started, ERROR_DRAIN_TIME) else {
            break;
        };
        if stream.set_read_timeout(Some(timeout)).is_err() {
            break;
        }
        let capacity = left.min(buffer.len());
        match stream.read(&mut buffer[..capacity]) {
            Ok(0) => break,
            Ok(read) => left -= read,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
}

fn download_budget(sent: u64) -> Duration {
    DOWNLOAD_GRACE + Duration::from_secs(sent / DOWNLOAD_BYTES_PER_SECOND)
}

/// Whether a download that took `elapsed` so far must free its slot. A slow one is only a
/// problem while others can be waiting for it.
fn too_slow(elapsed: Duration, sent: u64, full: bool) -> bool {
    full && elapsed >= download_budget(sent)
}

struct Download<'a> {
    started: Instant,
    sent: u64,
    full: &'a dyn Fn() -> bool,
}

fn write_chunk(
    stream: &mut TcpStream,
    mut chunk: &[u8],
    limit: Duration,
    mut download: Option<&mut Download>,
) -> io::Result<()> {
    let started = Instant::now();
    while !chunk.is_empty() {
        if let Some(download) = &download {
            if too_slow(download.started.elapsed(), download.sent, (download.full)()) {
                return Err(ErrorKind::TimedOut.into());
            }
        }
        stream.set_write_timeout(Some(remaining(started, limit)?))?;
        match stream.write(chunk) {
            Ok(0) => return Err(ErrorKind::WriteZero.into()),
            Ok(written) => {
                chunk = &chunk[written..];
                if let Some(download) = &mut download {
                    download.sent += written as u64;
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn copy_file(
    file: &mut File,
    mut left: u64,
    mut write: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<()> {
    let mut buffer = [0; FILE_CHUNK];
    while left != 0 {
        let size = left.min(buffer.len() as u64) as usize;
        file.read_exact(&mut buffer[..size])?;
        write(&buffer[..size])?;
        left -= size as u64;
    }
    Ok(())
}

/// Whether a complete request head has an `Accept` header that lists `text/html`, as page
/// navigations send. `*/*`, which scripts and most other clients send, is not enough.
fn accepts_html(request: &str) -> bool {
    let Some((head, _)) = request.split_once("\r\n\r\n") else {
        return false;
    };
    head.lines()
        .skip(1)
        .filter_map(|line| line.split_once(':'))
        .filter(|(name, _)| name.eq_ignore_ascii_case("accept"))
        .flat_map(|(_, value)| value.split(','))
        .any(|range| {
            let mut parts = range.split(';').map(str::trim);
            parts
                .next()
                .is_some_and(|kind| kind.eq_ignore_ascii_case("text/html"))
                && parts.all(|part| match part.split_once('=') {
                    Some((name, q)) if name.trim().eq_ignore_ascii_case("q") => {
                        q.trim().parse::<f32>().is_ok_and(|q| q > 0.0)
                    }
                    _ => true,
                })
        })
}

struct Response {
    status: &'static str,
    content_type: &'static str,
    body: Body,
    location: Option<String>,
}

enum Body {
    Text(&'static str),
    File(File, u64),
}

impl Body {
    fn len(&self) -> u64 {
        match self {
            Self::Text(text) => text.len() as u64,
            Self::File(_, size) => *size,
        }
    }
}

fn plain(status: &'static str) -> Response {
    Response {
        status,
        content_type: "text/plain; charset=utf-8",
        body: Body::Text(status),
        location: None,
    }
}

/// The response for one request; pure apart from reading files under `root`. With
/// `fallback`, a page route that finds nothing gets the root's `index.html`.
fn respond(method: &str, target: &str, root: &Root, fallback: bool) -> Response {
    if method != "GET" && method != "HEAD" {
        return plain("405 Method Not Allowed");
    }
    let target = target.split('#').next().unwrap_or_default();
    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (target, None),
    };
    let Some(path) = percent_decode(path).filter(|p| p.starts_with('/')) else {
        return plain("400 Bad Request");
    };
    let found = root.resolve(&path);
    let is_dir = found.as_ref().is_some_and(|file| file.metadata.is_dir());
    let nothing_there = || {
        if is_dir {
            // Its own index.html is what would be served.
            is_missing(&root.path, &format!("{path}/index.html"))
        } else {
            found.is_none() && is_missing(&root.path, &path)
        }
    };
    let file = if fallback && is_route(&path) && nothing_there() {
        index(root, "")
    } else if is_dir && !path.ends_with('/') {
        return Response {
            location: Some(directory_url(&path, query)),
            ..plain("301 Moved Permanently")
        };
    } else if is_dir {
        index(root, &path)
    } else {
        found
    };
    let Some(file) = file.filter(|file| file.metadata.is_file()) else {
        return plain("404 Not Found");
    };
    Response {
        status: "200 OK",
        content_type: mime(&file.path),
        body: Body::File(file.handle, file.metadata.len()),
        location: None,
    }
}

/// Where a directory's `path` without a trailing slash redirects to. Browsers read a second
/// slash at the start as a host, and the decoded path can hold any character, so the URL is
/// built from the path's names, each one encoded. The query is already encoded; only
/// characters that cannot be in a header line are encoded here.
fn directory_url(path: &str, query: Option<&str>) -> String {
    let mut url = "/".to_owned();
    for name in segments(path).unwrap_or_default() {
        url.push_str(&percent_encode(name, |byte| {
            byte.is_ascii_alphanumeric() || b"-._~".contains(&byte)
        }));
        url.push('/');
    }
    if let Some(query) = query {
        url.push('?');
        url.push_str(&percent_encode(query, |byte| byte.is_ascii_graphic()));
    }
    url
}

/// The `index.html` file of the directory at a URL path.
fn index(root: &Root, url_path: &str) -> Option<OpenedFile> {
    root.resolve(&format!("{url_path}/index.html"))
        .filter(|file| file.metadata.is_file())
}

/// Only the path: a build can delete or move the directory and create it again.
struct Root {
    path: PathBuf,
}

struct OpenedFile {
    path: PathBuf,
    handle: File,
    metadata: fs::Metadata,
}

impl Root {
    fn open(path: &Path) -> io::Result<Self> {
        let path = fs::canonicalize(path)?;
        if !path.is_dir() {
            return Err(io::Error::new(ErrorKind::NotADirectory, "not a directory"));
        }
        Ok(Self { path })
    }

    fn resolve(&self, url_path: &str) -> Option<OpenedFile> {
        let mut candidate = self.path.clone();
        candidate.extend(segments(url_path)?);
        let real = fs::canonicalize(candidate).ok()?;
        #[cfg(not(target_os = "macos"))]
        real.strip_prefix(&self.path).ok()?;
        let kind = fs::metadata(&real).ok()?;
        #[cfg(target_os = "macos")]
        if !real.starts_with(&self.path) {
            let directory = if kind.is_dir() { &real } else { real.parent()? };
            if !same_directory_ancestor(directory, &self.path) {
                return None;
            }
        }
        if !kind.is_file() && !kind.is_dir() {
            return None;
        }
        #[cfg(target_os = "linux")]
        let (handle, path) = (open_linux(&real, kind.is_dir(), &self.path).ok()?, real);
        #[cfg(all(unix, not(target_os = "linux")))]
        let (handle, path) = (open_checked(&real, kind.is_dir(), &self.path).ok()?, real);
        #[cfg(windows)]
        let (handle, path) = {
            let (handle, path) = open_windows(&real, kind.is_dir()).ok()?;
            path.strip_prefix(&self.path).ok()?;
            (handle, path)
        };
        let metadata = handle.metadata().ok()?;
        if !metadata.is_file() && !metadata.is_dir() {
            return None;
        }
        Some(OpenedFile {
            path,
            handle,
            metadata,
        })
    }
}

#[cfg(target_os = "linux")]
fn open_linux(path: &Path, directory: bool, root: &Path) -> io::Result<File> {
    use std::{
        ffi::CString,
        os::{
            fd::{AsRawFd, FromRawFd},
            unix::ffi::OsStrExt,
        },
    };

    let base = open_checked(root, true, root)?;
    let relative = path.strip_prefix(root).map_err(io::Error::other)?;
    let name = if relative.as_os_str().is_empty() {
        CString::new(".")
    } else {
        CString::new(relative.as_os_str().as_bytes())
    }
    .map_err(io::Error::other)?;
    let access = if directory {
        libc::O_PATH | libc::O_DIRECTORY
    } else {
        libc::O_RDONLY | libc::O_NONBLOCK | libc::O_NOCTTY
    };
    // SAFETY: open_how contains only integers, and reserved fields must be zero.
    let mut how: libc::open_how = unsafe { std::mem::zeroed() };
    how.flags = (access | libc::O_CLOEXEC) as u64;
    how.resolve = libc::RESOLVE_BENEATH | libc::RESOLVE_NO_SYMLINKS;
    // SAFETY: the descriptor is live and both pointers are valid for the syscall.
    let fd = unsafe {
        libc::syscall(
            libc::SYS_openat2,
            base.as_raw_fd(),
            name.as_ptr(),
            &how as *const libc::open_how,
            std::mem::size_of_val(&how),
        )
    };
    if fd < 0 {
        let error = io::Error::last_os_error();
        return match error.raw_os_error() {
            Some(libc::ENOSYS | libc::EINVAL | libc::EPERM | libc::EACCES) => {
                open_checked(path, directory, root)
            }
            _ => Err(error),
        };
    }
    // SAFETY: a successful openat2 returns a fresh descriptor.
    let file = unsafe { File::from_raw_fd(fd as libc::c_int) };
    if directory_path(&base)? != root {
        return Err(ErrorKind::NotFound.into());
    }
    Ok(file)
}

/// Open a canonical path name by name, forbidding links on the walk. An open directory can
/// still be moved out of `root` before the next name is looked up in it. So once everything
/// is open, the system must say that the directory, or the one that holds the file, is in
/// `root`. The file itself is not asked for: its other hard links can be anywhere.
#[cfg(unix)]
fn open_checked(path: &Path, directory: bool, root: &Path) -> io::Result<File> {
    use std::{
        ffi::CString,
        os::{
            fd::{AsRawFd, FromRawFd},
            unix::{ffi::OsStrExt, fs::OpenOptionsExt},
        },
    };

    #[cfg(target_os = "linux")]
    const DIRECTORY_ACCESS: libc::c_int = libc::O_PATH;
    #[cfg(target_os = "macos")]
    const DIRECTORY_ACCESS: libc::c_int = libc::O_SEARCH;
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    const DIRECTORY_ACCESS: libc::c_int = libc::O_RDONLY;

    let mut current = fs::OpenOptions::new()
        .read(true)
        .custom_flags(DIRECTORY_ACCESS)
        .open("/")?;
    let mut parent = None;
    let relative = path.strip_prefix("/").map_err(io::Error::other)?;
    let mut names = relative.iter().peekable();
    while let Some(name) = names.next() {
        let name = CString::new(name.as_bytes()).map_err(io::Error::other)?;
        let access = if directory || names.peek().is_some() {
            DIRECTORY_ACCESS | libc::O_DIRECTORY
        } else {
            libc::O_RDONLY | libc::O_NONBLOCK | libc::O_NOCTTY
        };
        let flags = access | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        // SAFETY: valid directory descriptor and nul-terminated name; no mode without O_CREAT.
        let fd = unsafe { libc::openat(current.as_raw_fd(), name.as_ptr(), flags) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: openat just returned a fresh descriptor owned by this File.
        let opened = unsafe { File::from_raw_fd(fd) };
        parent = Some(std::mem::replace(&mut current, opened));
    }
    let place = match &parent {
        Some(parent) if !directory => parent,
        _ => &current,
    };
    let current_path = directory_path(place)?;
    #[cfg(target_os = "macos")]
    {
        // Check the opened entry through its current parent without resolving another link.
        if !same_entry(&fs::symlink_metadata(&current_path)?, &place.metadata()?) {
            return Err(ErrorKind::NotFound.into());
        }
        if !directory {
            let name = path.file_name().ok_or(ErrorKind::NotFound)?;
            let entry = fs::symlink_metadata(current_path.join(name))?;
            if !same_entry(&entry, &current.metadata()?) {
                return Err(ErrorKind::NotFound.into());
            }
        }
    }
    let inside = current_path.starts_with(root);
    #[cfg(target_os = "macos")]
    let inside = inside || same_directory_ancestor(&current_path, root);
    if !inside {
        return Err(ErrorKind::NotFound.into());
    }
    Ok(current)
}

#[cfg(target_os = "macos")]
fn same_directory_ancestor(place: &Path, root: &Path) -> bool {
    let Ok(root) = fs::symlink_metadata(root) else {
        return false;
    };
    root.is_dir()
        && place.ancestors().any(|ancestor| {
            fs::symlink_metadata(ancestor)
                .is_ok_and(|entry| entry.is_dir() && same_entry(&entry, &root))
        })
}

#[cfg(target_os = "macos")]
fn same_entry(left: &fs::Metadata, right: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;

    left.dev() == right.dev() && left.ino() == right.ino()
}

/// Where an open directory is now.
#[cfg(target_os = "linux")]
fn directory_path(directory: &File) -> io::Result<PathBuf> {
    use std::os::fd::AsRawFd;
    fs::read_link(format!("/proc/self/fd/{}", directory.as_raw_fd()))
}

#[cfg(target_os = "macos")]
fn directory_path(directory: &File) -> io::Result<PathBuf> {
    use std::os::{fd::AsRawFd, unix::ffi::OsStringExt};
    let mut name = vec![0_u8; libc::PATH_MAX as usize];
    // SAFETY: the descriptor is live, and F_GETPATH writes at most PATH_MAX bytes.
    let result = unsafe { libc::fcntl(directory.as_raw_fd(), libc::F_GETPATH, name.as_mut_ptr()) };
    if result == -1 {
        return Err(io::Error::last_os_error());
    }
    let end = name.iter().position(|&byte| byte == 0);
    name.truncate(end.unwrap_or(name.len()));
    Ok(std::ffi::OsString::from_vec(name).into())
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
fn directory_path(_: &File) -> io::Result<PathBuf> {
    Err(ErrorKind::Unsupported.into())
}

/// Validate the actual handle, so changing a link between path resolution and open cannot
/// redirect the response to a file outside the root.
#[cfg(windows)]
fn open_windows(path: &Path, directory: bool) -> io::Result<(File, PathBuf)> {
    use std::{
        ffi::OsString,
        os::windows::{ffi::OsStringExt, fs::OpenOptionsExt, io::AsRawHandle},
    };
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileType, GetFinalPathNameByHandleW, FILE_FLAG_BACKUP_SEMANTICS, FILE_READ_ATTRIBUTES,
        FILE_TYPE_DISK,
    };

    let mut options = fs::OpenOptions::new();
    options.read(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS);
    if directory {
        // Its files can be readable even if it must not be listed.
        options.access_mode(FILE_READ_ATTRIBUTES);
    }
    let file = options.open(path)?;
    let handle = file.as_raw_handle();
    // SAFETY: the handle is live and the supplied buffer follows the documented sizes.
    unsafe {
        if GetFileType(handle) != FILE_TYPE_DISK {
            return Err(ErrorKind::InvalidInput.into());
        }
        let capacity = GetFinalPathNameByHandleW(handle, std::ptr::null_mut(), 0, 0);
        if capacity == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut name = vec![0; capacity as usize];
        let len = GetFinalPathNameByHandleW(handle, name.as_mut_ptr(), capacity, 0);
        if len == 0 {
            return Err(io::Error::last_os_error());
        }
        if len >= capacity {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok((file, OsString::from_wide(&name[..len as usize]).into()))
    }
}

/// The names in a URL path, or `None` when one could climb out (`..`, a drive or a
/// backslash).
fn segments(url_path: &str) -> Option<Vec<&str>> {
    url_path
        .split('/')
        .filter(|name| !matches!(*name, "" | "."))
        .map(|name| (name != ".." && !name.contains(['\\', ':', '\0'])).then_some(name))
        .collect()
}

/// Whether a path can be a page of a single-page app: its last name has no extension (no
/// dot at all, so files like `.env` do not count either).
fn is_route(url_path: &str) -> bool {
    segments(url_path).is_some_and(|names| names.last().is_none_or(|name| !name.contains('.')))
}

/// Whether nothing exists at a safe path that `resolve` did not find. Any part that leads
/// out of `root`, or a link to nothing, gives false: the answer must never depend on what
/// is outside.
fn is_missing(root: &Path, url_path: &str) -> bool {
    let mut path = root.to_path_buf();
    for name in segments(url_path).unwrap_or_default() {
        path.push(name);
        if let Err(e) = fs::symlink_metadata(&path) {
            // `InvalidFilename` (and 123, `ERROR_INVALID_NAME`): no file can have this name,
            // like `a*b` on Windows.
            return matches!(
                e.kind(),
                ErrorKind::NotFound | ErrorKind::NotADirectory | ErrorKind::InvalidFilename
            ) || (cfg!(windows) && e.raw_os_error() == Some(123));
        }
        match fs::canonicalize(&path) {
            Ok(real) if real.starts_with(root) => path = real,
            _ => return false,
        }
    }
    false
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = bytes.get(i + 1..i + 3)?;
            if !hex.iter().all(u8::is_ascii_hexdigit) {
                return None;
            }
            let hex = std::str::from_utf8(hex).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// `text` with every byte percent-encoded, except the ASCII ones that `keep` accepts.
fn percent_encode(text: &str, keep: impl Fn(u8) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii() && keep(byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn mime(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match extension.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" | "cjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "txt" | "md" | "log" => "text/plain; charset=utf-8",
        "xml" => "application/xml; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "wasm" => "application/wasm",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "pdf" => "application/pdf",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{net::SocketAddr, thread};

    const TEST_TIMEOUT: Duration = Duration::from_secs(5);
    const TEST_LIMITS: Limits = Limits {
        read: Duration::from_millis(300),
        write: Duration::from_millis(300),
        connections: 1,
    };

    fn respond(method: &str, target: &str, root: &Root) -> Response {
        super::respond(method, target, root, false)
    }

    fn body(response: Response) -> Vec<u8> {
        match response.body {
            Body::Text(text) => text.as_bytes().to_vec(),
            Body::File(mut file, size) => {
                let mut bytes = Vec::new();
                copy_file(&mut file, size, |chunk| {
                    bytes.extend_from_slice(chunk);
                    Ok(())
                })
                .unwrap();
                bytes
            }
        }
    }

    fn fixture() -> (tempfile::TempDir, Root) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("site");
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("index.html"), "<h1>home</h1>").unwrap();
        fs::write(root.join("app.js"), "console.log(1)").unwrap();
        fs::write(root.join("sub/index.html"), "sub").unwrap();
        fs::write(root.join("a b.txt"), "spaced").unwrap();
        fs::write(dir.path().join("secret.txt"), "secret").unwrap();
        let root = Root::open(&root).unwrap();
        (dir, root)
    }

    #[test]
    fn serves_files_index_and_redirects_directories() {
        let (_dir, root) = fixture();
        let home = respond("GET", "/", &root);
        assert_eq!(home.status, "200 OK");
        assert_eq!(home.content_type, "text/html; charset=utf-8");
        assert_eq!(body(home), b"<h1>home</h1>");
        let js = respond("GET", "/app.js?v=1", &root);
        assert_eq!(js.content_type, "text/javascript; charset=utf-8");
        let sub = respond("GET", "/sub?x=1", &root);
        assert_eq!(sub.status, "301 Moved Permanently");
        assert_eq!(sub.location.as_deref(), Some("/sub/?x=1"));
        assert_eq!(body(respond("GET", "/sub/", &root)), b"sub");
        assert_eq!(body(respond("GET", "/a%20b.txt", &root)), b"spaced");
        assert_eq!(respond("GET", "/nope", &root).status, "404 Not Found");
        assert_eq!(respond("POST", "/", &root).status, "405 Method Not Allowed");
    }

    #[test]
    fn a_root_that_was_moved_and_created_again_is_served() {
        let (dir, root) = fixture();
        assert_eq!(body(respond("GET", "/", &root)), b"<h1>home</h1>");
        fs::rename(&root.path, dir.path().join("old")).unwrap();
        assert_eq!(respond("GET", "/", &root).status, "404 Not Found");
        fs::create_dir(&root.path).unwrap();
        fs::write(root.path.join("index.html"), "new").unwrap();
        assert_eq!(body(respond("GET", "/", &root)), b"new");
        assert_eq!(respond("GET", "/app.js", &root).status, "404 Not Found");
        let response = super::respond("GET", "/route", &root, true);
        assert_eq!(body(response), b"new");
    }

    #[test]
    fn nothing_outside_the_root_is_reachable() {
        let (_dir, root) = fixture();
        for target in [
            "/../secret.txt",
            "/%2e%2e/secret.txt",
            "/sub/../../secret.txt",
            "/..%2fsecret.txt",
            "/..%5csecret.txt",
            "/C:%5cWindows%5cwin.ini",
            "/%00",
        ] {
            let response = respond("GET", target, &root);
            assert_ne!(response.status, "200 OK", "{target}");
            assert_ne!(body(response), b"secret", "{target}");
        }
        assert_eq!(respond("GET", "%41", &root).status, "400 Bad Request");
        assert_eq!(respond("GET", "/%zz", &root).status, "400 Bad Request");
        // None of them is a missing page either.
        for target in ["/../x", "/%2e%2e/x", "/a%5cb", "/C:", "/%00", "/sub/../x"] {
            let response = super::respond("GET", target, &root, true);
            assert_eq!(response.status, "404 Not Found", "{target}");
        }
    }

    #[test]
    fn directory_urls_stay_on_the_server() {
        for (path, query, url) in [
            ("//sub", None, "/sub/"),
            ("/.//sub", Some(""), "/sub/?"),
            ("/./", None, "/"),
            ("/\t/evil", None, "/%09/evil/"),
            ("/a?b#c%d e", None, "/a%3Fb%23c%25d%20e/"),
            (
                "/é\r\nX",
                Some("a=%0d&b=\r\nX: é"),
                "/%C3%A9%0D%0AX/?a=%0d&b=%0D%0AX:%20%C3%A9",
            ),
        ] {
            assert_eq!(directory_url(path, query), url, "{path:?}");
        }
        let (_dir, root) = fixture();
        for target in [
            "//sub",
            "///sub",
            "/.//sub",
            "/%2fsub",
            "/%2e/%2fsub",
            "/sub/.",
        ] {
            let response = respond("GET", target, &root);
            assert_eq!(response.location.as_deref(), Some("/sub/"), "{target}");
        }
        // A fragment is not part of the request, even one that looks like a query.
        let response = respond("GET", "/sub#a?x=1", &root);
        assert_eq!(response.location.as_deref(), Some("/sub/"));
    }

    #[test]
    fn only_page_navigations_accept_html() {
        for (accept, expected) in [
            ("Accept: text/html,application/xhtml+xml,*/*;q=0.8", true),
            ("aCCEPT:Text/HTML ; q=0.1", true),
            ("Accept: */*\r\nAccept: text/html", true),
            ("Accept: application/json, text/html;level=1", true),
            ("Accept: */*", false),
            ("Accept: text/*", false),
            ("Accept: text/html;q=0, */*", false),
            ("Accept: text/html; Q = 0.000", false),
            ("Accept: text/html;q=", false),
            ("Accept: text/html;q=nan", false),
            ("Accept: text/html-x", false),
            ("X-Accept: text/html", false),
            ("Host: x", false),
            ("Host: x\r\n\r\nAccept: text/html", false),
        ] {
            let request = format!("GET / HTTP/1.1\r\n{accept}\r\n\r\n");
            assert_eq!(accepts_html(&request), expected, "{accept}");
        }
        assert!(!accepts_html(""));
        // Cut off, so perhaps before `;q=0`.
        assert!(!accepts_html("GET / HTTP/1.1\r\nAccept: text/html"));
    }

    #[test]
    fn validates_the_authority_and_request_line_before_opening_files() {
        let (_dir, root) = fixture();
        let bound = Ipv4Addr::LOCALHOST.into();
        for host in [
            "localhost",
            "LOCALHOST:443",
            "fixture.APP.localhost",
            "127.255.255.255:1",
            "127.0.0.1",
            "[::1]:65535",
        ] {
            let request = format!("GET / HTTP/1.1\r\nHost: {host}\r\n\r\n");
            let (response, _) = request_response(request.as_bytes(), &root, true, bound);
            assert_eq!(response.status, "200 OK", "{host}");
        }
        for request in [
            "GET / HTTP/1.1\r\n\r\n",
            "GET / HTTP/1.0\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: localhost\r\nhost: 127.0.0.1\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: example.test\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: ev!l.localhost\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: localhost.example.test\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: localhost:65536\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: localhost:+80\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: localhost, localhost\r\n\r\n",
            "GET / HTTP/1.1\r\nHost : localhost\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: [::2]\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: 128.0.0.1\r\n\r\n",
            "GET http://localhost/ HTTP/1.1\r\nHost: localhost\r\n\r\n",
            "GET /\t HTTP/1.1\r\nHost: localhost\r\n\r\n",
            "GET /  HTTP/1.1\r\nHost: localhost\r\n\r\n",
            "GET /\r\nHost: localhost\r\n\r\n",
            "GET /%+f HTTP/1.1\r\nHost: localhost\r\n\r\n",
            "GET /%f HTTP/1.1\r\nHost: localhost\r\n\r\n",
            "GET /%ff HTTP/1.1\r\nHost: localhost\r\n\r\n",
        ] {
            let (response, _) = request_response(request.as_bytes(), &root, true, bound);
            assert_eq!(response.status, "400 Bad Request", "{request:?}");
        }
        // Only the path is decoded, and browsers send a lone `%` in a query as it is.
        let request = b"GET /?x=%+f&y=100% HTTP/1.1\r\nHost: localhost\r\n\r\n";
        let (response, _) = request_response(request, &root, true, bound);
        assert_eq!(response.status, "200 OK");
        assert!(allowed_host(
            "192.0.2.1:80",
            Ipv4Addr::new(192, 0, 2, 1).into()
        ));
        fs::write(root.path.join("a\u{00a0}b.txt"), "unicode").unwrap();
        let request = "GET /a\u{00a0}b.txt HTTP/1.0\r\nHost: localhost\r\n\r\n";
        let (response, _) = request_response(request.as_bytes(), &root, false, bound);
        assert_eq!(body(response), b"unicode");
    }

    fn connect(address: SocketAddr) -> TcpStream {
        let stream = TcpStream::connect_timeout(&address, TEST_TIMEOUT).unwrap();
        stream.set_read_timeout(Some(TEST_TIMEOUT)).unwrap();
        stream.set_write_timeout(Some(TEST_TIMEOUT)).unwrap();
        stream
    }

    fn accept(listener: &TcpListener) -> TcpStream {
        listener.set_nonblocking(true).unwrap();
        let started = Instant::now();
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(false).unwrap();
                    return stream;
                }
                Err(error)
                    if error.kind() == ErrorKind::WouldBlock
                        && started.elapsed() < TEST_TIMEOUT =>
                {
                    thread::sleep(ACCEPT_RETRY)
                }
                Err(error) => panic!("accept failed: {error}"),
            }
        }
    }

    #[test]
    fn excess_connections_wait_until_the_read_deadline_frees_a_slot() {
        let (_dir, root) = fixture();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let mut slow = connect(address);
        slow.write_all(b"GET / HTTP/1.1\r\n").unwrap();
        let mut excess = connect(address);
        excess
            .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let (done, result) = std::sync::mpsc::channel();
        let started = Instant::now();
        thread::spawn(move || {
            let deadline = Instant::now().checked_add(Duration::from_secs(8)).unwrap();
            let limits = Limits {
                read: Duration::from_secs(2),
                ..TEST_LIMITS
            };
            let count = serve(
                listener,
                Arc::new(root),
                address.ip(),
                false,
                Some(deadline),
                limits,
            );
            done.send(count).unwrap();
        });
        let mut byte = [0];
        excess
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        let early = excess.peek(&mut byte).map_err(|e| e.kind());
        // On a very slow machine, the slow client can already have lost its slot.
        assert!(
            matches!(early, Err(ErrorKind::WouldBlock | ErrorKind::TimedOut))
                || started.elapsed() >= Duration::from_secs(2),
            "{early:?}"
        );
        assert_closed(slow.read(&mut byte));
        excess.set_read_timeout(Some(TEST_TIMEOUT)).unwrap();
        let mut response = String::new();
        excess.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK\r\n"), "{response}");
        assert_eq!(result.recv_timeout(TEST_TIMEOUT * 3).unwrap().unwrap(), 1);
    }

    fn assert_closed(read: io::Result<usize>) {
        match read {
            Ok(0) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted
                ) => {}
            result => panic!("expected a closed connection, got {result:?}"),
        }
    }

    #[test]
    fn request_time_is_measured_from_accept_and_the_size_limit_is_exact() {
        let (_dir, root) = fixture();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let mut expired = connect(address);
        expired
            .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let stream = accept(&listener);
        let accepted = Instant::now().checked_sub(TEST_LIMITS.read).unwrap();
        let ip = address.ip();
        let error = handle(stream, &root, ip, false, TEST_LIMITS, accepted, &|| false).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TimedOut);

        let mut request = b"GET / HTTP/1.1\r\nHost: localhost\r\nX-Pad: ".to_vec();
        request.resize(MAX_HEAD - 4, b'a');
        request.extend_from_slice(b"\r\n\r\n");
        let mut incomplete = request.clone();
        incomplete[MAX_HEAD - 4..].fill(b'a');
        for (request, status) in [
            (request, "200 OK"),
            (incomplete, "431 Request Header Fields Too Large"),
        ] {
            let mut client = connect(address);
            client.write_all(&request).unwrap();
            let stream = accept(&listener);
            let now = Instant::now();
            handle(stream, &root, ip, false, LIMITS, now, &|| false).unwrap();
            let mut reader = io::BufReader::new(client);
            use std::io::BufRead;
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            assert_eq!(first, format!("HTTP/1.1 {status}\r\n"));
        }
    }

    fn small_buffer(stream: &TcpStream, send: bool) {
        let size = 4096_i32;
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            let option = if send {
                libc::SO_SNDBUF
            } else {
                libc::SO_RCVBUF
            };
            // SAFETY: valid socket and pointer to the integer option value.
            let result = unsafe {
                libc::setsockopt(
                    stream.as_raw_fd(),
                    libc::SOL_SOCKET,
                    option,
                    (&size as *const i32).cast(),
                    std::mem::size_of_val(&size) as libc::socklen_t,
                )
            };
            assert_eq!(result, 0, "{}", io::Error::last_os_error());
        }
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawSocket;
            use windows_sys::Win32::Networking::WinSock::{
                setsockopt, WSAGetLastError, SOL_SOCKET, SO_RCVBUF, SO_SNDBUF,
            };
            let option = if send { SO_SNDBUF } else { SO_RCVBUF };
            // SAFETY: valid socket and pointer to the integer option value.
            let result = unsafe {
                setsockopt(
                    stream.as_raw_socket() as usize,
                    SOL_SOCKET,
                    option,
                    (&size as *const i32).cast(),
                    std::mem::size_of_val(&size) as i32,
                )
            };
            if result != 0 {
                panic!("setsockopt failed: {}", unsafe { WSAGetLastError() });
            }
        }
    }

    #[test]
    fn download_budget_allows_grace_then_scales_with_progress() {
        assert_eq!(download_budget(0), Duration::from_secs(300));
        assert_eq!(download_budget(FILE_CHUNK as u64), Duration::from_secs(304));
        assert_eq!(
            download_budget(1024 * 1024 * 1024),
            Duration::from_secs(65_836)
        );
    }

    #[test]
    fn slow_downloads_end_only_while_all_connections_are_in_use() {
        let budget = download_budget(0);
        assert!(too_slow(budget, 0, true));
        assert!(!too_slow(budget, 0, false));
        assert!(!too_slow(budget, DOWNLOAD_BYTES_PER_SECOND, true));
    }

    #[test]
    fn a_client_that_does_not_read_times_out_a_response_chunk() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let client = connect(listener.local_addr().unwrap());
        let mut stream = accept(&listener);
        small_buffer(&client, false);
        small_buffer(&stream, true);
        let chunk = [b'a'; FILE_CHUNK];
        for _ in 0..32 {
            if let Err(error) = write_chunk(&mut stream, &chunk, TEST_LIMITS.write, None) {
                assert!(
                    matches!(error.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock),
                    "{error}"
                );
                return;
            }
        }
        panic!("all chunks fit despite the client not reading");
    }

    #[test]
    fn accept_retries_transient_errors_only() {
        assert!(retry_accept(&ErrorKind::ConnectionReset.into()));
        assert!(!retry_accept(&ErrorKind::InvalidInput.into()));
        #[cfg(unix)]
        assert!(retry_accept(&io::Error::from_raw_os_error(libc::EMFILE)));
        #[cfg(windows)]
        assert!(retry_accept(&io::Error::from_raw_os_error(
            windows_sys::Win32::Networking::WinSock::WSAEMFILE
        )));
    }

    #[cfg(unix)]
    #[test]
    fn open_rejects_a_directory_that_is_outside_the_root() {
        let (dir, root) = fixture();
        let sub = root.path.join("sub");
        let file = sub.join("index.html");
        for (path, directory) in [(&root.path, true), (&sub, true), (&file, false)] {
            assert!(open_checked(path, directory, &root.path).is_ok());
            assert!(open_checked(path, directory, &root.path.join("other")).is_err());
        }
        // The answer is about the open directory, not about the name it was opened by.
        let open = open_checked(&sub, true, &root.path).unwrap();
        assert_eq!(directory_path(&open).unwrap(), sub);
        let moved = fs::canonicalize(dir.path()).unwrap().join("moved");
        fs::rename(&sub, &moved).unwrap();
        assert_eq!(directory_path(&open).unwrap(), moved);
        // Another hard link of a served file can be outside.
        fs::hard_link(root.path.join("app.js"), moved.join("app.js")).unwrap();
        assert_eq!(respond("GET", "/app.js", &root).status, "200 OK");
    }

    #[cfg(unix)]
    #[test]
    fn open_rejects_a_link_swapped_in_after_path_validation() {
        use std::os::unix::fs::symlink;

        let (dir, root) = fixture();
        symlink("app.js", root.path.join("local")).unwrap();
        symlink(dir.path().join("secret.txt"), root.path.join("outside")).unwrap();
        assert_eq!(respond("GET", "/local", &root).status, "200 OK");
        assert_eq!(respond("GET", "/outside", &root).status, "404 Not Found");

        let path = root.path.join("app.js");
        let checked = fs::canonicalize(&path).unwrap();
        fs::remove_file(&path).unwrap();
        symlink(dir.path().join("secret.txt"), path).unwrap();
        assert!(open_checked(&checked, false, &root.path).is_err());
    }

    #[test]
    fn streams_at_most_the_announced_size_and_detects_truncation() {
        let (_dir, root) = fixture();
        let path = root.path.join("file");
        let initial = vec![b'a'; FILE_CHUNK + 1];
        fs::write(&path, &initial).unwrap();
        for shrunk in [false, true] {
            let Body::File(mut file, size) = respond("GET", "/file", &root).body else {
                panic!("expected a file response");
            };
            assert_eq!(size, initial.len() as u64);
            let mut bytes = Vec::new();
            let result = copy_file(&mut file, size, |chunk| {
                bytes.extend_from_slice(chunk);
                if bytes.len() == FILE_CHUNK {
                    let writer = fs::OpenOptions::new().write(true).open(&path)?;
                    writer.set_len(if shrunk { FILE_CHUNK as u64 } else { size + 1 })?;
                }
                Ok(())
            });
            if shrunk {
                assert_eq!(result.unwrap_err().kind(), ErrorKind::UnexpectedEof);
                assert_eq!(bytes.len(), FILE_CHUNK);
            } else {
                result.unwrap();
                assert_eq!(bytes, initial);
                fs::write(&path, &initial).unwrap();
            }
        }
    }
}
