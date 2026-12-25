"""Publish the comparison reports as a single GitHub table and website dataset."""

import argparse
from collections import defaultdict
import json
from pathlib import Path
import re

import benchenv as E
from contracts import audit

# Older non-Windows reports omit processes that detached from the measured process tree.
DAEMON_ARMS = re.compile(r"^(?:agent-browser|playwright-cli)(?![\w-])|--session(?![\w-])")
PLATFORM_LABELS = {"windows": "Windows", "macos": "macOS", "linux": "Linux"}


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
    "bgrep": ("bgrep", "bgrep"),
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
    elif fraction and int(fraction[2]) > 0 and int(fraction[1]) <= int(fraction[2]):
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
        "p90Ms": milliseconds(result.get("p90")), "cpuMs": milliseconds(result.get("cpu")),
        "peakMb": round(result["peak_mb"], 1) if result.get("peak_mb") is not None else None, "coverage": coverage,
        "coverageLabel": label, "status": status, "note": note,
        **{k: result[k] for k in ("validation", "samples", "raw") if result.get(k) is not None},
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
        if name in ("environment", "floorRaw"):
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
                try:
                    result = {"arm": variant, "median": float(median.replace(",", "")) / 1000}
                except ValueError:  # "skipped: Windows only" and the like
                    result = {"arm": variant, "skipped": median.removeprefix("skipped: ")}
                if variant in raw.get("floorRaw", {}):
                    result["raw"] = raw["floorRaw"][variant]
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
                if key == "bykit":
                    lat["raw"] = result.get("raw")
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
        groups[row.get("platform"), row["suite"], row["scale"]].append(row)
    yield "# Bykit benchmark tables"
    yield ""
    yield f"{dataset['environment']} · {dataset['measuredAt']} · {len(rows)} rows"
    yield ""
    yield "[Method and command coverage](benchmarks.md) · [Website data (JSON)](../site/assets/benchmark-data.json)"
    yield ""
    yield "Compare only **Matched** rows with the same platform, suite, scale, workload and output. A 100% score can mean all selected facts appeared in a much larger response. These reference rows stay unranked. Tokens include command and output. CPU covers the process tree. Peak MB covers the largest process. A dash means no measurement."
    for (platform, suite, scale), group in groups.items():
        yield ""
        prefix = f"{PLATFORM_LABELS[platform]} · " if platform else ""
        yield f"## {prefix}{suite} · {scale.title()} fixtures"
        yield ""
        yield "| Workload | Tool / variant | Command tokens | Output tokens | Total tokens | Median ms | P90 ms | CPU ms | Peak MB | Result | Output | Comparison |"
        yield "| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |"
        for row in group:
            label = row["coverageLabel"] or row["status"].title()
            if row["status"] == "partial":
                label = "Partial: " + label
            values = [row["workload"], row["variant"], row["writtenTokens"], row["outputTokens"],
                      row["tokens"], row["medianMs"], row["p90Ms"], row.get("cpuMs"), row.get("peakMb"), label,
                      row.get("outputScope"), "Matched" if row.get("eligible") else "Reference"]
            yield "| " + " | ".join(map(cell, values)) + " |"


def split_platform(text):
    """'macos:Usual tools' -> ('macos', 'Usual tools'); no prefix -> (None, text)."""
    head, sep, rest = text.partition(":")
    return (head, rest) if sep and head in PLATFORM_LABELS else (None, text)


def tidy(row, platform, sampled):
    """One row as the website shows it: the platform it ran on, the suite without a platform
    suffix, and no random port number in a workload name (each run picks a free port).
    `sampled`: the report recorded a process accounting, so off Windows it also counted the
    processes wait4() misses (benchenv.py); older reports have no valid daemon numbers there."""
    if platform:
        row["platform"] = platform
    if platform != "windows" and not sampled and DAEMON_ARMS.search(row["variant"]) and row.get("cpuMs") is not None:
        row["cpuMs"] = row["peakMb"] = None
        row["note"] = "; ".join(filter(None, [row.get("note"), "CPU and memory not measured: the browser runs in a "
                                              "background daemon that rusage does not see off Windows"]))
    row["suite"] = re.sub(r" \((?:Windows|WSL2|macOS|Linux)\)$", "", row["suite"])
    row["workload"] = re.sub(r"\bport \d{4,5}\?", "a busy port?", row["workload"])
    return row


