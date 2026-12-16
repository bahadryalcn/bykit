"""Validate and tabulate natural-choice sessions. Never launch paid model calls."""
import argparse
from collections import Counter
import json
from pathlib import Path

from repeat_report import FIELDS, MODELS, NAMES, TASKS, answers, score

ROOT = Path(__file__).parent / "results/agent-trials"
CANDIDATE = ROOT / "2026-12-15-candidate"
ARMS = ("Uninstalled", "Installed", "RTK", "Short", "SQL guide")


def load(path):
    return json.loads((path / "runs.json").read_text(encoding="utf8"))


def validate(row, model, prompt, expected):
    requested = row["requested"]
    options = {o["id"]: o["value"] for o in requested["options"]}
    effort = {"s": "reasoningEffort", "o": "effort", "n": "thought_level"}[model]
    if (row["executed"] != MODELS[model] or options.get(effort) != "medium"
            or requested["model"] != MODELS[model].removesuffix("-medium")):
        raise ValueError("Wrong model or effort")
    if row["prompt"] != prompt:
        raise ValueError("Unmatched prompt")
    usage, calls = row["usage"], row["nativeRows"]
    if usage["usageStatus"] != "complete" or usage.get("hasSubagents") or not calls or any(
        len(call) != 4 or any(type(x) is not int or x < 0 for x in call)
        or call[1] + call[2] > call[0] for call in calls
    ) or list(map(sum, zip(*calls))) != [usage[f] for f in FIELDS]:
        raise ValueError("Unverified native usage")
    total = usage["inputTokens"] + usage["outputTokens"]
    net = total - usage["cachedInputTokens"]
    if (total, net) != (row["providerTokens"], row["netTokens"]):
        raise ValueError("Inconsistent token totals")
    correct, strict = score(row["output"], expected)
    if (correct, strict) != (row["correct"], row["strictJson"]):
        raise ValueError("Inconsistent answer score")
    return correct and strict


def summarize(installation, rtk, candidate):
    if not installation["files"] == rtk["files"] == candidate["files"]:
        raise ValueError("Different fixtures")
    if installation["binarySha256"] != candidate["costs"]["installed"]["sha256"]:
        raise ValueError("Different installed binary")
    expected = answers()
    results = []
    for task in TASKS:
        prompt = installation["runs"]["lab3o" + task + "a"]["prompt"]
        for model in NAMES:
            key = model + task
            for arm, archive, prefix in zip(
                ARMS, (installation, installation, rtk, candidate, candidate),
                (f"lab3{key}a", f"lab3{key}b", f"lab4{key}r", f"lab5{key}c", f"lab6{key}d"),
                strict=True,
            ):
                attempts = []
                for name, row in archive["runs"].items():
                    if name == prefix or name.startswith(prefix + "-"):
                        # Two old Neon controls loaded a stale instruction file.
                        if name in ("lab3n1b", "lab3n2b"):
                            continue
                        if archive is candidate:
                            guide = "For SQLite prefer" if arm == "SQL guide" else "Read known paths directly"
                            marker = "shortGuideFile" if model == "n" else guide
                            if not row["context"].get(marker):
                                raise ValueError(f"Missing startup marker in {name}")
                            if len(row["statuses"]) != len(row["events"]):
                                raise ValueError(f"Incomplete tool history in {name}")
                        valid = validate(row, model, prompt, expected[task])
                        attempts.append((name, row, valid))
                if not attempts:
                    raise ValueError(f"Missing session {prefix}")
                attempts.sort(key=lambda a: (len(a[0]), a[0]))
                success = next((r for _, r, ok in attempts if ok), None)
                results.append(dict(
                    model=NAMES[model], task=TASKS[task], arm=arm, attempts=len(attempts),
                    firstCorrect=attempts[0][2], attemptTokens=sum(r["providerTokens"] for _, r, _ in attempts),
                    success=success,
                ))
    return results


def render(results):
    lines = ["# Model sessions with free tool choice", "",
             "Each row uses the first correct JSON answer. All attempts count toward attempt tokens, "
             "including refusals. A dash indicates no qualifying answer. First refers to the first "
             "session attempt, not the first tool call. Net excludes cache reads once.", "",
             "| Model | Task | Setup | First correct | Attempts | Attempt tokens | Total | Net | First input | Model calls | Seconds | Tool events |",
             "|---|---|---|---|---:|---:|---:|---:|---:|---:|---:|---|"]
    for result in results:
        row = result["success"]
        metrics = ["–"] * 6
        if row:
            statuses = row.get("statuses", ["ok"] * len(row["events"]))
            events = Counter(name if status == "ok" else f"{name} ({status})"
                             for name, status in zip(row["events"], statuses))
            tools = ", ".join(f"{n}× {name}" for name, n in events.items())
            metrics = [row["providerTokens"], row["netTokens"], row["nativeRows"][0][0],
                       len(row["nativeRows"]), row["seconds"], tools]
        values = [result["model"], result["task"], result["arm"],
                  "yes" if result["firstCorrect"] else "no", result["attempts"],
                  result["attemptTokens"], *metrics]
        lines.append("| " + " | ".join(map(str, values)) + " |")
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    rows = summarize(load(ROOT / "2026-12-15-install"), load(ROOT / "2026-12-15-rtk"), load(CANDIDATE))
    path = CANDIDATE / "sessions.md"
    table = render(rows)
    if args.check:
        if path.read_text(encoding="utf8") != table:
            raise SystemExit("Stale agent session report")
    else:
        path.write_text(table, encoding="utf8")
    print(f"{sum(r['attempts'] for r in rows)} attempts across {len(rows)} conditions")


if __name__ == "__main__":
    main()
