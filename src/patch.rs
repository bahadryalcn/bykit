//! Raw patch format of `bykit edit`: no JSON escaping, context written once.
//!
//! ```text
//! *** path/a.ts
//!  context line
//! -removed line
//! +added line
//! @@
//!  next hunk of the same file
//! @@ old
//! exact text, may start or end mid-line, may span lines
//! @@ new
//! replacement (`@@ old all` replaces every match)
//! @@ end                      (needed before the next `*** ` line)
//! *** create path/new.ts
//! whole file content verbatim until the next *** line
//! *** append path/a.ts
//! text added at the end of the file, verbatim until the next *** line
//! *** delete path/old.ts
//! ```
use crate::{input, Result};
use std::path::{Component, Path, PathBuf};

pub enum Item {
    /// Replace the whole-line block `old` with `new`; it must occur exactly once. `kept`
    /// holds the place of each context line in `old` and in `new`.
    Hunk {
        path: PathBuf,
        old: Vec<String>,
        new: Vec<String>,
        kept: Vec<(usize, usize)>,
        unified: bool,
    },
    /// Exact-substring replacement, like a JSON `{old, new, all}` change.
    Fragment {
        path: PathBuf,
        old: String,
        new: String,
        all: bool,
    },
    Create {
        path: PathBuf,
        content: String,
    },
    Append {
        path: PathBuf,
        content: String,
    },
    Delete {
        path: PathBuf,
    },
}

pub const PATCH_SHAPE: &str = "expected a patch: `*** path` then hunk lines starting with ' ' (context), '-' or '+' (`@@` starts the next hunk), or `*** create path` then the file content (see bykit edit --help)";

enum Open {
    None,
    Hunk {
        path: PathBuf,
        old: Vec<String>,
        new: Vec<String>,
        kept: Vec<(usize, usize)>,
        started: usize,
        /// Opened by an `@@` header.
        header: bool,
    },
    /// Between `@@ old` and `@@ end`; `in_new` once `@@ new` was seen.
    Fragment {
        path: PathBuf,
        old: Vec<String>,
        new: Vec<String>,
        all: bool,
        in_new: bool,
        started: usize,
    },
    Create {
        path: PathBuf,
        lines: Vec<String>,
        append: bool,
    },
    Delete {
        path: PathBuf,
    },
}

/// What `close` saw that changes nothing.
#[derive(Default)]
struct Idle {
    /// The first line number of each `@@` header's hunk that has no lines.
    empty: Vec<usize>,
    /// The first hunk without a `-` or `+` line: where it starts and its first line.
    context_only: Option<(usize, String)>,
}

impl Idle {
    /// Empty hunks are skipped, with a note, beside a real change. Without one the patch
    /// is an error.
    fn settle(self, items: &[Item], notes: &mut Vec<String>) -> Result<()> {
        let Some(&started) = self.empty.first() else {
            return Ok(());
        };
        let changes = |item: &Item| match item {
            Item::Hunk { old, new, kept, .. } => kept.len() < old.len().max(new.len()),
            _ => true,
        };
        if items.iter().any(changes) {
            let lines: Vec<String> = self.empty.iter().map(|at| (at - 1).to_string()).collect();
            let what = if lines.len() == 1 {
                "an empty hunk (patch line"
            } else {
                "empty hunks (patch lines"
            };
            notes.push(format!("note: skipped {what} {})", lines.join(", ")));
            return Ok(());
        }
        Err(input(match self.context_only {
            Some((at, line)) => format!(
                "line {at}: these lines change nothing, as none starts with '-' or '+', from {:?}; {PATCH_SHAPE}",
                crate::files::clip(&line)
            ),
            None => format!("line {started}: empty hunk; {PATCH_SHAPE}"),
        }))
    }
}

