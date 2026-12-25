"""One isolated Codex CLI trial. Only --live spends model quota.

Run each task with no binary, the reference binary and the candidate. Keep every
trial, including retries and wrong answers. No provider billing assumptions.
"""

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from contextlib import contextmanager
from pathlib import Path
from uuid import uuid4

from ai_release_gate import _build_template, fixture_hashes

COMMON_GUIDANCE = (
    "Use only the local synthetic fixture. Do not access the network. "
    "Return bare JSON without Markdown fences."
    + (
        " PowerShell: use single-quoted here-strings for scripts with nested quotes."
        if os.name == "nt"
        else ""
    )
)

PROMPTS = {
    "lookup": 'Read config/pricing.json. Return only JSON with keys "shippingThreshold" '
    'and "proDiscountCap" containing the integer free shipping threshold in cents '
    "and the pro discount cap in percent. Do not modify files.",
    "trace": "Investigate computeTax in src. Identify the file that defines it, the function "
    "in src/pricing.js that calls it, the identifier passed for its amount, and the "
    "result in cents when called directly with 10000, EU and taxExempt=true. "
    'Return only JSON with keys "file","caller","amount","actual". Do not modify files.',
    "repair": "Fix tax in src/pricing.js and src/tax.js. Tax-exempt orders should pay zero tax, "
    "and taxable orders must be taxed on the discounted subtotal. Preserve other behavior. "
    "Change only these two source files. Run node --test --test-isolation=none test/tax.test.js to verify. "
    'Return only JSON {"fixed":true} if tests pass.',
}
# Keep the original three-task comparison reproducible. The expanded suite
# uses the same repository and the same verification rules in both arms.
SCENARIOS = {
    **PROMPTS,
    "files": "Read config/worker.toml, config/tiers.yaml and src/banner.js. Return only JSON "
    'with keys "maxAttempts", "backoffMs", "scaleSeats" (maximum seats for the scale tier) '
    'and "channel" (the release channel). Do not modify files.',
    "symbol": "In src/analytics_5.js, inspect metric_5_113. Return only JSON with integer keys "
    '"multiplier", "modulus" and "result" (its return value for input 19). Do not modify files.',
    "count": "Search all JavaScript files under src recursively. Count distinct files containing the "
    "literal X-Legacy-Tax-Mode, and count function declarations with names starting metric_ "
    'across all files. Return only JSON with integer keys "headerFiles" and "metricFunctions". '
    "Do not modify files.",
    "log": 'Check logs/worker.log for ERROR entries. Return only JSON with keys "errors" (count), '
    '"orders" (array of all affected order IDs in file order), and "shippingFee" '
    "(fee_cents from the shipping overcharge). Do not modify files.",
    "sql": "Using data/orders.sqlite, find the account with the largest total unpaid order amount. "
    'Return only JSON with keys "account" (account name), "cents" (its unpaid cents) and '
    '"allCents" (unpaid cents across all accounts). Do not modify files.',
}
ANSWERS = {
    "lookup": {"shippingThreshold": 10000, "proDiscountCap": 25},
    "trace": {
        "file": "src/tax.js",
        "caller": "buildOrderTotal",
        "amount": "subtotalCents",
        "actual": 2100,
    },
    "repair": {"fixed": True},
    "files": {
        "maxAttempts": 4,
        "backoffMs": 1250,
        "scaleSeats": 500,
        "channel": "canary",
    },
    "symbol": {"multiplier": 113, "modulus": 997, "result": 153},
    "count": {"headerFiles": 11, "metricFunctions": 720},
    "log": {"errors": 3, "orders": ["o14", "o29", "o41"], "shippingFee": 900},
    "sql": {"account": "Bosphorus Pay", "cents": 65000, "allCents": 164000},
}
# Also exercise a flood of retries in isolation. Do not change the historical
# eight-task release matrix, fixture hashes or its scoring denominator.
LIVE_TASKS = {
    **SCENARIOS,
    "repeats": "Check logs/retries.log. Count every ERROR by code, including repeats. "
    "Find the final ERROR's physical line number and order ID. Return only JSON "
    'with keys "counts" (object keyed by code), "lastLine" and "lastOrder". Do not modify files.',
}
LIVE_ANSWERS = {
    **ANSWERS,
    "repeats": {"counts": {"TIMEOUT": 2100, "DECLINED": 2}, "lastLine": 2103, "lastOrder": "o84"},
}
TESTS = """const test = require('node:test');
const assert = require('node:assert/strict');
const { computeTax, buildOrderTotal } = require('../src/pricing');
test('exempt', () => assert.equal(computeTax(10000,'EU',{taxExempt:true}),0));
test('discounted', () => assert.equal(buildOrderTotal(5000,{region:'US',pct:10}).taxCents,360));
test('regular', () => assert.equal(computeTax(10000,'EU'),2000));
test('zero', () => assert.equal(computeTax(0,'EU'),0));
"""
HOLDOUT = """const {computeTax,buildOrderTotal}=require('./src/pricing');
const assert=require('node:assert/strict');
assert.equal(buildOrderTotal(5400,{couponCents:400,region:'TR'}).taxCents,1000);
assert.equal(buildOrderTotal(5400,{region:'JP',taxExempt:true}).taxCents,0);
assert.equal(computeTax(-23,'US'),0);
assert.equal(computeTax(150,'JP'),15);
assert.equal(computeTax(90,'ZZ'),0);
"""


