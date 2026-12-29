#!/usr/bin/env python3
"""Recompute every expected answer in code.json by running the programs.

Run from this folder:  python3 verify_code.py          (checks code.json, exits non-zero on any mismatch)
                       python3 verify_code.py --show   (only prints the recomputed answers)

The program texts below are the source of truth.  For every question the checker
  1. asserts that the program text appears verbatim in the stored prompt,
  2. runs it (python3 / node / SQLite through Python's sqlite3 module),
  3. asserts that the stored `expect` equals what the run produced.
Multiple-choice questions are checked by running every option against an independent
reference over a sweep of inputs and requiring exactly one option to be right everywhere.
"""
import itertools
import json
import os
import re
import sqlite3
import subprocess
import sys
from fractions import Fraction  # noqa: F401  (kept for exact arithmetic if a sweep needs it)

HERE = os.path.dirname(os.path.abspath(__file__))

P = {}  # id -> spec


def py_print(qid, code):
    P[qid] = dict(lang='py', mode='stdout', kind='text', code=code.strip('\n'))


def py_var(qid, var, code):
    P[qid] = dict(lang='py', mode='var', var=var, kind='json', code=code.strip('\n'))


def js_last(qid, code):
    P[qid] = dict(lang='js', mode='last', kind='json', code=code.strip('\n'))


def js_var(qid, var, code):
    P[qid] = dict(lang='js', mode='var', var=var, kind='json', code=code.strip('\n'))


def sql(qid, code):
    P[qid] = dict(lang='sql', kind='json', code=code.strip('\n'))


def mcq(qid, lang, code, options, check, **extra):
    P[qid] = dict(lang=lang, mode='mcq', kind='text', code=code.strip('\n'), options=options,
                  check=check, **extra)


# --------------------------------------------------------------------------- 01-22 Python

py_print('code-u01', r'''
from functools import lru_cache

@lru_cache(maxsize=None)
def fill(room, prev):
    if room == 0:
        return 1
    total = 0
    for size in (1, 3, 4):
        if size <= room and size + prev != 5:
            total += fill(room - size, size)
    return total

print(fill(34, 0))
''')

py_print('code-u02', r'''
x, trail = 11, []
while x not in trail:
    trail.append(x)
    x = (2 * x * x + 9 * x + 4) % 1187
i = trail.index(x)
print(i, len(trail) - i, max(trail[i:]))
''')

py_print('code-u03', r'''
from collections import deque
circle = deque(range(1, 281))
hop, left = 4, []
while len(circle) > 4:
    circle.rotate(-hop)
    left.append(circle.popleft())
    hop = (hop * 7 + 2) % 13
print(max(circle) - min(circle), left[6], sum(left[::40]))
''')

py_var('code-u04', 'report', r'''
import heapq
pots = [(n * 9) % 14 + 2 for n in range(130)]
kilns = [(0, k) for k in range(3)]
loads = [0] * 3
long_starts = 0
for hours in pots:
    free, k = heapq.heappop(kilns)
    loads[k] += 1
    if hours > 9:
        long_starts += free
    heapq.heappush(kilns, (free + hours, k))
report = [sorted(kilns)[1][0], k, long_starts % 1000] + loads
''')

py_var('code-u05', 'picked', r'''
from itertools import islice

def feed():
    a, b = 4, 7
    while True:
        yield a
        a, b = b, (a + 3 * b) % 19

def crates(src):
    crate, evens = [], 0
    for v in src:
        crate.append(v)
        evens += v % 2 == 0
        if evens == 2:
            yield crate
            crate, evens = [], 0

picked = [max(c) * len(c) - c[0] for c in islice(crates(feed()), 2, 8)]
''')

py_var('code-u06', 'res', r'''
def gate(fee, passed=set()):
    count = 0
    def enter(name):
        nonlocal count
        if name in passed:
            return -count
        passed.add(name)
        count += 1
        return count * fee + len(passed)
    return enter

north, south = gate(10), gate(100)
res = [north('ann'), south('bo'), south('ann'), north('cy'), north('bo')]
vip = gate(1000, {'ann'})
res.append(vip('dee'))
res.append(vip('ann'))
res.append(south('dee') + north('eve'))
''')

py_print('code-u07', r'''
herbs = "basil thyme sage dill mint cumin clove anise fennel sumac chive nutmeg".split()
herbs.sort(key=lambda h: h[-2:])
herbs.sort(key=lambda h: len(set(h)), reverse=True)
herbs.sort(key=lambda h: h[0] in "cdm")
print('+'.join(h[-1] + h[1] for h in herbs[2:9]))
''')

