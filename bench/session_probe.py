"""Measure fixed startup text and replay three observed tool calls on a synthetic fixture."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

from agent_trial import fixture
from mcp_routing import McpServer, batch, direct, summarize_metadata
from tokens import LABEL, count

FLOOR_QUERY = """SELECT
  (SELECT group_concat(DISTINCT region) FROM sales) AS regions,
  (SELECT count(*) FROM sales WHERE region = 'TR' AND booked >= '2026-02-01' AND booked < '2026-03-01' AND sandbox = 0 AND state = 'captured' AND (gross - refunded) >= 800 AND (((gross - refunded) * 163) / 10000) != CAST(floor((gross - refunded) * 163.0 / 10000.0) AS INTEGER)) AS diff_cnt,
  (SELECT min(length(booked)) || ':' || max(length(booked)) FROM sales) AS booked_len"""


def probe(binary):
    binary = binary.resolve(strict=True)
    env = dict(os.environ, BYKIT_STATS="off", BYKIT_NO_AUTO_REFRESH="1")
    env.pop("BYKIT_CWD", None)
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()
        lab = root / "settlement-lab"
        fixture(lab)
        subprocess.run(["git", "init", "-q"], cwd=root, env=env, check=True)
        subprocess.run([binary, "setup", "--agent", "codex"], cwd=root,
                       env=env, check=True, capture_output=True, timeout=30)
        instructions = (root / "AGENTS.md").read_text(encoding="utf8")
        block = re.search(r"<!-- bykit:start -->.*?<!-- bykit:end -->", instructions, re.S)
        result = dict(sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),
                      tokenizer=LABEL, instructions=count(block[0]))
        db = (lab / "ledger.db").as_posix()
        with McpServer(binary, root, env, extra_args=("--batch-only",)) as server:
            result["batchOnly"] = summarize_metadata(*server.initialize())
        with McpServer(binary, root, env) as server:
            result["full"] = summarize_metadata(*server.initialize())
            find, schema, sql = server.call_plan([
                direct("find", pattern="settings.json", files=True,
                       paths=[lab.as_posix()], glob=["*settings*.json"]),
                batch([direct("read", path=(lab / name).as_posix(), full=True)
                       for name in ("settle.ts", "settings.json")] + [
                           direct("sql", database=db, schema=True,
                                  query="SELECT sql FROM sqlite_master WHERE name = 'sales'")]),
                direct("sql", database=db, query=FLOOR_QUERY),
            ], allow_tool_error=True)
            result["replay"] = {
                "contentMiss": find.text.strip().replace(lab.as_posix(), "<lab>"),
                "schemaError": next((line for line in schema.text.splitlines() if "error:" in line), None),
                "floorQuery": sql.text.strip(),
                "floorError": sql.is_error,
            }
        return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, nargs="+")
    print(json.dumps([probe(p) for p in parser.parse_args().binary], indent=2))
