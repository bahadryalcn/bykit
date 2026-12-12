#!/usr/bin/env python3
"""bykit token benchmark. `python bench/run.py` prints markdown tables.

Edit tasks compare what an agent must WRITE (tokens) and what it reads BACK (tokens) for
four arms: python heredoc script, `bykit edit` JSON plan, native Edit-tool calls
(simulated, exact-match), and a pluggable raw-patch slot (arms_patch.py). Every result is
checked byte-for-byte; CRLF/LF damage is reported separately.
Read tasks compare grep/cat/script output against bykit find/json/sql, with a coverage
score (share of required facts present in the output).

Options: --bykit PATH, --corpus DIR (+ --corpus-repo GIT_DIR), --json OUT.json, --only edit|read
Every bykit run gets a temp LOCALAPPDATA / XDG_STATE_HOME so nothing is written to the
real stats store.
"""
import argparse
import json
import os
import pickle
import re
import shutil
import sqlite3
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import tokens  # noqa: E402
import arms_patch  # noqa: E402
import contracts
import benchenv as E  # noqa: E402

T = tokens.count
FIX = HERE / "fixtures"
TIMEOUT = 60


# ------------------------------------------------------------------ plumbing
def find_bykit(arg):
    """--bykit, else the repo's target/release build when present, else $BYKIT, else PATH."""
    release = Path(__file__).resolve().parent.parent / "target" / "release"
    built = next((str(p) for p in (release / "bykit.exe", release / "bykit") if p.exists()), None)
    for c in (arg, built, os.environ.get("BYKIT"), "bykit"):
        if c and (Path(c).exists() or shutil.which(c)):
            return str(Path(c).resolve()) if Path(c).exists() else c
    sys.exit("bykit binary not found: pass --bykit PATH or set BYKIT")


def make_env():
    tmp = E.temp_dir("bykit-bench-state-", browser=True)
    # BYKIT_STATS=off: benchmark calls never reach a stats log (the temp state dir is a second guard).
    return dict(os.environ, LOCALAPPDATA=tmp, XDG_STATE_HOME=tmp, BYKIT_STATS="off", PYTHONIOENCODING="utf-8", NO_COLOR="1",
                **E.child_tmp())


def run(cmd, cwd, env, stdin=None):
    r = subprocess.run(cmd, cwd=cwd, env=env, input=stdin.encode("utf-8") if stdin is not None else None,
                       capture_output=True, timeout=TIMEOUT)
    return r.returncode, (r.stdout + r.stderr).decode("utf-8", "replace")


def sandbox(files):
    d = Path(E.temp_dir("bykit-bench-"))
    for rel, data in files.items():
        p = d / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(data)
    return d


def read_tree(d):
    """Every file's bytes. On a busy Windows machine a `.TMP*.tmp` file can still be listed for a
    moment after `bykit edit` exits and then vanish, so a snapshot that loses a file is taken again
    (up to 2 s). A file that stays is in the result and counts as a wrong one."""
    end = time.monotonic() + 2
    while True:
        try:
            tree = {p.relative_to(d).as_posix(): p.read_bytes() for p in d.rglob("*") if p.is_file()}
            if not any(Path(name).name.startswith(".TMP") for name in tree) or time.monotonic() >= end:
                return tree
        except (FileNotFoundError, PermissionError):
            if time.monotonic() >= end:
                raise
        time.sleep(0.05)


# ------------------------------------------------------------------ edit tasks
def load_fixture_tasks():
    specs = json.loads((FIX / "edit_tasks.json").read_text(encoding="utf-8"))
    base = FIX / "edit"
    out = []
    for s in specs:
        paths = {e["path"] for e in s["edits"]}
        s["files"] = {p: (base / p).read_bytes() for p in paths}
        out.append(s)
    return out


