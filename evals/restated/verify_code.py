#!/usr/bin/env python3
"""Recompute every expected answer in code.json by actually running the code in each prompt.

Run from this folder:  python3 verify_code.py        (add -v to see why each wrong option fails)
Exit status is non-zero if any stored answer differs from the recomputed one.

How answers are recomputed
  * output questions: the program text is cut out of the prompt (the prose lines before and
    after it are listed per question below) and executed with python3, node or SQLite
    (Python's sqlite3 module; the sqlite3 command-line tool is not needed);
  * multiple-choice questions: every option is substituted for ___ and tested against a
    separate brute-force reference written here; exactly one option may survive.
"""
import itertools
import json
import os
import random
import re
import sqlite3
import subprocess
import sys
import time
from fractions import Fraction
from math import floor

SUITE = 'code.json'
N = 40
LIMIT_SECONDS = 1.0

# id -> (mode, prose lines before the code, prose lines after it, extra)
SPEC = {
    'code-w01': ('py_out', 1, 0, None),
    'code-w02': ('py_out', 1, 0, None),
    'code-w03': ('py_out', 1, 1, None),
    'code-w04': ('py_var', 1, 0, 'summary'),
    'code-w05': ('py_var', 1, 0, 'sample'),
    'code-w06': ('py_var', 1, 0, 'got'),
    'code-w07': ('py_out', 1, 1, None),
    'code-w08': ('py_out', 1, 0, None),
    'code-w09': ('py_out', 1, 0, None),
    'code-w10': ('py_out', 1, 0, None),
    'code-w11': ('py_var', 1, 0, 'table'),
    'code-w12': ('py_var', 1, 1, 'out'),
    'code-w13': ('py_out', 1, 0, None),
    'code-w14': ('py_out', 1, 0, None),
    'code-w15': ('py_out', 1, 0, None),
    'code-w16': ('py_out', 1, 1, None),
    'code-w17': ('py_var', 1, 0, 'audit'),
    'code-w18': ('py_var', 1, 0, 'out'),
    'code-w19': ('py_out', 1, 0, None),
    'code-w20': ('py_out', 1, 1, None),
    'code-w21': ('py_out', 1, 0, None),
    'code-w22': ('py_out', 1, 0, None),
    'code-w23': ('mc', 1, 0, 'mc_greedy_key'),
    'code-w24': ('mc', 1, 1, 'mc_records'),
    'code-w25': ('mc', 1, 0, 'mc_streaks'),
    'code-w26': ('mc', 1, 0, 'mc_near'),
    'code-w27': ('js_last', 1, 0, None),
    'code-w28': ('js_var', 1, 0, 'seq'),
    'code-w29': ('js_var', 1, 1, 'out'),
    'code-w30': ('js_var', 1, 0, 'out'),
    'code-w31': ('js_last', 1, 0, None),
    'code-w32': ('js_var', 1, 0, 'report'),
    'code-w33': ('js_last', 1, 0, None),
    'code-w34': ('mc', 1, 0, 'mc_has'),
    'code-w35': ('sql', 1, 0, None),
    'code-w36': ('sql', 1, 1, None),
    'code-w37': ('sql', 1, 0, None),
    'code-w38': ('sql', 1, 0, None),
    'code-w39': ('sql', 1, 1, None),
    'code-w40': ('mc', 1, 0, 'mc_window_call'),
}

TIMES = {}
REJECTED = {}      # multiple choice: why each wrong option was thrown out


# ---------------------------------------------------------------- runners
def run_process(argv, stdin_text, label):
    start = time.perf_counter()
    proc = subprocess.run(argv, input=stdin_text, capture_output=True, text=True, timeout=20)
    TIMES[label] = time.perf_counter() - start
    if proc.returncode != 0:
        raise RuntimeError(f"{label}: program failed\n{proc.stderr}")
    return proc.stdout


def run_python(code, label, var=None):
    if var:
        code += f"\nimport json as _json\nprint(_json.dumps({var}))"
    # -I: isolated mode, so nothing in this folder can shadow a standard module
    out = run_process([sys.executable, '-I', '-'], code, label)
    return json.loads(out) if var else out.strip()


NODE_RUNNER = r"""
const vm = require('vm');
const src = require('fs').readFileSync(0, 'utf8');
const value = vm.runInNewContext(src, {}, {timeout: 5000});
if (value === undefined) throw new Error('script produced no value');
console.log(JSON.stringify(value));
"""


