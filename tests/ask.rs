//! `bykit ask` with small Node.js scripts as the configured program. `tests/ask_config.rs`
//! covers the configuration itself; unit tests in `src/ask.rs` cover more bad requests.
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};
use tempfile::{tempdir, TempDir};

/// The advisor; its first argument selects what it does, the second is a scratch folder.
const ADVISOR: &str = r#"
import { appendFileSync, readFileSync, writeFileSync, writeSync } from "node:fs";
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";
import { join } from "node:path";
const [mode, scratch] = process.argv.slice(2);
const say = (text) => {
  const bytes = Buffer.from(text);
  for (let at = 0; at < bytes.length; ) {
    try { at += writeSync(1, bytes, at); } catch (e) { if (e.code !== "EAGAIN") throw e; }
  }
};
const request = () => readFileSync(0);
const child = (mode, stdio, detached) =>
  spawn(process.execPath, [fileURLToPath(import.meta.url), mode, scratch], { stdio, detached });
const modes = {
  good() {
    writeFileSync(join(scratch, "request"), request());
    writeFileSync(join(scratch, "cwd"), process.cwd());
    process.stderr.write("only a log line\n");
    say('\n{ "area" : "A b",\n  "n": [1.50, 12345678901234567890123], "u": "\\u00e9 ö" }\r\n');
  },
  text() { request(); console.error("stderr hint"); say("I think it is A\n"); },
  array() { request(); say('[{"a": 1}]'); },
  empty() { request(); },
  extra() { request(); say('{"a": 1}\n{"b": 2}\n'); },
  fail() {
    request();
    say('{"a": 1}');
    process.stderr.write("START " + "x".repeat(20000) + "\n\x1b[31mmodel\x1b[0m\x07 is\r\n\tmissing\n");
    process.exitCode = 3;
  },
  failOnStdout() { request(); say('{"ok":false,"error":"model is missing"}\n'); process.exitCode = 1; },
  // Writes more than any pipe holds to both outputs before it reads anything.
  large() {
    process.stderr.write("e".repeat(300000), () => {
      say('{"answer": "' + "a".repeat(700000) + '",');
      say('"length": ' + request().length + "}");
    });
  },
  unread() { say('{"read": false}'); process.exit(0); },
  flood() { request(); for (;;) say("x".repeat(65536)); },
  hang() {
    child("beat", "inherit", false);
    process.stderr.write("still loading\n");
    setInterval(() => {}, 1000);
  },
  beat() { setInterval(() => appendFileSync(join(scratch, "beat"), "."), 50); },
  // Exits well, but a process it started keeps its outputs open.
  leave() {
    request();
    child("linger", ["ignore", "inherit", "inherit"], true).unref();
    say('{"left": true}');
  },
  linger() { setTimeout(() => writeFileSync(join(scratch, "lingered"), ""), 10000); },
};
modes[mode]();
"#;

const REQUEST: &str = r#"{
  "model": "any",
  "state": { "title": "secret-state ö", "number": 1.50 },
  "questions": {
    "area": { "type": "choice", "instructions": "Which?", "criteria": { "A": "a", "B": "b" } },
    "ui": { "type": "noul", "instructions": "Is it?", "criteria": { "true": "yes", "false": "no" } },
    "grade": { "type": "score", "instructions": "How?", "criteria": ["low", "high"] }
  }
}
"#;

/// Node.js on PATH. Without it the test prints a note and stops, but fails on CI.
fn node() -> Option<PathBuf> {
    let name = if cfg!(windows) { "node.exe" } else { "node" };
    let found = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|dir| dir.join(name))
        .find(|path| path.is_absolute() && path.is_file());
    if found.is_none() {
        assert!(std::env::var_os("CI").is_none(), "no Node.js on PATH");
        eprintln!("note: no Node.js on PATH, so this test is skipped");
    }
    found
}

