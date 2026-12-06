//! `serve`, `port` and `page` against a real local server; `page` skips without a browser.
use assert_cmd::cargo::cargo_bin_cmd;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::Path,
    process::{Child, Command, Stdio},
};
use tempfile::tempdir;

const PAGE: &str = r#"<!doctype html><meta charset=utf-8><title>Fixture</title>
<h1>Hello</h1><button id=go onclick="document.body.insertAdjacentHTML('beforeend','<p class=done>clicked</p>')">go</button>
<link rel=stylesheet href=missing.css>
<script>console.warn('careful', 2); setTimeout(() => { throw new Error('late failure') }, 0)</script>"#;

fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    for attempt in 0..2 {
        let output = cargo_bin_cmd!("bykit")
            .current_dir(dir)
            .env("LOCALAPPDATA", dir.join("state"))
            .env("XDG_STATE_HOME", dir.join("state"))
            .env("APPDATA", dir.join("config"))
            .env("XDG_CONFIG_HOME", dir.join("config"))
            .env("BYKIT_STATS", "off")
            .args(args)
            .output()
            .unwrap();
        let result = (
            output.status.code().unwrap_or(-1),
            format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ),
        );
        if attempt == 1 || !result.1.contains("browser DevTools handshake failed") {
            return result;
        }
    }
    unreachable!()
}

/// `bykit serve` in the background; killed on drop.
struct Server {
    child: Child,
    url: String,
}

impl Server {
    fn start(dir: &Path, extra: &[&str]) -> Self {
        let mut child = Command::new(assert_cmd::cargo::cargo_bin!("bykit"))
            .current_dir(dir)
            .env("LOCALAPPDATA", dir.join("state"))
            .env("XDG_STATE_HOME", dir.join("state"))
            .env("APPDATA", dir.join("config"))
            .env("XDG_CONFIG_HOME", dir.join("config"))
            .env("BYKIT_STATS", "off")
            .args(["serve", "site"])
            .args(extra)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut first = String::new();
        BufReader::new(child.stdout.as_mut().unwrap())
            .read_line(&mut first)
            .unwrap();
        let url = first.trim().to_owned();
        assert!(url.starts_with("http://127.0.0.1:"), "{url}");
        Self { child, url }
    }