fn close(open: Open, items: &mut Vec<Item>, idle: &mut Idle) -> Result<()> {
    match open {
        Open::None => {}
        Open::Hunk {
            path,
            old,
            new,
            kept,
            started,
            header,
        } => {
            // `started == 0`: the empty remainder after a fragment, nothing to report.
            if started == 0 && old.is_empty() && new.is_empty() {
                return Ok(());
            }
            if old.is_empty() && new.is_empty() {
                if header {
                    idle.empty.push(started);
                    return Ok(());
                }
                return Err(input(format!("line {started}: empty hunk; {PATCH_SHAPE}")));
            }
            if started > 0 && kept.len() == old.len() && kept.len() == new.len() {
                idle.context_only
                    .get_or_insert_with(|| (started, old[0].clone()));
            }
            items.push(Item::Hunk {
                path,
                old,
                new,
                kept,
                unified: false,
            });
        }
        Open::Fragment { started, .. } => {
            return Err(input(format!(
                "line {started}: fragment has no closing `@@ end`; {PATCH_SHAPE}"
            )));
        }
        Open::Create {
            path,
            lines,
            append,
        } => {
            let mut content = lines.join("\n");
            if !lines.is_empty() {
                content.push('\n');
            }
            items.push(if append {
                Item::Append { path, content }
            } else {
                Item::Create { path, content }
            });
        }
        Open::Delete { path } => {
            items.push(Item::Delete { path });
        }
    }
    Ok(())
}

