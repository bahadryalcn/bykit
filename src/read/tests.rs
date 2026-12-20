use super::*;

fn scan(lines: &[&str], extension: &str) -> (Vec<Place>, Vec<Decl>) {
    let places = places(lines, extension);
    assert_eq!(places.len(), lines.len());
    let declarations = declarations(lines, &places, extension);
    (places, declarations)
}

fn outline(text: &str, extension: &str) -> String {
    let lines: Vec<_> = text.lines().collect();
    let (_, declarations) = scan(&lines, extension);
    declarations
        .iter()
        .map(|decl| outline_line(&lines, decl, extension, true) + "\n")
        .collect()
}

/// The numbers of the first and the last line of the only declaration of that name.
fn symbol(text: &str, extension: &str, name: &str) -> (usize, usize) {
    let lines: Vec<_> = text.lines().collect();
    let (places, declarations) = scan(&lines, extension);
    let hits = find_symbol(&declarations, name, true);
    assert_eq!(hits.len(), 1, "{name}");
    let (first, end) = block(&lines, &places, &declarations, hits[0].0, extension);
    (first + 1, end)
}

fn check(text: &str, extension: &str, expected: &str, symbols: &[(&str, usize, usize)]) {
    assert_eq!(outline(text, extension), expected, "{extension}");
    for (name, first, last) in symbols {
        let found = symbol(text, extension, name);
        assert_eq!(found, (*first, *last), "{extension} {name}");
    }
}

#[test]
fn java_types_need_no_indentation() {
    let text = r#"class Outer {
class Near {
}
enum Kind { A { class Hidden {} }, B; static class Held {} }
  void run() {
    class Local {}
    Object o = new Object() { class Anonymous {} };
  }
  /** Docs. */
  @Config(name = "x)", value = {1, 2}) @a.b.Other public static non-sealed
  // why
  class
    Late<T extends Near> {
    record Point(int x) {}
  }
  int[] record = {1};
  Class<?> type = Near.class;
@interface Mark { int value() default 1; }
}
class Last {} class Same {}
"#;
    check(
        text,
        "java",
        "1: class Outer
 2: class Near
 4: enum Kind { A { class Hidden {} }, B; static class Held {} }
  4: enum Kind { A { class Hidden {} }, B; static class Held {} }
 13: Late<T extends Near>
  14: record Point(int x) {}
 18: @interface Mark { int value() default 1; }
20: class Last {} class Same {}
20: class Last {} class Same {}
",
        &[
            ("Outer", 1, 19),
            ("Outer.Near", 2, 3),
            ("Outer.Kind.Held", 4, 4),
            ("Late", 9, 15),
            ("Outer.Late.Point", 14, 14),
            ("Last", 20, 20),
            ("Same", 20, 20),
        ],
    );
    // Without a closing bracket, only the indentation is left.
    check(
        "class A {\n    class B {\n    }\nclass C {}\n",
        "java",
        "1: class A\n 2: class B\n4: class C {}\n",
        &[],
    );
}

#[test]
fn rust_unions_foreign_items_raw_names_and_attributes() {
    let text = r#"union Raw {
    a: u8,
}
pub union r#union { b: u8 }
unsafe extern "C" {
    pub safe fn foreign(
        a: u8,
    );
    static mut COUNT: u8;
}
mod r#async {
    extern "C" {
        fn r#type();
    }
    /// About last.
    #[test] #[ignore = "]"] pub fn last() {}
}
#[derive(Debug)] struct r#struct;
impl r#trait for r#struct {
    fn r#fn() {}
}
extern crate core;
/*
#[test] fn fake() {}
*/
"#;
    check(
        text,
        "rs",
        r#"1: union Raw
4: pub union r#union { b: u8 }
5: unsafe extern "C"
 6: pub safe fn foreign(
 9: static mut COUNT: u8
11: mod r#async
 12: extern "C"
  13: fn r#type()
 16: #[test] #[ignore = "]"] pub fn last() {}
18: #[derive(Debug)] struct r#struct
19: impl r#trait for r#struct
 20: fn r#fn() {}
"#,
        &[
            ("Raw", 1, 3),
            ("union", 4, 4),
            ("extern", 5, 10),
            ("foreign", 6, 8),
            ("COUNT", 9, 9),
            ("async::type", 13, 13),
            ("async.last", 15, 16),
            ("struct.fn", 20, 20),
        ],
    );
    for (symbol, plain) in [
        ("r#type", "type"),
        ("a::r#type#2", "a.type#2"),
        ("r#2", "r#2"),
        ("bar#type", "bar#type"),
    ] {
        assert_eq!(without_raw(symbol), plain);
    }
    // A union is only a declaration in Rust.
    assert_eq!(outline("union all\n", "sql"), "");
}

