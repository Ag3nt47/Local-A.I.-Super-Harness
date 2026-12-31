import json
import unittest

import traps


class TrapTests(unittest.TestCase):
    def test_every_trap_refuses_the_answer_it_was_made_for(self):
        cases = json.loads(traps.FILE.read_text(encoding="utf-8"))
        self.assertEqual(len({c["id"] for c in cases}), len(cases))
        for case in cases:
            self.assertFalse(traps.passes(case, case["wrong"]), case["id"])
            self.assertTrue(traps.passes(case, None))
            for answer in case["accept"]:
                self.assertTrue(traps.passes(case, answer), case["id"])

    def test_json_is_compared_by_value_and_text_by_words(self):
        case = {"accept": ['{"a": 1}']}
        self.assertTrue(traps.passes(case, '{"a":1}'))
        self.assertFalse(traps.passes(case, '{"a":2}'))
        self.assertFalse(traps.passes({"accept": []}, "7"))

    def test_a_command_that_could_not_run_has_not_answered(self):
        self.assertIsNone(traps.answer_of({"route": "python-error", "answer": "SwitchBlade could not"}))
        self.assertEqual(traps.answer_of({"route": "python", "answer": "7"}), "7")


if __name__ == "__main__":
    unittest.main()
