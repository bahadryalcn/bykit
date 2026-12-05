use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    process::Output,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use tempfile::{tempdir, TempDir};

struct Sandbox {
    root: TempDir,
    home: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
        }
    }

    fn run(&self, args: &[&str]) -> Output {
        std::process::Command::new(env!("CARGO_BIN_EXE_bykit"))
            .current_dir(self.root.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .args(args)
            .output()
            .unwrap()
    }
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// Reads one request: head, then a Content-Length body.
fn read_request(stream: &mut TcpStream) -> String {
    let mut data = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&data[..end]).to_lowercase();
            let length = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .map_or(0, |n| n.trim().parse::<usize>().unwrap());
            if data.len() >= end + 4 + length {
                break;
            }
        }
        let n = stream.read(&mut chunk).unwrap();
        if n == 0 {
            break;
        }
        data.extend_from_slice(&chunk[..n]);
    }
    String::from_utf8_lossy(&data).into_owned()
}

/// A one-shot server: answers the first request with `response` and sends the request
/// it got back through the channel.
fn serve(response: &'static [u8]) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let request = read_request(&mut stream);
        stream.write_all(response).unwrap();
        let _ = stream.shutdown(std::net::Shutdown::Write);
        send.send(request).unwrap();
    });
    (base, receive)
}

