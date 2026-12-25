"""Fetch the paired files of a Refresh benchmarks run and say where each open target stands.

    python bench/collect_paired.py RUN_ID --previous target/bykit-v0.4.35-benchmarks.json
    python bench/collect_paired.py --previous ...              # only judge the files that are there

The files of all `interleaved-*` artifacts go to bench/results/paired/TAG/, beside
the local Windows runs. The verdicts are those of release_guard.judge(). A target is
`met` only with --report, a preflight or release file whose value is within it.
"""

import argparse
from collections import Counter
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

import release_guard as guard

PAIRED = guard.ROOT / "bench" / "results" / "paired"


def gather(source, paired=PAIRED):
    """Move the paired files under `source` into paired/TAG/; their tag. An existing file is kept."""
    files = sorted(Path(source).rglob("*.json"))
    guard.require(files, "No paired file was downloaded")
    tags = {guard.load(path)["tag"] for path in files}
    guard.require(len(tags) == 1, f"Files of several candidates: {sorted(tags)}")
    folder = Path(paired) / tags.pop()
    folder.mkdir(parents=True, exist_ok=True)
    guard.require(len({path.name for path in files}) == len(files), "Two artifacts hold a file of the same name")
    for path in files:
        target = folder / path.name
        guard.require(not target.exists() or target.read_bytes() == path.read_bytes(),
                      f"Keep every run. {target.name} is there with other content")
        shutil.copyfile(path, target)
    return folder


def standing(previous, paired, report=None):
    """[(target, verdict, runs)] for every open target of the previous asset."""
    rows = (report or {}).get("rows", {})
    found = []
    for item in previous.get("nextRelease", []):
        case, metric = item["case"], item["metric"]
        value = rows.get(case, {}).get(metric)
        verdict, runs = guard.judge(paired, case, metric, item["since"])
        if value is not None and value <= item["target"]:
            verdict = "met"
        found.append((item, verdict or "undecided", runs))
    return found


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("run_id", nargs="?", help="Actions run to download")
    p.add_argument("--previous", type=Path, required=True, help="The last published benchmark asset")
    p.add_argument("--report", type=Path, help="Preflight or release JSON of the candidate, for `met`")
    p.add_argument("--tag", help="Candidate tag, without RUN_ID. Default: the newest folder")
    args = p.parse_args(argv)
    if args.run_id:
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run(["gh", "run", "download", args.run_id, "--pattern", "interleaved-*", "--dir", tmp],
                           cwd=guard.ROOT, check=True)
            folder = gather(tmp)
    else:
        folders = [path for path in PAIRED.glob("v*") if guard.TAG.fullmatch(path.name)]
        folder = PAIRED / args.tag if args.tag else max(
            folders, key=lambda path: tuple(map(int, guard.TAG.fullmatch(path.name).groups()[:3])))
    report = guard.load(args.report) if args.report else None
    current = {"tag": folder.name, "binaries": (report or {}).get("binaries", {})}
    paired = guard.load_evidence(sorted(folder.glob("*.json")), current)
    found = standing(guard.load(args.previous), paired, report)
    for item, verdict, runs in found:
        values = " ".join(f"{run['reference']}>{run['candidate']}" for run in runs)
        print(f"{verdict:14} {item['since']} {item['metric']:8} {item['case']}  [{len(runs)} runs {values}]")
    print(f"{len(found)} open targets, {len(paired)} files in {folder}: {dict(Counter(v for _, v, _ in found))}")


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    main()
