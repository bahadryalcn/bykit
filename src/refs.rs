//! `bykit refs NAME [PATH...]`: declarations of a symbol, then every other line that uses it.

use crate::{
    files::{display, in_parallel, with_decoded_text},
    input,
    paging::Body,
    read, search, Result,
};
use aho_corasick::AhoCorasick;
use std::{borrow::Cow, collections::BTreeSet, fmt::Write, path::PathBuf};

/// A character that can be part of an identifier in the supported languages.
fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// Whether `line` has `name` as a whole identifier. In style sheets, `-` is part of names
/// such as `btn-primary`.
fn mentions(line: &str, name: &str, dashes: bool) -> bool {
    let part = |c: char| word(c) || (dashes && c == '-');
    line.match_indices(name).any(|(at, _)| {
        !line[..at].chars().next_back().is_some_and(part)
            && !line[at + name.len()..].chars().next().is_some_and(part)
    })
}

/// Whether a reference to `name` can hold `-`: a selector, at-rule or style variable, as in
/// `.btn` or `$brand`, can be used in markup and scripts too.
fn dashed_query(name: &str) -> bool {
    name.starts_with(['.', '#', '%', '@', '$']) || name.starts_with("--")
}

/// Whether names in the file at `path` can hold `-`.
fn dashed_names(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ["css", "scss", "sass", "less"].contains(&e.to_ascii_lowercase().as_str()))
}

/// The identifier that references spell: `Owner.name` and `Owner::name` use `name`.
fn needle(name: &str) -> &str {
    let last = name
        .rsplit(['.', ':'])
        .find(|part| !part.is_empty())
        .unwrap_or(name);
    last.strip_prefix("r#")
        .filter(|part| !part.is_empty())
        .unwrap_or(last)
}

#[derive(Default)]
struct FileRefs {
    path: PathBuf,
    /// (1-based line, qualified name, trimmed source)
    declarations: Vec<(usize, String, String)>,
    /// (1-based line, trimmed source)
    references: Vec<(usize, String)>,
    error: Option<crate::Error>,
}

fn scan(
    path: PathBuf,
    name: &str,
    needle: &str,
    finder: &AhoCorasick,
    dashed: bool,
) -> Option<FileRefs> {
    // Cheap byte prefilter: most files never mention the name.
    let bytes = std::fs::read(&path).ok()?;
    let utf16 = bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]);
    if !utf16 && !finder.is_match(&bytes) {
        return None;
    }
    drop(bytes);
    let mut refs = FileRefs {
        path,
        ..Default::default()
    };
    let dashes = dashed || dashed_names(&refs.path);
    let found = with_decoded_text(&refs.path, |raw| {
        let text = if raw.contains("\r\r\n") {
            Cow::Owned(raw.replace("\r\n", "\n"))
        } else {
            Cow::Borrowed(raw)
        };
        if !text.contains(needle) {
            return Ok((Vec::new(), Vec::new()));
        }
        let lines: Vec<_> = text.lines().collect();
        let declared = read::declared(&text, &refs.path, name);
        let lines_declared: BTreeSet<_> = declared.iter().map(|(line, _)| *line).collect();
        let declarations = declared
            .into_iter()
            .map(|(line, qualified)| (line + 1, qualified, lines[line].trim().to_owned()))
            .collect();
        let references = lines
            .iter()
            .enumerate()
            .filter(|(index, line)| {
                !lines_declared.contains(index) && mentions(line, needle, dashes)
            })
            .map(|(index, line)| (index + 1, line.trim().to_owned()))
            .collect();
        Ok((declarations, references))
    });
    match found {
        Ok((declarations, references)) => {
            if declarations.is_empty() && references.is_empty() {
                return None;
            }
            refs.declarations = declarations;
            refs.references = references;
        }
        Err(error) => refs.error = Some(error),
    }
    Some(refs)
}

pub fn run(name: &str, paths: &[PathBuf], globs: &[String]) -> Result<Body> {
    let needle = needle(name);
    if name.trim().is_empty() || needle.trim().is_empty() {
        return Err(input("refs needs a symbol name"));
    }
    let (files, mut skipped) = search::walk_globs_and_skip(paths, globs)?;
    let finder = AhoCorasick::new([needle]).map_err(|e| input(e.to_string()))?;
    let found: Vec<_> = in_parallel(files, |path| {
        scan(path, name, needle, &finder, dashed_query(name))
    })
    .into_iter()
    .flatten()
    .collect();
    let mut declarations = Vec::new();
    let mut groups = Vec::new();
    let mut references = 0;
    let mut files_with_refs = 0;
    for file in found {
        if let Some(error) = file.error {
            skipped.add_path(&file.path, error.message);
            continue;
        }
        let shown = display(&file.path);
        for (line, qualified, source) in &file.declarations {
            let owner = if qualified == needle {
                String::new()
            } else {
                format!("  ({qualified})")
            };
            declarations.push(format!("  {shown}:{line}  {source}{owner}"));
        }
        if !file.references.is_empty() {
            references += file.references.len();
            files_with_refs += 1;
            let mut group = shown;
            for (line, source) in &file.references {
                let _ = write!(group, "\n  {line}: {source}");
            }
            groups.push(group);
        }
    }
    let mut text = format!("declarations ({})", declarations.len());
    for line in &declarations {
        text.push('\n');
        text.push_str(line);
    }
    let _ = write!(
        text,
        "\nreferences ({references} in {files_with_refs} {})",
        if files_with_refs == 1 {
            "file"
        } else {
            "files"
        }
    );
    for group in groups {
        text.push('\n');
        text.push_str(&group);
    }
    Ok(Body {
        text,
        total: Some(declarations.len() + references),
        summary: Some(format!(
            "{}, {}",
            crate::search::plural(declarations.len(), "declaration"),
            crate::search::plural(references, "reference")
        )),
        partial: skipped.note(),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mentions_whole_identifiers_only() {
        assert!(mentions("let x = parse(y);", "parse", false));
        assert!(mentions("parse", "parse", false));
        assert!(!mentions("parser(y); reparse()", "parse", false));
        assert!(!mentions("$parse", "parse", false));
        assert!(mentions("a.parse()", "parse", false));
        assert!(mentions("a-btn", "btn", false));
        assert!(!mentions(".a-btn, .btn-x", "btn", true));
        assert!(mentions("<a class=\"btn\">", "btn", true));
    }

    #[test]
    fn needle_uses_the_member_name() {
        assert_eq!(needle("Engine.run"), "run");
        assert_eq!(needle("crate::util::run"), "run");
        assert_eq!(needle("r#type"), "type");
        assert_eq!(needle("plain"), "plain");
    }
}
