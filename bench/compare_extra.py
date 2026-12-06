"""Run the supplementary Playwright CLI or tokf benchmark arms."""

import argparse
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import statistics
import sys

import benchenv as E
import compare as C
import compare_rivals as rivals
from publish_matrix import record
import run as R


def arm(name, command, shown, cwd, **checks):
    return C.Arm(name, C.T(shown), [dict(cmd=command, cwd=cwd)], **checks)


def measure(suite, workload, arms, env, runs, score, scale="single", warmup=1, expected_files=4):
    facts = {a: [] for a in arms}

    def once(a, env):
        result = C.run_once(a, env)
        if score:
            facts[a].append(int(score(result[1])))
        return result

    C.measure(arms, env, runs, warmup, once=once)
    for a in arms:
        result = {"arm": a.name}
        if a.skip:
            result["skipped"] = a.skip
        else:
            out = C.T(a.out)
            correct = C.percent(min(facts[a]), 100) if score else f"{min(a.found)}/{expected_files} files"
            result.update(written=a.written, output=out, total=a.written + out,
                          correct=correct, median=statistics.median(a.times),
                          p90=sorted(a.times)[max(0, round(0.9 * len(a.times)) - 1)],
                          cpu=statistics.fmean(a.cpus) if a.cpus else None,
                          peak_mb=statistics.median(a.peaks) / 2**20 if a.peaks else None)
        row = record(suite, workload, scale, result)
        row["samples"] = len(a.times)
        print(f"{workload}: {a.name} · {row['tokens']} tokens · {row['medianMs']} ms · {row['coverageLabel']}", flush=True)
        yield row


def check_facts(facts):
    return lambda text: 100 * sum(C.has(fact, text) for fact in facts) // len(facts)


def check_lines(groups):
    def evaluate(text):
        lines = text.lower().splitlines()
        found = sum(any(all(word.lower() in line for word in group) for line in lines) for group in groups)
        return 100 * found // len(groups)
    return evaluate


def playwright_rows(ws, bykit, cli, browser, env, runs):
    suite = "Playwright CLI (Windows)" if os.name == "nt" else "Playwright CLI"
    site = ws / "site"
    C.make_site(site)
    orders = site / "orders"
    orders.mkdir()
    for name, value in (("index.html", rivals.NET_PAGE), ("app.js", rivals.NET_JS), ("data.json", "[1]\n")):
        (orders / name).write_text(value, encoding="utf-8", newline="")
    config = ws / "playwright.json"
    config.write_text(json.dumps({"browser": {"launchOptions": {"executablePath": browser}}}), encoding="utf-8")
    server, url = C.start_site(bykit, site, env)
    browser_flags = ["--config=playwright.json", "--idle-timeout=120000"]
    prefix = [shutil.which("node"), cli, "-s=bench"]
    standard_url = "http://127.0.0.1:5173/"

    def pw_arm(page, actions, **checks):
        shown_steps = [["open", page, *browser_flags], *actions, ["close"]]
        count = sum(C.T(shlex.join(["playwright-cli", "-s=bench", *step])) for step in shown_steps)
        return C.Arm(f"playwright-cli ({len(shown_steps)} calls)", count,
                     [dict(cmd=[*prefix, *[part.replace(standard_url, url) for part in step]], cwd=ws)
                      for step in shown_steps], **checks)

    def bk_arm(subcommand, page, flags, **checks):
        return arm(f"bykit {subcommand} (1 call)", [bykit, subcommand, page.replace(standard_url, url), *flags],
                   shlex.join(["bykit", subcommand, page, *flags]), ws, **checks)

    try:
        (ws / "bk").mkdir()
        (ws / "pw").mkdir()
        shots = "async page => { for (const mode of ['light','dark']) { await page.emulateMedia({ colorScheme: mode }); for (const width of [1280,800]) { await page.setViewportSize({ width, height: 900 }); await page.locator('#card').screenshot({ path: `pw/card-${mode}-${width}.png` }); } } }"
        arms = [bk_arm("shot", standard_url, ["--out", "bk/card.png", "--theme", "light,dark", "--size", "1280x900,800x900", "--selector", "#card"], **C.png_checks(ws / "bk")),
                pw_arm(standard_url, [["run-code", shots]], **C.png_checks(ws / "pw"))]
        yield from measure(suite, "Screenshot one element: 2 themes × 2 widths", arms, env, runs, None)

        arms = [bk_arm("page", standard_url, ["--click", "#save", "--text", "--console"]),
                pw_arm(standard_url, [["click", "#save"], ["eval", "document.title + '\\n' + document.body.innerText"], ["console", "error"]])]
        yield from measure(suite, "Probe a page: click, text, console", arms, env, runs,
                           check_facts(["Bench fixture", "Settings", "Saved settings", "widget failed: missing token"]))

        ready = ["run-code", "async page => { await page.locator('[data-done]').waitFor(); }"]
        for workload, flags, step, facts in (
            ("Trace successful and failed requests", ["--network"], ["requests", "--static"],
             [("app.js",), ("data.json",), ("missing.json", "404")]),
            ("Accessibility tree of one form", ["--a11y=#filters"], ["snapshot", "#filters"],
             [("combobox", "Status"), ("button", "Apply", "disabled")]),
        ):
            page = standard_url + "orders/"
            arms = [bk_arm("page", page, ["--wait-for", "[data-done]", *flags]), pw_arm(page, [ready, step])]
            yield from measure(suite, workload, arms, env, runs, check_lines(facts))
    finally:
        E.run_capture([*prefix, "close"], 30, cwd=ws, env=env)
        C.stop(server)


