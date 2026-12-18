"""Build a standalone MCPB and matching Registry metadata from release archives."""
import hashlib
import json
from pathlib import Path
import re
import sys
import tarfile
import zipfile

ROOT = Path(__file__).resolve().parents[2]
TARGETS = {
    "aarch64-apple-darwin": "darwin-arm64",
    "x86_64-apple-darwin": "darwin-x64",
    "aarch64-unknown-linux-gnu": "linux-arm64",
    "x86_64-unknown-linux-gnu": "linux-x64",
    "x86_64-pc-windows-msvc": "bykit.exe",
}
LAUNCHER = """#!/bin/sh
set -eu
case "$(uname -s)" in
  Darwin) os=darwin ;;
  Linux) os=linux ;;
  *) echo "Unsupported Bykit platform" >&2; exit 1 ;;
esac
case "$(uname -m)" in
  arm64|aarch64) arch=arm64 ;;
  x86_64|amd64) arch=x64 ;;
  *) echo "Unsupported Bykit architecture" >&2; exit 1 ;;
esac
exec "$(dirname "$0")/$os-$arch" "$@"
"""


def write(bundle, name, data, mode=0o644):
    entry = zipfile.ZipInfo(name)
    entry.create_system = 3
    entry.external_attr = (0o100000 | mode) << 16
    bundle.writestr(entry, data, compress_type=zipfile.ZIP_DEFLATED)


def build(folder, tag):
    if not re.fullmatch(r"v\d+\.\d+\.\d+(?:-[\w.-]+)?", tag):
        raise ValueError("Expected a version tag such as v0.4.19")
    registry = json.loads(Path(__file__).with_name("server.template.json").read_bytes())
    registry["version"] = tag[1:]
    path = folder / f"bykit-{tag}.mcpb"
    manifest = {
        "manifest_version": "0.3", "name": "bykit", "display_name": "Bykit",
        "version": tag[1:], "description": registry["description"],
        "author": {"name": "bahadryalcn"}, "license": "MIT", "icon": "icon.png",
        "compatibility": {"platforms": ["darwin", "linux", "win32"]},
        "tools": [
            {"name": "bykit_find", "description": "Search one or more paths for a regex or literal pattern, or list files."},
            {"name": "bykit_read", "description": "Read a file by line range, symbol name, line anchor, outline, or full contents."},
            {"name": "bykit_symbol", "description": "Find declarations by name across source files, optionally including bodies."},
            {"name": "bykit_json", "description": "Query keys or paths inside JSON, YAML, or TOML files."},
            {"name": "bykit_sql", "description": "Run read-only SQL queries, schema inspection, or profiling on SQLite, CSV, or JSONL."},
            {"name": "bykit_diff", "description": "Inspect Git diffs, staged changes, or single-file patches."},
            {"name": "bykit_log", "description": "Search saved log files with ranked keyword queries or regular expressions."},
            {"name": "bykit_batch", "description": "Run 1 to 32 independent read-only lookups in one cached parallel call."},
        ],
        "server": {
            "type": "binary", "entry_point": "server/bykit",
            "mcp_config": {
                "command": "${__dirname}/server/bykit", "args": ["mcp"],
                "platform_overrides": {"win32": {"command": "${__dirname}/server/bykit.exe", "args": ["mcp"]}},
            },
        },
    }
    with zipfile.ZipFile(path, "w") as bundle:
        write(bundle, "manifest.json", json.dumps(manifest, indent=2))
        write(bundle, "LICENSE", (ROOT / "LICENSE").read_bytes())
        write(bundle, "icon.png", (ROOT / "site/assets/bykit-icon-512.png").read_bytes())
        write(bundle, "server/bykit", LAUNCHER, 0o755)
        for target, name in TARGETS.items():
            stem = folder / f"bykit-{tag}-{target}"
            if name.endswith(".exe"):
                with zipfile.ZipFile(f"{stem}.zip") as archive:
                    binary = archive.read("bykit.exe")
            else:
                with tarfile.open(f"{stem}.tar.gz", "r:gz") as archive:
                    member = archive.getmember("bykit")
                    if not member.isfile():
                        raise ValueError(f"Expected regular file in {stem}")
                    binary = archive.extractfile(member).read()
            write(bundle, "server/" + name, binary, 0o755)
    package = registry["packages"][0]
    package["version"] = registry["version"]
    package["identifier"] = f"{registry['repository']['url']}/releases/download/{tag}/{path.name}"
    package["fileSha256"] = hashlib.sha256(path.read_bytes()).hexdigest()
    (folder / "server.json").write_text(json.dumps(registry, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    build(Path(sys.argv[1]), sys.argv[2])
