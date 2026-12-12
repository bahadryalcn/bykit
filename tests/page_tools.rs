//! Run against Chromium. BYKIT_REQUIRE_BROWSER=1 makes a missing browser fail.
use serde_json::{json, Value};
use std::{fs, io::BufReader, path::PathBuf, process::Command};
use tempfile::{tempdir, TempDir};

struct Fixture(TempDir);

impl Fixture {
    fn new() -> Self {
        let dir = tempdir().unwrap();
        for subdir in ["state", "config", "temp"] {
            fs::create_dir(dir.path().join(subdir)).unwrap();
        }
        Self(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn html(&self, name: &str, html: &str) -> String {
        let path = self.path(name);
        fs::write(&path, html).unwrap();
        let path = path
            .to_string_lossy()
            .replace('\\', "/")
            .replace('%', "%25")
            .replace(' ', "%20")
            .replace('#', "%23");
        if path.starts_with('/') {
            format!("file://{path}")
        } else {
            format!("file:///{path}")
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(assert_cmd::cargo::cargo_bin!("bykit"));
        for (dir, names) in [
            ("state", &["LOCALAPPDATA", "XDG_STATE_HOME"][..]),
            ("config", &["APPDATA", "XDG_CONFIG_HOME"]),
            ("temp", &["TEMP", "TMP", "TMPDIR"]),
        ] {
            for name in names {
                command.env(name, self.path(dir));
            }
        }
        command
            .current_dir(self.0.path())
            .env("BYKIT_STATS", "off")
            .env_remove("BYKIT_READ_ONLY")
            .env_remove("BYKIT_ALLOW_PROTECTED")
            .env_remove("BYKIT_SESSION_IDLE")
            .arg("page");
        command
    }

    fn page(&self, args: &[&str]) -> (i32, String) {
        let mut command = self.command();
        if !args.contains(&"--close") {
            command.args(["--timeout", "10"]);
        }
        result(command.args(args))
    }

    fn session(&self, args: &[&str]) -> (i32, String) {
        let mut command = vec!["--session", "page-tools", "--tab", "work"];
        command.extend_from_slice(args);
        self.page(&command)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.page(&["--session", "page-tools", "--close"]);
    }
}

fn result(command: &mut Command) -> (i32, String) {
    let output = command.output().unwrap();
    (
        output.status.code().unwrap(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    )
}

fn browser_present(output: &str) -> bool {
    if !output.contains("no Chromium-family browser found") {
        return true;
    }
    assert!(
        std::env::var_os("BYKIT_REQUIRE_BROWSER").is_none(),
        "{output}"
    );
    false
}

fn success((code, output): (i32, String)) -> String {
    assert_eq!(code, 0, "{output}");
    output
}

fn error((code, output): (i32, String), message: &str) {
    assert_ne!(code, 0, "{output}");
    assert!(output.contains(message), "{output}");
}

fn reference<'a>(output: &'a str, description: &str) -> &'a str {
    output
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find(|(reference, name)| reference.starts_with('@') && name.starts_with(description))
        .unwrap_or_else(|| panic!("missing control {description}: {output}"))
        .0
}

#[test]
fn annotated_png_uses_compact_refs_and_keeps_the_page_intact() {
    let fixture = Fixture::new();
    let url = fixture.html(
        "controls.html",
        r#"<!doctype html><title>Controls</title>
        <div id="controls">
          <button id="apply" onclick="this.dataset.clicked='yes'">Apply</button>
          <button hidden>Hidden control</button>
          <button style="margin-top:1300px;display:block">Below viewport</button>
        </div>
        <script>window.original = document.querySelector('#controls').innerHTML</script>"#,
    );
    let snapshot = fixture.session(&[&url, "--all", "--interactive=#controls"]);
    if !browser_present(&snapshot.1) {
        return;
    }
    let snapshot = success(snapshot);
    let apply = reference(&snapshot, "button Apply");

    let annotated = success(fixture.session(&[
        "--all",
        "--size",
        "640x480",
        "--interactive=#controls",
        "--annotate",
        "controls.png",
    ]));
    assert_eq!(reference(&annotated, "button Apply"), apply, "{annotated}");
    assert!(!annotated.contains("Below viewport"), "{annotated}");
    assert!(!annotated.contains("Hidden control"), "{annotated}");

    let file = fs::File::open(fixture.path("controls.png")).unwrap();
    let mut png = png::Decoder::new(BufReader::new(file)).read_info().unwrap();
    let mut pixels = vec![0; png.output_buffer_size().unwrap()];
    let frame = png.next_frame(&mut pixels).unwrap();
    assert_eq!((frame.width, frame.height), (640, 480));
    assert_eq!(frame.color_type, png::ColorType::Rgba);
    assert!(
        pixels[..frame.buffer_size()]
            .as_chunks::<4>()
            .0
            .contains(&[66, 34, 160, 255]),
        "the viewport PNG contains no annotation pixels"
    );
    let written = fs::read(fixture.path("controls.png")).unwrap();
    error(
        fixture.session(&["--annotate", "controls.png", "--click", "#apply"]),
        "already exists",
    );
    assert_eq!(fs::read(fixture.path("controls.png")).unwrap(), written);
    let intact = success(fixture.session(&[
        "--eval",
        "original === document.querySelector('#controls').innerHTML && scrollY === 0 && document.activeElement === document.body",
    ]));
    assert!(intact.contains("\ntrue"), "{intact}");
    let used = success(fixture.session(&[
        "--click-ref",
        apply,
        "--eval",
        "document.querySelector('#apply').dataset.clicked",
    ]));
    assert!(used.contains("yes"), "{used}");
}

#[test]
fn extract_is_scoped_structured_and_excludes_editable_values() {
    let fixture = Fixture::new();
    let url = fixture.html(
        "extract.html",
        r#"<!doctype html><title>Extract</title>
        <table><tr><td>Outside selection</td></tr></table>
        <table id="report"><caption>Weekly</caption>
          <thead><tr><th colspan="2">Region</th></tr><tr><th>Site</th><th>Count</th></tr></thead>
          <tbody><tr><th scope="row">North &amp; &quot;West&quot; \ rack<br>next</th><td>7<input value="plain-field"><input type="password" value="password-field"><textarea>textarea-field</textarea><select><option>select-field</option></select><span contenteditable>editor-field</span></td></tr></tbody>
          <tbody hidden><tr><td>hidden-row</td></tr></tbody>
        </table>
        <ol id="tasks" start="3"><li>First<ul><li>Nested</li></ul></li><li value="8">Last</li></ol>
        <dl id="terms"><div><dt>One</dt><dd>Definition</dd></div></dl>"#,
    );
    let extracted = fixture.page(&[&url, "--extract", "#report", "--json", "--all"]);
    if !browser_present(&extracted.1) {
        return;
    }
    let extracted = success(extracted);
    let envelope: Value = serde_json::from_str(&extracted).unwrap();
    let cell = |text, header, col_span| {
        json!({
            "text": text, "header": header, "colSpan": col_span, "rowSpan": 1
        })
    };
    assert_eq!(
        envelope["extract"],
        json!({
            "kind": "table", "caption": "Weekly",
            "headers": [[cell("Region", true, 2)], [cell("Site", true, 1), cell("Count", true, 1)]],
            "rows": [[cell("North & \"West\" \\ rack\nnext", true, 1), cell("7", false, 1)]]
        })
    );
    assert_eq!(envelope["page"], "all");
    assert_eq!(envelope["truncatedChars"], 0);

    let plain = success(fixture.page(&[&url, "--extract=#tasks", "--all"]));
    let (_, payload) = plain.split_once("\n--- extract ---\n").unwrap();
    let ordered: Value = serde_json::from_str(payload).unwrap();
    assert_eq!(
        ordered,
        json!({
            "kind": "ol", "start": 3, "reversed": false,
            "items": [
                {"text": "First", "children": [{"kind": "ul", "items": [{"text": "Nested", "children": []}]}]},
                {"text": "Last", "value": 8, "children": []}
            ]
        })
    );
    let definitions = success(fixture.page(&[&url, "--extract", "#terms", "--json"]));
    let definitions: Value = serde_json::from_str(&definitions).unwrap();
    assert_eq!(
        definitions["extract"],
        json!({
            "kind": "dl", "entries": [{"kind": "dt", "text": "One"}, {"kind": "dd", "text": "Definition"}]
        })
    );
    for (selector, message) in [
        ("table", "select exactly one"),
        ("div>>span", "invalid CSS selector"),
        ("#missing", "no element matches"),
        ("#report, #tasks", "select exactly one"),
        ("#report caption", "select one HTML table"),
    ] {
        let (code, output) = fixture.page(&[&url, "--extract", selector]);
        assert_ne!(code, 0, "{selector}: {output}");
        assert!(output.contains(message), "{selector}: {output}");
    }
    error(
        fixture.page(&[&url, "--extract=#report", "--json", "--budget", "350"]),
        "result exceeds the output budget; use --all",
    );
}

#[test]
fn history_orders_actions_and_invalidates_old_refs_including_same_document() {
    let fixture = Fixture::new();
    let first = fixture.html(
        "first.html",
        r#"<!doctype html><title>First</title><a href="second.html">Next page</a>"#,
    );
    fixture.html(
        "second.html",
        r##"<!doctype html><title>Second</title>
        <button onclick="this.dataset.clicked='yes'">Perform</button>
        <a href="#section">Jump</a><div id="section">Section</div>
        <a href="third.html">Final page</a>"##,
    );
    fixture.html(
        "third.html",
        r#"<!doctype html><title>Third</title><button id="final">Finish</button>"#,
    );
    let opened = fixture.session(&[&first, "--interactive"]);
    if !browser_present(&opened.1) {
        return;
    }
    let opened = success(opened);
    let next = reference(&opened, "link Next page");
    let second = success(fixture.session(&[
        "--click-ref",
        next,
        "--wait-for",
        "#section",
        "--interactive",
    ]));
    error(
        fixture.session(&["--forward"]),
        "no history entry in that direction",
    );
    let final_page = reference(&second, "link Final page");
    let third = success(fixture.session(&[
        "--click-ref",
        final_page,
        "--wait-for",
        "#final",
        "--interactive",
    ]));
    assert!(reference(&third, "button Finish").starts_with('@'));
    let restored = success(fixture.session(&["--back", "--wait-for", "#section", "--interactive"]));
    let perform = reference(&restored, "button Perform");

    let ordered = success(fixture.session(&[
        "--back",
        "--expect",
        "text=Next page",
        "--forward",
        "--click",
        "button",
        "--wait-for",
        "button[data-clicked]",
        "--eval",
        "document.title",
    ]));
    assert!(ordered.contains("Second"), "{ordered}");
    error(
        fixture.session(&["--click-ref", perform]),
        "stale or unknown",
    );

    let at_fragment = success(fixture.session(&[
        "--click",
        "a",
        "--interactive",
        "--expect",
        "selector=#section",
    ]));
    assert!(at_fragment.contains("second.html#section"), "{at_fragment}");
    let before_back = reference(&at_fragment, "button Perform");
    let at_second = success(fixture.session(&["--back", "--eval", "location.hash"]));
    assert!(!at_second.contains("second.html#section"), "{at_second}");
    error(
        fixture.session(&["--click-ref", before_back]),
        "stale or unknown",
    );
    let round_trip = success(fixture.session(&[
        "--forward",
        "--back",
        "--back",
        "--expect",
        "text=Next page",
    ]));
    assert!(round_trip.contains("first.html"), "{round_trip}");
}

#[test]
fn annotate_respects_governance_and_conflicting_cli_flags() {
    let fixture = Fixture::new();
    error(
        result(fixture.command().env("BYKIT_READ_ONLY", "yes").args([
            "--session",
            "page-tools",
            "--annotate",
            "new.png",
        ])),
        "read-only mode is active",
    );
    fs::write(
        fixture.path(".bykit.toml"),
        "[policy]\nprotected_paths = ['frozen.png']\n",
    )
    .unwrap();
    error(
        fixture.page(&["--session", "page-tools", "--annotate", "frozen.png"]),
        "protected path",
    );
    error(
        fixture.page(&["--session", "page-tools", "--annotate", "new.jpg"]),
        "needs a .png output path",
    );
    for (args, message) in [
        (
            &["file:///unused.html", "--annotate", "new.png"][..],
            "required",
        ),
        (&["--back"][..], "required"),
        (
            &["file:///unused.html", "--session", "page-tools", "--back"][..],
            "cannot be used with",
        ),
        (
            &["--session", "page-tools", "--annotate", "new.png", "--a11y"][..],
            "cannot be used with",
        ),
        (
            &["--session", "page-tools", "--close", "--extract", "#report"][..],
            "cannot be used with",
        ),
        (
            &["--session", "page-tools", "--tabs", "--forward"][..],
            "cannot be used with",
        ),
    ] {
        error(fixture.page(args), message);
    }
    for path in ["new.png", "new.jpg", "frozen.png"] {
        assert!(!fixture.path(path).exists());
    }
}
