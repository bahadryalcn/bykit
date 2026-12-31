"""The parts of the job `interleaved` in refresh-benchmarks.yml.

    python bench/interleaved.py PART RUN
    python bench/interleaved.py --plan all|PLATFORM   # the job lists of the workflow
    python bench/interleaved.py --plan windows --parts 'fixtures|shot' --again
    python bench/interleaved.py --plan all --parts 'macos-probe=agents:probe,network:small' --again

Each part is a few calls of paired_run.py, and every call writes its own files,
so the artifacts of all parts fit in one folder. A part with an open p90 target
asks for 100 timed rounds. The others stop a slow command after two minutes.
The job sets REFERENCES, OUT, CHOSEN (its input `parts`) and, for the comparison tools, TOOLS.
"""

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

BENCH = Path(__file__).resolve().parent
ROOT = BENCH.parent
RUNS = (1, 2)
AGAIN = (3, 4)  # for parts measured again with the same build, so that no file name comes twice
HOSTS = {"linux": "ubuntu-latest", "macos": "macos-latest", "windows": "windows-latest"}
FULL = 100   # timed rounds that a p90 or p95 needs
SECONDS = 120  # for the other commands
PEAK = 12    # rounds of the Linux peak memory pass, at least 10 observations


def call(harness, only="", scale="", full=False, label="", runs=100, extra=(), settle=""):
    return dict(harness=harness, only=only, scale=scale, full=full, label=label or harness,
                runs=runs, extra=tuple(extra), settle=settle)


def usual(only, scale="", full=False, label="usual", settle=""):
    return call("usual", only, scale, full, label, settle=settle)


def agents(only, scale="", full=False, label="agents"):
    return call("agents", only, scale, full, label)


def playwright(only):
    return call("extra", only, label="playwright", full=True, extra=["playwright"])


BGREP = call("extra", label="bgrep", extra=["bgrep"])
TEXT = "floor,edit,config,find,outline,symbol,json,missing,set_each,sql"
CLI = "search,outline,json,diff,run"

# Every task of a harness is in exactly one part of a platform, apart from `replace`, one scale each.
PARTS = {
    "macos-usual-text": [usual(TEXT)],
    "macos-usual-tools": [usual("replace,diff,run,run_similar,wait"),
                          usual("port,serve", "small", True, "usual-full")],
    "macos-agents-cli": [agents(CLI), BGREP],
    "macos-agents-runners": [agents("runners", "small")],
    "macos-browser": [usual("browser", "small"), agents("browser", "small")],

    # The longest parts first: at most twenty jobs run at once. LOCAL has those that no job runs.
    "windows-replace": [usual("replace", "large", True, settle="0.2")],
    "windows-network": [agents("network", "small", True)],
    "windows-playwright-a": [playwright("shot,trace")],
    "windows-playwright-b": [playwright("probe,a11y")],
    # Four blocks. `run` and `setup` take half of the rounds, and their p95 needs 100 as well.
    "windows-fixtures": [call("fixtures", runs=51)],
    "windows-diff": [usual("edit,config,diff")],
    "windows-jest": [agents("jest", "small", True)],
    "windows-probe": [agents("probe", "small", True)],
    "windows-pytest": [agents("pytest,tsc,eslint", "small", True)],
    "windows-browser": [usual("browser", "small", True)],
    "windows-text": [usual("floor,find,outline,symbol,json,missing,set_each,sql,run,run_similar,serve,wait"),
                     usual("replace", "small", label="usual-replace"),
                     usual("port", "small", True, "usual-port")],
    "windows-cli": [agents(CLI)],
    "windows-shot": [agents("shot,warm", "small", True), BGREP, call("log", runs=None)],
    "windows-sessions": [call("sessions", runs=None)],
    "windows-special": [call("extra", label="special", full=True, extra=["special"])],
    "windows-vitest": [agents("vitest,cargo,tsrs", "small", True)],

    "linux-usual-full": [usual("replace", "large", True, "usual-replace"),
                         usual("port,browser", "small", True)],
    "linux-usual-rest": [usual(TEXT + ",diff,run,run_similar,serve,wait"),
                         usual("replace", "small", label="usual-replace"),
                         BGREP, call("extra", label="tokf", extra=["tokf"])],
    "linux-agents-a": [agents(CLI), agents("jest,eslint,cargo", "small", True, "agents-runners")],
    "linux-agents-b": [agents("vitest,pytest,tsc,tsrs", "small", True)],
    "linux-browser": [agents("shot,probe,warm", "small", True)],
    "linux-network": [agents("network", "small", True)],
}

