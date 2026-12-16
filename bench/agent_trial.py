"""Generate a synthetic read-only fixture and meter individual model-selected CLI commands.

Use only with trusted local participants. The launcher records commands, it is not a sandbox.
No credentials, live projects or production databases belong in the fixture.
"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import sys
import time
import uuid

import benchenv as E

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "target" / "agent-trial"
EXE = ROOT / "target" / "release" / ("bykit.exe" if os.name == "nt" else "bykit")
RUNS = {f"{model}{task}{mode}": (task, mode)
        for model in ["sol", "opus", "neon"] for task in ("1", "2") for mode in ("a", "b")}

CODE = """type Sale = {
  id: number; store: string; region: string; booked: string;
  state: string; gross: number; refunded: number; sandbox: number;
};
type Plan = { minimum: number; feeBps: number; fixed: number; currency: string };

// FY26 settlement. Ledger amounts are integer minor units.
export function settlement(row: Sale, plan: Plan): number | null {
  if (row.sandbox || row.state !== 'captured') return null;
  const net = row.gross - row.refunded;
  if (net < plan.minimum) return null;
  const fee = Math.floor(net * plan.feeBps / 10000) + plan.fixed;
  return net - fee;
}
"""

def fixture(folder):
    folder.mkdir(parents=True, exist_ok=False)
    plans = {k: dict(minimum=500 + i * 100, feeBps=142 + i * 7, fixed=i + 9, currency=currency)
             for i, (k, currency) in enumerate([("DK", "DKK"), ("DE", "EUR"), ("NL", "EUR"),
                                               ("TR", "TRY"), ("SE", "SEK"), ("JP", "JPY")])}
    config = {"staging": {"regions": {"TR": dict(plans["TR"], fixed=0, feeBps=0)}},
              "production": {"regions": plans}}
    (folder / "settings.json").write_text(json.dumps(config, indent=2) + "\n", encoding="utf-8")
    (folder / "settle.ts").write_text(CODE, encoding="utf-8")
    with sqlite3.connect(folder / "ledger.db") as db:
        db.execute("CREATE TABLE sales(id INTEGER PRIMARY KEY, store TEXT, region TEXT, booked TEXT,"
                   " state TEXT, gross INTEGER, refunded INTEGER, sandbox INTEGER)")
        db.executemany("INSERT INTO sales VALUES (?,?,?,?,?,?,?,?)", [
            (i, ["elm", "oak", "ash", "fir"][i % 4], "DE" if i % 7 == 0 else "TR",
             "2026-01-31" if i % 13 == 0 else "2026-03-01" if i % 17 == 0 else f"2026-02-{1+i%28:02}",
             "pending" if i % 5 == 0 else "captured", 750 + (i * 1237) % 16431, (i * 31) % 997,
             int(i % 11 == 0)) for i in range(1, 403)] + [
                 (403, "oak", "TR", "2026-02-28", "captured", 1000, 200, 0),
                 (404, "ash", "TR", "2026-02-01", "captured", 999, 200, 0)])
    db.close()

def hashes(folder):
    return {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(folder.iterdir())}

def prepare():
    template = OUT / "reference"
    fixture(template)
    shutil.copyfile(EXE, OUT / EXE.name)
    (OUT / EXE.name).chmod(0o755)
    for run in RUNS:
        shutil.copytree(template, OUT / run / "work")
    (OUT / "manifest.json").write_text(json.dumps(
        {"files": hashes(template), "bykit": hashlib.sha256(EXE.read_bytes()).hexdigest()}, indent=2))

def measure(run, args):
    _, mode = RUNS[run]
    folder = OUT / run
    cwd = folder / "work"
    if not cwd.is_dir():
        raise SystemExit("Prepare the fixture first")
    tool, *rest = args
    if mode == "a" and tool in ("rg", "jq", "sed", "cat", "sqlite3"):
        exe = shutil.which(tool)
        if not exe and tool == "jq":
            exe = os.environ.get("BYKIT_TRIAL_JQ", ROOT / "target/bench-020/jq.exe")
        if not exe and tool in ("sed", "cat"):
            exe = Path("C:/Program Files/Git/usr/bin") / (tool + ".exe")
        if tool == "sqlite3":
            rest = ["-readonly", *rest]
    elif mode == "b" and tool == "bykit" and rest and rest[0] in ("find", "read", "json", "sql", "batch"):
        exe = OUT / EXE.name
    else:
        raise SystemExit("Tool outside this arm")
    if not exe or not Path(exe).is_file():
        raise SystemExit("Missing executable for " + tool)
    stdin = None
    if args[:2] == ["bykit", "batch"] and len(rest) == 2 and rest[1].startswith("["):
        stdin = rest.pop().encode()
    env = dict(os.environ, BYKIT_STATS="off", BYKIT_NO_CACHE="1", NO_COLOR="1")
    E.usage_begin()
    start = time.perf_counter_ns()
    try:
        result = E.run_capture([str(exe), *rest], 30, cwd=cwd, input=stdin, env=env)
    finally:
        elapsed = (time.perf_counter_ns() - start) / 1e6
        cpu, peak = E.usage_end()
    record = dict(argv=args, executable=Path(exe).name, exit=result.returncode,
                  ms=round(elapsed, 3), cpuMs=None if cpu is None else round(cpu * 1000, 3),
                  peakBytes=peak, stdout=result.stdout.decode("utf8", "replace"),
                  stderr=result.stderr.decode("utf8", "replace"))
    return record, result


def launch(run, args):
    folder = OUT / run
    record, result = measure(run, args)
    (folder / f"{time.time_ns()}-{uuid.uuid4().hex}.json").write_text(
        json.dumps(record, ensure_ascii=False), encoding="utf8")
    sys.stdout.buffer.write(result.stdout)
    sys.stderr.buffer.write(result.stderr)
    return result.returncode

if __name__ == "__main__":
    if sys.argv[1:] == ["prepare"]:
        prepare()
    elif len(sys.argv) > 2 and sys.argv[1] in RUNS:
        sys.exit(launch(sys.argv[1], sys.argv[2:]))
    else:
        raise SystemExit("agent_trial.py prepare | RUN TOOL ARGS...")
