use assert_cmd::cargo::cargo_bin_cmd;
use libsqlite3_sys as ffi;
use serde_json::{json, Value};
use std::{
    ffi::CString,
    io::Write,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};
use tempfile::tempdir;

/// Deterministic PRNG (SplitMix64) so every stress test is 100% reproducible with zero extra deps.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn usize(&mut self, bound: usize) -> usize {
        (self.next_u64() as usize) % bound
    }

    fn choose<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.usize(items.len())]
    }
}

fn bykit(args: &[&str]) -> (i32, String) {
    let output = cargo_bin_cmd!("bykit")
        .env("BYKIT_STATS", "off")
        .timeout(Duration::from_secs(20))
        .args(args)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.code().unwrap_or(-1), text)
}

fn bykit_in(dir: &Path, args: &[&str], stdin_bytes: Option<&[u8]>) -> (i32, String, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_bykit"));
    cmd.current_dir(dir)
        .env("BYKIT_STATS", "off")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if stdin_bytes.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    let mut child = cmd.spawn().unwrap();
    if let Some(input) = stdin_bytes {
        let mut pipe = child.stdin.take().unwrap();
        let _ = pipe.write_all(input);
    }
    let output = child.wait_with_output().unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn run_hook(
    dir: &Path,
    agent: &str,
    stdin_bytes: &[u8],
    disable_env: Option<&str>,
) -> (i32, String, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_bykit"));
    cmd.current_dir(dir)
        .env("BYKIT_STATS", "off")
        .env_remove("BYKIT_DISABLE_HOOK")
        .args(["hook", agent])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(val) = disable_env {
        cmd.env("BYKIT_DISABLE_HOOK", val);
    }
    let mut child = cmd.spawn().unwrap();
    {
        let mut pipe = child.stdin.take().unwrap();
        let _ = pipe.write_all(stdin_bytes);
    }
    let output = child.wait_with_output().unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn create_sqlite(path: &Path, sql: &str) {
    let name = CString::new(path.to_string_lossy().as_bytes()).unwrap();
    let script = CString::new(sql).unwrap();
    let mut db = std::ptr::null_mut();
    // SAFETY: test-only fixture creation with valid NUL-terminated strings; handle closed below.
    unsafe {
        assert_eq!(ffi::sqlite3_open(name.as_ptr(), &mut db), ffi::SQLITE_OK);
        let code = ffi::sqlite3_exec(
            db,
            script.as_ptr(),
            None,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        ffi::sqlite3_close(db);
        assert_eq!(code, ffi::SQLITE_OK);
    }
}

#[test]
fn sql_read_only_invariant_rejects_all_adversarial_writes_and_preserves_db() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("invariant.db");
    create_sqlite(
        &db,
        "CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
         INSERT INTO items (id, name) VALUES (1, 'alpha'), (2, 'beta'), (3, 'gamma');
         CREATE INDEX idx_items_name ON items(name);
         CREATE VIEW v_items AS SELECT id, name FROM items;",
    );
    let db_str = db.to_str().unwrap();
    let initial_bytes = std::fs::read(&db).unwrap();
    let (code, initial_rows) = bykit(&["sql", db_str, "SELECT id, name FROM items ORDER BY id"]);
    assert_eq!(code, 0, "{initial_rows}");
    let (code, initial_schema) = bykit(&["sql", db_str, "--schema"]);
    assert_eq!(code, 0, "{initial_schema}");

    let adversarial_queries: &[&str] = &[
        // Direct DML
        "INSERT INTO items (id, name) VALUES (4, 'delta')",
        "INSERT OR IGNORE INTO items (id, name) VALUES (1, 'dup')",
        "INSERT OR REPLACE INTO items (id, name) VALUES (1, 'replaced')",
        "REPLACE INTO items (id, name) VALUES (1, 'replaced')",
        "UPDATE items SET name = 'pwned'",
        "UPDATE items SET name = 'pwned' WHERE id = 1",
        "DELETE FROM items",
        "DELETE FROM items WHERE id = 2",
        "DELETE FROM items WHERE 1 = 0",
        // Direct DDL
        "DROP TABLE items",
        "DROP TABLE IF EXISTS items",
        "DROP VIEW v_items",
        "DROP INDEX idx_items_name",
        "ALTER TABLE items ADD COLUMN extra TEXT",
        "ALTER TABLE items RENAME TO renamed_items",
        "ALTER TABLE items RENAME COLUMN name TO label",
        "CREATE TABLE evil (x INTEGER)",
        "CREATE TEMP TABLE temp_evil (x INTEGER)",
        "CREATE INDEX idx_evil ON items(id)",
        "CREATE VIEW v_evil AS SELECT 1",
        "CREATE TRIGGER tr_evil AFTER INSERT ON items BEGIN SELECT 1; END",
        // Maintenance / database attachment
        "VACUUM",
        "VACUUM INTO 'cloned.db'",
        "ATTACH DATABASE ':memory:' AS aux",
        "ATTACH DATABASE 'sidecar.db' AS aux",
        "DETACH DATABASE main",
        "REINDEX",
        "REINDEX items",
        "ANALYZE",
        // Mutating PRAGMAs
        "PRAGMA user_version = 1",
        "PRAGMA application_id = 42",
        "PRAGMA writable_schema = ON",
        "PRAGMA journal_mode = WAL",
        "PRAGMA auto_vacuum = FULL",
        "PRAGMA page_size = 8192",
        "PRAGMA wal_checkpoint(TRUNCATE)",
        "PRAGMA incremental_vacuum",
        // CTE-wrapped writes
        "WITH c AS (SELECT 10 AS id, 'cte' AS name) INSERT INTO items(id, name) SELECT id, name FROM c",
        "WITH c AS (SELECT id FROM items WHERE id = 1) UPDATE items SET name = 'cte' WHERE id IN (SELECT id FROM c)",
        "WITH c AS (SELECT id FROM items) DELETE FROM items WHERE id IN (SELECT id FROM c)",
        "WITH RECURSIVE r(n) AS (VALUES(20) UNION ALL SELECT n+1 FROM r WHERE n < 22) INSERT INTO items(id, name) SELECT n, 'rec' FROM r",
        // Multi-statement smuggling
        "SELECT 1; DROP TABLE items",
        "SELECT * FROM items; DELETE FROM items",
        "SELECT 1; INSERT INTO items VALUES (99, 'multi')",
        "SELECT 1; UPDATE items SET name = 'multi';",
        "SELECT 1; -- benign\nDROP TABLE items",
        "SELECT 1; /* block */ DELETE FROM items",
        "SELECT 1;;; DROP TABLE items",
        // Block- and line-comment-smuggled writes
        "/* SELECT 1 */ DELETE FROM items",
        "-- SELECT * FROM items\nDROP TABLE items",
        "/* a */ /* b */ INSERT INTO items VALUES (77, 'comment')",
        "-- line 1\n-- line 2\nUPDATE items SET name = 'comment'",
        "SELECT/*c*/1;/**/DROP TABLE items",
        "/* read only */ PRAGMA user_version = 7",
        // Mixed case, whitespace, and quoted identifiers
        "InSeRt InTo items VaLuEs (88, 'mixed')",
        "  \n\t dElEtE   fRoM   items  ",
        "dRoP TaBlE \"items\"",
        "uPdAtE \"items\" SeT \"name\" = 'mixed'",
        "cReAtE tAbLe evil2(a)",
        "vAcUuM",
    ];
    assert!(
        adversarial_queries.len() >= 40,
        "expected >= 40 adversarial queries, got {}",
        adversarial_queries.len()
    );

    for query in adversarial_queries {
        let (code, out) = bykit(&["sql", db_str, query]);
        assert_ne!(
            code, 0,
            "adversarial query unexpectedly succeeded: {query:?}\noutput: {out}"
        );
    }

    // Verify rows, schema, and exact on-disk database bytes are untouched.
    let (code, after_rows) = bykit(&["sql", db_str, "SELECT id, name FROM items ORDER BY id"]);
    assert_eq!(code, 0, "{after_rows}");
    assert_eq!(after_rows, initial_rows);
    let (code, after_schema) = bykit(&["sql", db_str, "--schema"]);
    assert_eq!(code, 0, "{after_schema}");
    assert_eq!(after_schema, initial_schema);
    assert_eq!(std::fs::read(&db).unwrap(), initial_bytes);

    // Also verify read-only enforcement on CSV tabular mode.
    let csv = dir.path().join("rows.csv");
    std::fs::write(&csv, "id,name\n1,alpha\n2,beta\n").unwrap();
    let csv_str = csv.to_str().unwrap();
    for query in [
        "INSERT INTO data VALUES ('3', 'gamma')",
        "UPDATE data SET name = 'x'",
        "DELETE FROM data",
        "DROP TABLE data",
        "SELECT * FROM data; DROP TABLE data",
    ] {
        let (code, out) = bykit(&["sql", csv_str, query]);
        assert_ne!(
            code, 0,
            "csv query unexpectedly succeeded: {query:?}: {out}"
        );
    }
}

fn hook_event_for(agent: &str, cwd: &Path, command: &str) -> Vec<u8> {
    let cwd = cwd.to_string_lossy();
    let payload = match agent {
        "claude" | "codex" | "grok" => json!({
            "hook_event_name": "PreToolUse",
            "tool_name": "Bash",
            "cwd": cwd,
            "tool_input": { "command": command }
        }),
        "gemini" => json!({
            "hook_event_name": "BeforeTool",
            "tool_name": "run_shell_command",
            "cwd": cwd,
            "tool_input": { "command": command }
        }),
        "opencode" => json!({
            "tool": "bash",
            "cwd": cwd,
            "command": command
        }),
        "antigravity" => json!({
            "hookEventName": "PreToolUse",
            "cwd": cwd,
            "toolCall": {
                "name": "run_command",
                "args": { "CommandLine": command }
            }
        }),
        _ => unreachable!(),
    };
    payload.to_string().into_bytes()
}

fn extract_rewritten_command(agent: &str, reply: &Value) -> Option<String> {
    match agent {
        "claude" | "codex" | "grok" => reply["hookSpecificOutput"]["updatedInput"]["command"]
            .as_str()
            .map(str::to_owned),
        "gemini" => reply["hookSpecificOutput"]["tool_input"]["command"]
            .as_str()
            .map(str::to_owned),
        "opencode" => reply["command"].as_str().map(str::to_owned),
        "antigravity" => reply["overwrite"]["CommandLine"]
            .as_str()
            .map(str::to_owned),
        _ => None,
    }
}

#[test]
fn hook_safety_fail_open_and_disable_env_invariants() {
    let dir = tempdir().unwrap();
    let cwd = dir.path().to_path_buf();
    std::fs::write(cwd.join("sample.txt"), "hello world\nline two\n").unwrap();

    // 1. Sanity check: a safe read command IS rewritten when enabled, and NEVER rewritten when disabled.
    let safe_event = hook_event_for("claude", &cwd, "cat sample.txt");
    let (code, stdout, stderr) = run_hook(&cwd, "claude", &safe_event, None);
    assert_eq!(code, 0, "stderr: {stderr}");
    let reply: Value = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| {
        panic!("expected JSON rewrite for cat sample.txt: {e}\nstdout={stdout}")
    });
    let rewritten = extract_rewritten_command("claude", &reply)
        .unwrap_or_else(|| panic!("expected rewritten command in {reply}"));
    assert!(
        rewritten.contains("bykit"),
        "unexpected rewrite: {rewritten}"
    );

    for disable_val in ["1", "true", "yes", "on"] {
        for agent in [
            "claude",
            "codex",
            "gemini",
            "opencode",
            "grok",
            "antigravity",
        ] {
            let event = hook_event_for(agent, &cwd, "cat sample.txt");
            let (code, stdout, stderr) = run_hook(&cwd, agent, &event, Some(disable_val));
            assert_eq!(
                code, 0,
                "agent={agent} disable={disable_val} stderr={stderr}"
            );
            assert!(
                stdout.trim().is_empty(),
                "BYKIT_DISABLE_HOOK={disable_val} must suppress hook for {agent}, got: {stdout}"
            );
        }
    }

    // 2. Malformed / adversarial JSON inputs must ALWAYS fail open (exit 0, empty stdout).
    let oversized = format!("{{\"command\":\"{}\"}}", "a".repeat(300 * 1024));
    let malformed_inputs: Vec<&[u8]> = vec![
        b"",
        b"   \n\t  ",
        b"{",
        b"}",
        b"[]",
        b"null",
        b"42",
        b"\"just a string\"",
        b"{\"hook_event_name\":\"PreToolUse\"",
        b"{\"hook_event_name\":123,\"tool_name\":null,\"tool_input\":[]}",
        b"{\"hook_event_name\":\"PreToolUse\",\"tool_name\":\"Bash\",\"cwd\":null,\"tool_input\":{\"command\":\"cat sample.txt\"}}",
        b"{\"hook_event_name\":\"PreToolUse\",\"tool_name\":\"Bash\",\"cwd\":\"relative/path\",\"tool_input\":{\"command\":\"cat sample.txt\"}}",
        b"{\"hook_event_name\":\"PreToolUse\",\"tool_name\":\"Bash\",\"cwd\":\"/tmp\",\"tool_input\":{\"command\":12345}}",
        b"{\"hook_event_name\":\"PreToolUse\",\"tool_name\":\"Bash\",\"cwd\":\"/tmp\",\"tool_input\":\"not-an-object\"}",
        b"{\"hookEventName\":\"PreToolUse\",\"toolCall\":\"bad\"}",
        b"\xff\xfe\x00\x01not-utf8",
        b"{\"tool\":\"bash\",\"command\":\"cat sample.txt\",\"cwd\":\"\0bad\"}",
        oversized.as_bytes(),
    ];
    let agents = [
        "claude",
        "codex",
        "gemini",
        "opencode",
        "grok",
        "antigravity",
    ];
    for (idx, payload) in malformed_inputs.iter().enumerate() {
        let agent = agents[idx % agents.len()];
        let (code, stdout, stderr) = run_hook(&cwd, agent, payload, None);
        assert_eq!(
            code, 0,
            "malformed input #{idx} crashed hook ({agent}): stderr={stderr}"
        );
        assert!(
            stdout.trim().is_empty(),
            "malformed input #{idx} ({agent}) must fail open with empty stdout, got: {stdout}"
        );
    }

    // 3. 100+ deterministic randomized + handcrafted unsafe shell commands must never crash
    //    and must never be rewritten into broken commands.
    let mut rng = Rng::new(0x5EED_CAFE_BAAD_F00D);
    let prefixes = [
        "cat sample.txt",
        "head -n 5 sample.txt",
        "tail -n 5 sample.txt",
        "rg hello sample.txt",
        "grep hello sample.txt",
        "git diff",
        "sed -n '1,5p' sample.txt",
        "find . -name '*.txt'",
    ];
    let unsafe_suffixes = [
        " > out.txt",
        " >> out.txt",
        " < sample.txt",
        " | tee out.txt",
        " | sh",
        " | xargs rm -f",
        " |& cat",
        " && echo done",
        " && rm -f sample.txt",
        " || echo fallback",
        " ; ls -la",
        " &",
        " $(echo sample.txt)",
        " `echo sample.txt`",
        "\necho injected",
        " \"unclosed quote",
        " 'unclosed single",
        " <<'EOF'\nhello\nEOF",
    ];
    let mut unsafe_commands: Vec<String> = vec![
        "sed -i 's/hello/bye/g' sample.txt".into(),
        "cat sample.txt | grep hello | tee out.txt".into(),
        "cat sample.txt > /dev/null && cat sample.txt".into(),
        "rg foo . || true".into(),
        "cat 'sample.txt' ; rm -rf /tmp/nonexistent".into(),
        "cd .. && cat sample.txt".into(),
        "cat $(whoami).txt".into(),
        "git diff | patch -R".into(),
        "cat sample.txt 1>out.txt".into(),
        "for f in *.txt; do cat \"$f\"; done".into(),
    ];
    for _ in 0..95 {
        let p = rng.choose(&prefixes);
        let s1 = rng.choose(&unsafe_suffixes);
        let cmd = if rng.usize(3) == 0 {
            let s2 = rng.choose(&unsafe_suffixes);
            format!("{p}{s1}{s2}")
        } else {
            format!("{p}{s1}")
        };
        unsafe_commands.push(cmd);
    }
    assert!(unsafe_commands.len() >= 100);

    for (idx, cmd) in unsafe_commands.iter().enumerate() {
        let agent = agents[idx % agents.len()];
        let event = hook_event_for(agent, &cwd, cmd);
        let (code, stdout, stderr) = run_hook(&cwd, agent, &event, None);
        assert_eq!(
            code, 0,
            "hook crashed on unsafe command #{idx} ({agent}): {cmd:?}\nstderr={stderr}"
        );
        let trimmed = stdout.trim();
        if !trimmed.is_empty() {
            let parsed: Value = serde_json::from_str(trimmed).unwrap_or_else(|e| {
                panic!(
                    "hook emitted non-JSON on #{idx} ({agent}): {e}\ncmd={cmd:?}\nstdout={trimmed}"
                )
            });
            assert!(
                extract_rewritten_command(agent, &parsed).is_none(),
                "hook MUST NOT rewrite unsafe command #{idx} ({agent}): {cmd:?}\nreply={parsed}"
            );
        }
    }
}

#[derive(Clone, Copy)]
enum CorpusLang {
    Rust,
    Ts,
    Python,
    Sql,
    Go,
}

impl CorpusLang {
    fn ext(self) -> &'static str {
        match self {
            Self::Rust => "rs",
            Self::Ts => "ts",
            Self::Python => "py",
            Self::Sql => "sql",
            Self::Go => "go",
        }
    }
}

