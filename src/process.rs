use crate::{
    failed,
    files::formatter_program,
    input,
    runners::{strip_ansi, strip_ansi_into},
    stats::{RunOutput, SummaryKind},
    Error, Result,
};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    rc::Rc,
    time::{Duration, Instant},
};

/// Turn off core dumps for the process that calls this, and for its children. For a
/// browser's `pre_exec`: a core holds page content, and while it is written the sockets of
/// a crashed page stay open, so the browser does not know about the crash. Only the soft
/// limit changes, and a failure changes nothing. Both calls are plain system calls.
#[cfg(unix)]
pub(crate) fn no_core_dumps() {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: both calls get a valid pointer to `limit`, which outlives them.
    unsafe {
        if libc::getrlimit(libc::RLIMIT_CORE, &mut limit) == 0 {
            limit.rlim_cur = 0;
            libc::setrlimit(libc::RLIMIT_CORE, &limit);
        }
    }
}

pub struct Captured {
    pub text: String,
    /// The exit code: 0, or one that the caller allowed (see `git_exit`).
    pub code: i32,
    invalid_utf8: Option<Vec<u8>>,
}

impl Captured {
    pub fn into_bytes(self) -> Vec<u8> {
        self.invalid_utf8.unwrap_or_else(|| self.text.into_bytes())
    }
}

/// The child's exit status, bykit's deadline result, or the signal that interrupted bykit.
#[derive(Clone, Copy)]
pub struct Exit {
    pub code: i32,
    pub timed_out: bool,
    signal: Option<i32>,
    /// Unix: the signal that bykit itself got while the command ran. `code` is 128 + it.
    interrupted: Option<i32>,
    stopped_tree: bool,
}

/// Unix: the seconds a command gets to end after bykit passed a signal on to it, when
/// `--grace` gives no other number.
#[cfg(unix)]
const INTERRUPT_GRACE: u64 = 2;

// Redirect to disk: large output cannot fill a pipe or consume unbounded RAM while running.
// On Windows the command shares bykit's console, as it would share a shell's: a hidden
// console of its own makes Windows start conhost.exe, which cost every `run` about 15 ms.
fn capture(
    args: &[String],
    timeout: u64,
    grace: Option<u64>,
    log: &fs::File,
    started: &mut bool,
) -> Result<Exit> {
    let streams = Streams {
        stdout: log,
        stderr: log,
        stdin: None,
    };
    capture_streams(args, timeout, streams, &[], false, Some((started, grace)))
}

/// Stops child processes from inheriting bykit's own stdin, stdout and stderr. Call it
/// before every start of a child that bykit does not stop itself.
///
/// A Windows child inherits every inheritable handle, also those it does not use. A process
/// it leaves running would then keep bykit's output open, and whoever reads that output
/// would wait for that process. Children still get the streams bykit sets for them, even
/// `Stdio::inherit()`, because `Command` hands them inheritable copies and starts one child
/// at a time while those exist. The flags are only ever cleared, so the order in which
/// several threads call this does not matter: each clears them before its own child starts.
/// Other handles are left alone: some shells pass bykit their own output that way, so a
/// program that reads a shell's output can still wait.
pub fn keep_own_handles() {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::{SetHandleInformation, HANDLE_FLAG_INHERIT};
        for handle in [
            std::io::stdin().as_raw_handle(),
            std::io::stdout().as_raw_handle(),
            std::io::stderr().as_raw_handle(),
        ] {
            // SAFETY: plain system call on this process's standard handles; it fails
            // without any effect on a missing one.
            unsafe {
                SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0);
            }
        }
    }
}

/// The files a command writes its output to, and the one it reads as its input (without one,
/// its input is empty).
struct Streams<'a> {
    stdout: &'a std::fs::File,
    stderr: &'a std::fs::File,
    stdin: Option<&'a std::fs::File>,
}

/// Git and user commands can share bykit's console when it has one on Windows.
#[cfg_attr(not(windows), allow(unused_variables))]
fn capture_streams(
    args: &[String],
    timeout: u64,
    streams: Streams,
    variables: &[(&str, &str)],
    git_query: bool,
    run: Option<(&mut bool, Option<u64>)>,
) -> Result<Exit> {
    let program = args
        .first()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| input("empty command"))?;
    if timeout == 0 {
        return Err(input("timeout must be positive seconds"));
    }
    let executable = formatter_program(program);
    #[cfg(windows)]
    let mut command = if git_query && program == "git" {
        git_windows::direct(&executable).unwrap_or_else(|| Command::new(&executable))
    } else {
        Command::new(&executable)
    };
    #[cfg(not(windows))]
    let mut command = Command::new(executable);
    command
        .args(&args[1..])
        .envs(variables.iter().copied())
        .stdin(match streams.stdin {
            Some(file) => Stdio::from(file.try_clone()?),
            None => Stdio::null(),
        })
        .stdout(streams.stdout.try_clone()?)
        .stderr(streams.stderr.try_clone()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Without a console to share, Windows would open a visible window, so the flag
        // (CREATE_NO_WINDOW) stays.
        if !((git_query || run.is_some()) && has_console()) {
            command.creation_flags(0x08000000);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    keep_own_handles();
    #[cfg(windows)]
    let is_run = run.is_some();
    #[cfg(windows)]
    let job = run.as_ref().and_then(|_| RunJob::guarded());
    // The command leads its own process group, so a Ctrl-C or a signal to bykit does not
    // reach it. From here on such a signal does not end bykit: the loop below stops the group.
    let _watch = crate::signals::Watch::start();
    #[cfg(unix)]
    let reports = run.is_some();
    let mut child = command
        .spawn()
        .map_err(|e| failed(format!("{program}: {e}")))?;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let completion = git_query.then(|| git_completion::watch(&child)).flatten();
    #[cfg(windows)]
    let job = job.filter(|job| job.assign(&child));
    #[cfg_attr(windows, allow(unused_variables))]
    let grace = run.and_then(|(started, grace)| {
        *started = true;
        grace
    });
    let start = Instant::now();
    loop {
        // Looked at before the command's own end: a signal also stops what the command
        // left running.
        let interrupted = crate::signals::received();
        if interrupted.is_none() {
            if let Some(status) = child.try_wait()? {
                #[cfg(windows)]
                if let Some(job) = &job {
                    job.release();
                }
                #[cfg(unix)]
                let signal = std::os::unix::process::ExitStatusExt::signal(&status);
                #[cfg(not(unix))]
                let signal = None;
                return Ok(Exit {
                    code: signal.map_or_else(|| status.code().unwrap_or(1), |n| 128 + n),
                    timed_out: false,
                    signal,
                    interrupted: None,
                    stopped_tree: false,
                });
            }
        }
        let remaining = Duration::from_secs(timeout).saturating_sub(start.elapsed());
        if interrupted.is_some() || remaining.is_zero() {
            #[cfg(windows)]
            let stopped_tree = if let Some(job) = job.filter(|job| job.terminate()) {
                job.wait_empty()
            } else {
                let stopped = crate::port::kill_own(child.id());
                stopped && !is_run
            };
            // The group gets the signal that bykit got, so the command sees what it would
            // have seen without a group of its own: a Ctrl-C stays a Ctrl-C.
            #[cfg(unix)]
            let stopped_tree = match interrupted {
                Some(signal) => {
                    let seconds = grace.unwrap_or(INTERRUPT_GRACE);
                    stop_unix_group(&mut child, Some((signal, seconds)), true)
                }
                None => stop_unix_group(&mut child, grace.map(|s| (libc::SIGTERM, s)), false),
            };
            if !stopped_tree {
                let _ = child.kill();
            }
            let reaped = wait_briefly(&mut child, Duration::from_secs(1)).is_some();
            #[cfg(unix)]
            let stopped_tree = stopped_tree || (reaped && unix_group_is_gone(child.id()));
            let stopped_tree = stopped_tree && reaped;
            // A signal can also come while the group has its time after a deadline.
            if let Some(signal) = interrupted.or_else(crate::signals::received) {
                // `run` and `check` print what there is and exit with 128 + signal. A helper
                // has nothing to print: bykit ends by the signal when the watch is dropped.
                #[cfg(unix)]
                if reports {
                    crate::signals::reported();
                }
                return Ok(Exit {
                    code: 128 + signal,
                    timed_out: false,
                    signal: None,
                    interrupted: Some(signal),
                    stopped_tree,
                });
            }
            return Ok(Exit {
                code: 124,
                timed_out: true,
                signal: None,
                interrupted: None,
                stopped_tree,
            });
        }
        #[cfg(windows)]
        wait_for_child(&child, remaining);
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        if let Some(fd) = &completion {
            if git_completion::wait(fd, remaining) {
                continue;
            }
        }
        // Most commands end within a second: polling more often then finds their end sooner.
        #[cfg(not(windows))]
        std::thread::sleep(if start.elapsed() < Duration::from_secs(1) {
            Duration::from_millis(1)
        } else {
            Duration::from_millis(5)
        });
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod git_completion;

#[cfg(windows)]
mod git_windows;

#[cfg(windows)]
fn wait_for_child(child: &std::process::Child, remaining: Duration) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::WAIT_FAILED;
    use windows_sys::Win32::System::Threading::WaitForSingleObject;

    // A child signals its process handle on exit. Keep all waits finite:
    // DWORD::MAX means INFINITE, including for very large user timeouts.
    let milliseconds = remaining
        .as_nanos()
        .div_ceil(1_000_000)
        .min(u128::from(u32::MAX - 1)) as u32;
    // SAFETY: Child owns a valid process handle for the duration of the wait.
    if unsafe { WaitForSingleObject(child.as_raw_handle(), milliseconds) } == WAIT_FAILED {
        // A wait failure alone must not abandon a running child. Let
        // try_wait observe its status or report its own error on the next poll.
        std::thread::sleep(remaining.min(Duration::from_millis(5)));
    }
}

#[cfg(windows)]
pub(crate) struct RunJob(std::os::windows::io::OwnedHandle);

#[cfg(windows)]
impl RunJob {
    pub(crate) fn new() -> Option<Self> {
        use std::os::windows::io::{FromRawHandle, OwnedHandle};
        use windows_sys::Win32::System::JobObjects::CreateJobObjectW;
        // SAFETY: null arguments create an unnamed, non-inheritable job.
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        // SAFETY: a non-null result is a new handle owned by this process.
        (!handle.is_null()).then(|| Self(unsafe { OwnedHandle::from_raw_handle(handle) }))
    }

    pub(crate) fn guarded() -> Option<Self> {
        use windows_sys::Win32::System::JobObjects::{
            JOB_OBJECT_LIMIT_BREAKAWAY_OK, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };

        let job = Self::new()?;
        // If Windows rejects these limits, keep the job for explicit timeout cleanup.
        job.set_limits(JOB_OBJECT_LIMIT_BREAKAWAY_OK | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE);
        Some(job)
    }

    pub(crate) fn release(&self) -> bool {
        use windows_sys::Win32::System::JobObjects::JOB_OBJECT_LIMIT_BREAKAWAY_OK;

        // Leave background descendants alive after the root exits.
        self.set_limits(JOB_OBJECT_LIMIT_BREAKAWAY_OK)
    }

    fn set_limits(&self, flags: u32) -> bool {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::{
            JobObjectExtendedLimitInformation, SetInformationJobObject,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        };

        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = flags;
        // SAFETY: The handle is valid and the buffer matches the information class.
        unsafe {
            SetInformationJobObject(
                self.0.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                std::ptr::from_ref(&limits).cast(),
                std::mem::size_of_val(&limits) as u32,
            ) != 0
        }
    }

    pub(crate) fn assign(&self, child: &std::process::Child) -> bool {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
        // Stable Command exposes the process handle only after spawn. Preserve
        // any inherited job and try nesting this job inside it.
        // SAFETY: both handles are valid for the duration of the call.
        unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), child.as_raw_handle()) != 0 }
    }

    pub(crate) fn terminate(&self) -> bool {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::TerminateJobObject;
        // SAFETY: the job handle stays open during the call.
        unsafe { TerminateJobObject(self.0.as_raw_handle(), 124) != 0 }
    }

    pub(crate) fn wait_empty(&self) -> bool {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::{
            JobObjectBasicAccountingInformation, QueryInformationJobObject,
            JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
        };
        let start = Instant::now();
        loop {
            let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
            // SAFETY: the writable buffer matches the information class.
            let queried = unsafe {
                QueryInformationJobObject(
                    self.0.as_raw_handle(),
                    JobObjectBasicAccountingInformation,
                    std::ptr::from_mut(&mut info).cast(),
                    std::mem::size_of_val(&info) as u32,
                    std::ptr::null_mut(),
                )
            };
            if queried == 0 {
                return false;
            }
            if info.ActiveProcesses == 0 {
                return true;
            }
            if start.elapsed() >= Duration::from_secs(1) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn wait_briefly(
    child: &mut std::process::Child,
    limit: Duration,
) -> Option<std::process::ExitStatus> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(5)),
            other => return other.ok().flatten(),
        }
    }
}

