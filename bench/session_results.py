"""Release measurements for a single Windows build, separate from tool rankings."""
import argparse
from itertools import permutations
import json
import math
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
import tempfile

BROWSER = ("CLI", "Flow", "Browser MCP")
WORKER = ("read_lines", "read_symbol", "read_multi", "json_query", "find_pattern",
          "symbol_decl", "diff_summary", "diff_file")
PROBES = ("context", "diagnose", "impact", "impact --symbol", "diff --semantic",
          "diff --semantic (24 files)", "read --changes", "check --affected",
          "page --extract", "page --annotate", "page history")


def summarize(report, version, sha):
    """Reject incomplete or mixed releases. Only compute medians from checked samples."""
    if not sha or report["version"] != version or report["sha256"] != sha:
        raise ValueError("Session benchmarks must match the Windows release binary")
    if report["verified"] is not True:
        raise ValueError("Session benchmarks require verified output")

    def series(names, rows, lengths):
        if set(rows) != set(names):
            raise ValueError("Incomplete session workload list")
        result = []
        for name in names:
            row = {"name": name}
            for key, length in lengths.items():
                values = rows[name][key]
                if len(values) != length or not all(type(v) in (int, float) and math.isfinite(v)
                                                    and v > 0 for v in values):
                    raise ValueError(f"Invalid samples for {name} {key}")
                row[key] = round(median(values), 2)
            result.append(row)
        return result

    return {
        "browser": series(BROWSER, report["browser"], {"ms": 12}),
        "probes": series(PROBES, report["probes"], {"ms": 5}),
        "worker": series(WORKER, report["worker"], {
            "coldCli": 10, "first": 10, "warmCli": 20, "warm": 20,
        }),
    }


def collect(features, worker):
    browser = features["browser"]
    env, checks = features["environment"], worker["overall"]
    if (features["errors"] or browser["cleanup"] or env["system"] != "Windows"
            or worker["platform"]["system"] != "Windows"
            or sorted(map(tuple, browser["orders"])) != sorted(list(permutations(BROWSER)) * 2)
            or checks["all_byte_exact"] is not True or checks["warm_worker_recycled"] is not False
            or not checks["probes"]["managed_recycle"]["passed"]
            or not all(p["passed"] for p in checks["probes"].values())
            or worker["config"]["worker_file_cache"] is not False):
        raise ValueError("Session verification, isolation or cleanup failed")

    def timings(rows):
        if len({row["name"] for row in rows}) != len(rows) or any(
                sample["status"] != "verified" for row in rows for sample in row["samples"]):
            raise ValueError("Duplicate workload or unverified session sample")
        return {row["name"]: {"ms": [s["ms"] for s in row["samples"]]} for row in rows}

    # Keep private run metadata, arguments and host paths out of the release data.
    report = {
        "version": env["bykit"], "sha256": env["sha256"], "verified": True,
        "browser": timings(browser["arms"]), "probes": timings(features["probes"]),
        "worker": {t["name"]: {
            "coldCli": t["cold_first"]["oneshot_ms"], "first": t["cold_first"]["worker_ms"],
            "warmCli": t["warm_repeats"]["oneshot_ms"], "warm": t["warm_repeats"]["worker_ms"],
        } for t in worker["tasks"]},
    }
    summarize(report, worker["bykit_version"], worker["bykit_sha256"])
    return report


if __name__ == "__main__":
    import daemon_ab

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bykit", type=Path, required=True)
    parser.add_argument("--browser", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    exe = args.bykit.resolve(strict=True)
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "features.json"
        subprocess.run([sys.executable, Path(__file__).with_name("feature_suite.py"),
                        "--bykit", exe, "--blocks", "2", "--probe-repeats", "5", "--out", path],
                       env=dict(os.environ, BYKIT_BROWSER=str(args.browser.resolve(strict=True))), check=True)
        result = collect(json.loads(path.read_bytes()), daemon_ab.run_benchmark(exe, runs=20, cold_runs=10))
    args.out.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8", newline="\n")
    print("Verified browser sessions, independent probes and stdio requests", args.out)
