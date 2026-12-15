use super::*;

pub(super) const SCRIPTS: [&str; 10] = [
    "ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs", "vue", "svelte",
];
/// Scripts that can hold JSX.
const JSX: [&str; 5] = ["tsx", "jsx", "js", "mjs", "cjs"];
/// Markup around scripts.
pub(super) const MARKUP: [&str; 2] = ["vue", "svelte"];
pub(super) const PYTHON: [&str; 2] = ["py", "pyi"];
pub(super) const MARKDOWN: [&str; 2] = ["md", "markdown"];
/// JS words that are never names and that a value follows.
const RESERVED: [&str; 10] = [
    "return",
    "typeof",
    "case",
    "delete",
    "throw",
    "new",
    "else",
    "do",
    "in",
    "instanceof",
];
/// Words that join two parts of a declaration, so it goes on before and after them.
const JOINING: [&str; 8] = [
    "as",
    "satisfies",
    "else",
    "extends",
    "implements",
    "instanceof",
    "in",
    "where",
];
/// Words that something has to follow.
const LEADING: [&str; 13] = [
    "return", "typeof", "keyof", "new", "await", "yield", "case", "delete", "throw", "do", "of",
    "readonly", "infer",
];

pub(super) fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"_$".contains(&byte) || !byte.is_ascii()
}

/// The word that `code` ends with, or nothing.
fn last_word(code: &[u8]) -> &[u8] {
    let length = code.iter().rev().take_while(|b| is_word(**b)).count();
    &code[code.len() - length..]
}

/// Whether `code` (without trailing spaces) ends with one of the words that join parts of a
/// declaration or that something has to follow.
fn ends_with_joining_word(code: &[u8]) -> bool {
    let last = last_word(code);
    JOINING
        .iter()
        .chain(&LEADING)
        .any(|word| word.as_bytes() == last)
}

/// Whether a value has to come next, so that `/` starts a regular expression and `<` starts
/// JSX. After `)` and `}` it could be either; there they count as operators.
fn expects_value(code: &[u8]) -> bool {
    let code = code.trim_ascii_end();
    match code {
        [] => true,
        // `x!` is a TypeScript assertion, `!x` a negation.
        [.., before, b'!'] => !is_word(*before) && !b")]".contains(before),
        [.., last] if is_word(*last) => ends_with_joining_word(code),
        [.., last] => code.ends_with(b"=>") || b"(,=:[!&|?{;".contains(last),
    }
}

/// Whether a declaration whose line ends like `code` goes on in the next line.
fn awaits_more(code: &[u8], comma_ends: bool) -> bool {
    let code = code.trim_ascii_end();
    match code {
        [] => true,
        [.., b','] => !comma_ends,
        [.., last] if is_word(*last) => ends_with_joining_word(code),
        [.., last] => {
            code.ends_with(b"=>") || code.ends_with(b"->") || b"+-*/%^&|=<?:.".contains(last)
        }
    }
}

/// Whether a line that starts like `rest` continues the declaration above it. After a JS/TS
/// `=`, brackets and template literals do, too (there is no semicolon in between).
fn continues(rest: &[u8], assigned: bool) -> bool {
    let word = &rest[..rest.iter().take_while(|b| is_word(**b)).count()];
    if !word.is_empty() {
        return JOINING.iter().any(|joining| joining.as_bytes() == word);
    }
    match rest[0] {
        b';' => rest.trim_ascii_end() == b";",
        b'!' => rest.starts_with(b"!="),
        b'<' => !rest.starts_with(b"</"),
        b'(' | b'[' | b'`' => assigned,
        first => b"|&.?:={,>+-*/%^".contains(&first),
    }
}

/// Length of the regular expression that starts here, if this line ends it.
fn regex_length(rest: &[u8]) -> Option<usize> {
    // In a class such as `[/]`, a slash does not end it.
    let mut class = false;
    let mut at = 1;
    while let Some(&byte) = rest.get(at) {
        match byte {
            b'\\' => at += 1,
            b'[' => class = true,
            b']' => class = false,
            b'/' if !class => return Some(at + 1),
            _ => {}
        }
        at += 1;
    }
    None
}

/// Length of the Rust character literal that starts here, or 1 for the `'` of a lifetime.
fn rust_char(rest: &str) -> usize {
    let mut chars = rest[1..].chars();
    match chars.next() {
        Some('\\') => rest
            .get(3..)
            .and_then(|text| text.find('\''))
            .map_or(1, |end| end + 4),
        Some(c) if chars.next() == Some('\'') => c.len_utf8() + 2,
        _ => 1,
    }
}

/// How many `#` follow the first byte, as around a Rust raw string.
fn hashes(rest: &[u8]) -> usize {
    rest.iter().skip(1).take_while(|b| **b == b'#').count()
}

