//! Nested containers and overloads in `read --outline/--symbol`, `json --unused-in`, and
//! failure reasons in `stats`.
use assert_cmd::cargo::cargo_bin_cmd;
use std::{fs, path::Path};
use tempfile::tempdir;

fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    let output = cargo_bin_cmd!("bykit")
        .current_dir(dir)
        .env("LOCALAPPDATA", dir.join("state"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .args(args)
        .output()
        .unwrap();
    (
        output.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    )
}

const TS: &str = "export namespace Outer {
  export class Inner {
    run(): void {
      return;
    }
    stop() {}
  }
  export const flag = 1;
}

export class Api {
  get(id: string): string;
  get(id: number): string;
  get(id: string | number): string {
    return String(id);
  }
  put(a: string): void {}
}

function twice(): number {
  return 1;
}
function twice(): number {
  return 2;
}
";

const RS: &str = "pub struct Engine;
pub struct Pair(u8, u8);

impl Pair {
    pub fn new() -> Self {
        Pair(0, 0)
    }
}

mod store {
    pub struct Disk;
    impl Disk {
        pub fn open() -> Self {
            Disk
        }
    }
    impl Drop for Disk {
        fn drop(&mut self) {}
    }
}

impl Engine {
    fn open() {}
}
";

const PY: &str = "class Outer:
    class Inner:
        def go(self):
            return 1

    def after(self):
        return 2


def solo():
    pass
";

#[test]
fn nested_containers_are_listed_with_their_members() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("a.ts"), TS).unwrap();
    fs::write(dir.path().join("a.rs"), RS).unwrap();
    fs::write(dir.path().join("a.py"), PY).unwrap();
    let (code, ts) = run(dir.path(), &["read", "a.ts", "--outline"]);
    assert_eq!(code, 0, "{ts}");
    assert!(ts.contains("1: export namespace Outer\n"), "{ts}");
    assert!(ts.contains("\n 2: export class Inner\n"), "{ts}");
    assert!(ts.contains("\n  3: run(): void\n"), "{ts}");
    assert!(ts.contains("\n  6: stop() {}"), "{ts}");
    assert!(ts.contains("\n 8: export const flag = 1\n"), "{ts}");

    let (_, rs) = run(dir.path(), &["read", "a.rs", "--outline"]);
    assert!(
        rs.contains("\n 5: pub fn new() -> Self"),
        "fn new is a member: {rs}"
    );
    assert!(rs.contains("\n 12: impl Disk\n"), "{rs}");
    assert!(rs.contains("\n  13: pub fn open() -> Self\n"), "{rs}");
    assert!(rs.contains("\n  18: fn drop(&mut self) {}"), "{rs}");

    let (_, py) = run(dir.path(), &["read", "a.py", "--outline"]);
    assert!(py.contains("\n 2: class Inner:"), "{py}");
    assert!(py.contains("\n  3: def go(self):"), "{py}");
    assert!(py.contains("\n 6: def after(self):"), "{py}");
}

#[test]
fn nested_members_are_selected_by_path() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("a.ts"), TS).unwrap();
    fs::write(dir.path().join("a.rs"), RS).unwrap();
    fs::write(dir.path().join("a.py"), PY).unwrap();
    let (code, text) = run(
        dir.path(),
        &[
            "read",
            "a.ts",
            "--line-numbers",
            "--symbol",
            "Outer.Inner.run",
        ],
    );
    assert_eq!(
        (code, text.as_str()),
        (0, "3:     run(): void {\n4:       return;\n5:     }\n")
    );
    // The last parts of an owner path are enough when they are unambiguous.
    let (_, text) = run(
        dir.path(),
        &["read", "a.ts", "--line-numbers", "--symbol", "Inner.stop"],
    );
    assert_eq!(text, "6:     stop() {}\n");
    // A nested container reads as a whole.
    let (_, text) = run(
        dir.path(),
        &["read", "a.ts", "--line-numbers", "--symbol", "Outer.Inner"],
    );
    assert!(
        text.starts_with("2:   export class Inner {") && text.ends_with("7:   }\n"),
        "{text}"
    );
    let (_, text) = run(
        dir.path(),
        &[
            "read",
            "a.rs",
            "--line-numbers",
            "--symbol",
            "store::Disk::open",
        ],
    );
    assert!(
        text.starts_with("13:         pub fn open() -> Self {"),
        "{text}"
    );
    let (_, text) = run(
        dir.path(),
        &[
            "read",
            "a.py",
            "--line-numbers",
            "--symbol",
            "Outer.Inner.go",
        ],
    );
    assert_eq!(text, "3:         def go(self):\n4:             return 1\n");
}

