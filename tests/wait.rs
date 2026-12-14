use std::{
    io::{Read, Write},
    net::TcpListener,
    process::Output,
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
    fn run(&self, args: &[&str]) -> (Output, Duration) {
        let start = Instant::now();
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_bykit"))
            .current_dir(self.root.path())
            .env("APPDATA", self.home.path())
            .env_remove("BYKIT_STATS")
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .arg("wait")
            .args(args)
            .output()
            .unwrap();
        (output, start.elapsed())
    }
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// A port nothing listens on: bind an ephemeral port, then release it.
fn closed_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[test]
fn listening_port_is_ready_quickly() {
    let s = Sandbox::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    for target in [port.clone(), format!(":{port}")] {
        let (output, took) = s.run(&[&target]);
        let out = text(&output);
        assert_eq!(output.status.code(), Some(0), "{out}");
        assert!(
            out.starts_with(&format!("ready: port {port} after ")),
            "{out}"
        );
        assert!(took < Duration::from_secs(1), "{took:?}");
    }
}

#[test]
fn wait_match_tail_keeps_the_readiness_line_and_recent_context() {
    let sandbox = Sandbox::new();
    std::fs::write(
        sandbox.root.path().join("server.log"),
        "booting\r\nready\r\nrequest one\r\nrequest two",
    )
    .unwrap();
    let (output, _) = sandbox.run(&["server.log", "--match", "^ready$", "--tail", "2"]);
    let out = text(&output);
    assert!(output.status.success(), "{out}");
    assert!(
        out.starts_with("ready: server.log (line 2: ready)"),
        "{out}"
    );
    assert!(
        out.contains("tail: server.log (last 2 lines)\nrequest one\nrequest two"),
        "{out}"
    );
    assert!(!out.contains("booting"), "{out}");
}

#[test]
fn wait_match_timeout_shows_a_bounded_tail() {
    let sandbox = Sandbox::new();
    std::fs::write(
        sandbox.root.path().join("server.log"),
        format!("{}\nrecent log line", "old log line\n".repeat(6_000)),
    )
    .unwrap();
    let (output, _) = sandbox.run(&[
        "server.log",
        "--match",
        "^ready$",
        "--tail",
        "1",
        "--timeout",
        "0.1",
    ]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(out.contains("no matching line yet"), "{out}");
    assert!(
        out.contains("tail: server.log (last 1 line, limited to final 64 KiB)\nrecent log line"),
        "{out}"
    );
    assert!(!out.contains("old log line"), "{out}");
    for (args, expected) in [
        (&["server.log", "--tail", "2"][..], "--match"),
        (
            &["server.log", "--match", "ready", "--tail", "0"][..],
            "between 1 and 100",
        ),
    ] {
        let (output, _) = sandbox.run(args);
        let out = text(&output);
        assert_eq!(output.status.code(), Some(2), "{out}");
        assert!(out.contains(expected), "{out}");
    }
}

#[test]
fn wait_tail_keeps_a_complete_line_at_the_window_boundary() {
    let sandbox = Sandbox::new();
    let first = "at the boundary\n";
    let last = "x".repeat(64 * 1024 - first.len() - 1);
    std::fs::write(
        sandbox.root.path().join("server.log"),
        format!("ready\n{first}{last}\n"),
    )
    .unwrap();
    let (output, _) = sandbox.run(&["server.log", "--match", "^ready$", "--tail", "2"]);
    let out = text(&output);
    assert!(output.status.success(), "{out}");
    assert!(
        out.contains("tail: server.log (last 2 lines, limited to final 64 KiB)\nat the boundary\n"),
        "{out}"
    );
}

#[test]
fn http_target_reports_status() {
    let s = Sandbox::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut request = Vec::new();
            let mut buf = [0u8; 1024];
            while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                match stream.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => request.extend_from_slice(&buf[..n]),
                }
            }
            let request = String::from_utf8_lossy(&request);
            assert!(request.starts_with("GET /health HTTP/1.1\r\n"), "{request}");
            assert!(
                request.contains(&format!("Host: 127.0.0.1:{port}\r\n")),
                "{request}"
            );
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
        }
    });
    let url = format!("http://127.0.0.1:{port}/health");
    let (output, _) = s.run(&[&url]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(
        out.starts_with(&format!("ready: {url} (200) after ")),
        "{out}"
    );
}

#[test]
fn http_server_error_is_not_ready() {
    let s = Sandbox::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            let _ =
                stream.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n");
        }
    });
    let url = format!("http://127.0.0.1:{port}/");
    let (output, _) = s.run(&[&url, "--timeout", "1"]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert_eq!(
        out.trim_end(),
        format!("not ready after 1s: {url} (status 503)")
    );
}

