//! Requests as redacted rows (`--network`), and the URL redaction `--tabs` shares.

use regex::Regex;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    sync::OnceLock,
};

/// Rows printed.
const MAX_ROWS: usize = 2_000;
/// Requests kept in memory. Once full, the newest finished request without a failure
/// makes room, so a failure after a flood of requests is still reported.
const MAX_TRACKED: usize = 4_000;
const URL_CHARS: usize = 200;

/// `text`, or its first `max` characters and `…`.
pub fn clip(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_owned(),
    }
}

/// How often text can be percent-encoded and still be searched for a login. After
/// that, it counts as one.
const MAX_ENCODED: usize = 5;

/// Closing punctuation of the sentence around a URL, as in `'URL'` or `(URL)`.
const CLOSING: [char; 7] = ['\'', ')', ']', ',', '.', ';', ':'];

/// `text` with each `%XX` decoded once, or `None` if there is none. Control characters
/// are left out: browsers drop some of them.
fn decode(text: &[u8]) -> Option<Vec<u8>> {
    let hex = |at: usize| char::from(*text.get(at)?).to_digit(16);
    let mut decoded = Vec::with_capacity(text.len());
    let (mut at, mut any) = (0, false);
    while at < text.len() {
        let escape = hex(at + 1).zip(hex(at + 2));
        let byte = match escape.filter(|_| text[at] == b'%') {
            Some((high, low)) => {
                any = true;
                at += 3;
                (high * 16 + low) as u8
            }
            None => {
                at += 1;
                text[at - 1]
            }
        };
        if !byte.is_ascii_control() {
            decoded.push(byte);
        }
    }
    any.then_some(decoded)
}

/// Whether `found` is true for `text` after it was percent-decoded, once or more, or
/// cannot be checked as it was encoded too often. Decoded text must not be printed.
fn any_decoded(text: &str, found: impl Fn(&[u8]) -> bool) -> bool {
    let decoded = std::iter::successors(decode(text.as_bytes()), |text| decode(text));
    decoded
        .take(MAX_ENCODED + 1)
        .enumerate()
        .any(|(count, text)| count == MAX_ENCODED || found(&text))
}

/// Whether there is a URL with a login in `text`, or with an invalid port, which can be
/// a part of a password.
fn has_login(text: &[u8]) -> bool {
    static LOGIN: OnceLock<regex::bytes::Regex> = OnceLock::new();
    let login = LOGIN.get_or_init(|| {
        // Like browsers, with any number of slashes and backslashes.
        const SPECIAL: &str = r"(?:https?|ftp|file|\bwss?):[/\\]*";
        let pattern = [
            "(?i-u)(?:",
            SPECIAL,
            r"|[/\\]{2})[^/\\?#]+@|(?:",
            SPECIAL,
            r"|[a-z][a-z0-9+.-]*:[/\\]{2})[^/\\?#:@\[\]]*:[0-9]*[^/\\?#0-9]",
        ];
        regex::bytes::Regex::new(&pattern.concat()).expect("constant regex")
    });
    login.is_match(text)
}

/// Recognizable tokens, also in percent-decoded data that may not be UTF-8.
/// Delimiters stay outside the match so adjacent tokens can share one.
fn token_ranges(text: &[u8]) -> impl Iterator<Item = std::ops::Range<usize>> + '_ {
    static TOKEN: OnceLock<regex::bytes::Regex> = OnceLock::new();
    let token = TOKEN.get_or_init(|| {
        let kinds = [
            // GitHub, GitLab, npm
            "gh[pousr]_[A-Za-z0-9]{36,}",
            "github_pat_[A-Za-z0-9_]{40,}",
            "glpat-[A-Za-z0-9_-]{20,}",
            "npm_[A-Za-z0-9]{36}",
            // Stripe, AWS, Slack, Telegram
            "[rs]k_(?:live|test)_[A-Za-z0-9]{16,}",
            "(?:AKIA|ASIA)[A-Z0-9]{16}",
            "xox[abeoprs]-[0-9]{8,}-[A-Za-z0-9-]{8,}",
            "(?:bot)?[0-9]{6,}:[A-Za-z0-9_-]{35}",
            // Others, but also names: see below.
            "(?P<key>sk-[A-Za-z0-9_-]{32,})",
        ];
        let pattern = format!("(?-u)(?:{})", kinds.join("|"));
        regex::bytes::Regex::new(&pattern).expect("constant regex")
    });
    token.captures_iter(text).filter_map(|found| {
        let range = found.get(0).expect("whole match").range();
        if (range.start > 0 && text[range.start - 1].is_ascii_alphanumeric())
            || text.get(range.end).is_some_and(u8::is_ascii_alphanumeric)
        {
            return None;
        }
        let known = found.name("key").is_none_or(|key| {
            let has = |kind: fn(&u8) -> bool| key.as_bytes().iter().any(kind);
            has(u8::is_ascii_digit) && has(u8::is_ascii_uppercase)
        });
        known.then_some(range)
    })
}

fn has_token(text: &[u8]) -> bool {
    token_ranges(text).next().is_some() || has_jwt(text)
}

fn redact_tokens(text: &mut String) {
    let mut ranges = token_ranges(text.as_bytes());
    let Some(first) = ranges.next() else {
        return;
    };
    let mut out = String::new();
    let mut end = 0;
    for range in std::iter::once(first).chain(ranges) {
        // Token patterns match ASCII, so both indices are UTF-8 boundaries.
        out.push_str(&text[end..range.start]);
        out.push('…');
        end = range.end;
    }
    out.push_str(&text[end..]);
    *text = out;
}

fn has_jwt(text: &[u8]) -> bool {
    static HEADER: OnceLock<regex::bytes::Regex> = OnceLock::new();
    let header = HEADER.get_or_init(|| {
        regex::bytes::Regex::new(r"(?-u)[A-Za-z0-9_-]+\.").expect("constant regex")
    });
    header.find_iter(text).any(|part| {
        let rest = &text[part.end()..];
        let fields = rest
            .iter()
            .skip_while(|b| b.is_ascii_alphanumeric() || matches!(**b, b'-' | b'_'));
        if fields.copied().next() != Some(b'.') {
            return false;
        }
        let encoded = &text[part.start()..part.end() - 1];
        jwt_header(encoded)
            || encoded.windows(4).enumerate().any(|(at, bytes)| {
                matches!(bytes[0], b'-' | b'_')
                    && &bytes[1..] == b"eyJ"
                    && jwt_header(&encoded[at + 1..])
            })
    })
}

fn jwt_header(header: &[u8]) -> bool {
    if header.len() % 4 == 1 {
        return false;
    }
    let mut decoded = Vec::with_capacity(header.len());
    let (mut buffer, mut bits) = (0_u16, 0);
    for &byte in header {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return false,
        };
        buffer = (buffer << 6) | u16::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            decoded.push((buffer >> bits) as u8);
        }
    }
    serde_json::from_slice::<serde_json::Map<String, Value>>(&decoded).is_ok()
}

/// Hide JWTs, with all that is joined to them by the characters of a JWT. Text can touch
/// the header, as in `\neyJ…` with a backslash, so it can begin anywhere in a part.
fn redact_jwts(text: &str) -> String {
    static DOTTED: OnceLock<Regex> = OnceLock::new();
    let dotted = DOTTED.get_or_init(|| {
        Regex::new(r"[A-Za-z0-9_-]+(?:\.[A-Za-z0-9_-]*){2,}").expect("constant regex")
    });
    let redacted = dotted.replace_all(text, |found: &regex::Captures| {
        let run = &found[0];
        let mut parts = run.split('.');
        let hidden = has_jwt(run.as_bytes())
            || parts.any(|part| {
                let mut starts = part.match_indices("eyJ");
                starts.any(|(at, _)| jwt_header(&part.as_bytes()[at..]))
            });
        let safe = if hidden { "…" } else { run };
        safe.to_owned()
    });
    redacted.into_owned()
}

