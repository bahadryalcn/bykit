"""Synthetic paired evidence for the release guard. Nothing is measured here."""

import copy
import json
import subprocess
import sys
import tempfile
import unittest
from types import SimpleNamespace
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import paired_run
import release_guard as guard

CASE = "cli | windows | Usual tools | large | find | All matches | bykit find"
BINARY, REFERENCE = "a" * 64, "b" * 64


def release(tag, **metrics):
    row = {"tokens": 100, "medianMs": 100.0, "p95Ms": 130.0, "samples": 7, **metrics}
    return {"tag": tag, "rows": {CASE: row}}


def times(median, spikes=0, count=120):
    """Steady timings around `median`, with `spikes` slow calls of 250 ms."""
    steady = [median + (i % 5 - 2) * 0.5 for i in range(count - spikes)]
    return steady + [250.0 + i * 0.1 for i in range(spikes)]


def evidence(run, before, after, reference="v0.4.32", tag="v0.4.33", case=CASE, shift=0.0):
    # `shift` only makes two synthetic runs distinct, as two real runs are.
    shift += sum(map(ord, run)) / 100000
    order = ["reference", "candidate", "candidate", "reference"]
    return {
        "format": guard.PAIRED_FORMAT, "platform": "windows", "harness": "usual", "tag": tag,
        "reference": reference, "version": "bykit " + tag[1:], "referenceVersion": "bykit " + reference[1:],
        "binary": BINARY, "referenceBinary": REFERENCE, "source": "c" * 40, "run": run, "order": order,
        "cases": {case: {"reference": {"ms": [v + shift for v in before]},
                         "candidate": {"ms": [v + shift for v in after]}}},
    }


def pair(before, after, **options):
    return [evidence("one", before, after, **options), evidence("two", before, after, **options)]


def decisions(report):
    return {r["metric"]: r["decision"] for r in report["losses"]}


