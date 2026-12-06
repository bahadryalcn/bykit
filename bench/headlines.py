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

Every figure names its platform: the headline comparisons are Windows rows. A row must be a
complete, checked answer, and a claim the prose makes about the data (CLAIMS) must still hold,
or the run stops with the reason instead of writing a number that is no longer true.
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

ROOT = Path(__file__).resolve().parent.parent
DATA = "site/assets/benchmark-data.json"
MARKER = re.compile(r"<!--bench:([\w.-]+)-->(.*?)<!--/bench-->", re.S)

# name: (platform, suite, workload prefix, scale or None, Bykit variant, other variant)
COMPARISONS = {
    "log": ("windows", "Agent tools", "Generic test output, not a known runner (5,000 lines", "large",
            "bykit run --", "raw output"),
    "vitest": ("windows", "Agent tools", "Vitest: 30 test files, 3 failing", None,
               "bykit run -- vitest", "raw vitest"),
    "outline": ("windows", "Agent tools", "Understand a 5,498-line file (205 declarations)", None,
                "bykit read --outline --all", "rtk read (default)"),
    "method": ("windows", "Specialized CLI tools", "Read one complete TypeScript method by name", None,
               "bykit read --symbol", "ast-grep scan"),
    "shots": ("windows", "Agent tools", "Screenshot one element: 2 themes × 2 widths (4 PNGs)", None,
              "bykit shot URL (1 call)", "agent-browser batch (1 call)"),
    "trace": ("windows", "Playwright CLI", "Trace successful and failed requests", None,
              "bykit page (1 call)", "playwright-cli (4 calls)"),
    "toml": ("windows", "Usual tools", "Change one nested value in a TOML file", None,
             "bykit json --set", "python tomlkit script"),
    "sqlite": ("windows", "Usual tools", "SQLite: tables with row counts", "large",
               "bykit sql (no query)", "sqlite3 .tables + count (2 calls)"),
    "port": ("windows", "Usual tools", "Who is listening on a busy port?", None,
             "bykit port", "PowerShell Get-NetTCPConnection"),
    "rename": ("windows", "Usual tools", "Rename useTranslation → useT across 4,000 files", None,
               "bykit replace --apply", "python script"),
    "diff": ("windows", "Usual tools", "What changed? (8 modified files)", None, "bykit diff", "git diff --stat"),
}
STARTUP = ("windows", "Usual tools", "Floor: process startup alone", None, "bykit --version")
SCRIPTS = ("windows", "python")  # the median pair against Python scripts

# Prose that states how two rows compare, checked on every run: (comparison, why, holds).
CLAIMS = [
    ("vitest", "README: the test wrapper trades some local time for smaller output",
     lambda b, o: b["medianMs"] > o["medianMs"] and b["tokens"] < o["tokens"]),
    ("diff", "README: plain Git is quicker for a small change summary", lambda b, o: o["medianMs"] < b["medianMs"]),
    ("rename", "index.html: Bykit says how many files changed (more tokens than the Python script)",
     lambda b, o: b["tokens"] > o["tokens"]),
]

README_EXAMPLES = [  # (workload, comparison tool, comparison)
    ("Identify three failures in 5,000 log lines", "Raw output", "log"),
    ("Diagnose three failing Vitest files", "Raw `vitest`", "vitest"),
    ("List 205 declarations in 5,498 lines", "RTK `read`", "outline"),
    ("Read one complete TypeScript method", "`ast-grep scan`", "method"),
    ("Trace successful and failed requests", "Playwright CLI (4 calls)", "trace"),
    ("Update one nested TOML value", "Python with tomlkit", "toml"),
    ("Capture four screenshots across two sizes and themes", "agent-browser batch", "shots"),
    ("List eight changed files", "`git diff --stat`", "diff"),
]

