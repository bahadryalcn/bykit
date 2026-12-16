"""Offline acceptance check for the fixed provider tasks. No model or host is started."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import tempfile
import zipfile

from provider_turns import EXPECTED, FIXTURES, REVISION

ROOT = Path(__file__).resolve().parents[1]
SUFFIX = ".exe" if os.name == "nt" else ""
AGENTS = ("claude", "claude-powershell", "codex", "antigravity", "gemini", "opencode", "grok")
CASES = {
    "3": "rg -n 'write_branches|SPACES' src/diff.rs",
    "4": "rg -c rows_label src",
    "5": """rg -n -A 5 '"node_modules/astro":' site/ui/package-lock.json""",
}
UNSAFE = (
    "rg A src; rg B src", "cd src && rg A . && rg B .", "for x in src; do rg A $x; done",
    "cat <<EOF\nrg A src\nEOF", "rg A src > file", "rg A src | grep B",
)


def check(ok, message):
    if not ok:
        raise ValueError(message)


def snapshot(cwd):
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=ROOT, timeout=20)

    for path, oid in FIXTURES.values():
        check(git("rev-parse", f"{REVISION}:{path}").decode().strip() == oid, path)
    data = git("archive", "--format=zip", REVISION, "--", "src", FIXTURES["5"][0])
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        for entry in archive.infolist():
            if not entry.is_dir():
                dest = cwd / entry.filename
                check(dest.resolve().is_relative_to(cwd.resolve()), entry.filename)
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(archive.read(entry))


def profile(root, bykit=None, rg=None):
    root.mkdir()
    env = {k: os.environ[k] for k in ("SystemRoot", "WINDIR", "PATHEXT") if k in os.environ}
    for k in ("PATH", "HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "XDG_CONFIG_HOME",
              "XDG_DATA_HOME", "XDG_CACHE_HOME", "TMP", "TEMP", "TMPDIR"):
        env[k] = str(root)
    env.update(BYKIT_STATS="off", BYKIT_NO_AUTO_REFRESH="1")
    for name, src in (("bykit", bykit), ("rg", rg)):
        if src:
            shutil.copyfile(src, root / (name + SUFFIX)).chmod(0o700)
    return env


def run(env, cwd, name, *args, stdin=""):
    exe = Path(env["PATH"]) / (name + SUFFIX)
    return subprocess.run(
        [str(exe), *args], input=stdin, encoding="utf-8", capture_output=True,
        env=env, cwd=cwd, timeout=15, check=True,
    ).stdout


def answer(task, out):
    if task == "3":
        check("fn write_branches" in out, "missing function")
        spaces = re.findall(r'const SPACES: &str = "( +)"', out)
        check(len(spaces) == 1, "ambiguous literal")
        value = {"spaces": len(spaces[0])}
    elif task == "4":
        files = re.findall(r"^(src/[^:\n]+): *(\d+)$", out.replace("\\", "/"), re.M)
        check(len(files) == 2, "missing or duplicate file counts")
        value = {"files": {k: int(v) for k, v in files}}
    else:
        versions = re.findall(r'"version": "([^"]+)"', out)
        check('"node_modules/astro":' in out and len(versions) == 1, "missing package")
        value = {"version": versions[0]}
    check(value == EXPECTED[task], f"wrong answer {task}: {value}")
    return value


def hook(env, cwd, agent, command):
    event = {"cwd": str(cwd)}
    if agent == "antigravity":
        event.update(hookEventName="PreToolUse", toolCall={
            "name": "run_command", "args": {"CommandLine": command, "IsDaemon": False}})
    elif agent == "opencode":
        event.update(tool="bash", command=command)
    elif agent == "gemini":
        event.update(hook_event_name="BeforeTool", tool_name="run_shell_command",
                     tool_input={"command": command, "description": "fixture"})
    else:
        event.update(hook_event_name="PreToolUse",
                     tool_name="PowerShell" if agent == "claude-powershell" else "Bash",
                     tool_input={"command": command})
    out = run(env, cwd, "bykit", "hook", agent.split("-")[0], stdin=json.dumps(event))
    if not out.strip():
        return None
    body = json.loads(out)
    if agent == "antigravity":
        return body["overwrite"]["CommandLine"]
    if agent == "opencode":
        return body["command"]
    result = body["hookSpecificOutput"]
    if agent == "gemini":
        check(result["tool_input"]["description"] == "fixture", "lost field")
        return result["tool_input"]["command"]
    return result["updatedInput"]["command"]


def replay(env, cwd, agent):
    for task, raw in CASES.items():
        changed = hook(env, cwd, agent, raw)
        check(changed, f"{agent} missed task {task}")
        argv = shlex.split(changed)
        check(argv[:2] == ["bykit", "find"], f"unexpected rewrite {changed}")
        answer(task, run(env, cwd, *argv))
        check(hook(env, cwd, agent, changed) is None, "double rewrite")
        check(hook(dict(env, BYKIT_DISABLE_HOOK="1"), cwd, agent, raw) is None, "disabled")
    for raw in UNSAFE:
        check(hook(env, cwd, agent, raw) is None, f"unsafe rewrite by {agent}")
    return {"rewrittenAndCorrect": len(CASES), "unchangedOnRepeat": len(CASES),
            "disabledPasses": len(CASES), "compoundPasses": len(UNSAFE)}


def installation(root, binary):
    # Separate from both replay arms. Check config files, not host loading.
    home = root / "home"
    env = profile(home, binary)
    repo = root / "project"
    (repo / ".git").mkdir(parents=True)
    owner = "Keep this project rule.\n"
    instructions = repo / "AGENTS.md"
    instructions.write_text(owner, encoding="utf-8")
    args = ("setup", "--agent", "all", "--json")
    run(env, repo, "bykit", *args)
    doctor = json.loads(run(env, repo, "bykit", "doctor", "--json"))
    check(all(row["current"] for row in doctor["instructions"].values()), "stale project card")
    hooks = sorted(k for k, v in doctor["hooks"].items() if v["installed"])
    check(hooks == sorted({a.split("-")[0] for a in AGENTS}), "incomplete hook setup")
    servers = sorted(k for k, v in doctor["mcp"].items() if v["health"] == "local_handshake_ok")
    check(servers == sorted(hooks + ["cursor"]), "incomplete MCP setup")
    run(env, repo, "bykit", *args, "--uninstall")
    check(instructions.read_text(encoding="utf-8").strip() == owner.strip(), "lost project rule")
    check(Path(env["USERPROFILE"]).resolve() == home.resolve() == Path(env["HOME"]).resolve(),
          "profile isolation")
    run(env, repo, "bykit", *args, "--global")
    paths = (".codeium/windsurf/mcp_config.json", ".hermes/config.yaml",
             ".pi/agent/AGENTS.md", ".omp/agent/AGENTS.md", ".gemini/config/hooks.json",
             ".grok/config.toml", ".codex/hooks.json", ".claude/settings.json",
             ".config/opencode/plugins/bykit.js", ".gemini/settings.json")
    for path in paths:
        check("bykit" in (home / path).read_text(encoding="utf-8"), path)
    run(env, repo, "bykit", *args, "--global", "--uninstall")
    return {"projectHooks": hooks, "localMcpHandshake": servers,
            "globalFilesChecked": len(paths), "liveHostLoaded": None}


def mcp(env, cwd, batch_only, legacy=False, cache=None):
    requests = [{"cmd": "find", "pattern": "rows_label", "paths": ["src"], "count": True},
                {"cmd": "read", "path": "src/diff.rs", "lines": "1933:1933"},
                {"cmd": "find", "pattern": "node_modules/astro", "paths": [FIXTURES["5"][0]]}]
    aliases = [{"cmd": "find", "pattern": "rows_label", "path": "src", "count": True},
               {"cmd": "read", "file": "src/diff.rs", "lines": "1933:1933"},
               {"cmd": "find", "pattern": "node_modules/astro", "path": FIXTURES["5"][0]}]
    calls = [{"tool": "bykit_" + cmd["cmd"], "args": {k: v for k, v in cmd.items() if k != "cmd"}}
             for cmd in aliases]
    frames = [{"id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "antigravity-ide", "version": "2"}}},
        {"method": "notifications/initialized"}, {"id": 2, "method": "tools/list"}]
    for i, args in enumerate([{"requests": requests}, {"requests": aliases}, {"calls": calls}], 3):
        frames.append({"id": i, "method": "tools/call",
                       "params": {"name": "bykit_batch", "arguments": args}})
    stdin = "".join(json.dumps({"jsonrpc": "2.0", **f}) + "\n" for f in frames)
    opts = ["--batch-only"] if batch_only else []
    output = run(env, cwd, "bykit", "mcp", *opts, stdin=stdin)
    data = {f["id"]: f["result"] for f in map(json.loads, output.splitlines())}
    tools = data[2]["tools"]
    check(len(tools) == (1 if batch_only else 8), "catalog size")
    batch = next(t for t in tools if t["name"] == "bykit_batch")
    schema = batch["inputSchema"]
    check("requests" in schema["required"], "required field")
    check(not data[3].get("isError"), "canonical plan failed")
    result = data[3]["content"][0]["text"]
    check(all(s in result for s in ('const SPACES:', 'node_modules/astro', 'sql.rs')), "bad batch")
    if legacy:
        check(all(data[i].get("isError") for i in (4, 5)), "expected unpatched 0.4.29")
    else:
        for i in (4, 5):
            check(not data[i].get("isError") and data[i]["content"] == data[3]["content"],
                  f"alias request {i} differs from canonical result")
    info = {"version": data[1]["serverInfo"]["version"], "catalog": len(tools),
            "canonical": True, "recovered": not legacy}
    if cache is not None:
        info.update(cachedDescriptionMatches=cache.get("description") == batch["description"],
                    cachedSchemaMatches=cache.get("parameters") == schema)
    return info


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--rg", type=Path, default=shutil.which("rg"))
    parser.add_argument("--legacy", type=Path, help="unpatched 0.4.29 binary")
    parser.add_argument("--cached-schema", type=Path, help="optional Antigravity bykit_batch.json")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if not args.rg:
        parser.error("use --rg to provide ripgrep")
    cache = json.loads(args.cached_schema.read_text(encoding="utf-8-sig")) if args.cached_schema else None
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()
        cwd = root / "fixture"
        snapshot(cwd)
        profiles = {"off": profile(root / "off", rg=args.rg),
                    "on": profile(root / "on", args.binary, args.rg)}
        isolated = profile(root / "isolated", args.binary)
        report = {"fixture": REVISION, "scope": "offline CLI, setup, stdio and synthetic hooks",
                  "sha256": {k: hashlib.sha256(p.read_bytes()).hexdigest()
                             for k, p in {"rg": args.rg, "bykit": args.binary}.items()},
                  "rg": run(profiles["off"], cwd, "rg", "--version").splitlines()[0],
                  "orders": [], "answers": {}, "hooks": {}}
        for order in (("off", "on"), ("on", "off")):
            for arm in order:
                for task, raw in CASES.items():
                    argv = shlex.split(raw)
                    if arm == "on":
                        argv[:1] = ["bykit", "find"]
                    report["answers"][task] = answer(task, run(profiles[arm], cwd, *argv))
            report["orders"].append(order)
        for task, raw in CASES.items():
            answer(task, run(isolated, cwd, "bykit", *shlex.split(raw)))
        report["noExternalRg"] = len(CASES)
        for agent in AGENTS:
            report["hooks"][agent] = replay(isolated, cwd, agent)
        report["mcp"] = [mcp(isolated, cwd, mode, cache=cache) for mode in (False, True)]
        report["installation"] = installation(root, args.binary)
        if args.legacy:
            old = profile(root / "legacy", args.legacy)
            report["legacy"] = [mcp(old, cwd, mode, legacy=True, cache=cache) for mode in (False, True)]
    text = json.dumps(report, indent=2) + "\n"
    if args.output:
        args.output.write_text(text, encoding="utf-8")
    else:
        print(text, end="")


if __name__ == "__main__":
    main()
