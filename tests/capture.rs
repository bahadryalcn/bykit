//! URL capture against a local file:// page; skipped when no Chromium-family browser exists.
use std::{
    io::{Read, Seek},
    path::Path,
    process::{Child, Command, Output, Stdio},
    time::{Duration, Instant},
};
use tempfile::{tempdir, tempfile};

const PAGE: &str = r##"<!doctype html><meta charset=utf-8><style>
body{margin:0;background:#fff}@media (prefers-color-scheme:dark){body{background:#101010}}
#panel{margin:40px;width:300px;height:120px;background:#2563eb}
.tall{height:2000px}
</style><div id=panel></div><div class=tall></div>
<script>setTimeout(()=>{const d=document.createElement('i');d.id='late';document.body.append(d)},200)</script>"##;

/// Whether `child` ends within `seconds`.
fn ends_within(child: &mut Child, seconds: u64) -> bool {
    let limit = Instant::now() + Duration::from_secs(seconds);
    while matches!(child.try_wait(), Ok(None)) {
        if Instant::now() >= limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

/// Run a program without output, and kill it if it does not end within `seconds`. Never
/// panics.
fn run_quietly(command: &mut Command, seconds: u64) {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Ok(mut child) = command.spawn() {
        if !ends_within(&mut child, seconds) {
            let _ = child.kill();
            ends_within(&mut child, 5);
        }
    }
}

/// Stop a process that did not end in time, and its children. Never panics.
fn stop(pid: u32) {
    let pid = pid.to_string();
    if cfg!(windows) {
        run_quietly(
            Command::new("taskkill").args(["/T", "/F", "/PID", &pid]),
            10,
        );
    } else {
        // The children first: without their parent they cannot be found.
        run_quietly(Command::new("pkill").args(["-9", "-P", &pid]), 10);
        run_quietly(Command::new("kill").args(["-9", &pid]), 10);
    }
}

/// The output of a program, or `None` if it did not end within `seconds` and was stopped.
/// It goes to files, not to pipes: a process that was left running could hold a pipe open,
/// and its reader would never end. `page_session.rs` tests that none is held open.
fn output_within(command: &mut Command, seconds: u64) -> Option<Output> {
    let (mut out, mut err) = (tempfile().unwrap(), tempfile().unwrap());
    let mut child = command
        .stdin(Stdio::null())
        .stdout(out.try_clone().unwrap())
        .stderr(err.try_clone().unwrap())
        .spawn()
        .unwrap();
    if !ends_within(&mut child, seconds) {
        stop(child.id());
        ends_within(&mut child, 5);
        return None;
    }
    let status = child.wait().unwrap();
    let [stdout, stderr] = [&mut out, &mut err].map(|file| {
        let mut bytes = Vec::new();
        file.rewind().unwrap();
        file.read_to_end(&mut bytes).unwrap();
        bytes
    });
    Some(Output {
        status,
        stdout,
        stderr,
    })
}

/// Exit code and stdout followed by stderr, of a call that must end within three minutes.
fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    for attempt in 0..2 {
        let mut command = Command::new(assert_cmd::cargo::cargo_bin!("bykit"));
        command
            .current_dir(dir)
            .env("LOCALAPPDATA", dir.join("state"))
            .env("XDG_STATE_HOME", dir.join("state"))
            .env("APPDATA", dir.join("config"))
            .env("XDG_CONFIG_HOME", dir.join("config"))
            .env("BYKIT_STATS", "off")
            .args(args);
        let output =
            output_within(&mut command, 180).unwrap_or_else(|| panic!("{args:?} did not end"));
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
            "12",
        ],
    );
    assert_eq!(code, 1);
    assert!(
        text.contains("timed out after 12s while waiting for #never"),
        "{text}"
    );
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

/// The exit status of a program, which must end within `seconds` and is stopped otherwise.
#[cfg(any(windows, target_os = "linux"))]
fn status_within(command: &mut Command, seconds: u64) -> std::process::ExitStatus {
    let mut child = command.stdin(Stdio::null()).spawn().unwrap();
    if !ends_within(&mut child, seconds) {
        stop(child.id());
        ends_within(&mut child, 5);
        panic!("{command:?} did not end");
    }
    child.wait().unwrap()
}

/// Command lines that mention `needle`.
#[cfg(any(windows, target_os = "linux"))]
fn processes_with(needle: &str) -> Vec<String> {
    let listing = if cfg!(windows) {
        output_within(
            Command::new("powershell").args([
                "-NoProfile",
                "-Command",
                "Get-CimInstance Win32_Process | ForEach-Object { $_.CommandLine }",
            ]),
            120,
        )
    } else {
        output_within(Command::new("ps").args(["-eo", "args="]), 60)
    }
    .expect("the processes were not listed in time");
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
        (
            &[
                "shot",
                &page,
                "--out",
                "never.png",
                "--wait-for",
                "#never",
                "--timeout",
                "3",
            ],
            1,
        ),
    ] {
        // Files, not pipes: a browser left running would hold a pipe open and hang the test.
        let errors = dir.path().join("errors.txt");
        let mut command = Command::new(assert_cmd::cargo::cargo_bin!("bykit"));
        command
            .current_dir(dir.path())
            .env("LOCALAPPDATA", dir.path().join("state"))
            .env("XDG_STATE_HOME", dir.path().join("state"))
            .env("APPDATA", dir.path().join("config"))
            .env("XDG_CONFIG_HOME", dir.path().join("config"))
            .env_remove("BYKIT_STATS")
            .env("TEMP", &temp)
            .env("TMP", &temp)
            .env("TMPDIR", &temp)
            .args(args)
            .stdout(Stdio::null())
            .stderr(std::fs::File::create(&errors).unwrap());
        let status = status_within(&mut command, 120);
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
    let log = std::fs::read_to_string(dir.path().join("state/bykit/stats.jsonl")).unwrap();
    assert!(!log.contains("#never"), "{log}");
    assert!(!log.contains(&page), "{log}");
    let records: Vec<serde_json::Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 5);
    assert!(records[..3]
        .iter()
        .all(|entry| entry.get("timeoutPhase").is_none()));
    for (entry, command) in records[3..].iter().zip(["page", "shot"]) {
        assert_eq!(entry["cmd"], command);
        assert_eq!(entry["reason"], "timeout");
        assert_eq!(entry["timeoutPhase"], "selector");
    }

    let mut stats = Command::new(assert_cmd::cargo::cargo_bin!("bykit"));
    stats
        .current_dir(dir.path())
        .env("LOCALAPPDATA", dir.path().join("state"))
        .env("XDG_STATE_HOME", dir.path().join("state"))
        .env("BYKIT_STATS", "off")
        .arg("stats");
    let report = output_within(&mut stats, 10).unwrap();
    assert!(report.status.success());
    let report = String::from_utf8(report.stdout).unwrap();
    assert_eq!(
        report.matches("timeout phases: selector 1").count(),
        2,
        "{report}"
    );
    let report = output_within(stats.arg("--json"), 10).unwrap();
    assert!(report.status.success());
    let envelope: serde_json::Value = serde_json::from_slice(&report.stdout).unwrap();
    let totals: serde_json::Value =
        serde_json::from_str(envelope["output"].as_str().unwrap()).unwrap();
    for command in ["page", "shot"] {
        assert_eq!(totals[command]["reasons"]["timeout"], 1);
        assert_eq!(totals[command]["timeoutPhases"]["selector"], 1);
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
    use std::fs;
    let dir = tempdir().unwrap();
    let temp = dir.path().join("t");
    fs::create_dir(&temp).unwrap();
    let fake = dir.path().join("fake-browser.exe");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/page/fake_browser.rs");
    let mut build = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    build
        .args(["--edition", "2021", "-o"])
        .args([&fake, &source]);
    assert!(status_within(&mut build, 300).success());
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
        let mut command = Command::new(assert_cmd::cargo::cargo_bin!("bykit"));
        command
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
            .stdout(Stdio::null())
            .stderr(fs::File::create(&errors).unwrap());
        let status = status_within(&mut command, 120);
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

/// Width and height of a PNG, and a function that returns the colour at (x, y).
fn pixels(path: &Path) -> (u32, u32, impl Fn(u32, u32) -> [u8; 3]) {
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut data).unwrap();
    let channels = frame.color_type.samples();
    let at = move |x: u32, y: u32| {
        let at = (y as usize * frame.width as usize + x as usize) * channels;
        [data[at], data[at + 1], data[at + 2]]
    };
    (frame.width, frame.height, at)
}

#[test]
fn captures_beyond_the_texture_limit_show_every_part_once() {
    if !browser_available() {
        eprintln!("skipped: no browser");
        return;
    }
    let dir = tempdir().unwrap();
    // Every 100 px band, down or across, has its own colour.
    let band = |i: u32| [(i % 200) as u8 + 20, (i / 200) as u8 * 50 + 10, 77];
    let bands = |start: u32| -> String {
        (start..start + 200)
            .map(|i| {
                let [r, g, b] = band(i);
                format!("<i style='background:rgb({r},{g},{b})'></i>")
            })
            .collect()
    };
    let tall = format!(
        "<!doctype html><style>body{{margin:0}}i{{display:block;height:100px}}\
         #fixed{{position:fixed;top:0;left:300px;width:20px;height:20px;background:#f00}}\
         #half{{position:absolute;top:0;left:200px;width:20px;height:50vh;background:#0f0}}\
         #tall{{position:absolute;left:100px;top:50px;width:40px}}</style>{}\
         <div id=fixed></div><div id=half></div><div id=tall>{}</div>",
        bands(0),
        bands(200)
    );
    let wide = format!(
        "<!doctype html><style>body{{margin:0}}#w{{display:flex;width:20000px}}\
         i{{flex:0 0 100px;height:50px}}</style><div id=w>{}</div>",
        bands(0)
    );
    let write = |name: &str, html: &str| {
        let path = dir.path().join(name);
        std::fs::write(&path, html).unwrap();
        let path = path.display().to_string().replace('\\', "/");
        format!("file:///{}", path.trim_start_matches('/'))
    };
    let (tall, wide) = (write("tall.html", &tall), write("wide.html", &wide));
    let shot = |url: &str, out: &str, flags: &[&str]| {
        let args = [
            "shot",
            url,
            "--out",
            out,
            "--size",
            "400x300",
            "--timeout",
            "60",
        ];
        let (code, text) = run(dir.path(), &[&args[..], flags].concat());
        assert_eq!(code, 0, "{text}");
        let (width, height, at) = pixels(&dir.path().join(out));
        assert!(text.contains(&format!("{width}×{height} px")), "{text}");
        (width, height, at)
    };

    let (width, height, at) = shot(&tall, "full.png", &["--full-page"]);
    // #tall starts 50 px down, so it reaches 50 px below the other bands.
    assert_eq!((width, height), (400, 20050));
    for y in 0..20000 {
        assert_eq!(at(30, y), band(y / 100), "row {y}");
    }
    let rows = |x: u32, colour: [u8; 3]| (0..height).filter(|&y| at(x, y) == colour).count();
    assert_eq!(rows(310, [255, 0, 0]), 20, "a fixed element appears once");
    assert_eq!(rows(210, [0, 255, 0]), 150, "50vh is half the viewport");

    let (width, height, at) = shot(&tall, "part.png", &["--selector", "#tall"]);
    assert_eq!((width, height), (40, 20000));
    for y in 0..20000 {
        assert_eq!(at(20, y), band(200 + y / 100), "row {y}");
    }

    let (width, _, at) = shot(&wide, "wide.png", &["--full-page"]);
    assert_eq!(width, 20000);
    for x in 0..20000 {
        assert_eq!(at(x, 20), band(x / 100), "column {x}");
    }
}
