#!/usr/bin/env python3
"""Old bykit against new bykit: the same inputs, alternating runs, compared output.

    python bench/ab.py OLD NEW                                  # every scenario
    python bench/ab.py OLD NEW --scenario diff --scenario find  # only some
    python bench/ab.py OLD NEW --label TEXT --out FILE.md --json FILE.json

Scenarios: diff (changed files in compare.py's workspace, 60 at large scale), find (same
workspace), page (cold `page URL`), shot (cold `shot URL`), session (`page --session` on a warm
tab) and session-click (the same plus `--click`).

Each round runs both binaries once and swaps which goes first. After the warmups, every run's
exit code, stdout and stderr (and shot's PNG bytes) must be the same on both sides. The only
things normalised are the two this script makes different on purpose: the session name and each
side's state folder. Both sides share one server (same port) and write relative file names, so
ports, paths and times need no normalising. Any other difference, or a non-zero exit, is
reported as a mismatch, with the first difference, and the script exits 1.

`diff` also times the lowest possible cost: the git commands bykit runs (taken from a git
trace of each binary, checked against src/diff.rs), one by one and all at once, plus `git diff
--stat`. They run after the pair in every round, rotated.

Each binary has its own state folder and session. The page comes from a server inside this
process. Sessions are closed, and started processes stopped, on every exit, also on an error
or Ctrl-C; a leftover is stopped only if its command line names this run's random temp folder.
"""
import argparse
import difflib
import functools
import http.server
import json
import os
import random
import socketserver
import statistics
import subprocess
import sys
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import benchenv as E  # noqa: E402
import compare as C  # noqa: E402

TIMEOUT = 120
SCENARIOS = ("diff", "find", "page", "shot", "session", "session-click")
PATTERN = "useTranslation"
# What src/diff.rs runs (after `git`, with a trailing `--`) when nothing is staged.
DIFF_RS = [
    ["--no-pager", "-c", "core.quotepath=false", "diff", "--no-color", "--no-ext-diff", "--no-textconv",
     "--no-relative", "--find-renames", "--raw", "--numstat", "-z", "HEAD", "--"],
    ["--no-pager", "-c", "core.quotepath=false", "--no-literal-pathspecs", "ls-files", "-t", "-z", "--others", "--unmerged",
     "--exclude-standard", "--full-name", "--", ":/"],
]

class Side:
    """One binary with its own state folder, working folder and session names."""

    def __init__(self, name, binary, browser):
        self.name, self.binary = name, binary
        self.state = E.temp_dir(f"bykit-abtest-{name}-", browser=True)
        self.cwd = Path(self.state) / "cwd"
        self.cwd.mkdir()
        self.env = dict(os.environ, LOCALAPPDATA=self.state, XDG_STATE_HOME=self.state, BYKIT_STATS="off",
                        NO_COLOR="1", **E.child_tmp())
        if browser:
            self.env["BYKIT_BROWSER"] = browser
        self.sessions = []
        self.version = E.version([binary, "--version"], self.env)

    def call(self, args, cwd=None):
        return E.run_capture([self.binary, *args], TIMEOUT, cwd=cwd or self.cwd, env=self.env)

    def open_session(self, scenario, url):
        name = f"ab-{self.name}-{scenario}"
        self.sessions.append(name)
        r = self.call(["page", "--session", name, url])
        if r.returncode:
            raise RuntimeError(f"{self.name}: cannot open its session: {E.scrub(r.stderr.decode('utf-8', 'replace').strip())}")
        return name

    def close_sessions(self):
        while self.sessions:
            name = self.sessions.pop()
            try:
                r = self.call(["page", "--session", name, "--close"])
                if r.returncode:
                    print(f"warning: {self.name}: closing session {name} exited {r.returncode}", file=sys.stderr)
                E.wait_gone(f"__session-watch {name} ")
            except (OSError, subprocess.TimeoutExpired) as e:
                print(f"warning: {self.name}: closing session {name} failed ({type(e).__name__})", file=sys.stderr)