def prepare(root, task=None):
    _build_template(root)
    # Keep the same fixture for all three arms, without unrelated failing tests.
    tax = root / "src/tax.js"
    text = tax.read_text().replace(" <= 0 || taxExempt", " <= 0")
    tax.write_text(
        text.replace("* rate);", "* rate) + (taxExempt ? 100 : 0);"), encoding="utf8"
    )
    (root / "test/orders.test.js").unlink()
    (root / "test/tax.test.js").write_text(TESTS, encoding="utf8")
    (root / "package.json").write_text(
        '{"name":"tax-lab","scripts":{"test":"node --test test/tax.test.js"}}\n'
    )
    if task == "repeats":
        with (root / "logs/retries.log").open("w", encoding="utf8", newline="\n") as log:
            log.write("INFO worker started\n")
            for i in range(2100):
                log.write(f"10:{i // 60:02}:{i % 60:02} ERROR request_id=r{i} code=TIMEOUT order=o12\n")
            for order in ("o19", "o84"):
                log.write(f"ERROR code=DECLINED order={order}\n")


def grade(task, answer, root, before):
    if (root / ".git").exists() or any(
        p.is_symlink() or (hasattr(p, "is_junction") and p.is_junction())
        for p in root.rglob("*")
    ):
        return False, []
    after = fixture_hashes(root)
    changed = sorted(
        k for k in before.keys() | after.keys() if before.get(k) != after.get(k)
    )
    expected = ["src/pricing.js", "src/tax.js"] if task == "repair" else []
    if changed != expected:
        return False, changed
    try:
        result = json.loads(answer)
    except ValueError:
        return False, changed
    if json.dumps(result, sort_keys=True) != json.dumps(LIVE_ANSWERS[task], sort_keys=True):
        return False, changed
    if task == "repair":
        # Recheck independently, outside the model's conversation, with Node permissions.
        for args in [
            ["--test", "--test-isolation=none", "test/tax.test.js"],
            ["-e", HOLDOUT],
        ]:
            check = subprocess.run(
                ["node", "--permission", f"--allow-fs-read={root}", *args],
                cwd=root,
                capture_output=True,
                timeout=15,
                check=False,
            )
            if check.returncode:
                return False, changed
    return True, changed


