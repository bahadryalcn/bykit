"""Write the benchmark figures quoted in README.md and on the website from the published data.

    python bench/headlines.py            # rewrite the figures in place
    python bench/headlines.py --check    # exit 1 and show the difference when a figure is stale

The only source is site/assets/benchmark-data.json (written by publish_matrix.py). A figure
reaches a page in one of two ways:

- Between markers, in Markdown and HTML text: <!--bench:NAME-->161<!--/bench-->. NAME is a
  figure ("log.bykit.tokens") or a whole block ("readme-examples"), which keeps the indentation
  of its opening marker.
- Through a pattern, where a comment cannot go (HTML attributes, JSON-LD, llms.txt): PATTERNS
  names the file, a regular expression whose first group is the figure, and how often it occurs.

Command figures measure output only. Whole-session figures (session.*) come from the dated
record of paired AI trials named by SESSION, and keep their own version.

The homepage ranks only pairs with the same verified output. The terminal
illustration separately quotes the full log and filtered summary without a ratio.
"""

import argparse
from decimal import ROUND_HALF_UP, Decimal
import difflib
import json
import math
from pathlib import Path
import re
import statistics
import sys

import contracts

ROOT = Path(__file__).resolve().parent.parent
DATA = "site/assets/benchmark-data.json"
RUN_SAMPLE = "site/assets/run-sample.json"
SESSION = "bench/results/ai/0.4.38.quick.json"
# The same check on the release before. It shows how much one run per task varies.
PREVIOUS_SESSION = "bench/results/ai/0.4.37.quick.json"
# The first round on that version, which came out worse. The guide was corrected after it.
FIRST_SESSION = "bench/results/candidates/0.4.37/8d13e9d/quick.json"
SESSION_MODEL = ("gpt-6.1-terra", "Terra 6.1")
# Six longer tasks on Claude, written by ai_long.py --report --save.
LONG_SESSION = "bench/results/ai/0.4.34.claude-long.json"
LONG_MODELS = (("claude-haiku-5-5", "Haiku 5.5"), ("claude-sonnet-5-6", "Sonnet 5.6"), ("claude-opus-5-6", "Opus 5.6"))
LONG_TASKS = {"repair", "migrate", "regression", "config", "triage", "audit"}
# Task key in the record, and the name the pages give it.
SESSION_TASKS = (("log", "Find failed orders in a log"), ("trace", "Trace a tax calculation"),
                 ("repair", "Fix tax code and run tests"), ("sql", "Query a database"),
                 ("lookup", "Read two pricing settings"), ("files", "Read three config files"),
                 ("symbol", "Inspect one function"), ("count", "Count matches in the source tree"))
MARKER = re.compile(r"<!--bench:([\w.-]+)-->(.*?)<!--/bench-->", re.S)

CHECKED = "Usual tools"
# Key, task, workload prefix, scale, Bykit command, other command, tool label.
EXAMPLES = [
    ("search", "Find 1,600 matches in 800 files", "Search a repo: every useTranslation", "large",
     "bykit find --all", "rg -n", "ripgrep"),
    ("json", "Read the scripts in package.json", "Read scripts from package.json", "large",
     "bykit json", "node -e", "Node.js"),
    ("method", "Read a method with line numbers", "Read one method", "large",
     "bykit read --symbol", "python script", "Python"),
    ("plain", "Read a method with --no-line-numbers", "Read one method", "large",
     "bykit read --symbol --no-line-numbers", "python script", "Python"),
    ("sqlite", "Count rows in each SQLite table", "SQLite: tables with row counts", "large",
     "bykit sql (no query)", "sqlite3 .tables + count (2 calls)", "SQLite CLI"),
    ("diff", "Count added and removed lines in 60 files", "Change counts (60 files)", "large",
     "bykit diff --all", "git diff --numstat", "Git"),
    ("patch", "Read one unified patch", "Unified patch (one changed file)", "large",
     "bykit diff --file src/features/badge0/Table107.tsx --all", "git diff -- src/features/badge0/Table107.tsx", "Git"),
    ("rename", "Replace text in 800 files with a report", "Rename useTranslation", "large",
     "bykit replace --apply", "python script", "Python in place"),
    ("synced", "Replace text in 800 files with a report", "Rename useTranslation", "large",
     "bykit replace --apply", "python script (temp + fsync)", "Python temp + fsync"),
    ("quiet", "Replace text in 800 files with --quiet", "Rename useTranslation", "large",
     "bykit replace --apply --quiet", "python script", "Python in place"),
]
OPTIONAL = {"plain", "quiet"}
COMPARISONS = {key: ("windows", CHECKED, workload, scale, ours, other)
               for key, _, workload, scale, ours, other, _ in EXAMPLES}
