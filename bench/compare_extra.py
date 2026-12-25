"""Run supplementary CLI and browser benchmarks."""

import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import statistics
import sys
import traceback

import ab
import benchenv as E
import compare as C
import compare_rivals as rivals
from publish_matrix import record
import run as R


def arm(name, command, shown, cwd, **checks):
    return C.Arm(name, C.T(shown), [dict(cmd=command, cwd=cwd)], **checks)


def measure(suite, workload, arms, env, runs, score, scale="single", warmup=1, expected_files=4,
            validation=None, previous=None):
    facts = {a: [] for a in arms}
    outputs = set()

    def once(a, env):
        result = C.run_once(a, env)
        if previous and a in (previous, arms[0]):
            outputs.add(result[1:])
        if score:
            facts[a].append(int(score(result[1])))
        return result

    # Opposite positions balance which Bykit build runs first as the order rotates.
    order = [*arms[:2], previous, *arms[2:]] if previous else arms
    C.measure(order, env, runs, warmup, once=once)
    if previous and (len(outputs) != 1 or any(
            a.skip or len(a.valid) != runs + warmup or not all(a.valid) for a in (previous, arms[0]))):
        raise ValueError(f"{workload} ({scale}): the Bykit builds did not return identical, correct results")
    for a in arms:
        result = {"arm": a.name}
        if a.skip:
            result["skipped"] = a.skip
        else:
            out = C.T(a.out)
            if validation:
                correct = f"{sum(a.valid)}/{len(a.valid)} runs"
            elif not score and any(a.exits):
                correct = "failed: nonzero exit"
            else:
                correct = C.percent(min(facts[a]), 100) if score else f"{min(a.found)}/{expected_files} files"
            result.update(written=a.written, output=out, total=a.written + out, validation=validation,
                          correct=correct, median=statistics.median(a.times),
                          p90=sorted(a.times)[max(0, round(0.9 * len(a.times)) - 1)],
                          cpu=statistics.fmean(a.cpus) if a.cpus else None,
                          peak_mb=statistics.median(a.peaks) / 2**20 if a.peaks else None,
                          raw=E.raw_samples(a))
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


PLAYWRIGHT = ("shot", "probe", "trace", "a11y")


def playwright_rows(ws, bykit, cli, browser, env, runs, only=PLAYWRIGHT):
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
        if "shot" in only:
            yield from measure(suite, "Screenshot one element: 2 themes × 2 widths", arms, env, runs, None)

        arms = [bk_arm("page", standard_url, ["--click", "#save", "--text", "--console"]),
                pw_arm(standard_url, [["click", "#save"], ["eval", "document.title + '\\n' + document.body.innerText"], ["console", "error"]])]
        if "probe" in only:
            yield from measure(suite, "Probe a page: click, text, console", arms, env, runs,
                               check_facts(["Bench fixture", "Settings", "Saved settings", "widget failed: missing token"]))

        ready = ["run-code", "async page => { await page.locator('[data-done]').waitFor(); }"]
        for name, workload, flags, step, facts in (
            ("trace", "Trace successful and failed requests", ["--network"], ["requests", "--static"],
             [("app.js",), ("data.json",), ("missing.json", "404")]),
            ("a11y", "Accessibility tree of one form", ["--a11y=#filters"], ["snapshot", "#filters"],
             [("combobox", "Status"), ("button", "Apply", "disabled")]),
        ):
            if name not in only:
                continue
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
    for workload, check, arms, validate in C.diff_cases(ws, targets, bykit, rtk, tokf):
        C.verify_diff(ws, bykit, arms, check, validate, names=True)
        yield from measure(suite, workload, arms, env, runs, None, "large", 2, validation=check)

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


