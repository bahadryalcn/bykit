use crate::{
    files, impact, input, names,
    paging::{Body, Opts},
    read, Result,
};
use serde::Deserialize;
mod folder;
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
  bykit inspect pricing -d       # no such declaration: shows the file pricing.*
  bykit inspect src/modules      # a folder lists its files; a file path shows the file

Calls and references are lexical estimates. Imports belong to the declaring file.
Narrow ambiguous names with Owner.name or a path. Use --all for full sections.";

#[derive(clap::Args)]
pub struct Args {
    /// Symbol name or Owner.name; a folder or file path shows that instead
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

/// The import statements of `lines` outside `skip`, each with its index, a braced one joined.
fn imports(lines: &[&str], skip: std::ops::Range<usize>) -> Vec<(usize, String)> {
    let mut imports = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let start = i;
        i += 1;
        if skip.contains(&start) || !import_line(lines[start]) {
            continue;
        }
        let mut line = lines[start].trim().to_owned();
        if line.contains('{') && !line.contains('}') {
            while i < lines.len() && i - start < 32 && !skip.contains(&i) {
                line.push(' ');
                line.push_str(lines[i].trim());
                i += 1;
                if line.contains('}') {
                    break;
                }
            }
        }
        imports.push((start, line));
    }
    imports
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
    let mut imports: Vec<_> = imports(&lines, span.first..span.end)
        .into_iter()
        .map(|(start, line)| {
            let relevant = line.split(split).any(|word| words.contains(word));
            (!relevant, start, line)
        })
        .collect();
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

/// How many files a name without a declaration lists.
const FILES_SHOWN: usize = 5;

/// How many folders and files with a similar name `inspect` lists.
const SIMILAR_SHOWN: usize = 8;

/// Whether `name` can only be a path: no declaration has a separator or is `.` or `..`.
fn path_like(name: &str) -> bool {
    name.contains(['/', '\\']) || name == "." || name == ".."
}

/// `head`, then the file in what `rest` characters of other sections leave of the page, but at
/// least half of it: then they go on to the next page instead of the file. Then the local
/// dependencies of the file within `scope`.
fn file_section(
    mut head: String,
    path: &Path,
    source: &str,
    scope: &[(PathBuf, String)],
    rest: usize,
    opts: &Opts,
) -> Result<String> {
    let mut context = String::new();
    if !scope.is_empty() {
        let lines: Vec<_> = source.lines().collect();
        local::file_context(&mut context, scope, path, &lines, &imports(&lines, 0..0));
    }
    if !context.is_empty() {
        context.insert_str(0, "local dependencies (heuristic)\n");
    }
    let used = head.chars().count() + context.chars().count() + rest;
    let room = opts.budget.saturating_sub(used).max(opts.budget / 2);
    head.push_str(&read::inline_view(path, source, room, opts.all)?);
    head.push('\n');
    head.push_str(&context);
    Ok(head)
}

/// The answer for the path of a file: the view that a name of only a file has.
fn file_view(args: &Args, path: &Path, opts: &Opts) -> Result<Body> {
    let name = folder::shown(path);
    let source = files::load_text(path)?;
    let scope: Vec<(PathBuf, String)> = if args.deps {
        crate::search::walk_globs_and_skip(&[], &args.glob)?
            .0
            .into_iter()
            .map(|file| {
                let shown = files::display(&file);
                (file, shown)
            })
            .collect()
    } else {
        Vec::new()
    };
    // The walk's own spelling of the file, which its imports resolve against.
    let walked = scope
        .iter()
        .find(|(file, _)| folder::shown(file) == name)
        .map_or(path, |(file, _)| file.as_path());
    let head = format!("file {name}\n");
    Ok(Body {
        text: file_section(head, walked, &source, &scope, 0, opts)?,
        fields: Some(serde_json::Map::from_iter([("file".into(), name.into())])),
        ..Default::default()
    })
}

/// The source files in the scanned scope that are named `name`, for a name without an owner
/// that nothing declares.
fn files_named<'a>(scope: &'a [(PathBuf, String)], name: &str) -> Vec<&'a (PathBuf, String)> {
    if name.contains('.') || name.contains("::") {
        return Vec::new();
    }
    let name = names::composed(name);
    scope
        .iter()
        .filter(|(path, _)| {
            path.file_stem()
                .is_some_and(|stem| names::composed(&stem.to_string_lossy()) == name)
                && read::is_source(path)
        })
        .collect()
}

