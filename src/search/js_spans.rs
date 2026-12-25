//! Comments and literals of JavaScript and TypeScript, for `replace --code-only`.

use super::{quoted, scan_block_comment, scan_line_comment, skip_escape, Quote};
use std::{collections::HashSet, ops::Range};

/// What the innermost open bracket or tag belongs to.
enum Open {
    /// `${` of a template literal, with the number of `{` open inside it.
    Template(usize),
    /// `{` of JSX, the same way.
    Braces(usize),
    /// An opening tag before its `>`.
    Tag,
    /// The text of an element.
    Text,
}

/// A JSX element that is not closed yet, and what to go back to if it never is.
struct Element {
    at: usize,
    name: Range<usize>,
    spans: usize,
    open: usize,
    parens: usize,
    code_end: usize,
}

/// The `(` that are open, and the last `)` that closed one.
#[derive(Default)]
struct Parens {
    /// Whether each belongs to an `if`, a `while` or a `for`.
    open: Vec<bool>,
    /// The end of the last `if (...)`, behind which a statement starts.
    condition: usize,
}

/// The bytes read in vain. Without a limit an odd text would take quadratic time.
struct Again {
    bytes: usize,
    limit: usize,
}

impl Again {
    fn used_up(&self) -> bool {
        self.bytes > self.limit
    }
}

/// Sorted, non-overlapping spans of the comments, strings, templates and regular expressions.
/// The text of JSX elements is not one of them, but an apostrophe, `//` or `/` in it starts
/// nothing. `<` may also be a type parameter or a comparison: a start that has no matching
/// closing tag is taken back.
pub(super) fn spans(text: &str, jsx: bool) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    let mut elements: Vec<Element> = Vec::new();
    let mut parens = Parens::default();
    let mut refused = HashSet::new();
    let mut again = Again {
        bytes: 0,
        limit: 8 * bytes.len() + (1 << 20),
    };
    // The end of the last code before `i` that is not a space or a comment.
    let mut code_end = 0;
    let mut i = 0;
    loop {
        let next = match open.last() {
            _ if i >= bytes.len() && elements.is_empty() => return spans,
            _ if i >= bytes.len() => None,
            Some(Open::Tag) => tag_part(text, i, &mut spans, &mut open, &mut elements, &mut again),
            Some(Open::Text) => text_part(text, i, &spans, &mut open, &mut elements, &refused),
            _ => {
                let element = bytes[i] == b'<'
                    && jsx
                    && !refused.contains(&i)
                    && starts_expression(&text[..code_end])
                    && !is_type_parameter(text, i + 1);
                let tag = element
                    .then(|| start_tag(text, i, code_end, &spans, &mut open, &mut elements))
                    .flatten();
                if let (Some(_), Some(element)) = (tag, elements.last_mut()) {
                    element.parens = parens.open.len();
                }
                let end = tag.unwrap_or_else(|| {
                    let spans = &mut spans;
                    code_part(text, i, code_end, spans, &mut open, &mut parens, &mut again)
                });
                if matches!(bytes[i..], [b'/', b'/' | b'*', ..]) || bytes[i].is_ascii_whitespace() {
                    i = end;
                    continue;
                }
                Some(end)
            }
        };
        if let Some(end) = next {
            i = end;
            code_end = end;
        } else {
            let Some(element) = elements.pop() else {
                return spans;
            };
            // With too many wrong starts, the file is read without JSX.
            again.bytes += i - element.at;
            if again.used_up() {
                return self::spans(text, false);
            }
            refused.insert(element.at);
            spans.truncate(element.spans);
            open.truncate(element.open);
            parens.open.truncate(element.parens);
            code_end = element.code_end;
            i = element.at;
        }
    }
}

