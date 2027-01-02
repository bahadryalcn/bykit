//! Read-only SQLite queries. The database is opened read-only, a statement that could
//! write is refused before it runs, and every query has its own deadline.
mod inspect;
pub use inspect::discover;

use crate::{failed, input, Error, Result};
use libsqlite3_sys as ffi;
use std::{
    cell::Cell,
    ffi::{c_char, c_int, c_void, CStr, CString},
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const LOCK_LIMIT: Duration = Duration::from_secs(5);
const DEFAULT_SECONDS: u64 = 30;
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

struct QueryClock {
    start: Cell<Instant>,
    limit: Cell<Duration>,
}

impl QueryClock {
    fn new() -> Self {
        Self {
            start: Cell::new(Instant::now()),
            limit: Cell::new(Duration::from_secs(DEFAULT_SECONDS)),
        }
    }
}

struct Database {
    handle: *mut ffi::sqlite3,
    /// When the running query started; boxed so the progress handler's pointer stays valid.
    clock: Box<QueryClock>,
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
    let clock = unsafe { &*(clock as *const QueryClock) };
    c_int::from(clock.start.get().elapsed() >= clock.limit.get())
}

extern "C" fn wait_for_lock(clock: *mut c_void, _attempt: c_int) -> c_int {
    // SAFETY: same connection-owned clock as the progress handler.
    let clock = unsafe { &*(clock as *const QueryClock) };
    let lock_limit = LOCK_LIMIT.min(clock.limit.get());
    let left = lock_limit.saturating_sub(clock.start.get().elapsed());
    if left.is_zero() {
        return 0;
    }
    std::thread::sleep(left.min(Duration::from_millis(25)));
    c_int::from(clock.start.get().elapsed() < lock_limit)
}

fn rows_label(count: usize) -> String {
    if count == 1 {
        "1 row".into()
    } else {
        format!("{count} rows")
    }
}

unsafe extern "C" fn read_only_authorizer(
    _ctx: *mut c_void,
    action: c_int,
    arg1: *const c_char,
    arg2: *const c_char,
    _db_name: *const c_char,
    _trigger_or_view: *const c_char,
) -> c_int {
    match action {
        ffi::SQLITE_SELECT | ffi::SQLITE_READ | ffi::SQLITE_FUNCTION | ffi::SQLITE_RECURSIVE => {
            ffi::SQLITE_OK
        }
        ffi::SQLITE_PRAGMA => {
            if arg1.is_null() {
                return ffi::SQLITE_DENY;
            }
            // SAFETY: SQLite passes a valid NUL-terminated UTF-8 pragma name.
            let Ok(name) = CStr::from_ptr(arg1).to_str() else {
                return ffi::SQLITE_DENY;
            };
            let lower = name.to_ascii_lowercase();
            let allowed_inspection = matches!(
                lower.as_str(),
                "table_info"
                    | "table_xinfo"
                    | "table_list"
                    | "index_list"
                    | "index_info"
                    | "index_xinfo"
                    | "foreign_key_list"
                    | "database_list"
                    | "collation_list"
                    | "compile_options"
                    | "function_list"
                    | "module_list"
                    | "pragma_list"
                    | "quick_check"
                    | "integrity_check"
                    | "foreign_key_check"
            );
            let allowed_getter = arg2.is_null()
                && matches!(
                    lower.as_str(),
                    "encoding"
                        | "journal_mode"
                        | "page_size"
                        | "page_count"
                        | "freelist_count"
                        | "schema_version"
                        | "user_version"
                        | "application_id"
                        | "data_version"
                        | "auto_vacuum"
                );
            if allowed_inspection || allowed_getter {
                ffi::SQLITE_OK
            } else {
                ffi::SQLITE_DENY
            }
        }
        _ => ffi::SQLITE_DENY,
    }
}

/// Match SQLite's optional math extension, including its numeric text coercion.
/// Converting integer arguments through f64 would round values above 2^53.
unsafe extern "C" fn sql_floor(
    context: *mut ffi::sqlite3_context,
    _argc: c_int,
    argv: *mut *mut ffi::sqlite3_value,
) {
    // SAFETY: SQLite supplies a valid context and one protected value for this
    // unary function. Neither pointer escapes the callback.
    unsafe {
        let value = *argv;
        match ffi::sqlite3_value_numeric_type(value) {
            ffi::SQLITE_INTEGER => {
                ffi::sqlite3_result_int64(context, ffi::sqlite3_value_int64(value))
            }
            ffi::SQLITE_FLOAT => {
                ffi::sqlite3_result_double(context, ffi::sqlite3_value_double(value).floor())
            }
            _ => ffi::sqlite3_result_null(context),
        }
    }
}

/// The name in a `PRAGMA NAME` that reads a setting which every connection has for itself.
fn connection_setting(sql: &str) -> Option<&str> {
    let sql = sql.trim().trim_end_matches(';').trim_end();
    let word = sql.get(..6)?;
    let name = sql[6..].trim_start();
    let name = name.rsplit('.').next().unwrap_or(name);
    let settings = "automatic_index busy_timeout cache_size foreign_keys locking_mode mmap_size \
                    query_only recursive_triggers secure_delete synchronous temp_store \
                    wal_autocheckpoint";
    (word.eq_ignore_ascii_case("pragma")
        && settings
            .split_ascii_whitespace()
            .any(|setting| setting.eq_ignore_ascii_case(name)))
    .then_some(name)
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
    fn tabular_extension(path: &Path) -> Option<String> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        matches!(ext.as_str(), "csv" | "jsonl" | "ndjson").then_some(ext)
    }

    fn open(path: &Path) -> Result<Self> {
        if !path.is_file() {
            let place = if !path.exists() {
                crate::files::looked_in(path)
            } else {
                String::new()
            };
            return Err(input(format!(
                "{}: no such database{place}",
                path.display()
            )));
        }
        if let Some(ext) = Self::tabular_extension(path) {
            return Self::open_tabular(path, &ext);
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
            clock: Box::new(QueryClock::new()),
            path: path.to_path_buf(),
        };
        if code != ffi::SQLITE_OK {
            return Err(failed(format!(
                "{}: {}",
                path.display(),
                database.message()
            )));
        }
        database.configure()?;
        Ok(database)
    }

    fn configure(&self) -> Result<()> {
        // SAFETY: the boxed clock lives as long as the connection (both owned by `self`).
        unsafe {
            ffi::sqlite3_limit(self.handle, ffi::SQLITE_LIMIT_LENGTH, SQLITE_VALUE_BYTES);
            // Never allow ATTACH DATABASE (neither filesystem paths nor :memory:).
            ffi::sqlite3_limit(self.handle, ffi::SQLITE_LIMIT_ATTACHED, 0);
            // Process-wide, and this is the only SQLite user of bykit.
            ffi::sqlite3_hard_heap_limit64(SQLITE_HEAP_BYTES);
            ffi::sqlite3_busy_handler(
                self.handle,
                Some(wait_for_lock),
                &*self.clock as *const QueryClock as *mut c_void,
            );
            ffi::sqlite3_progress_handler(
                self.handle,
                1000,
                Some(past_deadline),
                &*self.clock as *const QueryClock as *mut c_void,
            );
            // Register the pure fallback on this connection only. No extension loading.
            if ffi::sqlite3_compileoption_used(c"ENABLE_MATH_FUNCTIONS".as_ptr()) == 0 {
                let code = ffi::sqlite3_create_function_v2(
                    self.handle,
                    c"floor".as_ptr(),
                    1,
                    ffi::SQLITE_UTF8 | ffi::SQLITE_DETERMINISTIC | ffi::SQLITE_INNOCUOUS,
                    std::ptr::null_mut(),
                    Some(sql_floor),
                    None,
                    None,
                    None,
                );
                if code != ffi::SQLITE_OK {
                    return Err(self.query_error(code, false));
                }
            }
        }
        Ok(())
    }

    /// Enforce an allowlist SQLite authorizer so user SQL can never mutate state,
    /// attach external files, or toggle mutating PRAGMAs (even on in-memory CSV/JSONL DBs).
    fn lock_read_only(&self) -> Result<()> {
        // A virtual table such as an R*Tree prepares its own writes when it is first used, and
        // the authorizer would refuse them. So each one is used once before, which writes
        // nothing. One that cannot be used says so when it is read.
        let (_, tables) = self.rows(
            "SELECT name FROM sqlite_schema WHERE type = 'table' AND sql LIKE 'create virtual %'",
            usize::MAX,
        )?;
        for table in tables {
            let _ = self.prepare(&format!("SELECT 1 FROM {} LIMIT 0", quoted(&table[0])));
        }
        // SAFETY: valid connection handle and extern "C" callback.
        let code = unsafe {
            ffi::sqlite3_set_authorizer(
                self.handle,
                Some(read_only_authorizer),
                std::ptr::null_mut(),
            )
        };
        if code != ffi::SQLITE_OK {
            return Err(self.query_error(code, false));
        }
        Ok(())
    }

    /// Load a `.csv`, `.jsonl` or `.ndjson` file into an in-memory SQLite table named `data`,
    /// then lock the connection with `PRAGMA query_only = ON`.
    fn open_tabular(path: &Path, ext: &str) -> Result<Self> {
        let size = std::fs::metadata(path)?.len();
        if size > SQLITE_VALUE_BYTES as u64 {
            return Err(failed(format!(
                "{}: file exceeds the 64 MiB limit for in-memory SQL",
                path.display()
            )));
        }
        let text =
            std::fs::read_to_string(path).map_err(|e| input(format!("{}: {e}", path.display())))?;
        let mut handle = std::ptr::null_mut();
        let mem = c":memory:";
        // SAFETY: valid C string and out-pointer; handle closed by Drop even on error.
        let code = unsafe {
            ffi::sqlite3_open_v2(
                mem.as_ptr(),
                &mut handle,
                ffi::SQLITE_OPEN_READWRITE | ffi::SQLITE_OPEN_CREATE | ffi::SQLITE_OPEN_MEMORY,
                std::ptr::null(),
            )
        };
        let database = Self {
            handle,
            clock: Box::new(QueryClock::new()),
            path: path.to_path_buf(),
        };
        if code != ffi::SQLITE_OK {
            return Err(failed(database.message()));
        }
        database.configure()?;
        let (columns, rows) = if ext == "csv" {
            parse_csv(&text)?
        } else {
            parse_jsonl(&text, path)?
        };
        database.load_table(&columns, &rows)?;
        database.exec("PRAGMA query_only = ON")?;
        Ok(database)
    }

    fn exec(&self, sql: &str) -> Result<()> {
        let text = CString::new(sql).map_err(|_| input("query contains NUL"))?;
        // SAFETY: valid handle and NUL-terminated SQL.
        let code = unsafe {
            ffi::sqlite3_exec(
                self.handle,
                text.as_ptr(),
                None,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if code != ffi::SQLITE_OK {
            return Err(self.query_error(code, false));
        }
        Ok(())
    }

    fn load_table(&self, columns: &[String], rows: &[Vec<CellValue>]) -> Result<()> {
        let quoted: Vec<String> = columns
            .iter()
            .map(|c| format!("\"{}\"", c.replace('"', "\"\"")))
            .collect();
        self.exec(&format!("CREATE TABLE data ({})", quoted.join(", ")))?;
        if rows.is_empty() {
            return Ok(());
        }
        self.exec("BEGIN")?;
        let placeholders = vec!["?"; columns.len()].join(", ");
        let insert = CString::new(format!("INSERT INTO data VALUES ({placeholders})"))
            .map_err(|_| input("query contains NUL"))?;
        let mut raw = std::ptr::null_mut();
        // SAFETY: valid handle, C string and out-pointer.
        let code = unsafe {
            ffi::sqlite3_prepare_v2(
                self.handle,
                insert.as_ptr(),
                -1,
                &mut raw,
                std::ptr::null_mut(),
            )
        };
        let stmt = Statement(raw);
        if code != ffi::SQLITE_OK {
            return Err(self.query_error(code, false));
        }
        for row in rows {
            // SAFETY: stmt is prepared and finalized by Drop.
            unsafe {
                ffi::sqlite3_reset(stmt.0);
                ffi::sqlite3_clear_bindings(stmt.0);
            }
            for (idx, value) in row.iter().enumerate() {
                let col = c_int::try_from(idx + 1).map_err(|_| failed("too many columns"))?;
                // SAFETY: col is 1-based within parameter count; SQLITE_TRANSIENT copies text.
                let rc = unsafe {
                    match value {
                        CellValue::Null => ffi::sqlite3_bind_null(stmt.0, col),
                        CellValue::Int(n) => ffi::sqlite3_bind_int64(stmt.0, col, *n),
                        CellValue::Real(f) => ffi::sqlite3_bind_double(stmt.0, col, *f),
                        CellValue::Text(s) => ffi::sqlite3_bind_text(
                            stmt.0,
                            col,
                            s.as_ptr().cast(),
                            c_int::try_from(s.len()).map_err(|_| failed(TOO_BIG))?,
                            ffi::SQLITE_TRANSIENT(),
                        ),
                    }
                };
                if rc != ffi::SQLITE_OK {
                    return Err(self.query_error(rc, false));
                }
            }
            // SAFETY: stmt is bound and ready to step.
            let step = unsafe { ffi::sqlite3_step(stmt.0) };
            if step != ffi::SQLITE_DONE {
                return Err(self.query_error(step, false));
            }
        }
        drop(stmt);
        self.exec("COMMIT")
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
                "query stopped after {}s (deadline); narrow it with WHERE or LIMIT, or use bykit sql --timeout N (seconds, 0 disables execution deadline) for an explicit query",
                self.clock.limit.get().as_secs()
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
        if code == ffi::SQLITE_AUTH {
            // The value of this connection would say nothing about the program's own.
            if let Some(name) = connection_setting(sql) {
                return Err(input(format!(
                    "{name} is set by each connection and not stored in the database: see where the program opens it"
                )));
            }
            return Err(input(
                "read-only: the statement could change the database (bykit sql never writes)",
            ));
        }
        if code != ffi::SQLITE_OK {
            return Err(self.query_error(code, true));
        }
        if statement.is_null() {
            return Err(input("empty query"));
        }
        // SAFETY: `tail` points into `text`, which is still alive.
        let rest = unsafe { CStr::from_ptr(tail) }.to_string_lossy();
        check_tail(&rest)?;
        // SQLite does not call `PRAGMA journal_mode` a read, also without a value. Of the
        // pragmas, the authorizer only lets those through that read.
        let pragma = sql
            .trim_start()
            .get(..6)
            .is_some_and(|word| word.eq_ignore_ascii_case("pragma"));
        // SAFETY: valid prepared statement.
        if !pragma && unsafe { ffi::sqlite3_stmt_readonly(statement) } == 0 {
            return Err(input(
                "read-only: the statement could change the database (bykit sql never writes)",
            ));
        }
        Ok(prepared)
    }

    /// Column names, then rows of display cells. Each call has its own deadline.
    fn rows(&self, sql: &str, limit: usize) -> Result<(Vec<String>, Vec<Vec<String>>)> {
        self.clock.start.set(Instant::now());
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

fn schema_text(database: &Database, query: Option<&str>) -> Result<String> {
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
        None => "SELECT sql FROM sqlite_schema WHERE sql IS NOT NULL ORDER BY name, type".into(),
    };
    // Schema text is not cut to the cell limit: one CREATE per line, read whole.
    let (_, rows) = database.rows(&sql, usize::MAX)?;
    if rows.is_empty() {
        if query
            .and_then(|s| s.split_whitespace().next())
            .is_some_and(|word| {
                ["SELECT", "WITH", "PRAGMA", "EXPLAIN"]
                    .iter()
                    .any(|s| word.eq_ignore_ascii_case(s))
            })
        {
            return Err(input("Schema mode expects a table name. Omit schema to run SQL, or omit the query to list all definitions."));
        }
        let message = match query {
            Some(name) => format!("no such table: {name}"),
            None => "no such table".to_owned(),
        };
        return Err(input(database.explain("", message)));
    }
    Ok(rows
        .into_iter()
        .map(|row| format!("{};", row[0]))
        .collect::<Vec<_>>()
        .join("\n"))
}

/// Inspection and schema both interpret the argument as a table name.
/// Without either flag, run a query or list tables and views.
pub fn run(
    path: &Path,
    query: Option<&str>,
    schema: bool,
    inspect: bool,
    profile: bool,
    timeout: Option<u64>,
) -> Result<String> {
    if timeout.is_some() && (query.is_none() || schema || profile || inspect) {
        return Err(input("timeout requires an explicit SQL query"));
    }
    if profile {
        if schema || inspect {
            return Err(input("use profile alone, without schema or inspect"));
        }
        return inspect::profile(path, query);
    }
    if inspect {
        return inspect::inspect(path, query, schema);
    }
    let database = Database::open(path)?;
    database.lock_read_only()?;
    if let Some(seconds) = timeout {
        database.clock.limit.set(if seconds == 0 {
            Duration::MAX
        } else {
            Duration::from_secs(seconds)
        });
    }
    if schema {
        return schema_text(&database, query);
    }
    let Some(query) = query else {
        let (_, names) = database.rows(
            "SELECT name, type FROM sqlite_schema WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite_%' ORDER BY name",
            CELL_CHARS,
        )?;
        // A single one is named for what it is: `1 table` or `1 view`.
        let mut lines = vec![match names.as_slice() {
            [only] => format!("1 {}", only[1]),
            _ => format!("{} tables and views", names.len()),
        }];
        let (mut counted, mut problem) = (names.is_empty(), None);
        for row in names {
            let kind = if row[1] == "view" { " (view)" } else { "" };
            // A table too large (or a view too slow) to count is listed, not fatal.
            let count = match database.rows(
                &format!("SELECT count(*) FROM {}", quoted(&row[0])),
                CELL_CHARS,
            ) {
                Ok((_, count)) => {
                    counted = true;
                    count[0][0]
                        .parse()
                        .map(rows_label)
                        .unwrap_or_else(|_| format!("{} rows", count[0][0]))
                }
                Err(Error { message, .. }) if message.contains("deadline") => {
                    counted = true;
                    "rows not counted (too slow)".into()
                }
                // A view of a table that is gone must not hide the others.
                Err(error) => {
                    let count = format!("rows not counted ({})", error.message);
                    problem.get_or_insert(error);
                    count
                }
            };
            lines.push(format!("{}{kind}  {count}", row[0]));
        }
        if let (false, Some(error)) = (counted, problem) {
            return Err(error);
        }
        return Ok(lines.join("\n"));
    };
    let (names, rows) = database.rows(query, CELL_CHARS).map_err(|error| Error {
        message: database.explain(query, error.message),
        ..error
    })?;
    // Neither cells (`cell` flattens them) nor these names hold a tab, so a tab separates
    // columns exactly and costs fewer tokens than ` | `.
    let names: Vec<_> = names.iter().map(|name| name.replace('\t', " ")).collect();
    let mut lines = vec![names.join("\t")];
    let count = rows.len();
    lines.extend(rows.into_iter().map(|row| row.join("\t")));
    lines.push(rows_label(count));
    Ok(lines.join("\n"))
}

enum CellValue {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
}

/// Deduplicate and sanitize column names (`""` -> `col_N`, duplicates -> `name_2`, ...).
fn normalize_columns(raw: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashMap::<String, usize>::new();
    raw.into_iter()
        .enumerate()
        .map(|(i, name)| {
            let base = if name.trim().is_empty() {
                format!("col_{}", i + 1)
            } else {
                name
            };
            let count = seen.entry(base.clone()).or_insert(0);
            *count += 1;
            if *count == 1 {
                base
            } else {
                format!("{base}_{count}")
            }
        })
        .collect()
}

/// RFC 4180 CSV parser: header row defines columns, remaining rows become TEXT/NULL cells.
fn parse_csv(text: &str) -> Result<(Vec<String>, Vec<Vec<CellValue>>)> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut records: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut chars = text.chars().peekable();
    let mut in_quotes = false;
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' if field.is_empty() => in_quotes = true,
                ',' => {
                    row.push(std::mem::take(&mut field));
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(std::mem::take(&mut field));
                    records.push(std::mem::take(&mut row));
                }
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    records.push(std::mem::take(&mut row));
                }
                _ => field.push(c),
            }
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        records.push(row);
    }
    if records.is_empty() {
        return Err(input("CSV file is empty"));
    }
    let header = records.remove(0);
    let width = header.len();
    let columns = normalize_columns(header);
    let rows = records
        .into_iter()
        .filter(|r| !(r.len() == 1 && r[0].is_empty()))
        .map(|mut r| {
            r.truncate(width);
            let mut cells: Vec<CellValue> = r.into_iter().map(CellValue::Text).collect();
            while cells.len() < width {
                cells.push(CellValue::Null);
            }
            cells
        })
        .collect();
    Ok((columns, rows))
}