SITE_EXAMPLES = [  # (task, compared tool, comparison, pills that are not figures)
    ("Find 3 failures in 5,000 log lines", "Raw output", "log", []),
    ("Diagnose 3 failing Vitest files", "Raw <code>vitest</code>", "vitest", []),
    ("List 205 declarations in 5,498 lines", "RTK <code>read</code>", "outline", []),
    ("Read one complete TypeScript method", "ast-grep <code>scan</code>", "method", []),
    ("Capture 2 themes × 2 widths (4 PNGs)", "agent-browser batch", "shots", []),
    ("Trace successful &amp; failed requests", "Playwright CLI (4 calls)", "trace", []),
    ("Update one nested TOML value", "Python <code>tomlkit</code>", "toml", []),
    ("SQLite tables with row counts", "<code>sqlite3</code> (2 calls)", "sqlite", []),
    ("Find process listening on a port", "PowerShell", "port", []),
    ("Rename text across 4,000 files", "Python script", "rename", ["Says how many files changed"]),
]

LLMS_HIGHLIGHTS = """\
## Verified Benchmark Highlights (Windows 11 x64, tiktoken o200k_base)

Time is the median wall clock; CPU is user + kernel time of every process the call started; RAM is the peak of the largest of those processes.

- **5,000-line generic test log (3 failures):** Bykit {log.bykit.tokens} tokens vs. raw output {log.other.tokens} tokens (−{log.fewer-tokens} tokens, {log.bykit.coverage} facts retained).
- **3 failing Vitest files:** Bykit {vitest.bykit.tokens} tokens vs. raw `vitest` {vitest.other.tokens} tokens (−{vitest.fewer-tokens} tokens).
- **205 declarations in a 5,498-line file:** Bykit {outline.bykit.tokens} tokens ({outline.bykit.time}) vs. RTK `read` {outline.other.tokens} tokens ({outline.other.time}).
- **Read one TypeScript method:** Bykit {method.bykit.tokens} tokens ({method.bykit.time}, {method.bykit.cpu} CPU) vs. `ast-grep scan` {method.other.tokens} tokens ({method.other.time}, {method.other.cpu} CPU).
- **Capture 4 PNGs (2 themes × 2 widths):** Bykit {shots.bykit.tokens} tokens ({shots.bykit.time}, {shots.bykit.memory}) vs. `agent-browser batch` {shots.other.tokens} tokens ({shots.other.time}, {shots.other.memory}).
- **Trace browser network requests:** Bykit {trace.bykit.tokens} tokens ({trace.bykit.time}, {trace.bykit.cpu} CPU) vs. Playwright CLI (4 calls) {trace.other.tokens} tokens ({trace.other.time}, {trace.other.cpu} CPU).
- **Update one nested TOML value:** Bykit {toml.bykit.tokens} tokens ({toml.bykit.time}, {toml.bykit.memory}) vs. Python `tomlkit` {toml.other.tokens} tokens ({toml.other.time}, {toml.other.memory}).
- **Find process listening on a port (Windows):** Bykit {port.bykit.tokens} tokens ({port.bykit.time}, {port.bykit.memory}) vs. PowerShell {port.other.tokens} tokens ({port.other.time}, {port.other.memory}).
- **Against Python scripts (median of {scripts.pairs} Windows tasks):** {scripts.cpu-ratio}× less CPU time and {scripts.memory-ratio}× less peak memory."""

