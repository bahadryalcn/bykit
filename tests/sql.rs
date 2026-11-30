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
            "id | body | data\n1 | first | <blob 2 bytes>\n2 | line one line two | NULL\n2 rows"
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
        "with recursive c(x) as (select 1 union all select x + 1 from c) select count(*) from c",
    ]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("deadline"), "{text}");
    assert!(started.elapsed() < std::time::Duration::from_secs(15));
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
        "value | data\n{}… | <blob 1048576 bytes>\n1 row",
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
