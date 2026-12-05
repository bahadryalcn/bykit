//! `bykit env`: inspect a `.env` file without ever showing a value.
//!
//! Security invariant: no text from the right-hand side of a `KEY=value` line, and no text
//! from a line that could not be parsed, reaches the output. Rows show key names, a status
//! and a value length; warnings show a file, a line number, and a key name only when the key
//! is a valid name.

use crate::{input, Result};
use std::{collections::HashMap, path::Path};

/// One key as the file defines it. A repeated key keeps its first line and position, and the
/// length of its last value (the value most loaders use).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    key: String,
    line: usize,
    /// Characters in the value after quotes and escapes are removed.
    len: usize,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Parsed {
    entries: Vec<Entry>,
    /// `(line, message)`; messages never contain value text.
    warnings: Vec<(usize, String)>,
}

/// A name a shell or dotenv loader accepts: a letter or `_`, then letters, digits, `_`, `.`
/// or `-`.
fn valid_key(key: &str) -> bool {
    let mut chars = key.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

/// Scans a quoted value that starts after the opening quote `q` in `text`. Returns the decoded
/// length and the byte offset just after the closing quote, or `None` when it does not close.
fn scan_quoted(text: &str, q: char) -> Option<(usize, usize)> {
    let mut len = 0;
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        if c == q {
            return Some((len, i + c.len_utf8()));
        }
        // Only double quotes have escapes: `\"`, `\\`, `\n` and the like are one character.
        if c == '\\' && q == '"' {
            chars.next();
        }
        len += 1;
    }
    None
}

/// Length of an unquoted value: an inline comment (`#` after whitespace) is cut off and the
/// value is trimmed. The flag tells whether whitespace remains inside the value.
fn unquoted(rest: &str) -> (usize, bool) {
    let bytes = rest.as_bytes();
    let end = (1..bytes.len())
        .find(|&i| bytes[i] == b'#' && bytes[i - 1].is_ascii_whitespace())
        .unwrap_or(bytes.len());
    // `KEY= #comment` has an empty value; `KEY=#abc` keeps `#abc`.
    let value = rest[..end].trim();
    (value.chars().count(), value.contains(char::is_whitespace))
}

fn parse(text: &str) -> Parsed {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<&str> = text
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();
    let mut parsed = Parsed::default();
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut i = 0;
    while i < lines.len() {
        let n = i + 1;
        let line = lines[i].trim_start();
        i += 1;
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line
            .strip_prefix("export ")
            .map(str::trim_start)
            .unwrap_or(line);
        let Some((key_part, rest)) = line.split_once('=') else {
            parsed.warnings.push((n, "missing `=`".into()));
            continue;
        };
        let key = key_part.trim_end();
        if key.is_empty() {
            parsed.warnings.push((n, "no key before `=`".into()));
            continue;
        }
        if !valid_key(key) {
            // The text before `=` is not echoed: it may be a pasted secret.
            parsed.warnings.push((n, "invalid key name".into()));
            continue;
        }
        if key_part.len() != key.len() || rest.starts_with(char::is_whitespace) {
            parsed
                .warnings
                .push((n, format!("{key}: spaces around `=`")));
        }
        let value = rest.trim_start();
        let len = match value.chars().next() {
            Some(q @ ('"' | '\'' | '`')) => {
                let after = &value[1..];
                if let Some((len, end)) = scan_quoted(after, q) {
                    trailing(&mut parsed, n, key, &after[end..]);
                    len
                } else {
                    // A quoted value can span lines; it ends at the first closing quote.
                    let mut joined = after.to_owned();
                    let mut closed = None;
                    for (j, next) in lines.iter().enumerate().skip(i) {
                        joined.push('\n');
                        joined.push_str(next);
                        if let Some((len, end)) = scan_quoted(&joined, q) {
                            closed = Some((j, len, end));
                            break;
                        }
                    }
                    match closed {
                        Some((j, len, end)) => {
                            trailing(&mut parsed, n, key, &joined[end..]);
                            i = j + 1;
                            len
                        }
                        None => {
                            parsed
                                .warnings
                                .push((n, format!("{key}: unclosed {q} quote")));
                            after.chars().count()
                        }
                    }
                }
            }
            _ => {
                let (len, spaces) = unquoted(rest);
                if spaces {
                    parsed
                        .warnings
                        .push((n, format!("{key}: unquoted value contains spaces")));
                }
                len
            }
        };
        match seen.get(key) {
            Some(&index) => {
                let first = parsed.entries[index].line;
                parsed.warnings.push((
                    n,
                    format!("{key}: duplicate key, first on line {first}; the last value counts"),
                ));
                parsed.entries[index].len = len;
            }
            None => {
                seen.insert(key.to_owned(), parsed.entries.len());
                parsed.entries.push(Entry {
                    key: key.to_owned(),
                    line: n,
                    len,
                });
            }
        }
    }
    parsed
}

