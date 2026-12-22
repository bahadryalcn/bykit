"""One isolated Claude Code trial. Only --live spends model quota.

    python bench/ai_claude.py --live --task lookup --output raw-lookup.json

Run from a logged-in Claude Code. The raw stream is kept beside the record.
See docs/ai-compare.md for what is and is not contained.
"""

import argparse
import hashlib
import json
import os
import re
import shutil
import signal
import subprocess
import time
from collections import Counter
from pathlib import Path

import ai_compare
from ai_release_gate import fixture_hashes

# No web tools and no subagent tool.
TOOLS = ("Bash", "PowerShell", "Read", "Edit", "Write", "Glob", "Grep")
SHELLS = ("Bash", "PowerShell")
USAGE = ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens")
MODEL_USAGE = ("inputTokens", "cacheCreationInputTokens", "cacheReadInputTokens", "outputTokens")
# How an existing login is found. Everything else that steers Claude Code is dropped.
LOGIN = ("ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN", "CLAUDE_CONFIG_DIR")
DROPPED = ("CLAUDE", "ANTHROPIC", "BYKIT_", "ENABLE_", "DISABLE_", "BASH_", "MCP_",
           "MAX_THINKING", "AI_AGENT")
BYKIT_NAMES = ("bykit", "bykit.exe", "bykit.cmd", "bykit.bat", "bykit.ps1", "bykit.sh")


def claude_command():
    found = shutil.which("claude")
    if not found:
        raise RuntimeError("Requires the claude executable on PATH")
    if Path(found).suffix.lower() in (".cmd", ".bat"):
        raise RuntimeError("Requires the native claude executable; a batch shim cannot pass the guidance")
    return [found]


def has_bykit(directory):
    return any((Path(directory) / name).is_file() for name in BYKIT_NAMES)


def without_bykit(path):
    """Drop every PATH directory with an installed launcher."""
    return os.pathsep.join(d for d in path.split(os.pathsep) if d and not has_bykit(d))


def clean_environment(env):
    return {k: v for k, v in env.items()
            if k.upper() in LOGIN or not k.upper().startswith(DROPPED)}


def install_files(exe, base, env):
    """CLAUDE.md, hook settings and MCP config as `bykit setup --global` writes them for a user.

    The MCP config is None when setup registers no server.
    """
    home = base / "setup"
    (home / ".claude").mkdir(parents=True)
    env = {k: v for k, v in env.items() if k.upper() not in LOGIN}
    env.update(HOME=str(home), USERPROFILE=str(home), LOCALAPPDATA=str(home / "state"),
               XDG_STATE_HOME=str(home / "state"), BYKIT_STATS="off")
    subprocess.run([exe, "setup", "--global", "--agent", "claude"], cwd=home, env=env, check=True,
                   stdout=subprocess.DEVNULL)
    mcp = home / ".claude.json"
    return ((home / ".claude/CLAUDE.md").read_text(encoding="utf8"),
            (home / ".claude/settings.json").read_text(encoding="utf8"),
            mcp.read_text(encoding="utf8") if mcp.is_file() else None)


def command(claude, model, effort, state, guidance, installed=False, setup=None):
    """The same for both arms, apart from the guidance, the private paths and `setup`.

    `installed` lets CLAUDE.md, hooks and MCP servers load. `--restricted` still ignores the
    settings of the user and the project, so only what `setup` holds is there.
    """
    more = ["ToolSearch"] if installed else []
    mcp = bool(setup and setup[2])
    loaded = ["--settings", setup[1]] if setup else []
    loaded += ["--mcp-config", setup[2]] if mcp else []
    return [
        *claude, "-p",
        "--model", model,
        "--effort", effort,
        "--output-format", "stream-json",
        "--verbose",
        # Final output tokens are only in these events.
        "--include-partial-messages",
        # No CLAUDE.md, settings, hooks, skills, plugins, MCP servers or commands.
        *([] if installed else ["--safe-mode"]),
        "--setting-sources", "",
        "--strict-mcp-config",
        "--disable-slash-commands",
        "--no-session-persistence",
        "--no-chrome",
        # File tools stay inside the fixture and state. Shell commands cannot be confined.
        "--restricted",
        "--tools", ",".join([*TOOLS, *more]),
        "--allowedTools", ",".join([*SHELLS, *more, *(["mcp__bykit"] if mcp else [])]),
        "--permission-mode", "acceptEdits",
        "--permission-prompts", "none",
        "--add-dir", str(state),
        "--append-system-prompt", guidance,
        *loaded,
    ]