#[test]
fn script_decorators_and_default_exports() {
    let text = "export default class extends Base {
  @Input() name: string;
  @Log({ a: [')'] }) @Other async run() {}
  @Log()
  after = 1;
}
@Injectable() export class Service {
  go() {}
}
namespace Api {
  export async function load() {}
}
/*
@param type text
*/
const twice = `
@a() class Fake {}
`;
";
    check(
        text,
        "ts",
        "1: export default class extends Base
 2: @Input() name: string
 3: @Log({ a: [')'] }) @Other async run() {}
 5: after = 1
7: @Injectable() export class Service
 8: go() {}
10: namespace Api
 11: export async function load() {}
16: const twice = `
",
        &[
            ("default", 1, 6),
            ("default.run", 3, 3),
            ("after", 4, 5),
            ("Service", 7, 9),
            ("Api.load", 11, 11),
        ],
    );
    // In an unsure place, this could be a comment.
    assert_eq!(outline("/*\n@param type text\n", "ts"), "");
    for line in [
        "export default {}",
        "export default function () {}",
        "export default function* () {}",
        "export default async () => {}",
        "export default () => {}",
        "export default class {}",
        "export default class<T> {}",
        "export default memo(View);",
        "export default new Store();",
        "export default [1];",
    ] {
        let shown = line.strip_suffix(';').unwrap_or(line);
        assert_eq!(outline(line, "js"), format!("1: {shown}\n"));
        assert_eq!(symbol(line, "js", "default"), (1, 1), "{line}");
    }
    for line in [
        "export default name",
        "export default name;",
        "export default a.b; // why",
        "export default name as Other;",
        "export defaults (1);",
    ] {
        assert_eq!(outline(line, "ts"), "");
    }
    let text = "export default make({\n  a: 1,\n})\nrest()\n";
    assert_eq!(symbol(text, "js", "default"), (1, 3));
}

#[test]
fn python_lines_in_brackets_or_after_a_backslash() {
    let text = "class Box(
    Base,
    metaclass=Meta,
):
    first = [
1,
]
    second = 1 + \\
2
    def run(self):
        a = 1
# old
        return a \\
+ 2
    # About last.
    def last(self):
        pass

# About end.
def end():
    pass
    # inside
# after
";
    check(
        text,
        "py",
        "1: class Box(
 5: first = [
 8: second = 1 + \\
 10: def run(self):
 16: def last(self):
20: def end():
",
        &[
            ("Box", 1, 17),
            ("Box.first", 5, 7),
            ("Box.second", 8, 9),
            ("Box.run", 10, 14),
            ("Box.last", 16, 17),
            ("end", 20, 22),
        ],
    );
}

#[test]
fn the_next_declaration_keeps_its_docs() {
    let text = "function f() {
  a(]);
}

/**
 * About next.
 */
// eslint
@dec()
class next {}
";
    assert_eq!(symbol(text, "ts", "f"), (1, 3));
    assert_eq!(symbol(text, "ts", "next"), (5, 10));
    // Its first overload signature, too.
    let text = "declare function f(): void
/** About g. */
declare function g(a: 1): void;
declare function g(a: 2): void;
function g(a) {}
";
    assert_eq!(symbol(text, "ts", "f"), (1, 1));
    assert_eq!(symbol(text, "ts", "g"), (2, 5));
}

const JSX_TEXT: &str = r#"const One = () =>
  <Box.Item a="it's }
" b={`
function no() {}
`} {...rest} /* } */>
    don't "{x ? <b>`</b> : '}'} // {/* ' */}
    <></><br/>{list.map((a) => <li key={a}>{a}/{b}</li>)}
  </Box.Item >
