use crate::{config::Config, failed, input, Result};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
};
use tempfile::NamedTempFile;

pub fn formatter_program(program: &str) -> PathBuf {
    let path = PathBuf::from(program);
    if !cfg!(windows) || path.extension().is_some() {
        return path;
    }
    let directories: Vec<_> = if path.components().count() > 1 {
        vec![PathBuf::new()]
    } else {
        std::env::var_os("PATH")
            .map(|v| std::env::split_paths(&v).collect())
            .unwrap_or_default()
    };
    // Windows package-manager shims are usually .cmd, not .exe. Let Rust's
    // Command handle batch argument quoting instead of building shell text.
    for directory in directories {
        for extension in ["exe", "com", "cmd", "bat"] {
            let candidate = directory.join(&path).with_extension(extension);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    path
}

pub struct Document {
    pub text: String,
    pub original: Option<Vec<u8>>,
    original_text: String,
    crlf: bool,
    bom: bool,
    utf16: Option<bool>,
}
impl Document {
    pub fn load(path: &Path) -> Result<Self> {
        let bytes = fs::read(path).map_err(|e| failed(format!("{}: {e}", display(path))))?;
        Self::from_bytes(path, bytes)
    }
    /// Decodes bytes already read from `path`; `path` only names the file in errors.
    pub fn from_bytes(path: &Path, bytes: Vec<u8>) -> Result<Self> {
        let bom = bytes.starts_with(&[0xef, 0xbb, 0xbf]);
        let utf16 = if bytes.starts_with(&[0xff, 0xfe]) {
            Some(true)
        } else if bytes.starts_with(&[0xfe, 0xff]) {
            Some(false)
        } else {
            None
        };
        let text = if let Some(little) = utf16 {
            if !(bytes.len() - 2).is_multiple_of(2) {
                return Err(input(format!(
                    "{}: incomplete UTF-16 code unit",
                    display(path)
                )));
            }
            let units = bytes[2..].as_chunks::<2>().0.iter().map(|b| {
                if little {
                    u16::from_le_bytes([b[0], b[1]])
                } else {
                    u16::from_be_bytes([b[0], b[1]])
                }
            });
            char::decode_utf16(units)
                .collect::<std::result::Result<String, _>>()
                .map_err(|_| input(format!("{}: invalid UTF-16", display(path))))?
        } else {
            std::str::from_utf8(if bom { &bytes[3..] } else { &bytes })
                .map_err(|_| {
                    input(format!(
                        "{}: expected UTF-8 or BOM-marked UTF-16",
                        display(path)
                    ))
                })?
                .to_owned()
        };
        let crlf = text.contains("\r\n");
        let text = text.replace("\r\n", "\n");
        Ok(Self {
            original_text: text.clone(),
            text,
            original: Some(bytes),
            crlf,
            bom,
            utf16,
        })
    }
    pub fn new(text: String) -> Self {
        Self {
            text,
            original_text: String::new(),
            original: None,
            crlf: false,
            bom: false,
            utf16: None,
        }
    }
    pub fn bytes(&self) -> Vec<u8> {
        let normalized = self.text.replace("\r\n", "\n");
        let styled = if self.crlf {
            normalized.replace('\n', "\r\n")
        } else {
            normalized
        };
        if let Some(little) = self.utf16 {
            let mut bytes = if little {
                vec![0xff, 0xfe]
            } else {
                vec![0xfe, 0xff]
            };
            for unit in styled.encode_utf16() {
                bytes.extend_from_slice(&if little {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                });
            }
            return bytes;
        }
        let mut bytes = if self.bom {
            vec![0xef, 0xbb, 0xbf]
        } else {
            Vec::new()
        };
        bytes.extend_from_slice(styled.as_bytes());
        bytes
    }
}

/// Writes `bytes` to a synced temporary file beside `path`, ready to rename over it.
pub fn atomic(path: &Path, bytes: &[u8]) -> Result<NamedTempFile> {
    stage(path, bytes, true)
}

/// Writes `bytes` to a temporary file beside `path` with `path`'s permissions; `durable`
/// flushes it to disk before returning.
fn stage(path: &Path, bytes: &[u8], durable: bool) -> Result<NamedTempFile> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = NamedTempFile::new_in(parent)?;
    temp.write_all(bytes)?;
    if let Ok(metadata) = fs::metadata(path) {
        temp.as_file().set_permissions(metadata.permissions())?;
    }
    if durable {
        temp.as_file().sync_all()?;
    }
    Ok(temp)
}

pub fn commit(documents: &BTreeMap<PathBuf, Document>) -> Result<()> {
    // Stage every output and rollback copy before touching any destination. Files are
    // staged in parallel; the first failure in path order is returned and dropping the
    // staged temporaries removes them all. Each output is synced before its rename so a
    // crash never leaves a short file under the real name. A backup is only read back if
    // a rename in this run fails, so it is synced then, not up front.
    let staged = in_parallel(documents.iter().collect(), |(path, doc)| -> Result<_> {
        if fs::read(path).ok() != doc.original {
            return Err(input(format!(
                "{}: changed during validation",
                display(path)
            )));
        }
        let bytes = doc.bytes();
        let backup = doc
            .original
            .as_ref()
            .map(|b| stage(path, b, false))
            .transpose()?;
        Ok((path, atomic(path, &bytes)?, backup))
    })
    .into_iter()
    .collect::<Result<Vec<_>>>()?;
    // Renames run one at a time in path order and stop at the first failure, so a rollback
    // only ever touches files this run has already replaced; a file later in the order is
    // never overwritten and then restored over someone else's change.
    let mut written: Vec<(&PathBuf, Option<NamedTempFile>)> = Vec::with_capacity(staged.len());
    let mut pending = staged.into_iter();
    let mut failure = None;
    for (path, temp, backup) in pending.by_ref() {
        // the returned handle drops at once: an open file cannot be renamed over in rollback
        if let Err(error) = temp.persist(path) {
            drop(backup);
            failure = Some((path, error.error));
            break;
        }
        written.push((path, backup));
    }
    // removing a few hundred staged files is slow on Windows, so spread it out
    in_parallel(pending.collect(), drop);
    let Some((path, error)) = failure else {
        in_parallel(written, drop);
        return Ok(());
    };
    let mut rollback_errors = Vec::new();
    for (path, backup) in written.into_iter().rev() {
        let restored = if let Some(backup) = backup {
            // a failed sync still leaves the right bytes for this process to rename
            let _ = backup.as_file().sync_all();
            backup.persist(path).map(|_| ()).map_err(|e| e.error)
        } else {
            fs::remove_file(path)
        };
        if let Err(e) = restored {
            rollback_errors.push(format!("{}: {e}", display(path)));
        }
    }
    Err(failed(format!(
        "{}: {}; rollback errors: {:?}",
        display(path),
        error,
        rollback_errors
    )))
}

/// Runs `work` on every item across a few threads and returns the results in input order.
pub fn in_parallel<I: Send, T: Send>(items: Vec<I>, work: impl Fn(I) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .clamp(1, 16)
        .min(items.len());
    if threads <= 1 {
        return items.into_iter().map(work).collect();
    }
    let queue = Mutex::new(items.into_iter().enumerate());
    let mut results: Vec<(usize, T)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let next = queue.lock().unwrap().next();
                        let Some((index, item)) = next else {
                            break done;
                        };
                        done.push((index, work(item)));
                    }
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    });
    results.sort_unstable_by_key(|r| r.0);
    results.into_iter().map(|r| r.1).collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    edits: Vec<Edit>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    path: PathBuf,
    old: Option<String>,
    new: Option<String>,
    create: Option<String>,
    #[serde(default)]
    all: bool,
    #[serde(default)]
    overwrite: bool,
    /// Block form: replace from the start of `from` through the end of the next `to`.
    from: Option<String>,
    to: Option<String>,
    /// Add text at the end of the file (a newline is inserted first when missing).
    append: Option<String>,
    /// Line form: replace lines "A:B" (1-based, inclusive) with `new`.
    lines: Option<String>,
    /// Grouped form: several `{old, new, all?}` replacements for this one path.
    changes: Option<Vec<Change>>,
    /// Raw patch hunk: whole-line `old` block replaced by `new` lines (never from JSON).
    #[serde(skip)]
    hunk: Option<(Vec<String>, Vec<String>)>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    old: Option<String>,
    new: String,
    #[serde(default)]
    all: bool,
    /// The block and line forms work inside `changes` exactly as at the top level.
    from: Option<String>,
    to: Option<String>,
    lines: Option<String>,
}

