"""Raw patch arm: what an agent writes for `bykit edit` with the raw patch format.

Contract used by run.py for every edit task:

    render(task) -> None | {"text": str, "run": callable}

* "text" is what an agent would have to write (counted as written tokens).
* "run(sandbox: pathlib.Path, env: dict) -> (returncode: int, output: str)" applies it to the
  sandbox copy of the fixtures; output is counted as result tokens. Correctness is then
  checked byte-for-byte against the expected files, same as the other arms.

`task` is the neutral spec: {"id", "files": {path: bytes}, "edits": [{"path", "kind", "old", "new"}]}
where kind is "replace" (old must match once), "all" (every occurrence) or "append".

Hunks are minimal: lines unchanged by an edit are written once (as context), the common
leading/trailing lines of old and new are dropped, and context is added only until the hunk
is unique as a block of whole lines in the file as earlier hunks left it. Per change the cheaper
(token count) of line hunks and an unescaped `@@ old` / `@@ new` / `@@ end` fragment is used.
"""
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import tokens  # noqa: E402


def _occurrences(lines, block):
    n = len(block)
    return [i for i in range(len(lines) - n + 1) if lines[i:i + n] == block]


def _hunk(lines, start, old, new):
    """Apply old -> new at lines[start:start+len(old)]; return (patch lines, new file lines)."""
    end = start + len(old)
    # drop common leading / trailing lines: they need not be written as -/+ pairs
    lead = 0
    while lead < len(old) and lead < len(new) and old[lead] == new[lead]:
        lead += 1
    tail = 0
    while tail < len(old) - lead and tail < len(new) - lead and old[len(old) - 1 - tail] == new[len(new) - 1 - tail]:
        tail += 1
    core_old = old[lead:len(old) - tail]
    core_new = new[lead:len(new) - tail]
    a = start + lead
    b = end - tail
    # grow context around the changed core until the whole block is unique
    before, after = 0, 0
    while True:
        block = lines[a - before:b + after]
        if block and len(_occurrences(lines, block)) == 1:
            break
        if a - before > 0 and (before <= after or b + after >= len(lines)):
            before += 1
        elif b + after < len(lines):
            after += 1
        else:
            return None
    ctx_before = lines[a - before:a]
    ctx_after = lines[b:b + after]
    out = [(" " + l) if l else "" for l in ctx_before]
    out += ["-" + l for l in core_old]
    out += ["+" + l for l in core_new]
    out += [(" " + l) if l else "" for l in ctx_after]
    result = lines[:a] + core_new + lines[b:]
    return out, result


def _line_span(text, at, length):
    """Whole-line span around text[at:at+length]: (first line idx, old lines, new prefix, new suffix)."""
    s = text.rfind("\n", 0, at) + 1
    e = text.find("\n", at + length)
    e = len(text) if e < 0 else e
    return s, e


def _edit_hunks(text, edit):
    """Hunks (as patch line lists) for one edit; returns (list, new text) or None."""
    kind, old, new = edit["kind"], edit.get("old") or "", edit.get("new") or ""
    hunks = []
    if kind == "append":
        if not text.endswith("\n") or not new.endswith("\n"):
            return None
        lines = text.split("\n")  # last element is ""
        base = lines[:-1]
        added = new.split("\n")[:-1]
        # anchor on the last line, grown upwards until the block is unique
        n = 1
        while n <= len(base) and len(_occurrences(base, base[-n:])) != 1:
            n += 1
        if n > len(base):
            return None
        ctx = base[-n:]
        patch = [(" " + l) if l else "" for l in ctx] + ["+" + l for l in added]
        hunks.append(patch)
        return hunks, text + new
    if not old:
        return None
    count = text.count(old)
    if count == 0 or (kind == "replace" and count != 1):
        return None
    # process occurrences left to right on the evolving text
    pos = 0
    cur = text
    while True:
        at = cur.find(old, pos)
        if at < 0:
            break
        s, e = _line_span(cur, at, len(old))
        old_block = cur[s:e].split("\n")
        new_block = cur[s:e].replace(old, new).split("\n")
        lines = cur.split("\n")
        first = cur[:s].count("\n")
        got = _hunk(lines, first, old_block, new_block)
        if got is None:
            return None
        patch, result = got
        hunks.append(patch)
        cur = "\n".join(result)
        # continue after the replacement in the new text
        pos = len("\n".join(result[:first])) + (1 if first else 0) + len("\n".join(new_block))
        if kind == "replace":
            break
    return hunks, cur


