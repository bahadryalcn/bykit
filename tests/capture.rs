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

/// Command lines that mention `needle`.
#[cfg(any(windows, target_os = "linux"))]
fn processes_with(needle: &str) -> Vec<String> {
    use std::process::Command;
    let listing = if cfg!(windows) {
        Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "Get-CimInstance Win32_Process | ForEach-Object { $_.CommandLine }",
            ])
            .output()
    } else {
        Command::new("ps").args(["-eo", "args="]).output()
    }
    .unwrap();
    assert!(listing.status.success());
    String::from_utf8_lossy(&listing.stdout)
        .lines()
        .filter(|line| line.contains(needle))
        .map(str::to_owned)
        .collect()
}

/// A one-shot call ends with its browser stopped and its profile deleted, also when it
/// fails or times out. Not on macOS: its long temp paths exceed Chromium's socket limit.
#[cfg(any(windows, target_os = "linux"))]
#[test]
fn one_shot_calls_leave_no_profile_and_no_browser() {
    if !browser_available() {
        eprintln!("skipped: no browser");
        return;
    }
    let dir = tempdir().unwrap();
    let page = url(dir.path());
    let temp = dir.path().join("t");
    std::fs::create_dir(&temp).unwrap();
    for (args, want) in [
        (&["page", &page][..], 0),
        (&["shot", &page, "--out", "ok.png"], 0),
        (&["shot", &page, "--out", "m.png", "--selector", "#none"], 1),
        (
            &["page", &page, "--wait-for", "#never", "--timeout", "3"],
            1,
        ),
    ] {
        // Files, not pipes: a browser left running would hold a pipe open and hang the test.
        let errors = dir.path().join("errors.txt");
        let status = std::process::Command::new(assert_cmd::cargo::cargo_bin!("bykit"))
            .current_dir(dir.path())
            .env("LOCALAPPDATA", dir.path().join("state"))
            .env("XDG_STATE_HOME", dir.path().join("state"))
            .env("APPDATA", dir.path().join("config"))
            .env("XDG_CONFIG_HOME", dir.path().join("config"))
            .env("BYKIT_STATS", "off")
            .env("TEMP", &temp)
            .env("TMP", &temp)
            .env("TMPDIR", &temp)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::fs::File::create(&errors).unwrap())
            .status()
            .unwrap();
        // Checked right away: nothing may be left to finish after bykit exits. The browser
        // makes its own temp folders under other names.
        let profiles: Vec<_> = std::fs::read_dir(&temp)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.starts_with(".tmp"))
            .collect();
        let text = std::fs::read_to_string(&errors).unwrap_or_default();
        assert_eq!(status.code(), Some(want), "{args:?}: {text}");
        assert_eq!(profiles, [""; 0], "{args:?}");
    }
    // Helpers that were just killed can be listed for a moment.
    let profiles = temp.join(".tmp").to_string_lossy().into_owned();
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let left = processes_with(&profiles);
        if left.is_empty() {
            break;
        }
        assert!(std::time::Instant::now() < limit, "still running: {left:?}");
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
}

/// A start that fails stops the browser with its children and deletes the profile, also
/// when the browser itself has exited, and whether it is a one-shot or a session start.
/// Needs no real browser: see `fixtures/page/fake_browser.rs`.
#[cfg(any(windows, target_os = "linux"))]
#[test]
fn failed_starts_leave_no_process_and_no_profile() {
    use std::{
        fs,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let dir = tempdir().unwrap();
    let temp = dir.path().join("t");
    fs::create_dir(&temp).unwrap();
    let fake = dir.path().join("fake-browser.exe");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/page/fake_browser.rs");
    let built = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .args(["--edition", "2021", "-o"])
        .args([&fake, &source])
        .status()
        .unwrap();
    assert!(built.success());
    let pids = dir.path().join("pids");
    let session = dir.path().join("state/bykit/sessions/fake");
    let profile = session.join("profile");
    let kept = profile.join("Default").join("kept");

    let one_shot = &["page", "http://127.0.0.1:1/", "--timeout", "3"][..];
    let shot = &[
        "shot",
        "http://127.0.0.1:1/",
        "--out",
        "a.png",
        "--timeout",
        "3",
    ];
    let start = &[one_shot, &["--session", "fake"]].concat();
    for (args, mode, message) in [
        (
            one_shot,
            "hang",
            "timed out after 3s while starting the browser",
        ),
        (
            shot,
            "hang",
            "timed out after 3s while starting the browser",
        ),
        (
            one_shot,
            "exit",
            "browser exited before it was ready (exit ",
        ),
        (one_shot, "refuse", ""),
        (
            start,
            "hang",
            "timed out after 3s while starting the browser",
        ),
        (start, "exit", "browser exited before it was ready; "),
        (start, "refuse", ""),
        // The profile was there before, so it belongs to the session, and another
        // browser could be using it.
        (
            start,
            "keep",
            "timed out after 3s while starting the browser",
        ),
        (start, "exit", "browser exited before it was ready; "),
    ] {
        let case = format!("{args:?} {mode}");
        if mode == "keep" {
            fs::create_dir_all(kept.parent().unwrap()).unwrap();
            fs::write(&kept, "kept").unwrap();
        }
        let _ = fs::remove_file(&pids);
        let errors = dir.path().join("errors.txt");
        // Files, not pipes: a process left running could hold a pipe open.
        let status = Command::new(assert_cmd::cargo::cargo_bin!("bykit"))
            .current_dir(dir.path())
            .env("LOCALAPPDATA", dir.path().join("state"))
            .env("XDG_STATE_HOME", dir.path().join("state"))
            .env("APPDATA", dir.path().join("config"))
            .env("XDG_CONFIG_HOME", dir.path().join("config"))
            .env("BYKIT_STATS", "off")
            .env("BYKIT_BROWSER", &fake)
            .env("FAKE_MODE", mode)
            .env("FAKE_PIDS", &pids)
            .env("TEMP", &temp)
            .env("TMP", &temp)
            .env("TMPDIR", &temp)
            .args(args)
            .arg("--json")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(fs::File::create(&errors).unwrap())
            .status()
            .unwrap();
        // Both profiles must already be gone when bykit exits.
        let left: Vec<_> = fs::read_dir(&temp)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        let session_left = profile.exists();
        // `--json` errors are one JSON value, whatever the cleanup had to say.
        let text = fs::read_to_string(&errors).unwrap();
        let json: serde_json::Value = serde_json::from_str(&text).expect(&text);
        let output = json["output"].as_str().unwrap();
        assert_eq!(status.code(), Some(1), "{case}: {text}");
        assert!(
            output.contains(message) && !output.contains("warning:"),
            "{case}: {text}"
        );
        let started = fs::read_to_string(&pids).unwrap_or_default();
        assert_eq!(started.split(' ').count(), 2, "{case}: no child, {text}");
        assert!(left.is_empty(), "{case}: {left:?}");
        assert_eq!(session_left, kept.exists(), "{case}: {profile:?}");
        assert!(!session.join("session.json").exists(), "{case}");
        let needle = fake.to_string_lossy().into_owned();
        let limit = Instant::now() + Duration::from_secs(10);
        loop {
            let running = processes_with(&needle);
            if running.is_empty() {
                break;
            }
            assert!(Instant::now() < limit, "{case}: {running:?}");
            std::thread::sleep(Duration::from_millis(300));
        }
    }
    assert_eq!(fs::read_to_string(&kept).unwrap(), "kept");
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
