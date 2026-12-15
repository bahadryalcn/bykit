use super::*;
use std::sync::{LazyLock, OnceLock};

/// On ASCII lines the word, space and boundary classes have the same matches
/// without building Unicode tables. Byte regexes also allow negated classes in
/// that mode. Select per line so a Unicode identifier keeps its full spelling.
struct DeclPattern {
    pattern: &'static str,
    ascii: OnceLock<regex::bytes::Regex>,
    unicode: OnceLock<regex::bytes::Regex>,
}

impl DeclPattern {
    const fn new(pattern: &'static str) -> Self {
        Self {
            pattern,
            ascii: OnceLock::new(),
            unicode: OnceLock::new(),
        }
    }

    fn for_line(&self, code: &str) -> &regex::bytes::Regex {
        let ascii = code.is_ascii();
        let slot = if ascii { &self.ascii } else { &self.unicode };
        slot.get_or_init(|| {
            regex::bytes::RegexBuilder::new(self.pattern)
                .unicode(!ascii)
                .build()
                .expect("constant declaration regex")
        })
    }

    fn captures<'a>(&self, code: &'a str) -> Option<regex::bytes::Captures<'a>> {
        self.for_line(code).captures(code.as_bytes())
    }

    fn is_match(&self, code: &str) -> bool {
        self.for_line(code).is_match(code.as_bytes())
    }
}

