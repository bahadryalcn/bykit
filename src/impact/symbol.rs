//! `bykit impact --symbol NAME [PATH ...]`: declaration sites, likely call sites,
//! other identifier references, and conservative dependent files of declaring files.

use super::{attach_json_fields, build_partial_note, format_dep_entry, Args};
use crate::{
    context::deps::{self, Language, RelatedTest, ReverseDependent},
    files::{decoded_source, display, in_parallel},
    input,
    paging::{Body, Opts},
    read,
    search::{self, plural},
    Result,
};
use aho_corasick::AhoCorasick;
use serde_json::{json, Value};
use std::{
    borrow::Cow,
    collections::{BTreeSet, HashSet},
    fmt::Write,
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

const MAX_SYMBOL_FILE_BYTES: u64 = 1024 * 1024;
const SCAN_BATCH: usize = 64;
const LINE_CLIP_CHARS: usize = 160;

#[derive(Debug, Clone, PartialEq, Eq)]
struct DeclHit {
    path: String,
    line: usize,
    qualified: String,
    text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LineHit {
    line: usize,
    text: String,
}

#[derive(Default)]
struct FileScan {
    orig_path: PathBuf,
    display_path: String,
    declarations: Vec<(usize, String, String)>,
    call_sites: Vec<LineHit>,
    other_refs: Vec<LineHit>,
    skipped_large: bool,
    error: Option<crate::Error>,
}

/// The identifier that references spell: `Owner.name` and `Owner::name` use `name`.
pub(crate) fn symbol_needle(name: &str) -> &str {
    let last = name
        .rsplit(['.', ':'])
        .find(|part| !part.is_empty())
        .unwrap_or(name);
    last.strip_prefix("r#")
        .filter(|part| !part.is_empty())
        .unwrap_or(last)
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

fn is_hash_comment_ext(ext: &str) -> bool {
    matches!(
        ext,
        "py" | "pyi" | "rb" | "sh" | "bash" | "zsh" | "yaml" | "yml" | "toml" | "pl" | "r"
    )
}

fn is_python_ext(ext: &str) -> bool {
    matches!(ext, "py" | "pyi")
}

fn is_js_ext(ext: &str) -> bool {
    matches!(
        ext,
        "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs"
    )
}

fn is_jsx_ext(ext: &str) -> bool {
    matches!(ext, "tsx" | "jsx" | "js" | "ts")
}

#[derive(Default)]
struct MaskState {
    in_block_comment: bool,
    py_triple_quote: Option<u8>,
}

/// Replaces comments and string/char literals with ASCII spaces of the same byte length,
/// preserving exact byte offsets and valid UTF-8 boundaries.
fn mask_non_code(line: &str, ext: &str, state: &mut MaskState) -> String {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut out = Vec::with_capacity(len);
    let is_rust = ext == "rs";
    let is_py = is_python_ext(ext);
    let is_hash = is_hash_comment_ext(ext);
    let allow_c_comments = !is_hash;
    let allow_backtick = is_js_ext(ext) || ext == "go";

    let mut i = 0;
    while i < len {
        if let Some(q) = state.py_triple_quote {
            if bytes[i] == b'\\' && i + 1 < len {
                out.push(b' ');
                out.push(b' ');
                i += 2;
                continue;
            }
            if i + 2 < len && bytes[i] == q && bytes[i + 1] == q && bytes[i + 2] == q {
                out.extend_from_slice(b"   ");
                i += 3;
                state.py_triple_quote = None;
                continue;
            }
            out.push(b' ');
            i += 1;
            continue;
        }

        if state.in_block_comment {
            if i + 1 < len && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                out.extend_from_slice(b"  ");
                i += 2;
                state.in_block_comment = false;
                continue;
            }
            out.push(b' ');
            i += 1;
            continue;
        }

        let b = bytes[i];
        if allow_c_comments && b == b'/' && i + 1 < len {
            if bytes[i + 1] == b'/' {
                out.resize(len, b' ');
                break;
            }
            if bytes[i + 1] == b'*' {
                out.extend_from_slice(b"  ");
                i += 2;
                state.in_block_comment = true;
                continue;
            }
        }

        if is_hash && b == b'#' {
            out.resize(len, b' ');
            break;
        }

        if is_py
            && (b == b'"' || b == b'\'')
            && i + 2 < len
            && bytes[i + 1] == b
            && bytes[i + 2] == b
        {
            out.extend_from_slice(b"   ");
            i += 3;
            state.py_triple_quote = Some(b);
            continue;
        }

        if b == b'"' {
            out.push(b' ');
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    out.push(b' ');
                    out.push(b' ');
                    i += 2;
                    continue;
                }
                let ch = bytes[i];
                out.push(b' ');
                i += 1;
                if ch == b'"' {
                    break;
                }
            }
            continue;
        }

        if b == b'\'' {
            if is_rust {
                if let Some(advance) = rust_char_literal_len(line, i) {
                    out.resize(out.len() + advance, b' ');
                    i += advance;
                    continue;
                }
                // Rust lifetime (e.g. `'a`, `'static`): keep intact.
                out.push(b'\'');
                i += 1;
                continue;
            }
            out.push(b' ');
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    out.push(b' ');
                    out.push(b' ');
                    i += 2;
                    continue;
                }
                let ch = bytes[i];
                out.push(b' ');
                i += 1;
                if ch == b'\'' {
                    break;
                }
            }
            continue;
        }

        if allow_backtick && b == b'`' {
            out.push(b' ');
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    out.push(b' ');
                    out.push(b' ');
                    i += 2;
                    continue;
                }
                let ch = bytes[i];
                out.push(b' ');
                i += 1;
                if ch == b'`' {
                    break;
                }
            }
            continue;
        }

        out.push(b);
        i += 1;
    }

    String::from_utf8(out).expect("masked ASCII spaces preserve valid UTF-8")
}

