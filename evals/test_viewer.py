"""Check that the offline report displays all scored questions safely."""
import json
import unittest
from html.parser import HTMLParser

import compare
import viewer


class Page(HTMLParser):
    def __init__(self):
        super().__init__()
        self.tags = []
        self.text = []

    def handle_starttag(self, tag, attrs):
        self.tags.append(tag)

    def handle_data(self, data):
        self.text.append(data)


class ViewerTest(unittest.TestCase):
    def test_portable_report(self):
        path = compare.HERE / 'original-run.jsonl'
        rows = [json.loads(line) for line in path.read_text(encoding='utf-8').splitlines()]
        first = next(row for row in rows if not row['passed'])
        first['answer'] = '</pre><script>unexpected()</script>'
        html = viewer.render(rows, 'original')
        page = Page()
        page.feed(html)
        self.assertEqual(page.tags.count('details'), 100)
        self.assertEqual(page.tags.count('script'), 1)
        self.assertIn(first['answer'], ''.join(page.text))
        self.assertIn("default-src 'none'", html)
        first['passed'] = True
        with self.assertRaises(ValueError):
            viewer.render(rows, 'original')

    def test_paired_without_raw_model(self):
        path = compare.HERE / 'original-run.jsonl'
        rows = [json.loads(line) for line in path.read_text(encoding='utf-8').splitlines()]
        rows = [row for row in rows if row['path'] != 'Raw']
        page = viewer.render(rows, 'original')
        self.assertIn('with Previous', page)
        self.assertEqual(page.count('<details '), 100)

    def test_full_diagnostic_comparison(self):
        folder = compare.HERE / 'crux'
        def load(name):
            return [json.loads(line) for line in (folder / name).read_text(encoding='utf-8').splitlines()]
        first, current = load('initial-full.jsonl'), load('full.jsonl')
        page = viewer.render(current, 'crux-full', initial=first)
        self.assertEqual(page.count('<details '), 800)
        self.assertIn("First run", page)
        self.assertIn("Retest", page)
        self.assertIn("50% time goal", page)
        with self.assertRaises(ValueError):
            viewer.render(current, 'crux-full', initial=first[:-1])

    def test_independent_suites(self):
        cases = compare.read_suite() + compare.read_suite(compare.HERE / "replication") + compare.read_suite(compare.HERE / "independent")
        cases += compare.read_suite(compare.HERE / "gauntlet")
        self.assertEqual(len({c["prompt"].casefold() for c in cases}), 400)
        self.assertEqual(len({c["id"] for c in cases}), 400)


if __name__ == "__main__":
    unittest.main()