/// A URL's path. If there is a URL with a login in it, also an encoded one, all of it
/// becomes `…`. Otherwise only segments with a certain token do.
fn redact_path(path: &str) -> String {
    if has_login(path.as_bytes()) || any_decoded(path, has_login) {
        return "/…".into();
    }
    let slashes = ['/', '\\'];
    let segments = path.split_inclusive(slashes).map(|part| {
        let segment = part.trim_end_matches(slashes);
        if has_token(segment.as_bytes()) || any_decoded(segment, has_token) {
            format!("…{}", &part[segment.len()..])
        } else {
            part.to_owned()
        }
    });
    segments.collect()
}

/// Hide words that decode to a URL with a login or a recognizable token.
fn redact_encoded(text: &str) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let is_end = |c: char| c.is_whitespace() || "\"<>`".contains(c);
    let words = text.split_inclusive(is_end).map(|part| {
        let word = part.trim_end_matches(is_end);
        if !any_decoded(word, |decoded| has_login(decoded) || has_token(decoded)) {
            return part.to_owned();
        }
        let bare = word.trim_start_matches(['(', '[', '\'']);
        let start = word.len() - bare.len();
        let end = start + bare.trim_end_matches(CLOSING).len();
        format!("{}…{}", &part[..start], &part[end..])
    });
    words.collect()
}

/// A URL that is safe to print: no userinfo or fragment, every query value replaced by
/// `…`, `data:` as type and size, and only the scheme of other schemes whose rest is
/// not a location. Host and path stay, except for a path with a URL that has a login
/// and for certain tokens. So another secret in a path segment is shown.
pub fn redact_url(raw: &str) -> String {
    if let Some(omitted) = omit_long(raw) {
        return omitted;
    }
    // Browsers drop these characters before they parse a URL.
    let raw = raw.trim_start_matches(|c: char| c <= ' ');
    let Some((scheme, rest)) = raw.split_once(':').filter(|(scheme, _)| scheme.len() <= 64) else {
        return if raw.is_empty() { "" } else { "…" }.into();
    };
    let scheme: String = scheme
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    match scheme.as_str() {
        "data" => return data_url(rest),
        "about" if matches!(rest, "blank" | "srcdoc") => return format!("about:{rest}"),
        "http" | "https" | "ws" | "wss" | "file" => {}
        "about" | "blob" | "chrome" | "chrome-error" | "chrome-extension" | "devtools" | "edge"
        | "filesystem" | "javascript" | "view-source" => return format!("{scheme}:…"),
        _ => return "(other scheme):…".into(),
    }
    // Enough for the printed part: every query value shrinks to one character.
    let rest: String = rest.chars().filter(|c| !c.is_control()).collect();
    let rest = if scheme == "file" {
        let slash = ['/', '\\'];
        let host = rest.strip_prefix(slash).and_then(|r| r.strip_prefix(slash));
        host.unwrap_or(&rest)
    } else {
        // Like browsers: `http:/user:pw@host` and `http:\\host` also name a host.
        rest.trim_start_matches(['/', '\\'])
    };
    let end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    let (authority, rest) = rest.split_at(end);
    let host = authority.rsplit('@').next().unwrap_or_default();
    // Not `host:port`: an unescaped `/`, `?` or `#` in a password ended the authority
    // early, and what is left of it would be printed.
    let port = match host.rfind(']') {
        Some(at) => &host[at + 1..],
        None => host.find(':').map_or("", |at| &host[at..]),
    };
    let digits = port.strip_prefix(':').unwrap_or(port);
    // Nor a login in which the characters around the password are encoded.
    let marks = |text: &[u8]| text.iter().filter(|b| b"@:/\\?#".contains(b)).count();
    let plain = marks(host.as_bytes());
    if !digits.bytes().all(|b| b.is_ascii_digit()) || any_decoded(host, |text| marks(text) > plain)
    {
        return format!("{scheme}://…");
    }
    let rest = rest.split('#').next().unwrap_or_default();
    let (path, query) = match rest.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (rest, None),
    };
    let path = redact_path(path);
    let mut out = format!("{scheme}://{host}");
    for (index, part) in path.split(';').enumerate() {
        if index == 0 {
            out.push_str(part);
            continue;
        }
        // A path parameter (`;jsessionid=…`) up to the next segment.
        let (param, tail) = part.split_at(part.find(['/', '\\']).unwrap_or(part.len()));
        out.push(';');
        out.push_str(&if param.contains('=') {
            pair(param)
        } else {
            param.to_owned()
        });
        out.push_str(tail);
    }
    if let Some(query) = query {
        out.push('?');
        let pairs: Vec<String> = query.split('&').take(URL_CHARS).map(pair).collect();
        out.push_str(&pairs.join("&"));
    }
    clip(&out, URL_CHARS)
}

/// `name=value` as `name=…`. Without a plain name the whole pair may be the secret.
fn pair(text: &str) -> String {
    let plain = |name: &str| {
        (1..=40).contains(&name.len())
            && !has_token(name.as_bytes())
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.[]$".contains(&b))
    };
    match text.split_once('=') {
        Some((name, _)) if plain(name) => format!("{name}=…"),
        _ if text.is_empty() => String::new(),
        _ => "…".into(),
    }
}

fn data_url(rest: &str) -> String {
    let Some((meta, payload)) = rest.split_once(',') else {
        return "data:…".into();
    };
    let kind = meta.split(';').next().unwrap_or_default().trim();
    let known = kind.split_once('/').is_some_and(|(top, sub)| {
        [
            "application",
            "audio",
            "font",
            "image",
            "model",
            "multipart",
            "text",
            "video",
        ]
        .contains(&top)
            && (1..=40).contains(&sub.len())
            && sub
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))
    });
    let kind = match kind {
        "" => "text/plain",
        kind if known => kind,
        _ => "(unknown type)",
    };
    format!("data:{kind} ({})", size(payload.len() as f64))
}

/// URLs inside other text, redacted like `redact_url`, plus userinfo and the values in
/// queries and fragments of relative URLs. Scripts can log a URL in any form that
/// browsers accept: with any number of slashes, backslashes, and tabs or line breaks,
/// which browsers drop, in the scheme, the slashes or the password.
///
/// URLs end at whitespace, `"`, `<`, `>` or a backtick, but a raw user name or password
/// can hold these, and `@`, too. Like browsers, this takes everything from the host's
/// place to the last `@` before the next `/`, `\`, `?` or `#` as a login. If one of
/// these characters is in it, the text may be ordinary and the host is not known, so
/// all of it becomes `…`. The login can also be in a URL inside another one, as in
/// `?next=URL`, or in one that is percent-encoded.
fn omit_long(text: &str) -> Option<String> {
    (text.len() > super::MAX_REDACTED)
        .then(|| format!("({} characters, too long to redact)", text.chars().count()))
}

// A final ']' can close an IPv6 host before it closes the surrounding text.
fn trim_url_punctuation(url: &str, start: usize) -> &str {
    let authority = url[start..]
        .split(['/', '\\', '?', '#'])
        .next()
        .unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    let bare = url.trim_end_matches(CLOSING);
    if let Some(address) = host.strip_prefix('[').and_then(|host| host.split_once(']')) {
        let closing = start + (authority.len() - host.len()) + address.0.len() + 2;
        if address.0.parse::<std::net::Ipv6Addr>().is_ok() && closing > bare.len() {
            return &url[..closing];
        }
    }
    // An unsigned JWT ends with a dot.
    if url[bare.len()..].starts_with('.') {
        let dotted = &url[..bare.len() + 1];
        let ends_in_token = |url: &str| {
            let segment = url.rsplit(['/', '\\']).next().unwrap_or_default();
            has_token(segment.as_bytes()) || any_decoded(segment, has_token)
        };
        if ends_in_token(dotted) && !ends_in_token(bare) {
            return dotted;
        }
    }
    bare
}