STARTUP = ("windows", "Usual tools", "Floor: process startup alone", None, "bykit --version")
SCRIPTS = ("windows", "python")
README_EXAMPLES = [(task, label, key) for key, task, *_, label in EXAMPLES]
README_SESSION = """
In the Bykit {session.version} session check, {session.model} at low effort ran eight short tasks once with Bykit and once without.

| Eight tasks | Without Bykit | With Bykit |
| --- | ---: | ---: |
| Total tokens, cache reads included | {session.raw.total} | {session.new.total} |
| Uncached input plus output | {session.raw.fresh} | {session.new.fresh} |
| Tool calls | {session.raw.tools} | {session.new.tools} |
| Wall time | {session.raw.time} | {session.new.time} |
| Correct answers | {session.raw.correct} | {session.new.correct} |

Total tokens came out {session.total-change} with Bykit. The log task went from {session.log.raw} to {session.log.new}, because the summary of the log is short. The trace task used {session.trace.saved} fewer and the repair task {session.repair.saved} fewer, with one call less each. The count task used {session.count.added} more, because the model made a second call with Bykit. The other four tasks differed by {session.rest.max} tokens or less. The log task accounts for {session.log-share} of the uncached saving.

The same check on Bykit {session.previous.version} came out {session.first.total-change} in its first round and {session.previous.total-change} in the second, after a fix to its short guide. One run per task varies that much, so none of these figures predicts your sessions.

[All eight tasks](https://bykit.bycoda.codes/benchmarks.html#agent-trials) · [Numeric record](bench/results/ai/0.4.38.quick.json) · [How it was run](bench/release-guard.md#v0438)
"""
README_LONG = """
Claude ran a longer check on Bykit {long.version}: six tasks in a generated project with sixteen modules, at low effort. Each ran once with Bykit as `bykit setup --global` installs it and once without.

{long-table}

These are total tokens, cache reads included. Both sides answered {long.correct} correctly. {long.more} used more tokens with Bykit. Single tasks ranged from {long.best} to {long.worst}, and the largest saving came from a run in which the model never called Bykit itself. One run per task cannot prove a saving.

[Numeric record](bench/results/ai/0.4.34.claude-long.json) · [Tasks and scoring](docs/ai-compare.md#long-sessions)
"""
LLMS_HIGHLIGHTS = """\
## Verified Benchmark Highlights (Windows Server 2025 x64, tiktoken o200k_base)

Bykit {version} printed {log.bykit.tokens} tokens including the command vs {log.other.tokens} for the direct command ({log.reduction} fewer) on a synthetic 5,000-test log. The summary kept all three failures and totals. This is a different output and is excluded from rankings.

Across all platforms, the median saving in command output was {matched.median} across {matched.count} verified pairs. It is not a session saving: prompts, tool schemas, model replies and cache reads are not counted. The command figures below have the same limit.

Whole AI sessions, Bykit {session.version} session check: {session.model} at low effort ran eight short tasks once with Bykit and once without. Total tokens including cache reads were {session.raw.total} without and {session.new.total} with Bykit ({session.total-change}). Uncached input plus output was {session.raw.fresh} and {session.new.fresh}, and the log task accounts for {session.log-share} of that difference. Tool calls were {session.raw.tools} and {session.new.tools}, wall time {session.raw.time} and {session.new.time}, and both sides answered {session.new.correct} correctly. With Bykit the trace task used {session.trace.saved} and the repair task {session.repair.saved} fewer tokens, and the count task {session.count.added} more, because the model made a second call. The same check on Bykit {session.previous.version} came out {session.first.total-change} in its first round and {session.previous.total-change} in the second, after a fix to its short guide. One run per task varies that much, so none of these figures is a prediction. General session-level savings are not yet demonstrated.

Longer Claude sessions, Bykit {long.version}: six tasks in a generated project with sixteen modules ran once with Bykit and once without on each model at low effort. Total tokens with Bykit came out {long.haiku.change} on Haiku 5.5, {long.sonnet.change} on Sonnet 5.6 and {long.opus.change} on Opus 5.6. Both sides answered {long.correct} correctly. Single tasks ranged from {long.best} to {long.worst}. One run per task cannot prove a saving.

Windows release build compared with other tools. Median wall time over seven timed runs. Tokens include command and output.

- **Per-file additions and deletions across 60 paths:** Bykit {diff.bykit.tokens} tokens ({diff.bykit.time}), Git --numstat {diff.other.tokens} tokens ({diff.other.time}).
- **One unified patch:** Bykit {patch.bykit.tokens} tokens ({patch.bykit.time}), Git {patch.other.tokens} tokens ({patch.other.time}).
- **Read one TypeScript method:** Bykit {method.bykit.tokens} tokens ({method.bykit.time}), Python {method.other.tokens} tokens ({method.other.time}).
- **Table names and counts:** Bykit {sqlite.bykit.tokens} tokens ({sqlite.bykit.time}), SQLite CLI {sqlite.other.tokens} tokens ({sqlite.other.time}).

Full logs, excerpts, source files, partial output checks and timing-only runs are excluded from rankings."""

