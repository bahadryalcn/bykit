use crate::{
    files::Document,
    input,
    paging::{self, Body, Opts, Overview},
    Result,
};
use regex::Regex;
use std::path::Path;

struct Decl {
    /// The line that the outline shows. It has the name.
    line: usize,
    /// The first line. Only a Java header can start above its name.
    start: usize,
    name: String,
    /// The path of containers (class, interface, namespace, impl, trait, module) a member
    /// belongs to, joined with `.`, e.g. `outer.Engine`; `None` at top level, except for a Go
    /// method, which belongs to its receiver type. A Rust `extern` block is not in the path.
    owner: Option<String>,
    /// Containers around it: 0 at top level.
    depth: usize,
    /// Lines of TypeScript overload signatures merged into this implementation.
    overloads: Vec<usize>,
}

impl Decl {
    fn new(line: usize, name: &str, owner: Option<&str>, depth: usize) -> Self {
        Self {
            line,
            start: line,
            name: name.to_owned(),
            owner: owner.map(str::to_owned),
            depth,
            overloads: Vec::new(),
        }
    }
}

/// A container still open while scanning, by indentation.
struct Open {
    path: String,
    indent: usize,
    /// Indentation of its members, learned from the first one.
    members: Option<usize>,
}

const NOT_MEMBERS: [&str; 16] = [
    "if", "for", "while", "switch", "catch", "return", "else", "do", "try", "with", "new", "throw",
    "await", "yield", "super", "delete",
];

fn indent_of(line: &str) -> usize {
    line.chars().take_while(|c| c.is_whitespace()).count()
}

/// The Markdown code fence on a line: its character, its length and the text after it.
fn fence(line: &str) -> Option<(char, usize, &str)> {
    let text = line.trim_start_matches(' ');
    let mark = text.chars().next().filter(|c| ['`', '~'].contains(c))?;
    let info = text.trim_start_matches(mark);
    let length = text.len() - info.len();
    (line.len() - text.len() <= 3 && length >= 3).then_some((mark, length, info))
}

/// The top-level declarations of a Go file, and the lines of its groups (`const (`).
fn go_declarations(lines: &[&str], places: &[Place]) -> Vec<Decl> {
    let method = Regex::new(r"^func\s*\(\s*(?:\w+\s+)?\*?\s*(\w+)[^)]*\)\s*(\w+)")
        .expect("constant Go method regex");
    let group = Regex::new(r"^(type|var|const)\s*\(").expect("constant Go group regex");
    let single =
        Regex::new(r"^(?:func|type|var|const)\s+(\w+)").expect("constant Go declaration regex");
    let mut found = Vec::new();
    // The open group, and the indentation of its lines, learned from the first one.
    let mut open: Option<(String, Option<usize>)> = None;
    for (index, line) in lines.iter().enumerate() {
        let text = line.trim_start();
        let comment = text.starts_with("//") || text.starts_with("/*");
        if places[index] == Place::Text || text.is_empty() || comment {
            continue;
        }
        let width = indent_of(line);
        if width > 0 {
            let Some((owner, members)) = &mut open else {
                continue;
            };
            let end = text
                .find(|c: char| !c.is_alphanumeric() && c != '_')
                .unwrap_or(text.len());
            if width == *members.get_or_insert(width) && end > 0 {
                found.push(Decl::new(index, &text[..end], Some(owner.as_str()), 1));
            }
            continue;
        }
        open = None;
        if let Some(c) = method.captures(line) {
            found.push(Decl::new(index, &c[2], Some(&c[1]), 0));
        } else if let Some(c) = group.captures(line) {
            open = Some((c[1].to_owned(), None));
            found.push(Decl::new(index, &c[1], None, 0));
        } else if let Some(c) = single.captures(line) {
            found.push(Decl::new(index, &c[1], None, 0));
        }
    }
    found
}

const JAVA_TYPES: [&str; 4] = ["class", "interface", "enum", "record"];
/// `non` is the start of `non-sealed`.
const JAVA_MODIFIERS: [&str; 9] = [
    "public",
    "protected",
    "private",
    "abstract",
    "final",
    "static",
    "sealed",
    "non",
    "strictfp",
];

/// What the code since the last member of a Java file or type can become.
#[derive(Clone, Copy)]
enum Header<'a> {
    /// So far, there are only modifiers and annotations.
    Modifiers,
    /// The name of an annotation has to go on, after its `@` or a `.` in it.
    At,
    /// It ends with the name of an annotation, or with its `(…)`.
    Annotation,
    /// It ends with `class` or similar, so the name of the type is next.
    Kind,
    /// The line and the name of a type. A `{` starts its body.
    Type(usize, &'a str),
    /// Another member.
    Other,
}

/// The types of a Java file: the top-level ones, and those directly inside another one.
/// `None` if brackets or quotes do not fit together.
fn java_types(lines: &[&str]) -> Option<Vec<Decl>> {
    let mut scan = Scan::new("java");
    let mut found: Vec<Decl> = Vec::new();
    // The paths of the types around the code. They are the first open brackets, so more
    // open ones mean that the code is in a method, in parentheses and so on.
    let mut types: Vec<String> = Vec::new();
    let mut header = Header::Modifiers;
    let mut start = None;
    for (index, line) in lines.iter().enumerate() {
        let bytes = line.as_bytes();
        let mut at = scan.begin(bytes)?;
        while let Some(next) = scan.next_code(bytes, at) {
            let byte = bytes[next];
            let direct = scan.open.len() == types.len();
            let length = if is_word(byte) {
                bytes[next..].iter().take_while(|b| is_word(**b)).count()
            } else {
                scan.token(line, next)?
            };
            at = next + length;
            let text = &line[next..at];
            if byte == b'}' {
                // It can close a type, or the block of a member.
                if scan.open.len() <= types.len() {
                    types.truncate(scan.open.len());
                    header = Header::Modifiers;
                    start = None;
                }
                continue;
            }
            if !direct {
                continue;
            }
            let first = *start.get_or_insert(index);
            header = match (header, byte) {
                (_, b';') => {
                    start = None;
                    Header::Modifiers
                }
                (Header::Type(line, name), b'{') => {
                    let owner = types.last().map(String::as_str);
                    let mut decl = Decl::new(line, name, owner, types.len());
                    decl.start = first;
                    types.push(qualified(&decl));
                    found.push(decl);
                    start = None;
                    Header::Modifiers
                }
                (Header::Type(..), b'=') => Header::Other,
                (Header::Type(..), _) => header,
                (Header::Modifiers | Header::Annotation, b'@') => Header::At,
                (Header::Annotation, b'.') => Header::At,
                (Header::Annotation, b'(') => Header::Annotation,
                (Header::Modifiers, b'-') => Header::Modifiers,
                (Header::At, _) if text == "interface" => Header::Kind,
                (Header::At, _) if is_word(byte) => Header::Annotation,
                (Header::Modifiers | Header::Annotation, _) if JAVA_TYPES.contains(&text) => {
                    Header::Kind
                }
                (Header::Modifiers | Header::Annotation, _) if JAVA_MODIFIERS.contains(&text) => {
                    Header::Modifiers
                }
                (Header::Kind, _) if is_word(byte) => Header::Type(index, text),
                _ => Header::Other,
            };
        }
        scan.space();
    }
    (scan.place() == Place::Code).then_some(found)
}

/// The same by indentation, for files whose brackets or quotes do not fit together.
fn java_types_by_indentation(lines: &[&str], places: &[Place]) -> Vec<Decl> {
    let class = Regex::new(r"^(?:@[\w.]+(?:\([^)]*\))?\s+)*(?:(?:public|protected|private|abstract|final|static|sealed|non-sealed|strictfp)\s+)*(?:class|interface|enum|record|@interface)\s+([\w$]+)").expect("constant Java type regex");
    let mut found = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let text = line.trim_start();
        // A `{` at the start of a line belongs to the line above.
        let skipped = ["//", "/*", "*", "{"].iter().any(|p| text.starts_with(p));
        if places[index] == Place::Text || text.is_empty() || skipped {
            continue;
        }
        let width = indent_of(line);
        while open.last().is_some_and(|outer| width <= outer.indent) {
            open.pop();
        }
        let expected = match open.last_mut() {
            Some(outer) => *outer.members.get_or_insert(width),
            None => 0,
        };
        if width != expected {
            continue;
        }
        if let Some(c) = class.captures(text) {
            let owner = open.last().map(|outer| outer.path.clone());
            let path = match &owner {
                Some(owner) => format!("{owner}.{}", &c[1]),
                None => c[1].to_owned(),
            };
            found.push(Decl::new(index, &c[1], owner.as_deref(), open.len()));
            open.push(Open {
                path,
                indent: width,
                members: None,
            });
        }
    }
    found
}

