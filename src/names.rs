//! File names that look the same but differ in Unicode form or letter case.

use std::{borrow::Cow, path::Path};
use unicode_normalization::{is_nfc, UnicodeNormalization};

/// `text` in composed form (NFC), which is how typed text arrives. A file name can be stored
/// decomposed (NFD: `ö` as `o` and U+0308). macOS keeps the form a name was created with,
/// and names from older disks and many archives are decomposed.
pub fn composed(text: &str) -> Cow<'_, str> {
    if text.is_ascii() || is_nfc(text) {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(text.nfc().collect())
    }
}

/// `path` with composed names, to match against a glob that was composed, too.
pub fn composed_path(path: &Path) -> Cow<'_, Path> {
    match path.to_str().map(composed) {
        Some(Cow::Owned(text)) => Cow::Owned(text.into()),
        _ => Cow::Borrowed(path),
    }
}

/// `name` without what macOS leaves out when it compares names: letter case and Unicode form
/// on APFS (`.ENV` is `.env`, `ß` is `ss`), and on HFS+ also the characters in `hfs_ignores`.
/// Names that are one file there give the same text. A few names that are separate files give
/// the same text, too, such as `ı` and `i`.
pub fn mac_key(name: &str) -> Cow<'_, str> {
    if name.is_ascii() {
        return if name.bytes().any(|byte| byte.is_ascii_uppercase()) {
            Cow::Owned(name.to_ascii_lowercase())
        } else {
            Cow::Borrowed(name)
        };
    }
    // Lower case alone keeps `ſ` apart from `s` and `ß` from `ss`; upper case in between
    // brings them together, as Unicode case folding does.
    let folded: String = name
        .nfd()
        .filter(|&letter| !hfs_ignores(letter))
        .flat_map(char::to_lowercase)
        .flat_map(char::to_uppercase)
        .flat_map(char::to_lowercase)
        .collect();
    Cow::Owned(folded.nfd().collect())
}

/// Zero-width and text direction characters, which HFS+ skips in a name: `.e\u{200c}nv` is
/// `.env` there.
fn hfs_ignores(letter: char) -> bool {
    matches!(
        letter,
        '\u{200c}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{206a}'..='\u{206f}' | '\u{feff}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // "görüş" composed and decomposed.
    const NFC: &str = "g\u{f6}r\u{fc}\u{15f}";
    const NFD: &str = "go\u{308}ru\u{308}s\u{327}";

    #[test]
    fn composed_joins_letters_and_marks_and_borrows_text_that_needs_no_change() {
        assert_eq!(composed(NFD), NFC);
        assert!(matches!(composed(NFD), Cow::Owned(_)));
        assert!(matches!(composed(NFC), Cow::Borrowed(_)));
        assert!(matches!(composed("src/main.rs"), Cow::Borrowed(_)));
        let path = format!("{NFD}/a.txt");
        assert_eq!(
            composed_path(Path::new(&path)),
            Path::new(&format!("{NFC}/a.txt"))
        );
        assert!(matches!(
            composed_path(Path::new("src/a.txt")),
            Cow::Borrowed(_)
        ));
    }

    #[test]
    fn mac_key_ignores_case_and_unicode_form() {
        for (name, key) in [
            (".env", ".env"),
            (".ENV", ".env"),
            (".Env.Local", ".env.local"),
            (".GIT", ".git"),
            // Long s, Kelvin sign, sharp s in both cases, the `fi` ligature.
            ("\u{17f}ecret", "secret"),
            ("\u{212a}ey", "key"),
            ("stra\u{df}e", "strasse"),
            ("STRA\u{1e9e}E", "strasse"),
            ("con\u{fb01}g", "config"),
            // Final sigma and sigma.
            ("\u{3c2}", "\u{3c3}"),
            ("\u{3a3}", "\u{3c3}"),
        ] {
            assert_eq!(mac_key(name), key, "{name:?}");
        }
        assert_eq!(mac_key(NFC), mac_key(NFD));
        assert_eq!(mac_key(&NFC.to_uppercase()), mac_key(NFD));
        assert!(matches!(mac_key("src"), Cow::Borrowed(_)));
    }

    #[test]
    fn mac_key_drops_what_hfs_ignores_and_keeps_other_names_apart() {
        for name in [
            ".e\u{200c}nv",
            ".e\u{200d}NV",
            "\u{feff}.env",
            ".e\u{202e}nv",
            ".env\u{206f}",
        ] {
            assert_eq!(mac_key(name), ".env", "{name:?}");
        }
        // A zero-width space and a full-width letter make another name on both file systems.
        for name in [".e\u{200b}nv", ".\u{ff45}nv", ".env ", ".env.", "env"] {
            assert_ne!(mac_key(name), ".env", "{name:?}");
        }
    }
}