/// Reads one piece of plain code at `i` and returns where the next one starts.
fn code_part(
    text: &str,
    i: usize,
    code_end: usize,
    spans: &mut Vec<Range<usize>>,
    open: &mut Vec<Open>,
    parens: &mut Parens,
    again: &mut Again,
) -> usize {
    let bytes = text.as_bytes();
    match bytes[i] {
        b'(' => {
            let word = last_word(&text[..code_end]);
            parens
                .open
                .push(matches!(word, "if" | "while" | "for" | "with"));
            i + 1
        }
        b')' => {
            if parens.open.pop() == Some(true) {
                parens.condition = i + 1;
            }
            i + 1
        }
        b'/' => {
            let end = match bytes.get(i + 1) {
                Some(b'/') => Some(scan_line_comment(bytes, i + 2)),
                Some(b'*') => Some(scan_block_comment(bytes, i, false)),
                _ => regex_end(
                    text,
                    code_end,
                    i,
                    code_end > 0 && parens.condition == code_end,
                    again,
                ),
            };
            let Some(end) = end else {
                return i + 1;
            };
            spans.push(i..end);
            end
        }
        quote @ (b'"' | b'\'') => quoted(text, spans, i, i, quote, Quote::LINE),
        b'`' => template_part(text, i, i + 1, spans, open),
        b'{' => {
            if let Some(Open::Template(depth) | Open::Braces(depth)) = open.last_mut() {
                *depth += 1;
            }
            i + 1
        }
        b'}' => match open.last_mut() {
            Some(Open::Template(0)) => {
                open.pop();
                template_part(text, i + 1, i + 1, spans, open)
            }
            Some(Open::Braces(0)) => {
                open.pop();
                i + 1
            }
            Some(Open::Template(depth) | Open::Braces(depth)) => {
                *depth -= 1;
                i + 1
            }
            _ => i + 1,
        },
        _ => i + 1,
    }
}

fn template_part(
    text: &str,
    span_start: usize,
    scan_from: usize,
    spans: &mut Vec<Range<usize>>,
    open: &mut Vec<Open>,
) -> usize {
    let bytes = text.as_bytes();
    let mut i = scan_from;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i = skip_escape(text, i),
            b'`' => {
                spans.push(span_start..i + 1);
                return i + 1;
            }
            b'$' if bytes.get(i + 1) == Some(&b'{') => {
                if i > span_start {
                    spans.push(span_start..i);
                }
                open.push(Open::Template(0));
                return i + 2;
            }
            _ => i += 1,
        }
    }
    if bytes.len() > span_start {
        spans.push(span_start..bytes.len());
    }
    bytes.len()
}

/// The name or keyword that `before` ends with; empty for `.name`, which is no keyword.
fn last_word(before: &str) -> &str {
    let part = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let word = &before[before.trim_end_matches(part).len()..];
    let rest = &before[..before.len() - word.len()];
    if rest.ends_with('.') && !rest.ends_with("...") {
        return "";
    }
    word
}

/// Whether an expression can start after `before`, where a value would need an operator first.
/// There `/` starts a regular expression and `<` an element.
fn starts_expression(before: &str) -> bool {
    if let Some(value) = before.strip_suffix('!') {
        // `x!` in TypeScript is a value.
        let ends_value = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | ')' | ']');
        return !value.ends_with(ends_value) || is_keyword(last_word(value));
    }
    before.is_empty()
        || before.ends_with([
            '=', '(', '[', '{', ',', ':', ';', '?', '&', '|', '^', '~', '%', '*',
        ])
        || before.ends_with("=>")
        || (before.ends_with(['+', '-']) && !before.ends_with("++") && !before.ends_with("--"))
        || is_keyword(last_word(before))
}

fn is_keyword(word: &str) -> bool {
    matches!(
        word,
        "return"
            | "case"
            | "default"
            | "do"
            | "else"
            | "throw"
            | "yield"
            | "await"
            | "typeof"
            | "void"
            | "delete"
            | "in"
            | "of"
    )
}