// The body of a Rust container can start on an unindented continuation line.
fn rust_header_end(lines: &[&str], start: usize, first: &str) -> usize {
    let mut scan = Scan::new("rs");
    let mut angles = 0usize;
    for (index, line) in lines.iter().enumerate().skip(start) {
        let line = if index == start { first } else { line };
        let Some(mut at) = scan.begin(line.as_bytes()) else {
            break;
        };
        while let Some(next) = scan.next_code(line.as_bytes(), at) {
            if scan.open.is_empty() {
                match line.as_bytes()[next] {
                    b'<' => angles += 1,
                    b'>' if next == 0 || line.as_bytes()[next - 1] != b'-' => {
                        angles = angles.saturating_sub(1);
                    }
                    b'{' | b';' if angles == 0 => return index,
                    _ => {}
                }
            }
            let Some(length) = scan.token(line, next) else {
                return start;
            };
            at = next + length;
        }
    }
    start
}

fn declarations(lines: &[&str], places: &[Place], extension: &str) -> Vec<Decl> {
    match extension {
        "go" => return go_declarations(lines, places),
        "java" => {
            return java_types(lines).unwrap_or_else(|| java_types_by_indentation(lines, places))
        }
        _ => {}
    }
    let python = PYTHON.contains(&extension);
    let script = SCRIPTS.contains(&extension);
    if MARKDOWN.contains(&extension) {
        let mut open: Option<(char, usize)> = None;
        return lines
            .iter()
            .enumerate()
            .filter(|(_, line)| {
                match (open, fence(line)) {
                    (None, Some((mark, length, info))) if mark == '~' || !info.contains('`') => {
                        open = Some((mark, length));
                    }
                    (Some((mark, least)), Some((same, length, info)))
                        if same == mark && length >= least && info.trim().is_empty() =>
                    {
                        open = None;
                    }
                    _ => {}
                }
                open.is_none()
                    && line.starts_with('#')
                    && line.trim_start_matches('#').starts_with(' ')
            })
            .map(|(index, line)| Decl::new(index, line.trim_start_matches('#').trim(), None, 0))
            .collect();
    }
    let top = Regex::new(r#"^(?:(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+(?:"[^"]*"\s+)?)?fn\s+(?:r#)?(\w+)|macro_rules!\s*(?:r#)?(\w+)|(?:export\s+(?:default\s+)?)?(?:declare\s+)?(?:abstract\s+)?(?:async\s+)?(?:function\s*\*\s*|(?:function|class|interface|type|const\s+enum|enum|const|let|var|namespace)\s+)(?:r#)?([\w$]+)|(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?(?:struct|enum|trait|type|mod|const|static\s+mut|static|impl)\s+(?:r#)?([\w]+)|(?:async\s+)?(?:def|class)\s+([\w]+))"#).expect("constant declaration regex");
    let implementation = Regex::new(
        r"^(?:unsafe\s+)?impl(?:<[^>{]*>)?\s+(?:!?[\w:#]+(?:<[^{]*?>)?\s+for\s+)?&?(?:r#)?([\w]+)",
    )
    .expect("constant impl regex");
    let container = Regex::new(r"^(?:(?:export\s+)?(?:default\s+)?(?:declare\s+)?(?:abstract\s+)?(?:class|interface|namespace)\b|(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?(?:impl|trait|mod)\b)").expect("constant container regex");
    // Both only for Rust. Foreign items are in the module around their block.
    let rust = |pattern: &str| {
        (extension == "rs").then(|| Regex::new(pattern).expect("constant Rust regex"))
    };
    let union = rust(r"^(?:pub(?:\([^)]*\))?\s+)?union\s+(?:r#)?(\w+)");
    let foreign = rust(r#"^(?:unsafe\s+)?(extern)\s*(?:"[^"]*"\s*)?\{"#);
    let rust_impl = rust(
        r"^(?:unsafe\s+)?impl(?:<[^>{]*>)?\s+(?:!?[\w:#]+(?:<[^{]*?>)?\s+for\s+)?&?(?:::\s*)?(?:(?:r#)?\w+\s*::\s*)*(?:r#)?(\w+)",
    );
    let implementation = rust_impl.as_ref().unwrap_or(&implementation);
    let macro_call = rust(r"^(?:::\s*)?(?:(?:r#)?\w+\s*::\s*)*(?:r#)?\w+\s*!");
    // A default export without a name. `export default name` only refers to a declaration.
    let unnamed = script.then(|| {
        Regex::new(r"^export\s+(default)(?:\s+(?:abstract\s+class|class|function|async|new|await)\b\s*[^\s/]|\s+[\w$.]+\s*[^\w$.;/\s]|\s*[^\w$;/\s])").expect("constant default export regex")
    });
    // A container declared inside another one, matched without the indentation.
    let nested = Regex::new(r"^(?:(?:export\s+)?(?:default\s+)?(?:declare\s+)?(?:abstract\s+)?(?:class|interface|namespace)\s+([\w$]+)|(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?(?:mod|trait)\s+(?:r#)?(\w+)|class\s+(\w+))").expect("constant nested container regex");
    let member = Regex::new(r#"^(?:(?:pub(?:\([^)]*\))?\s+)?(?:default\s+)?(?:const\s+)?(?:async\s+)?(?:(?:un)?safe\s+)?(?:extern\s+"[^"]*"\s+)?fn\s+(?:r#)?(\w+)|(?:pub(?:\([^)]*\))?\s+)?(?:export\s+)?(?:declare\s+)?(?:async\s+)?(?:function\s*\*\s*|(?:const\s+enum|const|type|struct|enum|union|function|let|var)\s+)(?:r#)?([\w$]+)|(?:async\s+)?def\s+(\w+)|(?:(?:public|private|protected|static|readonly|async|override|abstract|declare|accessor)\s+)*(?:(?:get|set)\s+)?\*?\s*(#?[\w$]+)(?:\s*[=:]|[(<?;]|!:)|(?:pub(?:\([^)]*\))?\s+)?(?:(?:un)?safe\s+)?static\s+(?:mut\s+)?(?:r#)?(\w+)\s*:)"#).expect("constant member regex");
    let first_name = |c: regex::Captures| {
        c.iter()
            .skip(1)
            .flatten()
            .next()
            .map(|m| m.as_str().to_owned())
    };
    let mut found: Vec<Decl> = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    let mut header_end = 0;
    for (index, line) in lines.iter().enumerate() {
        if index < header_end {
            continue;
        }
        // A Python declaration is never in brackets. The other lines there may have any
        // indentation, so they do not end a class.
        if places[index] == Place::Text || (python && places[index] == Place::Brackets) {
            continue;
        }
        let trimmed = line.trim_start();
        // Where the scan is unsure, a comment can look like a decorator.
        let code = match places[index] {
            Place::Unsure => trimmed,
            _ => &trimmed[after_attributes(trimmed, extension)..],
        };
        // `#name` is a private member, not a comment; `# x`, `#!` and `#[attr]` are.
        let comment = ["//", "/*", "*"].iter().any(|p| code.starts_with(p))
            || code
                .strip_prefix('#')
                .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'));
        let block = foreign.as_ref().is_some_and(|r| r.is_match(code));
        if !line.is_empty() && !line.starts_with(char::is_whitespace) {
            let named = implementation
                .captures(code)
                .or_else(|| top.captures(code))
                .or_else(|| union.as_ref()?.captures(code))
                .or_else(|| foreign.as_ref()?.captures(code))
                .and_then(first_name)
                // `export default class extends A` has no name.
                .filter(|name| {
                    !(code.starts_with("export")
                        && ["extends", "implements"].contains(&name.as_str()))
                })
                .or_else(|| unnamed.as_ref()?.captures(code).and_then(first_name));
            if let Some(name) = named {
                open.clear();
                found.push(Decl::new(index, &name, None, 0));
                if block || container.is_match(code) {
                    if extension == "rs" && places[index] != Place::Unsure && !block {
                        header_end = rust_header_end(lines, index, code) + 1;
                    }
                    open.push(Open {
                        path: if block { String::new() } else { name },
                        indent: 0,
                        members: None,
                    });
                }
            } else if !comment {
                open.clear();
            }
            continue;
        }
        if trimmed.is_empty() || comment {
            continue;
        }
        let width = indent_of(line);
        // A line at or left of a container's own indentation closes it (`}` or a dedent).
        while open
            .last()
            .is_some_and(|o| o.indent > 0 && width <= o.indent)
        {
            open.pop();
        }
        let depth = open.len();
        let Some(current) = open.last_mut() else {
            continue;
        };
        let expected = *current.members.get_or_insert(width);
        if width != expected {
            continue;
        }
        let path = current.path.clone();
        let owner = (!path.is_empty()).then_some(path.as_str());
        if block {
            found.push(Decl::new(index, "extern", owner, depth));
            open.push(Open {
                path,
                indent: width,
                members: None,
            });
            continue;
        }
        let inner = implementation
            .captures(code)
            .or_else(|| nested.captures(code))
            .and_then(first_name);
        if let Some(name) = inner {
            if extension == "rs" && places[index] != Place::Unsure {
                header_end = rust_header_end(lines, index, code) + 1;
            }
            let decl = Decl::new(index, &name, owner, depth);
            open.push(Open {
                path: qualified(&decl),
                indent: width,
                members: None,
            });
            found.push(decl);
            continue;
        }
        // Keywords are filtered only for the bare `name(`/`name:` form (group 4): an explicit
        // `fn new` or `def new` is a real member.
        let name = member.captures(code).and_then(|c| {
            let bare = c.get(4).is_some();
            first_name(c).filter(|n| {
                !bare
                    || (!NOT_MEMBERS.contains(&n.as_str())
                        && !macro_call.as_ref().is_some_and(|r| r.is_match(code)))
            })
        });
        if let Some(name) = name {
            found.push(Decl::new(index, &name, owner, depth));
        }
    }
    if ["ts", "tsx", "mts", "cts"].contains(&extension) {
        merge_overloads(lines, found)
    } else {
        found
    }
}

/// TypeScript overloads: signatures (`f(a: string): void;`) directly followed by a
/// declaration of the same name and owner fold into that implementation.
fn merge_overloads(lines: &[&str], found: Vec<Decl>) -> Vec<Decl> {
    let mut merged: Vec<Decl> = Vec::with_capacity(found.len());
    let mut pending: Vec<Decl> = Vec::new();
    for mut decl in found {
        let signature = lines[decl.line].trim_end().ends_with(';')
            && lines[decl.line].contains('(')
            && !lines[decl.line].contains('{');
        // The pending ones have the same name and owner, so one of them is enough.
        let differs = |other: &Decl| other.name != decl.name || other.owner != decl.owner;
        if pending.last().is_some_and(differs) {
            merged.append(&mut pending);
        }
        if signature {
            pending.push(decl);
            continue;
        }
        if !pending.is_empty() {
            decl.overloads = pending.drain(..).map(|d| d.line).collect();
        }
        merged.push(decl);
    }
    merged.append(&mut pending);
    merged
}

fn outline_line(lines: &[&str], decl: &Decl) -> String {
    let text = lines[decl.line];
    let overloads = match decl.overloads.len() {
        0 => String::new(),
        n => format!("  (+{n} overload{})", if n == 1 { "" } else { "s" }),
    };
    if decl.depth == 0 {
        return format!("{}: {text}{overloads}", decl.line + 1);
    }
    let shown: String = text.trim().chars().take(110).collect();
    format!(
        "{}{}: {shown}{overloads}",
        "  ".repeat(decl.depth),
        decl.line + 1
    )
}

/// A note about what the outline can leave out: members, or anything in other languages.
fn outline_note(extension: &str) -> Option<&'static str> {
    match extension {
        "go" => Some("(top level only)"),
        "java" => Some("(types only)"),
        "rs" => None,
        _ if PYTHON.contains(&extension) || MARKDOWN.contains(&extension) => None,
        _ if SCRIPTS.contains(&extension) && !MARKUP.contains(&extension) => None,
        _ => Some("(may be incomplete: no rules for this file type)"),
    }
}

fn qualified(decl: &Decl) -> String {
    match &decl.owner {
        Some(owner) => format!("{owner}.{}", decl.name),
        None => decl.name.clone(),
    }
}

/// `symbol` and an optional 1-based occurrence: `parse#2` is the second `parse`.
/// A private member such as `#count` is a name, not an occurrence.
fn split_occurrence(symbol: &str) -> (&str, Option<usize>) {
    match symbol.rsplit_once('#') {
        Some((base, n)) if !base.is_empty() && !base.ends_with('.') => match n.parse() {
            Ok(n) => (base, Some(n)),
            Err(_) => (symbol, None),
        },
        _ => (symbol, None),
    }
}

/// `symbol` with `name` for each Rust raw name `r#name` in it. `r#2` is the second `r`.
fn without_raw(symbol: &str) -> String {
    symbol
        .replace("::", ".")
        .split('.')
        .map(|name| match name.strip_prefix("r#") {
            Some(raw) if !raw.starts_with(|c: char| c.is_ascii_digit()) => raw,
            _ => name,
        })
        .collect::<Vec<_>>()
        .join(".")
}

/// Exact selectors for the first `count` of several hits: `Owner.name` where that is unique
/// among all of them, else with `#N`.
fn selectors(hits: &[(usize, &Decl)], count: usize) -> Vec<String> {
    hits.iter()
        .take(count)
        .map(|(_, decl)| {
            let name = qualified(decl);
            let same: Vec<_> = hits.iter().filter(|(_, d)| qualified(d) == name).collect();
            if same.len() == 1 {
                format!("{}: {name}", decl.line + 1)
            } else {
                let n = same
                    .iter()
                    .position(|(_, d)| d.line == decl.line)
                    .unwrap_or(0)
                    + 1;
                format!("{}: {name}#{n}", decl.line + 1)
            }
        })
        .collect()
}

/// Declarations that `symbol` names: `name` prefers top-level hits and falls back to
/// members; `Owner.name` (or `Owner::name`, or a nested `Outer.Owner.name`) selects members
/// of that owner; an owner path that matches no owner exactly may match its last parts.
fn find_symbol<'a>(declarations: &'a [Decl], symbol: &str) -> Vec<(usize, &'a Decl)> {
    let symbol = symbol.replace("::", ".");
    if let Some((owner, name)) = symbol.rsplit_once('.') {
        let member_of = |exact: bool| -> Vec<(usize, &'a Decl)> {
            declarations
                .iter()
                .enumerate()
                .filter(|(_, d)| {
                    d.name == name
                        && d.owner.as_deref().is_some_and(|o| {
                            o == owner || (!exact && o.ends_with(&format!(".{owner}")))
                        })
                })
                .collect()
        };
        let exact = member_of(true);
        if !exact.is_empty() {
            return exact;
        }
        let tail = member_of(false);
        if !tail.is_empty() {
            return tail;
        }
    }
    let named: Vec<_> = declarations
        .iter()
        .enumerate()
        .filter(|(_, d)| d.name == symbol)
        .collect();
    let top: Vec<_> = named
        .iter()
        .copied()
        .filter(|(_, d)| d.owner.is_none())
        .collect();
    if top.is_empty() {
        named
    } else {
        top
    }
}

fn numbered(lines: &[&str], start: usize, end: usize) -> String {
    lines
        .iter()
        .enumerate()
        .take(end)
        .skip(start)
        .map(|(i, text)| format!("{}: {text}", i + 1))
        .collect::<Vec<_>>()
        .join("\n")
}

const SCRIPTS: [&str; 10] = [
    "ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs", "vue", "svelte",
];
/// Scripts that can hold JSX.
const JSX: [&str; 5] = ["tsx", "jsx", "js", "mjs", "cjs"];
/// Markup around scripts.
const MARKUP: [&str; 2] = ["vue", "svelte"];
const PYTHON: [&str; 2] = ["py", "pyi"];
const MARKDOWN: [&str; 2] = ["md", "markdown"];
/// JS words that are never names and that a value follows.
const RESERVED: [&str; 10] = [
    "return",
    "typeof",
    "case",
    "delete",
    "throw",
    "new",
    "else",
    "do",
    "in",
    "instanceof",
];
/// Words that join two parts of a declaration, so it goes on before and after them.
const JOINING: [&str; 8] = [
    "as",
    "satisfies",
    "else",
    "extends",
    "implements",
    "instanceof",
    "in",
    "where",
];
/// Words that something has to follow.
const LEADING: [&str; 13] = [
    "return", "typeof", "keyof", "new", "await", "yield", "case", "delete", "throw", "do", "of",
    "readonly", "infer",
];

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"_$".contains(&byte) || !byte.is_ascii()
}

