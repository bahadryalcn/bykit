//! Integration tests for `bykit check --affected` and preservation of `bykit check --changed`.

use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::{json, Value};
use std::{fs, io::Write, path::Path, time::Duration};
use tempfile::{tempdir, TempDir};

const GATE: &str = "BYKIT_AFFECTED_CHILD";

fn gated() -> bool {
    std::env::var_os(GATE).is_some()
}

macro_rules! mark_fixture {
    ($fn:ident, $name:literal) => {
        #[test]
        fn $fn() {
            if !gated() {
                return;
            }
            fs::write(concat!("ran-", $name), "").unwrap();
            std::process::exit(0);
        }
    };
}

mark_fixture!(fixture_mark_core, "core");
mark_fixture!(fixture_mark_app, "app");
mark_fixture!(fixture_mark_test, "test");
mark_fixture!(fixture_mark_docs, "docs");
mark_fixture!(fixture_mark_full, "full");
mark_fixture!(fixture_mark_unit, "unit");
mark_fixture!(fixture_mark_integration, "integration");

#[test]
fn fixture_fail_three() {
    if !gated() {
        return;
    }
    fs::write("ran-fail", "").unwrap();
    let mut out = std::io::stdout().lock();
    writeln!(out, "ERROR: check failed with code 3").unwrap();
    out.flush().unwrap();
    std::process::exit(3);
}

struct Sandbox {
    repo: TempDir,
    state: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        Self {
            repo: tempdir().unwrap(),
            state: tempdir().unwrap(),
        }
    }

    fn path(&self) -> &Path {
        self.repo.path()
    }

    fn write(&self, rel: &str, contents: &str) {
        let path = self.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    fn remove(&self, rel: &str) {
        fs::remove_file(self.path().join(rel)).unwrap();
    }

    fn ran(&self, name: &str) -> bool {
        self.path().join(format!("ran-{name}")).is_file()
    }

    fn clear_markers(&self) {
        for entry in fs::read_dir(self.path()).unwrap().flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with("ran-") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    fn cmd(&self) -> Command {
        let mut cmd = cargo_bin_cmd!("bykit");
        let state = self.state.path();
        cmd.current_dir(self.path())
            .env("BYKIT_STATS", "off")
            .env(GATE, "1")
            .env("APPDATA", state)
            .env("LOCALAPPDATA", state)
            .env("XDG_STATE_HOME", state)
            .env("XDG_CONFIG_HOME", state)
            .env("HOME", state)
            .env("USERPROFILE", state)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.com")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.com")
            .timeout(Duration::from_secs(60));
        cmd
    }

    fn run(&self, args: &[&str]) -> (i32, String) {
        let out = self.cmd().args(args).output().unwrap();
        let code = out.status.code().unwrap();
        let stream = if code == 0 { out.stdout } else { out.stderr };
        (code, String::from_utf8(stream).unwrap())
    }

    fn git(&self, args: &[&str]) {
        let out = std::process::Command::new("git")
            .current_dir(self.path())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.com")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.com")
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn init_git(&self) {
        self.git(&["init", "-q"]);
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", "init"]);
    }
}

fn fixture_check(name: &str, fixture: &str, paths: Option<&[&str]>) -> (String, Value) {
    let argv = json!([
        std::env::current_exe().unwrap().to_str().unwrap(),
        "--exact",
        fixture,
        "--nocapture"
    ]);
    let value = match paths {
        Some(paths) => json!({ "command": argv, "paths": paths }),
        None => argv,
    };
    (name.to_owned(), value)
}

fn mark_check(name: &str, paths: Option<&[&str]>) -> (String, Value) {
    fixture_check(name, &format!("fixture_mark_{name}"), paths)
}

fn write_checks(s: &Sandbox, checks: &[(String, Value)]) {
    let map: serde_json::Map<String, Value> = checks.iter().cloned().collect();
    s.write(
        "bykit.json",
        &json!({ "checks": Value::Object(map) }).to_string(),
    );
}

fn ts_repo(checks: &[(String, Value)]) -> Sandbox {
    let s = Sandbox::new();
    write_checks(&s, checks);
    s.write(".gitignore", "ran-*\n");
    s.write(
        "src/core/math.ts",
        "export const add = (a: number, b: number) => a + b;\n",
    );
    s.write(
        "src/app/service.ts",
        "import { add } from '../core/math';\nexport const total = (x: number) => add(x, 1);\n",
    );
    s.write(
        "tests/service.test.ts",
        "import { total } from '../src/app/service';\nconsole.log(total(2));\n",
    );
    s.write("docs/guide.md", "# guide\n");
    s.init_git();
    s
}