py_print('code-u08', r'''
import re
board = "flight BA117 dep 09:40 gate 12; flight LH9 dep 7:05; flight AF1380 dep 23:15 gate 4; train T88 dep 11:30; flight KL64 dep 06:55 gate 31; flight ba2 dep 13:00 gate 7; flight QF40 dep 14:20"
found = re.findall(r'flight ([A-Z]{2})(\d+) dep (\d\d?):(\d\d)(?: gate (\d+))?', board)
rows = sorted((int(h) * 60 + int(m) - int(g or 0), line.lower() + num[-1]) for line, num, h, m, g in found)
print(rows[0][1], rows[-2][1], sum(v for v, _ in rows) // len(rows))
''')

py_print('code-u09', r'''
net = 0
for a in range(-8, 9, 3):
    for b in (-4, 3, 6):
        q, r = divmod(a, b)
        net += q * 4 - r + (-a // b) + abs(a) % b - round(a / 4) + int(-a / b)
print(net)
''')

py_print('code-u10', r'''
crc = 0xA5
for n in range(1, 2501):
    low = n & -n
    fold = (n >> 3) ^ (n << 2)
    if n.bit_length() % 2 == bin(n).count('1') % 2:
        crc = (crc + fold) ^ low
    else:
        crc ^= (fold | low) + (~n & 0x0F)
    crc &= 0xFFF
print(crc)
''')

py_var('code-u11', 'table', r'''
from collections import defaultdict
line = "lamp limb leap lob dump damp drop dub camp comb clap crab cub shop ship slab stab sleep leap cub drop lamp"
shelves = defaultdict(list)
for w in line.split():
    shelves[w[0] + w[-1]].append(w)
table = {v[-1]: sum(map(len, v)) * 10 + len(set(v))
         for v in shelves.values() if len(v) > len(set(v)) or len(v) == 3}
''')

py_var('code-u12', 'out', r'''
from itertools import combinations_with_replacement, accumulate, groupby
base = [2, 3, 7, 8, 11]
vals = sorted(a * b - a for a, b in combinations_with_replacement(base, 2))
spans = [(even, max(g)) for even, g in groupby(vals, key=lambda v: v % 2 == 0)]
out = list(accumulate(top if even else -top for even, top in spans))[-3:] + [len(spans), spans[1][1]]
''')

py_print('code-u13', r'''
shelf = {'top': [4, (1, 2)], 'mid': {'l': 3, 'r': [5, {'x': 6}, 2]}, 'low': (7, [8, 1], {'y': [9]})}

def tally(obj, d=1):
    if isinstance(obj, dict):
        return max(tally(v, d + 1) for v in obj.values()) + len(obj) * d
    if isinstance(obj, tuple):
        return sum(tally(v, d) for v in obj) - d
    if isinstance(obj, list):
        return sum(tally(v, d + 2) for v in obj[-2:])
    return obj * d

print(tally(shelf))
''')

py_print('code-u14', r'''
s = "thunderstorm"
for n in (3, 5, 2, 4):
    head, sep, tail = s.partition(s[n])
    s = tail[::-1] + sep.upper() + head
    if n % 2:
        s = s[::2] + s[1::2]
print(s)
''')

py_print('code-u15', r'''
trays = (6, 10, 15, 28)
order = 190
ways = [1] + [0] * order
for size in trays:
    for n in range(size, order + 1):
        ways[n] += ways[n - size]
fewest = [0] * (order + 1)
for n in range(1, order + 1):
    fewest[n] = min([fewest[n - size] + 1 for size in trays if size <= n and fewest[n - size] >= 0] or [-1])
print(ways[order], fewest[order], fewest.count(3))
''')

py_print('code-u16', r'''
from collections import deque
yard = ["..#...#...",
        ".#..#...#.",
        ".#.##.#.#.",
        "P..#..#..T",
        "##.#.##.#.",
        "...#....#.",
        ".#...##..."]
H, W = len(yard), len(yard[0])
src = next((i, j) for i in range(H) for j in range(W) if yard[i][j] == 'P')
far = {src: 0}
line = deque([src])
while line:
    i, j = line.popleft()
    for a, b in ((i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)):
        if 0 <= a < H and 0 <= b < W and yard[a][b] != '#' and (a, b) not in far:
            far[(a, b)] = far[(i, j)] + 1
            line.append((a, b))
goal = next(d for (i, j), d in far.items() if yard[i][j] == 'T')
print(goal, sum(1 for d in far.values() if d > goal))
''')

py_var('code-u17', 'out', r'''
from itertools import islice, takewhile
src = iter(range(2, 100, 5))
a = next(src)
found = 17 in src
pairs = list(zip(src, 'xy'))
low = list(takewhile(lambda v: v < 50, src))
trio = list(islice(src, 1, 6, 2))
rest = list(src)
out = [a, int(found), pairs[1][0], len(low), low[-1], sum(trio), rest[0], len(rest), next(src, -1)]
''')

