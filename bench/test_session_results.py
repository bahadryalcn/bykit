import copy
import unittest
from itertools import permutations

import session_results as sessions


def series(names, count):
    return [{"name": name, "samples": [{"ms": n + 1, "status": "verified"} for n in range(count)]}
            for name in names]


class ReleaseSessions(unittest.TestCase):
    def setUp(self):
        self.features = {
            "environment": {"bykit": "bykit test", "sha256": "abc", "system": "Windows"},
            "browser": {"orders": list(permutations(sessions.BROWSER)) * 2,
                        "cleanup": [], "arms": series(sessions.BROWSER, 12)},
            "probes": series(sessions.PROBES, 5), "errors": [],
        }
        self.worker = {
            "bykit_version": "bykit test", "bykit_sha256": "abc",
            "platform": {"system": "Windows"}, "config": {"worker_file_cache": False},
            "overall": {"all_byte_exact": True, "warm_worker_recycled": False,
                        "probes": {"managed_recycle": {"passed": True}}},
            "tasks": [{"name": name,
                       "cold_first": {"oneshot_ms": [11] * 10, "worker_ms": [15] * 10},
                       "warm_repeats": {"oneshot_ms": [10] * 20, "worker_ms": [1] * 20}}
                      for name in sessions.WORKER],
        }

    def test_medians_use_paired_cli_baselines(self):
        data = sessions.collect(self.features, self.worker)
        result = sessions.summarize(data, "bykit test", "abc")
        self.assertEqual(result["browser"][0]["ms"], 6.5)
        self.assertEqual(result["probes"][0]["ms"], 3)
        self.assertEqual(result["worker"][0], {
            "name": "read_lines", "coldCli": 11, "first": 15, "warmCli": 10, "warm": 1,
        })

    def test_incomplete_stale_and_invalid_samples(self):
        report = sessions.collect(self.features, self.worker)
        for version, sha in [("old", "abc"), ("bykit test", "other")]:
            with self.assertRaises(ValueError):
                sessions.summarize(report, version, sha)
        for sample in (0, -1, True, float("nan"), float("inf")):
            bad = copy.deepcopy(report)
            bad["worker"]["read_lines"]["first"][0] = sample
            with self.assertRaises(ValueError):
                sessions.summarize(bad, "bykit test", "abc")
        report["browser"]["CLI"]["ms"].pop()
        with self.assertRaises(ValueError):
            sessions.summarize(report, "bykit test", "abc")

    def test_failed_verification_or_cleanup_stops_export(self):
        for target, key, value in [
            (self.features["browser"], "cleanup", ["still running"]),
            (self.features["browser"]["arms"][0]["samples"][0], "status", "failed"),
            (self.worker["overall"], "all_byte_exact", False),
            (self.worker["overall"], "warm_worker_recycled", True),
            (self.worker, "bykit_sha256", "other"),
        ]:
            old = target[key]
            target[key] = value
            with self.assertRaises(ValueError):
                sessions.collect(self.features, self.worker)
            target[key] = old
