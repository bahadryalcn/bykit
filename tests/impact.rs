//! Integration tests for `bykit impact <PATH> [SCOPE ...]` and `bykit impact --symbol NAME [PATH ...]`.

use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::Value;
use std::{fs, time::Duration};
use tempfile::{tempdir, TempDir};

struct Sandbox(TempDir);

impl Sandbox {
    fn new() -> Self {
        Self(tempdir().unwrap())
    }

    fn write(&self, rel: &str, contents: &str) {
        let path = self.0.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    fn cmd(&self) -> Command {
        let mut cmd = cargo_bin_cmd!("bykit");
        cmd.current_dir(self.0.path())
            .env("BYKIT_STATS", "off")
            .env("APPDATA", self.0.path())
            .env("LOCALAPPDATA", self.0.path())
            .env("XDG_STATE_HOME", self.0.path())
            .env("XDG_CONFIG_HOME", self.0.path())
            .env("HOME", self.0.path())
            .env("USERPROFILE", self.0.path())
            .timeout(Duration::from_secs(60));
        cmd
    }

    fn run(&self, args: &[&str]) -> (i32, String) {
        let out = self.cmd().args(args).output().unwrap();
        let code = out.status.code().unwrap();
        let stream = if code == 0 { out.stdout } else { out.stderr };
        (code, String::from_utf8(stream).unwrap())
    }

    fn ok(&self, args: &[&str]) -> String {
        let (code, text) = self.run(args);
        assert_eq!(code, 0, "expected exit 0 for {args:?}, got {code}:\n{text}");
        text
    }
}

#[test]
fn js_ts_transitive_dependents_tsconfig_aliases_and_imports() {
    let s = Sandbox::new();
    s.write(
        "tsconfig.json",
        r#"{
  "compilerOptions": {
    "baseUrl": ".",
    "paths": { "@/*": ["src/*"] }
  }
}"#,
    );
    s.write("src/tokens.ts", "export const SECRET = 'k';\n");
    s.write(
        "src/auth.ts",
        "import { SECRET } from './tokens';\nexport function verify(t: string) { return t === SECRET; }\n",
    );
    s.write(
        "src/middleware.ts",
        "import { verify } from '@/auth';\nexport const guard = (t: string) => verify(t);\n",
    );
    s.write(
        "src/app.ts",
        "import { guard } from './middleware';\nexport const run = () => guard('k');\n",
    );
    s.write(
        "tests/app.test.ts",
        "import { run } from '../src/app';\nconsole.log(run());\n",
    );
    s.write("src/unrelated.ts", "export const x = 1;\n");

    let out = s.ok(&["impact", "src/auth.ts", "--imports"]);
    assert!(out.contains("target: src/auth.ts (js/ts)"), "{out}");
    assert!(
        out.contains("direct dependents (1)\n  src/middleware.ts"),
        "{out}"
    );
    assert!(
        out.contains("src/app.ts (depth 2 via src/middleware.ts)"),
        "{out}"
    );
    assert!(
        out.contains("tests/app.test.ts (depth 3 via src/app.ts) [test]"),
        "{out}"
    );
    assert!(
        out.contains("likely tests (1)\n  tests/app.test.ts (import)"),
        "{out}"
    );
    assert!(out.contains("direct imports (1)\n  src/tokens.ts"), "{out}");
    assert!(!out.contains("src/unrelated.ts"), "{out}");
}

