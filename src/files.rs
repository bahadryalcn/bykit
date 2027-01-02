use crate::{config::Config, failed, input, Result};
use serde::Deserialize;
use std::{
    borrow::Cow,
    collections::BTreeMap,
    fs,
    io::{ErrorKind, Read, Seek, Write},
    ops::Range,
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use tempfile::{NamedTempFile, TempPath};

pub fn formatter_program(program: &str) -> PathBuf {
    let path = PathBuf::from(program);
    if !cfg!(windows) || path.extension().is_some() {
        return path;
    }
    let directories: Vec<_> = if path.components().count() > 1 {
        vec![PathBuf::new()]
    } else {
        std::env::var_os("PATH")
            .map(|v| std::env::split_paths(&v).collect())
            .unwrap_or_default()
    };
    // Windows package-manager shims are usually .cmd, not .exe. Let Rust's
    // Command handle batch argument quoting instead of building shell text.
    for directory in directories {
        for extension in ["exe", "com", "cmd", "bat"] {
            let candidate = directory.join(&path).with_extension(extension);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    path
}

/// The line endings of a text that has both CRLF and LF, or a `\r` outside a CRLF.
#[derive(Clone)]
struct Endings {
    /// The text with LF endings, and for each `\n` in it whether it is a CRLF. A `\r` that
    /// is left in the text is never part of a line ending, also right before a `\n`.
    text: String,
    crlf: Vec<bool>,
    /// The ending when there is none to go by: CRLF in a file that had any.
    fallback: bool,
}

impl Endings {
    /// `None` when `raw` has one kind of line ending and no other `\r`. `text` is `raw` with
    /// LF endings.
    fn of(raw: &str, text: &str) -> Option<Self> {
        // Each CRLF became one byte shorter.
        let crlf = raw.len() - text.len();
        if (crlf == 0 || crlf == breaks(text)) && !text.contains('\r') {
            return None;
        }
        Some(Self {
            fallback: crlf > 0,
            text: text.to_owned(),
            crlf: raw
                .match_indices('\n')
                .map(|(at, _)| raw[..at].ends_with('\r'))
                .collect(),
        })
    }

    /// The endings of `text` after `edits` (see `Document::splice`) turned this text into
    /// it. Only the lines that an edit touches are compared, so an equal line elsewhere can
    /// never swap endings with them.
    fn splice<S: AsRef<str>>(&self, text: String, edits: &[(Range<usize>, S)]) -> Self {
        let old = self.text.as_str();
        let mut crlf = Vec::with_capacity(self.crlf.len());
        // Everything before `done`, the start of a line, has its endings in `crlf`; `seen`
        // is the number of line breaks before it.
        let (mut done, mut seen) = (0, 0);
        // The first line break that is not before the edit.
        let mut next_break = 0;
        let mut edits = edits.iter().peekable();
        while let Some((range, replacement)) = edits.next() {
            let start = old[done..range.start]
                .rfind('\n')
                .map_or(done, |at| done + at + 1);
            let untouched = seen + breaks(&old[done..start]);
            crlf.extend_from_slice(&self.crlf[seen..untouched]);
            seen = untouched;
            // Edits that touch the same line are compared together.
            let mut new = old[start..range.start].to_owned() + replacement.as_ref();
            let mut end = range.end;
            loop {
                let mut stop = end;
                if !whole(&old[..end]) || !whole(&new) {
                    // The rest of this line is part of a touched line.
                    if next_break <= end {
                        next_break = old[end..].find('\n').map_or(old.len(), |at| end + at);
                    }
                    stop = old.len().min(next_break + 1);
                }
                let same_line = |next: usize| next < stop || !whole(&old[..stop]);
                match edits.next_if(|(next, _)| same_line(next.start)) {
                    Some((next, replacement)) => {
                        new.push_str(&old[end..next.start]);
                        new.push_str(replacement.as_ref());
                        end = next.end;
                    }
                    None => {
                        new.push_str(&old[end..stop]);
                        end = stop;
                        break;
                    }
                }
            }
            let touched = seen + breaks(&old[start..end]);
            let above = crlf.last().or(self.crlf.first()).copied();
            let above = above.unwrap_or(self.fallback);
            let before = &self.crlf[seen..touched];
            carry(&old[start..end], before, &new, above, &mut crlf);
            (done, seen) = (end, touched);
        }
        crlf.extend_from_slice(&self.crlf[seen..]);
        Self {
            text,
            crlf,
            fallback: self.fallback,
        }
    }

    /// The endings of `text`, a new version of this text that was made in an unknown way.
    /// Where equal lines follow each other, one can get the ending of another.
    fn align(&self, text: String) -> Self {
        let mut crlf = Vec::with_capacity(self.crlf.len());
        let above = self.crlf.first().copied().unwrap_or(self.fallback);
        carry(&self.text, &self.crlf, &text, above, &mut crlf);
        Self {
            text,
            crlf,
            fallback: self.fallback,
        }
    }

    /// Like `align`, but lines that stay also get back each `\r` before their line ending,
    /// which the new version may lack.
    fn follow(&self, text: String) -> Self {
        self.align(keep_returns(&self.text, text))
    }

    /// The text with these endings.
    fn render(&self) -> String {
        let mut out = String::with_capacity(self.text.len() + self.crlf.len());
        let mut crlf = self.crlf.iter();
        for line in self.text.split_inclusive('\n') {
            match line.strip_suffix('\n') {
                Some(line) => {
                    let crlf = crlf.next().copied().unwrap_or_default();
                    out.push_str(line);
                    out.push_str(if crlf { "\r\n" } else { "\n" });
                }
                None => out.push_str(line),
            }
        }
        out
    }
}

/// Adds the line endings of `new`, whole lines that replace the whole lines `old`, to `crlf`.
/// A line that stays keeps its ending. Where lines are replaced, the first new one takes the
/// ending of the first old one, and so on. Any other line takes that of the line above it
/// (`above` for the first one).
fn carry(old: &str, old_crlf: &[bool], new: &str, above: bool, crlf: &mut Vec<bool>) {
    let mut last = above;
    let before: Vec<&str> = old.split_inclusive('\n').collect();
    let after: Vec<&str> = new.split_inclusive('\n').collect();
    for op in similar::capture_diff_slices(similar::Algorithm::Myers, &before, &after) {
        let (_, from, to) = op.as_tag_tuple();
        for (at, line) in (from.start..).zip(&after[to]) {
            if !line.ends_with('\n') {
                continue;
            }
            if at < from.end {
                // The last line may have no line break.
                last = old_crlf.get(at).copied().unwrap_or(last);
            }
            crlf.push(last);
        }
    }
}

/// `new`, in which every line that differs from its line in `old` only by the `\r`s before
/// its line break has as many of them as the one with more. Both have LF endings.
fn keep_returns(old: &str, new: String) -> String {
    if !old.contains("\r\n") {
        return new;
    }
    /// The line without those `\r`s, and whether it has a line break.
    fn bare(line: &str) -> (&str, bool) {
        match line.strip_suffix('\n') {
            Some(line) => (line.trim_end_matches('\r'), true),
            None => (line, false),
        }
    }
    let before: Vec<&str> = old.split_inclusive('\n').collect();
    let after: Vec<&str> = new.split_inclusive('\n').collect();
    let bare_before: Vec<_> = before.iter().map(|line| bare(line)).collect();
    let bare_after: Vec<_> = after.iter().map(|line| bare(line)).collect();
    let mut out = String::with_capacity(old.len().max(new.len()));
    let diff = similar::capture_diff_slices(similar::Algorithm::Myers, &bare_before, &bare_after);
    for op in diff {
        let (tag, from, to) = op.as_tag_tuple();
        if tag == similar::DiffTag::Equal {
            for (&old, &new) in before[from].iter().zip(&after[to]) {
                out.push_str(if old.len() > new.len() { old } else { new });
            }
        } else {
            after[to].iter().for_each(|line| out.push_str(line));
        }
    }
    out
}

fn breaks(text: &str) -> usize {
    text.bytes().filter(|&b| b == b'\n').count()
}

/// Whether `text` ends at the start of a line.
fn whole(text: &str) -> bool {
    text.is_empty() || text.ends_with('\n')
}

pub struct Document {
    /// With LF line endings. `splice` changes it without any doubt about which line is
    /// which; a text that is set directly is compared line by line when it is written.
    pub text: String,
    pub original: Option<Vec<u8>>,
    // Only edit reports and line checks need a second normalized copy.
    original_text: OnceLock<String>,
    crlf: bool,
    /// Only for a file that has both kinds of line endings, or a `\r` outside a CRLF.
    mixed: Option<Endings>,
    bom: bool,
    utf16: Option<bool>,
    /// For a new file whose directory did not exist: the deepest directory that did. The
    /// ones below it are created when the file is written.
    existing: Option<PathBuf>,
    /// Where hunks that gave only a part of a line changed `text`.
    cut: Vec<usize>,
}

struct DecodedText<'a> {
    raw: Cow<'a, str>,
    bom: bool,
    utf16: Option<bool>,
}

fn read_bytes(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(|e| {
        let place = if e.kind() == ErrorKind::NotFound {
            place_of_missing(path)
        } else {
            String::new()
        };
        failed(format!("{}: {e}{place}", display(path)))
    })
}

/// A file's bytes: read for this call, or shared with the `bykit mcp` read cache.
pub(crate) enum Bytes {
    Owned(Vec<u8>),
    Shared(Arc<[u8]>),
}

impl std::ops::Deref for Bytes {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Self::Owned(bytes) => bytes,
            Self::Shared(bytes) => bytes,
        }
    }
}

/// `read_bytes` for reads that never write the file back; see `cache`.
fn read_shared(path: &Path) -> Result<Bytes> {
    crate::cache::read(path).map_err(|e| {
        let place = if e.kind() == ErrorKind::NotFound {
            place_of_missing(path)
        } else {
            String::new()
        };
        failed(format!("{}: {e}{place}", display(path)))
    })
}

fn decode_text<'a>(path: &Path, bytes: &'a [u8]) -> Result<DecodedText<'a>> {
    let bom = bytes.starts_with(&[0xef, 0xbb, 0xbf]);
    let utf16 = if bytes.starts_with(&[0xff, 0xfe]) {
        Some(true)
    } else if bytes.starts_with(&[0xfe, 0xff]) {
        Some(false)
    } else {
        None
    };
    let raw = if let Some(little) = utf16 {
        if !(bytes.len() - 2).is_multiple_of(2) {
            return Err(input(format!(
                "{}: incomplete UTF-16 code unit",
                display(path)
            )));
        }
        let units = bytes[2..].as_chunks::<2>().0.iter().map(|b| {
            if little {
                u16::from_le_bytes([b[0], b[1]])
            } else {
                u16::from_be_bytes([b[0], b[1]])
            }
        });
        Cow::Owned(
            char::decode_utf16(units)
                .collect::<std::result::Result<String, _>>()
                .map_err(|_| input(format!("{}: invalid UTF-16", display(path))))?,
        )
    } else {
        let utf8 = if bom { &bytes[3..] } else { bytes };
        Cow::Borrowed(std::str::from_utf8(utf8).map_err(|_| {
            input(format!(
                "{}: expected UTF-8 or BOM-marked UTF-16",
                display(path)
            ))
        })?)
    };
    Ok(DecodedText { raw, bom, utf16 })
}

/// Decode the same snapshot used by a byte-level prefilter.
pub(crate) fn decoded_source<'a>(path: &Path, bytes: &'a [u8]) -> Result<Cow<'a, str>> {
    Ok(decode_text(path, bytes)?.raw)
}

/// Reads validated text with its original line endings, borrowing UTF-8 bytes.
pub(crate) fn with_decoded_text<T>(
    path: &Path,
    visit: impl FnOnce(&str) -> Result<T>,
) -> Result<T> {
    let bytes = read_shared(path)?;
    visit(&decoded_source(path, &bytes)?)
}

/// Reads the same normalized text as an editable document without retaining its
/// original bytes, line endings, and pre-edit snapshot.
pub(crate) fn load_text(path: &Path) -> Result<String> {
    let bytes = read_shared(path)?;
    Ok(normalize(decode_text(path, &bytes)?.raw))
}

fn normalize(raw: Cow<'_, str>) -> String {
    if raw.contains("\r\n") {
        raw.replace("\r\n", "\n")
    } else {
        raw.into_owned()
    }
}

/// An existing file loaded for reading or editing without duplicating UTF-8 LF bytes into a
/// separate `String`.
pub struct Source {
    bytes: Vec<u8>,
    normalized: Option<String>,
    mixed: Option<Endings>,
    crlf: bool,
    bom: bool,
    utf16: Option<bool>,
}

impl Source {
    pub fn load(path: &Path) -> Result<Self> {
        Self::from_bytes(path, read_bytes(path)?)
    }

    pub fn from_bytes(path: &Path, bytes: Vec<u8>) -> Result<Self> {
        let DecodedText { raw, bom, utf16 } = decode_text(path, &bytes)?;
        let crlf = raw.contains("\r\n");
        let (normalized, mixed) = if raw.contains('\r') {
            let text = raw.replace("\r\n", "\n");
            let mixed = Endings::of(&raw, &text);
            (Some(text), mixed)
        } else {
            match raw {
                Cow::Borrowed(_) => (None, None),
                Cow::Owned(text) => (Some(text), None),
            }
        };
        Ok(Self {
            bytes,
            normalized,
            mixed,
            crlf,
            bom,
            utf16,
        })
    }

    pub fn text(&self) -> &str {
        if let Some(text) = &self.normalized {
            return text;
        }
        let utf8 = if self.bom {
            &self.bytes[3..]
        } else {
            &self.bytes
        };
        std::str::from_utf8(utf8).expect("source bytes validated on load")
    }

    pub fn original_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn mixed(&self) -> bool {
        self.mixed.is_some()
    }

    /// Whether encoding `self.text()` back into bytes reproduces `self.bytes` unchanged.
    pub fn roundtrips_unchanged(&self) -> bool {
        if self.mixed.is_some() {
            return false;
        }
        if !self.crlf && self.utf16.is_none() {
            return true;
        }
        let probe = Document {
            text: self.text().to_owned(),
            original: None,
            original_text: OnceLock::new(),
            crlf: self.crlf,
            mixed: None,
            bom: self.bom,
            utf16: self.utf16,
            existing: None,
            cut: Vec::new(),
        };
        probe.write_bytes().as_ref() == self.bytes.as_slice()
    }

    pub fn into_patched(self, new_text: String) -> Patched {
        if self.utf16.is_none()
            && !self.bom
            && !self.crlf
            && self.mixed.is_none()
            && !new_text.contains("\r\n")
        {
            return Patched::new(self.bytes, new_text.as_bytes());
        }
        let doc = Document {
            text: new_text,
            original: None,
            original_text: OnceLock::new(),
            crlf: self.crlf,
            mixed: self.mixed,
            bom: self.bom,
            utf16: self.utf16,
            existing: None,
            cut: Vec::new(),
        };
        let out = doc.write_bytes();
        Patched::new(self.bytes, &out)
    }
}

/// Compact representation of an edited existing file: retains `original` once for
/// concurrent-change verification and rollback, plus only the changed byte span.
pub struct Patched {
    original: Vec<u8>,
    prefix: usize,
    suffix: usize,
    middle: Vec<u8>,
}

