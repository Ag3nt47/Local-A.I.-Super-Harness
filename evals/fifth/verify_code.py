"""Runs the program inside every prompt of code.json and compares its result with the stored answer."""
import itertools
import json
import os
import random
import re
import sqlite3
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
# id: (language, first line of the program in the prompt, number of lines, name to read (None: output / last expression), lettered?)
SPEC = {
    'code-z01': ('py', 2, 12, None, False),
    'code-z02': ('py', 2, 8, None, False),
    'code-z03': ('py', 0, 8, None, False),
    'code-z04': ('py', 2, 13, 'report', False),
    'code-z05': ('py', 2, 18, 'picked', False),
    'code-z06': ('py', 2, 16, 'seen', False),
    'code-z07': ('py', 2, 5, None, False),
    'code-z08': ('py', 2, 6, None, False),
    'code-z09': ('py', 2, 9, None, False),
    'code-z10': ('py', 2, 9, None, False),
    'code-z11': ('py', 2, 6, 'summary', False),
    'code-z12': ('py', 0, 6, 'answer', False),
    'code-z13': ('py', 2, 12, None, False),
    'code-z14': ('py', 2, 6, None, False),
    'code-z15': ('py', 2, 12, None, False),
    'code-z16': ('py', 2, 17, None, False),
    'code-z17': ('py', 2, 9, 'left', False),
    'code-z18': ('py', 2, 6, 'final', False),
    'code-z19': ('py', 2, 28, None, False),
    'code-z20': ('py', 2, 27, None, False),
    'code-z21': ('py', 2, 7, None, False),
    'code-z22': ('py', 2, 9, None, False),
    'code-z23': ('py', 2, 7, None, True),
    'code-z24': ('py', 2, 3, None, True),
    'code-z25': ('py', 2, 8, None, True),
    'code-z26': ('py', 2, 2, None, True),
    'code-z27': ('js', 2, 8, None, False),
    'code-z28': ('js', 0, 17, 'results', False),
    'code-z29': ('js', 2, 5, 'out', False),
    'code-z30': ('js', 2, 7, 'result', False),
    'code-z31': ('js', 2, 19, None, False),
    'code-z32': ('js', 2, 24, 'got', False),
    'code-z33': ('js', 2, 8, None, False),
    'code-z34': ('js', 2, 8, None, True),
    'code-z35': ('sql', 2, 13, None, False),
    'code-z36': ('sql', 2, 12, None, False),
    'code-z37': ('sql', 2, 11, None, False),
    'code-z38': ('sql', 2, 15, None, False),
    'code-z39': ('sql', 2, 11, None, False),
    'code-z40': ('sql', 2, 6, None, True),
}


def program(q):
    _, start, n, _, _ = SPEC[q['id']]
    return '\n'.join(q['prompt'].split('\n')[start:start + n])


def run(cmd, src):
    p = subprocess.run(cmd, input=src, capture_output=True, text=True, timeout=10)
    if p.returncode:
        raise RuntimeError(p.stderr)
    return p.stdout


def sql(src):
    con = sqlite3.connect(':memory:')
    parts = [s for s in src.split(';') if s.strip()]
    for s in parts[:-1]:
        con.execute(s)
    rows = con.execute(parts[-1]).fetchall()
    assert all(len(r) == 1 for r in rows)
    return [r[0] for r in rows]


def evaluate(lang, src, probe):
    if lang == 'py':
        if probe:
            return json.loads(run([sys.executable, '-'], src + f'\nimport json\nprint(json.dumps({probe}))\n'))
        out = run([sys.executable, '-'], src)
        assert out.count('\n') == 1
        return out.rstrip('\n')
    if lang == 'js':
        if probe:
            return json.loads(run(['node', '-'], src + f'\nconsole.log(JSON.stringify({probe}));\n'))
        wrap = f'const vm = require("vm"); console.log(JSON.stringify(vm.runInNewContext({json.dumps(src)})));'
        return json.loads(run(['node', '-'], wrap))
    return sql(src)


def lists(rng, values, top, n):
    return [[rng.choice(values) for _ in range(rng.randrange(top))] for _ in range(n)]