# ------------------------------------------------------------------ comparing output
def normalise(side, data):
    """(text, changed): only the session name and state folder, which differ by construction."""
    raw = text = data.decode("utf-8", "replace")
    for name in (f"ab-{side.name}-session-click", f"ab-{side.name}-session"):
        text = text.replace(name, "<session>")
    for path in {side.state, side.state.replace("\\", "/"), os.path.realpath(side.state)}:
        text = text.replace(path, "<state>")
    return text, text != raw


class Outputs:
    """Every timed result of both sides; the first old one is what all others must equal."""

    def __init__(self):
        self.first, self.bad, self.normalised, self.count = None, [], False, 0

    def add(self, side, r, artifact):
        self.count += 1
        (out, changed), (err, changed_err) = normalise(side, r.stdout), normalise(side, r.stderr)
        got = (r.returncode, out, err, artifact)
        self.normalised |= changed or changed_err
        if self.first is None:
            self.first = (side.name, got)
        if r.returncode:
            self.bad.append(f"{side.name} exited {r.returncode}: {first_line(got[2] or got[1])}")
        elif got != self.first[1]:
            self.bad.append(f"{side.name} differs from the first {self.first[0]} run: {difference(self.first[1], got)}")

    def verdict(self):
        if self.bad:
            kinds = list(dict.fromkeys(self.bad))
            return f"MISMATCH in {len(self.bad)} of {self.count} runs: " + " · ".join(kinds[:3])
        how = "after normalising the session name/state folder" if self.normalised else "byte for byte"
        return f"identical {how} ({self.count} runs, all exit 0)"


def first_line(text):
    return next((ln.strip()[:200] for ln in text.splitlines() if ln.strip()), "(no output)")


def difference(a, b):
    if a[0] != b[0]:
        return f"exit {a[0]} and {b[0]}"
    for what, x, y in (("stdout", a[1], b[1]), ("stderr", a[2], b[2])):
        if x != y:
            rows = [ln for ln in difflib.unified_diff(x.splitlines(), y.splitlines(), lineterm="", n=0)
                    if ln[:1] in "+-" and ln[:3] not in ("+++", "---")]
            return f"{what} " + (" / ".join(f"`{r[:120]}`" for r in rows[:2]) or "differs in line endings only")
    return "the PNG bytes"


# ------------------------------------------------------------------ measuring
def stats(values):
    v = sorted(values)
    q = statistics.quantiles(v, n=4, method="inclusive") if len(v) > 1 else [v[0]] * 3
    return dict(median=statistics.median(v), p90=v[max(0, int(round(0.9 * len(v))) - 1)], q1=q[0], q3=q[2],
                min=v[0], max=v[-1], times=values)


def paired_difference(old, new, rounds=2000):
    """Median of the per-round differences (new - old) with a 95% bootstrap interval (fixed seed)."""
    d = [n - o for o, n in zip(old, new)]
    rnd = random.Random(7)
    meds = sorted(statistics.median(rnd.choices(d, k=len(d))) for _ in range(rounds))
    return statistics.median(d), meds[int(0.025 * rounds)], meds[int(0.975 * rounds) - 1]


