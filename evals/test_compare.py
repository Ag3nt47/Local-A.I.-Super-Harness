"""Offline checks for the benchmark. Run python3 -B -m unittest discover -s evals."""
import collections
import json
import itertools
import tempfile
import unittest
from pathlib import Path

import compare


class EvaluationTest(unittest.TestCase):
    def test_schedule_pairs_and_separates_repeats(self):
        cases = compare.read_suite()
        self.assertEqual(len(cases), 100)
        for paths in (["Raw", "SwitchBlade"], ["Raw", "Previous", "SwitchBlade"]):
            run = list(compare.schedule(cases, paths))
            self.assertEqual(run, list(compare.schedule(cases, paths)))
            self.assertEqual(len(run), len(paths) * 100)
            self.assertEqual(len({(c["id"], p) for c, p in run}), len(run))
            ranks = collections.defaultdict(list)
            last = {}
            for i, (case, path) in enumerate(run):
                key = case["id"]
                self.assertGreaterEqual(i - last.get(key, -10), 4)
                last[key] = i
                ranks[key].append(path)
            permutations = collections.Counter(map(tuple, ranks.values()))
            self.assertEqual(set(permutations), set(itertools.permutations(paths)))
            self.assertLessEqual(max(permutations.values()) - min(permutations.values()), 1)
            # 100 leaves four tasks after 16 complete six-permutation rounds.
            for slot in zip(*ranks.values()):
                self.assertLessEqual(max(slot.count(p) for p in paths) - min(slot.count(p) for p in paths), 2)

    def test_inventory_reference_matches_printed_separator(self):
        # Independent multiset calculation. Never execute the benchmark source.
        cases = compare.read_suite(compare.HERE / "gauntlet")
        task = next(c for c in cases if c["id"] == "code-h09")
        remaining = collections.Counter("aabcc")
        accepted = []
        for order in ("ab", "ba", "ca", "aa", "cc"):
            demand = collections.Counter(order)
            if not demand - remaining:
                remaining -= demand
                accepted.append(order)
        self.assertIn("print(','.join(picked))", task["prompt"])
        self.assertEqual(task["expect"], ",".join(accepted))
        self.assertFalse(compare.score(task, ", ".join(accepted)))

    def test_expected_formats(self):
        for kind, expected, good, bad in [
            ("text", "MiXeD spaces", "\n mixed    spaces.", "Here are mixed spaces"),
            ("regex", r"[a-z]+\s*=\s*1", "```py\nx = 1\n```", "x = 10"),
            ("json", {"b": True, "a": [0]}, '{"a":[0],"b":true}', '{"a":[false],"b":1}'),
            ("json", [1, 2], "[1,2]", "[2,1]"),
        ]:
            case = dict(kind=kind, expect=expected)
            self.assertTrue(compare.score(case, good))
            self.assertFalse(compare.score(case, bad))

    def test_metrics_match_only_the_correct_id(self):
        with tempfile.TemporaryDirectory() as temp:
            log = Path(temp) / "profile.jsonl"
            event = dict(stage="direct", added_chars=0, routing_us=2, route="math")
            log.write_text(json.dumps(dict(event, id="unrelated")) + "\n", encoding="utf8")
            rows = [dict(request="wanted", path="SwitchBlade"), dict(request=None, path="Raw")]
            with self.assertRaises(ValueError):
                compare.attach_metrics(rows, "SwitchBlade", log)
            log.with_suffix(".jsonl.1").write_text(json.dumps(dict(event, id="wanted")), encoding="utf8")
            compare.attach_metrics(rows, "SwitchBlade", log)
            self.assertEqual(rows[0]["route"], "math")
            self.assertNotIn("route", rows[1])

    def test_refuse_remote_and_incomplete_runs(self):
        with self.assertRaises(ValueError):
            compare.ask("http://example.com", "model", "hello")
        with self.assertRaises(ValueError):
            compare.report([dict(path="Raw", id="fake")])


if __name__ == "__main__":
    unittest.main()
