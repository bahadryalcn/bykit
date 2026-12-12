"""Count visible tool invocations for this checkout. Never export transcript text."""
import argparse
import datetime as dt
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
HOME = Path.home()
TOOLS = {"bykit_" + op for op in ("batch", "read", "find", "symbol", "json", "sql", "diff", "log")}


def invoke(exe, *args, stdin="", cwd=ROOT):
    env = dict(os.environ, PATH=str(exe.parent) + os.pathsep + os.environ["PATH"])
    proc = subprocess.run([exe, *args], input=stdin, cwd=cwd, env=env, timeout=60,
                          encoding="utf-8", capture_output=True)
    if proc.returncode:
        raise RuntimeError(f"Bykit {args[0]} returned {proc.returncode}")
    return proc.stdout.strip()


def query(exe, database, sql):
    result = json.loads(invoke(exe, "sql", "--json", "--all", database, sql))
    return result["output"]


def history(exe, start, stop):
    root = ROOT.as_posix().lower().replace("'", "''")
    db = HOME / ".t3/userdata/statev2.sqlite"
    names = ", ".join(f"'{name}'" for tool in sorted(TOOLS)
                      for name in ("bykit." + tool, "mcp__bykit__" + tool,
                                   "mcp__plugin_bykit_bykit__" + tool))
    if db.is_file():
        print("Completed T3 runs with recorded shell or dynamic tools")
        print(query(exe, db, f"""
        WITH selected AS MATERIALIZED (
          SELECT CASE WHEN r.provider LIKE 'claudeAgent%' THEN 'claude' ELSE r.provider END AS host, r.run_id
          FROM projection_projects p
          JOIN orchestration_v2_projection_threads t ON t.project_id=p.project_id
          JOIN orchestration_v2_projection_runs r ON r.thread_id=t.thread_id
          WHERE lower(replace(p.workspace_root,char(92),'/'))='{root}'
            AND r.status='completed' AND r.completed_at>='{start}' AND r.completed_at<'{stop}'
            AND (r.provider LIKE 'claudeAgent%' OR r.provider IN ('codex','antigravity','opencode'))
        ), calls AS MATERIALIZED (
          SELECT r.host, r.run_id, i.ordinal, i.turn_item_id,
                 CASE WHEN i.type='dynamic_tool' THEN json_extract(i.payload_json,'$.toolName') END AS tool,
                 CASE WHEN i.type='command_execution' THEN lower(trim(json_extract(i.payload_json,'$.input'))) END AS cmd
          FROM selected r CROSS JOIN orchestration_v2_projection_turn_items i ON i.run_id=r.run_id
          WHERE i.type IN ('dynamic_tool','command_execution') AND i.status IN ('completed','failed')
        ), ordered AS (
          SELECT *, coalesce(tool IN ({names}),0) AS mcp,
                 coalesce(cmd LIKE 'bykit %' OR cmd LIKE 'bykit.exe %',0) AS cli,
                 row_number() OVER (PARTITION BY run_id ORDER BY ordinal,turn_item_id) AS pos
          FROM calls
        )
        SELECT host, count(distinct run_id) AS runs, count(*) AS calls,
               sum(mcp) AS mcp_calls, sum(cli) AS cli_calls,
               count(distinct CASE WHEN mcp=1 THEN run_id END) AS mcp_runs,
               sum(pos=1 AND mcp=1) AS first_mcp,
               count(distinct CASE WHEN mcp=1 OR cli=1 THEN run_id END) AS either_runs
        FROM ordered GROUP BY host ORDER BY host"""))
    else:
        print("T3 history unavailable")
    db = HOME / ".local/share/opencode/opencode.db"
    if db.is_file():
        print("OpenCode native store, all dates")
        print(query(exe, db, f"""SELECT count(*) AS project_sessions FROM session_v2
              WHERE lower(replace(directory,char(92),'/'))='{root}'"""))
    else:
        print("OpenCode history unavailable")


def smoke(exe):
    with tempfile.TemporaryDirectory() as tmp:
        Path(tmp, "sample.txt").write_text("sample-42\n", encoding="utf-8")
        for host in ("claude", "codex", "opencode", "antigravity"):
            for command in ("cargo test", "cat sample.txt; cat sample.txt"):
                if host == "opencode":
                    event = dict(cwd=tmp, tool="bash", command=command)
                else:
                    event = dict(cwd=tmp, hook_event_name="PreToolUse", tool_name="Bash",
                                 tool_input=dict(command=command))
                out = invoke(exe, "hook", host, stdin=json.dumps(event), cwd=tmp)
                if command == "cargo test":
                    reply = json.loads(out)
                    updated = reply if host == "opencode" else reply["hookSpecificOutput"]["updatedInput"]
                    if updated["command"] != "bykit run -- cargo test":
                        raise RuntimeError(f"{host}: test command was not rewritten")
                elif out:
                    raise RuntimeError(f"{host}: compound command modified")
            print(host, "hook fixtures passed")
        requests = [
            ("initialize", dict(protocolVersion="2025-11-25", capabilities={},
                                clientInfo=dict(name="local-review", version="1"))),
            ("tools/list", {}),
            ("tools/call", dict(name="bykit_batch", arguments=dict(requests=[
                dict(cmd="read", path="sample.txt"), dict(cmd="find", pattern="sample-42", paths=["sample.txt"])]))),
        ]
        raw = "".join(json.dumps(dict(jsonrpc="2.0", id=i, method=m, params=p)) + "\n"
                      for i, (m, p) in enumerate(requests, 1))
        init, listing, batch = [json.loads(line)["result"]
                                for line in invoke(exe, "mcp", stdin=raw, cwd=tmp).splitlines()]
        if "bykit_batch" not in init["instructions"] or len(init["instructions"]) > 280:
            raise RuntimeError("Unexpected instructions")
        if {tool["name"] for tool in listing["tools"]} != TOOLS or not all(
                tool["annotations"]["readOnlyHint"] for tool in listing["tools"]):
            raise RuntimeError("Unexpected tool list")
        if batch.get("isError") or batch["content"][0]["text"].count("sample-42") < 2:
            raise RuntimeError("Batch failed")
        print("MCP stdio passed", len(init["instructions"]), "instruction characters")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("exe", type=Path)
    parser.add_argument("--history", action="store_true", help="Read local T3 and OpenCode counters")
    parser.add_argument("--start", type=dt.datetime.fromisoformat, default="2026-12-04T23:25:00")
    parser.add_argument("--stop", type=dt.datetime.fromisoformat, default="2026-12-11T23:25:00")
    args = parser.parse_args()
    binary = args.exe.resolve()
    print(invoke(binary, "--version"))
    smoke(binary)
    if args.history:
        if args.start.tzinfo or args.stop.tzinfo or args.start >= args.stop:
            parser.error("Supply increasing UTC times without offsets")
        history(binary, args.start.isoformat(timespec="milliseconds") + "Z",
                args.stop.isoformat(timespec="milliseconds") + "Z")
