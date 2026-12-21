use super::*;

// Each COUNT(DISTINCT ...) can need its own temporary index.
const MAX_COLUMNS: usize = 64;
const CLASSES: [&str; 5] = ["null", "integer", "real", "text", "blob"];

fn identifier<'a>(name: &'a CStr, mode: &str) -> Result<&'a str> {
    if name.to_bytes().len() > 1024 {
        return Err(input(format!(
            "{mode} requires identifiers up to 1024 bytes"
        )));
    }
    name.to_str()
        .map_err(|_| input(format!("{mode} requires UTF-8 identifiers")))
}

fn label(name: &str) -> String {
    if name.is_empty()
        || name.trim() != name
        || name.contains('|')
        || name.contains(char::is_control)
    {
        format!("{name:?}")
    } else {
        name.to_owned()
    }
}

// Use the PRAGMA directly: a user table named pragma_table_list can shadow
// the table-valued function. Never use a clipped display cell as an identifier.
fn ordinary_tables(
    db: &Database,
    requested: Option<&str>,
    mode: &str,
    limit: usize,
) -> Result<(Vec<String>, bool)> {
    let statement = db.prepare("PRAGMA main.table_list")?;
    let mut selected = Vec::new();
    loop {
        // SAFETY: the statement stays live, and table_list columns 1 and 2
        // are the name and kind. Copy the name before advancing the cursor.
        let name = unsafe {
            match ffi::sqlite3_step(statement.0) {
                ffi::SQLITE_DONE => break,
                ffi::SQLITE_ROW => (),
                code => return Err(db.query_error(code, false)),
            }
            if cell(statement.0, 2, CELL_CHARS)? != "table" {
                continue;
            }
            let ptr = ffi::sqlite3_column_text(statement.0, 1);
            if ptr.is_null() {
                return Err(failed("could not read table name"));
            }
            CStr::from_ptr(ptr.cast())
        };
        if name.to_bytes().starts_with(b"sqlite_")
            || requested.is_some_and(|s| !s.as_bytes().eq_ignore_ascii_case(name.to_bytes()))
        {
            continue;
        }
        if selected.len() == limit {
            return Ok((selected, true));
        }
        selected.push(identifier(name, mode)?.to_owned());
        if requested.is_some() {
            break;
        }
    }
    if selected.is_empty() {
        return Err(input(format!(
            "no matching ordinary table; {mode} excludes views and virtual tables"
        )));
    }
    Ok((selected, false))
}

fn select_table(db: &Database, requested: Option<&str>, mode: &str) -> Result<String> {
    let (mut tables, more) = ordinary_tables(db, requested, mode, 1)?;
    if more {
        return Err(input(format!(
            "multiple tables; select one with --{mode} TABLE"
        )));
    }
    Ok(tables.remove(0))
}

/// Exact storage class counts and SQLite COUNT(DISTINCT) for one ordinary table.
pub(super) fn inspect(path: &Path, table: Option<&str>, schema: bool) -> Result<String> {
    let db = Database::open(path)?;
    // Keep distinct indexes under SQLite's heap limit, and hold one read
    // snapshot across table selection, column discovery and aggregation.
    db.exec("PRAGMA temp_store = MEMORY; BEGIN")?;
    let name = select_table(&db, table, "inspect")?;
    let source = format!("main.{}", quoted(&name));
    // Read column names without fetching any data, defaults or schema SQL.
    let statement = db.prepare(&format!("SELECT * FROM {source} LIMIT 0"))?;
    let names = column_names(&statement, "inspect")?;
    let mut sql = String::from("SELECT count(*)");
    for column in &names {
        let column = quoted(column);
        for class in CLASSES {
            sql += &format!(", count(*) FILTER (WHERE typeof(t.{column}) = '{class}')");
        }
        sql += &format!(", count(DISTINCT t.{column})");
    }
    sql += &format!(" FROM {source} AS t");
    let (_, rows) = db
        .rows(&sql, CELL_CHARS)
        .map_err(|error| evaluation_error(&db, error, "inspect"))?;
    let row = &rows[0];
    let count = row[0].parse().map_err(|_| failed("invalid row count"))?;
    let mut lines = vec![
        format!("{}  {}", label(&name), rows_label(count)),
        "column | counts (omitted=0) | distinct (non-null)".to_owned(),
    ];
    let (groups, _) = row[1..].as_chunks::<{ CLASSES.len() + 1 }>();
    for (column, counts) in names.iter().zip(groups) {
        let mut line = format!("{} |", label(column));
        for (class, value) in CLASSES.iter().zip(counts) {
            if value != "0" {
                line.push_str(&format!(" {class}={value}"));
            }
        }
        if count == 0 {
            line.push_str(" none");
        }
        line.push_str(&format!(" | {}", counts[CLASSES.len()]));
        lines.push(line);
    }
    if schema {
        // Only explicit --schema may include DDL (including DEFAULT expressions).
        // Use the resolved name, even for an implicit, single-table request.
        lines.insert(0, schema_text(&db, Some(&name))?);
    }
    Ok(lines.join("\n"))
}

