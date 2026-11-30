use crate::{
    files::Document,
    input,
    paging::{self, Body, Opts, Overview},
    Result,
};
use regex::Regex;
use std::path::Path;

struct Decl {
    line: usize,
    name: String,
    /// The path of containers (class, interface, namespace, impl, trait, module) a member
    /// belongs to, joined with `.`, e.g. `outer.Engine`; `None` at top level, except for a Go
    /// method, which belongs to its receiver type.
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

/// The types of a Java file: the top-level ones, and those directly inside another one.
fn java_declarations(lines: &[&str], places: &[Place]) -> Vec<Decl> {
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

fn declarations(lines: &[&str], places: &[Place], extension: &str) -> Vec<Decl> {
    match extension {
        "go" => return go_declarations(lines, places),
        "java" => return java_declarations(lines, places),
        _ => {}
    }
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
            .map(|(index, line)| Decl {
                line: index,
                name: line.trim_start_matches('#').trim().to_owned(),
                owner: None,
                depth: 0,
                overloads: Vec::new(),
            })
            .collect();
    }
    let top = Regex::new(r#"^(?:(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+(?:"[^"]*"\s+)?)?fn\s+(\w+)|macro_rules!\s*(\w+)|(?:export\s+(?:default\s+)?)?(?:declare\s+)?(?:abstract\s+)?(?:async\s+)?(?:function\s*\*\s*|(?:function|class|interface|type|const\s+enum|enum|const|let|var|namespace)\s+)([\w$]+)|(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?(?:struct|enum|trait|type|mod|const|static\s+mut|static|impl)\s+([\w]+)|(?:async\s+)?(?:def|class)\s+([\w]+))"#).expect("constant declaration regex");
    let implementation = Regex::new(
        r"^(?:unsafe\s+)?impl(?:<[^>{]*>)?\s+(?:!?[\w:]+(?:<[^{]*?>)?\s+for\s+)?&?([\w]+)",
    )
    .expect("constant impl regex");
    let container = Regex::new(r"^(?:(?:export\s+)?(?:default\s+)?(?:declare\s+)?(?:abstract\s+)?(?:class|interface|namespace)\s|(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?(?:impl|trait|mod)\b)").expect("constant container regex");
    // A container declared inside another one, matched on the trimmed line.
    let nested = Regex::new(r"^(?:(?:export\s+)?(?:default\s+)?(?:declare\s+)?(?:abstract\s+)?(?:class|interface|namespace)\s+([\w$]+)|(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?(?:mod|trait)\s+(\w+)|class\s+(\w+))").expect("constant nested container regex");
    let member = Regex::new(r#"^\s+(?:(?:pub(?:\([^)]*\))?\s+)?(?:default\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+"[^"]*"\s+)?fn\s+(\w+)|(?:pub(?:\([^)]*\))?\s+)?(?:export\s+)?(?:declare\s+)?(?:function\s*\*\s*|(?:const\s+enum|const|type|struct|enum|union|function|let|var)\s+)([\w$]+)|(?:async\s+)?def\s+(\w+)|(?:(?:public|private|protected|static|readonly|async|override|abstract|declare|accessor)\s+)*(?:(?:get|set)\s+)?\*?\s*(#?[\w$]+)(?:\s*[=:]|[(<?;]|!:)|(?:pub(?:\([^)]*\))?\s+)?static\s+(?:mut\s+)?(\w+)\s*:)"#).expect("constant member regex");
    let first_name = |c: regex::Captures| {
        c.iter()
            .skip(1)
            .flatten()
            .next()
            .map(|m| m.as_str().to_owned())
    };
    let mut found: Vec<Decl> = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if places[index] == Place::Text {
            continue;
        }
        let trimmed = line.trim_start();
        // `#name` is a private member, not a comment; `# x`, `#!` and `#[attr]` are.
        let comment = ["//", "/*", "*"].iter().any(|p| trimmed.starts_with(p))
            || trimmed
                .strip_prefix('#')
                .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'));
        if !line.is_empty() && !line.starts_with(char::is_whitespace) {
            let named = implementation
                .captures(line)
                .or_else(|| top.captures(line))
                .and_then(first_name);
            if let Some(name) = named {
                open.clear();
                if container.is_match(line) {
                    open.push(Open {
                        path: name.clone(),
                        indent: 0,
                        members: None,
                    });
                }
                found.push(Decl {
                    line: index,
                    name,
                    owner: None,
                    depth: 0,
                    overloads: Vec::new(),
                });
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
        let owner = current.path.clone();
        let inner = implementation
            .captures(trimmed)
            .or_else(|| nested.captures(trimmed))
            .and_then(first_name);
        if let Some(name) = inner {
            open.push(Open {
                path: format!("{owner}.{name}"),
                indent: width,
                members: None,
            });
            found.push(Decl {
                line: index,
                name,
                owner: Some(owner),
                depth,
                overloads: Vec::new(),
            });
            continue;
        }
        // Keywords are filtered only for the bare `name(`/`name:` form (group 4): an explicit
        // `fn new` or `def new` is a real member.
        let name = member.captures(line).and_then(|c| {
            let bare = c.get(4).is_some();
            first_name(c).filter(|n| !bare || !NOT_MEMBERS.contains(&n.as_str()))
        });
        if let Some(name) = name {
            found.push(Decl {
                line: index,
                name,
                owner: Some(owner),
                depth,
                overloads: Vec::new(),
            });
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
        let same = |other: &Decl| other.name == decl.name && other.owner == decl.owner;
        if !pending.iter().all(same) {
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

/// Exact selectors for ambiguous hits: `Owner.name` where that is unique, else with `#N`.
fn selectors(hits: &[(usize, &Decl)]) -> Vec<String> {
    hits.iter()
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
    Brackets,
    Text,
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
        } else if self.open.is_empty() {
            Place::Code
        } else {
            Place::Brackets
        }
    }

    /// Where the scan of a new line starts, after a string that ends in it. `None` if a
    /// string neither ends in this line nor can go on after it.
    fn begin(&mut self, bytes: &[u8]) -> Option<usize> {
        self.unclosed.clear();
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

/// What each line starts in, for the languages whose strings and comments are certain.
/// This hides declarations, so it must not guess. From the first unclear place on (JSX, or a
/// `/` as in `unclear_slash`), every line counts as code. If brackets or quotes do not fit
/// together, or one is still open at the end, all lines do.
fn places(lines: &[&str], extension: &str) -> Vec<Place> {
    let unsure = || vec![Place::Code; lines.len()];
    let mut scan = Scan::new(extension);
    let known = scan.script || scan.python || ["rs", "go", "java"].contains(&extension);
    if !known || MARKUP.contains(&extension) {
        return unsure();
    }
    let jsx = JSX.contains(&extension);
    let mut found = Vec::with_capacity(lines.len());
    for line in lines {
        found.push(scan.place());
        let bytes = line.as_bytes();
        let Some(mut at) = scan.begin(bytes) else {
            return unsure();
        };
        while let Some(next) = scan.next_code(bytes, at) {
            let rest = &bytes[next..];
            let unclear = match rest[0] {
                b'/' if scan.script => value_next(&scan.code).is_none() && unclear_slash(rest),
                b'<' if jsx => {
                    rest.get(1).is_some_and(|b| is_word(*b) || *b == b'>')
                        && value_next(&scan.code) != Some(false)
                }
                _ => false,
            };
            if unclear {
                found.resize(lines.len(), Place::Code);
                return found;
            }
            let Some(length) = scan.token(line, next) else {
                return unsure();
            };
            at = next + length;
        }
        scan.space();
    }
    if scan.place() == Place::Code {
        found
    } else {
        unsure()
    }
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
            let byte = bytes[next];
            let before = scan.code.last().copied().unwrap_or(b' ');
            let fits = match byte {
                _ if !scan.open.is_empty() => true,
                b'#' => scan.rust,
                b'[' => scan.rust && before == b'#',
                _ if scan.rust => false,
                b'@' => true,
                b'(' => is_word(before) || b")@".contains(&before),
                b'.' => is_word(before) || before == b')',
                _ => is_word(byte) && (is_word(before) || b"@.".contains(&before)),
            };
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

/// The line after the declaration that starts at `start`, in a language with braces. `limit`
/// is the next declaration at the same level. The scan goes past it only inside brackets or
/// text, and it is also the answer when the brackets do not fit together, or when it is
/// unclear whether a `/` with brackets or quotes after it is a division.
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
    // `=`, and whether there is JSX, whose text can look like anything.
    let mut angles = 0usize;
    let mut block = go;
    let mut assigned = false;
    let mut markup = false;
    // Where the declaration ends, unless the next code continues it.
    let mut end: Option<usize> = None;
    for (i, line) in lines.iter().enumerate().skip(start) {
        if i >= limit && scan.place() == Place::Code {
            return end.unwrap_or(i);
        }
        let bytes = line.as_bytes();
        let Some(mut at) = scan.begin(bytes) else {
            return limit;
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
                // After `)`, or `}` outside JSX files, a `/` without a space is unclear.
                b'/' if scan.script
                    && rest.get(1).is_some_and(|b| !b.is_ascii_whitespace())
                    && match scan.code.trim_ascii_end().last() {
                        Some(b')') => true,
                        Some(b'}') => !jsx,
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
                // Go has no `<` around type parameters.
                b'<' if outside && !go && rest.get(1) != Some(&b'=') => {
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
        return Ok(Body::text(numbered(&lines, start - 1, end)));
    }
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let extension = extension.as_str();
    let places = places(&lines, extension);
    let declarations = declarations(&lines, &places, extension);
    if let Some(symbol) = symbol {
        // A literal name first (a heading such as `Issue #2`), then `name#N`.
        let direct = find_symbol(&declarations, symbol);
        let (base, occurrence) = if direct.is_empty() {
            split_occurrence(symbol)
        } else {
            (symbol, None)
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
                let mut shown = selectors(&hits);
                let more = shown.len().saturating_sub(SHOWN);
                shown.truncate(SHOWN);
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
        let (index, decl) = hits[0];
        let start = decl.line;
        let top_level = decl.depth == 0;
        let mut end = declarations
            .iter()
            .skip(index + 1)
            .find(|d| d.depth <= decl.depth)
            .map(|d| d.line)
            .unwrap_or(lines.len());
        if !MARKDOWN.contains(&extension) {
            // Regex-based outline boundaries, with indentation or a scan of the brackets to
            // avoid swallowing statements between this declaration and the next one.
            if PYTHON.contains(&extension) {
                let own = if top_level {
                    0
                } else {
                    indent_of(lines[start])
                };
                end = (start + 1..end)
                    .find(|&i| {
                        let line = lines[i];
                        let text = line.trim_start();
                        // A closing bracket belongs to the code above it.
                        places[i] == Place::Code
                            && !text.is_empty()
                            && indent_of(line) <= own
                            && !text.starts_with(['#', ')', ']', '}'])
                    })
                    .unwrap_or(end);
            } else {
                end = block_end(&lines, start, end, !top_level, extension);
            }
        } else {
            let level = lines[start].chars().take_while(|&c| c == '#').count();
            end = declarations
                .iter()
                .skip(index + 1)
                .find(|d| lines[d.line].chars().take_while(|&c| c == '#').count() <= level)
                .map(|d| d.line)
                .unwrap_or(lines.len());
        }
        while end > start + 1 && lines[end - 1].trim().is_empty() {
            end -= 1;
        }
        let mut first = decl.overloads.first().copied().unwrap_or(start);
        if !MARKDOWN.contains(&extension) {
            // Nothing up to the line of the previous declaration can belong to this one.
            let floor = index
                .checked_sub(1)
                .map_or(0, |before| declarations[before].line + 1);
            first = first_line(&lines, &places, floor, first, extension);
        }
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
    if opts.all {
        return Ok(Body::text(doc.text));
    }
    let whole = numbered(&lines, 0, lines.len());
    // An explicit --page reads the whole file, numbered, page by page.
    if opts.page.is_some() {
        return Ok(Body::text(whole));
    }
    if doc.text.chars().count() <= opts.budget {
        return Ok(Body::text(doc.text));
    }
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
