"""Build the versioned benchmark asset and refuse unapproved regressions."""

import argparse
import hashlib
import json
import math
import re
import statistics
import subprocess
import sys
from collections import Counter
from pathlib import Path
from tempfile import TemporaryDirectory

import record_ai

ROOT = Path(__file__).resolve().parents[1]
BOOTSTRAP = "v0.4.32"
DEV_AI = "dev-cabddb9ace92"
# Releases the owner approved with one Terra round (16 prompts) instead of the full
# comparison. `source` has the measured runtime sources. `failed` lists the commands
# that did not succeed in the recorded trials. See bench/release-guard.md.
QUICK = {
    "v0.4.33": {
        "previous": BOOTSTRAP,
        "source": "aabca2bfa22fe98fd19c35ae6409ce4c9db3ccc5",
        "failed": {("repair", "new"): 1},
    },
    "v0.4.34": {
        "previous": "v0.4.33",
        "source": "d45fd4d4b1dd6a8878e41d0a2003a10cb4184608",
        "failed": {},
    },
    "v0.4.35": {
        "previous": "v0.4.34",
        "source": "174af13375a93383875755cb130719b9490f2527",
        "failed": {("sql", "raw"): 1},
    },
    "v0.4.36": {
        "previous": "v0.4.35",
        "source": "91f2693b0b8bbab5e0660610dd0a4a4ae6b68d66",
        "failed": {},
    },
    "v0.4.37": {
        "previous": "v0.4.36",
        "source": "6d697ff13213f09db8130a606e5dc4dd9fa4009a",
        "failed": {},
    },
    "v0.4.38": {
        "previous": "v0.4.37",
        "source": "82f07594086f158c92660db891a1515a7f813ce0",
        "failed": {},
    },
    "v0.4.39": {
        "previous": "v0.4.38",
        "source": "474b9e935f280025270373e0d3cc279a7bb7f9e5",
        "failed": {},
    },
    "v0.4.40": {
        "previous": "v0.4.39",
        "source": "e5552e873007341141008ef7884a2ce5de7a8c96",
        "failed": {},
    },
}
# The releases that may defer a target they inherited from the release before. The owner allowed any for
# the first two. None: any target. Otherwise only the ones named here.
DEFER_AGAIN = {
    "v0.4.34": None,
    "v0.4.35": None,
    # A CPU time below the clock tick of Windows. See bench/release-guard.md.
    "v0.4.36": {("cli | windows | Agent tools | small | Search: every useTranslation (80 hits in 40 files)"
                 " | Search results | bykit find --all", "cpuMs")},
    # The digest ends with the path of its log, which is longer on the runner than on the reference PC.
    "v0.4.37": {("perf | run noisy test output digest (~150 KB, 3 failures)", "tokens")},
    "v0.4.38": {("perf | run noisy test output digest (~150 KB, 3 failures)", "tokens")},
    "v0.4.39": {("perf | run noisy test output digest (~150 KB, 3 failures)", "tokens")},
    # Ticks of the Windows clock again; the profile with an instruction count is still due.
    "v0.4.40": {("cli | windows | Usual tools | small | Understand a 976-line file (declarations: 37)"
                 " | Declaration outline | bykit read --outline", "cpuMs")},
}
TAG = re.compile(r"v(\d+)\.(\d+)\.(\d+)(?:-preview\.([1-9]\d*))?")
HIGHER_BETTER = {
    "complete",
    "coverage",
    "eligible",
    "baseline",
    "samples",
    "correct",
    "equivalent",
}
HARD = HIGHER_BETTER | {"failedCommands"}
# A change beyond both the relative and absolute noise floors blocks publication.
NOISE = {
    "medianMs": (0.10, 1),
    "cpuMs": (0.10, 1),
    "peakMb": (0.05, 0.25),
    "p90Ms": (0.25, 3),
    "p95Ms": (0.25, 3),
    "wallMs": (0.15, 1000),
}
# Time, CPU and memory drift between days and hosts. Across reports an excess
# only asks for a same-host paired measurement, which makes the decision.
# Each entry is the observation it needs and the fewest per binary in one run.
PAIRED = {
    "medianMs": ("ms", 10),
    "cpuMs": ("cpuMs", 10),
    "peakMb": ("peakMb", 10),
    "p90Ms": ("ms", 100),
    "p95Ms": ("ms", 100),
    "tokens": ("tokens", 10),
}
# The output of these commands holds a random log name, a port, a temp path or request durations, so its
# token count moves by a few between two runs of one build. Any other token count is decided from the reports.
VARYING = re.compile(r" \| bykit (?:run --|shot |serve\b)| \| Network trace \| bykit page ")
PAIRED_FORMAT = "bykit-paired-1"
SIDES = ("reference", "candidate")
BLOCKING = ("missing", "blocked", "overdue", "confirmed", "unresolved", "needsPaired")
# Worst first, to describe a case by one word.
SEVERITY = (*BLOCKING, "accepted", "notReproduced")
RUNTIME_SOURCES = ("src", "Cargo.toml", "Cargo.lock", "build.rs", ".cargo")