impl Patched {
    pub fn new(original: Vec<u8>, output: &[u8]) -> Self {
        let prefix = original
            .iter()
            .zip(output)
            .take_while(|(a, b)| a == b)
            .count();
        let suffix = original[prefix..]
            .iter()
            .rev()
            .zip(output[prefix..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let middle = output[prefix..output.len() - suffix].to_vec();
        Self {
            original,
            prefix,
            suffix,
            middle,
        }
    }

    fn parts(&self) -> [&[u8]; 3] {
        let tail_start = self.original.len() - self.suffix;
        [
            &self.original[..self.prefix],
            &self.middle,
            &self.original[tail_start..],
        ]
    }
}

fn write_slices(to: &mut impl Write, slices: &[&[u8]]) -> std::io::Result<()> {
    let mut buf = [0u8; 16 * 1024];
    let mut filled = 0;
    for &(mut slice) in slices {
        while !slice.is_empty() {
            if filled == 0 && slice.len() >= buf.len() {
                to.write_all(slice)?;
                break;
            }
            let take = slice.len().min(buf.len() - filled);
            buf[filled..filled + take].copy_from_slice(&slice[..take]);
            filled += take;
            slice = &slice[take..];
            if filled == buf.len() {
                to.write_all(&buf)?;
                filled = 0;
            }
        }
    }
    if filled > 0 {
        to.write_all(&buf[..filled])?;
    }
    Ok(())
}

impl Document {
    pub fn load(path: &Path) -> Result<Self> {
        Self::from_bytes(path, read_bytes(path)?)
    }
    /// Decodes bytes already read from `path`; `path` only names the file in errors.
    pub fn from_bytes(path: &Path, bytes: Vec<u8>) -> Result<Self> {
        let DecodedText { raw, bom, utf16 } = decode_text(path, &bytes)?;
        let crlf = raw.contains("\r\n");
        let (text, mixed) = if raw.contains('\r') {
            let text = raw.replace("\r\n", "\n");
            let mixed = Endings::of(&raw, &text);
            (text, mixed)
        } else {
            (raw.into_owned(), None)
        };
        Ok(Self {
            mixed,
            original_text: OnceLock::new(),
            text,
            original: Some(bytes),
            crlf,
            bom,
            utf16,
            existing: None,
            cut: Vec::new(),
        })
    }
    fn original_text(&self) -> &str {
        let Some(bytes) = self.original.as_deref() else {
            return "";
        };
        self.original_text.get_or_init(|| {
            // Always use the captured bytes, even after a commit or formatter.
            let raw = decode_text(Path::new("original"), bytes)
                .expect("document bytes validated on load")
                .raw;
            normalize(raw)
        })
    }
    pub fn new(text: String) -> Self {
        Self {
            text,
            original_text: OnceLock::new(),
            original: None,
            crlf: false,
            mixed: None,
            bom: false,
            utf16: None,
            existing: None,
            cut: Vec::new(),
        }
    }
    /// Whether only `splice` keeps every line ending for sure: the file has both CRLF and
    /// LF, or a `\r` outside a CRLF.
    pub fn mixed(&self) -> bool {
        self.mixed.is_some()
    }
    /// Replaces each range of `text` by its new text. The ranges are in order and do not
    /// overlap. Every line that no edit touches keeps its own ending and every `\r`.
    pub fn splice<S: AsRef<str>>(&mut self, edits: &[(Range<usize>, S)]) {
        // A `\r` at the end of a new text and the `\n` after it are one line ending, unless
        // the old text also had a `\r` there.
        let joins = |at: usize, next: Option<usize>| {
            self.mixed.is_some()
                && self.text[at..].starts_with('\n')
                && !self.text[..at].ends_with('\r')
                && next != Some(at)
        };
        let starts = edits.iter().skip(1).map(|(next, _)| Some(next.start));
        let edits: Vec<(Range<usize>, &str)> = edits
            .iter()
            .zip(starts.chain([None]))
            .map(|((range, new), next)| {
                let new: &str = new.as_ref();
                let cut = new.strip_suffix('\r').filter(|_| joins(range.end, next));
                (range.clone(), cut.unwrap_or(new))
            })
            .collect();
        for mark in &mut self.cut {
            let (mut added, mut removed) = (0, 0);
            let mut at = *mark;
            for (range, new) in &edits {
                if range.start >= *mark {
                    break;
                }
                if range.end > *mark {
                    at = range.start;
                    break;
                }
                added += new.len();
                removed += range.len();
            }
            *mark = at + added - removed;
        }
        let mut text = String::with_capacity(self.text.len());
        let mut end = 0;
        for (range, replacement) in &edits {
            text.push_str(&self.text[end..range.start]);
            text.push_str(replacement);
            end = range.end;
        }
        text.push_str(&self.text[end..]);
        if let Some(known) = self.mixed.take() {
            let known = if known.text == self.text {
                known
            } else {
                // The edits are for this exact text.
                known.align(self.text.clone())
            };
            self.mixed = Some(known.splice(text.clone(), &edits));
        }
        self.text = text;
    }
    /// A file that does not exist yet. It gets LF line endings, and is held with them from
    /// the start, so that later edits of the plan match it. A `\r` that is not part of a
    /// line ending stays.
    fn create(path: &Path, text: String, existing: Option<PathBuf>) -> Result<Self> {
        Ok(Self {
            original: None,
            existing,
            ..Self::from_bytes(path, text.replace("\r\n", "\n").into_bytes())?
        })
    }
    /// Replaces the whole text.
    fn set(&mut self, text: String) {
        self.text = text;
        if let Some(now) = self.endings().map(Cow::into_owned) {
            self.text.clone_from(&now.text);
            self.mixed = Some(now);
        }
    }
    /// `mixed` for the text as it is now.
    fn endings(&self) -> Option<Cow<'_, Endings>> {
        let known = self.mixed.as_ref()?;
        Some(if known.text == self.text {
            Cow::Borrowed(known)
        } else {
            Cow::Owned(known.follow(self.text.replace("\r\n", "\n")))
        })
    }
    /// Takes the encoding and line endings of `written`, after another program may have
    /// changed the file it was written to.
    fn restyle(&mut self, written: &Self) {
        self.crlf = written.crlf;
        self.bom = written.bom;
        self.utf16 = written.utf16;
        let text = &self.text;
        self.mixed = written.endings().map(|known| known.follow(text.clone()));
        if let Some(now) = &self.mixed {
            self.text.clone_from(&now.text);
        }
    }
    pub fn bytes(&self) -> Vec<u8> {
        self.write_bytes().into_owned()
    }

    fn write_bytes(&self) -> Cow<'_, [u8]> {
        if self.utf16.is_none()
            && !self.bom
            && !self.crlf
            && !self.mixed()
            && !self.text.contains("\r\n")
        {
            return Cow::Borrowed(self.text.as_bytes());
        }
        let styled = if let Some(endings) = self.endings() {
            endings.render()
        } else if self.crlf {
            self.text.replace("\r\n", "\n").replace('\n', "\r\n")
        } else {
            self.text.replace("\r\n", "\n")
        };
        if let Some(little) = self.utf16 {
            let mut bytes = if little {
                vec![0xff, 0xfe]
            } else {
                vec![0xfe, 0xff]
            };
            for unit in styled.encode_utf16() {
                bytes.extend_from_slice(&if little {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                });
            }
            return Cow::Owned(bytes);
        }
        if !self.bom {
            return Cow::Owned(styled.into_bytes());
        }
        let mut bytes = Vec::with_capacity(3 + styled.len());
        bytes.extend_from_slice(b"\xef\xbb\xbf");
        bytes.extend_from_slice(styled.as_bytes());
        Cow::Owned(bytes)
    }
}

/// Writes `bytes` to a synced temporary file beside `path`, ready to rename over it. It gets
/// the permissions of `path`. If that does not exist, the file is private on Unix.
pub fn atomic(path: &Path, bytes: &[u8]) -> Result<NamedTempFile> {
    stage(path, bytes, Flush::Full, true)
}

/// Like `atomic`, but if `path` does not exist, the file gets the usual permissions of a
/// new file. Not for text that must stay private.
pub fn atomic_shared(path: &Path, bytes: &[u8]) -> Result<NamedTempFile> {
    let private = fs::symlink_metadata(path).is_ok();
    stage(path, bytes, Flush::Full, private)
}

/// An empty temporary file in `folder`. The system applies the umask to the mode, and no
/// later step opens the file to more users than its final permissions do.
#[cfg(unix)]
fn temporary(folder: &Path, private: bool) -> std::io::Result<NamedTempFile> {
    use std::os::unix::fs::PermissionsExt;
    let mode = if private { 0o600 } else { 0o666 };
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(mode))
        .tempfile_in(folder)
}

/// An empty temporary file. On Windows, `folder` decides who can open a new file.
#[cfg(not(unix))]
fn temporary(folder: &Path, _private: bool) -> std::io::Result<NamedTempFile> {
    NamedTempFile::new_in(folder)
}

/// How far `stage` flushes a temporary file before it returns.
#[derive(Clone, Copy)]
enum Flush {
    /// Only read back by this process, if at all, or made durable by `Batch::finish`.
    None,
    /// On the disk, past the drive's own cache.
    Full,
    /// Handed to the drive; `Batch::finish` then empties the drive's cache once for a whole
    /// batch. On macOS a full flush empties all of that cache and costs milliseconds, so one
    /// per file made a large replace take seconds.
    #[cfg_attr(not(target_vendor = "apple"), allow(dead_code))]
    Drive,
}

/// Writes `bytes` to a temporary file beside `path` with `path`'s permissions, if it exists.
/// Until the text is written and the permissions are set, a `private` file can only be
/// opened by this user.
fn stage(path: &Path, bytes: &[u8], flush: Flush, private: bool) -> Result<NamedTempFile> {
    stage_beside(path, bytes, flush, private)
        .map_err(|e| failed(format!("{}: cannot write: {e}", display(path))))
}

fn stage_source(
    path: &Path,
    doc: &impl WriteSource,
    flush: Flush,
    private: bool,
) -> Result<NamedTempFile> {
    stage_beside_with(path, flush, private, |file| doc.write_output(file))
        .map_err(|e| failed(format!("{}: cannot write: {e}", display(path))))
}

fn stage_beside(
    path: &Path,
    bytes: &[u8],
    flush: Flush,
    private: bool,
) -> std::io::Result<NamedTempFile> {
    stage_beside_with(path, flush, private, |file| file.write_all(bytes))
}

fn stage_beside_with(
    path: &Path,
    flush: Flush,
    private: bool,
    write_content: impl FnOnce(&mut fs::File) -> std::io::Result<()>,
) -> std::io::Result<NamedTempFile> {
    let mut temp = temporary(parent_folder(path), private)?;
    write_content(temp.as_file_mut())?;
    // Windows refuses the attributes of a directory, which cannot be replaced anyway.
    if let Some(metadata) = fs::metadata(path).ok().filter(|found| found.is_file()) {
        temp.as_file().set_permissions(metadata.permissions())?;
    }
    match flush {
        Flush::None => {}
        Flush::Full => temp.as_file().sync_all()?,
        Flush::Drive => write_out(temp.as_file())?,
    }
    Ok(temp)
}

fn parent_folder(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// Hands the file's data to the drive. Rust's `sync_all` is `F_FULLFSYNC` on macOS, which
/// also empties the drive's cache; plain `fsync` does not.
#[cfg(target_vendor = "apple")]
fn write_out(file: &fs::File) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    loop {
        if unsafe { libc::fsync(file.as_raw_fd()) } == 0 {
            return Ok(());
        }
        let error = std::io::Error::last_os_error();
        if error.kind() != ErrorKind::Interrupted {
            return Err(error);
        }
    }
}

#[cfg(not(target_vendor = "apple"))]
fn write_out(file: &fs::File) -> std::io::Result<()> {
    file.sync_all()
}

/// Up to this many files, Linux flushes each one. That is at most one round across the
/// `WRITERS` threads, about what one `syncfs` costs, and a `syncfs` also waits for the
/// unwritten data of other programs on that file system. For 800 files, flushing each took
/// 180 ms of a 265 ms replace; one `syncfs` took 12 ms.
#[cfg(target_os = "linux")]
const SYNC_EACH_UP_TO: usize = 16;

/// A `syncfs` also writes what other programs have not written yet, and waits for it: with
/// 1.3 GB of that, a replace in 40 files took 170 ms instead of 20. So it is used only while
/// the system holds at most this much unwritten data for each file of the call, which is about
/// where writing it costs what flushing each file does (0.2 ms a file).
#[cfg(target_os = "linux")]
const UNWRITTEN_KB_PER_FILE: u64 = 100;

/// The data in memory that the system has yet to write to a disk, in kB: `Dirty` and
/// `Writeback` of `/proc/meminfo`.
#[cfg(target_os = "linux")]
fn unwritten_kb(meminfo: &str) -> Option<u64> {
    let field = |name: &str| {
        let line = meminfo.lines().find_map(|line| line.strip_prefix(name))?;
        line.trim().strip_suffix("kB")?.trim().parse::<u64>().ok()
    };
    Some(field("Dirty:")? + field("Writeback:")?)
}

/// How `write` makes the files it stages durable, all before the first rename.
struct Batch {
    /// What `stage` does for each file.
    each: Flush,
    /// Linux, more than `SYNC_EACH_UP_TO` files and little unwritten data of other programs: a
    /// directory on each file system, opened before the files are written, so that `syncfs`
    /// also reports an error in writing them.
    #[cfg(target_os = "linux")]
    filesystems: Vec<(PathBuf, fs::File)>,
    /// Windows, more than one replaced file: the markers of the local NTFS volumes, by NT
    /// volume name. `None` flushes each file fully.
    #[cfg(windows)]
    volumes: Option<Volumes>,
}

/// The marker of each volume of a Windows batch, by NT volume name.
#[cfg(windows)]
type Volumes = Mutex<BTreeMap<Vec<u16>, Marker>>;

/// A new, empty file on one local NTFS volume, created and checked to be on that volume
/// before the first file there is handed to the drive without a full flush. It stays open
/// until `Batch::finish` flushes it, so the flush reaches that volume and no other, whatever
/// happens to the path. Dropping it removes it; `None` if it could not be made, and then each
/// file of that volume is flushed fully.
#[cfg(windows)]
type Marker = Option<(NamedTempFile, PathBuf)>;

impl Batch {
    #[cfg(target_vendor = "apple")]
    fn new(_documents: &BTreeMap<PathBuf, impl WriteSource>) -> Self {
        Self { each: Flush::Drive }
    }

    #[cfg(target_os = "linux")]
    fn new(documents: &BTreeMap<PathBuf, impl WriteSource>) -> Self {
        // Read before this call writes anything, so the number is what others left unwritten.
        // Where it cannot be read, each file is flushed.
        let quiet = || {
            let unwritten = fs::read_to_string("/proc/meminfo")
                .ok()
                .and_then(|meminfo| unwritten_kb(&meminfo));
            unwritten.is_some_and(|kb| kb <= documents.len() as u64 * UNWRITTEN_KB_PER_FILE)
        };
        let filesystems = if documents.len() > SYNC_EACH_UP_TO && quiet() {
            open_filesystems(documents).unwrap_or_default()
        } else {
            Vec::new()
        };
        let each = if filesystems.is_empty() {
            Flush::Full
        } else {
            Flush::None
        };
        Self { each, filesystems }
    }

    /// New files are still flushed one by one; only the new text of replaced files is batched.
    #[cfg(windows)]
    fn new(documents: &BTreeMap<PathBuf, impl WriteSource>) -> Self {
        let replaced = documents.values().filter(|doc| doc.original().is_some());
        Self {
            each: Flush::Full,
            volumes: (replaced.count() > 1).then(Default::default),
        }
    }

    #[cfg(not(any(target_vendor = "apple", target_os = "linux", windows)))]
    fn new(_documents: &BTreeMap<PathBuf, impl WriteSource>) -> Self {
        Self { each: Flush::Full }
    }

    /// Makes what `Flush::Drive` staged durable: a full flush empties the drive's cache, and
    /// with it the data of every file handed to that drive before, so one per drive does.
    /// Git's `batch` fsync method relies on the same.
    #[cfg(target_vendor = "apple")]
    fn finish<'a>(&self, staged: impl Iterator<Item = (&'a Path, &'a Path)>) -> Result<()> {
        use std::{collections::BTreeSet, os::unix::fs::MetadataExt};
        let mut folders = BTreeSet::new();
        let mut drives = BTreeSet::new();
        for (path, temp) in staged {
            let folder = parent_folder(temp);
            if !folders.insert(folder) {
                continue;
            }
            let flushed = fs::metadata(folder).and_then(|found| {
                if drives.insert(found.dev()) {
                    fs::File::open(temp)?.sync_all()?;
                }
                Ok(())
            });
            flushed.map_err(|e| failed(format!("{}: cannot write: {e}", display(path))))?;
        }
        Ok(())
    }

    /// `syncfs` writes every file of the file system with its metadata, and empties the
    /// drive's cache. Since Linux 5.8 it also reports an error in writing back a file since
    /// the directory was opened.
    #[cfg(target_os = "linux")]
    fn finish<'a>(&self, _staged: impl Iterator<Item = (&'a Path, &'a Path)>) -> Result<()> {
        use std::os::fd::AsRawFd;
        for (folder, open) in &self.filesystems {
            if unsafe { libc::syncfs(open.as_raw_fd()) } != 0 {
                let e = std::io::Error::last_os_error();
                return Err(failed(format!("{}: cannot write: {e}", display(folder))));
            }
        }
        Ok(())
    }

    /// Makes what `write_out_windows` handed to each drive durable: a full flush of any file
    /// makes NTFS write its whole log and then empty the drive's cache, so one per volume
    /// does. As in Git's `batch` fsync method on Windows, that file is a new one of this call;
    /// it gets one byte first, so it always has something to flush. The markers stay until
    /// the batch is dropped, which removes them, also after a failure.
    #[cfg(windows)]
    fn finish<'a>(&self, _staged: impl Iterator<Item = (&'a Path, &'a Path)>) -> Result<()> {
        let Some(volumes) = &self.volumes else {
            return Ok(());
        };
        let mut volumes = volumes.lock().unwrap_or_else(|e| e.into_inner());
        for (marker, path) in volumes.values_mut().flatten() {
            let flushed = marker
                .write_all(&[0])
                .and_then(|()| marker.as_file().sync_all());
            flushed.map_err(|e| failed(format!("{}: cannot write: {e}", display(path))))?;
        }
        Ok(())
    }

    #[cfg(not(any(target_vendor = "apple", target_os = "linux", windows)))]
    fn finish<'a>(&self, _staged: impl Iterator<Item = (&'a Path, &'a Path)>) -> Result<()> {
        Ok(())
    }

    /// Puts the new text of a replaced file on its drive before `finish`. On a local NTFS
    /// volume of a batch that has its marker, this only hands data and metadata to the drive;
    /// anywhere else, or if that fails, the file is flushed fully.
    #[cfg(windows)]
    fn write_out_windows(&self, file: &fs::File, temp: &Path, path: &Path) -> std::io::Result<()> {
        if self.has_marker(file, temp, path) && windows_flush::hand_to_drive(file).is_ok() {
            return Ok(());
        }
        file.sync_all()
    }

    /// Whether `finish` will flush the volume of `file`, which is at `temp`. The first file of
    /// a volume makes its marker beside itself, and only keeps it if the open marker is on
    /// that same volume. So no file is handed over before its volume is sure to be flushed.
    #[cfg(windows)]
    fn has_marker(&self, file: &fs::File, temp: &Path, path: &Path) -> bool {
        let Some(volumes) = &self.volumes else {
            return false;
        };
        let Some(volume) = windows_flush::local_ntfs_volume(file) else {
            return false;
        };
        let mut volumes = volumes.lock().unwrap_or_else(|e| e.into_inner());
        let marker = volumes.entry(volume).or_insert_with_key(|volume| {
            let made = temporary(parent_folder(temp), true).ok()?;
            let same = windows_flush::local_ntfs_volume(made.as_file()).as_ref() == Some(volume);
            // A marker elsewhere is removed here, and its volume is flushed file by file.
            same.then(|| (made, path.to_path_buf()))
        });
        marker.is_some()
    }
}

