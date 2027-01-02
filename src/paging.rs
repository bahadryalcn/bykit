use crate::output::Rendered;
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// At the default page size, matching lines of `find` and a file read without a chosen view
/// print whole up to this many characters: a call for the rest costs more.
pub const WHOLE_CHARS: usize = 12_000;

/// Paging options shared by every command.
pub struct Opts {
    pub budget: usize,
    pub json: bool,
    pub page: Option<usize>,
    pub all: bool,
    /// Extra room for a result to print whole on one page: cutting it close to its end
    /// would save less than the call for the next page costs. 0: none.
    pub slack: usize,
}

/// First page of a long file: an outline and its first lines. The footer reads
/// `outline + lines 1-K of N · full text: --page 1 (P pages)`, K the last line it shows.
pub struct Overview {
    /// The page count of the whole file, numbered.
    pub pages: usize,
    /// The file's line count.
    pub lines: usize,
    /// Added at the end of the footer, such as how many lines were clipped.
    pub note: Option<String>,
}

/// The line above the file's own lines in an overview.
pub const OVERVIEW_LINES: &str = "First lines (";

/// A view of numbered file lines (`N: text`): every page, also a single one, ends with
/// `lines A-B of N`, the first and last line it shows and the file's line count.
#[derive(Clone)]
pub struct FileLines {
    pub total: usize,
    /// Added to that line, such as how many lines were clipped.
    pub note: Option<String>,
}

/// A command result before paging.
#[derive(Default)]
pub struct Body {
    pub text: String,
    /// Footer summary, e.g. `412 matches in 63 files`.
    pub summary: Option<String>,
    pub total: Option<usize>,
    /// Set when a scan stopped early; the page count is then a lower bound.
    pub partial: Option<String>,
    pub overview: Option<Overview>,
    /// Print `summary` as the first line of every page instead of in the footer, so a reader
    /// sees the totals without paging to the end.
    pub summary_first: bool,
    /// Lines above the first page of a result that has more than one: an overview of all of
    /// it, at most the given number of characters.
    pub index: Option<Box<dyn Fn(usize) -> String>>,
    /// Lines that start a group, such as each file's path in `find`: a page that starts
    /// inside a group repeats its first line, so every line on it has its file.
    pub heads: BTreeSet<String>,
    /// Sorted starting line indexes of declaration blocks. Ordinary text leaves this empty.
    pub units: Vec<usize>,
    /// Set for source lines of one file: see `FileLines`.
    pub file_lines: Option<FileLines>,
    /// (First source line, number of header lines) for contiguous unnumbered source.
    pub unnumbered_start: Option<(usize, usize)>,
    /// More fields of the `--json` object, such as the changed places of `edit`.
    pub fields: Option<serde_json::Map<String, Value>>,
}

impl Body {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Default::default()
        }
    }
}

#[inline]
fn char_count(text: &str) -> usize {
    if text.is_ascii() {
        text.len()
    } else {
        text.chars().count()
    }
}

// Characters a char occupies in the final output (JSON escapes grow some of them).
fn cost(c: char, json: bool) -> usize {
    if !json {
        return 1;
    }
    match c {
        '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
        c if (c as u32) < 0x20 => 6,
        _ => 1,
    }
}

#[inline]
fn cost_str(text: &str, json: bool) -> usize {
    if !json {
        return char_count(text);
    }
    text.chars().map(|c| cost(c, true)).sum()
}

fn clip(line: &str, cap: usize, json: bool) -> String {
    if cost_str(line, json) <= cap {
        return line.to_owned();
    }
    let mut used = 1;
    let mut out = String::new();
    for c in line.chars() {
        if used + cost(c, json) > cap {
            break;
        }
        used += cost(c, json);
        out.push(c);
    }
    out.push('…');
    out
}