#[test]
fn overloads_fold_into_their_implementation() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("a.ts"), TS).unwrap();
    let (_, outline) = run(dir.path(), &["read", "a.ts", "--outline"]);
    assert!(
        outline.contains("\n 14: get(id: string | number): string  (+2 overloads)"),
        "{outline}"
    );
    assert!(!outline.contains("12: get(id: string)"), "{outline}");
    let (code, text) = run(
        dir.path(),
        &["read", "a.ts", "--line-numbers", "--symbol", "Api.get"],
    );
    assert_eq!(code, 0, "{text}");
    assert!(text.starts_with("12:   get(id: string): string;"), "{text}");
    assert!(text.ends_with("16:   }\n"), "{text}");
}

#[test]
fn ambiguous_symbols_list_exact_selectors() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("a.ts"), TS).unwrap();
    fs::write(dir.path().join("a.rs"), RS).unwrap();
    let (code, text) = run(
        dir.path(),
        &["read", "a.ts", "--line-numbers", "--symbol", "twice"],
    );
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("matched 2 declarations"), "{text}");
    assert!(text.contains("\n20: twice#1\n23: twice#2"), "{text}");
    let (code, text) = run(
        dir.path(),
        &["read", "a.ts", "--line-numbers", "--symbol", "twice#2"],
    );
    assert_eq!(
        (code, text.as_str()),
        (
            0,
            "23: function twice(): number {\n24:   return 2;\n25: }\n"
        )
    );
    let (code, text) = run(
        dir.path(),
        &["read", "a.ts", "--line-numbers", "--symbol", "twice#3"],
    );
    assert_eq!(code, 2);
    assert!(
        text.contains("has 2 declarations, so #3 does not exist"),
        "{text}"
    );

    // Members of different owners get their owner path as the selector.
    let (code, text) = run(
        dir.path(),
        &["read", "a.rs", "--line-numbers", "--symbol", "open"],
    );
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("\n13: store.Disk.open\n23: Engine.open"),
        "{text}"
    );
    let (code, text) = run(
        dir.path(),
        &["read", "a.rs", "--line-numbers", "--symbol", "Engine.open"],
    );
    assert_eq!((code, text.as_str()), (0, "23:     fn open() {}\n"));
}

#[test]
fn static_members_keep_their_names() {
    let dir = tempdir().unwrap();
    fs::write(
        dir.path().join("s.ts"),
        "export class Api {\n  static async create(): Promise<Api> {\n    return new Api();\n  }\n  static readonly LIMIT = 1;\n  static get size() {\n    return 1;\n  }\n}\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("s.rs"),
        "impl X {\n    static mut COUNT: u8 = 0;\n}\n",
    )
    .unwrap();
    for (symbol, first) in [
        ("Api.create", "2:   static async create(): Promise<Api> {"),
        ("Api.LIMIT", "5:   static readonly LIMIT = 1;"),
        ("Api.size", "6:   static get size() {"),
    ] {
        let (code, text) = run(
            dir.path(),
            &["read", "s.ts", "--line-numbers", "--symbol", symbol],
        );
        assert_eq!(code, 0, "{symbol}: {text}");
        assert_eq!(text.lines().next(), Some(first), "{symbol}");
    }
    let (code, text) = run(
        dir.path(),
        &["read", "s.rs", "--line-numbers", "--symbol", "X.COUNT"],
    );
    assert_eq!(
        (code, text.as_str()),
        (0, "2:     static mut COUNT: u8 = 0;\n")
    );
}

#[test]
fn a_heading_with_a_hash_number_is_a_name() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("a.md"), "# Issue #2\ntext\n# Other\n").unwrap();
    let (code, text) = run(
        dir.path(),
        &["read", "a.md", "--line-numbers", "--symbol", "Issue #2"],
    );
    assert_eq!((code, text.as_str()), (0, "1: # Issue #2\n2: text\n"));
}

#[test]
fn tuple_structs_are_not_typescript_overloads() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("a.rs"), RS).unwrap();
    let (_, outline) = run(dir.path(), &["read", "a.rs", "--outline"]);
    assert!(
        outline.contains("\n2: pub struct Pair(u8, u8)\n"),
        "{outline}"
    );
    assert!(!outline.contains("overload"), "{outline}");
}

