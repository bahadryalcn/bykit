use crate::{
    files::Document,
    input,
    paging::{self, Body, Opts, Overview},
    Result,
};
use regex::Regex;
use std::path::Path;

fn declarations(lines: &[&str], markdown: bool) -> Vec<(usize, String)> {
    let matcher = Regex::new(r"^(?:(?:export\s+(?:default\s+)?)?(?:declare\s+)?(?:async\s+)?(?:function|class|interface|type|enum|const|let|var)\s+([\w$]+)|(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?(?:fn|struct|enum|trait|type|mod|const|static|impl)\s+([\w]+)|(?:async\s+)?(?:def|class)\s+([\w]+))").expect("constant declaration regex");
    lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            if markdown {
                if line.starts_with('#') && line.trim_start_matches('#').starts_with(' ') {
                    return Some((index, line.trim_start_matches('#').trim().to_owned()));
                }
                return None;
            }
            matcher.captures(line).and_then(|c| {
                c.iter()
                    .skip(1)
                    .flatten()
                    .next()
                    .map(|m| (index, m.as_str().to_owned()))
            })
        })
        .collect()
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
        let hits: Vec<_> = declarations
            .iter()
            .enumerate()
            .filter(|(_, (_, name))| name == symbol)
            .collect();
        if hits.len() != 1 {
            return Err(input(format!(
                "{}: symbol {symbol:?} matched {} declarations",
                crate::files::display(path),
                hits.len()
            )));
        }
        let (index, (start, _)) = hits[0];
        let mut end = declarations
            .get(index + 1)
            .map(|(line, _)| *line)
            .unwrap_or(lines.len());
        if !markdown {
            // Regex-based outline boundaries, with indentation/closing braces to avoid
            // swallowing statements between this declaration and the next one.
            if matches!(path.extension().and_then(|e| e.to_str()), Some("py")) {
                end = (*start + 1..end)
                    .find(|&i| {
                        !lines[i].trim().is_empty()
                            && !lines[i].starts_with(char::is_whitespace)
                            && !lines[i].starts_with('#')
                    })
                    .unwrap_or(end);
            } else {
                let mut balance = 0isize;
                let mut opened = false;
                for (i, line) in lines.iter().enumerate().take(end).skip(*start) {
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
            let level = lines[*start].chars().take_while(|&c| c == '#').count();
            end = declarations
                .iter()
                .skip(index + 1)
                .find(|(i, _)| lines[*i].chars().take_while(|&c| c == '#').count() <= level)
                .map(|(i, _)| *i)
                .unwrap_or(lines.len());
        }
        while end > *start + 1 && lines[end - 1].trim().is_empty() {
            end -= 1;
        }
        return Ok(Body::text(numbered(&lines, *start, end)));
    }
    let listing = declarations
        .iter()
        .map(|(i, _)| format!("{}: {}", i + 1, lines[*i]))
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