#[test]
fn closed_port_times_out() {
    let s = Sandbox::new();
    let port = closed_port();
    let (output, took) = s.run(&[&port.to_string(), "--timeout", "1"]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(
        out.starts_with(&format!("not ready after 1s: port {port} (")),
        "{out}"
    );
    assert!(
        took >= Duration::from_millis(900) && took < Duration::from_secs(3),
        "{took:?}"
    );
}

#[test]
fn only_targets_not_ready_are_listed() {
    let s = Sandbox::new();
    std::fs::write(s.root.path().join("here.txt"), "").unwrap();
    let (output, _) = s.run(&["here.txt", "absent.txt", "--timeout", "0.3"]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert_eq!(out.trim_end(), "not ready after 0.3s: absent.txt (missing)");
}

#[test]
fn file_appearing_mid_wait_is_ready() {
    let s = Sandbox::new();
    let path = s.root.path().join("dist/index.html");
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "<html>").unwrap();
    });
    let (output, took) = s.run(&["dist/index.html", "--timeout", "10"]);
    writer.join().unwrap();
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(out.starts_with("ready: dist/index.html after 0."), "{out}");
    assert!(took >= Duration::from_millis(300), "{took:?}");
}

/// A server that starts listening mid-wait is seen within a few short polls. Windows answers
/// a refused loopback connect only after ~2 s, and each check used to wait 1 s for it.
#[test]
fn a_late_listener_is_found_promptly() {
    let s = Sandbox::new();
    let port = closed_port();
    let server = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
        let bound = Instant::now();
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 1024];
        let _ = stream.read(&mut buf);
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
        bound
    });
    let url = format!("http://127.0.0.1:{port}/");
    let (output, _) = s.run(&[&url, "--timeout", "10"]);
    let done = Instant::now();
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    let lag = done - server.join().unwrap();
    assert!(lag < Duration::from_millis(300), "{lag:?}: {out}");
}

#[test]
fn several_targets_print_in_order() {
    let s = Sandbox::new();
    std::fs::write(s.root.path().join("a.txt"), "").unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let (output, _) = s.run(&["a.txt", &port]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert!(lines[0].starts_with("ready: a.txt after "), "{out}");
    assert!(
        lines[1].starts_with(&format!("ready: port {port} after ")),
        "{out}"
    );
}

#[test]
fn invalid_input_exits_2() {
    let s = Sandbox::new();
    for args in [
        vec!["5173", "--timeout", "0"],
        vec!["5173", "--timeout", "-1"],
        vec![],
        vec!["70000"],
        vec!["ftp://example.com/"],
    ] {
        let (output, took) = s.run(&args);
        let out = text(&output);
        assert_eq!(output.status.code(), Some(2), "{args:?}: {out}");
        assert!(out.starts_with("error: "), "{args:?}: {out}");
        assert!(took < Duration::from_secs(2), "{args:?}: {took:?}");
    }
    let (output, _) = s.run(&["5173", "--timeout", "0"]);
    assert!(text(&output).contains("--timeout must be positive seconds"));
    let (output, _) = s.run(&[]);
    assert!(text(&output).contains("at least one target"));
}

#[test]
fn wait_is_logged_without_a_page() {
    let s = Sandbox::new();
    std::fs::write(s.root.path().join("a.txt"), "").unwrap();
    let (output, _) = s.run(&["a.txt"]);
    assert_eq!(output.status.code(), Some(0));
    let stats = std::fs::read_to_string(s.home.path().join("bykit/stats.jsonl")).unwrap();
    let row: serde_json::Value = serde_json::from_str(stats.lines().last().unwrap()).unwrap();
    assert_eq!(row["cmd"], "wait");
    assert_eq!(row["exit"], 0);
    assert!(row["page"].is_null(), "{row}");
}

#[test]
fn http_path_and_query_are_percent_encoded() {
    let s = Sandbox::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut request = Vec::new();
            let mut buf = [0u8; 1024];
            while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                match stream.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => request.extend_from_slice(&buf[..n]),
                }
            }
            let line = String::from_utf8_lossy(&request)
                .lines()
                .next()
                .unwrap_or_default()
                .to_owned();
            let _ = send.send(line);
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
        }
    });
    let url = format!("http://127.0.0.1:{port}/a b/ü%2F%zz?q=x y&r=1#frag");
    let (output, _) = s.run(&[&url]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output));
    assert_eq!(
        receive.recv_timeout(Duration::from_secs(5)).unwrap(),
        "GET /a%20b/%C3%BC%2F%25zz?q=x%20y&r=1 HTTP/1.1"
    );
}

#[test]
fn control_characters_in_a_url_exit_2() {
    let s = Sandbox::new();
    for url in [
        "http://127.0.0.1:1/a\r\nX-Injected: 1",
        "http://127.0.0.1:1/a\nb",
        "https://127.0.0.1:1/\t",
    ] {
        let (output, took) = s.run(&[url]);
        let out = text(&output);
        assert_eq!(output.status.code(), Some(2), "{url:?}: {out}");
        assert!(out.starts_with("error: invalid URL"), "{url:?}: {out}");
        assert!(out.contains("control characters"), "{url:?}: {out}");
        assert!(took < Duration::from_secs(2), "{url:?}: {took:?}");
    }
}