/// Generates a randomized multi-line file with `targetSym` in both code and non-code
/// (comment / string) positions, returning `(original_bytes, expected_after_code_only_bytes)`.
fn generate_corpus_file(rng: &mut Rng, lang: CorpusLang, crlf: bool) -> (Vec<u8>, Vec<u8>) {
    let eol = if crlf { "\r\n" } else { "\n" };
    let mut orig = String::new();
    let mut expected = String::new();
    let lines = 10 + rng.usize(12);
    for idx in 0..lines {
        let kind = rng.usize(5);
        let (o_line, e_line) = match (lang, kind) {
            (CorpusLang::Rust, 0) => (
                format!("// comment {idx}: targetSym stays untouched"),
                format!("// comment {idx}: targetSym stays untouched"),
            ),
            (CorpusLang::Rust, 1) => (
                format!("/* block /* nested targetSym */ {idx} */ let v_{idx}: &'static str = \"targetSym\";"),
                format!("/* block /* nested targetSym */ {idx} */ let v_{idx}: &'static str = \"targetSym\";"),
            ),
            (CorpusLang::Rust, 2) => (
                format!("fn f_{idx}<'a>(targetSym: &'a str) -> &'a str {{ let _r = r#\"targetSym 'a\"#; targetSym }}"),
                format!("fn f_{idx}<'a>(renamedSym: &'a str) -> &'a str {{ let _r = r#\"targetSym 'a\"#; renamedSym }}"),
            ),
            (CorpusLang::Rust, 3) => (
                format!("let c_{idx} = 'x'; let x_{idx} = targetSym; // targetSym"),
                format!("let c_{idx} = 'x'; let x_{idx} = renamedSym; // targetSym"),
            ),
            (CorpusLang::Rust, _) => (
                format!("let raw_{idx} = br##\"targetSym\"##; let out_{idx} = targetSym;"),
                format!("let raw_{idx} = br##\"targetSym\"##; let out_{idx} = renamedSym;"),
            ),
            (CorpusLang::Ts, 0) => (
                format!("// ts comment {idx}: targetSym"),
                format!("// ts comment {idx}: targetSym"),
            ),
            (CorpusLang::Ts, 1) => (
                format!("/* ts block targetSym */ const s_{idx} = \"targetSym\" + 'targetSym';"),
                format!("/* ts block targetSym */ const s_{idx} = \"targetSym\" + 'targetSym';"),
            ),
            (CorpusLang::Ts, 2) => (
                format!("const t_{idx} = `prefix targetSym ${{targetSym}} suffix targetSym`;"),
                format!("const t_{idx} = `prefix targetSym ${{renamedSym}} suffix targetSym`;"),
            ),
            (CorpusLang::Ts, _) => (
                format!("const val_{idx} = targetSym + {idx}; // targetSym"),
                format!("const val_{idx} = renamedSym + {idx}; // targetSym"),
            ),
            (CorpusLang::Python, 0) => (
                format!("# py comment {idx}: targetSym"),
                format!("# py comment {idx}: targetSym"),
            ),
            (CorpusLang::Python, 1) => (
                format!("doc_{idx} = \"\"\"docstring targetSym {idx}\"\"\""),
                format!("doc_{idx} = \"\"\"docstring targetSym {idx}\"\"\""),
            ),
            (CorpusLang::Python, 2) => (
                format!("s_{idx} = '''triple targetSym''' + 'targetSym' + \"targetSym\""),
                format!("s_{idx} = '''triple targetSym''' + 'targetSym' + \"targetSym\""),
            ),
            (CorpusLang::Python, _) => (
                format!("res_{idx} = targetSym({idx})  # targetSym"),
                format!("res_{idx} = renamedSym({idx})  # targetSym"),
            ),
            (CorpusLang::Sql, 0) => (
                format!("-- sql comment {idx}: targetSym"),
                format!("-- sql comment {idx}: targetSym"),
            ),
            (CorpusLang::Sql, 1) => (
                format!("/* block targetSym {idx} */ SELECT targetSym, 'targetSym''s' FROM targetSym;"),
                format!("/* block targetSym {idx} */ SELECT renamedSym, 'targetSym''s' FROM renamedSym;"),
            ),
            (CorpusLang::Sql, _) => (
                format!("SELECT targetSym FROM t_{idx} WHERE label = 'targetSym'; -- targetSym"),
                format!("SELECT renamedSym FROM t_{idx} WHERE label = 'targetSym'; -- targetSym"),
            ),
            (CorpusLang::Go, 0) => (
                format!("// go comment {idx}: targetSym"),
                format!("// go comment {idx}: targetSym"),
            ),
            (CorpusLang::Go, 1) => (
                format!("const raw_{idx} = `raw targetSym {idx}` // targetSym"),
                format!("const raw_{idx} = `raw targetSym {idx}` // targetSym"),
            ),
            (CorpusLang::Go, _) => (
                format!("var v_{idx} = targetSym + \"targetSym\""),
                format!("var v_{idx} = renamedSym + \"targetSym\""),
            ),
        };
        orig.push_str(&o_line);
        orig.push_str(eol);
        expected.push_str(&e_line);
        expected.push_str(eol);
    }
    // Guarantee at least one code match so every corpus file exercises replacement.
    let (o_tail, e_tail) = match lang {
        CorpusLang::Sql => ("SELECT targetSym;", "SELECT renamedSym;"),
        _ => ("targetSym", "renamedSym"),
    };
    orig.push_str(o_tail);
    orig.push_str(eol);
    expected.push_str(e_tail);
    expected.push_str(eol);
    (orig.into_bytes(), expected.into_bytes())
}