/// The end of the regular expression at `i`; `None` for a division. `statement`: the code
/// before is an `if (...)`.
fn regex_end(
    text: &str,
    code_end: usize,
    i: usize,
    statement: bool,
    again: &mut Again,
) -> Option<usize> {
    let before = &text[..code_end];
    // `a > /x/` has a space, `</a>` and `<a>/` have none.
    let compared = before.ends_with(['<', '>']) && code_end < i;
    // Nothing divides a block or an object.
    let starts = statement || compared || before.ends_with('}') || starts_expression(before);
    if !starts || again.used_up() {
        return None;
    }
    let bytes = text.as_bytes();
    let mut class = false;
    let mut escaped = false;
    let mut read = 0;
    for (offset, &ch) in bytes[i + 1..].iter().enumerate() {
        read = offset;
        match ch {
            b'\n' | b'\r' => break,
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'[' => class = true,
            b']' => class = false,
            b'/' if !class => {
                let mut end = i + offset + 2;
                while bytes.get(end).is_some_and(u8::is_ascii_alphabetic) {
                    end += 1;
                }
                return Some(end);
            }
            _ => {}
        }
    }
    again.bytes += read;
    None
}

fn skip_spaces(bytes: &[u8], mut i: usize) -> usize {
    while bytes.get(i).is_some_and(u8::is_ascii_whitespace) {
        i += 1;
    }
    i
}

/// The end of a tag name such as `li`, `Menu.Item` or `svg:path`; `i` if there is none.
fn name_end(bytes: &[u8], i: usize) -> usize {
    let starts = |b: &u8| b.is_ascii_alphabetic() || matches!(b, b'_' | b'$') || !b.is_ascii();
    if !bytes.get(i).is_some_and(starts) {
        return i;
    }
    let inner = |b: &u8| starts(b) || b.is_ascii_digit() || matches!(b, b'.' | b':' | b'-');
    i + bytes[i..].iter().take_while(|b| inner(b)).count()
}

/// `<T,>`, `<T = X>`, `<T extends X>` and `<const T>` start a generic function, not an element.
fn is_type_parameter(text: &str, i: usize) -> bool {
    let bytes = text.as_bytes();
    let end = name_end(bytes, i);
    let after = skip_spaces(bytes, end);
    let word = &text[after..name_end(bytes, after)];
    end > i && (matches!(bytes.get(after), Some(b',' | b'=')) || &text[i..end] == "const")
        || (word == "extends" && bytes.get(after + word.len()) != Some(&b'='))
}

/// Opens the element whose `<` is at `i`, and returns where its attributes or its text start.
fn start_tag(
    text: &str,
    i: usize,
    code_end: usize,
    spans: &[Range<usize>],
    open: &mut Vec<Open>,
    elements: &mut Vec<Element>,
) -> Option<usize> {
    let bytes = text.as_bytes();
    let end = name_end(bytes, i + 1);
    let fragment = bytes.get(i + 1) == Some(&b'>');
    if end == i + 1 && !fragment {
        return None;
    }
    elements.push(Element {
        at: i,
        name: i + 1..end,
        spans: spans.len(),
        open: open.len(),
        parens: 0,
        code_end,
    });
    open.push(if fragment { Open::Text } else { Open::Tag });
    Some(if fragment { i + 2 } else { end })
}

/// Reads one piece of an opening tag. `None`: this is no tag.
fn tag_part(
    text: &str,
    i: usize,
    spans: &mut Vec<Range<usize>>,
    open: &mut Vec<Open>,
    elements: &mut Vec<Element>,
    again: &mut Again,
) -> Option<usize> {
    let bytes = text.as_bytes();
    match bytes[i] {
        b'>' => {
            open.pop();
            open.push(Open::Text);
        }
        b'/' if bytes.get(i + 1) == Some(&b'>') => {
            open.pop();
            elements.pop();
            return Some(i + 2);
        }
        b'/' => {
            let end = match bytes.get(i + 1)? {
                b'/' => scan_line_comment(bytes, i + 2),
                b'*' => scan_block_comment(bytes, i, false),
                _ => return None,
            };
            spans.push(i..end);
            return Some(end);
        }
        // An attribute value has no escapes and may go over several lines.
        b'"' | b'\'' => {
            let end = value_end(bytes, i)?;
            spans.push(i..end);
            return Some(end);
        }
        b'{' => open.push(Open::Braces(0)),
        // Type arguments: `<Select<Option> value={x} />`.
        b'<' => {
            let (end, closed) = type_arguments(bytes, i, spans);
            if !closed {
                again.bytes += end - i;
                return None;
            }
            return Some(end);
        }
        b';' | b'(' | b')' | b',' | b'`' | b'}' => return None,
        _ => {}
    }
    Some(i + 1)
}