def summarize(events):
    items = [e["item"] for e in events if e["type"] == "item.completed"]
    tools = [i for i in items if i["type"] == "command_execution"]
    usage = [e["usage"] for e in events if e["type"] == "turn.completed"]
    if len(usage) != 1 or any(e["type"] == "turn.failed" for e in events):
        raise ValueError("Expected one completed prompt with usage")
    if any(i["type"] == "mcp_tool_call" for i in items):
        raise ValueError("Unexpected MCP call in CLI comparison")
    metrics = usage[0]
    commands = [i["command"] for i in tools]
    return {
        **metrics,
        "total": metrics["input_tokens"] + metrics["output_tokens"],
        "uncachedInput": metrics["input_tokens"] - metrics["cached_input_tokens"],
        "commands": commands,
        "exitCodes": [i.get("exit_code") for i in tools],
        "toolCalls": sum(i["type"] == "tool_call" for i in items),
        "outputChars": sum(len(i.get("aggregated_output", "")) for i in tools),
        "answer": next(
            (i["text"] for i in reversed(items) if i["type"] == "agent_message"), ""
        ),
    }


def timing(events, offsets, wall_ms):
    """Intervals observed by the CLI reader, including sandbox and tool transport."""
    if len(events) != len(offsets):
        raise ValueError("Missing event timestamps")
    active = {}
    spans = []
    missing = 0
    first = None
    for event, ms in zip(events, offsets):
        item = event.get("item", {})
        if item.get("type") != "command_execution":
            continue
        key = item.get("id")
        if event["type"] == "item.started":
            if first is None:
                first = ms
            if not key or key in active:
                missing += 1
            else:
                active[key] = ms
        elif event["type"] == "item.completed":
            start = active.pop(key, None)
            if start is None:
                missing += 1
            else:
                spans.append((start, ms))
    # Parallel commands share wall time. Never charge their overlap twice.
    covered = end = 0
    for start, stop in sorted(spans):
        covered += max(0, stop - max(end, start))
        end = max(end, stop)
    missing += len(active)
    return {
        "wallMs": wall_ms,
        "firstCommandMs": first,
        "commandSpansMs": sorted(spans),
        "unpairedEvents": missing,
        "shellWindowMs": None if missing else covered,
        "outsideShellMs": None if missing else wall_ms - covered,
    }


def timed_exec(cmd, prompt, root, env, timeout=300):
    events, offsets = [], []
    start = time.monotonic_ns()

    def elapsed():
        return (time.monotonic_ns() - start) // 1_000_000

    with subprocess.Popen(
        cmd,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        cwd=root,
        env=env,
    ) as proc:
        watchdog = threading.Timer(timeout, proc.kill)
        watchdog.start()
        try:
            proc.stdin.write(prompt.encode())
            proc.stdin.close()
            for line in proc.stdout:
                if line.startswith(b"{"):
                    offsets.append(elapsed())
                    events.append(json.loads(line))
            code = proc.wait()
        except BaseException:
            proc.kill()
            raise
        finally:
            watchdog.cancel()
            watchdog.join()
    wall = elapsed()
    if code:
        if wall >= timeout * 1000:
            raise subprocess.TimeoutExpired(cmd[0], timeout)
        errors = [e for e in events if e["type"] in ("error", "turn.failed")]
        raise RuntimeError(f"CLI exited {code}: {str(errors)[:300]}")
    return events, timing(events, offsets, wall)