py_var('code-u18', 'out', r'''
g = [[6 * r + c for c in range(1, 6)] for r in range(3)]
for step in range(3):
    g = [list(col) for col in zip(*g)][::-1]
    g[step].reverse()
    g.append(g.pop(0))
out = [len(g), g[1][1]] + [max(row) - row[0] for row in g]
''')

py_print('code-u19', r'''
notes = []

def taps(items):
    try:
        for it in items:
            try:
                yield int(it) * 2
            except GeneratorExit:
                notes.append('G')
                raise
            except ValueError:
                notes.append('v')
                yield -1
            else:
                notes.append('e')
            finally:
                notes.append(it[0])
    finally:
        notes.append('|')

t = taps(['4', 'x7', '15', '9', 'k'])
seen = [next(t) for _ in range(4)]
t.close()
print(sum(seen), ''.join(notes))
''')

py_print('code-u20', r'''
prog = ["mov n 15", "mov c 0", "mov top n", "jodd n 6", "div n 2", "jmp 8",
        "mul n 3", "add n 1", "add c 1", "jle n top 11", "mov top n", "jne n 1 3"]
reg, pc, ticks = {}, 0, 0

def num(tok):
    return reg[tok] if tok in reg else int(tok)

while pc < len(prog):
    op, *arg = prog[pc].split()
    ticks += 1
    jump = None
    if op == 'mov':
        reg[arg[0]] = num(arg[1])
    elif op == 'add':
        reg[arg[0]] += num(arg[1])
    elif op == 'mul':
        reg[arg[0]] *= num(arg[1])
    elif op == 'div':
        reg[arg[0]] //= num(arg[1])
    elif op == 'jmp':
        jump = arg[0]
    elif op == 'jodd' and num(arg[0]) % 2:
        jump = arg[1]
    elif op == 'jle' and num(arg[0]) <= num(arg[1]):
        jump = arg[2]
    elif op == 'jne' and num(arg[0]) != num(arg[1]):
        jump = arg[2]
    pc = pc + 1 if jump is None else int(jump)
print(reg['top'], reg['c'], ticks)
''')

py_print('code-u21', r'''
cubes = {n ** 3 for n in range(1, 14)}
pairs = {a + b for a in cubes for b in cubes if a < b}
fives = {n for n in range(1, 4400) if sum(map(int, str(n))) % 5 == 0}
hits = sorted(pairs & fives)
rest = pairs - fives
print(len(pairs), len(hits), hits[3], max(rest) - min(rest))
''')

py_print('code-u22', r'''
def factoradic(n):
    digits, radix = '', 2
    while n:
        n, r = divmod(n, radix)
        digits = str(r) + digits
        radix += 1
    return digits + '0'

print(factoradic(100), factoradic(463), sum(factoradic(k).count('2') for k in range(1, 150)))
''')


# --------------------------------------------------------------------------- 23-26 Python multiple choice

def _run_option(code, option, fname):
    ns = {}
    exec(code.replace('___', option), ns)
    return ns[fname]


def _safe(fn, *args):
    try:
        return ('ok', fn(*args))
    except Exception as exc:  # an option that crashes is simply wrong
        return ('err', type(exc).__name__)


def _letters_right(spec, fname, cases, reference):
    """Letters whose function agrees with the reference on every case."""
    good = []
    for letter, text in spec['options'].items():
        fn = _run_option(spec['code'], text, fname)
        if all(_safe(fn, *args) == ('ok', reference(*args)) for args in cases):
            good.append(letter)
    return good


def check_u23(spec):
    def reference(spans):
        cells = set()
        for lo, hi in spans:
            cells.update(range(lo, hi))  # unit cells [c, c+1)
        return len(cells)
    one = [(lo, hi) for lo in range(6) for hi in range(lo + 1, 7)]
    cases = [([],)] + [([a],) for a in one] + [([a, b],) for a in one for b in one]
    cases += [([a, b, c],) for a in one[::2] for b in one[1::3] for c in one[::4]]
    cases.append((list(spec['example'][0]),))
    assert reference(list(spec['example'][0])) == spec['example'][1]
    return _letters_right(spec, 'covered', cases, lambda s: reference(s))


mcq('code-u23', 'py', r'''
def covered(spans):
    total, reach = 0, float('-inf')
    for lo, hi in sorted(spans, key=___):
        if hi > reach:
            total += hi - max(lo, reach)
            reach = hi
    return total
''', {'A': 'lambda s: s[1]', 'B': 'lambda s: s[1] - s[0]', 'C': 'lambda s: s[0]', 'D': 'lambda s: -s[1]'},
    check_u23, example=([(4, 9), (1, 3), (12, 15), (2, 6), (13, 14)], 11))