// Pages break only between lines; a line longer than a page is clipped, never split. The
// first page holds `first` characters, the others `cap`.
fn paginate(
    lines: &[&str],
    heads: &BTreeSet<String>,
    units: &[usize],
    first: usize,
    cap: usize,
    json: bool,
) -> Vec<Vec<String>> {
    let sep = if json { 2 } else { 1 };
    let mut pages: Vec<Vec<String>> = Vec::new();
    let mut current: Vec<String> = Vec::new();
    let mut used = 0;
    let mut head = None;
    for (at, line) in lines.iter().enumerate() {
        let whole = clip(line, cap, json);
        let is_head = !heads.is_empty() && heads.contains(*line);
        // A group's first line goes to the next page with the line after it.
        let leading = heads.contains(*line);
        let start = at + usize::from(leading);
        let next = match lines.get(at + 1) {
            Some(next) if is_head && !heads.contains(*next) => sep + cost_str(next, json).min(cap),
            _ => 0,
        };
        let next = units
            .binary_search(&start)
            .ok()
            .filter(|_| start < lines.len())
            .and_then(|index| {
                let stop = units.get(index + 1).copied().unwrap_or(lines.len());
                let group = lines[start..stop.min(lines.len())]
                    .iter()
                    .take_while(|line| !heads.contains(**line))
                    .map(|line| cost_str(line, json) + sep)
                    .sum::<usize>();
                let heading = if leading { Some(*line) } else { head };
                let heading = heading.map_or(0, |head| cost_str(head, json) + sep);
                (group + heading <= cap).then(|| {
                    if leading {
                        group
                    } else {
                        group.saturating_sub(cost_str(&whole, json) + sep)
                    }
                })
            })
            .unwrap_or(next);
        let room = if pages.is_empty() { first } else { cap };
        if !current.is_empty() && used + sep + cost_str(&whole, json) + next > room {
            if !units.is_empty()
                && current.len() > 1
                && current.last().is_some_and(|line| line == "--")
            {
                current.pop();
            }
            pages.push(std::mem::take(&mut current));
            used = 0;
            // The page starts inside a group: its first line comes again, if both fit.
            if let Some(head) = head.filter(|_| !is_head) {
                let head = clip(head, cap, json);
                let head_cost = cost_str(&head, json);
                if head_cost + sep + cost_str(&whole, json) <= cap {
                    used = head_cost;
                    current.push(head);
                }
            }
        }
        if is_head {
            head = Some(*line);
        }
        let room = if pages.is_empty() { first } else { cap };
        let line = if room < cap {
            clip(line, room, json)
        } else {
            whole
        };
        let line_cost = cost_str(&line, json);
        used += line_cost + if current.is_empty() { 0 } else { sep };
        current.push(line);
    }
    pages.push(current);
    pages
}

// The overview keeps as many leading lines as fit; a last line that does not is clipped.
fn first_lines(lines: &[&str], cap: usize, json: bool) -> Vec<String> {
    let sep = if json { 2 } else { 1 };
    let mut shown: Vec<String> = Vec::new();
    let mut used = 0;
    for line in lines {
        let extra = if shown.is_empty() { 0 } else { sep };
        let line_cost = cost_str(line, json);
        if used + extra + line_cost <= cap {
            used += extra + line_cost;
            shown.push((*line).to_owned());
        } else {
            let room = cap.saturating_sub(used + extra);
            if room >= 20 {
                shown.push(clip(line, room, json));
            }
            break;
        }
    }
    shown
}

fn raw(lines: &[String]) -> usize {
    lines.iter().map(|l| char_count(l)).sum::<usize>() + lines.len().saturating_sub(1)
}

fn encode(value: &str, page: Value, pages: usize, body: &Body, saved: usize, json: bool) -> String {
    if !json {
        return value.to_owned();
    }
    let mut object =
        json!({"output": value, "page": page, "pages": pages, "truncatedChars": saved});
    if let Some(total) = body.total {
        object["total"] = total.into();
    }
    if body.partial.is_some() {
        object["partial"] = true.into();
    }
    for (key, value) in body.fields.iter().flatten() {
        object[key] = value.clone();
    }
    object.to_string()
}

/// The summary line that heads every page, if the body asks for one.
fn lead(body: &Body) -> Option<&str> {
    body.summary.as_deref().filter(|_| body.summary_first)
}

