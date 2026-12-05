"""Publish the comparison reports as a single GitHub table and website dataset."""

import argparse
from collections import defaultdict
import json
from pathlib import Path
import re

import benchenv as E


TOOLS = {
    "bykit": ("Bykit", "bykit"),
    "rtk": ("RTK", "rtk"),
    "tokf": ("tokf", "tokf"),
    "agent-browser": ("agent-browser", "agent-browser"),
    "playwright-cli": ("Playwright CLI", "playwright-cli"),
    "playwright": ("Playwright (Python)", "playwright"),
    "yq": ("yq", "yq"),
    "fd": ("fd + sd", "fd + sd"),
    "ast-grep": ("ast-grep", "ast-grep"),
    "rg": ("ripgrep", "rg"),
    "rg-sed": ("ripgrep + sed", None),
    "git": ("Git", "git"),
    "python": ("Python", "python"),
    "node": ("Node.js", "node"),
    "shell": ("Shell utilities", "grep"),
    "bash": ("Bash", "bash"),
    "powershell": ("PowerShell", "powershell"),
    "netstat": ("Windows netstat", None),
    "lsof": ("lsof", None),
    "curl": ("curl", "curl"),
    "jq": ("jq", "jq"),
    "sqlite": ("SQLite CLI", "sqlite3"),
    "raw": ("Direct command", None),
    "edit-sim": ("Native Edit simulator", None),
}


def tool_id(variant):
    name = variant.lower()
    if name.startswith("python playwright"):
        return "playwright"
    if name.startswith("rg") and "sed" in name:
        return "rg-sed"
    if name.startswith("native edit"):
        return "edit-sim"
    if name.startswith("sqlite3"):
        return "sqlite"
    if name.startswith(("|", "grep", "cat", "sed", "tail")):
        return "shell"
    first = name.split()[0]
    if first in TOOLS:
        return first
    if name == "all browser rows":
        return "bykit"
    raise ValueError(f"Unknown benchmark arm {variant!r}")


def row_scope(result):
    skipped = result.get("skipped")
    if skipped:
        status = "failed" if skipped.lower().startswith("failed") else "unavailable"
        return status, None, skipped
    label = (result.get("correct") or "").strip()
    if not label:
        return "reported", None, None
    percent = re.match(r"([\d.]+)%", label)
    fraction = re.match(r"(?:freed )?(\d+)/(\d+)\b", label)
    if percent:
        coverage = float(percent[1])
    elif fraction:
        coverage = 100 * int(fraction[1]) / int(fraction[2])
    elif label in ("all files identical", "PID found", "200 OK"):
        coverage = 100
    else:
        coverage = None
    if coverage == 100 and "damage" not in label.lower().replace("no damage", ""):
        return "complete", coverage, label
    if coverage == 0 or re.match(r"(?:MISMATCH|failed|error|no response|no PID|returned too early)", label, re.I):
        return "failed", coverage, label
    return "partial", coverage, label


def record(suite, workload, scale, result, note=None):
    status, coverage, label = row_scope(result)
    variant = result["arm"]
    return {
        "suite": suite, "workload": workload, "scale": scale, "tool": tool_id(variant),
        "variant": variant, "tokens": result.get("total"), "writtenTokens": result.get("written"),
        "outputTokens": result.get("output"), "medianMs": milliseconds(result.get("median")),
        "p90Ms": milliseconds(result.get("p90")), "coverage": coverage,
        "coverageLabel": label, "status": status, "note": note,
    }


def milliseconds(value):
    return round(value * 1000, 2) if value is not None else None


def report_sections(path):
    text = path.read_text(encoding="utf-8-sig")
    for section in re.split(r"(?m)^#### ", text)[1:]:
        title, _, body = section.partition("\n")
        title = title.replace("`", "")
        lines = body.splitlines()
        rows = [line for line in lines if line.startswith("| ")]
        if not rows:
            continue
        if rows[0].startswith("| arm | written tok |"):
            notes = {}
            for line in lines:
                if line.startswith("¹ "):
                    for item in line[2:].split(" · "):
                        arm, _, note = item.partition(": ")
                        notes[arm] = note or None
            yield title, rows[1:], notes
        elif rows[0].startswith("| process | median ms |"):
            yield title, rows[1:], None