/// Stops the process group that `child` leads: SIGKILL, after `first` if given, which is a
/// signal to send before it and the seconds that the group then gets.
///
/// At a deadline (`interrupted` is false) the group always gets all of that time, unless a
/// signal to bykit comes. After a signal to bykit, bykit must end soon: the time is over
/// when the command itself has exited, or when a second signal comes. What is left of the
/// group then did not end by the signal, such as a background job of a shell, which ignores
/// SIGINT.
#[cfg(unix)]
fn stop_unix_group(
    child: &mut std::process::Child,
    first: Option<(i32, u64)>,
    interrupted: bool,
) -> bool {
    let group = -(child.id() as i32);
    if let Some((signal, seconds)) = first {
        // Keep the leader unreaped until escalation so its process group ID
        // cannot be reused while descendants are given time to exit.
        if unsafe { libc::kill(group, signal) } == 0 {
            let end = Instant::now() + Duration::from_secs(seconds);
            while Instant::now() < end {
                let over = if interrupted {
                    crate::signals::repeated() || exited_unreaped(child)
                } else {
                    crate::signals::received().is_some()
                };
                if over {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
    unsafe { libc::kill(group, libc::SIGKILL) == 0 }
}

/// Whether `child` has exited, without giving up its pid (`try_wait` does).
#[cfg(unix)]
pub(crate) fn exited_unreaped(child: &std::process::Child) -> bool {
    // SAFETY: `info` is a plain output buffer; WNOWAIT leaves the child waitable.
    unsafe {
        let mut info: libc::siginfo_t = std::mem::zeroed();
        let flags = libc::WEXITED | libc::WNOHANG | libc::WNOWAIT;
        libc::waitid(libc::P_PID, child.id() as libc::id_t, &mut info, flags) == 0
            && info.si_signo == libc::SIGCHLD
    }
}

/// macOS can refuse to signal a group that only holds processes that have ended and that
/// nobody has waited for yet. Once the leader is reaped, such a group no longer exists, but
/// not at once when the leader had children: they stay in the group until launchd, their new
/// parent, has waited for them, which takes it a moment (longer on a busy machine). So this
/// looks for up to a second. It only checks: signal 0 is never delivered.
#[cfg(unix)]
fn unix_group_is_gone(pid: u32) -> bool {
    let end = Instant::now() + Duration::from_secs(1);
    loop {
        // SAFETY: kill takes no pointers.
        let result = unsafe { libc::kill(-(pid as i32), 0) };
        if result != 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH) {
            return true;
        }
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Whether this process has a console, visible or hidden. Git for Windows checks the same way
/// before it starts its own child processes.
#[cfg(windows)]
fn has_console() -> bool {
    fs::OpenOptions::new().write(true).open("CONOUT$").is_ok()
}

/// Set for git, which may need credentials to fetch an object that a partial clone lacks.
/// git then does not ask in the terminal, and Git Credential Manager opens no window; saved
/// credentials still work. Nothing here changes the user's ssh setup or askpass program.
const NO_PROMPTS: [(&str, &str); 2] = [("GIT_TERMINAL_PROMPT", "0"), ("GCM_INTERACTIVE", "never")];

// git shares bykit's console: a hidden console of its own makes Windows start conhost.exe,
// which costs `diff` about 15-20 ms.
pub fn git(args: &[String]) -> Result<Captured> {
    git_exit(args, &[])
}

/// Like `git`, but an exit code in `accept` is not an error: it comes back in `Captured::code`
/// with the standard output. For commands such as `git merge-base`, where 1 is an answer and
/// every other failure is an error.
pub fn git_exit(args: &[String], accept: &[i32]) -> Result<Captured> {
    output_with(&git_command(args)?, 30, true, accept, None)
}

/// Like `git`, with `input` as the standard input instead of nothing: for the `--batch` modes
/// of `git cat-file`, which read object names there. The input is written to a temporary
/// file first, so neither side can block on a full pipe.
pub(crate) fn git_with_input(args: &[String], input: &[u8]) -> Result<Captured> {
    use std::io::Write;
    let mut stdin = tempfile::tempfile()?;
    stdin.write_all(input)?;
    stdin.seek(SeekFrom::Start(0))?;
    output_with(&git_command(args)?, 30, true, &[], Some(&stdin))
}

/// The command line that runs git with `args`, with the settings every read-only query uses.
fn git_command(args: &[String]) -> Result<Vec<String>> {
    // An explicit executable always bypasses automatic launcher selection.
    let mut program = String::from("git");
    if let Some(path) = std::env::var_os("BYKIT_GIT").filter(|path| !path.is_empty()) {
        let path = Path::new(&path);
        if !path.is_absolute() {
            return Err(input("BYKIT_GIT must be an absolute path to Git"));
        }
        #[cfg(windows)]
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        {
            return Err(input("BYKIT_GIT must point to a Git .exe"));
        }
        program = path
            .to_str()
            .ok_or_else(|| input("BYKIT_GIT must be valid Unicode"))?
            .into();
    }
    let mut command = vec![
        program,
        "--no-pager".into(),
        "-c".into(),
        "core.quotepath=false".into(),
        // Read-only queries must not invoke a repository's fsmonitor hook.
        "-c".into(),
        "core.fsmonitor=false".into(),
    ];
    command.extend_from_slice(args);
    Ok(command)
}

/// Run a helper program to completion (killed after `timeout` seconds) and return its
/// stdout, decoded lossily; a non-zero exit is an error carrying stderr.
pub fn output(command: &[String], timeout: u64) -> Result<Captured> {
    output_with(command, timeout, false, &[], None)
}

fn output_with(
    command: &[String],
    timeout: u64,
    git: bool,
    accept: &[i32],
    stdin: Option<&std::fs::File>,
) -> Result<Captured> {
    let mut log = tempfile::tempfile()?;
    let mut errors = tempfile::tempfile()?;
    let exit = capture_streams(
        command,
        timeout,
        Streams {
            stdout: &log,
            stderr: &errors,
            stdin,
        },
        if git { &NO_PROMPTS } else { &[] },
        git,
        None,
    )?;
    // Only seen when helpers run on several threads: the last of them to return ends bykit.
    #[cfg(unix)]
    if let Some(signal) = exit.interrupted {
        return Err(crate::signals::error(signal));
    }
    let code = exit.code;
    log.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::new();
    log.read_to_end(&mut bytes)?;
    if code != 0 && !accept.contains(&code) {
        errors.seek(SeekFrom::Start(0))?;
        let mut bytes = Vec::new();
        errors.read_to_end(&mut bytes)?;
        // Keep Git diagnostics stable for history and stats with a custom path.
        let program = if git {
            "git"
        } else {
            command.first().map_or("", String::as_str)
        };
        return Err(failed(format!(
            "{program} exit {code}: {}",
            String::from_utf8_lossy(&bytes)
        )));
    }
    let (text, invalid_utf8) = match String::from_utf8(bytes) {
        Ok(text) => (text, None),
        Err(error) => {
            let bytes = error.into_bytes();
            (String::from_utf8_lossy(&bytes).into_owned(), Some(bytes))
        }
    };
    Ok(Captured {
        text,
        code,
        invalid_utf8,
    })
}

/// The directory `name` for files that bykit keeps. It may not exist yet.
#[cfg(windows)]
pub(crate) fn state_directory(name: &str) -> Result<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    Ok(base.join("bykit").join(name))
}

/// The directory `name` for files that bykit keeps. The one in `XDG_STATE_HOME` may not exist
/// yet, and bykit does not check it. Otherwise no other user can get into the directory or
/// replace it: it is below HOME or, if that is not usable, in the temporary directory. The
/// directories above HOME and the temporary directory itself are not checked.
#[cfg(unix)]
pub(crate) fn state_directory(name: &str) -> Result<PathBuf> {
    use std::os::unix::fs::MetadataExt;
    // A relative path would change with the current directory.
    let absolute = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    if let Some(state) = absolute("XDG_STATE_HOME") {
        return Ok(state.join("bykit").join(name));
    }
    // Who owns one of these, or everyone if it is open to all, could replace what is in it.
    let own = |home: &PathBuf| {
        ["", ".local", ".local/state"]
            .iter()
            .filter_map(|part| fs::metadata(home.join(part)).ok())
            .all(|meta| owned(&meta) && meta.mode() & 0o002 == 0)
    };
    let home = absolute("HOME")
        .filter(own)
        .map(|home| home.join(".local/state/bykit"));
    // SAFETY: geteuid has no inputs.
    let temp = std::env::temp_dir().join(format!("bykit-{}", unsafe { libc::geteuid() }));
    for root in home.iter().chain([&temp]) {
        let directory = root.join(name);
        if make_private(root, 0o022) && make_private(&directory, 0o077) {
            return Ok(directory);
        }
    }
    Err(failed(format!(
        "no private directory for {name}: {} cannot be used safely (set XDG_STATE_HOME)",
        temp.display()
    )))
}

#[cfg(unix)]
fn owned(meta: &fs::Metadata) -> bool {
    // SAFETY: geteuid has no inputs.
    std::os::unix::fs::MetadataExt::uid(meta) == unsafe { libc::geteuid() }
}

/// Creates the directory if it is missing and takes the permissions in `forbidden` away from
/// it. False if it is a link, belongs to another user or cannot be written to. Then nothing
/// is changed.
#[cfg(unix)]
fn make_private(path: &Path, forbidden: u32) -> bool {
    use std::os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    };
    let _ = fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path);
    // The checks and the change are for this open directory, whatever the path means later.
    let Ok(directory) = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)
    else {
        return false;
    };
    let Ok(meta) = directory.metadata() else {
        return false;
    };
    let Ok(name) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `name` is a string that lives during the call.
    let access = unsafe { libc::access(name.as_ptr(), libc::W_OK | libc::X_OK) };
    let usable = owned(&meta) && access == 0;
    let mode = meta.mode() & 0o7777;
    usable
        && (mode & forbidden == 0
            || directory
                .set_permissions(fs::Permissions::from_mode(mode & !forbidden))
                .is_ok())
}

pub(crate) fn log_directory() -> Result<PathBuf> {
    let directory = state_directory("logs")?;
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(&directory)?;
    Ok(directory)
}

#[cfg(unix)]
fn owned_log_directory(path: &Path, forbidden: u32) -> bool {
    use std::os::unix::fs::MetadataExt;
    // SAFETY: geteuid has no inputs.
    let owner = unsafe { libc::geteuid() };
    fs::symlink_metadata(path)
        .is_ok_and(|meta| meta.is_dir() && meta.uid() == owner && meta.mode() & forbidden == 0)
}

#[cfg(unix)]
fn pruning_directory(directory: &Path) -> Option<PathBuf> {
    use std::os::unix::fs::MetadataExt;
    if !owned_log_directory(directory, 0o022)
        || !directory
            .parent()
            .is_some_and(|parent| owned_log_directory(parent, 0o022))
    {
        return None;
    }
    let directory = directory.canonicalize().ok()?;
    // SAFETY: geteuid has no inputs.
    let owner = unsafe { libc::geteuid() };
    for (index, path) in directory.ancestors().enumerate() {
        let meta = fs::symlink_metadata(path).ok()?;
        let writable = meta.mode() & 0o022 != 0;
        // Sticky shared directories such as /tmp protect entries owned by us or root.
        if !meta.is_dir()
            || (meta.uid() != owner && (index < 2 || meta.uid() != 0))
            || (writable && (index < 2 || meta.mode() & 0o1000 == 0))
        {
            return None;
        }
    }
    Some(directory)
}

// The retained name appears in every shortened report. Keep it distinct from
// Unix staging files ("run-") so pruning can never remove an unlocked stage.
const RETAINED_LOG_PREFIX: &str = "bk-";
const PREVIOUS_LOG_PREFIX: &str = "run-kept-";
/// `log: ` and a log path in the default state folder, with its line break.
const TYPICAL_LOG_LINE: &str = "log: C:/Users/name/AppData/Local/bykit/logs/bk-wv0WEl.log\n";

/// Names of the full bodies `keep_body` saves; pruned like run logs.
const KEPT_BODY_PREFIX: &str = "http-kept-";

/// Saves `text` in the log folder as `http-kept-XXXXXX` with `suffix` (`.json` or `.log`), for
/// a later read without sending the request again. `None` if the folder is not writable.
pub(crate) fn keep_body(text: &str, suffix: &str) -> Option<PathBuf> {
    use std::io::Write;
    let directory = log_directory().ok()?;
    prune_logs(&directory);
    let mut file = tempfile::Builder::new()
        .prefix(KEPT_BODY_PREFIX)
        .suffix(suffix)
        .rand_bytes(6)
        .tempfile_in(&directory)
        .ok()?;
    file.write_all(text.as_bytes()).ok()?;
    file.keep().ok().map(|(_, path)| path)
}

fn create_run_log(directory: &Path) -> Result<(fs::File, PathBuf)> {
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    builder.prefix("run-");
    #[cfg(windows)]
    builder.prefix(RETAINED_LOG_PREFIX);
    let log = builder
        .suffix(".log")
        .rand_bytes(6)
        .tempfile_in(directory)?;
    #[cfg(unix)]
    if lock_log(log.as_file()) {
        let name = log.path().file_name().and_then(|s| s.to_str()).unwrap();
        let path = directory.join(format!("{RETAINED_LOG_PREFIX}{}", &name[4..]));
        return match log.persist_noclobber(&path) {
            Ok(file) => Ok((file, path)),
            // The staging name is outside the pruning pattern.
            Err(error) => Ok(error.file.keep().map_err(|e| e.error)?),
        };
    }
    Ok(log.keep().map_err(|e| e.error)?)
}

#[cfg(unix)]
fn lock_log(file: &fs::File) -> bool {
    use std::os::fd::AsRawFd;
    // SAFETY: file holds the descriptor open for this call.
    unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) == 0 }
}

fn prune_logs(directory: &Path) {
    let Some(age) = std::env::var("BYKIT_RUN_LOG_MAX_AGE_DAYS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|&days| days > 0)
        .and_then(|days| days.checked_mul(86_400))
        .map(Duration::from_secs)
    else {
        return;
    };
    #[cfg(unix)]
    let Some(checked_directory) = pruning_directory(directory) else {
        return;
    };
    #[cfg(unix)]
    let directory = &checked_directory;
    #[cfg(windows)]
    if !std::env::var_os("LOCALAPPDATA").is_some_and(|path| Path::new(&path).is_absolute())
        || [Some(directory), directory.parent()]
            .into_iter()
            .flatten()
            .any(|path| {
                use std::os::windows::fs::MetadataExt;
                use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
                !fs::symlink_metadata(path).is_ok_and(|m| {
                    m.is_dir() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
                })
            })
    {
        return;
    }
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let valid = name
            .to_str()
            .and_then(|s| {
                s.strip_prefix(RETAINED_LOG_PREFIX)
                    .or_else(|| s.strip_prefix(PREVIOUS_LOG_PREFIX))
                    .and_then(|s| s.strip_suffix(".log"))
                    .or_else(|| {
                        s.strip_prefix(KEPT_BODY_PREFIX).and_then(|s| {
                            s.strip_suffix(".log").or_else(|| s.strip_suffix(".json"))
                        })
                    })
            })
            .is_some_and(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_alphanumeric()));
        if valid && entry.file_type().is_ok_and(|kind| kind.is_file()) {
            remove_old_log(&entry.path(), age);
        }
    }
}

fn old_log(meta: &fs::Metadata, age: Duration) -> bool {
    meta.is_file()
        && meta
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|t| t >= age)
}

#[cfg(unix)]
fn remove_old_log(path: &Path, age: Duration) {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    // The lock belongs to the open file description shared with every writer
    // that inherited the redirect, even after bykit or the command exits.
    let Ok(file) = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    else {
        return;
    };
    if lock_log(&file) {
        if let Ok(meta) = file.metadata() {
            if old_log(&meta, age)
                && fs::symlink_metadata(path).is_ok_and(|current| {
                    current.is_file() && (current.dev(), current.ino()) == (meta.dev(), meta.ino())
                })
            {
                let _ = fs::remove_file(path);
            }
        }
    }
}

#[cfg(windows)]
fn remove_old_log(path: &Path, age: Duration) {
    use std::os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    };
    use windows_sys::Win32::Foundation::GENERIC_READ;
    use windows_sys::Win32::Storage::FileSystem::{
        FileDispositionInfo, SetFileInformationByHandle, DELETE, FILE_ATTRIBUTE_REPARSE_POINT,
        FILE_DISPOSITION_INFO, FILE_FLAG_OPEN_REPARSE_POINT,
    };
    // Exclusive access fails while a bykit run or any inherited redirect is open.
    let Ok(file) = fs::OpenOptions::new()
        .read(true)
        .access_mode(GENERIC_READ | DELETE)
        .share_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
    else {
        return;
    };
    if file.metadata().is_ok_and(|meta| {
        old_log(&meta, age) && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
    }) {
        let info = FILE_DISPOSITION_INFO { DeleteFile: true };
        // SAFETY: file and info remain valid throughout the call. The selected
        // information class takes a FILE_DISPOSITION_INFO.
        unsafe {
            SetFileInformationByHandle(
                file.as_raw_handle(),
                FileDispositionInfo,
                std::ptr::from_ref(&info).cast(),
                std::mem::size_of_val(&info) as u32,
            );
        }
    }
}

/// What `run --grep`, `run --head` and `run --tail` keep of the output: the lines matching `grep`,
/// then the first `head` or last `tail` of those. The whole output is still saved in the log.
pub struct Filter {
    pub grep: Option<regex::Regex>,
    pub head: Option<usize>,
    pub tail: Option<usize>,
}

/// `answer`: the budget for output that is what was asked for, such as printed files.
#[allow(clippy::too_many_arguments)]
pub fn run(
    args: &[String],
    timeout: u64,
    grace: Option<u64>,
    budget: usize,
    all: bool,
    filter: Option<&Filter>,
    run_output: &mut Option<RunOutput>,
    answer: usize,
) -> Result<String> {
    execute(
        args,
        timeout,
        grace,
        budget,
        answer,
        all,
        crate::output::json_flag(),
        filter,
        run_output,
        false,
    )
}

/// For `check` with several names, whose report lists the log of each check: its output always
/// has the `log:` line.
pub(crate) fn run_with_format(
    args: &[String],
    timeout: u64,
    grace: Option<u64>,
    budget: usize,
    all: bool,
    json: bool,
    run_output: &mut Option<RunOutput>,
) -> Result<String> {
    execute(
        args, timeout, grace, budget, budget, all, json, None, run_output, true,
    )
}

