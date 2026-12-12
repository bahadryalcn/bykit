//! `bykit context 'task description' [PATH ...]`: compact, ranked code context for a task.

pub(crate) mod deps;
mod query;
mod rank;
mod tokens;

use crate::{
    paging::{Body, Opts},
    search::{plural, stopped},
    Result,
};
use rank::{RankedFile, SnippetLine};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    path::PathBuf,
    time::{Duration, Instant},
};

pub use tokens::token_budget_chars;

pub const HELP: &str = "\
Examples:
  bykit context 'fix parseCommand token expiry' src
  bykit context 'auth middleware' src --glob '!*.test.*'
  bykit context 'rate limiter' --max-tokens 600
  bykit context 'retry backoff' --tokens --json
  bykit context 'update config loader' src/config.rs src/main.rs --all

Ranks files and local snippets by exact identifiers (including camelCase), declarations,
usages, path matches, and term rarity. Honors .gitignore and skips binary files.
Token estimates (--tokens / --max-tokens) use a local heuristic and are approximate.";

/// Maximum number of `imports` or `imported by` paths printed per file.
const MAX_DEPS_SHOWN: usize = 5;
/// Maximum number of top-ranked files to run local dependency discovery for.
const MAX_DEP_TARGETS: usize = 8;
/// Maximum characters of the task description echoed in empty-result messages.
const MAX_EMPTY_QUERY_ECHO_CHARS: usize = 80;

#[derive(clap::Args)]
pub struct Args {
    /// Task description, keywords or exact identifiers to gather context for
    pub task: String,
    /// Files, directories or globs to scope the search (defaults to current directory)
    pub paths: Vec<PathBuf>,
    /// Only paths or file names that match; with ! in front, all others (repeatable)
    #[arg(short = 'g', long, alias = "include")]
    pub glob: Vec<String>,
    /// Maximum number of ranked files to include (default: 8; up to 200 with --all)
    #[arg(
        long = "max-files",
        value_name = "N",
        value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(1..=200)
    )]
    pub max_files: Option<usize>,
    /// Approximate token budget (local heuristic, bounded 1..=100000; no external tokenizer)
    #[arg(
        long = "max-tokens",
        value_name = "N",
        conflicts_with = "all",
        value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(1..=tokens::MAX_TOKENS_CAP as u64)
    )]
    pub max_tokens: Option<usize>,
    /// Include an explicit approximate local token estimate in the summary and JSON metadata
    #[arg(long)]
    pub tokens: bool,
    /// Omit related local imports and importers for ranked files
    #[arg(long = "no-deps")]
    pub no_deps: bool,
}