/// The top-level declarations of a Go file, and the lines of its groups (`const (`).
fn go_declarations(lines: &[&str], places: &[Place]) -> Vec<Decl> {
    static METHOD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^func\s*\(\s*(?:\w+\s+)?\*?\s*(\w+)[^)]*\)\s*(\w+)")
            .expect("constant Go method regex")
    });
    static GROUP: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(type|var|const)\s*\(").expect("constant Go group regex"));
    static SINGLE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:func|type|var|const)\s+(\w+)").expect("constant Go declaration regex")
    });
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
        if let Some(c) = METHOD.captures(line) {
            found.push(Decl::new(index, &c[2], Some(&c[1]), 0));
        } else if let Some(c) = GROUP.captures(line) {
            open = Some((c[1].to_owned(), None));
            found.push(Decl::new(index, &c[1], None, 0));
        } else if let Some(c) = SINGLE.captures(line) {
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
    static CLASS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:@[\w.]+(?:\([^)]*\))?\s+)*(?:(?:public|protected|private|abstract|final|static|sealed|non-sealed|strictfp)\s+)*(?:class|interface|enum|record|@interface)\s+([\w$]+)").expect("constant Java type regex")
    });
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
        if let Some(c) = CLASS.captures(text) {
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

pub(super) fn declarations(lines: &[&str], places: &[Place], extension: &str) -> Vec<Decl> {
    if langs::handles(extension) {
        return langs::declarations(lines, extension);
    }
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
    // Project lookup reuses these patterns across matching files.
    static TOP: DeclPattern = DeclPattern::new(
        r#"^(?:(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+(?:"[^"]*"\s+)?)?fn\s+(?:r#)?(\w+)|macro_rules!\s*(?:r#)?(\w+)|(?:export\s+(?:default\s+)?)?(?:declare\s+)?(?:abstract\s+)?(?:async\s+)?(?:function\s*\*\s*|(?:function|class|interface|type|const\s+enum|enum|const|let|var|namespace)\s+)(?:r#)?([\w$]+)|(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?(?:struct|enum|trait|type|mod|const|static\s+mut|static|impl)\s+(?:r#)?([\w]+)|(?:async\s+)?(?:def|class)\s+([\w]+))"#,
    );
    static IMPLEMENTATION: DeclPattern = DeclPattern::new(
        r"^(?:unsafe\s+)?impl(?:<[^>{]*>)?\s+(?:!?[\w:#]+(?:<[^{]*?>)?\s+for\s+)?&?(?:r#)?([\w]+)",
    );
    static CONTAINER: DeclPattern = DeclPattern::new(
        r"^(?:(?:export\s+)?(?:default\s+)?(?:declare\s+)?(?:abstract\s+)?(?:class|interface|namespace)\b|(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?(?:impl|trait|mod)\b)",
    );
    // Foreign items are in the module around their block.
    static UNION: DeclPattern = DeclPattern::new(r"^(?:pub(?:\([^)]*\))?\s+)?union\s+(?:r#)?(\w+)");
    static FOREIGN: DeclPattern =
        DeclPattern::new(r#"^(?:unsafe\s+)?(extern)\s*(?:"[^"]*"\s*)?\{"#);
    static RUST_IMPL: DeclPattern = DeclPattern::new(
        r"^(?:unsafe\s+)?impl(?:<[^>{]*>)?\s+(?:!?[\w:#]+(?:<[^{]*?>)?\s+for\s+)?&?(?:::\s*)?(?:(?:r#)?\w+\s*::\s*)*(?:r#)?(\w+)",
    );
    static MACRO_CALL: DeclPattern =
        DeclPattern::new(r"^(?:::\s*)?(?:(?:r#)?\w+\s*::\s*)*(?:r#)?\w+\s*!");
    // A default export without a name. `export default name` only refers to a declaration.
    static UNNAMED: DeclPattern = DeclPattern::new(
        r"^export\s+(default)(?:\s+(?:abstract\s+class|class|function|async|new|await)\b\s*[^\s/]|\s+[\w$.]+\s*[^\w$.;/\s]|\s*[^\w$;/\s])",
    );
    // A container declared inside another one, matched without the indentation.
    static NESTED: DeclPattern = DeclPattern::new(
        r"^(?:(?:export\s+)?(?:default\s+)?(?:declare\s+)?(?:abstract\s+)?(?:class|interface|namespace)\s+([\w$]+)|(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?(?:mod|trait)\s+(?:r#)?(\w+)|class\s+(\w+))",
    );
    static MEMBER: DeclPattern = DeclPattern::new(
        r#"^(?:(?:pub(?:\([^)]*\))?\s+)?(?:default\s+)?(?:const\s+)?(?:async\s+)?(?:(?:un)?safe\s+)?(?:extern\s+"[^"]*"\s+)?fn\s+(?:r#)?(\w+)|(?:pub(?:\([^)]*\))?\s+)?(?:export\s+)?(?:declare\s+)?(?:async\s+)?(?:function\s*\*\s*|(?:const\s+enum|const|type|struct|enum|union|function|let|var)\s+)(?:r#)?([\w$]+)|(?:async\s+)?def\s+(\w+)|(?:(?:public|private|protected|static|readonly|async|override|abstract|declare|accessor)\s+)*(?:(?:get|set)\s+)?\*?\s*(#?[\w$]+)(?:\s*[=:]|[(<?;]|!:)|(?:pub(?:\([^)]*\))?\s+)?(?:(?:un)?safe\s+)?static\s+(?:mut\s+)?(?:r#)?(\w+)\s*:)"#,
    );
    let rust = extension == "rs";
    let implementation = if rust { &RUST_IMPL } else { &IMPLEMENTATION };
    fn first_name(c: regex::bytes::Captures<'_>) -> Option<&str> {
        c.iter()
            .skip(1)
            .flatten()
            .next()
            .map(|m| std::str::from_utf8(m.as_bytes()).expect("ASCII or Unicode identifier"))
    }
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
        let block = rust && FOREIGN.is_match(code);
        if !line.is_empty() && !line.starts_with(char::is_whitespace) {
            let named = implementation
                .captures(code)
                .or_else(|| TOP.captures(code))
                .or_else(|| rust.then(|| UNION.captures(code)).flatten())
                .or_else(|| rust.then(|| FOREIGN.captures(code)).flatten())
                .and_then(first_name)
                // `export default class extends A` has no name.
                .filter(|name| {
                    !(code.starts_with("export") && ["extends", "implements"].contains(name))
                })
                .or_else(|| {
                    script
                        .then(|| UNNAMED.captures(code).and_then(first_name))
                        .flatten()
                });
            if let Some(name) = named {
                open.clear();
                found.push(Decl::new(index, name, None, 0));
                if block || CONTAINER.is_match(code) {
                    if extension == "rs" && places[index] != Place::Unsure && !block {
                        header_end = rust_header_end(lines, index, code) + 1;
                    }
                    open.push(Open {
                        path: if block {
                            String::new()
                        } else {
                            name.to_owned()
                        },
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
        let path = &current.path;
        let owner = (!path.is_empty()).then_some(path.as_str());
        if block {
            found.push(Decl::new(index, "extern", owner, depth));
            let path = path.clone();
            open.push(Open {
                path,
                indent: width,
                members: None,
            });
            continue;
        }
        let inner = implementation
            .captures(code)
            .or_else(|| NESTED.captures(code))
            .and_then(first_name);
        if let Some(name) = inner {
            if extension == "rs" && places[index] != Place::Unsure {
                header_end = rust_header_end(lines, index, code) + 1;
            }
            let decl = Decl::new(index, name, owner, depth);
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
        let name = MEMBER.captures(code).and_then(|c| {
            let bare = c.get(4).is_some();
            first_name(c).filter(|n| {
                !bare || (!NOT_MEMBERS.contains(n) && (!rust || !MACRO_CALL.is_match(code)))
            })
        });
        if let Some(name) = name {
            found.push(Decl::new(index, name, owner, depth));
        }
    }
    if ["ts", "tsx", "mts", "cts"].contains(&extension) {
        merge_overloads(lines, found)
    } else {
        found
    }
}