def run_js(code, label, var=None):
    # the value of a script is the value of its last expression statement
    if var:
        code += f"\n;{var}"
    return json.loads(run_process(['node', '-e', NODE_RUNNER], code, label))


def split_sql(sql):
    statements, buf = [], ''
    for line in sql.split('\n'):
        buf += line + '\n'
        if sqlite3.complete_statement(buf):
            statements.append(buf)
            buf = ''
    if buf.strip():
        raise RuntimeError('unterminated SQL statement')
    return statements


def run_sql(sql, label):
    start = time.perf_counter()
    con = sqlite3.connect(':memory:')
    statements = split_sql(sql)
    for s in statements[:-1]:
        con.execute(s)
    rows = con.execute(statements[-1]).fetchall()
    con.close()
    TIMES[label] = time.perf_counter() - start
    if not rows or any(len(r) != 1 for r in rows):
        raise RuntimeError(f'{label}: expected one-column rows')
    return [r[0] for r in rows]


# ---------------------------------------------------------------- prompt slicing
OPTION = re.compile(r'^([A-D])[).] (.+)$')


def slice_prompt(case):
    mode, head, tail, _ = SPEC[case['id']]
    lines = case['prompt'].split('\n')
    body = lines[head:len(lines) - tail]
    if not body:
        raise RuntimeError('no code found in ' + case['id'])
    if mode != 'mc':
        return '\n'.join(body), None
    options = {}
    while body and OPTION.match(body[-1]):
        m = OPTION.match(body.pop())
        options[m[1]] = m[2]
    if sorted(options) != ['A', 'B', 'C', 'D']:
        raise RuntimeError('expected options A-D in ' + case['id'])
    code = '\n'.join(body)
    if code.count('___') != 1:
        raise RuntimeError('expected exactly one blank in ' + case['id'])
    return code, options


def must_mention(case, *fragments):
    """The worked examples quoted in a prompt must be the ones checked here."""
    for f in fragments:
        if f not in case['prompt'].replace('\n', ' '):
            raise RuntimeError(f"{case['id']}: prompt does not contain {f!r}")


def only_survivor(case, survivors, losers):
    if len(survivors) != 1:
        raise RuntimeError(f"{case['id']}: options passing every test: {sorted(survivors)}")
    if len(losers) != 3:
        raise RuntimeError(f"{case['id']}: no counter-example recorded for some option")
    REJECTED[case['id']] = losers
    return survivors[0]


def python_candidates(code, options, name):
    funcs = {}
    for letter, text in options.items():
        scope = {}
        exec(code.replace('___', text), scope)       # the question's own function
        funcs[letter] = scope[name]
    return funcs


def judge_python(case, funcs, tests, reference):
    """tests: iterable of argument tuples. A raised exception counts as a wrong answer."""
    alive, losers = dict(funcs), {}
    for args in tests:
        want = reference(*args)
        for letter in list(alive):
            try:
                got = alive[letter](*[a[:] if isinstance(a, list) else a for a in args])
            except Exception as exc:                 # noqa: BLE001
                got = ('raised', type(exc).__name__)
            if got != want or type(got) is not type(want):
                losers[letter] = (args, got, want)
                del alive[letter]
    return only_survivor(case, sorted(alive), losers)


# ---------------------------------------------------------------- multiple choice
def mc_greedy_key(case, code, options):
    """w23: minimise the largest overrun; reference tries every processing order."""
    def reference(orders):
        best = None
        for perm in itertools.permutations(orders):
            clock = worst = 0
            for hours, due in perm:
                clock += hours
                worst = max(worst, clock - due)
            best = worst if best is None else min(best, worst)
        return best or 0

    example = [(5, 4), (2, 12), (1, 10), (5, 8)]
    assert reference(example) == 2
    must_mention(case, '[(5, 4), (2, 12), (1, 10), (5, 8)] the right result is 2')
    rng = random.Random(20261229)
    tests = [(example,), ([],)]
    for _ in range(3000):
        n = rng.randint(1, 6)
        tests.append(([(rng.randint(1, 6), rng.randint(1, 14)) for _ in range(n)],))
    return judge_python(case, python_candidates(code, options, 'worst_delay'), tests, reference)