def load(path):
    return json.loads(path.read_bytes())


def require(condition, message):
    if not condition:
        raise ValueError(message)


def number(value):
    return type(value) in (float, int) and math.isfinite(value) and value >= 0


def add(rows, key, **metrics):
    require(key not in rows and metrics, f"Duplicate or empty benchmark: {key}")
    require(all(number(v) for v in metrics.values()), f"Invalid benchmark value: {key}")
    rows[key] = metrics


def perf_rows(report, tag):
    require(report["bykitVersion"] == f"bykit {tag[1:]}", "Mismatched perf version")
    require(
        report["tokenMethod"] == "tiktoken o200k_base",
        "Expected exact o200k_base tokens",
    )
    require(
        not any(report.get(k) for k in ("telemetry", "sessionAudit", "comparison")),
        "Only --fixtures-only reports may be published",
    )
    rows = {}
    for r in report["benchmarks"]:
        require(r["passed"] is True and r["runs"] > 0, f"Failed fixture: {r['name']}")
        add(
            rows,
            "perf | " + r["name"],
            tokens=r["outTokens"],
            medianMs=r["p50Ms"],
            p95Ms=r["p95Ms"],
            samples=r["runs"],
            equivalent=int(r.get("equivalent", False)),
        )
    require(len(rows) >= 34, "Incomplete performance suite")
    return rows


def ai_rows(rows, ai, version, sha):
    record_ai.validate(ai, version, sha)
    for model, tasks in ai["cases"].items():
        totals = Counter()
        for name, arms in tasks.items():
            metrics = Counter()
            for arm, records in arms.items():
                for (
                    uncached,
                    cached,
                    output,
                    ms,
                    tools,
                    _,
                    correct,
                    failed,
                    _,
                ) in records:
                    require(correct == 1, f"Incorrect AI answer: {model} {arm} {name}")
                    if arm == "new":
                        metrics.update(
                            tokens=uncached + cached + output,
                            uncachedPlusOutput=uncached + output,
                            toolCalls=tools,
                            wallMs=ms,
                            correct=correct,
                            failedCommands=failed,
                        )
            add(rows, f"ai | {model} | {name}", **metrics)
            totals.update(metrics)
        add(rows, f"ai | {model} | total", **totals)


def case_key(row):
    fields = ("platform", "suite", "scale", "workload", "outputScope", "variant")
    return " | ".join(["cli", *(row[k] for k in fields)])