/// The NTFS calls behind `Batch::write_out_windows`. They are declared here because the
/// bindings in `windows-sys` need a feature this crate does not enable.
#[cfg(windows)]
mod windows_flush {
    use std::{ffi::c_void, fs, os::windows::io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{
        GetFinalPathNameByHandleW, GetVolumeInformationByHandleW, FILE_NAME_OPENED, VOLUME_NAME_NT,
    };

    /// `IO_STATUS_BLOCK`: a status or pointer, then a pointer-sized count. Only the system
    /// writes it; the returned status says the same.
    #[repr(C)]
    #[allow(dead_code)]
    struct IoStatusBlock {
        status: usize,
        information: usize,
    }

    /// `FILE_FS_DEVICE_INFORMATION`.
    #[repr(C)]
    struct DeviceInformation {
        device_type: u32,
        characteristics: u32,
    }

    /// Writes the file's data and metadata, but does not empty the drive's cache. Only NTFS
    /// has it.
    const FLUSH_FLAGS_NO_SYNC: u32 = 2;
    const FILE_FS_DEVICE_INFORMATION: i32 = 4;
    const FILE_DEVICE_DISK: u32 = 7;
    const FILE_REMOVABLE_MEDIA: u32 = 0x1;
    const FILE_REMOTE_DEVICE: u32 = 0x10;
    const FILE_REMOTE_DEVICE_VSMB: u32 = 0x8_0000;

    #[cfg_attr(
        target_arch = "x86",
        link(
            name = "ntdll.dll",
            kind = "raw-dylib",
            modifiers = "+verbatim",
            import_name_type = "undecorated"
        )
    )]
    #[cfg_attr(
        not(target_arch = "x86"),
        link(name = "ntdll.dll", kind = "raw-dylib", modifiers = "+verbatim")
    )]
    extern "system" {
        fn NtFlushBuffersFileEx(
            file: *mut c_void,
            flags: u32,
            parameters: *const c_void,
            size: u32,
            status: *mut IoStatusBlock,
        ) -> i32;
        fn NtQueryVolumeInformationFile(
            file: *mut c_void,
            status: *mut IoStatusBlock,
            information: *mut c_void,
            length: u32,
            class: i32,
        ) -> i32;
    }

    /// The NT name of the volume of `file`, such as `\Device\HarddiskVolume3`, if that is an
    /// NTFS volume on a fixed local disk. The name tells volumes apart also where two have the
    /// same serial number.
    pub(super) fn local_ntfs_volume(file: &fs::File) -> Option<Vec<u16>> {
        let handle = file.as_raw_handle();
        let mut status = IoStatusBlock {
            status: 0,
            information: 0,
        };
        let mut device = DeviceInformation {
            device_type: 0,
            characteristics: 0,
        };
        // SAFETY: the handle is open, and the buffers are as large as the lengths passed.
        let queried = unsafe {
            NtQueryVolumeInformationFile(
                handle,
                &mut status,
                (&mut device as *mut DeviceInformation).cast(),
                std::mem::size_of::<DeviceInformation>() as u32,
                FILE_FS_DEVICE_INFORMATION,
            )
        };
        let elsewhere = FILE_REMOVABLE_MEDIA | FILE_REMOTE_DEVICE | FILE_REMOTE_DEVICE_VSMB;
        if queried < 0
            || device.device_type != FILE_DEVICE_DISK
            || device.characteristics & elsewhere != 0
        {
            return None;
        }
        let mut system = [0u16; 16];
        // SAFETY: the handle is open; null buffers of length 0 are not written.
        let named = unsafe {
            GetVolumeInformationByHandleW(
                handle,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                system.as_mut_ptr(),
                system.len() as u32,
            )
        };
        let length = system.iter().position(|&c| c == 0).unwrap_or(system.len());
        if named == 0 || String::from_utf16_lossy(&system[..length]) != "NTFS" {
            return None;
        }
        let mut name = vec![0u16; 1024];
        loop {
            // SAFETY: the handle is open and the buffer holds `name.len()` characters.
            let written = unsafe {
                GetFinalPathNameByHandleW(
                    handle,
                    name.as_mut_ptr(),
                    name.len() as u32,
                    FILE_NAME_OPENED | VOLUME_NAME_NT,
                )
            } as usize;
            if written == 0 {
                return None;
            }
            // Too small: `written` is the size it needs, with the final NUL.
            if written >= name.len() {
                name.resize(written + 1, 0);
                continue;
            }
            name.truncate(written);
            break;
        }
        // `\Device\<volume>\<path>`: the volume is the first two parts.
        let separator = u16::from(b'\\');
        let end = name
            .iter()
            .enumerate()
            .filter(|&(_, &c)| c == separator)
            .nth(2)
            .map(|(at, _)| at)?;
        name.truncate(end);
        Some(name)
    }

    /// Hands the file's data and metadata to the drive without emptying the drive's cache.
    pub(super) fn hand_to_drive(file: &fs::File) -> std::io::Result<()> {
        let mut status = IoStatusBlock {
            status: 0,
            information: 0,
        };
        // SAFETY: the handle is open and may write; no parameters are passed.
        let done = unsafe {
            NtFlushBuffersFileEx(
                file.as_raw_handle(),
                FLUSH_FLAGS_NO_SYNC,
                std::ptr::null(),
                0,
                &mut status,
            )
        };
        if done < 0 {
            return Err(std::io::Error::other(format!(
                "NtFlushBuffersFileEx failed: {done:#x}"
            )));
        }
        Ok(())
    }
}

/// One open directory per file system of the documents' directories.
#[cfg(target_os = "linux")]
fn open_filesystems(
    documents: &BTreeMap<PathBuf, impl WriteSource>,
) -> std::io::Result<Vec<(PathBuf, fs::File)>> {
    use std::{collections::BTreeSet, os::unix::fs::MetadataExt};
    let mut folders = BTreeSet::new();
    let mut found: Vec<(u64, PathBuf, fs::File)> = Vec::new();
    for path in documents.keys() {
        let folder = parent_folder(path);
        if !folders.insert(folder) {
            continue;
        }
        let device = fs::metadata(folder)?.dev();
        if found.iter().all(|(known, ..)| *known != device) {
            found.push((device, folder.to_path_buf(), fs::File::open(folder)?));
        }
    }
    Ok(found
        .into_iter()
        .map(|(_, folder, open)| (folder, open))
        .collect())
}

/// Gives the staged file the name `path`, and the file at `path` the staged file's name, in
/// one step. The old file is then the copy that a rollback restores, and nothing is copied.
#[cfg(any(target_os = "linux", target_vendor = "apple"))]
fn exchange(staged: &Path, path: &Path) -> std::io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let name = |path: &Path| {
        CString::new(path.as_os_str().as_bytes())
            .map_err(|e| std::io::Error::new(ErrorKind::InvalidInput, e))
    };
    let (from, to) = (name(staged)?, name(path)?);
    // The system call, not glibc's wrapper, which needs glibc 2.28.
    #[cfg(target_os = "linux")]
    let done = unsafe {
        const RENAME_EXCHANGE: libc::c_uint = 2;
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD,
            from.as_ptr(),
            libc::AT_FDCWD,
            to.as_ptr(),
            RENAME_EXCHANGE,
        ) == 0
    };
    #[cfg(target_vendor = "apple")]
    let done = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_SWAP) == 0 };
    if done {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

#[cfg(not(any(target_os = "linux", target_vendor = "apple")))]
fn exchange(_staged: &Path, _path: &Path) -> std::io::Result<()> {
    Err(ErrorKind::Unsupported.into())
}

/// Staging and rollback must use exactly the same immutable input and output.
trait WriteSource: Sync {
    fn original(&self) -> Option<&[u8]>;
    fn output(&self) -> Cow<'_, [u8]>;
    fn write_output(&self, to: &mut fs::File) -> std::io::Result<()> {
        to.write_all(&self.output())
    }
    fn matches_output(&self, bytes: &[u8]) -> bool {
        bytes == self.output().as_ref()
    }
    fn new_file(&self) -> Option<&Document> {
        None
    }
}

impl WriteSource for Patched {
    fn original(&self) -> Option<&[u8]> {
        Some(&self.original)
    }
    fn output(&self) -> Cow<'_, [u8]> {
        let [a, b, c] = self.parts();
        let mut out = Vec::with_capacity(a.len() + b.len() + c.len());
        out.extend_from_slice(a);
        out.extend_from_slice(b);
        out.extend_from_slice(c);
        Cow::Owned(out)
    }
    fn write_output(&self, to: &mut fs::File) -> std::io::Result<()> {
        write_slices(to, &self.parts())
    }
    fn matches_output(&self, bytes: &[u8]) -> bool {
        let [a, b, c] = self.parts();
        bytes.len() == a.len() + b.len() + c.len()
            && bytes.starts_with(a)
            && bytes[a.len()..a.len() + b.len()] == *b
            && bytes.ends_with(c)
    }
}

impl WriteSource for Document {
    fn original(&self) -> Option<&[u8]> {
        self.original.as_deref()
    }
    fn output(&self) -> Cow<'_, [u8]> {
        self.write_bytes()
    }
    fn new_file(&self) -> Option<&Document> {
        self.original.is_none().then_some(self)
    }
}

/// Retain one snapshot and a constant-size plan even for dense literal edits.
/// Materialize changed bytes only while staging a file. A rollback
/// reconstructs them from the same snapshot, never from the current file.
pub(crate) enum Replacement<'a> {
    Ready(Document),
    Literal {
        original: Vec<u8>,
        first: usize,
        count: usize,
        finder: &'a memchr::memmem::Finder<'static>,
        insert: &'a str,
    },
}

impl WriteSource for Replacement<'_> {
    fn original(&self) -> Option<&[u8]> {
        match self {
            Self::Ready(doc) => doc.original(),
            Self::Literal { original, .. } => Some(original),
        }
    }
    fn output(&self) -> Cow<'_, [u8]> {
        let (original, first, count, finder, insert) = match self {
            Self::Ready(doc) => return doc.write_bytes(),
            Self::Literal {
                original,
                first,
                count,
                finder,
                insert,
            } => (original, *first, *count, finder, insert.as_bytes()),
        };
        let width = finder.needle().len();
        let size = original.len() - width * count + insert.len() * count;
        let mut bytes = Vec::with_capacity(size);
        bytes.extend_from_slice(&original[..first]);
        bytes.extend_from_slice(insert);
        let mut rest = &original[first + width..];
        for _ in 1..count {
            let start = finder.find(rest).expect("match in immutable snapshot");
            bytes.extend_from_slice(&rest[..start]);
            bytes.extend_from_slice(insert);
            rest = &rest[start + width..];
        }
        bytes.extend_from_slice(rest);
        Cow::Owned(bytes)
    }
}

// Only bench/compare.py opts into this build and supplies its disposable src tree.
// Keep normal discovery, validation and reporting, changing only the write step.
#[cfg(bykit_bench)]
pub(crate) fn overwrite_fixture(documents: &BTreeMap<PathBuf, Replacement<'_>>) -> Result<()> {
    let root = std::env::var_os("BYKIT_BENCH_REPLACE_ROOT")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| input("missing benchmark fixture root"))?;
    let root = fs::canonicalize(root)?;
    let src = fs::canonicalize(root.join("src"))?;
    if fs::canonicalize(".")? != root
        || src.parent() != Some(root.as_path())
        || documents.keys().any(|p| !p.starts_with(&src))
    {
        return Err(input(
            "refusing in-place writes outside the benchmark fixture",
        ));
    }
    let results = in_parallel(documents.iter().collect(), |(path, doc)| {
        let output = doc.output();
        fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(path)
            .and_then(|mut file| file.write_all(&output))
            .map_err(|e| failed(format!("{}: {e} (no rollback)", display(path))))
    });
    results.into_iter().collect()
}

pub(crate) fn commit_replacements(documents: &BTreeMap<PathBuf, Replacement<'_>>) -> Result<()> {
    // Replace never creates files, folders or long-lived handles.
    debug_assert!(documents.values().all(|doc| doc.original().is_some()));
    #[cfg(windows)]
    if documents.len() > WRITERS * 8 {
        let threads = replacement_threads(parallelism(32), documents.len());
        if threads > WRITERS && documents.values().all(small_literal) {
            return write_with_threads(documents, &Folders::new(), threads);
        }
    }
    write(documents, &Folders::new())
}

// Most of a Windows staging worker's time goes to waiting for its temporary
// files to reach the drive. Overlap those waits on large batches, keeping at
// least eight files per extra worker. Cleanup and ordered moves stay unchanged.
#[cfg(windows)]
fn replacement_threads(cpus: usize, files: usize) -> usize {
    (cpus + cpus / 2).min(files / 8)
}

// Each worker materializes its own output. Bound both sizes, including the
// growth from replacing a short needle with a longer string.
#[cfg(windows)]
fn small_literal(doc: &Replacement<'_>) -> bool {
    const LIMIT: usize = 64 * 1024;
    let Replacement::Literal {
        original,
        count,
        finder,
        insert,
        ..
    } = doc
    else {
        return false;
    };
    let growth = insert.len().saturating_sub(finder.needle().len());
    original.len().saturating_add(growth.saturating_mul(*count)) <= LIMIT
}

/// Writes all patched existing files or none.
pub fn commit_patched(documents: &BTreeMap<PathBuf, Patched>) -> Result<()> {
    write(documents, &Folders::new())
}

/// Writes all documents or none. A document without an original is a new file: it never
/// replaces one that exists by then.
pub fn commit(documents: &BTreeMap<PathBuf, Document>) -> Result<()> {
    #[cfg(unix)]
    let _limit = OpenFiles::allow(kept_open(documents));
    let mut folders = Folders::new();
    let result = create_folders(documents, &mut folders).and_then(|()| write(documents, &folders));
    if result.is_err() {
        // The staged files in them are gone by now; a directory with other content stays.
        remove_folders(folders);
    }
    result
}

/// The files `commit` keeps open until it is done: each new file, and each directory it
/// creates. Changed files are not kept open.
#[cfg(unix)]
fn kept_open(documents: &BTreeMap<PathBuf, Document>) -> usize {
    let mut folders = std::collections::BTreeSet::new();
    for (path, doc) in documents {
        if let (Some(existing), Some(parent)) = (&doc.existing, path.parent()) {
            folders.extend(parent.ancestors().take_while(|folder| *folder != existing));
        }
    }
    let files = documents.values().filter(|doc| doc.original.is_none());
    files.count() + folders.len()
}

/// Raises the soft limit of open files while `commit` keeps more open than it allows, and
/// puts it back after. The usual soft limit on macOS is 256. Best effort: if the system
/// refuses, opening a file reports the limit.
#[cfg(unix)]
struct OpenFiles(Option<libc::rlimit>);

#[cfg(unix)]
impl OpenFiles {
    fn allow(kept: usize) -> Self {
        // Room for the files that are open anyway, and the two per thread that `write` stages.
        let wanted = (kept as libc::rlim_t).saturating_add(64);
        let mut limit = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) } != 0
            || limit.rlim_cur >= wanted
        {
            return Self(None);
        }
        // macOS refuses a soft limit above the per-process maximum, even under an unlimited
        // hard limit.
        #[cfg(target_os = "macos")]
        let ceiling =
            max_files_per_process().map_or(limit.rlim_max, |most| most.min(limit.rlim_max));
        #[cfg(not(target_os = "macos"))]
        let ceiling = limit.rlim_max;
        let raised = libc::rlimit {
            rlim_cur: wanted.min(ceiling),
            ..limit
        };
        let done = unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &raised) } == 0;
        Self(done.then_some(limit))
    }
}

/// `kern.maxfilesperproc`, or `None` if the system does not say.
#[cfg(target_os = "macos")]
fn max_files_per_process() -> Option<libc::rlim_t> {
    let mut most: libc::c_int = 0;
    let mut size = std::mem::size_of::<libc::c_int>();
    // SAFETY: the name is NUL-terminated and the output is an int of the size passed.
    let status = unsafe {
        libc::sysctlbyname(
            c"kern.maxfilesperproc".as_ptr(),
            (&mut most as *mut libc::c_int).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (status == 0 && most > 0).then_some(most as libc::rlim_t)
}

#[cfg(unix)]
impl Drop for OpenFiles {
    fn drop(&mut self) {
        if let Some(limit) = self.0 {
            unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &limit) };
        }
    }
}

/// A directory that did not exist when the plan was checked, as this call created or found
/// it.
struct Folder {
    /// `None` if the file system does not tell.
    id: Option<(u64, u64)>,
    /// While it is open, the system cannot give its identity to another one.
    _open: Option<fs::File>,
    created: bool,
}

/// Each directory comes after the ones above it.
type Folders = BTreeMap<PathBuf, Folder>;

impl Folder {
    /// `None` if `path` is not a directory, or is a link.
    fn find(path: &Path, created: bool) -> Option<Self> {
        let (id, _open) = match crate::mv::open_folder(path) {
            Ok((id, open)) => (Some(id), open),
            Err(_) if fs::symlink_metadata(path).is_ok_and(|m| m.is_dir()) => (None, None),
            Err(_) => return None,
        };
        Some(Self { id, _open, created })
    }

    /// Whether `path` still leads to this directory, as far as the file system tells.
    fn is_at(&self, path: &Path) -> bool {
        self.id.is_none() || crate::mv::identity(path).ok() == self.id
    }
}

/// Creates the directories that new files need and records them.
fn create_folders(documents: &BTreeMap<PathBuf, Document>, folders: &mut Folders) -> Result<()> {
    for (path, doc) in documents {
        let (Some(existing), Some(parent)) = (&doc.existing, path.parent()) else {
            continue;
        };
        let changed = |folder: &Path| {
            let folder = display(folder);
            input(format!("{folder}: changed during validation"))
        };
        if let Some(folder) = replaced_folder(path, doc, folders) {
            return Err(changed(folder));
        }
        let missing: Vec<&Path> = parent
            .ancestors()
            .take_while(|folder| *folder != existing.as_path())
            .collect();
        for folder in missing.into_iter().rev() {
            // From another file of this call.
            if folders.contains_key(folder) {
                continue;
            }
            let created = match fs::create_dir(folder) {
                Ok(()) => true,
                // Another program was faster, or it is another spelling of a known one.
                Err(e) if e.kind() == ErrorKind::AlreadyExists => false,
                Err(e) => return Err(failed(format!("{}: {e}", display(folder)))),
            };
            let found = Folder::find(folder, created).ok_or_else(|| changed(folder))?;
            folders.insert(folder.to_path_buf(), found);
        }
    }
    Ok(())
}

/// A directory above a new file that is no longer the one it was. The path was resolved when
/// the plan was checked; a link put there since then could lead anywhere.
fn replaced_folder<'a>(path: &'a Path, doc: &'a Document, folders: &Folders) -> Option<&'a Path> {
    let existing = doc.existing.as_deref()?;
    if fs::canonicalize(existing).ok().as_deref() != Some(existing) {
        return Some(existing);
    }
    path.ancestors().skip(1).find(|&folder| {
        let known = folders.get(folder);
        known.is_some_and(|known| !known.is_at(folder))
    })
}

/// Fails if a directory above a new file was replaced.
fn check_folders(path: &Path, doc: &Document, folders: &Folders) -> std::io::Result<()> {
    match replaced_folder(path, doc, folders) {
        None => Ok(()),
        Some(folder) => Err(std::io::Error::other(format!(
            "the directory {} changed during validation",
            display(folder)
        ))),
    }
}

/// Removes the directories that this call created, deepest first, but not another one that
/// has the name by now. `remove_dir` fails on one that has content.
fn remove_folders(mut folders: Folders) {
    // This closes the others. One of them can be a created one with another spelling.
    folders.retain(|_, folder| folder.created);
    for (path, folder) in folders.into_iter().rev() {
        let ours = folder.id.is_some() && folder.is_at(&path);
        // Windows may keep the name of an open directory until it is closed.
        drop(folder);
        if ours {
            let _ = fs::remove_dir(path);
        }
    }
}

/// How to undo one written file.
enum Undo {
    /// A closed temporary file with the old text: the old file itself under a temporary
    /// name, or a copy of it.
    Restore(TempPath),
    /// A new file and its identity. While the file is open, the system cannot give that
    /// identity to another one.
    Remove(fs::File, Option<(u64, u64)>),
}

impl Undo {
    fn run(self, path: &Path, doc: &impl WriteSource) -> std::io::Result<()> {
        match self {
            Self::Restore(backup) => {
                if !fs::read(path).is_ok_and(|now| doc.matches_output(&now)) {
                    // A newer change by someone else stays, and so does the old text.
                    return Err(keep(backup, "changed since, not restored"));
                }
                // A failed sync still leaves the right bytes for this process to rename. Windows
                // only flushes a handle that may write.
                let file = fs::OpenOptions::new()
                    .read(true)
                    .write(cfg!(windows))
                    .open(&backup);
                let _ = file.and_then(|file| file.sync_all());
                persist_existing(backup, path).map_err(|e| keep(e.path, &e.error.to_string()))
            }
            Self::Remove(file, id) => {
                let ours =
                    is_file(path, id) && fs::read(path).is_ok_and(|now| doc.matches_output(&now));
                // Windows may keep an open file's name until it is closed, and then the
                // directory would not be empty.
                drop(file);
                if !ours {
                    return Err(std::io::Error::other("changed since, not removed"));
                }
                fs::remove_file(path)
            }
        }
    }
}

