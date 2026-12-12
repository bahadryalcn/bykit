//! Integration tests for `bykit context 'task description' [PATH ...]`.

use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::Value;
use std::fs;
use tempfile::{tempdir, TempDir};

struct Sandbox {
    root: TempDir,
    home: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
        }
    }

    fn write(&self, path: &str, bytes: impl AsRef<[u8]>) {
        let full = self.root.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, bytes).unwrap();
    }

    fn mkdir(&self, path: &str) {
        fs::create_dir_all(self.root.path().join(path)).unwrap();
    }

    fn run(&self, args: &[&str]) -> (i32, String, String) {
        let output = cargo_bin_cmd!("bykit")
            .current_dir(self.root.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .env("USERPROFILE", self.home.path())
            .env("BYKIT_STATS", "off")
            .env_remove("BYKIT_SCAN_DEADLINE_MS")
            .args(args)
            .output()
            .unwrap();
        (
            output.status.code().unwrap(),
            String::from_utf8(output.stdout).unwrap(),
            String::from_utf8(output.stderr).unwrap(),
        )
    }

    fn ok(&self, args: &[&str]) -> String {
        let (code, stdout, stderr) = self.run(args);
        assert_eq!(
            code, 0,
            "expected exit 0\nstdout:\n{stdout}\nstderr:\n{stderr}"
        );
        stdout
    }
}

#[test]
fn ranks_camel_case_declaration_above_usage_above_comment_and_is_deterministic() {
    let s = Sandbox::new();
    s.write(
        "src/parser.ts",
        "import { Token } from './tokens';\n\nexport function parseCommand(input: string): Token {\n  return { kind: 'cmd', raw: input.trim() };\n}\n",
    );
    s.write(
        "src/tokens.ts",
        "export interface Token {\n  kind: string;\n  raw: string;\n}\n",
    );
    s.write(
        "src/cli.ts",
        "import { parseCommand } from './parser';\n\nexport function runCli(line: string) {\n  const tok = parseCommand(line);\n  return tok.raw;\n}\n",
    );
    s.write(
        "src/notes.ts",
        "// Remember to check parseCommand later\n// Also see command handling notes\nexport const note = 1;\n",
    );
    s.write(
        "src/unrelated.ts",
        "export function renderFooter() {\n  return 'ok';\n}\n",
    );

    let first = s.ok(&["context", "fix parseCommand handling", "src"]);
    let second = s.ok(&["context", "fix parseCommand handling", "src"]);
    assert_eq!(first, second, "context output must be deterministic");

    let parser_pos = first.find("src/parser.ts").expect("parser.ts should match");
    let cli_pos = first.find("src/cli.ts").expect("cli.ts should match");
    let notes_pos = first.find("src/notes.ts").expect("notes.ts should match");
    assert!(
        parser_pos < cli_pos,
        "declaration should rank above usage:\n{first}"
    );
    assert!(
        cli_pos < notes_pos,
        "code usage should rank above comment-only mention:\n{first}"
    );
    assert!(
        !first.contains("src/unrelated.ts"),
        "unrelated file must not appear:\n{first}"
    );
    assert!(
        first.contains("src/parser.ts:3-5"),
        "expected file:line snippet header:\n{first}"
    );
    assert!(
        first.contains("imports: src/tokens.ts"),
        "expected discovered local import:\n{first}"
    );
    assert!(
        first.contains("imported by: src/cli.ts"),
        "expected discovered local importer:\n{first}"
    );

    // `--no-deps` omits dependency lines cleanly.
    let no_deps = s.ok(&["context", "fix parseCommand handling", "src", "--no-deps"]);
    assert!(!no_deps.contains("imports:"), "{no_deps}");
    assert!(!no_deps.contains("imported by:"), "{no_deps}");
}

#[test]
fn path_match_and_subtoken_camel_case_ranking_prefer_implementation_over_tests() {
    let s = Sandbox::new();
    s.write(
        "src/auth/token.rs",
        "pub fn verifyAuthToken(raw: &str) -> bool {\n    !raw.is_empty()\n}\n",
    );
    s.write(
        "tests/auth_test.rs",
        "#[test]\nfn checks_token() {\n    let ok = verifyAuthToken(\"abc\");\n    assert!(ok);\n}\n",
    );
    s.write(
        "src/misc.rs",
        "pub fn helper() -> &'static str {\n    \"token\"\n}\n",
    );

    let out = s.ok(&["context", "auth token verification"]);
    let impl_pos = out.find("src/auth/token.rs").expect("impl file expected");
    let test_pos = out.find("tests/auth_test.rs").expect("test file expected");
    let misc_pos = out.find("src/misc.rs").expect("misc file expected");
    assert!(
        impl_pos < test_pos,
        "implementation should rank above test file when task does not ask for tests:\n{out}"
    );
    assert!(
        impl_pos < misc_pos,
        "path + camelCase decl match should rank above single-word usage:\n{out}"
    );
}

