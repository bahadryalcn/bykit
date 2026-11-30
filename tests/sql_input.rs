use assert_cmd::cargo::cargo_bin_cmd;
use libsqlite3_sys as ffi;
use std::{ffi::CString, path::Path, time::Duration};
use tempfile::{tempdir, TempDir};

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

struct Db {
    dir: TempDir,
    home: TempDir,
}

impl Db {
    fn new(sql: &str) -> Self {
        let db = Self {
            dir: tempdir().unwrap(),
            home: tempdir().unwrap(),
        };
        create(&db.dir.path().join("app.db"), sql);
        db
    }
    fn sql(&self, args: &[&str]) -> (i32, String) {
        let output = cargo_bin_cmd!("bykit")
            .current_dir(self.dir.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .timeout(Duration::from_secs(20))
            .args(["sql", "app.db"])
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
    fn fails(&self, args: &[&str]) -> String {
        let (code, text) = self.sql(args);
        assert_eq!(code, 2, "{args:?}: {text}");
        text
    }
}

const SCHEMA: &str = "CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT, email TEXT);
     CREATE TABLE orders (id INTEGER PRIMARY KEY, user_id INTEGER, total REAL);
     CREATE VIEW big AS SELECT * FROM orders WHERE total > 100;";

#[test]
fn missing_table_lists_the_tables() {
    let db = Db::new(SCHEMA);
    let text = db.fails(&["select * from usres"]);
    assert!(
        text.contains("no such table: usres; tables: big, orders, users"),
        "{text}"
    );
    let text = db.fails(&["--schema", "usres"]);
    assert!(
        text.contains("no such table: usres; tables: big, orders, users"),
        "{text}"
    );
}

#[test]
fn missing_table_list_is_capped_at_twelve() {
    let script: String = (0..15)
        .map(|n| format!("CREATE TABLE t{n:02} (x);"))
        .collect();
    let db = Db::new(&script);
    let text = db.fails(&["select * from nope"]);
    assert!(
        text.contains(
            "no such table: nope; tables: t00, t01, t02, t03, t04, t05, t06, t07, t08, t09, t10, t11 (+3 more)"
        ),
        "{text}"
    );
    let empty = Db::new("PRAGMA user_version = 1;");
    let text = empty.fails(&["select * from nope"]);
    assert!(
        text.contains("no such table: nope; the database has no tables"),
        "{text}"
    );
}

#[test]
fn missing_column_lists_the_queried_tables_columns() {
    let db = Db::new(SCHEMA);
    let text = db.fails(&["select mail from users"]);
    assert!(
        text.contains("no such column: mail; columns of users: id, name, email"),
        "{text}"
    );
    let text =
        db.fails(&["SELECT u.name, o.amount FROM users u JOIN orders o ON o.user_id = u.id"]);
    assert!(
        text.contains(
            "no such column: o.amount; columns of users: id, name, email; orders: id, user_id, total"
        ),
        "{text}"
    );
    let text = db.fails(&["select zzz"]);
    assert!(text.contains("no such column: zzz; see --schema"), "{text}");
    let text = db.fails(&["select x from (select 1 as y)"]);
    assert!(text.contains("no such column: x; see --schema"), "{text}");
}

#[test]
fn writes_are_refused_with_an_explicit_reason() {
    let db = Db::new(SCHEMA);
    for query in [
        "delete from users",
        "drop table users",
        "insert into users (name) values ('x')",
    ] {
        let text = db.fails(&[query]);
        assert!(
            text.contains(
                "read-only: the statement could change the database (bykit sql never writes)"
            ),
            "{query}: {text}"
        );
    }
    let text = db.fails(&["select 1; select 2"]);
    assert!(text.contains("one statement per call"), "{text}");
    let text = db.fails(&["selec 1"]);
    assert!(text.contains("syntax error"), "{text}");
}

#[test]
fn trailing_sql_comments_and_empty_separators_do_not_add_a_statement() {
    let db = Db::new(SCHEMA);
    for query in [
        "SELECT ';' AS value /* ; */; -- a semicolon ; and a SELECT",
        "SELECT ';' AS value; /* ; another comment */ ; -- tail\n ;",
    ] {
        let (code, text) = db.sql(&[query]);
        assert_eq!(code, 0, "{query}: {text}");
        assert_eq!(text.trim_end(), "value\n;\n1 row");
    }
    for query in [
        "SELECT 1; /* ; */ SELECT 2",
        "SELECT 1; -- ;\n PRAGMA user_version",
        "SELECT 1; ; nonsense",
    ] {
        let text = db.fails(&[query]);
        assert!(text.contains("one statement per call"), "{query}: {text}");
    }
    let text = db.fails(&["SELECT 1; /* still open"]);
    assert!(
        text.contains("unfinished comment after statement"),
        "{text}"
    );
    let text = db.fails(&[" ; /* ; */ -- empty"]);
    assert!(text.contains("empty query"), "{text}");
}

#[test]
fn schema_includes_indexes_and_triggers_for_the_requested_table() {
    let db = Db::new(
        "CREATE TABLE notes (body TEXT);
         CREATE INDEX b_index ON notes (body);
         CREATE TRIGGER c_trigger AFTER INSERT ON NoTeS BEGIN SELECT 'a;b'; END;
         CREATE TRIGGER z_trigger AFTER DELETE ON notes BEGIN SELECT 2; END;
         CREATE TABLE other (body TEXT);
         CREATE INDEX unrelated ON other (body);
         CREATE TRIGGER notes AFTER INSERT ON other BEGIN SELECT 4; END;
         CREATE TRIGGER unrelated_trigger AFTER INSERT ON other BEGIN SELECT 3; END;
         CREATE VIEW recent AS SELECT body FROM notes;",
    );
    let (code, text) = db.sql(&["--schema", "notes"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text.lines().collect::<Vec<_>>(),
        [
            "CREATE INDEX b_index ON notes (body);",
            "CREATE TRIGGER c_trigger AFTER INSERT ON NoTeS BEGIN SELECT 'a;b'; END;",
            "CREATE TABLE notes (body TEXT);",
            "CREATE TRIGGER z_trigger AFTER DELETE ON notes BEGIN SELECT 2; END;",
        ]
    );
    let (code, text) = db.sql(&["--schema", "recent"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text.trim_end(),
        "CREATE VIEW recent AS SELECT body FROM notes;"
    );
    let (code, text) = db.sql(&["--schema", "unrelated_trigger"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text.trim_end(),
        "CREATE TRIGGER unrelated_trigger AFTER INSERT ON other BEGIN SELECT 3; END;"
    );
}