class ProcessTree:
    """Everything the CLI starts dies with it, also after a normal exit."""

    def __init__(self, proc):
        self.proc = proc
        if os.name != "nt":
            return
        import ctypes
        from ctypes import wintypes

        # A job object also holds grandchildren whose parent has already exited.
        kernel = ctypes.WinDLL("kernel32", use_last_error=True)
        kernel.CreateJobObjectW.restype = wintypes.HANDLE
        kernel.CreateJobObjectW.argtypes = [ctypes.c_void_p, wintypes.LPCWSTR]
        kernel.AssignProcessToJobObject.argtypes = [wintypes.HANDLE, wintypes.HANDLE]
        kernel.TerminateJobObject.argtypes = [wintypes.HANDLE, wintypes.UINT]
        kernel.CloseHandle.argtypes = [wintypes.HANDLE]
        self.kernel, self.job = kernel, kernel.CreateJobObjectW(None, None)
        if not self.job or not kernel.AssignProcessToJobObject(self.job, int(proc._handle)):
            proc.kill()
            raise OSError(ctypes.get_last_error(), "Cannot contain the CLI process tree")

    def kill(self):
        if os.name == "nt":
            self.kernel.TerminateJobObject(self.job, 1)
            self.kernel.CloseHandle(self.job)
        else:
            try:
                os.killpg(self.proc.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        self.proc.wait()


def read_events(path):
    lines = path.read_bytes().split(b"\n")[:-1]  # The last piece may still be growing.
    return [json.loads(line) for line in lines if line.startswith(b"{")]


def find_init(events):
    return next((e for e in events if e["type"] == "system" and e.get("subtype") == "init"), None)


def check_init(init, installed=False, mcp=False):
    """`installed` allows ToolSearch, and with `mcp` also exactly the Bykit MCP server."""
    if not init:
        raise RuntimeError("Context cannot be verified: no init event")
    problems = []
    init = dict(init)
    if installed and mcp:
        servers = [(s.get("name"), s.get("status")) for s in init.get("mcp_servers") or []]
        if servers != [("bykit", "connected")]:
            problems.append(f"Bykit MCP server {servers}")
        init["mcp_servers"] = []
        init["tools"] = [t for t in init.get("tools") or [] if not t.startswith("mcp__bykit__")]
    if not init.get("tools") or not set(init["tools"]) <= {*TOOLS, *(["ToolSearch"] if installed else [])}:
        problems.append(f"tools {init.get('tools')}")
    problems += [f"{key} {init[key]}" for key in ("mcp_servers", "skills", "slash_commands", "memory_paths")
                 if init.get(key)]
    # --safe-mode keeps the plugins that ship inside Claude Code.
    problems += [f"plugin {p.get('source')}" for p in init.get("plugins", [])
                 if p.get("path") != "builtin" or not str(p.get("source", "")).endswith("@builtin")]
    if "bykit" in json.dumps(init).lower():
        problems.append("Bykit in the init event")
    if problems:
        raise RuntimeError(f"Context is not isolated: {'; '.join(problems)}"[:600])


def execute(cmd, prompt, root, env, stream, errors, timeout, check=check_init):
    """Run the CLI to completion, stopping early if its context is not isolated."""
    deadline = time.monotonic() + timeout
    # "x": the stream of a paid attempt is never overwritten.
    with stream.open("xb") as out, errors.open("wb") as err:
        proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=out, stderr=err, cwd=root, env=env,
                                start_new_session=os.name != "nt")
        tree = ProcessTree(proc)
        try:
            proc.stdin.write(prompt.encode())
            proc.stdin.close()
            checked = False
            while proc.poll() is None:
                if time.monotonic() >= deadline:
                    raise subprocess.TimeoutExpired(cmd[0], timeout)
                try:
                    proc.wait(0.2)
                except subprocess.TimeoutExpired:
                    pass
                if not checked and (init := find_init(read_events(stream))):
                    check(init)
                    checked = True
        finally:
            tree.kill()
    return proc.returncode


def session_usage(events, result, model):
    """Tokens of the whole session: each main message once, plus side requests."""
    messages, current = {}, {}
    for e in events:
        if e["type"] != "stream_event":
            continue
        event, parent = e["event"], e.get("parent_tool_use_id")
        if event["type"] == "message_start":
            message = event["message"]
            if not message["model"].startswith(model):
                raise ValueError(f"Unexpected model in the main loop: {message['model']}")
            current[parent] = message["id"]
            messages[message["id"]] = {k: message["usage"].get(k) or 0 for k in USAGE}
        elif event["type"] == "message_delta":
            # Cumulative for this message. It replaces what message_start said.
            row = messages[current[parent]]
            row.update({k: v for k, v in event.get("usage", {}).items() if k in USAGE and v is not None})
    main = {k: sum(row[k] for row in messages.values()) for k in USAGE}
    reported = {k: result["usage"].get(k) or 0 for k in USAGE}
    if not messages or main != reported:
        raise ValueError(f"Stream usage {main} disagrees with the result usage {reported}")
    every = {k: sum(row.get(m, 0) for row in result["modelUsage"].values())
             for k, m in zip(USAGE, MODEL_USAGE)}
    side = {k: every[k] - main[k] for k in USAGE}
    if min(side.values()) < 0:
        raise ValueError(f"Model usage {every} is below the main loop usage {main}")
    return main, side, every, len(messages)