/// One expanded edit and the label errors use to point at it in the plan.
struct Labeled {
    label: String,
    edit: Edit,
}

fn expand(index: usize, edit: Edit) -> Result<Vec<Labeled>> {
    let label = format!("edit {}", index + 1);
    let Some(changes) = edit.changes else {
        return Ok(vec![Labeled { label, edit }]);
    };
    if edit.old.is_some()
        || edit.new.is_some()
        || edit.create.is_some()
        || edit.from.is_some()
        || edit.to.is_some()
        || edit.append.is_some()
        || edit.lines.is_some()
        || edit.all
    {
        return Err(input(format!(
            "{label}: changes cannot be combined with old, new, create, from, to, append, lines or all"
        )));
    }
    Ok(changes
        .into_iter()
        .enumerate()
        .map(|(at, change)| Labeled {
            label: format!("{label}, change {}", at + 1),
            edit: Edit {
                path: edit.path.clone(),
                old: change.old,
                new: Some(change.new),
                create: None,
                all: change.all,
                overwrite: false,
                from: change.from,
                to: change.to,
                append: None,
                lines: change.lines,
                changes: None,
                hunk: None,
            },
        })
        .collect())
}

/// Raw patch items as labelled edits: every hunk and every create is one "edit N".
fn patch_edits(text: &str) -> Result<Vec<Labeled>> {
    Ok(crate::patch::parse(text)?
        .into_iter()
        .enumerate()
        .map(|(index, item)| {
            let blank = |path: PathBuf| Edit {
                path,
                old: None,
                new: None,
                create: None,
                all: false,
                overwrite: false,
                from: None,
                to: None,
                append: None,
                lines: None,
                changes: None,
                hunk: None,
            };
            let edit = match item {
                crate::patch::Item::Hunk { path, old, new } => Edit {
                    hunk: Some((old, new)),
                    ..blank(path)
                },
                crate::patch::Item::Fragment {
                    path,
                    old,
                    new,
                    all,
                } => Edit {
                    old: Some(old),
                    new: Some(new),
                    all,
                    ..blank(path)
                },
                crate::patch::Item::Create { path, content } => Edit {
                    create: Some(content),
                    ..blank(path)
                },
                crate::patch::Item::Append { path, content } => Edit {
                    append: Some(content),
                    ..blank(path)
                },
            };
            Labeled {
                label: format!("edit {}", index + 1),
                edit,
            }
        })
        .collect())
}