/// If `line[start..]` starts with a Rust char literal (`'x'`, `'\n'`, `'\x7f'`, `'\u{1f600}'`),
/// returns its byte length; returns `None` for lifetimes like `'a` or `'static`.
fn rust_char_literal_len(line: &str, start: usize) -> Option<usize> {
    let bytes = line.as_bytes();
    let len = bytes.len();
    if start + 2 >= len || bytes[start] != b'\'' {
        return None;
    }
    if bytes[start + 1] == b'\\' {
        if start + 3 < len && bytes[start + 3] == b'\'' {
            return Some(4);
        }
        if start + 5 < len && bytes[start + 2] == b'x' && bytes[start + 5] == b'\'' {
            return Some(6);
        }
        if start + 4 < len && bytes[start + 2] == b'u' && bytes[start + 3] == b'{' {
            let limit = (start + 16).min(len);
            for end in (start + 5)..limit {
                if bytes[end] == b'\'' && bytes[end - 1] == b'}' {
                    return Some(end - start + 1);
                }
            }
        }
        return None;
    }
    if bytes[start + 1] == b'\'' {
        return None;
    }
    let ch = line[start + 1..].chars().next()?;
    let ch_len = ch.len_utf8();
    if bytes.get(start + 1 + ch_len) == Some(&b'\'') {
        Some(ch_len + 2)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineClass {
    None,
    LikelyCall,
    Reference,
}

fn is_import_or_module_line(trimmed: &str) -> bool {
    trimmed.starts_with("import ")
        || trimmed.starts_with("from ")
        || trimmed.starts_with("use ")
        || trimmed.starts_with("pub use ")
        || trimmed.starts_with("pub(crate) use ")
        || trimmed.starts_with("mod ")
        || trimmed.starts_with("pub mod ")
        || trimmed.starts_with("extern ")
        || trimmed.starts_with("export {")
        || trimmed.starts_with("export type {")
        || trimmed.starts_with("export * from")
        || trimmed.starts_with("package ")
}

fn preceding_word(before: &str) -> Option<&str> {
    let trimmed = before.trim_end();
    if trimmed.is_empty() {
        return None;
    }
    let start = trimmed.rfind(|c: char| !word(c)).map_or(0, |at| {
        at + trimmed[at..].chars().next().map_or(1, char::len_utf8)
    });
    let token = &trimmed[start..];
    (!token.is_empty()).then_some(token)
}

fn is_decl_keyword(token: &str) -> bool {
    matches!(
        token,
        "fn" | "def"
            | "function"
            | "func"
            | "class"
            | "struct"
            | "enum"
            | "trait"
            | "interface"
            | "type"
            | "mod"
            | "macro_rules"
    )
}

fn after_balanced_angles(after: &str) -> Option<&str> {
    let mut depth = 0usize;
    for (idx, ch) in after.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(&after[idx + 1..]);
                }
            }
            ';' | '{' | '}' => return None,
            _ => {}
        }
    }
    None
}

