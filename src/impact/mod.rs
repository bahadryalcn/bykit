//! `bykit impact <PATH> [SCOPE ...]` and `bykit impact --symbol NAME [PATH ...]`:
//! conservative transitive reverse-dependency discovery and heuristic symbol call-site analysis.

mod symbol;
pub(crate) use symbol::scan_scoped;

use crate::{
    context::deps::{self, Language, RelatedTest, ReverseDependent},
    files::{self, display},
    input,
    paging::{Body, Opts},
    search::{self, plural, stopped},
    Result,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fmt::Write,
    path::PathBuf,
    time::{Duration, Instant},
};

pub const HELP: &str = "\
Examples:
  bykit impact src/auth.ts                       # conservative transitive reverse deps
  bykit impact src/auth.ts src tests --depth 3   # scope traversal and cap hop depth
  bykit impact src/auth.ts --imports             # also list direct outgoing local imports
  bykit impact src/auth --glob '!*.snap'         # impact of all supported files in a dir
  bykit impact --symbol parseCommand src         # declarations, likely call sites & refs
  bykit impact --symbol Engine.run --json        # structured JSON report

Path mode traces static local imports/mod/use/#include edges for JS/TS, Rust, Python, Go,
and C/C++, plus Go same-package *_test.go and conservative name-matched tests.
Symbol mode uses multi-language declarations and lexical call-site heuristics (not type-checked).
Honors .gitignore, skips binary/oversized files, is cycle-safe, and respects --budget/--all.";

#[derive(clap::Args)]
pub struct Args {
    /// Target file or directory (followed by optional scope paths), or scope paths with --symbol
    #[arg(value_name = "PATH")]
    pub paths: Vec<PathBuf>,
    /// Analyze declaration sites, likely call sites, and references for a symbol name
    #[arg(short = 's', long, value_name = "NAME")]
    pub symbol: Option<String>,
    /// Only paths or file names that match; with ! in front, all others (repeatable)
    #[arg(short = 'g', long, alias = "include")]
    pub glob: Vec<String>,
    /// Maximum reverse-dependency hops to traverse (default: 4, max: 32)
    #[arg(
        short = 'd',
        long = "depth",
        alias = "max-depth",
        value_name = "N",
        default_value_t = 4,
        value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(1..=32)
    )]
    pub depth: usize,
    /// Maximum impacted files or match groups to show per section (default: 50; up to 500 with --all)
    #[arg(
        long = "max-files",
        value_name = "N",
        value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(1..=500)
    )]
    pub max_files: Option<usize>,
    /// Path mode: also include direct outgoing local imports of the target
    #[arg(long)]
    pub imports: bool,
}