def search_check(kind, expected):
    """Check the synthetic source tree without using any competitor as the oracle."""
    counts = Counter(path for path, _, _ in expected)
    target = {"source-lines": expected, "matching-files": counts.keys(), "matching-counts": counts.items()}[kind]
    target = sorted(target)

    def validate(output):
        lines = output.splitlines()
        grouped = lines and re.fullmatch(r"(?:(\d+) match(?:es)? in )?(\d+) files?, ~[\d,]+ chars", lines[0])
        if grouped:
            matches = None if kind == "matching-files" else str(len(expected))
            if grouped.groups() != (matches, str(len(counts))):
                return False
            lines.pop(0)
        found, current, pending = [], None, False
        for line in lines:
            if kind == "matching-files":
                found.append(C.norm_path(line))
            elif kind == "matching-counts":
                path, _, number = line.rpartition(":")
                if not number.strip().isdigit():
                    return False
                found.append((C.norm_path(path), int(number)))
            elif grouped:
                if ":" not in line:
                    if pending:
                        return False
                    current = C.norm_path(line)
                    pending = True
                    continue
                num, sep, source = line.partition(": ")
                if not current or not sep or not num.isdigit():
                    return False
                found.append((current, int(num), source))
                pending = False
            else:
                path, _, tail = line.partition(":")
                num, sep, source = tail.partition(":")
                if not sep or not num.isdigit():
                    return False
                found.append((C.norm_path(path), int(num), source))
        return not pending and sorted(found) == target
    return validate


