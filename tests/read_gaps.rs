//! `read`: Go and Java outlines, the note on incomplete outlines, names, the docs and
//! attributes above a symbol, text that looks like a declaration, and where blocks end.
use assert_cmd::{cargo::cargo_bin_cmd, Command};
use serde_json::Value;
use std::{fs, time::Duration};
use tempfile::{tempdir, TempDir};

const NOTE: &str = "(may be incomplete: no rules for this file type)";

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
    fn write(&self, path: &str, text: impl AsRef<[u8]>) {
        fs::write(self.root.path().join(path), text).unwrap();
    }
    fn cmd(&self) -> Command {
        let mut command = cargo_bin_cmd!("bykit");
        command
            .current_dir(self.root.path())
            .env("APPDATA", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_STATE_HOME", self.home.path())
            .env("HOME", self.home.path())
            .timeout(Duration::from_secs(60));
        command
    }
    /// Runs `bykit read` and returns (exit code, stdout + stderr).
    fn read(&self, args: &[&str]) -> (i32, String) {
        let output = self.cmd().arg("read").args(args).output().unwrap();
        (
            output.status.code().unwrap_or(-1),
            format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ),
        )
    }
    /// The result must be the same with LF, with CRLF, and with a BOM.
    fn check(&self, file: &str, text: &str, args: &[&str], expected: &str) {
        let crlf = text.replace('\n', "\r\n");
        for content in [text.to_owned(), crlf.clone(), format!("\u{feff}{crlf}")] {
            self.write(file, &content);
            assert_eq!(
                self.read(&[&[file], args].concat()),
                (0, expected.to_owned()),
                "{file} {args:?}: {content:?}"
            );
        }
    }
    fn outline(&self, file: &str, text: &str, expected: &str) {
        self.check(file, text, &["--outline"], expected);
    }
    /// `symbol` must be exactly the lines `first` to `last`.
    fn symbol(&self, file: &str, text: &str, symbol: &str, first: usize, last: usize) {
        let expected: String = text
            .lines()
            .enumerate()
            .take(last)
            .skip(first - 1)
            .map(|(i, line)| format!("{}: {line}\n", i + 1))
            .collect();
        self.check(
            file,
            text,
            &["--line-numbers", "--symbol", symbol],
            &expected,
        );
    }
}

// ---- Outlines ----

const GO: &str = "package main

import (
\t\"fmt\"
)

// Max is the limit.
const Max = 10

const (
\t// A is first.
\tA = iota
\tB, C = 1, 2
)

type (
\tPoint struct {
\t\tX int
\t}
\tName string
)

type List[T any] struct {
\titems []T
}

func (l *List[T]) Push(item T) {
\tl.items = append(l.items, item)
}

func (Point) Zero() {}

func Map[K comparable](in <-chan K) <-chan K {
\treturn in
}

var text = `
func fake() {}
}\\`

