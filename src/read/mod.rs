use crate::{
    files::{load_text, with_decoded_text, Document},
    input,
    paging::{self, Body, FileLines, Opts, Overview},
    process,
    search::plural,
    Result,
};
use regex::Regex;
use std::{borrow::Cow, fmt::Write, path::Path};

/// A long blank string is hard to count from a terminal or a tokenized preview.
/// Describe only one unambiguous run of actual spaces/tabs, never decoded escapes.
pub(crate) fn quoted_whitespace<'a>(
    lines: impl Iterator<Item = (usize, &'a str)>,
) -> Option<String> {
    let mut found = None;
    for (line, text) in lines {
        let bytes = text.as_bytes();
        let mut open = None;
        for pos in memchr::memchr3_iter(b'"', b'\'', b'`', bytes) {
            if pos > 0 && bytes[pos - 1] == b'\\' {
                continue;
            }
            if let Some(delimiter) = open {
                if bytes[pos] == delimiter {
                    open = None;
                }
                continue;
            }
            open = Some(bytes[pos]);
            if pos > 0 && !b" \t=(:,[!{>".contains(&bytes[pos - 1]) {
                continue;
            }
            let rest = &bytes[pos + 1..];
            let len = rest
                .iter()
                .take_while(|&&b| matches!(b, b' ' | b'\t'))
                .count();
            if len < 4 || rest.get(len) != Some(&bytes[pos]) {
                continue;
            }
            if rest
                .get(len + 1)
                .is_some_and(|b| !b" \t,.;:)]}+|".contains(b))
            {
                continue;
            }
            if found.is_some() {
                return None;
            }
            let tabs = memchr::memchr_iter(b'\t', &rest[..len]).count();
            found = Some((line, len - tabs, tabs));
        }
    }
    let (line, spaces, tabs) = found?;
    let counts = match (spaces, tabs) {
        (0, n) => plural(n, "tab"),
        (n, 0) => plural(n, "space"),
        (s, t) => format!("{}, {}", plural(s, "space"), plural(t, "tab")),
    };
    Some(format!("note: line {line}, quoted whitespace: {counts}"))
}

struct Decl {
    /// The line that the outline shows. It has the name.
    line: usize,
    /// The first line. A Java header, or the attributes and doc comments of a declaration
    /// that `langs` finds, can start above its name.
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
    /// The line after the declaration, where the parser knows it (`langs`).
    end: Option<usize>,
    /// Other names that select it, such as each selector of a CSS selector list.
    aliases: Vec<String>,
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
            end: None,
            aliases: Vec::new(),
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

/// A declaration's line in an outline: `12: text`, one space more for each container around
/// it. A `{` that opens the body or a `;` that ends the line is left out, as it says nothing
/// an outline needs (in code; a Markdown heading is shown as written).
fn outline_line(lines: &[&str], decl: &Decl, extension: &str, numbers: bool) -> String {
    let text = lines[decl.line].trim_end();
    let text = if MARKDOWN.contains(&extension) {
        text
    } else {
        text.strip_suffix('{')
            .or_else(|| text.strip_suffix(';'))
            .map_or(text, str::trim_end)
    };
    let overloads = match decl.overloads.len() {
        0 => String::new(),
        n => format!("  (+{n} overload{})", if n == 1 { "" } else { "s" }),
    };
    let mut entry = " ".repeat(decl.depth);
    if numbers {
        write!(entry, "{}: ", decl.line + 1).expect("writing to a String cannot fail");
    }
    if decl.depth == 0 {
        entry.push_str(text);
    } else {
        entry.extend(text.trim().chars().take(110));
    }
    entry.push_str(&overloads);
    entry
}

/// A note about what the outline can leave out: members, or anything in other languages.
fn outline_note(extension: &str) -> Option<&'static str> {
    match extension {
        "go" => Some("(top level only)"),
        "java" => Some("(types only)"),
        "rs" => None,
        _ if langs::handles(extension) => None,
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
fn find_symbol<'a>(
    declarations: &'a [Decl],
    symbol: &str,
    prefer_top_level: bool,
) -> Vec<(usize, &'a Decl)> {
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
        .filter(|(_, d)| d.name == symbol || d.aliases.contains(&symbol))
        .collect();
    if !prefer_top_level {
        return named;
    }
    let top: Vec<_> = named
        .iter()
        .copied()
        .filter(|(_, d)| d.owner.is_none())
        .collect();
    if !top.is_empty() {
        return top;
    }
    // A type rather than its own members of the same name, such as a C# constructor.
    let paths: Vec<_> = named.iter().map(|(_, d)| qualified(d)).collect();
    let outer: Vec<_> = named
        .iter()
        .copied()
        .filter(|(_, d)| !d.owner.as_ref().is_some_and(|o| paths.contains(o)))
        .collect();
    if outer.is_empty() {
        named
    } else {
        outer
    }
}

/// Whether `line` opens a Rust `impl` block or a Swift `extension` block rather than a type definition.
fn is_extension_block(line: &str, extension: &str) -> bool {
    let mut words = line.split_whitespace();
    match extension {
        "rs" => {
            let mut next = words.next();
            while matches!(next, Some("unsafe" | "default")) {
                next = words.next();
            }
            next.is_some_and(|w| w == "impl" || w.starts_with("impl<"))
        }
        "swift" => {
            let mut next = words.next();
            while matches!(
                next,
                Some(
                    "public"
                        | "private"
                        | "fileprivate"
                        | "internal"
                        | "open"
                        | "package"
                        | "nonisolated"
                )
            ) {
                next = words.next();
            }
            next == Some("extension")
        }
        _ => false,
    }
}

fn source_lines<'a>(lines: impl Iterator<Item = &'a str>, start: usize, numbers: bool) -> String {
    let mut output = String::new();
    for (offset, line) in lines.enumerate() {
        if offset != 0 {
            output.push('\n');
        }
        if numbers {
            write!(output, "{}: ", start + offset + 1).expect("writing to a String cannot fail");
        }
        output.push_str(line);
    }
    output
}

