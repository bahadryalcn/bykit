use crate::{
    files::{commit, Document},
    input, Result,
};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug)]
enum Part {
    Key(String),
    Index(usize),
}

fn parts(path: &str) -> Result<Vec<Part>> {
    let mut result = Vec::new();
    let bytes = path.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            let end = path[i + 1..]
                .find(']')
                .map(|n| i + 1 + n)
                .ok_or_else(|| input("unclosed index"))?;
            let index = path[i + 1..end]
                .parse()
                .map_err(|_| input("index must be a nonnegative integer"))?;
            result.push(Part::Index(index));
            i = end + 1;
        } else {
            let start = i;
            while i < bytes.len() && !matches!(bytes[i], b'.' | b'[' | b']') {
                i += 1;
            }
            if i == start {
                return Err(input("invalid path"));
            }
            result.push(Part::Key(path[start..i].into()));
        }
        if i < bytes.len() && bytes[i] == b'.' {
            i += 1;
            if i == bytes.len() || matches!(bytes[i], b'.' | b'[' | b']') {
                return Err(input("invalid path"));
            }
        } else if i < bytes.len() && bytes[i] != b'[' {
            return Err(input("invalid path"));
        }
    }
    Ok(result)
}

/// `text` as a path into `value`: a literal root key first, since locale keys hold dots
/// (`settings.title`, `Copy link.`), then a dotted/bracket path.
fn path_in(value: &Value, text: &str) -> Result<Vec<Part>> {
    if value.as_object().is_some_and(|map| map.contains_key(text)) {
        return Ok(vec![Part::Key(text.to_owned())]);
    }
    parts(text)
}

fn load(path: &Path) -> Result<(Document, Value, bool)> {
    let document = Document::load(path)?;
    let extension = path.extension().and_then(|s| s.to_str()).unwrap_or("json");
    let value = match extension {
        "yaml" | "yml" => serde_yaml::from_str(&document.text).map_err(|e| input(e.to_string()))?,
        "toml" => {
            let value: toml::Value =
                toml::from_str(&document.text).map_err(|e| input(e.to_string()))?;
            serde_json::to_value(value)?
        }
        "jsonc" => json5::from_str(&document.text).map_err(|e| input(e.to_string()))?,
        _ => serde_json::from_str(&document.text)?,
    };
    Ok((
        document,
        value,
        !matches!(extension, "yaml" | "yml" | "toml"),
    ))
}

/// Which of `wanted` each file has: a literal root key first (locale keys hold dots and
/// spaces), then a `a.b[0]` path. `target` is one file or a directory of data files.
pub fn has(target: &Path, wanted: &[String]) -> Result<String> {
    let files: Vec<_> = if target.is_dir() {
        let mut files: Vec<_> = std::fs::read_dir(target)?
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| matches!(e, "json" | "jsonc" | "yaml" | "yml" | "toml"))
            })
            .collect();
        files.sort();
        files
    } else {
        vec![target.to_path_buf()]
    };
    if files.is_empty() {
        return Err(input(format!(
            "{}: no data files",
            crate::files::display(target)
        )));
    }
    let name = |p: &Path| {
        p.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let mut lines = Vec::new();
    let mut loaded = Vec::new();
    for file in &files {
        match load(file) {
            Ok((_, value, _)) => loaded.push((name(file), Some(value))),
            Err(error) => {
                // An unreadable file (for example one left with merge markers) holds nothing.
                lines.push(format!("{}: unreadable: {}", name(file), error.message));
                loaded.push((name(file), None));
            }
        }
    }
    let mut complete = 0;
    for key in wanted {
        let missing: Vec<&str> = loaded
            .iter()
            .filter(|(_, value)| {
                value.as_ref().is_none_or(|value| {
                    path_in(value, key)
                        .and_then(|p| get(value, &p).map(|_| ()))
                        .is_err()
                })
            })
            .map(|(file, _)| file.as_str())
            .collect();
        if missing.is_empty() {
            complete += 1;
            lines.push(format!("{key:?}: all {}", loaded.len()));
        } else {
            lines.push(format!("{key:?}: missing in {}", missing.join(", ")));
        }
    }
    lines.insert(
        0,
        format!(
            "{} keys × {} files: {complete} complete, {} missing somewhere",
            wanted.len(),
            files.len(),
            wanted.len() - complete
        ),
    );
    Ok(lines.join("\n"))
}