def load_corpus_tasks(corpus, repo):
    """Reads <corpus>/good.pkl (list of dicts: rev, rel, path, reps[(old,new)], body). The pickle
    is the owner's own local file; blobs come from git in `repo`. Nothing is copied into the repo."""
    pk = Path(corpus) / "good.pkl"
    if not pk.exists() or not repo:
        print(f"corpus skipped: need {pk} and --corpus-repo", file=sys.stderr)
        return []
    out = []
    for i, c in enumerate(pickle.load(open(pk, "rb"))):
        r = subprocess.run(["git", "-C", repo, "show", f"{c['rev']}:{c['rel']}"], capture_output=True)
        if r.returncode:
            continue
        out.append({"id": f"c{i:02d}", "desc": c["rel"], "files": {c["path"]: r.stdout}, "py_body": c["body"],
                    "edits": [{"path": c["path"], "kind": "replace", "old": a, "new": b} for a, b in c["reps"]]})
    return out


def apply_spec(files, edits):
    """Reference result: EOL-preserving, independent of any arm. None if the spec does not apply."""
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
                return None
            txt = txt.replace(e["old"], e["new"])
        out[path] = (txt.replace("\n", "\r\n") if crlf else txt).encode("utf-8")
    return out


def by_path(edits):
    g = {}
    for e in edits:
        g.setdefault(e["path"], []).append(e)
    return g


def python_script(task):
    if task.get("py_body"):
        body = task["py_body"]
    else:
        text_mode = task.get("py_style") == "text"  # common naive pattern: universal-newline read
        lines = []
        for path, es in by_path(task["edits"]).items():
            lines.append(f"p={path!r}")
            lines.append('s=open(p,encoding="utf-8").read()' if text_mode
                         else 's=open(p,newline="",encoding="utf-8").read()')
            for e in es:
                if e["kind"] == "append":
                    lines.append(f"s+={e['new']!r}")
                elif e["kind"] == "all":
                    lines.append(f"s=s.replace({e['old']!r},{e['new']!r})")
                else:
                    lines.append(f"s=s.replace({e['old']!r},{e['new']!r},1)")
            lines.append('open(p,"w",newline="",encoding="utf-8").write(s)')
        body = "\n".join(lines)
    return body, "python - <<'EOF'\n" + body + "\nEOF"


def from_to(text, old):
    """Block form for long replacements: first/last line instead of the whole old text."""
    ls = old.split("\n")
    if len(ls) < 6:
        return None
    f, t = ls[0], ls[-1] if ls[-1].strip() else ls[-2] + "\n"
    if not f.strip() or not t.strip() or text.count(f) != 1:
        return None
    a = text.find(f)
    b = text.find(t, a + len(f))
    if b < 0 or text[a:b + len(t)] != old:
        return None
    return f, t


def bykit_plan(task):
    items = []
    for path, es in by_path(task["edits"]).items():
        txt = task["files"][path].decode("utf-8").replace("\r\n", "\n")
        ch = []
        for e in es:
            if e["kind"] == "append":
                ch.append({"append": e["new"]})
                txt += e["new"]
                continue
            ft = from_to(txt, e["old"]) if e["kind"] == "replace" else None
            if ft:
                ch.append({"from": ft[0], "to": ft[1], "new": e["new"]})
            else:
                c = {"old": e["old"], "new": e["new"]}
                if e["kind"] == "all":
                    c["all"] = True
                ch.append(c)
            txt = txt.replace(e["old"], e["new"], 1 if e["kind"] == "replace" else -1)
        items.append({"path": path, **ch[0]} if len(ch) == 1 else {"path": path, "changes": ch})
    plan = json.dumps({"edits": items}, ensure_ascii=False)
    return plan, "bykit edit <<'EOF'\n" + plan + "\nEOF"


def native_calls(task):
    calls = []
    for e in task["edits"]:
        if e["kind"] == "append":
            last2 = task["files"][e["path"]].decode("utf-8").replace("\r\n", "\n").rstrip("\n").split("\n")[-2:]
            tail = "\n".join(last2)
            c = {"file_path": e["path"], "old_string": tail, "new_string": tail + "\n" + e["new"].rstrip("\n")}
        else:
            c = {"file_path": e["path"], "old_string": e["old"], "new_string": e["new"]}
            if e["kind"] == "all":
                c["replace_all"] = True
        calls.append(c)
    return calls