/// Leaves the file with the old text on the disk, and says where it is.
fn keep(mut backup: TempPath, reason: &str) -> std::io::Error {
    let path = backup.to_path_buf();
    // Also if `keep`, which makes it a normal file, fails.
    backup.disable_cleanup(true);
    let _ = backup.keep();
    std::io::Error::other(format!("{reason}; the old text is in {}", display(&path)))
}

/// Whether `path` is still the file with this identity.
fn is_file(path: &Path, id: Option<(u64, u64)>) -> bool {
    id.is_some() && crate::mv::identity(path).ok() == id
}

/// Gives the staged file its name, but fails when `path` exists or a directory above it was
/// replaced.
fn persist_new(
    temp: NamedTempFile,
    path: &Path,
    doc: &Document,
    folders: &Folders,
) -> std::io::Result<Undo> {
    // If the path leads elsewhere only after this check, the staged file is not found
    // there, so it cannot get its name there either.
    check_folders(path, doc, folders)?;
    let error = match temp.persist_noclobber(path) {
        Ok(file) => {
            let id = crate::mv::identity_of(&file).ok();
            return Ok(Undo::Remove(file, id));
        }
        Err(e) => e.error,
    };
    if error.kind() == ErrorKind::AlreadyExists {
        return Err(error);
    }
    // Some file systems have neither hard links nor a rename that cannot replace a file.
    // Write under the final name there: `create_new` fails when the name is taken.
    let Ok(mut file) = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    else {
        return Err(error);
    };
    let id = crate::mv::identity_of(&file).ok();
    // This file was not staged, so look again before it gets its text.
    let result = check_folders(path, doc, folders)
        .and_then(|()| file.write_all(&doc.bytes()))
        .and_then(|()| file.sync_all());
    if let Err(error) = result {
        let ours = is_file(path, id);
        drop(file);
        if ours {
            let _ = fs::remove_file(path);
        }
        return Err(error);
    }
    Ok(Undo::Remove(file, id))
}

/// Whether `exchange` can work here. Elsewhere the old text is copied before the rename.
const EXCHANGES: bool = cfg!(any(target_os = "linux", target_vendor = "apple"));

// On Windows TempPath::persist resets every attribute to NORMAL before moving
// the file. Create replacements and rollback copies with their final attributes
// instead, leaving only the checked move in the serial part of the commit.
#[cfg(windows)]
fn stage_windows(
    path: &Path,
    original: &[u8],
    doc: &impl WriteSource,
    batch: &Batch,
) -> Result<Staged> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_NOT_CONTENT_INDEXED, FILE_ATTRIBUTE_SYSTEM,
    };
    let changed = || input(format!("{}: changed during validation", display(path)));
    let source = fs::File::open(path).map_err(|_| changed())?;
    let meta = source.metadata().map_err(|_| changed())?;
    if !meta.is_file() || meta.len() != original.len() as u64 {
        return Err(changed());
    }
    if !matches_original(source, original) {
        return Err(changed());
    }
    // Preserve user-visible flags. Never inherit TEMPORARY or set READONLY on
    // the scratch files. Windows still refuses to replace a read-only target.
    let attrs = meta.file_attributes()
        & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM | FILE_ATTRIBUTE_NOT_CONTENT_INDEXED);
    let make_temp = || {
        tempfile::Builder::new().make_in(parent_folder(path), |name| {
            fs::OpenOptions::new()
                .create_new(true)
                .read(true)
                .write(true)
                .attributes(attrs)
                .open(name)
        })
    };
    let error = |e| failed(format!("{}: cannot write: {e}", display(path)));
    let backup = make_temp()
        .and_then(|mut file| {
            file.write_all(original)?;
            Ok(file.into_temp_path())
        })
        .map_err(error)?;
    let temp = make_temp()
        .and_then(|mut file| {
            doc.write_output(file.as_file_mut())?;
            batch.write_out_windows(file.as_file(), file.path(), path)?;
            Ok(file.into_temp_path())
        })
        .map_err(error)?;
    Ok(Staged::Replace(temp, Some(backup)))
}

#[cfg(windows)]
fn persist_existing(
    mut temp: TempPath,
    path: &Path,
) -> std::result::Result<(), tempfile::PathPersistError> {
    if let Err(error) = crate::mv::move_windows(&temp, path, true) {
        return Err(tempfile::PathPersistError { error, path: temp });
    }
    temp.disable_cleanup(true);
    Ok(())
}

#[cfg(not(windows))]
fn persist_existing(
    temp: TempPath,
    path: &Path,
) -> std::result::Result<(), tempfile::PathPersistError> {
    temp.persist(path)
}

/// Compare the entire stream, including EOF, without allocating another file
/// per writer. A short read alone never proves the file ended.
fn matches_original(source: impl Read, expected: &[u8]) -> bool {
    if cfg!(windows) && expected.len() <= 2048 {
        compare_stream(source, expected, &mut [0; 2048])
    } else {
        compare_stream(source, expected, &mut [0; 16 * 1024])
    }
}

fn compare_stream(mut source: impl Read, mut expected: &[u8], buf: &mut [u8]) -> bool {
    loop {
        match source.read(buf) {
            Ok(0) => return expected.is_empty(),
            Ok(n) => match expected.strip_prefix(&buf[..n]) {
                Some(rest) => expected = rest,
                None => return false,
            },
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return false,
        }
    }
}

/// A document staged for `write`.
enum Staged {
    /// The new text of an existing file, and a copy of its old text where `exchange` does not
    /// work. Neither is open, so the open files do not grow with the number of files.
    Replace(TempPath, Option<TempPath>),
    /// A new file stays open: its identity guards the rollback.
    New(NamedTempFile),
}

impl Staged {
    fn new<'a, D: WriteSource>(
        (path, doc): (&'a PathBuf, &'a D),
        batch: &Batch,
    ) -> Result<(&'a PathBuf, &'a D, Self)> {
        let flush = batch.each;
        #[cfg(windows)]
        if let Some(original) = doc.original() {
            return Ok((path, doc, stage_windows(path, original, doc, batch)?));
        }
        let unchanged = match doc.original() {
            Some(original) => fs::File::open(path).is_ok_and(|f| matches_original(f, original)),
            None => fs::read(path).is_err(),
        };
        if !unchanged {
            return Err(input(format!(
                "{}: changed during validation",
                display(path)
            )));
        }
        let staged = match doc.original() {
            Some(original) => {
                // A backup is only read back if a rename in this run fails, so it is synced
                // then, not up front.
                let backup = if EXCHANGES {
                    None
                } else {
                    Some(stage(path, original, Flush::None, true)?.into_temp_path())
                };
                // The text of an existing file can be private, also if that file is gone by now.
                let temp = stage_source(path, doc, flush, true)?;
                Self::Replace(temp.into_temp_path(), backup)
            }
            None => {
                let private = fs::symlink_metadata(path).is_ok();
                Self::New(stage_source(path, doc, flush, private)?)
            }
        };
        Ok((path, doc, staged))
    }

    fn temp(&self) -> &Path {
        match self {
            Self::Replace(temp, _) => temp,
            Self::New(temp) => temp.path(),
        }
    }

    /// Gives the staged file its name, and says how to undo that.
    fn place(
        self,
        path: &Path,
        doc: &impl WriteSource,
        folders: &Folders,
    ) -> std::io::Result<Undo> {
        let (temp, backup) = match self {
            Self::New(temp) => {
                return persist_new(temp, path, doc.new_file().expect("new file"), folders)
            }
            Self::Replace(temp, backup) => (temp, backup),
        };
        // Staging can take a while, so look again right before the rename.
        let original = doc.original().expect("replaced file");
        if !fs::File::open(path).is_ok_and(|f| matches_original(f, original)) {
            return Err(std::io::Error::other("changed during validation"));
        }
        if backup.is_none() && exchange(&temp, path).is_ok() {
            // A directory put at the path since the check now has the staged name.
            if fs::symlink_metadata(&temp).is_ok_and(|found| found.is_dir()) {
                let _ = exchange(&temp, path);
                return Err(std::io::Error::other("changed during validation"));
            }
            return Ok(Undo::Restore(temp));
        }
        let backup = match backup {
            Some(backup) => backup,
            // The file system has no exchange. The copy is made before its own file is
            // replaced, so a rollback still never needs room on the disk.
            None => stage_beside(path, original, Flush::None, true)?.into_temp_path(),
        };
        persist_existing(temp, path).map_err(|e| e.error)?;
        Ok(Undo::Restore(backup))
    }
}

/// Minimum cleanup items before spawning worker threads to unlink temporary files.
const PARALLEL_DROP_MIN: usize = 32;
/// Stack size for file-staging worker threads, which only open and write temp files.
const WRITER_STACK_BYTES: usize = 256 * 1024;

fn write(documents: &BTreeMap<PathBuf, impl WriteSource>, folders: &Folders) -> Result<()> {
    let threads = parallelism(WRITERS).min(documents.len().div_ceil(4).max(1));
    write_with_threads(documents, folders, threads)
}

fn write_with_threads(
    documents: &BTreeMap<PathBuf, impl WriteSource>,
    folders: &Folders,
    threads: usize,
) -> Result<()> {
    // Stage every output, and where needed a rollback copy, before touching any destination.
    // Files are staged in parallel; the first failure in path order is returned and dropping
    // the staged temporaries removes them all. Each output is on the disk before its rename
    // so a crash never leaves a short file under the real name.
    let batch = Batch::new(documents);
    let staged = parallel_map_with_stack(
        threads,
        Some(WRITER_STACK_BYTES),
        documents.iter().collect(),
        |document| Staged::new(document, &batch),
    )
    .into_iter()
    .collect::<Result<Vec<_>>>()?;
    let temps = staged
        .iter()
        .map(|(path, _, temp)| (path.as_path(), temp.temp()));
    batch.finish(temps)?;
    // Renames run one at a time in path order and stop at the first failure, so a rollback
    // only ever touches files this run has already replaced; a file later in the order is
    // never overwritten and then restored over someone else's change.
    let mut written = Vec::with_capacity(staged.len());
    let mut pending = staged.into_iter();
    let mut failure = None;
    for (path, doc, staged) in pending.by_ref() {
        match staged.place(path, doc, folders) {
            Ok(undo) => written.push((path, doc, undo)),
            Err(error) => {
                failure = Some((path, error));
                break;
            }
        }
    }
    // removing a few hundred staged files is slow on Windows, so spread it out
    let rest: Vec<_> = pending.collect();
    if rest.len() >= PARALLEL_DROP_MIN {
        parallel_map_with_stack(parallelism(WRITERS), Some(WRITER_STACK_BYTES), rest, drop);
    } else {
        drop(rest);
    }
    let Some((path, error)) = failure else {
        // This removes the old texts.
        if written.len() >= PARALLEL_DROP_MIN {
            parallel_map_with_stack(
                parallelism(WRITERS),
                Some(WRITER_STACK_BYTES),
                written,
                drop,
            );
        } else {
            drop(written);
        }
        return Ok(());
    };
    let mut rollback_errors = Vec::new();
    for (path, doc, undo) in written.into_iter().rev() {
        if let Err(e) = undo.run(path, doc) {
            rollback_errors.push(format!("{}: {e}", display(path)));
        }
    }
    Err(failed(format!(
        "{}: {}; rollback errors: {:?}",
        display(path),
        error,
        rollback_errors
    )))
}

/// Threads that create and remove the temporary files of `write`. On macOS, more of them
/// only contend in the kernel: for 800 files, 16 took 60% more CPU than 4 in the same time.
/// On Windows, 16 took half the time of 4.
const WRITERS: usize = if cfg!(target_vendor = "apple") { 4 } else { 16 };

/// Threads of `in_parallel`, which mostly reads files. On macOS, 16 took 2.5 times the CPU
/// time of 4 to read 4,000 files, for 8 ms less; on Linux, 8 took as long as 16 with less CPU.
pub(crate) const READERS: usize = if cfg!(target_vendor = "apple") {
    4
} else if cfg!(windows) {
    16
} else {
    8
};

/// Runs `work` on every item across a few threads and returns the results in input order.
pub fn in_parallel<I: Send, T: Send>(items: Vec<I>, work: impl Fn(I) -> T + Sync) -> Vec<T> {
    in_parallel_up_to(READERS, items, work)
}

/// `in_parallel` on at most `limit` threads.
pub(crate) fn in_parallel_up_to<I: Send, T: Send>(
    limit: usize,
    items: Vec<I>,
    work: impl Fn(I) -> T + Sync,
) -> Vec<T> {
    parallel_map(parallelism(limit), items, work)
}

fn parallelism(limit: usize) -> usize {
    std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .clamp(1, limit)
}

fn parallel_map<I: Send, T: Send>(
    threads: usize,
    items: Vec<I>,
    work: impl Fn(I) -> T + Sync,
) -> Vec<T> {
    parallel_map_with_stack(threads, None, items, work)
}

fn parallel_map_with_stack<I: Send, T: Send>(
    threads: usize,
    stack_size: Option<usize>,
    items: Vec<I>,
    work: impl Fn(I) -> T + Sync,
) -> Vec<T> {
    let threads = threads.min(items.len());
    if threads <= 1 {
        return items.into_iter().map(work).collect();
    }
    let queue = Mutex::new(items.into_iter().enumerate());
    let drain = || {
        let mut done = Vec::new();
        loop {
            let next = queue.lock().unwrap().next();
            let Some((index, item)) = next else {
                break done;
            };
            done.push((index, work(item)));
        }
    };
    let mut results: Vec<(usize, T)> = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(threads - 1);
        for _ in 1..threads {
            let mut builder = std::thread::Builder::new();
            if let Some(size) = stack_size {
                builder = builder.stack_size(size);
            }
            if let Ok(handle) = builder.spawn_scoped(scope, drain) {
                handles.push(handle);
            }
        }
        let mut results = drain();
        for handle in handles {
            results.extend(handle.join().unwrap());
        }
        results
    });
    results.sort_unstable_by_key(|r| r.0);
    results.into_iter().map(|r| r.1).collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    edits: Vec<Edit>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    path: PathBuf,
    old: Option<String>,
    new: Option<String>,
    create: Option<String>,
    #[serde(default)]
    delete: bool,
    #[serde(default)]
    all: bool,
    #[serde(default)]
    overwrite: bool,
    /// Block form: replace from the start of `from` through the end of the next `to`.
    from: Option<String>,
    to: Option<String>,
    /// Add text at the end of the file (a newline is inserted first when missing).
    append: Option<String>,
    /// Line form: replace lines "A:B" (1-based, inclusive) with `new`.
    lines: Option<String>,
    tag: Option<String>,
    /// Grouped form: several `{old, new, all?}` replacements for this one path.
    changes: Option<Vec<Change>>,
    /// Raw patch hunk (never from JSON).
    #[serde(skip)]
    hunk: Option<Hunk>,
}
/// Replaces the whole-line block `old` by the lines `new`. `kept` holds the place of each
/// context line in both.
struct Hunk {
    old: Vec<String>,
    new: Vec<String>,
    kept: Vec<(usize, usize)>,
    unified: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    old: Option<String>,
    new: String,
    #[serde(default)]
    all: bool,
    /// The block and line forms work inside `changes` exactly as at the top level.
    from: Option<String>,
    to: Option<String>,
    lines: Option<String>,
    tag: Option<String>,
}

/// An existing regular file scheduled for deletion.
struct DeletedFile {
    original: Vec<u8>,
    lines: usize,
}
/// One expanded edit and the label errors use to point at it in the plan.
struct Labeled {
    label: String,
    edit: Edit,
}

fn expand(index: usize, edit: Edit) -> Result<Vec<Labeled>> {
    let label = format!("edit {}", index + 1);
    let Some(changes) = edit.changes else {
        return Ok(vec![Labeled { label, edit }]);
    };
    if edit.tag.is_some() {
        return Err(input(format!("{label}: tag requires lines")));
    }
    if edit.old.is_some()
        || edit.new.is_some()
        || edit.create.is_some()
        || edit.delete
        || edit.from.is_some()
        || edit.to.is_some()
        || edit.append.is_some()
        || edit.lines.is_some()
        || edit.all
    {
        return Err(input(format!(
            "{label}: changes cannot be combined with old, new, create, delete, from, to, append, lines or all"
        )));
    }
    Ok(changes
        .into_iter()
        .enumerate()
        .map(|(at, change)| Labeled {
            label: format!("{label}, change {}", at + 1),
            edit: Edit {
                path: edit.path.clone(),
                old: change.old,
                new: Some(change.new),
                create: None,
                delete: false,
                all: change.all,
                overwrite: false,
                from: change.from,
                to: change.to,
                append: None,
                lines: change.lines,
                tag: change.tag,
                changes: None,
                hunk: None,
            },
        })
        .collect())
}

/// Raw patch items as labelled edits: every hunk and every create is one "edit N".
fn patch_edits(text: &str, notes: &mut Vec<String>) -> Result<Vec<Labeled>> {
    Ok(crate::patch::parse(text, notes)?
        .into_iter()
        .enumerate()
        .map(|(index, item)| {
            let blank = |path: PathBuf| Edit {
                path,
                old: None,
                new: None,
                create: None,
                delete: false,
                all: false,
                overwrite: false,
                from: None,
                to: None,
                append: None,
                lines: None,
                tag: None,
                changes: None,
                hunk: None,
            };
            let edit = match item {
                crate::patch::Item::Hunk {
                    path,
                    old,
                    new,
                    kept,
                    unified,
                } => Edit {
                    hunk: Some(Hunk {
                        old,
                        new,
                        kept,
                        unified,
                    }),
                    ..blank(path)
                },
                crate::patch::Item::Fragment {
                    path,
                    old,
                    new,
                    all,
                } => Edit {
                    old: Some(old),
                    new: Some(new),
                    all,
                    ..blank(path)
                },
                crate::patch::Item::Create { path, content } => Edit {
                    create: Some(content),
                    ..blank(path)
                },
                crate::patch::Item::Append { path, content } => Edit {
                    append: Some(content),
                    ..blank(path)
                },
                crate::patch::Item::Delete { path } => Edit {
                    delete: true,
                    ..blank(path)
                },
            };
            Labeled {
                label: format!("edit {}", index + 1),
                edit,
            }
        })
        .collect())
}

