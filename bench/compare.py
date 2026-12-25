#!/usr/bin/env python3
"""bykit vs the usual tools: wall-clock speed AND tokens, side by side.

    python bench/compare.py                         # small + large scale, 20 timed runs
    python bench/compare.py --scale large --runs 30
    python bench/compare.py --skip-browser --out bench/results/compare.md

"The usual tools" = what coding agents reach for instead of bykit: rg, grep, git grep, cat,
sed, jq, sqlite3, git diff, PowerShell/netstat or lsof, curl, `python -` / `node -e` scripts, a
Python Playwright script, and the agent's native Edit tool (simulated, tokens only).

Runs on Windows, Linux and macOS. An arm that cannot run there keeps its row, with the reason
("skipped: ..."); so does a bykit arm whose feature this binary does not have.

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
import difflib
import importlib.util
import json
import os
import random
import re
import shutil
import socket
import sqlite3
import statistics
import subprocess
import sys
import threading
import time
import traceback
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import tokens  # noqa: E402
import contracts
import arms_patch  # noqa: E402
import benchenv as E  # noqa: E402
import run as R  # noqa: E402  (edit-task arms and helpers from the token benchmark)

T = tokens.count
WIN = E.WIN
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
    for app in ("/Applications/Visual Studio Code.app/Contents/Resources/app", "/usr/share/code/resources/app"):
        cands += list(Path(app).glob("node_modules/@vscode/ripgrep/bin/rg"))

    def ver(c):
        out = subprocess.run([str(c), "--version"], capture_output=True, text=True).stdout.split()
        return tuple(int(x) for x in out[1].split("-")[0].split(".")) if len(out) > 1 else (0,)

    return str(max(cands, key=ver)) if cands else None


RG = None


def need(*names):
    """'' when every tool is installed, else why the arm is skipped."""
    missing = [n for n in names if not which(n)]
    return f"{', '.join(missing)} not installed" if missing else ""


def only(ok, where):
    return "" if ok else f"{where} only"


def bash_env(env):
    """rg may come from outside PATH (see which()); a shell pipeline needs its folder there too."""
    if not RG or shutil.which("rg"):
        return env
    return dict(env, PATH=str(Path(RG).parent) + os.pathsep + env.get("PATH", ""))


# ------------------------------------------------------------------ timing core
class Arm:
    """steps: list of dict(cmd=[...] or a callable returning it, stdin=str|None, cwd=Path, env=dict,
    setup=callable|None, after=callable|None). Time = sum of the steps' wall times; setup and
    after run untimed around their step. skip: why the arm cannot run here ('' = it runs).
    before and check run untimed around every whole run, warmups too; check's results go to found,
    so a cell can say whether every run worked, not just the last one."""

    def __init__(self, name, written, steps, note="", skip="", before=None, check=None, validate=None):
        self.name, self.written, self.steps, self.note, self.skip = name, written, steps, note, skip
        self.before, self.check, self.found = before, check, []
        self.validate, self.valid, self.exits = validate, [], []
        self.times, self.cold, self.out, self.rc = [], None, "", 0
        self.cpus, self.peaks = [], []  # per timed run: CPU seconds of the process trees, largest peak bytes


def run_once(arm, env):
    total, outs, rc = 0.0, [], 0
    for s in arm.steps:
        if s.get("setup"):
            with E.untracked():
                s["setup"]()
        try:
            cmd = s["cmd"]() if callable(s["cmd"]) else s["cmd"]
            data = s["stdin"].encode("utf-8") if s.get("stdin") is not None else None
            t0 = time.perf_counter()
            r = E.run_capture(cmd, TIMEOUT, input=data, cwd=s.get("cwd"), env=s.get("env") or env)
            total += time.perf_counter() - t0
        finally:
            if s.get("after"):
                with E.untracked():
                    s["after"]()
        outs.append((r.stdout + r.stderr).decode("utf-8", "replace"))
        if s.get("check"):
            with E.untracked():
                s["check"](arm.name)
        rc = rc or r.returncode
    return total, "\n".join(o.rstrip("\n") for o in outs), rc


def round_order(arms, index, mirrored=False):
    """Rotate the starting tool. In paired tests, also reverse every second round.

    With A, B and Git, a plain rotation runs A before B twice as often as B
    before A. Mirroring balances both orders in every two timed rounds.
    """
    if not arms:
        return []
    start = (index // 2 if mirrored else index) % len(arms)
    order = arms[start:] + arms[:start]
    return order[::-1] if mirrored and index % 2 else order


def measure(arms, env, runs, warmup, once=None, probed=(), *, mirrored=False):
    """Interleaved runs. An arm that cannot start, or hangs, keeps its row with the reason.
    probed: arms E.missing_feature already ran once; every other arm gets one extra warmup for it."""
    once = once or run_once
    if E.REFERENCES:
        return measure_builds(arms, env, runs, max(1, warmup), once)
    arms = [a for a in arms if not a.skip]
    for i in range(-1 if probed else 0, warmup + runs):
        order = round_order(arms, i - warmup if mirrored else i, mirrored)
        for a in order:
            if a.skip or (i < 0 and a in probed):
                continue
            if a.before:
                with E.untracked():
                    a.before()
            E.usage_begin()
            try:
                t, out, rc = once(a, env)
            except subprocess.TimeoutExpired as e:
                a.skip = f"failed: no answer within {e.timeout:.0f} s"
                continue
            except OSError as e:
                a.skip = f"could not start ({e.strerror or e})"
                continue
            finally:
                cpu, peak = E.usage_end()
            if a.cold is None:
                a.cold = t
            if i >= warmup:
                a.times.append(t)
                if cpu is not None:
                    a.cpus.append(cpu)
                    a.peaks.append(peak)
            a.out, a.rc = out, rc
            a.exits.append(rc)
            if a.validate:
                # run_once strips the final LF. A Windows text stream can leave
                # a trailing CR. Keep raw output unchanged for token counting.
                a.valid.append(rc == 0 and a.validate(out.replace("\r\n", "\n").removesuffix("\r")))
            if a.check:
                with E.untracked():
                    a.found.append(a.check())
    return arms


# In a run with several builds: a command this slow stops early, with enough samples for a median.
# BYKIT_BENCH_SECONDS changes the time. BYKIT_BENCH_ROUNDS asks for that many timed rounds of every
# command, whatever the time and the lower counts of the slow tasks: a p90 needs 100.
BUILD_SECONDS, BUILD_ROUNDS = 240, 12


def measure_builds(arms, env, runs, warmup, once):
    """Every Bykit command with the candidate and with each earlier build, one call after the other.
    The order turns around every round. Other tools run once, to fill their rows. An earlier build
    that ends with another exit code has no such command and gets no samples."""
    sides = [None, *E.REFERENCES]
    counted = {}
    seconds = float(os.environ.get("BYKIT_BENCH_SECONDS") or BUILD_SECONDS)
    wanted = int(os.environ.get("BYKIT_BENCH_ROUNDS") or 0)
    runs, least = max(runs, wanted), max(BUILD_ROUNDS, wanted)
    for a in [a for a in arms if not a.skip]:
        a.tokens, a.builds, codes = [], {tag: ([], [], [], []) for tag in E.REFERENCES}, {}
        started = time.monotonic()
        for i in range(-warmup, runs):
            if i >= least and time.monotonic() - started > seconds:
                break
            for tag in sides if (i + warmup) % 2 == 0 else sides[::-1]:  # the first round starts with the candidate
                if tag and tag not in a.builds:
                    continue
                if a.before:
                    with E.untracked():
                        a.before()
                E.take_named()
                E.usage_begin()
                try:
                    with E.build(E.REFERENCES.get(tag)):
                        t, out, rc = once(a, env)
                except (subprocess.TimeoutExpired, OSError) as e:
                    if tag:
                        del a.builds[tag]
                        continue
                    a.skip = f"failed: {type(e).__name__}"
                    break
                finally:
                    cpu, peak = E.usage_end()
                if tag is None:
                    a.cold = t if a.cold is None else a.cold
                    a.out, a.rc = out, rc
                    a.exits.append(rc)
                    if a.validate:
                        a.valid.append(rc == 0 and a.validate(out.replace("\r\n", "\n").removesuffix("\r")))
                    if a.check:
                        with E.untracked():
                            a.found.append(a.check())
                    if not E.take_named():  # another tool
                        a.times, a.builds = [t], {}
                        a.cpus, a.peaks = ([cpu], [peak]) if cpu is not None else ([], [])
                        break
                else:
                    codes[tag] = rc
                if i >= 0:
                    times, cpus, peaks, found = a.builds[tag] if tag else (a.times, a.cpus, a.peaks, a.tokens)
                    times.append(t)
                    if cpu is not None:
                        cpus.append(cpu)
                        peaks.append(peak)
                    if out not in counted:
                        counted[out] = T(out)
                    found.append(counted[out])
            if a.skip:  # the candidate or another tool failed before the earlier builds ran
                break
            for tag in [tag for tag in a.builds if codes[tag] != a.rc]:
                del a.builds[tag]
            if not a.builds:
                break
        if not a.times and not a.skip:  # no earlier build has this command
            a.times = [a.cold]
    return arms


# Tasks that raised. The others are still measured and written, and the harness then exits 1.
FAILED = []


def attempt(rep, name, task, *args, **kw):
    """The rows of one task, or None when it raised: its half-written tables are removed."""
    mark = len(rep.lines)
    try:
        return task(*args, **kw)
    except Exception:
        traceback.print_exc()
        del rep.lines[mark:]
        FAILED.append(name)
        return None


def keep(results, key, rows):
    if rows is not None:
        results[key] = rows


def verify(arms, validate):
    for arm in arms:
        arm.validate = validate


def percent(n, total):
    """Rounded, but 100% only when nothing is missing."""
    return "100%" if n == total else f"{min(99, round(100 * n / total))}%"


def has(fact, text):
    """A fact is a text, a compiled pattern, or a tuple of equally good ones: tools word the same
    total differently, and no arm may lose points for not using bykit's words."""
    if isinstance(fact, tuple):
        return any(has(f, text) for f in fact)
    return bool(fact.search(text)) if isinstance(fact, re.Pattern) else fact in text


