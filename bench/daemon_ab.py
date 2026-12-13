"""Isolated local A/B benchmark for a Bykit stdio worker experiment.

Compares normal one-shot `bykit` CLI invocations against a persistent stdio
worker (`bykit daemon --stdio --idle-seconds 600`) inside a disposable
synthetic Git fixture. The stdio worker does not cache file bytes across
requests on any platform; this benchmark measures process-spawn savings
(cold first-request vs warm repeats) while verifying byte-exact parity and
rewrite/delete/rejection correctness. Not for public benchmark claims.
"""

from __future__ import annotations

import argparse
import atexit
import ctypes
from dataclasses import dataclass
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import platform
import queue
import shutil
import signal
import stat
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from typing import Any, Sequence

REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_IDLE_SECONDS = 600
DEFAULT_MEMORY_MIB = 32
RECYCLE_PROBE_MEMORY_MIB = 1
DEFAULT_RUNS = 20
DEFAULT_TIMEOUT_SECONDS = 30.0
DEFAULT_SETTLE_SECONDS = 2.2  # >2s settle after initial writes before rewrite/delete probes
MAX_RESPONSE_BYTES = 16 * 1024 * 1024
MAX_STDERR_BYTES = 64 * 1024
MAX_RUNS = 1000

PROBE_TOKEN_INITIAL = "PROBE_TOKEN_ALPHA_0001"
PROBE_TOKEN_REWRITE_1 = "PROBE_TOKEN_BRAVO_0002"
PROBE_TOKEN_REWRITE_2 = "PROBE_TOKEN_CHARL_0003"
DELETE_PROBE_TOKEN = "DELETE_PROBE_TOKEN_001"


class BenchmarkError(RuntimeError):
    """Base error for fail-closed benchmark aborts."""


class MismatchError(BenchmarkError):
    """Raised whenever worker output/exit/protocol disagrees with one-shot."""


class WorkerError(BenchmarkError):
    """Raised on worker spawn, timeout, EOF, or protocol violations."""


@dataclass(frozen=True)
class CallResult:
    code: int
    stdout: bytes
    stderr: bytes
    elapsed_ms: float
    rejected: bool = False
    recycle: bool = False


@dataclass(frozen=True)
class Task:
    name: str
    args: list[str]


_WORKERS_LOCK = threading.Lock()
_ACTIVE_WORKERS: set[StdioWorker] = set()


def _close_all_workers() -> None:
    with _WORKERS_LOCK:
        workers = list(_ACTIVE_WORKERS)
    for worker in workers:
        try:
            worker.close()
        except Exception:
            pass


atexit.register(_close_all_workers)


def _install_signal_handlers() -> None:
    def _handle(_signum: int, _frame: Any) -> None:
        _close_all_workers()
        raise SystemExit(143)

    for name in ("SIGTERM", "SIGBREAK"):
        sig = getattr(signal, name, None)
        if sig is not None:
            try:
                signal.signal(sig, _handle)
            except (OSError, ValueError):
                pass


def remove_tree(path: Path, wait: float = 10.0) -> bool:
    """Remove a directory tree, clearing Windows read-only Git object bits."""
    if not path.exists():
        return True

    def _force(func: Any, p: str, _exc: Any) -> None:
        try:
            os.chmod(p, 0o700 if os.path.isdir(p) else stat.S_IREAD | stat.S_IWRITE)
        except OSError:
            pass
        func(p)

    kw: dict[str, Any] = {"onexc": _force} if sys.version_info >= (3, 12) else {"onerror": _force}
    deadline = time.monotonic() + wait
    while path.exists():
        try:
            shutil.rmtree(path, **kw)
        except OSError:
            if time.monotonic() >= deadline:
                return False
            time.sleep(0.2)
    return True


def bytes_sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def file_sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while True:
            chunk = f.read(1 << 16)
            if not chunk:
                break
            h.update(chunk)
    return h.hexdigest()


def _cmd_prefix(bykit: Path | str | Sequence[str]) -> tuple[list[str], Path]:
    if isinstance(bykit, (str, Path)):
        resolved = Path(bykit).resolve()
        return [str(resolved)], resolved
    parts = [str(p) for p in bykit]
    if not parts:
        raise BenchmarkError("bykit command must not be empty")
    return parts, Path(parts[-1]).resolve()


def repo_git_info(repo_root: Path = REPO_ROOT) -> dict[str, Any]:
    """Capture repository HEAD SHA and dirty flag (best-effort)."""
    try:
        full = subprocess.run(
            ["git", "-C", str(repo_root), "rev-parse", "HEAD"],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            timeout=10.0,
        )
        if full.returncode != 0:
            return {"git_sha": "unknown", "git_short_sha": "unknown", "git_dirty": None}
        sha = full.stdout.decode("utf-8", "replace").strip()
        status = subprocess.run(
            ["git", "-C", str(repo_root), "status", "--porcelain", "--untracked-files=no"],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            timeout=10.0,
        )
        dirty = bool(status.stdout.strip()) if status.returncode == 0 else None
        return {
            "git_sha": sha or "unknown",
            "git_short_sha": sha[:12] if sha else "unknown",
            "git_dirty": dirty,
        }
    except (OSError, subprocess.TimeoutExpired):
        return {"git_sha": "unknown", "git_short_sha": "unknown", "git_dirty": None}


def binary_version(cmd_prefix: Sequence[str], env: dict[str, str], timeout: float) -> str | None:
    try:
        res = subprocess.run(
            [*cmd_prefix, "--version"],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            env=env,
            timeout=timeout,
        )
    except (OSError, subprocess.TimeoutExpired):
        return None
    if res.returncode != 0:
        return None
    lines = res.stdout.decode("utf-8", "replace").strip().splitlines()
    return lines[0].strip() if lines else None


def _sample_rss_windows(pid: int) -> dict[str, Any] | None:
    if os.name != "nt":
        return None
    from ctypes import wintypes

    class PROCESS_MEMORY_COUNTERS(ctypes.Structure):
        _fields_ = [
            ("cb", wintypes.DWORD),
            ("PageFaultCount", wintypes.DWORD),
            ("PeakWorkingSetSize", ctypes.c_size_t),
            ("WorkingSetSize", ctypes.c_size_t),
            ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
            ("QuotaPagedPoolUsage", ctypes.c_size_t),
            ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
            ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
            ("PagefileUsage", ctypes.c_size_t),
            ("PeakPagefileUsage", ctypes.c_size_t),
        ]

    PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
    PROCESS_VM_READ = 0x0010

    try:
        kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
        kernel32.OpenProcess.argtypes = (wintypes.DWORD, wintypes.BOOL, wintypes.DWORD)
        kernel32.OpenProcess.restype = wintypes.HANDLE
        kernel32.CloseHandle.argtypes = (wintypes.HANDLE,)
        kernel32.CloseHandle.restype = wintypes.BOOL

        get_mem = getattr(kernel32, "K32GetProcessMemoryInfo", None)
        if get_mem is None:
            psapi = ctypes.WinDLL("psapi", use_last_error=True)
            get_mem = psapi.GetProcessMemoryInfo
        get_mem.argtypes = (
            wintypes.HANDLE,
            ctypes.POINTER(PROCESS_MEMORY_COUNTERS),
            wintypes.DWORD,
        )
        get_mem.restype = wintypes.BOOL

        handle = kernel32.OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, False, int(pid)
        )
        if not handle:
            handle = kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, int(pid))
        if not handle:
            return None
        try:
            counters = PROCESS_MEMORY_COUNTERS()
            counters.cb = ctypes.sizeof(counters)
            if not get_mem(handle, ctypes.byref(counters), counters.cb):
                return None
            return {
                "rss_bytes": int(counters.WorkingSetSize),
                "peak_rss_bytes": int(counters.PeakWorkingSetSize),
                "private_bytes": int(counters.PagefileUsage),
                "source": "win32_GetProcessMemoryInfo",
            }
        finally:
            kernel32.CloseHandle(handle)
    except OSError:
        return None


