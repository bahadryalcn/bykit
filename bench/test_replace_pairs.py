"""Write guarantees and byte checks for the opt-in replacement comparison."""
import contextlib
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import compare as C


class ReplacementPairs(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.src = self.root / "src"
        self.src.mkdir()
        self.before = {"a.tsx": b"useTranslation\r\n", "b.tsx": b"useTranslation twice useTranslation",
                       "engine.ts": b"untouched"}
        for name, data in self.before.items():
            (self.src / name).write_bytes(data)

    def tree(self):
        return {p.name: p.read_bytes() for p in self.src.iterdir()}

    def test_python_rollback_restores_first_file_after_second_move_fails(self):
        move = os.replace
        moves = []

        def fail_second(source, target):
            moves.append(target.name)
            if target.name == "b.tsx":
                raise PermissionError("locked")
            return move(source, target)

        with contextlib.chdir(self.root), patch("os.replace", fail_second):
            with self.assertRaisesRegex(PermissionError, "locked"):
                exec(C.PY_ROLLBACK, {})
        self.assertEqual(moves, ["a.tsx", "b.tsx", "a.tsx"])
        self.assertEqual(self.tree(), self.before)

    def test_two_separate_baselines_and_complete_byte_checks(self):
        def run(arms, env, runs, warm, mirrored):
            self.assertTrue(mirrored)
            self.assertEqual(len(arms), 4)
            normal, rollback, direct, inplace = (a.steps[0] for a in arms)
            self.assertEqual(direct["cmd"], normal["cmd"] + ["--bench-in-place"])
            self.assertEqual(direct["env"]["BYKIT_BENCH_REPLACE_ROOT"], str(self.root.resolve()))
            self.assertNotIn("env", normal)
            for arm, reference in zip(arms, [rollback, rollback, inplace, inplace]):
                arm.steps[0]["setup"]()
                self.assertEqual(self.tree(), self.before)
                with contextlib.chdir(self.root):
                    exec(reference["stdin"], {})
                self.assertTrue(arm.check())
                arm.found.append(arm.check())
                arm.times.append(0.1)
                (self.src / "engine.ts").write_bytes(b"unexpected")
                self.assertFalse(arm.check())
                (self.src / "engine.ts").write_bytes(self.before["engine.ts"])
                (self.src / "extra").touch()
                self.assertFalse(arm.check())

        with patch.object(C.Report, "p"):
            result = C.task_replace(self.root, {}, "bykit", {}, C.Report(), 1, 0, runner=run, pairs=True)
        self.assertEqual(set(result), {"rollback", "in_place"})
        for group in result.values():
            self.assertEqual([row["base"] for row in group], [True, False])
        self.assertEqual(self.tree(), self.before)

    def test_bad_arm_cannot_be_ranked(self):
        def bad_run(arms, *args, **kwargs):
            for arm in arms:
                arm.times.append(0.1)
                arm.found.append(arm is not arms[2])

        with patch.object(C.Report, "p"), self.assertRaisesRegex(RuntimeError, "bench-in-place"):
            C.task_replace(self.root, {}, "bykit", {}, C.Report(), 1, 0, runner=bad_run, pairs=True)