def measure(sides, commands, runs, warmup, artifact=None, floors=()):
    """commands: {side name: (arguments, cwd)}; floors: (name, callable returning seconds)."""
    times = {s.name: [] for s in sides}
    use = {s.name: ([], []) for s in sides}  # CPU seconds, peak bytes per timed run
    floor_times = {name: [] for name, _ in floors}
    outputs = Outputs()
    old, new = sides
    for i in range(warmup + runs):
        for side in ((old, new) if i % 2 == 0 else (new, old)):
            args, cwd = commands[side.name]
            if artifact:
                (side.cwd / artifact).unlink(missing_ok=True)
            t0 = time.perf_counter()
            r = side.call(args, cwd)
            dt = time.perf_counter() - t0
            if i >= warmup:
                times[side.name].append(dt)
                if r.cpu is not None:
                    use[side.name][0].append(r.cpu)
                    use[side.name][1].append(r.peak)
                png = side.cwd / artifact if artifact else None
                outputs.add(side, r, png.read_bytes() if png and png.exists() else None)
        for name, fn in floors[i % len(floors):] + floors[:i % len(floors)] if floors else ():
            dt = fn()
            if i >= warmup:
                floor_times[name].append(dt)
    result = {"output": outputs.verdict(), "match": not outputs.bad, "old": stats(times["old"]), "new": stats(times["new"])}
    for name, (cpus, peaks) in use.items():
        result[name].update(cpu=statistics.fmean(cpus) if cpus else None,
                            peak_mb=statistics.median(peaks) / 2**20 if peaks else None)
    diff, low, high = paired_difference(times["old"], times["new"])
    result["difference"] = dict(median=diff, low=low, high=high)
    if floors:
        result["floor"] = {name: stats(v) for name, v in floor_times.items()}
    return result


# ------------------------------------------------------------------ the git floor of `diff`
def traced_git(side, ws):
    """The git commands this binary's `diff` starts, read from git's own trace (None: no trace)."""
    log = Path(side.state) / "trace2"
    log.mkdir()
    env = dict(side.env, GIT_TRACE2_EVENT=str(log))
    r = E.run_capture([side.binary, "diff"], TIMEOUT, cwd=ws, env=env)
    found = []
    for f in log.iterdir():
        for ln in f.read_text(encoding="utf-8", errors="replace").splitlines():
            ev = json.loads(ln)
            if ev.get("event") == "start" and "/" not in ev["sid"]:  # git's own helper processes have a/b ids
                found.append((ev.get("time", ""), ev["argv"][1:]))
    E.remove_tree(log)
    return [argv for _, argv in sorted(found)] if r.returncode == 0 and found else None


def git_floors(ws, env, commands):
    """Timed callables: each git command alone, all at once, and `git diff --stat`."""
    def one(args):
        def run():
            t0 = time.perf_counter()
            r = E.run_capture(["git", *args], TIMEOUT, cwd=ws, env=env)
            dt = time.perf_counter() - t0
            if r.returncode:
                raise RuntimeError(f"git {args[:4]} exited {r.returncode}")
            return dt
        return run

    def together():
        procs, t0 = [], time.perf_counter()
        try:
            for args in commands:
                procs.append(subprocess.Popen(["git", *args], cwd=ws, env=env, stdin=subprocess.DEVNULL,
                                              stdout=subprocess.PIPE, stderr=subprocess.DEVNULL))
            # one reader per process: a full pipe must not hold one of them up
            readers = [threading.Thread(target=p.stdout.read) for p in procs]
            for t in readers:
                t.start()
            for t, p in zip(readers, procs):
                t.join(TIMEOUT)
                p.wait(TIMEOUT)
            dt = time.perf_counter() - t0
        finally:
            for p in procs:
                E.kill_tree(p)
        if any(p.returncode for p in procs):
            raise RuntimeError("a git command of the floor failed")
        return dt

    def short(args):
        verb = next(a for a in args if a in ("status", "diff", "ls-files", "rev-parse"))
        return f"git {verb} " + " ".join(args[args.index(verb) + 1:])

    floors = [(short(args), one(args)) for args in commands]
    if len(commands) > 1:
        floors.append((f"all {len(commands)} at once (the lowest time for running these commands)", together))
    floors.append(("git diff --stat", one(["-c", "core.autocrlf=false", "diff", "--stat"])))
    return floors


def prepare_floor(sides, ws, notes):
    """The commands of the new binary (they set its lowest time); differences are reported."""
    traced = {s.name: traced_git(s, ws) for s in sides}
    key = lambda cmds: sorted(map(tuple, cmds or []))
    if traced["new"] is None:
        notes.append("git wrote no trace, so the floor uses the commands listed in src/diff.rs")
        return DIFF_RS
    if key(traced["new"]) != key(DIFF_RS):
        notes.append("the new binary's git commands differ from the ones noted from src/diff.rs; the floor uses the traced ones")
    if key(traced["old"]) != key(traced["new"]):
        notes.append("the old binary runs other git commands: " + "; ".join("`git " + " ".join(c) + "`" for c in traced["old"] or []))
    return traced["new"]


