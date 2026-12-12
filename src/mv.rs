//! `bykit mv SRC DST [--refs]`.
use crate::{
    failed,
    files::display,
    input,
    paging::{Body, Opts},
    search, Error, Result,
};
use std::{
    ffi::{OsStr, OsString},
    fs::{self, File},
    io::{self, BufRead, BufReader, ErrorKind, Seek},
    path::{Component, Path, PathBuf},
    time::Duration,
};

/// `error` with a fixed stats category.
fn because(reason: &'static str, error: Error) -> Error {
    Error {
        reason: Some(reason),
        ..error
    }
}

fn usage(message: impl Into<String>) -> Error {
    because("usage", input(message))
}

fn io_error(path: &Path, error: &io::Error) -> Error {
    because("io", failed(format!("{}: {error}", shown(path))))
}

/// Without `refs` the body is one line; with it, the body also lists the files that still
/// mention the old path. `opts` carries the requested page: `--page 2` is a second call,
/// made after the first one already moved SRC. `deadline` bounds the reference scan as in
/// `find` (`None` under `--all`).
pub fn run(
    src: &Path,
    dst: &Path,
    refs: bool,
    opts: &Opts,
    deadline: Option<Duration>,
) -> Result<Body> {
    let page = opts.page.unwrap_or(1);
    if page == 0 {
        // Paging would refuse it too, but only after the move.
        return Err(because("page_range", input("page 0 is out of range")));
    }
    if let Some(problem) = dst.components().find_map(|part| match part {
        Component::Normal(name) if cfg!(windows) => windows_name_problem(&name.to_string_lossy()),
        _ => None,
    }) {
        let message = format!("{}: {problem}", shown(dst));
        return Err(because("path_syntax", input(message)));
    }
    let from = Place::new(src)?;
    let to = Place::new(dst)?;
    // Every page starts from the same text, so the pages of separate calls fit together.
    let moved = format!("moved {} -> {}", from.shown, to.shown);
    if page > 1 {
        let directory = already_moved(&from, &to, page)?;
        return references(&moved, &from, directory, deadline);
    }
    let checked = check(&from, &to, refs)?;
    transfer(&from, &to, &checked)?;
    if !refs {
        return Ok(Body::text(moved));
    }
    // From here on the move is done, whatever the search does.
    let directory = checked.kind.is_dir();
    Ok(
        references(&moved, &from, directory, deadline).unwrap_or_else(|error| {
            Body::text(format!(
                "{moved}\nthe move is done, but the search for references failed: {}",
                error.message
            ))
        }),
    )
}

// ---- paths ----

/// A path argument. `full` has every folder above the last name resolved (links, `..`), but
/// not the last name itself: a link is moved, not its target.
struct Place {
    given: PathBuf,
    shown: String,
    /// Written with a trailing separator, or `/.`.
    slash: bool,
    full: PathBuf,
    /// The deepest folder above the last name that exists.
    existing: PathBuf,
}

impl Place {
    fn new(path: &Path) -> Result<Self> {
        if path.as_os_str().is_empty() {
            return Err(usage("a path must not be empty"));
        }
        let text = path.as_os_str().to_string_lossy();
        let ends = |text: &str| text.ends_with(std::path::is_separator);
        let slash = ends(&text) || text.strip_suffix('.').is_some_and(ends);
        let given = path.components().as_path().to_path_buf();
        let (existing, full) = match (given.parent(), given.file_name()) {
            (Some(parent), Some(name)) => {
                let (existing, folder) = resolve_folder(parent)?;
                (existing, folder.join(name))
            }
            // `.`, `..` or a root.
            _ => {
                let (existing, full) = resolve_folder(&given)?;
                let parent = full.parent().unwrap_or(&full);
                if existing == full {
                    (parent.to_path_buf(), full)
                } else {
                    (existing, full)
                }
            }
        };
        Ok(Self {
            shown: shown(&given),
            given,
            slash,
            full,
            existing,
        })
    }
    fn name(&self) -> &OsStr {
        self.full.file_name().unwrap_or_default()
    }
    fn folder(&self) -> &Path {
        self.full.parent().unwrap_or(&self.full)
    }
    /// The entry itself (links not followed), or `None` when there is none.
    fn entry(&self) -> Result<Option<fs::Metadata>> {
        match fs::symlink_metadata(&self.full) {
            Ok(metadata) => Ok(Some(metadata)),
            Err(e) if is_missing(&e) => Ok(None),
            Err(e) => Err(io_error(&self.given, &e)),
        }
    }
}

/// `display` without the `\\?\` that resolved Windows paths start with.
fn shown(path: &Path) -> String {
    let text = display(path);
    match text.strip_prefix("//?/") {
        Some(rest) => rest
            .strip_prefix("UNC/")
            .map_or_else(|| rest.to_owned(), |share| format!("//{share}")),
        None => text,
    }
}