#[test]
fn rust_transitive_mod_use_crate_name_and_bin_tests() {
    let s = Sandbox::new();
    s.write(
        "Cargo.toml",
        "[package]\nname = \"demo-crate\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    s.write("src/lib.rs", "pub mod auth;\n");
    s.write(
        "src/main.rs",
        "mod auth;\nfn main() { let _ = auth::verify(); }\n",
    );
    s.write("src/auth.rs", "pub fn verify() -> bool { true }\n");
    s.write(
        "tests/auth_integration.rs",
        "use demo_crate::auth::verify;\n#[test] fn ok() { assert!(verify()); }\n",
    );
    s.write(
        "tests/cli_e2e.rs",
        "const BIN: &str = env!(\"CARGO_BIN_EXE_demo-crate\");\n",
    );
    s.write("src/other.rs", "pub fn unrelated() {}\n");

    let out = s.ok(&["impact", "src/auth.rs"]);
    assert!(out.contains("target: src/auth.rs (rust)"), "{out}");
    assert!(out.contains("src/lib.rs"), "{out}");
    assert!(out.contains("src/main.rs"), "{out}");
    assert!(out.contains("tests/auth_integration.rs"), "{out}");
    assert!(out.contains("tests/cli_e2e.rs"), "{out}");
    assert!(!out.contains("src/other.rs"), "{out}");
}

#[test]
fn python_go_whitebox_tests_and_c_includes() {
    let s = Sandbox::new();
    // Python src/ layout
    s.write("src/pkg/__init__.py", "");
    s.write("src/pkg/core.py", "def compute(x):\n    return x + 1\n");
    s.write(
        "src/pkg/service.py",
        "from pkg.core import compute\ndef handle(x):\n    return compute(x)\n",
    );
    s.write(
        "tests/test_service.py",
        "from pkg.service import handle\nassert handle(1) == 2\n",
    );
    let py = s.ok(&["impact", "src/pkg/core.py"]);
    assert!(py.contains("src/pkg/service.py"), "{py}");
    assert!(py.contains("tests/test_service.py"), "{py}");

    // Go package + whitebox _test.go (no import statement)
    s.write("go.mod", "module example.org/app\n");
    s.write(
        "pkg/calc.go",
        "package pkg\nfunc Add(a, b int) int { return a + b }\n",
    );
    s.write("pkg/calc_test.go", "package pkg\nfunc TestAdd() {}\n");
    s.write(
        "cmd/app/main.go",
        "package main\nimport \"example.org/app/pkg\"\nfunc main() { _ = pkg.Add(1, 2) }\n",
    );
    let go = s.ok(&["impact", "pkg/calc.go"]);
    assert!(go.contains("cmd/app/main.go"), "{go}");
    assert!(go.contains("pkg/calc_test.go (same package)"), "{go}");

    // C/C++ #include chain
    s.write("include/math.h", "int add(int a, int b);\n");
    s.write("src/calc.h", "#include \"math.h\"\n");
    s.write(
        "src/main.c",
        "#include \"calc.h\"\nint main(void) { return 0; }\n",
    );
    let c = s.ok(&["impact", "include/math.h"]);
    assert!(c.contains("src/calc.h"), "{c}");
    assert!(c.contains("src/main.c (depth 2 via src/calc.h)"), "{c}");
}

#[test]
fn cycles_and_diamonds_are_cycle_safe_and_deterministic() {
    let s = Sandbox::new();
    s.write(
        "src/a.ts",
        "import { c } from './c';\nexport const a = c;\n",
    );
    s.write(
        "src/b.ts",
        "import { a } from './a';\nexport const b = a;\n",
    );
    s.write(
        "src/c.ts",
        "import { b } from './b';\nexport const c = b;\n",
    );
    s.write(
        "src/d.ts",
        "import { b } from './b';\nimport { c } from './c';\nexport const d = b + c;\n",
    );

    let first = s.ok(&["impact", "src/a.ts"]);
    let second = s.ok(&["impact", "src/a.ts"]);
    assert_eq!(first, second, "output must be deterministic across runs");
    assert!(first.contains("src/b.ts"), "{first}");
    assert!(first.contains("src/c.ts (depth 2 via src/b.ts)"), "{first}");
    assert!(first.contains("src/d.ts (depth 2 via src/b.ts)"), "{first}");
    assert!(first.contains("cycle-safe"), "{first}");
    assert_eq!(first.matches("src/d.ts").count(), 1, "{first}");
}

#[test]
fn obeys_gitignore_globs_depth_limit_max_files_and_budgets() {
    let s = Sandbox::new();
    s.write(".gitignore", "src/ignored.ts\n");
    s.write("src/a.ts", "export const a = 1;\n");
    s.write(
        "src/b1.ts",
        "import { a } from './a';\nexport const b1 = a;\n",
    );
    s.write(
        "src/b2.ts",
        "import { a } from './a';\nexport const b2 = a;\n",
    );
    s.write(
        "src/c.ts",
        "import { b1 } from './b1';\nexport const c = b1;\n",
    );
    s.write("src/ignored.ts", "import { a } from './a';\n");
    s.write("tests/c.test.ts", "import { c } from '../src/c';\n");

    let normal = s.ok(&["impact", "src/a.ts"]);
    assert!(!normal.contains("src/ignored.ts"), "{normal}");
    assert!(normal.contains("tests/c.test.ts"), "{normal}");

    let no_tests = s.ok(&["impact", "src/a.ts", "--glob", "!tests/**"]);
    assert!(!no_tests.contains("tests/c.test.ts"), "{no_tests}");

    let shallow = s.ok(&["impact", "src/a.ts", "--depth", "1"]);
    assert!(shallow.contains("src/b1.ts"), "{shallow}");
    assert!(!shallow.contains("src/c.ts"), "{shallow}");
    assert!(shallow.contains("capped at --depth 1"), "{shallow}");

    let capped = s.ok(&["impact", "src/a.ts", "--max-files", "1"]);
    assert!(capped.contains("omitted by --max-files 1"), "{capped}");

    let paged = s.ok(&["impact", "src/a.ts", "--budget", "140"]);
    assert!(paged.trim_end().chars().count() <= 140, "{paged}");
}

#[test]
fn directory_target_and_input_errors() {
    let s = Sandbox::new();
    s.write("src/core/a.ts", "export const a = 1;\n");
    s.write("src/core/b.ts", "export const b = 2;\n");
    s.write("src/app.ts", "import { a } from './core/a';\n");
    s.write("README.md", "# docs\n");

    let dir_out = s.ok(&["impact", "src/core"]);
    assert!(dir_out.contains("src/app.ts"), "{dir_out}");

    let (code, err) = s.run(&["impact"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("target PATH or --symbol"), "{err}");

    let (code, err) = s.run(&["impact", "does/not/exist.ts"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("path does not exist"), "{err}");

    let (code, err) = s.run(&["impact", "README.md"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("unsupported source type"), "{err}");

    let (code, err) = s.run(&["impact", "src/core/a.ts", "--depth", "0"]);
    assert_eq!(code, 2, "{err}");
}

#[test]
fn symbol_mode_reports_declarations_likely_call_sites_other_refs_and_dependents() {
    let s = Sandbox::new();
    s.write(
        "src/parser.ts",
        "export function parseCommand(raw: string): string {\n  return raw.trim();\n}\n",
    );
    s.write(
        "src/cli.ts",
        "import { parseCommand } from './parser';\n// parseCommand('commented')\nconst label = \"parseCommand('in-string')\";\nexport function runCli(line: string) {\n  return parseCommand(line) + label;\n}\n",
    );
    s.write(
        "src/pipe.ts",
        "import { parseCommand } from './parser';\nexport const cleanAll = (xs: string[]) => xs.map(parseCommand);\n",
    );
    s.write(
        "src/app.ts",
        "import { runCli } from './cli';\nexport const main = () => runCli('hi');\n",
    );
    s.write(
        "tests/cli.test.ts",
        "import { parseCommand } from '../src/parser';\nconst out = parseCommand('ok');\n",
    );

    let out = s.ok(&["impact", "--symbol", "parseCommand"]);
    assert!(out.contains("declarations (1)"), "{out}");
    assert!(out.contains("src/parser.ts:1"), "{out}");
    assert!(out.contains("likely call sites (2 in 2 files)"), "{out}");
    assert!(out.contains("5: return parseCommand(line)"), "{out}");
    assert!(out.contains("2: const out = parseCommand('ok');"), "{out}");
    assert!(!out.contains("commented"), "{out}");
    assert!(!out.contains("in-string"), "{out}");
    assert!(out.contains("other references (4 in 3 files)"), "{out}");
    assert!(out.contains("xs.map(parseCommand)"), "{out}");
    assert!(out.contains("declaring-file dependents (4)"), "{out}");
    assert!(out.contains("src/app.ts (depth 2 via src/cli.ts)"), "{out}");
    assert!(out.contains("tests/cli.test.ts (import)"), "{out}");

    // Empty symbol name is rejected.
    let (code, err) = s.run(&["impact", "--symbol", ""]);
    assert_eq!(code, 2, "{err}");
}

#[test]
fn json_output_for_path_and_symbol_modes_is_structured_and_budget_safe() {
    let s = Sandbox::new();
    s.write(
        "src/a.ts",
        "export function greet(n: string) { return n; }\n",
    );
    s.write(
        "src/b.ts",
        "import { greet } from './a';\nexport const hi = () => greet('w');\n",
    );
    s.write("tests/b.test.ts", "import { hi } from '../src/b';\nhi();\n");

    let path_json: Value =
        serde_json::from_str(&s.ok(&["impact", "src/a.ts", "--json", "--all"])).unwrap();
    assert_eq!(path_json["mode"], "path");
    assert_eq!(path_json["conservative"], true);
    assert_eq!(path_json["directDependents"][0]["path"], "src/b.ts");
    assert_eq!(
        path_json["transitiveDependents"][0]["path"],
        "tests/b.test.ts"
    );
    assert_eq!(path_json["transitiveDependents"][0]["depth"], 2);
    assert_eq!(path_json["likelyTests"][0]["path"], "tests/b.test.ts");

    let sym_json: Value =
        serde_json::from_str(&s.ok(&["impact", "--symbol", "greet", "--json", "--all"])).unwrap();
    assert_eq!(sym_json["mode"], "symbol");
    assert_eq!(sym_json["heuristic"], true);
    assert_eq!(sym_json["declarations"][0]["path"], "src/a.ts");
    assert_eq!(sym_json["likelyCallSites"][0]["path"], "src/b.ts");
    assert_eq!(sym_json["otherReferences"][0]["path"], "src/b.ts");

    // Small budget still produces valid JSON within budget.
    let tiny = s.ok(&["impact", "src/a.ts", "--json", "--budget", "180"]);
    assert!(tiny.trim_end().chars().count() <= 180, "{tiny}");
    let parsed: Value = serde_json::from_str(&tiny).unwrap();
    assert!(parsed["output"].is_string(), "{parsed}");
}