def good_lights(f, rng):
    def best(ps):
        ends = sorted({e for _, e in ps})
        return next(k for k in range(len(ps) + 1) for c in itertools.combinations(ends, k)
                    if all(any(s <= x <= e for x in c) for s, e in ps))
    spans = [(a, b) for a in range(9) for b in range(a, 9)]
    return f([(1, 9), (2, 3), (3, 6), (7, 8)]) == 2 and all(f(list(p)) == best(p) for p in lists(rng, spans, 7, 800))


def good_repeats(f, rng):
    def ref(xs):
        return [x for i, x in enumerate(xs) if xs[:i].count(x) == 1]
    return f(['a', 'b', 'a', 'a', 'c', 'b']) == ['a', 'b'] and f(['x', 'y']) == [] and \
        all(f(x) == ref(x) for x in lists(rng, 'abcd', 9, 800))


def good_lower(f, rng):
    def ref(p):
        return [next((j for j in range(i + 1, len(p)) if p[j] < p[i]), -1) for i in range(len(p))]
    return f([5, 3, 3, 4, 1]) == [1, 4, 4, 4, -1] and all(f(x) == ref(x) for x in lists(rng, range(-4, 7), 9, 800))


def good_cdiv(f, rng):
    def ref(a, b):
        return abs(a) // abs(b) * (1 if (a < 0) == (b < 0) else -1)
    pairs = [(a, b) for a in range(-20, 21) for b in range(-9, 10) if b]
    pairs += [(rng.randrange(-10 ** 60, 10 ** 60), rng.choice((-1, 1)) * rng.randrange(1, 10 ** 20)) for _ in range(200)]
    return [f(*p) for p in ((7, 2), (-7, 2), (7, -2), (-7, -2))] == [3, -3, -3, 3] and all(f(*p) == ref(*p) for p in pairs)


def good_first_repeat(src):
    test = '''
const words = ['valueOf', 'constructor', 'toString', 'pen', 'ink', 'hasOwnProperty', 'isPrototypeOf', 'true', 'undefined'];
const ref = ws => { for (let i = 0; i < ws.length; i++) if (ws.indexOf(ws[i]) < i) return ws[i]; return null; };
let ok = firstRepeat(['valueOf', 'pen', 'constructor', 'pen']) === 'pen';
for (const a of words) for (const b of words) for (const c of words)
  for (const l of [[], [a], [a, b], [a, b, c]]) ok = ok && firstRepeat(l) === ref(l);
console.log(ok);
'''
    return run(['node', '-'], src + test).strip() == 'true'


def python_test(name, check):
    def test(src):
        env = {}
        exec(src, env)
        try:
            return check(env[name], random.Random(5))
        except (TypeError, OverflowError, IndexError, StopIteration):
            return False
    return test


TESTS = {
    'code-z23': python_test('lights', good_lights),
    'code-z24': python_test('repeats', good_repeats),
    'code-z25': python_test('next_lower', good_lower),
    'code-z26': python_test('cdiv', good_cdiv),
    'code-z34': good_first_repeat,
    'code-z40': lambda src: sql(src) == ['ida', 'jon', 'kai', 'max', 'ned', 'pia', 'rob'],
}


def answer(q):
    lang, _, _, probe, lettered = SPEC[q['id']]
    src = program(q)
    if not lettered:
        return evaluate(lang, src, probe)
    options = re.findall(r'^([A-D])[):] (.+)$', q['prompt'], re.M)
    assert [k for k, _ in options] == list('ABCD') and src.count('___') == 1
    right = [k for k, text in options if TESTS[q['id']](src.replace('___', text))]
    assert len(right) == 1, (q['id'], right)
    return right[0]


def main():
    qs = json.load(open(os.path.join(HERE, 'code.json')))
    bad = [q['id'] for q in qs if [answer(q), answer(q)] != [q['expect']] * 2]
    if len(qs) != 40 or [q['id'] for q in qs] != list(SPEC):
        bad.append('ids')
    print('code:', len(qs), 'questions,', 'DIFFERENCES ' + ' '.join(bad) if bad else 'all match')
    return bool(bad)


if __name__ == '__main__':
    sys.exit(main())
