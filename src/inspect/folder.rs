//! What `inspect` answers for a folder, and for a word that only names resemble.

use crate::{
    files, names, paging,
    paging::{Body, Opts},
    search, Result,
};
use serde_json::{json, Map, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    path::{Path, PathBuf},
};

/// A line of the listing holds no more characters than this, unless one name needs more.
const LINE: usize = 160;

/// How many folders and files with a similar name `inspect` lists.
const SIMILAR_SHOWN: usize = 8;

/// A path as `inspect` names it: forward slashes, without `./` or a last `/`.
pub(super) fn shown(path: &Path) -> String {
    let text = files::display(path);
    let mut text = text.as_str();
    while let Some(rest) = text.strip_prefix("./") {
        text = rest.trim_start_matches('/');
    }
    match text.trim_end_matches('/') {
        "" if text.is_empty() => ".".into(),
        "" => "/".into(),
        trimmed => trimmed.into(),
    }
}

/// A name in a line of names, quoted if it would not stand on its own.
fn word(name: &str) -> String {
    if name
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '"')
    {
        format!("{name:?}")
    } else {
        name.to_owned()
    }
}

/// The files of one folder: its lines, and the line that only counts them.
struct Group {
    lines: Vec<String>,
    count: String,
    files: usize,
}

fn group(folder: &str, names: &[&str]) -> Group {
    let head = match folder {
        "" => String::new(),
        _ => format!("{}/ ", word(folder)),
    };
    let mut lines = Vec::new();
    let mut line = head.clone();
    for name in names {
        let name = word(name);
        if line.len() > head.len() {
            if line.chars().count() + 1 + name.chars().count() > LINE {
                lines.push(std::mem::replace(&mut line, head.clone()));
            } else {
                line.push(' ');
            }
        }
        line.push_str(&name);
    }
    lines.push(line);
    let folder = if folder.is_empty() { "." } else { folder };
    Group {
        lines,
        count: format!(
            "{}/ ({})",
            word(folder),
            search::plural(names.len(), "file")
        ),
        files: names.len(),
    }
}

/// The characters a line takes in the output, its line break included.
fn cost(line: &str, json: bool) -> usize {
    if json {
        // The quotes of the encoded text stand for the two characters of the `\n`.
        Value::from(line).to_string().chars().count()
    } else {
        line.chars().count() + 1
    }
}

/// The lines that fit in `opts.budget` below `head`, and how many file names they leave out.
/// Every folder keeps at least its count while there is room, so that none is hidden.
fn fit(head: &str, groups: &[Group], opts: &Opts) -> (Vec<String>, usize) {
    let lines: Vec<&String> = groups.iter().flat_map(|group| &group.lines).collect();
    let whole = std::iter::once(head)
        .chain(lines.iter().map(|line| line.as_str()))
        .collect::<Vec<_>>()
        .join("\n");
    if opts.all || paging::fits_plain(&whole, opts.budget, opts.json) {
        return (lines.into_iter().cloned().collect(), 0);
    }
    // Room for the notice below the list and for the other fields of the `--json` object.
    let room = opts
        .budget
        .saturating_sub(cost(head, opts.json) + if opts.json { 260 } else { 110 });
    let of = |lines: &[String]| {
        lines
            .iter()
            .map(|line| cost(line, opts.json))
            .sum::<usize>()
    };
    let counted: Vec<usize> = groups
        .iter()
        .map(|group| cost(&group.count, opts.json))
        .collect();
    let mut used: usize = counted.iter().sum();
    let mut full = vec![false; groups.len()];
    for (index, group) in groups.iter().enumerate() {
        let next = used - counted[index] + of(&group.lines);
        if next <= room {
            used = next;
            full[index] = true;
        }
    }
    let mut out = Vec::new();
    let mut hidden = 0;
    let mut used = 0;
    for (group, full) in groups.iter().zip(full) {
        let part = if full {
            group.lines.as_slice()
        } else {
            std::slice::from_ref(&group.count)
        };
        let size = of(part);
        if used + size > room {
            // Nothing after this one is shown either.
            used = room;
            hidden += group.files;
            continue;
        }
        used += size;
        if !full {
            hidden += group.files;
        }
        out.extend_from_slice(part);
    }
    (out, hidden)
}