func main() {
\tfmt.Println(text, '`', \"`\")
}
";

#[test]
fn go_declarations_are_listed_and_selected() {
    let s = Sandbox::new();
    s.outline(
        "a.go",
        GO,
        "(top level only)
8: const Max = 10
10: const (
 12: A = iota
 13: B, C = 1, 2
16: type (
 17: Point struct
 20: Name string
23: type List[T any] struct
27: func (l *List[T]) Push(item T)
31: func (Point) Zero() {}
33: func Map[K comparable](in <-chan K) <-chan K
37: var text = `
41: func main()
",
    );
    for (symbol, first, last) in [
        ("Max", 7, 8),
        ("const", 10, 14),
        ("A", 11, 12),
        ("B", 13, 13),
        ("type.Point", 17, 19),
        ("List", 23, 25),
        ("List.Push", 27, 29),
        ("Zero", 31, 31),
        ("Map", 33, 35),
        ("text", 37, 39),
        ("main", 41, 43),
    ] {
        s.symbol("a.go", GO, symbol, first, last);
    }
}

const JAVA: &str = "package a;

/**
 * Runs.
 * class Fake {}
 */
@Config(
    name = \"x)\",
    value = { 1, 2 }
)
@Deprecated
public final class Runner<T extends Comparable<T>> implements Job {
    String text = \"\"\"
class Hidden {
  say \"hi\" it's }
  \\\"\"\" }
\"\"\";

    char quote = '\"';
}

@interface Marker {}

sealed interface Shape permits Circle {}

record Circle(int r) implements Shape {
}

@Deprecated @Other(1) enum Kind { A, B }
";

#[test]
fn java_types_are_listed_and_selected() {
    let s = Sandbox::new();
    s.outline(
        "A.java",
        JAVA,
        "(types only)
12: public final class Runner<T extends Comparable<T>> implements Job
22: @interface Marker {}
24: sealed interface Shape permits Circle {}
26: record Circle(int r) implements Shape
29: @Deprecated @Other(1) enum Kind { A, B }
",
    );
    for (symbol, first, last) in [
        ("Runner", 3, 20),
        ("Marker", 22, 22),
        ("Circle", 26, 27),
        ("Kind", 29, 29),
    ] {
        s.symbol("A.java", JAVA, symbol, first, last);
    }
    let nested = "class Outer {\n    static class Inner {\n    }\n}\n\nclass Last {}\n";
    s.outline(
        "B.java",
        nested,
        "(types only)\n1: class Outer\n 2: static class Inner\n6: class Last {}\n",
    );
    s.symbol("B.java", nested, "Outer.Inner", 2, 3);
    s.symbol("B.java", nested, "Outer", 1, 4);
}

#[test]
fn outlines_that_may_be_incomplete_say_so() {
    let s = Sandbox::new();
    let none = format!("0 declarations\n{NOTE}\n");
    for (file, text, expected) in [
        (
            "a.lua",
            "function foo()\nend\n",
            format!("{NOTE}\n1: function foo()\n"),
        ),
        (
            "a.vue",
            "<script>\nconst a = 1\n</script>\n",
            format!("{NOTE}\n2: const a = 1\n"),
        ),
        ("a.rb", "def_one\n", none.clone()),
        ("no-extension", "x = 1\n", none),
        ("a.lua", " \n\n", "0 declarations\n".into()),
        (
            "a.go",
            "package a\n",
            "0 declarations\n(top level only)\n".into(),
        ),
        ("a.ts", "go();\n", "0 declarations\n".into()),
        ("a.rs", "use a::b;\n", "0 declarations\n".into()),
        ("a.py", "x = 1\n", "0 declarations\n".into()),
        ("a.PYI", "x: int\n", "0 declarations\n".into()),
        ("a.md", "text\n", "0 declarations\n".into()),
    ] {
        s.outline(file, text, &expected);
    }
}

#[test]
fn the_note_is_on_the_first_page_in_json_and_in_the_overview() {
    let s = Sandbox::new();
    let text: String = (0..100)
        .map(|n| format!("function name_{n:03}() end\n"))
        .collect();
    s.write("a.lua", &text);
    s.write("a.ts", &text);
    s.write("a.txt", "some text\n".repeat(200));
    let page = ["a.lua", "--outline", "--budget", "300"];
    let (code, out) = s.read(&page);
    assert_eq!(code, 0, "{out}");
    let start = format!("{NOTE}\n1: function name_000() end\n");
    assert!(out.starts_with(&start), "{out}");
    assert!(out.contains("next: --page 2"), "{out}");
    let (code, out) = s.read(&[&page[..], &["--page", "2"]].concat());
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains(NOTE), "{out}");
    let (code, out) = s.read(&[&page[..], &["--json"]].concat());
    let value: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, &value["page"]), (0, &Value::from(1)), "{out}");
    assert!(value["output"].as_str().unwrap().starts_with(NOTE), "{out}");
    let (code, out) = s.read(&["a.lua", "--outline", "--all"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(out.lines().nth(1), Some(NOTE), "{out}");

    let (code, out) = s.read(&["a.lua", "--budget", "1000"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.starts_with(&format!("Outline:\n{start}2: function")),
        "{out}"
    );
    let (_, out) = s.read(&["a.txt", "--budget", "1000"]);
    let start = format!("Outline:\n{NOTE}\nFirst lines (use");
    assert!(out.starts_with(&start), "{out}");
    let (_, out) = s.read(&["a.ts", "--budget", "1000"]);
    assert!(
        out.starts_with("Outline:\n1: function name_000() end\n2: function"),
        "{out}"
    );
}

// ---- Names ----

#[test]
fn declarations_have_their_real_names() {
    let s = Sandbox::new();
    for (file, name, line) in [
        ("a.rs", "a", "const fn a() {}"),
        ("a.rs", "b", "pub const unsafe fn b() {}"),
        (
            "a.rs",
            "c",
            "pub(crate) const unsafe extern \"C\" fn c() {}",
        ),
        ("a.rs", "d", "extern \"C\" fn d() {}"),
        ("a.rs", "e", "pub unsafe extern fn e() {}"),
        ("a.rs", "f", "pub(in a::b) async unsafe fn f() {}"),
        ("a.rs", "G", "static mut G: u8 = 0;"),
        ("a.rs", "H", "pub static mut H: u8 = 0;"),
        ("a.rs", "i", "macro_rules! i { () => {} }"),
        ("a.ts", "A", "const enum A { B }"),
        ("a.ts", "C", "export const enum C { D }"),
        ("a.ts", "E", "export declare const enum E { F }"),
        ("a.js", "g", "function* g() {}"),
        ("a.js", "h", "export default async function *h() {}"),
        ("a.js", "i", "function*i() {}"),
        // These names must not change.
        ("a.rs", "J", "pub const J: u8 = 1;"),
        ("a.rs", "mutex", "static mutex: u8 = 0;"),
        ("a.rs", "fn_pointer", "const fn_pointer: u8 = 0;"),
        ("a.rs", "K", "impl K {}"),
        ("a.ts", "fn", "const fn = 1;"),
        ("a.ts", "enumeration", "const enumeration = 1;"),
        ("a.ts", "L", "export enum L { M }"),
        ("a.ts", "n", "export default function n() {}"),
        ("a.py", "o", "async def o(): pass"),
    ] {
        let text = format!("{line}\n");
        // The outline leaves out a `;` at the end; the source keeps it.
        let shown = line.strip_suffix(';').unwrap_or(line);
        s.outline(file, &text, &format!("1: {shown}\n"));
        s.check(
            file,
            &text,
            &["--line-numbers", "--symbol", name],
            &format!("1: {line}\n"),
        );
    }
    let text =
        "namespace N {\n  export const enum Kind { A }\n  export function* walk() {}\n  export const one = 1;\n}\n";
    for (symbol, line) in [("N.Kind", 2), ("N.walk", 3), ("N.one", 4)] {
        s.symbol("a.ts", text, symbol, line, line);
    }
}

// ---- Docs, attributes and decorators ----

const RUST: &str = r##"//! The module.
/// About One.
#[derive(
    Debug,
    Clone, // why ]
)]
// plain
#[serde(rename = "]")] #[must_use]
pub struct One;
/** Block

docs */
impl One {
    /// About run.
    #[inline] // always
    pub fn run() {}
    // About stop.
    fn stop() {}
    #[test] fn hidden() {}
    fn after() {}

    /// Detached.

    fn last() {}
}
#[cfg(test)]
mod tests {
    #![allow(unused)]
    fn t() {}
}
"##;

const TS: &str = "/** Detached. */

/**
 * About Box. @param x
 */
@Component({
  selector: 'box',
  template: `<p>${a ? '}' : ')'}</p>`,
})
// eslint-disable-next-line
@Injectable()
export class Box {
  @Input() name: string;
  size = 1;
  @Output()
  changed = make();

  [key: string]: any; /** about bar */
  bar = 2;
  /** About get. */
  get(id: string): string;
  get(id: unknown) {
    return '';
  }
  // About set.
  set() {}
  @Log() old() {
    go();
  }
  next() {}
}
/** one */ other(); /* two */
export const end = 1;
";

const PY: &str = "import x
@x.route(
    \"/a)\",
    methods=[\"GET\"],
)
# why
@cached
def one():
    pass
# About two.
def two(
    a: int = 1,
) -> int:
    text = \"\"\"
def fake(): pass
\"\"\"
    call(
1)
    return a


class Box:
    \"\"\"Docs.

    name: not a member
class Fake:
    \"\"\"

    @property
    def size(self):
        return 1

    @size.setter
    def resize(
        self, x
    ):
        return x

    last = 1
";

#[test]
fn symbols_include_what_belongs_to_them_above() {
    let s = Sandbox::new();
    for (file, text, symbol, first, last) in [
        ("a.rs", RUST, "One#1", 2, 9),
        ("a.rs", RUST, "One#2", 10, 25),
        ("a.rs", RUST, "One.run", 14, 16),
        ("a.rs", RUST, "One.stop", 18, 18),
        ("a.rs", RUST, "One.after", 20, 20),
        ("a.rs", RUST, "One.last", 24, 24),
        ("a.rs", RUST, "tests", 26, 30),
        ("a.rs", RUST, "tests.t", 29, 29),
        ("a.ts", TS, "Box", 3, 31),
        ("a.ts", TS, "Box.size", 14, 14),
        ("a.ts", TS, "Box.changed", 15, 16),
        ("a.ts", TS, "Box.bar", 19, 19),
        ("a.ts", TS, "Box.get", 20, 24),
        ("a.ts", TS, "Box.set", 26, 26),
        ("a.ts", TS, "Box.next", 30, 30),
        ("a.ts", TS, "end", 33, 33),
        ("a.py", PY, "one", 2, 9),
        ("a.py", PY, "Box.size", 29, 31),
        ("a.py", PY, "Box.resize", 33, 37),
    ] {
        s.symbol(file, text, symbol, first, last);
    }
    // Bare `--symbol One` prefers `struct One` over `impl One` and notes the impl block.
    s.write("a.rs", RUST);
    let (code, out) = s.read(&["a.rs", "--line-numbers", "--symbol", "One"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("9: pub struct One;"), "{out}");
    assert!(out.contains("also impl at L13 (One#2)"), "{out}");
    // The outline still shows the lines of the declarations.
    s.outline(
        "a.rs",
        RUST,
        "9: pub struct One
13: impl One
 16: pub fn run() {}
 18: fn stop() {}
 19: #[test] fn hidden() {}
 20: fn after() {}
 24: fn last() {}
27: mod tests
 29: fn t() {}
",
    );
}

#[test]
fn unclear_lines_above_are_left_out() {
    let s = Sandbox::new();
    for (file, above) in [
        ("a.ts", "@A({"),
        ("a.ts", "@A(]"),
        ("a.ts", "@A('"),
        ("a.ts", "@A() x;"),
        ("a.ts", "x } */"),
        ("a.ts", "* b */"),
        ("a.ts", "// plain"),
        ("a.ts", "/* plain */"),
        ("a.rs", "#[a"),
        ("a.rs", "#![a]"),
        ("a.rs", "#[a] struct A {}"),
        ("a.rs", "//// plain"),
        ("a.py", "@a b"),
        ("a.py", "# plain"),
        ("A.java", "@interface B {}"),
        ("a.scala", "/** Unknown language. */"),
    ] {
        let line = if file == "a.py" {
            "class f: pass"
        } else {
            "class f {}"
        };
        let line = if file == "a.rs" { "fn f() {}" } else { line };
        s.symbol(file, &format!("\n{above}\n{line}\n"), "f", 3, 3);
    }
}

// ---- Text that looks like a declaration ----

#[test]
fn text_is_not_in_the_outline() {
    let s = Sandbox::new();
    for (file, text, expected) in [
        (
            "a.ts",
            "const q = `\nfunction fake() {}\n${`\nclass Fake {}\n`}\nexport const no = 1;\n`;\n/*\nfunction old() {}\n*/\nfunction real() {}\n",
            "1: const q = `\n11: function real() {}\n",
        ),
        // The members after such a text still belong to the class.
        (
            "a.ts",
            "class A {\n  q = `\nselect\n`;\n  run() {}\n}\n",
            "1: class A\n 2: q = `\n 5: run() {}\n",
        ),
        // Quotes in regular expressions, next to divisions.
        (
            "a.js",
            "const a = /[`'\"/]/, b = x / y;\nif (!/`/.test(a)) go((1 + 2) / 3);\nfunction real() {}\nconst t = `\nfunction fake() {}\n`;\n",
            "1: const a = /[`'\"/]/, b = x / y\n3: function real() {}\n4: const t = `\n",
        ),
        (
            "a.rs",
            "/* a /* b */\nfn old() {}\n*/\nconst T: &str = r#\"\nfn fake() {}\n\"#;\nconst U: &str = \"\nstruct Fake;\n\";\nfn real<'a>(c: char) -> bool { c == '\"' }\n",
            "4: const T: &str = r#\"\n7: const U: &str = \"\n10: fn real<'a>(c: char) -> bool { c == '\"' }\n",
        ),
        // Quotes in the text of JSX are not strings.
        (
            "a.tsx",
            "const q = `\nfunction fake() {}\n`;\nfunction View() {\n  return <p>it's `</p>;\n}\nconst r = `\nfunction shown() {}\n`;\nexport function last() {}\n",
            "1: const q = `\n4: function View()\n7: const r = `\n10: export function last() {}\n",
        ),
    ] {
        s.outline(file, text, expected);
    }
    let python = "8: def one():
11: def two(
22: class Box:
 30: def size(self):
 34: def resize(
 39: last = 1
";
    s.outline("a.py", PY, python);
    s.outline("a.pyi", PY, python);
}

#[test]
fn an_unclear_scan_hides_nothing() {
    let s = Sandbox::new();
    let unknown = format!("{NOTE}\n2: class Old\n4: class Real\n");
    for (file, text, expected) in [
        // One backtick too many.
        (
            "a.ts",
            "const a = `;\nfunction one() {}\nconst b = `x`;\nfunction two() {}\n",
            "1: const a = `\n2: function one() {}\n3: const b = `x`\n4: function two() {}\n",
        ),
        // A regular expression where a division could be, with another backtick below.
        (
            "a.ts",
            "if (a) /`/.test(b);\nfunction one() {}\nconst t = `x`, u = '`';\nfunction two() {}\n",
            "2: function one() {}\n3: const t = `x`, u = '`'\n4: function two() {}\n",
        ),
        // A quote or a bracket that does not fit.
        (
            "a.ts",
            "const t = `\nfunction shown() {}\n`;\nconst a = 'x;\n",
            "1: const t = `\n2: function shown() {}\n4: const a = 'x\n",
        ),
        (
            "a.ts",
            "const t = `\nfunction shown() {}\n`;\ngo(];\n",
            "1: const t = `\n2: function shown() {}\n",
        ),
        ("a.rs", "/*\nfn one() {}\n", "2: fn one() {}\n"),
        (
            "a.py",
            "x = \"\"\"\ndef one(): pass\n",
            "2: def one(): pass\n",
        ),
        (
            "a.scala",
            "/*\nclass Old\n*/\nclass Real\n",
            unknown.as_str(),
        ),
        // Kotlin has rules of its own, which skip the comment.
        ("a.kt", "/*\nclass Old\n*/\nclass Real\n", "4: class Real\n"),
    ] {
        s.outline(file, text, expected);
    }
}

// ---- Where blocks end ----

#[test]
fn python_stubs_use_indentation_and_nothing_is_cut() {
    let s = Sandbox::new();
    for file in ["a.py", "a.pyi"] {
        s.symbol(file, PY, "two", 11, 19);
        s.symbol(file, PY, "Box", 22, 39);
    }
    let text = "from typing import overload

@overload
def f(
    a: int = ...,
) -> int: ...
@overload
def f(a: str) -> str: ...

LIMIT: int
";
    s.symbol("a.pyi", text, "f#1", 3, 6);
    s.symbol("a.pyi", text, "f#2", 7, 8);
    // A bracket is never closed, so only the closing one shows that the signature goes on.
    let text = "x = (\ndef f(\n    a,\n):\n    return a\nnext()\n";
    s.symbol("a.py", text, "f", 2, 5);
}

#[test]
fn strings_over_several_lines_do_not_end_a_block() {
    let s = Sandbox::new();
    for (file, block) in [
        // JS strings that go on after a `\`.
        (
            "a.js",
            "function f() {\n  a('it \\\n}');\n  b(\"\\\n} \\\n}\");\n  go();\n}\n",
        ),
        ("a.ts", "const f = 'a;\\\n}';\n"),
        // A Go raw string has no escapes.
        (
            "a.go",
            "func f() string {\n\tgo(`}\\`, \"}\", '}')\n\treturn `\n}\\`\n}\n",
        ),
        // A Java text block.
        (
            "A.java",
            "class f {\n  String a = \"\"\"\n    it's } \\\"\"\" \" }\n    \"\"\";\n  String b = \"\";\n}\n",
        ),
        // Go ends a statement at the end of a line, unless it has to go on.
        ("a.go", "var f = <-ch\n"),
        ("a.go", "var f = 1 >\n\t2\n"),
        ("a.go", "var f = a +\n\tb.\n\t\tc\n"),
        ("a.go", "type f struct\n{\n\tA int\n}\n"),
        ("a.go", "func f(a int) <-chan struct{} {\n\treturn a\n}\n"),
        // Divisions after `)`.
        (
            "a.ts",
            "function f() {\n  const a = ((x+y)/2)/3, b = \"}\";\n  return (a) / 2 + '}' + b / 2;\n}\n",
        ),
        (
            "a.jsx",
            "function f(a) {\n  return <p>{a}/{g('x')}</p>;\n}\n",
        ),
    ] {
        let last = block.lines().count();
        s.symbol(file, &format!("{block}\nrest();\n"), "f", 1, last);
    }
}

#[test]
fn an_unclear_slash_or_string_goes_up_to_the_next_declaration() {
    let s = Sandbox::new();
    for first in [
        "function f() {\n  if (a) /}/.test(b);\n  go();\n}\nrest();\n",
        "function f() {\n  if (a) /[\"']\\}/.test(b);\n  go();\n}\nrest();\n",
        // The string should have ended in the line after the `\`.
        "function f() {\n  a('\\\n}\n}\nrest();\n",
    ] {
        let last = first.lines().count();
        s.symbol(
            "a.ts",
            &format!("{first}function next() {{}}\n"),
            "f",
            1,
            last,
        );
    }
}

#[test]
fn huge_broken_files_are_read_in_linear_time() {
    let s = Sandbox::new();
    for text in [
        format!("function f() {{\n'{}\n}}\n", "\\'".repeat(100_000)),
        format!("function f() {{\n{}\n}}\n", "=/[".repeat(100_000)),
        format!("function f() {{\n{}\n}}\n", "()/{}".repeat(100_000)),
        format!("function f() {{\n{}", "({[`${".repeat(50_000)),
        format!("function f() {{}} =\n{}", "// x\n\n".repeat(20_000)),
    ] {
        s.write("a.js", &text);
        let start = text.get(..14).unwrap();
        let (code, out) = s.read(&["a.js", "--line-numbers", "--symbol", "f"]);
        assert_eq!(code, 0, "{start}");
        assert!(out.starts_with("1: function f() {"), "{start}");
        let (code, _) = s.read(&["a.js", "--outline"]);
        assert_eq!(code, 0, "{start}");
    }
}

/// PowerShell and cmd pass `src/*/index.ts` on as it is.
#[test]
fn a_pattern_reads_the_files_it_matches() {
    let s = Sandbox::new();
    for folder in ["src/a", "src/b", "src/b/deep", "skipped/c"] {
        fs::create_dir_all(s.root.path().join(folder)).unwrap();
    }
    s.write(".gitignore", "skipped/\n");
    s.write("src/a/index.ts", "one\ntwo\n");
    s.write("src/b/index.ts", "three\nfour\n");
    s.write("src/b/deep/index.ts", "five\nsix\n");
    s.write("src/b/other.ts", "seven\n");
    s.write("skipped/c/index.ts", "eight\n");
    s.write("[id].ts", "nine\n");
    let sep = if cfg!(windows) { "\\" } else { "/" };
    let both = "==> src/a/index.ts <==\none\ntwo\n\n==> src/b/index.ts <==\nthree\nfour\n";
    for pattern in ["src/*/index.ts", "./src/*/index.ts", "src/{a,b}/index.ts"] {
        assert_eq!(s.read(&[pattern]), (0, both.to_owned()), "{pattern}");
    }
    assert_eq!(
        s.read(&[&["src", "*", "index.ts"].join(sep)]),
        (0, both.to_owned())
    );
    let (code, all) = s.read(&["src/**/index.ts"]);
    assert_eq!((code, all.matches("==> ").count()), (0, 3), "{all}");
    let (code, all) = s.read(&["*/*/index.ts"]);
    assert_eq!((code, all.matches("==> ").count()), (0, 2), "{all}");
    // One match reads as that file does, and a range counts for every match.
    assert_eq!(s.read(&["src/a/*.ts"]), s.read(&["src/a/index.ts"]));
    let (code, ranges) = s.read(&["src/*/index.ts:2-2"]);
    assert_eq!(code, 0, "{ranges}");
    assert!(
        ranges.contains("two") && ranges.contains("four"),
        "{ranges}"
    );
    assert!(
        !ranges.contains("one") && !ranges.contains("three"),
        "{ranges}"
    );
    // A name that exists as written is no pattern.
    assert_eq!(s.read(&["[id].ts"]), (0, "nine\n".to_owned()));
    let (code, missing) = s.read(&["src/*/none.ts"]);
    assert_eq!(code, 2, "{missing}");
    assert!(
        missing.contains("no file matches src/*/none.ts"),
        "{missing}"
    );
}

#[test]
fn printed_commands_quote_what_a_shell_would_change() {
    let s = Sandbox::new();
    let body: String = (0..400)
        .map(|i| format!("const value{i} = {i};\n"))
        .collect();
    let names = [
        "app (x).ts",
        "[id].ts",
        "$a.ts",
        "a&b;c.ts",
        "it's.ts",
        "plain.ts",
    ];
    for name in names {
        s.write(name, &body);
        let output = s.cmd().args(["inspect", name]).output().unwrap();
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        let shown = match name {
            "plain.ts" => name.to_owned(),
            "it's.ts" => format!("\"{name}\""),
            _ => format!("'{name}'"),
        };
        assert!(
            text.contains(&format!("rest: bykit read {shown} --lines ")),
            "{name}: {text}"
        );
    }
}

#[test]
fn a_folder_that_exists_is_no_character_class() {
    let s = Sandbox::new();
    fs::create_dir_all(s.root.path().join("app/[id]")).unwrap();
    fs::create_dir_all(s.root.path().join("app/i")).unwrap();
    s.write("app/[id]/page.ts", "literal\n");
    s.write("app/i/other.ts", "class\n");
    let (code, text) = s.read(&["app/[id]/*.ts"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("literal") && !text.contains("class"),
        "{text}"
    );
}
