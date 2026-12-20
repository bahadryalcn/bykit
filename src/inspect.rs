use crate::{
    files, impact, input,
    paging::{Body, Opts},
    read, Result,
};
use serde::Deserialize;
mod local;
use std::{
    fmt::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub const HELP: &str = "\
Examples:
  bykit inspect computeTax src
  bykit inspect computeTax -d src config
  bykit inspect Engine.run src tests -g '!*.generated.ts'
  bykit inspect parse_command --all

Calls and references are lexical estimates. Imports belong to the declaring file.
Narrow ambiguous names with Owner.name or a path. Use --all for full sections.";

#[derive(clap::Args)]
pub struct Args {
    /// Symbol name or Owner.name
    name: String,
    /// Files or directories to scan (default: current directory)
    paths: Vec<PathBuf>,
    /// Include matching paths, or exclude with ! (repeatable)
    #[arg(short = 'g', long, alias = "include")]
    glob: Vec<String>,
    /// Include bounded local JS/TS helpers and referenced numeric JSON settings within scope
    #[arg(short = 'd', long)]
    deps: bool,
}

#[derive(Deserialize)]
struct Hit {
    path: String,
    line: usize,
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    declarations: Vec<Hit>,
    likely_call_sites: Vec<Hit>,
    other_references: Vec<Hit>,
    truncated_files: usize,
    depth_capped: bool,
    #[serde(default)]
    dependent_files: Vec<Related>,
    #[serde(default)]
    likely_tests: Vec<Related>,
}

#[derive(Deserialize)]
struct Related {
    path: String,
}

fn import_line(line: &str) -> bool {
    let s = line.trim_start();
    [
        "import ",
        "import{",
        "use ",
        "pub use ",
        "pub(crate) use ",
        "#include",
        "mod ",
        "pub mod ",
    ]
    .iter()
    .any(|prefix| s.starts_with(prefix))
        || (s.starts_with("from ") && s.contains(" import "))
        || (["const ", "let ", "var "]
            .iter()
            .any(|prefix| s.starts_with(prefix))
            && (s.contains("require(") || s.contains("readFileSync(")))
}

fn show_body(out: &mut String, hit: &Hit, all: bool, scope: &[(PathBuf, String)]) -> Result<()> {
    let path = Path::new(&hit.path);
    let source = files::load_text(path)?;
    let span = read::declaration_spans(&source, path)
        .unwrap_or_default()
        .into_iter()
        .find(|span| span.line + 1 == hit.line)
        .ok_or_else(|| input("declaration span unavailable"))?;
    let lines: Vec<_> = source.lines().collect();
    let end = if all {
        span.end
    } else {
        span.end.min(span.first + 60)
    };
    for (i, line) in lines[span.first..end].iter().enumerate() {
        writeln!(out, "  {}: {line}", span.first + i + 1).unwrap();
    }
    if end < span.end {
        writeln!(out, "  +{} body lines (--all)", span.end - end).unwrap();
    }
    // Prefer imports mentioning identifiers in the body, retaining source order
    // within each group. Keep side-effect imports as lower-priority context.
    let split = |c: char| !c.is_alphanumeric() && c != '_' && c != '$';
    let words: std::collections::HashSet<_> = lines[span.first..span.end]
        .iter()
        .flat_map(|line| line.split(split))
        .filter(|word| {
            !matches!(
                *word,
                "" | "import" | "const" | "var" | "let" | "use" | "from" | "pub" | "mod" | "as"
            )
        })
        .collect();
    let mut imports = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let start = i;
        i += 1;
        if (span.first..span.end).contains(&start) || !import_line(lines[start]) {
            continue;
        }
        let mut line = lines[start].trim().to_owned();
        if line.contains('{') && !line.contains('}') {
            while i < lines.len() && i - start < 32 && !(span.first..span.end).contains(&i) {
                line.push(' ');
                line.push_str(lines[i].trim());
                i += 1;
                if line.contains('}') {
                    break;
                }
            }
        }
        let relevant = line.split(split).any(|word| words.contains(word));
        imports.push((!relevant, start, line));
    }
    imports.sort_by_key(|item| item.0);
    let relevant_count = imports.iter().take_while(|entry| !entry.0).count();
    let mut context = String::new();
    if !scope.is_empty() && relevant_count > 0 {
        let body = lines[span.first..span.end].join("\n");
        for (_, _, import) in imports.iter().take(relevant_count.min(6)) {
            local::append(&mut context, scope, path, import, &body);
        }
    }
    for (index, (_, i, line)) in imports.into_iter().enumerate() {
        if index == 0 {
            out.push_str("file imports\n");
        }
        if !all && (index == 12 || (relevant_count > 0 && index == relevant_count)) {
            out.push_str("  more imports (--all)\n");
            break;
        }
        writeln!(out, "  {}: {}", i + 1, line.trim()).unwrap();
    }
    if !context.is_empty() {
        writeln!(out, "local dependencies (heuristic)").unwrap();
        out.push_str(&context);
    }
    Ok(())
}

