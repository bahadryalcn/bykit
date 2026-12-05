//! Outlines of C#, Kotlin, Swift, SQL and CSS/SCSS.
//!
//! Each language is lexed once into tokens (strings, comments and interpolations are
//! skipped exactly), then a small structural parser walks the tokens. Unlike the line-based
//! rules for the other languages, it knows where every declaration ends, so `Decl::end` is
//! always set and `block` does not have to guess.

use super::*;

pub(super) const CSHARP: [&str; 1] = ["cs"];
pub(super) const KOTLIN: [&str; 2] = ["kt", "kts"];
pub(super) const SWIFT: [&str; 1] = ["swift"];
pub(super) const SQL: [&str; 1] = ["sql"];
pub(super) const STYLES: [&str; 2] = ["css", "scss"];

/// Whether the native parsers below handle files with this extension.
pub(super) fn handles(extension: &str) -> bool {
    [&CSHARP[..], &KOTLIN, &SWIFT, &SQL, &STYLES]
        .iter()
        .any(|list| list.contains(&extension))
}

/// The declarations of a file in one of the languages that `handles` names.
pub(super) fn declarations(lines: &[&str], extension: &str) -> Vec<Decl> {
    let lang = match extension {
        "cs" => Lang::CSharp,
        "kt" | "kts" => Lang::Kotlin,
        "swift" => Lang::Swift,
        "sql" => return sql(lines),
        "css" => return styles(lines, false),
        "scss" => return styles(lines, true),
        _ => return Vec::new(),
    };
    let tokens = Lexer::new(lines, lang).run();
    let mut parser = Parser::new(lines, tokens, lang);
    parser.parse();
    parser.found.sort_by_key(|decl| (decl.line, decl.depth));
    parser.found
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lang {
    CSharp,
    Kotlin,
    Swift,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Word,
    Punct,
    /// A string or character literal.
    Text,
    /// The end of an SQL statement: a custom delimiter or a batch separator line.
    End,
}

#[derive(Clone, Copy, Debug)]
struct Tok<'a> {
    kind: Kind,
    text: &'a str,
    /// The 0-based line where the token starts, and where it ends.
    line: usize,
    end: usize,
}

impl Tok<'_> {
    fn is(&self, text: &str) -> bool {
        self.kind == Kind::Punct && self.text == text
    }

    fn word(&self, text: &str) -> bool {
        self.kind == Kind::Word && self.text == text
    }
}

/// Two-character punctuation kept as one token.
const PAIRS: [&str; 12] = [
    "=>", "->", "?.", "?:", "::", "==", "!=", "<=", ">=", "&&", "||", "??",
];

fn word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || !byte.is_ascii()
}

/// A position in `lines`. Every byte is read a bounded number of times.
struct Lexer<'a> {
    lines: &'a [&'a str],
    lang: Lang,
    line: usize,
    at: usize,
    tokens: Vec<Tok<'a>>,
}