/// JSONL/NDJSON parser: object keys become columns in first-seen order; scalar lines use `value`.
fn parse_jsonl(text: &str, path: &Path) -> Result<(Vec<String>, Vec<Vec<CellValue>>)> {
    let mut parsed = Vec::new();
    let mut all_objects = true;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let val: serde_json::Value = serde_json::from_str(trimmed).map_err(|e| {
            input(format!(
                "{}: invalid JSON at line {}: {e}",
                path.display(),
                idx + 1
            ))
        })?;
        if !val.is_object() {
            all_objects = false;
        }
        parsed.push(val);
    }
    if parsed.is_empty() {
        return Err(input("JSONL file is empty"));
    }
    let to_cell = |v: &serde_json::Value| match v {
        serde_json::Value::Null => CellValue::Null,
        serde_json::Value::Bool(b) => CellValue::Int(i64::from(*b)),
        serde_json::Value::Number(n) => n
            .as_i64()
            .map(CellValue::Int)
            // SQLite has no such integer, and a real would make different ids equal.
            .or_else(|| n.as_u64().map(|n| CellValue::Text(n.to_string())))
            .or_else(|| n.as_f64().map(CellValue::Real))
            .unwrap_or_else(|| CellValue::Text(n.to_string())),
        serde_json::Value::String(s) => CellValue::Text(s.clone()),
        other => CellValue::Text(other.to_string()),
    };
    if !all_objects {
        let rows = parsed.iter().map(|v| vec![to_cell(v)]).collect();
        return Ok((vec!["value".into()], rows));
    }
    let mut columns: Vec<String> = Vec::new();
    let mut index = std::collections::HashMap::<String, usize>::new();
    for val in &parsed {
        if let Some(map) = val.as_object() {
            for key in map.keys() {
                if !index.contains_key(key) {
                    index.insert(key.clone(), columns.len());
                    columns.push(key.clone());
                }
            }
        }
    }
    if columns.is_empty() {
        columns.push("value".into());
        let rows = parsed.iter().map(|v| vec![to_cell(v)]).collect();
        return Ok((columns, rows));
    }
    let rows = parsed
        .iter()
        .map(|val| {
            let map = val.as_object().expect("checked object");
            columns
                .iter()
                .map(|key| map.get(key).map_or(CellValue::Null, to_cell))
                .collect()
        })
        .collect();
    Ok((columns, rows))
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