fn line_range(range: &str) -> Result<(usize, usize)> {
    let (start, end) = range
        .split_once([':', '-', ','])
        .ok_or_else(|| input("--lines expects A:B, e.g. --lines 120:180 (inclusive, 1-based)"))?;
    let start = start.parse().map_err(|_| input("invalid range start"))?;
    let end = end.parse().map_err(|_| input("invalid range end"))?;
    if start == 0 || end < start {
        return Err(input("line range must satisfy 1 <= A <= B"));
    }
    Ok((start, end))
}

/// One inclusive, 1-based range. Batch items and unpaged MCP responses only
/// use the selected text. Leave the rest of the file out of their formatting.
fn read_range(
    path: &Path,
    (start, end): (usize, usize),
    tag: bool,
    snapshot: Option<&Document>,
    numbers: bool,
    footer: bool,
) -> Result<Body> {
    let select = |text: &str, normalized: bool| {
        // Skip before normalizing. Only the requested lines need slices, and
        // an empty selected line is distinct from a range past EOF.
        let mut selected = text
            .split_inclusive('\n')
            .take(end)
            .skip(start - 1)
            .peekable();
        if selected.peek().is_none() {
            return Body::text(if text.is_empty() {
                "0 lines".to_owned()
            } else {
                past_end(start, end, text.lines().count())
            });
        }
        let lines = selected.map(|raw| {
            let Some(line) = raw.strip_suffix('\n') else {
                return raw;
            };
            // Match CRLF normalization followed by str::lines for raw CRCRLF.
            let line = line.strip_suffix('\r').unwrap_or(line);
            if normalized {
                line
            } else {
                line.strip_suffix('\r').unwrap_or(line)
            }
        });
        Body {
            text: source_lines(lines, start - 1, numbers),
            file_lines: footer.then(|| range_footer(path, text, end, snapshot.is_some())),
            unnumbered_start: (!numbers).then_some((start, usize::from(tag))),
            ..Default::default()
        }
    };
    if tag {
        let loaded;
        let doc = match snapshot {
            Some(doc) => doc,
            None => {
                loaded = Document::load(path)?;
                &loaded
            }
        };
        let value = crate::files::line_tag(doc, start, end).ok_or_else(|| {
            input(format!(
                "lines {start}:{end} outside the file's {}",
                plural(doc.text.lines().count(), "line")
            ))
        })?;
        let mut body = select(&doc.text, true);
        body.text = format!("tag: {value}\n{}", body.text);
        return Ok(body);
    }
    match snapshot {
        Some(doc) => Ok(select(&doc.text, true)),
        None => with_decoded_text(path, |text| Ok(select(text, false))),
    }
}

/// Use the same decoded text as the range, even if the file changes mid-read.
fn range_footer(path: &Path, text: &str, end: usize, snapshot: bool) -> FileLines {
    const MAX_HINT_BYTES: usize = 256 * 1024;
    let total = text.lines().count();
    let mut file = FileLines { total, note: None };
    if end < total {
        let extension = source_extension(path);
        if outlined(&extension) {
            let small = if snapshot {
                text.len() <= MAX_HINT_BYTES
            } else {
                std::fs::metadata(path).is_ok_and(|meta| meta.len() <= MAX_HINT_BYTES as u64)
            };
            if small {
                file.note = goes_on(text, &extension, end);
            }
        }
    }
    file
}

/// What a range that starts after the last line shows.
fn past_end(start: usize, end: usize, total: usize) -> String {
    format!(
        "0 lines: {start}-{end} is past the end (the file has {})",
        plural(total, "line")
    )
}

const AROUND_MATCHES: usize = 5;

/// Characters on each side of an `--around` match, without `--chars`.
pub const AROUND_CHARS: usize = 300;

/// Longest line `read` shows without `--chars`. Lines this long are data, minified code or
/// SVG paths: in a large repository 48 of 2.9 million lines, holding 93 % of the characters
/// a limit of 1,000 would cut (36 of them in `.svg` files).
pub const LINE_CHARS: usize = 2000;

/// `line` cut to `max` characters, marked with how many were cut, or `None` when it fits.
fn clip_line(line: &str, max: usize) -> Option<String> {
    let (cut, _) = line.char_indices().nth(max)?;
    let rest = line[cut..].chars().count();
    Some(format!("{}… (+{rest} chars)", &line[..cut]))
}