# (file, pattern whose first group is the figure, figure, occurrences)
PATTERNS = [
    ("README.md", r"(?:releases/download/v|release download v|bykit-v|bykit-(?:mcp-)?|bykit@)(\d+\.\d+\.\d+)", "version", 9),
    ("site/sitemap.xml", r"<lastmod>([^<]*)</lastmod>", "measured-at", 3),
    ("site/ui/src/pages/index.astro", r'"softwareVersion": "([^"]*)"', "version", 1),
    ("site/ui/src/pages/index.astro", r'<strong>Bykit ([\d.]+)</strong>', "version", 1),
    ("site/ui/src/pages/benchmarks.astro", r'name="bykit-version" content="([^"]*)"', "version", 1),
    ("site/ui/src/pages/benchmarks.astro", r'benchmarks\.js\?v=([\d.]+)', "version", 1),
    ("site/llms.txt", r"Core Commands \(Bykit ([\d.]+)\)", "version", 1),
    ("site/ui/src/pages/index.astro", r"(\d[\d,]*) benchmark rows", "rows", 1),
    ("site/ui/src/pages/benchmarks.astro", r"(\d[\d,]*) benchmark rows", "rows", 4),
    ("site/ui/src/pages/benchmarks.astro", r'"dateModified": "([^"]*)"', "measured-at", 1),
    ("site/llms.txt", r"Benchmark explorer \((\d[\d,]*) rows", "rows", 1),
    ("site/llms.txt", r"(?ms)^(## Verified Benchmark Highlights.*?)\n\n(?=## )", "llms-highlights", 1),
]
# Markers each file must keep, so that deleting one cannot leave a figure unchecked.
REQUIRED_MARKERS = {
    "README.md": {"version", "readme-examples", "readme-runs", "readme-session", "readme-long", "rows", "log.reduction", "matched.count",
                  "matched.median"},
    "docs/benchmarks.md": {"version", "docs-session", "docs-long", "long.best", "long.worst"},
    "site/ui/src/components/AgentTrials.astro": {"session.version", "session-rows", "session.log-share",
                                                 "session.raw.tools", "session.new.tools",
                                                 "session.raw.time", "session.new.time",
                                                 "session.previous.version", "session.previous.total-change",
                                                 "session.first.total-change", "session.trace.saved",
                                                 "session.repair.saved", "session.count.added",
                                                 "long.version", "long-rows", "long.correct", "long.more",
                                                 "long.best", "long.worst"},
    "site/ui/src/pages/benchmarks.astro": {"version", "perf.rows", "perf.count", "matched.count", "matched.median",
                                           "session.total-change"},
    "site/ui/src/pages/index.astro": {"windows.count", "site-examples", "preview-overview", "rows", "diff.fewer-tokens", "log.bykit.tokens", "log.other.tokens",
                        "log.bykit.time", "log.other.time", "scripts.less-cpu", "scripts.less-memory",
                        "scripts.pairs", "sqlite.less-time", "startup", "log.reduction", "matched.count", "matched.median",
                        "session.version", "session.raw.total", "session.new.total", "session.total-change",
                        "long.version", "long.haiku.change", "long.sonnet.change", "long.opus.change"},
}
README_CHART = "assets/readme-benchmarks.svg"
FILES = ["README.md", README_CHART, "site/ui/src/pages/index.astro", "site/ui/src/pages/benchmarks.astro",
         "site/ui/src/components/AgentTrials.astro", "site/llms.txt", "site/sitemap.xml", "docs/benchmarks.md"]


class HeadlineError(Exception):
    pass


# ------------------------------------------------------------------ numbers as the pages write them
def fixed(value, places=0):
    """Round half up, as Math.round and Intl.NumberFormat do in site/benchmarks.js."""
    return Decimal(repr(value)).quantize(Decimal(1).scaleb(-places), ROUND_HALF_UP)


def integer(value):
    return f"{fixed(value):,}"


def short_time(ms):
    """Three significant figures: 9.8 ms, 145 ms, 1.27 s (shortTime in site/benchmarks.js, digits kept)."""
    if ms >= 1000:
        return f"{fixed(ms / 1000, 2)} s"
    return f"{integer(ms)} ms" if ms >= 100 else f"{fixed(ms, 1)} ms"


def cpu_time(ms):
    return f"{fixed(ms / 1000, 1)} s" if ms >= 1000 else f"{integer(ms)} ms"


def memory(mb):
    return f"{integer(mb)} MB" if mb >= 100 else f"{fixed(mb, 1)} MB"


def gap_level(ratio):
    """gapLevel in site/benchmarks.js: 0 means about the same."""
    distance = abs(math.log2(ratio))
    return 0 if distance < math.log2(1.04) else 1 if distance < math.log2(1.4) else 2 if distance < 1 else 3


def saving(ratio):
    """'78%' when Bykit used less (ratio = other / Bykit), else None: verdictFromRatio in site/benchmarks.js."""
    if ratio is None or ratio <= 1 or gap_level(ratio) == 0:
        return None
    saved = (1 - 1 / ratio) * 100
    text = str(fixed(saved, 1)).removesuffix(".0") if saved >= 99.5 else str(fixed(saved))
    return text + "%"