def stage_windows_sql(env, tools):
    """Keep both SQL controls usable without granting access to user profiles."""
    sqlite = shutil.which("sqlite3.exe", path=env["PATH"])
    if not sqlite:
        raise RuntimeError("Windows SQL trials require sqlite3.exe on PATH")
    sqlite = Path(sqlite)
    tools.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(sqlite, tools / sqlite.name)
    # Android SDK's SQLite client depends on this adjacent runtime.
    pthread = sqlite.with_name("libwinpthread-1.dll")
    if pthread.is_file():
        shutil.copyfile(pthread, tools / pthread.name)

    # Keep Python's SQLite DLL separate from the CLI. No site packages, .pth
    # startup code, profile, virtual environment, or benchmark answers.
    src = Path(sys.base_prefix)
    py = tools / "python"
    py.mkdir()
    for name in (
        "python.exe",
        "python3.dll",
        f"python{sys.version_info.major}{sys.version_info.minor}.dll",
    ):
        shutil.copyfile(src / name, py / name)
    for dll in src.glob("vcruntime*.dll"):
        shutil.copyfile(dll, py / dll.name)
    shutil.copytree(
        src / "DLLs", py / "DLLs", ignore=shutil.ignore_patterns("*.pdb", "*.lib")
    )
    shutil.copytree(
        src / "Lib",
        py / "Lib",
        ignore=shutil.ignore_patterns(
            "site-packages",
            "__pycache__",
            "test",
            "tests",
            "ensurepip",
            "idlelib",
            "tkinter",
        ),
    )
    (py / "python._pth").write_text("Lib\nDLLs\n", encoding="ascii")
    result = dict(env, PATH=os.pathsep.join((str(tools), str(py), env["PATH"])))
    for cmd in (
        [tools / "sqlite3.exe", ":memory:", "SELECT 42"],
        [
            py / "python.exe",
            "-c",
            "import sqlite3; print(sqlite3.connect(':memory:').execute('SELECT 42').fetchone()[0])",
        ],
    ):
        if (
            subprocess.check_output(cmd, env=result, cwd=tools, timeout=10).strip()
            != b"42"
        ):
            raise RuntimeError("Unusable SQL runtime")
    return result


def trial_environment(env, base, task=None):
    # A fresh restricted token can spend tens of seconds preparing a large
    # shared Windows temp directory. Give both arms identical empty scratch space.
    if os.name != "nt":
        return env
    scratch = base / "scratch"
    scratch.mkdir()
    env = dict(env, TEMP=str(scratch), TMP=str(scratch), TMPDIR=str(scratch))
    if task == "sql":
        return stage_windows_sql(env, base / "state" / "sql-bin")
    return env


def compare(arms):
    """Compare one matched set. Do not silently combine models, prompts or builds."""
    if set(arms) != {"raw", "base", "new"}:
        raise ValueError("Expected raw, base and new arms")
    return _compare(arms, PROMPTS, 1)


def command_results(row):
    """Keep native reads and edits distinct from shell attempts, even on retry."""
    if "steps" not in row:
        return row["commands"], row.get("exitCodes")
    commands, codes = [], []
    for step in row["steps"]:
        if step["name"] != "run_command":
            continue
        info = step.get("info", {})
        commands.append(info.get("parameters", {}).get("CommandLine", ""))
        match = re.match(r"Command exited with code (-?\d+)", info.get("output", ""))
        codes.append(int(match[1]) if match else None)
    return commands, codes


def _totals(records):
    total = {
        k: sum(r[k] for r in records)
        for k in (
            "input_tokens",
            "cached_input_tokens",
            "uncachedInput",
            "output_tokens",
            "total",
            "toolCalls",
            "correct",
        )
    }
    total["trials"] = len(records)
    total["uncachedPlusOutput"] = total["uncachedInput"] + total["output_tokens"]
    attempts = [command_results(r) for r in records]
    total["commands"] = sum(len(commands) for commands, _ in attempts)
    total["contentCorrect"] = sum(
        r.get("contentCorrect", r["correct"]) for r in records
    )
    total["bykitCalls"] = sum(len(r["bykitCalls"]) for r in records)
    total["trialsUsingBykit"] = sum(bool(r["bykitCalls"]) for r in records)
    if all(codes is not None for _, codes in attempts):
        codes = [c for _, results in attempts for c in results]
        total["failedCommands"] = sum(c is not None and c != 0 for c in codes)
        total["unknownExits"] = codes.count(None)
    if all("timing" in r for r in records):
        for key in ("wallMs", "shellWindowMs", "outsideShellMs"):
            times = [r["timing"][key] for r in records]
            total[key] = None if None in times else sum(times)
    return total


