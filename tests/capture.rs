//! URL capture against a local file:// page; skipped when no Chromium-family browser exists.
use assert_cmd::cargo::cargo_bin_cmd;
use std::path::Path;
use tempfile::tempdir;

const PAGE: &str = r##"<!doctype html><meta charset=utf-8><style>
body{margin:0;background:#fff}@media (prefers-color-scheme:dark){body{background:#101010}}
#panel{margin:40px;width:300px;height:120px;background:#2563eb}
.tall{height:2000px}
</style><div id=panel></div><div class=tall></div>
<script>setTimeout(()=>{const d=document.createElement('i');d.id='late';document.body.append(d)},200)</script>"##;

fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    for attempt in 0..2 {
        let output = cargo_bin_cmd!("bykit")
            .current_dir(dir)
            .env("LOCALAPPDATA", dir.join("state"))
            .env("XDG_STATE_HOME", dir.join("state"))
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

fn browser_available() -> bool {
    // A temp directory, so the probe's stats log never lands in the repository.
    let probe = tempdir().unwrap();
    let (_, text) = run(
        probe.path(),
        &[
            "shot",
            "file:///nonexistent-bykit-probe.html",
            "--out",
            "x.png",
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

fn size(path: &Path) -> (u32, u32) {
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()));
    let info = decoder.read_info().unwrap();
    (info.info().width, info.info().height)
}

fn url(dir: &Path) -> String {
    std::fs::write(dir.join("page.html"), PAGE).unwrap();
    format!(
        "file:///{}",
        dir.join("page.html")
            .display()
            .to_string()
            .replace(std::path::MAIN_SEPARATOR, "/")
    )
}

#[test]
fn capture_writes_one_file_per_size_and_theme() {
    if !browser_available() {
        eprintln!("skipped: no browser");
        return;
    }
    let dir = tempdir().unwrap();
    let page = url(dir.path());
    let (code, text) = run(
        dir.path(),
        &[
            "shot",
            &page,
            "--out",
            "a.png",
            "--size",
            "400x300,300x200",
            "--theme",
            "light,dark",
            "--wait-for",
            "#late",
            "--timeout",
            "60",
        ],
    );
    assert_eq!(code, 0, "{text}");
    assert_eq!(text.lines().count(), 5, "{text}");
    assert!(text.starts_with("4 files in .\n"), "{text}");
    for (name, dims) in [
        ("a-light-400.png", (400, 300)),
        ("a-light-300.png", (300, 200)),
        ("a-dark-400.png", (400, 300)),
        ("a-dark-300.png", (300, 200)),
    ] {
        assert_eq!(size(&dir.path().join(name)), dims, "{name}");
    }
    let (_, light) = run(dir.path(), &["shot", "a-light-400.png"]);
    let (_, dark) = run(dir.path(), &["shot", "a-dark-400.png"]);
    assert!(light.contains("#ffffff"), "{light}");
    assert!(dark.contains("#101010"), "{dark}");
}

#[test]
fn capture_selector_full_page_and_errors() {
    if !browser_available() {
        eprintln!("skipped: no browser");
        return;
    }
    let dir = tempdir().unwrap();
    let page = url(dir.path());
    let (code, text) = run(
        dir.path(),
        &[
            "shot",
            &page,
            "--out",
            "p.png",
            "--selector",
            "#panel",
            "--timeout",
            "60",
        ],
    );
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("300×120 px") && text.contains("#panel at x 40, y 40"),
        "{text}"
    );
    assert_eq!(size(&dir.path().join("p.png")), (300, 120));
    let (code, text) = run(
        dir.path(),
        &[
            "shot",
            &page,
            "--out",
            "f.png",
            "--full-page",
            "--size",
            "500x400",
            "--timeout",
            "60",
        ],
    );
    assert_eq!(code, 0, "{text}");
    assert_eq!(size(&dir.path().join("f.png")), (500, 2200));
    let (code, text) = run(
        dir.path(),
        &[
            "shot",
            &page,
            "--out",
            "m.png",
            "--selector",
            "#missing",
            "--timeout",
            "60",
        ],
    );
    assert_eq!(code, 1);
    assert!(text.contains("selector not found: #missing"), "{text}");
    let (code, text) = run(
        dir.path(),
        &[
            "shot",
            &page,
            "--out",
            "w.png",
            "--wait-for",
            "#never",
            "--timeout",
            "3",
        ],
    );
    assert_eq!(code, 1);
    assert!(text.contains("timed out after 3s"), "{text}");
    let (code, text) = run(
        dir.path(),
        &[
            "shot",
            "http://127.0.0.1:1/",
            "--out",
            "n.png",
            "--timeout",
            "30",
        ],
    );
    assert_eq!(code, 1);
    assert!(text.contains("cannot load http://127.0.0.1:1/"), "{text}");
}

#[test]
fn capture_argument_errors_need_no_browser() {
    let dir = tempdir().unwrap();
    let (code, text) = run(dir.path(), &["shot", "http://x.test/"]);
    assert_eq!(code, 2);
    assert!(text.contains("needs --out"), "{text}");
    let (code, text) = run(
        dir.path(),
        &["shot", "http://x.test/", "--out", "a.png", "--theme", "red"],
    );
    assert_eq!(code, 2);
    assert!(text.contains("--theme"), "{text}");
    let (code, text) = run(
        dir.path(),
        &["shot", "http://x.test/", "--out", "a.png", "--size", "big"],
    );
    assert_eq!(code, 2);
    assert!(text.contains("--size"), "{text}");
}
