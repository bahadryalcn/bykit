//! `bykit read a.ts:40-90 b.ts:10-30`: inline line ranges and several files in one call.
use super::{
    at_revision, compact_heading, line_range, outlined, read, read_range, source_extension,
};
use crate::{
    input,
    paging::{Body, Opts},
    Result,
};
use std::path::{Path, PathBuf};

/// A file and its line range.
pub type Spec = (PathBuf, Option<String>);

/// Heads the output when some of the given files could not be read. The command then fails.
pub const NOT_READ: &str = "not read: ";

/// A given path that shows nothing.
pub struct Unread {
    path: String,
    why: String,
    error: crate::Error,
}

impl Unread {
    fn new(path: &Path, rev: Option<&str>, error: crate::Error) -> Self {
        let shown = crate::files::display(path);
        let why = if rev.is_none() && !path.exists() {
            // One line for each file, as `naming` puts them on one.
            format!(
                "no such file{}",
                crate::files::elsewhere(path).unwrap_or_default()
            )
        } else {
            let message = error.message.as_str();
            message
                .strip_prefix(&format!("{shown}: "))
                .unwrap_or(message)
                .to_owned()
        };
        Self {
            path: shown,
            why,
            error,
        }
    }
}

/// One error for paths that all failed, each message once.
pub fn unread_error(unread: Vec<Unread>) -> crate::Error {
    let mut errors = unread.into_iter().map(|file| file.error);
    let mut first = errors.next().unwrap_or_else(|| input("no files"));
    let mut seen = vec![first.message.clone()];
    for error in errors {
        if !seen.contains(&error.message) {
            seen.push(error.message);
        }
    }
    first.message = seen.join("\n");
    first
}

/// The default page size of a read with an explicit line range and no `--budget`: a range
/// the agent chose should not be cut at the general 4,000 characters.
pub const RANGE_BUDGET: usize = 16_000;

