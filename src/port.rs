//! Which process listens on a local TCP port, and stopping it with its children.
use crate::{failed, input, process, Result};
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq)]
pub struct Listener {
    pub pid: u32,
    pub name: String,
    pub command: Option<String>,
}

/// Seconds any helper program (netstat, lsof, ps, taskkill) may run.
const HELPER_SECONDS: u64 = 15;

pub fn run(port: u16, kill: bool) -> Result<String> {
    if port == 0 {
        return Err(input("port must be 1-65535"));
    }
    let found = listeners(port).map_err(|e| e.with_reason("port_lookup"))?;
    if found.is_empty() {
        return Ok(format!("port {port}: free"));
    }
    if !kill {
        let lines: Vec<String> = found
            .iter()
            .map(|l| {
                let mut line = format!("port {port}: {}", who(l));
                if let Some(command) = l.command.as_deref().filter(|c| *c != l.name) {
                    line.push_str(&format!(" · {}", clip(command)));
                }
                line
            })
            .collect();
        return Ok(lines.join("\n"));
    }
    let own = std::process::id();
    for listener in &found {
        if listener.pid == own {
            return Err(input("refusing to kill bykit itself").with_reason("port_protected"));
        }
        if listener.pid <= 4 {
            return Err(input(format!(
                "refusing to kill system process {} (pid {})",
                listener.name, listener.pid
            ))
            .with_reason("port_protected"));
        }
    }
    // Registered before the signal, so that no exit is missed.
    #[cfg(target_os = "macos")]
    let exits = Exits::watch(found.iter().map(|listener| listener.pid));
    for listener in &found {
        kill_tree(listener.pid).map_err(|e| e.with_reason("port_stop_failed"))?;
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    #[cfg(target_os = "macos")]
    exits.wait(deadline.min(Instant::now() + EXIT_EVENT_WAIT));
    wait_for_free(port, deadline, listeners)?;
    Ok(killed_line(port, &found))
}

/// `pid N NAME`, or `pid N` when the name is unknown.
fn who(listener: &Listener) -> String {
    match listener.name.as_str() {
        "" => format!("pid {}", listener.pid),
        name => format!("pid {} {name}", listener.pid),
    }
}

/// The one line `--kill` prints once the port is free.
fn killed_line(port: u16, killed: &[Listener]) -> String {
    let names: Vec<String> = killed.iter().map(who).collect();
    let whose = if killed.len() == 1 { "its" } else { "their" };
    format!(
        "port {port}: killed {} and {whose} children, now free",
        names.join(", ")
    )
}

/// Pause between two looks while a killed listener's socket closes. Lookups are in-process
/// (except the `netstat`/`lsof` fallbacks), so the port is seen free soon after it is.
const FREE_POLL: Duration = Duration::from_millis(10);

/// The first pause between two looks, doubled up to `FREE_POLL`. On macOS the listeners have
/// normally ended before the first look, so one that still sees the socket asks again soon.
const FIRST_POLL: Duration = if cfg!(target_os = "macos") {
    Duration::from_millis(1)
} else {
    FREE_POLL
};

fn wait_for_free(
    port: u16,
    deadline: Instant,
    mut lookup: impl FnMut(u16) -> Result<Vec<Listener>>,
) -> Result<()> {
    let mut pause = FIRST_POLL;
    loop {
        // While a killed process is torn down its fds close before its socket leaves
        // LISTEN. Retry while the socket is still listed or the lookup itself fails.
        let observation = lookup(port);
        if observation.as_ref().is_ok_and(Vec::is_empty) {
            return Ok(());
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(match observation {
                Ok(_) => failed(format!(
                    "port {port} is still in use after stopping its listener"
                ))
                .with_reason("port_still_in_use"),
                Err(error) => failed(format!(
                    "could not verify port {port} is free: {}",
                    error.message
                ))
                .with_reason("port_lookup"),
            });
        }
        std::thread::sleep(remaining.min(pause));
        pause = (pause * 2).min(FREE_POLL);
    }
}

/// How long `--kill` waits for the exit events before it looks at the port anyway. A process
/// can free the port and still take long to end.
#[cfg(target_os = "macos")]
const EXIT_EVENT_WAIT: Duration = Duration::from_millis(500);

/// macOS: tells when processes have ended (kqueue `NOTE_EXIT`), which the kernel reports
/// after it has closed their descriptors, for any parent. It only watches: nothing is
/// signalled through it, and a process that cannot be watched is left to the lookups.
#[cfg(target_os = "macos")]
struct Exits {
    queue: Option<std::os::fd::OwnedFd>,
    running: usize,
}

#[cfg(target_os = "macos")]
impl Exits {
    fn watch(pids: impl Iterator<Item = u32>) -> Exits {
        use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
        // SAFETY: kqueue takes no arguments and returns a new descriptor or -1.
        let raw = unsafe { libc::kqueue() };
        // SAFETY: a descriptor that nothing else owns.
        let queue = (raw >= 0).then(|| unsafe { OwnedFd::from_raw_fd(raw) });
        let mut running = 0;
        if let Some(queue) = &queue {
            // A second registration of one pid would replace the first and never be counted.
            let pids: std::collections::BTreeSet<u32> = pids.collect();
            for pid in pids {
                let change = libc::kevent {
                    ident: pid as libc::uintptr_t,
                    filter: libc::EVFILT_PROC,
                    flags: libc::EV_ADD | libc::EV_ONESHOT,
                    fflags: libc::NOTE_EXIT,
                    data: 0,
                    udata: std::ptr::null_mut(),
                };
                // SAFETY: one change is read and no event is written. It fails (ESRCH) for a
                // process that has ended or is ending.
                let added = unsafe {
                    libc::kevent(
                        queue.as_raw_fd(),
                        &change,
                        1,
                        std::ptr::null_mut(),
                        0,
                        std::ptr::null(),
                    )
                };
                running += usize::from(added == 0);
            }
        }
        Exits { queue, running }
    }

    /// Waits until every watched process has ended or `limit` passes; true if all ended.
    fn wait(mut self, limit: Instant) -> bool {
        use std::os::fd::AsRawFd;
        let Some(queue) = &self.queue else {
            return true;
        };
        while self.running > 0 {
            let left = limit.saturating_duration_since(Instant::now());
            let timeout = libc::timespec {
                tv_sec: left.as_secs() as libc::time_t,
                tv_nsec: left.subsec_nanos() as libc::c_long,
            };
            let mut events = std::mem::MaybeUninit::<[libc::kevent; 8]>::uninit();
            // SAFETY: the kernel writes at most 8 events, which are not read here.
            let count = unsafe {
                libc::kevent(
                    queue.as_raw_fd(),
                    std::ptr::null(),
                    0,
                    events.as_mut_ptr().cast(),
                    8,
                    &timeout,
                )
            };
            match usize::try_from(count) {
                Ok(0) => break,
                Ok(count) => self.running = self.running.saturating_sub(count),
                Err(_)
                    if std::io::Error::last_os_error().kind()
                        == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        self.running == 0
    }
}

/// A command line on one output line: control characters (a `python -c` script's line
/// breaks) become spaces, and it is clipped to 200 characters.
fn clip(text: &str) -> String {
    const MAX: usize = 200;
    let mut out: String = text
        .chars()
        .take(MAX)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if text.chars().nth(MAX).is_some() {
        out.push('…');
    }
    out
}

fn helper(args: &[&str]) -> Result<String> {
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    Ok(process::output(&args, HELPER_SECONDS)?.text)
}

#[cfg(windows)]
fn listeners(port: u16) -> Result<Vec<Listener>> {
    let pids = match iphelper_pids(port) {
        Some(pids) => pids,
        None => {
            let mut pids = netstat_pids(&helper(&["netstat", "-ano"])?, port);
            pids.sort_unstable();
            pids
        }
    };
    if pids.is_empty() {
        return Ok(Vec::new());
    }
    let names = process_names();
    Ok(pids
        .into_iter()
        .map(|pid| Listener {
            pid,
            name: names.get(&pid).cloned().unwrap_or_else(|| "?".into()),
            command: None,
        })
        .collect())
}

/// Query both address families; any failed or malformed table triggers the fallback.
#[cfg(windows)]
fn iphelper_pids(port: u16) -> Option<Vec<u32>> {
    use std::mem::{offset_of, size_of};
    use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, NO_ERROR};
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID, MIB_TCPROW_OWNER_PID,
        MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
    };
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};

    let mut pids = Vec::new();
    for family in [AF_INET, AF_INET6] {
        let mut size = 0u32;
        let mut buffer: Vec<u64> = Vec::new();
        for attempt in 0..8 {
            let previous_size = size;
            // SAFETY: the aligned buffer has `size` writable bytes, or is null for
            // the initial size query; `size` remains valid throughout the call.
            let status = unsafe {
                GetExtendedTcpTable(
                    if buffer.is_empty() {
                        std::ptr::null_mut()
                    } else {
                        buffer.as_mut_ptr().cast()
                    },
                    &mut size,
                    0,
                    u32::from(family),
                    TCP_TABLE_OWNER_PID_LISTENER,
                    0,
                )
            };
            if status == ERROR_INSUFFICIENT_BUFFER {
                if size == 0 || size <= previous_size || attempt == 7 {
                    return None;
                }
                buffer.resize((size as usize).div_ceil(size_of::<u64>()), 0);
                continue;
            }
            if status != NO_ERROR
                || size as usize > buffer.len() * size_of::<u64>()
                || (size as usize) < size_of::<u32>()
            {
                return None;
            }
            break;
        }
        let bytes = size as usize;
        // SAFETY: the successful table has at least a u32 header, checked above.
        let count = unsafe { buffer.as_ptr().cast::<u32>().read() } as usize;
        let (offset, row_size) = if family == AF_INET {
            (
                offset_of!(MIB_TCPTABLE_OWNER_PID, table),
                size_of::<MIB_TCPROW_OWNER_PID>(),
            )
        } else {
            (
                offset_of!(MIB_TCP6TABLE_OWNER_PID, table),
                size_of::<MIB_TCP6ROW_OWNER_PID>(),
            )
        };
        if count > bytes.saturating_sub(offset) / row_size || offset > bytes {
            return None;
        }
        for index in 0..count {
            // SAFETY: table length and row bounds were checked above; unaligned
            // reads avoid assuming anything about the API's row alignment.
            let (local_port, pid) = unsafe {
                let row = buffer.as_ptr().cast::<u8>().add(offset + index * row_size);
                if family == AF_INET {
                    let row = row.cast::<MIB_TCPROW_OWNER_PID>().read_unaligned();
                    (row.dwLocalPort, row.dwOwningPid)
                } else {
                    let row = row.cast::<MIB_TCP6ROW_OWNER_PID>().read_unaligned();
                    (row.dwLocalPort, row.dwOwningPid)
                }
            };
            if u16::from_be(local_port as u16) == port {
                pids.push(pid);
            }
        }
    }
    pids.sort_unstable();
    pids.dedup();
    Some(pids)
}

/// `pid -> image name` from a ToolHelp process snapshot (same names `tasklist` prints,
/// without spawning it). Empty if the snapshot cannot be taken.
#[cfg(windows)]
fn process_names() -> std::collections::BTreeMap<u32, String> {
    process_table()
        .map(|(_, table)| table)
        .unwrap_or_default()
        .into_iter()
        .map(|(pid, _, name)| (pid, name))
        .collect()
}

/// `(pid, parent pid, image name)` for every process.
#[cfg(windows)]
type ProcessTable = Vec<(u32, u32, String)>;