#[test]
fn affected_extends_changed_to_transitive_dependents_and_tests() {
    let checks = vec![
        mark_check("core", Some(&["src/core/**"])),
        mark_check("app", Some(&["src/app/**"])),
        mark_check("test", Some(&["tests/**"])),
        mark_check("docs", Some(&["docs/**"])),
    ];
    let s = ts_repo(&checks);
    s.write(
        "src/core/math.ts",
        "export const add = (a: number, b: number) => a + b + 0;\n",
    );

    // `--changed` keeps its exact direct-path behavior (runs only `core`).
    let (code, changed_out) = s.run(&["check", "--changed", "--keep-going"]);
    assert_eq!(code, 0, "{changed_out}");
    assert!(
        changed_out.starts_with("changed: 1 file\n"),
        "{changed_out}"
    );
    assert!(s.ran("core") && !s.ran("app") && !s.ran("test") && !s.ran("docs"));

    // `--affected` covers transitive dependent `src/app/service.ts` and `tests/service.test.ts`.
    s.clear_markers();
    let (code, affected_out) = s.run(&["check", "--affected", "--keep-going"]);
    assert_eq!(code, 0, "{affected_out}");
    assert!(
        affected_out.starts_with("changed: 1 file · affected: 3 files (+2 dependents/tests)\n"),
        "{affected_out}"
    );
    assert!(
        affected_out.contains("docs: skipped (no affected file matches its paths)"),
        "{affected_out}"
    );
    assert!(s.ran("core") && s.ran("app") && s.ran("test") && !s.ran("docs"));
}