fn is_missing(error: &io::Error) -> bool {
    matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

/// The deepest existing folder of `path` and all of `path`, both resolved. A `..` after a
/// missing folder removes that folder's name, so the folder is never created.
pub(crate) fn resolve_folder(path: &Path) -> Result<(PathBuf, PathBuf)> {
    for known in path.ancestors() {
        let real = if known.as_os_str().is_empty() {
            Path::new(".")
        } else {
            known
        };
        let existing = match fs::canonicalize(real) {
            Ok(existing) => existing,
            Err(e) if is_missing(&e) => {
                if fs::symlink_metadata(real).is_ok() {
                    let message = format!("{}: the link is broken", shown(real));
                    return Err(because("io", input(message)));
                }
                continue;
            }
            Err(e) => return Err(io_error(real, &e)),
        };
        if !existing.is_dir() {
            let message = format!("{}: not a directory", shown(real));
            return Err(because("io", input(message)));
        }
        let mut full = existing.clone();
        let mut went_up = false;
        for part in path.strip_prefix(known).unwrap_or(path).components() {
            match part {
                Component::Normal(name) => full.push(name),
                Component::ParentDir => {
                    full.pop();
                    went_up = true;
                }
                _ => {}
            }
        }
        return if went_up {
            resolve_folder(&full)
        } else {
            Ok((existing, full))
        };
    }
    let message = format!("{}: not found", shown(path));
    Err(because("not_found", input(message)))
}

/// Why Windows would refuse or silently change this name. Resolved paths skip its own
/// check, so a name such as `nul` or `a.` would be created and then be hard to delete.
pub(crate) fn windows_name_problem(name: &str) -> Option<&'static str> {
    if name.contains(|c: char| c < ' ' || r#"<>:"|?*"#.contains(c)) {
        return Some("a name contains a character that Windows does not allow");
    }
    if name.ends_with(['.', ' ']) {
        return Some("a name ends with a dot or space, which Windows does not allow");
    }
    let base = name.split('.').next().unwrap_or_default();
    let base = base.trim_end().to_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&base.as_str())
        || ["COM", "LPT"].iter().any(|port| {
            base.strip_prefix(port).is_some_and(|rest| {
                let mut digits = rest.chars();
                matches!(
                    (digits.next(), digits.next()),
                    (Some('1'..='9' | '¹' | '²' | '³'), None)
                )
            })
        });
    device.then_some("a name is reserved for a Windows device")
}

/// One file or directory, links not followed: the same for every spelling of its path and
/// for all hard links to it.
#[cfg(unix)]
pub(crate) fn identity(path: &Path) -> io::Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    fs::symlink_metadata(path).map(|m| (m.dev(), m.ino()))
}

/// The same for an open file.
#[cfg(unix)]
pub(crate) fn identity_of(file: &fs::File) -> io::Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    file.metadata().map(|m| (m.dev(), m.ino()))
}

/// The identity of a directory that is not a link. It is also returned open, if the system
/// allows this user to read it.
#[cfg(unix)]
pub(crate) fn open_folder(path: &Path) -> io::Result<((u64, u64), Option<File>)> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let found = fs::symlink_metadata(path)?;
    if !found.is_dir() {
        return Err(ErrorKind::NotADirectory.into());
    }
    let id = (found.dev(), found.ino());
    let open = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)
        .ok()
        .filter(|open| identity_of(open).is_ok_and(|other| other == id));
    Ok((id, open))
}

/// As above.
#[cfg(windows)]
pub(crate) fn open_folder(path: &Path) -> io::Result<((u64, u64), Option<File>)> {
    let open = open_entry(path)?;
    if !open.metadata()?.is_dir() {
        return Err(ErrorKind::NotADirectory.into());
    }
    Ok((identity_of(&open)?, Some(open)))
}

/// The identity on Windows: volume serial number and file index.
#[cfg(windows)]
pub(crate) fn identity(path: &Path) -> io::Result<(u64, u64)> {
    identity_of(&open_entry(path)?)
}

/// Opens a file or directory itself; links are not followed.
#[cfg(windows)]
fn open_entry(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    };
    // No access rights are needed, so a file that another program has locked works too.
    fs::OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

/// The same for an open file.
#[cfg(windows)]
pub(crate) fn identity_of(file: &fs::File) -> io::Result<(u64, u64)> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };
    // SAFETY: the handle is live; the struct is an output buffer of plain integers, read
    // only after a successful call.
    unsafe {
        let mut info: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
        if GetFileInformationByHandle(file.as_raw_handle(), &mut info) == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok((
            u64::from(info.dwVolumeSerialNumber),
            (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
        ))
    }
}

fn same(a: &Path, b: &Path) -> bool {
    identity(a).is_ok_and(|a| identity(b).is_ok_and(|b| a == b))
}

/// How two paths that reach the same entry are related.
#[derive(Debug, PartialEq)]
enum Alias {
    /// Two spellings of one name.
    Same,
    /// `to` is how the entry would be spelled after a rename that only changes its case.
    Case,
    /// `to` is how the entry is spelled now, and `from` differs only in case.
    CaseDone,
    /// Two directory entries: hard links.
    Links,
}

/// `None` when the paths do not reach the same entry. The names really stored in the folder
/// decide: on a case-insensitive file system both spellings can be opened, as can Windows
/// short names.
fn alias(from: &Place, to: &Place) -> Option<Alias> {
    if !same(&from.full, &to.full) {
        return None;
    }
    if !same(from.folder(), to.folder()) {
        return Some(Alias::Links);
    }
    if from.name() == to.name() {
        return Some(Alias::Same);
    }
    let Ok(names) = names(from.folder()) else {
        return Some(Alias::Links);
    };
    let (a, b) = (stored(from, &names), stored(to, &names));
    if a.is_some() && b.is_some() && a != b {
        return Some(Alias::Links);
    }
    Some(if fold(from.name()) != fold(to.name()) {
        Alias::Same
    } else if b.as_deref() == Some(to.name()) {
        Alias::CaseDone
    } else {
        Alias::Case
    })
}