/// Whether `<` starts the type parameters of an arrow function in a JSX file, where they
/// have to look like `<T,` or `<T extends U`.
fn type_parameters(rest: &[u8]) -> bool {
    let after = &rest[1..];
    let name = after.iter().take_while(|b| is_word(**b)).count();
    name > 0 && (after[name..].starts_with(b",") || after[name..].starts_with(b" extends "))
}

/// How a string goes on after the end of a line.
#[derive(Clone, Copy, PartialEq)]
enum Wraps {
    Never,
    /// After a `\` at the end of the line.
    Escaped,
    Always,
}

/// What ends a string, and how.
#[derive(Clone, Copy)]
struct Quoted {
    quote: u8,
    /// How many quotes end it, and how many `#` follow them (around a Rust raw string).
    quotes: usize,
    hashes: usize,
    /// Whether a `\` makes the next character part of the string.
    escapes: bool,
    wraps: Wraps,
}

impl Quoted {
    fn ends(&self, rest: &[u8]) -> bool {
        let length = self.quotes + self.hashes;
        rest.get(..self.quotes)
            .is_some_and(|quotes| quotes.iter().all(|b| *b == self.quote))
            && rest
                .get(self.quotes..length)
                .is_some_and(|hashes| hashes.iter().all(|b| *b == b'#'))
    }

    /// Where the string ends, if this line ends it. `at` is inside the string. Otherwise,
    /// whether it goes on in the next line.
    fn end(&self, bytes: &[u8], mut at: usize) -> std::result::Result<usize, bool> {
        while at < bytes.len() {
            if self.escapes && bytes[at] == b'\\' {
                at += 2;
            } else if self.ends(&bytes[at..]) {
                return Ok(at + self.quotes + self.hashes);
            } else {
                at += 1;
            }
        }
        // Past the end, the last `\` escaped the line break.
        Err(match self.wraps {
            Wraps::Never => false,
            Wraps::Escaped => at > bytes.len(),
            Wraps::Always => true,
        })
    }
}

/// What a line starts in. A template literal, a string or a comment is text.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Place {
    Code,
    /// Also after a `\` at the end of a Python line.
    Brackets,
    Text,
    /// Any of them. It counts as code.
    Unsure,
}

/// A scan that tells code from strings and comments, line by line. Every byte is read a
/// limited number of times.
#[derive(Default)]
pub(super) struct Scan<'a> {
    extension: &'a str,
    rust: bool,
    script: bool,
    python: bool,
    /// Whether `//` after a `:` can be a URL in the text of a JSX element.
    urls: bool,
    /// Unclosed `(`, `[` and `{`, with "`" for a template literal and `$` for its `${`.
    pub(super) open: Vec<u8>,
    /// Unclosed block comments; only Rust nests them.
    comments: usize,
    /// The unclosed string that goes on in the next line.
    string: Option<Quoted>,
    /// Whether the last line of Python code ended with a `\`.
    continued: bool,
    /// The code so far, without comments and the inside of strings.
    code: Vec<u8>,
    /// Quotes, and `/` for regular expressions, that nothing closes in this line.
    unclosed: Vec<u8>,
}

impl<'a> Scan<'a> {
    pub(super) fn new(extension: &'a str) -> Self {
        Self {
            extension,
            rust: extension == "rs",
            script: SCRIPTS.contains(&extension),
            python: PYTHON.contains(&extension),
            ..Default::default()
        }
    }

    pub(super) fn place(&self) -> Place {
        if self.comments > 0 || self.string.is_some() || self.open.last() == Some(&b'`') {
            Place::Text
        } else if self.open.is_empty() && !self.continued {
            Place::Code
        } else {
            Place::Brackets
        }
    }

    /// Where the scan of a new line starts, after a string that ends in it. `None` if a
    /// string neither ends in this line nor can go on after it.
    pub(super) fn begin(&mut self, bytes: &[u8]) -> Option<usize> {
        self.unclosed.clear();
        self.continued = false;
        let Some(string) = self.string else {
            return Some(0);
        };
        match string.end(bytes, 0) {
            Ok(end) => {
                self.string = None;
                Some(end)
            }
            Err(goes_on) => goes_on.then_some(bytes.len()),
        }
    }

    /// One space in `code`, however many there are.
    pub(super) fn space(&mut self) {
        if self.code.last() != Some(&b' ') {
            self.code.push(b' ');
        }
    }