fn is_call_occurrence(code: &str, raw_line: &str, start: usize, end: usize, ext: &str) -> bool {
    let before = &code[..start];
    if preceding_word(before).is_some_and(is_decl_keyword) {
        return false;
    }

    let after = code[end..].trim_start();
    if after.starts_with('(') {
        return true;
    }

    // Rust turbofish call: `foo::<T>(...)`
    if let Some(rest) = after.strip_prefix("::") {
        let rest = rest.trim_start();
        if rest.starts_with('<')
            && after_balanced_angles(rest).is_some_and(|tail| tail.trim_start().starts_with('('))
        {
            return true;
        }
    }

    // Generic call: `foo<T>(...)` (TS, Java, C++, Go, etc.)
    if after.starts_with('<')
        && after_balanced_angles(after).is_some_and(|tail| tail.trim_start().starts_with('('))
    {
        return true;
    }

    // Rust macro invocation: `foo!(...)`, `foo![...]`, `foo!{...}`
    if ext == "rs" {
        if let Some(rest) = after.strip_prefix('!') {
            let rest = rest.trim_start();
            if rest.starts_with('(') || rest.starts_with('[') || rest.starts_with('{') {
                return true;
            }
        }
    }

    // JS/TS tagged template literal: foo`...` (raw_line keeps the backtick before masking)
    if is_js_ext(ext) && raw_line.get(end..).is_some_and(|s| s.starts_with('`')) {
        return true;
    }

    // JSX/TSX component invocation: `<MyComponent ...>` or `<MyComponent/>`
    if is_jsx_ext(ext)
        && code[start..end]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_uppercase())
    {
        let before_trim = before.trim_end();
        if before_trim.ends_with('<') && !before_trim.ends_with("</") {
            let after_raw = &code[end..];
            if after_raw.is_empty()
                || after_raw.starts_with(|c: char| c.is_whitespace() || matches!(c, '>' | '/'))
            {
                return true;
            }
        }
    }

    false
}

fn classify_code_line(code: &str, raw_line: &str, needle: &str, ext: &str) -> LineClass {
    let mut matches = Vec::new();
    for (at, _) in code.match_indices(needle) {
        let before_ok = !code[..at].chars().next_back().is_some_and(word);
        let after_ok = !code[at + needle.len()..].chars().next().is_some_and(word);
        if before_ok && after_ok {
            matches.push((at, at + needle.len()));
        }
    }
    if matches.is_empty() {
        return LineClass::None;
    }
    let trimmed = code.trim_start();
    if is_import_or_module_line(trimmed) {
        return LineClass::Reference;
    }
    if matches
        .iter()
        .any(|&(start, end)| is_call_occurrence(code, raw_line, start, end, ext))
    {
        LineClass::LikelyCall
    } else {
        LineClass::Reference
    }
}

fn clip_line(line: &str) -> String {
    let trimmed = line.trim();
    if trimmed.chars().count() <= LINE_CLIP_CHARS {
        return trimmed.to_owned();
    }
    let mut out: String = trimmed
        .chars()
        .take(LINE_CLIP_CHARS.saturating_sub(1))
        .collect();
    out.push('…');
    out
}

