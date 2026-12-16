"""Shared rules for reports, charts, headlines and the public matrix.

A score describes what the fixture checked. Only a matching output contract
can turn a passed check into a direct comparison. Unknown tasks stay unranked.
"""
import json
import re

# Canonical suite order when the same verified comparison appears in more than one suite.
# Independent of measured tokens, latency, CPU time, or memory.
SUITE_PRIORITY = (
    "Usual tools",
    "Agent tools",
    "bgrep",
    "Specialized CLI tools",
    "Playwright CLI",
    "tokf",
)
_SUITE_INDEX = {name: index for index, name in enumerate(SUITE_PRIORITY)}


def suite_rank(suite):
    """Deterministic, performance-independent rank for a benchmark suite."""
    return (_SUITE_INDEX.get(suite, len(SUITE_PRIORITY)), suite)


def pair_key(base, rival):
    """Identity of one verified head-to-head comparison across suites.

    Keys on platform, scale, workload, outputScope, and both command identities while
    ignoring suite so repeated reference runs are counted once in aggregate figures.
    """
    # compare_rivals.t_search repeats compare.task_find's unwrapped rg control
    # under different labels. Keep the pattern, hit count and output check.
    workload, variant = base["workload"], rival["variant"]
    if (base["suite"] == "Agent tools" and base["outputScope"] == "Search results"
            and base["variant"] == "bykit find --all" and rival["tool"] == "rg"
            and variant == "rg -n (no wrapper)" and workload.startswith("Search: every ")):
        workload = "Search a repo: every " + workload.removeprefix("Search: every ")
        variant = "rg -n"
    return (
        base.get("platform"),
        base["scale"],
        workload,
        base["outputScope"],
        base["variant"],
        rival["tool"],
        variant,
    )


def matched_pairs(rows):
    """Return deduplicated (baseline_bykit_row, rival_row) pairs for aggregate statistics.

    Pairs the preselected Bykit baseline (never optional modes such as --quiet or
    --no-line-numbers) against each eligible non-Bykit row in the same
    (platform, suite, workload, scale, outputScope) group, then keeps one deterministic
    representative per pair_key using fixed suite priority.
    """
    groups = {}
    for row in rows:
        if row.get("eligible") and row.get("status") == "complete":
            key = (row.get("platform"), row["suite"], row["workload"], row["scale"], row["outputScope"])
            groups.setdefault(key, []).append(row)
    selected = {}
    for group in groups.values():
        base = next((r for r in group if r.get("baseline") and r.get("tool") == "bykit"), None)
        if not base:
            continue
        rank = suite_rank(base["suite"])
        for rival in group:
            if rival["tool"] == "bykit":
                continue
            key = pair_key(base, rival)
            existing = selected.get(key)
            if existing is None or rank < existing[0]:
                selected[key] = (rank, (base, rival))
    return [pair for _, pair in selected.values()]


