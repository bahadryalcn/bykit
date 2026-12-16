"""Offline checks only. Never launch models or change the installed CLI."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import choice_sessions as cs


class ChoiceSessionTests(unittest.TestCase):
    def setUp(self):
        self.data = json.loads((cs.ARCHIVE / "runs.json").read_text(encoding="utf8"))

    def test_inspection_follow_up_matches_frozen_controls(self):
        archive = cs.ARCHIVE.parent / "2026-12-15-inspect"
        data = json.loads((archive / "runs.json").read_text(encoding="utf8"))
        self.assertEqual(cs.report(data), (archive / "sessions.md").read_text(encoding="utf8"))
        self.assertEqual(data["probe"]["sha256"], data["costs"]["candidate"]["sha256"])
        for run in data["runs"].values():
            self.assertTrue(run["context"]["--inspect TABLE"])
            self.assertEqual(len(run["observed"]), len(run["events"]))
        # A refusal must change the score without making its usage disappear.
        data["runs"]["s2b"].update(output="declined", correct=False, strictJson=False)
        self.assertIn("| New candidate | 5/6 | 571620 | 128273 | 80262 | 18 |", cs.report(data))

    def test_archive_and_fixed_budget(self):
        self.assertEqual(len(self.data["runs"]), 12)
        self.assertEqual(cs.report(self.data), (cs.ARCHIVE / "sessions.md").read_text(encoding="utf8"))
        run = self.data["runs"].pop("s1a")
        with self.assertRaisesRegex(ValueError, "attempts"):
            cs.report(self.data)
        self.data["runs"].update(s1a=run, retry=run)
        with self.assertRaisesRegex(ValueError, "attempts"):
            cs.report(self.data)

    def test_drift(self):
        for key, value in [("prompt", "different"), ("executed", "other"), ("guide", False),
                           ("context", {}), ("discovery", -1), ("seconds", float("nan")),
                           ("providerTokens", 1), ("netTokens", 1), ("nativeRows", [[1, 2, 0, 1]])]:
            with self.subTest(field=key), patch.dict(self.data["runs"]["h2b"], {key: value}):
                with self.assertRaises(ValueError):
                    cs.report(self.data)
        self.data["runs"]["s1b"]["requested"]["options"][0]["value"] = "high"
        with self.assertRaisesRegex(ValueError, "effort"):
            cs.report(self.data)

    def test_refusal_keeps_cost_outside_pair(self):
        run = self.data["runs"]["t2b"]
        run.update(output="declined", correct=False, strictJson=False)
        table, pairs = cs.report(self.data).split("## Candidate")
        self.assertIn(f'candidate | no | {run["providerTokens"]}', table)
        self.assertNotIn('Settlement | ' + run["executed"], pairs)

    def test_strict_json(self):
        for text in ['{"n":true}', '{"n":1.0}', '{"n":2,"n":1}', 'Answer: {"n":1}', None]:
            self.assertFalse(cs.exact_answer(text, {"n": 1}))
        self.assertTrue(cs.exact_answer('{"n":1}', {"n": 1}))

    def test_reuse_only_exact_frozen_controls(self):
        self.data["baseline"] = cs.ARCHIVE.name
        with self.assertRaisesRegex(ValueError, "unexpected attempts"):
            cs.report(self.data)
        self.data["runs"] = {k: v for k, v in self.data["runs"].items() if k.endswith("b")}
        self.assertEqual(cs.report(self.data).count("| uninstalled |"), 6)
        with patch.dict(self.data, baseline="../other"):
            with self.assertRaisesRegex(ValueError, "Invalid baseline"):
                cs.report(self.data)
        self.data["files"]["ledger.db"] = self.data["filesAfter"]["ledger.db"] = "0" * 64
        with self.assertRaisesRegex(ValueError, "Baseline"):
            cs.report(self.data)

    def test_fixture_mutation(self):
        self.data["filesAfter"]["ledger.db"] = "0" * 64
        with self.assertRaisesRegex(ValueError, "Fixture"):
            cs.report(self.data)
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp).resolve() / "fixture"
            with patch.object(cs, "LAB", folder), patch("builtins.print"):
                cs.prepare()
                cs.prepare()
                (folder / "settings.json").write_text("{}")
                with self.assertRaisesRegex(ValueError, "Changed fixture"):
                    cs.prepare()
                (folder.parent / "manifest.json").unlink()
                with self.assertRaisesRegex(ValueError, "synthetic fixture"):
                    cs.prepare()
