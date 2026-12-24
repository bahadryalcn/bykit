"""Shared by run.py, compare.py, compare_rivals.py and ab.py: temp folders that are always
removed, child processes that are always stopped, the recorded environment, and the filter
that keeps user names, host names and home paths out of every results file."""
import atexit
import getpass
import itertools
import json
import os
import platform
import re
import shutil
import signal
import socket
import stat
import subprocess
import sys
import tempfile
import time
from pathlib import Path

WIN = os.name == "nt"
MAC = sys.platform == "darwin"
REPO = Path(__file__).resolve().parent.parent

_dirs = []  # (path, may hold a browser profile)


# ------------------------------------------------------------------ temp folders and processes
def temp_dir(prefix, browser=False, parent=None):
    """A temp folder removed at exit. With browser=True, processes still naming it then are stopped."""
    d = tempfile.mkdtemp(prefix=prefix, dir=parent)
    _dirs.append((d, browser))
    return d


def child_tmp():
    """Environment that keeps the children's own temp files in a folder removed at exit: on Linux
    and macOS a killed Chromium leaves org.chromium.* folders in TMPDIR. The path is short because
    Chromium puts a socket there (at most about 104 characters). Windows needs none of this."""
    return {} if WIN else {"TMPDIR": temp_dir("bk-", browser=True, parent="/tmp")}


def remove_tree(path, wait=10.0):
    """Delete a folder: clears read-only bits (git objects on Windows) and retries for `wait`
    seconds while a closing process still holds files. False when something is left."""
    def force(func, p, _):
        os.chmod(p, 0o700 if os.path.isdir(p) else stat.S_IREAD | stat.S_IWRITE)
        func(p)

    handler = {"onexc": force} if sys.version_info >= (3, 12) else {"onerror": force}
    end = time.monotonic() + wait
    while os.path.exists(path):
        try:
            shutil.rmtree(path, **handler)
        except OSError:
            if time.monotonic() >= end:
                return False
            time.sleep(0.25)
    return True


def processes_with(marker):
    """Pids whose command line names `marker`. Callers pass the random name of a temp folder
    they created, so only processes started for this run can match."""
    if WIN:
        script = ("Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -and "
                  "$_.CommandLine.Contains($env:BENCH_MARK) } | ForEach-Object { $_.ProcessId }")
        cmd, env = ["powershell", "-NoProfile", "-NonInteractive", "-c", script], dict(os.environ, BENCH_MARK=marker)
    else:
        cmd, env = ["ps", "-A", "-ww", "-o", "pid=,command="], None
    out = subprocess.run(cmd, env=env, capture_output=True, stdin=subprocess.DEVNULL, timeout=60).stdout
    rows = [ln.split(None, 1) for ln in out.decode("utf-8", "replace").splitlines() if ln.strip()]
    return [int(r[0]) for r in rows if r[0].isdigit() and int(r[0]) != os.getpid()
            and (WIN or marker in (r[1] if len(r) > 1 else ""))]


def wait_gone(marker, seconds=5.0):
    """Wait until no process names `marker`: a session's watcher exits about a second after --close."""
    end = time.monotonic() + seconds
    while processes_with(marker):
        if time.monotonic() >= end:
            print(f"warning: a process with `{marker}` is still running", file=sys.stderr)
            return
        time.sleep(0.2)


def stop_marked(marker):
    """Stop what processes_with() finds; returns how many processes that were."""
    pids = processes_with(marker)
    for pid in pids:
        if WIN:
            subprocess.run(["taskkill", "/PID", str(pid), "/F"], capture_output=True)
        else:
            try:
                os.kill(pid, signal.SIGKILL)
            except OSError:
                pass
    return len(pids)


def kill_tree(p):
    """Stop a process this script started (a Popen not waited for yet) and its children."""
    if p.poll() is None:
        if WIN:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
        else:  # bykit gives its browser its own process group, so follow the parent links
            kids = {}
            try:
                out = subprocess.run(["ps", "-A", "-o", "pid=,ppid="], capture_output=True, text=True, timeout=30).stdout
            except (OSError, subprocess.TimeoutExpired):
                out = ""
            for ln in out.splitlines():
                pid, ppid = map(int, ln.split())
                kids.setdefault(ppid, []).append(pid)
            todo, tree = [p.pid], []
            while todo:
                found = kids.get(todo.pop(), [])
                tree += found
                todo += found
            for pid in tree:
                try:
                    os.kill(pid, signal.SIGKILL)
                except OSError:
                    pass
        p.kill()
    try:
        p.wait(10)
    except subprocess.TimeoutExpired:
        print(f"warning: process {p.pid} did not stop", file=sys.stderr)
    for pipe in (p.stdin, p.stdout, p.stderr):
        if pipe:
            pipe.close()


# ------------------------------------------------------------------ CPU time and peak memory
# Processes that run_capture() or popen() start are measured with their whole process tree, daemons
# they start included. Within a measured run (usage_begin .. usage_end) every call belongs to the run,
# so a daemon an earlier call started (a browser session) is measured while later calls use it, until
# the run ends; outside a run, each call is measured until it returns.
#   Windows: the child starts suspended inside a job object (nested in any job this script is in), one
#     job per run. CPU = the job's user + kernel time, memory = the largest peak private commit of one
#     process.
#   Linux and macOS: os.wait4() rusage covers the child and the descendants that were waited for: CPU =
#     their user + system time, memory = the largest peak resident set of one of them. A daemon that
#     detaches, or a child still running when its parent exits, is reaped by init or launchd instead,
#     so a sampler thread adds those: see "processes wait4() does not see" below.
_usage = None        # [cpu seconds, peak bytes, calls] while a measured run is open
_run_job = None      # Windows: the job object every process of the open run joins
_run_tracker = None  # Linux and macOS: the _Tracker every process of the open run is tagged for


