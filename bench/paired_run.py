"""One paired run of two Bykit executables on this host, for release_guard.py.

    python bench/paired_run.py fixtures --reference OLD --candidate NEW \\
        --reference-tag v0.4.33 --tag v0.4.34 \\
        --output bench/results/paired/v0.4.34/windows-fixtures-1.json

Blocks alternate which executable goes first. Every timed run is kept. The
guard needs two such files per flagged case, so run it a second time into
another file. Arguments after `--` go to the harness. No model is called.
"""

import argparse
import datetime as dt
import hashlib
import json
import os
import platform
import subprocess
import sys
import tempfile
import uuid
from pathlib import Path
from types import SimpleNamespace

import release_guard as guard

BENCH = Path(__file__).resolve().parent
PLATFORM = {"win32": "windows", "linux": "linux", "darwin": "macos"}
# harness: (script, default runs per block). Blocks x runs reaches the 100
# observations that p90 and p95 need, except where a harness fixes its counts.
HARNESSES = {
    "fixtures": ("perf_suite.py", 51),
    "usual": ("compare.py", 25),
    "agents": ("compare_rivals.py", 25),
    "extra": ("compare_extra.py", 25),
    "log": ("check_log.py", None),
    "sessions": ("session_results.py", None),
}
SUITES = {"usual": "Usual tools", "agents": "Agent tools"}


def command(harness, binary, runs, folder, extra):
    script, _ = HARNESSES[harness]
    cmd = [sys.executable, str(BENCH / script), "--bykit", str(binary)]
    result = folder / "report.json"
    if harness == "fixtures":
        cmd += ["--fixtures-only", "--runs", str(runs), "--warmup", "2", "--json", str(result)]
    elif harness in SUITES:
        cmd += ["--runs", str(runs), "--warmup", "2", "--json", str(result),
                "--out", str(folder / "report.md")]
    elif harness == "extra":
        cmd += ["--runs", str(runs), "--out", str(result)]
    else:
        cmd += ["--out", str(result)]
    return cmd + extra


def observations(harness, folder):
    """{guard case: {observation: values}} from one harness report."""
    path = folder / "report.json"
    data = json.loads(path.read_text(encoding="utf-8-sig"))
    if harness == "fixtures":
        guard.require(all(r["passed"] for r in data["benchmarks"]), "A fixture failed")
        return {"perf | " + r["name"]: {"ms": r["timesMs"]} for r in data["benchmarks"]}
    if harness == "sessions":
        return {
            f"session | {category} | {name} | {column}": {"ms": values}
            for category in ("browser", "probes", "worker")
            for name, row in data[category].items()
            for column, values in row.items()
        }
    import publish_matrix

    system = PLATFORM[sys.platform]
    options = SimpleNamespace(report=[], supplement=[], peak_from=[], measured_at="", environment="")
    if harness in SUITES:
        options.report.append((f"{system}:{SUITES[harness]}", path, folder / "report.md"))
    else:
        options.supplement.append(f"{system}:{path}")
    return {
        guard.case_key(row): row["raw"]
        for row in publish_matrix.build_dataset(options)["rows"]
        if row["tool"] == "bykit" and row.get("raw")
    }


def measure(harness, binaries, blocks, runs, extra, run=subprocess.run):
    """Alternate the two executables and pool every observation per case."""
    order, cases = [], {}
    env = dict(os.environ, BYKIT_BENCH_SAMPLES="1")
    for block in range(blocks):
        sides = guard.SIDES if block % 2 == 0 else guard.SIDES[::-1]
        for side in sides:
            with tempfile.TemporaryDirectory() as folder:
                folder = Path(folder)
                run(command(harness, binaries[side], runs, folder, extra), check=True, env=env)
                for case, values in observations(harness, folder).items():
                    pooled = cases.setdefault(case, {}).setdefault(side, {})
                    for key, found in values.items():
                        pooled.setdefault(key, []).extend(found)
            order.append(side)
    # A case one side could not run has no pair.
    return order, {case: sides for case, sides in cases.items() if set(sides) == set(guard.SIDES)}


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    extra = []
    if "--" in argv:
        split = argv.index("--")
        argv, extra = argv[:split], argv[split + 1:]
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("harness", choices=HARNESSES)
    p.add_argument("--reference", type=Path, required=True, help="Published executable of --reference-tag")
    p.add_argument("--candidate", type=Path, required=True, help="The measured release candidate")
    p.add_argument("--reference-tag", required=True)
    p.add_argument("--tag", required=True)
    p.add_argument("--blocks", type=int, default=4, help="Even number of alternating blocks")
    p.add_argument("--runs", type=int, help="Timed runs per block, where the harness takes it")
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args(argv)
    if args.blocks < 2 or args.blocks % 2:
        p.error("--blocks must be an even number, at least 2")
    if args.output.exists():
        p.error("Keep every run. Use a new output path")
    binaries = {
        "reference": args.reference.resolve(strict=True),
        "candidate": args.candidate.resolve(strict=True),
    }
    versions = {}
    for side, tag in (("reference", args.reference_tag), ("candidate", args.tag)):
        versions[side] = subprocess.check_output([binaries[side], "--version"], text=True).strip()
        if versions[side] != "bykit " + tag[1:]:
            p.error(f"The {side} executable reports {versions[side]!r}, not {tag}")
    digests = {side: hashlib.sha256(path.read_bytes()).hexdigest() for side, path in binaries.items()}
    # The guard compares this commit's runtime sources with the released ones.
    if subprocess.run(["git", "diff", "--quiet", "HEAD", "--", *guard.RUNTIME_SOURCES],
                      cwd=guard.ROOT).returncode:
        p.error("Commit the runtime sources of the candidate first")
    source = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=guard.ROOT, text=True).strip()
    started = dt.datetime.now(dt.timezone.utc).isoformat()
    order, cases = measure(args.harness, binaries, args.blocks, args.runs or HARNESSES[args.harness][1],
                           extra)
    guard.require(cases, "No Bykit case was measured on both sides")
    for side, path in binaries.items():
        guard.require(hashlib.sha256(path.read_bytes()).hexdigest() == digests[side],
                      f"The {side} executable changed during the run")
    record = {
        "format": guard.PAIRED_FORMAT, "platform": PLATFORM[sys.platform], "harness": args.harness,
        "tag": args.tag, "reference": args.reference_tag,
        "version": versions["candidate"], "referenceVersion": versions["reference"],
        "binary": digests["candidate"], "referenceBinary": digests["reference"],
        "source": source, "run": uuid.uuid4().hex, "startedAt": started, "order": order,
        "environment": {"system": platform.system(), "arch": platform.machine(), "cpus": os.cpu_count()},
        "cases": cases,
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(record, sort_keys=True, separators=(",", ":"), allow_nan=False) + "\n",
                           encoding="utf8", newline="\n")
    print(f"{len(cases)} cases, {args.blocks} alternating blocks: {args.output}")


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    main()