/// The first and last line number of numbered lines (`N: text`).
fn span(lines: &[String]) -> Option<(usize, usize)> {
    let number = |line: &String| {
        let (digits, _) = line.split_once(": ")?;
        digits.parse::<usize>().ok()
    };
    let first = lines.iter().find_map(number)?;
    let last = lines.iter().rev().find_map(number)?;
    Some((first, last))
}

/// `lines A-B of N`, with the note of `FileLines`.
fn lines_line(file: &FileLines, span: Option<(usize, usize)>) -> String {
    let mut line = match span {
        Some((first, last)) => format!("lines {first}-{last} of {}", file.total),
        None => format!("0 lines of {}", file.total),
    };
    if let Some(note) = &file.note {
        line.push_str(" · ");
        line.push_str(note);
    }
    line
}

fn footer(page: usize, pages: usize, body: &Body, shown: Option<(usize, usize)>) -> String {
    let lower = if body.partial.is_some() { "≥" } else { "" };
    let mut parts = vec![format!("page {page}/{lower}{pages}")];
    if !body.summary_first {
        parts.extend(body.summary.clone());
    }
    if let Some(file) = &body.file_lines {
        parts.push(lines_line(file, shown));
    }
    parts.extend(body.partial.clone());
    if page < pages {
        parts.push(format!("next: --page {}", page + 1));
    }
    parts.join(" · ")
}

// A final empty source line is significant for unnumbered output.
fn body_text(body: &Body) -> &str {
    if body.unnumbered_start.is_some() {
        &body.text
    } else {
        body.text.strip_suffix('\n').unwrap_or(&body.text)
    }
}

fn lines_of(body: &Body) -> Vec<&str> {
    let text = body_text(body);
    if text.is_empty() && body.unnumbered_start.is_none() {
        Vec::new()
    } else {
        text.split('\n').collect()
    }
}

/// A nested path tree must fit without splitting a parent from its children.
/// Use the same single-page check as layout_at, reserving the JSON envelope
/// for the full budget (the caller may have reserved space for a warning).
pub(crate) fn fits_plain(text: &str, budget: usize, json: bool) -> bool {
    let frame = if json {
        encode(
            "",
            json!(usize::MAX),
            usize::MAX,
            &Body::default(),
            usize::MAX,
            true,
        )
        .len()
    } else {
        0
    };
    cost_str(text, json) < budget.saturating_sub(frame)
}

/// How a body is shown.
struct Layout {
    pages: Vec<Vec<String>>,
    /// The body fits whole: one page without a footer.
    single: bool,
    /// The lines of the body's index above the first page.
    index: Vec<String>,
}

// Pages for a body, or one page when it fits whole, also within the slack.
fn layout(body: &Body, opts: &Opts, lines: &[&str]) -> Layout {
    let wide = opts.budget.saturating_add(opts.slack);
    if opts.slack > 0
        && body.overview.is_none()
        && lines.iter().map(|l| cost_str(l, opts.json)).sum::<usize>() < wide
    {
        let whole = layout_at(body, wide, opts.json, lines);
        if whole.pages.len() == 1 {
            return whole;
        }
    }
    layout_at(body, opts.budget, opts.json, lines)
}