#[test]
fn affected_covers_rust_crate_integration_tests_and_go_whitebox_tests() {
    // Rust crate integration test via `use demo_pkg::auth::ok;`
    let rust_s = Sandbox::new();
    write_checks(
        &rust_s,
        &[
            mark_check("unit", Some(&["src/**"])),
            mark_check("integration", Some(&["tests/**"])),
            mark_check("docs", Some(&["docs/**"])),
        ],
    );
    rust_s.write(".gitignore", "ran-*\n");
    rust_s.write(
        "Cargo.toml",
        "[package]\nname = \"demo-pkg\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    rust_s.write("src/lib.rs", "pub mod auth;\n");
    rust_s.write("src/auth.rs", "pub fn ok() -> bool { true }\n");
    rust_s.write("tests/auth_int.rs", "use demo_pkg::auth::ok;\n");
    rust_s.write("docs/guide.md", "# docs\n");
    rust_s.init_git();

    rust_s.write("src/auth.rs", "pub fn ok() -> bool { !false }\n");
    let (code, text) = rust_s.run(&["check", "--affected", "--keep-going"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        rust_s.ran("unit") && rust_s.ran("integration") && !rust_s.ran("docs"),
        "{text}"
    );

    // Go whitebox test (`pkg/calc_test.go` in same package, no `import`)
    let go_s = Sandbox::new();
    write_checks(
        &go_s,
        &[
            mark_check("test", Some(&["**/*_test.go"])),
            mark_check("docs", Some(&["docs/**"])),
        ],
    );
    go_s.write(".gitignore", "ran-*\n");
    go_s.write("go.mod", "module example.org/demo\n");
    go_s.write(
        "pkg/calc.go",
        "package pkg\nfunc Add(a, b int) int { return a + b }\n",
    );
    go_s.write("pkg/calc_test.go", "package pkg\nfunc TestAdd() {}\n");
    go_s.write("docs/guide.md", "# docs\n");
    go_s.init_git();

    go_s.write(
        "pkg/calc.go",
        "package pkg\nfunc Add(a, b int) int { return b + a }\n",
    );
    let (code, text) = go_s.run(&["check", "--affected", "--keep-going"]);
    assert_eq!(code, 0, "{text}");
    assert!(go_s.ran("test") && !go_s.ran("docs"), "{text}");
}

#[test]
fn affected_doc_only_change_skips_code_checks() {
    let checks = vec![
        mark_check("core", Some(&["src/core/**"])),
        mark_check("app", Some(&["src/app/**"])),
        mark_check("test", Some(&["tests/**"])),
        mark_check("docs", Some(&["docs/**"])),
    ];
    let s = ts_repo(&checks);
    s.write("docs/guide.md", "# updated guide\n");

    let (code, text) = s.run(&["check", "--affected", "--keep-going"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.starts_with("changed: 1 file · affected: 1 file\n"),
        "{text}"
    );
    assert!(s.ran("docs") && !s.ran("core") && !s.ran("app") && !s.ran("test"));
}

#[test]
fn affected_includes_pathless_checks_when_files_changed_while_changed_skips_them() {
    let checks = vec![
        mark_check("core", Some(&["src/core/**"])),
        mark_check("docs", Some(&["docs/**"])),
        mark_check("full", None),
    ];
    let s = ts_repo(&checks);
    s.write(
        "src/core/math.ts",
        "export const add = (a: number, b: number) => a + b + 1;\n",
    );

    // `--changed` skips `full` with `no paths set`.
    let (code, changed_out) = s.run(&["check", "--changed", "--keep-going"]);
    assert_eq!(code, 0, "{changed_out}");
    assert!(
        changed_out.contains("full: skipped (no paths set)"),
        "{changed_out}"
    );
    assert!(s.ran("core") && !s.ran("full") && !s.ran("docs"));

    // `--affected` runs `full` safely instead of silently skipping an unconfigured check.
    s.clear_markers();
    let (code, affected_out) = s.run(&["check", "--affected", "--keep-going"]);
    assert_eq!(code, 0, "{affected_out}");
    assert!(
        s.ran("core") && s.ran("full") && !s.ran("docs"),
        "{affected_out}"
    );
}

#[test]
fn affected_falls_back_safely_for_deleted_paths_manifests_and_unsupported_types() {
    let checks = vec![
        mark_check("core", Some(&["src/core/**"])),
        mark_check("docs", Some(&["docs/**"])),
    ];

    // 1. Deleted path -> safe fallback runs all candidate checks.
    let s = ts_repo(&checks);
    s.remove("src/core/math.ts");
    let (code, text) = s.run(&["check", "--affected", "--keep-going"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains(
            "affected: uncertain (deleted or missing path: src/core/math.ts; running all checks)"
        ),
        "{text}"
    );
    assert!(s.ran("core") && s.ran("docs"), "{text}");

    // 2. Project/config manifest change -> safe fallback runs all candidate checks.
    let s = ts_repo(&checks);
    s.write("package.json", "{ \"name\": \"demo\" }\n");
    let (code, text) = s.run(&["check", "--affected", "--keep-going"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("project/config file changed: package.json"),
        "{text}"
    );
    assert!(s.ran("core") && s.ran("docs"), "{text}");

    // 3. Unsupported code file type -> safe fallback runs all candidate checks.
    let s = ts_repo(&checks);
    s.write("src/helper.rb", "def hi; end\n");
    let (code, text) = s.run(&["check", "--affected", "--keep-going"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("unsupported file type for dependency graph: src/helper.rb"),
        "{text}"
    );
    assert!(s.ran("core") && s.ran("docs"), "{text}");
}

#[test]
fn affected_clean_tree_runs_nothing_when_paths_configured_and_runs_all_when_none_configured() {
    let s = ts_repo(&[
        mark_check("core", Some(&["src/core/**"])),
        mark_check("full", None),
    ]);
    let (code, text) = s.run(&["check", "--affected"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("checks: none to run"), "{text}");
    assert!(!s.ran("core") && !s.ran("full"));

    let unconfigured = ts_repo(&[mark_check("full", None)]);
    let (code, text) = unconfigured.run(&["check", "--affected"]);
    assert_eq!(code, 0, "{text}");
    assert!(unconfigured.ran("full"), "{text}");
}

#[test]
fn affected_preserves_argument_errors_keep_going_exit_codes_json_and_git_requirement() {
    let checks = vec![
        fixture_check("fail", "fixture_fail_three", Some(&["src/core/**"])),
        mark_check("app", Some(&["src/app/**"])),
        mark_check("docs", Some(&["docs/**"])),
    ];
    let s = ts_repo(&checks);

    // --changed conflicts with --affected.
    let (code, text) = s.run(&["check", "--changed", "--affected"]);
    assert_eq!(code, 2, "{text}");

    // Unknown and repeated check names exit 2 before running anything.
    let (code, text) = s.run(&["check", "--affected", "nope"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("unknown check: nope"), "{text}");

    let (code, text) = s.run(&["check", "--affected", "app", "app"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("check given twice: app"), "{text}");
    assert!(!s.ran("fail") && !s.ran("app"));

    // Modify src/core/math.ts so both `fail` and `app` are affected.
    s.write(
        "src/core/math.ts",
        "export const add = (a: number, b: number) => a + b + 2;\n",
    );

    // Without --keep-going, stops after `fail` (alphabetically before `app`? `app` < `fail`, so name order: `fail app`).
    let (code, text) = s.run(&["check", "--affected", "fail", "app"]);
    assert_eq!(code, 3, "{text}");
    assert!(s.ran("fail") && !s.ran("app"), "{text}");

    // With --keep-going, runs both `fail` and `app` and keeps exit code 3.
    s.clear_markers();
    let (code, text) = s.run(&["check", "--affected", "--keep-going", "fail", "app"]);
    assert_eq!(code, 3, "{text}");
    assert!(s.ran("fail") && s.ran("app"), "{text}");

    // --json returns valid JSON envelope.
    s.clear_markers();
    let (code, text) = s.run(&["check", "--affected", "--json", "app"]);
    assert_eq!(code, 0, "{text}");
    let parsed: Value = serde_json::from_str(&text).unwrap();
    assert!(
        parsed["output"].as_str().unwrap().contains("app: exit 0"),
        "{parsed}"
    );

    // Outside git fails clearly with `check --affected needs git`.
    let no_git = Sandbox::new();
    write_checks(&no_git, &[mark_check("app", Some(&["src/**"]))]);
    let (code, text) = no_git.run(&["check", "--affected"]);
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("check --affected needs git"), "{text}");
}