fn fold(name: &OsStr) -> String {
    name.to_string_lossy().to_lowercase()
}

/// The name under which its folder, which lists `names`, stores the existing entry `place`.
/// Hard links are separate entries of one file, so the file's identity alone cannot tell.
fn stored(place: &Place, names: &[OsString]) -> Option<OsString> {
    if names.iter().any(|name| name == place.name()) {
        return Some(place.name().to_owned());
    }
    found_name(place, names)
}

/// Windows finds the entry by its name in any letter case and by its short name.
#[cfg(windows)]
fn found_name(place: &Place, _: &[OsString]) -> Option<OsString> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::{
        Foundation::INVALID_HANDLE_VALUE,
        Storage::FileSystem::{FindClose, FindFirstFileW, WIN32_FIND_DATAW},
    };
    let path: Vec<u16> = place.full.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: the path ends in NUL and outlives the call; the struct is an output buffer of
    // plain integers, read only after a successful call, whose handle is closed here.
    unsafe {
        let mut data: WIN32_FIND_DATAW = std::mem::zeroed();
        let search = FindFirstFileW(path.as_ptr(), &mut data);
        if search == INVALID_HANDLE_VALUE {
            return None;
        }
        FindClose(search);
        let name = data.cFileName.split(|&unit| unit == 0).next()?;
        Some(OsString::from_wide(name))
    }
}

#[cfg(not(windows))]
fn found_name(place: &Place, names: &[OsString]) -> Option<OsString> {
    let wanted = fold(place.name());
    let found = names
        .iter()
        .find(|name| fold(name) == wanted && same(&place.folder().join(name), &place.full));
    found.cloned()
}

fn names(folder: &Path) -> io::Result<Vec<OsString>> {
    fs::read_dir(folder)?
        .map(|entry| entry.map(|e| e.file_name()))
        .collect()
}

// ---- checks ----

struct Checked {
    kind: fs::FileType,
    case_only: bool,
}

/// Everything that can be refused before anything changes.
fn check(from: &Place, to: &Place, refs: bool) -> Result<Checked> {
    let (a, b) = (&from.shown, &to.shown);
    if from.full.file_name().is_none() {
        let message = format!("refusing to move {a}: it is a file system root");
        return Err(because("refused", input(message)));
    }
    // `file:name` is a data stream of the file on Windows, not a directory entry.
    let stream = cfg!(windows) && from.name().to_string_lossy().contains(':');
    let Some(entry) = from.entry()?.filter(|_| !stream) else {
        return Err(because("not_found", input(format!("{a}: not found"))));
    };
    let kind = entry.file_type();
    if from.slash && !kind.is_dir() {
        let what = if kind.is_symlink() {
            "a link; drop the slash to move the link itself"
        } else {
            "not a directory; drop the slash"
        };
        return Err(usage(format!(
            "{a}/: a trailing slash means a directory, but {a} is {what}"
        )));
    }
    let id = identity(&from.full).map_err(|e| io_error(&from.given, &e))?;
    let is_source = |path: &Path| identity(path).is_ok_and(|other| other == id);
    // The current directory may be reached through a link: check that spelling too.
    let cwd = std::env::current_dir()?;
    let real = fs::canonicalize(&cwd)?;
    if cwd.ancestors().chain(real.ancestors()).any(is_source) {
        let message =
            format!("refusing to move {a}: it is the current directory or one of its parents");
        return Err(because("refused", input(message)));
    }
    if kind.is_dir() && to.existing.ancestors().any(is_source) {
        return Err(usage(format!(
            "cannot move {a} into itself: {b} is inside it"
        )));
    }
    let mut case_only = false;
    if let Some(target) = to.entry()? {
        match alias(from, to) {
            Some(Alias::Same | Alias::CaseDone) => {
                return Err(usage(format!("{a} and {b} are the same path")));
            }
            Some(Alias::Case) => case_only = true,
            Some(Alias::Links) | None => return Err(exists(to, from, target.is_dir())),
        }
    }
    if to.slash && !kind.is_dir() {
        return Err(usage(format!(
            "{b}/: a trailing slash means a directory, but {a} is not one; give the full path, such as {b}/{}",
            from.name().to_string_lossy()
        )));
    }
    if refs {
        // The search looks for the name as given, and a later page knows no other spelling.
        let names = names(from.folder()).unwrap_or_default();
        if !names.is_empty() && !names.iter().any(|name| name == from.name()) {
            let found = stored(from, &names).or_else(|| {
                let is_it = |name: &&OsString| same(&from.folder().join(name), &from.full);
                names.iter().find(is_it).cloned()
            });
            let found =
                found.map_or_else(String::new, |name| format!(" ({})", name.to_string_lossy()));
            return Err(usage(format!(
                "{a}: --refs needs the name exactly as it is stored{found}"
            )));
        }
    }
    Ok(Checked { kind, case_only })
}

fn exists(to: &Place, from: &Place, directory: bool) -> Error {
    let b = &to.shown;
    let hint = if directory {
        let name = from.name().to_string_lossy();
        format!(" or moves into a directory; give the full path, such as {b}/{name}")
    } else {
        String::new()
    };
    because(
        "refused",
        failed(format!("{b} already exists; mv never overwrites{hint}")),
    )
}