def check_u24(spec):
    def reference(xs):
        out = []
        for i in range(len(xs)):
            left_ok = True if i == 0 else xs[i - 1] < xs[i]
            right_ok = True if i == len(xs) - 1 else xs[i + 1] < xs[i]
            if left_ok and right_ok:
                out.append(xs[i])
        return out
    cases = [(list(t),) for n in range(0, 6) for t in itertools.product(range(4), repeat=n)]
    cases.append((list(spec['example'][0]),))
    assert reference(list(spec['example'][0])) == spec['example'][1]
    assert reference([8]) == [8]
    return _letters_right(spec, 'summits', cases, reference)


mcq('code-u24', 'py', r'''
def summits(xs):
    return [x for i, x in enumerate(xs) if ___]
''', {'A': 'xs[i - 1] < x > xs[i + 1]',
      'B': '(i == 0 or xs[i - 1] < x) and x > xs[(i + 1) % len(xs)]',
      'C': 'xs[max(i - 1, 0)] < x > xs[min(i + 1, len(xs) - 1)]',
      'D': '(i == 0 or xs[i - 1] < x) and (i == len(xs) - 1 or x > xs[i + 1])'},
    check_u24, example=([6, 2, 5, 5, 3, 7, 1, 4], [6, 7, 4]))


def check_u25(spec):
    def reference(digits, k):
        keep = len(digits) - k
        return min(''.join(c) for c in itertools.combinations(digits, keep))
    cases = []
    for n in range(1, 7):
        for t in itertools.product('1234' if n < 6 else '123', repeat=n):
            for k in range(0, n):
                cases.append((''.join(t), k))
    cases.append(spec['example'][0])
    assert reference(*spec['example'][0]) == spec['example'][1]
    return _letters_right(spec, 'lowest', cases, reference)


mcq('code-u25', 'py', r'''
def lowest(digits, k):
    keep = []
    for d in digits:
        while k and keep and ___:
            keep.pop()
            k -= 1
        keep.append(d)
    return ''.join(keep[:len(keep) - k])
''', {'A': 'keep[-1] >= d', 'B': 'keep[0] > d', 'C': 'keep[-1] > d', 'D': 'keep[-1] < d'},
    check_u25, example=(('5283914', 3), '2314'))


def check_u26(spec):
    def reference(a, b):
        m = abs(b)
        for r in range(m):  # brute force for small numbers
            if (a - r) % m == 0:
                return r
        raise AssertionError
    small = [(a, b) for a in range(-40, 41) for b in range(-9, 10) if b]
    for args, want in spec['example']:
        assert reference(*args) == want
    good = _letters_right(spec, 'wrap', small, reference)
    # very large operands: the remainder is known by construction (a = q*b + r)
    big = []
    for q in (10 ** 30 + 7, -(10 ** 30) - 7):
        for b in (10 ** 25 + 3, -(10 ** 25) - 3):
            for r in (0, 1, 12345, 10 ** 25 + 2):
                big.append(((q * b + r, b), r))
    still = []
    for letter in good:
        fn = _run_option(spec['code'], spec['options'][letter], 'wrap')
        if all(_safe(fn, *args) == ('ok', want) for args, want in big):
            still.append(letter)
    return still


mcq('code-u26', 'py', r'''
def wrap(a, b):
    return ___
''', {'A': 'a % b', 'B': 'abs(a % b)', 'C': 'a - b * int(a / b)', 'D': 'a % abs(b)'},
    check_u26, example=[((17, 5), 2), ((-17, 5), 3), ((17, -5), 2), ((-17, -5), 3)])


# --------------------------------------------------------------------------- 27-34 JavaScript

js_last('code-u27', r'''
const pool = [1, '1', [1], true, 'true', null, 0, '', ' ', [], {}, '0', undefined, [[]], 'x'];
let hits = 0, mark = '';
for (const p of pool) {
  if (p == 1) hits += 1;
  if (p == 0) hits += 10;
  if (p == null) hits += 100;
  if (typeof p !== 'number' && p * 2 >= 0) mark += (typeof p)[0];
}
[hits, mark, pool.filter(p => p + '' === '').length, 1 + '2' - 1,
 'b' + 'a' + +'a' + 'a', [1, 2] + [3], true + true + '1', null >= 0 && null != 0]
''')