#[test]
fn does_not_invent_missing_or_out_of_scope_dependencies() {
    let s = Sandbox::new();
    s.write(".gitignore", "src/ignored_dep.ts\n");
    s.write("src/ignored_dep.ts", "export const secret = 1;\n");
    s.write("outside/helper.ts", "export const ext = 2;\n");
    s.write(
        "src/app.ts",
        "import { secret } from './ignored_dep';\nimport { missing } from './does_not_exist';\nimport { ext } from '../outside/helper';\nexport function bootApp() {\n  return [secret, missing, ext];\n}\n",
    );

    let out = s.ok(&["context", "bootApp", "src"]);
    assert!(out.contains("src/app.ts"), "{out}");
    assert!(
        !out.contains("ignored_dep"),
        "gitignored dependency must not be linked:\n{out}"
    );
    assert!(
        !out.contains("does_not_exist"),
        "nonexistent dependency must not be invented:\n{out}"
    );
    assert!(
        !out.contains("outside/helper.ts"),
        "out-of-scope dependency must not be linked:\n{out}"
    );
    assert!(
        !out.contains("imports:"),
        "no imports section should appear when no in-scope local imports exist:\n{out}"
    );
}

#[test]
fn honors_gitignore_binary_files_scope_and_explicit_selection() {
    let s = Sandbox::new();
    s.write(".gitignore", "ignored_dir/\n*.ignored.rs\n");
    s.write(
        "ignored_dir/secret.rs",
        "pub fn cacheKey() -> &'static str { \"secret\" }\n",
    );
    s.write(
        "src/skip.ignored.rs",
        "pub fn cacheKey() -> &'static str { \"ignored\" }\n",
    );
    s.write("src/blob.bin", b"\x00\x01\x02cacheKey\x00binary\xff");
    s.write(
        "src/keep.rs",
        "pub fn cacheKey(id: u64) -> String {\n    format!(\"k:{id}\")\n}\n",
    );
    s.write("other/elsewhere.rs", "pub fn cacheKey() -> usize { 42 }\n");

    // Scoped directory walk honors .gitignore and skips binary files and other directories.
    let scoped = s.ok(&["context", "cacheKey", "src"]);
    assert!(scoped.contains("src/keep.rs"), "{scoped}");
    assert!(!scoped.contains("ignored_dir"), "{scoped}");
    assert!(!scoped.contains("skip.ignored.rs"), "{scoped}");
    assert!(!scoped.contains("blob.bin"), "{scoped}");
    assert!(!scoped.contains("other/elsewhere.rs"), "{scoped}");

    // Explicit file selection inspects the explicitly requested file directly.
    let explicit = s.ok(&["context", "cacheKey", "other/elsewhere.rs"]);
    assert!(explicit.contains("other/elsewhere.rs"), "{explicit}");
    assert!(!explicit.contains("src/keep.rs"), "{explicit}");

    // Missing explicit path fails with exit code 2.
    let (code, _, stderr) = s.run(&["context", "cacheKey", "no_such_dir"]);
    assert_eq!(code, 2, "{stderr}");
}

#[test]
fn handles_empty_paths_and_unknown_terms_cleanly() {
    let s = Sandbox::new();
    s.mkdir("empty_dir");
    s.write("src/a.rs", "pub fn alpha() -> i32 { 1 }\n");

    // Empty directory: exit 0, clear empty output.
    let empty_out = s.ok(&["context", "alpha", "empty_dir"]);
    assert!(empty_out.contains("no relevant context"), "{empty_out}");

    // Unknown term: exit 0, clear empty output and valid JSON with total 0.
    let unknown_plain = s.ok(&["context", "xyzzyNonExistentSymbol999"]);
    assert!(
        unknown_plain.contains("no relevant context"),
        "{unknown_plain}"
    );
    let unknown_json = s.ok(&["context", "xyzzyNonExistentSymbol999", "--json", "--tokens"]);
    let parsed: Value = serde_json::from_str(&unknown_json).unwrap();
    assert_eq!(parsed["total"], 0);
    assert_eq!(parsed["files"], serde_json::json!([]));
    assert_eq!(parsed["tokenEstimate"]["approximate"], true);

    // Empty/whitespace task description is rejected with exit code 2.
    let (code, _, stderr) = s.run(&["context", "   "]);
    assert_eq!(code, 2, "{stderr}");

    // Unknown long query with tiny `--max-tokens` must not echo the unbounded query.
    let huge_query = "xyzzyUnknownToken ".repeat(80);
    let bounded_empty = s.ok(&["context", &huge_query, "--max-tokens", "8", "--json"]);
    let ev: Value = serde_json::from_str(&bounded_empty).unwrap();
    assert_eq!(ev["total"], 0);
    assert_eq!(ev["tokenEstimate"]["maxTokens"], 8);
    assert!(
        ev["tokenEstimate"]["approxTokens"].as_u64().unwrap() <= 8,
        "no-match output exceeded --max-tokens: {ev}"
    );
    assert!(
        ev["output"].as_str().unwrap().len() < 120,
        "no-match output echoed unbounded query: {ev}"
    );
}

