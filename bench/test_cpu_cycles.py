"""Tests for bench/cpu_cycles.py (no real binaries or Windows calls needed)."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cpu_cycles


class CpuCyclesTests(unittest.TestCase):
    def test_case_args_match_compare_cases(self):
        self.assertEqual(cpu_cycles.case_args("outline", "small"), ["read", "src/engine.ts", "--outline"])
        self.assertEqual(
            cpu_cycles.case_args("symbol", "small"),
            ["read", "src/engine.ts", "--symbol", "Engine.method15", "--no-line-numbers"],
        )
        self.assertEqual(cpu_cycles.case_args("find", "small"), ["find", "useTranslation", "."])
        self.assertEqual(cpu_cycles.case_args("sql-schema", "small"), ["sql", "app.db"])
        self.assertEqual(cpu_cycles.case_args("version", "small"), ["--version"])
        with self.assertRaises(ValueError):
            cpu_cycles.case_args("unknown", "small")

    def test_measure_pair_alternates_and_excludes_warmup(self):
        seen = []

        def fake_runner(cmd, cwd, env):
            seen.append(cmd[0])
            idx = len(seen)
            if cmd[0] == "OLD":
                return 0, b"outline", b"", 28_000_000 + idx * 1000, 0.0, 12.0
            return 0, b"outline", b"", 28_500_000 + idx * 1000, 15.625, 12.5

        res = cpu_cycles.measure_pair(
            "OLD", "NEW", ["read", "src/engine.ts", "--outline"],
            Path("."), {}, runs=4, warmup=2, runner=fake_runner,
        )
        # 6 rounds total: alternating OLD/NEW on even rounds and NEW/OLD on odd rounds.
        self.assertEqual(
            seen,
            ["OLD", "NEW", "NEW", "OLD", "OLD", "NEW", "NEW", "OLD", "OLD", "NEW", "NEW", "OLD"],
        )
        self.assertEqual(res["rounds"], 4)
        self.assertEqual(res["warmup"], 2)
        self.assertTrue(res["identicalOutput"])
        self.assertEqual(res["mismatches"], 0)
        self.assertEqual(res["cycles"]["old"]["n"], 4)
        self.assertEqual(res["cycles"]["new"]["n"], 4)
        self.assertAlmostEqual(res["cycles"]["pairedMedianDiff"], 500_000.0, delta=2_000.0)
        self.assertAlmostEqual(res["wallMs"]["pairedMedianDiff"], 0.5, places=6)
        text = cpu_cycles.format_report("outline", "small", res)
        self.assertIn("M cycles", text)
        self.assertIn("tick CPU ms", text)
        self.assertIn("identical", text)

    def test_output_mismatch_is_flagged(self):
        def fake_runner(cmd, cwd, env):
            out = b"a" if cmd[0] == "OLD" else b"b"
            return 0, out, b"", 10_000_000, 0.0, 5.0

        res = cpu_cycles.measure_pair(
            "OLD", "NEW", ["read", "src/engine.ts", "--outline"],
            Path("."), {}, runs=3, warmup=0, runner=fake_runner,
        )
        self.assertFalse(res["identicalOutput"])
        self.assertEqual(res["mismatches"], 3)

    def test_nonzero_exit_raises(self):
        def fake_runner(cmd, cwd, env):
            return 2, b"", b"bad flag", 1_000_000, 0.0, 1.0

        with self.assertRaises(RuntimeError):
            cpu_cycles.measure_pair("OLD", "NEW", ["--bad"], Path("."), {}, runs=1, warmup=0, runner=fake_runner)


if __name__ == "__main__":
    unittest.main()
