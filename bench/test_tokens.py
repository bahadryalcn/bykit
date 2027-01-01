import unittest

import tokens


class TokenTests(unittest.TestCase):
    def test_a_saved_log_counts_the_same_under_every_name(self):
        line = "3 failed\nlog: {}\nexit: 1"
        counts = {tokens.count(line.format(path)) for path in (
            "C:/Users/runneradmin/AppData/Local/Temp/state-x1/bykit/logs/bk-q7RkZ2.log",
            "/tmp/a/b/c/bykit/logs/bk-AbCdEf.log",
            "D:\\x\\bykit\\logs\\bk-moHG2Y.log")}
        self.assertEqual(len(counts), 1)
        self.assertNotEqual(tokens.steady("a bykit/logs/bk-q7RkZ2.log b"), "a b")
        for other in ("log: /tmp/rtk/q7RkZ2.log", "src/bykit/logs/readme.md", "bk-1.log"):
            self.assertEqual(tokens.steady(other), other)


if __name__ == "__main__":
    unittest.main()
