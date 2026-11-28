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
    // Terminate in-process (children first); spawning taskkill costs ~400 ms. If the
    // process table cannot be read, or the root cannot be terminated, let taskkill run so
    // the tree is still walked and its error message is reported.
    match terminate_tree(pid) {
        Tree::Killed => Ok(()),
        Tree::Survivors(alive) => Err(failed(survivors_message(pid, &alive))),
        Tree::Fallback => helper(&["taskkill", "/PID", &pid.to_string(), "/T", "/F"]).map(|_| ()),
    }
}

/// What `terminate_tree` managed to do.
#[cfg(windows)]
#[derive(Debug, PartialEq)]
enum Tree {
    /// The root and every child found are gone (or going).
    Killed,
    /// The root is gone but these children could not be terminated and still run.
    Survivors(Vec<u32>),
    /// The tree could not be read (nothing was terminated) or the root could not be
    /// terminated; taskkill should walk it and report.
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
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
        };
        // SAFETY: the handle is checked and owned by the returned `Held`; the error code is
        // read right after the failed call.
        unsafe {
            let handle = OpenProcess(
                PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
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

    /// False only once the process has certainly exited; any doubt counts as running.
    fn running(&self) -> bool {
        use windows_sys::Win32::Foundation::STILL_ACTIVE;
        use windows_sys::Win32::System::Threading::GetExitCodeProcess;
        let mut code = 0u32;
        // SAFETY: `handle` has PROCESS_QUERY_LIMITED_INFORMATION; `code` is an out buffer.
        let ok = unsafe { GetExitCodeProcess(self.handle, &mut code) } != 0;
        !ok || code == STILL_ACTIVE as u32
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

/// Terminates `root` and its descendants, deepest first.
///
/// Windows reuses pids, so a process whose real parent died long ago can carry a parent
/// pid that now belongs to someone in this tree, and a snapshot entry can exit and hand
/// its pid to an unrelated process before it is opened. A process only counts as a child
/// when `is_child` accepts its and its parent's creation times; otherwise it is skipped.
/// Every accepted process is opened once and its handle is held until the kill is done, so
/// the pid cannot be reused between the check and `TerminateProcess`. Handles close on drop.
#[cfg(windows)]
fn terminate_tree(root: u32) -> Tree {
    use windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED;
    let Ok(root_held) = Held::open(root) else {
        return Tree::Fallback;
    };
    let Some((taken, table)) = process_table() else {
        return Tree::Fallback;
    };
    let mut order: Vec<(u32, Held)> = vec![(root, root_held)];
    // children that exist but may not be stopped: reported as survivors, never skipped
    let mut denied = Vec::new();
    let mut at = 0;
    while at < order.len() {
        let parent = order[at].0;
        let parent_started = order[at].1.created;
        for &(pid, ppid, _) in &table {
            if ppid != parent || order.iter().any(|(p, _)| *p == pid) || denied.contains(&pid) {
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
                order.push((pid, child));
            }
        }
        at += 1;
    }
    let mut alive = denied;
    let mut root_done = false;
    for (pid, held) in order.iter().rev() {
        let done = held.terminate() || !held.running();
        if *pid == root {
            root_done = done;
        } else if !done {
            alive.push(*pid);
        }
    }
    match (root_done, alive.is_empty()) {
        (false, _) => Tree::Fallback,
        (true, true) => Tree::Killed,
        (true, false) => {
            alive.sort_unstable();
            Tree::Survivors(alive)
        }
    }
}

#[cfg(unix)]
fn kill_tree(pid: u32) -> Result<()> {
    let table = helper(&["ps", "-A", "-o", "pid=,ppid="])?;
    for victim in descendants_first(&table, pid) {
        // SAFETY: plain kill(2) on a pid read from the process table.
        unsafe {
            libc::kill(victim as i32, libc::SIGKILL);
        }
    }
    Ok(())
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

/// Kill `pid` and its tree only if it still runs with creation time `started`; whether it
/// was killed.
#[cfg(windows)]
pub(crate) fn kill_started(pid: u32, started: u64) -> bool {
    let Ok(held) = Held::open(pid) else {
        return false;
    };
    if held.created != Some(started) || !held.running() {
        return false;
    }
    // While `held` is open the pid cannot be reused, so the walk starts at the same process.
    match terminate_tree(pid) {
        Tree::Killed | Tree::Survivors(_) => true,
        Tree::Fallback => held.terminate(),
    }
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
        return false;
    }
    // `pid` fits: checked against i32::MAX above.
    let (pid_arg, no_flags): (libc::c_long, libc::c_long) = (pid as libc::c_long, 0);
    // SAFETY: pidfd_open(2) takes a pid and flags and returns an fd or -1; it is closed below.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid_arg, no_flags) };
    if fd < 0 {
        let unsupported = std::io::Error::last_os_error().raw_os_error() == Some(libc::ENOSYS);
        return unsupported && kill_checked(pid, started);
    }
    let fd = fd as libc::c_int;
    let ours = process_started(pid) == Some(started);
    if ours {
        // SAFETY: kill(2) on the verified group, then pidfd_send_signal(2) on the pinned
        // process with no siginfo and no flags; the fd is ours and closed once.
        unsafe {
            libc::kill(-(pid as i32), libc::SIGKILL);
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
    ours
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
        return false;
    }
    // SAFETY: plain kill(2). The session browser leads its own session and process group.
    unsafe {
        libc::kill(-(pid as i32), libc::SIGKILL);
        libc::kill(pid as i32, libc::SIGKILL);
    }
    true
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

    #[test]
    fn surviving_children_are_named() {
        assert_eq!(
            survivors_message(10, &[11, 12]),
            "killed pid 10, but could not kill its children: pid 11, 12 still running"
        );
    }
}