const PLAN_SHAPE: &str = r#"expected {"edits":[{"path":"src/a.ts","old":"exact text","new":"replacement"}]} (see bykit edit --help)"#;

pub fn edit(plan: &str, config: &Config) -> Result<String> {
    if plan.trim().is_empty() {
        return Err(input(format!("empty edit plan; {PLAN_SHAPE}")));
    }
    let mut edits = Vec::new();
    if plan.trim_start().starts_with('{') {
        let plan: Plan = serde_json::from_str(plan)
            .map_err(|e| input(format!("invalid edit plan: {e}; {PLAN_SHAPE}")))?;
        for (index, edit) in plan.edits.into_iter().enumerate() {
            edits.extend(expand(index, edit)?);
        }
    } else {
        edits = patch_edits(plan.strip_prefix('\u{feff}').unwrap_or(plan))?;
    }
    let total = edits.len();
    let mut documents = BTreeMap::new();
    // Check every edit before reporting, so one retry can fix all of them. A failed edit
    // leaves the in-memory text unchanged; later edits are checked against that text.
    let mut errors = Vec::new();
    for Labeled { label, edit } in edits {
        if let Err(error) = apply(edit, &mut documents) {
            errors.push((label, error));
        }
    }
    if !errors.is_empty() {
        return Err(report(total, errors));
    }
    finish(documents, config)
}

