"""Shared by run.py, compare.py, compare_rivals.py and ab.py: temp folders that are always
removed, child processes that are always stopped, the recorded environment, and the filter
that keeps user names, host names and home paths out of every results file."""
import atexit
import getpass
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
# Processes that run_capture() or popen() start are measured with their whole process tree:
#   Windows: the child starts suspended inside a job object (nested in any job this script is in).
#     Within a measured run (usage_begin .. usage_end) every call joins one job for the whole run, so
#     a daemon an earlier call started (a browser session) is measured while later calls use it.
#     CPU = the job's user + kernel time, memory = the largest peak private commit of one process.
#   Linux and macOS: os.wait4() rusage, CPU = user + system time of the child and the descendants it
#     waited for, memory = the largest peak resident set of one of those processes. A daemon that
#     leaves the process tree is not seen: compare.DAEMON_ARMS marks those arms.
_usage = None    # [cpu seconds, peak bytes, calls] while a measured run is open
_run_job = None  # Windows: the job object every process of the open run joins


def usage_begin():
    global _usage, _run_job
    _usage = [0.0, 0, 0]
    if WIN:
        _run_job = _k32.CreateJobObjectW(None, None) or None


def usage_end():
    """(cpu seconds, peak bytes) of the processes started since usage_begin(), or (None, None)."""
    global _usage, _run_job
    u, _usage = _usage, None
    job, _run_job = _run_job, None
    if job:
        cpu, peak = _job_usage(job)
        if u and u[2] and cpu is not None:
            return cpu + u[0], max(peak, u[1])
    return (u[0], u[1]) if u and u[2] else (None, None)


class untracked:
    """with untracked(): processes started here are not added to the open measurement (setup, cleanup)."""
    def __enter__(self):
        global _usage, _run_job
        self.saved, _usage, _run_job = (_usage, _run_job), None, None

    def __exit__(self, *exc):
        global _usage, _run_job
        _usage, _run_job = self.saved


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
    class _Popen(subprocess.Popen):
        """Popen that keeps the rusage of its child when it reaps it."""
        bench_rusage = None

        def _try_wait(self, wait_flags):
            try:
                pid, sts, ru = os.wait4(self.pid, wait_flags)
            except ChildProcessError:
                return self.pid, 0
            if pid == self.pid:
                self.bench_rusage = ru
            return pid, sts

    # Linux charges a child's ru_maxrss with the RSS of the process that forked it, here the harness
    # (about 110 MB with tiktoken loaded), so every small command would show that floor. With
    # BENCH_MAXRSS_WRAPPER=/usr/bin/time (GNU time) every command runs under it and its %M is the
    # peak instead: the floor is then GNU time's own few MB. The wrapper adds an exec to every call,
    # so a run with it is used for memory only (publish_matrix.py --peak-from), never for times.
    _WRAPPER = None if MAC else os.environ.get("BENCH_MAXRSS_WRAPPER")

    def popen(cmd, **kw):
        """subprocess.Popen that records CPU time and peak memory (see usage above)."""
        if not _WRAPPER:
            return _Popen(cmd, **kw)
        fd, out = tempfile.mkstemp(prefix="maxrss-")
        os.close(fd)
        p = _Popen([_WRAPPER, "-f", "%M", "-o", out, *map(str, cmd)], **kw)
        p.bench_maxrss_file = out
        return p

    def usage_of(p):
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
        return ru.ru_utime + ru.ru_stime, peak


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
    r = subprocess.CompletedProcess(cmd, p.returncode, out, err)
    r.cpu, r.peak = usage_of(p)
    add_usage(r.cpu, r.peak)
    return r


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


def save(path, text):
    """Write a results file, scrubbed and checked."""
    text = scrub(text)
    if leaks(text):
        sys.exit(f"not written, personal data is still in {Path(path).name}")
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text(text, encoding="utf-8", newline="")


def save_json(path, data):
    save(path, json.dumps(data, indent=1, default=str, ensure_ascii=False) + "\n")
