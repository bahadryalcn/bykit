//! `bykit run` on logs of script wrappers (npm, pnpm, yarn v1), `npm install` and
//! `docker build --progress=plain`, and on logs of every test tool where a summary could hide
//! a line the generic output shows. No test needs these tools: every log is replayed.
//!
//! `tests/fixtures/run/*.log` are RECORDED on Windows 11 with output redirected to a file. Only
//! machine paths were replaced (by `C:\work`, `C:\pnpm`); every other byte is as recorded, also
//! colour codes and the CRLF of tsc. Tools: npm 11.19.1 (`npm11-*`), npm 6.14.18 (`npm6-*`),
//! pnpm 12.21.0, yarn 1.22.22, jest 30.5.2, Vitest 4.1.12, TypeScript 5.9.3, ESLint 9.39.5,
//! Node 24.22.1; docker CLI 29.8.2 and buildx 0.38.1 (BuildKit version unrecorded), docker-container
//! driver (`docker-*`); pytest 9.0.0, pytest-xdist 3.8.0 and pytest-cov 7.1.0 (`pytest9-*`, with
//! `CI=1` for `pytest9-ci`), Python 3.12.10; cargo 1.99.0 (`cargo199-*`). Logs without
//! `PASS`/`✓` rows come from jest and Vitest detecting a coding agent. Everything written in
//! this file is HANDWRITTEN: the pnpm 10 layout, the go logs, the other pytest and cargo logs,
//! the docker driver's export lines and all changed or hostile logs.