js_var('code-u28', 'out', r'''
function rig() {
  const hooks = [];
  let sum = 0;
  for (var i = 0; i < 3; i++) {
    let own = i + 1;
    hooks.push(function (x) {
      sum += x * own;
      own += i;
      return sum + own;
    });
  }
  i = 5;
  return hooks;
}
const h = rig();
const out = [h[0](1), h[1](1), h[2](1), h[0](2), h[2](0), h[1](-1)];
''')

js_var('code-u29', 'out', r'''
const raw = [];
for (let j = 1; j <= 24; j++) raw.push((j * j * 7 + j * 3) % 109);
const asText = raw.slice().sort();
const asNum = raw.slice().sort((a, b) => a - b);
const out = [asText[0], asText[1], asText[23], asNum.filter((v, i) => v === asText[i]).length,
             ...raw.filter(v => v % 5 === 0).sort((a, b) => b - a).slice(1, 3),
             raw.indexOf(asNum[23]), asText.indexOf(asNum[0])];
''')

js_var('code-u30', 'out', r'''
const order = {no: 12, buyer: {first: 'Mo', last: undefined}, lines: [['pen', 3], ['ink'], , ['pad', 0]],
               note: null, rush: false, tag: 'x'};
const {no, buyer: {first, last = first + no, nick = last.length},
       lines: [[item, n = 1], [item2, n2 = n * 2], third = ['none'], [, n4 = 9], fifth],
       note = 'n/a', rush = true, ...extra} = order;
let [u, v = u + 1, ...w] = [n4, undefined, n2, item];
[v, u] = [u, w.pop()];
const out = [last, nick, n2, third[0], n4, fifth === undefined, note, rush,
             Object.keys(extra).join(), u, v, w.join('|')];
''')

js_last('code-u31', r'''
const stock = new Map();
for (let t = 1; t <= 500; t++) {
  const sku = (t * t + 5 * t) % 19;
  const have = stock.get(sku) ?? 0;
  if (have >= 6) stock.delete(sku);
  else stock.set(sku, have + (t % 3) + 1);
  if (stock.size > 7) stock.delete(Math.min(...stock.keys()));
}
const keys = [...stock.keys()];
[stock.size, keys[0], keys[keys.length - 1], [...stock.values()].reduce((a, b) => a + b, 0),
 Math.min(...keys)]
''')

js_var('code-u32', 'out', r'''
const log = [];
function* steps(label, top) {
  let i = 0;
  try {
    while (i < top) {
      const got = yield label + i;
      i += got === undefined ? 1 : got;
    }
    return label + '!';
  } finally {
    log.push(label + i);
  }
}
const p = steps('p', 3);
const spread = [...p];
const q = steps('q', 10);
const [q0, q1] = q;
const r = steps('r', 10);
r.next();
const r1 = r.next(4).value;
const r2 = r.return('bye');
const s = steps('s', 2);
s.next();
s.next();
const s3 = s.next();
const out = [spread.join(''), q0 + q1, q.next().done, r1, r2.value, r2.done, s3.value, s3.done,
             log.join(' ')];
''')

js_last('code-u33', r'''
let h = 23;
for (const ch of 'fourth-wording') {
  h = (h * 37 ^ ch.charCodeAt(0)) | 0;
  h = (h << 3) | (h >>> 29);
}
const cells = ['12', '5', '110', '8', '40', '19'].map(parseInt);
[h, h >>> 24, (h & 0x3f).toString(4), cells.filter(Number.isNaN).length,
 cells.filter(c => c >= 0).reduce((a, b) => a + b, 0), -22 % 6, 2 ** -1 * 4 ** 2 % 5, h >> 30]
''')


def run_node(script):
    r = subprocess.run(['node', '-e', script], capture_output=True, text=True, timeout=30)
    if r.returncode != 0:
        raise RuntimeError(r.stderr)
    return r.stdout.strip()


def check_u34(spec):
    harness = r'''
const code = %s, options = %s;
function want(n, marks) {
  const rows = [];
  for (let i = 0; i < n; i++) rows.push([]);
  for (const [i, m] of marks) rows[i].push(m);
  return JSON.stringify(rows);
}
const good = [];
for (const [letter, text] of Object.entries(options)) {
  const shelves = new Function(code.replace('___', text) + '\nreturn shelves;')();
  let ok = true;
  for (let n = 0; n <= 5 && ok; n++) {
    const markSets = [[]];
    if (n > 0) markSets.push([[0, 'x']], [[n - 1, 'y'], [0, 'x'], [0, 'z']]);
    if (n > 2) markSets.push([[1, 'q'], [2, 'r']]);
    for (const marks of markSets) {
      let got;
      try {
        const rows = shelves(n);
        for (const [i, m] of marks) rows[i].push(m);
        got = Array.isArray(rows) && rows.length === n && rows.every((r, i) => i in rows && Array.isArray(r))
          ? JSON.stringify(rows) : 'bad shape';
      } catch (e) { got = 'threw'; }
      if (got !== want(n, marks)) ok = false;
    }
  }
  if (ok) good.push(letter);
}
console.log(JSON.stringify(good));
''' % (json.dumps(spec['code']), json.dumps(spec['options']))
    return json.loads(run_node(harness))


