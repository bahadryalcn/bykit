use super::display;
use crate::{governance::Invocation, runners::strip_ansi};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind, Read},
    path::{Path, PathBuf},
};

const SOURCE_BYTES: u64 = 512 * 1024;
const MAX_PATH_BYTES: usize = 1024;
const MAX_COMPONENTS: usize = 48;

pub(super) fn open_log(path: &Path) -> io::Result<File> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "expected a regular file",
        ));
    }
    let file = open_file(path)?;
    match file.metadata()?.is_file() {
        true => Ok(file),
        false => Err(ErrorKind::InvalidInput.into()),
    }
}

pub(super) struct Root {
    path: PathBuf,
    prefix: String,
}

impl Root {
    pub(super) fn open(path: &Path) -> io::Result<Self> {
        let path = fs::canonicalize(path)?;
        if !path.is_dir() {
            return Err(ErrorKind::NotADirectory.into());
        }
        let prefix = path.to_string_lossy();
        let prefix = if cfg!(windows) {
            prefix.replace('\\', "/")
        } else {
            prefix.into_owned()
        };
        let prefix = prefix
            .strip_prefix("//?/")
            .unwrap_or(&prefix)
            .trim_end_matches('/');
        Ok(Self {
            path,
            prefix: prefix.to_owned(),
        })
    }

    pub(super) fn relative(&self, logged: &str) -> Option<String> {
        if logged.is_empty() || logged.len() > MAX_PATH_BYTES {
            return None;
        }
        let logged = match logged.strip_prefix("file://") {
            Some(local) if local.starts_with('/') => local,
            Some(_) => return None,
            None => logged,
        };
        let logged = if cfg!(windows) {
            let logged = match logged.strip_prefix("//?/") {
                Some(local) if drive_path(local) => local,
                Some(_) => return None,
                None => logged,
            };
            logged
                .strip_prefix('/')
                .filter(|p| drive_path(p))
                .unwrap_or(logged)
        } else {
            logged
        };
        if logged.starts_with("//") || logged.split('/').any(|part| part == "..") {
            return None;
        }
        let tail = if logged.starts_with('/') || drive_path(logged) {
            let prefix = logged.get(..self.prefix.len())?;
            if prefix != self.prefix {
                // Only the drive letter is unconditionally case-insensitive.
                if !cfg!(windows)
                    || !prefix.get(..2)?.eq_ignore_ascii_case(self.prefix.get(..2)?)
                    || prefix.get(2..)? != self.prefix.get(2..)?
                {
                    return None;
                }
            }
            logged.get(self.prefix.len()..)?.strip_prefix('/')?
        } else {
            logged
        };
        let parts: Vec<_> = tail
            .split('/')
            .filter(|part| !matches!(*part, "." | ""))
            .take(MAX_COMPONENTS + 1)
            .collect();
        if parts.len() > MAX_COMPONENTS || !parts.iter().all(|part| safe_name(part)) {
            return None;
        }
        let (_, ext) = parts.last()?.rsplit_once('.')?;
        let source = matches!(
            ext.to_ascii_lowercase().as_str(),
            "rs" | "py"
                | "pyi"
                | "js"
                | "jsx"
                | "mjs"
                | "cjs"
                | "ts"
                | "tsx"
                | "mts"
                | "cts"
                | "vue"
                | "svelte"
                | "astro"
        );
        source.then(|| parts.join("/"))
    }

    pub(super) fn read(&self, logged: &str, invocation: &mut Invocation) -> Option<Source> {
        let relative = self.relative(logged)?;
        let candidate = self.path.join(&relative);
        invocation
            .check_resolved_paths([candidate.as_path()])
            .ok()?;
        let file = open_source(&self.path, &relative).ok()?;
        let actual = opened_path(&file).ok()?;
        let actual_relative = actual.strip_prefix(&self.path).ok()?;
        self.relative(&actual_relative.to_str()?.replace('\\', "/"))?;
        if actual != candidate {
            invocation.check_resolved_paths([actual.as_path()]).ok()?;
        }
        let mut bytes = Vec::new();
        file.take(SOURCE_BYTES + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() as u64 > SOURCE_BYTES {
            let end = bytes[..SOURCE_BYTES as usize]
                .iter()
                .rposition(|&byte| byte == b'\n')?;
            bytes.truncate(end + 1);
        }
        let text = String::from_utf8(bytes).ok()?;
        if text.contains('\0')
            || text
                .lines()
                .any(|line| line.contains("-----BEGIN ") && line.contains("PRIVATE KEY"))
        {
            return None;
        }
        Some(Source(text))
    }
}

fn drive_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.first().is_some_and(u8::is_ascii_alphabetic) && bytes.get(1..3) == Some(&b":/"[..])
}

