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
    let found = listeners(port)?;
    if found.is_empty() {
        return Ok(format!("port {port}: free"));
    }
    let mut lines: Vec<String> = found
        .iter()
        .map(|l| {
            let mut line = format!("port {port}: pid {} {}", l.pid, l.name);
            if let Some(command) = l.command.as_deref().filter(|c| *c != l.name) {
                line.push_str(&format!(" · {}", clip(command)));
            }
            line
        })
        .collect();
    if !kill {
        return Ok(lines.join("\n"));
    }
    let own = std::process::id();
    for listener in &found {
        if listener.pid == own {
            return Err(input("refusing to kill bykit itself"));
        }
        if listener.pid <= 4 {
            return Err(input(format!(
                "refusing to kill system process {} (pid {})",
                listener.name, listener.pid
            )));
        }
    }
    for listener in &found {
        kill_tree(listener.pid)?;
        lines.push(format!("killed pid {} and its children", listener.pid));
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        // While a killed process is torn down its fds close before its socket leaves
        // LISTEN, so "in use by no visible process" here means "still closing".
        if listeners(port).is_ok_and(|l| l.is_empty()) {
            lines.push(format!("port {port}: free"));
            return Ok(lines.join("\n"));
        }
        if Instant::now() >= deadline {
            return Err(failed(format!(
                "port {port} is still in use 5s after killing its process"
            )));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn clip(text: &str) -> String {
    const MAX: usize = 200;
    if text.chars().count() <= MAX {
        text.to_owned()
    } else {
        text.chars().take(MAX).chain(['…']).collect()
    }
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
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, INVALID_HANDLE_VALUE};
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
        CloseHandle(snapshot);
        Some((taken, names))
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

#[cfg(all(unix, not(target_os = "linux")))]
fn listeners(port: u16) -> Result<Vec<Listener>> {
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
    let held = Held::open(root);
    match terminate_tree(root, table) {
        Tree::Killed => return Ok(()),
        Tree::Survivors(alive) => return Err(failed(survivors_message(root, &alive))),
        Tree::Fallback => {}
    }
    // The root comes last: without it taskkill could no longer find its children.
    let walked = taskkill(root);
    let Ok(held) = held else {
        return walked;
    };
    held.terminate();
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
/// False when something may still run.
#[cfg(windows)]
fn kill_held(
    root: u32,
    held: &Held,
    table: &mut dyn FnMut() -> Option<(u64, ProcessTable)>,
) -> bool {
    let tree = terminate_tree(root, table);
    if tree == Tree::Fallback {
        held.terminate();
        held.exited(Instant::now() + EXIT_GRACE);
    }
    tree == Tree::Killed
}

/// How long terminated processes may take to end.
#[cfg(windows)]
const EXIT_GRACE: Duration = Duration::from_secs(2);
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
    Survivors(Vec<u32>),
    /// The process table could not be read or the root did not end, so children may still
    /// run. For `port --kill`, taskkill should walk the tree and report.
    Fallback,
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
}

#[cfg(windows)]
impl Held {
    /// Opens `pid` for termination and creation-time queries; the Win32 error code when it
    /// cannot be opened (`ERROR_ACCESS_DENIED`: it exists but may not be stopped).
    fn open(pid: u32) -> std::result::Result<Held, u32> {
        use windows_sys::Win32::Foundation::GetLastError;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
        };
        // SAFETY: the handle is checked and owned by the returned `Held`; the error code is
        // read right after the failed call.
        unsafe {
            let handle = OpenProcess(
                PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                0,
                pid,
            );
            if handle.is_null() {
                return Err(GetLastError());
            }
            Ok(Held {
                handle,
                created: creation_time(handle),
            })
        }
    }

    fn terminate(&self) -> bool {
        use windows_sys::Win32::System::Threading::TerminateProcess;
        // SAFETY: `handle` is a valid process handle with PROCESS_TERMINATE access.
        unsafe { TerminateProcess(self.handle, 1) != 0 }
    }

    /// Wait until `limit` for the process to end; any doubt counts as still running.
    fn exited(&self, limit: Instant) -> bool {
        use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        let wait = limit.saturating_duration_since(Instant::now()).as_millis() as u32;
        // SAFETY: `handle` is a valid process handle with PROCESS_SYNCHRONIZE access.
        unsafe { WaitForSingleObject(self.handle, wait) == WAIT_OBJECT_0 }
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

/// Creation time of `pid` read through a query-only handle (for a process that may not be
/// terminated), if it can be read.
#[cfg(windows)]
fn query_creation_time(pid: u32) -> Option<u64> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    // SAFETY: the handle is checked, used once and closed.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let created = creation_time(handle);
        CloseHandle(handle);
        created
    }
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
/// when `is_child` accepts its and its parent's creation times; otherwise it is skipped.
/// Every accepted process is opened once and its handle is held until the kill is done, so
/// the pid cannot be reused between the check and `TerminateProcess`. Handles close on drop.
///
/// A process can start another one until it ends (browsers restart their helpers), so the
/// search is repeated until it finds nothing new.
#[cfg(windows)]
fn terminate_tree(root: u32, table: &mut dyn FnMut() -> Option<(u64, ProcessTable)>) -> Tree {
    let Ok(held) = Held::open(root) else {
        return Tree::Fallback;
    };
    let mut tree: Vec<(u32, Held)> = vec![(root, held)];
    // children that exist but may not be stopped: reported as survivors, never skipped
    let mut alive = Vec::new();
    let mut done = 0;
    for _ in 0..MAX_LOOKS {
        let Some((taken, table)) = table() else {
            return Tree::Fallback;
        };
        find_children(&mut tree, &mut alive, taken, &table);
        if done == tree.len() {
            alive.sort_unstable();
            return if alive.is_empty() {
                Tree::Killed
            } else {
                Tree::Survivors(alive)
            };
        }
        let found = &tree[done..];
        for (_, held) in found.iter().rev() {
            held.terminate();
        }
        let limit = Instant::now() + EXIT_GRACE;
        for (pid, held) in found {
            if !held.exited(limit) {
                if *pid == root {
                    return Tree::Fallback;
                }
                alive.push(*pid);
            }
        }
        done = tree.len();
    }
    Tree::Fallback
}

/// Adds the descendants of the processes in `tree` to it, parents first, and those that
/// exist but may not be stopped to `denied`.
#[cfg(windows)]
fn find_children(
    tree: &mut Vec<(u32, Held)>,
    denied: &mut Vec<u32>,
    taken: u64,
    table: &ProcessTable,
) {
    use windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED;
    let mut at = 0;
    while at < tree.len() {
        let parent = tree[at].0;
        let parent_started = tree[at].1.created;
        for &(pid, ppid, _) in table {
            if ppid != parent || tree.iter().any(|(p, _)| *p == pid) || denied.contains(&pid) {
                continue;
            }
            let child = match Held::open(pid) {
                Ok(child) => child,
                Err(code) => {
                    // any other failure means the process is gone: skip it. An access-denied
                    // child is reported; if even its start time is unreadable, the snapshot
                    // still lists it under this parent, so report it rather than claim success.
                    if code == ERROR_ACCESS_DENIED {
                        let started = query_creation_time(pid);
                        if started.is_none() || is_child(parent_started, started, taken) {
                            denied.push(pid);
                        }
                    }
                    continue;
                }
            };
            if is_child(parent_started, child.created, taken) {
                tree.push((pid, child));
            }
        }
        at += 1;
    }
}

#[cfg(unix)]
fn kill_tree(pid: u32) -> Result<()> {
    let table = helper(&["ps", "-A", "-o", "pid=,ppid="])?;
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
    // macOS refuses to signal a group in which only exited processes are left.
    sent || gone() || process_started(target.unsigned_abs()).is_none()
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

#[cfg_attr(windows, allow(dead_code))]
/// `root` and everything below it from a `ps -o pid=,ppid=` table, children before parents.
pub fn descendants_first(table: &str, root: u32) -> Vec<u32> {
    let pairs: Vec<(u32, u32)> = table
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace().map(|p| p.parse::<u32>());
            match (parts.next(), parts.next()) {
                (Some(Ok(pid)), Some(Ok(ppid))) => Some((pid, ppid)),
                _ => None,
            }
        })
        .collect();
    let mut order = vec![root];
    let mut at = 0;
    while at < order.len() {
        let parent = order[at];
        for &(pid, ppid) in &pairs {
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
/// since boot; other Unix: a hash of `ps`'s start time), else `None`. Together with the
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

#[cfg(target_os = "linux")]
pub(crate) fn process_started(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // `pid (comm) state …`: comm may hold spaces and parentheses, so split after the last `)`.
    let fields: Vec<&str> = stat[stat.rfind(')')? + 1..].split_whitespace().collect();
    if matches!(fields.first(), Some(&"Z") | Some(&"X") | None) {
        return None;
    }
    fields.get(19)?.parse().ok()
}

#[cfg(all(unix, not(target_os = "linux")))]
pub(crate) fn process_started(pid: u32) -> Option<u64> {
    let text = helper(&["ps", "-o", "stat=,lstart=", "-p", &pid.to_string()]).ok()?;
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

/// Stop the process `pid` that was created at `started`, and its children. Never touches
/// another process that got the pid since. True once none of them runs, also when the
/// process was gone before (its children cannot be told apart then); false when something
/// may still run.
#[cfg(windows)]
pub(crate) fn kill_started(pid: u32, started: u64) -> bool {
    use windows_sys::Win32::Foundation::ERROR_INVALID_PARAMETER;
    match Held::open(pid) {
        // While `held` is open the pid cannot be reused, so this kills the checked process.
        Ok(held) => match held.created {
            Some(created) if created == started => kill_held(pid, &held, &mut process_table),
            created => created.is_some(),
        },
        // There is no such process.
        Err(ERROR_INVALID_PARAMETER) => true,
        Err(_) => query_creation_time(pid).is_some_and(|created| created != started),
    }
}

/// `kill_started` for a process that this call started and whose pid is still its own:
/// on Windows its handle is open, on Unix nobody waited for it and it leads its own
/// process group. Its children are stopped even if it has already exited.
#[cfg(windows)]
pub(crate) fn kill_own(pid: u32) -> bool {
    Held::open(pid).is_ok_and(|held| kill_held(pid, &held, &mut process_table))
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
    let mut killed = true;
    if process_started(pid) == Some(started) {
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
/// and its pid be reused between the check and kill(2). On non-Linux Unix the start time
/// comes from `ps -o lstart` (1 s resolution), so a pid reused within the same second by a
/// process of the same user would also pass the check.
#[cfg(unix)]
fn kill_checked(pid: u32, started: u64) -> bool {
    if pid <= 1 || pid > i32::MAX as u32 || process_started(pid) != Some(started) {
        return true;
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

#[cfg(all(unix, not(target_os = "linux")))]
pub(crate) fn listens_on(pid: u32, port: u16) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(any(windows, target_os = "linux"))]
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
        let table = "  1     0\n 10     1\n 11    10\n 12    11\n 13    10\n 20     1\n";
        assert_eq!(descendants_first(table, 10), vec![12, 13, 11, 10]);
        assert_eq!(descendants_first(table, 99), vec![99]);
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
            self.child_held.terminate();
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
        assert!(!kill_held(root, &held, &mut || None));
        assert_eq!(family.ended(), (true, false));

        // The same when the list can be read only once; the child was found in it.
        let mut family = Family::waiting();
        let root = family.root.id();
        let held = Held::open(root).unwrap();
        let mut looks = 0;
        assert!(!kill_held(root, &held, &mut || {
            looks += 1;
            process_table().filter(|_| looks == 1)
        }));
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
        assert!(kill_held(root, &held, &mut table));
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
        assert_eq!(terminate_tree(root, &mut table), Tree::Killed);
        assert!(looks >= 3, "{looks}");
        assert_eq!(family.ended(), (true, true));

        // The list can be read once, but not to check that nothing is left.
        let family = Family::waiting();
        let mut looks = 0;
        let mut table = || {
            looks += 1;
            process_table().filter(|_| looks == 1)
        };
        assert_eq!(terminate_tree(family.root.id(), &mut table), Tree::Fallback);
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
