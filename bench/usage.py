#!/usr/bin/env python3
"""Scan Claude Code / Codex jsonl transcripts and report, per ISO week, shell commands that are
  * bykit calls (by subcommand),
  * inline python/node scripts (python -c, python - <<EOF, node -e, node - <<EOF ...),
  * of those, heredoc/inline edits (the script writes a file or rewrites text).
Usage: python bench/usage.py --roots DIR [DIR ...] [--since YYYY-MM-DD] [--json OUT]
Transcripts are only read, never copied; output holds counts only.
"""
import argparse
import datetime as dt
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

SUBS = ["diff", "json", "check", "run", "edit", "replace", "find", "sql", "shot", "page", "port", "serve", "wait", "read", "init", "stats", "mv", "ask"]
BYKIT = re.compile(r"(?:^|[\s;&|(`$])bykit(?:\.exe)?\s+(?:--?\S+\s+)*(" + "|".join(SUBS) + r")\b")
INLINE = re.compile(r"(?:^|[\s;&|(`])(?:python3?|py|node)(?:\.exe)?\s+(?:-[A-Za-z-]*\s+(?:\S+\s+)?)?(?:-c\b|-e\b|-p\b|-\s*(?:<<|$)|--eval\b|--input-type\S*)|(?:^|[\s;&|(`])(?:python3?|node)(?:\.exe)?\s*<<", re.M)
WRITES = re.compile(r"open\([^)]*[\"'][wa]b?\+?[\"']|\.write_text\(|\.write_bytes\(|\.write\(|writeFileSync|writeFile\(|appendFileSync|\.replace\(|re\.sub\(|\.sub\(")


def commands(obj):
    """Yield shell command strings from one transcript record (Claude or Codex shape)."""
    if isinstance(obj, dict):
        t = obj.get("type")
        if t == "tool_use" and isinstance(obj.get("input"), dict):
            c = obj["input"].get("command") or obj["input"].get("cmd")
            if isinstance(c, str):
                yield obj.get("id"), c
        elif t in ("function_call", "custom_tool_call", "local_shell_call"):
            a = obj.get("arguments") or obj.get("input") or obj.get("action")
            if isinstance(a, str):
                try:
                    a = json.loads(a)
                except ValueError:
                    yield obj.get("call_id"), a
                    a = None
            if isinstance(a, dict):
                c = a.get("command") or a.get("cmd")
                if isinstance(c, list):
                    c = " ".join(map(str, c))
                if isinstance(c, str):
                    yield obj.get("call_id") or obj.get("id"), c
        for v in obj.values():
            if isinstance(v, (dict, list)):
                yield from commands(v)
    elif isinstance(obj, list):
        for v in obj:
            yield from commands(v)


def week_of(ts, fallback):
    try:
        d = dt.datetime.fromisoformat(ts.replace("Z", "+00:00"))
    except (AttributeError, ValueError):
        d = fallback
    y, w, _ = d.isocalendar()
    return f"{y}-W{w:02d}", d


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--roots", nargs="+", required=True, help="dirs searched recursively for *.jsonl")
    ap.add_argument("--since")
    ap.add_argument("--json")
    a = ap.parse_args()
    since = dt.datetime.fromisoformat(a.since).replace(tzinfo=dt.timezone.utc) if a.since else None
    weeks = defaultdict(Counter)
    files = cmds = 0
    seen = set()  # forked/resumed sessions repeat earlier tool calls; count each call id once
    for root in a.roots:
        for f in Path(root).rglob("*.jsonl"):
            files += 1
            mtime = dt.datetime.fromtimestamp(f.stat().st_mtime, dt.timezone.utc)
            with open(f, encoding="utf-8", errors="replace") as fh:
                for line in fh:
                    if "bykit" not in line and "python" not in line and "node" not in line and "py " not in line:
                        continue
                    try:
                        rec = json.loads(line)
                    except ValueError:
                        continue
                    wk, d = week_of(rec.get("timestamp") if isinstance(rec, dict) else None, mtime)
                    if since and d.astimezone(dt.timezone.utc) < since:
                        continue
                    for cid, c in commands(rec):
                        if cid:
                            if cid in seen:
                                continue
                            seen.add(cid)
                        cmds += 1
                        w = weeks[wk]
                        for m in BYKIT.finditer(c):
                            w["bykit"] += 1
                            w["bykit " + m.group(1)] += 1
                        if INLINE.search(c):
                            w["inline"] += 1
                            if WRITES.search(c):
                                w["inline edit"] += 1
    used = [s for s in SUBS if any(w["bykit " + s] for w in weeks.values())]
    print(f"scanned {files} jsonl files, {cmds} shell commands with a keyword hit\n")
    head = ["week", "bykit", *used, "inline py/node", "heredoc edits", "bykit share"]
    print("| " + " | ".join(head) + " |")
    print("|---|" + "---:|" * (len(head) - 1))
    for wk in sorted(weeks):
        w = weeks[wk]
        share = w["bykit"] / (w["bykit"] + w["inline"]) if w["bykit"] + w["inline"] else 0
        print(f"| {wk} | {w['bykit']} | " + " | ".join(str(w['bykit ' + s]) for s in used)
              + f" | {w['inline']} | {w['inline edit']} | {share:.0%} |")
    if a.json:
        Path(a.json).write_text(json.dumps({k: dict(v) for k, v in weeks.items()}, indent=1), encoding="utf-8")


if __name__ == "__main__":
    sys.exit(main())
