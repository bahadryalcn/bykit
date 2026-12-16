"""Synthetic provider results only. No model or live account is required."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

if __package__:
    from . import provider_turns as pt
else:
    import provider_turns as pt


def capture():
    return {"answer": '{"spaces":16}', "correct": True,
            "tools": ["execute: bykit find PRIVATE"], "context": {"used": 175},
            "metrics": [{"inputTokens": 320, "outputTokens": 15, "cacheReadTokens": 200,
                         "cacheWriteTokens": 0}]}


def audit(arm="on"):
    return {"model": "t", "task": "3", "key": "t3#1", "arm": arm, "tools": 1,
            "timestampMs": 500 if arm == "on" else 1500, "hostTurnMs": 1000, "calls": 2,
            "tokens": 335, "output": 15, "cacheRead": 200, "commandError": [],
            "rgFailed": False}


class ProviderTurnTests(unittest.TestCase):
    def test_preview_builds_keep_the_exact_version_in_runtime_evidence(self):
        version = "0.4.30-preview.47"
        observed = pt.runtime_evidence({"runtime": {"bykitVersion": version}})
        self.assertEqual(observed["bykitVersion"], version)
        for invalid in ("0.4.30-preview.0", "0.4.30-preview.47/extra", "preview", 47):
            with self.assertRaises(ValueError):
                pt.runtime_evidence({"runtime": {"bykitVersion": invalid}})
        with self.assertRaises(ValueError):
            pt.runtime_evidence({"runtime": {"rgVersion": version}})

    def test_child_evidence_never_infers_loaded_from_configured_or_success_from_completed(self):
        row = dict(audit(), exitCodes=[1], runtime={
            "modelVersion": "6.1", "hookConfigured": True, "bykitVersion": "0.4.29",
            "shell": "pwsh", "loadedBykitTools": ["bykit_find"], "path": "PRIVATE",
        })
        observed = pt.turn("on", "t3#1", dict(capture(), status="completed"), row)
        self.assertTrue(observed["firstToolError"])
        self.assertEqual(observed["errorClass"], "nonzero_exit")
        self.assertEqual(observed["runtime"]["modelVersion"], "6.1")
        self.assertIsNone(observed["runtime"]["hookLoaded"])
        self.assertNotIn("PRIVATE", str(observed))
        for invalid in ({"exitCodes": [False]}, {"exitCodes": [0], "commandError": [0]},
                        {"runtime": {"loadedBykitTools": ["external"]}},
                        {"runtime": {"shell": "private-path"}}):
            with self.assertRaises(ValueError):
                pt.turn("on", "t3#1", capture(), dict(audit(), **invalid))

    def test_answers_ignore_order_but_enforce_types_and_distinguish_format(self):
        reverse = '{"files":{"src/sql/inspect.rs":2,"src/sql.rs":3}}'
        self.assertEqual(pt.check_answer("4", reverse), (True, True))
        self.assertEqual(pt.check_answer("4", "```json\n" + reverse + "\n```"), (True, False))
        for bad in ('{"spaces":16.0}', '{"spaces":16,"spaces":16}', '{"spaces":16,"a":1}',
                    '{"spaces":true}', 'extra {"spaces":16}'):
            self.assertFalse(pt.check_answer("3", bad)[0])
        self.assertEqual(pt.check_answer("3", None), (None, None))

    def test_cache_accounting_and_context_are_separate(self):
        result = pt.turn("on", "t3#1", capture(), audit())
        self.assertEqual(result["tokens"], 335)
        self.assertEqual(result["input"], 120)
        self.assertEqual(result["meter"], "cross_checked")
        raw = capture()
        raw["metrics"][0].update(inputTokens=70, cacheWriteTokens=50)
        claude = pt.counters("h", raw, audit())
        self.assertEqual((claude["input"], claude["cacheWrite"], claude["tokens"]), (70, 50, 335))
        raw["metrics"] = []
        self.assertIsNone(pt.counters("g", raw, {})["tokens"])
        native = pt.counters("g", raw, audit())
        self.assertEqual(native["inputPlusWrites"], 120)
        self.assertIsNone(native["cacheWrite"])
        self.assertEqual(native["meter"], "audit_only")

    def test_conflicting_counters_are_excluded(self):
        result = pt.counters("t", capture(), dict(audit(), tokens=999))
        self.assertEqual(result["meter"], "conflict")
        self.assertIsNone(result["tokens"])

    def test_tool_followups_are_not_automatically_retries(self):
        raw = dict(capture(), tools=["execute: Find PRIVATE", "read: PRIVATE", "read: PRIVATE"])
        meta = dict(audit(), tools=3, calls=4, commandError=[0], rgFailed=True)
        r = pt.turn("on", "t3#1", raw, meta)
        self.assertEqual(r["initialRoute"], "rg_unavailable")
        self.assertTrue(r["firstToolError"])
        self.assertEqual(r["moreToolsAfterError"], 2)
        self.assertIsNone(r["confirmedRetries"])
        self.assertEqual(r["modelCalls"], 4)
        meta.update(retryIndices=[1])
        self.assertEqual(pt.turn("on", "t3#1", raw, meta)["confirmedRetries"], 1)
        meta.update(commandError=[3])
        with self.assertRaises(ValueError):
            pt.turn("on", "t3#1", raw, meta)

    def test_route_is_first_title_only(self):
        for title, route in [("execute: cd private && bykit find", "bykit_cli"),
                             ("MCP Tool bykit_batch", "bykit_batch"),
                             ("mcp__bykit__bykit_find", "bykit_direct"),
                             ("search: Find bykit_batch", "native_search"),
                             ("read: PRIVATE", "native_read"),
                             ("execute: rg -c", "rg")]:
            self.assertEqual(pt.initial_route([title, "execute: bykit read"], False), route)

    def test_no_comparisons_for_unmatched_or_blocked_runs(self):
        arms = {"on": {"t3#1": capture(), "t3#2": dict(capture(), answer="bad", metrics=[])},
                "off": {"t3#1": capture()}}
        bad = dict(audit("off"), commandError=[0], rgFailed=True)
        report = pt.report(arms, {"records": [bad, audit()]})
        group = report["groups"][0]
        self.assertIsNone(group["tokenSavingsPct"])
        self.assertTrue({"rg_unavailable", "unmatched_trials", "answer_or_format",
                         "unverified_counters"}.issubset(group["comparisonBlockedBy"]))
        self.assertEqual(group["on"]["tokens"]["known"], 1)
        self.assertIsNone(group["on"]["tokens"]["total"])
        self.assertEqual(group["on"]["turns"], 2)

    def test_duplicate_trials_and_reused_sessions_rejected(self):
        raw = dict(capture(), sessionId="PRIVATE")
        with self.assertRaises(ValueError):
            pt.report({"on": {"t3#1": raw}, "off": {"t3#1": raw}}, {})
        with self.assertRaises(ValueError):
            pt.report({"on": {"t3#1": raw}, "off": {}}, {"records": [audit(), audit()]})

    def test_archive_to_report_does_not_copy_private_strings(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            for arm in pt.ARMS:
                raw = dict(capture(), sessionId="PRIVATE" + arm, answer="PRIVATE")
                (root / f"B{arm}.json").write_text(json.dumps({"t3#1": raw}), encoding="utf8")
            (root / "bycoda_run.mjs").write_text("  3: 'PRIVATE',\n", encoding="utf8")
            audit_path = root / "audit.json"
            audit_path.write_text(json.dumps({"records": [audit("off"), audit()]}), encoding="utf8")
            result = pt.analyze(root, audit_path)
            self.assertNotIn("PRIVATE", json.dumps(result))
            self.assertFalse(result["manifest"]["3"]["runnerPromptMatches"])
            self.assertEqual(result["armOrder"], "on_first")
            self.assertEqual(result["groups"][0]["on"]["tokens"]["total"], 335)
            self.assertIsNone(result["groups"][0]["tokenSavingsPct"])


if __name__ == "__main__":
    unittest.main()