def usage_begin():
    global _usage, _run_job, _run_tracker
    _usage = [0.0, 0, 0]
    if WIN:
        _run_job = _k32.CreateJobObjectW(None, None) or None
    else:
        _run_tracker = _Tracker()


def usage_end():
    """(cpu seconds, peak bytes) of the processes started since usage_begin(), or (None, None)."""
    global _usage, _run_job, _run_tracker
    u, _usage = _usage, None
    job, _run_job = _run_job, None
    tracker, _run_tracker = _run_tracker, None
    if job:
        cpu, peak = _job_usage(job)
        if u and u[2] and cpu is not None:
            return cpu + u[0], max(peak, u[1])
    if tracker:
        cpu, peak = tracker.close()
        if u and u[2]:
            return u[0] + cpu, max(u[1], peak)
    return (u[0], u[1]) if u and u[2] else (None, None)


class untracked:
    """with untracked(): processes started here are not added to the open measurement (setup, cleanup)."""
    def __enter__(self):
        global _usage, _run_job, _run_tracker
        self.saved, _usage, _run_job, _run_tracker = (_usage, _run_job, _run_tracker), None, None, None

    def __exit__(self, *exc):
        global _usage, _run_job, _run_tracker
        _usage, _run_job, _run_tracker = self.saved


# ------------------------------------------------------------------ several builds in turn
# paired_run.py names earlier Bykit builds here as {"v0.4.32": path}. compare.measure() then runs every
# Bykit command with each of them too, one call after the other, so that all of them see the same load.
REFERENCES = json.loads(os.environ.get("BYKIT_BENCH_REFERENCES") or "{}")
_candidate = None    # the executable the harness was started with
_build = None        # the earlier build that takes its place now
_named = False       # whether a command named the candidate since the last take_named()


def set_candidate(path):
    global _candidate
    _candidate = str(path)


class build:
    """with build(path): commands that name the candidate start this executable instead."""
    def __init__(self, path):
        self.path = path

    def __enter__(self):
        global _build
        self.saved, _build = _build, self.path

    def __exit__(self, *exc):
        global _build
        _build = self.saved


def take_named():
    global _named
    found, _named = _named, False
    return found


def _with_build(cmd):
    global _named
    if not REFERENCES or not _candidate:
        return cmd
    parts = [cmd] if isinstance(cmd, str) else [str(part) for part in cmd]
    for text in {_candidate, _candidate.replace("\\", "/")}:
        if any(text in part for part in parts):
            _named = True
            if _build:
                parts = [part.replace(text, _build.replace("\\", "/") if "/" in text else _build) for part in parts]
    return parts[0] if isinstance(cmd, str) else parts


def add_usage(cpu, peak):
    if _usage is not None and cpu is not None:
        _usage[0] += cpu
        _usage[1] = max(_usage[1], peak or 0)
        _usage[2] += 1


if WIN:
    import ctypes
    import threading
    import _winapi
    from ctypes import wintypes

    _k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    _k32.CreateJobObjectW.restype = wintypes.HANDLE
    _k32.CreateJobObjectW.argtypes = (wintypes.LPVOID, wintypes.LPCWSTR)
    _k32.AssignProcessToJobObject.argtypes = (wintypes.HANDLE, wintypes.HANDLE)
    _k32.ResumeThread.argtypes = (wintypes.HANDLE,)
    _k32.ResumeThread.restype = wintypes.DWORD
    _k32.QueryInformationJobObject.argtypes = (wintypes.HANDLE, ctypes.c_int, wintypes.LPVOID, wintypes.DWORD, wintypes.LPVOID)
    _k32.CloseHandle.argtypes = (wintypes.HANDLE,)

    class _Accounting(ctypes.Structure):
        _fields_ = [("TotalUserTime", ctypes.c_int64), ("TotalKernelTime", ctypes.c_int64),
                    ("ThisPeriodTotalUserTime", ctypes.c_int64), ("ThisPeriodTotalKernelTime", ctypes.c_int64),
                    ("TotalPageFaultCount", wintypes.DWORD), ("TotalProcesses", wintypes.DWORD),
                    ("ActiveProcesses", wintypes.DWORD), ("TotalTerminatedProcesses", wintypes.DWORD)]

    class _BasicLimits(ctypes.Structure):
        _fields_ = [("PerProcessUserTimeLimit", ctypes.c_int64), ("PerJobUserTimeLimit", ctypes.c_int64),
                    ("LimitFlags", wintypes.DWORD), ("MinimumWorkingSetSize", ctypes.c_size_t),
                    ("MaximumWorkingSetSize", ctypes.c_size_t), ("ActiveProcessLimit", wintypes.DWORD),
                    ("Affinity", ctypes.c_size_t), ("PriorityClass", wintypes.DWORD), ("SchedulingClass", wintypes.DWORD)]

    class _ExtendedLimits(ctypes.Structure):
        _fields_ = [("BasicLimitInformation", _BasicLimits), ("IoInfo", ctypes.c_uint64 * 6),
                    ("ProcessMemoryLimit", ctypes.c_size_t), ("JobMemoryLimit", ctypes.c_size_t),
                    ("PeakProcessMemoryUsed", ctypes.c_size_t), ("PeakJobMemoryUsed", ctypes.c_size_t)]

    _create_lock = threading.Lock()

    def popen(cmd, **kw):
        """subprocess.Popen whose process tree runs in a job object: the open run's, else its own."""
        cmd = _with_build(cmd)
        real, box = _winapi.CreateProcess, {}

        def create(app, line, pattrs, tattrs, inherit, flags, *rest):
            hp, ht, pid, tid = real(app, line, pattrs, tattrs, inherit, flags | 0x4, *rest)  # CREATE_SUSPENDED
            if _run_job and _k32.AssignProcessToJobObject(_run_job, int(hp)):
                _usage[2] += 1  # measured with the whole run in usage_end()
                job = None
            else:
                job = _k32.CreateJobObjectW(None, None)
                if job and not _k32.AssignProcessToJobObject(job, int(hp)):
                    _k32.CloseHandle(job)
                    job = None
            box["job"] = job
            _k32.ResumeThread(int(ht))
            return hp, ht, pid, tid

        with _create_lock:
            _winapi.CreateProcess = create
            try:
                p = subprocess.Popen(cmd, **kw)
            finally:
                _winapi.CreateProcess = real
        p.bench_job = box.get("job")
        return p

    def usage_of(p):
        """(cpu seconds, peak bytes) of a finished popen() process tree in its own job, else (None, None)."""
        job, p.bench_job = getattr(p, "bench_job", None), None
        return _job_usage(job) if job else (None, None)

    def _job_usage(job):
        """(cpu seconds, peak bytes) of a job object; closes its handle."""
        try:
            acc, ext = _Accounting(), _ExtendedLimits()
            if not (_k32.QueryInformationJobObject(job, 1, ctypes.byref(acc), ctypes.sizeof(acc), None)
                    and _k32.QueryInformationJobObject(job, 9, ctypes.byref(ext), ctypes.sizeof(ext), None)):
                return None, None
            return (acc.TotalUserTime + acc.TotalKernelTime) / 1e7, ext.PeakProcessMemoryUsed
        finally:
            _k32.CloseHandle(job)
