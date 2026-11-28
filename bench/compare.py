#!/usr/bin/env python3
"""bykit vs the usual tools: wall-clock speed AND tokens, side by side.

    python bench/compare.py                         # small + large scale, 20 timed runs
    python bench/compare.py --scale large --runs 30
    python bench/compare.py --skip-browser --out bench/results/compare.md

"The usual tools" = what coding agents reach for instead of bykit: rg, grep, git grep, cat,
sed, sqlite3, git diff, PowerShell/netstat, `python -` / `node -e` scripts, a Python
Playwright script, and the agent's native Edit tool (simulated, tokens only).

Per row: written tokens (what the agent types), output tokens (what it reads back), the
correctness column (coverage of required facts, or byte-identical result files), and wall
time: median and min of N timed runs after warmups (arms interleaved), plus the 90th percentile
run. Every process is spawned directly (no shell) unless the arm itself is a shell pipeline;
those rows say so, and the floor table shows what process startup alone costs.

Inputs are generated into a temp dir (deterministic, synthetic, never committed). bykit state
goes to a temp LOCALAPPDATA / XDG_STATE_HOME. The port arms kill only listeners this script
started on a free port.
"""
import argparse
import json
import os
import platform
import random
import shutil
import socket
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import tokens  # noqa: E402
import arms_patch  # noqa: E402
import run as R  # noqa: E402  (edit-task arms and helpers from the token benchmark)

T = tokens.count
WIN = os.name == "nt"
PY = sys.executable
TIMEOUT = 120
SCALES = {
    #        src files, outline lines (methods), locale keys, db rows, run output lines
    "small": dict(files=200, methods=30, keys=200, rows=400, lines=300, changed=8),
    "large": dict(files=4000, methods=170, keys=3000, rows=200_000, lines=5000, changed=60),
}
LOCALES = ["en", "de", "fr", "es", "it", "ja", "pt", "tr"]


def which(name):
    p = shutil.which(name)
    if p or name != "rg":
        return p
    # no rg on PATH (a shell function is not visible here): $BENCH_RG, else the newest editor-bundled ripgrep
    if os.environ.get("BENCH_RG"):
        return os.environ["BENCH_RG"]
    home = Path(os.environ.get("LOCALAPPDATA", "")) / "Programs"
    cands = list(home.glob("Microsoft VS Code/*/resources/app/node_modules/@vscode/ripgrep/bin/rg.exe"))
    cands += list(home.glob("Microsoft VS Code/resources/app/node_modules/@vscode/ripgrep/bin/rg.exe"))
    cands += list(home.glob("cursor/resources/app/node_modules/@cursor/ripgrep-*/bin/rg.exe"))

    def ver(c):
        out = subprocess.run([str(c), "--version"], capture_output=True, text=True).stdout.split()
        return tuple(int(x) for x in out[1].split("-")[0].split(".")) if len(out) > 1 else (0,)

    return str(max(cands, key=ver)) if cands else None


RG = None


# ------------------------------------------------------------------ timing core
class Arm:
    """steps: list of dict(cmd=[...], stdin=str|None, cwd=Path, setup=callable|None).
    Time = sum of the steps' wall times; setup runs untimed before its step."""

    def __init__(self, name, written, steps, note=""):
        self.name, self.written, self.steps, self.note = name, written, steps, note
        self.times, self.cold, self.out, self.rc = [], None, "", 0


def run_once(arm, env):
    total, outs, rc = 0.0, [], 0
    for s in arm.steps:
        if s.get("setup"):
            s["setup"]()
        data = s["stdin"].encode("utf-8") if s.get("stdin") is not None else None
        t0 = time.perf_counter()
        r = subprocess.run(s["cmd"], cwd=s.get("cwd"), env=env, input=data, capture_output=True, timeout=TIMEOUT,
                           **({} if data is not None else {"stdin": subprocess.DEVNULL}))
        total += time.perf_counter() - t0
        outs.append((r.stdout + r.stderr).decode("utf-8", "replace"))
        rc = rc or r.returncode
    return total, "\n".join(o.rstrip("\n") for o in outs), rc


def measure(arms, env, runs, warmup):
    for i in range(warmup + runs):
        order = arms[i % len(arms):] + arms[:i % len(arms)]  # rotate: no arm always first
        for a in order:
            t, out, rc = run_once(a, env)
            if a.cold is None:
                a.cold = t
            if i >= warmup:
                a.times.append(t)
            a.out, a.rc = out, rc
    return arms


def ms(x):
    if x is None:
        return "—"
    v = x * 1000
    return f"{v:,.0f}" if v >= 100 else f"{v:.1f}"


# ------------------------------------------------------------------ workspace
WORDS = ["panel", "list", "store", "header", "dialog", "table", "chart", "menu", "card", "form", "toast", "badge"]