def _compare(arms, prompts, rounds):
    identities = set()
    runtimes = {}
    totals = {}
    binaries = set()
    for arm, records in arms.items():
        if sorted(r["task"] for r in records) != sorted(list(prompts) * rounds):
            raise ValueError("One trial per task and round required")
        if (
            len({r["binary"] for r in records}) != 1
            or len({r["guidance"] for r in records}) != 1
        ):
            raise ValueError("Mixed build or guidance in one arm")
        for r in records:
            if r.get("reportedModel", r["requestedModel"]) != r["requestedModel"]:
                raise ValueError("Reported model mismatch")
            runtime = r.get("sqlRuntime")
            if runtimes.setdefault(r["task"], runtime) != runtime:
                raise ValueError("SQL runtime mismatch")
            identities.add(
                (
                    r["requestedModel"],
                    r["effort"],
                    r["fixture"],
                    r.get("tempPolicy", "inherited"),
                )
            )
            if not r.get("cleanContext") or r["prompt"] != prompts[r["task"]]:
                raise ValueError("Unverified context or mismatched prompt")
            if arm == "raw":
                if (
                    r["binary"]
                    or r["bykitCalls"]
                    or "bykit"
                    in (
                        r["guidance"] + str(r["commands"]) + str(r.get("steps", []))
                    ).lower()
                ):
                    raise ValueError("Control references Bykit")
            elif not r["binary"]:
                raise ValueError("Missing build identity")
            else:
                binaries.add(r["binary"])
            if (
                r["total"] != r["input_tokens"] + r["output_tokens"]
                or not 0 <= r["cached_input_tokens"] <= r["input_tokens"]
                or r["uncachedInput"] != r["input_tokens"] - r["cached_input_tokens"]
            ):
                raise ValueError("Invalid token accounting")
        totals[arm] = _totals(records)
    if len(identities) != 1 or len(binaries) != len(arms) - 1:
        raise ValueError(
            "Expected one model, effort, fixture, temp policy and distinct builds"
        )
    return {
        "totals": totals,
        "allCorrect": all(row["correct"] == row["trials"] for row in totals.values()),
        "trials": arms,
    }


def compare_rounds(directory, rounds=2):
    """Score every raw/new trial, including wrong answers and unused Bykit installs."""
    if rounds < 1:
        raise ValueError("At least one round required")
    arms = {"raw": [], "new": []}
    for number in range(1, rounds + 1):
        for task in SCENARIOS:
            for arm, rows in arms.items():
                path = Path(directory) / f"{number}-{arm}-{task}.json"
                record = json.loads(path.read_text(encoding="utf8"))
                if record["task"] != task:
                    raise ValueError(f"Task mismatch in {path.name}")
                rows.append(dict(record, round=number))
    report = _compare(arms, SCENARIOS, rounds)
    for key, values in (("task", SCENARIOS), ("round", range(1, rounds + 1))):
        report[key + "s"] = {
            value: {
                arm: _totals([r for r in records if r[key] == value])
                for arm, records in arms.items()
            }
            for value in values
        }
    return report


@contextmanager
def fixture_dir():
    # Windows' restricted token cannot enter Python's owner-only TemporaryDirectory.
    # Inherit ordinary temp ACLs on this synthetic workspace only, never on login state.
    path = Path(tempfile.gettempdir()) / ("tax-" + uuid4().hex)
    path.mkdir(mode=0o755 if os.name == "nt" else 0o700)
    try:
        yield path
    finally:
        # Git marks its objects read-only, which Windows refuses to delete.
        for file in path.rglob("*"):
            if file.is_file() and not file.is_symlink():
                file.chmod(0o600)
        shutil.rmtree(path)


def installed_instructions(exe, base, env):
    """The AGENTS.md text that `bykit setup --global` writes for Codex, without its hook and MCP entry."""
    home = base / "setup"
    (home / ".codex").mkdir(parents=True)
    env = dict(env, HOME=str(home), USERPROFILE=str(home), LOCALAPPDATA=str(home / "state"),
               XDG_STATE_HOME=str(home / "state"), BYKIT_STATS="off")
    env.pop("CODEX_HOME", None)
    subprocess.run([exe, "setup", "--global", "--agent", "codex", "--no-hooks", "--no-mcp"],
                   cwd=home, env=env, check=True, stdout=subprocess.DEVNULL)
    return (home / ".codex/AGENTS.md").read_text(encoding="utf8")