fn layout_at(body: &Body, budget: usize, json: bool, lines: &[&str]) -> Layout {
    let sep = if json { 2 } else { 1 };
    let total_cost: usize = lines.iter().map(|l| cost_str(l, json)).sum::<usize>()
        + lines.len().saturating_sub(1) * sep;
    let frame = if json {
        encode("", json!(total_cost), total_cost, body, total_cost, true)
            .chars()
            .count()
    } else {
        0
    } + lead(body).map_or(0, |line| cost_str(line, json) + sep);
    // The widest `lines A-B of N` line, below a single page.
    let file_line = body.file_lines.as_ref().map_or(0, |file| {
        cost_str(&lines_line(file, Some((file.total, file.total))), json) + sep
    });
    if body.partial.is_none() && body.overview.is_none() && frame + file_line + total_cost < budget
    {
        return Layout {
            pages: vec![lines.iter().map(|l| (*l).to_owned()).collect()],
            single: true,
            index: Vec::new(),
        };
    }
    let footer_cost = |pages: usize| match &body.overview {
        Some(overview) => cost_str(&overview_footer(overview, usize::MAX), json) + sep,
        None => {
            let widest = body
                .file_lines
                .as_ref()
                .map(|file| (file.total, file.total));
            cost_str(&footer(pages, pages + 1, body, widest), json) + sep
        }
    };
    // The footer grows with the page count's digits, which depends on the page size.
    let mut reserve = footer_cost(1);
    loop {
        let cap = budget.saturating_sub(1 + frame + reserve).max(1);
        if body.overview.is_some() {
            return Layout {
                pages: vec![first_lines(lines, cap, json)],
                single: false,
                index: Vec::new(),
            };
        }
        let mut pages = paginate(lines, &body.heads, &body.units, cap, cap, json);
        let mut index = Vec::new();
        // The index takes at most half of the first page; the rest starts the result.
        if let (Some(make), true) = (&body.index, pages.len() > 1) {
            let text = make(cap / 2);
            index = first_lines(&text.split('\n').collect::<Vec<_>>(), cap / 2, json);
            let used = index.iter().map(|l| cost_str(l, json) + sep).sum::<usize>();
            pages = paginate(
                lines,
                &body.heads,
                &body.units,
                cap.saturating_sub(used).max(1),
                cap,
                json,
            );
        }
        let need = footer_cost(pages.len());
        if need <= reserve {
            return Layout {
                pages,
                single: false,
                index,
            };
        }
        reserve = need;
    }
}

/// The footer of an overview, when it shows the file up to line `last`.
fn overview_footer(overview: &Overview, last: usize) -> String {
    let pages = overview.pages;
    let range = if last == 0 {
        "first lines".into()
    } else {
        format!("lines 1-{} of {}", last.min(overview.lines), overview.lines)
    };
    let mut footer = format!(
        "outline + {range} · full text: --page 1 ({pages} page{})",
        if pages == 1 { "" } else { "s" }
    );
    if let Some(note) = &overview.note {
        footer.push_str(" · ");
        footer.push_str(note);
    }
    footer
}

/// The pages of numbered file lines (`FileLines` of `total` lines) at `opts`. `--page N`
/// has no slack, so neither has this count.
pub fn page_count(text: &str, total: usize, opts: &Opts) -> usize {
    let body = Body {
        text: text.to_owned(),
        file_lines: Some(FileLines { total, note: None }),
        ..Default::default()
    };
    layout_at(&body, opts.budget, opts.json, &lines_of(&body))
        .pages
        .len()
}

pub fn approx_chars(chars: usize) -> String {
    let rounded = if chars >= 1000 {
        (chars + 50) / 100 * 100
    } else {
        chars
    };
    let digits = rounded.to_string();
    let mut grouped = String::new();
    for (index, c) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    format!("~{grouped} char{}", if chars == 1 { "" } else { "s" })
}