def valid(value):
    return isinstance(value, (int, float)) and not isinstance(value, bool) and math.isfinite(value) and value >= 0


def ratio(bykit, other, metric):
    """other / Bykit for one metric, as buildAllPairs in site/benchmarks.js."""
    a, b = bykit.get(metric), other.get(metric)
    return b / a if valid(a) and valid(b) and a > 0 and b > 0 else None


# ------------------------------------------------------------------ figures from the data
def pick(rows, platform, suite, workload, scale, variant, complete=True):
    found = [r for r in rows if r.get("platform") == platform and r["suite"] == suite
             and r["workload"].startswith(workload) and r["variant"] == variant
             and (scale is None or r["scale"] == scale)]
    where = f"{platform} · {suite} · {workload!r} · {variant!r}"
    if len(found) != 1:
        raise HeadlineError(f"{len(found)} rows match {where}; expected one")
    if complete and found[0]["status"] != "complete":
        raise HeadlineError(f"{where} is {found[0]['status']}, not a complete answer")
    return found[0]


def script_pairs(rows, platform, tool):
    """Use the preselected base for each verified Windows workload."""
    return [(base, rival) for base, rival in contracts.matched_pairs(rows)
            if base.get("platform") == platform and base["suite"] == CHECKED and rival["tool"] == tool]


def readme_runs(sample):
    """Keep this dated output-only replay separate from ranked command pairs."""
    platforms = sample["platforms"]
    shorter, longer = sample["outcomes"]["shorter"], sample["outcomes"]["longer"]
    top = sample["largestThreeLogs"]
    totals, rest = {}, {}
    for key in ("runs", "rawTokens", "summaryTokens"):
        totals[key] = platforms["windows"][key] + platforms["macos"][key]
        rest[key] = totals[key] - top[key]
        if totals[key] != shorter[key] + longer[key] or rest[key] <= 0:
            raise HeadlineError(f"Inconsistent log replay {key}")
    if top["runs"] != 3 or not (shorter["rawTokens"] > shorter["summaryTokens"]
                               and longer["rawTokens"] < longer["summaryTokens"]):
        raise HeadlineError("Inconsistent log replay groups")

    def row(label, group):
        raw, summary = group["rawTokens"], group["summaryTokens"]
        change = fixed(100 * (summary - raw) / raw, 1)
        return f"| {label} | {group['runs']:,} | {raw:,} | {summary:,} | {change:+.1f}% |"

    return [
        "| Log sample | Runs | Full log tokens | Summary tokens | Change |",
        "| --- | ---: | ---: | ---: | ---: |",
        row("All logs", totals),
        row("Excluding the three largest", rest),
        "",
        f"In [this Windows and macOS sample]({RUN_SAMPLE}) (Bykit {sample['bykitVersion']}, {sample['date']}), "
        f"{shorter['runs']} summaries were shorter and {longer['runs']} were longer. "
        f"The longer ones added {longer['summaryTokens'] - longer['rawTokens']:,} tokens in total.",
    ]


