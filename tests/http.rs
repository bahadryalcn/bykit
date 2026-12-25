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
fn serve(response: impl AsRef<[u8]> + Send + 'static) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let request = read_request(&mut stream);
        stream.write_all(response.as_ref()).unwrap();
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

#[test]
fn a_long_body_is_saved_whole_and_its_path_shown() {
    static BIG: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let big = BIG.get_or_init(|| {
        let items: Vec<String> = (0..300)
            .map(|i| format!("{{\"id\":{i},\"name\":\"item {i}\"}}"))
            .collect();
        let body = format!(
            "{{\"access_token\":\"secret-xyz\",\"items\":[{}]}}",
            items.join(",")
        );
        let mut raw = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            body.len()
        )
        .into_bytes();
        raw.extend_from_slice(body.as_bytes());
        raw
    });
    let (base, _) = serve(big);
    let sandbox = Sandbox::new();
    let output = sandbox.run(&["--budget", "600", "http", &format!("{base}/api/items")]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(out.chars().count() <= 700, "{out}");
    let path = out
        .lines()
        .find_map(|line| line.strip_prefix("note: full body saved: "))
        .unwrap_or_else(|| panic!("no saved path: {out}"));
    assert!(
        path.contains("http-kept-") && path.ends_with(".json"),
        "{out}"
    );
    assert!(out.contains(&format!("full body: {path}")), "{out}");
    let saved = std::fs::read_to_string(path).unwrap();
    let value: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(value["items"].as_array().unwrap().len(), 300);
    assert_eq!(value["access_token"], "[redacted]");
    assert!(!saved.contains("secret-xyz"));
    // Displayed paths may use `/` on Windows; compare canonical forms.
    assert!(std::fs::canonicalize(path)
        .unwrap()
        .starts_with(std::fs::canonicalize(sandbox.home.path()).unwrap()));

    // A short body is not saved.
    let (base, _) = serve(
        b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 7\r\n\r\n{\"a\":1}",
    );
    let sandbox = Sandbox::new();
    let output = sandbox.run(&["http", &format!("{base}/")]);
    let out = text(&output);
    assert!(!out.contains("full body"), "{out}");
}

#[test]
fn an_unwritable_log_folder_does_not_fail_the_request() {
    static BIG: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let big = BIG.get_or_init(|| {
        let body: String = (0..1000).map(|i| format!("row {i}\n")).collect();
        let mut raw = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n",
            body.len()
        )
        .into_bytes();
        raw.extend_from_slice(body.as_bytes());
        raw
    });
    let (base, _) = serve(big);
    let sandbox = Sandbox::new();
    // A file where the state folder should be: the log folder cannot be made.
    std::fs::write(sandbox.home.path().join("bykit"), "not a folder").unwrap();
    let output = sandbox.run(&["--all", "http", &format!("{base}/")]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(out.contains("row 999"), "{out}");
    assert!(!out.contains("full body"), "{out}");
}

#[test]
fn truncated_and_malformed_json_never_leak_secrets_or_claim_full_body() {
    // A broken JSON document cannot be safely parsed or persisted.
    static CUT_JSON: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let cut_json = CUT_JSON.get_or_init(|| {
        let items: Vec<String> = (0..500).map(|i| format!("{{\"id\":{i}}}")).collect();
        let partial = format!(
            "{{\"access_token\":\"cut-token-123\",\"nested\":{{\"password\":\"cut-pw-456\",\"apiKey\":991122}},\"items\":[{}],\"refresh_token\":\"tail-cut-789",
            items.join(",")
        );
        let declared = partial.len() + 500;
        let mut raw = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {declared}\r\n\r\n"
        )
        .into_bytes();
        raw.extend_from_slice(partial.as_bytes());
        raw
    });
    let (base, _rx) = serve(cut_json);
    let sandbox = Sandbox::new();
    let output = sandbox.run(&["--budget", "700", "http", &format!("{base}/cut")]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(out.contains("note: body cut off:"), "{out}");
    assert!(!out.contains("full body"), "{out}");
    assert!(out.contains("content withheld"), "{out}");
    assert!(!out.contains("body saved:"), "{out}");
    for secret in ["cut-token-123", "cut-pw-456", "991122", "tail-cut-789"] {
        assert!(!out.contains(secret), "leaked {secret} to stdout: {out}");
    }

    // 2. Malformed/JSON-looking text/plain (>4 KiB, complete transfer, e.g. NDJSON / trailing junk):
    //    must redact output and persisted file.
    static PLAIN_JSON: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let plain_json = PLAIN_JSON.get_or_init(|| {
        let mut body = String::from(
            "{\"access_token\":\"plain-tok-111\",\"author\":\"alice\"}\n\
             {\"client_secret\":\"plain-sec-222\",\"nested\":{\"passwd\":\"plain-pw-333\"}}\n",
        );
        for i in 0..300 {
            body.push_str(&format!("{{\"row\":{i},\"text\":\"padding\"}}\n"));
        }
        body.push_str("{\"session_id\":\"plain-sess-444\"");
        let mut raw = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n",
            body.len()
        )
        .into_bytes();
        raw.extend_from_slice(body.as_bytes());
        raw
    });
    let (base, _rx) = serve(plain_json);
    let sandbox = Sandbox::new();
    let output = sandbox.run(&["--budget", "700", "http", &format!("{base}/plain")]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    let path = out
        .lines()
        .find_map(|line| line.strip_prefix("note: partial body saved: "))
        .unwrap_or_else(|| panic!("no saved path: {out}"));
    let saved = std::fs::read_to_string(path).unwrap();
    for secret in [
        "plain-tok-111",
        "plain-sec-222",
        "plain-pw-333",
        "plain-sess-444",
    ] {
        assert!(!out.contains(secret), "leaked {secret} to stdout: {out}");
        assert!(!saved.contains(secret), "leaked {secret} to saved file");
    }
    assert!(saved.contains("\"author\":\"alice\""));
    assert!(saved.contains("\"access_token\":\"[redacted]\""));
    assert!(saved.contains("\"client_secret\":\"[redacted]\""));
    assert!(saved.contains("\"passwd\":\"[redacted]\""));
    assert!(!saved.contains("session_id"));
    assert!(out.contains("incomplete JSON records withheld"));

    // 3. Short malformed application/json (not persisted): must redact stdout too.
    let (base, _rx) = serve(
        b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 45\r\n\r\n{\"password\":\"short-pw-999\",\"token\":\"short-tk\"",
    );
    let output = Sandbox::new().run(&["http", &format!("{base}/short")]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(out.contains("note: body is not valid JSON"), "{out}");
    assert!(!out.contains("short-pw-999"), "{out}");
    assert!(!out.contains("short-tk"), "{out}");
    assert!(out.contains("content withheld"), "{out}");
}

#[test]
fn over_8mib_json_body_redacts_and_does_not_claim_full_saved() {
    static HUGE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let huge = HUGE.get_or_init(|| {
        const CAP: usize = 8 * 1024 * 1024;
        let prefix = "{\"access_token\":\"huge-secret-xyz\",\"pad\":\"";
        let total = CAP + 128;
        let mut raw = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {total}\r\n\r\n"
        )
        .into_bytes();
        raw.extend_from_slice(prefix.as_bytes());
        raw.resize(raw.len() + (total - prefix.len() - 2), b'x');
        raw.extend_from_slice(b"\"}");
        raw
    });
    let (base, _rx) = serve(huge);
    let sandbox = Sandbox::new();
    let output = sandbox.run(&["--budget", "700", "http", &format!("{base}/huge")]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(out.contains("showing the first 8 MiB"), "{out}");
    assert!(!out.contains("full body"), "{out}");
    assert!(out.contains("content withheld"), "{out}");
    assert!(!out.contains("body saved:"), "{out}");
    assert!(!out.contains("huge-secret-xyz"), "{out}");
}

#[test]
fn partial_plain_text_is_never_labelled_as_a_full_capture() {
    let mut raw = b"HTTP/1.1 200 OK\r\nContent-Length: 7000\r\n\r\n".to_vec();
    raw.extend_from_slice(&[b'x'; 5000]);
    let (base, _rx) = serve(raw);
    let sandbox = Sandbox::new();
    let out = text(&sandbox.run(&["--budget", "700", "http", &base]));
    assert!(!out.contains("full body"));
    let path = out
        .lines()
        .find_map(|line| line.strip_prefix("note: partial body saved: "))
        .unwrap();
    assert_eq!(std::fs::read_to_string(path).unwrap(), "x".repeat(5000));
}

#[test]
fn large_json_object_and_array_emit_bounded_redacted_structural_summaries() {
    // 1. Large JSON object (> 4 KiB) with secrets and many keys.
    let mut obj = serde_json::Map::new();
    obj.insert("access_token".into(), "obj-secret-token-999".into());
    obj.insert(
        "items".into(),
        serde_json::Value::Array(
            (0..200)
                .map(|i| serde_json::json!({"id": i, "title": format!("entry-{i}")}))
                .collect(),
        ),
    );
    for i in 0..40 {
        obj.insert(
            format!("meta_{i:02}"),
            serde_json::json!(format!("value-{i}-{}", "a".repeat(20))),
        );
    }
    let obj_body = serde_json::Value::Object(obj).to_string();
    assert!(obj_body.len() > 4 * 1024);
    let mut raw_obj = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        obj_body.len()
    )
    .into_bytes();
    raw_obj.extend_from_slice(obj_body.as_bytes());
    let (base, _) = serve(raw_obj);
    let sandbox = Sandbox::new();
    let output = sandbox.run(&["http", &format!("{base}/api/object")]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(out.contains("json shape: object (42 keys)"), "{out}");
    assert!(out.contains("access_token: string"), "{out}");
    assert!(
        out.contains("items: array[200] of {id: number, title: string}"),
        "{out}"
    );
    assert!(out.contains("more keys)"), "{out}");
    assert!(out.contains("bykit json "), "{out}");
    assert!(!out.contains("obj-secret-token-999"), "{out}");
    let summary_section = out.split("\n\n").nth(1).unwrap_or("").trim_end();
    assert!(
        !summary_section.is_empty() && summary_section.chars().count() <= 1_500,
        "summary too large ({} chars): {summary_section}",
        summary_section.chars().count()
    );
    let saved_path = out
        .lines()
        .find_map(|l| l.strip_prefix("note: full body saved: "))
        .unwrap_or_else(|| panic!("missing saved path: {out}"));
    let saved_obj = std::fs::read_to_string(saved_path).unwrap();
    assert!(!saved_obj.contains("obj-secret-token-999"));
    assert!(saved_obj.contains("\"[redacted]\""));

    // 2. Large JSON array (> 4 KiB) with secrets inside sampled elements.
    let arr_items: Vec<serde_json::Value> = (0..150)
        .map(|i| {
            serde_json::json!({
                "id": i,
                "user": format!("alice-{i}"),
                "password": format!("arr-secret-pw-{i}"),
                "bio": format!("Bearer arrtokensecret{i:06} {}", "p".repeat(60)),
            })
        })
        .collect();
    let arr_body = serde_json::Value::Array(arr_items).to_string();
    assert!(arr_body.len() > 4 * 1024);
    let mut raw_arr = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        arr_body.len()
    )
    .into_bytes();
    raw_arr.extend_from_slice(arr_body.as_bytes());
    let (base, _) = serve(raw_arr);
    let sandbox = Sandbox::new();
    let output = sandbox.run(&["http", &format!("{base}/api/users")]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(out.contains("json shape: array[150] of {"), "{out}");
    assert!(out.contains("sample[0]:"), "{out}");
    assert!(out.contains("sample[1]:"), "{out}");
    assert!(out.contains("[redacted]"), "{out}");
    assert!(out.contains("bykit json "), "{out}");
    assert!(!out.contains("arr-secret-pw-0"), "{out}");
    assert!(!out.contains("arr-secret-pw-1"), "{out}");
    assert!(!out.contains("arrtokensecret000000"), "{out}");
    let summary_section = out.split("\n\n").nth(1).unwrap_or("").trim_end();
    assert!(
        !summary_section.is_empty() && summary_section.chars().count() <= 1_500,
        "summary too large ({} chars): {summary_section}",
        summary_section.chars().count()
    );
    let saved_path = out
        .lines()
        .find_map(|l| l.strip_prefix("note: full body saved: "))
        .unwrap_or_else(|| panic!("missing saved path: {out}"));
    let saved_arr = std::fs::read_to_string(saved_path).unwrap();
    assert!(!saved_arr.contains("arr-secret-pw-0"));
    assert!(!saved_arr.contains("arrtokensecret000000"));

    // 3. Small JSON (<= 4 KiB) keeps exact pretty-printed output without `json shape:`.
    let (base, _) = serve(
        b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 19\r\n\r\n{\"ok\":true,\"n\":42}\n",
    );
    let output = Sandbox::new().run(&["http", &format!("{base}/small")]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(!out.contains("json shape:"), "{out}");
    assert!(out.contains("\"ok\": true"), "{out}");

    // 4. Large plain text (> 4 KiB) keeps plain text output without `json shape:`.
    let plain_body = "plain log line\n".repeat(400);
    let mut raw_plain = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n",
        plain_body.len()
    )
    .into_bytes();
    raw_plain.extend_from_slice(plain_body.as_bytes());
    let (base, _) = serve(raw_plain);
    let output = Sandbox::new().run(&["http", &format!("{base}/plain")]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(!out.contains("json shape:"), "{out}");
    assert!(out.contains("plain log line"), "{out}");
}

#[test]
fn a_long_json_body_is_printed_when_asked_for_and_an_error_text_always() {
    let answer = |status: &str| {
        let rows: Vec<_> = (0..300).map(|i| serde_json::json!({"id": i})).collect();
        let body = serde_json::json!({
            "error": "validation failed: email is required",
            "count": 300,
            "ok": false,
            "detail": {"code": "E1", "message": "see http://a:hidden-value@h/"},
            "password": "hidden-value",
            "rows": rows,
        })
        .to_string();
        assert!(body.len() > 3_000);
        serve(format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ))
        .0
    };
    let run = |args: &[&str], base: &str| {
        let url = format!("{base}/");
        let args: Vec<&str> = args.iter().copied().chain(["http", &url]).collect();
        let output = Sandbox::new().run(&args);
        let out = text(&output);
        assert!(!out.contains("hidden-value"), "{out}");
        out
    };
    let out = run(&[], &answer("422 Unprocessable Entity"));
    assert!(
        out.contains("  error: \"validation failed: email is required\"\n  count: 300\n  ok: false\n  detail: { code: \"E1\", message: \"see http://[redacted]@h/\" }\n  password: string\n  rows: array[300]"),
        "{out}"
    );
    let out = run(&[], &answer("200 OK"));
    assert!(out.contains("  error: string\n  count: 300\n"), "{out}");

    let out = run(&["--all"], &answer("422 Unprocessable Entity"));
    assert!(!out.contains("json shape"), "{out}");
    assert!(
        out.contains("\"id\": 299") && out.contains("[redacted]"),
        "{out}"
    );
    let out = run(&["--budget", "900"], &answer("200 OK"));
    assert!(out.contains("\"error\": \"validation failed"), "{out}");
    assert!(
        out.contains("page 1/") && out.contains("next: --page 2"),
        "{out}"
    );
    let out = run(&["--json", "--all"], &answer("200 OK"));
    assert!(out.contains("\\\"id\\\": 299"), "{out}");
}