#[test]
fn edit_and_replace_eol_atomicity_and_code_only_invariants() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let mut rng = Rng::new(0xC0DE_0A11_5AFE_1234);

    let langs = [
        CorpusLang::Rust,
        CorpusLang::Ts,
        CorpusLang::Python,
        CorpusLang::Sql,
        CorpusLang::Go,
    ];
    let mut files = Vec::new();
    for i in 0..15 {
        let lang = langs[i % langs.len()];
        let crlf = i % 2 == 1;
        let rel = format!("file_{i:02}.{}", lang.ext());
        let path = root.join(&rel);
        let (orig, expected) = generate_corpus_file(&mut rng, lang, crlf);
        std::fs::write(&path, &orig).unwrap();
        files.push((rel, path, crlf, orig, expected));
    }

    // 1. Dry-run invariant: `replace`, `replace --code-only`, and `edit --check` NEVER alter disk bytes.
    let (code, _out, err) = bykit_in(root, &["replace", "targetSym", "renamedSym", "."], None);
    assert_eq!(code, 0, "replace dry-run failed: {err}");
    for (rel, path, _, orig, _) in &files {
        assert_eq!(
            &std::fs::read(path).unwrap(),
            orig,
            "replace dry-run modified {rel}"
        );
    }

    let (code, _out, err) = bykit_in(
        root,
        &["replace", "targetSym", "renamedSym", ".", "--code-only"],
        None,
    );
    assert_eq!(code, 0, "replace --code-only dry-run failed: {err}");
    for (rel, path, _, orig, _) in &files {
        assert_eq!(
            &std::fs::read(path).unwrap(),
            orig,
            "replace --code-only dry-run modified {rel}"
        );
    }

    let check_plan = json!({
        "edits": [
            { "path": &files[0].0, "old": "targetSym", "new": "checkedSym", "all": true },
            { "path": &files[1].0, "old": "targetSym", "new": "checkedSym", "all": true }
        ]
    })
    .to_string();
    let (code, _out, err) = bykit_in(root, &["edit", "--check"], Some(check_plan.as_bytes()));
    assert_eq!(code, 0, "edit --check failed: {err}");
    for (rel, path, _, orig, _) in &files {
        assert_eq!(
            &std::fs::read(path).unwrap(),
            orig,
            "edit --check modified {rel}"
        );
    }

    // 2. Atomicity invariant: failing multi-file edits and rejected `replace --apply` NEVER partially write.
    let failing_plan = json!({
        "edits": [
            { "path": &files[0].0, "old": "targetSym", "new": "partialSym", "all": true },
            { "path": &files[1].0, "old": "targetSym", "new": "partialSym", "all": true },
            { "path": &files[2].0, "old": "THIS_TEXT_DOES_NOT_EXIST_ANYWHERE", "new": "nope" }
        ]
    })
    .to_string();
    let (code, _out, _err) = bykit_in(root, &["edit"], Some(failing_plan.as_bytes()));
    assert_ne!(code, 0, "failing multi-file edit must exit non-zero");
    for (rel, path, _, orig, _) in &files {
        assert_eq!(
            &std::fs::read(path).unwrap(),
            orig,
            "failing edit partially modified {rel}"
        );
    }

    let (code, _out, _err) = bykit_in(
        root,
        &[
            "replace",
            "targetSym",
            "renamedSym",
            ".",
            "--code-only",
            "--apply",
            "--expect",
            "999999",
        ],
        None,
    );
    assert_ne!(code, 0, "replace --expect mismatch must fail");
    for (rel, path, _, orig, _) in &files {
        assert_eq!(
            &std::fs::read(path).unwrap(),
            orig,
            "rejected replace --expect modified {rel}"
        );
    }

    let (code, _out, _err) = bykit_in(
        root,
        &[
            "replace",
            "targetSym",
            "renamedSym",
            ".",
            "--code-only",
            "--apply",
            "--max",
            "1",
        ],
        None,
    );
    assert_ne!(code, 0, "replace --max 1 must fail when >1 match");
    for (rel, path, _, orig, _) in &files {
        assert_eq!(
            &std::fs::read(path).unwrap(),
            orig,
            "rejected replace --max modified {rel}"
        );
    }

    // 3. Applied `replace --code-only` preserves exact CRLF/LF and leaves comments/strings untouched.
    let (code, out, err) = bykit_in(
        root,
        &[
            "replace",
            "targetSym",
            "renamedSym",
            ".",
            "--code-only",
            "--apply",
        ],
        None,
    );
    assert_eq!(
        code, 0,
        "replace --code-only --apply failed:\nout={out}\nerr={err}"
    );
    for (rel, path, crlf, _, expected) in &files {
        let actual = std::fs::read(path).unwrap();
        assert_eq!(
            actual, *expected,
            "code-only mismatch in {rel} (crlf={crlf})"
        );
        if *crlf {
            assert!(
                !actual.windows(2).any(|w| w[0] != b'\r' && w[1] == b'\n')
                    && actual.first() != Some(&b'\n'),
                "CRLF file {rel} gained a bare LF"
            );
        } else {
            assert!(!actual.contains(&b'\r'), "LF file {rel} gained a CR byte");
        }
    }

    // 4. Applied `bykit edit` preserves exact CRLF and LF line endings on both raw patches and JSON plans.
    let lf_file = root.join("eol_lf.rs");
    let crlf_file = root.join("eol_crlf.rs");
    std::fs::write(&lf_file, b"fn a() {\n    let x = 1;\n}\n").unwrap();
    std::fs::write(&crlf_file, b"fn b() {\r\n    let y = 2;\r\n}\r\n").unwrap();

    let raw_patch = "*** eol_lf.rs\n fn a() {\n-    let x = 1;\n+    let x = 10;\n }\n\
                     *** eol_crlf.rs\n fn b() {\n-    let y = 2;\n+    let y = 20;\n }\n";
    let (code, out, err) = bykit_in(root, &["edit"], Some(raw_patch.as_bytes()));
    assert_eq!(code, 0, "raw patch edit failed:\nout={out}\nerr={err}");
    assert_eq!(
        std::fs::read(&lf_file).unwrap(),
        b"fn a() {\n    let x = 10;\n}\n"
    );
    assert_eq!(
        std::fs::read(&crlf_file).unwrap(),
        b"fn b() {\r\n    let y = 20;\r\n}\r\n"
    );

    let json_edit = json!({
        "edits": [
            { "path": "eol_lf.rs", "old": "let x = 10;", "new": "let x = 100;\n    let z = 1;" },
            { "path": "eol_crlf.rs", "old": "let y = 20;", "new": "let y = 200;\n    let w = 2;" }
        ]
    })
    .to_string();
    let (code, out, err) = bykit_in(root, &["edit"], Some(json_edit.as_bytes()));
    assert_eq!(code, 0, "json edit failed:\nout={out}\nerr={err}");
    assert_eq!(
        std::fs::read(&lf_file).unwrap(),
        b"fn a() {\n    let x = 100;\n    let z = 1;\n}\n"
    );
    assert_eq!(
        std::fs::read(&crlf_file).unwrap(),
        b"fn b() {\r\n    let y = 200;\r\n    let w = 2;\r\n}\r\n"
    );
}
