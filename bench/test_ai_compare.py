"""Offline tests. Do not start Codex or use the user's login."""

import json
import os
import re
import shutil
import sqlite3
import sys
import tempfile
import unittest
from contextlib import closing
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ai_antigravity as agy
import ai_compare as lab


class ComparisonTests(unittest.TestCase):
    @unittest.skipUnless(
        os.name == "nt" and shutil.which("sqlite3.exe"), "Windows SQLite tools required"
    )
    def test_sql_clients_are_isolated_from_user_profile_and_fixture(self):
        with lab.fixture_dir() as base:
            env = lab.trial_environment(dict(os.environ), base, "sql")
            for name in ("python.exe", "sqlite3.exe"):
                client = Path(shutil.which(name, path=env["PATH"]))
                self.assertTrue(client.is_relative_to(base / "state"))
            self.assertFalse((base / "state/sql-bin/python/Lib/site-packages").exists())
            self.assertNotIn("bykit", lab.COMMON_GUIDANCE.lower())

    def test_antigravity_usage_adds_cache_once_and_requires_all_steps(self):
        turn = {
            "input_tokens": 30,
            "output_tokens": 8,
            "thinking_tokens": 6,
            "cache_read_tokens": 45,
            "total_tokens": 38,
        }
        result = agy.normalize_usage(turn, [turn])
        self.assertEqual(result["total"], 83)
        self.assertEqual(result["uncachedInput"], 30)
        self.assertEqual(result["input_tokens"], 75)
        with self.assertRaises(ValueError):
            agy.normalize_usage(turn, [])
        with self.assertRaises(ValueError):
            agy.normalize_usage(turn, [{**turn, "cache_read_tokens": 0}])

    def test_native_reads_and_missing_exit_codes_are_not_failed_commands(self):
        row = {
            "steps": [
                {"name": "read_file"},
                {
                    "name": "run_command",
                    "info": {
                        "parameters": {"CommandLine": "node -v"},
                        "output": "Command exited with code 0.",
                    },
                },
                {
                    "name": "run_command",
                    "info": {
                        "parameters": {"CommandLine": "rg x"},
                        "output": "Command exited with code 1.",
                    },
                },
                {
                    "name": "run_command",
                    "info": {
                        "parameters": {"CommandLine": "rg y"},
                        "output": "Output truncated",
                    },
                },
            ]
        }
        self.assertEqual(
            lab.command_results(row), (["node -v", "rg x", "rg y"], [0, 1, None])
        )

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name) / "lab"
        lab.prepare(self.root)
        self.before = lab.fixture_hashes(self.root)

    def test_timing_merges_parallel_shell_intervals_and_flags_missing_ids(self):
        def event(key, phase):
            return {
                "type": "item." + phase,
                "item": {"type": "command_execution", "id": key},
            }

        events = [
            event("a", "started"),
            event("b", "started"),
            event("b", "completed"),
            event("a", "completed"),
            event("c", "started"),
            event("c", "completed"),
        ]
        result = lab.timing(events, [10, 20, 31, 42, 50, 60], 100)
        self.assertEqual(result["firstCommandMs"], 10)
        self.assertEqual(result["shellWindowMs"], 42)
        self.assertEqual(result["outsideShellMs"], 58)
        partial = lab.timing(events[1:], [20, 31, 42, 50, 60], 100)
        self.assertEqual(partial["unpairedEvents"], 1)
        self.assertIsNone(partial["shellWindowMs"])
        self.assertIsNone(partial["outsideShellMs"])

    def test_streamed_events_and_trial_temp(self):
        env = lab.trial_environment(dict(os.environ), self.root.parent)
        if os.name == "nt":
            for key in ("TMP", "TEMP", "TMPDIR"):
                self.assertEqual(Path(env[key]), self.root.parent / "scratch")
        code = (
            "import json,sys; assert sys.stdin.read() == 'trial'; "
            "print(json.dumps(dict(type='turn.completed')),flush=True)"
        )
        events, info = lab.timed_exec(
            [sys.executable, "-c", code], "trial", self.root, env
        )
        self.assertEqual(events, [{"type": "turn.completed"}])
        self.assertEqual(info["outsideShellMs"], info["wallMs"])
        self.assertIsNone(info["firstCommandMs"])

    def test_lookup_rejects_changed_files_and_wrong_values(self):
        answer = json.dumps(lab.ANSWERS["lookup"])
        self.assertTrue(lab.grade("lookup", answer, self.root, self.before)[0])
        self.assertFalse(lab.grade("lookup", "{}", self.root, self.before)[0])
        (self.root / "extra").write_text("extra")
        self.assertFalse(lab.grade("lookup", answer, self.root, self.before)[0])

    def test_retries_are_a_separate_live_trial_with_a_late_failure(self):
        from collections import Counter

        self.assertNotIn("repeats", lab.SCENARIOS)
        self.assertNotIn("logs/retries.log", self.before)
        self.assertEqual(lab.LIVE_TASKS.keys(), lab.LIVE_ANSWERS.keys())
        root = self.root.parent / "retries"
        lab.prepare(root, "repeats")
        before = lab.fixture_hashes(root)
        lines = (root / "logs/retries.log").read_text().splitlines()
        errors = [(n, line) for n, line in enumerate(lines, 1) if "ERROR" in line]
        counts = Counter(re.search(r"code=(\w+)", line)[1] for _, line in errors)
        last, line = errors[-1]
        answer = dict(counts=counts, lastLine=last, lastOrder=line.split("order=")[1])
        self.assertTrue(lab.grade("repeats", json.dumps(answer), root, before)[0])
        counts["TIMEOUT"] = 1
        self.assertFalse(lab.grade("repeats", json.dumps(answer), root, before)[0])

    def test_scenario_answers_match_the_generated_fixture(self):
        self.assertEqual(lab.SCENARIOS.keys(), lab.ANSWERS.keys())

        def source(path):
            return (self.root / path).read_text(encoding="utf8")

        worker = source("config/worker.toml")
        scale = source("config/tiers.yaml").split("scale:")[1]
        files = {
            "maxAttempts": int(re.search(r"max_attempts = (\d+)", worker)[1]),
            "backoffMs": int(re.search(r"backoff_ms = (\d+)", worker)[1]),
            "scaleSeats": int(re.search(r"max_seats: (\d+)", scale)[1]),
            "channel": re.search(
                r"RELEASE_CHANNEL = '([^']+)'", source("src/banner.js")
            )[1],
        }
        metric = re.search(
            r"metric_5_113\(x\).*?x \* (\d+)\) % (\d+)", source("src/analytics_5.js")
        )
        multiplier, modulus = map(int, metric.groups())
        sources = [
            p.read_text(encoding="utf8") for p in (self.root / "src").rglob("*.js")
        ]
        errors = [
            line for line in source("logs/worker.log").splitlines() if " ERROR " in line
        ]
        uri = (self.root / "data/orders.sqlite").as_uri() + "?mode=ro"
        with closing(sqlite3.connect(uri, uri=True)) as db:
            rows = db.execute(
                "SELECT a.name, SUM(o.total_cents) FROM accounts a JOIN orders o "
                "ON a.id=o.account_id WHERE o.status='unpaid' GROUP BY a.id "
                "ORDER BY 2 DESC"
            ).fetchall()
        for task, answer in {
            "files": files,
            "symbol": {
                "multiplier": multiplier,
                "modulus": modulus,
                "result": 19 * multiplier % modulus,
            },
            "count": {
                "headerFiles": sum("X-Legacy-Tax-Mode" in s for s in sources),
                "metricFunctions": sum(s.count("function metric_") for s in sources),
            },
            "log": {
                "errors": len(errors),
                "orders": [re.search(r"order=(\w+)", line)[1] for line in errors],
                "shippingFee": int(re.search(r"fee_cents=(\d+)", " ".join(errors))[1]),
            },
            "sql": {
                "account": rows[0][0],
                "cents": rows[0][1],
                "allCents": sum(r[1] for r in rows),
            },
        }.items():
            self.assertTrue(
                lab.grade(task, json.dumps(answer), self.root, self.before)[0], task
            )
            self.assertFalse(lab.grade(task, "{}", self.root, self.before)[0], task)

    @unittest.skipUnless(shutil.which("node"), "Requires Node with permission support")
    def test_repair_checked_independently(self):
        answer = '{"fixed":true}'
        for file, old, new in [
            ("tax.js", " <= 0)", " <= 0 || taxExempt)"),
            ("tax.js", " + (taxExempt ? 100 : 0)", ""),
            (
                "pricing.js",
                "computeTax(subtotalCents",
                "computeTax(discountedSubtotalCents",
            ),
        ]:
            path = self.root / "src" / file
            path.write_text(path.read_text().replace(old, new))
        self.assertTrue(lab.grade("repair", answer, self.root, self.before)[0])
        # A change that passes the visible examples but fails the hidden coupon case.
        path.write_text(
            path.read_text().replace(
                "computeTax(discountedSubtotalCents",
                "computeTax(discountedSubtotalCents + couponCents",
            )
        )
        self.assertFalse(lab.grade("repair", answer, self.root, self.before)[0])

    def test_counts_actual_usage_once(self):
        usage = {
            "input_tokens": 88,
            "cached_input_tokens": 63,
            "output_tokens": 14,
            "reasoning_output_tokens": 5,
        }
        event = {"type": "turn.completed", "usage": usage}
        report = lab.summarize([event])
        self.assertEqual(report["total"], 102)
        self.assertEqual(report["uncachedInput"], 25)
        with self.assertRaises(ValueError):
            lab.summarize([event, event])
        with self.assertRaises(ValueError):
            lab.summarize(
                [event, {"type": "item.completed", "item": {"type": "mcp_tool_call"}}]
            )

    def test_evidence_and_mixed_trials(self):
        arms = {
            key: [
                {
                    "task": task,
                    "prompt": prompt,
                    "cleanContext": True,
                    "guidance": "local",
                    "fixture": "shared",
                    "requestedModel": "example",
                    "effort": "medium",
                    "commands": [],
                    "bykitCalls": [],
                    "binary": None if key == "raw" else key,
                    "input_tokens": 11,
                    "cached_input_tokens": 9,
                    "uncachedInput": 2,
                    "output_tokens": 3,
                    "total": 14,
                    "toolCalls": 1,
                    "correct": True,
                }
                for task, prompt in lab.PROMPTS.items()
            ]
            for key in ("raw", "base", "new")
        }
        report = lab.compare(arms)
        self.assertTrue(report["allCorrect"])
        self.assertEqual(report["totals"]["raw"]["total"], 42)
        for rows in arms.values():
            for row in rows:
                row["tempPolicy"] = "private"
                row["timing"] = {"wallMs": 20, "shellWindowMs": 3, "outsideShellMs": 17}
        arms["raw"][0]["timing"].update(shellWindowMs=None, outsideShellMs=None)
        totals = lab.compare(arms)["totals"]
        self.assertIsNone(totals["raw"]["shellWindowMs"])
        self.assertEqual(totals["raw"]["wallMs"], 60)
        self.assertEqual(totals["new"]["outsideShellMs"], 51)
        arms["new"][0]["correct"] = False
        self.assertFalse(lab.compare(arms)["allCorrect"])
        for key, value in [
            ("commands", ["bykit find"]),
            ("bykitCalls", ["run"]),
            ("guidance", "Bykit first"),
            ("prompt", "different"),
            ("cleanContext", False),
            ("fixture", "other"),
            ("tempPolicy", "inherited"),
            ("requestedModel", "different"),
            ("effort", "low"),
            ("total", 23),
        ]:
            with self.subTest(key=key):
                row = arms["raw"][0]
                old = row[key]
                row[key] = value
                with self.assertRaises(ValueError):
                    lab.compare(arms)
                row[key] = old

    def test_paired_rounds_keep_misses_and_reject_bad_or_incomplete_pairs(self):
        for number in (1, 2):
            for arm in ("raw", "new"):
                for task, prompt in lab.SCENARIOS.items():
                    missed = number == 2 and task == "sql" and arm == "new"
                    record = {
                        "task": task,
                        "prompt": prompt,
                        "cleanContext": True,
                        "fixture": "shared",
                        "requestedModel": "test",
                        "effort": "low",
                        "commands": [],
                        "guidance": "local",
                        "bykitCalls": [] if arm == "raw" or missed else ["read"],
                        "binary": None if arm == "raw" else "candidate",
                        "correct": not missed,
                        "input_tokens": 20,
                        "cached_input_tokens": 15,
                        "uncachedInput": 5,
                        "output_tokens": 3,
                        "total": 23,
                        "toolCalls": 1,
                    }
                    path = self.root / f"{number}-{arm}-{task}.json"
                    path.write_text(json.dumps(record))
        report = lab.compare_rounds(self.root)
        self.assertFalse(report["allCorrect"])
        self.assertEqual(report["tasks"]["sql"]["new"]["correct"], 1)
        self.assertEqual(report["tasks"]["sql"]["new"]["trialsUsingBykit"], 1)
        self.assertEqual(report["totals"]["new"]["total"], 23 * 2 * len(lab.SCENARIOS))
        self.assertEqual(
            report["rounds"][1]["raw"]["uncachedPlusOutput"], 8 * len(lab.SCENARIOS)
        )
        control = self.root / "2-raw-sql.json"
        original = control.read_text()
        steps = [
            {
                "name": "run_command",
                "info": {"parameters": {"CommandLine": "bykit read f"}},
            }
        ]
        control.write_text(json.dumps({**json.loads(original), "steps": steps}))
        with self.assertRaisesRegex(ValueError, "Control references"):
            lab.compare_rounds(self.root)
        control.write_text(original)
        for key, wrong in (
            ("reportedModel", "unrequested"),
            ("binary", "other"),
            ("task", "repair"),
            ("uncachedInput", 20),
            ("effort", "medium"),
            ("sqlRuntime", "different"),
        ):
            path.write_text(json.dumps({**record, key: wrong}))
            with self.assertRaises(ValueError):
                lab.compare_rounds(self.root)
        path.unlink()
        with self.assertRaises(FileNotFoundError):
            lab.compare_rounds(self.root)


if __name__ == "__main__":
    unittest.main()