/// Joins per-edit failures into one error; nothing has been written at this point.
fn report(total: usize, errors: Vec<(String, crate::Error)>) -> crate::Error {
    let code = if errors.iter().any(|(_, e)| e.code == 2) {
        2
    } else {
        1
    };
    let lines = errors
        .iter()
        .map(|(label, e)| format!("{label}: {}", e.message))
        .collect::<Vec<_>>()
        .join("\n");
    let message = if total == 1 {
        errors.into_iter().map(|(_, e)| e.message).collect()
    } else {
        format!(
            "{} of {total} edits failed; nothing was written\n{lines}",
            errors.len()
        )
    };
    crate::Error {
        message,
        code,
        reason: None,
    }
}

fn apply(edit: Edit, documents: &mut BTreeMap<PathBuf, Document>) -> Result<()> {
    {
        let parent = edit
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let parent =
            fs::canonicalize(parent).map_err(|e| input(format!("{}: {e}", display(&edit.path))))?;
        let name = edit
            .path
            .file_name()
            .ok_or_else(|| input("edit path must name a file"))?;
        let path = if edit.path.exists() {
            fs::canonicalize(&edit.path)?
        } else {
            parent.join(name)
        };
        let block = edit.from.is_some() || edit.to.is_some() || edit.lines.is_some();
        if let Some(create) = edit.create {
            if edit.old.is_some()
                || edit.new.is_some()
                || edit.all
                || block
                || edit.append.is_some()
            {
                return Err(input(
                    "create cannot include old, new, from, to, append or all",
                ));
            }
            if (path.exists() || documents.contains_key(&path)) && !edit.overwrite {
                return Err(input(format!("{}: file exists", display(&edit.path))));
            }
            let doc = if let Some(doc) = documents.get_mut(&path) {
                doc
            } else {
                let doc = if path.exists() {
                    Document::load(&path)?
                } else {
                    Document::new(String::new())
                };
                documents.entry(path).or_insert(doc)
            };
            doc.text = create;
        } else if let Some((old, new)) = edit.hunk {
            let doc = loaded(documents, &path)?;
            apply_hunk(&mut doc.text, &old, &new)
                .map_err(|e| input(format!("{}: {e}", display(&edit.path))))?;
        } else if edit.overwrite {
            return Err(input("overwrite requires create"));
        } else if let Some(text) = edit.append {
            if edit.old.is_some() || edit.new.is_some() || edit.all || block {
                return Err(input("append cannot include old, new, from, to or all"));
            }
            let doc = loaded(documents, &path)?;
            if !doc.text.is_empty() && !doc.text.ends_with('\n') {
                doc.text.push('\n');
            }
            doc.text.push_str(&text.replace("\r\n", "\n"));
        } else if let Some(range) = edit.lines {
            if edit.old.is_some() || edit.all || edit.from.is_some() || edit.to.is_some() {
                return Err(input("lines cannot include old, from, to or all"));
            }
            let new = edit
                .new
                .ok_or_else(|| input(format!("{}: a lines edit needs new", display(&edit.path))))?;
            let doc = loaded(documents, &path)?;
            replace_lines(&mut doc.text, &range, &new.replace("\r\n", "\n"))
                .map_err(|e| input(format!("{}: {e}", display(&edit.path))))?;
        } else if block {
            let (Some(from), Some(to), Some(new)) = (edit.from, edit.to, edit.new) else {
                return Err(input(format!(
                    "{}: a block edit needs from, to and new",
                    display(&edit.path)
                )));
            };
            if edit.old.is_some() || edit.all || from.is_empty() || to.is_empty() {
                return Err(input("from/to need non-empty anchors and no old or all"));
            }
            let (from, to) = (from.replace("\r\n", "\n"), to.replace("\r\n", "\n"));
            let doc = loaded(documents, &path)?;
            let found = occurrences(&doc.text, &from);
            let count = found.len();
            if count != 1 {
                let hint = if count == 0 {
                    miss_hint(&doc.text, &from, 0)
                } else {
                    format!(
                        " ({}); make from longer so it is unique",
                        match_lines(&doc.text, &found)
                    )
                };
                return Err(input(format!(
                    "{}: from matched {count} times{hint}",
                    display(&edit.path)
                )));
            }
            let start = found[0];
            let after = start + from.len();
            let Some(offset) = doc.text[after..].find(&to) else {
                let line = doc.text[..start].matches('\n').count() + 1;
                return Err(input(format!(
                    "{}: to not found after from (from is at line {line}){}",
                    display(&edit.path),
                    miss_hint(
                        &doc.text[after..],
                        &to,
                        doc.text[..after].matches('\n').count()
                    )
                )));
            };
            doc.text
                .replace_range(start..after + offset + to.len(), &new.replace("\r\n", "\n"));
        } else {
            let old = edit.old.ok_or_else(|| {
                input(format!(
                    "{}: edit requires old and new, or create; {PLAN_SHAPE}",
                    display(&edit.path)
                ))
            })?;
            let new = edit.new.ok_or_else(|| {
                input(format!(
                    "{}: edit requires new; {PLAN_SHAPE}",
                    display(&edit.path)
                ))
            })?;
            if old.is_empty() {
                return Err(input("old must not be empty"));
            }
            // The document is held with LF line ends; an anchor copied with CRLF must match it.
            let (old, new) = (old.replace("\r\n", "\n"), new.replace("\r\n", "\n"));
            let doc = loaded(documents, &path)?;
            let found = occurrences(&doc.text, &old);
            let count = found.len();
            if count == 0 || (!edit.all && count != 1) {
                let hint = if count == 0 {
                    miss_hint(&doc.text, &old, 0) + &already_there(doc, &new)
                } else {
                    format!(
                        " ({}); add surrounding text to make old unique, use \"lines\", or set \"all\": true",
                        match_lines(&doc.text, &found)
                    )
                };
                return Err(input(format!(
                    "{}: anchor matched {count} times{hint}",
                    display(&edit.path)
                )));
            }
            doc.text = doc.text.replace(&old, &new);
        }
    }
    Ok(())
}