rest()
const two = <T,>(a: T) => a < 1
rest()
const three = 1 << 2
rest()
const text = `
function fake() {}
`
const map: Map<string, number> = new Map<
  string,
  number
>()
rest()
const four = <T>(a: T) => a > 1
const five = `
function shown() {}
`
"#;

#[test]
fn jsx_elements_are_skipped_and_anything_else_is_unsure() {
    check(
        JSX_TEXT,
        "tsx",
        "1: const One = () =>
10: const two = <T,>(a: T) => a < 1
12: const three = 1 << 2
14: const text = `
17: const map: Map<string, number> = new Map<
22: const four = <T>(a: T) => a > 1
23: const five = `
24: function shown() {}
",
        &[
            ("One", 1, 8),
            ("two", 10, 10),
            ("three", 12, 12),
            ("text", 14, 16),
            ("map", 17, 20),
        ],
    );
    // Where an element ends. Type parameters and broken elements have no end.
    for (text, end) in [
        ("<a/>", Some((0, 4))),
        ("<a>\n</a> x", Some((1, 4))),
        ("<></>;", Some((0, 5))),
        ("<a b='\\'/>", Some((0, 10))),
        ("<a:b c-d={<e/>}/>", Some((0, 17))),
        ("<T>(a: T) => a", None),
        ("<T>(a: T): T; }", None),
        ("<a><b></a></b>", None),
        ("<a>}</a>", None),
        ("<a b={(}/>", None),
        ("<a", None),
        ("<a>", None),
    ] {
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(element(&lines, 0, 0, "tsx"), end, "{text}");
    }
    // If the rest does not fit together, only what is above the first element is certain.
    assert_eq!(
            outline(
                "const q = `\nfunction no() {}\n`;\nconst a = <b/>;\nconst r = `\nfunction shown() {}\n`;\ngo(];\n",
                "jsx"
            ),
            "1: const q = `\n4: const a = <b/>\n5: const r = `\n6: function shown() {}\n"
        );
    // After `}`, this can be a regular expression, also in files that can hold JSX.
    let text = "function f() {\n  if (a) {\n  }\n  /['}]/.test(a)\n}\nrest()\nfunction g() {}\n";
    assert_eq!(symbol(text, "js", "f"), (1, 6));
}

#[test]
fn many_overloads_are_merged() {
    let mut text = "function f(a: string): void;\n".repeat(20_000);
    text.push_str("function f() {}\nfunction g(): void;\nfunction h() {}\n");
    assert_eq!(
        outline(&text, "ts"),
        "20001: function f() {}  (+20000 overloads)
20002: function g(): void
20003: function h() {}
"
    );
}

#[test]
fn automatic_source_index_handles_single_and_dense_declarations() {
    let mut single = format!("fn alone() {{\n{}}}\n", "    // padding\n".repeat(1800));
    focus_source(Path::new("sample.rs"), &mut single, RANGE_BUDGET);
    assert!(single.contains("1: fn alone()") && !single.contains("padding"));

    let mut dense: String = (0..800)
        .map(|n| format!("fn value{n}() -> usize {{ {n} }}\n"))
        .collect();
    let original = dense.clone();
    focus_source(Path::new("sample.rs"), &mut dense, RANGE_BUDGET);
    assert!(dense.contains("800: value799") && dense.len() < original.len());
    for path in ["sample.md", "sample.json", "sample.txt"] {
        let mut data = original.clone();
        focus_source(Path::new(path), &mut data, RANGE_BUDGET);
        assert_eq!(data, original);
    }
}

#[test]
fn automatic_overview_keeps_later_symbols_after_long_inline_bodies() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("inline.rs");
    let source = format!(
        "fn first() {{ /* {} */ }}\nfn last() {{}}\n",
        "padding".repeat(200)
    );
    std::fs::write(&path, &source).unwrap();
    let get = |outline, all| {
        let opts = Opts {
            budget: 300,
            all,
            json: false,
            page: None,
            slack: 0,
        };
        read(
            &path, None, false, None, None, outline, None, None, &opts, None,
        )
        .unwrap()
        .text
    };
    assert!(get(false, false).starts_with("Outline:\n1: first\n2: fn last()"));
    assert!(get(true, false).contains("padding"));
    assert_eq!(get(false, true), source);
}