/// For `--page N` above 1, which must not move anything: SRC has to be gone and DST has to
/// exist. Returns whether DST is a directory.
fn already_moved(from: &Place, to: &Place, page: usize) -> Result<bool> {
    let only = format!("--page {page} only lists references after the move");
    let target = to.entry()?;
    // After a rename that only changed the case, SRC can still be opened by its old name.
    if from.entry()?.is_some() && alias(from, to) != Some(Alias::CaseDone) {
        return Err(usage(format!(
            "{only}, but {} still exists; leave out --page to move it",
            from.shown
        )));
    }
    let Some(target) = target else {
        let message = format!("{only}, but {} does not exist", to.shown);
        return Err(because("not_found", input(message)));
    };
    Ok(target.is_dir())
}

// ---- the move ----

fn transfer(from: &Place, to: &Place, checked: &Checked) -> Result<()> {
    let mut created = Vec::new();
    let result = create_folders(to, &mut created).and_then(|()| move_entry(from, to, checked));
    if result.is_err() {
        remove_empty(&created);
    }
    result
}

/// Creates the missing folders above DST and records those this call created.
fn create_folders(to: &Place, created: &mut Vec<PathBuf>) -> Result<()> {
    let missing: Vec<&Path> = to
        .folder()
        .ancestors()
        .take_while(|folder| *folder != to.existing)
        .collect();
    for folder in missing.into_iter().rev() {
        match fs::create_dir(folder) {
            Ok(()) => created.push(folder.to_path_buf()),
            // Another program was faster; it is not ours to remove.
            Err(e) if e.kind() == ErrorKind::AlreadyExists && folder.is_dir() => {}
            Err(e) => return Err(io_error(folder, &e)),
        }
    }
    Ok(())
}

/// Removes the given folders, deepest first; `remove_dir` fails on one that has content.
pub(crate) fn remove_empty(created: &[PathBuf]) {
    for folder in created.iter().rev() {
        let _ = fs::remove_dir(folder);
    }
}

fn move_entry(from: &Place, to: &Place, checked: &Checked) -> Result<()> {
    let (src, dst) = (&from.full, &to.full);
    let (a, b) = (&from.shown, &to.shown);
    let file = checked.kind.is_file();
    let mut result = rename_or_link(src, dst, file);
    if checked.case_only && matches!(&result, Err(e) if e.kind() == ErrorKind::AlreadyExists) {
        // The target name reaches the source itself. Both steps refuse to overwrite.
        result = rename_in_two_steps(src, dst, file);
    }
    let Err(error) = result else {
        return Ok(());
    };
    match error.kind() {
        ErrorKind::AlreadyExists | ErrorKind::DirectoryNotEmpty => {
            let directory = fs::symlink_metadata(dst).is_ok_and(|m| m.is_dir());
            Err(exists(to, from, directory))
        }
        ErrorKind::CrossesDevices if file => copy_and_delete(src, dst).map_err(|e| match e {
            CopyError::Exists => exists(to, from, false),
            CopyError::Nothing(e) => {
                because("io", failed(format!("cannot copy {a} to {b}: {e}; nothing was moved")))
            }
            CopyError::Both(e) => because(
                "io",
                failed(format!(
                    "copied {a} to {b}, but did not delete {a}: {e}; both copies exist"
                )),
            ),
        }),
        ErrorKind::CrossesDevices => Err(because(
            "refused",
            failed(format!(
                "refusing to move {a} to another drive or file system: only regular files can be moved there"
            )),
        )),
        ErrorKind::Unsupported => Err(because(
            "refused",
            failed(format!(
                "refusing to move {a}: this file system cannot rename without the risk of overwriting; nothing was moved"
            )),
        )),
        _ => Err(because(
            "io",
            failed(format!("cannot move {a} to {b}: {error}")),
        )),
    }
}

/// Renames `src` to `dst` in one step that fails when `dst` exists. A regular file on a
/// file system without such a rename gets a hard link instead, which also fails then.
fn rename_or_link(src: &Path, dst: &Path, file: bool) -> io::Result<()> {
    match rename_new(src, dst) {
        Err(e) if file && e.kind() == ErrorKind::Unsupported => link_and_remove(src, dst),
        result => result,
    }
}

fn link_and_remove(src: &Path, dst: &Path) -> io::Result<()> {
    fs::hard_link(src, dst).map_err(|e| match e.kind() {
        ErrorKind::AlreadyExists | ErrorKind::CrossesDevices => e,
        // File systems without hard links report this in several ways.
        _ => ErrorKind::Unsupported.into(),
    })?;
    fs::remove_file(src).map_err(|e| {
        io::Error::other(format!(
            "the new name was added, but the old one was not removed: {e}; both names exist"
        ))
    })
}

fn rename_in_two_steps(src: &Path, dst: &Path, file: bool) -> io::Result<()> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let name = format!(".bykit-mv-{}-{nanos}", std::process::id());
    let between = src.with_file_name(name);
    rename_or_link(src, &between, file)?;
    rename_or_link(&between, dst, file).map_err(|error| match rename_or_link(&between, src, file) {
        Ok(()) => error,
        Err(back) => io::Error::other(format!(
            "{error}; it could not be renamed back and is now {} ({back})",
            shown(&between)
        )),
    })
}

#[cfg(windows)]
fn rename_new(src: &Path, dst: &Path) -> io::Result<()> {
    move_windows(src, dst, false)
}