def share(facts):
    """Correctness cell: the share of the facts an arm's output holds."""
    return lambda a: percent(sum(has(f, a.out) for f in facts), len(facts))


def word(name):
    """A whole word: `method1` must not count because `method10` is listed."""
    return re.compile(rf"\b{re.escape(name)}\b")


FAILED_3 = ("3 failed", "FAIL (3)")  # the second is how `rtk jest` prints it


def png_checks(folder):
    """before and check for a screenshot arm: no old file may count as a new screenshot."""
    def before():
        for p in folder.glob("*.png"):
            p.unlink()

    return dict(before=before, check=lambda: sum(
        p.read_bytes().startswith(b"\x89PNG\r\n\x1a\n") for p in folder.glob("*.png")))


def mb(x):
    return "—" if x is None else f"{x:,.1f}"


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
    # every arm's git, also the one a wrapper starts, must see the same content whatever the user's setting is
    subprocess.run(["git", "config", "core.autocrlf", "false"], cwd=root, check=True)
    subprocess.run(g + ["add", "-A"], cwd=root, check=True)
    subprocess.run(g + ["commit", "-qm", "init"], cwd=root, check=True)
    return dict(exp_hits=exp_hits, missing=sorted(missing), keys=keys, pkg=pkg)


def norm_path(s):
    s = s.replace("\\", "/")
    return s[2:] if s.startswith("./") else s


def hits_any(output):
    """(path, line) pairs from `path:line:` (rg, grep, git grep) or bykit's grouped output."""
    found, cur = [], None
    for ln in output.splitlines():
        a = ln.split(":", 2)
        if len(a) == 3 and a[1].isdigit():
            found.append((norm_path(a[0]), int(a[1])))
            continue
        if ln and not ln.startswith(" ") and ":" not in ln:
            cur = norm_path(ln.strip())
            continue
        s = ln.strip()
        if cur and ":" in s and s.split(":", 1)[0].isdigit():
            found.append((cur, int(s.split(":", 1)[0])))
    return found


def exact_hits(output, expected):
    hits = hits_any(output)
    return len(hits) == len(expected) and set(hits) == expected