def _find_bykit():
    for c in (os.environ.get("BYKIT"), "bykit"):
        if c:
            return c
    return "bykit"


def _fragment(text, edit):
    """Cheapest valid `@@ old ... @@ end` block for one edit, or None: (written lines, new text)."""
    kind, old, new = edit["kind"], edit.get("old") or "", edit.get("new") or ""
    if kind == "append" or not old or text.count(old) == 0:
        return None
    if kind == "replace" and text.count(old) != 1:
        return None
    result = text.replace(old, new) if kind == "all" else text.replace(old, new, 1)
    candidates = [(old, new)]
    if kind == "replace":
        # drop the text old and new share at both ends, keeping whole words as context
        lead = 0
        while lead < min(len(old), len(new)) and old[lead] == new[lead]:
            lead += 1
        tail = 0
        while tail < min(len(old), len(new)) - lead and old[len(old) - 1 - tail] == new[len(new) - 1 - tail]:
            tail += 1
        a = old.rfind(" ", 0, lead) + 1 if lead < len(old) else lead
        a = min(a, lead)
        b = len(old) - tail
        nb = len(new) - tail
        sp = old.find(" ", b)
        extra = (sp - b) if sp >= 0 else len(old) - b
        if lead < len(old) and tail < len(old):
            cand_old, cand_new = old[a:b + extra], new[a:nb + extra]
            if cand_old and text.count(cand_old) == 1 and text.replace(cand_old, cand_new, 1) == result:
                candidates.append((cand_old, cand_new))
    best = None
    for o, n in candidates:
        head = "@@ old all" if kind == "all" else "@@ old"
        block = f"{head}\n{o}\n@@ new\n{n}\n@@ end"
        if best is None or tokens.count(block) < tokens.count(best):
            best = block
    return best, result


def _hunk_text(hunks):
    return "\n@@\n".join("\n".join(h) for h in hunks)


def render(task):
    sections = []
    for path in dict.fromkeys(e["path"] for e in task["edits"]):
        text = task["files"][path].decode("utf-8").replace("\r\n", "\n")
        parts = []  # written pieces of this file, ("hunks"|"fragment", text), joined by newlines
        for e in (x for x in task["edits"] if x["path"] == path):
            line = _edit_hunks(text, e)
            frag = _fragment(text, e)
            if line is None and frag is None:
                return None
            if frag is not None and (line is None or tokens.count(frag[0]) < tokens.count(_hunk_text(line[0]))):
                parts.append(("fragment", frag[0]))
                text = frag[1]
            else:
                chunk = _hunk_text(line[0])
                # two line hunks in a row need `@@` between them; a fragment marker closes a hunk itself
                if parts and parts[-1][0] == "hunks":
                    chunk = "@@\n" + chunk
                parts.append(("hunks", chunk))
                text = line[1]
        sections.append(f"*** {path}\n" + "\n".join(body for _, body in parts))
    patch = "\n".join(sections) + "\n"
    bykit = _find_bykit()

    def run(sandbox: Path, env: dict):
        r = subprocess.run([bykit, "edit"], cwd=sandbox, env=dict(env, BYKIT_STATS="off"), input=patch.encode("utf-8"),
                           capture_output=True, timeout=60)
        return r.returncode, (r.stdout + r.stderr).decode("utf-8", "replace")

    return {"text": "bykit edit <<'EOF'\n" + patch + "EOF", "run": run}