def exit_code(result, value):
    """None where no exit status was observed: background, denied or timed out."""
    if result is None or value.get("run_in_background"):
        return None
    if not result.get("is_error"):
        return 0
    match = re.match(r"(?:Error: )?Exit code (-?\d+)", text_of(result))
    return int(match[1]) if match else None


def text_of(result):
    content = result.get("content") or ""
    return content if isinstance(content, str) else "".join(c.get("text", "") for c in content)


def tool_calls(events):
    """Every tool use and its result, once each, in order of first appearance."""
    uses, results = {}, {}
    for e in events:
        if e["type"] not in ("assistant", "user"):
            continue
        content = e["message"].get("content")
        for block in content if isinstance(content, list) else []:
            if block.get("type") == "tool_use":
                uses[block["id"]] = block
            elif block.get("type") == "tool_result":
                results[block["tool_use_id"]] = block
    return [(use, results.get(key)) for key, use in uses.items()]


def run(args, suite=None):
    """One trial. Same contract as ai_compare.run."""
    if args.output.exists() or not args.live:
        raise ValueError("Use --live and a fresh output path")
    binary = args.binary.resolve(strict=True) if args.binary else None
    installed, setup = getattr(args, "installed", False), None
    claude = claude_command()
    prompt = suite.PROMPTS[args.task] if suite else ai_compare.LIVE_TASKS[args.task]
    env = clean_environment(os.environ)
    original_path = env["PATH"]
    env["PATH"] = without_bykit(original_path)
    with ai_compare.fixture_dir() as base:
        env = ai_compare.trial_environment(env, base, args.task)
        root = base / "lab"
        (suite.prepare if suite else ai_compare.prepare)(root, args.task)
        before = fixture_hashes(root)
        state, home = base / "state", base / "home"
        (state / "tools").mkdir(parents=True, exist_ok=True)
        home.mkdir()
        # Keep the tools that shared a directory with an installed launcher.
        for name in ("node", "rg"):
            source = shutil.which(name, path=original_path)
            if source and not shutil.which(name, path=env["PATH"]):
                shutil.copy2(source, state / "tools" / Path(source).name)
                env["PATH"] = str(state / "tools") + os.pathsep + env["PATH"]
        if shutil.which("bykit", path=env["PATH"]) or any(map(has_bykit, env["PATH"].split(os.pathsep))):
            raise RuntimeError("Unexpected baseline executable")
        env.update(
            # An empty HOME keeps shell startup files out. The login is found through USERPROFILE.
            HOME=str(home) if os.name == "nt" else env.get("HOME", str(home)),
            LOCALAPPDATA=str(state),
            XDG_STATE_HOME=str(state),
            BYKIT_STATS="on",
            CLAUDE_CODE_DISABLE_AUTO_MEMORY="1",
            CLAUDE_CODE_USE_POWERSHELL_TOOL="1",
            ENABLE_CLAUDEAI_MCP_SERVERS="false",
            DISABLE_AUTOUPDATER="1",
            **(suite.ENV if suite else {}),
        )
        if installed:
            env["CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD"] = "1"
        stats = state / "bykit/stats.jsonl"
        guidance = ai_compare.COMMON_GUIDANCE
        if binary:
            (stats.parent / "logs").mkdir(parents=True)
            stats.touch()
            exe = state / "bin" / ("bykit.exe" if os.name == "nt" else "bykit")
            exe.parent.mkdir()
            shutil.copy2(binary, exe)
            env["PATH"] = str(exe.parent) + os.pathsep + env["PATH"]
            if installed:
                setup = install_files(exe, base, env)
                (state / "CLAUDE.md").write_text(setup[0], encoding="utf8")
            else:
                guidance += "\n" + json.loads(subprocess.check_output(
                    [exe, "setup", "--print-instructions"], env=dict(env, BYKIT_STATS="off")))["owner"]
        check = lambda init: check_init(init, installed, bool(setup and setup[2]))
        stream = args.output.with_suffix(".stream.jsonl")
        errors = base / "stderr.txt"
        start = time.monotonic_ns()
        code = execute(command(claude, args.model, args.effort, state, guidance, installed, setup), prompt,
                       root, env, stream, errors, suite.TIMEOUT if suite else 300, check)
        wall = (time.monotonic_ns() - start) // 1_000_000
        events = read_events(stream)
        result = next((e for e in reversed(events) if e["type"] == "result"), None)
        if code or not result or result.get("subtype") != "success" or result.get("is_error"):
            detail = (result or {}).get("result") or errors.read_text(errors="replace")
            raise RuntimeError(f"CLI exited {code}, {(result or {}).get('subtype')}: {str(detail)[:300]}")
        init = find_init(events)
        check(init)
        usage, side, every, responses = session_usage(events, result, args.model)
        if binary:
            if exe.is_symlink() or exe.read_bytes() != binary.read_bytes():
                raise ValueError("Trial executable changed")
            exe.unlink()
        calls = tool_calls(events)
        shells = [(use["input"], out) for use, out in calls if use["name"] in SHELLS]
        rows = [json.loads(line) for line in stats.read_bytes().splitlines()] if stats.is_file() else []
        # The hook runs before every shell call, used or not. A call it rewrote has its own row.
        hooks = [row for row in rows if row["cmd"] == "hook"]
        rows = [row for row in rows if row["cmd"] != "hook"]
        bykit_calls = [row["cmd"] for row in rows]
        inputs = json.dumps([use["input"] for use, _ in calls]).lower()
        if not binary and (bykit_calls or "bykit" in inputs):
            raise RuntimeError("Bykit was referenced during the control")
        answer = result.get("result", "")
        correct, changes = (suite.grade if suite else ai_compare.grade)(args.task, answer, root, before)
        uncached = every["input_tokens"] + every["cache_creation_input_tokens"]
        cached = every["cache_read_input_tokens"]
        report = dict(
            input_tokens=uncached + cached,
            cached_input_tokens=cached,
            cache_creation_input_tokens=every["cache_creation_input_tokens"],
            uncachedInput=uncached,
            output_tokens=every["output_tokens"],
            total=uncached + cached + every["output_tokens"],
            mainUsage=usage,
            sideUsage=side,
            modelUsage=result["modelUsage"],
            responses=responses,
            providerCostUSD=result.get("total_cost_usd"),
            commands=[value.get("command", "") for value, _ in shells],
            exitCodes=[exit_code(out, value) for value, out in shells],
            tools=dict(Counter(use["name"] for use, _ in calls)),
            toolCalls=len(calls),
            outputChars=sum(len(text_of(out)) for _, out in shells if out),
            permissionDenials=len(result.get("permission_denials", [])),
            answer=answer,
        )
        if suite:
            report.update(suite.extra([]))
        report.update(
            calls=len(calls),
            task=args.task,
            prompt=prompt,
            guidance=guidance,
            installed=installed,
            setup=setup,
            hookOutcomes=dict(Counter(row.get("hookOutcome") for row in hooks)),
            seconds=round(wall / 1000, 3),
            sqlRuntime="staged" if os.name == "nt" and args.task == "sql" else None,
            cleanContext=True,
            isolation={k: init.get(k) for k in (
                "tools", "mcp_servers", "plugins", "skills", "slash_commands", "agents",
                "memory_paths", "additional_directories", "permissionMode")},
            claudeVersion=init.get("claude_code_version"),
            rg=shutil.which("rg", path=env["PATH"]) or "bundled with Claude Code (Bash only)",
            timing={"wallMs": wall, "durationMs": result.get("duration_ms"),
                    "durationApiMs": result.get("duration_api_ms"),
                    "shellWindowMs": None, "outsideShellMs": None},
            tempPolicy="private" if os.name == "nt" else "inherited",
            bykitCallMs=[row.get("ms") for row in rows],
            requestedModel=args.model,
            reportedModel=init["model"],
            effort=args.effort,
            changed=changes,
            correct=correct,
            fixture=hashlib.sha256(json.dumps(before, sort_keys=True).encode()).hexdigest(),
            binary=hashlib.sha256(binary.read_bytes()).hexdigest() if binary else None,
            bykitCalls=bykit_calls,
        )
        with args.output.open("x", encoding="utf8") as out:
            json.dump(report, out, indent=2)
        print(args.output.name, correct, report["total"], report["seconds"], report["tools"],
              bykit_calls, report["exitCodes"], answer[:140])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--task", choices=ai_compare.LIVE_TASKS, required=True)
    parser.add_argument("--model", default="claude-haiku-5-5")
    parser.add_argument("--effort", choices=("low", "medium"), default="low")
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--installed", action="store_true",
                        help="Give Bykit as a real install does: CLAUDE.md and hook")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--live", action="store_true", required=True, help="Spend model quota on one prompt")
    run(parser.parse_args())