fn get<'a>(mut value: &'a Value, path: &[Part]) -> Result<&'a Value> {
    for part in path {
        value = match part {
            Part::Key(key) => value.as_object().and_then(|v| v.get(key)),
            Part::Index(index) => value.as_array().and_then(|v| v.get(*index)),
        }
        .ok_or_else(|| input("path not found or wrong container type"))?;
    }
    Ok(value)
}

fn parent<'a>(mut value: &'a mut Value, path: &[Part]) -> Result<&'a mut Value> {
    for part in path {
        value = match part {
            Part::Key(key) => value.as_object_mut().and_then(|v| v.get_mut(key)),
            Part::Index(index) => value.as_array_mut().and_then(|v| v.get_mut(*index)),
        }
        .ok_or_else(|| input("parent path not found or wrong container type"))?;
    }
    Ok(value)
}

fn keys(value: &Value, prefix: &str, output: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                output.insert(path.clone());
                keys(value, &path, output);
            }
        }
        Value::Array(array) => {
            for (index, value) in array.iter().enumerate() {
                let path = format!("{prefix}[{index}]");
                output.insert(path.clone());
                keys(value, &path, output);
            }
        }
        _ => {}
    }
}

fn mutate(value: &mut Value, path: &[Part], replacement: Option<Value>) -> Result<()> {
    let (last, ancestors) = path
        .split_last()
        .ok_or_else(|| input("mutation requires a nonempty path"))?;
    let target = parent(value, ancestors)?;
    match (last, replacement) {
        (Part::Key(key), Some(value)) => {
            target
                .as_object_mut()
                .ok_or_else(|| input("expected object"))?
                .insert(key.clone(), value);
        }
        (Part::Key(key), None) => {
            target
                .as_object_mut()
                .ok_or_else(|| input("expected object"))?
                .shift_remove(key)
                .ok_or_else(|| input("path not found"))?;
        }
        (Part::Index(index), replacement) => {
            let array = target
                .as_array_mut()
                .ok_or_else(|| input("expected array"))?;
            if *index >= array.len() {
                return Err(input("array index out of bounds"));
            }
            if let Some(value) = replacement {
                array[*index] = value;
            } else {
                array.remove(*index);
            }
        }
    }
    Ok(())
}

/// Applies every mutation to `value` and re-renders `document` in its own style (indent
/// and trailing newline); returns a summary such as "1 added, 2 replaced".
fn apply(
    document: &mut Document,
    value: &mut Value,
    mutations: Vec<(Vec<Part>, Option<Value>)>,
) -> Result<String> {
    let (mut added, mut replaced, mut deleted) = (0, 0, 0);
    for (path, replacement) in mutations {
        match (&replacement, get(value, &path).is_ok()) {
            (None, _) => deleted += 1,
            (Some(_), true) => replaced += 1,
            (Some(_), false) => added += 1,
        }
        mutate(value, &path, replacement)?;
    }
    let changes = [
        (added, "added"),
        (replaced, "replaced"),
        (deleted, "deleted"),
    ]
    .iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, what)| format!("{count} {what}"))
    .collect::<Vec<_>>()
    .join(", ");
    let indent = document.text.lines().find_map(|line| {
        let whitespace: String = line
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect();
        (!whitespace.is_empty()).then_some(whitespace)
    });
    let newline = document.text.ends_with('\n');
    if let Some(indent) = indent {
        let mut bytes = Vec::new();
        let formatter = serde_json::ser::PrettyFormatter::with_indent(indent.as_bytes());
        value.serialize(&mut serde_json::Serializer::with_formatter(
            &mut bytes, formatter,
        ))?;
        document.text = String::from_utf8(bytes).expect("JSON UTF-8");
    } else {
        document.text = serde_json::to_string(&value)?;
    }
    if newline {
        document.text.push('\n');
    }
    Ok(changes)
}

