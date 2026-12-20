//! `bykit read FILE --changes`: the whole file on the first read, then only the lines that
//! changed since the previous `--changes` read of the same file in the same scope.
//!
//! The baseline is a small JSON file in bykit's state directory (`read-changes/`), one per
//! scope and file. It holds keyed 64-bit digests of the lines (SipHash-2-4 with a random key
//! that is new for every baseline), a digest of the whole text, the line count, a read
//! counter and a time. It never holds the text, the path or the scope: its name is a digest
//! of both. Whoever can read the state directory and guesses the exact text of a line can
//! still confirm that guess with the key next to the digests; nothing more is in the file.
//!
//! A lock file next to it serializes calls for the same file. The new state is written to a
//! temporary file and renamed over the old one only after the answer is complete, so a failed
//! read, a decoding error or a crash leaves the previous baseline as it was. `--page N`
//! never moves the baseline: it shows the same answer again, as long as the file is still
//! what that answer was about.

use super::source_lines;
use crate::{
    failed,
    files::{display, Document},
    input,
    paging::{Body, Opts},
    process,
    search::plural,
    Result,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions, TryLockError},
    hash::{BuildHasher, RandomState},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// Largest file `--changes` reads.
pub(crate) const MAX_BYTES: u64 = 8 * 1024 * 1024;
/// Most lines `--changes` keeps digests for: 16 hexadecimal digits each in the state.
pub(crate) const MAX_LINES: usize = 200_000;
/// Largest state file that is read: two digest lists of `MAX_LINES` and some fields.
const MAX_STATE: u64 = (2 * 16 * MAX_LINES as u64) + 64 * 1024;
/// Longest scope name.
const MAX_SCOPE: usize = 64;
/// How long a call waits for another call on the same file.
const LOCK_WAIT: Duration = Duration::from_secs(10);
/// A baseline that no call touched for this long is removed when a new one is made.
const STALE: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// At most this many old files are removed by one call.
const PRUNE: usize = 64;
/// The version of the state format and of its digests.
const VERSION: u32 = 1;
/// Fixed keys for the file name and its check: they only spread names, they hide nothing.
const NAME_KEY: (u64, u64) = (0x6279_6b69_745f_7263, 0x6e61_6d65_5f76_3031);
const CHECK_KEY: (u64, u64) = (0x6279_6b69_745f_7263, 0x6368_6563_6b5f_7631);

/// The baseline of one file in one scope.
#[derive(Serialize, Deserialize)]
struct State {
    version: u32,
    /// A digest of the scope and the canonical path, against a name collision.
    check: String,
    /// The SipHash key of the digests below, 32 hexadecimal digits.
    key: String,
    /// How many `--changes` reads this baseline has seen, the first one included.
    reads: u64,
    /// Seconds since 1970 of the read that made this state.
    updated: u64,
    /// A digest of the whole text and its length in bytes.
    whole: String,
    /// One 16-digit digest per line.
    lines: String,
    /// The digests of the read before, for `--page N` of the answer that this state ended.
    /// `None` after the first read of a baseline.
    prev: Option<String>,
}