const PLAN_SHAPE: &str = r#"expected {"edits":[{"path":"src/a.ts","old":"exact text","new":"replacement"}]} (see bykit edit --help)"#;

pub fn edit(
    plan: &str,
    config: &Config,
    invocation: &mut crate::governance::Invocation,
    output: &crate::edit_report::Options,
) -> Result<crate::paging::Body> {
    if plan.trim().is_empty() {
        return Err(input(format!("empty edit plan; {PLAN_SHAPE}")));
    }
    let mut edits = Vec::new();
    let mut notes = Vec::new();
    if plan.trim_start().starts_with('{') {
        let plan: Plan = serde_json::from_str(plan)
            .map_err(|e| input(format!("invalid edit plan: {e}; {PLAN_SHAPE}")))?;
        for (index, edit) in plan.edits.into_iter().enumerate() {
            edits.extend(expand(index, edit)?);
        }
    } else {
        edits = patch_edits(plan.strip_prefix('\u{feff}').unwrap_or(plan), &mut notes)?;
    }
    invocation.check_paths(edits.iter().map(|edit| edit.edit.path.as_path()))?;
    let total = edits.len();
    let mut documents = BTreeMap::new();
    let mut deletions = BTreeMap::new();
    // Check every edit before reporting, so one retry can fix all of them. A failed edit
    // leaves the in-memory text unchanged; later edits are checked against that text.
    let mut errors = Vec::new();
    for Labeled { label, edit } in edits {
        let unread = (edit.create.is_none() && !edit.delete && !edit.path.exists())
            .then(|| edit.path.clone());
        if let Err(mut error) = apply(edit, &mut documents, &mut deletions) {
            // Code 1: the file could not be read.
            if let Some(path) = unread.filter(|_| error.code == 1) {
                if !error.message.contains("; looked in ") {
                    error.message += &place_of_missing(&path);
                }
            }
            errors.push((label, error));
        }
    }
    if !errors.is_empty() {
        return Err(report(total, errors));
    }
    invocation.check_paths(
        documents
            .keys()
            .chain(deletions.keys())
            .map(PathBuf::as_path),
    )?;
    let mut body = finish(documents, deletions, config, output)?;
    for note in notes {
        body.text.push('\n');
        body.text.push_str(&note);
    }
    Ok(body)
}

/// Joins per-edit failures into one error; nothing has been written at this point.
fn report(total: usize, errors: Vec<(String, crate::Error)>) -> crate::Error {
    let code = if errors.iter().any(|(_, e)| e.code == 2) {
        2
    } else {
        1
    };
    let lines = errors
        .iter()
        .map(|(label, e)| format!("{label}: {}", e.message))
        .collect::<Vec<_>>()
        .join("\n");
    let message = if total == 1 {
        errors.into_iter().map(|(_, e)| e.message).collect()
    } else {
        format!(
            "{} of {total} edits failed; nothing was written\n{lines}",
            errors.len()
        )
    };
    crate::Error {
        message,
        code,
        reason: None,
        phase: None,
    }
}

/// The resolved directory of a file to edit. When it does not exist, only a file that the
/// plan creates can be there; then this also returns the deepest directory that exists.
fn folder_of(
    edit: &Edit,
    documents: &BTreeMap<PathBuf, Document>,
) -> Result<(PathBuf, Option<PathBuf>)> {
    let parent = edit
        .path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let error = match fs::canonicalize(parent) {
        Ok(folder) => return Ok((folder, None)),
        Err(e) => input(format!(
            "{}: {e}{}",
            display(&edit.path),
            looked_in(&edit.path)
        )),
    };
    let Some(name) = edit.path.file_name() else {
        return Err(error);
    };
    let creates = edit.create.is_some();
    // A resolved path skips Windows' own check of the names.
    let problem = edit.path.components().find_map(|part| match part {
        Component::Normal(name) if cfg!(windows) => {
            crate::mv::windows_name_problem(&name.to_string_lossy())
        }
        _ => None,
    });
    if let Some(problem) = problem.filter(|_| creates) {
        return Err(input(format!("{}: {problem}", display(&edit.path))));
    }
    let (existing, folder) = match crate::mv::resolve_folder(parent) {
        Ok(found) => found,
        // A broken link or a file is in the way.
        Err(e) if creates && e.code == 2 => return Err(e),
        Err(_) => return Err(error),
    };
    // A `..` can lead out of the missing directory to one that exists. The system would not
    // open such a path, and a link in that directory would not be followed.
    if folder == existing || !creates && !documents.contains_key(&folder.join(name)) {
        return Err(error);
    }
    Ok((folder, Some(existing)))
}

/// For an error about a missing relative path: the directory it was looked for in. The cause
/// is often a call from another directory.
pub fn looked_in(path: &Path) -> String {
    match std::env::current_dir() {
        Ok(cwd) if path.is_relative() => format!("; looked in {}", cwd.display()),
        _ => String::new(),
    }
}

/// For a missing relative path: where the file is instead, as the ending of an error. The next
/// call can then use it, without a search for the name. The caller is often in the wrong folder
/// of the project, or remembers only a part of the path.
pub fn elsewhere(path: &Path) -> Option<String> {
    const SHOWN: usize = 3;
    const LIMIT: Duration = Duration::from_millis(500);
    let wanted = path.file_name()?;
    if !path.is_relative() || path.to_string_lossy().contains(['*', '?', '[', '{']) {
        return None;
    }
    // The same path from a folder above, within this repository.
    let mut up = PathBuf::new();
    let mut folder = std::env::current_dir().ok()?;
    while !folder.join(".git").exists() && folder.pop() {
        up.push("..");
        if folder.join(path).exists() && folder.join(".git").exists() {
            return Some(format!("; it is {}", display(&up.join(path))));
        }
    }
    // Outside a repository the folder can be as large as a whole disk.
    if !folder.join(".git").exists() {
        return None;
    }
    let started = Instant::now();
    let (found, late) = (Mutex::new(Vec::new()), AtomicBool::new(false));
    // In parallel: one thread needs seconds for a large repository.
    ignore::WalkBuilder::new(".")
        .require_git(false)
        .hidden(false)
        .filter_entry(|entry| entry.file_name() != ".git")
        .threads(8)
        .build_parallel()
        .run(|| {
            Box::new(|entry| {
                if started.elapsed() > LIMIT {
                    late.store(true, Ordering::Relaxed);
                    return ignore::WalkState::Quit;
                }
                if let Ok(entry) = entry {
                    if entry.file_name() == wanted && entry.depth() > 0 {
                        let place = entry.path().strip_prefix(".").unwrap_or(entry.path());
                        found.lock().unwrap().push(place.to_path_buf());
                    }
                }
                ignore::WalkState::Continue
            })
        });
    if late.into_inner() {
        return None;
    }
    let mut found = found.into_inner().unwrap();
    // The places that share the most folders with the given path come first.
    let shared = |place: &Path| {
        let given = path.components().rev();
        given
            .zip(place.components().rev())
            .take_while(|(a, b)| a == b)
            .count()
    };
    found.sort_by(|a, b| shared(b).cmp(&shared(a)).then_with(|| a.cmp(b)));
    let best = shared(found.first()?);
    found.retain(|place| shared(place) == best);
    // Many files with a common name, such as `index.ts`, say nothing.
    (found.len() <= SHOWN).then(|| {
        let names: Vec<String> = found.iter().map(|place| display(place)).collect();
        format!("; found {}", names.join(", "))
    })
}

/// `looked_in` with the place where the file is instead.
fn place_of_missing(path: &Path) -> String {
    looked_in(path) + &elsewhere(path).unwrap_or_default()
}

fn apply(
    edit: Edit,
    documents: &mut BTreeMap<PathBuf, Document>,
    deletions: &mut BTreeMap<PathBuf, DeletedFile>,
) -> Result<()> {
    {
        if edit.tag.is_some() && edit.lines.is_none() {
            return Err(input("tag requires lines"));
        }
        let block = edit.from.is_some() || edit.to.is_some() || edit.lines.is_some();
        if edit.delete {
            if edit.old.is_some()
                || edit.new.is_some()
                || edit.create.is_some()
                || edit.all
                || edit.overwrite
                || block
                || edit.append.is_some()
                || edit.hunk.is_some()
            {
                return Err(input(
                    "delete cannot include old, new, create, from, to, append, lines, overwrite or all",
                ));
            }
            let (parent, _) = folder_of(&edit, documents)?;
            let name = edit
                .path
                .file_name()
                .ok_or_else(|| input("edit path must name a file"))?;
            if documents.contains_key(&parent.join(name)) {
                return Err(input(format!(
                    "{}: cannot both edit and delete the same file",
                    display(&edit.path)
                )));
            }
            let metadata = fs::symlink_metadata(&edit.path).map_err(|e| {
                if e.kind() == ErrorKind::NotFound {
                    input(format!(
                        "{}: file not found{}",
                        display(&edit.path),
                        looked_in(&edit.path)
                    ))
                } else {
                    failed(format!("{}: {e}", display(&edit.path)))
                }
            })?;
            if metadata.is_dir() {
                return Err(input(format!(
                    "{}: cannot delete a directory",
                    display(&edit.path)
                )));
            }
            if !metadata.is_file() {
                return Err(input(format!(
                    "{}: expected a regular file",
                    display(&edit.path)
                )));
            }
            let path = fs::canonicalize(&edit.path)?;
            if documents.contains_key(&path) {
                return Err(input(format!(
                    "{}: cannot both edit and delete the same file",
                    display(&edit.path)
                )));
            }
            if deletions.contains_key(&path) {
                return Err(input(format!(
                    "{}: duplicate delete for the same file",
                    display(&edit.path)
                )));
            }
            let original = read_bytes(&path)?;
            let lines = match decode_text(&path, &original) {
                Ok(decoded) => decoded.raw.replace("\r\n", "\n").lines().count(),
                Err(_) => 0,
            };
            deletions.insert(path, DeletedFile { original, lines });
            return Ok(());
        }
        let (parent, existing) = folder_of(&edit, documents)?;
        let name = edit
            .path
            .file_name()
            .ok_or_else(|| input("edit path must name a file"))?;
        let path = if edit.path.exists() {
            fs::canonicalize(&edit.path)?
        } else {
            parent.join(name)
        };
        if deletions.contains_key(&path) {
            return Err(input(format!(
                "{}: cannot both edit and delete the same file",
                display(&edit.path)
            )));
        }
        if let Some(create) = edit.create {
            if edit.old.is_some()
                || edit.new.is_some()
                || edit.all
                || block
                || edit.append.is_some()
            {
                return Err(input(
                    "create cannot include old, new, from, to, append or all",
                ));
            }
            if (path.exists() || documents.contains_key(&path)) && !edit.overwrite {
                return Err(input(format!("{}: file exists", display(&edit.path))));
            }
            if let Some(doc) = documents.get_mut(&path) {
                if doc.original.is_none() {
                    *doc = Document::create(&path, create, doc.existing.take())?;
                } else {
                    doc.set(create);
                }
            } else {
                // Without `overwrite`, it did not exist above. If it does by now, it must
                // not be replaced, so it is not loaded.
                let doc = if edit.overwrite && path.exists() {
                    let mut doc = Document::load(&path)?;
                    doc.set(create);
                    doc
                } else {
                    Document::create(&path, create, existing)?
                };
                documents.insert(path, doc);
            }
        } else if let Some(hunk) = edit.hunk {
            let doc = loaded(documents, &path)?;
            let (edits, cut) = hunk_edits(&doc.text, &hunk)
                .map_err(|e| input(format!("{}: {e}", display(&edit.path))))?;
            doc.splice(&edits);
            // Nothing before the first edit moved, so its place is the same in the new text.
            if let Some((first, _)) = edits.first().filter(|_| cut) {
                doc.cut.push(first.start);
            }
        } else if edit.overwrite {
            return Err(input("overwrite requires create"));
        } else if let Some(text) = edit.append {
            if edit.old.is_some() || edit.new.is_some() || edit.all || block {
                return Err(input("append cannot include old, new, from, to or all"));
            }
            let doc = loaded(documents, &path)?;
            let mut text = text.replace("\r\n", "\n");
            if !whole(&doc.text) {
                text.insert(0, '\n');
            }
            let end = doc.text.len();
            doc.splice(&[(end..end, text)]);
        } else if let Some(range) = edit.lines {
            if edit.old.is_some() || edit.all || edit.from.is_some() || edit.to.is_some() {
                return Err(input("lines cannot include old, from, to or all"));
            }
            let new = edit
                .new
                .ok_or_else(|| input(format!("{}: a lines edit needs new", display(&edit.path))))?;
            let doc = loaded(documents, &path)?;
            if let Some(tag) = edit.tag {
                let (first, last) = line_range(&range)
                    .map_err(|e| input(format!("{}: {e}", display(&edit.path))))?;
                if line_tag(doc, first, last).as_deref() != Some(tag.as_str()) {
                    return Err(input(format!(
                        "{}: file changed (line tag mismatch for {first}:{last})",
                        display(&edit.path)
                    )));
                }
                if !unmoved(doc, first, last) {
                    return Err(input(format!(
                        "{}: earlier edits of this call changed or moved lines {first}:{last}, so their tag cannot be used (edit the last lines first)",
                        display(&edit.path)
                    )));
                }
            }
            let edit = replace_lines(&doc.text, &range, &new.replace("\r\n", "\n"))
                .map_err(|e| input(format!("{}: {e}", display(&edit.path))))?;
            doc.splice(&[edit]);
        } else if block {
            let (Some(from), Some(to), Some(new)) = (edit.from, edit.to, edit.new) else {
                return Err(input(format!(
                    "{}: a block edit needs from, to and new",
                    display(&edit.path)
                )));
            };
            if edit.old.is_some() || edit.all || from.is_empty() || to.is_empty() {
                return Err(input("from/to need non-empty anchors and no old or all"));
            }
            let (from, to) = (from.replace("\r\n", "\n"), to.replace("\r\n", "\n"));
            let doc = loaded(documents, &path)?;
            let found = occurrences(&doc.text, &from);
            let count = found.len();
            if count != 1 {
                let hint = if count == 0 {
                    miss_hint(&doc.text, &from, 0)
                } else {
                    format!(
                        " ({}); make from longer so it is unique",
                        match_lines(&doc.text, &found)
                    )
                };
                return Err(input(format!(
                    "{}: from matched {count} times{hint}",
                    display(&edit.path)
                )));
            }
            let start = found[0];
            let after = start + from.len();
            let Some(offset) = doc.text[after..].find(&to) else {
                let line = doc.text[..start].matches('\n').count() + 1;
                return Err(input(format!(
                    "{}: to not found after from (from is at line {line}){}",
                    display(&edit.path),
                    miss_hint(
                        &doc.text[after..],
                        &to,
                        doc.text[..after].matches('\n').count()
                    )
                )));
            };
            let end = after + offset + to.len();
            doc.splice(&[(start..end, new.replace("\r\n", "\n"))]);
        } else {
            let old = edit.old.ok_or_else(|| {
                input(format!(
                    "{}: edit requires old and new, or create; {PLAN_SHAPE}",
                    display(&edit.path)
                ))
            })?;
            let new = edit.new.ok_or_else(|| {
                input(format!(
                    "{}: edit requires new; {PLAN_SHAPE}",
                    display(&edit.path)
                ))
            })?;
            if old.is_empty() {
                return Err(input("old must not be empty"));
            }
            // The document is held with LF line ends; an anchor copied with CRLF must match it.
            let (old, new) = (old.replace("\r\n", "\n"), new.replace("\r\n", "\n"));
            let doc = loaded(documents, &path)?;
            let found = occurrences(&doc.text, &old);
            let count = found.len();
            if count == 0 || (!edit.all && count != 1) {
                let hint = if count == 0 {
                    miss_hint(&doc.text, &old, 0) + &already_there(doc, &new)
                } else {
                    format!(
                        " ({}); add surrounding text to make old unique, use \"lines\", or set \"all\": true",
                        match_lines(&doc.text, &found)
                    )
                };
                return Err(input(format!(
                    "{}: anchor matched {count} times{hint}",
                    display(&edit.path)
                )));
            }
            let edits: Vec<_> = doc
                .text
                .match_indices(&old)
                .map(|(at, found)| (at..at + found.len(), new.as_str()))
                .collect();
            doc.splice(&edits);
        }
    }
    Ok(())
}

/// Ranges of a text and what takes their place.
type Splices = Vec<(Range<usize>, String)>;

/// For a hunk whose whole lines are not in `text`: the first line of its old text, when that
/// text is there exactly once and what the hunk leaves out cannot change what is meant. With
/// it, the new lines. A context line at either end may be a part of its line if other lines
/// place the hunk and nothing is added beyond it. A removed first line may lack its indentation,
/// which its one replacement then gets. A removed line that lacks more is never taken:
/// `-return a` and `+return a + b` on `return a + b` would double the rest.
fn cut_ends(
    text: &str,
    old: &[String],
    new: &[String],
    kept: &[(usize, usize)],
) -> Option<(usize, Vec<String>)> {
    let [at] = occurrences(text, &old.join("\n"))[..] else {
        return None;
    };
    let end = at + old.iter().map(|line| line.len() + 1).sum::<usize>() - 1;
    let start = text[..at].rfind('\n').map_or(0, |n| n + 1);
    let stop = text[end..].find('\n').map_or(text.len(), |n| end + n);
    let (before, after) = (&text[start..at], &text[end..stop]);
    let word = |c: char| c.is_alphanumeric() || c == '_';
    // `x = 1` is no part of `x = 10`.
    let splits = |a: &str, b: &str| {
        a.chars().next_back().is_some_and(word) && b.chars().next().is_some_and(word)
    };
    let indented = |line: &str| line.trim().is_empty() || line.starts_with(char::is_whitespace);
    let (first, last) = (old.first()?, old.last()?);
    let mut new = new.to_vec();
    if !before.is_empty() {
        if kept.first() == Some(&(0, 0)) {
            if old.len() < 2 || first.trim().is_empty() || splits(before, first) {
                return None;
            }
        } else {
            let removes = kept.first().is_none_or(|&(line, _)| line > 0);
            let added = kept.first().map_or(new.len(), |&(_, line)| line);
            if !removes
                || added != 1
                || !before.trim().is_empty()
                || indented(first)
                || indented(&new[0])
            {
                return None;
            }
            new[0].insert_str(0, before);
        }
    }
    // An extra `\r` has its own hint.
    let whole = after.is_empty();
    if !whole
        && (after.bytes().all(|b| b == b'\r')
            || kept.last() != Some(&(old.len() - 1, new.len().wrapping_sub(1)))
            || old.len() < 2
            || last.trim().is_empty()
            || splits(last, after))
    {
        return None;
    }
    Some((text[..at].matches('\n').count(), new))
}