pub fn run(
    file: &Path,
    query: Option<&str>,
    list_keys: bool,
    set: &[String],
    delete: Option<&str>,
    missing: Option<&Path>,
) -> Result<String> {
    let (mut document, mut value, writable) = load(file)?;
    if let Some(other) = missing {
        let (_, other, _) = load(other)?;
        let (mut left, mut right) = (BTreeSet::new(), BTreeSet::new());
        keys(&value, "", &mut left);
        keys(&other, "", &mut right);
        return Ok(left
            .difference(&right)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n"));
    }
    if !set.is_empty() || delete.is_some() {
        if !writable {
            return Err(input("YAML and TOML are read-only"));
        }
        // Each --set is `path=value`, or a JSON object whose entries are set as literal
        // root keys (keys may contain dots or spaces). All mutations apply, or none.
        let mut mutations: Vec<(Vec<Part>, Option<Value>)> = Vec::new();
        for item in set {
            if let Ok(Value::Object(entries)) = serde_json::from_str::<Value>(item) {
                for (key, value) in entries {
                    mutations.push((vec![Part::Key(key)], Some(value)));
                }
                continue;
            }
            let (path, text) = item
                .split_once('=')
                .ok_or_else(|| input("--set expects path=value or a JSON object"))?;
            mutations.push((
                path_in(&value, path)?,
                Some(serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.into()))),
            ));
        }
        if let Some(path) = delete {
            mutations.push((path_in(&value, path)?, None));
        }
        let changes = apply(&mut document, &mut value, mutations)?;
        commit(&BTreeMap::from([(file.to_path_buf(), document)]))?;
        return Ok(format!(
            "updated {}: {changes}",
            crate::files::display(file)
        ));
    }
    let value = get(&value, &path_in(&value, query.unwrap_or(""))?)?;
    if list_keys {
        return match value {
            Value::Object(map) => Ok(map.keys().cloned().collect::<Vec<_>>().join("\n")),
            Value::Array(array) => Ok((0..array.len())
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join("\n")),
            _ => Err(input("--keys requires an object or array")),
        };
    }
    Ok(serde_json::to_string_pretty(value)?)
}

/// Leaf keys (strings, numbers, arrays) under `prefix`; objects are walked, not listed.
fn leaf_keys(value: &Value, prefix: &str, output: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                leaf_keys(value, &path, output);
            }
        }
        _ if !prefix.is_empty() => output.push(prefix.to_owned()),
        _ => {}
    }
}