def machine(tag, read):
    """Read only synthetic public reports. Keep CLI variants and platforms separate."""
    data = read("site/assets/benchmark-data.json")
    require(data["bykitVersion"] == tag[1:], "Mismatched site data")
    rows = perf_rows(read("bench/results/current/windows/perf.json"), tag)
    rivals = {}
    for r in data["rows"]:
        if r["tool"] != "bykit":
            # Context for reading a report. Never used in a decision.
            if r.get("medianMs") is not None:
                rivals[case_key(r)] = r["medianMs"]
            continue
        require(r["toolVersion"] == "bykit " + tag[1:], "Mixed release data")
        key = case_key(r)
        metrics = {
            k: r[k]
            for k in (
                "tokens",
                "medianMs",
                "p90Ms",
                "cpuMs",
                "peakMb",
                "coverage",
                "samples",
            )
            if r.get(k) is not None
        }
        require(
            r["status"] != "failed" or r["outputScope"] == "First page",
            f"Failed benchmark: {key}",
        )
        add(
            rows,
            key,
            **metrics,
            complete=int(r["status"] == "complete"),
            eligible=int(r["eligible"]),
            baseline=int(r["baseline"]),
        )
    for category, cases in data["sessions"].items():
        for r in cases:
            for col, ms in r.items():
                if col != "name":
                    add(
                        rows, f"session | {category} | {r['name']} | {col}", medianMs=ms
                    )
    sha = read("bench/results/current/windows/bgrep.json")["sha256"]["bykit"]
    binaries = {"windows": sha}
    for platform in ("linux", "macos"):
        try:
            report = read(f"bench/results/current/{platform}/bgrep.json")
            binaries[platform] = report["sha256"]["bykit"]
        except (OSError, KeyError, subprocess.CalledProcessError):
            pass
    return {
        "tag": tag,
        "rows": rows,
        "rivals": rivals,
        "binaries": binaries,
        "windowsBinary": sha,
        "measuredAt": data["measuredAt"],
    }


def stable(tag, read, ai):
    current = machine(tag, read)
    version = DEV_AI if tag == BOOTSTRAP else tag[1:]
    sha = current["windowsBinary"]
    if tag == BOOTSTRAP:
        require(ai["binary"].startswith(DEV_AI[4:]), "Wrong development reference")
    ai_rows(current["rows"], ai, version, ai["binary"] if tag == BOOTSTRAP else sha)
    return {**current, "ai": ai}


def machine_only(previous):
    old = {k: v for k, v in previous.items() if k != "ai"}
    old["rows"] = {k: v for k, v in old["rows"].items() if not k.startswith("ai | ")}
    return old


def preflight(previous, current, paired=None, *, cross_day=True):
    """Diagnose local fixtures before spending money on live trials."""
    report = compare(
        machine_only(previous), current, paired=paired, cross_day=cross_day, release=False
    )
    # A clean preflight must never be accepted as a published release asset.
    report["preflightPassed"] = report.pop("passed")
    report["passed"] = False
    return report


def check_quick(data, reference, tag, sha):
    """One Terra pair per task. Never compare a single round to two rounds."""
    if tag == "v0.4.33":
        sha = record_ai.QUICK_0433_SHA
    record_ai.validate(data, tag[1:], sha, quick=True)
    for key in ("fixture", "prompts", "common", "effort"):
        require(data[key] == reference[key], f"Quick trial contract changed: {key}")
    for task, arms in data["cases"][record_ai.QUICK_MODEL].items():
        for arm, (row,) in arms.items():
            require(row[6] == 1, f"Incorrect quick answer: {task} {arm}")
            allowed = QUICK[tag]["failed"].get((task, arm), 0)
            require(row[7] <= allowed and row[8] == 0, f"Unexpected command outcome: {task} {arm}")


def restore_full_reference(previous):
    # After a 16-prompt check, keep its machine debt, but carry forward the
    # last full AI reference when evaluating the next release.
    if previous["tag"] not in QUICK or "quickAI" not in previous:
        return previous
    require(previous["aiReference"] == DEV_AI, "Unknown full AI reference")
    ai = load(ROOT / f"bench/results/ai/{DEV_AI}.json")
    check_quick(previous["quickAI"], ai, previous["tag"], previous.get("windowsBinary"))
    rows = dict(previous["rows"])
    ai_rows(rows, ai, DEV_AI, ai["binary"])
    return {**previous, "ai": ai, "rows": rows}


