"""Isolated Windows Antigravity CLI trials. Run from Bykit's repository root."""

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess as sp
import time
from pathlib import Path

import ai_compare as b


def normalize_usage(u, turns):
    """Antigravity reports cache reads separately. Thinking is included in output."""
    cache = u.get("cache_read_tokens", 0) or 0
    metrics = {
        "input_tokens": u["input_tokens"] + cache,
        "output_tokens": u["output_tokens"],
        "cached_input_tokens": cache,
        "thinking_tokens": u.get("thinking_tokens", 0),
        "total": u["total_tokens"] + cache,
        "uncachedInput": u["input_tokens"],
        "providerTotal": u["total_tokens"],
    }
    if (
        metrics["total"] != metrics["input_tokens"] + metrics["output_tokens"]
        or not 0 <= cache <= metrics["input_tokens"]
        or sum(t.get("total_tokens", 0) for t in turns) != u["total_tokens"]
        or sum(t.get("cache_read_tokens", 0) for t in turns) != cache
    ):
        raise ValueError("Incomplete or inconsistent usage")
    return metrics


def run(a, suite=None):
    if os.name != "nt":
        raise RuntimeError("Requires Windows")
    if a.output.exists() or not a.live:
        raise ValueError("Use --live and a fresh output path")
    binary = a.binary.resolve(strict=True) if a.binary else None
    agy = shutil.which("agy.exe")
    if not agy:
        raise RuntimeError("Requires agy.exe")
    prompt = suite.PROMPTS[a.task] if suite else b.LIVE_TASKS[a.task]
    grade = suite.grade if suite else b.grade
    limit = suite.TIMEOUT if suite else 150
    with b.fixture_dir() as base:
        home = base / "home"
        home.mkdir(mode=0o700)
        root = base / "lab"
        (suite.prepare if suite else b.prepare)(root, a.task)
        before = b.fixture_hashes(root)
        state = base / "state"
        (state / "bin").mkdir(parents=True)
        for name in ("node.exe", "rg.exe"):
            source = shutil.which(name)
            if source:
                shutil.copyfile(source, state / "bin" / name)
        stats = state / "bykit/stats.jsonl"
        if binary:
            stats.parent.mkdir()
            (stats.parent / "logs").mkdir()
            stats.touch()
        env = b.trial_environment(
            {k: v for k, v in os.environ.items() if not k.upper().startswith("BYKIT_")},
            base,
            a.task,
        )
        env.update(
            PSModulePath=r"C:\Program Files\PowerShell\7\Modules",
            USERPROFILE=str(home),
            HOME=str(home),
            GEMINI_CLI_HOME=str(home),
            LOCALAPPDATA=str(state),
            XDG_STATE_HOME=str(state),
            BYKIT_STATS="on",
            **(suite.ENV if suite else {}),
        )
        env["PATH"] = (
            str(state / "bin")
            + os.pathsep
            + os.pathsep.join(
                [
                    d
                    for d in env["PATH"].split(os.pathsep)
                    if d and not shutil.which("bykit", path=d)
                ]
            )
        )
        if shutil.which("bykit", path=env["PATH"]):
            raise RuntimeError("Unexpected baseline executable")
        guidance = b.COMMON_GUIDANCE
        if binary:
            exe = state / "bin" / "bykit.exe"
            shutil.copy2(binary, exe)
            guidance += (
                "\n"
                + json.loads(
                    sp.check_output(
                        [exe, "setup", "--print-instructions"],
                        env=dict(env, BYKIT_STATS="off"),
                    )
                )["owner"]
            )
        profile = home / ".gemini"
        profile.mkdir()
        if binary and a.installed:
            # What a user has after `bykit setup --global`, without the optional MCP server.
            for agent in ("gemini", "antigravity"):
                sp.run([exe, "setup", "--global", "--agent", agent, "--no-mcp"], cwd=home, check=True,
                       env=dict(env, BYKIT_STATS="off"), stdout=sp.DEVNULL)
            setup = (profile / "GEMINI.md").read_text(encoding="utf-8")
            guidance = b.COMMON_GUIDANCE + "\n" + setup
        (profile / "GEMINI.md").write_text(guidance, encoding="utf-8")
        cmd = [
            agy,
            "--no-server",
            "--add-dir",
            str(state),
            "--effort",
            a.effort,
            "--model",
            a.model,
            "--mode",
            "auto",
            "--output-format",
            "stream-json",
            "--disable-slash-commands",
            "--print-timeout",
            f"{limit}s",
            "-p",
            prompt,
        ]
        t = time.monotonic_ns()
        p = sp.run(
            cmd, cwd=root, env=env, capture_output=True, timeout=limit + 40, check=False
        )
        wall = (time.monotonic_ns() - t) // 1000000
        events = [
            json.loads(line) for line in p.stdout.splitlines() if line.startswith(b"{")
        ]
        init = next((e["init"] for e in events if e["event"] == "init"), {})
        result = next(
            (e["result"] for e in reversed(events) if e["event"] == "result"), {}
        )
        steps = {}
        turns = []
        for e in events:
            s = e.get("step_update", {})
            if s.get("step_type") == "agent_response" and s.get("usage"):
                turns.append(s["usage"])
            if s.get("step_type") == "tool":
                idx = s["step_index"]
                row = steps.setdefault(idx, {"name": s.get("tool_name", "")})
                row.update(state=s.get("state"), duration=s.get("duration_seconds"))
                info = s.get("tool_info")
                if info:
                    row.update(info=info)
        if p.returncode or result.get("status") != "SUCCESS":
            error = str(result.get("error", result.get("response", "")))[:220]
            print(
                "INCOMPLETE",
                p.returncode,
                result.get("status"),
                error,
                p.stderr.decode(errors="replace")[:120],
            )
            a.output.with_suffix(".incomplete").write_text(
                json.dumps(
                    {
                        "error": error,
                        "wallMs": wall,
                        "steps": steps,
                        "turns": turns,
                        "usage": result.get("usage"),
                    }
                ),
                encoding="utf8",
            )
            raise SystemExit(1)
        if binary:
            if exe.is_symlink() or exe.read_bytes() != binary.read_bytes():
                raise RuntimeError("Modified executable")
            exe.unlink()
        answer = result["response"]
        ok, changes = grade(a.task, answer, root, before)

        fence = re.fullmatch(
            r"\s*`{3}(?:json)?\s*(.*?)\s*`{3}\s*", answer, re.DOTALL | re.IGNORECASE
        )
        tolerant = ok or bool(fence and grade(a.task, fence[1], root, before)[0])
        recs = (
            [json.loads(line) for line in stats.read_bytes().splitlines()]
            if stats.is_file()
            else []
        )
        hooks = [row.get("hookOutcome") for row in recs if row["cmd"] == "hook"]
        recs = [row for row in recs if row["cmd"] != "hook"]
        calls = [row["cmd"] for row in recs]
        metrics = normalize_usage(result["usage"], turns)
        tools = list(steps.values())
        if init["model"] != a.model:
            raise ValueError("Unexpected model")
        if any("bykit" in v.lower() for v in init["tools"]):
            raise ValueError("Unexpected server")
        if any(r["name"] == "call_mcp_tool" for r in tools):
            raise ValueError("Unexpected MCP call")
        if not binary and (calls or b"bykit" in p.stdout.lower()):
            raise ValueError("contaminated baseline")
        report = dict(
            sqlRuntime="staged" if a.task == "sql" else None,
            contentCorrect=tolerant,
            **metrics,
            commands=[r["name"] for r in tools],
            toolCalls=len(tools),
            steps=tools,
            usageByResponse=turns,
            answer=answer,
            task=a.task,
            prompt=prompt,
            guidance=guidance,
            seconds=round(wall / 1000, 3),
            cleanContext=True,
            timing={
                "wallMs": wall,
                "agentSeconds": result.get("duration_seconds"),
                "shellWindowMs": None,
                "outsideShellMs": None,
            },
            tempPolicy="private",
            bykitCallMs=[row.get("ms") for row in recs],
            requestedModel=a.model,
            reportedModel=init["model"],
            effort=a.effort,
            changed=changes,
            correct=ok,
            fixture=hashlib.sha256(
                json.dumps(before, sort_keys=True).encode()
            ).hexdigest(),
            binary=hashlib.sha256(binary.read_bytes()).hexdigest() if binary else None,
            bykitCalls=calls,
            hookOutcomes=hooks,
        )
        if suite:
            report.update(suite.extra([]), calls=len(tools))
        with a.output.open("x", encoding="utf8") as out:
            json.dump(report, out, indent=2)
        print(
            a.output.name,
            ok,
            report["total"],
            report["seconds"],
            report["commands"],
            calls,
            answer[:100],
        )


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--live", action="store_true", required=True)
    parser.add_argument(
        "--model", choices=["gemini-helium-low", "gemini-4-neon-low"], required=True
    )
    parser.add_argument("--effort", choices=["low"], required=True)
    parser.add_argument("--task", choices=b.LIVE_TASKS, required=True)
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--installed", action="store_true",
                        help="Give the files that setup writes, with the hook")
    parser.add_argument("--output", type=Path, required=True)
    run(parser.parse_args())