/// Replaces the whole-line block `old` of `text` by `new`; it must occur exactly once.
fn apply_hunk(
    text: &mut String,
    old: &[String],
    new: &[String],
) -> std::result::Result<(), String> {
    if old.is_empty() {
        return Err("a hunk needs at least one context or '-' line to locate it".into());
    }
    let lines: Vec<&str> = text.split('\n').collect();
    let at: Vec<usize> = (0..lines.len().saturating_sub(old.len().saturating_sub(1)))
        .filter(|&i| lines[i..i + old.len()].iter().zip(old).all(|(a, b)| a == b))
        .collect();
    match at.as_slice() {
        [] => Err(format!(
            "hunk matched 0 times{}",
            miss_hint(text, &old.join("\n"), 0)
        )),
        [i] => {
            let mut out: Vec<&str> = lines[..*i].to_vec();
            out.extend(new.iter().map(String::as_str));
            out.extend(&lines[i + old.len()..]);
            *text = out.join("\n");
            Ok(())
        }
        many => {
            let shown: Vec<String> = many.iter().take(5).map(|i| (i + 1).to_string()).collect();
            let more = many.len().saturating_sub(5);
            Err(format!(
                "hunk matched {} times (line {}{}); add context lines to make it unique",
                many.len(),
                shown.join(", "),
                if more > 0 {
                    format!(" and {more} more")
                } else {
                    String::new()
                }
            ))
        }
    }
}