/// Lines longer than `chars` (default `LINE_CHARS`; 0 never) cut, with a note that says how
/// many were cut and how to see them whole. `exact` (`--all`, `--tag`) keeps lines whole
/// unless `--chars` is given.
pub fn clip_body(mut body: Body, chars: Option<usize>, exact: bool, opts: &Opts) -> Body {
    let max = match chars {
        Some(0) => return body,
        Some(max) => max,
        None if exact => return body,
        None => LINE_CHARS,
    };
    // A UTF-8 line cannot have more characters than bytes. Avoid copying
    // every source line just to discover that nothing needed clipping.
    if !body.text.split('\n').any(|line| line.len() > max) {
        return body;
    }
    let mut clipped = 0;
    let mut longest = 0;
    let lines: Vec<String> = body
        .text
        .split('\n')
        .map(|line| match clip_line(line, max) {
            Some(cut) => {
                clipped += 1;
                longest = longest.max(line.len());
                cut
            }
            None => line.to_owned(),
        })
        .collect();
    if clipped == 0 {
        return body;
    }
    body.text = lines.join("\n");
    // A line longer than a page is cut by the page all the same: show the text around a match.
    let around = if longest > RANGE_BUDGET {
        ", or text around a match: --around TEXT"
    } else {
        ""
    };
    let note = format!(
        "{} clipped at {max} chars; whole lines: --chars 0{around}",
        plural(clipped, "line")
    );
    if let Some(file) = &mut body.file_lines {
        file.note = Some(match file.note.take() {
            Some(before) => format!("{before} · {note}"),
            None => note,
        });
    } else if let Some(overview) = &mut body.overview {
        overview.note = Some(note);
        // The pages of `--page N` hold the clipped lines too.
        let whole = body
            .text
            .split_once(&format!("\n{}", paging::OVERVIEW_LINES))
            .and_then(|(_, rest)| rest.split_once('\n'))
            .map_or("", |(_, whole)| whole);
        overview.pages = paging::page_count(whole, overview.lines, opts);
    } else {
        body.text = format!("{}\n{note}", body.text);
    }
    body
}

/// The text around each occurrence of `needle`: for minified files, where one line holds
/// the whole program and line ranges are useless.
pub fn around(
    path: &Path,
    needle: &str,
    chars: usize,
    rev: Option<&str>,
    numbers: Option<bool>,
) -> Result<String> {
    if needle.is_empty() {
        return Err(input("--around needs text to find"));
    }
    let text = match rev {
        Some(rev) => at_revision(path, rev)?.text,
        None => load_text(path)?,
    };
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
        let location = if numbers == Some(false) {
            String::new()
        } else {
            format!(" at line {line}, column {column}")
        };
        let excerpt = format!("{head}{before}{needle}{after}{tail}");
        let excerpt = if numbers == Some(true) {
            let first = line - before.matches('\n').count();
            source_lines(excerpt.split_terminator('\n'), first - 1, true)
        } else {
            excerpt
        };
        parts.push(format!(
            "match {}/{}{location}:\n{excerpt}",
            number + 1,
            starts.len()
        ));
    }
    if starts.len() > AROUND_MATCHES {
        parts.push(format!(
            "… {}; use a longer --around text",
            plural(starts.len() - AROUND_MATCHES, "more match")
        ));
    }
    Ok(parts.join("\n\n"))
}

fn at_revision(path: &Path, rev: &str) -> Result<Document> {
    if rev.is_empty() || rev.starts_with('-') {
        return Err(input("--rev expects a Git revision"));
    }
    let missing = || input(format!("{}: no file at revision {rev}", path.display()));
    // Resolve colon-bearing selectors such as :/message before adding the path separator.
    let resolved;
    let tree = if rev.contains(':') {
        resolved = process::git_exit(
            &[
                "rev-parse".into(),
                "--verify".into(),
                "--end-of-options".into(),
                rev.into(),
            ],
            &[128],
        )?;
        if resolved.code != 0 {
            return Err(missing());
        }
        resolved.text.trim()
    } else {
        rev
    };
    let file = if path.is_absolute() {
        let root = process::git(&["rev-parse".into(), "--show-toplevel".into()])
            .map_err(|_| input("--rev requires a Git working tree"))?;
        let root = Path::new(root.text.trim_end_matches(['\r', '\n']));
        let outside = || input(format!("{} is outside {}", path.display(), root.display()));
        // Git prints the resolved root, so a path through a link (macOS `/var` is
        // `/private/var`) only matches once it is resolved too; the file may be gone.
        let resolved;
        let relative = match path.strip_prefix(root) {
            Ok(relative) => relative,
            Err(_) => {
                // The folder is resolved, not the name: Git tracks a link, not its target.
                let (folder, name) = path.parent().zip(path.file_name()).ok_or_else(outside)?;
                let (_, folder) = crate::mv::resolve_folder(folder).map_err(|_| outside())?;
                let root = std::fs::canonicalize(root).map_err(|_| outside())?;
                resolved = folder.join(name);
                resolved.strip_prefix(&root).map_err(|_| outside())?
            }
        };
        let mut parts = Vec::new();
        for part in relative.components() {
            match part {
                std::path::Component::Normal(name) => parts.push(name.to_string_lossy()),
                std::path::Component::ParentDir if parts.pop().is_none() => {
                    return Err(input("file is outside the Git working tree"));
                }
                _ => {}
            }
        }
        parts.join("/")
    } else {
        format!("./{}", path.to_string_lossy())
    };
    let file = if cfg!(windows) {
        file.replace('\\', "/")
    } else {
        file
    };
    let spec = format!("{tree}:{file}");
    let kind = process::git_exit(&["cat-file".into(), "-t".into(), spec.clone()], &[128])?;
    if kind.text.trim() != "blob" {
        return Err(missing());
    }
    let blob = process::git(&["show".into(), spec, "--".into()])?;
    Document::from_bytes(path, blob.into_bytes())
}