# ------------------------------------------------------------------ reporting
class Report:
    """Markdown lines, printed as they come and free of personal data. The label, if any, is
    repeated above every table, so a copied table keeps it."""

    def __init__(self, label=""):
        self.lines, self.label = [], label

    def p(self, s=""):
        s = E.scrub(s)
        print(s, flush=True)
        self.lines.append(s)

    def title(self, title, intro=""):
        self.p(f"\n#### {title}\n")
        if self.label:
            self.p(f"**{self.label}**\n")
        if intro:
            self.p(intro + "\n")

    def environment(self, env):
        self.p("- environment: " + "; ".join(f"{k}: {v or 'not found'}" for k, v in env.items() if k != "label"))

    def save(self, path):
        E.save(path, "\n".join(self.lines) + "\n")

    def table(self, title, arms, cov_fn=None, intro="", validation=None):
        """Only publish ratios for successful arms with the same checked output."""
        self.title(title, intro)
        self.p("| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |")
        self.p("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        live = [a for a in arms if not a.skip]
        def coverage(a):
            if validation:
                return f"{sum(a.valid)}/{len(a.valid)} runs" if a.valid else "failed: no validation"
            if any(a.exits) and contracts.scope(title, a.name)[2]:
                return "failed: nonzero exit"
            return cov_fn(a) if cov_fn else ""

        covs = {id(a): coverage(a) for a in live}
        def eligible(a):
            return contracts.scope(title, a.name, validation)[2]
        base = next((a for a in arms if a.name.startswith("bykit") and eligible(a)), None)
        if base and (base.skip or not complete(covs[id(base)])):
            base = None
        out_tok = lambda a: T(a.out) if a.out else getattr(a, "out_tok", 0)
        bt = base.written + out_tok(base) if base else 0
        bmed = statistics.median(base.times) if base and base.times else None
        rows = []
        for a in arms:
            if a.skip:
                why = a.skip if a.skip.startswith("failed") else "skipped: " + a.skip
                self.p(f"| {a.name} | — | — | — | — | {why.replace('|', '/')} | — | — | — | — | — | — |")
                rows.append(dict(arm=a.name, skipped=why))
                continue
            o = out_tok(a)
            tot = a.written + o
            med = statistics.median(a.times) if a.times else None
            p90 = sorted(a.times)[max(0, int(round(0.9 * len(a.times))) - 1)] if a.times else None
            cov = covs[id(a)]
            compare = base and eligible(a) and complete(cov)
            vs = "base" if a is base else (f"{tot / bt - 1:+.0%}" if compare and bt else "—")
            xt = "—" if not compare or a is base or not med or not bmed else f"{med / bmed:.1f}×"
            nm = a.name + (" ¹" if a.note else "")
            cpu = statistics.fmean(a.cpus) if a.cpus else None  # mean: Windows counts CPU in 15.6 ms ticks
            peak = statistics.median(a.peaks) / 2**20 if a.peaks else None
            self.p(f"| {nm} | {a.written:,} | {o:,} | {tot:,} | {vs} | {cov} | {ms(med)} | {ms(min(a.times) if a.times else None)} | {ms(p90)} | {xt} | {ms(cpu)} | {mb(peak)} |")
            rows.append(dict(arm=a.name, written=a.written, output=o, total=tot, correct=cov, median=med,
                             min=min(a.times) if a.times else None, p90=p90, base=a is base, cpu=cpu, peak_mb=peak,
                             validation=validation, eligible=eligible(a) and complete(cov), samples=len(a.times),
                             raw=E.raw_samples(a)))
        notes = [f"{a.name}: {a.note}" for a in live if a.note]
        if notes:
            self.p("\n¹ " + " · ".join(notes))
        return rows


def complete(cov):
    """True when a correctness cell says nothing required is missing."""
    cov = str(cov).strip()
    if not cov:
        return False
    if cov in ("100%", "100% (no damage)", "all files identical", "PID found", "200 OK"):
        return True
    m = re.fullmatch(r"(?:freed )?(\d+)/(\d+)(?: files| PNGs| runs)?", cov)
    return bool(m) and m.group(1) == m.group(2) and int(m.group(1)) > 0


# ------------------------------------------------------------------ tasks
def task_find(ws, info, bk, env, rep, runs, warm, runner=measure):
    pat = "useTranslation"
    grep = which("grep")
    arms = [
        Arm("bykit find (page 1)", T(f"bykit find {pat} ."), [dict(cmd=[bk, "find", pat, "."], cwd=ws)]),
        Arm("bykit find --all", T(f"bykit find {pat} . --all"), [dict(cmd=[bk, "find", pat, ".", "--all"], cwd=ws)]),
        Arm("rg -n", T(f"rg -n {pat} ."), [dict(cmd=[RG, "-n", pat, "."], cwd=ws)], skip=need("rg")),
        Arm("git grep -n", T(f"git grep -n {pat}"), [dict(cmd=["git", "grep", "-n", pat], cwd=ws)]),
        Arm("grep -rn (excl. .git)", T(f"grep -rn {pat} . --exclude-dir=.git"),
            [dict(cmd=[grep, "-rn", pat, ".", "--exclude-dir=.git"], cwd=ws)], skip=need("grep"),
            note="grep does not read .gitignore, so it also prints the node_modules hits"),
        Arm("grep -rn (excl. .git, node_modules)", T(f"grep -rn {pat} . --exclude-dir=.git --exclude-dir=node_modules"),
            [dict(cmd=[grep, "-rn", pat, ".", "--exclude-dir=.git", "--exclude-dir=node_modules"], cwd=ws)],
            skip=need("grep"), note="searches what bykit, rg and git grep search"),
    ]
    exp = info["exp_hits"]
    verify(arms, lambda out: exact_hits(out, exp))
    runner(arms, env, runs, warm)
    return rep.table(f"Search a repo: every `{pat}` ({len(exp)} hits in {len({p for p, _ in exp})} files)", arms,
                     validation="hits")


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
        Arm("cat", T(f"cat {f}"), [dict(cmd=[which("cat"), f], cwd=ws)], skip=need("cat")),
        Arm("grep -nE declarations", T(f"grep -nE '{pat}' {f}"), [dict(cmd=[grep, "-nE", pat, f], cwd=ws)], skip=need("grep")),
        Arm("rg -n declarations", T(f"rg -n '{pat}' {f}"), [dict(cmd=[RG, "-n", pat, f], cwd=ws)], skip=need("rg")),
    ]
    measure(arms, env, runs, warm)
    names = [f"method{m}" for m in range(sc["methods"])] + ["Engine"] + [f"helper{k}" for k in range(sc["methods"] // 5)]
    return rep.table(f"Understand a {n_lines:,}-line file (declarations: {len(names)})", arms,
                     share([word(n) for n in names]))


def task_symbol(ws, info, bk, env, rep, runs, warm, sc, runner=measure, compact=False):
    f = "src/engine.ts"
    m = sc["methods"] // 2
    text = (ws / f).read_text().split("\n")
    start = next(i for i, l in enumerate(text, 1) if f"async method{m}(" in l)
    sed = which("sed")
    py = (f"import re\nL=open('{f}',encoding='utf-8').read().split('\\n')\n"
          f"i=next(i for i,l in enumerate(L) if 'method{m}(' in l)\nprint('\\n'.join(L[i:i+30]))")
    arms = [
        Arm("bykit read --symbol", T(f"bykit read {f} --symbol Engine.method{m}"),
            [dict(cmd=[bk, "read", f, "--symbol", f"Engine.method{m}"], cwd=ws)]),
        Arm("sed -n method", T(f"sed -n '/async method{m}(/,/^  }}$/p' {f}"),
            [dict(cmd=[sed, "-n", f"/async method{m}(/,/^  }}$/p", f], cwd=ws)], skip=need("sed")),
        Arm("python script", T("python - <<'EOF'\n" + py + "\nEOF"), [dict(cmd=[PY, "-"], stdin=py, cwd=ws)]),
    ]
    plain_cmd = [bk, "read", f, "--symbol", f"Engine.method{m}", "--no-line-numbers"]
    plain = Arm("bykit read --symbol --no-line-numbers", T(" ".join(["bykit", *plain_cmd[1:]])),
                [dict(cmd=plain_cmd, cwd=ws)], skip=E.missing_feature(plain_cmd, env, ws))
    arms.insert(1, plain)
    body = text[start - 1:start + 29]
    verify(arms, lambda out: contracts.exact_method(out, body))
    plain.validate = lambda out: out == "\n".join(body)
    if compact:
        cmd = [bk, "read", f, "-cs", f"Engine.method{m}"]
        expected = f"{start}:{start + len(body) - 1}\n" + "\n".join(body)
        arms.insert(2, Arm("bykit read -cs", T(" ".join(["bykit", *cmd[1:]])),
                           [dict(cmd=cmd, cwd=ws)], validate=lambda out: out == expected))
    # The feature probe already ran the unnumbered command once.
    runner(arms, env, runs, max(0, warm - 1), probed=[plain])
    return rep.table(f"Read one method (`Engine.method{m}`, {len(body)} lines) of that file", arms, validation="method")


def task_json(ws, info, bk, env, rep, runs, warm, runner=measure):
    py = "import json;print(json.dumps(json.load(open('package.json'))['scripts'],indent=2))"
    js = "console.log(JSON.stringify(require('./package.json').scripts,null,2))"
    arms = [
        Arm("bykit json", T("bykit json package.json scripts"), [dict(cmd=[bk, "json", "package.json", "scripts"], cwd=ws)]),
        Arm("jq", T("jq .scripts package.json"), [dict(cmd=[which("jq"), ".scripts", "package.json"], cwd=ws)], skip=need("jq")),
        Arm("python -c", T(f'python -c "{py}"'), [dict(cmd=[PY, "-c", py], cwd=ws)]),
        Arm("node -e", T(f'node -e "{js}"'), [dict(cmd=["node", "-e", js], cwd=ws)], skip=need("node")),
    ]
    verify(arms, lambda out: contracts.exact_scripts(out, info["pkg"]["scripts"]))
    runner(arms, env, runs, warm)
    return rep.table("Read `scripts` from package.json", arms, validation="scripts")


def task_missing(ws, info, bk, env, rep, runs, warm, runner=measure):
    py = ("import json\nen=json.load(open('locales/en.json',encoding='utf-8'))\n"
          "de=json.load(open('locales/de.json',encoding='utf-8'))\nprint(*[k for k in en if k not in de],sep='\\n')")
    js = ("const en=require('./locales/en.json'),de=require('./locales/de.json');"
          "console.log(Object.keys(en).filter(k=>!(k in de)).join('\\n'))")
    arms = [
        Arm("bykit json --missing-in", T("bykit json locales/en.json --missing-in locales/de.json"),
            [dict(cmd=[bk, "json", "locales/en.json", "--missing-in", "locales/de.json"], cwd=ws)]),
        Arm("python script", T("python - <<'EOF'\n" + py + "\nEOF"), [dict(cmd=[PY, "-"], stdin=py, cwd=ws)]),
        Arm("node -e", T(f'node -e "{js}"'), [dict(cmd=["node", "-e", js], cwd=ws)], skip=need("node")),
    ]
    miss = info["missing"]
    verify(arms, lambda out: sorted(out.splitlines()) == miss)
    runner(arms, env, runs, warm)
    return rep.table(f"Keys missing in de.json ({len(info['keys']):,} keys, {len(miss)} missing)", arms,
                     validation="keys")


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
    arms = [
        Arm("bykit json --set-each", T(f"bykit json locales --set-each '{plan}'"),
            [dict(cmd=[bk, "json", "locales", "--set-each", plan], cwd=ws, setup=reset)]),
        Arm("python script", T("python - <<'EOF'\n" + py + "\nEOF"), [dict(cmd=[PY, "-"], stdin=py, cwd=ws, setup=reset)]),
        Arm("node -e", T(f'node -e "{js}"'), [dict(cmd=["node", "-e", js], cwd=ws, setup=reset)], skip=need("node")),
    ]
    for a in arms:
        a.check = lambda: sum((ws / "locales" / x).read_bytes() == exp[x] for x in vals)
    measure(arms, env, runs, warm)
    reset()
    return rep.table(f"Add one key to {len(vals)} locale files ({len(info['keys']):,} keys each)", arms,
                     lambda a: f"{min(a.found)}/{len(vals)} files")


def task_sql(ws, info, bk, env, rep, runs, warm, sc, runner=measure):
    q = "SELECT id, title, status FROM sessions ORDER BY created_at DESC LIMIT 8"
    s3 = which("sqlite3")
    py = f"import sqlite3\nc=sqlite3.connect('file:app.db?mode=ro',uri=True)\nfor r in c.execute({q!r}): print(r)"
    con = sqlite3.connect(ws / "app.db")
    top = con.execute(q).fetchall()
    con.close()
    arms = [Arm("bykit sql", T(f'bykit sql app.db "{q}"'), [dict(cmd=[bk, "sql", "app.db", q], cwd=ws)])]
    arms.append(Arm("sqlite3 -readonly", T(f'sqlite3 -readonly app.db "{q}"'), [dict(cmd=[s3, "-readonly", "app.db", q], cwd=ws)],
                    skip=need("sqlite3")))
    arms.append(Arm("python script", T("python - <<'EOF'\n" + py + "\nEOF"), [dict(cmd=[PY, "-"], stdin=py, cwd=ws)]))
    verify(arms, lambda out: contracts.session_rows(out, top))
    runner(arms, env, runs, warm)
    rows = rep.table(f"SQLite: latest 8 sessions ({sc['rows']:,} rows)", arms, validation="sessions")

    pyt = ("import sqlite3\nc=sqlite3.connect('file:app.db?mode=ro',uri=True)\n"
           "for (n,) in c.execute(\"select name from sqlite_master where type='table'\").fetchall():\n"
           "    print(n,c.execute(f'select count(*) from {n}').fetchone()[0])")
    cq = "select 'sessions',count(*) from sessions union all select 'messages',count(*) from messages"
    arms = [Arm("bykit sql (no query)", T("bykit sql app.db"), [dict(cmd=[bk, "sql", "app.db"], cwd=ws)])]
    arms.append(Arm("sqlite3 .tables + count (2 calls)", T("sqlite3 app.db .tables") + T(f'sqlite3 -readonly app.db "{cq}"'),
                    [dict(cmd=[s3, "-readonly", "app.db", ".tables"], cwd=ws), dict(cmd=[s3, "-readonly", "app.db", cq], cwd=ws)],
                    skip=need("sqlite3")))
    arms.append(Arm("python script", T("python - <<'EOF'\n" + pyt + "\nEOF"), [dict(cmd=[PY, "-"], stdin=pyt, cwd=ws)]))
    verify(arms, lambda out: contracts.table_counts(out, {"sessions": sc["rows"], "messages": 3 * sc["rows"]}))
    runner(arms, env, runs, warm)
    rows += rep.table("SQLite: tables with row counts", arms, validation="tables")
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
        d = Path(E.temp_dir("bykit-cmp-edit-"))
        sandboxes.append(d)

        def reset(d=d, before=before):
            for rel, data in before.items():
                p = d / rel
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_bytes(data)

        def check(name, d=d, before=before, exp=exp, tid=t["id"]):
            if verdict[name].get(tid, "ok") == "ok":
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
                if k == "node script" else "", skip=need("node") if k == "node script" else "") for k, v in groups.items()]
    measure(arms, env, runs, warm)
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
        E.remove_tree(d)
    return rep.table(f"Edit files: the {n} benchmark edit tasks, run back to back (byte-identical result)", arms, cov,
                     intro="Time is the sum of the 8 processes; resetting the files between runs is not timed.")