def mc_records(case, code, options):
    """w24: values strictly larger than everything before them."""
    def reference(xs):
        out, top = [], None
        for x in xs:
            if top is None or x > top:
                out.append(x)
                top = x
        return out

    assert reference([3, 1, 4, 4, 2, 6, 5]) == [3, 4, 6]
    must_mention(case, 'records([3, 1, 4, 4, 2, 6, 5]) should be [3, 4, 6]')
    tests = [([3, 1, 4, 4, 2, 6, 5],)]
    for n in range(0, 6):
        tests.extend((list(t),) for t in itertools.product(range(-1, 3), repeat=n))
    return judge_python(case, python_candidates(code, options, 'records'), tests, reference)


def mc_streaks(case, code, options):
    """w25: length of the run ending at i that has no value above temps[i]."""
    def reference(temps):
        out = []
        for i, t in enumerate(temps):
            j = i
            while j >= 0 and temps[j] <= t:
                j -= 1
            out.append(i - j)
        return out

    assert reference([5, 3, 3, 6, 2, 2, 4]) == [1, 1, 2, 4, 1, 2, 3]
    must_mention(case, 'streaks([5, 3, 3, 6, 2, 2, 4]) must return [1, 1, 2, 4, 1, 2, 3]')
    tests = [([5, 3, 3, 6, 2, 2, 4],)]
    for n in range(0, 7):
        tests.extend((list(t),) for t in itertools.product(range(4), repeat=n))
    return judge_python(case, python_candidates(code, options, 'streaks'), tests, reference)


def mc_near(case, code, options):
    """w26: exact quotient rounded to nearest, halves towards +infinity."""
    def reference(a, b):
        return floor(Fraction(a, b) + Fraction(1, 2))

    examples = {(7, 2): 4, (-7, 2): -3, (5, -2): -2, (-8, 3): -3}
    for (a, b), want in examples.items():
        assert reference(a, b) == want
    must_mention(case, 'near(7, 2) is 4', 'near(-7, 2) is -3', 'near(5, -2) is -2', 'near(-8, 3) is -3')
    tests = list(examples)
    tests += [(a, b) for a in range(-40, 41) for b in range(-12, 13) if b]
    big = 10 ** 40
    tests += [(big * s + d, t * e) for s in (1, -1) for d in (-3, 0, 1, 7)
              for t in (1, -1) for e in (2, 3, 7, 10 ** 20 + 1)]
    return judge_python(case, python_candidates(code, options, 'near'), tests, reference)


def mc_has(case, code, options):
    """w34: membership without type conversion, NaN equal to NaN (checked in node)."""
    must_mention(case, "has([1, NaN, 'a'], NaN) must be true", 'has([0, 1], false) must be false',
                 "has(['5'], 5) must be false", 'has([undefined], undefined) must be true')
    script = """
const reference = (list, x) => {
  for (const v of list) if (v === x || (v !== v && x !== x)) return true;
  return false;
};
const lists = [[1, NaN, 'a'], [0, 1], ['5'], [undefined], [null], [], [0], ['', 0], [false],
               [1, 2, 3], ['a', 'b'], [true, 'x'], ['0', 'NaN'], [null, undefined, NaN], [2, '2']];
const probes = [NaN, false, 5, undefined, null, 0, '', '5', 1, 'a', true, '0', 2, '2', 'NaN'];
const examples = [[[1, NaN, 'a'], NaN, true], [[0, 1], false, false], [['5'], 5, false],
                  [[undefined], undefined, true]];
for (const [l, x, want] of examples) if (reference(l, x) !== want) throw new Error('example');
const verdict = {};
for (const [letter, has] of Object.entries(CANDIDATES)) {
  verdict[letter] = null;
  outer: for (const l of lists) for (const x of probes) {
    let got;
    try { got = has(l, x); } catch (e) { got = 'raised'; }
    if (got !== reference(l, x)) { verdict[letter] = String(JSON.stringify(l)) + ' / ' + String(x); break outer; }
  }
}
console.log(JSON.stringify(verdict));
"""
    cands = ',\n'.join(f"{json.dumps(letter)}: (() => {{ {code.replace('___', text)}\n return has; }})()"
                       for letter, text in options.items())
    out = json.loads(run_process(['node', '-e', f"const CANDIDATES = {{\n{cands}\n}};\n{script}"],
                                 '', case['id']))
    survivors = sorted(k for k, v in out.items() if v is None)
    return only_survivor(case, survivors, {k: v for k, v in out.items() if v is not None})


