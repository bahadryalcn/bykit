"""Package a checksum-verified Bykit MCPB for npx without npm install hooks."""
import gzip
import hashlib
import io
import json
from pathlib import Path
import re
import sys
import tarfile
import zipfile


def add(archive, name, data, mode=0o644):
    entry = tarfile.TarInfo("package/" + name)
    entry.mode = mode
    entry.size = len(data)
    archive.addfile(entry, io.BytesIO(data))


def build(source):
    name = re.fullmatch(r"bykit-v(\d+\.\d+\.\d+(?:-[\w.-]+)?)\.mcpb", source.name)
    if not name:
        raise ValueError("Expected bykit-vX.Y.Z.mcpb")
    version = name[1]
    raw = source.read_bytes()
    checksum = hashlib.sha256(raw).hexdigest() + "  " + source.name
    if checksum not in source.with_name("SHA256SUMS").read_text().splitlines():
        raise ValueError("Missing or incorrect release checksum")
    target = source.with_name(f"bykit-mcp-{version}.tgz")
    manifest = {
        "name": "bykit-mcp",
        "version": version,
        "license": "MIT",
        "private": True,
        "bin": {"bykit-mcp": "start.cjs"},
        "repository": "github:bahadryalcn/bykit",
    }
    with zipfile.ZipFile(io.BytesIO(raw)) as bundle:
        if json.loads(bundle.read("manifest.json"))["version"] != version:
            raise ValueError("MCPB version mismatch")
        with gzip.GzipFile(str(target), "wb", mtime=0) as compressed:
            with tarfile.open(fileobj=compressed, mode="w") as archive:
                add(archive, "package.json", json.dumps(manifest).encode())
                add(archive, "LICENSE", bundle.read("LICENSE"))
                launcher = Path(__file__).with_name("bykit-mcp.cjs").read_text()
                add(archive, "start.cjs", launcher.encode(), 0o755)
                for binary in ("bykit.exe", "darwin-arm64", "darwin-x64",
                               "linux-arm64", "linux-x64"):
                    path = "server/" + binary
                    add(archive, path, bundle.read(path), 0o755)
    print(hashlib.sha256(target.read_bytes()).hexdigest(), target)


if __name__ == "__main__":
    build(Path(sys.argv[1]))
