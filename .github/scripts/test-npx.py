"""Check an npx tarball or HTTPS URL from an unrelated, clean workspace."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def smoke(package, npm=False):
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
        expected = {"read", "find", "symbol", "diff", "sql", "json", "log", "batch"}
        assert {t["name"] for t in data[2]["tools"]} == {"bykit_" + n for n in expected}
        assert "workspace-marker" in json.dumps(data[3])
        print(data[0]["serverInfo"], "8 tools, workspace read OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("package")
    parser.add_argument("--npm", action="store_true", help="Install and test the full CLI")
    args = parser.parse_args()
    smoke(args.package, npm=args.npm)
