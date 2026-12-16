"""Validate the counterbalanced model trial from frozen, numeric records."""
import json
import unittest

import prepare_repeat
import repeat_report as report


class RepeatTrialTests(unittest.TestCase):
    def test_counterbalance_and_tasks(self):
        for model in report.NAMES:
            trials = list(prepare_repeat.plan(model))
            self.assertEqual(len(dict(trials)), 40)
            for task in "12":
                sessions = [(k, p) for k, p in trials if k[-2] == task]
                self.assertEqual([key[-1] for key, _ in sessions[::2]].count("a"), 5)
                for (a, p), (b, q) in zip(sessions[::2], sessions[1::2]):
                    self.assertEqual(a[:-1], b[:-1])
                    self.assertEqual({a[-1], b[-1]}, {"a", "b"})
                    self.assertEqual(p.splitlines()[1:], q.splitlines()[1:])

    def test_answer_format_and_values_are_separate(self):
        target = {"feeBps": 163, "fixed": 12}
        text = json.dumps(target)
        self.assertEqual(report.score(text, target), (True, True))
        self.assertEqual(report.score("Answer\n" + text, target), (True, False))
        self.assertEqual(report.score("typescript\n" + text + "\n{}", target), (False, False))
        self.assertEqual(report.score("{}", target), (False, True))
        self.assertEqual(report.score("", target), (False, False))

    def test_measurements_pair_within_round(self):
        pairs = [({"x": a}, {"x": b}) for a, b in [(10, 11), (20, 1), (30, 30)]]
        row = report.compare(pairs, "x")
        self.assertEqual((row["a"], row["b"], row["pct"]), (20, 11, -45))
        self.assertEqual((row["lower"], row["higher"], row["equal"]), (1, 1, 1))
        self.assertEqual(row["pairedDelta"], 0)
        self.assertIsNone(report.compare([], "x"))

    def test_archive(self):
        root = report.ARCHIVE
        saved = json.loads((root / "runs.json").read_text(encoding="utf8"))
        first = json.loads((root.parent / "2026-12-15/runs.json").read_text(encoding="utf8"))
        self.assertEqual(saved["fixture"], first["fixture"])
        prompts = dict(pair for m in report.NAMES for pair in prepare_repeat.plan(m))
        self.assertEqual(saved["runs"].keys(), prompts.keys())
        for key, row in saved["runs"].items():
            with self.subTest(key=key):
                self.assertEqual(row["prompt"], prompts[key])
                self.assertIn("medium", [v["value"] for v in row["requested"]["options"]])
                self.assertEqual(row["executed"], prepare_repeat.MODELS[key[2]])
                usage = row["usage"]
                self.assertEqual(row["providerTokens"], usage["inputTokens"] + usage["outputTokens"])
                self.assertEqual(row["netTokens"], row["providerTokens"] - usage["cachedInputTokens"])
                self.assertEqual(row["terminalCalls"], len(row["terminalEvents"]))
                attempts = sum(len(e["tools"]) for e in row["terminalEvents"])
                missing = sum(bool(e["missing"]) for e in row["terminalEvents"])
                self.assertEqual(attempts, len(row["commands"]) + missing)
                self.assertGreater(row["seconds"], 0)
                self.assertTrue(row["nativeVerified"])
                self.assertEqual(list(map(sum, zip(*row["nativeRows"]))), [usage[f] for f in report.FIELDS])
                for c in row["commands"]:
                    self.assertEqual(c["argv"][0] == "bykit", key.endswith("b"))
                    self.assertGreaterEqual(c["cpuMs"], 0)
                    self.assertGreater(c["peakBytes"], 0)
                    self.assertGreater(c["ms"], 0)
        summary = report.summarize(saved["runs"])
        for group in summary["groups"].values():
            self.assertEqual(len(group["aFirst"]), 5)
            self.assertEqual(len(group["included"]) + len(group["excluded"]), 10)
            for pair in group["included"]:
                for arm in "ab":
                    row = summary["trials"][pair + arm]
                    self.assertTrue(row["verified"] and row["correct"] and row["commands"])
        self.assertEqual(summary, json.loads((root / "summary.json").read_text(encoding="utf8")))
        self.assertEqual(report.markdown(summary), (root / "README.md").read_text(encoding="utf8"))