    /// The next code of this line, from `at` on, after spaces, comments and the text of
    /// template literals.
    pub(super) fn next_code(&mut self, bytes: &[u8], mut at: usize) -> Option<usize> {
        while let Some(&byte) = bytes.get(at) {
            let rest = &bytes[at..];
            if self.comments > 0 {
                if rest.starts_with(b"*/") {
                    self.comments -= 1;
                    at += 2;
                } else if self.rust && rest.starts_with(b"/*") {
                    self.comments += 1;
                    at += 2;
                } else {
                    at += 1;
                }
            } else if self.open.last() == Some(&b'`') {
                at += 1;
                if byte == b'\\' {
                    at += 1;
                } else if byte == b'`' {
                    self.open.pop();
                    self.code.push(b'"');
                } else if rest.starts_with(b"${") {
                    self.open.push(b'$');
                    self.code.push(b'{');
                    at += 1;
                }
            } else if byte.is_ascii_whitespace() {
                self.space();
                at += 1;
            } else if self.python {
                return (byte != b'#').then_some(at);
            } else if rest.starts_with(b"/*") {
                self.comments = 1;
                at += 2;
            } else if rest.starts_with(b"//") && !(self.urls && self.code.last() == Some(&b':')) {
                return None;
            } else {
                return Some(at);
            }
        }
        None
    }

    /// The string that starts at `rest`, with the length of its opening quotes.
    fn opening(&self, rest: &[u8]) -> Option<(Quoted, usize)> {
        let quote = rest[0];
        if !b"\"'`r".contains(&quote) {
            return None;
        }
        let triple = rest.starts_with(&[quote; 3]);
        let one = Quoted {
            quote,
            quotes: 1,
            hashes: 0,
            escapes: true,
            wraps: Wraps::Never,
        };
        let long = Quoted {
            wraps: Wraps::Always,
            ..one
        };
        match (self.extension, quote) {
            ("rs", b'"') => Some((long, 1)),
            ("rs", b'r') if rest.get(hashes(rest) + 1) == Some(&b'"') => {
                let raw = Quoted {
                    quote: b'"',
                    hashes: hashes(rest),
                    escapes: false,
                    ..long
                };
                Some((raw, hashes(rest) + 2))
            }
            ("rs", _) | (_, b'r') => None,
            ("go", b'`') => Some((
                Quoted {
                    escapes: false,
                    ..long
                },
                1,
            )),
            (_, b'`') => None,
            ("java", b'"') | ("py" | "pyi", _) if triple => Some((Quoted { quotes: 3, ..long }, 3)),
            _ if self.script || self.python => Some((
                Quoted {
                    wraps: Wraps::Escaped,
                    ..one
                },
                1,
            )),
            _ => Some((one, 1)),
        }
    }

    /// The length of the string that starts at `rest`, in this line. `None` if there is no
    /// string, or if nothing ends it.
    fn string(&mut self, rest: &[u8]) -> Option<usize> {
        let (string, start) = self.opening(rest)?;
        if self.unclosed.contains(&string.quote) {
            return None;
        }
        match string.end(rest, start) {
            Ok(length) => Some(length),
            Err(true) => {
                self.string = Some(string);
                Some(rest.len())
            }
            Err(false) => {
                self.unclosed.push(string.quote);
                None
            }
        }
    }

    /// The length of the regular expression that starts at `rest`, if this line ends it.
    fn regex(&mut self, rest: &[u8]) -> Option<usize> {
        if self.unclosed.contains(&b'/') {
            return None;
        }
        let length = regex_length(rest);
        if length.is_none() {
            self.unclosed.push(b'/');
        }
        length
    }

    /// Reads the code at `at` and returns its length, or `None` if brackets or quotes do not
    /// fit together. `block_end` has its own version, which allows for JSX.
    pub(super) fn token(&mut self, line: &str, at: usize) -> Option<usize> {
        let rest = &line.as_bytes()[at..];
        let byte = rest[0];
        let mut length = 1;
        match byte {
            b'(' | b'[' | b'{' => self.open.push(byte),
            b'`' if self.script => self.open.push(byte),
            b')' | b']' | b'}' => match (self.open.pop(), byte) {
                (Some(b'('), b')') | (Some(b'['), b']') | (Some(b'{' | b'$'), b'}') => {}
                _ => return None,
            },
            b'\\' if self.python => self.continued = rest.len() == 1,
            b'\'' if self.rust => length = rust_char(&line[at..]),
            b'/' if self.script && value_next(&self.code) == Some(true) => {
                length = self.regex(rest)?;
            }
            _ => match self.string(rest) {
                Some(found) => length = found,
                None if b"\"'`".contains(&byte) => return None,
                None => {}
            },
        }
        self.code.push(if length > 1 { b'"' } else { byte });
        Some(length)
    }

    /// Whether `byte`, the next code, still belongs to the Rust attributes (`#[…]`), or the
    /// decorators or annotations (`@name(…)`), that the code so far consists of.
    fn in_attributes(&self, byte: u8) -> bool {
        let before = self.code.last().copied().unwrap_or(b' ');
        match byte {
            _ if !self.open.is_empty() => true,
            b'#' => self.rust,
            b'[' => self.rust && before == b'#',
            _ if self.rust => false,
            b'@' => true,
            b'(' => is_word(before) || b")@".contains(&before),
            b'.' => is_word(before) || before == b')',
            _ => is_word(byte) && (is_word(before) || b"@.".contains(&before)),
        }
    }
}