impl<'a> Lexer<'a> {
    fn new(lines: &'a [&'a str], lang: Lang) -> Self {
        Self {
            lines,
            lang,
            line: 0,
            at: 0,
            tokens: Vec::new(),
        }
    }

    fn bytes(&self) -> &'a [u8] {
        self.lines
            .get(self.line)
            .map_or(&[], |line| line.as_bytes())
    }

    fn rest(&self) -> &'a [u8] {
        let bytes = self.bytes();
        &bytes[self.at.min(bytes.len())..]
    }

    fn eof(&self) -> bool {
        self.line >= self.lines.len()
    }

    fn next_line(&mut self) {
        self.line += 1;
        self.at = 0;
    }

    fn push(&mut self, kind: Kind, start: usize, end: usize, line: usize) {
        let text = &self.lines[line][start..end];
        self.tokens.push(Tok {
            kind,
            text,
            line,
            end: line,
        });
    }

    fn run(mut self) -> Vec<Tok<'a>> {
        while !self.eof() {
            let bytes = self.bytes();
            if self.at >= bytes.len() {
                self.next_line();
                continue;
            }
            let rest = self.rest();
            let byte = rest[0];
            if byte.is_ascii_whitespace() {
                self.at += 1;
                continue;
            }
            if byte == b'#' && bytes[..self.at].iter().all(u8::is_ascii_whitespace) {
                let directive = &rest[1..];
                let skip = match self.lang {
                    Lang::CSharp => true,
                    Lang::Swift => [
                        &b"if"[..],
                        b"elseif",
                        b"else",
                        b"endif",
                        b"warning",
                        b"error",
                        b"sourceLocation",
                    ]
                    .iter()
                    .any(|word| {
                        directive.starts_with(word)
                            && !directive.get(word.len()).is_some_and(|b| word_byte(*b))
                    }),
                    Lang::Kotlin => false,
                };
                if skip {
                    self.next_line();
                    continue;
                }
            }
            if self.trivia() {
                continue;
            }
            let start_line = self.line;
            if self.string() {
                self.tokens.push(Tok {
                    kind: Kind::Text,
                    text: "",
                    line: start_line,
                    end: self.line,
                });
                continue;
            }
            let start = self.at;
            if byte == b'`' && self.lang != Lang::CSharp {
                if let Some(close) = rest[1..].iter().position(|b| *b == b'`') {
                    self.push(Kind::Word, start + 1, start + 1 + close, self.line);
                    self.at += close + 2;
                    continue;
                }
            }
            let prefixed = match (self.lang, byte) {
                (Lang::Swift, b'#') | (Lang::CSharp, b'@') => {
                    rest.get(1).is_some_and(|b| word_byte(*b))
                }
                _ => false,
            };
            if word_byte(byte) || prefixed || (byte == b'$' && self.lang != Lang::CSharp) {
                let length = 1 + rest[1..]
                    .iter()
                    .take_while(|b| word_byte(**b) || **b == b'$')
                    .count();
                self.push(Kind::Word, start, start + length, self.line);
                self.at += length;
                continue;
            }
            let pair = rest
                .get(..2)
                .filter(|pair| PAIRS.iter().any(|p| p.as_bytes() == *pair));
            let length = if pair.is_some() { 2 } else { 1 };
            // A byte that is not ASCII is a word byte, so `length` ends at a char boundary.
            self.push(Kind::Punct, start, start + length, self.line);
            self.at += length;
        }
        self.tokens
    }

    /// Skips a comment at the position. Whether there was one.
    fn trivia(&mut self) -> bool {
        let rest = self.rest();
        if rest.starts_with(b"//") {
            self.next_line();
            return true;
        }
        if !rest.starts_with(b"/*") {
            return false;
        }
        // Kotlin and Swift nest block comments.
        let nests = self.lang != Lang::CSharp;
        let mut depth = 1;
        self.at += 2;
        while !self.eof() {
            let rest = self.rest();
            if rest.is_empty() {
                self.next_line();
            } else if rest.starts_with(b"*/") {
                self.at += 2;
                depth -= 1;
                if depth == 0 {
                    return true;
                }
            } else if nests && rest.starts_with(b"/*") {
                self.at += 2;
                depth += 1;
            } else {
                self.at += 1;
            }
        }
        true
    }

    /// Skips a string or character literal at the position. Whether there was one.
    fn string(&mut self) -> bool {
        let rest = self.rest();
        match self.lang {
            Lang::CSharp => {
                let mut i = 0;
                let mut dollars = 0;
                let mut verbatim = false;
                while let Some(&byte) = rest.get(i) {
                    match byte {
                        b'$' => dollars += 1,
                        b'@' if !verbatim => verbatim = true,
                        _ => break,
                    }
                    i += 1;
                }
                match rest.get(i) {
                    Some(b'"') => {
                        self.at += i;
                        self.quoted(verbatim, dollars > 0, 0);
                        true
                    }
                    Some(b'\'') if i == 0 => self.character(),
                    _ => false,
                }
            }
            Lang::Kotlin => match rest[0] {
                b'"' => {
                    self.quoted(false, true, 0);
                    true
                }
                b'\'' => self.character(),
                _ => false,
            },
            Lang::Swift => {
                let hashes = rest.iter().take_while(|b| **b == b'#').count();
                if rest.get(hashes) != Some(&b'"') {
                    return false;
                }
                self.at += hashes;
                self.quoted(false, true, hashes);
                true
            }
        }
    }

    /// A character literal such as `'a'` or `'\''`, on one line.
    fn character(&mut self) -> bool {
        let rest = self.rest();
        let mut i = 1;
        while let Some(&byte) = rest.get(i) {
            match byte {
                b'\\' => i += 2,
                b'\'' => {
                    self.at += i + 1;
                    return true;
                }
                _ => i += 1,
            }
        }
        false
    }

    /// The string whose quotes start at the position. `hashes` is the number of `#` of a Swift
    /// raw string, already skipped.
    fn quoted(&mut self, verbatim: bool, interpolated: bool, hashes: usize) {
        let quotes = self.rest().iter().take_while(|b| **b == b'"').count();
        // `""` is an empty string, not the start of a raw one.
        if quotes >= 3 {
            let close = if self.lang == Lang::CSharp { quotes } else { 3 };
            self.at += close;
            let mut closing = vec![b'"'; close];
            closing.extend(std::iter::repeat_n(b'#', hashes));
            while !self.eof() {
                if let Some(found) = find(self.rest(), &closing) {
                    self.at += found + closing.len();
                    return;
                }
                self.next_line();
            }
            return;
        }
        self.at += 1;
        while !self.eof() {
            let rest = self.rest();
            let Some(&byte) = rest.first() else {
                // Only a verbatim C# string goes on in the next line.
                if verbatim {
                    self.next_line();
                    continue;
                }
                return;
            };
            let escape = !verbatim
                && byte == b'\\'
                && rest[1..].iter().take_while(|b| **b == b'#').count() >= hashes;
            if escape {
                self.at += 1 + hashes;
                if self.lang == Lang::Swift && self.rest().first() == Some(&b'(') {
                    self.at += 1;
                    self.code(b')');
                } else {
                    self.at += 1;
                }
                continue;
            }
            match byte {
                b'"' if verbatim && rest.get(1) == Some(&b'"') => self.at += 2,
                b'"' => {
                    let closing = rest[1..].iter().take_while(|b| **b == b'#').count();
                    self.at += 1;
                    if closing >= hashes {
                        self.at += hashes;
                        return;
                    }
                }
                b'$' if interpolated && self.lang == Lang::Kotlin && rest.get(1) == Some(&b'{') => {
                    self.at += 2;
                    self.code(b'}');
                }
                b'{' if interpolated && self.lang == Lang::CSharp => {
                    if rest.get(1) == Some(&b'{') {
                        self.at += 2;
                    } else {
                        self.at += 1;
                        self.code(b'}');
                    }
                }
                _ => self.at += 1,
            }
        }
    }

    /// Skips the code of an interpolation up to its `close`, which it consumes.
    fn code(&mut self, close: u8) {
        let mut depth = 0usize;
        while !self.eof() {
            let rest = self.rest();
            let Some(&byte) = rest.first() else {
                self.next_line();
                continue;
            };
            if self.trivia() || self.string() {
                continue;
            }
            self.at += 1;
            match byte {
                b'(' | b'[' | b'{' => depth += 1,
                _ if byte == close && depth == 0 => return,
                b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// What a statement declares.
enum Found {
    /// A type, namespace or extension, whose `{…}` holds members.
    Container {
        name: String,
        owner: Option<String>,
        at: usize,
    },
    /// A method, property or other member, whose body is not searched.
    Member {
        name: String,
        owner: Option<String>,
        at: usize,
    },
    /// A C# file-scoped namespace: `namespace Name;`.
    FileNamespace { name: String, at: usize },
}

const CSHARP_TYPES: [&str; 5] = ["class", "struct", "interface", "enum", "record"];
const CSHARP_MODIFIERS: [&str; 22] = [
    "public",
    "private",
    "protected",
    "internal",
    "static",
    "readonly",
    "abstract",
    "virtual",
    "override",
    "sealed",
    "async",
    "extern",
    "unsafe",
    "new",
    "partial",
    "const",
    "volatile",
    "required",
    "file",
    "event",
    "implicit",
    "explicit",
];
/// Words that start a C# statement, which is no declaration.
const CSHARP_STATEMENTS: [&str; 22] = [
    "return",
    "await",
    "if",
    "else",
    "while",
    "for",
    "foreach",
    "switch",
    "using",
    "lock",
    "throw",
    "yield",
    "do",
    "try",
    "catch",
    "finally",
    "goto",
    "break",
    "continue",
    "checked",
    "unchecked",
    "global",
];
const KOTLIN_MODIFIERS: [&str; 27] = [
    "public",
    "private",
    "protected",
    "internal",
    "abstract",
    "final",
    "open",
    "sealed",
    "data",
    "enum",
    "annotation",
    "inner",
    "value",
    "inline",
    "override",
    "lateinit",
    "const",
    "suspend",
    "tailrec",
    "operator",
    "infix",
    "external",
    "expect",
    "actual",
    "companion",
    "noinline",
    "crossinline",
];
const SWIFT_MODIFIERS: [&str; 26] = [
    "public",
    "private",
    "fileprivate",
    "internal",
    "open",
    "final",
    "static",
    "override",
    "mutating",
    "nonmutating",
    "lazy",
    "weak",
    "unowned",
    "required",
    "convenience",
    "dynamic",
    "optional",
    "indirect",
    "nonisolated",
    "isolated",
    "prefix",
    "postfix",
    "infix",
    "distributed",
    "package",
    "consuming",
];
/// Swift words that can follow `class` when it is a modifier: `class func`, `class var`.
const SWIFT_MEMBERS: [&str; 6] = ["func", "var", "let", "subscript", "init", "typealias"];

struct Parser<'a> {
    lines: &'a [&'a str],
    toks: Vec<Tok<'a>>,
    lang: Lang,
    /// For each bracket token, the index of its partner; `toks.len()` if it has none.
    pairs: Vec<usize>,
    found: Vec<Decl>,
}

impl<'a> Parser<'a> {
    fn new(lines: &'a [&'a str], toks: Vec<Tok<'a>>, lang: Lang) -> Self {
        let mut pairs = vec![toks.len(); toks.len()];
        let mut open: Vec<usize> = Vec::new();
        for (index, tok) in toks.iter().enumerate() {
            if tok.kind != Kind::Punct {
                continue;
            }
            let opening = match tok.text {
                "(" | "[" | "{" => {
                    open.push(index);
                    continue;
                }
                ")" => "(",
                "]" => "[",
                "}" => "{",
                _ => continue,
            };
            // A stray closing bracket closes the nearest opening one of its kind.
            if let Some(depth) = open.iter().rposition(|&i| toks[i].text == opening) {
                for unclosed in open.drain(depth + 1..) {
                    pairs[unclosed] = index;
                }
                let start = open.pop().expect("found above");
                pairs[start] = index;
                pairs[index] = start;
            }
        }
        Self {
            lines,
            toks,
            lang,
            pairs,
            found: Vec::new(),
        }
    }

    fn tok(&self, index: usize) -> Option<&Tok<'a>> {
        self.toks.get(index)
    }

    fn is(&self, index: usize, text: &str) -> bool {
        self.tok(index).is_some_and(|t| t.is(text))
    }

    fn kind(&self, index: usize) -> Option<Kind> {
        self.tok(index).map(|t| t.kind)
    }

    fn parse(&mut self) {
        let mut at = 0;
        let mut namespace: Option<(String, usize)> = None;
        while at < self.toks.len() {
            if self.is(at, "}") || self.is(at, ";") {
                at += 1;
                continue;
            }
            let (owner, depth) = match &namespace {
                Some((name, _)) => (Some(name.clone()), 1),
                None => (None, 0),
            };
            let (next, file_namespace) = self.statement(at, owner.as_deref(), depth, None);
            if let Some(index) = file_namespace.filter(|_| namespace.is_none()) {
                self.found[index].end = Some(self.lines.len());
                namespace = Some((qualified(&self.found[index]), index));
            }
            at = next.max(at + 1);
        }
    }

    /// The members of a container from `at` up to its `}`. Returns the index of the `}`.
    fn members(&mut self, mut at: usize, owner: &str, depth: usize, name: &str) -> usize {
        while at < self.toks.len() {
            if self.is(at, "}") {
                return at;
            }
            if self.is(at, ";") || self.is(at, ",") {
                at += 1;
                continue;
            }
            let (next, _) = self.statement(at, Some(owner), depth, Some(name));
            at = next.max(at + 1);
        }
        at
    }

    /// Skips attributes, annotations and modifiers from `at`. Returns the next index and
    /// whether `companion` was among them.
    fn modifiers(&self, mut at: usize) -> (usize, bool) {
        let mut companion = false;
        loop {
            let Some(tok) = self.tok(at) else {
                return (at, companion);
            };
            let next = self.tok(at + 1);
            let next_word = next.is_some_and(|t| t.kind == Kind::Word);
            match self.lang {
                Lang::CSharp if tok.is("[") => {
                    at = self.pairs[at] + 1;
                    continue;
                }
                Lang::Kotlin | Lang::Swift if tok.is("@") && next_word => {
                    at += 2;
                    // `@a.b.Name`, `@file:JvmName`.
                    while (self.is(at, ".") || self.is(at, ":"))
                        && self.kind(at + 1) == Some(Kind::Word)
                    {
                        at += 2;
                    }
                    if self.is(at, "(") && self.toks[at].line == self.toks[at - 1].end {
                        at = self.pairs[at] + 1;
                    }
                    continue;
                }
                _ => {}
            }
            if tok.kind != Kind::Word {
                return (at, companion);
            }
            let text = tok.text;
            let modifier = match self.lang {
                // `public (int, int) Pair()` has a tuple type.
                Lang::CSharp => {
                    CSHARP_MODIFIERS.contains(&text)
                        && (next_word || (text != "new" && self.is(at + 1, "(")))
                }
                Lang::Kotlin => KOTLIN_MODIFIERS.contains(&text) && next_word,
                Lang::Swift => {
                    if text == "class" {
                        next.is_some_and(|t| {
                            t.kind == Kind::Word
                                && (SWIFT_MEMBERS.contains(&t.text)
                                    || SWIFT_MODIFIERS.contains(&t.text)
                                    || t.text == "class")
                        })
                    } else if SWIFT_MODIFIERS.contains(&text) && self.is(at + 1, "(") {
                        // `private(set)`.
                        at = self.pairs[at + 1];
                        true
                    } else {
                        SWIFT_MODIFIERS.contains(&text) && next_word
                    }
                }
            };
            if !modifier {
                return (at, companion);
            }
            companion |= text == "companion";
            at += 1;
        }
    }

    /// Skips the type arguments or parameters that start at `at`, if it is a `<`. Returns
    /// the index after them, or `at` if there are none or they do not end.
    fn angles(&self, at: usize) -> usize {
        if !self.is(at, "<") {
            return at;
        }
        let mut depth = 0usize;
        let mut index = at;
        while let Some(tok) = self.tok(index) {
            if tok.kind == Kind::Punct {
                match tok.text {
                    "<" => depth += 1,
                    ">" => {
                        depth -= 1;
                        if depth == 0 {
                            return index + 1;
                        }
                    }
                    "(" | "[" => {
                        index = self.pairs[index];
                    }
                    ";" | "{" | "}" | "=" | ")" | "]" => return at,
                    _ => {}
                }
            }
            index += 1;
        }
        at
    }

    /// A dotted name from `at`: `A.B.C`, with type arguments skipped. Returns the name, the
    /// index of its last word, and the index after it.
    fn dotted(&self, at: usize) -> Option<(String, usize, usize)> {
        let first = self.tok(at).filter(|t| t.kind == Kind::Word)?;
        let mut name = first.text.to_owned();
        let mut last = at;
        let mut index = self.angles(at + 1);
        while self.is(index, ".") && self.kind(index + 1) == Some(Kind::Word) {
            name.push('.');
            name.push_str(self.toks[index + 1].text);
            last = index + 1;
            index = self.angles(index + 2);
        }
        Some((name, last, index))
    }

    /// The name of the function after `fun` or a C#-style header: the last word before the
    /// first `(`, skipping type arguments and receivers. Returns the name index and the
    /// receiver.
    fn function_name(&self, at: usize) -> Option<(usize, Option<String>)> {
        let mut index = self.angles(at);
        let mut words: Vec<usize> = Vec::new();
        loop {
            let tok = self.tok(index)?;
            match tok.kind {
                Kind::Word => {
                    words.push(index);
                    index = self.angles(index + 1);
                }
                Kind::Punct if tok.text == "(" => break,
                Kind::Punct if tok.text == "." || tok.text == "?" => index += 1,
                _ => return None,
            }
        }
        let name = words.pop()?;
        let receiver = (!words.is_empty()).then(|| {
            words
                .iter()
                .map(|&i| self.toks[i].text)
                .collect::<Vec<_>>()
                .join(".")
        });
        Some((name, receiver))
    }

    /// What the statement whose declaration keyword (after modifiers) is at `at` declares.
    fn declares(
        &self,
        at: usize,
        companion: bool,
        owner: Option<&str>,
        container: Option<&str>,
    ) -> Option<Found> {
        let tok = self.tok(at)?;
        if tok.kind != Kind::Word {
            return match self.lang {
                Lang::CSharp => self.csharp_member(at, owner, container),
                _ => None,
            };
        }
        let owned = owner.map(str::to_owned);
        let next = |name: String, at: usize| Some((name, at));
        let word = |index: usize| {
            self.tok(index)
                .filter(|t| t.kind == Kind::Word)
                .map(|t| (t.text.to_owned(), index))
        };
        let container_found = |(name, at): (String, usize)| Found::Container {
            name,
            owner: owned.clone(),
            at,
        };
        let member_found = |(name, at): (String, usize)| Found::Member {
            name,
            owner: owned.clone(),
            at,
        };
        match (self.lang, tok.text) {
            (Lang::CSharp, "namespace") => {
                let (name, _, after) = self.dotted(at + 1)?;
                if self.is(after, ";") {
                    return Some(Found::FileNamespace { name, at: at + 1 });
                }
                Some(container_found((name, at + 1)))
            }
            (Lang::CSharp, "record")
                if self
                    .tok(at + 1)
                    .is_some_and(|t| t.word("struct") || t.word("class")) =>
            {
                word(at + 2).map(container_found)
            }
            (Lang::CSharp, kind) if CSHARP_TYPES.contains(&kind) => {
                word(at + 1).map(container_found)
            }
            (Lang::CSharp, "delegate") => {
                let (name, _) = self.function_name(at + 1)?;
                next(self.toks[name].text.to_owned(), name).map(member_found)
            }
            (Lang::CSharp, _) => self.csharp_member(at, owner, container),
            (Lang::Kotlin, "class" | "interface") => word(at + 1).map(container_found),
            (Lang::Kotlin, "object") => match word(at + 1) {
                Some(found) => Some(container_found(found)),
                None if companion => Some(container_found(("Companion".to_owned(), at))),
                None => None,
            },
            (Lang::Kotlin, "fun") if self.tok(at + 1).is_some_and(|t| t.word("interface")) => {
                word(at + 2).map(container_found)
            }
            (Lang::Kotlin, "fun") => {
                let (name, receiver) = self.function_name(at + 1)?;
                let owner = owned.clone().or(receiver);
                Some(Found::Member {
                    name: self.toks[name].text.to_owned(),
                    owner,
                    at: name,
                })
            }
            (Lang::Kotlin, "val" | "var") => {
                let mut index = self.angles(at + 1);
                let mut words = Vec::new();
                while self.kind(index) == Some(Kind::Word) {
                    words.push(index);
                    index = self.angles(index + 1);
                    if self.is(index, "?") {
                        index += 1;
                    }
                    if !self.is(index, ".") {
                        break;
                    }
                    index += 1;
                }
                let name = words.pop()?;
                let receiver = (!words.is_empty()).then(|| {
                    words
                        .iter()
                        .map(|&i| self.toks[i].text)
                        .collect::<Vec<_>>()
                        .join(".")
                });
                Some(Found::Member {
                    name: self.toks[name].text.to_owned(),
                    owner: owned.clone().or(receiver),
                    at: name,
                })
            }
            (Lang::Kotlin, "typealias") => word(at + 1).map(member_found),
            (Lang::Kotlin, "constructor") if self.is(at + 1, "(") => {
                Some(member_found(("constructor".to_owned(), at)))
            }
            (Lang::Swift, "class" | "struct" | "enum" | "protocol" | "actor") => {
                word(at + 1).map(container_found)
            }
            (Lang::Swift, "extension") => {
                let (name, _, _) = self.dotted(at + 1)?;
                Some(container_found((name, at + 1)))
            }
            (Lang::Swift, "func") => {
                let first = self.tok(at + 1)?;
                if first.kind == Kind::Word {
                    return Some(member_found((first.text.to_owned(), at + 1)));
                }
                // An operator: the punctuation up to its parameters.
                let mut name = String::new();
                let mut index = at + 1;
                while let Some(t) = self.tok(index).filter(|t| t.kind == Kind::Punct) {
                    if t.text == "(" || (t.text == "<" && !name.is_empty()) {
                        break;
                    }
                    name.push_str(t.text);
                    index += 1;
                }
                (!name.is_empty()).then(|| member_found((name, at + 1)))
            }
            (Lang::Swift, "init" | "deinit" | "subscript") => {
                Some(member_found((tok.text.to_owned(), at)))
            }
            (Lang::Swift, "typealias" | "associatedtype" | "var" | "let") => {
                word(at + 1).map(member_found)
            }
            _ => None,
        }
    }

    /// A C# method, constructor, property or indexer, from its type (after modifiers).
    fn csharp_member(
        &self,
        at: usize,
        owner: Option<&str>,
        container: Option<&str>,
    ) -> Option<Found> {
        let mut index = at;
        // The index of the last word of each part of the header: the type, then the name.
        let mut parts: Vec<Option<usize>> = Vec::new();
        let mut finalizer = false;
        let mut operator = false;
        loop {
            let tok = self.tok(index)?;
            match tok.kind {
                Kind::Word => {
                    if parts.is_empty() && CSHARP_STATEMENTS.contains(&tok.text) {
                        return None;
                    }
                    if tok.text == "operator" {
                        operator = true;
                        parts.push(Some(index));
                        // Up to the parameters: `operator +(`, `operator int(`.
                        while self
                            .tok(index)
                            .is_some_and(|t| !t.is("(") && !t.is(";") && !t.is("{"))
                        {
                            index += 1;
                        }
                        continue;
                    }
                    if tok.text == "this" && self.is(index + 1, "[") && !parts.is_empty() {
                        let name = "this".to_owned();
                        return Some(Found::Member {
                            name,
                            owner: owner.map(str::to_owned),
                            at: index,
                        });
                    }
                    let (_, last, after) = self.dotted(index)?;
                    index = after;
                    // `int?`, `int*`, `int[]`, `int[,]`.
                    loop {
                        if self.is(index, "?") || self.is(index, "*") {
                            index += 1;
                        } else if self.is(index, "[")
                            && (self.is(index + 1, "]") || self.is(index + 1, ","))
                        {
                            index = self.pairs[index] + 1;
                        } else {
                            break;
                        }
                    }
                    parts.push(Some(last));
                }
                Kind::Punct if tok.text == "~" && parts.is_empty() => {
                    finalizer = true;
                    index += 1;
                }
                Kind::Punct if tok.text == "(" && parts.is_empty() => {
                    // A tuple type: `(int, int) Pair()`.
                    index = self.pairs[index] + 1;
                    parts.push(None);
                }
                Kind::Punct if tok.text == "(" => {
                    let name = (*parts.last()?)?;
                    let text = self.toks[name].text;
                    let constructor = parts.len() == 1 && container == Some(text);
                    if !(parts.len() >= 2 || constructor || finalizer || operator) {
                        return None;
                    }
                    let name_text = if finalizer {
                        format!("~{text}")
                    } else if operator {
                        "operator".to_owned()
                    } else {
                        text.to_owned()
                    };
                    return Some(Found::Member {
                        name: name_text,
                        owner: owner.map(str::to_owned),
                        at: name,
                    });
                }
                Kind::Punct if (tok.text == "{" || tok.text == "=>") && parts.len() >= 2 => {
                    let name = (*parts.last()?)?;
                    return Some(Found::Member {
                        name: self.toks[name].text.to_owned(),
                        owner: owner.map(str::to_owned),
                        at: name,
                    });
                }
                _ => return None,
            }
        }
    }

    /// Whether a Kotlin or Swift statement goes on from the token before `index` to the one
    /// at `index`, across a line break or after a block.
    fn continues(&self, index: usize, waiting_for_body: bool) -> bool {
        const AFTER: [&str; 12] = [
            "=", ",", ".", ":", "->", "?.", "?:", "&&", "||", "(", "[", "@",
        ];
        const BEFORE: [&str; 9] = [".", "?.", "?:", ":", "=", "->", "&&", "||", "?"];
        const WORDS_AFTER: [&str; 4] = ["where", "in", "is", "as"];
        const WORDS_BEFORE: [&str; 6] = ["where", "as", "throws", "rethrows", "async", "by"];
        let prev = &self.toks[index - 1];
        let next = &self.toks[index];
        // A Kotlin accessor: `get() = …`, `private set`.
        let accessor = |at: usize| {
            self.tok(at).is_some_and(|t| t.word("get") || t.word("set"))
                && self.tok(at + 1).is_some_and(|t| {
                    t.is("(") || t.is("=") || t.is("{") || t.line > self.toks[at].line
                })
        };
        let kotlin_accessor = self.lang == Lang::Kotlin
            && (accessor(index)
                || (["private", "protected", "internal", "public"].contains(&next.text)
                    && next.kind == Kind::Word
                    && accessor(index + 1)));
        (prev.kind == Kind::Punct && AFTER.contains(&prev.text))
            || (prev.kind == Kind::Word && WORDS_AFTER.contains(&prev.text))
            || (next.kind == Kind::Punct && BEFORE.contains(&next.text))
            || (next.kind == Kind::Word && WORDS_BEFORE.contains(&next.text))
            || (waiting_for_body && next.is("{"))
            || kotlin_accessor
    }

    /// Parses the statement at `at`: records what it declares, with the members of a
    /// container. Returns the index after it, and for a C# file-scoped namespace the index
    /// of its declaration.
    fn statement(
        &mut self,
        at: usize,
        owner: Option<&str>,
        depth: usize,
        container: Option<&str>,
    ) -> (usize, Option<usize>) {
        let (keyword, companion) = self.modifiers(at);
        let found = self.declares(keyword, companion, owner, container);
        let mut path = None;
        let mut index_of = None;
        let mut file_namespace = None;
        let mut waiting_for_body = false;
        match &found {
            Some(Found::Container {
                name,
                owner,
                at: name_at,
            })
            | Some(Found::Member {
                name,
                owner,
                at: name_at,
            }) => {
                let mut decl = Decl::new(self.toks[*name_at].line, name, owner.as_deref(), depth);
                decl.start = self.doc_start(self.toks[at].line);
                if let Some(Found::Container { .. }) = &found {
                    path = Some((qualified(&decl), name.clone()));
                }
                waiting_for_body = true;
                index_of = Some(self.found.len());
                self.found.push(decl);
            }
            Some(Found::FileNamespace { name, at: name_at }) => {
                let mut decl = Decl::new(self.toks[*name_at].line, name, None, 0);
                decl.start = self.doc_start(self.toks[at].line);
                file_namespace = Some(self.found.len());
                self.found.push(decl);
            }
            None => {}
        }
        let csharp = self.lang == Lang::CSharp;
        let mut index = keyword.max(at);
        let mut last_line = self.toks[at].end;
        let mut after_block = false;
        while let Some(&tok) = self.tok(index) {
            if index > at {
                let prev = self.toks[index - 1];
                if csharp {
                    const GOES_ON: [&str; 7] = ["=", ";", ".", "?.", ")", ",", "??"];
                    if after_block && !(tok.kind == Kind::Punct && GOES_ON.contains(&tok.text)) {
                        break;
                    }
                } else if (after_block || tok.line > prev.end)
                    && !self.continues(index, waiting_for_body)
                {
                    break;
                }
            }
            after_block = false;
            if tok.kind == Kind::Punct {
                match tok.text {
                    "}" => break,
                    ";" => {
                        last_line = tok.line;
                        index += 1;
                        break;
                    }
                    "{" => {
                        let close = match path.take() {
                            Some((path, name)) if waiting_for_body => {
                                self.members(index + 1, &path, depth + 1, &name)
                            }
                            _ => self.pairs[index],
                        };
                        waiting_for_body = false;
                        last_line = self
                            .tok(close)
                            .map_or(self.lines.len().saturating_sub(1), |t| t.line);
                        index = close + 1;
                        after_block = true;
                        continue;
                    }
                    "(" | "[" => {
                        let close = self.pairs[index];
                        last_line = self
                            .tok(close)
                            .map_or(self.lines.len().saturating_sub(1), |t| t.end);
                        index = close + 1;
                        continue;
                    }
                    "=" | "=>" => waiting_for_body = false,
                    _ => {}
                }
            }
            last_line = tok.end;
            index += 1;
        }
        if let Some(found) = index_of {
            self.found[found].end = Some((last_line + 1).min(self.lines.len()));
        }
        (index, file_namespace)
    }

    /// The first line of a declaration whose code starts at `line`, with the doc comments
    /// (`///` or `/** … */`) directly above it.
    fn doc_start(&self, line: usize) -> usize {
        doc_start(self.lines, line)
    }
}