def native_simulate(files, calls):
    """Exact-string simulator of the Edit tool (unique match unless replace_all). Real tool may
    normalise line endings; this does not."""
    files = dict(files)
    out = []
    for c in calls:
        t = files[c["file_path"]].decode("utf-8")
        n = t.count(c["old_string"])
        if n == 0:
            out.append("Error: String to replace not found in file.")
            break
        if n > 1 and not c.get("replace_all"):
            out.append(f"Error: Found {n} matches of the string to replace, but replace_all is false.")
            break
        t = t.replace(c["old_string"], c["new_string"], -1 if c.get("replace_all") else 1)
        files[c["file_path"]] = t.encode("utf-8")
        out.append(f"The file {c['file_path']} has been updated successfully.")
    return files, "\n".join(out)


def classify(before, after, expected):
    if after == expected:
        return "ok"
    if after == before:
        return "noop"
    norm = lambda d: {k: v.replace(b"\r\n", b"\n") for k, v in d.items()}
    return "eol" if norm(after) == norm(expected) else "wrong"


def run_edit_task(task, bykit, env):
    before = task["files"]
    expected = apply_spec(before, task["edits"])
    if expected is None:
        return None
    res = {}

    body, cmd = python_script(task)
    d = sandbox(before)
    rc, out = run([sys.executable, "-"], d, env, body)
    res["python"] = dict(w=T(cmd), r=T(out), v=classify(before, read_tree(d), expected), rc=rc)

    plan, cmd = bykit_plan(task)
    d = sandbox(before)
    rc, out = run([bykit, "edit"], d, env, plan)
    res["bykit"] = dict(w=T(cmd), r=T(out), v=classify(before, read_tree(d), expected), rc=rc)

    calls = native_calls(task)
    after, out = native_simulate(before, calls)
    res["native"] = dict(w=sum(T("Edit " + json.dumps(c, ensure_ascii=False)) for c in calls), r=T(out),
                         v=classify(before, after, expected), rc=0)

    p = arms_patch.render(task)
    if p:
        d = sandbox(before)
        rc, out = p["run"](d, env)
        res["patch"] = dict(w=T(p["text"]), r=T(out), v=classify(before, read_tree(d), expected), rc=rc)
    return res


ARMS = ["python", "bykit", "native", "patch"]
ARM_LABEL = {"python": "python heredoc", "bykit": "bykit edit", "native": "native Edit (sim)", "patch": "raw patch"}


