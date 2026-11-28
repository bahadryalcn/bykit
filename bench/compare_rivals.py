#!/usr/bin/env python3
"""bykit vs RTK (Rust Token Killer) and Vercel agent-browser: speed and tokens.

    python bench/compare_rivals.py --rtk PATH/rtk.exe --agent-browser PATH/agent-browser[.cmd]
        [--browser PATH/chrome.exe] [--scale small|large|both] [--runs N] [--out FILE.md]

Uses the harness of compare.py (same generated workspace, timing, token counting and
correctness checks). RTK state (history, recall, tee, config) goes to a temp dir through
RTK_DB_PATH / RTK_RECALL_DB / RTK_TEE_DIR / RTK_CONFIG_DIR, with RTK_TELEMETRY_DISABLED=1.
agent-browser gets its own session and a temp profile, and is closed after each run.
Both browser tools drive the same installed browser (--browser, also passed to bykit as
BYKIT_BROWSER), so nothing is downloaded.
"""
import argparse
import json
import os
import platform
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import compare as C  # noqa: E402
import run as R  # noqa: E402
import tokens  # noqa: E402

T = C.T
Arm = C.Arm
PY = sys.executable


# ------------------------------------------------------------------ CLI tasks
def t_search(ws, info, bk, rtk, env, rep, runs, warm):
    pat = "useTranslation"
    arms = [
        Arm("bykit find (page 1)", T(f"bykit find {pat} ."), [dict(cmd=[bk, "find", pat, "."], cwd=ws)]),
        Arm("bykit find --all", T(f"bykit find {pat} . --all"), [dict(cmd=[bk, "find", pat, ".", "--all"], cwd=ws)]),
        Arm("rtk rg -n", T(f"rtk rg -n {pat} ."), [dict(cmd=[rtk, "rg", "-n", pat, "."], cwd=ws)]),
        Arm("rtk grep -rn", T(f"rtk grep -rn {pat} ."), [dict(cmd=[rtk, "grep", "-rn", pat, "."], cwd=ws)],
            note="runs grep, which does not read .gitignore, so node_modules hits are included"),
        Arm("rg -n (no wrapper)", T(f"rg -n {pat} ."), [dict(cmd=[C.RG, "-n", pat, "."], cwd=ws)]),
    ]
    C.measure(arms, env, runs, warm)
    exp = info["exp_hits"]
    return rep.table(f"Search: every `{pat}` ({len(exp)} hits in {len({p for p, _ in exp})} files)", arms,
                     lambda a: f"{len(C.hits_any(a.out) & exp) / len(exp):.0%}")


