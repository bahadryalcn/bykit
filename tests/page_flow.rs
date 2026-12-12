//! Browser flow coverage. Set BYKIT_REQUIRE_BROWSER to require Chromium.
use serde_json::{json, Value};
use std::{fs, process::Command};
use tempfile::{tempdir, TempDir};

struct Fixture {
    dir: TempDir,
}

impl Fixture {
    fn new(html: &str) -> Self {
        let dir = tempdir().unwrap();
        for sub in ["state", "config", "temp"] {
            fs::create_dir(dir.path().join(sub)).unwrap();
        }
        fs::write(dir.path().join("flow-fixture.html"), html).unwrap();
        Self { dir }
    }

    fn url(&self) -> String {
        let path = self.dir.path().join("flow-fixture.html");
        let text = path
            .to_string_lossy()
            .replace('\\', "/")
            .replace('%', "%25")
            .replace(' ', "%20")
            .replace('#', "%23");
        if text.starts_with('/') {
            format!("file://{text}")
        } else {
            format!("file:///{text}")
        }
    }

    fn flow(&self, value: Value) {
        fs::write(
            self.dir.path().join("flow.json"),
            serde_json::to_vec(&value).unwrap(),
        )
        .unwrap();
    }

    fn page(&self, args: &[&str]) -> (i32, String) {
        let mut command = Command::new(assert_cmd::cargo::cargo_bin!("bykit"));
        for (dir, names) in [
            ("state", &["LOCALAPPDATA", "XDG_STATE_HOME"][..]),
            ("config", &["APPDATA", "XDG_CONFIG_HOME"]),
            ("temp", &["TEMP", "TMP", "TMPDIR"]),
        ] {
            for name in names {
                command.env(name, self.dir.path().join(dir));
            }
        }
        command
            .current_dir(self.dir.path())
            .env("BYKIT_STATS", "off")
            .env_remove("BYKIT_SESSION_IDLE")
            .args(["--all", "page"]);
        if !args.contains(&"--close") {
            command.args(["--timeout", "10"]);
        }
        let output = command.args(args).output().unwrap();
        (
            output.status.code().unwrap(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ),
        )
    }