# (file, pattern whose first group is the figure, figure, occurrences)
PATTERNS = [
    ("site/index.html", r"(\d[\d,]*) benchmark rows", "rows", 1),
    ("site/benchmarks.html", r"(\d[\d,]*) benchmark rows", "rows", 4),
    ("site/benchmarks.html", r'"dateModified": "([^"]*)"', "measured-at", 1),
    ("site/llms.txt", r"Benchmark explorer \((\d[\d,]*) rows", "rows", 1),
    ("site/llms.txt", r"(?ms)^(## Verified Benchmark Highlights.*?)\n\n(?=## )", "llms-highlights", 1),
]
# Markers each file must keep, so that deleting one cannot leave a figure unchecked.
REQUIRED_MARKERS = {
    "README.md": {"readme-examples", "rows"},
    "site/index.html": {"site-examples", "rows", "log.fewer-tokens", "log.bykit.tokens", "log.other.tokens",
                        "log.bykit.time", "log.other.time", "scripts.less-cpu", "scripts.less-memory",
                        "scripts.pairs", "trace.less-time", "trace.fewer-tokens", "startup"},
}
FILES = ["README.md", "site/index.html", "site/benchmarks.html", "site/llms.txt", "docs/benchmarks.md"]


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
    """The 'Tool by tool' overview of site/benchmarks.js for one platform and rival tool: per workload
    and scale, the complete Bykit row with the fewest tokens against each complete row of that tool."""
    groups = {}
    for row in rows:
        groups.setdefault((row.get("platform"), row["suite"], row["workload"], row["scale"]), []).append(row)
    pairs = []
    for (group_platform, *_), group in groups.items():
        bykits = [r for r in group if r["tool"] == "bykit"]
        if group_platform != platform or not bykits:
            continue
        complete = [r for r in bykits if r["status"] == "complete"]
        base = min(complete or bykits, key=lambda r: r["tokens"] if r["tokens"] is not None else math.inf)
        pairs += [(base, r) for r in group if r["tool"] == tool and base["status"] == r["status"] == "complete"]
    return pairs


def figures(data):
    rows = data["rows"]
    values = {"rows": f"{len(rows):,}", "measured-at": data["measuredAt"]}
    picked = {}
    for name, (platform, suite, workload, scale, bykit_variant, other_variant) in COMPARISONS.items():
        pair = picked[name] = [pick(rows, platform, suite, workload, scale, v) for v in (bykit_variant, other_variant)]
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
        values[f"{name}.less-time"] = saving(ratio(*pair, "medianMs"))
    for name, why, holds in CLAIMS:
        if not holds(*picked[name]):
            raise HeadlineError(f"no longer true: {why}")
    *where, variant = STARTUP
    values["startup"] = integer(pick(rows, *where, variant, complete=False)["medianMs"])
    pairs = script_pairs(rows, *SCRIPTS)
    values["scripts.pairs"] = str(len(pairs))
    for metric, key in (("cpuMs", "cpu"), ("peakMb", "memory")):
        ratios = [r for r in (ratio(a, b, metric) for a, b in pairs) if r is not None]
        if not ratios or len(ratios) != len(pairs):  # the text gives one task count for CPU and memory
            raise HeadlineError(f"{len(ratios)} of {len(pairs)} {SCRIPTS} pairs have a {metric} ratio")
        median = statistics.median(ratios)
        values[f"scripts.{key}-ratio"] = str(fixed(median, 1))
        values[f"scripts.less-{key}"] = saving(median)
    values["readme-examples"] = readme_examples(values)
    values["site-examples"] = site_examples(values)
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


PILL = '<span class="gain-pill">{}</span>'


def site_examples(values):
    lines = []
    for task, tool, name, notes in SITE_EXAMPLES:
        pills = [fill(f"{{{name}.{key}}} {words}", values)
                 for key, words in (("fewer-tokens", "fewer tokens"), ("less-time", "less time"))
                 if values[f"{name}.{key}"] is not None] + notes
        if not pills:
            raise HeadlineError(f"{name}: Bykit no longer uses fewer tokens or less time; the row has no result")
        side = lambda s: fill(f"{{{name}.{s}.time}}, {{{name}.{s}.cpu}} CPU, {{{name}.{s}.memory}}", values)
        lines.append(
            f'<tr role="row"><th scope="row" role="rowheader">{task}</th>'
            f'<td role="cell">{tool} <small>{value(values, name + ".other.tokens")} tokens, {side("other")}</small></td>'
            f'<td role="cell"><span class="mobile-label" aria-hidden="true">Bykit</span>'
            f'{value(values, name + ".bykit.tokens")} tokens <small>{side("bykit")}</small></td>'
            f'<td role="cell">{" ".join(PILL.format(pill) for pill in pills)}</td></tr>')
    return lines


# ------------------------------------------------------------------ rewriting the pages
def render(text, path, values):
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
    values = figures(json.loads((root / data_path).read_bytes()))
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