#[test]
fn tiny_budgets_paging_all_and_json_conventions() {
    let s = Sandbox::new();
    for i in 0..12 {
        s.write(
            &format!("src/mod_{i:02}.rs"),
            format!(
                "/// Handles quota check {i}.\npub fn checkQuota{i}(limit: usize) -> bool {{\n    limit > {i}\n}}\n"
            ),
        );
    }

    // Tiny plain budget paginates cleanly and never panics.
    let tiny = s.ok(&["context", "checkQuota limit", "src", "--budget", "140"]);
    assert!(tiny.contains("page 1/"), "{tiny}");
    assert!(tiny.contains("next: --page 2"), "{tiny}");

    // Tiny JSON budget strictly respects `--budget` and supports `--page 2`.
    let paged_json = s.ok(&[
        "context",
        "checkQuota limit",
        "src",
        "--json",
        "--budget",
        "180",
        "--page",
        "2",
    ]);
    assert!(
        paged_json.trim_end().chars().count() < 180,
        "JSON page exceeded budget ({}): {paged_json}",
        paged_json.trim_end().chars().count()
    );
    let v: Value = serde_json::from_str(&paged_json).unwrap();
    assert_eq!(v["page"], 2);
    assert!(v["pages"].as_u64().unwrap() >= 2);
    assert_eq!(v["total"], 12);

    // `--all --json` returns everything on page "all" with structured `files`.
    let all_json = s.ok(&["context", "checkQuota limit", "src", "--all", "--json"]);
    let all_v: Value = serde_json::from_str(&all_json).unwrap();
    assert_eq!(all_v["page"], "all");
    assert_eq!(all_v["pages"], 1);
    assert_eq!(all_v["total"], 12);
    assert_eq!(all_v["files"].as_array().unwrap().len(), 12);
}

#[test]
fn bounded_token_estimate_option_is_approximate_and_enforced() {
    let s = Sandbox::new();
    for i in 0..10 {
        s.write(
            &format!("src/worker_{i:02}.rs"),
            format!(
                "pub fn dispatchJob{i}(payload: &str) -> usize {{\n    payload.len() + {i}\n}}\n"
            ),
        );
    }

    // `--tokens` reports an approximate token estimate in both plain and JSON output.
    let with_tokens = s.ok(&["context", "dispatchJob payload", "src", "--tokens"]);
    assert!(
        with_tokens.contains("est. tokens (approx)"),
        "{with_tokens}"
    );
    let with_tokens_json = s.ok(&[
        "context",
        "dispatchJob payload",
        "src",
        "--tokens",
        "--json",
    ]);
    let tv: Value = serde_json::from_str(&with_tokens_json).unwrap();
    assert_eq!(tv["tokenEstimate"]["approximate"], true);
    assert!(tv["tokenEstimate"]["approxTokens"].as_u64().unwrap() > 0);

    // Tight `--max-tokens` bounds the context and reports maxTokens.
    let bounded_json = s.ok(&[
        "context",
        "dispatchJob payload",
        "src",
        "--max-tokens",
        "25",
        "--json",
    ]);
    let bv: Value = serde_json::from_str(&bounded_json).unwrap();
    assert_eq!(bv["tokenEstimate"]["approximate"], true);
    assert_eq!(bv["tokenEstimate"]["maxTokens"], 25);
    assert!(
        bv["tokenEstimate"]["approxTokens"].as_u64().unwrap() <= 25,
        "approxTokens exceeded --max-tokens: {bv}"
    );

    // Very tiny `--max-tokens` still succeeds cleanly without panicking.
    let tiny_tok = s.ok(&["context", "dispatchJob payload", "src", "--max-tokens", "6"]);
    assert!(tiny_tok.contains("/6 est. tokens (approx)"), "{tiny_tok}");

    // Out-of-bounds `--max-tokens` and `--max-tokens` + `--all` fail with exit code 2.
    assert_eq!(s.run(&["context", "dispatchJob", "--max-tokens", "0"]).0, 2);
    assert_eq!(
        s.run(&["context", "dispatchJob", "--max-tokens", "100001"])
            .0,
        2
    );
    assert_eq!(
        s.run(&["context", "dispatchJob", "--max-tokens", "50", "--all"])
            .0,
        2
    );
}