/// `keep_log`: print the `log:` line also when the output shows all that the log holds.
#[allow(clippy::too_many_arguments)]
fn execute(
    args: &[String],
    timeout: u64,
    grace: Option<u64>,
    budget: usize,
    answer: usize,
    all: bool,
    json: bool,
    filter: Option<&Filter>,
    run_output: &mut Option<RunOutput>,
    keep_log: bool,
) -> Result<String> {
    if let Some(seconds) = grace {
        if cfg!(windows) {
            return Err(input("--grace is supported only on Unix"));
        }
        if !(1..=60).contains(&seconds) {
            return Err(input("--grace must be between 1 and 60 seconds"));
        }
    }
    let directory = log_directory()?;
    prune_logs(&directory);
    // Persist before spawn. Forced bykit termination leaves a discoverable log.
    let (log, path) = create_run_log(&directory)?;
    // Every read of the log goes through this handle. Opened again after the command wrote to
    // it, the file is first checked by the Windows virus scanner, which takes 5-10 ms.
    let reader = match fs::File::open(&path) {
        Ok(reader) => reader,
        Err(error) => {
            drop(log);
            let _ = fs::remove_file(&path);
            return Err(error.into());
        }
    };
    let mut started = false;
    let exit = capture(args, timeout, grace, &log, &mut started);
    // The shared redirect counts bytes on disk as the child writes. Snapshot its
    // size here, even if waiting failed. Detached descendants may write more later.
    if started {
        if let Ok(meta) = log.metadata() {
            *run_output = Some(RunOutput {
                raw_bytes: meta.len(),
                summary_kind: SummaryKind::Unavailable,
                answered: false,
            });
        }
    }
    let exit = match exit {
        Ok(exit) => exit,
        Err(error) if !started => {
            drop((log, reader));
            let _ = fs::remove_file(&path);
            return Err(error);
        }
        Err(mut error) => {
            error
                .message
                .push_str(&format!("\nlog: {}", crate::files::display(&path)));
            return Err(error);
        }
    };
    let code = exit.code;
    // A `whole` output shows all that the log holds, so the `log:` line is left out. Not after
    // a deadline or a signal to bykit: processes may still write to the log. Not with `--json`
    // or past the budget either: the output is clipped around the `log:` line, without it it
    // is paged.
    let mut done = |text: String, kind, whole: bool| {
        let fits = || {
            let end = command_footer(None, &exit, timeout).chars().count();
            !json && text.chars().count() + end < budget
        };
        let cut_short = exit.timed_out || exit.interrupted.is_some();
        let path = (keep_log || cut_short || !whole || !fits()).then_some(path.as_path());
        finish(text, path, exit, timeout, run_output, kind)
    };
    if let Some(filter) = filter {
        let text = filtered(filter, &reader, &path, &exit, timeout, budget, json)?;
        return done(text, SummaryKind::Plain, false);
    }
    if all {
        let mut whole = read_log(&reader)?;
        if !whole.is_empty() && !whole.ends_with('\n') {
            whole.push('\n');
        }
        return done(whole, SummaryKind::Full, false);
    }
    let footer = command_footer(Some(&path), &exit, timeout);
    // All of the output without its trailing blank lines, if it fits the budget.
    let whole_output = || -> Result<Option<String>> {
        if reader.metadata()?.len() > budget.saturating_mul(4) as u64 {
            return Ok(None);
        }
        let text = without_blank_end(read_log(&reader)?);
        let fits = if json {
            crate::output::json_chars(&text) <= crate::output::json_room(&footer, budget)
        } else {
            let end = command_footer(keep_log.then_some(path.as_path()), &exit, timeout);
            text.chars().count() + end.chars().count() < budget
        };
        Ok(fits.then_some(text))
    };
    // The lines of a search or listing are its answer.
    if code == 0 && crate::prints::is_listing_command(args) {
        if let Some(text) = whole_output()? {
            return done(text, SummaryKind::Plain, true);
        }
    }
    if code == 0
        && !json
        && !exit.timed_out
        && exit.interrupted.is_none()
        && crate::prints::prints_files(args)
    {
        if let Some((text, whole)) = answer_lines(&reader, &path, &exit, timeout, answer, keep_log)?
        {
            if let Some(data) = run_output {
                data.answered = true;
            }
            let path = (keep_log || !whole).then_some(path.as_path());
            return finish(text, path, exit, timeout, run_output, SummaryKind::Plain);
        }
    }
    let scanned = if is_gh_log_command(args) {
        Some(scan_log(&reader, true)?)
    } else {
        None
    };
    let gh_logs = scanned.is_some_and(|(_, gh_logs)| gh_logs);
    let mut raw_for_compact: Option<String> = None;
    // A complete pytest / cargo test log gets a per-failure summary; anything else (compile
    // errors, collection errors, count mismatches, other tools) takes the generic path below.
    if !gh_logs && reader.metadata()?.len() <= RUNNER_LOG_MAX {
        let text = read_log(&reader)?;
        // What the `log:` line usually costs, not what it costs here: the same output must get
        // the same summary on every machine, whatever the length of its log path.
        let log_line = crate::runners::tokens(TYPICAL_LOG_LINE);
        let limit = budget.saturating_sub(path.to_string_lossy().len() + 60);
        let mut found = crate::runners::summarize(&text, code, limit, log_line);
        if let Some(summary) = found.as_ref().filter(|_| json) {
            // Escapes can make it too long. Each character less saves at least one.
            let room = crate::output::json_room(&footer, budget);
            let excess = crate::output::json_chars(&summary.text).saturating_sub(room);
            if excess > 0 {
                let limit = limit
                    .min(summary.text.chars().count())
                    .saturating_sub(excess);
                found = crate::runners::summarize(&text, code, limit, log_line);
            }
        }
        if let Some(summary) = found {
            return done(summary.text, summary.kind, summary.whole);
        }
        // Keep small failing logs in memory so we can avoid splitting or bloating them below.
        if code != 0
            && !json
            && !keep_log
            && !exit.timed_out
            && exit.interrupted.is_none()
            && text.len() <= budget.saturating_mul(4)
        {
            raw_for_compact = Some(text);
        }
    }
    let total = match scanned {
        Some((total, _)) => total,
        None => scan_log(&reader, false)?.0,
    };
    // The last lines carry the summary ("3 failed, 120 passed"), so they are always kept, as
    // they are: colour codes and carriage returns stay.
    let tail_start = total.saturating_sub(TAIL_LINES);
    let mut tail: Vec<String> = Vec::new();
    // Collect context around each hit, strong hits and weak hits apart, so a real failure
    // in the middle of a long log is never crowded out by incidental mentions. Hits that
    // differ only in digits ("case 17 failed", "case 18 failed") are counted, not repeated,
    // except that the first few distinct ones still print as bare lines, so the names of a
    // handful of failing tests are not hidden behind a count.
    /// Line number, and the number of the hit in that line (see `LineScan`).
    type At = (usize, usize);
    struct Block {
        lines: Vec<(At, String)>,
        hit: At,
        similar: usize,
        variants: Vec<(At, String)>,
        section: Option<Rc<LogSection>>,
        /// Only has hits after the first one of a long line or state.
        later: bool,
    }
    let mut blocks: [Vec<Block>; 2] = [Vec::new(), Vec::new()];
    let mut seen: [std::collections::HashMap<String, usize>; 2] = Default::default();
    let mut previous: std::collections::VecDeque<(At, String)> = std::collections::VecDeque::new();
    let mut open: Option<(usize, usize, usize)> = None; // (tier, block, lines still to follow)
    let mut section: Option<Rc<LogSection>> = None;
    let mut source_key: Option<(String, String)> = None;
    let mut log = decode_log(rewind(&reader)?)?;
    let mut number = 0;
    let mut cut_tail = false;
    let mut long_line = false;
    // Progress redraws or NUL separators: a count of lines would mislead.
    let mut uncounted = false;
    let mut block_limit_hit = false;
    while let Some(LogLine { start, mut rest }) = next_line(&mut log)? {
        // A process left running can write more after the count.
        if number >= total {
            break;
        }
        let line = strip_ansi(&start);
        let current_source = source_key
            .as_ref()
            .map(|(job, step)| (job.as_str(), step.as_str()));
        let (source, message) = if gh_logs {
            gh_row(&line, current_source).map_or((None, line.as_ref()), |(job, step, text)| {
                (Some((job, step)), text)
            })
        } else {
            (None, line.as_ref())
        };
        long_line = long_line
            || rest.is_some()
            || message
                .split('\r')
                .any(|state| state.chars().nth(LINE_CHARS).is_some());
        if source != current_source {
            // Context and similar hits must stay with their own job and step.
            source_key = source.map(|(job, step)| (job.to_owned(), step.to_owned()));
            section = Some(Rc::new(LogSection::new(number, source)));
            previous.clear();
            open = None;
            for tier in &mut seen {
                tier.clear();
            }
        }
        // The last lines print anyway: only a hit that their visible part lacks is added,
        // without context.
        let mut shown = String::new();
        if number >= tail_start {
            let visible: String = start.chars().take(TAIL_CHARS).collect();
            let stripped = strip_ansi(&visible);
            let text = if let Some((job, step)) = source {
                gh_row(&stripped, source)
                    .filter(|(j, s, _)| (*j, *s) == (job, step))
                    .map_or("", |(_, _, text)| text)
            } else {
                stripped.as_ref()
            };
            shown = text.to_owned();
            cut_tail |= rest.is_some() || start.chars().nth(TAIL_CHARS).is_some();
            tail.push(visible);
            previous.clear();
            open = None;
        }
        let mut scan = LineScan::new(&shown, source.is_some());
        let mut piece = std::borrow::Cow::Borrowed(message);
        let mut part = 0;
        loop {
            let body = match &rest {
                None => piece.strip_suffix('\r').unwrap_or(&piece),
                Some(_) => &piece,
            };
            uncounted |= body.contains(['\r', '\0']);
            let mut entries = scan.push(&piece, rest.is_none());
            if rest.is_none() && part == 0 && entries.is_empty() && number < tail_start {
                let text = last_state(message);
                if is_passing(&text) {
                    // A passing test is no context: it ends what the failure above it printed.
                    previous.clear();
                    open = None;
                } else {
                    entries.push(Entry {
                        tier: None,
                        text,
                        later: false,
                    });
                }
            }
            for entry in entries {
                let at = (number, part);
                part += 1;
                let (tier, line, later) = (entry.tier, entry.text, entry.later);
                if let Some(tier) = tier {
                    // In structured logs the changing digits outside the timestamp and
                    // tracing fields can be a status, object ID or source location.
                    let key = diagnostic_key(&line);
                    // After success only the message counts, not the fields behind it.
                    let message = (code == 0).then(|| message_before_fields(&key)).flatten();
                    let fold_numbers = matches!(key, std::borrow::Cow::Borrowed(_))
                        && !line.contains('=')
                        && !line.contains("\":");
                    let most = match message {
                        Some(_) => 1,
                        None if fold_numbers => MAX_VARIANTS,
                        None => 0,
                    };
                    let key = if let Some(message) = message {
                        format!("{message}\0")
                    } else if fold_numbers {
                        line.chars().filter(|c| !c.is_ascii_digit()).collect()
                    } else {
                        key.into_owned()
                    };
                    // Later hits in long lines must not use up the blocks of other lines.
                    let limit = if later { MAX_BLOCKS / 2 } else { MAX_BLOCKS };
                    let mut follow = None;
                    if let Some(&first) = seen[tier].get(&key) {
                        let block = &mut blocks[tier][first];
                        block.similar += 1;
                        block.later &= later;
                        if block.variants.len() < most {
                            let first_text = block.lines.iter().find(|(i, _)| *i == block.hit);
                            if first_text.is_none_or(|(_, text)| *text != line)
                                && block.variants.iter().all(|(_, text)| *text != line)
                            {
                                block.variants.push((at, line.clone()));
                            }
                        }
                    } else if blocks[tier].len() < limit {
                        let index = blocks[tier].len();
                        seen[tier].insert(key, index);
                        let mut lines: Vec<(At, String)> = Vec::new();
                        if !later {
                            lines.extend(previous.drain(..));
                        }
                        lines.push((at, line.clone()));
                        blocks[tier].push(Block {
                            lines,
                            hit: at,
                            similar: 0,
                            variants: Vec::new(),
                            section: section.clone(),
                            later,
                        });
                        follow = Some((tier, index, if tier == 0 { 6 } else { 2 }));
                    } else {
                        block_limit_hit = true;
                    }
                    if later {
                        // The lines around it are context of the first hit.
                        continue;
                    }
                    open = follow;
                } else if let Some((tier, index, left)) = open {
                    blocks[tier][index].lines.push((at, line.clone()));
                    open = (left > 1).then_some((tier, index, left - 1));
                }
                // A folded hit stays context for the next distinct hit, so a new error message
                // keeps the `FAIL …` header above it even when that header was folded.
                let folded = tier.is_some() && open.is_none();
                if (tier.is_none() && open.is_none()) || folded {
                    if folded {
                        previous.clear();
                    }
                    previous.push_back((at, line));
                    if previous.len() > 2 {
                        previous.pop_front();
                    }
                } else if tier.is_some() {
                    previous.clear();
                }
            }
            let Some(held) = &mut rest else {
                break;
            };
            let (next, more) = next_piece(&mut log, held)?;
            piece = strip_ansi(&next).into_owned().into();
            if !more {
                rest = None;
            }
        }
        number += 1;
    }
    let mut blank_end = 0;
    while tail.last().is_some_and(|l| l.trim().is_empty()) {
        tail.pop();
        blank_end += 1;
    }
    let has_blocks = blocks.iter().any(|tier| !tier.is_empty());
    let plain_success = code == 0 && !has_blocks && !gh_logs;
    if plain_success {
        // Lines that the tail would not show must not bring out a credential.
        let small = |text: &String| {
            text.lines().count() <= SMALL_LINES
                && text.chars().count() <= SMALL_CHARS
                && (total <= TAIL_LINES && !cut_tail || !crate::runners::may_hold_credentials(text))
        };
        if let Some(text) = whole_output()?.filter(small) {
            return done(text, SummaryKind::Plain, true);
        }
    }
    if has_blocks {
        // Below the failures, passing tests say nothing more, nor does a blank line at the top
        // or after another. The last line stays, so the end of the output can be seen.
        let last = tail.len().saturating_sub(1);
        let (mut at, mut blank) = (0, true);
        tail.retain(|line| {
            at += 1;
            let plain = strip_ansi(line);
            let empty = plain.trim().is_empty();
            let keep = at - 1 == last || !(is_passing(&plain) || (empty && blank));
            if keep {
                blank = empty;
            }
            keep
        });
    }
    let tail_text: String = tail.iter().map(|l| format!("{l}\n")).collect();
    let notices = [
        block_limit_hit.then_some("… diagnostic block limit reached (see full log)\n"),
        long_line.then_some("… long lines may contain additional hits (see full log)\n"),
    ];
    const DROPPED: &str = "… more (see full log)\n";
    const LAST_LINES: &str = "… last lines:\n";
    let limit =
        budget.saturating_sub(path.to_string_lossy().len() + 180 + tail_text.chars().count());
    let notice_text: String = notices.iter().flatten().copied().collect();
    let last_lines = if tail_text.is_empty() { "" } else { LAST_LINES };
    let end = format!("{DROPPED}{notice_text}{last_lines}{tail_text}{footer}");
    let room = crate::output::command_room(&end, budget, json);
    let limit = limit.min(room);
    // What a line and its line break need in the output.
    let size = |line: &str| {
        if json {
            crate::output::json_chars(line) + 2
        } else {
            line.chars().count() + 1
        }
    };
    let mut chosen = std::collections::BTreeMap::new();
    let mut headings = std::collections::HashSet::new();
    let mut used = 0;
    let mut dropped = false;
    // When all the similar hits print as variants, a count would say nothing more.
    let line_of = |block: &Block, index: At, line: &str, variants_shown: bool| {
        let hidden = block.similar - block.variants.len();
        let counted = !(variants_shown && hidden == 0);
        if index == block.hit && block.similar > 0 && counted {
            if block.variants.is_empty() || hidden == 0 {
                format!("{line}  (×{} similar)", block.similar + 1)
            } else {
                format!(
                    "{line}  (×{} similar, {hidden} more in log)",
                    block.similar + 1
                )
            }
        } else {
            line.to_owned()
        }
    };
    for (tier, list) in blocks.iter().enumerate() {
        // Weak mentions may only use what strong hits left, and at most a quarter of the
        // budget when there are strong hits at all.
        let cap = if tier == 1 && !blocks[0].is_empty() {
            used + limit / 4
        } else {
            limit
        };
        // Later hits in long lines come last, so they push out no other failure.
        let first = list.iter().filter(|block| !block.later);
        for block in first.chain(list.iter().filter(|block| block.later)) {
            let section = block.section.as_deref();
            let heading_cost = section
                .filter(|s| !headings.contains(&s.first_line))
                .map_or(0, |s| size(&s.heading));
            let mut lines: Vec<(At, String)> = block
                .lines
                .iter()
                .chain(&block.variants)
                .filter(|(index, _)| !chosen.contains_key(index))
                .map(|(index, line)| (*index, line_of(block, *index, line, true)))
                .collect();
            lines.sort_unstable_by_key(|(index, _)| *index);
            let cost = |lines: &[(At, String)]| -> usize {
                let mut cost = heading_cost + lines.iter().map(|(_, l)| size(l)).sum::<usize>();
                if !lines.is_empty() {
                    // Each run of lines adds at most one gap.
                    let apart = |pair: &&[(At, String)]| pair[0].0 .0.abs_diff(pair[1].0 .0) > 1;
                    cost += (1 + lines.windows(2).filter(apart).count()) * size("…");
                }
                cost
            };
            if used + cost(&lines) > cap.min(limit) {
                // A strong hit too big with its context still shows its own line (and its
                // folded variants, which are hit lines too).
                lines.retain(|(index, _)| {
                    tier == 0
                        && (*index == block.hit || block.variants.iter().any(|(v, _)| v == index))
                });
                if used + cost(&lines) > limit {
                    lines.retain(|(index, _)| *index == block.hit);
                    let text = block.lines.iter().find(|(index, _)| *index == block.hit);
                    if let (Some(hit), Some((index, text))) = (lines.first_mut(), text) {
                        // Without its variants, the hit line counts them.
                        hit.1 = line_of(block, *index, text, false);
                    }
                }
                dropped = true;
                if lines.is_empty() || used + cost(&lines) > limit {
                    continue;
                }
            }
            if !lines.is_empty() {
                used += cost(&lines);
                if let Some(section) = section {
                    headings.insert(section.first_line);
                }
                chosen.extend(
                    lines
                        .into_iter()
                        .map(|(index, line)| (index, (section, line))),
                );
            }
        }
    }
    let mut selected = String::new();
    let mut last: Option<usize> = None;
    let mut last_section = None;
    let mut last_blank = false;
    for ((number, _), (section, line)) in chosen {
        let first_line = section.map(|s| s.first_line);
        let blank = line.trim().is_empty();
        if blank
            && last_blank
            && first_line == last_section
            && last.is_some_and(|prev| number == prev + 1)
        {
            last = Some(number);
            continue;
        }
        if last.is_some_and(|last| number > last + 1) {
            selected.push_str("…\n");
        }
        if first_line != last_section {
            if let Some(section) = section {
                selected.push_str(&section.heading);
                selected.push('\n');
            }
            last_section = first_line;
        }
        selected.push_str(&line);
        selected.push('\n');
        last = Some(number);
        last_blank = blank;
    }
    let shows_hits = !selected.is_empty();
    if dropped {
        selected.push_str(DROPPED);
    }
    let has_diagnostics = !selected.is_empty();
    // Before the last lines: a small budget keeps the end of the output, with the totals.
    for notice in notices.into_iter().flatten() {
        selected.push_str(notice);
    }
    if shows_hits && !tail_text.is_empty() {
        selected.push_str(LAST_LINES);
    }
    let kind = if gh_logs {
        SummaryKind::GhLogs
    } else if has_diagnostics {
        SummaryKind::Generic
    } else {
        SummaryKind::Plain
    };
    if plain_success {
        const SHORTENED: &str = "output shortened:\n";
        let lines = total - blank_end;
        if tail.len() < lines {
            if uncounted || tail.is_empty() {
                selected.push_str(SHORTENED);
            } else {
                selected.push_str(&format!("last {} of {lines} lines:\n", tail.len()));
            }
        } else if cut_tail && (uncounted || !long_line) {
            selected.push_str(SHORTENED);
        }
    }
    selected.push_str(&tail_text);
    // Every line, each whole: the log holds nothing more.
    let whole = total <= TAIL_LINES && !has_blocks && !long_line && !cut_tail;
    if !whole {
        if let Some(raw) = raw_for_compact.as_deref() {
            if let Some(text) = compact_short_failure(raw, &selected, &exit, timeout, budget) {
                return done(text, kind, true);
            }
        }
    }
    done(selected, kind, whole)
}