#[cfg(windows)]
pub(crate) fn move_windows(src: &Path, dst: &Path, replace: bool) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING};
    let wide = |path: &Path| -> Vec<u16> { path.as_os_str().encode_wide().chain([0]).collect() };
    let (src, dst) = (wide(src), wide(dst));
    let flags = if replace {
        MOVEFILE_REPLACE_EXISTING
    } else {
        0
    };
    // SAFETY: both strings end in NUL and outlive the call. Never copy across volumes.
    let done = unsafe { MoveFileExW(src.as_ptr(), dst.as_ptr(), flags) };
    if done == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
fn rename_new(src: &Path, dst: &Path) -> io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let src = CString::new(src.as_os_str().as_bytes())?;
    let dst = CString::new(dst.as_os_str().as_bytes())?;
    if exclusive_rename(&src, &dst) == 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    // The kernel (ENOSYS) or the file system (the others) does not have this rename.
    match error.raw_os_error() {
        Some(libc::ENOSYS | libc::EINVAL | libc::ENOTSUP) => Err(ErrorKind::Unsupported.into()),
        _ => Err(error),
    }
}

// The raw system call, because not every C library has a `renameat2` function.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn exclusive_rename(src: &std::ffi::CStr, dst: &std::ffi::CStr) -> libc::c_long {
    const RENAME_NOREPLACE: libc::c_uint = 1;
    // SAFETY: both strings end in NUL and outlive the call.
    unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD,
            src.as_ptr(),
            libc::AT_FDCWD,
            dst.as_ptr(),
            RENAME_NOREPLACE,
        )
    }
}

#[cfg(target_vendor = "apple")]
fn exclusive_rename(src: &std::ffi::CStr, dst: &std::ffi::CStr) -> libc::c_int {
    // SAFETY: both strings end in NUL and outlive the call.
    unsafe { libc::renamex_np(src.as_ptr(), dst.as_ptr(), libc::RENAME_EXCL) }
}

/// No such rename here: regular files are hard-linked, anything else is refused.
#[cfg(all(
    unix,
    not(any(target_os = "linux", target_os = "android", target_vendor = "apple"))
))]
fn rename_new(_: &Path, _: &Path) -> io::Result<()> {
    Err(ErrorKind::Unsupported.into())
}

/// How a move to another drive failed.
#[derive(Debug)]
enum CopyError {
    /// The target exists; nothing changed.
    Exists,
    /// Nothing changed.
    Nothing(io::Error),
    /// The copy is in place, but the source was not deleted.
    Both(io::Error),
}

/// Moves a regular file by copying it. The bytes are compared before the copy gets its
/// name, which never replaces anything, and the source is deleted last. The modification
/// time and permissions (without set-user-ID and similar bits) are kept where the target
/// file system takes them.
fn copy_and_delete(src: &Path, dst: &Path) -> std::result::Result<(), CopyError> {
    let id = identity(src).map_err(CopyError::Nothing)?;
    let mut source = File::open(src).map_err(CopyError::Nothing)?;
    let before = source.metadata().map_err(CopyError::Nothing)?;
    let mut copy = || -> io::Result<tempfile::NamedTempFile> {
        let mut temp = tempfile::Builder::new()
            .prefix(".bykit-mv-")
            .tempfile_in(dst.parent().unwrap_or(Path::new(".")))?;
        io::copy(&mut source, temp.as_file_mut())?;
        temp.as_file().sync_all()?;
        source.rewind()?;
        temp.as_file_mut().rewind()?;
        if !same_bytes(&mut source, temp.as_file_mut())? {
            return Err(io::Error::other("the copy does not match the source"));
        }
        Ok(temp)
    };
    let temp = copy().map_err(CopyError::Nothing)?;
    // Links instead of renaming where no exclusive rename exists; never replaces.
    let placed = temp
        .persist_noclobber(dst)
        .map_err(|e| match e.error.kind() {
            ErrorKind::AlreadyExists => CopyError::Exists,
            _ => CopyError::Nothing(e.error),
        })?;
    if let Ok(modified) = before.modified() {
        let _ = placed.set_times(fs::FileTimes::new().set_modified(modified));
    }
    let permissions = before.permissions();
    #[cfg(unix)]
    let permissions = {
        use std::os::unix::fs::PermissionsExt;
        fs::Permissions::from_mode(permissions.mode() & 0o777)
    };
    let _ = placed.set_permissions(permissions);
    drop((placed, source));
    let unchanged = fs::symlink_metadata(src).is_ok_and(|now| {
        now.is_file() && now.len() == before.len() && now.modified().ok() == before.modified().ok()
    }) && identity(src).is_ok_and(|now| now == id);
    if !unchanged {
        return Err(CopyError::Both(io::Error::other(
            "it changed while it was copied",
        )));
    }
    fs::remove_file(src).map_err(CopyError::Both)
}

fn same_bytes(a: &mut File, b: &mut File) -> io::Result<bool> {
    let (mut a, mut b) = (
        BufReader::with_capacity(1 << 16, a),
        BufReader::with_capacity(1 << 16, b),
    );
    loop {
        let (left, right) = (a.fill_buf()?, b.fill_buf()?);
        let count = left.len().min(right.len());
        if left[..count] != right[..count] {
            return Ok(false);
        }
        if count == 0 {
            return Ok(left.len() == right.len());
        }
        a.consume(count);
        b.consume(count);
    }
}

