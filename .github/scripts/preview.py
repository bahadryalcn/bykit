"""Stamp a disposable build tree, leaving published benchmark versions alone."""
from pathlib import Path
import re
import sys


def stamp(root, number):
    if not re.fullmatch(r"[1-9][0-9]*", number):
        raise ValueError("Expected a positive Release workflow run number")
    manifest = root / "Cargo.toml"
    lock = root / "Cargo.lock"
    plugin = root / "plugins/openai/plugin.json"
    contents = {p: p.read_text(encoding="utf-8") for p in (manifest, lock, plugin)}
    match = re.search(r'^version = "([0-9]+)\.([0-9]+)\.([0-9]+)"$', contents[manifest], re.M)
    if not match:
        raise ValueError("Expected a stable Cargo version")
    major, minor, patch = match.groups()
    stable = ".".join(match.groups())
    version = f"{major}.{minor}.{int(patch) + 1}-preview.{number}"
    for path, prefix in ((manifest, 'name = "bykit"\nversion = "'),
                         (lock, 'name = "bykit"\nversion = "'),
                         (plugin, '"version": "')):
        needle = prefix + stable + '"'
        if contents[path].count(needle) != 1:
            raise ValueError(f"Expected one Bykit {stable} entry in {path}")
        contents[path] = contents[path].replace(needle, prefix + version + '"')
    for path, text in contents.items():
        path.write_bytes(text.encode("utf-8"))
    return version


if __name__ == "__main__":
    print(stamp(Path.cwd(), sys.argv[1]))