# Both Python arms also traverse the large, untouched engine.ts file.
PY_IN_PLACE = """import pathlib
for p in pathlib.Path('src').rglob('*.ts*'):
    old = p.read_bytes()
    new = old.replace(b'useTranslation', b'useT')
    if new != old:
        p.write_bytes(new)"""

# Reference for the generated UTF-8 fixtures. Reserve rollback copies before
# moving anything, then recheck each original just before its ordered move.
PY_ROLLBACK = """import os, pathlib, tempfile
temps, plan, written = set(), [], []
def stage(path, data, sync):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as f:
        name = pathlib.Path(f.name)
        temps.add(name)
        f.write(data)
        if sync:
            f.flush()
            os.fsync(f.fileno())
        return name
try:
    for p in sorted(pathlib.Path('src').rglob('*.ts*')):
        old = p.read_bytes()
        new = old.replace(b'useTranslation', b'useT')
        if new != old:
            plan.append((p, old, new, stage(p, old, False), stage(p, new, True)))
    for p, old, new, backup, temp in plan:
        if p.read_bytes() != old:
            raise RuntimeError(f'{p} changed')
        os.replace(temp, p)
        temps.remove(temp)
        written.append((p, new, backup))
except Exception:
    for p, new, backup in reversed(written):
        temps.remove(backup)
        try:
            if p.read_bytes() != new:
                raise RuntimeError(f'{p} changed')
            os.replace(backup, p)
        except Exception as error:
            print(f'{error}, backup kept at {backup}')
    raise
finally:
    for name in temps:
        name.unlink(missing_ok=True)"""


def task_replace(ws, info, bk, env, rep, runs, warm, settle=0.0, runner=measure, quiet=False, pairs=False):
    src = ws / "src"
    files = sorted(p for p in src.rglob("*.tsx"))
    orig = {p: p.read_bytes() for p in files}
    exp = {p: b.replace(b"useTranslation", b"useT") for p, b in orig.items()}
    changed = sum(1 for p in files if orig[p] != exp[p])
    # The command also traverses engine.ts. Check unmodified neighbors and stray files.
    untouched = {p: p.read_bytes() for p in src.rglob("*") if p.is_file() and p not in orig}
    orig.update(untouched)
    exp.update(untouched)

    def current_files():
        return {Path(folder) / name for folder, _, names in os.walk(src) for name in names}

    def reset():
        present = current_files()
        for p in present - orig.keys():
            p.unlink()
        for p, b in orig.items():
            if p not in present or p.read_bytes() != b:
                p.write_bytes(b)
        time.sleep(settle)  # untimed: on Windows the AV scan of the restored files would land in the next run

    py = ("import pathlib\nfor p in pathlib.Path('src').rglob('*.tsx'):\n"
          "    s=p.read_text(encoding='utf-8')\n    if 'useTranslation' in s:\n"
          "        p.write_text(s.replace('useTranslation','useT'),encoding='utf-8',newline='')")
    bash, sed = which("bash"), which("sed")
    inplace = "-i" if WIN or (sed and "GNU" in (E.version([sed, "--version"]) or "")) else "-i ''"  # BSD sed (macOS)
    pipe = f"grep -rl useTranslation src | xargs sed {inplace} 's/useTranslation/useT/g'"
    pipe_rg = f"rg -l useTranslation src | xargs sed {inplace} 's/useTranslation/useT/g'"
    # `//` is how Git Bash passes a lone `/` to a Windows program
    pipe_rg_sep = f"rg -l --path-separator // useTranslation src | xargs sed {inplace} 's/useTranslation/useT/g'"
    arms = [
        Arm("bykit replace --apply", T("bykit replace useTranslation useT src --apply"),
            [dict(cmd=[bk, "replace", "useTranslation", "useT", "src", "--apply"], cwd=ws, setup=reset)]),
        Arm("python script", T("python - <<'EOF'\n" + py + "\nEOF"), [dict(cmd=[PY, "-"], stdin=py, cwd=ws, setup=reset)]),
        Arm("grep -rl | xargs sed -i", T(pipe), [dict(cmd=[bash, "-c", pipe], cwd=ws, setup=reset)], skip=need("bash", "grep", "sed", "xargs"),
            note="a bash pipeline: includes bash startup (see the floor table); sed prints nothing, so the agent sees no count"),
        Arm("rg -l | xargs sed -i", T(pipe_rg), [dict(cmd=[bash, "-c", pipe_rg], cwd=ws, setup=reset, env=bash_env(env))],
            skip=need("bash", "rg", "sed", "xargs"),
            note="on Windows rg prints `src\…` paths and xargs strips the backslashes, so sed gets paths that do not exist" if WIN else ""),
        Arm("rg -l --path-separator // | xargs sed -i", T(pipe_rg_sep),
            [dict(cmd=[bash, "-c", pipe_rg_sep], cwd=ws, setup=reset, env=bash_env(env))],
            skip=only(WIN, "Windows") or need("bash", "rg", "sed", "xargs"), note="the working form of the arm above in Git Bash"),
    ]
    if pairs:
        normal = arms[0]
        direct = [*normal.steps[0]["cmd"], "--bench-in-place"]
        arms = [
            normal,
            Arm("python script (batch rollback)", T("python - <<'EOF'\n" + PY_ROLLBACK + "\nEOF"),
                [dict(cmd=[PY, "-"], stdin=PY_ROLLBACK, cwd=ws, setup=reset)]),
            Arm("bykit replace --apply --bench-in-place", T(" ".join(["bykit", *direct[1:]])),
                [dict(cmd=direct, cwd=ws, setup=reset, env=dict(env, BYKIT_BENCH_REPLACE_ROOT=str(ws.resolve())))]),
            Arm("python script (in place)", T("python - <<'EOF'\n" + PY_IN_PLACE + "\nEOF"),
                [dict(cmd=[PY, "-"], stdin=PY_IN_PLACE, cwd=ws, setup=reset)]),
        ]
    elif quiet:
        args = [*arms[0].steps[0]["cmd"], "--quiet"]
        arms.insert(1, Arm("bykit replace --apply --quiet", T(" ".join(["bykit", *args[1:]])),
                           [dict(cmd=args, cwd=ws, setup=reset)]))
        # Keep the original in-place script. This separate reference isolates
        # per-file staging and flushing, without promising multi-file rollback.
        synced = """import os, pathlib, tempfile
for p in pathlib.Path('src').rglob('*.tsx'):
    s = p.read_bytes()
    if b'useTranslation' in s:
        with tempfile.NamedTemporaryFile(dir=p.parent, delete=False) as f:
            f.write(s.replace(b'useTranslation', b'useT'))
            f.flush()
            os.fsync(f.fileno())
        os.replace(f.name, p)"""
        arms.insert(3, Arm("python script (temp + fsync)", T("python - <<'EOF'\n" + synced + "\nEOF"),
                           [dict(cmd=[PY, "-"], stdin=synced, cwd=ws, setup=reset)]))

    def check_tree():
        return current_files() == exp.keys() and all(p.read_bytes() == b for p, b in exp.items())

    for a in arms:
        a.check = check_tree
    try:
        if pairs:
            runner(arms, env, runs, warm, mirrored=True)
        else:
            runner(arms, env, runs, warm)
    finally:
        reset()

    def checked(a):
        return "all files identical" if len(a.found) == runs + warm and all(a.found) else "MISMATCH (unexpected file bytes)"

    title = f"Rename `useTranslation` → `useT` across {len(files):,} files ({changed} change)"
    intro = (f"Only changed files are restored between runs, then {settle:.0f} s settle (untimed) so the "
             "antivirus scan of the restore is not timed." if settle else "")
    if not pairs:
        return rep.table(title, arms, checked, intro=intro)

    result = {}
    for key, label, group in [("rollback", "staged writes with batch rollback", arms[:2]),
                              ("in_place", "direct writes without rollback or sync (benchmark only)", arms[2:])]:
        rows = rep.table(f"{title} · {label}", group, checked, intro=intro)
        for arm, row in zip(group, rows):
            if not row.get("eligible") or len(arm.times) != runs:
                raise RuntimeError(f"{arm.name} failed the replacement check")
            row["timesMs"] = [round(t * 1000, 3) for t in arm.times]
        result[key] = rows
    return result