/// The output of a command that prints files: all of it, or its first lines and the command
/// for the rest; `true` when all. Nothing when it shows better as any other output: its first
/// line alone is too long, it may hold a credential, or `bykit read` cannot read the log.
fn answer_lines(
    reader: &fs::File,
    path: &Path,
    exit: &Exit,
    timeout: u64,
    budget: usize,
    keep_log: bool,
) -> Result<Option<(String, bool)>> {
    // A character takes at most four bytes, so what is past this can never be printed.
    let most = (budget as u64).saturating_mul(4);
    let mut bytes = Vec::new();
    decode_log(rewind(reader)?)?
        .take(most + 1)
        .read_to_end(&mut bytes)?;
    let complete = bytes.len() as u64 <= most;
    let mut text = log_text(bytes);
    if complete {
        text = without_blank_end(text);
        let end = command_footer(keep_log.then_some(path), exit, timeout);
        if text.chars().count() + end.chars().count() < budget {
            let shown = !text.contains('\0') && !crate::runners::may_hold_credentials(&text);
            return Ok(shown.then_some((text, true)));
        }
    }
    if !is_text(&mut decode_log(rewind(reader)?)?)? {
        return Ok(None);
    }
    let total = scan_log(reader, false)?.0;
    let name = crate::read::quoted(&crate::files::display(path));
    let hint = |last: usize| {
        format!(
            "lines 1-{last} of {total} · rest: bykit read {name} --lines {}:{total}\n",
            last + 1
        )
    };
    let footer = command_footer(Some(path), exit, timeout);
    let room = budget.saturating_sub(footer.chars().count() + hint(total).chars().count() + 1);
    let (mut used, mut end, mut shown) = (0, 0, 0);
    // Only whole lines, and at least one is left for the rest.
    for line in text.split_inclusive('\n') {
        used += line.chars().count();
        if used > room || shown + 1 >= total || !line.ends_with('\n') {
            break;
        }
        end += line.len();
        shown += 1;
    }
    text.truncate(end);
    if shown == 0 || crate::runners::may_hold_credentials(&text) {
        return Ok(None);
    }
    text.push_str(&hint(shown));
    Ok(Some((text, false)))
}

/// Whether the log is UTF-8 without NUL bytes, read a piece at a time.
fn is_text(log: &mut impl Read) -> std::io::Result<bool> {
    let mut piece = [0; 16 * 1024];
    let mut held = 0;
    loop {
        let read = match log.read(&mut piece[held..]) {
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if read == 0 {
            return Ok(held == 0);
        }
        let filled = held + read;
        if piece[held..filled].contains(&0) {
            return Ok(false);
        }
        // A character cut at the end of this piece is checked with the next one.
        held = match std::str::from_utf8(&piece[..filled]) {
            Ok(_) => 0,
            Err(error) if error.error_len().is_none() => filled - error.valid_up_to(),
            Err(_) => return Ok(false),
        };
        piece.copy_within(filled - held..filled, 0);
    }
}

/// Returns the whole failing log unchanged (with trailing blank lines trimmed) when every line
/// fits without clipping or progress redraws, the output fits in `budget` without a `log:` line,
/// and printing it whole is no longer than `selected` plus a typical `log:` line. That prevents
/// small failing outputs (such as `rustc` diagnostics) from being split by `… last lines:` or
/// inflated by a redundant `log:` path.
fn compact_short_failure(
    raw: &str,
    selected: &str,
    exit: &Exit,
    timeout: u64,
    budget: usize,
) -> Option<String> {
    let mut lines: Vec<&str> = raw.split('\n').collect();
    if raw.ends_with('\n') {
        lines.pop();
    }
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    if lines.is_empty() {
        return None;
    }
    for line in &lines {
        if line.chars().count() > TAIL_CHARS {
            return None;
        }
        if line.strip_suffix('\r').unwrap_or(line).contains('\r') {
            return None;
        }
    }
    let whole_chars: usize = lines.iter().map(|l| l.chars().count() + 1).sum();
    let end_chars = command_footer(None, exit, timeout).chars().count();
    if whole_chars + end_chars >= budget {
        return None;
    }
    if whole_chars > selected.chars().count() + TYPICAL_LOG_LINE.len() {
        return None;
    }
    Some(lines.iter().map(|l| format!("{l}\n")).collect())
}

/// Longest line `run --grep` / `--tail` shows; the rest is in the log.
const FILTER_LINE_CHARS: usize = 1000;

/// The lines of the log that `filter` keeps, as much of them as the budget holds, then one
/// summary line. With `--grep`, each line starts with its line number in the log. With `--tail`
/// alone on a failing command, if the tail omits the first strong failure, that failure block is
/// prepended so `--tail` never hides why the command failed.
fn filtered(
    filter: &Filter,
    reader: &fs::File,
    path: &Path,
    exit: &Exit,
    timeout: u64,
    budget: usize,
    json: bool,
) -> Result<String> {
    let mut log = BufReader::with_capacity(LOG_READ_BUF, rewind(reader)?);
    let head = filter.head.unwrap_or(usize::MAX);
    let tail = filter.tail.unwrap_or(usize::MAX);
    let mut kept: std::collections::VecDeque<(usize, String)> = std::collections::VecDeque::new();
    let (mut total, mut matched) = (0usize, 0usize);
    let mut raw = Vec::new();
    let mut plain = String::new();
    // Only grep/head without --tail can stop keeping lines early; they keep the first ones.
    let mut kept_chars = 0usize;
    let keep_limit = if filter.tail.is_none() {
        budget.saturating_mul(2).max(1)
    } else {
        usize::MAX
    };
    let mut first_error = (exit.code != 0
        && (filter.tail.is_some() || filter.head.is_some())
        && filter.grep.is_none())
    .then(FirstError::default);
    loop {
        raw.clear();
        if log.read_until(b'\n', &mut raw)? == 0 {
            break;
        }
        total += 1;
        while raw.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
            raw.pop();
        }
        let line = String::from_utf8_lossy(&raw);
        plain.clear();
        let text = strip_ansi_into(&line, &mut plain);
        if let Some(error) = &mut first_error {
            error.push(total, text);
        }
        if filter.grep.as_ref().is_some_and(|re| !re.is_match(text)) {
            continue;
        }
        matched += 1;
        if kept.len() >= head || kept_chars > keep_limit {
            continue;
        }
        let shown = clip_filter_line(text);
        kept_chars += shown.len();
        kept.push_back((total, shown));
        if kept.len() > tail {
            kept.pop_front();
        }
    }
    let numbered = filter.grep.is_some();
    let render = |(number, text): &(usize, String)| {
        if numbered {
            format!("{number}: {text}")
        } else {
            text.clone()
        }
    };
    let lines: Vec<String> = kept.iter().map(render).collect();
    let summary = match &filter.grep {
        Some(re) if matched == 0 => format!("grep: no line of {total} matches /{re}/\n"),
        Some(re) => {
            if let Some(n) = filter.head {
                let shown = matched.min(n);
                if shown < matched {
                    format!(
                        "grep: first {shown} of {matched} lines matching /{re}/ ({total} lines)\n"
                    )
                } else {
                    let verb = if total == 1 { "matches" } else { "match" };
                    format!(
                        "grep: {matched} of {} {verb} /{re}/\n",
                        crate::search::plural(total, "line")
                    )
                }
            } else {
                let shown = matched.min(tail);
                if shown < matched {
                    format!(
                        "grep: last {shown} of {matched} lines matching /{re}/ ({total} lines)\n"
                    )
                } else {
                    // A log of one line: `1 of 1 line matches`.
                    let verb = if total == 1 { "matches" } else { "match" };
                    format!(
                        "grep: {matched} of {} {verb} /{re}/\n",
                        crate::search::plural(total, "line")
                    )
                }
            }
        }
        None if filter.head.is_some() => format!(
            "head: first {} of {}\n",
            lines.len(),
            crate::search::plural(total, "line")
        ),
        None => format!(
            "tail: last {} of {}\n",
            lines.len(),
            crate::search::plural(total, "line")
        ),
    };
    let footer = command_footer(Some(path), exit, timeout);
    const MORE: &str = "… 000000000000 more lines (see log)\n";
    let more_lines = |hidden: usize| {
        format!(
            "… {} (see log)\n",
            crate::search::plural(hidden, "more line")
        )
    };
    let end = format!("{MORE}{summary}{footer}");
    let mut room = crate::output::command_room(&end, budget, json);
    let size = |line: &str| {
        if json {
            crate::output::json_chars(line) + 2
        } else {
            line.chars().count() + 1
        }
    };
    // When `--tail` or `--head` hides the first strong failure of a failing command, include that
    // failure block using at most half the room so the requested lines still fit.
    let mut error_before = String::new();
    let mut error_after = String::new();
    let mut error_gap_before = false;
    let mut error_gap_after = false;
    if let Some(error) = first_error.and_then(FirstError::finish) {
        if filter.tail.is_some() {
            let tail_start = kept.front().map_or(usize::MAX, |(n, _)| *n);
            if error.hit_line < tail_start {
                let block: Vec<&(usize, String)> = error
                    .lines
                    .iter()
                    .take_while(|(n, _)| *n < tail_start)
                    .collect();
                if let Some((rendered, cost, last_err_line)) =
                    render_first_error(&block, error.hit_line, tail_start, room / 2, &size)
                {
                    room = room.saturating_sub(cost);
                    error_before = rendered;
                    error_gap_before = last_err_line + 1 < tail_start && !kept.is_empty();
                }
            }
        } else if filter.head.is_some() {
            let head_end = kept.back().map_or(0, |(n, _)| *n);
            if error.hit_line > head_end {
                let block: Vec<&(usize, String)> =
                    error.lines.iter().filter(|(n, _)| *n > head_end).collect();
                if let Some((rendered, cost, _)) =
                    render_first_error(&block, error.hit_line, usize::MAX, room / 2, &size)
                {
                    let first_err_line = block.first().map_or(usize::MAX, |(n, _)| *n);
                    room = room.saturating_sub(cost);
                    error_after = rendered;
                    error_gap_after = head_end + 1 < first_err_line && !kept.is_empty();
                }
            }
        }
    }
    // The first lines with --grep/--head; the last lines whenever --tail is given.
    let from_end = filter.tail.is_some();
    let mut used = 0;
    let mut fit = 0;
    let order: Box<dyn Iterator<Item = &String>> = if from_end {
        Box::new(lines.iter().rev())
    } else {
        Box::new(lines.iter())
    };
    for line in order {
        let cost = size(line);
        if used + cost > room {
            break;
        }
        used += cost;
        fit += 1;
    }
    // Lines past the keep limit were counted, not kept.
    let hidden = if from_end || filter.head.is_some() {
        lines.len()
    } else {
        matched
    } - fit;
    let mut text = String::new();
    text.push_str(&error_before);
    let shown: &[String] = if from_end {
        &lines[lines.len() - fit..]
    } else {
        &lines[..fit]
    };
    if from_end && hidden > 0 {
        text.push_str(&more_lines(hidden));
    } else if error_gap_before {
        text.push_str("…\n");
    }
    for line in shown {
        text.push_str(line);
        text.push('\n');
    }
    if !from_end && hidden > 0 {
        text.push_str(&more_lines(hidden));
    }
    if !error_after.is_empty() {
        if error_gap_after {
            text.push_str("…\n");
        }
        text.push_str(&error_after);
    }
    text.push_str(&summary);
    Ok(text)
}

/// A line as `run --grep` / `--tail` shows it: at most `FILTER_LINE_CHARS`, then `…`.
fn clip_filter_line(text: &str) -> String {
    let mut shown: String = text.chars().take(FILTER_LINE_CHARS).collect();
    if shown.len() < text.len() {
        shown.push('…');
    }
    shown
}

/// Most lines after the first hit line that `run --tail` keeps for the first failure.
const FIRST_ERROR_LINES: usize = 12;

/// Streaming detector for the first failure block in a log: the first line with a strong hit
/// (not a passing test), the non-blank line before it, and up to `FIRST_ERROR_LINES` lines
/// after it (stopping at two consecutive blank lines, a passing test line, or a blank line
/// followed by another error with the same 5-char prefix). Bounded O(1) memory, O(N) time.
#[derive(Default)]
struct FirstError {
    before: Option<(usize, String)>,
    hit_line: Option<usize>,
    lines: Vec<(usize, String)>,
    prefix: String,
    after: usize,
    blanks: usize,
    done: bool,
}

struct FinishedFirstError {
    hit_line: usize,
    lines: Vec<(usize, String)>,
}

impl FirstError {
    fn push(&mut self, number: usize, text: &str) {
        if self.done {
            return;
        }
        let line = if text.contains('\r') {
            if self.hit_line.is_none() {
                text.split('\r')
                    .find(|state| {
                        let s = state.trim_end();
                        !s.trim().is_empty()
                            && !is_passing(s)
                            && find_hit(s).is_some_and(|(tier, _)| tier == 0)
                    })
                    .or_else(|| text.rsplit('\r').find(|state| !state.trim().is_empty()))
                    .unwrap_or_default()
                    .trim_end()
            } else {
                text.rsplit('\r')
                    .find(|state| !state.trim().is_empty())
                    .unwrap_or_default()
                    .trim_end()
            }
        } else {
            text.trim_end()
        };
        let prefix = |s: &str| s.chars().take(5).collect::<String>();
        if self.hit_line.is_none() {
            if line.trim().is_empty() || is_passing(line) {
                self.before = None;
            } else if find_hit(line).is_some_and(|(tier, _)| tier == 0) {
                self.hit_line = Some(number);
                self.lines.extend(self.before.take());
                self.lines.push((number, clip_filter_line(line)));
                self.prefix = prefix(line);
            } else {
                self.before = Some((number, clip_filter_line(line)));
            }
            return;
        }
        if line.trim().is_empty() {
            self.blanks += 1;
            self.done = self.blanks >= 2;
            return;
        }
        if is_passing(line)
            || (self.blanks > 0 && (prefix(line) == self.prefix || !continues_error(line)))
        {
            self.done = true;
            return;
        }
        self.blanks = 0;
        self.lines.push((number, clip_filter_line(line)));
        self.after += 1;
        self.done = self.after >= FIRST_ERROR_LINES;
    }

    fn finish(self) -> Option<FinishedFirstError> {
        let hit_line = self.hit_line?;
        (!self.lines.is_empty()).then_some(FinishedFirstError {
            hit_line,
            lines: self.lines,
        })
    }
}

/// Whether `line` after a single blank line still looks like part of the same failure block
/// (indented detail, diff, assertion values, compiler note/help, or a stack frame).
fn continues_error(line: &str) -> bool {
    line.starts_with([' ', '\t'])
        || [
            "Expected",
            "Received",
            "- ",
            "+ ",
            "-->",
            "|",
            "at ",
            "note:",
            "help:",
            "Caused by:",
        ]
        .iter()
        .any(|start| line.starts_with(start))
}

/// Renders the first error block within `max_room`, ensuring at least the hit line fits (dropping
/// the preceding context line if needed). Returns the rendered text, total char cost (including
/// any `…` separator before the tail), and the last log line number included.
fn render_first_error(
    block: &[&(usize, String)],
    hit_line: usize,
    tail_start: usize,
    max_room: usize,
    size: &dyn Fn(&str) -> usize,
) -> Option<(String, usize, usize)> {
    let try_slice = |slice: &[&(usize, String)]| -> Option<(String, usize, usize)> {
        let first_n = slice.first()?.0;
        let max_last_n = slice.last()?.0;
        let header_for = |a: usize, b: usize| {
            if b > a {
                format!("first error, log lines {a}-{b}:")
            } else {
                format!("first error, log line {a}:")
            }
        };
        let sep_cost = if max_last_n + 1 < tail_start {
            size("…")
        } else {
            0
        };
        let max_header_cost = size(&header_for(first_n, max_last_n));
        if max_header_cost + sep_cost >= max_room {
            return None;
        }
        let mut kept: Vec<(usize, &str)> = Vec::new();
        let mut body_cost = 0usize;
        for &(n, line) in slice {
            let line_cost = size(line);
            if max_header_cost + sep_cost + body_cost + line_cost > max_room {
                break;
            }
            body_cost += line_cost;
            kept.push((*n, line.as_str()));
        }
        if !kept.iter().any(|(n, _)| *n == hit_line) {
            return None;
        }
        let last_n = kept.last()?.0;
        let header = header_for(first_n, last_n);
        let actual_sep = if last_n + 1 < tail_start {
            size("…")
        } else {
            0
        };
        let mut text = String::new();
        text.push_str(&header);
        text.push('\n');
        for (_, line) in &kept {
            text.push_str(line);
            text.push('\n');
        }
        Some((text, size(&header) + body_cost + actual_sep, last_n))
    };
    try_slice(block).or_else(|| {
        let hit_pos = block.iter().position(|(n, _)| *n == hit_line)?;
        (hit_pos > 0)
            .then(|| try_slice(&block[hit_pos..]))
            .flatten()
    })
}

/// `path`: the log, `None` when the output has no `log:` line.
fn finish(
    selected: String,
    path: Option<&Path>,
    exit: Exit,
    timeout: u64,
    run_output: &mut Option<RunOutput>,
    kind: SummaryKind,
) -> Result<String> {
    if let Some(data) = run_output {
        data.summary_kind = kind;
    }
    let Exit {
        code,
        timed_out,
        interrupted,
        ..
    } = exit;
    // A complete plain line already conveys the result. Keep the footer for
    // empty output, structured summaries, retained logs and abnormal exits.
    if code == 0
        && path.is_none()
        && matches!(kind, SummaryKind::Plain)
        && !timed_out
        && interrupted.is_none()
        && exit.signal.is_none()
        && !selected.trim().is_empty()
        && selected.lines().count() == 1
    {
        return Ok(selected.trim_end_matches(['\r', '\n']).to_owned());
    }
    let text = format!("{selected}{}", command_footer(path, &exit, timeout));
    if code == 0 {
        Ok(text)
    } else {
        // The child's output is never matched for a stats reason.
        Err(Error {
            message: text,
            code,
            reason: Some(if timed_out {
                "timeout"
            } else if interrupted.is_some() {
                "interrupted"
            } else {
                "command_failed"
            }),
            phase: None,
        })
    }
}