fn safe_name(name: &str) -> bool {
    if name.starts_with(['.', ' '])
        || name.ends_with(['.', ' '])
        || name.contains([':', '"', '<', '>', '|', '?', '*', '~', '%'])
        || name.chars().any(char::is_control)
    {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    let stem = lower.split('.').next().unwrap_or_default();
    !matches!(stem, "con" | "prn" | "aux" | "nul" | "conin$" | "conout$")
        && !["com", "lpt"].iter().any(|prefix| {
            stem.strip_prefix(*prefix).is_some_and(|digit| {
                matches!(
                    digit,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        })
        && !lower.split(['.', '-', '_', ' ']).any(|token| {
            matches!(
                token,
                "secret"
                    | "secrets"
                    | "credential"
                    | "credentials"
                    | "password"
                    | "passwords"
                    | "passwd"
                    | "keyring"
            )
        })
        && ![
            "private_key",
            "private-key",
            "api_key",
            "api-key",
            "access_token",
            "access-token",
            "id_rsa",
            "id_ed25519",
        ]
        .iter()
        .any(|marker| lower.contains(*marker))
}

pub(super) struct Source(String);

impl Source {
    pub(super) fn excerpt(&self, line: usize, rows: &mut Vec<String>) -> bool {
        let first = line.saturating_sub(2).max(1);
        let mut found = false;
        let mut context = Vec::new();
        for (offset, text) in self
            .0
            .lines()
            .skip(first - 1)
            .take(line - first + 3)
            .enumerate()
        {
            let number = first + offset;
            let mark = if number == line {
                found = true;
                '>'
            } else {
                ' '
            };
            context.push(format!(
                "  {mark} L{number} | {}",
                display(&strip_ansi(text), 180)
            ));
        }
        if found {
            rows.extend(context);
        }
        found
    }
}

#[cfg(unix)]
fn open_file(path: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;

    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path)
}

#[cfg(unix)]
fn open_source(root: &Path, relative: &str) -> io::Result<File> {
    use std::{
        ffi::CString,
        os::{
            fd::{AsRawFd, FromRawFd},
            unix::fs::{MetadataExt, OpenOptionsExt},
        },
    };

    let mut directory = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(root)?;
    let mut parts = relative.split('/').peekable();
    loop {
        let name = CString::new(parts.next().ok_or(ErrorKind::InvalidInput)?)?;
        let last = parts.peek().is_none();
        let flags = if last {
            let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
            // SAFETY: the parent is open, name is NUL-terminated and stat is writable.
            let status = unsafe {
                libc::fstatat(
                    directory.as_raw_fd(),
                    name.as_ptr(),
                    stat.as_mut_ptr(),
                    libc::AT_SYMLINK_NOFOLLOW,
                )
            };
            if status != 0 {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: fstatat initialized stat on success.
            let stat = unsafe { stat.assume_init() };
            if stat.st_mode & libc::S_IFMT != libc::S_IFREG || stat.st_nlink != 1 {
                return Err(ErrorKind::InvalidInput.into());
            }
            libc::O_NONBLOCK | libc::O_NOCTTY
        } else {
            libc::O_DIRECTORY
        };
        // SAFETY: the parent is open and name is NUL-terminated. No mode is needed without O_CREAT.
        let fd = unsafe {
            libc::openat(
                directory.as_raw_fd(),
                name.as_ptr(),
                flags | libc::O_CLOEXEC | libc::O_NOFOLLOW,
            )
        };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: successful openat returns a fresh descriptor.
        let entry = unsafe { File::from_raw_fd(fd) };
        if last {
            let metadata = entry.metadata()?;
            return if metadata.is_file() && metadata.nlink() == 1 {
                Ok(entry)
            } else {
                Err(ErrorKind::InvalidInput.into())
            };
        }
        directory = entry;
    }
}

#[cfg(target_os = "linux")]
fn opened_path(file: &File) -> io::Result<PathBuf> {
    use std::os::fd::AsRawFd;

    fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))
}

#[cfg(target_os = "macos")]
fn opened_path(file: &File) -> io::Result<PathBuf> {
    use std::{
        ffi::OsString,
        os::{fd::AsRawFd, unix::ffi::OsStringExt},
    };

    let mut name = vec![0_u8; libc::PATH_MAX as usize];
    // SAFETY: the file handle is live and name is a writable PATH_MAX buffer.
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETPATH, name.as_mut_ptr()) } == -1 {
        return Err(io::Error::last_os_error());
    }
    let end = name
        .iter()
        .position(|&byte| byte == 0)
        .ok_or(ErrorKind::InvalidData)?;
    name.truncate(end);
    Ok(OsString::from_vec(name).into())
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
fn opened_path(_: &File) -> io::Result<PathBuf> {
    Err(ErrorKind::Unsupported.into())
}

#[cfg(windows)]
fn open_file(path: &Path) -> io::Result<File> {
    open_entry(path, false)
}

#[cfg(windows)]
fn open_entry(path: &Path, directory: bool) -> io::Result<File> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };

    let mut options = OpenOptions::new();
    options
        .read(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
    if directory {
        options.access_mode(FILE_READ_ATTRIBUTES);
    }
    let file = options.open(path)?;
    let metadata = file.metadata()?;
    if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || (directory && !metadata.is_dir())
        || (!directory && !metadata.is_file())
    {
        return Err(ErrorKind::InvalidInput.into());
    }
    Ok(file)
}

