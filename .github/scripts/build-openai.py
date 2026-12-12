"""Build the desktop plugin from a checked Bykit release MCPB and SHA256SUMS."""
import hashlib
import json
from pathlib import Path
import sys
import zipfile


def build(folder):
    root = Path(__file__).resolve().parents[2] / "plugins" / "openai"
    version = json.loads((root / "plugin.json").read_bytes())["version"]
    source = folder / f"bykit-v{version}.mcpb"
    checksum = hashlib.sha256(source.read_bytes()).hexdigest()
    if f"{checksum}  {source.name}" not in (folder / "SHA256SUMS").read_text().splitlines():
        raise ValueError("MCPB checksum mismatch or missing release checksum")
    dest = folder / f"bykit-openai-v{version}.zip"
    with zipfile.ZipFile(source) as bundle, zipfile.ZipFile(dest, "w") as plugin:
        for name in ("plugin.json", "mcp.json", "server.cjs", "skills/bykit/SKILL.md"):
            plugin.write(root / name, name, compress_type=zipfile.ZIP_DEFLATED)
        plugin.writestr("assets/icon.png", bundle.read("icon.png"))
        for name in ("LICENSE", "server/bykit.exe", "server/darwin-arm64",
                     "server/darwin-x64", "server/linux-arm64", "server/linux-x64"):
            plugin.writestr(bundle.getinfo(name), bundle.read(name))
    print(dest)


if __name__ == "__main__":
    build(Path(sys.argv[1]))
