"""Fixed single-prompt benchmark. Local-only, never starts models or edits installed settings."""
import argparse
import hashlib
import json
import math
from pathlib import Path
from tempfile import TemporaryDirectory

from agent_trial import ROOT, fixture, hashes
from repeat_report import FIELDS, answers

PLAN = Path(__file__).with_name("choice-v1.json")
LAB = ROOT / "target/agent-choice/fixture"
ARCHIVE = PLAN.parent / "results/agent-trials/2026-12-15-choice"
FILES = {"ledger.db", "settings.json", "settle.ts"}


def scenario():
    data = PLAN.read_text(encoding="utf8")
    plan = json.loads(data)
    if plan["attemptsPerCondition"] != 1:
        raise ValueError("This scenario permits one attempt per condition")
    return plan, hashlib.sha256(data.encode()).hexdigest()


def prepare():
    plan, digest = scenario()
    manifest = LAB.parent / "manifest.json"
    if LAB.resolve() != LAB.absolute() or manifest.is_symlink():
        raise ValueError("Fixture must be local")
    if not LAB.exists():
        fixture(LAB)
    if (not LAB.is_dir() or {p.name for p in LAB.iterdir()} != FILES
            or any(p.is_symlink() or not p.is_file() for p in LAB.iterdir())):
        raise ValueError("Unexpected fixture contents")
    data = {"scenario": plan["id"], "planSha256": digest, "files": hashes(LAB)}
    if manifest.exists():
        if data != json.loads(manifest.read_text(encoding="utf8")):
            raise ValueError("Changed fixture or prompt. Use a new version.")
    else:
        with TemporaryDirectory() as tmp:
            reference = Path(tmp) / "reference"
            fixture(reference)
            if data["files"] != hashes(reference):
                raise ValueError("Existing data differs from the synthetic fixture")
        manifest.write_text(json.dumps(data, indent=2), encoding="utf8")
    print(digest, len(plan["models"]) * len(plan["prompts"]) * len(plan["arms"]), "sessions planned")


def parse_answer(text):
    def unique(pairs):
        if len(dict(pairs)) != len(pairs):
            raise ValueError("Duplicate answer key")
        return dict(pairs)

    try:
        value = json.loads(text, object_pairs_hook=unique)
    except (TypeError, ValueError):
        return None
    return value if isinstance(value, dict) else None


def exact_answer(text, expected):
    value = parse_answer(text)
    return value == expected and all(type(value[k]) is type(v) for k, v in expected.items())


def validate(record, model, prompt, expected, arm, effort):
    requested = record["requested"]
    options = {o["id"]: o["value"] for o in requested["options"]}
    allowed = {model["model"]}
    if model["provider"] == "antigravity":
        allowed.add(f"{model['model']}-{effort}")
    if (requested["instanceId"] != model["provider"] or requested["model"] != model["model"]
            or record["executed"] not in allowed or options.get(model["effortOption"]) != effort
            or record["prompt"] != prompt):
        raise ValueError("Model, effort or task changed")
    native = record["nativeRows"]
    usage = record["usage"]
    if (usage["usageStatus"] != "complete" or usage.get("hasSubagents") or not native
            or any(len(call) != 4 or any(type(v) is not int or v < 0 for v in call)
                   or call[1] + call[2] > call[0] for call in native)
            or list(map(sum, zip(*native))) != [usage[k] for k in FIELDS]):
        raise ValueError("Native usage mismatch")
    total = usage["inputTokens"] + usage["outputTokens"]
    net = total - usage["cachedInputTokens"]
    if (total, net) != (record["providerTokens"], record["netTokens"]):
        raise ValueError("Token accounting mismatch")
    if (record["correct"] is not exact_answer(record["output"], expected)
            or record["strictJson"] is not (parse_answer(record["output"]) is not None)):
        raise ValueError("Incorrect answer score")
    events = record["events"]
    if (len(events) != len(record["statuses"]) or type(record["discovery"]) is not int
            or record["discovery"] < sum(s in ("ToolSearch", "Read tool schema") for s in events)
            or not math.isfinite(record["seconds"]) or record["seconds"] <= 0):
        raise ValueError("Missing event data")
    context = record["context"]
    markers = (["shortGuideFile", "mdFile", "mcpFile"] if model["provider"] == "antigravity"
               else ["Use loaded tools or CLI without discovery", "bykit_batch", "bykit run"])
    if (record["guide"] is not (arm == "b") or any(context.get(k) is not record["guide"] for k in markers)
            or (arm == "a" and any("bykit" in s.lower() for s in events))):
        raise ValueError("Unexpected installation state")