/// The edits that apply `hunk`, whose `old` block must occur exactly once in `text`. They
/// leave out the context lines. The flag says that a line of `old` was only a part of its
/// line.
fn hunk_edits(
    text: &str,
    Hunk {
        old,
        new,
        kept,
        unified,
    }: &Hunk,
) -> std::result::Result<(Splices, bool), String> {
    if old.is_empty() {
        return Err("a hunk needs at least one context or '-' line to locate it".into());
    }
    let lines: Vec<&str> = text.split('\n').collect();
    // A unified hunk without an EOF marker describes terminated lines only.
    // split()'s final item is either the empty sentinel after the last LF or
    // a real unterminated line. Neither is available to a unified hunk.
    let searchable = lines.len() - usize::from(*unified);
    let matches = |i: usize| lines[i..i + old.len()].iter().zip(old).all(|(a, b)| a == b);
    let at: Vec<usize> = (0..searchable.saturating_sub(old.len() - 1))
        .filter(|&i| matches(i))
        .collect();
    // A unified diff has whole lines by construction.
    let cut = (at.is_empty() && !*unified)
        .then(|| cut_ends(text, old, new, kept))
        .flatten();
    let found = match &cut {
        Some((first, new)) => Some((*first, new.as_slice())),
        None => (at.len() == 1).then(|| (at[0], new.as_slice())),
    };
    if let Some((first, new)) = found {
        // Where each line starts; the last line has no line break.
        let mut starts = Vec::with_capacity(lines.len());
        let mut at = 0;
        for line in &lines {
            starts.push(at);
            at += line.len() + 1;
        }
        let mut edits = Vec::new();
        let (mut from, mut to) = (0usize, 0usize);
        for &(kept_old, kept_new) in kept.iter().chain([&(old.len(), new.len())]) {
            let (a, b) = (first + from, first + kept_old);
            let added = &new[to..kept_new];
            (from, to) = (kept_old + 1, kept_new + 1);
            if a == b && added.is_empty() {
                continue;
            }
            edits.push(if let Some(&end) = starts.get(b) {
                let added: String = added.iter().flat_map(|l| [l.as_str(), "\n"]).collect();
                (starts[a]..end, added)
            } else if let Some(&start) = starts.get(a).filter(|_| !added.is_empty()) {
                (start..text.len(), added.join("\n"))
            } else {
                // Lines after the last one, or the last ones are removed: either way
                // the line break before them belongs to the change.
                let start = starts.get(a).map_or(text.len(), |s| s.saturating_sub(1));
                let added: String = added.iter().flat_map(|l| ["\n", l.as_str()]).collect();
                (start..text.len(), added)
            });
        }
        return Ok((edits, cut.is_some()));
    }
    match at.as_slice() {
        [] if *unified
            && !text.ends_with('\n')
            && lines.len() >= old.len()
            && matches(lines.len() - old.len()) =>
        {
            Err("hunk matched 0 times: the final line has no newline; unified hunks require terminated lines".into())
        }
        [] => Err(format!(
            "hunk matched 0 times{}",
            miss_hint(text, &old.join("\n"), 0)
        )),
        many => {
            let shown: Vec<String> = many.iter().take(5).map(|i| (i + 1).to_string()).collect();
            let more = many.len().saturating_sub(5);
            Err(format!(
                "hunk matched {} times (line {}{}); add context lines to make it unique",
                many.len(),
                shown.join(", "),
                if more > 0 {
                    format!(" and {more} more")
                } else {
                    String::new()
                }
            ))
        }
    }
}

/// Where `needle` (not empty) occurs in `text`. Overlapping matches count: `aa` occurs twice
/// in `aaa`. Takes linear time (Knuth-Morris-Pratt), also in repetitive text.
fn occurrences(text: &str, needle: &str) -> Vec<usize> {
    let bytes = needle.as_bytes();
    // For each prefix, the length of its longest shorter prefix that it also ends with.
    let mut borders = vec![0; bytes.len()];
    let mut matched = 0usize;
    for i in 1..bytes.len() {
        while matched > 0 && bytes[i] != bytes[matched] {
            matched = borders[matched - 1];
        }
        if bytes[i] == bytes[matched] {
            matched += 1;
        }
        borders[i] = matched;
    }
    if matched == 0 {
        // The needle never ends as it starts, so matches cannot overlap.
        return text.match_indices(needle).map(|(at, _)| at).collect();
    }
    // Whole UTF-8 characters only match at character boundaries, so bytes are enough.
    let mut found = Vec::new();
    matched = 0;
    for (i, &byte) in text.as_bytes().iter().enumerate() {
        while matched > 0 && byte != bytes[matched] {
            matched = borders[matched - 1];
        }
        if byte == bytes[matched] {
            matched += 1;
        }
        if matched == bytes.len() {
            found.push(i + 1 - matched);
            matched = borders[matched - 1];
        }
    }
    found
}

/// Says where the `new` text of a missed edit already is, if that is exactly one place. It
/// must also be there before the earlier edits of the plan, and the line is the one on disk:
/// nothing of the plan is written. A `new` with fewer than 10 characters, not counting
/// whitespace, could be there by chance, so it says nothing.
fn already_there(doc: &Document, new: &str) -> String {
    const MIN: usize = 10;
    if new.chars().filter(|c| !c.is_whitespace()).count() < MIN
        || occurrences(&doc.text, new).len() != 1
    {
        return String::new();
    }
    let original = doc.original_text();
    let [at] = occurrences(original, new)[..] else {
        return String::new();
    };
    // A leading line break belongs to the line before the text.
    let text = at + new.len() - new.trim_start().len();
    let line = original[..text].matches('\n').count() + 1;
    let place = if doc.text == original {
        ""
    } else {
        " of the file on disk"
    };
    format!("; new text already at line {line}{place}")
}

/// "lines 3, 9 and 14" for the first few of the places `found` in `text`.
fn match_lines(text: &str, found: &[usize]) -> String {
    const SHOWN: usize = 5;
    let more = found.len().saturating_sub(SHOWN);
    let mut shown: Vec<String> = found
        .iter()
        .take(SHOWN)
        .map(|&at| (text[..at].matches('\n').count() + 1).to_string())
        .collect();
    let last = shown.pop().unwrap_or_default();
    let mut list = if shown.is_empty() {
        format!("line {last}")
    } else {
        format!("lines {} and {last}", shown.join(", "))
    };
    if more > 0 {
        list.push_str(&format!(" and {more} more"));
    }
    list
}

fn finish(
    mut documents: BTreeMap<PathBuf, Document>,
    deletions: BTreeMap<PathBuf, DeletedFile>,
    config: &Config,
    output: &crate::edit_report::Options,
) -> Result<crate::paging::Body> {
    if !output.check {
        for (path, deleted) in &deletions {
            let unchanged = fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
                && fs::read(path).ok().as_deref() == Some(deleted.original.as_slice());
            if !unchanged {
                return Err(input(format!(
                    "{}: changed during validation",
                    display(path)
                )));
            }
        }
        // Stage deletions via same-directory renames before committing edits so any rename or
        // commit failure rolls back every deletion cleanly instead of leaving partial state.
        let mut trashed: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(deletions.len());
        let pid = std::process::id();
        let restore_trashed = |items: &[(PathBuf, PathBuf)]| {
            for (orig, temp) in items.iter().rev() {
                let _ = fs::rename(temp, orig);
            }
        };
        for (idx, path) in deletions.keys().enumerate() {
            let parent = path.parent().unwrap_or_else(|| Path::new("."));
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
            let mut trash = parent.join(format!(".{name}.bykit-del-{pid}-{idx}"));
            let mut salt = 0usize;
            while trash.exists() {
                salt += 1;
                trash = parent.join(format!(".{name}.bykit-del-{pid}-{idx}-{salt}"));
            }
            if let Err(error) = fs::rename(path, &trash) {
                restore_trashed(&trashed);
                return Err(failed(format!("{}: cannot delete: {error}", display(path))));
            }
            trashed.push((path.clone(), trash));
        }
        if !documents.is_empty() {
            if let Err(error) = commit(&documents) {
                restore_trashed(&trashed);
                return Err(error);
            }
        }
        for (_, trash) in &trashed {
            let _ = fs::remove_file(trash);
        }
    }
    if let Some(format) = config.format.as_ref().filter(|_| !output.check) {
        let paths: Vec<_> = documents
            .keys()
            .filter(|p| {
                p.extension()
                    .is_some_and(|ext| format.extensions.iter().any(|e| ext == e.as_str()))
            })
            .collect();
        if !paths.is_empty() {
            let program = format
                .command
                .first()
                .ok_or_else(|| input("format.command is empty"))?;
            // Capture formatter chatter: it must obey the same output budget. Files, not
            // pipes: a background process it leaves running would keep a pipe open.
            let mut errors = tempfile::tempfile()?;
            crate::process::keep_own_handles();
            let status = Command::new(formatter_program(program))
                .args(&format.command[1..])
                .args(paths)
                .stdin(Stdio::null())
                .stdout(tempfile::tempfile()?)
                .stderr(errors.try_clone()?)
                .status()?;
            // Formatters may rewrite encoding; restore each document's original style/BOM.
            let mut formatted = BTreeMap::new();
            for (path, original) in &documents {
                let mut doc = Document::load(path)?;
                doc.restyle(original);
                formatted.insert(path.clone(), doc);
            }
            commit(&formatted)?;
            for (path, formatted) in formatted {
                documents.get_mut(&path).expect("touched file").text = formatted.text;
            }
            if !status.success() {
                let mut text = Vec::new();
                errors.rewind()?;
                errors.read_to_end(&mut text)?;
                return Err(failed(format!(
                    "edits written; formatter failed: {}",
                    String::from_utf8_lossy(&text)
                )));
            }
        }
    }
    let changes: Vec<_> = documents
        .iter()
        .map(|(path, doc)| {
            // Text with exact endings can hold a `\r` before its line ending, like the original.
            let new = if doc.mixed() {
                doc.text.clone()
            } else {
                doc.text.replace("\r\n", "\n")
            };
            let cut: Vec<usize> = doc
                .cut
                .iter()
                .map(|&at| {
                    let before = &new.as_bytes()[..at.min(new.len())];
                    before.iter().filter(|&&b| b == b'\n').count()
                })
                .collect();
            let mut change = crate::edit_report::FileChange::new(
                display(path),
                doc.original_text(),
                new,
                doc.original.is_none(),
            );
            change.cut = cut;
            change
        })
        .collect();
    let mut body = crate::edit_report::report(&changes, output);
    if !deletions.is_empty() {
        let verb = if output.check {
            "would delete"
        } else {
            "deleted"
        };
        let deleted_lines: Vec<String> = deletions
            .keys()
            .map(|path| format!("{verb} {}", display(path)))
            .collect();
        let deleted_block = deleted_lines.join("\n");
        if body.text.is_empty() {
            body.text = deleted_block;
        } else if let Some(at) = body.text.find("\n\n") {
            body.text.insert(at, '\n');
            body.text.insert_str(at + 1, &deleted_block);
        } else if let Some(prefix) = body.text.strip_suffix("nothing written (--check)") {
            body.text = format!("{prefix}{deleted_block}\nnothing written (--check)");
        } else {
            body.text.push('\n');
            body.text.push_str(&deleted_block);
        }
        if let Some(fields) = body.fields.as_mut() {
            if let Some(serde_json::Value::Array(files)) = fields.get_mut("files") {
                for (path, deleted) in &deletions {
                    files.push(serde_json::json!({
                        "path": display(path),
                        "added": 0,
                        "removed": deleted.lines,
                        "created": false,
                        "deleted": true,
                        "places": [],
                    }));
                }
            }
        }
    }
    Ok(body)
}

/// Why an anchor missed, when it can be told: an escaping slip (a real line break or tab
/// where the file has the two characters `\n` / `\t`, common when JSON passes through a
/// shell), whitespace-only differences, the closest line when the first line is absent, or
/// how far the anchor matched line by line. Leading blank lines of the anchor are skipped
/// for the comparison. `offset` is the number of file lines before `text`, so reported line
/// numbers are file line numbers when `text` is a slice.
fn miss_hint(text: &str, anchor: &str, offset: usize) -> String {
    let literal = anchor.replace('\n', "\\n").replace('\t', "\\t");
    if literal != anchor && text.contains(&literal) {
        return "; the file has a literal \\n or \\t (backslash) where your text has a line \
                break or tab: write \\\\n in JSON, or put the plan in a file and use --file"
            .into();
    }
    let line_at = |at: usize| offset + text[..at].matches('\n').count() + 1;
    let lines: Vec<&str> = anchor.lines().collect();
    let Some(skip) = lines.iter().position(|l| !l.trim().is_empty()) else {
        return "; old has only blank lines".into();
    };
    let lines = &lines[skip..];
    let first = lines[0];
    // The occurrence of the first line that matches the most following anchor lines.
    let best = text
        .match_indices(first)
        .map(|(at, _)| {
            // The anchor may stop mid-line, so its last line only needs to start the file line.
            let same = lines
                .iter()
                .zip(text[at..].lines())
                .enumerate()
                .take_while(|(i, (a, b))| *a == b || (*i + 1 == lines.len() && b.starts_with(**a)))
                .count();
            (at, same)
        })
        .max_by_key(|&(at, same)| (same, std::cmp::Reverse(at)));
    let Some((at, same)) = best else {
        let hint = first_line_hint(text, first, &line_at);
        // Only a line that is missing outright needs the file's text to compare with.
        if hint.contains("is not in the file") {
            return hint + &closest_window(text, lines, offset);
        }
        return hint;
    };
    let line = line_at(at);
    if same < lines.len() {
        let file_line = text[at..]
            .lines()
            .nth(same)
            .map(|l| format!("the file has {:?}", clip(l)))
            .unwrap_or_else(|| "the file ends there".into());
        format!(
            "; first line found at line {line}, but anchor line {} differs: {:?}; {file_line}{}",
            skip + same + 1,
            clip(lines[same]),
            closest_window(text, lines, offset)
        )
    } else if skip > 0 {
        format!(
            "; the text matches from line {line} without its {skip} leading blank line(s): \
             drop them from the anchor"
        )
    } else {
        // Every line is there, so one at an end is only a part of its line in the file, or
        // the anchor ends with a line break or blank line that is not there.
        let returns = |(a, b): (&str, &&str)| a.strip_suffix('\r') == Some(*b);
        if text[at..].split('\n').zip(lines).any(returns) {
            return format!(
                "; every line matches from line {line}, but the file has an extra \\r before \
                 a line break"
            );
        }
        let last = line + lines.len() - 1;
        let start = text[..at].rfind('\n').map_or(0, |n| n + 1);
        let shown = text[at..].lines().nth(lines.len() - 1).unwrap_or_default();
        let rest = shown.strip_prefix(lines[lines.len() - 1]);
        let whole = "copy the whole line, or use an `@@ old` fragment or JSON `old` for a part";
        match rest.filter(|rest| !rest.is_empty()) {
            Some(rest) => format!(
                "; every line matches from line {line}, but line {last} of the file goes on \
                 with {:?}: {whole}",
                clip(rest)
            ),
            None if start < at => format!(
                "; every line matches from line {line}, but that line of the file starts with \
                 {:?}: {whole}",
                clip(&text[start..at])
            ),
            None => format!(
                "; every line matches from line {line}, but the file does not have the line \
                 break or blank line after line {last}"
            ),
        }
    }
}

/// The words of a line, for a similarity that ignores spacing and punctuation.
fn words(line: &str) -> std::collections::HashSet<&str> {
    line.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|word| !word.is_empty())
        .collect()
}

/// How alike two lines are, 0 to 1: 1 when they differ only in spacing, else the share of
/// words they have in common.
fn line_likeness(
    a: &str,
    a_words: &std::collections::HashSet<&str>,
    b: &str,
    b_words: &std::collections::HashSet<&str>,
) -> f32 {
    if a.split_whitespace().eq(b.split_whitespace()) {
        return 1.0;
    }
    let union = a_words.union(b_words).count();
    if union == 0 {
        return 0.0;
    }
    a_words.intersection(b_words).count() as f32 / union as f32
}

/// The lines of the file that look most like the anchor, with their line numbers, so a
/// failed edit can be fixed without reading the file again. Empty when nothing is close.
fn closest_window(text: &str, anchor: &[&str], offset: usize) -> String {
    // Enough lines to place the window; longer anchors cost more and add little.
    const COMPARED: usize = 20;
    const MIN_SHOWN: usize = 3;
    const MAX_SHOWN: usize = 5;
    const THRESHOLD: f32 = 0.3;
    let anchor: Vec<&str> = anchor
        .iter()
        .copied()
        .filter(|line| !line.trim().is_empty())
        .take(COMPARED)
        .collect();
    let file: Vec<&str> = text.lines().collect();
    if anchor.is_empty() || file.is_empty() {
        return String::new();
    }
    let anchor_words: Vec<_> = anchor.iter().map(|line| words(line)).collect();
    let file_words: Vec<_> = file.iter().map(|line| words(line)).collect();
    let mut best: Option<(f32, usize)> = None;
    for start in 0..file.len() {
        let mut score = 0.0;
        for (j, line) in anchor.iter().enumerate() {
            if let Some(file_line) = file.get(start + j) {
                score += line_likeness(file_line, &file_words[start + j], line, &anchor_words[j]);
            }
        }
        let score = score / anchor.len() as f32;
        if best.is_none_or(|(top, _)| score > top) {
            best = Some((score, start));
        }
    }
    let Some((_, start)) = best.filter(|(score, _)| *score >= THRESHOLD) else {
        return String::new();
    };
    let shown = anchor.len().clamp(MIN_SHOWN, MAX_SHOWN);
    let end = (start + shown).min(file.len());
    let rows: Vec<String> = (start..end)
        .map(|index| format!("\n    {}: {}", offset + index + 1, clip(file[index])))
        .collect();
    format!("\n  closest lines in the file:{}", rows.concat())
}

/// Explains a first anchor line that occurs nowhere: whitespace-only differences, or the
/// most similar line of the file.
fn first_line_hint(text: &str, first: &str, line_at: &dyn Fn(usize) -> usize) -> String {
    let tabs = |s: &str| {
        let indent = &s[..s.len() - s.trim_start().len()];
        (indent.contains('\t'), indent.contains(' '))
    };
    let trimmed_end = first.trim_end();
    if trimmed_end != first {
        if let Some(at) = text.find(trimmed_end) {
            return format!(
                "; its first line differs only in trailing whitespace (line {})",
                line_at(at)
            );
        }
    }
    let core = first.trim();
    if let Some(at) = text.find(core) {
        let start = text[..at].rfind('\n').map_or(0, |n| n + 1);
        let file_line = text[start..].lines().next().unwrap_or_default();
        let kind = if tabs(file_line) != tabs(first) {
            " (tabs versus spaces)"
        } else {
            ""
        };
        return format!(
            "; its first line differs only in indentation{kind} (line {})",
            line_at(at)
        );
    }
    let mut closest: Option<(f32, usize, &str)> = None;
    let mut start = 0;
    for file_line in text.split_inclusive('\n') {
        let candidate = file_line.trim();
        let (a, b) = (candidate.chars().count(), core.chars().count());
        // Only lines of comparable length can be a near miss; this also bounds the cost.
        if !candidate.is_empty() && a.max(b) <= 2 * a.min(b) && a.max(b) <= 400 {
            let ratio = similar::TextDiff::from_chars(candidate, core).ratio();
            if ratio >= 0.6 && closest.is_none_or(|(best, ..)| ratio > best) {
                closest = Some((ratio, start, candidate));
            }
        }
        start += file_line.len();
    }
    match closest {
        Some((_, at, candidate)) => format!(
            "; its first line is not in the file; closest is line {}: {:?}",
            line_at(at),
            clip(candidate)
        ),
        None => {
            "; its first line is not in the file; reread the file and copy the current text".into()
        }
    }
}

