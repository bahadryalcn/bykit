"""Rebuild public benchmarks from one release. See docs/benchmarks.md."""
import argparse
from datetime import date
import json
from pathlib import Path
import re
from tempfile import TemporaryDirectory
from types import SimpleNamespace

import headlines
import publish_matrix as matrix
import session_results

ROOT = Path(__file__).resolve().parents[1]
CURRENT = ROOT / "bench/results/current"
REPORTS = {"usual": "Usual tools", "agents": "Agent tools"}
TASKS = {
    "usual": ("find", "outline", "symbol", "json", "missing", "set_each", "sql", "replace", "diff", "run", "run_similar"),
    "agents": ("search", "outline", "json", "diff", "run"),
}
EXTRAS = {
    "windows": ("bgrep", "log", "special", "playwright"),
    "linux": ("bgrep", "tokf"),
    "macos": ("bgrep",),
}
MCP = {
    "mcp warm cached bykit_read": "Read 81 cached lines",
    "mcp bykit_batch (12 mixed": "12 mixed queries",
    "mcp bykit_batch 32-query": "32 reads across 20 files",
}


def cargo_version():
    manifest = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    return re.search(r'^version = "([^"]+)"', manifest, re.M)[1]


def require_version(path, actual, version):
    if actual != f"bykit {version}":
        raise ValueError(f"{path}: expected bykit {version}, got {actual!r}. Rerun this benchmark.")


def validate_report(name, raw, md, version):
    # The report supplies workload titles and the startup table, including its measurements.
    text = md.read_text(encoding="utf-8-sig")
    if f"bykit: bykit {version};" not in text or "tokens: tiktoken o200k_base" not in text:
        raise ValueError(f"{md}: mismatched release or tokenizer")
    for size in ("small", "large"):
        if not all(raw.get(size, {}).get(task) for task in TASKS[name]):
            raise ValueError(f"{md}: incomplete {size} suite")
    if name == "usual":
        if not all(raw.get(key) for key in ("edit", "config", "port", "serve", "wait", "browser")):
            raise ValueError(f"{md}: incomplete CLI suite")
    elif not all(raw["large"].get(key) for key in ("runners", "browser")):
        raise ValueError(f"{md}: incomplete agent suite")


def perf_summary(perf):
    checks = perf["benchmarks"]
    if not checks or any(not r["passed"] for r in checks):
        raise ValueError("Missing or failed CLI/MCP fixture checks")
    pairs = []
    for prefix, label in MCP.items():
        row, = [r for r in checks if r["name"].startswith(prefix) and r.get("equivalent")]
        pairs.append(dict(task=label, **{k: row[k] for k in ("p50Ms", "baselineP50Ms", "outTokens", "baselineTokens")}))
    return dict(passed=len(checks), pairs=pairs)


