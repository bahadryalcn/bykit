//! `serve` redirects and `--spa` over raw sockets, so that no HTTP client changes a path
//! first, and `shot --crop` with huge numbers.
use assert_cmd::cargo::cargo_bin_cmd;
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};
use tempfile::{tempdir, TempDir};

const HTML: &str = "Accept: text/html,application/xhtml+xml,*/*;q=0.8\r\n";
const APP: &str = "<h1>app</h1>";

fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    let output = cargo_bin_cmd!("bykit")
        .current_dir(dir)
        .env("LOCALAPPDATA", dir.join("state"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .env("APPDATA", dir.join("config"))
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("BYKIT_STATS", "off")
        // `serve` would otherwise run forever if it wrongly starts.
        .timeout(Duration::from_secs(20))
        .args(args)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.code().unwrap_or(-1), text)
}

/// `bykit serve site` in the background; killed on drop. `--for` ends it even if the test
/// process is killed.
struct Server {
    child: Child,
    address: String,
    serving: String,
}

impl Server {
    fn start(dir: &Path, extra: &[&str]) -> Self {
        let child = Command::new(assert_cmd::cargo::cargo_bin!("bykit"))
            .current_dir(dir)
            .env("LOCALAPPDATA", dir.join("state"))
            .env("XDG_STATE_HOME", dir.join("state"))
            .env("APPDATA", dir.join("config"))
            .env("XDG_CONFIG_HOME", dir.join("config"))
            .env("BYKIT_STATS", "off")
            .args(["serve", "site", "--for", "120"])
            .args(extra)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        // Made first, so that the child is also stopped if one of the checks fails.
        let mut server = Self {
            child,
            address: String::new(),
            serving: String::new(),
        };
        let mut url = String::new();
        {
            let mut out = BufReader::new(server.child.stdout.as_mut().unwrap());
            out.read_line(&mut url).unwrap();
            out.read_line(&mut server.serving).unwrap();
        }
        server.address = url
            .trim()
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .to_owned();
        assert!(server.address.starts_with("127.0.0.1:"), "{url}");
        server
    }

    /// Send `request` as it is and return the response's head and body.
    fn send(&self, request: &[u8]) -> (String, String) {
        let mut stream = TcpStream::connect(&self.address).unwrap();
        let limit = Some(Duration::from_secs(10));
        stream.set_read_timeout(limit).unwrap();
        stream.set_write_timeout(limit).unwrap();
        stream.write_all(request).unwrap();
        let mut response = Vec::new();
        stream.read_to_end(&mut response).unwrap();
        let response = String::from_utf8(response).unwrap();
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        (head.to_owned(), body.to_owned())
    }

    /// `headers` are complete lines.
    fn request(&self, method: &str, target: &str, headers: &str) -> (String, String) {
        self.send(
            format!("{method} {target} HTTP/1.1\r\nHost: localhost\r\n{headers}\r\n").as_bytes(),
        )
    }

    fn status(&self, target: &str, headers: &str) -> String {
        let (head, _) = self.request("GET", target, headers);
        head.split(' ').nth(1).unwrap().to_owned()
    }

