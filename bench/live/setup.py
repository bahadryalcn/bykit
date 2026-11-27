#!/usr/bin/env python3
"""bench/live/setup.py OUT_DIR: fresh fixture copy + OUT_DIR/.expected (spec applied as bench/run.py)."""
import json
import sys
from pathlib import Path

FIX = Path(__file__).resolve().parent.parent / "fixtures"


def apply_spec(files, edits):
    out = {}
    for path, data in files.items():
        raw = data.decode("utf-8")
        crlf = "\r\n" in raw
        txt = raw.replace("\r\n", "\n")
        for e in (x for x in edits if x["path"] == path):
            if e["kind"] == "append":
                txt += e["new"]
                continue
            n = txt.count(e["old"])
            if n == 0 or (e["kind"] == "replace" and n != 1):
                sys.exit(f"spec does not apply: {path}")
            txt = txt.replace(e["old"], e["new"])
        out[path] = (txt.replace("\n", "\r\n") if crlf else txt).encode("utf-8")
    return out


def write(root, rel, data):
    p = root / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_bytes(data)


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: setup.py OUT_DIR")
    out = Path(sys.argv[1])
    if out.exists():
        sys.exit(f"{out} already exists")
    specs = json.loads((FIX / "edit_tasks.json").read_text(encoding="utf-8"))
    base = FIX / "edit"
    out.mkdir(parents=True)
    for p in sorted(base.rglob("*")):
        if p.is_file():
            write(out, p.relative_to(base).as_posix(), p.read_bytes())
    for s in specs:
        files = {e["path"]: (base / e["path"]).read_bytes() for e in s["edits"]}
        for rel, data in apply_spec(files, s["edits"]).items():
            write(out / ".expected", rel, data)
    print(f"created {out} ({len(specs)} tasks)")


if __name__ == "__main__":
    main()