/// `bykit read FILE --changes`. `reset` starts a new baseline; `scope` keeps one apart from
/// the default one.
pub(crate) fn run(path: &Path, reset: bool, scope: Option<&str>, opts: &Opts) -> Result<Body> {
    let scope = scope.unwrap_or("default");
    check_scope(scope)?;
    let repage = opts.page.is_some();
    if reset && repage {
        return Err(input(
            "--changes-reset cannot be combined with --page: a page never changes the baseline",
        ));
    }
    let specs = super::specs(&[path.to_path_buf()]);
    if specs.iter().any(|(_, range)| range.is_some()) {
        return Err(input(
            "--changes reads a whole FILE; a FILE:A-B line range cannot be combined with it",
        ));
    }
    let text = load(path)?;
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() > MAX_LINES {
        return Err(input(format!(
            "{}: {} is more than --changes keeps ({MAX_LINES}); use --lines A:B",
            display(path),
            plural(lines.len(), "line")
        )));
    }
    let canonical =
        fs::canonicalize(path).map_err(|error| failed(format!("{}: {error}", display(path))))?;
    let identity = identity(scope, &canonical);
    let dir = directory()?;
    let name = format!(
        "{:016x}{:016x}",
        siphash(NAME_KEY, &identity),
        siphash((NAME_KEY.1, NAME_KEY.0), &identity)
    );
    let check = format!("{:016x}", siphash(CHECK_KEY, &identity));
    let state_path = dir.join(format!("{name}.json"));
    let _lock = lock(&dir.join(format!("{name}.lock")))?;
    let (state, unreadable) = load_state(&state_path, &check);
    let shown = display(path);
    let scope_note = if scope == "default" {
        String::new()
    } else {
        format!(" (scope {scope})")
    };

    if repage {
        let state = state.ok_or_else(|| {
            input(format!(
                "no --changes baseline for {shown}{scope_note} yet; run it without --page first"
            ))
        })?;
        let key = parse_key(&state.key).ok_or_else(|| failed("the baseline has no valid key"))?;
        if whole_digest(key, &text) != state.whole {
            return Err(input(format!(
                "{shown} changed since its last --changes read; run it again without --page \
                 to see the new changes"
            )));
        }
        return Ok(match &state.prev {
            None => initial(&shown, &scope_note, &lines, false),
            Some(prev) => changed(
                &shown,
                &scope_note,
                &lines,
                &digests(prev),
                &digests(&state.lines),
                state.reads,
                None,
            ),
        });
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs());
    let (body, next) = match state.filter(|_| !reset) {
        Some(state) => {
            let key =
                parse_key(&state.key).ok_or_else(|| failed("the baseline has no valid key"))?;
            let whole = whole_digest(key, &text);
            let since = now.saturating_sub(state.updated);
            // A repeat still advances the read counter and replaces the paged
            // result. Reuse its encoded lines without hashing or diffing them.
            let (body, encoded) = if whole == state.whole && state.lines.len() / 16 == lines.len() {
                (
                    unchanged(
                        &shown,
                        &scope_note,
                        lines.len(),
                        state.reads + 1,
                        Some(since),
                    ),
                    state.lines.clone(),
                )
            } else {
                let current = line_digests(key, &lines);
                let body = changed(
                    &shown,
                    &scope_note,
                    &lines,
                    &digests(&state.lines),
                    &current,
                    state.reads + 1,
                    Some(since),
                );
                (body, join(&current))
            };
            let next = State {
                version: VERSION,
                check,
                whole,
                lines: encoded,
                prev: Some(state.lines),
                key: state.key,
                reads: state.reads + 1,
                updated: now,
            };
            (body, next)
        }
        None => {
            let key = new_key();
            let mut body = initial(&shown, &scope_note, &lines, true);
            if unreadable && !reset {
                let summary = body.summary.take().unwrap_or_default();
                body.summary = Some(format!(
                    "{summary} (the previous baseline could not be read and was replaced)"
                ));
            }
            let next = State {
                version: VERSION,
                check,
                key: format!("{:016x}{:016x}", key.0, key.1),
                reads: 1,
                updated: now,
                whole: whole_digest(key, &text),
                lines: join(&line_digests(key, &lines)),
                prev: None,
            };
            prune(&dir, &name);
            (body, next)
        }
    };
    save(&dir, &state_path, &next)?;
    Ok(body)
}

/// A scope is a short plain name, so that it can never be read as a path or an option.
fn check_scope(scope: &str) -> Result<()> {
    let plain = !scope.is_empty()
        && scope.len() <= MAX_SCOPE
        && !scope.starts_with(['.', '-'])
        && scope
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'));
    if plain {
        Ok(())
    } else {
        Err(input(format!(
            "--changes-scope needs 1-{MAX_SCOPE} letters, digits, '.', '_' or '-', \
             not starting with '.' or '-'"
        )))
    }
}

/// The text of `path` with LF line endings, or why it cannot be read. Nothing is kept.
fn load(path: &Path) -> Result<String> {
    let meta = fs::metadata(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            input(format!("{}: file not found", display(path)))
        } else {
            failed(format!("{}: {error}", display(path)))
        }
    })?;
    if meta.is_dir() {
        return Err(input(format!(
            "{}: is a directory; --changes reads one file",
            display(path)
        )));
    }
    // A device, FIFO or socket could block or never end: refused before it is opened.
    if !meta.is_file() {
        return Err(not_regular(path));
    }
    let too_large = |size: u64| {
        input(format!(
            "{}: {size} bytes is more than --changes reads ({} MiB); use --lines A:B",
            display(path),
            MAX_BYTES / (1024 * 1024)
        ))
    };
    if meta.len() > MAX_BYTES {
        return Err(too_large(meta.len()));
    }
    let io = |error: std::io::Error| failed(format!("{}: {error}", display(path)));
    let file = File::open(path).map_err(io)?;
    // The path can name something else by now: what counts is the open handle.
    let opened = file.metadata().map_err(io)?;
    if !opened.is_file() {
        return Err(not_regular(path));
    }
    if opened.len() > MAX_BYTES {
        return Err(too_large(opened.len()));
    }
    // A file that grows while it is read stops one byte past the limit.
    let mut bytes = Vec::with_capacity(opened.len() as usize);
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(io)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(input(format!(
            "{}: the file grew past what --changes reads; use --lines A:B",
            display(path)
        )));
    }
    Ok(Document::from_bytes(path, bytes)?.text)
}

