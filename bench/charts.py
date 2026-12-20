#!/usr/bin/env python3
"""Charts for the README, drawn only from the benchmark JSON files. Standard library only.

    python bench/charts.py --windows DIR [--linux DIR] --out assets

DIR holds compare-windows.json, rivals-windows.json and ab-windows.json. For Linux: the same names
with `linux`, or the names linux.sh writes (compare-linux-docker.json,
compare-rivals-linux-docker.json, ab-linux-docker.json). A missing file means a missing chart,
never an estimate. Output: per platform up to seven charts as NAME-PLATFORM-light.svg and
-dark.svg: two short ones for the README (the summary, then scripts) and the detailed charts. The
README Markdown goes to stdout (per platform the two short charts, each below a sentence that says
what it compares, then the rest in <details>); everything left out goes to stderr.
Exit code: 0 = every requested file became its chart(s), 1 = something was refused or missing.

The summary has one task per kind of work, from the fixed list SUMMARY; the rule for that list is
written there. Each row compares bykit's `base` arm with the lowest complete arm of any other tool
in the compare and rivals files, so both are needed, with the same version, commit, label, system
and workspace size. Every row is a small chart of its own: two bars from zero on a linear scale,
the longer one at full width, so bars can be compared only within a row. The headline, the
percentages and the number of losses in all tasks are worked out from the data. It has no times:
they depend on the machine, are noisy (see TIE) and would need a second chart. They stay in the
detailed charts.

The scripts chart looks the same but asks another question: what if the agent writes a script, as
in the README's "Why" table? It has every task in the compare file that does the work of a row of
that table, and compares bykit's `base` arm with the lowest complete script of the kind the row
counts (SCRIPTS has the rules, and the reason for every row). Better ordinary tools are in the other
charts; a note worked out from the data says how the same tasks end against them. A script with a
wrong or incomplete answer gets no bar. If no script is complete, its task is not a win or a loss.

The next three paragraphs are about the detailed charts, the last one is about all charts.

Which rows: every task the benchmarks measure, in the order of their reports. TASKS lists them, so
the choice never depends on the result. compare.py and compare_rivals.py run most tasks on a
small and a large workspace; the charts use the largest one in the file.

Which arms: every arm whose answer passed the correctness check, at the same size. Arms that
failed it, or hung, have no mark (a wrong short answer must not look like a win). They are counted
below the chart, and a row says so when a tool has no complete answer at all. An unknown
correctness text counts as failed. The numbers in a row are bykit's and the lowest one of the
others (for RTK and agent-browser: the lowest one of each). Bykit's is always the arm the reports
mark as `base` (the first complete bykit arm), even when another bykit arm is lower: bykit gets one
try, the others their best one. Times within TIE of each other are a tie.

Why dots on a log scale: tokens and times differ by a factor of up to 10,000 between tasks. Bars
must start at zero, which a log scale does not have, and on a linear scale most tasks would
shrink to nothing. Old against new bykit (ab.py) is one linear scale, in percent of the old
version's median. It has no zero, so there are no bars either: dots, with the spread.

Windows and Linux never share a chart, and a Linux chart is only drawn when its file carries the
label that says not to compare the two. --draft marks every chart as a draft and refuses to write
into the repo; results whose label or commit says "smoke", "draft", "provisional" or "worthless" are
always treated as drafts.
"""
import argparse
import json
import math
import re
import sys
from html import escape
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import benchenv as E  # noqa: E402  (only its check for personal data)

TIE = 0.05  # times this close count as equal; tokens are exact, so only equal counts are a tie
DRAFT_WORDS = re.compile(r"(?i)smoke|draft|provisional|worthless")
LINUX_LABEL = ("in docker", "not bare metal", "never with the windows rows")  # parts linux.sh always writes
FILES = {"compare": ("compare-{p}.json", "compare-{p}-docker.json"),
         "rivals": ("rivals-{p}.json", "compare-rivals-{p}-docker.json"),
         "ab": ("ab-{p}.json", "ab-{p}-docker.json")}

# ------------------------------------------------------------------ the rows
READ, CHANGE, TEST, PROC, SEARCH, RUNNERS, BROWSER, WARM = (
    "Reading code and data", "Changing files", "Tests and changes", "Processes and the browser",
    "Reading and changes", "Test runners and linters", "Browser tasks", "One call on a page that is already open")