pub fn clip(text: &str) -> String {
    const MAX: usize = 80;
    if text.chars().count() <= MAX {
        text.into()
    } else {
        format!("{}…", text.chars().take(MAX).collect::<String>())
    }
}

/// The lines of "A:B" or "A-B", 1-based and inclusive.
fn line_range(range: &str) -> std::result::Result<(usize, usize), String> {
    let usage = || format!("lines expects \"A:B\" (1-based, inclusive), got {range:?}");
    let (a, b) = range.split_once([':', '-']).ok_or_else(usage)?;
    Ok((
        a.trim().parse().map_err(|_| usage())?,
        b.trim().parse().map_err(|_| usage())?,
    ))
}

/// Whether these lines, which exist in the original, are still the same ones after the edits
/// so far. Equal text alone is not enough: the same line can occur twice. So either
/// everything up to them is unchanged, or the number of lines is.
fn unmoved(doc: &Document, first: usize, last: usize) -> bool {
    let lines = |text: &str| -> Vec<String> {
        let lines = text.split_inclusive('\n').take(last);
        lines.map(str::to_owned).collect()
    };
    let original = doc.original_text();
    let (now, before) = (lines(&doc.text), lines(original));
    now.get(first - 1..last) == before.get(first - 1..last)
        && (now == before || doc.text.lines().count() == original.lines().count())
}

/// A short hash of the original bytes of these lines, which finds accidental changes. `None`
/// if they do not exist.
pub fn line_tag(doc: &Document, first: usize, last: usize) -> Option<String> {
    let bytes = doc.original.as_deref()?;
    if first == 0 || last < first {
        return None;
    }
    let (bytes, newline): (&[u8], &[u8]) = match doc.utf16 {
        Some(true) => (&bytes[2..], b"\n\0"),
        Some(false) => (&bytes[2..], b"\0\n"),
        None => (bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes), b"\n"),
    };
    let mut starts = std::iter::once(0).chain(
        bytes
            .chunks_exact(newline.len())
            .enumerate()
            .filter(|(_, unit)| *unit == newline)
            .map(|(index, _)| (index + 1) * newline.len())
            .take_while(|&offset| offset < bytes.len()),
    );
    let start = starts.nth(first - 1)?;
    let end = starts.nth(last - first);
    let end = match end {
        Some(end) => end,
        None if start < bytes.len() && doc.original_text().lines().count() == last => bytes.len(),
        None => return None,
    };
    // 64-bit FNV-1a over the original bytes, excluding the BOM.
    let hash = bytes[start..end]
        .iter()
        .fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        });
    Some(format!("{hash:016x}"))
}

/// The edit that replaces lines "A:B" (also "A-B", 1-based, inclusive) of LF text with `new`; a
/// `new` that does not end in a newline gets one, so the following line stays on its own line.
fn replace_lines(
    text: &str,
    range: &str,
    new: &str,
) -> std::result::Result<(Range<usize>, String), String> {
    let (first, last) = line_range(range)?;
    let total = text.lines().count();
    if first == 0 || first > last || last > total {
        return Err(format!(
            "lines {first}:{last} outside the file's {}",
            crate::search::plural(total, "line")
        ));
    }
    let offsets: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let start = offsets[first - 1];
    let end = offsets.get(last).copied().unwrap_or(text.len());
    let mut replacement = new.to_owned();
    if !replacement.is_empty() && !replacement.ends_with('\n') && end < text.len() {
        replacement.push('\n');
    }
    Ok((start..end, replacement))
}

fn loaded<'a>(
    documents: &'a mut BTreeMap<PathBuf, Document>,
    path: &Path,
) -> Result<&'a mut Document> {
    if !documents.contains_key(path) {
        documents.insert(path.to_path_buf(), Document::load(path)?);
    }
    Ok(documents.get_mut(path).expect("inserted document"))
}