def bootstrap():
    # The last release without a guard asset. Its AI trials were measured later.
    def read(path):
        return json.loads(
            subprocess.check_output(["git", "show", f"{BOOTSTRAP}:{path}"])
        )

    return stable(BOOTSTRAP, read, load(ROOT / f"bench/results/ai/{DEV_AI}.json"))


def noise(case, metric, before, after):
    if metric in NOISE:
        fraction, minimum = NOISE[metric]
        return after - before <= max(minimum, before * fraction)
    if (
        case.startswith("ai | ")
        and not case.endswith(" | total")
        and metric in ("tokens", "uncachedPlusOutput")
    ):
        return after - before <= before * 0.05
    if metric == "tokens" and case.startswith(
        (
            "perf | history (",
            "perf | run noisy ",
            "perf | hook --self ",
            "perf | port listener ",
            "perf | setup --global ",
        )
    ):
        # Git hashes, generated paths, process ids and durations vary between runs.
        return after - before <= max(3, before * 0.02)
    return False


def pairable(case, metric):
    return metric in PAIRED and (metric != "tokens" or case.startswith("cli | ") and bool(VARYING.search(case)))


def statistic(metric, values):
    """The same definitions as the harnesses that publish these metrics."""
    if metric in ("cpuMs", "tokens"):
        return statistics.fmean(values)
    ordered = sorted(values)
    if metric == "p90Ms":
        return ordered[max(0, int(round(0.9 * len(ordered))) - 1)]
    if metric == "p95Ms":
        return ordered[int(round(0.95 * (len(ordered) - 1)))]
    return statistics.median(ordered)


def platform_of(case):
    # Fixture and session rows come from the Windows reports.
    parts = case.split(" | ")
    return parts[1] if parts[0] == "cli" else "windows"


def judge(paired, case, metric, reference):
    """(verdict, runs). A verdict needs two qualifying runs against `reference`."""
    key, minimum = PAIRED[metric]
    runs = []
    for run in paired or ():
        if run["platform"] != platform_of(case) or run["reference"] != reference:
            continue
        sides = run["cases"].get(case, {})
        before, after = (sides.get(side, {}).get(key, []) for side in SIDES)
        if min(len(before), len(after)) < minimum:
            continue
        values = statistic(metric, before), statistic(metric, after)
        runs.append(
            {
                "run": run["run"],
                "reference": round(values[0], 3),
                "candidate": round(values[1], 3),
                "observations": [len(before), len(after)],
                # Half a token on average over the runs is no token.
                "excess": values[1] - values[0] >= 0.5 if metric == "tokens" else not noise(case, metric, *values),
            }
        )
    if len(runs) < 2:
        return None, runs
    repeated = sum(run["excess"] for run in runs) >= 2
    return "confirmed" if repeated else "notReproduced", runs


def check_evidence(data, current):
    """Reject a paired file that does not describe this candidate."""
    name = "paired evidence"
    require(data.get("format") == PAIRED_FORMAT, f"Unknown {name} format")
    require(data["platform"] in ("windows", "linux", "macos"), f"Unknown platform in {name}")
    require(data["tag"] == current["tag"], f"Another candidate tag in {name}")
    require(TAG.fullmatch(data["reference"]), f"Invalid reference tag in {name}")
    for field, tag in (("version", data["tag"]), ("referenceVersion", data["reference"])):
        require(data[field] == "bykit " + tag[1:], f"Wrong executable version in {name}")
    for field in ("binary", "referenceBinary"):
        require(re.fullmatch("[a-f0-9]{64}", data[field]), f"Invalid {field} in {name}")
    require(data["binary"] != data["referenceBinary"], f"One executable twice in {name}")
    known = current.get("binaries", {}).get(data["platform"])
    require(known in (None, data["binary"]), f"Candidate executable differs from the measured one in {name}")
    require(re.fullmatch("[a-f0-9]{40}", data["source"]), f"Missing source commit in {name}")
    require(isinstance(data["run"], str) and data["run"], f"Missing run id in {name}")
    order = data["order"]
    blocks = [order[i : i + 2] for i in range(0, len(order), 2)]
    require(
        len(blocks) >= 2
        and all(sorted(block) == sorted(SIDES) for block in blocks)
        and all(a[0] != b[0] for a, b in zip(blocks, blocks[1:])),
        f"Runs are not interleaved in alternating order in {name}",
    )
    for case, sides in data["cases"].items():
        require(set(sides) == set(SIDES), f"Missing a side of {case} in {name}")
        for observations in sides.values():
            require(
                all(values and all(number(v) for v in values) for values in observations.values()),
                f"Invalid observations of {case} in {name}",
            )
    return data