def raw_arms(data, default_scale="single"):
    for name, value in data.items():
        if name == "environment":
            continue
        scale = name if name in ("small", "large") else default_scale
        if isinstance(value, dict):
            yield from raw_arms(value, scale)
        else:
            for result in value:
                # Test runner and browser suites run after the last repository scale.
                yield ("single" if name in ("runners", "browser") else scale), result


def from_report(suite, raw_path, report_path):
    raw = json.loads(raw_path.read_text(encoding="utf-8-sig"))
    arms = iter(raw_arms(raw))
    rows = []
    for workload, lines, notes in report_sections(report_path):
        if notes is None:
            for line in lines:
                variant, median, _ = [cell.strip() for cell in line.strip("|").split("|")]
                result = {"arm": variant, "median": float(median.replace(",", "")) / 1000}
                rows.append(record(suite, workload, "single", result, "Process startup only"))
            continue
        for line in lines:
            scale, result = next(arms)
            variant = result["arm"]
            if not line.startswith((f"| {variant} |", f"| {variant} ¹ |")):
                raise ValueError(f"Row mismatch in {report_path}: {variant!r} vs {line!r}")
            rows.append(record(suite, workload, scale, result, notes.get(variant)))
    for scale, result in arms:
        if "call" in result:
            for key, variant in (("agent_browser", "agent-browser"), ("bykit", "bykit --session")):
                value = result[key]
                lat = {"arm": f"{variant} · {result['call']}"}
                lat["skipped" if isinstance(value, str) else "median"] = value
                rows.append(record(suite, "Warm browser: " + result["call"], scale, lat,
                                   "The page was already open"))
        elif "skipped" in result:
            rows.append(record(suite, "Browser suite", scale, result))
        else:
            raise ValueError(f"Benchmark arm has no matching table: {result!r}")
    return rows, raw["environment"]


def cell(value):
    if value is None:
        return "—"
    if isinstance(value, int):
        return f"{value:,}"
    return str(value).replace("|", "&#124;").replace("\n", " ")


def markdown(dataset):
    rows = dataset["rows"]
    groups = defaultdict(list)
    for row in rows:
        groups[row["suite"], row["scale"]].append(row)
    yield "# Bykit benchmark tables"
    yield ""
    yield f"{dataset['environment']} · {dataset['measuredAt']} · {len(rows)} rows"
    yield ""
    yield "[Method and command coverage](benchmarks.md) · [Website data (JSON)](../site/assets/benchmark-data.json)"
    yield ""
    yield "Times are milliseconds. Token counts include the command and its output. Blank measurements mean the harness did not report that value. Compare arms within the same workload, scale and suite."
    for (suite, scale), group in groups.items():
        yield ""
        yield f"## {suite} · {scale.title()} fixtures"
        yield ""
        yield "| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | Result |"
        yield "| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |"
        for row in group:
            label = row["coverageLabel"] or row["status"].title()
            if row["status"] == "partial":
                label = "Partial: " + label
            values = [row["workload"], row["variant"], row["writtenTokens"], row["outputTokens"],
                      row["tokens"], row["medianMs"], row["p90Ms"], label]
            yield "| " + " | ".join(map(cell, values)) + " |"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", nargs=3, action="append", required=True, metavar=("SUITE", "JSON", "MD"))
    parser.add_argument("--supplement", action="append", type=Path, default=[])
    parser.add_argument("--measured-at", required=True)
    parser.add_argument("--environment", required=True)
    parser.add_argument("--out-json", type=Path, required=True)
    parser.add_argument("--out-md", type=Path, required=True)
    options = parser.parse_args()
    rows, versions = [], {}
    for suite, json_file, md_file in options.report:
        measured, environment = from_report(suite, Path(json_file), Path(md_file))
        rows.extend(measured)
        versions.update({key: value for key, value in environment.items() if value})
    for path in options.supplement:
        supplemental = json.loads(path.read_text(encoding="utf-8-sig"))
        versions.update(supplemental["versions"])
        rows.extend(supplemental["rows"])
    used = {row["tool"] for row in rows}
    tools = [{"id": key, "label": label, "version": versions.get(version_key)}
             for key, (label, version_key) in TOOLS.items() if key in used]
    dataset = {"title": "Bykit benchmark matrix", "environment": options.environment,
               "measuredAt": options.measured_at, "tools": tools, "rows": rows}
    E.save_json(options.out_json, dataset)
    E.save(options.out_md, "\n".join(markdown(dataset)) + "\n")


if __name__ == "__main__":
    main()