# ------------------------------------------------------------------ scenarios
class Quiet(http.server.SimpleHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass


class Server(http.server.ThreadingHTTPServer):
    daemon_threads = True

    def server_bind(self):  # HTTPServer looks up the host name here, which can be slow
        socketserver.TCPServer.server_bind(self)
        self.server_name, self.server_port = self.server_address[:2]


def run_scenarios(a, sides, names, notes):
    results, ws, server = {}, None, None
    old, new = sides
    try:
        if {"diff", "find"} & set(names):
            ws = Path(E.temp_dir("bykit-abtest-ws-"))
            sc = C.SCALES[a.scale]
            print(f"generating the {a.scale} workspace", file=sys.stderr)
            C.gen_workspace(ws, sc)
        if set(names) - {"diff", "find"}:
            site = Path(E.temp_dir("bykit-abtest-site-"))
            C.make_site(site)
            server = Server(("127.0.0.1", 0), functools.partial(Quiet, directory=str(site)))
            threading.Thread(target=server.serve_forever, daemon=True).start()
            url = f"http://127.0.0.1:{server.server_port}/"
        for name in names:
            print(f"running {name}", file=sys.stderr)
            if name == "diff":
                orig = C.change_files(ws, sc)
                try:
                    floor = git_floors(ws, new.env, prepare_floor(sides, ws, notes))
                    r = measure(sides, {s.name: (["diff"], ws) for s in sides}, a.runs, a.warmup, floors=floor)
                finally:
                    for p, data in orig.items():
                        p.write_bytes(data)
                title = f"diff ({len(orig)} changed files, {a.scale} workspace)"
            elif name == "find":
                args = ["find", PATTERN, ".", "--all"]
                r = measure(sides, {s.name: (args, ws) for s in sides}, a.runs, a.warmup)
                title = f"find {PATTERN} --all ({a.scale} workspace)"
            elif name == "page":
                r = measure(sides, {s.name: (["page", url], None) for s in sides}, a.runs, a.warmup)
                title = "page URL (cold: one browser per call)"
            elif name == "shot":
                args = ["shot", url, "--out", "shot.png"]
                r = measure(sides, {s.name: (args, None) for s in sides}, a.runs, a.warmup, artifact="shot.png")
                title = "shot URL (cold: one browser per call)"
            else:
                extra = ["--click", "#save"] if name == "session-click" else []
                try:
                    opened = {s.name: s.open_session(name, url) for s in sides}
                    cmds = {s.name: (["page", "--session", opened[s.name], *extra, "--text"], None) for s in sides}
                    r = measure(sides, cmds, a.runs, a.warmup)
                finally:
                    for s in sides:
                        s.close_sessions()
                title = "page --session, warm" + (", with --click" if extra else ", no --click")
            results[name] = dict(title=title, **r)
    finally:
        for s in sides:
            s.close_sessions()
        if server:
            server.shutdown()
            server.server_close()
    return results


# ------------------------------------------------------------------ report
def report(rep, results, notes):
    ms = C.ms
    signed = lambda x: ("+" if x >= 0 else "-") + f"{abs(x) * 1000:.1f}"
    row = lambda name, s, more="": (f"| {name} | {ms(s['median'])} | {ms(s['p90'])} | {ms(s['q1'])}-{ms(s['q3'])} | "
                                    f"{ms(s['min'])}-{ms(s['max'])} | {ms(s.get('cpu'))} | {C.mb(s.get('peak_mb'))} |{more}")
    for r in results.values():
        rep.title(r["title"], f"Output: {r['output']}.")
        rep.p("| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |")
        rep.p("|---|---:|---:|---:|---:|---:|---:|")
        rep.p(row("old", r["old"]))
        rep.p(row("new", r["new"]))
        for name, s in r.get("floor", {}).items():
            rep.p(row("floor: " + name.replace("|", "/"), s))
        if not r["match"] or not r.get("same_output", True):
            rep.p("\nReference timings only. Output equivalence was not established.")
            continue
        d, old = r["difference"], r["old"]["median"]
        if d["low"] > 0 or d["high"] < 0:
            verdict = "slower" if d["median"] > 0 else "faster"
        else:
            verdict = "no clear difference (the interval includes 0)"
        rep.p(f"\nnew - old: {signed(d['median'])} ms ({d['median'] / old:+.1%} of old's median), 95% interval "
              f"{signed(d['low'])} to {signed(d['high'])} ms: {verdict}")
    for n in notes:
        rep.p(f"\nNote: {n}.")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("old", help="the old bykit binary")
    ap.add_argument("new", help="the new bykit binary")
    ap.add_argument("--scenario", action="append", choices=SCENARIOS, help="run only this one (repeatable; default: all)")
    ap.add_argument("--runs", type=int, default=30, help="timed runs per binary (an even number balances who goes first)")
    ap.add_argument("--warmup", type=int, default=3, help="untimed runs per binary, before the timed ones")
    ap.add_argument("--scale", choices=list(C.SCALES), default="large", help="workspace for diff and find (large: 60 changed files)")
    ap.add_argument("--browser", help="browser for both binaries (default: BYKIT_BROWSER or the first one found)")
    ap.add_argument("--label", default="", help="text shown above every table")
    ap.add_argument("--out", help="write the markdown report here")
    ap.add_argument("--json", help="write the raw results, with every time in seconds, here")
    a = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    if a.runs < 1 or a.warmup < 0:
        ap.error("--runs must be at least 1 and --warmup at least 0")
    for path in (a.old, a.new):
        if not Path(path).is_file():
            ap.error(f"not a file: {path}")
    E.exit_on_signals()
    names = [n for n in SCENARIOS if not a.scenario or n in a.scenario]
    browser = a.browser or E.find_browser()
    skipped = []
    if not browser:
        skipped = [n for n in names if n not in ("diff", "find")]
        names = [n for n in names if n not in skipped]
    sides = [Side("old", str(Path(a.old).resolve()), browser), Side("new", str(Path(a.new).resolve()), browser)]
    info = E.environment(sides[1].binary, C.which("rg"), a.label, browser=E.browser_version(browser))
    info = {"bykit old": sides[0].version, "bykit new": sides[1].version, **{k: v for k, v in info.items() if k != "bykit"}}
    notes = []
    try:
        results = run_scenarios(a, sides, names, notes)
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
        sys.exit(E.scrub(f"error: {e}"))
    rep = C.Report(a.label)
    rep.p("# Old bykit against new bykit\n")
    rep.environment(info)
    same = Path(a.old).read_bytes() == Path(a.new).read_bytes()
    rep.p(f"- {a.runs} timed runs per binary after {a.warmup} warmups; the two alternate and swap which goes first"
          + ("; an odd number of runs, so one binary went first once more" if a.runs % 2 else ""))
    rep.p("- p90 = 90th percentile; middle half = from the 25th to the 75th percentile; new - old = median of the "
          "per-round differences, with a 95% bootstrap interval")
    if same:
        rep.p("- both files are the same binary: any time difference here is noise")
    report(rep, results, notes)
    for n in skipped:
        rep.p(f"\n{n}: skipped: no Chromium-family browser found")
    if a.out:
        rep.save(a.out)
    if a.json:
        E.save_json(a.json, dict(environment=info, runs=a.runs, warmup=a.warmup, scale=a.scale, notes=notes, same_binary=same,
                                 results=results, skipped={n: "no Chromium-family browser found" for n in skipped}))
    sys.exit(0 if all(r["match"] for r in results.values()) else 1)


if __name__ == "__main__":
    main()