/// The word that `code` ends with, or nothing.
fn last_word(code: &[u8]) -> &[u8] {
    let length = code.iter().rev().take_while(|b| is_word(**b)).count();
    &code[code.len() - length..]
}

/// Whether `code` (without trailing spaces) ends with one of the words that join parts of a
/// declaration or that something has to follow.
fn ends_with_joining_word(code: &[u8]) -> bool {
    let last = last_word(code);
    JOINING
        .iter()
        .chain(&LEADING)
        .any(|word| word.as_bytes() == last)
}

/// Whether a value has to come next, so that `/` starts a regular expression and `<` starts
/// JSX. After `)` and `}` it could be either; there they count as operators.
fn expects_value(code: &[u8]) -> bool {
    let code = code.trim_ascii_end();
    match code {
        [] => true,
        // `x!` is a TypeScript assertion, `!x` a negation.
        [.., before, b'!'] => !is_word(*before) && !b")]".contains(before),
        [.., last] if is_word(*last) => ends_with_joining_word(code),
        [.., last] => code.ends_with(b"=>") || b"(,=:[!&|?{;".contains(last),
    }
}

/// Whether a declaration whose line ends like `code` goes on in the next line.
fn awaits_more(code: &[u8], comma_ends: bool) -> bool {
    let code = code.trim_ascii_end();
    match code {
        [] => true,
        [.., b','] => !comma_ends,
        [.., last] if is_word(*last) => ends_with_joining_word(code),
        [.., last] => {
            code.ends_with(b"=>") || code.ends_with(b"->") || b"+-*/%^&|=<?:.".contains(last)
        }
    }
}

