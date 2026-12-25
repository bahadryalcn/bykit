#!/usr/bin/env python3
"""bykit vs RTK (Rust Token Killer) and Vercel agent-browser: speed and tokens.

    python bench/compare_rivals.py [--rtk PATH/rtk] [--agent-browser PATH/agent-browser]
        [--browser PATH] [--label TEXT] [--scale small|large|both] [--runs N] [--out FILE.md] [--json FILE.json]

Uses the harness of compare.py (same generated workspace, timing, token counting and
correctness checks). RTK state (history, recall, tee, config) goes to a temp dir through
RTK_DB_PATH / RTK_RECALL_DB / RTK_TEE_DIR / RTK_CONFIG_DIR, with RTK_TELEMETRY_DISABLED=1.
agent-browser gets its own session, a temp profile and a temp AGENT_BROWSER_SOCKET_DIR (not in its
help; without it, files stay in ~/.agent-browser), and is closed after each run, also on errors.
Both browser tools drive the same installed browser (--browser, also passed to bykit as
BYKIT_BROWSER), so nothing is downloaded. The native agent-browser binary (in npm's platform
package, @agent-browser/cli-*/bin/) keeps its Node launcher out of the times.

A rival that is not given or cannot start keeps its rows, marked "skipped: ..." with the reason;
so do tools that are not installed and bykit features this binary does not have.
"""
import argparse
import importlib.util
import json
import os
import re
import shutil
import statistics
import sys
import sysconfig
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import benchenv as E  # noqa: E402
import compare as C  # noqa: E402
import run as R  # noqa: E402
import tokens  # noqa: E402

T = C.T
Arm = C.Arm
PY = sys.executable
SKIP = {}  # arm name prefix -> why that rival cannot run here


def rival_version(path, flag):
    """(version line, reason its arms are skipped)."""
    if not path:
        return None, f"{flag} not given"
    v = E.version([path, "--version"])
    return v, "" if v else f"{Path(path).name} --version does not run here"


def measure(arms, env, runs, warm, once=None, probed=()):
    for a in arms:
        a.skip = a.skip or next((why for rival, why in SKIP.items() if why and a.name.startswith(rival)), "")
    C.measure(arms, env, runs, warm, once, probed)


