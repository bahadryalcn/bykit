"""Offline release checks. No network, credentials or paid model calls."""

import copy
import hashlib
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import record_ai
import release_guard as guard


def release(tag, tokens=100, **other):
    return {
        "tag": tag,
        "rows": {"search": {"tokens": tokens, **other}, "read": {"tokens": 10}},
    }


def allow():
    return {
        "tag": "v0.4.33",
        "previous": "v0.4.32",
        "exceptions": [
            {
                "case": "search",
                "metric": "tokens",
                "maximum": 110,
                "reason": "Report previously missing matches for UTF-16 input",
                "followUp": "Compact repeated path names while retaining each match",
            }
        ],
    }


class ReleaseChecks(unittest.TestCase):
    def test_quick_trials_stop_at_16_and_resume_without_spending(self):
        calls = []

        def run(args, check):
            output = Path(args[args.index("--output") + 1])
            self.assertEqual(args[args.index("--model") + 1], "gpt-6.1-terra")
            calls.append(output.name)
            output.write_text('{"correct":true}', encoding="utf8")

        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            binary = directory / "bykit.exe"
            binary.touch()
            with (
                patch.object(record_ai.sys, "platform", "win32"),
                patch.object(record_ai.subprocess, "run", side_effect=run),
            ):
                for _ in range(2):
                    record_ai.live(directory, binary, hashlib.sha256(b"").hexdigest(), quick=True)
        self.assertEqual(len(calls), 16)
        self.assertEqual(calls[:4], [
            "1-raw-lookup.json", "1-new-lookup.json", "1-new-trace.json", "1-raw-trace.json"
        ])

    def test_quick_evidence_is_separate_and_keeps_full_reference_and_debt(self):
        ai = guard.load(guard.ROOT / "bench/results/ai/0.4.33.quick.json")
        full = guard.load(guard.ROOT / f"bench/results/ai/{guard.DEV_AI}.json")
        guard.check_quick(ai, full, "v0.4.33", None)
        with self.assertRaises(ValueError):
            guard.ai_rows({}, ai, ai["version"], ai["binary"])
        prev = {**self.new, "quickAI": ai, "aiReference": guard.DEV_AI,
                "nextRelease": [{"case": "search", "metric": "tokens", "target": 100}]}
        restored = guard.restore_full_reference(prev)
        self.assertEqual(restored["ai"], full)
        self.assertEqual(len(restored["rows"]), len(prev["rows"]) + 36)
        self.assertEqual(restored["nextRelease"], prev["nextRelease"])
        self.assertEqual(guard.preflight(restored, self.new)["losses"][0]["decision"], "overdue")
        for field, value in [("rounds", 2), ("binary", "0"*64), ("fixture", "0"*64)]:
            with self.assertRaises(ValueError):
                guard.check_quick({**ai, field: value}, full, "v0.4.33", None)
        for arm, column, value in [("raw", 5, 1), ("new", 6, 0), ("new", 7, 1), ("raw", 8, 1)]:
            broken = copy.deepcopy(ai)
            broken["cases"][record_ai.QUICK_MODEL]["sql"][arm][0][column] = value
            with self.assertRaises(ValueError):
                guard.check_quick(broken, full, "v0.4.33", None)

    def test_0433_waivers_exactly_match_archived_preflight(self):
        d = guard.load(guard.ROOT / "bench/results/candidates/0.4.33/e0a11dc/preflight.json")
        policy = guard.load(guard.ROOT / "bench/exceptions/v0.4.33.json")
        expected = {(r["case"], r["metric"]): r["after"] for r in d["losses"]
                    if r["decision"] == "blocked"}
        self.assertEqual(len(expected), 327)
        self.assertEqual(len(policy["exceptions"]), len(expected))
        for row in policy["exceptions"]:
            self.assertNotIn(row["metric"], guard.HARD)
            self.assertEqual(expected[(row["case"], row["metric"])], row["maximum"])

    def test_0434_exceptions_exactly_match_archived_preflight(self):
        d = guard.load(guard.ROOT / "bench/results/candidates/0.4.34/d45fd4d/preflight.json")
        policy = guard.load(guard.ROOT / "bench/exceptions/v0.4.34.json")
        expected = {(r["case"], r["metric"]): r["after"] for r in d["losses"]
                    if r["decision"] in guard.BLOCKING}
        self.assertEqual(len(expected), 493)
        self.assertEqual(len(policy["exceptions"]), len(expected))
        for row in policy["exceptions"]:
            self.assertNotIn(row["metric"], guard.HARD)
            self.assertEqual(expected[(row["case"], row["metric"])], row["maximum"])

    def test_0435_exceptions_exactly_match_archived_preflight(self):
        d = guard.load(guard.ROOT / "bench/results/candidates/0.4.35/174af13/preflight.json")
        policy = guard.load(guard.ROOT / "bench/exceptions/v0.4.35.json")
        expected = {(r["case"], r["metric"]): r["after"] for r in d["losses"]
                    if r["decision"] in guard.BLOCKING}
        self.assertEqual(len(expected), 180)
        self.assertEqual(len(policy["exceptions"]), len(expected))
        for row in policy["exceptions"]:
            self.assertNotIn(row["metric"], guard.HARD)
            self.assertEqual(expected[(row["case"], row["metric"])], row["maximum"])

    def test_same_host_fixtures_cannot_approve_a_stable_release(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "paired.json"
            args = [
                "guard",
                "--tag",
                "v0.4.33",
                "--previous-tag",
                "v0.4.32",
                "--paired-binaries",
                "old",
                "new",
                "--output",
                str(path),
            ]
            with (
                patch.object(sys, "argv", args),
                patch.object(
                    guard,
                    "measure_preview",
                    return_value=(self.old, release("v0.4.33")),
                ) as measure,
            ):
                with self.assertRaisesRegex(ValueError, "requires --preflight"):
                    guard.main()
                measure.assert_not_called()
                args.append("--preflight")
                self.assertEqual(guard.main(), 0)
                report = guard.load(path)
                self.assertEqual(report["referenceRows"], self.old["rows"])
                self.assertTrue(report["preflightPassed"])
                self.assertFalse(report["passed"])
                self.assertEqual(report["schema"], 0)

    def test_preflight_preserves_machine_debt_and_is_never_a_release(self):
        previous = {
            **self.old,
            "ai": {"fixture": "test"},
            "nextRelease": [{"case": "search", "metric": "tokens", "target": 98}],
        }
        previous["rows"]["ai | example | total"] = {"tokens": 10}
        snapshot = copy.deepcopy(previous)
        report = guard.preflight(previous, release("v0.4.33", 99))
        self.assertEqual(report["blocked"], 1)
        self.assertEqual(report["losses"][0]["decision"], "overdue")
        self.assertFalse(report["preflightPassed"])
        self.assertEqual(previous, snapshot)
        clean = guard.preflight(previous, release("v0.4.33", 98))
        self.assertTrue(clean["preflightPassed"])
        self.assertFalse(clean["passed"])
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "candidate.json"
            path.write_text(json.dumps({**clean, "schema": 1}))
            with self.assertRaises(ValueError):
                guard.previous_asset(path, "v0.4.33")

    def test_single_model_keeps_pair_order_and_resumes_without_extra_prompts(self):
        calls = []

        def run(args, check):
            self.assertTrue(check)
            output = Path(args[args.index("--output") + 1])
            calls.append(output.name)
            self.assertEqual(args[args.index("--model") + 1], "gpt-6.1-terra")
            output.write_text('{"correct":true}', encoding="utf8")

        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            binary = directory / "bykit.exe"
            binary.touch()
            sha = hashlib.sha256(b"").hexdigest()
            with (
                patch.object(record_ai.sys, "platform", "win32"),
                patch.object(record_ai.subprocess, "run", side_effect=run),
            ):
                for _ in range(2):
                    record_ai.live(directory, binary, sha, "gpt-6.1-terra")
                self.assertEqual(len(calls), 32)
                self.assertEqual(calls[:2], ["1-raw-lookup.json", "1-new-lookup.json"])
                self.assertEqual(
                    calls[16:18], ["2-new-lookup.json", "2-raw-lookup.json"]
                )
                self.assertFalse((directory / "astra").exists())
                bad = directory / "terra" / calls[0]
                bad.write_text('{"correct":false}', encoding="utf8")
                with self.assertRaisesRegex(ValueError, "Incorrect answer"):
                    record_ai.live(directory, binary, sha, "gpt-6.1-terra")
                self.assertEqual(len(calls), 32)

    def setUp(self):
        self.old = release("v0.4.32")
        self.new = release("v0.4.33", 101)

    def test_one_token_loss_cannot_be_hidden_by_another_case(self):
        self.new["rows"]["read"]["tokens"] = 1
        report = guard.compare(self.old, self.new)
        self.assertFalse(report["passed"])
        self.assertEqual(report["blocked"], 1)
        self.assertEqual(report["losses"][0]["case"], "search")
        self.assertTrue(guard.compare(self.old, self.old)["passed"])

    def test_removed_cases_metrics_and_quality_losses_block(self):
        for metric, before, after in [
            ("coverage", 100, 99),
            ("samples", 9, 7),
            ("complete", 1, 0),
            ("failedCommands", 0, 1),
            ("peakMb", 7, None),
            ("toolCalls", 2, 3),
        ]:
            with self.subTest(metric=metric):
                prev = release("v0.4.32", **{metric: before})
                cur = release("v0.4.33", **{metric: after})
                self.assertFalse(guard.compare(prev, cur)["passed"])
        del self.new["rows"]["read"]
        self.assertEqual(guard.compare(self.old, self.new)["blocked"], 2)
        with self.assertRaises(ValueError):
            guard.compare(self.old, release("v0.4.33", float("nan")))

    def test_exception_is_bounded_one_time_and_requires_repayment(self):
        passed = guard.compare(self.old, self.new, allow())
        self.assertEqual(passed["nextRelease"][0]["target"], 100)
        self.assertTrue(passed["passed"])
        retry = release("v0.4.36", 101)
        overdue = guard.compare(passed, retry)
        self.assertFalse(overdue["passed"])
        self.assertEqual(overdue["losses"][0]["decision"], "overdue")
        with self.assertRaises(ValueError):
            guard.compare(
                passed, retry, {**allow(), "previous": "v0.4.33", "tag": retry["tag"]}
            )
        fixed = guard.compare(passed, release("v0.4.36", 100))
        self.assertTrue(fixed["passed"])
        self.assertEqual(fixed["nextRelease"], [])

    def test_only_0434_and_0435_may_defer_an_inherited_target_and_never_a_quality_loss(self):
        passed = guard.compare(self.old, self.new, allow())
        policy = {**allow(), "previous": "v0.4.33", "tag": "v0.4.34"}
        again = guard.compare(passed, release("v0.4.34", 101), policy)
        self.assertTrue(again["passed"])
        # The target of the first release stays, and the next one has to meet it.
        self.assertEqual(again["nextRelease"][0]["target"], 100)
        self.assertEqual(again["nextRelease"][0]["since"], "v0.4.32")
        self.assertFalse(guard.compare(again, release("v0.4.35", 101))["passed"])
        third = guard.compare(again, release("v0.4.35", 101), {**policy, "previous": "v0.4.34", "tag": "v0.4.35"})
        self.assertEqual(third["nextRelease"][0]["since"], "v0.4.32")
        with self.assertRaises(ValueError):
            guard.compare(third, release("v0.4.36", 101),
                          {**policy, "previous": "v0.4.35", "tag": "v0.4.36"})
        # v0.4.36 may defer one CPU time that is below the clock tick of Windows, and nothing else.
        self.assertEqual([(case.split(" | ")[-1], metric) for case, metric in guard.DEFER_AGAIN["v0.4.36"]],
                         [("bykit find --all", "cpuMs")])
        self.assertEqual([(case.split(" (")[0], metric) for case, metric in guard.DEFER_AGAIN["v0.4.37"]],
                         [("perf | run noisy test output digest", "tokens")])
        for tag in ("v0.4.38", "v0.4.39"):
            self.assertEqual(guard.DEFER_AGAIN[tag], guard.DEFER_AGAIN["v0.4.37"])
        # Over its limit, or a lost check: no exception.
        with self.assertRaises(ValueError):
            guard.compare(passed, release("v0.4.34", 111), policy)
        before = release("v0.4.33", correct=2)
        policy["exceptions"][0].update(metric="correct", maximum=2)
        with self.assertRaises(ValueError):
            guard.compare(before, release("v0.4.34", correct=1), policy)

    def test_invalid_or_blanket_exception_cannot_publish(self):
        for field, value in [
            ("maximum", 100),
            ("case", "*"),
            ("reason", "ok"),
            ("followUp", "later"),
            ("metric", "coverage"),
        ]:
            policy = allow()
            policy["exceptions"][0][field] = value
            with self.assertRaises(ValueError):
                guard.compare(self.old, self.new, policy)
        with self.assertRaises(ValueError):
            guard.compare(self.old, self.new, {**allow(), "previous": "v0.4.31"})
        with self.assertRaises(ValueError):
            guard.compare(self.old, release("v0.4.33"), allow())
        with self.assertRaises(ValueError):
            guard.compare(
                release("v0.4.32", coverage=100),
                release("v0.4.33", coverage=99),
                {
                    **allow(),
                    "exceptions": [{**allow()["exceptions"][0], "metric": "coverage"}],
                },
            )

    def test_noise_is_visible_and_large_slowdowns_block(self):
        old = release("v0.4.32", medianMs=10, peakMb=12, cpuMs=100)
        new = release("v0.4.33", medianMs=10.2, peakMb=12.2, cpuMs=109)
        r = guard.compare(old, new)
        self.assertTrue(r["passed"])
        self.assertEqual([d["decision"] for d in r["losses"]], ["withinNoise"] * 3)
        new["rows"]["search"].update(medianMs=12, peakMb=13, cpuMs=111)
        self.assertEqual(guard.compare(old, new)["blocked"], 3)

    def test_repeated_small_losses_do_not_move_the_reference(self):
        first = release("v0.4.32", medianMs=100)
        second = guard.compare(first, release("v0.4.33", medianMs=108))
        self.assertTrue(second["passed"])
        third = guard.compare(second, release("v0.4.34", medianMs=112))
        self.assertFalse(third["passed"])
        self.assertEqual(third["losses"][0]["before"], 100)

    def test_preview_uses_three_measurements_and_does_not_drop_checks(self):
        cases = [
            {"test": {"medianMs": v, "samples": n}}
            for v, n in [(8, 8), (9, 9), (80, 9)]
        ]
        self.assertEqual(guard.combine(cases)["test"], {"medianMs": 9, "samples": 8})
        with self.assertRaises(ValueError):
            guard.combine(cases[:2])
        with self.assertRaises(ValueError):
            guard.combine([*cases[:2], {}])

    def test_incomplete_failed_or_wrong_version_baselines_cannot_pass(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "asset.json"
            for tag, ok in [("v0.4.32", False), ("v0.4.31", True)]:
                path.write_text(
                    json.dumps(
                        {**release(tag), "schema": 1, "passed": ok, "nextRelease": []}
                    )
                )
                with self.assertRaises(ValueError):
                    guard.previous_asset(path, "v0.4.32")
        perf = guard.load(guard.ROOT / "bench/results/current/windows/perf.json")
        for field, value in [
            ("tokenMethod", "estimated"),
            ("telemetry", {"sessions": 2}),
            ("benchmarks", perf["benchmarks"][:-4]),
            ("bykitVersion", "other"),
        ]:
            with self.assertRaises(ValueError):
                guard.perf_rows(
                    {**perf, field: value}, "v" + perf["bykitVersion"].split()[1]
                )
        perf["benchmarks"][0]["passed"] = False
        with self.assertRaises(ValueError):
            guard.perf_rows(perf, "v" + perf["bykitVersion"].split()[1])

    def test_ai_reference_includes_every_low_effort_trial_without_transcripts(self):
        data = guard.load(guard.ROOT / f"bench/results/ai/{guard.DEV_AI}.json")
        rows = {}
        guard.ai_rows(rows, data, guard.DEV_AI, data["binary"])
        self.assertEqual(len(rows), 4 * 9)
        self.assertEqual(
            sum(r["correct"] for k, r in rows.items() if k.endswith(" | total")), 64
        )
        for field, value in [
            ("effort", "high"),
            ("commands", []),
            ("binary", "0" * 64),
        ]:
            with self.assertRaises(ValueError):
                guard.ai_rows({}, {**data, field: value}, guard.DEV_AI, data["binary"])
        for arm, idx, value in [("new", 6, 0), ("raw", 5, 1), ("new", 2, -1)]:
            modified = copy.deepcopy(data)
            modified["cases"]["gpt-6.1-terra"]["sql"][arm][0][idx] = value
            with self.assertRaises(ValueError):
                guard.ai_rows({}, modified, guard.DEV_AI, data["binary"])
        unused = copy.deepcopy(data)
        for arms in unused["cases"]["gemini-4-neon-low"].values():
            for row in arms["new"]:
                row[5] = 0
        with self.assertRaisesRegex(ValueError, "No Bykit use"):
            guard.ai_rows({}, unused, guard.DEV_AI, data["binary"])
        del data["cases"]["gemini-4-neon-low"]["sql"]
        with self.assertRaises(ValueError):
            guard.ai_rows({}, data, guard.DEV_AI, data["binary"])

    def test_stable_snapshot_and_report_written_before_nonzero_exit(self):
        ai = guard.load(guard.ROOT / f"bench/results/ai/{guard.DEV_AI}.json")
        read = lambda path: guard.load(guard.ROOT / path)
        current = read("site/assets/benchmark-data.json")
        version = current["bykitVersion"]
        sha = read("bench/results/current/windows/bgrep.json")["sha256"]["bykit"]
        tag = "v" + version
        measured = guard.machine(tag, read)
        self.assertEqual(measured["windowsBinary"], sha)
        self.assertGreater(len(measured["rows"]), 364)
        if tag == guard.BOOTSTRAP:
            snapshot = guard.stable(tag, read, ai)
        elif (guard.ROOT / f"bench/results/ai/{version}.json").exists():
            snapshot = guard.stable(tag, read, read(f"bench/results/ai/{version}.json"))
        else:
            # An untagged candidate can be tested before paying for live trials.
            # The release path must still reject the development reference.
            with self.assertRaises(ValueError):
                guard.stable(tag, read, ai)
            snapshot = {**measured, "ai": ai}
            guard.ai_rows(snapshot["rows"], ai, guard.DEV_AI, ai["binary"])
        self.assertEqual(snapshot["windowsBinary"], sha)
        self.assertGreater(len(snapshot["rows"]), 400)
        self.assertTrue(guard.compare(snapshot, snapshot)["passed"])
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "blocked.json"
            candidate = copy.deepcopy(snapshot)
            candidate["tag"] = "v99.0.1"
            case = "ai | gpt-6.1-terra | total"
            candidate["rows"][case]["tokens"] += 1
            with (
                patch.object(
                    sys,
                    "argv",
                    [
                        "guard",
                        "--tag",
                        candidate["tag"],
                        "--previous-tag",
                        guard.BOOTSTRAP,
                        "--output",
                        str(path),
                    ],
                ),
                patch.object(guard, "load", return_value=ai),
                patch.object(guard, "bootstrap", return_value=snapshot),
                patch.object(guard, "stable", return_value=candidate),
            ):
                self.assertEqual(guard.main(), 1)
            self.assertEqual(guard.load(path)["blocked"], 1)

    def test_no_paid_calls_without_live_flag(self):
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "bykit.exe").write_bytes(b"fixture")
            with (
                patch.object(sys, "argv", ["record_ai", tmp, "--development"]),
                patch.object(record_ai, "live") as paid,
            ):
                with self.assertRaises(FileNotFoundError):
                    record_ai.main()
                paid.assert_not_called()

    def test_preview_runs_each_binary_three_times_in_alternating_order(self):
        runs = []

        def simulate(cmd, **kwargs):
            exe = Path(cmd[cmd.index("--bykit") + 1])
            runs.append(exe.name)
            measured = guard.load(
                guard.ROOT / "bench/results/current/windows/perf.json"
            )
            measured["bykitVersion"] = "bykit " + exe.name
            self.assertIn("--fixtures-only", cmd)
            self.assertTrue(kwargs["check"])
            Path(cmd[cmd.index("--json") + 1]).write_text(json.dumps(measured))

        with tempfile.TemporaryDirectory() as tmp:
            binaries = [
                Path(tmp) / version for version in ("0.4.32", "0.4.33-preview.1")
            ]
            for binary in binaries:
                binary.touch()
            with patch.object(guard.subprocess, "run", side_effect=simulate):
                old, new = guard.measure_preview(
                    binaries, ["v" + b.name for b in binaries]
                )
            a, b = [p.name for p in binaries]
            self.assertEqual(runs, [a, b, b, a, a, b])
            self.assertTrue(guard.compare(old, new)["passed"])
            self.assertEqual(len(new["samples"]["previous"]), 3)

    def test_release_upload_comes_after_guard_and_includes_the_asset(self):
        workflow = (guard.ROOT / ".github/workflows/release.yml").read_text(
            encoding="utf8"
        )
        self.assertLess(
            workflow.index("benchmark-release.sh"), workflow.index("gh release create")
        )
        self.assertIn('test -s "bykit-$TAG-benchmarks.json"', workflow)
        self.assertIn("sha256sum bykit-* server.json > SHA256SUMS", workflow)
        self.assertIn("release-assets/bykit-*-benchmarks.json", workflow)