// ---- references ----

/// Lists the lines under the current directory that mention the old path.
fn references(
    moved: &str,
    from: &Place,
    directory: bool,
    deadline: Option<Duration>,
) -> Result<Body> {
    let name = from.name().to_string_lossy();
    let last = if directory {
        name.into_owned()
    } else {
        let stem = Path::new(from.name()).file_stem().unwrap_or_default();
        stem.to_string_lossy().into_owned()
    };
    let paths = old_paths(from);
    let pattern = pattern(&paths, &last, from.name(), directory);
    let mut body = search::find(
        &pattern,
        &[],
        &[],
        &[],
        false,
        false,
        false,
        false,
        search::LINE_CHARS,
        deadline,
    )?;
    let found = body.summary.as_deref().unwrap_or_default();
    let paths: Vec<String> = paths.iter().map(|path| path.join("/")).collect();
    let place = if directory { "with" } else { "ending in" };
    let mut text = format!(
        "{moved}\n{found} for {} or a quoted path {place} /{last} (text search of the current directory; it can miss or over-report references)",
        paths.join(" or ")
    );
    if !body.text.is_empty() {
        text.push('\n');
        text.push_str(&body.text);
    }
    body.text = text;
    // `find` would suggest narrowing the query, which `mv` cannot do. A note about broken
    // ignore rules can follow.
    let more = format!(
        "search stopped after {}s, there may be more references",
        deadline.unwrap_or_default().as_secs_f64()
    );
    body.partial = body
        .partial
        .map(|partial| partial.replacen(&search::stopped(deadline), &more, 1));
    Ok(body)
}