def check_independence(paired):
    runs = [data["run"] for data in paired]
    builds, seen = {}, set()
    for data in paired:
        key = data["platform"], data["reference"]
        pair = data["binary"], data["referenceBinary"]
        require(builds.setdefault(key, pair) == pair, "Paired runs used different executables")
        for case, sides in data["cases"].items():
            sample = json.dumps([case, data["platform"], data["reference"], sides], sort_keys=True)
            require(sample not in seen, f"Copied paired measurement: {case}")
            seen.add(sample)
    require(len(set(runs)) == len(runs), "Paired runs are not independent")


def load_evidence(paths, current):
    paired = [check_evidence(load(path), current) for path in paths]
    check_independence(paired)
    return paired


def drift(old, current):
    """How often medians rose over 10%, for Bykit and for the other tools. Context only."""
    ours = [
        {k: r.get("medianMs") for k, r in data["rows"].items() if k.startswith("cli | ")}
        for data in (old, current)
    ]
    result = {}
    for who, (before, after) in (
        ("bykit", ours),
        ("otherTools", (old.get("rivals", {}), current.get("rivals", {}))),
    ):
        for case, value in before.items():
            if value and after.get(case) is not None:
                row = result.setdefault(platform_of(case), {}).setdefault(
                    who, {"cases": 0, "over10Percent": 0}
                )
                row["cases"] += 1
                row["over10Percent"] += int(after[case] > value * 1.1)
    return result


def classify(cases, losses):
    per_case, needed = {}, {}
    for loss in losses:
        if loss["decision"] == "withinNoise":
            continue
        known = per_case.get(loss["case"])
        if known is None or SEVERITY.index(loss["decision"]) < SEVERITY.index(known):
            per_case[loss["case"]] = loss["decision"]
        if loss["decision"] in ("needsPaired", "unresolved"):
            needed.setdefault(loss["since"], set()).add(loss["case"])
    return {
        "cases": cases,
        "overLimit": len(per_case),
        "byCase": dict(Counter(per_case.values())),
        "byMeasurement": dict(
            Counter(r["decision"] for r in losses if r["decision"] != "withinNoise")
        ),
        "casesNeedingPaired": {tag: len(found) for tag, found in sorted(needed.items())},
    }