fn command_footer(path: Option<&Path>, exit: &Exit, timeout: u64) -> String {
    let code = exit.code;
    format!(
        "{}exit: {code}{}",
        path.map_or_else(String::new, |path| format!(
            "log: {}\n",
            crate::files::display(path)
        )),
        if exit.timed_out {
            let outcome = if exit.stopped_tree {
                "and was killed"
            } else {
                "(processes may still be running)"
            };
            format!(" (deadline exceeded)\ntimed out after {timeout}s {outcome}; for slow builds use --timeout N. For servers use bykit run --detach --name NAME -- <cmd> then bykit wait PORT")
        } else if let Some(signal) = exit.interrupted {
            let left = if exit.stopped_tree {
                ""
            } else {
                "; processes may still be running"
            };
            format!(" (interrupted by {}{left})", crate::signals::name(signal))
        } else if let Some(signal) = exit.signal {
            format!(" (signal {signal})")
        } else {
            String::new()
        }
    )
}

/// `text` without its trailing blank lines; the other lines stay as they are.
fn without_blank_end(mut text: String) -> String {
    let end = text.trim_end().len();
    if end == 0 {
        return String::new();
    }
    match text[end..].find('\n') {
        Some(at) => text.truncate(end + at + 1),
        None => text.push('\n'),
    }
    text
}

fn is_gh_log_command(args: &[String]) -> bool {
    let [program, run, rest @ ..] = args else {
        return false;
    };
    let gh = Path::new(program)
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            if cfg!(windows) {
                ["gh", "gh.exe", "gh.cmd"]
                    .iter()
                    .any(|candidate| name.eq_ignore_ascii_case(candidate))
            } else {
                name == "gh"
            }
        });
    if !gh || run != "run" {
        return false;
    }
    let rest = match rest {
        [flag, repo, rest @ ..]
            if matches!(flag.as_str(), "-R" | "--repo") && !repo.starts_with('-') =>
        {
            rest
        }
        [flag, rest @ ..] if flag.starts_with("--repo=") => rest,
        _ => rest,
    };
    let [view, rest @ ..] = rest else {
        return false;
    };
    if view != "view" {
        return false;
    }
    let mut flags = rest.iter().map(String::as_str);
    let (mut log, mut failed) = (false, false);
    while let Some(arg) = flags.next() {
        match arg {
            "--" => break,
            "-R" | "--repo" => {
                if flags.next().is_none_or(|repo| repo.starts_with('-')) {
                    return false;
                }
            }
            "--log" | "--log=true" => log = true,
            "--log=false" => log = false,
            "--log-failed" | "--log-failed=true" => failed = true,
            "--log-failed=false" => failed = false,
            _ => {}
        }
    }
    log || failed
}

fn gh_log_line(line: &str) -> Option<(&str, &str, &str)> {
    static TIMESTAMP: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let (job, rest) = line.trim_start_matches('\u{feff}').split_once('\t')?;
    let (step, rest) = rest.split_once('\t')?;
    if job.trim().is_empty()
        || step.trim().is_empty()
        || job.contains(['\r', '\n'])
        || step.contains(['\r', '\n'])
    {
        return None;
    }
    let rest = rest.trim_start_matches('\u{feff}');
    let stamp = TIMESTAMP.get_or_init(|| {
        regex::Regex::new(concat!(
            r"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}",
            r"(?:\.[0-9]{1,9})?(?:Z|[+-][0-9]{2}:[0-9]{2})(?: |\r?\z)"
        ))
        .expect("GitHub log timestamp")
    });
    let text = &rest[stamp.find(rest)?.end()..];
    Some((job, step, text.trim_start_matches('\u{feff}')))
}

/// Like `gh_log_line`, but the later lines of a message have no timestamp of their own: they
/// belong to the `current` job and step if they name the same ones.
fn gh_row<'a>(line: &'a str, current: Option<(&str, &str)>) -> Option<(&'a str, &'a str, &'a str)> {
    gh_log_line(line).or_else(|| {
        let (job, rest) = line.trim_start_matches('\u{feff}').split_once('\t')?;
        let (step, text) = rest.split_once('\t')?;
        (current? == (job, step)).then_some((job, step, text))
    })
}

const LOG_READ_BUF: usize = 64 * 1024;

enum LogReader<R: Read> {
    File(BufReader<R>),
    Utf16(BufReader<Utf16Log<BufReader<R>>>),
}

impl<R: Read> Read for LogReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::File(reader) => reader.read(buf),
            Self::Utf16(reader) => reader.read(buf),
        }
    }
}

impl<R: Read> BufRead for LogReader<R> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        match self {
            Self::File(reader) => reader.fill_buf(),
            Self::Utf16(reader) => reader.fill_buf(),
        }
    }

    fn consume(&mut self, amt: usize) {
        match self {
            Self::File(reader) => reader.consume(amt),
            Self::Utf16(reader) => reader.consume(amt),
        }
    }
}

fn open_log(path: &Path) -> std::io::Result<LogReader<fs::File>> {
    decode_log(fs::File::open(path)?)
}

/// `reader` from the start of the file. Its own position is shared with the result, not with
/// the command's redirect.
fn rewind(reader: &fs::File) -> std::io::Result<fs::File> {
    let mut file = reader.try_clone()?;
    file.seek(SeekFrom::Start(0))?;
    Ok(file)
}

pub(crate) fn snapshot_log(path: &Path) -> std::io::Result<impl BufRead> {
    let file = fs::File::open(path)?;
    let len = file.metadata()?.len();
    decode_log(file.take(len))
}

fn decode_log<R: Read>(source: R) -> std::io::Result<LogReader<R>> {
    let mut file = BufReader::with_capacity(LOG_READ_BUF, source);
    let order: fn([u8; 2]) -> u16 = match file.fill_buf()? {
        [0xff, 0xfe, ..] => u16::from_le_bytes,
        [0xfe, 0xff, ..] => u16::from_be_bytes,
        _ => return Ok(LogReader::File(file)),
    };
    file.consume(2);
    Ok(LogReader::Utf16(BufReader::with_capacity(
        LOG_READ_BUF,
        Utf16Log::new(file, order),
    )))
}

fn read_log(reader: &fs::File) -> std::io::Result<String> {
    let mut bytes = Vec::new();
    decode_log(rewind(reader)?)?.read_to_end(&mut bytes)?;
    Ok(log_text(bytes))
}

fn log_text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

fn decode_lossy_into<'a>(bytes: &'a [u8], buf: &'a mut String) -> &'a str {
    match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => {
            buf.clear();
            buf.reserve(bytes.len());
            for chunk in bytes.utf8_chunks() {
                buf.push_str(chunk.valid());
                if !chunk.invalid().is_empty() {
                    buf.push(char::REPLACEMENT_CHARACTER);
                }
            }
            buf.as_str()
        }
    }
}

struct Utf16Log<R> {
    reader: R,
    order: fn([u8; 2]) -> u16,
    pending_byte: Option<u8>,
    pending_unit: Option<u16>,
    utf8: [u8; 4],
    pending_bytes: std::ops::Range<usize>,
}

impl<R: BufRead> Utf16Log<R> {
    fn new(reader: R, order: fn([u8; 2]) -> u16) -> Self {
        Self {
            reader,
            order,
            pending_byte: None,
            pending_unit: None,
            utf8: [0; 4],
            pending_bytes: 0..0,
        }
    }

    fn unit(&mut self) -> std::io::Result<Option<u16>> {
        if let Some(unit) = self.pending_unit.take() {
            return Ok(Some(unit));
        }
        loop {
            let buf = match self.reader.fill_buf() {
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                result => result?,
            };
            if buf.is_empty() {
                return Ok(self.pending_byte.take().map(|_| 0xfffd));
            }
            if let Some(first) = self.pending_byte.take() {
                let second = buf[0];
                self.reader.consume(1);
                return Ok(Some((self.order)([first, second])));
            }
            if buf.len() >= 2 {
                let unit = (self.order)([buf[0], buf[1]]);
                self.reader.consume(2);
                return Ok(Some(unit));
            }
            let first = buf[0];
            self.reader.consume(1);
            self.pending_byte = Some(first);
        }
    }
}

impl<R: BufRead> Read for Utf16Log<R> {
    fn read(&mut self, output: &mut [u8]) -> std::io::Result<usize> {
        let mut written = 0;
        while written < output.len() {
            if !self.pending_bytes.is_empty() {
                let take = self.pending_bytes.len().min(output.len() - written);
                let start = self.pending_bytes.start;
                output[written..written + take].copy_from_slice(&self.utf8[start..start + take]);
                self.pending_bytes.start += take;
                written += take;
                continue;
            }
            if self.pending_unit.is_none()
                && self.pending_byte.is_none()
                && output.len() - written >= 4
            {
                let buf = match self.reader.fill_buf() {
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                    result => result?,
                };
                if buf.len() >= 2 {
                    let mut pos = 0;
                    while pos + 1 < buf.len() && output.len() - written >= 4 {
                        let unit = (self.order)([buf[pos], buf[pos + 1]]);
                        if unit < 0x80 {
                            output[written] = unit as u8;
                            written += 1;
                            pos += 2;
                        } else if !(0xd800..=0xdfff).contains(&unit) {
                            let ch = char::from_u32(u32::from(unit))
                                .unwrap_or(char::REPLACEMENT_CHARACTER);
                            written += ch.encode_utf8(&mut output[written..]).len();
                            pos += 2;
                        } else {
                            break;
                        }
                    }
                    if pos > 0 {
                        self.reader.consume(pos);
                        continue;
                    }
                }
            }
            let Some(unit) = self.unit()? else {
                return Ok(written);
            };
            let scalar = if (0xd800..=0xdbff).contains(&unit) {
                match self.unit()? {
                    Some(low @ 0xdc00..=0xdfff) => {
                        0x10000 + (u32::from(unit - 0xd800) << 10) + u32::from(low - 0xdc00)
                    }
                    other => {
                        self.pending_unit = other;
                        0xfffd
                    }
                }
            } else {
                u32::from(unit)
            };
            let ch = char::from_u32(scalar).unwrap_or(char::REPLACEMENT_CHARACTER);
            self.pending_bytes = 0..ch.encode_utf8(&mut self.utf8).len();
        }
        Ok(written)
    }
}

fn count_newlines(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&byte| byte == b'\n').count()
}

fn scan_log(reader: &fs::File, check_gh: bool) -> std::io::Result<(usize, bool)> {
    let mut log = decode_log(rewind(reader)?)?;
    if !check_gh {
        return Ok((count_log_lines(&mut log)?, false));
    }

    let mut total = 0;
    while let Some(line) = next_line(&mut log)? {
        let gh = gh_log_line(&strip_ansi(&line.start)).is_some();
        if line.rest.is_some() {
            skip_line(&mut log)?;
        }
        total += 1;
        if gh {
            return Ok((total + count_log_lines(&mut log)?, true));
        }
    }
    Ok((total, false))
}

