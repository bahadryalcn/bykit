use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::{json, Value};
use std::{fs, path::Path};
use tempfile::{tempdir, TempDir};

struct Sandbox {
    root: TempDir,
    home: TempDir,
}

#[test]
#[cfg(unix)]
fn init_skill_rejects_a_link_outside_the_repository() {
    let s = Sandbox::new();
    let outside = tempdir().unwrap();
    fs::create_dir(s.path().join(".git")).unwrap();
    std::os::unix::fs::symlink(outside.path(), s.path().join(".agents")).unwrap();
    let result = s.cmd().args(["init", "--skill"]).output().unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result.stderr).contains("skill path must stay inside"));
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    assert!(!s.path().join("bykit.json").exists());
}

#[test]
fn claude_hook_install_and_uninstall_preserve_other_settings() {
    let s = Sandbox::new();
    fs::create_dir(s.path().join(".git")).unwrap();
    fs::create_dir(s.path().join(".claude")).unwrap();
    let path = ".claude/settings.local.json";
    let settings = json!({
        "permissions": {"deny": ["Bash(example)"]},
        "hooks": {"PreToolUse":[{"matcher":"Read","hooks":[{"type":"command","command":"original"}]}]}
    });
    s.write(path, settings.to_string());
    s.cmd().args(["hook", "install"]).assert().success();
    let installed = fs::read_to_string(s.path().join(path)).unwrap();
    let parsed: Value = serde_json::from_str(&installed).unwrap();
    assert_eq!(parsed["permissions"], settings["permissions"]);
    assert_eq!(
        parsed["hooks"]["PreToolUse"][0],
        settings["hooks"]["PreToolUse"][0]
    );
    assert_eq!(
        parsed["hooks"]["PreToolUse"][1]["hooks"][0]["command"],
        "bykit hook claude"
    );
    s.cmd().args(["hook", "install"]).assert().success();
    assert_eq!(fs::read_to_string(s.path().join(path)).unwrap(), installed);
    s.cmd().args(["hook", "uninstall"]).assert().success();
    let restored: Value =
        serde_json::from_str(&fs::read_to_string(s.path().join(path)).unwrap()).unwrap();
    assert_eq!(restored, settings);
}

#[test]
fn claude_hook_rewrites_only_literal_supported_bash_commands() {
    let s = Sandbox::new();
    s.write("sample.txt", "hello\n");
    let invoke = |tool: &str, command: &str| {
        s.cmd()
            .args(["hook", "claude"])
            .write_stdin(
                json!({
                    "hook_event_name":"PreToolUse", "cwd":s.path(),
                    "tool_name":tool, "tool_input":{"command":command,"timeout":1234}
                })
                .to_string(),
            )
            .assert()
            .success()
            .get_output()
            .stdout
            .clone()
    };
    for (command, expected) in [
        ("cat sample.txt", "bykit read -- sample.txt"),
        (
            "grep hello sample.txt",
            "bykit find -F -e hello -- sample.txt",
        ),
        (
            "grep -F a.b sample.txt",
            "bykit find -F -e a.b -- sample.txt",
        ),
        ("npm test", "bykit run -- npm test"),
    ] {
        let output: Value = serde_json::from_slice(&invoke("Bash", command)).unwrap();
        let hook = &output["hookSpecificOutput"];
        assert_eq!(
            hook["updatedInput"],
            json!({"command":expected,"timeout":1234})
        );
        assert!(hook.get("permissionDecision").is_none());
    }
    for command in [
        "cat missing.txt",
        "cat ../sample.txt",
        "cat //server/share/file",
        "cat sample.txt | sort",
        "cat sample.txt > out",
        "grep a.b sample.txt",
        "cat $FILE",
        "npm test\nnpm run lint",
        "npm test -- --watch",
        "bykit run -- npm test",
    ] {
        assert!(invoke("Bash", command).is_empty(), "{command}");
    }
    assert!(invoke("Read", "cat sample.txt").is_empty());
    for (mode, unsandboxed) in [("plan", false), ("default", true)] {
        s.cmd()
            .args(["hook", "claude"])
            .write_stdin(
                json!({
                    "hook_event_name":"PreToolUse", "cwd":s.path(), "tool_name":"Bash",
                    "permission_mode":mode,
                    "tool_input":{"command":"npm test","dangerouslyDisableSandbox":unsandboxed}
                })
                .to_string(),
            )
            .assert()
            .success()
            .stdout("");
    }
}

#[test]
fn empty_results_are_explicit() {
    let s = Sandbox::new();
    s.write("a.json", "{}");
    s.write("empty.txt", "");
    for flags in [vec![], vec!["--files"], vec!["--count"]] {
        s.cmd()
            .args(["find", "absent", "empty.txt"])
            .args(flags)
            .assert()
            .code(1)
            .stderr("no matches\n");
    }
    for (args, expected) in [
        (
            vec!["json", "a.json", "--missing-in", "a.json"],
            "0 missing\n",
        ),
        (vec!["json", "a.json", "--keys"], "0 keys\n"),
        (vec!["replace", "absent", "new", "empty.txt"], "0 matches\n"),
        (vec!["read", "empty.txt"], "0 lines\n"),
        (vec!["read", "empty.txt", "--outline"], "0 declarations\n"),
    ] {
        s.cmd().args(args).assert().success().stdout(expected);
    }
    s.edit(json!({"edits":[]}))
        .assert()
        .success()
        .stdout("0 files\n");
}

#[test]
fn displayed_search_paths_use_slashes() {
    let s = Sandbox::new();
    fs::create_dir_all(s.path().join("src/app")).unwrap();
    s.write("src/app/a.txt", "needle\n");
    for flag in ["--files", "--count"] {
        let output = s
            .cmd()
            .args(["find", "needle", "src", flag])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let text = String::from_utf8(output).unwrap();
        assert!(text.contains("src/app/a.txt"));
        assert!(!text.contains('\\'));
    }
}
impl Sandbox {
    fn new() -> Self {
        Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
        }
    }
    fn path(&self) -> &Path {
        self.root.path()
    }
    fn write(&self, path: &str, value: impl AsRef<[u8]>) {
        fs::write(self.path().join(path), value).unwrap();
    }
    fn cmd(&self) -> Command {
        let mut cmd = cargo_bin_cmd!("bykit");
        cmd.current_dir(self.path())
            .env_remove("BYKIT_STATS")
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path());
        cmd
    }
    fn edit(&self, plan: Value) -> Command {
        let mut cmd = self.cmd();
        cmd.arg("edit").write_stdin(plan.to_string());
        cmd
    }
}

#[test]
fn edit_many_sequential_create_and_line_summary() {
    let s = Sandbox::new();
    s.write("a.txt", "one\ntwo\n");
    let output = s.edit(json!({"edits":[{"path":"a.txt","old":"one","new":"new"},{"path":"a.txt","old":"new","new":"done"},{"path":"b.txt","create":"created\n"}]})).assert().success().get_output().stdout.clone();
    assert!(String::from_utf8(output)
        .unwrap()
        .contains("a.txt:1  +1 -1 lines\nb.txt:1  +1 -0 lines"));
    assert_eq!(
        fs::read_to_string(s.path().join("a.txt")).unwrap(),
        "done\ntwo\n"
    );
    assert_eq!(
        fs::read_to_string(s.path().join("b.txt")).unwrap(),
        "created\n"
    );
}

#[test]
fn edit_preserves_crlf_and_bom_but_compares_lf() {
    let s = Sandbox::new();
    s.write("a.txt", b"\xef\xbb\xbfalpha\r\nbeta\r\n");
    s.edit(json!({"edits":[{"path":"a.txt","old":"alpha\nbeta","new":"gamma\ndelta"}]}))
        .assert()
        .success();
    assert_eq!(
        fs::read(s.path().join("a.txt")).unwrap(),
        b"\xef\xbb\xbfgamma\r\ndelta\r\n"
    );
    s.edit(json!({"edits":[{"path":"a.txt","create":"over\nwrite\n","overwrite":true}]}))
        .assert()
        .success();
    assert_eq!(
        fs::read(s.path().join("a.txt")).unwrap(),
        b"\xef\xbb\xbfover\r\nwrite\r\n"
    );
}

#[test]
fn edit_grouped_changes_per_path_are_all_or_nothing() {
    let s = Sandbox::new();
    s.write("a.txt", "one\ntwo\nthree\n");
    s.edit(json!({"edits":[{"path":"a.txt","changes":[
        {"old":"one","new":"1"},{"old":"three","new":"3"}]}]}))
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(s.path().join("a.txt")).unwrap(),
        "1\ntwo\n3\n"
    );
    s.edit(json!({"edits":[{"path":"a.txt","changes":[
        {"old":"two","new":"2"},{"old":"absent","new":"x"}]}]}))
        .assert()
        .code(2);
    assert_eq!(
        fs::read_to_string(s.path().join("a.txt")).unwrap(),
        "1\ntwo\n3\n"
    );
    s.edit(json!({"edits":[{"path":"a.txt","old":"1","new":"x","changes":[]}]}))
        .assert()
        .code(2);
}

