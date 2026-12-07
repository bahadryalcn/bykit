//! `bykit read a.ts:40-90 b.ts:10-30`: inline line ranges and several files in one call.
use super::{at_revision, line_range, read, read_ranges};
use crate::{
    input,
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

/// One file of a `read` with several files or ranges: what it shows.
enum Section {
    /// Numbered ranges under one header.
    Ranges(String),
    /// A whole file, if it fits in what is left of the page: (path, numbered text, lines).
    Whole(PathBuf, String, usize),
}

/// The ranges of one file as `A-B,C-D` (cut at its end), after the path in a header.
fn spans(ranges: &[(usize, usize)], total: usize) -> String {
    ranges
        .iter()
        .map(|&(start, end)| {
            if start > total {
                format!("{start}-{end} (past the end)")
            } else {
                format!("{start}-{}", end.min(total))
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// Sorted ranges, with those that overlap or touch joined, so no line is shown twice.
fn merged(mut ranges: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    ranges.sort_unstable();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (start, end) in ranges {
        match out.last_mut() {
            Some(last) if start <= last.1.saturating_add(1) => last.1 = last.1.max(end),
            _ => out.push((start, end)),
        }
    }
    out
}

/// The first lines of a numbered text that fit in `budget` characters: the range of a page.
fn fitting(text: &str, budget: usize) -> usize {
    let mut used = 0;
    let mut count = 0;
    for line in text.lines() {
        used += line.chars().count() + 1;
        if used > budget && count > 0 {
            break;
        }
        count += 1;
    }
    count
}

/// Several files or ranges in one call. A file with ranges shows them under one header, with
/// ranges that overlap or touch joined (each range with its own header and tag under
/// `--tag`). A file without a range uses `--lines`, else `--outline`, else it is shown whole
/// while the page has room, and as its outline when it does not; the last line then names
/// the next call. `--rev` reads every file at that revision.
#[allow(clippy::too_many_arguments)]
pub fn read_many(
    specs: &[(PathBuf, Option<String>)],
    lines: Option<&str>,
    tag: bool,
    outline: bool,
    pattern: Option<&str>,
    rev: Option<&str>,
    opts: &Opts,
) -> Result<Body> {
    // The files in the order first named, each with its ranges; `None` for no range.
    let mut files: Vec<(&PathBuf, Vec<Option<&str>>)> = Vec::new();
    for (path, inline) in specs {
        let range = inline.as_deref().or(lines);
        match files.iter_mut().find(|(seen, _)| *seen == path) {
            Some((_, ranges)) if !tag => ranges.push(range),
            _ => files.push((path, vec![range])),
        }
    }
    let mut sections = Vec::new();
    let mut partial = Vec::new();
    for (path, ranges) in files {
        let shown = crate::files::display(path);
        let snapshot = rev.map(|rev| at_revision(path, rev)).transpose()?;
        if ranges.iter().all(Option::is_some) {
            let parsed = ranges
                .iter()
                .flatten()
                .map(|range| line_range(range))
                .collect::<Result<Vec<_>>>()?;
            let parsed = if tag { parsed } else { merged(parsed) };
            let (texts, total) = read_ranges(path, &parsed, tag, snapshot.as_ref())?;
            let texts: Vec<String> = texts
                .into_iter()
                .zip(&parsed)
                .map(|(text, &(start, end))| {
                    if start > total {
                        super::past_end(start, end, total)
                    } else {
                        text
                    }
                })
                .collect();
            sections.push(Section::Ranges(format!(
                "==> {shown}:{} of {total} <==\n{}",
                spans(&parsed, total),
                texts.join("\n…\n")
            )));
        } else if outline {
            let body = read(path, None, false, None, None, true, pattern, rev, opts)?;
            let text = if body.text.is_empty() {
                "0 declarations".to_owned()
            } else {
                body.text
            };
            sections.push(Section::Ranges(format!("==> {shown} <==\n{text}")));
            partial.extend(body.partial);
        } else if path.is_dir() && rev.is_none() {
            return Err(input(format!(
                "{shown}: is a directory; list its declarations with: bykit read {shown} --outline"
            )));
        } else {
            let (mut texts, total) =
                read_ranges(path, &[(1, usize::MAX)], false, snapshot.as_ref())?;
            sections.push(Section::Whole(path.clone(), texts.remove(0), total));
        }
    }
    // Whole files share the page: each one that does not fit shows its outline instead.
    let mut used: usize = sections
        .iter()
        .map(|section| match section {
            Section::Ranges(text) => text.chars().count() + 2,
            Section::Whole(..) => 0,
        })
        .sum();
    let mut parts = Vec::new();
    let mut left = Vec::new();
    let mut next = None;
    for section in sections {
        match section {
            Section::Ranges(text) => parts.push(text),
            Section::Whole(path, text, total) => {
                let shown = crate::files::display(&path);
                let header = match total {
                    0 => format!("==> {shown} (empty) <=="),
                    _ => format!("==> {shown}:1-{total} of {total} <=="),
                };
                let cost = header.chars().count() + text.chars().count() + 2;
                if opts.all || used + cost <= opts.budget {
                    used += cost;
                    parts.push(if text.is_empty() {
                        header
                    } else {
                        format!("{header}\n{text}")
                    });
                    continue;
                }
                let body = read(&path, None, false, None, None, true, None, rev, opts)?;
                let outline = match body.text.as_str() {
                    "" => "0 declarations".to_owned(),
                    text => text.to_owned(),
                };
                let outline = format!("==> {shown} (outline; {total} lines) <==\n{outline}");
                used += outline.chars().count() + 2;
                parts.push(outline);
                if next.is_none() {
                    next = Some(format!("{shown}:1-{}", fitting(&text, RANGE_BUDGET)));
                }
                left.push(format!("{shown} ({total} lines)"));
            }
        }
    }
    if let Some(next) = next {
        let rev = rev.map_or(String::new(), |rev| format!(" --rev {rev}"));
        parts.push(format!(
            "outline only, the whole file did not fit on the page: {} · next: bykit read {next}{rev}",
            left.join(", ")
        ));
    }
    Ok(Body {
        text: parts.join("\n\n"),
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