/// Whether a line that starts like `rest` continues the declaration above it. After a JS/TS
/// `=`, brackets and template literals do, too (there is no semicolon in between).
fn continues(rest: &[u8], assigned: bool) -> bool {
    let word = &rest[..rest.iter().take_while(|b| is_word(**b)).count()];
    if !word.is_empty() {
        return JOINING.iter().any(|joining| joining.as_bytes() == word);
    }
    match rest[0] {
        b';' => rest.trim_ascii_end() == b";",
        b'!' => rest.starts_with(b"!="),
        b'<' => !rest.starts_with(b"</"),
        b'(' | b'[' | b'`' => assigned,
        first => b"|&.?:={,>+-*/%^".contains(&first),
    }
}

/// Length of the regular expression that starts here, if this line ends it.
fn regex_length(rest: &[u8]) -> Option<usize> {
    // In a class such as `[/]`, a slash does not end it.
    let mut class = false;
    let mut at = 1;
    while let Some(&byte) = rest.get(at) {
        match byte {
            b'\\' => at += 1,
            b'[' => class = true,
            b']' => class = false,
            b'/' if !class => return Some(at + 1),
            _ => {}
        }
        at += 1;
    }
    None
}

/// Length of the Rust character literal that starts here, or 1 for the `'` of a lifetime.
fn rust_char(rest: &str) -> usize {
    let mut chars = rest[1..].chars();
    match chars.next() {
        Some('\\') => rest
            .get(3..)
            .and_then(|text| text.find('\''))
            .map_or(1, |end| end + 4),
        Some(c) if chars.next() == Some('\'') => c.len_utf8() + 2,
        _ => 1,
    }
}

/// How many `#` follow the first byte, as around a Rust raw string.
fn hashes(rest: &[u8]) -> usize {
    rest.iter().skip(1).take_while(|b| **b == b'#').count()
}

/// Whether `<` starts the type parameters of an arrow function in a JSX file, where they
/// have to look like `<T,` or `<T extends U`.
fn type_parameters(rest: &[u8]) -> bool {
    let after = &rest[1..];
    let name = after.iter().take_while(|b| is_word(**b)).count();
    name > 0 && (after[name..].starts_with(b",") || after[name..].starts_with(b" extends "))
}

/// How a string goes on after the end of a line.
#[derive(Clone, Copy, PartialEq)]
enum Wraps {
    Never,
    /// After a `\` at the end of the line.
    Escaped,
    Always,
}

/// What ends a string, and how.
#[derive(Clone, Copy)]
struct Quoted {
    quote: u8,
    /// How many quotes end it, and how many `#` follow them (around a Rust raw string).
    quotes: usize,
    hashes: usize,
    /// Whether a `\` makes the next character part of the string.
    escapes: bool,
    wraps: Wraps,
}

impl Quoted {
    fn ends(&self, rest: &[u8]) -> bool {
        let length = self.quotes + self.hashes;
        rest.get(..self.quotes)
            .is_some_and(|quotes| quotes.iter().all(|b| *b == self.quote))
            && rest
                .get(self.quotes..length)
                .is_some_and(|hashes| hashes.iter().all(|b| *b == b'#'))
    }

    /// Where the string ends, if this line ends it. `at` is inside the string. Otherwise,
    /// whether it goes on in the next line.
    fn end(&self, bytes: &[u8], mut at: usize) -> std::result::Result<usize, bool> {
        while at < bytes.len() {
            if self.escapes && bytes[at] == b'\\' {
                at += 2;
            } else if self.ends(&bytes[at..]) {
                return Ok(at + self.quotes + self.hashes);
            } else {
                at += 1;
            }
        }
        // Past the end, the last `\` escaped the line break.
        Err(match self.wraps {
            Wraps::Never => false,
            Wraps::Escaped => at > bytes.len(),
            Wraps::Always => true,
        })
    }
}

/// What a line starts in. A template literal, a string or a comment is text.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Code,
    /// Also after a `\` at the end of a Python line.
    Brackets,
    Text,
    /// Any of them. It counts as code.
    Unsure,
}

/// A scan that tells code from strings and comments, line by line. Every byte is read a
/// limited number of times.
#[derive(Default)]
struct Scan<'a> {
    extension: &'a str,
    rust: bool,
    script: bool,
    python: bool,
    /// Whether `//` after a `:` can be a URL in the text of a JSX element.
    urls: bool,
    /// Unclosed `(`, `[` and `{`, with "`" for a template literal and `$` for its `${`.
    open: Vec<u8>,
    /// Unclosed block comments; only Rust nests them.
    comments: usize,
    /// The unclosed string that goes on in the next line.
    string: Option<Quoted>,
    /// Whether the last line of Python code ended with a `\`.
    continued: bool,
    /// The code so far, without comments and the inside of strings.
    code: Vec<u8>,
    /// Quotes, and `/` for regular expressions, that nothing closes in this line.
    unclosed: Vec<u8>,
}

impl<'a> Scan<'a> {
    fn new(extension: &'a str) -> Self {
        Self {
            extension,
            rust: extension == "rs",
            script: SCRIPTS.contains(&extension),
            python: PYTHON.contains(&extension),
            ..Default::default()
        }
    }

    fn place(&self) -> Place {
        if self.comments > 0 || self.string.is_some() || self.open.last() == Some(&b'`') {
            Place::Text
        } else if self.open.is_empty() && !self.continued {
            Place::Code
        } else {
            Place::Brackets
        }
    }

    /// Where the scan of a new line starts, after a string that ends in it. `None` if a
    /// string neither ends in this line nor can go on after it.
    fn begin(&mut self, bytes: &[u8]) -> Option<usize> {
        self.unclosed.clear();
        self.continued = false;
        let Some(string) = self.string else {
            return Some(0);
        };
        match string.end(bytes, 0) {
            Ok(end) => {
                self.string = None;
                Some(end)
            }
            Err(goes_on) => goes_on.then_some(bytes.len()),
        }
    }

    /// One space in `code`, however many there are.
    fn space(&mut self) {
        if self.code.last() != Some(&b' ') {
            self.code.push(b' ');
        }
    }

    /// The next code of this line, from `at` on, after spaces, comments and the text of
    /// template literals.
    fn next_code(&mut self, bytes: &[u8], mut at: usize) -> Option<usize> {
        while let Some(&byte) = bytes.get(at) {
            let rest = &bytes[at..];
            if self.comments > 0 {
                if rest.starts_with(b"*/") {
                    self.comments -= 1;
                    at += 2;
                } else if self.rust && rest.starts_with(b"/*") {
                    self.comments += 1;
                    at += 2;
                } else {
                    at += 1;
                }
            } else if self.open.last() == Some(&b'`') {
                at += 1;
                if byte == b'\\' {
                    at += 1;
                } else if byte == b'`' {
                    self.open.pop();
                    self.code.push(b'"');
                } else if rest.starts_with(b"${") {
                    self.open.push(b'$');
                    self.code.push(b'{');
                    at += 1;
                }
            } else if byte.is_ascii_whitespace() {
                self.space();
                at += 1;
            } else if self.python {
                return (byte != b'#').then_some(at);
            } else if rest.starts_with(b"/*") {
                self.comments = 1;
                at += 2;
            } else if rest.starts_with(b"//") && !(self.urls && self.code.last() == Some(&b':')) {
                return None;
            } else {
                return Some(at);
            }
        }
        None
    }

