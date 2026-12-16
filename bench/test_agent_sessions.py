"""Regression checks for the archived model-selected tool comparison."""
import copy
import unittest

import agent_sessions as sessions


class SessionReportTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.install = sessions.load(sessions.ROOT / "2026-12-15-install")
        cls.rtk = sessions.load(sessions.ROOT / "2026-12-15-rtk")
        cls.candidate = sessions.load(sessions.CANDIDATE)

    def test_matrix_matches_report_and_refusals_are_not_savings(self):
        rows = sessions.summarize(self.install, self.rtk, self.candidate)
        self.assertEqual(len(rows), 30)
        self.assertEqual(sum(r["attempts"] for r in rows), 34)
        self.assertEqual(sessions.render(rows), (sessions.CANDIDATE / "sessions.md").read_text(encoding="utf8"))
        fees = rows[1]
        self.assertEqual(fees["attempts"], 3)
        self.assertIsNone(fees["success"])
        self.assertGreater(fees["attemptTokens"], 0)
        retry = next(r for r in rows if r["task"] == "Settlement" and r["arm"] == "Uninstalled"
                     and r["model"] == "Sol 6.2")
        self.assertFalse(retry["firstCorrect"])
        self.assertGreater(retry["attemptTokens"], retry["success"]["providerTokens"])

    def test_rejects_noncomparable_runs(self):
        original = self.candidate["runs"]["lab6o1d"]
        expected = sessions.answers()["1"]
        for field, bad in (("prompt", "different"), ("executed", "different"), ("nativeRows", []),
                           ("netTokens", 0), ("correct", not original["correct"])):
            with self.subTest(field=field), self.assertRaises(ValueError):
                sessions.validate({**original, field: bad}, "o", original["prompt"], expected)
        changed = copy.deepcopy(original)
        changed["requested"]["options"][0]["value"] = "high"
        with self.assertRaisesRegex(ValueError, "effort"):
            sessions.validate(changed, "o", original["prompt"], expected)

    def test_stale_context_or_different_fixture_is_rejected(self):
        candidate = copy.deepcopy(self.candidate)
        candidate["runs"]["lab6n2d"]["context"]["shortGuideFile"] = False
        with self.assertRaisesRegex(ValueError, "startup marker"):
            sessions.summarize(self.install, self.rtk, candidate)
        with self.assertRaisesRegex(ValueError, "fixtures"):
            sessions.summarize(self.install, self.rtk, {**candidate, "files": {}})
