from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import compare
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

    def test_relative_gain(self):
        cases = [dict(id=i, group="code") for i in "abc"]
        old = [dict(id=i, passed=i != "c", path="Previous", seconds=2) for i in "abc"]
        new = [dict(id=i, passed=True, path="SwitchBlade", seconds=1) for i in "abc"]
        result = scorecard.report(old + new, cases)
        self.assertIn("| 2 → 3 | +50.0% | met | 6.000 → 3.000 | -50.0% | met |", result)
        for row in old:
            row["passed"] = False
        self.assertIn("| 0 → 3 | undefined | no baseline |", scorecard.report(old + new, cases))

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


class EvidenceTest(unittest.TestCase):
    def test_build_inputs_and_version(self):
        data = dict(src_tree="s", cargo_toml="t", cargo_lock="l", candidate="v1.0.0")
        manifest = '[package]\nversion = "1.0.0"\n[dependencies]\n'

        def check(values, status=""):
            with patch.object(Path, "read_text", return_value=manifest), \
                    patch.object(scorecard.subprocess, "check_output", side_effect=["s\nt\nl\n", status]):
                return scorecard.historical_reasons(values, Path("."))

        self.assertEqual(check(data), [])
        self.assertEqual(check(data, " M src/main.rs"), ["uncommitted build inputs"])
        changed = dict(data, cargo_lock="old", candidate="1.0.1")
        del changed["cargo_toml"]
        self.assertEqual(check(changed), ["missing Cargo.toml revision", "Cargo.lock changed",
                                          "candidate version differs from Cargo.toml"])

    def test_missing_default_manifest_is_visible(self):
        out = StringIO()
        with tempfile.TemporaryDirectory() as folder, patch.object(compare, "HERE", Path(folder)), \
                patch("sys.argv", ["scorecard.py"]), patch.dict("os.environ", GITHUB_ACTIONS="false"), \
                redirect_stdout(out):
            scorecard.main()
        self.assertIn("Unmeasured update", out.getvalue())


class CheckpointTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)
        self.args = SimpleNamespace(model="test", current_log=None, previous_log=None,
                                    output=self.folder / "run.jsonl")
        self.partial = self.folder / "run.jsonl.partial"
        self.cases = [dict(id="a", group="code", kind="text", prompt="test", expect="ok")]
        self.paths = {"Previous": "old", "SwitchBlade": "new"}

    @staticmethod
    def answer(*args):
        return dict(seconds=.2, answer="ok", request="id-for-metrics")

    def test_complete_export(self):
        self.args.current_log = self.folder / "proxy.jsonl"
        log = dict(id="id-for-metrics", route="test", stage="direct", routing_us=5, added_chars=0)
        self.args.current_log.write_text(json.dumps(log), encoding="utf-8")
        with patch.object(compare, "read_suite", return_value=self.cases), \
                patch.object(compare, "ask", side_effect=self.answer):
            summary = compare.run(self.args, self.paths, self.cases, self.folder)
        self.assertIn("Local tools answered 1 of 1.", summary)
        rows = [json.loads(line) for line in self.args.output.read_text(encoding="utf-8").splitlines()]
        self.assertEqual(len(rows), 2)
        self.assertTrue(all("request" not in r and "partial" not in r for r in rows))
        self.assertFalse(self.partial.exists())
        with self.assertRaises(FileExistsError):
            compare.run(self.args, self.paths, self.cases, self.folder)

    def test_interrupted_run_retains_diagnostics(self):
        responses = [{}, {}, self.answer(), RuntimeError("interrupted")]
        with patch.object(compare, "ask", side_effect=responses), self.assertRaises(RuntimeError):
            compare.run(self.args, self.paths, self.cases, self.folder)
        self.assertFalse(self.args.output.exists())
        saved = json.loads(self.partial.read_text(encoding="utf-8"))
        self.assertTrue(saved["partial"])
        self.assertNotIn("request", saved)
        with self.assertRaises(FileExistsError):
            compare.run(self.args, self.paths, self.cases, self.folder)

    def test_incomplete_metrics_keep_even_full_checkpoints_unscored(self):
        self.args.current_log = self.folder / "missing.jsonl"
        with patch.object(compare, "ask", side_effect=self.answer), self.assertRaisesRegex(ValueError, "Missing"):
            compare.run(self.args, self.paths, self.cases, self.folder)
        rows = [json.loads(line) for line in self.partial.read_text(encoding="utf-8").splitlines()]
        self.assertEqual(len(rows), 2)
        with self.assertRaisesRegex(ValueError, "Incomplete run"):
            compare.report(rows, self.folder)
