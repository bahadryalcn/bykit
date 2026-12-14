//! Cryptographically authenticated, opt-in in-session binary refresh for long-lived
//! `bykit mcp` stdio servers.
//!
//! Security model:
//! - Default installations (no trusted refresh manifest configured) NEVER execute or probe
//!   a changed binary on disk. They passively detect changes on the server's own executable
//!   path, emit a one-time diagnostic on `stderr`, and keep serving seamlessly on the
//!   current process until the client reconnects.
//! - Opt-in automatic refresh requires an explicit absolute manifest path via
//!   `--refresh-manifest <ABS_PATH>` or `BYKIT_MCP_REFRESH_MANIFEST=<ABS_PATH>`.
//! - The manifest must NOT be a symlink, must NOT sit in the same directory tree as the
//!   candidate binary (never trusting an untrusted sibling file), and must NOT live inside
//!   a Git repository or active workspace root.
//! - Before ANY subprocess is spawned (including the isolated `initialize` health probe),
//!   the candidate binary is opened without following symlinks (`O_NOFOLLOW` on Unix,
//!   `FILE_FLAG_OPEN_REPARSE_POINT` + `FILE_SHARE_READ` lock on Windows), verified against
//!   safety and workspace boundaries, and checked with FIPS 180-4 SHA-256 against the
//!   trusted manifest in constant time.
//! - The exact verified file content is what gets probed and executed:
//!   - Windows: `FILE_SHARE_READ`-only handle lock prevents write, delete, rename, and
//!     ancestor-directory rename from before hashing until after handoff spawn.
//!   - Linux: executed directly through `/proc/self/fd/<fd>` of the hashed file descriptor.
//!   - Other Unix (macOS / BSD): exact hashed bytes are staged to a private `0o700` dir as
//!     an `O_CREAT|O_EXCL` `0o500` file owned by `euid` before probe/`exec()`.
//! - Handoff runs only between requests, when no `--browser` sessions are open, and when no
//!   `roots/list` request is pending. Any rejection or failure keeps the current process
//!   and client connection alive uninterrupted.

use crate::stats;
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[cfg(windows)]
use std::io::{BufRead, BufReader};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime},
};

#[cfg(unix)]
use std::os::unix::{
    fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    process::CommandExt,
};
#[cfg(windows)]
use std::os::windows::{fs::OpenOptionsExt, process::CommandExt};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Env var carrying non-sensitive session continuity state across a verified self-refresh.
/// Never carries executable paths, trust roots, or deletion paths.
const HANDOFF_ENV: &str = "BYKIT_MCP_HANDOFF";
/// Disable both automatic refresh and passive change watching when set to a truthy value.
const DISABLE_ENV: &str = "BYKIT_NO_AUTO_REFRESH";
/// Opt-in absolute path to a trusted JSON refresh manifest (`sha256` + optional `binary`).
pub const MANIFEST_ENV: &str = "BYKIT_MCP_REFRESH_MANIFEST";
/// Optional override for the stat check interval in milliseconds (mainly for tests).
const CHECK_MS_ENV: &str = "BYKIT_MCP_REFRESH_CHECK_MS";

const DEFAULT_CHECK_INTERVAL: Duration = Duration::from_secs(2);
const PROBE_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
const MAX_REEXECS: u8 = 16;
const MAX_HANDOFF_DEPTH: u8 = 3;

/// Startup launch identity captured before `--cwd` / `BYKIT_CWD` changes the working directory.
#[derive(Clone, Debug, Default)]
pub struct LaunchSpec {
    pub binary: Option<PathBuf>,
    pub args: Vec<String>,
    pub initial_cwd: Option<PathBuf>,
    pub locked_cwd: Option<PathBuf>,
    pub explicit_cwd_flag: bool,
    pub refresh_manifest: Option<PathBuf>,
    pub argv0_relative: bool,
}

impl LaunchSpec {
    pub fn capture(
        explicit_budget: Option<usize>,
        batch_only: bool,
        browser: bool,
        refresh_manifest: Option<&Path>,
    ) -> Self {
        let initial_cwd = env::current_dir()
            .ok()
            .map(|dir| fs::canonicalize(&dir).unwrap_or(dir))
            .map(strip_verbatim);
        let argv0_relative = env::args_os()
            .next()
            .filter(|arg| !arg.is_empty())
            .is_some_and(|arg0| {
                let p = Path::new(&arg0);
                p.components().count() > 1 && !p.is_absolute()
            });
        // Always anchor the watched binary to the kernel's actual executable path,
        // never to relative `argv0` or `PATH` lookups that a workspace could hijack.
        let binary = resolve_current_exe();
        let mut args = vec!["mcp".to_owned()];
        if let Some(budget) = explicit_budget {
            args.push("--budget".into());
            args.push(budget.to_string());
        }
        if batch_only {
            args.push("--batch-only".into());
        }
        if browser {
            args.push("--browser".into());
        }
        let manifest = if let Some(path) = refresh_manifest {
            args.push("--refresh-manifest".into());
            args.push(path.to_string_lossy().into_owned());
            Some(path.to_path_buf())
        } else {
            env::var_os(MANIFEST_ENV)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        Self {
            binary,
            args,
            initial_cwd,
            locked_cwd: None,
            explicit_cwd_flag: false,
            refresh_manifest: manifest,
            argv0_relative,
        }
    }

    /// Records the canonical working directory after `--cwd` or `BYKIT_CWD` has been bound,
    /// ensuring handoff never re-applies a relative `--cwd` or relative `BYKIT_CWD`.
    pub fn set_bound_cwd(&mut self, from_flag: bool) {
        let Ok(current) = env::current_dir() else {
            return;
        };
        let canonical = strip_verbatim(fs::canonicalize(&current).unwrap_or(current));
        if from_flag {
            self.args.push("--cwd".into());
            self.args.push(canonical.to_string_lossy().into_owned());
            self.explicit_cwd_flag = true;
        }
        self.locked_cwd = Some(canonical);
    }
}

fn resolve_current_exe() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    let canonical = fs::canonicalize(&exe).ok()?;
    let canonical = strip_verbatim(canonical);
    canonical.is_file().then_some(canonical)
}