/// `line`, or the first line of the doc comments (`///` or `/** … */`) directly above it.
fn doc_start(lines: &[&str], line: usize) -> usize {
    let mut first = line;
    while first > 0 {
        let above = lines[first - 1].trim();
        if above.starts_with("///") {
            first -= 1;
            continue;
        }
        if !above.ends_with("*/") {
            break;
        }
        let floor = first.saturating_sub(200);
        let Some(open) = (floor..first)
            .rev()
            .find(|&i| lines[i].trim_start().starts_with("/*"))
        else {
            break;
        };
        if !lines[open].trim_start().starts_with("/**") {
            break;
        }
        first = open;
    }
    first
}

// ---------------------------------------------------------------------------------------
// SQL

/// Words between `CREATE` and the kind of object.
const SQL_MODIFIERS: [&str; 21] = [
    "OR",
    "REPLACE",
    "ALTER",
    "TEMP",
    "TEMPORARY",
    "GLOBAL",
    "LOCAL",
    "UNLOGGED",
    "UNIQUE",
    "CLUSTERED",
    "NONCLUSTERED",
    "MATERIALIZED",
    "RECURSIVE",
    "VIRTUAL",
    "FULLTEXT",
    "SPATIAL",
    "BITMAP",
    "EDITIONABLE",
    "NONEDITIONABLE",
    "FORCE",
    "NOFORCE",
];
const SQL_KINDS: [&str; 11] = [
    "TABLE",
    "VIEW",
    "FUNCTION",
    "PROCEDURE",
    "PROC",
    "TRIGGER",
    "INDEX",
    "TYPE",
    "SEQUENCE",
    "SCHEMA",
    "DOMAIN",
];
/// Kinds whose bodies can hold `;`, which a batch separator (`GO`, `/`) ends instead.
const SQL_ROUTINES: [&str; 4] = ["FUNCTION", "PROCEDURE", "PROC", "TRIGGER"];