class PairedDecisions(unittest.TestCase):
    def setUp(self):
        self.old = release("v0.4.32")
        self.slow = release("v0.4.33", medianMs=140.0, p95Ms=190.0)

    def test_common_slowdown_is_cross_day_drift_not_a_regression(self):
        report = guard.compare(self.old, self.slow, paired=pair(times(140), times(140)))
        self.assertTrue(report["passed"])
        self.assertEqual(decisions(report), {"medianMs": "notReproduced", "p95Ms": "notReproduced"})
        self.assertEqual(report["losses"][0]["paired"][0]["observations"], [120, 120])
        self.assertEqual(report["nextRelease"], [])

    def test_candidate_only_slowdown_is_confirmed_and_blocks(self):
        report = guard.compare(self.old, self.slow, paired=pair(times(100), times(140)))
        self.assertFalse(report["passed"])
        self.assertEqual(decisions(report), {"medianMs": "confirmed", "p95Ms": "confirmed"})
        self.assertEqual(report["classification"]["byCase"], {"confirmed": 1})

    def test_one_off_tail_spikes_do_not_repeat(self):
        spiked = evidence("one", times(100), times(100, spikes=12))
        quiet = evidence("two", times(100), times(100))
        report = guard.compare(self.old, self.slow, paired=[spiked, quiet])
        self.assertTrue(report["passed"])
        self.assertTrue(report["losses"][1]["paired"][0]["excess"])
        self.assertEqual(decisions(report)["p95Ms"], "notReproduced")
        # The same spikes in both versions are no difference at all.
        both = pair(times(100, spikes=12), times(100, spikes=12))
        self.assertTrue(guard.compare(self.old, self.slow, paired=both)["passed"])
        again = [spiked, evidence("two", times(100), times(100, spikes=12))]
        self.assertEqual(decisions(guard.compare(self.old, self.slow, paired=again))["p95Ms"], "confirmed")

    def test_missing_or_thin_paired_data_never_passes(self):
        thin = pair(times(100, count=99), times(100, count=99))
        for paired, median, tail in [
            (None, "unresolved", "unresolved"),
            (pair(times(100), times(100))[:1], "unresolved", "unresolved"),
            (thin, "notReproduced", "unresolved"),
            (pair(times(100), times(100), reference="v0.4.31"), "unresolved", "unresolved"),
        ]:
            with self.subTest(median=median, tail=tail):
                report = guard.compare(self.old, self.slow, paired=paired)
                self.assertFalse(report["passed"])
                self.assertEqual(decisions(report), {"medianMs": median, "p95Ms": tail})
        early = guard.preflight(self.old, self.slow)
        self.assertEqual(set(decisions(early).values()), {"needsPaired"})
        self.assertFalse(early["preflightPassed"])
        self.assertEqual(early["classification"]["casesNeedingPaired"], {"v0.4.32": 1})

    def test_creep_is_compared_with_the_release_that_set_the_value(self):
        first = release("v0.4.32", p95Ms=130.0)
        second = guard.compare(first, release("v0.4.33", medianMs=108.0))
        self.assertTrue(second["passed"])
        third = release("v0.4.34", medianMs=116.0)
        # Only 7% above the previous binary, but 16% above the one that set the value.
        step = pair(times(108), times(116), reference="v0.4.33", tag="v0.4.34")
        report = guard.compare(second, third, paired=step)
        self.assertEqual(decisions(report), {"medianMs": "unresolved"})
        anchor = pair(times(100), times(116), tag="v0.4.34")
        report = guard.compare(second, third, paired=anchor)
        self.assertEqual(decisions(report), {"medianMs": "confirmed"})
        self.assertEqual(report["losses"][0]["since"], "v0.4.32")

    def test_accepted_debt_is_checked_against_its_original_target(self):
        policy = {"tag": "v0.4.33", "previous": "v0.4.32", "exceptions": [
            {"case": CASE, "metric": "medianMs", "maximum": 140.0,
             "reason": "Report matches that were silently missing before",
             "followUp": "Cache the directory walk between the two passes"}]}
        accepted = guard.compare(self.old, release("v0.4.33", medianMs=140.0), policy,
                                 paired=pair(times(100), times(140)))
        self.assertTrue(accepted["passed"])
        self.assertEqual(accepted["nextRelease"][0]["since"], "v0.4.32")
        retry = release("v0.4.34", medianMs=140.0)
        unproven = guard.compare(accepted, retry)
        self.assertEqual(decisions(unproven), {"medianMs": "unresolved"})
        still = guard.compare(accepted, retry, paired=pair(times(100), times(140), tag="v0.4.34"))
        self.assertEqual(decisions(still), {"medianMs": "overdue"})
        repaid = guard.compare(accepted, retry, paired=pair(times(100), times(101), tag="v0.4.34"))
        self.assertTrue(repaid["passed"])
        # The target stays the reference for later releases.
        self.assertEqual(repaid["losses"][0]["before"], 100.0)
        later = guard.compare(repaid, release("v0.4.35", medianMs=140.0))
        self.assertEqual(later["losses"][0]["since"], "v0.4.32")
        # An unchanged loss cannot be waived again, proven or not. The owner allowed
        # that for v0.4.34 and v0.4.35 (see bench/release-guard.md). v0.4.36 names one target.
        for tag in ("v0.4.36", "v0.5.0"):
            self.assertNotIn((CASE, "medianMs"), guard.DEFER_AGAIN.get(tag, ()))
            with self.assertRaises(ValueError):
                guard.compare(accepted, release(tag, medianMs=140.0),
                              {**policy, "tag": tag, "previous": "v0.4.33"})

    def test_strict_gates_ignore_paired_timing(self):
        for metric, value in [("tokens", 101), ("samples", 6)]:
            with self.subTest(metric=metric):
                current = release("v0.4.33", **{metric: value})
                report = guard.compare(self.old, current, paired=pair(times(100), times(100)))
                self.assertFalse(report["passed"])
                self.assertEqual(decisions(report), {metric: "blocked"})
        gone = {"tag": "v0.4.33", "rows": {}}
        self.assertEqual(set(decisions(guard.compare(self.old, gone)).values()), {"missing"})

    def test_reports_measured_side_by_side_still_block_at_once(self):
        report = guard.compare(self.old, self.slow, cross_day=False)
        self.assertEqual(set(decisions(report).values()), {"blocked"})

    def test_rival_drift_is_shown_and_never_subtracted(self):
        rival = CASE.replace("bykit find", "rg")
        old = {**self.old, "rivals": {rival: 100.0}}
        current = {**self.slow, "rivals": {rival: 140.0}}
        report = guard.compare(old, current)
        self.assertEqual(report["rivalDrift"]["windows"], {
            "bykit": {"cases": 1, "over10Percent": 1},
            "otherTools": {"cases": 1, "over10Percent": 1},
        })
        self.assertEqual(report["losses"][0]["before"], 100.0)
        self.assertFalse(report["passed"])


