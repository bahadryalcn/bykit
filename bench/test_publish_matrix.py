import json
from pathlib import Path
import unittest

import contracts
from publish_matrix import markdown, offline_script, row_scope


ROOT = Path(__file__).resolve().parent.parent


class PublishedMatrixTests(unittest.TestCase):
    def test_candidate_preserves_default_comparisons_and_checks_new_modes(self):
        data = json.loads((ROOT / "bench/results/checked-candidate-windows.json").read_bytes())
        self.assertNotEqual(data["sha256"]["before"], data["sha256"]["after"])
        self.assertEqual(len(data["paired"]), 18)
        for case in data["paired"]:
            self.assertTrue(case["passed"] and case["identicalOutput"], case["workload"])
            self.assertEqual(len(case["beforeMs"]), len(case["afterMs"]))
        for scale in ("small", "large"):
            rows = [row for row in data["rows"] if row["scale"] == scale]
            names = [row for row in rows if row.get("validation") == "paths"]
            self.assertEqual({r["tool"] for r in names if r["eligible"]}, {"git", "bykit"})
            self.assertTrue(all("pairedDeltaMs" not in r for r in names))
            writes = [r for r in rows if r["workload"].startswith("Rename ")]
            self.assertEqual([r["variant"] for r in writes if r["baseline"]], ["bykit replace --apply"])
            self.assertIn("bykit replace --apply --quiet", [r["variant"] for r in writes])
            self.assertIn("python script", [r["variant"] for r in writes])
            self.assertIn("python script (temp + fsync)", [r["variant"] for r in writes])
            self.assertTrue(all(r["eligible"] and r["samples"] >= 7 and
                                r["coverageLabel"] == "all files identical" for r in writes))

    def test_release_rtk_uses_the_same_paths_check_for_all_three_commands(self):
        matrix = json.loads((ROOT / "site/assets/benchmark-data.json").read_bytes())
        for scale in ("small", "large"):
            paths = [r for r in matrix["rows"] if r["suite"] == "Agent tools" and r["platform"] == "windows" and
                     r["scale"] == scale and r.get("validation") == "paths"]
            self.assertEqual({r["tool"] for r in paths}, {"bykit", "git", "rtk"})
            self.assertEqual([r["variant"] for r in paths if r["baseline"]], ["bykit diff --name-only --all"])
            self.assertTrue(all(r["eligible"] and r["coverageLabel"] == "9/9 runs" for r in paths))

    def test_preview_search_reuses_the_cli_builds_and_checks_every_run(self):
        cli = json.loads((ROOT / "bench/results/checked-candidate-windows.json").read_bytes())
        search = json.loads((ROOT / "bench/results/checked-candidate-bgrep.json").read_bytes())
        self.assertEqual(search["sha256"]["bykit"], cli["sha256"]["after"])
        self.assertEqual(search["sha256"]["before"], cli["sha256"]["before"])
        self.assertEqual(len(search["paired"]), 8)
        self.assertEqual(len(search["rows"]), 24)
        for case in search["paired"]:
            self.assertTrue(case["identicalOutput"])
            group = [r for r in search["rows"] if r["workload"] == case["workload"]
                     and r["scale"] == case["scale"]]
            self.assertEqual({r["tool"] for r in group}, {"bykit", "rg", "bgrep"})
            self.assertTrue(all(r["eligible"] and r["samples"] == 32 and
                                r["coverageLabel"] == "34/34 runs" for r in group))

    def test_search_checks_require_the_correct_source_and_path_pairs(self):
        from compare_extra import search_check
        expected = [("src/a", 2, "  a: b"), ("src/a", 3, "second"), ("src/b", 1, "a")]
        lines = search_check("source-lines", expected)
        flat = "./src/b:1:a\n./src/a:2:  a: b\n./src/a:3:second"
        grouped = "3 matches in 2 files, ~48 chars\nsrc/a\n2:   a: b\n3: second\nsrc/b\n1: a"
        self.assertTrue(lines(grouped))
        self.assertTrue(lines(flat.replace("/", "\\")))
        for bad in [flat + "\nsrc/b:1:a", grouped + "\nextra", flat.replace("  a:", " a:"),
                    grouped.replace("2: ", "4: "), flat.replace("second", "wrong"),
                    grouped.replace("3 matches", "2 matches"), grouped.replace("2 files", "3 files")]:
            self.assertFalse(lines(bad))
        paths = search_check("matching-files", expected)
        self.assertTrue(paths("2 files, ~11 chars\nsrc/b\nsrc/a"))
        self.assertFalse(paths("src/b\nsrc/b"))
        counts = search_check("matching-counts", expected)
        self.assertTrue(counts("./src/a:2\n./src/b:1"))
        self.assertTrue(counts("3 matches in 2 files, ~16 chars\nsrc/a: 2\nsrc/b: 1"))
        self.assertFalse(counts("src/a:1\nsrc/b:2"))

    def test_bgrep_matrix_separates_platforms_scales_and_search_modes(self):
        rows = json.loads((ROOT / "site/assets/benchmark-data.json").read_bytes())["rows"]
        for platform in ("windows", "linux", "macos"):
            for scale in ("small", "large"):
                subset = [r for r in rows if r["suite"] == "bgrep" and
                          r["platform"] == platform and r["scale"] == scale]
                self.assertEqual(len(subset), 12)
                self.assertEqual(len({r["workload"] for r in subset}), 4)
                for task in {r["workload"] for r in subset}:
                    tools = [r for r in subset if r["workload"] == task]
                    self.assertEqual({r["tool"] for r in tools}, {"bykit", "rg", "bgrep"})
                    self.assertTrue(all(r["samples"] == 15 and r["coverageLabel"] == "17/17 runs"
                                        and r["eligible"] for r in tools))
                    self.assertFalse(any("pairedDeltaMs" in r for r in tools))

    def test_archived_bgrep_experiments_have_paired_samples(self):
        for platform in ("windows", "linux"):
            report = json.loads((ROOT / f"bench/results/bgrep-0.1.7-{platform}.json").read_bytes())
            self.assertNotEqual(report["sha256"]["before"], report["sha256"]["bykit"])
            self.assertEqual(len(report["paired"]), 8)
            for case in report["paired"]:
                self.assertTrue(case["identicalOutput"])
                self.assertEqual(len(case["beforeMs"]), 32)
                self.assertEqual(len(case["afterMs"]), 32)

    def test_release_only_uses_this_package_version(self):
        import release_data as release
        version = release.cargo_version()
        data = json.loads((ROOT / "site/assets/benchmark-data.json").read_bytes())
        self.assertEqual(data["bykitVersion"], version)
        self.assertEqual({row["platform"] for row in data["rows"]}, set(release.EXTRAS))
        self.assertEqual({row["toolVersion"] for row in data["rows"] if row["tool"] == "bykit"},
                         {"bykit " + version})
        for wrong in ("bykit 0.0.1", None, "bykit " + version + " (local)", "bykit " + version + "0"):
            with self.assertRaisesRegex(ValueError, "Rerun this benchmark"):
                release.require_version("report", wrong, version)

    def test_partial_and_mixed_release_reports_are_rejected(self):
        import release_data as release
        version = release.cargo_version()
        folder = release.CURRENT / "windows"
        path = folder / "usual.md"
        report = json.loads((folder / "usual.json").read_bytes())
        release.validate_report("usual", report, path, version)
        with self.assertRaisesRegex(ValueError, "mismatched release"):
            release.validate_report("usual", report, path, "0.0.0")
        del report["large"]["replace"]
        with self.assertRaisesRegex(ValueError, "incomplete large"):
            release.validate_report("usual", report, path, version)

    def test_local_comparison_has_one_baseline_per_case_and_checked_default_output(self):
        result = json.loads((ROOT / "bench/results/checked-local-windows.json").read_bytes())
        self.assertNotEqual(result["sha256"]["before"], result["sha256"]["after"])
        self.assertEqual(len(result["paired"]), 10)
        for case in result["paired"]:
            self.assertTrue(case["passed"] and case["identicalOutput"])
            peers = [r for r in result["rows"] if r["workload"] == case["workload"] and r["scale"] == case["scale"]]
            baseline, = [r for r in peers if r["baseline"]]
            self.assertTrue(all(r["eligible"] for r in peers))
            self.assertEqual(len(case["beforeMs"]), len(case["afterMs"]))
            self.assertEqual(baseline["samples"], len(case["afterMs"]))
            self.assertEqual(baseline["pairedDeltaMs"], case["pairedDeltaMs"])
            if case["workload"].startswith("Read one method"):
                self.assertEqual(baseline["variant"], "bykit read --symbol")
                self.assertTrue(any("--no-line-numbers" in r["variant"] for r in peers))

    def test_linux_rivals_are_ranked_only_for_the_result_they_returned(self):
        rows = json.loads((ROOT / "site/assets/benchmark-data.json").read_bytes())["rows"]
        linux = [r for r in rows if r["suite"] == "tokf" and r["platform"] == "linux"]
        for check, tools in (("counts", {"bykit", "git", "tokf", "rtk"}), ("patch", {"git", "bykit"}),
                             ("paths", {"bykit", "git", "tokf", "rtk"})):
            self.assertEqual({r["tool"] for r in linux if r.get("validation") == check and r["eligible"]}, tools)
        # Raw per-suite rows stay eligible, while cross-suite matched_pairs keeps one representative per comparison.
        tokf_pairs = contracts.matched_pairs(linux)
        self.assertEqual({r["tool"] for _, r in tokf_pairs}, {"git", "rtk", "tokf"})
        all_linux_pairs = contracts.matched_pairs([r for r in rows if r["platform"] == "linux"])
        self.assertEqual(len(all_linux_pairs), 74)
        self.assertEqual({b["suite"] for b, r in all_linux_pairs if r["tool"] == "git"}, {"Usual tools"})
        self.assertEqual({b["suite"] for b, r in all_linux_pairs if r["tool"] == "rtk"}, {"Agent tools"})
        self.assertEqual({b["suite"] for b, r in all_linux_pairs if r["tool"] == "tokf"}, {"tokf"})

    def test_hits_reject_duplicate_paths_and_line_numbers(self):
        from compare import exact_hits
        expected = {("src/a", 2), ("src/b", 2)}
        grouped = "src/a\n  2: alpha\nsrc/b\n  2: beta"
        flat = "./src/b:2:beta\n./src/a:2:alpha"
        self.assertTrue(exact_hits(grouped, expected))
        self.assertTrue(exact_hits(flat, expected))
        self.assertFalse(exact_hits(flat + "\n./src/a:2:alpha", expected))
        self.assertFalse(exact_hits(grouped.replace("src/b", "src/a"), expected))

    def test_svg_tasks_keep_counts_and_patch_separate(self):
        import charts
        from unittest.mock import Mock

        raw = json.loads((ROOT / "bench/results/checked-0.4.20-windows.json").read_bytes())
        tasks, _, _ = charts.read_tasks("compare", raw, "windows", Mock())
        arms = {task["name"]: [a["name"] for a in task["arms"]] for task in tasks}
        self.assertEqual(arms["Per-file line counts"], ["bykit diff --all", "git diff --numstat"])
        self.assertEqual(arms["One unified patch"], ["bykit diff --file", "git diff --"])

    def test_mcp_release_quotes_only_checked_pairs(self):
        report = json.loads((ROOT / "bench/results/current/windows/perf.json").read_bytes())
        page = (ROOT / "site/ui/src/pages/benchmarks.astro").read_text(encoding="utf-8")
        verified = [row for row in report["benchmarks"] if row.get("equivalent")]
        self.assertEqual(len(verified), 3)
        for row in report["benchmarks"]:
            if row.get("equivalent"):
                self.assertTrue(row["passed"])
                cells = (f'<td>{row["p50Ms"]:.2f} ms</td><td>{row["baselineP50Ms"]:.2f} ms</td>'
                         f'<td>{row["outTokens"]:,}</td><td>{row["baselineTokens"]:,}</td>')
                self.assertIn(cells, page)
            else:
                self.assertIsNone(row["speedup"])
                self.assertIsNone(row["tokenSavedPct"])

    def test_batch_rejects_missing_repeated_and_reordered_answers(self):
        from perf_suite import batch_matches
        text = "=== [1] read a ===\nalpha\n=== [2] find b ===\nbeta\n1 match in 1 file\n"
        self.assertTrue(batch_matches(text, ["alpha\nlines 1-1 of 2", "beta"]))
        self.assertFalse(batch_matches(text, ["beta", "alpha"]))
        self.assertFalse(batch_matches(text, ["alpha", "beta", "beta"]))
        self.assertFalse(batch_matches(text.replace("[2]", "[1]"), ["alpha", "beta"]))
        self.assertFalse(batch_matches(text.replace("beta", "alpha"), ["alpha", "beta"]))

    def test_every_workload_has_an_audited_scope(self):
        rows = json.loads((ROOT / "site/assets/benchmark-data.json").read_bytes())["rows"]
        expected = [dict(row) for row in rows]
        contracts.audit(expected)
        self.assertEqual(rows, expected)
        self.assertTrue(all(row["outputScope"] != "Unclassified" for row in rows))
        for row in rows:
            if row["eligible"]:
                self.assertEqual(row["status"], "complete")
                key = ("platform", "suite", "scale", "workload", "outputScope")
                peers = [r for r in rows if r["eligible"] and all(row[k] == r[k] for k in key)]
                self.assertGreater(len({r["tool"] for r in peers}), 1)
                self.assertLessEqual(sum(r["baseline"] for r in peers), 1)
            if row["workload"].startswith(("What changed?", "Understand a ", "Run a failing", "Screenshot", "Warm browser")):
                self.assertFalse(row["eligible"])

    def test_name_only_coverage_never_ranks_patches(self):
        rows = [dict(platform="linux", suite="tokf", scale="large", workload="What changed? (60 modified files)",
                     variant=variant, status="complete", coverage=100, tool=variant.split()[0])
                for variant in ("bykit diff", "git diff --stat", "tokf run git diff --stat", "rtk git diff")]
        contracts.audit(rows)
        self.assertEqual(len({row["outputScope"] for row in rows}), 2)
        self.assertFalse(any(row["eligible"] or row["baseline"] for row in rows))
        self.assertFalse(contracts.scope("Future task", "bykit")[2])
        self.assertFalse(contracts.scope("Change counts (8 files)", "bykit diff")[2])
        self.assertNotEqual(row_scope({"correct": "0/0 runs"})[0], "complete")

    def test_baseline_is_fixed_before_measuring(self):
        rows = [dict(suite="CLI", scale="small", workload="Edit files: batch", variant=variant,
                     status="complete", tool=variant.split()[0], tokens=tokens)
                for variant, tokens in (("bykit edit", 88), ("bykit edit JSON", 2), ("python script", 42))]
        contracts.audit(rows)
        self.assertEqual([r["baseline"] for r in rows], [True, False, False])
        rows[0]["status"] = "failed"
        contracts.audit(rows)
        self.assertFalse(any(row["baseline"] for row in rows))
        rows[0]["status"] = "complete"
        rows[-1]["scale"] = "large"
        contracts.audit(rows)
        self.assertFalse(any(row["eligible"] for row in rows))

    def test_paths_accept_lossless_trees_and_reject_missing_or_duplicate_entries(self):
        paths = ["src/a/X.tsx", "src/b/X.tsx", "src/b/Y.tsx"]
        tree = "🗜️#18 src/\n  a/\n    X.tsx\n  b/\n    Y.tsx\n    X.tsx"
        self.assertTrue(contracts.changed_paths(tree, paths))
        hint = "\n🗜️ compressed — run `tokf raw 18` for full output"
        self.assertTrue(contracts.changed_paths(tree + hint, paths))
        self.assertFalse(contracts.changed_paths(tree + hint.replace("18", "2"), paths))
        self.assertTrue(contracts.changed_paths("\n".join(reversed(paths)), paths))
        for bad in [tree + "\n    X.tsx", tree.rsplit("\n", 1)[0], tree.replace("b/", "c/"),
                    tree.replace("    Y", "      Y"), tree + "\n  ...", "X.tsx\nX.tsx\nY.tsx"]:
            self.assertFalse(contracts.changed_paths(bad, paths))

    def test_exact_checks_reject_supersets_and_misaligned_values(self):
        counts = [("src/a/X.tsx", 2, 1), ("src/b/X.tsx", 1, 0)]
        text = "src/a/ X.tsx +2 -1\nsrc/b/ X.tsx +1 -0\nuntracked: 0"
        self.assertTrue(contracts.change_counts(text, counts))
        self.assertTrue(contracts.change_counts("1\t0\tsrc/b/X.tsx\n2\t1\tsrc/a/X.tsx", counts))
        for bad in [text.replace("src/b", "src/c"), text.replace("+2", "+3"), text + "\nsrc/b/ X.tsx +1 -0"]:
            self.assertFalse(contracts.change_counts(bad, counts))
        self.assertFalse(contracts.table_counts("a 2\nb 1", {"a": 1, "b": 2}))
        self.assertFalse(contracts.exact_scripts('{"scripts":{"dev":"vite"}}', {"dev": "vite"}))
        self.assertFalse(contracts.exact_method("2: a\n3: b\n4: c", ["a", "b"]))
        self.assertTrue(contracts.exact_method('[{"text":"a\\nb"}]', ["a", "b"]))
        self.assertTrue(contracts.exact_method("7:8\na\nb", ["a", "b"]))
        self.assertFalse(contracts.exact_method("7:9\na\nb", ["a", "b"]))
        expected = [(1, "Session 1 about topic 2", "open"), (2, "Session 2 about topic 3", "done")]
        output = "1 | Session 1 about topic 2 | open\n2 | Session 2 about topic 3 | done"
        self.assertTrue(contracts.session_rows(output, expected))
        self.assertFalse(contracts.session_rows(output, expected[::-1]))
        self.assertFalse(contracts.session_rows(output.replace("1 |", "3 |"), expected))

    def test_offline_data_matches_download(self):
        source = ROOT / "site/assets/benchmark-data.json"
        self.assertEqual(source.with_suffix(".js").read_text(encoding="utf-8"),
                         offline_script(json.loads(source.read_bytes())))

    def test_github_table_matches_website_data(self):
        dataset = json.loads((ROOT / "site/assets/benchmark-data.json").read_bytes())
        table = (ROOT / "docs/benchmark-tables.md").read_text(encoding="utf-8")
        self.assertEqual(table, "\n".join(markdown(dataset)) + "\n")

    def test_same_workload_on_two_platforms_keeps_separate_tables(self):
        row = dict(suite="Usual tools", workload="Read a file", scale="small", variant="bykit read",
                   writtenTokens=10, outputTokens=20, tokens=30, medianMs=1, p90Ms=2,
                   coverageLabel="100%", status="complete")
        rows = [dict(row, platform="windows"), dict(row, platform="linux", medianMs=3)]
        dataset = dict(environment="test", measuredAt="today", rows=rows)
        sections = "\n".join(markdown(dataset)).split("\n## ")[1:]
        self.assertEqual(len(sections), 2)
        for section, platform, time in zip(sections, ["Windows", "Linux"], [1, 3]):
            self.assertTrue(section.startswith(platform + " · Usual tools"))
            self.assertEqual(section.count("| Read a file |"), 1)
            self.assertIn(f"| 30 | {time} |", section)


if __name__ == "__main__":
    unittest.main()
