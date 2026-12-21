import json
from pathlib import Path
import runpy
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]
stamp = runpy.run_path(str(ROOT / ".github/scripts/preview.py"))["stamp"]


class PreviewReleaseTests(unittest.TestCase):
    def test_stamp_only_changes_the_package_being_built(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name in ("Cargo.toml", "Cargo.lock", "plugins/openai/plugin.json"):
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_bytes((ROOT / name).read_bytes())
            original = (root / "Cargo.lock").read_text(encoding="utf-8")
            stable = json.loads((root / "plugins/openai/plugin.json").read_bytes())["version"]
            major, minor, patch = stable.split(".")
            for invalid in ("", "-1", "0", "2.1", "latest", "12\n"):
                with self.assertRaises(ValueError):
                    stamp(root, invalid, f"v{stable}")
            version = stamp(root, "46", f"v{stable}")
            self.assertEqual(version, f"{major}.{minor}.{int(patch)+1}-preview.46")
            for name in ("Cargo.toml", "Cargo.lock", "plugins/openai/plugin.json"):
                self.assertEqual((root / name).read_text(encoding="utf-8").count(version), 1)
            self.assertEqual((root / "Cargo.lock").read_text(encoding="utf-8").replace(version, stable), original)
            with self.assertRaises(ValueError):
                stamp(root, "47", f"v{stable}")

    def test_bumped_candidate_preserves_target_and_refuses_stale_sources(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name in ("Cargo.toml", "Cargo.lock", "plugins/openai/plugin.json"):
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_bytes((ROOT / name).read_bytes())
            package = json.loads((root / "plugins/openai/plugin.json").read_bytes())["version"]
            for invalid in ("", "latest", "v0.4.32-preview.1", "v999.0.0"):
                with self.assertRaises(ValueError):
                    stamp(root, "51", invalid)
            self.assertEqual(stamp(root, "51", "v0.0.1"), f"{package}-preview.51")