fn not_regular(path: &Path) -> crate::Error {
    input(format!(
        "{}: not a regular file; --changes reads one regular file",
        display(path)
    ))
}

/// What names the baseline: the format, the scope and the canonical path.
fn identity(scope: &str, canonical: &Path) -> Vec<u8> {
    let mut bytes = format!("bykit read --changes v{VERSION}\0{scope}\0").into_bytes();
    bytes.extend_from_slice(canonical.to_string_lossy().as_bytes());
    bytes
}

/// The private state directory, created if missing.
fn directory() -> Result<PathBuf> {
    let dir = process::state_directory("read-changes")?;
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder
        .create(&dir)
        .map_err(|error| failed(format!("--changes state {}: {error}", dir.display())))?;
    Ok(dir)
}

/// The lock of one baseline, released when dropped. Another call for the same file waits
/// for it, at most `LOCK_WAIT`.
fn lock(path: &Path) -> Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|error| failed(format!("--changes lock {}: {error}", path.display())))?;
    let deadline = Instant::now() + LOCK_WAIT;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(TryLockError::WouldBlock) => {
                return Err(failed(
                    "another `read --changes` of this file is still running; try again",
                ))
            }
            Err(TryLockError::Error(error)) => {
                return Err(failed(format!("--changes lock: {error}")))
            }
        }
    }
}

/// The state at `path`, and whether a file was there that could not be used: unreadable,
/// not JSON, another version, or one whose fields do not fit together. Such a file is
/// replaced by a new baseline, never trusted.
fn load_state(path: &Path, check: &str) -> (Option<State>, bool) {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return (None, false),
        Err(_) => return (None, true),
    };
    if !file.metadata().is_ok_and(|meta| meta.is_file()) {
        return (None, true);
    }
    let mut bytes = Vec::new();
    if file.take(MAX_STATE + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > MAX_STATE {
        return (None, true);
    }
    let Ok(state) = serde_json::from_slice::<State>(&bytes) else {
        return (None, true);
    };
    let hex = |text: &str, len: usize| {
        text.len() == len && text.bytes().all(|byte| byte.is_ascii_hexdigit())
    };
    let lines_ok = |text: &str| {
        text.len().is_multiple_of(16)
            && text.len() / 16 <= MAX_LINES
            && text.bytes().all(|byte| byte.is_ascii_hexdigit())
    };
    let valid = state.version == VERSION
        && state.check == check
        && hex(&state.key, 32)
        && hex(&state.whole, 24)
        && state.reads >= 1
        && lines_ok(&state.lines)
        && state.prev.as_deref().is_none_or(lines_ok);
    if valid {
        (Some(state), false)
    } else {
        (None, true)
    }
}

/// Writes the state to a temporary file next to it and renames it over the old one.
fn save(dir: &Path, path: &Path, state: &State) -> Result<()> {
    let bytes =
        serde_json::to_vec(state).map_err(|error| failed(format!("--changes state: {error}")))?;
    let fail =
        |error: std::io::Error| failed(format!("could not save the --changes baseline: {error}"));
    let mut temp = tempfile::Builder::new()
        .prefix(".tmp")
        .tempfile_in(dir)
        .map_err(fail)?;
    temp.write_all(&bytes).map_err(fail)?;
    temp.as_file().sync_all().map_err(fail)?;
    temp.persist(path).map_err(|error| fail(error.error))?;
    Ok(())
}