/// The end of the attribute value whose quote is at `i`.
fn value_end(bytes: &[u8], i: usize) -> Option<usize> {
    let close = bytes[i + 1..].iter().position(|b| *b == bytes[i])?;
    Some(i + close + 2)
}

/// Where the type arguments that start with the `<` at `i` end, or `false` and where they turn
/// out to be none.
fn type_arguments(bytes: &[u8], i: usize, spans: &mut Vec<Range<usize>>) -> (usize, bool) {
    let mut depth = 0usize;
    let mut braces = 0usize;
    let mut j = i;
    while j < bytes.len() {
        match bytes[j] {
            b'<' => depth += 1,
            b'>' if bytes[j - 1] != b'=' => depth -= 1,
            b'"' | b'\'' => {
                let Some(end) = value_end(bytes, j) else {
                    return (bytes.len(), false);
                };
                spans.push(j..end);
                j = end;
                continue;
            }
            b'{' => braces += 1,
            b'}' if braces == 0 => return (j, false),
            b'}' => braces -= 1,
            // `;` also separates the fields of `<Table<{ a: string; b: number }>>`.
            b';' if braces == 0 => return (j, false),
            _ => {}
        }
        j += 1;
        if depth == 0 {
            return (j, true);
        }
    }
    (j, false)
}

/// Reads one piece of the text of an element. `None`: this is no such text.
fn text_part(
    text: &str,
    i: usize,
    spans: &[Range<usize>],
    open: &mut Vec<Open>,
    elements: &mut Vec<Element>,
    refused: &HashSet<usize>,
) -> Option<usize> {
    let bytes = text.as_bytes();
    match bytes[i] {
        b'<' if bytes.get(i + 1) == Some(&b'/') => {
            let start = skip_spaces(bytes, i + 2);
            let end = name_end(bytes, start);
            let close = skip_spaces(bytes, end);
            let name = elements.last()?.name.clone();
            if bytes.get(close) != Some(&b'>') || text[start..end] != text[name] {
                return None;
            }
            open.pop();
            elements.pop();
            Some(close + 1)
        }
        b'<' if !refused.contains(&i) => start_tag(text, i, i, spans, open, elements),
        b'{' => {
            open.push(Open::Braces(0));
            Some(i + 1)
        }
        // JSX needs `{'>'}` and `{'}'}` for these.
        b'<' | b'>' | b'}' => None,
        _ => Some(i + 1),
    }
}

#[cfg(test)]
mod tests {
    use super::spans;

    /// `text` with each `foo` outside the spans written as `bar`.
    fn renamed(text: &str, jsx: bool) -> String {
        let mut out = String::new();
        let mut at = 0;
        for span in spans(text, jsx) {
            assert!(at <= span.start && span.start < span.end, "{text}");
            out += &text[at..span.start].replace("foo", "bar");
            out += &text[span.clone()];
            at = span.end;
        }
        out + &text[at..].replace("foo", "bar")
    }

