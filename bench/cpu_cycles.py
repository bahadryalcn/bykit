#!/usr/bin/env python3
"""Compare two Bykit builds on Windows using tick-independent process CPU cycles.

    python bench/cpu_cycles.py OLD NEW --case outline --scale small --runs 200
    python bench/cpu_cycles.py OLD NEW --case outline --json target/outline-cycles.json

Windows reports Job/GetProcessTimes CPU in 15.625 ms timer ticks, which adds several
milliseconds of quantization noise to short commands. QueryProcessCycleTime counts
the child's retired CPU cycles directly without tick quantization.

Both binaries run interleaved on the same compare.py workspace, swapping order each
round, with identical output checked after warmup.
"""
import argparse
import ctypes
import hashlib
import os
import statistics
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import ab  # noqa: E402
import benchenv as E  # noqa: E402
import compare as C  # noqa: E402
import run as R  # noqa: E402

TIMEOUT = 120
CASES = ("outline", "symbol", "find", "sql", "sql-schema", "version")

if E.WIN:
    from ctypes import wintypes

    _k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    _k32.QueryProcessCycleTime.argtypes = (wintypes.HANDLE, ctypes.POINTER(ctypes.c_uint64))
    _k32.QueryProcessCycleTime.restype = wintypes.BOOL
    _k32.GetProcessTimes.argtypes = (
        wintypes.HANDLE,
        ctypes.POINTER(ctypes.c_uint64),
        ctypes.POINTER(ctypes.c_uint64),
        ctypes.POINTER(ctypes.c_uint64),
        ctypes.POINTER(ctypes.c_uint64),
    )
    _k32.GetProcessTimes.restype = wintypes.BOOL
else:
    _k32 = None


def case_args(case, scale):
    """Bykit CLI arguments matching bench/compare.py for `case` at `scale`."""
    if case == "outline":
        return ["read", "src/engine.ts", "--outline"]
    if case == "symbol":
        m = C.SCALES[scale]["methods"] // 2
        return ["read", "src/engine.ts", "--symbol", f"Engine.method{m}", "--no-line-numbers"]
    if case == "find":
        return ["find", "useTranslation", "."]
    if case == "sql":
        return ["sql", "app.db", "select id, title, status from sessions order by created_at desc limit 8"]
    if case == "sql-schema":
        return ["sql", "app.db"]
    if case == "version":
        return ["--version"]
    raise ValueError(f"unknown case: {case}")


