"""Long-session paired trials. A dry run is the default; only --live spends quota.

    python bench/ai_long.py --output DIR                     # plan and prompt count
    python bench/ai_long.py --output DIR --live ...          # paid, resumable
    python bench/ai_long.py --output DIR --report            # offline, from DIR
    python bench/ai_long.py --output DIR --report --save F   # counters only, for publishing

Six tasks on a generated sixteen-module project (long_fixture.py). Every
attempt stays in DIR, including failures and wrong answers. See
docs/ai-compare.md.
"""

import argparse
import datetime as dt
import hashlib
import json
import random
import shutil
import subprocess
import sys
from pathlib import Path
from types import SimpleNamespace

import ai_compare
import long_fixture as fixture
from ai_release_gate import fixture_hashes

DEFAULT_MODELS = ["gpt-6.1-terra", "gpt-6.3-astra"]
DEFAULT_ROUNDS = 10
ARMS = ("raw", "new")
# Assumed weights relative to one uncached input token. Not a price list.
CACHED_WEIGHT = 0.1
OUTPUT_WEIGHT = 4.0
METRICS = ("total", "uncachedPlusOutput", "weighted")
SEED = 20261221
RESAMPLES = 10000
MINIMUM_SAVING = 0.05
MINIMUM_PAIRS = 5
FAILURE_LIMIT = 3


class Suite:
    """What the ai_compare, ai_antigravity and ai_claude runners need from this suite."""

    PROMPTS = fixture.PROMPTS
    TIMEOUT = 1800
    # A sandboxed shell can run as another Windows identity than the file owner.
    ENV = {"GIT_CONFIG_COUNT": "1", "GIT_CONFIG_KEY_0": "safe.directory", "GIT_CONFIG_VALUE_0": "*"}
    prepare = staticmethod(fixture.build)

    def __init__(self):
        self.reason = ""

    def grade(self, task, answer, root, before):
        try:
            correct, changed, self.reason = fixture.grade(
                task, answer, root, before, fixture_hashes(root))
        except (OSError, ValueError, RuntimeError) as error:
            # The prompt is already paid for. Keep the trial and count it wrong.
            correct, changed, self.reason = False, [], f"grader error: {error}"[:300]
        return correct, changed

    def extra(self, events):
        done = [e["item"]["type"] for e in events if e["type"] == "item.completed"]
        # Newer Codex versions wrap each command and edit in a `tool_call` item as well.
        calls = done.count("tool_call") or sum(
            kind in ("command_execution", "file_change", "mcp_tool_call", "web_search") for kind in done)
        return {"suite": fixture.VERSION, "calls": calls, "gradeReason": self.reason}


def folder(model):
    return "".join(c if c.isalnum() or c in ".-" else "-" for c in model)


def slots(plan):
    """Every paid prompt in order. Pairs are adjacent and alternate which arm starts."""
    for number in range(1, plan["rounds"] + 1):
        for m, model in enumerate(plan["models"]):
            for t, task in enumerate(plan["tasks"]):
                order = ARMS if (number + m + t) % 2 else ARMS[::-1]
                for arm in order:
                    yield {"model": model, "round": number, "task": task, "arm": arm}


def attempts(directory, slot):
    """[(number, record or None)] for one slot. A missing record is a failed attempt."""
    base = directory / folder(slot["model"])
    stem = f"{slot['round']}-{slot['arm']}-{slot['task']}"
    found = []
    for marker in base.glob(stem + ".a*.started"):
        number = int(marker.name.split(".")[-2][1:])
        path = base / f"{stem}.a{number}.json"
        record = json.loads(path.read_text(encoding="utf8")) if path.is_file() else None
        found.append((number, record))
    return sorted(found, key=lambda item: item[0])


def completed(directory, slot):
    return next((record for _, record in attempts(directory, slot) if record), None)


def describe(plan, directory, limit=None):
    queue = list(slots(plan))
    done = sum(completed(directory, s) is not None for s in queue) if directory else 0
    lines = [
        f"Suite {fixture.VERSION}: {len(plan['tasks'])} tasks x {len(ARMS)} arms x "
        f"{len(plan['models'])} models x {plan['rounds']} rounds = {len(queue)} paid prompts",
        f"Completed: {done}. Remaining paid prompts: {len(queue) - done} "
        "(a failed attempt is repeated and costs another).",
        "Plan (round, model, task, arm order):",
    ]
    for first, second in zip(queue[::2], queue[1::2]):
        lines.append(f"  r{first['round']} {first['model']} {first['task']} "
                     f"{first['arm']},{second['arm']}")
    return "\n".join(lines[:limit])