    /// The string that starts at `rest`, with the length of its opening quotes.
    fn opening(&self, rest: &[u8]) -> Option<(Quoted, usize)> {
        let quote = rest[0];
        if !b"\"'`r".contains(&quote) {
            return None;
        }
        let triple = rest.starts_with(&[quote; 3]);
        let one = Quoted {
            quote,
            quotes: 1,
            hashes: 0,
            escapes: true,
            wraps: Wraps::Never,
        };
        let long = Quoted {
            wraps: Wraps::Always,
            ..one
        };
        match (self.extension, quote) {
            ("rs", b'"') => Some((long, 1)),
            ("rs", b'r') if rest.get(hashes(rest) + 1) == Some(&b'"') => {
                let raw = Quoted {
                    quote: b'"',
                    hashes: hashes(rest),
                    escapes: false,
                    ..long
                };
                Some((raw, hashes(rest) + 2))
            }
            ("rs", _) | (_, b'r') => None,
            ("go", b'`') => Some((
                Quoted {
                    escapes: false,
                    ..long
                },
                1,
            )),
            (_, b'`') => None,
            ("java", b'"') | ("py" | "pyi", _) if triple => Some((Quoted { quotes: 3, ..long }, 3)),
            _ if self.script || self.python => Some((
                Quoted {
                    wraps: Wraps::Escaped,
                    ..one
                },
                1,
            )),
            _ => Some((one, 1)),
        }
    }

    /// The length of the string that starts at `rest`, in this line. `None` if there is no
    /// string, or if nothing ends it.
    fn string(&mut self, rest: &[u8]) -> Option<usize> {
        let (string, start) = self.opening(rest)?;
        if self.unclosed.contains(&string.quote) {
            return None;
        }
        match string.end(rest, start) {
            Ok(length) => Some(length),
            Err(true) => {
                self.string = Some(string);
                Some(rest.len())
            }
            Err(false) => {
                self.unclosed.push(string.quote);
                None
            }
        }
    }

    /// The length of the regular expression that starts at `rest`, if this line ends it.
    fn regex(&mut self, rest: &[u8]) -> Option<usize> {
        if self.unclosed.contains(&b'/') {
            return None;
        }
        let length = regex_length(rest);
        if length.is_none() {
            self.unclosed.push(b'/');
        }
        length
    }

    /// Reads the code at `at` and returns its length, or `None` if brackets or quotes do not
    /// fit together. `block_end` has its own version, which allows for JSX.
    fn token(&mut self, line: &str, at: usize) -> Option<usize> {
        let rest = &line.as_bytes()[at..];
        let byte = rest[0];
        let mut length = 1;
        match byte {
            b'(' | b'[' | b'{' => self.open.push(byte),
            b'`' if self.script => self.open.push(byte),
            b')' | b']' | b'}' => match (self.open.pop(), byte) {
                (Some(b'('), b')') | (Some(b'['), b']') | (Some(b'{' | b'$'), b'}') => {}
                _ => return None,
            },
            b'\\' if self.python => self.continued = rest.len() == 1,
            b'\'' if self.rust => length = rust_char(&line[at..]),
            b'/' if self.script && value_next(&self.code) == Some(true) => {
                length = self.regex(rest)?;
            }
            _ => match self.string(rest) {
                Some(found) => length = found,
                None if b"\"'`".contains(&byte) => return None,
                None => {}
            },
        }
        self.code.push(if length > 1 { b'"' } else { byte });
        Some(length)
    }

    /// Whether `byte`, the next code, still belongs to the Rust attributes (`#[…]`), or the
    /// decorators or annotations (`@name(…)`), that the code so far consists of.
    fn in_attributes(&self, byte: u8) -> bool {
        let before = self.code.last().copied().unwrap_or(b' ');
        match byte {
            _ if !self.open.is_empty() => true,
            b'#' => self.rust,
            b'[' => self.rust && before == b'#',
            _ if self.rust => false,
            b'@' => true,
            b'(' => is_word(before) || b")@".contains(&before),
            b'.' => is_word(before) || before == b')',
            _ => is_word(byte) && (is_word(before) || b"@.".contains(&before)),
        }
    }
}

/// Whether a value has to come next (`Some(true)`) or cannot come next (`Some(false)`) in
/// JS/TS, where that is certain. It is not after `)` and `}`, for example.
fn value_next(code: &[u8]) -> Option<bool> {
    let mut code = code.trim_ascii_end();
    // `!x` is a negation and `x!` an assertion, so what is before them decides.
    while let [before @ .., b'!'] = code {
        code = before.trim_ascii_end();
    }
    let word = last_word(code);
    match code.last() {
        None => Some(true),
        Some(b'>') if code.ends_with(b"=>") => Some(true),
        Some(last) if b"(,=:[&|?{;".contains(last) => Some(true),
        Some(b']' | b'"') => Some(false),
        _ if word.is_empty() => None,
        _ if RESERVED.iter().any(|reserved| reserved.as_bytes() == word) => {
            // `x.in` and `#in` are names.
            let before = code[..code.len() - word.len()].trim_ascii_end().last();
            (!matches!(before, Some(b'.' | b'#'))).then_some(true)
        }
        _ if ends_with_joining_word(code) || word == b"default" || word == b"void" => None,
        _ => Some(false),
    }
}

/// Whether the `/` at `rest` could be a division or start a regular expression, and the
/// brackets, quotes and comments after it depend on which one it is.
fn unclear_slash(rest: &[u8]) -> bool {
    // So that a huge line is not read again for every `/`.
    const LONGEST: usize = 1000;
    let special = |byte: &u8| b"/()[]{}\"'`".contains(byte);
    let mut class = false;
    let mut groups = 0usize;
    let mut differs = false;
    let mut at = 1;
    while at < LONGEST {
        let Some(byte) = rest.get(at) else {
            return false;
        };
        match byte {
            b'\\' => {
                at += 1;
                differs |= rest.get(at).is_some_and(special);
            }
            b']' if class => class = false,
            _ if class => differs |= special(byte),
            b'[' => class = true,
            // Nobody divides or multiplies a regular expression, so this is a comment.
            b'/' if matches!(rest.get(at + 1), Some(b'/' | b'*')) => return false,
            b'/' => return differs && groups == 0,
            b'(' => groups += 1,
            // Not a valid regular expression.
            b')' if groups == 0 => return false,
            b')' => groups -= 1,
            _ => differs |= special(byte),
        }
        at += 1;
    }
    true
}

/// Whether the `<` at `rest` could start a JSX tag. In a JSX file, type parameters have to
/// look like something else.
fn may_open_tag(rest: &[u8]) -> bool {
    rest.get(1).is_some_and(|b| is_word(*b) || *b == b'>') && !type_parameters(rest)
}

/// The name of a JSX tag at the start of `rest`. It is empty for `<>` and `</>`.
fn tag_name(rest: &[u8]) -> &[u8] {
    let length = rest
        .iter()
        .take_while(|b| is_word(**b) || b".-:".contains(b))
        .count();
    &rest[..length]
}

/// Where the JSX element ends that starts at `at` in line `first`: the line, and the byte
/// after it. `None` if its tags, brackets and quotes do not fit together: then it can be
/// something else, such as type parameters.
fn element(lines: &[&str], first: usize, at: usize, extension: &str) -> Option<(usize, usize)> {
    let mut scan = Scan::new(extension);
    // The names of the open elements. In `scan.open`, `<` is an opening tag, and `>` is what
    // follows it: text, which has no quotes or comments, and other elements.
    let mut names: Vec<&[u8]> = Vec::new();
    for (i, line) in lines.iter().enumerate().skip(first) {
        let bytes = line.as_bytes();
        let mut at = if i == first { at } else { scan.begin(bytes)? };
        loop {
            let next = if scan.open.last() == Some(&b'>') {
                let text = bytes[at..].iter().take_while(|b| !b"<>{}".contains(b));
                Some(at + text.count()).filter(|next| *next < bytes.len())
            } else {
                scan.next_code(bytes, at)
            };
            let Some(next) = next else {
                break;
            };
            at = next;
            let rest = &bytes[at..];
            let inside = scan.open.last().copied();
            let opens = rest[0] == b'<'
                && match inside {
                    None | Some(b'>') => !rest.starts_with(b"</"),
                    Some(b'<') => false,
                    Some(_) => may_open_tag(rest) && value_next(&scan.code)?,
                };
            if opens {
                let name = tag_name(&rest[1..]);
                if name.is_empty() && rest.get(1) != Some(&b'>') {
                    return None;
                }
                names.push(name);
                scan.open.push(b'<');
                at += 1 + name.len();
                continue;
            }
            let mut closes = false;
            at += match (inside, rest[0]) {
                (Some(b'<' | b'>'), b'{') => scan.token(line, at)?,
                (Some(b'>'), b'<') => {
                    let name = tag_name(&rest[2..]);
                    let after = rest[2 + name.len()..].trim_ascii_start();
                    if names.last() != Some(&name) || !after.starts_with(b">") {
                        return None;
                    }
                    closes = true;
                    rest.len() - after.len() + 1
                }
                (Some(b'<'), b'/') if rest.starts_with(b"/>") => {
                    closes = true;
                    2
                }
                (Some(b'<'), b'>') => {
                    scan.open.pop();
                    scan.open.push(b'>');
                    1
                }
                // A quoted value has no escapes and can go on in the next line.
                (Some(b'<'), quote @ (b'"' | b'\'')) => {
                    let value = Quoted {
                        quote,
                        quotes: 1,
                        hashes: 0,
                        escapes: false,
                        wraps: Wraps::Always,
                    };
                    value.end(rest, 1).unwrap_or_else(|_| {
                        scan.string = Some(value);
                        rest.len()
                    })
                }
                (Some(b'<'), byte) if is_word(byte) || b"-:=.".contains(&byte) => 1,
                (None | Some(b'<' | b'>'), _) => return None,
                (_, b'/') if value_next(&scan.code).is_none() && unclear_slash(rest) => {
                    return None;
                }
                _ => scan.token(line, at)?,
            };
            if closes {
                names.pop();
                scan.open.pop();
                // In code, an element is a value.
                scan.code.push(b'"');
                if scan.open.is_empty() {
                    return Some((i, at));
                }
            }
        }
        scan.space();
    }
    None
}