pub fn run(args: &Args, opts: &Opts, deadline: Option<Duration>) -> Result<Body> {
    let parsed = query::parse(&args.task)?;
    let deadline_at = deadline.map(|limit| Instant::now() + limit);
    let mut scan = rank::scan_and_rank(
        &parsed,
        &args.paths,
        &args.glob,
        deadline_at,
        args.max_files,
        opts.all,
    )?;

    let mut deps_stopped_early = false;
    if !args.no_deps && !scan.ranked.is_empty() {
        let targets: Vec<PathBuf> = scan
            .ranked
            .iter()
            .take(MAX_DEP_TARGETS)
            .map(|f| f.path.clone())
            .collect();
        let discovered = deps::discover(
            &targets,
            &scan.scoped_files,
            deadline_at,
            scan.stopped_early,
        );
        deps_stopped_early = discovered.stopped_early;
        for file in &mut scan.ranked {
            if let Some(found) = discovered.deps.get(&file.path) {
                file.imports = found.imports.clone();
                file.imported_by = found.imported_by.clone();
            }
        }
    }

    let partial = build_partial_note(&scan, deps_stopped_early, deadline);
    let report_tokens = args.tokens || args.max_tokens.is_some();
    let compact_summary = !opts.all && opts.budget < 120;

    if scan.ranked.is_empty() {
        let text = format_empty_message(&parsed.raw, args.max_tokens);
        let approx = tokens::estimate_tokens(&text);
        let summary = format_summary(
            0,
            0,
            approx,
            args.max_tokens,
            report_tokens,
            compact_summary,
        );
        let mut body = Body {
            text,
            total: Some(0),
            summary: Some(summary),
            summary_first: report_tokens,
            partial,
            ..Default::default()
        };
        attach_json_fields(
            &mut body,
            opts,
            &[],
            approx,
            args.max_tokens,
            report_tokens,
            0,
            scan.skipped_large,
        );
        return Ok(body);
    }

    let assembled = if let Some(max_tokens) = args.max_tokens {
        render_token_bounded(&scan.ranked, scan.total_matched, max_tokens)
    } else {
        render_full(&scan.ranked, scan.total_matched)
    };

    let approx_tokens = tokens::estimate_tokens(&assembled.text);
    let summary = format_summary(
        assembled.shown_files,
        scan.total_matched,
        approx_tokens,
        args.max_tokens,
        report_tokens,
        compact_summary,
    );

    let mut body = Body {
        text: assembled.text,
        total: Some(scan.total_matched),
        summary: Some(summary),
        summary_first: report_tokens,
        partial,
        heads: assembled.heads,
        units: assembled.units,
        ..Default::default()
    };

    attach_json_fields(
        &mut body,
        opts,
        &scan.ranked[..assembled.shown_files.min(scan.ranked.len())],
        approx_tokens,
        args.max_tokens,
        report_tokens,
        scan.total_matched.saturating_sub(assembled.shown_files),
        scan.skipped_large,
    );
    Ok(body)
}

fn format_empty_message(raw_query: &str, max_tokens: Option<usize>) -> String {
    let preview = match raw_query.char_indices().nth(MAX_EMPTY_QUERY_ECHO_CHARS) {
        Some((cut, _)) => format!("{}…", raw_query[..cut].trim_end()),
        None => raw_query.to_owned(),
    };
    let full = format!("no relevant context for {preview:?}");
    let Some(cap) = max_tokens else {
        return full;
    };
    if tokens::estimate_tokens(&full) <= cap {
        return full;
    }
    let short = "no relevant context";
    if tokens::estimate_tokens(short) <= cap {
        return short.to_owned();
    }
    tokens::clip_to_tokens(short, cap)
}

fn build_partial_note(
    scan: &rank::ScanResult,
    deps_stopped_early: bool,
    deadline: Option<Duration>,
) -> Option<String> {
    let mut notes = Vec::new();
    if scan.stopped_early || deps_stopped_early {
        notes.push(stopped(deadline));
    }
    if scan.skipped_large > 0 {
        notes.push(format!(
            "skipped {} >1 MiB",
            plural(scan.skipped_large, "large file")
        ));
    }
    if let Some(note) = scan.skipped.note() {
        notes.push(note);
    }
    (!notes.is_empty()).then(|| notes.join(" · "))
}

fn format_summary(
    shown: usize,
    total: usize,
    approx_tokens: usize,
    max_tokens: Option<usize>,
    report_tokens: bool,
    compact: bool,
) -> String {
    let files_part = if shown < total {
        format!("{shown} of {}", plural(total, "file"))
    } else {
        plural(total, "file")
    };
    if compact {
        return match max_tokens {
            Some(cap) => format!("~{approx_tokens}/{cap} tok"),
            None if report_tokens => format!("~{approx_tokens} tok"),
            None => files_part,
        };
    }
    if let Some(cap) = max_tokens {
        format!("{files_part} · ~{approx_tokens}/{cap} est. tokens (approx)")
    } else if report_tokens {
        format!("{files_part} · ~{approx_tokens} est. tokens (approx)")
    } else {
        files_part
    }
}

struct RenderedContext {
    text: String,
    heads: BTreeSet<String>,
    units: Vec<usize>,
    shown_files: usize,
}

fn file_header(file: &RankedFile) -> String {
    if file.reasons.is_empty() {
        file.display_path.clone()
    } else {
        format!("{} ({})", file.display_path, file.reasons.join(", "))
    }
}

