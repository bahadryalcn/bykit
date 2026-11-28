//! Which process listens on a local TCP port, and stopping it with its children.
use crate::{failed, input, process, Result};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

#[derive(Debug, PartialEq)]
pub struct Listener {
    pub pid: u32,
    pub name: String,
    pub command: Option<String>,
}

/// Seconds any helper program (netstat, tasklist, lsof, ps, taskkill) may run.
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
    let pids = netstat_pids(&helper(&["netstat", "-ano"])?, port);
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

/// `pid -> image name` from a ToolHelp process snapshot (same names `tasklist` prints,
/// without spawning it). Empty if the snapshot cannot be taken.
#[cfg(windows)]
fn process_names() -> BTreeMap<u32, String> {
    process_table()
        .into_iter()
        .map(|(pid, _, name)| (pid, name))
        .collect()
}

/// `(pid, parent pid, image name)` for every process, from one ToolHelp snapshot.
#[cfg(windows)]
fn process_table() -> Vec<(u32, u32, String)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    let mut names = Vec::new();
    // SAFETY: the snapshot handle is checked and closed; the entry is zeroed with
    // `dwSize` set as the API requires, and only read after a successful call.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return names;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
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
    }
    names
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
    // root cannot be terminated, let taskkill run so its error message is reported.
    if terminate_tree(pid) {
        return Ok(());
    }
    helper(&["taskkill", "/PID", &pid.to_string(), "/T", "/F"]).map(|_| ())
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
    /// Opens `pid` for termination and creation-time queries.
    fn open(pid: u32) -> Option<Held> {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::Threading::{
            GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
        };
        // SAFETY: the handle is checked and owned by the returned `Held`; the FILETIMEs
        // are plain output buffers.
        unsafe {
            let handle = OpenProcess(
                PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                pid,
            );
            if handle.is_null() {
                return None;
            }
            let zero = FILETIME {
                dwLowDateTime: 0,
                dwHighDateTime: 0,
            };
            let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
            let ok =
                GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) != 0;
            Some(Held {
                handle,
                created: ok.then(|| {
                    (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime)
                }),
            })
        }
    }

    fn terminate(&self) -> bool {
        use windows_sys::Win32::System::Threading::TerminateProcess;
        // SAFETY: `handle` is a valid process handle with PROCESS_TERMINATE access.
        unsafe { TerminateProcess(self.handle, 1) != 0 }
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

/// Terminates `root` and its descendants, deepest first. True once `root` is terminated.
///
/// Windows reuses pids, so a process whose real parent died long ago can carry a parent
/// pid that now belongs to someone in this tree. A process only counts as a child when it
/// was created at or after its parent; if either time cannot be read it is skipped.
/// Every accepted process is opened once and its handle is held until the kill is done, so
/// the pid cannot be reused between the check and `TerminateProcess`. Handles close on drop.
#[cfg(windows)]
fn terminate_tree(root: u32) -> bool {
    let Some(root_held) = Held::open(root) else {
        return false;
    };
    let table = process_table();
    let mut order: Vec<(u32, Held)> = vec![(root, root_held)];
    let mut at = 0;
    while at < order.len() {
        let parent = order[at].0;
        let parent_started = order[at].1.created;
        for &(pid, ppid, _) in &table {
            if ppid != parent || order.iter().any(|(p, _)| *p == pid) {
                continue;
            }
            let Some(child) = Held::open(pid) else {
                continue;
            };
            if let (Some(parent_at), Some(child_at)) = (parent_started, child.created) {
                if child_at >= parent_at {
                    order.push((pid, child));
                }
            }
        }
        at += 1;
    }
    let mut root_done = false;
    for (pid, held) in order.iter().rev() {
        let done = held.terminate();
        if *pid == root {
            root_done = done;
        }
    }
    root_done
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

#[allow(dead_code)]
/// `pid -> image name` from `tasklist /FO CSV /NH`.
pub fn tasklist_names(text: &str) -> BTreeMap<u32, String> {
    let mut names = BTreeMap::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.trim().split("\",\"").collect();
        if let [name, pid, ..] = fields.as_slice() {
            if let Ok(pid) = pid.parse::<u32>() {
                names.insert(pid, name.trim_start_matches('"').to_owned());
            }
        }
    }
    names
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn tasklist_csv_maps_pid_to_name() {
        let names = tasklist_names(
            "\"System Idle Process\",\"0\",\"Services\",\"0\",\"8 K\"\r\n\"node.exe\",\"4242\",\"Console\",\"1\",\"50.000 K\"\r\n",
        );
        assert_eq!(names.get(&4242).map(String::as_str), Some("node.exe"));
        assert_eq!(names.len(), 2);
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
}