#[test]
fn unicode_paths_identifiers_and_case_folding_work_without_panics() {
    let s = Sandbox::new();
    s.write(
        "src/café_überprüfen.rs",
        "/// İİİ Turkish dotted I stress test\npub fn überprüfen(café: &str) -> bool {\n    let ユーザー設定 = café;\n    !ユーザー設定.is_empty()\n}\n",
    );
    s.write(
        "src/модуль.py",
        "def авторизация(токен):\n    return bool(токен)\n",
    );

    // Case-insensitive non-ASCII query (`ÜBERPRÜFEN` matching `überprüfen`) + CJK.
    let out = s.ok(&["context", "ÜBERPRÜFEN ユーザー設定", "src", "--tokens"]);
    assert!(out.contains("src/café_überprüfen.rs"), "{out}");
    assert!(out.contains("überprüfen"), "{out}");
    assert!(out.contains("ユーザー設定"), "{out}");

    // Cyrillic query + JSON encoding + tight budget clips safely on UTF-8 char boundaries.
    let ru_json = s.ok(&[
        "context",
        "АВТОРИЗАЦИЯ токен",
        "src",
        "--json",
        "--budget",
        "200",
    ]);
    let v: Value = serde_json::from_str(&ru_json).unwrap();
    assert!(
        v["output"].as_str().unwrap().contains("модуль.py")
            || v["output"].as_str().unwrap().contains("авторизация"),
        "{ru_json}"
    );
}

#[test]
fn deadline_stops_scan_and_skips_full_importer_rescan() {
    let s = Sandbox::new();
    // Create >64 files so batch 0 (000..063) completes and batch 1+ stops on a 0ms deadline.
    s.write(
        "src/f000.ts",
        "export function targetSymbol() {\n  return 1;\n}\n",
    );
    for i in 1..90 {
        let content = if i >= 70 {
            "import { targetSymbol } from './f000';\nexport const v = targetSymbol();\n"
        } else {
            "export const filler = 1;\n"
        };
        s.write(&format!("src/f{i:03}.ts"), content);
    }

    let output = cargo_bin_cmd!("bykit")
        .current_dir(s.root.path())
        .env("APPDATA", s.home.path())
        .env("LOCALAPPDATA", s.home.path())
        .env("XDG_CONFIG_HOME", s.home.path())
        .env("XDG_STATE_HOME", s.home.path())
        .env("HOME", s.home.path())
        .env("USERPROFILE", s.home.path())
        .env("BYKIT_STATS", "off")
        .env("BYKIT_SCAN_DEADLINE_MS", "0")
        .args(["context", "targetSymbol", "src", "--json"])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let v: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["partial"], true, "{stdout}");
    assert_eq!(v["total"], 1, "{stdout}");
    // Because the scan stopped early at the deadline, f070..f089 are NOT rescanned as importers.
    let files = v["files"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    assert!(
        files[0].get("importedBy").is_none(),
        "partial scan should not rescan remaining files for importers: {stdout}"
    );
}