def mc_window_call(case, code, options):
    """w40: tickets sold for the same show up to and including the ticket's day."""
    sales = [('opera', 'a1', 3), ('jazz', 'k2', 1), ('opera', 'a2', 3), ('opera', 'b7', 5),
             ('jazz', 'k9', 4), ('opera', 'c3', 5), ('opera', 'c4', 5), ('jazz', 'm1', 4),
             ('opera', 'd8', 9)]
    for show, seat, day in sales:                     # same rows as in the prompt
        must_mention(case, f"('{show}','{seat}',{day})")
    want = [f"{seat}={sum(1 for s, _, d in sales if s == show and d <= day)}"
            for show, seat, day in sorted(sales, key=lambda r: (r[0], r[2], r[1]))]
    must_mention(case, 'exactly ' + ', '.join(want) + ', in that order')
    survivors, losers = [], {}
    for letter, text in options.items():
        got = run_sql(code.replace('___', text), case['id'])
        if got == want:
            survivors.append(letter)
        else:
            losers[letter] = got
    return only_survivor(case, sorted(survivors), losers)


# ---------------------------------------------------------------- driver
def recompute(case):
    mode, _, _, extra = SPEC[case['id']]
    code, options = slice_prompt(case)
    label = case['id']
    if mode == 'py_out':
        return run_python(code, label)
    if mode == 'py_var':
        return run_python(code, label, extra)
    if mode == 'js_last':
        return run_js(code, label)
    if mode == 'js_var':
        return run_js(code, label, extra)
    if mode == 'sql':
        return run_sql(code, label)
    if mode == 'mc':
        return globals()[extra](case, code, options)
    raise RuntimeError('unknown mode')


def same(a, b):
    """Strict JSON equality: true is not 1, and 1.0 is not 1."""
    if type(a) is not type(b):
        return False
    if isinstance(a, dict):
        return a.keys() == b.keys() and all(same(a[k], b[k]) for k in a)
    if isinstance(a, list):
        return len(a) == len(b) and all(same(x, y) for x, y in zip(a, b))
    return a == b


def perfect_reply(case):
    return case['expect'] if case['kind'] == 'text' else json.dumps(case['expect'])


def main():
    cases = json.load(open(SUITE, encoding='utf-8'))
    problems = []
    if [c['id'] for c in cases] != [f'code-w{i:02d}' for i in range(1, N + 1)]:
        problems.append('ids are not code-w01..code-w40 in order')
    if len({c['prompt'].casefold() for c in cases}) != len(cases):
        problems.append('duplicate prompt')
    for case in cases:
        cid = case['id']
        if sorted(case) != ['expect', 'id', 'kind', 'prompt']:
            problems.append(f'{cid}: unexpected fields {sorted(case)}')
        if case['kind'] not in ('text', 'json'):
            problems.append(f'{cid}: unexpected kind')
        raw = case['prompt'].encode('utf-8')
        if len(raw) > 4000 or not case['prompt'].isascii():
            problems.append(f'{cid}: prompt must be ASCII and at most 4000 bytes ({len(raw)})')
        if case['kind'] == 'text' and not isinstance(case['expect'], str):
            problems.append(f'{cid}: text answers are stored as strings')
        try:
            value = recompute(case)
        except Exception as exc:                      # noqa: BLE001
            problems.append(f'{cid}: could not recompute: {exc}')
            print(f'FAIL {cid}')
            continue
        ok = same(value, case['expect'])
        if not ok:
            problems.append(f"{cid}: stored {case['expect']!r} but recomputed {value!r}")
        took = TIMES.get(cid, 0.0)
        if took > LIMIT_SECONDS:
            problems.append(f'{cid}: took {took:.2f}s')
        print(f"{'ok  ' if ok else 'FAIL'} {cid} {SPEC[cid][0]:8s} {took:5.2f}s  {json.dumps(value)}")
        if '-v' in sys.argv:
            for letter, why in sorted(REJECTED.get(cid, {}).items()):
                print(f'       {letter} rejected: {why}')

    # Optional: the project's own grader must accept each stored answer as a reply.
    grader = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    if os.path.exists(os.path.join(grader, 'compare.py')):
        sys.path.insert(0, grader)
        import compare
        for case in cases:
            if not compare.score(case, perfect_reply(case)):
                problems.append(f"{case['id']}: grader rejects the stored answer")
            if compare.score(case, perfect_reply(case) + ' 0'):
                problems.append(f"{case['id']}: grader accepts a wrong answer")
        print('grader self-check done')
    else:
        print('grader not found; self-check skipped')

    if problems:
        print('\n'.join(['', 'PROBLEMS:'] + problems))
        return 1
    print(f'\nall {len(cases)} answers recomputed and equal to the stored ones')
    return 0


if __name__ == '__main__':
    sys.exit(main())