# ------------------------------------------------------------------ CLI tasks
def t_search(ws, info, bk, rtk, env, rep, runs, warm):
    pat = "useTranslation"
    arms = [
        Arm("bykit find (page 1)", T(f"bykit find {pat} ."), [dict(cmd=[bk, "find", pat, "."], cwd=ws)]),
        Arm("bykit find --all", T(f"bykit find {pat} . --all"), [dict(cmd=[bk, "find", pat, ".", "--all"], cwd=ws)]),
        Arm("rtk rg -n", T(f"rtk rg -n {pat} ."), [dict(cmd=[rtk, "rg", "-n", pat, "."], cwd=ws)], skip=C.need("rg")),
        Arm("rtk grep -rn", T(f"rtk grep -rn {pat} ."), [dict(cmd=[rtk, "grep", "-rn", pat, "."], cwd=ws)], skip=C.need("grep"),
            note="runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits"),
        Arm("rtk grep -rn (excl. node_modules)", T(f"rtk grep -rn {pat} . --exclude-dir=node_modules"),
            [dict(cmd=[rtk, "grep", "-rn", pat, ".", "--exclude-dir=node_modules"], cwd=ws)], skip=C.need("grep"),
            note="searches what bykit and rg search"),
        Arm("rg -n (no wrapper)", T(f"rg -n {pat} ."), [dict(cmd=[C.RG, "-n", pat, "."], cwd=ws)], skip=C.need("rg")),
    ]
    exp = info["exp_hits"]
    C.verify(arms, lambda out: C.exact_hits(out, exp))
    measure(arms, env, runs, warm)
    return rep.table(f"Search: every `{pat}` ({len(exp)} hits in {len({p for p, _ in exp})} files)", arms,
                     validation="hits")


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
    measure(arms, env, runs, warm)
    names = [f"method{m}" for m in range(sc["methods"])] + ["Engine"] + [f"helper{k}" for k in range(sc["methods"] // 5)]
    return rep.table(f"Understand a {n:,}-line file ({len(names)} declarations)", arms,
                     C.share([C.word(n) for n in names]))


def t_json(ws, info, bk, rtk, env, rep, runs, warm):
    arms = [
        Arm("bykit json package.json scripts", T("bykit json package.json scripts"), [dict(cmd=[bk, "json", "package.json", "scripts"], cwd=ws)]),
        Arm("rtk json package.json", T("rtk json package.json"), [dict(cmd=[rtk, "json", "package.json"], cwd=ws)],
            note="RTK has no key query: it prints the whole file compacted"),
        Arm("rtk json --keys-only", T("rtk json package.json --keys-only"), [dict(cmd=[rtk, "json", "package.json", "--keys-only"], cwd=ws)]),
    ]
    C.verify(arms, lambda out: C.contracts.exact_scripts(out, info["pkg"]["scripts"]))
    measure(arms, env, runs, warm)
    return rep.table("Read `scripts` from package.json", arms, validation="scripts")


def t_diff(ws, info, bk, rtk, env, rep, runs, warm, sc, names=False):
    return C.task_diff(ws, info, bk, env, rep, runs, warm, sc, rtk or "rtk", measure, names=names)


def generic_fixture(ws, n):
    fails = [n // 4, n // 2, (3 * n) // 4]
    msgs = {fails[0]: f"  AssertionError: expected {fails[0]} to equal {fails[0] + 1}",
            fails[1]: "  TypeError: Cannot read properties of undefined (reading 'id')",
            fails[2]: "  Error: Test timed out in 5000ms."}
    (ws / "fake_test.py").write_text(newline="", data="\n".join([
        "import sys", f"M={msgs!r}", f"for i in range({n}):", "    if i in M:",
        "        print(f'FAIL tests/unit/case_{i}.test.ts > handles input {i}')", "        print(M[i])",
        "    else:", "        print(f'  ok  tests/unit/case_{i}.test.ts > handles input {i} (3 ms)')",
        f"print('Tests  3 failed | {n - 3} passed ({n})')", "sys.exit(1)", ""]), encoding="utf-8")
    return msgs


def t_run_generic(ws, info, bk, rtk, env, rep, runs, warm, sc):
    n = sc["lines"]
    msgs = generic_fixture(ws, n)
    fails = list(msgs)
    arms = [
        Arm("bykit run --", T("bykit run -- python fake_test.py"), [dict(cmd=[bk, "run", "--", PY, "fake_test.py"], cwd=ws)]),
        Arm("rtk test", T("rtk test python fake_test.py"), [dict(cmd=[rtk, "test", PY, "fake_test.py"], cwd=ws)]),
        Arm("rtk err", T("rtk err python fake_test.py"), [dict(cmd=[rtk, "err", PY, "fake_test.py"], cwd=ws)]),
        Arm("rtk summary", T("rtk summary python fake_test.py"), [dict(cmd=[rtk, "summary", PY, "fake_test.py"], cwd=ws)]),
        Arm("raw output", T("python fake_test.py"), [dict(cmd=[PY, "fake_test.py"], cwd=ws)]),
    ]
    measure(arms, env, runs, warm)
    facts = [f"case_{i}.test.ts" for i in fails] + [m.strip() for m in msgs.values()] + [C.FAILED_3]
    return rep.table(f"Generic test output, not a known runner ({n:,} lines, 3 different failures)", arms, C.share(facts))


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
        ["off by one in case", "not subscriptable", "upstream timed out after 5000 ms", C.FAILED_3]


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
        [f"double is off in case {n // 4}", f"user id missing in case {n // 2}", "upstream timed out after 5000 ms", C.FAILED_3]


def other_pytest(env):
    """RTK starts `pytest` from PATH, the other arms start PY -m pytest: why that is not the same one, or ''."""
    exe = shutil.which("pytest", path=env["PATH"])
    if not exe:
        return "pytest is installed as a Python module, but its command is not on PATH"
    r = E.run_capture([exe, "-VV"], 60, env=env)  # "This is pytest version X, imported from FILE"
    ours = os.path.normcase(os.path.dirname(importlib.util.find_spec("pytest").origin))
    same = ours in os.path.normcase((r.stdout + r.stderr).decode("utf-8", "replace"))
    return "" if same else "the pytest command on PATH belongs to another Python than the other arms use"


# The tasks that --only can also name one by one.
PARTS = {"runners": ("pytest", "cargo", "jest", "tsrs", "tsc", "eslint", "vitest"),
         "browser": ("shot", "probe", "network", "warm")}


def every(name):
    return True


def t_runners(ws, bk, rtk, env, rep, runs, warm, n, want=every):
    rows = []
    if want("pytest"):
        pd = ws / "pyproj"
        names, facts = make_pytest(pd, n)
        no_pytest = "" if importlib.util.find_spec("pytest") else "pytest not installed"
        penv = dict(env, PATH=sysconfig.get_path("scripts") + os.pathsep + env.get("PATH", ""))
        arms = [
            Arm("bykit run -- pytest", T("bykit run -- python -m pytest"), [dict(cmd=[bk, "run", "--", PY, "-m", "pytest", "-p", "no:cacheprovider"], cwd=pd)], skip=no_pytest),
            Arm("rtk pytest", T("rtk pytest"), [dict(cmd=[rtk, "pytest", "-p", "no:cacheprovider"], cwd=pd)],
                skip=no_pytest or other_pytest(penv)),
            Arm("raw pytest", T("python -m pytest"), [dict(cmd=[PY, "-m", "pytest", "-p", "no:cacheprovider"], cwd=pd)], skip=no_pytest),
        ]
        measure(arms, penv, runs, warm)
        rows += rep.table(f"Real pytest suite ({n} tests, 3 failing)", arms, C.share(names + facts))
    if want("cargo"):
        cd = ws / "cargoproj"
        names, facts = make_cargo(cd, n)
        cenv = dict(env, CARGO_TARGET_DIR=str(cd / "target"), CARGO_TERM_COLOR="never")
        no_cargo = C.need("cargo")
        if not no_cargo:
            E.run_capture(["cargo", "test", "--no-run", "-q"], 600, cwd=cd, env=cenv)  # untimed build
        arms = [
            Arm("bykit run -- cargo test", T("bykit run -- cargo test"), [dict(cmd=[bk, "run", "--", "cargo", "test"], cwd=cd)], skip=no_cargo),
            Arm("rtk cargo test", T("rtk cargo test"), [dict(cmd=[rtk, "cargo", "test"], cwd=cd)], skip=no_cargo),
            Arm("raw cargo test", T("cargo test"), [dict(cmd=["cargo", "test"], cwd=cd)], skip=no_cargo),
        ]
        measure(arms, cenv, runs, warm)
        rows += rep.table(f"Real cargo test suite ({n} tests, 3 failing; build done beforehand)", arms, C.share(names + facts))
    rows += t_js_runners(ws, bk, rtk, env, rep, runs, warm, want)
    if want("jest"):
        rows += t_npm_jest(ws, bk, rtk, env, rep, runs, warm)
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
    # no total: tsc itself prints none when its output is piped
    return [f"mod{i}.ts" for i in bad] + [m for _, m in bad.values()]


def make_eslint(d, files=40):
    (d / "src").mkdir(parents=True, exist_ok=True)
    # the generated workspace above is "type": "module", which would break this CommonJS config
    (d / "package.json").write_text(newline="", encoding="utf-8", data='{"private": true, "type": "commonjs"}')
    (d / "eslint.config.js").write_text(newline="", encoding="utf-8", data=(
        'module.exports = [{ files: ["src/**/*.js"], languageOptions: { sourceType: "commonjs" },\n'
        '  rules: { "no-unused-vars": "error", eqeqeq: "error", "no-console": "warn" } }];\n'))
    bad = {files // 4: ("const unused = 1;", "no-unused-vars"),
           files // 2: ("module.exports = (a) => a == 1;", "eqeqeq"),
           (3 * files) // 4: ("console.log('debug');", "no-console")}
    for i in range(files):
        line = bad[i][0] if i in bad else f"module.exports.value{i} = {i};"
        (d / "src" / f"mod{i}.js").write_text(newline="", encoding="utf-8", data=line + "\n")
    return [f"mod{i}.js" for i in bad] + [rule for _, rule in bad.values()] \
        + [("3 problems", re.compile(r"\b2 errors\W+1 warnings?\b"))]  # RTK words the same total the second way


def make_vitest(d, files=30):
    d.mkdir(parents=True, exist_ok=True)
    bad = {files // 4: ("expect(1 + 1).toBe(3)", "expected 2 to be 3"),
           files // 2: ("expect({ id: 1 }).toEqual({ id: 2 })", "expected { id: 1 } to deeply equal { id: 2 }"),
           (3 * files) // 4: ("throw new Error('upstream timed out after 5000 ms')", "upstream timed out after 5000 ms")}
    for i in range(files):
        body = bad[i][0] if i in bad else f"expect({i}).toBe({i})"
        (d / f"case{i}.test.js").write_text(newline="", encoding="utf-8", data=f"test('case {i}', () => {{ {body}; }});\n")
    return [f"case{i}.test.js" for i in bad] + [m for _, m in bad.values()] + [C.FAILED_3]


JEST_LOG = HERE / "fixtures" / "jest" / "npm-test-jest-30.5.2.log"


def make_jest(d, script, files=30):
    d.mkdir(parents=True, exist_ok=True)
    (d / "package.json").write_text(newline="", encoding="utf-8", data=json.dumps(
        {"name": "jest-suite", "version": "1.0.0", "private": True, "scripts": {"test": script},
         "jest": {"cacheDirectory": "./.jest-cache", "watchman": False}}, indent=2) + "\n")
    bad = {files // 4: ("expect(1 + 1).toBe(3)", "Expected: 3"),
           files // 2: ("const user = undefined; expect(user.id).toBe(1)", "Cannot read properties of undefined (reading 'id')"),
           (3 * files) // 4: ("throw new Error('upstream timed out after 5000 ms')", "upstream timed out after 5000 ms")}
    for i in range(files):
        body = bad[i][0] if i in bad else f"expect({i}).toBe({i})"
        (d / f"case{i}.test.js").write_text(newline="", encoding="utf-8", data=f"test('case {i}', () => {{ {body}; }});\n")
    return [f"case{i}.test.js" for i in bad] + [m for _, m in bad.values()] + [C.FAILED_3]


def t_npm_jest(ws, bk, rtk, env, rep, runs, warm):
    """jest through `npm test`: real jest (PATH or $BENCH_JEST), else the recorded log replayed by npm."""
    jest = os.environ.get("BENCH_JEST") or shutil.which("jest")
    npm, d = shutil.which("npm"), ws / "jestproj"
    facts = make_jest(d, "jest" if jest else "node replay.cjs")
    jenv = dict(env, npm_config_update_notifier="false")
    if jest:
        jenv["PATH"] = str(Path(jest).parent) + os.pathsep + env.get("PATH", "")
        how = f"real jest {E.version([jest, '--version'], jenv) or '(version unknown)'}"
    else:
        shutil.copyfile(JEST_LOG, d / "jest.log")
        # jest reports on stderr and exits 1 when a test fails
        (d / "replay.cjs").write_text(newline="", encoding="utf-8", data=(
            "process.stderr.write(require('fs').readFileSync('jest.log'));process.exitCode=1;\n"))
        how = "jest is not installed: npm replays a recorded log of jest 30.5.2 on this same suite, so its times are not jest's"
    no_npm = C.need("npm", "node")
    arms = [
        Arm("bykit run -- npm test", T("bykit run -- npm test"), [dict(cmd=[bk, "run", "--", "npm", "test"], cwd=d)], skip=no_npm),
        Arm("rtk npm test", T("rtk npm test"), [dict(cmd=[rtk, "npm", "test"], cwd=d)], skip=no_npm),
        Arm("rtk test npm test", T("rtk test npm test"), [dict(cmd=[rtk, "test", "npm", "test"], cwd=d)], skip=no_npm),
        Arm("rtk jest", T("rtk jest"), [dict(cmd=[rtk, "jest"], cwd=d)], skip=no_npm if jest else "jest not installed"),
        Arm("raw npm test", T("npm test"), [dict(cmd=[npm, "test"], cwd=d)], skip=no_npm),
    ]
    measure(arms, jenv, runs, warm)
    if "3 failed" in arms[0].out and not re.search(r"(?m)^FAIL \S+ > ", arms[0].out):
        arms[0].note = "this bykit does not summarize jest behind npm test: it prints the generic digest"
    return rep.table("jest through `npm test`: 30 test files, 3 failing", arms, C.share(facts), intro=how + ".")


def t_js_runners(ws, bk, rtk, env, rep, runs, warm, want=every):
    """tsrs, tsc, ESLint and Vitest: real tools, only when installed (nothing is downloaded)."""
    rows, share = [], C.share
    tsc, eslint = shutil.which("tsc"), shutil.which("eslint")
    d = ws / "tscproj"
    facts = make_tsc(d)
    # RTK's tsc command runs a different compiler. Compare tsrs with its own raw output.
    tsrs = shutil.which("tsrs")
    if want("tsrs"):
        no = C.need("tsrs")
        arms = [
            Arm("bykit run -- tsrs", T("bykit run -- tsrs -p ."), [dict(cmd=[bk, "run", "--", "tsrs", "-p", "."], cwd=d)], skip=no),
            Arm("raw tsrs", T("tsrs -p ."), [dict(cmd=[tsrs, "-p", "."], cwd=d)], skip=no),
        ]
        measure(arms, env, runs, warm)
        rows += rep.table("TypeScript: tsrs on 40 files, 3 errors", arms, share(facts))
    if want("tsc"):
        no = C.need("tsc")
        arms = [
            Arm("bykit run -- tsc", T("bykit run -- tsc -p ."), [dict(cmd=[bk, "run", "--", "tsc", "-p", "."], cwd=d)], skip=no),
            Arm("rtk tsc", T("rtk tsc -p ."), [dict(cmd=[rtk, "tsc", "-p", "."], cwd=d)], skip=no),
            Arm("raw tsc", T("tsc -p ."), [dict(cmd=[tsc, "-p", "."], cwd=d)], skip=no),
        ]
        measure(arms, env, runs, warm)
        rows += rep.table("TypeScript: tsc on 40 files, 3 errors", arms, share(facts),
                          intro="Correct = every file and message. The total is not scored: tsc prints none when piped.")
    if want("eslint"):
        no = C.need("eslint")
        d = ws / "eslintproj"
        facts = make_eslint(d)
        arms = [
            Arm("bykit run -- eslint", T("bykit run -- eslint src"), [dict(cmd=[bk, "run", "--", "eslint", "src"], cwd=d)], skip=no),
            # the linter must be named: `rtk lint src` takes `src` for the linter and asks npm for a package called src
            Arm("rtk lint eslint", T("rtk lint eslint src"), [dict(cmd=[rtk, "lint", "eslint", "src"], cwd=d)], skip=no),
            Arm("raw eslint", T("eslint src"), [dict(cmd=[eslint, "src"], cwd=d)], skip=no),
        ]
        measure(arms, env, runs, warm)
        rows += rep.table("ESLint on 40 files, 2 errors and 1 warning", arms, share(facts))
    if want("vitest"):
        vitest = os.environ.get("BENCH_VITEST") or shutil.which("vitest")
        no = "" if vitest else "vitest not installed (PATH or BENCH_VITEST)"
        d = ws / "vitestproj"
        facts = make_vitest(d)
        args = ["run", "--globals", "--no-color"]
        venv = dict(env, PATH=str(Path(vitest).parent) + os.pathsep + env.get("PATH", "")) if vitest else env
        arms = [
            Arm("bykit run -- vitest", T("bykit run -- vitest run"), [dict(cmd=[bk, "run", "--", vitest, *args], cwd=d)], skip=no),
            Arm("rtk vitest", T("rtk vitest run"), [dict(cmd=[rtk, "vitest", *args], cwd=d)], skip=no,
                note="if RTK cannot parse this Vitest version's report it prints only a passthrough notice"),
            Arm("raw vitest", T("vitest run"), [dict(cmd=[vitest, *args], cwd=d)], skip=no),
        ]
        measure(arms, venv, runs, warm)
        rows += rep.table("Vitest: 30 test files, 3 failing", arms, share(facts))
    return rows


# ------------------------------------------------------------------ browser tasks
def chain_arm(name, ab, abenv_fn, cmds, written_cmds, note="", **kw):
    """agent-browser with one shell call per step and a fresh session per run."""
    a = Arm(name, sum(T("agent-browser " + c) for c in written_cmds), [], note=note, **kw)
    a.chain = (ab, abenv_fn, cmds)
    return a


def batch_arm(ab, abenv_fn, cmds, written_cmds, **kw):
    """The same steps as one `agent-browser batch` call: one argument per step."""
    def quoted(words):  # a batch step is split like a shell line, so a selector or path with spaces needs quotes
        return " ".join(f"'{w}'" if re.search(r"[\s\\]", w) else w for w in words)

    shown = " ".join('"' + c.replace('"', '\\"') + '"' for c in written_cmds)
    return chain_arm("agent-browser batch (1 call)", ab, abenv_fn, [["batch", *map(quoted, cmds)]], ["batch " + shown], **kw)


def run_chain(a, base_env):
    ab, abenv_fn, cmds = a.chain
    env = abenv_fn(base_env)
    outs, total, rc = [], 0.0, 0
    try:
        for c in cmds:
            t0 = time.perf_counter()
            r = E.run_capture([ab, *c], 120, env=env)
            total += time.perf_counter() - t0
            outs.append((r.stdout + r.stderr).decode("utf-8", "replace").strip())
            rc = rc or r.returncode
    finally:  # untimed: an error must not leave the browser open, and `read` leaves its daemon running
        if rc or cmds[-1][-1] != "close" or len(outs) < len(cmds):  # a batch ends with "close" too
            with E.untracked():
                E.run_capture([ab, "close"], 60, env=env)
    return total, "\n".join(o for o in outs if o), rc


def measure_mixed(arms, env, runs, warm, probed=()):
    measure(arms, env, runs, warm, lambda a, e: run_chain(a, e) if getattr(a, "chain", None) else C.run_once(a, e), probed)


NET_PAGE = """<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Orders</title>
<link rel="icon" href="data:,"><script src="app.js" defer></script></head>
<body><nav aria-label="Main"><a href="#orders">All orders</a></nav>
<main><h1>Orders</h1><form id="filters"><label>Status <select><option>open</option></select></label>
<button type="button" disabled>Apply</button></form><p role="status" id="state">loading</p></main></body></html>
"""
NET_JS = """addEventListener('load', async () => {
  await fetch('data.json'); await fetch('missing.json');
  const state = document.getElementById('state'); state.textContent = 'ready'; state.dataset.done = '1';
});
"""


def lines_with(*groups):
    """Share of groups for which one output line holds every word (case-insensitive)."""
    def cov(a):
        lines = [ln.lower() for ln in a.out.splitlines()]
        return C.percent(sum(any(all(w.lower() in ln for w in g) for ln in lines) for g in groups), len(groups))
    return cov


def t_network_a11y(site, url, bk, ab, abenv, env, rep, runs):
    """page --network and --a11y against agent-browser's `network requests` and `snapshot`."""
    d = site / "orders"
    d.mkdir(exist_ok=True)
    for name, text in (("index.html", NET_PAGE), ("app.js", NET_JS), ("data.json", "[1]\n")):
        (d / name).write_text(text, encoding="utf-8", newline="")
    url, gurl = url + "orders/", "http://127.0.0.1:5173/orders/"
    ready = "[data-done]"
    rows = []
    for title, flag, shown, ab_steps, facts, note in (
            ("Network: which requests did the page make, and which failed?", ["--network"], "--network",
             [(["network", "requests"], "network requests")],
             [("app.js",), ("data.json",), ("missing.json", "404")], ""),
            ("Accessibility tree of the whole page", ["--a11y"], "--a11y", [(["snapshot"], "snapshot")],
             [("link", "All orders"), ("heading", "Orders"), ("combobox", "Status"), ("button", "Apply", "disabled")], ""),
            ("Accessibility tree of one form", ["--a11y=#filters"], "--a11y='#filters'", [(["snapshot", "-s", "#filters"], "snapshot -s '#filters'")],
             [("combobox", "Status"), ("button", "Apply", "disabled")], "")):
        cmd = [bk, "page", url, "--wait-for", ready, *flag]
        steps = [(["open", url], "open " + gurl), (["wait", ready], f"wait '{ready}'"), *ab_steps, (["close"], "close")]
        arms = [Arm("bykit page (1 call)", T(f"bykit page {gurl} --wait-for '{ready}' {shown}"), [dict(cmd=cmd)],
                    skip=E.missing_feature(cmd, env), note=note),
                chain_arm(f"agent-browser ({len(steps)} calls)", ab, abenv, [c for c, _ in steps], [w for _, w in steps]),
                batch_arm(ab, abenv, [c for c, _ in steps], [w for _, w in steps])]
        measure_mixed(arms, env, runs, 1, probed=arms[:1])
        rows += rep.table(title, arms, lines_with(*facts))
    return rows


WARM_PAUSE = 0.25  # seconds before each round of the calls to an open page


def own_session(cmd, tag):
    """The same call for the session of one earlier build. A session name takes no dots."""
    return [f"benchwarm-{tag.replace('.', '-')}" if tag and part == "benchwarm" else part for part in cmd]


def t_browser(ws, bk, ab, browser, env, rep, runs, want=every):
    if not browser:
        why = "no Chromium-family browser found"
        rep.p(f"\nEvery browser row (screenshot, page probe, network, accessibility, per-call latency): skipped: {why}.")
        return [dict(arm="all browser rows", skipped="skipped: " + why)]
    site = ws / "site"
    C.make_site(site)
    gurl = "http://127.0.0.1:5173/"
    counter = {"n": 0}
    profiles = E.temp_dir("ab-prof-", browser=True)  # removed at exit, after its browsers are gone
    sockets = E.temp_dir("ab-", browser=True)

    def abenv(base):
        counter["n"] += 1
        return dict(base, AGENT_BROWSER_EXECUTABLE_PATH=browser, AGENT_BROWSER_SESSION=f"bench{os.getpid()}x{counter['n']}",
                    AGENT_BROWSER_PROFILE=os.path.join(profiles, str(counter["n"])), AGENT_BROWSER_SOCKET_DIR=sockets,
                    AGENT_BROWSER_IDLE_TIMEOUT_MS="300000", AGENT_BROWSER_NO_VERSION_CHECK="1", NO_COLOR="1")

    rows = []
    srv, url = C.start_site(bk, site, env)
    try:
        bdir, adir = ws / "shots-bykit", ws / "shots-ab"
        bdir.mkdir(exist_ok=True)
        adir.mkdir(exist_ok=True)
        if want("shot"):
            steps, written = [["open", url]], ["open " + gurl]
            for theme in ("light", "dark"):
                steps.append(["set", "media", theme])
                written.append(f"set media {theme}")
                for w in (1280, 800):
                    steps += [["set", "viewport", str(w), "900"], ["screenshot", "#card", (adir / f"card-{theme}-{w}.png").as_posix()]]
                    written += [f"set viewport {w} 900", f"screenshot '#card' temp/card-{theme}-{w}.png"]
            steps.append(["close"])
            written.append("close")
            checks = C.png_checks(adir)
            arms = [
                Arm("bykit shot URL (1 call)", T(f"bykit shot {gurl} --out temp/card.png --theme light,dark --size 1280x900,800x900 --selector '#card'"),
                    [dict(cmd=[bk, "shot", url, "--out", str(bdir / "card.png"), "--theme", "light,dark", "--size", "1280x900,800x900", "--selector", "#card"])], **C.png_checks(bdir)),
                chain_arm(f"agent-browser ({len(steps)} calls)", ab, abenv, steps, written,
                          note="open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser", **checks),
                batch_arm(ab, abenv, steps, written, **checks),
            ]
            measure_mixed(arms, env, runs, 1)
            rows += rep.table("Screenshot one element: 2 themes × 2 widths (4 PNGs)", arms, lambda a: f"{min(a.found)}/4 PNGs",
                              intro=f"{runs} timed runs after 1 warmup; both tools drive `{Path(browser).name}`. Old PNGs are "
                                    "deleted before every run; correct = the worst run.")

        if want("probe"):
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
                batch_arm(ab, abenv, steps, written),
                chain_arm("agent-browser read (1 call)", ab, abenv, [["read", url]], ["read " + gurl],
                          note="plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text"),
            ]
            measure_mixed(arms, env, runs, 1)
            facts = ["Bench fixture", "Settings", "Saved settings", "widget failed: missing token"]
            rows += rep.table("Probe a page: click, read text, collect console errors", arms, C.share(facts))

        if want("network"):
            rows += t_network_a11y(site, url, bk, ab, abenv, env, rep, runs)
        if not want("warm"):
            return rows

        # steady state: the page is already open in agent-browser's daemon and in a bykit session;
        # the two tools take turns on every run so machine load hits both alike
        e, ab_skip = abenv(env), SKIP.get("agent-browser", "")
        sess = [bk, "page", "--session", "benchwarm"]
        calls = (("get text body", ["get", "text", "body"], sess + ["--text"]),
                 ("console", ["console"], sess + ["--console"]),
                 ("screenshot #card", ["screenshot", "#card", str(adir / "warm.png")],
                  [bk, "shot", "--session", "benchwarm", "--out", str(bdir / "warm.png"), "--selector", "#card"]))
        lat, warm_runs, samples = {}, max(30, runs), {}
        # Every build keeps its own session open (see E.REFERENCES).
        own = own_session
        try:
            if not ab_skip:
                E.run_capture([ab, "open", url], 120, env=e)
            for tag in (None, *E.REFERENCES):
                with E.build(E.REFERENCES.get(tag)):
                    E.run_capture(own(sess, tag) + [url], 120, env=env)
            for name, acmd, bcmd in calls:
                va, vb, ok = [], [], {"a": True, "b": True}
                earlier = {tag: [] for tag in E.REFERENCES}
                for i in range(warm_runs + 2):
                    # The order turns around, so the last session of a round is the first of the next. A
                    # screenshot right after one of the same session waits a frame (17 ms) longer.
                    time.sleep(WARM_PAUSE)
                    for who in (("a", "b", *E.REFERENCES) if i % 2 == 0 else (*reversed(E.REFERENCES), "b", "a")):
                        if (who == "a" and ab_skip) or (who not in ok and who not in earlier):
                            continue
                        cmd, cmd_env = ([ab, *acmd], e) if who == "a" else (own(bcmd, who if who in earlier else None), env)
                        with E.build(E.REFERENCES.get(who)):
                            t0 = time.perf_counter()
                            r = E.run_capture(cmd, 120, env=cmd_env)
                            dt = time.perf_counter() - t0
                        if who in earlier:
                            if r.returncode:
                                del earlier[who]
                            elif i >= 2:
                                earlier[who].append(dt)
                            continue
                        ok[who] = ok[who] and r.returncode == 0
                        if i >= 2:
                            (va if who == "a" else vb).append(dt)
                failed = "failed (a call did not exit 0)"
                lat[name] = ("skipped: " + ab_skip if ab_skip else statistics.median(va) if ok["a"] else failed,
                             statistics.median(vb) if ok["b"] else failed)
                if ok["b"] and os.environ.get("BYKIT_BENCH_SAMPLES") == "1":
                    samples[name] = E.samples(vb, [], [])
                    if E.REFERENCES:
                        samples[name]["builds"] = {tag: E.samples(v, [], []) for tag, v in earlier.items()}
        finally:
            try:
                if not ab_skip:
                    E.run_capture([ab, "close"], 60, env=e)
            finally:
                for tag in (None, *E.REFERENCES):
                    with E.build(E.REFERENCES.get(tag)):
                        E.run_capture(own(sess, tag) + ["--close"], 60, env=env)
                E.wait_gone("__session-watch bench")
        rep.title("Per-call latency once the page is open (agent-browser daemon / bykit session warm)",
                  f"{warm_runs} runs per call after 2 warmups, the two tools alternating.")
        rep.p("| call | agent-browser median ms | bykit --session median ms |")
        rep.p("|---|---:|---:|")
        cell = lambda v: v if isinstance(v, str) else C.ms(v)
        for k, (va, vb) in lat.items():
            rep.p(f"| {k} | {cell(va)} | {cell(vb)} |")
            rows.append(dict(call=k, agent_browser=va, bykit=vb, **({"raw": samples[k]} if k in samples else {})))
    finally:
        C.stop(srv)
    return rows


def unsupported(rep):
    """Written by hand from each tool's help (RTK 1.2.1, agent-browser 0.45.0): nothing here is measured."""
    rep.title("Tasks only one side has a command for", "From each tool's help, not measured; — = no command for it.")
    rep.p("| task | bykit | RTK | agent-browser |")
    rep.p("|---|---|---|---|")
    for task, cmd, rtk, ab in [
        ("exact multi-file edits, all or nothing, EOL/BOM kept", "`edit`", "—", "—"),
        ("rename across files", "`replace --apply`", "—", "—"),
        ("one declaration by name", "`read --symbol Class.method`", "—", "—"),
        ("one JSON/YAML/TOML key, edits of one value", "`json FILE a.b`, `--set` (YAML/TOML edits: see compare.py)",
         "`rtk json` prints the whole JSON file (measured above)", "—"),
        ("locale files: missing keys, which files hold a key, add a key to N files", "`json --missing-in/--has/--set-each`", "—", "—"),
        ("read-only SQLite query, tables with row counts", "`sql`", "—", "—"),
        ("who holds a port, free it", "`port N --kill`", "—", "—"),
        ("static fixture server", "`serve DIR`", "—", "—"),
        ("compare a screenshot with an older one", "`shot a.png --compare`", "—", "`diff screenshot --baseline`"),
        ("inspect or crop a PNG file", "`shot a.png`, `--crop`", "—", "—"),
        ("filters for 100+ tools: npm/pnpm, tsc, eslint, docker, kubectl, aws, gh, …",
         "`run -- CMD`: summaries for selected runners, linters and builds, plus a generic digest",
         "`rtk <tool>`", "—"),
        ("rewrites the agent's shell commands automatically through a hook",
         "`bykit hook install` (opt-in Claude Code Bash hook)", "`rtk init -g`", "—"),
        ("token savings history", "— (`bykit stats` counts calls and failures)", "`rtk gain`", "—"),
        ("several steps in one browser call", "one `page` call: actions in the order given, then every output asked for", "—", "`batch`, in any order (measured above)"),
        ("a browser kept open between calls", "`page --session`", "—", "session daemon, the default"),
        ("element references for later clicks", "`page --session … --a11y` and `--click-ref`", "—", "`snapshot`"),
        ("mocked requests, HAR files", "—", "—", "`network`"),
        ("traces, web vitals, PDF, recording", "—", "—", "various"),
    ]:
        rep.p(f"| {task} | {cmd} | {rtk} | {ab} |")
    rep.p("\nbykit's `shot` and `page` start a fresh browser per call unless `--session NAME` is given.")


# ------------------------------------------------------------------ main
def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--bykit")
    ap.add_argument("--rtk", help="RTK binary (without it, its rows are skipped)")
    ap.add_argument("--agent-browser", dest="ab", help="agent-browser binary (without it, its rows are skipped)")
    ap.add_argument("--browser", help="Chromium-family browser for both tools (default: Chrome in Program Files on "
                                      "Windows when installed, else the first browser found)")
    ap.add_argument("--label", default="", help="text shown above every table")
    ap.add_argument("--scale", choices=["small", "large", "both"], default="both")
    ap.add_argument("--runs", type=int, default=15)
    ap.add_argument("--warmup", type=int, default=2)
    ap.add_argument("--new-modes", action="store_true", help="Include Bykit diff --name-only")
    ap.add_argument("--browser-runs", type=int, default=5)
    ap.add_argument("--tests", type=int, default=300, help="tests in the generated pytest and cargo suites")
    ap.add_argument("--out", help="write the markdown report here")
    ap.add_argument("--json", help="write raw rows here")
    ap.add_argument("--only", help="comma-separated tasks to run: search, outline, json, diff, run, runners, browser; "
                                   "or parts of the last two: pytest, cargo, jest, tsrs, tsc, eslint, vitest, shot, "
                                   "probe, network, warm; default: all")
    a = ap.parse_args()
    only = set(a.only.split(",")) if a.only else None
    if only and only - {"search", "outline", "json", "diff", "run", *PARTS["runners"], *PARTS["browser"], *PARTS}:
        ap.error("unknown task in --only")
    want = lambda task: only is None or task in only or any(task == g and only & set(names) for g, names in PARTS.items())
    # A part of a group, or every part when the group itself was asked for.
    part = lambda group: lambda name: only is None or group in only or name in only
    sys.stdout.reconfigure(encoding="utf-8")
    E.check_python()
    E.exit_on_signals()
    if not a.browser:
        chrome = r"C:\Program Files\Google\Chrome\Application\chrome.exe"
        a.browser = chrome if E.WIN and Path(chrome).is_file() else E.find_browser()
    C.RG = C.which("rg")
    bk = R.find_bykit(a.bykit)
    E.set_candidate(bk)
    state = E.temp_dir("rival-state-")
    env = R.make_env()
    rtk_version, SKIP["rtk"] = rival_version(a.rtk, "--rtk")
    ab_version, SKIP["agent-browser"] = rival_version(a.ab, "--agent-browser")
    env.update(RTK_DB_PATH=str(Path(state) / "rtk-history.db"), RTK_RECALL_DB=str(Path(state) / "rtk-recall.db"),
               RTK_TEE_DIR=state, RTK_CONFIG_DIR=state, RTK_AUDIT_DIR=state, RTK_TELEMETRY_DISABLED="1",
               NO_COLOR="1")
    if a.browser:
        env["BYKIT_BROWSER"] = a.browser
    if C.RG:
        env["PATH"] = os.path.dirname(C.RG) + os.pathsep + os.environ.get("PATH", "")
    rep = C.Report(a.label)
    info_env = E.environment(bk, C.RG, a.label, rtk=rtk_version, **{"agent-browser": ab_version},
                             browser=E.browser_version(a.browser))
    rep.p("# bykit vs RTK and agent-browser: speed and tokens\n")
    rep.environment(info_env)
    rep.p(f"- tokens: {tokens.LABEL}; CLI rows: median of {a.runs} runs after {a.warmup} warmups, arms interleaved; browser rows: {a.browser_runs} runs")
    rep.p("- written tok = what the agent types (summed over every call); output tok = what it reads back")
    rep.p("- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run")
    rows = {"environment": info_env}
    scales = ["small", "large"] if a.scale == "both" else [a.scale]
    for s in scales:
        sc = C.SCALES[s]
        ws = Path(E.temp_dir(f"rival-{s}-"))
        info = C.gen_workspace(ws, sc)
        rep.p(f"\n## Scale: {s}\n\n{sc['files']:,} source files, a {sc['methods']}-method class file, {sc['lines']:,}-line test output.")
        r = rows.setdefault(s, {})
        if want("search"):
            C.keep(r, "search", C.attempt(rep, "search", t_search, ws, info, bk, a.rtk, env, rep, a.runs, a.warmup))
        if want("outline"):
            C.keep(r, "outline", C.attempt(rep, "outline", t_outline, ws, info, bk, a.rtk, env, rep, a.runs, a.warmup, sc))
        if want("json"):
            C.keep(r, "json", C.attempt(rep, "json", t_json, ws, info, bk, a.rtk, env, rep, a.runs, a.warmup))
        if want("diff"):
            C.keep(r, "diff", C.attempt(rep, "diff", t_diff, ws, info, bk, a.rtk, env, rep, a.runs, a.warmup, sc, names=a.new_modes))
        if want("run"):
            C.keep(r, "run", C.attempt(rep, "run", t_run_generic, ws, info, bk, a.rtk, env, rep, a.runs, a.warmup, sc))
        if s == scales[-1]:
            if want("runners"):
                rep.p("\n## Real test runners\n")
                C.keep(r, "runners", C.attempt(rep, "runners", t_runners, ws, bk, a.rtk, env, rep, max(5, a.runs // 2), 1,
                                               a.tests, part("runners")))
            if want("browser"):
                rep.p("\n## Browser: bykit vs agent-browser\n")
                C.keep(r, "browser", C.attempt(rep, "browser", t_browser, ws, bk, a.ab, a.browser, env, rep,
                                               a.browser_runs, part("browser")))
        E.remove_tree(ws)
    unsupported(rep)
    if a.out:
        rep.save(a.out)
    if a.json:
        E.save_json(a.json, rows)
    if C.FAILED:
        sys.exit("failed tasks: " + ", ".join(C.FAILED))


if __name__ == "__main__":
    main()