fn format_dep_list(label: &str, items: &[String]) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    let shown: Vec<&str> = items
        .iter()
        .take(MAX_DEPS_SHOWN)
        .map(String::as_str)
        .collect();
    let extra = items.len().saturating_sub(MAX_DEPS_SHOWN);
    if extra > 0 {
        Some(format!("  {label}: {} (+{extra} more)", shown.join(", ")))
    } else {
        Some(format!("  {label}: {}", shown.join(", ")))
    }
}

fn snippet_header(path: &str, snippet: &rank::Snippet) -> String {
    let loc = if snippet.start_line == snippet.end_line {
        format!("{path}:{}", snippet.start_line)
    } else {
        format!("{path}:{}-{}", snippet.start_line, snippet.end_line)
    };
    match &snippet.decl_name {
        Some(name) => format!("  {loc}  [{name}]"),
        None => format!("  {loc}"),
    }
}

fn snippet_lines_text(snippet: &rank::Snippet) -> Vec<String> {
    let mut out = Vec::with_capacity(snippet.lines.len());
    for line in &snippet.lines {
        match line {
            SnippetLine::Code {
                number,
                is_match,
                text,
            } => {
                let sep = if *is_match { ':' } else { '-' };
                out.push(format!("    {number}{sep} {text}"));
            }
            SnippetLine::Gap(n) => {
                out.push(format!("    … {n} line{}", if *n == 1 { "" } else { "s" }));
            }
            SnippetLine::Note(note) => {
                out.push(format!("    {note}"));
            }
        }
    }
    out
}

fn render_full(files: &[RankedFile], total_matched: usize) -> RenderedContext {
    let mut lines: Vec<String> = Vec::new();
    let mut heads: BTreeSet<String> = BTreeSet::new();
    let mut units: Vec<usize> = Vec::new();

    for (idx, file) in files.iter().enumerate() {
        if idx > 0 {
            lines.push(String::new());
        }
        let head = file_header(file);
        heads.insert(head.clone());
        lines.push(head);

        if let Some(imp) = format_dep_list("imports", &file.imports) {
            lines.push(imp);
        }
        if let Some(by) = format_dep_list("imported by", &file.imported_by) {
            lines.push(by);
        }

        for snippet in &file.snippets {
            units.push(lines.len());
            lines.push(snippet_header(&file.display_path, snippet));
            lines.extend(snippet_lines_text(snippet));
        }
    }

    let omitted = total_matched.saturating_sub(files.len());
    if omitted > 0 {
        lines.push(format!(
            "(+{omitted} more matching {}; use --max-files N or --all)",
            if omitted == 1 { "file" } else { "files" }
        ));
    }

    RenderedContext {
        text: lines.join("\n"),
        heads,
        units,
        shown_files: files.len(),
    }
}

fn full_snippet_block(path: &str, snippet: &rank::Snippet) -> Vec<String> {
    let mut out = vec![snippet_header(path, snippet)];
    out.extend(snippet_lines_text(snippet));
    out
}

fn compact_snippet_block(path: &str, snippet: &rank::Snippet) -> Vec<String> {
    let mut out = vec![snippet_header(path, snippet)];
    for line in &snippet.lines {
        if let SnippetLine::Code {
            number,
            is_match: true,
            text,
        } = line
        {
            out.push(format!("    {number}: {text}"));
            if out.len() >= 4 {
                break;
            }
        }
    }
    out
}