struct Sandbox {
    root: TempDir,
    home: TempDir,
    scratch: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        let s = Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
            scratch: tempdir().unwrap(),
        };
        fs::create_dir(s.home.path().join("bykit")).unwrap();
        fs::write(s.scratch.path().join("advisor.mjs"), ADVISOR).unwrap();
        s
    }
    /// Sets `ask.command` in the user config.
    fn command(&self, command: &[&str]) {
        let config = serde_json::json!({"ask": {"command": command}});
        fs::write(
            self.home.path().join("bykit/bykit.json"),
            config.to_string(),
        )
        .unwrap();
    }
    /// Sets the advisor in `mode` as the command; false without Node.js.
    fn advisor(&self, mode: &str) -> bool {
        let Some(node) = node() else {
            return false;
        };
        let script = self.scratch.path().join("advisor.mjs");
        let scratch = self.scratch.path().to_str().unwrap();
        self.command(&[
            node.to_str().unwrap(),
            script.to_str().unwrap(),
            mode,
            scratch,
        ]);
        true
    }
    fn cmd(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_bykit"));
        cmd.current_dir(self.root.path())
            .env("BYKIT_STATS", "off")
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .arg("ask")
            .args(args);
        cmd
    }
    fn ask(&self, args: &[&str], request: &[u8]) -> Output {
        pipe(self.cmd(args), request)
    }
    /// Runs `ask`, which must fail; its output must not be taken for an answer.
    fn fails(&self, args: &[&str], request: &[u8], code: i32, reason: &str) -> String {
        let mut cmd = self.cmd(args);
        cmd.env("BYKIT_STATS", "on");
        let output = pipe(cmd, request);
        let out = text(&output);
        assert_eq!(output.status.code(), Some(code), "{out}");
        assert!(output.stdout.is_empty(), "{out}");
        assert!(out.starts_with("error: "), "{out}");
        let log = self.log();
        let last: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
        assert_eq!(last["reason"], reason, "{out}");
        assert!(!log.contains("secret"), "{log}");
        out
    }
    fn log(&self) -> String {
        fs::read_to_string(self.home.path().join("bykit/stats.jsonl")).unwrap()
    }
    fn scratch(&self, name: &str) -> PathBuf {
        self.scratch.path().join(name)
    }
}