def check_plan(directory, plan):
    path = directory / "plan.json"
    if path.is_file():
        old = json.loads(path.read_text(encoding="utf8"))
        if old != plan:
            changed = sorted(k for k in set(old) | set(plan) if old.get(k) != plan.get(k))
            raise ValueError(f"{path} was started with another {', '.join(changed)}. Use a new directory.")
    else:
        path.write_text(json.dumps(plan, indent=2) + "\n", encoding="utf8")


def trial(slot, plan, binary, codex, output):
    args = SimpleNamespace(
        task=slot["task"], model=slot["model"], effort=plan["effort"],
        binary=binary if slot["arm"] == "new" else None, output=output, codex=codex, live=True,
        installed=plan.get("installed", False),
    )
    if slot["model"].startswith("gemini-"):
        import ai_antigravity

        ai_antigravity.run(args, Suite())
    elif slot["model"].startswith("claude-"):
        import ai_claude

        ai_claude.run(args, Suite())
    else:
        ai_compare.run(args, Suite())


def live(directory, plan, binary, codex, runner=trial, *, through=None, only=None, arm=None):
    """Run the open slots. Never repeats a completed one, whatever its answer.

    `through`, `only` and `arm` stop after a round or keep to some models or one arm. The plan
    stays whole, so the report still shows the missing pairs.
    """
    directory.mkdir(parents=True, exist_ok=True)
    check_plan(directory, plan)
    failures = 0
    for slot in slots(plan):
        if completed(directory, slot) or (through and slot["round"] > through) or (
                only and slot["model"] not in only) or (arm and slot["arm"] != arm):
            continue
        base = directory / folder(slot["model"])
        base.mkdir(exist_ok=True)
        number = max((n for n, _ in attempts(directory, slot)), default=0) + 1
        stem = f"{slot['round']}-{slot['arm']}-{slot['task']}.a{number}"
        # Written before spending, so an interrupted attempt stays on record.
        (base / (stem + ".started")).write_text(
            dt.datetime.now(dt.timezone.utc).isoformat() + "\n", encoding="utf8")
        output = base / (stem + ".json")
        try:
            runner(slot, plan, binary, codex, output)
            if not output.is_file():
                raise RuntimeError("Trial produced no record")
            failures = 0
        except BaseException as error:
            (base / (stem + ".failed")).write_text(
                f"{type(error).__name__}: {error}"[:2000] + "\n", encoding="utf8")
            if not isinstance(error, (Exception, SystemExit)):
                raise
            failures += 1
            print(f"FAILED {stem}: {type(error).__name__}: {str(error)[:200]}")
            if failures >= FAILURE_LIMIT:
                raise RuntimeError(f"{failures} attempts failed in a row. Fix the cause, then resume.")


def values(record, cached_weight, output_weight):
    uncached, cached, output = record["uncachedInput"], record["cached_input_tokens"], record["output_tokens"]
    return {
        "total": record["total"],
        "uncachedPlusOutput": uncached + output,
        "weighted": uncached + cached_weight * cached + output_weight * output,
    }


def interval(strata, metric, seed=SEED, resamples=RESAMPLES):
    """95% interval of sum(new)/sum(raw)-1. Pairs are resampled within each task.

    None while a task has fewer than two pairs: resampling one pair always returns that pair."""
    if any(len(pairs) < 2 for pairs in strata):
        return None
    rng = random.Random(seed)
    columns = [[(raw[metric], new[metric]) for raw, new in pairs] for pairs in strata]
    changes = []
    for _ in range(resamples):
        raw_sum = new_sum = 0
        for pairs in columns:
            for raw, new in rng.choices(pairs, k=len(pairs)):
                raw_sum += raw
                new_sum += new
        changes.append(new_sum / raw_sum - 1)
    changes.sort()
    return [changes[int(0.025 * resamples)], changes[int(0.975 * resamples) - 1]]