/// Assemble context greedily in relevance order while guaranteeing
/// `tokens::estimate_tokens(&result.text) <= max_tokens`.
///
/// Within each file, snippets are selected by priority (exact declarations and exact
/// identifiers first) and then rendered in ascending source line order.
fn render_token_bounded(
    files: &[RankedFile],
    total_matched: usize,
    max_tokens: usize,
) -> RenderedContext {
    let mut lines: Vec<String> = Vec::new();
    let mut heads: BTreeSet<String> = BTreeSet::new();
    let mut units: Vec<usize> = Vec::new();
    let mut shown_files = 0usize;

    let fits = |current: &[String], extra: &[String]| -> bool {
        let mut combined = String::new();
        for (i, line) in current.iter().chain(extra.iter()).enumerate() {
            if i > 0 {
                combined.push('\n');
            }
            combined.push_str(line);
        }
        tokens::estimate_tokens(&combined) <= max_tokens
    };

    let build_file_block =
        |prefix: &[String], deps: &[String], snippets: &[(usize, Vec<String>)]| -> Vec<String> {
            let mut out = Vec::new();
            out.extend(prefix.iter().cloned());
            out.extend(deps.iter().cloned());
            for (_, block) in snippets {
                out.extend(block.iter().cloned());
            }
            out
        };

    for file in files {
        let head = file_header(file);
        let mut file_prefix: Vec<String> = Vec::new();
        if !lines.is_empty() {
            file_prefix.push(String::new());
        }
        file_prefix.push(head.clone());

        let mut dep_lines: Vec<String> = Vec::new();
        if let Some(imp) = format_dep_list("imports", &file.imports) {
            dep_lines.push(imp);
        }
        if let Some(by) = format_dep_list("imported by", &file.imported_by) {
            dep_lines.push(by);
        }

        let mut order: Vec<usize> = (0..file.snippets.len()).collect();
        order.sort_by_key(|&i| {
            let s = &file.snippets[i];
            (std::cmp::Reverse(s.priority), s.start_line)
        });

        let mut chosen: Vec<(usize, Vec<String>)> = Vec::new();
        let mut include_deps = false;
        let mut added_one_line = false;

        for idx in order {
            let snippet = &file.snippets[idx];
            let full = full_snippet_block(&file.display_path, snippet);

            if chosen.is_empty() {
                let candidate = [(snippet.start_line, full)];
                if !dep_lines.is_empty()
                    && fits(
                        &lines,
                        &build_file_block(&file_prefix, &dep_lines, &candidate),
                    )
                {
                    let [entry] = candidate;
                    chosen.push(entry);
                    include_deps = true;
                    continue;
                }
                if fits(&lines, &build_file_block(&file_prefix, &[], &candidate)) {
                    let [entry] = candidate;
                    chosen.push(entry);
                    continue;
                }
                let compact = compact_snippet_block(&file.display_path, snippet);
                if compact.len() > 1 {
                    let compact_cand = [(snippet.start_line, compact)];
                    if fits(&lines, &build_file_block(&file_prefix, &[], &compact_cand)) {
                        let [entry] = compact_cand;
                        chosen.push(entry);
                        continue;
                    }
                }
                if let Some(first_code) = snippet.lines.iter().find_map(|l| match l {
                    SnippetLine::Code {
                        number,
                        is_match: true,
                        text,
                    } => Some(format!("  {}:{number}: {text}", file.display_path)),
                    _ => None,
                }) {
                    let mut one_line = Vec::new();
                    if !lines.is_empty() {
                        one_line.push(String::new());
                    }
                    one_line.push(first_code);
                    if fits(&lines, &one_line) {
                        lines.extend(one_line);
                        shown_files += 1;
                        added_one_line = true;
                    }
                }
                break;
            }

            let active_deps: &[String] = if include_deps { &dep_lines } else { &[] };
            chosen.push((snippet.start_line, full));
            if fits(
                &lines,
                &build_file_block(&file_prefix, active_deps, &chosen),
            ) {
                continue;
            }
            chosen.pop();

            if snippet.priority.0 || snippet.priority.1 {
                let compact = compact_snippet_block(&file.display_path, snippet);
                if compact.len() > 1 {
                    chosen.push((snippet.start_line, compact));
                    if fits(
                        &lines,
                        &build_file_block(&file_prefix, active_deps, &chosen),
                    ) {
                        continue;
                    }
                    chosen.pop();
                }
            }
        }

        if !chosen.is_empty() {
            chosen.sort_by_key(|(start, _)| *start);
            heads.insert(head);
            lines.extend(file_prefix);
            if include_deps {
                lines.extend(dep_lines);
            }
            for (_, block) in chosen {
                units.push(lines.len());
                lines.extend(block);
            }
            shown_files += 1;
        } else if !added_one_line {
            break;
        }
    }

    // Even under a tiny `--max-tokens` (e.g. 5 or 10), emit a clipped anchor for the top snippet.
    if let Some(top) = lines.is_empty().then(|| files.first()).flatten() {
        let best_snippet = top
            .snippets
            .iter()
            .min_by_key(|s| (std::cmp::Reverse(s.priority), s.start_line));
        let anchor = best_snippet
            .map(|s| format!("{}:{}", top.display_path, s.start_line))
            .unwrap_or_else(|| top.display_path.clone());
        let clipped = tokens::clip_to_tokens(&anchor, max_tokens);
        if !clipped.is_empty() {
            lines.push(clipped);
            shown_files = 1;
        }
    }

    let omitted = total_matched.saturating_sub(shown_files);
    if omitted > 0 {
        let note = format!(
            "(+{omitted} more {} omitted by --max-tokens {max_tokens})",
            if omitted == 1 { "file" } else { "files" }
        );
        if fits(&lines, std::slice::from_ref(&note)) {
            lines.push(note);
        }
    }

    RenderedContext {
        text: lines.join("\n"),
        heads,
        units,
        shown_files,
    }
}