def change_files(ws, sc):
    """Modify sc["changed"] tracked files (60 at large scale); returns their original bytes."""
    files = sorted((ws / "src").rglob("*.tsx"))[: sc["changed"]]
    orig = {p: p.read_bytes() for p in files}
    for i, p in enumerate(files):
        p.write_bytes(orig[p].replace(b"compute1(", b"computeNext(") + (f"// touched {i}\n".encode()))
    return orig


def diff_cases(ws, orig, bk, rtk=None, tokf=None):
    # Only tracked text files change in this fixture. Each replacement removes one
    # line and adds one, and change_files appends one unique line per path.
    counts = [(p.relative_to(ws).as_posix(), b.count(b"compute1(") + 1, b.count(b"compute1("))
              for p, b in orig.items()]
    paths = sorted(path for path, _, _ in counts)
    path = paths[0]
    patch = subprocess.check_output(["git", "diff", "--", path], cwd=ws).decode().rstrip("\n")

    def commands(flags, bykit_args=None):
        variants = []
        if bykit_args:
            variants.append(("bykit", bk, bykit_args))
        variants.append(("git", "git", ["diff", *flags]))
        if rtk:
            variants.append(("rtk", rtk, ["git", "diff", *flags]))
        if tokf:
            variants.append(("tokf", tokf, ["run", "git", "diff", *flags]))
        for label, exe, args in variants:
            shown = " ".join([label, *args])
            yield Arm(shown, T(shown), [dict(cmd=[exe, *args], cwd=ws)])

    yield (f"Changed paths ({len(paths)} files)", "paths", list(commands(["--name-only"])),
           lambda text: contracts.changed_paths(text, paths))
    yield (f"Change counts ({len(paths)} files)", "counts", list(commands(["--numstat"], ["diff", "--all"])),
           lambda text: contracts.change_counts(text, counts))
    yield ("Unified patch (one changed file)", "patch",
           list(commands(["--", path], ["diff", "--file", path, "--all"])),
           lambda text: re.sub(r"^~[\d,]+ chars\n", "", text) == patch)


def verify_diff(ws, bk, arms, check, validate, names):
    verify(arms, validate)
    if names and check == "patch" and arms[0].name.startswith("bykit diff --file "):
        # A normal page must contain the entire patch. A page footer fails validation.
        path = arms[0].steps[0]["cmd"][3]
        label = f"bykit diff -f {path}"
        arms.insert(1, Arm(label, T(label), [dict(cmd=[bk, "diff", "-f", path], cwd=ws)],
                           validate=lambda text: text.startswith("diff --git ") and validate(text)))
    if names and check == "paths":
        # Keep flat Git-compatible output as the baseline, even when the tree wins.
        for slot, flag in enumerate(("--name-only", "--tree")):
            args = ["diff", flag, "--all"]
            label = " ".join(["bykit", *args])
            arms.insert(slot, Arm(label, T(label), [dict(cmd=[bk, *args], cwd=ws)],
                                  validate=lambda text: validate(re.sub(r"^~[\d,]+ chars\n", "", text))))


def task_diff(ws, info, bk, env, rep, runs, warm, sc, rtk=None, runner=measure, names=False):
    orig = change_files(ws, sc)
    rows = []
    try:
        for title, check, arms, validate in diff_cases(ws, orig, bk, rtk):
            verify_diff(ws, bk, arms, check, validate, names)
            runner(arms, env, runs, warm)
            rows += rep.table(title, arms, validation=check)
    finally:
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
            note="bash pipeline (includes bash startup)", skip=need("bash", "tail")),
        Arm("| grep -E 'FAIL|Error'", T("python fake_test.py 2>&1 | grep -E 'FAIL|Error'"),
            [dict(cmd=[bash, "-c", f"'{Path(PY).as_posix()}' fake_test.py 2>&1 | grep -E 'FAIL|Error'"], cwd=ws)],
            note="the agent must already know what to grep for, and loses the summary line", skip=need("bash", "grep")),
    ]
    measure(arms, env, runs, warm)
    facts = [f"case_{i}.test.ts" for i in fails] + [m.strip() for m in msgs.values()] + [FAILED_3]
    kind = "3 failures with the same message" if similar else "3 different failures"
    return rep.table(f"Run a failing test suite ({n:,} output lines, {kind})", arms, share(facts))


# ------------------------------------------------------------------ YAML and TOML edits
YAML_FILE = """\
# Deployment settings, reviewed by hand: keep the order.
version: "3.10"  # quoted: a bare 3.10 is the number 3.1

defaults: &defaults
  retries: 3
  timeout: 30s  # per request

server:
  # Public listener.
  host: 0.0.0.0
  port: 8080  # also set in the load balancer
  tags: [web, 'blue', "eu-1"]
  limits: {cpu: 500m, memory: 256Mi}

metrics:
  <<: *defaults
  port: 9090  # scraped every 15 s
  enabled: true

notes: |
  Restart after a change.
  Ask the on-call engineer first.

features:
  - name: search
    owners: [ana, li]
  # Off until the index is rebuilt.
  - name: export
    owners: []
"""

TOML_FILE = """\
# Build and deploy settings.
title = "demo"  # shown in the header

[server]
# Public listener.
host = "0.0.0.0"
port = 8080  # also set in the load balancer
tags = ["web", 'blue']
limits = { cpu = 2, memory = "256Mi" }

[metrics]
port    = 9090  # scraped every 15 s
since   = 2026-01-15T08:00:00Z
targets = [
  "eu-1",  # primary
  "us-1",
]

[[feature]]
name = "search"

# Off until the index is rebuilt.
[[feature]]
name = 'export'
mask = 0xff
"""


def load_config(kind, data):
    """Parsed data, or None when this Python has no parser for it."""
    text = data.decode("utf-8")
    if kind == "yaml":
        if not importlib.util.find_spec("yaml"):
            return None
        import yaml
        return yaml.safe_load(text)
    if not importlib.util.find_spec("tomllib"):
        return None
    import tomllib
    return tomllib.loads(text)


def config_damage(kind, expected, got):
    """Correctness cell for an edited config file: the wanted file is the original with only the
    value changed. The parsed data must match it; lost comments and reformatted lines are damage."""
    if got == expected:
        return "100% (no damage)"
    comments = lambda t: [m.group(1) for m in re.finditer(r"(?m)(?:^|\s)(# .*)$", t)]

    def code(t):  # lines without their comments; comment-only lines are counted as comments, not here
        rows = [(ln, re.sub(r"(?:^|\s+)# .*$", "", ln)) for ln in t.splitlines()]
        return [body for ln, body in rows if body or not ln.strip()]

    want, have = expected.decode("utf-8"), got.decode("utf-8", "replace")
    try:
        parsed = load_config(kind, got)
        value = ("values not checked (no parser in this Python)" if parsed is None else
                 "values ok" if parsed == load_config(kind, expected) else "WRONG VALUES")
    except Exception as e:  # any parser error: the edit broke the file
        value = f"BROKEN FILE ({type(e).__name__})"
    want_c, have_c = comments(want), comments(have)
    lost = sum(1 for c in set(want_c) for _ in range(max(0, want_c.count(c) - have_c.count(c))))
    a, b = code(want), code(have)
    kept = sum(m.size for m in difflib.SequenceMatcher(None, a, b, autojunk=False).get_matching_blocks())
    out = f"{value}; damage: {lost}/{len(want_c)} comments lost, {len(a) - kept}/{len(a)} other lines changed"
    if got.count(b"\r\n") != expected.count(b"\r\n"):
        out += ", line endings changed"
    return out


