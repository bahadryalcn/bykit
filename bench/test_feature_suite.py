"""Regression tests for the local report and its correctness gates."""

import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import feature_suite as suite


class FeatureSuiteTests(unittest.TestCase):
    def test_orders_balance_all_three_positions_and_pairings(self):
        orders = suite.browser_orders(2)
        self.assertEqual(len(orders), 12)
        self.assertEqual(len(set(orders)), 6)
        for arm in suite.BROWSER_ARMS:
            for position in range(3):
                self.assertEqual(sum(order[position] == arm for order in orders), 4)

    def test_workflow_has_three_distinct_clicks_and_two_checks_after_each(self):
        steps = suite.workflow_steps()
        self.assertEqual(len(steps), 3)
        for number, (click, label, selected) in enumerate(steps, 1):
            self.assertEqual(click, {"click": f"#next-{number}"})
            self.assertEqual(label, {"expect": f"text={suite.STAGES[number - 1]}"})
            self.assertEqual(selected, {"expect": f'selector=#next-{number}[aria-pressed="true"]'})

    def test_failed_or_missing_measurements_suppress_median(self):
        verified = suite.measure(lambda: 12.0)
        self.assertEqual(suite.verified_median([verified, suite.measure(lambda: 4.0)]), 8.0)
        for error, status in ((suite.Unavailable, "unavailable"), (suite.InvalidResult, "failed")):
            def task():
                raise error("Fixture validation did not complete")

            result = suite.measure(task)
            self.assertEqual(result["status"], status)
            self.assertNotIn("ms", result)
            self.assertIsNone(suite.verified_median([verified, result]))

    def test_close_omits_timeout_for_every_cli_session(self):
        cwd = Path("fixture")
        env = {}
        with patch.object(suite, "invoke") as invoke:
            for name in ("feature-cli", "feature-flow", "feature-annotate", "feature-history"):
                suite.session_page("bykit", cwd, env, name, "--close")
                invoke.assert_called_once_with(["bykit", "page", "--session", name, "--close"], cwd, env)
                invoke.reset_mock()
            suite.session_page("bykit", cwd, env, "feature-cli", "--text", "#state")
            self.assertIn("--timeout", invoke.call_args.args[0])

    def test_read_changes_rejects_full_read_and_missing_edit(self):
        suite.changes_result("1 changed hunk\n33: export const currencyNote = \"updatedFixtureNote\";")
        for incorrect in ("1 changed hunk\n" + suite.NOTE_AFTER, suite.NOTE_BEFORE, "No changes"):
            with self.assertRaises(suite.InvalidResult):
                suite.changes_result(incorrect)

    def test_semantic_markers_are_bound_to_the_intended_symbols(self):
        edited = "  ~ 1: export function validateInvoiceTotal(total: number, expected: number): boolean {"
        added = "  + 5: export function formatReceipt(total: number): string {"
        suite.semantic_result(edited + "\n" + added)
        with self.assertRaises(suite.InvalidResult):
            suite.semantic_result(edited.replace("~", "+") + "\n" + added.replace("+", "~"))

    def test_semantic_multi_fixture_has_24_mixed_edits_and_unchanged_neighbors(self):
        baseline, edited = suite.semantic_multi_files()
        self.assertEqual(len(edited), suite.SEMANTIC_MULTI_COUNT)
        self.assertEqual(len(baseline), suite.SEMANTIC_MULTI_COUNT + suite.SEMANTIC_MULTI_UNCHANGED)
        for index in range(1, suite.SEMANTIC_MULTI_COUNT + 1):
            tag = f"{index:02d}"
            path = f"src/module{tag}.ts"
            self.assertIn(path, edited)
            self.assertNotEqual(baseline[path], edited[path])
            self.assertIn(f"keepModule{tag}", baseline[path])
            self.assertIn(f"keepModule{tag}", edited[path])
        for index in range(1, suite.SEMANTIC_MULTI_UNCHANGED + 1):
            path = f"src/neighbor{index:02d}.ts"
            self.assertIn(path, baseline)
            self.assertNotIn(path, edited)

    def test_semantic_multi_result_catches_dropped_swapped_and_neighbor_results(self):
        def make_blocks():
            blocks = {}
            for index in range(1, suite.SEMANTIC_MULTI_COUNT + 1):
                tag = f"{index:02d}"
                path = f"src/module{tag}.ts"
                if index % 2 == 1:
                    blocks[path] = [
                        f"{path} +1 -1",
                        f"  * 1-3: export function computeModule{tag}(value: number): number {{",
                    ]
                else:
                    blocks[path] = [
                        f"{path} +2 -2",
                        f"  ~ 1: export function formatModule{tag}(value: number, label: string): string {{",
                        f"      was: export function formatModule{tag}(value: number): string {{",
                    ]
            return blocks

        def render(blocks, *, summary=None, extra_tail=()):
            half = suite.SEMANTIC_MULTI_COUNT // 2
            header = summary or (
                f"{suite.SEMANTIC_MULTI_COUNT} changed files · 0 added, 0 removed, {half} signatures, {half} edited"
            )
            lines = ["~2,200 chars", header]
            for path in sorted(blocks):
                lines.extend(blocks[path])
            lines.extend(extra_tail)
            return "\n".join(lines)

        valid = make_blocks()
        suite.semantic_multi_result(render(valid))

        dropped = make_blocks()
        dropped.pop("src/module24.ts")

        swapped = make_blocks()
        swapped["src/module01.ts"][1], swapped["src/module03.ts"][1] = (
            swapped["src/module03.ts"][1],
            swapped["src/module01.ts"][1],
        )

        wrong_marker = make_blocks()
        wrong_marker["src/module01.ts"][1] = wrong_marker["src/module01.ts"][1].replace("*", "~", 1)

        leaked_fn = make_blocks()
        leaked_fn["src/module01.ts"].append(
            "  * 5-7: export function keepModule01(value: number): number {"
        )

        leaked_neighbor = make_blocks()
        leaked_neighbor["src/neighbor01.ts"] = [
            "src/neighbor01.ts +1 -1",
            "  * 1-3: export function neighborHelper01(value: number): number {",
        ]

        for name, bad in (
            ("dropped", render(dropped)),
            ("swapped", render(swapped)),
            ("wrong_marker", render(wrong_marker)),
            ("leaked_fn", render(leaked_fn)),
            ("leaked_neighbor", render(leaked_neighbor)),
            ("paged", render(valid, extra_tail=("page 1/2 · next: --page 2",))),
        ):
            with self.subTest(case=name), self.assertRaises(suite.InvalidResult):
                suite.semantic_multi_result(bad)

    def test_path_impact_requires_direct_import_and_excludes_shipping(self):
        direct = {"path": suite.TEST.replace("/", "\\"), "isTest": True}
        data = {
            "mode": "path", "targets": [suite.SOURCE], "directDependents": [direct],
            "transitiveDependents": [], "likelyTests": [],
        }
        suite.impact_path_result(json.dumps(data))
        for wrong in (
            {**data, "directDependents": [], "likelyTests": [direct]},
            {**data, "likelyTests": [{"path": suite.SHIPPING_TEST}]},
            {**data, "directDependents": [direct, {"path": suite.SHIPPING_TEST, "isTest": True}]},
        ):
            with self.subTest(wrong=wrong), self.assertRaises(suite.InvalidResult):
                suite.impact_path_result(json.dumps(wrong))

    def test_symbol_impact_requires_exact_declaration_and_call(self):
        declaration = {
            "path": suite.SOURCE, "line": 1, "qualified": suite.INVOICE_SYMBOL,
            "text": suite.AFTER.splitlines()[0],
        }
        call = {"path": suite.TEST, "line": 2, "text": suite.TEST_CALL}
        reference = {"path": suite.TEST, "line": 1, "text": suite.TEST_IMPORT}
        data = {
            "mode": "symbol", "symbol": suite.INVOICE_SYMBOL, "declarations": [declaration],
            "likelyCallSites": [call], "otherReferences": [reference],
        }
        suite.impact_symbol_result(json.dumps(data))
        for wrong in (
            {**data, "declarations": [{**declaration, "line": 2}]},
            {**data, "likelyCallSites": [reference]},
            {**data, "dependentFiles": [{"path": suite.SHIPPING_TEST}]},
        ):
            with self.subTest(wrong=wrong), self.assertRaises(suite.InvalidResult):
                suite.impact_symbol_result(json.dumps(wrong))

    def test_extract_requires_ordered_scoped_typed_cells(self):
        def cell(text, header=False):
            return {"text": text, "header": header, "rowSpan": 1, "colSpan": 1}

        data = {"extract": {
            "kind": "table", "caption": "Line items",
            "headers": [[cell("Item", True), cell("Quantity", True)]],
            "rows": [[cell("Bolts"), cell("3")], [cell("Washers"), cell("8")]],
        }}
        suite.extract_result(json.dumps(data))
        data["extract"]["rows"].reverse()
        with self.assertRaises(suite.InvalidResult):
            suite.extract_result(json.dumps(data))

    def test_cleanup_retries_after_stopping_scoped_processes(self):
        root = Path("temp/bykit-feature-suite-run")
        with patch.object(suite, "remove_tree", side_effect=[False, True]) as remove, \
                patch.object(suite, "stop_marked") as stop:
            errors = []
            suite.cleanup_fixture(root, errors)
        self.assertEqual(errors, [])
        self.assertEqual(remove.call_count, 2)
        stop.assert_called_once_with(root.name)

    def test_cleanup_failure_reaches_report_and_exit_code(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            work = root / "work"
            work.mkdir()
            executable = root / "bykit"
            executable.write_bytes(b"test binary")
            report_path = root / "report.json"
            args = ["feature_suite.py", "--bykit", str(executable),
                    "--out", str(report_path), "--only", "browser"]
            browser = {"arms": [{"median_ms": 20}]}
            with patch.object(suite.sys, "argv", args), \
                    patch.object(suite, "temp_dir", return_value=str(work)), \
                    patch.object(suite, "invoke", return_value=("bykit 0.4.22", 0)), \
                    patch.object(suite, "serve_fixture") as serve, \
                    patch.object(suite, "browser_series", return_value=browser), \
                    patch.object(suite, "remove_tree", return_value=False), \
                    patch.object(suite, "stop_marked"):
                serve.return_value.__enter__.return_value = "http://127.0.0.1:1"
                self.assertEqual(suite.main(), 1)
            report = json.loads(report_path.read_text(encoding="utf-8"))
            self.assertEqual(report["browser"], browser)
            self.assertEqual(report["environment"]["sha256"], suite.executable_hash(executable))
            self.assertIn("Temporary fixture cleanup timed out", report["errors"][0])


if __name__ == "__main__":
    unittest.main()
