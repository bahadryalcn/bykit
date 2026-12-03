//! Read-only SQLite queries. The database is opened read-only, a statement that could
//! write is refused before it runs, and every query has its own deadline.
use crate::{failed, input, Error, Result};
use libsqlite3_sys as ffi;
use std::{
    cell::Cell,
    ffi::{c_int, c_void, CStr, CString},
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const DEADLINE: Duration = Duration::from_secs(5);
const CELL_CHARS: usize = 200;
const RESULT_BYTES: usize = 16 * 1024 * 1024;
const RESULT_LINES: usize = 250_000;
const SQLITE_VALUE_BYTES: c_int = 64 * 1024 * 1024;
/// What SQLite itself may allocate while a query runs; past it, the query fails.
const SQLITE_HEAP_BYTES: i64 = 1024 * 1024 * 1024;
const TOO_BIG: &str = "SQLite value or row exceeds the 64 MiB size limit; select length(column) \
                       for the size of a large BLOB, or narrow the query";
const WAL_HINT: &str = "this database is in WAL mode, so SQLite must open or create its -wal \
                        and -shm files next to it: use a writable folder (copy the database, \
                        with its -wal file if there is one)";

struct Database {
    handle: *mut ffi::sqlite3,
    /// When the running query started; boxed so the progress handler's pointer stays valid.
    clock: Box<Cell<Instant>>,
    path: PathBuf,
}

/// Whether the file starts like a database in WAL mode: both version bytes of its header are 2.
fn is_wal(path: &Path) -> bool {
    let mut header = [0u8; 20];
    std::fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut header))
        .is_ok()
        && header.starts_with(b"SQLite format 3\0")
        && header[18..] == [2, 2]
}

impl Drop for Database {
    fn drop(&mut self) {
        // SAFETY: the handle came from sqlite3_open_v2 and every statement is finalized first.
        unsafe { ffi::sqlite3_close(self.handle) };
    }
}

struct Statement(*mut ffi::sqlite3_stmt);

impl Drop for Statement {
    fn drop(&mut self) {
        // SAFETY: the statement came from sqlite3_prepare_v2 and is finalized once.
        unsafe { ffi::sqlite3_finalize(self.0) };
    }
}

extern "C" fn past_deadline(clock: *mut c_void) -> c_int {
    // SAFETY: the pointer is the boxed clock owned by the Database, which outlives every
    // query on its connection.
    let clock = unsafe { &*(clock as *const Cell<Instant>) };
    c_int::from(clock.get().elapsed() >= DEADLINE)
}

extern "C" fn wait_for_lock(clock: *mut c_void, _attempt: c_int) -> c_int {
    // SAFETY: same connection-owned clock as the progress handler.
    let clock = unsafe { &*(clock as *const Cell<Instant>) };
    let left = DEADLINE.saturating_sub(clock.get().elapsed());
    if left.is_zero() {
        return 0;
    }
    std::thread::sleep(left.min(Duration::from_millis(25)));
    c_int::from(clock.get().elapsed() < DEADLINE)
}

fn rows_label(count: usize) -> String {
    if count == 1 {
        "1 row".into()
    } else {
        format!("{count} rows")
    }
}

fn result_too_large() -> Error {
    failed("query result exceeds the buffering limit (16 MiB or 250,000 lines); narrow it with WHERE or LIMIT")
}

/// SQLite selected the first statement and located its end. Scan only the tail: preparing
/// another statement to inspect it could itself run a PRAGMA.
fn check_tail(mut tail: &str) -> Result<()> {
    loop {
        tail = tail.trim_start_matches([' ', '\t', '\n', '\r', '\x0c', '\u{feff}', ';']);
        if tail.is_empty() {
            return Ok(());
        }
        if tail.starts_with("--") {
            tail = tail.split_once('\n').map_or("", |(_, rest)| rest);
        } else if let Some(comment) = tail.strip_prefix("/*") {
            tail = comment
                .split_once("*/")
                .ok_or_else(|| input("unfinished comment after statement"))?
                .1;
        } else {
            return Err(input("one statement per call"));
        }
    }
}