else:
    import threading

    class _Popen(subprocess.Popen):
        """Popen that keeps the rusage of its child when it reaps it."""
        bench_rusage = None

        def _try_wait(self, wait_flags):
            try:
                pid, sts, ru = os.wait4(self.pid, wait_flags)
            except ChildProcessError:
                _children.pop(self.pid, None)
                return self.pid, 0
            if pid == self.pid:
                self.bench_rusage = ru
                if pid in _children:  # its descendants still alive are now outside the tree
                    _reaped[pid] = (_children.pop(pid), ru.ru_utime + ru.ru_stime)
                if getattr(self, "bench_tracker", None):
                    self.bench_tracker.ended = time.monotonic()
            return pid, sts

    # Linux charges a child's ru_maxrss with the RSS of the process that forked it, here the harness
    # (about 110 MB with tiktoken loaded), so every small command would show that floor. With
    # BENCH_MAXRSS_WRAPPER=/usr/bin/time (GNU time) every command runs under it and its %M is the
    # peak instead: the floor is then GNU time's own few MB. The wrapper adds an exec to every call,
    # so a run with it is used for memory only (publish_matrix.py --peak-from), never for times.
    _WRAPPER = None if MAC else os.environ.get("BENCH_MAXRSS_WRAPPER")

    def popen(cmd, **kw):
        """subprocess.Popen that records CPU time and peak memory (see usage above)."""
        cmd = _with_build(cmd)
        tracker = _run_tracker or _Tracker()
        kw["env"] = dict(os.environ if kw.get("env") is None else kw["env"], **{_TAG: tracker.tag})
        out = None
        if _WRAPPER:
            fd, out = tempfile.mkstemp(prefix="maxrss-")
            os.close(fd)
            cmd = [_WRAPPER, "-f", "%M", "-o", out, *map(str, cmd)]
        p = _Popen(cmd, **kw)
        _children[p.pid] = tracker.tag
        p.bench_maxrss_file = out
        p.bench_tracker = None if tracker is _run_tracker else tracker  # the run's is read in usage_end()
        tracker.open()
        return p

    def usage_of(p):
        tracker, p.bench_tracker = getattr(p, "bench_tracker", None), None
        cpu_out, peak_out = tracker.close() if tracker else (0.0, 0)
        ru = getattr(p, "bench_rusage", None)
        if ru is None:
            return None, None
        peak = ru.ru_maxrss * (1 if MAC else 1024)
        out = getattr(p, "bench_maxrss_file", None)
        if out:
            try:
                last = Path(out).read_text(errors="replace").strip().splitlines()[-1]
                peak = int(last) * 1024  # GNU time's %M is in KB
            except (OSError, ValueError, IndexError):
                peak = None
            finally:
                Path(out).unlink(missing_ok=True)
        return ru.ru_utime + ru.ru_stime + cpu_out, None if peak is None else max(peak, peak_out)

    # -------------------------------------------------------------- processes wait4() does not see
    # wait4() sees a process only when every parent up to the child this script started waits for it.
    # A daemon that detaches (double fork, setsid) is reaped by init or launchd instead, and so are
    # the children of a parent that exits without waiting for them. popen() puts _TAG=<tracker tag>
    # in the child's environment; every _INTERVAL seconds while a tracker is open, a sampler thread
    # lists all processes. A new one belongs to a tracker when its parent does (so a browser started
    # with a cleaned environment still counts), else when its environment carries the tag (a daemon
    # whose parent has already exited). Each is read from the kernel: its own user + system time, the
    # time of the children it has reaped, and its resident set (Linux: VmHWM, the process's own peak;
    # macOS: the largest resident size sampled).
    # CPU, each process counted once:
    #   - a process in the tree of a live child counts through that child's wait4() total; one outside
    #     every such tree (its parent is init/launchd) counts with its latest sample;
    #   - when a process exits, its last sample (own + reaped) is owed by its parent until the parent's
    #     reaped time has grown by as much (a child leaves the list before its parent reaps it). What a
    #     parent still owes when it exits was never reaped: it is owed by the next parent up, or counted
    #     when there is none to report it (init/launchd; or this script, for which a child's final
    #     reaped time is its wait4() total minus its last own time);
    #   - the CPU an outside process uses in its last interval before init/launchd reaps it is lost,
    #     and so is a process born and gone between two samples whose parent never reaps it: a lower
    #     bound;
    #   - a run counts only processes started for it: a daemon left from an earlier run is not counted
    #     again (the Windows job of that run holds it too).
    # Peak memory: the largest resident set sampled of any tracked process, or wait4()'s ru_maxrss.
    _TAG = "BENCH_USAGE_TAG"
    _INTERVAL = 0.02
    _lock = threading.Lock()
    _busy = threading.Event()  # set while a tracker is open
    _active = {}     # tag -> open _Tracker
    _tags = {}       # pid -> tag (None = not ours) of every process seen, dropped when it exits
    _depth = {}      # pid -> how many ancestors it had among the processes seen when it was found
    _children = {}   # pid -> tag of this script's popen() children not reaped yet
    _reaped = {}     # pid -> (tag, wait4() cpu seconds) of reaped children, until a sample settles them
    _sampler = None
    _ids = itertools.count(1)

    class _Tracker:
        """CPU and peak memory that wait4() does not report, of the processes started under one tag."""
        def __init__(self):
            self.tag = f"{os.getpid()}.{next(_ids)}"
            self.last = {}  # pid -> (own cpu seconds, reaped children's, ppid, depth, outside) of a live process
            self.owed = {}  # pid -> [its reaped time when the debt began, {exited child: cpu seconds}]
            self.gone = 0.0  # CPU of exited processes that wait4() will not report
            self.peak = 0
            self.ended = None  # a single call's tracker: when the call's child was reaped

        def open(self):
            global _sampler
            if self.tag in _active:  # a run's tracker after its first call: no lock in the timed call
                return
            with _lock:
                if self.tag not in _active:
                    _active[self.tag] = self
                    _busy.set()
            if _sampler is None:
                _sampler = threading.Thread(target=_sample_loop, name="bench-usage", daemon=True)
                _sampler.start()

        def close(self):
            """(cpu seconds, peak bytes) beyond wait4(), sampled once more now unless the sampler has
            closed this already (a call whose numbers nobody asked for in time)."""
            with _lock:
                if self.tag in _active:
                    _tick()
                    _finish(self)
            return self.gone + sum(own + reaped + self.unpaid(pid, reaped)
                                   for pid, (own, reaped, *_, out) in self.last.items() if out), self.peak

        def unpaid(self, pid, reaped):
            """CPU of exited children that the reaped time of `pid` does not show yet."""
            base, kids = self.owed.get(pid, (0.0, {}))
            return max(0.0, sum(kids.values()) - (reaped - base))

    def _finish(tracker):
        del _active[tracker.tag]
        for pid in [p for p, (tag, _) in list(_reaped.items()) if tag == tracker.tag]:  # the main thread adds
            del _reaped[pid]
        if not _active:
            _busy.clear()

    def _sample_loop():
        while True:
            _busy.wait()
            time.sleep(_INTERVAL)
            with _lock:
                if _active:
                    start = time.monotonic()
                    try:
                        _tick()
                    except Exception as e:  # never stop the sampler; the numbers stay a lower bound
                        print(f"warning: process sampler: {e!r}", file=sys.stderr)
                    for tracker in [t for t in _active.values() if t.ended is not None and t.ended < start]:
                        _finish(tracker)  # its call has returned: its numbers are those of this sample

    def _tick():
        """One sample of every tracked process (call with _lock held)."""
        me, alive = os.getpid(), _pids()
        kids = dict(_children)  # a stable copy: the main thread adds and reaps children meanwhile
        for pid in _tags.keys() - alive:
            del _tags[pid], _depth[pid]
        new = {pid: _parent(pid) for pid in alive - _tags.keys() - kids.keys() - {me}}  # pid -> (ppid, same user)

        def tag_of(pid, depth=0):
            if pid in _tags:
                return _tags[pid]
            if pid in kids:
                return kids[pid]
            info = new.get(pid)
            if not info or depth > 64:
                return None
            ppid, mine = info
            if ppid == me:
                return _SKIP  # a child popen() has not registered yet: look again next time
            tag = tag_of(ppid, depth + 1)
            if tag is _SKIP:
                return _SKIP
            if tag is None and mine:
                tag = _env_tag(pid)
            _tags[pid], _depth[pid] = tag, _depth.get(ppid, 0) + 1
            return tag

        for pid in new:
            tag_of(pid)
        # Parents first, so a parent's reaped time never holds a child's exit that came after the
        # child's own sample: a debt (see above) starts from the parent's previous sample.
        tracked = [(pid, tag, 0) for pid, tag in kids.items()]
        tracked += [(pid, tag, _depth[pid]) for pid, tag in _tags.items() if tag in _active]
        members = {}  # pid -> (ppid, own cpu, reaped cpu, peak, tracker)
        for pid, tag, _ in sorted(tracked, key=lambda x: x[2]):
            s = _sample(pid) if tag in _active and pid in alive else None
            if s:
                members[pid] = (*s, _active[tag])

        def outside(pid):
            for _ in range(64):
                if pid in kids or pid == me:
                    return False
                if pid not in members:
                    return True
                pid = members[pid][0]
            return True

        for tracker in _active.values():
            done = [p for p in tracker.last.keys() | tracker.owed.keys() if p not in members and p not in kids]
            for pid in sorted(done, key=lambda p: -tracker.last[p][3] if p in tracker.last else 0):  # children first
                own, reaped, ppid, *_ = tracker.last.pop(pid, (0.0, 0.0, None, 0, False))
                if pid in _reaped:  # a child of this script: wait4() has its time, but not what it never reaped
                    tracker.gone += tracker.unpaid(pid, _reaped.pop(pid)[1] - own)
                else:
                    cpu = own + reaped + tracker.unpaid(pid, reaped)
                    if ppid in tracker.last or ppid in kids or ppid in _reaped:  # its parent may still reap it
                        base = tracker.last[ppid][1] if ppid in tracker.last else 0.0
                        tracker.owed.setdefault(ppid, [base, {}])[1][pid] = cpu
                    else:  # reaped by init/launchd, or its parent exited too: nobody else will report it
                        tracker.gone += cpu
                tracker.owed.pop(pid, None)
        for pid, (ppid, own, reaped, peak, tracker) in members.items():
            tracker.last[pid] = (own, reaped, ppid, _depth.get(pid, 0), outside(pid))
            tracker.peak = max(tracker.peak, peak)
            tracker.owed.get(ppid, (0.0, {}))[1].pop(pid, None)  # seen again: its sample failed once
        for tracker in _active.values():
            for pid in [p for p in tracker.owed if p in tracker.last]:
                if not tracker.unpaid(pid, tracker.last[pid][1]):
                    del tracker.owed[pid]

    _SKIP = object()

    if MAC:
        import ctypes

        _libc = ctypes.CDLL("/usr/lib/libSystem.B.dylib", use_errno=True)

        class _ShortInfo(ctypes.Structure):  # struct proc_bsdshortinfo
            _fields_ = [("pid", ctypes.c_uint32), ("ppid", ctypes.c_uint32), ("pgid", ctypes.c_uint32),
                        ("status", ctypes.c_uint32), ("comm", ctypes.c_char * 16), ("flags", ctypes.c_uint32),
                        ("uid", ctypes.c_uint32), ("gid", ctypes.c_uint32), ("ruid", ctypes.c_uint32),
                        ("rgid", ctypes.c_uint32), ("svuid", ctypes.c_uint32), ("svgid", ctypes.c_uint32),
                        ("rfu", ctypes.c_uint32)]

        class _Rusage(ctypes.Structure):  # struct rusage_info_v2
            _fields_ = [("uuid", ctypes.c_uint8 * 16)] + [(name, ctypes.c_uint64) for name in (
                "user_time", "system_time", "pkg_idle_wkups", "interrupt_wkups", "pageins", "wired_size",
                "resident_size", "phys_footprint", "proc_start_abstime", "proc_exit_abstime", "child_user_time",
                "child_system_time", "child_pkg_idle_wkups", "child_interrupt_wkups", "child_pageins",
                "child_elapsed_abstime", "diskio_bytesread", "diskio_byteswritten")]

        class _Timebase(ctypes.Structure):
            _fields_ = [("numer", ctypes.c_uint32), ("denom", ctypes.c_uint32)]

        _libc.proc_pidinfo.argtypes = (ctypes.c_int, ctypes.c_int, ctypes.c_uint64, ctypes.c_void_p, ctypes.c_int)
        _libc.proc_pid_rusage.argtypes = (ctypes.c_int, ctypes.c_int, ctypes.c_void_p)
        _libc.proc_listallpids.argtypes = (ctypes.c_void_p, ctypes.c_int)
        _libc.sysctl.argtypes = (ctypes.POINTER(ctypes.c_int), ctypes.c_uint, ctypes.c_void_p,
                                 ctypes.POINTER(ctypes.c_size_t), ctypes.c_void_p, ctypes.c_size_t)
        _tb = _Timebase()
        _libc.mach_timebase_info(ctypes.byref(_tb))
        _SECONDS = _tb.numer / _tb.denom / 1e9  # rusage times are Mach ticks (24 MHz on Apple silicon)
        _UID = os.getuid()
        _short, _ru = _ShortInfo(), _Rusage()
        _args = ctypes.create_string_buffer(1 << 20)  # KERN_PROCARGS2: argc, path, argv, then environment
        _KEY = b"\0" + _TAG.encode() + b"="
        _list = (ctypes.c_int * 4096)()

        def _pids():
            global _list
            n = _libc.proc_listallpids(_list, ctypes.sizeof(_list))
            while n >= len(_list):  # full: there may be more
                _list = (ctypes.c_int * (2 * n))()
                n = _libc.proc_listallpids(_list, ctypes.sizeof(_list))
            return set(_list[:max(n, 0)]) - {0}

        def _parent(pid):
            ok = _libc.proc_pidinfo(pid, 13, 0, ctypes.byref(_short), ctypes.sizeof(_short)) == ctypes.sizeof(_short)
            return (_short.ppid, _short.uid == _UID) if ok else None  # 13: PROC_PIDT_SHORTBSDINFO

        def _env_tag(pid):
            size = ctypes.c_size_t(ctypes.sizeof(_args))
            if _libc.sysctl((ctypes.c_int * 3)(1, 49, pid), 3, _args, ctypes.byref(size), None, 0):
                return None  # 1, 49: CTL_KERN, KERN_PROCARGS2
            data = ctypes.string_at(_args, size.value)
            start = data.find(_KEY) + len(_KEY)
            if start < len(_KEY):
                return None
            end = data.find(b"\0", start)
            return data[start:end if end >= 0 else len(data)].decode("ascii", "replace")

        def _sample(pid):
            """(ppid, own cpu seconds, reaped children's, resident bytes now), None once it has exited."""
            info = _parent(pid)
            if not info or _libc.proc_pid_rusage(pid, 2, ctypes.byref(_ru)):  # 2: RUSAGE_INFO_V2
                return None
            return (info[0], (_ru.user_time + _ru.system_time) * _SECONDS,
                    (_ru.child_user_time + _ru.child_system_time) * _SECONDS, _ru.resident_size)
    else:
        _HZ = os.sysconf("SC_CLK_TCK")
        _KEY = _TAG.encode() + b"="

        def _pids():
            return {int(n) for n in os.listdir("/proc") if n.isdigit()}

        def _stat(pid):
            with open(f"/proc/{pid}/stat", "rb") as f:
                fields = f.read().rsplit(b")", 1)[1].split()  # the name before it may hold spaces
            return int(fields[4 - 3]), fields  # fields[0] is field 3 (state), so field n is fields[n - 3]

        def _parent(pid):
            try:
                return _stat(pid)[0], True  # environ itself says whether it is readable
            except (OSError, ValueError, IndexError):
                return None

        def _env_tag(pid):
            try:
                with open(f"/proc/{pid}/environ", "rb") as f:
                    env = f.read()
            except OSError:
                return None
            return next((v[len(_KEY):].decode("ascii", "replace") for v in env.split(b"\0") if v.startswith(_KEY)), None)

        def _sample(pid):
            """(ppid, own cpu seconds, reaped children's, peak resident bytes), None once it is gone."""
            try:
                ppid, fields = _stat(pid)
                own = (int(fields[14 - 3]) + int(fields[15 - 3])) / _HZ  # utime, stime
                reaped = (int(fields[16 - 3]) + int(fields[17 - 3])) / _HZ  # cutime, cstime
            except (OSError, ValueError, IndexError):
                return None
            peak = 0
            try:
                with open(f"/proc/{pid}/status", "rb") as f:
                    peak = next((int(ln.split()[1]) * 1024 for ln in f if ln.startswith(b"VmHWM:")), 0)
            except (OSError, ValueError, IndexError):
                pass  # a zombie has no memory lines
            return ppid, own, reaped, peak