/// A positional `FILE`, `FILE:A-B` or `FILE:A:B`, split into the path and the range `A:B`.
/// A path that exists as written is never split, and a Windows drive letter (`C:\a.rs:1-9`)
/// stays part of the path because only the last one or two `:` parts are read as numbers.
pub fn split_spec(arg: &Path) -> (PathBuf, Option<String>) {
    let whole = || (arg.to_path_buf(), None);
    if arg.exists() {
        return whole();
    }
    let Some(text) = arg.to_str() else {
        return whole();
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let Some((head, last)) = text.rsplit_once(':') else {
        return whole();
    };
    // FILE:A-B
    if let Some((a, b)) = last.split_once('-') {
        if digits(a) && digits(b) && !head.is_empty() {
            return (PathBuf::from(head), Some(format!("{a}:{b}")));
        }
        return whole();
    }
    // FILE:A:B
    if digits(last) {
        if let Some((path, a)) = head.rsplit_once(':') {
            if digits(a) && !path.is_empty() {
                return (PathBuf::from(path), Some(format!("{a}:{last}")));
            }
        }
    }
    whole()
}

/// The positional arguments of `read` as files with their ranges: `FILE:A-B`, and a bare
/// `A:B` or `A-B` after a file (`bykit read a.ts 40:90`) that is not itself a file.
pub fn specs(paths: &[PathBuf]) -> Vec<(PathBuf, Option<String>)> {
    let mut specs: Vec<(PathBuf, Option<String>)> = Vec::new();
    for arg in paths {
        if let (Some(range), Some((path, before))) = (bare_range(arg), specs.last_mut()) {
            if before.is_none() {
                *before = Some(range);
            } else {
                let path = path.clone();
                specs.push((path, Some(range)));
            }
            continue;
        }
        if let Some((path, ranges)) = split_ranges(arg) {
            specs.extend(ranges.into_iter().map(|range| (path.clone(), Some(range))));
            continue;
        }
        specs.push(split_spec(arg));
    }
    specs
}

/// `FILE:A-B,C-D`: several ranges of one file.
fn split_ranges(arg: &Path) -> Option<(PathBuf, Vec<String>)> {
    if arg.exists() {
        return None;
    }
    let (path, ranges) = arg.to_str()?.rsplit_once(':')?;
    if path.is_empty() || !ranges.contains(',') {
        return None;
    }
    let ranges: Option<Vec<String>> = ranges
        .split(',')
        .map(|range| bare_range(Path::new(range)))
        .collect();
    Some((PathBuf::from(path), ranges?))
}

/// Whether the argument is a file pattern, not the name of an existing file.
pub fn is_pattern(path: &Path) -> bool {
    path.to_str().is_some_and(|text| text.contains(WILDCARDS)) && !path.exists()
}

const WILDCARDS: [char; 4] = ['*', '?', '[', '{'];

/// Replaces each file pattern by the files it matches, as a shell does: PowerShell and cmd
/// pass `src/*/index.ts` on as it is. `*` stays inside one folder and `**` crosses folders.
/// Ignored files are left out. The second list has the patterns without a match.
pub fn matched(specs: Vec<Spec>) -> Result<(Vec<Spec>, Vec<Unread>)> {
    let mut files = Vec::new();
    let mut missed = Vec::new();
    for (path, range) in specs {
        if !is_pattern(&path) {
            files.push((path, range));
            continue;
        }
        let found = files_like(&path, false)?;
        if found.is_empty() {
            let shown = crate::files::display(&path);
            missed.push(Unread {
                error: input(format!("no file matches {shown}")).with_reason("not_found"),
                why: "no file matches".into(),
                path: shown,
            });
            continue;
        }
        files.extend(found.into_iter().map(|file| (file, range.clone())));
    }
    Ok((files, missed))
}

/// `paths` with each file pattern replaced by the files it matches, also by ignored ones with
/// `ignored`. A pattern without a match is an error.
pub fn expanded(paths: &[PathBuf], ignored: bool) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for path in paths {
        if !is_pattern(path) {
            files.push(path.clone());
            continue;
        }
        let found = files_like(path, ignored)?;
        if found.is_empty() {
            let shown = crate::files::display(path);
            return Err(input(format!("no file matches {shown}")).with_reason("not_found"));
        }
        files.extend(found);
    }
    Ok(files)
}

/// Whether an argument after a file can only be the name of a declaration: no file has it,
/// and it is not written as a path or a range.
pub fn is_name(arg: &Path) -> bool {
    let extension = source_extension(arg);
    !arg.exists()
        && !is_pattern(arg)
        && !arg.to_string_lossy().contains(['/', '\\'])
        && bare_range(arg).is_none()
        && split_spec(arg).1.is_none()
        && split_ranges(arg).is_none()
        && !outlined(&extension)
        && !matches!(
            extension.as_str(),
            "json" | "toml" | "yaml" | "yml" | "txt" | "css" | "html" | "xml" | "log" | "lock"
        )
}

fn files_like(pattern: &Path, ignored: bool) -> Result<Vec<PathBuf>> {
    let text = pattern.to_string_lossy();
    // Only on Windows is `\\` a separator and no escape.
    let text = if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text.into_owned()
    };
    let text = text.strip_prefix("./").unwrap_or(&text);
    let wild = text.find(WILDCARDS).unwrap_or(text.len());
    // The folder before the first wildcard, with its `/`.
    let mut cut = text[..wild].rfind('/').map_or(0, |at| at + 1);
    // A folder that is there as written wins over its reading as a pattern: `app/[id]/*.ts`.
    while let Some(slash) = text[cut..].find('/') {
        if !Path::new(&text[..cut + slash]).is_dir() {
            break;
        }
        cut += slash + 1;
    }
    let (folder, rest) = text.split_at(cut);
    let matcher = globset::GlobBuilder::new(&crate::names::composed(rest))
        .literal_separator(true)
        .build()
        .map_err(|err| input(err.to_string()))?
        .compile_matcher();
    let root = Path::new(if folder.is_empty() { "." } else { folder });
    // `{a/b,c}` can hold separators too, so this is the deepest a match can be.
    let depth = (!rest.contains("**")).then(|| rest.split('/').count());
    let mut walk = ignore::WalkBuilder::new(root);
    if ignored {
        walk.standard_filters(false);
    }
    let mut found: Vec<PathBuf> = walk
        .require_git(false)
        .hidden(false)
        .max_depth(depth)
        .filter_entry(|entry| entry.file_name() != ".git")
        .build()
        .flatten()
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| {
            let inside = entry.path().strip_prefix(root).ok()?;
            let name = crate::names::composed(&inside.to_string_lossy()).into_owned();
            matcher
                .is_match(name)
                .then(|| Path::new(folder).join(inside))
        })
        .collect();
    found.sort();
    Ok(found)
}