/// Count lines from the current line boundary, including a final partial
/// line. Only the diagnostic pass needs to decode line contents.
fn count_log_lines(log: &mut impl BufRead) -> std::io::Result<usize> {
    let mut total = 0;
    let mut at_line_end = true;
    loop {
        let bytes = match log.fill_buf() {
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        let Some(&last) = bytes.last() else {
            return Ok(total + usize::from(!at_line_end));
        };
        total += count_newlines(bytes);
        at_line_end = last == b'\n';
        let consumed = bytes.len();
        log.consume(consumed);
    }
}

struct LogSection {
    first_line: usize,
    heading: String,
}

impl LogSection {
    fn new(first_line: usize, source: Option<(&str, &str)>) -> Self {
        let heading = match source {
            Some((job, step)) => format!("{} / {}:", short_label(job), short_label(step)),
            None => "(no job or step):".into(),
        };
        Self {
            first_line,
            heading,
        }
    }
}

fn short_label(label: &str) -> String {
    // Keep both ends and fingerprint the full label, including the omitted middle.
    const SIDE: usize = 31;
    let mut start = label.chars();
    let head: String = start.by_ref().take(SIDE).collect();
    if start.clone().nth(80 - SIDE).is_none() {
        return head + start.as_str();
    }
    let mut end = label.chars();
    for _ in 0..SIDE {
        end.next_back();
    }
    let hash = label.bytes().fold(0xcbf29ce484222325u64, |hash, b| {
        (hash ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("{head}…{hash:016x}…{}", &label[end.as_str().len()..])
}

/// The first part of a line.
struct LogLine {
    start: String,
    /// For `next_piece`, if the line may go on: bytes that were read but are not in `start`.
    rest: Option<Vec<u8>>,
}

fn next_line(log: &mut impl BufRead) -> std::io::Result<Option<LogLine>> {
    let mut held = Vec::new();
    let read = read_part(log, &mut held)?;
    if read == 0 {
        return Ok(None);
    }
    let (start, more) = take_piece(&mut held, read);
    Ok(Some(LogLine {
        start,
        rest: more.then_some(held),
    }))
}

/// The next part of a line, and whether the line may go on after it.
fn next_piece(log: &mut impl BufRead, held: &mut Vec<u8>) -> std::io::Result<(String, bool)> {
    let read = read_part(log, held)?;
    Ok(take_piece(held, read))
}

fn skip_line(log: &mut impl BufRead) -> std::io::Result<()> {
    let mut part = Vec::new();
    while read_part(log, &mut part)? == LINE_PART && !part.ends_with(b"\n") {
        part.clear();
    }
    Ok(())
}

fn read_part(log: &mut impl BufRead, part: &mut Vec<u8>) -> std::io::Result<usize> {
    let limit = LINE_PART as u64;
    log.by_ref().take(limit).read_until(b'\n', part)
}

/// Takes the text out of `held`, of which the last `read` bytes are new. A character or escape
/// sequence that is not complete yet stays there if the line may go on.
fn take_piece(held: &mut Vec<u8>, read: usize) -> (String, bool) {
    let ended = held.ends_with(b"\n");
    if ended {
        held.pop();
    }
    let more = !ended && read == LINE_PART;
    let end = if more { complete(held) } else { held.len() };
    let rest = held.split_off(end);
    let piece = std::mem::replace(held, rest);
    (log_text(piece), more)
}

pub(crate) fn log_evidence(
    paths: &[PathBuf],
    pattern: Option<&str>,
    query: Option<&str>,
    all: bool,
) -> Result<crate::paging::Body> {
    log_evidence_inner(paths, pattern, query, all, false)
}

pub(crate) fn log_evidence_cli(
    paths: &[PathBuf],
    pattern: Option<&str>,
    query: Option<&str>,
    all: bool,
) -> Result<crate::paging::Body> {
    log_evidence_inner(paths, pattern, query, all, true)
}

/// The log files `paths` name: files as given, and the `.log` files directly in directories.
fn log_files(paths: &[PathBuf]) -> Result<std::collections::BTreeSet<PathBuf>> {
    let mut files = std::collections::BTreeSet::new();
    for path in paths {
        let metadata = std::fs::metadata(path).map_err(|e| {
            let place = if e.kind() == std::io::ErrorKind::NotFound {
                crate::files::looked_in(path)
            } else {
                String::new()
            };
            failed(format!("{}: {e}{place}", crate::files::display(path)))
        })?;
        if metadata.is_file() {
            files.insert(path.clone());
        } else if metadata.is_dir() {
            for entry in std::fs::read_dir(path)? {
                let entry = entry?;
                let path = entry.path();
                if entry.file_type()?.is_file()
                    && path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("log"))
                {
                    files.insert(path);
                }
            }
        } else {
            return Err(input(format!(
                "{}: expected a log file or directory",
                crate::files::display(path)
            )));
        }
    }
    if files.is_empty() {
        return Err(input("no log files in the selected paths"));
    }
    Ok(files)
}

/// Scan every chunk of a physical line without retaining the entire line.
fn each_log_line(
    log: &mut impl BufRead,
    ranker: &mut crate::log_query::Ranker,
) -> std::io::Result<()> {
    let mut plain = String::new();
    while let Some(LogLine { start, rest }) = next_line(log)? {
        let text = strip_ansi_into(&start, &mut plain);
        if let Some(mut held) = rest {
            ranker.long_line(text, || {
                let (piece, more) = next_piece(log, &mut held)?;
                Ok((strip_ansi(&piece).into_owned(), more))
            })?;
        } else {
            ranker.line(text.strip_suffix('\r').unwrap_or(text));
        }
    }
    Ok(())
}

fn log_query(paths: &[PathBuf], query: &str, stdin: bool) -> Result<crate::paging::Body> {
    let mut ranker = crate::log_query::Ranker::new(query)?;
    if stdin {
        // Only CLI stdin needs a replay buffer. Files (including MCP inputs) stay read-only.
        let mut replay = tempfile::spooled_tempfile(8 * 1024 * 1024);
        std::io::copy(&mut std::io::stdin().lock(), &mut replay)?;
        for scoring in [false, true] {
            if scoring {
                ranker.start_scoring();
            }
            replay.rewind()?;
            ranker.file("stdin".into());
            each_log_line(&mut BufReader::new(&mut replay), &mut ranker)?;
        }
    } else {
        let files = log_files(paths)?;
        for scoring in [false, true] {
            if scoring {
                ranker.start_scoring();
            }
            for path in &files {
                let name = crate::files::display(path);
                ranker.file(name.clone());
                open_log(path)
                    .and_then(|mut log| each_log_line(&mut log, &mut ranker))
                    .map_err(|e| failed(format!("{name}: {e}")))?;
            }
        }
    }
    Ok(ranker.finish())
}

/// `[warn] permissions: denied` of `[warn] permissions: denied user=7 stack=["…"]`. None if
/// less than two words are before the first field: then the message is in a field itself.
fn message_before_fields(line: &str) -> Option<&str> {
    static FIELD: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let field = FIELD.get_or_init(|| {
        regex::Regex::new(r"(?-u)[ \t]+[A-Za-z_][A-Za-z0-9_.-]*=").expect("log field")
    });
    let message = &line[..field.find(line)?.start()];
    let words = message
        .split(|c: char| !c.is_alphabetic())
        .filter(|word| word.chars().nth(1).is_some());
    (words.take(2).count() == 2).then_some(message)
}

/// Ignore only log metadata when comparing diagnostics. Keep the keys and separators so a
/// trace ID cannot match a request ID, and a missing field cannot match a populated one.
/// The text we print is always the original first hit.
fn diagnostic_key(line: &str) -> std::borrow::Cow<'_, str> {
    use std::borrow::Cow;
    static METADATA: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    if !line.contains([':', '=']) {
        return Cow::Borrowed(line);
    }
    let metadata = METADATA.get_or_init(|| {
        regex::Regex::new(concat!(
            r#"(?i-u)(?:^[ \t]*\[?|(?:^|[ \t\[,{])"?(?:ts|time|timestamp)"?[=:][ \t]*"?)"#,
            r"((?:[0-9]{4}-[0-9]{2}-[0-9]{2}[T ])?[0-9]{2}:[0-9]{2}:[0-9]{2}",
            r"(?:[.,][0-9]+)?(?:Z|[+-][0-9]{2}:?[0-9]{2})?)",
            r#"|(?:^|[ \t\[,{])"?(?:request|req|trace|span|correlation)[_-]?id"?[=:][ \t]*"?([a-z0-9_-]+)"#,
        ))
        .expect("diagnostic metadata")
    });
    let mut key = String::new();
    let mut start = 0;
    for fields in metadata.captures_iter(line) {
        let value = if let Some(id) = fields.get(2) {
            // A field such as request_id=missing can be the failure itself.
            let bytes = id.as_str().as_bytes();
            if !bytes.iter().any(u8::is_ascii_digit)
                && !(bytes.len() >= 8 && bytes.iter().all(u8::is_ascii_hexdigit))
            {
                continue;
            }
            id
        } else {
            fields.get(1).unwrap()
        };
        // Don't replace part of a path, compound value or other longer token.
        if !matches!(
            line.as_bytes().get(value.end()),
            None | Some(b' ' | b'\t' | b']' | b'}' | b',' | b'"')
        ) {
            continue;
        }
        key.push_str(&line[start..value.start()]);
        key.push('\0');
        start = value.end();
    }
    if start == 0 {
        return Cow::Borrowed(line);
    }
    key.push_str(&line[start..]);
    Cow::Owned(key)
}

struct LogHit {
    text: String,
    count: usize,
    last: usize,
}

fn log_evidence_inner(
    paths: &[PathBuf],
    pattern: Option<&str>,
    query: Option<&str>,
    all: bool,
    allow_stdin: bool,
) -> Result<crate::paging::Body> {
    const MAX_HITS: usize = 2_000;
    if pattern.is_some() && query.is_some() {
        return Err(input("match and query are mutually exclusive; choose one"));
    }
    let stdin = allow_stdin && paths.iter().any(|path| path.as_os_str() == "-");
    if stdin && paths.len() > 1 {
        return Err(input("`-` (stdin) cannot be combined with other paths"));
    }
    if let Some(query) = query {
        return log_query(paths, query, stdin);
    }
    let pattern = pattern
        .map(regex::Regex::new)
        .transpose()
        .map_err(|e| input(format!("regex parse error: {e}")))?;
    let compact = !all && pattern.is_none();
    let mut hits = Vec::new();
    if stdin {
        let mut stdin = std::io::stdin().lock();
        log_evidence_reader(
            &mut stdin,
            "stdin",
            pattern.as_ref(),
            &mut hits,
            MAX_HITS,
            compact,
        )
        .map_err(|e| failed(format!("stdin: {e}")))?;
    } else {
        for path in &log_files(paths)? {
            log_evidence_file(path, pattern.as_ref(), &mut hits, MAX_HITS, compact)
                .map_err(|e| failed(format!("{}: {e}", crate::files::display(path))))?;
            if hits.len() > MAX_HITS {
                break;
            }
        }
    }
    let clipped = hits.len() > MAX_HITS;
    hits.truncate(MAX_HITS);
    let total = hits.iter().map(|hit| hit.count).sum();
    let mut lines: Vec<_> = hits
        .into_iter()
        .map(|hit| {
            if hit.count > 1 {
                format!("{}  (×{}, last line {})", hit.text, hit.count, hit.last)
            } else {
                hit.text
            }
        })
        .collect();
    let partial =
        clipped.then(|| format!("stopped after {MAX_HITS} results; narrow the paths or --match"));
    if let Some(note) = partial.as_ref().filter(|_| all) {
        lines.insert(0, format!("({note})"));
    }
    Ok(crate::paging::Body {
        text: if lines.is_empty() {
            "no diagnostic lines".into()
        } else {
            lines.join("\n")
        },
        total: Some(total),
        summary: Some(crate::search::plural(total, "diagnostic line")),
        partial,
        ..Default::default()
    })
}

fn log_evidence_file(
    path: &Path,
    pattern: Option<&regex::Regex>,
    hits: &mut Vec<LogHit>,
    limit: usize,
    compact: bool,
) -> std::io::Result<()> {
    let mut input = open_log(path)?;
    let name = crate::files::display(path);
    log_evidence_reader(&mut input, &name, pattern, hits, limit, compact)
}

fn log_evidence_reader(
    input: &mut impl BufRead,
    name: &str,
    pattern: Option<&regex::Regex>,
    hits: &mut Vec<LogHit>,
    limit: usize,
    compact: bool,
) -> std::io::Result<()> {
    // Group before the cap, separately per file. A flood of one diagnostic must not stop
    // the scan before the next distinct failure. Only compare whole states: two clipped
    // excerpts can be identical with different details outside the window.
    let mut groups = std::collections::HashMap::<String, usize>::new();
    let mut record = |number, hit: Entry| {
        if hit.tier.is_none() || pattern.is_some_and(|p| !p.is_match(&hit.text)) {
            return false;
        }
        if compact && !hit.text.starts_with('…') && hit.text.chars().nth(LINE_CHARS - 1).is_none()
        {
            let key = diagnostic_key(&hit.text);
            if let Some(&index) = groups.get(key.as_ref()) {
                hits[index].count += 1;
                hits[index].last = number;
                return false;
            }
            groups.insert(key.into_owned(), hits.len());
        }
        hits.push(LogHit {
            text: format!("{name}:{number}: {}", hit.text),
            count: 1,
            last: number,
        });
        hits.len() > limit
    };
    let mut number = 0usize;
    let ascii_prefilter = ascii_hit_prefilter();
    let mut utf8_buf = String::new();
    let mut stripped_buf = String::new();
    let mut lower_buf = Vec::with_capacity(LINE_PART);
    loop {
        let consumed = {
            let available = match input.fill_buf() {
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                result => result?,
            };
            if available.is_empty() {
                break;
            }
            // Any complete line within LINE_PART bytes has no continuation piece (`rest = None`).
            let window = &available[..available.len().min(LINE_PART)];
            if let Some(last_nl) = window.iter().rposition(|&b| b == b'\n') {
                let chunk = &window[..=last_nl];
                let decoded = decode_lossy_into(chunk, &mut utf8_buf);
                let text = strip_ansi_into(decoded, &mut stripped_buf);
                let bytes = text.as_bytes();
                let prefilter = if bytes.is_ascii() {
                    ascii_prefilter
                } else {
                    utf8_hit_prefilter()
                };
                lower_buf.resize(bytes.len(), 0);
                for (dst, &src) in lower_buf.iter_mut().zip(bytes) {
                    *dst = src.to_ascii_lowercase();
                }
                let mut cursor = 0usize;
                while cursor < bytes.len() {
                    let Some(found) = prefilter.find(&lower_buf[cursor..]) else {
                        number += count_newlines(&bytes[cursor..]);
                        break;
                    };
                    let match_at = cursor + found.start();
                    let line_start = bytes[cursor..match_at]
                        .iter()
                        .rposition(|&b| b == b'\n')
                        .map_or(cursor, |rel| cursor + rel + 1);
                    number += count_newlines(&bytes[cursor..line_start]) + 1;
                    let line_end = bytes[match_at..]
                        .iter()
                        .position(|&b| b == b'\n')
                        .map_or(bytes.len(), |rel| match_at + rel);
                    let line = &text[line_start..line_end];
                    let mut scan = LineScan::new("", false);
                    for hit in with_late_match(scan.push(line, true), line, pattern) {
                        if record(number, hit) {
                            return Ok(());
                        }
                    }
                    cursor = (line_end + 1).min(bytes.len());
                }
                Some(chunk.len())
            } else {
                None
            }
        };
        if let Some(consumed) = consumed {
            input.consume(consumed);
            continue;
        }
        // Fallback for lines >= LINE_PART, lines crossing a buffer refill without '\n',
        // or a final line without a trailing '\n'.
        let Some(LogLine { start, mut rest }) = next_line(input)? else {
            break;
        };
        number += 1;
        let mut scan = LineScan::new("", false);
        let mut piece = start;
        let whole = rest.is_none();
        loop {
            let stripped = strip_ansi_into(&piece, &mut stripped_buf);
            let mut hits = scan.push(stripped, rest.is_none());
            if whole {
                hits = with_late_match(hits, stripped, pattern);
            }
            for hit in hits {
                if record(number, hit) {
                    return Ok(());
                }
            }
            let Some(held) = &mut rest else { break };
            let (next, more) = next_piece(input, held)?;
            piece = next;
            if !more {
                rest = None;
            }
        }
    }
    Ok(())
}

/// The hits of a whole line. If the pattern matches none of their texts but the line itself,
/// outside the parts that print, the part around this match takes their place.
fn with_late_match(hits: Vec<Entry>, line: &str, pattern: Option<&regex::Regex>) -> Vec<Entry> {
    let Some(pattern) = pattern.filter(|p| !hits.iter().any(|hit| p.is_match(&hit.text))) else {
        return hits;
    };
    let Some(tier) = hits.first().and_then(|hit| hit.tier) else {
        return hits;
    };
    let late = line
        .split('\r')
        .find_map(|state| Some(around(state, pattern.find(state)?.end(), false).0))
        .filter(|text| pattern.is_match(text));
    late.map_or(hits, |text| {
        vec![Entry {
            tier: Some(tier),
            text,
            later: false,
        }]
    })
}

/// Where a character or escape sequence starts that `bytes` has only the first part of, or else
/// the length. A first part of more than `ESCAPE_MAX` bytes counts as text.
fn complete(bytes: &[u8]) -> usize {
    static UNFINISHED: std::sync::OnceLock<regex::bytes::Regex> = std::sync::OnceLock::new();
    // The first parts of the sequences that `strip_ansi` removes.
    let unfinished = UNFINISHED.get_or_init(|| {
        regex::bytes::Regex::new(concat!(
            r"(?-u)\x1b(?:\[[0-?]*[ -/]*",
            r"|\][^\x00-\x1f]*\x1b?|[ -/]*)\z",
        ))
        .expect("unfinished escape")
    });
    let escape = unfinished.find(bytes).map(|found| found.start());
    if let Some(start) = escape.filter(|start| bytes.len() - start <= ESCAPE_MAX) {
        return start;
    }
    (bytes.len().saturating_sub(3)..bytes.len())
        .find(|&at| {
            let length = match bytes[at] {
                0xc2..=0xdf => 2,
                0xe0..=0xef => 3,
                0xf0..=0xf4 => 4,
                _ => 1,
            };
            at + length > bytes.len()
        })
        .unwrap_or(bytes.len())
}

struct Entry {
    /// Of a hit. `None` is context.
    tier: Option<usize>,
    text: String,
    /// A hit after the first one of its state.
    later: bool,
}

/// Finds the hits in a line, of which it gets one part after the other. Carriage returns
/// separate the states of a line that a program redraws; each state is read like a line of its
/// own (the `\r` of a CRLF only adds an empty one), and the same state again in a line is no new
/// hit. A hit that `shown`, the part of the line that prints anyway, has as well is left out.
/// Both texts have no escapes.
///
/// A state that ends while less than `LINE_PART` bytes of it wait is checked as a whole. Of a
/// longer one, only the end stays in memory. `OVERLAP` bytes before each checked part and after
/// it are context for its matches and for the text to show.
struct LineScan<'a> {
    gh: bool,
    shown: std::str::Split<'a, char>,
    /// Hashes of the states with hits.
    seen: std::collections::HashSet<u64>,
    /// The end of a state that is not complete yet.
    waiting: String,
    pending: Vec<Entry>,
    state: StateScan,
}

#[derive(Default)]
enum PassSuffix {
    #[default]
    None,
    Dot,
    TwoDots,
    Dots,
    Space,
    O,
    Ok,
}

impl PassSuffix {
    fn push(&mut self, text: &str) {
        use PassSuffix::*;
        for ch in text.chars() {
            *self = match (&*self, ch) {
                (Dot, '.') => TwoDots,
                (TwoDots | Dots, '.') => Dots,
                (_, '.') => Dot,
                (Dots | Space, 'o') => O,
                (O, 'k') => Ok,
                (Dots | Space, ch) if ch.is_whitespace() => Space,
                (Ok, ch) if ch.is_whitespace() => Ok,
                _ => None,
            };
        }
    }
}

#[derive(Default)]
struct StateScan {
    suffix: PassSuffix,
    test_line: bool,
    /// The text to check is not the start of the state.
    cut: bool,
    /// No text in this state is a hit.
    skip: bool,
    /// Byte up to which the text was checked, and byte up to which a hit's window shows it.
    checked: usize,
    covered: usize,
    /// Whether there was a strong hit, and how many windows show one.
    strong: bool,
    windows: usize,
    /// The first weak hit, for a state without strong ones. Empty if it prints anyway.
    weak: Option<String>,
}

impl<'a> LineScan<'a> {
    fn new(shown: &'a str, gh: bool) -> Self {
        Self {
            gh,
            shown: shown.split('\r'),
            seen: std::collections::HashSet::new(),
            waiting: String::new(),
            pending: Vec::new(),
            state: StateScan::default(),
        }
    }

    /// The new hits after one more part of the line.
    fn push(&mut self, piece: &str, last: bool) -> Vec<Entry> {
        let mut hits = Vec::new();
        let mut rest = piece;
        while let Some((end, next)) = rest.split_once('\r') {
            self.end_state(end, &mut hits);
            rest = next;
        }
        if last {
            self.end_state(rest, &mut hits);
            return hits;
        }
        self.waiting.push_str(rest);
        if self.state.test_line {
            self.state.suffix.push(rest);
        }
        if self.waiting.len() >= LINE_PART {
            let mut text = std::mem::take(&mut self.waiting);
            if !self.state.cut && text.trim_start().starts_with("test ") {
                self.state.test_line = true;
                self.state.suffix.push(&text);
            }
            // So the end of this part never matches as the end of the state.
            text.push('…');
            if self.state.test_line {
                let mut pending = std::mem::take(&mut self.pending);
                self.check(&text, false, &mut pending);
                self.pending = pending;
            } else {
                self.check(&text, false, &mut hits);
            }
            text.pop();
            let state = &mut self.state;
            state.cut = true;
            if !state.skip {
                let unused = char_start(&text, state.checked - OVERLAP);
                text.drain(..unused);
                state.checked -= unused;
                state.covered = state.covered.saturating_sub(unused);
                self.waiting = text;
            }
        }
        hits
    }

    fn end_state(&mut self, end: &str, hits: &mut Vec<Entry>) {
        if self.waiting.is_empty() && !self.state.cut {
            self.check(end, true, hits);
        } else {
            if self.state.test_line {
                self.state.suffix.push(end);
            }
            if !matches!(self.state.suffix, PassSuffix::Ok) {
                self.waiting.push_str(end);
                let text = std::mem::take(&mut self.waiting);
                hits.append(&mut self.pending);
                self.check(&text, true, hits);
            } else {
                self.waiting.clear();
                self.pending.clear();
            }
        }
        self.state = StateScan::default();
    }

    /// Checks more of a state. If `text` is not its end, a match in the last `OVERLAP` bytes
    /// waits for the text after it.
    fn check(&mut self, text: &str, last: bool, hits: &mut Vec<Entry>) {
        let state = &mut self.state;
        if state.skip {
            return;
        }
        let end = if last {
            text.len()
        } else {
            char_start(text, text.len() - OVERLAP)
        };
        let mut from = state.checked;
        if !state.cut {
            let hit: fn(&str) -> Option<(usize, usize)> = if self.gh { gh_hit } else { find_hit };
            let visible = self.shown.next().unwrap_or_default();
            let found = hit(text).filter(|(_, at)| *at <= end);
            if let Some((tier, at)) = found {
                let printed = hit(visible) == found && (!self.gh || visible.starts_with(text));
                if !printed && last && !first_time(&mut self.seen, text) {
                    return;
                }
                let (window, covered) = if printed {
                    // The visible part can end with a part of an escape.
                    let same = text.char_indices().zip(visible.chars());
                    let same = same.take_while(|((_, a), b)| a == b);
                    let end = same.last().map_or(0, |((at, a), _)| at + a.len_utf8());
                    (String::new(), end)
                } else {
                    around(text, at, false)
                };
                if tier == 0 {
                    state.strong = true;
                    state.covered = covered;
                    from = at;
                    if !printed {
                        state.windows = 1;
                        hits.push(Entry {
                            tier: Some(0),
                            text: window,
                            later: false,
                        });
                    }
                } else {
                    state.weak = Some(window);
                }
            } else if !last {
                let start = text.trim_start();
                state.skip = is_passing(text)
                    || (self.gh
                        && (start.starts_with("##[group]") || start.starts_with("##[endgroup]")));
                if state.skip {
                    return;
                }
            }
        }
        if (state.cut || state.strong) && state.covered < text.len() && state.windows < MAX_WINDOWS
        {
            for found in strong_hits(text, from) {
                if found.end() > end || state.windows == MAX_WINDOWS {
                    break;
                }
                from = found.end();
                if from > state.covered {
                    let (window, covered) = around(text, from, state.cut);
                    hits.push(Entry {
                        tier: Some(0),
                        text: window,
                        later: state.strong,
                    });
                    state.strong = true;
                    state.covered = covered;
                    state.windows += 1;
                }
            }
        }
        if state.cut && !state.strong && state.weak.is_none() {
            let found = weak_hit(text, state.checked).filter(|at| *at <= end);
            state.weak = found.map(|at| around(text, at, true).0);
        }
        if last {
            let weak = state.weak.take().filter(|window| !window.is_empty());
            if let Some(window) = weak.filter(|_| !state.strong) {
                hits.push(Entry {
                    tier: Some(1),
                    text: window,
                    later: false,
                });
            }
        } else {
            state.checked = from.max(char_start(text, end - OVERLAP));
        }
    }
}

/// Whether `state` is not in `seen` yet. Beyond `MAX_STATES`, every state counts as new.
fn first_time(seen: &mut std::collections::HashSet<u64>, state: &str) -> bool {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    state.hash(&mut hasher);
    let hash = hasher.finish();
    if seen.len() < MAX_STATES {
        seen.insert(hash)
    } else {
        !seen.contains(&hash)
    }
}

/// The start of the character that byte `at` of `text` is in.
fn char_start(text: &str, mut at: usize) -> usize {
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// The first `count` characters of `text`.
fn first_chars(text: &str, count: usize) -> &str {
    text.char_indices()
        .nth(count)
        .map_or(text, |(end, _)| &text[..end])
}

fn gh_hit(line: &str) -> Option<(usize, usize)> {
    let text = line.trim_start();
    if text.starts_with("##[error]") {
        return Some((0, line.len() - text.len() + "##[error]".len()));
    }
    if let Some(title) = text.strip_prefix("##[group]") {
        let title = title.trim_start();
        if title.starts_with("Run ") {
            return None;
        }
        return find_hit(title)
            .filter(|(tier, _)| *tier == 0)
            .map(|(tier, end)| (tier, line.len() - title.len() + end));
    }
    if text.starts_with("##[endgroup]") {
        return None;
    }
    find_hit(line)
}

/// The part of `text` to show for a hit that ends at byte `end`: the start if the hit is in it
/// and `text` is not `cut` there, otherwise the text around the hit, with `…` for what is left
/// out on either side. Also the byte where that part ends.
fn around(text: &str, end: usize, cut: bool) -> (String, usize) {
    let head = first_chars(text, LINE_CHARS);
    if !cut && end <= head.len() {
        return (head.to_owned(), head.len());
    }
    let start = text[..end]
        .char_indices()
        .rev()
        .nth(BEFORE_HIT - 1)
        .map_or(0, |(at, _)| at);
    let shown = first_chars(&text[start..], LINE_CHARS - 2);
    let stop = start + shown.len();
    let more = if stop < text.len() { "…" } else { "" };
    (format!("…{shown}{more}"), stop)
}

/// What a line without a hit shows: the last state with any text in its first part.
fn last_state(line: &str) -> String {
    let mut states = line.rsplit('\r');
    let state = states.find(|state| !state.trim().is_empty());
    state.unwrap_or_default().chars().take(LINE_CHARS).collect()
}

const TAIL_LINES: usize = 8;
/// A successful output without diagnostics this small prints whole.
const SMALL_LINES: usize = 40;
const SMALL_CHARS: usize = 2000;
/// Most characters of each of the last lines.
const TAIL_CHARS: usize = 200;
/// Most characters of any other line, and how many of them come before the end of a hit that
/// the first ones do not reach.
const LINE_CHARS: usize = 300;
const BEFORE_HIT: usize = 120;
/// Most strong hits shown of one state, each with the text around it.
const MAX_WINDOWS: usize = 10;
/// Most states of one line that are compared to find repeated ones.
const MAX_STATES: usize = 10_000;
/// Bytes of a long line that are read at once.
const LINE_PART: usize = 32 * 1024;
/// Most bytes of an unfinished escape sequence that wait for the next part of the line.
const ESCAPE_MAX: usize = 4 * 1024;
/// More than a match, or the text to show on either side of it, needs.
const OVERLAP: usize = 2 * 1024;
/// Logs larger than this skip the runner summaries and use the streaming generic path.
const RUNNER_LOG_MAX: u64 = 64 * 1024 * 1024;
const MAX_BLOCKS: usize = 400;
/// Folded hits that still print as bare lines, per folded group.
const MAX_VARIANTS: usize = 5;

/// 0 = a line that states a failure; 1 = a line that only mentions one; None = neither.
pub(crate) fn hit_tier(line: &str) -> Option<usize> {
    find_hit(line).map(|(tier, _)| tier)
}

const ASCII_HIT_NEEDLES: [&str; 16] = [
    "error",
    "fail",
    "fatal",
    "exception",
    "panicked",
    "panic: ",
    "traceback",
    "baseline",
    "deadline",
    "timed out",
    "not ok",
    "regression",
    "increase",
    "exit",
    "\"success\":",
    "\"ok\":",
];

const UTF8_HIT_NEEDLES: [&str; 20] = [
    "error",
    "fail",
    "fatal",
    "exception",
    "panicked",
    "panic: ",
    "traceback",
    "baseline",
    "deadline",
    "timed out",
    "not ok",
    "regression",
    "increase",
    "exit",
    "\"success\":",
    "\"ok\":",
    "✖",
    "✗",
    "\u{017f}",
    "\u{212a}",
];

/// Every ASCII branch of `strong_hits` and `weak_hit` requires at least one of these
/// 4+ byte lowercase substrings after ASCII-lowercasing the haystack. Using
/// `MatchKind::LeftmostFirst` enables `aho-corasick`'s 4-byte SIMD Teddy prefilter.
fn ascii_hit_prefilter() -> &'static aho_corasick::AhoCorasick {
    static PREFILTER: std::sync::OnceLock<aho_corasick::AhoCorasick> = std::sync::OnceLock::new();
    PREFILTER.get_or_init(|| {
        aho_corasick::AhoCorasick::builder()
            .match_kind(aho_corasick::MatchKind::LeftmostFirst)
            .build(ASCII_HIT_NEEDLES)
            .expect("ascii hit prefilter")
    })
}

/// Full prefilter for chunks containing non-ASCII bytes, including the cross symbols
/// and the two non-ASCII code points whose Unicode simple case-folding maps to `s` or `k`.
fn utf8_hit_prefilter() -> &'static aho_corasick::AhoCorasick {
    static PREFILTER: std::sync::OnceLock<aho_corasick::AhoCorasick> = std::sync::OnceLock::new();
    PREFILTER.get_or_init(|| {
        aho_corasick::AhoCorasick::builder()
            .match_kind(aho_corasick::MatchKind::LeftmostFirst)
            .build(UTF8_HIT_NEEDLES)
            .expect("utf8 hit prefilter")
    })
}