/// The files below the folder `path`, grouped by their folder, without the ignored ones.
pub(super) fn listing(path: &Path, globs: &[String], opts: &Opts) -> Result<Body> {
    let (walked, skipped) = search::walk_globs_and_skip(&[path.to_path_buf()], globs)?;
    let files: BTreeSet<String> = walked.iter().map(|file| shown(file)).collect();
    let mut folders = BTreeMap::<&str, Vec<&str>>::new();
    for file in &files {
        let (folder, name) = file.rsplit_once('/').unwrap_or(("", file));
        folders.entry(folder).or_default().push(name);
    }
    let groups: Vec<Group> = folders
        .iter()
        .map(|(folder, names)| group(folder, names))
        .collect();
    let name = shown(path);
    let head = format!(
        "directory {} ({})",
        word(&name),
        search::plural(files.len(), "file")
    );
    let (mut lines, hidden) = fit(&head, &groups, opts);
    if hidden > 0 {
        lines.push(format!(
            "{} not shown (--all), or list one folder: bykit inspect FOLDER",
            search::plural(hidden, "file name")
        ));
    }
    lines.insert(0, head);
    let mut fields = Map::from_iter([
        ("directory".into(), Value::from(name)),
        ("files".into(), json!(files.len())),
    ]);
    if hidden > 0 {
        fields.insert("omittedFiles".into(), json!(hidden));
    }
    Ok(Body {
        text: lines.join("\n"),
        total: Some(files.len()),
        partial: skipped.note(),
        fields: Some(fields),
        ..Default::default()
    })
}

/// The last part of a path, or the whole of a word.
fn last_part(name: &str) -> &str {
    let name = name.trim_end_matches(['/', '\\']);
    name.rsplit(['/', '\\']).next().unwrap_or(name)
}

/// The folders and then the files of `scope` whose own name contains the last part of `name`,
/// in any case. A folder ends with `/` and has the number of files below it.
pub(super) fn similar(scope: &[(PathBuf, String)], name: &str) -> Vec<(String, Option<usize>)> {
    let fold = |text: &str| names::composed(text).to_lowercase();
    let needle = fold(last_part(name));
    if needle.is_empty() {
        return Vec::new();
    }
    let mut folders = BTreeMap::<&str, usize>::new();
    let mut files = Vec::new();
    for (_, path) in scope {
        let mut start = 0;
        for (end, _) in path.match_indices('/') {
            if fold(&path[start..end]).contains(&needle) {
                *folders.entry(&path[..=end]).or_default() += 1;
            }
            start = end + 1;
        }
        if fold(&path[start..]).contains(&needle) {
            files.push((path.clone(), None));
        }
    }
    folders
        .into_iter()
        .map(|(folder, count)| (folder.to_owned(), Some(count)))
        .chain(files)
        .collect()
}

/// Writes the names that `similar` found for `name`. Returns the heading and the JSON fields.
pub(super) fn write_similar(
    out: &mut String,
    similar: &[(String, Option<usize>)],
    name: &str,
    all: bool,
) -> (String, Map<String, Value>) {
    let head = format!("paths containing {:?}", last_part(name));
    writeln!(out, "{head}").unwrap();
    let shown = if all {
        similar.len()
    } else {
        similar.len().min(SIMILAR_SHOWN)
    };
    for (name, count) in &similar[..shown] {
        match count {
            Some(count) => writeln!(out, "  {name} ({})", search::plural(*count, "file")).unwrap(),
            None => writeln!(out, "  {name}").unwrap(),
        }
    }
    let paths: Vec<_> = similar[..shown].iter().map(|(name, _)| name).collect();
    let mut fields = Map::from_iter([("similarPaths".into(), json!(paths))]);
    if shown < similar.len() {
        let more = similar.len() - shown;
        writeln!(out, "  +{more} more (--all)").unwrap();
        fields.insert("similarOmitted".into(), more.into());
    }
    (head, fields)
}

/// The answer for the path of a file that does not exist: the names that resemble it, first
/// with its extension and then without.
pub(super) fn missing(name: &str, globs: &[String], opts: &Opts) -> Result<Body> {
    let (walked, skipped) = search::walk_globs_and_skip(&[], globs)?;
    let scope: Vec<(PathBuf, String)> = walked
        .into_iter()
        .map(|file| {
            let name = shown(&file);
            (file, name)
        })
        .collect();
    let mut wanted = last_part(name);
    let mut found = similar(&scope, wanted);
    if found.is_empty() {
        wanted = wanted.rsplit_once('.').map_or(wanted, |(stem, _)| stem);
        found = similar(&scope, wanted);
    }
    let mut body = Body {
        text: format!("no file {name:?}\n"),
        total: Some(0),
        partial: skipped.note(),
        ..Default::default()
    };
    if !found.is_empty() {
        let (head, fields) = write_similar(&mut body.text, &found, wanted, opts.all);
        body.heads.insert(head);
        body.fields = Some(fields);
    }
    Ok(body)
}