/// Every process from one ToolHelp snapshot, with the system time (100 ns ticks) read
/// just before the snapshot was taken. None if the snapshot cannot be taken.
#[cfg(windows)]
fn process_table() -> Option<(u64, ProcessTable)> {
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_NO_MORE_FILES, FILETIME, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
    let mut names = Vec::new();
    // SAFETY: the FILETIME is a plain output buffer; the snapshot handle is checked and
    // closed; the entry is zeroed with `dwSize` set as the API requires, and only read
    // after a successful call.
    unsafe {
        let mut now = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        GetSystemTimeAsFileTime(&mut now);
        let taken = ticks(now);
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        if !more {
            // an empty walk means the snapshot is unusable (this process is always in it)
            CloseHandle(snapshot);
            return None;
        }
        while more {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            names.push((
                entry.th32ProcessID,
                entry.th32ParentProcessID,
                String::from_utf16_lossy(&entry.szExeFile[..len]),
            ));
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        let complete = GetLastError() == ERROR_NO_MORE_FILES;
        CloseHandle(snapshot);
        complete.then_some((taken, names))
    }
}

/// A FILETIME as one 100 ns tick count.
#[cfg(windows)]
fn ticks(time: windows_sys::Win32::Foundation::FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

#[cfg(target_os = "linux")]
fn listeners(port: u16) -> Result<Vec<Listener>> {
    let mut inodes = Vec::new();
    for table in ["/proc/net/tcp", "/proc/net/tcp6"] {
        if let Ok(text) = std::fs::read_to_string(table) {
            inodes.extend(proc_listen_inodes(&text, port));
        }
    }
    if inodes.is_empty() {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    let mut unknown = 0;
    'inode: for inode in inodes {
        let wanted = format!("socket:[{inode}]");
        for entry in std::fs::read_dir("/proc")?.flatten() {
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|n| n.parse::<u32>().ok())
            else {
                continue;
            };
            let Ok(fds) = std::fs::read_dir(entry.path().join("fd")) else {
                continue;
            };
            for fd in fds.flatten() {
                if std::fs::read_link(fd.path()).is_ok_and(|l| l.as_os_str() == wanted.as_str()) {
                    if !found.iter().any(|l: &Listener| l.pid == pid) {
                        let read = |name: &str| std::fs::read_to_string(entry.path().join(name));
                        found.push(Listener {
                            pid,
                            name: read("comm")
                                .map(|n| n.trim().to_owned())
                                .unwrap_or_default(),
                            command: read("cmdline")
                                .ok()
                                .map(|c| c.trim_end_matches('\0').replace('\0', " "))
                                .filter(|c| !c.is_empty()),
                        });
                    }
                    continue 'inode;
                }
            }
        }
        unknown += 1;
    }
    if found.is_empty() && unknown > 0 {
        return Err(failed(format!(
            "port {port} is in use, but its process is not visible (owned by another user?)"
        )));
    }
    Ok(found)
}

/// macOS: the sockets of every process this user may inspect, through libproc (what lsof
/// reads, without starting it). lsof is the fallback if libproc fails.
#[cfg(target_os = "macos")]
fn listeners(port: u16) -> Result<Vec<Listener>> {
    let Some(pids) = mac::all_pids().and_then(|pids| mac::listening(&pids, port)) else {
        return lsof_lookup(port);
    };
    Ok(pids
        .into_iter()
        .map(|pid| Listener {
            pid,
            name: mac::name(pid).unwrap_or_default(),
            command: mac::command(pid),
        })
        .collect())
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
fn listeners(port: u16) -> Result<Vec<Listener>> {
    lsof_lookup(port)
}

#[cfg(all(unix, not(target_os = "linux")))]
fn lsof_lookup(port: u16) -> Result<Vec<Listener>> {
    // lsof exits 1 when nothing matches; that is "free", not an error.
    let text = match helper(&[
        "lsof",
        "-nP",
        &format!("-iTCP:{port}"),
        "-sTCP:LISTEN",
        "-Fpc",
    ]) {
        Ok(text) => text,
        Err(e) if e.message.starts_with("lsof exit 1:") => String::new(),
        Err(e) => return Err(e),
    };
    let mut found = lsof_listeners(&text);
    for listener in &mut found {
        listener.command = helper(&["ps", "-o", "command=", "-p", &listener.pid.to_string()])
            .ok()
            .map(|c| c.trim().to_owned())
            .filter(|c| !c.is_empty());
    }
    Ok(found)
}

#[cfg(windows)]
fn kill_tree(pid: u32) -> Result<()> {
    kill_tree_with(pid, &mut process_table, &mut |pid| {
        helper(&["taskkill", "/PID", &pid.to_string(), "/T", "/F"]).map(|_| ())
    })
}

/// Stops `root` and its children, or says what may still run. Done in-process (children
/// first), because starting taskkill costs ~400 ms. If the process table cannot be read or
/// the root does not end, `taskkill` walks the tree instead, and its error is reported. The
/// table and `taskkill` are parameters for the tests.
#[cfg(windows)]
fn kill_tree_with(
    root: u32,
    table: &mut dyn FnMut() -> Option<(u64, ProcessTable)>,
    taskkill: &mut dyn FnMut(u32) -> Result<()>,
) -> Result<()> {
    // Held until the end: the pid must still be this process's while taskkill runs.
    let held = Held::open_for_stop(root).map_err(|code| {
        failed(format!(
            "pid {root} could not be opened: {}",
            win32_reason(code)
        ))
    })?;
    let mut tree = vec![(root, held)];
    match terminate_tree(&mut tree, &mut Vec::new(), table) {
        Tree::Killed => return Ok(()),
        Tree::Survivors(alive) => {
            let pids: Vec<u32> = alive.into_iter().map(|(pid, _)| pid).collect();
            return Err(failed(survivors_message(root, &pids)));
        }
        Tree::Fallback(_) => {}
    }
    // The root comes last: without it taskkill could no longer find its children.
    let walked = taskkill(root);
    let held = &tree[0].1;
    let _ = held.terminate();
    let ended = held.exited(Instant::now() + EXIT_GRACE);
    match walked {
        Ok(()) if ended => Ok(()),
        Ok(()) => Err(failed(format!("pid {root} is still running"))),
        Err(e) if ended => Err(failed(format!(
            "killed pid {root}, but its children may still be running: {}",
            e.message
        ))),
        Err(e) => Err(e),
    }
}

/// `kill_tree` for a browser, `root`, that the caller holds open as `held`. It never runs
/// `taskkill`, which does not check start times: it would also stop the children of an older
/// process that had the root's pid. Without a process list only the root is stopped.
/// The reason when something may still run.
#[cfg(windows)]
fn kill_held(
    root: u32,
    held: Held,
    table: &mut dyn FnMut() -> Option<(u64, ProcessTable)>,
) -> std::result::Result<(), String> {
    stop_held_tree(vec![(root, held)], Vec::new(), table)
}

#[cfg(windows)]
fn stop_held_tree(
    mut tree: Vec<(u32, Held)>,
    mut unverified: Vec<UnverifiedChild>,
    table: &mut dyn FnMut() -> Option<(u64, ProcessTable)>,
) -> std::result::Result<(), String> {
    let mut outcome = terminate_tree(&mut tree, &mut unverified, table);
    if let Tree::Fallback(reason) = &mut outcome {
        let start = Instant::now();
        for (pid, held) in tree.iter().rev() {
            if held.exited(Instant::now()) {
                continue;
            }
            let stop = held.terminate();
            let wait = held.wait(exit_limit(start, &stop));
            if let Some(issue) = exit_issue(*pid, stop, wait) {
                if !reason.starts_with(&issue) {
                    reason.push_str("; ");
                    reason.push_str(&issue);
                }
            }
        }
        // Late exits retire the old wait errors only after another ancestry check.
        // Keep the original handles and any unverified children for this pass.
        if tree.iter().all(|(_, held)| held.exited(Instant::now())) {
            outcome = terminate_tree(&mut tree, &mut unverified, table);
        }
    }
    match outcome {
        Tree::Killed => Ok(()),
        Tree::Survivors(alive) => {
            let mut reason = alive
                .iter()
                .take(3)
                .map(|(_, reason)| reason.as_str())
                .collect::<Vec<_>>()
                .join("; ");
            if alive.len() > 3 {
                reason.push_str(&format!(
                    "; {} unconfirmed",
                    crate::search::plural(alive.len() - 3, "other pid")
                ));
            }
            Err(reason)
        }
        Tree::Fallback(reason) => Err(reason),
    }
}

/// How long a process that could not be terminated may take to end on its own (it may
/// already be exiting), and how long other waits for an exit last.
#[cfg(windows)]
const EXIT_GRACE: Duration = Duration::from_secs(2);
/// How long a process may take to end after `TerminateProcess` succeeded. Termination is
/// asynchronous: the process object is signalled only once all its threads have left the
/// kernel, which on a loaded machine (a browser flushing its profile, a scanner holding its
/// files) can take several seconds. Giving up earlier reports a browser that is about to
/// end as one that may still run.
#[cfg(windows)]
const KILLED_GRACE: Duration = Duration::from_secs(10);

/// When to stop waiting for a process whose termination, started at `start`, gave `stop`.
#[cfg(windows)]
fn exit_limit(start: Instant, stop: &std::result::Result<(), u32>) -> Instant {
    start
        + match stop {
            Ok(()) => KILLED_GRACE,
            Err(_) => EXIT_GRACE,
        }
}
/// How often a tree is searched for processes that were started while it was stopped.
#[cfg(windows)]
const MAX_LOOKS: u32 = 10;

/// What `terminate_tree` managed to do.
#[cfg(windows)]
#[derive(Debug, PartialEq)]
enum Tree {
    /// The root and every child found have ended.
    Killed,
    /// The root has ended but these children still run.
    Survivors(Vec<(u32, String)>),
    /// The process table could not be read or the root did not end, so children may still
    /// run. For `port --kill`, taskkill should walk the tree and report.
    Fallback(String),
}

#[cfg_attr(not(windows), allow(dead_code))]
/// The `--kill` error when part of `root`'s tree is still running.
fn survivors_message(root: u32, alive: &[u32]) -> String {
    let list: Vec<String> = alive.iter().map(u32::to_string).collect();
    format!(
        "killed pid {root}, but could not kill its children: pid {} still running",
        list.join(", ")
    )
}

#[cfg_attr(not(windows), allow(dead_code))]
/// Whether a process created at `child` belongs under a parent created at `parent`, in a
/// process table whose snapshot was taken after `snapshot` (all 100 ns ticks).
///
/// A child is never older than its parent; a process created at or after `snapshot` may
/// have taken a pid of a snapshot entry that exited since, so it is never trusted (a
/// timestamp equal to `snapshot` falls in the same clock tick and could be either). Any
/// unknown time means skip.
fn is_child(parent: Option<u64>, child: Option<u64>, snapshot: u64) -> bool {
    matches!((parent, child), (Some(p), Some(c)) if p <= c && c < snapshot)
}

/// An open process handle that is closed on drop. While it is held the process object
/// stays alive, so its pid cannot be reused by another process.
#[cfg(windows)]
struct Held {
    handle: windows_sys::Win32::Foundation::HANDLE,
    /// Creation time as 100 ns ticks, if it could be read from this handle.
    created: Option<u64>,
    /// Why the handle could only be opened for queries and waiting.
    terminate_denied: Option<u32>,
}

#[cfg(windows)]
impl Held {
    /// Open for termination, creation-time queries and waiting.
    fn open(pid: u32) -> std::result::Result<Held, u32> {
        Self::open_with(pid, None)
    }

    /// A process that cannot be opened for termination may already be exiting. Try
    /// without PROCESS_TERMINATE, still pinning the pid and waiting on the process object.
    fn open_for_stop(pid: u32) -> std::result::Result<Held, u32> {
        use windows_sys::Win32::Foundation::ERROR_INVALID_PARAMETER;
        match Self::open(pid) {
            Ok(held) => Ok(held),
            Err(ERROR_INVALID_PARAMETER) => Err(ERROR_INVALID_PARAMETER),
            Err(code) => Self::open_with(pid, Some(code)).map_err(|query_code| {
                if query_code == ERROR_INVALID_PARAMETER {
                    query_code
                } else {
                    code
                }
            }),
        }
    }

    fn open_with(pid: u32, terminate_denied: Option<u32>) -> std::result::Result<Held, u32> {
        use windows_sys::Win32::Foundation::GetLastError;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
        };
        let mut access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
        if terminate_denied.is_none() {
            access |= PROCESS_TERMINATE;
        }
        // SAFETY: the handle is checked and owned by the returned `Held`; the error code is
        // read right after the failed call.
        unsafe {
            let handle = OpenProcess(access, 0, pid);
            if handle.is_null() {
                return Err(GetLastError());
            }
            Ok(Held {
                handle,
                created: creation_time(handle),
                terminate_denied,
            })
        }
    }

    fn terminate(&self) -> std::result::Result<(), u32> {
        use windows_sys::Win32::Foundation::GetLastError;
        use windows_sys::Win32::System::Threading::TerminateProcess;
        if let Some(code) = self.terminate_denied {
            return Err(code);
        }
        // SAFETY: `handle` is a valid process handle with PROCESS_TERMINATE access.
        unsafe {
            if TerminateProcess(self.handle, 1) != 0 {
                Ok(())
            } else {
                Err(GetLastError())
            }
        }
    }

    /// Wait until `limit` for the process to end; any doubt counts as still running.
    fn exited(&self, limit: Instant) -> bool {
        self.wait(limit) == Ok(true)
    }

    fn wait(&self, limit: Instant) -> std::result::Result<bool, u32> {
        use windows_sys::Win32::Foundation::{GetLastError, WAIT_OBJECT_0, WAIT_TIMEOUT};
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        let wait = limit.saturating_duration_since(Instant::now()).as_millis() as u32;
        // SAFETY: `handle` is a valid process handle with PROCESS_SYNCHRONIZE access.
        unsafe {
            match WaitForSingleObject(self.handle, wait) {
                WAIT_OBJECT_0 => Ok(true),
                WAIT_TIMEOUT => Ok(false),
                _ => Err(GetLastError()),
            }
        }
    }
}

#[cfg(windows)]
fn win32_reason(code: u32) -> String {
    if code == windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED {
        "access denied".into()
    } else {
        format!("Windows error {code}")
    }
}

#[cfg(windows)]
fn exit_issue(
    pid: u32,
    stop: std::result::Result<(), u32>,
    wait: std::result::Result<bool, u32>,
) -> Option<String> {
    match wait {
        Ok(true) => None,
        Err(code) => Some(format!(
            "pid {pid} could not be waited on: {}",
            win32_reason(code)
        )),
        Ok(false) => Some(match stop {
            Ok(()) => format!("pid {pid} did not exit within {}s", KILLED_GRACE.as_secs()),
            Err(code) => format!("pid {pid} could not be stopped: {}", win32_reason(code)),
        }),
    }
}

/// Creation time of an open process handle as 100 ns ticks, if it can be read.
#[cfg(windows)]
pub(crate) fn creation_time(handle: windows_sys::Win32::Foundation::HANDLE) -> Option<u64> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetProcessTimes;
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: `handle` is a valid process handle; the FILETIMEs are plain output buffers.
    let ok =
        unsafe { GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) } != 0;
    ok.then(|| (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
}

#[cfg(windows)]
impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: `handle` is owned by this value and closed exactly once.
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.handle);
        }
    }
}

