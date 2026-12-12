from types import SimpleNamespace
import unittest

from compare_refs import LINKS, STEPS, Session, args_for, buttons, check_selection, link


class ReferenceChecks(unittest.TestCase):
    def test_extracts_actual_refs_from_each_format(self):
        for row, ref in [
            ('button "Search" pressed=true [@e13]', "e13"),
            ('- button "Search" [ref=e14]', "e14"),
            ('- button "Search" [ref=f1e15]', "f1e15"),
            ('@16 button+ Search focused', "16"),
        ]:
            self.assertEqual(buttons(row, ["Search"]), {"Search": ref})
        self.assertEqual(link("@4 link Bykit home", "Bykit home"), "4")
        self.assertEqual(link('- link "Bykit home" [ref=f2e8]', "Bykit home"), "f2e8")

    def test_deltas_must_describe_the_new_and_previous_selection(self):
        before = {"Search": "1", "JSON": "2"}
        text = "~ @1 button- Search\n~ @2 button+ JSON focused"
        after = buttons(text, list(before), before)
        check_selection(text, after, "JSON", "Search")
        with self.assertRaises(ValueError):
            check_selection("(no changes)", after, "JSON", "Search")
        with self.assertRaises(ValueError):
            check_selection("~ @2 button+ JSON", after, "JSON", "Search")

    def test_missing_duplicate_and_reassigned_buttons_fail(self):
        before = {"Search": "1", "JSON": "2"}
        for text in ["- @1", "(full snapshot)\n@3 button JSON",
                     "~ @3 button Search", "+ @1 button JSON", "@1 button Search\n@2 button Search"]:
            with self.assertRaises(ValueError, msg=text):
                buttons(text, list(before), before)

    def test_scoped_trips_read_the_same_header_and_heading(self):
        for tool in ["bykit", "before", "agent-browser"]:
            args = " ".join(args_for(tool, "links-focus", "8", "#install-title"))
            for part in ["@8", "header", "#install-title"]:
                self.assertIn(part, args)

    def test_interactive_baseline_matches_candidate_commands_in_scoped_modes(self):
        cases = [("focus", "", ""), ("focus", "12", ""), ("links-focus", "", "")]
        cases.extend(("links-focus", "12", ready) for _, ready, _ in LINKS)
        cases.extend(("links-focus", "", ready) for _, ready, _ in LINKS)
        for mode, ref, ready in cases:
            with self.subTest(mode=mode, ref=ref, ready=ready):
                candidate = args_for("bykit", mode, ref, ready, before_interactive=True)
                baseline = args_for("before", mode, ref, ready, before_interactive=True)
                self.assertEqual(baseline, candidate)
                scope = "header" if mode == "links-focus" else "#example-choices"
                self.assertIn(f"--interactive={scope}", baseline)
                self.assertIn(f"--a11y={scope}", args_for("before", mode, ref, ready))

    def test_interactive_baseline_also_requires_initial_selection(self):
        names = [label for label, _ in STEPS]
        snapshot = "\n".join(f"@{index} button- {label}" for index, label in enumerate(names, 1))
        snapshot += "\n" + STEPS[-1][1]
        for tool in ("bykit", "before"):
            session = SimpleNamespace(tool=tool, before_interactive=True, display="bykit",
                                      encode=list, call=lambda _args: (snapshot, 1.0))
            with self.subTest(tool=tool), self.assertRaisesRegex(ValueError, "missing state for Search"):
                Session.measure(session, "focus", names)

    def test_full_snapshots_and_changes_keep_their_existing_scope(self):
        for mode in ("full", "links"):
            for tool in ("before", "bykit"):
                self.assertEqual(args_for(tool, mode), args_for(tool, mode, before_interactive=True))
                self.assertIn("--a11y", args_for(tool, mode, before_interactive=True))
        self.assertIn("--changes", args_for("bykit", "changes", "12"))
        self.assertNotIn("--changes", args_for("before", "changes", "12", before_interactive=True))


if __name__ == "__main__":
    unittest.main()