# The two longest parts leave out the release that no target or kept value of their cases comes
# from (`since` in the last benchmark asset). Look again after each release.
UNUSED = {"windows-network": "v0.4.34", "windows-replace": "v0.4.33"}

# Too slow for a hosted runner: 800 files written 800 times took over 90 minutes there. The
# reference PC measures it. See "windows-replace" in release-guard.md.
LOCAL = {"windows-replace"}


def custom(text):
    """Parts named on the spot, `PLATFORM-NAME=HARNESS[:TASKS[:SCALE]]` with spaces between them.
    They take 100 rounds, for a p90 that only a slow host put over its limit."""
    found = {}
    for word in text.split():
        name, _, spec = word.partition("=")
        harness, only, scale = (*spec.split(":"), "", "")[:3]
        if name in PARTS or name.split("-")[0] not in HOSTS or harness not in ("usual", "agents", "log", "tokf"):
            sys.exit(f"Not a part: {word}")
        if harness == "tokf":
            found[name] = [call("extra", label="tokf", full=True, extra=["tokf"])]
            continue
        found[name] = [call(harness, only, scale, True, runs=None if harness == "log" else 100)]
    return found


def first(pattern, folder):
    found = sorted(path for path in Path(folder).rglob(pattern) if path.is_file())
    if not found:
        sys.exit(f"{pattern} not found in {folder}")
    return found[0]


def arguments(item, platform, tools, which=shutil.which):
    """What follows `--` for one call."""
    harness, windows = item["harness"], platform == "windows"
    found = []
    if harness in ("usual", "agents"):
        found += ["--new-modes"]
        if windows:
            chrome = r"C:\Program Files\Google\Chrome\Application\chrome.exe"
            found += ["--browser", chrome]
    if harness == "sessions":
        found += ["--browser", r"C:\Program Files\Google\Chrome\Application\chrome.exe"]
    if harness == "agents" and not windows:
        # Rival rows add nothing to a paired file. Windows runs without them.
        ab = first("agent-browser", tools / "node_modules" / "@agent-browser")
        ab.chmod(0o755)
        found += ["--rtk", which("rtk"), "--agent-browser", str(ab), "--browser-runs", "25"]
    kind = item["extra"][0] if item["extra"] else ""
    if kind == "bgrep":
        found += ["--bgrep", str(tools / ("bgrep.exe" if windows else "bgrep")), "--suite", "bgrep"]
    elif kind == "tokf":
        found += ["--rtk", which("rtk"), "--tokf", which("tokf"), "--suite", "tokf"]
    elif kind == "special":
        found += ["--windows-tools", str(tools / "small")]
    elif kind == "playwright":
        cli = tools / "node_modules" / "@playwright" / "cli" / "playwright-cli.js"
        found += ["--playwright-cli", str(cli), "--browser", r"C:\Program Files\Google\Chrome\Application\chrome.exe"]
    if item["only"]:
        found += ["--only", item["only"]]
    if item["scale"]:
        found += ["--scale", item["scale"]]
    return found


def command(item, part, run, references, tag, candidate, out, extra, peak=False):
    """(command line, environment changes) of one paired_run.py call."""
    platform = part.split("-")[0]
    name = f"{platform}-{item['label']}{'-peak' if peak else ''}-{part.removeprefix(platform + '-')}-{run}.json"
    cmd = [sys.executable, str(BENCH / "paired_run.py"), item["harness"], "--candidate", str(candidate), "--tag", tag,
           "--references", *(f"{old}={path}" for old, path in references.items()), "--output", str(Path(out) / name)]
    runs = PEAK if peak else item["runs"]
    if runs:
        cmd += ["--runs", str(runs)]
    if extra:
        cmd += ["--", *extra]
    env = {"BYKIT_BENCH_SECONDS": str(SECONDS)}
    if peak:  # see bench/benchenv.py: GNU time gives each command its own peak
        env.update(BYKIT_BENCH_ROUNDS=str(PEAK), BENCH_MAXRSS_WRAPPER="/usr/bin/time")
    elif item["full"]:
        env["BYKIT_BENCH_ROUNDS"] = str(FULL)
    if item["settle"]:
        env["BYKIT_BENCH_SETTLE"] = item["settle"]
    return cmd, env


