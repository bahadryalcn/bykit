//! `bykit sql`: a stored BLOB over the value limit, and a WAL database that is still being written.
use assert_cmd::cargo::cargo_bin_cmd;
use libsqlite3_sys as ffi;
use std::{ffi::CString, path::Path, time::Duration};
use tempfile::tempdir;

/// A connection that stays open until it is dropped, as a program that writes the database does.
struct Connection(*mut ffi::sqlite3);

impl Connection {
    fn open(path: &Path) -> Self {
        let name = CString::new(path.to_string_lossy().as_bytes()).unwrap();
        let mut handle = std::ptr::null_mut();
        // SAFETY: test-only setup with a valid C string; the handle is closed by Drop.
        let code = unsafe { ffi::sqlite3_open(name.as_ptr(), &mut handle) };
        assert_eq!(code, ffi::SQLITE_OK);
        Self(handle)
    }

    fn exec(&self, sql: &str) {
        let script = CString::new(sql).unwrap();
        // SAFETY: valid connection and C string; no callback and no error message wanted.
        let code = unsafe {
            ffi::sqlite3_exec(
                self.0,
                script.as_ptr(),
                None,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        assert_eq!(code, ffi::SQLITE_OK, "{sql}");
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        // SAFETY: the handle came from sqlite3_open and is closed once.
        unsafe { ffi::sqlite3_close(self.0) };
    }
}

fn bykit(args: &[&str]) -> (i32, String) {
    let output = cargo_bin_cmd!("bykit")
        // Keep test calls out of the real stats log.
        .env("BYKIT_STATS", "off")
        .timeout(Duration::from_secs(30))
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
fn a_read_waits_for_a_transient_exclusive_lock() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("locked.db");
    let writer = Connection::open(&db);
    writer.exec(
        "CREATE TABLE notes (body TEXT);
         BEGIN EXCLUSIVE;
         INSERT INTO notes VALUES ('after commit');",
    );
    std::thread::scope(|scope| {
        let reader =
            scope.spawn(|| bykit(&["sql", db.to_str().unwrap(), "SELECT body FROM notes"]));
        // Longer than the previous busy wait, including SQLite's lock retries.
        std::thread::sleep(Duration::from_millis(3300));
        writer.exec("COMMIT");
        let (code, text) = reader.join().unwrap();
        assert_eq!(code, 0, "{text}");
        assert!(text.contains("after commit"), "{text}");
    });
}

#[test]
fn an_exclusive_lock_that_outlasts_the_deadline_has_a_retry_hint() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("locked.db");
    let writer = Connection::open(&db);
    writer.exec("CREATE TABLE notes (body TEXT); BEGIN EXCLUSIVE;");
    let (code, text) = bykit(&["sql", db.to_str().unwrap(), "SELECT body FROM notes"]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("database is locked"), "{text}");
    assert!(
        text.contains("retry after the other transaction finishes"),
        "{text}"
    );
}

#[test]
fn a_stored_blob_over_the_limit_can_be_measured_but_not_shown() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("data.db");
    {
        let connection = Connection::open(&db);
        connection.exec(
            "CREATE TABLE files (id INTEGER PRIMARY KEY, name TEXT, data BLOB);
             INSERT INTO files VALUES (1, 'big', zeroblob(67108865)), (2, 'small', x'0102');",
        );
    }
    let path = db.to_string_lossy();
    // The other columns of the row are fine, and so is the size of the BLOB.
    let (code, text) = bykit(&["sql", &path, "SELECT id, name FROM files ORDER BY id"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("1\tbig"), "{text}");
    let (code, text) = bykit(&[
        "sql",
        &path,
        "SELECT id, length(data) FROM files ORDER BY id",
    ]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("1\t67108865"), "{text}");
    assert!(text.contains("2\t2"), "{text}");
    let (code, text) = bykit(&["sql", &path, "SELECT data FROM files WHERE id = 2"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("<blob 2 bytes>"), "{text}");
    // The value itself is not loaded: the error says what to do instead, and shows no row.
    let (code, text) = bykit(&["sql", &path, "SELECT name, data FROM files"]);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("SQLite value or row exceeds the 64 MiB size limit"),
        "{text}"
    );
    assert!(text.contains("length(column)"), "{text}");
    assert!(!text.contains("big"), "{text}");
}

#[test]
fn a_wal_database_that_is_being_written_shows_what_only_its_wal_file_holds() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("live.db");
    let writer = Connection::open(&db);
    writer.exec(
        "PRAGMA journal_mode=WAL;
         PRAGMA wal_autocheckpoint=0;
         CREATE TABLE notes (body TEXT);
         INSERT INTO notes VALUES ('one'), ('two');",
    );
    let before = std::fs::read(&db).unwrap();
    let path = db.to_string_lossy();
    let (code, text) = bykit(&["sql", &path, "SELECT body FROM notes ORDER BY body"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("one") && text.contains("two"), "{text}");
    // Reading does not fold the log into the main file while someone else has it open.
    assert_eq!(std::fs::read(&db).unwrap(), before);
    writer.exec("INSERT INTO notes VALUES ('three')");
    let (code, text) = bykit(&["sql", &path, "SELECT count(*) FROM notes"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("\n3\n"), "{text}");
}

#[test]
fn settings_are_read_and_never_set() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("a.db");
    Connection::open(&path).exec("PRAGMA journal_mode = WAL; CREATE TABLE a(x)");
    let db = path.to_str().unwrap();
    for (query, value) in [
        ("PRAGMA journal_mode", "wal"),
        ("pragma main.auto_vacuum;", "0"),
        ("PRAGMA encoding", "UTF-8"),
    ] {
        let (code, out) = bykit(&["sql", db, query]);
        assert_eq!(code, 0, "{query}: {out}");
        assert_eq!(out.lines().nth(1), Some(value), "{query}: {out}");
    }
    // Bykit's own connection has another value than the program's.
    let (code, out) = bykit(&["sql", db, "PRAGMA foreign_keys;"]);
    assert_eq!(code, 2, "{out}");
    assert!(
        out.contains("foreign_keys is set by each connection"),
        "{out}"
    );
    let before = std::fs::read(&path).unwrap();
    for query in [
        "PRAGMA journal_mode = DELETE",
        "PRAGMA journal_mode(delete)",
        "PRAGMA foreign_keys = 1",
        "PRAGMA user_version = 7",
        "PRAGMA wal_checkpoint",
        "PRAGMA optimize",
        "PRAGMA incremental_vacuum",
    ] {
        let (code, out) = bykit(&["sql", db, query]);
        assert_eq!(code, 2, "{query}: {out}");
        assert!(out.contains("read-only"), "{query}: {out}");
    }
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn a_virtual_table_is_read_and_a_broken_view_hides_nothing() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("a.db");
    let connection = Connection::open(&path);
    connection.exec(
        "CREATE TABLE a(x); INSERT INTO a VALUES (1), (2);
         CREATE VIRTUAL TABLE area USING rtree(id, x0, x1);
         INSERT INTO area VALUES (7, 0, 5);
         CREATE TABLE gone(x); CREATE VIEW lost AS SELECT * FROM gone; DROP TABLE gone",
    );
    drop(connection);
    let db = path.to_str().unwrap();
    let (code, out) = bykit(&["sql", db]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("a  2 rows\narea  1 row\n"), "{out}");
    assert!(
        out.contains("lost (view)  rows not counted (no such table: main.gone)"),
        "{out}"
    );
    let (code, out) = bykit(&["sql", db, "SELECT id FROM area"]);
    assert_eq!((code, out.as_str()), (0, "id\n7\n1 row\n"));
    for query in [
        "DELETE FROM area",
        "INSERT INTO area_node VALUES (1, x'00')",
    ] {
        let (code, out) = bykit(&["sql", db, query]);
        assert_eq!(code, 2, "{query}: {out}");
        assert!(out.contains("read-only"), "{query}: {out}");
    }
}

#[test]
fn a_lone_1_before_the_statement_is_the_count_of_statements() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("a.sqlite");
    Connection::open(&file).exec("CREATE TABLE t(x); INSERT INTO t VALUES (7), (8);");
    let db = file.to_str().unwrap();
    let query = "SELECT SUM(x) AS total FROM t";
    let plain = bykit(&["sql", db, query]);
    assert_eq!(plain.0, 0, "{}", plain.1);
    assert_eq!(bykit(&["sql", db, "1", query]), plain);
    assert_eq!(bykit(&["sql", db, "1", "--timeout", "5", query]), plain);
    // Anything else that does not parse stays an error.
    assert_eq!(bykit(&["sql", db, "2", query]).0, 2);
    assert_eq!(bykit(&["sql", db, "1", "t"]).0, 2);
    assert_eq!(bykit(&["sql", db, "--timeout", "1", query, query]).0, 2);
}
