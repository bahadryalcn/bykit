//! Read-only SQLite queries. The database is opened read-only, a statement that could
//! write is refused before it runs, and every query has its own deadline.
use crate::{failed, input, Error, Result};
use libsqlite3_sys as ffi;
use std::{
    cell::Cell,
    ffi::{c_int, c_void, CStr, CString},
    path::Path,
    time::{Duration, Instant},
};

const DEADLINE: Duration = Duration::from_secs(5);
const CELL_CHARS: usize = 200;

struct Database {
    handle: *mut ffi::sqlite3,
    /// When the running query started; boxed so the progress handler's pointer stays valid.
    clock: Box<Cell<Instant>>,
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

fn rows_label(count: usize) -> String {
    if count == 1 {
        "1 row".into()
    } else {
        format!("{count} rows")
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
            ffi::sqlite3_busy_timeout(handle, 1000);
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
            return Err(input(self.message()));
        }
        if statement.is_null() {
            return Err(input("empty query"));
        }
        // SAFETY: `tail` points into `text`, which is still alive.
        let rest = unsafe { CStr::from_ptr(tail) }.to_string_lossy();
        if !rest.trim().trim_matches(';').trim().is_empty() {
            return Err(input("one statement per call"));
        }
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
        let names = (0..columns)
            .map(|index| unsafe {
                let name = ffi::sqlite3_column_name(handle, index);
                if name.is_null() {
                    String::new()
                } else {
                    CStr::from_ptr(name).to_string_lossy().into_owned()
                }
            })
            .collect();
        let mut rows = Vec::new();
        loop {
            // SAFETY: valid statement.
            match unsafe { ffi::sqlite3_step(handle) } {
                ffi::SQLITE_ROW => {
                    rows.push((0..columns).map(|i| cell(handle, i, limit)).collect())
                }
                ffi::SQLITE_DONE => break,
                ffi::SQLITE_INTERRUPT => {
                    return Err(failed(format!(
                        "query stopped after {}s (deadline); narrow it with WHERE or LIMIT",
                        DEADLINE.as_secs()
                    )))
                }
                _ => return Err(failed(self.message())),
            }
        }
        Ok((names, rows))
    }
}

fn cell(statement: *mut ffi::sqlite3_stmt, index: c_int, limit: usize) -> String {
    // SAFETY: called while the statement is on a row; the text pointer is read before the
    // next step and its length comes from sqlite3_column_bytes.
    unsafe {
        match ffi::sqlite3_column_type(statement, index) {
            ffi::SQLITE_NULL => "NULL".into(),
            ffi::SQLITE_BLOB => format!(
                "<blob {} bytes>",
                ffi::sqlite3_column_bytes(statement, index)
            ),
            _ => {
                let text = ffi::sqlite3_column_text(statement, index);
                let length = ffi::sqlite3_column_bytes(statement, index) as usize;
                if text.is_null() {
                    return String::new();
                }
                let bytes = std::slice::from_raw_parts(text, length);
                let value = String::from_utf8_lossy(bytes).replace(['\n', '\r', '\t'], " ");
                if value.chars().count() > limit {
                    let short: String = value.chars().take(limit).collect();
                    format!("{short}…")
                } else {
                    value
                }
            }
        }
    }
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
        let filter = query
            .map(|name| format!(" AND name = '{}'", name.replace('\'', "''")))
            .unwrap_or_default();
        // Schema text is not cut to the cell limit: one CREATE per line, read whole.
        let (_, rows) = database.rows(
            &format!("SELECT sql FROM sqlite_schema WHERE sql IS NOT NULL{filter} ORDER BY name"),
            usize::MAX,
        )?;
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
    lines.extend(rows.iter().map(|row| row.join(" | ")));
    lines.push(rows_label(rows.len()));
    Ok(lines.join("\n"))
}