def compare(old, current, policy=None, *, paired=None, cross_day=True, release=True):
    """Never let an exception become the new baseline.

    `cross_day` is False when both sides were measured here, side by side. Then
    a time, CPU or memory excess blocks at once. Otherwise `paired` decides.
    """
    accepted = {}
    if policy is not None:
        require(
            policy["tag"] == current["tag"]
            and policy["previous"] == old["tag"]
            and policy["exceptions"],
            "Exceptions must name this exact release pair",
        )
        for entry in policy["exceptions"]:
            key = (entry["case"], entry["metric"])
            require(
                set(entry) == {"case", "metric", "maximum", "reason", "followUp"}
                and key not in accepted
                and number(entry["maximum"])
                and all(
                    isinstance(entry[k], str) and len(entry[k].strip()) >= 12
                    for k in ("reason", "followUp")
                ),
                f"Duplicate or unsubstantiated exception: {key}",
            )
            accepted[key] = entry
    losses, due = [], []
    prior = {
        (item["case"], item["metric"]): item["target"]
        for item in old.get("nextRelease", [])
    }
    # Preserve the pre-noise reference. A succession of small increases must
    # eventually trip the same limit as a single larger regression.
    kept = [r for r in old.get("losses", []) if r["decision"] in ("withinNoise", "notReproduced")]
    anchors = {(r["case"], r["metric"]): r["before"] for r in kept}
    # The release whose measurement set each of those values. Paired runs use it.
    origins = {
        (r["case"], r["metric"]): r.get("since", old.get("previous", old["tag"]))
        for r in [*kept, *old.get("nextRelease", [])]
    }
    if "ai" in old:
        for field in ("fixture", "common", "prompts", "effort", "rounds"):
            require(
                old["ai"][field] == current["ai"][field],
                f"AI contract changed: {field}",
            )
    for case, metrics in sorted(old["rows"].items()):
        row = current["rows"].get(case, {})
        for metric, original in metrics.items():
            key = (case, metric)
            before = prior.get(key, anchors.get(key, original))
            since = origins.get(key, old["tag"])
            value = row.get(metric)
            require(number(before), f"Invalid baseline: {key}")
            if value is not None:
                require(number(value), f"Invalid result: {key}")
                if value >= before if metric in HIGHER_BETTER else value <= before:
                    continue
            decision = "blocked"
            runs = []
            if value is None:
                decision = "missing"
            elif cross_day and pairable(case, metric):
                if key not in prior and noise(case, metric, before, value):
                    decision = "withinNoise"
                else:
                    verdict, runs = judge(paired, case, metric, since)
                    if verdict is None:
                        decision = "unresolved" if release else "needsPaired"
                    elif verdict == "notReproduced":
                        decision = verdict
                    else:
                        decision = "overdue" if key in prior else verdict
            elif key in prior:
                decision = "overdue"
            elif metric not in HARD and noise(case, metric, before, value):
                decision = "withinNoise"
            allowed = DEFER_AGAIN.get(current["tag"], ())
            again = allowed is None or key in allowed
            if (
                decision in BLOCKING
                and decision != "missing"
                and (key not in prior or again)
                and metric not in HARD
                and key in accepted
                and value <= accepted[key]["maximum"]
            ):
                decision = "accepted"
                due.append({**accepted.pop(key), "target": before, "since": since})
            losses.append(
                {
                    "case": case,
                    "metric": metric,
                    "before": before,
                    "after": value,
                    "since": since,
                    "decision": decision,
                    **({"paired": runs} if runs else {}),
                }
            )
    require(
        not accepted, f"Unused, expired or over-limit exceptions: {list(accepted)[:3]}"
    )
    blockers = [r for r in losses if r["decision"] in BLOCKING]
    return {
        **current,
        "classification": classify(len(old["rows"]), losses),
        "rivalDrift": drift(old, current),
        "previous": old["tag"],
        "losses": losses,
        "nextRelease": due,
        "blocked": len(blockers),
        "passed": not blockers,
    }


def previous_asset(path, tag):
    require(path is not None, "Supply the last published --previous benchmark JSON")
    old = load(path)
    require(
        old["tag"] == tag
        and old["passed"] is True
        and old["rows"]
        and old["schema"] == 1
        and "nextRelease" in old,
        "Invalid previous release asset",
    )
    return old


def combine(samples):
    require(
        len(samples) == 3 and all(s.keys() == samples[0].keys() for s in samples),
        "Preview workloads changed between runs",
    )
    result = {}
    for key, metrics in samples[0].items():
        row = {}
        for metric in metrics:
            values = [s[key][metric] for s in samples]
            if metric in HIGHER_BETTER:
                row[metric] = min(values)
            else:
                row[metric] = statistics.median(values)
        add(result, key, **row)
    return result


