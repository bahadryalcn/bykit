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
    /// The class, interface, impl, trait or module a member belongs to; `None` at top level.
    owner: Option<String>,
}

const NOT_MEMBERS: [&str; 16] = [
    "if", "for", "while", "switch", "catch", "return", "else", "do", "try", "with", "new", "throw",
    "await", "yield", "super", "delete",
];

fn indent_of(line: &str) -> usize {
    line.chars().take_while(|c| c.is_whitespace()).count()
}

fn declarations(lines: &[&str], markdown: bool) -> Vec<Decl> {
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
            })
            .collect();
    }
    let top = Regex::new(r"^(?:(?:export\s+(?:default\s+)?)?(?:declare\s+)?(?:abstract\s+)?(?:async\s+)?(?:function|class|interface|type|enum|const|let|var)\s+([\w$]+)|(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?(?:fn|struct|enum|trait|type|mod|const|static|impl)\s+([\w]+)|(?:async\s+)?(?:def|class)\s+([\w]+))").expect("constant declaration regex");
    let implementation = Regex::new(
        r"^(?:unsafe\s+)?impl(?:<[^>{]*>)?\s+(?:!?[\w:]+(?:<[^{]*?>)?\s+for\s+)?&?([\w]+)",
    )
    .expect("constant impl regex");
    let container = Regex::new(r"^(?:(?:export\s+)?(?:default\s+)?(?:declare\s+)?(?:abstract\s+)?(?:class|interface)\s|(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?(?:impl|trait|mod)\b)").expect("constant container regex");
    let member = Regex::new(r#"^\s+(?:(?:pub(?:\([^)]*\))?\s+)?(?:default\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+"[^"]*"\s+)?fn\s+(\w+)|(?:pub(?:\([^)]*\))?\s+)?(?:const|type)\s+(\w+)|(?:async\s+)?def\s+(\w+)|(?:(?:public|private|protected|static|readonly|async|override|abstract|declare|accessor)\s+)*(?:(?:get|set)\s+)?\*?\s*(#?[\w$]+)(?:\s*[=:]|[(<?;]|!:))"#).expect("constant member regex");
    let mut found = Vec::new();
    // The open container and the indentation of its members, learned from its first one.
    let mut open: Option<(String, Option<usize>)> = None;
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
                .and_then(|c| {
                    c.iter()
                        .skip(1)
                        .flatten()
                        .next()
                        .map(|m| m.as_str().to_owned())
                });
            if let Some(name) = named {
                open = container.is_match(line).then(|| (name.clone(), None));
                found.push(Decl {
                    line: index,
                    name,
                    owner: None,
                });
            } else if !comment {
                open = None;
            }
            continue;
        }
        let Some((owner, indent)) = open.as_mut() else {
            continue;
        };
        if trimmed.is_empty() || comment {
            continue;
        }
        let width = indent_of(line);
        let expected = *indent.get_or_insert(width);
        if width != expected {
            continue;
        }
        let name = member.captures(line).and_then(|c| {
            c.iter()
                .skip(1)
                .flatten()
                .next()
                .map(|m| m.as_str().to_owned())
        });
        if let Some(name) = name.filter(|n| !NOT_MEMBERS.contains(&n.as_str())) {
            found.push(Decl {
                line: index,
                name,
                owner: Some(owner.clone()),
            });
        }
    }
    found
}

fn outline_line(lines: &[&str], decl: &Decl) -> String {
    let text = lines[decl.line];
    if decl.owner.is_none() {
        return format!("{}: {text}", decl.line + 1);
    }
    let shown: String = text.trim().chars().take(110).collect();
    format!("  {}: {shown}", decl.line + 1)
}

fn describe(decl: &Decl) -> String {
    match &decl.owner {
        Some(owner) => format!("{}: {owner}.{}", decl.line + 1, decl.name),
        None => format!("{}: {}", decl.line + 1, decl.name),
    }
}

/// Declarations that `symbol` names: `name` prefers top-level hits and falls back to
/// members; `Owner.name` (or `Owner::name`) selects one member.
fn find_symbol<'a>(declarations: &'a [Decl], symbol: &str) -> Vec<(usize, &'a Decl)> {
    let symbol = symbol.replace("::", ".");
    if let Some((owner, name)) = symbol.rsplit_once('.') {
        let qualified: Vec<_> = declarations
            .iter()
            .enumerate()
            .filter(|(_, d)| d.name == name && d.owner.as_deref() == Some(owner))
            .collect();
        if !qualified.is_empty() {
            return qualified;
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
    let declarations = declarations(&lines, markdown);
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
        let hits = find_symbol(&declarations, symbol);
        if hits.len() != 1 {
            let mut message = format!(
                "{}: symbol {symbol:?} matched {} declarations",
                crate::files::display(path),
                hits.len()
            );
            if hits.len() > 1 {
                let shown: Vec<_> = hits.iter().take(8).map(|(_, d)| describe(d)).collect();
                message.push_str(&format!(
                    " ({}); use Owner.name or --lines",
                    shown.join(", ")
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
            .find(|d| !top_level || d.owner.is_none())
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
        return Ok(Body::text(numbered(&lines, start, end)));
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