/// Whether a value has to come next (`Some(true)`) or cannot come next (`Some(false)`) in
/// JS/TS, where that is certain. It is not after `)` and `}`, for example.
fn value_next(code: &[u8]) -> Option<bool> {
    let mut code = code.trim_ascii_end();
    // `!x` is a negation and `x!` an assertion, so what is before them decides.
    while let [before @ .., b'!'] = code {
        code = before.trim_ascii_end();
    }
    let word = last_word(code);
    match code.last() {
        None => Some(true),
        Some(b'>') if code.ends_with(b"=>") => Some(true),
        Some(last) if b"(,=:[&|?{;".contains(last) => Some(true),
        Some(b']' | b'"') => Some(false),
        _ if word.is_empty() => None,
        _ if RESERVED.iter().any(|reserved| reserved.as_bytes() == word) => {
            // `x.in` and `#in` are names.
            let before = code[..code.len() - word.len()].trim_ascii_end().last();
            (!matches!(before, Some(b'.' | b'#'))).then_some(true)
        }
        _ if ends_with_joining_word(code) || word == b"default" || word == b"void" => None,
        _ => Some(false),
    }
}

/// Whether the `/` at `rest` could be a division or start a regular expression, and the
/// brackets, quotes and comments after it depend on which one it is.
fn unclear_slash(rest: &[u8]) -> bool {
    // So that a huge line is not read again for every `/`.
    const LONGEST: usize = 1000;
    let special = |byte: &u8| b"/()[]{}\"'`".contains(byte);
    let mut class = false;
    let mut groups = 0usize;
    let mut differs = false;
    let mut at = 1;
    while at < LONGEST {
        let Some(byte) = rest.get(at) else {
            return false;
        };
        match byte {
            b'\\' => {
                at += 1;
                differs |= rest.get(at).is_some_and(special);
            }
            b']' if class => class = false,
            _ if class => differs |= special(byte),
            b'[' => class = true,
            // Nobody divides or multiplies a regular expression, so this is a comment.
            b'/' if matches!(rest.get(at + 1), Some(b'/' | b'*')) => return false,
            b'/' => return differs && groups == 0,
            b'(' => groups += 1,
            // Not a valid regular expression.
            b')' if groups == 0 => return false,
            b')' => groups -= 1,
            _ => differs |= special(byte),
        }
        at += 1;
    }
    true
}

/// Whether the `<` at `rest` could start a JSX tag. In a JSX file, type parameters have to
/// look like something else.
fn may_open_tag(rest: &[u8]) -> bool {
    rest.get(1).is_some_and(|b| is_word(*b) || *b == b'>') && !type_parameters(rest)
}

/// The name of a JSX tag at the start of `rest`. It is empty for `<>` and `</>`.
fn tag_name(rest: &[u8]) -> &[u8] {
    let length = rest
        .iter()
        .take_while(|b| is_word(**b) || b".-:".contains(b))
        .count();
    &rest[..length]
}

/// Where the JSX element ends that starts at `at` in line `first`: the line, and the byte
/// after it. `None` if its tags, brackets and quotes do not fit together: then it can be
/// something else, such as type parameters.
pub(super) fn element(
    lines: &[&str],
    first: usize,
    at: usize,
    extension: &str,
) -> Option<(usize, usize)> {
    let mut scan = Scan::new(extension);
    // The names of the open elements. In `scan.open`, `<` is an opening tag, and `>` is what
    // follows it: text, which has no quotes or comments, and other elements.
    let mut names: Vec<&[u8]> = Vec::new();
    for (i, line) in lines.iter().enumerate().skip(first) {
        let bytes = line.as_bytes();
        let mut at = if i == first { at } else { scan.begin(bytes)? };
        loop {
            let next = if scan.open.last() == Some(&b'>') {
                let text = bytes[at..].iter().take_while(|b| !b"<>{}".contains(b));
                Some(at + text.count()).filter(|next| *next < bytes.len())
            } else {
                scan.next_code(bytes, at)
            };
            let Some(next) = next else {
                break;
            };
            at = next;
            let rest = &bytes[at..];
            let inside = scan.open.last().copied();
            let opens = rest[0] == b'<'
                && match inside {
                    None | Some(b'>') => !rest.starts_with(b"</"),
                    Some(b'<') => false,
                    Some(_) => may_open_tag(rest) && value_next(&scan.code)?,
                };
            if opens {
                let name = tag_name(&rest[1..]);
                if name.is_empty() && rest.get(1) != Some(&b'>') {
                    return None;
                }
                names.push(name);
                scan.open.push(b'<');
                at += 1 + name.len();
                continue;
            }
            let mut closes = false;
            at += match (inside, rest[0]) {
                (Some(b'<' | b'>'), b'{') => scan.token(line, at)?,
                (Some(b'>'), b'<') => {
                    let name = tag_name(&rest[2..]);
                    let after = rest[2 + name.len()..].trim_ascii_start();
                    if names.last() != Some(&name) || !after.starts_with(b">") {
                        return None;
                    }
                    closes = true;
                    rest.len() - after.len() + 1
                }
                (Some(b'<'), b'/') if rest.starts_with(b"/>") => {
                    closes = true;
                    2
                }
                (Some(b'<'), b'>') => {
                    scan.open.pop();
                    scan.open.push(b'>');
                    1
                }
                // A quoted value has no escapes and can go on in the next line.
                (Some(b'<'), quote @ (b'"' | b'\'')) => {
                    let value = Quoted {
                        quote,
                        quotes: 1,
                        hashes: 0,
                        escapes: false,
                        wraps: Wraps::Always,
                    };
                    value.end(rest, 1).unwrap_or_else(|_| {
                        scan.string = Some(value);
                        rest.len()
                    })
                }
                (Some(b'<'), byte) if is_word(byte) || b"-:=.".contains(&byte) => 1,
                (None | Some(b'<' | b'>'), _) => return None,
                (_, b'/') if value_next(&scan.code).is_none() && unclear_slash(rest) => {
                    return None;
                }
                _ => scan.token(line, at)?,
            };
            if closes {
                names.pop();
                scan.open.pop();
                // In code, an element is a value.
                scan.code.push(b'"');
                if scan.open.is_empty() {
                    return Some((i, at));
                }
            }
        }
        scan.space();
    }
    None
}