fn scan_file(
    path: PathBuf,
    display_path: String,
    name: &str,
    needle: &str,
    finder: &AhoCorasick,
) -> Option<FileScan> {
    let Ok(meta) = fs::metadata(&path) else {
        return None;
    };
    if !meta.is_file() {
        return None;
    }
    if meta.len() > MAX_SYMBOL_FILE_BYTES {
        return Some(FileScan {
            orig_path: path,
            display_path,
            skipped_large: true,
            ..Default::default()
        });
    }
    let Ok(bytes) = fs::read(&path) else {
        return None;
    };
    let utf16 = bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]);
    if !utf16 && bytes.contains(&0) {
        return None;
    }
    if !utf16 && !finder.is_match(&bytes) {
        return None;
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    let mut scan = FileScan {
        orig_path: path.clone(),
        display_path,
        ..Default::default()
    };

    let found = decoded_source(&path, &bytes).map(|raw| {
        let text = if raw.contains("\r\r\n") {
            Cow::Owned(raw.replace("\r\n", "\n"))
        } else {
            raw
        };
        if !text.contains(needle) {
            return (Vec::new(), Vec::new(), Vec::new());
        }
        let lines: Vec<&str> = text.lines().collect();
        let declared = read::declared(&text, &path, name);
        let declared_lines: BTreeSet<usize> = declared.iter().map(|(line, _)| *line).collect();
        let declarations: Vec<(usize, String, String)> = declared
            .into_iter()
            .filter_map(|(line, qualified)| {
                lines
                    .get(line)
                    .map(|src| (line + 1, qualified, clip_line(src)))
            })
            .collect();

        let mut call_sites = Vec::new();
        let mut other_refs = Vec::new();
        let mut mask_state = MaskState::default();
        for (idx, line) in lines.iter().enumerate() {
            let masked = mask_non_code(line, &ext, &mut mask_state);
            if declared_lines.contains(&idx) {
                continue;
            }
            match classify_code_line(&masked, line, needle, &ext) {
                LineClass::LikelyCall => call_sites.push(LineHit {
                    line: idx + 1,
                    text: clip_line(line),
                }),
                LineClass::Reference => other_refs.push(LineHit {
                    line: idx + 1,
                    text: clip_line(line),
                }),
                LineClass::None => {}
            }
        }
        (declarations, call_sites, other_refs)
    });

    match found {
        Ok((declarations, call_sites, other_refs)) => {
            if declarations.is_empty() && call_sites.is_empty() && other_refs.is_empty() {
                return None;
            }
            scan.declarations = declarations;
            scan.call_sites = call_sites;
            scan.other_refs = other_refs;
        }
        Err(error) => scan.error = Some(error),
    }

    Some(scan)
}

pub(crate) fn run(args: &Args, opts: &Opts, deadline: Option<Duration>) -> Result<Body> {
    scan_scoped(args, opts, deadline).map(|(body, _)| body)
}

pub(crate) type Scope = Vec<(PathBuf, String)>;

