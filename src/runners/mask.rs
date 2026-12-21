use super::*;

/// `text` with tokens of well-known formats hidden.
pub(super) fn mask_tokens(text: &str) -> std::borrow::Cow<'_, str> {
    static TOKENS: OnceLock<Regex> = OnceLock::new();
    // Each token starts with one of these. The pattern takes about 10 ms to compile, longer than
    // most logs take to summarize, so text without them stops first.
    const STARTS: [&str; 15] = [
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "ghr_",
        "github_pat_",
        "glpat-",
        "sk_",
        "sk-",
        "AKIA",
        "ASIA",
        "xox",
        "npm_",
        "eyJ",
        "-----BEGIN ",
    ];
    if !STARTS.iter().any(|start| text.contains(start)) {
        return std::borrow::Cow::Borrowed(text);
    }
    let tokens = TOKENS.get_or_init(|| {
        Regex::new(concat!(
            r"(gh[pousr]_)[A-Za-z0-9]{16,}|(github_pat_|glpat-)[\w-]{10,}",
            r"|\b(?:(sk_(?:live|test)_)\w{8,}|(sk[_-])[\w-]{16,}|(AKIA|ASIA)[A-Z0-9]{12,}",
            r"|(xox[a-z]-)[\w-]{8,}|(npm_)[A-Za-z0-9]{20,}|(eyJ)[\w-]{8,}\.[\w.-]+)",
            r"|(?m:(-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----)",
            r".*?(?:-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----|$))",
        ))
        .expect("token formats")
    });
    tokens.replace_all(text, |found: &Captures| {
        let kept = found.iter().skip(1).flatten().next();
        let kept = kept.map_or("", |m| m.as_str());
        // `sk-` and `sk_` also start ordinary names; keys have digits in them.
        if matches!(kept, "sk-" | "sk_") && !found[0].contains(|c: char| c.is_ascii_digit()) {
            found[0].to_owned()
        } else {
            format!("{kept}***")
        }
    })
}

/// Whether `text` opens a private key block that it does not close.
pub(super) fn opens_private_key(text: &str) -> bool {
    text.rfind("-----BEGIN ")
        .is_some_and(|at| text[at..].contains("PRIVATE KEY") && !text[at..].contains("-----END "))
}

/// Step output (`0.123 text`) with credentials hidden, also in private key blocks of several
/// lines; `None` when such a block holds anything else or never ends.
pub(super) fn mask_output(lines: &[&str]) -> Option<Vec<String>> {
    static BODY: OnceLock<Regex> = OnceLock::new();
    let body = BODY.get_or_init(|| {
        Regex::new(r"^(?:[A-Za-z0-9+/=]*|(?:Proc-Type|DEK-Info|Version|Comment): .*)$")
            .expect("private key line")
    });
    let mut open = false;
    let mut out = Vec::new();
    for line in lines {
        let text = line.split_once(' ').map_or("", |(_, text)| text);
        if !open {
            open = opens_private_key(text);
            out.push(mask(text));
        } else if text.contains("-----END ") {
            open = false;
            out.push("***".to_owned());
        } else if body.is_match(text.trim()) && !hit(text) {
            out.push("***".to_owned());
        } else {
            return None;
        }
    }
    (!open).then_some(out)
}

/// A value in double, escaped double or single quotes; a missing closing quote means the rest.
const QUOTED: &str = r#"\\".*?(?:\\"|$)|"(?:\\.|[^"\\])*(?:"|\\?$)|'[^']*(?:'|$)"#;

fn quoted_re() -> &'static Regex {
    static VALUE: OnceLock<Regex> = OnceLock::new();
    VALUE.get_or_init(|| Regex::new(&format!("^(?:{QUOTED})")).expect("quoted value"))
}

/// A quoted or bare value, with quoted parts inside it (`ab"c d"e`). It never starts with a
/// character that ends a word or makes another operator (`==`, `=>`).
fn value_re() -> &'static Regex {
    static VALUE: OnceLock<Regex> = OnceLock::new();
    VALUE.get_or_init(|| {
        let first = r#"(?:\\[^"'\s]|[^\s"'`\\=>&|;<,)\]}])"#;
        let rest = r#"(?:\\[^"']|[^\s"'`\\])*"#;
        let part = r#"[^\s"',;:)\]}&|<>\\]"#;
        Regex::new(&format!(
            r#"^(?:{QUOTED}|{first}{rest}(?:(?:"{part}[^"]*"|'{part}[^']*'|\\?["']{part}){rest})*)"#
        ))
        .expect("value")
    })
}