class EvidenceChecks(unittest.TestCase):
    def setUp(self):
        self.current = {"tag": "v0.4.33", "binaries": {"windows": BINARY}}
        self.good = evidence("one", times(100), times(100))

    def test_only_complete_interleaved_runs_of_this_candidate_count(self):
        guard.check_evidence(self.good, self.current)
        for field, value in [
            ("tag", "v0.4.34"),
            ("binary", "d" * 64),
            ("referenceBinary", BINARY),
            ("version", "bykit 0.4.30"),
            ("source", "HEAD"),
            ("order", ["reference", "candidate"]),
            ("order", ["reference", "candidate", "reference", "candidate"]),
            ("order", ["reference", "reference", "candidate", "candidate"]),
            ("cases", {CASE: {"candidate": {"ms": [1.0]}}}),
            ("cases", {CASE: {"reference": {"ms": [1.0]}, "candidate": {"ms": [float("nan")]}}}),
        ]:
            with self.subTest(field=field, value=value):
                with self.assertRaises(ValueError):
                    guard.check_evidence({**self.good, field: value}, self.current)

    def test_copied_or_mixed_runs_are_not_independent(self):
        copied = {**copy.deepcopy(self.good), "run": "two"}
        same_id = evidence("one", times(100), times(100), shift=0.01)
        other_build = {**evidence("two", times(101), times(101)), "referenceBinary": "e" * 64}
        for second in (copied, same_id, other_build):
            with self.assertRaises(ValueError):
                guard.check_independence([self.good, second])
        guard.check_independence(pair(times(100), times(100)))


    def test_only_varying_output_gets_its_token_count_from_paired_runs(self):
        case = "cli | windows | Usual tools | large | Tests | Filtered diagnostics | bykit run -- pytest"
        old = {"tag": "v0.4.34", "rows": {case: {"tokens": 100}}}
        new = {"tag": "v0.4.35", "rows": {case: {"tokens": 102}}}

        def runs(before, after):
            found = pair([1.0], [1.0], reference="v0.4.34", tag="v0.4.35", case=case)
            for i, data in enumerate(found):
                data["cases"][case] = {"reference": {"tokens": before + [100 + i]}, "candidate": {"tokens": after + [100 + i]}}
            return found

        same = guard.compare(old, new, paired=runs([100, 101, 102] * 10, [102, 101, 100] * 10))
        self.assertEqual(decisions(same), {"tokens": "notReproduced"})
        more = guard.compare(old, new, paired=runs([100, 101, 102] * 10, [101, 102, 103] * 10))
        self.assertEqual(decisions(more), {"tokens": "confirmed"})
        self.assertEqual(decisions(guard.compare(old, new)), {"tokens": "unresolved"})
        trace = "cli | windows | Agent tools | single | Network | Network trace | bykit page (1 call)"
        self.assertTrue(guard.pairable(trace, "tokens"))  # it prints request durations
        self.assertFalse(guard.pairable(trace.replace("Network trace", "Page probe"), "tokens"))
        # A command whose output is always the same is still decided from the reports.
        fixed = [{"tag": tag, "rows": {CASE: {"tokens": n}}} for tag, n in (("v0.4.34", 100), ("v0.4.35", 101))]
        self.assertEqual(decisions(guard.compare(*fixed)), {"tokens": "blocked"})