def tokf_rows(ws, bykit, tokf, rtk, env, runs, suite):
    C.RG = shutil.which("rg")
    scale = C.SCALES["large"]
    C.gen_workspace(ws, scale)
    targets = C.change_files(ws, scale)
    facts = [re.compile(re.escape(Path(path).name)) for path in targets]
    workload = f"What changed? ({len(targets)} modified files)"
    arms = [arm("bykit diff", [bykit, "diff"], "bykit diff", ws),
            arm("git diff --stat", ["git", "diff", "--stat"], "git diff --stat", ws),
            arm("tokf run git diff --stat", [tokf, "run", "git", "diff", "--stat"], "tokf run git diff --stat", ws)]
    if rtk:
        arms.append(arm("rtk git diff", [rtk, "git", "diff"], "rtk git diff", ws))
    yield from measure(suite, workload, arms, env, runs, check_facts(facts), "large", 2)

    tests = ws / "pyproj"
    names, failures = rivals.make_pytest(tests, 300)
    commands = [("bykit run -- pytest", [bykit, "run", "--", "pytest"]),
                ("raw pytest", ["pytest"]), ("tokf run pytest", [tokf, "run", "pytest"])]
    if rtk:
        commands.append(("rtk pytest", [rtk, "pytest"]))
    arms = [arm(name, [*command, "-p", "no:cacheprovider"], name + " -p no:cacheprovider", tests)
            for name, command in commands]
    yield from measure(suite, "Real pytest suite (300 tests, 3 failing)", arms, env, runs,
                       check_facts(names + failures), warmup=2)