def edit_report(tasks, bykit, env, title):
    rows = {}
    skipped = 0
    for t in tasks:
        r = run_edit_task(t, bykit, env)
        if r is None:
            skipped += 1
            continue
        rows[t["id"]] = r
    print(f"\n### {title}\n")
    print(f"{len(rows)} tasks ({skipped} skipped: spec did not apply). Tokens: {tokens.LABEL}.\n")
    print("| arm | written | result | total | vs python | byte-identical | EOL damage | no-op | wrong |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    tot = {a: sum(r[a]["w"] + r[a]["r"] for r in rows.values() if a in r) for a in ARMS}
    for a in ARMS:
        rs = [r[a] for r in rows.values() if a in r]
        if not rs:
            print(f"| {ARM_LABEL[a]} | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |")
            continue
        w, rr = sum(x["w"] for x in rs), sum(x["r"] for x in rs)
        c = lambda v: sum(1 for x in rs if x["v"] == v)
        matched = a != "native" and len(rs) == len(rows) and c("ok") == len(rows) and all(
            r.get("python", {}).get("v") == "ok" for r in rows.values())
        delta = f"{(w + rr) / tot['python'] - 1:+.0%}" if matched and tot["python"] else "—"
        print(f"| {ARM_LABEL[a]} | {w} | {rr} | {w + rr} | {delta} | {c('ok')}/{len(rs)} | {c('eol')} | {c('noop')} | {c('wrong')} |")
    print("\nPer task, written+result tokens (verdict: ok, eol, noop, wrong):\n")
    print("| task | " + " | ".join(ARM_LABEL[a] for a in ARMS) + " |")
    print("|---|" + "---:|" * len(ARMS))
    for tid, r in rows.items():
        cells = [f"{r[a]['w']}+{r[a]['r']} {r[a]['v']}" if a in r else "n/a" for a in ARMS]
        print(f"| {tid} | " + " | ".join(cells) + " |")
    return rows


# ------------------------------------------------------------------ read tasks
def hits(output, pattern, paths):
    """Set of (path, line) in grep -rn or bykit find output."""
    found, cur = set(), None
    for ln in output.splitlines():
        m = re.match(r"^(.+?):(\d+):", ln)
        if m and m.group(1) in paths:
            found.add((m.group(1), int(m.group(2))))
            continue
        if ln.strip() in paths and not ln.startswith(" "):
            cur = ln.strip()
            continue
        m = re.match(r"^\s*(\d+):", ln)
        if m and cur:
            found.add((cur, int(m.group(1))))
    return found


def grep_emulated(pattern, root):
    out = []
    for p in sorted(root.rglob("*")):
        if p.is_file():
            for i, ln in enumerate(p.read_text(encoding="utf-8").splitlines(), 1):
                if pattern in ln:
                    out.append(f"{p.relative_to(root.parent).as_posix()}:{i}:{ln}")
    return "\n".join(out)


def make_db(path):
    c = sqlite3.connect(path)
    c.execute("create table sessions(id integer primary key, title text, status text, created_at integer)")
    c.execute("create table messages(id integer primary key, session_id integer, body text)")
    c.executemany("insert into sessions values(?,?,?,?)",
                  [(i, f"Session {i} about topic {i % 17}", ("open", "done", "stale")[i % 3], 1700000000 + i * 977 % 5000 + i) for i in range(1, 401)])
    c.executemany("insert into messages values(?,?,?)", [(i, i % 400 + 1, f"message body {i}") for i in range(1, 1201)])
    c.commit()
    c.close()


def read_report(bykit, env):
    d = sandbox({p.relative_to(FIX / "read").as_posix(): p.read_bytes() for p in (FIX / "read").rglob("*") if p.is_file()})
    make_db(d / "app.db")
    PAT = "useTranslation"
    src = d / "src"
    paths = {p.relative_to(d).as_posix() for p in src.rglob("*") if p.is_file()}
    exp_hits = hits(grep_emulated(PAT, src), PAT, paths)
    q_sql = "SELECT id, title, status FROM sessions ORDER BY created_at DESC LIMIT 8"
    database = sqlite3.connect(d / "app.db")
    try:
        top = database.execute(q_sql).fetchall()
    finally:
        database.close()
    pkg = json.loads((d / "package.json").read_text())["scripts"]
    en = json.loads((d / "locales/en.json").read_text(encoding="utf-8"))
    de = json.loads((d / "locales/de.json").read_text(encoding="utf-8"))
    missing = [k for k in en if k not in de]

    py_missing = ("import json\n"
                  "en=json.load(open('locales/en.json',encoding='utf-8'))\n"
                  "de=json.load(open('locales/de.json',encoding='utf-8'))\n"
                  "print(*[k for k in en if k not in de],sep='\\n')")
    py_has = ("import json,glob,os\n"
              "fs={os.path.basename(f):json.load(open(f,encoding='utf-8')) for f in glob.glob('locales/*.json')}\n"
              "for k in ['Save','Copy link']:\n"
              "    m=[n for n,d in sorted(fs.items()) if k not in d]\n"
              "    print(k,'missing in '+', '.join(m) if m else 'all '+str(len(fs)))")
    py_sql = ("import sqlite3\n"
              "c=sqlite3.connect('file:app.db?mode=ro',uri=True)\n"
              f"for r in c.execute({q_sql!r}): print(r)")
    py_tables = ("import sqlite3\n"
                 "c=sqlite3.connect('file:app.db?mode=ro',uri=True)\n"
                 "for (n,) in c.execute(\"select name from sqlite_master where type='table'\").fetchall():\n"
                 "    print(n,c.execute(f'select count(*) from {n}').fetchone()[0])")

    def py(body):
        return "python - <<'EOF'\n" + body + "\nEOF", lambda: run([sys.executable, "-"], d, env, body)

    def emu(cmd_text, fn):
        return cmd_text, lambda: (0, fn())

    def cov_hits(out):
        return hits(out, PAT, paths) == exp_hits

    def locale_presence(out):
        lines = out.splitlines()
        if lines and lines[0].startswith("2 keys × 3 files"):
            lines = lines[1:]
        actual = [re.sub(r'^"([^"]+)": ', r'\1 ', line) for line in lines]
        return sorted(actual) == ["Copy link missing in fr.json", "Save all 3"]

    tasks = [
        ("find: all usages", cov_hits, [
            ("grep -rn", emu(f"grep -rn {PAT} src", lambda: grep_emulated(PAT, src))),
            ("bykit find (page 1)", (f"bykit find {PAT} src", lambda: run([bykit, "find", PAT, "src"], d, env))),
            ("bykit find --all", (f"bykit find {PAT} src --all", lambda: run([bykit, "find", PAT, "src", "--all"], d, env))),
        ]),
        ("json: package.json scripts", lambda out: contracts.exact_scripts(out, pkg), [
            ("python script", py("import json\nprint(json.dumps(json.load(open('package.json'))['scripts']))")),
            ("bykit json", ("bykit json package.json scripts", lambda: run([bykit, "json", "package.json", "scripts"], d, env))),
        ]),
        ("locale: keys missing in de", lambda out: sorted(out.splitlines()) == sorted(missing), [
            ("python script", py(py_missing)),
            ("bykit json --missing-in", ("bykit json locales/en.json --missing-in locales/de.json",
                                         lambda: run([bykit, "json", "locales/en.json", "--missing-in", "locales/de.json"], d, env))),
        ]),
        ("locale: --has Save / Copy link", locale_presence, [
            ("python script", py(py_has)),
            ("bykit json --has", ('bykit json locales --has "Save" --has "Copy link"',
                                  lambda: run([bykit, "json", "locales", "--has", "Save", "--has", "Copy link"], d, env))),
        ]),
        ("sqlite: latest 8 sessions", lambda out: contracts.session_rows(out, top), [
            ("python script", py(py_sql)),
            ("bykit sql", (f'bykit sql app.db "{q_sql}"', lambda: run([bykit, "sql", "app.db", q_sql], d, env))),
        ]),
        ("sqlite: tables + row counts", lambda out: contracts.table_counts(out, {"sessions": 400, "messages": 1200}), [
            ("python script", py(py_tables)),
            ("bykit sql", ("bykit sql app.db", lambda: run([bykit, "sql", "app.db"], d, env))),
        ]),
    ]
    print("\n### Read tasks\n")
    print(f"Tokens: {tokens.LABEL}. grep is emulated in Python (sorted `grep -rn`). Coverage checks the full requested result.\n")
    print("| task | arm | written | result | total | coverage |")
    print("|---|---|---:|---:|---:|---:|")
    rows = []
    for name, cover, arms in tasks:
        for arm, (cmd, runner) in arms:
            rc, out = runner()
            w, r = T(cmd), T(out)
            cv = float(cover(out)) if rc == 0 else 0.0
            rows.append(dict(task=name, arm=arm, w=w, r=r, cov=cv, rc=rc))
            print(f"| {name} | {arm} | {w} | {r} | {w + r} | {cv:.0%} |")
    return rows


# ------------------------------------------------------------------ main
def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--bykit")
    ap.add_argument("--corpus", help="dir with good.pkl read from outside the repo (never copied)")
    ap.add_argument("--corpus-repo", default=os.environ.get("BENCH_CORPUS_REPO"), help="git dir holding the corpus blobs")
    ap.add_argument("--json", help="also write results here")
    ap.add_argument("--only", choices=["edit", "read"])
    a = ap.parse_args()
    bykit = find_bykit(a.bykit)
    os.environ["BYKIT"] = str(bykit)  # arms_patch runs the same binary
    env = make_env()
    ver = run([bykit, "--version"], None, env)[1].strip()
    print(f"# bykit token benchmark\n\nbinary: `{E.scrub(bykit)}` ({ver}); tokens: {tokens.LABEL}")
    result = {}
    if a.only != "read":
        result["edit"] = edit_report(load_fixture_tasks(), bykit, env, "Edit tasks (synthetic fixtures)")
        if a.corpus:
            ct = load_corpus_tasks(a.corpus, a.corpus_repo)
            if ct:
                result["corpus"] = edit_report(ct, bykit, env, f"Edit tasks (corpus, {len(ct)} candidates)")
    if a.only != "edit":
        result["read"] = read_report(bykit, env)
    if a.json:
        E.save_json(a.json, result)


if __name__ == "__main__":
    main()