/// `A:B` or `A-B` as `A:B`, for an argument that is no existing path.
fn bare_range(arg: &Path) -> Option<String> {
    let text = arg.to_str()?;
    let (a, b) = text.split_once([':', '-'])?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    (digits(a) && digits(b) && !arg.exists()).then(|| format!("{a}:{b}"))
}

/// One stable, paged stream for several files. Never mix a single-file
/// overview on the first page with full source on the following pages.
/// A file that cannot be read does not hide the others: the first line names it, together with
/// the `unread` patterns without a match.
#[allow(clippy::too_many_arguments)]
pub fn read_many(
    specs: &[Spec],
    mut unread: Vec<Unread>,
    lines: Option<&str>,
    tag: bool,
    outline: bool,
    pattern: Option<&str>,
    rev: Option<&str>,
    opts: &Opts,
    numbers: Option<bool>,
) -> Result<Body> {
    let mut parts = Vec::new();
    let mut partial = Vec::new();
    let mut last_unnumbered = false;
    for (path, inline) in specs {
        let shown = crate::files::display(path);
        if let Some(range) = inline.as_deref().or(lines) {
            // The header has the first line, and a tag comes with its numbered lines.
            let numbered = numbers.unwrap_or(tag);
            last_unnumbered = !numbered;
            let (start, end) = line_range(range)?;
            let snapshot = match rev.map(|rev| at_revision(path, rev)).transpose() {
                Ok(snapshot) => snapshot,
                Err(error) => {
                    unread.push(Unread::new(path, rev, error));
                    continue;
                }
            };
            let body = read_range(path, (start, end), tag, snapshot.as_ref(), numbered, false);
            match body {
                Ok(body) => parts.push(format!("==> {shown}:{start}-{end} <==\n{}", body.text)),
                Err(error) => unread.push(Unread::new(path, rev, error)),
            }
        } else {
            // An explicit source format skips the standalone overview. Let
            // the outer pager bound the combined text, including headers.
            let numbers = if outline || opts.all {
                numbers
            } else {
                Some(numbers.unwrap_or(false))
            };
            last_unnumbered = numbers == Some(false);
            let body = match read(
                path, None, false, None, None, outline, pattern, rev, opts, numbers,
            ) {
                Ok(body) => body,
                Err(error) => {
                    unread.push(Unread::new(path, rev, error));
                    continue;
                }
            };
            let text = if outline && body.text.is_empty() {
                "0 declarations".to_owned()
            } else {
                body.text
            };
            parts.push(format!("==> {shown} <==\n{text}"));
            partial.extend(body.partial);
        }
    }
    if parts.is_empty() && !unread.is_empty() {
        return Err(unread_error(unread));
    }
    let mut text = parts.join("\n\n");
    // A final blank source line needs its own terminator before paging.
    if last_unnumbered && text.ends_with('\n') {
        text.push('\n');
    }
    let body = Body {
        text,
        partial: (!partial.is_empty()).then(|| partial.join(" · ")),
        ..Default::default()
    };
    Ok(naming(body, unread))
}