def session_figures(record, previous, first):
    """Whole AI sessions, one paired run per task. Totals include cache reads."""
    total, runs, delta = session_totals(record)
    before, _, _ = session_totals(previous)
    earlier, _, earlier_delta = session_totals(first)
    saved = total["raw"]["fresh"] - total["new"]["fresh"]
    rest = max(abs(v) for k, v in delta.items() if k not in ("log", "count", "trace", "repair"))
    calls = {key: runs[key, "new"]["tools"] - runs[key, "raw"]["tools"] for key, _ in SESSION_TASKS}
    if not (delta["log"] < 0 and rest < 1000 and saved > 0
            and {key: n for key, n in calls.items() if n} == {"trace": -1, "repair": -1, "count": 1}
            and max(delta["trace"], delta["repair"]) < 0 < delta["count"]
            and not any(run["failedCommands"] for run in runs.values())
            and total["new"]["total"] < total["raw"]["total"]
            and before["new"]["total"] < before["raw"]["total"]
            and first["version"] == previous["version"] and first["binary"] != previous["binary"]
            and earlier["new"]["total"] > earlier["raw"]["total"]
            and min(earlier_delta["count"], earlier_delta["sql"]) > 10_000):
        raise HeadlineError("The session record no longer matches the gains and the loss the text describes")

    def change(sums):
        saving = 100 * (1 - sums["new"]["total"] / sums["raw"]["total"])
        return f"{fixed(abs(saving), 2)}% {'fewer' if saving > 0 else 'more'}"

    share = 100 * (runs["log", "raw"]["fresh"] - runs["log", "new"]["fresh"]) / saved
    values = {
        "session.version": record["version"], "session.model": SESSION_MODEL[1],
        "session.total-change": change(total),
        "session.log-share": "all" if share >= 99.5 else f"{fixed(share)}%",
        "session.rest.max": f"{rest:,}",
        "session.previous.version": previous["version"],
        "session.previous.total-change": change(before),
        "session.first.total-change": change(earlier),
        "session.trace.saved": f"{-delta['trace']:,}", "session.repair.saved": f"{-delta['repair']:,}",
        "session.count.added": f"{delta['count']:,}",
    }
    for arm in ("raw", "new"):
        values[f"session.{arm}.total"] = f"{total[arm]['total']:,}"
        values[f"session.{arm}.fresh"] = f"{total[arm]['fresh']:,}"
        values[f"session.{arm}.tools"] = f"{total[arm]['tools']:,}"
        values[f"session.{arm}.time"] = f"{fixed(total[arm]['wallMs'] / 1000, 1)} s"
        values[f"session.{arm}.correct"] = f"{total[arm]['correct']}/{len(SESSION_TASKS)}"
        values[f"session.log.{arm}"] = f"{runs['log', arm]['total']:,}"

    def words(difference):
        return f"{abs(difference):,} {'fewer' if difference < 0 else 'more'}"

    def cell(run):
        return f"<td>{run['total']:,}<small>{run['fresh']:,} uncached + output</small></td>"

    values["session-rows"] = [
        f'<tr><th scope="row">{label}</th>{cell(runs[key, "raw"])}{cell(runs[key, "new"])}'
        f'<td>{words(delta[key])}</td></tr>' for key, label in SESSION_TASKS
    ] + [f'<tr><th scope="row">All eight tasks</th>{cell(total["raw"])}{cell(total["new"])}'
         f'<td>{words(total["new"]["total"] - total["raw"]["total"])}</td></tr>']
    values["docs-session"] = ["", "| Task | Total without | Total with | Uncached + output without | Uncached + output with |",
                              "| --- | ---: | ---: | ---: | ---: |"] + [
        f"| {label} | {a['total']:,} | {b['total']:,} | {a['fresh']:,} | {b['fresh']:,} |"
        for label, a, b in [(label, runs[key, "raw"], runs[key, "new"]) for key, label in SESSION_TASKS]
        + [("All eight tasks", total["raw"], total["new"])]] + [""]
    values["readme-session"] = fill(README_SESSION, values).split("\n")
    return values


def long_figures(record):
    """Six longer Claude tasks, one paired run each. The text names the model that lost."""
    if (record["rounds"] != 1 or record["effort"] != "low" or not record["installed"] or record["failedAttempts"]
            or set(record["cases"]) != {key for key, _ in LONG_MODELS}
            or any(set(tasks) != LONG_TASKS for tasks in record["cases"].values())):
        raise HeadlineError("The long record is not the six-task, one-round Claude check the text describes")

    def words(raw, new):
        change = 100 * (new / raw - 1)
        return f"{fixed(abs(change), 1)}% {'more' if change > 0 else 'fewer'}"

    totals, pairs, correct = {}, [], {"raw": 0, "new": 0}
    for model, _ in LONG_MODELS:
        for tasks in record["cases"][model].values():
            run = {}
            for arm in ("raw", "new"):
                (row,) = tasks[arm]
                run[arm] = dict(zip(record["columns"], row))
                run[arm]["total"] = run[arm]["uncached"] + run[arm]["cached"] + run[arm]["output"]
                correct[arm] += run[arm]["correct"]
                for key in ("total", "wallMs"):
                    totals[model, arm, key] = totals.get((model, arm, key), 0) + run[arm][key]
            pairs.append((run["new"]["total"] / run["raw"]["total"], run))
    best, worst = (pick(pairs, key=lambda pair: pair[0])[1] for pick in (min, max))
    more = [name for model, name in LONG_MODELS if totals[model, "new", "total"] > totals[model, "raw", "total"]]
    if len(more) != 1 or best["new"]["bykit"] or set(correct.values()) != {len(pairs)}:
        raise HeadlineError("The long record no longer matches the loss and the caveats the text describes")
    rows = [(name, *(totals[model, arm, "total"] for arm in ("raw", "new"))) for model, name in LONG_MODELS]
    rows.append(("All three", *(sum(row[i] for row in rows) for i in (1, 2))))
    values = {
        "long.version": record["version"], "long.more": more[0], "long.correct": f"all {len(pairs)}",
        "long.best": words(best["raw"]["total"], best["new"]["total"]),
        "long.worst": words(worst["raw"]["total"], worst["new"]["total"]),
        "long-rows": [f'<tr><th scope="row">{name}</th><td>{raw:,}</td><td>{new:,}</td><td>{words(raw, new)}</td></tr>'
                      for name, raw, new in rows],
    }
    for name, raw, new in rows[:-1]:
        values[f"long.{name.split()[0].lower()}.change"] = words(raw, new)
    table = ["| Six long tasks | Without Bykit | With Bykit | Change |", "| --- | ---: | ---: | ---: |"] + [
        f"| {name} | {raw:,} | {new:,} | {words(raw, new)} |" for name, raw, new in rows]
    values["docs-long"] = ["", *table, ""]
    values["readme-long"] = fill(README_LONG, {**values, "long-table": "\n".join(table)}).split("\n")
    return values


