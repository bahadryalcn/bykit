import json
from pathlib import Path
import unittest

from publish_matrix import markdown, offline_script


ROOT = Path(__file__).resolve().parent.parent


class PublishedMatrixTests(unittest.TestCase):
    def test_offline_data_matches_download(self):
        source = ROOT / "site/assets/benchmark-data.json"
        self.assertEqual(source.with_suffix(".js").read_text(encoding="utf-8"),
                         offline_script(json.loads(source.read_bytes())))

    def test_github_table_matches_website_data(self):
        dataset = json.loads((ROOT / "site/assets/benchmark-data.json").read_bytes())
        table = (ROOT / "docs/benchmark-tables.md").read_text(encoding="utf-8")
        self.assertEqual(table, "\n".join(markdown(dataset)) + "\n")

    def test_same_workload_on_two_platforms_keeps_separate_tables(self):
        row = dict(suite="Usual tools", workload="Read a file", scale="small", variant="bykit read",
                   writtenTokens=10, outputTokens=20, tokens=30, medianMs=1, p90Ms=2,
                   coverageLabel="100%", status="complete")
        rows = [dict(row, platform="windows"), dict(row, platform="linux", medianMs=3)]
        dataset = dict(environment="test", measuredAt="today", rows=rows)
        sections = "\n".join(markdown(dataset)).split("\n## ")[1:]
        self.assertEqual(len(sections), 2)
        for section, platform, time in zip(sections, ["Windows", "Linux"], [1, 3]):
            self.assertTrue(section.startswith(platform + " · Usual tools"))
            self.assertEqual(section.count("| Read a file |"), 1)
            self.assertIn(f"| 30 | {time} |", section)


if __name__ == "__main__":
    unittest.main()