def measure_preview(binaries, tags):
    samples = [[], []]
    with TemporaryDirectory() as tmp:
        for order in ((0, 1), (1, 0), (0, 1)):
            for idx in order:
                path = Path(tmp) / "perf.json"
                path.unlink(missing_ok=True)
                subprocess.run(
                    [
                        sys.executable,
                        str(ROOT / "bench/perf_suite.py"),
                        "--fixtures-only",
                        "--bykit",
                        str(binaries[idx].resolve(strict=True)),
                        "--runs",
                        "9",
                        "--warmup",
                        "2",
                        "--json",
                        str(path),
                    ],
                    check=True,
                    timeout=900,
                )
                samples[idx].append(perf_rows(load(path), tags[idx]))
    old, new = ({"tag": tag, "rows": combine(runs)} for tag, runs in zip(tags, samples))
    new["samples"] = {"previous": samples[0], "current": samples[1]}
    new["previousBinary"] = hashlib.sha256(binaries[0].read_bytes()).hexdigest()
    new["binary"] = hashlib.sha256(binaries[1].read_bytes()).hexdigest()
    return old, new


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--tag", required=True)
    p.add_argument("--previous-tag", required=True)
    p.add_argument("--previous", type=Path, help="Previous benchmark asset")
    p.add_argument(
        "--preflight",
        action="store_true",
        help="Diagnostic only, before live AI trials",
    )
    p.add_argument(
        "--preview-binaries", nargs=2, type=Path, metavar=("PREVIOUS", "CURRENT")
    )
    p.add_argument(
        "--paired-binaries",
        nargs=2,
        type=Path,
        metavar=("PREVIOUS", "CURRENT"),
        help="Repeat fixtures on both binaries on this host, with --preflight only",
    )
    p.add_argument(
        "--paired",
        nargs="+",
        type=Path,
        help="Evidence from paired_run.py. Default: bench/results/paired/TAG/*.json",
    )
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args()
    tag, prev = args.tag, args.previous_tag
    quick_release = QUICK.get(tag, {}).get("previous") == prev and not args.preflight
    here, there = TAG.fullmatch(tag), TAG.fullmatch(prev)
    require(here and there, "Invalid release tag")
    if there[4]:
        require(
            here[4]
            and here.groups()[:3] == there.groups()[:3]
            and int(here[4]) > int(there[4]),
            "Compare only newer previews in the same series",
        )
    else:
        require(
            tuple(map(int, here.groups()[:3])) > tuple(map(int, there.groups()[:3])),
            "Expected a release newer than the last stable tag",
        )
    require(
        bool(here[4]) == bool(args.preview_binaries),
        "Only previews use paired fixture reports",
    )
    if args.paired_binaries:
        require(
            args.preflight and not here[4] and not args.previous,
            "Same-host diagnosis requires --preflight and stable version numbers only",
        )
        old, current = measure_preview(args.paired_binaries, (prev, tag))
        current["referenceRows"] = old["rows"]
        current["scope"] = "Same-host fixtures only"
    elif args.preview_binaries:
        require(not args.preflight, "Preflight is for stable candidates only")
        if there[4]:
            prior = previous_asset(args.previous, prev)
            require(
                prior["binary"]
                == hashlib.sha256(args.preview_binaries[0].read_bytes()).hexdigest(),
                "Previous preview executable does not match the recorded binary",
            )
        old, current = measure_preview(args.preview_binaries, (prev, tag))
        if there[4]:
            require(
                set(prior["rows"]) <= set(old["rows"]),
                "Missing previous preview fixtures",
            )
            old["nextRelease"] = prior["nextRelease"]
    else:
        old = bootstrap() if prev == BOOTSTRAP else restore_full_reference(
            previous_asset(args.previous, prev)
        )
        require("ai" in old and len(old["rows"]) >= 308, "Incomplete stable baseline")
        if args.preflight or quick_release:
            current = machine(tag, lambda path: load(ROOT / path))
        else:
            current = stable(
                tag,
                lambda path: load(ROOT / path),
                load(ROOT / f"bench/results/ai/{tag[1:]}.json"),
            )
    cross_day = not (args.preview_binaries or args.paired_binaries)
    paired, files = [], []
    if cross_day:
        files = args.paired or sorted((ROOT / f"bench/results/paired/{tag}").glob("*.json"))
        paired = load_evidence(files, current)
        for data in paired:
            # The measured candidate must have these runtime sources.
            subprocess.run(
                ["git", "diff", "--exit-code", "--quiet", data["source"], "HEAD", "--",
                 *RUNTIME_SOURCES],
                cwd=ROOT, check=True,
            )
    else:
        require(not args.paired, "These reports are already measured side by side")
    policy = ROOT / f"bench/exceptions/{tag}.json"
    if args.preflight:
        print(
            "Diagnostic only. Live AI trials and exceptions excluded. Not a release asset."
        )
        report = preflight(old, current, paired, cross_day=cross_day)
    elif quick_release:
        source = QUICK[tag]["source"]
        subprocess.run(
            ["git", "diff", "--exit-code", "--quiet", source, "HEAD", "--",
             "src", "Cargo.toml", "Cargo.lock", "build.rs", ".cargo"],
            cwd=ROOT, check=True,
        )
        quick = load(ROOT / f"bench/results/ai/{tag[1:]}.quick.json")
        check_quick(quick, old["ai"], tag, current["windowsBinary"])
        report = compare(machine_only(old), current, load(policy), paired=paired)
        report.update(
            quickAI=quick, quickSource=source, fullAiComparison=False,
            preflightPassed=not report["nextRelease"] and report["passed"],
            exceptionReason=f"See bench/release-guard.md for {tag}",
        )
    else:
        report = compare(
            old, current, load(policy) if policy.is_file() else None,
            paired=paired, cross_day=cross_day,
        )
    report["pairedEvidence"] = [
        {"file": path.name,
         **{k: data[k] for k in ("platform", "reference", "run", "binary", "referenceBinary", "source")}}
        for path, data in zip(files, paired)
    ]
    if "ai" in old:
        report["aiReference"] = old["ai"]["version"]
    report.update(
        schema=0 if args.preflight else 1,
        source=subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
    )
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(
        json.dumps(report, indent=2, sort_keys=True, allow_nan=False) + "\n",
        encoding="utf8",
        newline="\n",
    )
    print(
        f"{prev} vs {tag}: {len(report['rows'])} cases, {report['blocked']} blocked, "
        f"{len(report['nextRelease'])} due next release"
    )
    for r in report["losses"]:
        if r["decision"] != "withinNoise":
            since = "" if r["since"] == prev else f" (value from {r['since']})"
            print(
                f"{r['decision']}: {r['case']} | {r['metric']} {r['before']} vs {r['after']}{since}"
            )
    found = report["classification"]
    print(
        f"Over a limit: {found['overLimit']} of {found['cases']} cases. "
        f"By case: {found['byCase']}. By measurement: {found['byMeasurement']}."
    )
    for reference, count in found["casesNeedingPaired"].items():
        print(f"Paired runs against {reference} still needed for {count} cases.")
    for platform, sides in sorted(report["rivalDrift"].items()):
        shares = ", ".join(
            f"{who} {row['over10Percent']} of {row['cases']}" for who, row in sorted(sides.items())
        )
        print(f"Context only, {platform} medians over 10% slower than the reference report: {shares}")
    for item in report["nextRelease"]:
        print(
            f"Due next release: {item['case']} | {item['metric']} <= {item['target']} | {item['followUp']}"
        )
    return 0 if report["preflightPassed" if args.preflight else "passed"] else 1


if __name__ == "__main__":
    # Windows pipes default to a regional code page. Benchmark task names
    # contain Unicode, including when the human-readable report is redirected.
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    try:
        sys.exit(main())
    except (KeyError, ValueError, OSError, subprocess.CalledProcessError) as e:
        sys.exit(f"Invalid benchmark evidence: {e}")
