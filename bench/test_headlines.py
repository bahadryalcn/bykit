import copy
import json
from pathlib import Path
import shutil
import tempfile
import unittest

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
            ("README.md", "| {diff.bykit.tokens} | {diff.other.tokens} |"),
            ("site/ui/src/pages/index.astro", "{diff.fewer-tokens}<!--/bench-->"),
            ("site/ui/src/pages/index.astro", "<small>{method.bykit.time}, {method.bykit.cpu} CPU"),
            ("site/llms.txt", "Git --numstat {diff.other.tokens} tokens"),
            ("site/llms.txt", "Benchmark explorer ({rows} rows"),
            ("site/ui/src/pages/benchmarks.astro", "CLIs across {rows} benchmark rows"),
            ("site/ui/src/pages/benchmarks.astro", '"dateModified": "{measured-at}"'),
        ]
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for path in H.FILES + [H.DATA]:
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
        after = H.figures(data)
        for key in ("matched.median", "matched.count", "preview-overview", "rename.bykit.tokens", "method.bykit.tokens"):
            self.assertEqual(after[key], before[key])
        self.assertEqual(after["quiet.bykit.tokens"], "1")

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