/// Put a declaration's 1-based inclusive `A:B` range once above its unnumbered source.
/// A heading stays outside the source, so paging still counts only file lines.
pub fn compact_heading(body: &mut Body) {
    if let Some((first, 0)) = body.unnumbered_start {
        let last = first + memchr::memchr_iter(b'\n', body.text.as_bytes()).count();
        body.summary = Some(format!("{first}:{last}"));
        body.summary_first = true;
    }
}

/// One declaration (`symbol` or `at`) is compact unless `numbers` chooses a format: its
/// range once, then plain source. A number on every line costs more and says no more.
#[allow(clippy::too_many_arguments)]
pub fn read(
    path: &Path,
    range: Option<&str>,
    tag: bool,
    symbol: Option<&str>,
    at: Option<usize>,
    outline: bool,
    pattern: Option<&str>,
    rev: Option<&str>,
    opts: &Opts,
    numbers: Option<bool>,
) -> Result<Body> {
    let compact = numbers.is_none() && (symbol.is_some() || at.is_some());
    let numbers = if compact { Some(false) } else { numbers };
    let mut body = read_as(
        path, range, tag, symbol, at, outline, pattern, rev, opts, numbers,
    )?;
    if compact {
        compact_heading(&mut body);
    }
    Ok(body)
}