def report(data):
    plan, digest = scenario()
    if digest != data["planSha256"] or plan["id"] != data["scenario"]:
        raise ValueError("Scenario differs from archive")
    if (data["files"] != data["filesAfter"] or set(data["files"]) != FILES
            or any(len(h) != 64 or any(c not in "0123456789abcdef" for c in h)
                   for h in data["files"].values())):
        raise ValueError("Fixture changed between runs")
    expected = answers()
    runs = data["runs"]
    reuse = "baseline" in data
    if reuse:
        # Resolve only the pinned archive. Never follow a path from a report.
        if data["baseline"] != ARCHIVE.name or any(not key.endswith("b") for key in runs):
            raise ValueError("Invalid baseline or unexpected attempts")
        original = json.loads((ARCHIVE / "runs.json").read_text(encoding="utf8"))
        if (original["planSha256"] != digest or original["files"] != data["files"]
                or original["filesAfter"] != data["files"]):
            raise ValueError("Baseline and candidate fixtures or plans differ")
        runs = {**{k: v for k, v in original["runs"].items() if k.endswith("a")}, **runs}
    if set(runs) != {m + t + a for m in plan["models"] for t in plan["prompts"] for a in plan["arms"]}:
        raise ValueError("Missing or unexpected attempts")
    lines = ["# Fixed tasks with free tool choice", "",
             "One attempt per cell. Totals include cache reads. Net subtracts cache reads once. "
             "Failures retain their full cost. Only compare correct pairs.", "",
             "| Task | Model | Setup | Correct | Total | Cache reads | Net | Model calls | Discovery | Seconds | Tool events |",
             "|---|---|---|---|---:|---:|---:|---:|---:|---:|---|"]
    if reuse:
        lines[2:2] = [
            "The six uninstalled sessions come from the [original trial](../"
            + ARCHIVE.name + "/sessions.md). Only the candidate sessions are new. "
            "Cache state and host context may differ between runs.", "",
        ]
    pairs = []
    for task, prompt in plan["prompts"].items():
        for code, model in plan["models"].items():
            for arm, label in plan["arms"].items():
                key = f"{code}{task}{arm}"
                run = runs[key]
                validate(run, model, prompt, expected[task], arm, plan["effort"])
                events = [e if s == "ok" else f"{e} ({s})" for e, s in zip(run["events"], run["statuses"])]
                row = ["Fees" if task == "1" else "Settlement", run["executed"], label,
                       "yes" if run["correct"] else "no", run["providerTokens"], run["usage"]["cachedInputTokens"],
                       run["netTokens"], len(run["nativeRows"]), run["discovery"], run["seconds"], ", ".join(events)]
                lines.append("| " + " | ".join(map(str, row)) + " |")
            a, b = (runs[f"{code}{task}{arm}"] for arm in ("a", "b"))
            if a["correct"] and b["correct"]:
                pairs.append((task, a, b))
    lines.extend(["", "## Candidate minus uninstalled", "",
                  "Positive values mean more tokens, calls or time. First cache is the difference "
                  "in cache reads on the first model request. Net includes cache writes.", "",
                  "| Task | Model | Total | Net | First cache | Model calls | Seconds |",
                  "|---|---|---:|---:|---:|---:|---:|"])
    for task, a, b in pairs:
        row = ["Fees" if task == "1" else "Settlement", b["executed"],
               f'{b["providerTokens"] - a["providerTokens"]:+d}', f'{b["netTokens"] - a["netTokens"]:+d}',
               f'{b["nativeRows"][0][1] - a["nativeRows"][0][1]:+d}',
               f'{len(b["nativeRows"]) - len(a["nativeRows"]):+d}', f'{b["seconds"] - a["seconds"]:+.3f}']
        lines.append("| " + " | ".join(row) + " |")
    if reuse:
        # Keep the previous candidate visible so a change in cache warmth
        # cannot be mistaken for a saving from the latest implementation.
        groups = {"Uninstalled": [], "Previous candidate": [], "New candidate": []}
        for task, prompt in plan["prompts"].items():
            for code, model in plan["models"].items():
                key = code + task
                previous = original["runs"][key + "b"]
                validate(previous, model, prompt, expected[task], "b", plan["effort"])
                groups["Uninstalled"].append(runs[key + "a"])
                groups["Previous candidate"].append(previous)
                groups["New candidate"].append(runs[key + "b"])
        lines.extend(["", "## All attempts across the three setups", "",
                      "Totals include failures. First cache counts only cache reads on each "
                      "session's first request. Provider tokenizers and cache state differ. "
                      "These sums cannot establish billing savings.", "",
                      "| Setup | Correct | Total | Net | First cache | Model calls | Summed seconds | Input | Output |",
                      "|---|---:|---:|---:|---:|---:|---:|---:|---:|"])
        for label, records in groups.items():
            row = [label, f'{sum(r["correct"] for r in records)}/{len(records)}',
                   sum(r["providerTokens"] for r in records), sum(r["netTokens"] for r in records),
                   sum(r["nativeRows"][0][1] for r in records), sum(len(r["nativeRows"]) for r in records),
                   f'{sum(r["seconds"] for r in records):.3f}',
                   sum(r["usage"]["inputTokens"] for r in records),
                   sum(r["usage"]["outputTokens"] for r in records)]
            lines.append("| " + " | ".join(map(str, row)) + " |")
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["prepare", "check", "report"])
    parser.add_argument("--archive", type=Path, default=ARCHIVE)
    args = parser.parse_args()
    if args.action == "prepare":
        prepare()
    else:
        text = report(json.loads((args.archive / "runs.json").read_text(encoding="utf8")))
        path = args.archive / "sessions.md"
        if args.action == "report":
            path.write_text(text, encoding="utf8")
        elif path.read_text(encoding="utf8") != text:
            raise SystemExit("Outdated session report")
        print("Session data checked")