pub fn run(args: &Args, opts: &Opts, deadline: Option<Duration>) -> Result<Body> {
    if args.symbol.is_some() {
        return symbol::run(args, opts, deadline);
    }

    let Some(target) = args.paths.first() else {
        return Err(input("impact needs a target PATH or --symbol NAME"));
    };
    if !target.exists() {
        let place = files::looked_in(target);
        return Err(input(format!(
            "{}: path does not exist{place}",
            display(target)
        )));
    }

    let deadline_at = deadline.map(|limit| Instant::now() + limit);
    let (seeds, target_label, target_displays) = if target.is_file() {
        let Some(lang) = Language::of(target) else {
            return Err(input(format!(
                "{}: unsupported source type for dependency graph (supported: JS/TS, Rust, Python, Go, C/C++)",
                display(target)
            )));
        };
        let shown = display(target);
        let label = format!("{shown} ({})", lang.label());
        (vec![target.clone()], label, vec![shown])
    } else if target.is_dir() {
        let (dir_files, _) = search::walk_globs_and_skip(std::slice::from_ref(target), &args.glob)?;
        let mut seeds: Vec<(PathBuf, String)> = dir_files
            .into_iter()
            .filter(|p| Language::of(p).is_some())
            .map(|p| {
                let d = display(&p);
                (p, d)
            })
            .collect();
        seeds.sort_by(|a, b| a.1.cmp(&b.1));
        if seeds.is_empty() {
            return Err(input(format!(
                "{}: no supported source files found (supported: JS/TS, Rust, Python, Go, C/C++)",
                display(target)
            )));
        }
        let label = format!(
            "{} ({} source {})",
            display(target),
            seeds.len(),
            if seeds.len() == 1 { "file" } else { "files" }
        );
        let displays: Vec<String> = seeds.iter().map(|(_, d)| d.clone()).collect();
        let paths: Vec<PathBuf> = seeds.into_iter().map(|(p, _)| p).collect();
        (paths, label, displays)
    } else {
        return Err(input(format!(
            "{}: expected an existing file or directory",
            display(target)
        )));
    };

    let scope_paths = &args.paths[1..];
    let (walked, skipped) = search::walk_globs_and_skip(scope_paths, &args.glob)?;
    let mut scoped_files: Vec<(PathBuf, String)> = walked
        .into_iter()
        .map(|p| {
            let disp = display(&p);
            (p, disp)
        })
        .collect();
    scoped_files.sort_by(|a, b| a.1.cmp(&b.1));

    let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let impact = deps::reverse_impact(&seeds, &scoped_files, &root, args.depth, deadline_at);

    let direct: Vec<&ReverseDependent> =
        impact.dependents.iter().filter(|d| d.depth == 1).collect();
    let transitive: Vec<&ReverseDependent> =
        impact.dependents.iter().filter(|d| d.depth >= 2).collect();
    let max_observed_depth = transitive.iter().map(|d| d.depth).max().unwrap_or(0);

    let max_files = args.max_files.unwrap_or(if opts.all { 500 } else { 50 });
    let shown_direct = direct.len().min(max_files);
    let shown_transitive = transitive.len().min(max_files);
    let shown_tests = impact.related_tests.len().min(max_files);
    let shown_imports = impact.direct_imports.len().min(max_files);
    let omitted_direct = direct.len().saturating_sub(shown_direct);
    let omitted_transitive = transitive.len().saturating_sub(shown_transitive);
    let omitted_tests = impact.related_tests.len().saturating_sub(shown_tests);
    let omitted_imports = impact.direct_imports.len().saturating_sub(shown_imports);
    let total_truncated = omitted_direct
        + omitted_transitive
        + omitted_tests
        + if args.imports { omitted_imports } else { 0 };

    let mut heads = BTreeSet::new();
    let mut text = String::new();
    let _ = writeln!(text, "target: {target_label}");

    let direct_head = format!("direct dependents ({})", direct.len());
    heads.insert(direct_head.clone());
    let _ = writeln!(text, "{direct_head}");
    for dep in direct.iter().take(shown_direct) {
        let _ = writeln!(text, "  {}", format_dep_entry(dep));
    }
    if omitted_direct > 0 {
        let _ = writeln!(
            text,
            "  (+{} omitted by --max-files {max_files})",
            plural(omitted_direct, "file")
        );
    }

    let transitive_head = if transitive.is_empty() {
        "transitive dependents (0)".to_owned()
    } else {
        format!(
            "transitive dependents ({}, max depth {max_observed_depth})",
            transitive.len()
        )
    };
    heads.insert(transitive_head.clone());
    let _ = writeln!(text, "{transitive_head}");
    for dep in transitive.iter().take(shown_transitive) {
        let _ = writeln!(text, "  {}", format_dep_entry(dep));
    }
    if omitted_transitive > 0 {
        let _ = writeln!(
            text,
            "  (+{} omitted by --max-files {max_files})",
            plural(omitted_transitive, "file")
        );
    }

    let tests_head = format!("likely tests ({})", impact.related_tests.len());
    heads.insert(tests_head.clone());
    let _ = writeln!(text, "{tests_head}");
    for test in impact.related_tests.iter().take(shown_tests) {
        let _ = writeln!(text, "  {} ({})", test.display, test.kind.label());
    }
    if omitted_tests > 0 {
        let _ = writeln!(
            text,
            "  (+{} omitted by --max-files {max_files})",
            plural(omitted_tests, "file")
        );
    }

    if args.imports {
        let imports_head = format!("direct imports ({})", impact.direct_imports.len());
        heads.insert(imports_head.clone());
        let _ = writeln!(text, "{imports_head}");
        for imp in impact.direct_imports.iter().take(shown_imports) {
            let _ = writeln!(text, "  {imp}");
        }
        if omitted_imports > 0 {
            let _ = writeln!(
                text,
                "  (+{} omitted by --max-files {max_files})",
                plural(omitted_imports, "file")
            );
        }
    }

    if impact.depth_capped {
        let _ = writeln!(
            text,
            "note: traversal capped at --depth {}; deeper dependents may exist",
            args.depth
        );
    }
    if impact.cycles_detected > 0 {
        let _ = writeln!(
            text,
            "note: {} detected (traversal stayed cycle-safe)",
            plural(impact.cycles_detected, "cycle")
        );
    }

    let text = text.trim_end().to_owned();
    let summary = if impact.dependents.is_empty() && impact.related_tests.is_empty() {
        "0 dependents".to_owned()
    } else {
        let mut parts = vec![
            format!("{} direct", direct.len()),
            format!("{} transitive", transitive.len()),
        ];
        if !impact.related_tests.is_empty() {
            parts.push(plural(impact.related_tests.len(), "likely test"));
        }
        parts.join(", ")
    };

    let partial = build_partial_note(
        impact.stopped_early,
        deadline,
        skipped.note(),
        impact.skipped_files,
    );

    let mut body = Body {
        text,
        total: Some(impact.dependents.len()),
        summary: Some(summary),
        partial,
        heads,
        ..Default::default()
    };

    if opts.json {
        let mut entries: Vec<(&str, Value)> = vec![
            ("mode", json!("path")),
            ("targets", json!(target_displays)),
            ("maxDepth", json!(args.depth)),
            ("depthCapped", json!(impact.depth_capped)),
            ("cyclesDetected", json!(impact.cycles_detected)),
            ("truncatedFiles", json!(total_truncated)),
            ("conservative", json!(true)),
            (
                "directDependents",
                json!(direct
                    .iter()
                    .take(shown_direct)
                    .map(|d| json!({
                        "path": d.display,
                        "isTest": d.is_test,
                    }))
                    .collect::<Vec<_>>()),
            ),
            (
                "transitiveDependents",
                json!(transitive
                    .iter()
                    .take(shown_transitive)
                    .map(|d| json!({
                        "path": d.display,
                        "depth": d.depth,
                        "via": d.via,
                        "isTest": d.is_test,
                    }))
                    .collect::<Vec<_>>()),
            ),
            (
                "likelyTests",
                json!(impact
                    .related_tests
                    .iter()
                    .take(shown_tests)
                    .map(related_test_json)
                    .collect::<Vec<_>>()),
            ),
        ];
        if args.imports {
            entries.push((
                "directImports",
                json!(impact
                    .direct_imports
                    .iter()
                    .take(shown_imports)
                    .collect::<Vec<_>>()),
            ));
        }
        attach_json_fields(&mut body, opts, entries);
    }

    Ok(body)
}