_run = ("bykit run --", "raw output", "| tail -40", "| grep -E 'FAIL|Error'")
_net = ("bykit page (1 call)", "agent-browser (4 calls)", "agent-browser batch (1 call)")
# (heading, section in the JSON, name, its arms). Names are the report's table titles without the
# numbers in them: the JSON has no titles, and a number typed here could go out of date. Sections
# that hold several tables have no separators, so their arms tell the tables apart.
TASKS = {"compare": [
    (READ, "find", "Search a repo: every useTranslation", (
        "bykit find (page 1)", "bykit find --all", "rg -n", "git grep -n", "grep -rn (excl. .git)",
        "grep -rn (excl. .git, node_modules)")),
    (READ, "outline", "Understand a file: its declarations", (
        "bykit read --outline", "bykit read --outline --all", "cat", "grep -nE declarations", "rg -n declarations")),
    (READ, "symbol", "Read one method of that file", (
        "bykit read --symbol", "sed -n method", "python script")),
    (READ, "json", "Read scripts from package.json", ("bykit json", "cat", "jq", "python -c", "node -e")),
    (READ, "missing", "Keys missing in de.json", ("bykit json --missing-in", "python script", "node -e")),
    (READ, "sql", "SQLite: latest sessions", ("bykit sql", "sqlite3 -readonly", "python script")),
    (READ, "sql", "SQLite: tables with row counts", (
        "bykit sql (no query)", "sqlite3 .tables + count (2 calls)", "python script")),
    (CHANGE, "edit", "Edit files: the benchmark edit tasks", (
        "bykit edit (raw patch)", "bykit edit (JSON plan)", "python heredoc", "node script", "native Edit tool (sim)")),
    (CHANGE, "config", "Change one nested value in a YAML file", (
        "bykit json --set", "python PyYAML script", "python regex script")),
    (CHANGE, "config", "Change one nested value in a TOML file", (
        "bykit json --set", "python tomllib + tomli_w script", "python tomlkit script", "python regex script")),
    (CHANGE, "set_each", "Add one key to every locale file", ("bykit json --set-each", "python script", "node -e")),
    (CHANGE, "replace", "Rename useTranslation → useT", (
        "bykit replace --apply", "python script", "grep -rl | xargs sed -i", "rg -l | xargs sed -i",
        "rg -l --path-separator // | xargs sed -i")),
    (TEST, "diff", "Per-file line counts", ("bykit diff --all", "git diff --numstat")),
    (TEST, "diff", "One unified patch", ("bykit diff --file", "git diff --")),
    (TEST, "run", "Failing test suite: different failures", _run),
    (TEST, "run_similar", "Failing test suite: same message", _run),
    (PROC, "port", "Who is listening on a port?", (
        "bykit port", "PowerShell Get-NetTCPConnection", "netstat -ano | findstr", "lsof -i")),
    (PROC, "port", "Free a port", ("bykit port --kill", "PowerShell Stop-Process", "lsof -t | xargs kill")),
    (PROC, "serve", "Serve a fixture directory", (
        "bykit serve", "python -m http.server", "node inline server")),
    (PROC, "wait", "Wait until a server answers", (
        "bykit wait URL", "curl loop (0.5 s)", "curl loop (0.1 s)", "python polling script (0.2 s)",
        "python polling script (0.1 s)")),
    (PROC, "browser", "Screenshot one element: 2 themes × 2 widths", ("bykit shot URL", "Python Playwright script")),
    (PROC, "browser", "Probe a page: click, text, console errors", (
        "bykit page --click --text --console", "Python Playwright script")),
], "rivals": [
    (SEARCH, "search", "Search: every useTranslation", (
        "bykit find (page 1)", "bykit find --all", "rtk rg -n", "rtk grep -rn", "rtk grep -rn (excl. node_modules)",
        "rg -n (no wrapper)")),
    (SEARCH, "outline", "Understand a file: its declarations", (
        "bykit read --outline", "bykit read --outline --all", "rtk read -m 100", "rtk read --level aggressive",
        "rtk read (default)")),
    (SEARCH, "json", "Read scripts from package.json", (
        "bykit json package.json scripts", "rtk json package.json", "rtk json --keys-only")),
    (SEARCH, "diff", "Per-file line counts", ("bykit diff --all", "git diff --numstat", "rtk git diff --numstat")),
    (SEARCH, "diff", "One unified patch", ("bykit diff --file", "git diff --", "rtk git diff --")),
    (RUNNERS, "run", "Generic test output, not a known runner", (
        "bykit run --", "rtk test", "rtk err", "rtk summary", "raw output")),
    (RUNNERS, "runners", "Real pytest suite", ("bykit run -- pytest", "rtk pytest", "raw pytest")),
    (RUNNERS, "runners", "Real cargo test suite", ("bykit run -- cargo test", "rtk cargo test", "raw cargo test")),
    (RUNNERS, "runners", "TypeScript: tsrs", ("bykit run -- tsrs", "raw tsrs")),
    (RUNNERS, "runners", "TypeScript: tsc", ("bykit run -- tsc", "rtk tsc", "raw tsc")),
    (RUNNERS, "runners", "ESLint", ("bykit run -- eslint", "rtk lint eslint", "raw eslint")),
    (RUNNERS, "runners", "Vitest", ("bykit run -- vitest", "rtk vitest", "raw vitest")),
    (RUNNERS, "runners", "jest through npm test", (
        "bykit run -- npm test", "rtk npm test", "rtk test npm test", "rtk jest", "raw npm test")),
    (BROWSER, "browser", "Screenshot one element: 2 themes × 2 widths", (
        "bykit shot URL (1 call)", "agent-browser (12 calls)", "agent-browser batch (1 call)")),
    (BROWSER, "browser", "Probe a page: click, text, console errors", (
        "bykit page (1 call)", "bykit page --session (2 calls)", "agent-browser (6 calls)",
        "agent-browser batch (1 call)", "agent-browser read (1 call)")),
    (BROWSER, "browser", "Network: page requests and failures", _net),
    (BROWSER, "browser", "Accessibility tree of the whole page", _net),
    (BROWSER, "browser", "Accessibility tree of one form", _net),
]}
# The rows of the summary chart: one task per kind of work, in the order of the reports. Chosen by a
# rule, without looking at any measured result, so it must not be edited because of one:
#   1. The three kinds of inline script agents write most often (README, "Why", sorted by calls).
#      A kind with several actions gives the first one its README row names.
#   2. Four kinds that need no script, so that table does not count them: searching, reading code,
#      seeing changes and running tests. Each gives the first task of its kind in compare.py's report.
# Everything else (locale files, SQLite, servers, ports, screenshots...) is in the detailed charts.
# (short name, task in compare.py, the same task in compare_rivals.py). Both scripts give such a pair
# the same input (gen_workspace, change_files, make_site, the same test output) and the same checks.
SUMMARY = (
    # rule 2: searching; the first search task
    ("Search a repo", "Search a repo: every useTranslation", "Search: every useTranslation"),
    # rule 2: reading code; "Understand a file" comes before "Read one method" in the report
    ("Outline a file", "Understand a file: its declarations", "Understand a file: its declarations"),
    # rule 1: "Read or update JSON", 1,790 calls, third; "read" is named first
    ("Read JSON values", "Read scripts from package.json", "Read scripts from package.json"),
    # rule 1: "Edit a file", 12,827 calls, first; compare_rivals.py has no edit task
    ("Edit files", "Edit files: the benchmark edit tasks", None),
    # rule 2: seeing changes; the only diff task
    ("Per-file line counts", "Per-file line counts", "Per-file line counts"),
    # rule 2: running tests; "different failures" comes before "same message" in the report
    ("Run failing tests", "Failing test suite: different failures", "Generic test output, not a known runner"),
    # rule 1: "Drive a browser", 2,102 calls, second; "probe a page" is named before "take screenshots"
    ("Check a web page", "Probe a page: click, text, console errors", "Probe a page: click, text, console errors"),
)
# The rows of the scripts chart. Fixed by what the README's "Why" table and compare.py's scripts say,
# never by a measured result, so it must not be edited because of one:
#   1. Every row of that table, in its order, gives every compare.py task that does the work the row
#      names, on the kind of file it names, in the order of the report. No task is dropped to keep
#      the chart short: one task per row would hide results.
#   2. The other side is only the kind of script that table counts: code the agent writes
#      (`python -`, `python -c`, `node -e`, a heredoc). Ports are the one exception: that row says
#      "the commands differ by OS", so there it is the shell commands of that system. Tools that need
#      no such code are not scripts: jq, sqlite3, sed, the agent's own edit tool, and
#      `python -m http.server`, which starts a finished server instead of writing one.
#   3. Of the scripts listed for a task, the lowest complete one is drawn. All of them must have run
#      on that platform; otherwise the best one is unknown and the task is not compared.
# Tasks that have a script but belong to no row: reading one method, waiting for a server, and the
# YAML and TOML edits. The scripts are compare.py's own examples, not scripts from the transcripts.
# (row, reason, its tasks, what is not measured). A task: short name, task in compare.py, its scripts
# (one tuple for every platform, or one per platform), what its "n/m" correctness cell counts.
SCRIPTS = (
    ("Edit a file",
     "read, replace and write files. A rename does the same in many files; the README says each command "
     "exists because of one of these rows, and no other row fits `replace`",
     (("Edit files", "Edit files: the benchmark edit tasks", ("python heredoc", "node script"), "edits correct"),
      ("Rename across files", "Rename useTranslation → useT", ("python script",), "")), ""),
    ("Drive a browser", "the row names both tasks: probe a page, take screenshots",
     (("Take screenshots", "Screenshot one element: 2 themes × 2 widths", ("Python Playwright script",), "screenshots"),
      ("Check a web page", "Probe a page: click, text, console errors", ("Python Playwright script",), "")), ""),
    ("Read or update JSON",
     "only reading has a task. The YAML and TOML edits are not JSON, and locale files have their own row",
     (("Read JSON values", "Read scripts from package.json", ("python -c", "node -e"), ""),),
     "JSON updates (except locales)"),
    ("Locale work", "the row names both tasks: add a key, find missing keys",
     (("Find missing keys", "Keys missing in de.json", ("python script", "node -e"), ""),
      ("Add a locale key", "Add one key to every locale file", ("python script", "node -e"), "files correct")), ""),
    ("Query an SQLite database read-only", "both SQLite tasks only read",
     (("Query SQLite rows", "SQLite: latest sessions", ("python script",), ""),
      ("Count SQLite rows", "SQLite: tables with row counts", ("python script",), "")), ""),
    ("Write a server for a test fixture", "the only task that starts a server; its one written server is the Node one",
     (("Serve test files", "Serve a fixture directory", ("node inline server",), ""),), ""),
    ("PIL/numpy image crops and comparisons", "compare.py has no image task", (), "image crops"),
    ("Find and kill the process holding a port",
     "one task finds the process, the other also kills it. netstat is one more shell command that finds it",
     (("Who uses a port", "Who is listening on a port?",
       {"windows": ("PowerShell Get-NetTCPConnection", "netstat -ano | findstr"), "linux": ("lsof -i",)}, ""),
      ("Free a port", "Free a port",
       {"windows": ("PowerShell Stop-Process",), "linux": ("lsof -t | xargs kill",)}, "ports freed")), ""),
)
SAME = 0.05  # the two files may differ by this much in bykit's own tokens for one task (paths, times)
WARM_CALLS = ("get text body", "console", "screenshot #card")
SCENARIOS = ("diff", "find", "page", "shot", "session", "session-click")  # ab.py's order
# Sections stored once; all others are stored per workspace size.
TOP = {"edit", "config", "port", "serve", "wait"}

# ------------------------------------------------------------------ looks
# Marks: slots 1-3 of the dataviz reference palette (the only ones that stay apart in every pair),
# plus its secondary grey for tools that are not agent tools. One colour and one shape per tool.
THEMES = {
    "light": dict(bg="#ffffff", border="#d0d7de", ink="#191919", soft="#666666", grid="#e7e7e7", axis="#c2c2c2",
                  bykit="#257de0", rtk="#f47230", ab="#00b894", other="#666666", draft="#dc3c3d"),
    "dark": dict(bg="#0d1117", border="#30363d", ink="#efefef", soft="#9c9c9c", grid="#303030", axis="#474747",
                 bykit="#338ced", rtk="#e76624", ab="#00a888", other="#9c9c9c", draft="#eb6263")}
TOOLS = ("bykit", "rtk", "ab", "other")  # the order of the lanes, top to bottom
FONT = "-apple-system,BlinkMacSystemFont,'Segoe UI','Noto Sans',Helvetica,Arial,sans-serif"
W = 720  # drawn and shown at this width; a README is about 830 px wide, a phone about 360
PAD = 24
LABEL, X0, X1 = 48, 350, 668  # lane labels, and the plot with room for half a tick label on both sides
NAME, TEXT, SMALL = 19, 18, 17  # at 360 px wide: 9.5, 9 and 8.5 px
LANE = 21
# The summary is one layout for laptops and phones. A separate phone version would need
# media="(prefers-color-scheme: dark) and (max-width: ...)". GitHub's Markdown keeps that, but for
# readers who chose a light or dark theme, its themed-picture script replaces the whole media value
# of that theme's sources, so the width part is lost (checked in November 2026).
SW, STEXT, SBIG = 640, 18, 22  # drawn and shown at 640 px; the smallest text is 10.1 px on a 360 px screen
SLINE, SROOM, SMARK, SBAR = 21, 229, 265, 278  # height of a lane, width of the names, x of the marks and the zero line