/// Whether a variable, option or header called `name` holds a credential. The word may be a
/// part of the name (`apiKey`, `PGPASSWORD`) but not of an ordinary word (`author`, `monkey`).
pub(super) fn secret_name(name: &str) -> bool {
    static CAMEL: OnceLock<Regex> = OnceLock::new();
    static ORDINARY: OnceLock<Regex> = OnceLock::new();
    let name = CAMEL
        .get_or_init(|| Regex::new("([a-z0-9])([A-Z])").expect("camel case"))
        .replace_all(name, "${1} ${2}")
        .replace(['_', '-', '.'], " ")
        .to_lowercase();
    let name = ORDINARY
        .get_or_init(|| {
            Regex::new(concat!(
                r"monkey|donkey|turkey|hockey|jockey|whiskey",
                r"|key(?:board|word|frame|note|stone|stroke|press|pad\b)",
                r"|tokeni[sz]\w*|secretar\w*|author(?:s|ed|ing|ship|ity|ities)?\b",
            ))
            .expect("ordinary words")
        })
        .replace_all(&name, "");
    [
        "key",
        "token",
        "secret",
        "password",
        "passwd",
        "passphrase",
        "credential",
        "auth",
    ]
    .iter()
    .any(|word| name.contains(word))
}

/// `text` with the value after each match of `name` hidden, for the matches that `len` accepts:
/// it gets the match, the text before it and the text after it, and returns the value's length.
fn mask_after(
    text: &str,
    name: &Regex,
    len: impl Fn(&Captures, &str, &str) -> Option<usize>,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(found) = name.captures_at(text, at) {
        let (start, end) = found.get(0).map_or((at, at), |m| (m.start(), m.end()));
        out.push_str(&text[at..end]);
        at = end;
        let value = len(&found, &text[..start], &text[end..])
            .map(|n| &text[end..end + n])
            .filter(|v| v.contains(|c: char| !matches!(c, '"' | '\'' | '\\' | ' ' | '\t')));
        if let Some(value) = value {
            out.push_str("***");
            at += value.len();
        }
    }
    out.push_str(&text[at..]);
    out
}