def plan(platform, parts="", again=False, reports=False):
    """The matrices of the workflow. The Windows reports are made on the reference PC, not there.

    `parts` is an expression that names some of PARTS, or what custom() reads. `again` measures
    them with the build of an earlier run: no new build, and reports only on request."""
    hosts = [name for name in HOSTS if platform in ("all", name)]
    new = [] if again else hosts
    wanted = custom(parts) if "=" in parts else [
        part for part in PARTS if re.search(parts, part) and part not in LOCAL]
    chosen = [part for part in wanted if part.split("-")[0] in hosts]
    if not chosen:
        sys.exit(f"No part of {platform} matches {parts!r}")
    return {"builds": [{"platform": name, "os": HOSTS[name]} for name in new],
            "reports": [{"platform": name, "os": HOSTS[name]}
                        for name in (hosts if reports else new) if name != "windows"],
            "parts": chosen, "runs": list(AGAIN if again else RUNS)}


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    if argv[:1] == ["--plan"]:
        p = argparse.ArgumentParser()
        p.add_argument("--plan", choices=("all", *HOSTS), required=True)
        p.add_argument("--parts", default="", help="Only the parts that this expression matches, or new ones")
        p.add_argument("--again", action="store_true", help="With the build of an earlier run")
        p.add_argument("--reports", action="store_true", help="Also the Linux and macOS reports")
        args = p.parse_args(argv)
        for name, jobs in plan(args.plan, args.parts, args.again, args.reports).items():
            print(f"{name}={json.dumps(jobs)}")
        return
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parts = os.environ.get("CHOSEN", "")
    parts = {**PARTS, **(custom(parts) if "=" in parts else {})}
    p.add_argument("part", choices=parts)
    p.add_argument("run", type=int, choices=(*RUNS, *AGAIN))
    p.add_argument("--candidate", type=Path, help="Default: target/release/bykit")
    args = p.parse_args(argv)
    platform = args.part.split("-")[0]
    exe = ".exe" if platform == "windows" else ""
    candidate = (args.candidate or ROOT / "target" / "release" / f"bykit{exe}").resolve(strict=True)
    tag = "v" + subprocess.check_output([candidate, "--version"], text=True).split()[1]
    references = {old: (ROOT / "earlier" / old / f"bykit{exe}").resolve(strict=True)
                  for old in os.environ["REFERENCES"].split() if old != UNUSED.get(args.part)}
    tools = Path(os.environ.get("TOOLS", "")).resolve()
    out = Path(os.environ.get("OUT") or ROOT / "bench-out")
    base = dict(os.environ, PYTHONUTF8="1")
    if platform == "windows":  # as in refresh-windows.ps1: Git's grep, sed and bash come first
        base["PATH"] = os.path.join(os.environ["ProgramFiles"], "Git", "usr", "bin") + os.pathsep + base["PATH"]
    failed = []
    for item in parts[args.part]:
        for peak in (False, True) if platform == "linux" else (False,):
            cmd, env = command(item, args.part, args.run, references, tag, candidate, out,
                               arguments(item, platform, tools), peak)
            print("::group::" + item["label"] + (" peak" if peak else ""), flush=True)
            # One failed call does not cost the others of the part.
            if subprocess.run(cmd, cwd=ROOT, env=dict(base, **env)).returncode:
                failed.append(item["label"] + (" peak" if peak else ""))
            print("::endgroup::", flush=True)
    if failed:
        sys.exit("failed: " + ", ".join(failed))


if __name__ == "__main__":
    main()
