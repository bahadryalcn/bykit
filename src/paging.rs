use crate::output::Rendered;
use serde_json::{json, Value};

/// Paging options shared by every command.
pub struct Opts {
    pub budget: usize,
    pub json: bool,
    pub page: Option<usize>,
    pub all: bool,
}

/// First page of a long file: its footer is fixed, `pages` is the whole-file page count.
pub struct Overview {
    pub footer: String,
    pub pages: usize,
}

/// A command result before paging.
#[derive(Default)]
pub struct Body {
    pub text: String,
    /// Footer summary, e.g. `412 matches in 63 files`.
    pub summary: Option<String>,
    /// Second footer line, shown only when there is more than one page.
    pub extra: Option<String>,
    pub total: Option<usize>,
    /// Set when a scan stopped early; the page count is then a lower bound.
    pub partial: Option<String>,
    pub overview: Option<Overview>,
    /// Print `summary` as the first line of every page instead of in the footer, so a reader
    /// sees the totals without paging to the end.
    pub summary_first: bool,
}

impl Body {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Default::default()
        }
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

fn cost_str(text: &str, json: bool) -> usize {
    text.chars().map(|c| cost(c, json)).sum()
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

// Pages break only between lines; a line longer than a page is clipped, never split.
fn paginate(lines: &[&str], cap: usize, json: bool) -> Vec<Vec<String>> {
    let sep = if json { 2 } else { 1 };
    let mut pages: Vec<Vec<String>> = Vec::new();
    let mut current: Vec<String> = Vec::new();
    let mut used = 0;
    for line in lines {
        let line = clip(line, cap, json);
        let line_cost = cost_str(&line, json);
        if !current.is_empty() && used + sep + line_cost > cap {
            pages.push(std::mem::take(&mut current));
            used = 0;
        }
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
    lines.iter().map(|l| l.chars().count()).sum::<usize>() + lines.len().saturating_sub(1)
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
    object.to_string()
}

/// The summary line that heads every page, if the body asks for one.
fn lead(body: &Body) -> Option<&str> {
    body.summary.as_deref().filter(|_| body.summary_first)
}

fn footer(page: usize, pages: usize, body: &Body) -> String {
    let lower = if body.partial.is_some() { "≥" } else { "" };
    let mut parts = vec![format!("page {page}/{lower}{pages}")];
    if !body.summary_first {
        parts.extend(body.summary.clone());
    }
    parts.extend(body.partial.clone());
    if page < pages {
        parts.push(format!("next: --page {}", page + 1));
    }
    let mut text = parts.join(" · ");
    if pages > 1 {
        if let Some(extra) = &body.extra {
            text.push('\n');
            text.push_str(extra);
        }
    }
    text
}

fn lines_of(body: &Body) -> Vec<&str> {
    let text = body.text.strip_suffix('\n').unwrap_or(&body.text);
    if text.is_empty() {
        Vec::new()
    } else {
        text.split('\n').collect()
    }
}

// Pages for a body, or one page when it fits whole (no footer needed).
fn layout(body: &Body, opts: &Opts, lines: &[&str]) -> (Vec<Vec<String>>, bool) {
    let json = opts.json;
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
    if body.partial.is_none() && body.overview.is_none() && frame + total_cost < opts.budget {
        return (vec![lines.iter().map(|l| (*l).to_owned()).collect()], true);
    }
    let footer_cost = |pages: usize| match &body.overview {
        Some(overview) => cost_str(&overview.footer, json) + sep,
        None => cost_str(&footer(pages, pages + 1, body), json) + sep,
    };
    // The footer grows with the page count's digits, which depends on the page size.
    let mut reserve = footer_cost(1);
    loop {
        let cap = opts.budget.saturating_sub(1 + frame + reserve).max(1);
        if body.overview.is_some() {
            return (vec![first_lines(lines, cap, json)], false);
        }
        let pages = paginate(lines, cap, json);
        let need = footer_cost(pages.len());
        if need <= reserve || body.overview.is_some() {
            return (pages, false);
        }
        reserve = need;
    }
}

pub fn page_count(text: &str, opts: &Opts) -> usize {
    let body = Body::text(text);
    layout(&body, opts, &lines_of(&body)).0.len()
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
    format!("~{grouped} chars")
}

pub fn render(body: &Body, opts: &Opts) -> std::result::Result<Rendered, String> {
    let lines = lines_of(body);
    let total_raw =
        lines.iter().map(|l| l.chars().count()).sum::<usize>() + lines.len().saturating_sub(1);
    let finish = |value: String, saved: usize| Rendered {
        chars: value.chars().count() + 1,
        text: value,
        saved,
    };
    if opts.all {
        let mut text = lines.join("\n");
        if let (Some(line), true) = (lead(body), opts.json) {
            text = if text.is_empty() {
                line.to_owned()
            } else {
                format!("{line}\n{text}")
            };
        }
        let value = if opts.json {
            encode(&text, json!("all"), 1, body, 0, true)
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
    let (pages, single) = layout(body, opts, &lines);
    if let Some(overview) = &body.overview {
        let saved = total_raw.saturating_sub(raw(&pages[0]));
        let value = format!("{}\n{}", pages[0].join("\n"), overview.footer);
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
    let mut value = pages[page - 1].join("\n");
    if let Some(line) = lead(body) {
        value = if value.is_empty() {
            line.to_owned()
        } else {
            format!("{line}\n{value}")
        };
    }
    if !single {
        value.push('\n');
        value.push_str(&footer(page, pages.len(), body));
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
        },
    )
    .expect("page 1 always exists")
}