/// Removes baselines that no call touched for `STALE`, and temporary files a crash left.
/// Their lock files stay, so that a call that waits for one never loses it. Errors are
/// ignored: this is only housekeeping.
fn prune(dir: &Path, keep: &str) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    let mut removed = 0;
    for entry in entries.flatten() {
        if removed >= PRUNE {
            break;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let temp = name.starts_with(".tmp");
        let Some(stem) = name.strip_suffix(".json").filter(|_| !temp) else {
            if temp {
                let old = entry
                    .metadata()
                    .and_then(|meta| meta.modified())
                    .is_ok_and(|time| {
                        now.duration_since(time)
                            .is_ok_and(|age| age > Duration::from_secs(24 * 60 * 60))
                    });
                if old && fs::remove_file(entry.path()).is_ok() {
                    removed += 1;
                }
            }
            continue;
        };
        if stem == keep {
            continue;
        }
        let stale = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .is_ok_and(|time| now.duration_since(time).is_ok_and(|age| age > STALE));
        if !stale {
            continue;
        }
        // Only under its lock, so that no call is between reading and writing it.
        let Ok(lock) = OpenOptions::new()
            .write(true)
            .open(dir.join(format!("{stem}.lock")))
        else {
            continue;
        };
        if lock.try_lock().is_ok() && fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
}

/// The first read of a baseline: every line, numbered.
fn initial(shown: &str, scope_note: &str, lines: &[&str], new: bool) -> Body {
    let what = if new {
        "baseline saved"
    } else {
        "first read of this baseline"
    };
    let summary = format!(
        "{shown}{scope_note}: {what}, {}; the next --changes read shows only changed lines",
        plural(lines.len(), "line")
    );
    let text = if lines.is_empty() {
        "0 lines".to_owned()
    } else {
        source_lines(lines.iter().copied(), 0, true)
    };
    Body {
        text,
        summary: Some(summary),
        summary_first: true,
        ..Default::default()
    }
}

fn unchanged(shown: &str, scope_note: &str, count: usize, read: u64, since: Option<u64>) -> Body {
    let age = since
        .map(|seconds| format!(" ({} ago)", age(seconds)))
        .unwrap_or_default();
    Body {
        text: "no changes".into(),
        summary: Some(format!(
            "{shown}{scope_note}: read {read}, no changes since the read before{age} · {}",
            plural(count, "line")
        )),
        summary_first: true,
        ..Default::default()
    }
}

/// The changed lines between two reads: `before` and `after` are line digests, `lines` the
/// text that `after` is of. `since` is the age of the baseline in seconds, unknown on a page.
fn changed(
    shown: &str,
    scope_note: &str,
    lines: &[&str],
    before: &[u64],
    after: &[u64],
    read: u64,
    since: Option<u64>,
) -> Body {
    let (hunks, added, removed) = hunks(lines, before, after);
    if hunks.is_empty() {
        return unchanged(shown, scope_note, lines.len(), read, since);
    }
    let age = since
        .map(|seconds| format!(" ({} ago)", age(seconds)))
        .unwrap_or_default();
    let mut summary = format!("{shown}{scope_note}: read {read}");
    summary.push_str(&format!(
        ", {} since the read before{age} · +{added} -{removed} · {} now",
        plural(hunks.len(), "changed hunk"),
        plural(lines.len(), "line")
    ));
    let mut text = Vec::new();
    let mut heads = std::collections::BTreeSet::new();
    for hunk in hunks {
        heads.insert(hunk.head.clone());
        text.push(hunk.head);
        if !hunk.body.is_empty() {
            text.push(hunk.body);
        }
    }
    Body {
        text: text.join("\n"),
        summary: Some(summary),
        summary_first: true,
        heads,
        ..Default::default()
    }
}

struct Hunk {
    /// `@@ …`, which says where the hunk is, now and before.
    head: String,
    /// The new lines, numbered; empty for lines that were only removed.
    body: String,
}

/// The hunks of a line diff of digests, and how many lines were added and removed.
fn hunks(lines: &[&str], before: &[u64], after: &[u64]) -> (Vec<Hunk>, usize, usize) {
    let deadline = Instant::now() + Duration::from_secs(2);
    let ops = similar::capture_diff_slices_deadline(
        similar::Algorithm::Myers,
        before,
        after,
        Some(deadline),
    );
    let (mut added, mut removed) = (0, 0);
    let mut hunks = Vec::new();
    for op in ops {
        let (tag, old, new) = op.as_tag_tuple();
        let span = |range: &std::ops::Range<usize>| {
            if range.len() == 1 {
                format!("{}", range.start + 1)
            } else {
                format!("{}-{}", range.start + 1, range.end)
            }
        };
        let head = match tag {
            similar::DiffTag::Equal => continue,
            similar::DiffTag::Insert => format!("@@ {} added", span(&new)),
            similar::DiffTag::Delete => {
                let after = if new.start == 0 {
                    "at the start".to_owned()
                } else {
                    format!("after line {}", new.start)
                };
                format!(
                    "@@ {} removed (was {}), now {after}",
                    plural(old.len(), "line"),
                    span(&old)
                )
            }
            similar::DiffTag::Replace => {
                format!("@@ {} changed (was {})", span(&new), span(&old))
            }
        };
        added += new.len();
        removed += old.len();
        let body = source_lines(lines[new.clone()].iter().copied(), new.start, true);
        hunks.push(Hunk { head, body });
    }
    (hunks, added, removed)
}

/// `42s`, `5 min`, `3 h` or `2 d`.
fn age(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds}s"),
        60..3600 => format!("{} min", seconds / 60),
        3600..86400 => format!("{} h", seconds / 3600),
        _ => format!("{} d", seconds / 86400),
    }
}

