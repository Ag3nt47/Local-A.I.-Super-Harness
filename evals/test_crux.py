import unittest

import crux


class LiteralTest(unittest.TestCase):
    def test_same_value(self):
        self.assertTrue(crux.score("('Ada',[1,2])", '("Ada", [1, 2])'))
        self.assertFalse(crux.score("'Ada'", "Ada"))
        self.assertFalse(crux.score("True", "1"))
        self.assertFalse(crux.score("[1, 2]", "(1, 2)"))
        self.assertFalse(crux.score("1", "int('1')"))
        self.assertFalse(crux.score("'ABC'", "'abc'"))
        self.assertFalse(crux.score("1", "[" * 900))
