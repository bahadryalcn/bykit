//! `bykit diff --semantic`: for each changed file, the declarations that the change adds,
//! removes or edits, and whether a signature line changed.
//!
//! The files and both sides of each come from one `git diff --raw --numstat`, the same list
//! that `bykit diff` prints, so paths, `--staged`, `--base REV` and a range `A..B` mean what
//! they mean there. The declarations of both sides are found with the rules of
//! `read --outline`; a line diff of the two sides then tells which of them have changed lines.
//! Nothing is parsed beyond that: see `docs/code-changes.md` for what this can and cannot say.

use super::{
    git, git_plain, merge_base, others, summary_args, unborn_tree, untracked_and_conflicts,
};
use super::{shown_path, Base, NO_CHANGES};
use crate::{
    files::Document,
    input,
    paging::Body,
    process,
    read::{declaration_spans, DeclSpan},
    search::plural,
    Result,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Files whose declarations are compared; the others are only listed.
pub(crate) const MAX_FILES: usize = 200;
/// Largest side of a file that is compared.
pub(crate) const MAX_BYTES: u64 = 2 * 1024 * 1024;
/// Declarations shown for one file; a note counts the rest.
const MAX_SHOWN: usize = 40;
/// Longest signature shown.
const MAX_HEADER: usize = 160;

/// One file of `git diff --raw -z --numstat`.
struct Entry {
    status: char,
    old_mode: String,
    new_mode: String,
    old_id: String,
    new_id: String,
    /// The old path of a rename or copy.
    old_path: Option<String>,
    path: String,
    /// `None` for a binary file: numstat prints `-` for it.
    counts: Option<(usize, usize)>,
}

/// Parses `git diff --raw --no-abbrev --numstat -z` output.
fn entries(raw: &str) -> Vec<Entry> {
    let mut found: Vec<Entry> = Vec::new();
    let mut counts: BTreeMap<&str, Option<(usize, usize)>> = BTreeMap::new();
    let mut fields = raw.split('\0');
    while let Some(field) = fields.next() {
        if let Some(head) = field.strip_prefix(':') {
            // `old_mode new_mode old_id new_id STATUS`
            let parts: Vec<&str> = head.split(' ').collect();
            let [old_mode, new_mode, old_id, new_id, status] = parts.as_slice() else {
                continue;
            };
            let status = status.chars().next().unwrap_or('M');
            let old_path =
                matches!(status, 'R' | 'C').then(|| fields.next().unwrap_or("").to_owned());
            let path = fields.next().unwrap_or("").to_owned();
            found.push(Entry {
                status,
                old_mode: (*old_mode).to_owned(),
                new_mode: (*new_mode).to_owned(),
                old_id: (*old_id).to_owned(),
                new_id: (*new_id).to_owned(),
                old_path,
                path,
                counts: None,
            });
        } else if !field.is_empty() {
            let mut parts = field.splitn(3, '\t');
            let add = parts.next().unwrap_or("-");
            let remove = parts.next().unwrap_or("-");
            let mut path = parts.next().unwrap_or("");
            if path.is_empty() {
                // A rename: the old and the new path follow.
                fields.next();
                path = fields.next().unwrap_or("");
            }
            let pair = add.parse::<usize>().ok().zip(remove.parse::<usize>().ok());
            counts.insert(path, pair);
        }
    }
    for entry in &mut found {
        entry.counts = counts.get(entry.path.as_str()).copied().flatten();
        // A file that numstat does not name has no line counts either way.
        if !counts.contains_key(entry.path.as_str()) {
            entry.counts = Some((0, 0));
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

/// What one side of a file holds.
enum Side {
    Absent,
    Text(String),
    Binary,
    TooLarge(u64),
    Symlink,
    Submodule,
    Unreadable(String),
}

fn zero(id: &str) -> bool {
    id.bytes().all(|byte| byte == b'0')
}

/// Text, or binary when it has a NUL or cannot be decoded as bykit reads text.
fn decode(bytes: Vec<u8>) -> Side {
    if bytes.iter().take(8000).any(|&byte| byte == 0) {
        return Side::Binary;
    }
    match Document::from_bytes(Path::new("blob"), bytes) {
        Ok(doc) => Side::Text(doc.text),
        Err(_) => Side::Binary,
    }
}

/// A side stored in Git.
fn blob(mode: &str, id: &str) -> Side {
    match mode {
        "000000" => return Side::Absent,
        "120000" => return Side::Symlink,
        "160000" => return Side::Submodule,
        _ => {}
    }
    let size = match git_plain(&["cat-file", "-s", id]) {
        Ok(size) => size.trim().parse::<u64>().unwrap_or(u64::MAX),
        Err(error) => return Side::Unreadable(error.message),
    };
    if size > MAX_BYTES {
        return Side::TooLarge(size);
    }
    let args = ["cat-file".to_owned(), "blob".to_owned(), id.to_owned()];
    match process::git(&args) {
        Ok(found) => decode(found.into_bytes()),
        Err(error) => Side::Unreadable(error.message),
    }
}

/// A side in the working tree, at `path` from the repository root.
fn on_disk(root: &Path, mode: &str, path: &str) -> Side {
    match mode {
        "000000" => return Side::Absent,
        "120000" => return Side::Symlink,
        "160000" => return Side::Submodule,
        _ => {}
    }
    let file = root.join(path);
    let meta = match std::fs::symlink_metadata(&file) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Side::Absent,
        Err(error) => return Side::Unreadable(error.to_string()),
    };
    if meta.file_type().is_symlink() {
        return Side::Symlink;
    }
    if meta.is_dir() {
        return Side::Submodule;
    }
    if meta.len() > MAX_BYTES {
        return Side::TooLarge(meta.len());
    }
    match std::fs::read(&file) {
        Ok(bytes) if bytes.len() as u64 > MAX_BYTES => Side::TooLarge(bytes.len() as u64),
        Ok(bytes) => decode(bytes),
        Err(error) => Side::Unreadable(error.to_string()),
    }
}

/// A declaration that changed, for the list.
struct Found {
    /// `+`, `-`, `~` (signature) or `*` (edited).
    mark: char,
    /// The 1-based line now, or before for a removed one.
    line: usize,
    /// The last line of its block for `*`.
    end: Option<usize>,
    header: String,
    name: String,
    /// The signature before, for `~`.
    was: Option<String>,
}

/// What a file adds to the totals.
#[derive(Default, Clone, Copy)]
struct Totals {
    added: usize,
    removed: usize,
    signatures: usize,
    edited: usize,
}

impl std::ops::AddAssign for Totals {
    fn add_assign(&mut self, other: Self) {
        self.added += other.added;
        self.removed += other.removed;
        self.signatures += other.signatures;
        self.edited += other.edited;
    }
}

/// For each line, the narrowest declaration whose block holds it.
fn owners(spans: &[DeclSpan], count: usize) -> Vec<Option<usize>> {
    let mut order: Vec<usize> = (0..spans.len()).collect();
    // Wider blocks first, so that narrower and deeper ones paint over them.
    order.sort_by_key(|&index| {
        let span = &spans[index];
        (
            std::cmp::Reverse(span.end - span.first),
            span.depth,
            span.line,
        )
    });
    let mut owner = vec![None; count];
    for index in order {
        let span = &spans[index];
        for slot in owner.iter_mut().take(span.end.min(count)).skip(span.first) {
            *slot = Some(index);
        }
    }
    owner
}

/// `(qualified name, occurrence)` for each declaration: declarations of the same name are
/// paired in order.
fn keys(spans: &[DeclSpan]) -> Vec<(String, usize)> {
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    spans
        .iter()
        .map(|span| {
            let count = seen.entry(span.name.as_str()).or_default();
            *count += 1;
            (span.name.clone(), *count)
        })
        .collect()
}

/// Whitespace runs as one space: a reindented signature is the same signature.
fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The declarations that changed between `old` and `new`, the lines added and removed, and
/// the changed lines outside every declaration (added, removed). `None` when the file type has
/// no declaration rules.
#[allow(clippy::type_complexity)]
fn compare(
    old_path: &str,
    old: &str,
    new_path: &str,
    new: &str,
) -> (Option<(Vec<Found>, usize, usize)>, usize, usize) {
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    let deadline = Instant::now() + Duration::from_secs(2);
    let ops = similar::capture_diff_slices_deadline(
        similar::Algorithm::Myers,
        &old_lines,
        &new_lines,
        Some(deadline),
    );
    let mut old_changed = vec![false; old_lines.len()];
    let mut new_changed = vec![false; new_lines.len()];
    for op in &ops {
        let (tag, old_range, new_range) = op.as_tag_tuple();
        if tag == similar::DiffTag::Equal {
            continue;
        }
        old_changed[old_range]
            .iter_mut()
            .for_each(|line| *line = true);
        new_changed[new_range]
            .iter_mut()
            .for_each(|line| *line = true);
    }
    let added = new_changed.iter().filter(|line| **line).count();
    let removed = old_changed.iter().filter(|line| **line).count();
    // Each side with its own rules: a rename can change the extension.
    let old_spans = if old.is_empty() && old_path == new_path {
        Some(Vec::new())
    } else {
        declaration_spans(old, Path::new(old_path))
    };
    let new_spans = if new.is_empty() && old_path == new_path {
        Some(Vec::new())
    } else {
        declaration_spans(new, Path::new(new_path))
    };
    let (old_spans, new_spans) = match (old_spans, new_spans) {
        (Some(old), Some(new)) => (old, new),
        // An added or removed file of a known type: the missing side has no declarations.
        (Some(old), None) if new.is_empty() => (old, Vec::new()),
        (None, Some(new)) if old.is_empty() => (Vec::new(), new),
        _ => return (None, added, removed),
    };
    let old_owner = owners(&old_spans, old_lines.len());
    let new_owner = owners(&new_spans, new_lines.len());
    let mut old_edited = vec![false; old_spans.len()];
    let mut new_edited = vec![false; new_spans.len()];
    let (mut outside_added, mut outside_removed) = (0, 0);
    // Blank lines between declarations are no edit of anything.
    for (line, changed) in new_changed.iter().enumerate() {
        if *changed {
            match new_owner[line] {
                Some(index) => new_edited[index] = true,
                None if !new_lines[line].trim().is_empty() => outside_added += 1,
                None => {}
            }
        }
    }
    for (line, changed) in old_changed.iter().enumerate() {
        if *changed {
            match old_owner[line] {
                Some(index) => old_edited[index] = true,
                None if !old_lines[line].trim().is_empty() => outside_removed += 1,
                None => {}
            }
        }
    }
    let old_keys = keys(&old_spans);
    let new_keys = keys(&new_spans);
    let old_at: BTreeMap<&(String, usize), usize> = old_keys
        .iter()
        .enumerate()
        .map(|(index, key)| (key, index))
        .collect();
    let new_set: BTreeSet<&(String, usize)> = new_keys.iter().collect();
    let mut found = Vec::new();
    for (index, key) in new_keys.iter().enumerate() {
        let span = &new_spans[index];
        let item = |mark, end: Option<usize>, was: Option<String>| Found {
            mark,
            line: span.line + 1,
            end,
            header: span.header.clone(),
            name: span.name.clone(),
            was,
        };
        match old_at.get(key) {
            None => found.push(item('+', None, None)),
            Some(&before) => {
                let old_span = &old_spans[before];
                if squeeze(&old_span.header) != squeeze(&span.header) {
                    found.push(item('~', None, Some(old_span.header.clone())));
                } else if new_edited[index] || old_edited[before] {
                    found.push(item('*', Some(span.end), None));
                }
            }
        }
    }
    let mut gone: Vec<Found> = old_keys
        .iter()
        .enumerate()
        .filter(|(_, key)| !new_set.contains(key))
        .map(|(index, _)| {
            let span = &old_spans[index];
            Found {
                mark: '-',
                line: span.line + 1,
                end: None,
                header: span.header.clone(),
                name: span.name.clone(),
                was: None,
            }
        })
        .collect();
    found.append(&mut gone);
    (
        Some((found, outside_added, outside_removed)),
        added,
        removed,
    )
}

fn clip(text: &str) -> String {
    let text: String = text
        .chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect();
    match text.char_indices().nth(MAX_HEADER) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text,
    }
}

/// The lines for one declaration.
fn found_lines(found: &Found) -> Vec<String> {
    // The qualified name, when the line alone does not show it.
    let name = if found.name.contains('.') && !found.header.contains(&found.name) {
        format!("  [{}]", clip(&found.name))
    } else {
        String::new()
    };
    let header = clip(&found.header);
    match found.mark {
        '-' => vec![format!("  - (was {}) {header}{name}", found.line)],
        '~' => vec![
            format!("  ~ {}: {header}{name}", found.line),
            format!(
                "      was: {}",
                clip(found.was.as_deref().unwrap_or_default())
            ),
        ],
        '*' => {
            let end = found.end.filter(|end| *end > found.line);
            let at = match end {
                Some(end) => format!("{}-{end}", found.line),
                None => found.line.to_string(),
            };
            vec![format!("  * {at}: {header}{name}")]
        }
        mark => vec![format!("  {mark} {}: {header}{name}", found.line)],
    }
}

/// Why a side was not compared, or `None` for text.
fn not_text(side: &Side) -> Option<String> {
    match side {
        Side::Absent | Side::Text(_) => None,
        Side::Binary => Some("binary".into()),
        Side::TooLarge(size) => Some(format!(
            "too large ({size} bytes; limit {} MiB)",
            MAX_BYTES / (1024 * 1024)
        )),
        Side::Symlink => Some("symbolic link".into()),
        Side::Submodule => Some("submodule".into()),
        Side::Unreadable(why) => Some(format!(
            "unreadable: {}",
            clip(why.lines().next().unwrap_or("").trim())
        )),
    }
}

/// The first line of a file: its path (both for a rename), status and line counts.
fn head(entry: &Entry, counts: Option<(usize, usize)>) -> String {
    let path = match &entry.old_path {
        Some(old) => format!("{} -> {}", shown_path(old), shown_path(&entry.path)),
        None => shown_path(&entry.path),
    };
    let state = match entry.status {
        'M' => String::new(),
        state => format!(" {state}"),
    };
    let counts = counts
        .map(|(add, remove)| format!(" +{add} -{remove}"))
        .unwrap_or_default();
    format!("{path}{state}{counts}")
}

/// The report of one file, and its totals; `false` if it was not compared.
fn report(entry: &Entry, old: Side, new: Side) -> (Vec<String>, Totals, bool) {
    let mut totals = Totals::default();
    if entry.status == 'U' {
        return (
            vec![format!("{}  conflicted, not compared", head(entry, None))],
            totals,
            false,
        );
    }
    if let Some(why) = not_text(&old).or_else(|| not_text(&new)) {
        return (
            vec![format!(
                "{}  {why}, not compared",
                head(entry, entry.counts)
            )],
            totals,
            false,
        );
    }
    let text = |side: Side| match side {
        Side::Text(text) => text,
        _ => String::new(),
    };
    let (old, new) = (text(old), text(new));
    let old_path = entry.old_path.as_deref().unwrap_or(&entry.path);
    let (found, added, removed) = compare(old_path, &old, &entry.path, &new);
    let first = head(entry, Some((added, removed)));
    let Some((found, outside_added, outside_removed)) = found else {
        return (
            vec![format!(
                "{first}  no declaration rules for this file type: line counts only"
            )],
            totals,
            true,
        );
    };
    let mut lines = vec![first];
    for item in &found {
        match item.mark {
            '+' => totals.added += 1,
            '-' => totals.removed += 1,
            '~' => totals.signatures += 1,
            _ => totals.edited += 1,
        }
    }
    for item in found.iter().take(MAX_SHOWN) {
        lines.extend(found_lines(item));
    }
    if found.len() > MAX_SHOWN {
        lines.push(format!(
            "  … {} more",
            plural(found.len() - MAX_SHOWN, "declaration")
        ));
    }
    if outside_added + outside_removed > 0 {
        lines.push(format!(
            "  other lines: +{outside_added} -{outside_removed} outside declarations"
        ));
    }
    if found.is_empty() && outside_added + outside_removed == 0 && added + removed == 0 {
        // A mode change or line endings only: the lines are the same.
        lines[0].push_str("  no line changes");
    }
    (lines, totals, true)
}

/// `bykit diff --semantic`: `range` is `A..B` or `A...B`; without it, HEAD (the merge base of
/// `base` and HEAD with `--base`) against the working tree, or against the index with
/// `staged`. `paths` limit the files as they do for `bykit diff`.
pub fn run(
    paths: &[PathBuf],
    range: Option<&str>,
    staged: bool,
    base: Option<&str>,
) -> Result<Body> {
    if range.is_some() && (staged || base.is_some()) {
        return Err(input(
            "a diff range cannot be combined with --staged or --base",
        ));
    }
    if range.is_some_and(|range| range.starts_with('-')) {
        return Err(input("a diff range cannot start with '-'"));
    }
    let base: Option<Base> = base.map(merge_base).transpose()?;
    // The working tree is a side unless a range or --staged names both.
    let worktree = range.is_none() && !staged;
    let (raw, untracked) = std::thread::scope(|s| {
        let untracked = worktree.then(|| s.spawn(|| others(paths)));
        let raw = match (range, &base) {
            (Some(range), _) => git(summary_args(false, Some(range)), paths),
            (None, Some(base)) => git(summary_args(staged, Some(&base.id)), paths),
            (None, None) if staged => git(summary_args(true, None), paths),
            (None, None) => {
                git(summary_args(false, Some("HEAD")), paths).or_else(|error| match unborn_tree() {
                    Some(empty) => git(summary_args(false, Some(&empty)), paths),
                    None => Err(error),
                })
            }
        };
        let untracked = untracked.map(|thread| thread.join().expect("git thread panicked"));
        (raw, untracked)
    });
    let raw = raw?;
    let untracked = match untracked {
        Some(others) => untracked_and_conflicts(&others?).0,
        None => 0,
    };
    let entries = entries(&raw);
    let mut lines: Vec<String> = base
        .as_ref()
        .map(|base| format!("base: {}", base.describe()))
        .into_iter()
        .collect();
    if entries.is_empty() {
        let mut text = lines;
        text.push(NO_CHANGES.into());
        if untracked > 0 {
            text.push(untracked_line(untracked));
        }
        return Ok(Body::text(text.join("\n")));
    }
    // Paths from the root, for the working tree.
    let root = if worktree && entries.iter().any(|entry| zero(&entry.new_id)) {
        let top = git_plain(&["rev-parse", "--show-toplevel"])?;
        Some(PathBuf::from(top.trim_end_matches(['\r', '\n'])))
    } else {
        None
    };
    let compared: Vec<&Entry> = entries.iter().take(MAX_FILES).collect();
    let reports = crate::files::in_parallel(compared, |entry| {
        if entry.status == 'U' {
            return report(entry, Side::Absent, Side::Absent);
        }
        let old = if zero(&entry.old_id) {
            Side::Absent
        } else {
            blob(&entry.old_mode, &entry.old_id)
        };
        let new = match (&root, zero(&entry.new_id)) {
            (_, false) => blob(&entry.new_mode, &entry.new_id),
            (Some(root), true) => on_disk(root, &entry.new_mode, &entry.path),
            (None, true) => Side::Absent,
        };
        report(entry, old, new)
    });
    let mut totals = Totals::default();
    let mut skipped = 0;
    let mut heads = BTreeSet::new();
    for (report, file_totals, compared) in reports {
        totals += file_totals;
        skipped += usize::from(!compared);
        if let Some(first) = report.first() {
            heads.insert(first.clone());
        }
        lines.extend(report);
    }
    let rest = entries.len().saturating_sub(MAX_FILES);
    if rest > 0 {
        lines.push(format!(
            "… {} not compared (limit {MAX_FILES} files; give paths to narrow):",
            plural(rest, "more file")
        ));
        for entry in entries.iter().skip(MAX_FILES) {
            lines.push(format!("  {}", head(entry, entry.counts)));
        }
        skipped += rest;
    }
    if untracked > 0 {
        lines.push(untracked_line(untracked));
    }
    let mut summary = format!(
        "{} · {} added, {} removed, {} signature{}, {} edited",
        plural(entries.len(), "changed file"),
        totals.added,
        totals.removed,
        totals.signatures,
        if totals.signatures == 1 { "" } else { "s" },
        totals.edited
    );
    if skipped > 0 {
        summary.push_str(&format!(" · {skipped} not compared"));
    }
    Ok(Body {
        text: lines.join("\n"),
        summary: Some(summary),
        summary_first: true,
        total: Some(entries.len()),
        heads,
        ..Default::default()
    })
}

fn untracked_line(count: usize) -> String {
    format!("untracked: {count} (not compared; `git add -N FILE` includes one)")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(old: &str, new: &str, path: &str) -> Vec<String> {
        let (found, _, _) = compare(path, old, path, new);
        let (found, outside_added, outside_removed) = found.expect("known file type");
        let mut lines: Vec<String> = found.iter().flat_map(found_lines).collect();
        if outside_added + outside_removed > 0 {
            lines.push(format!("other +{outside_added} -{outside_removed}"));
        }
        lines
    }

    #[test]
    fn declarations_are_added_removed_edited_and_resigned() {
        let old = "fn keep() {\n    1;\n}\n\nfn edit() {\n    old();\n}\n\nfn sign(a: u8) {\n}\n\nfn gone() {\n}\n";
        let new = "fn keep() {\n    1;\n}\n\nfn edit() {\n    new();\n}\n\nfn sign(a: u16) {\n}\n\nfn fresh() {\n}\n";
        assert_eq!(
            found(old, new, "lib.rs"),
            [
                "  * 5-7: fn edit()",
                "  ~ 9: fn sign(a: u16)",
                "      was: fn sign(a: u8)",
                "  + 12: fn fresh()",
                "  - (was 12) fn gone()",
            ]
        );
    }

    #[test]
    fn a_member_edit_is_told_once_and_changes_outside_count_apart() {
        let old = "use a;\n\nimpl S {\n    fn one(&self) {\n        1;\n    }\n}\n";
        let new = "use b;\n\nimpl S {\n    fn one(&self) {\n        2;\n    }\n}\n";
        assert_eq!(
            found(old, new, "lib.rs"),
            ["  * 4-6: fn one(&self)  [S.one]", "other +1 -1"]
        );
    }

    #[test]
    fn reindenting_a_signature_is_no_signature_change() {
        let old = "def run(a, b):\n    return a\n";
        let new = "def run(a,  b):\n    return a\n";
        assert_eq!(found(old, new, "x.py"), ["  * 1-2: def run(a,  b):"]);
    }

    #[test]
    fn an_added_file_lists_its_declarations_and_an_unknown_type_has_none() {
        let new = "class A:\n    pass\n\ndef f():\n    pass\n";
        assert_eq!(
            found("", new, "x.py"),
            ["  + 1: class A:", "  + 4: def f():"]
        );
        let (found, added, removed) = compare("notes.txt", "a\n", "notes.txt", "b\n");
        assert!(found.is_none());
        assert_eq!((added, removed), (1, 1));
    }

    #[test]
    fn raw_records_pair_with_their_counts() {
        let none = "0".repeat(40);
        let one = "1".repeat(40);
        let raw = format!(
            ":100644 100644 {one} {none} M\0src/a.rs\0\
             :000000 100644 {none} {one} A\0b.bin\0\
             :100644 100644 {one} {one} R090\0old.rs\0new.rs\0\
             3\t1\tsrc/a.rs\0-\t-\tb.bin\0\
             2\t2\t\0old.rs\0new.rs\0"
        );
        let found = entries(&raw);
        let summary: Vec<_> = found
            .iter()
            .map(|e| (e.status, e.path.as_str(), e.old_path.as_deref(), e.counts))
            .collect();
        assert_eq!(
            summary,
            [
                ('A', "b.bin", None, None),
                ('R', "new.rs", Some("old.rs"), Some((2, 2))),
                ('M', "src/a.rs", None, Some((3, 1))),
            ]
        );
        assert!(zero(&found[2].new_id));
        assert_eq!(found[0].old_mode, "000000");
    }

    #[test]
    fn binary_and_undecodable_sides_are_not_text() {
        assert!(matches!(decode(b"a\0b".to_vec()), Side::Binary));
        // Invalid UTF-8 without a NUL.
        assert!(matches!(decode(vec![b'a', 0xc3, 0x28]), Side::Binary));
        assert!(
            matches!(decode(b"plain\r\ntext\r\n".to_vec()), Side::Text(text) if text == "plain\ntext\n")
        );
    }
}