/// Retain the original walk for inspect, including its ignore and glob filters.
pub(crate) fn scan_scoped(
    args: &Args,
    opts: &Opts,
    deadline: Option<Duration>,
) -> Result<(Body, Scope)> {
    let raw_name = args.symbol.as_deref().unwrap_or_default();
    let needle = symbol_needle(raw_name);
    if raw_name.trim().is_empty() || needle.trim().is_empty() {
        return Err(input("impact --symbol needs a non-empty symbol name"));
    }

    let deadline_at = deadline.map(|limit| Instant::now() + limit);
    let (walked, mut skipped) = search::walk_globs_and_skip(&args.paths, &args.glob)?;
    let mut scoped_files: Vec<(PathBuf, String)> = walked
        .into_iter()
        .map(|p| {
            let disp = display(&p);
            (p, disp)
        })
        .collect();
    scoped_files.sort_by(|a, b| a.1.cmp(&b.1));

    let finder = AhoCorasick::new([needle]).map_err(|e| input(e.to_string()))?;
    let mut stopped_early = false;
    let mut skipped_large = 0usize;
    let mut declarations: Vec<DeclHit> = Vec::new();
    let mut call_groups: Vec<(String, Vec<LineHit>)> = Vec::new();
    let mut ref_groups: Vec<(String, Vec<LineHit>)> = Vec::new();
    let mut decl_paths: Vec<PathBuf> = Vec::new();
    let mut decl_path_seen: HashSet<PathBuf> = HashSet::new();

    for chunk in scoped_files.chunks(SCAN_BATCH) {
        if deadline_at.is_some_and(|limit| Instant::now() >= limit) {
            stopped_early = true;
            break;
        }
        let batch = chunk.to_vec();
        let results: Vec<Option<FileScan>> = in_parallel(batch, |(path, disp)| {
            scan_file(path, disp, raw_name, needle, &finder)
        });
        for file in results.into_iter().flatten() {
            if file.skipped_large {
                skipped_large += 1;
                continue;
            }
            if let Some(error) = file.error {
                skipped.add_path(&file.orig_path, error.message);
                continue;
            }
            if !file.declarations.is_empty() && decl_path_seen.insert(file.orig_path.clone()) {
                decl_paths.push(file.orig_path.clone());
            }
            for (line, qualified, text) in file.declarations {
                declarations.push(DeclHit {
                    path: file.display_path.clone(),
                    line,
                    qualified,
                    text,
                });
            }
            if !file.call_sites.is_empty() {
                call_groups.push((file.display_path.clone(), file.call_sites));
            }
            if !file.other_refs.is_empty() {
                ref_groups.push((file.display_path.clone(), file.other_refs));
            }
        }
    }

    let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let supported_decl_paths: Vec<PathBuf> = decl_paths
        .iter()
        .filter(|p| Language::of(p).is_some())
        .cloned()
        .collect();
    let decl_impact = if !supported_decl_paths.is_empty() && !stopped_early {
        deps::reverse_impact(
            &supported_decl_paths,
            &scoped_files,
            &root,
            args.depth,
            deadline_at,
        )
    } else {
        deps::ReverseImpact::default()
    };
    if decl_impact.stopped_early {
        stopped_early = true;
    }

    let max_files = args.max_files.unwrap_or(if opts.all { 500 } else { 50 });
    let total_calls: usize = call_groups.iter().map(|(_, hits)| hits.len()).sum();
    let total_refs: usize = ref_groups.iter().map(|(_, hits)| hits.len()).sum();
    let shown_call_groups = call_groups.len().min(max_files);
    let shown_ref_groups = ref_groups.len().min(max_files);
    let shown_deps = decl_impact.dependents.len().min(max_files);
    let omitted_call_files = call_groups.len().saturating_sub(shown_call_groups);
    let omitted_ref_files = ref_groups.len().saturating_sub(shown_ref_groups);
    let omitted_dep_files = decl_impact.dependents.len().saturating_sub(shown_deps);

    let mut heads = BTreeSet::new();
    let mut text = String::new();
    if raw_name == needle {
        let _ = writeln!(
            text,
            "symbol: {raw_name} (heuristic lexical call-site scan)"
        );
    } else {
        let _ = writeln!(
            text,
            "symbol: {raw_name} (matching identifier '{needle}'; heuristic lexical call-site scan)"
        );
    }

    let decl_head = format!("declarations ({})", declarations.len());
    heads.insert(decl_head.clone());
    let _ = writeln!(text, "{decl_head}");
    for hit in &declarations {
        let owner = if hit.qualified == needle {
            String::new()
        } else {
            format!("  ({})", hit.qualified)
        };
        let _ = writeln!(text, "  {}:{}  {}{owner}", hit.path, hit.line, hit.text);
    }

    let calls_head = format!(
        "likely call sites ({total_calls} in {})",
        plural(call_groups.len(), "file")
    );
    heads.insert(calls_head.clone());
    let _ = writeln!(text, "{calls_head}");
    for (file, hits) in call_groups.iter().take(shown_call_groups) {
        let file_head = format!("  {file}");
        heads.insert(file_head.clone());
        let _ = writeln!(text, "{file_head}");
        for hit in hits {
            let _ = writeln!(text, "    {}: {}", hit.line, hit.text);
        }
    }
    if omitted_call_files > 0 {
        let _ = writeln!(
            text,
            "  (+{} omitted by --max-files {max_files})",
            plural(omitted_call_files, "file")
        );
    }

    let refs_head = format!(
        "other references ({total_refs} in {})",
        plural(ref_groups.len(), "file")
    );
    heads.insert(refs_head.clone());
    let _ = writeln!(text, "{refs_head}");
    for (file, hits) in ref_groups.iter().take(shown_ref_groups) {
        let file_head = format!("  {file}");
        heads.insert(file_head.clone());
        let _ = writeln!(text, "{file_head}");
        for hit in hits {
            let _ = writeln!(text, "    {}: {}", hit.line, hit.text);
        }
    }
    if omitted_ref_files > 0 {
        let _ = writeln!(
            text,
            "  (+{} omitted by --max-files {max_files})",
            plural(omitted_ref_files, "file")
        );
    }

    if !decl_impact.dependents.is_empty() || !decl_impact.related_tests.is_empty() {
        let deps_head = format!(
            "declaring-file dependents ({})",
            decl_impact.dependents.len()
        );
        heads.insert(deps_head.clone());
        let _ = writeln!(text, "{deps_head}");
        for dep in decl_impact.dependents.iter().take(shown_deps) {
            let _ = writeln!(text, "  {}", format_dep_entry(dep));
        }
        if omitted_dep_files > 0 {
            let _ = writeln!(
                text,
                "  (+{} omitted by --max-files {max_files})",
                plural(omitted_dep_files, "file")
            );
        }
        if !decl_impact.related_tests.is_empty() {
            let tests_head = format!("likely tests ({})", decl_impact.related_tests.len());
            heads.insert(tests_head.clone());
            let _ = writeln!(text, "{tests_head}");
            for test in &decl_impact.related_tests {
                let _ = writeln!(text, "  {} ({})", test.display, test.kind.label());
            }
        }
    }

    if decl_impact.depth_capped {
        let _ = writeln!(
            text,
            "note: declaring-file traversal capped at --depth {}; deeper dependents may exist",
            args.depth
        );
    }
    if decl_impact.cycles_detected > 0 {
        let _ = writeln!(
            text,
            "note: {} detected (traversal stayed cycle-safe)",
            plural(decl_impact.cycles_detected, "cycle")
        );
    }

    let text = text.trim_end().to_owned();
    let mut summary_parts = vec![
        plural(declarations.len(), "declaration"),
        plural(total_calls, "likely call site"),
        plural(total_refs, "other reference"),
    ];
    if !decl_impact.dependents.is_empty() {
        summary_parts.push(plural(decl_impact.dependents.len(), "dependent file"));
    }
    let summary = summary_parts.join(", ");

    let partial = build_partial_note(
        stopped_early,
        deadline,
        skipped.note(),
        skipped_large + decl_impact.skipped_files,
    );

    let mut body = Body {
        text,
        total: Some(declarations.len() + total_calls + total_refs),
        summary: Some(summary),
        partial,
        heads,
        ..Default::default()
    };

    if opts.json {
        let mut entries: Vec<(&str, Value)> = vec![
            ("mode", json!("symbol")),
            ("symbol", json!(raw_name)),
            ("needle", json!(needle)),
            ("heuristic", json!(true)),
            ("maxDepth", json!(args.depth)),
            ("depthCapped", json!(decl_impact.depth_capped)),
            ("cyclesDetected", json!(decl_impact.cycles_detected)),
            (
                "truncatedFiles",
                json!(omitted_call_files + omitted_ref_files + omitted_dep_files),
            ),
            (
                "declarations",
                json!(declarations
                    .iter()
                    .map(|h| json!({
                        "path": h.path,
                        "line": h.line,
                        "qualified": h.qualified,
                        "text": h.text,
                    }))
                    .collect::<Vec<_>>()),
            ),
            (
                "likelyCallSites",
                json!(call_groups
                    .iter()
                    .take(shown_call_groups)
                    .flat_map(|(file, hits)| hits.iter().map(move |h| json!({
                        "path": file,
                        "line": h.line,
                        "text": h.text,
                    })))
                    .collect::<Vec<_>>()),
            ),
            (
                "otherReferences",
                json!(ref_groups
                    .iter()
                    .take(shown_ref_groups)
                    .flat_map(|(file, hits)| hits.iter().map(move |h| json!({
                        "path": file,
                        "line": h.line,
                        "text": h.text,
                    })))
                    .collect::<Vec<_>>()),
            ),
        ];
        if !decl_impact.dependents.is_empty() {
            entries.push((
                "dependentFiles",
                json!(decl_impact
                    .dependents
                    .iter()
                    .take(shown_deps)
                    .map(dep_to_json)
                    .collect::<Vec<_>>()),
            ));
        }
        if !decl_impact.related_tests.is_empty() {
            entries.push((
                "likelyTests",
                json!(decl_impact
                    .related_tests
                    .iter()
                    .map(test_to_json)
                    .collect::<Vec<_>>()),
            ));
        }
        attach_json_fields(&mut body, opts, entries);
    }

    Ok((body, scoped_files))
}

