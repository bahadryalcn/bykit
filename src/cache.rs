//! File bytes kept between the calls of one persistent `bykit mcp` server.
//!
//! Off unless `enable` is called, so a CLI call pays one atomic load. Only read-only text
//! reads use it (`files::with_decoded_text` and `files::load_text`), never `Document::load`,
//! which edits and writes rely on. Every hit is checked against a fresh `stat` of the path:
//! size, modification time and, where the platform has them, the change time, device and
//! inode (Unix) or creation time (Windows). A file modified less than `RACY` before it was
//! read is not kept, so a rewrite of the same size within the file system's timestamp
//! granularity is never served stale.

use crate::files::Bytes;
use std::{
    collections::HashMap,
    fs::{self, File, Metadata},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, SystemTime},
};

/// Bytes of all entries together.
const BUDGET: usize = 64 << 20;
/// Larger files are read every time.
const MAX_ENTRY: usize = 8 << 20;
/// A file modified this close to the read may change again with the same size and time.
const RACY: Duration = Duration::from_secs(2);

static ENABLED: AtomicBool = AtomicBool::new(false);
static CACHE: OnceLock<Mutex<Lru>> = OnceLock::new();

/// Turns the cache on for this process unless `BYKIT_NO_CACHE` is `1`, `true`, `yes` or `on`.
pub fn enable() {
    if !is_disabled() {
        ENABLED.store(true, Ordering::Relaxed);
    }
}

/// Drops all cached entries (used when MCP workspace roots change, unbind, or become invalid).
pub fn clear() {
    if let Some(cache) = CACHE.get() {
        let mut guard = cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.entries.clear();
        guard.size = 0;
    }
}

pub(crate) fn is_disabled() -> bool {
    opted_out(std::env::var("BYKIT_NO_CACHE").ok().as_deref())
}

pub(crate) fn opted_out(value: Option<&str>) -> bool {
    value.is_some_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

/// The whole file at `path`, from the cache when it is on and the file is unchanged.
pub(crate) fn read(path: &Path) -> io::Result<Bytes> {
    if !ENABLED.load(Ordering::Relaxed) {
        return fs::read(path).map(Bytes::Owned);
    }
    read_in(
        CACHE.get_or_init(|| Mutex::new(Lru::new(BUDGET))),
        path,
        SystemTime::now(),
    )
}

/// What identifies one version of a file without reading it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Stamp {
    len: u64,
    modified: SystemTime,
    #[cfg(unix)]
    changed: (i64, i64),
    #[cfg(unix)]
    file: (u64, u64),
    #[cfg(windows)]
    created: u64,
}

impl Stamp {
    /// `None` for a file system that keeps no modification time: such a file is never kept.
    fn of(meta: &Metadata) -> Option<Self> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        #[cfg(windows)]
        use std::os::windows::fs::MetadataExt;
        Some(Self {
            len: meta.len(),
            modified: meta.modified().ok()?,
            #[cfg(unix)]
            changed: (meta.ctime(), meta.ctime_nsec()),
            #[cfg(unix)]
            file: (meta.dev(), meta.ino()),
            #[cfg(windows)]
            created: meta.creation_time(),
        })
    }

    /// Modified within `RACY` of `now`, or in the future.
    fn racy(&self, now: SystemTime) -> bool {
        now.duration_since(self.modified)
            .map_or(true, |age| age < RACY)
    }
}

struct Entry {
    stamp: Stamp,
    bytes: Arc<[u8]>,
    used: u64,
}

struct Lru {
    budget: usize,
    size: usize,
    tick: u64,
    entries: HashMap<PathBuf, Entry>,
}

impl Lru {
    fn new(budget: usize) -> Self {
        Self {
            budget,
            size: 0,
            tick: 0,
            entries: HashMap::new(),
        }
    }