def run_capture(cmd, timeout, input=None, **kw):
    """subprocess.run(capture_output=True), but a timeout or Ctrl-C stops the whole child tree.
    The result also has .cpu (seconds) and .peak (bytes), None where they could not be read."""
    p = popen(cmd, stdin=subprocess.DEVNULL if input is None else subprocess.PIPE,
              stdout=subprocess.PIPE, stderr=subprocess.PIPE, **kw)
    try:
        out, err = p.communicate(input, timeout=timeout)
    except BaseException:
        kill_tree(p)
        usage_of(p)
        raise
    r = _Done(cmd, p.returncode, out, err)
    if WIN or _usage is not None or _WRAPPER:  # the wrapper's file is removed in usage_of()
        r.cpu, r.peak = usage_of(p)
        add_usage(r.cpu, r.peak)
    else:  # a call of its own on Linux or macOS: its last process sample waits until .cpu is read
        r.bench_popen = p
    return r


class _Done(subprocess.CompletedProcess):
    """What run_capture() returns. A call's last process sample takes a fraction of a millisecond,
    which must not count in the caller's timing, so it is taken when .cpu or .peak is first read."""
    def __getattr__(self, name):
        if name not in ("cpu", "peak") or "bench_popen" not in self.__dict__:
            raise AttributeError(name)
        self.cpu, self.peak = usage_of(self.__dict__.pop("bench_popen"))
        return getattr(self, name)