pub fn display(path: &Path) -> String {
    let cwd = std::env::current_dir()
        .and_then(fs::canonicalize)
        .unwrap_or_default();
    path.strip_prefix(cwd)
        .unwrap_or(path)
        .display()
        .to_string()
        .replace(std::path::MAIN_SEPARATOR, "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(raw: &str) -> Document {
        Document::from_bytes(Path::new("a"), raw.as_bytes().to_vec()).unwrap()
    }

    fn written(doc: &Document) -> String {
        String::from_utf8(doc.bytes()).unwrap()
    }

    #[test]
    fn validation_requires_exact_bytes_through_eof() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("read failed"))
            }
        }
        let original = vec![b'x'; 32 * 1024 + 7];
        let (first, rest) = original.split_at(5);
        assert!(matches_original(first.chain(rest), &original));
        assert!(matches_original(&[][..], &[]));
        assert!(!matches_original(first, &original));
        assert!(!matches_original(&original[..], first));
        assert!(!matches_original(
            original.as_slice().chain(Broken),
            &original
        ));
        assert!(!matches_original(
            original.as_slice().chain(&b"!"[..]),
            &original
        ));
        let mut changed = original.clone();
        changed[16 * 1024] = b'y';
        assert!(!matches_original(&changed[..], &original));
        for len in [2047, 2048, 2049] {
            let small = &original[..len];
            assert!(matches_original(small, small));
            assert!(!matches_original(&original[..len + 1], small));
            assert!(!matches_original(small.chain(Broken), small));
        }
    }

    #[cfg(windows)]
    #[test]
    fn replacement_staging_is_bounded_by_work_and_expanded_size() {
        assert!(replacement_threads(32, 40) <= WRITERS);
        assert!(replacement_threads(8, 800) <= WRITERS);
        assert_eq!(replacement_threads(32, 192), 24);
        assert_eq!(replacement_threads(32, 800), 48);

        let finder = memchr::memmem::Finder::new(b"x");
        let small = |len, insert| {
            small_literal(&Replacement::Literal {
                original: vec![b'x'; len],
                first: 0,
                count: len,
                finder: &finder,
                insert,
            })
        };
        assert!(small(32768, "xx"));
        assert!(!small(32769, "xx"));
        assert!(small(65536, ""));
        assert!(!small(65537, ""));
        assert!(!small_literal(&Replacement::Ready(document("abc"))));
    }

    #[test]
    fn staging_borrows_plain_text_and_reports_use_the_captured_original() {
        let mut doc = document("old\n");
        doc.text = "new\n".into();
        assert!(matches!(doc.write_bytes(), Cow::Borrowed(b"new\n")));
        assert!(doc.original_text.get().is_none());
        assert_eq!(doc.original_text(), "old\n");
        doc.text = "new\r\n".into();
        assert_eq!(doc.write_bytes().as_ref(), b"new\n");
        assert_eq!(Document::new("created".into()).original_text(), "");

        for raw in ["\u{feff}old\r\n", "old\r\nend\n", "a\rb\n"] {
            let mut doc = document(raw);
            assert_eq!(doc.write_bytes().as_ref(), raw.as_bytes());
            assert!(doc.original_text.get().is_none());
            doc.text.clear();
            assert_eq!(
                doc.original_text(),
                raw.trim_start_matches('\u{feff}').replace("\r\n", "\n")
            );
        }
        for little in [true, false] {
            let bytes: Vec<_> = "\u{feff}önce\r\n"
                .encode_utf16()
                .flat_map(|u| {
                    if little {
                        u.to_le_bytes()
                    } else {
                        u.to_be_bytes()
                    }
                })
                .collect();
            let mut doc = Document::from_bytes(Path::new("test"), bytes.clone()).unwrap();
            assert_eq!(doc.bytes(), bytes);
            assert!(doc.original_text.get().is_none());
            doc.text.clear();
            assert_eq!(doc.original_text(), "önce\n");
        }
    }

    /// Three lines with the same text and every mix of endings.
    fn equal_lines() -> impl Iterator<Item = [&'static str; 3]> {
        (0..8).map(|bits| [1, 2, 4].map(|bit| if bits & bit == 0 { "x\n" } else { "x\r\n" }))
    }

    #[test]
    fn an_unchanged_document_is_written_back_byte_for_byte() {
        for raw in [
            "a\r\nb\nc",
            "a\nb\r\n",
            "\n\r\n",
            "a\r\r\nb\nc\rd\r\n",
            "\r\n\r\r\n\n",
            // One kind of ending, and a `\r` outside a CRLF.
            "a\r\r\nb\r\n",
            "\r\r\r\n",
            "a\rb\n",
            "a\r",
        ] {
            let doc = document(raw);
            assert!(doc.mixed(), "{raw:?}");
            assert_eq!(written(&doc), raw);
        }
        for raw in ["", "a", "a\nb\n", "a\r\nb\r\n"] {
            let doc = document(raw);
            assert!(!doc.mixed(), "{raw:?}");
            assert_eq!(written(&doc), raw);
        }
    }

    #[test]
    fn a_removed_line_never_changes_the_endings_of_equal_lines() {
        for lines in equal_lines() {
            for gone in 0..3 {
                let mut doc = document(&lines.concat());
                doc.splice(&[(gone * 2..gone * 2 + 2, "")]);
                let mut left = lines.to_vec();
                left.remove(gone);
                assert_eq!(written(&doc), left.concat(), "{lines:?} without {gone}");
            }
            // The first and the last line at once.
            let mut doc = document(&lines.concat());
            doc.splice(&[(0..2, ""), (4..6, "")]);
            assert_eq!(written(&doc), lines[1], "{lines:?}");
        }
    }

    #[test]
    fn a_hunk_keeps_the_endings_of_its_context_lines() {
        for lines in equal_lines() {
            for gone in 0..3 {
                let mut doc = document(&lines.concat());
                let x = |count| vec!["x".to_owned(); count];
                let kept = (0..3)
                    .filter(|&line| line != gone)
                    .enumerate()
                    .map(|(new, old)| (old, new))
                    .collect();
                let hunk = Hunk {
                    old: x(3),
                    new: x(2),
                    kept,
                    unified: false,
                };
                let edits = hunk_edits(&doc.text, &hunk).unwrap().0;
                doc.splice(&edits);
                let mut left = lines.to_vec();
                left.remove(gone);
                assert_eq!(written(&doc), left.concat(), "{lines:?} without {gone}");
            }
        }
    }

    #[test]
    fn hunks_join_lines_as_before() {
        let block = |text: &str| -> Vec<String> { text.chars().map(String::from).collect() };
        // Each letter is a line; the capital ones are added.
        for text in ["abc", "abc\n", "a", "\nabc"] {
            for (old, new, kept) in [
                ("abc", "", vec![]),
                ("abc", "ac", vec![(0, 0), (2, 1)]),
                ("abc", "ab", vec![(0, 0), (1, 1)]),
                ("abc", "bc", vec![(1, 0), (2, 1)]),
                ("abc", "abcXY", vec![(0, 0), (1, 1), (2, 2)]),
                ("abc", "XaYbc", vec![(0, 1), (1, 3), (2, 4)]),
                ("abc", "X", vec![]),
                ("bc", "bX", vec![(0, 0)]),
                ("a", "", vec![]),
                ("a", "XY", vec![]),
            ] {
                let text = text.replace("abc", "a\nb\nc");
                let (old, new) = (block(old), block(new));
                let lines: Vec<&str> = text.split('\n').collect();
                let Some(at) = lines.windows(old.len()).position(|found| found == old) else {
                    continue;
                };
                let mut expected = lines[..at].to_vec();
                expected.extend(new.iter().map(String::as_str));
                expected.extend(&lines[at + old.len()..]);
                let expected = expected.join("\n");
                let mut doc = document(&text);
                let edits = hunk_edits(
                    &text,
                    &Hunk {
                        old,
                        new,
                        kept,
                        unified: false,
                    },
                )
                .unwrap()
                .0;
                doc.splice(&edits);
                assert_eq!(doc.text, expected, "{text:?} {edits:?}");
            }
        }
    }

    #[test]
    fn new_lines_take_the_ending_of_the_replaced_line_or_the_one_above() {
        for (raw, range, new, expected) in [
            // One edit, at byte positions of the text with LF endings.
            ("a\r\nb\nc\n", 0..1, "a\nnew", "a\r\nnew\r\nb\nc\n"),
            ("a\r\nb\nc\r\n", 2..3, "x\ny", "a\r\nx\ny\nc\r\n"),
            ("a\nb\r\nc\n", 2..2, "new\n", "a\nnew\nb\r\nc\n"),
            ("a\r\nb\n", 0..0, "new\n", "new\r\na\r\nb\n"),
            // The line before a removed one is only context.
            ("a\r\nb\nc\n", 1..3, "", "a\r\nc\n"),
            ("a\nb\r\nc\n", 0..3, "a", "a\nc\n"),
            // The end of the file.
            ("a\nb\r\n", 4..4, "c\n", "a\nb\r\nc\r\n"),
            ("a\r\nb\nc", 5..5, "\nd\n", "a\r\nb\nc\nd\n"),
            ("a\r\nb\n", 0..4, "", ""),
        ] {
            let mut doc = document(raw);
            doc.splice(&[(range.clone(), new)]);
            assert_eq!(written(&doc), expected, "{raw:?} {range:?} {new:?}");
        }
    }

    #[test]
    fn several_edits_of_one_line_and_of_neighbours_are_exact() {
        let raw = "a a\r\na\n\na a a\r\nb\na";
        let mut doc = document(raw);
        for (old, new) in [("a", "long"), ("long", "b\nc"), ("b\nc", "a")] {
            let edits: Vec<_> = doc
                .text
                .match_indices(old)
                .map(|(at, found)| (at..at + found.len(), new))
                .collect();
            let expected = doc.text.replace(old, new);
            doc.splice(&edits);
            assert_eq!(doc.text, expected);
            let endings = doc.endings().unwrap();
            assert_eq!(endings.crlf.len(), breaks(&doc.text));
        }
        assert_eq!(written(&doc), raw);
    }

    #[test]
    fn a_text_that_is_set_directly_keeps_the_endings_of_equal_lines() {
        let mut doc = document("a\r\nb\nc\r\nd\n");
        doc.text = "a\r\nnew\r\nc\r\nd\r\n".into();
        assert_eq!(written(&doc), "a\r\nnew\nc\r\nd\n");
        doc.set("a\r\nd\r\n".into());
        assert_eq!(doc.text, "a\nd\n");
        assert_eq!(written(&doc), "a\r\nd\n");
    }

    #[test]
    fn an_edit_neither_drops_nor_adds_a_return() {
        for (raw, range, new, expected) in [
            // One edit, at byte positions of the text with LF endings.
            ("a\r\r\nb\r\n", 3..4, "x", "a\r\r\nx\r\n"),
            ("a\r\r\nb\r\n", 0..2, "x\r", "x\r\r\nb\r\n"),
            ("a\r\r\nb\r\n", 1..2, "", "a\r\nb\r\n"),
            // The edit brings a `\r` and a `\n` of the file together.
            ("a\rb\n", 2..3, "", "a\r\n"),
            ("a\r", 2..2, "\nb\n", "a\r\nb\n"),
            // This `\r` only repeats the line ending.
            ("a\rb\r\nc\r\n", 2..3, "x\r", "a\rx\r\nc\r\n"),
            ("a\nb\r\n", 0..1, "x\r", "x\nb\r\n"),
        ] {
            let mut doc = document(raw);
            doc.splice(&[(range.clone(), new)]);
            assert_eq!(written(&doc), expected, "{raw:?} {range:?} {new:?}");
        }
    }

    #[test]
    fn a_text_that_is_set_directly_keeps_the_returns_of_equal_lines() {
        let mut doc = document("a\r\r\nb\r\r\nc\rd\r\n");
        doc.text = "a\nx\nc\rd\n".into();
        assert_eq!(written(&doc), "a\r\r\nx\r\nc\rd\r\n");
        doc.set("a\r\nc\rd\r\n".into());
        assert_eq!(doc.text, "a\r\nc\rd\n");
        assert_eq!(written(&doc), "a\r\r\nc\rd\r\n");
        let mut doc = document("a\r\r\nb\nc\r\n");
        doc.text = "a\nb\nx\n".into();
        assert_eq!(written(&doc), "a\r\r\nb\nx\r\n");
        // Without any CRLF before, there is none after.
        let mut doc = document("a\rb");
        doc.text = "x\ny\n".into();
        assert_eq!(written(&doc), "x\ny\n");
    }

    #[test]
    fn a_formatted_file_gets_its_endings_back() {
        for (raw, formatted, expected) in [
            ("a\r\nb\nc\r\n", "a\nb\nc\n", "a\r\nb\nc\r\n"),
            ("a\r\nb\nc\r\n", "a\r\nnew\r\nc\r\n", "a\r\nnew\nc\r\n"),
            ("a\r\r\nb\r\n", "a\nnew\n", "a\r\r\nnew\r\n"),
            // Files with one kind of ending, as before.
            ("a\r\nb\r\n", "a\r\nb\nc\n", "a\r\nb\r\nc\r\n"),
            ("a\nb\n", "a\r\nb\nc\n", "a\nb\nc\n"),
        ] {
            let mut doc = document(formatted);
            doc.restyle(&document(raw));
            assert_eq!(written(&doc), expected, "{raw:?} {formatted:?}");
        }
    }

    #[test]
    fn a_new_file_never_replaces_one_that_exists() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a");
        let doc = Document::new("mine\n".into());
        let temp = atomic(&path, &doc.bytes()).unwrap();
        fs::write(&path, "theirs").unwrap();
        assert!(persist_new(temp, &path, &doc, &Folders::new()).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"theirs");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_rollback_only_removes_the_file_this_call_made() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a");
        let doc = Document::new("text\n".into());
        let create = || {
            let temp = atomic(&path, &doc.bytes()).unwrap();
            persist_new(temp, &path, &doc, &Folders::new()).unwrap()
        };
        create().run(&path, &doc).unwrap();
        assert!(!path.exists());
        // The same file with other content.
        let undo = create();
        fs::write(&path, "changed").unwrap();
        assert!(undo.run(&path, &doc).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"changed");
        fs::remove_file(&path).unwrap();
        // Another file with the same content.
        let undo = create();
        fs::rename(&path, dir.path().join("moved")).unwrap();
        fs::write(&path, "text\n").unwrap();
        assert!(undo.run(&path, &doc).is_err());
        assert!(path.exists());
    }

    #[test]
    fn a_rollback_restores_only_what_this_call_wrote() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a");
        let doc = Document::new("new\n".into());
        let backup = || Undo::Restore(atomic(&path, b"old\n").unwrap().into_temp_path());
        fs::write(&path, "new\n").unwrap();
        backup().run(&path, &doc).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"old\n");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        // Someone else changed it: their text and the old one are kept.
        fs::write(&path, "theirs\n").unwrap();
        let error = backup().run(&path, &doc).unwrap_err().to_string();
        assert!(error.starts_with("changed since, not restored"), "{error}");
        assert_eq!(fs::read(&path).unwrap(), b"theirs\n");
        let kept: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|other| *other != path)
            .collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(fs::read(&kept[0]).unwrap(), b"old\n");
    }

    #[cfg(windows)]
    #[test]
    fn a_failed_restore_keeps_the_old_text() {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a");
        let doc = Document::new("new\n".into());
        fs::write(&path, "new\n").unwrap();
        let backup = Undo::Restore(atomic(&path, b"old\n").unwrap().into_temp_path());
        // Others can read the file, but not replace it.
        let reader = fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&path)
            .unwrap();
        let error = backup.run(&path, &doc).unwrap_err().to_string();
        assert!(error.contains("; the old text is in "), "{error}");
        drop(reader);
        assert_eq!(fs::read(&path).unwrap(), b"new\n");
        let kept: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|other| *other != path)
            .collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(fs::read(&kept[0]).unwrap(), b"old\n");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn unwritten_data_is_dirty_plus_writeback() {
        let meminfo = "MemTotal:       32000000 kB
Dirty:              1424 kB
Writeback:            16 kB
WritebackTmp:          7 kB
";
        assert_eq!(super::unwritten_kb(meminfo), Some(1440));
        assert_eq!(
            super::unwritten_kb(
                "Dirty: 5 kB
"
            ),
            None
        );
        assert_eq!(
            super::unwritten_kb(
                "Dirty: many kB
Writeback: 0 kB
"
            ),
            None
        );
    }

    #[test]
    fn a_failed_commit_restores_the_changed_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let mut documents = BTreeMap::new();
        for name in ["a", "b"] {
            let path = root.join(name);
            fs::write(&path, format!("old {name}\r\n")).unwrap();
            let mut doc = Document::load(&path).unwrap();
            doc.set("new\n".into());
            documents.insert(path, doc);
        }
        let identity = |name: &str| crate::mv::identity(&root.join(name)).ok();
        let before = [identity("a"), identity("b")];
        // A directory has the name of the last file, so only its rename fails.
        fs::create_dir(root.join("z")).unwrap();
        documents.insert(root.join("z"), Document::new("new\n".into()));
        let error = commit(&documents).unwrap_err();
        assert!(
            error.message.ends_with("rollback errors: []"),
            "{}",
            error.message
        );
        assert_eq!(fs::read(root.join("a")).unwrap(), b"old a\r\n");
        assert_eq!(fs::read(root.join("b")).unwrap(), b"old b\r\n");
        if EXCHANGES {
            // The old files themselves are back, not copies of them.
            assert_eq!([identity("a"), identity("b")], before);
        }
        assert_eq!(fs::read_dir(&root).unwrap().count(), 3);
        // Without the conflict, both are written and nothing else is left.
        fs::remove_dir(root.join("z")).unwrap();
        commit(&documents).unwrap();
        assert_eq!(fs::read(root.join("a")).unwrap(), b"new\r\n");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 3);
    }

    #[test]
    fn a_failed_commit_removes_only_the_directories_it_made() {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let add = |existing: &Path| Document {
            existing: Some(existing.to_path_buf()),
            cut: Vec::new(),
            ..Document::new("new\n".into())
        };
        fs::create_dir(root.join("theirs")).unwrap();
        // A directory has the name of the last file, so only its rename fails.
        fs::create_dir(root.join("z")).unwrap();
        let documents = BTreeMap::from([
            (root.join("a/b/new"), add(&root)),
            (root.join("a/new"), add(&root)),
            (root.join("theirs/c/new"), add(&root)),
            (root.join("z"), Document::new("new\n".into())),
        ]);
        let error = commit(&documents).unwrap_err();
        assert!(
            error.message.ends_with("rollback errors: []"),
            "{}",
            error.message
        );
        assert!(!root.join("a").exists());
        assert!(root.join("z").is_dir());
        assert_eq!(fs::read_dir(root.join("theirs")).unwrap().count(), 0);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        // Without the conflict, the same files are written.
        fs::remove_dir(root.join("z")).unwrap();
        commit(&documents).unwrap();
        assert_eq!(fs::read(root.join("a/b/new")).unwrap(), b"new\n");
    }

    #[test]
    fn a_replaced_directory_is_neither_written_to_nor_removed() {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let doc = Document {
            existing: Some(root.clone()),
            cut: Vec::new(),
            ..Document::new("new\n".into())
        };
        let documents = BTreeMap::from([(root.join("a/b/new"), doc)]);
        let mut folders = Folders::new();
        create_folders(&documents, &mut folders).unwrap();
        assert_eq!(folders.len(), 2);
        if cfg!(windows) {
            // Windows does not rename a directory while one in it is open.
            folders.values_mut().for_each(|folder| folder._open = None);
        }
        fs::rename(root.join("a"), root.join("moved")).unwrap();
        fs::create_dir_all(root.join("a/b")).unwrap();
        let error = write(&documents, &folders).unwrap_err().message;
        assert!(
            error.ends_with(" changed during validation; rollback errors: []"),
            "{error}"
        );
        remove_folders(folders);
        for folder in ["a/b", "moved/b"] {
            assert_eq!(fs::read_dir(root.join(folder)).unwrap().count(), 0);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_place_of_a_new_directory_is_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let doc = Document {
            existing: Some(root.clone()),
            cut: Vec::new(),
            ..Document::new("new\n".into())
        };
        let documents = BTreeMap::from([(root.join("a/new"), doc)]);
        let mut folders = Folders::new();
        create_folders(&documents, &mut folders).unwrap();
        fs::remove_dir(root.join("a")).unwrap();
        fs::create_dir(root.join("other")).unwrap();
        std::os::unix::fs::symlink(root.join("other"), root.join("a")).unwrap();
        assert!(write(&documents, &folders).is_err());
        remove_folders(folders);
        assert_eq!(fs::read_dir(root.join("other")).unwrap().count(), 0);
        assert!(root.join("a").is_symlink());
    }

    #[cfg(unix)]
    #[test]
    fn only_new_shared_files_get_the_usual_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a");
        let mode = |file: &fs::File| file.metadata().unwrap().permissions().mode() & 0o777;
        let usual = mode(&fs::File::create(dir.path().join("usual")).unwrap());
        let private = atomic(&path, b"text").unwrap();
        assert_eq!(mode(private.as_file()), 0o600);
        let shared = atomic_shared(&path, b"text").unwrap();
        assert_eq!(mode(shared.as_file()), usual);
        for kept in [0o600, 0o640, 0o755] {
            fs::write(&path, "old").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(kept)).unwrap();
            for temp in [atomic(&path, b"text"), atomic_shared(&path, b"text")] {
                assert_eq!(mode(temp.unwrap().as_file()), kept);
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn directories_are_never_created_through_a_link_made_meanwhile() {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        fs::create_dir(root.join("other")).unwrap();
        std::os::unix::fs::symlink(root.join("other"), root.join("a")).unwrap();
        // When the plan was checked, `a` did not exist; then, `a` was a plain directory.
        for existing in [root.clone(), root.join("a")] {
            let doc = Document {
                existing: Some(existing),
                cut: Vec::new(),
                ..Document::new("new\n".into())
            };
            let documents = BTreeMap::from([(root.join("a/b/new"), doc)]);
            let error = commit(&documents).unwrap_err();
            assert!(
                error.message.ends_with("changed during validation"),
                "{}",
                error.message
            );
            assert_eq!(fs::read_dir(root.join("other")).unwrap().count(), 0);
        }
    }

    /// The names in `folder`, sorted.
    #[cfg(windows)]
    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// Replaced documents `name` in `folder` that say `old {name}` and will say `new {name}`.
    #[cfg(windows)]
    fn replaced(folder: &Path, names: &[&str]) -> BTreeMap<PathBuf, Document> {
        names
            .iter()
            .map(|name| {
                let path = folder.join(name);
                fs::write(&path, format!("old {name}\n")).unwrap();
                let mut doc = Document::from_bytes(&path, fs::read(&path).unwrap()).unwrap();
                doc.text = format!("new {name}\n");
                (path, doc)
            })
            .collect()
    }

    /// A new temporary folder, and the NT name of its volume if that is a local NTFS volume
    /// on a fixed disk, where a batch is flushed once per volume. Anywhere else, such as on
    /// ReFS or a removable drive, each file is flushed on its own.
    #[cfg(windows)]
    fn windows_folder() -> (tempfile::TempDir, Option<String>) {
        let dir = tempfile::tempdir().unwrap();
        let probe = NamedTempFile::new_in(dir.path()).unwrap();
        let volume = windows_flush::local_ntfs_volume(probe.as_file());
        let volume = volume.map(|volume| String::from_utf16_lossy(&volume));
        if let Some(volume) = &volume {
            assert!(volume.starts_with(r"\Device\"), "{volume}");
            assert_eq!(volume.matches('\\').count(), 2, "{volume}");
        }
        drop(probe);
        (dir, volume)
    }

    #[cfg(windows)]
    #[test]
    fn a_windows_batch_flushes_each_volume_through_a_marker_it_removes() {
        let (dir, volume) = windows_folder();
        let documents = replaced(dir.path(), &["a.txt", "b.txt"]);
        let batch = Batch::new(&documents);
        assert!(batch.volumes.is_some());
        let mut staged = Vec::new();
        for (path, doc) in &documents {
            let mut temp = NamedTempFile::new_in(dir.path()).unwrap();
            temp.write_all(&doc.bytes()).unwrap();
            // Where batches are supported, the file is handed over for real, not flushed
            // fully because the call failed.
            if volume.is_some() {
                assert!(batch.has_marker(temp.as_file(), temp.path(), path));
                windows_flush::hand_to_drive(temp.as_file()).unwrap();
            } else {
                assert!(!batch.has_marker(temp.as_file(), temp.path(), path));
            }
            batch
                .write_out_windows(temp.as_file(), temp.path(), path)
                .unwrap();
            staged.push(temp);
        }
        let markers: Vec<PathBuf> = {
            let volumes = batch.volumes.as_ref().unwrap().lock().unwrap();
            volumes
                .values()
                .map(|marker| marker.as_ref().expect("a marker").0.path().to_path_buf())
                .collect()
        };
        if volume.is_none() {
            // Each file was flushed on its own, so there is nothing to flush at the end.
            assert!(markers.is_empty(), "{markers:?}");
            batch.finish(std::iter::empty()).unwrap();
            drop(batch);
            drop(staged);
            assert_eq!(names(dir.path()), ["a.txt", "b.txt"]);
            return;
        }
        assert_eq!(markers.len(), 1, "both files are on one volume");
        let marker = &markers[0];
        assert_eq!(marker.parent(), Some(dir.path()));
        assert!(marker.is_file());
        batch.finish(std::iter::empty()).unwrap();
        // Flushed with one byte, and still there until the batch is dropped.
        assert_eq!(fs::read(marker).unwrap(), [0]);
        drop(batch);
        assert!(!marker.exists());
        drop(staged);
        assert_eq!(names(dir.path()), ["a.txt", "b.txt"]);
    }

    #[cfg(windows)]
    #[test]
    fn a_single_windows_replace_is_flushed_on_its_own_without_a_marker() {
        let (dir, _) = windows_folder();
        let documents = replaced(dir.path(), &["a.txt"]);
        let batch = Batch::new(&documents);
        assert!(batch.volumes.is_none());
        let temp = NamedTempFile::new_in(dir.path()).unwrap();
        let (path, _) = documents.iter().next().unwrap();
        batch
            .write_out_windows(temp.as_file(), temp.path(), path)
            .unwrap();
        batch.finish(std::iter::empty()).unwrap();
        drop(temp);
        assert_eq!(names(dir.path()), ["a.txt"]);
        commit(&documents).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap(), "new a.txt\n");
        assert_eq!(names(dir.path()), ["a.txt"]);
    }

    #[cfg(windows)]
    #[test]
    fn a_windows_batch_leaves_only_the_new_texts() {
        let (dir, _) = windows_folder();
        let names_in = ["a.txt", "b.txt", "c.txt", "d.txt"];
        let documents = replaced(dir.path(), &names_in);
        commit(&documents).unwrap();
        for name in names_in {
            let text = fs::read_to_string(dir.path().join(name)).unwrap();
            assert_eq!(text, format!("new {name}\n"));
        }
        assert_eq!(names(dir.path()), names_in);
    }

    /// Windows refuses to replace a read-only file, so the batch fails at `c.txt` after it
    /// replaced `a.txt` and `b.txt`. Those get their old text back, and neither a staged
    /// file, nor an old text, nor the marker stays.
    #[cfg(windows)]
    #[test]
    #[allow(clippy::permissions_set_readonly_false)]
    fn a_failed_windows_batch_rolls_back_and_leaves_no_marker() {
        let (dir, _) = windows_folder();
        let names_in = ["a.txt", "b.txt", "c.txt", "d.txt"];
        let documents = replaced(dir.path(), &names_in);
        let locked = dir.path().join("c.txt");
        let set_readonly = |readonly: bool| {
            let mut permissions = fs::metadata(&locked).unwrap().permissions();
            permissions.set_readonly(readonly);
            fs::set_permissions(&locked, permissions).unwrap();
        };
        set_readonly(true);
        let error = commit(&documents).unwrap_err();
        set_readonly(false);
        assert!(error.message.contains("c.txt"), "{}", error.message);
        assert!(
            error.message.ends_with("rollback errors: []"),
            "{}",
            error.message
        );
        for name in names_in {
            let text = fs::read_to_string(dir.path().join(name)).unwrap();
            assert_eq!(text, format!("old {name}\n"), "{name}");
        }
        assert_eq!(names(dir.path()), names_in);
    }

    #[test]
    fn patched_preserves_encodings_chunk_boundaries_and_concurrent_checks() {
        for (orig, out) in [
            (&b""[..], &b"abc"[..]),
            (&b"abc"[..], &b""[..]),
            (&b"aa"[..], &b"aaa"[..]),
            (&b"aaa"[..], &b"aa"[..]),
            (&b"ababa"[..], &b"aba"[..]),
            (&b"aba"[..], &b"ababa"[..]),
        ] {
            let p = Patched::new(orig.to_vec(), out);
            assert_eq!(p.output().as_ref(), out);
            assert!(p.matches_output(out));
            let mut wrong = out.to_vec();
            wrong.push(b'!');
            assert!(!p.matches_output(&wrong));
        }

        // Cross the 16 KiB write_slices stack buffer boundary in prefix, middle, and suffix.
        let mut big_orig = vec![b'x'; 20_000];
        big_orig[16_383] = b'0';
        let mut big_out = big_orig.clone();
        big_out.splice(16_383..16_384, *b"12345");
        let dir = tempfile::tempdir().unwrap();
        let big_path = dir.path().join("big.bin");
        fs::write(&big_path, &big_orig).unwrap();
        let patched = Patched::new(big_orig.clone(), &big_out);
        commit_patched(&BTreeMap::from([(big_path.clone(), patched)])).unwrap();
        assert_eq!(fs::read(&big_path).unwrap(), big_out);

        // Encoding preservation across LF, CRLF, UTF-8 BOM, UTF-16 LE and UTF-16 BE.
        let encodings: [(&str, Vec<u8>, Vec<u8>); 5] = [
            (
                "lf.json",
                b"{\n  \"a\": 1\n}\n".to_vec(),
                b"{\n  \"a\": 2\n}\n".to_vec(),
            ),
            (
                "crlf.json",
                b"{\r\n  \"a\": 1\r\n}\r\n".to_vec(),
                b"{\r\n  \"a\": 2\r\n}\r\n".to_vec(),
            ),
            (
                "bom.json",
                b"\xef\xbb\xbf{\n  \"a\": 1\n}\n".to_vec(),
                b"\xef\xbb\xbf{\n  \"a\": 2\n}\n".to_vec(),
            ),
            (
                "utf16le.json",
                [0xff, 0xfe]
                    .into_iter()
                    .chain(
                        "{\r\n  \"a\": 1\r\n}\r\n"
                            .encode_utf16()
                            .flat_map(u16::to_le_bytes),
                    )
                    .collect(),
                [0xff, 0xfe]
                    .into_iter()
                    .chain(
                        "{\r\n  \"a\": 2\r\n}\r\n"
                            .encode_utf16()
                            .flat_map(u16::to_le_bytes),
                    )
                    .collect(),
            ),
            (
                "utf16be.json",
                [0xfe, 0xff]
                    .into_iter()
                    .chain(
                        "{\n  \"a\": 1\n}\n"
                            .encode_utf16()
                            .flat_map(u16::to_be_bytes),
                    )
                    .collect(),
                [0xfe, 0xff]
                    .into_iter()
                    .chain(
                        "{\n  \"a\": 2\n}\n"
                            .encode_utf16()
                            .flat_map(u16::to_be_bytes),
                    )
                    .collect(),
            ),
        ];
        for (name, before, expected) in encodings {
            let path = dir.path().join(name);
            fs::write(&path, &before).unwrap();
            let source = Source::load(&path).unwrap();
            assert_eq!(source.text(), "{\n  \"a\": 1\n}\n", "{name}");
            let patched = source.into_patched("{\n  \"a\": 2\n}\n".to_owned());
            commit_patched(&BTreeMap::from([(path.clone(), patched)])).unwrap();
            assert_eq!(fs::read(&path).unwrap(), expected, "{name}");
        }

        // Concurrent modification between load and commit_patched is rejected.
        let race_path = dir.path().join("race.json");
        fs::write(&race_path, b"{\"a\": 1}\n").unwrap();
        let source = Source::load(&race_path).unwrap();
        fs::write(&race_path, b"{\"a\": 9}\n").unwrap();
        let patched = source.into_patched("{\"a\": 2}\n".to_owned());
        let err = commit_patched(&BTreeMap::from([(race_path.clone(), patched)])).unwrap_err();
        assert!(
            err.message.contains("changed during validation"),
            "{}",
            err.message
        );
        assert_eq!(fs::read(&race_path).unwrap(), b"{\"a\": 9}\n");
    }
}