pub fn run(args: &Args, opts: &Opts, deadline: Option<Duration>) -> Result<Body> {
    let started = Instant::now();
    // Request impact's structured results independent of the final page budget.
    // Keep its scan deadline, skip diagnostics, and full counts.
    let (mut body, mut scope) = impact::scan_scoped(
        &impact::Args {
            paths: args.paths.clone(),
            symbol: Some(args.name.clone()),
            glob: args.glob.clone(),
            depth: 4,
            max_files: Some(if opts.all { usize::MAX } else { 50 }),
            imports: false,
        },
        &Opts {
            json: true,
            all: true,
            ..*opts
        },
        deadline,
    )?;
    // An unrelated large or unreadable file does not invalidate the local
    // bindings we did find. Keep impact's partial warning in the response.
    if !args.deps || deadline.is_some_and(|limit| started.elapsed() >= limit) {
        scope = Vec::new();
    }
    let fields = body
        .fields
        .take()
        .ok_or_else(|| input("missing symbol impact report"))?;
    let report: Report = serde_json::from_value(serde_json::Value::Object(fields))
        .map_err(|e| input(format!("invalid symbol impact report: {e}")))?;
    let mut out = format!(
        "impact: {} (heuristic)\n",
        body.summary.as_deref().unwrap_or_default()
    );
    if report.depth_capped {
        out.push_str("  dependency traversal capped at depth 4\n");
    }
    match report.declarations.len() {
        0 => writeln!(out, "no declarations for {:?}", args.name).unwrap(),
        1 => (),
        n => writeln!(out, "ambiguous: {n} declarations, narrow by path or owner").unwrap(),
    }
    body.heads.clear();
    for (label, hits, limit) in [
        ("declaration", report.declarations, 5),
        ("likely call sites", report.likely_call_sites, 25),
        ("other references", report.other_references, 15),
    ] {
        if hits.is_empty() {
            continue;
        }
        let shown = if opts.all {
            hits.len()
        } else {
            hits.len().min(limit)
        };
        if label != "declaration" {
            body.heads.insert(label.into());
            writeln!(out, "{label}").unwrap();
        }
        // Impact groups calls by file. Keep just the current file's spans so
        // a large reference set doesn't retain the entire source tree.
        let mut caller_path = "";
        let mut spans = Vec::new();
        for hit in &hits[..shown] {
            if label == "declaration" {
                let head = format!("declaration {}:{}", hit.path, hit.line);
                body.heads.insert(head.clone());
                writeln!(out, "{head}").unwrap();
                if let Err(err) = show_body(&mut out, hit, opts.all, &scope) {
                    writeln!(out, "  {} (body unavailable: {})", hit.text, err.message).unwrap();
                }
            } else if label == "likely call sites" {
                if caller_path != hit.path {
                    caller_path = &hit.path;
                    let path = Path::new(caller_path);
                    spans = files::load_text(path)
                        .ok()
                        .and_then(|source| read::declaration_spans(&source, path))
                        .unwrap_or_default();
                }
                let owner = spans
                    .iter()
                    .filter(|s| s.first < hit.line && hit.line <= s.end)
                    .min_by_key(|s| s.end - s.first);
                write!(out, "  {}:{}", hit.path, hit.line).unwrap();
                if let Some(s) = owner {
                    write!(out, " in {}", s.name).unwrap();
                }
                writeln!(out, "  {}", hit.text).unwrap();
            } else {
                writeln!(out, "  {}:{}  {}", hit.path, hit.line, hit.text).unwrap();
            }
        }
        if shown < hits.len() {
            writeln!(out, "  +{} more ({label}, --all)", hits.len() - shown).unwrap();
        }
    }
    for (label, files) in [
        ("likely tests", report.likely_tests),
        ("dependent files", report.dependent_files),
    ] {
        if files.is_empty() || (!opts.all && label == "dependent files") {
            continue;
        }
        body.heads.insert(label.into());
        writeln!(out, "{label}").unwrap();
        for (index, file) in files.iter().enumerate() {
            if !opts.all && index == 3 {
                writeln!(out, "  +{} more (--all)", files.len() - index).unwrap();
                break;
            }
            writeln!(out, "  {}", file.path).unwrap();
        }
    }
    if report.truncated_files > 0 {
        out.push_str("additional file groups omitted (--all)\n");
    }
    body.text = out;
    Ok(body)
}