def check_record(record, slot, plan, fixtures):
    name = "{model} round {round} {arm} {task}".format(**slot)
    expected_binary = plan["binary"] if slot["arm"] == "new" else None
    if (
        record["suite"] != plan["suite"]
        or record["task"] != slot["task"]
        or record["requestedModel"] != slot["model"]
        or record.get("reportedModel", slot["model"]) != slot["model"]
        or record["effort"] != plan["effort"]
        or record["binary"] != expected_binary
        or record["prompt"] != fixture.PROMPTS[slot["task"]]
        or not record["cleanContext"]
    ):
        raise ValueError(f"Record does not match the plan: {name}")
    if fixtures.setdefault(slot["task"], record["fixture"]) != record["fixture"]:
        raise ValueError(f"Mixed fixtures: {name}")
    if (
        record["total"] != record["input_tokens"] + record["output_tokens"]
        or not 0 <= record["cached_input_tokens"] <= record["input_tokens"]
        or record["uncachedInput"] != record["input_tokens"] - record["cached_input_tokens"]
    ):
        raise ValueError(f"Invalid token accounting: {name}")
    if slot["arm"] == "raw" and record["bykitCalls"]:
        raise ValueError(f"Control used Bykit: {name}")


def report(directory, cached_weight=CACHED_WEIGHT, output_weight=OUTPUT_WEIGHT, resamples=RESAMPLES):
    plan = json.loads((directory / "plan.json").read_text(encoding="utf8"))
    fixtures, records = {}, {}
    counts = {(m, arm): dict(attempts=0, failedAttempts=0, completed=0, correct=0, toolCalls=0,
                             failedCommands=0, bykitCalls=0, bykitPrompts=0, **{k: 0 for k in METRICS})
              for m in plan["models"] for arm in ARMS}
    for slot in slots(plan):
        count = counts[slot["model"], slot["arm"]]
        for _, record in attempts(directory, slot):
            count["attempts"] += 1
            count["failedAttempts"] += record is None
        record = completed(directory, slot)
        if not record:
            continue
        check_record(record, slot, plan, fixtures)
        records[slot["model"], slot["task"], slot["round"], slot["arm"]] = record
        count["completed"] += 1
        count["correct"] += bool(record["correct"])
        count["toolCalls"] += record.get("calls", record["toolCalls"])
        count["failedCommands"] += sum(c not in (None, 0) for c in ai_compare.command_results(record)[1] or [])
        count["bykitCalls"] += len(record["bykitCalls"])
        count["bykitPrompts"] += bool(record["bykitCalls"])
        for key, value in values(record, cached_weight, output_weight).items():
            count[key] += value

    models, reasons = {}, []
    if plan["tasks"] != list(fixture.TASKS):
        reasons.append("the plan does not cover all six tasks")
    for model in plan["models"]:
        strata, tasks, missing = [], {}, []
        for task in plan["tasks"]:
            pairs = []
            for number in range(1, plan["rounds"] + 1):
                arms = [records.get((model, task, number, arm)) for arm in ARMS]
                if all(arms):
                    pairs.append(tuple(
                        dict(values(r, cached_weight, output_weight), toolCalls=r.get("calls", r["toolCalls"]),
                             correct=int(r["correct"])) for r in arms))
                else:
                    missing.append(f"r{number} {task}")
            strata.append(pairs)
            tasks[task] = {
                "pairs": len(pairs),
                # new minus raw for each pair, in round order.
                "differences": {k: [new[k] - raw[k] for raw, new in pairs]
                                for k in (*METRICS, "toolCalls", "correct")},
                "change": {k: sum(n[k] for _, n in pairs) / sum(r[k] for r, _ in pairs) - 1
                           for k in METRICS} if pairs else None,
            }
        every = [pair for pairs in strata for pair in pairs]
        change = {k: sum(n[k] for _, n in every) / sum(r[k] for r, _ in every) - 1
                  for k in METRICS} if every else None
        bounds = {k: interval(strata, k, resamples=resamples) for k in METRICS}
        arms = {arm: counts[model, arm] for arm in ARMS}
        for count in arms.values():
            count["correctRate"] = count["correct"] / count["attempts"] if count["attempts"] else 0
        why = []
        if missing:
            why.append(f"{len(missing)} pairs missing")
        if min(len(pairs) for pairs in strata) < MINIMUM_PAIRS:
            why.append(f"fewer than {MINIMUM_PAIRS} pairs per task")
        if not change or change["total"] > -MINIMUM_SAVING:
            why.append("aggregate total-token saving below 5%"
                       + (f" (change {change['total']:+.1%})" if change else ""))
        if not bounds["total"]:
            why.append("no 95% interval with fewer than 2 pairs per task")
        elif bounds["total"][0] <= 0 <= bounds["total"][1]:
            why.append("95% interval includes zero")
        if arms["new"]["correctRate"] < arms["raw"]["correctRate"]:
            why.append("correctness is lower with Bykit (failed attempts count as incorrect)")
        # Without calls the difference is only the spread between runs: a Haiku round
        # without one Bykit call was 10% below its control.
        if 2 * arms["new"]["bykitPrompts"] < arms["new"]["completed"] or not arms["new"]["bykitCalls"]:
            why.append(f"Bykit was called in {arms['new']['bykitPrompts']} of {arms['new']['completed']} prompts")
        reasons += [f"{model}: {text}" for text in why]
        models[model] = {"arms": arms, "tasks": tasks, "change": change, "interval95": bounds,
                         "missingPairs": missing}
    return {
        "suite": plan["suite"],
        "plan": plan,
        "assumption": {
            "cachedInputWeight": cached_weight, "outputWeight": output_weight,
            "note": "weighted = uncached input + weights x other tokens; an assumption, not a price",
        },
        "bootstrap": {"seed": SEED, "resamples": resamples, "strata": "task", "unit": "pair"},
        "models": models,
        "claim": {"allowed": not reasons, "reasons": reasons},
    }