    fn port(&self) -> String {
        self.url
            .trim_end_matches('/')
            .rsplit(':')
            .next()
            .unwrap()
            .to_owned()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn get(server: &Server, target: &str) -> String {
    let mut stream = TcpStream::connect(
        server
            .url
            .trim_start_matches("http://")
            .trim_end_matches('/'),
    )
    .unwrap();
    let timeout = Some(std::time::Duration::from_secs(10));
    stream.set_read_timeout(timeout).unwrap();
    stream.set_write_timeout(timeout).unwrap();
    write!(stream, "GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

fn site(dir: &Path) {
    std::fs::create_dir_all(dir.join("site/sub")).unwrap();
    std::fs::write(dir.join("site/index.html"), PAGE).unwrap();
    std::fs::write(dir.join("site/app.js"), "export const a = 1;").unwrap();
    std::fs::write(dir.join("secret.txt"), "top secret").unwrap();
}

#[test]
fn serve_answers_over_http_and_stays_inside_its_root() {
    let dir = tempdir().unwrap();
    site(dir.path());
    let server = Server::start(dir.path(), &[]);
    let home = get(&server, "/");
    assert!(home.starts_with("HTTP/1.1 200 OK\r\n"), "{home}");
    assert!(
        home.contains("Content-Type: text/html; charset=utf-8\r\n"),
        "{home}"
    );
    assert!(home.ends_with(PAGE), "{home}");
    let js = get(&server, "/app.js");
    assert!(js.contains("Content-Type: text/javascript"), "{js}");
    assert!(get(&server, "/sub").starts_with("HTTP/1.1 301"));
    for target in ["/../secret.txt", "/%2e%2e/secret.txt", "/..%5csecret.txt"] {
        let response = get(&server, target);
        assert!(!response.contains("top secret"), "{target}: {response}");
    }
}

#[test]
fn serve_for_stops_on_its_own() {
    let dir = tempdir().unwrap();
    site(dir.path());
    let (code, text) = run(dir.path(), &["serve", "site", "--for", "1"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.starts_with("http://127.0.0.1:"), "{text}");
    assert!(text.contains("stopped after 1s: 0 requests"), "{text}");
    let (code, text) = run(dir.path(), &["serve", "missing"]);
    assert_eq!(code, 2, "{text}");
}

#[test]
fn port_finds_and_kills_the_listener() {
    let dir = tempdir().unwrap();
    site(dir.path());
    let mut server = Server::start(dir.path(), &[]);
    let port = server.port();
    let (code, text) = run(dir.path(), &["port", &port]);
    assert_eq!(code, 0, "{text}");
    let pid = server.child.id();
    assert!(
        text.starts_with(&format!("port {port}: pid {pid} bykit")),
        "{text}"
    );
    let (code, text) = run(dir.path(), &["port", &port, "--kill"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.starts_with(&format!("port {port}: killed pid {pid} bykit")),
        "{text}"
    );
    assert!(
        text.trim_end().ends_with(" and its children, now free"),
        "{text}"
    );
    assert!(server.child.wait().is_ok());
    let (_, text) = run(dir.path(), &["port", &port]);
    assert_eq!(text.trim(), format!("port {port}: free"));
    let (code, _) = run(dir.path(), &["port", "0"]);
    assert_eq!(code, 2);
}

fn browser_available() -> bool {
    // A temp directory, so the probe's stats log never lands in the repository.
    let probe = tempdir().unwrap();
    let (_, text) = run(
        probe.path(),
        &[
            "page",
            "file:///nonexistent-bykit-probe.html",
            "--timeout",
            "1",
        ],
    );
    let available = !text.contains("no Chromium-family browser found");
    assert!(
        available || std::env::var_os("BYKIT_REQUIRE_BROWSER").is_none(),
        "BYKIT_REQUIRE_BROWSER is set but no Chromium-family browser was found"
    );
    available
}

#[test]
fn page_reads_text_console_eval_and_html_after_clicks() {
    if !browser_available() {
        eprintln!("skipped: no Chromium-family browser");
        return;
    }
    let dir = tempdir().unwrap();
    site(dir.path());
    let server = Server::start(dir.path(), &[]);
    let (code, text) = run(
        dir.path(),
        &[
            "page",
            &server.url,
            "--console",
            "--click",
            "#go",
            "--wait-for",
            ".done",
            "--text",
        ],
    );
    assert_eq!(code, 0, "{text}");
    let mut lines = text.lines();
    assert_eq!(
        lines.next().unwrap(),
        format!("Fixture · {} · 1280×900", server.url)
    );
    assert!(text.contains("--- console: 3 ---"), "{text}");
    assert!(text.contains("warning: careful 2"), "{text}");
    assert!(text.contains("exception: Error: late failure"), "{text}");
    assert!(text.contains("(missing.css)"), "{text}");
    assert!(!text.contains("favicon"), "{text}");
    assert!(text.contains("--- text body ---\nHello\ngo"), "{text}");
    assert!(text.trim_end().ends_with("clicked"), "{text}");

    let (_, text) = run(
        dir.path(),
        &[
            "page",
            &server.url,
            "--eval",
            "Promise.resolve({n: document.querySelectorAll('h1').length})",
        ],
    );
    assert!(text.ends_with("--- eval ---\n{\"n\":1}\n"), "{text}");
    let (_, text) = run(
        dir.path(),
        &[
            "page",
            &server.url,
            "--html",
            "h1",
            "--theme",
            "dark",
            "--size",
            "800x600",
        ],
    );
    assert!(
        text.contains("· 800×600\n--- html h1 ---\n<h1>Hello</h1>"),
        "{text}"
    );

    let (code, text) = run(dir.path(), &["page", &server.url, "--text", "#absent"]);
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("--text: no element matches #absent"),
        "{text}"
    );
    let (code, text) = run(
        dir.path(),
        &["page", &server.url, "--click", "#absent", "--timeout", "8"],
    );
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("--click #absent: no element matched within 8s"),
        "{text}"
    );
    let (code, text) = run(
        dir.path(),
        &["page", &server.url, "--eval", "missingFunction()"],
    );
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("page script failed: ReferenceError"),
        "{text}"
    );
    let (code, _) = run(dir.path(), &["page", "not-a-url"]);
    assert_eq!(code, 2);
}