/// The old path below the current directory (for a path outside it, below the folder both
/// share), with links resolved, and also as it was given when that differs.
fn old_paths(from: &Place) -> Vec<Vec<String>> {
    let cwd = std::env::current_dir()
        .and_then(fs::canonicalize)
        .unwrap_or_default();
    let shared = from
        .full
        .components()
        .zip(cwd.components())
        .take_while(|(a, b)| a == b)
        .count();
    let names = |parts: &mut dyn Iterator<Item = Component>| -> Vec<String> {
        parts
            .filter_map(|part| match part {
                Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect()
    };
    let mut paths = vec![names(&mut from.full.components().skip(shared))];
    let plain = from
        .given
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    let given = names(&mut from.given.components());
    if plain && !given.is_empty() && given != paths[0] {
        paths.push(given);
    }
    paths
}

/// A regular expression for the old `paths` (with `/`, `\` or `\\` between the names), or
/// for `last` as the last part of a quoted path. After `last`, a file may have its own
/// extension or a JavaScript one (TypeScript imports `./a.ts` as `./a.js`), and a directory
/// may be followed by more names.
fn pattern(paths: &[Vec<String>], last: &str, name: &OsStr, directory: bool) -> String {
    let paths: Vec<String> = paths
        .iter()
        .map(|path| {
            let names: Vec<String> = path.iter().map(|name| regex::escape(name)).collect();
            names.join(r"[/\\]{1,2}")
        })
        .collect();
    let rest = if directory {
        r#"(?:[/\\][^"'`\n]*)?"#.to_owned()
    } else {
        let own = Path::new(name).extension().map_or_else(String::new, |e| {
            format!("{}|", regex::escape(&e.to_string_lossy()))
        });
        format!(r"(?:\.(?:{own}[cm]?jsx?))?")
    };
    format!(
        r#"\b{{start-half}}(?:{})\b{{end-half}}|["'`][^"'`\n]*[/\\]{}{rest}["'`]"#,
        paths.join("|"),
        regex::escape(last)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;
    use tempfile::tempdir;

    type Rename = fn(&Path, &Path) -> io::Result<()>;

    /// Every way a regular file can get its new name.
    fn renames() -> Vec<(&'static str, Rename)> {
        vec![
            ("rename", |a, b| rename_or_link(a, b, true)),
            ("link", link_and_remove),
            ("two steps", |a, b| rename_in_two_steps(a, b, true)),
            ("copy", |a, b| {
                copy_and_delete(a, b).map_err(|e| match e {
                    CopyError::Exists => ErrorKind::AlreadyExists.into(),
                    CopyError::Nothing(e) | CopyError::Both(e) => e,
                })
            }),
        ]
    }

    /// Checks which names `folder` holds, again for up to 2 s while they differ: antivirus
    /// software may add its own file for a moment after a rename. A file that stays fails.
    #[track_caller]
    fn check_names(folder: &Path, expected: &[&str], context: &str) {
        let start = std::time::Instant::now();
        loop {
            let mut found = names(folder).unwrap_or_default();
            found.sort();
            if found == expected {
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(2),
                "{context}: found {found:?}, expected {expected:?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    #[should_panic(expected = "test: found [\"a\", \"left\"], expected [\"a\"]")]
    fn a_file_that_stays_fails_the_check() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("a"), "").unwrap();
        fs::write(dir.path().join("left"), "").unwrap();
        check_names(dir.path(), &["a"], "test");
    }

    #[test]
    fn a_file_that_goes_away_passes_the_check() {
        let dir = tempdir().unwrap();
        let passing = dir.path().join("A.tmp");
        fs::write(dir.path().join("a"), "").unwrap();
        fs::write(&passing, "").unwrap();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(100));
                fs::remove_file(&passing).unwrap();
            });
            check_names(dir.path(), &["a"], "test");
        });
    }

    // These call the last step directly, as if DST had appeared after all checks.
    #[test]
    fn no_way_of_moving_a_file_replaces_anything() {
        for (how, rename) in renames() {
            let dir = tempdir().unwrap();
            let path = |name: &str| dir.path().join(name);
            fs::write(path("a"), "source").unwrap();
            fs::write(path("file"), "target").unwrap();
            fs::create_dir(path("empty")).unwrap();
            for target in ["file", "empty"] {
                assert!(rename(&path("a"), &path(target)).is_err(), "{how} {target}");
            }
            assert_eq!(fs::read(path("a")).unwrap(), b"source", "{how}");
            assert_eq!(fs::read(path("file")).unwrap(), b"target", "{how}");
            assert!(path("empty").is_dir(), "{how}");
            check_names(dir.path(), &["a", "empty", "file"], how);
            rename(&path("a"), &path("b")).unwrap();
            assert_eq!(fs::read(path("b")).unwrap(), b"source", "{how}");
            check_names(dir.path(), &["b", "empty", "file"], how);
        }
    }

    #[test]
    fn renaming_a_directory_replaces_nothing() {
        let dir = tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        fs::create_dir(path("a")).unwrap();
        fs::write(path("a/inner"), "x").unwrap();
        // A plain rename may replace an empty directory on Unix.
        fs::create_dir(path("empty")).unwrap();
        fs::write(path("file"), "target").unwrap();
        for target in ["empty", "file"] {
            assert!(rename_or_link(&path("a"), &path(target), false).is_err());
        }
        assert_eq!(fs::read(path("a/inner")).unwrap(), b"x");
        assert_eq!(fs::read(path("file")).unwrap(), b"target");
        check_names(&path("empty"), &[], "empty");
        rename_or_link(&path("a"), &path("b"), false).unwrap();
        assert_eq!(fs::read(path("b/inner")).unwrap(), b"x");
    }

    #[test]
    fn two_moves_to_one_name_never_lose_a_file() {
        for (how, rename) in renames() {
            let dir = tempdir().unwrap();
            for round in 0..30 {
                let target = dir.path().join(format!("target-{round}"));
                let barrier = Barrier::new(2);
                let attempt = |name: &str| {
                    let source = dir.path().join(format!("{name}-{round}"));
                    fs::write(&source, name).unwrap();
                    barrier.wait();
                    let moved = rename(&source, &target).is_ok();
                    assert_eq!(source.exists(), !moved, "{how} {name} {round}");
                    moved
                };
                let (a, b) = std::thread::scope(|scope| {
                    let a = scope.spawn(|| attempt("a"));
                    let b = scope.spawn(|| attempt("b"));
                    (a.join().unwrap(), b.join().unwrap())
                });
                assert!(a != b, "{how} {round}: {a} {b}");
                let winner = fs::read_to_string(&target).unwrap();
                assert_eq!(winner, if a { "a" } else { "b" }, "{how} {round}");
            }
        }
    }

    #[test]
    fn a_copy_keeps_bytes_time_and_permissions() {
        for size in [0, 1, (1 << 16) + 7, 300_000] {
            let dir = tempdir().unwrap();
            let (src, dst) = (dir.path().join("a.bin"), dir.path().join("b.bin"));
            let bytes: Vec<u8> = (0..size).map(|n: u32| (n % 251) as u8).collect();
            fs::write(&src, &bytes).unwrap();
            let time = std::time::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
            let file = fs::OpenOptions::new().write(true).open(&src).unwrap();
            file.set_modified(time).unwrap();
            drop(file);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&src, fs::Permissions::from_mode(0o4751)).unwrap();
            }
            copy_and_delete(&src, &dst).unwrap();
            assert_eq!(fs::read(&dst).unwrap(), bytes);
            let metadata = fs::metadata(&dst).unwrap();
            assert_eq!(metadata.modified().unwrap(), time);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(metadata.permissions().mode() & 0o7777, 0o751);
            }
            check_names(dir.path(), &["b.bin"], "copy");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_copy_keeps_the_read_only_attribute_and_still_deletes_the_source() {
        let dir = tempdir().unwrap();
        let (src, dst) = (dir.path().join("a"), dir.path().join("b"));
        fs::write(&src, "x").unwrap();
        let mut permissions = fs::metadata(&src).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&src, permissions).unwrap();
        copy_and_delete(&src, &dst).unwrap();
        check_names(dir.path(), &["b"], "read-only");
        let mut permissions = fs::metadata(&dst).unwrap().permissions();
        assert!(permissions.readonly());
        // So that the temp folder can be removed.
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        fs::set_permissions(&dst, permissions).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_source_that_cannot_be_deleted_leaves_both_copies() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempdir().unwrap();
        let (src, dst) = (dir.path().join("a"), dir.path().join("b"));
        fs::write(&src, "x").unwrap();
        // Others may read the file but not delete it.
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&src)
            .unwrap();
        let error = copy_and_delete(&src, &dst).unwrap_err();
        assert!(matches!(error, CopyError::Both(_)), "{error:?}");
        assert_eq!(fs::read(&src).unwrap(), b"x");
        assert_eq!(fs::read(&dst).unwrap(), b"x");
        drop(held);
    }

    #[cfg(unix)]
    #[test]
    fn a_source_that_cannot_be_deleted_leaves_both_copies() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempdir().unwrap();
        let locked = dir.path().join("locked");
        fs::create_dir(&locked).unwrap();
        let (src, dst) = (locked.join("a"), dir.path().join("b"));
        fs::write(&src, "x").unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
        let result = copy_and_delete(&src, &dst);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        // Root ignores the folder's permissions.
        // SAFETY: plain system call without arguments.
        if unsafe { libc::geteuid() } == 0 {
            eprintln!("note: running as root, so the delete cannot fail");
            return;
        }
        assert!(matches!(result, Err(CopyError::Both(_))), "{result:?}");
        assert_eq!(fs::read(&src).unwrap(), b"x");
        assert_eq!(fs::read(&dst).unwrap(), b"x");
    }

    #[test]
    fn different_content_is_noticed() {
        let dir = tempdir().unwrap();
        let check = |a: &[u8], b: &[u8]| {
            let (left, right) = (dir.path().join("a"), dir.path().join("b"));
            fs::write(&left, a).unwrap();
            fs::write(&right, b).unwrap();
            same_bytes(
                &mut File::open(left).unwrap(),
                &mut File::open(right).unwrap(),
            )
            .unwrap()
        };
        let long = vec![7; 200_000];
        let mut changed = long.clone();
        changed[199_999] = 8;
        assert!(check(b"", b"") && check(&long, &long));
        assert!(!check(&long, &changed));
        assert!(!check(&long, &long[..199_999]) && !check(&long[..1 << 16], &long));
        assert!(!check(b"", b"x"));
    }

    #[test]
    fn only_empty_folders_are_removed() {
        let dir = tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        let created = [path("a"), path("a/b"), path("a/b/c")];
        fs::create_dir_all(path("a/b/c")).unwrap();
        fs::write(path("a/other"), "x").unwrap();
        remove_empty(&created);
        check_names(&path("a"), &["other"], "not empty");
    }

    #[test]
    fn a_dotdot_after_a_missing_folder_is_resolved_by_name() {
        let dir = tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        fs::create_dir(root.join("real")).unwrap();
        let resolve = |path: &str| resolve_folder(&dir.path().join(path)).unwrap();
        let real = root.join("real");
        assert_eq!(resolve("real"), (real.clone(), real.clone()));
        assert_eq!(
            resolve("none/x/../../real/y"),
            (real.clone(), real.join("y"))
        );
        assert_eq!(resolve("none/.."), (root.clone(), root.clone()));
        assert_eq!(resolve("a/b"), (root.clone(), root.join("a/b")));
        fs::write(root.join("file"), "").unwrap();
        let error = resolve_folder(&dir.path().join("file/x")).unwrap_err();
        assert!(error.message.ends_with("file: not a directory"));
    }

    #[test]
    fn names_that_windows_would_change_or_refuse() {
        for name in [
            "a:b", "a?", "*", "a\"b", "a|b", "<", "a\u{1}", "a.", "a ", "nul", "NUL.txt", "Con",
            "com1", "LPT9.log", "COM¹", "aux .txt", "conin$",
        ] {
            assert!(windows_name_problem(name).is_some(), "{name:?}");
        }
        for name in [
            "a.txt",
            ".env",
            "null",
            "com",
            "com0",
            "com10",
            "console.ts",
            "ö ü",
            "a'b",
            "[id]",
            "xnul",
        ] {
            assert!(windows_name_problem(name).is_none(), "{name:?}");
        }
    }

    #[test]
    fn the_pattern_finds_paths_and_imports() {
        let matches = |path: &[&str], last: &str, directory: bool, text: &str| {
            let names: Vec<String> = path.iter().map(|name| (*name).to_owned()).collect();
            let name = OsStr::new(path[path.len() - 1]);
            regex::Regex::new(&pattern(&[names], last, name, directory))
                .unwrap()
                .is_match(text)
        };
        let file = |text: &str| matches(&["src", "old.ts"], "old", false, text);
        for text in [
            "see src/old.ts",
            r"src\old.ts",
            r#""src\\old.ts""#,
            "lib/src/old.ts:3",
            "import x from './old'",
            "import(`../a/old`)",
            r#"require("./old.js")"#,
            r#"import "@/x/old.ts""#,
            r#"import "@/x/old.mjs""#,
            r"'..\old'",
        ] {
            assert!(file(text), "{text}");
        }
        for text in [
            "src/older.ts",
            "src/old_ts",
            "xsrc/old.ts",
            "src/old.tsx",
            "src/oldxts",
            "'old'",
            "from './older'",
            "from './bold'",
            "from './old/x'",
            "a /old b",
            "'./old",
        ] {
            assert!(!file(text), "{text}");
        }
        let folder = |text: &str| matches(&["src", "v1.old"], "v1.old", true, text);
        for text in [
            "src/v1.old/x.ts",
            "'./v1.old'",
            "'../v1.old/x'",
            "`/v1.old/`",
        ] {
            assert!(folder(text), "{text}");
        }
        for text in ["'./v1xold'", "'./v1.older'", "src/v1.older", "'./v1'"] {
            assert!(!folder(text), "{text}");
        }
        // Names with special characters or without a letter at either end.
        let dots = |text: &str| matches(&["a+b", ".env"], ".env", false, text);
        assert!(dots("a+b/.env") && dots("'x/.env'") && !dots("aab/.env"));
        assert!(matches(&["app", "[id]"], "[id]", true, "see app/[id]/page"));
    }
}