/// What each line starts in, for the languages whose strings and comments are certain.
/// This hides declarations, so it must not guess. It is unsure about every line after the
/// first unclear place (JSX whose end `element` does not find, or a `/` as in
/// `unclear_slash`). If brackets or quotes do not fit together, or one is still open at the
/// end, it is also unsure about all lines before, except those up to the first JSX.
fn places(lines: &[&str], extension: &str) -> Vec<Place> {
    let mut scan = Scan::new(extension);
    let known = scan.script || scan.python || ["rs", "go", "java"].contains(&extension);
    if !known || MARKUP.contains(&extension) {
        return vec![Place::Unsure; lines.len()];
    }
    let jsx = JSX.contains(&extension);
    let mut fits = true;
    let mut found = Vec::with_capacity(lines.len());
    // How many lines are certain even if something does not fit together.
    let mut certain = 0;
    // Where an element ends that started in an earlier line.
    let mut skipped: Option<(usize, usize)> = None;
    'lines: for (i, line) in lines.iter().enumerate() {
        let bytes = line.as_bytes();
        let mut at = match skipped {
            Some((last, _)) if i < last => {
                found.push(Place::Text);
                continue;
            }
            Some((_, after)) => {
                found.push(Place::Text);
                skipped = None;
                after
            }
            None => {
                found.push(scan.place());
                match scan.begin(bytes) {
                    Some(start) => start,
                    None => {
                        fits = false;
                        break;
                    }
                }
            }
        };
        while let Some(next) = scan.next_code(bytes, at) {
            let rest = &bytes[next..];
            let value = match rest[0] {
                b'/' if scan.script => value_next(&scan.code),
                b'<' if jsx && may_open_tag(rest) => value_next(&scan.code),
                _ => Some(false),
            };
            if rest[0] == b'<' && value == Some(true) {
                if let Some((last, after)) = element(lines, i, next, extension) {
                    if certain == 0 {
                        certain = i + 1;
                    }
                    scan.code.push(b'"');
                    if last > i {
                        skipped = Some((last, after));
                        break;
                    }
                    at = after;
                    continue;
                }
            }
            let unclear = match rest[0] {
                b'<' => value != Some(false),
                _ => value.is_none() && unclear_slash(rest),
            };
            if unclear {
                certain = found.len();
                fits = false;
                break 'lines;
            }
            let Some(length) = scan.token(line, next) else {
                fits = false;
                break 'lines;
            };
            at = next + length;
        }
        scan.space();
    }
    if !fits || scan.place() != Place::Code {
        found.truncate(certain);
        found.resize(lines.len(), Place::Unsure);
    }
    found
}

/// Where the declaration after the Rust attributes or the JS/TS decorators at the start of
/// `text` starts. It is 0 if there are none, if nothing follows them, or if their end is
/// not certain.
fn after_attributes(text: &str, extension: &str) -> usize {
    let mark = if extension == "rs" { "#[" } else { "@" };
    let mut scan = Scan::new(extension);
    if !(scan.rust || scan.script) || !text.starts_with(mark) {
        return 0;
    }
    let mut at = 0;
    while let Some(next) = scan.next_code(text.as_bytes(), at) {
        if !scan.in_attributes(text.as_bytes()[next]) {
            return next;
        }
        match scan.token(text, next) {
            Some(length) => at = next + length,
            None => return 0,
        }
    }
    0
}

/// Whether `block` holds nothing but Rust attributes (`#[…]`), or decorators or annotations
/// (`@name(…)`), and comments. `@name() other` holds more: the start of a declaration.
fn only_attributes(block: &[&str], extension: &str) -> bool {
    let mut scan = Scan::new(extension);
    for line in block {
        let bytes = line.as_bytes();
        let Some(mut at) = scan.begin(bytes) else {
            return false;
        };
        while let Some(next) = scan.next_code(bytes, at) {
            let fits = scan.in_attributes(bytes[next]);
            match scan.token(line, next) {
                Some(length) if fits => at = next + length,
                _ => return false,
            }
        }
        scan.space();
    }
    scan.place() == Place::Code
}

/// The first line of the attributes or decorators that end right before line `end` and are
/// indented by `own`. Their other lines are indented further or start with a closing bracket.
fn attributes_above(
    lines: &[&str],
    floor: usize,
    end: usize,
    own: usize,
    extension: &str,
) -> Option<usize> {
    let mark = if extension == "rs" { "#[" } else { "@" };
    for at in (floor..end).rev() {
        let text = lines[at].trim_start();
        let width = indent_of(lines[at]);
        if width == own && text.starts_with(mark) {
            return only_attributes(&lines[at..end], extension).then_some(at);
        }
        if text.is_empty() || (width <= own && !text.starts_with([')', ']', '}'])) {
            return None;
        }
    }
    None
}

/// The first line of the block comment that line `last` ends, if it starts with `opening`
/// and its lines hold nothing else.
fn comment_above(
    lines: &[&str],
    places: &[Place],
    floor: usize,
    last: usize,
    opening: &str,
) -> Option<usize> {
    let text = lines[last].trim_end();
    if text.find("*/")? + 2 != text.len() {
        return None;
    }
    for at in (floor..=last).rev() {
        let text = lines[at].trim_start();
        if at < last && text.contains("*/") {
            return None;
        }
        if places[at] != Place::Text {
            if text.starts_with(opening) {
                return Some(at);
            }
            // Where the scan was unsure, only lines such as ` * text` are certain.
            if !text.starts_with('*') {
                return None;
            }
        }
    }
    None
}

/// The first line of the declaration at `start` with the doc comments, attributes and
/// decorators directly above it, but not above `floor`. Other line comments only belong to
/// it when one of those is above them. A blank line or other code ends the search.
fn first_line(
    lines: &[&str],
    places: &[Place],
    floor: usize,
    start: usize,
    extension: &str,
) -> usize {
    let python = PYTHON.contains(&extension);
    if !python && !SCRIPTS.contains(&extension) && !["rs", "go", "java"].contains(&extension) {
        return start;
    }
    let own = indent_of(lines[start]);
    let mut first = start;
    let mut at = start;
    while at > floor {
        let text = lines[at - 1].trim();
        let comment = text.starts_with(if python { "#" } else { "//" });
        if comment && places[at - 1] != Place::Text {
            let doc = match extension {
                "go" => true,
                // The docs of what the line is in.
                "rs" if text.starts_with("//!") => break,
                "rs" => text.starts_with("///") && !text.starts_with("////"),
                _ => false,
            };
            at -= 1;
            if doc {
                first = at;
            }
            continue;
        }
        let above = if text.ends_with("*/") {
            let opening = if extension == "go" { "/*" } else { "/**" };
            comment_above(lines, places, floor, at - 1, opening)
        } else {
            attributes_above(lines, floor, at, own, extension)
        };
        let Some(found) = above else {
            break;
        };
        at = found;
        first = found;
    }
    first
}

/// Whether a line is a JS/TS default export of a value, which ends like a value after `=`.
fn exports_value(line: &str) -> bool {
    let Some(value) = line.strip_prefix("export default ") else {
        return false;
    };
    let value = value.trim_start();
    let name = value.bytes().take_while(|b| is_word(*b)).count();
    let (name, rest) = value.split_at(name);
    !["abstract", "class", "enum", "function", "interface"].contains(&name)
        && !(name == "async" && rest.trim_start().starts_with("function"))
}