#[allow(clippy::too_many_arguments)]
fn attach_json_fields(
    body: &mut Body,
    opts: &Opts,
    shown_files: &[RankedFile],
    approx_tokens: usize,
    max_tokens: Option<usize>,
    report_tokens: bool,
    omitted_files: usize,
    skipped_large: usize,
) {
    if !opts.json {
        return;
    }

    let mut map = serde_json::Map::new();
    // Base JSON envelope overhead for `{"output":"","page":99,"pages":99,"truncatedChars":99999,"total":999,"partial":true}`.
    const BASE_FRAME_CHARS: usize = 96;
    let room_for_fields = if opts.all {
        usize::MAX
    } else {
        opts.budget.saturating_sub(BASE_FRAME_CHARS) / 2
    };
    let mut used = 0usize;

    let mut try_insert = |key: &str, value: Value| -> bool {
        let cost = key.len() + value.to_string().chars().count() + 4;
        if opts.all || used.saturating_add(cost) <= room_for_fields {
            used = used.saturating_add(cost);
            map.insert(key.to_owned(), value);
            true
        } else {
            false
        }
    };

    if report_tokens {
        let mut est = json!({
            "approxTokens": approx_tokens,
            "approximate": true,
            "method": "heuristic",
        });
        if let Some(cap) = max_tokens {
            est["maxTokens"] = json!(cap);
        }
        let _ = try_insert("tokenEstimate", est);
    }

    let files_json: Vec<Value> = shown_files
        .iter()
        .map(|file| {
            let mut obj = json!({
                "path": file.display_path,
                "score": file.score,
                "reasons": file.reasons,
                "snippets": file.snippets.iter().map(|s| {
                    let mut entry = json!({
                        "startLine": s.start_line,
                        "endLine": s.end_line,
                    });
                    if let Some(decl) = &s.decl_name {
                        entry["decl"] = json!(decl);
                    }
                    entry
                }).collect::<Vec<_>>(),
            });
            if !file.imports.is_empty() {
                obj["imports"] = json!(file.imports);
            }
            if !file.imported_by.is_empty() {
                obj["importedBy"] = json!(file.imported_by);
            }
            obj
        })
        .collect();

    let files_included = try_insert("files", Value::Array(files_json));
    if (files_included || shown_files.is_empty()) && omitted_files > 0 {
        let _ = try_insert("omittedFiles", json!(omitted_files));
    }

    if skipped_large > 0 {
        let _ = try_insert("skippedLargeFiles", json!(skipped_large));
    }

    if !map.is_empty() {
        body.fields = Some(map);
    }
}