def session_totals(record):
    """Sums per arm, every run, and the change in total tokens per task."""
    model, _ = SESSION_MODEL
    cases = record["cases"].get(model, {})
    if (record["rounds"] != 1 or record["effort"] != "low" or set(record["cases"]) != {model}
            or set(cases) != {key for key, _ in SESSION_TASKS}):
        raise HeadlineError("The session record is not the eight-task, one-round check the text describes")
    runs = {}
    for key, _ in SESSION_TASKS:
        for arm in ("raw", "new"):
            (row,) = cases[key][arm]
            run = dict(zip(record["columns"], row))
            run["fresh"] = run["uncached"] + run["output"]
            run["total"] = run["fresh"] + run["cached"]
            runs[key, arm] = run
    total = {arm: {name: sum(runs[key, arm][name] for key, _ in SESSION_TASKS)
                   for name in ("total", "fresh", "tools", "wallMs", "correct")} for arm in ("raw", "new")}
    delta = {key: runs[key, "new"]["total"] - runs[key, "raw"]["total"] for key, _ in SESSION_TASKS}
    return total, runs, delta


def figures(data, root=ROOT):
    rows = data["rows"]
    values = {"version": data["bykitVersion"], "rows": f"{len(rows):,}", "measured-at": data["measuredAt"]}
    values["perf.count"] = integer(data["perf"]["passed"])
    values["perf.rows"] = [
        f'<tr><th scope="row">{item["task"]}</th><td>{item["p50Ms"]:.2f} ms</td>'
        f'<td>{item["baselineP50Ms"]:.2f} ms</td><td>{item["outTokens"]:,}</td>'
        f'<td>{item["baselineTokens"]:,}</td></tr>' for item in data["perf"]["pairs"]
    ]
    pairs = contracts.matched_pairs(rows)
    preview = [(base, rival) for base, rival in pairs if base.get("platform") == "windows"]
    savings = [100 * (1 - base["tokens"] / rival["tokens"]) for base, rival in pairs
               if valid(base.get("tokens")) and valid(rival.get("tokens")) and rival["tokens"] > 0]
    values["matched.count"] = integer(len(savings))
    values["windows.count"] = integer(len(preview))
    values["preview-overview"] = preview_overview(preview)
    values["matched.median"] = f"{fixed(statistics.median(savings), 1)}%"
    log = {}
    for side, variant in (("bykit", "bykit run --"), ("other", "raw output")):
        row = pick(rows, "windows", "Log summary", "Generic test log", "large", variant)
        if row.get("eligible") or row.get("validation") != "test-summary" or row.get("coverageLabel") != "9/9 runs":
            raise HeadlineError("Log summaries need a separate, verified reference measurement")
        log[side] = row["tokens"]
        values[f"log.{side}.tokens"] = integer(row["tokens"])
        values[f"log.{side}.time"] = short_time(row["medianMs"])
    values["log.reduction"] = f"{fixed(100 * (1 - log['bykit'] / log['other']), 2)}%"
    for name, (platform, suite, workload, scale, bykit_variant, other_variant) in COMPARISONS.items():
        pair = [pick(rows, platform, suite, workload, scale, v) for v in (bykit_variant, other_variant)]
        if ((name not in OPTIONAL and not pair[0].get("baseline")) or not all(r.get("eligible") for r in pair)
                or pair[0]["outputScope"] != pair[1]["outputScope"]):
            raise HeadlineError(f"{name}: no verified matching output")
        for side, row in zip(("bykit", "other"), pair):
            values[f"{name}.{side}.tokens"] = integer(row["tokens"])
            values[f"{name}.{side}.time"] = short_time(row["medianMs"])
            values[f"{name}.{side}.ms"] = f"{fixed(row['medianMs'], 2):,} ms"
            if valid(row.get("cpuMs")):
                values[f"{name}.{side}.cpu"] = cpu_time(row["cpuMs"])
            if valid(row.get("peakMb")):
                values[f"{name}.{side}.memory"] = memory(row["peakMb"])
            if valid(row.get("coverage")):
                values[f"{name}.{side}.coverage"] = f"{row['coverage']:g}%"
        values[f"{name}.fewer-tokens"] = saving(ratio(*pair, "tokens"))
        for metric in ("tokens", "medianMs"):
            values[f"{name}.{metric}-values"] = tuple(row[metric] for row in pair)
        values[f"{name}.less-time"] = saving(ratio(*pair, "medianMs"))
    *where, variant = STARTUP
    values["startup"] = integer(pick(rows, *where, variant, complete=False)["medianMs"])
    # Windows may round a short call to zero CPU ticks. Use one denominator
    # for the two displayed medians, excluding undefined ratios from both.
    pairs = [(a, b) for a, b in script_pairs(rows, *SCRIPTS)
             if all(ratio(a, b, metric) is not None for metric in ("cpuMs", "peakMb"))]
    values["scripts.pairs"] = str(len(pairs))
    for metric, key in (("cpuMs", "cpu"), ("peakMb", "memory")):
        ratios = [r for r in (ratio(a, b, metric) for a, b in pairs) if r is not None]
        if not ratios or len(ratios) != len(pairs):  # the text gives one task count for CPU and memory
            raise HeadlineError(f"{len(ratios)} of {len(pairs)} {SCRIPTS} pairs have a {metric} ratio")
        median = statistics.median(ratios)
        values[f"scripts.{key}-ratio"] = str(fixed(median, 1))
        values[f"scripts.less-{key}"] = saving(median)
    values["readme-examples"] = readme_examples(values)
    values["readme-runs"] = readme_runs(json.loads((root / RUN_SAMPLE).read_bytes()))
    values["site-examples"] = site_examples(values)
    values.update(session_figures(*(json.loads((root / path).read_bytes()) for path in (SESSION, PREVIOUS_SESSION, FIRST_SESSION))))
    values.update(long_figures(json.loads((root / LONG_SESSION).read_bytes())))
    values["llms-highlights"] = fill(LLMS_HIGHLIGHTS, values).split("\n")
    return values


