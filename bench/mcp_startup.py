"""Measure serialized MCP metadata, excluding host-specific wrappers and prompts."""
import json
import os
import subprocess
import sys
from pathlib import Path

from tokens import LABEL, count


def measure(binary, args):
    requests = [
        {"jsonrpc": "2.0", "id": i, "method": method, "params": {}}
        for i, method in enumerate(["initialize", "tools/list"], 1)
    ]
    result = subprocess.run(
        [binary, "mcp", *args], check=True, capture_output=True,
        env={**os.environ, "BYKIT_STATS": "off"},
        input=b"".join(json.dumps(r).encode() + b"\n" for r in requests),
        timeout=20,
    )
    init, listing = [json.loads(line)["result"] for line in result.stdout.splitlines()]
    tools = listing["tools"]
    assert len(tools) == (1 if args else 8)
    assert all(t["annotations"]["readOnlyHint"] for t in tools)
    assert "bykit_batch" in [t["name"] for t in tools]
    metadata = json.dumps([init, listing], ensure_ascii=False, separators=(",", ":"))
    return dict(version=init["serverInfo"]["version"], tools=len(tools),
                bytes=len(metadata.encode()), tokens=count(metadata))


if __name__ == "__main__":
    binary = sys.argv[1] if len(sys.argv) > 1 else "bykit"
    if Path(binary).is_file():
        binary = str(Path(binary).resolve())
    print(json.dumps(dict(tokenizer=LABEL, default=measure(binary, []),
                          batch_only=measure(binary, ["--batch-only"])), indent=2))