    #[test]
    fn jsx_text_and_tags_hide_no_code() {
        for (text, expected) in [
            (
                "const x = <ul><li>{a}</li><li>{foo}</li></ul>; f(foo, 'foo');",
                "const x = <ul><li>{a}</li><li>{bar}</li></ul>; f(bar, 'foo');",
            ),
            (
                "return <p>Don't {foo} won't {foo} http://a/ {foo}</p>; // foo\nfoo",
                "return <p>Don't {bar} won't {bar} http://a/ {bar}</p>; // foo\nbar",
            ),
            (
                "return (\n  // it's\n  <A b=\"foo\n 'foo\" c={foo > 1 ? 'foo' : `foo${foo}`} d />\n);\nfoo",
                "return (\n  // it's\n  <A b=\"foo\n 'foo\" c={bar > 1 ? 'foo' : `foo${bar}`} d />\n);\nbar",
            ),
            (
                "a && <><Fade in /><B.C x-y:z='foo'>it's</B.C>{/* foo */}{foo}</>; 'foo'; foo",
                "a && <><Fade in /><B.C x-y:z='foo'>it's</B.C>{/* foo */}{bar}</>; 'foo'; bar",
            ),
            (
                "l.map((x) => <Li<\"foo\"> k={x.foo}>{{ a: { foo } }.a} it's</Li>); 'foo'",
                "l.map((x) => <Li<\"foo\"> k={x.bar}>{{ a: { bar } }.a} it's</Li>); 'foo'",
            ),
            (
                "const s = c ? <b>{`foo ${<i>it's {foo}</i>} foo`}</b> : /foo'/; foo",
                "const s = c ? <b>{`foo ${<i>it's {bar}</i>} foo`}</b> : /foo'/; bar",
            ),
        ] {
            assert_eq!(renamed(text, true), expected);
        }
    }

    #[test]
    fn other_uses_of_an_angle_bracket_are_no_element() {
        for (text, expected) in [
            (
                "type F = <T>(x: T) => T; const a = 'foo'; // foo\nfoo",
                "type F = <T>(x: T) => T; const a = 'foo'; // foo\nbar",
            ),
            (
                "const f = <T,>(x: T) => 'foo', g = <T extends foo>(x: T) => <b>it's {foo}</b>;",
                "const f = <T,>(x: T) => 'foo', g = <T extends bar>(x: T) => <b>it's {bar}</b>;",
            ),
            (
                "if (a < b / c && d > e / foo) { m = new Map<string, 'foo'>(); } return <a>'foo'",
                "if (a < b / c && d > e / bar) { m = new Map<string, 'foo'>(); } return <a>'foo'",
            ),
            ("x = <a><b><c><d>'foo' foo", "x = <a><b><c><d>'foo' bar"),
            (
                "y = a > /foo'/.x; if (/`/.test(b)) /foo'/.test(foo); else /foo`/.x(foo); a[0]! / 2; // foo",
                "y = a > /foo'/.x; if (/`/.test(b)) /foo'/.test(bar); else /foo`/.x(bar); a[0]! / 2; // foo",
            ),
            (
                "f(a) / foo / 2; x.in / foo / 2; if (a) {} /foo'/.test(foo); !/foo'/.test(b) && !(c) / foo / 1",
                "f(a) / bar / 2; x.in / bar / 2; if (a) {} /foo'/.test(bar); !/foo'/.test(b) && !(c) / bar / 1",
            ),
            (
                "x = <Table<{ id: 'foo'; n: foo }>>it's {foo}</Table>; 'foo'",
                "x = <Table<{ id: 'foo'; n: bar }>>it's {bar}</Table>; 'foo'",
            ),
            (
                "s.replace(/>/g, 'foo').replace(/'/, foo); y => /foo'/.test(foo); (/</); 'foo'",
                "s.replace(/>/g, 'foo').replace(/'/, bar); y => /foo'/.test(bar); (/</); 'foo'",
            ),
        ] {
            assert_eq!(renamed(text, true), expected);
        }
        // A type assertion, which only exists where there is no JSX.
        let text = "const a = <foo>b; const c = 'foo'; const d = <foo>e; f(</foo>/)";
        assert_eq!(
            renamed(text, false),
            "const a = <bar>b; const c = 'foo'; const d = <bar>e; f(</bar>/)"
        );
    }

    #[test]
    fn many_wrong_starts_stay_fast() {
        let text = "x = <a>".repeat(20_000) + "'foo' foo";
        let started = std::time::Instant::now();
        assert!(renamed(&text, true).ends_with("'foo' bar"));
        assert!(started.elapsed().as_secs() < 20);
    }
}