/// `body` with a first line that names what could not be read.
fn naming(mut body: Body, unread: Vec<Unread>) -> Body {
    if !unread.is_empty() {
        let named = |file: &Unread| format!("{} ({})", file.path, file.why);
        let names: Vec<String> = unread.iter().map(named).collect();
        body.summary = Some(format!("{NOT_READ}{}", names.join(", ")));
        body.summary_first = true;
        let paths: Vec<&str> = unread.iter().map(|file| file.path.as_str()).collect();
        body.fields = Some(serde_json::Map::from_iter([
            ("partial".into(), true.into()),
            ("notRead".into(), paths.into()),
        ]));
    }
    body
}

/// Each declaration of `symbols` in each file, under a header with its lines. What is not
/// there is named first, and the command then fails.
pub fn read_symbols(
    specs: &[Spec],
    mut unread: Vec<Unread>,
    symbols: &[String],
    rev: Option<&str>,
    opts: &Opts,
    numbers: Option<bool>,
) -> Result<Body> {
    let mut parts = Vec::new();
    for (path, _) in specs {
        let shown = crate::files::display(path);
        if rev.is_none() && !path.exists() {
            let error = input(format!("{shown}: no such file")).with_reason("not_found");
            unread.push(Unread::new(path, rev, error));
            continue;
        }
        for name in symbols {
            let body = read(
                path,
                None,
                false,
                Some(name),
                None,
                false,
                None,
                rev,
                opts,
                numbers,
            );
            let mut body = match body {
                Ok(body) => body,
                Err(error) => {
                    let mut file = Unread::new(path, rev, error);
                    // The heading is one line.
                    file.why = file.why.replace('\n', "; ");
                    unread.push(file);
                    continue;
                }
            };
            compact_heading(&mut body);
            // The heading is that of a range of several files: `FILE:A-B`.
            let lines = body
                .summary
                .map(|lines| format!(":{}", lines.replace(':', "-")));
            let note = body.file_lines.and_then(|file| file.note);
            let note = note.map(|note| format!("({note})\n")).unwrap_or_default();
            let lines = lines.unwrap_or_default();
            parts.push(format!("==> {shown}{lines} <==\n{note}{}", body.text));
        }
    }
    if parts.is_empty() && !unread.is_empty() {
        return Err(unread_error(unread));
    }
    Ok(naming(Body::text(parts.join("\n\n")), unread))
}

#[cfg(test)]
mod tests {
    use super::split_spec;
    use std::path::{Path, PathBuf};

    fn split(arg: &str) -> (PathBuf, Option<String>) {
        split_spec(Path::new(arg))
    }

    #[test]
    fn inline_ranges_are_split_from_the_path() {
        for (arg, path, range) in [
            ("missing/a.ts:40-90", "missing/a.ts", Some("40:90")),
            ("missing/a.ts:40:90", "missing/a.ts", Some("40:90")),
            (
                r"C:\missing\foo.rs:10-20",
                r"C:\missing\foo.rs",
                Some("10:20"),
            ),
            (
                r"C:\missing\foo.rs:10:20",
                r"C:\missing\foo.rs",
                Some("10:20"),
            ),
            ("C:/missing/foo.rs:3-4", "C:/missing/foo.rs", Some("3:4")),
            // No range, or not a range: the argument is the path.
            ("missing/a.ts", "missing/a.ts", None),
            (r"C:\missing\foo.rs", r"C:\missing\foo.rs", None),
            ("missing/a.ts:40", "missing/a.ts:40", None),
            ("missing/a.ts:x-9", "missing/a.ts:x-9", None),
            ("missing/a.ts:4-", "missing/a.ts:4-", None),
            (":1-2", ":1-2", None),
        ] {
            let (got_path, got_range) = split(arg);
            assert_eq!(got_path, PathBuf::from(path), "{arg}");
            assert_eq!(got_range.as_deref(), range, "{arg}");
        }
    }

    #[test]
    fn an_existing_path_is_never_split() {
        let dir = tempfile::tempdir().unwrap();
        // `:` is not allowed in Windows file names, so this checks the rule only elsewhere.
        let name = dir.path().join("a.ts:1-2");
        if std::fs::write(&name, "x").is_ok() && name.exists() {
            assert_eq!(split_spec(&name), (name.clone(), None));
        }
    }
}
