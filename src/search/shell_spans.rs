//! Comments and strings of shell scripts and of YAML, whose blocks are often scripts, for
//! `replace --code-only`.

use super::{quoted, scan_line_comment, skip_escape, Quote};
use std::{collections::HashSet, ops::Range};

/// A `$(` inside a double-quoted string, whose text is code again.
struct Open {
    /// The quote that starts the string.
    quote: usize,
    /// The spans before that string.
    spans: usize,
    /// The `(` that are open inside the `$(`.
    parens: usize,
}

/// How to read a script.
#[derive(Clone, Copy)]
struct Rules {
    /// The text is a YAML block or a here-document. It can also be prose, where a quote between
    /// letters is an apostrophe.
    embedded: bool,
    /// Code inside strings is looked for.
    nested: bool,
    /// How many here-documents hold this one.
    depth: usize,
}

pub(super) fn shell(text: &str) -> Vec<Range<usize>> {
    script(
        text,
        Rules {
            embedded: false,
            nested: true,
            depth: 0,
        },
    )
}

fn script(text: &str, rules: Rules) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    let mut refused = HashSet::new();
    let mut read_again = 0;
    let mut documents: Vec<(String, bool)> = Vec::new();
    // Words of here-documents that do not end; `<<` was a shift or something else.
    let mut endless = HashSet::new();
    let mut i = 0;
    loop {
        let next = match bytes.get(i) {
            None if open.is_empty() => return spans,
            None => None,
            Some(b'#')
                if i == 0
                    || matches!(
                        bytes[i - 1],
                        b' ' | b'\t' | b'\n' | b'\r' | b';' | b'&' | b'|' | b'(' | b')'
                    ) =>
            {
                let end = scan_line_comment(bytes, i + 1);
                spans.push(i..end);
                Some(end)
            }
            Some(b'\\') => Some(skip_escape(text, i)),
            Some(b'"') if rules.nested && !refused.contains(&i) => match string_part(text, i + 1) {
                Some((end, code)) => {
                    if code {
                        open.push(Open {
                            quote: i,
                            spans: spans.len(),
                            parens: 0,
                        });
                    }
                    spans.push(i..end - if code { 2 } else { 0 });
                    Some(end)
                }
                None => Some(i + 1),
            },
            Some(b'"') => Some(quoted(text, &mut spans, i, i, b'"', Quote::LINES)),
            Some(b'\'') if rules.embedded && is_apostrophe(text, i) => Some(i + 1),
            Some(b'\'') => {
                let escapes = i > 0 && bytes[i - 1] == b'$';
                let rules = if escapes {
                    Quote::LINES
                } else {
                    Quote::RAW_LINES
                };
                Some(quoted(text, &mut spans, i, i, b'\'', rules))
            }
            Some(b'(') => arithmetic_end(bytes, i).or_else(|| {
                if let Some(open) = open.last_mut() {
                    open.parens += 1;
                }
                Some(i + 1)
            }),
            Some(b')') => match open.last_mut() {
                None => Some(i + 1),
                Some(open) if open.parens > 0 => {
                    open.parens -= 1;
                    Some(i + 1)
                }
                // The string goes on.
                Some(_) => string_part(text, i + 1).map(|(end, code)| {
                    if !code {
                        open.pop();
                    }
                    let string = i + 1..end - if code { 2 } else { 0 };
                    if !string.is_empty() {
                        spans.push(string);
                    }
                    end
                }),
            },
            Some(b'<') if bytes.get(i + 1) == Some(&b'<') => {
                let (end, word) = here_document(text, i);
                documents.extend(word);
                Some(end)
            }
            Some(b'\n') => {
                i += 1;
                for document in documents.drain(..) {
                    if endless.contains(&document) {
                        continue;
                    }
                    let Some((end, next)) = here_document_end(text, i, &document, rules.embedded)
                    else {
                        endless.insert(document);
                        continue;
                    };
                    // Its text is code, but no quote in it goes on behind it.
                    if rules.depth < 4 {
                        let inner = Rules {
                            embedded: true,
                            depth: rules.depth + 1,
                            ..rules
                        };
                        let found = script(&text[i..end], inner).into_iter();
                        spans.extend(found.map(|span| i + span.start..i + span.end));
                    }
                    i = next;
                }
                Some(i)
            }
            Some(_) => Some(i + 1),
        };
        i = match next {
            Some(next) => next,
            // The string or its `$(` never ends: read it again without looking for code in it.
            None => {
                let Some(string) = open.pop() else {
                    return spans;
                };
                read_again += i - string.quote;
                if read_again > 8 * bytes.len() + (1 << 20) {
                    let rules = Rules {
                        nested: false,
                        ..rules
                    };
                    return script(text, rules);
                }
                refused.insert(string.quote);
                spans.truncate(string.spans);
                documents.clear();
                string.quote
            }
        };
    }
}