#[test]
fn unused_locale_keys_are_listed() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("locales")).unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("locales/en.json"),
        r#"{"Save": "Save", "Save as": "Save as", "Unused key": "x", "menu": {"open": "Open", "close": "Close"}, "Template": "t"}"#,
    )
    .unwrap();
    fs::write(
        root.join("locales/de.json"),
        r#"{"Unused key": "y", "menu": {"close": "Schließen"}}"#,
    )
    .unwrap();
    fs::write(
        root.join("src/app.ts"),
        "t(\"Save\"); t('menu.open'); t(`Template`); // Save as (unquoted: does not count)\n",
    )
    .unwrap();
    fs::write(root.join("src/ignored.ts"), "t('menu.close')\n").unwrap();
    fs::write(root.join(".gitignore"), "src/ignored.ts\n").unwrap();
    let (code, text) = run(root, &["json", "locales/en.json", "--unused-in", "src"]);
    assert_eq!(code, 0, "{text}");
    let mut lines = text.lines();
    assert!(
        lines
            .next()
            .unwrap()
            .starts_with("3 of 6 keys unused in 1 file"),
        "{text}"
    );
    assert_eq!(
        lines.collect::<Vec<_>>(),
        ["Save as", "Unused key", "menu.close"]
    );
    // The locale directory itself never counts as a use, even when scanned.
    let (_, text) = run(root, &["json", "locales/en.json", "--unused-in", "."]);
    assert!(text.starts_with("3 of 6 keys unused"), "{text}");
}

#[test]
fn dotted_literal_keys_can_be_read_set_and_deleted() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("en.json"),
        "{\n  \"Copy link.\": \"Copy link.\",\n  \"settings.title\": \"Settings\",\n  \"a\": {\"b\": 1}\n}\n",
    )
    .unwrap();
    let (code, text) = run(root, &["json", "en.json", "settings.title"]);
    assert_eq!((code, text.as_str()), (0, "\"Settings\"\n"));
    let (code, text) = run(
        root,
        &["json", "en.json", "--set", "settings.title=Ayarlar"],
    );
    assert_eq!(
        (code, text.as_str()),
        (
            0,
            "updated en.json: 1 replaced\n  [\"settings.title\"]: \"Settings\" -> \"Ayarlar\"\n"
        )
    );
    let (code, text) = run(root, &["json", "en.json", "--delete", "Copy link."]);
    assert_eq!(
        (code, text.as_str()),
        (
            0,
            "updated en.json: 1 deleted\n  [\"Copy link.\"]: \"Copy link.\" (deleted)\n"
        )
    );
    let (code, text) = run(root, &["json", "en.json", "--delete", "settings.title"]);
    assert_eq!(
        (code, text.as_str()),
        (
            0,
            "updated en.json: 1 deleted\n  [\"settings.title\"]: \"Ayarlar\" (deleted)\n"
        )
    );
    // Without a literal root key of that name, dots still walk into objects.
    let (code, text) = run(root, &["json", "en.json", "--delete", "a.b"]);
    assert_eq!(
        (code, text.as_str()),
        (0, "updated en.json: 1 deleted\n  a.b: 1 (deleted)\n")
    );
    assert_eq!(
        fs::read_to_string(root.join("en.json")).unwrap(),
        "{\n  \"a\": {}\n}\n"
    );
}

#[test]
fn escaped_keys_count_as_used() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("locales")).unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("locales/en.json"),
        r#"{"Say \"hi\"": "a", "Two\nlines": "b", "It's here": "c", "It's gone": "d"}"#,
    )
    .unwrap();
    fs::write(
        root.join("src/app.ts"),
        "t(\"Say \\\"hi\\\"\"); t(\"Two\\nlines\"); t('It\\'s here');\n",
    )
    .unwrap();
    let (code, text) = run(root, &["json", "locales/en.json", "--unused-in", "src"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text.lines().skip(1).collect::<Vec<_>>(),
        ["It's gone"],
        "{text}"
    );
}

#[test]
fn stats_record_why_edits_failed() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("a.txt"), "one\none\n").unwrap();
    let edit = |plan: &str| {
        cargo_bin_cmd!("bykit")
            .current_dir(root)
            .env_remove("BYKIT_STATS")
            .env("LOCALAPPDATA", root.join("state"))
            .env("XDG_STATE_HOME", root.join("state"))
            .args(["edit"])
            .write_stdin(plan.to_owned())
            .output()
            .unwrap()
    };
    edit(r#"{"edits":[{"path":"a.txt","old":"absent","new":"x"}]}"#);
    edit(r#"{"edits":[{"path":"a.txt","old":"one","new":"x"}]}"#);
    edit(r#"{"edits":[{"path":"a.txt","old":"absent2","new":"x"}]}"#);
    edit(r#"{"edits":[{"path":"a.txt","bogus":1}]}"#);
    let (_, text) = run(root, &["stats"]);
    let line = text.lines().find(|l| l.starts_with("edit:")).unwrap();
    assert!(line.contains("4 failures"), "{line}");
    assert!(
        line.ends_with("(not_found 2 · multiple_matches 1 · schema 1)"),
        "{line}"
    );
}