struct SqlLexer<'a> {
    lines: &'a [&'a str],
    tokens: Vec<Tok<'a>>,
    /// Whether the file has `GO` or `/` lines between batches.
    batches: bool,
}

/// A line that only holds a batch separator: `GO` (SQL Server) or `/` (Oracle).
fn batch_separator(line: &str) -> bool {
    let text = line.trim();
    text == "/" || text.eq_ignore_ascii_case("go")
}

impl<'a> SqlLexer<'a> {
    fn run(lines: &'a [&'a str]) -> Self {
        let mut lexer = Self {
            lines,
            tokens: Vec::new(),
            batches: false,
        };
        let mut delimiter = ";".to_owned();
        let mut line = 0;
        let mut at = 0;
        // An unclosed block comment or string from an earlier line: its closing text.
        let mut open: Option<String> = None;
        let mut open_start = 0;
        while line < lines.len() {
            let text = lines[line];
            let bytes = text.as_bytes();
            if at == 0 && open.is_none() {
                let trimmed = text.trim();
                if batch_separator(text) {
                    lexer.batches = true;
                    lexer.end(line);
                    line += 1;
                    continue;
                }
                let word = trimmed.split_whitespace().next().unwrap_or("");
                if word.eq_ignore_ascii_case("delimiter") {
                    if let Some(next) = trimmed.split_whitespace().nth(1) {
                        delimiter = next.to_owned();
                    }
                    lexer.end(line);
                    line += 1;
                    continue;
                }
            }
            if let Some(closing) = &open {
                match text[at..].find(closing.as_str()) {
                    Some(found) => {
                        at += found + closing.len();
                        if closing != "*/" {
                            // A dollar-quoted routine body is marked with `$`.
                            let dollar = closing.starts_with('$');
                            lexer.tokens.push(Tok {
                                kind: Kind::Text,
                                text: if dollar { "$" } else { "" },
                                line: open_start,
                                end: line,
                            });
                        }
                        open = None;
                    }
                    None => {
                        line += 1;
                        at = 0;
                    }
                }
                continue;
            }
            if at >= bytes.len() {
                line += 1;
                at = 0;
                continue;
            }
            let rest = &text[at..];
            let byte = bytes[at];
            if byte.is_ascii_whitespace() {
                at += 1;
                continue;
            }
            if delimiter != ";" && rest.starts_with(delimiter.as_str()) {
                lexer.end(line);
                at += delimiter.len();
                continue;
            }
            if rest.starts_with("--") {
                line += 1;
                at = 0;
                continue;
            }
            if rest.starts_with("/*") {
                open = Some("*/".to_owned());
                at += 2;
                continue;
            }
            // Dollar quotes: `$$` or `$tag$`.
            if byte == b'$' {
                let tag = rest[1..]
                    .bytes()
                    .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                    .count();
                if rest.as_bytes().get(tag + 1) == Some(&b'$') {
                    let quote = rest[..tag + 2].to_owned();
                    open_start = line;
                    open = Some(quote.clone());
                    at += quote.len();
                    continue;
                }
            }
            let closing = match byte {
                b'\'' => Some('\''),
                b'"' => Some('"'),
                b'`' => Some('`'),
                b'[' => Some(']'),
                _ => None,
            };
            if let Some(close) = closing {
                // A quoted name or a string, with doubled quotes inside it.
                let mut end = at + 1;
                let mut closed = None;
                while end < bytes.len() {
                    if bytes[end] == close as u8 {
                        if close != ']' && bytes.get(end + 1) == Some(&(close as u8)) {
                            end += 2;
                            continue;
                        }
                        closed = Some(end);
                        break;
                    }
                    if byte == b'\'' && bytes[end] == b'\\' {
                        end += 1;
                    }
                    end += 1;
                }
                match closed {
                    Some(end) if byte == b'\'' => {
                        lexer.tokens.push(Tok {
                            kind: Kind::Text,
                            text: "",
                            line,
                            end: line,
                        });
                        at = end + 1;
                    }
                    Some(end) => {
                        lexer.tokens.push(Tok {
                            kind: Kind::Word,
                            text: &text[at + 1..end],
                            line,
                            end: line,
                        });
                        at = end + 1;
                    }
                    None if byte == b'[' => {
                        lexer.punct(line, at, 1);
                        at += 1;
                    }
                    None => {
                        // A string that goes on in the next lines.
                        open_start = line;
                        open = Some(close.to_string());
                        line += 1;
                        at = 0;
                    }
                }
                continue;
            }
            if byte.is_ascii_alphanumeric()
                || byte == b'_'
                || byte == b'@'
                || byte == b'#'
                || !byte.is_ascii()
            {
                let mut length = rest
                    .bytes()
                    .take_while(|b| {
                        b.is_ascii_alphanumeric() || b"_$@#".contains(b) || !b.is_ascii()
                    })
                    .count();
                // `END$$` ends at the delimiter `$$`.
                if delimiter != ";" {
                    if let Some(found) = rest[..length].find(delimiter.as_str()).filter(|f| *f > 0)
                    {
                        length = found;
                    }
                }
                lexer.tokens.push(Tok {
                    kind: Kind::Word,
                    text: &text[at..at + length],
                    line,
                    end: line,
                });
                at += length;
                continue;
            }
            let length = rest.chars().next().map_or(1, char::len_utf8);
            lexer.punct(line, at, length);
            at += length;
        }
        lexer
    }

    fn punct(&mut self, line: usize, at: usize, length: usize) {
        self.tokens.push(Tok {
            kind: Kind::Punct,
            text: &self.lines[line][at..at + length],
            line,
            end: line,
        });
    }

    fn end(&mut self, line: usize) {
        self.tokens.push(Tok {
            kind: Kind::End,
            text: "",
            line,
            end: line,
        });
    }
}