mcq('code-u34', 'js', r'''
function shelves(n) {
  return ___;
}
''', {'A': 'Array.from({length: n}, () => [])', 'B': 'new Array(n).fill([])',
      'C': 'new Array(n).map(() => [])', 'D': 'Array.of(n).map(() => [])'}, check_u34)


# --------------------------------------------------------------------------- 35-40 SQLite

sql('code-u35', r'''
CREATE TABLE stream(id INTEGER PRIMARY KEY, name TEXT, joins INT, km INT);
INSERT INTO stream VALUES (1,'Main',NULL,120),(2,'Alder',1,40),(3,'Birch',1,65),(4,'Cove',2,18),
  (5,'Dell',2,22),(6,'Elm',3,30),(7,'Fern',6,12),(8,'Gill',6,9),(9,'Holt',4,7),(10,'Ivy',3,15),
  (11,'Jade',9,5),(12,'Kelp',5,31);
WITH RECURSIVE flow(src, at, hops, dist) AS (
  SELECT id, id, 0, km FROM stream
  UNION ALL
  SELECT f.src, nxt.id, f.hops + 1, f.dist + nxt.km
  FROM flow f JOIN stream cur ON cur.id = f.at JOIN stream nxt ON nxt.id = cur.joins)
SELECT name || ' ' || MAX(hops) || ' ' || MAX(dist)
FROM flow JOIN stream ON stream.id = flow.src
GROUP BY src HAVING MAX(hops) >= 3
ORDER BY MAX(dist) / MAX(hops) DESC, name;
''')

sql('code-u36', r'''
WITH gym(who, wk) AS (VALUES ('kai',3),('kai',4),('lea',1),('kai',5),('lea',2),('lea',3),('mo',2),
  ('lea',6),('kai',7),('kai',8),('mo',4),('mo',5),('lea',7),('nia',9),('kai',9),('mo',6),('lea',8),
  ('mo',7),('nia',7),('oz',5),('oz',6),('oz',1)),
tagged AS (SELECT who, wk, wk - ROW_NUMBER() OVER (PARTITION BY who ORDER BY wk) AS gap FROM gym),
streak AS (SELECT who, MIN(wk) AS wk1, MAX(wk) AS wk2, COUNT(*) AS len FROM tagged GROUP BY who, gap)
SELECT who || ':' || wk1 || '-' || wk2 || '/' || len
FROM (SELECT *, ROW_NUMBER() OVER (PARTITION BY who ORDER BY wk2 DESC) AS recency FROM streak)
WHERE recency = 1 ORDER BY len DESC, who DESC;
''')

sql('code-u37', r'''
WITH r(id, x, y) AS (VALUES (1,2,NULL),(2,NULL,2),(3,3,3),(4,NULL,NULL),(5,7,1),(6,1,7),(7,2,2))
SELECT v FROM (
  SELECT 1 AS n, COUNT(x) * 10 + COUNT(DISTINCT y) AS v FROM r
  UNION ALL SELECT 2, COUNT(*) FROM r WHERE x = y OR x <> y
  UNION ALL SELECT 3, COUNT(*) FROM r WHERE x IN (SELECT y FROM r)
  UNION ALL SELECT 4, COUNT(*) FROM (SELECT x FROM r UNION SELECT y FROM r)
  UNION ALL SELECT 5, SUM(IFNULL(MAX(x, y), 50)) FROM r
  UNION ALL SELECT 6, COUNT(*) FROM r a JOIN r b ON a.x IS b.y AND a.id < b.id
) ORDER BY n;
''')