def fill(template, values):
    return re.sub(r"\{([\w.-]+)\}", lambda m: value(values, m[1]), template)


def value(values, name):
    if name not in values:
        raise HeadlineError(f"unknown figure {name!r}")
    if values[name] is None:
        raise HeadlineError(f"{name}: Bykit no longer uses less on that row, so the text claiming it is wrong")
    return values[name]


def readme_examples(values):
    lines = ["", "| Workload | Comparison tool | Bykit tokens | Other tokens | Bykit time | Other time |",
             "| --- | --- | ---: | ---: | ---: | ---: |"]
    for workload, tool, name in README_EXAMPLES:
        lines.append(fill(f"| {workload} | {tool} | {{{name}.bykit.tokens}} | {{{name}.other.tokens}} "
                          f"| {{{name}.bykit.ms}} | {{{name}.other.ms}} |", values))
    return lines + [""]


PILL = '<span class="gain-pill {}">{}</span>'


def preview_overview(pairs):
    lines = []
    for metric, label in (("tokens", "Tokens"), ("medianMs", "Time"),
                          ("cpuMs", "CPU time"), ("peakMb", "Peak memory")):
        measured = [v for a, b in pairs if (v := ratio(a, b, metric)) is not None]
        if not measured:
            raise HeadlineError(f"No Windows preview measurements for {metric}")
        less = sum(r >= 1.04 for r in measured)
        more = sum(1 / r >= 1.04 for r in measured)
        similar = len(measured) - less - more
        lines.append(f'<li><strong>{label}</strong><span><b>{less} lower</b> · {similar} similar · {more} higher</span></li>')
    return lines


def site_examples(values):
    lines = []
    for task, tool, name in README_EXAMPLES:
        pills = []
        for metric, label in (("tokens", "tokens"), ("medianMs", "time")):
            b, o = values[f"{name}.{metric}-values"]
            if b == o or (o and b and gap_level(o / b) == 0):
                pills.append(PILL.format("gain-pill-neutral", f"Similar {label}"))
            else:
                delta = fixed(100 * (b / o - 1))
                pills.append(PILL.format("" if b < o else "gain-pill-neutral", f"{delta:+}% {label}"))
        side = lambda s: fill(f"{{{name}.{s}.time}}, {{{name}.{s}.cpu}} CPU, {{{name}.{s}.memory}}", values)
        lines.append(
            f'<tr role="row"><th scope="row" role="rowheader">{task}</th>'
            f'<td role="cell">{tool} <small>{value(values, name + ".other.tokens")} tokens, {side("other")}</small></td>'
            f'<td role="cell"><span class="mobile-label" aria-hidden="true">Bykit</span>'
            f'{value(values, name + ".bykit.tokens")} tokens <small>{side("bykit")}</small></td>'
            f'<td role="cell">{" ".join(pills)}</td></tr>')
    return lines


