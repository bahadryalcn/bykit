//! A static file server for fixtures: 127.0.0.1 only, GET/HEAD, nothing outside the root.
use crate::{failed, files, input, Result};
use std::{
    fs,
    io::{ErrorKind, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

/// Serve `dir` until killed, or for `seconds`. The URL is printed (and flushed) at once so a
/// caller running this in the background can read it from the first line. With `spa`, page
/// navigations that find nothing get the root's `index.html`.
pub fn run(dir: &Path, port: u16, seconds: Option<u64>, spa: bool) -> Result<String> {
    let root = fs::canonicalize(dir).map_err(|e| input(format!("{}: {e}", files::display(dir))))?;
    if !root.is_dir() {
        return Err(input(format!("{} is not a directory", files::display(dir))));
    }
    if spa && index(&root, "").is_none() {
        return Err(input(format!(
            "--spa needs an index.html file in {}",
            files::display(dir)
        )));
    }
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|e| failed(format!("cannot listen on 127.0.0.1:{port}: {e}")))?;
    let port = listener.local_addr()?.port();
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
    let served = Arc::new(AtomicUsize::new(0));
    let deadline = seconds.map(|s| Instant::now() + Duration::from_secs(s));
    if deadline.is_some() {
        listener.set_nonblocking(true)?;
    }
    loop {
        if deadline.is_some_and(|d| Instant::now() >= d) {
            break;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                let (root, served) = (root.clone(), Arc::clone(&served));
                std::thread::spawn(move || {
                    let _ = stream.set_nonblocking(false);
                    if handle(stream, &root, spa).is_ok() {
                        served.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => return Err(failed(format!("accept failed: {e}"))),
        }
    }
    Ok(format!(
        "stopped after {}s: {} requests",
        seconds.unwrap_or_default(),
        served.load(Ordering::Relaxed)
    ))
}

fn handle(mut stream: TcpStream, root: &Path, spa: bool) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut request = Vec::new();
    let mut buffer = [0u8; 4096];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        let read = stream.read(&mut buffer)?;
        if read == 0 || request.len() > 16 * 1024 {
            break;
        }
        request.extend_from_slice(&buffer[..read]);
    }
    let head = String::from_utf8_lossy(&request);
    let mut parts = head.lines().next().unwrap_or_default().split_whitespace();
    let (method, target) = (
        parts.next().unwrap_or_default(),
        parts.next().unwrap_or("/"),
    );
    let response = respond(method, target, root, spa && accepts_html(&head));
    let mut bytes = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n",
        response.status,
        response.content_type,
        response.body.len()
    );
    if let Some(location) = &response.location {
        bytes.push_str(&format!("Location: {location}\r\n"));
    }
    bytes.push_str("\r\n");
    stream.write_all(bytes.as_bytes())?;
    if method != "HEAD" {
        stream.write_all(&response.body)?;
    }
    stream.flush()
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

pub struct Response {
    pub status: &'static str,
    pub content_type: &'static str,
    pub body: Vec<u8>,
    pub location: Option<String>,
}

fn plain(status: &'static str) -> Response {
    Response {
        status,
        content_type: "text/plain; charset=utf-8",
        body: status.as_bytes().to_vec(),
        location: None,
    }
}

/// The response for one request; pure apart from reading files under `root`. With
/// `fallback`, a page route that finds nothing gets the root's `index.html`.
pub fn respond(method: &str, target: &str, root: &Path, fallback: bool) -> Response {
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
    let found = resolve(root, &path);
    let is_dir = found.as_ref().is_some_and(|file| file.is_dir());
    let nothing_there = || {
        if is_dir {
            // Its own index.html is what would be served.
            is_missing(root, &format!("{path}/index.html"))
        } else {
            found.is_none() && is_missing(root, &path)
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
    file.map_or_else(|| plain("404 Not Found"), |file| file_response(&file))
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
fn index(root: &Path, url_path: &str) -> Option<PathBuf> {
    resolve(root, &format!("{url_path}/index.html")).filter(|file| file.is_file())
}

fn file_response(file: &Path) -> Response {
    match fs::read(file) {
        Ok(body) => Response {
            status: "200 OK",
            content_type: mime(file),
            body,
            location: None,
        },
        Err(_) => plain("404 Not Found"),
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

/// `root` joined with a URL path, or `None` when the path is not safe (`segments`), nothing
/// is there, or the canonical result (symlinks followed) leaves `root`.
pub fn resolve(root: &Path, url_path: &str) -> Option<PathBuf> {
    let mut path = root.to_path_buf();
    path.extend(segments(url_path)?);
    let canonical = fs::canonicalize(&path).ok()?;
    canonical.starts_with(root).then_some(canonical)
}

pub fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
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

pub fn mime(path: &Path) -> &'static str {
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

    fn respond(method: &str, target: &str, root: &Path) -> Response {
        super::respond(method, target, root, false)
    }

    fn fixture() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("site");
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("index.html"), "<h1>home</h1>").unwrap();
        fs::write(root.join("app.js"), "console.log(1)").unwrap();
        fs::write(root.join("sub/index.html"), "sub").unwrap();
        fs::write(root.join("a b.txt"), "spaced").unwrap();
        fs::write(dir.path().join("secret.txt"), "secret").unwrap();
        let root = fs::canonicalize(root).unwrap();
        (dir, root)
    }

    #[test]
    fn serves_files_index_and_redirects_directories() {
        let (_dir, root) = fixture();
        let home = respond("GET", "/", &root);
        assert_eq!(
            (home.status, home.body.as_slice()),
            ("200 OK", &b"<h1>home</h1>"[..])
        );
        assert_eq!(home.content_type, "text/html; charset=utf-8");
        let js = respond("GET", "/app.js?v=1", &root);
        assert_eq!(js.content_type, "text/javascript; charset=utf-8");
        let sub = respond("GET", "/sub?x=1", &root);
        assert_eq!(sub.status, "301 Moved Permanently");
        assert_eq!(sub.location.as_deref(), Some("/sub/?x=1"));
        assert_eq!(respond("GET", "/sub/", &root).body, b"sub");
        assert_eq!(respond("GET", "/a%20b.txt", &root).body, b"spaced");
        assert_eq!(respond("GET", "/nope", &root).status, "404 Not Found");
        assert_eq!(respond("POST", "/", &root).status, "405 Method Not Allowed");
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
            assert_ne!(response.body, b"secret", "{target}");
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
}
