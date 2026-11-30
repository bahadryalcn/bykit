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
1: class Outer {
  2: class Inner {
  6: Late {
9: class Last {}
";
    assert_eq!(s.read(&["A.java", "--outline"]), (0, outline.to_owned()));
    let late = "4: /** About Late. */
5: @Config(\")\") public class
6: Late {
7: }
";
    assert_eq!(
        s.read(&["A.java", "--symbol", "Outer.Late"]),
        (0, late.to_owned())
    );
    let (code, out) = s.read(&["A.java", "--symbol", "Outer"]);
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
            s.read(&["a.rs", "--symbol", symbol]),
            (0, expected.to_owned()),
            "{symbol}"
        );
    }
    let (code, out) = s.read(&["a.rs", "--symbol", "r#absent"]);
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
    let (code, out) = s.read(&["a.jsx", "--symbol", "default"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("1: export default () =>\n"), "{out}");
    assert!(out.ends_with("\n4:   </p>\n"), "{out}");
}

#[test]
fn only_the_first_of_many_matches_are_listed() {
    let s = Sandbox::new();
    s.write("a.js", &"function f() {}\n".repeat(12));
    let (code, out) = s.read(&["a.js", "--symbol", "f"]);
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
        let (code, out) = s.read(&["a.jsx", "--symbol", "f"]);
        assert_eq!(code, 0, "{part}");
        assert!(out.starts_with("1: function f() {"), "{part}");
    }
}