def check_python():
    """The Python arms start sys.executable. In a Windows venv that is a launcher which starts the
    real Python as a second process: slower Python arms, and the wrong pid in the port rows."""
    if WIN and sys.prefix != sys.base_prefix:
        sys.exit("run this with the base Python, not a venv (a Windows venv starts a second process per "
                 "call); put extra packages in a folder on PYTHONPATH instead")


def exit_on_signals():
    """A terminated script still runs its `finally` blocks and the cleanup below."""
    for name in ("SIGTERM", "SIGBREAK"):
        if hasattr(signal, name):
            signal.signal(getattr(signal, name), lambda *_: sys.exit(143))


@atexit.register
def _cleanup():
    for d, browser in reversed(_dirs):
        if not os.path.exists(d):
            continue
        if browser:
            n = stop_marked(Path(d).name)
            if n:
                print(f"warning: stopped {n} leftover process(es) of this run", file=sys.stderr)
        if not remove_tree(d):
            print(f"warning: could not remove {d}", file=sys.stderr)


# ------------------------------------------------------------------ what this bykit can do
REFUSED = re.compile(r"not implemented|unexpected argument|unrecognized subcommand|YAML and TOML are read-only")


def missing_feature(cmd, env, cwd=None):
    """The reason to skip a bykit arm ('' = run it). Only a refusal that means "this version does
    not have it" counts; any other failure stays in the table as a wrong answer."""
    r = run_capture(cmd, 120, env=env, cwd=cwd)
    text = (r.stdout + r.stderr).decode("utf-8", "replace")
    m = REFUSED.search(text) if r.returncode else None
    if not m:
        return ""
    line = next(ln for ln in text.splitlines() if m.group(0) in ln)
    return f"this bykit does not have it ({line.strip()})"