/// Whether the `<` or `<<` that has a `<` at `at` is between spaces.
fn between_spaces(bytes: &[u8], at: usize) -> bool {
    let before = bytes[..at].strip_suffix(b"<").unwrap_or(&bytes[..at]);
    let after = bytes[at + 1..]
        .strip_prefix(b"<")
        .unwrap_or(&bytes[at + 1..]);
    [before.last(), after.first()]
        .iter()
        .all(|byte| byte.is_none_or(|b| b.is_ascii_whitespace()))
}

/// How many times `block_end` may look for the end of a JSX element in vain.
const ELEMENT_TRIES: usize = 8;

/// The line after the declaration that starts at `start`, in a language with braces. `limit`
/// is the next declaration at the same level. The scan goes past it only inside brackets or
/// text, and it is also the answer when the brackets do not fit together, or when it is
/// unclear whether a `/` with brackets or quotes after it is a division. It skips JSX
/// elements. One whose end `element` does not find counts as code.
///
/// A declaration ends at a `;` outside brackets. It also ends after a line that closes its
/// block (in JS/TS, or that completes its `=`; in Go, after any line outside brackets),
/// unless that line or the next one shows that it goes on.
fn block_end(lines: &[&str], start: usize, limit: usize, member: bool, extension: &str) -> usize {
    let go = extension == "go";
    let jsx = JSX.contains(&extension);
    let mut scan = Scan::new(extension);
    scan.urls = jsx;
    // Outside brackets: unclosed `<`, whether a block was closed, whether there was a JS/TS
    // `=`, and whether there is JSX without a certain end, whose text can look like anything.
    let mut angles = 0usize;
    let mut block = go;
    let mut assigned = scan.script && exports_value(lines[start]);
    let mut markup = false;
    // How many elements may fail, so that a huge file is not read again for every `<`.
    let mut tries = ELEMENT_TRIES;
    // Where an element ends that started in an earlier line.
    let mut skipped: Option<(usize, usize)> = None;
    // Where the declaration ends, unless the next code continues it.
    let mut end: Option<usize> = None;
    for (i, line) in lines.iter().enumerate().skip(start) {
        let bytes = line.as_bytes();
        let mut at = match skipped {
            Some((last, _)) if i < last => continue,
            Some((_, after)) => {
                skipped = None;
                scan.unclosed.clear();
                after
            }
            None if i >= limit && scan.place() == Place::Code => return end.unwrap_or(i),
            None => match scan.begin(bytes) {
                Some(start) => start,
                None => return limit,
            },
        };
        while let Some(next) = scan.next_code(bytes, at) {
            at = next;
            let rest = &bytes[at..];
            let byte = rest[0];
            if let Some(found) = end {
                // A Rust item never starts with `for`, but the rest of an `impl` can.
                if !continues(rest, assigned) && !(scan.rust && rest.starts_with(b"for ")) {
                    return found;
                }
                end = None;
            }
            if jsx && byte == b'<' && tries > 0 && may_open_tag(rest) && expects_value(&scan.code) {
                if let Some((last, after)) = element(lines, i, at, extension) {
                    scan.code.push(b'"');
                    if last > i {
                        skipped = Some((last, after));
                        break;
                    }
                    at = after;
                    continue;
                }
                tries -= 1;
            }
            let outside = scan.open.is_empty();
            let mut length = 1;
            match byte {
                b'\'' if scan.rust => length = rust_char(&line[at..]),
                // JSX text may hold apostrophes: one in a word, or without a second one on
                // the line, starts no string.
                b'\''
                    if scan.script
                        && scan.code.last().is_some_and(|b| is_word(*b))
                        && !ends_with_joining_word(&scan.code) => {}
                b'`' if !scan.rust && !go => scan.open.push(byte),
                b'/' if scan.script && expects_value(&scan.code) => {
                    length = scan.regex(rest).unwrap_or(1);
                }
                // After `)` or `}`, a `/` without a space is unclear, unless it can be in the
                // text of JSX that counts as code.
                b'/' if scan.script
                    && rest.get(1).is_some_and(|b| !b.is_ascii_whitespace())
                    && match scan.code.trim_ascii_end().last() {
                        Some(b')') => true,
                        Some(b'}') => tries == ELEMENT_TRIES,
                        _ => false,
                    }
                    && unclear_slash(rest) =>
                {
                    return limit;
                }
                b'(' | b'[' | b'{' => scan.open.push(byte),
                b')' | b']' | b'}' => match (scan.open.pop(), byte) {
                    (Some(b'('), b')') | (Some(b'['), b']') => {}
                    (Some(b'{'), b'}') => block |= scan.open.is_empty(),
                    (Some(b'$'), b'}') => {
                        // Back in the template literal.
                        at += 1;
                        continue;
                    }
                    // The end of what the member is in.
                    (None, _)
                        if member
                            && line[..at].trim().is_empty()
                            && indent_of(line) < indent_of(lines[start]) =>
                    {
                        return i.max(start + 1);
                    }
                    _ => return limit,
                },
                b';' if outside && !markup => return i + 1,
                // Go has no `<` around type parameters. In a JS/TS value, one between spaces
                // compares or shifts.
                b'<' if outside
                    && !go
                    && rest.get(1) != Some(&b'=')
                    && !(assigned && between_spaces(bytes, at)) =>
                {
                    if jsx && expects_value(&scan.code) && !type_parameters(rest) {
                        markup = true;
                    }
                    angles += 1;
                }
                b'>' if outside
                    && rest.get(1) != Some(&b'=')
                    && !matches!(scan.code.last(), Some(b'=' | b'-')) =>
                {
                    angles = angles.saturating_sub(1);
                }
                b'=' if outside
                    && scan.script
                    && angles == 0
                    && !matches!(rest.get(1), Some(b'=' | b'>'))
                    && !matches!(scan.code.last(), Some(b'=' | b'!' | b'<' | b'>')) =>
                {
                    assigned = true;
                }
                _ => length = scan.string(rest).unwrap_or(1),
            }
            // A regular expression is a value, not a division.
            scan.code.push(if length > 1 { b'"' } else { byte });
            at += length;
        }
        if skipped.is_some() {
            continue;
        }
        if end.is_none()
            && scan.place() == Place::Code
            && (block || assigned)
            && angles == 0
            && !markup
            && !awaits_more(&scan.code, member && !assigned && !go)
            // In Go, a comparison can go on after its `>`.
            && !(go && scan.code.trim_ascii_end().ends_with(b">"))
        {
            end = Some(i + 1);
        }
        scan.space();
    }
    if scan.place() == Place::Code {
        end.unwrap_or(lines.len())
    } else {
        limit
    }
}

/// The first line of a declaration, with what belongs to it above.
fn top(
    lines: &[&str],
    places: &[Place],
    declarations: &[Decl],
    index: usize,
    extension: &str,
) -> usize {
    let decl = &declarations[index];
    let first = decl.overloads.first().copied().unwrap_or(decl.start);
    // Nothing up to the line of the previous declaration can belong to this one.
    let floor = index
        .checked_sub(1)
        .map_or(0, |before| declarations[before].line + 1);
    first_line(lines, places, floor, first, extension)
}

/// The first line of a declaration, with what belongs to it above, and the line after it.
fn block(
    lines: &[&str],
    places: &[Place],
    declarations: &[Decl],
    index: usize,
    extension: &str,
) -> (usize, usize) {
    let decl = &declarations[index];
    let start = decl.start;
    let after = index + 1;
    let mut end;
    let mut first = start;
    if MARKDOWN.contains(&extension) {
        let level = |line: usize| lines[line].chars().take_while(|&c| c == '#').count();
        end = declarations[after..]
            .iter()
            .find(|d| level(d.line) <= level(start))
            .map_or(lines.len(), |d| d.line);
    } else {
        // Regex-based outline boundaries, with indentation or a scan of the brackets to
        // avoid swallowing statements between this declaration and the next one. Two
        // declarations can be in the same line.
        let limit = declarations[after..]
            .iter()
            .position(|d| d.depth <= decl.depth)
            .map_or(lines.len(), |skipped| {
                top(lines, places, declarations, after + skipped, extension)
            })
            .max(decl.line + 1);
        if PYTHON.contains(&extension) {
            let own = if decl.depth == 0 {
                0
            } else {
                indent_of(lines[start])
            };
            let outside = |i: usize| {
                [Place::Code, Place::Unsure].contains(&places[i]) && indent_of(lines[i]) <= own
            };
            end = (start + 1..limit)
                .find(|&i| {
                    let text = lines[i].trim_start();
                    // A closing bracket belongs to the code above it.
                    outside(i) && !text.is_empty() && !text.starts_with(['#', ')', ']', '}'])
                })
                .unwrap_or(limit);
            // Comments right above the code that ends the block belong to that code.
            while end > start + 1
                && (lines[end - 1].trim().is_empty()
                    || (outside(end - 1) && lines[end - 1].trim_start().starts_with('#')))
            {
                end -= 1;
            }
        } else {
            end = block_end(lines, start, limit, decl.depth > 0, extension);
        }
        first = top(lines, places, declarations, index, extension);
    }
    while end > start + 1 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    (first, end)
}

