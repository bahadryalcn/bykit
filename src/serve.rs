//! A static file server for fixtures: 127.0.0.1 only, GET/HEAD, nothing outside the root.
use crate::{failed, files, input, Result};
use std::{
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

/// Serve `dir` until killed, or for `seconds`. The URL is printed (and flushed) at once so a
/// caller running this in the background can read it from the first line.
pub fn run(dir: &Path, port: u16, seconds: Option<u64>) -> Result<String> {
    let root = fs::canonicalize(dir).map_err(|e| input(format!("{}: {e}", files::display(dir))))?;
    if !root.is_dir() {
        return Err(input(format!("{} is not a directory", files::display(dir))));
    }
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|e| failed(format!("cannot listen on 127.0.0.1:{port}: {e}")))?;
    let port = listener.local_addr()?.port();
    {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "http://127.0.0.1:{port}/");
        let _ = writeln!(
            out,
            "serving {} {}",
            files::display(dir),
            seconds.map_or("until stopped".to_owned(), |s| format!("for {s}s"))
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
                    if handle(stream, &root).is_ok() {
                        served.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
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

fn handle(mut stream: TcpStream, root: &Path) -> std::io::Result<()> {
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
    let response = respond(method, target, root);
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

/// The response for one request; pure apart from reading files under `root`.
pub fn respond(method: &str, target: &str, root: &Path) -> Response {
    if method != "GET" && method != "HEAD" {
        return plain("405 Method Not Allowed");
    }
    let path = target.split(['?', '#']).next().unwrap_or("/");
    let Some(path) = percent_decode(path).filter(|p| p.starts_with('/')) else {
        return plain("400 Bad Request");
    };
    let Some(file) = resolve(root, &path) else {
        return plain("404 Not Found");
    };
    if file.is_dir() {
        if !path.ends_with('/') {
            let mut location = format!("{path}/");
            if let Some(query) = target.split_once('?').map(|(_, q)| q) {
                location = format!("{location}?{query}");
            }
            return Response {
                location: Some(location),
                ..plain("301 Moved Permanently")
            };
        }
        return match resolve(root, &format!("{path}index.html")) {
            Some(index) if index.is_file() => file_response(&index),
            _ => plain("404 Not Found"),
        };
    }
    file_response(&file)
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

/// `root` joined with a URL path, or `None` when a segment could climb out (`..`, a drive or
/// a backslash) or the canonical result (symlinks followed) leaves `root`.
pub fn resolve(root: &Path, url_path: &str) -> Option<PathBuf> {
    let mut path = root.to_path_buf();
    for segment in url_path.split('/') {
        match segment {
            "" | "." => {}
            ".." => return None,
            s if s.contains(['\\', ':', '\0']) => return None,
            s => path.push(s),
        }
    }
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
    }
}