def gen_workspace(root, sc):
    rnd = random.Random(7)
    root.mkdir(parents=True, exist_ok=True)
    (root / ".gitignore").write_text(newline="", data="node_modules/\ndist/\n", encoding="utf-8")
    exp_hits = set()
    for i in range(sc["files"]):
        d = f"src/features/{WORDS[i % len(WORDS)]}{i // 120}"
        name = f"{WORDS[(i * 7) % len(WORDS)].title()}{i}.tsx"
        uses = i % 5 == 0
        lines = [f'import {{ Card }} from "../../shared/Card";']
        if uses:
            lines.append('import { useTranslation } from "react-i18next";')
        lines.append("")
        lines.append(f"export function C{i}({{ id }}: {{ id: string }}) {{")
        if uses:
            lines.append("  const { t } = useTranslation();")
        for j in range(rnd.randint(8, 30)):
            lines.append(f"  const v{j} = compute{j % 9}(id, {j});")
        lines.append(f'  return <Card title={{{"t" if uses else "String"}("{WORDS[i % 12]} {i}")}} />;')
        lines.append("}")
        rel = f"{d}/{name}"
        p = root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(("\n".join(lines) + "\n").encode())
        for n, ln in enumerate(lines, 1):
            if "useTranslation" in ln:
                exp_hits.add((rel, n))
    # ignored noise an un-ignoring search walks into
    for i in range(max(10, sc["files"] // 20)):
        p = root / f"node_modules/react-i18next/dist/chunk{i}.js"
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(newline="", data="".join(f"export function useTranslation{k}(){{return {k}}}\n" for k in range(40)))
    # one big source file
    out = ["// engine: synthetic", 'import { EventEmitter } from "node:events";', ""]
    for k in range(sc["methods"] // 10):
        out += [f"export interface Options{k} {{", f"  name{k}: string;", f"  size{k}?: number;", "}", ""]
    out += ["export class Engine extends EventEmitter {", "  private state = new Map<string, number>();", ""]
    for m in range(sc["methods"]):
        out.append(f"  async method{m}(input: string, opts: Options{m // 10}): Promise<number> {{")
        for j in range(26):
            out.append(f"    const step{j} = await this.stage{j % 5}(input, {m * 31 + j});")
        out += [f"    this.emit('method{m}', step0);", "    return step25;", "  }", ""]
    out.append("}")
    for k in range(sc["methods"] // 5):
        out += ["", f"export function helper{k}(x: number): number {{", f"  return x * {k} + 1;", "}"]
    (root / "src/engine.ts").write_text(newline="", data="\n".join(out) + "\n", encoding="utf-8")
    # package.json with realistic weight
    pkg = {"name": "demo-app", "version": "1.4.0", "private": True, "type": "module",
           "scripts": {"dev": "vite", "build": "tsc -b && vite build", "test": "vitest run", "lint": "eslint .",
                       "typecheck": "tsc --noEmit", "preview": "vite preview"},
           "dependencies": {f"dep-{w}-{i}": f"^{i}.{i % 7}.0" for i, w in enumerate(WORDS * 4)},
           "devDependencies": {f"dev-{w}-{i}": f"~{i % 9}.{i}.1" for i, w in enumerate(WORDS * 3)},
           "browserslist": ["defaults", "not ie 11"], "engines": {"node": ">=20"}}
    (root / "package.json").write_text(newline="", data=json.dumps(pkg, indent=2) + "\n", encoding="utf-8")
    # locales
    keys = [f"{WORDS[i % 12].title()} label {i}" for i in range(sc["keys"])]
    missing = set(keys[3::97])
    for loc in LOCALES:
        d = {k: f"{loc}: {k}" for k in keys if loc == "en" or k not in missing or loc != "de"}
        (root / f"locales/{loc}.json").parent.mkdir(parents=True, exist_ok=True)
        (root / f"locales/{loc}.json").write_text(newline="", data=json.dumps(d, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    # sqlite
    db = root / "app.db"
    c = sqlite3.connect(db)
    c.execute("create table sessions(id integer primary key, title text, status text, created_at integer)")
    c.execute("create table messages(id integer primary key, session_id integer, body text)")
    c.execute("create index sessions_created on sessions(created_at)")
    n = sc["rows"]
    c.executemany("insert into sessions values(?,?,?,?)",
                  ((i, f"Session {i} about topic {i % 17}", ("open", "done", "stale")[i % 3], 1_700_000_000 + (i * 7919) % (n * 3)) for i in range(1, n + 1)))
    c.executemany("insert into messages values(?,?,?)", ((i, i % n + 1, f"message body {i}") for i in range(1, 3 * n + 1)))
    c.commit()
    c.close()
    # git repo for git grep / diff
    g = ["git", "-c", "user.email=b@e.x", "-c", "user.name=bench", "-c", "core.autocrlf=false"]
    subprocess.run(["git", "init", "-q"], cwd=root, check=True)
    subprocess.run(g + ["add", "-A"], cwd=root, check=True)
    subprocess.run(g + ["commit", "-qm", "init"], cwd=root, check=True)
    return dict(exp_hits=exp_hits, missing=sorted(missing), keys=keys, pkg=pkg)


def norm_path(s):
    s = s.replace("\\", "/")
    return s[2:] if s.startswith("./") else s


def hits_any(output):
    """(path, line) pairs from `path:line:` (rg, grep, git grep) or bykit's grouped output."""
    found, cur = set(), None
    for ln in output.splitlines():
        a = ln.split(":", 2)
        if len(a) == 3 and a[1].isdigit():
            found.add((norm_path(a[0]), int(a[1])))
            continue
        if ln and not ln.startswith(" ") and ":" not in ln:
            cur = norm_path(ln.strip())
            continue
        s = ln.strip()
        if cur and ":" in s and s.split(":", 1)[0].isdigit():
            found.add((cur, int(s.split(":", 1)[0])))
    return found


# ------------------------------------------------------------------ reporting
class Report:
    def __init__(self):
        self.lines = []

    def p(self, s=""):
        print(s, flush=True)
        self.lines.append(s)

    def table(self, title, arms, cov_fn=None, intro=""):
        """One row per arm. The token and time ratios compare against the first bykit arm with
        complete coverage (marked "base"), so a paged first answer is never the yardstick."""
        self.p(f"\n#### {title}\n")
        if intro:
            self.p(intro + "\n")
        self.p("| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |")
        self.p("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        covs = {id(a): (cov_fn(a) if cov_fn else "") for a in arms}
        bykits = [a for a in arms if a.name.startswith("bykit")] or arms[:1]
        base = next((a for a in bykits if complete(covs[id(a)])), bykits[0])
        out_tok = lambda a: T(a.out) if a.out else getattr(a, "out_tok", 0)
        bt = base.written + out_tok(base)
        bmed = statistics.median(base.times) if base.times else None
        rows = []
        for a in arms:
            o = out_tok(a)
            tot = a.written + o
            med = statistics.median(a.times) if a.times else None
            p90 = sorted(a.times)[max(0, int(round(0.9 * len(a.times))) - 1)] if a.times else None
            cov = covs[id(a)]
            vs = "base" if a is base else (f"{tot / bt - 1:+.0%}" if bt else "")
            xt = "—" if a is base or not med or not bmed else f"{med / bmed:.1f}×"
            nm = a.name + (" ¹" if a.note else "")
            self.p(f"| {nm} | {a.written:,} | {o:,} | {tot:,} | {vs} | {cov} | {ms(med)} | {ms(min(a.times) if a.times else None)} | {ms(p90)} | {xt} |")
            rows.append(dict(arm=a.name, written=a.written, output=o, total=tot, correct=cov, median=med,
                             min=min(a.times) if a.times else None, p90=p90, base=a is base))
        notes = [f"{a.name}: {a.note}" for a in arms if a.note]
        if notes:
            self.p("\n¹ " + " · ".join(notes))
        return rows


def complete(cov):
    """True when a correctness cell says nothing required is missing."""
    import re as _re
    cov = str(cov).strip()
    if not cov:
        return True
    if cov.startswith("100%") or cov.startswith("all files identical") or cov in ("PID found", "200 OK"):
        return True
    m = _re.match(r"(?:freed )?(\d+)/(\d+)\b", cov)
    return bool(m) and m.group(1) == m.group(2) and "damage" not in cov


# ------------------------------------------------------------------ tasks
def task_find(ws, info, bk, env, rep, runs, warm):
    pat = "useTranslation"
    grep = which("grep")
    arms = [
        Arm("bykit find (page 1)", T(f"bykit find {pat} ."), [dict(cmd=[bk, "find", pat, "."], cwd=ws)]),
        Arm("bykit find --all", T(f"bykit find {pat} . --all"), [dict(cmd=[bk, "find", pat, ".", "--all"], cwd=ws)]),
        Arm("rg -n", T(f"rg -n {pat}"), [dict(cmd=[RG, "-n", pat, "."], cwd=ws)]),
        Arm("git grep -n", T(f"git grep -n {pat}"), [dict(cmd=["git", "grep", "-n", pat], cwd=ws)]),
        Arm("grep -rn (excl. .git)", T(f"grep -rn {pat} . --exclude-dir=.git"),
            [dict(cmd=[grep, "-rn", pat, ".", "--exclude-dir=.git"], cwd=ws)],
            note="grep does not read .gitignore, so it also prints the node_modules hits"),
    ]
    measure(arms, env, runs, warm)
    exp = info["exp_hits"]
    return rep.table(f"Search a repo: every `{pat}` ({len(exp)} hits in {len({p for p, _ in exp})} files)", arms,
                     lambda a: f"{len(hits_any(a.out) & exp) / len(exp):.0%}")


def task_outline(ws, info, bk, env, rep, runs, warm, sc):
    f = "src/engine.ts"
    n_lines = (ws / f).read_text().count("\n")
    pat = r"^\s*(export |async |class |interface |function )"
    grep = which("grep")
    arms = [
        Arm("bykit read --outline", T(f"bykit read {f} --outline"), [dict(cmd=[bk, "read", f, "--outline"], cwd=ws)],
            note="first page only when the outline overflows the budget"),
        Arm("bykit read --outline --all", T(f"bykit read {f} --outline --all"),
            [dict(cmd=[bk, "read", f, "--outline", "--all"], cwd=ws)]),
        Arm("cat", T(f"cat {f}"), [dict(cmd=[which("cat"), f], cwd=ws)]),
        Arm("grep -nE declarations", T(f"grep -nE '{pat}' {f}"), [dict(cmd=[grep, "-nE", pat, f], cwd=ws)]),
        Arm("rg -n declarations", T(f"rg -n '{pat}' {f}"), [dict(cmd=[RG, "-n", pat, f], cwd=ws)]),
    ]
    measure(arms, env, runs, warm)
    names = [f"method{m}" for m in range(sc["methods"])] + ["Engine"] + [f"helper{k}" for k in range(sc["methods"] // 5)]
    return rep.table(f"Understand a {n_lines:,}-line file (declarations: {len(names)})", arms,
                     lambda a: f"{sum(1 for n in names if n in a.out) / len(names):.0%}")


def task_symbol(ws, info, bk, env, rep, runs, warm, sc):
    f = "src/engine.ts"
    m = sc["methods"] // 2
    text = (ws / f).read_text().split("\n")
    start = next(i for i, l in enumerate(text, 1) if f"async method{m}(" in l)
    grep, sed = which("grep"), which("sed")
    py = (f"import re\nL=open('{f}',encoding='utf-8').read().split('\\n')\n"
          f"i=next(i for i,l in enumerate(L) if 'method{m}(' in l)\nprint('\\n'.join(L[i:i+40]))")
    arms = [
        Arm("bykit read --symbol", T(f"bykit read {f} --symbol Engine.method{m}"),
            [dict(cmd=[bk, "read", f, "--symbol", f"Engine.method{m}"], cwd=ws)]),
        Arm("grep -n + sed -n (2 calls)", T(f"grep -n 'method{m}(' {f}") + T(f"sed -n '{start},{start + 39}p' {f}"),
            [dict(cmd=[grep, "-n", f"method{m}(", f], cwd=ws), dict(cmd=[sed, "-n", f"{start},{start + 39}p", f], cwd=ws)],
            note="the agent guesses a 40-line window after seeing the grep line"),
        Arm("python script", T("python - <<'EOF'\n" + py + "\nEOF"), [dict(cmd=[PY, "-"], stdin=py, cwd=ws)]),
    ]
    measure(arms, env, runs, warm)
    body = text[start - 1:start + 30]
    need = [l.strip() for l in body if l.strip()]
    return rep.table(f"Read one method (`Engine.method{m}`, 31 lines) of that file", arms,
                     lambda a: f"{sum(1 for l in need if l in a.out) / len(need):.0%}")


def task_json(ws, info, bk, env, rep, runs, warm):
    py = "import json;print(json.dumps(json.load(open('package.json'))['scripts'],indent=2))"
    js = "console.log(JSON.stringify(require('./package.json').scripts,null,2))"
    arms = [
        Arm("bykit json", T("bykit json package.json scripts"), [dict(cmd=[bk, "json", "package.json", "scripts"], cwd=ws)]),
        Arm("cat", T("cat package.json"), [dict(cmd=[which("cat"), "package.json"], cwd=ws)]),
        Arm("python -c", T(f'python -c "{py}"'), [dict(cmd=[PY, "-c", py], cwd=ws)]),
        Arm("node -e", T(f'node -e "{js}"'), [dict(cmd=["node", "-e", js], cwd=ws)]),
    ]
    measure(arms, env, runs, warm)
    facts = list(info["pkg"]["scripts"].values())
    return rep.table("Read `scripts` from package.json", arms,
                     lambda a: f"{sum(1 for f in facts if f in a.out) / len(facts):.0%}",
                     intro="jq is not installed on this machine, so it is not measured.")


def task_missing(ws, info, bk, env, rep, runs, warm):
    py = ("import json\nen=json.load(open('locales/en.json',encoding='utf-8'))\n"
          "de=json.load(open('locales/de.json',encoding='utf-8'))\nprint(*[k for k in en if k not in de],sep='\\n')")
    js = ("const en=require('./locales/en.json'),de=require('./locales/de.json');"
          "console.log(Object.keys(en).filter(k=>!(k in de)).join('\\n'))")
    arms = [
        Arm("bykit json --missing-in", T("bykit json locales/en.json --missing-in locales/de.json"),
            [dict(cmd=[bk, "json", "locales/en.json", "--missing-in", "locales/de.json"], cwd=ws)]),
        Arm("python script", T("python - <<'EOF'\n" + py + "\nEOF"), [dict(cmd=[PY, "-"], stdin=py, cwd=ws)]),
        Arm("node -e", T(f'node -e "{js}"'), [dict(cmd=["node", "-e", js], cwd=ws)]),
    ]
    measure(arms, env, runs, warm)
    miss = info["missing"]
    return rep.table(f"Keys missing in de.json ({len(info['keys']):,} keys, {len(miss)} missing)", arms,
                     lambda a: f"{sum(1 for k in miss if k in a.out) / len(miss):.0%}")


def task_set_each(ws, info, bk, env, rep, runs, warm):
    key = "Copy link"
    vals = {f"{l}.json": f"{l}: Copy link" for l in LOCALES}
    orig = {f: (ws / "locales" / f).read_bytes() for f in vals}

    def expected():
        out = {}
        for f, b in orig.items():
            d = json.loads(b)
            d[key] = vals[f]
            out[f] = (json.dumps(d, indent=2, ensure_ascii=False) + "\n").encode()
        return out

    exp = expected()

    def reset():
        for f, b in orig.items():
            (ws / "locales" / f).write_bytes(b)

    plan = json.dumps({f: {key: v} for f, v in vals.items()}, ensure_ascii=False)
    py = ("import json\nV=" + json.dumps(vals, ensure_ascii=False) + "\nfor f,v in V.items():\n"
          "    p='locales/'+f\n    d=json.load(open(p,encoding='utf-8'))\n    d['Copy link']=v\n"
          "    open(p,'w',encoding='utf-8',newline='').write(json.dumps(d,indent=2,ensure_ascii=False)+'\\n')")
    js = ("const fs=require('fs');const V=" + json.dumps(vals, ensure_ascii=False) + ";"
          "for(const[f,v]of Object.entries(V)){const p='locales/'+f;const d=JSON.parse(fs.readFileSync(p,'utf8'));"
          "d['Copy link']=v;fs.writeFileSync(p,JSON.stringify(d,null,2)+'\\n')}")
    results = {}

    def snap(name):
        def f():
            results[name] = {x: (ws / "locales" / x).read_bytes() for x in vals}
            reset()
        return f

    arms = [
        Arm("bykit json --set-each", T(f"bykit json locales --set-each '{plan}'"),
            [dict(cmd=[bk, "json", "locales", "--set-each", plan], cwd=ws, setup=reset)]),
        Arm("python script", T("python - <<'EOF'\n" + py + "\nEOF"), [dict(cmd=[PY, "-"], stdin=py, cwd=ws, setup=reset)]),
        Arm("node -e", T(f'node -e "{js}"'), [dict(cmd=["node", "-e", js], cwd=ws, setup=reset)]),
    ]
    measure(arms, env, runs, warm)
    verdict = {}
    for a in arms:  # one more untimed run each to capture the files it wrote
        reset()
        run_once(a, env)
        got = {x: (ws / "locales" / x).read_bytes() for x in vals}
        verdict[a.name] = sum(1 for x in vals if got[x] == exp[x])
    reset()
    return rep.table(f"Add one key to {len(vals)} locale files ({len(info['keys']):,} keys each)", arms,
                     lambda a: f"{verdict[a.name]}/{len(vals)} files")


def task_sql(ws, info, bk, env, rep, runs, warm, sc):
    q = "SELECT id, title, status FROM sessions ORDER BY created_at DESC LIMIT 8"
    s3 = which("sqlite3")
    py = f"import sqlite3\nc=sqlite3.connect('file:app.db?mode=ro',uri=True)\nfor r in c.execute({q!r}): print(r)"
    top = [str(r[0]) for r in sqlite3.connect(ws / "app.db").execute(q)]
    arms = [Arm("bykit sql", T(f'bykit sql app.db "{q}"'), [dict(cmd=[bk, "sql", "app.db", q], cwd=ws)])]
    if s3:
        arms.append(Arm("sqlite3 -readonly", T(f'sqlite3 -readonly app.db "{q}"'), [dict(cmd=[s3, "-readonly", "app.db", q], cwd=ws)]))
    arms.append(Arm("python script", T("python - <<'EOF'\n" + py + "\nEOF"), [dict(cmd=[PY, "-"], stdin=py, cwd=ws)]))
    measure(arms, env, runs, warm)
    rows = rep.table(f"SQLite: latest 8 sessions ({sc['rows']:,} rows)", arms,
                     lambda a: f"{sum(1 for i in top if i in a.out) / len(top):.0%}")

    pyt = ("import sqlite3\nc=sqlite3.connect('file:app.db?mode=ro',uri=True)\n"
           "for (n,) in c.execute(\"select name from sqlite_master where type='table'\").fetchall():\n"
           "    print(n,c.execute(f'select count(*) from {n}').fetchone()[0])")
    cq = "select 'sessions',count(*) from sessions union all select 'messages',count(*) from messages"
    arms = [Arm("bykit sql (no query)", T("bykit sql app.db"), [dict(cmd=[bk, "sql", "app.db"], cwd=ws)])]
    if s3:
        arms.append(Arm("sqlite3 .tables + count (2 calls)", T("sqlite3 app.db .tables") + T(f'sqlite3 -readonly app.db "{cq}"'),
                        [dict(cmd=[s3, "-readonly", "app.db", ".tables"], cwd=ws), dict(cmd=[s3, "-readonly", "app.db", cq], cwd=ws)]))
    arms.append(Arm("python script", T("python - <<'EOF'\n" + pyt + "\nEOF"), [dict(cmd=[PY, "-"], stdin=pyt, cwd=ws)]))
    measure(arms, env, runs, warm)
    facts = ["sessions", "messages", f"{sc['rows']}", f"{3 * sc['rows']}"]
    facts_alt = ["sessions", "messages", f"{sc['rows']:,}", f"{3 * sc['rows']:,}"]
    rows += rep.table("SQLite: tables with row counts", arms,
                      lambda a: f"{max(sum(1 for f in facts if f in a.out), sum(1 for f in facts_alt if f in a.out)) / 4:.0%}")
    return rows


def node_edit_script(task):
    lines = ["const fs=require('fs');"]
    for path, es in R.by_path(task["edits"]).items():
        lines.append(f"{{const p={json.dumps(path)};let s=fs.readFileSync(p,'utf8');")
        for e in es:
            o, n = json.dumps(e["old"], ensure_ascii=False) if e["kind"] != "append" else None, json.dumps(e["new"], ensure_ascii=False)
            if e["kind"] == "append":
                lines.append(f"s+={n};")
            elif e["kind"] == "all":
                lines.append(f"s=s.split({o}).join({n});")
            else:
                lines.append(f"if(!s.includes({o}))throw new Error('miss');s=s.replace({o},()=>{n});")
        lines.append("fs.writeFileSync(p,s)}")
    return "\n".join(lines)


def task_edit(bk, env, rep, runs, warm):
    tasks = R.load_fixture_tasks()
    groups = {"bykit edit (raw patch)": [], "bykit edit (JSON plan)": [], "python heredoc": [], "node script": []}
    written = dict.fromkeys(groups, 0)
    verdict = {k: {} for k in groups}
    sandboxes = []
    for t in tasks:
        before = t["files"]
        exp = R.apply_spec(before, t["edits"])
        if exp is None:
            continue
        d = Path(tempfile.mkdtemp(prefix="bykit-cmp-edit-"))
        sandboxes.append(d)

        def reset(d=d, before=before):
            for rel, data in before.items():
                p = d / rel
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_bytes(data)

        def check(name, d=d, before=before, exp=exp, tid=t["id"]):
            verdict[name][tid] = R.classify(before, R.read_tree(d), exp)

        patch = arms_patch.render(t)
        plan, plan_cmd = R.bykit_plan(t)
        body, py_cmd = R.python_script(t)
        js = node_edit_script(t)
        raw = patch["text"][len("bykit edit <<'EOF'\n"):-len("EOF")]  # the patch itself, without the heredoc wrapper
        groups["bykit edit (raw patch)"].append(dict(cmd=[bk, "edit"], stdin=raw, cwd=d, setup=reset, check=check))
        written["bykit edit (raw patch)"] += T(patch["text"])
        groups["bykit edit (JSON plan)"].append(dict(cmd=[bk, "edit"], stdin=plan, cwd=d, setup=reset, check=check))
        written["bykit edit (JSON plan)"] += T(plan_cmd)
        groups["python heredoc"].append(dict(cmd=[PY, "-"], stdin=body, cwd=d, setup=reset, check=check))
        written["python heredoc"] += T(py_cmd)
        groups["node script"].append(dict(cmd=["node", "-"], stdin=js, cwd=d, setup=reset, check=check))
        written["node script"] += T("node - <<'EOF'\n" + js + "\nEOF")
    arms = [Arm(k, written[k], v, note="throws on the CRLF task: its LF old text is not found, so nothing is written"
                if k == "node script" else "") for k, v in groups.items()]
    measure(arms, env, runs, warm)
    for a in arms:  # untimed verification pass
        for s in a.steps:
            s["setup"]()
            subprocess.run(s["cmd"], cwd=s["cwd"], env=env, input=s["stdin"].encode(), capture_output=True)
            s["check"](a.name)
    # native Edit tool: no process to time, tokens only (simulated, exact match)
    nat = Arm("native Edit tool (sim)", 0, [], note="runs inside the agent: no process, so no wall time; tokens simulated; the exact-match simulator misses the CRLF task, the real tool may normalise it")
    outs, ok = [], {}
    for t in tasks:
        exp = R.apply_spec(t["files"], t["edits"])
        if exp is None:
            continue
        calls = R.native_calls(t)
        after, out = R.native_simulate(t["files"], calls)
        nat.written += sum(T("Edit " + json.dumps(c, ensure_ascii=False)) for c in calls)
        outs.append(out)
        ok[t["id"]] = R.classify(t["files"], after, exp)
    nat.out = "\n".join(outs)
    verdict[nat.name] = ok
    arms.append(nat)
    n = len(verdict["python heredoc"])

    def cov(a):
        v = verdict[a.name]
        good = sum(1 for x in v.values() if x == "ok")
        eol = sum(1 for x in v.values() if x == "eol")
        return f"{good}/{n}" + (f" ({eol} EOL damage)" if eol else "")

    for d in sandboxes:
        shutil.rmtree(d, ignore_errors=True)
    return rep.table(f"Edit files: the {n} benchmark edit tasks, run back to back (byte-identical result)", arms, cov,
                     intro="Time is the sum of the 8 processes; resetting the files between runs is not timed.")


def task_replace(ws, info, bk, env, rep, runs, warm, settle=0.0):
    src = ws / "src"
    files = sorted(p for p in src.rglob("*.tsx"))
    orig = {p: p.read_bytes() for p in files}
    exp = {p: b.replace(b"useTranslation", b"useT") for p, b in orig.items()}
    changed = sum(1 for p in files if orig[p] != exp[p])

    def reset():
        for p, b in orig.items():
            if p.read_bytes() != b:
                p.write_bytes(b)
        time.sleep(settle)  # untimed: on Windows the AV scan of the restored files would land in the next run

    py = ("import pathlib\nfor p in pathlib.Path('src').rglob('*.tsx'):\n"
          "    s=p.read_text(encoding='utf-8')\n    if 'useTranslation' in s:\n"
          "        p.write_text(s.replace('useTranslation','useT'),encoding='utf-8',newline='')")
    bash = which("bash")
    pipe = "grep -rl useTranslation src | xargs sed -i 's/useTranslation/useT/g'"
    pipe_rg = "rg -l useTranslation src | xargs sed -i 's/useTranslation/useT/g'"
    arms = [
        Arm("bykit replace --apply", T("bykit replace useTranslation useT src --apply"),
            [dict(cmd=[bk, "replace", "useTranslation", "useT", "src", "--apply"], cwd=ws, setup=reset)]),
        Arm("python script", T("python - <<'EOF'\n" + py + "\nEOF"), [dict(cmd=[PY, "-"], stdin=py, cwd=ws, setup=reset)]),
        Arm("grep -rl | xargs sed -i", T(pipe), [dict(cmd=[bash, "-c", pipe], cwd=ws, setup=reset)],
            note="a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count"),
        Arm("rg -l | xargs sed -i", T(pipe_rg), [dict(cmd=[bash, "-c", pipe_rg], cwd=ws, setup=reset)],
            note="on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist" if WIN else ""),
    ]
    measure(arms, env, runs, warm)
    ver = {}
    for a in arms:
        reset()
        run_once(a, env)
        got = {p: p.read_bytes() for p in files}
        ver[a.name] = sum(1 for p in files if got[p] == exp[p]) == len(files)
    reset()
    return rep.table(f"Rename `useTranslation` → `useT` across {len(files):,} files ({changed} change)", arms,
                     lambda a: "all files identical" if ver[a.name] else "MISMATCH (no-op)",
                     intro=(f"Only changed files are restored between runs, then {settle:.0f} s settle (untimed) so the "
                            "antivirus scan of the restore is not timed." if settle else ""))


def task_diff(ws, info, bk, env, rep, runs, warm, sc):
    files = sorted((ws / "src").rglob("*.tsx"))[: sc["changed"]]
    orig = {p: p.read_bytes() for p in files}
    for i, p in enumerate(files):
        p.write_bytes(orig[p].replace(b"compute1(", b"computeNext(") + (f"// touched {i}\n".encode()))
    rels = [p.relative_to(ws).as_posix() for p in files]
    arms = [
        Arm("bykit diff", T("bykit diff"), [dict(cmd=[bk, "diff"], cwd=ws)]),
        Arm("git diff --stat", T("git diff --stat"), [dict(cmd=["git", "-c", "core.autocrlf=false", "diff", "--stat"], cwd=ws)],
            note="--stat shortens long paths with '…/', so a path may be partly hidden"),
        Arm("git diff", T("git diff"), [dict(cmd=["git", "-c", "core.autocrlf=false", "diff"], cwd=ws)]),
    ]
    measure(arms, env, runs, warm)
    rows = rep.table(f"What changed? ({len(files)} modified files)", arms,
                     lambda a: f"{sum(1 for r in rels if r in a.out or r.split('/')[-1] in a.out) / len(rels):.0%} files named")
    for p, b in orig.items():
        p.write_bytes(b)
    return rows


def task_run(ws, info, bk, env, rep, runs, warm, sc, similar=False):
    n = sc["lines"]
    gen = ws / "fake_test.py"
    fails = [n // 4, n // 2, (3 * n) // 4]
    if similar:  # one bug failing three tests the same way
        msgs = {i: f"  AssertionError: expected {i} to equal {i + 1}" for i in fails}
    else:
        msgs = {fails[0]: f"  AssertionError: expected {fails[0]} to equal {fails[0] + 1}",
                fails[1]: "  TypeError: Cannot read properties of undefined (reading 'id')",
                fails[2]: "  Error: Test timed out in 5000ms."}
    gen.write_text(newline="", data="\n".join([
        "import sys",
        f"M={msgs!r}",
        f"for i in range({n}):",
        "    if i in M:",
        "        print(f'FAIL tests/unit/case_{i}.test.ts > handles input {i}')",
        "        print(M[i])",
        "    else:",
        "        print(f'  ok  tests/unit/case_{i}.test.ts > handles input {i} (3 ms)')",
        f"print('Tests  3 failed | {n - 3} passed ({n})')",
        "sys.exit(1)", ""]), encoding="utf-8")
    bash = which("bash")
    arms = [
        Arm("bykit run --", T("bykit run -- python fake_test.py"), [dict(cmd=[bk, "run", "--", PY, "fake_test.py"], cwd=ws)]),
        Arm("raw output", T("python fake_test.py"), [dict(cmd=[PY, "fake_test.py"], cwd=ws)]),
        Arm("| tail -40", T("python fake_test.py 2>&1 | tail -40"),
            [dict(cmd=[bash, "-c", f"'{Path(PY).as_posix()}' fake_test.py 2>&1 | tail -40"], cwd=ws)],
            note="bash pipeline (includes bash startup)"),
        Arm("| grep -E 'FAIL|Error'", T("python fake_test.py 2>&1 | grep -E 'FAIL|Error'"),
            [dict(cmd=[bash, "-c", f"'{Path(PY).as_posix()}' fake_test.py 2>&1 | grep -E 'FAIL|Error'"], cwd=ws)],
            note="the agent must already know what to grep for, and loses the summary line"),
    ]
    measure(arms, env, runs, warm)
    facts = [f"case_{i}.test.ts" for i in fails] + [m.strip() for m in msgs.values()] + ["3 failed"]
    kind = "3 failures with the same message" if similar else "3 different failures"
    return rep.table(f"Run a failing test suite ({n:,} output lines, {kind})", arms,
                     lambda a: f"{sum(1 for f in facts if f in a.out) / len(facts):.0%}")


# ------------------------------------------------------------------ processes: port, serve
def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    p = s.getsockname()[1]
    s.close()
    return p


def start_listener(port):
    code = ("import socket,time\ns=socket.socket()\ns.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1)\n"
            f"s.bind(('127.0.0.1',{port}))\ns.listen()\ntime.sleep(600)")
    p = subprocess.Popen([PY, "-c", code], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    for _ in range(200):
        try:
            socket.create_connection(("127.0.0.1", port), timeout=0.2).close()
            return p
        except OSError:
            time.sleep(0.02)
    p.kill()
    raise RuntimeError("listener did not start")


def task_port(ws, bk, env, rep, runs, warm):
    port = free_port()
    lst = start_listener(port)
    pid = str(lst.pid)
    arms = [Arm("bykit port", T(f"bykit port {port}"), [dict(cmd=[bk, "port", str(port)])])]
    if WIN:
        ps = (f"Get-NetTCPConnection -LocalPort {port} -State Listen | ForEach-Object "
              "{ Get-Process -Id $_.OwningProcess | Select-Object Id,ProcessName,Path }")
        arms += [Arm("PowerShell Get-NetTCPConnection", T(f'powershell -NoProfile -c "{ps}"'),
                     [dict(cmd=["powershell", "-NoProfile", "-c", ps])]),
                 Arm("netstat -ano | findstr", T(f"netstat -ano | findstr :{port}"),
                     [dict(cmd=["cmd", "/c", f"netstat -ano | findstr :{port}"])],
                     note="gives a PID only; a second call (tasklist) is needed for the process name")]
    else:
        arms += [Arm("lsof -i", T(f"lsof -nP -iTCP:{port} -sTCP:LISTEN"), [dict(cmd=["lsof", "-nP", f"-iTCP:{port}", "-sTCP:LISTEN"])])]
    try:
        measure(arms, env, runs, warm)
    finally:
        lst.kill()
    rows = rep.table(f"Who is listening on port {port}?", arms, lambda a: "PID found" if pid in a.out else "no PID")

    # --kill: a fresh listener per run, started untimed
    kr = max(3, min(runs, 8))
    karms = []
    cur = {}

    def mk_setup():
        def f():
            cur["port"] = free_port()
            cur["proc"] = start_listener(cur["port"])
        return f

    def kill_cmd_bykit():
        return [bk, "port", str(cur["port"]), "--kill"]

    if WIN:
        kps = lambda: ["powershell", "-NoProfile", "-c",
                       f"Get-NetTCPConnection -LocalPort {cur['port']} -State Listen | ForEach-Object {{ Stop-Process -Id $_.OwningProcess -Force }}"]
        karms = [("bykit port --kill", T("bykit port 5173 --kill"), kill_cmd_bykit),
                 ("PowerShell Stop-Process", T("powershell -NoProfile -c \"Get-NetTCPConnection -LocalPort 5173 -State Listen | ForEach-Object { Stop-Process -Id $_.OwningProcess -Force }\""), kps)]
    else:
        karms = [("bykit port --kill", T("bykit port 5173 --kill"), kill_cmd_bykit),
                 ("lsof -t | xargs kill", T("lsof -ti tcp:5173 | xargs kill"), lambda: ["sh", "-c", f"lsof -ti tcp:{cur['port']} | xargs kill"])]
    arms = []
    for name, w, mk in karms:
        a = Arm(name, w, [])
        for _ in range(kr):
            mk_setup()()
            t0 = time.perf_counter()
            r = subprocess.run(mk(), env=env, capture_output=True, timeout=TIMEOUT)
            # done = the port is free again (what the agent needs before restarting a server)
            freed = False
            while time.perf_counter() - t0 < 20:
                try:
                    socket.create_connection(("127.0.0.1", cur["port"]), timeout=0.1).close()
                    time.sleep(0.01)
                except OSError:
                    freed = True
                    break
            a.freed = getattr(a, "freed", 0) + freed
            dt = time.perf_counter() - t0
            a.cold = a.cold or dt
            a.times.append(dt)
            a.out = (r.stdout + r.stderr).decode("utf-8", "replace")
            cur["proc"].kill()
        arms.append(a)
    rows += rep.table("Free a port: kill the listener until the port accepts no connection", arms,
                      lambda a: f"freed {a.freed}/{kr}", intro=f"{kr} runs each, a new listener per run (started untimed). The written tokens use a generic port number.")
    return rows


NODE_SERVER = """const http=require('http'),fs=require('fs'),path=require('path');
const root=path.resolve(process.argv[2]||'.');const port=+process.argv[3]||8080;
const types={'.html':'text/html','.js':'text/javascript','.css':'text/css','.json':'application/json','.png':'image/png'};
http.createServer((req,res)=>{let p=path.join(root,decodeURIComponent(req.url.split('?')[0]));
if(!p.startsWith(root)){res.writeHead(403);return res.end()}
if(fs.existsSync(p)&&fs.statSync(p).isDirectory())p=path.join(p,'index.html');
fs.readFile(p,(e,d)=>{if(e){res.writeHead(404);return res.end('not found')}
res.writeHead(200,{'Content-Type':types[path.extname(p)]||'application/octet-stream'});res.end(d)})
}).listen(port,'127.0.0.1',()=>console.log('http://127.0.0.1:'+port+'/'));"""


def make_site(d):
    d.mkdir(parents=True, exist_ok=True)
    (d / "index.html").write_text(newline="", data="""<!doctype html><html><head><meta charset="utf-8"><title>Bench fixture</title>
<style>body{font-family:sans-serif;margin:24px}@media (prefers-color-scheme: dark){body{background:#111;color:#eee}}
.card{border:1px solid #888;padding:16px;border-radius:8px;max-width:520px}</style></head>
<body><h1>Settings</h1><div class="card" id="card"><p>Theme follows the system.</p>
<button id="save">Save</button><p class="toast" hidden>Saved settings</p></div>
<script>document.getElementById('save').onclick=()=>{document.querySelector('.toast').hidden=false};
console.error('widget failed: missing token');</script></body></html>""", encoding="utf-8")


def task_serve(ws, bk, env, rep, runs):
    site = ws / "site"
    make_site(site)
    sr = max(3, min(runs, 10))
    (ws / "server.cjs").write_text(newline="", data=NODE_SERVER, encoding="utf-8")
    defs = [
        ("bykit serve", T("bykit serve site --port 8080"), lambda port: [bk, "serve", str(site), "--port", str(port)]),
        ("python -m http.server", T("python -m http.server 8080 -d site"), lambda port: [PY, "-m", "http.server", str(port), "-d", str(site), "--bind", "127.0.0.1"]),
        ("node inline server", T("node - site 8080 <<'EOF'\n" + NODE_SERVER + "\nEOF"), lambda port: ["node", str(ws / "server.cjs"), str(site), str(port)]),
    ]
    arms = []
    for name, w, mk in defs:
        a = Arm(name, w, [])
        for _ in range(sr):
            port = free_port()
            t0 = time.perf_counter()
            p = subprocess.Popen(mk(port), env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            ok = False
            while time.perf_counter() - t0 < 20:
                try:
                    socket.create_connection(("127.0.0.1", port), timeout=0.02).close()
                except OSError:
                    continue
                try:
                    with urllib.request.urlopen(f"http://127.0.0.1:{port}/", timeout=5) as r:
                        ok = r.status == 200 and b"Bench fixture" in r.read()
                        break
                except Exception:
                    time.sleep(0.005)
            dt = time.perf_counter() - t0
            p.kill()
            out = p.communicate(timeout=10)[0].decode("utf-8", "replace")
            a.cold = a.cold or dt
            a.times.append(dt)
            a.out = "\n".join(out.splitlines()[:3])
            a.ok = ok
        arms.append(a)
    return rep.table("Serve a fixture directory: start → first HTTP 200", arms,
                     lambda a: "200 OK" if getattr(a, "ok", False) else "FAILED",
                     intro=f"{sr} runs each. Output = the first lines the server printed. The written tokens count the server code the agent has to write.")


# ------------------------------------------------------------------ browser: shot, page
PW_SHOT = """from playwright.sync_api import sync_playwright
url = "{url}"
with sync_playwright() as p:
    b = p.chromium.launch(channel="msedge")
    for theme in ("light", "dark"):
        for w in (1280, 800):
            pg = b.new_page(viewport={{"width": w, "height": 900}}, color_scheme=theme)
            pg.goto(url, wait_until="load")
            pg.locator("#card").screenshot(path=f"{out}/card-{{theme}}-{{w}}.png")
            pg.close()
    b.close()
print("saved 4 screenshots")"""

PW_PAGE = """from playwright.sync_api import sync_playwright
url = "{url}"
with sync_playwright() as p:
    b = p.chromium.launch(channel="msedge")
    pg = b.new_page()
    logs = []
    pg.on("console", lambda m: logs.append(f"{{m.type}}: {{m.text}}"))
    pg.on("pageerror", lambda e: logs.append(f"pageerror: {{e}}"))
    pg.goto(url, wait_until="load")
    pg.click("#save")
    print(pg.title())
    print(pg.inner_text("body"))
    print("\\n".join(logs))
    b.close()"""


def task_browser(ws, bk, env, rep, runs):
    site = ws / "site"
    make_site(site)
    port = free_port()
    srv = subprocess.Popen([bk, "serve", str(site), "--port", str(port)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    url = f"http://127.0.0.1:{port}/"
    for _ in range(200):
        try:
            urllib.request.urlopen(url, timeout=0.5).read()
            break
        except Exception:
            time.sleep(0.02)
    br = max(3, min(runs, 5))
    rows = []
    try:
        outd, pwd = ws / "shots-bykit", ws / "shots-pw"
        outd.mkdir(exist_ok=True)
        pwd.mkdir(exist_ok=True)
        pw = PW_SHOT.format(url=url, out=pwd.as_posix())
        pw_written = PW_SHOT.format(url="http://127.0.0.1:5173/", out="temp")
        arms = [
            Arm("bykit shot URL", T("bykit shot http://127.0.0.1:5173/ --out temp/card.png --theme light,dark --size 1280x900,800x900 --selector '#card'"),
                [dict(cmd=[bk, "shot", url, "--out", str(outd / "card.png"), "--theme", "light,dark", "--size", "1280x900,800x900", "--selector", "#card"])]),
            Arm("Python Playwright script", T("python - <<'EOF'\n" + pw_written + "\nEOF"), [dict(cmd=[PY, "-"], stdin=pw)],
                note="same installed Edge (channel=msedge), nothing downloaded"),
        ]
        measure(arms, env, br, 1)
        npng = {arms[0].name: len(list(outd.glob("*.png"))), arms[1].name: len(list(pwd.glob("*.png")))}
        rows += rep.table("Screenshot one element: 2 themes × 2 widths (4 PNGs)", arms,
                          lambda a: f"{npng[a.name]}/4 PNGs",
                          intro=f"{br} timed runs after 1 warmup, both arms drive the same browser.")
        pp = PW_PAGE.format(url=url)
        pp_written = PW_PAGE.format(url="http://127.0.0.1:5173/")
        arms = [
            Arm("bykit page --click --text --console", T("bykit page http://127.0.0.1:5173/ --click '#save' --text --console"),
                [dict(cmd=[bk, "page", url, "--click", "#save", "--text", "--console"])]),
            Arm("Python Playwright script", T("python - <<'EOF'\n" + pp_written + "\nEOF"), [dict(cmd=[PY, "-"], stdin=pp)]),
        ]
        measure(arms, env, br, 1)
        facts = ["Bench fixture", "Settings", "Saved settings", "widget failed: missing token"]
        rows += rep.table("Probe a page: click, read text, collect console errors", arms,
                          lambda a: f"{sum(1 for f in facts if f in a.out) / len(facts):.0%}")
    finally:
        srv.kill()
    return rows


# ------------------------------------------------------------------ floor
def floor(bk, env, rep, runs, warm):
    arms = [Arm("bykit --version", 0, [dict(cmd=[bk, "--version"])]),
            Arm("rg --version", 0, [dict(cmd=[RG, "--version"])]),
            Arm("git --version", 0, [dict(cmd=["git", "--version"])]),
            Arm("python -c pass", 0, [dict(cmd=[PY, "-c", "pass"])]),
            Arm("node -e 0", 0, [dict(cmd=["node", "-e", "0"])]),
            Arm("bash -c :", 0, [dict(cmd=[which("bash"), "-c", ":"])])]
    if WIN:
        arms.append(Arm("powershell -NoProfile -c 0", 0, [dict(cmd=["powershell", "-NoProfile", "-c", "0"])]))
    measure(arms, env, runs, warm)
    rep.p("\n#### Floor: process startup alone\n")
    rep.p("| process | median ms | min ms |")
    rep.p("|---|---:|---:|")
    for a in arms:
        rep.p(f"| {a.name} | {ms(statistics.median(a.times))} | {ms(min(a.times))} |")
    return {a.name: statistics.median(a.times) for a in arms}


# ------------------------------------------------------------------ main
def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--bykit")
    ap.add_argument("--scale", choices=["small", "large", "both"], default="both")
    ap.add_argument("--runs", type=int, default=20)
    ap.add_argument("--warmup", type=int, default=3)
    ap.add_argument("--skip-browser", action="store_true")
    ap.add_argument("--out", help="write the markdown report here")
    ap.add_argument("--json", help="write raw rows here")
    a = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    bk = R.find_bykit(a.bykit)
    os.environ["BYKIT"] = bk
    env = R.make_env()
    rep = Report()
    ver = subprocess.run([bk, "--version"], capture_output=True, text=True).stdout.strip()
    commit = subprocess.run(["git", "-C", str(HERE.parent), "rev-parse", "--short", "HEAD"], capture_output=True, text=True).stdout.strip()
    dirty = subprocess.run(["git", "-C", str(HERE.parent), "status", "--porcelain", "--untracked-files=no"],
                           capture_output=True, text=True).stdout.strip()
    if dirty:
        commit += " + uncommitted changes"
    global RG
    RG = which("rg")
    rgv = subprocess.run([RG, "--version"], capture_output=True, text=True).stdout.split("\n")[0]
    rep.p("# bykit vs the usual tools: speed and tokens\n")
    rep.p(f"- binary: {ver} (commit `{commit}`), {platform.system()} {platform.release()}, {platform.machine()}, "
          f"{os.cpu_count()} logical CPUs, Python {platform.python_version()}")
    rep.p(f"- competitors: {rgv}; {subprocess.run(['git', '--version'], capture_output=True, text=True).stdout.strip()}; "
          f"node {subprocess.run(['node', '--version'], capture_output=True, text=True).stdout.strip()}; "
          f"sqlite3 {(subprocess.run([which('sqlite3'), '--version'], capture_output=True, text=True).stdout.split(' ')[0]) if which('sqlite3') else 'missing'}; "
          f"GNU grep/sed from Git for Windows" if WIN else "")
    missing = [t for t in ("jq", "yq", "fd", "sd", "ast-grep", "hyperfine") if not which(t)]
    if missing:
        rep.p(f"- not installed, so not measured: {', '.join(missing)}")
    rep.p(f"- tokens: {tokens.LABEL} (an approximation for Claude's tokenizer); time: median/min of {a.runs} runs after {a.warmup} warmups, arms interleaved; p90 = 90th percentile of the timed runs")
    rep.p("- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back")
    rep.p("- `vs base` / `× base time` compare with the first bykit arm whose answer is complete (marked base); > 1× means slower than it")
    results = {}
    floor(bk, env, rep, a.runs, a.warmup)
    scales = ["small", "large"] if a.scale == "both" else [a.scale]
    rep.p("\n## Edit\n")
    results["edit"] = task_edit(bk, env, rep, a.runs, a.warmup)
    for s in scales:
        sc = SCALES[s]
        ws = Path(tempfile.mkdtemp(prefix=f"bykit-cmp-{s}-"))
        t0 = time.perf_counter()
        info = gen_workspace(ws, sc)
        rep.p(f"\n## Scale: {s}\n")
        rep.p(f"{sc['files']:,} source files, a {sc['methods']}-method class file, {len(LOCALES)} locales × {sc['keys']:,} keys, "
              f"{sc['rows']:,} + {3 * sc['rows']:,} SQLite rows (generated in {time.perf_counter() - t0:.1f}s).")
        r = results.setdefault(s, {})
        r["find"] = task_find(ws, info, bk, env, rep, a.runs, a.warmup)
        r["outline"] = task_outline(ws, info, bk, env, rep, a.runs, a.warmup, sc)
        r["symbol"] = task_symbol(ws, info, bk, env, rep, a.runs, a.warmup, sc)
        r["json"] = task_json(ws, info, bk, env, rep, a.runs, a.warmup)
        r["missing"] = task_missing(ws, info, bk, env, rep, a.runs, a.warmup)
        r["set_each"] = task_set_each(ws, info, bk, env, rep, a.runs, a.warmup)
        r["sql"] = task_sql(ws, info, bk, env, rep, a.runs, a.warmup, sc)
        big = s == "large"
        r["replace"] = task_replace(ws, info, bk, env, rep, min(a.runs, 8) if big else a.runs, 1 if big else a.warmup,
                                    settle=5.0 if big and WIN else 0.0)
        r["diff"] = task_diff(ws, info, bk, env, rep, a.runs, a.warmup, sc)
        r["run"] = task_run(ws, info, bk, env, rep, a.runs, a.warmup, sc)
        r["run_similar"] = task_run(ws, info, bk, env, rep, a.runs, a.warmup, sc, similar=True)
        if s == scales[-1]:
            rep.p("\n## Processes and browser (scale-independent)\n")
            results["port"] = task_port(ws, bk, env, rep, a.runs, a.warmup)
            results["serve"] = task_serve(ws, bk, env, rep, a.runs)
            if not a.skip_browser:
                results["browser"] = task_browser(ws, bk, env, rep, a.runs)
        shutil.rmtree(ws, ignore_errors=True)
    if a.out:
        Path(a.out).parent.mkdir(parents=True, exist_ok=True)
        Path(a.out).write_text(newline="", data="\n".join(rep.lines) + "\n", encoding="utf-8")
    if a.json:
        Path(a.json).write_text(newline="", data=json.dumps(results, indent=1, default=str), encoding="utf-8")


if __name__ == "__main__":
    main()