def _sample_rss_psutil(pid: int) -> dict[str, Any] | None:
    try:
        import psutil  # type: ignore[import-not-found]
    except ImportError:
        return None
    try:
        info = psutil.Process(int(pid)).memory_info()
        peak = getattr(info, "peak_wset", None)
        return {
            "rss_bytes": int(info.rss),
            "peak_rss_bytes": int(peak) if peak is not None else None,
            "source": "psutil",
        }
    except Exception:
        return None


def _sample_rss_procfs(pid: int) -> dict[str, Any] | None:
    if os.name == "nt":
        return None
    status_path = Path(f"/proc/{int(pid)}/status")
    try:
        text = status_path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return None
    rss_kb: int | None = None
    hwm_kb: int | None = None
    for line in text.splitlines():
        if line.startswith("VmRSS:"):
            parts = line.split()
            if len(parts) >= 2 and parts[1].isdigit():
                rss_kb = int(parts[1])
        elif line.startswith("VmHWM:"):
            parts = line.split()
            if len(parts) >= 2 and parts[1].isdigit():
                hwm_kb = int(parts[1])
    if rss_kb is None:
        return None
    return {
        "rss_bytes": rss_kb * 1024,
        "peak_rss_bytes": hwm_kb * 1024 if hwm_kb is not None else None,
        "source": "procfs",
    }


def sample_process_rss(pid: int) -> dict[str, Any] | None:
    """Read live RSS bytes for a process (Windows ctypes first, then psutil/procfs)."""
    if os.name == "nt":
        win_info = _sample_rss_windows(pid)
        if win_info is not None:
            return win_info
    psutil_info = _sample_rss_psutil(pid)
    if psutil_info is not None:
        return psutil_info
    return _sample_rss_procfs(pid)


def build_isolated_env(env_root: Path) -> dict[str, str]:
    """Isolated environment shared identically by one-shot and worker."""
    env = dict(os.environ)
    for key in list(env):
        if key.startswith("BYKIT_") or key.startswith("GIT_"):
            del env[key]

    dirs = {
        "LOCALAPPDATA": env_root / "localappdata",
        "APPDATA": env_root / "appdata",
        "XDG_STATE_HOME": env_root / "xdg_state",
        "XDG_CONFIG_HOME": env_root / "xdg_config",
        "XDG_CACHE_HOME": env_root / "xdg_cache",
        "HOME": env_root / "home",
        "USERPROFILE": env_root / "home",
    }
    for key, folder in dirs.items():
        folder.mkdir(parents=True, exist_ok=True)
        env[key] = str(folder)

    gitconfig = env_root / "gitconfig"
    gitconfig.write_text("", encoding="utf-8", newline="\n")

    env["BYKIT_STATS"] = "off"
    env["GIT_CONFIG_NOSYSTEM"] = "1"
    env["GIT_CONFIG_GLOBAL"] = str(gitconfig)
    env["GIT_TERMINAL_PROMPT"] = "0"
    env["NO_COLOR"] = "1"
    return env


