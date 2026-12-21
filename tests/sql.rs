use assert_cmd::cargo::cargo_bin_cmd;
use libsqlite3_sys as ffi;
use std::{ffi::CString, path::Path, time::Duration};
use tempfile::tempdir;

fn create(path: &Path, sql: &str) {
    let name = CString::new(path.to_string_lossy().as_bytes()).unwrap();
    let script = CString::new(sql).unwrap();
    let mut db = std::ptr::null_mut();
    // SAFETY: test-only setup with valid C strings; the handle is closed below.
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

fn bykit(args: &[&str]) -> (i32, String) {
    let output = cargo_bin_cmd!("bykit")
        // Keep test calls out of the real stats log.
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

#[test]
fn skill_sql_example_reports_anomalies_alongside_the_sum() {
    let guide = include_str!("../skills/bykit/SKILL.md");
    let query = guide
        .split_once("```sql")
        .unwrap()
        .1
        .split("```")
        .next()
        .unwrap()
        .trim();
    for plugin in [
        include_str!("../plugins/openai/skills/bykit/SKILL.md"),
        include_str!("../plugins/bykit/skills/bykit/SKILL.md"),
    ] {
        assert!(plugin.contains(query));
    }
    let dir = tempdir().unwrap();
    let db = dir.path().join("orders.db");
    create(
        &db,
        "CREATE TABLE orders(amount, booked);
         INSERT INTO orders VALUES (10, '2026-02-10'), (20, NULL),
         (30, '2026-02-11T00:00'), ('40', '2026-02-12');",
    );
    let (code, text) = bykit(&["sql", db.to_str().unwrap(), query]);
    assert_eq!(code, 0, "{text}");
    assert!(text.lines().any(|line| line == "100\t3"), "{text}");
}

#[test]
fn sql_lists_tables_shows_schema_queries_and_refuses_writes() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("host.db");
    create(
        &db,
        "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT, data BLOB);
         INSERT INTO notes (body, data) VALUES ('first', x'0102'), ('line one
line two', NULL);
         CREATE VIEW recent AS SELECT body FROM notes;",
    );
    let path = db.to_string_lossy().into_owned();

    let (code, text) = bykit(&["sql", &path]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.starts_with("2 tables and views\nnotes  2 rows\nrecent (view)  2 rows"),
        "{text}"
    );

    let (code, text) = bykit(&["sql", &path, "--schema", "notes"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.starts_with("CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT, data BLOB);"),
        "{text}"
    );

    let (code, text) = bykit(&["sql", &path, "select id, body, data from notes order by id"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.starts_with(
            "id\tbody\tdata\n1\tfirst\t<blob 2 bytes>\n2\tline one line two\tNULL\n2 rows"
        ),
        "{text}"
    );

    for query in [
        "delete from notes",
        "select 1; select 2",
        "select * from missing",
    ] {
        let (code, text) = bykit(&["sql", &path, query]);
        assert_eq!(code, 2, "{query}: {text}");
    }
    let (_, text) = bykit(&["sql", &path, "drop table notes"]);
    assert!(text.contains("read-only"), "{text}");
    let (_, text) = bykit(&["sql", &path]);
    assert!(text.contains("notes  2 rows"), "{text}");

    let started = std::time::Instant::now();
    let (code, text) = bykit(&[
        "sql",
        &path,
        "--timeout",
        "2",
        "with recursive c(x) as (select 1 union all select x + 1 from c) select count(*) from c",
    ]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("deadline"), "{text}");
    assert!(started.elapsed() < std::time::Duration::from_secs(15));
}

#[test]
fn explicit_sql_timeout_accepts_zero_and_large_values_and_preserves_read_only_mode() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("timed.db");
    create(&db, "CREATE TABLE t (x);");
    let path = db.to_str().unwrap();
    for seconds in ["-1", "0.5"] {
        assert_eq!(bykit(&["sql", path, "SELECT 1", "--timeout", seconds]).0, 2);
    }
    for seconds in ["0", "61", "3600", "18446744073709551615"] {
        assert_eq!(bykit(&["sql", path, "SELECT 1", "--timeout", seconds]).0, 0);
    }
    assert_ne!(
        bykit(&["sql", path, "DROP TABLE t", "--timeout", "15"]).0,
        0
    );
    let (_, msg) = bykit(&[
        "sql",
        path,
        "WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n) SELECT sum(x) FROM n",
        "--timeout",
        "1",
    ]);
    assert!(msg.contains("after 1s (deadline)"), "{msg}");
}

#[test]
fn floor_preserves_sqlite_numeric_types_and_read_only_queries() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("fees.db");
    create(
        &db,
        "CREATE TABLE fees(net INTEGER); INSERT INTO fees VALUES (800);",
    );
    let path = db.to_str().unwrap();
    let query = "SELECT floor(net*163/10000.0), FLOOR(-1.25), floor(' 2.8 '),
                 floor(NULL), floor('3x'), floor(x'31'), floor(9223372036854775807),
                 floor('-9007199254740993'), typeof(floor(2)), typeof(floor(2.5)) FROM fees";
    let (code, text) = bykit(&["sql", path, query]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.lines().any(|line| {
            line ==
        "13.0\t-2.0\t2.0\tNULL\tNULL\tNULL\t9223372036854775807\t-9007199254740993\tinteger\treal"
        }),
        "{text}"
    );
    let (code, text) = bykit(&["sql", path, "UPDATE fees SET net = floor(net/2.0)"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("read-only"), "{text}");
}

#[test]
fn schema_mode_explains_misplaced_sql_without_executing_it() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("schema.db");
    create(
        &db,
        "CREATE TABLE sales (amount INTEGER); CREATE TABLE \"SELECT x\" (a);",
    );
    let (code, text) = bykit(&[
        "sql",
        db.to_str().unwrap(),
        "--schema",
        "SELECT sql FROM sqlite_master WHERE name = 'sales'",
    ]);
    assert_ne!(code, 0);
    assert!(text.contains("Omit schema to run SQL"), "{text}");
    let (code, text) = bykit(&["sql", db.to_str().unwrap(), "--schema", "SELECT x"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("CREATE TABLE"), "{text}");
}

#[test]
fn discover_combines_declared_types_and_case_sensitive_labels_without_ddl() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("orders.db");
    create(
        &db,
        "CREATE TABLE orders(id INTEGER PRIMARY KEY, Status TEXT COLLATE NOCASE,
            category, amount REAL, notes TEXT DEFAULT 'private-default');
         CREATE INDEX ix_status ON orders(Status);
         INSERT INTO orders(Status, category) VALUES
            ('paid', 'in_stock'), ('PAID', 'on-hold'), (NULL, 'in_stock'), ('NULL', 'in_stock');
         CREATE TABLE empty(state TEXT);
         CREATE TABLE users(email, password, token, account_status);
         INSERT INTO users VALUES ('Alice','passphrase','secret','classified');
         CREATE VIEW recent AS SELECT email AS status FROM users;",
    );
    let path = db.to_str().unwrap();
    let (code, text) = bykit(&["sql", path, "--discover"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text.trim_end(),
        "empty(state TEXT)\n  0 rows\n\
         orders(id INTEGER, Status TEXT, category, amount REAL, notes TEXT)\n  \
         labels (all 4 rows): Status='NULL'|'PAID'|'paid'|NULL, category='in_stock'|'on-hold'\n\
         users(email, password, token, account_status)"
    );
    let (code, ddl) = bykit(&["sql", path, "--schema", "orders"]);
    assert_eq!(code, 0, "{ddl}");
    assert!(
        ddl.contains("private-default") && ddl.contains("ix_status"),
        "{ddl}"
    );
    assert!(!ddl.contains("paid"), "{ddl}");
}

#[test]
fn discover_omits_whole_columns_for_unsafe_nontext_or_excess_labels() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("labels.db");
    create(
        &db,
        "CREATE TABLE mixed(status, category, kind, type, state);
         INSERT INTO mixed VALUES
            ('ok', 'ok', 'ok', 'ok', 'ok'),
            ('two words', 'one'||char(10)||'two', 'bad'||char(0), 42, x'4142');
         CREATE TABLE more(status, category, kind, type, state);
         INSERT INTO more VALUES
            ('x@y.z', '', 'abcdefghijklmnopqrstuvwxyz', 'abc123', 'başarılı');
         CREATE TABLE many(category);
         INSERT INTO many VALUES ('a'),('b'),('c'),('d'),('e'),('f'),('g'),('h'),('i');",
    );
    let (code, text) = bykit(&["sql", db.to_str().unwrap(), "--discover"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text.trim_end(),
        "many(category)\n  labels (all 9 rows): category=<omitted>\n\
         mixed(status, category, kind, type, state)\n  \
         labels (all 2 rows): status=<omitted>, category=<omitted>, kind=<omitted>, type=<omitted>, state=<omitted>\n\
         more(status, category, kind, type, state)\n  \
         labels (all 1 row): status=<omitted>, category=<omitted>, kind=<omitted>, type=<omitted>, state='başarılı'"
    );
}

#[test]
fn discover_distinguishes_complete_and_sampled_tables_without_scanning_late_rows() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("events.db");
    create(
        &db,
        "CREATE TABLE events(state TEXT);
         WITH RECURSIVE seq(i) AS (VALUES (1) UNION ALL SELECT i+1 FROM seq WHERE i<512)
         INSERT INTO events SELECT 'open' FROM seq;",
    );
    let path = db.to_str().unwrap();
    let (code, text) = bykit(&["sql", path, "--discover"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text.trim_end(),
        "events(state TEXT)\n  labels (all 512 rows): state='open'"
    );
    create(&db, "INSERT INTO events VALUES ('closed');");
    let (code, text) = bykit(&["sql", path, "--discover", "EVENTS"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text.trim_end(),
        "events(state TEXT)\n  labels (sample, first 512 rows): state='open'"
    );
}

#[test]
fn discover_quotes_identifiers_and_never_evaluates_generated_columns_or_views() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("identifiers.db");
    create(
        &db,
        r#"CREATE TABLE "O'B""rien" ("two
lines", path, type AS (path) STORED, kind);
         INSERT INTO "O'B""rien" VALUES ('secret', 'private', 'public');
         ALTER TABLE "O'B""rien" ADD COLUMN status AS (json_extract('{}', path));
         CREATE TABLE pragma_table_list(name, type);
         CREATE TABLE pragma_table_xinfo(name, type);
         CREATE VIEW v AS SELECT path AS state FROM "O'B""rien";"#,
    );
    let path = db.to_str().unwrap();
    let (code, text) = bykit(&["sql", path, "--discover", "O'B\"rien"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text.trim_end(),
        "\"O'B\"\"rien\"(\"two\\nlines\", path, type generated, kind, status generated)\n  labels (all 1 row): kind='public'"
    );
    for name in [
        "v",
        "pragma_table_list; DROP TABLE pragma_table_xinfo",
        "SELECT 1",
    ] {
        let (code, text) = bykit(&["sql", path, "--discover", name]);
        assert_eq!(code, 2, "{text}");
        assert!(text.contains("no matching ordinary table"), "{text}");
    }
    let (code, text) = bykit(&["sql", path, "--discover", "pragma_table_xinfo"]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn discover_marks_table_and_column_caps_and_requires_standalone_sqlite_mode() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("wide.db");
    let mut script = (0..12)
        .map(|i| format!("CREATE TABLE t{i}(x);"))
        .collect::<String>();
    let fields = (0..64)
        .map(|i| format!("c{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    script.push_str(&format!("CREATE TABLE wide({fields}, status);"));
    create(&db, &script);
    let path = db.to_str().unwrap();
    let (code, text) = bykit(&["sql", path, "--discover"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(text.lines().count(), 13, "{text}");
    assert!(text.contains("more tables"), "{text}");
    let (code, text) = bykit(&["sql", path, "--discover", "wide"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.ends_with("c63, ... more columns; use --schema)\n"),
        "{text}"
    );
    for flag in ["--schema", "--inspect", "--profile", "--timeout=1"] {
        let (code, text) = bykit(&["sql", path, "--discover", "wide", flag]);
        assert_eq!(code, 2, "{text}");
    }
    for ext in ["csv", "JSONL", "ndjson"] {
        let file = dir.path().join(format!("data.{ext}"));
        std::fs::write(&file, "private").unwrap();
        let (code, text) = bykit(&["sql", file.to_str().unwrap(), "--discover"]);
        assert_eq!(code, 2, "{text}");
        assert!(text.contains("requires a SQLite database"), "{text}");
    }
}

#[test]
fn profile_reports_storage_and_date_shapes_without_values_or_defaults() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("types.db");
    create(
        &db,
        r#"CREATE TABLE "a b" ("odd""column" DEFAULT 'private-default', booked, payload);
        INSERT INTO "a b" VALUES
        (100, '2026-02-10', x'ABCD'), (2.5,'2026-02-10T01:00:42Z',NULL),
        (NULL,'2026-02-10 01:00',NULL), ('private-cell','private-date',NULL),
        (1,'2026-02-10'||char(0)||'x',NULL);
        CREATE TABLE empty(x); CREATE VIEW v AS SELECT * FROM "a b";"#,
    );
    let file = db.to_str().unwrap();
    let (code, text) = bykit(&["sql", file, "--profile", "A B"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(text.trim_end(), "a b (all 5 rows)\nodd\"column null=1 integer=2 real=1 text=1\nbooked text=2 text(YYYY-MM-DD)=1 text(datetime prefix)=2\npayload null=4 blob=1");
    let (code, text) = bykit(&["sql", file, "--profile", "empty"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(text.trim_end(), "empty (all 0 rows)\nx unknown");
    for arg in ["v", "a b; DROP TABLE empty", "--schema", "--inspect"] {
        let (code, text) = bykit(&["sql", file, "--profile", arg]);
        assert_eq!(code, 2, "{text}");
        assert!(!text.contains("private"), "{text}");
    }
    let (code, text) = bykit(&["sql", file, "--profile"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("--profile TABLE"), "{text}");
}

#[test]
fn profile_distinguishes_exact_and_sampled_prefixes_and_counts_only_complete_rows() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("sample.db");
    create(
        &db,
        "CREATE TABLE events(n,stamp);
        WITH RECURSIVE seq(i) AS (VALUES (1) UNION ALL SELECT i+1 FROM seq WHERE i<512)
        INSERT INTO events SELECT i,'2026-01-01' FROM seq;",
    );
    let file = db.to_str().unwrap();
    let report = || {
        let (code, text) = bykit(&["sql", file, "--profile"]);
        assert_eq!(code, 0, "{text}");
        text.trim_end().to_owned()
    };
    assert_eq!(
        report(),
        "events (all 512 rows)\nn integer\nstamp text(YYYY-MM-DD)"
    );
    create(&db, "INSERT INTO events VALUES ('late',NULL);");
    assert_eq!(
        report(),
        "events (sample, first 512 rows)\nn integer\nstamp text(YYYY-MM-DD)"
    );
    create(
        &db,
        "DELETE FROM events;
        INSERT INTO events VALUES (1, 'abc'), ('skip', zeroblob(1048576));",
    );
    assert_eq!(
        report(),
        "events (sample, first 1 row)\nn integer\nstamp text"
    );
    create(
        &db,
        "DELETE FROM events WHERE n=1; UPDATE events SET stamp=zeroblob(1048577);",
    );
    assert_eq!(
        report(),
        "events (sample, first 0 rows)\nn unknown\nstamp unknown"
    );
}

#[test]
fn inspect_counts_storage_classes_and_distinct_values_without_leaking_data() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("sales.db");
    create(
        &db,
        "CREATE TABLE sales (amount, label TEXT COLLATE NOCASE DEFAULT 'private-default', missing);
         INSERT INTO sales(amount, label) VALUES (1,'secret'), (1.0,'SECRET'),
              (1.5,'secret'), ('private-cell',NULL), (x'ABCD',NULL), (NULL,NULL);
         CREATE VIEW recent AS SELECT * FROM sales;",
    );
    let path = db.to_str().unwrap();
    for args in [
        vec!["sql", path, "--inspect"],
        vec!["sql", path, "--inspect", "sales"],
    ] {
        let (code, text) = bykit(&args);
        assert_eq!(code, 0, "{text}");
        assert_eq!(
            text.trim_end(),
            "sales  6 rows\n\
             column | counts (omitted=0) | distinct (non-null)\n\
             amount | null=1 integer=1 real=2 text=1 blob=1 | 4\n\
             label | null=3 text=3 | 1\n\
             missing | null=6 | 0"
        );
    }
    for args in [
        ["sql", path, "--inspect", "recent"],
        ["sql", path, "--inspect", "sales; DROP TABLE sales"],
    ] {
        let (code, text) = bykit(&args);
        assert_eq!(code, 2, "{text}");
        assert!(!text.contains("private"), "{text}");
    }
    let (code, text) = bykit(&["sql", path, "--schema", "sales"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("private-default"), "{text}");
    let (code, both) = bykit(&["sql", path, "--schema", "--inspect", "sales"]);
    assert_eq!(code, 0, "{both}");
    assert!(
        both.starts_with(text.trim_end()) && both.contains("distinct (non-null)"),
        "{both}"
    );
    assert!(
        !both.contains("private-cell") && !both.contains("secret"),
        "{both}"
    );
}

#[test]
fn inspect_hides_cells_in_generated_column_errors() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("generated.db");
    create(
        &db,
        "CREATE TABLE records (path TEXT);
         INSERT INTO records VALUES ('private-cell');
         ALTER TABLE records ADD COLUMN value AS (json_extract('{}', path));",
    );
    for mode in ["--inspect", "--profile"] {
        let (code, text) = bykit(&["sql", db.to_str().unwrap(), mode]);
        assert_eq!(code, 1, "{text}");
        assert!(text.contains("no counts returned"), "{text}");
        assert!(!text.contains("private-cell"), "{text}");
    }
}

#[test]
fn inspect_requires_a_table_and_preserves_quoted_identifiers() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("tables.db");
    create(
        &db,
        "CREATE TABLE \"O'B\"\"rien\" (\"select\", \"x\"\"y\", \"two\nlines\");
         CREATE TABLE pragma_table_list (name, type);",
    );
    let path = db.to_str().unwrap();
    let (code, text) = bykit(&["sql", path, "--inspect"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("--inspect TABLE"), "{text}");
    let (code, text) = bykit(&["sql", path, "--inspect", "O'B\"rien"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.starts_with("O'B\"rien  0 rows\n"), "{text}");
    for name in ["select", "x\"y", "\"two\\nlines\""] {
        assert!(text.contains(&format!("\n{name} | none | 0")), "{text}");
    }
}

#[test]
fn inspect_uses_existing_tabular_import_types() {
    let dir = tempdir().unwrap();
    for (ext, data, expected) in [
        (
            "csv",
            "id,amount\n1,10\n2,10\n3\n",
            "amount | null=1 text=2 | 1",
        ),
        (
            "jsonl",
            "{\"amount\":10}\n{\"amount\":10.5}\n{}\n",
            "amount | null=1 integer=1 real=1 | 2",
        ),
        ("ndjson", "1\nnull\n1\n", "value | null=1 integer=2 | 1"),
    ] {
        let file = dir.path().join(format!("values.{ext}"));
        std::fs::write(&file, data).unwrap();
        let (code, text) = bykit(&["sql", file.to_str().unwrap(), "--inspect"]);
        assert_eq!(code, 0, "{text}");
        assert!(text.starts_with("data  3 rows\n"), "{text}");
        assert!(text.contains(expected), "{text}");
        let (code, text) = bykit(&["sql", file.to_str().unwrap(), "--profile"]);
        assert_eq!(code, 0, "{text}");
        let types = expected.rsplit_once(" | ").unwrap().0.replace(" | ", " ");
        assert!(text.contains(&types), "{text}");
    }
}

#[test]
fn inspect_refuses_wide_tables_without_partial_results() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("wide.db");
    let columns = (0..65)
        .map(|i| format!("c{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    create(&db, &format!("CREATE TABLE wide ({columns})"));
    for mode in ["--inspect", "--profile"] {
        let (code, text) = bykit(&["sql", db.to_str().unwrap(), mode]);
        assert_eq!(code, 2, "{text}");
        assert!(text.contains("at most 64 columns"), "{text}");
        assert!(!text.contains("c0 |"), "{text}");
    }
}

#[test]
fn floor_works_in_direct_and_batched_mcp_queries() {
    use serde_json::{json, Value};

    let dir = tempdir().unwrap();
    std::fs::write(dir.path().join("fees.csv"), "net\n800\n").unwrap();
    std::fs::write(dir.path().join("fees.jsonl"), "{\"net\":800}\n").unwrap();
    let query = "SELECT net - floor(net*163/10000.0) - 12 AS payout FROM data";
    let requests = [
        json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{}}),
        json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{
            "name":"bykit_sql","arguments":{"database":"fees.csv","query":query}
        }}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{
            "name":"bykit_batch","arguments":{"requests":[{"cmd":"sql","database":"fees.jsonl","query":query}]}
        }}),
    ];
    let output = cargo_bin_cmd!("bykit")
        .args(["mcp", "--cwd"])
        .arg(dir.path())
        .env("BYKIT_STATS", "off")
        .timeout(Duration::from_secs(20))
        .write_stdin(requests.map(|r| format!("{r}\n")).concat())
        .output()
        .unwrap();
    assert!(output.status.success());
    let replies: Vec<Value> = serde_json::Deserializer::from_slice(&output.stdout)
        .into_iter()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(replies.len(), 3);
    for reply in &replies[1..] {
        let result = &reply["result"];
        assert_eq!(result["isError"], false, "{reply}");
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("payout\n775.0\n1 row"),
            "{reply}"
        );
    }
}

#[test]
fn sql_preserves_cell_clipping_and_json_all() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("data.db");
    create(&db, "CREATE TABLE notes (body TEXT);");
    let path = db.to_string_lossy();
    let query = "SELECT printf('%.*c', 250, 'é') AS value, zeroblob(1048576) AS data";
    let (code, text) = bykit(&["--all", "--json", "sql", &path, query]);
    assert_eq!(code, 0, "{text}");
    let result: serde_json::Value = serde_json::from_str(&text).unwrap();
    let expected = format!(
        "value\tdata\n{}…\t<blob 1048576 bytes>\n1 row",
        "é".repeat(200)
    );
    assert_eq!(result["output"].as_str(), Some(expected.as_str()));
    assert_eq!(result["page"], "all");
    assert_eq!(result["pages"], 1);
}

#[test]
fn sql_fails_without_partial_output_at_its_result_and_value_limits() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("data.db");
    create(&db, "CREATE TABLE notes (body TEXT);");
    let path = db.to_string_lossy();
    let query = "WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<80000)
                 SELECT printf('%.*c', 200, 'x') AS value FROM n";
    let (code, text) = bykit(&["--page", "2", "sql", &path, query]);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("query result exceeds the buffering limit"),
        "{text}"
    );
    assert!(!text.contains("xxx"), "{text}");

    let (code, text) = bykit(&["sql", &path, "SELECT zeroblob(67108865)"]);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("SQLite value or row exceeds the 64 MiB size limit"),
        "{text}"
    );
}