# ------------------------------------------------------------------ environment
def find_browser():
    """BYKIT_BROWSER, else an installed Chromium-family browser (Edge before Chrome on Windows,
    Chrome first elsewhere, like bykit's own search), else None."""
    cands = [os.environ.get("BYKIT_BROWSER")]
    if WIN:
        for root in ("PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"):
            if os.environ.get(root):
                cands += [os.path.join(os.environ[root], rel) for rel in
                          (r"Microsoft\Edge\Application\msedge.exe", r"Google\Chrome\Application\chrome.exe")]
    elif MAC:
        for app in ("Google Chrome", "Microsoft Edge", "Chromium"):
            for root in ("/Applications", os.path.expanduser("~/Applications")):
                cands.append(f"{root}/{app}.app/Contents/MacOS/{app}")
    if not WIN:
        cands += [shutil.which(n) for n in ("google-chrome", "google-chrome-stable", "chromium", "chromium-browser",
                                            "microsoft-edge", "microsoft-edge-stable")]
    return next((c for c in cands if c and os.path.isfile(c)), None)


def version(cmd, env=None):
    """First line of a version command, or None when it cannot run."""
    try:
        r = subprocess.run(cmd, capture_output=True, stdin=subprocess.DEVNULL, timeout=60, env=env)
    except (OSError, TypeError, subprocess.TimeoutExpired):
        return None
    out = r.stdout.decode("utf-8", "replace").strip()
    return out.splitlines()[0].strip() if r.returncode == 0 and out else None


def browser_version(path):
    if not path:
        return None
    if WIN:  # chrome.exe --version opens a window there, so read the file's version instead
        v = version(["powershell", "-NoProfile", "-NonInteractive", "-c",
                     "(Get-Item -LiteralPath $env:BENCH_FILE).VersionInfo.ProductVersion"],
                    dict(os.environ, BENCH_FILE=path))
    else:
        v = version([path, "--version"])
    return f"{Path(path).name} {v or '(version unknown)'}"