def summary(result):
    lines = [f"Suite {result['suite']}. Weighted = assumption "
             f"(cached {result['assumption']['cachedInputWeight']}, output {result['assumption']['outputWeight']}), not a price."]
    for model, data in result["models"].items():
        lines.append(f"\n{model}")
        lines.append("  arm   prompts  correct  failed  tool calls        total  uncached+out     weighted")
        for arm, c in data["arms"].items():
            lines.append(f"  {arm:<5} {c['attempts']:>7} {c['correct']:>8} {c['failedAttempts']:>7} "
                         f"{c['toolCalls']:>11} {c['total']:>12,} {c['uncachedPlusOutput']:>13,} {c['weighted']:>12,.0f}")
        if data["change"]:
            for key in METRICS:
                bounds = data["interval95"][key]
                spread = f"95% {bounds[0]:+.1%} to {bounds[1]:+.1%}" if bounds else "no interval: fewer than 2 pairs per task"
                lines.append(f"  change {key}: {data['change'][key]:+.1%} ({spread})")
            new = data["arms"]["new"]
            lines.append(f"  Bykit was called in {new['bykitPrompts']} of {new['completed']} prompts of its arm")
        for task, row in data["tasks"].items():
            if row["pairs"]:
                mean = sum(row["differences"]["total"]) / row["pairs"]
                lines.append(f"  {task:<11} {row['pairs']} pairs, mean total difference {mean:+,.0f} "
                             f"({row['change']['total']:+.1%})")
    claim = result["claim"]
    lines.append("\nClaim allowed." if claim["allowed"] else "\nNo claim: " + "; ".join(claim["reasons"]))
    return "\n".join(lines)


PUBLIC_COLUMNS = ("uncached", "cached", "output", "wallMs", "turns", "tools", "bykit", "correct", "failedCommands")