fn upper(tok: Option<&Tok>) -> String {
    tok.filter(|t| t.kind == Kind::Word)
        .map_or_else(String::new, |t| t.text.to_ascii_uppercase())
}

fn sql(lines: &[&str]) -> Vec<Decl> {
    let lexer = SqlLexer::run(lines);
    let toks = &lexer.tokens;
    let mut found = Vec::new();
    let mut at = 0;
    while at < toks.len() {
        if toks[at].kind == Kind::End || toks[at].is(";") {
            at += 1;
            continue;
        }
        let start = at;
        let created = sql_created(toks, at);
        let routine = created
            .as_ref()
            .is_some_and(|(kind, ..)| SQL_ROUTINES.contains(&kind.as_str()));
        // The statement goes on to `;` outside parentheses and `BEGIN … END`, or to a batch
        // separator for a routine in a file that has them.
        let mut parens = 0usize;
        let mut blocks = 0usize;
        // Whether a `BEGIN … END` body closed, after which `;` ends a routine again.
        let mut body = false;
        let mut last = toks[at].end;
        while at < toks.len() {
            let tok = &toks[at];
            if tok.kind == Kind::End {
                break;
            }
            last = tok.end;
            match tok.kind {
                Kind::Text if tok.text == "$" => body = true,
                Kind::Punct if tok.text == "(" => parens += 1,
                Kind::Punct if tok.text == ")" => parens = parens.saturating_sub(1),
                Kind::Punct if tok.text == ";" && parens == 0 && blocks == 0 => {
                    if !(routine && lexer.batches) || body {
                        at += 1;
                        break;
                    }
                }
                Kind::Word => match tok.text.to_ascii_uppercase().as_str() {
                    "BEGIN" if at > start => {
                        let next = upper(toks.get(at + 1));
                        let transaction = ["TRANSACTION", "TRAN", "WORK", "DISTRIBUTED"]
                            .contains(&next.as_str())
                            || toks.get(at + 1).is_some_and(|t| t.is(";"));
                        if !transaction {
                            blocks += 1;
                        }
                    }
                    "CASE" => blocks += 1,
                    "END" => {
                        let next = upper(toks.get(at + 1));
                        let other =
                            ["IF", "LOOP", "WHILE", "REPEAT", "FOR"].contains(&next.as_str());
                        if !other {
                            blocks = blocks.saturating_sub(1);
                            body |= blocks == 0;
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
            at += 1;
        }
        if let Some((_, name, owner, line)) = created {
            let mut decl = Decl::new(line, &name, owner.as_deref(), 0);
            decl.start = toks[start].line;
            decl.end = Some(last + 1);
            found.push(decl);
        }
        at = at.max(start + 1);
    }
    found
}

/// For a `CREATE` statement at `at`: the kind of object, its name, its schema and the line
/// of `CREATE`.
fn sql_created(toks: &[Tok], at: usize) -> Option<(String, String, Option<String>, usize)> {
    if upper(toks.get(at)) != "CREATE" {
        return None;
    }
    let mut index = at + 1;
    let kind = loop {
        let word = upper(toks.get(index));
        if SQL_KINDS.contains(&word.as_str()) {
            break word;
        }
        if SQL_MODIFIERS.contains(&word.as_str()) {
            index += 1;
            continue;
        }
        // `DEFINER = user@host`, `ALGORITHM = MERGE`, `SQL SECURITY INVOKER`.
        if ["DEFINER", "ALGORITHM", "SQL"].contains(&word.as_str()) {
            index += 1;
            while toks.get(index).is_some_and(|t| {
                t.kind != Kind::End && !SQL_KINDS.contains(&upper(Some(t)).as_str())
            }) && index < at + 12
            {
                index += 1;
            }
            continue;
        }
        return None;
    };
    index += 1;
    while ["IF", "NOT", "EXISTS", "CONCURRENTLY"].contains(&upper(toks.get(index)).as_str()) {
        index += 1;
    }
    let first = toks.get(index).filter(|t| t.kind == Kind::Word)?;
    if kind == "INDEX" && first.text.eq_ignore_ascii_case("on") {
        return None;
    }
    let mut parts = vec![first.text];
    index += 1;
    while toks.get(index).is_some_and(|t| t.is("."))
        && toks.get(index + 1).is_some_and(|t| t.kind == Kind::Word)
    {
        parts.push(toks[index + 1].text);
        index += 2;
    }
    let name = parts.pop()?.to_owned();
    let owner = (!parts.is_empty()).then(|| parts.join("."));
    Some((kind, name, owner, toks[at].line))
}

// ---------------------------------------------------------------------------------------
// CSS and SCSS

/// At-rules whose blocks hold rules that the outline lists too.
const GROUP_RULES: [&str; 7] = [
    "media",
    "supports",
    "layer",
    "container",
    "scope",
    "document",
    "-moz-document",
];
/// At-rules whose blocks are control flow or calls, not declarations.
const FLOW_RULES: [&str; 8] = [
    "if", "else", "each", "for", "while", "include", "at-root", "return",
];
/// At-rules named by an identifier, which also selects them.
const NAMED_RULES: [&str; 7] = [
    "keyframes",
    "mixin",
    "function",
    "layer",
    "property",
    "counter-style",
    "font-palette-values",
];

/// An open `{` in a style sheet.
struct StyleFrame {
    /// The declaration it belongs to, if any.
    decl: Option<usize>,
    /// The path for the rules inside it, if they are listed.
    path: Option<String>,
}

/// `text` with runs of white space as one space, trimmed.
fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The parts of a selector list, split at commas outside brackets.
fn selector_parts(prelude: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (at, c) in prelude.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(prelude[start..at].trim().to_owned());
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(prelude[start..].trim().to_owned());
    parts.retain(|part| !part.is_empty());
    parts
}

fn styles(lines: &[&str], scss: bool) -> Vec<Decl> {
    let mut found: Vec<Decl> = Vec::new();
    let mut frames: Vec<StyleFrame> = Vec::new();
    let mut prelude = String::new();
    let mut prelude_line: Option<usize> = None;
    let mut parens = 0usize;
    // An unclosed block comment or string: its closing text.
    let mut open: Option<&str> = None;
    for (line, text) in lines.iter().enumerate() {
        let bytes = text.as_bytes();
        let mut at = 0;
        if !prelude.is_empty() {
            prelude.push(' ');
        }
        while at < bytes.len() {
            let rest = &text[at..];
            if let Some(closing) = open {
                match rest.find(closing) {
                    Some(found) => {
                        if closing != "*/" {
                            prelude.push_str(&rest[..found + closing.len()]);
                        }
                        at += found + closing.len();
                        open = None;
                    }
                    None => {
                        if closing != "*/" {
                            prelude.push_str(rest);
                        }
                        at = bytes.len();
                    }
                }
                continue;
            }
            let byte = bytes[at];
            if rest.starts_with("/*") {
                open = Some("*/");
                at += 2;
                prelude.push(' ');
                continue;
            }
            // In SCSS, `//` starts a comment, except in `url(…)` and in a selector such as
            // `a[href^="//"]`, whose strings are skipped below.
            if scss && rest.starts_with("//") {
                break;
            }
            let length = match byte {
                b'"' | b'\'' => {
                    let quote = byte;
                    let mut end = at + 1;
                    while end < bytes.len() && bytes[end] != quote {
                        if bytes[end] == b'\\' {
                            end += 1;
                        }
                        end += 1;
                    }
                    if end >= bytes.len() {
                        open = Some(if quote == b'"' { "\"" } else { "'" });
                        prelude_line.get_or_insert(line);
                        prelude.push_str(rest);
                        break;
                    }
                    end + 1 - at
                }
                b'#' if scss && rest.starts_with("#{") => {
                    // Interpolation: up to its matching `}`.
                    let mut depth = 0;
                    let mut end = at;
                    for (offset, c) in rest.char_indices() {
                        match c {
                            '{' => depth += 1,
                            '}' => {
                                depth -= 1;
                                if depth == 0 {
                                    end = at + offset + 1;
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    if end == at {
                        bytes.len() - at
                    } else {
                        end - at
                    }
                }
                b'u' | b'U'
                    if rest
                        .get(..4)
                        .is_some_and(|head| head.eq_ignore_ascii_case("url("))
                        && !rest[4..].trim_start().starts_with(['"', '\'']) =>
                {
                    rest.find(')').map_or(bytes.len() - at, |close| close + 1)
                }
                _ => rest.chars().next().map_or(1, char::len_utf8),
            };
            let piece = &rest[..length];
            at += length;
            match piece {
                "(" | "[" => parens += 1,
                ")" | "]" => parens = parens.saturating_sub(1),
                _ => {}
            }
            if parens > 0 || !matches!(piece, "{" | "}" | ";") {
                if !piece.trim().is_empty() || !prelude.is_empty() {
                    prelude.push_str(piece);
                }
                if !piece.trim().is_empty() {
                    prelude_line.get_or_insert(line);
                }
                continue;
            }
            let head = collapse(&prelude);
            let head_line = prelude_line.unwrap_or(line);
            prelude.clear();
            prelude_line = None;
            match piece {
                "{" => {
                    // Rules are listed at the top level and inside groups such as `@media`.
                    let owner = match frames.last() {
                        None => Some(None),
                        Some(frame) => frame.path.clone().map(Some),
                    };
                    let mut frame = StyleFrame {
                        decl: None,
                        path: None,
                    };
                    if let (Some(owner), false) = (owner, head.is_empty()) {
                        if let Some((decl, group)) =
                            style_decl(&head, owner.as_deref(), frames.len())
                        {
                            decl_with_start(&mut found, decl, head_line);
                            frame.decl = Some(found.len() - 1);
                            if group {
                                frame.path = Some(qualified(&found[found.len() - 1]));
                            }
                        }
                    }
                    frames.push(frame);
                }
                "}" => {
                    if let Some(index) = frames.pop().and_then(|frame| frame.decl) {
                        found[index].end = Some(line + 1);
                    }
                }
                _ => {
                    // `$name: value;` at the top level of SCSS.
                    if scss && frames.is_empty() && head.starts_with('$') {
                        if let Some((name, _)) = head.split_once(':') {
                            let mut decl = Decl::new(head_line, name.trim(), None, 0);
                            decl.end = Some(line + 1);
                            found.push(decl);
                        }
                    }
                }
            }
        }
    }
    // Blocks that never close go on to the end of the file.
    for frame in frames {
        if let Some(index) = frame.decl {
            found[index].end = Some(lines.len());
        }
    }
    found
}

fn decl_with_start(found: &mut Vec<Decl>, mut decl: Decl, line: usize) {
    decl.line = line;
    decl.start = line;
    found.push(decl);
}

/// The declaration for a block with the prelude `head`, and whether rules inside it are
/// listed. `None` for control flow such as `@if`.
fn style_decl(head: &str, owner: Option<&str>, depth: usize) -> Option<(Decl, bool)> {
    let Some(at_rule) = head.strip_prefix('@') else {
        let mut decl = Decl::new(0, head, owner, depth);
        let parts = selector_parts(head);
        if parts.len() > 1 {
            decl.aliases = parts;
        }
        return Some((decl, false));
    };
    let keyword: String = at_rule
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let keyword = keyword.to_ascii_lowercase();
    if FLOW_RULES.contains(&keyword.as_str()) {
        return None;
    }
    let mut decl = Decl::new(0, head, owner, depth);
    decl.aliases.push(format!("@{keyword}"));
    let argument = at_rule[keyword.len()..].trim_start();
    if NAMED_RULES.contains(&keyword.as_str()) {
        let name: String = argument
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || *c == '.')
            .collect();
        if !name.is_empty() {
            decl.aliases.push(format!("@{keyword} {name}"));
            decl.aliases.push(name);
        }
    }
    Some((decl, GROUP_RULES.contains(&keyword.as_str())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline(
        text: &str,
        extension: &str,
    ) -> Vec<(usize, String, Option<String>, usize, usize, usize)> {
        let lines: Vec<_> = text.lines().collect();
        declarations(&lines, extension)
            .into_iter()
            .map(|d| {
                (
                    d.line + 1,
                    d.name,
                    d.owner,
                    d.depth,
                    d.start + 1,
                    d.end.unwrap(),
                )
            })
            .collect()
    }

    fn names(text: &str, extension: &str) -> Vec<String> {
        let lines: Vec<_> = text.lines().collect();
        declarations(&lines, extension)
            .iter()
            .map(qualified)
            .collect()
    }

    #[test]
    fn csharp_members_and_namespaces() {
        let text = r#"using System;
namespace App.Core
{
    /// <summary>Docs.</summary>
    [Serializable]
    public sealed class Store<T> : IStore where T : class
    {
        private readonly int _count = 0;
        public string Name { get; set; } = "x{";
        public int Count => _count;
        public Store() { }
        ~Store() { }
        public async Task<List<T>> LoadAsync<TKey>(TKey key) where TKey : notnull
        {
            var s = $"{key} {{ }} {(key == null ? "}" : "{")}";
            return new List<T>();
        }
        public T this[int i] => default;
        public static Store<T> operator +(Store<T> a, Store<T> b) => a;
        int IStore.Size() => 0;
        public (int, string) Pair() => (1, "a");
    }
    public record Point(int X, int Y);
    public record struct Size(int W);
    internal interface IStore { int Size(); }
    public enum Color { Red, Green }
    public struct Vec { public float X; }
}
"#;
        assert_eq!(
            names(text, "cs"),
            [
                "App.Core",
                "App.Core.Store",
                "App.Core.Store.Name",
                "App.Core.Store.Count",
                "App.Core.Store.Store",
                "App.Core.Store.~Store",
                "App.Core.Store.LoadAsync",
                "App.Core.Store.this",
                "App.Core.Store.operator",
                "App.Core.Store.Size",
                "App.Core.Store.Pair",
                "App.Core.Point",
                "App.Core.Size",
                "App.Core.IStore",
                "App.Core.IStore.Size",
                "App.Core.Color",
                "App.Core.Vec",
            ]
        );
        let found = outline(text, "cs");
        // The class starts at its doc comment and ends at its brace.
        assert_eq!(found[1].4, 4);
        assert_eq!(found[1].5, 22);
        // LoadAsync spans its body, with the string that holds braces.
        assert_eq!((found[6].0, found[6].5), (13, 17));
        assert_eq!(found[0].5, 28);
    }

    #[test]
    fn csharp_file_scoped_namespace_and_top_level_statements() {
        let text = "namespace Shop;\n\nvar app = Build();\napp.Run();\nConsole.WriteLine(\"x\");\nawait Task.Delay(1);\n\npublic class Cart\n{\n    public void Add(int id)\n    {\n    }\n}\n";
        assert_eq!(names(text, "cs"), ["Shop", "Shop.Cart", "Shop.Cart.Add"]);
        let found = outline(text, "cs");
        assert_eq!(found[0].5, 13);
        assert_eq!((found[1].3, found[1].5), (1, 13));
        assert_eq!(found[2].5, 12);
    }

    #[test]
    fn kotlin_declarations() {
        let text = r#"package app

import kotlin.math.*

@Suppress("x")
data class User(
    val id: Int,
    val name: String = "}"
) : Base() {
    companion object {
        const val MAX = 10
        fun create(): User = User(1)
    }
    override fun toString() = "User(${'$'}id ${name.let { "{$it}" }})"
}

sealed class Shape {
    object Empty : Shape()
    data class Circle(val r: Double) : Shape()
}

enum class Color { RED, GREEN; fun next() = RED }

interface Repo<T> {
    suspend fun load(id: Int): T
}

fun <T> List<T>.second(): T = this[1]

suspend fun fetch(
    url: String,
): String {
    return url
}

typealias Names = List<String>
val greeting: String
    get() = "hi"
fun interface Action { fun run() }
"#;
        assert_eq!(
            names(text, "kt"),
            [
                "User",
                "User.Companion",
                "User.Companion.MAX",
                "User.Companion.create",
                "User.toString",
                "Shape",
                "Shape.Empty",
                "Shape.Circle",
                "Color",
                "Color.next",
                "Repo",
                "Repo.load",
                "List.second",
                "fetch",
                "Names",
                "greeting",
                "Action",
                "Action.run",
            ]
        );
        let found = outline(text, "kt");
        let user = &found[0];
        assert_eq!((user.0, user.4, user.5), (6, 5, 15));
        let fetch = found.iter().find(|d| d.1 == "fetch").unwrap();
        assert_eq!((fetch.4, fetch.5), (30, 34));
        let greeting = found.iter().find(|d| d.1 == "greeting").unwrap();
        assert_eq!((greeting.4, greeting.5), (37, 38));
    }

    #[test]
    fn swift_declarations() {
        let text = r##"import Foundation

/// A shape.
@MainActor
public protocol Shape {
    var area: Double { get }
    func scaled(by factor: Double) -> Self
}

struct Circle: Shape {
    let radius: Double
    var area: Double { .pi * radius * radius }
    init(radius: Double) { self.radius = radius }
    func scaled(by factor: Double) -> Circle {
        let s = "r: \(radius) } \("{")"
        let raw = #"a "quoted" } "#
        return Circle(radius: radius * factor)
    }
    static func == (lhs: Circle, rhs: Circle) -> Bool { true }
}

#if DEBUG
extension Circle: CustomStringConvertible {
    public var description: String {
        """
        circle }
        """
    }
}
#endif

actor Cache<Key: Hashable> {
    private(set) var items: [Key: Int] = [:]
    func load<T>(_ key: Key) async throws -> T where T: Decodable {
        fatalError()
    }
}

enum Direction { case north, south }
class Base { class func make() -> Base { Base() } }
typealias Callback = (Int) -> Void
"##;
        assert_eq!(
            names(text, "swift"),
            [
                "Shape",
                "Shape.area",
                "Shape.scaled",
                "Circle",
                "Circle.radius",
                "Circle.area",
                "Circle.init",
                "Circle.scaled",
                "Circle.==",
                "Circle",
                "Circle.description",
                "Cache",
                "Cache.items",
                "Cache.load",
                "Direction",
                "Base",
                "Base.make",
                "Callback",
            ]
        );
        let found = outline(text, "swift");
        assert_eq!((found[0].4, found[0].5), (3, 8));
        let scaled = &found[7];
        assert_eq!((scaled.0, scaled.5), (14, 18));
        let extension = &found[9];
        assert_eq!((extension.0, extension.5), (23, 29));
        let load = &found[13];
        assert_eq!((load.0, load.5), (34, 36));
    }

    #[test]
    fn sql_statements() {
        let text = r#"-- Schema
CREATE TABLE IF NOT EXISTS public.users (
    id serial PRIMARY KEY,
    note text DEFAULT 'a; b'
);
create or replace view active_users as
  select * from users where active;
CREATE MATERIALIZED VIEW stats AS SELECT 1;
CREATE OR REPLACE FUNCTION add(a int, b int) RETURNS int AS $$
BEGIN
  RETURN a + b;
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER audit AFTER INSERT ON users
FOR EACH ROW
BEGIN
  INSERT INTO log VALUES (1);
  UPDATE x SET y = CASE WHEN 1 THEN 2 ELSE 3 END;
END;
CREATE UNIQUE INDEX idx_users_name ON users (name);
CREATE TYPE mood AS ENUM ('sad', 'ok');
CREATE TEMP TABLE scratch (x int);
INSERT INTO users VALUES (1);
DELIMITER $$
CREATE PROCEDURE `reset`()
BEGIN
  DELETE FROM users;
END$$
DELIMITER ;
"#;
        let found = outline(text, "sql");
        let shown: Vec<_> = found.iter().map(|d| (d.1.as_str(), d.0, d.5)).collect();
        assert_eq!(
            shown,
            [
                ("users", 2, 5),
                ("active_users", 6, 7),
                ("stats", 8, 8),
                ("add", 9, 13),
                ("audit", 14, 19),
                ("idx_users_name", 20, 20),
                ("mood", 21, 21),
                ("scratch", 22, 22),
                ("reset", 25, 28),
            ]
        );
        assert_eq!(found[0].2.as_deref(), Some("public"));
    }

    #[test]
    fn sql_batches() {
        let text = "CREATE PROCEDURE dbo.Load AS\n  SELECT 1;\n  SELECT 2;\nGO\nCREATE TABLE t (x int);\nGO\n";
        let found = outline(text, "sql");
        assert_eq!(found[0].1, "Load");
        assert_eq!(found[0].5, 3);
        assert_eq!((found[1].1.as_str(), found[1].5), ("t", 5));
    }

    #[test]
    fn style_rules() {
        let text = r#"@use "sass:math";
$primary: #333;
@mixin button($size: 1rem) {
  padding: $size;
}
.btn, .btn-alt:hover {
  color: $primary;
  &:hover { color: red; }
  background: url(//cdn.example.com/a.png);
}
@media (max-width: 600px) {
  .btn { display: none; }
  @supports (display: grid) {
    .grid { display: grid; }
  }
}
@keyframes spin {
  from { transform: rotate(0); }
  to { transform: rotate(360deg); }
}
// a comment with { braces
#main > a[href^="//x{"] { color: #{$primary}; }
@if $x { .no { color: red; } }
"#;
        let found = outline(text, "scss");
        let shown: Vec<_> = found
            .iter()
            .map(|d| (d.1.as_str(), d.0, d.3, d.5))
            .collect();
        assert_eq!(
            shown,
            [
                ("$primary", 2, 0, 2),
                ("@mixin button($size: 1rem)", 3, 0, 5),
                (".btn, .btn-alt:hover", 6, 0, 10),
                ("@media (max-width: 600px)", 11, 0, 16),
                (".btn", 12, 1, 12),
                ("@supports (display: grid)", 13, 1, 15),
                (".grid", 14, 2, 14),
                ("@keyframes spin", 17, 0, 20),
                ("#main > a[href^=\"//x{\"]", 22, 0, 22),
            ]
        );
        let lines: Vec<_> = text.lines().collect();
        let decls = declarations(&lines, "scss");
        assert!(decls[1].aliases.contains(&"button".to_owned()));
        assert!(decls[2].aliases.contains(&".btn-alt:hover".to_owned()));
        assert!(decls[7].aliases.contains(&"spin".to_owned()));
    }

    /// Every prefix of every sample, and samples with lines swapped, parse without a panic
    /// into declarations whose lines are in the file.
    #[test]
    fn truncated_and_shuffled_files() {
        let samples = [
            (
                "cs",
                "namespace A.B;
/// d
[X(\"]\")] public class C<T> { public int P { get; } = $@\"{1}
}}\"; void M() => N($\"{(true ? \"}\" : \"{\")}\"); ~C() {} }
#region x
record R(int A);
",
            ),
            (
                "kt",
                "@file:JvmName(\"x\")
class A(val x: Int = run { 1 }) {
  fun `odd name`() = \"${x.let { \"}\" }}\"
  /* /* nested */ } */
}
val s = \"\"\"
}
\"\"\"
fun String?.x(): Int = 1
",
            ),
            (
                "swift",
                r##"#if os(iOS)
@objc(Foo) class Foo: NSObject {
  subscript(i: Int) -> Int { i }
  let s = #"\#(x) " }"#
  func <(a: Foo, b: Foo) -> Bool { "\("}")" == "" }
}
#endif
extension Array.Index where Element == Int {}
"##,
            ),
            (
                "sql",
                "CREATE DEFINER=`a`@`b` PROCEDURE p() BEGIN SELECT ';'; END;
CREATE OR ALTER VIEW [dbo].[v] AS SELECT \"x;\" FROM t
GO
CREATE FUNCTION f() RETURNS int AS $body$ ; $body$;
/* ; */ CREATE INDEX ON t (x);
",
            ),
            (
                "scss",
                "@media screen { .a, .b:is(.c, .d) { x: url(a;b) } }
$m: (a: 1, b: \"}\");
.é { content: \"{\" } // }
@font-face { src: url('x') }
#{$s}-x { y: #{1 + 2} }
",
            ),
            (
                "css",
                "a{}b{c:d}@media(x){e{}}
/* { */ f { g: \"}\" }
@page :first { margin: 0 }
",
            ),
        ];
        for (extension, text) in samples {
            let check = |text: &str| {
                let lines: Vec<_> = text.lines().collect();
                for decl in declarations(&lines, extension) {
                    let end = decl.end.expect("native declarations have ends");
                    assert!(decl.start <= decl.line, "{extension}: {text:?}");
                    assert!(
                        decl.line < lines.len() && end <= lines.len(),
                        "{extension}: {text:?}"
                    );
                }
            };
            for (at, _) in text.char_indices() {
                check(&text[..at]);
            }
            let lines: Vec<_> = text.lines().collect();
            for skip in 0..lines.len() {
                let mut shuffled = lines.clone();
                shuffled.rotate_left(skip);
                shuffled.remove(0);
                check(&shuffled.join(
                    "
",
                ));
            }
        }
    }
}