def run_once_windows(cmd, cwd, env):
    """Run one child process and return (rc, stdout, stderr, cycles, tick_cpu_ms, wall_ms)."""
    if not E.WIN or _k32 is None:
        raise RuntimeError("QueryProcessCycleTime is only available on Windows")
    t0 = time.perf_counter()
    proc = subprocess.Popen(
        cmd,
        cwd=cwd,
        env=env,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    try:
        out, err = proc.communicate(timeout=TIMEOUT)
        wall_ms = (time.perf_counter() - t0) * 1000.0
        cycles = ctypes.c_uint64(0)
        if not _k32.QueryProcessCycleTime(int(proc._handle), ctypes.byref(cycles)):
            raise OSError(ctypes.get_last_error(), "QueryProcessCycleTime failed")
        ct, et, kt, ut = (ctypes.c_uint64(0) for _ in range(4))
        if not _k32.GetProcessTimes(
            int(proc._handle),
            ctypes.byref(ct),
            ctypes.byref(et),
            ctypes.byref(kt),
            ctypes.byref(ut),
        ):
            raise OSError(ctypes.get_last_error(), "GetProcessTimes failed")
        tick_cpu_ms = (kt.value + ut.value) / 1e4
        return proc.returncode, out, err, int(cycles.value), tick_cpu_ms, wall_ms
    finally:
        proc.wait()


def summarize(values):
    """Distribution summary for one series."""
    ordered = sorted(values)
    q = statistics.quantiles(ordered, n=4, method="inclusive") if len(ordered) > 1 else [ordered[0]] * 3
    return {
        "n": len(ordered),
        "median": statistics.median(ordered),
        "mean": statistics.fmean(ordered),
        "stdev": statistics.stdev(ordered) if len(ordered) > 1 else 0.0,
        "q1": q[0],
        "q3": q[2],
        "min": ordered[0],
        "max": ordered[-1],
    }


def compare_series(old, new):
    """Summary of both series plus paired (new - old) median difference and 95% bootstrap CI."""
    old_s, new_s = summarize(old), summarize(new)
    med, low, high = ab.paired_difference(old, new)
    pct = (med / old_s["median"] * 100.0) if old_s["median"] else 0.0
    return {
        "old": old_s,
        "new": new_s,
        "pairedMedianDiff": med,
        "pairedCi95": [low, high],
        "pairedPct": pct,
    }


def measure_pair(old_bin, new_bin, args, cwd, env, runs, warmup, *,
                 check_output=True, runner=run_once_windows):
    """Interleave `old_bin` and `new_bin`, swapping order each round."""
    samples = {
        "old": {"cycles": [], "tickCpuMs": [], "wallMs": []},
        "new": {"cycles": [], "tickCpuMs": [], "wallMs": []},
    }
    first_output = None
    mismatches = 0
    for i in range(warmup + runs):
        order = (("old", old_bin), ("new", new_bin)) if i % 2 == 0 else (("new", new_bin), ("old", old_bin))
        for side, binary in order:
            rc, out, err, cycles, tick_cpu_ms, wall_ms = runner([binary, *args], cwd, env)
            if rc != 0:
                msg = err.decode("utf-8", "replace").strip()
                raise RuntimeError(f"{side} exited {rc}: {msg[:200]}")
            if i >= warmup:
                if check_output:
                    got = (out, err)
                    if first_output is None:
                        first_output = got
                    elif got != first_output:
                        mismatches += 1
                samples[side]["cycles"].append(cycles)
                samples[side]["tickCpuMs"].append(tick_cpu_ms)
                samples[side]["wallMs"].append(wall_ms)
    return {
        "rounds": runs,
        "warmup": warmup,
        "identicalOutput": (mismatches == 0) if check_output else None,
        "mismatches": mismatches,
        "cycles": compare_series(samples["old"]["cycles"], samples["new"]["cycles"]),
        "tickCpuMs": compare_series(samples["old"]["tickCpuMs"], samples["new"]["tickCpuMs"]),
        "wallMs": compare_series(samples["old"]["wallMs"], samples["new"]["wallMs"]),
    }


def format_report(case, scale, result):
    """Readable table for terminal output."""
    lines = [f"case: {case} ({scale}, {result['rounds']} interleaved rounds, {result['warmup']} warmup)"]
    if result["identicalOutput"] is not None:
        status = "identical" if result["identicalOutput"] else f"MISMATCH ({result['mismatches']})"
        lines.append(f"output: {status}")
    for key, label, div in (
        ("cycles", "M cycles", 1e6),
        ("tickCpuMs", "tick CPU ms", 1.0),
        ("wallMs", "wall ms", 1.0),
    ):
        m = result[key]
        o, n = m["old"], m["new"]
        diff = m["pairedMedianDiff"] / div
        lo, hi = (v / div for v in m["pairedCi95"])
        lines.append(
            f"  {label:11s}: "
            f"old med={o['median']/div:.3f} (IQR {o['q1']/div:.3f}-{o['q3']/div:.3f}, mean={o['mean']/div:.3f}, sd={o['stdev']/div:.3f}) | "
            f"new med={n['median']/div:.3f} (IQR {n['q1']/div:.3f}-{n['q3']/div:.3f}, mean={n['mean']/div:.3f}, sd={n['stdev']/div:.3f}) | "
            f"diff={diff:+.3f} [{lo:+.3f}, {hi:+.3f}] ({m['pairedPct']:+.2f}%)"
        )
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", type=Path)
    parser.add_argument("new", type=Path)
    parser.add_argument("--case", choices=CASES, default="outline")
    parser.add_argument("--scale", choices=tuple(C.SCALES), default="small")
    parser.add_argument("--runs", type=int, default=200)
    parser.add_argument("--warmup", type=int, default=10)
    parser.add_argument("--json", type=Path)
    options = parser.parse_args()
    if options.runs < 1 or options.warmup < 0:
        parser.error("need positive --runs and non-negative --warmup")
    if not E.WIN:
        parser.error("QueryProcessCycleTime requires Windows")
    E.check_python()
    E.exit_on_signals()
    old_bin, new_bin = (str(p.resolve(strict=True)) for p in (options.old, options.new))
    args = case_args(options.case, options.scale)
    env = R.make_env()
    ws = Path(E.temp_dir("bykit-cycles-"))
    try:
        C.gen_workspace(ws, C.SCALES[options.scale])
        result = measure_pair(
            old_bin,
            new_bin,
            args,
            ws,
            env,
            options.runs,
            options.warmup,
            check_output=options.case != "version",
        )
    finally:
        E.remove_tree(ws)
    print(format_report(options.case, options.scale, result))
    if options.json:
        payload = {
            "case": options.case,
            "scale": options.scale,
            "args": args,
            "oldVersion": E.version([old_bin, "--version"], env),
            "newVersion": E.version([new_bin, "--version"], env),
            "sha256": {
                "old": hashlib.sha256(Path(old_bin).read_bytes()).hexdigest(),
                "new": hashlib.sha256(Path(new_bin).read_bytes()).hexdigest(),
            },
            "result": result,
        }
        E.save_json(options.json, payload)
    if result["identicalOutput"] is False:
        sys.exit(1)


if __name__ == "__main__":
    main()