pub(super) fn strip_verbatim(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let raw = path.to_string_lossy();
        if let Some(stripped) = raw.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{stripped}"));
        }
        if let Some(stripped) = raw.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped);
        }
    }
    path
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct HandoffState {
    pub client: Option<String>,
    pub cwd_locked: bool,
    pub roots_supported: bool,
    #[serde(default)]
    pub launch_dir: Option<PathBuf>,
    #[serde(default)]
    pub root_state: super::RootState,
    #[serde(default)]
    pub roots_seq: u64,
    pub reexecs: u8,
    pub depth: u8,
}

impl HandoffState {
    pub(super) fn take_from_env() -> Option<Self> {
        let raw = env::var(HANDOFF_ENV).ok()?;
        env::remove_var(HANDOFF_ENV);
        let mut state: Self = serde_json::from_str(&raw).ok()?;
        state.reexecs = state.reexecs.min(MAX_REEXECS);
        state.depth = state.depth.min(MAX_HANDOFF_DEPTH);
        Some(state)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BinaryFingerprint {
    canonical: PathBuf,
    len: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    dev: u64,
    #[cfg(unix)]
    ino: u64,
    #[cfg(windows)]
    created: Option<SystemTime>,
}

impl BinaryFingerprint {
    fn of(path: &Path) -> Option<Self> {
        let sym = fs::symlink_metadata(path).ok()?;
        if sym.file_type().is_symlink() || !sym.is_file() {
            return None;
        }
        let meta = fs::metadata(path).ok()?;
        if !meta.is_file() {
            return None;
        }
        let canonical = strip_verbatim(fs::canonicalize(path).ok()?);
        Some(Self {
            canonical,
            len: meta.len(),
            modified: meta.modified().ok(),
            #[cfg(unix)]
            dev: meta.dev(),
            #[cfg(unix)]
            ino: meta.ino(),
            #[cfg(windows)]
            created: meta.created().ok(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct WatchSnapshot {
    binary: Option<BinaryFingerprint>,
    manifest: Option<BinaryFingerprint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RejectReason {
    UntrustedChange,
    RelativeLaunch,
    UntrustedManifest,
    ManifestInvalid,
    SymlinkRejected,
    UnsafePermissions,
    WorkspaceRejected,
    HashMismatch,
    ProbeFailed,
    #[cfg(all(unix, not(target_os = "linux")))]
    StageFailed,
}

impl RejectReason {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::UntrustedChange => "untrusted_change",
            Self::RelativeLaunch => "relative_launch",
            Self::UntrustedManifest => "untrusted_manifest",
            Self::ManifestInvalid => "manifest_invalid",
            Self::SymlinkRejected => "symlink_rejected",
            Self::UnsafePermissions => "unsafe_permissions",
            Self::WorkspaceRejected => "workspace_rejected",
            Self::HashMismatch => "hash_mismatch",
            Self::ProbeFailed => "probe_failed",
            #[cfg(all(unix, not(target_os = "linux")))]
            Self::StageFailed => "stage_failed",
        }
    }
}

fn env_truthy(name: &str) -> bool {
    env::var(name).is_ok_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

fn check_interval() -> Duration {
    env::var(CHECK_MS_ENV)
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .map(Duration::from_millis)
        .unwrap_or(DEFAULT_CHECK_INTERVAL)
}

/// Pure-Rust FIPS 180-4 SHA-256 implementation (no external crates, keeps `--locked`).
pub(crate) struct Sha256 {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

impl Sha256 {
    const H0: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];

    const K: [u32; 64] = [
        0x428a_2f98,
        0x7137_4491,
        0xb5c0_fbcf,
        0xe9b5_dba5,
        0x3956_c25b,
        0x59f1_11f1,
        0x923f_82a4,
        0xab1c_5ed5,
        0xd807_aa98,
        0x1283_5b01,
        0x2431_85be,
        0x550c_7dc3,
        0x72be_5d74,
        0x80de_b1fe,
        0x9bdc_06a7,
        0xc19b_f174,
        0xe49b_69c1,
        0xefbe_4786,
        0x0fc1_9dc6,
        0x240c_a1cc,
        0x2de9_2c6f,
        0x4a74_84aa,
        0x5cb0_a9dc,
        0x76f9_88da,
        0x983e_5152,
        0xa831_c66d,
        0xb003_27c8,
        0xbf59_7fc7,
        0xc6e0_0bf3,
        0xd5a7_9147,
        0x06ca_6351,
        0x1429_2967,
        0x27b7_0a85,
        0x2e1b_2138,
        0x4d2c_6dfc,
        0x5338_0d13,
        0x650a_7354,
        0x766a_0abb,
        0x81c2_c92e,
        0x9272_2c85,
        0xa2bf_e8a1,
        0xa81a_664b,
        0xc24b_8b70,
        0xc76c_51a3,
        0xd192_e819,
        0xd699_0624,
        0xf40e_3585,
        0x106a_a070,
        0x19a4_c116,
        0x1e37_6c08,
        0x2748_774c,
        0x34b0_bcb5,
        0x391c_0cb3,
        0x4ed8_aa4a,
        0x5b9c_ca4f,
        0x682e_6ff3,
        0x748f_82ee,
        0x78a5_636f,
        0x84c8_7814,
        0x8cc7_0208,
        0x90be_fffa,
        0xa450_6ceb,
        0xbef9_a3f7,
        0xc671_78f2,
    ];

    pub(crate) fn new() -> Self {
        Self {
            state: Self::H0,
            buf: [0; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    pub(crate) fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                Self::compress(&mut self.state, &block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let block: &[u8; 64] = data[..64].try_into().expect("64-byte chunk");
            Self::compress(&mut self.state, block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    pub(crate) fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.total_len.wrapping_mul(8);
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            self.buf[self.buf_len..64].fill(0);
            let block = self.buf;
            Self::compress(&mut self.state, &block);
            self.buf_len = 0;
        }
        self.buf[self.buf_len..56].fill(0);
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buf;
        Self::compress(&mut self.state, &block);

        let mut out = [0u8; 32];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (slot, &chunk) in w[..16].iter_mut().zip(block.as_chunks::<4>().0) {
            *slot = u32::from_be_bytes(chunk);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for (&word, &k) in w.iter().zip(Self::K.iter()) {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(k)
                .wrapping_add(word);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }
}

#[cfg(any(windows, target_os = "linux"))]
fn sha256_reader(mut reader: impl Read) -> io::Result<[u8; 32]> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 32 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize())
}

fn parse_hex_sha256(text: &str) -> Option<[u8; 32]> {
    let bytes = text.trim().as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let hex = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    };
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        let hi = hex(bytes[i * 2])?;
        let lo = hex(bytes[i * 2 + 1])?;
        *slot = (hi << 4) | lo;
    }
    Some(out)
}

fn ct_eq(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[derive(Deserialize)]
struct RefreshManifest {
    #[serde(default)]
    binary: Option<PathBuf>,
    #[serde(default)]
    sha256: Option<String>,
    #[serde(default)]
    targets: Vec<ManifestTarget>,
}

#[derive(Deserialize)]
struct ManifestTarget {
    #[serde(default)]
    binary: Option<PathBuf>,
    sha256: String,
}

fn same_path(a: &Path, b: &Path) -> bool {
    #[cfg(windows)]
    {
        a.to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        a == b
    }
}

fn path_starts_with(path: &Path, dir: &Path) -> bool {
    #[cfg(windows)]
    {
        let mut p_iter = path.components();
        for d_comp in dir.components() {
            let Some(p_comp) = p_iter.next() else {
                return false;
            };
            if !p_comp
                .as_os_str()
                .to_string_lossy()
                .eq_ignore_ascii_case(&d_comp.as_os_str().to_string_lossy())
            {
                return false;
            }
        }
        true
    }
    #[cfg(not(windows))]
    {
        path.starts_with(dir)
    }
}

/// Rejects any manifest that lives in the same directory or directory subtree as the binary,
/// so an untrusted sibling file next to the binary can never act as a trust root.
fn shares_directory_tree(manifest: &Path, candidate: &Path) -> bool {
    let (Some(m_dir), Some(c_dir)) = (manifest.parent(), candidate.parent()) else {
        return true;
    };
    same_path(m_dir, c_dir) || path_starts_with(m_dir, c_dir) || path_starts_with(c_dir, m_dir)
}

fn is_inside_git_repo(path: &Path) -> bool {
    path.ancestors()
        .skip(1)
        .any(|dir| dir.join(".git").exists())
}

fn is_in_untrusted_workspace(
    path: &Path,
    launch_dir: Option<&Path>,
    workspace_roots: &[PathBuf],
) -> bool {
    if is_inside_git_repo(path) {
        return true;
    }
    if let Some(launch) = launch_dir {
        if path.parent().is_some_and(|p| same_path(p, launch)) {
            return true;
        }
    }
    workspace_roots
        .iter()
        .any(|root| path_starts_with(path, root))
}

#[cfg(windows)]
fn open_locked_non_symlink(path: &Path) -> Result<(fs::File, PathBuf), RejectReason> {
    use std::os::windows::{ffi::OsStringExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, GetFinalPathNameByHandleW, BY_HANDLE_FILE_INFORMATION,
        FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_NAME_NORMALIZED, FILE_SHARE_READ,
    };

    if !path.is_absolute() {
        return Err(RejectReason::UntrustedManifest);
    }
    let file = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(|_| RejectReason::UnsafePermissions)?;

    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: `info` is a valid mutable pointer and `file` owns a valid Win32 handle.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(RejectReason::UnsafePermissions);
    }
    if (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
        return Err(RejectReason::SymlinkRejected);
    }
    if (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0 {
        return Err(RejectReason::UnsafePermissions);
    }

    // SAFETY: passing null buffer with len 0 queries the required UTF-16 buffer length.
    let needed = unsafe {
        GetFinalPathNameByHandleW(
            file.as_raw_handle(),
            std::ptr::null_mut(),
            0,
            FILE_NAME_NORMALIZED,
        )
    };
    if needed == 0 {
        return Err(RejectReason::UnsafePermissions);
    }
    let mut wide = vec![0u16; needed as usize + 1];
    // SAFETY: `wide` has capacity `wide.len()` UTF-16 code units.
    let written = unsafe {
        GetFinalPathNameByHandleW(
            file.as_raw_handle(),
            wide.as_mut_ptr(),
            wide.len() as u32,
            FILE_NAME_NORMALIZED,
        )
    };
    if written == 0 || written as usize >= wide.len() {
        return Err(RejectReason::UnsafePermissions);
    }
    wide.truncate(written as usize);
    let final_path = strip_verbatim(PathBuf::from(std::ffi::OsString::from_wide(&wide)));
    Ok((file, final_path))
}

#[cfg(unix)]
fn current_euid() -> u32 {
    // SAFETY: `geteuid` has no preconditions and always succeeds.
    unsafe { libc::geteuid() }
}

#[cfg(unix)]
fn open_verified_non_symlink(
    path: &Path,
    require_executable: bool,
) -> Result<(fs::File, PathBuf), RejectReason> {
    if !path.is_absolute() {
        return Err(RejectReason::UntrustedManifest);
    }
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)
        .map_err(|err| {
            if err.raw_os_error() == Some(libc::ELOOP) {
                RejectReason::SymlinkRejected
            } else {
                RejectReason::UnsafePermissions
            }
        })?;
    let meta = file
        .metadata()
        .map_err(|_| RejectReason::UnsafePermissions)?;
    if !meta.is_file() {
        return Err(RejectReason::UnsafePermissions);
    }
    let mode = meta.permissions().mode();
    let euid = current_euid();
    if require_executable && (mode & 0o111) == 0 {
        return Err(RejectReason::UnsafePermissions);
    }
    if (mode & 0o022) != 0 || (meta.uid() != euid && meta.uid() != 0) {
        return Err(RejectReason::UnsafePermissions);
    }
    let canonical = fs::canonicalize(path).map_err(|_| RejectReason::UnsafePermissions)?;
    let canon_meta = fs::metadata(&canonical).map_err(|_| RejectReason::UnsafePermissions)?;
    if canon_meta.dev() != meta.dev() || canon_meta.ino() != meta.ino() {
        return Err(RejectReason::SymlinkRejected);
    }
    let parent = canonical.parent().ok_or(RejectReason::UnsafePermissions)?;
    let parent_meta = fs::metadata(parent).map_err(|_| RejectReason::UnsafePermissions)?;
    if !parent_meta.is_dir()
        || (parent_meta.permissions().mode() & 0o022) != 0
        || (parent_meta.uid() != euid && parent_meta.uid() != 0)
    {
        return Err(RejectReason::UnsafePermissions);
    }
    Ok((file, canonical))
}

#[cfg(all(unix, not(target_os = "linux")))]
fn resume_staged_launch(launch: &mut LaunchSpec) {
    // Only the process that completed exec owns this file. A probe or a
    // concurrent server must never unlink another process's pending image.
    let Some(image) = launch.binary.as_ref() else {
        return;
    };
    let Ok(dir) = crate::process::state_directory("verified-refresh") else {
        return;
    };
    let Ok(dir) = fs::canonicalize(dir) else {
        return;
    };
    let prefix = format!("bykit-staged-{}-", std::process::id());
    if image.parent() != Some(dir.as_path())
        || !image
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with(&prefix))
    {
        return;
    }
    // exec_in_place supplies the installed path as arg0. It is only a
    // watch target. Every subsequent execution still requires authorization.
    let installed = env::args_os()
        .next()
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    let _ = fs::remove_file(image);
    launch.binary = installed;
}

/// A candidate binary whose cryptographic SHA-256 digest and trust boundaries have ALREADY
/// been verified. `probe_verified`, `exec_in_place`, and `relay_handoff` accept ONLY this
/// token, making it structurally impossible to spawn or exec an unverified binary.
pub(super) struct VerifiedCandidate {
    exec_path: PathBuf,
    display_path: PathBuf,
    #[cfg(windows)]
    _lock: fs::File,
    #[cfg(target_os = "linux")]
    _fd: fs::File,
    #[cfg(all(unix, not(target_os = "linux")))]
    staged_file: PathBuf,
}

impl VerifiedCandidate {
    fn exec_path(&self) -> &Path {
        &self.exec_path
    }

    fn safe_probe_dir(&self) -> Option<&Path> {
        self.display_path.parent()
    }

    #[cfg(all(unix, not(target_os = "linux")))]
    fn cleanup_staged_on_failure(self) {
        let _ = fs::remove_file(&self.staged_file);
    }
}

#[cfg(all(unix, not(target_os = "linux")))]
fn stage_verified_bytes(bytes: &[u8]) -> Result<PathBuf, RejectReason> {
    use std::hash::{BuildHasher, RandomState};

    let dir = crate::process::state_directory("verified-refresh")
        .map_err(|_| RejectReason::StageFailed)?;
    fs::create_dir_all(&dir).map_err(|_| RejectReason::StageFailed)?;
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))
        .map_err(|_| RejectReason::StageFailed)?;
    let dir_meta = fs::symlink_metadata(&dir).map_err(|_| RejectReason::StageFailed)?;
    if dir_meta.file_type().is_symlink()
        || !dir_meta.is_dir()
        || dir_meta.uid() != current_euid()
        || (dir_meta.permissions().mode() & 0o077) != 0
    {
        return Err(RejectReason::StageFailed);
    }

    let nonce = RandomState::new().hash_one((std::process::id(), Instant::now()));
    let staged = dir.join(format!("bykit-staged-{}-{nonce:016x}", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o700)
        .open(&staged)
        .map_err(|_| RejectReason::StageFailed)?;
    if file.write_all(bytes).is_err() || file.sync_all().is_err() {
        let _ = fs::remove_file(&staged);
        return Err(RejectReason::StageFailed);
    }
    if file
        .set_permissions(fs::Permissions::from_mode(0o500))
        .is_err()
    {
        let _ = fs::remove_file(&staged);
        return Err(RejectReason::StageFailed);
    }
    Ok(staged)
}

/// Authorizes a candidate binary against the opt-in trusted manifest BEFORE any process
/// is spawned (even for the `initialize` probe).
pub(super) fn authorize_candidate(
    watched_binary: &Path,
    manifest_path: Option<&Path>,
    launch_dir: Option<&Path>,
    workspace_roots: &[PathBuf],
    argv0_relative: bool,
) -> Result<VerifiedCandidate, RejectReason> {
    if argv0_relative {
        return Err(RejectReason::RelativeLaunch);
    }
    let Some(manifest_path) = manifest_path else {
        return Err(RejectReason::UntrustedChange);
    };
    if !manifest_path.is_absolute() {
        return Err(RejectReason::UntrustedManifest);
    }

    #[cfg(windows)]
    let (mut manifest_file, manifest_canon) =
        open_locked_non_symlink(manifest_path).map_err(|reason| match reason {
            RejectReason::SymlinkRejected => RejectReason::SymlinkRejected,
            _ => RejectReason::UntrustedManifest,
        })?;
    #[cfg(unix)]
    let (mut manifest_file, manifest_canon) = open_verified_non_symlink(manifest_path, false)
        .map_err(|reason| match reason {
            RejectReason::SymlinkRejected => RejectReason::SymlinkRejected,
            _ => RejectReason::UntrustedManifest,
        })?;

    if is_in_untrusted_workspace(&manifest_canon, launch_dir, workspace_roots) {
        return Err(RejectReason::WorkspaceRejected);
    }

    let manifest_meta = manifest_file
        .metadata()
        .map_err(|_| RejectReason::ManifestInvalid)?;
    if manifest_meta.len() > MAX_MANIFEST_BYTES {
        return Err(RejectReason::ManifestInvalid);
    }
    let mut raw = Vec::new();
    Read::take(&mut manifest_file, MAX_MANIFEST_BYTES + 1)
        .read_to_end(&mut raw)
        .map_err(|_| RejectReason::ManifestInvalid)?;
    if raw.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(RejectReason::ManifestInvalid);
    }
    let manifest: RefreshManifest =
        serde_json::from_slice(&raw).map_err(|_| RejectReason::ManifestInvalid)?;

    let mut entries: Vec<(Option<PathBuf>, [u8; 32])> = Vec::new();
    if let Some(hex) = manifest.sha256.as_deref() {
        let digest = parse_hex_sha256(hex).ok_or(RejectReason::ManifestInvalid)?;
        entries.push((manifest.binary, digest));
    }
    for target in manifest.targets {
        let digest = parse_hex_sha256(&target.sha256).ok_or(RejectReason::ManifestInvalid)?;
        entries.push((target.binary, digest));
    }
    if entries.is_empty() {
        return Err(RejectReason::ManifestInvalid);
    }

    let watched_canon = strip_verbatim(
        fs::canonicalize(watched_binary).unwrap_or_else(|_| watched_binary.to_path_buf()),
    );
    let (candidate_path, expected_sha256) =
        select_manifest_entry(&entries, &watched_canon).ok_or(RejectReason::ManifestInvalid)?;

    if !candidate_path.is_absolute() {
        return Err(RejectReason::ManifestInvalid);
    }
    if shares_directory_tree(&manifest_canon, &candidate_path) {
        return Err(RejectReason::UntrustedManifest);
    }
    if is_in_untrusted_workspace(&candidate_path, launch_dir, workspace_roots) {
        return Err(RejectReason::WorkspaceRejected);
    }

    #[cfg(windows)]
    {
        let (mut file, final_path) = open_locked_non_symlink(&candidate_path)?;
        if !final_path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        {
            return Err(RejectReason::UnsafePermissions);
        }
        if !same_path(&final_path, &candidate_path) {
            return Err(RejectReason::SymlinkRejected);
        }
        if shares_directory_tree(&manifest_canon, &final_path) {
            return Err(RejectReason::UntrustedManifest);
        }
        if is_in_untrusted_workspace(&final_path, launch_dir, workspace_roots) {
            return Err(RejectReason::WorkspaceRejected);
        }
        let actual = sha256_reader(&mut file).map_err(|_| RejectReason::UnsafePermissions)?;
        if !ct_eq(&actual, &expected_sha256) {
            return Err(RejectReason::HashMismatch);
        }
        Ok(VerifiedCandidate {
            display_path: final_path.clone(),
            exec_path: final_path,
            _lock: file,
        })
    }

    #[cfg(target_os = "linux")]
    {
        use std::os::unix::io::AsRawFd;
        let (mut file, canonical) = open_verified_non_symlink(&candidate_path, true)?;
        if !same_path(&canonical, &candidate_path) {
            return Err(RejectReason::SymlinkRejected);
        }
        if shares_directory_tree(&manifest_canon, &canonical) {
            return Err(RejectReason::UntrustedManifest);
        }
        if is_in_untrusted_workspace(&canonical, launch_dir, workspace_roots) {
            return Err(RejectReason::WorkspaceRejected);
        }
        let actual = sha256_reader(&mut file).map_err(|_| RejectReason::UnsafePermissions)?;
        if !ct_eq(&actual, &expected_sha256) {
            return Err(RejectReason::HashMismatch);
        }
        let exec_path = PathBuf::from(format!("/proc/self/fd/{}", file.as_raw_fd()));
        Ok(VerifiedCandidate {
            exec_path,
            display_path: canonical,
            _fd: file,
        })
    }

    #[cfg(all(unix, not(target_os = "linux")))]
    {
        let (mut file, canonical) = open_verified_non_symlink(&candidate_path, true)?;
        if !same_path(&canonical, &candidate_path) {
            return Err(RejectReason::SymlinkRejected);
        }
        if shares_directory_tree(&manifest_canon, &canonical) {
            return Err(RejectReason::UntrustedManifest);
        }
        if is_in_untrusted_workspace(&canonical, launch_dir, workspace_roots) {
            return Err(RejectReason::WorkspaceRejected);
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|_| RejectReason::UnsafePermissions)?;
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let actual = hasher.finalize();
        if !ct_eq(&actual, &expected_sha256) {
            return Err(RejectReason::HashMismatch);
        }
        let staged_file = stage_verified_bytes(&bytes)?;
        Ok(VerifiedCandidate {
            exec_path: staged_file.clone(),
            display_path: canonical,
            staged_file,
        })
    }
}

fn select_manifest_entry(
    entries: &[(Option<PathBuf>, [u8; 32])],
    watched_canon: &Path,
) -> Option<(PathBuf, [u8; 32])> {
    for (bin, sha) in entries {
        match bin {
            Some(path) if path.is_absolute() => {
                let norm = strip_verbatim(path.clone());
                if same_path(&norm, watched_canon) {
                    return Some((norm, *sha));
                }
            }
            None => return Some((watched_canon.to_path_buf(), *sha)),
            _ => {}
        }
    }
    // Single explicit versioned target (e.g. Homebrew Cellar / Nix / side-by-side install)
    // where the manifest explicitly points to a new absolute path.
    if entries.len() == 1 {
        if let Some(path) = &entries[0].0 {
            if path.is_absolute() {
                return Some((strip_verbatim(path.clone()), entries[0].1));
            }
        }
    }
    None
}

/// Runs an isolated short-timeout `bykit mcp` `initialize` probe ONLY on a candidate that
/// has already passed cryptographic SHA-256 authorization (`VerifiedCandidate`).
pub(super) fn probe_verified(verified: &VerifiedCandidate) -> bool {
    let mut cmd = Command::new(verified.exec_path());
    #[cfg(unix)]
    cmd.arg0(&verified.display_path);
    cmd.arg("mcp")
        .env("BYKIT_STATS", "off")
        .env(DISABLE_ENV, "1")
        .env_remove("BYKIT_EVENTS")
        .env_remove(HANDOFF_ENV)
        .env_remove("BYKIT_CWD")
        .env_remove(MANIFEST_ENV)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(safe_dir) = verified.safe_probe_dir() {
        cmd.current_dir(safe_dir);
    }
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let Ok(mut child) = cmd.spawn() else {
        return false;
    };
    let probe = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"bykit-refresh-probe","version":"1"}}}"#;
    let sent = child
        .stdin
        .take()
        .is_some_and(|mut stdin| writeln!(stdin, "{probe}").is_ok());
    let deadline = Instant::now() + PROBE_TIMEOUT;
    while sent && Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(status)) => {
                return status.success()
                    && child
                        .stdout
                        .take()
                        .and_then(|stdout| serde_json::from_reader::<_, Value>(stdout).ok())
                        .is_some_and(|reply| {
                            reply["id"] == 1
                                && reply["result"]["serverInfo"]["name"] == "bykit"
                                && reply["result"]["serverInfo"]["version"]
                                    .as_str()
                                    .is_some_and(|version| !version.is_empty())
                                && reply["result"]["capabilities"]["tools"].is_object()
                        });
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}

pub(super) struct UpgradeWatcher {
    launch: LaunchSpec,
    baseline: WatchSnapshot,
    failed: Option<WatchSnapshot>,
    last_check: Instant,
    interval: Duration,
    reexecs: u8,
    depth: u8,
    enabled: bool,
}

impl UpgradeWatcher {
    pub(super) fn new(launch: LaunchSpec, handoff: Option<&HandoffState>) -> Self {
        #[cfg(all(unix, not(target_os = "linux")))]
        let launch = {
            let mut launch = launch;
            if handoff.is_some() && launch.refresh_manifest.is_some() {
                resume_staged_launch(&mut launch);
            }
            launch
        };

        let reexecs = handoff.map_or(0, |h| h.reexecs);
        let depth = handoff.map_or(0, |h| h.depth);
        let under_limit = if cfg!(unix) {
            reexecs < MAX_REEXECS
        } else {
            depth < MAX_HANDOFF_DEPTH
        };
        let baseline = WatchSnapshot {
            binary: launch.binary.as_deref().and_then(BinaryFingerprint::of),
            manifest: launch
                .refresh_manifest
                .as_deref()
                .and_then(BinaryFingerprint::of),
        };
        let enabled = !env_truthy(DISABLE_ENV) && under_limit && baseline.binary.is_some();
        let interval = check_interval();
        Self {
            launch,
            baseline,
            failed: None,
            last_check: Instant::now()
                .checked_sub(interval)
                .unwrap_or_else(Instant::now),
            interval,
            reexecs,
            depth,
            enabled,
        }
    }

    pub(super) fn enabled(&self) -> bool {
        self.enabled
    }

    #[cfg(unix)]
    pub(super) fn interval(&self) -> Duration {
        self.interval
    }

    fn current_snapshot(&self) -> WatchSnapshot {
        WatchSnapshot {
            binary: self
                .launch
                .binary
                .as_deref()
                .and_then(BinaryFingerprint::of),
            manifest: self
                .launch
                .refresh_manifest
                .as_deref()
                .and_then(BinaryFingerprint::of),
        }
    }

    /// Checks for a changed binary (or updated trusted manifest).
    /// Returns a cryptographically verified AND probed `VerifiedCandidate` only when an
    /// opt-in trusted manifest authorizes it; otherwise logs a passive diagnostic once per
    /// snapshot and returns `None` so the existing session continues uninterrupted.
    pub(super) fn check_verified(
        &mut self,
        stats_enabled: bool,
        client: Option<&'static str>,
        launch_dir: Option<&Path>,
        workspace_roots: &[PathBuf],
    ) -> Option<(VerifiedCandidate, WatchSnapshot)> {
        if !self.enabled || self.last_check.elapsed() < self.interval {
            return None;
        }
        self.last_check = Instant::now();
        let watched = self.launch.binary.clone()?;
        let current = self.current_snapshot();
        // Trigger when the binary changed on disk (including becoming a symlink/missing),
        // OR when an opt-in trusted manifest was updated (e.g. versioned-dir upgrade).
        let binary_changed = current.binary != self.baseline.binary;
        let manifest_changed =
            self.launch.refresh_manifest.is_some() && current.manifest != self.baseline.manifest;
        if !binary_changed && !manifest_changed {
            return None;
        }
        if self.failed.as_ref() == Some(&current) {
            return None;
        }

        let started = Instant::now();
        let effective_launch = launch_dir.or(self.launch.initial_cwd.as_deref());
        let mut all_workspaces: Vec<PathBuf> = workspace_roots.to_vec();
        if let Some(locked) = &self.launch.locked_cwd {
            all_workspaces.push(locked.clone());
        }

        match authorize_candidate(
            &watched,
            self.launch.refresh_manifest.as_deref(),
            effective_launch,
            &all_workspaces,
            self.launch.argv0_relative,
        ) {
            Ok(verified) => {
                if probe_verified(&verified) {
                    // The installer may replace the binary while we hash or probe
                    // it. Do not exec a superseded inode or cache the new snapshot.
                    #[cfg(unix)]
                    if current != self.current_snapshot() {
                        #[cfg(not(target_os = "linux"))]
                        verified.cleanup_staged_on_failure();
                        return None;
                    }
                    stats::log(
                        "mcp.refresh",
                        0,
                        0,
                        0,
                        started.elapsed(),
                        stats_enabled,
                        None,
                        None,
                        None,
                        Some(stats::Measurement::Mcp(client, None)),
                    );
                    Some((verified, current))
                } else {
                    #[cfg(all(unix, not(target_os = "linux")))]
                    verified.cleanup_staged_on_failure();
                    self.record_rejection(
                        current,
                        RejectReason::ProbeFailed,
                        started.elapsed(),
                        stats_enabled,
                        client,
                        &watched,
                    );
                    None
                }
            }
            Err(reason) => {
                self.record_rejection(
                    current,
                    reason,
                    started.elapsed(),
                    stats_enabled,
                    client,
                    &watched,
                );
                None
            }
        }
    }

    fn record_rejection(
        &mut self,
        snapshot: WatchSnapshot,
        reason: RejectReason,
        elapsed: Duration,
        stats_enabled: bool,
        client: Option<&'static str>,
        watched: &Path,
    ) {
        self.failed = Some(snapshot);
        match reason {
            RejectReason::UntrustedChange => {
                eprintln!(
                    "bykit mcp: binary changed on disk ({}); staying on current process (no trusted refresh manifest configured; reconnect client or opt in with --refresh-manifest / {MANIFEST_ENV})",
                    watched.display()
                );
            }
            _ => {
                eprintln!(
                    "bykit mcp: skipped binary refresh ({}); staying on current process",
                    reason.as_str()
                );
            }
        }
        stats::log(
            "mcp.refresh",
            1,
            0,
            0,
            elapsed,
            stats_enabled,
            None,
            Some(reason.as_str()),
            None,
            Some(stats::Measurement::Mcp(client, None)),
        );
    }

    pub(super) fn mark_failed(&mut self, snapshot: WatchSnapshot) {
        self.failed = Some(snapshot);
    }

    pub(super) fn next_state(
        &self,
        client: Option<&'static str>,
        cwd_locked: bool,
        roots_supported: bool,
        launch_dir: Option<&Path>,
        root_state: super::RootState,
        roots_seq: u64,
    ) -> HandoffState {
        HandoffState {
            client: client.map(str::to_owned),
            cwd_locked,
            roots_supported,
            launch_dir: launch_dir
                .map(Path::to_path_buf)
                .or_else(|| self.launch.initial_cwd.clone()),
            root_state,
            roots_seq,
            reexecs: self.reexecs.saturating_add(u8::from(cfg!(unix))),
            depth: self.depth.saturating_add(u8::from(!cfg!(unix))),
        }
    }

    pub(super) fn args(&self) -> &[String] {
        &self.launch.args
    }

    pub(super) fn explicit_cwd_flag(&self) -> bool {
        self.launch.explicit_cwd_flag
    }

    pub(super) fn locked_cwd(&self) -> Option<&Path> {
        self.launch.locked_cwd.as_deref()
    }
}

pub(super) struct HandoffPlan {
    pub verified: VerifiedCandidate,
    pub snapshot: WatchSnapshot,
    pub args: Vec<String>,
    pub state: HandoffState,
    pub explicit_cwd_flag: bool,
    pub locked_cwd: Option<PathBuf>,
    pub launch_dir: Option<PathBuf>,
    #[cfg(windows)]
    pub pending_line: Vec<u8>,
    #[cfg(windows)]
    pub buffered: Vec<u8>,
}

fn configure_handoff_command(cmd: &mut Command, plan: &HandoffPlan) {
    cmd.args(&plan.args);
    if let Ok(encoded) = serde_json::to_string(&plan.state) {
        cmd.env(HANDOFF_ENV, encoded);
    }
    if plan.explicit_cwd_flag {
        cmd.env_remove("BYKIT_CWD");
    } else if let Some(locked) = &plan.locked_cwd {
        cmd.env("BYKIT_CWD", locked);
    } else {
        cmd.env_remove("BYKIT_CWD");
        if let Some(dir) = plan.launch_dir.as_deref().filter(|d| d.is_dir()) {
            cmd.current_dir(dir);
        }
    }
}

/// On Unix, replaces the current process in place with the verified binary, keeping the
/// client's stdin/stdout file descriptors open without disconnecting.
#[cfg(unix)]
pub(super) fn exec_in_place(plan: &HandoffPlan) -> io::Error {
    let mut cmd = Command::new(plan.verified.exec_path());
    cmd.arg0(&plan.verified.display_path);
    configure_handoff_command(&mut cmd, plan);
    let err = cmd.exec();
    #[cfg(all(unix, not(target_os = "linux")))]
    let _ = fs::remove_file(&plan.verified.staged_file);
    err
}

#[cfg(windows)]
pub(super) enum RelayError {
    /// Failed before forwarding any buffered client input; caller can resume on the
    /// current process without losing a single byte.
    SpawnFailed(Box<HandoffPlan>, io::Error),
    Io(io::Error),
}

/// Transparently hands off an open stdio session to a verified replacement binary without
/// disconnecting the MCP client. Used on Windows where POSIX `exec` does not exist.
#[cfg(windows)]
pub(super) fn relay_handoff(plan: HandoffPlan) -> Result<(), RelayError> {
    let mut cmd = Command::new(plan.verified.exec_path());
    configure_handoff_command(&mut cmd, &plan);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .creation_flags(CREATE_NO_WINDOW);

    // `plan.verified` stays alive across `spawn()`, keeping its `FILE_SHARE_READ` lock so
    // the exact SHA-256 verified bytes are mapped into the child process.
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(error) => return Err(RelayError::SpawnFailed(Box::new(plan), error)),
    };
    let HandoffPlan {
        verified,
        pending_line,
        buffered,
        ..
    } = plan;
    drop(verified);

    let mut child_stdin = child
        .stdin
        .take()
        .ok_or_else(|| RelayError::Io(io::Error::other("child stdin unavailable")))?;
    let child_stdout = child
        .stdout
        .take()
        .ok_or_else(|| RelayError::Io(io::Error::other("child stdout unavailable")))?;

    if !pending_line.is_empty() {
        child_stdin
            .write_all(&pending_line)
            .map_err(RelayError::Io)?;
    }
    if !buffered.is_empty() {
        child_stdin.write_all(&buffered).map_err(RelayError::Io)?;
    }
    child_stdin.flush().map_err(RelayError::Io)?;

    std::thread::spawn(move || {
        let mut stdin = io::stdin();
        let mut buf = [0u8; 8192];
        loop {
            match stdin.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if child_stdin.write_all(&buf[..n]).is_err() || child_stdin.flush().is_err() {
                        break;
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
    });

    let mut out = io::stdout();
    let mut reader = BufReader::new(child_stdout);
    let mut line = Vec::new();
    while reader
        .read_until(b'\n', &mut line)
        .map_err(RelayError::Io)?
        != 0
    {
        out.write_all(&line).map_err(RelayError::Io)?;
        out.flush().map_err(RelayError::Io)?;
        line.clear();
    }
    drop(reader);
    let _ = child.wait();
    Ok(())
}

/// On Unix, waits for stdin readability up to `timeout` so idle servers can refresh on disk
/// upgrades before the next request even arrives.
#[cfg(unix)]
pub(super) fn wait_stdin_readable(timeout: Duration) -> io::Result<bool> {
    let ms = timeout.as_millis().clamp(50, 5_000) as libc::c_int;
    let mut fds = libc::pollfd {
        fd: libc::STDIN_FILENO,
        events: libc::POLLIN,
        revents: 0,
    };
    loop {
        // SAFETY: `fds` points to one valid `pollfd` struct for the duration of the call.
        let rc = unsafe { libc::poll(&mut fds, 1, ms) };
        if rc > 0 {
            return Ok(true);
        }
        if rc == 0 {
            return Ok(false);
        }
        let err = io::Error::last_os_error();
        if err.kind() == io::ErrorKind::Interrupted {
            continue;
        }
        return Err(err);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_lower(digest: &[u8; 32]) -> String {
        let mut s = String::with_capacity(64);
        for b in digest {
            s.push_str(&format!("{b:02x}"));
        }
        s
    }

    #[test]
    fn sha256_matches_fips_180_4_vectors() {
        let hash = |data: &[u8]| {
            let mut h = Sha256::new();
            h.update(data);
            hex_lower(&h.finalize())
        };
        assert_eq!(
            hash(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hash(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hash(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // Streaming multi-chunk vector: 1,000,000 'a' bytes.
        let mut h = Sha256::new();
        let chunk = [b'a'; 1000];
        for _ in 0..1000 {
            h.update(&chunk);
        }
        assert_eq!(
            hex_lower(&h.finalize()),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn rejects_untrusted_sibling_relative_workspace_and_hash_mismatch() {
        let dir = tempfile::tempdir().unwrap();
        let root = strip_verbatim(fs::canonicalize(dir.path()).unwrap());
        let bin_dir = root.join("bin");
        let trust_dir = root.join("trust");
        let work_dir = root.join("work");
        fs::create_dir_all(&bin_dir).unwrap();
        fs::create_dir_all(&trust_dir).unwrap();
        fs::create_dir_all(&work_dir).unwrap();

        let cand = bin_dir.join(if cfg!(windows) { "bykit.exe" } else { "bykit" });
        fs::write(&cand, b"candidate bytes").unwrap();
        #[cfg(unix)]
        fs::set_permissions(&cand, fs::Permissions::from_mode(0o755)).unwrap();
        let mut hasher = Sha256::new();
        hasher.update(b"candidate bytes");
        let good_sha = hex_lower(&hasher.finalize());

        // 1. No manifest -> UntrustedChange (never runs candidate).
        assert_eq!(
            authorize_candidate(
                &cand,
                None,
                Some(&work_dir),
                std::slice::from_ref(&work_dir),
                false
            )
            .err(),
            Some(RejectReason::UntrustedChange)
        );

        // 2. Relative manifest path -> UntrustedManifest.
        assert_eq!(
            authorize_candidate(
                &cand,
                Some(Path::new("trust/manifest.json")),
                Some(&work_dir),
                std::slice::from_ref(&work_dir),
                false,
            )
            .err(),
            Some(RejectReason::UntrustedManifest)
        );

        // 3. Sibling manifest next to binary -> UntrustedManifest (never a trust root).
        let sibling_manifest = bin_dir.join("manifest.json");
        fs::write(
            &sibling_manifest,
            serde_json::json!({"binary": &cand, "sha256": &good_sha}).to_string(),
        )
        .unwrap();
        assert_eq!(
            authorize_candidate(
                &cand,
                Some(&sibling_manifest),
                Some(&work_dir),
                std::slice::from_ref(&work_dir),
                false,
            )
            .err(),
            Some(RejectReason::UntrustedManifest)
        );

        // 4. Manifest inside workspace -> WorkspaceRejected.
        let ws_manifest = work_dir.join("manifest.json");
        fs::write(
            &ws_manifest,
            serde_json::json!({"binary": &cand, "sha256": &good_sha}).to_string(),
        )
        .unwrap();
        assert_eq!(
            authorize_candidate(
                &cand,
                Some(&ws_manifest),
                Some(&work_dir),
                std::slice::from_ref(&work_dir),
                false,
            )
            .err(),
            Some(RejectReason::WorkspaceRejected)
        );

        // 5. Wrong SHA-256 in trusted manifest -> HashMismatch.
        let good_manifest = trust_dir.join("manifest.json");
        fs::write(
            &good_manifest,
            serde_json::json!({"binary": &cand, "sha256": "0".repeat(64)}).to_string(),
        )
        .unwrap();
        assert_eq!(
            authorize_candidate(
                &cand,
                Some(&good_manifest),
                Some(&work_dir),
                std::slice::from_ref(&work_dir),
                false,
            )
            .err(),
            Some(RejectReason::HashMismatch)
        );

        // 6. Relative argv0 launch -> RelativeLaunch even with valid manifest.
        fs::write(
            &good_manifest,
            serde_json::json!({"binary": &cand, "sha256": &good_sha}).to_string(),
        )
        .unwrap();
        assert_eq!(
            authorize_candidate(
                &cand,
                Some(&good_manifest),
                Some(&work_dir),
                std::slice::from_ref(&work_dir),
                true,
            )
            .err(),
            Some(RejectReason::RelativeLaunch)
        );

        // 7. Valid trusted manifest outside workspace & binary dir -> succeeds AND locks on Windows.
        let verified = authorize_candidate(
            &cand,
            Some(&good_manifest),
            Some(&work_dir),
            std::slice::from_ref(&work_dir),
            false,
        )
        .expect("trusted manifest with matching SHA-256 must authorize");
        #[cfg(windows)]
        {
            // Kernel lock prevents post-hash overwrite or rename while `VerifiedCandidate` is held.
            assert!(
                fs::OpenOptions::new().write(true).open(&cand).is_err(),
                "verified candidate must be locked against write on Windows"
            );
            assert!(
                fs::rename(&cand, bin_dir.join("moved.exe")).is_err(),
                "verified candidate must be locked against rename on Windows"
            );
        }
        // Corrupt bytes fail the probe AFTER authorization, never before.
        assert!(!probe_verified(&verified));
        #[cfg(all(unix, not(target_os = "linux")))]
        verified.cleanup_staged_on_failure();

        // 8. Candidate or manifest inside a git repo is rejected.
        let repo = root.join("repo");
        fs::create_dir_all(repo.join(".git")).unwrap();
        let repo_manifest = repo.join("manifest.json");
        fs::write(
            &repo_manifest,
            serde_json::json!({"binary": &cand, "sha256": &good_sha}).to_string(),
        )
        .unwrap();
        assert_eq!(
            authorize_candidate(
                &cand,
                Some(&repo_manifest),
                Some(&work_dir),
                std::slice::from_ref(&work_dir),
                false,
            )
            .err(),
            Some(RejectReason::WorkspaceRejected)
        );

        // 9. Symlink candidate or symlink manifest is rejected when OS allows symlink creation.
        let link_cand = bin_dir.join(if cfg!(windows) { "link.exe" } else { "link" });
        #[cfg(unix)]
        let made_link = std::os::unix::fs::symlink(&cand, &link_cand).is_ok();
        #[cfg(windows)]
        let made_link = std::os::windows::fs::symlink_file(&cand, &link_cand).is_ok();
        if made_link {
            let link_manifest = trust_dir.join("link_manifest.json");
            fs::write(
                &link_manifest,
                serde_json::json!({"binary": &link_cand, "sha256": &good_sha}).to_string(),
            )
            .unwrap();
            assert_eq!(
                authorize_candidate(
                    &link_cand,
                    Some(&link_manifest),
                    Some(&work_dir),
                    std::slice::from_ref(&work_dir),
                    false,
                )
                .err(),
                Some(RejectReason::SymlinkRejected)
            );
        }
    }

    #[test]
    fn handoff_state_round_trips_without_secrets() {
        let state = HandoffState {
            client: Some("claude".into()),
            cwd_locked: true,
            roots_supported: true,
            launch_dir: Some(PathBuf::from("/launch")),
            root_state: super::super::RootState::AmbiguousRoots {
                total: 2,
                valid: 1,
                invalid: 1,
            },
            roots_seq: 4,
            reexecs: 2,
            depth: 1,
        };
        let encoded = serde_json::to_string(&state).unwrap();
        let decoded: HandoffState = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.client.as_deref(), Some("claude"));
        assert!(decoded.cwd_locked);
        assert!(decoded.roots_supported);
        assert_eq!(decoded.roots_seq, 4);
        assert_eq!(
            decoded.root_state,
            super::super::RootState::AmbiguousRoots {
                total: 2,
                valid: 1,
                invalid: 1,
            }
        );
        assert_eq!(decoded.reexecs, 2);
        assert_eq!(decoded.depth, 1);
    }
}