/// The edits of a patch; `notes` gets what was skipped.
pub fn parse(text: &str, notes: &mut Vec<String>) -> Result<Vec<Item>> {
    // PowerShell here-strings can leave blank lines before the first directive.
    let mut header = text.lines().skip_while(|line| line.is_empty());
    let first = header.next().unwrap_or_default();
    if first.starts_with("diff --git ") || first.starts_with("--- ") {
        return parse_unified(text);
    }
    if !first.starts_with("*** ") {
        let next = match header.next() {
            Some(line) if line.starts_with("```") => header.next(),
            marker => marker,
        };
        if next == Some("<<<<<<< SEARCH") {
            return parse_search_replace(text);
        }
    }
    let mut framing = text.lines().skip_while(|line| line.trim().is_empty());
    // `*** Begin Patch` can also be a legacy path. A directive immediately
    // after it would leave that legacy section empty, which was already invalid.
    if framing.next() == Some("*** Begin Patch")
        && framing.next().is_some_and(|line| line.starts_with("***"))
    {
        return parse_framed(text, notes);
    }
    let mut items = Vec::new();
    let mut idle = Idle::default();
    let mut open = Open::None;
    // Path of the current `*** path` section, kept so `@@` can start another hunk.
    let mut section: Option<PathBuf> = None;
    for (index, raw) in text.lines().enumerate() {
        let number = index + 1;
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        // Inside a fragment only the exact marker lines mean anything; the rest is text.
        if let Open::Fragment {
            path,
            old,
            new,
            all,
            in_new,
            ..
        } = &mut open
        {
            // `@@ old` after `@@ new` closes this fragment and opens the next one, so a
            // forgotten `@@ end` cannot turn the following markers into replacement text.
            let next = *in_new && (line == "@@ old" || line == "@@ old all");
            match (line, *in_new) {
                ("@@ new", false) => *in_new = true,
                (_, true) if next || line == "@@ end" => {
                    // Without its `@@ end`, a fragment takes in the next file's header, and
                    // the next one would change the wrong file.
                    let header = new.iter().position(|text| text.starts_with("*** "));
                    if let Some(at) = header.filter(|_| next) {
                        return Err(input(format!(
                            "line {}: `{}` is inside the new text of a fragment: put `@@ end` before it, or before line {number} if it is text",
                            number - new.len() + at,
                            crate::files::clip(&new[at])
                        )));
                    }
                    let (old, new) = (old.join("\n"), new.join("\n"));
                    if old.is_empty() {
                        return Err(input(format!(
                            "line {number}: fragment `@@ old` text is empty; {PATCH_SHAPE}"
                        )));
                    }
                    items.push(Item::Fragment {
                        path: path.clone(),
                        old,
                        new,
                        all: *all,
                    });
                    open = if next {
                        Open::Fragment {
                            path: path.clone(),
                            old: Vec::new(),
                            new: Vec::new(),
                            all: line.ends_with(" all"),
                            in_new: false,
                            started: number,
                        }
                    } else {
                        Open::Hunk {
                            path: section.clone().expect("fragment has a section"),
                            old: Vec::new(),
                            new: Vec::new(),
                            kept: Vec::new(),
                            started: 0,
                            header: false,
                        }
                    };
                }
                (_, false) => old.push(line.to_string()),
                (_, true) => new.push(line.to_string()),
            }
            continue;
        }
        if matches!(open, Open::Hunk { .. }) && (line == "@@ old" || line == "@@ old all") {
            // A hunk with no lines yet (fresh section, or after a fragment) is dropped.
            if let Open::Hunk { old, new, .. } = &open {
                if old.is_empty() && new.is_empty() {
                    open = Open::None;
                }
            }
            close(
                std::mem::replace(&mut open, Open::None),
                &mut items,
                &mut idle,
            )?;
            open = Open::Fragment {
                path: section.clone().expect("fragment has a section"),
                old: Vec::new(),
                new: Vec::new(),
                all: line.ends_with(" all"),
                in_new: false,
                started: number,
            };
            continue;
        }
        if let Some(header) = line.strip_prefix("*** ") {
            close(
                std::mem::replace(&mut open, Open::None),
                &mut items,
                &mut idle,
            )?;
            let header = header.trim();
            let target = header
                .strip_prefix("create ")
                .map(|p| (p, false))
                .or_else(|| header.strip_prefix("append ").map(|p| (p, true)));
            if let Some(path) = header.strip_prefix("delete ") {
                let path = path.trim();
                if path.is_empty() {
                    return Err(input(format!("line {number}: `*** delete` needs a path")));
                }
                section = None;
                open = Open::Delete { path: path.into() };
            } else if let Some((path, append)) = target {
                let path = path.trim();
                if path.is_empty() {
                    return Err(input(format!(
                        "line {number}: `*** create` and `*** append` need a path"
                    )));
                }
                section = None;
                open = Open::Create {
                    path: path.into(),
                    lines: Vec::new(),
                    append,
                };
            } else {
                if header.is_empty() {
                    return Err(input(format!("line {number}: `***` needs a path")));
                }
                section = Some(header.into());
                open = Open::Hunk {
                    path: header.into(),
                    old: Vec::new(),
                    new: Vec::new(),
                    kept: Vec::new(),
                    started: number + 1,
                    header: false,
                };
            }
            continue;
        }
        match &mut open {
            Open::Create { lines, .. } => lines.push(line.to_string()),
            Open::Hunk { .. } if line.starts_with("@@") => {
                let path = section.clone().expect("hunk has a section");
                // A leading `@@` or unified-diff header (`@@ -8,3 +8,3 @@`) before any hunk
                // line, or a repeated `@@`, is ignored.
                if !matches!(&open, Open::Hunk { old, new, .. } if old.is_empty() && new.is_empty())
                {
                    close(
                        std::mem::replace(&mut open, Open::None),
                        &mut items,
                        &mut idle,
                    )?;
                }
                open = patch_hunk(path, number + 1, true);
            }
            Open::Hunk { old, new, kept, .. } => match line.chars().next() {
                Some(' ') => {
                    kept.push((old.len(), new.len()));
                    old.push(line[1..].to_string());
                    new.push(line[1..].to_string());
                }
                None => {
                    kept.push((old.len(), new.len()));
                    old.push(String::new());
                    new.push(String::new());
                }
                Some('-') => old.push(line[1..].to_string()),
                Some('+') => new.push(line[1..].to_string()),
                Some(_) => {
                    return Err(input(format!(
                        "line {number}: a hunk line must start with ' ', '-' or '+' (or be `@@` or a `*** path` header), got {:?}; {PATCH_SHAPE}",
                        crate::files::clip(line)
                    )))
                }
            },
            Open::Fragment { .. } => unreachable!("fragments are consumed above"),
            Open::Delete { .. } => {
                if !line.trim().is_empty() {
                    return Err(input(format!(
                        "line {number}: `*** delete` takes no content lines: {}",
                        crate::files::clip(line)
                    )));
                }
            }
            Open::None => {
                if !line.trim().is_empty() {
                    return Err(input(format!(
                        "line {number}: expected a `*** path` header before this line; {PATCH_SHAPE}"
                    )));
                }
            }
        }
    }
    close(open, &mut items, &mut idle)?;
    idle.settle(&items, notes)?;
    if items.is_empty() {
        return Err(input(format!("no hunks in patch; {PATCH_SHAPE}")));
    }
    Ok(items)
}