#[cfg(windows)]
fn open_source(root: &Path, relative: &str) -> io::Result<File> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };

    // Open each component without following reparse points. Hold directory handles
    // without delete sharing until the final entry is open.
    let mut directories = vec![open_entry(root, true)?];
    let mut path = root.to_owned();
    let mut parts = relative.split('/').peekable();
    while let Some(part) = parts.next() {
        path.push(part);
        if parts.peek().is_some() {
            directories.push(open_entry(&path, true)?);
            continue;
        }
        if !fs::symlink_metadata(&path)?.is_file() {
            return Err(ErrorKind::InvalidInput.into());
        }
        let entry = open_entry(&path, false)?;
        let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
        // SAFETY: the handle is live and info points to writable output.
        if unsafe { GetFileInformationByHandle(entry.as_raw_handle(), info.as_mut_ptr()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: GetFileInformationByHandle initialized info on success.
        if unsafe { info.assume_init() }.nNumberOfLinks != 1 {
            return Err(ErrorKind::InvalidInput.into());
        }
        return Ok(entry);
    }
    Err(ErrorKind::InvalidInput.into())
}

#[cfg(windows)]
fn opened_path(file: &File) -> io::Result<PathBuf> {
    use std::{
        ffi::OsString,
        os::windows::{ffi::OsStringExt, io::AsRawHandle},
    };
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileType, GetFinalPathNameByHandleW, FILE_TYPE_DISK,
    };

    let handle = file.as_raw_handle();
    // SAFETY: handle is live. A null buffer and zero size request the required length.
    let capacity = unsafe {
        if GetFileType(handle) != FILE_TYPE_DISK {
            return Err(ErrorKind::InvalidInput.into());
        }
        GetFinalPathNameByHandleW(handle, std::ptr::null_mut(), 0, 0)
    };
    if capacity == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut name = vec![0; capacity as usize];
    // SAFETY: the buffer is writable and has capacity wide characters.
    let length = unsafe { GetFinalPathNameByHandleW(handle, name.as_mut_ptr(), capacity, 0) };
    if length == 0 {
        return Err(io::Error::last_os_error());
    }
    if length >= capacity {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(OsString::from_wide(&name[..length as usize]).into())
}