/// Leaf keys of `file` that no file under `paths` holds as a quoted literal (`"key"`,
/// `'key'` or `` `key` ``). Files in the locale file's own directory are skipped, since the
/// other locales hold every key too. Keys built at runtime cannot be seen and show as unused.
pub fn unused(file: &Path, paths: &[PathBuf]) -> Result<String> {
    let (_, value, _) = load(file)?;
    let mut leaves = Vec::new();
    leaf_keys(&value, "", &mut leaves);
    let locale_dir = fs::canonicalize(file)?.parent().map(Path::to_path_buf);
    // Each key as written raw and as escaped inside a JS/JSON string (`\"`, `\n`, `\'`).
    let mut patterns: Vec<String> = Vec::new();
    let mut owners: Vec<usize> = Vec::new();
    for (index, key) in leaves.iter().enumerate() {
        let json = serde_json::to_string(key)?;
        let mut variants = vec![
            key.clone(),
            json[1..json.len() - 1].to_owned(),
            key.replace('\\', "\\\\").replace('\'', "\\'"),
        ];
        variants.sort();
        variants.dedup();
        for variant in variants {
            patterns.push(variant);
            owners.push(index);
        }
    }
    let matcher = aho_corasick::AhoCorasick::new(&patterns).map_err(|e| input(e.to_string()))?;
    let mut used = vec![false; leaves.len()];
    let quote = |byte: Option<&u8>| matches!(byte, Some(b'"' | b'\'' | b'`'));
    let mut scanned = 0usize;
    for source in crate::search::walk(paths, &[], &[])? {
        let parent = fs::canonicalize(&source)
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        if parent.is_some() && parent == locale_dir {
            continue;
        }
        let Ok(bytes) = fs::read(&source) else {
            continue;
        };
        if bytes.contains(&0) {
            continue;
        }
        scanned += 1;
        for found in matcher.find_overlapping_iter(&bytes) {
            let before = found.start().checked_sub(1).and_then(|i| bytes.get(i));
            if quote(before) && quote(bytes.get(found.end())) {
                used[owners[found.pattern().as_usize()]] = true;
            }
        }
    }
    let unused: Vec<&str> = leaves
        .iter()
        .zip(&used)
        .filter(|(_, used)| !**used)
        .map(|(key, _)| key.as_str())
        .collect();
    let mut text = format!(
        "{} of {} keys unused in {scanned} files (only quoted literals count; keys built at runtime show as unused)",
        unused.len(),
        leaves.len()
    );
    for key in unused {
        text.push('\n');
        text.push_str(key);
    }
    Ok(text)
}

/// One call, many files: `plan` is `{"de.json": {"Key": "text"}, ...}` (or `-` to read it
/// from stdin) with file names relative to the directory `dir`. Each entry's keys are
/// literal root keys, as in a JSON-object `--set`. Every file is validated and rendered
/// before any is written, and the writes roll back together.
pub fn set_each(dir: &Path, plan: &str) -> Result<String> {
    let text = if plan == "-" {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)?;
        text
    } else {
        plan.to_owned()
    };
    let Value::Object(files) = serde_json::from_str::<Value>(&text)
        .map_err(|e| input(format!("--set-each expects a JSON object: {e}")))?
    else {
        return Err(input(
            r#"--set-each expects {"file.json": {"Key": "value"}, ...}"#,
        ));
    };
    if !dir.is_dir() {
        return Err(input(
            "--set-each needs a directory to resolve file names in",
        ));
    }
    let (mut documents, mut totals) = (BTreeMap::new(), [0usize; 3]);
    for (name, entries) in files {
        let Value::Object(entries) = entries else {
            return Err(input(format!(
                "{name}: expected an object of keys to values"
            )));
        };
        let relative = Path::new(&name);
        if !relative
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
        {
            return Err(input(format!(
                "{name}: must be a path inside {}",
                dir.display()
            )));
        }
        let path = dir.join(relative);
        let (mut document, mut value, writable) = load(&path)?;
        if !writable {
            return Err(input(format!("{name}: YAML and TOML are read-only")));
        }
        let mutations = entries
            .into_iter()
            .map(|(key, value)| (vec![Part::Key(key)], Some(value)))
            .collect::<Vec<_>>();
        for (path, _) in &mutations {
            totals[usize::from(get(&value, path).is_ok())] += 1;
        }
        apply(&mut document, &mut value, mutations)?;
        documents.insert(path, document);
    }
    if documents.is_empty() {
        return Ok("0 files".to_owned());
    }
    commit(&documents)?;
    let [added, replaced, _] = totals;
    let changes = [(added, "added"), (replaced, "replaced")]
        .iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, what)| format!("{count} {what}"))
        .collect::<Vec<_>>()
        .join(", ");
    Ok(format!(
        "updated {} file{}: {changes}",
        documents.len(),
        if documents.len() == 1 { "" } else { "s" }
    ))
}