fn may_have_hit(line: &str) -> bool {
    let bytes = line.as_bytes();
    let prefilter = if bytes.is_ascii() {
        ascii_hit_prefilter()
    } else {
        utf8_hit_prefilter()
    };
    if bytes.len() <= 512 {
        let mut buf = [0u8; 512];
        for (dst, &src) in buf.iter_mut().zip(bytes) {
            *dst = src.to_ascii_lowercase();
        }
        return prefilter.is_match(&buf[..bytes.len()]);
    }
    let mut lowered = vec![0u8; bytes.len()];
    for (dst, &src) in lowered.iter_mut().zip(bytes) {
        *dst = src.to_ascii_lowercase();
    }
    prefilter.is_match(&lowered)
}

/// The tier of the first strong hit, or else of the first weak one, and the byte it ends at.
fn find_hit(line: &str) -> Option<(usize, usize)> {
    if !may_have_hit(line) {
        return None;
    }
    if is_passing(line) {
        return None;
    }
    if let Some(first) = strong_hits(line, 0).next() {
        return Some((0, first.end()));
    }
    weak_hit(line, 0).map(|end| (1, end))
}

/// Fast exact equivalent of `passing().is_match(line)` without scanning the full line
/// or compiling the regex in the common ASCII case.
fn is_passing(line: &str) -> bool {
    let trimmed = line.trim_start();
    if let Some(rest) = trimmed.strip_prefix("ok") {
        if rest.chars().next().is_some_and(char::is_whitespace) {
            return true;
        }
    } else if trimmed.starts_with(['✔', '✓', '√']) {
        return true;
    } else if let Some(rest) = trimmed.strip_prefix("PASS") {
        match rest.as_bytes().first() {
            None => return true,
            Some(&b) if b.is_ascii() => {
                if !(b.is_ascii_alphanumeric() || b == b'_') {
                    return true;
                }
            }
            Some(_) => {
                if passing().is_match(line) {
                    return true;
                }
            }
        }
    }
    line.trim_end()
        .strip_suffix("ok")
        .is_some_and(|before| before.trim_end().ends_with("..."))
}

/// A passing test line never counts, whatever its name says ("handles error path").
fn passing() -> &'static regex::Regex {
    static PASSING: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    PASSING.get_or_init(|| {
        regex::Regex::new(r"^\s*(?:ok\s|✔|✓|√|PASS\b)|\.\.\.\s*ok\s*$").expect("passing pattern")
    })
}

/// The strong hits from byte `from` on. The text before it is only their context.
fn strong_hits(line: &str, from: usize) -> impl Iterator<Item = regex::Match<'_>> {
    use regex::Regex;
    use std::sync::OnceLock;
    static STRONG: OnceLock<Regex> = OnceLock::new();
    static STRONG_CASED: OnceLock<Regex> = OnceLock::new();
    let strong = STRONG.get_or_init(|| {
        Regex::new(concat!(
            r#"(?i)above baseline|"exitCode":\s*[1-9]|"success":\s*false|"ok":\s*false"#,
            r#"|"status":\s*"(?:failed|failure|error)"|error TS\d+|error\[E\d+\]|panicked at"#,
            r#"|^\s*(?:error|fatal)(?:\[|:)|✖|✗|exit(?:ed with)? code [1-9]"#,
            r#"|command failed|deadline exceeded|timed out|\(baseline \d+|error: test failed"#,
            r#"|^\s*not ok\b|ℹ fail [1-9]|^\s*failures:\s*$"#,
            r#"|(?:\blevel=|"level":\s*"?)(?:error|fatal)\b"#,
            // A nonzero count of failures; the optional word is a known qualifier only, so
            // "case 1 handles error" or "1328 baselined errors" is not a count of failures.
            r#"|\b[1-9]\d*\s+(?:(?:type|test|tests|new|lint|build|compile|suites?)\s+)?(?:regressions?|failed|failures?|errors?|increases)\b"#,
        ))
        .expect("strong pattern")
    });
    // Case matters for these: "FAIL"/"FAILED" markers and exception names. An exception
    // name counts only at line start, after optional indentation or pytest's `E   ` gutter,
    // so "TypeError: … not subscriptable" is kept while a mid-line "…Error" is not a hit.
    let strong_cased = STRONG_CASED.get_or_init(|| {
        Regex::new(concat!(
            r"\bFAIL(?:ED)?\b|^(?:FAIL|ERROR): |Traceback \(most recent call last\)",
            r"|\[(?:ERROR|FATAL)\]|\b\d{2}:\d{2}:\d{2}\S*\s+\[?(?:ERROR|FATAL)\]?(?:\s|:|$)",
            r"|^panic: |^\s*(?:E\s+)?(?:Uncaught\s+)?[\w.]*(?:Error|Exception)(?:\s*\[\w+\])?:\s",
        ))
        .expect("cased strong pattern")
    });
    let patterns = [strong, strong_cased];
    let mut found = patterns.map(|pattern| pattern.find_at(line, from));
    let mut at = from;
    std::iter::from_fn(move || {
        for (pattern, next) in patterns.iter().zip(&mut found) {
            if next.is_some_and(|m| m.start() < at) {
                *next = pattern.find_at(line, at);
            }
        }
        let first = found.into_iter().flatten().min_by_key(|m| m.start())?;
        at = first.end();
        Some(first)
    })
}

/// The byte where the first weak hit from byte `from` on ends.
fn weak_hit(line: &str, from: usize) -> Option<usize> {
    use regex::Regex;
    use std::sync::OnceLock;
    static WEAK: OnceLock<Regex> = OnceLock::new();
    static ZERO: OnceLock<Regex> = OnceLock::new();
    let weak = WEAK.get_or_init(|| {
        Regex::new(r"(?i)\b(?:error|errors|fail|failed|failure|failures)\b").expect("weak pattern")
    });
    let zero = ZERO.get_or_init(|| {
        Regex::new(concat!(
            r"(?i)\b0\s+(?:\w+\s+)?(?:errors?|failed|failures?|regressions?)\b",
            r"|\bno (?:new )?(?:errors|failures|findings)\b",
            r"|\berror (?:handling|messages?|codes?|states?|boundar(?:y|ies)|paths?)(?:$|[\s.,;)\]])",
        ))
        .expect("zero pattern")
    });
    let first = weak.find_at(line, from)?;
    let mut harmless = zero.find_iter(line).peekable();
    if harmless.peek().is_none() {
        return Some(first.end());
    }
    // A harmless phrase clears a whole line, but in a long one only its own words: the text
    // after the visible part must not hide a mention in that part, or the other way round.
    line.chars().nth(LINE_CHARS)?;
    weak.find_iter(line)
        .filter(|word| word.start() >= from)
        .find(|word| {
            while harmless.next_if(|m| m.end() <= word.start()).is_some() {}
            harmless.peek().is_none_or(|m| word.end() <= m.start())
        })
        .map(|word| word.end())
}

#[cfg(test)]
mod tests {
    use super::{
        complete, count_log_lines, gh_hit, gh_log_line, next_line, next_piece, skip_line,
        strip_ansi, LineScan, ESCAPE_MAX, LINE_PART, MAX_WINDOWS, OVERLAP, TYPICAL_LOG_LINE,
    };

    #[test]
    fn the_typical_log_line_costs_what_the_spec_says() {
        assert_eq!(crate::runners::tokens(TYPICAL_LOG_LINE), 17);
    }

    #[test]
    fn line_count_matches_the_diagnostic_reader() {
        let long = vec![b'x'; LINE_PART * 2 + 1];
        for input in [
            &b""[..],
            b"a",
            b"\n",
            b"start\r\n\npartial",
            b"start\n\xff\n",
            &long,
        ] {
            let mut reader = std::io::BufReader::with_capacity(7, input);
            let mut expected = 0;
            while let Some(line) = next_line(&mut reader).unwrap() {
                if line.rest.is_some() {
                    skip_line(&mut reader).unwrap();
                }
                expected += 1;
            }
            let mut reader = std::io::BufReader::with_capacity(7, input);
            assert_eq!(count_log_lines(&mut reader).unwrap(), expected);
        }
    }

    fn line_hits(line: &str, shown: &str, gh: bool) -> Vec<(Option<usize>, String)> {
        let hits = LineScan::new(shown, gh).push(line, true);
        hits.into_iter().map(|hit| (hit.tier, hit.text)).collect()
    }

    /// The hits of `line`, read from a log in parts, as (tier, text, later).
    fn read_hits(line: &[u8], gh: bool) -> Vec<(usize, String, bool)> {
        let mut log = line;
        let first = next_line(&mut log).unwrap().unwrap();
        let mut scan = LineScan::new("", gh);
        let mut rest = first.rest;
        let mut hits = scan.push(&strip_ansi(&first.start), rest.is_none());
        while let Some(held) = &mut rest {
            let (piece, more) = next_piece(&mut log, held).unwrap();
            assert!(held.len() <= ESCAPE_MAX);
            hits.extend(scan.push(&strip_ansi(&piece), !more));
            assert!(scan.waiting.len() < LINE_PART);
            if !more {
                rest = None;
            }
        }
        hits.into_iter()
            .map(|hit| (hit.tier.unwrap(), hit.text, hit.later))
            .collect()
    }