@contextmanager
def isolated_home(env):
    # Keep the active login inside its existing private directory. No config, history,
    # skills, AGENTS.md, MCP servers or user hooks from the regular Codex home.
    original = Path(env.get("CODEX_HOME", Path.home() / ".codex")).resolve()
    with tempfile.TemporaryDirectory(
        prefix="trial-", dir=original, ignore_cleanup_errors=True
    ) as d:
        home = Path(d)
        auth = original / "auth.json"
        link = home / auth.name
        if auth.is_file():
            os.link(auth, link)
        try:
            yield dict(env, CODEX_HOME=d)
        finally:
            link.unlink(missing_ok=True)


def run(args, suite=None):
    """One trial. `suite` swaps in another project, prompt and grader (ai_long)."""
    binary = args.binary.resolve(strict=True) if args.binary else None
    prompt = suite.PROMPTS[args.task] if suite else LIVE_TASKS[args.task]
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith("BYKIT_")}
    # Drop installed launchers. Only the selected binary is on the benchmark path.
    parts = [
        d
        for d in env["PATH"].split(os.pathsep)
        if d and not shutil.which("bykit", path=d)
    ]
    env["PATH"] = os.pathsep.join(parts)
    if shutil.which("bykit", path=env["PATH"]):
        raise RuntimeError("Unexpected baseline executable")
    with fixture_dir() as base, isolated_home(env) as env:
        env = trial_environment(env, base, args.task)
        root = base / "lab"
        (suite.prepare if suite else prepare)(root, args.task)
        shell_env = dict(suite.ENV) if suite else {}
        env.update(shell_env)
        before = fixture_hashes(root)
        guidance = COMMON_GUIDANCE
        state = base / "state"
        (state / "bykit/logs").mkdir(parents=True)
        stats = state / "bykit/stats.jsonl"
        stats.touch()
        if binary:
            exe = state / "bin" / ("bykit.exe" if os.name == "nt" else "bykit")
            exe.parent.mkdir()
            shutil.copy2(binary, exe)
            env["PATH"] = str(exe.parent) + os.pathsep + env["PATH"]
            if getattr(args, "installed", False):
                guidance += "\n" + installed_instructions(exe, base, env)
            else:
                guidance += (
                    "\n"
                    + json.loads(
                        subprocess.check_output(
                            [exe, "setup", "--print-instructions"],
                            env=dict(env, BYKIT_STATS="off"),
                        )
                    )["owner"]
                )
        # As after `bykit setup --global` and a hook that the user has trusted.
        hooked = binary and getattr(args, "hooks", False)
        if hooked:
            hook = f'hooks.PreToolUse=[{{matcher="Bash",hooks=[{{type="command",command="{exe.as_posix()} hook codex"}}]}}]'
            env.update(LOCALAPPDATA=str(state), XDG_STATE_HOME=str(state), BYKIT_STATS="on")
        skill = (Path.home() / ".agents/skills/bykit/SKILL.md").as_posix()
        settings = [
            *([] if hooked else ["--disable", "hooks"]),
            "--disable",
            "memories",
            "--disable",
            "apps",
            "--disable",
            "plugins",
            "-c",
            "project_doc_max_bytes=0",
            "-c",
            "model_reasoning_effort=" + json.dumps(args.effort),
            "-c",
            "skills.config=[{path=" + json.dumps(skill) + ",enabled=false}]",
            "-c",
            "model=" + json.dumps(args.model),
        ]
        # Check the common context before adding the single arm-specific CLI hint.
        probe = subprocess.run(
            [args.codex, "debug", "prompt-input", *settings, prompt],
            cwd=root,
            env=env,
            capture_output=True,
            timeout=45,
            check=True,
        )
        if not json.loads(probe.stdout) or b"bykit" in probe.stdout.lower():
            raise RuntimeError("Common context unavailable or contains Bykit")
        cmd = [
            args.codex,
            "exec",
            "--ephemeral",
            "--ignore-user-config",
            "--skip-git-repo-check",
            *(["--dangerously-bypass-hook-trust", "-c", hook] if hooked else []),
            *settings,
            "-c",
            "developer_instructions=" + json.dumps(guidance),
            "-m",
            args.model,
            "--sandbox",
            "workspace-write",
            "--json",
            "-",
        ]
        for key, value in (
            ("PATH", env["PATH"]),
            ("LOCALAPPDATA", str(state)),
            ("XDG_STATE_HOME", str(state)),
            ("BYKIT_STATS", "on"),
            *shell_env.items(),
        ):
            cmd[2:2] = [
                "-c",
                "shell_environment_policy.set." + key + "=" + json.dumps(value),
            ]
        cmd[2:2] = [
            "-c",
            "allow_login_shell=false",
            "-c",
            "sandbox_workspace_write.writable_roots=" + json.dumps([str(state)]),
        ]
        if os.name == "nt":
            cmd[2:2] = ["-c", 'windows.sandbox="unelevated"']
        events, observed = timed_exec(
            cmd, prompt, root, env, suite.TIMEOUT if suite else 300
        )
        seconds = round(observed["wallMs"] / 1000, 3)
        report = summarize(events)
        if binary:
            if exe.is_symlink() or exe.read_bytes() != binary.read_bytes():
                raise ValueError("Trial executable changed")
            exe.unlink()
        for e in events:
            item = e.get("item", {})
            if item.get("type") == "command_execution" and item.get("exit_code"):
                print(item.get("aggregated_output", "")[:230])
        correct, changes = (suite.grade if suite else grade)(
            args.task, report["answer"], root, before
        )
        if suite:
            report.update(suite.extra(events))
        records = [json.loads(line) for line in stats.read_bytes().splitlines()]
        hooks = [row.get("hookOutcome") for row in records if row["cmd"] == "hook"]
        records = [row for row in records if row["cmd"] != "hook"]
        calls = [row["cmd"] for row in records]
        if not binary and (
            calls or any("bykit" in c.lower() for c in report["commands"])
        ):
            raise RuntimeError("Bykit was referenced during the control")
        report.update(
            task=args.task,
            prompt=prompt,
            guidance=guidance,
            seconds=seconds,
            sqlRuntime="staged" if os.name == "nt" and args.task == "sql" else None,
            cleanContext=True,
            timing=observed,
            tempPolicy="private" if os.name == "nt" else "inherited",
            bykitCallMs=[row.get("ms") for row in records],
            requestedModel=args.model,
            effort=args.effort,
            changed=changes,
            correct=correct,
            fixture=hashlib.sha256(
                json.dumps(before, sort_keys=True).encode()
            ).hexdigest(),
            binary=hashlib.sha256(binary.read_bytes()).hexdigest() if binary else None,
            bykitCalls=calls,
            hookOutcomes=hooks,
        )
        with args.output.open("x", encoding="utf8") as out:
            json.dump(report, out, indent=2)
        print(
            args.output.name,
            correct,
            report["total"],
            seconds,
            report["toolCalls"],
            calls,
            report["exitCodes"],
            report["answer"][:140],
        )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--task", choices=LIVE_TASKS, required=True)
    parser.add_argument("--codex", type=Path, required=True)
    parser.add_argument("--model", default="gpt-6.1-terra")
    parser.add_argument("--effort", choices=("low", "medium"), default="medium")
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--installed", action="store_true",
                        help="Give the AGENTS.md text that setup writes")
    parser.add_argument("--hooks", action="store_true", help="Run the Codex hook as if it was trusted")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument(
        "--live",
        action="store_true",
        required=True,
        help="Spend model quota on one prompt",
    )
    parsed = parser.parse_args()
    if parsed.output.exists():
        parser.error("Use a new output path")
    run(parsed)