#[test]
fn edit_block_between_anchors_and_append_keep_crlf() {
    let s = Sandbox::new();
    s.write(
        "a.ts",
        "head\r\nfunction f() {\r\n  old();\r\n}\r\ntail\r\n",
    );
    s.edit(json!({"edits":[
        {"path":"a.ts","from":"function f() {","to":"\n}\n","new":"function f() {\n  fresh();\n}\n"},
        {"path":"a.ts","append":"added\n"}]}))
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(s.path().join("a.ts")).unwrap(),
        "head\r\nfunction f() {\r\n  fresh();\r\n}\r\ntail\r\nadded\r\n"
    );
    s.write("b.txt", "x");
    s.edit(json!({"edits":[{"path":"b.txt","append":"y"}]}))
        .assert()
        .success();
    assert_eq!(fs::read_to_string(s.path().join("b.txt")).unwrap(), "x\ny");
    for (plan, message) in [
        (
            json!({"path":"a.ts","from":"absent","to":"}","new":""}),
            "from matched 0 times",
        ),
        (
            json!({"path":"a.ts","from":"tail","to":"head","new":""}),
            "to not found after from",
        ),
        (
            json!({"path":"a.ts","from":"tail","new":""}),
            "needs from, to and new",
        ),
        (
            json!({"path":"a.ts","append":"z","old":"tail"}),
            "append cannot include",
        ),
    ] {
        let output = s.edit(json!({"edits":[plan]})).output().unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(message)
                || String::from_utf8_lossy(&output.stdout).contains(message),
            "{message}: {output:?}"
        );
    }
}

#[test]
fn edit_lines_replaces_an_inclusive_range_and_keeps_crlf() {
    let s = Sandbox::new();
    s.write("a.ts", "one\r\ntwo\r\nthree\r\nfour\r\n");
    s.edit(json!({"edits":[{"path":"a.ts","lines":"2:3","new":"TWO-THREE"}]}))
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(s.path().join("a.ts")).unwrap(),
        "one\r\nTWO-THREE\r\nfour\r\n"
    );
    s.edit(json!({"edits":[{"path":"a.ts","lines":"3-3","new":""}]}))
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(s.path().join("a.ts")).unwrap(),
        "one\r\nTWO-THREE\r\n"
    );
    for (range, message) in [
        ("2:9", "outside the file's 2 lines"),
        ("x", "lines expects"),
    ] {
        let output = s
            .edit(json!({"edits":[{"path":"a.ts","lines":range,"new":"z"}]}))
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&output.stderr).contains(message));
    }
}

#[test]
fn edit_misses_explain_escaping_and_where_the_anchor_diverges() {
    let s = Sandbox::new();
    s.write(
        "a.ts",
        "function f() {\n  return parts.join(\"\\n\");\n}\nconst x = 1;\n",
    );
    let stderr = |plan: serde_json::Value| {
        let output = s.edit(plan).output().unwrap();
        assert_eq!(output.status.code(), Some(2));
        String::from_utf8_lossy(&output.stderr).into_owned()
    };
    // A real line break where the file holds the two characters backslash and n.
    let text = stderr(json!({"edits":[{"path":"a.ts","old":"join(\"\n\")","new":"x"}]}));
    assert!(text.contains("literal \\n"), "{text}");
    let text = stderr(
        json!({"edits":[{"path":"a.ts","from":"function f() {","to":"join(\"\n\");","new":""}]}),
    );
    assert!(
        text.contains("from is at line 1") && text.contains("literal \\n"),
        "{text}"
    );
    let text =
        stderr(json!({"edits":[{"path":"a.ts","old":"function f() {\n  return other;","new":""}]}));
    assert!(
        text.contains("first line found at line 1, but anchor line 2 differs"),
        "{text}"
    );
    let text = stderr(json!({"edits":[{"path":"a.ts","old":"    const x = 1;","new":""}]}));
    assert!(text.contains("differs only in indentation"), "{text}");
}

#[test]
fn find_shows_the_match_inside_a_long_line() {
    let s = Sandbox::new();
    s.write(
        "min.js",
        format!("{}target(){}\n", "a".repeat(500), "b".repeat(500)),
    );
    let output = s.cmd().args(["find", "target", "min.js"]).output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let line = text.lines().nth(1).unwrap();
    // A third of the 200-char window comes before the match.
    assert!(line.starts_with("1: (col 435) …"), "{line}");
    assert!(line.contains("target()"), "{line}");
    assert!(text.contains("--chars N widens it"), "{text}");
    let output = s
        .cmd()
        .args(["find", "target", "min.js", "--chars", "900"])
        .output()
        .unwrap();
    let line = String::from_utf8(output.stdout).unwrap();
    // The match now fits in the wider window, so the line shows from its start.
    assert!(
        line.contains(&format!("{}target(){}…", "a".repeat(500), "b".repeat(392))),
        "{line}"
    );
}

#[test]
fn edit_missing_ambiguous_and_all() {
    let s = Sandbox::new();
    s.write("a", "x x");
    for (old, count) in [("x", 2), ("absent", 0)] {
        let output = s
            .edit(json!({"edits":[{"path":"a","old":old,"new":"z"}]}))
            .assert()
            .code(2)
            .get_output()
            .stderr
            .clone();
        assert!(String::from_utf8(output)
            .unwrap()
            .contains(&format!("anchor matched {count} times")));
        assert_eq!(fs::read_to_string(s.path().join("a")).unwrap(), "x x");
    }
    s.edit(json!({"edits":[{"path":"a","old":"x","new":"y","all":true}]}))
        .assert()
        .success();
    assert_eq!(fs::read_to_string(s.path().join("a")).unwrap(), "y y");
}

#[test]
fn edit_all_or_nothing_including_creation() {
    let s = Sandbox::new();
    s.write("a", "original");
    s.edit(json!({"edits":[{"path":"a","old":"original","new":"changed"},{"path":"b","create":"new"},{"path":"a","old":"missing","new":"oops"}]})).assert().code(2);
    assert_eq!(fs::read_to_string(s.path().join("a")).unwrap(), "original");
    assert!(!s.path().join("b").exists());
    s.edit(json!({"edits":[{"path":"a","create":"overwrite"}]}))
        .assert()
        .code(2);
    s.edit(json!({"edits":[{"path":"a","old":"","new":"oops"}]}))
        .assert()
        .code(2);
}

#[test]
fn edit_plan_file_and_invalid_shapes() {
    let s = Sandbox::new();
    s.write(
        "plan.json",
        json!({"edits":[{"path":"made","create":"hello"}]}).to_string(),
    );
    s.cmd()
        .args(["edit", "--file", "plan.json"])
        .assert()
        .success();
    s.edit(json!({"edits":[{"path":"made","old":"hello","new":"x","create":"bad"}]}))
        .assert()
        .code(2);
    s.cmd().arg("edit").write_stdin("{bad").assert().code(2);
}