fn parse_framed(text: &str, notes: &mut Vec<String>) -> Result<Vec<Item>> {
    let mut items = Vec::new();
    let mut idle = Idle::default();
    let mut open = Open::None;
    let mut lines = text.lines().enumerate().peekable();
    while lines.next_if(|(_, line)| line.trim().is_empty()).is_some() {}
    lines.next(); // Begin Patch
    while let Some((index, line)) = lines.next() {
        let number = index + 1;
        if line == "*** End Patch" {
            close(open, &mut items, &mut idle)?;
            if lines.any(|(_, line)| !line.trim().is_empty()) {
                return Err(input("unexpected text after `*** End Patch`"));
            }
            idle.settle(&items, notes)?;
            if items.is_empty() {
                return Err(input("no edits in patch"));
            }
            return Ok(items);
        }
        if line.starts_with("***") {
            enum Kind {
                Add,
                Update,
                Delete,
            }
            let (path, kind) = if let Some(path) = line.strip_prefix("*** Add File:") {
                (path, Kind::Add)
            } else if let Some(path) = line.strip_prefix("*** Update File:") {
                (path, Kind::Update)
            } else if let Some(path) = line.strip_prefix("*** Delete File:") {
                (path, Kind::Delete)
            } else {
                return Err(input(format!(
                    "line {number}: unsupported patch directive: {}",
                    crate::files::clip(line)
                )));
            };
            close(open, &mut items, &mut idle)?;
            let path = path.trim();
            if path.is_empty() {
                return Err(input(format!(
                    "line {number}: patch directive needs a path"
                )));
            }
            open = match kind {
                Kind::Add => Open::Create {
                    path: path.into(),
                    lines: Vec::new(),
                    append: false,
                },
                Kind::Update => patch_hunk(path.into(), number + 1, false),
                Kind::Delete => Open::Delete { path: path.into() },
            };
            continue;
        }
        match &mut open {
            Open::Create { lines, .. } => {
                let content = line.strip_prefix('+').ok_or_else(|| {
                    input(format!(
                        "line {number}: an Add File line must start with '+'"
                    ))
                })?;
                lines.push(content.to_owned());
            }
            Open::Hunk { path, old, new, .. } if line.starts_with("@@") => {
                let next = patch_hunk(path.clone(), number + 1, true);
                if old.is_empty() && new.is_empty() {
                    open = next;
                } else {
                    close(std::mem::replace(&mut open, next), &mut items, &mut idle)?;
                }
            }
            Open::Hunk { old, new, kept, .. } => match line.as_bytes().first() {
                Some(b' ') => {
                    kept.push((old.len(), new.len()));
                    old.push(line[1..].to_owned());
                    new.push(line[1..].to_owned());
                }
                Some(b'-') => old.push(line[1..].to_owned()),
                Some(b'+') => new.push(line[1..].to_owned()),
                _ => {
                    return Err(input(format!(
                        "line {number}: an Update File line must start with ' ', '-' or '+'"
                    )));
                }
            },
            Open::Delete { .. } => {
                if !line.is_empty() {
                    return Err(input(format!(
                        "line {number}: Delete File takes no content lines: {}",
                        crate::files::clip(line)
                    )));
                }
            }
            _ => return Err(input(format!("line {number}: expected a patch directive"))),
        }
    }
    Err(input("missing `*** End Patch`"))
}