#[derive(Default)]
struct ResultSize {
    bytes: usize,
    lines: usize,
}

impl ResultSize {
    fn add(&mut self, bytes: usize, lines: usize) -> Result<()> {
        self.bytes = self.bytes.saturating_add(bytes);
        self.lines = self.lines.saturating_add(lines);
        if self.bytes > RESULT_BYTES || self.lines > RESULT_LINES {
            return Err(result_too_large());
        }
        Ok(())
    }

    fn text(&mut self, value: &String) -> Result<()> {
        self.add(
            value.capacity(),
            value.bytes().filter(|&byte| byte == b'\n').count(),
        )
    }
}

impl Database {
    fn open(path: &Path) -> Result<Self> {
        if !path.is_file() {
            return Err(input(format!("{}: no such database", path.display())));
        }
        let name = CString::new(path.to_string_lossy().as_bytes())
            .map_err(|_| input("database path contains NUL"))?;
        let mut handle = std::ptr::null_mut();
        // SAFETY: valid C string and out-pointer; the handle is closed by Drop even on error.
        let code = unsafe {
            ffi::sqlite3_open_v2(
                name.as_ptr(),
                &mut handle,
                ffi::SQLITE_OPEN_READONLY,
                std::ptr::null(),
            )
        };
        let database = Self {
            handle,
            clock: Box::new(Cell::new(Instant::now())),
            path: path.to_path_buf(),
        };
        if code != ffi::SQLITE_OK {
            return Err(failed(format!(
                "{}: {}",
                path.display(),
                database.message()
            )));
        }
        // SAFETY: the boxed clock lives as long as the connection (both owned by `database`).
        unsafe {
            ffi::sqlite3_limit(handle, ffi::SQLITE_LIMIT_LENGTH, SQLITE_VALUE_BYTES);
            // Process-wide, and this is the only SQLite user of bykit.
            ffi::sqlite3_hard_heap_limit64(SQLITE_HEAP_BYTES);
            ffi::sqlite3_busy_handler(
                handle,
                Some(wait_for_lock),
                &*database.clock as *const Cell<Instant> as *mut c_void,
            );
            ffi::sqlite3_progress_handler(
                handle,
                1000,
                Some(past_deadline),
                &*database.clock as *const Cell<Instant> as *mut c_void,
            );
        }
        Ok(database)
    }

    fn message(&self) -> String {
        // SAFETY: sqlite3_errmsg returns a valid string owned by the connection.
        unsafe { CStr::from_ptr(ffi::sqlite3_errmsg(self.handle)) }
            .to_string_lossy()
            .into_owned()
    }

    fn query_error(&self, code: c_int, preparing: bool) -> Error {
        match code {
            ffi::SQLITE_BUSY | ffi::SQLITE_LOCKED => failed(format!(
                "{}; retry after the other transaction finishes",
                self.message()
            ))
            .with_reason("database_locked"),
            ffi::SQLITE_INTERRUPT => failed(format!(
                "query stopped after {}s (deadline); narrow it with WHERE or LIMIT",
                DEADLINE.as_secs()
            )),
            ffi::SQLITE_TOOBIG => failed(TOO_BIG),
            ffi::SQLITE_NOMEM => failed(format!(
                "SQLite ran out of memory (limit {} MiB); narrow it with WHERE or LIMIT",
                SQLITE_HEAP_BYTES >> 20
            )),
            // The sidecar files of a WAL database cannot be avoided (`immutable` is unsafe if
            // the database can change), so say what is missing.
            ffi::SQLITE_CANTOPEN | ffi::SQLITE_READONLY if is_wal(&self.path) => {
                failed(format!("{}; {WAL_HINT}", self.message()))
            }
            _ if preparing => input(self.message()),
            _ => failed(self.message()),
        }
    }

