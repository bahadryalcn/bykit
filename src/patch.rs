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
//! ```
use crate::{input, Result};
use std::path::PathBuf;

pub enum Item {
    /// Replace the whole-line block `old` with `new`; it must occur exactly once. `kept`
    /// holds the place of each context line in `old` and in `new`.
    Hunk {
        path: PathBuf,
        old: Vec<String>,
        new: Vec<String>,
        kept: Vec<(usize, usize)>,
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
}

fn close(open: Open, items: &mut Vec<Item>) -> Result<()> {
    match open {
        Open::None => {}
        Open::Hunk {
            path,
            old,
            new,
            kept,
            started,
        } => {
            // `started == 0`: the empty remainder after a fragment, nothing to report.
            if started == 0 && old.is_empty() && new.is_empty() {
                return Ok(());
            }
            if old.is_empty() && new.is_empty() {
                return Err(input(format!("line {started}: empty hunk; {PATCH_SHAPE}")));
            }
            items.push(Item::Hunk {
                path,
                old,
                new,
                kept,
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
    }
    Ok(())
}

pub fn parse(text: &str) -> Result<Vec<Item>> {
    let mut framing = text.lines().skip_while(|line| line.trim().is_empty());
    // `*** Begin Patch` can also be a legacy path. A directive immediately
    // after it would leave that legacy section empty, which was already invalid.
    if framing.next() == Some("*** Begin Patch")
        && framing.next().is_some_and(|line| line.starts_with("***"))
    {
        return parse_framed(text);
    }
    let mut items = Vec::new();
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
            close(std::mem::replace(&mut open, Open::None), &mut items)?;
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
            close(std::mem::replace(&mut open, Open::None), &mut items)?;
            let header = header.trim();
            let target = header
                .strip_prefix("create ")
                .map(|p| (p, false))
                .or_else(|| header.strip_prefix("append ").map(|p| (p, true)));
            if let Some((path, append)) = target {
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
                    close(std::mem::replace(&mut open, Open::None), &mut items)?;
                }
                open = Open::Hunk {
                    path,
                    old: Vec::new(),
                    new: Vec::new(),
                    kept: Vec::new(),
                    started: number + 1,
                };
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
            Open::None => {
                if !line.trim().is_empty() {
                    return Err(input(format!(
                        "line {number}: expected a `*** path` header before this line; {PATCH_SHAPE}"
                    )));
                }
            }
        }
    }
    close(open, &mut items)?;
    if items.is_empty() {
        return Err(input(format!("no hunks in patch; {PATCH_SHAPE}")));
    }
    Ok(items)
}

fn parse_framed(text: &str) -> Result<Vec<Item>> {
    let mut items = Vec::new();
    let mut open = Open::None;
    let mut lines = text.lines().enumerate().peekable();
    while lines.next_if(|(_, line)| line.trim().is_empty()).is_some() {}
    lines.next(); // Begin Patch
    while let Some((index, line)) = lines.next() {
        let number = index + 1;
        if line == "*** End Patch" {
            close(open, &mut items)?;
            if lines.any(|(_, line)| !line.trim().is_empty()) {
                return Err(input("unexpected text after `*** End Patch`"));
            }
            if items.is_empty() {
                return Err(input("no edits in patch"));
            }
            return Ok(items);
        }
        if line.starts_with("***") {
            let (path, add) = if let Some(path) = line.strip_prefix("*** Add File:") {
                (path, true)
            } else if let Some(path) = line.strip_prefix("*** Update File:") {
                (path, false)
            } else {
                return Err(input(format!(
                    "line {number}: unsupported patch directive: {}",
                    crate::files::clip(line)
                )));
            };
            close(open, &mut items)?;
            let path = path.trim();
            if path.is_empty() {
                return Err(input(format!(
                    "line {number}: patch directive needs a path"
                )));
            }
            open = if add {
                Open::Create {
                    path: path.into(),
                    lines: Vec::new(),
                    append: false,
                }
            } else {
                patch_hunk(path.into(), number + 1)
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
                if !old.is_empty() || !new.is_empty() {
                    let next = patch_hunk(path.clone(), number + 1);
                    close(std::mem::replace(&mut open, next), &mut items)?;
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
            _ => return Err(input(format!("line {number}: expected a patch directive"))),
        }
    }
    Err(input("missing `*** End Patch`"))
}

fn patch_hunk(path: PathBuf, started: usize) -> Open {
    Open::Hunk {
        path,
        old: Vec::new(),
        new: Vec::new(),
        kept: Vec::new(),
        started,
    }
}