def small_tool_rows(ws, bykit, tools, env, runs):
    suite = "Specialized CLI tools (Windows)"
    C.RG = shutil.which("rg")
    scale = C.SCALES["small"]
    C.gen_workspace(ws, scale)

    yaml_path = ws / "config.yaml"
    original_yaml = C.YAML_FILE.encode("utf-8")
    expected_yaml = original_yaml.replace(b"  port: 8080 ", b"  port: 8443 ", 1)
    yaml_checks = {"before": lambda: yaml_path.write_bytes(original_yaml),
                   "check": lambda: int(yaml_path.read_bytes() == expected_yaml)}
    arms = [arm("bykit json --set", [bykit, "json", "config.yaml", "--set", "server.port=8443"],
                "bykit json config.yaml --set server.port=8443", ws, **yaml_checks),
            arm("yq -i", [tools["yq"], "-i", ".server.port = 8443", "config.yaml"],
                "yq -i '.server.port = 8443' config.yaml", ws, **yaml_checks)]
    yield from measure(suite, "Change a nested YAML value and preserve all other bytes", arms, env, runs, None,
                       warmup=2, expected_files=1)

    source = "src/engine.ts"
    member = f"method{scale['methods'] // 2}"
    lines = (ws / source).read_text(encoding="utf-8").splitlines()
    start = next(i for i, line in enumerate(lines) if f"async {member}(" in line)
    facts = [line.strip() for line in lines[start:start + 31] if line.strip()]
    rule = json.dumps({"id": "method-by-name", "language": "TypeScript",
                       "rule": {"kind": "method_definition", "has": {"field": "name", "regex": f"^{member}$"}}},
                      separators=(",", ":"))
    scan = ["scan", "--inline-rules", rule, "--json=compact", source]
    arms = [arm("bykit read --symbol", [bykit, "read", source, "--symbol", "Engine." + member],
                f"bykit read {source} --symbol Engine.{member}", ws),
            arm("ast-grep scan", [tools["ast-grep"], *scan], shlex.join(["ast-grep", *scan]), ws)]
    yield from measure(suite, "Read one complete TypeScript method by name", arms, env, runs, check_facts(facts), "small", 2)

    files = {path: path.read_bytes() for path in (ws / "src").rglob("*.tsx")}
    expected = {path: data.replace(b"useTranslation", b"useT") for path, data in files.items()}

    def restore():
        for path, data in files.items():
            path.write_bytes(data)

    checks = {"before": restore, "check": lambda: sum(path.read_bytes() == data for path, data in expected.items())}
    discovery = ["--type", "f", "--extension", "tsx", "--search-path", "src", "--exec-batch"]
    edit = ["--fixed-strings", "useTranslation", "useT"]
    command = ["fd", *discovery, "sd", *edit]
    actual = [tools["fd"], *discovery, tools["sd"], *edit]
    replace = ["replace", "useTranslation", "useT", "src/**/*.tsx", "--apply"]
    arms = [arm("bykit replace --apply", [bykit, *replace], shlex.join(["bykit", *replace]), ws, **checks),
            arm("fd + sd", actual, shlex.join(command), ws, **checks)]
    yield from measure(suite, "Replace a literal across 200 TypeScript JSX files", arms, env, runs,
                       None, "small", 2, expected_files=len(files))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bykit", required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--runs", type=int, default=5)
    modes = parser.add_mutually_exclusive_group(required=True)
    modes.add_argument("--playwright-cli")
    modes.add_argument("--tokf")
    modes.add_argument("--windows-tools", type=Path)
    parser.add_argument("--browser")
    parser.add_argument("--rtk")
    parser.add_argument("--suite", default="tokf")
    args = parser.parse_args()
    if args.runs < 1 or (args.playwright_cli and not args.browser):
        parser.error("Use at least one timed run and pass --browser with --playwright-cli")
    ws = Path(E.temp_dir("extra-rivals-"))
    env = R.make_env()
    env["XDG_CONFIG_HOME"] = str(ws / "config")
    env["XDG_DATA_HOME"] = str(ws / "data")
    env["XDG_CACHE_HOME"] = str(ws / "cache")
    if args.rtk:
        state = ws / "rtk-state"
        state.mkdir()
        env.update(RTK_DB_PATH=str(state / "rtk-history.db"), RTK_RECALL_DB=str(state / "rtk-recall.db"),
                   RTK_TEE_DIR=str(state), RTK_CONFIG_DIR=str(state), RTK_AUDIT_DIR=str(state),
                   RTK_TELEMETRY_DISABLED="1")
    versions = {}
    if args.playwright_cli:
        env["BYKIT_BROWSER"] = args.browser
        versions["playwright-cli"] = E.version([shutil.which("node"), args.playwright_cli, "--version"])
        rows = playwright_rows(ws, args.bykit, args.playwright_cli, args.browser, env, args.runs)
    elif args.tokf:
        versions["tokf"] = E.version([args.tokf, "--version"])
        rows = tokf_rows(ws, args.bykit, args.tokf, args.rtk, env, args.runs, args.suite)
    else:
        names = {"yq": "yq_windows_amd64.exe", "fd": "fd.exe", "sd": "sd.exe", "ast-grep": "ast-grep.exe"}
        tools = {name: str(next(args.windows_tools.rglob(filename))) for name, filename in names.items()}
        for name, executable in tools.items():
            versions[name] = E.version([executable, "--version"])
        versions["fd + sd"] = f"{versions['fd']} · {versions['sd']}"
        rows = small_tool_rows(ws, args.bykit, tools, env, args.runs)
    E.save_json(args.out, {"versions": versions, "process accounting": E.PROCESS_ACCOUNTING, "rows": list(rows)})


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main()
