#!/usr/bin/env python3
"""bench/live/check.py OUT_DIR: byte-compare task files with OUT_DIR/.expected."""
import json
import sys
from pathlib import Path

FIX = Path(__file__).resolve().parent.parent / "fixtures"


def norm(b):
    return b.replace(b"\r\n", b"\n")


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: check.py OUT_DIR")
    out = Path(sys.argv[1])
    exp = out / ".expected"
    if not exp.is_dir():
        sys.exit(f"{exp} missing")
    specs = json.loads((FIX / "edit_tasks.json").read_text(encoding="utf-8"))
    passed = 0
    task_files = set()
    for i, s in enumerate(specs, 1):
        paths = sorted({e["path"] for e in s["edits"]})
        task_files.update(paths)
        res = "PASS"
        for rel in paths:
            f = out / rel
            got = f.read_bytes() if f.is_file() else None
            want = (exp / rel).read_bytes()
            if got == want:
                continue
            if got is not None and norm(got) == norm(want):
                res = "FAIL (EOL only)" if res == "PASS" else res
            else:
                res = "FAIL (content)"
        print(f"{i} {s['id']}: {res}")
        passed += res == "PASS"
    stray = sorted(
        p.relative_to(out).as_posix()
        for p in out.rglob("*")
        if p.is_file() and ".expected" not in p.relative_to(out).parts
        and p.relative_to(out).as_posix() not in task_files
        and not (FIX / "edit" / p.relative_to(out)).is_file()
    )
    for p in stray:
        print(f"stray new file: {p}")
    print(f"total: {passed}/{len(specs)} passed")
    sys.exit(0 if passed == len(specs) else 1)


if __name__ == "__main__":
    main()