use assert_cmd::cargo::cargo_bin_cmd;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/run")
        .join(format!("{name}.log"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `bykit run` (with extra bykit arguments) on a script that prints `log` and exits with `code`.
fn replay(log: &str, code: i32, extra: &[&str]) -> String {
    let home = tempdir().unwrap();
    std::fs::write(home.path().join("log.txt"), log).unwrap();
    let (program, args): (PathBuf, Vec<String>) = if cfg!(windows) {
        let script = home.path().join("print.cmd");
        std::fs::write(
            &script,
            format!("@echo off\r\ntype \"%~dp0log.txt\"\r\nexit /b {code}\r\n"),
        )
        .unwrap();
        (script, Vec::new())
    } else {
        let script = home.path().join("print.sh");
        std::fs::write(
            &script,
            format!("cat \"$(dirname \"$0\")/log.txt\"\nexit {code}\n"),
        )
        .unwrap();
        (PathBuf::from("sh"), vec![script.display().to_string()])
    };
    let output = cargo_bin_cmd!("bykit")
        .current_dir(home.path())
        .env("APPDATA", home.path())
        .env("LOCALAPPDATA", home.path())
        .env("XDG_STATE_HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path())
        .env("HOME", home.path())
        .env("BYKIT_STATS", "off")
        .arg("run")
        .args(extra)
        .arg("--")
        .arg(&program)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(code), "{log}");
    format!(
        "{}{}",
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap()
    )
}

/// What `bykit run` prints before its `log:` line, or before its `exit:` line when the output
/// shows the whole log and leaves out its path.
fn shown(log: &str, code: i32) -> String {
    let text = replay(log, code, &[]);
    let exit = text.rfind("exit: ").unwrap();
    let line = text[..exit.saturating_sub(1)]
        .rfind('\n')
        .map_or(0, |at| at + 1);
    let at = if text[line..].starts_with("log: ") {
        line
    } else {
        exit
    };
    assert!(
        text[at..].trim_end().ends_with(&format!("exit: {code}")),
        "{text}"
    );
    text[..at].to_owned()
}

#[track_caller]
fn summary(log: &str, code: i32, expected: &str) {
    assert_eq!(shown(log, code), expected);
}

/// The summary, or the whole short log without a `log:` line when that is shorter: which one
/// depends on the length of the log's path, so on the platform.
#[track_caller]
fn summary_or_whole(log: &str, code: i32, expected: &str) {
    let text = shown(log, code);
    assert!(
        text == expected || text.trim_end() == log.trim_end(),
        "{text}"
    );
}

/// Whether the generic output takes `line` for a passing test (`is_passing` in `process`).
fn passing(line: &str) -> bool {
    let line = line.trim();
    ["ok ", "ok\t", "✔", "✓", "√", "PASS ", "PASS:"]
        .iter()
        .any(|start| line.starts_with(start))
        || line == "PASS"
        || line
            .strip_suffix("ok")
            .is_some_and(|before| before.trim_end().ends_with("..."))
}

/// The generic output always ends with the last eight lines of the log as they are; no summary
/// does that. Below diagnostics, it leaves out passing tests and blank lines at the top or after
/// another, but never the last line.
#[track_caller]
fn generic(log: &str, code: i32) {
    let mut lines: Vec<&str> = log.split('\n').collect();
    if log.ends_with('\n') {
        lines.pop();
    }
    // A small successful output prints whole, its lines unclipped.
    let whole = code == 0 && lines.len() <= 40 && log.chars().count() <= 2000;
    let clip = if whole { usize::MAX } else { 200 };
    let mut tail: Vec<String> = lines[lines.len().saturating_sub(8)..]
        .iter()
        .map(|l| l.chars().take(clip).collect())
        .collect();
    while tail.last().is_some_and(|l| l.trim().is_empty()) {
        tail.pop();
    }
    let text = shown(log, code);
    if text.contains("… last lines:\n") {
        let last = tail.len().saturating_sub(1);
        let mut blank = true;
        tail = (tail.into_iter().enumerate())
            .filter(|(at, line)| {
                let empty = line.trim().is_empty();
                let keep = *at == last || !(passing(line) || (empty && blank));
                if keep {
                    blank = empty;
                }
                keep
            })
            .map(|(_, line)| line)
            .collect();
    }
    let tail: String = tail.iter().map(|l| format!("{l}\n")).collect();
    assert!(
        !tail.is_empty() && text.ends_with(&tail),
        "not the generic output:\n{text}\nfor:\n{log}"
    );
}

/// `log` with one change; panics when the text to change is missing.
#[track_caller]
fn swap(log: &str, from: &str, to: &str) -> String {
    assert!(log.contains(from), "{from:?} is missing in:\n{log}");
    log.replacen(from, to, 1)
}

fn npm(script: &str, command: &str, body: &str) -> String {
    format!("\n> demo@1.0.0 {script}\n> {command}\n\n{body}")
}

fn pnpm10(script: &str, command: &str, body: &str, code: i32) -> String {
    let mut log = format!("\n> demo@1.0.0 {script} /work/demo\n> {command}\n\n{body}");
    if code != 0 {
        log.push_str(&format!(
            "\u{2009}ELIFECYCLE\u{2009} Command failed with exit code {code}.\n"
        ));
    }
    log
}

fn yarn(command: &str, body: &str, code: i32) -> String {
    let end = if code == 0 {
        "Done in 0.53s.\n".to_owned()
    } else {
        format!(
            "error Command failed with exit code {code}.\ninfo Visit https://yarnpkg.com/en/docs/cli/run for documentation about this command.\n"
        )
    };
    format!("yarn run v1.22.22\n$ {command}\n{body}{end}")
}

const JEST_FAIL: &str = "FAIL jest/fail.test.js > math › adds wrong (2:44): expect(received).toBe(expected) // Object.is equality | Expected: 3 | Received: 2\nTest Suites: 1 failed, 1 passed, 2 total\nTests: 1 failed, 1 passed, 2 total\n";
const JEST_PASS: &str = "Test Suites: 1 passed, 1 total\nTests: 1 passed, 1 total\n";
const JEST_COMMAND: &str = "jest jest/fail.test.js jest/pass.test.js";
const GO_FAIL_LOG: &str = "--- FAIL: TestAdd (0.00s)\n    math_test.go:12: Add(1, 2) = 4, want 3\n--- FAIL: TestSub (0.00s)\n    math_test.go:20: Sub(1, 2) = 1, want -1\nFAIL\nFAIL\texample.com/demo/math\t0.004s\nok  \texample.com/demo/a\t0.002s\nok  \texample.com/demo/b\t0.002s\nok  \texample.com/demo/c\t0.002s\nFAIL\n";
const GO_FAIL: &str = "FAIL example.com/demo/math\n  TestAdd: math_test.go:12: Add(1, 2) = 4, want 3\n  TestSub: math_test.go:20: Sub(1, 2) = 1, want -1\ngo test: 2 failures in 1 of 4 packages\n";
const GO_PASS_LOG: &str = "ok  \texample.com/demo/math\t0.004s\nok  \texample.com/demo/a\t0.002s\nok  \texample.com/demo/b\t0.002s\nok  \texample.com/demo/c\t0.002s\n";

// Handwritten Playwright list reporter replay; no browser installation required.
fn playwright_log(failed: bool) -> (String, String) {
    let mut log = String::from("\nRunning 12 tests using 2 workers\n\n");
    for id in 1..=12 {
        let mark = if failed && id == 12 { "✘" } else { "✓" };
        log.push_str(&format!(
            "  {mark}  {id} [chromium] › example.spec.ts:{id}:1 › case {id} (20ms)\n"
        ));
    }
    let suffix = if failed {
        "  1) [chromium] › example.spec.ts:12:1 › case 12\n\n    Error: expect(received).toBe(expected)\n    Expected: 2\n    Received: 1\n\n      at helper (src/helper.ts:20:3)\n      at example.spec.ts:15:7\n\n  1 failed\n    [chromium] › example.spec.ts:12:1 › case 12\n  11 passed (1.2s)\n"
    } else {
        "  12 passed (1.2s)\n"
    };
    log.push_str(suffix);
    (log, suffix.into())
}

#[test]
fn playwright_list_compresses_progress_and_keeps_full_failure_stack() {
    for failed in [false, true] {
        let code = i32::from(failed);
        let (log, expected) = playwright_log(failed);
        summary(&log, code, &expected);
        summary(
            &npm("test", "playwright test", &log),
            code,
            &format!("> demo@1.0.0 test: playwright test\n{expected}"),
        );
        summary(
            &pnpm10("test", "playwright test", &log, code),
            code,
            &format!("> demo@1.0.0 test: playwright test\n{expected}"),
        );
        summary(
            &yarn("playwright test", &log, code),
            code,
            &format!("$ playwright test\n{expected}"),
        );
        let full = replay(&log, code, &["--all"]);
        assert!(full.contains(&log), "{full}");
    }
}

#[test]
fn playwright_unknown_or_incomplete_output_falls_back() {
    let (log, _) = playwright_log(false);
    for changed in [
        log.replace("12 passed", "11 passed"),
        log.replace("Running 12", "Running 13"),
        log.replace("case 2 (20ms)", "case 2 (20ms) (retry #1)"),
        format!("{log}Error: browser crashed\n    at launch (browser.js:2:1)\n"),
    ] {
        let text = replay(&changed, 0, &[]);
        assert!(!text.starts_with("  12 passed"), "{text}");
        assert!(text.contains("exit: 0"));
    }
    let text = replay(
        &format!("{log}Error: browser crashed\n    at launch (browser.js:2:1)\n"),
        1,
        &[],
    );
    assert!(
        text.contains("browser crashed") && text.contains("browser.js:2:1"),
        "{text}"
    );
}

#[test]
fn playwright_failure_details_mask_credentials_without_losing_frames() {
    let (log, _) = playwright_log(true);
    let log = log.replace(
        "    Received: 1",
        "    Received: 1\n    Authorization: Bearer private-value",
    );
    let text = replay(&log, 1, &[]);
    assert!(!text.contains("private-value"), "{text}");
    assert!(text.contains("src/helper.ts:20:3"), "{text}");
    assert!(!text.contains("case 1 (20ms)"), "{text}");
}

// ------------------------------------------------------------------------------- wrappers

#[test]
fn recorded_npm_scripts_show_the_script_then_the_tools_summary() {
    summary(
        &fixture("npm11-jest-fail-ansi"),
        1,
        &format!("> demo@1.0.0 test: {JEST_COMMAND}\n{JEST_FAIL}"),
    );
    summary(
        &fixture("npm11-vitest-fail"),
        1,
        "> demo@1.0.0 vt: vitest run vitest/fail.test.mjs\nFAIL vitest/fail.test.mjs > adds wrong (2:42): AssertionError: expected 2 to be 3 // Object.is equality\nTest Files  1 failed (1)\nTests  1 failed (1)\n",
    );
    summary(
        &fixture("npm11-vitest-pass"),
        0,
        "> demo@1.0.0 vt:pass: vitest run vitest/pass.test.mjs\nTest Files  1 passed (1)\nTests  1 passed (1)\n",
    );
    // npm 6 adds the folder to its banner and an error trailer after a failure.
    summary(
        &fixture("npm6-jest-fail"),
        1,
        &format!("> demo@1.0.0 test: {JEST_COMMAND}\n{JEST_FAIL}"),
    );
    summary(
        &fixture("npm6-tsc-fail"),
        2,
        "> demo@1.0.0 types: tsc --noEmit -p .\nbad.ts:1:7 TS2322 Type 'number' is not assignable to type 'string'.\n",
    );
}

#[test]
fn recorded_pnpm_and_yarn_scripts_are_unwrapped() {
    let jest = format!("$ {JEST_COMMAND}\n{JEST_FAIL}");
    let tsc = "$ tsc --noEmit -p .\nbad.ts:1:7 TS2322 Type 'number' is not assignable to type 'string'.\n";
    summary(&fixture("pnpm12-jest-fail"), 1, &jest);
    summary(
        &fixture("pnpm12-jest-pass"),
        0,
        &format!("$ jest jest/pass.test.js\n{JEST_PASS}"),
    );
    summary_or_whole(&fixture("pnpm12-tsc-fail"), 2, tsc);
    summary(&fixture("yarn1-tsc-fail"), 2, tsc);
}

#[test]
fn recorded_nested_scripts_show_every_level() {
    summary(
        &fixture("npm11-jest-nested-fail"),
        1,
        &format!("> demo@1.0.0 unitfail: npm run test\n> test: {JEST_COMMAND}\n{JEST_FAIL}"),
    );
    summary(
        &fixture("npm11-jest-nested3-pass"),
        0,
        &format!("> demo@1.0.0 outer: npm run unit\n> unit: npm run test:pass\n> test:pass: jest jest/pass.test.js\n{JEST_PASS}"),
    );
    summary(
        &fixture("npm11-yarn-jest-pass"),
        0,
        &format!("> demo@1.0.0 ny: yarn run test:pass\n$ jest jest/pass.test.js\n{JEST_PASS}"),
    );
    summary(
        &fixture("pnpm12-nested-fail"),
        1,
        &format!("$ pnpm run test\n$ {JEST_COMMAND}\n{JEST_FAIL}"),
    );
    summary(
        &fixture("yarn1-nested-pass"),
        0,
        &format!("$ yarn run test:pass\n$ jest jest/pass.test.js\n{JEST_PASS}"),
    );
    summary(
        &fixture("yarn1-nested-fail"),
        1,
        &format!("$ yarn run test\n$ {JEST_COMMAND}\n{JEST_FAIL}"),
    );
}

#[test]
fn go_test_runs_through_every_wrapper() {
    let go = "go test ./...";
    let npm_head = format!("> demo@1.0.0 test: {go}\n");
    summary(
        &npm("test", go, GO_FAIL_LOG),
        1,
        &format!("{npm_head}{GO_FAIL}"),
    );
    summary(
        &pnpm10("test", go, GO_FAIL_LOG, 1),
        1,
        &format!("{npm_head}{GO_FAIL}"),
    );
    summary(&yarn(go, GO_FAIL_LOG, 1), 1, &format!("$ {go}\n{GO_FAIL}"));
    summary(
        &format!("$ {go}\n{GO_FAIL_LOG}[ELIFECYCLE] Command failed with exit code 1.\n"),
        1,
        &format!("$ {go}\n{GO_FAIL}"),
    );
    for (log, head) in [
        (npm("test", go, GO_PASS_LOG), npm_head.clone()),
        (pnpm10("test", go, GO_PASS_LOG, 0), npm_head),
        (yarn(go, GO_PASS_LOG, 0), format!("$ {go}\n")),
    ] {
        summary(&log, 0, &format!("{head}go test: ok in 4 packages\n"));
    }
}

#[test]
fn small_wrapped_logs_and_silent_tools_stay_generic() {
    // The whole log is as short as its summary would be.
    generic(&fixture("npm11-tsc-fail"), 2);
    generic(&fixture("npm11-eslint-fail"), 1);
    // A tool that printed nothing may not have run.
    generic(&fixture("npm11-tsc-clean"), 0);
    generic(&npm("lint", "eslint .", ""), 1);
}

#[test]
fn several_scripts_or_a_wrapper_in_the_middle_stay_generic() {
    generic(&fixture("npm11-pre-script"), 0);
    generic(&fixture("npm11-pre-script-fail"), 2);
    generic(&fixture("npm11-sequence"), 0);
    let jest = fixture("npm11-jest-fail-ansi");
    let passing = fixture("npm11-jest-nested3-pass");
    let banner = "\n> demo@1.0.0 lint\n> eslint .\n\n";
    // After the first tool, before its totals, and as a post script.
    generic(&format!("{jest}{banner}"), 1);
    generic(
        &swap(&jest, "\nTest Suites:", &format!("{banner}\nTest Suites:")),
        1,
    );
    generic(
        &format!("{passing}\n> demo@1.0.0 posttest\n> node x.js\n\n"),
        0,
    );
    // A silent script before it that does not call it.
    generic(&format!("{banner}{jest}"), 1);
    // The calling script runs more than the nested one, names another script, or uses options.
    for command in [
        "npm run test && npm run lint",
        "npm run test; exit 0",
        "npm run test || true",
        "npm run lint",
        "npm run test --workspaces",
        "npm run test -w packages/a",
        "npm run test -- a | tee out.txt",
        "jest",
    ] {
        let nested = swap(&fixture("npm11-jest-nested-fail"), "npm run test", command);
        generic(&nested, 1);
    }
    // Four levels, and a script whose nested script never printed its banner.
    generic(&npm("all", "npm run outer", &passing), 0);
    generic(&npm("all", "npm run test", JEST_PASS_LOG), 0);
    // A command of two lines.
    generic(&swap(&jest, "> jest", "> echo one\n> jest"), 1);
}

const JEST_PASS_LOG: &str = "PASS src/a.test.js\nPASS src/b.test.js\nPASS src/c.test.js\nPASS src/d.test.js\nPASS src/e.test.js\n\nTest Suites: 5 passed, 5 total\nTests:       5 passed, 5 total\nSnapshots:   0 total\nTime:        0.5 s\nRan all test suites.\n";

#[test]
fn workspace_runs_stay_generic() {
    let jest = fixture("npm11-jest-fail-ansi");
    // npm's error after a failing workspace script.
    generic(
        &format!(
            "{jest}npm error Lifecycle script `test` failed with error:\nnpm error code 1\nnpm error path C:\\work\\packages\\a\nnpm error workspace a@1.0.0\nnpm error location C:\\work\\packages\\a\nnpm error command failed\n"
        ),
        1,
    );
    // Two workspaces: the second fails after a clean first one.
    generic(
        &format!(
            "{}{}",
            npm("test", "jest", JEST_PASS_LOG),
            swap(&jest, "demo@", "other@")
        ),
        1,
    );
    // pnpm -r prefixes each line; yarn workspaces names each package.
    generic(
        "Scope: 2 of 3 workspace projects\npackages/a test$ jest\npackages/a test: Tests:       1 failed, 1 total\npackages/a test: Failed\n",
        1,
    );
    generic(
        &swap(
            &yarn("jest", JEST_PASS_LOG, 0),
            "$ jest\n",
            "\n> a\n$ jest\n",
        ),
        0,
    );
}

#[test]
fn wrapper_and_tool_must_agree_on_the_exit_code() {
    // A failing log with exit code 0, a clean log with a failing exit code.
    for name in [
        "npm11-jest-fail-ansi",
        "npm11-jest-nested-fail",
        "npm11-vitest-fail",
        "npm6-jest-fail",
        "pnpm12-jest-fail",
        "yarn1-nested-fail",
    ] {
        generic(&fixture(name), 0);
    }
    for name in [
        "npm11-vitest-pass",
        "npm11-jest-nested3-pass",
        "pnpm12-jest-pass",
        "yarn1-nested-pass",
    ] {
        generic(&fixture(name), 1);
    }
    for (log, code) in [
        (npm("test", "go test", GO_PASS_LOG), 1),
        (npm("test", "go test", GO_FAIL_LOG), 0),
        // The wrapper reports a failure after a clean tool log, or success after a failed one.
        (yarn("go test", GO_PASS_LOG, 1), 1),
        (yarn("go test", GO_FAIL_LOG, 0), 1),
        (pnpm10("test", "go test", GO_PASS_LOG, 1), 1),
        // The wrapper reports another code than the one bykit saw.
        (yarn("go test", GO_FAIL_LOG, 2), 1),
        (pnpm10("test", "go test", GO_FAIL_LOG, 134), 1),
        // Crashes and timeouts, which failing tests would not explain.
        (npm("test", "go test", GO_FAIL_LOG), 134),
        (yarn("go test", GO_FAIL_LOG, 137), 137),
        (npm("test", "go test", GO_FAIL_LOG), 124),
    ] {
        generic(&log, code);
    }
    generic(&fixture("npm11-abort"), 134);
}

#[test]
fn missing_unknown_or_extra_trailers_stay_generic() {
    let yarn_log = fixture("yarn1-nested-fail");
    let info =
        "info Visit https://yarnpkg.com/en/docs/cli/run for documentation about this command.\n";
    let one = format!("error Command failed with exit code 1.\n{info}");
    // One trailer too few and one too many.
    generic(&swap(&yarn_log, &one, ""), 1);
    generic(&format!("{yarn_log}{one}"), 1);
    generic(
        &swap(&yarn("go test", GO_PASS_LOG, 0), "Done in 0.53s.\n", ""),
        0,
    );
    let pnpm = fixture("pnpm12-nested-fail");
    generic(
        &swap(
            &pnpm,
            "[ELIFECYCLE] Test failed. See above for more details.\n",
            "",
        ),
        1,
    );
    generic(&format!("{pnpm}[WARN] Local package.json exists\n"), 1);
    let npm6 = fixture("npm6-tsc-fail");
    generic(&swap(&npm6, "errno 2", "errno 3"), 2);
    generic(
        &swap(
            &npm6,
            "Failed at the demo@1.0.0 types",
            "Failed at the demo@1.0.0 lint",
        ),
        2,
    );
    generic(
        &swap(
            &npm6,
            "npm ERR! Exit status 2\n",
            "npm ERR! Exit status 2\nnpm ERR! spawn ENOENT\n",
        ),
        2,
    );
    generic(
        &format!("{npm6}npm ERR! Test failed.  See above for more details.\n"),
        2,
    );
    // npm 11 prints no trailer, so any error of its own is another failure.
    generic(
        &format!("{}npm error code EPERM\n", fixture("npm11-vitest-fail")),
        1,
    );
}

#[test]
fn warnings_and_stray_lines_around_a_wrapped_tool_stay_generic() {
    // Recorded: pnpm tried to install first, failed, and the test still ran.
    generic(&fixture("yarn1-pnpm-auto-install"), 1);
    for log in [
        fixture("npm11-vitest-pass"),
        fixture("npm11-jest-nested3-pass"),
        npm("test", "go test", GO_PASS_LOG),
    ] {
        generic(
            &format!("npm warn config production Use --omit=dev\n{log}"),
            0,
        );
        generic(&format!("{log}npm warn exec something is off\n"), 0);
        generic(
            &format!("{log}npm notice New minor version of npm available!\n"),
            0,
        );
        generic(&format!("{log}deploy: skipped\n"), 0);
        generic(&format!("deploy: skipped\n{log}"), 0);
    }
    generic(
        &swap(
            &yarn("go test", GO_PASS_LOG, 0),
            "$ go",
            "warning package.json: No license field\n$ go",
        ),
        0,
    );
}

const PYTEST_LOG: &str = "============================= test session starts =============================\nplatform linux -- Python 3.12.1, pytest-8.1.1, pluggy-1.4.0\ncollected 2 items\n\ntests/test_a.py F.                                                       [100%]\n\n=================================== FAILURES ===================================\n_______________________________ test_alpha ____________________________________\n\n    def test_alpha():\n>       assert 1 == 2\nE       assert 1 == 2\n\ntests/test_a.py:3: AssertionError\n=========================== short test summary info ============================\nFAILED tests/test_a.py::test_alpha - assert 1 == 2\n========================= 1 failed, 1 passed in 0.10s ==========================\n";
const CARGO_LOG: &str = "   Compiling demo v0.1.0 (/work/demo)\n    Finished `test` profile [unoptimized + debuginfo] target(s) in 1.20s\n     Running unittests src/lib.rs (target/debug/deps/demo-1a2b3c)\n\nrunning 2 tests\ntest adds ... ok\ntest halves ... FAILED\n\nfailures:\n\n---- halves stdout ----\n\nthread 'halves' (101) panicked at src/lib.rs:12:9:\nhalves wrong\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n\n\nfailures:\n    halves\n\ntest result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n\nerror: test failed, to rerun pass `--lib`\n";

#[test]
fn wrapped_pytest_and_cargo_logs_may_hold_nothing_else() {
    summary(
        &npm("test", "pytest", PYTEST_LOG),
        1,
        "> demo@1.0.0 test: pytest\nFAILED tests/test_a.py::test_alpha - assert 1 == 2\n1 failed, 1 passed in 0.10s\n",
    );
    summary(
        &npm("test", "cargo test", CARGO_LOG),
        101,
        "> demo@1.0.0 test: cargo test\nFAILED halves: halves wrong\ntest result: FAILED. 1 passed; 1 failed; 0 ignored\nerror: test failed, to rerun pass `--lib`\n",
    );
    // These two summaries accept other lines around their failures; inside a wrapper that would
    // hide the other command, or a warning.
    let stray = "mypy: 4 errors in 2 files\n";
    for (command, log, code) in [("pytest", PYTEST_LOG, 1), ("cargo test", CARGO_LOG, 101)] {
        generic(&npm("test", command, &format!("{stray}{log}")), code);
        generic(&npm("test", command, &format!("{log}{stray}")), code);
    }
    let warned = swap(
        PYTEST_LOG,
        "=========================== short",
        "=============================== warnings summary ===============================\ntests/test_a.py:1: DeprecationWarning: old\n=========================== short",
    );
    generic(&npm("test", "pytest", &warned), 1);
    let warned = format!("warning: unused variable: `x`\n{CARGO_LOG}");
    generic(&npm("test", "cargo test", &warned), 101);
    // An unwrapped log with script lines in it holds more than one command as well.
    for lines in [
        "\n> demo@1.0.0 lint\n> eslint .\n\n",
        "\n> lint\n> eslint .\n\n",
        "npm error code ELIFECYCLE\n",
        "[ELIFECYCLE] Command failed with exit code 1.\n",
        "error Command failed with exit code 1.\n",
    ] {
        generic(&format!("{PYTEST_LOG}{lines}"), 1);
        generic(&format!("{CARGO_LOG}{lines}"), 101);
    }
}

#[test]
fn script_lines_never_crowd_out_the_failures() {
    let long = format!("go test {}", "./pkg/... ".repeat(60));
    let log = npm("test", long.trim(), GO_FAIL_LOG);
    let text = replay(&log, 1, &[]);
    assert!(
        text.starts_with("> demo@1.0.0 test: go test ./pkg"),
        "{text}"
    );
    assert_eq!(text.lines().next().unwrap().chars().count(), 240);
    assert!(
        text.contains("go test: 2 failures in 1 of 4 packages"),
        "{text}"
    );
    // With a small budget the generic output decides.
    let text = replay(&log, 1, &["--budget", "700"]);
    assert!(!text.starts_with("> demo"), "{text}");
    assert!(!text.contains("go test: 2 failures"), "{text}");
}

#[test]
fn many_wrapped_failures_are_counted_not_hidden() {
    let mut body = String::new();
    for i in 0..300 {
        body.push_str(&format!(
            "--- FAIL: TestCase{i} (0.00s)\n    a_test.go:{i}: wrong value {i}\n"
        ));
    }
    body.push_str("FAIL\nFAIL\texample.com/demo/a\t0.010s\nFAIL\n");
    let text = replay(&yarn("go test", &body, 1), 1, &["--budget", "2000"]);
    assert!(
        text.starts_with("$ go test\nFAIL example.com/demo/a\n  TestCase0: "),
        "{text}"
    );
    assert!(text.contains(" more failures in the log\n"), "{text}");
    assert!(
        text.contains("go test: 300 failures in 1 of 1 package"),
        "{text}"
    );
    assert!(text.chars().count() < 2000, "{}", text.len());
}

// ---------------------------------------------------------------------------- npm install

const NPM_AUDIT: &str = "\nadded 59 packages, and audited 60 packages in 4s\n\n4 packages are looking for funding\n  run `npm fund` for details\n\n5 vulnerabilities (3 moderate, 2 critical)\n\nTo address issues that do not require attention, run:\n  npm audit fix\n\nTo address all issues possible (including breaking changes), run:\n  npm audit fix --force\n\nSome issues need review, and may require choosing\na different dependency.\n\nRun `npm audit` for details.\n";
const NPM_TOTALS: &str =
    "added 59 packages, and audited 60 packages in 4s\n5 vulnerabilities (3 moderate, 2 critical)\n";

#[test]
fn npm_install_shows_totals_vulnerabilities_and_warnings() {
    summary_or_whole(
        &fixture("npm11-install"),
        0,
        "added 1 package, and audited 2 packages in 2s\nfound 0 vulnerabilities\n",
    );
    summary(NPM_AUDIT, 0, NPM_TOTALS);
    let warnings = "npm warn deprecated a@1.0.0: old\nnpm warn deprecated a@1.0.0: old\nnpm warn EBADENGINE Unsupported engine\n";
    // Its last lines, npm's advice, cost fewer tokens than the warnings with the totals.
    generic(&format!("{warnings}{NPM_AUDIT}"), 0);
    // npm's update notice is not a warning.
    let notice = "npm notice\nnpm notice New minor version of npm available! 11.1.0 -> 11.2.0\nnpm notice Changelog: https://github.com/npm/cli/releases/tag/v11.2.0\nnpm notice To update run: npm install -g npm@11.2.0\nnpm notice\n";
    summary(&format!("{NPM_AUDIT}{notice}"), 0, NPM_TOTALS);
    // Warnings are listed once, other warnings before deprecations.
    summary(
        &format!("{warnings}{NPM_AUDIT}{notice}"),
        0,
        &format!(
            "npm warn EBADENGINE Unsupported engine\nnpm warn deprecated a@1.0.0: old\n{NPM_TOTALS}"
        ),
    );
    // npm 7-9 spell the levels differently.
    summary(
        &format!("npm WARN deprecated a@1.0.0: old\n{NPM_AUDIT}"),
        0,
        &format!("npm warn deprecated a@1.0.0: old\n{NPM_TOTALS}"),
    );
}

#[test]
fn npm_install_summary_is_not_used_when_it_is_longer() {
    generic(&fixture("npm11-install-warn"), 0);
    generic(&fixture("npm11-install-scripts"), 0);
}

#[test]
fn npm_warnings_past_the_limit_are_counted_unless_they_matter() {
    let list = |text: &str| -> String {
        (0..14)
            .map(|i| format!("npm warn deprecated pkg{i}@1.0.0: {text}\n"))
            .collect()
    };
    let text = shown(
        &format!(
            "{}{NPM_AUDIT}{}",
            list("old"),
            "\nTo address all issues, run:\n  npm audit fix\n".repeat(30)
        ),
        0,
    );
    // Such a log is shorter in the generic output, which the size check picks.
    assert!(!text.contains("more npm warnings"), "{text}");
    // Earlier lines that the generic rules pick make its size unknown, so the summary counts.
    let last = "npm error A complete log";
    let more: String = (0..12)
        .map(|i| {
            format!(
                "npm error detail {i}
"
            )
        })
        .collect();
    let failing = swap(
        &fixture("npm11-install-404"),
        last,
        &format!("{more}{last}"),
    );
    let text = shown(&format!("{}{failing}", list("old")), 1);
    assert!(
        text.contains("npm warn deprecated pkg9@1.0.0: old\n"),
        "{text}"
    );
    assert!(!text.contains("pkg10@"), "{text}");
    assert!(
        text.contains("… 4 more npm warnings in the log\n"),
        "{text}"
    );
    assert!(text.starts_with("npm error code E404\n"), "{text}");
    // A warning that reads like a failure is never only counted.
    generic(&format!("{}{failing}", list("install may fail")), 1);
}

#[test]
fn npm_install_failures_show_every_error_line_and_the_npm_log() {
    summary_or_whole(
        &fixture("npm11-install-404"),
        1,
        "npm error code E404\n  404 Not Found - GET https://registry.npmjs.org/bykit-p4-no-such-package-xyz - Not found\n  404\n  404  The requested resource 'bykit-p4-no-such-package-xyz@1.0.0' could not be found or you do not have permission to access it.\n  404\n  404 Note that you can also install from a\n  404 tarball, folder, http url, or git url.\nA complete log of this run can be found in: C:\\work\\cache\\_logs\\2026-11-29T23_08_22_112Z-debug-0.log\n",
    );
    // Over budget: the first lines, a count and always the log path.
    let mut log = String::from("npm error code EUSAGE\n");
    for i in 0..200 {
        log.push_str(&format!("npm error option {i} is not known here\n"));
    }
    log.push_str(
        "npm error A complete log of this run can be found in: /cache/_logs/x-debug-0.log\n",
    );
    let text = replay(&log, 1, &["--budget", "2000"]);
    assert!(
        text.starts_with("npm error code EUSAGE\n  option 0 is not known here\n"),
        "{text}"
    );
    assert!(text.contains(" more npm error lines in the log\nA complete log of this run can be found in: /cache/_logs/x-debug-0.log\n"), "{text}");
}

#[test]
fn npm_install_mismatches_script_output_and_unknown_lines_stay_generic() {
    let ok = fixture("npm11-install");
    let failed = fixture("npm11-install-404");
    let last = "npm error A complete log";
    // Both directions of a mismatch, and errors next to a success.
    generic(&ok, 1);
    generic(NPM_AUDIT, 1);
    generic(&failed, 0);
    generic(&format!("{failed}{ok}"), 1);
    generic(&format!("npm error code EPERM\n{ok}"), 0);
    // Two installs, two failures, an unfinished error report.
    generic(&format!("{ok}{ok}"), 0);
    generic(&format!("{failed}{failed}"), 1);
    generic(&failed[..failed.find(last).unwrap()], 1);
    // Install scripts, as their own output or repeated by npm.
    generic(
        &format!("\n> demo@1.0.0 postinstall\n> node build.js\n\n{NPM_AUDIT}"),
        0,
    );
    generic(&format!("compiled 3 files\n{NPM_AUDIT}"), 0);
    for line in [
        "npm error command failed\n",
        "npm error command sh -c node-gyp rebuild\n",
        "gyp ERR! build error\n",
    ] {
        generic(&swap(&failed, last, &format!("{line}{last}")), 1);
    }
    // Other notices, log levels and lines.
    for line in [
        "npm notice Open https://www.npmjs.com/login/secret to continue\n",
        "npm http fetch GET 200 https://registry.example.com/a 12ms\n",
        "added 3 packages from 2 contributors in 1.2s\n",
        "3 vulnerabilities (2 moderate, 1 critical) were not fixed\n",
        "Downloading\r50%\n",
    ] {
        generic(&format!("{NPM_AUDIT}{line}"), 0);
        generic(&format!("{line}{NPM_AUDIT}"), 0);
    }
}

#[test]
fn npm_warnings_the_generic_output_always_shows_are_never_only_counted() {
    // `error-prone` is a failure word before the last lines, so length never decides.
    let deprecated: String = (0..14)
        .map(|i| format!("npm warn deprecated pkg{i}@1.0.0: old\n"))
        .collect();
    let failed = fixture("npm11-install-404");
    let log = format!("npm warn deprecated first@1.0.0: error-prone\n{deprecated}{failed}");
    // npm's eight error lines fill the end of the log; with seven, a warning is there too.
    assert_eq!(failed.lines().count(), 8);
    assert!(shown(&log, 1).contains("… 5 more npm warnings in the log\n"));
    generic(&log.replacen("npm error 404\n", "", 1), 1);
}

#[test]
fn npm_messages_keep_their_package_and_their_words() {
    // `error-prone` is a failure word before the last lines, so length never decides.
    let failed = format!(
        "npm warn deprecated a@1.0.0: error-prone\n{}",
        fixture("npm11-install-404")
    );
    assert!(shown(&failed, 1).contains("\n  404 Not Found - GET "));
    let tarball = "npm warn tarball tarball data for https://registry.npmjs.org/left-pad/-/left-pad-1.3.0.tgz seems to be corrupted. Trying again.\n";
    let text = shown(
        &format!(
            "{tarball}npm warn _auth: must be base64 encoded\nnpm warn invalid token at line 3\n{failed}"
        ),
        1,
    );
    assert!(text.contains(tarball), "{text}");
    assert!(
        text.contains("npm warn _auth: must be base64 encoded\n"),
        "{text}"
    );
    assert!(
        text.contains("npm warn invalid token at line 3\n"),
        "{text}"
    );
    // Paths of a private registry stay as well, unless a part of them may be a token.
    for url in [
        "https://npm.example.com/repository/npm-group/@types%2freact-dom/-/react-dom-18.2.1.tgz",
        "https://npm.example.com:8443/artifactory/api/npm/npm-local/babel-plugin-transform-es2015-modules-commonjs",
        "https://codeload.github.com/acme/tool/tar.gz/0a1b2c3d4e5f60718293a4b5c6d7e8f901234567",
    ] {
        let text = shown(&format!("npm warn tarball {url} seems corrupted\n{failed}"), 1);
        assert!(text.contains(url), "{text}");
    }
    for token in [
        "PATHTOKEN",
        "x7Fq2Lm9ZpR4",
        "0a1b2c3d4e5f60718293a4b5c6d7e8f901234567",
        "9b2f6f0e-52c1-4b8e-9d3a-0f6f2f6f7a11",
        "aBcDeFgHiJkLmNoP",
    ] {
        let url = format!("https://npm.example.com/{token}/pkgs/");
        let warning = format!("npm warn registry Using stale data from {url}\n");
        generic(&format!("{warning}{failed}"), 1);
        let error = format!("npm error request to {url} went wrong\n");
        generic(
            &swap(
                &failed,
                "npm error A complete",
                &format!("{error}npm error A complete"),
            ),
            1,
        );
    }
    // A key block in npm's lines cannot be masked line by line.
    let key = "npm error -----BEGIN OPENSSH PRIVATE KEY-----\n";
    generic(
        &swap(
            &failed,
            "npm error A complete",
            &format!("{key}npm error A complete"),
        ),
        1,
    );
}

#[test]
fn registry_credentials_are_masked() {
    let secret = "npm_abcdefghijklmnopqrstuvwxyz0123456789";
    let failed = swap(
        &fixture("npm11-install-404"),
        "GET https://registry.npmjs.org/",
        &format!("GET https://bob:hunter2@registry.example.com/?token={secret} {secret} /"),
    );
    let text = shown(&failed, 1);
    assert!(text.starts_with("npm error code E404\n"), "{text}");
    assert!(
        text.contains("https://***@registry.example.com/?***"),
        "{text}"
    );
    for hidden in ["hunter2", "bob:", secret] {
        assert!(!text.contains(hidden), "{hidden}: {text}");
    }
    // Some registries put the token in the path; the generic output does not show this line,
    // even if it is small enough to print whole.
    let warned = format!(
        "npm warn registry Using stale data from https://npm.example.com/PATHTOKEN/pkgs/ because the host is inaccessible\n{NPM_AUDIT}"
    );
    let text = shown(&warned, 0);
    assert!(!text.contains("PATHTOKEN"), "{text}");
    assert!(text.starts_with("last 8 of "), "{text}");
    for line in [
        "_auth=c2VjcmV0",
        "_auth = c2VjcmV0",
        "_auth: \"c2VjcmV0\"",
        "//r.example.com/:_authToken='c2VjcmV0'",
    ] {
        let failed = swap(
            &fixture("npm11-install-404"),
            "npm error A complete",
            &format!("npm error bad config {line} here\nnpm error A complete"),
        );
        let text = shown(&failed, 1);
        assert!(
            text.contains("*** here\n") && !text.contains("c2VjcmV0"),
            "{text}"
        );
    }
    // Script lines are masked too.
    let log = npm(
        "test",
        "go test -registry=https://bob:hunter2@example.com/",
        GO_FAIL_LOG,
    );
    let text = shown(&log, 1);
    assert!(
        text.starts_with("> demo@1.0.0 test: go test -registry=https://***@example.com/\n"),
        "{text}"
    );
    for (command, expected) in [
        (
            "cross-env API_KEY=sk_live_51HxSECRET GITHUB_TOKEN=ghp_abcdefghijklmnopqrstuvwxyz0123456789 go test",
            "cross-env API_KEY=*** GITHUB_TOKEN=*** go test",
        ),
        (
            "go test --api-key hunter2 --password=\"hunter2 more\" ./... --author me monkey=1",
            "go test --api-key *** --password=*** ./... --author me monkey=1",
        ),
    ] {
        let text = shown(&npm("test", command, GO_FAIL_LOG), 1);
        assert!(
            text.starts_with(&format!("> demo@1.0.0 test: {expected}\n")),
            "{text}"
        );
    }
}

// --------------------------------------------------------------------------- docker build

#[test]
fn recorded_docker_builds_show_steps_cache_image_and_warnings() {
    for (name, expected) in [
        (
            "docker-ok",
            "docker build: 4 steps, 0 cached\nexporting config sha256:b7774a2be13a\n",
        ),
        (
            "docker-cached",
            "docker build: 4 steps, 3 cached\nexporting config sha256:b7774a2be13a\n",
        ),
        // Two stages run in parallel: their lines mix, and one step is paused and resumed.
        (
            "docker-parallel",
            "docker build: 5 steps, 1 cached\nexporting config sha256:712d34f6456a\n",
        ),
        (
            "docker-syntax",
            "docker build: 2 steps, 1 cached\nexporting config sha256:8da97b4cac49\n",
        ),
        (
            "docker-warnings",
            concat!(
                "docker build: 2 steps, 1 cached\nexporting config sha256:0436d0316bc6\n",
                "4 warnings found (use docker --debug to expand):\n",
                " - ConsistentInstructionCasing: Command 'from' should match the case of the command majority (uppercase) (line 1)\n",
                " - SecretsUsedInArgOrEnv: Do not use ARG or ENV instructions for sensitive data (ENV \"SECRET_TOKEN\") (line 2)\n",
                " - WorkdirRelativePath: Relative workdir \"app\" can have unexpected results if the base image changes (line 3)\n",
                " - JSONArgsRecommended: JSON arguments recommended for CMD to prevent unintended behavior related to OS signals (line 4)\n",
            ),
        ),
    ] {
        summary(&fixture(name), 0, expected);
    }
}

/// `docker-ok` with the export lines of the docker driver (handwritten).
fn docker_driver(export: &str) -> String {
    let log = fixture("docker-ok");
    let at = log.find("#10 exporting to docker image format").unwrap();
    format!("{}{export}", &log[..at])
}

#[test]
fn docker_driver_builds_show_every_tag() {
    let id = "e7961d15afdad4c693b9d4a9099e4ee41be0d950c8acee7790410c221a1fd870";
    summary(
        &docker_driver(&format!(
            "#10 exporting to image\n#10 exporting layers 0.0s done\n#10 writing image sha256:{id} done\n#10 naming to docker.io/library/app:latest done\n#10 naming to docker.io/library/app:1.2 done\n#10 DONE 0.1s\n"
        )),
        0,
        "docker build: 4 steps, 0 cached\nnaming to docker.io/library/app:latest\nnaming to docker.io/library/app:1.2\nwriting image sha256:e7961d15afda\n",
    );
    summary(
        &docker_driver(&format!(
            "#10 exporting to image\n#10 exporting layers done\n#10 exporting manifest sha256:{id} done\n#10 exporting config sha256:{id} done\n#10 exporting attestation manifest sha256:{id} 0.0s done\n#10 exporting manifest list sha256:{id} done\n#10 naming to docker.io/library/app:latest done\n#10 unpacking to docker.io/library/app:latest 0.1s done\n#10 DONE 0.3s\n"
        )),
        0,
        "docker build: 4 steps, 0 cached\nnaming to docker.io/library/app:latest\nexporting manifest list sha256:e7961d15afda\n",
    );
}

#[test]
fn recorded_docker_failures_show_the_whole_step_location_and_error() {
    summary(
        &fixture("docker-run-fail"),
        1,
        concat!(
            "#5 [2/2] RUN echo before && echo \"src/x.c:3: error: bad thing\" && exit 3\n",
            "  before\n  src/x.c:3: error: bad thing\nDockerfile:2\n",
            "ERROR: failed to build: failed to solve: process \"/bin/sh -c echo before && echo \\\"src/x.c:3: error: bad thing\\\" && exit 3\" did not complete successfully: exit code: 3\n",
            "docker build: 1 of 2 steps failed\n",
        ),
    );
    summary(
        &fixture("docker-copy-fail"),
        1,
        concat!(
            "#6 [2/2] COPY missing.txt /x\nDockerfile:2\n",
            "ERROR: failed to build: failed to solve: failed to compute cache key: failed to calculate checksum of ref jzblxrxupd333sx0b0v2tv5ky::y937zr8cadl3xjkyatoydyfap: \"/missing.txt\": not found\n",
            "docker build: 1 of 2 steps failed\n",
        ),
    );
    // Another stage was cancelled, but the one failing command explains it.
    summary(
        &fixture("docker-cancelled"),
        1,
        concat!(
            "#5 [two 2/2] RUN echo \"two starts\"; sleep 1; echo \"FAIL two\"; exit 1\n",
            "  two starts\n  FAIL two\nDockerfile:4\n",
            "ERROR: failed to build: failed to solve: process \"/bin/sh -c echo \\\"two starts\\\"; sleep 1; echo \\\"FAIL two\\\"; exit 1\" did not complete successfully: exit code: 1\n",
            "docker build: 1 of 3 steps failed, 1 cancelled\n",
        ),
    );
}

#[test]
fn a_test_failure_far_above_the_last_lines_is_shown() {
    let log = fixture("docker-test-step");
    let text = shown(&log, 1);
    assert!(
        text.contains("exit 1\n  FAIL test_one: expected 1 got 2\n  ok case_0\n"),
        "{text}"
    );
    // BuildKit's own report starts at case_31; the summary has every line, once.
    for i in 0..40 {
        assert_eq!(text.matches(&format!("  ok case_{i}\n")).count(), 1, "{i}");
    }
    // When they do not all fit, the generic output decides, also with a smaller budget.
    let many: String = (0..400)
        .map(|i| format!("#5 0.110 ok extra_{i}\n"))
        .collect();
    generic(
        &swap(
            &log,
            "#5 0.110 ok case_0\n",
            &format!("{many}#5 0.110 ok case_0\n"),
        ),
        1,
    );
    let text = replay(&log, 1, &["--budget", "1000"]);
    assert!(!text.contains("docker build: "), "{text}");
    assert!(text.contains("FAIL test_one: expected 1 got 2"), "{text}");
    // The JSON form is longer, and its budget is kept as well.
    let text = replay(&log, 1, &["--json"]);
    assert!(text.contains("\"truncatedChars\":0"), "{text}");
}

#[test]
fn docker_step_output_is_masked() {
    let run = fixture("docker-run-fail");
    let text = shown(
        &swap(
            &run,
            "#5 0.123 before\n",
            concat!(
                "#5 0.100 + export AWS_SECRET_ACCESS_KEY=wJalrXUtnFEMIK7MDENG\n",
                "#5 0.100 + curl -H 'Authorization: token ghp_abcdefghijklmnopqrstuvwxyz0123456789' https://api.example.com/x\n",
                "#5 0.100 -----BEGIN RSA PRIVATE KEY-----\n",
                "#5 0.100 MIIEowIBAAKCAQEAsecretsecret\n",
                "#5 0.100 c2VjcmV0c2VjcmV0c2VjcmV0==\n",
                "#5 0.100 -----END RSA PRIVATE KEY-----\n",
                "#5 0.110 invalid token at line 3\n",
                "#5 0.123 before\n",
            ),
        ),
        1,
    );
    assert!(
        text.contains(concat!(
            "  + export AWS_SECRET_ACCESS_KEY=***\n",
            "  + curl -H 'Authorization: ***' https://api.example.com/x\n",
            "  -----BEGIN RSA PRIVATE KEY-----***\n  ***\n  ***\n  ***\n",
            "  invalid token at line 3\n  before\n",
        )),
        "{text}"
    );
    // Other output inside the key block, or no end: nothing can be masked safely.
    for body in ["not a key line: x", "Error"] {
        let block = format!("#5 0.1 -----BEGIN PRIVATE KEY-----\n#5 0.1 {body}\n#5 0.1 -----END PRIVATE KEY-----\n#5 0.123 before\n");
        generic(&swap(&run, "#5 0.123 before\n", &block), 1);
    }
    let open = "#5 0.1 -----BEGIN PRIVATE KEY-----\n#5 0.1 MIIEow\n#5 0.123 before\n";
    generic(&swap(&run, "#5 0.123 before\n", open), 1);
}

#[test]
fn docker_step_output_in_the_last_lines_stays_generic() {
    let id = "e7961d15afdad4c693b9d4a9099e4ee41be0d950c8acee7790410c221a1fd870";
    let export = |names: &str| {
        docker_driver(&format!(
            "#10 exporting to image\n#10 exporting layers done\n#10 writing image sha256:{id} done\n{names}#10 DONE 0.1s\n"
        ))
    };
    let one = "#10 naming to docker.io/library/app:latest done\n";
    let two = format!("{one}#10 naming to docker.io/library/app:1.2 done\n");
    // The eighth line from the end is the step's last output line, then the step's `DONE`.
    for output in ["built", "Segmentation fault", "3 of 40 checks red"] {
        let line = format!("#9 0.149 {output}\n");
        generic(&swap(&export(one), "#9 0.149 built\n", &line), 0);
    }
    assert!(shown(&export(&two), 0).starts_with("docker build: 4 steps, 0 cached\n"));
    // An empty output line hides nothing; a crash further up is picked by its words.
    let empty = swap(&export(one), "#9 0.149 built\n", "#9 0.149\n");
    assert!(shown(&empty, 0).starts_with("docker build: 4 steps"));
    generic(
        &swap(
            &fixture("docker-ok"),
            "#9 0.149 hello p4\n",
            "#9 0.149 Segmentation fault\n",
        ),
        0,
    );
}

#[test]
fn docker_mismatches_and_unclear_failures_stay_generic() {
    for name in [
        "docker-ok",
        "docker-cached",
        "docker-parallel",
        "docker-warnings",
    ] {
        generic(&fixture(name), 1);
    }
    let run = fixture("docker-run-fail");
    let cancelled = fixture("docker-cancelled");
    for log in [&run, &cancelled, &fixture("docker-copy-fail")] {
        generic(log, 0);
    }
    // A cancelled step next to a killed command, or with trouble of its own.
    generic(&cancelled.replace("exit code: 1\n", "exit code: 137\n"), 1);
    generic(&swap(&cancelled, "#6 0.100 one 1", "#6 0.100 FAIL one"), 1);
    // Two failing steps.
    generic(
        &swap(
            &cancelled,
            "#6 CANCELED",
            "#6 ERROR: process \"/bin/sh -c x\" did not complete successfully: exit code: 2",
        ),
        1,
    );
    // A report about another step, other output or another error, or no report at all.
    generic(
        &swap(&run, " > [2/2] RUN echo before", " > [2/2] RUN echo after"),
        1,
    );
    generic(&swap(&run, "\n0.123 before", "\n0.123 something else"), 1);
    generic(
        &swap(&run, "exit code: 3\n------", "exit code: 4\n------"),
        1,
    );
    let report = &run[run.find("------\n").unwrap()..];
    generic(&swap(&run, report, ""), 1);
    generic(&swap(&run, "Dockerfile:2\n", ""), 1);
    // Output that BuildKit itself left out.
    generic(
        &swap(
            &run,
            "#5 0.123 before\n",
            "#5 0.123 before\n#5 0.124 [output clipped, log limit 2MiB reached]\n",
        ),
        1,
    );
}

#[test]
fn step_output_that_may_matter_is_never_dropped() {
    for line in [
        "npm warn deprecated glob@7.2.3: old",
        "src/a.c:3:1: warning: unused variable",
        "1 failed, 40 passed",
        "Skipping tests: no database",
        "error: ignored",
        "Traceback (most recent call last):",
        "✖ 2 problems",
        "upload timed out, continuing",
        "curl: (6) Could not resolve host",
        "process exited with code 3",
        "3 regressions",
        "[output clipped, log limit 2MiB reached]",
    ] {
        let line = format!("#9 0.149 built\n#9 0.150 {line}\n");
        generic(&swap(&fixture("docker-ok"), "#9 0.149 built\n", &line), 0);
    }
    // In a failing build too, for every step but the failing one.
    let log = swap(
        &fixture("docker-test-step"),
        "#5 [2/2]",
        "#9 [other 1/1] RUN make\n#9 0.1 make: warning: clock skew\n#9 DONE 0.2s\n\n#5 [2/2]",
    );
    generic(&log, 1);
}

#[test]
fn other_builders_and_unknown_docker_lines_stay_generic() {
    let ok = fixture("docker-ok");
    let warned = fixture("docker-warnings");
    let start = "#0 building with \"bykit-p4\" instance using docker-container driver\n";
    for log in [
        // Another command before, between, after, or a second build.
        format!("make: warning\n{ok}"),
        format!("{ok}deploy failed\n"),
        format!("{ok}{ok}"),
        swap(&ok, "\n#7 [2/4]", "\nlint: 3 errors\n\n#7 [2/4]"),
        // compose and bake name the steps differently or add their own.
        swap(
            &ok,
            "[internal] load build definition",
            "[web internal] load build definition",
        ),
        swap(
            &ok,
            start,
            &format!("{start}\n#12 [internal] load local bake definitions\n#12 DONE 0.0s\n"),
        ),
        format!("{ok} web  Built\n"),
        // No `#0` line, an unfinished step, an unknown status, step or result.
        swap(&ok, start, ""),
        swap(&ok, "#9 DONE 0.2s\n", ""),
        swap(&ok, "#9 DONE 0.2s\n", "#9 STALLED\n"),
        swap(
            &ok,
            "#6 transferring context: 41B done",
            "#6 retrying after EOF",
        ),
        swap(
            &ok,
            "#10 exporting to docker image format",
            "#10 exporting to client directory",
        ),
        swap(&ok, "#8 DONE 0.0s\n", "#8 DONE 0.0s\n#8 0.1 late output\n"),
        swap(
            &ok,
            "#7 [2/4] WORKDIR /app\n#7 DONE",
            "#7 [2/4] WORKDIR /app\n#8 DONE",
        ),
        swap(&ok, "#8 DONE 0.0s\n", "#8 CANCELED\n"),
        swap(&ok, "#9 0.149 built\n", "#9 0.149 10%\r#9 0.149 built\n"),
        // No image: the result only stays in the build cache.
        format!("WARNING: No output specified with docker-container driver.\n{ok}"),
        ok.lines()
            .filter(|l| !l.contains("exporting config"))
            .map(|l| format!("{l}\n"))
            .collect(),
        // Build checks: a wrong count, a list that ends early, a warning missing from it.
        swap(&warned, "4 warnings found", "5 warnings found"),
        swap(&warned, "4 warnings found", "3 warnings found"),
        swap(&warned, "#1 WARN: Consistent", "#1 WARN: Other"),
    ] {
        generic(&log, 0);
    }
    // The legacy builder.
    generic(
        "Sending build context to Docker daemon  2.048kB\nStep 1/2 : FROM alpine\n ---> 3ea06e4cb95e\nStep 2/2 : RUN echo hi\n ---> Running in 1a2b3c4d5e6f\nhi\nSuccessfully built 0436d0316bc6\nSuccessfully tagged app:latest\n",
        0,
    );
    generic(
        "Step 2/2 : RUN exit 3\n ---> Running in 1a2b3c4d5e6f\nThe command '/bin/sh -c exit 3' returned a non-zero code: 3\n",
        3,
    );
}

#[test]
fn a_build_or_install_inside_a_script_stays_generic() {
    // Only test and lint tools are summarized inside a script.
    generic(&npm("image", "docker build .", &fixture("docker-ok")), 0);
    generic(
        &npm("image", "docker build .", &fixture("docker-run-fail")),
        1,
    );
    generic(&npm("setup", "npm install", NPM_AUDIT), 0);
    generic(&yarn("npm install", &fixture("npm11-install-404"), 1), 1);
}

// -------------------------------------------------------------------- line ends and colour

#[test]
fn crlf_and_colour_do_not_change_the_result() {
    let cases = [
        ("npm11-vitest-fail", 1),
        ("npm11-vitest-pass", 0),
        ("npm11-install", 0),
        ("npm11-install-404", 1),
        ("npm6-tsc-fail", 2),
        ("pnpm12-nested-fail", 1),
        ("yarn1-nested-fail", 1),
        ("docker-parallel", 0),
        ("docker-cancelled", 1),
        ("docker-warnings", 0),
    ];
    for (name, code) in cases {
        let log = fixture(name).replace("\r\n", "\n");
        let expected = shown(&log, code);
        // A short log may print whole, as it is, when that is shorter than its summary. Its
        // escapes and carriage returns count too, so one form may print whole and the other as
        // the summary, which has neither.
        let printed_whole = expected.trim_end() == log.trim_end();
        let same = |input: &str, how: &str| {
            let text = shown(input, code);
            assert!(
                text == expected
                    || text.trim_end() == input.trim_end()
                    || (printed_whole && !text.contains(['\u{1b}', '\r'])),
                "{name} with {how}: {text}"
            );
        };
        let crlf = log.replace('\n', "\r\n");
        same(&crlf, "CRLF");
        let coloured: String = log
            .lines()
            .map(|l| {
                if l.is_empty() {
                    "\n".to_owned()
                } else {
                    format!("\u{1b}[1;32m{l}\u{1b}[0m\n")
                }
            })
            .collect();
        same(&coloured, "colour");
    }
    // Hostile logs stay generic with them too.
    let hidden = format!("{}lint: 3 errors\n", fixture("npm11-vitest-pass"));
    let hidden = hidden.replace('\n', "\r\n");
    assert!(shown(&hidden, 0).contains("lint: 3 errors"));
}

// -------------------------------------------------- lines the generic output would show

#[test]
fn recorded_pytest_runs_keep_their_summary() {
    let error = "ERROR tests/test_fail.py::test_uses - RuntimeError: database is locked\n";
    let bad = "FAILED tests/test_fail.py::test_bad - assert 3 == 4\n";
    let full = "FAILED tests/test_fail.py::test_dict - AssertionError: assert {'a': 1, 'b': [1, 2, 3]} == {'a': 1, 'b': [1, 2, 4]}\n";
    let cut = "FAILED tests/test_fail.py::test_dict - AssertionError: assert {'a': 1, 'b': [...\n";
    for (name, dict, seconds) in [
        ("pytest9-xdist-verbose", full, "1.54"),
        ("pytest9-cov", full, ""),
        // Reasons of several lines, which repeat the failure report.
        ("pytest9-ci", full, ""),
        ("pytest9-no-capture", full, ""),
        ("pytest9-tb-line", cut, ""),
        ("pytest9-quiet-tb-no", cut, ""),
    ] {
        let log = fixture(name);
        let text = shown(&log, 1);
        // Without its `log:` line, the whole short log costs fewer tokens than the summary.
        if name == "pytest9-quiet-tb-no" {
            assert_eq!(text, log, "{name}");
            continue;
        }
        let totals = format!("2 failed, 5 passed, 1 skipped, 1 xfailed, 1 error in {seconds}");
        assert!(
            text.starts_with(&format!("{bad}{dict}{error}{totals}")),
            "{name}: {text}"
        );
        assert_eq!(text.lines().count(), 4, "{name}: {text}");
    }
    // Tests that never ran are not hidden.
    let text = shown(&fixture("pytest9-xdist-exitfirst"), 2);
    let stopped =
        "stopping after 2 failures\nxdist.dsession.Interrupted: stopping after 1 failures\n";
    assert!(
        text.starts_with(&format!(
            "{bad}{error}{stopped}1 failed, 3 passed, 1 error in "
        )),
        "{text}"
    );
    let text = shown(&fixture("pytest9-pass-verbose"), 0);
    assert!(
        text.starts_with("2 passed in ") && text.lines().count() == 1,
        "{text}"
    );
    summary_or_whole(&fixture("pytest9-pass-quiet"), 0, "2 passed in 0.09s\n");
    // The totals count the warning.
    summary(
        &fixture("pytest9-warning"),
        1,
        "FAILED tests/warn_me.py::test_w - assert 1 == 2\n1 failed, 1 warning in 0.31s\n",
    );
    // pytest-cov reports its own failure.
    generic(&fixture("pytest9-cov-fail-under"), 1);
}

#[test]
fn only_pytests_own_warnings_summary_is_left_out() {
    let log = fixture("pytest9-warning").replace("\r\n", "\n");
    let docs = "-- Docs: https://docs.pytest.org/en/stable/how-to/capture-warnings.html\n";
    let from = log
        .find("============================== warnings summary")
        .unwrap();
    let section = &log[from..log.find(docs).unwrap() + docs.len()];
    let short = |log: &str| {
        let text = shown(log, 1);
        assert!(
            text.starts_with("FAILED tests/warn_me.py::test_w"),
            "{text}"
        );
        assert!(text.lines().nth(1).unwrap().contains(" warning"), "{text}");
        assert_eq!(text.lines().count(), 2, "{text}");
    };
    let last = "1 failed, 1 warning in";
    // Other places that pytest names, a message of several lines, and the second section.
    for place in [
        "tests/warn_me.py:7",
        "tests/warn_me.py: 12 warnings",
        "tests/warn_me.py::test_x[a b]\ntests/warn_me.py::test_y",
        "<frozen importlib._bootstrap>:488",
    ] {
        let more = format!("{place}\n  UserWarning: one\n  \n    two\n\n{docs}");
        short(&swap(&log, docs, &more));
    }
    let end = log.rfind("====").unwrap();
    let end = log[..end].rfind('\n').unwrap() + 1;
    let teardown = section.replace(" warnings summary ", " warnings summary (final) ");
    let both = format!("{}{teardown}{}", &log[..end], &log[end..]);
    short(&swap(&both, last, "1 failed, 2 warnings in"));
    // With `-q` there is no header.
    let quiet = &log[log.find("=== FAILURES").unwrap()..];
    let dots = "F                                                                        [100%]\n";
    short(&format!("{dots}{quiet}"));

    for log in [
        // The totals do not count the warning.
        swap(&log, last, "1 failed in"),
        // A hit, also in a place.
        swap(&log, "old api\n", "this fails with an error in 4.0\n"),
        swap(
            &log,
            "tests/warn_me.py::test_w\n  C",
            "tests/error/a.py::test_w\n  C",
        ),
        // Any other line in the section or after it.
        swap(&log, docs, &format!("Segmentation fault\n\n{docs}")),
        swap(
            &log,
            docs,
            &format!("app.py:3: F821 undefined name 'x'\n\n{docs}"),
        ),
        swap(&log, docs, &format!("$ make lint\n\n{docs}")),
        swap(&log, docs, &format!("=== lint ===\n\n{docs}")),
        swap(&log, docs, &format!("{docs}Segmentation fault\n")),
        // No proper end, or not the only section with that title.
        swap(&log, docs, ""),
        swap(&log, &format!("\n{docs}"), docs),
        swap(&log, section, &format!("{section}{section}")),
        // Another program's, before the progress of a `-q` run.
        format!("{section}{dots}{}", &log[from + section.len()..]),
    ] {
        generic(&log, 1);
    }
}

#[test]
fn recorded_cargo_runs_keep_their_summary() {
    let failed = "FAILED tests::bad: assertion `left == right` failed: sum is wrong | left: 3 | right: 4\nFAILED tests::bad_err: Error: \"file is missing\"\ntest result: FAILED. 3 passed; 2 failed; 1 ignored\nerror: test failed, to rerun pass `--lib`\n";
    // Both start with a compiler warning.
    summary(&fixture("cargo199-fail"), 101, failed);
    summary(&fixture("cargo199-quiet-fail"), 101, failed);
    summary(
        &fixture("cargo199-doctest-fail"),
        101,
        "FAILED src\\lib.rs - bad (line 8): assertion `left == right` failed | left: 3 | right: 4\nFAILED src\\lib.rs - bad2 (line 14): error[E0425]: cannot find function `nope` in crate `demo` | --> src\\lib.rs:16:7\ntest result: FAILED. 5 passed; 2 failed; 1 ignored (3 test binaries)\n",
    );
    // Edition 2024 prints the doctest times after the totals.
    summary(
        &fixture("cargo199-pass"),
        0,
        "test result: ok. 3 passed; 0 failed; 0 ignored (2 test binaries)\n",
    );
    // The panic message is outside the test's block, so the summary would lack it.
    generic(&fixture("cargo199-nocapture-fail"), 101);
    // The output of a passing test says `error: connection refused`.
    generic(&fixture("cargo199-show-output-fail"), 101);
}

#[test]
fn other_programs_around_pytest_and_cargo_are_never_hidden() {
    let many: String = (0..12).map(|i| format!("step {i} done\n")).collect();
    let quiet = fixture("pytest9-quiet-tb-no");
    for (log, code) in [
        (PYTEST_LOG.to_owned(), 1),
        (fixture("pytest9-cov"), 1),
        (quiet, 1),
        (CARGO_LOG.to_owned(), 101),
        (fixture("cargo199-fail"), 101),
    ] {
        let plain = shown(&log, code);
        for line in [
            "src/app.py:3: error: Incompatible types in assignment",
            "Found 2 errors.",
            "Traceback (most recent call last):",
            "error[E0308]: mismatched types",
            "make: *** [Makefile:2: test] Error 1",
            "\u{1b}[1;31merror\u{1b}[0m: the linter found a problem",
        ] {
            // Too far from the end for the last lines: only its words show it.
            generic(&format!("{line}\n{many}{log}"), code);
        }
        // The generic output always shows the last lines, whatever they say.
        generic(&format!("{log}Found 2 errors.\n"), code);
        generic(&format!("{log}Segmentation fault\n"), code);
        generic(&format!("{log}F821 undefined name 'confg'\n"), code);
        generic(&format!("{log}{many}"), code);
        // Harmless lines before the run are in neither output, but a command line means that
        // something else ran first.
        if log.lines().count() > 8 {
            assert_eq!(shown(&format!("{many}{log}"), code), plain);
            assert_eq!(shown(&format!("0 errors\n{many}{log}"), code), plain);
        }
        generic(&format!("lint passed\n$ pytest\n{log}"), code);
        generic(&format!("\n$ cargo test\n{log}"), code);
    }
}

#[test]
fn pytest_sections_hide_only_reports_of_failing_tests() {
    let summary_line = "=========================== short test summary info";
    let before = |text: &str| swap(PYTEST_LOG, summary_line, &format!("{text}{summary_line}"));
    // The end of a long list of failures, so the last lines show nothing but failures.
    let failures = |log: &str, n: usize| {
        let rows: String = (0..n)
            .map(|i| format!("FAILED tests/test_b.py::test_{i} - assert 1 == 2\n"))
            .collect();
        let log = swap(
            log,
            "FAILED tests/test_a.py",
            &format!("{rows}FAILED tests/test_a.py"),
        );
        swap(&log, "1 failed, ", &format!("{} failed, ", n + 1))
    };
    let warning = "============================== warnings summary ===============================\ntests/test_a.py::test_alpha\n  tests/test_a.py:1: DeprecationWarning: old api\n\n-- Docs: https://docs.pytest.org/en/stable/how-to/capture-warnings.html\n";
    generic(&before(warning), 1);
    let text = shown(&failures(&before(warning), 8), 1);
    assert!(
        text.starts_with("FAILED tests/test_b.py::test_0 - "),
        "{text}"
    );
    let worse = warning.replace("old api", "this will be an error in 4.0");
    generic(&failures(&before(&worse), 8), 1);
    // Output of a passing test: with `-s`, and with `-rP` in a section of its own.
    let printed = |line: &str| {
        swap(
            PYTEST_LOG,
            "\ntests/test_a.py F.",
            &format!("\n{line}\ntests/test_a.py F."),
        )
    };
    generic(&printed("error: connection refused, using the cache"), 1);
    assert!(shown(&printed("connected to the cache"), 1).starts_with("FAILED tests/test_a.py"));
    let passes = "==================================== PASSES ====================================\n__________________________________ test_beta ___________________________________\n----------------------------- Captured stdout call -----------------------------\nerror: connection refused, using the cache\n";
    generic(&failures(&before(passes), 8), 1);
    let calm = passes.replace("error: connection refused", "connection refused");
    assert!(shown(&failures(&before(&calm), 8), 1).starts_with("FAILED tests/test_b.py"));
    // The same text in a failing test's report belongs to the failure.
    let captured = "----------------------------- Captured stdout call -----------------------------\nerror: connection refused, using the cache\n";
    assert!(shown(&before(captured), 1).starts_with("FAILED tests/test_a.py"));
    // Plugins print after the last report, with or without a title of their own.
    for plugin in [
        "---------- coverage: platform linux, python 3.12.1-final-0 -----------\nName     Stmts   Miss  Cover\n----------------------------\nsrc/error.py   10   5   50%\n----------------------------\nTOTAL   10   5   50%\n",
        "-------------- generated xml file: /work/out.xml --------------\n",
        "============================= slowest 2 durations ==============================\n0.10s call     tests/test_a.py::test_x[error case]\n",
    ] {
        let text = shown(&before(plugin), 1);
        assert!(text.starts_with("FAILED tests/test_a.py"), "{plugin}: {text}");
        generic(&failures(&before(&format!("{plugin}ERROR: Coverage failure: total of 50 is less than fail-under=80\n")), 8), 1);
    }
    generic(&failures(&before("----------------------- snapshot report summary -----------------------\n1 snapshot failed.\n"), 8), 1);
    // Rows hold test and file names; a skip reason can be a failure.
    let rows = "tests/test_a.py::test_x[error case] PASSED                               [ 50%]\n[gw0] [ 50%] FAILED tests/error/test_a.py::test_alpha \n";
    let verbose = swap(
        PYTEST_LOG,
        "tests/test_a.py F.",
        &format!("{rows}tests/test_a.py F."),
    );
    assert!(shown(&verbose, 1).starts_with("FAILED tests/test_a.py"));
    let reasons = |row: &str| {
        swap(
            PYTEST_LOG,
            "FAILED tests/test_a.py",
            &format!("{row}\nFAILED tests/test_a.py"),
        )
    };
    for row in [
        "SKIPPED [1] tests/test_a.py:9: needs network",
        "XFAIL tests/test_a.py::test_y - known failure",
    ] {
        assert!(
            shown(&reasons(row), 1).starts_with("FAILED tests/test_a.py"),
            "{row}"
        );
    }
    generic(
        &reasons("SKIPPED [1] tests/test_a.py:9: error: the database is down"),
        1,
    );
    generic(&reasons("ruff: 3 issues"), 1);
    // Another program's section before a `-q` run, or the same section twice.
    let quiet = &PYTEST_LOG[PYTEST_LOG
        .find("=================================== FAILURES")
        .unwrap()..];
    let quiet = format!(
        "F.                                                                       [100%]\n{quiet}"
    );
    assert!(shown(&quiet, 1).starts_with("FAILED tests/test_a.py"));
    generic(
        &format!("=== ERRORS ===\nerror: no route to host\n{quiet}"),
        1,
    );
    generic(&before("=================================== FAILURES ===================================\nerror: no route to host\n"), 1);
    // Collection errors with a reason only in their section.
    let collected = "==================================== ERRORS ====================================\n________________________ ERROR collecting tests/test_c.py _______________________\nE   ModuleNotFoundError: No module named 'x'\n";
    let log = swap(
        PYTEST_LOG,
        "=================================== FAILURES",
        &format!("{collected}=================================== FAILURES"),
    );
    let log = swap(&log, "1 failed, 1 passed", "1 failed, 1 passed, 1 error");
    generic(
        &swap(&log, "FAILED tests", "ERROR tests/test_c.py\nFAILED tests"),
        1,
    );
}

#[test]
fn cargo_hides_only_output_of_failing_tests() {
    let shows = |log: &str| {
        let text = shown(log, 101);
        assert!(text.starts_with("FAILED halves: halves wrong"), "{text}");
    };
    let warning = |name: &str| {
        format!("warning: unused variable: `{name}`\n --> src/lib.rs:3:9\n\n{CARGO_LOG}")
    };
    shows(&warning("x"));
    generic(&warning("error"), 101);
    // Names of crates, test files and tests mean nothing.
    for (from, to) in [
        ("Compiling demo", "Compiling error-chain"),
        ("Running unittests src/lib.rs", "Running tests/error.rs"),
        (
            "test adds ... ok",
            "test io::error ... ok\ntest slow::error has been running for over 60 seconds",
        ),
        (
            "test adds ... ok",
            "test net ... ignored, needs an error server",
        ),
    ] {
        shows(&swap(CARGO_LOG, from, to));
    }
    let in_block = "panicked at src/lib.rs:12:9:\nhalves wrong\n";
    shows(&swap(
        CARGO_LOG,
        in_block,
        &format!("{in_block}error: connection refused\n"),
    ));
    generic(
        &swap(
            CARGO_LOG,
            "test adds ... ok\n",
            "error: connection refused\ntest adds ... ok\n",
        ),
        101,
    );
    generic(
        &swap(
            CARGO_LOG,
            "test adds ... ok\n",
            "thread 'adds' (3) panicked at src/lib.rs:1:1:\nboom\ntest adds ... ok\n",
        ),
        101,
    );
    generic(
        &swap(
            CARGO_LOG,
            "test adds ... ok\n",
            "other --- FAILED\ntest adds ... ok\n",
        ),
        101,
    );
}

#[test]
fn go_runs_without_tests_stay_generic() {
    generic("testing: warning: no tests to run\nPASS\nok  \texample.com/demo\t0.012s [no tests to run]\n", 0);
    for line in [
        "ok  \texample.com/demo/x\t0.012s [no tests to run]\n",
        "ok  \texample.com/demo/x\t(cached) [no tests to run]\n",
        "ok  \texample.com/demo/x\t0.1s\tcoverage: 0.0% of statements [no tests to run]\n",
        "testing: warning: no tests to run\n",
    ] {
        generic(&format!("{line}{GO_PASS_LOG}"), 0);
        generic(&format!("{line}{GO_FAIL_LOG}"), 1);
    }
    let covered = "ok  \texample.com/demo/x\t0.1s\tcoverage: 80.0% of statements\n?   \texample.com/demo/cmd\t[no test files]\n";
    summary(
        &format!("{covered}{GO_PASS_LOG}"),
        0,
        "go test: ok in 5 packages\n",
    );
}

#[test]
fn go_test_output_is_shown_counted_or_left_to_the_generic_output() {
    let end = "FAIL\nFAIL\texample.com/demo/a\t0.012s\nFAIL\n";
    let others = "ok  \texample.com/demo/b\t0.1s\n".repeat(8);
    let log = |lines: &[&str], after: &str| {
        let lines: String = lines
            .iter()
            .map(|l| format!("    a_test.go:{l}\n"))
            .collect();
        format!(
            "--- FAIL: TestA (0.00s)\n{lines}FAIL\nFAIL\texample.com/demo/a\t0.012s\n{after}FAIL\n"
        )
    };
    let cases = [
        "1: one", "2: two", "3: three", "4: four", "5: five", "6: six", "7: seven",
    ];
    let text = shown(&log(&cases, &others), 1);
    assert!(
        text.starts_with("FAIL example.com/demo/a\n  TestA: a_test.go:1: one | a_test.go:2: two | a_test.go:3: three | a_test.go:4: four | a_test.go:5: five | … 2 more lines in the log\ngo test: 1 failure in "),
        "{text}"
    );
    let text = shown(&log(&cases[..5], ""), 1);
    assert!(text.contains("a_test.go:5: five\ngo test: "), "{text}");
    // Left out, but in the generic output or possibly the reason.
    generic(&log(&cases, ""), 1);
    for line in [
        "99: FATAL database corrupted, aborting",
        "99: error: it broke",
        "99: no such host",
    ] {
        let mut lines = cases.to_vec();
        lines.push(line);
        generic(&log(&lines, &others), 1);
    }
    // Lines too long for one row: only whole ones are shown, the others are counted.
    let long: Vec<String> = (1..4).map(|i| format!("{i}: {}", "x".repeat(70))).collect();
    let long: Vec<&str> = long.iter().map(String::as_str).collect();
    let text = shown(&log(&long, &others), 1);
    assert!(text.contains("x | … 1 more line in the log\n"), "{text}");
    let wide = format!("1: {}", "x".repeat(400));
    generic(&log(&[&wide, "2: two"], &others), 1);
    assert!(shown(&log(&[&wide], &others), 1).contains("x…\ngo test: 1 failure"));
    // A panic is never cut off by the output before it.
    let panic = format!(
        "--- FAIL: TestA (0.00s)\n{}panic: boom\n\ngoroutine 7 [running]:\nexample.com/demo/a.run(...)\n\t/w/a.go:21\nexit status 2\n{end}",
        "    a_test.go:1: working on it, please wait for the result of this step\n".repeat(5),
    );
    let text = shown(
        &swap(
            &panic,
            end,
            &format!("FAIL\texample.com/demo/a\t0.012s\n{others}FAIL\n"),
        ),
        1,
    );
    assert!(
        text.contains("… 3 more lines in the log | panic: boom | a.run at /w/a.go:21\n"),
        "{text}"
    );
    // A parent counts only with output of its own.
    let nested = "--- FAIL: TestT (0.00s)\n    --- FAIL: TestT/a (0.00s)\n        t_test.go:5: bad\n    --- FAIL: TestT/b (0.00s)\n        t_test.go:6: bad\n--- FAIL: TestT2 (0.00s)\n    t_test.go:7: bad\n";
    let text = shown(&format!("{nested}{end}"), 1);
    assert!(
        text.ends_with("  TestT2: t_test.go:7: bad\ngo test: 3 failures in 1 of 1 package\n"),
        "{text}"
    );
}

#[test]
fn output_of_passing_go_tests_is_never_hidden_when_it_reads_like_a_failure() {
    let passing = |line: &str, after: &str| {
        format!("=== RUN   TestA\n    db_test.go:14: {line}\n--- PASS: TestA (0.00s)\nPASS\nok  \texample.com/demo/a\t0.012s\n{after}")
    };
    let others = "ok  \texample.com/demo/b\t0.1s\n".repeat(8);
    for after in ["", &others] {
        for line in [
            "error: connection refused, using stale cache",
            "Error: boom",
            "3 failures ignored",
        ] {
            generic(&passing(line, after), 0);
        }
        for line in ["checking 2*3", "0 errors", "connected"] {
            // A short log may print whole instead, when that is shorter.
            let log = passing(line, after);
            let text = shown(&log, 0);
            assert!(text.starts_with("go test: ok in ") || text == log, "{text}");
        }
    }
    // The last lines of the log show a warning too, further up it is in neither output.
    generic(&passing("WARNING: DATA MAY BE STALE", ""), 0);
    assert!(shown(&passing("WARNING: DATA MAY BE STALE", &others), 0).starts_with("go test: ok"));
    // A file or test name is not a message, and skip reasons are normal.
    let named = passing("checking 2*3", "")
        .replace("db_test.go", "error.go")
        .replace("TestA", "TestA/error");
    summary_or_whole(&named, 0, "go test: ok in 1 package\n");
    summary_or_whole(
        "=== RUN   TestI\n    it_test.go:9: skipping: DATABASE_URL not set\n--- SKIP: TestI (0.00s)\nPASS\nok  \texample.com/demo/a\t0.012s\n",
        0,
        "go test: ok in 1 package\n",
    );
    // In a failing run: a passing subtest, and a passing package.
    let failing = |line: &str| {
        format!("--- FAIL: TestT (0.00s)\n    --- FAIL: TestT/a (0.00s)\n        t_test.go:5: error: bad a\n    --- PASS: TestT/b (0.00s)\n        t_test.go:9: {line}\nFAIL\nFAIL\texample.com/demo/a\t0.012s\n{others}FAIL\n")
    };
    generic(&failing("error: b logged something"), 1);
    assert!(
        shown(&failing("b logged something"), 1).contains("TestT/a: t_test.go:5: error: bad a\n")
    );
    generic(
        &format!("{}{GO_FAIL_LOG}", passing("error: no disk", "")),
        1,
    );
}

const JEST_VERBOSE: &str = "FAIL src/db.test.js\n  db\n    when offline\n      ✓ falls back (3 ms)\n      ✕ retries (2 ms)\n\n  ● db › when offline › retries\n\n    boom\n\n      at Object.<anonymous> (src/db.test.js:2:44)\n\nTest Suites: 1 failed, 1 total\nTests:       1 failed, 1 passed, 2 total\nSnapshots:   0 total\nTime:        0.5 s\nRan all test suites.\n";

#[test]
fn jest_describe_names_that_read_like_failures_need_proof() {
    let pass = |name: &str| {
        format!("PASS src/db.test.js\n  {name}\n    ✓ falls back (3 ms)\n  db\n    ✓ connects (1 ms)\n\nTest Suites: 1 passed, 1 total\nTests:       2 passed, 2 total\nSnapshots:   0 total\nTime:        0.5 s\nRan all test suites.\n")
    };
    let totals = "Test Suites: 1 passed, 1 total\nTests: 2 passed, 2 total\n";
    for name in [
        "Error: connect ECONNREFUSED 127.0.0.1:5432",
        "2 errors",
        "when it has an error",
        "on failure",
    ] {
        generic(&pass(name), 0);
    }
    for name in [
        "cache",
        "error handling",
        "ErrorBoundary",
        "fails fast",
        "warnings",
        "invalid input",
    ] {
        summary(&pass(name), 0, totals);
    }
    // A failing test's title names its groups, at their depth and in their suite.
    let failed = "FAIL src/db.test.js > db › on error › retries (2:44): boom\nTest Suites: 1 failed, 1 total\nTests: 1 failed, 1 passed, 2 total\n";
    let named = JEST_VERBOSE.replace("when offline", "on error");
    summary(&named, 1, failed);
    for (from, to) in [
        ("    on error\n", "    an error\n"),
        ("  db\n", "  on error\n    ✓ works\n  db\n"),
        (
            "  db\n",
            "  Error: global setup could not reach redis\n    ✓ works\n  db\n",
        ),
        (
            "FAIL src/db",
            "PASS src/a.test.js\n  db\n    on error\n      ✓ works\nFAIL src/db",
        ),
    ] {
        generic(&swap(&named, from, to), 1);
    }
    // More failed rows than failed tests.
    generic(&swap(JEST_VERBOSE, "✓ falls back", "✕ falls back"), 1);
    generic(&swap(&pass("cache"), "✓ connects", "✕ connects"), 0);
}

#[test]
fn jest_snapshots_are_kept_unless_nothing_happened() {
    let with = |log: &str, value: &str| swap(log, "0 total", value);
    for value in ["0 total", "5 passed, 5 total"] {
        let text = shown(&with(JEST_VERBOSE, value), 1);
        assert!(!text.contains("Snapshots"), "{text}");
        assert!(!shown(&with(JEST_PASS_LOG, value), 0).contains("Snapshots"));
    }
    for value in [
        "1 obsolete, 5 passed, 5 total",
        "2 failed, 3 files obsolete, 5 total",
        "1 written, 1 total",
        "1 file removed, 0 total",
    ] {
        let line = format!("\nSnapshots: {value}\n");
        assert!(
            shown(&with(JEST_VERBOSE, value), 1).ends_with(&line),
            "{value}"
        );
        assert!(
            shown(&with(JEST_PASS_LOG, value), 0).ends_with(&line),
            "{value}"
        );
    }
    // The snapshot summary may only repeat what the totals say.
    let section = "Snapshot Summary\n › 2 snapshots failed from 1 test suite. Inspect your code changes.\n\nTest Suites:";
    let log = swap(JEST_VERBOSE, "Test Suites:", section);
    generic(&log, 1);
    let log = with(&log, "2 failed, 2 total");
    assert!(shown(&log, 1).ends_with("\nSnapshots: 2 failed, 2 total\n"));
    generic(
        &swap(
            &log,
            " › 2 snapshots failed from",
            " › Error: snapshots lost in",
        ),
        1,
    );
    generic(&swap(&log, "Time: ", "Snapshots:   0 total\nTime: "), 1);
}