fn dep_to_json(dep: &ReverseDependent) -> Value {
    json!({
        "path": dep.display,
        "depth": dep.depth,
        "via": dep.via,
        "isTest": dep.is_test,
    })
}

fn test_to_json(test: &RelatedTest) -> Value {
    let mut obj = json!({
        "path": test.display,
        "reason": test.kind.label(),
    });
    if let Some(depth) = test.depth {
        obj["depth"] = json!(depth);
    }
    obj
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classify(line: &str, needle: &str, ext: &str) -> LineClass {
        let mut state = MaskState::default();
        let masked = mask_non_code(line, ext, &mut state);
        classify_code_line(&masked, line, needle, ext)
    }

    #[test]
    fn classifies_calls_references_and_ignores_comments_and_strings() {
        assert_eq!(
            classify("const x = parseCommand(input);", "parseCommand", "ts"),
            LineClass::LikelyCall
        );
        assert_eq!(
            classify(
                "const x = parseCommand<Token>(input);",
                "parseCommand",
                "ts"
            ),
            LineClass::LikelyCall
        );
        assert_eq!(
            classify("let x = parse::<u32>(input);", "parse", "rs"),
            LineClass::LikelyCall
        );
        assert_eq!(
            classify("my_macro!(a, b);", "my_macro", "rs"),
            LineClass::LikelyCall
        );
        assert_eq!(
            classify("return <AlertBanner open />", "AlertBanner", "tsx"),
            LineClass::LikelyCall
        );
        assert_eq!(
            classify(
                "import { parseCommand } from './parser';",
                "parseCommand",
                "ts"
            ),
            LineClass::Reference
        );
        assert_eq!(
            classify("items.map(parseCommand);", "parseCommand", "ts"),
            LineClass::Reference
        );
        assert_eq!(
            classify("// parseCommand(input);", "parseCommand", "ts"),
            LineClass::None
        );
        assert_eq!(
            classify("const s = \"parseCommand(input)\";", "parseCommand", "ts"),
            LineClass::None
        );
        assert_eq!(
            classify("# parse_cmd(x)", "parse_cmd", "py"),
            LineClass::None
        );
    }

    #[test]
    fn rust_lifetimes_do_not_swallow_following_calls() {
        assert_eq!(
            classify("fn run<'a>(x: &'a str) { parse(x); }", "parse", "rs"),
            LineClass::LikelyCall
        );
        assert_eq!(
            classify("let ch = 'x'; parse(ch);", "parse", "rs"),
            LineClass::LikelyCall
        );
        assert_eq!(
            classify("let q = '\\''; parse(q);", "parse", "rs"),
            LineClass::LikelyCall
        );
    }

    #[test]
    fn multiline_block_comments_and_python_docstrings_are_masked() {
        let mut state = MaskState::default();
        assert_eq!(
            classify_code_line(
                &mask_non_code("/* start", "ts", &mut state),
                "/* start",
                "foo",
                "ts"
            ),
            LineClass::None
        );
        assert_eq!(
            classify_code_line(
                &mask_non_code("   foo(1);", "ts", &mut state),
                "   foo(1);",
                "foo",
                "ts"
            ),
            LineClass::None
        );
        assert_eq!(
            classify_code_line(
                &mask_non_code("end */ foo(2);", "ts", &mut state),
                "end */ foo(2);",
                "foo",
                "ts"
            ),
            LineClass::LikelyCall
        );

        let mut py_state = MaskState::default();
        let _ = mask_non_code("\"\"\"", "py", &mut py_state);
        assert_eq!(
            classify_code_line(
                &mask_non_code("foo(1)", "py", &mut py_state),
                "foo(1)",
                "foo",
                "py"
            ),
            LineClass::None
        );
        let _ = mask_non_code("\"\"\"", "py", &mut py_state);
        assert_eq!(
            classify_code_line(
                &mask_non_code("foo(2)", "py", &mut py_state),
                "foo(2)",
                "foo",
                "py"
            ),
            LineClass::LikelyCall
        );
    }
}