def offline_script(dataset):
    # A classic script can load beside file:// pages where fetch is blocked.
    return "window.bykitBenchmarkData=" + json.dumps(dataset, separators=(",", ":")) + ";\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", nargs=3, action="append", required=True, metavar=("SUITE", "JSON", "MD"),
                        help="SUITE may start with windows:, macos: or linux: to tag its rows")
    parser.add_argument("--supplement", action="append", default=[], help="[PLATFORM:]JSON from compare_extra.py")
    parser.add_argument("--peak-from", nargs=3, action="append", default=[], metavar=("PLATFORM:SUITE", "JSON", "MD"),
                        help="take peak memory for that platform's suite from this report (a BENCH_MAXRSS_WRAPPER run; "
                             "MD '-' for a compare_extra.py JSON); rows it does not have get no peak memory")
    parser.add_argument("--measured-at", required=True)
    parser.add_argument("--environment", required=True)
    parser.add_argument("--out-json", type=Path, required=True)
    parser.add_argument("--out-md", type=Path, required=True)
    options = parser.parse_args()
    write_dataset(options, build_dataset(options))


def build_dataset(options):
    rows, versions = [], defaultdict(dict)  # platform (None = untagged) -> {version key: version}

    def note_versions(platform, found):
        for key, value in found.items():  # within a platform, the first report's version wins
            if value:
                versions[platform].setdefault(key, value)

    for suite, json_file, md_file in options.report:
        platform, suite = split_platform(suite)
        measured, environment = from_report(suite, Path(json_file), Path(md_file))
        for row in measured:
            if environment.get(row["tool"]):
                row["toolVersion"] = environment[row["tool"]]
        sampled = "process accounting" in environment
        rows.extend(tidy(row, platform, sampled) for row in measured)
        note_versions(platform, environment)
    for item in options.supplement:
        platform, path = split_platform(item)
        supplemental = json.loads(Path(path).read_text(encoding="utf-8-sig"))
        note_versions(platform, supplemental["versions"])
        sampled = "process accounting" in supplemental
        for row in supplemental["rows"]:
            version = supplemental["versions"].get(TOOLS[row["tool"]][1])
            if version:
                row["toolVersion"] = version
            if row.get("pairedDeltaMs") and supplemental.get("previousVersion"):
                row["previousVersion"] = supplemental["previousVersion"]
        rows.extend(tidy(row, platform, sampled) for row in supplemental["rows"])
    peaks, replaced = {}, set()
    for suite, json_file, md_file in options.peak_from:
        platform, suite = split_platform(suite)
        if md_file == "-":  # a compare_extra.py supplement
            supplemental = json.loads(Path(json_file).read_text(encoding="utf-8-sig"))
            measured, sampled = supplemental["rows"], "process accounting" in supplemental
        else:
            measured, environment = from_report(suite, Path(json_file), Path(md_file))
            sampled = "process accounting" in environment
        for row in measured:
            row = tidy(row, platform, sampled)
            peaks[platform, row["suite"], row["workload"], row["scale"], row["variant"]] = row["peakMb"]
            replaced.add((platform, row["suite"]))
    for row in rows:
        if (row.get("platform"), row["suite"]) in replaced:
            row["peakMb"] = peaks.get((row.get("platform"), row["suite"], row["workload"], row["scale"], row["variant"]))
    audit(rows)
    used = {row["tool"] for row in rows}
    first = next(iter(versions.values()), {})  # the first platform listed: its versions are the default
    tools = []
    for key, (label, version_key) in TOOLS.items():
        if key not in used:
            continue
        tool = {"id": key, "label": label, "version": first.get(version_key)}
        per_platform = {p: found[version_key] for p, found in versions.items() if p and found.get(version_key)}
        if per_platform:
            tool["versions"] = per_platform
        tools.append(tool)
    return {"title": "Bykit benchmark matrix", "environment": options.environment,
            "measuredAt": options.measured_at, "tools": tools, "rows": rows}


def write_dataset(options, dataset):
    E.save_json(options.out_json, dataset)
    if options.out_json.name == "benchmark-data.json":
        options.out_json.with_suffix(".js").write_text(offline_script(dataset), encoding="utf-8")
    E.save(options.out_md, "\n".join(markdown(dataset)) + "\n")


if __name__ == "__main__":
    main()
