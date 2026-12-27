import copy
import json
from pathlib import Path
import shutil
import tempfile
import unittest

import contracts
import headlines as H


ROOT = Path(__file__).resolve().parent.parent
DATA = json.loads((ROOT / H.DATA).read_bytes())


def page(path):
    return (ROOT / path).read_text(encoding="utf-8")


class HeadlineTests(unittest.TestCase):
    def test_every_page_matches_the_data(self):
        values = H.figures(DATA)
        for path in H.FILES:
            with self.subTest(path=path):
                text = page(path)
                self.assertEqual(H.render(text, path, values), text,
                                 f"{path} disagrees with {H.DATA}: run python bench/headlines.py")

    def test_an_edited_figure_is_rewritten_and_reported(self):
        values = H.figures(DATA)
        edits = [  # (page, a figure in its context): the last digit is changed by hand
            (H.README_CHART, ">{search.bykit.tokens}</text>"),
            ("README.md", "| {diff.bykit.tokens} | {diff.other.tokens} |"),
            ("site/ui/src/pages/index.astro", "{diff.fewer-tokens}<!--/bench-->"),
            ("site/ui/src/pages/index.astro", "<small>{method.bykit.time}, {method.bykit.cpu} CPU"),
            ("site/llms.txt", "Git --numstat {diff.other.tokens} tokens"),
            ("site/llms.txt", "Benchmark explorer ({rows} rows"),
            ("site/ui/src/pages/benchmarks.astro", "CLIs across {rows} benchmark rows"),
            ("site/ui/src/pages/benchmarks.astro", '"dateModified": "{measured-at}"'),
            ("README.md", "| Uncached input plus output | {session.raw.fresh} | {session.new.fresh} |"),
            ("site/llms.txt", "{session.new.total} with Bykit"),
            ("site/ui/src/components/AgentTrials.astro", "{long.sonnet.change}</td>"),
        ]
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for path in H.FILES + [H.DATA, H.RUN_SAMPLE, H.SESSION, H.PREVIOUS_SESSION, H.FIRST_SESSION, H.LONG_SESSION]:
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(ROOT / path, root / path)
            self.assertEqual(H.stale_pages(root, H.DATA), [])
            for path, context in edits:
                old = H.fill(context, values)
                digit = max(i for i, c in enumerate(old) if c.isdigit())
                new = old[:digit] + str((int(old[digit]) + 1) % 10) + old[digit + 1:]
                with self.subTest(path=path, edit=new):
                    original = (root / path).read_text(encoding="utf-8")
                    self.assertEqual(original.count(old), 1)
                    (root / path).write_text(original.replace(old, new), encoding="utf-8", newline="")
                    self.assertEqual([page for page, *_ in H.stale_pages(root, H.DATA)], [path])
                    H.write(root, H.stale_pages(root, H.DATA))
                    self.assertEqual((root / path).read_text(encoding="utf-8"), original)

    def test_a_removed_marker_is_an_error(self):
        startup = H.figures(DATA)["startup"]
        text = page("site/ui/src/pages/index.astro").replace(f"<!--bench:startup-->{startup}<!--/bench-->", startup)
        with self.assertRaisesRegex(H.HeadlineError, "markers missing: startup"):
            H.render(text, "site/ui/src/pages/index.astro", H.figures(DATA))

    def test_log_replays_keep_their_own_date_version_and_outcomes(self):
        sample = {
            "date": "2026-01-02", "bykitVersion": "0.1.0",
            "platforms": {
                "windows": {"runs": 3, "rawTokens": 1000, "summaryTokens": 50},
                "macos": {"runs": 2, "rawTokens": 20, "summaryTokens": 25},
            },
            "outcomes": {
                "shorter": {"runs": 3, "rawTokens": 1000, "summaryTokens": 50},
                "longer": {"runs": 2, "rawTokens": 20, "summaryTokens": 25},
            },
            "largestThreeLogs": {"runs": 3, "rawTokens": 1000, "summaryTokens": 50},
        }
        block = "\n".join(H.readme_runs(sample))
        self.assertIn("| All logs | 5 | 1,020 | 75 | -92.6% |", block)
        self.assertIn("| Excluding the three largest | 2 | 20 | 25 | +25.0% |", block)
        self.assertIn("Bykit 0.1.0, 2026-01-02", block)
        self.assertIn("3 summaries were shorter and 2 were longer", block)
        self.assertIn("added 5 tokens", block)
        sample["outcomes"]["longer"]["runs"] += 1
        with self.assertRaisesRegex(H.HeadlineError, "Inconsistent log replay"):
            H.readme_runs(sample)

    def test_session_figures_come_from_the_record_and_keep_the_loss(self):
        record, previous, first = (json.loads((ROOT / path).read_bytes())
                                   for path in (H.SESSION, H.PREVIOUS_SESSION, H.FIRST_SESSION))
        values = H.session_figures(record, previous, first)
        self.assertEqual([values[f"session.{arm}.total"] for arm in ("raw", "new")], ["310,409", "281,373"])
        self.assertEqual([values[f"session.{arm}.fresh"] for arm in ("raw", "new")], ["52,417", "37,366"])
        self.assertEqual(values["session.total-change"], "9.35% fewer")
        self.assertEqual(values["session.log-share"], "92%")
        self.assertEqual(values["session.count.saved"], "14,662")
        # The loss in the first round and the result of the release before stay next to it.
        self.assertEqual(values["session.first.total-change"], "12.34% more")
        self.assertEqual(values["session.previous.total-change"], "4.67% fewer")
        for figure in ("12.34% more", "4.67% fewer"):
            self.assertIn(figure, "\n".join(values["readme-session"]))
        self.assertEqual(len(values["session-rows"]), 9)
        self.assertIn("449 more", values["session-rows"][2])
        record["cases"]["gpt-6.1-terra"]["lookup"]["new"][0][1] = 90_000
        with self.assertRaisesRegex(H.HeadlineError, "no longer matches"):
            H.session_figures(record, previous, first)

    def test_long_claude_figures_name_the_model_that_lost(self):
        record = json.loads((ROOT / H.LONG_SESSION).read_bytes())
        values = H.long_figures(record)
        self.assertEqual([values[f"long.{name}.change"] for name in ("haiku", "sonnet", "opus")],
                         ["20.8% fewer", "5.1% more", "9.8% fewer"])
        self.assertEqual((values["long.best"], values["long.worst"]), ("49.0% fewer", "44.7% more"))
        self.assertIn("| All three | 2,211,320 | 1,968,977 | 11.0% fewer |", values["docs-long"])
        self.assertIn("Sonnet 5.6 used more tokens with Bykit", "\n".join(values["readme-long"]))
        for change in (lambda r: r["cases"]["claude-sonnet-5-6"]["triage"]["new"][0].__setitem__(1, 1000),
                       lambda r: r["cases"]["claude-opus-5-6"]["audit"]["new"][0].__setitem__(7, 0),
                       lambda r: r["cases"].pop("claude-haiku-5-5")):
            altered = copy.deepcopy(record)
            change(altered)
            with self.assertRaises(H.HeadlineError):
                H.long_figures(altered)

    def test_log_summary_cannot_enter_rankings(self):
        data = copy.deepcopy(DATA)
        row = next(r for r in data["rows"] if r.get("validation") == "test-summary")
        row["eligible"] = True
        with self.assertRaisesRegex(H.HeadlineError, "Log summaries"):
            H.figures(data)

    def test_optional_output_cannot_improve_default_headline(self):
        data = copy.deepcopy(DATA)
        before = H.figures(data)
        for row in data["rows"]:
            if row["variant"].endswith(("--quiet", "--no-line-numbers")):
                self.assertFalse(row["baseline"])
                row["tokens"] = 1
                row["medianMs"] = 0.01
                row["cpuMs"] = 0.01
                row["peakMb"] = 0.1
        after = H.figures(data)
        for key in ("matched.median", "matched.count", "windows.count", "preview-overview",
                    "scripts.pairs", "scripts.less-cpu", "scripts.less-memory",
                    "rename.bykit.tokens", "method.bykit.tokens"):
            self.assertEqual(after[key], before[key])
        self.assertEqual(after["quiet.bykit.tokens"], "1")

    def test_cross_suite_duplicates_count_once_and_ignore_performance(self):
        pairs = contracts.matched_pairs(DATA["rows"])
        keys = [contracts.pair_key(base, rival) for base, rival in pairs]
        self.assertEqual(len(keys), len(set(keys)))
        counts = {}
        for base, _ in pairs:
            counts[base["platform"]] = counts.get(base["platform"], 0) + 1
        self.assertEqual(counts, {"windows": 74, "linux": 74, "macos": 72})
        self.assertEqual(len(pairs), 220)
        controls = [(b["suite"], r["variant"]) for b, r in pairs
                    if b["outputScope"] == "Search results" and r["tool"] == "rg"]
        self.assertEqual(controls, [("Usual tools", "rg -n")] * 6)
        chosen = {contracts.pair_key(base, rival): base["suite"] for base, rival in pairs}
        for (platform, scale, workload, scope, ours, tool, other), suite in chosen.items():
            if tool == "git" and scope in ("File list", "Change summary", "Unified patch"):
                self.assertEqual(suite, "Usual tools", (platform, scale, workload))
            if platform == "linux" and scale == "large" and tool == "rtk" and scope in ("File list", "Change summary"):
                self.assertEqual(suite, "Agent tools", (platform, scale, workload))

        # Reordering rows must not change selected suites or aggregate figures.
        reversed_data = copy.deepcopy(DATA)
        reversed_data["rows"].reverse()
        self.assertEqual(
            {contracts.pair_key(b, r): b["suite"] for b, r in contracts.matched_pairs(reversed_data["rows"])},
            chosen,
        )
        before = H.figures(DATA)
        after_reverse = H.figures(reversed_data)
        for key in ("matched.count", "matched.median", "windows.count", "preview-overview"):
            self.assertEqual(after_reverse[key], before[key])

        # Making lower-priority duplicates artificially faster/smaller must never flip selection.
        skewed = copy.deepcopy(DATA)
        # A baseline shared with a unique rival (e.g. tokf) must keep its real measurements.
        # Perturb only the discarded rival rows, including the unwrapped rg controls.
        duplicates = 0
        for suite in ("Agent tools", "tokf"):
            rows = [r for r in skewed["rows"] if r["suite"] == suite]
            for base, rival in contracts.matched_pairs(rows):
                if chosen[contracts.pair_key(base, rival)] != suite:
                    duplicates += 1
                    rival.update(tokens=1, medianMs=0.01, cpuMs=0.01, peakMb=0.1)
        self.assertGreater(duplicates, 0)
        self.assertEqual(contracts.matched_pairs(skewed["rows"]), pairs)
        after_skew = H.figures(skewed)
        for key in ("matched.count", "matched.median", "windows.count", "preview-overview"):
            self.assertEqual(after_skew[key], before[key])

    def test_pair_identity_keeps_distinct_dimensions_and_excludes_optional_modes(self):
        def pair_rows(suite, *, platform="windows", scale="large", workload="Change counts (60 files)",
                      scope="Change summary", ours="bykit diff --all", tool="git", other="git diff --numstat",
                      base_tokens=696, other_tokens=824, base_ms=100.0, other_ms=80.0):
            return [
                dict(platform=platform, suite=suite, scale=scale, workload=workload, outputScope=scope,
                     tool="bykit", variant=ours, status="complete", eligible=True, baseline=True,
                     tokens=base_tokens, medianMs=base_ms),
                dict(platform=platform, suite=suite, scale=scale, workload=workload, outputScope=scope,
                     tool=tool, variant=other, status="complete", eligible=True, baseline=False,
                     tokens=other_tokens, medianMs=other_ms),
            ]

        # Exact duplicate across suites picks Usual tools even when Agent tools appears first and is faster/smaller.
        dup_rows = (
            pair_rows("Agent tools", base_tokens=10, other_tokens=900, base_ms=1.0, other_ms=99.0)
            + pair_rows("Usual tools", base_tokens=696, other_tokens=824, base_ms=116.8, other_ms=83.6)
        )
        selected = contracts.matched_pairs(dup_rows)
        self.assertEqual(len(selected), 1)
        self.assertEqual(selected[0][0]["suite"], "Usual tools")
        self.assertEqual(selected[0][0]["tokens"], 696)

        # Changing any identity dimension keeps both pairs.
        variations = [
            dict(platform="linux"),
            dict(scale="small"),
            dict(workload="Change counts (8 files)"),
            dict(scope="File list"),
            dict(ours="bykit diff --name-only --all"),
            dict(tool="rtk", other="rtk git diff --numstat"),
            dict(other="git diff --stat"),
        ]
        for change in variations:
            with self.subTest(change=change):
                rows = pair_rows("Usual tools") + pair_rows("Agent tools", **change)
                self.assertEqual(len(contracts.matched_pairs(rows)), 2)

        # Optional non-baseline Bykit modes never enter matched_pairs even without another baseline.
        optional_only = pair_rows("Usual tools", ours="bykit replace --apply --quiet")
        optional_only[0]["baseline"] = False
        self.assertEqual(contracts.matched_pairs(optional_only), [])

    def test_coverage_alone_cannot_support_a_headline(self):
        data = copy.deepcopy(DATA)
        for row in data["rows"]:
            if row["variant"] == "git diff --numstat":
                row["eligible"] = False
        with self.assertRaisesRegex(H.HeadlineError, "no verified matching output"):
            H.figures(data)

    def test_an_incomplete_row_is_an_error(self):
        data = copy.deepcopy(DATA)
        for row in data["rows"]:
            if row["variant"] == "git diff --numstat":
                row["status"] = "partial"
        with self.assertRaisesRegex(H.HeadlineError, "git diff --numstat.*partial"):
            H.figures(data)

    def test_numbers_round_like_the_website(self):
        self.assertEqual(H.cpu_time(12.5), "13 ms")  # Math.round, not round-half-even
        self.assertEqual([H.short_time(v) for v in (28.03, 669.8, 984.81, 2285.66)],
                         ["28.0 ms", "670 ms", "985 ms", "2.29 s"])
        self.assertEqual([H.memory(v) for v in (1.0, 137.6)], ["1.0 MB", "138 MB"])
        self.assertEqual(H.saving(108044 / 161), "99.9%")
        self.assertEqual(H.saving(724 / 162), "78%")
        self.assertIsNone(H.saving(669.8 / 679.62))  # Bykit took longer
        self.assertIsNone(H.saving(1.02))  # about the same


if __name__ == "__main__":
    unittest.main()