def scope(title, arm, validation=None):
    """Return (output, evidence, eligible in principle). Never infer from speed or tokens."""
    title = title.replace("`", "")
    if title.startswith("What changed?"):
        output = ("Line changes" if arm in ("git diff", "rtk git diff") else
                  "Working tree status" if arm.endswith("status") else "Change summary")
        return output, "Only file names were checked. Paths, line counts and patch contents were not verified.", False
    if title.startswith("Understand a "):
        output = ("Source file" if arm in ("cat", "rtk read (default)") else
                  "Source preview" if arm.startswith("rtk") else "Declaration outline")
        return output, "Selected declaration names were checked, without their signatures or bodies.", False
    if validation == "test-summary":
        output = "Full runner output" if arm.startswith("raw ") else "Failure summary"
        return output, "Both outputs preserve all three test names with their exact errors, the totals and the exit code.", False
    if title.startswith(("Generic test", "Run a failing", "Real pytest", "Real cargo", "TypeScript:", "ESLint ", "Vitest:", "jest through")):
        output = ("Full runner output" if arm.startswith("raw ") else "Log excerpt" if arm.startswith("|")
                  else "Filtered diagnostics")
        return output, "Selected failure facts were checked. Extra output and the link between each test and its error were not verified.", False
    if title.startswith("Read scripts") and (arm == "cat" or arm.startswith("rtk")):
        return ("Keys only" if "keys-only" in arm else "Whole package"), "The command reads beyond the scripts object or omits its values.", False
    if title.startswith("Search") and arm in ("grep -rn (excl. .git)", "rtk grep -rn"):
        return "Includes dependencies", "This search includes ignored node_modules files.", False
    if "page 1" in arm:
        return "First page", "The output has a page limit. The full search is a separate command.", False
    if arm.startswith("native Edit"):
        return "Simulation", "The editor was simulated. There was no measured process.", False
    rules = [
        ("Matching lines", "source-lines", "Matching lines", "Every relative path, line number and complete source line, including indentation."),
        ("Matching files", "matching-files", "Matching files", "Every matching relative path exactly once, without extra files."),
        ("Matching line counts", "matching-counts", "Matching line counts", "Every matching path with its own count of matching lines."),
        ("Changed paths (", "paths", "File list", "Every changed relative path exactly once."),
        ("Change counts (", "counts", "Change summary", "Full path, added lines and removed lines for every changed file."),
        ("Unified patch (", "patch", "Unified patch", "Same file, headers, hunks, context and changed lines as the Git patch."),
        ("Search", "hits", "Search results", "Exact set of file paths and line numbers, including checks for extra hits."),
        ("Read scripts", "scripts", "Scripts object", "Exact JSON keys and values under scripts."),
        ("Read one", "method", "Method body", "One complete method in source order, with no extra code."),
        ("Keys missing", "keys", "Missing keys", "Exact missing key list, ignoring order."),
        ("SQLite: latest", "sessions", "Session rows", "Eight ordered rows with matching IDs, titles and statuses."),
        ("SQLite: tables", "tables", "Table counts", "Exact table names paired with their own row counts."),
    ]
    for prefix, check, output, description in rules:
        if title.startswith(prefix):
            if validation == check:
                return output, description, True
            if prefix == "Read one" and "complete" not in title and not arm.startswith("bykit"):
                output = "40-line window"
            return output, "The original run checked selected matches only. Missing context or extra results could pass.", False
    if title.startswith(("Edit files:", "Add one key", "Change one nested", "Change a nested", "Rename ", "Replace a literal")):
        return "File edits", "Resulting file bytes were checked against the expected edits.", True
    if title.startswith("Free a port"):
        return "Release port", "The fixture listener stopped accepting TCP connections on every run.", True
    if title.startswith("Serve a fixture"):
        return "HTTP startup", "The check looks for HTTP 200 and fixture text. Only startup log excerpts were counted.", False
    if title.startswith("Wait until"):
        return "Readiness polling", "Polling intervals differ and affect latency. The check only detects early returns.", False
    if title.startswith("Who is listening"):
        return "Listener lookup", "The check looked for the PID in output, without validating the full listener record.", False
    if title.startswith("Screenshot"):
        return "Screenshots", "PNG files were counted. Cropping, viewport, theme and pixel content were not compared.", False
    if title.startswith(("Trace successful", "Network:")):
        return "Network trace", "Selected URLs and a failure status were checked, without comparing the entire request list.", False
    if title.startswith("Accessibility"):
        return "Accessibility tree", "Selected roles, names and states were checked, without comparing the entire tree.", False
    if title.startswith("Probe a page"):
        return "Page probe", "Selected page text and console messages were checked. Other output can differ.", False
    if title.startswith(("Floor:", "Warm browser:", "Browser suite")):
        return "Timing only", "No result equivalence check was recorded.", False
    return "Unclassified", "No output contract has been defined.", False


