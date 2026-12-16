"""The historical release lacks path-only diffs. Newer previews can be paired."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import check_cli
import compare as C


class CompactSymbolTests(unittest.TestCase):
    def test_compact_checks_the_exact_range_and_indentation(self):
        method = ["  async method1() {", *["    pass;"] * 27, "  }"]

        def inspect(arms, env, runs, warm, probed):
            self.assertEqual(arms[0].name, "bykit read --symbol")
            compact = arms[2]
            self.assertEqual(compact.steps[0]["cmd"], ["bykit", "read", "src/engine.ts", "-cs", "Engine.method1"])
            correct = "3:31\n" + "\n".join(method)
            self.assertTrue(compact.validate(correct))
            for invalid in [correct[5:], correct.replace("3:31", "2:30"),
                            correct.replace("    pass", " pass"), correct + "\nextra"]:
                self.assertFalse(compact.validate(invalid))

        with tempfile.TemporaryDirectory() as tmp, patch.object(C.E, "missing_feature", return_value=""):
            root = Path(tmp)
            (root / "src").mkdir()
            (root / "src/engine.ts").write_text("// a\n// b\n" + "\n".join(method), encoding="utf-8")
            with patch.object(C.Report, "table"):
                C.task_symbol(root, {}, "bykit", {}, C.Report(), 1, 1, {"methods": 2},
                              runner=inspect, compact=True)


class PathComparisonTests(unittest.TestCase):
    def test_short_file_requires_the_complete_patch_and_preserves_all_baseline(self):
        path = "src/a.ts"
        full = C.Arm("bykit diff --file src/a.ts --all", 10,
                     [dict(cmd=["bykit", "diff", "--file", path, "--all"])])
        arms = [full]
        expected = "diff --git a/src/a.ts b/src/a.ts\n+test"
        C.verify_diff(".", "bykit", arms, "patch", lambda text: text == expected, True)
        self.assertIs(arms[0], full)
        self.assertEqual(arms[1].steps[0]["cmd"], ["bykit", "diff", "-f", path])
        self.assertTrue(arms[1].validate(expected))
        self.assertFalse(arms[1].validate(expected + "\npage 1/2"))
        self.assertFalse(arms[1].validate(expected.splitlines()[0]))

    def test_tree_is_checked_against_every_path_and_keeps_the_flat_baseline(self):
        paths = ["src/lib/a.ts", "src/lib/b.ts", "src/app/c.ts"]
        git = C.Arm("git diff --name-only", 5, [])
        arms = [git]
        C.verify_diff(".", "bykit", arms, "paths", lambda text: C.contracts.changed_paths(text, paths), True)
        flat, tree, reference = arms
        self.assertIs(reference, git)
        self.assertEqual(flat.name, "bykit diff --name-only --all")
        self.assertEqual(tree.steps[0]["cmd"], ["bykit", "diff", "--tree", "--all"])
        output = "~42 chars\nsrc/\n  lib/\n    a.ts\n    b.ts\n  app/c.ts"
        self.assertTrue(tree.validate(output))
        self.assertTrue(flat.validate("~43 chars\n" + "\n".join(paths)))
        for invalid in [output.replace("    b.ts\n", ""), output.replace("b.ts", "a.ts"),
                        output.replace("app/c.ts", "c.ts"), output + "\n  extra.ts"]:
            self.assertFalse(tree.validate(invalid))

    def test_pair_order_is_balanced_with_multiple_competitors(self):
        for n in (3, 4, 5):
            arms = list(range(n))
            rounds = [C.round_order(arms, i, mirrored=True) for i in range(2 * n)]
            self.assertEqual(sorted(r[0] for r in rounds), sorted(arms * 2))
            for a, b in zip(rounds[::2], rounds[1::2]):
                self.assertEqual(a, b[::-1])
            self.assertEqual(C.round_order(arms, 1), arms[1:] + arms[:1])

    def compare(self, pair, previous="a.txt", direct_git=None):
        check = check_cli.Check("old", "fixture", pair_paths=pair, direct_git=direct_git)
        check.scale = "small"
        arms = [
            C.Arm("bykit diff --name-only --all", 8, [dict(cmd=["new", "diff", "--name-only", "--all"])]),
            C.Arm("git diff --name-only", 5, [dict(cmd=["git", "diff", "--name-only"])]),
        ]
        C.verify(arms, lambda text: text.strip() == "a.txt")

        def once(arm, env):
            cmd = arm.steps[0]["cmd"]
            if arm.name.endswith("(direct Git)"):
                if cmd[0] == "new":
                    self.assertEqual(arm.steps[0]["env"]["BYKIT_GIT"], direct_git)
                else:
                    self.assertEqual(cmd, [direct_git, "diff", "--name-only"])
            else:
                self.assertNotIn("BYKIT_GIT", env)
            if cmd[0] == "old":
                self.assertEqual(cmd[1:], ["diff", "--name-only", "--all"])
                return 0.015, previous, 0
            return 0.012, "a.txt", 0

        with patch.object(C, "run_once", once), patch.object(check, "p"), patch.object(C, "T", return_value=2):
            check.run(arms, {}, 3, 1)
            check.table("Changed paths (1 files)", arms, validation="paths")
        return check

    def test_release_with_no_paths_command(self):
        check = self.compare(False)
        self.assertFalse(check.failed)
        self.assertEqual(check.paired, [])
        self.assertEqual(len(check.rows), 2)
        self.assertFalse(any("previousMedianMs" in row for row in check.rows))

    def test_explicit_git_measures_both_tools_without_changing_the_defaults(self):
        check = self.compare(True, direct_git="custom-git")
        self.assertFalse(check.failed)
        self.assertEqual([r["tool"] for r in check.rows], ["bykit", "git", "bykit", "git"])
        self.assertEqual(sum("pairedDeltaMs" in r for r in check.rows), 1)
        bykit, git = check.paired[0]["directGit"]
        self.assertEqual(bykit["arm"], "bykit diff --name-only --all")
        self.assertEqual(git["arm"], "git diff --name-only")
        self.assertEqual(bykit["pairedDeltaMs"], [0] * 3)

    def test_preview_checks_same_command_and_excludes_warmup(self):
        check = self.compare(True)
        self.assertFalse(check.failed)
        pair, = check.paired
        self.assertTrue(pair["identicalOutput"])
        self.assertEqual(pair["beforeMs"], [15] * 3)
        self.assertEqual(pair["afterMs"], [12] * 3)
        self.assertEqual(check.rows[0]["pairedDeltaMs"], [-3] * 3)
        self.assertEqual(len(check.rows), 2)

    def test_even_semantically_valid_output_drift_blocks_speed_claim(self):
        check = self.compare(True, " a.txt")
        self.assertTrue(check.failed)
        self.assertFalse(check.paired[0]["identicalOutput"])
        self.assertNotIn("pairedDeltaMs", check.rows[0])