    fn prepare(&self, sql: &str) -> Result<Statement> {
        let text = CString::new(sql).map_err(|_| input("query contains NUL"))?;
        let mut statement = std::ptr::null_mut();
        let mut tail = std::ptr::null();
        // SAFETY: valid connection, C string and out-pointers.
        let code = unsafe {
            ffi::sqlite3_prepare_v2(self.handle, text.as_ptr(), -1, &mut statement, &mut tail)
        };
        let prepared = Statement(statement);
        if code != ffi::SQLITE_OK {
            return Err(self.query_error(code, true));
        }
        if statement.is_null() {
            return Err(input("empty query"));
        }
        // SAFETY: `tail` points into `text`, which is still alive.
        let rest = unsafe { CStr::from_ptr(tail) }.to_string_lossy();
        check_tail(&rest)?;
        // SAFETY: valid prepared statement.
        if unsafe { ffi::sqlite3_stmt_readonly(statement) } == 0 {
            return Err(input(
                "read-only: the statement could change the database (bykit sql never writes)",
            ));
        }
        Ok(prepared)
    }

    /// Column names, then rows of display cells. Each call has its own deadline.
    fn rows(&self, sql: &str, limit: usize) -> Result<(Vec<String>, Vec<Vec<String>>)> {
        self.clock.set(Instant::now());
        let statement = self.prepare(sql)?;
        let handle = statement.0;
        // SAFETY: valid statement; indexes stay below the column count.
        let columns = unsafe { ffi::sqlite3_column_count(handle) };
        let mut names = Vec::with_capacity(columns as usize);
        let mut size = ResultSize::default();
        size.add(names.capacity() * std::mem::size_of::<String>(), 1)?;
        for index in 0..columns {
            let name = unsafe {
                let name = ffi::sqlite3_column_name(handle, index);
                if name.is_null() {
                    String::new()
                } else {
                    CStr::from_ptr(name).to_string_lossy().into_owned()
                }
            };
            size.text(&name)?;
            names.push(name);
        }
        let mut rows = Vec::new();
        loop {
            // SAFETY: valid statement.
            match unsafe { ffi::sqlite3_step(handle) } {
                ffi::SQLITE_ROW => {
                    let mut row = Vec::with_capacity(columns as usize);
                    size.add(
                        std::mem::size_of::<Vec<String>>()
                            + row.capacity() * std::mem::size_of::<String>(),
                        1,
                    )?;
                    for index in 0..columns {
                        let value = cell(handle, index, limit)?;
                        size.text(&value)?;
                        row.push(value);
                    }
                    rows.push(row);
                }
                ffi::SQLITE_DONE => break,
                code => return Err(self.query_error(code, false)),
            }
        }
        Ok((names, rows))
    }
}

fn cell(statement: *mut ffi::sqlite3_stmt, index: c_int, limit: usize) -> Result<String> {
    // SAFETY: called while the statement is on a row; the text pointer is read before the
    // next step and its length comes from sqlite3_column_bytes.
    Ok(unsafe {
        match ffi::sqlite3_column_type(statement, index) {
            ffi::SQLITE_NULL => "NULL".into(),
            ffi::SQLITE_BLOB => format!(
                "<blob {} bytes>",
                ffi::sqlite3_column_bytes(statement, index)
            ),
            _ => {
                let text = ffi::sqlite3_column_text(statement, index);
                if text.is_null() {
                    return Err(failed("could not read SQLite text value"));
                }
                let length = ffi::sqlite3_column_bytes(statement, index) as usize;
                let bytes = std::slice::from_raw_parts(text, length);
                // One more character is enough to detect clipping, and each UTF-8
                // character (including invalid input interpreted lossily) takes at
                // most four input bytes.
                let bytes = if limit == usize::MAX {
                    if bytes.len() > RESULT_BYTES {
                        return Err(result_too_large());
                    }
                    bytes
                } else {
                    &bytes[..bytes.len().min((limit + 1) * 4)]
                };
                let value = String::from_utf8_lossy(bytes).replace(['\n', '\r', '\t'], " ");
                if value.chars().count() > limit {
                    let short: String = value.chars().take(limit).collect();
                    format!("{short}…")
                } else {
                    value
                }
            }
        }
    })
}

fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// `names` joined with `, `, at most `cap` of them, then `(+N more)`.
fn capped(names: &[String], cap: usize) -> String {
    let mut text = names
        .iter()
        .take(cap)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if names.len() > cap {
        text += &format!(" (+{} more)", names.len() - cap);
    }
    text
}

impl Database {
    fn tables(&self) -> Result<Vec<String>> {
        let (_, rows) = self.rows(
            "SELECT name FROM sqlite_schema WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite_%' ORDER BY name",
            CELL_CHARS,
        )?;
        Ok(rows.into_iter().map(|mut row| row.swap_remove(0)).collect())
    }

    fn columns(&self, table: &str) -> Result<Vec<String>> {
        let (_, rows) = self.rows(
            &format!(
                "SELECT name FROM pragma_table_info('{}')",
                table.replace('\'', "''")
            ),
            CELL_CHARS,
        )?;
        Ok(rows.into_iter().map(|mut row| row.swap_remove(0)).collect())
    }

    /// `message` with what would have worked: the tables for a missing table, the columns
    /// of the queried tables for a missing column. Lookups that fail add nothing.
    fn explain(&self, query: &str, message: String) -> String {
        if message.starts_with("no such table") {
            return match self.tables() {
                Ok(tables) if tables.is_empty() => format!("{message}; the database has no tables"),
                Ok(tables) => format!("{message}; tables: {}", capped(&tables, 12)),
                Err(_) => message,
            };
        }
        if !message.starts_with("no such column") {
            return message;
        }
        let pattern = regex::Regex::new(
            r#"(?i)\b(?:from|join)\s+(?:(?:\w+|"[^"]+")\.)?(\w+|"[^"]+"|`[^`]+`|\[[^\]]+\])"#,
        )
        .expect("constant regex");
        let mut seen = Vec::new();
        let mut parts = Vec::new();
        for capture in pattern.captures_iter(query) {
            let name = capture[1].trim_matches(['"', '`', '[', ']']).to_owned();
            if seen.contains(&name) {
                continue;
            }
            seen.push(name.clone());
            if let Ok(columns) = self.columns(&name) {
                if !columns.is_empty() {
                    parts.push(format!("{name}: {}", capped(&columns, 30)));
                }
            }
        }
        if parts.is_empty() {
            format!("{message}; see --schema")
        } else {
            format!("{message}; columns of {}", parts.join("; "))
        }
    }
}