#[test]
fn get_prints_status_key_headers_and_pretty_json() {
    let (base, request) = serve(
        b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nX-Powered-By: test\r\nContent-Length: 44\r\n\r\n{\"items\":[1,2],\"access_token\":\"secret-xyz\"}\n",
    );
    let output = Sandbox::new().run(&["http", &format!("{base}/api/items?x=1")]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    let first = out.lines().next().unwrap();
    assert!(first.starts_with("HTTP 200 OK · "), "{out}");
    assert!(first.ends_with(" ms · 44 bytes"), "{out}");
    assert!(out.contains("\ncontent-type: application/json\n"), "{out}");
    assert!(!out.contains("x-powered-by"), "{out}");
    assert!(
        out.contains("\n\n{\n  \"items\": [\n    1,\n    2\n  ],"),
        "{out}"
    );
    assert!(out.contains("\"access_token\": \"[redacted]\""), "{out}");
    assert!(!out.contains("secret-xyz"), "{out}");
    let request = request.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(
        request.starts_with("GET /api/items?x=1 HTTP/1.1\r\n"),
        "{request}"
    );
    assert!(
        request.contains(&format!("Host: {}\r\n", &base[7..])),
        "{request}"
    );
    assert!(request.contains("Connection: close\r\n"), "{request}");
}

#[test]
fn post_json_body_and_headers_are_sent_and_secrets_hidden() {
    let (base, request) = serve(
        b"HTTP/1.1 201 Created\r\nLocation: /api/items/7?token=abc\r\nSet-Cookie: sid=s3cr3t; Path=/; HttpOnly\r\nContent-Length: 0\r\n\r\n",
    );
    let output = Sandbox::new().run(&[
        "http",
        "POST",
        &format!("{base}/api/items"),
        "--json-body",
        r#"{"name":"a"}"#,
        "--header",
        "Authorization: Bearer abcdefghijklmnop",
        "-H",
        "X-Trace: 9",
    ]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(out.starts_with("HTTP 201 Created · "), "{out}");
    assert!(
        out.contains("location: /api/items/7?token=[redacted]"),
        "{out}"
    );
    assert!(
        out.contains("set-cookie: sid=[redacted]; Path=/; HttpOnly"),
        "{out}"
    );
    assert!(
        !out.contains("s3cr3t") && !out.contains("abcdefghijklmnop"),
        "{out}"
    );
    let request = request.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(
        request.starts_with("POST /api/items HTTP/1.1\r\n"),
        "{request}"
    );
    assert!(
        request.contains("Content-Type: application/json\r\n"),
        "{request}"
    );
    assert!(
        request.contains("Authorization: Bearer abcdefghijklmnop\r\n"),
        "{request}"
    );
    assert!(request.contains("X-Trace: 9\r\n"), "{request}");
    assert!(request.ends_with("\r\n\r\n{\"name\":\"a\"}"), "{request}");
}

#[test]
fn chunked_and_close_delimited_bodies() {
    let (base, _) = serve(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nTransfer-Encoding: chunked\r\n\r\n6\r\nhello \r\n5\r\nworld\r\n0\r\n\r\n",
    );
    let output = Sandbox::new().run(&["http", &format!("{base}/")]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(
        out.contains("· 11 bytes\ncontent-type: text/plain\n\nhello world"),
        "{out}"
    );

    let (base, _) = serve(b"HTTP/1.0 404 Not Found\r\n\r\nno such page\n");
    let output = Sandbox::new().run(&["http", &format!("{base}/missing")]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(out.starts_with("HTTP 404 Not Found · "), "{out}");
    assert!(out.contains("\n\nno such page"), "{out}");
}

#[test]
fn a_cut_off_body_is_shown_with_a_note() {
    let (base, _) = serve(b"HTTP/1.1 200 OK\r\nContent-Length: 50\r\n\r\npartial");
    let output = Sandbox::new().run(&["http", &format!("{base}/")]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(
        out.contains("note: body cut off: got 7 of 50 bytes"),
        "{out}"
    );
    assert!(out.contains("\n\npartial"), "{out}");
}

#[test]
fn remote_hosts_are_refused_before_connecting() {
    let s = Sandbox::new();
    for url in [
        "http://example.com/",
        "http://192.168.1.10:8080/api",
        "http://127.0.0.1.nip.io/",
    ] {
        let output = s.run(&["http", url, "-H", "Authorization: Bearer topsecret"]);
        let out = text(&output);
        assert_eq!(output.status.code(), Some(2), "{url}: {out}");
        assert!(out.contains("refusing non-loopback host"), "{out}");
        assert!(!out.contains("topsecret"), "{out}");
    }
    let output = s.run(&["http", "https://127.0.0.1/"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output).contains("https:// is not supported"));
}

#[test]
fn connection_refused_and_timeout_exit_1() {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let output = Sandbox::new().run(&["http", &format!("http://127.0.0.1:{port}/")]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(out.contains("cannot connect to 127.0.0.1:"), "{out}");

    // Accepts, never answers.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let holder = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        thread::sleep(Duration::from_secs(3));
        drop(stream);
    });
    let start = Instant::now();
    let output = Sandbox::new().run(&[
        "http",
        &format!("http://127.0.0.1:{port}/slow"),
        "--timeout",
        "0.5",
    ]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(
        out.contains("timed out after 0.5s waiting for the response headers"),
        "{out}"
    );
    assert!(start.elapsed() < Duration::from_secs(3), "{out}");
    holder.join().unwrap();
}

#[test]
fn global_json_and_paging_apply() {
    let (base, _) = serve(
        b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 7\r\n\r\n{\"a\":1}",
    );
    let output = Sandbox::new().run(&["--json", "http", &format!("{base}/")]);
    let out = String::from_utf8_lossy(&output.stdout).into_owned();
    assert_eq!(output.status.code(), Some(0), "{out}");
    let value: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    let rendered = value.to_string();
    assert!(rendered.contains("HTTP 200 OK"), "{rendered}");

    static BIG: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let big = BIG.get_or_init(|| {
        let body: String = (0..400).map(|i| format!("line {i}\n")).collect();
        let mut raw = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n",
            body.len()
        )
        .into_bytes();
        raw.extend_from_slice(body.as_bytes());
        raw
    });
    let (base, _) = serve(big);
    let output = Sandbox::new().run(&["--budget", "400", "http", &format!("{base}/")]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(out.chars().count() <= 420, "{out}");
    assert!(out.contains("page 1/") && out.contains("HTTP 200"), "{out}");
    assert!(out.contains("next: --page 2"), "{out}");

    // Page 2 of a POST would send it again.
    let output = Sandbox::new().run(&[
        "--page",
        "2",
        "http",
        "POST",
        "http://127.0.0.1:9/",
        "--body",
        "x",
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output).contains("--page sends the POST request again"));
}