#[allow(clippy::too_many_arguments)]
fn read_as(
    path: &Path,
    range: Option<&str>,
    tag: bool,
    symbol: Option<&str>,
    at: Option<usize>,
    outline: bool,
    pattern: Option<&str>,
    rev: Option<&str>,
    opts: &Opts,
    numbers: Option<bool>,
) -> Result<Body> {
    let line_numbers = numbers.unwrap_or(true);
    let filter = pattern
        .map(Regex::new)
        .transpose()
        .map_err(|e| input(format!("regex parse error: {e}")))?;
    if rev.is_none() && path.is_dir() {
        if !outline {
            return Err(input(format!(
                "{}: is a directory; use --outline to list its declarations",
                crate::files::display(path)
            )));
        }
        return outline_dir(path, filter.as_ref(), line_numbers);
    }
    let snapshot = rev.map(|rev| at_revision(path, rev)).transpose()?;
    if let Some(range) = range {
        let (start, end) = line_range(range)?;
        // A finite MCP budget can still trigger paging after the read, even
        // with all=true. Unbounded plain output never renders a file footer.
        let footer = !opts.all || opts.json || opts.budget != usize::MAX;
        return read_range(
            path,
            (start, end),
            tag,
            snapshot.as_ref(),
            line_numbers,
            footer,
        );
    }
    let text = match snapshot {
        Some(doc) => doc.text,
        None => load_text(path)?,
    };
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let extension = extension.as_str();
    if symbol.is_none() && at.is_none() && !outline {
        // Only the views below need the declarations.
        if opts.all && numbers.is_none() {
            return Ok(Body::text(text));
        }
        // Explicit formatting or a page selects source directly, without an overview.
        if opts.page.is_some() || numbers.is_some() {
            let total = text.lines().count();
            let text = if line_numbers {
                source_lines(text.lines(), 0, true)
            } else {
                // The pager adds the final newline. Keep all actual blank lines.
                let mut text = text;
                if text.ends_with('\n') {
                    text.pop();
                }
                text
            };
            return Ok(Body {
                text,
                file_lines: Some(FileLines { total, note: None }),
                unnumbered_start: (!line_numbers && total > 0).then_some((1, 0)),
                ..Default::default()
            });
        }
        if text.len() <= opts.budget || text.chars().nth(opts.budget).is_none() {
            return Ok(Body::text(text));
        }
        // A file over the page but within the slack prints whole, as it is: an outline and a
        // second call for the rest would cost more.
        if opts.slack > 0
            && text
                .chars()
                .nth(opts.budget.saturating_add(opts.slack) - 1)
                .is_none()
        {
            return Ok(Body::text(text));
        }
    }
    let lines: Vec<_> = text.lines().collect();
    let places = places(&lines, extension);
    let declarations = declarations(&lines, &places, extension);
    if let Some(symbol) = symbol {
        let plain = match extension {
            "rs" => without_raw(symbol),
            _ => symbol.to_owned(),
        };
        // A literal name first (a heading such as `Issue #2`), then `name#N`.
        let direct = find_symbol(&declarations, &plain, true);
        let (base, occurrence) = if direct.is_empty() {
            split_occurrence(&plain)
        } else {
            (plain.as_str(), None)
        };
        let mut hits = if occurrence.is_some() {
            find_symbol(&declarations, base, true)
        } else {
            direct
        };
        let mut note = None;
        if let Some(n) = occurrence {
            if n == 0 || n > hits.len() {
                return Err(input(format!(
                    "{}: {base:?} has {}, so #{n} does not exist",
                    crate::files::display(path),
                    plural(hits.len(), "declaration")
                )));
            }
            hits = vec![hits[n - 1]];
        } else if hits.len() > 1 {
            // Prefer the type definition over its Rust `impl` or Swift `extension` blocks.
            let mut primary = Vec::new();
            let mut extras = Vec::new();
            for (pos, &(idx, decl)) in hits.iter().enumerate() {
                if is_extension_block(lines[decl.line], extension) {
                    extras.push((pos + 1, decl.line + 1));
                } else {
                    primary.push((idx, decl));
                }
            }
            if primary.len() == 1 && !extras.is_empty() {
                let kind = if extension == "swift" {
                    "extension"
                } else {
                    "impl"
                };
                let refs = extras
                    .iter()
                    .take(4)
                    .map(|(n, line)| format!("L{line} ({base}#{n})"))
                    .collect::<Vec<_>>()
                    .join(", ");
                let more = extras.len().saturating_sub(4);
                let suffix = if more > 0 {
                    format!(", +{more} more")
                } else {
                    String::new()
                };
                note = Some(format!("also {kind} at {refs}{suffix}"));
                hits = primary;
            }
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
        return Ok(Body {
            text: source_lines(lines[first..end].iter().copied(), first, line_numbers),
            file_lines: Some(FileLines {
                total: lines.len(),
                note,
            }),
            unnumbered_start: (!line_numbers).then_some((first + 1, 0)),
            ..Default::default()
        });
    }
    if let Some(line) = at {
        if lines.is_empty() {
            return Err(input(format!(
                "{}: file is empty, so line {line} does not exist",
                crate::files::display(path)
            )));
        }
        if line == 0 || line > lines.len() {
            return Err(input(format!(
                "{}: line {line} falls outside 1..={}",
                crate::files::display(path),
                lines.len()
            )));
        }
        let (first, end) = enclosing(&lines, &places, &declarations, line - 1, extension)
            .ok_or_else(|| {
                input(format!(
                    "{}: line {line} is not inside a declaration; use --lines A:B",
                    crate::files::display(path)
                ))
            })?;
        return Ok(Body {
            text: source_lines(lines[first..end].iter().copied(), first, line_numbers),
            unnumbered_start: (!line_numbers).then_some((first + 1, 0)),
            file_lines: Some(FileLines {
                total: lines.len(),
                note: None,
            }),
            ..Default::default()
        });
    }
    let listing = if !outline && filter.is_none() && auto_source(extension) {
        declarations
            .iter()
            .map(|decl| automatic_entry(&lines, decl, extension))
            .collect()
    } else {
        outline_entries(
            &lines,
            &declarations,
            extension,
            filter.as_ref(),
            line_numbers,
        )
    };
    let count = listing.len();
    // A page that starts among the members of a top-level declaration repeats it.
    let heads = listing
        .iter()
        .filter(|line| !line.starts_with(' '))
        .cloned()
        .collect();
    let listing = listing.join("\n");
    let note = outline_note(extension);
    if outline {
        let text = match note {
            Some(note) if !listing.is_empty() => format!("{note}\n{listing}"),
            Some(note) if filter.is_none() && !text.trim().is_empty() => {
                format!("0 declarations\n{note}")
            }
            _ => listing,
        };
        return Ok(Body {
            text,
            summary: Some(plural(count, "declaration")),
            heads,
            ..Default::default()
        });
    }
    let whole = source_lines(lines.iter().copied(), 0, true);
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
    let pages = paging::page_count(&whole, lines.len(), opts);
    Ok(Body {
        text: format!(
            "Outline:\n{outline_text}{outline_hint}\nFirst lines (use --lines A:B or --symbol NAME):\n{whole}"
        ),
        overview: Some(Overview {
            pages,
            lines: lines.len(),
            note: None,
        }),
        ..Default::default()
    })
}

/// When 1-based line `last`, the end of a range, lies inside a declaration that goes on
/// below it: `NAME continues to line N`, so the next read can take the rest at once.
fn goes_on(text: &str, extension: &str, last: usize) -> Option<String> {
    let lines: Vec<_> = text.lines().collect();
    let places = places(&lines, extension);
    let declarations = declarations(&lines, &places, extension);
    let mut best: Option<(usize, usize)> = None;
    for (index, _) in declarations.iter().enumerate() {
        let (first, end) = block(&lines, &places, &declarations, index, extension);
        let inside = first < last && last < end;
        if inside && best.is_none_or(|(_, best_end)| end - first < best_end) {
            best = Some((index, end - first));
        }
    }
    let (index, _) = best?;
    let (_, end) = block(&lines, &places, &declarations, index, extension);
    Some(format!(
        "{} continues to line {end}",
        qualified(&declarations[index])
    ))
}

/// The narrowest declaration block `(first, end)` enclosing 0-based `target`.
fn enclosing(
    lines: &[&str],
    places: &[Place],
    declarations: &[Decl],
    target: usize,
    extension: &str,
) -> Option<(usize, usize)> {
    let mut best: Option<((usize, usize), usize, usize, usize)> = None;
    for (idx, decl) in declarations.iter().enumerate() {
        let (first, end) = block(lines, places, declarations, idx, extension);
        if target < first || target >= end {
            continue;
        }
        let span = end - first;
        let better = best.is_none_or(|(_, best_span, best_depth, best_line)| {
            span < best_span
                || (span == best_span
                    && (decl.depth > best_depth
                        || (decl.depth == best_depth && decl.line > best_line)))
        });
        if better {
            best = Some(((first, end), span, decl.depth, decl.line));
        }
    }
    best.map(|(range, _, _, _)| range)
}

/// Declarations of `name` in `text`, as (0-based line, qualified name), using the same
/// detection as `symbol` and `--outline`. Empty for a source type the outline does not know.
pub(crate) fn declared(text: &str, path: &Path, name: &str) -> Vec<(usize, String)> {
    let extension = source_extension(path);
    let extension = extension.as_str();
    if !outlined(extension) {
        return Vec::new();
    }
    let name = if extension == "rs" {
        Cow::Owned(without_raw(name))
    } else {
        Cow::Borrowed(name)
    };
    let lines: Vec<_> = text.lines().collect();
    let positions = places(&lines, extension);
    let declarations = declarations(&lines, &positions, extension);
    find_symbol(&declarations, &name, false)
        .into_iter()
        .map(|(_, decl)| (decl.line, qualified(decl)))
        .collect()
}

/// A declaration as `diff --semantic` compares it, found with the same rules as `--outline`.
pub(crate) struct DeclSpan {
    /// The qualified name, such as `Server.start`.
    pub name: String,
    /// The 0-based line that names it.
    pub line: usize,
    /// Its block, 0-based and with an exclusive end, as `--symbol` reads it.
    pub first: usize,
    pub end: usize,
    /// Containers around it: 0 at top level.
    pub depth: usize,
    /// The line that names it, trimmed, without a `{` or `;` at its end: the signature as far
    /// as the outline knows it.
    pub header: String,
}

/// The declarations of `text`, which is the content of `path` (only its extension counts).
/// `None` for a file type that the outline has no rules for.
pub(crate) fn declaration_spans(text: &str, path: &Path) -> Option<Vec<DeclSpan>> {
    let extension = source_extension(path);
    let extension = extension.as_str();
    if !outlined(extension) {
        return None;
    }
    let lines: Vec<&str> = text.lines().collect();
    let places = places(&lines, extension);
    let declarations = declarations(&lines, &places, extension);
    Some(
        declarations
            .iter()
            .enumerate()
            .map(|(index, decl)| {
                let (first, end) = block(&lines, &places, &declarations, index, extension);
                let text = lines[decl.line].trim();
                let header = text
                    .strip_suffix('{')
                    .or_else(|| text.strip_suffix(';'))
                    .map_or(text, str::trim_end);
                DeclSpan {
                    name: qualified(decl),
                    line: decl.line,
                    first: first.min(decl.line),
                    end: end.max(decl.line + 1),
                    depth: decl.depth,
                    header: header.to_owned(),
                }
            })
            .collect(),
    )
}

#[derive(Default)]
struct SymbolMatches {
    locations: Vec<String>,
    unique_body: Option<String>,
    unreadable: Vec<(std::path::PathBuf, crate::Error)>,
}

/// Whether the outline has rules for source files with this extension.
fn outlined(extension: &str) -> bool {
    matches!(extension, "rs" | "go" | "java")
        || SCRIPTS.contains(&extension)
        || PYTHON.contains(&extension)
        || langs::handles(extension)
}

fn source_extension(path: &std::path::Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn auto_source(extension: &str) -> bool {
    outlined(extension) && !matches!(extension, "md" | "mdx" | "markdown")
}

/// Whether a file with this name is source code that has an outline.
pub(crate) fn is_source(path: &Path) -> bool {
    auto_source(&source_extension(path))
}

/// A file under another command's heading, in `room` characters: whole and numbered when it
/// fits (or with `all`), else the default view of `read` and the command for the rest.
pub(crate) fn inline_view(path: &Path, text: &str, room: usize, all: bool) -> Result<String> {
    let whole = source_lines(text.lines(), 0, true);
    if all || paging::fits_plain(&whole, room, false) {
        return Ok(whole);
    }
    // Below the file's own size, so `read` answers with its outline and first lines, and
    // with space for the command that replaces its footer.
    let name = quoted(&crate::files::display(path));
    let opts = Opts {
        budget: room
            .saturating_sub(name.chars().count() + 40)
            .min(text.chars().count().saturating_sub(1)),
        json: false,
        page: None,
        all: false,
        slack: 0,
    };
    let body = read(
        path, None, false, None, None, false, None, None, &opts, None,
    )?;
    let body = clip_body(body, None, false, &opts);
    let view = paging::render(&body, &opts).map_err(input)?.text;
    let view = view.trim_end();
    let (view, footer) = view.rsplit_once('\n').unwrap_or((view, ""));
    // The footer's `--page 1` would name a page of this command.
    let shown = footer.split(" · ").next().unwrap_or_default();
    let rest = shown
        .split_once("lines 1-")
        .and_then(|(_, range)| range.split_once(" of "))
        .and_then(|(last, total)| Some((last.parse::<usize>().ok()?, total)));
    let rest = match rest {
        // A last line that the page cut comes again, whole.
        Some((last, total)) => {
            let line = text.lines().nth(last.saturating_sub(1)).unwrap_or_default();
            let cut = !view.ends_with(&format!("{last}: {line}"));
            format!("--lines {}:{total}", last + usize::from(!cut))
        }
        None => "--all".into(),
    };
    Ok(format!("{view}\n{shown} · rest: bykit read {name} {rest}"))
}

/// A path as a shell argument, quoted when a POSIX shell or PowerShell would change it.
pub(crate) fn quoted(path: &str) -> String {
    let changed = |c: char| c.is_whitespace() || "()$&;'\"[]{}*?!`|<>,".contains(c);
    if !path.starts_with(['#', '~', '@']) && !path.contains(changed) {
        path.to_owned()
    } else if !path.contains('\'') {
        format!("'{path}'")
    } else if !path.contains(['"', '$', '`', '!', '\\']) {
        // Both shells read this the same way.
        format!("\"{path}\"")
    } else {
        format!("'{}'", path.replace('\'', r"'\''"))
    }
}

/// One-line functions can contain their entire body. Keep their location
/// and symbol so one long entry cannot crowd out the rest of a preview.
fn automatic_entry(lines: &[&str], decl: &Decl, extension: &str) -> String {
    let entry = outline_line(lines, decl, extension, true);
    if entry.chars().nth(160).is_some() {
        format!("{}: {}", decl.line + 1, qualified(decl))
    } else {
        entry
    }
}

/// Only unscoped MCP reads of code. Leave specific ranges, prose, data and CLI reads alone.
pub(crate) fn focus_source(path: &Path, text: &mut String, threshold: usize) {
    if text.len() <= threshold || text.chars().nth(threshold).is_none() {
        return;
    }
    let extension = source_extension(path);
    if !auto_source(&extension) {
        return;
    }
    let lines: Vec<_> = text.lines().collect();
    let found = declarations(&lines, &places(&lines, &extension), &extension);
    if found.is_empty() {
        return;
    }
    let mut preview = format!(
        "Source outline ({} lines). Use symbol with a name, lines A:B, or full:true for the file.",
        lines.len()
    );
    if let Some(note) = outline_note(&extension) {
        write!(preview, " {note}").unwrap();
    }
    let header = preview.len();
    for decl in &found {
        preview.push('\n');
        preview.push_str(&automatic_entry(&lines, decl, &extension));
    }
    // Dense files can be almost all declarations. Try a symbol index
    // before giving up on the outline, retaining signatures if cheaper.
    if preview.len() >= text.len() / 2 {
        let mut index = preview[..header].to_owned();
        for decl in &found {
            write!(index, "\n{}: {}", decl.line + 1, qualified(decl)).unwrap();
        }
        if index.len() < preview.len() {
            preview = index;
        }
    }
    if preview.len() < text.len() && preview.chars().count() < text.chars().count() {
        *text = preview;
    }
}

fn scan_symbols(paths: &[std::path::PathBuf], name: &str, body: bool) -> SymbolMatches {
    let mut matches = SymbolMatches::default();
    for path in paths {
        let extension = source_extension(path);
        let extension = extension.as_str();
        let name = if extension == "rs" {
            Cow::Owned(without_raw(name))
        } else {
            Cow::Borrowed(name)
        };
        let found = with_decoded_text(path, |raw| {
            let text = if raw.contains("\r\r\n") {
                Cow::Owned(raw.replace("\r\n", "\n"))
            } else {
                Cow::Borrowed(raw)
            };
            let lines: Vec<_> = text.lines().collect();
            let positions = places(&lines, extension);
            let declarations = declarations(&lines, &positions, extension);
            let hits = find_symbol(&declarations, &name, false);
            let keep_body = body && matches.locations.is_empty() && hits.len() == 1;
            Ok(hits
                .into_iter()
                .map(|(index, declaration)| {
                    let (start, end) = block(&lines, &positions, &declarations, index, extension);
                    let location = format!(
                        "{}:{}-{} {}",
                        crate::files::display(path),
                        start + 1,
                        end,
                        qualified(declaration)
                    );
                    let text = keep_body
                        .then(|| source_lines(lines[start..end].iter().copied(), start, true));
                    (location, text)
                })
                .collect::<Vec<_>>())
        });
        match found {
            Ok(found) => {
                for (location, text) in found {
                    matches.unique_body = text;
                    matches.locations.push(location);
                }
            }
            Err(error) => matches.unreadable.push((path.clone(), error)),
        }
    }
    matches
}

pub fn symbol(
    paths: &[std::path::PathBuf],
    name: &str,
    body: bool,
    deadline: Option<std::time::Duration>,
) -> Result<Body> {
    if name.trim().is_empty() {
        return Err(input("symbol needs a declaration name"));
    }
    let needle = name
        .rsplit(['.', ':'])
        .find(|part| !part.is_empty())
        .unwrap_or(name);
    let needle = needle
        .strip_prefix("r#")
        .filter(|part| !part.is_empty())
        .unwrap_or(needle);
    let (paths, mut skipped, mut partial) =
        crate::search::declaration_candidates(needle, paths, deadline, |path| {
            outlined(&source_extension(path))
        })?;
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(8)
        .min(paths.len().div_ceil(64).max(1));
    let matches = if workers == 1 {
        vec![scan_symbols(&paths, name, body)]
    } else {
        // Contiguous chunks retain the walk's deterministic path order.
        std::thread::scope(|scope| {
            paths
                .chunks(paths.len().div_ceil(workers))
                .map(|paths| scope.spawn(move || scan_symbols(paths, name, body)))
                .collect::<Vec<_>>()
                .into_iter()
                .map(|worker| worker.join().expect("symbol worker"))
                .collect()
        })
    };
    let mut locations = Vec::new();
    let mut unique_body = None;
    for matches in matches {
        if !matches.locations.is_empty() && locations.is_empty() {
            unique_body = matches.unique_body;
        }
        locations.extend(matches.locations);
        for (path, error) in matches.unreadable {
            skipped.add_path(&path, error.message);
        }
    }
    let total = locations.len();
    partial.extend(skipped.note());
    let partial = (!partial.is_empty()).then(|| partial.join(" · "));
    let mut text = if locations.is_empty() {
        format!("no declarations for {name:?}")
    } else {
        locations.join("\n")
    };
    if let Some(body) = unique_body.filter(|_| total == 1 && partial.is_none()) {
        text.push('\n');
        text.push_str(&body);
    }
    if let Some(note) = partial.as_ref().filter(|_| deadline.is_none()) {
        text.insert_str(0, &format!("({note})\n"));
    }
    Ok(Body {
        text,
        total: Some(total),
        summary: Some(plural(total, "declaration")),
        partial,
        ..Default::default()
    })
}

fn outline_entries(
    lines: &[&str],
    found: &[Decl],
    extension: &str,
    filter: Option<&Regex>,
    numbers: bool,
) -> Vec<String> {
    found
        .iter()
        .filter_map(|decl| {
            // Match the same declarations regardless of how their locations are displayed.
            if let Some(re) = filter {
                let entry = outline_line(lines, decl, extension, true);
                if !re.is_match(&entry) {
                    return None;
                }
                if numbers {
                    return Some(entry);
                }
            }
            Some(outline_line(lines, decl, extension, numbers))
        })
        .collect()
}

/// Outlines of every readable text file under `dir`, optionally filtered by `filter`.
fn outline_dir(dir: &Path, filter: Option<&Regex>, numbers: bool) -> Result<Body> {
    let (sources, mut skipped) = crate::search::walk_and_skip(&[dir.to_path_buf()])?;
    let mut out = Vec::new();
    let mut counted = Vec::new();
    let mut heads = std::collections::BTreeSet::new();
    for source in sources {
        let bytes = match std::fs::read(&source) {
            Ok(bytes) => bytes,
            Err(e) => {
                skipped.add_path(&source, e);
                continue;
            }
        };
        if bytes.contains(&0) {
            continue;
        }
        let Ok(text) = std::str::from_utf8(&bytes) else {
            continue;
        };
        let extension = source
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let lines: Vec<_> = text.lines().collect();
        let places = places(&lines, &extension);
        let found = declarations(&lines, &places, &extension);
        let matched = outline_entries(&lines, &found, &extension, filter, numbers);
        if !matched.is_empty() {
            let name = crate::files::display(&source);
            heads.insert(name.clone());
            counted.push((name.clone(), matched.len()));
            out.push(name);
            out.extend(matched);
        }
    }
    let text = out.join("\n");
    let count = counted.iter().map(|(_, count)| count).sum();
    let summary = format!(
        "{} in {}",
        plural(count, "declaration"),
        plural(counted.len(), "file")
    );
    let head = format!(
        "{summary}, {} with --all",
        paging::approx_chars(text.chars().count())
    );
    Ok(Body {
        text,
        summary: Some(summary),
        partial: skipped.note(),
        index: Some(crate::search::index_of(&counted, head, false, true)),
        heads,
        ..Default::default()
    })
}

mod blocks;
pub(crate) mod changes;
mod langs;
mod many;
mod outline;
#[cfg(test)]
#[path = "tests.rs"]
mod outline_tests;
mod scan;

#[cfg(test)]
pub(crate) use blocks::Block;
pub(crate) use blocks::{enclosing_blocks, BlockAt};
pub use many::{
    expanded, is_name, is_pattern, matched, read_many, read_symbols, specs, unread_error, NOT_READ,
    RANGE_BUDGET,
};
use outline::declarations;
#[cfg(test)]
use scan::element;
use scan::{
    after_attributes, block, is_word, places, Place, Scan, MARKDOWN, MARKUP, PYTHON, SCRIPTS,
};
