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
    assert!(text.contains("1 | big"), "{text}");
    let (code, text) = bykit(&[
        "sql",
        &path,
        "SELECT id, length(data) FROM files ORDER BY id",
    ]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("1 | 67108865"), "{text}");
    assert!(text.contains("2 | 2"), "{text}");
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