/// Terminates `root` and its descendants, deepest first, and waits for them to end. Also
/// works when `root` has already exited, as long as someone still holds a handle to it.
///
/// Windows reuses pids, so a process whose real parent died long ago can carry a parent
/// pid that now belongs to someone in this tree, and a snapshot entry can exit and hand
/// its pid to an unrelated process before it is opened. A process only counts as a child
/// when `is_child` accepts its and its parent's creation times. An unreadable creation time
/// leaves the child unverified. Every accepted process's handle is held until the kill is done, so
/// the pid cannot be reused between the check and `TerminateProcess`. Handles close on drop.
///
/// A process can start another one until it ends (browsers restart their helpers), so the
/// search is repeated until it finds nothing new.
#[cfg(windows)]
fn terminate_tree(
    tree: &mut Vec<(u32, Held)>,
    unverified: &mut Vec<UnverifiedChild>,
    table: &mut dyn FnMut() -> Option<(u64, ProcessTable)>,
) -> Tree {
    let root = tree[0].0;
    let mut alive: Vec<(usize, String)> = Vec::new();
    let mut done = 0;
    let mut late_exit_limit = None;
    for _ in 0..MAX_LOOKS {
        let Some((taken, table)) = table() else {
            return Tree::Fallback(format!(
                "pid {root} descendants could not be checked: process snapshot unavailable"
            ));
        };
        find_children(tree, unverified, taken, &table);
        if done == tree.len() {
            // A late exit needs another look: the child could have started a helper
            // between this snapshot and that exit.
            if !alive.is_empty() {
                let pending = alive.len();
                // Access denied can come from TerminateProcess racing with an exit.
                // Give pending handles one shared follow-up window.
                let limit = *late_exit_limit.get_or_insert_with(|| Instant::now() + EXIT_GRACE);
                alive.retain(|(index, _)| !tree[*index].1.exited(limit));
                if alive.len() < pending {
                    continue;
                }
                if let Some((_, issue)) = alive.iter().find(|(index, _)| *index == 0) {
                    return Tree::Fallback(format!("{issue}, descendants could not be confirmed"));
                }
            }
            resolve_unverified_children(unverified, protected_creation_times);
            let mut survivors: Vec<_> = std::mem::take(unverified)
                .into_iter()
                .map(|child| (child.pid, child.reason))
                .chain(
                    alive
                        .into_iter()
                        .map(|(index, issue)| (tree[index].0, issue)),
                )
                .collect();
            survivors.sort_unstable_by_key(|(pid, _)| *pid);
            return if survivors.is_empty() {
                Tree::Killed
            } else {
                Tree::Survivors(survivors)
            };
        }
        let stopped: Vec<_> = tree[done..]
            .iter()
            .rev()
            .map(|(_, held)| held.terminate())
            .collect();
        let start = Instant::now();
        for (offset, ((pid, held), stop)) in tree[done..]
            .iter()
            .zip(stopped.into_iter().rev())
            .enumerate()
        {
            let wait = held.wait(exit_limit(start, &stop));
            if let Some(issue) = exit_issue(*pid, stop, wait) {
                alive.push((done + offset, issue));
            }
        }
        done = tree.len();
    }
    Tree::Fallback(format!(
        "pid {root} descendants could not be confirmed after {MAX_LOOKS} snapshots"
    ))
}

#[cfg(windows)]
struct UnverifiedChild {
    pid: u32,
    reason: String,
    denied_parent_started: Option<u64>,
}

#[cfg(windows)]
fn resolve_unverified_children(
    children: &mut Vec<UnverifiedChild>,
    lookup: impl FnOnce(&[u32]) -> Option<Vec<(u32, u64)>>,
) {
    // Bound the local WMI query even if many protected processes appear in the snapshot.
    let denied: Vec<_> = children
        .iter()
        .filter(|child| child.denied_parent_started.is_some())
        .map(|child| child.pid)
        .take(32)
        .collect();
    if let Some(times) = (!denied.is_empty()).then(|| lookup(&denied)).flatten() {
        children.retain(|child| !child.predates_parent(&times));
    }
}

#[cfg(windows)]
impl UnverifiedChild {
    fn predates_parent(&self, times: &[(u32, u64)]) -> bool {
        // WMI reports microseconds. Leave room for rounding when comparing native FILETIMEs.
        self.denied_parent_started.is_some_and(|parent| {
            times.iter().any(|&(pid, started)| {
                pid == self.pid && started != 0 && started.saturating_add(10) < parent
            })
        })
    }
}

/// ToolHelp gives only a numeric parent id. A protected process can retain that id long
/// after its original parent exits. Use WMI only to rule out ancestry, never to terminate.
#[cfg(windows)]
fn protected_creation_times(pids: &[u32]) -> Option<Vec<(u32, u64)>> {
    use std::ffi::OsString;
    use std::io::{Read, Seek, SeekFrom};
    use std::os::windows::{ffi::OsStringExt, process::CommandExt};
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use windows_sys::Win32::System::{
        SystemInformation::GetSystemDirectoryW, Threading::CREATE_NO_WINDOW,
    };
    let mut system = [0u16; 260];
    // SAFETY: `system` is a writable buffer for the system directory.
    let len = unsafe { GetSystemDirectoryW(system.as_mut_ptr(), system.len() as u32) } as usize;
    if len == 0 || len >= system.len() {
        return None;
    }
    let system = PathBuf::from(OsString::from_wide(&system[..len]));
    let powershell = system.join("WindowsPowerShell/v1.0");
    let filter = pids
        .iter()
        .map(|pid| format!("ProcessId={pid}"))
        .collect::<Vec<_>>()
        .join(" OR ");
    let script = r#"$ErrorActionPreference='Stop'
$env:PSModulePath=[IO.Path]::Combine($PSHOME,'Modules')
Import-Module ([IO.Path]::Combine($env:PSModulePath,'CimCmdlets','CimCmdlets.psd1'))
foreach($p in (CimCmdlets\Get-CimInstance -ClassName Win32_Process -Filter 'PID_FILTER' -Property ProcessId,CreationDate -OperationTimeoutSec 2)){
    if($p.CreationDate){[Console]::WriteLine('{0} {1}',$p.ProcessId,$p.CreationDate.ToFileTimeUtc())}
}"#
    .replace("PID_FILTER", &filter);
    let mut output = tempfile::tempfile().ok()?;
    let mut child = Command::new(powershell.join("powershell.exe"))
        .current_dir(&system)
        .env("PATH", &system)
        .env("PSModulePath", powershell.join("Modules"))
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &script,
        ])
        .stdin(Stdio::null())
        .stdout(output.try_clone().ok()?)
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return None,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                return None;
            }
        }
    }
    output.seek(SeekFrom::Start(0)).ok()?;
    let mut text = String::new();
    if output.take(4096).read_to_string(&mut text).ok()? == 4096 {
        return None;
    }
    text.lines()
        .map(|line| {
            let (pid, time) = line.split_once(' ')?;
            let pid = pid.parse().ok()?;
            pids.contains(&pid).then_some((pid, time.parse().ok()?))
        })
        .collect()
}

/// Adds the descendants of the processes in `tree` to it, parents first, and those that
/// could not be verified to `unverified`.
#[cfg(windows)]
fn find_children(
    tree: &mut Vec<(u32, Held)>,
    unverified: &mut Vec<UnverifiedChild>,
    taken: u64,
    table: &ProcessTable,
) {
    use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER};
    let mut at = 0;
    while at < tree.len() {
        let parent = tree[at].0;
        let parent_started = tree[at].1.created;
        for &(pid, ppid, _) in table {
            if ppid != parent
                || tree.iter().any(|(p, _)| *p == pid)
                || unverified.iter().any(|child| child.pid == pid)
            {
                continue;
            }
            let child = match Held::open_for_stop(pid) {
                Ok(child) => child,
                Err(ERROR_INVALID_PARAMETER) => continue,
                Err(code) => {
                    unverified.push(UnverifiedChild {
                        pid,
                        reason: format!("pid {pid} could not be opened: {}", win32_reason(code)),
                        denied_parent_started: parent_started
                            .filter(|_| code == ERROR_ACCESS_DENIED),
                    });
                    continue;
                }
            };
            if is_child(parent_started, child.created, taken) {
                tree.push((pid, child));
            } else if parent_started.is_none() || child.created.is_none() {
                unverified.push(UnverifiedChild {
                    pid,
                    reason: format!("pid {pid} ancestry could not be verified"),
                    denied_parent_started: None,
                });
            }
        }
        at += 1;
    }
}

