"""Check an npx tarball or HTTPS URL from an unrelated, clean workspace."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile


def check_setup(package, root, env):
    """Exercise the actual npm lifecycle without touching the runner's agents."""
    client = shutil.which("npm.cmd" if os.name == "nt" else "npm")
    home = root / "agent home"
    (home / ".claude").mkdir(parents=True)
    rules = home / ".claude/CLAUDE.md"
    rules.write_text("Existing rules\n")
    settings = home / ".claude/settings.json"
    settings.write_text('{"unrelated":true}')
    env = {**env, "HOME": str(home), "USERPROFILE": str(home),
           "LOCALAPPDATA": str(home / "local"), "APPDATA": str(home / "roaming"),
           "XDG_STATE_HOME": str(home / "state"), "XDG_CONFIG_HOME": str(home / "config"),
           "BYKIT_STATS": "off", "BYKIT_NO_SETUP": "0"}
    for variant in ("local", "disabled", "ignored", "global"):
        prefix = root / ("test " + variant)
        prefix.mkdir()
        args = [client, "install", "--prefix", str(prefix), "--no-audit", "--no-fund",
                "--foreground-scripts", "--ignore-scripts" if variant == "ignored" else "--ignore-scripts=false"]
        if variant != "local":
            # npm matches a release archive by its URL, a registry package by name.
            args.extend(["--global", "--allow-scripts=" + package])
        subprocess.run([*args, package], cwd=prefix, check=True, timeout=120,
                       env={**env, "BYKIT_NO_SETUP": "1" if variant == "disabled" else "0"})
        if variant != "global":
            assert rules.read_text() == "Existing rules\n" and not (home / ".claude.json").exists()
            assert json.loads(settings.read_text()) == {"unrelated": True}
    assert rules.read_text().startswith("Existing rules") and rules.read_text().count("bykit:start") == 1
    # Claude gets the hook and no MCP server.
    assert not (home / ".claude.json").exists()
    config = json.loads(settings.read_text())
    hook = config["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
    assert config["unrelated"] and "hook claude" in hook
    binary = hook.split(" hook claude")[0].strip('"')
    assert Path(binary).is_file()
    subprocess.run([binary, "setup", "--global", "--uninstall"], cwd=home,
                   check=True, env=env, timeout=30)
    assert "bykit:start" not in rules.read_text()
    assert json.loads(settings.read_text()) == {"unrelated": True}


def smoke(package, npm=False, expected_version=None):
    if not package.startswith("https://"):
        package = Path(package).resolve().as_uri()
    requests = [
        ("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                        "clientInfo": {"name": "test", "version": "1"}}),
        ("notifications/initialized", {}),
        ("tools/list", {}),
        ("tools/call", {"name": "bykit_batch", "arguments": {
            "requests": [{"cmd": "read", "path": "fixture.txt"}]}}),
    ]
    messages = []
    for index, (method, params) in enumerate(requests):
        message = {"jsonrpc": "2.0", "method": method, "params": params}
        if not method.startswith("notifications/"):
            message["id"] = index
        messages.append(json.dumps(message))
    with tempfile.TemporaryDirectory(prefix="bykit workspace ") as temp:
        root = Path(temp)
        (root / "fixture.txt").write_text("workspace-marker")
        env = {**os.environ, "npm_config_cache": str(root / "cache")}
        if npm:
            check_setup(package, root, env)
            prefix = root / "global"
            subprocess.run(
                [shutil.which("npm.cmd" if os.name == "nt" else "npm"),
                 "install", "--global", "--prefix", str(prefix), "--ignore-scripts",
                 "--no-audit", "--no-fund", package],
                cwd=root, env=env, check=True, timeout=120,
            )
            binary = prefix / ("bykit.cmd" if os.name == "nt" else "bin/bykit")
            version = subprocess.check_output([str(binary), "--version"], text=True, cwd=root)
            assert version.startswith("bykit "), version
            contents = subprocess.check_output(
                [str(binary), "read", "fixture.txt"], text=True, cwd=root,
            )
            assert "workspace-marker" in contents
            assert subprocess.run([str(binary), "--invalid-option"], cwd=root,
                                  stderr=subprocess.PIPE).returncode != 0
            command = [str(binary), "mcp"]
        else:
            command = [shutil.which("npx.cmd" if os.name == "nt" else "npx"), "-y", package]
        result = subprocess.run(
            command,
            cwd=root, text=True, input="\n".join(messages) + "\n",
            stdout=subprocess.PIPE, check=True, timeout=120,
            env=env,
        )
        replies = [json.loads(line) for line in result.stdout.splitlines()]
        data = {reply["id"]: reply["result"] for reply in replies}
        if expected_version:
            assert data[0]["serverInfo"]["version"] == expected_version, data[0]["serverInfo"]
        expected = {"read", "find", "symbol", "diff", "sql", "json", "log", "batch"}
        actual = {t["name"] for t in data[2]["tools"]}
        assert actual == {"bykit_" + n for n in expected}
        if npm:
            installed = prefix / ("node_modules" if os.name == "nt" else "lib/node_modules") / "bykit"
            manifest = json.loads((installed / "package.json").read_bytes())
            server = json.loads(Path(__file__).with_name("server.template.json").read_bytes())
            assert manifest["mcpName"] == server["name"]
            readme = (installed / "README.md").read_text(encoding="utf-8")
            tools = readme.partition("\n## Tools\n")[2].split("\n## ", 1)[0]
            listed = re.findall(r"^- `(bykit_\w+)` - \S.+$", tools, re.M)
            assert sorted(listed) == sorted(actual), listed
            config = json.loads(readme.partition("```json\n")[2].split("```", 1)[0])
            assert config["mcpServers"]["bykit"] == {
                "command": "npx", "args": ["-y", "bykit@" + data[0]["serverInfo"]["version"], "mcp"]}
        assert "workspace-marker" in json.dumps(data[3])
        print(data[0]["serverInfo"], "8 tools, workspace read OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("package")
    parser.add_argument("--expect-version")
    parser.add_argument("--npm", action="store_true", help="Install and test the full CLI")
    args = parser.parse_args()
    smoke(args.package, npm=args.npm, expected_version=args.expect_version)