def t_outline(ws, info, bk, rtk, env, rep, runs, warm, sc):
    f = "src/engine.ts"
    n = (ws / f).read_text().count("\n")
    arms = [
        Arm("bykit read --outline", T(f"bykit read {f} --outline"), [dict(cmd=[bk, "read", f, "--outline"], cwd=ws)]),
        Arm("bykit read --outline --all", T(f"bykit read {f} --outline --all"), [dict(cmd=[bk, "read", f, "--outline", "--all"], cwd=ws)]),
        Arm("rtk read -m 100", T(f"rtk read {f} -m 100"), [dict(cmd=[rtk, "read", f, "-m", "100"], cwd=ws)],
            note="structural preview capped at 100 lines"),
        Arm("rtk read --level aggressive", T(f"rtk read {f} --level aggressive"), [dict(cmd=[rtk, "read", f, "--level", "aggressive"], cwd=ws)]),
        Arm("rtk read (default)", T(f"rtk read {f}"), [dict(cmd=[rtk, "read", f], cwd=ws)]),
    ]
    C.measure(arms, env, runs, warm)
    names = [f"method{m}" for m in range(sc["methods"])] + ["Engine"] + [f"helper{k}" for k in range(sc["methods"] // 5)]
    return rep.table(f"Understand a {n:,}-line file ({len(names)} declarations)", arms,
                     lambda a: f"{sum(1 for x in names if x in a.out) / len(names):.0%}")


def t_json(ws, info, bk, rtk, env, rep, runs, warm):
    arms = [
        Arm("bykit json package.json scripts", T("bykit json package.json scripts"), [dict(cmd=[bk, "json", "package.json", "scripts"], cwd=ws)]),
        Arm("rtk json package.json", T("rtk json package.json"), [dict(cmd=[rtk, "json", "package.json"], cwd=ws)],
            note="RTK has no key query: it prints the whole file compacted"),
        Arm("rtk json --keys-only", T("rtk json package.json --keys-only"), [dict(cmd=[rtk, "json", "package.json", "--keys-only"], cwd=ws)]),
    ]
    C.measure(arms, env, runs, warm)
    facts = list(info["pkg"]["scripts"].values())
    return rep.table("Read `scripts` from package.json", arms, lambda a: f"{sum(1 for x in facts if x in a.out) / len(facts):.0%}")


def t_diff(ws, info, bk, rtk, env, rep, runs, warm, sc):
    files = sorted((ws / "src").rglob("*.tsx"))[: sc["changed"]]
    orig = {p: p.read_bytes() for p in files}
    for i, p in enumerate(files):
        p.write_bytes(orig[p].replace(b"compute1(", b"computeNext(") + f"// touched {i}\n".encode())
    rels = [p.relative_to(ws).as_posix() for p in files]
    arms = [
        Arm("bykit diff", T("bykit diff"), [dict(cmd=[bk, "diff"], cwd=ws)]),
        Arm("rtk git diff", T("rtk git diff"), [dict(cmd=[rtk, "git", "diff"], cwd=ws)]),
        Arm("rtk git status", T("rtk git status"), [dict(cmd=[rtk, "git", "status"], cwd=ws)],
            note="names the files but gives no line counts"),
        Arm("git diff --stat (no wrapper)", T("git diff --stat"), [dict(cmd=["git", "diff", "--stat"], cwd=ws)]),
    ]
    C.measure(arms, env, runs, warm)
    rows = rep.table(f"What changed? ({len(files)} modified files)", arms,
                     lambda a: f"{sum(1 for r in rels if r in a.out or r.split('/')[-1] in a.out) / len(rels):.0%} files named")
    for p, b in orig.items():
        p.write_bytes(b)
    return rows


def t_run_generic(ws, info, bk, rtk, env, rep, runs, warm, sc):
    n = sc["lines"]
    fails = [n // 4, n // 2, (3 * n) // 4]
    msgs = {fails[0]: f"  AssertionError: expected {fails[0]} to equal {fails[0] + 1}",
            fails[1]: "  TypeError: Cannot read properties of undefined (reading 'id')",
            fails[2]: "  Error: Test timed out in 5000ms."}
    (ws / "fake_test.py").write_text(newline="", data="\n".join([
        "import sys", f"M={msgs!r}", f"for i in range({n}):", "    if i in M:",
        "        print(f'FAIL tests/unit/case_{i}.test.ts > handles input {i}')", "        print(M[i])",
        "    else:", "        print(f'  ok  tests/unit/case_{i}.test.ts > handles input {i} (3 ms)')",
        f"print('Tests  3 failed | {n - 3} passed ({n})')", "sys.exit(1)", ""]), encoding="utf-8")
    arms = [
        Arm("bykit run --", T("bykit run -- python fake_test.py"), [dict(cmd=[bk, "run", "--", PY, "fake_test.py"], cwd=ws)]),
        Arm("rtk test", T("rtk test python fake_test.py"), [dict(cmd=[rtk, "test", PY, "fake_test.py"], cwd=ws)]),
        Arm("rtk err", T("rtk err python fake_test.py"), [dict(cmd=[rtk, "err", PY, "fake_test.py"], cwd=ws)]),
        Arm("rtk summary", T("rtk summary python fake_test.py"), [dict(cmd=[rtk, "summary", PY, "fake_test.py"], cwd=ws)]),
        Arm("raw output", T("python fake_test.py"), [dict(cmd=[PY, "fake_test.py"], cwd=ws)]),
    ]
    C.measure(arms, env, runs, warm)
    facts = [f"case_{i}.test.ts" for i in fails] + [m.strip() for m in msgs.values()] + ["3 failed"]
    return rep.table(f"Generic test output, not a known runner ({n:,} lines, 3 different failures)", arms,
                     lambda a: f"{sum(1 for x in facts if x in a.out) / len(facts):.0%}")


def make_pytest(d, n):
    d.mkdir(parents=True, exist_ok=True)
    lines = ["import pytest", ""]
    for i in range(n):
        if i == n // 4:
            lines += [f"def test_case_{i}():", f"    assert {i} + 1 == {i + 2}, 'off by one in case {i}'", ""]
        elif i == n // 2:
            lines += [f"def test_case_{i}():", "    user = None", "    assert user['id'] == 7", ""]
        elif i == (3 * n) // 4:
            lines += [f"def test_case_{i}():", "    raise TimeoutError('upstream timed out after 5000 ms')", ""]
        else:
            lines += [f"def test_case_{i}():", f"    assert {i} == {i}", ""]
    (d / "test_suite.py").write_text(newline="", data="\n".join(lines), encoding="utf-8")
    return [f"test_case_{n // 4}", f"test_case_{n // 2}", f"test_case_{(3 * n) // 4}"], \
        ["off by one in case", "not subscriptable", "upstream timed out after 5000 ms", "3 failed"]


def make_cargo(d, n):
    (d / "src").mkdir(parents=True, exist_ok=True)
    (d / "Cargo.toml").write_text(newline="", data='[package]\nname = "suite"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\n', encoding="utf-8")
    body = ["pub fn double(x: u64) -> u64 { x * 2 }", "", "#[cfg(test)]", "mod tests {", "    use super::*;"]
    for i in range(n):
        if i == n // 4:
            body += ["    #[test]", f"    fn case_{i}() {{ assert_eq!(double({i}), {2 * i + 1}, \"double is off in case {i}\"); }}"]
        elif i == n // 2:
            body += ["    #[test]", f"    fn case_{i}() {{ let v: Option<u64> = None; v.expect(\"user id missing in case {i}\"); }}"]
        elif i == (3 * n) // 4:
            body += ["    #[test]", f"    fn case_{i}() {{ panic!(\"upstream timed out after 5000 ms\"); }}"]
        else:
            body += ["    #[test]", f"    fn case_{i}() {{ assert_eq!(double({i}), {2 * i}); }}"]
    body.append("}")
    (d / "src" / "lib.rs").write_text(newline="", data="\n".join(body) + "\n", encoding="utf-8")
    return [f"case_{n // 4}", f"case_{n // 2}", f"case_{(3 * n) // 4}"], \
        [f"double is off in case {n // 4}", f"user id missing in case {n // 2}", "upstream timed out after 5000 ms", "3 failed"]


def t_runners(ws, bk, rtk, env, rep, runs, warm, n):
    rows = []
    pd = ws / "pyproj"
    names, facts = make_pytest(pd, n)
    arms = [
        Arm("bykit run -- pytest", T("bykit run -- python -m pytest"), [dict(cmd=[bk, "run", "--", PY, "-m", "pytest", "-p", "no:cacheprovider"], cwd=pd)]),
        Arm("rtk pytest", T("rtk pytest"), [dict(cmd=[rtk, "pytest", "-p", "no:cacheprovider"], cwd=pd)]),
        Arm("raw pytest", T("python -m pytest"), [dict(cmd=[PY, "-m", "pytest", "-p", "no:cacheprovider"], cwd=pd)]),
    ]
    C.measure(arms, env, runs, warm)
    rows += rep.table(f"Real pytest suite ({n} tests, 3 failing)", arms,
                      lambda a: f"{sum(1 for x in names + facts if x in a.out) / len(names + facts):.0%}")
    cd = ws / "cargoproj"
    names, facts = make_cargo(cd, n)
    cenv = dict(env, CARGO_TARGET_DIR=str(cd / "target"), CARGO_TERM_COLOR="never")
    subprocess.run(["cargo", "test", "--no-run", "-q"], cwd=cd, env=cenv, capture_output=True, timeout=600)  # untimed build
    arms = [
        Arm("bykit run -- cargo test", T("bykit run -- cargo test"), [dict(cmd=[bk, "run", "--", "cargo", "test"], cwd=cd)]),
        Arm("rtk cargo test", T("rtk cargo test"), [dict(cmd=[rtk, "cargo", "test"], cwd=cd)]),
        Arm("raw cargo test", T("cargo test"), [dict(cmd=["cargo", "test"], cwd=cd)]),
    ]
    C.measure(arms, cenv, runs, warm)
    rows += rep.table(f"Real cargo test suite ({n} tests, 3 failing; build done beforehand)", arms,
                      lambda a: f"{sum(1 for x in names + facts if x in a.out) / len(names + facts):.0%}")
    rows += t_js_runners(ws, bk, rtk, env, rep, runs, warm)
    return rows


def make_tsc(d, files=40):
    (d / "src").mkdir(parents=True, exist_ok=True)
    (d / "tsconfig.json").write_text(newline="", encoding="utf-8", data=json.dumps(
        {"compilerOptions": {"strict": True, "noEmit": True, "target": "ES2022", "module": "ESNext",
                             "types": [], "typeRoots": []}, "include": ["src"]}))  # no stray @types from parent folders
    bad = {files // 4: ("const port: number = 'not a number';", "is not assignable to type 'number'"),
           files // 2: ("export function f(user: { id: number }) { return user.name; }", "Property 'name' does not exist"),
           (3 * files) // 4: ("export const total = sum(1, 2);", "Cannot find name 'sum'")}
    for i in range(files):
        line = bad[i][0] if i in bad else f"export const value{i}: number = {i};"
        (d / "src" / f"mod{i}.ts").write_text(newline="", encoding="utf-8", data=f"export {{}};\n{line}\n")
    return [f"mod{i}.ts" for i in bad] + [m for _, m in bad.values()] + ["3 errors"]


def make_eslint(d, files=40):
    (d / "src").mkdir(parents=True, exist_ok=True)
    (d / "eslint.config.js").write_text(newline="", encoding="utf-8", data=(
        'module.exports = [{ files: ["src/**/*.js"], languageOptions: { sourceType: "commonjs" },\n'
        '  rules: { "no-unused-vars": "error", eqeqeq: "error", "no-console": "warn" } }];\n'))
    bad = {files // 4: ("const unused = 1;", "no-unused-vars"),
           files // 2: ("module.exports = (a) => a == 1;", "eqeqeq"),
           (3 * files) // 4: ("console.log('debug');", "no-console")}
    for i in range(files):
        line = bad[i][0] if i in bad else f"module.exports.value{i} = {i};"
        (d / "src" / f"mod{i}.js").write_text(newline="", encoding="utf-8", data=line + "\n")
    return [f"mod{i}.js" for i in bad] + [rule for _, rule in bad.values()] + ["3 problems"]


def make_vitest(d, files=30):
    d.mkdir(parents=True, exist_ok=True)
    bad = {files // 4: ("expect(1 + 1).toBe(3)", "expected 2 to be 3"),
           files // 2: ("expect({ id: 1 }).toEqual({ id: 2 })", "expected { id: 1 } to deeply equal { id: 2 }"),
           (3 * files) // 4: ("throw new Error('upstream timed out after 5000 ms')", "upstream timed out after 5000 ms")}
    for i in range(files):
        body = bad[i][0] if i in bad else f"expect({i}).toBe({i})"
        (d / f"case{i}.test.js").write_text(newline="", encoding="utf-8", data=f"test('case {i}', () => {{ {body}; }});\n")
    return [f"case{i}.test.js" for i in bad] + [m for _, m in bad.values()] + ["3 failed"]


def t_js_runners(ws, bk, rtk, env, rep, runs, warm):
    """tsc, ESLint and Vitest: real tools, only when installed (nothing is downloaded)."""
    rows = []
    share = lambda facts: (lambda a: f"{sum(1 for x in facts if x in a.out) / len(facts):.0%}")
    tsc, eslint = shutil.which("tsc"), shutil.which("eslint")
    if tsc:
        d = ws / "tscproj"
        facts = make_tsc(d)
        arms = [
            Arm("bykit run -- tsc", T("bykit run -- tsc -p ."), [dict(cmd=[bk, "run", "--", "tsc", "-p", "."], cwd=d)]),
            Arm("rtk tsc", T("rtk tsc -p ."), [dict(cmd=[rtk, "tsc", "-p", "."], cwd=d)]),
            Arm("raw tsc", T("tsc -p ."), [dict(cmd=[tsc, "-p", "."], cwd=d)]),
        ]
        C.measure(arms, env, runs, warm)
        rows += rep.table("TypeScript: tsc on 40 files, 3 errors", arms, share(facts))
    if eslint:
        d = ws / "eslintproj"
        facts = make_eslint(d)
        arms = [
            Arm("bykit run -- eslint", T("bykit run -- eslint src"), [dict(cmd=[bk, "run", "--", "eslint", "src"], cwd=d)]),
            Arm("rtk lint", T("rtk lint src"), [dict(cmd=[rtk, "lint", "src"], cwd=d)],
                note="RTK prints error and warning counts only, without files or rules"),
            Arm("raw eslint", T("eslint src"), [dict(cmd=[eslint, "src"], cwd=d)]),
        ]
        C.measure(arms, env, runs, warm)
        rows += rep.table("ESLint on 40 files, 2 errors and 1 warning", arms, share(facts))
    vitest = os.environ.get("BENCH_VITEST") or shutil.which("vitest")
    if vitest:
        d = ws / "vitestproj"
        facts = make_vitest(d)
        args = ["run", "--globals", "--no-color"]
        venv = dict(env, PATH=str(Path(vitest).parent) + os.pathsep + env.get("PATH", ""))
        arms = [
            Arm("bykit run -- vitest", T("bykit run -- vitest run"), [dict(cmd=[bk, "run", "--", vitest, *args], cwd=d)]),
            Arm("rtk vitest", T("rtk vitest run"), [dict(cmd=[rtk, "vitest", *args], cwd=d)],
                note="if RTK cannot parse this Vitest version's report it prints only a passthrough notice"),
            Arm("raw vitest", T("vitest run"), [dict(cmd=[vitest, *args], cwd=d)]),
        ]
        C.measure(arms, venv, runs, warm)
        rows += rep.table("Vitest: 30 test files, 3 failing", arms, share(facts))
    missing = [n for n, p in (("tsc", tsc), ("eslint", eslint), ("vitest (set BENCH_VITEST)", vitest)) if not p]
    if missing:
        rep.p(f"\nNot installed, so not measured: {', '.join(missing)}.")
    return rows


# ------------------------------------------------------------------ browser tasks
def chain_arm(name, ab, abenv_fn, cmds, written_cmds, note=""):
    """agent-browser as the agent uses it: one shell call per step, a fresh session per run."""
    a = Arm(name, sum(T("agent-browser " + c) for c in written_cmds), [], note=note)
    a.chain = (ab, abenv_fn, cmds)
    return a


def run_chain(a, base_env):
    ab, abenv_fn, cmds = a.chain
    env = abenv_fn(base_env)
    outs, total = [], 0.0
    for c in cmds:
        t0 = time.perf_counter()
        r = subprocess.run([ab, *c], env=env, capture_output=True, stdin=subprocess.DEVNULL, timeout=120)
        total += time.perf_counter() - t0
        outs.append((r.stdout + r.stderr).decode("utf-8", "replace").strip())
    return total, "\n".join(o for o in outs if o)


def measure_mixed(arms, env, runs, warm):
    for i in range(warm + runs):
        order = arms[i % len(arms):] + arms[:i % len(arms)]
        for a in order:
            if getattr(a, "chain", None):
                t, out = run_chain(a, env)
            else:
                t, out, _ = C.run_once(a, env)
            if a.cold is None:
                a.cold = t
            if i >= warm:
                a.times.append(t)
            a.out = out


def t_browser(ws, bk, ab, browser, env, rep, runs):
    site = ws / "site"
    C.make_site(site)
    port = C.free_port()
    srv = subprocess.Popen([bk, "serve", str(site), "--port", str(port)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    url = f"http://127.0.0.1:{port}/"
    for _ in range(200):
        try:
            urllib.request.urlopen(url, timeout=0.5).read()
            break
        except Exception:
            time.sleep(0.02)
    gurl = "http://127.0.0.1:5173/"
    counter = {"n": 0}

    def abenv(base):
        counter["n"] += 1
        prof = tempfile.mkdtemp(prefix="ab-prof-")
        return dict(base, AGENT_BROWSER_EXECUTABLE_PATH=browser, AGENT_BROWSER_SESSION=f"bench{os.getpid()}x{counter['n']}",
                    AGENT_BROWSER_PROFILE=prof, NO_COLOR="1")

    rows = []
    try:
        bdir, adir = ws / "shots-bykit", ws / "shots-ab"
        bdir.mkdir(exist_ok=True)
        adir.mkdir(exist_ok=True)
        steps, written = [["open", url]], ["open " + gurl]
        for theme in ("light", "dark"):
            steps.append(["set", "media", theme])
            written.append(f"set media {theme}")
            for w in (1280, 800):
                steps += [["set", "viewport", str(w), "900"], ["screenshot", "#card", str(adir / f"card-{theme}-{w}.png")]]
                written += [f"set viewport {w} 900", f"screenshot '#card' temp/card-{theme}-{w}.png"]
        steps.append(["close"])
        written.append("close")
        arms = [
            Arm("bykit shot URL (1 call)", T(f"bykit shot {gurl} --out temp/card.png --theme light,dark --size 1280x900,800x900 --selector '#card'"),
                [dict(cmd=[bk, "shot", url, "--out", str(bdir / "card.png"), "--theme", "light,dark", "--size", "1280x900,800x900", "--selector", "#card"])]),
            chain_arm(f"agent-browser ({len(steps)} calls)", ab, abenv, steps, written,
                      note="open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser"),
        ]
        measure_mixed(arms, env, runs, 1)
        cnt = {arms[0].name: len(list(bdir.glob("*.png"))), arms[1].name: len(list(adir.glob("*.png")))}
        rows += rep.table("Screenshot one element: 2 themes × 2 widths (4 PNGs)", arms, lambda a: f"{cnt[a.name]}/4 PNGs",
                          intro=f"{runs} timed runs after 1 warmup; both tools drive `{Path(browser).name}`.")

        steps = [["open", url], ["click", "#save"], ["get", "text", "body"], ["console"], ["errors"], ["close"]]
        written = ["open " + gurl, "click '#save'", "get text body", "console", "errors", "close"]
        arms = [
            Arm("bykit page (1 call)", T(f"bykit page {gurl} --click '#save' --text --console"),
                [dict(cmd=[bk, "page", url, "--click", "#save", "--text", "--console"])]),
            Arm("bykit page --session (2 calls)",
                T(f"bykit page --session s {gurl} --click '#save' --text --console") + T("bykit page --session s --close"),
                [dict(cmd=[bk, "page", "--session", "bench", url, "--click", "#save", "--text", "--console"]),
                 dict(cmd=[bk, "page", "--session", "bench", "--close"])],
                note="the first call starts the session browser, the second closes it"),
            chain_arm(f"agent-browser ({len(steps)} calls)", ab, abenv, steps, written),
            chain_arm("agent-browser read (1 call)", ab, abenv, [["read", url]], ["read " + gurl],
                      note="plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text"),
        ]
        measure_mixed(arms, env, runs, 1)
        facts = ["Bench fixture", "Settings", "Saved settings", "widget failed: missing token"]
        rows += rep.table("Probe a page: click, read text, collect console errors", arms,
                          lambda a: f"{sum(1 for x in facts if x in a.out) / len(facts):.0%}")

        # steady state: the page is already open in agent-browser's daemon and in a bykit session;
        # the two tools take turns on every run so machine load hits both alike
        e = abenv(env)
        subprocess.run([ab, "open", url], env=e, capture_output=True, stdin=subprocess.DEVNULL, timeout=120)
        sess = [bk, "page", "--session", "benchwarm"]
        subprocess.run(sess + [url], env=env, capture_output=True, stdin=subprocess.DEVNULL, timeout=120)
        calls = (("get text body", ["get", "text", "body"], sess + ["--text"]),
                 ("console", ["console"], sess + ["--console"]),
                 ("screenshot #card", ["screenshot", "#card", str(adir / "warm.png")],
                  [bk, "shot", "--session", "benchwarm", "--out", str(bdir / "warm.png"), "--selector", "#card"]))
        lat, warm_runs = {}, max(30, runs)
        try:
            for name, acmd, bcmd in calls:
                va, vb, bok = [], [], True
                for i in range(warm_runs + 2):
                    for who in (("a", "b") if i % 2 == 0 else ("b", "a")):
                        t0 = time.perf_counter()
                        if who == "a":
                            subprocess.run([ab, *acmd], env=e, capture_output=True, stdin=subprocess.DEVNULL, timeout=120)
                        else:
                            r = subprocess.run(bcmd, env=env, capture_output=True, stdin=subprocess.DEVNULL, timeout=120)
                            bok = bok and r.returncode == 0
                        dt = time.perf_counter() - t0
                        if i >= 2:
                            (va if who == "a" else vb).append(dt)
                lat[name] = (statistics.median(va), statistics.median(vb) if bok else None)
        finally:
            subprocess.run([ab, "close"], env=e, capture_output=True, stdin=subprocess.DEVNULL, timeout=60)
            subprocess.run(sess + ["--close"], env=env, capture_output=True, stdin=subprocess.DEVNULL, timeout=60)
        rep.p("\n#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)\n")
        rep.p(f"{warm_runs} runs per call after 2 warmups, the two tools alternating.\n")
        rep.p("| call | agent-browser median ms | bykit --session median ms |")
        rep.p("|---|---:|---:|")
        for k, (va, vb) in lat.items():
            rep.p(f"| {k} | {C.ms(va)} | {C.ms(vb) if vb is not None else '— (not supported by this bykit)'} |")
    finally:
        srv.kill()
    return rows


def unsupported(rep):
    rep.p("\n#### bykit tasks with no RTK or agent-browser equivalent\n")
    rep.p("| task | bykit | RTK | agent-browser |")
    rep.p("|---|---|---|---|")
    for task, cmd in [
        ("exact multi-file edits, all or nothing, EOL/BOM kept", "`edit`"),
        ("rename across files", "`replace --apply`"),
        ("one declaration by name", "`read --symbol Class.method`"),
        ("one JSON/YAML/TOML key, JSON edits", "`json FILE a.b`, `--set`"),
        ("locale files: missing keys, which files hold a key, add a key to N files", "`json --missing-in/--has/--set-each`"),
        ("read-only SQLite query, tables with row counts", "`sql`"),
        ("who holds a port, free it", "`port N --kill`"),
        ("static fixture server", "`serve DIR`"),
        ("PNG inspect / compare / crop", "`shot a.png --compare/--crop`"),
    ]:
        rep.p(f"| {task} | {cmd} | — | — |")
    rep.p("\n| task | RTK | bykit |\n|---|---|---|")
    for task, cmd, ours in [("100+ tool-specific filters: npm/pnpm, tsc, eslint, docker, kubectl, aws, gh, …", "`rtk <tool>`",
                             "`run -- CMD`: pytest and cargo test summaries, generic elsewhere"),
                            ("rewrites the agent's shell commands automatically through a hook", "`rtk init -g`",
                             "— (`bykit init` adds guidance to AGENTS.md / CLAUDE.md)"),
                            ("token savings history", "`rtk gain`", "`bykit stats` (calls and failures, no token estimate)")]:
        rep.p(f"| {task} | {cmd} | {ours} |")
    rep.p("\n| task | agent-browser | bykit |\n|---|---|---|")
    for task, cmd, ours in [("multi-step interaction kept in one live browser (fill, type, drag, tabs, auth state)", "session daemon",
                             "`page --session`: click, `--eval`, text and console on one kept tab; no fill/type/drag commands, one tab"),
                            ("accessibility snapshot with element refs", "`snapshot -i`", "—"),
                            ("network, traces, web vitals, PDF, recording", "various", "—")]:
        rep.p(f"| {task} | {cmd} | {ours} |")
    rep.p("\nbykit's `shot` starts a fresh browser per call; so does `page` unless `--session NAME` is given.")


# ------------------------------------------------------------------ main
def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--bykit")
    ap.add_argument("--rtk", required=True)
    ap.add_argument("--agent-browser", dest="ab", required=True)
    ap.add_argument("--browser", default=r"C:\Program Files\Google\Chrome\Application\chrome.exe")
    ap.add_argument("--scale", choices=["small", "large", "both"], default="both")
    ap.add_argument("--runs", type=int, default=15)
    ap.add_argument("--warmup", type=int, default=2)
    ap.add_argument("--browser-runs", type=int, default=5)
    ap.add_argument("--tests", type=int, default=300, help="tests in the generated pytest and cargo suites")
    ap.add_argument("--out")
    a = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    C.RG = C.which("rg")
    bk = R.find_bykit(a.bykit)
    state = tempfile.mkdtemp(prefix="rival-state-")
    env = R.make_env()
    env.update(RTK_DB_PATH=str(Path(state) / "rtk-history.db"), RTK_RECALL_DB=str(Path(state) / "rtk-recall.db"),
               RTK_TEE_DIR=state, RTK_CONFIG_DIR=state, RTK_AUDIT_DIR=state, RTK_TELEMETRY_DISABLED="1",
               BYKIT_BROWSER=a.browser, NO_COLOR="1",
               PATH=os.path.dirname(C.RG) + os.pathsep + os.environ.get("PATH", ""))
    v = lambda cmd: subprocess.run(cmd, capture_output=True, text=True, env=env).stdout.strip().split("\n")[0]
    rep = C.Report()
    commit = subprocess.run(["git", "-C", str(HERE.parent), "rev-parse", "--short", "HEAD"], capture_output=True, text=True).stdout.strip()
    if subprocess.run(["git", "-C", str(HERE.parent), "status", "--porcelain", "--untracked-files=no"], capture_output=True, text=True).stdout.strip():
        commit += " + uncommitted changes"
    rep.p("# bykit vs RTK and agent-browser: speed and tokens\n")
    rep.p(f"- {v([bk, '--version'])} (commit `{commit}`); {v([a.rtk, '--version'])}; agent-browser {v([a.ab, '--version']).split()[-1]}; "
          f"{v([C.RG, '--version'])}; browser `{a.browser}`")
    rep.p(f"- {platform.system()} {platform.release()}, {os.cpu_count()} logical CPUs; tokens: {tokens.LABEL}; "
          f"CLI rows: median of {a.runs} runs after {a.warmup} warmups, arms interleaved; browser rows: {a.browser_runs} runs")
    rep.p("- written tok = what the agent types (summed over every call); output tok = what it reads back")
    rep.p("- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run")
    rows = {}
    scales = ["small", "large"] if a.scale == "both" else [a.scale]
    for s in scales:
        sc = C.SCALES[s]
        ws = Path(tempfile.mkdtemp(prefix=f"rival-{s}-"))
        info = C.gen_workspace(ws, sc)
        rep.p(f"\n## Scale: {s}\n\n{sc['files']:,} source files, a {sc['methods']}-method class file, {sc['lines']:,}-line test output.")
        r = rows.setdefault(s, {})
        r["search"] = t_search(ws, info, bk, a.rtk, env, rep, a.runs, a.warmup)
        r["outline"] = t_outline(ws, info, bk, a.rtk, env, rep, a.runs, a.warmup, sc)
        r["json"] = t_json(ws, info, bk, a.rtk, env, rep, a.runs, a.warmup)
        r["diff"] = t_diff(ws, info, bk, a.rtk, env, rep, a.runs, a.warmup, sc)
        r["run"] = t_run_generic(ws, info, bk, a.rtk, env, rep, a.runs, a.warmup, sc)
        if s == scales[-1]:
            rep.p("\n## Real test runners\n")
            r["runners"] = t_runners(ws, bk, a.rtk, env, rep, max(5, a.runs // 2), 1, a.tests)
            rep.p("\n## Browser: bykit vs agent-browser\n")
            r["browser"] = t_browser(ws, bk, a.ab, a.browser, env, rep, a.browser_runs)
        shutil.rmtree(ws, ignore_errors=True)
    unsupported(rep)
    if a.out:
        Path(a.out).parent.mkdir(parents=True, exist_ok=True)
        Path(a.out).write_text(newline="", data="\n".join(rep.lines) + "\n", encoding="utf-8")
    shutil.rmtree(state, ignore_errors=True)


if __name__ == "__main__":
    main()
