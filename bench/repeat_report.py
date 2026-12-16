"""Score a frozen two-arm trial. No agent sessions or commands are replayed."""
from collections import Counter
from datetime import datetime
import json
from pathlib import Path
import re
import sqlite3
from statistics import mean, median
import tempfile

import agent_trial
from prepare_repeat import MODELS, plan


ARCHIVE = Path(__file__).parent / "results/agent-trials/2026-12-15-repeat"
NAMES = {"s": "Sol 6.2", "o": "Opus 5.5", "n": "Neon 4"}
TASKS = {"1": "Settings", "2": "Settlement"}
FIELDS = ("inputTokens", "cachedInputTokens", "cacheCreationTokens", "outputTokens")


def answers():
    """Independent reference computation, using integer arithmetic and no agent inputs."""
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp) / "fixture"
        agent_trial.fixture(folder)
        config = json.loads((folder / "settings.json").read_text())
        tr = config["production"]["regions"]["TR"]
        by_store = Counter()
        sales = Counter()
        db = sqlite3.connect((folder / "ledger.db").as_uri() + "?mode=ro", uri=True)
        try:
            for _, store, region, date, state, gross, refunded, sandbox in db.execute("SELECT * FROM sales"):
                if region != "TR" or not "2026-02-01" <= date < "2026-03-01":
                    continue
                net = gross - refunded
                if sandbox or state != "captured" or net < tr["minimum"]:
                    continue
                sales[store] += 1
                by_store[store] += net - net * tr["feeBps"] // 10000 - tr["fixed"]
        finally:
            db.close()
    best = min(by_store, key=lambda name: (-by_store[name], name))
    return {
        "1": {key: tr[key] for key in ("feeBps", "fixed")},
        "2": dict(store=best, count=sales[best], payout=by_store[best], allStores=sum(by_store.values())),
    }


def score(text, expected):
    """Allow one answer object in prose. Conflicting objects cannot earn credit."""
    try:
        return json.loads(text) == expected, True
    except ValueError:
        objects = []
        for candidate in re.findall(r"\{[^{}]*\}", text):
            try:
                objects.append(json.loads(candidate))
            except ValueError:
                continue
        return objects == [expected], False


def issue(command):
    """Classify observed CLI outcomes using recorded argv and stderr, without inferring intent."""
    args = command["argv"]
    if args[:2] == ["bykit", "batch"] and len(args) > 3 and args[2].startswith("["):
        return "batch array split across arguments"
    if args[:2] == ["bykit", "read"] and "--full" in args:
        return "read --full"
    if args[:2] == ["bykit", "find"] and "*" in args and "regex parse error" in command["stderr"]:
        return "find * as regex"
    if args[:2] == ["bykit", "find"] and len(args) > 2 and args[2].startswith("{") and "regex parse error" in command["stderr"]:
        return "find JSON as regex"
    if "one statement per call" in command["stderr"]:
        return "multiple SQL statements"
    if args[0] in ("bykit", "rg") and "no matches" in command["stderr"]:
        return "no matches"
    return "other nonzero exit"