def task_config(bk, env, rep, runs, warm):
    d = Path(E.temp_dir("bykit-cmp-config-"))
    rows = []
    has_py = lambda mod, pkg: "" if importlib.util.find_spec(mod) else f"Python package {pkg} not installed"
    py = lambda body: "python - <<'EOF'\n" + body + "\nEOF"
    load_dump = ("import yaml\nd=yaml.safe_load(open('config.yaml',encoding='utf-8'))\nd['server']['port']=8443\n"
                 "yaml.safe_dump(d,open('config.yaml','w',encoding='utf-8'),sort_keys=False)")
    toml_dump = ("import tomllib,tomli_w\nd=tomllib.load(open('config.toml','rb'))\nd['server']['port']=8443\n"
                 "tomli_w.dump(d,open('config.toml','wb'))")
    toml_kit = ("import tomlkit\np='config.toml'\nd=tomlkit.parse(open(p,encoding='utf-8',newline='').read())\n"
                "d['server']['port']=8443\nopen(p,'w',encoding='utf-8',newline='').write(tomlkit.dumps(d))")
    regex = lambda f, head, key: (
        f"import re\np='{f}'\ns=open(p,encoding='utf-8',newline='').read()\n"
        f"s,n=re.subn(r'(?s)(\\n{head}\\n.*?\\n{key})\\d+',r'\\g<1>8443',s,count=1)\nassert n\n"
        "open(p,'w',encoding='utf-8',newline='').write(s)")
    for kind, name, text, old, new, rivals in (
            ("yaml", "config.yaml", YAML_FILE, "  port: 8080 ", "  port: 8443 ",
             [("python PyYAML script", load_dump, has_py("yaml", "PyYAML")),
              ("python regex script", regex("config.yaml", "server:", "  port: "), "")]),
            ("toml", "config.toml", TOML_FILE, "port = 8080 ", "port = 8443 ",
             [("python tomllib + tomli_w script", toml_dump, has_py("tomllib", "tomllib (Python 3.11+)") or has_py("tomli_w", "tomli-w")),
              ("python tomlkit script", toml_kit, has_py("tomlkit", "tomlkit")),
              ("python regex script", regex("config.toml", r"\[server\]", "port = "), "")])):
        path, before = d / name, text.encode()
        expected = text.replace(old, new).encode()
        assert text.count(old) == 1

        def reset(path=path, before=before):
            path.write_bytes(before)

        reset()
        cmd = [bk, "json", name, "--set", "server.port=8443"]
        arms = [Arm("bykit json --set", T(f"bykit json {name} --set server.port=8443"), [dict(cmd=cmd, cwd=d, setup=reset)],
                    skip=E.missing_feature(cmd, env, d))]
        arms += [Arm(n, T(py(body)), [dict(cmd=[PY, "-"], stdin=body, cwd=d, setup=reset)], skip=skip)
                 for n, body, skip in rivals]
        for a in arms:
            a.check = lambda: config_damage(kind, expected, path.read_bytes())
        measure(arms, env, runs, warm, probed=arms[:1])
        rows += rep.table(f"Change one nested value in a {kind.upper()} file (`server.port`; another `port` follows)", arms,
                          lambda a: next((cell for cell in a.found if not complete(cell)), a.found[0]),
                          intro="Correct = the original file with only that value changed. The load-and-dump script is what "
                                "agents usually write; the regex script keeps the text but only knows this file's layout.")
    E.remove_tree(d)
    return rows


# ------------------------------------------------------------------ processes: port, serve, wait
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
    if not WIN:  # a killed child must not stay a zombie: a process that waits for its exit would hang
        threading.Thread(target=p.wait, daemon=True).start()
    for _ in range(200):
        try:
            socket.create_connection(("127.0.0.1", port), timeout=0.2).close()
            return p
        except OSError:
            time.sleep(0.02)
    stop(p)
    raise RuntimeError("listener did not start")


def stop(p):
    p.kill()
    p.wait()


