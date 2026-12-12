import unittest

from compare_refs import args_for, buttons, check_selection, link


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


if __name__ == "__main__":
    unittest.main()