pub fn run(args: &Args, opts: &Opts, deadline: Option<Duration>) -> Result<Body> {
    let started = Instant::now();
    // A path given in place of a name, without paths to scan, asks for that path.
    let path = Path::new(&args.name);
    let alone = args.paths.is_empty();
    if alone && path_like(&args.name) {
        if path.is_dir() {
            return folder::listing(path, &args.glob, opts);
        }
        if path.is_file() {
            return file_view(args, path, opts);
        }
    }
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
    let out_of_time = deadline.is_some_and(|limit| started.elapsed() >= limit);
    let fields = body
        .fields
        .take()
        .ok_or_else(|| input("missing symbol impact report"))?;
    let report: Report = serde_json::from_value(serde_json::Value::Object(fields))
        .map_err(|e| input(format!("invalid symbol impact report: {e}")))?;
    // Most large repositories have a skipped file, so an incomplete scan shows the file too,
    // but says that a declaration may exist.
    let incomplete = body.partial.is_some();
    // A declaration with this name wins over a folder or file of the current directory.
    if alone && report.declarations.is_empty() && (path.is_dir() || path.is_file()) {
        let mut shown = if path.is_dir() {
            folder::listing(path, &args.glob, opts)?
        } else {
            file_view(args, path, opts)?
        };
        if incomplete {
            let note = format!("no declaration {:?} found (partial scan)\n", args.name);
            shown.text.insert_str(0, &note);
            shown.partial = body.partial;
        }
        return Ok(shown);
    }
    let named = if report.declarations.is_empty() {
        files_named(&scope, &args.name)
    } else {
        Vec::new()
    };
    // The one file to show instead, when it can be read.
    let file = match named.as_slice() {
        [file] => files::load_text(&file.0)
            .ok()
            .map(|source| (file.0.clone(), file.1.clone(), source)),
        _ => None,
    };
    let named: Vec<String> = match named.len() {
        0 | 1 => Vec::new(),
        _ => named.iter().map(|(_, name)| name.clone()).collect(),
    };
    let similar = if report.declarations.is_empty() && file.is_none() && named.is_empty() {
        folder::similar(&scope, &args.name)
    } else {
        Vec::new()
    };
    if !args.deps || out_of_time {
        scope = Vec::new();
    }
    let mut out = format!(
        "impact: {} (heuristic)\n",
        body.summary.as_deref().unwrap_or_default()
    );
    if file.is_some() {
        out.clear();
    }
    if report.depth_capped {
        out.push_str("  dependency traversal capped at depth 4\n");
    }
    match report.declarations.len() {
        0 if file.is_some() => (),
        0 => writeln!(out, "no declarations for {:?}", args.name).unwrap(),
        1 => (),
        n => writeln!(out, "ambiguous: {n} declarations, narrow by path or owner").unwrap(),
    }
    if !named.is_empty() {
        writeln!(out, "files named {:?}", args.name).unwrap();
        let shown = if opts.all {
            named.len()
        } else {
            named.len().min(FILES_SHOWN)
        };
        for name in &named[..shown] {
            writeln!(out, "  {name}").unwrap();
        }
        if shown < named.len() {
            writeln!(out, "  +{} more (--all)", named.len() - shown).unwrap();
        }
        writeln!(
            out,
            "narrow by path: bykit inspect {} {}",
            args.name,
            read::quoted(&named[0])
        )
        .unwrap();
    }
    body.heads.clear();
    if !similar.is_empty() {
        let head = format!("paths containing {:?}", args.name);
        writeln!(out, "{head}").unwrap();
        body.heads.insert(head);
        let shown = if opts.all {
            similar.len()
        } else {
            similar.len().min(SIMILAR_SHOWN)
        };
        for (name, count) in &similar[..shown] {
            match count {
                Some(count) => {
                    let count = crate::search::plural(*count, "file");
                    writeln!(out, "  {name} ({count})").unwrap();
                }
                None => writeln!(out, "  {name}").unwrap(),
            }
        }
        let paths: Vec<_> = similar[..shown].iter().map(|(name, _)| name).collect();
        let mut fields =
            serde_json::Map::from_iter([("similarPaths".into(), serde_json::json!(paths))]);
        if shown < similar.len() {
            let more = similar.len() - shown;
            writeln!(out, "  +{more} more (--all)").unwrap();
            fields.insert("similarOmitted".into(), more.into());
        }
        body.fields = Some(fields);
    }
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
    if let Some((path, name, source)) = file {
        let found = if incomplete {
            " found (partial scan)"
        } else {
            ""
        };
        let head = format!("no declaration {:?}{found}; file {name}\n", args.name);
        let section = file_section(head, &path, &source, &scope, out.chars().count(), opts)?;
        out.insert_str(0, &section);
        // The file answers the call: no count of nothing, and `main` exits with 0.
        body.summary = None;
        body.fields = Some(serde_json::Map::from_iter([("file".into(), name.into())]));
    }
    body.text = out;
    Ok(body)
}