/// Where text that is too long can be cut so that its start is redacted in the same way
/// as in the whole text. URLs, tokens and encoded words end before whitespace, `"`, `<`,
/// `>` and a backtick; but line breaks and tabs can be inside a scheme, so they are not
/// used. Only a login can go on after such a character, up to an `@` before the next
/// `/`, `\`, `?` or `#`. So the whole text is searched for what comes first after the
/// cut.
fn safe_cut(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let (start, rest) = bytes.split_at_checked(super::MAX_REDACTED)?;
    let mut login = rest.iter().find(|b| b"@/\\?#".contains(b)) == Some(&b'@');
    for (at, byte) in start.iter().enumerate().skip(1).rev() {
        match byte {
            b'@' => login = true,
            b'/' | b'\\' | b'?' | b'#' => login = false,
            b' ' | b'"' | b'<' | b'>' | b'`' if !login => return Some(at),
            _ => {}
        }
    }
    None
}

/// `redact_text`, but of a text that is too long, the start is shown if there is a safe
/// place to cut it.
pub fn redact_start(text: &str) -> String {
    match safe_cut(text).filter(|_| text.len() > super::MAX_REDACTED) {
        Some(cut) => {
            let more = text[cut..].chars().count();
            let start = redact_text(&text[..cut]);
            format!("{start}… (+{more} characters, too long to redact)")
        }
        None => redact_text(text),
    }
}

pub fn redact_text(text: &str) -> String {
    if let Some(omitted) = omit_long(text) {
        return omitted;
    }
    static FOUND: OnceLock<Regex> = OnceLock::new();
    let found = FOUND.get_or_init(|| {
        // Schemes that need no slashes before the host. `ws` also ends ordinary words.
        const SPECIAL: &str = r"(?:h~t~t~p(?:~s)?|f~t~p|f~i~l~e|(?-u:\b)w~s(?:~s)?)~:";
        const OTHER: &str = r"[a-z][a-z0-9+.-]*:[/\\]{2}";
        const SLASHES: &str = r"[/\\](?:~[/\\])+";
        // All that can come before a login, and one that seems to end the URL.
        let start = format!(r"{SPECIAL}(?:~[/\\])*|{OTHER}|{SLASHES}");
        const LOGIN: &str = r#"[^/\\?#]*[\s"<>`][^/\\?#]*@[^\s"<>`]*"#;
        let pattern = [
            // A login that may go on after the URL seems to end (group 1), also in a URL
            // inside this one.
            r"(?i)((?:(?:",
            start.as_str(),
            r#"|(?:blob|javascript|filesystem|view-source|data):)[^\s"<>`]*?)?(?:"#,
            start.as_str(),
            ")",
            LOGIN,
            ")",
            // A URL.
            "|(?:(?:",
            SPECIAL,
            r"(?:~[/\\])+|",
            OTHER,
            ")|",
            SPECIAL,
            // Without slashes, only if there is something to hide: `http:500` stays.
            r#"[^\s"<>`]*?[@?#]"#,
            r"|(?:blob|javascript|filesystem|view-source):",
            r#"|data:[a-z0-9!$&^_.+%-]*[/;,])[^\s"<>`]*"#,
            // The start of a relative URL's query or fragment value (group 2), the value.
            // The value can hold a URL with such a login, too.
            r#"|([?&;#][a-z0-9_.\[\]$-]{1,40}=)(?:[^\s&"'<>`]*?(?:"#,
            start.as_str(),
            ")",
            LOGIN,
            r#"|[^\s&"'<>`]+)"#,
            // The slashes of a URL with userinfo (group 3), then the full URL.
            "|(",
            SLASHES,
            r#")[^\s"<>`/\\?#]+@[^\s"<>`]*"#,
        ];
        let pattern = pattern.concat().replace('~', r"[\t\n\r]*");
        Regex::new(&pattern).expect("constant regex")
    });
    let safe = found.replace_all(text, |found: &regex::Captures| {
        if let Some(name) = found.get(2) {
            let name = name.as_str();
            if has_token(name.as_bytes()) {
                return format!("{}…", &name[..1]);
            }
            return format!("{name}…");
        }
        if let Some(slashes) = found.get(3) {
            let url = &found[0];
            let bare = trim_url_punctuation(url, slashes.end() - slashes.start());
            let rest = bare.strip_prefix(slashes.as_str()).unwrap_or_default();
            let safe = redact_url(&format!("https:{rest}"));
            let safe = safe.strip_prefix("https://").unwrap_or(&safe);
            return format!("{}{safe}{}", slashes.as_str(), &url[bare.len()..]);
        }
        let url = &found[0];
        let start = url.find(':').map_or(0, |at| at + 1);
        let authority = url[start..].trim_start_matches(['/', '\\', '\t', '\n', '\r']);
        let bare = trim_url_punctuation(url, url.len() - authority.len());
        let safe = if found.get(1).is_none() {
            redact_url(bare)
        } else if url.starts_with(['/', '\\']) {
            let rest = url.trim_start_matches(['/', '\\', '\t', '\n', '\r']);
            let slashes = url[..url.len() - rest.len()].trim_end_matches(['\t', '\n', '\r']);
            format!("{slashes}…")
        } else {
            // This port is invalid, so only the scheme is printed.
            let scheme = url.split(':').next().unwrap_or_default();
            redact_url(&format!("{scheme}://:…"))
        };
        format!("{safe}{}", &url[bare.len()..])
    });
    let mut safe = redact_jwts(&redact_encoded(&safe));
    redact_tokens(&mut safe);
    safe
}

/// Bytes as `512 B`, `1.2 kB` or `3.4 MB`.
fn size(bytes: f64) -> String {
    if bytes < 1000.0 {
        format!("{bytes:.0} B")
    } else if bytes < 1_000_000.0 {
        format!("{:.1} kB", bytes / 1000.0)
    } else {
        format!("{:.1} MB", bytes / 1_000_000.0)
    }
}

