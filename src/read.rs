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
    /// belongs to, joined with `.`, e.g. `outer.Engine`; `None` at top level.
    owner: Option<String>,
    /// Containers around it: 0 at top level.
    depth: usize,
    /// Lines of TypeScript overload signatures merged into this implementation.
    overloads: Vec<usize>,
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

fn declarations(lines: &[&str], markdown: bool, typescript: bool) -> Vec<Decl> {
    if markdown {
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
    let top = Regex::new(r"^(?:(?:export\s+(?:default\s+)?)?(?:declare\s+)?(?:abstract\s+)?(?:async\s+)?(?:function|class|interface|type|enum|const|let|var|namespace)\s+([\w$]+)|(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?(?:fn|struct|enum|trait|type|mod|const|static|impl)\s+([\w]+)|(?:async\s+)?(?:def|class)\s+([\w]+))").expect("constant declaration regex");
    let implementation = Regex::new(
        r"^(?:unsafe\s+)?impl(?:<[^>{]*>)?\s+(?:!?[\w:]+(?:<[^{]*?>)?\s+for\s+)?&?([\w]+)",
    )
    .expect("constant impl regex");
    let container = Regex::new(r"^(?:(?:export\s+)?(?:default\s+)?(?:declare\s+)?(?:abstract\s+)?(?:class|interface|namespace)\s|(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?(?:impl|trait|mod)\b)").expect("constant container regex");
    // A container declared inside another one, matched on the trimmed line.
    let nested = Regex::new(r"^(?:(?:export\s+)?(?:default\s+)?(?:declare\s+)?(?:abstract\s+)?(?:class|interface|namespace)\s+([\w$]+)|(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?(?:mod|trait)\s+(\w+)|class\s+(\w+))").expect("constant nested container regex");
    let member = Regex::new(r#"^\s+(?:(?:pub(?:\([^)]*\))?\s+)?(?:default\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+"[^"]*"\s+)?fn\s+(\w+)|(?:pub(?:\([^)]*\))?\s+)?(?:export\s+)?(?:declare\s+)?(?:const|type|struct|enum|union|function|let|var)\s+([\w$]+)|(?:async\s+)?def\s+(\w+)|(?:(?:public|private|protected|static|readonly|async|override|abstract|declare|accessor)\s+)*(?:(?:get|set)\s+)?\*?\s*(#?[\w$]+)(?:\s*[=:]|[(<?;]|!:)|(?:pub(?:\([^)]*\))?\s+)?static\s+(?:mut\s+)?(\w+)\s*:)"#).expect("constant member regex");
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
    if typescript {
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
    if decl.owner.is_none() {
        return format!("{}: {text}{overloads}", decl.line + 1);
    }
    let shown: String = text.trim().chars().take(110).collect();
    format!(
        "{}{}: {shown}{overloads}",
        "  ".repeat(decl.depth),
        decl.line + 1
    )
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

/// Whether `code` (without trailing spaces) ends with one of the words above.
fn ends_with_joining_word(code: &[u8]) -> bool {
    let length = code.iter().rev().take_while(|b| is_word(**b)).count();
    let last = &code[code.len() - length..];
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

/// Length of the quoted text or regular expression that starts here, if this line ends it.
fn delimited(rest: &[u8]) -> Option<usize> {
    let regex = rest[0] == b'/';
    // In a class such as `[/]`, a slash does not end a regular expression.
    let mut class = false;
    let mut at = 1;
    while let Some(&byte) = rest.get(at) {
        match byte {
            b'\\' => at += 1,
            b'[' if regex => class = true,
            b']' if regex => class = false,
            _ if byte == rest[0] && !class => return Some(at + 1),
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

/// The line after the declaration that starts at `start`, in a language with braces. `limit`
/// is the next declaration at the same level. The scan goes past it only inside brackets or
/// text, and it is also the answer when the brackets do not fit together.
///
/// A declaration ends at a `;` outside brackets. It also ends after a line that closes its
/// block (in JS/TS, or that completes its `=`), unless that line or the next one shows that
/// it goes on.
fn block_end(lines: &[&str], start: usize, limit: usize, member: bool, extension: &str) -> usize {
    let rust = extension == "rs";
    let script = SCRIPTS.contains(&extension);
    let jsx = ["tsx", "jsx", "js", "mjs", "cjs"].contains(&extension);
    // Unclosed `(`, `[` and `{`, with "`" for a template literal and `$` for its `${`.
    let mut open: Vec<u8> = Vec::new();
    // Unclosed block comments; only Rust nests them.
    let mut comments = 0usize;
    // An unclosed Rust string; a raw one has the number of its `#`.
    let mut string: Option<Option<usize>> = None;
    // The code so far, without comments and the inside of strings.
    let mut code: Vec<u8> = Vec::new();
    // Outside brackets: unclosed `<`, whether a block was closed, whether there was a JS/TS
    // `=`, and whether there is JSX, whose text can look like anything.
    let mut angles = 0usize;
    let mut block = false;
    let mut assigned = false;
    let mut markup = false;
    // Where the declaration ends, unless the next code continues it.
    let mut end: Option<usize> = None;
    for (i, line) in lines.iter().enumerate().skip(start) {
        if i >= limit && open.is_empty() && comments == 0 && string.is_none() {
            return end.unwrap_or(i);
        }
        let bytes = line.as_bytes();
        let mut at = 0;
        while let Some(&byte) = bytes.get(at) {
            let rest = &bytes[at..];
            if comments > 0 {
                if rest.starts_with(b"*/") {
                    comments -= 1;
                    at += 2;
                } else if rust && rest.starts_with(b"/*") {
                    comments += 1;
                    at += 2;
                } else {
                    at += 1;
                }
                continue;
            }
            if let Some(raw) = string {
                at += 1;
                match raw {
                    None if byte == b'\\' => at += 1,
                    None if byte == b'"' => string = None,
                    Some(count) if byte == b'"' && hashes(rest) >= count => {
                        string = None;
                        at += count;
                    }
                    _ => {}
                }
                continue;
            }
            if open.last() == Some(&b'`') {
                at += 1;
                if byte == b'\\' {
                    at += 1;
                } else if byte == b'`' {
                    open.pop();
                } else if rest.starts_with(b"${") {
                    open.push(b'$');
                    code.push(b'{');
                    at += 1;
                }
                continue;
            }
            if byte.is_ascii_whitespace() {
                code.push(b' ');
                at += 1;
                continue;
            }
            if rest.starts_with(b"/*") {
                comments = 1;
                at += 2;
                continue;
            }
            // The text of a JSX element may hold a URL.
            if rest.starts_with(b"//") && !(jsx && code.last() == Some(&b':')) {
                break;
            }
            if let Some(found) = end {
                // A Rust item never starts with `for`, but the rest of an `impl` can.
                if !continues(rest, assigned) && !(rust && rest.starts_with(b"for ")) {
                    return found;
                }
                end = None;
            }
            let outside = open.is_empty();
            let mut length = 1;
            match byte {
                b'"' if rust => string = Some(None),
                b'r' if rust && rest.get(hashes(rest) + 1) == Some(&b'"') => {
                    string = Some(Some(hashes(rest)));
                    length = hashes(rest) + 2;
                }
                b'\'' if rust => length = rust_char(&line[at..]),
                // JSX text may hold apostrophes: one in a word, or without a second one on
                // the line, starts no string.
                b'\''
                    if script
                        && code.last().is_some_and(|b| is_word(*b))
                        && !ends_with_joining_word(&code) => {}
                b'"' | b'\'' => length = delimited(rest).unwrap_or(1),
                b'`' if !rust => open.push(byte),
                b'/' if script && expects_value(&code) => {
                    length = delimited(rest).unwrap_or(1);
                }
                b'(' | b'[' | b'{' => open.push(byte),
                b')' | b']' | b'}' => match (open.pop(), byte) {
                    (Some(b'('), b')') | (Some(b'['), b']') => {}
                    (Some(b'{'), b'}') => block |= open.is_empty(),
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
                b'<' if outside && rest.get(1) != Some(&b'=') => {
                    if jsx && expects_value(&code) && !type_parameters(rest) {
                        markup = true;
                    }
                    angles += 1;
                }
                b'>' if outside
                    && rest.get(1) != Some(&b'=')
                    && !matches!(code.last(), Some(b'=' | b'-')) =>
                {
                    angles = angles.saturating_sub(1);
                }
                b'=' if outside
                    && script
                    && angles == 0
                    && !matches!(rest.get(1), Some(b'=' | b'>'))
                    && !matches!(code.last(), Some(b'=' | b'!' | b'<' | b'>')) =>
                {
                    assigned = true;
                }
                _ => {}
            }
            // A regular expression is a value, not a division.
            code.push(if length > 1 { b'"' } else { byte });
            at += length;
        }
        let outside = open.is_empty() && comments == 0 && string.is_none();
        if end.is_none()
            && outside
            && (block || assigned)
            && angles == 0
            && !markup
            && !awaits_more(&code, member && !assigned)
        {
            end = Some(i + 1);
        }
        code.push(b' ');
    }
    if open.is_empty() && comments == 0 && string.is_none() {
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
    let markdown = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"));
    let typescript = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ["ts", "tsx", "mts", "cts"].contains(&e.to_ascii_lowercase().as_str()));
    let declarations = declarations(&lines, markdown, typescript);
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
        let top_level = decl.owner.is_none();
        let mut end = declarations
            .iter()
            .skip(index + 1)
            .find(|d| d.depth <= decl.depth)
            .map(|d| d.line)
            .unwrap_or(lines.len());
        if !markdown {
            // Regex-based outline boundaries, with indentation or a scan of the brackets to
            // avoid swallowing statements between this declaration and the next one.
            if matches!(path.extension().and_then(|e| e.to_str()), Some("py")) {
                let own = if top_level {
                    0
                } else {
                    indent_of(lines[start])
                };
                end = (start + 1..end)
                    .find(|&i| {
                        let line = lines[i];
                        !line.trim().is_empty()
                            && (top_level || indent_of(line) <= own)
                            && indent_of(line) <= own
                            && !line.trim_start().starts_with('#')
                    })
                    .unwrap_or(end);
            } else {
                let extension = path
                    .extension()
                    .map(|e| e.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                end = block_end(&lines, start, end, !top_level, &extension);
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
        let first = decl.overloads.first().copied().unwrap_or(start);
        return Ok(Body::text(numbered(&lines, first, end)));
    }
    let listing = declarations
        .iter()
        .map(|d| outline_line(&lines, d))
        .collect::<Vec<_>>()
        .join("\n");
    if outline {
        return Ok(Body::text(listing));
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
