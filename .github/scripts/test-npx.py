"""Check an npx tarball or HTTPS URL from an unrelated, clean workspace."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def smoke(package):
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
        result = subprocess.run(
            [shutil.which("npx.cmd" if os.name == "nt" else "npx"), "-y", package],
            cwd=root, text=True, input="\n".join(messages) + "\n",
            stdout=subprocess.PIPE, check=True, timeout=120,
            env={**os.environ, "npm_config_cache": str(root / "cache")},
        )
        replies = [json.loads(line) for line in result.stdout.splitlines()]
        data = {reply["id"]: reply["result"] for reply in replies}
        expected = {"read", "find", "symbol", "diff", "sql", "json", "log", "batch"}
        assert {t["name"] for t in data[2]["tools"]} == {"bykit_" + n for n in expected}
        assert "workspace-marker" in json.dumps(data[3])
        print(data[0]["serverInfo"], "8 tools, workspace read OK")


if __name__ == "__main__":
    smoke(sys.argv[1])