fn new_key() -> (u64, u64) {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos());
    let seed = (std::process::id(), nanos);
    (
        RandomState::new().hash_one(seed),
        RandomState::new().hash_one((seed, 1u8)),
    )
}

fn parse_key(text: &str) -> Option<(u64, u64)> {
    let (a, b) = (text.get(..16)?, text.get(16..32)?);
    Some((
        u64::from_str_radix(a, 16).ok()?,
        u64::from_str_radix(b, 16).ok()?,
    ))
}

fn line_digests(key: (u64, u64), lines: &[&str]) -> Vec<u64> {
    lines
        .iter()
        .map(|line| siphash(key, line.as_bytes()))
        .collect()
}

/// The digest of the whole text and its length: 16 + 8 hexadecimal digits.
fn whole_digest(key: (u64, u64), text: &str) -> String {
    format!(
        "{:016x}{:08x}",
        siphash((key.1, key.0), text.as_bytes()),
        text.len() as u64 & 0xffff_ffff
    )
}

fn join(digests: &[u64]) -> String {
    let mut text = String::with_capacity(digests.len() * 16);
    for digest in digests {
        text.push_str(&format!("{digest:016x}"));
    }
    text
}

/// The digests of `join`, which `load_state` checked.
fn digests(text: &str) -> Vec<u64> {
    text.as_bytes()
        .as_chunks::<16>()
        .0
        .iter()
        .map(|chunk| {
            std::str::from_utf8(chunk)
                .ok()
                .and_then(|hex| u64::from_str_radix(hex, 16).ok())
                .unwrap_or(0)
        })
        .collect()
}