    /// The redirect's `Location`, after checking that the head has the usual lines only.
    fn location(&self, target: &[u8]) -> String {
        let request = [
            &b"GET "[..],
            target,
            b" HTTP/1.1\r\nHost: localhost\r\n\r\n",
        ]
        .concat();
        let (head, _) = self.send(&request);
        assert!(head.starts_with("HTTP/1.1 301 "), "{head}");
        let names: Vec<&str> = head
            .split(['\r', '\n'])
            .skip(1)
            .filter(|line| !line.is_empty())
            .map(|line| line.split(':').next().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "Content-Type",
                "Content-Length",
                "Cache-Control",
                "X-Content-Type-Options",
                "Cross-Origin-Resource-Policy",
                "Connection",
                "Location"
            ],
            "{head}"
        );
        head.rsplit("Location: ").next().unwrap().to_owned()
    }

    fn assert_app(&self, target: &str, headers: &str) {
        let (head, body) = self.request("GET", target, headers);
        assert!(head.starts_with("HTTP/1.1 200 OK\r\n"), "{target}: {head}");
        for line in [
            "X-Content-Type-Options: nosniff",
            "Cross-Origin-Resource-Policy: same-site",
        ] {
            let line = format!("\r\n{line}\r\n");
            assert!(head.contains(&line), "{target}: {head}");
        }
        assert!(
            head.contains("\r\nContent-Type: text/html; charset=utf-8\r\n"),
            "{target}: {head}"
        );
        assert_eq!(body, APP, "{target}");
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn site() -> TempDir {
    let dir = tempdir().unwrap();
    let root = dir.path().join("site");
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::create_dir_all(root.join("assets")).unwrap();
    fs::write(root.join("index.html"), APP).unwrap();
    fs::write(root.join("sub/index.html"), "sub page").unwrap();
    fs::write(root.join("assets/app.js"), "let a").unwrap();
    fs::write(root.join("LICENSE"), "license text").unwrap();
    fs::write(dir.path().join("secret"), "top secret").unwrap();
    dir
}

#[test]
fn redirects_stay_on_the_server() {
    let dir = site();
    let root = dir.path().join("site");
    fs::create_dir(root.join("a b#c%d é")).unwrap();
    let server = Server::start(dir.path(), &[]);
    // Without `--spa` the line is as before.
    assert_eq!(server.serving.trim_end(), "serving site for 120s");
    for (target, location) in [
        ("/sub", "/sub/"),
        ("/sub?x=1&y=%0d%0aZ:[1]?", "/sub/?x=1&y=%0d%0aZ:[1]?"),
        ("/sub#a?x=1", "/sub/"),
        ("//sub", "/sub/"),
        ("////sub?q", "/sub/?q"),
        ("/.//sub", "/sub/"),
        ("/%2fsub", "/sub/"),
        ("/%2e/%2Fsub", "/sub/"),
        ("/sub/.", "/sub/"),
        ("/.", "/"),
        ("/a%20b%23c%25d%20é", "/a%20b%23c%25d%20%C3%A9/"),
    ] {
        assert_eq!(server.location(target.as_bytes()), location, "{target}");
    }
    // Bytes that are not UTF-8 in the query still get encoded in Location.
    assert_eq!(server.location(b"/sub?a=\xff"), "/sub/?a=%EF%BF%BD");
    // Raw controls make the request line malformed, including inside the query.
    for target in [
        &b"/sub?a\rX: y"[..],
        b"/sub?a\tX: y",
        b"/sub?a\nX: y",
        b"/sub?a=\x01",
        b"/sub?a=\x7f",
    ] {
        let request = [
            &b"GET "[..],
            target,
            b" HTTP/1.1\r\nHost: localhost\r\n\r\n",
        ]
        .concat();
        let (head, _) = server.send(&request);
        assert!(head.starts_with("HTTP/1.1 400 "), "{head}");
        assert!(!head.contains("Location:"), "{head}");
    }
    for target in ["/\\sub", "/%5csub", "/%5c/sub", "/../site/sub", "/C:/sub"] {
        assert_eq!(server.status(target, ""), "404", "{target}");
    }
    // With the slash there is nothing to redirect.
    assert_eq!(server.request("GET", "/sub/", "").1, "sub page");
}

#[test]
fn serve_reports_an_overflowing_duration_as_usage_error() {
    let dir = site();
    let (code, output) = run(
        dir.path(),
        &["serve", "site", "--for", &u64::MAX.to_string()],
    );
    assert_eq!(code, 2, "{output}");
    assert!(output.contains("--for is too large"), "{output}");
    assert!(!output.contains("http://"), "{output}");
}

#[test]
fn serve_refuses_foreign_hosts_before_disclosing_a_file() {
    let dir = site();
    let server = Server::start(dir.path(), &["--spa"]);
    let (head, body) = server.send(b"GET / HTTP/1.1\r\nHost: UI.localhost:42\r\n\r\n");
    assert!(head.starts_with("HTTP/1.1 200 "), "{head}");
    assert_eq!(body, APP);

    for target in ["/", "/missing", "/%+f"] {
        let request = format!("GET {target} HTTP/1.1\r\nHost: example.test\r\n{HTML}\r\n");
        let (head, body) = server.send(request.as_bytes());
        assert!(head.starts_with("HTTP/1.1 400 "), "{head}");
        assert_eq!(body, "400 Bad Request");
    }
}

/// Names that Windows does not allow.
#[cfg(unix)]
#[test]
fn redirects_encode_every_character_of_a_name() {
    let dir = site();
    let root = dir.path().join("site");
    // URL parsers remove tabs, and line breaks would end the header.
    for name in ["q?x", "cr\r\nX-Added", "\t/evil", "plain/%2e%2e"] {
        fs::create_dir_all(root.join(name)).unwrap();
    }
    let server = Server::start(dir.path(), &[]);
    for (target, location) in [
        ("/q%3Fx?y", "/q%3Fx/?y"),
        ("/cr%0d%0aX-Added", "/cr%0D%0AX-Added/"),
        ("/%09/evil", "/%09/evil/"),
        ("//%09//evil", "/%09/evil/"),
        ("/plain/%252e%252e", "/plain/%252e%252e/"),
    ] {
        assert_eq!(server.location(target.as_bytes()), location, "{target}");
    }
}

#[test]
fn spa_serves_the_app_only_to_page_navigations() {
    let dir = site();
    let root = dir.path().join("site");
    let server = Server::start(dir.path(), &["--spa"]);
    assert_eq!(
        server.serving.trim_end(),
        "serving site for 120s · SPA fallback index.html"
    );
    for target in [
        "/",
        "/route",
        "/route/",
        "/users/42?tab=a.b#c.d",
        "/v1.2/about",
        "//route",
        // Below a file there is nothing either.
        "/LICENSE/deeper",
        // Directories without their own index.html, with no redirect before it.
        "/assets",
        "/assets/",
        // No file can have this name on Windows.
        "/what%3F%2A",
    ] {
        server.assert_app(target, HTML);
    }
    server.assert_app("/route", "aCCepT: application/json, Text/HTML;q=0.5\r\n");
    let (head, body) = server.request("HEAD", "/route", HTML);
    assert!(head.starts_with("HTTP/1.1 200 OK\r\n"), "{head}");
    let length = format!("\r\nContent-Length: {}\r\n", APP.len());
    assert!(head.contains(&length) && body.is_empty(), "{head}");

    // Existing files and directories with an index.html win.
    assert_eq!(server.request("GET", "/LICENSE", HTML).1, "license text");
    assert_eq!(server.request("GET", "/assets/app.js", HTML).1, "let a");
    assert_eq!(server.request("GET", "/sub/", HTML).1, "sub page");
    assert_eq!(server.location(b"/sub"), "/sub/");
    assert_eq!(server.status("/sub", HTML), "301");

    // Missing assets, and anything that does not ask for HTML.
    for target in [
        "/missing.js",
        "/route/missing.css?v=1",
        "/missing%2Epng",
        "/.env",
    ] {
        assert_eq!(server.status(target, HTML), "404", "{target}");
    }
    for headers in [
        "",
        "Accept: */*\r\n",
        "Accept: application/json\r\n",
        "Accept: text/html;q=0, */*\r\n",
        "Accept: text/html; Q=0.0\r\n",
        "X-Accept: text/html\r\n",
        "\r\nAccept: text/html\r\n",
    ] {
        assert_eq!(server.status("/api/items", headers), "404", "{headers}");
    }
    assert_eq!(server.status("/assets", ""), "301");
    assert_eq!(server.status("/assets/", ""), "404");
    let (head, _) = server.request("POST", "/route", HTML);
    assert!(head.starts_with("HTTP/1.1 405 "), "{head}");

    // Unsafe paths keep their answers.
    for target in [
        "/../route",
        "/%2e%2e/route",
        "/sub/../route",
        "/..%2froute",
        "/..%5croute",
        "/a%5cb",
        "/C:/route",
        "/%00",
    ] {
        assert_eq!(server.status(target, HTML), "404", "{target}");
    }
    for target in ["/%zz", "/%ff", "route"] {
        assert_eq!(server.status(target, HTML), "400", "{target}");
    }

    fs::remove_file(root.join("index.html")).unwrap();
    for target in ["/", "/route"] {
        assert_eq!(server.status(target, HTML), "404", "{target}");
    }
}

#[test]
fn without_spa_nothing_falls_back() {
    let dir = site();
    let server = Server::start(dir.path(), &[]);
    assert_eq!(server.status("/route", HTML), "404");
    assert_eq!(server.status("/assets", HTML), "301");
    assert_eq!(server.status("/assets/", HTML), "404");
    server.assert_app("/", "");
}

#[test]
fn spa_needs_an_index_file() {
    let dir = site();
    let index = dir.path().join("site/index.html");
    fs::remove_file(&index).unwrap();
    let spa = ["serve", "site", "--spa", "--for", "5"];
    let expected = "--spa needs an index.html file in site";
    let (code, text) = run(dir.path(), &spa);
    assert_eq!((code, text.contains(expected)), (2, true), "{text}");
    // Nothing was served, so no URL was printed.
    assert!(!text.contains("http://"), "{text}");
    fs::create_dir(&index).unwrap();
    let (code, text) = run(dir.path(), &spa);
    assert_eq!((code, text.contains(expected)), (2, true), "{text}");
}

#[cfg(unix)]
#[test]
fn spa_never_answers_for_links_out_of_the_root() {
    use std::os::unix::fs::symlink;
    let dir = site();
    let root = dir.path().join("site");
    let outside = dir.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("page"), "top secret").unwrap();
    fs::write(outside.join("index.html"), "top secret").unwrap();
    symlink(&outside, root.join("out")).unwrap();
    symlink(dir.path().join("secret"), root.join("file")).unwrap();
    symlink(dir.path().join("nothing"), root.join("dangling")).unwrap();
    symlink(root.join("assets"), root.join("inside")).unwrap();
    fs::create_dir(root.join("half")).unwrap();
    symlink(outside.join("index.html"), root.join("half/index.html")).unwrap();
    let server = Server::start(dir.path(), &["--spa"]);
    // The same answer whether or not something is there.
    for target in [
        "/out",
        "/out/",
        "/out/page",
        "/out/missing",
        "/out/missing/deeper",
        "/file",
        "/file/missing",
        "/dangling",
        "/dangling/missing",
        "/half/",
    ] {
        assert_eq!(server.status(target, HTML), "404", "{target}");
    }
    server.assert_app("/inside/missing", HTML);
    assert_eq!(server.request("GET", "/inside/app.js", HTML).1, "let a");

    // The fallback page itself has to be inside, now and later.
    fs::remove_file(root.join("index.html")).unwrap();
    symlink(outside.join("index.html"), root.join("index.html")).unwrap();
    assert_eq!(server.status("/route", HTML), "404");
    let (code, text) = run(dir.path(), &["serve", "site", "--spa", "--for", "5"]);
    assert_eq!(code, 2, "{text}");
    fs::remove_file(root.join("index.html")).unwrap();
    fs::write(root.join("app"), APP).unwrap();
    symlink(root.join("app"), root.join("index.html")).unwrap();
    assert_eq!(server.request("GET", "/route", HTML).1, APP);
}