#[cfg(unix)]
fn kill_tree(pid: u32) -> Result<()> {
    let table = match parent_table() {
        Some(table) => table,
        None => ps_parents(&helper(&["ps", "-A", "-o", "pid=,ppid="])?),
    };
    let mut alive: Vec<u32> = descendants_first(&table, pid)
        .into_iter()
        .filter(|&victim| !signal(victim as i32))
        .collect();
    if alive.contains(&pid) {
        return Err(failed(format!("could not kill pid {pid}")));
    }
    if alive.is_empty() {
        return Ok(());
    }
    alive.sort_unstable();
    Err(failed(survivors_message(pid, &alive)))
}

/// SIGKILL to a process, or to a process group as a negative number. False when there is
/// something to kill that refuses the signal.
#[cfg(unix)]
fn signal(target: i32) -> bool {
    // SAFETY: plain kill(2); the callers made sure whose pid this is.
    let sent = unsafe { libc::kill(target, libc::SIGKILL) } == 0;
    let gone = || std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH);
    sent || gone()
}

#[cfg_attr(not(windows), allow(dead_code))]
/// Listening pids for `port` from `netstat -ano`. State names are localized, so a
/// listening row is recognised by its zero foreign port (`0.0.0.0:0`, `[::]:0`).
pub fn netstat_pids(text: &str, port: u16) -> Vec<u32> {
    let suffix = format!(":{port}");
    let mut pids = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [proto, local, foreign, .., pid] = fields.as_slice() else {
            continue;
        };
        if !proto.eq_ignore_ascii_case("tcp") || fields.len() != 5 {
            continue;
        }
        if local.ends_with(&suffix) && foreign.ends_with(":0") {
            if let Ok(pid) = pid.parse::<u32>() {
                if !pids.contains(&pid) {
                    pids.push(pid);
                }
            }
        }
    }
    pids
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
/// Socket inodes listening (state `0A`) on `port` in a `/proc/net/tcp*` table.
pub fn proc_listen_inodes(text: &str, port: u16) -> Vec<u64> {
    let wanted = format!(":{port:04X}");
    text.lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            (fields.len() > 9 && fields[1].ends_with(&wanted) && fields[3] == "0A")
                .then(|| fields[9].parse().ok())
                .flatten()
        })
        .collect()
}

#[cfg_attr(any(windows, target_os = "linux"), allow(dead_code))]
/// Processes from `lsof -F pc` output (`p<pid>` then `c<command>` lines).
pub fn lsof_listeners(text: &str) -> Vec<Listener> {
    let mut found: Vec<Listener> = Vec::new();
    for line in text.lines() {
        if let Some(pid) = line.strip_prefix('p').and_then(|p| p.parse().ok()) {
            if !found.iter().any(|l| l.pid == pid) {
                found.push(Listener {
                    pid,
                    name: String::new(),
                    command: None,
                });
            }
        } else if let (Some(name), Some(last)) = (line.strip_prefix('c'), found.last_mut()) {
            if last.name.is_empty() {
                last.name = name.to_owned();
            }
        }
    }
    found
}

/// `(pid, parent pid)` of every process, read in-process: `/proc/*/stat`. None if `/proc`
/// cannot be listed; then `ps` is asked.
#[cfg(target_os = "linux")]
fn parent_table() -> Option<Vec<(u32, u32)>> {
    let mut pairs = Vec::new();
    for entry in std::fs::read_dir("/proc").ok()?.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        // A process that has ended since the listing has no stat any more.
        let stat = std::fs::read_to_string(entry.path().join("stat"));
        if let Some(ppid) = stat.ok().as_deref().and_then(stat_parent) {
            pairs.push((pid, ppid));
        }
    }
    (!pairs.is_empty()).then_some(pairs)
}

/// macOS: libproc's short BSD info, which, unlike the full one, is readable for other
/// users' processes too (as `ps` shows them).
#[cfg(target_os = "macos")]
fn parent_table() -> Option<Vec<(u32, u32)>> {
    let pairs: Vec<(u32, u32)> = mac::all_pids()?
        .into_iter()
        .filter_map(|pid| Some((pid, mac::parent(pid)?)))
        .collect();
    (!pairs.is_empty()).then_some(pairs)
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
fn parent_table() -> Option<Vec<(u32, u32)>> {
    None
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
/// The parent pid in a `/proc/PID/stat` line (`pid (comm) state ppid …`; comm may hold
/// spaces and parentheses).
fn stat_parent(stat: &str) -> Option<u32> {
    stat[stat.rfind(')')? + 1..]
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

#[cfg_attr(windows, allow(dead_code))]
/// `(pid, parent pid)` rows of a `ps -o pid=,ppid=` table.
fn ps_parents(table: &str) -> Vec<(u32, u32)> {
    table
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace().map(|p| p.parse::<u32>());
            match (parts.next(), parts.next()) {
                (Some(Ok(pid)), Some(Ok(ppid))) => Some((pid, ppid)),
                _ => None,
            }
        })
        .collect()
}

#[cfg_attr(windows, allow(dead_code))]
/// `root` and everything below it from `(pid, parent pid)` pairs, children before parents.
fn descendants_first(pairs: &[(u32, u32)], root: u32) -> Vec<u32> {
    let mut order = vec![root];
    let mut at = 0;
    while at < order.len() {
        let parent = order[at];
        for &(pid, ppid) in pairs {
            if ppid == parent && pid != root && !order.contains(&pid) {
                order.push(pid);
            }
        }
        at += 1;
    }
    order.reverse();
    order
}

/// Creation time of `pid` while it still runs (Windows: 100 ns ticks; Linux: clock ticks
/// since boot; macOS: microseconds; other Unix: a hash of `ps`'s start time). Together with the
/// pid it names one process: a reused pid has a different creation time.
#[cfg(windows)]
pub(crate) fn process_started(pid: u32) -> Option<u64> {
    if pid == 0 {
        return None;
    }
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // SAFETY: the handle is checked, used for two queries and closed.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut code = 0u32;
        let running = GetExitCodeProcess(handle, &mut code) != 0 && code == STILL_ACTIVE as u32;
        let created = creation_time(handle);
        CloseHandle(handle);
        created.filter(|_| running)
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn process_started(pid: u32) -> Option<u64> {
    started_in(&process_status(pid)?)
}

#[cfg(target_os = "macos")]
fn mac_start(pid: u32, include_exited: bool) -> std::result::Result<Option<u64>, String> {
    let Some(raw_pid) = i32::try_from(pid).ok().filter(|pid| *pid > 0) else {
        return Ok(None);
    };
    // While a process exits, the kernel hides it from `proc_pidinfo` before the
    // `KERN_PROC_PID` sysctl shows it as ending: for a short time neither answers. Ask again
    // in that time instead of failing; give up only if it lasts.
    let deadline = Instant::now() + MAC_EXIT_SETTLE;
    loop {
        match mac_start_once(raw_pid, pid, include_exited) {
            Err(_) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5));
            }
            result => return result,
        }
    }
}

/// How long `mac_start` asks again for a process that is between running and ended.
#[cfg(target_os = "macos")]
const MAC_EXIT_SETTLE: Duration = Duration::from_millis(500);

#[cfg(target_os = "macos")]
fn mac_start_once(
    raw_pid: i32,
    pid: u32,
    include_exited: bool,
) -> std::result::Result<Option<u64>, String> {
    let mut info = std::mem::MaybeUninit::<libc::proc_bsdinfo>::uninit();
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    // SAFETY: proc_pidinfo writes at most size bytes to the aligned output buffer.
    let read = unsafe {
        libc::proc_pidinfo(
            raw_pid,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    if read != size {
        if !may_exist(pid) {
            return Ok(None);
        }
        // proc_pidinfo fails for a process that is exiting or has ended but was not
        // waited for yet.
        return match mac_ending_start(raw_pid) {
            Some(start) if include_exited => Ok(Some(start)),
            Some(_) => Ok(None),
            None => Err(format!("pid {pid} could not be checked")),
        };
    }
    // SAFETY: proc_pidinfo returned the complete structure.
    let info = unsafe { info.assume_init() };
    if !include_exited && info.pbi_status == libc::SZOMB {
        return Ok(None);
    }
    let micros = info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec;
    Ok(Some(micros))
}

/// The start time of a process that is exiting, or has ended but was not waited for, from
/// the `KERN_PROC_PID` sysctl; `None` if it is not such a process or the query failed.
#[cfg(target_os = "macos")]
fn mac_ending_start(pid: i32) -> Option<u64> {
    // `libc` has no `struct kinfo_proc`; its size and the offsets of `kp_proc.p_starttime`
    // (0, a `timeval`), `kp_proc.p_flag` (32, an `int`) and `kp_proc.p_stat` (36) are the
    // same on arm64 and x86_64.
    const SIZE: usize = 648;
    const FLAG: usize = 32;
    const STAT: usize = 36;
    // `P_WEXIT` from <sys/proc.h>: the process is working on exiting.
    const WEXIT: i32 = 0x0000_2000;
    let mut buffer = [0u64; SIZE / 8];
    let mut length = SIZE;
    let mut mib = [libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_PID, pid];
    // SAFETY: the buffer is writable for `length` bytes and `length` is updated by the call.
    let status = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            4,
            buffer.as_mut_ptr().cast(),
            &mut length,
            std::ptr::null_mut(),
            0,
        )
    };
    if status != 0 || length != SIZE {
        return None;
    }
    // SAFETY: the buffer holds `SIZE` initialised bytes.
    let bytes = unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), SIZE) };
    let flag = i32::from_ne_bytes(bytes[FLAG..FLAG + 4].try_into().ok()?);
    if u32::from(bytes[STAT]) != libc::SZOMB && flag & WEXIT == 0 {
        return None;
    }
    let seconds = i64::from_ne_bytes(bytes[0..8].try_into().ok()?);
    let micros = i32::from_ne_bytes(bytes[8..12].try_into().ok()?);
    u64::try_from(seconds * 1_000_000 + i64::from(micros)).ok()
}

#[cfg(target_os = "macos")]
pub(crate) fn process_started(pid: u32) -> Option<u64> {
    mac_start(pid, false).ok().flatten()
}

/// What the system says about the process, or `None` if it does not exist or the question
/// failed, see `may_exist`.
#[cfg(target_os = "linux")]
fn process_status(pid: u32) -> Option<String> {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
fn process_status(pid: u32) -> Option<String> {
    helper(&["ps", "-o", "stat=,lstart=", "-p", &pid.to_string()]).ok()
}

/// Whether there can be a process with this pid, also one that has ended and was not waited
/// for. Only `ESRCH` rules it out: a sandbox can refuse both `ps` and signals.
#[cfg(unix)]
fn may_exist(pid: u32) -> bool {
    let Some(pid) = i32::try_from(pid).ok().filter(|pid| *pid > 0) else {
        return false;
    };
    // SAFETY: signal 0 only checks; `pid` is a single process, checked to be above 0.
    let found = unsafe { libc::kill(pid, 0) } == 0;
    found || std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}

/// The creation time in a `process_status`, or `None` if the process has ended.
#[cfg(target_os = "linux")]
fn started_in(stat: &str) -> Option<u64> {
    linux_start(stat, false)
}

#[cfg(target_os = "linux")]
fn linux_start(stat: &str, include_exited: bool) -> Option<u64> {
    // `pid (comm) state …`: comm may hold spaces and parentheses, so split after the last `)`.
    let fields: Vec<&str> = stat[stat.rfind(')')? + 1..].split_whitespace().collect();
    if !include_exited && matches!(fields.first(), Some(&"Z") | Some(&"X") | None) {
        return None;
    }
    fields.get(19)?.parse().ok()
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
fn started_in(text: &str) -> Option<u64> {
    let text = text.trim();
    let (stat, start) = text.split_once(char::is_whitespace)?;
    if stat.starts_with('Z') || start.trim().is_empty() {
        return None;
    }
    // FNV-1a: only equality matters, the value is never shown.
    Some(
        start
            .trim()
            .bytes()
            .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            }),
    )
}