def bgrep_rows(ws, bykit, bgrep, rg, env, runs, suite, before=None, paired=None):
    for scale, spec in C.SCALES.items():
        root = ws / scale
        C.gen_workspace(root, spec)
        pattern = r"export function C[0-9]*[37]\("
        regex = re.compile(pattern)
        literal, functions = [], []
        for path in (root / "src").rglob("*.tsx"):
            rel = path.relative_to(root).as_posix()
            for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                if "useTranslation" in line:
                    literal.append((rel, number, line))
                if regex.search(line):
                    functions.append((rel, number, line))
        for title, kind, needle, flags, flag, expected in [
            ("Matching lines (literal)", "source-lines", "useTranslation", [], "-n", literal),
            ("Matching lines (regex)", "source-lines", pattern, [], "-n", functions),
            ("Matching files", "matching-files", "useTranslation", ["--files"], "-l", literal),
            ("Matching line counts", "matching-counts", "useTranslation", ["--count"], "-c", literal),
        ]:
            validate = search_check(kind, expected)
            arms = []
            for label, exe, args in [
                ("bykit", bykit, ["find", needle, ".", *flags, "--all"]),
                ("rg", rg, [flag, needle, "."]),
                ("bgrep", bgrep, [flag, needle, "."]),
            ]:
                shown = shlex.join([label, *args])
                arms.append(arm(shown, [exe, *args], shown, root, validate=validate))
            previous = None
            if before:
                previous = arm("previous", [before, "find", needle, ".", *flags, "--all"],
                               arms[0].name, root, validate=validate)
            rows = list(measure(suite, title, arms, env, runs, None, scale, 2,
                                validation=kind, previous=previous))
            if previous:
                old, new = previous.times, arms[0].times
                delta = [round(t * 1000, 3) for t in ab.paired_difference(old, new)]
                rows[0].update(previousMedianMs=round(statistics.median(old) * 1000, 2),
                               pairedDeltaMs=delta)
                paired.append(dict(workload=title, scale=scale, identicalOutput=True,
                                   beforeCpuMs=round(statistics.fmean(previous.cpus) * 1000, 2)
                                   if len(previous.cpus) == runs else None,
                                   beforePeakMb=round(statistics.median(previous.peaks) / 2**20, 1)
                                   if len(previous.peaks) == runs else None,
                                   beforeMs=[round(t * 1000, 3) for t in old],
                                   afterMs=[round(t * 1000, 3) for t in new], pairedDeltaMs=delta))
            yield from rows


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
    body = lines[start:start + 30]
    rule = json.dumps({"id": "method-by-name", "language": "TypeScript",
                       "rule": {"kind": "method_definition", "has": {"field": "name", "regex": f"^{member}$"}}},
                      separators=(",", ":"))
    scan = ["scan", "--inline-rules", rule, "--json=compact", source]
    arms = [arm("bykit read --symbol", [bykit, "read", source, "--symbol", "Engine." + member],
                f"bykit read {source} --symbol Engine.{member}", ws),
            arm("ast-grep scan", [tools["ast-grep"], *scan], shlex.join(["ast-grep", *scan]), ws)]
    C.verify(arms, lambda out: C.contracts.exact_method(out, body))
    yield from measure(suite, "Read one complete TypeScript method by name", arms, env, runs, None, "small", 2, validation="method")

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
    modes.add_argument("--bgrep", type=Path, help="Blood bgrep executable")
    parser.add_argument("--before", type=Path, help="Pair the --bgrep searches with this earlier Bykit build")
    modes.add_argument("--windows-tools", type=Path)
    parser.add_argument("--browser")
    parser.add_argument("--only", help="comma-separated --playwright-cli workloads: " + ", ".join(PLAYWRIGHT))
    parser.add_argument("--rtk")
    parser.add_argument("--suite")
    args = parser.parse_args()
    if args.before and not args.bgrep:
        parser.error("--before requires --bgrep")
    if args.runs < 1 or (args.playwright_cli and not args.browser):
        parser.error("Use at least one timed run and pass --browser with --playwright-cli")
    args.bykit = str(Path(args.bykit).resolve(strict=True))
    E.set_candidate(args.bykit)
    ws = Path(E.temp_dir("extra-rivals-"))
    env = R.make_env()
    # Tool history must not become untracked input to the next diff.
    state_root = Path(env["XDG_STATE_HOME"])
    env["XDG_CONFIG_HOME"] = str(state_root / "config")
    env["XDG_DATA_HOME"] = str(state_root / "data")
    env["XDG_CACHE_HOME"] = str(state_root / "cache")
    if args.rtk:
        state = state_root / "rtk-state"
        state.mkdir()
        env.update(RTK_DB_PATH=str(state / "rtk-history.db"), RTK_RECALL_DB=str(state / "rtk-recall.db"),
                   RTK_TEE_DIR=str(state), RTK_CONFIG_DIR=str(state), RTK_AUDIT_DIR=str(state),
                   RTK_TELEMETRY_DISABLED="1")
    versions = {"bykit": E.version([args.bykit, "--version"])}
    if args.rtk:
        versions["rtk"] = E.version([args.rtk, "--version"])
    metadata = {}
    if args.bgrep:
        rg = C.which("rg")
        if not rg:
            parser.error("The bgrep comparison needs ripgrep")
        bgrep = str(args.bgrep.resolve(strict=True))
        bykit = str(Path(args.bykit).resolve(strict=True))
        versions.update(bgrep=E.version([bgrep, "--version"]), rg=E.version([rg, "--version"]))
        metadata["sha256"] = {key: hashlib.sha256(Path(exe).read_bytes()).hexdigest()
                              for key, exe in (("bykit", bykit), ("bgrep", bgrep), ("rg", rg))}
        env.pop("RIPGREP_CONFIG_PATH", None)
        if args.before:
            metadata["sha256"]["before"] = hashlib.sha256(args.before.read_bytes()).hexdigest()
            metadata["paired"] = []
        rows = bgrep_rows(ws, bykit, bgrep, rg, env, args.runs, args.suite or "bgrep",
                          str(args.before.resolve()) if args.before else None, metadata.get("paired"))
    elif args.playwright_cli:
        env["BYKIT_BROWSER"] = args.browser
        versions["playwright-cli"] = E.version([shutil.which("node"), args.playwright_cli, "--version"])
        only = args.only.split(",") if args.only else PLAYWRIGHT
        if set(only) - set(PLAYWRIGHT):
            parser.error("unknown workload in --only")
        rows = playwright_rows(ws, args.bykit, args.playwright_cli, args.browser, env, args.runs, only)
    elif args.tokf:
        versions["git"] = E.version(["git", "--version"])
        versions["tokf"] = E.version([args.tokf, "--version"])
        rows = tokf_rows(ws, args.bykit, args.tokf, args.rtk, env, args.runs, args.suite or "tokf")
    else:
        names = {"yq": "yq_windows_amd64.exe", "fd": "fd.exe", "sd": "sd.exe", "ast-grep": "ast-grep.exe"}
        tools = {name: str(next(args.windows_tools.rglob(filename))) for name, filename in names.items()}
        for name, executable in tools.items():
            versions[name] = E.version([executable, "--version"])
        versions["fd + sd"] = f"{versions['fd']} · {versions['sd']}"
        rows = small_tool_rows(ws, args.bykit, tools, env, args.runs)
    measured, failed = [], False
    try:
        for row in rows:
            measured.append(row)
    except Exception:  # what was measured before it is still written
        traceback.print_exc()
        failed = True
    C.contracts.audit(measured)
    E.save_json(args.out, {"versions": versions, **metadata, "process accounting": E.PROCESS_ACCOUNTING, "rows": measured})
    if failed:
        sys.exit("a workload failed")


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main()