fn column_names(statement: &Statement, mode: &str) -> Result<Vec<String>> {
    // SAFETY: statement remains live while reading column metadata.
    let width = unsafe { ffi::sqlite3_column_count(statement.0) } as usize;
    if width > MAX_COLUMNS {
        return Err(input(format!(
            "{mode} supports at most {MAX_COLUMNS} columns; select specific columns with SQL"
        )));
    }
    let mut columns = Vec::with_capacity(width);
    for i in 0..width {
        // SAFETY: index is in range, and name is copied before finalizing.
        let column = unsafe {
            let ptr = ffi::sqlite3_column_name(statement.0, i as c_int);
            if ptr.is_null() {
                return Err(failed("could not read column name"));
            }
            identifier(CStr::from_ptr(ptr), mode)?
        };
        columns.push(column.to_owned());
    }
    Ok(columns)
}

fn evaluation_error(db: &Database, error: Error, mode: &str) -> Error {
    // Generated-column errors can quote private cells. Retain resource diagnostics.
    // SAFETY: db owns the live connection used by the failed query.
    if unsafe { ffi::sqlite3_errcode(db.handle) } == ffi::SQLITE_ERROR {
        failed(format!(
            "{mode} could not evaluate all columns; no counts returned"
        ))
    } else {
        error
    }
}

const SAMPLE_ROWS: usize = 512;
const SAMPLE_BYTES: usize = 1024 * 1024;
const DISCOVER_TABLES: usize = 12;
const LABEL_COLUMNS: [&str; 5] = ["status", "state", "type", "kind", "category"];
const LABEL_BYTES: usize = 24;
const LABEL_COUNT: usize = 8;

fn schema_word(word: &str) -> String {
    if word.contains(char::is_control) {
        format!("{word:?}")
    } else if !word.is_empty() && word.chars().all(|c| c.is_alphanumeric() || c == '_') {
        word.to_owned()
    } else {
        quoted(word)
    }
}

// Inspect only names, declared types and generated flags. Never fetch DDL or
// default expressions. A generated column can be an alias for a private field.
fn discover_columns(db: &Database, table: &str) -> Result<(String, Vec<String>)> {
    let statement = db.prepare(&format!("PRAGMA main.table_xinfo({})", quoted(table)))?;
    let mut fields = Vec::new();
    let mut candidates = Vec::new();
    loop {
        // SAFETY: the live table_xinfo cursor returns name, type and hidden at
        // indexes 1, 2 and 6. Copy strings before advancing it.
        let (name, declared, generated) = unsafe {
            match ffi::sqlite3_step(statement.0) {
                ffi::SQLITE_DONE => break,
                ffi::SQLITE_ROW => (),
                code => return Err(db.query_error(code, false)),
            }
            if fields.len() == MAX_COLUMNS {
                fields.push("... more columns; use --schema".to_owned());
                break;
            }
            let read = |index| {
                let ptr = ffi::sqlite3_column_text(statement.0, index);
                if ptr.is_null() {
                    return Err(failed("could not read column metadata"));
                }
                identifier(CStr::from_ptr(ptr.cast()), "discover").map(str::to_owned)
            };
            (
                read(1)?,
                read(2)?,
                ffi::sqlite3_column_int(statement.0, 6) != 0,
            )
        };
        let mut field = schema_word(&name);
        if !declared.is_empty() {
            field.push(' ');
            field.push_str(&schema_word(&declared));
        }
        if generated {
            field.push_str(" generated");
        } else if LABEL_COLUMNS.iter().any(|c| name.eq_ignore_ascii_case(c)) {
            candidates.push(name);
        }
        fields.push(field);
    }
    Ok((
        format!("{}({})", schema_word(table), fields.join(", ")),
        candidates,
    ))
}