def task_port(ws, bk, env, rep, runs, warm):
    port = free_port()
    lst = start_listener(port)
    pid = str(lst.pid)
    ps = (f"Get-NetTCPConnection -LocalPort {port} -State Listen | ForEach-Object "
          "{ Get-Process -Id $_.OwningProcess | Select-Object Id,ProcessName,Path }")
    no_lsof = only(not WIN, "Linux/macOS") or need("lsof")
    arms = [Arm("bykit port", T(f"bykit port {port}"), [dict(cmd=[bk, "port", str(port)])]),
            Arm("PowerShell Get-NetTCPConnection", T(f'powershell -NoProfile -c "{ps}"'),
                [dict(cmd=["powershell", "-NoProfile", "-c", ps])], skip=only(WIN, "Windows")),
            Arm("netstat -ano | findstr", T(f"netstat -ano | findstr :{port}"),
                [dict(cmd=["cmd", "/c", f"netstat -ano | findstr :{port}"])], skip=only(WIN, "Windows"),
                note="gives a PID only; a second call (tasklist) is needed for the process name"),
            Arm("lsof -i", T(f"lsof -nP -iTCP:{port} -sTCP:LISTEN"),
                [dict(cmd=["lsof", "-nP", f"-iTCP:{port}", "-sTCP:LISTEN"])], skip=no_lsof)]
    try:
        measure(arms, env, runs, warm)
    finally:
        stop(lst)
    rows = rep.table(f"Who is listening on port {port}?", arms, lambda a: "PID found" if pid in a.out else "no PID")

    # --kill: a fresh listener per run, started untimed
    kr = max(3, min(runs, 25 if E.REFERENCES else 8))
    kill_bykit = lambda p: [bk, "port", str(p), "--kill"]
    kill_ps = lambda p: ["powershell", "-NoProfile", "-c",
                         f"Get-NetTCPConnection -LocalPort {p} -State Listen | ForEach-Object {{ Stop-Process -Id $_.OwningProcess -Force }}"]
    # -sTCP:LISTEN: without it lsof also lists clients of the port, this script included
    kill_lsof = lambda p: ["sh", "-c", f"lsof -ti tcp:{p} -sTCP:LISTEN | xargs kill"]
    arms = []
    for name, w, make, skip in (
            ("bykit port --kill", T("bykit port 5173 --kill"), kill_bykit, ""),
            ("PowerShell Stop-Process", T(f'powershell -NoProfile -c "{kill_ps(5173)[-1]}"'), kill_ps, only(WIN, "Windows")),
            ("lsof -t | xargs kill", T(kill_lsof(5173)[-1]), kill_lsof, no_lsof)):
        arms.append(Arm(name, w, [], skip=skip))
        arms[-1].make = make

    def kill_once(a, e):
        port = free_port()
        listener = start_listener(port)
        freed = False
        try:
            t0 = time.perf_counter()
            r = E.run_capture(a.make(port), TIMEOUT, env=e)
            # done = the port is free again (what the agent needs before restarting a server)
            while time.perf_counter() - t0 < 20:
                try:
                    socket.create_connection(("127.0.0.1", port), timeout=0.1).close()
                    time.sleep(0.01)
                except OSError:
                    freed = True
                    break
            dt = time.perf_counter() - t0
        finally:
            stop(listener)
        a.found.append(freed)
        return dt, (r.stdout + r.stderr).decode("utf-8", "replace"), r.returncode

    measure(arms, env, kr, 1, kill_once)
    rows += rep.table("Free a port: kill the listener until the port accepts no connection", arms,
                      lambda a: f"freed {sum(a.found)}/{len(a.found)}",
                      intro=f"{kr} timed runs after 1 warmup, arms interleaved, a new listener per run (started untimed). "
                            "The written tokens use a generic port number.")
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
    sr = max(3, min(runs, 25 if E.REFERENCES else 10))
    (ws / "server.cjs").write_text(newline="", data=NODE_SERVER, encoding="utf-8")
    defs = [
        ("bykit serve", T("bykit serve site --port 8080"), lambda port: [bk, "serve", str(site), "--port", str(port)], ""),
        ("python -m http.server", T("python -m http.server 8080 -d site"), lambda port: [PY, "-m", "http.server", str(port), "-d", str(site), "--bind", "127.0.0.1"], ""),
        ("node inline server", T("node - site 8080 <<'EOF'\n" + NODE_SERVER + "\nEOF"), lambda port: ["node", str(ws / "server.cjs"), str(site), str(port)], need("node")),
    ]
    arms = []
    for name, w, make, skip in defs:
        arms.append(Arm(name, w, [], skip=skip))
        arms[-1].make = make

    def serve_once(a, e):
        port, ok = free_port(), False
        t0 = time.perf_counter()
        p = E.popen(a.make(port), env=e, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        try:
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
        finally:
            p.kill()
            out = p.communicate(timeout=10)[0].decode("utf-8", "replace")
            E.add_usage(*E.usage_of(p))
        a.found.append(ok)
        return dt, "\n".join(out.splitlines()[:3]), 0  # it was stopped, so its exit code says nothing

    measure(arms, env, sr, 1, serve_once)
    return rep.table("Serve a fixture directory: start → first HTTP 200", arms,
                     lambda a: "200 OK" if all(a.found) else f"FAILED in {a.found.count(False)} of {len(a.found)} runs",
                     intro=f"{sr} timed runs after 1 warmup, arms interleaved. Output = the first lines the server printed. "
                           "The written tokens count the server code the agent has to write.")


def task_wait(bk, env, rep, runs):
    """A server that starts answering 0.7 s after it was launched; one wait command per run."""
    delay, wr = 0.7, max(3, min(runs, 25 if E.REFERENCES else 10))
    code = (f"import sys,time,socketserver,http.server as h\ntime.sleep({delay})\n"
            "class H(h.BaseHTTPRequestHandler):\n    def do_GET(s):\n"
            "        s.send_response(200);s.send_header('Content-Length','2');s.end_headers();s.wfile.write(b'ok')\n"
            "    def log_message(s,*a): pass\n"  # plain TCPServer: HTTPServer looks up the host name, slow on macOS
            "socketserver.ThreadingTCPServer(('127.0.0.1',int(sys.argv[1])),H).serve_forever()")
    cur = {}
    url = lambda: f"http://127.0.0.1:{cur['port']}/"

    def start():
        cur["port"] = free_port()
        cur["proc"] = subprocess.Popen([PY, "-c", code, str(cur["port"])], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    # each rival as an agent usually writes it, and polling as often as bykit does (0.1 s)
    py = lambda u, pause: ("import time,urllib.request\nwhile True:\n    try:\n        urllib.request.urlopen('" + u
                           + f"',timeout=1);break\n    except OSError:\n        time.sleep({pause})")
    loop = lambda u, pause: f"until curl -sf -o /dev/null {u}; do sleep {pause}; done"
    gurl = "http://127.0.0.1:5173/"
    defs = [("bykit wait URL", T(f"bykit wait {gurl}"), lambda: [bk, "wait", url()],
             E.missing_feature([bk, "wait", "--help"], env), "")]
    for pause in (0.5, 0.1):
        defs.append((f"curl loop ({pause} s)", T(loop(gurl, pause)),
                     lambda pause=pause: [which("bash"), "-c", loop(url(), pause)], need("bash", "curl"),
                     "no time limit: it never ends if the server does not start"))
    for pause in (0.2, 0.1):
        defs.append((f"python polling script ({pause} s)", T("python - <<'EOF'\n" + py(gurl, pause) + "\nEOF"),
                     lambda pause=pause: [PY, "-c", py(url(), pause)], "", "no time limit either"))
    arms = []
    for name, w, cmd, skip, note in defs:
        arm = Arm(name, w, [], note=note, skip=skip)
        arm.ready = []

        def after(arm=arm):
            try:
                with urllib.request.urlopen(url(), timeout=2) as r:
                    arm.ready.append(r.status == 200)
            except OSError:
                arm.ready.append(False)
            finally:
                stop(cur["proc"])

        arm.steps = [dict(cmd=cmd, setup=start, after=after)]
        arms.append(arm)
    measure(arms, env, wr, 1, probed=arms[:1])
    return rep.table("Wait until a server answers", arms,
                     lambda a: "200 OK" if a.ready and all(a.ready) and a.rc == 0 else "returned too early",
                     intro=f"{wr} runs after 1 warmup. Each run launches (untimed) a server that answers about {delay} s later, so "
                           "the times include that delay; differences come from startup and polling interval.")


# ------------------------------------------------------------------ browser: shot, page
PW_SHOT = """from playwright.sync_api import sync_playwright
url = "{url}"
with sync_playwright() as p:
    b = p.chromium.launch({launch})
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
    b = p.chromium.launch({launch})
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


def start_site(bk, site, env):
    """`bykit serve` on a free port, once it answers: (process, URL)."""
    port = free_port()
    srv = subprocess.Popen([bk, "serve", str(site), "--port", str(port)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    url = f"http://127.0.0.1:{port}/"
    try:
        for _ in range(200):
            try:
                urllib.request.urlopen(url, timeout=0.5).read()
                break
            except Exception:
                time.sleep(0.02)
    except BaseException:
        stop(srv)
        raise
    return srv, url


def playwright_browser(chosen):
    """(launch arguments, why the arm is skipped, note). Windows without --browser keeps the
    installed Edge of the published rows; otherwise Playwright gets the browser bykit uses."""
    skip = "" if importlib.util.find_spec("playwright") else "Python package playwright not installed"
    if WIN and not chosen:
        return 'channel="msedge"', skip, "drives the installed Edge (channel=msedge), nothing downloaded"
    if not chosen:
        return "", "no Chromium-family browser found", ""
    return (f"executable_path={json.dumps(Path(chosen).as_posix())}", skip,
            "same browser binary as bykit, nothing downloaded; written tokens count a bare launch()")


def task_browser(ws, bk, env, rep, runs, chosen=None):
    """`chosen`: the browser both arms drive (None = Windows defaults, see playwright_browser)."""
    launch, pw_skip, pw_note = playwright_browser(chosen)
    no_browser = "" if E.find_browser() or chosen else "no Chromium-family browser found"
    if chosen:
        env = dict(env, BYKIT_BROWSER=chosen)
    shown = launch if "channel" in launch else ""
    which_browser = ("both arms drive the same browser" if chosen else
                     "without --browser, bykit and Playwright each pick a browser (see the environment line)")
    site = ws / "site"
    make_site(site)
    br = max(3, min(runs, 25 if E.REFERENCES else 5))
    rows = []
    srv, url = start_site(bk, site, env)
    try:
        outd, pwd = ws / "shots-bykit", ws / "shots-pw"
        outd.mkdir(exist_ok=True)
        pwd.mkdir(exist_ok=True)
        pw = PW_SHOT.format(url=url, out=pwd.as_posix(), launch=launch)
        pw_written = PW_SHOT.format(url="http://127.0.0.1:5173/", out="temp", launch=shown)
        arms = [
            Arm("bykit shot URL", T("bykit shot http://127.0.0.1:5173/ --out temp/card.png --theme light,dark --size 1280x900,800x900 --selector '#card'"),
                [dict(cmd=[bk, "shot", url, "--out", str(outd / "card.png"), "--theme", "light,dark", "--size", "1280x900,800x900", "--selector", "#card"])],
                skip=no_browser, **png_checks(outd)),
            Arm("Python Playwright script", T("python - <<'EOF'\n" + pw_written + "\nEOF"), [dict(cmd=[PY, "-"], stdin=pw)],
                skip=pw_skip, note=pw_note, **png_checks(pwd)),
        ]
        measure(arms, env, br, 1)
        rows += rep.table("Screenshot one element: 2 themes × 2 widths (4 PNGs)", arms,
                          lambda a: f"{min(a.found)}/4 PNGs",
                          intro=f"{br} timed runs after 1 warmup; {which_browser}. Old PNGs are deleted before every "
                                "run; correct = the worst run.")
        pp = PW_PAGE.format(url=url, launch=launch)
        pp_written = PW_PAGE.format(url="http://127.0.0.1:5173/", launch=shown)
        arms = [
            Arm("bykit page --click --text --console", T("bykit page http://127.0.0.1:5173/ --click '#save' --text --console"),
                [dict(cmd=[bk, "page", url, "--click", "#save", "--text", "--console"])], skip=no_browser),
            Arm("Python Playwright script", T("python - <<'EOF'\n" + pp_written + "\nEOF"), [dict(cmd=[PY, "-"], stdin=pp)],
                skip=pw_skip, note=pw_note),
        ]
        measure(arms, env, br, 1)
        facts = ["Bench fixture", "Settings", "Saved settings", "widget failed: missing token"]
        rows += rep.table("Probe a page: click, read text, collect console errors", arms, share(facts))
    finally:
        stop(srv)
    return rows


# ------------------------------------------------------------------ floor
def floor(bk, env, rep, runs, warm):
    arms = [Arm("bykit --version", 0, [dict(cmd=[bk, "--version"])]),
            Arm("rg --version", 0, [dict(cmd=[RG, "--version"])], skip=need("rg")),
            Arm("git --version", 0, [dict(cmd=["git", "--version"])]),
            Arm("python -c pass", 0, [dict(cmd=[PY, "-c", "pass"])]),
            Arm("node -e 0", 0, [dict(cmd=["node", "-e", "0"])], skip=need("node")),
            Arm("bash -c :", 0, [dict(cmd=[which("bash"), "-c", ":"])], skip=need("bash")),
            Arm("powershell -NoProfile -c 0", 0, [dict(cmd=["powershell", "-NoProfile", "-c", "0"])], skip=only(WIN, "Windows"))]
    measure(arms, env, runs, warm)
    rep.title("Floor: process startup alone")
    rep.p("| process | median ms | min ms |")
    rep.p("|---|---:|---:|")
    for a in arms:
        rep.p(f"| {a.name} | skipped: {a.skip} | — |" if a.skip else
              f"| {a.name} | {ms(statistics.median(a.times))} | {ms(min(a.times))} |")
    # Only for paired_run.py: the report table above has no room for every run.
    return {a.name: raw for a in arms if not a.skip and (raw := E.raw_samples(a))}


# ------------------------------------------------------------------ main
def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--bykit")
    ap.add_argument("--scale", choices=["small", "large", "both"], default="both")
    ap.add_argument("--runs", type=int, default=20)
    ap.add_argument("--warmup", type=int, default=3)
    ap.add_argument("--new-modes", action="store_true", help="Include read -cs, diff --name-only, diff --tree and replace --quiet")
    ap.add_argument("--skip-browser", action="store_true")
    ap.add_argument("--browser", help="Chromium-family browser for both browser arms (default: Edge for Playwright and "
                                      "bykit's own choice on Windows, the first one found elsewhere)")
    ap.add_argument("--label", default="", help="text shown above every table")
    ap.add_argument("--out", help="write the markdown report here")
    ap.add_argument("--json", help="write raw rows here")
    ap.add_argument("--only", help="comma-separated tasks to run, e.g. find,replace (floor, edit, config, find, outline, "
                                   "symbol, json, missing, set_each, sql, replace, diff, run, run_similar, port, serve, "
                                   "wait, browser); add replace_pairs explicitly for the benchmark-only write comparison")
    a = ap.parse_args()
    only = set(a.only.split(",")) if a.only else None
    want = lambda task: only is None or task in only
    sys.stdout.reconfigure(encoding="utf-8")
    E.check_python()
    E.exit_on_signals()
    bk = R.find_bykit(a.bykit)
    os.environ["BYKIT"] = bk
    E.set_candidate(bk)
    env = R.make_env()
    pairs = only is not None and "replace_pairs" in only
    if pairs:
        help_text = E.run_capture([bk, "replace", "--help"], TIMEOUT, env=env)
        if b"--bench-in-place" not in help_text.stdout:
            ap.error("replace_pairs requires the bykit_bench build (see bench/README.md)")
        if a.runs < 1 or a.warmup < 0:
            ap.error("replace_pairs needs positive runs and nonnegative warmup")
    rep = Report(a.label)
    global RG
    RG = which("rg")
    browser = a.browser or (None if WIN else E.find_browser())
    tools = {"sqlite3": E.version([which("sqlite3"), "--version"]),
             "grep": "GNU grep/sed from Git for Windows" if WIN else E.version([which("grep"), "--version"])}
    if not a.skip_browser:
        tools["bykit's browser"] = E.browser_version(browser or E.find_browser())
        tools["Playwright's browser"] = E.browser_version(browser) if browser else "the installed Edge (channel=msedge)" if WIN else None
    info_env = E.environment(bk, RG, a.label, **tools)
    rep.p("# bykit vs the usual tools: speed and tokens\n")
    rep.environment(info_env)
    missing = [t for t in ("yq", "fd", "sd", "ast-grep", "hyperfine") if not which(t)]
    if missing:
        rep.p(f"- not installed, so not measured: {', '.join(missing)}")
    rep.p(f"- tokens: {tokens.LABEL} (an approximation for Claude's tokenizer); time: median/min of {a.runs} runs after {a.warmup} warmups, arms interleaved; p90 = 90th percentile of the timed runs")
    rep.p("- written tok = what the agent types (command or script); output tok = stdout+stderr it reads back")
    rep.p("- Ratios require the same checked output and a passing, preselected Bykit command. Fact coverage alone is unranked.")
    results = {"environment": info_env}
    if want("floor"):
        keep(results, "floorRaw", attempt(rep, "floor", floor, bk, env, rep, a.runs, a.warmup) or None)
    scales = ["small", "large"] if a.scale == "both" else [a.scale]
    if want("edit") or want("config"):
        rep.p("\n## Edit\n")
    if want("edit"):
        keep(results, "edit", attempt(rep, "edit", task_edit, bk, env, rep, a.runs, a.warmup))
    if want("config"):
        keep(results, "config", attempt(rep, "config", task_config, bk, env, rep, a.runs, a.warmup))
    scale_tasks = {"find", "outline", "symbol", "json", "missing", "set_each", "sql", "replace", "replace_pairs", "diff", "run",
                   "run_similar", "port", "serve", "wait", "browser"}
    if only is not None and not only & scale_tasks:
        scales = []
    for s in scales:
        sc = SCALES[s]
        ws = Path(E.temp_dir(f"bykit-cmp-{s}-"))
        t0 = time.perf_counter()
        info = gen_workspace(ws, sc)
        rep.p(f"\n## Scale: {s}\n")
        rep.p(f"{sc['files']:,} source files, a {sc['methods']}-method class file, {len(LOCALES)} locales × {sc['keys']:,} keys, "
              f"{sc['rows']:,} + {3 * sc['rows']:,} SQLite rows (generated in {time.perf_counter() - t0:.1f}s).")
        r = results.setdefault(s, {})
        if want("find"):
            keep(r, "find", attempt(rep, "find", task_find, ws, info, bk, env, rep, a.runs, a.warmup))
        if want("outline"):
            keep(r, "outline", attempt(rep, "outline", task_outline, ws, info, bk, env, rep, a.runs, a.warmup, sc))
        if want("symbol"):
            keep(r, "symbol", attempt(rep, "symbol", task_symbol, ws, info, bk, env, rep, a.runs, a.warmup, sc, compact=a.new_modes))
        if want("json"):
            keep(r, "json", attempt(rep, "json", task_json, ws, info, bk, env, rep, a.runs, a.warmup))
        if want("missing"):
            keep(r, "missing", attempt(rep, "missing", task_missing, ws, info, bk, env, rep, a.runs, a.warmup))
        if want("set_each"):
            keep(r, "set_each", attempt(rep, "set_each", task_set_each, ws, info, bk, env, rep, a.runs, a.warmup))
        if want("sql"):
            keep(r, "sql", attempt(rep, "sql", task_sql, ws, info, bk, env, rep, a.runs, a.warmup, sc))
        big = s == "large"
        # Untimed. Windows: the antivirus scan of the restored files would land in the next run.
        settle = float(os.environ.get("BYKIT_BENCH_SETTLE") or (5.0 if big and WIN else 0.0))
        if pairs:
            r["replace_pairs"] = task_replace(ws, info, bk, env, rep, a.runs, a.warmup,
                                              settle=settle, pairs=True)
        if want("replace"):
            keep(r, "replace", attempt(rep, "replace", task_replace, ws, info, bk, env, rep,
                                       min(a.runs, BUILD_ROUNDS if E.REFERENCES else 8) if big else a.runs,
                                       1 if big else a.warmup, settle=settle, quiet=a.new_modes))
        if want("diff"):
            keep(r, "diff", attempt(rep, "diff", task_diff, ws, info, bk, env, rep, a.runs, a.warmup, sc, names=a.new_modes))
        if want("run"):
            keep(r, "run", attempt(rep, "run", task_run, ws, info, bk, env, rep, a.runs, a.warmup, sc))
        if want("run_similar"):
            keep(r, "run_similar", attempt(rep, "run_similar", task_run, ws, info, bk, env, rep, a.runs, a.warmup, sc, similar=True))
        if s == scales[-1] and any(want(t) for t in ("port", "serve", "wait", "browser")):
            rep.p("\n## Processes and browser (scale-independent)\n")
            if want("port"):
                keep(results, "port", attempt(rep, "port", task_port, ws, bk, env, rep, a.runs, a.warmup))
            if want("serve"):
                keep(results, "serve", attempt(rep, "serve", task_serve, ws, bk, env, rep, a.runs))
            if want("wait"):
                keep(results, "wait", attempt(rep, "wait", task_wait, bk, env, rep, a.runs))
            if not want("browser"):
                pass
            elif a.skip_browser:
                rep.p("\nBrowser rows (shot, page): skipped, --skip-browser was given.")
            else:
                keep(results, "browser", attempt(rep, "browser", task_browser, ws, bk, env, rep, a.runs, browser))
        E.remove_tree(ws)
    if a.out:
        rep.save(a.out)
    if a.json:
        E.save_json(a.json, results)
    if FAILED:
        sys.exit("failed tasks: " + ", ".join(FAILED))


if __name__ == "__main__":
    main()