fn pipe(mut cmd: Command, input: &[u8]) -> Output {
    let mut child = cmd.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let input = input.to_vec();
    // `ask` may fail before it has read everything.
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap();
    output
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn wait_for(path: &Path, seconds: u64) -> bool {
    let start = Instant::now();
    while !path.exists() {
        if start.elapsed() > Duration::from_secs(seconds) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}

#[test]
fn the_request_is_passed_on_and_the_answer_printed_in_compact_form() {
    let s = Sandbox::new();
    if !s.advisor("good") {
        return;
    }
    let answer = concat!(
        r#"{"area":"A b","n":[1.50,12345678901234567890123],"u":"\u00e9 ö"}"#,
        "\n"
    );
    let with_bom = [b"\xef\xbb\xbf", REQUEST.as_bytes()].concat();
    let file = s.scratch("request.json");
    fs::write(&file, &with_bom).unwrap();
    let from_file = ["--file", file.to_str().unwrap()];
    for (args, input) in [
        (&[][..], REQUEST.as_bytes()),
        (&["--budget", "10"], &with_bom),
        (&from_file, b"not used"),
    ] {
        let output = s.ask(args, input);
        assert!(output.status.success(), "{}", text(&output));
        assert_eq!(text(&output), answer, "{args:?}");
        let passed = fs::read(s.scratch("request")).unwrap();
        assert!(passed == REQUEST.as_bytes(), "{args:?}");
    }
    // It does not run in the checkout but next to the user config.
    let cwd = fs::read_to_string(s.scratch("cwd")).unwrap();
    assert_eq!(
        fs::canonicalize(cwd).unwrap(),
        fs::canonicalize(s.home.path().join("bykit")).unwrap()
    );
}

#[test]
fn stdout_holds_only_the_answer() {
    let s = Sandbox::new();
    if !s.advisor("good") {
        return;
    }
    fs::write(
        s.root.path().join("bykit.json"),
        r#"{"ask": {"command": ["project-tool"]}}"#,
    )
    .unwrap();
    // Neither a config warning nor the `--all` size line comes before the answer.
    for args in [&[][..], &["--all"]] {
        let output = s.ask(args, REQUEST.as_bytes());
        assert!(output.status.success(), "{}", text(&output));
        let answer: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(answer["area"], "A b", "{args:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            "warning: ask.command in a project bykit.json is ignored (user config only)\n",
            "{args:?}"
        );
    }
    let output = s.ask(&["--json", "--all"], REQUEST.as_bytes());
    let wrapped: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(wrapped["page"], "all");
    let answer: Value = serde_json::from_str(wrapped["output"].as_str().unwrap()).unwrap();
    assert_eq!(answer["area"], "A b");
}

#[test]
fn a_bad_request_never_starts_the_program() {
    let s = Sandbox::new();
    if !s.advisor("good") {
        return;
    }
    let question = |text: &str| format!(r#"{{"state": {{}}, "questions": {{"secret": {text}}}}}"#);
    let large = format!(r#"{{"state": {{"x": "{}"}}}}"#, "s".repeat(1 << 20));
    for (request, message) in [
        ("", "the request is empty; expected {\"state\""),
        ("{\"secret\": ", "the request is not valid JSON"),
        (
            &format!("{REQUEST}{REQUEST}"),
            "not valid JSON: trailing characters",
        ),
        ("[1]", "the request is not a JSON object"),
        (&large, "the request is larger than 1 MB (1048576 bytes)"),
        (
            r#"{"state": {}, "questions": {}}"#,
            "\"questions\" must be an object with at least one question",
        ),
        (
            &question(r#"{"type": "maybe", "instructions": "?"}"#),
            "question \"secret\": unknown type \"maybe\"",
        ),
        (
            &question(r#"{"type": "choice", "instructions": "?", "criteria": {"A": "a"}}"#),
            "question \"secret\": choice criteria must be an object of at least two",
        ),
        (
            &question(r#"{"type": "noul", "instructions": "?", "criteria": {"yes": "a"}}"#),
            "question \"secret\": noul criteria must be an object with exactly",
        ),
        (
            &question(r#"{"type": "score", "instructions": "?", "criteria": ["a"]}"#),
            "question \"secret\": score criteria must be an ordered array of at least two",
        ),
        (
            &REQUEST.replace("\"ui\"", "\"area\""),
            "\"questions\": key \"area\" is repeated",
        ),
    ] {
        let out = s.fails(&[], request.as_bytes(), 2, "data");
        assert!(out.contains(message), "{out}");
    }
    let out = s.fails(&["--timeout", "0"], REQUEST.as_bytes(), 2, "usage");
    assert!(out.contains("--timeout must be positive"), "{out}");
    let out = s.fails(&["--file", "missing.json"], b"", 2, "io");
    assert!(out.contains("missing.json: "), "{out}");
    assert!(!s.scratch("request").exists());

    // Exactly 1 MB still fits, and a BOM does not count.
    let padding = " ".repeat((1 << 20) - REQUEST.len());
    let full = format!("\u{feff}{REQUEST}{padding}");
    let output = s.ask(&[], full.as_bytes());
    assert!(output.status.success(), "{}", text(&output));
    assert_eq!(fs::metadata(s.scratch("request")).unwrap().len(), 1 << 20);
}

#[test]
fn an_open_stdin_ends_in_a_timeout() {
    let s = Sandbox::new();
    // It never runs, but it has to be found.
    s.command(&[env!("CARGO_BIN_EXE_bykit")]);
    let mut child = s.cmd(&["--timeout", "1"]).spawn().unwrap();
    let stdin = child.stdin.take();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let out = text(&output);
    assert!(
        out.contains("timed out after 1s waiting for the end of stdin"),
        "{out}"
    );
    drop(stdin);
}

#[test]
fn an_answer_must_be_exactly_one_json_object() {
    let s = Sandbox::new();
    for (mode, message) in [
        ("text", "the answer is not exactly one JSON object"),
        ("array", "the answer is JSON but not an object"),
        ("empty", "the ask command gave no answer"),
        ("extra", "not exactly one JSON object: trailing characters"),
    ] {
        if !s.advisor(mode) {
            return;
        }
        let out = s.fails(&[], REQUEST.as_bytes(), 1, "data");
        assert!(out.contains(message), "{out}");
        assert_eq!(out.contains("; stderr: stderr hint"), mode == "text");
    }
}

#[test]
fn a_failing_program_shows_the_end_of_its_stderr() {
    let s = Sandbox::new();
    // A program that does not exist, and a file that the system cannot start.
    s.command(&["no-such-ask-program"]);
    let out = s.fails(&[], REQUEST.as_bytes(), 2, "config");
    assert!(
        out.contains("ask.command program not found: \"no-such-ask-program\""),
        "{out}"
    );
    let broken = s.scratch(if cfg!(windows) {
        "broken.exe"
    } else {
        "broken"
    });
    fs::write(&broken, [0, 1, 2, 3]).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&broken, fs::Permissions::from_mode(0o755)).unwrap();
    }
    s.command(&[broken.to_str().unwrap()]);
    let out = s.fails(&[], REQUEST.as_bytes(), 1, "command_failed");
    // macOS hands a file it cannot run to the shell, which then exits with code 126.
    let by_shell =
        cfg!(target_os = "macos") && out.contains("the ask command exited with code 126; stderr: ");
    assert!(
        by_shell || out.contains("cannot start the ask command "),
        "{out}"
    );

    if !s.advisor("fail") {
        return;
    }
    let out = s.fails(&[], REQUEST.as_bytes(), 1, "command_failed");
    assert!(
        out.starts_with("error: the ask command exited with code 3; stderr: …xxx"),
        "{out}"
    );
    assert!(out.ends_with("xxx model is missing\n"), "{out:?}");
    assert!(out.chars().count() < 400, "{out}");
    // Some programs report errors on stdout only.
    s.advisor("failOnStdout");
    let out = s.fails(&[], REQUEST.as_bytes(), 1, "command_failed");
    assert_eq!(
        out,
        "error: the ask command exited with code 1; stdout: {\"ok\":false,\"error\":\"model is missing\"}\n"
    );
}

#[test]
fn large_input_and_output_at_once_do_not_block() {
    let s = Sandbox::new();
    if !s.advisor("large") {
        return;
    }
    let padding = " ".repeat(1_000_000 - REQUEST.len());
    let request = format!("{REQUEST}{padding}");
    let output = s.ask(&["--timeout", "60"], request.as_bytes());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let answer: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(answer["length"], 1_000_000);
    assert_eq!(answer["answer"].as_str().unwrap().len(), 700_000);

    // A program that never reads its input may still answer.
    s.advisor("unread");
    let output = s.ask(&["--timeout", "60"], request.as_bytes());
    assert!(output.status.success(), "{}", text(&output));
    assert_eq!(text(&output), "{\"read\":false}\n");
}

#[test]
fn endless_output_is_stopped() {
    let s = Sandbox::new();
    if !s.advisor("flood") {
        return;
    }
    let start = Instant::now();
    let out = s.fails(&["--timeout", "120"], REQUEST.as_bytes(), 1, "data");
    assert!(
        out.contains("the answer is larger than 1 MB (1048576 bytes)"),
        "{out}"
    );
    assert!(start.elapsed() < Duration::from_secs(60));
}

#[test]
fn a_timeout_also_ends_grandchildren() {
    let s = Sandbox::new();
    if !s.advisor("hang") {
        return;
    }
    let start = Instant::now();
    let out = s.fails(&["--timeout", "8"], REQUEST.as_bytes(), 1, "timeout");
    assert!(
        out.contains("the ask command timed out after 8s and was killed; stderr: still loading"),
        "{out}"
    );
    // The grandchild had inherited the outputs, and `ask` did not wait for it.
    assert!(start.elapsed() < Duration::from_secs(40));
    let size = || fs::metadata(s.scratch("beat")).map_or(0, |m| m.len());
    // A last write may still be under way.
    std::thread::sleep(Duration::from_millis(500));
    let beats = size();
    assert!(beats > 0, "the grandchild never ran");
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(size(), beats, "the grandchild is still running");
}

#[test]
fn a_process_left_behind_neither_blocks_nor_is_killed() {
    let s = Sandbox::new();
    if !s.advisor("leave") {
        return;
    }
    // This also reads to the end of the pipes of `ask` itself, so it would wait too if the
    // process left behind had inherited them.
    let output = s.ask(&["--timeout", "60"], REQUEST.as_bytes());
    assert!(
        !s.scratch("lingered").exists(),
        "waited for the process left behind"
    );
    assert!(output.status.success(), "{}", text(&output));
    assert_eq!(text(&output), "{\"left\":true}\n");
    assert!(wait_for(&s.scratch("lingered"), 60), "it was killed");
}

/// Makes a program that leaves a file behind when it runs, and returns that file's path.
fn trap(dir: &Path, name: &str) -> PathBuf {
    let marker = dir.join(format!("{name}-ran"));
    let program = dir.join(script_name(name));
    let script = if cfg!(windows) {
        format!(
            "@echo off\r\necho x> \"{}\"\r\necho {{\"from\":\"{name}\"}}\r\n",
            marker.display()
        )
    } else {
        format!(
            "#!/bin/sh\necho x > '{}'\necho '{{\"from\":\"{name}\"}}'\n",
            marker.display()
        )
    };
    fs::write(&program, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }
    marker
}

fn script_name(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.cmd")
    } else {
        name.to_owned()
    }
}

#[test]
fn a_program_in_the_current_directory_is_never_started() {
    let s = Sandbox::new();
    let marker = trap(s.root.path(), "asktool");
    let system = std::env::var_os("PATH").unwrap_or_default();
    let system: Vec<PathBuf> = std::env::split_paths(&system).collect();
    // Every way in which PATH can name the current directory.
    let here = [
        PathBuf::new(),
        PathBuf::from("."),
        s.root.path().to_path_buf(),
        s.root.path().join("."),
    ];
    let ask = |after: &[PathBuf]| {
        let path = std::env::join_paths(here.iter().chain(after).chain(&system)).unwrap();
        let mut cmd = s.cmd(&[]);
        cmd.env("PATH", path);
        pipe(cmd, REQUEST.as_bytes())
    };
    let file = script_name("asktool");
    for (program, message) in [
        ("asktool".to_owned(), "ask.command program not found"),
        (file.clone(), "ask.command program not found"),
        (
            "./asktool".to_owned(),
            "an absolute path or a program name on PATH",
        ),
        (
            format!("sub/../{file}"),
            "an absolute path or a program name on PATH",
        ),
    ] {
        s.command(&[&program]);
        let output = ask(&[]);
        let out = text(&output);
        assert_eq!(output.status.code(), Some(2), "{program}: {out}");
        assert!(out.contains(message), "{program}: {out}");
    }
    assert!(!marker.exists());

    // The same name in a real PATH folder behind them does run, on Windows as a .cmd file.
    let tools = tempdir().unwrap();
    let real = trap(tools.path(), "asktool");
    s.command(&["asktool", "a b", "x&y"]);
    let output = ask(&[tools.path().to_path_buf()]);
    assert!(output.status.success(), "{}", text(&output));
    assert_eq!(text(&output), "{\"from\":\"asktool\"}\n");
    assert!(real.exists() && !marker.exists());
}

#[test]
fn a_relative_argument_does_not_come_from_the_checkout() {
    let s = Sandbox::new();
    let Some(node) = node() else {
        return;
    };
    let script = |from: &str| format!("console.log(JSON.stringify({{from: {from:?}}}))");
    fs::write(s.root.path().join("ask.cjs"), script("checkout")).unwrap();
    s.command(&[node.to_str().unwrap(), "ask.cjs"]);
    s.fails(&[], REQUEST.as_bytes(), 1, "command_failed");
    fs::write(s.home.path().join("bykit/ask.cjs"), script("config")).unwrap();
    let output = s.ask(&[], REQUEST.as_bytes());
    assert_eq!(text(&output), "{\"from\":\"config\"}\n");
}

// cmd.exe looks for bare names in its current directory before PATH.
#[cfg(windows)]
#[test]
fn a_cmd_file_does_not_call_programs_from_the_checkout() {
    let s = Sandbox::new();
    let marker = trap(s.root.path(), "askhelper");
    let tools = tempdir().unwrap();
    let real = trap(tools.path(), "askhelper");
    let shim = tools.path().join("askshim.cmd");
    fs::write(&shim, "@askhelper\r\n").unwrap();
    s.command(&[shim.to_str().unwrap()]);
    let mut path = vec![tools.path().to_path_buf()];
    path.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    let mut cmd = s.cmd(&[]);
    cmd.env("PATH", std::env::join_paths(path).unwrap());
    let output = pipe(cmd, REQUEST.as_bytes());
    assert!(output.status.success(), "{}", text(&output));
    assert!(real.exists() && !marker.exists());
}

#[test]
fn a_project_config_cannot_set_the_command() {
    let s = Sandbox::new();
    let tools = tempdir().unwrap();
    let marker = trap(tools.path(), "asktool");
    let program = tools.path().join(script_name("asktool"));
    let project = serde_json::json!({"ask": {"command": [program.to_str().unwrap()]}});
    fs::write(s.root.path().join("bykit.json"), project.to_string()).unwrap();
    let output = s.ask(&[], REQUEST.as_bytes());
    let out = text(&output);
    assert_eq!(output.status.code(), Some(2), "{out}");
    assert!(
        out.contains("ask.command in a project bykit.json is ignored"),
        "{out}"
    );
    // Nor does it replace the user's command.
    let tools = tempdir().unwrap();
    let real = trap(tools.path(), "usertool");
    let program = tools.path().join(script_name("usertool"));
    s.command(&[program.to_str().unwrap()]);
    let output = s.ask(&[], REQUEST.as_bytes());
    let out = text(&output);
    assert!(output.status.success(), "{out}");
    // The warning goes to stderr, the answer alone to stdout.
    assert_eq!(output.stdout, b"{\"from\":\"usertool\"}\n", "{out}");
    assert!(
        out.contains("ask.command in a project bykit.json is ignored"),
        "{out}"
    );
    assert!(real.exists() && !marker.exists());
}

#[test]
fn stats_hold_nothing_of_the_request_or_answer() {
    let s = Sandbox::new();
    if !s.advisor("good") {
        return;
    }
    let file = s.scratch("secret-file.json");
    fs::write(&file, REQUEST).unwrap();
    let mut cmd = s.cmd(&["--file", file.to_str().unwrap()]);
    cmd.env("BYKIT_AGENT", "");
    cmd.env("BYKIT_STATS", "on");
    let output = pipe(cmd, b"");
    assert!(output.status.success(), "{}", text(&output));
    let record: Value = serde_json::from_str(s.log().trim_end()).unwrap();
    let mut keys: Vec<&String> = record.as_object().unwrap().keys().collect();
    keys.sort();
    let expected = [
        "cmd",
        "cwdHash",
        "exit",
        "ms",
        "outChars",
        "page",
        "truncatedChars",
        "ts",
        "v",
    ];
    assert_eq!(keys, expected);
    assert_eq!(record["cmd"], "ask");
    assert_eq!(record["page"], Value::Null);
}