// One unsuitable cell hides the entire column. Never offer a filtered subset
// as the complete set of labels seen in this prefix.
fn labels(rows: &[Vec<String>], index: usize) -> String {
    let mut values = std::collections::BTreeSet::new();
    for row in rows {
        let value = &row[index];
        if value.is_empty() {
            values.insert("NULL".to_owned());
        } else if value.len() <= LABEL_BYTES
            && value.starts_with(char::is_alphabetic)
            && value
                .chars()
                .all(|c| c.is_alphabetic() || matches!(c, '_' | '-'))
        {
            values.insert(format!("'{value}'"));
        } else {
            return "<omitted>".to_owned();
        }
        if values.len() > LABEL_COUNT {
            return "<omitted>".to_owned();
        }
    }
    values.into_iter().collect::<Vec<_>>().join("|")
}

/// Opt-in compact schema with observed categorical labels for ordinary tables.
pub fn discover(path: &Path, requested: Option<&str>) -> Result<String> {
    // CSV/JSONL would require a full in-memory import before LIMIT could apply.
    if Database::tabular_extension(path).is_some() {
        return Err(input("--discover requires a SQLite database"));
    }
    let db = Database::open(path)?;
    db.exec("BEGIN")?;
    db.lock_read_only()?;
    let (mut tables, more) = ordinary_tables(&db, requested, "discover", DISCOVER_TABLES)?;
    tables.sort_unstable();
    let mut lines = Vec::new();
    for table in tables {
        let (fields, candidates) = discover_columns(&db, &table)?;
        lines.push(fields);
        if candidates.is_empty() {
            continue;
        }
        // Bound strings before transferring them to Rust. Empty output means
        // SQL NULL, and "!" rejects empty strings, large values and non-text.
        let expressions = candidates.iter().map(|name| {
            let col = quoted(name);
            format!(
                "CASE WHEN typeof(t.{col}) = 'null' THEN '' \
                 WHEN typeof(t.{col}) = 'text' AND octet_length(t.{col}) BETWEEN 1 AND {LABEL_BYTES} \
                 THEN t.{col} ELSE '!' END"
            )
        }).collect::<Vec<_>>();
        let sql = format!(
            "SELECT {} FROM main.{} AS t NOT INDEXED LIMIT {}",
            expressions.join(", "),
            quoted(&table),
            SAMPLE_ROWS + 1
        );
        let (_, mut rows) = db.rows(&sql, LABEL_BYTES)?;
        if rows.is_empty() {
            lines.push("  0 rows".to_owned());
            continue;
        }
        let scope = if rows.len() > SAMPLE_ROWS {
            "sample, first"
        } else {
            "all"
        };
        rows.truncate(SAMPLE_ROWS);
        let pairs = candidates
            .iter()
            .enumerate()
            .map(|(index, name)| format!("{name}={}", labels(&rows, index)))
            .collect::<Vec<_>>();
        lines.push(format!(
            "  labels ({scope} {}): {}",
            rows_label(rows.len()),
            pairs.join(", ")
        ));
    }
    if more {
        lines.push("... more tables; use --discover TABLE".to_owned());
    }
    Ok(lines.join("\n"))
}