class Refused(Exception):
    """This file (or chart) cannot be drawn honestly; the message says why."""


class Log:
    """What was left out, on stderr; `bad` makes the exit code 1."""

    def __init__(self):
        self.bad = False

    def note(self, text):
        print("left out: " + text, file=sys.stderr)

    def problem(self, text):
        self.bad = True
        print("problem: " + text, file=sys.stderr)


# ------------------------------------------------------------------ reading the results
def number(v, low=0):
    """A usable number above `low`: not NaN, infinite, a bool, or too large to be a measurement."""
    return isinstance(v, (int, float)) and not isinstance(v, bool) and low < v < 1e18


def complete(cell):
    """The correctness cells that mean "nothing is missing". Any other text counts as incomplete."""
    cell = cell.strip() if isinstance(cell, str) else ""
    if re.fullmatch(r"100%( \(no damage\)| files named)?|all files identical|PID found|200 OK", cell):
        return True
    m = re.fullmatch(r"(?:freed )?(\d+)/(\d+)(?: files| PNGs| runs)?", cell)
    return bool(m) and m.group(1) == m.group(2) and int(m.group(1)) > 0


def tool(arm):
    return "bykit" if re.match(r"bykit\b", arm) else "rtk" if re.match(r"rtk\b", arm) else \
        "ab" if re.match(r"agent-browser\b", arm) else "other"


def clean(text):
    """Without the characters XML does not allow."""
    return re.sub(r"[\x00-\x1f\x7f-\x9f\ud800-\udfff\ufffe\uffff]", " ", text)


def clip(text, n):
    text = " ".join(str(text).split())
    return text if len(text) <= n else text[:n - 1].rstrip() + "…"


def find_file(folder, kind, platform, log):
    found = [p for f in FILES[kind] if (p := folder / f.format(p=platform)).is_file()]
    if not found:
        log.problem(f"{platform}: no {FILES[kind][0].format(p=platform)} in the folder: its charts are not drawn")
    elif len(found) > 1:
        log.problem(f"{platform}: both {' and '.join(p.name for p in found)} exist: remove one")
    return found[0] if len(found) == 1 else None


def load(path, platform):
    try:
        data = json.loads(path.read_bytes().decode("utf-8"))
    except (OSError, ValueError, RecursionError) as e:
        raise Refused(f"{path.name} is not readable JSON ({type(e).__name__})") from None
    env = data.get("environment") if isinstance(data, dict) else None
    if not isinstance(env, dict):
        raise Refused(f"{path.name} has no recorded environment")
    label, system = str(env.get("label") or "").strip(), str(env.get("os") or "")
    if not label:
        raise Refused(f"{path.name} has no label (run the benchmark with --label)")
    if (platform == "windows") != system.startswith("Windows"):
        raise Refused(f"{path.name} says it ran on {system or 'an unknown system'}, not on {platform}")
    if platform == "linux" and not all(part in label.lower() for part in LINUX_LABEL):
        raise Refused(f"{path.name} does not carry the required Docker label (see linux.sh)")
    return data, dict(env, label=label, os=system)


def read_task(heading, name, arms, rows, where, log):
    """One task: {arm: row} -> dict with usable arms and what is wrong with the others."""
    task = dict(heading=heading, name=name, arms=[], bad=[], cells={})
    for arm in arms:
        if arm not in rows:
            log.note(f"{where}: no row for `{arm}`")
    for arm, r in rows.items():
        if arm not in arms:
            log.note(f"{where}: `{arm}` is new to charts.py; it is drawn, but add it to TASKS")
        if "skipped" in r:
            why = str(r["skipped"])
            if not why.startswith("skipped"):
                task["bad"].append(arm)
            log.note(f"{where}: `{arm}`: {clip(why, 160)}")
            continue
        task["cells"][arm] = r.get("correct")
        if not r.get("eligible"):
            log.note(f"{where}: {arm} has no verified matching output. See the raw report.")
            continue
        if not complete(r.get("correct")):
            cell = clip(r.get("correct") or "not checked", 60)
            task["bad"].append(arm)
            log.note(f"{where}: `{arm}` has no mark, its answer is not complete ({cell})")
            continue
        tokens, secs = r.get("total"), r.get("median")
        parts = (r.get("written"), r.get("output"))
        if not (number(tokens) and all(isinstance(v, int) and not isinstance(v, bool) and v >= 0 for v in parts)
                and sum(parts) == tokens):
            log.note(f"{where}: `{arm}`: its token total is missing or does not add up")
            tokens = None
        if not number(secs):
            log.note(f"{where}: `{arm}`: no time")
            secs = None
        task["arms"].append(dict(name=arm, tool=tool(arm), base=r.get("base") is True, tokens=tokens,
                                 time=secs * 1000 if secs else None))
    return task


def split_tables(rows):
    """A section with several tables: each table starts with its bykit arm(s)."""
    tables, before = [], None
    for r in rows:
        ours = tool(r["arm"]) == "bykit"
        if not tables or (ours and before is False):
            tables.append([])
        tables[-1].append(r)
        before = ours
    return tables


def read_tasks(kind, data, source, log):
    """(tasks, names of missing tasks, workspace). A table that can't be identified is left out."""
    scale = next((s for s in ("large", "small") if isinstance(data.get(s), dict)), None)
    specs, tasks, missing = TASKS[kind], [], []
    for key in data:
        if key not in TOP | {"environment", "small", "large", "browser"}:
            log.note(f"{source}: section `{key}` is new to charts.py")
    sections = dict(data.get(scale) or {}, **{k: data[k] for k in data if k not in ("environment", "small", "large")})
    for key in sections:
        if key not in {s[1] for s in specs}:
            log.note(f"{source}: section `{key}` has no chart rows")
    found = {}  # index in specs -> {arm: row}
    for section in dict.fromkeys(s[1] for s in specs):
        wanted = [i for i, s in enumerate(specs) if s[1] == section]
        raw = sections.get(section)
        raw = raw if isinstance(raw, list) else []
        rows = [r for r in raw if isinstance(r, dict) and isinstance(r.get("arm"), str)]
        if len(rows) + sum(isinstance(r, dict) and "call" in r for r in raw) != len(raw):
            log.note(f"{source}: section `{section}`: some rows have no arm name, so the whole section is left out")
            continue
        if section == "diff":
            # File lists have no Bykit command. Do not fold them into a summary.
            rows = [dict(r, arm=re.sub(r" (--file|--) src/\S+( --all)?$", r" \1", r["arm"]))
                    for r in rows if "--name-only" not in r["arm"]]
        for table in split_tables(rows) if len(wanted) > 1 else [rows] if rows else []:
            names = [r["arm"] for r in table]
            if names == ["all browser rows"]:
                log.note(f"{source}: section `{section}`: {clip(table[0].get('skipped', ''), 160)}")
                continue
            # several tables per section: every arm must belong to the task, or two tables got mixed up
            fits = [i for i in wanted if len(wanted) == 1 or (names[0] == specs[i][3][0] and set(names) <= set(specs[i][3]))]
            best = max((len(set(specs[i][3]) & set(names)) for i in fits), default=0)
            fits = [i for i in fits if len(set(specs[i][3]) & set(names)) == best]
            if len(set(names)) != len(names) or not fits:
                log.note(f"{source}: section `{section}`: can't tell which task the rows from `{names[0]}` belong to")
                continue
            found.setdefault(tuple(fits), []).append(table)
    placed = {}
    for fits, tables in found.items():
        if len(fits) != len(tables):  # tables with the same arms are told apart only by their order
            log.note(f"{source}: {len(tables)} table(s) could be any of {len(fits)} tasks: none of them is drawn")
            continue
        placed.update({i: {r["arm"]: r for r in t} for i, t in zip(fits, tables)})
    for i, (heading, _, name, arms) in enumerate(specs):
        if i not in placed:
            missing.append(name)
            continue
        t = read_task(heading, name, arms, placed[i], f"{source}: {name}", log)
        why = placed[i].get("rtk jest", {}).get("skipped", "")
        if name.startswith("jest") and "jest not installed" in str(why):
            t["name"] += " (recorded log, not a real run)"
            for a in t["arms"]:
                a["time"] = None
            t["replayed"] = True
            log.note(f"{source}: jest was replayed from a recorded log, so its times are not drawn")
        tasks.append(t)
    if kind == "rivals":
        warm = {r["call"]: r for r in sections.get("browser") or []
                if isinstance(r, dict) and r.get("eligible") and isinstance(r.get("call"), str)}
        for name in dict.fromkeys((*WARM_CALLS, *warm)):
            if name not in warm:
                missing.append(name)
                continue
            t = dict(heading=WARM, name=clip(name, 100), arms=[], bad=[], warm=True)
            for arm, v in (("bykit --session", warm[name].get("bykit")), ("agent-browser", warm[name].get("agent_browser"))):
                if number(v):
                    t["arms"].append(dict(name=arm, tool=tool(arm), base=arm.startswith("bykit"), tokens=None, time=v * 1000))
                else:
                    if not (isinstance(v, str) and v.startswith("skipped")):
                        t["bad"].append(arm)
                    log.note(f"{source}: {name}: `{arm}`: {clip(v, 160) if isinstance(v, str) else 'no time'}")
            tasks.append(t)
    for name in missing:
        log.note(f"{source}: no usable results for `{name}`")
    return tasks, missing, scale


