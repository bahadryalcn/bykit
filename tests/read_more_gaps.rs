//! `read`: Java outlines by brackets, Rust raw names, default exports, JSX, long lists of
//! matches, and huge broken JSX. The unit tests in `src/read.rs` have more cases.
use assert_cmd::cargo::cargo_bin_cmd;
use std::{fs, time::Duration};
use tempfile::{tempdir, TempDir};

struct Sandbox {
    root: TempDir,
    home: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        Self {
            root: tempdir().unwrap(),
            home: tempdir().unwrap(),
        }
    }
    fn write(&self, path: &str, text: &str) {
        fs::write(self.root.path().join(path), text).unwrap();
    }
    /// Runs `bykit read` and returns (exit code, stdout + stderr).
    fn read(&self, args: &[&str]) -> (i32, String) {
        let output = cargo_bin_cmd!("bykit")
            .current_dir(self.root.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .timeout(Duration::from_secs(60))
            .arg("read")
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
}

#[test]
fn read_only_text_and_ranges_keep_encoding_and_line_endings() {
    let s = Sandbox::new();
    let text = "alpha\r\nbeta\r\r\n\r\nthird\r\r\r\nomega\r";
    let utf16 = |little| {
        let bom = if little { [0xff, 0xfe] } else { [0xfe, 0xff] };
        bom.into_iter()
            .chain(text.encode_utf16().flat_map(|unit| {
                if little {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                }
            }))
            .collect::<Vec<_>>()
    };
    for bytes in [
        text.as_bytes().to_vec(),
        format!("\u{feff}{text}").into_bytes(),
        utf16(true),
        utf16(false),
    ] {
        fs::write(s.root.path().join("mixed.txt"), bytes).unwrap();
        assert_eq!(
            s.read(&["mixed.txt", "--all"]),
            (
                0,
                "~27 chars\nalpha\nbeta\r\n\nthird\r\r\nomega\r\n".to_owned()
            )
        );
        let (code, lines) = s.read(&["mixed.txt", "--lines", "2:9"]);
        assert_eq!(
            (code, lines.as_str()),
            (0, "2:5\nbeta\n\nthird\r\nomega\r\n")
        );
        let (_, lines) = s.read(&["mixed.txt", "--lines", "2:9", "--line-numbers"]);
        assert_eq!(lines, "2: beta\n3: \n4: third\r\n5: omega\r\n");
        let (code, tagged) = s.read(&["mixed.txt", "--lines", "2:5", "--tag"]);
        assert_eq!(code, 0, "{tagged}");
        assert!(
            tagged.starts_with("tag: ") && tagged.ends_with(&lines),
            "{tagged}"
        );
        let (code, json) = s.read(&["mixed.txt", "--lines", "4:5", "--json"]);
        assert_eq!(code, 0, "{json}");
        let json: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(json["output"], "4:5\nthird\r\nomega\r");
    }
    s.write("empty.txt", "");
    assert_eq!(
        s.read(&["empty.txt", "--lines", "1:1"]),
        (0, "0 lines\n".to_owned())
    );
}

#[test]
fn line_range_checks_invalid_encoding_after_the_requested_lines() {
    let s = Sandbox::new();
    for (bytes, expected) in [
        (&b"ok\n\xff"[..], "expected UTF-8 or BOM-marked UTF-16"),
        (&[0xff, 0xfe, b'a', 0, b'\n', 0, 0, 0xd8], "invalid UTF-16"),
        (
            &[0xfe, 0xff, 0, b'a', 0, b'\n', 0],
            "incomplete UTF-16 code unit",
        ),
    ] {
        fs::write(s.root.path().join("bad.txt"), bytes).unwrap();
        let (code, output) = s.read(&["bad.txt", "--lines", "1:1"]);
        assert_eq!(code, 2, "{output}");
        assert!(output.contains(expected), "{output}");
    }
}

#[test]
fn java_owners_do_not_depend_on_indentation() {
    let s = Sandbox::new();
    let text = "class Outer {
class Inner {
}
/** About Late. */
@Config(\")\") public class
Late {
}
}
class Last {}
";
    // The result is the same with CRLF and a BOM.
    s.write("A.java", &format!("\u{feff}{}", text.replace('\n', "\r\n")));
    let outline = "(types only)
1: class Outer
 2: class Inner
 6: Late
9: class Last {}
";
    assert_eq!(s.read(&["A.java", "--outline"]), (0, outline.to_owned()));
    let late = "4: /** About Late. */
5: @Config(\")\") public class
6: Late {
7: }
";
    assert_eq!(
        s.read(&["A.java", "--line-numbers", "--symbol", "Outer.Late"]),
        (0, late.to_owned())
    );
    let (code, out) = s.read(&["A.java", "--line-numbers", "--symbol", "Outer"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.ends_with("\n7: }\n8: }\n"), "{out}");
}

#[test]
fn raw_names_are_found_in_both_forms() {
    let s = Sandbox::new();
    s.write("a.rs", "fn r#match() {\n}\nfn r() {}\nfn r() {}\n");
    for (symbol, expected) in [
        ("match", "1: fn r#match() {\n2: }\n"),
        ("r#match", "1: fn r#match() {\n2: }\n"),
        ("r#2", "4: fn r() {}\n"),
    ] {
        assert_eq!(
            s.read(&["a.rs", "--line-numbers", "--symbol", symbol]),
            (0, expected.to_owned()),
            "{symbol}"
        );
    }
    let (code, out) = s.read(&["a.rs", "--line-numbers", "--symbol", "r#absent"]);
    assert_eq!(code, 2, "{out}");
    assert!(
        out.contains("symbol \"r#absent\" matched 0 declarations"),
        "{out}"
    );
}

#[test]
fn jsx_outside_brackets_ends_at_its_last_tag() {
    let s = Sandbox::new();
    s.write(
        "a.jsx",
        "export default () =>\n  <p title='}'>\n    \"don't {a}/{b} // \"\n  </p>\nrest()\n",
    );
    let (code, out) = s.read(&["a.jsx", "--line-numbers", "--symbol", "default"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("1: export default () =>\n"), "{out}");
    assert!(out.ends_with("\n4:   </p>\n"), "{out}");
}

#[test]
fn only_the_first_of_many_matches_are_listed() {
    let s = Sandbox::new();
    s.write("a.js", &"function f() {}\n".repeat(12));
    let (code, out) = s.read(&["a.js", "--line-numbers", "--symbol", "f"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("matched 12 declarations"), "{out}");
    assert!(out.contains("\n1: f#1\n"), "{out}");
    assert!(out.contains("\n8: f#8\n… 4 more"), "{out}");
}

#[test]
fn huge_broken_jsx_is_read_in_linear_time() {
    let s = Sandbox::new();
    for part in ["=<a>", "(<a b={", "=<a>\n", "=<a/>"] {
        let text = format!("function f() {{\n{}", part.repeat(30_000));
        s.write("a.jsx", &text);
        let (code, out) = s.read(&["a.jsx", "--line-numbers", "--symbol", "f"]);
        assert_eq!(code, 0, "{part}");
        assert!(out.starts_with("1: function f() {"), "{part}");
    }
}