class PairedRunner(unittest.TestCase):
    def test_every_call_switches_the_build_and_other_tools_run_once(self):
        import benchenv as E
        import compare as C

        calls = []

        def once(arm, env):
            command = E._with_build(arm.steps)
            calls.append(command[0])
            return 0.001 * len(calls), "out", 2 if command[0] == "no-such-command" else 0

        saved = E.REFERENCES, E._candidate
        E.REFERENCES, E._candidate = {"v1": "old", "v2": "no-such-command"}, "new"
        try:
            arms = [C.Arm("bykit", 1, ["new", "find"]), C.Arm("rg", 1, ["rg", "find"])]
            C.measure(arms, {}, 4, 1, once)
        finally:
            E.REFERENCES, E._candidate = saved
        # A warmup with every build, then rounds that turn around. "v2" lacks the command.
        self.assertEqual(calls, ["new", "old", "no-such-command", "old", "new", "new", "old", "old", "new", "new", "old", "rg"])
        self.assertEqual((len(arms[0].times), list(arms[0].builds), len(arms[0].builds["v1"][0])), (4, ["v1"], 4))
        self.assertEqual((len(arms[1].times), arms[1].builds), (1, {}))

    def test_a_failed_candidate_ends_its_row_and_the_next_command_runs(self):
        import subprocess

        import benchenv as E
        import compare as C

        def once(arm, env):
            command = E._with_build(arm.steps)
            if command[1] == "serve":
                raise subprocess.TimeoutExpired(command, 10)
            return 0.001, "out", 0

        saved = E.REFERENCES, E._candidate
        E.REFERENCES, E._candidate = {"v1": "old"}, "new"
        try:
            arms = [C.Arm("bykit serve", 1, ["new", "serve"]), C.Arm("bykit find", 1, ["new", "find"])]
            C.measure(arms, {}, 2, 1, once)
        finally:
            E.REFERENCES, E._candidate = saved
        self.assertEqual((arms[0].skip, arms[1].skip), ("failed: TimeoutExpired", ""))
        self.assertEqual(len(arms[1].builds["v1"][0]), 2)

    def test_one_pass_gives_one_record_per_earlier_release(self):
        def run(command, check, env):
            name = command[command.index("--bykit") + 1]
            report = {"benchmarks": [{"name": "find", "passed": True, "timesMs": [1.0]},
                                     {"name": "new", "passed": name != "old1", "timesMs": [1.0]}]}
            Path(command[command.index("--json") + 1]).write_text(json.dumps(report), encoding="utf8")
            return SimpleNamespace(returncode=int(name == "old1"))

        found = paired_run.interleaved("fixtures", "new", {"v1": "old1", "v2": "old2"}, 1, 2, [], run)
        self.assertEqual(found["v1"][0], ["candidate", "reference", "reference", "candidate"])
        self.assertEqual([sorted(found[tag][1]) for tag in ("v1", "v2")], [["perf | find"], ["perf | find", "perf | new"]])
        self.assertEqual(len(found["v2"][1]["perf | new"]["reference"]["ms"]), 2)

    def test_blocks_alternate_and_every_observation_is_pooled(self):
        calls = []

        def run(command, check, env):
            self.assertEqual((check, env["BYKIT_BENCH_SAMPLES"]), (True, "1"))
            side = command[command.index("--bykit") + 1]
            calls.append(side)
            report = {"benchmarks": [{"name": "find", "passed": True, "timesMs": [1.0, 2.0]}]}
            Path(command[command.index("--json") + 1]).write_text(json.dumps(report), encoding="utf8")

        order, cases = paired_run.measure(
            "fixtures", {"reference": "old", "candidate": "new"}, 4, 2, [], run)
        self.assertEqual(calls, ["old", "new", "new", "old", "old", "new", "new", "old"])
        self.assertEqual(order[:4], ["reference", "candidate", "candidate", "reference"])
        self.assertEqual(len(cases["perf | find"]["candidate"]["ms"]), 8)
        data = {**evidence("run", [1.0], [1.0]), "order": order, "cases": cases}
        guard.check_evidence(data, {"tag": "v0.4.33"})

    def test_harness_rows_use_the_guard_case_names(self):
        row = {"platform": "windows", "suite": "Log summary", "scale": "large", "workload": "log",
               "outputScope": "Summary", "variant": "bykit run --", "tool": "bykit",
               "raw": {"ms": [3.0]}}
        dataset = {"rows": [row, {**row, "tool": "rg", "variant": "rg"}]}
        import publish_matrix

        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "report.json").write_text("{}", encoding="utf8")
            original = publish_matrix.build_dataset
            publish_matrix.build_dataset = lambda options: dataset
            try:
                found = paired_run.observations("log", Path(tmp))
            finally:
                publish_matrix.build_dataset = original
        self.assertEqual(found, {guard.case_key(row): {"ms": [3.0]}})

    def test_session_samples_keep_the_session_case_names(self):
        report = {"browser": {"CLI": {"ms": [1.0]}}, "probes": {}, "worker": {"read": {"warm": [2.0]}}}
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "report.json").write_text(json.dumps(report), encoding="utf8")
            found = paired_run.observations("sessions", Path(tmp))
        self.assertEqual(found, {"session | browser | CLI | ms": {"ms": [1.0]},
                                 "session | worker | read | warm": {"ms": [2.0]}})


if __name__ == "__main__":
    unittest.main()