pub fn render(body: &Body, opts: &Opts) -> std::result::Result<Rendered, String> {
    let text = body_text(body);
    let total_raw = char_count(text);
    let finish = |value: String, saved: usize| Rendered {
        chars: char_count(&value) + 1,
        text: value,
        saved,
    };
    if opts.all {
        let value = if opts.json {
            let with_heading;
            let text = match lead(body) {
                Some(line) if text.is_empty() => line,
                Some(line) => {
                    with_heading = format!("{line}\n{text}");
                    &with_heading
                }
                None => text,
            };
            encode(text, json!("all"), 1, body, 0, true)
        } else {
            let size = approx_chars(total_raw);
            match &body.summary {
                // The heading summary stays a line of its own, under the size.
                Some(summary) if body.summary_first => format!("{size}\n{summary}\n{text}"),
                Some(summary) => format!("{summary}, {size}\n{text}"),
                None => format!("{size}\n{text}"),
            }
        };
        return Ok(finish(value, 0));
    }
    let wide = opts.budget.saturating_add(opts.slack);
    if !opts.json && body.partial.is_none() && body.overview.is_none() && body.file_lines.is_none()
    {
        let lead_line = lead(body);
        let frame = lead_line.map_or(0, |line| char_count(line) + 1);
        if frame + total_raw < wide {
            let page = opts.page.unwrap_or(1);
            if page != 1 {
                return Err(format!("page {page} out of range (1 page); use --page 1"));
            }
            let value = match lead_line {
                Some(line) if text.is_empty() => line.to_owned(),
                Some(line) => format!("{line}\n{text}"),
                None => text.to_owned(),
            };
            return Ok(finish(value, 0));
        }
    }
    let lines = lines_of(body);
    let Layout {
        pages,
        single,
        index,
    } = layout(body, opts, &lines);
    if let Some(overview) = &body.overview {
        let saved = total_raw.saturating_sub(raw(&pages[0]));
        // Only the file's lines count, not the outline above them.
        let first = pages[0]
            .iter()
            .position(|line| line.starts_with(OVERVIEW_LINES))
            .map_or(pages[0].len(), |at| at + 1);
        let last = span(&pages[0][first..]).map_or(0, |(_, last)| last);
        let value = format!(
            "{}\n{}",
            pages[0].join("\n"),
            overview_footer(overview, last)
        );
        let value = encode(&value, json!(1), overview.pages, body, saved, opts.json);
        return Ok(finish(value, saved));
    }
    let page = opts.page.unwrap_or(1);
    if page < 1 || page > pages.len() {
        return Err(if pages.len() == 1 {
            format!("page {page} out of range (1 page); use --page 1")
        } else {
            format!("page {page} out of range ({} pages)", pages.len())
        });
    }
    let saved = total_raw.saturating_sub(raw(&pages[page - 1]));
    let shown: Vec<&str> = match page {
        1 => index.iter().chain(&pages[0]).map(String::as_str).collect(),
        _ => pages[page - 1].iter().map(String::as_str).collect(),
    };
    let mut value = shown.join("\n");
    if let Some(line) = lead(body) {
        value = if value.is_empty() {
            line.to_owned()
        } else {
            format!("{line}\n{value}")
        };
    }
    let shown_span = || match body.unnumbered_start {
        Some((start, headers)) => {
            let skipped = pages[..page - 1].iter().map(Vec::len).sum::<usize>();
            let first = start + skipped.saturating_sub(headers);
            let end = start + (skipped + pages[page - 1].len()).saturating_sub(headers);
            (end > first).then(|| (first, end - 1))
        }
        None => span(&pages[page - 1]),
    };
    if !single {
        value.push('\n');
        value.push_str(&footer(page, pages.len(), body, shown_span()));
    } else if let Some(file) = body.file_lines.as_ref().filter(|file| file.note.is_some()) {
        value.push('\n');
        value.push_str(&lines_line(file, shown_span()));
    }
    let value = encode(&value, json!(page), pages.len(), body, saved, opts.json);
    Ok(finish(value, saved))
}

/// Errors and other one-off messages: first page only, never out of range.
pub fn render_plain(text: &str, budget: usize, json: bool) -> Rendered {
    render(
        &Body::text(text),
        &Opts {
            budget,
            json,
            page: Some(1),
            all: false,
            slack: 0,
        },
    )
    .expect("page 1 always exists")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_page_plain_fast_path_matches_full_layout_across_encodings_and_options() {
        for text in [
            "",
            "alpha\nbeta\ngamma\n",
            "src/a.tsx\n12: const t = useTranslation();\n",
            "ğüşiöç\n😀 multi-byte line\n",
        ] {
            for summary_first in [false, true] {
                let body = Body {
                    text: text.to_owned(),
                    summary: Some("2 matches in 1 file".to_owned()),
                    summary_first,
                    ..Default::default()
                };
                let opts = Opts {
                    budget: 4000,
                    json: false,
                    page: None,
                    all: false,
                    slack: 8000,
                };
                let rendered = render(&body, &opts).unwrap();
                assert_eq!(rendered.saved, 0);
                assert_eq!(rendered.chars, rendered.text.chars().count() + 1);
                let out_of_range = render(
                    &body,
                    &Opts {
                        page: Some(2),
                        ..opts
                    },
                )
                .err()
                .unwrap();
                assert_eq!(out_of_range, "page 2 out of range (1 page); use --page 1");
            }
        }
    }
}