/// A protocol enum value such as `Fetch` or `mixed-content`, never free text.
fn word(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|text| {
            (1..=60).contains(&text.len())
                && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        .map(str::to_owned)
}

/// The `net::ERR_…` code in an error text, whose other words may hold a URL.
fn net_error(text: &str) -> &str {
    let Some(start) = text.find("net::ERR_") else {
        return "failed";
    };
    let code = &text[start..];
    let end = code["net::".len()..]
        .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
        .map_or(code.len(), |at| at + "net::".len());
    &code[..end]
}

struct Row {
    method: String,
    url: String,
    kind: String,
    /// Monotonic seconds, like every time here.
    start: f64,
    /// False while a WebSocket has not sent its handshake, so `start` only sorts it.
    timed: bool,
    end: Option<f64>,
    status: Option<u64>,
    error: Option<String>,
    bytes: Option<f64>,
    /// Served without the network: `cached` or `service worker`.
    source: Option<&'static str>,
}

impl Row {
    fn failed(&self) -> bool {
        self.error.is_some() || self.status.is_some_and(|status| status >= 400)
    }

    fn respond(&mut self, response: &Value) {
        self.status = response["status"].as_u64();
        self.bytes = response["encodedDataLength"].as_f64();
        if response["fromServiceWorker"] == true {
            self.source = Some("service worker");
        } else if response["fromDiskCache"] == true || response["fromPrefetchCache"] == true {
            self.source = Some("cached");
        }
    }

    fn line(&self, redactor: Option<&super::flow::Redactor>) -> String {
        let mut state = Vec::new();
        state.extend(self.status.map(|status| status.to_string()));
        // After a 4xx or 5xx a load error only says that the body was dropped.
        if self.status.is_none_or(|status| status < 400) {
            state.extend(self.error.clone());
        }
        if state.is_empty() {
            state.push("pending".into());
        }
        let ended = self.end.is_some();
        let bytes = match (self.source, self.bytes) {
            (Some(source), _) => source.into(),
            (None, Some(bytes)) if ended && bytes >= 0.0 => size(bytes),
            _ => "-".into(),
        };
        let time = match self.end {
            Some(_) if !self.timed => "-".into(),
            Some(end) => format!("{:.0} ms", ((end - self.start) * 1000.0).max(0.0)),
            None if self.status.is_some() => "open".into(),
            None => "-".into(),
        };
        format!(
            "{} {} {} · {} · {bytes} · {time}",
            self.method,
            state.join(" "),
            super::flow::redact_field(redactor, &self.url),
            self.kind
        )
    }
}

/// The requests of one call. Only redacted, clipped fields of an event are stored.
#[derive(Default)]
pub struct Log {
    /// By arrival; events can arrive out of start order.
    rows: BTreeMap<u64, Row>,
    /// The row a request id currently writes to (a redirect moves on to a new row).
    current: HashMap<String, u64>,
    total: u64,
    untracked: u64,
    /// The latest time seen, for events that carry none.
    latest: f64,
}

impl Log {
    /// Take in one `Network.*` event. Unknown ids belong to requests from before.
    pub fn event(&mut self, event: &Value) {
        let params = &event["params"];
        let id = params["requestId"].as_str().unwrap_or_default();
        let at = params["timestamp"].as_f64();
        self.latest = self.latest.max(at.unwrap_or(0.0));
        match event["method"].as_str().unwrap_or_default() {
            "Network.requestWillBeSent" => {
                let at = at.unwrap_or(self.latest);
                let redirect = &params["redirectResponse"];
                if let Some(row) = self.row(id).filter(|_| redirect.is_object()) {
                    row.respond(redirect);
                    row.end = Some(at);
                }
                self.start(id, &params["request"], word(&params["type"]), at);
            }
            "Network.requestServedFromCache" => {
                if let Some(row) = self.row(id) {
                    row.source = Some("cached");
                }
            }
            "Network.responseReceived" => {
                if let Some(row) = self.row(id) {
                    let source = row.source;
                    row.respond(&params["response"]);
                    row.source = row.source.or(source);
                }
            }
            "Network.loadingFinished" => {
                let latest = self.latest;
                if let Some(row) = self.row(id) {
                    row.end = Some(at.unwrap_or(latest));
                    row.bytes = params["encodedDataLength"].as_f64();
                }
            }
            "Network.loadingFailed" => {
                let latest = self.latest;
                if let Some(row) = self.row(id) {
                    row.end = Some(at.unwrap_or(latest));
                    let code = net_error(params["errorText"].as_str().unwrap_or_default());
                    let detail = word(&params["corsErrorStatus"]["corsError"])
                        .map(|reason| format!("CORS {reason}"))
                        .or_else(|| {
                            word(&params["blockedReason"])
                                .map(|reason| format!("blocked: {reason}"))
                        });
                    row.error = Some(match detail {
                        Some(detail) => format!("{code} ({detail})"),
                        None if params["canceled"] == true && code == "net::ERR_ABORTED" => {
                            "canceled".into()
                        }
                        None => code.into(),
                    });
                }
            }
            // The handshake is the request; frames are never looked at.
            "Network.webSocketCreated" => {
                self.start(id, params, Some("WebSocket".into()), self.latest);
            }
            "Network.webSocketWillSendHandshakeRequest" => {
                if let (Some(row), Some(at)) = (self.row(id), at) {
                    row.start = at;
                    row.timed = true;
                }
            }
            "Network.webSocketHandshakeResponseReceived" => {
                let latest = self.latest;
                if let Some(row) = self.row(id) {
                    row.status = params["response"]["status"].as_u64();
                    row.end = Some(at.unwrap_or(latest));
                }
            }
            "Network.webSocketFrameError" => {
                let latest = self.latest;
                if let Some(row) = self.row(id) {
                    let text = params["errorMessage"].as_str().unwrap_or_default();
                    let refused = text
                        .split_once("Unexpected response code: ")
                        .and_then(|(_, code)| code.get(..3)?.parse().ok());
                    row.end = row.end.or(Some(at.unwrap_or(latest)));
                    match refused {
                        Some(status) if row.status.is_none() => {
                            row.status = Some(status);
                            if status < 400 {
                                row.error = Some("handshake refused".into());
                            }
                        }
                        _ => row.error = Some(net_error(text).into()),
                    }
                }
            }
            "Network.webSocketClosed" => {
                let latest = self.latest;
                if let Some(row) = self.row(id).filter(|row| row.end.is_none()) {
                    row.end = Some(at.unwrap_or(latest));
                    row.error = Some("closed before the handshake".into());
                }
            }
            _ => {}
        }
    }

    fn row(&mut self, id: &str) -> Option<&mut Row> {
        self.rows.get_mut(self.current.get(id)?)
    }

    /// `request` holds `url` and, except for a WebSocket, `method`.
    fn start(&mut self, id: &str, request: &Value, kind: Option<String>, start: f64) {
        let url = request["url"].as_str().unwrap_or_default();
        let kind = kind.unwrap_or_else(|| "Other".into());
        // The browser asks for a favicon on its own, as `console_line` says.
        if kind == "Other" && url.ends_with("/favicon.ico") {
            self.current.remove(id);
            return;
        }
        self.total += 1;
        let seq = self.total;
        if self.rows.len() >= MAX_TRACKED {
            let spare = self.rows.iter().rev().find(|(_, row)| {
                // An open WebSocket can still fail.
                row.end.is_some() && !row.failed() && row.kind != "WebSocket"
            });
            let Some(spare) = spare.map(|(&seq, _)| seq) else {
                self.untracked += 1;
                self.current.remove(id);
                return;
            };
            self.rows.remove(&spare);
            self.current.retain(|_, seq| *seq != spare);
        }
        let method = match request["method"].as_str() {
            // Scripts can send any text as the method.
            Some(method @ ("GET" | "HEAD" | "POST" | "PUT" | "DELETE" | "OPTIONS" | "PATCH")) => {
                method
            }
            Some(_) => "(custom)",
            None => "GET",
        };
        let row = Row {
            method: method.into(),
            url: redact_url(url),
            kind,
            start,
            timed: request["method"].is_string(),
            end: None,
            status: None,
            error: None,
            bytes: None,
            source: None,
        };
        self.rows.insert(seq, row);
        self.current.insert(id.into(), seq);
    }

    /// The section: failures first, then the rest, each in start order.
    pub fn lines(&self) -> Vec<String> {
        self.render(false, None)
    }

    pub(super) fn failure_lines(&self) -> Vec<String> {
        self.render(true, None)
    }

    pub(super) fn flow_lines(&self, redactor: &super::flow::Redactor) -> Vec<String> {
        self.render(false, Some(redactor))
    }

    fn render(&self, failures_only: bool, redactor: Option<&super::flow::Redactor>) -> Vec<String> {
        let mut rows: Vec<(&u64, &Row)> = self.rows.iter().collect();
        rows.sort_by(|(a_seq, a), (b_seq, b)| {
            b.failed()
                .cmp(&a.failed())
                .then(a.start.total_cmp(&b.start))
                .then(a_seq.cmp(b_seq))
        });
        let failed = rows.iter().filter(|(_, row)| row.failed()).count();
        let mut lines = vec![format!(
            "--- network: {}, {failed} failed ---",
            crate::search::plural(self.total as usize, "request")
        )];
        if failures_only {
            rows.truncate(failed);
        }
        lines.extend(
            rows.iter()
                .take(MAX_ROWS)
                .map(|(_, row)| row.line(redactor)),
        );
        let total = if failures_only {
            failed as u64 + self.untracked
        } else {
            self.total
        };
        let more = total - rows.len().min(MAX_ROWS) as u64;
        if more > 0 {
            let mut line = format!("(+{more} more");
            if self.untracked > 0 {
                line.push_str(&format!(
                    "; {} of them not tracked, so their failures are not counted",
                    self.untracked
                ));
            }
            line.push(')');
            lines.push(line);
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn urls_lose_everything_that_can_be_a_secret() {
        for (raw, safe) in [
            ("http://h/p", "http://h/p"),
            ("http://h", "http://h"),
            (
                "http://h:8080/p?a=S&b=&c[]=S#S",
                "http://h:8080/p?a=…&b=…&c[]=…",
            ),
            // A bare value, an odd name and an encoded `=` may be secrets themselves.
            ("http://h/?S", "http://h/?…"),
            ("http://h/?a%3DS=1&x y=2", "http://h/?…&…"),
            ("http://h/?", "http://h/?"),
            ("http://h/?next=http://u:S@x/?t=S", "http://h/?next=…"),
            ("http://h/#S?x=1", "http://h/"),
            ("http://u:S@h/p", "http://h/p"),
            ("http://u@S:S@h/p", "http://h/p"),
            ("HTTPS://u:S@[::1]:8443/p", "https://[::1]:8443/p"),
            // Forms that browsers repair before they parse.
            ("http:///u:S@h/p", "http://h/p"),
            ("http:\\\\u:S@h\\p", "http://h\\p"),
            (" \nht\ntp://u:S\n@h/p?a=S\n&b=S", "http://h/p?a=…&b=…"),
            // A raw delimiter in a password makes the URL invalid.
            ("http://u:S/S@h/p", "http://…"),
            ("http://u:S#S@h/p", "http://…"),
            ("http://u:S?S@h/p", "http://…"),
            (
                "http://h/a;jsessionid=S/b;v2?x=S",
                "http://h/a;jsessionid=…/b;v2?x=…",
            ),
            ("ws://h/s?token=S", "ws://h/s?token=…"),
            ("file:///C:/a@b/x.html?t=S#S", "file:///C:/a@b/x.html?t=…"),
            ("file://u:S@h/x", "file://h/x"),
            ("file:\\\\u:S@h\\x", "file://h\\x"),
            ("file:/C:/x?t=S", "file:///C:/x?t=…"),
            ("about:blank", "about:blank"),
            ("about:blank#S", "about:…"),
            ("blob:http://h/S", "blob:…"),
            ("javascript:S", "javascript:…"),
            ("view-source:http://h/?S", "view-source:…"),
            ("S-app:S", "(other scheme):…"),
            ("S", "…"),
            ("", ""),
            ("data:image/png;base64,SSSS", "data:image/png (4 B)"),
            ("data:,S", "data:text/plain (1 B)"),
            ("data:S/x;p=S,S", "data:(unknown type) (1 B)"),
            ("data:S", "data:…"),
            // A login in another URL in the path, also percent-encoded, once or more.
            ("http://h/http://u:S@x/?t=S", "http://h/…?t=…"),
            ("http://h/a/http:u:S@x/b", "http://h/…"),
            ("http://h\\http:\\u:S@x", "http://h/…"),
            ("http://h/http://u:S/S@x", "http://h/…"),
            ("http://h/in/http%3A%2F%2Fu%3AS%40x%2Fp", "http://h/…"),
            ("http://h/HTTP%3a%2f%2fS%40x", "http://h/…"),
            ("http://h/http%3A%2F%2Fu%3AS%2FS%40x", "http://h/…"),
            ("http://h/ht%0Atp%3Au%3AS%40x", "http://h/…"),
            ("http://h/%2F%2Fu:S%40x;a=S", "http://h/…"),
            ("http://h/http%253A%252F%252Fu%253AS%2540x/", "http://h/…"),
            ("http://h/%25%32%46/u%3AS%40x", "http://h/…"),
            ("file:///C:/http%3A%2F%2Fu%3AS%40x", "file:///…"),
            // Encoded too often to be sure.
            ("http://h/%25252525252525", "http://h/…"),
            // In the place of the host.
            ("http://u%3AS%40h/p", "http://…"),
            ("http://u%253AS%2540h/p", "http://…"),
            ("http://S%40h", "http://…"),
            (
                "http://[fe80::1%25eth0]:80/p",
                "http://[fe80::1%25eth0]:80/p",
            ),
            // Ordinary paths.
            (
                "http://h/react@18/a%20b%25.js",
                "http://h/react@18/a%20b%25.js",
            ),
            ("http://h/@scope%2Fpkg", "http://h/@scope%2Fpkg"),
            ("http://h/http://x:80/@me/p", "http://h/http://x:80/@me/p"),
            (
                "http://h/http%3A%2F%2Fx%3A80%2Fp",
                "http://h/http%3A%2F%2Fx%3A80%2Fp",
            ),
            ("http://h/a.js:1:2", "http://h/a.js:1:2"),
        ] {
            assert_eq!(redact_url(raw), safe, "{raw}");
            // Text that was redacted already stays as it is.
            if !safe.starts_with("data:") {
                assert_eq!(redact_text(&redact_url(raw)), safe, "{raw}");
            }
        }
        let long = redact_url(&format!(
            "http://h/{}?k={}",
            "p".repeat(190),
            "S".repeat(500)
        ));
        assert_eq!(long, format!("http://h/{}?…", "p".repeat(190)));
        let long = redact_url(&format!("http://h/{}", "é".repeat(500)));
        assert_eq!(long.chars().count(), URL_CHARS + 1);
    }

    #[test]
    fn only_certain_tokens_in_a_path_are_hidden() {
        let (short, long) = ("aB3x".repeat(4), "aB3x".repeat(10));
        for token in [
            format!("ghp_{long}"),
            format!("github_pat_{long}_{long}"),
            format!("glpat-{long}"),
            format!("npm_{}", &long[..36]),
            format!("sk_live_{short}"),
            format!("AKIA{}", short.to_uppercase()),
            format!("xoxb-1234567890-{short}"),
            format!("bot123456789:{}", &long[..35]),
            format!("123456789:{}", &long[..35]),
            "eyJhbGciOiJIUzI1NiJ9.eyJ4IjoxfQ.sig".into(),
            "e30.eA.sig".into(),
            "eyJhbGciOiJub25lIn0.e30.".into(),
            "eyJlbmMiOiJBMjU2R0NNIn0..a.b.c".into(),
            format!("sk-proj-{long}"),
        ] {
            for (raw, safe) in [
                (format!("http://h/a/{token}/b"), "http://h/a/…/b"),
                (format!("http://h/{token}"), "http://h/…"),
                (format!("http://h/{token}?t=S"), "http://h/…?t=…"),
                (format!("http://h/a%2F{token}"), "http://h/…"),
                (format!("http://h\\{token}\\b"), "http://h\\…\\b"),
            ] {
                assert_eq!(redact_url(&raw), safe, "{raw}");
                assert_eq!(redact_text(&raw), safe, "{raw}");
            }
        }
        for same in [
            "http://h/3f2b8c1e-9d47-4c1b-8a55-0123456789ab",
            "http://h/e83c5163316f89bfbde7d9ab23ca2e25604af290/a.js",
            "http://h/sk-learn-tutorial-2023-with-a-very-long-name",
            "http://h/assets/index-Bx3kQ9aZ.js",
            "http://h/ghp_notes.md",
            "http://h/npm_config",
            "http://h/eyJhbGciOi.txt",
            "http://h/eyJxYWJjZGVm.txt.sig",
        ] {
            assert_eq!(redact_url(same), same);
        }
    }

    #[test]
    fn encoded_logins_inside_text_are_hidden() {
        for (raw, safe) in [
            ("GET /in/http%3A%2F%2Fu%3AS%40x%2Fp 404", "GET … 404"),
            ("to 'http%3A%2F%2Fu%3AS'S%40x'.", "to '…'."),
            ("(http%253A%252F%252Fu%253AS%2540x)\tend", "(…)\tend"),
            ("{\"to\":\"%2F%2Fu%3AS%40x\"}", "{\"to\":\"…\"}"),
            ("http://h/http%3A%2F%2Fu%3AS%40x, end", "http://h/…, end"),
            ("http%3A//u:S@x/ end", "http%3A//x/ end"),
            ("é%20http%3A%2F%2Fu%3AS%40x%2Fé é", "… é"),
        ] {
            assert_eq!(redact_text(raw), safe, "{raw}");
            assert_eq!(redact_text(safe), safe, "{raw}");
        }
        for same in [
            "loaded /a%20b/c@1.js, 100%25 done",
            "to http%3A%2F%2Fx%3A80%2Fp, mailto:a%40b.c",
            "100% of a%b and %zz, %, %4",
        ] {
            assert_eq!(redact_text(same), same);
        }
    }

    #[test]
    fn urls_inside_text_are_redacted() {
        for (raw, safe) in [
            (
                "Access to fetch at 'http://u:S@h/p?a=S' from origin 'http://h' failed",
                "Access to fetch at 'http://h/p?a=…' from origin 'http://h' failed",
            ),
            (
                "Error: x\n    at f (https://h/app.js?v=S:1:2)",
                "Error: x\n    at f (https://h/app.js?v=…)",
            ),
            ("GET /api?token=S&b=S 404", "GET /api?token=…&b=… 404"),
            ("img data:image/png;base64,SS.", "img data:image/png (2 B)."),
            ("open blob:http://h/S now", "open blob:… now"),
            ("nothing: here, a=b", "nothing: here, a=b"),
            ("(http://[::1])", "(http://[::1])"),
            ("[http://[::1]]", "[http://[::1]]"),
            ("(http://[::1]:80/a#secret).", "(http://[::1]:80/a)."),
            ("(http://[::1]/a).", "(http://[::1]/a)."),
            (r"(\\u:pw@[::1]\cb?bare#TOKEN)", r"(\\[::1]\cb?…)"),
            ("//u:pw@h/cb#TOKEN", "//h/cb"),
            ("// ordinary comment", "// ordinary comment"),
        ] {
            assert_eq!(redact_text(raw), safe);
        }
    }

    #[test]
    fn redaction_bounds_adversarial_input_without_printing_a_prefix() {
        let limit = super::super::MAX_REDACTED;
        let text = "http:abc".repeat(limit / "http:abc".len());
        assert_eq!(text.len(), limit);
        assert_eq!(redact_text(&text), text);
        let over = format!("{text}@h");
        let omitted = format!("({} characters, too long to redact)", limit + 2);
        assert_eq!(redact_text(&over), omitted);
        assert_eq!(redact_url(&over), omitted);
    }

    #[test]
    fn the_start_of_a_long_text_is_redacted_as_in_the_whole_text() {
        let limit = super::super::MAX_REDACTED;
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJ4IjoxfQ.sig";
        let fill = |end: &str| format!("failed {}{end}", "x ".repeat((limit - 20) / 2));
        for (middle, shown) in [
            // Each one goes on after the limit.
            (format!("{}{jwt}", "a".repeat(30)), true),
            (format!("//h/{}?t=SECRET", "p".repeat(30)), true),
            (format!("http://h/{}/{jwt}", "p".repeat(30)), true),
            (format!("http%3A%2F%2FSECRET{}", "%41%40h".repeat(9)), true),
            // Only a later `@` shows that these are logins.
            (format!("http://u:SECRET {}SECRET@h", "b ".repeat(30)), true),
            (format!("ht\ntp://SECRET {}SECRET@h", "b ".repeat(9)), true),
            // Without a `/` before it, the login could be all of the text.
            (format!("http:SECRET {}SECRET@h", "b ".repeat(30)), false),
            (format!("{}@h/", "b ".repeat(3 * limit)), false),
        ] {
            let text = fill(&format!("{middle} and {}", "more ".repeat(20)));
            assert!(text.len() > limit);
            let safe = redact_start(&text);
            assert!(!safe.contains("SECRET") && !safe.contains("eyJ"), "{safe}");
            assert_eq!(safe.starts_with("failed x x "), shown, "{middle}");
            assert!(safe.ends_with(" characters, too long to redact)"), "{safe}");
            if let Some(cut) = safe_cut(&text).filter(|_| shown) {
                let more = text[cut..].chars().count();
                let start = redact_text(&text[..cut]);
                let note = format!("… (+{more} characters, too long to redact)");
                assert_eq!(safe, start + &note);
            }
        }

        // A login and a token in the part that is shown.
        let long = "é ".repeat(limit);
        let text = format!("GET http://u:my S@h/ {jwt} {long}");
        assert!(redact_start(&text).starts_with("GET http://… … é é "));
        // No place to cut, also because line breaks can be inside a scheme.
        for text in ["é".repeat(limit), "h\n".repeat(limit)] {
            let omitted = format!("({} characters, too long to redact)", text.chars().count());
            assert_eq!(redact_start(&text), omitted);
        }
        // Text up to the limit is complete.
        for length in [0, 1, limit] {
            let text = " ".repeat(length);
            assert_eq!(redact_start(&text), text);
        }
    }

    #[test]
    fn jwts_in_plain_text_are_hidden() {
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJ4IjoxfQ.sig";
        for (raw, safe) in [
            (format!("token {jwt}, sent"), "token …, sent"),
            (format!("Bearer {jwt}"), "Bearer …"),
            (format!("{{\"jwt\":\"{jwt}\"}}"), "{\"jwt\":\"…\"}"),
            (format!("jwt={jwt}\nnext"), "jwt=…\nnext"),
            (format!("id-{jwt}"), "…"),
            (format!("a\\n{jwt}"), "a\\…"),
            (format!("auth.{jwt}"), "…"),
            ("eyJhbGciOiJub25lIn0.e30. done".into(), "… done"),
            ("eyJlbmMiOiJBMjU2R0NNIn0..a.b.c".into(), "…"),
        ] {
            assert_eq!(redact_text(&raw), safe, "{raw}");
            assert_eq!(redact_text(safe), safe, "{raw}");
        }
        for same in [
            "app.module.js 1.2.3 www.example.com ... a..b",
            "eyJxYWJjZGVm.txt.sig and eyJ.a.b",
            "eyJhbGciOiJIUzI1NiJ9 is a header",
        ] {
            assert_eq!(redact_text(same), same);
        }
    }

    #[test]
    fn known_tokens_are_hidden_in_parameter_names_and_encoded_words() {
        let token = format!("ghp_{}", "a".repeat(36));
        assert_eq!(redact_url(&format!("http://h/?{token}=1")), "http://h/?…");
        assert_eq!(redact_text(&format!("/p?{token}=1")), "/p?…");
        assert_eq!(
            redact_text(&format!("GET /p/%67{} finished", &token[1..])),
            "GET … finished"
        );
    }

    #[test]
    fn known_tokens_in_plain_text_keep_their_delimiters() {
        let github = format!("ghp_{}", "a".repeat(36));
        let npm = format!("npm_{}", "b".repeat(36));
        let text = format!("é: [{github},{npm}] & ({github})");
        assert_eq!(redact_text(&text), "é: […,…] & (…)");
        let name = "sk-a-long-ordinary-component-name-with-dashes";
        assert_eq!(redact_text(name), name);
    }

    /// Each form was checked against `new URL(form, base)` in Edge.
    #[test]
    fn urls_in_every_form_browsers_accept_are_redacted() {
        for (raw, safe) in [
            // Any number of slashes and backslashes, also none.
            ("http:/u:S@h/", "http://h/"),
            ("http:\\u:S@h/", "http://h/"),
            ("http:\\/\\u:S@h\\p?S", "http://h\\p?…"),
            ("HTTPS:////u:S@h/p", "https://h/p"),
            ("https:u:S@h:8080/p", "https://h:8080/p"),
            ("ws:/u:S@h/ wss:u:S@h/", "ws://h/ wss://h/"),
            ("ftp:/u:S@h/ ftp:u:S@h", "(other scheme):… (other scheme):…"),
            ("foo://u:S@h/", "(other scheme):…"),
            ("http:/h?S http:h#S", "http://h?… http://h"),
            ("(http:/u:S@h/), 'http:u:S@h'.", "(http://h/), 'http://h'."),
            ("file:\\\\u:S@h\\x", "file://h\\x"),
            // Tabs and line breaks, which browsers drop.
            ("ht\ntp:/u:S@h/", "http://h/"),
            ("http\r\n:/u:S@h/", "http://h/"),
            ("http:\n/\t/u:S@h/ x", "http://h/ x"),
            ("http://u:S\nS@h/ x", "http://… x"),
            // Characters in a password that would end a URL elsewhere.
            ("http://u:my S@h/ x", "http://… x"),
            ("http:/u:S\"S@h/", "http://…"),
            ("http://u:S<S>@h/", "http://…"),
            ("http://u:S`S@h/", "http://…"),
            ("http://a@b:S@h/", "http://h/"),
            // Without a scheme.
            ("//u:S@h/p?t=S", "//h/p?t=…"),
            ("at '//S@h'", "at '//h'"),
            ("/\\u:S@h/p \\/u:S@h", "/\\h/p \\/h"),
            ("///a@b:S@h/p", "///h/p"),
            ("/\t/u:S@h/", "/\t/h/"),
            ("/cb#access_token=S&b=S", "/cb#access_token=…&b=…"),
            // Any media type.
            ("data:x-a,SS", "data:(unknown type) (2 B)"),
            ("data:9/x,SS", "data:(unknown type) (2 B)"),
            ("data:%74ext/plain,SS", "data:(unknown type) (2 B)"),
        ] {
            assert_eq!(redact_text(raw), safe, "{raw}");
            assert_eq!(redact_text(safe), safe, "{raw}");
        }
        for same in [
            "GET http://localhost:8080 failed, retry later; see /help or admin@corp.com",
            "http: 404, https:443 and ws:1",
            r"open C:\app\a.js, c:/app/b.js and path:/usr/bin",
            "rows:/a news:b@c",
            "see http://h:3000/ or mail a@b.c",
            r#"{"url":"http://h:3000/","mail":"a@b.c"}"#,
            "mail a@b.c, see http://h:3000, http://[::1]:80 (http://h:80)",
            "at f (http://h/a.js:1:2)\nat g@http://h/b.js:3:4",
            "//h/react@18 and // a comment",
        ] {
            assert_eq!(redact_text(same), same);
        }
    }

    /// `new URL` takes the text up to the last `@` before the next `/`, `?` or `#` as the
    /// login, so ordinary text there looks the same as a password.
    #[test]
    fn text_that_could_be_a_password_is_hidden_and_no_host_is_made_up() {
        for (raw, safe) in [
            (
                "server http://example.com:8080x listening; user root@box",
                "server http://…",
            ),
            (
                "GET http://localhost:${port} failed; contact admin@corp.com for help",
                "GET http://… for help",
            ),
            ("(http://h:8080! failed; a@b.c), then", "(http://…), then"),
            // The last `@` ends the password, not the first.
            ("http://u:my S@S S@h/p?t=S x", "http://… x"),
            ("http://u:S@S S@h/ x", "http://… x"),
            ("http://u:S@S\r\nS@h/ x", "http://… x"),
            ("http://u:1@S\"S@h x", "http://… x"),
            ("http://u:.S@S S@h x", "http://… x"),
            ("http://me@b.c:my S@h/ x", "http://… x"),
            ("http:u:S@S S@h/ x", "http://… x"),
            ("WSS:\\\\u:my\tS@h\\p x", "wss://… x"),
            ("foo://u:S@S S@h/ x", "(other scheme):… x"),
            ("//u:S@S S@h/ x", "//… x"),
            // Here no later `@` can end the password, so the text stays.
            ("http://u:S@h/ failed; a@b.c", "http://h/ failed; a@b.c"),
            ("http://u:S@h?S failed; a@b.c", "http://h?… failed; a@b.c"),
            (
                "http://u:S@h failed, try again",
                "http://h failed, try again",
            ),
            (
                "http://h:80x failed; a/b a@b.c",
                "http://… failed; a/b a@b.c",
            ),
            // A password can start with anything, also after digits.
            ("http://u: S@h/ x", "http://… x"),
            ("http://u:\"S S@h/ x", "http://… x"),
            ("http://u:12 S@h/ x", "http://… x"),
            ("http://u:12,S S@h/ x", "http://… x"),
            ("http://u:12\nS@h/ x", "http://… x"),
            ("http://u:'S`S@h/ x", "http://… x"),
            ("http://u:1\u{1b}[0mS S@h/ x", "http://… x"),
            ("http://h:80 is up; mail a@b.c now", "http://… now"),
            ("http://u@h:80 failed; a@b.c", "http://…"),
            // So can a user name, and there may be no password.
            ("http://S S:S@h/ x", "http://… x"),
            ("http://S\"S<S>@h/ x", "http://… x"),
            ("http:// S@h/ x", "http://… x"),
            ("foo://S S@h/ x", "(other scheme):… x"),
            // Without slashes or without a scheme.
            ("http:S S@h/ x", "http://… x"),
            ("https:u:1 S@h/ x", "https://… x"),
            ("//u:S S@h/ x", "//… x"),
            ("\\\\S S@h/ x", "\\\\… x"),
            // In a URL inside another one.
            ("to https://h/in?to=https://u:my S@h/ x", "to https://… x"),
            ("http://h/http://u:my S@h/ x", "http://… x"),
            ("view-source:http://u:my S@h/ x", "view-source:… x"),
            ("blob:http://u:my S@h/ x", "blob:… x"),
            ("data: for a@b.c now", "data: for a@b.c now"),
            ("GET /in?a=1&to=//u:my S@h/ x", "GET /in?a=…&to=… x"),
            ("GET /in?to=a&http:u:my S@h/ x", "GET /in?to=…&http://… x"),
            // An inner URL that has ended hides nothing after it.
            (
                "http://h/in?to=http://h/ failed; a@b.c",
                "http://h/in?to=… failed; a@b.c",
            ),
            ("// a@b.c and //@scope/pkg", "//… and //@scope/pkg"),
        ] {
            assert_eq!(redact_text(raw), safe, "{raw}");
            assert_eq!(redact_text(safe), safe, "{raw}");
        }
    }

    #[test]
    fn a_line_break_in_a_password_does_not_cut_off_the_login() {
        let event = json!({"method": "Runtime.exceptionThrown", "params": {
            "exceptionDetails": {"exception": {"description":
                "TypeError: cannot fetch http://u:12\nS@h/p\n    at f (http://h/a.js:1:2)"}}}});
        let line = super::super::console_line(&event, true).unwrap();
        assert_eq!(line, "exception: TypeError: cannot fetch http://…");
    }

    fn log(events: &[Value]) -> Vec<String> {
        let mut log = Log::default();
        for event in events {
            log.event(event);
        }
        log.lines()
    }

    fn event(method: &str, id: &str, at: f64, mut params: Value) -> Value {
        params["requestId"] = json!(id);
        params["timestamp"] = json!(at);
        json!({"method": format!("Network.{method}"), "params": params})
    }

    fn sent(id: &str, at: f64, url: &str, kind: &str) -> Value {
        let request = json!({"url": url, "method": "GET", "postData": "SECRET",
            "headers": {"Authorization": "SECRET", "Cookie": "SECRET"}});
        event(
            "requestWillBeSent",
            id,
            at,
            json!({"request": request, "type": kind}),
        )
    }

    #[test]
    fn rows_put_failures_first_and_then_start_order() {
        let mut redirect = sent("r", 1.030, "http://h/to?t=SECRET", "Image");
        redirect["params"]["redirectResponse"] =
            json!({"status": 302, "encodedDataLength": 160, "url": "SECRET"});
        let mut custom = sent("c", 1.075, "http://h/custom", "Fetch");
        custom["params"]["request"]["method"] = json!("SECRET");
        let cached = json!({"response": {"status": 200, "fromDiskCache": true,
            "encodedDataLength": 0}});
        let ok = json!({"response": {"status": 200, "statusText": "SECRET",
            "headers": {"Set-Cookie": "SECRET"}, "encodedDataLength": 100}});
        let missing = json!({"response": {"status": 404, "encodedDataLength": 138}});
        let lines = log(&[
            // The end of a request from before this call.
            event(
                "loadingFailed",
                "old",
                0.9,
                json!({"errorText": "net::ERR_FAILED"}),
            ),
            sent("late", 1.090, "blob:http://h/SECRET", "Script"),
            sent("doc", 1.0, "http://u:SECRET@h/?t=SECRET#SECRET", "Document"),
            event("responseReceived", "doc", 1.02, ok.clone()),
            event(
                "loadingFinished",
                "doc",
                1.0254,
                json!({"encodedDataLength": 1524}),
            ),
            sent("r", 1.010, "http://h/from", "Image"),
            redirect,
            event("responseReceived", "r", 1.04, missing.clone()),
            event(
                "loadingFinished",
                "r",
                1.05,
                json!({"encodedDataLength": 152}),
            ),
            sent("css", 1.005, "http://h/a.css", "Stylesheet"),
            event("responseReceived", "css", 1.02, missing),
            event(
                "loadingFailed",
                "css",
                1.021,
                json!({"errorText": "net::ERR_ABORTED", "canceled": true}),
            ),
            sent("cut", 1.06, "http://h/cut", "Fetch"),
            event("responseReceived", "cut", 1.07, ok.clone()),
            event(
                "loadingFailed",
                "cut",
                1.08,
                json!({"errorText": "net::ERR_CONTENT_LENGTH_MISMATCH at http://h/?SECRET"}),
            ),
            sent("cors", 1.07, "http://x/", "Fetch"),
            event(
                "loadingFailed",
                "cors",
                1.08,
                json!({"errorText": "net::ERR_FAILED",
                "corsErrorStatus": {"corsError": "MissingAllowOriginHeader", "failedParameter": "SECRET"}}),
            ),
            custom,
            event(
                "loadingFailed",
                "c",
                1.08,
                json!({"errorText": "SECRET", "blockedReason": "csp"}),
            ),
            sent("abort", 1.08, "http://h/abort", "Fetch"),
            event(
                "loadingFailed",
                "abort",
                1.09,
                json!({"errorText": "net::ERR_ABORTED", "canceled": true}),
            ),
            sent("cache", 1.1, "http://h/c.png", "Image"),
            event("responseReceived", "cache", 1.101, cached),
            event(
                "loadingFinished",
                "cache",
                1.1022,
                json!({"encodedDataLength": 50}),
            ),
            sent("memory", 1.2, "http://h/m.png", "Image"),
            event("requestServedFromCache", "memory", 1.2, json!({})),
            event("responseReceived", "memory", 1.2, ok.clone()),
            event(
                "loadingFinished",
                "memory",
                1.2,
                json!({"encodedDataLength": 0}),
            ),
            sent("sse", 1.3, "http://h/sse", "EventSource"),
            event("responseReceived", "sse", 1.31, ok),
            sent("hang", 1.4, "http://h/hang", "Fetch"),
            sent("icon", 1.5, "http://h/favicon.ico", "Other"),
            event(
                "loadingFailed",
                "icon",
                1.6,
                json!({"errorText": "net::ERR_FAILED"}),
            ),
        ]);
        assert_eq!(
            lines,
            [
                "--- network: 13 requests, 6 failed ---",
                "GET 404 http://h/a.css · Stylesheet · 138 B · 16 ms",
                "GET 404 http://h/to?t=… · Image · 152 B · 20 ms",
                "GET 200 net::ERR_CONTENT_LENGTH_MISMATCH http://h/cut · Fetch · 100 B · 20 ms",
                "GET net::ERR_FAILED (CORS MissingAllowOriginHeader) http://x/ · Fetch · - · 10 ms",
                "(custom) failed (blocked: csp) http://h/custom · Fetch · - · 5 ms",
                "GET canceled http://h/abort · Fetch · - · 10 ms",
                "GET 200 http://h/?t=… · Document · 1.5 kB · 25 ms",
                "GET 302 http://h/from · Image · 160 B · 20 ms",
                "GET pending blob:… · Script · - · -",
                "GET 200 http://h/c.png · Image · cached · 2 ms",
                "GET 200 http://h/m.png · Image · cached · 0 ms",
                "GET 200 http://h/sse · EventSource · - · open",
                "GET pending http://h/hang · Fetch · - · -",
            ]
        );
    }

    #[test]
    fn web_sockets_show_their_handshake_only() {
        let open = |id: &str| {
            json!({"method": "Network.webSocketCreated",
                "params": {"requestId": id, "url": format!("ws://h/{id}?t=SECRET")}})
        };
        let error = |text: &str| json!({ "errorMessage": text });
        let lines = log(&[
            sent("doc", 1.0, "http://h/", "Document"),
            open("ok"),
            event(
                "webSocketWillSendHandshakeRequest",
                "ok",
                2.0,
                json!({"request": {"headers": {"Cookie": "SECRET"}}}),
            ),
            event(
                "webSocketHandshakeResponseReceived",
                "ok",
                2.004,
                json!({"response": {"status": 101, "headersText": "SECRET"}}),
            ),
            event(
                "webSocketFrameReceived",
                "ok",
                2.1,
                json!({"response": {"payloadData": "SECRET"}}),
            ),
            event("webSocketClosed", "ok", 2.2, json!({})),
            open("refused"),
            event(
                "webSocketWillSendHandshakeRequest",
                "refused",
                3.0,
                json!({}),
            ),
            event(
                "webSocketFrameError",
                "refused",
                3.005,
                error("Error during WebSocket handshake: Unexpected response code: 403"),
            ),
            event("webSocketClosed", "refused", 3.006, json!({})),
            open("dead"),
            event(
                "webSocketFrameError",
                "dead",
                4.0,
                error("Error in connection establishment: net::ERR_CONNECTION_REFUSED"),
            ),
            open("gone"),
            event("webSocketClosed", "gone", 5.0, json!({})),
            open("waiting"),
        ]);
        assert_eq!(
            lines,
            [
                "--- network: 6 requests, 3 failed ---",
                "GET 403 ws://h/refused?t=… · WebSocket · - · 5 ms",
                "GET net::ERR_CONNECTION_REFUSED ws://h/dead?t=… · WebSocket · - · -",
                "GET closed before the handshake ws://h/gone?t=… · WebSocket · - · -",
                "GET pending http://h/ · Document · - · -",
                "GET 101 ws://h/ok?t=… · WebSocket · - · 4 ms",
                "GET pending ws://h/waiting?t=… · WebSocket · - · -",
            ]
        );
    }

    #[test]
    fn a_flood_stays_bounded_and_keeps_failures() {
        let mut log = Log::default();
        for index in 0..10_000u32 {
            let (id, at) = (format!("r{index}"), f64::from(index));
            log.event(&sent(&id, at, &format!("http://h/{index}"), "Fetch"));
            let end = json!({"encodedDataLength": 1});
            log.event(&event("loadingFinished", &id, at, end));
        }
        log.event(&sent("bad", 1e6, "http://h/bad", "Fetch"));
        log.event(&event(
            "loadingFailed",
            "bad",
            1e6,
            json!({"errorText": "net::ERR_FAILED"}),
        ));
        assert_eq!(
            (log.rows.len(), log.current.len()),
            (MAX_TRACKED, MAX_TRACKED)
        );
        let lines = log.lines();
        assert_eq!(lines.len(), 1 + MAX_ROWS + 1);
        assert_eq!(lines[0], "--- network: 10001 requests, 1 failed ---");
        assert!(lines[1].starts_with("GET net::ERR_FAILED http://h/bad "));
        assert!(lines[2].contains(" http://h/0 "), "{}", lines[2]);
        assert_eq!(lines[MAX_ROWS + 1], "(+8001 more)");

        // Nothing can make room for more when every request is still pending.
        let mut log = Log::default();
        for index in 0..MAX_TRACKED + 5 {
            log.event(&sent(&format!("r{index}"), 1.0, "http://h/", "Fetch"));
        }
        assert_eq!(
            (log.rows.len(), log.current.len()),
            (MAX_TRACKED, MAX_TRACKED)
        );
        assert_eq!(
            log.lines().last().unwrap(),
            "(+2005 more; 5 of them not tracked, so their failures are not counted)"
        );
    }
}
