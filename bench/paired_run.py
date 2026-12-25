"""One paired run of two Bykit executables on this host, for release_guard.py.

    python bench/paired_run.py fixtures --reference OLD --candidate NEW \\
        --reference-tag v0.4.33 --tag v0.4.34 \\
        --output bench/results/paired/v0.4.34/windows-fixtures-1.json

Blocks alternate which executable goes first. Every timed run is kept. The
guard needs two such files per flagged case, so run it a second time into
another file. Arguments after `--` go to the harness. No model is called.

With --references, one pass covers several earlier releases and writes one
file for each, with its tag added to the name:

    python bench/paired_run.py usual --candidate NEW --tag v0.4.35 \\
        --references v0.4.32=OLD32 v0.4.34=OLD34 \\
        --output bench/results/paired/v0.4.35/windows-usual-1.json

The comparison harnesses then switch the executable at every single call, so
load on the host reaches all of them alike. The others alternate small blocks.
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
    "log": ("check_log.py", 25),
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
    elif harness in ("extra", "log"):
        cmd += ["--runs", str(runs), "--out", str(result)]
    else:
        cmd += ["--out", str(result)]
    return cmd + extra


def observations(harness, folder, partial=False):
    """{guard case: {observation: values}} from one harness report."""
    path = folder / "report.json"
    data = json.loads(path.read_text(encoding="utf-8-sig"))
    if harness == "fixtures":
        guard.require(partial or all(r["passed"] for r in data["benchmarks"]), "A fixture failed")
        return {"perf | " + r["name"]: {"ms": r["timesMs"]} for r in data["benchmarks"] if r["passed"]}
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


def interleaved(harness, candidate, references, runs, blocks, extra, run=subprocess.run, failed=None):
    """{tag: (order, cases)} from one pass over the candidate and all references.

    With a `failed` list, a harness that exits 1 after writing its report does not end
    the pass: what it measured is kept and its exit code is added to the list."""
    tags = list(references)
    env = dict(os.environ, BYKIT_BENCH_SAMPLES="1")
    if harness in SUITES or harness == "extra":
        env["BYKIT_BENCH_REFERENCES"] = json.dumps({tag: str(path) for tag, path in references.items()})
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            done = run(command(harness, candidate, runs, folder, extra), check=failed is None, env=env)
            if failed is not None and done.returncode:
                if not (folder / "report.json").exists():
                    raise subprocess.CalledProcessError(done.returncode, done.args)
                failed.append(done.returncode)
            found = observations(harness, folder)
        # compare.measure_builds() starts with the candidate and turns the order around every round.
        order = [side for i in range(runs) for side in (guard.SIDES[::-1] if i % 2 == 0 else guard.SIDES)]
        result = {}
        for tag in tags:
            cases = {}
            for case, raw in found.items():
                earlier = (raw.get("builds") or {}).get(tag)
                if earlier:
                    cases[case] = {"candidate": {k: v for k, v in raw.items() if k != "builds"}, "reference": earlier}
            result[tag] = order, cases
        return result
    pooled = {side: {} for side in (None, *tags)}
    sequence = []
    for block in range(blocks):
        for side in (None, *tags) if block % 2 == 0 else (*reversed(tags), None):
            with tempfile.TemporaryDirectory() as folder:
                folder = Path(folder)
                binary = references[side] if side else candidate
                line = command(harness, binary, runs, folder, extra)
                done = run(line, check=False, env=env)
                if not (folder / "report.json").exists():
                    # One failed probe on a busy host must not cost all blocks before it.
                    print(f"{side or 'candidate'}: exit {done.returncode} without a report, measured once more", flush=True)
                    done = run(line, check=True, env=env)
                # An earlier release can lack what a newer fixture checks. Its report is still written.
                if side is None and done.returncode:
                    if failed is None:
                        raise subprocess.CalledProcessError(done.returncode, line)
                    failed.append(done.returncode)
                for case, values in observations(harness, folder, partial=side is not None or failed is not None).items():
                    for key, found in values.items():
                        pooled[side].setdefault(case, {}).setdefault(key, []).extend(found)
            sequence.append(side)
    return {tag: (["reference" if side else "candidate" for side in sequence if side in (None, tag)],
                  {case: {"candidate": values, "reference": pooled[tag][case]}
                   for case, values in pooled[None].items() if case in pooled[tag]})
            for tag in tags}


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    extra = []
    if "--" in argv:
        split = argv.index("--")
        argv, extra = argv[:split], argv[split + 1:]
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("harness", choices=HARNESSES)
    p.add_argument("--reference", type=Path, help="Published executable of --reference-tag")
    p.add_argument("--candidate", type=Path, required=True, help="The measured release candidate")
    p.add_argument("--reference-tag")
    p.add_argument("--references", nargs="+", metavar="TAG=PATH", help="Published executables, measured in one pass")
    p.add_argument("--tag", required=True)
    p.add_argument("--blocks", type=int, default=4, help="Even number of alternating blocks")
    p.add_argument("--runs", type=int, help="Timed runs per block, where the harness takes it")
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args(argv)
    if args.blocks < 2 or args.blocks % 2:
        p.error("--blocks must be an even number, at least 2")
    if bool(args.references) == bool(args.reference and args.reference_tag):
        p.error("Give --reference with --reference-tag, or --references")
    several = args.references is not None
    named = dict(item.split("=", 1) for item in args.references) if several else {args.reference_tag: args.reference}
    outputs = {tag: args.output.with_name(f"{args.output.stem}-{tag}.json") if several else args.output for tag in named}
    if any(path.exists() for path in outputs.values()):
        p.error("Keep every run. Use a new output path")
    binaries = {tag: Path(path).resolve(strict=True) for tag, path in {**named, args.tag: args.candidate}.items()}
    versions = {}
    for tag, path in binaries.items():
        versions[tag] = subprocess.check_output([path, "--version"], text=True).strip()
        if versions[tag] != "bykit " + tag[1:]:
            p.error(f"The {tag} executable reports {versions[tag]!r}")
    digests = {tag: hashlib.sha256(path.read_bytes()).hexdigest() for tag, path in binaries.items()}
    # The guard compares this commit's runtime sources with the released ones.
    if subprocess.run(["git", "diff", "--quiet", "HEAD", "--", *guard.RUNTIME_SOURCES],
                      cwd=guard.ROOT).returncode:
        p.error("Commit the runtime sources of the candidate first")
    source = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=guard.ROOT, text=True).strip()
    started, failed = dt.datetime.now(dt.timezone.utc).isoformat(), []
    runs = args.runs or (100 if several and args.harness in (*SUITES, "extra") else HARNESSES[args.harness][1])
    if several:
        found = interleaved(args.harness, binaries[args.tag], {tag: binaries[tag] for tag in named}, runs,
                            args.blocks, extra, failed=failed)
    else:
        sides = {"reference": binaries[args.reference_tag], "candidate": binaries[args.tag]}
        found = {args.reference_tag: measure(args.harness, sides, args.blocks, runs, extra)}
    for tag, path in binaries.items():
        guard.require(hashlib.sha256(path.read_bytes()).hexdigest() == digests[tag],
                      f"The {tag} executable changed during the run")
    for tag, (order, cases) in found.items():
        guard.require(cases, f"No Bykit case was measured with both {tag} and the candidate")
        record = {
            "format": guard.PAIRED_FORMAT, "platform": PLATFORM[sys.platform], "harness": args.harness,
            "tag": args.tag, "reference": tag,
            "version": versions[args.tag], "referenceVersion": versions[tag],
            "binary": digests[args.tag], "referenceBinary": digests[tag],
            "source": source, "run": uuid.uuid4().hex, "startedAt": started, "order": order,
            "environment": {"system": platform.system(), "arch": platform.machine(), "cpus": os.cpu_count()},
            "cases": cases,
        }
        outputs[tag].parent.mkdir(parents=True, exist_ok=True)
        outputs[tag].write_text(json.dumps(record, sort_keys=True, separators=(",", ":"), allow_nan=False) + "\n",
                                encoding="utf8", newline="\n")
        print(f"{len(cases)} cases: {outputs[tag]}")
    if failed:
        sys.exit("A harness failed. The files hold only what it measured.")

if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    main()