def audit(rows):
    """Keep the original coverage and measurements intact, even for excluded rows."""
    groups = {}
    for row in rows:
        output, check, eligible = scope(row["workload"], row["variant"], row.get("validation"))
        row.update(outputScope=output, check=check, eligible=eligible and row["status"] == "complete", baseline=False)
        key = (row.get("platform"), row["suite"], row["scale"], row["workload"], row["outputScope"])
        if eligible:
            groups.setdefault(key, []).append(row)
    for group in groups.values():
        # A single tool cannot provide a head-to-head comparison.
        if len({r["tool"] for r in group if r["eligible"]}) < 2:
            for row in group:
                row["eligible"] = False
            continue
        # Use declaration order. A failed first choice is never replaced by a cheaper one.
        base = next((r for r in group if r["tool"] == "bykit"), None)
        if base and base["eligible"]:
            base["baseline"] = True


def exact_scripts(text, expected):
    try:
        return json.loads(text) == expected
    except ValueError:
        return False


def exact_method(text, expected):
    # ast-grep emits JSON with metadata. Bykit prefixes each line with its source number.
    if text.lstrip().startswith("["):
        try:
            matches = json.loads(text)
            if len(matches) != 1:
                return False
            text = matches[0]["text"]
        except (TypeError, KeyError, ValueError, IndexError):
            return False
    raw = text.splitlines()
    # A compact Bykit read gives the range once (`A:B`), then unnumbered source.
    if raw and (span := re.fullmatch(r"(\d+):(\d+)", raw[0])):
        return (int(span[2]) - int(span[1]) + 1 == len(expected)
                and [line.strip() for line in raw[1:]] == [line.strip() for line in expected])
    lines = [re.sub(r"^\s*\d+:\s?", "", line).strip() for line in raw]
    return lines == [line.strip() for line in expected]


def table_counts(text, expected):
    pairs = []
    for line in text.splitlines():
        match = re.fullmatch(r"(\w+)[\s|]+([\d,]+)(?: rows)?", line.strip())
        if match:
            pairs.append((match[1], int(match[2].replace(",", ""))))
        elif line.strip() not in ("2 tables and views", "") and set(line.split()) != set(expected):
            return False
    return sorted(pairs) == sorted(expected.items())


def session_rows(text, expected):
    rows = []
    for line in text.splitlines():
        if line.strip() in ("id | title | status", "id\ttitle\tstatus", "8 rows"):
            continue
        match = re.fullmatch(r"\(?(\d+)[,|\s]+'?(Session \d+ about topic \d+)'?[,|\s]+'?(\w+)'?\)?", line.strip())
        if not match:
            return False
        rows.append((int(match[1]), match[2], match[3]))
    return rows == expected


def changed_paths(text, expected):
    """Compare flat paths or a two-space tree, including duplicate counts."""
    lines = text.splitlines()
    if sorted(lines) == sorted(expected):
        return True
    if not lines:
        return False
    marker = re.match(r"^🗜\ufe0f?#(\d+) ", lines[0])
    if marker:
        lines[0] = lines[0][marker.end():]
        # The replay hint appears after the first invocation. It still costs tokens.
        if lines[-1] == f"🗜️ compressed — run `tokf raw {marker[1]}` for full output":
            lines.pop()
    folders, paths = [], []
    for line in lines:
        name = line.lstrip(" ")
        depth, odd = divmod(len(line) - len(name), 2)
        if odd or depth > len(folders) or not name:
            return False
        del folders[depth:]
        if name.endswith("/"):
            folders.append(name)
        else:
            paths.append("".join(folders) + name)
    return sorted(paths) == sorted(expected)


def change_counts(text, expected):
    rows = []
    for line in text.splitlines():
        if re.fullmatch(rf"{len(expected)} changed files, ~[\d,]+ chars", line):
            continue
        if line == "untracked: 0":
            continue
        parts = line.split("\t")
        if len(parts) == 3 and parts[0].isdigit() and parts[1].isdigit():
            rows.append((parts[2], int(parts[0]), int(parts[1])))
            continue
        folder, _, names = line.partition(" ")
        for item in names.split(", "):
            hit = re.fullmatch(r"(\w+\.tsx) \+(\d+) -(\d+)", item)
            if not hit:
                return False
            rows.append((folder + hit[1], int(hit[2]), int(hit[3])))
    return sorted(rows) == sorted(expected)