/// Where `needle` (not empty) occurs in `text`. Overlapping matches count: `aa` occurs twice
/// in `aaa`. Takes linear time (Knuth-Morris-Pratt), also in repetitive text.
fn occurrences(text: &str, needle: &str) -> Vec<usize> {
    let bytes = needle.as_bytes();
    // For each prefix, the length of its longest shorter prefix that it also ends with.
    let mut borders = vec![0; bytes.len()];
    let mut matched = 0usize;
    for i in 1..bytes.len() {
        while matched > 0 && bytes[i] != bytes[matched] {
            matched = borders[matched - 1];
        }
        if bytes[i] == bytes[matched] {
            matched += 1;
        }
        borders[i] = matched;
    }
    if matched == 0 {
        // The needle never ends as it starts, so matches cannot overlap.
        return text.match_indices(needle).map(|(at, _)| at).collect();
    }
    // Whole UTF-8 characters only match at character boundaries, so bytes are enough.
    let mut found = Vec::new();
    matched = 0;
    for (i, &byte) in text.as_bytes().iter().enumerate() {
        while matched > 0 && byte != bytes[matched] {
            matched = borders[matched - 1];
        }
        if byte == bytes[matched] {
            matched += 1;
        }
        if matched == bytes.len() {
            found.push(i + 1 - matched);
            matched = borders[matched - 1];
        }
    }
    found
}

/// Says where the `new` text of a missed edit already is, if that is exactly one place. It
/// must also be there before the earlier edits of the plan, and the line is the one on disk:
/// nothing of the plan is written. A `new` with fewer than 10 characters, not counting
/// whitespace, could be there by chance, so it says nothing.
fn already_there(doc: &Document, new: &str) -> String {
    const MIN: usize = 10;
    if new.chars().filter(|c| !c.is_whitespace()).count() < MIN
        || occurrences(&doc.text, new).len() != 1
    {
        return String::new();
    }
    let [at] = occurrences(&doc.original_text, new)[..] else {
        return String::new();
    };
    // A leading line break belongs to the line before the text.
    let text = at + new.len() - new.trim_start().len();
    let line = doc.original_text[..text].matches('\n').count() + 1;
    let place = if doc.text == doc.original_text {
        ""
    } else {
        " of the file on disk"
    };
    format!("; new text already at line {line}{place}")
}

/// "lines 3, 9 and 14" for the first few of the places `found` in `text`.
fn match_lines(text: &str, found: &[usize]) -> String {
    const SHOWN: usize = 5;
    let more = found.len().saturating_sub(SHOWN);
    let mut shown: Vec<String> = found
        .iter()
        .take(SHOWN)
        .map(|&at| (text[..at].matches('\n').count() + 1).to_string())
        .collect();
    let last = shown.pop().unwrap_or_default();
    let mut list = if shown.is_empty() {
        format!("line {last}")
    } else {
        format!("lines {} and {last}", shown.join(", "))
    };
    if more > 0 {
        list.push_str(&format!(" and {more} more"));
    }
    list
}