/// What each line starts in, for the languages whose strings and comments are certain.
/// This hides declarations, so it must not guess. It is unsure about every line after the
/// first unclear place (JSX whose end `element` does not find, or a `/` as in
/// `unclear_slash`). If brackets or quotes do not fit together, or one is still open at the
/// end, it is also unsure about all lines before, except those up to the first JSX.
pub(super) fn places(lines: &[&str], extension: &str) -> Vec<Place> {
    let mut scan = Scan::new(extension);
    let known = scan.script || scan.python || ["rs", "go", "java"].contains(&extension);
    if !known || MARKUP.contains(&extension) {
        return vec![Place::Unsure; lines.len()];
    }
    let jsx = JSX.contains(&extension);
    let mut fits = true;
    let mut found = Vec::with_capacity(lines.len());
    // How many lines are certain even if something does not fit together.
    let mut certain = 0;
    // Where an element ends that started in an earlier line.
    let mut skipped: Option<(usize, usize)> = None;
    'lines: for (i, line) in lines.iter().enumerate() {
        let bytes = line.as_bytes();
        let mut at = match skipped {
            Some((last, _)) if i < last => {
                found.push(Place::Text);
                continue;
            }
            Some((_, after)) => {
                found.push(Place::Text);
                skipped = None;
                after
            }
            None => {
                found.push(scan.place());
                match scan.begin(bytes) {
                    Some(start) => start,
                    None => {
                        fits = false;
                        break;
                    }
                }
            }
        };
        while let Some(next) = scan.next_code(bytes, at) {
            let rest = &bytes[next..];
            // Identifiers cannot affect bracket or quote state, except for
            // Rust raw strings (including the r in br#"..."#).
            let plain = |b: u8| is_word(b) && !(scan.rust && b == b'r');
            if plain(rest[0]) {
                let len = 1 + rest[1..].iter().take_while(|&&b| plain(b)).count();
                if scan.script {
                    scan.code.extend_from_slice(&rest[..len]);
                }
                at = next + len;
                continue;
            }
            let value = match rest[0] {
                b'/' if scan.script => value_next(&scan.code),
                b'<' if jsx && may_open_tag(rest) => value_next(&scan.code),
                _ => Some(false),
            };
            if rest[0] == b'<' && value == Some(true) {
                if let Some((last, after)) = element(lines, i, next, extension) {
                    if certain == 0 {
                        certain = i + 1;
                    }
                    scan.code.push(b'"');
                    if last > i {
                        skipped = Some((last, after));
                        break;
                    }
                    at = after;
                    continue;
                }
            }
            let unclear = match rest[0] {
                b'<' => value != Some(false),
                _ => value.is_none() && unclear_slash(rest),
            };
            if unclear {
                certain = found.len();
                fits = false;
                break 'lines;
            }
            let Some(length) = scan.token(line, next) else {
                fits = false;
                break 'lines;
            };
            at = next + length;
        }
        // Only JS/TS needs preceding code here, to disambiguate / and <.
        // A semicolon starts a fresh expression, just like an empty prefix.
        if !scan.script || scan.code.trim_ascii_end().ends_with(b";") {
            scan.code.clear();
        } else {
            scan.space();
        }
    }
    if !fits || scan.place() != Place::Code {
        found.truncate(certain);
        found.resize(lines.len(), Place::Unsure);
    }
    found
}

