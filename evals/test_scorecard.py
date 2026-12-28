import unittest

import scorecard


class TargetsTest(unittest.TestCase):
    def test_thresholds_and_ceiling(self):
        self.assertEqual(scorecard.metric(10, 5), "met")
        self.assertEqual(scorecard.metric(10, 5.01), "miss")
        self.assertEqual(scorecard.metric(20, 30, ceiling=100), "met")
        self.assertEqual(scorecard.metric(20, 29, ceiling=100), "miss")
        self.assertEqual(scorecard.metric(97, 98, ceiling=100), "errors not halved")
        self.assertEqual(scorecard.metric(97, 99, ceiling=100), "errors halved")
        self.assertEqual(scorecard.metric(100, 100, ceiling=100), "maintained")
        self.assertEqual(scorecard.metric(100, 99, ceiling=100), "regressed")
        self.assertEqual(scorecard.metric(0, 5, ceiling=100), "no baseline")

    def test_regressions_and_direct_errors(self):
        cases = [dict(id="a", group="code")]
        old = dict(id="a", passed=True, path="Previous", seconds=1)
        new = dict(id="a", passed=False, path="SwitchBlade", seconds=.2, stage="direct")
        report = scorecard.report([old, new], cases)
        self.assertIn("Regressed IDs include a", report)
        self.assertIn("Review incorrect local answers a", report)
        for value in (float("nan"), -1, 0):
            with self.assertRaises(ValueError):
                scorecard.report([old, dict(new, seconds=value)], cases)
