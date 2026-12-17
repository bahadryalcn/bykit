"""Offline Codex command-output audit. Only aggregate counts leave memory."""
import argparse
from collections import Counter, defaultdict
from datetime import datetime
import json
from pathlib import Path
import re
import time

FOOTER = re.compile(r"(?m)^log: (.+[/\\](run-kept-[a-zA-Z0-9_-]+\.log))\nexit: (-?\d+)\n?\Z")
ANSI = re.compile(r"\x1b(?:\[[0-9;?]*[a-zA-Z]|\]0;[^\x07]*\x07)")


def records(path):
    with path.open("rb") as stream:
        while line := stream.readline(8 << 20):
            if not line.endswith(b"\n"):
                while line and not line.endswith(b"\n"):
                    line = stream.readline(8 << 20)
                continue
            if path.name != "stats.jsonl" and b"run-kept-" not in line and b"McpToolCall" not in line:
                continue
            try:
                event = json.loads(line)
            except (ValueError, UnicodeError):
                continue
            if isinstance(event, dict):
                yield event


def measure(state, sessions, version, since, until, count):
    mcp = defaultdict(list)
    seen = defaultdict(dict)
    runs = defaultdict(list)
    for row in records(state / "stats.jsonl"):
        if row.get("cmd", "").startswith("mcp.") and since <= row["ts"] < until:
            mcp[row["cmd"], row["ts"], row.get("outChars")].append(row)
        if row.get("cmd") == "run" and since <= row["ts"] < until:
            runs[(row.get("rawBytes"), row["exit"])].append(row)
    eligible = sum(row.get("v") == version for group in runs.values() for row in group)
    pairs = {}
    ambiguous = set()
    for file in sessions.glob("*/*/*/rollout-*.jsonl"):
        if file.is_symlink() or file.stat().st_mtime < since:
            continue
        for event in records(file):
            p = event.get("payload") or {}
            if not isinstance(p, dict) or p.get("type") != "item_completed":
                continue
            item = p.get("item") or {}
            if not isinstance(item, dict):
                continue
            if item.get("type") == "McpToolCall" and item.get("server") == "bykit":
                tool = item.get("tool", "")
                result = item.get("result") or {}
                completed = p.get("completed_at_ms")
                if not isinstance(completed, int) or not item.get("id") or not tool.startswith("bykit_"):
                    continue
                blocks = result.get("content") if isinstance(result, dict) else None
                if not isinstance(blocks, list) or len(blocks) != 1:
                    continue
                if not isinstance(blocks[0], dict) or not isinstance(blocks[0].get("text"), str):
                    continue
                body = blocks[0]["text"]
                key = ("mcp." + tool[6:], completed // 1000, len(body))
                if key in mcp:
                    seen[key][item["id"]] = count(body)
                continue
            if item.get("type") != "CommandExecution":
                continue
            out = ANSI.sub("", item.get("aggregated_output") or "").replace("\r\n", "\n")
            match = FOOTER.search(out)
            if not match or out.count("run-kept-") != 1:
                continue
            path = state / "logs" / match[2]
            if Path(match[1]) != path or path.is_symlink():
                continue
            try:
                ts = datetime.fromisoformat(event["timestamp"].replace("Z", "+00:00")).timestamp()
                if not since <= ts < until + 15:
                    continue
                meta = path.stat()
                if meta.st_size > 8 << 20 or not path.is_file():
                    continue
                candidates = [r for r in runs[meta.st_size, int(match[3])]
                              if abs(r["ts"] - ts) <= 15 and -1 <= r["ts"] - meta.st_mtime <= 15]
                if len(candidates) != 1 or candidates[0].get("v") != version:
                    continue
                row = candidates[0]
                if len(out.encode()) != row.get("outBytes") or len(out) != row.get("outChars"):
                    continue
                raw = path.read_bytes()
                if len(raw) != meta.st_size or path.stat().st_mtime_ns != meta.st_mtime_ns:
                    continue
                pair = (count(raw.decode()), count(out))
            except (OSError, UnicodeError, ValueError, KeyError):
                continue
            key = (row["ts"], meta.st_size, row["exit"])
            if key in pairs and pairs[key] != pair:
                ambiguous.add(key)
            pairs[key] = pair
    valid = [v for k, v in pairs.items() if k not in ambiguous]
    before = sum(a for a, b in valid)
    after = sum(b for a, b in valid)
    outputs = defaultdict(Counter)
    for key, ids in seen.items():
        rows = mcp[key]
        if len(ids) == len(rows) == 1 and rows[0].get("v") == version:
            outputs[key[0]]["calls"] += 1
            outputs[key[0]]["toolOutputTokens"] += next(iter(ids.values()))
    return dict(version=version, mcpOutputsWithoutBaseline=outputs, runs=eligible, matched=len(valid),
                shorter=sum(a > b for a, b in valid), longer=sum(a < b for a, b in valid),
                rawTokens=before, outputTokens=after, delta=before-after if valid else None,
                reductionPct=round(100*(before-after)/before, 2) if before else None)


if __name__ == "__main__":
    import tiktoken
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--version", required=True)
    parser.add_argument("--hours", type=int, default=24)
    parser.add_argument("--state", type=Path, required=True)
    parser.add_argument("--sessions", type=Path, required=True)
    args = parser.parse_args()
    if args.hours < 1 or not args.sessions.is_dir():
        parser.error("Choose a positive number of hours and a Codex sessions directory")
    marker = args.state / "session-audit.sha256"
    if (marker.is_symlink() or not marker.is_file() or marker.stat().st_size > 128 or
            not re.fullmatch(rb"[0-9a-fA-F]{64}", marker.read_bytes().strip())):
        parser.error("Local session audit is disabled")
    now = time.time()
    encoder = tiktoken.get_encoding("o200k_base")
    result = measure(args.state.absolute(), args.sessions, args.version, now-3600*args.hours,
                     now, lambda text: len(encoder.encode_ordinary(text)))
    print(json.dumps(dict(scope="Output only. Delta covers paired run logs only. No model usage or billing.",
                          tokenizer=encoder.name, hours=args.hours, **result), indent=2))