/// SipHash-2-4 with the key `(k0, k1)`. Written out here because the standard library's
/// hasher may change between Rust versions, and the digests outlive one bykit build.
pub(crate) fn siphash((k0, k1): (u64, u64), data: &[u8]) -> u64 {
    let mut v0 = k0 ^ 0x736f_6d65_7073_6575;
    let mut v1 = k1 ^ 0x646f_7261_6e64_6f6d;
    let mut v2 = k0 ^ 0x6c79_6765_6e65_7261;
    let mut v3 = k1 ^ 0x7465_6462_7974_6573;
    let round = |v0: &mut u64, v1: &mut u64, v2: &mut u64, v3: &mut u64| {
        *v0 = v0.wrapping_add(*v1);
        *v1 = v1.rotate_left(13);
        *v1 ^= *v0;
        *v0 = v0.rotate_left(32);
        *v2 = v2.wrapping_add(*v3);
        *v3 = v3.rotate_left(16);
        *v3 ^= *v2;
        *v0 = v0.wrapping_add(*v3);
        *v3 = v3.rotate_left(21);
        *v3 ^= *v0;
        *v2 = v2.wrapping_add(*v1);
        *v1 = v1.rotate_left(17);
        *v1 ^= *v2;
        *v2 = v2.rotate_left(32);
    };
    let (chunks, remainder) = data.as_chunks::<8>();
    for chunk in chunks {
        let m = u64::from_le_bytes(*chunk);
        v3 ^= m;
        round(&mut v0, &mut v1, &mut v2, &mut v3);
        round(&mut v0, &mut v1, &mut v2, &mut v3);
        v0 ^= m;
    }
    let mut last = (data.len() as u64 & 0xff) << 56;
    for (index, byte) in remainder.iter().enumerate() {
        last |= u64::from(*byte) << (8 * index);
    }
    v3 ^= last;
    round(&mut v0, &mut v1, &mut v2, &mut v3);
    round(&mut v0, &mut v1, &mut v2, &mut v3);
    v0 ^= last;
    v2 ^= 0xff;
    for _ in 0..4 {
        round(&mut v0, &mut v1, &mut v2, &mut v3);
    }
    v0 ^ v1 ^ v2 ^ v3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn siphash_matches_the_reference_vectors() {
        // From the SipHash paper: key 00 01 .. 0f, messages 00 01 .. (n-1).
        let key = (
            u64::from_le_bytes([0, 1, 2, 3, 4, 5, 6, 7]),
            u64::from_le_bytes([8, 9, 10, 11, 12, 13, 14, 15]),
        );
        let message: Vec<u8> = (0..15).collect();
        assert_eq!(siphash(key, &[]), 0x726f_db47_dd0e_0e31);
        assert_eq!(siphash(key, &message[..1]), 0x74f8_39c5_93dc_67fd);
        assert_eq!(siphash(key, &message[..8]), 0x93f5_f579_9a93_2462);
        assert_eq!(siphash(key, &message), 0xa129_ca61_49be_45e5);
    }

    #[test]
    fn digests_round_trip_and_hide_the_text() {
        let key = (1, 2);
        let lines = ["let password = \"hunter2\";", "", "fn main() {}"];
        let joined = join(&line_digests(key, &lines));
        assert_eq!(joined.len(), 48);
        assert!(!joined.contains("hunter2"));
        assert_eq!(digests(&joined), line_digests(key, &lines));
        // Another key, other digests.
        assert_ne!(line_digests((3, 4), &lines), line_digests(key, &lines));
    }

    #[test]
    fn hunks_number_the_new_lines_and_place_removals() {
        let key = (5, 6);
        let before = ["a", "b", "c", "d"];
        let after = ["a", "B", "c", "x", "y"];
        let (found, added, removed) = hunks(
            &after,
            &line_digests(key, &before),
            &line_digests(key, &after),
        );
        let heads: Vec<_> = found.iter().map(|hunk| hunk.head.as_str()).collect();
        assert_eq!(heads, ["@@ 2 changed (was 2)", "@@ 4-5 changed (was 4)"]);
        assert_eq!(found[0].body, "2: B");
        assert_eq!(found[1].body, "4: x\n5: y");
        assert_eq!((added, removed), (3, 2));

        let (found, _, removed) = hunks(
            &["a", "d"],
            &line_digests(key, &before),
            &line_digests(key, &["a", "d"]),
        );
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].head,
            "@@ 2 lines removed (was 2-3), now after line 1"
        );
        assert!(found[0].body.is_empty());
        assert_eq!(removed, 2);

        let (found, added, _) = hunks(
            &["new", "a"],
            &line_digests(key, &["a"]),
            &line_digests(key, &["new", "a"]),
        );
        assert_eq!(found[0].head, "@@ 1 added");
        assert_eq!(found[0].body, "1: new");
        assert_eq!(added, 1);
    }

    #[test]
    fn scopes_are_plain_names() {
        for good in ["default", "agent-2", "a.b_c", &"x".repeat(MAX_SCOPE)] {
            assert!(check_scope(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            ".hidden",
            "-x",
            "a/b",
            "a\\b",
            "..",
            "a b",
            &"x".repeat(MAX_SCOPE + 1),
        ] {
            assert!(check_scope(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_broken_state_is_never_trusted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.json");
        assert!(matches!(load_state(&path, "c"), (None, false)));
        fs::write(&path, b"{not json").unwrap();
        assert!(matches!(load_state(&path, "c"), (None, true)));
        let good = State {
            version: VERSION,
            check: "c".into(),
            key: "0".repeat(32),
            reads: 1,
            updated: 0,
            whole: "0".repeat(24),
            lines: "0".repeat(32),
            prev: None,
        };
        fs::write(&path, serde_json::to_vec(&good).unwrap()).unwrap();
        assert!(matches!(load_state(&path, "c"), (Some(_), false)));
        // Another file's state under this name.
        assert!(matches!(load_state(&path, "other"), (None, true)));
        // Digests cut in the middle.
        let cut = State {
            lines: "0".repeat(31),
            ..good
        };
        fs::write(&path, serde_json::to_vec(&cut).unwrap()).unwrap();
        assert!(matches!(load_state(&path, "c"), (None, true)));
    }
}