/// The end of the text of a double-quoted string from `i` on: behind its closing quote, or
/// with `true` behind a `$(`.
fn string_part(text: &str, mut i: usize) -> Option<(usize, bool)> {
    let bytes = text.as_bytes();
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i = skip_escape(text, i),
            b'"' => return Some((i + 1, false)),
            b'$' if bytes[i + 1..].starts_with(b"(") && bytes.get(i + 2) != Some(&b'(') => {
                return Some((i + 2, true));
            }
            _ => i += 1,
        }
    }
    None
}

/// The end of `((...))` at `i`, where `<<` shifts.
fn arithmetic_end(bytes: &[u8], i: usize) -> Option<usize> {
    if bytes.get(i + 1) != Some(&b'(') {
        return None;
    }
    let mut depth = 0usize;
    for (at, byte) in bytes.iter().enumerate().skip(i).take(256) {
        match byte {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return (bytes[at - 1] == b')').then_some(at + 1);
                }
            }
            b'\n' => return None,
            _ => {}
        }
    }
    None
}

/// Reads `<<WORD`, `<<-WORD` or `<<'WORD'` at `i`: where the command goes on, and the word that
/// ends the text, with whether tabs may precede it.
fn here_document(text: &str, i: usize) -> (usize, Option<(String, bool)>) {
    let bytes = text.as_bytes();
    let mut at = i + 2;
    if bytes.get(at) == Some(&b'<') {
        return (at + 1, None);
    }
    let tabs = bytes.get(at) == Some(&b'-');
    at += usize::from(tabs);
    while matches!(bytes.get(at), Some(b' ' | b'\t')) {
        at += 1;
    }
    let mut word = String::new();
    while let Some(c) = text[at..].chars().next() {
        match c {
            '\'' | '"' => {
                let line = text[at + 1..].split('\n').next().unwrap_or_default();
                let Some(length) = line.find(c) else {
                    return (i + 2, None);
                };
                word.push_str(&line[..length]);
                at += length + 2;
            }
            '\\' => at += 1,
            _ if c.is_whitespace() || ";&|<>()`".contains(c) => break,
            _ => {
                word.push(c);
                at += c.len_utf8();
            }
        }
    }
    // As in `cout << 1` or `x << y;`, this may be no here-document; then no line ends it.
    (at, (!word.is_empty()).then_some((word, tabs)))
}

/// Where the text of a here-document that starts at `i` ends, and where the line after the one
/// with its word starts.
fn here_document_end(
    text: &str,
    i: usize,
    (word, tabs): &(String, bool),
    embedded: bool,
) -> Option<(usize, usize)> {
    let mut at = i;
    for full in text[i..].split_inclusive('\n') {
        let line = full.trim_end_matches(['\n', '\r']);
        let line = match (embedded, tabs) {
            // The block of YAML around it is indented.
            (true, _) => line.trim_start_matches([' ', '\t']),
            (false, true) => line.trim_start_matches('\t'),
            (false, false) => line,
        };
        if line == word {
            return Some((at, at + full.len()));
        }
        at += full.len();
    }
    None
}

/// The word around `i`, back to a space, and at most 64 bytes of it.
fn word_before(text: &str, i: usize) -> &str {
    let mut from = i.saturating_sub(64);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    let before = &text[from..i];
    before.rsplit(char::is_whitespace).next().unwrap_or(before)
}

/// Whether the quote at `i` is an apostrophe, as in `don't` or `user's`, and not the start of a
/// string, as in `-d'x'` or Python's `r'x'`.
fn is_apostrophe(text: &str, i: usize) -> bool {
    let word = word_before(text, i).trim_start_matches(['(', '[', '"', '*', '_', '>']);
    let prefix = ["b", "r", "f", "u", "br", "rb", "fr", "rf"];
    text[i + 1..].starts_with(char::is_alphabetic)
        && !word.is_empty()
        && word.chars().all(char::is_alphabetic)
        && !prefix.contains(&word.to_ascii_lowercase().as_str())
}