/// Where the declaration after the Rust attributes or the JS/TS decorators at the start of
/// `text` starts. It is 0 if there are none, if nothing follows them, or if their end is
/// not certain.
pub(super) fn after_attributes(text: &str, extension: &str) -> usize {
    let mark = if extension == "rs" { "#[" } else { "@" };
    if !text.starts_with(mark) {
        return 0;
    }
    let mut scan = Scan::new(extension);
    if !(scan.rust || scan.script) {
        return 0;
    }
    let mut at = 0;
    while let Some(next) = scan.next_code(text.as_bytes(), at) {
        if !scan.in_attributes(text.as_bytes()[next]) {
            return next;
        }
        match scan.token(text, next) {
            Some(length) => at = next + length,
            None => return 0,
        }
    }
    0
}

/// Whether `block` holds nothing but Rust attributes (`#[…]`), or decorators or annotations
/// (`@name(…)`), and comments. `@name() other` holds more: the start of a declaration.
fn only_attributes(block: &[&str], extension: &str) -> bool {
    let mut scan = Scan::new(extension);
    for line in block {
        let bytes = line.as_bytes();
        let Some(mut at) = scan.begin(bytes) else {
            return false;
        };
        while let Some(next) = scan.next_code(bytes, at) {
            let fits = scan.in_attributes(bytes[next]);
            match scan.token(line, next) {
                Some(length) if fits => at = next + length,
                _ => return false,
            }
        }
        scan.space();
    }
    scan.place() == Place::Code
}

/// The first line of the attributes or decorators that end right before line `end` and are
/// indented by `own`. Their other lines are indented further or start with a closing bracket.
fn attributes_above(
    lines: &[&str],
    floor: usize,
    end: usize,
    own: usize,
    extension: &str,
) -> Option<usize> {
    let mark = if extension == "rs" { "#[" } else { "@" };
    for at in (floor..end).rev() {
        let text = lines[at].trim_start();
        let width = indent_of(lines[at]);
        if width == own && text.starts_with(mark) {
            return only_attributes(&lines[at..end], extension).then_some(at);
        }
        if text.is_empty() || (width <= own && !text.starts_with([')', ']', '}'])) {
            return None;
        }
    }
    None
}

/// The first line of the block comment that line `last` ends, if it starts with `opening`
/// and its lines hold nothing else.
fn comment_above(
    lines: &[&str],
    places: &[Place],
    floor: usize,
    last: usize,
    opening: &str,
) -> Option<usize> {
    let text = lines[last].trim_end();
    if text.find("*/")? + 2 != text.len() {
        return None;
    }
    for at in (floor..=last).rev() {
        let text = lines[at].trim_start();
        if at < last && text.contains("*/") {
            return None;
        }
        if places[at] != Place::Text {
            if text.starts_with(opening) {
                return Some(at);
            }
            // Where the scan was unsure, only lines such as ` * text` are certain.
            if !text.starts_with('*') {
                return None;
            }
        }
    }
    None
}

/// The first line of the declaration at `start` with the doc comments, attributes and
/// decorators directly above it, but not above `floor`. Other line comments only belong to
/// it when one of those is above them. A blank line or other code ends the search.
fn first_line(
    lines: &[&str],
    places: &[Place],
    floor: usize,
    start: usize,
    extension: &str,
) -> usize {
    let python = PYTHON.contains(&extension);
    if !python && !SCRIPTS.contains(&extension) && !["rs", "go", "java"].contains(&extension) {
        return start;
    }
    let own = indent_of(lines[start]);
    let mut first = start;
    let mut at = start;
    while at > floor {
        let text = lines[at - 1].trim();
        let comment = text.starts_with(if python { "#" } else { "//" });
        if comment && places[at - 1] != Place::Text {
            let doc = match extension {
                "go" => true,
                // The docs of what the line is in.
                "rs" if text.starts_with("//!") => break,
                "rs" => text.starts_with("///") && !text.starts_with("////"),
                _ => false,
            };
            at -= 1;
            if doc {
                first = at;
            }
            continue;
        }
        let above = if text.ends_with("*/") {
            let opening = if extension == "go" { "/*" } else { "/**" };
            comment_above(lines, places, floor, at - 1, opening)
        } else {
            attributes_above(lines, floor, at, own, extension)
        };
        let Some(found) = above else {
            break;
        };
        at = found;
        first = found;
    }
    first
}