/// No query lists tables and views with row counts; `schema` prints CREATE statements
/// (all, or the one named by `query`); otherwise `query` runs read-only.
pub fn run(path: &Path, query: Option<&str>, schema: bool) -> Result<String> {
    let database = Database::open(path)?;
    if schema {
        let sql = match query {
            Some(name) => {
                let name = name.replace('\'', "''");
                format!(
                    "WITH target AS (
                         SELECT name FROM sqlite_schema WHERE name = '{name}'
                         AND type IN ('table', 'view')
                     )
                     SELECT sql FROM sqlite_schema WHERE sql IS NOT NULL AND (
                         (name = '{name}' AND (type IN ('table', 'view')
                                             OR NOT EXISTS (SELECT 1 FROM target)))
                         OR (type IN ('index', 'trigger')
                             AND tbl_name COLLATE NOCASE IN (SELECT name FROM target))
                     )
                     ORDER BY name, type"
                )
            }
            None => {
                "SELECT sql FROM sqlite_schema WHERE sql IS NOT NULL ORDER BY name, type".into()
            }
        };
        // Schema text is not cut to the cell limit: one CREATE per line, read whole.
        let (_, rows) = database.rows(&sql, usize::MAX)?;
        if rows.is_empty() {
            let message = match query {
                Some(name) => format!("no such table: {name}"),
                None => "no such table".to_owned(),
            };
            return Err(input(database.explain("", message)));
        }
        return Ok(rows
            .into_iter()
            .map(|row| format!("{};", row[0]))
            .collect::<Vec<_>>()
            .join("\n"));
    }
    let Some(query) = query else {
        let (_, names) = database.rows(
            "SELECT name, type FROM sqlite_schema WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite_%' ORDER BY name",
            CELL_CHARS,
        )?;
        let mut lines = vec![format!("{} tables and views", names.len())];
        for row in names {
            let kind = if row[1] == "view" { " (view)" } else { "" };
            // A table too large (or a view too slow) to count is listed, not fatal.
            let count = match database.rows(
                &format!("SELECT count(*) FROM {}", quoted(&row[0])),
                CELL_CHARS,
            ) {
                Ok((_, count)) => count[0][0]
                    .parse()
                    .map(rows_label)
                    .unwrap_or_else(|_| format!("{} rows", count[0][0])),
                Err(Error { message, .. }) if message.contains("deadline") => {
                    "rows not counted (too slow)".into()
                }
                Err(error) => return Err(error),
            };
            lines.push(format!("{}{kind}  {count}", row[0]));
        }
        return Ok(lines.join("\n"));
    };
    let (names, rows) = database.rows(query, CELL_CHARS).map_err(|error| Error {
        message: database.explain(query, error.message),
        ..error
    })?;
    let mut lines = vec![names.join(" | ")];
    let count = rows.len();
    lines.extend(rows.into_iter().map(|row| row.join(" | ")));
    lines.push(rows_label(count));
    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(versions: [u8; 2]) -> Vec<u8> {
        let mut bytes = b"SQLite format 3\0".to_vec();
        bytes.resize(100, 0);
        bytes[18..20].copy_from_slice(&versions);
        bytes
    }

    #[test]
    fn a_wal_database_is_told_by_its_header() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.db");
        std::fs::write(&path, header([2, 2])).unwrap();
        assert!(is_wal(&path));
        std::fs::write(&path, header([1, 1])).unwrap();
        assert!(!is_wal(&path));
        std::fs::write(&path, b"this is long enough but not a database").unwrap();
        assert!(!is_wal(&path));
        std::fs::write(&path, b"short").unwrap();
        assert!(!is_wal(&path));
        assert!(!is_wal(&dir.path().join("missing.db")));
    }

    #[test]
    fn errors_name_what_to_do() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.db");
        std::fs::write(&path, header([2, 2])).unwrap();
        let database = Database::open(&path).unwrap();
        let error = database.query_error(ffi::SQLITE_TOOBIG, false);
        assert_eq!(error.code, 1);
        assert!(error.message.contains("length(column)"), "{error:?}");
        let error = database.query_error(ffi::SQLITE_NOMEM, true);
        assert_eq!(error.code, 1);
        assert!(error.message.contains("1024 MiB"), "{error:?}");
        // A WAL database that cannot get its sidecar files is not a usage error.
        let error = database.query_error(ffi::SQLITE_CANTOPEN, true);
        assert_eq!(error.code, 1);
        assert!(error.message.contains("-wal and -shm"), "{error:?}");
        let error = database.query_error(ffi::SQLITE_READONLY, false);
        assert!(error.message.contains("-wal and -shm"), "{error:?}");
        // Other databases keep the plain message.
        let plain = dir.path().join("plain.db");
        std::fs::write(&plain, header([1, 1])).unwrap();
        let database = Database::open(&plain).unwrap();
        let error = database.query_error(ffi::SQLITE_CANTOPEN, false);
        assert!(!error.message.contains("-wal and -shm"), "{error:?}");
    }
}
