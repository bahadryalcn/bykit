//! `bykit read a.ts:40-90 b.ts:10-30`: inline line ranges and several files in one call.
use super::{at_revision, line_range, read, read_range};
use crate::{
    paging::{Body, Opts},
    Result,
};
use std::path::{Path, PathBuf};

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
        specs.push(split_spec(arg));
    }
    specs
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
#[allow(clippy::too_many_arguments)]
pub fn read_many(
    specs: &[(PathBuf, Option<String>)],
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
            last_unnumbered = numbers == Some(false);
            let (start, end) = line_range(range)?;
            let snapshot = rev.map(|rev| at_revision(path, rev)).transpose()?;
            let text = read_range(
                path,
                (start, end),
                tag,
                snapshot.as_ref(),
                numbers.unwrap_or(true),
                false,
            )?
            .text;
            parts.push(format!("==> {shown}:{start}-{end} <==\n{text}"));
        } else {
            // An explicit source format skips the standalone overview. Let
            // the outer pager bound the combined text, including headers.
            let numbers = if outline || opts.all {
                numbers
            } else {
                Some(numbers.unwrap_or(false))
            };
            last_unnumbered = numbers == Some(false);
            let body = read(
                path, None, false, None, None, outline, pattern, rev, opts, numbers,
            )?;
            let text = if outline && body.text.is_empty() {
                "0 declarations".to_owned()
            } else {
                body.text
            };
            parts.push(format!("==> {shown} <==\n{text}"));
            partial.extend(body.partial);
        }
    }
    let mut text = parts.join("\n\n");
    // A final blank source line needs its own terminator before paging.
    if last_unnumbered && text.ends_with('\n') {
        text.push('\n');
    }
    Ok(Body {
        text,
        partial: (!partial.is_empty()).then(|| partial.join(" · ")),
        ..Default::default()
    })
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