fn patch_hunk(path: PathBuf, started: usize, header: bool) -> Open {
    Open::Hunk {
        path,
        old: Vec::new(),
        new: Vec::new(),
        kept: Vec::new(),
        started,
        header,
    }
}

/// Foreign formats only name existing paths relative to the working directory.
fn foreign_path(path: &str, line: usize) -> Result<&str> {
    if path.is_empty()
        || path.starts_with('"')
        || path
            .chars()
            .any(|c| c.is_control() || matches!(c, '\\' | ':'))
        || !Path::new(path)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err(input(format!(
            "line {line}: use a plain, relative file path; for Git try `git -c core.quotePath=false diff --no-prefix`"
        )));
    }
    Ok(path)
}

/// Bykit deliberately locates hunks by unique, exact text. Git's line offsets
/// are validated as syntax, never used to guess which repeated text to edit.
fn hunk_counts(line: &str) -> Option<(usize, usize)> {
    fn range(value: &str) -> Option<usize> {
        let (start, count) = value.split_once(',').unwrap_or((value, "1"));
        let start = start.parse::<usize>().ok()?;
        let count = count.parse::<usize>().ok()?;
        ((start > 0 || count == 0) && start.checked_add(count).is_some()).then_some(count)
    }

    let (coords, _) = line.strip_prefix("@@ -")?.split_once(" @@")?;
    let (old, new) = coords.split_once(" +")?;
    Some((range(old)?, range(new)?))
}

fn parse_unified(text: &str) -> Result<Vec<Item>> {
    let mut lines = text.lines().enumerate().peekable();
    let mut items = Vec::new();
    while let Some((index, first)) = lines.next() {
        if first.is_empty() {
            continue;
        }
        let number = index + 1;
        let git_header = first.strip_prefix("diff --git ");
        let unsupported = || {
            input(format!(
                "line {number}: unified diff must update an existing regular file; create, delete, move, mode and binary diffs are unsupported"
            ))
        };
        let old_header = if git_header.is_some() {
            if let Some((_, index)) = lines.next_if(|(_, line)| line.starts_with("index ")) {
                if let Some((_, mode)) = index["index ".len()..].split_once(' ') {
                    if !matches!(mode, "100644" | "100755") {
                        return Err(unsupported());
                    }
                }
            }
            lines.next().map(|(_, line)| line).unwrap_or_default()
        } else {
            first
        };
        let new_header = lines.next().map(|(_, line)| line).unwrap_or_default();
        let file_path = |header: &str, prefix: &str| {
            header
                .strip_prefix(prefix)
                .map(|path| path.split('\t').next().unwrap_or(path).to_owned())
        };
        let old = file_path(old_header, "--- ").ok_or_else(unsupported)?;
        let new = file_path(new_header, "+++ ").ok_or_else(unsupported)?;
        let path = if old == new {
            old.as_str()
        } else if let (Some(old), Some(new)) = (old.strip_prefix("a/"), new.strip_prefix("b/")) {
            if old != new {
                return Err(unsupported());
            }
            old
        } else {
            return Err(unsupported());
        };
        if let Some(header) = git_header {
            if header != format!("{old} {new}") {
                return Err(input(format!(
                    "line {number}: Git header does not match the file paths; use unquoted paths in the diff"
                )));
            }
        }
        let path = foreign_path(path, number)?;
        let first_hunk = items.len();
        while let Some((index, line)) = lines.next_if(|(_, line)| line.starts_with("@@")) {
            let number = index + 1;
            let (mut old_left, mut new_left) = hunk_counts(line).ok_or_else(|| {
                input(format!(
                    "line {number}: expected a unified hunk header like `@@ -1,2 +1,2 @@`"
                ))
            })?;
            if old_left == 0 {
                return Err(input(format!(
                    "line {number}: a unified hunk needs old or context lines; regenerate the diff with context"
                )));
            }
            let mut old = Vec::new();
            let mut new = Vec::new();
            let mut kept = Vec::new();
            let bad_counts = || {
                input(format!(
                    "line {number}: unified hunk does not match its declared line counts"
                ))
            };
            while old_left > 0 || new_left > 0 {
                let (_, line) = lines.next().ok_or_else(bad_counts)?;
                match line.as_bytes().first() {
                    Some(b' ') if old_left > 0 && new_left > 0 => {
                        kept.push((old.len(), new.len()));
                        old.push(line[1..].to_owned());
                        new.push(line[1..].to_owned());
                        old_left -= 1;
                        new_left -= 1;
                    }
                    Some(b'-') if old_left > 0 => {
                        old.push(line[1..].to_owned());
                        old_left -= 1;
                    }
                    Some(b'+') if new_left > 0 => {
                        new.push(line[1..].to_owned());
                        new_left -= 1;
                    }
                    Some(b'\\') => return Err(unified_end_of_file(number)),
                    _ => return Err(bad_counts()),
                }
            }
            if lines.peek().is_some_and(|(_, line)| line.starts_with('\\')) {
                return Err(unified_end_of_file(number));
            }
            if kept.len() == old.len() && kept.len() == new.len() {
                return Err(input(format!(
                    "line {number}: unified hunk changes no lines"
                )));
            }
            items.push(Item::Hunk {
                path: path.into(),
                old,
                new,
                kept,
                unified: true,
            });
        }
        if items.len() == first_hunk {
            return Err(input(format!(
                "line {number}: expected at least one unified hunk"
            )));
        }
    }
    Ok(items)
}