fn trailing(parsed: &mut Parsed, n: usize, key: &str, rest: &str) {
    let rest = rest.trim_start();
    if !rest.is_empty() && !rest.starts_with('#') {
        parsed
            .warnings
            .push((n, format!("{key}: text after the closing quote")));
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn status(len: usize) -> String {
    if len == 0 {
        "EMPTY".into()
    } else {
        format!("SET ({})", plural(len, "char", "chars"))
    }
}

fn load(path: &Path) -> Result<Parsed> {
    let shown = path.display();
    if path.is_dir() {
        return Err(input(format!("{shown}: is a directory, not an env file")));
    }
    let bytes = std::fs::read(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => input(format!("{shown}: path does not exist")),
        _ => input(format!("{shown}: {error}")),
    })?;
    let mut parsed = parse(&String::from_utf8_lossy(&bytes));
    if std::str::from_utf8(&bytes).is_err() {
        parsed.warnings.insert(0, (0, "not valid UTF-8".into()));
    }
    Ok(parsed)
}

fn warning_lines(path: &Path, parsed: &Parsed, out: &mut Vec<String>) {
    for (line, message) in &parsed.warnings {
        out.push(if *line == 0 {
            format!("{}: {message}", path.display())
        } else {
            format!("{}:{line}: {message}", path.display())
        });
    }
}

/// The report for `bykit env FILE [--compare OTHER]` and the number of keys it lists.
pub fn run(file: &Path, compare: Option<&Path>) -> Result<(String, usize)> {
    let parsed = load(file)?;
    match compare {
        None => Ok(single(file, &parsed)),
        Some(other) => {
            let reference = load(other)?;
            Ok(compared(file, &parsed, other, &reference))
        }
    }
}

fn single(file: &Path, parsed: &Parsed) -> (String, usize) {
    let empty = parsed.entries.iter().filter(|e| e.len == 0).count();
    let mut out = vec![format!(
        "{}: {}, {} set, {} empty, {}",
        file.display(),
        plural(parsed.entries.len(), "key", "keys"),
        parsed.entries.len() - empty,
        empty,
        plural(parsed.warnings.len(), "warning", "warnings"),
    )];
    warning_lines(file, parsed, &mut out);
    out.extend(
        parsed
            .entries
            .iter()
            .map(|e| format!("{}  {}", e.key, status(e.len))),
    );
    (out.join("\n"), parsed.entries.len())
}

fn compared(file: &Path, parsed: &Parsed, other: &Path, reference: &Parsed) -> (String, usize) {
    let have: HashMap<&str, &Entry> = parsed.entries.iter().map(|e| (e.key.as_str(), e)).collect();
    let want: HashMap<&str, &Entry> = reference
        .entries
        .iter()
        .map(|e| (e.key.as_str(), e))
        .collect();
    let missing: Vec<&Entry> = reference
        .entries
        .iter()
        .filter(|e| !have.contains_key(e.key.as_str()))
        .collect();
    let extra: Vec<&Entry> = parsed
        .entries
        .iter()
        .filter(|e| !want.contains_key(e.key.as_str()))
        .collect();
    // Shared keys in the reference file's order.
    let shared: Vec<&Entry> = reference
        .entries
        .iter()
        .filter_map(|e| have.get(e.key.as_str()).copied())
        .collect();
    let empty: Vec<&Entry> = shared.iter().copied().filter(|e| e.len == 0).collect();
    let matched: Vec<&Entry> = shared.iter().copied().filter(|e| e.len > 0).collect();
    let warnings = parsed.warnings.len() + reference.warnings.len();
    let mut out = vec![format!(
        "{} vs {}: {} matched, {} empty, {} missing, {} extra, {}",
        file.display(),
        other.display(),
        matched.len(),
        empty.len(),
        missing.len(),
        extra.len(),
        plural(warnings, "warning", "warnings"),
    )];
    warning_lines(file, parsed, &mut out);
    warning_lines(other, reference, &mut out);
    // Problems first, so they stay on the first page.
    out.extend(missing.iter().map(|e| format!("{}  MISSING", e.key)));
    out.extend(empty.iter().map(|e| format!("{}  EMPTY", e.key)));
    out.extend(extra.iter().map(|e| format!("{}  EXTRA", e.key)));
    out.extend(
        matched
            .iter()
            .map(|e| format!("{}  {}", e.key, status(e.len))),
    );
    let total = missing.len() + shared.len() + extra.len();
    (out.join("\n"), total)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "s3cr3t-Value_XYZ";

    fn lens(parsed: &Parsed) -> Vec<(&str, usize)> {
        parsed
            .entries
            .iter()
            .map(|e| (e.key.as_str(), e.len))
            .collect()
    }

    fn messages(parsed: &Parsed) -> Vec<String> {
        parsed
            .warnings
            .iter()
            .map(|(n, m)| format!("{n}: {m}"))
            .collect()
    }

    #[test]
    fn parses_plain_quoted_export_and_comments() {
        let parsed = parse(
            "# comment\n\nA=abc\nexport B=\"x y\"\nC='q'\nD=\nE=val # note\nF=a#b\nG= # only\n",
        );
        assert_eq!(
            lens(&parsed),
            [
                ("A", 3),
                ("B", 3),
                ("C", 1),
                ("D", 0),
                ("E", 3),
                ("F", 3),
                ("G", 0)
            ]
        );
        assert_eq!(messages(&parsed), ["9: G: spaces around `=`"]);
    }

    #[test]
    fn counts_escapes_once_and_keeps_crlf_and_bom_out() {
        let parsed = parse("\u{feff}A=\"a\\\"b\\nc\"\r\nB='a\\b'\r\n");
        assert_eq!(lens(&parsed), [("A", 5), ("B", 3)]);
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
    }

    #[test]
    fn multiline_quoted_value_spans_lines() {
        let parsed = parse("KEY=\"line1\nline2\"\nNEXT=1\n");
        assert_eq!(lens(&parsed), [("KEY", 11), ("NEXT", 1)]);
        assert!(parsed.warnings.is_empty());
    }

    #[test]
    fn unclosed_quote_warns_and_does_not_swallow_later_keys() {
        let parsed = parse("A=\"open\nB=2\n");
        assert_eq!(lens(&parsed), [("A", 4), ("B", 1)]);
        assert_eq!(messages(&parsed), ["1: A: unclosed \" quote"]);
    }

    #[test]
    fn warns_about_syntax_without_value_text() {
        let text = format!(
            "{SECRET}\n=x\nbad key={SECRET}\n1X=2\nA = {SECRET}\nB=two {SECRET}\nC=\"q\" {SECRET}\nA=again\n"
        );
        let parsed = parse(&text);
        assert_eq!(lens(&parsed), [("A", 5), ("B", 4 + SECRET.len()), ("C", 1)]);
        let got = messages(&parsed);
        assert_eq!(
            got,
            [
                "1: missing `=`",
                "2: no key before `=`",
                "3: invalid key name",
                "4: invalid key name",
                "5: A: spaces around `=`",
                "6: B: unquoted value contains spaces",
                "7: C: text after the closing quote",
                "8: A: duplicate key, first on line 5; the last value counts",
            ]
        );
        assert!(got.iter().all(|m| !m.contains(SECRET)));
    }

    #[test]
    fn valid_key_names() {
        for key in ["A", "_a", "a.b-c_1"] {
            assert!(valid_key(key), "{key}");
        }
        for key in ["", "1A", "A B", "A$", "é"] {
            assert!(!valid_key(key), "{key}");
        }
    }

    #[test]
    fn single_report_lists_status_and_never_values() {
        let parsed = parse(&format!("TOKEN={SECRET}\nEMPTY=\nONE=x\n"));
        let (text, total) = single(Path::new(".env"), &parsed);
        assert_eq!(total, 3);
        assert_eq!(
            text,
            "\
.env: 3 keys, 2 set, 1 empty, 0 warnings
TOKEN  SET (16 chars)
EMPTY  EMPTY
ONE  SET (1 char)"
        );
        assert!(!text.contains(SECRET));
    }

    #[test]
    fn compare_groups_missing_empty_extra_then_matched() {
        let parsed = parse(&format!("A={SECRET}\nB=\nX=1\nX=2\n"));
        let reference = parse("A=example\nB=example\nC=\nD=x y\n");
        let (text, total) = compared(
            Path::new(".env"),
            &parsed,
            Path::new(".env.example"),
            &reference,
        );
        assert_eq!(total, 5);
        assert_eq!(
            text,
            "\
.env vs .env.example: 1 matched, 1 empty, 2 missing, 1 extra, 2 warnings
.env:4: X: duplicate key, first on line 3; the last value counts
.env.example:4: D: unquoted value contains spaces
C  MISSING
D  MISSING
B  EMPTY
X  EXTRA
A  SET (16 chars)"
        );
        assert!(!text.contains(SECRET));
        assert!(!text.contains("example\n") && !text.contains("x y"));
    }

    #[test]
    fn missing_file_and_directory_are_usage_errors() {
        let dir = tempfile::tempdir().unwrap();
        let error = run(&dir.path().join("nope.env"), None).unwrap_err();
        assert_eq!(error.code, 2);
        assert!(error.message.ends_with("path does not exist"), "{error:?}");
        let error = run(dir.path(), None).unwrap_err();
        assert_eq!(error.code, 2);
        let file = dir.path().join(".env");
        std::fs::write(&file, "A=1\n").unwrap();
        let error = run(&file, Some(&dir.path().join("none"))).unwrap_err();
        assert_eq!(error.code, 2);
    }

    #[test]
    fn invalid_utf8_warns_and_still_counts() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(".env");
        std::fs::write(&file, b"A=\xff\xfe\nB=2\n").unwrap();
        let (text, total) = run(&file, None).unwrap();
        assert_eq!(total, 2);
        assert!(text.contains(": not valid UTF-8"), "{text}");
        assert!(text.contains("A  SET (2 chars)"), "{text}");
    }
}