    fn get(&mut self, key: &Path, stamp: Stamp) -> Option<Arc<[u8]>> {
        if self.entries.get(key)?.stamp != stamp {
            self.remove(key);
            return None;
        }
        self.tick += 1;
        let entry = self.entries.get_mut(key)?;
        entry.used = self.tick;
        Some(entry.bytes.clone())
    }

    fn remove(&mut self, key: &Path) {
        if let Some(old) = self.entries.remove(key) {
            self.size -= old.bytes.len();
        }
    }

    fn insert(&mut self, key: PathBuf, stamp: Stamp, bytes: Arc<[u8]>) {
        self.remove(&key);
        if bytes.len() > MAX_ENTRY.min(self.budget) {
            return;
        }
        while self.size + bytes.len() > self.budget {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.used)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            self.remove(&oldest);
        }
        self.tick += 1;
        self.size += bytes.len();
        self.entries.insert(
            key,
            Entry {
                stamp,
                bytes,
                used: self.tick,
            },
        );
    }
}

/// The mutex is never held during file system calls.
fn read_in(cache: &Mutex<Lru>, path: &Path, now: SystemTime) -> io::Result<Bytes> {
    let key = match std::path::absolute(path) {
        Ok(abs) => abs,
        Err(_) if !path.is_absolute() => return fs::read(path).map(Bytes::Owned),
        Err(_) => path.to_path_buf(),
    };
    let current = fs::metadata(path).ok().as_ref().and_then(Stamp::of);
    match current {
        Some(stamp) if !stamp.racy(now) => {
            if let Some(bytes) = cache.lock().unwrap().get(&key, stamp) {
                return Ok(Bytes::Shared(bytes));
            }
        }
        _ => cache.lock().unwrap().remove(&key),
    }
    let mut file = File::open(path)?;
    let before = file.metadata()?;
    if before.len() > MAX_ENTRY as u64 {
        return fs::read(path).map(Bytes::Owned);
    }
    let mut bytes = Vec::with_capacity(usize::try_from(before.len()).unwrap_or(0));
    file.read_to_end(&mut bytes)?;
    let after = file.metadata()?;
    let keep = Stamp::of(&before).filter(|stamp| {
        Stamp::of(&after) == Some(*stamp)
            && stamp.len == bytes.len() as u64
            && bytes.len() <= MAX_ENTRY
            && !stamp.racy(now)
    });
    let Some(stamp) = keep else {
        return Ok(Bytes::Owned(bytes));
    };
    let bytes: Arc<[u8]> = bytes.into();
    cache.lock().unwrap().insert(key, stamp, bytes.clone());
    Ok(Bytes::Shared(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: Duration = Duration::from_secs(3600);

    /// A file last modified an hour ago, outside the racy window.
    fn settled(path: &Path, text: &str, age: Duration) {
        fs::write(path, text).unwrap();
        let file = File::options().write(true).open(path).unwrap();
        file.set_modified(SystemTime::now() - age).unwrap();
    }

    fn text(bytes: Bytes) -> String {
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    fn cached(cache: &Mutex<Lru>, path: &Path) -> bool {
        cache
            .lock()
            .unwrap()
            .entries
            .contains_key(&std::path::absolute(path).unwrap())
    }

    #[test]
    fn unchanged_files_are_served_from_memory() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        settled(&path, "first", HOUR);
        let cache = Mutex::new(Lru::new(BUDGET));
        let now = SystemTime::now();
        assert!(matches!(
            read_in(&cache, &path, now).unwrap(),
            Bytes::Shared(_)
        ));
        assert!(cached(&cache, &path));
        // Marked in memory only: a hit returns the marked bytes, not the file's.
        let key = std::path::absolute(&path).unwrap();
        cache.lock().unwrap().entries.get_mut(&key).unwrap().bytes = b"FIRST".as_slice().into();
        let again = read_in(&cache, &path, now).unwrap();
        assert!(matches!(again, Bytes::Shared(_)));
        assert_eq!(text(again), "FIRST");
        assert_eq!(cache.lock().unwrap().size, 5);
    }

    #[test]
    fn modified_files_are_read_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        settled(&path, "first", HOUR);
        let cache = Mutex::new(Lru::new(BUDGET));
        read_in(&cache, &path, SystemTime::now()).unwrap();
        // Same size, an older but different time.
        settled(&path, "other", HOUR * 2);
        assert_eq!(
            text(read_in(&cache, &path, SystemTime::now()).unwrap()),
            "other"
        );
        // A different size.
        settled(&path, "longer text", HOUR * 2);
        assert_eq!(
            text(read_in(&cache, &path, SystemTime::now()).unwrap()),
            "longer text"
        );
    }

    #[test]
    fn same_size_rewrites_in_the_racy_window_are_never_stale() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        let cache = Mutex::new(Lru::new(BUDGET));
        fs::write(&path, "one").unwrap();
        assert_eq!(
            text(read_in(&cache, &path, SystemTime::now()).unwrap()),
            "one"
        );
        assert!(!cached(&cache, &path));
        fs::write(&path, "two").unwrap();
        assert_eq!(
            text(read_in(&cache, &path, SystemTime::now()).unwrap()),
            "two"
        );
        // A file modified in the future (clock skew) is not kept either.
        let file = File::options().write(true).open(&path).unwrap();
        file.set_modified(SystemTime::now() + HOUR).unwrap();
        read_in(&cache, &path, SystemTime::now()).unwrap();
        assert!(!cached(&cache, &path));
    }

    #[test]
    fn least_recently_used_entries_go_first() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Mutex::new(Lru::new(10));
        let paths: Vec<_> = ["a", "b", "c"]
            .iter()
            .map(|name| {
                let path = dir.path().join(name);
                settled(&path, "four", HOUR);
                path
            })
            .collect();
        let now = SystemTime::now();
        read_in(&cache, &paths[0], now).unwrap();
        read_in(&cache, &paths[1], now).unwrap();
        // `a` is used again, so `b` is the oldest when `c` needs room.
        read_in(&cache, &paths[0], now).unwrap();
        read_in(&cache, &paths[2], now).unwrap();
        assert!(cached(&cache, &paths[0]));
        assert!(!cached(&cache, &paths[1]));
        assert!(cached(&cache, &paths[2]));
        assert_eq!(cache.lock().unwrap().size, 8);
    }

    #[test]
    fn large_files_bypass_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.bin");
        settled(&path, &"x".repeat(MAX_ENTRY + 1), HOUR);
        let cache = Mutex::new(Lru::new(BUDGET));
        let bytes = read_in(&cache, &path, SystemTime::now()).unwrap();
        assert!(matches!(bytes, Bytes::Owned(_)));
        assert_eq!(bytes.len(), MAX_ENTRY + 1);
        assert!(!cached(&cache, &path));
        assert_eq!(cache.lock().unwrap().size, 0);
    }

    #[test]
    fn missing_files_fail_and_drop_their_entry() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        settled(&path, "first", HOUR);
        let cache = Mutex::new(Lru::new(BUDGET));
        read_in(&cache, &path, SystemTime::now()).unwrap();
        fs::remove_file(&path).unwrap();
        assert!(read_in(&cache, &path, SystemTime::now()).is_err());
        assert!(!cached(&cache, &path));
    }

    #[test]
    fn no_cache_variable_turns_it_off() {
        for value in ["1", "true", "YES", " on "] {
            assert!(opted_out(Some(value)), "{value}");
        }
        for value in [None, Some(""), Some("0"), Some("false"), Some("off")] {
            assert!(!opted_out(value), "{value:?}");
        }
        // Without `enable`, reads never touch the shared cache.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        settled(&path, "first", HOUR);
        if !ENABLED.load(Ordering::Relaxed) {
            assert!(matches!(read(&path).unwrap(), Bytes::Owned(_)));
        }
    }
}