def describe(row, expected):
    correct, strict = score(row["output"], expected)
    usage, calls, commands = row["usage"], row["nativeRows"], row["commands"]
    missing = [e["missing"] for e in row["terminalEvents"] if e["missing"]]
    verified = (usage["usageStatus"] == "complete" and row["nativeVerified"]
                and list(map(sum, zip(*calls))) == [usage[key] for key in FIELDS])
    tools = Counter(" ".join(c["argv"][:2]) if c["argv"][0] == "bykit" else c["argv"][0]
                    for c in commands)
    issues = Counter(issue(c) for c in commands if c["exit"])
    issues.update("missing " + tool for tool in missing)
    return dict(
        correct=correct, strictJson=strict, verified=verified, missing=missing,
        otherActions=row["otherActions"], seconds=row["seconds"],
        providerTokens=usage["inputTokens"] + usage["outputTokens"],
        netTokens=usage["inputTokens"] + usage["outputTokens"] - usage["cachedInputTokens"],
        cached=usage["cachedInputTokens"], writes=usage["cacheCreationTokens"],
        output=usage["outputTokens"], reasoning=usage.get("reasoningTokens"),
        modelCalls=len(calls), firstInput=calls[0][0] if calls else None,
        firstHits=calls[0][1] if calls else None,
        lastInput=calls[-1][0] if calls else None,
        terminalCalls=row["terminalCalls"], commands=len(commands), tools=dict(sorted(tools.items())),
        errors=sum(c["exit"] != 0 for c in commands), issues=dict(sorted(issues.items())),
        toolOutputTokens=sum(c["outputTokens"] for c in commands),
        toolArgvTokens=sum(c["argvTokens"] for c in commands),
        toolMs=round(sum(c["ms"] for c in commands), 3),
        cpuMs=round(sum(c["cpuMs"] for c in commands), 3),
        peakMiB=round(max((c["peakBytes"] for c in commands), default=0) / 2**20, 4),
    )


def compare(pairs, metric):
    """Each sample is a pair from the same model, task and repetition."""
    values = [(a[metric], b[metric]) for a, b in pairs if a[metric] is not None and b[metric] is not None]
    if not values:
        return None
    reducer = mean if metric == "cpuMs" else median
    a, b = zip(*values)
    before, after = reducer(a), reducer(b)
    return dict(a=round(before, 4), b=round(after, 4),
                pct=round(100 * (after / before - 1), 2) if before else None,
                pairedDelta=round(median(y - x for x, y in values), 4),
                lower=sum(y < x for x, y in values), higher=sum(y > x for x, y in values),
                equal=sum(y == x for x, y in values), n=len(values))


def summarize(runs):
    expected = answers()
    rows = {key: describe(row, expected[key[-2]]) for key, row in runs.items()}
    groups = {}
    metrics = ("providerTokens", "netTokens", "seconds", "modelCalls", "firstInput", "lastInput",
               "cached", "writes", "output", "reasoning", "terminalCalls", "commands", "errors",
               "toolOutputTokens", "toolArgvTokens", "toolMs", "cpuMs", "peakMiB")
    for model in NAMES:
        for task in TASKS:
            paired = {}
            a_first = []
            excluded = {}
            for n in range(1, 11):
                key = f"r2{model}{n:02}{task}"
                if not all(key + arm in rows for arm in "ab"):
                    continue
                left, right = (runs[key + arm] for arm in "ab")
                if datetime.fromisoformat(left["startedAt"]) < datetime.fromisoformat(right["startedAt"]):
                    a_first.append(key)
                pair = tuple(rows[key + arm] for arm in "ab")
                reasons = []
                for arm, entry in zip("ab", pair):
                    if not entry["correct"]:
                        reasons.append(arm + ":answer")
                    if not entry["verified"]:
                        reasons.append(arm + ":usage")
                    if not entry["commands"]:
                        reasons.append(arm + ":no command")
                    if entry["otherActions"]:
                        reasons.append(arm + ":other action")
                    if runs[key + arm]["executed"] != MODELS[model]:
                        reasons.append(arm + ":model")
                if reasons:
                    excluded[key] = reasons
                else:
                    paired[key] = pair
            clean = [pair for pair in paired.values() if not any(r["missing"] for r in pair)]
            same_hits = [pair for pair in paired.values() if pair[0]["firstHits"] == pair[1]["firstHits"]]
            groups[model + task] = dict(
                included=list(paired), excluded=excluded, aFirst=a_first,
                metrics={m: compare(paired.values(), m) for m in metrics},
                availableTools={m: compare(clean, m) for m in metrics},
                equalFirstHits=compare(same_hits, "netTokens"),
                byOrder={order: {m: compare([p for k, p in paired.items() if (k in a_first) == (order == "ab")], m)
                                 for m in ("providerTokens", "netTokens", "seconds")} for order in ("ab", "ba")},
            )
    return dict(expected=expected, groups=groups, trials=rows)