fn finish(mut documents: BTreeMap<PathBuf, Document>, config: &Config) -> Result<String> {
    commit(&documents)?;
    if let Some(format) = &config.format {
        let paths: Vec<_> = documents
            .keys()
            .filter(|p| {
                p.extension()
                    .is_some_and(|ext| format.extensions.iter().any(|e| ext == e.as_str()))
            })
            .collect();
        if !paths.is_empty() {
            let program = format
                .command
                .first()
                .ok_or_else(|| input("format.command is empty"))?;
            // Capture formatter chatter: it must obey the same output budget. Files, not
            // pipes: a background process it leaves running would keep a pipe open.
            let mut errors = tempfile::tempfile()?;
            crate::process::keep_own_handles();
            let status = Command::new(formatter_program(program))
                .args(&format.command[1..])
                .args(paths)
                .stdin(Stdio::null())
                .stdout(tempfile::tempfile()?)
                .stderr(errors.try_clone()?)
                .status()?;
            // Formatters may rewrite encoding; restore each document's original style/BOM.
            let mut formatted = BTreeMap::new();
            for (path, original) in &documents {
                let mut doc = Document::load(path)?;
                doc.crlf = original.crlf;
                doc.bom = original.bom;
                doc.utf16 = original.utf16;
                formatted.insert(path.clone(), doc);
            }
            commit(&formatted)?;
            for (path, formatted) in formatted {
                documents.get_mut(&path).expect("touched file").text = formatted.text;
            }
            if !status.success() {
                let mut text = Vec::new();
                errors.rewind()?;
                errors.read_to_end(&mut text)?;
                return Err(failed(format!(
                    "edits written; formatter failed: {}",
                    String::from_utf8_lossy(&text)
                )));
            }
        }
    }
    Ok(documents
        .iter()
        .map(|(path, doc)| {
            let new = doc.text.replace("\r\n", "\n");
            let diff = similar::TextDiff::from_lines(&doc.original_text, &new);
            let (mut added, mut removed) = (0, 0);
            for change in diff.iter_all_changes() {
                match change.tag() {
                    similar::ChangeTag::Insert => added += 1,
                    similar::ChangeTag::Delete => removed += 1,
                    similar::ChangeTag::Equal => (),
                }
            }
            format!("{}  +{added} -{removed} lines", display(path))
        })
        .collect::<Vec<_>>()
        .join("\n"))
}

/// Why an anchor missed, when it can be told: an escaping slip (a real line break or tab
/// where the file has the two characters `\n` / `\t`, common when JSON passes through a
/// shell), whitespace-only differences, the closest line when the first line is absent, or
/// how far the anchor matched line by line. Leading blank lines of the anchor are skipped
/// for the comparison. `offset` is the number of file lines before `text`, so reported line
/// numbers are file line numbers when `text` is a slice.
fn miss_hint(text: &str, anchor: &str, offset: usize) -> String {
    let literal = anchor.replace('\n', "\\n").replace('\t', "\\t");
    if literal != anchor && text.contains(&literal) {
        return "; the file has a literal \\n or \\t (backslash) where your text has a line \
                break or tab: write \\\\n in JSON, or put the plan in a file and use --file"
            .into();
    }
    let line_at = |at: usize| offset + text[..at].matches('\n').count() + 1;
    let lines: Vec<&str> = anchor.lines().collect();
    let Some(skip) = lines.iter().position(|l| !l.trim().is_empty()) else {
        return "; old has only blank lines".into();
    };
    let lines = &lines[skip..];
    let first = lines[0];
    // The occurrence of the first line that matches the most following anchor lines.
    let best = text
        .match_indices(first)
        .map(|(at, _)| {
            // The anchor may stop mid-line, so its last line only needs to start the file line.
            let same = lines
                .iter()
                .zip(text[at..].lines())
                .enumerate()
                .take_while(|(i, (a, b))| *a == b || (*i + 1 == lines.len() && b.starts_with(**a)))
                .count();
            (at, same)
        })
        .max_by_key(|&(at, same)| (same, std::cmp::Reverse(at)));
    let Some((at, same)) = best else {
        return first_line_hint(text, first, &line_at);
    };
    let line = line_at(at);
    if same < lines.len() {
        let file_line = text[at..]
            .lines()
            .nth(same)
            .map(|l| format!("the file has {:?}", clip(l)))
            .unwrap_or_else(|| "the file ends there".into());
        format!(
            "; first line found at line {line}, but anchor line {} differs: {:?}; {file_line}",
            skip + same + 1,
            clip(lines[same])
        )
    } else if skip > 0 {
        format!(
            "; the text matches from line {line} without its {skip} leading blank line(s): \
             drop them from the anchor"
        )
    } else {
        format!(
            "; every line matches from line {line}, but the line breaks differ (a trailing \
             line break the file lacks, or a line that continues past the anchor)"
        )
    }
}