# ------------------------------------------------------------------ rewriting the pages
def readme_chart(values):
    """Each task has its own token scale. Keep the raw counts beside the bars."""
    tasks = [("search", "1,600 matches"), ("json", "Package scripts"),
             ("sqlite", "Table row counts"), ("diff", "60-file diff stats"),
             ("patch", "One patch")]
    tools = {key: label for _, label, key in README_EXAMPLES}
    svg = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 900 336" role="img" aria-labelledby="title desc">',
        '<title id="title">Command and output tokens on Windows</title>',
        '<desc id="desc">Each row compares two commands that passed the same check. Shorter bars use fewer tokens. Each row has its own scale.</desc>',
        '<rect width="900" height="336" rx="16" fill="#101115"/>',
        '<g font-family="Arial, Helvetica, sans-serif" fill="#f8fafc">',
        '<rect x="26" y="25" width="6" height="22" rx="3" fill="#ff5047"/>',
        '<text x="44" y="45" font-size="25" font-weight="700">Tokens per command</text>',
        '<text x="874" y="44" text-anchor="end" font-size="17" fill="#c2c8d2">Windows · command + output</text>',
        '<g font-size="16" font-weight="700" fill="#bcc3d0">',
        '<text x="26" y="82">TASK</text><text x="236" y="82">VS</text>',
        '<text x="374" y="82">SCALE PER ROW</text>',
        '<g text-anchor="end"><text x="645" y="82" fill="#ff796c">BYKIT</text>',
        '<text x="754" y="82">OTHER</text><text x="874" y="82">CHANGE</text></g></g>',
    ]
    for index, (key, label) in enumerate(tasks):
        ours, other = [value(values, f"{key}.{side}.tokens") for side in ("bykit", "other")]
        a, b = (int(count.replace(",", "")) for count in (ours, other))
        y = 96 + 46 * index
        delta = fixed((a - b) * 100 / b, 1)
        color = "#72e2b8" if delta < 0 else "#ffcc87" if delta > 0 else "#bcc3d0"
        svg.extend([
            f'<g transform="translate(0 {y})" font-size="21">',
            '<path d="M26 0H874" stroke="#30343c"/>',
            f'<text x="26" y="30">{label}</text>',
            f'<text x="236" y="30" fill="#c2c8d2">{tools[key]}</text>',
            f'<rect x="374" y="13" width="{162*a/max(a,b):.2f}" height="8" rx="3" fill="#ff6256"/>',
            f'<rect x="374" y="25" width="{162*b/max(a,b):.2f}" height="8" rx="3" fill="#929bac"/>',
            '<g text-anchor="end" font-family="Consolas, monospace">',
            f'<text x="645" y="30" fill="#ff867b">{ours}</text>',
            f'<text x="754" y="30">{other}</text>',
            f'<text x="874" y="30" fill="{color}">{delta:+.1f}%</text></g></g>',
        ])
    return "\n".join(svg + ["</g></svg>", ""])


def render(text, path, values):
    if path == README_CHART:
        return readme_chart(values)

    def marker(match):
        name, start = match[1], match.start()
        figure = value(values, name)
        if isinstance(figure, str):
            return f"<!--bench:{name}-->{figure}<!--/bench-->"
        indent = text[text.rfind("\n", 0, start) + 1:start]
        if indent.strip():
            raise HeadlineError(f"{path}: block <!--bench:{name}--> must start its own line")
        body = "\n".join(indent + line if line else "" for line in figure)
        return f"<!--bench:{name}-->\n{body}\n{indent}<!--/bench-->"

    found = {match[1] for match in MARKER.finditer(text)}
    missing = REQUIRED_MARKERS.get(path, set()) - found
    if missing:
        raise HeadlineError(f"{path}: markers missing: {', '.join(sorted(missing))}")
    text = MARKER.sub(marker, text)
    for file, pattern, name, count in PATTERNS:
        if file != path:
            continue
        matches = list(re.finditer(pattern, text))
        if len(matches) != count:
            raise HeadlineError(f"{path}: {pattern!r} matches {len(matches)} times; expected {count}")
        figure = value(values, name)
        figure = figure if isinstance(figure, str) else "\n".join(figure)
        for match in reversed(matches):
            text = text[:match.start(1)] + figure + text[match.end(1):]
    return text


def stale_pages(root, data_path):
    """[(page, current text, text from the data)] for each page whose figures differ from the data."""
    values = figures(json.loads((root / data_path).read_bytes()), root)
    pages = [(path, (root / path).read_text(encoding="utf-8")) for path in FILES]
    return [(path, old, new) for path, old in pages if (new := render(old, path, values)) != old]


def write(root, stale):
    for path, _, new in stale:
        (root / path).write_text(new, encoding="utf-8", newline="")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true", help="change nothing; exit 1 if a figure differs from the data")
    parser.add_argument("--data", default=DATA, help=f"benchmark data, relative to the repository (default {DATA})")
    options = parser.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")  # the pages hold × and − (a Windows console may not)
    try:
        stale = stale_pages(ROOT, options.data)
    except HeadlineError as error:
        sys.exit(f"headlines: {error}")
    names = ", ".join(path for path, *_ in stale)
    if not stale:
        print("headlines: every figure matches the data")
    elif options.check:
        for path, old, new in stale:
            sys.stdout.writelines(difflib.unified_diff(
                old.splitlines(True), new.splitlines(True), f"a/{path}", f"b/{path}", n=0))
        sys.exit(f"headlines: {names} disagree with {options.data}; run python bench/headlines.py")
    else:
        write(ROOT, stale)
        print(f"headlines: updated {names}")


if __name__ == "__main__":
    main()