def dataset(folder, version):
    perf_path = folder / "windows/perf.json"
    perf = json.loads(perf_path.read_bytes())
    require_version(perf_path, perf["bykitVersion"], version)
    if perf["tokenMethod"] != "tiktoken o200k_base":
        raise ValueError("MCP fixture results need the same tokenizer as the CLI results")
    if perf["comparison"] or perf["sessionAudit"] or perf["telemetry"]:
        raise ValueError("Use perf_suite.py --fixtures-only without a baseline")
    measured = date.fromisoformat(perf["generatedAt"][:10]).isoformat()
    options = SimpleNamespace(report=[], supplement=[], peak_from=[], measured_at=measured,
                              environment=f"Bykit {version} · Windows x64 locally, Linux x64 and macOS arm64 on GitHub Actions")
    sessions = folder / "windows/sessions.json"
    expected = {perf_path, sessions}
    for platform, extras in EXTRAS.items():
        for name in [*REPORTS, *extras]:
            for peak in ([False, True] if platform == "linux" else [False]):
                path = folder / platform / (name + ("-peak" if peak else "") + ".json")
                expected.add(path)
                raw = json.loads(path.read_bytes())
                info = raw["environment" if name in REPORTS else "versions"]
                require_version(path, info.get("bykit"), version)
                if name in REPORTS:
                    md = path.with_suffix(".md")
                    expected.add(md)
                    suite = REPORTS[name]
                    validate_report(name, raw, md, version)
                else:
                    md = "-"
                    suite, = {row["suite"] for row in raw["rows"]}
                    if raw.get("previousVersion") or raw.get("paired"):
                        raise ValueError(f"{path}: historical comparisons cannot be published")
                if peak:
                    options.peak_from.append((f"{platform}:{suite}", path, md))
                elif name in REPORTS:
                    options.report.append((f"{platform}:{suite}", path, md))
                else:
                    options.supplement.append(f"{platform}:{path}")
    unexpected = (set(folder.rglob("*.json")) | set(folder.rglob("*.md"))) - expected
    if unexpected:
        raise ValueError(f"Unexpected files in current results: {unexpected}")
    data = matrix.build_dataset(options)
    sha = json.loads((folder / "windows/bgrep.json").read_bytes())["sha256"]["bykit"]
    data.update(bykitVersion=version, perf=perf_summary(perf),
                sessions=session_results.summarize(json.loads(sessions.read_bytes()), f"bykit {version}", sha))
    for row in data["rows"]:
        if row["tool"] == "bykit":
            require_version(row["suite"], row.get("toolVersion"), version)
        if any(key in row for key in ("pairedDeltaMs", "previousVersion", "previousMedianMs")):
            raise ValueError("Historical result in release data")
    return data


def publish(check):
    version = cargo_version()
    for name in (".claude-plugin/plugin.json", ".cursor-plugin/plugin.json",
                 "plugins/bykit/.claude-plugin/plugin.json", "plugins/openai/plugin.json"):
        if json.loads((ROOT / name).read_bytes())["version"] != version:
            raise ValueError(f"{name} must match {version}")
    data = dataset(CURRENT, version)
    with TemporaryDirectory() as temp:
        out = Path(temp)
        matrix.write_dataset(SimpleNamespace(out_json=out / "benchmark-data.json",
                                             out_md=out / "benchmark-tables.md"), data)
        files = {path: (out / Path(path).name).read_text(encoding="utf-8")
                 for path in (headlines.DATA, "site/assets/benchmark-data.js", "docs/benchmark-tables.md")}
        values = headlines.figures(data)
        for path in headlines.FILES:
            current = (ROOT / path).read_text(encoding="utf-8")
            files[path] = headlines.render(current, path, values)
        for path in ("site/benchmarks.js", "site/site.js", "site/ui/src/pages/index.astro", "site/ui/src/pages/benchmarks.astro",
                     "site/llms.txt", "site/install.sh", "site/install.ps1"):
            text = files.get(path) or (ROOT / path).read_text(encoding="utf-8")
            # A dated AI session record keeps the version it was measured with.
            text = re.sub(r"Bykit (?:<!--bench:session\.(?:previous\.)?version-->)?[\d.]+(?:<!--/bench-->)? "
                          r"(?:session check|came out)", "", text)
            text = re.sub(r"<!--bench:long\.version-->[\d.]+<!--/bench-->|Longer Claude sessions, Bykit [\d.]+", "", text)
            # A loopback address in a CLI example is not a package version.
            for found in re.findall(r"(?<![\w.])0\.\d+\.\d+\b", text):
                if found != version:
                    raise ValueError(f"{path}: old version {found}")
        stale = [path for path, content in files.items()
                 if not (ROOT / path).exists() or (ROOT / path).read_text(encoding="utf-8") != content]
        if check and stale:
            raise SystemExit("Run python bench/release_data.py to refresh " + ", ".join(stale))
        for path in stale:
            (ROOT / path).write_text(files[path], encoding="utf-8", newline="\n")
    print(f'Bykit {version}: {len(data["rows"])} rows, {values["matched.count"]} verified token pairs, '
          f'{values["perf.count"]} CLI/MCP checks')


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Reject stale data without changing any file")
    publish(parser.parse_args().check)