# ------------------------------------------------------------------ numbers as text
def show_ms(v):
    return f"{v:,.0f}" if v >= 100 else f"{v:.1f}" if v >= 0.1 else f"{v:.2g}"


def show_tick(v):
    for size, unit in ((1e12, "T"), (1e9, "B"), (1e6, "M")):
        if v >= size:
            return f"{v / size:,.0f}{unit}" if v < 1e16 else f"{v:.0e}"
    return f"{v:,.0f}" if v >= 1 else f"{v:g}"


def verdict(task, metric):
    """(word, bykit arm, best other arm). Words: lower, tie, higher, alone, none, skipped."""
    ours = [a for a in task["arms"] if a["tool"] == "bykit"]
    rest = [a for a in task["arms"] if a["tool"] != "bykit" and a[metric] is not None]
    mine = next((a for a in ours if a["base"]), None)
    if mine and mine[metric] is None:  # not replaced by another bykit arm
        return "skipped", None, min(rest, key=lambda a: a[metric], default=None)
    best = min(rest, key=lambda a: a[metric], default=None)
    if not mine:
        wrong = any(tool(n) == "bykit" for n in task["bad"])
        return "none" if wrong else "skipped", None, best
    if not best:
        return "alone", mine, None
    a, b = mine[metric], best[metric]
    if a == b or (metric == "time" and abs(a - b) <= TIE * min(a, b)):
        return "tie", mine, best
    return "lower" if a < b else "higher", mine, best


WORDS = {"lower": "bykit lower", "tie": "Tie", "higher": "bykit higher", "alone": "Only bykit complete",
         "none": "No complete answer from bykit", "skipped": "No result for bykit"}
TITLES = {"bykit": "bykit", "rtk": "RTK", "ab": "agent-browser", "other": "plain command"}


# ------------------------------------------------------------------ drawing
# Advance widths of DejaVu Sans in 1/1000 em: about the widest font a browser may fall back to, so
# a line that fits here also fits in Segoe UI, San Francisco, Noto Sans or Arial.
WIDE = {c: w for chars, w in (
    ("ijlIJ'", 295), ("ft,. ()[]/|:;!\u00a0", 392), ("r-“”\"·", 430), ("csz", 550), ("FLkvxy", 592), ("w", 818),
    ("OQGD", 787), ("HNU", 752), ("M", 863), ("mW@%✕→…—", 1000)) for c in chars}


def width(text, size, bold=False):
    return sum(1000 if ord(c) >= 0x1100 else WIDE.get(c, 690 if c.isupper() else 636) for c in text) \
        * size / 1000 * (1.1 if bold else 1)


def wrap(text, size, room, bold=False):
    lines, line = [], ""
    for part in text.split(" "):  # not at a no-break space
        while width(part, size, bold) > room:  # one word wider than the line
            n = next(i for i in range(len(part), 0, -1) if i == 1 or width(part[:i], size, bold) <= room)
            if line:
                lines.append(line)
                line = ""
            lines.append(part[:n])
            part = part[n:]
        if line and width(line + " " + part, size, bold) > room:
            lines.append(line)
            line = part
        else:
            line = (line + " " + part).strip()
    return lines + [line] if line else lines