    fn session(&self, args: &[&str]) -> (i32, String) {
        let mut all = vec!["--session", "flow-test", "--tab", "work"];
        all.extend_from_slice(args);
        self.page(&all)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.page(&["--session", "flow-test", "--close"]);
    }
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

#[test]
fn ordered_flow_uses_named_tab_and_does_not_replay() {
    let fixture = Fixture::new(
        r#"<!doctype html><title>Flow fixture</title><main>
        <p id="result">Waiting</p><span id="count">0</span>
        <input id="secret" type="password" aria-label="Password">
        <select id="mode" aria-label="Mode"><option>Basic</option><option>Advanced</option></select>
        <button id="preview" onmouseenter="document.body.dataset.preview='yes'">Preview</button>
        <button id="submit" onclick="submitFlow()">Submit</button>
        <button id="increment" onclick="incrementCount()">Increment</button>
        </main><script>
        const find = id => document.getElementById(id);
        function incrementCount() {
            const count = find('count');
            count.textContent = Number(count.textContent) + 1;
        }
        function submitFlow() {
            setTimeout(() => {
                if (find('mode').value !== 'Advanced' || document.body.dataset.preview !== 'yes') return;
                const result = find('result');
                result.textContent = 'Done ' + find('secret').value;
                result.className = 'ready';
                find('submit').textContent = 'Submitted';
            }, 175);
        }
        </script>"#,
    );
    let url = fixture.url();
    let (code, initial) = fixture.session(&[&url, "--interactive=main", "--changes"]);
    if !browser_present(&initial) {
        return;
    }
    assert_eq!(code, 0, "{initial}");
    let password = initial
        .lines()
        .find(|line| line.starts_with('@') && line.contains("Password"))
        .and_then(|line| line.split_whitespace().next())
        .expect("password reference");

    let secret = "flow-password-marker-5Z";
    fixture.flow(json!([
        {"fill_ref": format!("{password}={secret}")},
        {"select": "#mode=Advanced"},
        {"hover": "#preview"},
        {"click": "#submit"},
        {"wait_for": "#result.ready"},
        {"wait_text": "Done"},
        {"expect": "selector=#result.ready"},
        {"expect": "text=Done"},
        {"expect": format!("url={url}")}
    ]));
    let (code, output) = fixture.session(&[
        "--flow",
        "flow.json",
        "--summary",
        "--text=#result",
        "--interactive=main",
        "--changes",
    ]);
    assert_eq!(code, 0, "{output}");
    assert!(
        output.contains("flow steps completed: 9") && output.contains("Submitted"),
        "{output}"
    );
    assert!(output.contains("Done [redacted]"), "{output}");
    assert!(!output.contains(secret), "{output}");

    fixture.flow(json!([{"click":"#increment"}, {"expect":"selector=["}]));
    let (code, error) = fixture.session(&["--flow", "flow.json"]);
    assert_eq!(code, 2, "{error}");
    assert!(
        error.contains("flow step 2 (expect): invalid CSS selector"),
        "{error}"
    );
    let (code, output) = fixture.session(&["--text=#count"]);
    assert_eq!(code, 0, "{output}");
    assert!(output.trim_end().ends_with("\n0"), "{output}");

    fixture.flow(json!([
        {"click":"#increment"},
        {"expect":format!("text={secret}-missing")},
        {"click":"#increment"}
    ]));
    let (code, error) = fixture.session(&["--flow", "flow.json", "--evidence", "sensitive.png"]);
    assert_eq!(code, 1, "{error}");
    assert!(
        error.contains("flow step 2 (expect): assertion failed")
            && error.contains("1 of 3 flow steps completed"),
        "{error}"
    );
    assert!(
        error.contains("evidence skipped") && !error.contains(secret),
        "{error}"
    );
    assert!(!fixture.dir.path().join("sensitive.png").exists());
    let (code, output) = fixture.session(&["--text=#count"]);
    assert_eq!(code, 0, "{output}");
    assert!(output.trim_end().ends_with("\n1"), "{output}");
}

#[test]
fn inline_waits_and_flow_failure_evidence() {
    let fixture = Fixture::new(
        r#"<!doctype html><title>Timeline</title>
        <p id="status">Idle</p><button id="go">Go</button>
        <script>
        go.onclick = () => setTimeout(() => statusNode().textContent = 'Ready', 150);
        go.onkeydown = event => { if (event.key === 'ArrowDown') statusNode().textContent = 'Pressed'; };
        function statusNode() { return document.getElementById('status'); }
        </script>"#,
    );
    let url = fixture.url();
    let (code, output) = fixture.page(&[
        &url,
        "--expect=text=Idle",
        "--click=#go",
        "--wait-text=Ready",
        "--expect=text=Ready",
        "--press=ArrowDown",
        "--expect=text=Pressed",
        "--summary",
    ]);
    if !browser_present(&output) {
        return;
    }
    assert_eq!(code, 0, "{output}");
    assert!(
        output.contains("actions completed: 6") && !output.contains("--- text"),
        "{output}"
    );

    fixture.flow(json!([{"click":"#go"}, {"wait_text":"Ready"}, {"expect":"url=about:blank"}]));
    let (code, output) = fixture.page(&[&url, "--flow", "flow.json", "--evidence", "failure.png"]);
    assert_eq!(code, 1, "{output}");
    assert!(
        output.contains("flow step 3 (expect): assertion failed: URL differed"),
        "{output}"
    );
    assert!(output.contains("evidence PNG saved"), "{output}");
    assert!(fs::read(fixture.dir.path().join("failure.png"))
        .unwrap()
        .starts_with(b"\x89PNG\r\n\x1a\n"));

    fixture.flow(json!([{"expect":"selector=#go"}]));
    let (code, output) = fixture.page(&[&url, "--flow", "flow.json", "--evidence", "unused.png"]);
    assert_eq!(code, 0, "{output}");
    assert!(!fixture.dir.path().join("unused.png").exists());
}

#[test]
fn short_flow_values_mask_page_text_and_keep_real_references() {
    let fixture = Fixture::new(
        r#"<!doctype html><title>Fake @10</title><main>
        <label>Email <input id="email"></label>
        <button>Imitation @1 and @10</button>
        <span id="hit"></span>
        <script>
        for (let i = 0; i < 10; i++) {
            const button = document.createElement('button');
            button.textContent = 'Target';
            button.onclick = () => document.getElementById('hit').textContent = `Clicked target ${i + 1}`;
            document.querySelector('main').append(button);
        }
        </script></main>"#,
    );
    fixture.flow(json!([{"fill": "#email=1"}]));
    let (code, output) = fixture.session(&[&fixture.url(), "--flow", "flow.json", "--interactive"]);
    if !browser_present(&output) {
        return;
    }
    assert_eq!(code, 0, "{output}");
    let header = output
        .lines()
        .find(|line| line.starts_with("Fake "))
        .unwrap_or_else(|| panic!("missing page title: {output}"));
    assert!(header.starts_with("Fake @[redacted]0 · "), "{output}");
    assert!(header.contains("1280×900 · session flow-test"), "{output}");
    assert!(
        output
            .lines()
            .any(|line| line == "@1 textbox Email" || line.starts_with("@1 textbox Email ")),
        "{output}"
    );
    assert!(
        output.lines().any(|line| line == "@10 button Target"),
        "{output}"
    );
    assert!(
        output
            .lines()
            .any(|line| line == "@2 button Imitation @[redacted] and @[redacted]0"),
        "{output}"
    );

    let (code, output) = fixture.session(&["--click-ref", "@10", "--text=#hit"]);
    assert_eq!(code, 0, "{output}");
    assert!(
        output.trim_end().ends_with("\nClicked target 8"),
        "{output}"
    );
}

#[test]
fn summary_shows_login_fields_visible_errors_and_actions_without_values() {
    let fixture = Fixture::new(
        r##"<!doctype html><title>Account access</title><main>
        <h1>Sign in</h1>
        <form aria-label="Login">
            <label>Email <input type="email" required value="private-email@example.test"></label>
            <label>Password <input type="password" value="private-password-token"></label>
            <button>Continue</button>
            <button type="button">Continue</button>
            <div role="alert">Sign-in failed private-password-token <a href="#">https://demo:private-login@host.test/?token=private-query</a></div>
            <div role="alert" hidden>Invisible failure</div>
        </form>
        <p id="explicit">Requested text</p>
        <p>Ordinary page body</p>
        </main>"##,
    );
    let (code, output) = fixture.page(&[&fixture.url(), "--summary", "--text=#explicit"]);
    if !browser_present(&output) {
        return;
    }
    assert_eq!(code, 0, "{output}");
    assert!(output.contains("actions completed: 0"), "{output}");
    assert!(
        output.contains("Heading: Sign in")
            && output.contains("Fields: Email (required) · Password"),
        "{output}"
    );
    assert!(output.contains("Errors: Sign-in failed •••"), "{output}");
    assert_eq!(output.matches("Continue").count(), 1, "{output}");
    assert!(
        output.contains("Actions: Continue") && output.contains("Requested text"),
        "{output}"
    );
    for hidden in [
        "private-email",
        "private-password-token",
        "private-login",
        "private-query",
        "Invisible failure",
        "Ordinary page body",
    ] {
        assert!(!output.contains(hidden), "{output}");
    }
}