#[test]
fn exact_declaration_survives_small_max_tokens_even_after_neighbor_with_similar_subtokens() {
    let s = Sandbox::new();
    // Neighbor `actions_from_file` appears BEFORE the exact declaration `actions_from_flow`
    // and repeats `--flow` subtokens plus a call to `actions_from_flow`.
    s.write(
        "src/page/flow.rs",
        "pub(crate) fn actions_from_file(path: &str) -> Result<Vec<String>, String> {\n\
         \x20   let raw = std::fs::read_to_string(path).map_err(|_| \"--flow: read error\".to_string())?;\n\
         \x20   if raw.len() > 1024 {\n\
         \x20       return Err(\"--flow: file exceeds 1 MiB\".into());\n\
         \x20   }\n\
         \x20   if raw.is_empty() {\n\
         \x20       return Err(\"--flow: empty array\".into());\n\
         \x20   }\n\
         \x20   actions_from_flow(&raw)\n\
         }\n\
         \n\
         pub(crate) fn actions_from_flow(value: &str) -> Result<Vec<String>, String> {\n\
         \x20   if value.trim().is_empty() {\n\
         \x20       return Err(\"--flow: expected steps\".into());\n\
         \x20   }\n\
         \x20   let mut out = Vec::new();\n\
         \x20   for step in value.lines() {\n\
         \x20       if step.is_empty() {\n\
         \x20           return Err(\"--flow: blank step\".into());\n\
         \x20       }\n\
         \x20       out.push(step.to_owned());\n\
         \x20   }\n\
         \x20   if out.is_empty() {\n\
         \x20       return Err(\"--flow: no actions\".into());\n\
         \x20   }\n\
         \x20   Ok(out)\n\
         }\n",
    );
    s.write(
        "src/page/mod.rs",
        "pub fn actions_from_args(args: &[String]) -> Vec<String> {\n\
         \x20   args.to_vec()\n\
         }\n\
         \n\
         // Filler lines separating actions_from_args from the exact re-export below.\n\
         pub fn spacer_one() {}\n\
         pub fn spacer_two() {}\n\
         pub fn spacer_three() {}\n\
         \n\
         pub(crate) use flow::{actions_from_file, actions_from_flow};\n",
    );
    s.write(
        "src/mcp/browser.rs",
        "pub fn run_flow(value: &str) -> Result<Vec<String>, String> {\n\
         \x20   crate::page::actions_from_flow(value)\n\
         }\n",
    );
    s.write(
        "src/mcp.rs",
        "// Note: steps are forwarded to page::actions_from_flow.\n\
         \n\
         pub const VERSION: u32 = 1;\n",
    );
    s.write(
        "src/page/tests.rs",
        "#[test]\n\
         fn errors_count_the_actions_before_them() {\n\
         \x20   let _ = actions_from_flow(\"click\");\n\
         \x20   let _ = actions_from_file(\"flow.json\");\n\
         }\n",
    );

    // 1. Tight and medium budgets: exact declaration `actions_from_flow` must survive even when
    // neighbor `actions_from_file` precedes it with similar subtokens.
    let tight = s.ok(&["context", "actions_from_flow", "src", "--max-tokens", "70"]);
    assert!(
        tight.contains("pub(crate) fn actions_from_flow("),
        "exact declaration must survive --max-tokens 70:\n{tight}"
    );
    assert!(
        tight.contains("src/page/flow.rs"),
        "file with exact declaration must appear:\n{tight}"
    );

    let medium = s.ok(&["context", "actions_from_flow", "src", "--max-tokens", "220"]);
    assert!(
        medium.contains("pub(crate) fn actions_from_flow("),
        "exact declaration must appear under --max-tokens 220:\n{medium}"
    );
    if let (Some(file_fn_pos), Some(flow_fn_pos)) = (
        medium.find("[actions_from_file]"),
        medium.find("[actions_from_flow]"),
    ) {
        assert!(
            file_fn_pos < flow_fn_pos,
            "when both snippets fit, source line order should be preserved:\n{medium}"
        );
    }

    // Tight budget on `src/page/mod.rs`: exact-ident line must not be displaced by earlier
    // subtoken-only `actions_from_args`.
    let mod_tight = s.ok(&[
        "context",
        "actions_from_flow",
        "src/page/mod.rs",
        "--max-tokens",
        "55",
    ]);
    assert!(
        mod_tight.contains("use flow::{actions_from_file, actions_from_flow}"),
        "exact-ident line in mod.rs must beat earlier subtoken-only actions_from_args:\n{mod_tight}"
    );

    // 2. Cross-file ordering with `--all --no-deps`: compare actual file section headers
    // (never dependency lines) to verify exact decl > exact code usage > comment-only mention.
    let all = s.ok(&["context", "actions_from_flow", "src", "--all", "--no-deps"]);
    let section_line = |path: &str| -> usize {
        all.lines()
            .position(|line| line == path || line.starts_with(&format!("{path} (")))
            .unwrap_or_else(|| panic!("expected file section header for {path}:\n{all}"))
    };
    let flow_line = section_line("src/page/flow.rs");
    let browser_line = section_line("src/mcp/browser.rs");
    let mcp_line = section_line("src/mcp.rs");
    assert!(
        flow_line < browser_line,
        "exact declaration file must rank before usage file:\n{all}"
    );
    assert!(
        browser_line < mcp_line,
        "exact code usage must rank before comment-only mention:\n{all}"
    );
}