/// Explains a first anchor line that occurs nowhere: whitespace-only differences, or the
/// most similar line of the file.
fn first_line_hint(text: &str, first: &str, line_at: &dyn Fn(usize) -> usize) -> String {
    let tabs = |s: &str| {
        let indent = &s[..s.len() - s.trim_start().len()];
        (indent.contains('\t'), indent.contains(' '))
    };
    let trimmed_end = first.trim_end();
    if trimmed_end != first {
        if let Some(at) = text.find(trimmed_end) {
            return format!(
                "; its first line differs only in trailing whitespace (line {})",
                line_at(at)
            );
        }
    }
    let core = first.trim();
    if let Some(at) = text.find(core) {
        let start = text[..at].rfind('\n').map_or(0, |n| n + 1);
        let file_line = text[start..].lines().next().unwrap_or_default();
        let kind = if tabs(file_line) != tabs(first) {
            " (tabs versus spaces)"
        } else {
            ""
        };
        return format!(
            "; its first line differs only in indentation{kind} (line {})",
            line_at(at)
        );
    }
    let mut closest: Option<(f32, usize, &str)> = None;
    let mut start = 0;
    for file_line in text.split_inclusive('\n') {
        let candidate = file_line.trim();
        let (a, b) = (candidate.chars().count(), core.chars().count());
        // Only lines of comparable length can be a near miss; this also bounds the cost.
        if !candidate.is_empty() && a.max(b) <= 2 * a.min(b) && a.max(b) <= 400 {
            let ratio = similar::TextDiff::from_chars(candidate, core).ratio();
            if ratio >= 0.6 && closest.is_none_or(|(best, ..)| ratio > best) {
                closest = Some((ratio, start, candidate));
            }
        }
        start += file_line.len();
    }
    match closest {
        Some((_, at, candidate)) => format!(
            "; its first line is not in the file; closest is line {}: {:?}",
            line_at(at),
            clip(candidate)
        ),
        None => "; its first line is not in the file".into(),
    }
}

pub fn clip(text: &str) -> String {
    const MAX: usize = 80;
    if text.chars().count() <= MAX {
        text.into()
    } else {
        format!("{}…", text.chars().take(MAX).collect::<String>())
    }
}

/// Replaces lines "A:B" (also "A-B", 1-based, inclusive) of LF text with `new`; a `new` that
/// does not end in a newline gets one, so the following line stays on its own line.
fn replace_lines(text: &mut String, range: &str, new: &str) -> std::result::Result<(), String> {
    let usage = || format!("lines expects \"A:B\" (1-based, inclusive), got {range:?}");
    let (a, b) = range.split_once([':', '-']).ok_or_else(usage)?;
    let (first, last): (usize, usize) = (
        a.trim().parse().map_err(|_| usage())?,
        b.trim().parse().map_err(|_| usage())?,
    );
    let total = text.lines().count();
    if first == 0 || first > last || last > total {
        return Err(format!(
            "lines {first}:{last} outside the file's {total} lines"
        ));
    }
    let offsets: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let start = offsets[first - 1];
    let end = offsets.get(last).copied().unwrap_or(text.len());
    let mut replacement = new.to_owned();
    if !replacement.is_empty() && !replacement.ends_with('\n') && end < text.len() {
        replacement.push('\n');
    }
    text.replace_range(start..end, &replacement);
    Ok(())
}

fn loaded<'a>(
    documents: &'a mut BTreeMap<PathBuf, Document>,
    path: &Path,
) -> Result<&'a mut Document> {
    if !documents.contains_key(path) {
        documents.insert(path.to_path_buf(), Document::load(path)?);
    }
    Ok(documents.get_mut(path).expect("inserted document"))
}

pub fn display(path: &Path) -> String {
    let cwd = std::env::current_dir()
        .and_then(fs::canonicalize)
        .unwrap_or_default();
    path.strip_prefix(cwd)
        .unwrap_or(path)
        .display()
        .to_string()
        .replace(std::path::MAIN_SEPARATOR, "/")
}