#[test]
fn replace_preview_apply_max_and_literal_dollars() {
    let s = Sandbox::new();
    s.write("a", b"\xef\xbb\xbfx\r\nx\r\n");
    let original = fs::read(s.path().join("a")).unwrap();
    let output = s
        .cmd()
        .args(["replace", "x", "$1", "a"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(String::from_utf8(output)
        .unwrap()
        .contains("2 matches in 1 file (dry run)"));
    assert_eq!(fs::read(s.path().join("a")).unwrap(), original);
    s.cmd()
        .args(["replace", "x", "z", "a", "--apply", "--max", "1"])
        .assert()
        .code(2);
    assert_eq!(fs::read(s.path().join("a")).unwrap(), original);
    s.cmd()
        .args(["replace", "x", "$1", "a", "--apply", "--max", "2"])
        .assert()
        .success();
    assert_eq!(
        fs::read(s.path().join("a")).unwrap(),
        b"\xef\xbb\xbf$1\r\n$1\r\n"
    );
}

#[test]
fn replace_regex_captures_and_glob_paths() {
    let s = Sandbox::new();
    s.write("a.txt", "foo12 foo34\n");
    s.write("b.rs", "foo56");
    s.cmd()
        .args([
            "replace",
            r"foo(\d+)",
            "bar${1}",
            "*.txt",
            "--regex",
            "--apply",
        ])
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(s.path().join("a.txt")).unwrap(),
        "bar12 bar34\n"
    );
    assert_eq!(fs::read_to_string(s.path().join("b.rs")).unwrap(), "foo56");
}

#[test]
fn find_ignore_glob_type_case_files_count_and_literal() {
    let s = Sandbox::new();
    fs::create_dir(s.path().join(".git")).unwrap();
    s.write(".gitignore", "ignored.txt\n");
    s.write("ignored.txt", "needle");
    s.write("a.rs", "Needle\nneedle\n");
    s.write("b.txt", "needle");
    let output = s
        .cmd()
        .args(["find", "needle", "-i", "--glob", "*.rs"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).unwrap();
    assert!(text.contains("a.rs\n1: Needle\n2: needle"));
    assert!(!text.contains("ignored.txt"));
    assert!(!text.contains("b.txt"));
    let output = s
        .cmd()
        .args(["find", "needle", "-i", "--type", "rust", "--count"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(String::from_utf8(output).unwrap().trim(), "a.rs: 2");
    let output = s
        .cmd()
        .args(["find", "needle", "--files"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(String::from_utf8(output).unwrap().trim(), "a.rs\nb.txt");
    s.cmd().args(["find", "[", "-F"]).assert().code(1);
    s.cmd().args(["find", "["]).assert().code(1);
    s.cmd().args(["find", "x", "missing"]).assert().code(2);
    s.cmd()
        .args(["replace", "needle", "changed", "--apply"])
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(s.path().join("ignored.txt")).unwrap(),
        "needle"
    );
}

#[test]
fn read_at_selects_the_narrowest_enclosing_declaration() {
    let s = Sandbox::new();
    s.write(
        "engine.ts",
        concat!(
            "import { x } from './x';\n",   // 1
            "\n",                           // 2
            "export class Engine {\n",      // 3
            "  /** Start the engine. */\n", // 4
            "  start(): number {\n",        // 5
            "    return x + 1;\n",          // 6
            "  }\n",                        // 7
            "}\n",                          // 8
        ),
    );
    // Inside a method: returns only the method (including its doc comment), not the whole class.
    let out = s
        .cmd()
        .args(["read", "engine.ts", "--at", "6"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(
        text.starts_with("4:7\n  /** Start the engine. */"),
        "{text}"
    );
    assert!(text.contains("\n    return x + 1;"), "{text}");
    assert!(!text.contains("export class Engine"), "{text}");
    // On the class header itself: returns the whole class.
    let out = s
        .cmd()
        .args(["read", "engine.ts", "--at", "3"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(text.starts_with("3:8\nexport class Engine {"), "{text}");
    assert!(text.trim_end().ends_with("\n}"), "{text}");
    // Outside any declaration: exit 2 with a hint.
    s.cmd()
        .args(["read", "engine.ts", "--at", "1"])
        .assert()
        .code(2)
        .stderr("error: engine.ts: line 1 is not inside a declaration; use --lines A:B\n");
    // Out of bounds: exit 2.
    s.cmd()
        .args(["read", "engine.ts", "--at", "0"])
        .assert()
        .code(2)
        .stderr("error: engine.ts: line 0 falls outside 1..=8\n");
    s.cmd()
        .args(["read", "engine.ts", "--at", "9"])
        .assert()
        .code(2)
        .stderr("error: engine.ts: line 9 falls outside 1..=8\n");
}

#[test]
fn interactive_page_flags_reject_incompatible_calls_before_launch() {
    let s = Sandbox::new();
    for invalid in [
        vec!["http://localhost", "--interactive"],
        vec!["http://localhost", "--changes"],
        vec!["--session", "s", "--interactive", "--a11y"],
        vec!["--session", "s", "--changes", "--tabs"],
        vec!["--session", "s", "--interactive", "--evidence", "x.png"],
        vec!["--session", "s", "--fill-ref", "@2"],
        vec!["--session", "s", "--select-ref", "@0=x"],
        vec!["--session", "s", "--hover-ref", "@e-1"],
        vec!["--session", "s", "http://localhost", "--fill-ref", "@1=abc"],
    ] {
        s.cmd().arg("page").args(invalid).assert().code(2);
    }
}

#[test]
fn page_a11y_changes_requires_an_action() {
    let s = Sandbox::new();
    s.cmd()
        .args(["page", "http://127.0.0.1:1", "--a11y-changes"])
        .assert()
        .code(2)
        .stderr("error: --a11y-changes requires at least one action such as --click or --fill\n");
    s.cmd()
        .args(["page", "http://127.0.0.1:1", "--axe", "missing-axe.js"])
        .assert()
        .code(2)
        .stderr("error: --axe missing-axe.js: file not found\n");
}

#[test]
fn read_dir_outline_and_match_filters_declarations() {
    let s = Sandbox::new();
    fs::create_dir(s.path().join("pkg")).unwrap();
    s.write(
        "pkg/a.ts",
        "export function alphaOne() {}\nexport function betaTwo() {}\n",
    );
    s.write(
        "pkg/b.rs",
        "pub fn alpha_rust() {}\npub fn gamma_rust() {}\n",
    );
    let out = s
        .cmd()
        .args(["read", "pkg", "--outline", "--match", "alpha"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("pkg/a.ts"), "{text}");
    assert!(text.contains("alphaOne"), "{text}");
    assert!(text.contains("pkg/b.rs"), "{text}");
    assert!(text.contains("alpha_rust"), "{text}");
    assert!(!text.contains("betaTwo"), "{text}");
    assert!(!text.contains("gamma_rust"), "{text}");
}

#[test]
fn wait_log_contains_matches_or_times_out() {
    let s = Sandbox::new();
    s.write("app.log", "booting...\nserver ready on 5173\n");
    let out = s
        .cmd()
        .args([
            "wait",
            "--log",
            "app.log",
            "--contains",
            "server ready",
            "--timeout",
            "2",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("ready: app.log (matched)"), "{text}");
    s.cmd()
        .args([
            "wait",
            "--log",
            "app.log",
            "--contains",
            "never appears",
            "--timeout",
            "0.2",
        ])
        .assert()
        .code(1);
}

#[test]
fn sql_queries_csv_and_jsonl_in_memory_read_only() {
    let s = Sandbox::new();
    s.write(
        "items.csv",
        "id,name,price\n1,\"Alpha, Inc\",10\n2,Beta,25\n",
    );
    s.write(
        "events.jsonl",
        "{\"id\":1,\"kind\":\"ok\",\"ms\":12}\n{\"id\":2,\"kind\":\"err\",\"ms\":45}\n",
    );
    let out = s
        .cmd()
        .args([
            "sql",
            "items.csv",
            "select name, price from data where id = '1'",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("name\tprice"), "{text}");
    assert!(text.contains("Alpha, Inc\t10"), "{text}");

    let out = s
        .cmd()
        .args([
            "sql",
            "events.jsonl",
            "select kind, ms from data order by ms desc limit 1",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("err\t45"), "{text}");

    // Read-only enforcement still applies to in-memory tabular files.
    s.cmd()
        .args(["sql", "events.jsonl", "delete from data"])
        .assert()
        .code(2);
}

#[test]
fn init_skill_installs_and_updates_bundled_skill_idempotently() {
    let s = Sandbox::new();
    fs::create_dir(s.path().join(".git")).unwrap();
    s.write("CLAUDE.md", "# Project\n");
    let out = s
        .cmd()
        .args(["init", "--skill"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains(".agents/skills/bykit/SKILL.md"), "{text}");
    assert!(text.contains(".claude/skills/bykit/SKILL.md"), "{text}");
    let installed = fs::read_to_string(s.path().join(".agents/skills/bykit/SKILL.md")).unwrap();
    assert!(installed.contains("name: bykit"), "{installed}");
    assert_eq!(
        installed,
        fs::read_to_string(s.path().join(".claude/skills/bykit/SKILL.md")).unwrap()
    );
    // Second run is a clean no-op.
    s.cmd()
        .args(["init", "--skill"])
        .assert()
        .success()
        .stdout("Already initialized; no changes\n");
}

#[test]
fn init_says_created_for_new_files_and_updated_for_existing_ones() {
    let init = |s: &Sandbox| {
        let out = s.cmd().args(["init", "--skill"]).assert().success();
        String::from_utf8(out.get_output().stdout.clone()).unwrap()
    };
    // The verb of the line for `path`; a path can be printed in a longer form.
    let verb = |text: &str, path: &str| {
        let line = text
            .lines()
            .find(|line| line.ends_with(path))
            .unwrap_or_else(|| panic!("no line for {path}: {text}"));
        line.split(' ').next().unwrap().to_owned()
    };
    let agents = ".agents/skills/bykit/SKILL.md";
    let claude = ".claude/skills/bykit/SKILL.md";

    // An empty repository: every file is new.
    let s = Sandbox::new();
    fs::create_dir(s.path().join(".git")).unwrap();
    let text = init(&s);
    assert_eq!(text.lines().count(), 2, "{text}");
    assert_eq!(verb(&text, "bykit.json"), "created", "{text}");
    assert_eq!(verb(&text, agents), "created", "{text}");

    // Files that exist are updated, the others next to them are created.
    let s = Sandbox::new();
    fs::create_dir(s.path().join(".git")).unwrap();
    s.write("CLAUDE.md", "# Project\n");
    fs::create_dir_all(s.path().join(agents).parent().unwrap()).unwrap();
    s.write(agents, "an older skill\n");
    let text = init(&s);
    assert_eq!(text.lines().count(), 4, "{text}");
    assert_eq!(verb(&text, "bykit.json"), "created", "{text}");
    assert_eq!(verb(&text, "CLAUDE.md"), "updated", "{text}");
    assert_eq!(verb(&text, agents), "updated", "{text}");
    assert_eq!(verb(&text, claude), "created", "{text}");
    assert_eq!(init(&s), "Already initialized; no changes\n");

    // Only the changed file is named.
    s.write(claude, "an older skill\n");
    let text = init(&s);
    assert_eq!(text.lines().count(), 1, "{text}");
    assert_eq!(verb(&text, claude), "updated", "{text}");
}

#[test]
fn read_whole_range_outline_and_symbol_languages() {
    let s = Sandbox::new();
    for (file, source, symbol) in [
        (
            "a.ts",
            "export function first() {\n  return 1;\n}\n\nconst next = 2;\n",
            "first",
        ),
        (
            "a.js",
            "class First {\n  method() {}\n}\nconst next = 2;\n",
            "First",
        ),
        (
            "a.rs",
            "pub fn first() {\n  println!(\"hi\");\n}\nfn next() {}\n",
            "first",
        ),
        (
            "a.py",
            "def first():\n    return 1\n\ndef next():\n    pass\n",
            "first",
        ),
        ("a.md", "# First\nbody\n## Nested\nmore\n# Next\n", "First"),
    ] {
        s.write(file, source);
        let out = s
            .cmd()
            .args(["read", file])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        assert_eq!(
            String::from_utf8(out).unwrap().trim_end(),
            source.trim_end()
        );
        let out = s
            .cmd()
            .args(["read", file, "--outline"])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        assert!(String::from_utf8(out).unwrap().contains("1: "));
        let out = s
            .cmd()
            .args(["read", file, "--symbol", symbol])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let text = String::from_utf8(out).unwrap();
        assert!(text.starts_with("1:"), "{text}");
        assert!(!text.contains("next"));
        assert!(!text.contains("# Next"));
    }
    let out = s
        .cmd()
        .args(["read", "a.ts", "--lines", "2:3"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(String::from_utf8(out).unwrap(), "2:   return 1;\n3: }\n");
    s.cmd()
        .args(["read", "a.ts", "--lines", "0:2"])
        .assert()
        .code(2);
    s.cmd()
        .args(["read", "a.ts", "--symbol", "absent"])
        .assert()
        .code(2);
}

#[test]
fn read_outline_and_symbol_cover_members() {
    let s = Sandbox::new();
    s.write(
        "engine.ts",
        "export class HostEngine {
  private closePromise?: Promise<void>;
  static readonly limit = 3;
  #secret = 1;

  constructor(private readonly a: string) {
    this.a = a;
  }

  get size(): number {
    return 1;
  }

  private async turnHint(session: Session): Promise<string> {
    if (session) {
      return \"x\";
    }
    return \"y\";
  }

  static create(): HostEngine {
    return new HostEngine(\"a\");
  }
}

export interface Other {
  turnHint(x: number): void;
  name?: string;
}

export function standalone() {}
",
    );
    let out = s
        .cmd()
        .args(["read", "engine.ts", "--outline"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(
        text.starts_with(
            "1: export class HostEngine
 2: private closePromise?: Promise<void>
"
        ),
        "{text}"
    );
    for expected in [
        " 3: static readonly limit = 3",
        " 4: #secret = 1",
        " 6: constructor(private readonly a: string)",
        " 10: get size(): number",
        " 14: private async turnHint(session: Session): Promise<string>",
        " 21: static create(): HostEngine",
        "26: export interface Other",
        " 27: turnHint(x: number): void",
        " 28: name?: string",
        "31: export function standalone() {}",
    ] {
        assert!(
            text.lines().any(|l| l == expected),
            "{expected}
{text}"
        );
    }
    assert!(!text.contains("if (session)"), "{text}");
    let out = s
        .cmd()
        .args(["read", "engine.ts", "--symbol", "HostEngine.turnHint"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(
        text.starts_with("14:19\n  private async turnHint"),
        "{text}"
    );
    assert!(text.trim_end().ends_with("\n  }"), "{text}");
    s.cmd()
        .args(["read", "engine.ts", "--symbol", "closePromise"])
        .assert()
        .success()
        .stdout(
            "2:2
  private closePromise?: Promise<void>;
",
        );
    // an unqualified name shared by two classes is ambiguous and lists the owners
    let out = s
        .cmd()
        .args(["read", "engine.ts", "--symbol", "turnHint"])
        .assert()
        .code(2)
        .get_output()
        .stderr
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(
        text.contains("HostEngine.turnHint") && text.contains("Other.turnHint"),
        "{text}"
    );
    // the class symbol still spans all of its members
    let out = s
        .cmd()
        .args(["read", "engine.ts", "--symbol", "HostEngine"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(String::from_utf8(out).unwrap().trim_end().ends_with("\n}"));

    s.write(
        "m.rs",
        "pub struct Foo;

impl<T> Trait for Foo<T> {
    fn run(&self) {
        let x = 1;
    }
    pub(crate) async fn go() {}
    const LIMIT: u8 = 1;
}

fn free() {}
",
    );
    let out = s
        .cmd()
        .args(["read", "m.rs", "--outline"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(
        text.contains(
            "3: impl<T> Trait for Foo<T>
 4: fn run(&self)
 7: pub(crate) async fn go() {}
 8: const LIMIT: u8 = 1
"
        ),
        "{text}"
    );
    s.cmd()
        .args(["read", "m.rs", "--symbol", "Foo.run"])
        .assert()
        .success()
        .stdout(
            "4:6
    fn run(&self) {
        let x = 1;
    }
",
        );

    s.write(
        "m.py",
        "class Box:
    \"\"\"Doc.\"\"\"
    def open(self):
        return 1

    async def close(self):
        pass

def free():
    pass
",
    );
    let out = s
        .cmd()
        .args(["read", "m.py", "--outline"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(
        text.contains(
            "1: class Box:
 3: def open(self):
 6: async def close(self):
9: def free():"
        ),
        "{text}"
    );
    s.cmd()
        .args(["read", "m.py", "--symbol", "Box.open"])
        .assert()
        .success()
        .stdout(
            "3:4
    def open(self):
        return 1
",
        );
    s.cmd()
        .args(["read", "m.py", "--symbol", "close"])
        .assert()
        .success()
        .stdout(
            "6:7
    async def close(self):
        pass
",
        );
}

#[test]
fn replace_apply_lists_one_line_per_file_while_dry_run_shows_lines() {
    let s = Sandbox::new();
    s.write(
        "a.txt",
        "foo 1
foo 2
",
    );
    s.write(
        "b.txt", "x foo
",
    );
    let dry = s
        .cmd()
        .args(["replace", "foo", "bar", "."])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let dry = String::from_utf8(dry).unwrap();
    assert!(
        dry.starts_with(
            "3 matches in 2 files (dry run)
"
        ),
        "{dry}"
    );
    assert!(dry.contains("  1: foo 1"), "{dry}");
    let applied = s
        .cmd()
        .args(["replace", "foo", "bar", ".", "--apply"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        String::from_utf8(applied).unwrap(),
        "3 matches in 2 files (applied)
a.txt: 2 (lines 1 and 2)
b.txt: 1 (line 1)
"
    );
}

#[test]
fn json_set_each_updates_many_files_in_one_call_all_or_nothing() {
    let s = Sandbox::new();
    fs::create_dir(s.path().join("loc")).unwrap();
    s.write(
        "loc/de.json",
        "{
    \"A\": \"a\",
    \"B\": \"b\"
}
",
    );
    s.write("loc/fr.json", "{\"A\":\"a\"}");
    s.write(
        "loc/crlf.json",
        "{
  \"A\": \"a\"
}
",
    );
    let plan = r#"{"de.json": {"A": "x", "New.key": "n"}, "fr.json": {"New.key": "n"}, "crlf.json": {"New.key": "n"}}"#;
    s.cmd()
        .args(["json", "loc", "--set-each", plan])
        .assert()
        .success()
        .stdout("updated 3 files: 3 added, 1 replaced\n");
    let read = |name: &str| fs::read(s.root.path().join("loc").join(name)).unwrap();
    assert_eq!(
        read("de.json"),
        b"{
    \"A\": \"x\",
    \"B\": \"b\",
    \"New.key\": \"n\"
}
"
    );
    assert_eq!(read("fr.json"), b"{\"A\":\"a\",\"New.key\":\"n\"}");
    assert_eq!(
        read("crlf.json"),
        b"{
  \"A\": \"a\",
  \"New.key\": \"n\"
}
"
    );
    // one bad file (missing, outside the directory, or a YAML value that cannot be written) leaves every file untouched
    s.write(
        "loc/x.yaml",
        "A: a
",
    );
    let before = read("de.json");
    for bad in [
        r#"{"de.json": {"Z": "z"}, "nope.json": {"Z": "z"}}"#,
        r#"{"de.json": {"Z": "z"}, "../a.json": {"Z": "z"}}"#,
        r#"{"de.json": {"Z": "z"}, "x.yaml": {"Z": ["z"]}}"#,
        r#"{"de.json": "z"}"#,
        r#"["de.json"]"#,
    ] {
        s.cmd()
            .args(["json", "loc", "--set-each", bad])
            .assert()
            .failure();
        assert_eq!(read("de.json"), before, "{bad}");
    }
}

#[test]
fn json_expect_writes_only_while_the_old_values_are_there() {
    let s = Sandbox::new();
    let original = "{\n  \"Save\": \"Sichern\",\n  \"Copy link\": \"Link kopieren\",\n  \"n\": {\"v\": \"1.0\", \"x\": 2}\n}\n";
    s.write("de.json", original);
    let read = || fs::read_to_string(s.root.path().join("de.json")).unwrap();
    // A value that differs or is missing: exit 1, every difference listed, nothing written.
    s.cmd()
        .args(["json", "de.json", "--expect", "Save=Gespeichert"])
        .args(["--expect", r#"{"Copy link": "Link kopieren", "Gone": "x"}"#])
        .args(["--set", "Save=Speichern"])
        .assert()
        .code(1)
        .stdout("")
        .stderr(
            "error: 2 of 3 expected values differ; nothing written\n\
             de.json \"Save\": found \"Sichern\", expected \"Gespeichert\"\n\
             de.json \"Gone\": missing, expected \"x\"\n",
        );
    assert_eq!(read(), original);
    // Alone, it only checks. `1.0` matches the string "1.0" as well as the number.
    s.cmd()
        .args([
            "json", "de.json", "--expect", "n.v=1.0", "--expect", "n.x=2",
        ])
        .assert()
        .success()
        .stdout("checked de.json: 2 values as expected\n");
    s.cmd()
        .args(["json", "de.json", "--expect", "n.x=\"2\""])
        .assert()
        .code(1);
    s.cmd()
        .args([
            "json",
            "de.json",
            "--expect",
            "Save=Sichern",
            "--set",
            "Save=Speichern",
        ])
        .assert()
        .success()
        .stdout(
            "updated de.json: 1 replaced (1 value as expected)\n  Save: \"Sichern\" -> \"Speichern\"\n",
        );
    s.cmd()
        .args(["json", "de.json", "--expect", "Save=Speichern"])
        .args(["--delete", "Copy link"])
        .assert()
        .success()
        .stdout(
            "updated de.json: 1 deleted (1 value as expected)\n  Copy link: \"Link kopieren\" (deleted)\n",
        );
    assert!(read().contains("\"Save\": \"Speichern\""));
    s.cmd()
        .args(["json", "de.json", "--expect", "Save"])
        .assert()
        .code(2)
        .stderr("error: --expect expects path=value or a JSON object\n");
    // YAML keeps its layout.
    s.write("c.yaml", "# web\nport: 80 # http\n");
    s.cmd()
        .args([
            "json",
            "c.yaml",
            "--expect",
            "port=80",
            "--set",
            "port=8080",
        ])
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(s.root.path().join("c.yaml")).unwrap(),
        "# web\nport: 8080 # http\n"
    );
}

#[test]
fn json_expect_each_checks_every_file_before_set_each_writes() {
    let s = Sandbox::new();
    fs::create_dir(s.path().join("loc")).unwrap();
    s.write("loc/de.json", "{\"Save\": \"Sichern\"}");
    s.write("loc/fr.json", "{\"Save\": \"Enregistrer\"}");
    let read = |name: &str| fs::read_to_string(s.root.path().join("loc").join(name)).unwrap();
    let plan = r#"{"de.json": {"Save": "Speichern"}}"#;
    // fr.json is only checked, and it differs: de.json is not written either.
    s.cmd()
        .args(["json", "loc", "--set-each", plan, "--expect-each"])
        .arg(r#"{"de.json": {"Save": "Sichern"}, "fr.json": {"Save": "Sauver"}}"#)
        .assert()
        .code(1)
        .stderr(
            "error: 1 of 2 expected values differs; nothing written\n\
             fr.json \"Save\": found \"Enregistrer\", expected \"Sauver\"\n",
        );
    assert_eq!(read("de.json"), "{\"Save\": \"Sichern\"}");
    s.cmd()
        .args(["json", "loc", "--set-each", plan, "--expect-each"])
        .arg(r#"{"de.json": {"Save": "Sichern"}, "fr.json": {"Save": "Enregistrer"}}"#)
        .assert()
        .success()
        .stdout("updated 1 file: 1 replaced (2 values as expected)\n");
    assert_eq!(read("de.json"), "{\"Save\": \"Speichern\"}");
    for (expect, message) in [
        ("-", "--set-each and --expect-each cannot both read stdin"),
        (
            r#"{"../de.json": {}}"#,
            "../de.json: must be a path inside loc",
        ),
    ] {
        let set = if expect == "-" { "-" } else { plan };
        s.cmd()
            .args(["json", "loc", "--set-each", set, "--expect-each", expect])
            .assert()
            .code(2)
            .stderr(format!("error: {message}\n"));
    }
    // --expect-each needs --set-each.
    s.cmd()
        .args(["json", "loc/de.json", "--expect-each", "{}"])
        .assert()
        .code(2);
    // Empty plan or empty per-file change still reports checked expectations cleanly.
    s.cmd()
        .args([
            "json",
            "loc",
            "--set-each",
            "{}",
            "--expect-each",
            r#"{"de.json": {"Save": "Speichern"}}"#,
        ])
        .assert()
        .success()
        .stdout("0 files (1 value as expected)\n");
    s.cmd()
        .args([
            "json",
            "loc",
            "--set-each",
            r#"{"de.json": {}}"#,
            "--expect-each",
            r#"{"de.json": {"Save": "Speichern"}}"#,
        ])
        .assert()
        .success()
        .stdout("updated 1 file: (1 value as expected)\n");
}

#[test]
fn output_budget_unicode_json_and_truncation_hint() {
    let s = Sandbox::new();
    s.write("long.txt", "界".repeat(2000));
    let out = s
        .cmd()
        .args(["read", "long.txt", "--budget", "200"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(text.chars().count() <= 200);
    assert!(text.contains('…'));
    assert!(text.contains("outline + first lines · "), "{text}");
    assert!(text.contains(" · full text: --page 1"), "{text}");
    let out = s
        .cmd()
        .args(["read", "long.txt", "--budget", "200", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(text.chars().count() <= 200);
    let value: Value = serde_json::from_str(&text).unwrap();
    assert!(value["truncatedChars"].as_u64().unwrap() > 0);
    assert_eq!(value["page"], 1);
    assert!(value["pages"].as_u64().unwrap() >= 1);
    assert!(value["output"].as_str().unwrap().contains("--page 1"));
    let out = s
        .cmd()
        .args(["read", "missing", "--json"])
        .assert()
        .code(1)
        .get_output()
        .stderr
        .clone();
    serde_json::from_slice::<Value>(&out).unwrap();
}

#[test]
fn help_version_and_parse_errors_are_not_logged_as_commands() {
    let s = Sandbox::new();
    fs::create_dir_all(s.home.path().join("bykit")).unwrap();
    fs::write(s.home.path().join("bykit/stats.jsonl"), "{\"ts\":1,\"cmd\":\"cli\",\"cwdHash\":\"abc\",\"exit\":0,\"outChars\":5,\"truncatedChars\":0,\"ms\":1}\n").unwrap();
    s.cmd().arg("--version").assert().success();
    s.cmd().arg("--help").assert().success();
    s.cmd().arg("nonsense").assert().code(2);
    let out = s
        .cmd()
        .arg("stats")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    // Help and version add nothing and the legacy reason-less `cli` line stays hidden; the
    // parse error is the one `cli` call, shown with its reason.
    let text = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = text.lines().filter(|l| l.contains("cli")).collect();
    assert_eq!(lines.len(), 1, "{text}");
    assert!(
        lines[0].starts_with("cli: 1 call,") && lines[0].ends_with("1 failure (usage 1)"),
        "{text}"
    );
}

#[test]
fn init_idempotent_root_discovery_and_preservation() {
    let s = Sandbox::new();
    fs::create_dir(s.path().join(".git")).unwrap();
    fs::create_dir(s.path().join("sub")).unwrap();
    s.write("AGENTS.md", b"\xef\xbb\xbfExisting\r\n");
    s.write("CLAUDE.md", "Claude\n");
    s.write(
        "package.json",
        r#"{"scripts":{"check:changed":"check","check:web":"check"}}"#,
    );
    s.write("pnpm-lock.yaml", "");
    s.cmd()
        .current_dir(s.path().join("sub"))
        .arg("init")
        .assert()
        .success();
    let before = fs::read(s.path().join("AGENTS.md")).unwrap();
    assert!(before.starts_with(b"\xef\xbb\xbfExisting\r\n"));
    assert!(!String::from_utf8_lossy(&before)
        .replace("\r\n", "")
        .contains('\n'));
    let config: Value =
        serde_json::from_slice(&fs::read(s.path().join("bykit.json")).unwrap()).unwrap();
    assert_eq!(config["checks"]["full"][0], "pnpm");
    s.cmd().arg("init").assert().success();
    assert_eq!(before, fs::read(s.path().join("AGENTS.md")).unwrap());
    assert!(fs::read_to_string(s.path().join("CLAUDE.md"))
        .unwrap()
        .contains("Never write files with Python, Node or shell scripts or heredocs"));
}

#[test]
fn init_refreshes_previous_generated_guidance_once() {
    let s = Sandbox::new();
    fs::create_dir(s.path().join(".git")).unwrap();
    let previous = r#"Never write Python, Node or shell scripts to edit, search or inspect files.
Use bykit where output is large or edits are bulk: `bykit read` for big files,
`bykit diff` for long diffs, `bykit run -- <cmd>` for long command output,
`bykit find` for searches that may return many results (usage counts,
repo-wide scans, before a bulk change), `bykit edit`/`replace` for multi-place
edits, `bykit json` for JSON (`--has` checks keys across locale files), `bykit sql` for SQLite, `bykit shot` for screenshots.
For a single definition or a one-place edit,
your own tools are enough. Output is paged: narrow by path first, then
`--page N`; `--all` only when the task needs every result."#;
    s.write(
        "AGENTS.md",
        format!("Owner rules\n\n{previous}\n\nMore owner rules\n"),
    );
    let custom = "Never write Python, Node or shell scripts to edit, search or inspect files.\nProject-specific policy.\n";
    s.write("CLAUDE.md", custom);

    s.cmd().arg("init").assert().success();
    let refreshed = fs::read_to_string(s.path().join("AGENTS.md")).unwrap();
    assert!(refreshed.starts_with(
        "Owner rules

Never write files with Python"
    ));
    assert!(refreshed.ends_with("\n\nMore owner rules\n"));
    assert!(!refreshed.contains("Never write Python"));
    assert!(refreshed.contains("name the gap"));
    assert_eq!(
        custom,
        fs::read_to_string(s.path().join("CLAUDE.md")).unwrap()
    );

    s.cmd().arg("init").assert().success();
    assert_eq!(
        refreshed,
        fs::read_to_string(s.path().join("AGENTS.md")).unwrap()
    );
}

#[test]
fn init_refreshes_032_run_guidance_once() {
    let s = Sandbox::new();
    fs::create_dir(s.path().join(".git")).unwrap();
    let previous = r#"Never write files with Python, Node or shell scripts or heredocs: they change line endings.
Edit with your own edit tool or `bykit edit`/`bykit replace`.
Use bykit for searches with many results (`find`), big files (`read`), JSON and locale keys
(`json`, `--has` checks keys across files), SQLite (`sql`), long command output (`run -- <cmd>`),
long diffs (`diff`), PNGs (`shot`), moving files (`mv`, `--refs` lists mentions of the old path)
and waiting for a port, URL or file (`wait`, not `sleep`).
Use `bykit run -- CMD`; do not pipe checks into `tail`, `head` or `grep` (that can hide a failing exit code).
Use `ask` for typed decisions only when the user says it is set up.
Read-only scripts only when no bykit command fits; name the gap in your report.
Output is short and paged, so it needs no pipe. Narrow `find` with paths, `--glob '!*.test.*'`
or `--files`, then use `--page N`; `--all` only when needed.
`bykit --help` shows which command fits; read `bykit edit --help` before your first patch."#;
    s.write("AGENTS.md", format!("Owner rules\n\n{previous}\n"));
    s.cmd().arg("init").assert().success();
    let refreshed = fs::read_to_string(s.path().join("AGENTS.md")).unwrap();
    assert!(refreshed.starts_with("Owner rules\n\n"));
    assert!(refreshed.contains("finds diagnostics in its saved `log:`"));
    assert!(!refreshed.contains(previous));
    s.cmd().arg("init").assert().success();
    assert_eq!(
        refreshed,
        fs::read_to_string(s.path().join("AGENTS.md")).unwrap()
    );
}

#[test]
fn init_uses_existing_claude_import_without_duplicating_guidance() {
    let s = Sandbox::new();
    fs::create_dir(s.path().join(".git")).unwrap();
    s.write("AGENTS.md", "# Agent rules\n");
    s.write("CLAUDE.md", "@AGENTS.md\n\nOwner guidance\n");
    s.cmd().arg("init").assert().success();
    let agents = fs::read_to_string(s.path().join("AGENTS.md")).unwrap();
    assert!(agents.contains("`bykit edit`"));
    assert_eq!(
        fs::read_to_string(s.path().join("CLAUDE.md")).unwrap(),
        "@AGENTS.md\n\nOwner guidance\n"
    );
    let generated = agents.split_once("\n\n").unwrap().1;
    s.write(
        "CLAUDE.md",
        format!("@AGENTS.md\n\nOwner guidance\n\n{generated}"),
    );
    s.cmd().arg("init").assert().success();
    let imported = fs::read_to_string(s.path().join("CLAUDE.md")).unwrap();
    assert!(imported.starts_with("@AGENTS.md\n\nOwner guidance\n"));
    assert!(!imported.contains("`bykit edit`"));
    s.cmd().arg("init").assert().success();
    assert_eq!(
        fs::read_to_string(s.path().join("CLAUDE.md")).unwrap(),
        imported
    );
}

#[test]
fn init_refreshes_040_block_to_the_full_command_set_once() {
    let s = Sandbox::new();
    fs::create_dir(s.path().join(".git")).unwrap();
    let previous = r#"Never write files with Python, Node or shell scripts or heredocs: they change line endings.
Edit with your own edit tool or `bykit edit`/`bykit replace`.
Use bykit for searches with many results (`find`), big files (`read`), JSON and locale keys
(`json`, `--has` checks keys across files), SQLite (`sql`), long command output (`run -- <cmd>`),
long diffs (`diff`), PNGs (`shot`), moving files (`mv`, `--refs` lists mentions of the old path)
and waiting for a port, URL or file (`wait`, not `sleep`).
Start tests and builds with `bykit run -- CMD`. For more context, use `bykit find` or
`bykit read --lines` on the saved `log:` path. Use `run --all` only for complete output.
Piping into `tail`, `head` or `grep` can hide a failing exit code.
Use `ask` for typed decisions only when the user says it is set up.
Read-only scripts only when no bykit command fits; name the gap in your report.
Output is short and paged, so it needs no pipe. Narrow `find` with paths, `--glob '!*.test.*'`
or `--files`, then use `--page N`; `--all` only when needed.
`bykit --help` shows which command fits; read `bykit edit --help` before your first patch."#;
    for name in ["AGENTS.md", "CLAUDE.md"] {
        s.write(
            name,
            format!(
                "Owner rules

{previous}

More rules
"
            ),
        );
    }
    s.cmd().arg("init").assert().success();
    for name in ["AGENTS.md", "CLAUDE.md"] {
        let refreshed = fs::read_to_string(s.path().join(name)).unwrap();
        assert!(
            refreshed.starts_with(
                "Owner rules

"
            ),
            "{refreshed}"
        );
        assert!(
            refreshed.ends_with(
                "

More rules
"
            ),
            "{refreshed}"
        );
        assert!(!refreshed.contains(previous), "{refreshed}");
        assert_eq!(
            refreshed.matches("Never write files with Python").count(),
            1,
            "{refreshed}"
        );
        for command in [
            "`map`",
            "`symbol NAME`",
            "`deps FILE`",
            "`history FILE`",
            "`bykit log`",
            "`http ",
            "`env`",
            "`batch`",
            "`mcp`",
        ] {
            assert!(refreshed.contains(command), "{command}: {refreshed}");
        }
    }
    let first = fs::read_to_string(s.path().join("AGENTS.md")).unwrap();
    s.cmd().arg("init").assert().success();
    assert_eq!(
        first,
        fs::read_to_string(s.path().join("AGENTS.md")).unwrap()
    );
}

#[test]
fn config_parent_lookup_user_merge_unknown_warning_and_override() {
    let s = Sandbox::new();
    fs::create_dir_all(s.home.path().join("bykit")).unwrap();
    fs::write(
        s.home.path().join("bykit/bykit.json"),
        r#"{"budget":200,"stats":{"enabled":false}}"#,
    )
    .unwrap();
    s.write("bykit.json", r#"{"budget":300,"unknown":true}"#);
    s.write("a", "x".repeat(1000));
    fs::create_dir(s.path().join("sub")).unwrap();
    let out = s
        .cmd()
        .current_dir(s.path().join("sub"))
        .args(["read", "../a"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(text.chars().count() <= 300);
    assert!(text.contains("warning: unknown config keys ignored: unknown"));
    assert!(!s.home.path().join("bykit/stats.jsonl").exists());
    let out = s
        .cmd()
        .args(["read", "a", "--budget", "2000"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(out.len() > 1000);
}

#[test]
fn stats_logs_private_fields_failures_and_saved_chars() {
    let s = Sandbox::new();
    s.write("secret-path", "private-content".repeat(100));
    s.cmd()
        // Keep the optional agent field out of this exact schema check even under an agent.
        .env("BYKIT_AGENT", "")
        .args(["read", "secret-path", "--budget", "150"])
        .assert()
        .success();
    s.edit(json!({"edits":[{"path":"secret-path","old":"missing","new":"x"}]}))
        .assert()
        .code(2);
    let log = fs::read_to_string(s.home.path().join("bykit/stats.jsonl")).unwrap();
    assert_eq!(log.lines().count(), 2);
    assert!(!log.contains("secret-path"));
    assert!(!log.contains("private-content"));
    let entry: Value = serde_json::from_str(log.lines().next().unwrap()).unwrap();
    assert_eq!(entry.as_object().unwrap().len(), 9);
    assert_eq!(entry["page"], 1);
    assert!(entry["truncatedChars"].as_u64().unwrap() > 0);
    let out = s
        .cmd()
        .args(["stats", "--since", "7d", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let envelope: Value = serde_json::from_slice(&out).unwrap();
    let stats: Value = serde_json::from_str(envelope["output"].as_str().unwrap()).unwrap();
    assert_eq!(stats["read"]["count"], 1);
    assert_eq!(stats["edit"]["failures"], 1);
    s.cmd().args(["stats", "--since", "bad"]).assert().code(2);
}

#[test]
fn stats_write_failure_never_fails_command() {
    let s = Sandbox::new();
    s.write("a", "hello");
    fs::write(s.home.path().join("bykit"), "blocks directory").unwrap();
    s.cmd().args(["read", "a"]).assert().success();
}

#[test]
fn stats_skips_corrupt_and_old_records() {
    let s = Sandbox::new();
    fs::create_dir_all(s.home.path().join("bykit")).unwrap();
    let row =
        br#"{"ts":1,"cmd":"read","cwdHash":"abc","exit":0,"outChars":5,"truncatedChars":0,"ms":1}"#;
    let log = [row.as_slice(), b"\n\xff\n", row].concat();
    fs::write(s.home.path().join("bykit/stats.jsonl"), log).unwrap();
    let out = s.cmd().args(["stats", "--json"]).assert().success();
    let envelope: Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    let stats: Value = serde_json::from_str(envelope["output"].as_str().unwrap()).unwrap();
    assert_eq!(stats["read"]["count"], 2);
    let out = s
        .cmd()
        .args(["stats", "--since", "7d"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(String::from_utf8(out).unwrap(), "No recorded invocations\n");
}

#[test]
fn utf16_bom_survives_edit_replace_and_read() {
    for little in [true, false] {
        let s = Sandbox::new();
        let encode = |text: &str| {
            let mut bytes = if little {
                vec![0xff, 0xfe]
            } else {
                vec![0xfe, 0xff]
            };
            for unit in text.encode_utf16() {
                bytes.extend_from_slice(&if little {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                });
            }
            bytes
        };
        s.write("a.txt", encode("hello\r\n界\r\n"));
        s.edit(json!({"edits":[{"path":"a.txt","old":"hello\n界","new":"new\n界"}]}))
            .assert()
            .success();
        assert_eq!(
            fs::read(s.path().join("a.txt")).unwrap(),
            encode("new\r\n界\r\n")
        );
        s.cmd()
            .args(["replace", "new", "done", "a.txt", "--apply"])
            .assert()
            .success();
        assert_eq!(
            fs::read(s.path().join("a.txt")).unwrap(),
            encode("done\r\n界\r\n")
        );
        let out = s
            .cmd()
            .args(["read", "a.txt"])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        assert_eq!(String::from_utf8(out).unwrap(), "done\n界\n");
        let out = s
            .cmd()
            .args(["find", "done", "a.txt"])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        assert!(String::from_utf8(out).unwrap().contains("1: done"));
    }
}

#[test]
fn find_clips_lines_and_excludes_globs() {
    let s = Sandbox::new();
    s.write("a.txt", "needle".repeat(100));
    s.write("b.rs", "needle");
    let out = s
        .cmd()
        .args(["find", "needle", "--glob", "!*.rs"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(!text.contains("b.rs"));
    assert_eq!(
        text.lines()
            .nth(1)
            .unwrap()
            .strip_prefix("1: ")
            .unwrap()
            .chars()
            .count(),
        201, // 200 characters and the `…` that marks the cut
    );
}

#[cfg(windows)]
#[test]
fn edit_rolls_back_on_late_filesystem_write_failure() {
    let s = Sandbox::new();
    s.write("a", "one");
    s.write("z", "two");
    let path = s.path().join("z");
    let original_permissions = fs::metadata(&path).unwrap().permissions();
    let mut permissions = original_permissions.clone();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).unwrap();
    s.edit(json!({"edits":[{"path":"a","old":"one","new":"changed"},{"path":"z","old":"two","new":"changed"}]})).assert().code(1);
    assert_eq!(fs::read_to_string(s.path().join("a")).unwrap(), "one");
    assert_eq!(fs::read_to_string(&path).unwrap(), "two");
    fs::set_permissions(path, original_permissions).unwrap();
    // Antivirus software may add its own file for a moment, so a wrong list is read again
    // for up to 2 s.
    let start = std::time::Instant::now();
    loop {
        let mut files: Vec<_> = fs::read_dir(s.path())
            .unwrap()
            .filter_map(|entry| Some(entry.ok()?.file_name()))
            .collect();
        files.sort();
        if files == ["a", "z"] {
            break;
        }
        assert!(
            start.elapsed() < std::time::Duration::from_secs(2),
            "temporary files must be cleaned after rollback: {files:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn invalid_config_and_no_repository_init_fail_cleanly() {
    let s = Sandbox::new();
    s.cmd().arg("init").assert().code(2);
    s.write("bykit.json", "{bad");
    s.cmd().args(["find", "x"]).assert().code(2);
    s.write(
        "bykit.json",
        r#"{"format":{"command":[],"extensions":["txt"]}}"#,
    );
    s.write("a.txt", "original");
    s.edit(json!({"edits":[{"path":"a.txt","old":"original","new":"changed"}]}))
        .assert()
        .code(2);
    assert_eq!(
        fs::read_to_string(s.path().join("a.txt")).unwrap(),
        "original"
    );
}

#[test]
fn formatter_receives_only_matching_touched_files_and_style_survives() {
    let s = Sandbox::new();
    // Use the test executable itself as a portable external formatter helper.
    let test_exe = std::env::current_exe().unwrap();
    s.write("bykit.json", json!({"format":{"command":[test_exe.to_string_lossy(), "--exact", "formatter_helper", "--nocapture", "--"],"extensions":["txt"]}}).to_string());
    s.write("a.txt", b"\xef\xbb\xbfold\r\n");
    s.write("b.rs", "old\n");
    s.edit(json!({"edits":[{"path":"a.txt","old":"old","new":"new"},{"path":"b.rs","old":"old","new":"new"}]})).assert().success();
    assert_eq!(
        fs::read(s.path().join("a.txt")).unwrap(),
        b"\xef\xbb\xbfformatted\r\n"
    );
    assert_eq!(fs::read_to_string(s.path().join("b.rs")).unwrap(), "new\n");
}

#[test]
fn formatter_helper() {
    // libtest treats arguments after -- as test filters; the formatter helper
    // finds absolute txt paths in its argument list and deliberately writes LF.
    for arg in std::env::args().skip(1) {
        let path = Path::new(&arg);
        if path.is_absolute() && path.extension().is_some_and(|e| e == "txt") && path.is_file() {
            fs::write(path, "formatted\n").unwrap();
        }
    }
}

#[test]
fn formatter_failure_reports_written_edits_without_output_leak() {
    let s = Sandbox::new();
    s.write("bykit.json", json!({"format":{"command":[assert_cmd::cargo::cargo_bin!("bykit").to_string_lossy(), "unknown-command"],"extensions":["txt"]}}).to_string());
    s.write("a.txt", "old\r\n");
    let out = s
        .edit(json!({"edits":[{"path":"a.txt","old":"old","new":"new"}]}))
        .assert()
        .code(1)
        .get_output()
        .stderr
        .clone();
    assert!(String::from_utf8(out)
        .unwrap()
        .contains("edits written; formatter failed"));
    assert_eq!(fs::read(s.path().join("a.txt")).unwrap(), b"new\r\n");
}

#[cfg(windows)]
#[test]
fn windows_formatter_resolves_cmd_shims_and_quotes_file_names() {
    let s = Sandbox::new();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/formatter");
    s.write(
        "bykit.json",
        json!({"format":{"command":[fixture.to_string_lossy()],"extensions":["txt"]}}).to_string(),
    );
    s.write("a space & name.txt", b"\xef\xbb\xbfold\r\n");
    s.edit(json!({"edits":[{"path":"a space & name.txt","old":"old","new":"new"}]}))
        .assert()
        .success();
    assert_eq!(
        fs::read(s.path().join("a space & name.txt")).unwrap(),
        b"\xef\xbb\xbfformatted\r\n"
    );
}

#[test]
fn read_preserves_trailing_blank_lines_and_warning_survives_errors() {
    let s = Sandbox::new();
    s.write("a", "text\n\n\n");
    let out = s
        .cmd()
        .args(["read", "a"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(out, b"text\n\n\n");
    s.write("bykit.json", r#"{"unknown":1}"#);
    let out = s
        .cmd()
        .args(["read", "missing"])
        .assert()
        .code(1)
        .get_output()
        .stderr
        .clone();
    assert!(String::from_utf8(out)
        .unwrap()
        .contains("warning: unknown config keys ignored: unknown"));
}

#[test]
fn init_refreshes_third_generation_guidance_once() {
    let s = Sandbox::new();
    fs::create_dir(s.path().join(".git")).unwrap();
    let third = r#"Never write files with Python, Node or shell scripts or heredocs: they change line endings.
Edit with your own edit tool or `bykit edit`/`bykit replace`.
Use bykit for searches with many results (`find`), big files (`read`), JSON and locale keys
(`json`, `--has` checks keys across files), SQLite (`sql`), long command output (`run -- <cmd>`),
long diffs (`diff`) and PNGs (`shot`).
Read-only scripts only when no bykit command fits; name the gap in your report.
Output is paged: narrow by path first, then `--page N`; `--all` only when needed."#;
    let old = format!("Owner\n\n{third}\n\nTail\n").replace('\n', "\r\n");
    s.write("AGENTS.md", old);
    let custom = third.replace("(`shot`).", "(`shot`). Custom.");
    s.write("CLAUDE.md", &custom);

    s.cmd().arg("init").assert().success();
    let text = fs::read_to_string(s.path().join("AGENTS.md")).unwrap();
    assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
    let lf = text.replace("\r\n", "\n");
    let block = lf
        .strip_prefix("Owner\n\n")
        .and_then(|t| t.strip_suffix("\n\nTail\n"))
        .unwrap();
    assert!(!block.contains("(`diff`) and PNGs"));
    for new in [
        "`wait`",
        "`mv`",
        "Use `ask` only when the user says it is set up.",
    ] {
        assert!(block.contains(new), "{new}: {block}");
    }
    // SPEC.md shows the generated block word for word.
    let spec = include_str!("../SPEC.md").replace("\r\n", "\n");
    assert!(spec.contains(&format!("```\n{block}\n```")), "{block}");
    let read_custom = || fs::read_to_string(s.path().join("CLAUDE.md")).unwrap();
    assert_eq!(custom, read_custom());

    s.cmd().arg("init").assert().success();
    assert_eq!(
        text,
        fs::read_to_string(s.path().join("AGENTS.md")).unwrap()
    );
    assert_eq!(custom, read_custom());
}

#[test]
fn find_include_alias_matches_glob() {
    let s = Sandbox::new();
    fs::create_dir_all(s.path().join("src")).unwrap();
    s.write("src/a.rs", "let needle = 1;\n");
    s.write("src/b.ts", "const needle = 2;\n");
    let with_glob = s
        .cmd()
        .args(["find", "needle", "src", "-g", "*.rs"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let with_include = s
        .cmd()
        .args(["find", "needle", "src", "--include", "*.rs"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(with_include, with_glob);
    let text = String::from_utf8(with_include).unwrap();
    assert!(text.contains("src/a.rs"), "{text}");
    assert!(!text.contains("src/b.ts"), "{text}");
}

#[test]
fn log_reads_from_stdin_and_filters_with_match() {
    let s = Sandbox::new();
    let sample =
        "ok case-1\nFAIL tests/a.ts\nERROR: connection refused\nAssertionError: mismatch\n";
    let all = s
        .cmd()
        .args(["log", "-"])
        .write_stdin(sample)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let all = String::from_utf8(all).unwrap();
    assert!(all.contains("stdin:2: FAIL tests/a.ts"), "{all}");
    assert!(all.contains("stdin:3: ERROR: connection refused"), "{all}");
    assert!(all.contains("stdin:4: AssertionError: mismatch"), "{all}");
    assert!(!all.contains("ok case-1"), "{all}");

    let filtered = s
        .cmd()
        .args(["log", "-", "--match", "ERROR"])
        .write_stdin(sample)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let filtered = String::from_utf8(filtered).unwrap();
    assert!(
        filtered.contains("stdin:3: ERROR: connection refused"),
        "{filtered}"
    );
    assert!(!filtered.contains("FAIL tests/a.ts"), "{filtered}");

    s.write("other.log", "ERROR: from file\n");
    let mixed = s
        .cmd()
        .args(["log", "-", "other.log"])
        .write_stdin(sample)
        .assert()
        .code(2)
        .get_output()
        .stderr
        .clone();
    assert!(
        String::from_utf8_lossy(&mixed).contains("cannot be combined with other paths"),
        "{}",
        String::from_utf8_lossy(&mixed)
    );
}

#[test]
fn init_refreshes_second_generation_guidance_once() {
    let s = Sandbox::new();
    fs::create_dir(s.path().join(".git")).unwrap();
    let second = r#"Use bykit when available and suitable for the operation.
Otherwise use a suitable tool, including read-only Python, Node or shell commands.
For authorized edits, patches and scoped scripts (including heredocs) are fine.
Preserve encoding, line endings and unrelated edits, and review the diff after writing.
`bykit read` for big files,
`bykit diff` for long diffs, `bykit run -- <cmd>` for long command output,
`bykit find` for searches that may return many results (usage counts,
repo-wide scans, before a bulk change), `bykit edit`/`replace` for multi-place
edits, `bykit json` for JSON (`--has` checks keys across locale files), `bykit sql` for SQLite, `bykit shot` for screenshots.
Output is paged: narrow by path first, then
`--page N`; `--all` only when the task needs every result."#;
    s.write("AGENTS.md", format!("Owner\n\n{second}\n\nTail\n"));
    s.write(
        "CLAUDE.md",
        "Use bykit when available and suitable for the operation.\nCustom.\n",
    );
    s.cmd().arg("init").assert().success();
    let text = fs::read_to_string(s.path().join("AGENTS.md")).unwrap();
    assert!(text.starts_with("Owner\n\nNever write files with Python"));
    assert!(text.ends_with("\n\nTail\n"));
    assert!(!text.contains("Otherwise use a suitable tool"));
    assert!(fs::read_to_string(s.path().join("CLAUDE.md"))
        .unwrap()
        .contains("Custom."));
    s.cmd().arg("init").assert().success();
    assert_eq!(
        text,
        fs::read_to_string(s.path().join("AGENTS.md")).unwrap()
    );
}

#[test]
fn find_files_lists_directories_without_pattern_and_accepts_in_alias() {
    let s = Sandbox::new();
    fs::create_dir_all(s.path().join("src")).unwrap();
    fs::create_dir_all(s.path().join("docs")).unwrap();
    s.write("src/a.rs", "pub fn alpha() {}\n");
    s.write("src/empty.ts", "");
    s.write("docs/readme.md", "hello\n");

    // `bykit find --files` lists all files in cwd (including empty files).
    let all_out = s.cmd().args(["find", "--files"]).output().unwrap();
    assert!(all_out.status.success(), "{all_out:?}");
    let all_text = String::from_utf8_lossy(&all_out.stdout);
    assert!(all_text.contains("src/a.rs"), "{all_text}");
    assert!(all_text.contains("src/empty.ts"), "{all_text}");
    assert!(all_text.contains("docs/readme.md"), "{all_text}");

    // `bykit find --files <DIR>` treats an existing directory path (including Windows backslashes)
    // as the search root rather than compiling it as a regex pattern.
    let abs_src = s.path().join("src");
    let dir_out = s
        .cmd()
        .args(["find", "--files", &abs_src.to_string_lossy()])
        .output()
        .unwrap();
    assert!(dir_out.status.success(), "{dir_out:?}");
    let dir_text = String::from_utf8_lossy(&dir_out.stdout);
    assert!(dir_text.contains("src/a.rs"), "{dir_text}");
    assert!(dir_text.contains("src/empty.ts"), "{dir_text}");
    assert!(!dir_text.contains("docs/readme.md"), "{dir_text}");

    // `bykit find --files <PATTERN>` still filters by content when the arg is not a directory.
    let pat_out = s.cmd().args(["find", "--files", "alpha"]).output().unwrap();
    assert!(pat_out.status.success(), "{pat_out:?}");
    let pat_text = String::from_utf8_lossy(&pat_out.stdout);
    assert!(pat_text.contains("src/a.rs"), "{pat_text}");
    assert!(!pat_text.contains("docs/readme.md"), "{pat_text}");

    // `--in DIR` alias works like `--path DIR`.
    let in_out = s
        .cmd()
        .args(["find", "alpha", "--in", "src"])
        .output()
        .unwrap();
    assert!(in_out.status.success(), "{in_out:?}");
    assert!(String::from_utf8_lossy(&in_out.stdout).contains("src/a.rs"));
}

#[test]
fn find_lookaround_errors_name_the_rewrite_and_fixed_finds_the_text() {
    let s = Sandbox::new();
    s.write("a.txt", "foo(?=bar)\nfoobar\n");
    for pattern in ["foo(?=bar)", "foo(?!bar)", "(?<=x)foo", "(?<!x)foo"] {
        let output = s.cmd().args(["find", pattern, "a.txt"]).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{pattern}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(
                "Rust regex does not support lookaround ((?=)/(?!)); \
                 rewrite without lookaround or pass --fixed"
            ),
            "{pattern}: {stderr}"
        );
    }
    // Other invalid patterns keep the plain error.
    let output = s.cmd().args(["find", "(o)\\1", "a.txt"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&output.stderr).contains("lookaround"));
    // The hint's flag works.
    let found = s
        .cmd()
        .args(["find", "foo(?=bar)", "a.txt", "--fixed"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(String::from_utf8_lossy(&found).contains("foo(?=bar)"));
}

#[test]
fn log_query_searches_across_chunks_and_preserves_line_numbers() {
    let s = Sandbox::new();
    let sample = format!(
        "before\n{} rareinvoice {} billed_failed\nafter\n",
        "x".repeat(32764),
        "x".repeat(40000)
    );
    for term in ["rareinvoice", "failed"] {
        let out = s
            .cmd()
            .args(["log", "-", "--query", term])
            .write_stdin(sample.clone())
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let text = String::from_utf8(out).unwrap();
        assert!(
            text.starts_with("stdin:1: before\nstdin:2: ")
                && text.contains(term)
                && text.contains("stdin:3: after"),
            "{text}"
        );
    }
}

#[test]
fn log_query_ranks_rare_terms_with_context_and_conflicts_with_match() {
    let s = Sandbox::new();
    let sample = "boot ok\nerror timeout on db\nidle\nidle\nE4417 payment declined\nshutdown\n";
    let out = s
        .cmd()
        .args(["log", "-", "--query", "error E4417"])
        .write_stdin(sample)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let out = String::from_utf8(out).unwrap();
    assert!(
        out.starts_with("stdin:4: idle\nstdin:5: E4417 payment declined\nstdin:6: shutdown\n--\n"),
        "{out}"
    );
    assert!(
        out.contains("--\nstdin:1: boot ok\nstdin:2: error timeout on db\nstdin:3: idle"),
        "{out}"
    );

    s.write("app.log", "alpha\nbeta\n");
    let none = s
        .cmd()
        .args(["log", "app.log", "--query", "gamma"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(
        String::from_utf8_lossy(&none).contains("no lines matched query \"gamma\""),
        "{}",
        String::from_utf8_lossy(&none)
    );

    s.cmd()
        .args(["log", "app.log", "--query", "a", "--match", "b"])
        .assert()
        .code(2);
    s.cmd()
        .args(["log", "app.log", "--query", "!!"])
        .assert()
        .code(2);
}