def public_record(directory, version):
    """Counters of a finished plan: no prompts, answers, commands or paths."""
    plan = json.loads((directory / "plan.json").read_text(encoding="utf8"))
    report(directory, resamples=1)  # rejects altered or mixed records
    cases, failed, clients = {}, 0, set()
    for slot in slots(plan):
        record = completed(directory, slot)
        if not record:
            raise ValueError("The plan is not finished: {model} round {round} {arm} {task}".format(**slot))
        failed += sum(r is None for _, r in attempts(directory, slot))
        clients.add(record.get("claudeVersion"))
        row = [record["uncachedInput"], record["cached_input_tokens"], record["output_tokens"],
               round(1000 * record["seconds"]), record["responses"], record.get("calls", record["toolCalls"]),
               len(record["bykitCalls"]), int(record["correct"]),
               sum(c not in (None, 0) for c in ai_compare.command_results(record)[1] or [])]
        cases.setdefault(slot["model"], {}).setdefault(slot["task"], {}).setdefault(slot["arm"], []).append(row)
    return {
        "version": version, "suite": plan["suite"], "rounds": plan["rounds"], "effort": plan["effort"],
        "installed": plan.get("installed", False), "binary": plan["binary"],
        "clients": sorted(c for c in clients if c), "failedAttempts": failed,
        "columns": list(PUBLIC_COLUMNS), "cases": cases,
    }


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--output", type=Path, required=True, help="Private trial directory")
    mode = p.add_mutually_exclusive_group()
    mode.add_argument("--live", action="store_true", help="Spend model quota")
    mode.add_argument("--report", action="store_true", help="Summarize recorded trials")
    p.add_argument("--model", action="append", help=f"Repeatable. Dry-run default: {DEFAULT_MODELS}")
    p.add_argument("--rounds", type=int, help=f"Dry-run default: {DEFAULT_ROUNDS}")
    p.add_argument("--through-round", type=int, metavar="N", help="Stop after round N of the plan, as a pilot")
    p.add_argument("--only-model", action="append", help="Run only this model of the plan now (repeatable)")
    p.add_argument("--only-arm", choices=ARMS, help="Run one arm now, to check a change before paying for pairs")
    p.add_argument("--task", action="append", choices=fixture.TASKS, help="Pilot subset. Default: all six")
    p.add_argument("--effort", choices=("low", "medium"), default="low")
    p.add_argument("--installed", action="store_true",
                   help="Bykit as `bykit setup --global` writes it: CLAUDE.md and hooks for claude-*, "
                        "the AGENTS.md text for gpt-*")
    p.add_argument("--binary", type=Path, help="Bykit executable for the enabled arm")
    p.add_argument("--codex", type=Path, help="Native codex executable for gpt-* models")
    p.add_argument("--save", type=Path, metavar="FILE",
                   help="With --report: write the counters of a finished plan, without prompts or paths")
    p.add_argument("--cached-weight", type=float, default=CACHED_WEIGHT)
    p.add_argument("--output-weight", type=float, default=OUTPUT_WEIGHT)
    args = p.parse_args(argv)
    if args.save and not args.report:
        p.error("--save needs --report")
    if args.report:
        result = report(args.output, args.cached_weight, args.output_weight)
        (args.output / "summary.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf8")
        print(summary(result))
        if args.save:
            binary = next(args.output.glob("bykit*")).resolve()
            version = subprocess.check_output([binary, "--version"], text=True).split()[1]
            args.save.write_text(json.dumps(public_record(args.output, version), sort_keys=True,
                                            separators=(",", ":")) + "\n", encoding="utf8", newline="\n")
        return 0
    if args.rounds is not None and args.rounds < 1:
        p.error("--rounds must be positive")
    if args.live and not (args.model and args.rounds and args.binary):
        p.error("--live needs explicit --model, --rounds and --binary")
    plan = {
        "suite": fixture.VERSION,
        "models": list(dict.fromkeys(args.model or DEFAULT_MODELS)),
        "rounds": args.rounds or DEFAULT_ROUNDS,
        "tasks": [t for t in fixture.TASKS if not args.task or t in args.task],
        "effort": args.effort,
    }
    if args.installed:
        if not all(m.startswith(("claude-", "gpt-")) for m in plan["models"]):
            p.error("--installed needs claude-* or gpt-* models")
        plan["installed"] = True
    if set(args.only_model or ()) - set(plan["models"]):
        p.error("--only-model must name a model of the plan")
    if not args.live:
        print("Dry run. No model was called. Add --live to spend quota.")
        print(describe(plan, args.output))
        return 0
    for model in plan["models"]:
        if model.startswith("gemini-"):
            if args.effort != "low" or not shutil.which("agy.exe"):
                p.error("Gemini models need --effort low and agy.exe on PATH")
        elif model.startswith("claude-"):
            if not shutil.which("claude"):
                p.error("Claude models need the claude executable on PATH")
        elif not (args.codex and args.codex.is_file()):
            p.error("Supply --codex PATH to the native codex executable")
    args.output.mkdir(parents=True, exist_ok=True)
    source = args.binary.resolve(strict=True)
    # Every trial uses one private copy, even if the source is rebuilt later.
    binary = args.output / ("bykit.exe" if source.suffix == ".exe" else "bykit")
    if not binary.exists():
        shutil.copy2(source, binary)
    digest = hashlib.sha256(binary.read_bytes()).hexdigest()
    if digest != hashlib.sha256(source.read_bytes()).hexdigest():
        p.error("--binary differs from the one this directory started with")
    plan["binary"] = digest
    print(describe(plan, args.output, 2))
    live(args.output, plan, binary.resolve(), args.codex,
         through=args.through_round, only=args.only_model, arm=args.only_arm)
    print(summary(report(args.output, args.cached_weight, args.output_weight)))
    return 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
