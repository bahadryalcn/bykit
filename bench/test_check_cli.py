"""The historical release lacks path-only diffs. Newer previews can be paired."""
import unittest
from unittest.mock import patch

import check_cli
import compare as C


class PathComparisonTests(unittest.TestCase):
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