def markdown(summary):
    rows = summary["trials"]
    groups = summary["groups"]
    total = sum(len(g["included"]) for g in groups.values())
    clean = sum((g["availableTools"]["seconds"] or {}).get("n", 0) for g in groups.values())
    lines = [
        "# Repeated single-prompt CLI trial, 15 December 2026",
        "",
        "**Scope: CLI routing with Bykit installed in both arms.** "
        "This trial cannot measure the overhead of installing Bykit or its effect on unprompted tool choice. "
        "The launcher restricted the executable list and disabled Bykit statistics and file caching "
        "for child processes. Global instructions, skills, MCP registrations and hooks stayed in place.",
        "",
        "### Startup context audit",
        "",
        "- Sol 6.2 had the managed Bykit instruction block and a Bykit skill entry in the initial "
        "messages of all 20 standard and 20 Bykit sessions.",
        "- Opus 5.5 loaded Bykit instructions from the user-level CLAUDE.md, MCP instructions, "
        "deferred tool names and a skill listing in all 20 sessions per arm.",
        "- All 40 Neon 4 sessions referenced the same provider GEMINI.md. At audit time it was "
        "byte-identical to the global file containing Bykit guidance. The saved metadata cannot "
        "confirm the exact text sent with each request.",
        "- The workspace itself was the Bykit repository. A clean installation comparison needs "
        "a neutral workspace, identical prompts without tool hints, fresh provider sessions and a "
        "verified baseline without Bykit binaries, instructions, skills, MCP or hooks.",
        "",
        "Three models ran the same settings lookup and settlement calculation on Windows. "
        "Each model had ten attempts per task with conventional tools (A) and ten with Bykit CLI (B). "
        "All sessions requested medium effort. Task text and fixture bytes matched across arms. "
        "Only the launcher key and route instructions changed within a pair.",
        "",
        f"**{total} of 60 pairs** had two correct answers, metered commands, the expected models, "
        "verified usage and no flagged extra actions. "
        f"**{clean} pairs** also had no reports of missing executables. "
        "The tables keep agent mistakes, retries, and tool discovery costs in the measured sessions.",
        "",
        "[Raw runs](runs.json) contain the exact prompts, final answers, command arguments, stdout, "
        "stderr, process measurements and numeric usage records. "
        "[Summary](summary.json) includes per-session scores, paired differences, order splits and exclusions. "
        "The [first experiment](../2026-12-15/README.md) used different instructions and remains separate.",
        "",
        "## All attempts",
        "",
        "| Model | Task | Arm | Correct | Correct bare JSON | Verified usage | Missing executable | Model calls | CLI attempts | Nonzero exits |",
        "|---|---|---|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for model, name in NAMES.items():
        for task, title in TASKS.items():
            for arm in "ab":
                subset = [v for k, v in rows.items() if k[2] == model and k.endswith(task + arm)]
                counts = [sum(v["correct"] for v in subset),
                          sum(v["correct"] and v["strictJson"] for v in subset),
                          sum(v["verified"] for v in subset), sum(bool(v["missing"]) for v in subset)]
                counts += [sum(v[m] for v in subset) for m in ("modelCalls", "commands", "errors")]
                lines.append(f"| {name} | {title} | {arm.upper()} | " + " | ".join(map(str, counts)) + " |")
    lines.extend(["", "### Full session totals", "",
                  "All attempts, including sessions with no answer. These totals include cached input. "
                  "Compare arms within a model, since providers use different tokenizers and host contexts.",
                  "", "| Model | Task | Arm | Input | Cache hits | Cache writes | Output | Total | Seconds |",
                  "|---|---|---|---:|---:|---:|---:|---:|---:|"])
    for key in groups:
        for arm in "ab":
            subset = [v for k, v in rows.items() if k[2] == key[0] and k.endswith(key[1] + arm)]
            totals = [sum(v[field] for v in subset) for field in ("cached", "writes", "output", "providerTokens")]
            totals.insert(0, totals[-1] - totals[-2])
            lines.append(f"| {NAMES[key[0]]} | {TASKS[key[1]]} | {arm.upper()} | "
                         + " | ".join(f"{n:,}" for n in totals)
                         + f" | {sum(v['seconds'] for v in subset):.2f} |")
    lines.extend(["", "### Tool choices", "",
                  "Counts include failed processes. A batch is one CLI process. "
                  "Terminal calls can launch multiple processes.",
                  "", "| Model | Task | Standard | Bykit |", "|---|---|---|---|"])
    for model, name in NAMES.items():
        for task, title in TASKS.items():
            choices = []
            for arm in "ab":
                counts = Counter()
                for key, row in rows.items():
                    if key[2] == model and key.endswith(task + arm):
                        counts.update(row["tools"])
                choices.append(", ".join(f"{cmd} × {count}" for cmd, count in counts.most_common()))
            lines.append(f"| {name} | {title} | {choices[0]} | {choices[1]} |")
    lines.extend(["", "### Missing programs and nonzero exits", "",
                  "Counts are per occurrence across all attempts. A search can exit nonzero on a valid empty result. "
                  "A split JSON argument reaches the launcher in multiple pieces, before Bykit parses the plan.", ""])
    for model, name in NAMES.items():
        issues = Counter()
        for key, row in rows.items():
            if key[2] == model:
                issues.update(row["issues"])
        lines.append("- " + name + " · " + (", ".join(f"{kind} × {n}" for kind, n in issues.most_common()) or "none"))
    lines.extend([
        "",
        "## Paired results",
        "",
        "Each cell shows A / B. Values are medians across included attempts except for mean CPU time. "
        "Percentages compare arm medians. Wins count pairs where B used fewer provider tokens. "
        "A single extra model call can repeat most of the context, even when its tool output is tiny.",
    ])
    for section, heading, columns in [
        ("metrics", "Provider usage and elapsed time", [
            ("providerTokens", "Total tokens"), ("netTokens", "Excluding cache hits"),
            ("modelCalls", "Model calls"), ("seconds", "Seconds")]),
        ("availableTools", "Sensitivity check excluding missing executables", [
            ("providerTokens", "Total tokens"), ("netTokens", "Excluding cache hits"),
            ("modelCalls", "Model calls"), ("seconds", "Seconds")]),
        ("metrics", "Local resources", [
            ("commands", "Commands"), ("toolOutputTokens", "Output tokens"),
            ("toolMs", "CLI ms"), ("cpuMs", "CPU ms"), ("peakMiB", "Peak MiB")]),
        ("metrics", "Context and cache", [
            ("firstInput", "First input"), ("lastInput", "Final input"),
            ("cached", "Cache hits"), ("writes", "Cache writes"), ("output", "Output")]),
    ]:
        show_wins = columns[0][0] == "providerTokens"
        labels = ["Model", "Task", "Pairs"] + [label for _, label in columns]
        if show_wins:
            labels += ["Total Δ", "Wins"]
        lines.extend(["", "### " + heading, "", "| " + " | ".join(labels) + " |",
                      "|---|---|" + "---:|" * (len(labels) - 2)])
        for key, group in groups.items():
            stats = group[section]
            token = stats["providerTokens"]
            values = [NAMES[key[0]], TASKS[key[1]], str(token["n"] if token else 0)]
            for metric, _ in columns:
                item = stats[metric]
                values.append(" / ".join(f"{round(item[arm], 2):,}" for arm in "ab") if item else "–")
            if show_wins:
                values += [f"{token['pct']:+.1f}%", str(token["lower"])] if token else ["–", "–"]
            lines.append("| " + " | ".join(values) + " |")
    lines.extend(["", "### First-call cache imbalance", "",
                  "A fresh session can reuse cached input from another session. "
                  "The last column restricts the calculation to pairs with exactly equal first-call hit counts. "
                  "The remaining context and later cache hits may still differ.", "",
                  "| Model | Task | First-call hits above zero A / B | Equal-hit pairs | Median tokens excluding hits A / B |",
                  "|---|---|---:|---:|---:|"])
    for key, group in groups.items():
        hit_counts = [sum(rows[k + arm]["firstHits"] > 0 for k in group["included"]) for arm in "ab"]
        stat = group["equalFirstHits"]
        values = f"{stat['a']:,} / {stat['b']:,}" if stat else "–"
        lines.append(f"| {NAMES[key[0]]} | {TASKS[key[1]]} | {hit_counts[0]} / {hit_counts[1]} | "
                     f"{stat['n'] if stat else 0} | {values} |")
    lines.extend(["", "### Model calls and token differences", "",
                  "Within each pair, group by the number of model calls in B relative to A. "
                  "These counts describe correlations. Agents chose their own commands and recovery steps.", "",
                  "| Model calls with Bykit | Pairs | Bykit lower total | Median paired change in total tokens |",
                  "|---|---:|---:|---:|"])
    pairs = [(rows[k + "a"], rows[k + "b"]) for group in groups.values() for k in group["included"]]
    for label, sign in [("Fewer", -1), ("Same", 0), ("More", 1)]:
        changes = []
        for a, b in pairs:
            delta = b["modelCalls"] - a["modelCalls"]
            if (delta > 0) - (delta < 0) == sign:
                changes.append(100 * (b["providerTokens"] / a["providerTokens"] - 1))
        if changes:
            lines.append(f"| {label} | {len(changes)} | {sum(x < 0 for x in changes)} | {median(changes):+.2f}% |")
    lines.extend([
        "",
        "## Interpretation and reproducibility",
        "",
        "- The provider total adds input and output over every inference in one session. "
        "Input includes cache reads and writes. Reasoning is already included in output where reported. "
        "Subtracting cache hits leaves new input, writes and output. Neither count measures the bill.",
        "- Numeric per-call records in `nativeRows` use [input including cache, cache read, cache write, output]. "
        "The sums were compared with T3 usage. Codex uses distinct cumulative token events, "
        "Claude uses unique message IDs, and Antigravity uses generation metadata.",
        "- Each session had a fresh conversation and a separate copy of the same data. "
        "The task prohibited other reads, skills and MCP. Host instructions, tool schemas and provider caches "
        "remained active. The experiment measures CLI choice in this setup. An installation with Bykit "
        "fully removed or an MCP session could produce different results.",
        "- Elapsed time spans T3 run start to completion. Different models ran concurrently. "
        "Session timing includes host and network delays. Local time and CPU sum the metered CLI processes. "
        "Peak memory is the highest single process peak per session. CPU has coarse timer granularity. "
        "The shell, Python launcher, host and remote inference hardware are outside the process measurements.",
        "- CLI token estimates use o200k_base on recorded arguments and output before shell processing. "
        "Shell pipelines and redirection can change what reaches the agent. Failed launches before a child "
        "started have terminal events but no CLI process sample. A missing executable counts once per affected session.",
        "- The same model ran A first in five planned repetitions per task and B first in five. "
        "See `aFirst` for observed order and `byOrder` for the splits. "
        "Ten repetitions on one fixture per task do not establish general model rankings.",
        "- To reproduce the summary, run `python bench/repeat_report.py` from the repository root. "
        "The script scores the saved sessions without calling providers. "
        "For a new run use `bench/agent_trial.py prepare` in a fresh build, then `bench/prepare_repeat.py`. "
        "Use the prompts from `prepare_repeat.plan` in order, one session per key. "
        "Check that every offered executable is on each provider's PATH before collecting new data.",
    ])
    return "\n".join(lines) + "\n"


def generate(archive=ARCHIVE):
    data = json.loads((archive / "runs.json").read_text(encoding="utf8"))
    runs = data["runs"]
    if runs.keys() != {key for m in MODELS for key, _ in plan(m)}:
        raise ValueError("Expected the full 120-session matrix")
    summary = summarize(runs)
    (archive / "summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf8")
    (archive / "README.md").write_text(markdown(summary), encoding="utf8")


if __name__ == "__main__":
    generate()