/// Read the start identity while the caller still owns the child, even if it exited.
pub(crate) fn child_started(child: &std::process::Child) -> Option<u64> {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        creation_time(child.as_raw_handle())
    }
    #[cfg(target_os = "linux")]
    {
        linux_start(&process_status(child.id())?, true)
    }
    #[cfg(target_os = "macos")]
    {
        mac_start(child.id(), true).ok().flatten()
    }
    #[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
    {
        process_started(child.id())
    }
}

/// Stop the process `pid` that was created at `started`, and its children. Never touches
/// another process that got the pid since. True once none of them runs, also when the
/// process was gone before (its children cannot be told apart then); false when something
/// may still run.
#[cfg(windows)]
pub(crate) fn kill_started(pid: u32, started: u64) -> bool {
    kill_started_detailed(pid, started).is_ok()
}

/// Like `kill_started`, with a reason safe to show in a session error.
#[cfg(windows)]
pub(crate) fn kill_started_detailed(pid: u32, started: u64) -> std::result::Result<(), String> {
    use windows_sys::Win32::Foundation::ERROR_INVALID_PARAMETER;
    match Held::open_for_stop(pid) {
        // Use the checked handle to stop the tree, including when the root already exited.
        Ok(held) => {
            if same_process(pid, &held, started)? {
                kill_held(pid, held, &mut process_table)
            } else {
                Ok(())
            }
        }
        // There is no such process.
        Err(ERROR_INVALID_PARAMETER) => Ok(()),
        // Another process has the pid now; less access is enough to see that.
        Err(_) if process_started(pid).is_some_and(|now| now != started) => Ok(()),
        Err(code) => Err(format!(
            "pid {pid} could not be opened: {}",
            win32_reason(code)
        )),
    }
}

#[cfg(windows)]
fn same_process(pid: u32, held: &Held, started: u64) -> std::result::Result<bool, String> {
    held.created
        .map(|created| created == started)
        .ok_or_else(|| format!("pid {pid} creation time could not be verified"))
}

/// Check whether the recorded root is still running. A failed query does not prove exit.
#[cfg(windows)]
pub(crate) fn running_started(pid: u32, started: u64) -> std::result::Result<bool, String> {
    use windows_sys::Win32::Foundation::{ERROR_INVALID_PARAMETER, ERROR_SUCCESS};
    let held = match Held::open_with(pid, Some(ERROR_SUCCESS)) {
        Ok(held) => held,
        Err(ERROR_INVALID_PARAMETER) => return Ok(false),
        // Another process has the pid now; less access is enough to see that.
        Err(_) if process_started(pid).is_some_and(|now| now != started) => return Ok(false),
        Err(code) => {
            return Err(format!(
                "pid {pid} could not be opened: {}",
                win32_reason(code)
            ));
        }
    };
    if !same_process(pid, &held, started)? {
        return Ok(false);
    }
    held.wait(Instant::now())
        .map(|exited| !exited)
        .map_err(|code| format!("pid {pid} could not be waited on: {}", win32_reason(code)))
}