sql('code-u38', r'''
CREATE TABLE grower(id INT, name TEXT);
CREATE TABLE plot(id INT, grower INT, soil TEXT);
CREATE TABLE crop(plot INT, veg TEXT, kg INT, lost INT);
INSERT INTO grower VALUES (1,'Tess'),(2,'Omar'),(3,'Pia'),(4,'Quin'),(5,'Rolf'),(6,'Suki');
INSERT INTO plot VALUES (40,1,'clay'),(41,1,'sand'),(42,2,'loam'),(43,3,'sand'),(44,3,'loam'),
  (45,3,'clay'),(46,5,'sand'),(47,6,'loam'),(48,6,'loam');
INSERT INTO crop VALUES (40,'leek',12,2),(40,'kale',8,8),(41,'bean',20,1),(42,'leek',25,0),
  (42,'beet',9,3),(42,'kale',7,7),(43,'bean',30,2),(44,'beet',6,1),(44,'leek',11,4),
  (45,'kale',4,0),(47,'bean',3,3),(48,'beet',14,5),(48,'leek',2,0);
SELECT g.name FROM grower g
LEFT JOIN plot p ON p.grower = g.id AND p.soil <> 'sand'
LEFT JOIN crop c ON c.plot = p.id AND c.lost < c.kg
GROUP BY g.id
HAVING COUNT(c.veg) <> 1 AND COALESCE(SUM(c.kg - c.lost), 0) < 20
ORDER BY COUNT(DISTINCT p.id) DESC, COALESCE(MAX(c.kg), 0), g.name DESC;
''')

sql('code-u39', r'''
WITH bid(id, lot, amt) AS (VALUES (1,'p',50),(2,'q',20),(3,'p',65),(4,'r',40),(5,'q',35),(6,'p',60),
  (7,'r',40),(8,'q',30),(9,'r',55),(10,'p',80),(11,'q',45),(12,'r',50)),
w AS (SELECT *,
    MAX(amt) OVER (PARTITION BY lot ORDER BY id ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING) AS top_before,
    COUNT(*) OVER (PARTITION BY lot ORDER BY id) AS nth,
    amt - FIRST_VALUE(amt) OVER (PARTITION BY lot ORDER BY id) AS gain,
    RANK() OVER (ORDER BY amt DESC) AS place
  FROM bid)
SELECT id * 100 + place * 10 + nth FROM w
WHERE top_before IS NULL OR amt <= top_before
ORDER BY gain DESC, id;
''')


def run_sql(text):
    con = sqlite3.connect(':memory:')
    rows = None
    for stmt in [s for s in text.split(';') if s.strip()]:
        rows = con.execute(stmt).fetchall()
    con.close()
    assert rows and all(len(r) == 1 for r in rows)
    return [r[0] for r in rows]


def check_u40(spec):
    data = spec['data']
    latest = {}
    for acct, day, bal in data:
        if acct not in latest or day > latest[acct][0]:
            latest[acct] = (day, bal)
    want = ['%s%d:%d' % (acct, day, bal - latest[acct][1]) for acct, day, bal in sorted(data)]
    assert want == spec['rows'], want
    values = ','.join("('%s',%d,%d)" % row for row in data)
    assert values in spec['code'].replace('\n  ', '')
    good = []
    for letter, text in spec['options'].items():
        try:
            got = run_sql(spec['code'].replace('___', text))
        except sqlite3.Error:
            continue
        if got == want:
            good.append(letter)
    return good


mcq('code-u40', 'sql', r'''
WITH snap(acct, day, bal) AS (VALUES ('cash',1,300),('save',2,900),('cash',4,250),('save',5,940),
  ('cash',6,410),('save',8,880),('cash',9,275))
SELECT acct || day || ':' || (bal - ___ OVER (PARTITION BY acct ORDER BY day DESC))
FROM snap ORDER BY acct, day;
''', {'A': 'FIRST_VALUE(bal)', 'B': 'LAST_VALUE(bal)', 'C': 'MAX(bal)', 'D': 'LAG(bal, 1, bal)'},
    check_u40,
    data=[('cash', 1, 300), ('save', 2, 900), ('cash', 4, 250), ('save', 5, 940), ('cash', 6, 410),
          ('save', 8, 880), ('cash', 9, 275)],
    rows=['cash1:25', 'cash4:-25', 'cash6:135', 'cash9:0', 'save2:20', 'save5:60', 'save8:0'])


# Sentences of the multiple-choice prompts that quote example data; they are rebuilt here from the
# same data the sweeps use, so a typo in a prompt's example cannot slip through.
P['code-u23']['prompt_must_contain'] = [
    'covered(%r) should be %d' % P['code-u23']['example']]
P['code-u24']['prompt_must_contain'] = [
    'summits(%r) should be %r' % P['code-u24']['example'], 'summits([8]) should be [8]']
P['code-u25']['prompt_must_contain'] = [
    'lowest(%r, %d) should return %r' % (P['code-u25']['example'][0] + (P['code-u25']['example'][1],))]
P['code-u26']['prompt_must_contain'] = [
    'wrap(%d, %d) is %d' % (a, b, r) for (a, b), r in P['code-u26']['example']]
P['code-u34']['prompt_must_contain'] = [
    "const s = shelves(3); s[0].push('x'); s[2].push('y');", "s is [['x'], [], ['y']]"]
