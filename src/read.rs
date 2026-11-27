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

fn declarations(lines: &[&str], markdown: bool, typescript: bool) -> Vec<Decl> {
    if markdown {
        return lines
            .iter()
            .enumerate()
            .filter(|(_, line)| {
                line.starts_with('#') && line.trim_start_matches('#').starts_with(' ')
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
            // Regex-based outline boundaries, with indentation/closing braces to avoid
            // swallowing statements between this declaration and the next one.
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
                let mut balance = 0isize;
                let mut opened = false;
                for (i, line) in lines.iter().enumerate().take(end).skip(start) {
                    for ch in line.chars() {
                        if ch == '{' {
                            balance += 1;
                            opened = true;
                        } else if ch == '}' {
                            balance -= 1;
                        }
                    }
                    if (opened && balance <= 0) || (!opened && line.trim_end().ends_with(';')) {
                        end = i + 1;
                        break;
                    }
                }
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