class Svg:
    """Elements plus the current height; every text line moves it down."""

    def __init__(self, colors, w=W):
        self.c, self.out, self.y, self.w = colors, [], PAD, w

    def add(self, s):
        self.out.append(s)

    def put(self, x, y, text, size=TEXT, color="ink", bold=False, anchor="start"):
        self.add(f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{self.c[color]}"'
                 + (' font-weight="600"' if bold else "") + (f' text-anchor="{anchor}"' if anchor != "start" else "")
                 + f">{escape(clean(text), quote=False)}</text>")

    def lines(self, text, size=TEXT, color="ink", bold=False, gap=1.32):
        for line in wrap(text, size, self.w - 2 * PAD, bold):
            self.y += size * gap
            self.put(PAD, self.y - size * 0.3, line, size, color, bold)

    def lane(self, who, text):
        """Mark (or ✕) and label of one lane; a long label wraps. Returns the height of the lane's middle."""
        mid = self.y + LANE / 2
        if who == "✕":
            self.put(PAD + 8, mid + 6, "✕", SMALL, anchor="middle")
        elif who:
            self.mark(who, PAD + 8, mid)
        rows = wrap(text, SMALL, X0 - 20 - LABEL)
        for i, row in enumerate(rows):
            self.put(LABEL, mid + 6 + i * 19, row, SMALL)
        self.y += LANE + max(0, len(rows) - 1) * 19
        return mid

    def line(self, x1, y1, x2, y2, color, w=1, opacity=1):
        self.add(f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" stroke="{self.c[color]}" stroke-width="{w}"'
                 + (f' opacity="{opacity}"' if opacity != 1 else "") + "/>")

    def mark(self, who, x, y):
        """Circle = bykit, square = RTK, triangle = agent-browser, diamond = everything else."""
        style = f'fill="{self.c[who]}" stroke="{self.c["bg"]}" stroke-width="2"'
        if who == "bykit":
            self.add(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="7.5" {style}/>')
        elif who == "rtk":
            self.add(f'<rect x="{x - 7:.1f}" y="{y - 7:.1f}" width="14" height="14" {style}/>')
        else:
            pts = [(0, -8.5), (8.5, 6.5), (-8.5, 6.5)] if who == "ab" else [(0, -8.5), (8.5, 0), (0, 8.5), (-8.5, 0)]
            self.add(f'<polygon points="{" ".join(f"{x + a:.1f},{y + b:.1f}" for a, b in pts)}" {style}/>')

    def bar(self, who, x, y, w, h):
        """A bar from the zero line: only its value end is rounded."""
        r = min(4, w, h / 2)
        self.add(f'<path d="M{x:.1f} {y:.1f}h{w - r:.2f}q{r:.2f} 0 {r:.2f} {r:.2f}v{h - 2 * r:.2f}'
                 f'q0 {r:.2f} {-r:.2f} {r:.2f}h{r - w:.2f}z" fill="{self.c[who]}"/>')

    def finish(self, title, desc, draft):
        h = math.ceil(self.y + PAD)
        c, body, W = self.c, list(self.out), self.w
        if draft:
            y = 260
            while y < h:
                body.append(f'<text x="{W / 2}" y="{y}" font-size="120" font-weight="700" fill="{c["draft"]}" opacity="0.16" '
                            f'text-anchor="middle" transform="rotate(-20 {W / 2} {y})">DRAFT</text>')
                y += 420
            title = "DRAFT. " + title
        return "\n".join([
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{h}" viewBox="0 0 {W} {h}" '
            f'role="img" aria-labelledby="t d" font-family="{FONT}">',
            f'<title id="t">{escape(clean(title))}</title>', f'<desc id="d">{escape(clean(desc))}</desc>',
            f'<rect x="0.5" y="0.5" width="{W - 1}" height="{h - 1}" rx="10" fill="{c["bg"]}" stroke="{c["border"]}"/>',
            *body, "</svg>", ""])


def head(s, title, label, lines, draft, size=26, strong=True):
    W = s.w
    if draft:
        s.add(f'<rect x="{PAD}" y="{s.y:.1f}" width="{W - 2 * PAD}" height="34" rx="6" fill="none" '
              f'stroke="{s.c["draft"]}" stroke-width="2"/>')
        s.put(W / 2, s.y + 24, "DRAFT: test run, not results", NAME, "ink", True, "middle")
        s.y += 42
    s.lines(title, size, bold=True, gap=1.25)
    s.y += 4
    s.lines(label, TEXT, bold=strong)
    for text in lines:
        s.y += 6
        s.lines(text, TEXT, "soft")


def legend(s, items):
    """Marks with names. Items wrap onto new lines; they are placed with the wide text guess."""
    x, W = PAD + 10, s.w
    s.y += 34
    for who, text in items:
        need = 22 + width(text, TEXT)
        if x > PAD + 10 and x + need > W - PAD:
            x, s.y = PAD + 10, s.y + 26
        if callable(who):
            who(x, s.y - 6)
        else:
            s.mark(who, x, s.y - 6)
        s.put(x + 16, s.y, text)
        x += need + 20
    s.y += 10


def footer(s, notes, size=SMALL, gap=1.32):
    s.y += 8
    s.line(PAD, s.y, s.w - PAD, s.y, "grid")
    for n in notes:
        s.y += 5
        s.lines(n, size, "soft", gap=gap)


def machine(env, *keys):
    """"bykit X.Y.Z · Windows 11 · AMD64 · commit abc"; a missing part says so."""
    parts = [str(env.get(k) or f"{k} version not recorded") for k in keys]
    return " · ".join(parts + [env["os"].split(",")[0], str(env.get("machine") or "architecture not recorded")]
                      + ([f"commit {env['commit']}"] if env.get("commit") else []))


TEXTS = {
    ("compare", "tokens"): ("tokens", "Tokens per task: bykit and the usual tools"),
    ("compare", "time"): ("time", "Time per task: bykit and the usual tools"),
    ("rivals", "tokens"): ("rivals-tokens", "Tokens: bykit, RTK and agent-browser"),
    ("rivals", "time"): ("rivals-time", "Time: bykit, RTK and agent-browser")}
LEGEND = {"compare": (("bykit", "bykit"), ("other", "other tools and scripts (number: the lowest)")),
          "rivals": (("bykit", "bykit"), ("rtk", "RTK"), ("ab", "agent-browser"), ("other", "plain command"))}


DETAILS = dict(TEXTS.values(), versions="Time per call: old bykit and new bykit", summary="Summary: tokens",
               scripts="Scripts: tokens")
# The charts that are never in <details>, and the sentence above each. The best other tools come first.
OPEN = {"summary": "Tokens for one task per kind of work, against **the best other tool**: the lowest complete\n"
                   "answer of any command, script, RTK or agent-browser.",
        "scripts": "Tokens for every measured task from the [table above](#why-what-agents-were-actually-doing),\n"
                   "against **the kind of script agents usually write** (the benchmark's own examples)."}
PLATFORMS = {"windows": "Windows", "linux": "Linux in Docker"}


def task_rows(tasks, metric):
    """(rows with their verdict, names of tasks without any result). Warm calls have no token counts."""
    rows, empty = [], []
    for t in tasks:
        if metric == "tokens" and t.get("warm") or metric == "time" and t.get("replayed"):
            continue
        v, mine, best = verdict(t, metric)
        if mine or best or t["bad"]:
            rows.append((t, v, mine, best))
        else:
            empty.append(t["name"])
    return rows, empty


def counted(rows, metric):
    n = {k: sum(v == k for _, v, _, _ in rows) for k in WORDS}
    fair = n["lower"] + n["tie"] + n["higher"]
    if metric == "tokens":
        s = f"bykit used fewer tokens in {n['lower']} of {fair} comparisons, the same number in {n['tie']}, and more in {n['higher']}."
    else:
        s = (f"bykit was faster in {n['lower']} of {fair} comparisons, about the same (within {TIE:.0%}) in {n['tie']}, "
             f"and slower in {n['higher']}.")
    s = f"Against the best complete answer of any other tool, {s}"
    for key, text in (("alone", "no other tool gave a complete answer that could be compared"),
                      ("none", "bykit gave no complete answer"), ("skipped", "bykit has no result")):
        if n[key]:
            s += f" In {n[key]} more {'task' if n[key] == 1 else 'tasks'}, {text}."
    return s


def alt_text(title, label, sentence, rows, metric, missing):
    show = show_ms if metric == "time" else lambda v: f"{v:,}"
    unit = " ms" if metric == "time" else " tokens"
    out = [f"{title}. {label}{'' if label.endswith('.') else '.'} Dot plot on a log scale. {sentence}"]
    for key in ("higher", "tie", "lower"):
        hits = [f"{t['name']} ({show(m[metric])} against {show(b[metric])}{unit} for {clip(b['name'], 60)})"
                for t, v, m, b in rows if v == key]
        if hits:
            out.append(f"{WORDS[key]}: " + "; ".join(hits) + ".")
    for key in ("alone", "none", "skipped"):
        hits = [t["name"] for t, v, _, _ in rows if v == key]
        if hits:
            out.append(f"{WORDS[key]}: " + "; ".join(hits) + ".")
    if missing:
        out.append("No usable results: " + "; ".join(missing) + ".")
    return " ".join(out)


def lanes(kind, t, mine, best, metric):
    """(tool, label, its arms sorted) for every tool that took part in this task."""
    show = (lambda v: f"{show_ms(v)}\u00a0ms") if metric == "time" else lambda v: f"{v:,}"
    out = []
    for g in TOOLS:
        arms = sorted((a for a in t["arms"] if a["tool"] == g and a[metric] is not None), key=lambda a: a[metric])
        name = "other tools" if kind == "compare" and g == "other" else TITLES[g]
        if mine and g == "bykit":
            out.append((g, f"bykit\u00a0{show(mine[metric])}", arms))
        elif arms and g != "bykit":
            shown = clip(best["name"], 60) if kind == "compare" else name
            out.append((g, f"{shown}\u00a0{show(arms[0][metric])}", arms))
        elif any(a["tool"] == g for a in t["arms"]):
            out.append((None, f"{name}: no {'time' if metric == 'time' else 'token count'}", []))
        elif any(tool(n) == g for n in t["bad"]):
            out.append(("✕", f"{name}: incomplete", []))
        elif g == "bykit":
            out.append((None, "bykit: no result", []))
    return out


def task_chart(kind, metric, tasks, missing, scale, env, source, theme, draft):
    rows, empty = task_rows(tasks, metric)
    values = [a[metric] for t, *_ in rows for a in t["arms"] if a[metric] is not None]
    if not values:
        raise Refused(f"{source}: no complete answer with a value for {metric}")
    if metric == "tokens":  # the warm calls only have times
        missing = [m for m in missing if m not in WARM_CALLS]
    missing = missing + empty
    _, title = TEXTS[kind, metric]
    sentence = counted(rows, metric)
    alt = alt_text(title, env["label"], sentence, rows, metric, missing)
    s = Svg(THEMES[theme])
    axis = "Total tokens" if metric == "tokens" else "Median time in ms"
    head(s, title, env["label"], [sentence], draft)
    present = {a["tool"] for t, *_ in rows for a in t["arms"] if a[metric] is not None}
    legend(s, [x for x in LEGEND[kind] if x[0] in present])

    lo, hi = math.floor(math.log10(min(values))), math.ceil(math.log10(max(values)))
    hi = max(hi, lo + 2)
    pos = lambda v: X0 + (math.log10(v) - lo) / (hi - lo) * (X1 - X0)
    step = math.ceil((hi - lo) / 12)
    decades = range(lo, hi + 1, step)
    every = math.ceil(76 / ((X1 - X0) / (hi - lo) * step))
    s.lines(f"{axis}, log scale: each grid line is {10 ** step:,} times the one before. Further left is better.", TEXT, "soft")

    def ticks(y):
        for d in decades[::every]:
            s.put(pos(10.0 ** d), y, show_tick(10.0 ** d), SMALL, "soft", anchor="middle")

    s.y += 30
    ticks(s.y)
    heading = None
    for t, _, mine, best in rows:
        if t["heading"] != heading:
            heading = t["heading"]
            s.y += 34
            s.put(PAD, s.y - 7, heading, SMALL, "soft", True)
            s.line(PAD, s.y, W - PAD, s.y, "axis")
        s.y += 6
        s.lines(clip(t["name"], 140), NAME, bold=True, gap=1.25)
        top, at = s.y, len(s.out)
        for g, label, arms in lanes(kind, t, mine, best, metric):
            mid = s.lane(g, label)
            if len(arms) > 1:
                s.line(pos(arms[0][metric]), mid, pos(arms[-1][metric]), mid, g, 2, 0.55)
            for a in reversed(arms):  # the lowest on top
                s.mark(g, pos(a[metric]), mid)
        grid = Svg(s.c)
        for d in decades:
            grid.line(pos(10.0 ** d), top, pos(10.0 ** d), s.y, "grid")
        s.out[at:at] = grid.out  # behind the marks
        s.y += 5
    s.y += 24
    ticks(s.y)
    s.y += 4
    wrong = {g: sum(tool(n) == g for t, *_ in rows for n in t["bad"]) for g in TOOLS}
    names = dict(TITLES, other="other") if kind == "compare" else TITLES
    count = ", ".join(f"{n} {names[g]}" for g, n in wrong.items() if n)
    notes = [machine(env, "bykit") + f". Source: {source}" + (f", {scale} workspace." if scale else "."),
             "Tokens: what the agent types (command or script) plus what it reads back, as counted by the benchmark."
             if metric == "tokens" else "Time: the median of the timed runs.",
             "Marks: every complete answer. Numbers: bykit's arm marked “base” in the reports, and the lowest "
             + ("other arm." if kind == "compare" else "arm of each other tool."),
             ("Not shown, no usable results: " + "; ".join(missing) + "." if missing else "Every task with results is shown.")
             + (f" Arms that failed the correctness check or did not finish, so not drawn: {count}." if count else "")]
    if metric == "time" and any(t.get("replayed") for t in tasks):
        notes.append("Not shown: jest through npm test. It replayed a recorded log, so its times are not jest's.")
    if any(t.get("warm") for t, *_ in rows):
        notes.append(f"{WARM}: checked only for exit code 0.")
    footer(s, notes)
    return s.finish(title, alt, draft), alt


# ------------------------------------------------------------------ the summary at the top of the README
def show_count(v):
    return f"{v:,}" if v < 1e7 else show_tick(v)


def change(mine, other):
    """bykit's tokens against the other tool's: ("−87%", "fewer"). Never rounded to 0% or −100%."""
    if mine == other:
        return "0%", "same"
    p = abs(mine - other) / other * 100
    full = 100 if mine < other else None
    d = next((d for d in range(7) if round(p, d) not in (0, full)), 7)
    text = f"{p:,.{d}f}" if p < 1e6 else show_tick(p)
    return ("−" if mine < other else "+") + text + "%", "fewer" if mine < other else "more"


def summary_rows(parts, log, where):
    """[(short name, verdict, bykit arm, best other arm, (text for a missing bar, one per lane))], one per SUMMARY row.

    The best other arm is the lowest complete one in both files. A task is not compared when a
    needed table is missing, when no RTK or agent-browser arm in it ran (bykit would look better
    just because a tool was not installed), or when the two files do not agree about bykit itself."""
    by = {k: {t["name"]: t for t in parts[k][0]} for k in ("compare", "rivals")}
    out = []
    for short, name, pair in SUMMARY:
        t, r = by["compare"].get(name), by["rivals"].get(pair) if pair else None
        why = "no result" if not t or pair and not r else ""
        if r and not why:
            ran = [a["tool"] for a in r["arms"] if a["tokens"] is not None] + [tool(n) for n in r["bad"]]
            a, b = verdict(t, "tokens")[1], verdict(r, "tokens")[1]
            if not {"rtk", "ab"} & set(ran):
                why = "a tool was not measured"
            elif (a is None) != (b is None) or a and abs(a["tokens"] - b["tokens"]) > SAME * min(a["tokens"], b["tokens"]):
                why = "the two files disagree"
            t = dict(t, arms=t["arms"] + [x for x in r["arms"] if x["tool"] != "bykit"], bad=t["bad"] + r["bad"])
        if why:
            log.note(f"{where}: {name}: no bars in the summary: {why}")
            out.append((short, "unclear", None, None, (why, "")))
            continue
        v, mine, best = verdict(t, "tokens")
        out.append((short, v, mine, best, ({"none": "bykit: no complete answer", "skipped": "bykit: no result"}.get(v, ""),
                                           "" if best else "no other complete answer")))
    return out


def summary_chart(rows, parts, env, names, theme, draft):
    n = {k: sum(v == k for _, v, *_ in rows) for k in (*WORDS, "unclear")}
    rest = len(rows) - n["lower"] - n["higher"] - n["tie"]
    if rest == len(rows):
        raise Refused(f"summary of {names}: no task can be compared")
    title = f"bykit: fewer tokens in {n['lower']} task{'s' * (n['lower'] != 1)}, more in {n['higher']}"
    sentence = (f"{len(rows)} tasks, each against the best other tool. Same in {n['tie']}"
                + (f", not compared in {rest}." if rest else "."))
    total = {}
    for kind in ("compare", "rivals"):
        verdicts = [v for _, v, _, _ in task_rows(parts[kind][0], "tokens")[0]]
        total[kind] = (verdicts.count("higher"), sum(v in ("lower", "tie", "higher") for v in verdicts))
    every = ("All tasks, in the detailed charts: bykit used more in {} of {} against usual tools, {} of {} against "
             "agent tools.").format(*total["compare"], *total["rivals"])
    return bar_chart(title, [sentence], rows, (("rtk", "RTK"), ("ab", "agent-browser"), ("other", "command or script")),
                     [every], ["Best: the lowest complete answer. Tokens: typed + read."],
                     env, parts["compare"][2], names, theme, draft)


def bar_chart(title, lines, rows, others, said, notes, env, scale, names, theme, draft):
    """A short chart: one small bar chart per row. `rows` are summary_rows' (a sixth item is a line
    below the name of a row without another arm), `others` is the legend without bykit. `said` and
    `notes` are the footer; `said` is in the alt text too."""
    rows = [(*r, "")[:6] for r in rows]
    facts = []
    for short, v, mine, best, why, more in rows:
        values = [f"{x['name'] if x is best else 'bykit'} {show_count(x['tokens'])} token{'s' * (x['tokens'] != 1)}"
                  for x in (mine, best) if x]
        if mine and best:
            p, word = change(mine["tokens"], best["tokens"])
            values.append(f"{p} ({word})")
        facts.append(f"{short}: " + ", ".join([*values, *filter(None, (more, *why))]) + ".")
    alt = " ".join([f"{title}. {env['label']}{'' if env['label'].endswith('.') else '.'} Bar chart, each task on its own "
                    "scale from zero.", *lines, *facts, *said])
    s = Svg(THEMES[theme], SW)
    s.y -= 8
    head(s, title, env["label"], lines, draft, 24, False)
    s.y -= 6
    present = {best["tool"] for _, _, _, best, *_ in rows if best}
    legend(s, [("bykit", "bykit"), *(x for x in others if x[0] in present)])
    s.lines("Shorter is better. Compare bars only within a task.", STEXT, "soft")
    s.y += 8
    both = [change(m["tokens"], b["tokens"]) for _, _, m, b, *_ in rows if m and b]
    right = max(max(width(p, SBIG, True), width(word, STEXT)) for p, word in both) + 14
    values = max(width(show_count(x["tokens"]), STEXT) for _, _, m, b, *_ in rows for x in (m, b) if x) + 8
    full = SW - PAD - right - values - SBAR
    for short, v, mine, best, why, more in rows:
        s.line(PAD, s.y, SW - PAD, s.y, "grid")
        s.y += 5
        top = s.y
        under = wrap(clip(best["name"] if best else more, 60), STEXT, SROOM)
        for i, row in enumerate([short, *under]):
            s.put(PAD, top + 16 + i * SLINE, row, STEXT, "soft" if i else "ink", not i)
        longest = max((x["tokens"] for x in (mine, best) if x), default=1)
        for i, x in enumerate((mine, best)):
            mid = top + 10 + i * SLINE
            if x:
                w = x["tokens"] / longest * full
                s.mark(x["tool"], SMARK, mid)
                s.bar(x["tool"], SBAR, mid - 7, w, 14)
                s.put(SBAR + w + 8, mid + 6, show_count(x["tokens"]), STEXT)
            elif why[i]:
                s.put(SBAR + 8, mid + 6, why[i], STEXT, "soft")
        if mine and best:
            p, word = change(mine["tokens"], best["tokens"])
            s.put(SW - PAD, top + 17, p, SBIG, "ink", True, "end")
            s.put(SW - PAD, top + 37, word, STEXT, "soft", anchor="end")
        s.line(SBAR, top + 1, SBAR, top + 2 * SLINE - 1, "axis")
        s.y = top + SLINE * max(2, 1 + len(under)) + 5
    s.y -= 4  # the last row already ends with a gap
    footer(s, [*said, *notes,
               machine(env, "bykit") + f". Source: {names}" + (f" ({scale} workspace)." if scale else ".")], STEXT, 1.22)
    s.y -= 8
    return s.finish(title, alt, draft), alt


def build_summary(parts, platform, log):
    """[] or the summary chart. Both files are needed: one alone would leave out some of the other tools."""
    where = f"{platform} summary"
    if set(parts) != {"compare", "rivals"}:
        log.problem(f"{where}: it needs the compare and the rivals results: not drawn")
        return []
    (_, _, scale, env, name, draft), (_, _, scale2, env2, name2, draft2) = parts["compare"], parts["rivals"]
    keys = ("bykit", "commit", "label", "os", "machine")
    if scale != scale2 or any(env.get(k) != env2.get(k) for k in keys):
        log.problem(f"{where}: {name} and {name2} do not have the same workspace size, version, commit, label and "
                    "system: not drawn")
        return []
    rows = summary_rows(parts, log, where)
    try:
        return [(f"summary-{platform}", {t: summary_chart(rows, parts, env, f"{name}, {name2}", t, draft or draft2)
                                         for t in THEMES})]
    except Refused as e:
        log.problem(f"{e}: not drawn")
        return []


# ------------------------------------------------------------------ bykit against the scripts agents write
def share(cell):
    """(right, all) from a correctness cell like "7/8 (1 EOL damage)", or None."""
    m = re.match(r"(?:freed )?(\d{1,6})/(\d{1,6})\b", cell.strip()) if isinstance(cell, str) else None
    right, total = map(int, m.groups()) if m else (0, 0)
    return (right, total) if 0 < total >= right else None


def script_rows(tasks, platform, log, where):
    """(rows for bar_chart, {short name: verdict against the best of all arms of that task}); see SCRIPTS."""
    by = {t["name"]: t for t in tasks}
    rows, any_tool = [], {}
    for short, name, scripts, counts in (x for _, _, found, _ in SCRIPTS for x in found):
        t = by.get(name)
        scripts = scripts[platform] if isinstance(scripts, dict) else scripts
        ran = {a["name"] for a in t["arms"] if a["tokens"] is not None} | set(t["bad"]) if t else set()
        why = "no result" if not t else "" if set(scripts) <= ran else "a script was not measured"
        if why:
            log.note(f"{where}: {name}: no bars: {why}")
            rows.append((short, "unclear", None, None, (why, "")))
            continue
        used = lambda arm: tool(arm) == "bykit" or arm in scripts
        v, mine, best = verdict(dict(t, arms=[a for a in t["arms"] if used(a["name"])],
                                     bad=[n for n in t["bad"] if used(n)]), "tokens")
        missing = more = ""
        if best:
            any_tool[short] = verdict(t, "tokens")[0]
        else:  # no script was right: the best checked share as text, never a bar
            shares = [share(t["cells"].get(n)) for n in scripts]
            known = all(x and x[0] < x[1] for x in shares)  # otherwise the best one is unknown
            right, total = max(shares, key=lambda x: x[0] / x[1]) if known else (0, 0)
            missing = f"script: {right} of {total} {counts or 'correct'}" if total else "script: no complete answer"
            ours = share(t["cells"].get(mine["name"])) if mine else None
            more = f"bykit: {ours[0]} of {ours[1]}" if total and ours else ""
        rows.append((short, v, mine, best, ({"none": "bykit: no complete answer", "skipped": "bykit: no result"}.get(v, ""),
                                            missing), more))
    return rows, any_tool


def scripts_chart(rows, any_tool, env, scale, name, theme, draft):
    won = {short: v for short, v, *_ in rows if v in ("lower", "tie", "higher")}
    if not won:
        raise Refused(f"scripts chart of {name}: no task can be compared")
    count = lambda verdicts, word: list(verdicts).count(word)
    fewer, rest = count(won.values(), "lower"), len(rows) - len(won)
    title = (f"bykit against agents' usual scripts: fewer tokens in {fewer} task{'s' * (fewer != 1)}, "
             f"more in {count(won.values(), 'higher')}")
    sentence = (f"{len(rows)} tasks, each against the best script. Same in {count(won.values(), 'tie')}"
                + (f", not compared in {rest}." if rest else "."))
    best = {short: any_tool[short] for short in won}
    differs = [short for short in won if best[short] != won[short]]
    said = [f"Against the best usual tool, script or not, bykit used more in {count(best.values(), 'higher')} of these "
            f"{len(won)} and the same in {count(best.values(), 'tie')}."
            + (f" The result changes for: {', '.join(differs)}." if differs else "")]
    left = [f"{short} ({why[0] or 'no complete script'})" for short, _, _, _, why, *_ in rows if short not in won]
    gaps = [gap for *_, gap in SCRIPTS if gap]
    if left:
        said.append(f"Not compared: {'; '.join(left)}.")
    if gaps:
        said.append(f"In the README's “Why” table, but not measured: {'; '.join(gaps)}.")
    said.append("The scripts are the benchmark's examples, not from the transcripts.")
    return bar_chart(title, [sentence, "Scripts only: the best other tools are in the summary chart."], rows,
                     (("other", "script"),), said, ["Best: the lowest complete answer. Tokens: typed + read."],
                     env, scale, name, theme, draft)


def build_scripts(parts, platform, log):
    """[] or the scripts chart. It needs only the compare results."""
    where = f"{platform} scripts chart"
    if "compare" not in parts:
        log.problem(f"{where}: it needs the compare results: not drawn")
        return []
    tasks, _, scale, env, name, draft = parts["compare"]
    rows, any_tool = script_rows(tasks, platform, log, where)
    try:
        return [(f"scripts-{platform}", {t: scripts_chart(rows, any_tool, env, scale, name, t, draft) for t in THEMES})]
    except Refused as e:
        log.problem(f"{e}: not drawn")
        return []


# ------------------------------------------------------------------ old bykit against new bykit
def read_ab(data, source, log):
    results = data.get("results") if isinstance(data.get("results"), dict) else {}
    rows, missing = [], []
    for name in dict.fromkeys((*SCENARIOS, *results)):
        r = results.get(name)
        if not isinstance(r, dict):
            missing.append(name)
            why = data["skipped"].get(name) if isinstance(data.get("skipped"), dict) else None
            log.note(f"{source}: scenario `{name}`: {clip(why, 160) if why else 'not in the results'}")
            continue
        if name not in SCENARIOS:
            log.note(f"{source}: scenario `{name}` is new to charts.py; it is drawn, but add it to SCENARIOS")
        title = clip(r.get("title") or name, 140)
        row = dict(title=title, bad=None)
        rows.append(row)
        sides = [r.get("old"), r.get("new")]
        d = r.get("difference")
        keys = ("min", "q1", "median", "q3", "p90")
        ok = all(isinstance(x, dict) and all(number(x.get(k)) for k in keys)
                 and x["min"] <= x["q1"] <= x["median"] <= x["q3"] for x in sides)
        ok = ok and isinstance(d, dict) and all(number(d.get(k), -1e18) for k in ("median", "low", "high")) and d["low"] <= d["high"]
        if r.get("match") is not True or not r.get("same_output", True):
            row["bad"] = "The two versions did not give the same output, so their times can't be compared."
            log.note(f"{source}: `{title}` has no marks: {clip(r.get('output') or 'no output check', 200)}")
        elif not ok:
            row["bad"] = "Times are missing or do not fit together."
            log.note(f"{source}: `{title}` has no marks: times are missing or do not fit together")
        else:
            row.update(old=sides[0], new=sides[1], diff=d)
            clear = d["low"] > 0 or d["high"] < 0
            row["word"] = ("new slower" if d["median"] > 0 else "new faster") if clear and d["median"] else "no clear difference"
    for n in data.get("notes") or []:
        print(f"note from {source}: {clip(n, 300)}", file=sys.stderr)
    return rows, missing


def ab_chart(rows, missing, data, env, source, theme, draft):
    drawn = [r for r in rows if not r["bad"]]
    if not drawn:
        raise Refused(f"{source}: no scenario with comparable times")
    title = "Time per call: old bykit and new bykit"
    versions = [str(env.get(k) or f"{k}: version not recorded") for k in ("bykit old", "bykit new")]
    n = lambda w: sum(r["word"] == w for r in drawn)
    sentence = (f"Old is {versions[0]}, new is {versions[1]}. Of {len(drawn)} scenarios, new was faster in {n('new faster')}, "
                f"slower in {n('new slower')}, and had no clear difference in {n('no clear difference')} "
                "(the 95% interval of the difference includes 0).")
    if data.get("same_binary") is not False:
        sentence += (" Both files are the same program, so every difference here is noise." if data.get("same_binary") is True
                     else " The results do not say whether the two files differ.")
    signed = lambda v: ("+" if v >= 0 else "−") + show_ms(abs(v) * 1000)
    facts = {}
    for r in drawn:
        d = r["diff"]
        facts[r["title"]] = (f"new − old: {signed(d['median'])} ms (95% interval {signed(d['low'])} to {signed(d['high'])})")
    alt = " ".join([f"{title}. {env['label']}{'' if env['label'].endswith('.') else '.'} Dots with ranges, in percent of "
                    f"the old version's median. {sentence}"]
                   + [f"{r['title']}: " + (r["bad"] or f"old {show_ms(r['old']['median'] * 1000)} ms, new {show_ms(r['new']['median'] * 1000)} ms, "
                                          f"{facts[r['title']]}: {r['word']}.") for r in rows]
                   + (["Not in the results: " + "; ".join(missing) + "."] if missing else []))
    s = Svg(THEMES[theme])
    head(s, title, env["label"], [sentence, "Time as a percentage of the old version's median (100%). "
                                            "Linear scale. Further left is faster."], draft)

    def ring(x, y):
        s.add(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="6" fill="{s.c["bg"]}" stroke="{s.c["bykit"]}" stroke-width="3"/>')

    def spread(x, y):
        s.line(x - 10, y, x + 10, y, "bykit", 2)
        s.line(x - 5, y, x + 5, y, "bykit", 8, 0.5)

    legend(s, [(ring, "old median"), ("bykit", "new median"),
               (spread, "thick: middle half of the runs; thin: fastest run to 90th percentile")])
    ends = []
    for r in drawn:
        for x in (r["old"], r["new"]):
            ends += [x["min"] / r["old"]["median"] * 100, max(x["p90"], x["q3"]) / r["old"]["median"] * 100]
    lo, hi = min(ends + [100]), max(ends + [100])
    raw = max(hi - lo, 10) / 5
    unit = 10.0 ** math.floor(math.log10(raw))
    step = next(m * unit for m in (1, 2, 5, 10) if m * unit >= raw)
    lo, hi = math.floor(lo / step) * step, math.ceil(hi / step) * step
    hi = max(hi, lo + step)
    pos = lambda v: X0 + (v - lo) / (hi - lo) * (X1 - X0)
    marks = [lo + i * step for i in range(round((hi - lo) / step) + 1)]

    def ticks(y):
        wide = max(width(f"{v:,.0f}%", SMALL) for v in marks) + 16
        every = math.ceil(wide / ((X1 - X0) / (len(marks) - 1)))
        for v in marks[::every]:
            s.put(pos(v), y, f"{v:,.0f}%", SMALL, "soft", anchor="middle")

    s.y += 30
    ticks(s.y)
    s.y += 6
    for r in rows:
        s.y += 12
        word = "" if r["bad"] else r["word"]
        if width(r["title"], NAME, True) + 16 + width(word, TEXT) <= W - 2 * PAD:
            s.put(W - PAD, s.y + NAME * 1.02, word, TEXT, anchor="end")
            s.lines(r["title"], NAME, bold=True)
        else:
            s.lines(r["title"], NAME, bold=True)
            s.lines(word, TEXT)
        if r["bad"]:
            s.lines("✕ " + r["bad"], TEXT, "soft")
            continue
        for v in marks:
            s.line(pos(v), s.y, pos(v), s.y + 2 * LANE, "grid")
        s.line(pos(100), s.y, pos(100), s.y + 2 * LANE, "soft", 1.5)
        base = r["old"]["median"]
        for name in ("old", "new"):
            x = r[name]
            p = lambda k: pos(x[k] / base * 100)
            mid = s.lane(None, f"{name} {show_ms(x['median'] * 1000)} ms")
            (ring if name == "old" else lambda a, b: s.mark("bykit", a, b))(PAD + 8, mid)
            s.line(p("min"), mid, pos(max(x["p90"], x["q3"]) / base * 100), mid, "bykit", 2)
            s.line(p("q1"), mid, p("q3"), mid, "bykit", 8, 0.5)
            (ring if name == "old" else lambda a, b: s.mark("bykit", a, b))(p("median"), mid)
        s.lines(facts[r["title"]], SMALL, "soft")
    s.y += 24
    ticks(s.y)
    s.y += 4
    runs = data.get("runs")
    footer(s, ["Old: " + machine(env, "bykit old").split(" · ")[0] + ", new: " + machine(env, "bykit new") + ".",
               "Time: " + (f"{runs} timed runs per version, taking turns" if number(runs) else "number of runs not recorded")
               + f". The difference is the median of the differences per round. Source: {source}, workspace for diff and find: "
                 f"{data.get('scale') or 'not recorded'}.",
               "Not shown, no results: " + "; ".join(missing) + "." if missing else "Every scenario is shown."])
    return s.finish(title, alt, draft), alt


# ------------------------------------------------------------------ main
def build(folder, platform, force_draft, log):
    """[(file name without theme, {theme: (svg, alt text)})] for one platform, the summary and then the
    scripts chart first, and whether any is a draft."""
    charts, any_draft, seen, parts = [], False, {}, {}
    for kind in FILES:
        path = find_file(folder, kind, platform, log)
        if not path:
            continue
        try:
            data, env = load(path, platform)
            seen[path.name] = (env.get("bykit") or env.get("bykit new"), env.get("commit"), env["label"])
            draft = force_draft or bool(DRAFT_WORDS.search(f"{env['label']} {env.get('commit')}"))
            any_draft |= draft
            if kind == "ab":
                rows, missing = read_ab(data, path.name, log)
                both = {t: ab_chart(rows, missing, data, env, path.name, t, draft) for t in THEMES}
                charts.append((f"versions-{platform}", both))
                continue
            tasks, missing, scale = read_tasks(kind, data, path.name, log)
            parts[kind] = (tasks, missing, scale, env, path.name, draft)
        except Refused as e:
            log.problem(f"{e}: not drawn")
            continue
        for metric in ("tokens", "time"):
            try:
                both = {t: task_chart(kind, metric, tasks, missing, scale, env, path.name, t, draft) for t in THEMES}
                charts.append((f"{TEXTS[kind, metric][0]}-{platform}", both))
            except Refused as e:
                log.problem(f"{e}: not drawn")
    if len(set(seen.values())) > 1:
        log.problem(f"{platform}: the files do not come from the same bykit version, commit and label: "
                    + "; ".join(f"{k}: {v[0]}, {v[1]}" for k, v in seen.items()))
    return build_summary(parts, platform, log) + build_scripts(parts, platform, log) + charts, any_draft


def picture(name, both, link):
    alt = escape(clean(both["light"][1]), quote=True)
    return "\n".join([
        f"<!-- {name} -->", "<picture>",
        f'  <source media="(prefers-color-scheme: dark)" srcset="{escape(link)}/{name}-dark.svg">',
        f'  <img src="{escape(link)}/{name}-light.svg" alt="{alt}">', "</picture>"])


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--windows", type=Path, help="folder with the Windows JSON files")
    ap.add_argument("--linux", type=Path, help="folder with the Linux JSON files")
    ap.add_argument("--out", type=Path, required=True, help="folder for the SVG files")
    ap.add_argument("--link", help="path of that folder in the README (default: its name)")
    ap.add_argument("--draft", action="store_true", help="mark every chart as a draft; --out must be outside the repo")
    a = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    sys.stderr.reconfigure(encoding="utf-8")
    if not (a.windows or a.linux):
        ap.error("give --windows, --linux or both")
    log, charts, any_draft = Log(), [], False
    for platform, folder in (("windows", a.windows), ("linux", a.linux)):
        if not folder:
            print(f"{platform}: no folder given, so no {platform} charts", file=sys.stderr)
            continue
        made, draft = build(folder, platform, a.draft, log)
        charts += made
        any_draft |= draft
    out, repo = a.out.resolve(), HERE.parent
    if any_draft and (out == repo or repo in out.parents):
        sys.exit("error: these results are a draft (--draft, or their label or commit says so): write them outside the repo")
    link = (a.link or a.out.resolve().name).rstrip("/")
    markdown = []
    for name, both in charts:  # the charts in OPEN are not hidden; GitHub needs the blank lines
        text, (kind, platform) = picture(name, both, link), name.rsplit("-", 1)
        if kind in OPEN:
            text = f"{OPEN[kind]}\n\n{text}"
        else:
            text = f"<details>\n<summary>{DETAILS[kind]} ({PLATFORMS[platform]})</summary>\n\n{text}\n\n</details>"
        markdown.append(text)
    text = "\n\n".join(markdown) + "\n"
    found = sorted({x for t in [text, *(svg for _, both in charts for svg, _ in both.values())] for x in E.leaks(t)})
    if found:
        sys.exit("error: personal data in the results, nothing written: " + ", ".join(found))
    written = set()
    out.mkdir(parents=True, exist_ok=True)
    for name, both in charts:
        for theme, (svg, _) in both.items():
            f = out / f"{name}-{theme}.svg"
            f.write_bytes(svg.encode("utf-8"))
            written.add(f.name)
            print(f"wrote {f.name} ({f.stat().st_size / 1024:.1f} KB{', DRAFT' if 'DRAFT' in svg else ''})", file=sys.stderr)
    names = list(DETAILS)
    stale = [f.name for f in sorted(out.glob("*.svg")) if f.name not in written
             and any(f.name == f"{n}-{p}-{t}.svg" for n in names for p in ("windows", "linux") for t in THEMES)]
    if stale:
        log.problem("older charts are still in the output folder, delete them or run with their results too: "
                    + ", ".join(stale))
    if charts:
        print(text, end="")
    else:
        log.problem("no chart was written")
    sys.exit(1 if log.bad else 0)


if __name__ == "__main__":
    main()