/// Comments and strings of YAML. The text of a `|` or `>` block is read as a script.
pub(super) fn yaml(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'#' if i == 0 || matches!(bytes[i - 1], b' ' | b'\t' | b'\n' | b'\r') => {
                let end = scan_line_comment(bytes, i + 1);
                spans.push(i..end);
                i = end;
            }
            b'|' | b'>' => {
                let Some(block) = yaml_block(text, i) else {
                    i += 1;
                    continue;
                };
                let rules = Rules {
                    embedded: true,
                    nested: true,
                    depth: 0,
                };
                if let Some(at) = text[i..block.start].find('#') {
                    spans.push(i + at..scan_line_comment(bytes, i + at));
                }
                let found = script(&text[block.clone()], rules).into_iter();
                spans.extend(found.map(|span| block.start + span.start..block.start + span.end));
                i = block.end;
            }
            quote @ (b'"' | b'\'') => {
                if let Some(end) = yaml_string_end(text, i, quote) {
                    spans.push(i..end);
                    i = end;
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    spans
}

/// The lines of the block whose `|` or `>` is at `i`.
fn yaml_block(text: &str, i: usize) -> Option<Range<usize>> {
    let value = text[..i].trim_end_matches([' ', '\t']);
    let last = word_before(value, value.len());
    let holds_block = value.len() < i
        && (last.ends_with(':')
            || matches!(last, "-" | "?" | "---")
            || last.starts_with(['!', '&']));
    let sign = |c: char| matches!(c, '+' | '-') || c.is_ascii_digit();
    let spaced = text[i + 1..].trim_start_matches(sign);
    let rest = spaced.trim_start_matches([' ', '\t']);
    let comment = rest.starts_with('#') && rest.len() < spaced.len();
    if !holds_block || !(comment || rest.is_empty() || rest.starts_with(['\n', '\r'])) {
        return None;
    }
    // The block is indented more than the key or the list that holds it.
    let line = &value[value.rfind('\n').map_or(0, |at| at + 1)..];
    let mut item = line.trim_start_matches(' ');
    while let Some(inner) = item.strip_prefix("- ") {
        item = inner.trim_start_matches(' ');
    }
    let parent = line.len() - item.len();
    let start = text[i..].find('\n').map_or(text.len(), |at| i + at + 1);
    let mut end = start;
    for full in text[start..].split_inclusive('\n') {
        let row = full.trim_end();
        let indent = row.len() - row.trim_start_matches(' ').len();
        if !row.is_empty() && indent <= parent && line != "---" {
            break;
        }
        end += full.len();
    }
    Some(start..end)
}

/// The end of the YAML string whose quote is at `i`. `None` for an apostrophe in plain text. A
/// quoted value stands alone and may go over several lines; elsewhere, as in a command on the
/// line of its key, a string ends on its line.
fn yaml_string_end(text: &str, i: usize, quote: u8) -> Option<usize> {
    let rules = if quote == b'"' {
        Quote::LINES
    } else {
        Quote::DOUBLED
    };
    let before = text[..i].trim_end_matches([' ', '\t']);
    let word = word_before(before, before.len());
    let starts = before.is_empty()
        || before.ends_with(['\n', '[', '{', ',', ':'])
        || matches!(word, "-" | "?")
        || word.starts_with(['!', '&']);
    let alone = |end: &usize| {
        let after = text[*end..].trim_start_matches([' ', '\t']);
        after.is_empty() || after.starts_with(['\n', '\r', ':', ',', ']', '}', '#'])
    };
    if let Some(end) = starts
        .then(|| rules.end(text, i, quote))
        .flatten()
        .filter(alone)
    {
        return Some(end);
    }
    // `users' x` or `5" x`, but `-d'x'` and `a='x'` in a command.
    let word = word_before(text, i);
    let in_word = word.ends_with(|c: char| c.is_alphanumeric() || c == '_');
    let plain = !word.starts_with('-') && !word.contains(['=', '$', '/']);
    if in_word && plain {
        return None;
    }
    let line = Quote {
        multiline: false,
        ..rules
    };
    line.end(text, i, quote)
}
