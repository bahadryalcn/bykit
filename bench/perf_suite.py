#!/usr/bin/env python3
"""Comprehensive Bykit performance benchmark + live telemetry & session analyzer.

Measures 35 real-world workloads across 6 categories on a synthetic polyglot
workspace (400 source files, 2,000-key JSON, YAML, 10,000-row SQLite DB,
5,000-row CSV, 30-commit Git repo, 150 KB failing test log, live TCP port)
with BYKIT_STATS=off and isolated temp state directories.

Usage:
    python bench/perf_suite.py [--bykit PATH] [--runs 9] [--warmup 2]
                               [--stats PATH] [--compare OLD.json] [--json OUT.json]
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import platform
import re
import shutil
import socket
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time
from collections import Counter, defaultdict
from pathlib import Path

from tokens import steady

try:
    import tiktoken

    _ENC = tiktoken.get_encoding("o200k_base")
    TOKEN_METHOD = "tiktoken o200k_base"

    def count_tokens(text: str) -> int:
        return len(_ENC.encode(steady(text), disallowed_special=()))
except Exception:
    TOKEN_METHOD = "chars/4 estimate"

    def count_tokens(text: str) -> int:
        return max(1, (len(text) + 3) // 4) if text else 0


def pct(vals: list[float], p: float) -> float:
    if not vals:
        return 0.0
    s = sorted(vals)
    idx = min(len(s) - 1, max(0, int(round((p / 100.0) * (len(s) - 1)))))
    return s[idx]


def make_env(state_dir: Path) -> dict[str, str]:
    env = os.environ.copy()
    env["BYKIT_STATS"] = "off"
    env["CLAUDECODE"] = "1"
    for key in ("LOCALAPPDATA", "APPDATA", "XDG_STATE_HOME", "XDG_CONFIG_HOME", "HOME"):
        env[key] = str(state_dir)
    return env


def run_cmd(
    cmd: list[str],
    cwd: Path,
    env: dict[str, str],
    stdin_text: str | None = None,
    timeout: float = 60.0,
) -> tuple[int, str, str, float]:
    t0 = time.perf_counter()
    proc = subprocess.run(
        cmd,
        cwd=str(cwd),
        env=env,
        input=stdin_text,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=timeout,
    )
    ms = (time.perf_counter() - t0) * 1000.0
    return proc.returncode, proc.stdout, proc.stderr, ms


def build_workspace(root: Path) -> dict[str, object]:
    """Generate a deterministic 400-file polyglot workspace + Git repo + SQLite + CSV + JSON + YAML."""
    src = root / "src"
    src.mkdir(parents=True, exist_ok=True)

    # 1. 400 polyglot files (TS, Rust, Python, JSON) across 20 modules
    ts_files: list[str] = []
    rs_files: list[str] = []
    for mod in range(20):
        mdir = src / f"mod_{mod:02d}"
        mdir.mkdir(parents=True, exist_ok=True)
        for idx in range(10):
            ts_path = mdir / f"service_{idx:02d}.ts"
            ts_rel = f"src/mod_{mod:02d}/service_{idx:02d}.ts"
            ts_files.append(ts_rel)
            lines = [
                f'import {{ formatMetric }} from "../mod_00/service_00";' if (mod or idx) else "",
                f"export interface Config_{mod}_{idx} {{",
                f"  readonly id: string;",
                f"  readonly timeoutMs: number;",
                f"  readonly retries: number;",
                f"}}",
                "",
                f"export function computeScore_{mod}_{idx}(input: number, scale: number): number {{",
                f"  const needle = input * scale + {mod * 10 + idx};",
                f"  // target_token_alpha: mod={mod:02d} idx={idx:02d}",
                f"  if (needle > 100) return formatMetric(needle);",
                f"  return needle;",
                f"}}",
                "",
            ]
            # Add extra helper functions so files have realistic size (~65 lines each)
            for h in range(4):
                lines.extend([
                    f"export function helper_{mod}_{idx}_{h}(v: number): number {{",
                    f"  const acc = v + {h + 1};",
                    f"  const tag = 'mod_{mod:02d}_idx_{idx:02d}_h{h}';",
                    f"  return tag.length + acc;",
                    f"}}",
                    "",
                ])
            if mod == 0 and idx == 0:
                lines.append("export function formatMetric(n: number): number { return Math.round(n * 10) / 10; }\n")
            ts_path.write_text("\n".join(lines), encoding="utf-8")

        for idx in range(5):
            rs_path = mdir / f"engine_{idx:02d}.rs"
            rs_rel = f"src/mod_{mod:02d}/engine_{idx:02d}.rs"
            rs_files.append(rs_rel)
            rs_lines = [
                f"pub struct Engine_{mod}_{idx} {{ pub budget: usize, pub label: &'static str }}",
                "",
                f"impl Engine_{mod}_{idx} {{",
                f"    pub fn execute(&self, value: usize) -> usize {{",
                f"        // target_token_beta: rust_engine_{mod:02d}_{idx:02d}",
                f"        let adjusted = value.saturating_add(self.budget);",
                f"        adjusted + {mod + idx}",
                f"    }}",
                f"}}",
                "",
            ]
            rs_path.write_text("\n".join(rs_lines), encoding="utf-8")

        for idx in range(5):
            py_path = mdir / f"worker_{idx:02d}.py"
            py_lines = [
                f"def run_worker_{mod}_{idx}(items: list[int]) -> int:",
                f'    """Worker {mod}:{idx} — target_token_gamma."""',
                f"    total = sum(items) + {mod * 10 + idx}",
                f"    return total",
                "",
            ]
            py_path.write_text("\n".join(py_lines), encoding="utf-8")

    # 2. One large 600-line TS file for outline / line-range reading
    big_ts = src / "big_engine.ts"
    big_lines = ["// Large module for outline and line-range benchmarks\n"]
    for i in range(60):
        big_lines.append(
            f"export function pipelineStep_{i:02d}(payload: Record<string, unknown>): string {{\n"
            f"  const key = 'step_{i:02d}';\n"
            f"  const val = String(payload[key] ?? 'default');\n"
            f"  const normalized = val.trim().toLowerCase();\n"
            f"  if (normalized.length === 0) return key;\n"
            f"  return `${{key}}:${{normalized}}`;\n"
            f"}}\n\n"
        )
    big_ts.write_text("".join(big_lines), encoding="utf-8")

    # 3. Large 2,000-key locale JSON + YAML with comments
    locales = root / "locales"
    locales.mkdir(exist_ok=True)
    locale_data = {
        f"section_{i // 50:02d}": {
            f"key_{i:04d}": f"Localized message number {i} for workflow verification"
            for i in range(s, s + 50)
        }
        for s in range(0, 2000, 50)
        for i in [s]
    }
    locale_data["section_15"]["target_key"] = "Exact nested value retrieved cleanly"
    en_json = locales / "en.json"
    en_json.write_text(json.dumps(locale_data, indent=2) + "\n", encoding="utf-8")

    config_yaml = root / "config.yaml"
    yaml_text = (
        "# Primary application configuration\n"
        "server:\n"
        "  host: 127.0.0.1 # loopback only\n"
        "  port: 8080 # default listen port\n"
        "  workers: 4\n"
        "features:\n"
        "  cache: true\n"
        "  telemetry: false # local stats only\n"
    )
    config_yaml.write_text(yaml_text, encoding="utf-8")

    # 4. 10,000-row SQLite DB + 5,000-row CSV
    db_path = root / "metrics.db"
    conn = sqlite3.connect(str(db_path))
    cur = conn.cursor()
    cur.execute(
        "CREATE TABLE events (id INTEGER PRIMARY KEY, cmd TEXT NOT NULL, ms INTEGER NOT NULL, ok INTEGER NOT NULL, project TEXT NOT NULL)"
    )
    cur.execute("CREATE INDEX idx_events_cmd ON events(cmd)")
    cmds = ["find", "read", "json", "edit", "replace", "run", "sql", "diff", "page", "port"]
    cur.executemany(
        "INSERT INTO events(cmd, ms, ok, project) VALUES (?, ?, ?, ?)",
        [
            (cmds[i % len(cmds)], (i * 17) % 400 + 2, 0 if i % 13 == 0 else 1, f"proj_{i % 8}")
            for i in range(10_000)
        ],
    )
    conn.commit()
    conn.close()

    csv_path = root / "events.csv"
    csv_lines = ["id,cmd,ms,ok,project\n"]
    csv_lines.extend(
        f"{i},{cmds[i % len(cmds)]},{(i * 17) % 400 + 2},{0 if i % 13 == 0 else 1},proj_{i % 8}\n"
        for i in range(5_000)
    )
    csv_path.write_text("".join(csv_lines), encoding="utf-8")

    # 5. Simulated noisy test runner script (~150 KB output, 3 buried failures)
    test_script = root / "fake_test_runner.py"
    test_script.write_text(
        "import sys\n"
        "for i in range(1, 2201):\n"
        "    print(f'ok {i:04d} - suites/module_{i % 40:02d}/case_{i:04d}.test.ts ({(i % 9) + 1}ms)')\n"
        "    if i in (712, 1455, 2103):\n"
        "        print(f'FAIL suites/module_{i % 40:02d}/case_{i:04d}.test.ts')\n"
        "        print(f'  AssertionError: expected status 200 for case_{i:04d}, received 500')\n"
        "        print(f'    at runCase (src/mod_01/service_01.ts:14:9)')\n"
        "print('Tests: 3 failed, 2197 passed, 2200 total')\n"
        "sys.exit(1)\n",
        encoding="utf-8",
    )

    # 6. Dedicated subdir for edit & replace mutation benchmarks (tracked so git diff untracked stays exact)
    mut = root / "mut"
    mut.mkdir()
    for i in range(120):
        (mut / f"item_{i:03d}.ts").write_text(
            f"export const label_{i:03d} = 'legacyToken';\nexport const count_{i:03d} = {i};\n",
            encoding="utf-8",
        )

    # 7. Git repository with 30 commits + 15 modified files + 5 untracked files
    git_env = os.environ.copy()
    git_env["GIT_AUTHOR_NAME"] = "Bench User"
    git_env["GIT_AUTHOR_EMAIL"] = "bench@example.com"
    git_env["GIT_COMMITTER_NAME"] = "Bench User"
    git_env["GIT_COMMITTER_EMAIL"] = "bench@example.com"
    subprocess.run(["git", "init", "-q", "-b", "main"], cwd=str(root), env=git_env, check=True)
    subprocess.run(["git", "config", "core.autocrlf", "false"], cwd=str(root), env=git_env, check=True)
    subprocess.run(["git", "add", "."], cwd=str(root), env=git_env, check=True)
    subprocess.run(["git", "commit", "-q", "-m", "Initial workspace"], cwd=str(root), env=git_env, check=True)

    history_file = src / "mod_00" / "service_00.ts"
    for c in range(1, 30):
        with open(history_file, "a", encoding="utf-8") as fh:
            fh.write(f"// revision {c:02d}\n")
        subprocess.run(["git", "add", str(history_file)], cwd=str(root), env=git_env, check=True)
        subprocess.run(
            ["git", "commit", "-q", "-m", f"Refine metric pipeline step {c:02d}"],
            cwd=str(root),
            env=git_env,
            check=True,
        )

    # Modify 15 files and create 5 untracked files for diff benchmark
    for m in range(15):
        p = root / ts_files[m * 7]
        p.write_text(p.read_text(encoding="utf-8") + f"// pending change {m}\n", encoding="utf-8")
    for u in range(5):
        (root / f"untracked_{u}.txt").write_text(f"scratch {u}\n", encoding="utf-8")

    return {
        "ts_files": ts_files,
        "rs_files": rs_files,
        "yaml_text": yaml_text,
        "file_count": 400,
    }


def bench_cli(
    name: str,
    category: str,
    cmd: list[str],
    cwd: Path,
    env: dict[str, str],
    runs: int,
    warmup: int,
    check_fn=None,
    baseline_cmd: list[str] | None = None,
    baseline_text: str | None = None,
    baseline_label: str = "raw/baseline",
    stdin_text: str | None = None,
    allow_exit: tuple[int, ...] = (0,),
    before_each=None,
) -> dict[str, object]:
    times: list[float] = []
    last_out = ""
    passed = True
    for i in range(warmup + runs):
        if before_each:
            before_each()
        code, out, err, ms = run_cmd(cmd, cwd, env, stdin_text=stdin_text)
        if code not in allow_exit:
            passed = False
        if check_fn and not check_fn(out, err, code):
            passed = False
        if i >= warmup:
            times.append(ms)
            last_out = out if out else err

    out_chars = len(last_out)
    out_tokens = count_tokens(last_out)

    base_times: list[float] = []
    base_out = baseline_text or ""
    if baseline_cmd is not None:
        base_runs = max(3, min(runs, 5))
        for i in range(1 + base_runs):
            if before_each:
                before_each()
            base_code, bout, berr, bms = run_cmd(baseline_cmd, cwd, env)
            if base_code not in allow_exit:
                raise RuntimeError(f"{name}: {baseline_label} exited {base_code}")
            if i >= 1:
                base_times.append(bms)
                base_out = bout if bout else berr

    base_chars = len(base_out)
    base_tokens = count_tokens(base_out) if base_out else 0
    # A whole file, raw log or differently scoped command is useful context.
    # These fixtures have no shared output check with the CLI under test.

    return {
        "name": name,
        "category": category,
        "passed": passed,
        "runs": runs,
        "p50Ms": round(pct(times, 50), 2),
        "p95Ms": round(pct(times, 95), 2),
        "timesMs": times,
        "minMs": round(min(times), 2) if times else 0.0,
        "maxMs": round(max(times), 2) if times else 0.0,
        "outChars": out_chars,
        "outTokens": out_tokens,
        "baselineLabel": baseline_label if (baseline_cmd or baseline_text is not None) else None,
        "baselineP50Ms": round(pct(base_times, 50), 2) if base_times else None,
        "baselineChars": base_chars if base_out else None,
        "baselineTokens": base_tokens if base_tokens else None,
        "equivalent": False,
        "tokenSavedPct": None,
        "speedup": None,
    }


def batch_matches(text, parts):
    sections = re.split(r"(?m)^=== \[(\d+)\] .*? ===\r?\n", text)
    if sections[0].strip() or len(sections) != 2 * len(parts) + 1:
        return False
    for i, part in enumerate(parts):
        # Strip transport-only navigation and summary footers for content
        # checks. Token counts still include them in both responses.
        body = re.sub(r"\n\d+ (?:declarations?|match(?:es)? in \d+ files?)$", "",
                      sections[2 * i + 2].rstrip())
        cli = re.sub(r"\nlines \d+-\d+ of \d+(?: · [^\n]*)?$", "", part.rstrip())
        if not body or sections[2 * i + 1] != str(i + 1) or body != cli:
            return False
    return True


def bench_mcp_suite(bykit: str, ws: Path, env: dict[str, str], runs: int) -> list[dict[str, object]]:
    """Measure persistent MCP stdio server: initialize/list, cold vs warm cache, and bykit_batch."""
    results: list[dict[str, object]] = []

    def start_server(budget: int | None = None):
        cmd = [bykit, "mcp", "--cwd", str(ws)]
        if budget is not None:
            cmd.extend(["--budget", str(budget)])
        return subprocess.Popen(
            cmd,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            env=env,
        )

    def rpc(proc, req_id: int, method: str, params: dict | None = None) -> tuple[dict, float]:
        msg = {"jsonrpc": "2.0", "id": req_id, "method": method}
        if params is not None:
            msg["params"] = params
        line = json.dumps(msg) + "\n"
        t0 = time.perf_counter()
        assert proc.stdin and proc.stdout
        proc.stdin.write(line)
        proc.stdin.flush()
        resp_line = proc.stdout.readline()
        ms = (time.perf_counter() - t0) * 1000.0
        return json.loads(resp_line), ms

    # 1. MCP initialize + tools/list (full startup + handshake)
    init_times: list[float] = []
    init_out = ""
    init_ok = True
    for _ in range(runs):
        t0 = time.perf_counter()
        p = start_server()
        r1, _ = rpc(
            p,
            1,
            "initialize",
            {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "bench", "version": "1"}},
        )
        r2, _ = rpc(p, 2, "tools/list")
        assert p.stdin
        p.stdin.close()
        p.wait(timeout=10)
        init_times.append((time.perf_counter() - t0) * 1000.0)
        instr = r1.get("result", {}).get("instructions", "")
        tools = r2.get("result", {}).get("tools", [])
        if not instr or "bykit_batch" not in instr or len(tools) != 8:
            init_ok = False
        # Include both response payloads in the token cost, as the timing does.
        init_out = json.dumps([r1["result"], r2["result"]], separators=(",", ":"))

    results.append(
        {
            "name": "mcp initialize + tools/list (8 tools + instructions)",
            "category": "MCP & Batch",
            "passed": init_ok,
            "runs": runs,
            "p50Ms": round(pct(init_times, 50), 2),
            "p95Ms": round(pct(init_times, 95), 2),
            "timesMs": init_times,
            "minMs": round(min(init_times), 2),
            "maxMs": round(max(init_times), 2),
            "outChars": len(init_out),
            "outTokens": count_tokens(init_out),
            "baselineLabel": None,
            "baselineP50Ms": None,
            "baselineChars": None,
            "baselineTokens": None,
            "tokenSavedPct": None,
            "speedup": None,
        }
    )

    # 2. Persistent MCP warm cached read (20 repeated reads) vs 20 CLI spawns
    p = start_server()
    rpc(p, 1, "initialize", {"protocolVersion": "2025-11-25", "capabilities": {}})
    # Cold read
    r_cold, cold_ms = rpc(
        p, 2, "tools/call", {"name": "bykit_read", "arguments": {"path": "src/big_engine.ts", "lines": "100:180"}}
    )
    warm_times: list[float] = []
    warm_ok = not r_cold.get("result", {}).get("isError", False)
    warm_text = ""
    for i in range(20):
        r, ms = rpc(
            p,
            10 + i,
            "tools/call",
            {"name": "bykit_read", "arguments": {"path": "src/big_engine.ts", "lines": "100:180"}},
        )
        warm_times.append(ms)
        if r.get("result", {}).get("isError"):
            warm_ok = False
        current = r["result"]["content"][0]["text"]
        warm_ok &= not i or current == warm_text
        warm_text = current

    # Baseline: 20 sequential CLI reads
    cli_single_times: list[float] = []
    for _ in range(20):
        code, cli_text, _, ms = run_cmd([bykit, "read", "src/big_engine.ts", "--lines", "100:180"], ws, env)
        # The CLI adds a navigation footer. Compare all requested source lines,
        # keeping the full responses (including footers) for token accounting.
        lines = cli_text.splitlines()[:81]
        warm_ok &= code == 0 and len(lines) == 81 and lines == warm_text.splitlines()[:81]
        cli_single_times.append(ms)

    results.append(
        {
            "name": "mcp warm cached bykit_read (per-call, 20x) vs CLI spawn",
            "category": "MCP & Batch",
            "passed": warm_ok,
            "runs": 20,
            "p50Ms": round(pct(warm_times, 50), 2),
            "p95Ms": round(pct(warm_times, 95), 2),
            "timesMs": warm_times,
            "minMs": round(min(warm_times), 2),
            "maxMs": round(max(warm_times), 2),
            "outChars": len(warm_text),
            "outTokens": count_tokens(warm_text),
            "baselineLabel": "CLI bykit read spawn",
            "baselineP50Ms": round(pct(cli_single_times, 50), 2),
            "baselineChars": len(cli_text),
            "baselineTokens": count_tokens(cli_text),
            "tokenSavedPct": round((1 - count_tokens(warm_text) / max(1, count_tokens(cli_text))) * 100, 1),
            "speedup": round(pct(cli_single_times, 50) / max(0.01, pct(warm_times, 50)), 2),
        }
    )

    # 3. MCP bykit_batch (12 mixed parallel requests) vs 12 sequential CLI invocations
    assert p.stdin
    p.stdin.close()
    p.wait(timeout=10)
    p = start_server(budget=16000)
    rpc(p, 1, "initialize", {"protocolVersion": "2025-11-25", "capabilities": {}})
    batch_requests = [
        {"cmd": "read", "path": "src/big_engine.ts", "lines": "1:40"},
        {"cmd": "read", "path": "src/mod_00/service_00.ts", "outline": True},
        {"cmd": "read", "path": "src/mod_05/service_03.ts", "lines": "1:30"},
        {"cmd": "read", "path": "src/mod_10/engine_02.rs"},
        {"cmd": "read", "path": "src/mod_15/worker_01.py"},
        {"cmd": "json", "path": "locales/en.json", "query": "section_15.target_key"},
        {"cmd": "json", "path": "locales/en.json", "keys": True},
        {"cmd": "symbol", "name": "computeScore_12_4", "paths": ["src"]},
        {"cmd": "symbol", "name": "Engine_7_2", "paths": ["src"]},
        {"cmd": "find", "pattern": "target_token_alpha: mod=14", "paths": ["src"], "fixed": True},
        {"cmd": "find", "pattern": "target_token_beta: rust_engine_09", "paths": ["src"], "fixed": True},
        {"cmd": "find", "pattern": "pipelineStep_42", "paths": ["src/big_engine.ts"], "fixed": True},
    ]
    batch_times: list[float] = []
    batch_ok = True
    batch_text = ""
    for i in range(runs):
        r, ms = rpc(
            p, 100 + i, "tools/call", {"name": "bykit_batch", "arguments": {"requests": batch_requests}}
        )
        if i >= 1:
            batch_times.append(ms)
        if r.get("result", {}).get("isError"):
            batch_ok = False
        current = r["result"]["content"][0]["text"]
        batch_ok &= not i or current == batch_text
        batch_text = current
    assert p.stdin
    p.stdin.close()
    p.wait(timeout=10)

    # 12 sequential CLI calls baseline (3 full loops)
    seq_cli_cmds = [
        [bykit, "read", "src/big_engine.ts", "--lines", "1:40"],
        [bykit, "read", "src/mod_00/service_00.ts", "--outline"],
        [bykit, "read", "src/mod_05/service_03.ts", "--lines", "1:30"],
        [bykit, "read", "src/mod_10/engine_02.rs"],
        [bykit, "read", "src/mod_15/worker_01.py"],
        [bykit, "json", "locales/en.json", "section_15.target_key"],
        [bykit, "json", "locales/en.json", "--keys"],
        [bykit, "symbol", "computeScore_12_4", "src"],
        [bykit, "symbol", "Engine_7_2", "src"],
        [bykit, "find", "-F", "target_token_alpha: mod=14", "src"],
        [bykit, "find", "-F", "target_token_beta: rust_engine_09", "src"],
        [bykit, "find", "-F", "pipelineStep_42", "src/big_engine.ts"],
    ]
    seq_totals: list[float] = []
    seq_out_combined = ""
    for loop in range(3):
        t0 = time.perf_counter()
        parts = []
        for c in seq_cli_cmds:
            code, out, _, _ = run_cmd(c, ws, env)
            batch_ok &= code == 0 and bool(out.strip())
            parts.append(out)
        seq_totals.append((time.perf_counter() - t0) * 1000.0)
        batch_ok &= batch_matches(batch_text, parts)
        seq_out_combined = "\n".join(parts)

    results.append(
        {
            "name": "mcp bykit_batch (12 mixed parallel queries) vs 12 CLI calls",
            "category": "MCP & Batch",
            "passed": batch_ok and "=== [12]" in batch_text,
            "runs": len(batch_times),
            "p50Ms": round(pct(batch_times, 50), 2),
            "p95Ms": round(pct(batch_times, 95), 2),
            "timesMs": batch_times,
            "minMs": round(min(batch_times), 2),
            "maxMs": round(max(batch_times), 2),
            "outChars": len(batch_text),
            "outTokens": count_tokens(batch_text),
            "baselineLabel": "12 sequential CLI calls",
            "baselineP50Ms": round(pct(seq_totals, 50), 2),
            "baselineChars": len(seq_out_combined),
            "baselineTokens": count_tokens(seq_out_combined),
            "tokenSavedPct": round((1.0 - count_tokens(batch_text) / max(1, count_tokens(seq_out_combined))) * 100.0, 1),
            "speedup": round(pct(seq_totals, 50) / max(0.01, pct(batch_times, 50)), 2),
        }
    )

    # 4. MCP bykit_batch 32-query max stress (parallel cached) vs 32 sequential CLI reads
    p = start_server(budget=32000)
    rpc(p, 1, "initialize", {"protocolVersion": "2025-11-25", "capabilities": {}})
    batch32 = [
        {"cmd": "read", "path": f"src/mod_{i % 20:02d}/service_{i % 10:02d}.ts", "lines": "1:15"}
        for i in range(32)
    ]
    b32_times: list[float] = []
    b32_ok = True
    b32_text = ""
    for i in range(runs):
        r, ms = rpc(p, 200 + i, "tools/call", {"name": "bykit_batch", "arguments": {"requests": batch32}})
        if i >= 1:
            b32_times.append(ms)
        if r.get("result", {}).get("isError"):
            b32_ok = False
        current = r["result"]["content"][0]["text"]
        b32_ok &= not i or current == b32_text
        b32_text = current
    assert p.stdin
    p.stdin.close()
    p.wait(timeout=10)

    cli32_totals: list[float] = []
    for _ in range(3):
        t0 = time.perf_counter()
        parts = []
        for req in batch32:
            code, out, _, _ = run_cmd([bykit, "read", req["path"], "--lines", "1:15"], ws, env)
            b32_ok &= code == 0 and len(out.splitlines()) >= 15
            parts.append(out)
        cli32_totals.append((time.perf_counter() - t0) * 1000.0)
        b32_ok &= batch_matches(b32_text, parts)
    cli32_text = "\n".join(parts)

    results.append(
        {
            "name": "mcp bykit_batch 32-query max stress vs 32 CLI spawns",
            "category": "MCP & Batch",
            "passed": b32_ok and "=== [32]" in b32_text,
            "runs": len(b32_times),
            "p50Ms": round(pct(b32_times, 50), 2),
            "p95Ms": round(pct(b32_times, 95), 2),
            "timesMs": b32_times,
            "minMs": round(min(b32_times), 2),
            "maxMs": round(max(b32_times), 2),
            "outChars": len(b32_text),
            "outTokens": count_tokens(b32_text),
            "baselineLabel": "32 sequential CLI spawns",
            "baselineP50Ms": round(pct(cli32_totals, 50), 2),
            "baselineChars": len(cli32_text),
            "baselineTokens": count_tokens(cli32_text),
            "tokenSavedPct": round((1 - count_tokens(b32_text) / max(1, count_tokens(cli32_text))) * 100, 1),
            "speedup": round(pct(cli32_totals, 50) / max(0.01, pct(b32_times, 50)), 2),
        }
    )

    for row in results:
        row["equivalent"] = row["passed"] and bool(row["baselineLabel"])
        if not row["equivalent"]:
            row["speedup"] = row["tokenSavedPct"] = None
    return results


def analyze_telemetry(stats_path: Path) -> dict[str, object] | None:
    if not stats_path.is_file():
        return None
    rows: list[dict] = []
    with open(stats_path, "r", encoding="utf-8", errors="replace") as fh:
        for line in fh:
            line = line.strip()
            if not line:
                continue
            try:
                rows.append(json.loads(line))
            except ValueError:
                continue
    if not rows:
        return None

    tz = dt.timezone(dt.timedelta(hours=3))
    max_ts = max(r.get("ts", 0) for r in rows)
    min_ts = min(r.get("ts", 0) for r in rows)

    def ver_key(v: str) -> tuple[int, ...]:
        try:
            return tuple(int(x) for x in v.split("."))
        except Exception:
            return (0,)

    # Version timeline (0.4.0+)
    by_ver: dict[str, list[dict]] = defaultdict(list)
    for r in rows:
        by_ver[r.get("v") or "unknown"].append(r)

    versions_out = []
    for v in sorted(by_ver.keys(), key=ver_key):
        if ver_key(v) < (0, 4, 0):
            continue
        rs = by_ver[v]
        fails = [r for r in rs if r.get("exit", 0) != 0]
        real_fails = [r for r in fails if r.get("reason") not in ("no_matches", "command_failed")]
        ms = [float(r["ms"]) for r in rs if isinstance(r.get("ms"), (int, float))]
        out_c = sum(r.get("outChars", 0) or 0 for r in rs)
        saved_c = sum(r.get("truncatedChars", 0) or 0 for r in rs)
        run_raw = sum(r.get("rawBytes", 0) or 0 for r in rs)
        run_out = sum(r.get("outChars", 0) or 0 for r in rs if r.get("rawBytes"))
        versions_out.append(
            {
                "version": v,
                "calls": len(rs),
                "fails": len(fails),
                "failPct": round(len(fails) / len(rs) * 100.0, 1),
                "realFails": len(real_fails),
                "realFailPct": round(len(real_fails) / len(rs) * 100.0, 1),
                "p50Ms": round(pct(ms, 50), 1),
                "p95Ms": round(pct(ms, 95), 1),
                "outChars": out_c,
                "savedChars": saved_c,
                "runRawBytes": run_raw,
                "runOutChars": run_out,
                "runCompressionPct": round((1.0 - run_out / run_raw) * 100.0, 1) if run_raw > 0 else None,
            }
        )

    # Daily usage trend (last 14 days)
    by_day: dict[str, dict[str, int]] = defaultdict(lambda: {"calls": 0, "fails": 0, "realFails": 0, "savedChars": 0})
    cutoff_14d = max_ts - 14 * 86400
    for r in rows:
        ts = r.get("ts", 0)
        if ts < cutoff_14d:
            continue
        day = dt.datetime.fromtimestamp(ts, tz).strftime("%Y-%m-%d")
        d = by_day[day]
        d["calls"] += 1
        d["savedChars"] += r.get("truncatedChars", 0) or 0
        if r.get("exit", 0) != 0:
            d["fails"] += 1
            if r.get("reason") not in ("no_matches", "command_failed"):
                d["realFails"] += 1
    daily = [{"date": k, **by_day[k]} for k in sorted(by_day.keys())]

    # Latest version + recent 0.4.12+ wave + post-0.4.12 (0.4.13+) breakdown
    latest_ver = sorted(by_ver.keys(), key=ver_key)[-1]
    latest_rows = by_ver[latest_ver]
    wave_rows = [r for r in rows if ver_key(r.get("v") or "0.0.0") >= (0, 4, 12)]
    post12_rows = [r for r in rows if ver_key(r.get("v") or "0.0.0") >= (0, 4, 13)]

    def summarize_cohort(cohort_rows: list[dict]) -> dict[str, object]:
        by_cmd: dict[str, list[dict]] = defaultdict(list)
        for r in cohort_rows:
            by_cmd[r.get("cmd", "?")].append(r)
        cmds_out = []
        for cmd, rs in sorted(by_cmd.items(), key=lambda kv: -len(kv[1])):
            ms = [float(r["ms"]) for r in rs if isinstance(r.get("ms"), (int, float))]
            fails = [r for r in rs if r.get("exit", 0) != 0]
            real_fails = [r for r in fails if r.get("reason") not in ("no_matches", "command_failed")]
            reasons = Counter(r.get("reason") or "none" for r in fails).most_common(5)
            cmds_out.append(
                {
                    "cmd": cmd,
                    "calls": len(rs),
                    "fails": len(fails),
                    "realFails": len(real_fails),
                    "p50Ms": round(pct(ms, 50), 1),
                    "p95Ms": round(pct(ms, 95), 1),
                    "maxMs": round(max(ms, default=0.0), 1),
                    "outChars": sum(r.get("outChars", 0) or 0 for r in rs),
                    "savedChars": sum(r.get("truncatedChars", 0) or 0 for r in rs),
                    "rawBytes": sum(r.get("rawBytes", 0) or 0 for r in rs),
                    "reasons": [{"reason": k, "count": v} for k, v in reasons],
                }
            )
        fails_all = [r for r in cohort_rows if r.get("exit", 0) != 0]
        real_fails_all = [r for r in fails_all if r.get("reason") not in ("no_matches", "command_failed")]
        ms_all = [float(r["ms"]) for r in cohort_rows if isinstance(r.get("ms"), (int, float))]
        run_raw = sum(r.get("rawBytes", 0) or 0 for r in cohort_rows)
        run_out = sum(r.get("outChars", 0) or 0 for r in cohort_rows if r.get("rawBytes"))
        friction = Counter(
            (r.get("cmd", "?"), r.get("reason") or "other")
            for r in cohort_rows
            if r.get("exit", 0) != 0 and r.get("reason") not in ("no_matches", "command_failed")
        ).most_common(12)
        return {
            "calls": len(cohort_rows),
            "fails": len(fails_all),
            "failPct": round(len(fails_all) / len(cohort_rows) * 100.0, 1) if cohort_rows else 0.0,
            "realFails": len(real_fails_all),
            "realFailPct": round(len(real_fails_all) / len(cohort_rows) * 100.0, 1) if cohort_rows else 0.0,
            "p50Ms": round(pct(ms_all, 50), 1),
            "p95Ms": round(pct(ms_all, 95), 1),
            "savedChars": sum(r.get("truncatedChars", 0) or 0 for r in cohort_rows),
            "runRawBytes": run_raw,
            "runOutChars": run_out,
            "runCompressionPct": round((1.0 - run_out / run_raw) * 100.0, 1) if run_raw > 0 else None,
            "mcpCalls": sum(1 for r in cohort_rows if str(r.get("cmd", "")).startswith("mcp.")),
            "byCmd": cmds_out,
            "friction": [{"cmd": c, "reason": r, "count": n} for (c, r), n in friction],
        }

    wave_summary = summarize_cohort(wave_rows)
    post12_summary = summarize_cohort(post12_rows)
    latest_summary = summarize_cohort(latest_rows)

    # Top real failure reasons in last 7 days
    cutoff_7d = max_ts - 7 * 86400
    rows_7d = [r for r in rows if r.get("ts", 0) >= cutoff_7d]
    friction_7d = Counter(
        (r.get("cmd", "?"), r.get("reason") or "other")
        for r in rows_7d
        if r.get("exit", 0) != 0 and r.get("reason") not in ("no_matches", "command_failed")
    ).most_common(12)

    mcp_total = sum(1 for r in rows if str(r.get("cmd", "")).startswith("mcp."))
    total_saved = sum(r.get("truncatedChars", 0) or 0 for r in rows)
    total_out = sum(r.get("outChars", 0) or 0 for r in rows)
    total_run_raw = sum(r.get("rawBytes", 0) or 0 for r in rows)
    total_run_out = sum(r.get("outChars", 0) or 0 for r in rows if r.get("rawBytes"))

    return {
        "totalRecords": len(rows),
        "firstTs": dt.datetime.fromtimestamp(min_ts, tz).strftime("%Y-%m-%d %H:%M"),
        "lastTs": dt.datetime.fromtimestamp(max_ts, tz).strftime("%Y-%m-%d %H:%M"),
        "latestVersion": latest_ver,
        "latestCalls": len(latest_rows),
        "waveLabel": f"0.4.12..{latest_ver}",
        "recentWave": wave_summary,
        "post0412Label": f"0.4.13..{latest_ver}",
        "post0412": post12_summary,
        "mcpCallsAllTime": mcp_total,
        "totalOutChars": total_out,
        "totalSavedChars": total_saved,
        "totalRunRawBytes": total_run_raw,
        "totalRunOutChars": total_run_out,
        "versions": versions_out,
        "daily14d": daily,
        "latestByCmd": wave_summary["byCmd"],
        "latestVersionByCmd": latest_summary["byCmd"],
        "frictionLatest": wave_summary["friction"],
        "friction7d": [{"cmd": c, "reason": r, "count": n} for (c, r), n in friction_7d],
    }


def audit_live_sessions(bykit: str, env: dict[str, str], ws: Path) -> dict[str, object]:
    """Scan recent Claude Code & Codex transcripts (last 48h) and measure real-world hook capture on this binary."""
    home = Path(os.environ.get("USERPROFILE") or os.environ.get("HOME") or "")
    cutoff = time.time() - 48 * 3600
    claude_sessions = 0
    claude_with_bykit_mcp = 0
    claude_bash_cmds: list[tuple[str, str]] = []
    claude_bykit_direct = 0

    claude_root = home / ".claude" / "projects"
    if claude_root.is_dir():
        recent_files = sorted(
            [
                jf
                for jf in claude_root.rglob("*.jsonl")
                if jf.is_file() and jf.stat().st_mtime >= cutoff
            ],
            key=lambda p: p.stat().st_mtime,
            reverse=True,
        )
        for jf in recent_files:
            claude_sessions += 1
            saw_mcp = False
            sess_cwd = ""
            try:
                for line in jf.read_text(encoding="utf-8", errors="replace").splitlines():
                    if not line.strip():
                        continue
                    d = json.loads(line)
                    if d.get("cwd"):
                        sess_cwd = str(d["cwd"])
                    if d.get("type") == "attachment":
                        att = d.get("attachment") or {}
                        if att.get("type") == "environment":
                            wd = (att.get("snapshot") or {}).get("workingDirectory")
                            if wd:
                                sess_cwd = str(wd)
                        if att.get("type") == "mcp_instructions_delta" and "bykit" in str(att.get("addedNames", [])):
                            saw_mcp = True
                    msg = d.get("message")
                    if isinstance(msg, dict) and isinstance(msg.get("content"), list):
                        for c in msg["content"]:
                            if isinstance(c, dict) and c.get("type") == "tool_use":
                                name = str(c.get("name", ""))
                                inp = c.get("input") if isinstance(c.get("input"), dict) else {}
                                if "bykit" in name.lower():
                                    claude_bykit_direct += 1
                                elif name == "Bash":
                                    cmd = str(inp.get("command", "")).strip()
                                    if cmd:
                                        if "bykit " in cmd or cmd.startswith("bykit"):
                                            claude_bykit_direct += 1
                                        cwd = sess_cwd or str(ws)
                                        claude_bash_cmds.append((cmd, cwd))
            except Exception:
                continue
            if saw_mcp:
                claude_with_bykit_mcp += 1

    # Replay the 300 most recent non-bykit Bash commands (newest sessions first) through live `bykit hook claude`
    sample = [
        pair
        for pair in claude_bash_cmds
        if not pair[0].startswith("bykit") and " bykit " not in pair[0]
    ][:300]
    rewritten_total = 0
    rewritten_semicolon = 0
    msys_cd_prefix = 0
    rewritten_kinds: Counter[str] = Counter()
    for cmd, cwd_str in sample:
        if cmd.startswith("cd /") and " && " in cmd:
            msys_cd_prefix += 1
        use_cwd = cwd_str if Path(cwd_str).is_dir() else str(ws)
        payload = json.dumps(
            {
                "hook_event_name": "PreToolUse",
                "cwd": use_cwd,
                "tool_name": "Bash",
                "tool_input": {"command": cmd},
            }
        )
        code, out, _, _ = run_cmd([bykit, "hook", "claude"], Path(use_cwd), env, stdin_text=payload)
        if code == 0 and out.strip():
            rewritten_total += 1
            if ";" in cmd:
                rewritten_semicolon += 1
            try:
                new_cmd = json.loads(out)["hookSpecificOutput"]["updatedInput"]["command"]
                for token in ("bykit find", "bykit read", "bykit run", "bykit diff"):
                    if token in new_cmd:
                        rewritten_kinds[token] += 1
                        break
            except Exception:
                rewritten_kinds["other"] += 1

    return {
        "windowHours": 48,
        "claudeSessions": claude_sessions,
        "claudeSessionsWithBykitMcp": claude_with_bykit_mcp,
        "claudeBashCommands": len(claude_bash_cmds),
        "claudeBykitDirect": claude_bykit_direct,
        "hookReplaySample": len(sample),
        "hookReplayCaptured": rewritten_total,
        "hookReplayCapturePct": round(rewritten_total / len(sample) * 100.0, 1) if sample else 0.0,
        "hookReplaySemicolonCaptured": rewritten_semicolon,
        "msysCdPrefixCount": msys_cd_prefix,
        "hookReplayByTarget": [{"target": k, "count": v} for k, v in rewritten_kinds.most_common()],
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--bykit", default=shutil.which("bykit") or "bykit")
    ap.add_argument("--runs", type=int, default=9)
    ap.add_argument("--warmup", type=int, default=2)
    ap.add_argument(
        "--stats",
        default=os.path.join(os.environ.get("LOCALAPPDATA", ""), "bykit", "stats.jsonl"),
    )
    ap.add_argument("--fixtures-only", action="store_true",
                    help="Skip local telemetry and personal session history for shareable reports")
    ap.add_argument("--compare", help="Optional baseline perf JSON (e.g. perf-0.4.12-windows.json) for delta comparison")
    ap.add_argument("--json", dest="json_out", help="Write full results JSON here")
    args = ap.parse_args()

    bykit = str(Path(args.bykit).resolve()) if Path(args.bykit).exists() else args.bykit
    ver_out = subprocess.run([bykit, "--version"], capture_output=True, text=True, check=True).stdout.strip()
    print(f"Benchmarking: {ver_out} ({bykit}), runs={args.runs}, warmup={args.warmup}", flush=True)

    with tempfile.TemporaryDirectory(prefix="bykit_perf_") as tmp:
        tmp_path = Path(tmp)
        ws = tmp_path / "ws"
        state = tmp_path / "state"
        ws.mkdir()
        state.mkdir()
        env = make_env(state)
        meta = build_workspace(ws)
        runs = args.runs
        warm = args.warmup

        benchmarks: list[dict[str, object]] = []

        # --- Category 1: Search & Code Navigation ---
        benchmarks.append(
            bench_cli(
                "find literal (400 files, --max 20)",
                "Search & Navigation",
                [bykit, "find", "-F", "target_token_alpha", "src", "--max", "20"],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "target_token_alpha" in o,
                baseline_cmd=["git", "grep", "-n", "-F", "target_token_alpha", "src"],
                baseline_label="git grep (unpaged)",
            )
        )
        benchmarks.append(
            bench_cli(
                "find regex + glob + context (-C 2)",
                "Search & Navigation",
                [bykit, "find", "target_token_alpha|target_token_beta", "src", "-g", "*.ts", "-C", "2", "--max", "15"],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "service_" in o and ".rs" not in o,
                baseline_cmd=["git", "grep", "-n", "-E", "-C2", "target_token_alpha|target_token_beta", "--", "src/*.ts"],
                baseline_label="git grep -E -C2",
            )
        )
        benchmarks.append(
            bench_cli(
                "find --include '*.ts' alias + --max 15 (0.4.13+)",
                "Search & Navigation",
                [bykit, "find", "-F", "target_token_alpha", "src", "--include", "*.ts", "--max", "15"],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "service_" in o and ".rs" not in o,
                baseline_cmd=["git", "grep", "-n", "-F", "target_token_alpha", "--", "src/*.ts"],
                baseline_label="git grep (unpaged)",
            )
        )
        benchmarks.append(
            bench_cli(
                "find --count (400 files)",
                "Search & Navigation",
                [bykit, "find", "-F", "target_token_alpha", "src", "--count"],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "service_00.ts" in o,
                baseline_cmd=["git", "grep", "-c", "-F", "target_token_alpha", "src"],
                baseline_label="git grep -c",
            )
        )
        benchmarks.append(
            bench_cli(
                "symbol declaration lookup + --body (400 files)",
                "Search & Navigation",
                [bykit, "symbol", "computeScore_12_4", "src", "--body"],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "computeScore_12_4" in o and "return needle" in o,
                baseline_text=(ws / "src/mod_12/service_04.ts").read_text(encoding="utf-8"),
                baseline_label="reading whole file",
            )
        )
        benchmarks.append(
            bench_cli(
                "refs grouped symbol uses (400 files)",
                "Search & Navigation",
                [bykit, "refs", "formatMetric", "src"],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "formatMetric" in o,
                baseline_cmd=["git", "grep", "-n", "formatMetric", "src"],
                baseline_label="git grep (unpaged)",
            )
        )
        benchmarks.append(
            bench_cli(
                "deps 1st-degree import graph",
                "Search & Navigation",
                [bykit, "deps", "src/mod_00/service_00.ts", "src"],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "service_01.ts" in o,
            )
        )
        benchmarks.append(
            bench_cli(
                "map --depth 3 repo overview (400 files)",
                "Search & Navigation",
                [bykit, "map", ".", "--depth", "3"],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "src/" in o and "mod_00" in o,
                baseline_cmd=["git", "ls-files"],
                baseline_label="git ls-files (flat list)",
            )
        )

        # --- Category 2: File Reading & Multi-File ---
        big_full = (ws / "src/big_engine.ts").read_text(encoding="utf-8")
        benchmarks.append(
            bench_cli(
                "read --lines 100:180 (600-line TS)",
                "File Reading",
                [bykit, "read", "src/big_engine.ts", "--lines", "100:180"],
                ws,
                env,
                runs,
                warm,
                # Every line of the range, plain or, up to 0.4.36, behind its number.
                check_fn=lambda o, e, c: (
                    [re.sub(r"^\d+: ?", "", line) for line in o.splitlines()[:82] if line != "100:180"][:81]
                    == big_full.splitlines()[99:180]
                ),
                baseline_text=big_full,
                baseline_label="full file read",
            )
        )
        benchmarks.append(
            bench_cli(
                "read --outline (600-line TS, 60 functions)",
                "File Reading",
                [bykit, "read", "src/big_engine.ts", "--outline"],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "pipelineStep_00" in o and "pipelineStep_59" in o,
                baseline_text=big_full,
                baseline_label="full file read",
            )
        )
        benchmarks.append(
            bench_cli(
                "read --rev HEAD --lines 1:40 (git history read)",
                "File Reading",
                [bykit, "read", "--rev", "HEAD", "--lines", "1:40", "--", "src/big_engine.ts"],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "pipelineStep_00" in o,
                baseline_cmd=["git", "show", "HEAD:src/big_engine.ts"],
                baseline_label="raw git show HEAD:file",
            )
        )
        benchmarks.append(
            bench_cli(
                "read multi-file inline ranges (4 files, 1 call)",
                "File Reading",
                [
                    bykit,
                    "read",
                    "src/mod_00/service_00.ts:1-20",
                    "src/mod_05/service_03.ts:1-20",
                    "src/mod_10/engine_02.rs:1-10",
                    "src/mod_15/worker_01.py:1-5",
                ],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "==> src/mod_00/service_00.ts:1-20 <==" in o and "==> src/mod_15/worker_01.py:1-5 <==" in o,
                baseline_text="\n".join(
                    (ws / p).read_text(encoding="utf-8")
                    for p in (
                        "src/mod_00/service_00.ts",
                        "src/mod_05/service_03.ts",
                        "src/mod_10/engine_02.rs",
                        "src/mod_15/worker_01.py",
                    )
                ),
                baseline_label="4 full file reads",
            )
        )

        # CLI batch (12 mixed parallel requests) — write plan outside ws so git untracked count stays exact
        plan_file = tmp_path / "plan.json"
        plan_file.write_text(
            json.dumps(
                [
                    {"cmd": "read", "path": "src/big_engine.ts", "lines": "1:40"},
                    {"cmd": "read", "path": "src/mod_00/service_00.ts", "outline": True},
                    {"cmd": "read", "path": "src/mod_05/service_03.ts", "lines": "1:30"},
                    {"cmd": "read", "path": "src/mod_10/engine_02.rs"},
                    {"cmd": "read", "path": "src/mod_15/worker_01.py"},
                    {"cmd": "json", "path": "locales/en.json", "query": "section_15.target_key"},
                    {"cmd": "json", "path": "locales/en.json", "keys": True},
                    {"cmd": "symbol", "name": "computeScore_12_4", "paths": ["src"]},
                    {"cmd": "symbol", "name": "Engine_7_2", "paths": ["src"]},
                    {"cmd": "find", "pattern": "target_token_alpha: mod=14", "paths": ["src"], "fixed": True},
                    {"cmd": "find", "pattern": "target_token_beta: rust_engine_09", "paths": ["src"], "fixed": True},
                    {"cmd": "find", "pattern": "pipelineStep_42", "paths": ["src/big_engine.ts"], "fixed": True},
                ]
            ),
            encoding="utf-8",
        )
        benchmarks.append(
            bench_cli(
                "batch CLI --file plan.json (12 parallel queries)",
                "MCP & Batch",
                [bykit, "batch", "--file", str(plan_file)],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "=== [12]" in o,
            )
        )

        # --- Category 3: Persistent MCP Server & Cache ---
        benchmarks.extend(bench_mcp_suite(bykit, ws, env, runs))

        # --- Category 4: Structured Data (JSON / YAML / SQLite / CSV) ---
        en_raw = (ws / "locales/en.json").read_text(encoding="utf-8")
        benchmarks.append(
            bench_cli(
                "json deep key query (2,000-key file)",
                "Structured Data",
                [bykit, "json", "locales/en.json", "section_15.target_key"],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "Exact nested value" in o,
                baseline_text=en_raw,
                baseline_label="reading full JSON",
            )
        )
        benchmarks.append(
            bench_cli(
                "json --keys (2,000-key file)",
                "Structured Data",
                [bykit, "json", "locales/en.json", "--keys"],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "section_00" in o and "section_39" in o,
                baseline_text=en_raw,
                baseline_label="reading full JSON",
            )
        )
        yaml_orig = str(meta["yaml_text"])
        benchmarks.append(
            bench_cli(
                "json --set nested YAML (comment-preserving)",
                "Structured Data",
                [bykit, "json", "config.yaml", "--set", "server.port=8443"],
                ws,
                env,
                runs,
                warm,
                before_each=lambda: (ws / "config.yaml").write_text(yaml_orig, encoding="utf-8"),
                check_fn=lambda o, e, c: "port: 8443 # default listen port" in (ws / "config.yaml").read_text(encoding="utf-8"),
            )
        )
        benchmarks.append(
            bench_cli(
                "sql aggregate query (10,000-row SQLite DB)",
                "Structured Data",
                [
                    bykit,
                    "sql",
                    "metrics.db",
                    "SELECT cmd, COUNT(*) AS n, ROUND(AVG(ms),1) AS avg_ms FROM events GROUP BY cmd ORDER BY n DESC",
                ],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "find" in o and "1000" in o,
                baseline_cmd=[
                    sys.executable,
                    "-c",
                    "import sqlite3; c=sqlite3.connect('metrics.db'); print('\\n'.join(str(r) for r in c.execute('SELECT cmd, COUNT(*), ROUND(AVG(ms),1) FROM events GROUP BY cmd ORDER BY 2 DESC')))",
                ],
                baseline_label="python -c sqlite3",
            )
        )
        benchmarks.append(
            bench_cli(
                "sql read-only query on 5,000-row CSV",
                "Structured Data",
                [bykit, "sql", "events.csv", "SELECT cmd, COUNT(*) AS n FROM data WHERE ok='0' GROUP BY cmd ORDER BY n DESC"],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "find" in o,
                baseline_text=(ws / "events.csv").read_text(encoding="utf-8"),
                baseline_label="reading raw CSV",
            )
        )

        # --- Category 5: Editing, Bulk Replace & Git ---
        edit_patch = (
            "*** mut/item_000.ts\n"
            "-export const label_000 = 'legacyToken';\n"
            "+export const label_000 = 'modernToken';\n"
            "*** mut/item_001.ts\n"
            "-export const label_001 = 'legacyToken';\n"
            "+export const label_001 = 'modernToken';\n"
            "*** mut/item_002.ts\n"
            "-export const label_002 = 'legacyToken';\n"
            "+export const label_002 = 'modernToken';\n"
        )

        def reset_edit_files():
            for i in range(3):
                (ws / f"mut/item_{i:03d}.ts").write_text(
                    f"export const label_{i:03d} = 'legacyToken';\nexport const count_{i:03d} = {i};\n",
                    encoding="utf-8",
                )

        benchmarks.append(
            bench_cli(
                "edit atomic 3-file raw patch",
                "Edit, Replace & Git",
                [bykit, "edit"],
                ws,
                env,
                runs,
                warm,
                stdin_text=edit_patch,
                before_each=reset_edit_files,
                check_fn=lambda o, e, c: "modernToken" in (ws / "mut/item_002.ts").read_text(encoding="utf-8"),
            )
        )
        reset_edit_files()

        del_patch = (
            "*** Begin Patch\n"
            "*** Delete File: mut/item_001.ts\n"
            "\n"
            "*** Update File: mut/item_000.ts\n"
            "-export const label_000 = 'legacyToken';\n"
            "+export const label_000 = 'modernToken';\n"
            "*** End Patch\n"
        )
        benchmarks.append(
            bench_cli(
                "edit atomic update + *** Delete File: (0.4.14+)",
                "Edit, Replace & Git",
                [bykit, "edit"],
                ws,
                env,
                runs,
                warm,
                stdin_text=del_patch,
                before_each=reset_edit_files,
                check_fn=lambda o, e, c: (
                    "deleted mut/item_001.ts" in o
                    and not (ws / "mut/item_001.ts").exists()
                    and "modernToken" in (ws / "mut/item_000.ts").read_text(encoding="utf-8")
                ),
            )
        )
        reset_edit_files()
        benchmarks.append(
            bench_cli(
                "edit --check dry-run delete ('would delete')",
                "Edit, Replace & Git",
                [bykit, "edit", "--check"],
                ws,
                env,
                runs,
                warm,
                stdin_text=del_patch,
                before_each=reset_edit_files,
                check_fn=lambda o, e, c: "would delete mut/item_001.ts" in o and (ws / "mut/item_001.ts").exists(),
            )
        )
        reset_edit_files()

        benchmarks.append(
            bench_cli(
                "replace dry-run (120 files, parallel scanner)",
                "Edit, Replace & Git",
                [bykit, "replace", "legacyToken", "modernToken", "mut"],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "120 matches in 120 files" in o,
            )
        )
        benchmarks.append(
            bench_cli(
                "diff compact summary (15 modified + 5 untracked)",
                "Edit, Replace & Git",
                [bykit, "diff"],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "untracked: 5" in o,
                baseline_cmd=["git", "diff"],
                baseline_label="raw git diff",
            )
        )
        benchmarks.append(
            bench_cli(
                "history (30-commit file log)",
                "Edit, Replace & Git",
                [bykit, "history", "src/mod_00/service_00.ts", "--limit", "30"],
                ws,
                env,
                runs,
                warm,
                check_fn=lambda o, e, c: "Refine metric pipeline step 29" in o,
                baseline_cmd=["git", "log", "-n", "30", "--", "src/mod_00/service_00.ts"],
                baseline_label="raw git log -n 30",
            )
        )

        # --- Category 6: Run Compression, Hook Overhead & Port ---
        benchmarks.append(
            bench_cli(
                "run noisy test output digest (~150 KB, 3 failures)",
                "Run, Hook & OS",
                [bykit, "run", "--", sys.executable, "fake_test_runner.py"],
                ws,
                env,
                max(5, runs // 2),
                1,
                allow_exit=(1,),
                check_fn=lambda o, e, c: (
                    all(case in (o + e) for case in ("case_0712", "case_1455", "case_2103", "log:"))
                ),
                baseline_cmd=[sys.executable, "fake_test_runner.py"],
                baseline_label="raw test output",
            )
        )

        # Stdin log evidence filter (`bykit log -`, 0.4.13+) on the ~150 KB failing test output
        _, noisy_raw, _, _ = run_cmd([sys.executable, "fake_test_runner.py"], ws, env)
        benchmarks.append(
            bench_cli(
                "log - stdin filter (~150 KB log, 0.4.13+)",
                "Run, Hook & OS",
                [bykit, "log", "-", "--match", "AssertionError"],
                ws,
                env,
                runs,
                warm,
                stdin_text=noisy_raw,
                baseline_text=noisy_raw,
                baseline_label="raw 150 KB log",
                check_fn=lambda o, e, c: all(case in o for case in ("case_0712", "case_1455", "case_2103")),
            )
        )

        # Hook overhead across 9 representative events (0.4.11-0.4.15 rules + fail-open)
        hook_events = [
            (json.dumps({"hook_event_name": "PreToolUse", "cwd": str(ws), "tool_name": "Bash", "tool_input": {"command": "cargo test 2>&1 | tail -n 50"}}), True),
            (json.dumps({"hook_event_name": "PreToolUse", "cwd": str(ws), "tool_name": "Bash", "tool_input": {"command": "timeout 120 cargo clippy --all-targets -- -D warnings 2>&1 | tail -n 30"}}), True),
            (json.dumps({"hook_event_name": "PreToolUse", "cwd": str(ws), "tool_name": "Bash", "tool_input": {"command": "grep -rn target_token_alpha --include='*.ts' src/ | head -15"}}), True),
            (json.dumps({"hook_event_name": "PreToolUse", "cwd": str(ws), "tool_name": "Bash", "tool_input": {"command": "sed -n 1,25p src/big_engine.ts; echo ----; sed -n 100,130p src/big_engine.ts"}}), False),
            (json.dumps({"hook_event_name": "PreToolUse", "cwd": str(ws), "tool_name": "Bash", "tool_input": {"command": "grep -rn target_token_alpha src; grep -rn target_token_beta src"}}), False),
            (json.dumps({"hook_event_name": "PreToolUse", "cwd": str(ws), "tool_name": "Bash", "tool_input": {"command": "git show HEAD:src/big_engine.ts | sed -n 1,20p"}}), True),
            (json.dumps({"hook_event_name": "PreToolUse", "cwd": str(ws), "tool_name": "Bash", "tool_input": {"command": "git diff --staged -- src/big_engine.ts"}}), True),
            (json.dumps({"hook_event_name": "PreToolUse", "cwd": str(ws), "tool_name": "Bash", "tool_input": {"command": "git status -s"}}), False),
            (json.dumps({"hook_event_name": "PreToolUse", "cwd": str(ws), "tool_name": "Bash", "tool_input": {"command": "cat src/big_engine.ts; echo ok"}}), False),
        ]
        hook_times: list[float] = []
        hook_ok = True
        hook_sample = ""
        for loop in range(warm + runs):
            for idx, (ev, expect_rewrite) in enumerate(hook_events):
                code, out, _, ms = run_cmd([bykit, "hook", "claude"], ws, env, stdin_text=ev)
                if code != 0:
                    hook_ok = False
                if expect_rewrite and "bykit" not in out:
                    hook_ok = False
                if not expect_rewrite and out.strip() != "":
                    hook_ok = False
                if loop >= warm:
                    hook_times.append(ms)
                    if idx == 0:
                        hook_sample = out

        benchmarks.append(
            {
                "name": "hook claude 9-rule mix (incl. ';' chains & fail-open)",
                "category": "Run, Hook & OS",
                "passed": hook_ok,
                "runs": len(hook_times),
                "p50Ms": round(pct(hook_times, 50), 2),
                "p95Ms": round(pct(hook_times, 95), 2),
                "timesMs": hook_times,
                "minMs": round(min(hook_times), 2),
                "maxMs": round(max(hook_times), 2),
                "outChars": len(hook_sample),
                "outTokens": count_tokens(hook_sample),
                "baselineLabel": None,
                "baselineP50Ms": None,
                "baselineChars": None,
                "baselineTokens": None,
                "tokenSavedPct": None,
                "speedup": None,
            }
        )

        # Hook `--self` off-PATH + `BYKIT_DISABLE_HOOK=1` latency & safety verification (0.4.14+)
        off_path_env = env.copy()
        off_path_env["PATH"] = ""
        dis_env = env.copy()
        dis_env["BYKIT_DISABLE_HOOK"] = "1"
        read_ev = json.dumps({"hook_event_name": "PreToolUse", "cwd": str(ws), "tool_name": "Bash", "tool_input": {"command": "cat src/big_engine.ts"}})
        self_times: list[float] = []
        self_ok = True
        self_sample = ""
        for i in range(warm + runs):
            c1, o1, _, m1 = run_cmd([bykit, "hook", "claude", "--self"], ws, off_path_env, stdin_text=read_ev)
            c2, o2, _, _ = run_cmd([bykit, "hook", "claude", "--self"], ws, dis_env, stdin_text=read_ev)
            if c1 != 0 or c2 != 0 or o2.strip() != "" or "read -- src/big_engine.ts" not in o1:
                self_ok = False
            else:
                rew_cmd = json.loads(o1)["hookSpecificOutput"]["updatedInput"]["command"]
                if rew_cmd.startswith("bykit "):
                    self_ok = False
            if i >= warm:
                self_times.append(m1)
                self_sample = o1

        benchmarks.append(
            {
                "name": "hook --self (empty PATH) + BYKIT_DISABLE_HOOK (0.4.14+)",
                "category": "Run, Hook & OS",
                "passed": self_ok,
                "runs": len(self_times),
                "p50Ms": round(pct(self_times, 50), 2),
                "p95Ms": round(pct(self_times, 95), 2),
                "timesMs": self_times,
                "minMs": round(min(self_times), 2),
                "maxMs": round(max(self_times), 2),
                "outChars": len(self_sample),
                "outTokens": count_tokens(self_sample),
                "baselineLabel": None,
                "baselineP50Ms": None,
                "baselineChars": None,
                "baselineTokens": None,
                "tokenSavedPct": None,
                "speedup": None,
            }
        )

        # Global setup --all --binary + idempotency + uninstall in isolated fake HOME (0.4.13-0.4.14)
        setup_times: list[float] = []
        setup_ok = True
        setup_sample = ""
        for i in range(max(3, runs // 2)):
            fake_home = tmp_path / f"fake_home_{i}"
            fake_home.mkdir()
            s_env = env.copy()
            s_env["HOME"] = str(fake_home)
            s_env["USERPROFILE"] = str(fake_home)
            c1, o1, _, m1 = run_cmd([bykit, "setup", "--global", "--all", "--binary", bykit], ws, s_env)
            c2, o2, _, _ = run_cmd([bykit, "setup", "--global", "--all", "--binary", bykit], ws, s_env)
            c3, o3, _, _ = run_cmd([bykit, "setup", "--global", "--uninstall", "--all"], ws, s_env)
            if c1 != 0 or c2 != 0 or c3 != 0 or "Already configured" not in o2:
                setup_ok = False
            setup_times.append(m1)
            setup_sample = o1

        benchmarks.append(
            {
                "name": "setup --global --all --binary (isolated home, install twice + uninstall check)",
                "category": "Run, Hook & OS",
                "passed": setup_ok,
                "runs": len(setup_times),
                "p50Ms": round(pct(setup_times, 50), 2),
                "p95Ms": round(pct(setup_times, 95), 2),
                "timesMs": setup_times,
                "minMs": round(min(setup_times), 2),
                "maxMs": round(max(setup_times), 2),
                "outChars": len(setup_sample),
                "outTokens": count_tokens(setup_sample),
                "baselineLabel": None,
                "baselineP50Ms": None,
                "baselineChars": None,
                "baselineTokens": None,
                "tokenSavedPct": None,
                "speedup": None,
            }
        )

        # Native port lookup against a real open TCP listener
        sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        sock.bind(("127.0.0.1", 0))
        sock.listen(1)
        port = sock.getsockname()[1]
        try:
            ps_cmd = (
                ["powershell", "-NoProfile", "-Command", f"Get-NetTCPConnection -LocalPort {port} | Select-Object LocalPort,OwningProcess"]
                if os.name == "nt"
                else None
            )
            benchmarks.append(
                bench_cli(
                    "port listener lookup (native OS snapshot)",
                    "Run, Hook & OS",
                    [bykit, "port", str(port)],
                    ws,
                    env,
                    runs,
                    warm,
                    check_fn=lambda o, e, c: str(os.getpid()) in o,
                    baseline_cmd=ps_cmd,
                    baseline_label="PowerShell Get-NetTCPConnection" if ps_cmd else "os",
                )
            )
        finally:
            sock.close()

        session_audit = None if args.fixtures_only else audit_live_sessions(bykit, env, ws)

    telemetry = analyze_telemetry(Path(args.stats)) if args.stats and not args.fixtures_only else None

    comparison = None
    if args.compare and Path(args.compare).is_file():
        old = json.loads(Path(args.compare).read_text(encoding="utf-8"))
        old_by_name = {item["name"]: item for item in old.get("benchmarks", [])}
        deltas = []
        for item in benchmarks:
            prev = old_by_name.get(item["name"])
            if not prev or not prev.get("passed") or not item["passed"]:
                continue
            p_old = float(prev.get("p50Ms") or 0.0)
            p_new = float(item.get("p50Ms") or 0.0)
            delta_ms = round(p_new - p_old, 2)
            delta_pct = round(((p_new - p_old) / p_old) * 100.0, 1) if p_old > 0 else 0.0
            deltas.append(
                {
                    "name": item["name"],
                    "category": item["category"],
                    "oldP50Ms": p_old,
                    "newP50Ms": p_new,
                    "deltaMs": delta_ms,
                    "deltaPct": delta_pct,
                }
            )
        comparison = {
            "baselineVersion": old.get("bykitVersion", "baseline"),
            "baselineGeneratedAt": old.get("generatedAt", ""),
            "matchedCount": len(deltas),
            "deltas": deltas,
        }

    # Per-run values are only for paired evidence. Published reports keep summaries.
    if os.environ.get("BYKIT_BENCH_SAMPLES") != "1":
        for item in benchmarks:
            item.pop("timesMs", None)

    payload = {
        "generatedAt": dt.datetime.now(dt.timezone(dt.timedelta(hours=3))).strftime("%Y-%m-%d %H:%M:%S +03:00"),
        "bykitVersion": ver_out,
        "tokenMethod": TOKEN_METHOD,
        "environment": {
            "os": f"{platform.system()} {platform.release()}",
            "arch": platform.machine(),
            "cpus": os.cpu_count(),
            "python": platform.python_version(),
        },
        "benchmarks": benchmarks,
        "telemetry": telemetry,
        "sessionAudit": session_audit,
        "comparison": comparison,
    }

    print(f"\nCompleted {len(benchmarks)} benchmarks ({sum(1 for b in benchmarks if b['passed'])}/{len(benchmarks)} passed):")
    for b in benchmarks:
        status = "PASS" if b["passed"] else "FAIL"
        extra = []
        if b["tokenSavedPct"] is not None:
            extra.append(f"token change {-b['tokenSavedPct']:+}%")
        if b["speedup"] is not None:
            extra.append(f"{b['speedup']}x speed")
        print(f"  [{status}] {b['name']:54s} p50={b['p50Ms']:7.2f}ms  p95={b['p95Ms']:7.2f}ms  tok={b['outTokens']:5d}  {' | '.join(extra)}")

    if args.json_out:
        out_path = Path(args.json_out)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(json.dumps(payload, indent=2), encoding="utf-8")
        print(f"\nWrote JSON report: {out_path}")

    return 0 if all(b["passed"] for b in benchmarks) else 1


if __name__ == "__main__":
    raise SystemExit(main())