P['code-u40']['prompt_must_contain'] = [', '.join(P['code-u40']['rows']) + '.']


# --------------------------------------------------------------------------- runners

NODE_WRAP = r'''
const vm = require('vm');
const src = %s;
const value = vm.runInNewContext(src);
function walk(v) {
  if (v === undefined) throw new Error('undefined in result');
  if (typeof v === 'number' && !Number.isFinite(v)) throw new Error('non-finite number in result');
  if (Object.is(v, -0)) throw new Error('negative zero in result');
  if (v !== null && typeof v === 'object') for (const k of Object.keys(v)) walk(v[k]);
}
walk(value);
console.log(JSON.stringify(value));
'''


def recompute(qid):
    spec = P[qid]
    if spec.get('mode') == 'mcq':
        good = spec['check'](spec)
        assert len(good) == 1, (qid, 'options right everywhere:', good)
        return good[0]
    if spec['lang'] == 'py':
        code = spec['code']
        if spec['mode'] == 'var':
            code += '\nimport json as _json\nprint(_json.dumps(%s))' % spec['var']
        r = subprocess.run([sys.executable, '-I', '-c', code], capture_output=True, text=True, timeout=30)
        assert r.returncode == 0, (qid, r.stderr)
        out = r.stdout.rstrip('\n')
        assert '\n' not in out, (qid, 'more than one output line')
        return json.loads(out) if spec['mode'] == 'var' else out
    if spec['lang'] == 'js':
        code = spec['code']
        if spec['mode'] == 'var':
            code += '\n;' + spec['var']
        return json.loads(run_node(NODE_WRAP % json.dumps(code)))
    if spec['lang'] == 'sql':
        return run_sql(spec['code'])
    raise ValueError(qid)


def same_json(a, b):
    if type(a) is not type(b):
        return False
    if isinstance(a, dict):
        return a.keys() == b.keys() and all(same_json(a[k], b[k]) for k in a)
    if isinstance(a, list):
        return len(a) == len(b) and all(same_json(x, y) for x, y in zip(a, b))
    return a == b


def main():
    ids = ['code-u%02d' % i for i in range(1, 41)]
    assert list(P) == ids, 'program table out of order'
    answers = {qid: recompute(qid) for qid in ids}
    if '--show' in sys.argv:
        for qid in ids:
            print(qid, json.dumps(answers[qid]))
        return 0
    cases = json.load(open(os.path.join(HERE, 'code.json'), encoding='utf-8'))
    problems = []
    if [c.get('id') for c in cases] != ids:
        problems.append('ids are not code-u01..code-u40 in order')
    if len({c['prompt'].casefold() for c in cases}) != len(cases):
        problems.append('duplicate prompt')
    for case in cases:
        qid, spec = case['id'], P[case['id']]
        prompt = case['prompt']
        if sorted(case) != ['expect', 'id', 'kind', 'prompt']:
            problems.append(qid + ': unexpected record fields')
        if case['kind'] != spec['kind']:
            problems.append(qid + ': kind should be ' + spec['kind'])
        if not prompt.isascii() or len(prompt.encode()) > 4000:
            problems.append(qid + ': prompt must be ASCII and at most 4000 bytes')
        if spec['code'] not in prompt:
            problems.append(qid + ': the program that was run is not in the prompt verbatim')
        if spec.get('mode') == 'mcq':
            for letter, text in spec['options'].items():
                pattern = r'(?m)^\(?%s[).:]\s+%s$' % (letter, re.escape(text))
                if len(re.findall(pattern, prompt)) != 1:
                    problems.append('%s: option %s missing or altered' % (qid, letter))
            for piece in spec.get('prompt_must_contain', []):
                if piece not in prompt:
                    problems.append('%s: prompt lacks %r' % (qid, piece))
        want = answers[qid]
        if spec['kind'] == 'json':
            ok = same_json(case['expect'], want)
        else:
            ok = isinstance(case['expect'], str) and case['expect'] == want
        if not ok:
            problems.append('%s: stored %r, recomputed %r' % (qid, case['expect'], want))
    # Optional: the project's own grader must accept the perfect reply (skipped if it is not there).
    evals = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    if os.path.exists(os.path.join(evals, 'compare.py')):
        sys.path.insert(0, evals)
        import compare
        for case in cases:
            reply = json.dumps(case['expect']) if case['kind'] == 'json' else case['expect']
            if not compare.score(case, reply):
                problems.append(case['id'] + ': perfect reply is not accepted by compare.score')
    for line in problems:
        print('FAIL', line)
    print('%d questions checked, %d problems' % (len(cases), len(problems)))
    return 1 if problems else 0


if __name__ == '__main__':
    sys.exit(main())