/// Whether a line is a JS/TS default export of a value, which ends like a value after `=`.
fn exports_value(line: &str) -> bool {
    let Some(value) = line.strip_prefix("export default ") else {
        return false;
    };
    let value = value.trim_start();
    let name = value.bytes().take_while(|b| is_word(*b)).count();
    let (name, rest) = value.split_at(name);
    !["abstract", "class", "enum", "function", "interface"].contains(&name)
        && !(name == "async" && rest.trim_start().starts_with("function"))
}

/// Whether the `<` or `<<` that has a `<` at `at` is between spaces.
fn between_spaces(bytes: &[u8], at: usize) -> bool {
    let before = bytes[..at].strip_suffix(b"<").unwrap_or(&bytes[..at]);
    let after = bytes[at + 1..]
        .strip_prefix(b"<")
        .unwrap_or(&bytes[at + 1..]);
    [before.last(), after.first()]
        .iter()
        .all(|byte| byte.is_none_or(|b| b.is_ascii_whitespace()))
}

/// How many times `block_end` may look for the end of a JSX element in vain.
const ELEMENT_TRIES: usize = 8;

/// The line after the declaration that starts at `start`, in a language with braces. `limit`
/// is the next declaration at the same level. The scan goes past it only inside brackets or
/// text, and it is also the answer when the brackets do not fit together, or when it is
/// unclear whether a `/` with brackets or quotes after it is a division. It skips JSX
/// elements. One whose end `element` does not find counts as code.
///
/// A declaration ends at a `;` outside brackets. It also ends after a line that closes its
/// block (in JS/TS, or that completes its `=`; in Go, after any line outside brackets),
/// unless that line or the next one shows that it goes on.
fn block_end(lines: &[&str], start: usize, limit: usize, member: bool, extension: &str) -> usize {
    let go = extension == "go";
    let jsx = JSX.contains(&extension);
    let mut scan = Scan::new(extension);
    scan.urls = jsx;
    // Outside brackets: unclosed `<`, whether a block was closed, whether there was a JS/TS
    // `=`, and whether there is JSX without a certain end, whose text can look like anything.
    let mut angles = 0usize;
    let mut block = go;
    let mut assigned = scan.script && exports_value(lines[start]);
    let mut markup = false;
    // How many elements may fail, so that a huge file is not read again for every `<`.
    let mut tries = ELEMENT_TRIES;
    // Where an element ends that started in an earlier line.
    let mut skipped: Option<(usize, usize)> = None;
    // Where the declaration ends, unless the next code continues it.
    let mut end: Option<usize> = None;
    for (i, line) in lines.iter().enumerate().skip(start) {
        let bytes = line.as_bytes();
        let mut at = match skipped {
            Some((last, _)) if i < last => continue,
            Some((_, after)) => {
                skipped = None;
                scan.unclosed.clear();
                after
            }
            None if i >= limit && scan.place() == Place::Code => return end.unwrap_or(i),
            None => match scan.begin(bytes) {
                Some(start) => start,
                None => return limit,
            },
        };
        while let Some(next) = scan.next_code(bytes, at) {
            at = next;
            let rest = &bytes[at..];
            let byte = rest[0];
            if let Some(found) = end {
                // A Rust item never starts with `for`, but the rest of an `impl` can.
                if !continues(rest, assigned) && !(scan.rust && rest.starts_with(b"for ")) {
                    return found;
                }
                end = None;
            }
            if jsx && byte == b'<' && tries > 0 && may_open_tag(rest) && expects_value(&scan.code) {
                if let Some((last, after)) = element(lines, i, at, extension) {
                    scan.code.push(b'"');
                    if last > i {
                        skipped = Some((last, after));
                        break;
                    }
                    at = after;
                    continue;
                }
                tries -= 1;
            }
            let outside = scan.open.is_empty();
            let mut length = 1;
            match byte {
                b'\'' if scan.rust => length = rust_char(&line[at..]),
                // JSX text may hold apostrophes: one in a word, or without a second one on
                // the line, starts no string.
                b'\''
                    if scan.script
                        && scan.code.last().is_some_and(|b| is_word(*b))
                        && !ends_with_joining_word(&scan.code) => {}
                b'`' if !scan.rust && !go => scan.open.push(byte),
                b'/' if scan.script && expects_value(&scan.code) => {
                    length = scan.regex(rest).unwrap_or(1);
                }
                // After `)` or `}`, a `/` without a space is unclear, unless it can be in the
                // text of JSX that counts as code.
                b'/' if scan.script
                    && rest.get(1).is_some_and(|b| !b.is_ascii_whitespace())
                    && match scan.code.trim_ascii_end().last() {
                        Some(b')') => true,
                        Some(b'}') => tries == ELEMENT_TRIES,
                        _ => false,
                    }
                    && unclear_slash(rest) =>
                {
                    return limit;
                }
                b'(' | b'[' | b'{' => scan.open.push(byte),
                b')' | b']' | b'}' => match (scan.open.pop(), byte) {
                    (Some(b'('), b')') | (Some(b'['), b']') => {}
                    (Some(b'{'), b'}') => block |= scan.open.is_empty(),
                    (Some(b'$'), b'}') => {
                        // Back in the template literal.
                        at += 1;
                        continue;
                    }
                    // The end of what the member is in.
                    (None, _)
                        if member
                            && line[..at].trim().is_empty()
                            && indent_of(line) < indent_of(lines[start]) =>
                    {
                        return i.max(start + 1);
                    }
                    _ => return limit,
                },
                b';' if outside && !markup => return i + 1,
                // Go has no `<` around type parameters. In a JS/TS value, one between spaces
                // compares or shifts.
                b'<' if outside
                    && !go
                    && rest.get(1) != Some(&b'=')
                    && !(assigned && between_spaces(bytes, at)) =>
                {
                    if jsx && expects_value(&scan.code) && !type_parameters(rest) {
                        markup = true;
                    }
                    angles += 1;
                }
                b'>' if outside
                    && rest.get(1) != Some(&b'=')
                    && !matches!(scan.code.last(), Some(b'=' | b'-')) =>
                {
                    angles = angles.saturating_sub(1);
                }
                b'=' if outside
                    && scan.script
                    && angles == 0
                    && !matches!(rest.get(1), Some(b'=' | b'>'))
                    && !matches!(scan.code.last(), Some(b'=' | b'!' | b'<' | b'>')) =>
                {
                    assigned = true;
                }
                _ => length = scan.string(rest).unwrap_or(1),
            }
            // A regular expression is a value, not a division.
            scan.code.push(if length > 1 { b'"' } else { byte });
            at += length;
        }
        if skipped.is_some() {
            continue;
        }
        if end.is_none()
            && scan.place() == Place::Code
            && (block || assigned)
            && angles == 0
            && !markup
            && !awaits_more(&scan.code, member && !assigned && !go)
            // In Go, a comparison can go on after its `>`.
            && !(go && scan.code.trim_ascii_end().ends_with(b">"))
        {
            end = Some(i + 1);
        }
        scan.space();
    }
    if scan.place() == Place::Code {
        end.unwrap_or(lines.len())
    } else {
        limit
    }
}