const AROUND_MATCHES: usize = 5;

/// The text around each occurrence of `needle`: for minified files, where one line holds
/// the whole program and line ranges are useless.
pub fn around(path: &Path, needle: &str, chars: usize) -> Result<String> {
    if needle.is_empty() {
        return Err(input("--around needs text to find"));
    }
    let doc = Document::load(path)?;
    let text = &doc.text;
    let starts: Vec<usize> = text.match_indices(needle).map(|(at, _)| at).collect();
    if starts.is_empty() {
        return Err(input(format!("{needle:?} not found")));
    }
    let mut parts = Vec::new();
    for (number, &at) in starts.iter().take(AROUND_MATCHES).enumerate() {
        let line = text[..at].matches('\n').count() + 1;
        let column = text[text[..at].rfind('\n').map_or(0, |n| n + 1)..at]
            .chars()
            .count()
            + 1;
        let before: String = {
            let mut taken: Vec<char> = text[..at].chars().rev().take(chars).collect();
            taken.reverse();
            taken.into_iter().collect()
        };
        let after: String = text[at + needle.len()..].chars().take(chars).collect();
        let head = if before.len() < at { "…" } else { "" };
        let tail = if at + needle.len() + after.len() < text.len() {
            "…"
        } else {
            ""
        };
        parts.push(format!(
            "match {}/{} at line {line}, column {column}:\n{head}{before}{needle}{after}{tail}",
            number + 1,
            starts.len()
        ));
    }
    if starts.len() > AROUND_MATCHES {
        parts.push(format!(
            "… {} more matches; use a longer --around text",
            starts.len() - AROUND_MATCHES
        ));
    }
    Ok(parts.join("\n\n"))
}

pub fn read(
    path: &Path,
    range: Option<&str>,
    tag: bool,
    symbol: Option<&str>,
    outline: bool,
    opts: &Opts,
) -> Result<Body> {
    let doc = Document::load(path)?;
    let lines: Vec<_> = doc.text.lines().collect();
    if let Some(range) = range {
        let (start, end) = range.split_once([':', '-', ',']).ok_or_else(|| {
            input("--lines expects A:B, e.g. --lines 120:180 (inclusive, 1-based)")
        })?;
        let start: usize = start.parse().map_err(|_| input("invalid range start"))?;
        let end: usize = end.parse().map_err(|_| input("invalid range end"))?;
        if start == 0 || end < start {
            return Err(input("line range must satisfy 1 <= A <= B"));
        }
        let mut output = numbered(&lines, start - 1, end);
        if tag {
            let value = crate::files::line_tag(&doc, start, end).ok_or_else(|| {
                input(format!(
                    "lines {start}:{end} outside the file's {} lines",
                    lines.len()
                ))
            })?;
            output = format!("tag: {value}\n{output}");
        }
        return Ok(Body::text(output));
    }
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let extension = extension.as_str();
    if symbol.is_none() && !outline {
        // Only the views below need the declarations.
        if opts.all {
            return Ok(Body::text(doc.text));
        }
        // An explicit --page reads the whole file, numbered, page by page.
        if opts.page.is_some() {
            return Ok(Body::text(numbered(&lines, 0, lines.len())));
        }
        if doc.text.chars().count() <= opts.budget {
            return Ok(Body::text(doc.text));
        }
    }
    let places = places(&lines, extension);
    let declarations = declarations(&lines, &places, extension);
    if let Some(symbol) = symbol {
        let plain = match extension {
            "rs" => without_raw(symbol),
            _ => symbol.to_owned(),
        };
        // A literal name first (a heading such as `Issue #2`), then `name#N`.
        let direct = find_symbol(&declarations, &plain);
        let (base, occurrence) = if direct.is_empty() {
            split_occurrence(&plain)
        } else {
            (plain.as_str(), None)
        };
        let mut hits = if occurrence.is_some() {
            find_symbol(&declarations, base)
        } else {
            direct
        };
        if let Some(n) = occurrence {
            if n == 0 || n > hits.len() {
                return Err(input(format!(
                    "{}: {base:?} has {} declarations, so #{n} does not exist",
                    crate::files::display(path),
                    hits.len()
                )));
            }
            hits = vec![hits[n - 1]];
        }
        if hits.len() != 1 {
            let mut message = format!(
                "{}: symbol {symbol:?} matched {} declarations",
                crate::files::display(path),
                hits.len()
            );
            if hits.len() > 1 {
                const SHOWN: usize = 8;
                let mut shown = selectors(&hits, SHOWN);
                let more = hits.len().saturating_sub(SHOWN);
                if more > 0 {
                    shown.push(format!("… {more} more"));
                }
                message.push_str(&format!(
                    "; select one with --symbol and the name after its line number:\n{}",
                    shown.join("\n")
                ));
            }
            return Err(input(message));
        }
        let (first, end) = block(&lines, &places, &declarations, hits[0].0, extension);
        return Ok(Body::text(numbered(&lines, first, end)));
    }
    let listing = declarations
        .iter()
        .map(|d| outline_line(&lines, d))
        .collect::<Vec<_>>()
        .join("\n");
    let note = outline_note(extension);
    if outline {
        return Ok(Body::text(match note {
            Some(note) if !listing.is_empty() => format!("{note}\n{listing}"),
            Some(note) if !doc.text.trim().is_empty() => format!("0 declarations\n{note}"),
            _ => listing,
        }));
    }
    let whole = numbered(&lines, 0, lines.len());
    let outline_limit = opts.budget / 3;
    let outline_text: String = listing.chars().take(outline_limit).collect();
    let outline_hint = if listing.chars().count() > outline_limit {
        "\n(use --outline for full outline)"
    } else {
        ""
    };
    let outline_text = match note {
        Some(note) if outline_text.is_empty() => note.to_owned(),
        Some(note) => format!("{note}\n{outline_text}"),
        None => outline_text,
    };
    let pages = paging::page_count(&whole, opts);
    Ok(Body {
        text: format!(
            "Outline:\n{outline_text}{outline_hint}\nFirst lines (use --lines A:B or --symbol NAME):\n{whole}"
        ),
        overview: Some(Overview {
            footer: format!(
                "outline + first lines · {pages} {} · full text: --page 1",
                if pages == 1 { "page" } else { "pages" }
            ),
            pages,
        }),
        ..Default::default()
    })
}

#[cfg(test)]
mod outline_tests {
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
            .map(|decl| outline_line(&lines, decl) + "\n")
            .collect()
    }

    /// The numbers of the first and the last line of the only declaration of that name.
    fn symbol(text: &str, extension: &str, name: &str) -> (usize, usize) {
        let lines: Vec<_> = text.lines().collect();
        let (places, declarations) = scan(&lines, extension);
        let hits = find_symbol(&declarations, name);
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
            "1: class Outer {
  2: class Near {
  4: enum Kind { A { class Hidden {} }, B; static class Held {} }
    4: enum Kind { A { class Hidden {} }, B; static class Held {} }
  13: Late<T extends Near> {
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
            "1: class A {\n  2: class B {\n4: class C {}\n",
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
            r#"1: union Raw {
4: pub union r#union { b: u8 }
5: unsafe extern "C" {
  6: pub safe fn foreign(
  9: static mut COUNT: u8;
11: mod r#async {
  12: extern "C" {
    13: fn r#type();
  16: #[test] #[ignore = "]"] pub fn last() {}
18: #[derive(Debug)] struct r#struct;
19: impl r#trait for r#struct {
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
            "1: export default class extends Base {
  2: @Input() name: string;
  3: @Log({ a: [')'] }) @Other async run() {}
  5: after = 1;
7: @Injectable() export class Service {
  8: go() {}
10: namespace Api {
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
            assert_eq!(outline(line, "js"), format!("1: {line}\n"));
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
            "1: const q = `\n4: const a = <b/>;\n5: const r = `\n6: function shown() {}\n"
        );
        // After `}`, this can be a regular expression, also in files that can hold JSX.
        let text =
            "function f() {\n  if (a) {\n  }\n  /['}]/.test(a)\n}\nrest()\nfunction g() {}\n";
        assert_eq!(symbol(text, "js", "f"), (1, 6));
    }

    #[test]
    fn many_overloads_are_merged() {
        let mut text = "function f(a: string): void;\n".repeat(20_000);
        text.push_str("function f() {}\nfunction g(): void;\nfunction h() {}\n");
        assert_eq!(
            outline(&text, "ts"),
            "20001: function f() {}  (+20000 overloads)
20002: function g(): void;
20003: function h() {}
"
        );
    }
}