def _write_utf8(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(text.encode("utf-8"))


def _run_git(repo: Path, args: list[str], env: dict[str, str], timeout: float) -> None:
    res = subprocess.run(
        ["git", *args],
        cwd=str(repo),
        env=env,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        timeout=timeout,
    )
    if res.returncode != 0:
        err = res.stderr.decode("utf-8", "replace").strip()
        raise BenchmarkError(f"git {' '.join(args)} failed (code {res.returncode}): {err}")


def create_fixture(root: Path, env: dict[str, str], timeout: float = DEFAULT_TIMEOUT_SECONDS) -> Path:
    """Create a self-contained synthetic Git repository fixture with unstaged diffs."""
    repo = root / "repo"
    repo.mkdir(parents=True, exist_ok=True)

    package_json = {
        "name": "synthetic-worker-fixture",
        "version": "1.2.3",
        "private": True,
        "scripts": {
            "build": "tsc -b",
            "test": "vitest run",
            "lint": "eslint src",
        },
        "config": {
            "retry": {
                "maxAttempts": 3,
                "backoffMs": 150,
                "jitter": True,
                "channels": ["alpha", "beta", "gamma"],
            },
            "limits": {
                "batchSize": 64,
                "timeoutMs": 5000,
            },
        },
        "dependencies": {f"pkg-{i:02d}": f"^{i}.1.0" for i in range(16)},
    }
    _write_utf8(repo / "package.json", json.dumps(package_json, indent=2) + "\n")

    settings_json = {
        "mode": "local-experiment",
        "workers": {"maxIdleSeconds": 600, "strictProtocol": True},
        "features": {"strictProtocol": True, "diffSummary": True},
    }
    _write_utf8(repo / "config" / "settings.json", json.dumps(settings_json, indent=2) + "\n")

    engine_lines = [
        "// Synthetic engine module for local Bykit worker benchmark.",
        "export interface EngineConfig {",
        "  readonly maxAttempts: number;",
        "  readonly backoffMs: number;",
        "  readonly label: string;",
        "}",
        "",
        "export interface WorkItem {",
        "  readonly id: string;",
        "  readonly weight: number;",
        "  readonly priority: number;",
        "}",
        "",
        "export const DEFAULT_CONFIG: EngineConfig = {",
        "  maxAttempts: 3,",
        "  backoffMs: 150,",
        '  label: "synthetic-engine",',
        "};",
        "",
    ]
    for i in range(1, 13):
        engine_lines.extend(
            [
                f"export function helperStep{i:02d}(input: number): number {{",
                f"  const scaled = input * {i + 1};",
                f"  return scaled + {i * 3};",
                "}",
                "",
            ]
        )
    engine_lines.extend(
        [
            "export function computeScore(weights: number[], factor: number): number {",
            "  let total = 0;",
            "  for (let i = 0; i < weights.length; i += 1) {",
            "    const clamped = weights[i] < 0 ? 0 : weights[i];",
            "    total += clamped * (i + 1);",
            "  }",
            "  return total * factor;",
            "}",
            "",
            "export function scheduleBatch(items: WorkItem[], limit: number): WorkItem[] {",
            "  const sorted = [...items].sort((a, b) => b.priority - a.priority);",
            "  return sorted.slice(0, Math.max(0, limit));",
            "}",
            "",
        ]
    )
    _write_utf8(repo / "src" / "engine.ts", "\n".join(engine_lines))

    planner_initial = [
        'import { computeScore, scheduleBatch, WorkItem } from "./engine";',
        "",
        "export interface PlanSummary {",
        "  readonly selected: WorkItem[];",
        "  readonly score: number;",
        "  readonly tag: string;",
        "}",
        "",
        'export const PLANNER_TAG = "BENCH_SIGNAL_TOKEN_PLANNER";',
        "",
        "export function buildPlan(items: WorkItem[], limit: number): PlanSummary {",
        "  const selected = scheduleBatch(items, limit);",
        "  const weights = selected.map((item) => item.weight);",
        "  const score = computeScore(weights, 1.0);",
        "  return { selected, score, tag: PLANNER_TAG };",
        "}",
        "",
        "export function validatePlan(summary: PlanSummary): boolean {",
        "  if (summary.selected.length === 0) {",
        "    return summary.score === 0;",
        "  }",
        "  return summary.score >= 0 && summary.tag.length > 0;",
        "}",
        "",
    ]
    for i in range(1, 10):
        planner_initial.extend(
            [
                f"export function plannerMetric{i:02d}(value: number): number {{",
                f"  return value + {i * 7};",
                "}",
                "",
            ]
        )
    _write_utf8(repo / "src" / "planner.ts", "\n".join(planner_initial))

    for idx in range(20):
        marker = (
            f'export const MODULE_SIGNAL_{idx:02d} = "BENCH_SIGNAL_TOKEN_{idx:02d}";'
            if idx % 2 == 0
            else f'export const MODULE_LABEL_{idx:02d} = "quiet-module-{idx:02d}";'
        )
        mod_lines = [
            f"// Synthetic module {idx:02d}",
            marker,
            f"export const MODULE_FACTOR_{idx:02d} = {idx + 5};",
            "",
            f"export function handleModule{idx:02d}(value: number): number {{",
            f"  const offset = MODULE_FACTOR_{idx:02d} * 2;",
            "  return value + offset;",
            "}",
            "",
            f"export function transformItem{idx:02d}(name: string, count: number): string {{",
            f"  const total = handleModule{idx:02d}(count);",
            f'  return `${{name}}-{idx:02d}-${{total}}`;',
            "}",
            "",
            f"export function summarizeModule{idx:02d}(values: number[]): number {{",
            "  let acc = 0;",
            "  for (const v of values) {",
            f"    acc += handleModule{idx:02d}(v);",
            "  }",
            "  return acc;",
            "}",
            "",
        ]
        _write_utf8(repo / "src" / "modules" / f"mod_{idx:02d}.ts", "\n".join(mod_lines))

    _write_utf8(
        repo / "src" / "probe.ts",
        (
            "// Synthetic rewrite probe file.\n"
            f'export const PROBE_MARKER = "{PROBE_TOKEN_INITIAL}";\n'
            "export function getProbeMarker(): string {\n"
            "  return PROBE_MARKER;\n"
            "}\n"
        ),
    )
    _write_utf8(
        repo / "src" / "probe_delete.ts",
        (
            "// Synthetic delete probe file.\n"
            f'export const DELETE_MARKER = "{DELETE_PROBE_TOKEN}";\n'
            "export function getDeleteMarker(): string {\n"
            "  return DELETE_MARKER;\n"
            "}\n"
        ),
    )

    _run_git(repo, ["init"], env, timeout)
    _run_git(repo, ["config", "user.name", "Bench Fixture"], env, timeout)
    _run_git(repo, ["config", "user.email", "bench@example.invalid"], env, timeout)
    _run_git(repo, ["config", "core.autocrlf", "false"], env, timeout)
    _run_git(repo, ["add", "-A"], env, timeout)
    _run_git(repo, ["-c", "commit.gpgsign=false", "commit", "-m", "initial fixture"], env, timeout)

    # Apply unstaged working-tree edits so `bykit diff` and `bykit diff --file` have real diffs.
    planner_edited = "\n".join(planner_initial).replace(
        "const score = computeScore(weights, 1.0);",
        "const score = computeScore(weights, 1.25);\n  const adjusted = score + selected.length;",
    ).replace(
        "return { selected, score, tag: PLANNER_TAG };",
        "return { selected, score: adjusted, tag: PLANNER_TAG };",
    )
    _write_utf8(repo / "src" / "planner.ts", planner_edited)

    mod03_path = repo / "src" / "modules" / "mod_03.ts"
    mod03_edited = mod03_path.read_bytes().decode("utf-8").replace(
        "export const MODULE_FACTOR_03 = 8;",
        "export const MODULE_FACTOR_03 = 12;",
    )
    _write_utf8(mod03_path, mod03_edited)

    return repo


def default_tasks() -> list[Task]:
    return [
        Task("read_lines", ["read", "src/engine.ts", "--lines", "30:75"]),
        Task("read_symbol", ["read", "src/engine.ts", "--symbol", "computeScore"]),
        Task(
            "read_multi",
            ["read", "src/engine.ts:1-25", "src/planner.ts:1-25", "src/modules/mod_00.ts:1-20"],
        ),
        Task("json_query", ["json", "package.json", "config.retry"]),
        Task("find_pattern", ["find", "BENCH_SIGNAL_TOKEN", "src"]),
        Task("symbol_decl", ["symbol", "computeScore", "src", "--body"]),
        Task("diff_summary", ["diff"]),
        Task("diff_file", ["diff", "--file", "src/planner.ts"]),
    ]


def pair_order(round_index: int, task_index: int) -> tuple[str, str]:
    """Balanced AB/BA interleaving across rounds and tasks."""
    if (round_index + task_index) % 2 == 0:
        return ("oneshot", "worker")
    return ("worker", "oneshot")


def run_oneshot(
    cmd_prefix: Sequence[str],
    args: Sequence[str],
    cwd: Path,
    env: dict[str, str],
    timeout: float,
) -> CallResult:
    cmd = [*cmd_prefix, *args]
    t0 = time.perf_counter()
    try:
        proc = subprocess.run(
            cmd,
            cwd=str(cwd),
            env=env,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            timeout=timeout,
        )
    except subprocess.TimeoutExpired as exc:
        raise BenchmarkError(f"one-shot timed out after {timeout}s for args={list(args)}") from exc
    except OSError as exc:
        raise BenchmarkError(f"one-shot spawn failed for args={list(args)}: {exc}") from exc
    elapsed_ms = (time.perf_counter() - t0) * 1000.0
    return CallResult(
        code=int(proc.returncode),
        stdout=proc.stdout,
        stderr=proc.stderr,
        elapsed_ms=elapsed_ms,
        rejected=False,
    )


class StdioWorker:
    """Managed persistent `bykit daemon --stdio` client with bounded requests."""

    def __init__(
        self,
        cmd_prefix: Sequence[str],
        cwd: Path,
        env: dict[str, str],
        idle_seconds: int = DEFAULT_IDLE_SECONDS,
        memory_mib: int = DEFAULT_MEMORY_MIB,
        max_requests: int = 2000,
    ) -> None:
        self._cmd = [
            *cmd_prefix,
            "daemon",
            "--stdio",
            "--idle-seconds",
            str(idle_seconds),
            "--memory-mib",
            str(memory_mib),
        ]
        self._max_requests = max_requests
        self._requests_sent = 0
        self._closed = False
        self._out_queue: queue.Queue[tuple[str, Any]] = queue.Queue()
        self._stderr_chunks: list[bytes] = []
        self._stderr_len = 0

        try:
            self._proc = subprocess.Popen(
                self._cmd,
                cwd=str(cwd),
                env=env,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
        except OSError as exc:
            raise WorkerError(f"failed to start worker {self._cmd}: {exc}") from exc

        with _WORKERS_LOCK:
            _ACTIVE_WORKERS.add(self)

        self._stdout_thread = threading.Thread(
            target=self._read_stdout, name="bykit-worker-stdout", daemon=True
        )
        self._stderr_thread = threading.Thread(
            target=self._read_stderr, name="bykit-worker-stderr", daemon=True
        )
        self._stdout_thread.start()
        self._stderr_thread.start()

    def __enter__(self) -> StdioWorker:
        return self

    def __exit__(self, _exc_type: Any, _exc: Any, _tb: Any) -> None:
        self.close()

    @property
    def pid(self) -> int:
        return int(self._proc.pid)

    @property
    def requests_sent(self) -> int:
        return self._requests_sent

    def stderr_text(self) -> str:
        return b"".join(self._stderr_chunks).decode("utf-8", "replace").strip()

    def _read_stdout(self) -> None:
        stream = self._proc.stdout
        if stream is None:
            self._out_queue.put(("eof", None))
            return
        try:
            while True:
                line = stream.readline(MAX_RESPONSE_BYTES + 1)
                if not line:
                    self._out_queue.put(("eof", None))
                    return
                self._out_queue.put(("line", line))
        except Exception as exc:
            self._out_queue.put(("err", exc))

    def _read_stderr(self) -> None:
        stream = self._proc.stderr
        if stream is None:
            return
        try:
            while True:
                chunk = stream.read(4096)
                if not chunk:
                    return
                if self._stderr_len < MAX_STDERR_BYTES:
                    take = chunk[: MAX_STDERR_BYTES - self._stderr_len]
                    self._stderr_chunks.append(take)
                    self._stderr_len += len(take)
        except Exception:
            return

    def sample_rss(self) -> dict[str, Any] | None:
        if self._closed or self._proc.poll() is not None:
            return None
        return sample_process_rss(self.pid)

    def request(self, args: Sequence[str], timeout: float = DEFAULT_TIMEOUT_SECONDS) -> CallResult:
        if self._closed:
            raise WorkerError("cannot send request to closed worker")
        if self._requests_sent >= self._max_requests:
            raise WorkerError(f"worker request limit exceeded ({self._max_requests})")
        if self._proc.poll() is not None:
            self.close()
            raise WorkerError(
                f"worker exited early with code {self._proc.returncode}; stderr={self.stderr_text()!r}"
            )
        stdin = self._proc.stdin
        if stdin is None:
            raise WorkerError("worker stdin pipe is unavailable")

        payload = (
            json.dumps({"args": list(args)}, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
            + b"\n"
        )
        self._requests_sent += 1

        t0 = time.perf_counter()
        try:
            stdin.write(payload)
            stdin.flush()
        except OSError as exc:
            self.close()
            raise WorkerError(f"failed writing request {list(args)} to worker: {exc}") from exc

        try:
            kind, item = self._out_queue.get(timeout=timeout)
        except queue.Empty as exc:
            self.close()
            raise WorkerError(f"worker timed out after {timeout}s on args={list(args)}") from exc
        elapsed_ms = (time.perf_counter() - t0) * 1000.0

        if kind == "eof":
            self.close()
            rc = self._proc.returncode
            err = self.stderr_text()
            raise WorkerError(
                f"worker closed stdout before responding to {list(args)} (code={rc}, stderr={err!r})"
            )
        if kind == "err":
            self.close()
            raise WorkerError(f"worker stdout read error on {list(args)}: {item}")

        raw_line: bytes = item
        if len(raw_line) > MAX_RESPONSE_BYTES and not raw_line.endswith(b"\n"):
            self.close()
            raise WorkerError(
                f"worker response exceeded {MAX_RESPONSE_BYTES} bytes on args={list(args)}"
            )

        try:
            decoded = raw_line.rstrip(b"\r\n").decode("utf-8")
            obj = json.loads(decoded)
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            self.close()
            raise WorkerError(f"invalid UTF-8 JSON line from worker on {list(args)}: {exc}") from exc

        if not isinstance(obj, dict):
            self.close()
            raise WorkerError(f"worker response is not a JSON object on {list(args)}: {type(obj).__name__}")

        raw_recycle = obj.get("recycle", False)
        if not isinstance(raw_recycle, bool):
            self.close()
            raise WorkerError(
                f"worker response has non-boolean recycle field on {list(args)}: {raw_recycle!r}"
            )

        rejected = bool(obj.get("rejected", False))
        if rejected:
            raw_code = obj.get("code", -1)
            code = raw_code if isinstance(raw_code, int) and not isinstance(raw_code, bool) else -1
            raw_out = obj.get("stdout", "")
            raw_err = obj.get("stderr", "")
            out_bytes = raw_out.encode("utf-8") if isinstance(raw_out, str) else b""
            err_bytes = raw_err.encode("utf-8") if isinstance(raw_err, str) else b""
            return CallResult(
                code=code,
                stdout=out_bytes,
                stderr=err_bytes,
                elapsed_ms=elapsed_ms,
                rejected=True,
                recycle=raw_recycle,
            )

        code_val = obj.get("code")
        out_val = obj.get("stdout")
        err_val = obj.get("stderr")
        if (
            not isinstance(code_val, int)
            or isinstance(code_val, bool)
            or not isinstance(out_val, str)
            or not isinstance(err_val, str)
        ):
            self.close()
            raise WorkerError(
                f"worker response missing valid code/stdout/stderr fields on {list(args)}: keys={sorted(obj)}"
            )

        return CallResult(
            code=code_val,
            stdout=out_val.encode("utf-8"),
            stderr=err_val.encode("utf-8"),
            elapsed_ms=elapsed_ms,
            rejected=False,
            recycle=raw_recycle,
        )

    def wait_natural_exit(self, timeout: float = 5.0) -> int:
        """Wait for a recycled worker to exit cleanly on its own (without closing stdin)."""
        if self._closed:
            raise WorkerError("worker already closed before checking natural exit")
        try:
            rc = int(self._proc.wait(timeout=timeout))
        except subprocess.TimeoutExpired as exc:
            self.close()
            raise WorkerError(
                f"worker did not exit naturally within {timeout}s after recycle=true"
            ) from exc

        self._stdout_thread.join(timeout=2.0)
        extra_lines: list[bytes] = []
        read_err: Any = None
        saw_eof = False
        while True:
            try:
                kind, item = self._out_queue.get_nowait()
            except queue.Empty:
                break
            if kind == "line":
                extra_lines.append(item)
            elif kind == "eof":
                saw_eof = True
            elif kind == "err":
                read_err = item

        self.close()
        err_text = self.stderr_text()

        if read_err is not None:
            raise WorkerError(f"worker stdout read error during natural exit: {read_err}")
        if extra_lines:
            raise MismatchError(
                f"worker emitted {len(extra_lines)} extra stdout line(s) after recycle=true "
                f"(possible replay/duplication): {extra_lines[0][:120]!r}"
            )
        if not saw_eof:
            raise WorkerError("worker stdout did not reach clean EOF after natural exit")
        if rc != 0:
            raise MismatchError(
                f"recycled worker exited with non-zero code {rc}; stderr={err_text!r}"
            )
        return rc

    def close(self) -> None:
        if self._closed:
            return
        self._closed = True
        try:
            if self._proc.stdin is not None:
                try:
                    self._proc.stdin.close()
                except (OSError, ValueError):
                    pass

            if self._proc.poll() is None:
                try:
                    self._proc.wait(timeout=3.0)
                except subprocess.TimeoutExpired:
                    try:
                        self._proc.terminate()
                    except OSError:
                        pass
                    try:
                        self._proc.wait(timeout=2.0)
                    except subprocess.TimeoutExpired:
                        if os.name == "nt":
                            try:
                                subprocess.run(
                                    ["taskkill", "/PID", str(self._proc.pid), "/T", "/F"],
                                    stdin=subprocess.DEVNULL,
                                    stdout=subprocess.DEVNULL,
                                    stderr=subprocess.DEVNULL,
                                    timeout=10.0,
                                )
                            except (OSError, subprocess.TimeoutExpired):
                                pass
                        try:
                            self._proc.kill()
                        except OSError:
                            pass
                        try:
                            self._proc.wait(timeout=5.0)
                        except subprocess.TimeoutExpired:
                            pass

            self._stdout_thread.join(timeout=1.0)
            self._stderr_thread.join(timeout=1.0)

            for pipe in (self._proc.stdout, self._proc.stderr):
                if pipe is not None:
                    try:
                        pipe.close()
                    except (OSError, ValueError):
                        pass
        finally:
            with _WORKERS_LOCK:
                _ACTIVE_WORKERS.discard(self)


def run_cold_worker_request(
    cmd_prefix: Sequence[str],
    args: Sequence[str],
    cwd: Path,
    env: dict[str, str],
    idle_seconds: int,
    timeout: float,
    memory_mib: int = DEFAULT_MEMORY_MIB,
) -> tuple[CallResult, dict[str, Any] | None]:
    """Measure first request on a fresh cold worker, including process spawn."""
    t0 = time.perf_counter()
    worker = StdioWorker(
        cmd_prefix,
        cwd=cwd,
        env=env,
        idle_seconds=idle_seconds,
        memory_mib=memory_mib,
        max_requests=1,
    )
    try:
        res = worker.request(args, timeout=timeout)
        total_ms = (time.perf_counter() - t0) * 1000.0
        rss = worker.sample_rss()
        return (
            CallResult(
                code=res.code,
                stdout=res.stdout,
                stderr=res.stderr,
                elapsed_ms=total_ms,
                rejected=res.rejected,
                recycle=res.recycle,
            ),
            rss,
        )
    finally:
        worker.close()


def _diff_summary(a: bytes, b: bytes) -> str:
    limit = min(len(a), len(b))
    diff_at = limit
    for i in range(limit):
        if a[i] != b[i]:
            diff_at = i
            break
    lo = max(0, diff_at - 16)
    hi = diff_at + 24
    return (
        f"len(oneshot)={len(a)} sha={bytes_sha256(a)[:12]}, "
        f"len(worker)={len(b)} sha={bytes_sha256(b)[:12]}, "
        f"first_diff_byte={diff_at}, "
        f"oneshot_slice={a[lo:hi]!r}, worker_slice={b[lo:hi]!r}"
    )


def assert_byte_exact(
    label: str,
    args: Sequence[str],
    oneshot: CallResult,
    worker: CallResult,
    expected_code: int | None = 0,
    expect_nonempty_stdout: bool = False,
    allow_recycle: bool = False,
) -> None:
    if worker.rejected:
        raise MismatchError(f"{label} ({list(args)}): worker unexpectedly rejected supported command")
    if worker.recycle and not allow_recycle:
        raise MismatchError(
            f"{label} ({list(args)}): worker unexpectedly returned recycle=true during "
            f"non-recycling phase (never combining PIDs or falling back)"
        )
    if oneshot.code != worker.code:
        raise MismatchError(
            f"{label} ({list(args)}): exit code mismatch oneshot={oneshot.code} worker={worker.code}"
        )
    if oneshot.stdout != worker.stdout:
        raise MismatchError(
            f"{label} ({list(args)}): stdout mismatch ({_diff_summary(oneshot.stdout, worker.stdout)})"
        )
    if oneshot.stderr != worker.stderr:
        raise MismatchError(
            f"{label} ({list(args)}): stderr mismatch ({_diff_summary(oneshot.stderr, worker.stderr)})"
        )
    if expected_code is not None and oneshot.code != expected_code:
        raise MismatchError(
            f"{label} ({list(args)}): expected exit code {expected_code}, got {oneshot.code}; "
            f"stderr={oneshot.stderr[:200]!r}"
        )
    if expect_nonempty_stdout and len(oneshot.stdout) == 0:
        raise MismatchError(f"{label} ({list(args)}): expected non-empty stdout, got 0 bytes")


def run_correctness_probes(
    cmd_prefix: Sequence[str],
    worker: StdioWorker,
    repo_dir: Path,
    env: dict[str, str],
    timeout: float,
) -> tuple[dict[str, Any], int]:
    """Run same-size rewrite, racy rewrite, delete, and rejection probes."""
    probes: dict[str, Any] = {}
    verified = 0

    def _compare(
        label: str,
        args: list[str],
        expected_code: int | None = 0,
        expect_nonempty_stdout: bool = False,
    ) -> CallResult:
        nonlocal verified
        # Query worker first so any stale read is caught immediately against fresh one-shot.
        w_res = worker.request(args, timeout=timeout)
        o_res = run_oneshot(cmd_prefix, args, repo_dir, env, timeout)
        assert_byte_exact(
            label,
            args,
            o_res,
            w_res,
            expected_code=expected_code,
            expect_nonempty_stdout=expect_nonempty_stdout,
        )
        verified += 1
        return o_res

    probe_path = repo_dir / "src" / "probe.ts"
    probe_args = ["read", "src/probe.ts", "--lines", "1:20"]

    # 1. Read initial (>2s settled) probe file twice on worker + one-shot before mutating.
    prime_1 = _compare("probe_initial_1", probe_args, expected_code=0, expect_nonempty_stdout=True)
    prime_2 = _compare("probe_initial_2", probe_args, expected_code=0, expect_nonempty_stdout=True)
    if PROBE_TOKEN_INITIAL.encode("utf-8") not in prime_2.stdout:
        raise MismatchError("probe_initial: initial token missing from probe file read")
    probes["initial_read"] = {"passed": True, "byte_exact": True, "code": prime_1.code}

    # Preserve mtime as well as size to catch stale metadata-only cache hits.
    original_bytes = probe_path.read_bytes()
    original_stat = probe_path.stat()
    rewrite_1_bytes = original_bytes.replace(
        PROBE_TOKEN_INITIAL.encode("utf-8"), PROBE_TOKEN_REWRITE_1.encode("utf-8")
    )
    if len(rewrite_1_bytes) != len(original_bytes) or rewrite_1_bytes == original_bytes:
        raise BenchmarkError("internal error: same-size rewrite 1 did not preserve byte length")
    probe_path.write_bytes(rewrite_1_bytes)
    os.utime(probe_path, ns=(original_stat.st_atime_ns, original_stat.st_mtime_ns))
    if probe_path.stat().st_mtime_ns != original_stat.st_mtime_ns:
        raise BenchmarkError("same-size rewrite did not preserve the original timestamp")

    res_rw1 = _compare("probe_same_size_rewrite", probe_args, expected_code=0, expect_nonempty_stdout=True)
    if (
        PROBE_TOKEN_REWRITE_1.encode("utf-8") not in res_rw1.stdout
        or PROBE_TOKEN_INITIAL.encode("utf-8") in res_rw1.stdout
    ):
        raise MismatchError("probe_same_size_rewrite: updated marker missing after same-size rewrite")
    probes["same_size_rewrite"] = {
        "passed": True,
        "byte_exact": True,
        "byte_length": len(rewrite_1_bytes),
        "code": res_rw1.code,
    }

    # 3. Immediate second same-size rewrite inside the <2s RACY window.
    rewrite_2_bytes = rewrite_1_bytes.replace(
        PROBE_TOKEN_REWRITE_1.encode("utf-8"), PROBE_TOKEN_REWRITE_2.encode("utf-8")
    )
    if len(rewrite_2_bytes) != len(original_bytes) or rewrite_2_bytes == rewrite_1_bytes:
        raise BenchmarkError("internal error: same-size rewrite 2 did not preserve byte length")
    probe_path.write_bytes(rewrite_2_bytes)

    res_rw2 = _compare(
        "probe_same_size_rewrite_racy", probe_args, expected_code=0, expect_nonempty_stdout=True
    )
    if (
        PROBE_TOKEN_REWRITE_2.encode("utf-8") not in res_rw2.stdout
        or PROBE_TOKEN_REWRITE_1.encode("utf-8") in res_rw2.stdout
    ):
        raise MismatchError("probe_same_size_rewrite_racy: second rewrite marker missing")
    probes["same_size_rewrite_racy"] = {
        "passed": True,
        "byte_exact": True,
        "byte_length": len(rewrite_2_bytes),
        "code": res_rw2.code,
    }

    # 4. Find after same-size rewrite.
    res_find = _compare(
        "probe_find_after_rewrite",
        ["find", PROBE_TOKEN_REWRITE_2, "src/probe.ts"],
        expected_code=0,
        expect_nonempty_stdout=True,
    )
    if PROBE_TOKEN_REWRITE_2.encode("utf-8") not in res_find.stdout:
        raise MismatchError("probe_find_after_rewrite: find did not see rewritten token")
    probes["find_after_rewrite"] = {"passed": True, "byte_exact": True, "code": res_find.code}

    # 5. Delete a file after reading it twice on the persistent worker.
    del_path = repo_dir / "src" / "probe_delete.ts"
    del_args = ["read", "src/probe_delete.ts", "--lines", "1:20"]
    del_read_1 = _compare("probe_delete_read_1", del_args, expected_code=0, expect_nonempty_stdout=True)
    del_read_2 = _compare("probe_delete_read_2", del_args, expected_code=0, expect_nonempty_stdout=True)
    if DELETE_PROBE_TOKEN.encode("utf-8") not in del_read_2.stdout:
        raise MismatchError("probe_delete_read: expected delete probe token before unlink")
    del_path.unlink()

    res_del = _compare("probe_delete", del_args, expected_code=None)
    if res_del.code == 0:
        raise MismatchError("probe_delete: reading deleted file unexpectedly exited 0")
    probes["delete_after_read"] = {
        "passed": True,
        "byte_exact": True,
        "initial_code": del_read_1.code,
        "deleted_code": res_del.code,
    }

    # 6. Unsupported command (`read --changes`) must be rejected by worker without crashing it.
    changes_args = ["read", "src/engine.ts", "--changes"]
    changes_res = worker.request(changes_args, timeout=timeout)
    if not changes_res.rejected:
        raise MismatchError(
            f"probe_read_changes_rejected: worker did not return rejected=true for {changes_args}"
        )
    if changes_res.recycle:
        raise MismatchError(
            f"probe_read_changes_rejected: worker unexpectedly requested recycle=true for {changes_args}"
        )
    probes["read_changes_rejected"] = {"passed": True, "rejected": True}

    # 7. Worker remains healthy and byte-exact after rejection.
    res_rec = _compare(
        "probe_recovery_after_reject",
        ["read", "src/engine.ts", "--lines", "1:5"],
        expected_code=0,
        expect_nonempty_stdout=True,
    )
    probes["recovery_after_reject"] = {"passed": True, "byte_exact": True, "code": res_rec.code}

    return probes, verified


def run_recycle_probe(
    cmd_prefix: Sequence[str],
    repo_dir: Path,
    env: dict[str, str],
    idle_seconds: int,
    timeout: float,
) -> tuple[dict[str, Any], int]:
    """Probe managed recycle outside timing using two consecutive --memory-mib 1 workers."""
    probe_cmds = [
        ["read", "src/engine.ts", "--lines", "30:75"],
        ["find", "BENCH_SIGNAL_TOKEN", "src"],
    ]
    worker_records: list[dict[str, Any]] = []
    verified = 0

    for idx, args in enumerate(probe_cmds, start=1):
        label = f"probe_managed_recycle[{idx}]"
        worker = StdioWorker(
            cmd_prefix,
            cwd=repo_dir,
            env=env,
            idle_seconds=idle_seconds,
            memory_mib=RECYCLE_PROBE_MEMORY_MIB,
            max_requests=1,
        )
        try:
            w_res = worker.request(args, timeout=timeout)
            o_res = run_oneshot(cmd_prefix, args, repo_dir, env, timeout)
            assert_byte_exact(
                label,
                args,
                o_res,
                w_res,
                expected_code=0,
                expect_nonempty_stdout=True,
                allow_recycle=True,
            )
            if not w_res.recycle:
                raise MismatchError(
                    f"{label} ({args}): expected recycle=true with "
                    f"--memory-mib {RECYCLE_PROBE_MEMORY_MIB}, got recycle=False"
                )
            natural_exit_code = worker.wait_natural_exit(timeout=min(timeout, 5.0))
            if worker.requests_sent != 1:
                raise MismatchError(
                    f"{label} ({args}): expected exactly 1 request without replay, "
                    f"got {worker.requests_sent}"
                )
            verified += 1
            worker_records.append(
                {
                    "worker_index": idx,
                    "args": args,
                    "recycle": True,
                    "byte_exact": True,
                    "code": w_res.code,
                    "natural_exit_code": natural_exit_code,
                    "requests_sent": worker.requests_sent,
                    "stdout_sha256": bytes_sha256(w_res.stdout),
                }
            )
        finally:
            worker.close()

    if worker_records[0]["stdout_sha256"] == worker_records[1]["stdout_sha256"]:
        raise MismatchError(
            "probe_managed_recycle: consecutive workers returned identical stdout "
            "for distinct commands (possible replay/duplication)"
        )

    return (
        {
            "passed": True,
            "outside_timing": True,
            "memory_mib": RECYCLE_PROBE_MEMORY_MIB,
            "workers": worker_records,
        },
        verified,
    )


def _round_ms(value: float) -> float:
    return round(value, 4)


def _summarize_series(
    oneshot_ms: list[float],
    worker_ms: list[float],
    orders: list[str],
    extra: dict[str, Any] | None = None,
) -> dict[str, Any]:
    o_med = statistics.median(oneshot_ms)
    w_med = statistics.median(worker_ms)
    paired_deltas = [w - o for o, w in zip(oneshot_ms, worker_ms)]
    out: dict[str, Any] = {
        "runs": len(oneshot_ms),
        "orders": orders,
        "oneshot_ms": [_round_ms(v) for v in oneshot_ms],
        "worker_ms": [_round_ms(v) for v in worker_ms],
        "paired_delta_ms": [_round_ms(v) for v in paired_deltas],
        "oneshot_median_ms": _round_ms(o_med),
        "worker_median_ms": _round_ms(w_med),
        "delta_median_ms": _round_ms(w_med - o_med),
        "paired_delta_median_ms": _round_ms(statistics.median(paired_deltas)),
        "speedup": round(o_med / w_med, 4) if w_med > 0 else None,
    }
    if extra:
        out.update(extra)
    return out


def run_benchmark(
    bykit: Path | str | Sequence[str],
    runs: int = DEFAULT_RUNS,
    cold_runs: int | None = None,
    idle_seconds: int = DEFAULT_IDLE_SECONDS,
    memory_mib: int = DEFAULT_MEMORY_MIB,
    timeout: float = DEFAULT_TIMEOUT_SECONDS,
    settle_seconds: float = DEFAULT_SETTLE_SECONDS,
) -> dict[str, Any]:
    """Run the full isolated A/B benchmark and return the JSON-serializable report."""
    cmd_prefix, binary_path = _cmd_prefix(bykit)
    if not binary_path.is_file():
        raise BenchmarkError(f"bykit binary not found: {binary_path}")
    if runs < 1 or runs > MAX_RUNS:
        raise BenchmarkError(f"--runs must be between 1 and {MAX_RUNS}, got {runs}")
    effective_cold_runs = runs if cold_runs is None else cold_runs
    if effective_cold_runs < 1 or effective_cold_runs > MAX_RUNS:
        raise BenchmarkError(f"--cold-runs must be between 1 and {MAX_RUNS}, got {effective_cold_runs}")
    if not 1 <= idle_seconds <= 3600:
        raise BenchmarkError(f"--idle-seconds must be between 1 and 3600, got {idle_seconds}")
    if not 1 <= memory_mib <= 65536:
        raise BenchmarkError(f"--memory-mib must be between 1 and 65536, got {memory_mib}")
    if timeout <= 0:
        raise BenchmarkError(f"--timeout must be > 0, got {timeout}")
    if settle_seconds < 0:
        raise BenchmarkError(f"--settle-seconds must be >= 0, got {settle_seconds}")

    tasks = default_tasks()
    temp_root = Path(tempfile.mkdtemp(prefix="bykit-daemon-ab-"))
    total_verified = 0

    try:
        env_root = temp_root / "env"
        env = build_isolated_env(env_root)
        repo_dir = create_fixture(temp_root, env=env, timeout=timeout)

        # Wait >2s after initial writes so mtimes settle cleanly before reads and rewrite probes.
        settle_start = time.monotonic()
        if settle_seconds > 0:
            time.sleep(settle_seconds)
        actual_settle = time.monotonic() - settle_start

        # Collect binary metadata once after fixture/env setup.
        bykit_sha = file_sha256(binary_path)
        bykit_ver = binary_version(cmd_prefix, env=env, timeout=timeout)
        git_info = repo_git_info(REPO_ROOT)

        # Phase 1: Per-task first request from a fresh cold worker (including process spawn).
        cold_oneshot: dict[str, list[float]] = {t.name: [] for t in tasks}
        cold_worker: dict[str, list[float]] = {t.name: [] for t in tasks}
        cold_orders: dict[str, list[str]] = {t.name: [] for t in tasks}
        cold_rss: dict[str, list[int]] = {t.name: [] for t in tasks}
        task_stdout_meta: dict[str, tuple[int, str]] = {}

        for r in range(effective_cold_runs):
            indexed = list(enumerate(tasks))
            if r % 2 == 1:
                indexed.reverse()
            for task_idx, task in indexed:
                first, second = pair_order(r, task_idx)
                cold_orders[task.name].append(f"{first}_first")
                o_res: CallResult | None = None
                w_res: CallResult | None = None
                w_rss: dict[str, Any] | None = None
                for arm in (first, second):
                    if arm == "oneshot":
                        o_res = run_oneshot(cmd_prefix, task.args, repo_dir, env, timeout)
                    else:
                        w_res, w_rss = run_cold_worker_request(
                            cmd_prefix,
                            task.args,
                            repo_dir,
                            env,
                            idle_seconds,
                            timeout,
                            memory_mib=memory_mib,
                        )
                assert o_res is not None and w_res is not None
                assert_byte_exact(
                    f"cold[{r}].{task.name}",
                    task.args,
                    o_res,
                    w_res,
                    expected_code=0,
                    expect_nonempty_stdout=True,
                )
                total_verified += 1
                cold_oneshot[task.name].append(o_res.elapsed_ms)
                cold_worker[task.name].append(w_res.elapsed_ms)
                if w_rss is not None:
                    cold_rss[task.name].append(int(w_rss["rss_bytes"]))
                task_stdout_meta.setdefault(
                    task.name, (len(o_res.stdout), bytes_sha256(o_res.stdout))
                )

        # Phase 2: Persistent warm worker (1 verified warmup round + `runs` interleaved rounds).
        warm_oneshot: dict[str, list[float]] = {t.name: [] for t in tasks}
        warm_worker: dict[str, list[float]] = {t.name: [] for t in tasks}
        warm_orders: dict[str, list[str]] = {t.name: [] for t in tasks}
        max_worker_requests = (runs + 2) * len(tasks) + 64
        rss_checkpoints: dict[str, dict[str, Any] | None] = {}

        with StdioWorker(
            cmd_prefix,
            cwd=repo_dir,
            env=env,
            idle_seconds=idle_seconds,
            memory_mib=memory_mib,
            max_requests=max_worker_requests,
        ) as worker:
            warm_pid = worker.pid
            rss_checkpoints["after_spawn"] = worker.sample_rss()

            # Unmeasured warmup round (still byte-exact verified) to populate warm worker state.
            for task in tasks:
                o_res = run_oneshot(cmd_prefix, task.args, repo_dir, env, timeout)
                w_res = worker.request(task.args, timeout=timeout)
                if worker.pid != warm_pid:
                    raise MismatchError(
                        f"warmup.{task.name}: warm worker PID changed unexpectedly ({warm_pid} -> {worker.pid})"
                    )
                assert_byte_exact(
                    f"warmup.{task.name}",
                    task.args,
                    o_res,
                    w_res,
                    expected_code=0,
                    expect_nonempty_stdout=True,
                )
                total_verified += 1
            rss_checkpoints["after_warmup"] = worker.sample_rss()

            for r in range(runs):
                indexed = list(enumerate(tasks))
                if r % 2 == 1:
                    indexed.reverse()
                for task_idx, task in indexed:
                    first, second = pair_order(r, task_idx)
                    warm_orders[task.name].append(f"{first}_first")
                    o_res = None
                    w_res = None
                    for arm in (first, second):
                        if arm == "oneshot":
                            o_res = run_oneshot(cmd_prefix, task.args, repo_dir, env, timeout)
                        else:
                            w_res = worker.request(task.args, timeout=timeout)
                            if worker.pid != warm_pid:
                                raise MismatchError(
                                    f"warm[{r}].{task.name}: warm worker PID changed unexpectedly "
                                    f"({warm_pid} -> {worker.pid})"
                                )
                    assert o_res is not None and w_res is not None
                    assert_byte_exact(
                        f"warm[{r}].{task.name}",
                        task.args,
                        o_res,
                        w_res,
                        expected_code=0,
                        expect_nonempty_stdout=True,
                    )
                    total_verified += 1
                    warm_oneshot[task.name].append(o_res.elapsed_ms)
                    warm_worker[task.name].append(w_res.elapsed_ms)
            rss_checkpoints["after_warm_runs"] = worker.sample_rss()

            # Phase 3: Same-size rewrite, racy rewrite, delete, and rejection probes on warm worker.
            probes, probe_verified = run_correctness_probes(
                cmd_prefix, worker, repo_dir, env, timeout
            )
            total_verified += probe_verified
            rss_checkpoints["after_probes"] = worker.sample_rss()
            worker_total_requests = worker.requests_sent

        # Phase 4: Separate managed-recycle probe OUTSIDE timing with forced --memory-mib 1.
        recycle_probe, recycle_verified = run_recycle_probe(
            cmd_prefix, repo_dir, env, idle_seconds, timeout
        )
        probes["managed_recycle"] = recycle_probe
        total_verified += recycle_verified

        rss_values = [
            int(sample["rss_bytes"])
            for sample in rss_checkpoints.values()
            if sample is not None and sample.get("rss_bytes") is not None
        ]
        peak_values = [
            int(sample["peak_rss_bytes"])
            for sample in rss_checkpoints.values()
            if sample is not None and sample.get("peak_rss_bytes") is not None
        ]
        rss_sources = sorted(
            {str(sample["source"]) for sample in rss_checkpoints.values() if sample is not None}
        )
        worker_rss_summary: dict[str, Any] = {
            "source": rss_sources[0] if rss_sources else None,
            "checkpoints": rss_checkpoints,
            "max_rss_bytes": max(rss_values) if rss_values else None,
            "peak_rss_bytes": max(peak_values) if peak_values else (max(rss_values) if rss_values else None),
        }

        task_reports: list[dict[str, Any]] = []
        warm_speedups: list[float] = []
        cold_speedups: list[float] = []
        for task in tasks:
            out_bytes, out_sha = task_stdout_meta[task.name]
            cold_rss_list = cold_rss[task.name]
            cold_summary = _summarize_series(
                cold_oneshot[task.name],
                cold_worker[task.name],
                cold_orders[task.name],
                extra={
                    "worker_rss_bytes": cold_rss_list,
                    "worker_rss_median_bytes": (
                        int(statistics.median(cold_rss_list)) if cold_rss_list else None
                    ),
                },
            )
            warm_summary = _summarize_series(
                warm_oneshot[task.name],
                warm_worker[task.name],
                warm_orders[task.name],
            )
            if cold_summary["speedup"] is not None:
                cold_speedups.append(cold_summary["speedup"])
            if warm_summary["speedup"] is not None:
                warm_speedups.append(warm_summary["speedup"])
            task_reports.append(
                {
                    "name": task.name,
                    "args": task.args,
                    "stdout_bytes": out_bytes,
                    "stdout_sha256": out_sha,
                    "cold_first": cold_summary,
                    "warm_repeats": warm_summary,
                }
            )

        return {
            "benchmark": "bykit-daemon-ab",
            "local_only": True,
            "timestamp_utc": datetime.now(timezone.utc).isoformat(),
            **git_info,
            "bykit_name": binary_path.name,
            "bykit_sha256": bykit_sha,
            "bykit_version": bykit_ver,
            "platform": {
                "system": platform.system(),
                "release": platform.release(),
                "machine": platform.machine(),
                "python": platform.python_version(),
            },
            "config": {
                "runs": runs,
                "cold_runs": effective_cold_runs,
                "warmup_rounds": 1,
                "worker_file_cache": False,
                "idle_seconds": idle_seconds,
                "memory_mib": memory_mib,
                "recycle_probe_memory_mib": RECYCLE_PROBE_MEMORY_MIB,
                "timeout_seconds": timeout,
                "settle_seconds_requested": settle_seconds,
                "settle_seconds_actual": round(actual_settle, 3),
                "stats_isolated_off": True,
                "interleaving": "alternating_ab_ba",
            },
            "overall": {
                "all_byte_exact": True,
                "warm_worker_recycled": False,
                "total_verified_calls": total_verified,
                "persistent_worker_requests": worker_total_requests,
                "cold_median_speedup": round(statistics.median(cold_speedups), 4) if cold_speedups else None,
                "warm_median_speedup": round(statistics.median(warm_speedups), 4) if warm_speedups else None,
                "worker_rss": worker_rss_summary,
                "probes": probes,
            },
            "tasks": task_reports,
        }
    finally:
        _close_all_workers()
        remove_tree(temp_root)


def format_summary(report: dict[str, Any]) -> str:
    cfg = report["config"]
    overall = report["overall"]
    lines = [
        f"bykit-daemon-ab (local only) | sha={report['git_short_sha']} | "
        f"worker_file_cache={cfg['worker_file_cache']} | memory_mib={cfg['memory_mib']} | "
        f"runs={cfg['runs']} | cold_runs={cfg['cold_runs']}",
        f"binary={report['bykit_name']} sha256={report['bykit_sha256'][:12]} | "
        f"settle={cfg['settle_seconds_actual']:.2f}s | verified_calls={overall['total_verified_calls']}",
        "",
        f"{'task':<14} {'cold_1s':>9} {'cold_wk':>9} {'warm_1s':>9} {'warm_wk':>9} {'warm_x':>8}",
        "-" * 64,
    ]
    for task in report["tasks"]:
        c = task["cold_first"]
        w = task["warm_repeats"]
        spd = f"{w['speedup']:.2f}x" if w["speedup"] is not None else "n/a"
        lines.append(
            f"{task['name']:<14} {c['oneshot_median_ms']:>8.2f}ms "
            f"{c['worker_median_ms']:>8.2f}ms {w['oneshot_median_ms']:>8.2f}ms "
            f"{w['worker_median_ms']:>8.2f}ms {spd:>8}"
        )
    rss = overall["worker_rss"]
    if rss.get("max_rss_bytes") is not None:
        max_mib = rss["max_rss_bytes"] / (1024 * 1024)
        peak_mib = (rss["peak_rss_bytes"] or rss["max_rss_bytes"]) / (1024 * 1024)
        lines.append(
            f"\nworker_rss ({rss['source']}): max={max_mib:.2f} MiB, peak={peak_mib:.2f} MiB"
        )
    else:
        lines.append("\nworker_rss: unavailable")
    lines.append(
        f"probes: all passed ({', '.join(overall['probes'].keys())}) | all_byte_exact=True"
    )
    return "\n".join(lines)


def build_parser() -> argparse.ArgumentParser:
    default_bin = (
        REPO_ROOT / "target" / "daemon" / "release" / ("bykit.exe" if os.name == "nt" else "bykit")
    )
    parser = argparse.ArgumentParser(
        description=(
            "Isolated local A/B benchmark comparing one-shot bykit vs a non-caching "
            "persistent stdio daemon worker."
        )
    )
    parser.add_argument(
        "--bykit",
        type=Path,
        default=default_bin,
        help="Path to the experimental binary (default: target/daemon/release/bykit[.exe])",
    )
    parser.add_argument(
        "--runs",
        type=int,
        default=DEFAULT_RUNS,
        help=f"Warm measured rounds per task (default: {DEFAULT_RUNS})",
    )
    parser.add_argument(
        "--cold-runs",
        type=int,
        default=None,
        help="Cold first-request rounds per task incl. worker spawn (default: same as --runs)",
    )
    parser.add_argument(
        "--out",
        type=Path,
        default=None,
        help="Path to write JSON benchmark report",
    )
    parser.add_argument(
        "--idle-seconds",
        type=int,
        default=DEFAULT_IDLE_SECONDS,
        help=f"Idle timeout passed to `bykit daemon --stdio` (default: {DEFAULT_IDLE_SECONDS})",
    )
    parser.add_argument(
        "--memory-mib",
        type=int,
        default=DEFAULT_MEMORY_MIB,
        help=f"RSS recycle threshold in MiB for normal benchmark workers (default: {DEFAULT_MEMORY_MIB})",
    )
    parser.add_argument(
        "--timeout",
        type=float,
        default=DEFAULT_TIMEOUT_SECONDS,
        help=f"Per-request timeout in seconds (default: {DEFAULT_TIMEOUT_SECONDS})",
    )
    parser.add_argument(
        "--settle-seconds",
        type=float,
        default=DEFAULT_SETTLE_SECONDS,
        help=f"Wait after fixture writes before reads/probes (default: {DEFAULT_SETTLE_SECONDS})",
    )
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    _install_signal_handlers()
    args = build_parser().parse_args(argv)
    try:
        report = run_benchmark(
            bykit=args.bykit,
            runs=args.runs,
            cold_runs=args.cold_runs,
            idle_seconds=args.idle_seconds,
            memory_mib=args.memory_mib,
            timeout=args.timeout,
            settle_seconds=args.settle_seconds,
        )
    except BenchmarkError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    if args.out is not None:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(
            json.dumps(report, indent=2, ensure_ascii=False) + "\n",
            encoding="utf-8",
            newline="\n",
        )

    print(format_summary(report))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