/// `text` with credentials hidden: logins in URLs, tokens of well-known formats, authorization
/// headers of any scheme, and the values of variables and options whose name says so.
pub(super) fn mask(text: &str) -> String {
    static USER: OnceLock<Regex> = OnceLock::new();
    static AUTHORIZATION: OnceLock<Regex> = OnceLock::new();
    static SCHEME: OnceLock<Regex> = OnceLock::new();
    static HEADER: OnceLock<Regex> = OnceLock::new();
    static HEADER_VALUE: OnceLock<Regex> = OnceLock::new();
    static ASSIGN: OnceLock<Regex> = OnceLock::new();
    static COLON: OnceLock<Regex> = OnceLock::new();
    static OPTION: OnceLock<Regex> = OnceLock::new();
    let user = USER.get_or_init(|| Regex::new(r"(\w://)[^\s/]+@").expect("url user"));
    let authorization = AUTHORIZATION.get_or_init(|| {
        Regex::new(r#"(?i)[\w-]*authorization(\\?["'])?\s*(:|=>?)\s*"#).expect("authorization")
    });
    // Without quotes: `scheme credentials`, or all that follows a scheme with parameters.
    let scheme = SCHEME.get_or_init(|| {
        Regex::new(concat!(
            r"^(?i:(?:digest|aws4-hmac-sha256|hawk|oauth|signature)\s.*",
            r#"|[a-z][\w-]*\s+[\w-]+=["\w].*|[a-z][\w-]*\s+[^\s"']+|[^\s"']+)"#,
        ))
        .expect("authorization scheme")
    });
    let header = HEADER.get_or_init(|| {
        Regex::new(r#"(?:-H|--header)[\s=]*\\?["']([\w-]+)\s*:\s*"#).expect("header option")
    });
    let header_value =
        HEADER_VALUE.get_or_init(|| Regex::new(r#"^[^"'\\]+"#).expect("header value"));
    let assign = ASSIGN.get_or_init(|| {
        Regex::new(r#"([A-Za-z_][\w.-]*)(?:\\?["'])?(?:\s+[:+?]?=\s+|[:+?]?=)"#).expect("assign")
    });
    let colon = COLON.get_or_init(|| {
        Regex::new(r#"(\\?["'])?([A-Za-z_][\w.-]*)(\\?["'])?\s*:\s*"#).expect("colon")
    });
    let option = OPTION.get_or_init(|| {
        Regex::new(r#"--?([A-Za-z](?:[\w.-]*\w)?)(?:\s+|\\?["']\s*,\s*)"#).expect("option")
    });
    let value = |rest: &str| value_re().find(rest).map(|m| m.end());
    let quoted = |rest: &str| quoted_re().find(rest).map(|m| m.end());

    let text = user.replace_all(text, "${1}***@");
    let text = mask_tokens(&text);
    let text = mask_after(&text, authorization, |found, before, rest| {
        if let Some(len) = quoted(rest) {
            return Some(len);
        }
        if found.get(1).is_some() {
            return value(rest); // `"authorization": value`
        }
        // A quoted header (`-H 'Authorization: token x'`) ends at its closing quote.
        let close = ["\\\"", "\"", "'"].iter().find(|q| before.ends_with(**q));
        if let Some(close) = close {
            return Some(rest.find(close).unwrap_or(rest.len()));
        }
        // `AUTHORIZATION=x jest` is a variable, `authorization=Bearer x` is not.
        let word = rest.split_whitespace().next()?.to_ascii_lowercase();
        let known = ["bearer", "basic", "token", "digest", "negotiate", "ntlm"];
        if &found[2] == ":" || known.contains(&word.as_str()) {
            scheme.find(rest).map(|m| m.end())
        } else {
            value(rest)
        }
    });
    let text = mask_after(&text, header, |found, _, rest| {
        secret_name(&found[1]).then(|| header_value.find(rest).map(|m| m.end()))?
    });
    let text = mask_after(&text, assign, |found, _, rest| {
        secret_name(&found[1]).then(|| value(rest))?
    });
    // After a colon only a quoted value counts, and not after a plain word as in
    // `unexpected token: 'x'`.
    let text = mask_after(&text, colon, |found, _, rest| {
        let name = &found[2];
        let word = name.trim_end_matches('s').to_ascii_lowercase();
        let plain = match word.as_str() {
            "key" => true,
            "token" | "auth" => found.get(1).is_none() || found.get(3).is_none(),
            _ => false,
        };
        (!plain && secret_name(name)).then(|| quoted(rest))?
    });
    mask_after(&text, option, |found, before, rest| {
        // Words after an option that a message names (`--token is required`) or that has no
        // value (`--no-auth jest`).
        const PROSE: [&str; 24] = [
            "is", "are", "was", "to", "or", "and", "for", "with", "must", "not", "has", "may",
            "can", "cannot", "needs", "requires", "required", "missing", "option", "flag", "in",
            "from", "if", "when",
        ];
        let word = rest.split_whitespace().next().unwrap_or_default();
        let starts = before
            .chars()
            .next_back()
            .is_none_or(|c| c.is_whitespace() || "\"'`([=,".contains(c));
        (starts
            && !found[1].starts_with("no-")
            && !word.starts_with('-')
            && !PROSE.contains(&word)
            && secret_name(&found[1]))
        .then(|| value(rest))?
    })
}

/// Whether `text` may hold a credential that a summary would mask. The words come first: the
/// patterns take longer to compile than a small command takes to run.
pub(crate) fn may_hold_credentials(text: &str) -> bool {
    const WORDS: [&str; 22] = [
        "://",
        "key",
        "token",
        "secret",
        "passw",
        "passphrase",
        "credential",
        "auth",
        "sk_",
        "sk-",
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "ghr_",
        "github_pat_",
        "glpat-",
        "akia",
        "asia",
        "xox",
        "npm_",
        "eyj",
    ];
    let lower = text.to_ascii_lowercase();
    WORDS.iter().any(|word| lower.contains(word))
        && (path_token(text) || text.lines().any(|line| mask(line) != line))
}

/// Whether the path of a URL in `text` may hold a token, as with some private registries. The
/// public hosts have none; elsewhere, words, versions and dates are fine.
pub(super) fn path_token(text: &str) -> bool {
    static URL: OnceLock<Regex> = OnceLock::new();
    static GUID: OnceLock<Regex> = OnceLock::new();
    const PUBLIC: [&str; 7] = [
        "registry.npmjs.org",
        "registry.yarnpkg.com",
        "www.npmjs.com",
        "npmjs.com",
        "docs.npmjs.com",
        "github.com",
        "codeload.github.com",
    ];
    let url = URL
        .get_or_init(|| Regex::new(r#"\w://([^\s/?#"'`]+)([^\s?#"'`]*)"#).expect("url with path"));
    let guid = GUID.get_or_init(|| {
        Regex::new("(?i)[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}").expect("guid")
    });
    let random = |part: &str| {
        let (mut digits, mut uppers, mut lowers, mut switches, mut humps) = (0, 0, 0, 0, 0);
        let mut previous = None;
        for c in part.chars() {
            digits += usize::from(c.is_ascii_digit());
            uppers += usize::from(c.is_uppercase());
            lowers += usize::from(c.is_lowercase());
            if let Some(p) = previous.replace(c) {
                switches += usize::from(char::is_ascii_digit(&p) != c.is_ascii_digit());
                humps += usize::from(p.is_lowercase() && c.is_uppercase());
            }
        }
        let len = part.chars().count();
        len >= 24
            || (len >= 16 && digits > 0)
            || (len >= 8 && uppers > 0 && (lowers == 0 || digits > 0))
            || (len >= 8 && switches >= 3)
            || (len >= 12 && humps >= 3)
    };
    let mixed = |segment: &str| {
        let count = |test: fn(&char) -> bool| segment.chars().filter(test).count();
        segment.len() >= 16
            && !segment.contains('.')
            && count(char::is_ascii_digit) > 1
            && count(char::is_ascii_uppercase) > 1
            && count(char::is_ascii_lowercase) > 1
    };
    url.captures_iter(text).any(|found| {
        let host = found[1].rsplit('@').next().unwrap_or_default();
        let host = host.split(':').next().unwrap_or_default();
        if PUBLIC.contains(&host) {
            return false;
        }
        // Scoped packages are written `@scope%2fname`.
        let path = found[2].replace("%2f", "/").replace("%2F", "/");
        path.split('/').any(|segment| {
            guid.is_match(segment)
                || mixed(segment)
                || segment.split(|c: char| !c.is_alphanumeric()).any(random)
        })
    })
}