#[test]
fn crop_refuses_huge_numbers() {
    let dir = tempdir().unwrap();
    let file = fs::File::create(dir.path().join("a.png")).unwrap();
    let mut encoder = png::Encoder::new(file, 4, 3);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[255; 4 * 3 * 4]).unwrap();
    writer.finish().unwrap();

    let max = usize::MAX;
    for spec in [
        format!("{max},0,1,1"),
        format!("0,{max},1,1"),
        format!("1,0,{max},1"),
        format!("0,1,1,{max}"),
        // Added up without a check, these wrap around to 1 and 3.
        format!("{max},0,2,1"),
        format!("0,{max},1,4"),
        format!("{max},{max},{max},{max}"),
    ] {
        let (code, text) = run(
            dir.path(),
            &["shot", "a.png", "--crop", &spec, "--out", "out.png"],
        );
        assert_eq!(code, 2, "{spec}: {text}");
        let expected = format!("crop {spec} falls outside the 4×3 px image");
        assert!(text.contains(&expected), "{spec}: {text}");
    }
    for (spec, message) in [
        (format!("{max}0,0,1,1"), "--crop expects x,y,width,height"),
        ("4,0,1,1".to_owned(), "falls outside"),
        ("0,0,0,1".to_owned(), "falls outside"),
    ] {
        let (code, text) = run(
            dir.path(),
            &["shot", "a.png", "--crop", &spec, "--out", "out.png"],
        );
        assert_eq!((code, text.contains(message)), (2, true), "{spec}: {text}");
    }
    assert!(!dir.path().join("out.png").exists());
    // The whole image and its last pixel still fit.
    for spec in ["0,0,4,3", "3,2,1,1"] {
        let (code, text) = run(
            dir.path(),
            &["shot", "a.png", "--crop", spec, "--out", "out.png"],
        );
        assert_eq!(code, 0, "{spec}: {text}");
    }
}
