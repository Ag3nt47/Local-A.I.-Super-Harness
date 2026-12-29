"""Exercise release checks using synthetic records, with no HTTP or live Git calls."""
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import advance
import compare
import crux


def fixture(suite):
    full = suite == "full_crux"
    cases = (crux.load(compare.HERE / "crux" / "cruxeval.jsonl", all_examples=True)
             if full else compare.read_suite(compare.HERE / suite))
    rows = []
    for case in cases:
        expected = case["expect"]
        answer = json.dumps(expected) if case["kind"] == "json" else str(expected)
        row = dict(id=case["id"], answer=answer, path="SwitchBlade", passed=True,
                   seconds=1, stage="done", route="pass", routing_us=10, added_chars=0)
        rows.append(row)
        if not full:
            rows.append(dict(row, path="Previous", seconds=2, passed=False, answer="invalid answer"))
    return rows


class VerificationTest(unittest.TestCase):
    def test_misses_include_model_answers(self):
        for suite, n in (("gauntlet", 100), ("crux", 100), ("crucible", 100), ("rewrites", 100), ("restated", 100), ("full_crux", 800)):
            with self.subTest(suite=suite):
                rows = fixture(suite)
                rows[0].update(answer="invalid answer", passed=False)
                self.assertEqual(advance.verify(suite, rows), ([rows[0]["id"]], n))

    def test_missing_duplicate_or_changed_records(self):
        for suite in ("gauntlet", "full_crux"):
            rows = fixture(suite)
            for changed in (rows[:-1], rows[1:] + [rows[1]],
                            [dict(rows[0], answer="incorrect")] + rows[1:],
                            [dict(rows[0], passed=1)] + rows[1:],
                            [dict(rows[0], partial=True)] + rows[1:],
                            [dict(rows[0], path="Other")] + rows[1:]):
                with self.subTest(suite=suite), self.assertRaises(ValueError):
                    advance.verify(suite, changed)

    def test_frozen_prompts(self):
        cases = compare.read_suite(compare.HERE / "gauntlet")
        cases[0]["prompt"] = "different question"
        with patch.object(compare, "read_suite", return_value=cases), self.assertRaisesRegex(ValueError, "Frozen"):
            advance.verify("gauntlet", [])

    def test_filename_and_duplicate_grade(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "run.jsonl").write_text('{"passed":false,"passed":true}', encoding="utf-8")
            for name in ("../run.jsonl", "run.jsonl.partial", "run.jsonl"):
                with self.assertRaises(ValueError):
                    advance.load_rows(root, name)


class ReadinessTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)
        self.data = dict(previous="0.2.0", candidate="0.3.0", full_crux="full.jsonl",
                         runs=[dict(suite=s, file="paired.jsonl", label=s)
                               for s in ("gauntlet", "crux", "crucible", "rewrites", "restated")])

    def evaluate(self, stale=False):
        (self.folder / "update.json").write_text(json.dumps(self.data), encoding="utf-8")
        history = ["src changed"] if stale else []
        with patch.object(advance.scorecard, "historical_reasons", return_value=history), redirect_stdout(StringIO()):
            return advance.check(self.folder)

    def test_all_required_runs_and_current_build(self):
        for suite in ("gauntlet", "crux", "crucible", "rewrites", "restated", "full_crux"):
            full = suite == "full_crux"
            root = self.folder / ("crux" if full else suite)
            root.mkdir(exist_ok=True)
            path = root / ("full.jsonl" if full else "paired.jsonl")
            path.write_text("\n".join(map(json.dumps, fixture(suite))), encoding="utf-8")
        # The exact boundary counts. One slower answer must put the hold back.
        self.assertEqual(self.evaluate(), [])
        self.assertEqual(self.evaluate(stale=True), ["src changed"])
        self.data.update(previous="0.3.0", src_tree="a"*40)
        for old in ("", "x"*40, "0"*40, "a"*40):
            with self.subTest(tree=old), self.assertRaisesRegex(ValueError, "distinct source"):
                self.data["previous_src_tree"] = old
                self.evaluate()
        self.data["previous_src_tree"] = "b"*40
        self.assertEqual(self.evaluate(), [])
        # A completed level keeps its passes without a new time target.
        for name, held in (("gauntlet", False), ("crucible", False), ("rewrites", False), ("restated", True)):
            mixed = self.folder / name / "paired.jsonl"
            original = mixed.read_text(encoding="utf-8")
            rows = [json.loads(line) for line in original.splitlines()]
            rows[0]["seconds"] += 0.001
            mixed.write_text("\n".join(map(json.dumps, rows)), encoding="utf-8")
            self.assertEqual(["50%" in issue for issue in self.evaluate()], [True] * held)
            mixed.write_text(original, encoding="utf-8")
        self.data["full_crux"] = "paired.jsonl"
        with self.assertRaises(ValueError):
            self.evaluate()
        self.data["runs"].append(self.data["runs"][0])
        with self.assertRaisesRegex(ValueError, "one paired run each"):
            self.evaluate()
        self.data["runs"] = self.data["runs"][:2]
        with self.assertRaisesRegex(ValueError, "one paired run each"):
            self.evaluate()

    def test_tag_holds_and_branch_summary_on_missing_input(self):
        for args, status in (([], 1), (["--report-only"], 0)):
            out = StringIO()
            with patch.object(compare, "HERE", self.folder), redirect_stdout(out):
                self.assertEqual(advance.main(args), status)
            self.assertIn("Holding release", out.getvalue())
