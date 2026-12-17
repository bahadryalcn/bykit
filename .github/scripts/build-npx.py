"""Package a verified MCPB as a script-free MCP launcher or the global CLI."""
import argparse
import gzip
import hashlib
import io
import json
from pathlib import Path
import re
import tarfile
import zipfile

SCRIPTS = Path(__file__).resolve().parent


def npm_readme(version):
    """Reuse the public tool list and pin npx to the version inside this archive."""
    readme = (SCRIPTS.parents[1] / "README.md").read_text(encoding="utf-8")
    tools = readme.partition("\n## Tools\n")[2].split("\n## ", 1)[0]
    bullets = [line for line in tools.splitlines() if line.startswith("- `bykit_")]
    template = (SCRIPTS / "npm-readme.md").read_text(encoding="utf-8")
    if not bullets or template.count("<!-- tools -->") != 1 or template.count("bykit@VERSION") != 1:
        raise ValueError("Expected a Tools list and npm README placeholders")
    return template.replace("<!-- tools -->", "\n".join(bullets)).replace("bykit@VERSION", "bykit@" + version).encode()


def add(archive, name, data, mode=0o644):
    entry = tarfile.TarInfo("package/" + name)
    entry.mode = mode
    entry.size = len(data)
    archive.addfile(entry, io.BytesIO(data))


def build(source, npm=False):
    name = re.fullmatch(r"bykit-v(\d+\.\d+\.\d+(?:-[\w.-]+)?)\.mcpb", source.name)
    if not name:
        raise ValueError("Expected bykit-vX.Y.Z.mcpb")
    version = name[1]
    raw = source.read_bytes()
    checksum = hashlib.sha256(raw).hexdigest() + "  " + source.name
    if checksum not in source.with_name("SHA256SUMS").read_text().splitlines():
        raise ValueError("Missing or incorrect release checksum")
    package = "bykit" if npm else "bykit-mcp"
    target = source.with_name(f"{package}-{version}.tgz")
    manifest = {
        "name": package,
        "version": version,
        "license": "MIT",
        "private": True,
        "bin": {package: "start.cjs"},
        "repository": "github:bahadryalcn/bykit",
    }
    if npm:
        del manifest["private"]
        server = json.loads((SCRIPTS / "server.template.json").read_bytes())
        manifest.update({
            "mcpName": server["name"],
            "description": "Native CLI and read-only MCP server for code search, Git diffs, logs and structured data.",
            "homepage": server["websiteUrl"],
            "repository": {"type": "git", "url": "git+https://github.com/bahadryalcn/bykit.git"},
            "bugs": {"url": "https://github.com/bahadryalcn/bykit/issues"},
            "keywords": ["cli", "mcp", "code-search", "developer-tools", "rust"],
            "os": ["linux", "darwin", "win32"],
            "cpu": ["x64", "arm64"],
            "engines": {"node": ">=18"},
            "scripts": {"postinstall": "node start.cjs --npm-postinstall"},
        })
    with zipfile.ZipFile(io.BytesIO(raw)) as bundle:
        if json.loads(bundle.read("manifest.json"))["version"] != version:
            raise ValueError("MCPB version mismatch")
        with gzip.GzipFile(str(target), "wb", mtime=0) as compressed:
            with tarfile.open(fileobj=compressed, mode="w") as archive:
                add(archive, "package.json", json.dumps(manifest).encode())
                add(archive, "LICENSE", bundle.read("LICENSE"))
                if npm:
                    add(archive, "README.md", npm_readme(version))
                launcher = Path(__file__).with_name(
                    "bykit-cli.cjs" if npm else "bykit-mcp.cjs"
                ).read_text(encoding="utf-8")
                add(archive, "start.cjs", launcher.encode(), 0o755)
                for binary in ("bykit.exe", "darwin-arm64", "darwin-x64",
                               "linux-arm64", "linux-x64"):
                    path = "server/" + binary
                    # Keep an actual bykit executable name for hook migration and
                    # MCP clients whose PATH does not include node or npm.
                    dest = path + "/bykit" if npm and binary != "bykit.exe" else path
                    add(archive, dest, bundle.read(path), 0o755)
    print(hashlib.sha256(target.read_bytes()).hexdigest(), target)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    parser.add_argument("--npm", action="store_true", help="Build the public CLI package")
    args = parser.parse_args()
    build(args.source, npm=args.npm)