/// Check whether the recorded root is still running. A failed query does not prove exit.
#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn running_started(pid: u32, started: u64) -> std::result::Result<bool, String> {
    match process_status(pid) {
        Some(status) => Ok(started_in(&status) == Some(started)),
        None if may_exist(pid) => Err(format!("pid {pid} could not be checked")),
        None => Ok(false),
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn running_started(pid: u32, started: u64) -> std::result::Result<bool, String> {
    Ok(mac_start(pid, false)? == Some(started))
}

#[cfg(target_os = "macos")]
pub(crate) fn running_legacy_mac(pid: u32) -> std::result::Result<bool, String> {
    if mac_start(pid, false)?.is_some() {
        return Err(format!(
            "pid {pid} has an older macOS start record; close the browser manually"
        ));
    }
    Ok(false)
}

/// Collect ownership evidence before asking the browser to exit.
#[cfg(windows)]
pub(crate) fn close_started(
    pid: u32,
    started: u64,
    graceful: impl FnOnce(),
) -> std::result::Result<(), String> {
    let held = match Held::open_for_stop(pid) {
        Ok(held) => held,
        Err(_) => return kill_started_detailed(pid, started),
    };
    if !same_process(pid, &held, started)? {
        return Ok(());
    }
    let mut tree = vec![(pid, held)];
    let mut unverified = Vec::new();
    if let Some((taken, table)) = process_table() {
        find_children(&mut tree, &mut unverified, taken, &table);
        graceful();
    }
    stop_held_tree(tree, unverified, &mut process_table)
}

#[cfg(unix)]
pub(crate) fn close_started(
    pid: u32,
    started: u64,
    graceful: impl FnOnce(),
) -> std::result::Result<(), String> {
    if pid <= 1 || !running_started(pid, started)? {
        return Ok(());
    }
    let raw = pid as i32;
    // SAFETY: the recorded running PID is positive and getpgid only queries it.
    let owns_group = unsafe { libc::getpgid(raw) } == raw;
    if !running_started(pid, started)? {
        return Ok(());
    }
    graceful();
    if running_started(pid, started)? {
        return kill_started_detailed(pid, started);
    }
    // A group keeps its ID while any member remains. A new leader must never be
    // signalled if the old group disappeared and the ID was reused.
    if owns_group && group_id_still_owned(pid, started) && !signal(-raw) {
        // Darwin may still have the group while its last helpers are exiting.
        // Never signal the numeric group again: its id could be reused.
        #[cfg(target_os = "macos")]
        if wait_for_group_removal(raw, Duration::from_secs(2)) {
            return Ok(());
        }
        return Err(format!("pid {pid} process group could not be stopped"));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn wait_for_group_removal(leader: i32, timeout: Duration) -> bool {
    if leader <= 1 {
        return false;
    }
    let deadline = Instant::now() + timeout;
    loop {
        // SAFETY: signal zero probes the group only. A permission error
        // cannot establish that the group is gone.
        if unsafe { libc::kill(-leader, 0) } != 0
            && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
        {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(unix)]
fn group_id_still_owned(pid: u32, started: u64) -> bool {
    #[cfg(target_os = "linux")]
    let current = process_status(pid).and_then(|stat| linux_start(&stat, true));
    #[cfg(target_os = "macos")]
    let current = mac_start(pid, true).ok().flatten();
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let current = process_started(pid);
    current.map_or_else(|| !may_exist(pid), |now| now == started)
}

#[cfg(unix)]
pub(crate) fn kill_started_detailed(pid: u32, started: u64) -> std::result::Result<(), String> {
    running_started(pid, started)?;
    if kill_started(pid, started) {
        Ok(())
    } else {
        Err(format!(
            "pid {pid} or its process group could not be stopped"
        ))
    }
}

/// `kill_started` for a process that this call started and whose pid is still its own:
/// on Windows its handle is open, on Unix nobody waited for it and it leads its own
/// process group. Its children are stopped even if it has already exited.
#[cfg(windows)]
pub(crate) fn kill_own(pid: u32) -> bool {
    Held::open_for_stop(pid).is_ok_and(|held| kill_held(pid, held, &mut process_table).is_ok())
}

#[cfg(unix)]
pub(crate) fn kill_own(pid: u32) -> bool {
    signal(-(pid as i32))
}

/// Linux: a pidfd pins the process, so the start time is checked on the process that is
/// then signalled; the signal can never reach a process that reused the pid. The group
/// signal (the session browser leads its own process group, so its helpers go too) is sent
/// only after that check, while the leader is known to be alive; a group id is not handed
/// out again while any member lives, so the remaining window needs the whole group to exit
/// and its id to be taken by a new group leader between two syscalls. Kernels without
/// pidfds (before 5.3) fall back to the check-then-kill below.
#[cfg(target_os = "linux")]
pub(crate) fn kill_started(pid: u32, started: u64) -> bool {
    if pid <= 1 || pid > i32::MAX as u32 {
        return true;
    }
    // `pid` fits: checked against i32::MAX above.
    let (pid_arg, no_flags): (libc::c_long, libc::c_long) = (pid as libc::c_long, 0);
    // SAFETY: pidfd_open(2) takes a pid and flags and returns an fd or -1; it is closed below.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid_arg, no_flags) };
    if fd < 0 {
        return match std::io::Error::last_os_error().raw_os_error() {
            Some(libc::ESRCH) => true,
            Some(libc::ENOSYS) => kill_checked(pid, started),
            // It may still run, but without a pidfd it must not be signalled.
            _ => false,
        };
    }
    let fd = fd as libc::c_int;
    let running = running_started(pid, started);
    let mut killed = running.is_ok();
    if running == Ok(true) {
        killed = signal(-(pid as i32));
        // SAFETY: pidfd_send_signal(2) on the pinned process with no siginfo and no flags;
        // the fd is ours and closed once.
        unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                libc::c_long::from(fd),
                libc::c_long::from(libc::SIGKILL),
                std::ptr::null::<libc::siginfo_t>(),
                no_flags,
            );
        }
    }
    // SAFETY: closing the fd opened above.
    unsafe { libc::close(fd) };
    killed
}

#[cfg(all(unix, not(target_os = "linux")))]
pub(crate) fn kill_started(pid: u32, started: u64) -> bool {
    kill_checked(pid, started)
}

/// Check, then kill. Residual race, accepted where no pidfd exists: the process can exit
/// and its pid be reused between the check and kill(2).
#[cfg(unix)]
fn kill_checked(pid: u32, started: u64) -> bool {
    if pid <= 1 || pid > i32::MAX as u32 {
        return true;
    }
    match running_started(pid, started) {
        Ok(true) => {}
        Ok(false) => return true,
        Err(_) => return false,
    }
    // The session browser leads its own session and process group.
    let group = signal(-(pid as i32));
    signal(pid as i32) && group
}

/// Whether `pid` owns a listening TCP socket on `port` (any local address). Used to prove a
/// DevTools port file names the recorded browser, not whatever listens there now.
#[cfg(windows)]
pub(crate) fn listens_on(pid: u32, port: u16) -> bool {
    iphelper_pids(port).is_some_and(|pids| pids.contains(&pid))
}

#[cfg(target_os = "linux")]
pub(crate) fn listens_on(pid: u32, port: u16) -> bool {
    let mut inodes = Vec::new();
    for table in ["/proc/net/tcp", "/proc/net/tcp6"] {
        if let Ok(text) = std::fs::read_to_string(table) {
            inodes.extend(proc_listen_inodes(&text, port));
        }
    }
    if inodes.is_empty() {
        return false;
    }
    let Ok(fds) = std::fs::read_dir(format!("/proc/{pid}/fd")) else {
        return false;
    };
    let wanted: Vec<String> = inodes.iter().map(|i| format!("socket:[{i}]")).collect();
    fds.flatten().any(|fd| {
        std::fs::read_link(fd.path())
            .is_ok_and(|l| wanted.iter().any(|w| l.as_os_str() == w.as_str()))
    })
}

#[cfg(target_os = "macos")]
pub(crate) fn listens_on(pid: u32, port: u16) -> bool {
    match mac::listening(&[pid], port) {
        Some(pids) => !pids.is_empty(),
        None => lsof_listens_on(pid, port),
    }
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
pub(crate) fn listens_on(pid: u32, port: u16) -> bool {
    lsof_listens_on(pid, port)
}

#[cfg(all(unix, not(target_os = "linux")))]
fn lsof_listens_on(pid: u32, port: u16) -> bool {
    // `-a` ANDs the filters: this pid's listening TCP sockets on this port.
    helper(&[
        "lsof",
        "-nP",
        "-a",
        "-p",
        &pid.to_string(),
        &format!("-iTCP:{port}"),
        "-sTCP:LISTEN",
        "-Fpc",
    ])
    .is_ok_and(|text| lsof_listeners(&text).iter().any(|l| l.pid == pid))
}

/// libproc and sysctl queries; each answers None when the system refuses or the process
/// has gone.
#[cfg(target_os = "macos")]
mod mac {
    use libc::{c_int, c_void};
    use std::mem::size_of;
    use std::ptr::null_mut;

    /// `proc_listpids` type for every process (<sys/proc_info.h>).
    const PROC_ALL_PIDS: u32 = 1;
    /// `proc_pidfdinfo` flavor that fills a `struct socket_fdinfo`.
    const PROC_PIDFDSOCKETINFO: c_int = 3;
    // `struct socket_fdinfo` (<sys/proc_info.h>; the libc crate does not define it): its
    // size and the byte offsets of the fields read here. The kernel returns the size it
    // filled, so a different layout is noticed and lsof takes over.
    const SOCKET_FDINFO_SIZE: usize = 792;
    /// `psi.soi_family`
    const SOI_FAMILY: usize = 184;
    /// `psi.soi_kind`
    const SOI_KIND: usize = 256;
    /// `psi.soi_proto.pri_tcp.tcpsi_ini.insi_lport`, in network byte order
    const TCP_LOCAL_PORT: usize = 268;
    /// `psi.soi_proto.pri_tcp.tcpsi_state`
    const TCP_STATE: usize = 344;
    const SOCKINFO_TCP: i32 = 2;
    const TSI_S_LISTEN: i32 = 1;

    /// Every pid on the system.
    pub(super) fn all_pids() -> Option<Vec<u32>> {
        // SAFETY: a null buffer only asks for the size needed.
        let size = unsafe { libc::proc_listpids(PROC_ALL_PIDS, 0, null_mut(), 0) };
        if size <= 0 {
            return None;
        }
        // Room for processes started between the two calls.
        let mut pids: Vec<c_int> = vec![0; size as usize / size_of::<c_int>() + 64];
        let capacity = (pids.len() * size_of::<c_int>()) as c_int;
        // SAFETY: the buffer has `capacity` writable bytes.
        let filled =
            unsafe { libc::proc_listpids(PROC_ALL_PIDS, 0, pids.as_mut_ptr().cast(), capacity) };
        if filled <= 0 {
            return None;
        }
        pids.truncate(filled as usize / size_of::<c_int>());
        Some(
            pids.into_iter()
                .filter(|&pid| pid > 0)
                .map(|pid| pid as u32)
                .collect(),
        )
    }

    /// The pids among `pids` that have a TCP socket listening on `port`, in ascending
    /// order. Processes whose descriptors cannot be listed (another user's, or ended) are
    /// skipped, as lsof skips them. None if a socket's details are not laid out as expected.
    pub(super) fn listening(pids: &[u32], port: u16) -> Option<Vec<u32>> {
        let entry = size_of::<libc::proc_fdinfo>();
        let mut fds: Vec<libc::proc_fdinfo> = Vec::new();
        let mut info = [0u8; SOCKET_FDINFO_SIZE];
        let mut found = Vec::new();
        for &pid in pids {
            let Ok(raw) = c_int::try_from(pid) else {
                continue;
            };
            // SAFETY: a null buffer only asks for the size needed.
            let size = unsafe { libc::proc_pidinfo(raw, libc::PROC_PIDLISTFDS, 0, null_mut(), 0) };
            if size <= 0 {
                continue;
            }
            fds.clear();
            // Room for descriptors opened between the two calls.
            let empty = libc::proc_fdinfo {
                proc_fd: 0,
                proc_fdtype: 0,
            };
            fds.resize(size as usize / entry + 16, empty);
            // SAFETY: the buffer holds `fds.len()` entries.
            let filled = unsafe {
                libc::proc_pidinfo(
                    raw,
                    libc::PROC_PIDLISTFDS,
                    0,
                    fds.as_mut_ptr().cast(),
                    (fds.len() * entry) as c_int,
                )
            };
            if filled <= 0 {
                continue;
            }
            let count = (filled as usize / entry).min(fds.len());
            for fd in &fds[..count] {
                if fd.proc_fdtype != libc::PROX_FDTYPE_SOCKET as u32 {
                    continue;
                }
                // SAFETY: the buffer has SOCKET_FDINFO_SIZE writable bytes.
                let read = unsafe {
                    libc::proc_pidfdinfo(
                        raw,
                        fd.proc_fd,
                        PROC_PIDFDSOCKETINFO,
                        info.as_mut_ptr().cast::<c_void>(),
                        SOCKET_FDINFO_SIZE as c_int,
                    )
                };
                if read <= 0 {
                    // closed since the listing
                    continue;
                }
                if read as usize != SOCKET_FDINFO_SIZE {
                    return None;
                }
                let int = |at: usize| {
                    i32::from_ne_bytes([info[at], info[at + 1], info[at + 2], info[at + 3]])
                };
                let family = int(SOI_FAMILY);
                if int(SOI_KIND) == SOCKINFO_TCP
                    && (family == libc::AF_INET || family == libc::AF_INET6)
                    && int(TCP_STATE) == TSI_S_LISTEN
                    && u16::from_be(int(TCP_LOCAL_PORT) as u16) == port
                {
                    found.push(pid);
                    break;
                }
            }
        }
        found.sort_unstable();
        Some(found)
    }

    /// The process name (`pbi_name`, else the 16-byte `pbi_comm`, which lsof shows).
    pub(super) fn name(pid: u32) -> Option<String> {
        let mut buffer = [0u8; 2 * libc::MAXCOMLEN + 1];
        let raw = c_int::try_from(pid).ok()?;
        // SAFETY: proc_name writes at most `buffer.len()` bytes and returns their count.
        let len = unsafe { libc::proc_name(raw, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
        let len = usize::try_from(len).ok().filter(|len| *len > 0)?;
        Some(String::from_utf8_lossy(&buffer[..len.min(buffer.len())]).into_owned())
    }

    /// The parent pid, from the short BSD info that is readable for any process.
    pub(super) fn parent(pid: u32) -> Option<u32> {
        let raw = c_int::try_from(pid).ok()?;
        let mut info = std::mem::MaybeUninit::<libc::proc_bsdshortinfo>::uninit();
        let size = size_of::<libc::proc_bsdshortinfo>() as c_int;
        // SAFETY: proc_pidinfo writes at most `size` bytes to the aligned output buffer.
        let read = unsafe {
            libc::proc_pidinfo(
                raw,
                libc::PROC_PIDT_SHORTBSDINFO,
                0,
                info.as_mut_ptr().cast(),
                size,
            )
        };
        // SAFETY: proc_pidinfo returned the complete structure.
        (read == size).then(|| unsafe { info.assume_init() }.pbsi_ppid)
    }

    /// The command line, as `ps -o command=` shows it: the arguments joined by spaces.
    pub(super) fn command(pid: u32) -> Option<String> {
        let raw = c_int::try_from(pid).ok()?;
        let mut limit: c_int = 0;
        let mut len = size_of::<c_int>();
        let mut name = [libc::CTL_KERN, libc::KERN_ARGMAX];
        // SAFETY: sysctl writes at most `len` bytes to `limit`.
        let read = unsafe {
            libc::sysctl(
                name.as_mut_ptr(),
                2,
                (&raw mut limit).cast(),
                &mut len,
                null_mut(),
                0,
            )
        };
        if read != 0 || limit <= 0 {
            return None;
        }
        let mut buffer = vec![0u8; limit as usize];
        let mut len = buffer.len();
        let mut name = [libc::CTL_KERN, libc::KERN_PROCARGS2, raw];
        // SAFETY: sysctl writes at most `len` bytes to the buffer and stores the count.
        let read = unsafe {
            libc::sysctl(
                name.as_mut_ptr(),
                3,
                buffer.as_mut_ptr().cast(),
                &mut len,
                null_mut(),
                0,
            )
        };
        if read != 0 {
            return None;
        }
        buffer.truncate(len);
        super::procargs_command(&buffer)
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
/// The arguments in a macOS `KERN_PROCARGS2` buffer joined by spaces: an `int` argc, the
/// executable path, NUL padding, then argc NUL-terminated arguments (and the environment).
fn procargs_command(buffer: &[u8]) -> Option<String> {
    let argc = i32::from_ne_bytes(buffer.get(..4)?.try_into().ok()?);
    let rest = &buffer[4..];
    let path_end = rest.iter().position(|&b| b == 0)?;
    let rest = &rest[path_end..];
    let start = rest.iter().position(|&b| b != 0)?;
    let args: Vec<String> = rest[start..]
        .split(|&b| b == 0)
        .take(usize::try_from(argc).ok()?)
        .map(|arg| String::from_utf8_lossy(arg).into_owned())
        .collect();
    let command = args.join(" ");
    (!command.trim().is_empty()).then_some(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checking_port_release_distinguishes_occupied_from_unverified() {
        let check = |result: Result<Vec<Listener>>| {
            let mut result = Some(result);
            wait_for_free(8080, Instant::now(), |_| result.take().unwrap())
        };
        assert!(check(Ok(Vec::new())).is_ok());

        let error = check(Ok(vec![Listener {
            pid: 123,
            name: "replacement".into(),
            command: None,
        }]))
        .unwrap_err();
        assert_eq!(error.reason, Some("port_still_in_use"));

        let error = check(Err(failed("listener query failed"))).unwrap_err();
        assert_eq!(error.reason, Some("port_lookup"));
        assert_eq!(
            error.message,
            "could not verify port 8080 is free: listener query failed"
        );
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[test]
    fn listener_ownership_is_per_pid() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(listens_on(std::process::id(), port));
        // pid 1 (init) or 4 (System) never owns this test's port.
        assert!(!listens_on(if cfg!(windows) { 4 } else { 1 }, port));
        drop(listener);
        assert!(!listens_on(std::process::id(), port));
    }

    #[test]
    fn netstat_listening_rows_by_zero_foreign_port() {
        let text = "\nActive Connections\n\n  Proto  Local Address          Foreign Address        State           PID\n  \
            TCP    0.0.0.0:5173           0.0.0.0:0              LISTENING       4242\n  \
            TCP    127.0.0.1:5173         127.0.0.1:60000        ESTABLISHED     4242\n  \
            TCP    127.0.0.1:60000        127.0.0.1:5173         ESTABLISHED     999\n  \
            TCP    [::]:5173              [::]:0                 DİNLEME         4242\n  \
            TCP    0.0.0.0:51730          0.0.0.0:0              LISTENING       7\n  \
            UDP    0.0.0.0:5173           *:*                                    11\n";
        assert_eq!(netstat_pids(text, 5173), vec![4242]);
        assert!(netstat_pids(text, 80).is_empty());
    }

    #[test]
    fn proc_net_tcp_listening_inodes() {
        let text = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   \
            0: 0100007F:1435 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 31337 1 0 100 0 0 10 0\n   \
            1: 0100007F:1435 0100007F:C350 01 00000000:00000000 00:00000000 00000000  1000        0 4444 1 0 100 0 0 10 0\n";
        assert_eq!(proc_listen_inodes(text, 5173), vec![31337]);
        assert!(proc_listen_inodes(text, 80).is_empty());
    }

    #[test]
    fn lsof_fields_group_by_pid() {
        let found = lsof_listeners("p4242\ncnode\nf12\np77\ncpython3\n");
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].pid, found[0].name.as_str()), (4242, "node"));
        assert_eq!((found[1].pid, found[1].name.as_str()), (77, "python3"));
    }

    #[test]
    fn descendants_come_before_their_parents() {
        let table =
            ps_parents("  1     0\n 10     1\n 11    10\n 12    11\n 13    10\n 20     1\n");
        assert_eq!(descendants_first(&table, 10), vec![12, 13, 11, 10]);
        assert_eq!(descendants_first(&table, 99), vec![99]);
    }

    #[test]
    fn proc_stat_parent_follows_the_last_parenthesis() {
        assert_eq!(stat_parent("42 (node) S 7 42 42 0 -1"), Some(7));
        assert_eq!(stat_parent("42 (a) b (c)) R 9 42 42 0 -1"), Some(9));
        assert_eq!(stat_parent("42 (node"), None);
    }

    #[test]
    fn macos_process_arguments_are_joined() {
        let mut buffer = 3i32.to_ne_bytes().to_vec();
        buffer.extend_from_slice(
            b"/usr/bin/python3\0\0\0\0python3\0-c\0print(1)\nprint(2)\0PATH=/bin\0",
        );
        assert_eq!(
            procargs_command(&buffer).as_deref(),
            Some("python3 -c print(1)\nprint(2)")
        );
        assert_eq!(procargs_command(&0i32.to_ne_bytes()), None);
        assert_eq!(procargs_command(b"\x01"), None);
    }

    #[test]
    fn a_command_stays_on_one_clipped_line() {
        assert_eq!(clip("python -c a\nb\tc"), "python -c a b c");
        let long = "x".repeat(201);
        assert_eq!(clip(&long), format!("{}…", &long[..200]));
        assert_eq!(clip(&long[..200]), long[..200]);
    }

    #[test]
    fn a_kill_is_one_line() {
        let listener = |pid, name: &str| Listener {
            pid,
            name: name.into(),
            command: Some("node server.js".into()),
        };
        assert_eq!(
            killed_line(5173, &[listener(42, "node")]),
            "port 5173: killed pid 42 node and its children, now free"
        );
        assert_eq!(
            killed_line(5173, &[listener(42, "node"), listener(43, "")]),
            "port 5173: killed pid 42 node, pid 43 and their children, now free"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn exits_are_seen_as_soon_as_they_happen() {
        let sleeper = || {
            std::process::Command::new("sleep")
                .arg("30")
                .spawn()
                .unwrap()
        };
        let mut children = [sleeper(), sleeper()];
        // A process of another parent: the shell ends and leaves it to launchd.
        let out = std::process::Command::new("sh")
            .args(["-c", "sleep 30 >/dev/null 2>&1 & echo $!"])
            .output()
            .unwrap();
        let other: u32 = String::from_utf8_lossy(&out.stdout).trim().parse().unwrap();
        let pids = [children[0].id(), children[1].id(), other, other];
        let exits = Exits::watch(pids.into_iter());
        assert_eq!(exits.running, 3);
        for pid in &pids[..3] {
            assert!(signal(*pid as i32));
        }
        // The children are not waited for yet: a zombie has ended.
        let start = Instant::now();
        assert!(exits.wait(start + Duration::from_secs(10)));
        assert!(start.elapsed() < Duration::from_secs(5));
        for child in &mut children {
            child.wait().unwrap();
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_process_already_gone_is_not_waited_for() {
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let pid = child.id();
        child.wait().unwrap();
        let exits = Exits::watch([pid].into_iter());
        assert_eq!(exits.running, 0);
        assert!(exits.wait(Instant::now()));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_process_that_runs_on_is_waited_for_until_the_deadline() {
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let exits = Exits::watch([child.id()].into_iter());
        let start = Instant::now();
        assert!(!exits.wait(start + Duration::from_millis(200)));
        assert!(start.elapsed() >= Duration::from_millis(200));
        child.kill().unwrap();
        child.wait().unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn libproc_finds_this_process_listening_on_ipv4_and_ipv6() {
        let ipv4 = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let ipv6 = std::net::TcpListener::bind("[::1]:0").unwrap();
        let own = std::process::id();
        for listener in [&ipv4, &ipv6] {
            let port = listener.local_addr().unwrap().port();
            // A connected socket on the same port is no listener.
            let _client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let pids = mac::all_pids().unwrap();
            assert!(pids.contains(&own));
            assert_eq!(mac::listening(&pids, port), Some(vec![own]));
            let found = listeners(port).unwrap();
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].pid, own);
            let exe = std::env::current_exe().unwrap();
            let file = exe.file_name().unwrap().to_string_lossy();
            assert!(file.starts_with(&found[0].name), "{}", found[0].name);
            let command = found[0].command.as_deref().unwrap();
            assert!(command.contains(file.as_ref()), "{command}");
        }
        let port = ipv4.local_addr().unwrap().port();
        drop(ipv4);
        assert!(listeners(port).unwrap().is_empty());
        assert_eq!(mac::parent(own), Some(std::os::unix::process::parent_id()));
        let table = parent_table().unwrap();
        assert!(table.contains(&(own, std::os::unix::process::parent_id())));
        // Other users' processes are listed too, as `ps` lists them.
        assert!(table.iter().any(|&(pid, _)| pid == 1));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn group_removal_wait_does_not_kill_or_accept_a_live_group() {
        use std::os::unix::process::CommandExt;
        let mut child = std::process::Command::new("sleep")
            .arg("1")
            .process_group(0)
            .spawn()
            .unwrap();
        let leader = child.id() as i32;
        assert!(!wait_for_group_removal(leader, Duration::ZERO));
        let reaper = std::thread::spawn(move || child.wait().unwrap());
        assert!(wait_for_group_removal(leader, Duration::from_secs(5)));
        assert!(reaper.join().unwrap().success());
    }

    /// A process seen while it exits is running or ended, never unknown: macOS hides an
    /// exiting process from `proc_pidinfo` before it shows it as a zombie, and a job that
    /// was being stopped failed with "could not be checked".
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn an_exiting_process_is_running_or_ended_never_unknown() {
        for round in 0..40 {
            let mut child = std::process::Command::new("sh")
                .args(["-c", if round % 2 == 0 { "exit 0" } else { "sleep 5" }])
                .spawn()
                .unwrap();
            let pid = child.id();
            let started = child_started(&child).unwrap();
            if round % 2 == 1 {
                // SAFETY: the child is not waited for yet, so its pid is still its own.
                assert_eq!(unsafe { libc::kill(pid as i32, libc::SIGKILL) }, 0);
            }
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                match running_started(pid, started) {
                    Ok(true) => assert!(Instant::now() < deadline, "pid {pid} kept running"),
                    Ok(false) => break,
                    Err(error) => panic!("round {round}: {error}"),
                }
            }
            // Ended but not waited for: its identity is still readable as ended.
            assert_eq!(child_started(&child), Some(started));
            child.wait().unwrap();
            assert_eq!(running_started(pid, started), Ok(false));
        }
    }

    /// A terminated browser can take seconds to end on a busy machine; reporting it as
    /// possibly running after 2 s failed `--close` while it was still ending.
    #[cfg(windows)]
    #[test]
    fn a_terminated_process_gets_longer_to_end_than_one_that_refused() {
        let start = Instant::now();
        assert_eq!(exit_limit(start, &Ok(())), start + KILLED_GRACE);
        assert_eq!(exit_limit(start, &Err(5)), start + EXIT_GRACE);
        assert!(KILLED_GRACE >= Duration::from_secs(10));
        assert_eq!(
            exit_issue(7, Ok(()), Ok(false)).unwrap(),
            "pid 7 did not exit within 10s"
        );
        assert_eq!(
            exit_issue(7, Err(5), Ok(false)).unwrap(),
            "pid 7 could not be stopped: access denied"
        );
    }

    #[test]
    fn a_child_is_newer_than_its_parent_and_older_than_the_snapshot() {
        let (parent, snapshot) = (Some(100), 500);
        assert!(is_child(parent, Some(100), snapshot));
        assert!(is_child(parent, Some(499), snapshot));
        // older than the parent: its real parent died and the pid was reused
        assert!(!is_child(parent, Some(99), snapshot));
        // created after the snapshot: a snapshot entry's pid reused before it was opened
        assert!(!is_child(parent, Some(500), snapshot));
        assert!(!is_child(parent, Some(900), snapshot));
        assert!(!is_child(None, Some(200), snapshot));
        assert!(!is_child(parent, None, snapshot));
    }

    /// `cmd` with a `ping` child; whatever still runs is stopped on drop.
    #[cfg(windows)]
    struct Family {
        root: std::process::Child,
        child: u32,
        child_held: Held,
    }

    #[cfg(windows)]
    impl Family {
        /// `command` starts `ping`, which runs for a minute. This returns after its first
        /// output: a process that is still starting ends when its parent is killed. Input
        /// and output stay open.
        #[allow(clippy::zombie_processes)] // `drop` waits for it
        fn start(command: &str) -> Self {
            use std::os::windows::process::CommandExt;
            let mut root = std::process::Command::new("cmd")
                .args(["/D", "/C", command])
                .creation_flags(0x08000000)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap();
            let limit = Instant::now() + Duration::from_secs(20);
            loop {
                let (_, table) = process_table().unwrap();
                let found = table.iter().find(|(_, parent, name)| {
                    *parent == root.id() && name.eq_ignore_ascii_case("ping.exe")
                });
                if let Some(&(child, _, _)) = found {
                    let child_held = Held::open(child).unwrap();
                    let mut family = Self {
                        root,
                        child,
                        child_held,
                    };
                    let output = family.root.stdout.as_mut().unwrap();
                    std::io::Read::read_exact(output, &mut [0]).unwrap();
                    return family;
                }
                if Instant::now() > limit {
                    let _ = root.kill();
                    let _ = root.wait();
                    panic!("ping did not start");
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        fn waiting() -> Self {
            Self::start("ping -n 60 127.0.0.1")
        }

        /// Whether the root and the child have ended.
        fn ended(&mut self) -> (bool, bool) {
            let root = matches!(self.root.try_wait(), Ok(Some(_)));
            (root, self.child_held.exited(Instant::now()))
        }
    }

    #[cfg(windows)]
    impl Drop for Family {
        fn drop(&mut self) {
            let _ = self.child_held.terminate();
            let _ = self.root.kill();
            let _ = self.root.wait();
        }
    }

    #[cfg(windows)]
    #[test]
    fn only_the_recorded_process_is_stopped_and_with_its_children() {
        let mut family = Family::waiting();
        let pid = family.root.id();
        let started = process_started(pid).unwrap();
        // Another process that reused the pid: the recorded one is gone.
        assert!(kill_started(pid, started + 1));
        assert_eq!(family.ended(), (false, false));
        assert!(kill_started(pid, started));
        assert_eq!(family.ended(), (true, true));
        assert!(kill_started(pid, started));

        // A process that has exited still leads to its children while its pid is held.
        let mut family = Family::start("start /b ping -n 60 127.0.0.1");
        family.root.wait().unwrap();
        assert_eq!(family.ended(), (true, false));
        assert!(kill_own(family.root.id()));
        assert_eq!(family.ended(), (true, true));
    }

    #[cfg(windows)]
    #[test]
    fn taskkill_is_not_called_without_a_root_handle() {
        let error = kill_tree_with(0, &mut || None, &mut |_| panic!("unpinned root")).unwrap_err();
        assert!(error.message.starts_with("pid 0 could not be opened: "));
    }

    #[cfg(windows)]
    #[test]
    fn closing_a_root_stops_its_pinned_surviving_child() {
        let mut family = Family::waiting();
        let pid = family.root.id();
        let started = process_started(pid).unwrap();
        close_started(pid, started, || family.root.kill().unwrap()).unwrap();
        assert_eq!(family.ended(), (true, true));
    }

    #[cfg(windows)]
    #[test]
    fn without_a_process_list_taskkill_runs_before_the_root_ends() {
        // taskkill fails: the root is stopped, but that is no success.
        let mut family = Family::waiting();
        let pid = family.root.id();
        let mut seen = Vec::new();
        let result = kill_tree_with(pid, &mut || None, &mut |root| {
            seen.push((root, process_started(root).is_some()));
            Err(failed("taskkill failed"))
        });
        assert_eq!(
            result.unwrap_err().message,
            format!("killed pid {pid}, but its children may still be running: taskkill failed")
        );
        assert_eq!(seen, [(pid, true)]);
        assert_eq!(family.ended(), (true, false));

        // It says that it worked: the root is stopped here if it still runs.
        let mut family = Family::waiting();
        let result = kill_tree_with(family.root.id(), &mut || None, &mut |_| Ok(()));
        assert!(result.is_ok());
        assert!(family.ended().0);

        // The real one finds the child. It stops children first and fails if the root has
        // ended by itself before its turn, so this root waits for input after `ping`.
        let mut family = Family::start("ping -n 60 127.0.0.1 & set /p x=");
        let result = kill_tree_with(family.root.id(), &mut || None, &mut |root| {
            helper(&["taskkill", "/PID", &root.to_string(), "/T", "/F"]).map(|_| ())
        });
        assert!(result.is_ok(), "{}", result.unwrap_err().message);
        assert!(family.child_held.exited(Instant::now() + EXIT_GRACE));
        assert_eq!(family.ended(), (true, true));
    }

    #[cfg(windows)]
    #[test]
    fn a_browser_is_stopped_without_taskkill_and_without_strangers() {
        // Without a process list only the root is stopped. taskkill would stop the child.
        let mut family = Family::waiting();
        let root = family.root.id();
        let held = Held::open(root).unwrap();
        assert_eq!(
            kill_held(root, held, &mut || None).unwrap_err(),
            format!("pid {root} descendants could not be checked: process snapshot unavailable")
        );
        assert_eq!(family.ended(), (true, false));

        // The same when the list can be read only once; the child was found in it.
        let mut family = Family::waiting();
        let root = family.root.id();
        let held = Held::open(root).unwrap();
        let mut looks = 0;
        assert!(kill_held(root, held, &mut || {
            looks += 1;
            process_table().filter(|_| looks == 1)
        })
        .is_err());
        assert_eq!(family.ended(), (true, true));

        // An older process whose parent had the root's pid: taskkill takes it for a child.
        let mut stranger = Family::waiting();
        let mut family = Family::waiting();
        let root = family.root.id();
        let held = Held::open(root).unwrap();
        let mut table = || {
            let (taken, mut table) = process_table()?;
            for (pid, parent, _) in &mut table {
                if *pid == stranger.child {
                    *parent = root;
                }
            }
            Some((taken, table))
        };
        assert!(kill_held(root, held, &mut table).is_ok());
        assert_eq!(family.ended(), (true, true));
        assert_eq!(stranger.ended(), (false, false));
    }

    #[cfg(windows)]
    #[test]
    fn a_process_started_during_the_kill_is_found_by_the_next_look() {
        let mut family = Family::waiting();
        let (root, child) = (family.root.id(), family.child);
        let mut looks = 0;
        let mut table = || {
            looks += 1;
            let (taken, mut table) = process_table()?;
            // The first look is from before the child existed. Later ones must still list
            // it although its parent has ended.
            table.retain(|&(pid, _, _)| looks > 1 || pid != child);
            Some((taken, table))
        };
        let mut tree = vec![(root, Held::open(root).unwrap())];
        assert_eq!(
            terminate_tree(&mut tree, &mut Vec::new(), &mut table),
            Tree::Killed
        );
        assert!(looks >= 3, "{looks}");
        assert_eq!(family.ended(), (true, true));

        // The list can be read once, but not to check that nothing is left.
        let family = Family::waiting();
        let mut looks = 0;
        let mut table = || {
            looks += 1;
            process_table().filter(|_| looks == 1)
        };
        let root = family.root.id();
        let mut tree = vec![(root, Held::open(root).unwrap())];
        assert_eq!(
            terminate_tree(&mut tree, &mut Vec::new(), &mut table),
            Tree::Fallback(format!(
                "pid {root} descendants could not be checked: process snapshot unavailable"
            ))
        );
    }

    #[cfg(windows)]
    #[test]
    fn only_an_older_protected_process_is_ruled_out_as_a_child() {
        let child = UnverifiedChild {
            pid: 42,
            reason: String::new(),
            denied_parent_started: Some(100),
        };
        assert!(child.predates_parent(&[(42, 89)]));
        for times in [&[][..], &[(43, 89)], &[(42, 0)], &[(42, 90)], &[(42, 101)]] {
            assert!(!child.predates_parent(times));
        }
        let unknown = UnverifiedChild {
            denied_parent_started: None,
            ..child
        };
        assert!(!unknown.predates_parent(&[(42, 89)]));
    }

    /// A test-owned process that exits when its input closes.
    #[cfg(windows)]
    #[allow(clippy::zombie_processes)] // tests wait on its process handle
    fn wait_for_eof() -> std::process::Child {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("cmd")
            .args(["/D", "/C", "set /p line="])
            .creation_flags(0x08000000)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap()
    }

    #[cfg(windows)]
    #[test]
    fn a_query_only_root_that_has_exited_is_confirmed() {
        use windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED;
        let mut process = wait_for_eof();
        let pid = process.id();
        let held = Held::open_with(pid, Some(ERROR_ACCESS_DENIED)).unwrap();
        let started = held.created.unwrap();
        assert_eq!(running_started(pid, started), Ok(true));
        drop(process.stdin.take());
        assert!(held.exited(Instant::now() + EXIT_GRACE));
        assert_eq!(kill_held(pid, held, &mut || Some((0, Vec::new()))), Ok(()));
        process.wait().unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn an_exit_confirmed_during_the_next_snapshot_clears_the_previous_timeout() {
        use windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED;
        let mut root = wait_for_eof();
        let mut child = wait_for_eof();
        let watched = Held::open_with(child.id(), Some(ERROR_ACCESS_DENIED)).unwrap();
        let check = Held::open_with(child.id(), Some(ERROR_ACCESS_DENIED)).unwrap();
        assert!(!check.exited(Instant::now()));
        let mut tree = vec![
            (root.id(), Held::open(root.id()).unwrap()),
            (child.id(), watched),
        ];
        let mut looks = 0;
        let mut table = || {
            looks += 1;
            if looks == 2 {
                drop(child.stdin.take());
                assert!(check.exited(Instant::now() + EXIT_GRACE));
            }
            Some((0, Vec::new()))
        };
        assert_eq!(
            terminate_tree(&mut tree, &mut Vec::new(), &mut table),
            Tree::Killed
        );
        assert_eq!(looks, 3);
        root.wait().unwrap();
        child.wait().unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_late_root_exit_still_checks_for_descendants() {
        use windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED;
        let mut root = wait_for_eof();
        let mut child = wait_for_eof();
        let root_pid = root.id();
        let child_pid = child.id();
        let held = Held::open_with(root_pid, Some(ERROR_ACCESS_DENIED)).unwrap();
        let check_root = Held::open(root_pid).unwrap();
        let check_child = Held::open(child_pid).unwrap();
        let taken = check_child.created.unwrap() + 1;
        let mut looks = 0;
        let mut table = || {
            looks += 1;
            if looks == 2 {
                drop(root.stdin.take());
                assert!(check_root.exited(Instant::now() + EXIT_GRACE));
            }
            let children = if looks >= 3 {
                vec![(child_pid, root_pid, String::new())]
            } else {
                Vec::new()
            };
            Some((taken, children))
        };
        assert_eq!(kill_held(root_pid, held, &mut table), Ok(()));
        assert!(looks >= 4, "{looks}");
        assert!(check_child.exited(Instant::now()));
        root.wait().unwrap();
        child.wait().unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn fallback_confirms_the_tree_when_the_snapshot_recovers() {
        let mut root = wait_for_eof();
        let pid = root.id();
        let held = Held::open(pid).unwrap();
        let check = Held::open(pid).unwrap();
        let mut looks = 0;
        let mut table = || {
            looks += 1;
            if looks == 1 {
                return None;
            }
            assert!(check.exited(Instant::now()));
            Some((0, Vec::new()))
        };
        assert_eq!(kill_held(pid, held, &mut table), Ok(()));
        assert!(looks >= 2, "{looks}");
        root.wait().unwrap();
    }

    /// A child that may not be stopped: its access list is empty.
    #[cfg(windows)]
    #[test]
    fn a_surviving_child_is_no_success() {
        use windows_sys::Win32::{
            Foundation::{CloseHandle, ERROR_ACCESS_DENIED},
            Security::{
                InitializeAcl, InitializeSecurityDescriptor, SetKernelObjectSecurity,
                SetSecurityDescriptorDacl, ACL, ACL_REVISION, DACL_SECURITY_INFORMATION,
                SECURITY_DESCRIPTOR,
            },
            System::Threading::OpenProcess,
        };
        const WRITE_DAC: u32 = 0x0004_0000;
        let mut family = Family::waiting();
        // SAFETY: plain-data structs filled in by the calls that initialize them, and a
        // checked handle that is closed here.
        unsafe {
            let handle = OpenProcess(WRITE_DAC, 0, family.child);
            assert!(!handle.is_null());
            let mut acl: ACL = std::mem::zeroed();
            let mut descriptor: SECURITY_DESCRIPTOR = std::mem::zeroed();
            let descriptor = (&raw mut descriptor).cast();
            let size = std::mem::size_of::<ACL>() as u32;
            assert_ne!(InitializeAcl(&mut acl, size, ACL_REVISION), 0);
            assert_ne!(InitializeSecurityDescriptor(descriptor, 1), 0);
            assert_ne!(SetSecurityDescriptorDacl(descriptor, 1, &acl, 0), 0);
            let set = SetKernelObjectSecurity(handle, DACL_SECURITY_INFORMATION, descriptor);
            assert_ne!(set, 0);
            CloseHandle(handle);
        }
        if !matches!(Held::open(family.child), Err(ERROR_ACCESS_DENIED)) {
            eprintln!("skipped: this account may open any process");
            return;
        }
        let pid = family.root.id();
        let started = process_started(pid).unwrap();
        assert!(!kill_started(pid, started));
        // `child_held` was opened before, so it can still stop the child on drop.
        assert_eq!(family.ended(), (true, false));
        assert_eq!(
            kill_tree(pid).unwrap_err().message,
            survivors_message(pid, &[family.child])
        );
        assert!(!kill_own(pid));
    }

    #[test]
    fn surviving_children_are_named() {
        assert_eq!(
            survivors_message(10, &[11, 12]),
            "killed pid 10, but could not kill its children: pid 11, 12 still running"
        );
    }
}