fn format_dep_entry(dep: &ReverseDependent) -> String {
    let mut line = dep.display.clone();
    if dep.depth >= 2 {
        let _ = write!(line, " (depth {} via {})", dep.depth, dep.via);
    }
    if dep.is_test {
        line.push_str(" [test]");
    }
    line
}

fn related_test_json(test: &RelatedTest) -> Value {
    let mut obj = json!({
        "path": test.display,
        "reason": test.kind.label(),
    });
    if let Some(depth) = test.depth {
        obj["depth"] = json!(depth);
    }
    obj
}

fn build_partial_note(
    stopped_early: bool,
    deadline: Option<Duration>,
    walk_note: Option<String>,
    skipped_files: usize,
) -> Option<String> {
    let mut notes = Vec::new();
    if stopped_early {
        notes.push(stopped(deadline));
    }
    if skipped_files > 0 {
        notes.push(format!(
            "{} skipped (too large, binary, or unreadable)",
            plural(skipped_files, "file")
        ));
    }
    if let Some(note) = walk_note {
        notes.push(note);
    }
    (!notes.is_empty()).then(|| notes.join(" · "))
}

fn attach_json_fields(body: &mut Body, opts: &Opts, entries: Vec<(&str, Value)>) {
    if !opts.json {
        return;
    }
    const BASE_FRAME_CHARS: usize = 96;
    let room_for_fields = if opts.all {
        usize::MAX
    } else {
        opts.budget.saturating_sub(BASE_FRAME_CHARS) / 2
    };
    let mut used = 0usize;
    let mut map = serde_json::Map::new();
    for (key, value) in entries {
        let cost = key.len() + value.to_string().chars().count() + 4;
        if opts.all || used.saturating_add(cost) <= room_for_fields {
            used = used.saturating_add(cost);
            map.insert(key.to_owned(), value);
        }
    }
    if !map.is_empty() {
        body.fields = Some(map);
    }
}