/// The first line of a declaration, with what belongs to it above.
fn top(
    lines: &[&str],
    places: &[Place],
    declarations: &[Decl],
    index: usize,
    extension: &str,
) -> usize {
    let decl = &declarations[index];
    let first = decl.overloads.first().copied().unwrap_or(decl.start);
    // Nothing up to the line of the previous declaration can belong to this one.
    let floor = index
        .checked_sub(1)
        .map_or(0, |before| declarations[before].line + 1);
    first_line(lines, places, floor, first, extension)
}

/// The first line of a declaration, with what belongs to it above, and the line after it.
pub(super) fn block(
    lines: &[&str],
    places: &[Place],
    declarations: &[Decl],
    index: usize,
    extension: &str,
) -> (usize, usize) {
    let decl = &declarations[index];
    let start = decl.start;
    if let Some(end) = decl.end {
        return (start, end.max(decl.line + 1));
    }
    let after = index + 1;
    let mut end;
    let mut first = start;
    if MARKDOWN.contains(&extension) {
        let level = |line: usize| lines[line].chars().take_while(|&c| c == '#').count();
        end = declarations[after..]
            .iter()
            .find(|d| level(d.line) <= level(start))
            .map_or(lines.len(), |d| d.line);
    } else {
        // Regex-based outline boundaries, with indentation or a scan of the brackets to
        // avoid swallowing statements between this declaration and the next one. Two
        // declarations can be in the same line.
        let limit = declarations[after..]
            .iter()
            .position(|d| d.depth <= decl.depth)
            .map_or(lines.len(), |skipped| {
                top(lines, places, declarations, after + skipped, extension)
            })
            .max(decl.line + 1);
        if PYTHON.contains(&extension) {
            let own = if decl.depth == 0 {
                0
            } else {
                indent_of(lines[start])
            };
            let outside = |i: usize| {
                [Place::Code, Place::Unsure].contains(&places[i]) && indent_of(lines[i]) <= own
            };
            end = (start + 1..limit)
                .find(|&i| {
                    let text = lines[i].trim_start();
                    // A closing bracket belongs to the code above it.
                    outside(i) && !text.is_empty() && !text.starts_with(['#', ')', ']', '}'])
                })
                .unwrap_or(limit);
            // Comments right above the code that ends the block belong to that code.
            while end > start + 1
                && (lines[end - 1].trim().is_empty()
                    || (outside(end - 1) && lines[end - 1].trim_start().starts_with('#')))
            {
                end -= 1;
            }
        } else {
            end = block_end(lines, start, limit, decl.depth > 0, extension);
        }
        first = top(lines, places, declarations, index, extension);
    }
    while end > start + 1 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    (first, end)
}