    #[test]
    fn long_passing_states_discard_only_their_own_hits() {
        let long = format!(
            "test error TS7: {}...{}ok{}",
            "x".repeat(LINE_PART),
            " ".repeat(LINE_PART),
            " ".repeat(LINE_PART)
        );
        assert!(read_hits(long.as_bytes(), false).is_empty());
        let failed = format!("{long}\rerror TS8: real failure");
        let hits = read_hits(failed.as_bytes(), false);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].1.contains("real failure"));
        let explicit = format!("##[error]{long}");
        assert!(!read_hits(explicit.as_bytes(), true).is_empty());
        let diagnostic = format!("error TS7: {long}");
        assert!(!read_hits(diagnostic.as_bytes(), false).is_empty());
        let failed = format!("{long} FAILED");
        assert!(!read_hits(failed.as_bytes(), false).is_empty());
    }

    #[test]
    fn a_failure_is_found_wherever_the_parts_of_a_long_line_end() {
        let red = "\u{1b}[31merror TS7:\u{1b}[0m x";
        let before = "a ".repeat(LINE_PART);
        let after = "x".repeat(5 * 1024);
        // The parts end after `LINE_PART` bytes. Their last bytes wait for the next part.
        for edge in [LINE_PART, LINE_PART - OVERLAP, LINE_PART - 2 * OVERLAP] {
            for back in 0..=red.len() {
                let before = &before[before.len() - (edge - back)..];
                let hits = read_hits(format!("{before}{red}{after}").as_bytes(), false);
                assert_eq!(hits.len(), 1, "{edge} {back} {hits:?}");
                assert_eq!((hits[0].0, hits[0].2), (0, false));
                assert!(hits[0].1.contains("a error TS7: xx"), "{hits:?}");
                assert_eq!(hits[0].1.chars().count(), 300, "{hits:?}");
            }
        }
    }

    #[test]
    fn characters_at_the_end_of_a_part_stay_whole() {
        for start in ["", "x", "xx"] {
            let text = format!("{start}{}", "☃".repeat(LINE_PART));
            let mut log = text.as_bytes();
            let line = next_line(&mut log).unwrap().unwrap();
            let (mut read, mut rest) = (line.start, line.rest);
            while let Some(held) = &mut rest {
                let (piece, more) = next_piece(&mut log, held).unwrap();
                read.push_str(&piece);
                if !more {
                    rest = None;
                }
            }
            assert!(read == text, "{start:?}");
        }
    }

    #[test]
    fn long_states_keep_the_rules_of_short_ones() {
        let (a, b) = ("a ".repeat(20_000), "b ".repeat(20_000));
        let hits = |line: &str| read_hits(line.as_bytes(), false);
        // Only the start of a state counts as a start, and only its end as an end.
        assert!(hits(&format!("{a}fatal: no{b}")).is_empty());
        assert!(hits(&format!("ok {a} FAIL {b}\rdone")).is_empty());
        assert_eq!(hits(&format!("{a}\rfatal: yes {b}")).len(), 1);
        assert_eq!(hits(&format!("ok {a} FAIL {b}\rFAIL c")).len(), 1);
        assert_eq!(hits(&format!("FAIL {a}... ok {b}")).len(), 1);
        // Harmless phrases, and a weak hit only without a strong one.
        assert!(hits(&format!("{a}0 errors {b}error handling")).is_empty());
        let weak = hits(&format!("{a}0 errors {b}an error here"));
        assert_eq!(weak.len(), 1);
        assert_eq!((weak[0].0, weak[0].2), (1, false));
        assert!(weak[0].1.ends_with("b an error here"), "{weak:?}");
        let strong = hits(&format!("an error {a}{b}FAIL c"));
        assert_eq!(strong.len(), 1);
        assert!(strong[0].0 == 0 && strong[0].1.ends_with("b FAIL c"));
        // Many hits are limited, in short states as well.
        for gap in [&a[..4000], &a[..400]] {
            let found = hits(&format!("FAIL {gap}").repeat(MAX_WINDOWS + 2));
            assert_eq!(found.len(), MAX_WINDOWS);
            assert!(!found[0].2 && found[1..].iter().all(|hit| hit.2));
        }
        let group = format!("##[group]{a} FAIL {b}\r##[error]x {a}");
        let found = read_hits(group.as_bytes(), true);
        assert_eq!(found.len(), 1);
        assert!(found[0].1.starts_with("##[error]x a"), "{found:?}");
    }

    #[test]
    fn unfinished_text_waits_and_long_lines_end_at_their_break() {
        for (bytes, end) in [
            ("ab\u{1b}", 2),
            ("ab\u{1b}[3", 2),
            ("ab\u{1b}[31m", 7),
            ("ab\u{1b}]0;title\u{1b}", 2),
            ("ab\u{1b}]0;title\u{1b}\\", 13),
            ("ab\u{1b}(", 2),
        ] {
            assert_eq!(complete(bytes.as_bytes()), end, "{bytes:?}");
        }
        assert_eq!(complete("ab☃".as_bytes()), 5);
        assert_eq!(complete(&"ab☃".as_bytes()[..4]), 2);
        let long = format!("\u{1b}]{}", "x".repeat(ESCAPE_MAX));
        assert_eq!(complete(long.as_bytes()), long.len());
        for length in [LINE_PART - 1, LINE_PART, LINE_PART + 1, 2 * LINE_PART] {
            let text = "x".repeat(length) + "\nnext";
            let mut log = text.as_bytes();
            let line = next_line(&mut log).unwrap().unwrap();
            assert_eq!(line.rest.is_some(), length >= LINE_PART);
            if line.rest.is_some() {
                skip_line(&mut log).unwrap();
            }
            assert_eq!(next_line(&mut log).unwrap().unwrap().start, "next");
            assert!(next_line(&mut log).unwrap().is_none());
        }
    }

    #[test]
    fn later_hits_past_the_visible_part_of_a_last_line_are_added() {
        let start = format!("FAIL one {}", "x ".repeat(300));
        let line = format!("{start}FAIL two");
        let hits = LineScan::new(&line[..200], false).push(&line, true);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].later && hits[0].text.ends_with("x FAIL two"));
        assert!(line_hits(&start, &start[..200], false).is_empty());
    }

    #[test]
    fn a_timeout_says_when_processes_may_still_run() {
        let error = super::finish(
            String::new(),
            Some(std::path::Path::new("fixture.log")),
            super::Exit {
                code: 124,
                timed_out: true,
                signal: None,
                interrupted: None,
                stopped_tree: false,
            },
            1,
            &mut None,
            super::SummaryKind::Plain,
        )
        .err()
        .unwrap();
        assert!(error.message.contains("processes may still be running"));
        assert!(!error.message.contains("was killed"));
    }

    #[cfg(unix)]
    #[test]
    fn an_interruption_names_the_signal_and_keeps_the_log() {
        let finish = |stopped_tree| {
            super::finish(
                "so far\n".into(),
                Some(std::path::Path::new("fixture.log")),
                super::Exit {
                    code: 128 + libc::SIGHUP,
                    timed_out: false,
                    signal: None,
                    interrupted: Some(libc::SIGHUP),
                    stopped_tree,
                },
                1,
                &mut None,
                super::SummaryKind::Plain,
            )
            .err()
            .unwrap()
        };
        let error = finish(true);
        assert_eq!(
            error.message,
            "so far\nlog: fixture.log\nexit: 129 (interrupted by SIGHUP)"
        );
        assert_eq!((error.code, error.reason), (129, Some("interrupted")));
        assert!(finish(false)
            .message
            .ends_with("exit: 129 (interrupted by SIGHUP; processes may still be running)"));
    }

    #[cfg(windows)]
    #[test]
    fn github_explicit_executable_name() {
        let args = [r"C:\tools\GH.EXE", "run", "view", "1", "--log"].map(str::to_owned);
        assert!(super::is_gh_log_command(&args));
    }

    #[test]
    fn github_row_uses_shortened_text_for_hit_matching() {
        let raw = "\u{feff}job\tUNKNOWN STEP\t\u{feff}2026-07-24T09:10:11.1234567Z \
                   \u{feff}\x1b[34m##[error]PASS text\x1b[0m";
        let line = strip_ansi(raw);
        let (job, step, message) = gh_log_line(&line).unwrap();
        assert_eq!(
            (job, step, message),
            ("job", "UNKNOWN STEP", "##[error]PASS text")
        );
        assert_eq!(gh_hit(message), Some((0, 9)));
        assert_eq!(gh_hit("##[group]Run command named FAIL"), None);
        assert_eq!(gh_hit("##[endgroup]"), None);
        assert!(gh_log_line("job\tstep\tError: bad").is_none());
        assert!(gh_log_line("job\t\t2026-07-24T09:10:11Z Error: bad").is_none());
    }

    #[test]
    fn github_tail_only_deduplicates_visible_errors() {
        let line = "##[error]some details";
        assert!(line_hits(line, line, true).is_empty());
        assert_eq!(
            line_hits(line, "##[error]some", true),
            vec![(Some(0), line.to_owned())]
        );
    }

    #[test]
    fn strip_ansi_matches_reference_regex() {
        let reference = regex::Regex::new(concat!(
            r"\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x00-\x1f]*(?:\x07|\x1b\\)",
            r"|[ -/]+[0-~]|[0-OQ-WYZ\\`-~])?",
        ))
        .unwrap();
        let mut cases: Vec<String> = vec![
            "".into(),
            "plain text".into(),
            "\x1b".into(),
            "\x1b[31mFAIL\x1b[0m\rprogress".into(),
            "\x1b[1;38;5;208mwarn\x1b[0m".into(),
            "\x1b[0? !/mended".into(),
            "\x1b[31unfinished".into(),
            "\x1b]0;title ☃\x07after".into(),
            "\x1b]8;;https://example.com\x1b\\link\x1b]8;;\x1b\\".into(),
            "\x1b]0;broken\x1b[31mred\x1b[0m".into(),
            "\x1b]0;ctrl\x01\x07after".into(),
            "\x1b]0;del\x7f\x07after".into(),
            "\x1b(Btext\x1b #8more\x1b   ".into(),
            "er\x1b[31mror".into(),
        ];
        // Every single byte after ESC, including P, X, [, ], ^, _ which must stay literal.
        for byte in 0u8..=0x7f {
            cases.push(format!("a\x1b{}b", char::from(byte)));
        }
        let mut scratch = String::new();
        for case in &cases {
            let expected = reference.replace_all(case, "");
            assert_eq!(strip_ansi(case).as_ref(), expected.as_ref(), "{case:?}");
            assert_eq!(
                super::strip_ansi_into(case, &mut scratch),
                expected.as_ref(),
                "{case:?}"
            );
        }
    }

    #[test]
    fn is_passing_matches_reference_regex() {
        let reference = super::passing();
        let cases = [
            "",
            "ok",
            "ok ",
            "  ok\tcase-1",
            "ok\u{00a0}nbsp",
            "okcase",
            "  ✔ passed",
            "✓ test",
            "√ test",
            "PASS",
            "  PASS tests/a.ts",
            "PASS: done",
            "PASSED",
            "PASS_FAIL",
            "PASS\u{00fc}",
            "PASS\u{2014}",
            "test a ... ok",
            "test a ...ok   ",
            "test a ...\t\u{00a0}ok\t",
            "test a .. ok",
            "PASSED ... ok",
            "FAIL tests/a.ts",
            "AssertionError: bad",
        ];
        for case in cases {
            assert_eq!(
                super::is_passing(case),
                reference.is_match(case),
                "{case:?}"
            );
        }
        // Verify char::is_whitespace matches regex `\s` across all Unicode scalars.
        let ws = regex::Regex::new(r"^\s$").unwrap();
        let mut buf = [0u8; 4];
        for ch in '\0'..=char::MAX {
            let s = ch.encode_utf8(&mut buf);
            assert_eq!(
                ch.is_whitespace(),
                ws.is_match(s),
                "U+{:04X}",
                u32::from(ch)
            );
        }
    }

    #[test]
    fn hit_prefilter_covers_all_diagnostic_branches_and_unicode_case_folding() {
        let ascii_ci = regex::Regex::new("(?i)^[a-z]$").unwrap();
        let mut buf = [0u8; 4];
        for ch in '\u{80}'..=char::MAX {
            let s = ch.encode_utf8(&mut buf);
            if ascii_ci.is_match(s) {
                assert!(
                    super::may_have_hit(s),
                    "non-ASCII folding scalar U+{:04X} not covered by prefilter",
                    u32::from(ch)
                );
            }
        }
        let samples = [
            "above baseline by 4%",
            r#"{"exitCode": 1}"#,
            r#"{"success": false}"#,
            r#"{"ok": false}"#,
            r#"{"status": "failed"}"#,
            "src/a.ts: error TS2322: nope",
            "error[E0308]: mismatched types",
            "thread 'main' panicked at src/main.rs:1",
            "fatal: not a git repository",
            "✖ test failed",
            "✗ test failed",
            "process exited with code 2",
            "command failed",
            "deadline exceeded",
            "timed out waiting",
            "metric (baseline 12)",
            "error: test failed",
            "  not ok 1 - bad",
            "ℹ fail 1",
            "failures:",
            "3 regressions found",
            "2 increases detected",
            "FAIL tests/a.ts",
            "ERROR: bad",
            "2026-12-18T01:12:03Z ERROR code=ERR_TAX_EXEMPT_BILLED order=o14",
            "12:34:56.789 [FATAL] worker crashed",
            "level=error msg=timeout",
            r#"{"level":"error","code":"E_TIMEOUT"}"#,
            "worker error code=500 path=/orders",
            "Traceback (most recent call last):",
            "  AssertionError: mismatch",
            "NullPointerException: boom",
            "saw an error in worker",
            "not o\u{212a} 1",
            "above ba\u{017f}eline",
        ];
        for sample in samples {
            assert!(super::may_have_hit(sample), "prefilter missed: {sample:?}");
            assert!(
                super::find_hit(sample).is_some(),
                "expected hit: {sample:?}"
            );
        }
        // Harmless prose and passing lines still stay excluded.
        for benign in [
            "handles error codes cleanly.",
            "verifies error handling in checkout",
            "0 errors found",
            "ok handles ERROR code=1",
        ] {
            assert!(
                super::find_hit(benign).is_none(),
                "unexpected hit for benign line: {benign:?}"
            );
        }
    }

    #[test]
    fn log_evidence_reader_matches_line_by_line_reference() {
        fn reference(
            input: &[u8],
            name: &str,
            pattern: Option<&regex::Regex>,
            limit: usize,
        ) -> Vec<String> {
            let mut reader = std::io::BufReader::with_capacity(7, input);
            let mut hits = Vec::new();
            let mut number = 0;
            while let Some(super::LogLine { start, mut rest }) = next_line(&mut reader).unwrap() {
                number += 1;
                let mut scan = LineScan::new("", false);
                let mut piece = start;
                loop {
                    for hit in scan.push(&strip_ansi(&piece), rest.is_none()) {
                        if hit.tier.is_some() && pattern.is_none_or(|p| p.is_match(&hit.text)) {
                            hits.push(format!("{name}:{number}: {}", hit.text));
                            if hits.len() > limit {
                                return hits;
                            }
                        }
                    }
                    let Some(held) = &mut rest else { break };
                    let (next, more) = next_piece(&mut reader, held).unwrap();
                    piece = next;
                    if !more {
                        rest = None;
                    }
                }
            }
            hits
        }

        let mut corpus = Vec::new();
        corpus.extend_from_slice(b"ok case-1\n");
        corpus.extend_from_slice(b"\n\n\x1b[31mFAIL tests/a.ts\x1b[0m\rprogress 1\r\n");
        corpus.extend_from_slice(b"er\x1b[31mror TS100: split escape\n");
        corpus.extend_from_slice(b"bad utf8 \xff\xfe FAIL after invalid\n");
        corpus.extend_from_slice(b"FAIL dup\rFAIL dup\rAssertionError: second\n");
        corpus.extend_from_slice(format!("FAIL one {} FAIL two\n", "x ".repeat(220)).as_bytes());
        // Lines right at LINE_PART boundaries.
        for len in [LINE_PART - 1, LINE_PART, LINE_PART + 1, LINE_PART * 2 + 5] {
            let mut line = vec![b'a'; len.saturating_sub(12)];
            line.extend_from_slice(b" FAIL edge!");
            line.resize(len, b'z');
            line.push(b'\n');
            corpus.extend_from_slice(&line);
        }
        // Final line without trailing newline.
        corpus.extend_from_slice(b"AssertionError: no-newline-eof");

        let filter = regex::Regex::new("AssertionError|split|edge").unwrap();
        for (input, pattern, limit) in [
            (&b""[..], None, 2000),
            (&corpus[..], None, 2000),
            (&corpus[..], Some(&filter), 2000),
            (&corpus[..], None, 3),
        ] {
            let expected = reference(input, "test.log", pattern, limit);
            for cap in [7usize, 64, LINE_PART, super::LOG_READ_BUF] {
                let mut reader = std::io::BufReader::with_capacity(cap, input);
                let mut actual = Vec::new();
                super::log_evidence_reader(
                    &mut reader,
                    "test.log",
                    pattern,
                    &mut actual,
                    limit,
                    false,
                )
                .unwrap();
                let actual: Vec<_> = actual.into_iter().map(|hit| hit.text).collect();
                assert_eq!(actual, expected, "cap={cap} limit={limit}");
            }
        }
    }

    #[test]
    fn utf16_log_decodes_surrogates_and_odd_bytes_across_small_reads() {
        use std::io::Read;
        let units: Vec<u16> = vec![
            b'a' as u16,
            0x2603, // ☃ BMP
            0xd83d, // 🚧 high surrogate
            0xdea7, // 🚧 low surrogate
            0xd800, // unpaired high followed by ASCII
            b'!' as u16,
            0xdc00, // unpaired low
            0xd800, // unpaired high at end before odd byte
        ];
        let expected = "a☃🚧\u{fffd}!\u{fffd}\u{fffd}\u{fffd}";
        for (little, order) in [
            (true, u16::from_le_bytes as fn([u8; 2]) -> u16),
            (false, u16::from_be_bytes as fn([u8; 2]) -> u16),
        ] {
            let mut raw = Vec::new();
            for &unit in &units {
                raw.extend_from_slice(&if little {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                });
            }
            raw.push(0x41); // trailing lone byte -> U+FFFD
            for (src_cap, out_len) in [(1, 1), (3, 2), (7, 5), (64, 64)] {
                let mut decoder = super::Utf16Log::new(
                    std::io::BufReader::with_capacity(src_cap, &raw[..]),
                    order,
                );
                let mut decoded = Vec::new();
                let mut chunk = vec![0u8; out_len];
                loop {
                    let n = decoder.read(&mut chunk).unwrap();
                    if n == 0 {
                        break;
                    }
                    decoded.extend_from_slice(&chunk[..n]);
                }
                assert_eq!(
                    String::from_utf8(decoded).unwrap(),
                    expected,
                    "little={little} src_cap={src_cap} out_len={out_len}"
                );
            }
        }
    }
}