fn unified_end_of_file(line: usize) -> crate::Error {
    input(format!(
        "line {line}: unified 'No newline at end of file' markers are unsupported; use an exact Bykit fragment"
    ))
}

fn parse_search_replace(text: &str) -> Result<Vec<Item>> {
    let mut lines = text.lines().enumerate();
    let mut items = Vec::new();
    while let Some((index, path)) = lines.next() {
        if path.is_empty() {
            continue;
        }
        let number = index + 1;
        let path = foreign_path(path, number)?;
        let next = lines.next().map(|(_, line)| line);
        let fenced = next.is_some_and(|line| line.starts_with("```"));
        let marker = if fenced {
            lines.next().map(|(_, line)| line)
        } else {
            next
        };
        if marker != Some("<<<<<<< SEARCH") {
            return Err(input(format!(
                "line {number}: expected `<<<<<<< SEARCH` after the file path"
            )));
        }
        let mut read_block = |delimiter: &str| {
            let mut block = Vec::new();
            for (_, line) in lines.by_ref() {
                if line == delimiter {
                    return Ok(block);
                }
                if matches!(line, "<<<<<<< SEARCH" | "=======" | ">>>>>>> REPLACE") {
                    break;
                }
                block.push(line.to_owned());
            }
            Err(input(format!(
                "line {number}: missing `{delimiter}` in SEARCH/REPLACE block"
            )))
        };
        let old = read_block("=======")?;
        let new = read_block(">>>>>>> REPLACE")?;
        if old.is_empty() {
            return Err(input(format!(
                "line {number}: SEARCH needs at least one exact line; use `*** create` for a new file"
            )));
        }
        if fenced && lines.next().map(|(_, line)| line) != Some("```") {
            return Err(input(format!("line {number}: missing closing code fence")));
        }
        items.push(Item::Hunk {
            path: path.into(),
            old,
            new,
            kept: Vec::new(),
            unified: false,
        });
    }
    Ok(items)
}