def commit():
    """$BENCH_COMMIT (the container has no .git), else the repo's commit."""
    if os.environ.get("BENCH_COMMIT"):
        return os.environ["BENCH_COMMIT"]
    git = ["git", "-C", str(REPO)]
    head = version(git + ["rev-parse", "--short", "HEAD"])
    if not head:
        return "unknown"
    return head + (" + uncommitted changes" if version(git + ["status", "--porcelain", "--untracked-files=no"]) else "")


PROCESS_ACCOUNTING = "job object" if WIN else "wait4 and sampled descendants"


def environment(bykit, rg, label="", **tools):
    """Recorded with every result. `tools`: extra versions (None = not found), by display name."""
    system = f"{platform.system()} {platform.release()}"
    if MAC:
        system = f"macOS {platform.mac_ver()[0]}"
    elif not WIN and hasattr(platform, "freedesktop_os_release"):
        try:
            system = f"{platform.freedesktop_os_release()['PRETTY_NAME']}, kernel {platform.release()}"
        except (OSError, KeyError):
            pass
    usable = len(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else os.cpu_count()
    try:  # a container may see every CPU and still get only a share of them
        quota, period = Path("/sys/fs/cgroup/cpu.max").read_text().split()
        if quota != "max":
            usable = f"{usable} (cgroup quota: {int(quota) / int(period):g})"
    except (OSError, ValueError):
        pass
    env = {"label": label, "os": system, "machine": platform.machine(), "logical CPUs": usable,
           "bykit": version([bykit, "--version"]), "commit": commit(),
           "rg": version([rg, "--version"]), "git": version(["git", "--version"]),
           "python": platform.python_version(), "node": version(["node", "--version"])}
    # publish_matrix.py keeps daemon rows' CPU time and memory off Windows only when this is set.
    env["process accounting"] = PROCESS_ACCOUNTING
    env.update(tools)
    return env


# ------------------------------------------------------------------ nothing personal in results
_GENERIC = {"root", "user", "admin", "administrator", "runner", "runneradmin", "bench", "ubuntu",
            "localhost", "mac", "docker"}  # not personal, and real words in the reports
_SEP = r"[\\/]+"
_HOMES = re.compile(r"(?i)(?<![\w.~-])(?:[a-z]:|[\\/]+[a-z](?=[\\/]))?" + _SEP + r"(?:Users|home)" + _SEP
                    + r"(?!Public\b|<)[^\\/\s\"'`|<>]+")


def _path_re(path):
    parts = [p for p in re.split(_SEP, str(path)) if p]
    if not parts:
        return None
    head = ""
    if re.fullmatch(r"[A-Za-z]:", parts[0]):  # C:\x, and /c/x in Git Bash
        drive = parts.pop(0)[0]
        head = rf"(?:{drive}:|[\\/]{drive})"
    return re.compile(r"(?i)(?<![\w.~-])" + head + _SEP + _SEP.join(map(re.escape, parts)) + r"(?![\w.-])")


def _names():
    names = {"<host>": {socket.gethostname(), platform.node()}, "<user>": {Path.home().name}}
    try:
        names["<user>"].add(getpass.getuser())
    except (KeyError, OSError, ImportError):
        pass
    names["<host>"] |= {h.split(".")[0] for h in names["<host>"]}
    return {tag: [n for n in sorted(vals, key=len, reverse=True) if len(n) >= 3 and n.lower() not in _GENERIC]
            for tag, vals in names.items()}


_PATHS = [(r, tag) for p, tag in ((os.path.realpath(tempfile.gettempdir()), "<tmp>"), (tempfile.gettempdir(), "<tmp>"),
                                  (Path.home(), "~")) if (r := _path_re(p))]
_WORDS = [(re.compile(r"(?i)(?<![A-Za-z0-9])" + re.escape(n) + r"(?![A-Za-z0-9])"), tag)
          for tag, vals in _names().items() for n in vals]


def scrub(text):
    """Replace temp and home paths, user names and host names."""
    for pattern, tag in _PATHS + [(_HOMES, "~")] + _WORDS:
        text = pattern.sub(lambda _: tag, text)
    return text


def leaks(text):
    """What scrub() should have removed but is still there (empty = clean)."""
    return sorted({m.group(0) for pattern, _ in [p for p in _PATHS if p[1] == "~"] + [(_HOMES, "")] + _WORDS
                   for m in pattern.finditer(text)})


def raw_samples(arm):
    """Per-run values of one arm, only when paired_run.py asks for them."""
    if os.environ.get("BYKIT_BENCH_SAMPLES") != "1":
        return None
    values = samples(arm.times, arm.cpus, arm.peaks, getattr(arm, "tokens", []))
    if getattr(arm, "builds", None):
        values["builds"] = {tag: samples(*found) for tag, found in arm.builds.items()}
    return values


def samples(times, cpus, peaks, tokens=()):
    values = {
        "ms": [round(t * 1000, 3) for t in times],
        "cpuMs": [round(t * 1000, 3) for t in cpus],
        "peakMb": [round(b / 2**20, 3) for b in peaks],
        "tokens": list(tokens),
    }
    return {key: found for key, found in values.items() if found}


def save(path, text):
    """Write a results file, scrubbed and checked."""
    text = scrub(text)
    if leaks(text):
        sys.exit(f"not written, personal data is still in {Path(path).name}")
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text(text, encoding="utf-8", newline="")


def save_json(path, data):
    save(path, json.dumps(data, indent=1, default=str, ensure_ascii=False) + "\n")


# ------------------------------------------------------------------ self-test of the CPU and memory numbers
_DAEMON = r"""import os, sys, time
d, burn1, burn2, worker, mb, wait = sys.argv[1], *map(float, sys.argv[2:5]), int(sys.argv[5]), sys.argv[6] == "1"
def burn(seconds):
    end = time.process_time() + seconds
    while time.process_time() < end:
        pass
def exists(name):
    return os.path.exists(os.path.join(d, name))
if os.fork():  # the call itself returns at once, or once the daemon is ready
    while wait and not exists("ready"):
        time.sleep(0.005)
    os._exit(0)
os.setsid()
if os.fork():
    os._exit(0)  # the daemon is now reaped by init or launchd, never by the call
null = os.open(os.devnull, os.O_RDWR)
for fd in (0, 1, 2):
    os.dup2(null, fd)
block = b"x" * (mb << 20)
pid = os.fork()
if not pid:  # a worker the daemon waits for: its time reaches the daemon's reaped-children time
    burn(worker)
    os._exit(0)
os.waitpid(pid, 0)
burn(burn1)
open(os.path.join(d, "ready"), "w").close()
while not exists("stop"):
    time.sleep(0.005)
burn(burn2)
open(os.path.join(d, "done"), "w").close()
time.sleep(0.1)  # sampled once more before it exits: the check below is about the accounting
"""
_STOP = r"""import os, sys, time
d = sys.argv[1]
open(os.path.join(d, "stop"), "w").close()
while not os.path.exists(os.path.join(d, "done")):
    time.sleep(0.005)
"""
_UNREAPED = r"""import os, sys, time
r, w = os.pipe()
if not os.fork():  # in the call's tree until the call exits a moment before it: init or launchd reaps it
    end = time.process_time() + float(sys.argv[1])
    while time.process_time() < end:
        pass
    os.write(w, b".")
    time.sleep(0.005)
    os._exit(0)
os.read(r, 1)
"""


def selftest(rounds=3):
    """A double-forked daemon that burns a known amount of CPU and holds a known amount of memory:
    run as `python bench/benchenv.py selftest` (Linux, macOS). Exit code 1 when a check fails."""
    import statistics

    def daemon(burn1, burn2, worker, mb, wait=False):
        d = temp_dir("selftest-")
        r = run_capture([sys.executable, "-c", _DAEMON, d, str(burn1), str(burn2), str(worker), str(mb),
                         "1" if wait else "0"], 60)
        return d, r

    def ready(d):
        end = time.monotonic() + 30
        while not os.path.exists(os.path.join(d, "ready")) and time.monotonic() < end:
            time.sleep(0.005)

    def stop(d):
        r = run_capture([sys.executable, "-c", _STOP, d], 60)
        time.sleep(0.2)  # the daemon writes "done", then exits
        return r

    def window(burn1, burn2, worker, mb):
        """A run: one call starts the daemon, a later call stops it. (CPU, CPU wait4 saw, peak)."""
        usage_begin()
        try:
            d, r1 = daemon(burn1, burn2, worker, mb)
            ready(d)
            r2 = stop(d)
        finally:
            cpu, peak = usage_end()
        return cpu, r1.cpu + r2.cpu, peak

    def leftover():
        """A daemon started in one run burns 0.4 s in the next run: that run must not count it."""
        usage_begin()
        try:
            d, _ = daemon(0, 0.4, 0, 0)
            ready(d)
        finally:
            usage_end()
        usage_begin()
        try:
            r = stop(d)
        finally:
            cpu, _ = usage_end()
        return cpu - r.cpu

    def one_call():
        """A call that returns once its daemon has worked: counted until the call returns."""
        d, r = daemon(0.3, 0, 0.2, 0, wait=True)
        stop(d)
        return r.cpu

    def unreaped():
        """A call whose child burns 0.3 s and outlives it: CPU beyond wait4()."""
        usage_begin()
        try:
            r = run_capture([sys.executable, "-c", _UNREAPED, "0.3"], 60)
        finally:
            cpu, _ = usage_end()
        return cpu - r.cpu

    def median(fn, *args):
        return [statistics.median(x) for x in zip(*(fn(*args) for _ in range(rounds)))]

    floor = median(window, 0, 0, 0, 200)
    busy = median(window, 0.3, 0.2, 0.2, 200)
    call = statistics.median(one_call() for _ in range(rounds))
    left = statistics.median(leftover() for _ in range(rounds))
    orphan = statistics.median(unreaped() for _ in range(rounds))
    added = busy[0] - floor[0]
    # Lower bounds allow one sampling interval lost at an exit, plus Linux's 10 ms clock ticks, in
    # which /proc rounds each of utime, stime, cutime and cstime down.
    slack = _INTERVAL + (0 if MAC else 0.04)

    def within(value, low, high):
        return (f"{value * 1000:.0f} ms", f"{(low - slack) * 1000:.0f} to {high * 1000:.0f} ms",
                low - slack <= value <= high)

    checks = [
        ("run: daemon burns 0.3 s + 0.2 s, worker 0.2 s, holds 200 MB; CPU minus the same daemon idle",
         *within(added, 0.7, 0.8)),
        ("  same run: CPU that wait4() alone saw", f"{busy[1] * 1000:.0f} ms", "(the old number)", True),
        ("  same run: peak memory", f"{busy[2] / 2**20:.0f} MB", "at least 200 MB", busy[2] >= 200 << 20),
        ("one call that returns once its daemon has burnt 0.3 s and its worker 0.2 s", *within(call, 0.5, 0.7)),
        ("a daemon of an earlier run burns 0.4 s: CPU counted for it in this run",
         f"{left * 1000:.0f} ms", "under 50 ms", left < 0.05),
        ("a child burns 0.3 s, then outlives the call by 5 ms: CPU beyond what wait4() saw",
         *within(orphan, 0.3, 0.35)),
    ]
    print(f"{platform.system()}, sampling every {_INTERVAL * 1000:.0f} ms, median of {rounds} rounds")
    for name, got, want, ok in checks:
        print(f"{'ok  ' if ok else 'FAIL'} {name}: {got} (want {want})")
    return all(ok for *_, ok in checks)


if __name__ == "__main__":
    if sys.argv[1:] != ["selftest"] or WIN:
        sys.exit("usage: python bench/benchenv.py selftest   (Linux, macOS; Windows uses job objects)")
    sys.exit(0 if selftest() else 1)