const SHAPES: [&str; 7] = [
    "null",
    "integer",
    "real",
    "blob",
    "text",
    "text(YYYY-MM-DD)",
    "text(datetime prefix)",
];

// Report only syntactic shapes. A date-shaped string may be an invalid date.
fn text_shape(bytes: &[u8]) -> usize {
    fn matches(bytes: &[u8], pattern: &[u8]) -> bool {
        bytes.len() == pattern.len()
            && bytes.iter().zip(pattern).all(|(&b, &p)| {
                if p == b'#' {
                    b.is_ascii_digit()
                } else {
                    b == p
                }
            })
    }
    if bytes.len() >= 10 && matches(&bytes[..10], b"####-##-##") {
        if bytes.len() == 10 {
            return 5;
        }
        if bytes.len() >= 16
            && matches!(bytes[10], b'T' | b' ')
            && matches(&bytes[11..16], b"##:##")
        {
            return 6;
        }
    }
    4
}

/// Read a prefix in one pass. No COUNT(DISTINCT), sort or full-table COUNT.
pub(super) fn profile(path: &Path, table: Option<&str>) -> Result<String> {
    let db = Database::open(path)?;
    db.exec("BEGIN")?;
    let name = select_table(&db, table, "profile")?;
    let statement = db.prepare(&format!(
        "SELECT * FROM main.{} LIMIT {}",
        quoted(&name),
        SAMPLE_ROWS + 1
    ))?;
    let names = column_names(&statement, "profile")?;
    let mut counts = vec![[0usize; SHAPES.len()]; names.len()];
    let mut row = vec![0; names.len()];
    let mut remaining = SAMPLE_BYTES;
    let mut n = 0;
    let stmt = statement.0;
    let sampled = 'rows: loop {
        // SAFETY: statement owns stmt until all rows are consumed.
        match unsafe { ffi::sqlite3_step(stmt) } {
            ffi::SQLITE_DONE => break false,
            ffi::SQLITE_ROW if n == SAMPLE_ROWS => break true,
            ffi::SQLITE_ROW => (),
            code => {
                return Err(evaluation_error(
                    &db,
                    db.query_error(code, false),
                    "profile",
                ))
            }
        }
        for (i, slot) in row.iter_mut().enumerate() {
            let i = i as c_int;
            // SAFETY: i is in this live row. Consume UTF-8 immediately, before
            // any further step, conversion or finalize can invalidate the slice.
            *slot = unsafe {
                match ffi::sqlite3_column_type(stmt, i) {
                    ffi::SQLITE_NULL => 0,
                    ffi::SQLITE_INTEGER => 1,
                    ffi::SQLITE_FLOAT => 2,
                    kind => {
                        let text = if kind == ffi::SQLITE_TEXT {
                            let ptr = ffi::sqlite3_column_text(stmt, i);
                            if ptr.is_null() {
                                return Err(failed("profile could not read text"));
                            }
                            Some(ptr)
                        } else {
                            None
                        };
                        let len = ffi::sqlite3_column_bytes(stmt, i) as usize;
                        let Some(left) = remaining.checked_sub(len) else {
                            break 'rows true;
                        };
                        remaining = left;
                        match text {
                            Some(ptr) => text_shape(std::slice::from_raw_parts(ptr, len)),
                            None => 3,
                        }
                    }
                }
            };
        }
        // Commit only complete rows, even when a late column exhausts the budget.
        for (column, &shape) in counts.iter_mut().zip(&row) {
            column[shape] += 1;
        }
        n += 1;
    };
    let scope = if sampled { "sample, first" } else { "all" };
    let mut lines = vec![format!("{} ({scope} {})", label(&name), rows_label(n))];
    for (column, counts) in names.iter().zip(counts) {
        let mut line = label(column);
        if n == 0 {
            line.push_str(" unknown");
        }
        for (shape, count) in SHAPES.iter().zip(counts) {
            if count > 0 {
                line.push(' ');
                line.push_str(shape);
                if count != n {
                    line.push_str(&format!("={count}"));
                }
            }
        }
        lines.push(line);
    }
    Ok(lines.join("\n"))
}
