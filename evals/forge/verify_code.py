"""Recomputes every reply in code.json from the programs typed below. Exit code 1 on any mismatch."""
import itertools
import json
import os
import re
import resource
import signal
import sqlite3
import subprocess
import sys

CODE = {}
CHECKS = {}
LIMIT = 15        # seconds for one question


def check(case_id):
    def add(fn):
        def timed(blocks):
            signal.alarm(LIMIT)
            try:
                return fn(blocks)
            finally:
                signal.alarm(0)
        CHECKS[case_id] = timed
        return fn
    return add


CAP = 768 << 20
resource.setrlimit(resource.RLIMIT_DATA, (CAP, CAP))    # a runaway program must not hurt the machine


def _run(cmd, code):
    r = subprocess.run(cmd, input=code, capture_output=True, text=True, timeout=15)
    if r.returncode:
        raise RuntimeError(r.stderr[-1500:])
    return r.stdout.strip()


def py(code):
    """Run a Python program, return what it prints."""
    return _run([sys.executable, '-I', '-'], code)


def js(code):
    """Run a JavaScript program in node, return what it prints."""
    return _run(['node', '--max-old-space-size=128', '-'], code)


def ns(code):
    """Execute Python definitions and return the namespace."""
    env = {'__name__': 'loaded'}
    exec(compile(code, '<case>', 'exec'), env)
    return env


def swap(code, old, new):
    """Apply a described change. The old text must occur exactly once."""
    if code.count(old) != 1:
        raise ValueError('not exactly once: ' + old)
    return code.replace(old, new)


def sql(setup, query=None, con=None):
    """Run a script, then a query. Returns the rows."""
    con = con or sqlite3.connect(':memory:', isolation_level=None)
    con.executescript(setup)
    return [list(r) for r in con.execute(query)] if query else con


def line(code, n):
    return code.split('\n')[n - 1]


def one(items):
    """The single true choice of a mapping letter -> bool."""
    hit = [k for k, v in items.items() if v]
    if len(hit) != 1:
        raise ValueError('not unique: %r' % (items,))
    return hit[0]


def numbered(code):
    """Remove the 'NN| ' prefix of a listing."""
    return re.sub(r'(?m)^ *\d+\| ?', '', code)


def pick(text, *numbers):
    """Item count, then the items with these 1-based numbers."""
    parts = text.split()
    return ' '.join([str(len(parts))] + [parts[n - 1] for n in numbers])


# ---- forge-c01: vm-interpreter
CODE['forge-c01'] = {
    'A': r'''class Trap(Exception):
    def __init__(self, code):
        super().__init__(code)
        self.code = code


class Frame:
    def __init__(self, code, args):
        self.code = code
        self.pc = 0
        self.slots = list(args) + [0] * 4
        self.stack = []
        self.handlers = []


class Machine:
    def __init__(self, funcs):
        self.funcs = {k: [tuple(s.split()) for s in v.split(';')]
                      for k, v in funcs.items()}
        self.out = []
        self.ticks = 0

    def run(self, name, *args):
        f = Frame(self.funcs[name], args)
        while True:
            op, *arg = f.code[f.pc]
            f.pc += 1
            self.ticks += 1
            try:
                done, value = self.step(f, op, arg)
                if done:
                    return value
            except Trap as t:
                if not f.handlers:
                    raise
                target, depth = f.handlers.pop()
                del f.stack[depth:]
                f.stack.append(t.code)
                f.pc = target

    def step(self, f, op, arg):
        s = f.stack
        n = int(arg[-1]) if arg and arg[-1].lstrip('-').isdigit() else 0
        if op == 'push':
            s.append(n)
        elif op == 'load':
            s.append(f.slots[n])
        elif op == 'store':
            f.slots[n] = s.pop()
        elif op in ('add', 'sub', 'mul', 'mod'):
            b, a = s.pop(), s.pop()
            if op == 'mod' and b == 0:
                raise Trap(77)
            s.append({'add': a + b, 'sub': a - b, 'mul': a * b,
                      'mod': a % b if b else 0}[op])
        elif op == 'jz':
            if s.pop() == 0:
                f.pc = n
        elif op == 'jmp':
            f.pc = n
        elif op == 'try':
            f.handlers.append((n, len(s)))
        elif op == 'endtry':
            f.handlers.pop()
        elif op == 'throw':
            raise Trap(s.pop())
        elif op == 'call':
            s.append(self.run(arg[0], *[s.pop() for _ in range(n)]))
        elif op == 'print':
            self.out.append(s.pop())
        elif op == 'sum':
            total = sum(s)
            s.clear()
            s.append(total)
        elif op == 'ret':
            return True, s.pop()
        return False, None


FUNCS = {
    # slot 0 = divisor, slot 1 = value
    'safe': 'try 7;push 5;push 6;load 1;load 0;mod;ret;push 1000;add;sum;ret',
    'risky': 'load 0;push 3;mod;push 2;sub;jz 8;load 0;ret;push 40;load 0;throw',
    'main': ('push 6;store 0;push 9;try 19;load 0;jz 29;push 20;load 0;push 3;sub;'
             'call safe 2;print;load 0;load 0;call risky 1;add;print;endtry;jmp 24;'
             'load 0;mul;store 1;load 1;print;load 0;push 1;sub;store 0;jmp 3;'
             'endtry;sum;print;push 0;ret'),
}
m = Machine(FUNCS)
try:
    r = m.run('main')
except (Trap, IndexError) as e:
    r = type(e).__name__
print(*m.out, r, m.ticks, sep=',')
''',
}


@check('forge-c01')
def _(C):
    a = C['A']
    b = swap(a, "                del f.stack[depth:]\n", "")
    x, y = py(a), py(b)
    assert x != y
    return y


# ---- forge-c02: cache-policy-change
CODE['forge-c02'] = {
    'A': r'''class Entry:
    __slots__ = ('value', 'expiry', 'hits', 'stamp', 'ttl')

    def __init__(self, value, expiry, stamp, ttl):
        self.value = value
        self.expiry = expiry
        self.hits = 0
        self.stamp = stamp
        self.ttl = ttl


class Cache:
    """Evicts the fewest hits first, then the oldest use."""

    def __init__(self, room):
        self.room = room
        self.data = {}
        self.now = 0
        self.seq = 0
        self.gone = []

    def tick(self, n):
        self.now += n

    def get(self, key):
        self.seq += 1
        e = self.data.get(key)
        if e is None:
            return None
        if self.now >= e.expiry:
            del self.data[key]
            self.gone.append(key.lower())
            return None
        e.hits += 1
        e.stamp = self.seq
        return e.value

    def put(self, key, value, ttl):
        self.seq += 1
        if key not in self.data and len(self.data) >= self.room:
            self.make_room()
        self.data[key] = Entry(value, self.now + ttl, self.seq, ttl)

    def make_room(self):
        victim = min(self.data, key=lambda k: (self.data[k].hits, self.data[k].stamp))
        del self.data[victim]
        self.gone.append(victim)


SCRIPT = """
put A 1 10
put B 2 4
get A
put C 3 9
get B
tick 3
get B
put D 4 6
tick 2
get A
get D
get B
put E 5 3
put C 6 8
tick 4
get C
get E
put F 7 20
get B
get A
put G 8 5
get C
put D 9 2
tick 2
get D
get F
put H 1 9
get G
put A 2 9
"""

c = Cache(4)
seen = []
for line in SCRIPT.split('\n'):
    if not line:
        continue
    op, *rest = line.split()
    if op == 'put':
        c.put(rest[0], int(rest[1]), int(rest[2]))
    elif op == 'tick':
        c.tick(int(rest[0]))
    else:
        v = c.get(rest[0])
        seen.append('-' if v is None else str(v))
print(''.join(seen), ''.join(c.gone), ''.join(sorted(c.data)))
''',
}


@check('forge-c02')
def _(C):
    a = C['A']
    b = swap(a, "        e.hits += 1\n", "        e.hits += 1\n        e.expiry = self.now + e.ttl\n")
    b = swap(b, "        victim = min(", "        dead = [k for k, e in self.data.items() if self.now >= e.expiry]\n"
             "        for k in dead:\n            del self.data[k]\n            self.gone.append(k)\n"
             "        if dead:\n            return\n        victim = min(")
    b = swap(b, "        self.data[key] = Entry(value, self.now + ttl, self.seq, ttl)\n",
             "        old = self.data.get(key)\n        self.data[key] = Entry(value, self.now + ttl, self.seq, ttl)\n"
             "        if old is not None and self.now < old.expiry:\n            self.data[key].hits = old.hits\n")
    # the order in which several expired entries are dropped must not be ambiguous
    rev = swap(b, "for k in dead:", "for k in dead[::-1]:")
    assert py(b) == py(rev) != py(a), (py(a), py(b), py(rev))
    return py(b)


# ---- forge-c03: scheduler-simulation
CODE['forge-c03'] = {
    'A': r'''import heapq

QUANTUM = 2
SWITCH_COST = 1
AGE_EVERY = 4


class Job:
    def __init__(self, name, arrive, prio, phases, needs=()):
        self.name = name
        self.arrive = arrive
        self.base = prio
        self.phases = list(phases)      # cpu, io, cpu, io, ... cpu
        self.needs = set(needs)
        self.queued_at = None
        self.done = None

    def level(self, now):
        return self.base - (now - self.queued_at) // AGE_EVERY


class Runner:
    def __init__(self, jobs, quantum):
        self.jobs = {j.name: j for j in jobs}
        self.quantum = quantum
        self.now = 0
        self.ready = []
        self.events = []
        self.waiting = {}
        self.last = None
        self.serial = 0
        for j in jobs:
            self.at(j.arrive, 'arrive', j)

    def at(self, when, what, job):
        self.serial += 1
        heapq.heappush(self.events, (when, self.serial, what, job))

    def enqueue(self, job, now):
        job.queued_at = now
        self.ready.append(job)

    def drain(self):
        while self.events and self.events[0][0] <= self.now:
            when, _, what, job = heapq.heappop(self.events)
            if what == 'arrive':
                open_needs = {n for n in job.needs if self.jobs[n].done is None}
                if open_needs:
                    self.waiting[job.name] = open_needs
                    continue
            self.enqueue(job, when)

    def finish(self, job):
        job.done = self.now
        for name in sorted(self.waiting):
            left = self.waiting[name]
            left.discard(job.name)
            if not left:
                del self.waiting[name]
                self.enqueue(self.jobs[name], self.now)

    def pick(self):
        best = min(self.ready, key=lambda j: (j.level(self.now), j.queued_at, j.name))
        self.ready.remove(best)
        return best

    def run(self):
        while self.ready or self.events:
            self.drain()
            if not self.ready:
                self.now = self.events[0][0]
                continue
            job = self.pick()
            if self.last not in (None, job.name):
                self.now += SWITCH_COST
            self.last = job.name
            step = min(self.quantum, job.phases[0])
            self.now += step
            job.phases[0] -= step
            self.drain()
            if job.phases[0]:
                self.enqueue(job, self.now)
            elif len(job.phases) == 1:
                self.finish(job)
            else:
                self.at(self.now + job.phases[1], 'io', job)
                del job.phases[:2]
        return self.jobs


def workload():
    return [
        Job('web', 0, 1, [2, 5, 2, 5, 1]),
        Job('etl', 0, 4, [7, 2, 4]),
        Job('mail', 3, 2, [3, 1, 3], needs=['web']),
        Job('scan', 4, 3, [6]),
        Job('bill', 6, 2, [1, 6, 5]),
        Job('ping', 9, 0, [1, 3, 1, 3, 1, 3, 1]),
    ]


if __name__ == '__main__':
    done = Runner(workload(), QUANTUM).run()
    print({n: j.done for n, j in done.items()})
''',
}


@check('forge-c03')
def _(C):
    e = ns(C['A'])
    r = [e['Runner'](e['workload'](), q).run()['etl'].done for q in (1, 2, 3, 4, 5)]
    for q in (1, 5):
        assert "'etl': %d" % r[q - 1] in py(swap(C['A'], 'QUANTUM = 2', 'QUANTUM = %d' % q))
    return r


# ---- forge-c04: custom-expression-language
CODE['forge-c04'] = {
    'A': r'''- Tokens are non-negative decimal integers, the operators + - * / ^ ? : ! and parentheses. Blanks mean nothing.
- From tightest to loosest binding: postfix !, then prefix -, then ^, then + and - (one level), then * and / (one level), then the conditional a ? b : c. Yes, plus and minus really bind tighter than times and divide.
- ^ groups to the right. Both of its operands may carry a prefix minus, so 2^-1^2 is read as 2^((-1)^2). A prefix minus takes in only the postfix expression after it (another prefix minus may follow it), so -2^2 is (-2)^2.
- + - * / group to the left. The conditional groups to the right, and its middle part may be any expression.
- x! is x*(x+1)/2 for every integer x, also negative ones. It may be repeated: 3!! is (3!)!.
- a^b with b >= 0 is the usual power (0^0 is 1). With b < 0 the result is 0.
- a/b rounds toward minus infinity. Division by zero gives 0.
- The conditional takes its middle part if a is greater than 0, otherwise the last part.
''',
    'B': r'''1) 2 * 3 + 4 * 5 - 6
2) -3! ^ 2 - 1 / 7
3) 2 ^ 3 ^ 2 / 3 + 4!
4) 5 - 9 * 2 ? 1 : 0 ? 8 : 3 + 3 * 2 - 7
5) -4!! - 2 ^ 3 / 2 - -3
6) (1 - 2 ^ 2!) / 2 * -2 ^ 3 + 4 / 0 - 0 ? 9 : 7 / 2 - 5
''',
}


@check('forge-c04')
def _(C):
    # evaluator 1: recursive descent
    def ev(text):
        t = re.findall(r'\d+|\S', text)
        p = [0]
        def peek():
            return t[p[0]] if p[0] < len(t) else None
        def take():
            p[0] += 1
            return t[p[0] - 1]
        def atom():
            x = take()
            if x == '(':
                v = cond()
                assert take() == ')'
            else:
                v = int(x)
            while peek() == '!':
                take()
                v = v * (v + 1) // 2
            return v
        def neg():
            if peek() == '-':
                take()
                return -neg()
            return atom()
        def pw(a, b):
            return a ** b if b >= 0 else 0
        def power():
            a = neg()
            if peek() == '^':
                take()
                return pw(a, power())
            return a
        def add():
            a = power()
            while peek() in ('+', '-'):
                a = a + power() if take() == '+' else a - power()
            return a
        def mul():
            a = add()
            while peek() in ('*', '/'):
                if take() == '*':
                    a = a * add()
                else:
                    b = add()
                    a = a // b if b else 0
            return a
        def cond():
            a = mul()
            if peek() == '?':
                take()
                b = cond()
                assert take() == ':'
                c = cond()
                return b if a > 0 else c
            return a
        v = cond()
        assert p[0] == len(t)
        return v
    # evaluator 2: Python objects with rewritten operators
    class N(int):
        pass
    def tri(v):
        return v * (v + 1) // 2
    def ev2(text):
        s = re.sub(r'\s', '', text)
        def split(s, ops, last):
            d = 0
            hits = []
            for i, ch in enumerate(s):
                d += (ch == '(') - (ch == ')')
                if d == 0 and ch in ops and i and s[i - 1] not in '+-*/^?:(':
                    hits.append(i)
            return hits[-1 if last else 0] if hits else None
        def top(s):
            d = 0
            for i, ch in enumerate(s):
                d += (ch == '(') - (ch == ')')
                if d == 0 and ch == '?':
                    k = 0
                    e = 0
                    for j in range(i + 1, len(s)):
                        e += (s[j] == '(') - (s[j] == ')')
                        if e == 0 and s[j] == '?':
                            k += 1
                        if e == 0 and s[j] == ':':
                            if k == 0:
                                return top(s[i + 1:j]) if top(s[:i]) > 0 else top(s[j + 1:])
                            k -= 1
            for ops, last in (('*/', True), ('+-', True), ('^', False)):
                i = split(s, ops, last)
                if i is not None:
                    a, b = top(s[:i]), top(s[i + 1:])
                    o = s[i]
                    return (a * b if o == '*' else (a // b if b else 0) if o == '/' else a + b if o == '+'
                            else a - b if o == '-' else a ** b if b >= 0 else 0)
            if s[0] == '-':
                return -top(s[1:])
            if s[-1] == '!':
                return tri(top(s[:-1]))
            return top(s[1:-1]) if s[0] == '(' else int(s)
        return top(s)
    out = []
    for l in C['B'].strip().split('\n'):
        e = l.split(') ', 1)[1]
        assert ev(e) == ev2(e), e
        out.append(ev(e))
    return out


# ---- forge-c05: pick-the-correct-patch
CODE['forge-c05'] = {
    'A': r'''def free_slots(busy, lo, hi, need):
    out, cur = [], lo
    for s, e in sorted(busy):
        if s - cur >= need:
            out.append((cur, s))
        cur = e
    if hi - cur >= need:
        out.append((cur, hi))
    return out
''',
    'B': r'''# A
def free_slots(busy, lo, hi, need):
    out, cur = [], lo
    for s, e in sorted(busy):
        if s - cur >= need:
            out.append((cur, min(s, hi)))
        cur = max(cur, e)
    if hi - cur >= need:
        out.append((cur, hi))
    return out

# B
def free_slots(busy, lo, hi, need):
    out, cur = [], lo
    for s, e in sorted(busy, key=lambda p: p[1]):
        s, e = max(s, lo), min(e, hi)
        if s - cur >= need:
            out.append((cur, s))
        cur = max(cur, e)
    if hi - cur >= need:
        out.append((cur, hi))
    return out

# C
def free_slots(busy, lo, hi, need):
    out, cur = [], lo
    for s, e in sorted(busy) + [(hi, hi)]:
        s = min(s, hi)
        if s - cur >= need:
            out.append((cur, s))
        cur = max(cur, e)
    return out

# D
def free_slots(busy, lo, hi, need):
    out, cur = [], lo
    for s, e in sorted((max(s, lo), min(e, hi)) for s, e in busy):
        if s - cur >= need:
            out.append((cur, s))
        cur = e if e > cur else cur
        if cur >= hi:
            return out
    out.append((cur, hi))
    return out
''',
}


@check('forge-c05')
def _(C):
    ok = {}
    parts = re.split(r'(?m)^# ([A-D])\n', C['B'])[1:]
    iv = [(a, b) for a in range(-1, 7) for b in range(a + 1, 8)]
    lo, hi = 1, 5
    def ref(busy, need):
        free = [x for x in range(lo, hi) if not any(s <= x < e for s, e in busy)]
        out = []
        for x in free:
            if out and out[-1][1] == x:
                out[-1][1] = x + 1
            else:
                out.append([x, x + 1])
        return [tuple(p) for p in out if p[1] - p[0] >= need]
    for k, src in zip(parts[::2], parts[1::2]):
        f = ns(src)['free_slots']
        ok[k] = all(f(list(b), lo, hi, n) == ref(b, n)
                    for m in range(4) for b in itertools.product(iv, repeat=m) for n in ((1, 2) if m < 3 else (1,)))
    return one(ok)


# ---- forge-c06: pick-the-correct-patch
CODE['forge-c06'] = {
    'B': r'''# A
def first_ge_rotated(a, x):
    lo, hi = 0, len(a) - 1
    while lo < hi:
        mid = (lo + hi) // 2
        if a[mid] > a[hi]:
            lo = mid + 1
        else:
            hi = mid
    b = a[lo:] + a[:lo]
    lo, hi = 0, len(b)
    while lo < hi:
        mid = (lo + hi) // 2
        if b[mid] < x:
            lo = mid + 1
        else:
            hi = mid
    return b[lo] if lo < len(b) else None

# B
def first_ge_rotated(a, x):
    lo, hi = 0, len(a) - 1
    while lo < hi:
        mid = (lo + hi) // 2
        if a[mid] > a[hi]:
            lo = mid + 1
        elif a[mid] < a[hi]:
            hi = mid
        else:
            hi -= 1
    if x <= a[-1]:
        hi = len(a) - 1
    else:
        lo, hi = 0, lo
    while lo < hi:
        mid = (lo + hi) // 2
        if a[mid] < x:
            lo = mid + 1
        else:
            hi = mid
    return a[lo] if a[lo] >= x else None

# C
def first_ge_rotated(a, x):
    best = None
    lo, hi = 0, len(a) - 1
    while lo <= hi:
        mid = (lo + hi) // 2
        if a[mid] >= x and (best is None or a[mid] < best):
            best = a[mid]
        if a[lo] == a[mid] == a[hi]:
            lo, hi = lo + 1, hi - 1
        elif a[lo] <= a[mid]:
            if a[lo] <= x <= a[mid]:
                hi = mid - 1
            else:
                lo = mid + 1
        elif a[mid] <= x <= a[hi]:
            lo = mid + 1
        else:
            hi = mid - 1
    return best

# D
def first_ge_rotated(a, x):
    cut = 0
    for i in range(1, len(a)):
        if a[i] < a[i - 1]:
            cut = i
    part = a[:cut] if cut and a[-1] < x else a[cut:]
    for v in part:
        if v >= x:
            return v
    return None
''',
}


@check('forge-c06')
def _(C):
    parts = re.split(r'(?m)^# ([A-D])\n', C['B'])[1:]
    ok = {}
    data = {tuple(s[k:] + s[:k]) for n in range(1, 7) for s in itertools.combinations_with_replacement(range(0, 8, 2), n)
            for k in range(n)}
    for k, src in zip(parts[::2], parts[1::2]):
        f = ns(src)['first_ge_rotated']
        ok[k] = all(f(list(a), x) == min((v for v in a if v >= x), default=None) for a in data for x in range(-1, 8))
    return one(ok)


# ---- forge-c07: smallest-breaking-input
CODE['forge-c07'] = {
    'A': r'''def greedy(coins, amount):
    used = 0
    for c in sorted(coins, reverse=True):
        used += amount // c
        amount %= c
    return used
''',
}


@check('forge-c07')
def _(C):
    greedy = ns(C['A'])['greedy']
    lim = 200
    first = {}
    for c in range(3, 13):
        for b in range(2, c):
            best = [0]
            for a in range(1, lim):
                best.append(1 + min(best[a - k] for k in (1, b, c) if k <= a))
            bad = [a for a in range(lim) if greedy([1, b, c], a) != best[a]]
            if bad:
                first[b, c] = bad[0]
    a, c, b = min((v, c, b) for (b, c), v in first.items())
    return [len(first), a, b, c, max(first.values())]


# ---- forge-c08: smallest-breaking-input
CODE['forge-c08'] = {
    'A': r'''import re

def encode(s):
    out = []
    i = 0
    while i < len(s):
        j = i
        while j < len(s) and s[j] == s[i] and j - i < 9:
            j += 1
        n = j - i
        if n >= 3 or (s[i].isdigit() and n == 2):
            out.append('%d%s' % (n, s[i]))
        else:
            out.append(s[i] * n)
        i = j
    return ''.join(out)

def decode(t):
    return re.sub(r'(\d)(.)', lambda m: m[2] * int(m[1]), t)
''',
}


@check('forge-c08')
def _(C):
    e = ns(C['A'])
    def bad(n):
        r = []
        for t in itertools.product('1ab', repeat=n):
            s = ''.join(t)
            try:
                ok = e['decode'](e['encode'](s)) == s
            except Exception:
                ok = False
            if not ok:
                r.append(s)
        return r
    n = 1
    while not bad(n):
        n += 1
    assert len(bad(n)) <= 8, bad(n)
    return {'shortest': bad(n), 'len5': len(bad(5))}


# ---- forge-c09: bug-line-and-first-wrong-output
CODE['forge-c09'] = {
    'A': r''' 1| class RingLog:
 2|     def __init__(self, cap):
 3|         self.cap = cap
 4|         self.buf = [None] * cap
 5|         self.head = 0          # next write position
 6|         self.size = 0
 7| 
 8|     def push(self, x):
 9|         self.buf[self.head] = x
10|         self.head = (self.head + 1) % self.cap
11|         if self.size < self.cap:
12|             self.size += 1
13| 
14|     def resize(self, cap):
15|         keep = self.last(self.size)[:cap]
16|         self.cap = cap
17|         self.buf = keep + [None] * (cap - len(keep))
18|         self.size = len(keep)
19|         self.head = self.size % self.cap
20| 
21|     def last(self, k):
22|         k = min(k, self.size)
23|         start = (self.head - k) % self.cap
24|         return [self.buf[(start + i) % self.cap] for i in range(k)]
''',
    'B': r'''r, out = RingLog(4), []
for step in range(1, 26):
    if step % 9 == 0:
        r.resize(3 if step % 2 else 6)
    elif step % 4 == 0:
        out.append(r.last(step % 5 + 1))
    else:
        r.push(step)
''',
    '_FIX': r'''import collections
class RingLog:
    def __init__(self, cap):
        self.d = collections.deque(maxlen=cap)
    def push(self, x):
        self.d.append(x)
    def resize(self, cap):
        self.d = collections.deque(self.d, maxlen=cap)
    def last(self, k):
        return list(self.d)[max(0, len(self.d) - k):]
''',
}


@check('forge-c09')
def _(C):
    code = numbered(C['A'])
    good = ns(C['_FIX'] + C['B'])['out']
    fixed = swap(code, 'self.last(self.size)[:cap]', 'self.last(cap)')
    assert ns(fixed + C['B'])['out'] == good
    out = ns(code + C['B'])['out']
    i = next(i for i, (a, b) in enumerate(zip(out, good)) if a != b)
    assert 'self.last(self.size)' in line(code, 15)
    return [15, i, out[i]]


# ---- forge-c10: memo-call-counts
CODE['forge-c10'] = {
    'A': r'''BOARD = ["..#..",
         "...#.",
         ".#...",
         "...#."]
H, W = len(BOARD), len(BOARD[0])

def plan(r, c, k):
    """Count right/down paths that step on at most k walls."""
    if r >= H or c >= W:
        return 0
    if BOARD[r][c] == '#':
        if k == 0:
            return 0
        k -= 1
    if (r, c) == (H - 1, W - 1):
        return 1
    return plan(r, c + 1, k) + plan(r + 1, c, k)
''',
}


@check('forge-c10')
def _(C):
    res = []
    for deco in ('', '@functools.lru_cache(maxsize=None)\n', '@functools.lru_cache(maxsize=2)\n'):
        code = 'import functools\nN = [0]\n' + swap(C['A'], 'def plan', deco + 'def plan')
        code = swap(code, '    if r >= H', '    N[0] += 1\n    if r >= H')
        e = ns(code)
        e['plan'](0, 0, 2)
        res.append(e['N'][0])
    return res


# ---- forge-c11: cleanup-order
CODE['forge-c11'] = {
    'A': r'''from contextlib import contextmanager

log = []


class Res:
    def __init__(self, name, swallow=(), fail_close=False):
        self.name = name
        self.swallow = swallow
        self.fail_close = fail_close

    def __enter__(self):
        log.append(self.name)
        if self.name == 'q':
            raise LookupError('enter')
        return self

    def __exit__(self, kind, exc, tb):
        log.append(self.name.upper() + (kind.__name__[0] if kind else '-'))
        if self.fail_close:
            raise OSError(self.name)
        return bool(kind) and issubclass(kind, self.swallow or ())


@contextmanager
def span(tag):
    log.append('<' + tag)
    try:
        yield tag
    except ValueError as e:
        log.append('v' + tag)
        raise KeyError(tag) from e
    else:
        log.append('+' + tag)
    finally:
        log.append(tag + '>')


def feed(n):
    try:
        for i in range(n):
            got = yield i
            if got == 'x':
                log.append('x%d' % i)
    except GeneratorExit:
        log.append('g')
        raise
    finally:
        log.append('f')


def work(mode):
    for turn in range(3):
        try:
            with Res('a', KeyError), span('s%d' % turn), Res('b', fail_close=mode == 1):
                src = feed(4)
                next(src)
                src.send('x')
                if turn == mode:
                    raise ValueError(turn)
                if turn == 1:
                    with Res('c', LookupError), Res('q'):
                        log.append('!')
                    continue
                src.close()
                if mode == 2:
                    return turn
        except OSError as e:
            log.append('o' + type(e.__context__).__name__[0])
        else:
            log.append('e')
        finally:
            src = None
            log.append('.')
    else:
        log.append('L')
    return -1


results = []
for mode in range(3):
    results.append(work(mode))
    log.append('|')
print(''.join(log), results)
''',
}


@check('forge-c11')
def _(C):
    log = py(C['A']).rsplit(' [', 1)[0]
    return '%d %s' % (len(log), log.split('|')[1][-24:])


# ---- forge-c12: generator-delegation
CODE['forge-c12'] = {
    'A': r'''def leaf(tag, limit):
    total = 0
    try:
        while total < limit:
            try:
                got = yield (tag, total)
            except KeyError as e:
                total += e.args[0]
                got = 1
            total += got if got is not None else 2
    except ValueError:
        return -total
    finally:
        trace.append(tag + str(total))
    return total


def branch(depth):
    acc = []
    for i in range(3):
        try:
            if depth and i == 1:
                r = yield from branch(depth - 1)
                acc.append(sum(r))
            else:
                acc.append((yield from leaf('xyz'[i] * (depth + 1), 5 + depth)))
        except RuntimeError as e:
            acc.append(100)
            back = yield 'caught ' + str(e)
            acc.append(back or 7)
    return acc


trace = []
g = branch(1)
plan = [None, 3, KeyError(1), None, None, ValueError(), 4, RuntimeError('r1'), 6,
        None, None, None, RuntimeError('r2'), None, KeyError(9), 2, 2, 2, 2]
seen = []
try:
    for p in plan:
        v = g.throw(p) if isinstance(p, Exception) else g.send(p)
        seen.append(v if isinstance(v, str) else v[0][0] * len(v[0]) + str(v[1]))
except StopIteration as stop:
    seen.append(stop.value)
print(*seen)
print(*trace)
''',
}


@check('forge-c12')
def _(C):
    a, b = py(C['A']).split('\n')
    return a[a.rindex('['):] + ' / ' + b


# ---- forge-c13: three-way-merge-simulation
CODE['forge-c13'] = {
    'A': r'''class Commit:
    count = 0

    def __init__(self, tree, parents, note):
        Commit.count += 1
        self.id = Commit.count
        self.tree = dict(tree)
        self.parents = parents
        self.note = note


class Repo:
    def __init__(self, tree):
        root = Commit(tree, [], 'root')
        self.heads = {'main': root}
        self.on = 'main'
        self.conflicts = []

    @property
    def head(self):
        return self.heads[self.on]

    def branch(self, name):
        self.heads[name] = self.head

    def switch(self, name):
        self.on = name

    def commit(self, **changes):
        tree = dict(self.head.tree)
        for k, v in changes.items():
            if v is None:
                tree.pop(k, None)
            else:
                tree[k] = v
        self.heads[self.on] = Commit(tree, [self.head], 'c')

    @staticmethod
    def ancestors(c):
        seen, todo = {}, [c]
        while todo:
            x = todo.pop()
            if x.id not in seen:
                seen[x.id] = x
                todo.extend(x.parents)
        return seen

    def base(self, a, b):
        """Newest common ancestor that is not an ancestor of another one."""
        common = self.ancestors(a).keys() & self.ancestors(b).keys()
        nodes = self.ancestors(a)
        best = set(common)
        for i in common:
            best -= self.ancestors(nodes[i]).keys() - {i}
        return nodes[max(best)]

    def merge(self, name):
        ours, theirs = self.head, self.heads[name]
        base = self.base(ours, theirs)
        if base is theirs:
            return 'up to date'
        if base is ours:
            self.heads[self.on] = theirs
            return 'fast-forward'
        tree = {}
        for k in sorted(ours.tree.keys() | theirs.tree.keys() | base.tree.keys()):
            o, t, b = (x.tree.get(k) for x in (ours, theirs, base))
            if o == t or t == b:
                v = o
            elif o == b:
                v = t
            else:
                self.conflicts.append(k)
                v = max(x for x in (o, t) if x is not None)
            if v is not None:
                tree[k] = v
        self.heads[self.on] = Commit(tree, [ours, theirs], 'm')
        return 'merged'

    def revert(self, steps):
        """Undo the first-parent change of the commit `steps` back."""
        c = self.head
        for _ in range(steps):
            c = c.parents[0]
        old, new = c.parents[0].tree, c.tree
        keys = old.keys() | new.keys()
        self.commit(**{k: old.get(k) for k in keys if old.get(k) != new.get(k)})
''',
    'B': r'''branch x; commit b=2 e=5; switch x; commit a=3 b=4; branch y; commit c=None
switch y; commit d=6 a=2; switch main; merge x; commit a=9
switch x; merge main; merge y; commit f=7
switch y; merge main; commit c=8 b=1
switch main; revert 1; merge y; switch x; merge main; commit e=None
switch main; commit e=4 f=2; merge x; revert 0; merge y; merge x

(Separate steps with ; or a line end. `branch` does not switch. "commit k=v ..." means repo.commit(k=v, ...). All other words call the method of that name.)
''',
}


@check('forge-c13')
def _(C):
    e = ns(C['A'])
    r = e['Repo']({'a': 1, 'b': 1, 'c': 1, 'd': 1})
    log = []
    for s in re.split(r'[;\n]', C['B'].split('\n\n')[0]):
        op, *w = s.split()
        if op == 'commit':
            r.commit(**{x.split('=')[0]: None if x.endswith('None') else int(x.split('=')[1]) for x in w})
        elif op == 'revert':
            r.revert(int(w[0]))
        else:
            log.append(getattr(r, op)(*w))
    assert {'up to date', 'fast-forward', 'merged'} <= set(log) or 'fast-forward' in log, log
    t = r.heads['main'].tree
    return ' '.join('%s=%s' % (k, t[k]) for k in sorted(t)) + ' n=%d' % len(r.conflicts)


# ---- forge-c14: refactor-behavior-change
CODE['forge-c14'] = {
    'A': r'''def normalise(items, default=0, seen=None):
    seen = seen or []
    out = []
    for x in items:
        if x is None:
            x = default
        if isinstance(x, str):
            x = x.strip()
            if not x:
                continue
            try:
                x = int(x)
            except ValueError:
                x = len(x)
        if x not in seen:
            seen.append(x)
            out.append(x)
    return out[::-1] + [len(seen)]
''',
    'B': r'''def normalise(items, default=0, seen=None):
    seen = {} if seen is None else dict.fromkeys(seen)
    fresh = {}
    for x in items:
        x = x or default
        if isinstance(x, str):
            x = x.strip()
            if not x:
                continue
            x = int(x) if x.lstrip('+-').isdigit() else len(x)
        if x not in seen:
            seen[x] = fresh[x] = None
    return list(fresh)[::-1] + [len(seen)]
''',
    'T': r'''1) normalise([3, None, 3, 2])
2) normalise([0, 5, 0], default=5)
3) normalise([' 7 ', 'seven', 7])
4) normalise(['1_000', 4])
5) normalise(['', 2], default=9)
6) normalise(['', 2])
7) normalise([True, 1, 0, False])
8) normalise(['+-5', '-5'])
9) normalise([[1], [1], 2])
10) normalise([4, 4], seen=[4, 4])
11) normalise([1.0, '1', 2], seen=())
12) normalise(['--', '- 3', ' -3'])
13) normalise((x for x in (0.0, 0, 3)), default=0)
14) normalise(['12a', '\t', None], default='  ')
''',
}


@check('forge-c14')
def _(C):
    a, b = ns(C['A']), ns(C['B'])
    out = []
    def go(e, call):
        try:
            return repr(eval(call, e))
        except Exception as x:
            return type(x).__name__
    for l in C['T'].split('\n'):
        if l.strip():
            n, call = l.split(') ', 1)
            if go(a, call) != go(b, call):
                out.append(int(n))
    assert 4 <= len(out) <= 11
    return out


# ---- forge-c15: toy-regex-engine-steps
CODE['forge-c15'] = {
    'A': r'''class Node:
    def __init__(self, kind, a=None, b=None):
        self.kind, self.a, self.b = kind, a, b


def parse(src):
    pos = 0

    def alt():
        nonlocal pos
        left = seq()
        while pos < len(src) and src[pos] == '|':
            pos += 1
            left = Node('alt', left, seq())
        return left

    def seq():
        nonlocal pos
        node = Node('empty')
        while pos < len(src) and src[pos] not in '|)':
            item = unit()
            node = item if node.kind == 'empty' else Node('cat', node, item)
        return node

    def unit():
        nonlocal pos
        if src[pos] == '(':
            pos += 1
            node = alt()
            pos += 1
        else:
            node = Node('chr', src[pos])
            pos += 1
        while pos < len(src) and src[pos] in '*?':
            op = src[pos]
            pos += 1
            if op == '*' and src[pos:pos + 1] == '?':
                pos += 1
                node = Node('lazy', node)
            else:
                node = Node('star' if op == '*' else 'opt', node)
        return node

    return alt()


class Matcher:
    def __init__(self, text):
        self.text = text
        self.steps = 0

    def m(self, node, i, k):
        """Match node at i, then call the continuation k with the new index."""
        self.steps += 1
        kind = node.kind
        if kind == 'empty':
            return k(i)
        if kind == 'chr':
            if i < len(self.text) and node.a in (self.text[i], '.'):
                return k(i + 1)
            return None
        if kind == 'cat':
            return self.m(node.a, i, lambda j: self.m(node.b, j, k))
        if kind == 'alt':
            r = self.m(node.a, i, k)
            return r if r is not None else self.m(node.b, i, k)
        if kind == 'opt':
            r = self.m(node.a, i, k)
            return r if r is not None else k(i)
        return self.star(node, i, k)

    def star(self, node, i, k):
        def more():
            return self.m(node.a, i, lambda j: self.m(node, j, k) if j > i else None)

        def stop():
            return k(i)

        ways = (more, stop) if node.kind == 'star' else (stop, more)
        for w in ways:
            r = w()
            if r is not None:
                return r
        return None


def search(pattern, text):
    tree = parse(pattern)
    mt = Matcher(text)
    for start in range(len(text) + 1):
        end = mt.m(tree, start, lambda j: j)
        if end is not None:
            return (start, end), mt.steps
    return None, mt.steps
''',
}


@check('forge-c15')
def _(C):
    s = ns(C['A'])['search']
    import re as R
    probe = [("(a|ab)*c", "ababaacab"), ("(a*)*b", "aaaa"), ("x(ab?|b)*?b", "xabbab")]
    out = [s(p, t)[1] for p, t in probe]
    for p, t in probe:
        got = R.search(p, t)
        assert (got and got.span()) == s(p, t)[0]
    a, b = s(*probe[2])[0]
    z = ns(swap(C['A'], "(more, stop) if node.kind == 'star' else (stop, more)", "(stop, more)"))['search']
    return out + [b - a, z(*probe[0])[1]]


# ---- forge-c16: python-regular-expressions
CODE['forge-c16'] = {
    'T': r'''api  - 200 "ok"
api-7 - 500 "bad \"id\" 4"
db - 200 "a" "b\\"
db-db- x
cron -- "" end-End
''',
}


@check('forge-c16')
def _(C):
    text = C['T'].rstrip('\n')
    a = len(re.findall(r'^\w+(?=\s+-)', text, re.M))
    b = re.sub(r'(\d)(?=(?:\d{3})+\b)', r'\1.', 'n=1234567 x12345y 9876')
    c = [m.end() - m.start() for m in re.finditer(r'"(?:[^"\\]|\\.)*"', text)]
    d = re.split(r'\s*([,;])\s*', 'k1 , k2;;k3 ,')
    e = re.search(r'(?P<q>[a-z]+)-(?:(?!(?P=q)).)+$', text, re.M | re.I).start()
    return [a, b, sum(c), d.count(''), len(d), e]


# ---- forge-c17: fixed-width-integers
CODE['forge-c17'] = {
    'A': r'''int32_t mix(uint32_t seed, int n) {
    uint32_t h = seed ^ 0x9E3779B9u;
    int32_t acc = 0;
    uint8_t roll = 200;
    for (int i = 0; i < n; i++) {
        uint32_t r = h & 31;
        h = (h << r) | (h >> ((32 - r) & 31));
        h = h * 5u + 0xE6546B64u;
        int32_t s = (int32_t)h >> 3;
        roll += (uint8_t)(s ^ i);
        if (roll & 0x80)
            acc = (int32_t)((uint32_t)acc + (uint32_t)(s & ~0xFF));
        else
            acc ^= (int32_t)roll << 23;
        if ((h & (h - 1)) == 0 || (acc & 7) == 5)
            acc = ~acc;
    }
    return acc - (acc < 0 ? -roll : roll) % 100;
}
''',
    '_JS': r'''function mix(seed, n) {
  let h = (seed ^ 0x9E3779B9) >>> 0, acc = 0, roll = 200;
  for (let i = 0; i < n; i++) {
    const r = h & 31;
    h = ((h << r) | (h >>> ((32 - r) & 31))) >>> 0;
    h = (Math.imul(h, 5) + 0xE6546B64) >>> 0;
    const s = h >> 3;
    roll = (roll + ((s ^ i) & 255)) & 255;
    if (roll & 0x80) acc = (acc + (s & ~0xFF)) | 0;
    else acc ^= roll << 23;
    if ((h & (h - 1)) === 0 || (acc & 7) === 5) acc = ~acc;
  }
  return acc - (acc < 0 ? -roll : roll) % 100;
}
console.log(JSON.stringify([mix(1, 40), mix(0x80000000, 7), mix(0xDEADBEEF, 33)]));
''',
}


@check('forge-c17')
def _(C):
    M = 0xFFFFFFFF
    def sg(x):
        x &= M
        return x - (1 << 32) if x >> 31 else x
    def mix(seed, n):
        h, acc, roll = seed ^ 0x9E3779B9, 0, 200
        for i in range(n):
            r = h & 31
            h = ((h << r) | (h >> ((32 - r) & 31))) & M
            h = (h * 5 + 0xE6546B64) & M
            s = sg(h) >> 3
            roll = (roll + ((s ^ i) & 255)) & 255
            if roll & 128:
                acc = sg(acc + (s & ~0xFF))
            else:
                acc = sg(acc ^ sg(roll << 23))
            if h & (h - 1) == 0 or acc & 7 == 5:
                acc = ~acc
        t = (-roll if acc < 0 else roll)
        v = acc - (abs(t) % 100) * (1 if t > 0 else -1)
        assert -2**31 <= v < 2**31
        return v
    out = [mix(1, 40), mix(0x80000000, 7), mix(0xDEADBEEF, 33)]
    assert out == json.loads(js(C['_JS']))
    return out


# ---- forge-c18: dp-with-tie-breaks
CODE['forge-c18'] = {
    'T': r'''3 -> 5, 4 -> 8, 5 -> 10, 7 -> 15, 8 -> 17, 11 -> 24, 13 -> 29
''',
}


@check('forge-c18')
def _(C):
    val = {int(a): int(b) for a, b in re.findall(r'(\d+) -> (\d+)', C['T'])}
    assert len(val) == 7
    best = {}
    for cnt in itertools.product(range(4), repeat=7):
        used = sum(c * k for c, k in zip(cnt, val))
        if used <= 47 and sum(c > 0 for c in cnt) >= 3:
            left = 47 - used
            p = sum(c * v for c, v in zip(cnt, val.values())) - 2 * (sum(cnt) - 1) - (left + 2 if left else 0)
            best.setdefault(p, []).append([k for c, k in zip(cnt, val) for _ in range(c)])
    p = max(best)
    # second method: depth-first over ascending lists
    found = []
    def dfs(ks, left, piece, gain):
        if len(set(piece)) >= 3 and gain - 2 * (len(piece) - 1) - (left + 2 if left else 0) >= p:
            found.append((gain - 2 * (len(piece) - 1) - (left + 2 if left else 0), piece))
        for i, k in enumerate(ks):
            if k <= left and piece.count(k) < 3:
                dfs(ks[i:], left - k, piece + [k], gain + val[k])
    dfs(sorted(val), 47, [], 0)
    assert {x[0] for x in found} == {p} and sorted(x[1] for x in found) == sorted(best[p])
    assert len(best[p]) > 1
    return [p, len(best[p]), min(best[p])]


# ---- forge-c19: constrained-shortest-path
CODE['forge-c19'] = {
    'A': r'''import heapq

CHARGERS = {'C', 'G', 'K'}
TOLL = {('B', 'E'), ('F', 'J'), ('H', 'T')}
DOORS = {'E': 4, 'H': 5, 'J': 3, 'T': 2}

ROWS = """
S A 3
S B 2
S C 6
A C 2
A D 5
B D 4
B E 3
C D 3
C F 7
D E 2
D G 4
E H 6
F G 2
F J 3
G H 5
G K 3
H T 2
J K 4
J T 6
K H 4
K T 9
"""


class Net:
    def __init__(self):
        self.links = {}

    def add(self, a, b, t):
        self.links.setdefault(a, []).append((b, t))
        self.links.setdefault(b, []).append((a, t))

    def around(self, node):
        return sorted(self.links.get(node, []))


def build():
    net = Net()
    for row in ROWS.split('\n'):
        if row:
            a, b, t = row.split()
            net.add(a, b, int(t))
    return net


def naive(net, src, dst):
    dist = {src: 0}
    heap = [(0, src)]
    done = set()
    while heap:
        d, u = heapq.heappop(heap)
        if u in done:
            continue
        done.add(u)
        if u == dst:
            return d
        for v, t in net.around(u):
            nd = d + t
            if nd < dist.get(v, 10 ** 9):
                dist[v] = nd
                heapq.heappush(heap, (nd, v))
    return None
''',
}


@check('forge-c19')
def _(C):
    e = ns(C['A'])
    net = e['build']()
    toll = {frozenset(x) for x in e['TOLL']}
    # state sweep over time
    layers = {0: {('S', 7, 0)}}
    ans = None
    for now in range(0, 200):
        cur = layers.get(now, set())
        if any(s[0] == 'T' for s in cur):
            ans = now
            break
        for node, ch, used in cur:
            nxt = []
            if node != 'S':
                nxt.append((now + 1, (node, ch, used)))
            if node in e['CHARGERS'] and ch < 10:
                nxt.append((now + 1, (node, min(10, ch + 3), used)))
            for v, t in net.around(node):
                k = frozenset((node, v)) in toll
                at = now + t
                if t <= ch and not (k and used) and at % e['DOORS'].get(v, 1) == 0:
                    nxt.append((at, (v, ch - t, used or int(k))))
            for at, s in nxt:
                layers.setdefault(at, set()).add(s)
    # second method: relaxation on (node, charge, used) with earliest times is not enough for doors
    # unless waiting is allowed, which it is away from S. So use label setting with explicit waits.
    import heapq
    best = {}
    heap = [(0, 'S', 7, 0)]
    other = None
    while heap:
        now, node, ch, used = heapq.heappop(heap)
        if best.get((node, ch, used), 10**9) <= now:
            continue
        best[node, ch, used] = now
        if node == 'T':
            other = now
            break
        if node in e['CHARGERS'] and ch < 10:
            heapq.heappush(heap, (now + 1, node, min(10, ch + 3), used))
        for v, t in net.around(node):
            k = frozenset((node, v)) in toll
            if t > ch or (k and used):
                continue
            at = now + t
            d = e['DOORS'].get(v, 1)
            if at % d:
                if node == 'S':
                    continue
                at += d - at % d
            heapq.heappush(heap, (at, v, ch - t, used or int(k)))
    assert ans == other is not None, (ans, other)
    return [ans, e['naive'](net, 'S', 'T')]


# ---- forge-c20: class-machinery-trace
CODE['forge-c20'] = {
    'A': r'''log = []


class Meta(type):
    def __new__(mcs, name, bases, ns, **kw):
        cls = super().__new__(mcs, name, bases, ns)
        cls.order = [n for n in ns if isinstance(ns[n], Field)]
        log.append(name + ':' + ','.join(cls.order))
        return cls

    def __init__(cls, name, bases, ns, tag=None):
        super().__init__(name, bases, ns)
        if tag:
            cls.tag = tag

    def __call__(cls, *args, **kw):
        log.append('(' + cls.tag)
        obj = super().__call__(*args, **kw)
        log.append(')')
        return obj

    def __getattr__(cls, name):
        return 'meta.' + name


class Field:
    def __init__(self, default, data=True):
        self.default = default

    def __set_name__(self, owner, name):
        self.name = name
        log.append(owner.__qualname__[0].lower() + name)

    def __get__(self, obj, owner):
        if obj is None:
            return self
        log.append('g' + self.name)
        return obj.__dict__.get(self.name, self.default)


class Checked(Field):
    def __set__(self, obj, value):
        log.append('s' + self.name)
        if value is not None:
            obj.__dict__[self.name] = value * 2


class Base(metaclass=Meta, tag='B'):
    x = Field(1)
    y = Checked(2)

    def __init__(self, **kw):
        for k in kw:
            setattr(self, k, kw[k])
        super().__init__()

    def total(self):
        return self.x + self.y

    def __getattr__(self, name):
        log.append('?' + name)
        if name.startswith('no'):
            raise AttributeError(name)
        return 10


class Left(Base, tag='L'):
    y = Field(5)

    def total(self):
        return super().total() * 10


class Right(Base):
    x = Checked(7)
    z = Checked(0)

    def total(self):
        return super().total() + self.w


class Both(Left, Right, tag='X'):
    def total(self):
        return -super().total()


b = Both(x=3, y=4)
r = [b.total(), Right(z=1).total()]
b.__dict__.update(x=50, y=60, z=70)
r += [b.total(), getattr(b, 'none', 'dflt'), Both.nothing, Right.tag]
del Right.x
r.append(b.x + b.z)
print(' '.join(log), r)
''',
}


@check('forge-c20')
def _(C):
    e = ns('import builtins\nprint = lambda *a: None\n' + C['A'])
    assert py(C['A']) == ' '.join(e['log']) + ' ' + str(e['r'])
    return [len(e['log']), e['log'][12:17], *e['r'][:3], e['r'][-1]]


# ---- forge-c21: event-sourcing-replay
CODE['forge-c21'] = {
    'A': r'''class Rejected(Exception):
    pass


class Ledger:
    LIMIT = {'ann': -50, 'cy': -200}

    def __init__(self):
        self.balance = {}
        self.frozen = set()
        self.history = []

    def bal(self, who):
        return self.balance.get(who, 0)

    def move(self, who, amount):
        self.balance[who] = self.bal(who) + amount

    def need(self, who, amount):
        if who in self.frozen:
            raise Rejected('frozen ' + who)
        if self.bal(who) - amount < self.LIMIT.get(who, 0):
            raise Rejected('funds ' + who)

    def fee(self, amount):
        return amount // 100

    def apply(self, ev):
        num, kind, *rest = ev
        if kind == 'in':
            who, amount = rest
            self.move(who, amount)
        elif kind == 'out':
            who, amount = rest
            self.need(who, amount)
            self.move(who, -amount)
        elif kind == 'send':
            a, b, amount = rest
            cost = amount + self.fee(amount)
            self.need(a, cost)
            if b in self.frozen:
                raise Rejected('frozen ' + b)
            self.move(a, -cost)
            self.move(b, amount)
            self.move('fees', self.fee(amount))
        elif kind == 'freeze':
            self.frozen.add(rest[0])
        elif kind == 'thaw':
            self.frozen.discard(rest[0])
        elif kind == 'split':
            a, others, amount = rest
            self.need(a, amount)
            share, extra = divmod(amount, len(others))
            self.move(a, -amount)
            for i, o in enumerate(others):
                self.move(o, share + (i < extra))
        elif kind == 'void':
            self.undo(rest[0])
        self.history.append(ev)

    def undo(self, num):
        for ev in self.history:
            if ev[0] == num and ev[1] == 'in':
                self.move(ev[2], -ev[3])


EVENTS = [
    (1, 'in', 'ann', 900), (2, 'in', 'bob', 250), (3, 'send', 'ann', 'cy', 330),
    (4, 'freeze', 'bob'), (5, 'send', 'cy', 'bob', 101), (6, 'split', 'cy', ('ann', 'bob', 'eve'), 500),
    (7, 'thaw', 'bob'), (8, 'send', 'bob', 'ann', 405), (9, 'void', 3),
    (10, 'out', 'ann', 610), (11, 'void', 4), (12, 'send', 'ann', 'bob', 45),
    (13, 'in', 'cy', 75), (14, 'void', 9), (15, 'send', 'cy', 'ann', 150),
    (16, 'void', 3), (17, 'split', 'bob', ('cy', 'ann'), 77), (18, 'void', 40),
    (19, 'send', 'ann', 'cy', 199), (20, 'out', 'cy', 260), (21, 'void', 2),
    (22, 'send', 'bob', 'cy', 1), (23, 'out', 'cy', 31),
]
''',
}


@check('forge-c21')
def _(C):
    code = swap(C['A'], 'return amount // 100', 'return -(-amount // 100)')
    e = ns(code)
    evs = e['EVENTS']
    dead = set()
    kinds = {}
    for ev in evs:
        if ev[1] == 'void':
            t = ev[2]
            if t in kinds and kinds[t] != 'void' and t not in dead:
                dead.add(t)
        kinds[ev[0]] = ev[1]
    l = e['Ledger']()
    drop = 0
    for ev in evs:
        if ev[0] in dead or ev[1] == 'void':
            continue
        try:
            l.apply(ev)
        except e['Rejected']:
            drop += 1
    assert drop >= 2
    return [l.bal(w) for w in ('ann', 'bob', 'cy', 'fees')] + [drop]


# ---- forge-c22: lock-manager-deadlocks
CODE['forge-c22'] = {
    'A': r'''class Tx:
    def __init__(self, name, steps):
        self.name = name
        self.steps = steps.split()
        self.reset(0)
        self.aborts = 0

    def reset(self, sleep):
        self.pc = 0
        self.sleep = sleep
        self.blocked = None


class Locks:
    def __init__(self):
        self.held = {}      # item -> {tx: mode}
        self.queue = {}     # item -> [(tx, mode)]

    def compatible(self, item, tx, mode):
        others = [m for t, m in self.held.get(item, {}).items() if t != tx]
        return not others or (mode == 'S' and 'X' not in others)

    def ask(self, item, tx, mode):
        mine = self.held.setdefault(item, {}).get(tx)
        if mine == 'X' or mine == mode:
            return True
        line = self.queue.setdefault(item, [])
        upgrade = mine == 'S' and mode == 'X'
        if self.compatible(item, tx, mode) and (upgrade or not line):
            self.held[item][tx] = mode
            return True
        if upgrade:
            line.insert(0, (tx, mode))
        else:
            line.append((tx, mode))
        return False

    def release(self, tx):
        for item in self.held:
            self.held[item].pop(tx, None)
        for item, line in self.queue.items():
            line[:] = [r for r in line if r[0] != tx]
        granted = []
        for item, line in sorted(self.queue.items()):
            while line and self.compatible(item, *line[0]):
                t, mode = line.pop(0)
                self.held[item][t] = mode
                granted.append(t)
        return granted

    def waits(self):
        graph = {}
        for item, line in self.queue.items():
            for i, (t, mode) in enumerate(line):
                ahead = {u for u, m in line[:i] if 'X' in (m, mode)}
                hold = {u for u, m in self.held[item].items() if u != t and 'X' in (m, mode)}
                graph.setdefault(t, set()).update(ahead | hold)
        return graph


def cycle(graph, start):
    stack = [(start, [start])]
    while stack:
        node, path = stack.pop()
        for n in sorted(graph.get(node, ())):
            if n == start:
                return path
            if n not in path:
                stack.append((n, path + [n]))
    return None


def simulate(txs, limit=200):
    locks, log, done, turn = Locks(), [], [], 0
    by = {t.name: t for t in txs}
    while len(done) < len(txs) and turn < limit:
        t = txs[turn % len(txs)]
        turn += 1
        if t.name in done or t.blocked:
            continue
        if t.sleep:
            t.sleep -= 1
            continue
        if t.pc == len(t.steps):
            done.append(t.name)
            woken = locks.release(t.name)
        else:
            mode, item = t.steps[t.pc]
            if locks.ask(item, t.name, mode):
                t.pc += 1
                continue
            t.blocked = item
            path = cycle(locks.waits(), t.name)
            if not path:
                continue
            v = min((by[p] for p in path), key=lambda x: (x.aborts, x.pc, x.name))
            v.aborts += 1
            v.reset(v.aborts)
            log.append(v.name + str(len(path)))
            woken = locks.release(v.name)
        for name in woken:
            by[name].blocked = None
            by[name].pc += 1
    return log, done, turn


txs = [Tx('P', 'Sa Xb Sc Xa'), Tx('Q', 'Sb Xc Xb'), Tx('R', 'Sc Sa Xd Xc'), Tx('T', 'Xd Sb Xa')]
log, done, turn = simulate(txs)
print(' '.join(log), ''.join(done), turn)
''',
}


@check('forge-c22')
def _(C):
    return py(C['A'])


# ---- forge-c23: program-from-prose-spec
CODE['forge-c23'] = {
    'A': r'''Every tick runs these steps in this order:
1. Requests with press tick equal to the current tick start waiting on their floor.
2. If the cabin is at a floor where someone aboard wants to get off, or where someone is waiting whose travel direction matches the cabin direction (any direction matches when the cabin is idle), it is a stop tick: everybody for this floor leaves now, then matching people board in the order of the request list while fewer than 3 are aboard. If the cabin was idle, the first person who boards sets the cabin direction, and later people in the same tick must match that direction. The cabin does not move in a stop tick.
3. If it was not a stop tick, the cabin picks its direction again: it keeps its direction if there is any target strictly ahead in that direction (a target is the destination of someone aboard or the floor of anyone waiting); else, if there is a target strictly behind, it reverses and stays put this tick; else, if somebody is waiting on the current floor, it takes the travel direction of the first such person in list order and stays put this tick (step 2 of the next tick will then board them); else it becomes idle. An idle cabin takes the direction of the nearest target, the lower floor on a tie, or stays idle if there is no target. If it has a target strictly ahead in the chosen direction, it moves one floor that way in this tick.
Nobody can board a full cabin, such people keep waiting. A floor where people wait who match the direction but cannot board because the cabin is full, with nobody leaving there, does not cause a stop tick.
''',
    'R': r'''(0, 3, 7), (0, 5, 1), (1, 4, 9), (2, 6, 8), (2, 5, 6), (9, 8, 0), (9, 2, 5), (14, 7, 3), (15, 0, 4), (15, 9, 2)
''',
}


@check('forge-c23')
def _(C):
    reqs = [tuple(map(int, x)) for x in re.findall(r'\((\d+), (\d+), (\d+)\)', C['R'])]
    assert len(reqs) == 10
    sgn = lambda a, b: 1 if b > a else -1
    # version 1
    def one_way():
        at, d, moved, tick = 0, 0, 0, 0
        wait, aboard, left = [], [], {}
        while len(left) < len(reqs):
            wait += [i for i, r in enumerate(reqs) if r[0] == tick]
            wait.sort()
            off = [i for i in aboard if reqs[i][2] == at]
            here = [i for i in wait if reqs[i][1] == at and d in (0, sgn(at, reqs[i][2]))]
            stop = bool(off) or (bool(here) and len(aboard) < 3)
            if stop:
                for i in off:
                    left[i] = tick
                    aboard.remove(i)
                for i in here:
                    if len(aboard) < 3 and d in (0, sgn(at, reqs[i][2])):
                        d = d or sgn(at, reqs[i][2])
                        aboard.append(i)
                        wait.remove(i)
            else:
                t = [reqs[i][2] for i in aboard] + [reqs[i][1] for i in wait]
                go = True
                if d == 0:
                    far = [f for f in t if f != at]
                    if far:
                        d = sgn(at, min(far, key=lambda f: (abs(f - at), f)))
                elif not any((f - at) * d > 0 for f in t):
                    if any((f - at) * d < 0 for f in t):
                        d = -d
                        go = False
                    else:
                        same = [i for i in wait if reqs[i][1] == at]
                        d = sgn(at, reqs[same[0]][2]) if same else 0
                        go = False
                if go and any((f - at) * d > 0 for f in t):
                    at += d
                    moved += 1
            tick += 1
            assert tick < 500
        return [left[i] for i in range(len(reqs))] + [moved]
    # version 2, state per person
    def two_way():
        st = ['no'] * len(reqs)
        out = [None] * len(reqs)
        pos = way = dist = 0
        for tick in range(500):
            for i, r in enumerate(reqs):
                if r[0] == tick:
                    st[i] = 'w'
            full = st.count('in') == 3
            leave = [i for i, s in enumerate(st) if s == 'in' and reqs[i][2] == pos]
            def fits(i):
                up = reqs[i][2] > reqs[i][1]
                return st[i] == 'w' and reqs[i][1] == pos and (way == 0 or up == (way > 0))
            if leave or (not full and any(map(fits, range(len(reqs))))):
                for i in leave:
                    st[i], out[i] = 'out', tick
                for i in range(len(reqs)):
                    if st.count('in') < 3 and fits(i):
                        st[i] = 'in'
                        if way == 0:
                            way = 1 if reqs[i][2] > pos else -1
                if None not in out:
                    return out + [dist]
                continue
            goals = {reqs[i][2] if s == 'in' else reqs[i][1] for i, s in enumerate(st) if s in ('in', 'w')}
            up, down = [g for g in goals if g > pos], [g for g in goals if g < pos]
            if way == 0 and (up or down):
                du = min(up) - pos if up else 99
                dd = pos - max(down) if down else 99
                way = -1 if dd <= du else 1
            elif way and not (up if way > 0 else down):
                if up or down:
                    way = -way
                    continue
                else:
                    w = [i for i, s in enumerate(st) if s == 'w']
                    way = (1 if reqs[w[0]][2] > pos else -1) if w else 0
                    continue
            if way > 0 and up or way < 0 and down:
                pos += way
                dist += 1
    a, b = one_way(), two_way()
    assert a == b, (a, b)
    return a


# ---- forge-c24: mutation-testing
CODE['forge-c24'] = {
    'A': r'''def near_pal(s):
    """True if s, ignoring case and non-alphanumerics, is a palindrome
    after deleting at most one character."""
    s = ''.join(ch for ch in s if ch.isalnum())
    def check(s, skips):
        if skips > 1:
            return False
        lo, hi = 0, len(s) - 1
        while lo < hi:
            if s[lo].lower() != s[hi].lower():
                return (check(s[lo + 1:hi + 1], skips + 1)
                        or check(s[lo:hi], skips + 1))
            lo += 1
            hi -= 1
        return True
    return check(s, 0)

assert near_pal('') is True                 # T1
assert near_pal('A man, a plan') is False   # T2
assert near_pal('Abcab') is False           # T3
assert near_pal('race a car') is True       # T4
assert near_pal('deeeed') is True           # T5
assert near_pal('1a2') is False             # T6
assert near_pal('Xabba') is True            # T7
''',
}


@check('forge-c24')
def _(C):
    src, tests = C['A'].split('\n\nassert', 1)
    tests = ['assert' + tests.split('\n')[0]] + tests.strip().split('\n')[1:]
    assert len(tests) == 7
    edits = [
        lambda s: swap(s, 'lo < hi', 'lo <= hi'),
        lambda s: swap(s, 'ch.isalnum()', 'ch.isalpha()'),
        lambda s: swap(s, 'lo += 1', 'lo += 2'),
        lambda s: swap(s, 's[lo].lower() != s[hi].lower()', 's[lo] != s[hi]'),
        lambda s: swap(s, 'skips > 1', 'skips >= 1'),
        lambda s: swap(s, 'hi -= 1', 'hi -= 0'),
        lambda s: swap(s, 's[lo + 1:hi + 1]', 's[lo + 1:hi]'),
        lambda s: swap(s, 'return True\n', 'return skips < 2\n'),
    ]
    def killed(code, t):
        # a loop that never ends shows up as too many steps
        env = ns(code)
        steps = [0]
        def tr(frame, event, arg):
            steps[0] += 1
            if steps[0] > 20000:
                raise TimeoutError
            return tr
        sys.settrace(tr)
        try:
            exec(t, env)
            return False
        except Exception:
            return True
        finally:
            sys.settrace(None)
    assert not any(killed(src, t) for t in tests)
    m = {i + 1: [killed(f(src), t) for t in tests] for i, f in enumerate(edits)}
    surv = [i for i in m if not any(m[i])]
    few = [i for i in m if not (m[i][0] or m[i][2] or m[i][4])]
    assert surv and len(few) > len(surv)
    return [surv, len(few)]


# ---- forge-c25: smallest-test-subset
CODE['forge-c25'] = {
    'A': r'''R  = lambda day, start: (day + start - 1) // 7 + 1
W1 = lambda day, start: (day + start) // 7 + 1
W2 = lambda day, start: (day - 1) // 7 + 1
W3 = lambda day, start: -(-(day + start - 1) // 7)
W4 = lambda day, start: (day + start - 1) // 7 + (1 if day > 1 else 0)
W5 = lambda day, start: min((day + start - 1) // 7 + 1, 5)
W6 = lambda day, start: (day + (start or 7) - 1) // 7 + 1 - (start == 0 and day > 1)
W7 = lambda day, start: (day + start % 6 - 1) // 7 + 1
''',
}


@check('forge-c25')
def _(C):
    e = ns(C['A'])
    pts = {(d, s): sum(1 << i for i in range(7) if e['W%d' % (i + 1)](d, s) != e['R'](d, s))
           for d in range(1, 32) for s in range(7)}
    masks = list(pts.values())
    for size in range(1, 8):
        # count sets of this size by dynamic programming over (chosen, covered)
        ways = {(0, 0): 1}
        for m in masks:
            for (k, cov), w in list(ways.items()):
                if k < size:
                    ways[k + 1, cov | m] = ways.get((k + 1, cov | m), 0) + w
        n = ways.get((size, 127), 0)
        if n:
            break
    if size <= 3:
        assert n == sum(1 for c in itertools.combinations(masks, size) if not 127 & ~__import__('functools').reduce(lambda a, b: a | b, c))
    return [size, n, max(bin(m).count('1') for m in masks)]


# ---- forge-c26: aliasing-and-copies
CODE['forge-c26'] = {
    'A': r'''import copy

class Grid:
    made = 0
    shared = {'n': []}

    def __init__(self, rows, tags=[]):
        Grid.made += 1
        self.rows = rows
        self.tags = tags
        self.tags.append(Grid.made)

    def __copy__(self):
        g = Grid.__new__(type(self))
        g.__dict__.update(self.__dict__)
        g.rows = self.rows[:]
        return g

    def __iadd__(self, n):
        self.rows[0] += [n]
        self.rows[-1] = self.rows[-1] + [n]
        self.shared['n'].append(n)
        return self

row = [0]
a = Grid([row] * 3)
b = copy.copy(a)
c = copy.deepcopy(a)
d = Grid(b.rows)
a += 1
b += 2
c += 3
c.shared = {'n': [9]}
c += 4
d.rows, d.tags = d.rows[1:], d.tags + [5]
d += 6
c.tags += [7]
t = (a.rows[1], [8])
try:
    t[0].append(5)
    t[1] += [6]
except TypeError:
    t[1].insert(0, len(row))
print([len(r) for g in (a, b, c, d) for r in g.rows], a.tags, c.tags, d.tags,
      Grid.shared['n'], c.shared['n'], t[1], a.rows[0] is d.rows[0])
''',
}


@check('forge-c26')
def _(C):
    e = ns('print = lambda *a: None\n' + C['A'])
    r = [sum(len(r) for g in 'abcd' for r in e[g].rows), e['a'].tags, e['d'].tags, e['c'].shared['n'], e['t'][1]]
    assert all(str(x) in py(C['A']) for x in r[1:])
    return r


# ---- forge-c27: coroutine-scheduler
CODE['forge-c27'] = {
    'A': r'''from collections import deque


class Chan:
    def __init__(self, cap=0):
        self.cap = cap
        self.buf = deque()
        self.senders = deque()
        self.receivers = deque()
        self.closed = False


class Runtime:
    def __init__(self):
        self.ready = deque()
        self.log = []
        self.steps = 0

    def spawn(self, gen):
        self.ready.append((gen, None))

    def try_recv(self, ch):
        """(True, value) if a receive can finish at once."""
        if ch.buf:
            v = ch.buf.popleft()
            if ch.senders:
                task, w = ch.senders.popleft()
                ch.buf.append(w)
                self.ready.append((task, True))
            return True, v
        if ch.senders:
            task, w = ch.senders.popleft()
            self.ready.append((task, True))
            return True, w
        if ch.closed:
            return True, None
        return False, None

    def try_send(self, ch, v):
        while ch.receivers:
            task, tag, live = ch.receivers.popleft()
            if live[0]:
                live[0] = False
                self.ready.append((task, v if tag is None else (tag, v)))
                return True
        if len(ch.buf) < ch.cap:
            ch.buf.append(v)
            return True
        return False

    def close(self, ch):
        ch.closed = True
        while ch.receivers:
            task, tag, live = ch.receivers.popleft()
            if live[0]:
                live[0] = False
                self.ready.append((task, None if tag is None else (tag, None)))

    def run(self):
        while self.ready:
            task, value = self.ready.popleft()
            self.steps += 1
            try:
                op, *args = task.send(value)
            except StopIteration:
                continue
            if op == 'send':
                if self.try_send(*args):
                    self.ready.append((task, True))
                else:
                    args[0].senders.append((task, args[1]))
            elif op == 'recv':
                ok, v = self.try_recv(args[0])
                if ok:
                    self.ready.append((task, v))
                else:
                    args[0].receivers.append((task, None, [True]))
            elif op == 'select':
                for i, ch in enumerate(args):
                    ok, v = self.try_recv(ch)
                    if ok:
                        self.ready.append((task, (i, v)))
                        break
                else:
                    live = [True]
                    for i, ch in enumerate(args):
                        ch.receivers.append((task, i, live))
            else:
                self.ready.append((task, None))


rt = Runtime()
jobs, results, quit_ = Chan(2), Chan(1), Chan()


def producer(n):
    for i in range(1, n + 1):
        yield 'send', jobs, i
        rt.log.append('p%d' % i)
    rt.close(jobs)


def worker(name, work):
    while True:
        j = yield 'recv', jobs
        if j is None:
            break
        for _ in range(work * (j % 3)):
            yield ('pause',)
        yield 'send', results, name + str(j)
    yield 'send', quit_, name


def collector(workers):
    while workers:
        which, v = yield 'select', results, quit_
        rt.log.append(v if which == 0 else 'q' + v)
        workers -= which


rt.spawn(collector(2))
rt.spawn(worker('A', 1))
rt.spawn(worker('B', 3))
rt.spawn(producer(6))
rt.run()
print(' '.join(rt.log), rt.steps, len(results.buf))
''',
}


@check('forge-c27')
def _(C):
    a = C['A']
    b = swap(a, "Chan(2), Chan(1)", "Chan(0), Chan(1)")
    w = "rt.spawn(worker('A', 1))\nrt.spawn(worker('B', 3))\n"
    b = swap(b, w, "rt.spawn(worker('B', 3))\nrt.spawn(worker('A', 1))\n")
    assert py(a) != py(b)
    return py(b)


# ---- forge-c28: macro-expander
CODE['forge-c28'] = {
    'A': r'''import re


class Expander:
    NAME = re.compile(r'[A-Za-z_]\w*')

    def __init__(self):
        self.macros = {}
        self.stack = []

    def define(self, body):
        m = re.match(r'(\w+)(?:\(([^)]*)\))?\s*(.*)', body)
        name, params, text = m.groups()
        plist = None if params is None else [p.strip() for p in params.split(',')]
        self.macros[name] = (plist, text)

    def split_args(self, s, i):
        """s[i] is '('. Returns (args, index after the matching ')')."""
        depth, cur, args = 0, '', []
        while True:
            c = s[i]
            if c == '(':
                depth += 1
                if depth > 1:
                    cur += c
            elif c == ')':
                depth -= 1
                if depth == 0:
                    args.append(cur.strip())
                    return args, i + 1
                cur += c
            elif c == ',' and depth == 1:
                args.append(cur.strip())
                cur = ''
            else:
                cur += c
            i += 1

    def subst(self, params, args, text):
        table = dict(zip(params, args))

        def one(m):
            op, name = m.group(1), m.group(2)
            if name not in table:
                return m.group(0)
            if op == '#':
                return "'" + table[name] + "'"
            return self.expand(table[name])

        text = re.sub(r'(#?)([A-Za-z_]\w*)', one, text)
        return re.sub(r'\s*##\s*', '', text)

    def expand(self, s, busy=()):
        out, i = '', 0
        while i < len(s):
            if s[i] == "'":
                j = s.index("'", i + 1) + 1
                out += s[i:j]
                i = j
                continue
            m = self.NAME.match(s, i)
            if not m:
                out += s[i]
                i += 1
                continue
            name, i = m.group(0), m.end()
            if name not in self.macros or name in busy:
                out += name
                continue
            params, text = self.macros[name]
            if params is None:
                out += self.expand(text, busy + (name,))
                continue
            if i >= len(s) or s[i] != '(':
                out += name
                continue
            args, i = self.split_args(s, i)
            out += self.expand(self.subst(params, args, text), busy + (name,))
        return out

    def run(self, text):
        out = []
        for line in text.split('\n'):
            word, _, rest = line.partition(' ')
            if word == '@if':
                self.stack.append(self.expand(rest).strip() not in ('', '0'))
            elif word == '@else':
                self.stack[-1] = not self.stack[-1]
            elif word == '@end':
                self.stack.pop()
            elif not all(self.stack):
                continue
            elif word == '@def':
                self.define(rest)
            elif word == '@undef':
                del self.macros[rest]
            else:
                out.append(self.expand(line))
        return '\n'.join(out)
''',
    'T': r'''@def N 2
@def TWICE(f, x) f(f(x)) #x
@def INC(v) (v+N)
@def CAT(a, b) a ## b N ## b
@def N3 [N, CAT(N, 3)]
@def SELF(k) k*SELF(k-1) !
@if CAT(N, )
TWICE(INC, N) TWICE(INC, INC(q))
@def N 5
@else
CAT(TW, ICE)(INC, 1)
@end
CAT(N, 3) SELF(SELF(N)) INC (N) 'N' N3
''',
}


@check('forge-c28')
def _(C):
    r = ns(C['A'])['Expander']().run(C['T'].rstrip('\n'))
    return '%d | %s' % (len(r), r[-22:])


# ---- forge-c29: editor-undo-redo
CODE['forge-c29'] = {
    'A': r'''class Ed:
    """Commands (one char, some take a count or a quoted text in front):
    r/l  move right/left n       w  jump to the start of the next word, n times
    d    delete n chars right    b  delete n chars left
    i    insert the quoted text  y  copy n chars right
    p    paste n times           u  undo n groups      R  redo n groups
    {  } open/close a group (nested groups count as part of the outer one)
    """

    def __init__(self, text):
        self.text = text
        self.cur = 0
        self.clip = ''
        self.undo_log = []
        self.redo_log = []
        self.depth = 0
        self.group = []

    def edit(self, pos, cut, add):
        old = self.text[pos:pos + cut]
        if not old and not add:
            return
        self.text = self.text[:pos] + add + self.text[pos + cut:]
        self.group.append((pos, old, add, self.cur))
        self.cur = pos + len(add)
        self.redo_log = []
        if self.depth == 0:
            self.flush()

    def flush(self):
        if not self.group:
            return
        last = self.undo_log[-1] if self.undo_log else None
        if last and len(last) == 1 and len(self.group) == 1:
            p, old, add, cur = last[0]
            q, old2, add2, _ = self.group[0]
            if add and add2 and not old and not old2 and q == p + len(add) and add2[0] != ' ':
                self.undo_log[-1] = [(p, '', add + add2, cur)]
                self.group = []
                return
        self.undo_log.append(self.group)
        self.group = []

    def undo(self):
        if self.undo_log and not self.depth:
            g = self.undo_log.pop()
            for pos, old, add, cur in reversed(g):
                self.text = self.text[:pos] + old + self.text[pos + len(add):]
                self.cur = cur
            self.redo_log.append(g)

    def redo(self):
        if self.redo_log and not self.depth:
            g = self.redo_log.pop()
            for pos, old, add, _ in g:
                self.text = self.text[:pos] + add + self.text[pos + len(old):]
                self.cur = pos + len(add)
            self.undo_log.append(g)

    def word(self):
        i = self.text.find(' ', self.cur)
        self.cur = len(self.text) if i < 0 else i + 1

    def play(self, macro):
        n, i = '', 0
        while i < len(macro):
            c = macro[i]
            i += 1
            if c == '"':
                j = macro.index('"', i)
                quoted, i = macro[i:j], j + 1
                continue
            if c.isdigit():
                n += c
                continue
            k = int(n or 1)
            n = ''
            if c == 'r':
                self.cur = min(len(self.text), self.cur + k)
            elif c == 'l':
                self.cur = max(0, self.cur - k)
            elif c == 'w':
                for _ in range(k):
                    self.word()
            elif c == 'd':
                self.clip = self.text[self.cur:self.cur + k]
                self.edit(self.cur, k, '')
            elif c == 'b':
                k = min(k, self.cur)
                self.edit(self.cur - k, k, '')
            elif c == 'i':
                self.edit(self.cur, 0, quoted)
            elif c == 'y':
                self.clip = self.text[self.cur:self.cur + k]
            elif c == 'p':
                for _ in range(k):
                    self.edit(self.cur, 0, self.clip)
            elif c == 'u':
                for _ in range(k):
                    self.undo()
            elif c == 'R':
                for _ in range(k):
                    self.redo()
            elif c == '{':
                self.depth += 1
            elif c == '}':
                self.depth -= 1
                if self.depth == 0:
                    self.flush()
        return self.text, self.cur, self.clip
''',
    'M': r'''w3y"x"i2p{2l4d"--"i{w2b}u}ul"q"i" z"i"k"i2u3R4lp2u5rRw3b{pp}3u2R
''',
}


@check('forge-c29')
def _(C):
    t, c, clip = ns(C['A'])['Ed']("alpha beta gamma").play(C['M'].strip())
    return t[:c] + '^' + t[c:] + ' | ' + clip


# ---- forge-c30: apply-the-diff
CODE['forge-c30'] = {
    'A': r'''import collections

def windows(xs, n):
    buf = collections.deque(maxlen=n)
    for x in xs:
        buf.append(x)
        if len(buf) == n:
            yield tuple(buf)

def score(w):
    lo, hi = min(w), max(w)
    return hi - lo

def tally(xs, n):
    best = {}
    for i, w in enumerate(windows(xs, n)):
        s = score(w)
        if s not in best:
            best[s] = i
    return sorted(best.items())

DATA = [7, 3, 8, 8, 1, 9, 4, 4, 6, 2, 7, 5]
for n in (2, 3):
    print(n, tally(DATA, n))
''',
    'D': r'''--- a/tally.py
+++ b/tally.py
@@ -4,17 +4,19 @@
     buf = collections.deque(maxlen=n)
     for x in xs:
         buf.append(x)
-        if len(buf) == n:
+        if len(buf) >= n - 1:
             yield tuple(buf)
+            if x % 4 == 0:
+                buf.popleft()
 
 def score(w):
     lo, hi = min(w), max(w)
-    return hi - lo
+    return (hi - lo) * w.index(lo) - w.count(hi)
 
 def tally(xs, n):
     best = {}
     for i, w in enumerate(windows(xs, n)):
         s = score(w)
-        if s not in best:
-            best[s] = i
+        if s >= max(best, default=0) or not i % 5:
+            best[s] = best.get(s, -1) + i
     return sorted(best.items())
@@ -22,3 +24,3 @@
 DATA = [7, 3, 8, 8, 1, 9, 4, 4, 6, 2, 7, 5]
-for n in (2, 3):
-    print(n, tally(DATA, n))
+for n in (4,):
+    print(n, *tally(DATA, n))
''',
}


@check('forge-c30')
def _(C):
    src = C['A'].rstrip('\n').split('\n')
    out, pos = [], 0
    for h in re.split(r'(?m)^@@ ', C['D'])[1:]:
        head, *body = h.rstrip('\n').split('\n')
        a, al, b, bl = map(int, re.match(r'-(\d+),(\d+) \+(\d+),(\d+) @@', head).groups())
        out += src[pos:a - 1]
        pos = a - 1
        assert len(out) == b - 1, ('new start', len(out) + 1)
        n0 = len(out)
        for l in body:
            if l[:1] in (' ', '-', ''):
                assert src[pos] == l[1:], (src[pos], l)
                pos += 1
            if l[:1] in (' ', '+', ''):
                out.append(l[1:])
        assert (pos - a + 1, len(out) - n0) == (al, bl), (pos - a + 1, len(out) - n0)
    out += src[pos:]
    r = py('\n'.join(out))
    assert '\n' not in r
    return r


# ---- forge-c31: heap-internals
CODE['forge-c31'] = {
    'A': r'''- Children of slot i are slots d*i+1 ... d*i+d, as far as they exist. Smallest key on top.
- "+k": append k at the end, then sift up: while the parent is strictly greater, swap with it.
- "-": pop. Move the last element to slot 0 (the array gets shorter by one), then sift down: swap with the smallest child while that child is strictly smaller than the element. Among equal children the leftmost counts as the smallest. Moving the last element is not a swap. If only one element is there, the heap just becomes empty.
- "~i:k": the element in slot i gets the new key k and is sifted up or down as needed, by the same rules.
- "/d": change the arity to d and rebuild: sift down slots from the last one that has a child back to slot 0. Keys keep their slots before the rebuild.
''',
    'O': r'''+9 +4 +7 +4 +1 +8 +3 +6 +2 - +5 ~2:0 /2 +1 - ~1:9 +3 +0 - - /4 ~0:6 +2 -
''',
}


@check('forge-c31')
def _(C):
    a, d, sw = [], 3, 0
    def up(i):
        nonlocal sw
        while i and a[(i - 1) // d] > a[i]:
            p = (i - 1) // d
            a[i], a[p] = a[p], a[i]
            sw += 1
            i = p
        return i
    def down(i):
        nonlocal sw
        while True:
            ch = range(d * i + 1, min(d * i + d + 1, len(a)))
            if not ch:
                return
            m = min(ch, key=lambda j: (a[j], j))
            if a[m] >= a[i]:
                return
            a[i], a[m] = a[m], a[i]
            sw += 1
            i = m
    bag = []
    for op in C['O'].split():
        if op[0] == '+':
            a.append(int(op[1:]))
            bag.append(int(op[1:]))
            up(len(a) - 1)
        elif op == '-':
            bag.remove(min(bag))
            x = a.pop()
            if a:
                a[0] = x
                down(0)
        elif op[0] == '~':
            i, k = map(int, op[1:].split(':'))
            bag.remove(a[i])
            bag.append(k)
            a[i] = k
            if up(i) == i:
                down(i)
        else:
            d = int(op[1:])
            for i in range(len(a) - 1, -1, -1):
                down(i)
        assert sorted(a) == sorted(bag)
        assert all(a[(i - 1) // d] <= a[i] for i in range(1, len(a)))
    return [a, sw]


# ---- forge-c32: type-inference
CODE['forge-c32'] = {
    'A': r'''class TVar:
    count = 0

    def __init__(self):
        TVar.count += 1
        self.ref = None


def prune(t):
    while isinstance(t, TVar) and t.ref is not None:
        t = t.ref
    return t


def occurs(v, t):
    t = prune(t)
    if t is v:
        return True
    return isinstance(t, tuple) and any(occurs(v, x) for x in t[1:])


def unify(a, b):
    a, b = prune(a), prune(b)
    if a is b:
        return
    if isinstance(a, TVar):
        if occurs(a, b):
            raise TypeError('infinite')
        a.ref = b
    elif isinstance(b, TVar):
        unify(b, a)
    elif a[0] != b[0] or len(a) != len(b):
        raise TypeError('mismatch')
    else:
        for x, y in zip(a[1:], b[1:]):
            unify(x, y)


def free(t):
    t = prune(t)
    if isinstance(t, TVar):
        return {t}
    return set().union(*map(free, t[1:]))


def fresh(scheme):
    bound, t = scheme
    new = {v: TVar() for v in bound}

    def go(t):
        t = prune(t)
        if isinstance(t, TVar):
            return new.get(t, t)
        return (t[0], *map(go, t[1:]))
    return go(t)


INT = ('int',)


def arrow(*ts):
    return ts[0] if len(ts) == 1 else ('->', ts[0], arrow(*ts[1:]))


def check(term, env):
    if isinstance(term, int):
        return INT
    if isinstance(term, str):
        return fresh(env[term])
    if term[0] == 'fn':
        v = TVar()
        return arrow(v, check(term[2], {**env, term[1]: (set(), v)}))
    if term[0] == 'app':
        f, a, r = check(term[1], env), check(term[2], env), TVar()
        unify(f, arrow(a, r))
        return r
    t = check(term[2], env)
    held = set().union(*(free(s[1]) - s[0] for s in env.values()))
    return check(term[3], {**env, term[1]: (free(t) - held, t)})


def show(t, names, left=False):
    t = prune(t)
    if isinstance(t, TVar):
        return names.setdefault(t, 'abcdefgh'[len(names) % 8])
    if t[0] == '->':
        s = show(t[1], names, True) + '->' + show(t[2], names)
        return '(' + s + ')' if left else s
    return t[0] if len(t) == 1 else t[0] + '<' + ','.join(show(x, names) for x in t[1:]) + '>'


def infer(term):
    x, y, z = TVar(), TVar(), TVar()
    env = {
        'pair': ({x, y}, arrow(x, y, ('P', x, y))),
        'fst': ({x, y}, arrow(('P', x, y), x)),
        'fold': ({x, y}, arrow(arrow(y, x, y), y, ('L', x), y)),
        'map': ({x, y}, arrow(arrow(x, y), ('L', x), ('L', y))),
        'add': (set(), arrow(INT, INT, INT)),
    }
    return show(check(term, env), {})
''',
    'T': r'''TERM = ('let', 'comp', ('fn', 'f', ('fn', 'g', ('fn', 'x', ('app', 'f', ('app', 'g', 'x'))))),
        ('fn', 'h', ('fn', 'k',
            ('let', 'both', ('fn', 'u', ('app', ('app', 'pair', ('app', 'h', 'u')), ('app', 'k', 'u'))),
                ('app', ('app', 'pair',
                    ('app', 'map', ('app', ('app', 'comp', 'fst'), 'both'))),
                    ('app', ('app', 'fold', ('fn', 'acc', ('fn', 'e', ('fn', 'w',
                        ('app', ('app', 'add', ('app', 'k', 'e')), ('app', 'acc', 'w')))))),
                        ('app', ('app', 'comp', ('fn', 'n', ('app', ('app', 'add', 'n'), 1))), 'k')))))))
''',
}


@check('forge-c32')
def _(C):
    return py(C['A'] + '\n' + C['T'] + '\nprint(infer(TERM))')


# ---- forge-c33: peephole-optimizer
CODE['forge-c33'] = {
    'A': r'''def fold(w):
    (a, x), (b, y), (c, _) = w
    if a == b == 'push' and c in ('add', 'mul', 'sub'):
        return [('push', {'add': x + y, 'mul': x * y, 'sub': x - y}[c])]


def strength(w):
    (a, x), (b, _) = w
    if a == 'push' and b == 'mul':
        if x == 0:
            return [('pop', None), ('push', 0)]
        if x == 1:
            return []
        if x == 2:
            return [('dup', None), ('add', None)]


def neutral(w):
    if w[0] == ('push', 0) and w[1][0] in ('add', 'sub'):
        return []


def dead(w):
    if w[0][0] in ('push', 'dup', 'load') and w[1][0] == 'pop':
        return []


def swaps(w):
    if w[0][0] == 'swap' and w[1][0] in ('add', 'mul'):
        return [w[1]]
    if w[0][0] == w[1][0] == 'swap':
        return []


def commute(w):
    (a, x), (b, _), (c, y), (d, _) = w
    if a == c == 'push' and b == d and b in ('add', 'mul'):
        return [(a, x + y if b == 'add' else x * y), (b, None)]


def reload(w):
    if w[0][0] == 'store' and w[1] == ('load', w[0][1]):
        return [('dup', None), w[0]]
    if w[0][0] == 'load' and w[0] == w[1]:
        return [w[0], ('dup', None)]


RULES = [(3, fold), (2, strength), (2, neutral), (2, dead), (2, swaps),
         (4, commute), (2, reload)]


def optimize(code):
    code, applied = list(code), 0
    i = 0
    while i < len(code):
        for size, rule in RULES:
            window = code[i:i + size]
            if len(window) < size:
                continue
            new = rule(window)
            if new is not None:
                code[i:i + size] = new
                applied += 1
                i = max(0, i - 3)
                break
        else:
            i += 1
    return code, applied


def execute(code, arg):
    st, mem = [arg], {}
    for op, v in code:
        if op == 'push':
            st.append(v)
        elif op == 'load':
            st.append(mem.get(v, 0))
        elif op == 'store':
            mem[v] = st.pop()
        elif op == 'pop':
            st.pop()
        elif op == 'dup':
            st.append(st[-1])
        elif op == 'swap':
            st[-1], st[-2] = st[-2], st[-1]
        else:
            b, a = st.pop(), st.pop()
            st.append({'add': a + b, 'mul': a * b, 'sub': a - b}[op])
    return st[-1]


def assemble(text):
    out = []
    for item in text.split(';'):
        op, _, v = item.strip().partition(' ')
        out.append((op, v if op in ('load', 'store') else int(v) if v else None))
    return out


PROGRAM = assemble(
    'push 3;push 4;mul;push 12;sub;add;store x;load x;push 2;mul;store y;'
    'load y;load y;push 1;mul;swap;add;push 5;add;push 6;add;push 2;push 3;'
    'swap;sub;mul;load x;load x;push 0;mul;add;swap;swap;add;dup;pop;'
    'push 2;mul;push 7;mul;push 2;mul;store x;load x;load y;sub')
''',
}


@check('forge-c33')
def _(C):
    e = ns(C['A'])
    p = e['PROGRAM']
    a, n = e['optimize'](p)
    e['RULES'].reverse()
    b, m = e['optimize'](p)
    v = e['execute'](a, 5)
    assert v == e['execute'](b, 5) == e['execute'](p, 5)
    return [len(a), n, len(b), m, v]


# ---- forge-c34: promise-and-timer-order
CODE['forge-c34'] = {
    'A': r'''const log = [];
const tick = (n, v) => {
  let p = Promise.resolve(v);
  for (let i = 0; i < n; i++) p = p.then(x => x);
  return p;
};

class Batch {
  constructor(size) {
    this.size = size;
    this.items = [];
    this.timer = null;
  }
  add(x) {
    this.items.push(x);
    if (this.items.length >= this.size) return this.flush('full');
    if (!this.timer) this.timer = setTimeout(() => this.flush('late'), 5);
    return tick(1, 'kept' + x);
  }
  async flush(why) {
    clearTimeout(this.timer);
    this.timer = null;
    const out = this.items.splice(0);
    log.push(why[0] + out.join(''));
    if (out.includes(4)) throw new RangeError('four');
    await null;
    log.push('w' + out.length);
    return out.length;
  }
}

const thenable = {
  then(ok) {
    log.push('T');
    queueMicrotask(() => { log.push('t'); ok('th'); });
  },
};

async function first(b) {
  log.push('a');
  const r = await b.add(1);
  log.push(r);
  try {
    log.push(await b.add(2));
    return tick(2, 'A');
  } finally {
    log.push('fa');
  }
}

async function second(b) {
  log.push('b');
  await tick(1);
  try {
    log.push('s' + await b.add(3));
    await b.add(4);
    log.push('never');
  } catch (e) {
    log.push(e.message);
    return thenable;
  }
}

async function third() {
  for await (const x of [tick(3, 'x'), 'y', tick(1, 'z')]) log.push(x);
  return 'C';
}

const b = new Batch(2);
setTimeout(() => log.push('T0'), 0);
const all = [first(b), second(b), third()];
all.forEach((p, i) => p.then(v => log.push(i + '=' + v)));
Promise.race([all[1], all[2], tick(9, 'R')]).then(v => log.push('race' + v));
Promise.resolve().then(() => log.push('m1')).then(() => {
  log.push('m2');
  process.nextTick(() => log.push('nt'));
  Promise.reject(new Error('z')).catch(() => log.push('c')).finally(() => log.push('d'));
});
process.nextTick(() => log.push('n0'));
log.push('sync');
setTimeout(() => {
  b.add(8);
  setTimeout(() => console.log(log.join(' ')), 30);
}, 20);
''',
}


@check('forge-c34')
def _(C):
    a = js(C['A'])
    assert all(js(C['A']) == a for _ in range(2))
    return pick(a, *range(11, 21))


# ---- forge-c35: prototype-chain-program
CODE['forge-c35'] = {
    'N': r'''The output is one line of blank-separated items. Reply with the number of items followed by the items 3, 4, 6, 8, 10, 13 and 18 (counting from 1), separated by single blanks.
''',
    'A': r''''use strict';
const out = [];

function Shape(name) {
  if (!(this instanceof Shape)) return new Shape(name + '!');
  this.name = name;
}
Shape.prototype = {
  sides: 0,
  tags: [],
  describe() { return this.name + ':' + this.sides + ':' + this.area; },
  get area() { return this._area === undefined ? 'n' : this._area; },
  set area(v) { this._area = v * 10; },
};

function Poly(name, sides) {
  Shape.call(this, name);
  if (sides) this.sides = sides;
  this.tags.push(sides);
}
Poly.prototype = Object.create(Shape.prototype, {
  constructor: { value: Poly },
  area: { get() { return 'p' + this._area; }, configurable: true },
});
Object.setPrototypeOf(Poly, Shape);
Shape.make = function (...args) { return new this(...args); };

class Square extends Poly {
  static count = 0;
  tags = ['own'];
  constructor(n) {
    super('sq', 4);
    Square.count += n;
    this.size = n;
  }
  get size() { return this._area; }
  set size(v) { this._area = v ** 2; }
  describe() { return '<' + super.describe() + '>'; }
}

class Cube extends Square {
  sides = 6;
  static make(n) { return super.make(n + 1); }
  toString() { return 'cube'; }
  [Symbol.toPrimitive](hint) { return hint === 'number' ? this.size : hint[0]; }
}

const attempt = (f) => {
  try { out.push(String(f())); } catch (e) { out.push(e.constructor.name.slice(0, 5)); }
};

const s = Shape('blob');
const p = Poly.make('tri', 3);
const q = Square.make(3);
const c = Cube.make(1);

s.area = 2;
attempt(() => s.describe());
attempt(() => { p.area = 5; return p.describe(); });
attempt(() => q.describe());
attempt(() => c.describe());
attempt(() => [p.constructor === Poly, s.constructor === Object, c.constructor.name].join());
attempt(() => Shape.prototype.tags.concat(c.tags).join('.'));
attempt(() => Cube.count + ':' + Object.hasOwn(Cube, 'count'));
Cube.count += 5;
attempt(() => Cube.count + ':' + Square.count + ':' + Poly.count);
delete Poly.prototype.area;
attempt(() => { p.area = 5; return p.describe(); });
attempt(() => c + 1);
attempt(() => c * 2 + `${c}`);
attempt(() => { Poly.prototype.sides = 9; return [p.sides, new Poly('z').sides, q.sides]; });
attempt(() => Object.keys(c).join());
attempt(() => { let n = 0; for (const k in p) n++; return n; });
attempt(() => Object.freeze(q).size = 1);
attempt(() => Square('x'));
attempt(() => Shape.call(q, 'again'));
attempt(() => Reflect.construct(Shape, ['r'], Cube).describe());
console.log(out.join(' '));
''',
}


@check('forge-c35')
def _(C):
    return pick(js(C['A']), 3, 4, 6, 8, 10, 13, 18)


# ---- forge-c36: iterator-closing
CODE['forge-c36'] = {
    'A': r'''const log = [];

function source(name, n, badReturn) {
  let i = 0;
  return {
    [Symbol.iterator]() { log.push(name); return this; },
    next() {
      i++;
      if (i === 5) throw new Error(name + '5');
      return { value: i, done: i > n };
    },
    return(v) {
      log.push(name.toUpperCase() + i);
      if (badReturn) throw new Error('ret' + name);
      return {};
    },
  };
}

function* zip(a, b) {
  const ib = b[Symbol.iterator]();
  try {
    for (const x of a) {
      const y = ib.next();
      if (y.done) return 'short';
      const got = yield x * 10 + y.value;
      if (got) log.push('got' + got);
    }
    return 'full';
  } finally {
    log.push('z');
    if (ib.return) ib.return();
  }
}

const go = (label, f) => {
  try { log.push(label + '=' + f()); } catch (e) { log.push(label + '!' + e.message); }
};

go('p', () => { const [x, , y] = source('a', 9); return x + y; });
go('q', () => { const [x, ...r] = source('b', 3); return r.length + x; });
go('r', () => { const [x, y, z] = source('c', 2); return [x, y, z].join('-'); });
go('s', () => { for (const x of source('d', 9, true)) if (x === 2) break; });
go('t', () => { for (const x of source('e', 9, true)) if (x === 2) throw new Error('body'); });
go('u', () => Math.max(...source('f', 9)));
go('v', () => { let s = 0; for (const x of zip(source('g', 3), source('h', 2))) s += x; return s; });
go('w', () => {
  const it = zip(source('i', 4), [7, 8, 9]);
  it.next('lost');
  const a = it.next('G').value;
  const r = it.return('R');
  return a + r.value + r.done + it.next().done;
});
go('x', () => {
  outer: for (const x of source('j', 4)) {
    for (const y of source('k', 4)) {
      if (y > x) continue outer;
      if (x === 3) return 'out' + y;
    }
  }
});
go('y', () => new Map(source('l', 2)).size);
console.log(log.join(' '));
''',
}


@check('forge-c36')
def _(C):
    return pick(js(C['A']), 7, 8, 9, 10, 11, 23, 24, 32, 38)


# ---- forge-c37: closures-and-this
CODE['forge-c37'] = {
    'A': r'''var total = 100;
globalThis.total = 7;

function makeCounters(step) {
  var list = [], total = 0;
  for (var i = 0, base = 10; i < 3; i++) {
    let own = i * step;
    list.push({
      total: i,
      bump: function () { return (this.total += own += i); },
      arrow: () => (total += own + base),
      late() { return (() => this === undefined ? -1 : this.total + total)(); },
      get peek() { base += own; return base; },
    });
    base++;
  }
  step = 1000;
  list.reset = function (own = () => step, i) { var step = 5; i = arguments.length; return own() + i + step; };
  return list;
}

const [a, b, c] = makeCounters(2);
const res = [];
const { bump, arrow, late } = b;
res.push(a.bump(), b.bump(), bump(), b.bump());
res.push(arrow(), c.arrow(), b.peek, arrow.call({ total: 1 }));
res.push(late(), late.call(c), (0, c.late)(), c.late.bind(a).call(b));
const list = makeCounters(3);
res.push(list.reset(), list.reset(undefined, 9), list.reset(() => 1, 2, 3));
res.push([1, 2].map(list[2].bump, list[0]).join('/'), list[0].total);
res.push([list[1]].map(o => o.arrow())[0], typeof this.total, globalThis.total + total);
console.log(JSON.stringify(res));
''',
}


@check('forge-c37')
def _(C):
    return json.loads(js(C['A']))[4:16]


# ---- forge-c38: coercion-and-precedence
CODE['forge-c38'] = {
    'A': r'''1.  [] + {} + [1, [2, 3]] - 1
2.  '5' * '2' + '3' - -'1'
3.  [10, 9, 1, NaN, , 100].sort().join('|')
4.  2 ** 3 ** 0 + -(2) ** 2
5.  typeof typeof void 0 + 1
6.  +[[['0x1F']]] + +' \n' + (+[] || '7')
7.  ['1', '08', '3', '4'].map(parseInt) + ''
8.  `${[null, undefined, [[]], { toString: () => 4 }]}`.length + -'2' + '1'
''',
}


@check('forge-c38')
def _(C):
    ex = [re.sub(r'^\d+\.\s+', '', l) for l in C['A'].strip().split('\n')]
    assert len(ex) == 8
    out = json.loads(js('const ex=%s;console.log(JSON.stringify(ex.map(e=>{try{return String((0,eval)("("+e+")"))}catch(x){return x.constructor.name}})))' % json.dumps(ex)))
    assert not any(re.search(r'\s', x) or not x for x in out)
    return ' '.join(out)


# ---- forge-c39: int32-bit-tricks
CODE['forge-c39'] = {
    'A': r'''const pack = ([a, b, c, d]) =>
  (a & 0xff) << 24 | (b & 0x3ff) << 14 | (c << 7 & 0x3f80) ^ d;

const unpack = (w) => [w >> 24, w << 8 >> 22, w >>> 7 & 0x7f, w << 25 >> 25];

function xorshift(x, n) {
  while (n--) {
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    if (x & 1) x = Math.imul(x, 0x01000193) + n;
  }
  return x;
}

function isqrt(v) {
  let r = 0;
  for (let b = 1 << 15; b; b >>= 1) {
    const t = r | b;
    if (Math.imul(t, t) <= (v | 0)) r = t;
  }
  return r;
}

function spread(x) {
  x = (x | x << 8) & 0x00ff00ff;
  x = (x | x << 4) & 0x0f0f0f0f;
  x = (x | x << 2) & 0x33333333;
  return (x | x << 1) & 0x55555555;
}
const morton = (x, y) => spread(x) | spread(y) << 1;
''',
}


@check('forge-c39')
def _(C):
    r = json.loads(js(C['A'] + '''
let x = 0; while (!(morton(x, x + 1) < 0)) x++;
console.log(JSON.stringify([pack([5, -3, 200, 77]), unpack(pack([5, -3, 200, 77])).reduce((s, x) => s * 3 + x, 0), xorshift(-1, 6), isqrt(2 ** 31 + 12345), x]));'''))
    # second computation of the last value with plain integers
    def sp(v):
        return sum(((v >> i) & 1) << (2 * i) for i in range(16))
    y = next(v for v in range(1 << 16) if (sp(v) | sp((v + 1) & 0xffff) << 1) >> 31 & 1)
    assert y == r[4]
    return r


# ---- forge-c40: proxy-trap-log
CODE['forge-c40'] = {
    'A': r'''const log = [];
const wrap = (target, tag) => new Proxy(target, {
  get(t, k, r) {
    log.push(tag + '.' + String(k).slice(0, 6));
    const v = Reflect.get(t, k, r);
    return typeof v === 'object' && v ? wrap(v, tag + tag) : v;
  },
  has(t, k) { log.push(tag + '?' + String(k)); return k in t && k[0] !== '_'; },
  set(t, k, v, r) { log.push(tag + '=' + String(k)); return Reflect.set(t, k, v, r); },
  defineProperty(t, k, d) { log.push(tag + '#' + k); return Reflect.defineProperty(t, k, d); },
  getOwnPropertyDescriptor(t, k) { log.push(tag + 'd' + k); return Reflect.getOwnPropertyDescriptor(t, k); },
  ownKeys(t) { log.push(tag + '*'); return Reflect.ownKeys(t); },
  deleteProperty(t, k) { log.push(tag + '-' + k); return delete t[k]; },
});

const base = {
  port: 80,
  _key: 's',
  get url() { return 'h:' + this.port; },
  set both(v) { this.port = v; this.last = v; },
  list: [3, 1],
};
const c = wrap(base, 'c');
const kid = Object.create(c, { own: { value: 1, enumerable: true } });

const r = [];
r.push(c.url);
c.both = 81;
r.push('_key' in c, 'port' in kid);
r.push(Object.keys(c).length);
kid.port = 9;
r.push(kid.url, base.port);
r.push(c.list.push(7));
const { port, ...rest } = c;
r.push(Object.keys(rest).join('+'));
delete c.last;
r.push(JSON.stringify(c.list));
r.push(kid?.nope?.deep, Object.hasOwn(kid, 'list'));
console.log(log.join(' ') + ' => ' + r.join(' '));
''',
}


@check('forge-c40')
def _(C):
    r = json.loads(js(C['A'] + '\nconsole.log(JSON.stringify([log.length, log.filter((x) => x.startsWith("cd")).length, log.slice(17, 20), r[7]]));').split('\n')[1])
    return r


# ---- forge-c41: pick-the-correct-patch
CODE['forge-c41'] = {
    'B': r'''// A
function throttle(fn, wait, clock) {
  let id = null, saved = null;
  const run = (args) => {
    id = clock.after(wait, () => {
      id = null;
      if (saved) { const a = saved; saved = null; run(a); }
    });
    fn(...args);
  };
  const f = (...args) => { if (id === null) run(args); else saved = args; };
  f.cancel = () => { clock.cancel(id); id = saved = null; };
  return f;
}

// B
function throttle(fn, wait, clock) {
  let end = -Infinity, saved = null, id = null;
  const f = (...args) => {
    if (clock.now() >= end) {
      end = clock.now() + wait;
      fn(...args);
    } else {
      saved = args;
      id ??= clock.after(end - clock.now(), () => {
        id = null;
        const a = saved;
        saved = null;
        f(...a);
      });
    }
  };
  f.cancel = () => { end = -Infinity; saved = null; };
  return f;
}

// C
function throttle(fn, wait, clock) {
  let id = null, saved = null;
  const close = () => {
    id = null;
    if (saved) { fn(...saved); saved = null; id = clock.after(wait, close); }
  };
  const f = (...args) => {
    if (id !== null) { saved = args; return; }
    id = clock.after(wait, close);
    fn(...args);
  };
  f.cancel = () => { clock.cancel(id); id = null; saved = null; };
  return f;
}

// D
function throttle(fn, wait, clock) {
  let open = false, saved = null;
  const run = (args) => {
    open = true;
    clock.after(wait, () => {
      open = false;
      if (saved) { const a = saved; saved = null; run(a); }
    });
    fn(...args);
  };
  const f = (...args) => { if (open) saved = args; else run(args); };
  f.cancel = () => { open = false; saved = null; };
  return f;
}
''',
    '_TEST': r'''function Clock() {
  let t = 0, n = 0; const q = [];
  return {
    now: () => t,
    after(ms, cb) { q.push({ at: t + ms, id: ++n, cb }); return n; },
    cancel(id) { const i = q.findIndex(e => e.id === id); if (i >= 0) q.splice(i, 1); },
    to(T) {
      for (;;) {
        q.sort((a, b) => a.at - b.at || a.id - b.id);
        if (!q.length || q[0].at > T) break;
        const e = q.shift(); t = e.at; e.cb();
      }
      t = T;
    },
  };
}
// reference: explicit state machine without timers, advanced one ms at a time
function Model(onRun, wait) {
  let left = 0, mem = null, now = 0;
  const m = {
    fire(a) { left = wait; onRun(now, a, m); },
    call(a) { if (left > 0) mem = [a]; else m.fire(a); },
    cancel() { left = 0; mem = null; },
    step() { now++; if (left > 0 && --left === 0 && mem) { const a = mem[0]; mem = null; m.fire(a); } },
  };
  return m;
}
const again = (a, call) => { if (a % 5 === 0 && a < 40) { call(a + 11); if (a === 10) call(a + 5); } };
function check(factory) {
  const T = 8, wait = 3, acts = [null, 'c', 'x', 'cx', 'xc', 'cc'];
  let seed = 1;
  const rnd = () => (seed = seed * 48271 % 2147483647);
  for (let round = 0; round < 6000; round++) {
    const plan = Array.from({ length: T }, () => acts[rnd() % (round % 2 ? 6 : 3)]);
    const A = [], B = [];
    const clock = Clock();
    const f = factory((a) => { A.push(clock.now() + ':' + a); again(a, f); }, wait, clock);
    const m = Model((t, a, me) => { B.push(t + ':' + a); again(a, me.call); }, wait);
    let k = round % 7;
    for (let i = 0; i < T; i++) {
      // timers due at this instant run before the calls made at it
      clock.to(i);
      if (i) m.step();
      for (const ch of plan[i] || '') {
        if (ch === 'x') { f.cancel(); m.cancel(); } else { k++; f(k); m.call(k); }
      }
    }
    for (let i = T; i < T + 30; i++) { clock.to(i); m.step(); }
    if (A.join() !== B.join()) return false;
  }
  return true;
}
''',
}


@check('forge-c41')
def _(C):
    parts = re.split(r'(?m)^// ([A-D])\n', C['B'])[1:]
    ok = {}
    for k, src in zip(parts[::2], parts[1::2]):
        ok[k] = js(src + C['_TEST'] + '\nlet ok = false; try { ok = check(throttle); } catch (e) {} console.log(ok);') == 'true'
    return one(ok)


# ---- forge-c42: async-pool-order
CODE['forge-c42'] = {
    'A': r'''// ---- virtual time ----
const heap = [];
let now = 0, seq = 0;
const sleep = (ms) => new Promise((ok) => {
  heap.push({ at: now + ms, seq: seq++, ok });
  heap.sort((a, b) => a.at - b.at || a.seq - b.seq);
});
const settle = async () => { for (let i = 0; i < 50; i++) await null; };
async function drive() {
  await settle();
  while (heap.length) {
    const e = heap.shift();
    now = e.at;
    e.ok();
    await settle();
  }
}

// ---- pool ----
const LIMIT = 3;
const MAX_TRIES = 3;
const log = [];

class Pool {
  constructor(limit) {
    this.free = limit;
    this.queue = [];
    this.done = new Map();
    this.idle = [];
  }

  submit(task) {
    task.tries = 0;
    this.queue.push(task);
    this.queue.sort((a, b) => b.weight - a.weight);
    this.pump();
    return this;
  }

  pump() {
    while (this.free > 0) {
      const i = this.queue.findIndex((t) => t.after.every((n) => this.done.has(n)));
      if (i < 0) break;
      const [task] = this.queue.splice(i, 1);
      this.free--;
      this.work(task);
    }
    if (this.free === LIMIT) this.idle.splice(0).forEach((f) => f());
  }

  async work(task) {
    log.push(`${task.name}@${now}`);
    try {
      for (;;) {
        try {
          const v = await task.run(task.tries);
          this.done.set(task.name, v);
          break;
        } catch (err) {
          task.tries++;
          if (task.tries < MAX_TRIES) continue;
          this.done.set(task.name, err.message);
          log.push(`!${task.name}@${now}`);
          break;
        }
      }
    } finally {
      this.free++;
      this.pump();
    }
  }

  drained() {
    return new Promise((ok) => this.idle.push(ok));
  }
}

const job = (name, weight, ms, after = [], fails = 0) => ({
  name, weight, after,
  async run(tries) {
    await sleep(ms + tries);
    if (tries < fails) throw new Error('E' + name);
    return ms;
  },
});

const pool = new Pool(LIMIT);
[job('a', 1, 5), job('b', 3, 4, [], 1), job('c', 2, 7, ['a']), job('d', 5, 3, ['b']),
 job('e', 1, 2, [], 2), job('f', 4, 6, ['e', 'a']), job('g', 2, 1, ['d'], 9)]
  .forEach((t) => pool.submit(t));

(async () => {
  const waiting = pool.drained().then(() => log.push('idle@' + now));
  sleep(8).then(() => pool.submit(job('h', 9, 2, ['b'])));
  await drive();
  await waiting;
  console.log(log.join(' ') + ' | ' + [...pool.done].map(([k, v]) => k + v).join(' '));
})();
''',
}


@check('forge-c42')
def _(C):
    a = C['A']
    b = swap(swap(a, 'LIMIT = 3', 'LIMIT = 2'), 'MAX_TRIES = 3', 'MAX_TRIES = 2')
    assert js(a) != js(b)
    return 'idle@' + js(b).split('idle@')[1]


# ---- forge-c43: reactive-signals
CODE['forge-c43'] = {
    'A': r'''let current = null;
const counts = {};

class Signal {
  constructor(value) {
    this.value = value;
    this.version = 0;
    this.subs = new Set();
  }
  get() {
    if (current) current.track(this);
    return this.value;
  }
  set(v) {
    if (Object.is(v, this.value)) return;
    this.value = v;
    this.version++;
    for (const s of [...this.subs]) s.mark();
    flush();
  }
}

class Computed {
  constructor(name, fn) {
    this.name = name;
    this.fn = fn;
    this.deps = new Map();
    this.subs = new Set();
    this.dirty = true;
    this.version = 0;
    counts[name] = 0;
  }
  track(dep) {
    if (!this.deps.has(dep)) {
      dep.subs.add(this);
      this.deps.set(dep, dep.version);
    }
  }
  mark() {
    if (this.dirty) return;
    this.dirty = true;
    for (const s of [...this.subs]) s.mark();
  }
  changed() {
    for (const [dep, seen] of this.deps) {
      if (dep instanceof Computed) dep.refresh();
      if (dep.version !== seen) return true;
    }
    return this.version === 0;
  }
  refresh() {
    if (!this.dirty) return;
    if (this.changed()) {
      for (const dep of this.deps.keys()) dep.subs.delete(this);
      this.deps.clear();
      const prev = current;
      current = this;
      try {
        counts[this.name]++;
        this.value = this.fn();
      } finally {
        current = prev;
      }
      this.version++;
    }
    this.dirty = false;
  }
  get() {
    this.refresh();
    if (current) current.track(this);
    return this.value;
  }
}

const queue = new Set();
let batching = 0;
class Effect extends Computed {
  mark() { this.dirty = true; queue.add(this); }
}
function flush() {
  if (batching) return;
  for (const e of queue) { queue.delete(e); e.refresh(); }
}
function batch(fn) {
  batching++;
  try { fn(); } finally { batching--; }
  flush();
}

const qty = new Signal(3), price = new Signal(10), code = new Signal('none'), log = [];
const sub = new Computed('sub', () => qty.get() * price.get());
const bulk = new Computed('bulk', () => sub.get() >= 50);
const cut = new Computed('cut', () => (bulk.get() ? (code.get() === 'vip' ? 20 : 10) : 0));
const total = new Computed('total', () => sub.get() * (100 - cut.get()) / 100);
const label = new Computed('label', () => (bulk.get() ? 'B' : 'S') + cut.get());
const show = new Effect('show', () => { log.push(label.get()); });
const sum = new Effect('sum', () => { if (cut.get() < 15) total.get(); });
show.refresh();
sum.refresh();

qty.set(4);
code.set('vip');
batch(() => { qty.set(6); price.set(9); code.set('x'); });
price.set(10);
code.set('vip');
qty.set(8);
batch(() => { qty.set(1); qty.set(8); });
code.set('none');
const report = [counts.sub, counts.bulk, counts.cut, counts.total, counts.label, counts.show, counts.sum, log.join('')];
''',
}


@check('forge-c43')
def _(C):
    a = C['A']
    end = '\nconsole.log(JSON.stringify(report));'
    b = swap(a, 'this.value = this.fn();', 'this.old = this.value; this.value = this.fn();')
    b = swap(b, "      this.version++;\n    }\n    this.dirty = false;", "      if (!Object.is(this.old, this.value) || this.version === 0) this.version++;\n    }\n    this.dirty = false;")
    x, y = json.loads(js(a + end)), json.loads(js(b + end))
    assert x != y
    return [sum(x[:7]), sum(y[:7]), x[2], y[2], x[5], y[7]]


# ---- forge-c44: javascript-regular-expressions
CODE['forge-c44'] = {
    'A': r'''const out = [];
const src = 'x1=22+ab*3.5;;  y = "a\\"b" // z=9';

const word = /[a-z]\w*/g;
out.push(word.test('ab cd'), word.test('ab cd'), word.test('ab cd'), word.lastIndex);

const tok = /\s*(?:(?<num>\d+(?:\.\d+)?)|(?<id>[a-z]\w*)|(?<str>"(?:\\.|[^"])*")|(?<op>\/\/.*|[-+*\/=]))/y;
let m, kinds = '';
while (true) {
  const at = tok.lastIndex;
  m = tok.exec(src);
  if (!m) {
    if (at >= src.length) break;
    tok.lastIndex = at + 1;
    kinds += '?';
    continue;
  }
  const [k] = Object.entries(m.groups).find(([, v]) => v !== undefined);
  kinds += k[0] + m[0].trim().length;
}
out.push(kinds);

out.push('2024-05-06 and 1999-12-31'.replace(/(\d+)-(\d+)-(\d+)/g, (s, y, mo, d, off) => [d, mo, y % 100, off].join('.')));
out.push('aaa'.replace(/a*?/g, '-'), 'aaa'.replace(/a*/g, '[$&]'), 'cost'.replace('o', "$$1$'$`"));
out.push('a1b22c333'.split(/(\d)+/).length, 'a,b,,c'.split(/,/, 3).join('|'));
out.push([...'abcabcab'.matchAll(/(?=(a?bc?a))/g)].map((x) => x.index + x[1]).join(' '));
out.push('one two'.replace(/(?<f>\w+) (?<s>\w+)/, '$<s>-$2-$3-$<f>'));
out.push(/^(?:(a)|b)*$/.exec('ab')[1] ?? null, /(?<!\d)\d{2}(?!\d)/.exec('123 45 6')?.index);
''',
}


@check('forge-c44')
def _(C):
    r = json.loads(js(C['A'] + '\nconsole.log(JSON.stringify(out));'))
    assert len(r) == 15, len(r)
    return [r[i] for i in (4, 8, 9, 13, 14)]


# ---- forge-c45: parser-combinators
CODE['forge-c45'] = {
    'A': r'''const ok = (value, i) => ({ good: true, value, i });

class Ctx {
  constructor(src) {
    this.src = src;
    this.far = 0;
    this.want = new Set();
  }
  fail(i, what) {
    if (i > this.far) { this.far = i; this.want.clear(); }
    if (i === this.far) this.want.add(what);
    return { good: false };
  }
}

const re = (rx, what) => (c, i) => {
  rx.lastIndex = i;
  const m = rx.exec(c.src);
  return m ? ok(m[0], rx.lastIndex) : c.fail(i, what);
};
const lit = (s) => (c, i) => (c.src.startsWith(s, i) ? ok(s, i + s.length) : c.fail(i, s));
const seq = (...ps) => (c, i) => {
  const vs = [];
  for (const p of ps) {
    const r = p(c, i);
    if (!r.good) return r;
    vs.push(r.value);
    i = r.i;
  }
  return ok(vs, i);
};
const alt = (...ps) => (c, i) => {
  for (const p of ps) {
    const r = p(c, i);
    if (r.good) return r;
  }
  return { good: false };
};
const map = (p, f) => (c, i) => {
  const r = p(c, i);
  return r.good ? ok(f(r.value), r.i) : r;
};
const many = (p) => (c, i) => {
  const vs = [];
  for (;;) {
    const r = p(c, i);
    if (!r.good || r.i === i) return ok(vs, i);
    vs.push(r.value);
    i = r.i;
  }
};
const opt = (p, d) => (c, i) => { const r = p(c, i); return r.good ? r : ok(d, i); };
const sep = (p, s) => map(opt(seq(p, many(map(seq(s, p), (v) => v[1]))), [null, []]),
  ([h, t]) => (h === null ? [] : [h, ...t]));
const lazy = (f) => (c, i) => f()(c, i);

const ws = re(/[ ]*/y, 'space');
const tight = (p) => map(seq(p, ws), (v) => v[0]);
const num = tight(map(re(/\d+/y, 'number'), Number));
const name = tight(re(/[a-z]+/y, 'name'));
const T = (s) => tight(lit(s));

const expr = lazy(() => alt(lambda, sum));
const lambda = map(seq(T('('), sep(name, T(',')), T(')'), T('=>'), expr),
  ([, ps, , , body]) => `(${ps.join(' ')}. ${body})`);
const atom = alt(
  num,
  map(seq(name, many(map(seq(T('('), sep(expr, T(',')), opt(T(','), ''), T(')')), (v) => v[1]))),
    ([f, calls]) => calls.reduce((a, args) => `${a}[${args.join(' ')}]`, f)),
  map(seq(T('('), expr, T(')')), (v) => v[1]),
  map(seq(T('-'), lazy(() => atom)), (v) => `~${v[1]}`),
);
const chain = (p, ops) => map(seq(p, many(seq(alt(...ops.map(T)), p))),
  ([h, t]) => t.reduce((a, [o, b]) => `{${a}${o}${b}}`, h));
const prod = chain(atom, ['*', '/']);
const sum = chain(prod, ['+', '-']);

function run(src) {
  const c = new Ctx(src);
  const r = seq(ws, expr)(c, 0);
  if (r.good && r.i === src.length) return r.value[1];
  if (r.good) c.fail(r.i, 'end');
  return `${c.far}:${[...c.want].sort().join(' ')}`;
}
''',
    'T': r'''"a - b*(c, d) - -(e) / 2"
"(x, y) => f(x)(y, 1,) + (z)"
"(x, 2) => x"
" g((a) => a - 1, h( )) ) "
"k(1 + , 2)"
''',
}


@check('forge-c45')
def _(C):
    ins = [json.loads(l) for l in C['T'].strip().split('\n')]
    assert len(ins) == 5
    out = json.loads(js(C['A'] + '\nconsole.log(JSON.stringify(%s.map(run)));' % json.dumps(ins)))
    return [int(x.split(':')[0]) if re.match(r'\d+:', x) else x for x in out]


# ---- forge-c46: refactor-behavior-change
CODE['forge-c46'] = {
    'A': r'''function topN(rows, n, opts) {
  opts = opts || {};
  var min = opts.min || 1;
  var out = [];
  for (var i = 0; i < rows.length; i++) {
    var r = rows[i];
    if (r == null) continue;
    if (r.score < min) continue;
    out.push({ id: r.id, score: r.score });
  }
  out.sort(function (a, b) { return b.score - a.score; });
  return out.slice(0, n);
}
''',
    'B': r'''const topN = (rows, n = 3, { min = 1 } = {}) =>
  rows
    .filter((r) => r && r.score >= min)
    .map(({ id, score }) => ({ id, score }))
    .sort((a, b) => (a.score < b.score ? 1 : -1))
    .slice(0, n);
''',
    'T': r'''1) topN([{id: 'a', score: 2}, {id: 'b', score: 3}, {id: 'c', score: 1}], 2)
2) topN([{id: 'a', score: 2}, {id: 'b', score: 2}], 2)
3) topN([{id: 'a', score: 5}, {id: 'b'}], 5)
4) topN([{id: 'a', score: 4}, null, 0, {id: 'c', score: 9}], 9)
5) topN([{id: 'a', score: 0.5}, {id: 'b', score: 1}], 9, {min: 0})
6) topN([{id: 'a', score: 3}], 1, null)
7) topN([{id: 'a', score: 4}, {id: 'b', score: 3}, {id: 'c', score: 2}, {id: 'd', score: 1}])
8) topN([{id: 'a', score: '10'}, {id: 'b', score: '9'}], 2)
9) topN([{id: 'a', score: 7}, , {id: 'b', score: 8}], -1)
10) topN([{id: 'a', score: 7}, {score: 6}], undefined)
11) topN([{id: 'a', score: null}, {id: 'b', score: 1}], 3, {min: -1})
12) topN({length: 1, 0: {id: 'a', score: 2}}, 1)
13) topN([{id: 'a', score: 2}, {id: 'b', score: 5}], null, {})
14) topN([{id: 'a', score: 3}, {id: 'b', score: NaN}], 4, {min: undefined})
''',
}


@check('forge-c46')
def _(C):
    calls = [l.split(') ', 1)[1] for l in C['T'].strip().split('\n')]
    assert len(calls) == 14
    def go(src):
        return json.loads(js(src + '\nconst go = (f) => { try { return JSON.stringify(f()); } catch (e) { return "throws"; } };\nconsole.log(JSON.stringify([%s]));'
                             % ','.join('go(() => %s)' % c for c in calls)))
    a, b = go(C['A']), go(C['B'])
    return [i + 1 for i in range(14) if a[i] != b[i]]


# ---- forge-c47: event-emitter-reentrancy
CODE['forge-c47'] = {
    'A': r'''class Bus {
  constructor() {
    this.map = new Map();
    this.queue = null;
    this.trace = [];
  }

  on(type, fn, prio = 0) {
    const list = this.map.get(type) ?? [];
    const entry = { fn, prio, once: false };
    let i = list.length;
    while (i > 0 && list[i - 1].prio < prio) i--;
    list.splice(i, 0, entry);
    this.map.set(type, list);
    return () => {
      const k = list.indexOf(entry);
      if (k >= 0) list.splice(k, 1);
    };
  }

  once(type, fn, prio) {
    this.on(type, fn, prio);
    this.map.get(type).find((e) => e.fn === fn).once = true;
    return this;
  }

  emit(type, x) {
    const list = this.map.get(type);
    if (!list) return this.trace.push('0' + type), 0;
    let n = 0;
    for (let i = 0; i < list.length; i++) {
      const e = list[i];
      if (e.once) list.splice(i--, 1);
      n++;
      if (e.fn(x, this) === false) break;
    }
    return n;
  }

  post(type, x) {
    if (this.queue) {
      this.queue.push([type, x]);
      return;
    }
    this.queue = [[type, x]];
    try {
      while (this.queue.length) {
        const [t, v] = this.queue.shift();
        this.trace.push('>' + t + v);
        this.emit(t, v);
      }
    } finally {
      this.queue = null;
    }
  }
}

const bus = new Bus();
const say = (s) => (x) => { bus.trace.push(s + x); };

const offA = bus.on('t', say('a'));
bus.on('t', (x, b) => {
  b.trace.push('b' + x);
  if (x < 3) b.post('t', x + 1);
  if (x === 1 && !b.seen) {
    b.seen = true;
    b.on('t', say('n'), 5);
  }
  if (x === 2) offA();
});
bus.once('t', (x, b) => {
  b.trace.push('o' + x);
  b.emit('u', x * 10);
  b.once('t', say('q'), 2);
}, 1);
bus.on('t', say('c'), 1);
bus.once('u', (x, b) => { b.trace.push('u' + x); b.emit('u', x + 1); });
bus.on('u', (x, b) => { b.trace.push('v' + x); return x % 2 === 0; });
bus.on('u', say('w'));
const stop = bus.on('t', (x, b) => {
  b.trace.push('s' + x);
  stop();
  if (x === 3) throw new Error('boom');
}, -1);
bus.on('t', say('z'), -2);

bus.post('t', 1);
bus.on('t', (x) => { if (x === 7) { bus.post('u', 7); bus.post('x', 8); throw new Error('stop'); } }, 9);
try { bus.post('t', 7); } catch (e) { bus.trace.push(e.message); }
bus.post('t', 5);
console.log(bus.trace.join(' '), bus.emit('t', 0), bus.map.get('t').length);
''',
}


@check('forge-c47')
def _(C):
    a = js(C['A'])
    return pick(a, *range(len(a.split()) - 9, len(a.split()) + 1))


# ---- forge-c48: virtual-dom-diff
CODE['forge-c48'] = {
    'A': r'''const h = (tag, props = {}, ...kids) => ({ tag, props, kids, key: props.key });
const text = (s) => ({ tag: '#', props: { s }, kids: [], key: undefined });

const parse = (src) => {
  // "a1 b2(c d) 'x" -> nodes; digits are keys, 'x is a text node
  let i = 0;
  const list = () => {
    const out = [];
    while (i < src.length && src[i] !== ')') {
      if (src[i] === ' ') { i++; continue; }
      if (src[i] === "'") { out.push(text(src[i + 1])); i += 2; continue; }
      const tag = src[i++];
      let key = '';
      while (/\d/.test(src[i] ?? '')) key += src[i++];
      let kids = [];
      if (src[i] === '(') { i++; kids = list(); i++; }
      out.push(h(tag, key ? { key } : {}, ...kids));
    }
    return out;
  };
  return list();
};

const same = (a, b) => a.tag === b.tag && a.key === b.key;

function lis(a) {
  const best = a.map(() => 1), prev = a.map(() => -1);
  let end = -1;
  a.forEach((x, i) => {
    if (x < 0) return;
    for (let j = 0; j < i; j++) {
      if (a[j] >= 0 && a[j] < x && best[j] + 1 > best[i]) { best[i] = best[j] + 1; prev[i] = j; }
    }
    if (end < 0 || best[i] > best[end]) end = i;
  });
  const keep = new Set();
  for (; end >= 0; end = prev[end]) keep.add(end);
  return keep;
}

function diffNode(a, b, ops) {
  if (a.tag === '#' && a.props.s !== b.props.s) ops.push(['patch', b.props.s]);
  diffKids(a.kids, b.kids, ops);
}

function diffKids(old, next, ops) {
  let s = 0, e1 = old.length - 1, e2 = next.length - 1;
  while (s <= e1 && s <= e2 && same(old[s], next[s])) diffNode(old[s], next[s++], ops);
  while (s <= e1 && s <= e2 && same(old[e1], next[e2])) diffNode(old[e1--], next[e2--], ops);
  const used = new Set();
  const from = [];
  for (let j = s; j <= e2; j++) {
    let hit = -1;
    for (let i = s; i <= e1; i++) {
      if (!used.has(i) && same(old[i], next[j])) { hit = i; break; }
    }
    from.push(hit);
    if (hit >= 0) {
      used.add(hit);
      diffNode(old[hit], next[j], ops);
    }
  }
  for (let i = s; i <= e1; i++) if (!used.has(i)) ops.push(['remove', old[i].tag]);
  const keep = lis(from);
  for (let j = from.length - 1; j >= 0; j--) {
    if (from[j] < 0) ops.push(['insert', next[s + j].tag]);
    else if (!keep.has(j)) ops.push(['move', next[s + j].tag]);
  }
}

const diff = (a, b) => {
  const ops = [];
  diffKids(parse(a), parse(b), ops);
  return ops;
};
''',
    'T': r'''1) "u1 u2 u3 u4 u5 u6 u7"  ->  "u1 u6 u3 u8 u5 u2 u4 u7"
2) "d('a p('b) p('c) q)"  ->  "d(p('c) 'z q p('b) q)"
3) "t(r1(x y) r2(x 'k) r3(y) r4)"  ->  "t(r3(x y) r2('m x) r4 r1(y x) r5(x))"
''',
}


@check('forge-c48')
def _(C):
    pairs = re.findall(r'"(.*?)"  ->  "(.*?)"', C['T'])
    assert len(pairs) == 3
    return json.loads(js(C['A'] + '''
console.log(JSON.stringify(%s.map(([a, b]) => { const o = diff(a, b); return ['insert', 'remove', 'move', 'patch'].map(k => o.filter(x => x[0] === k).length); })));''' % json.dumps(pairs)))


# ---- forge-c49: window-frames
CODE['forge-c49'] = {
    'A': r'''CREATE TABLE m(day INTEGER, shop TEXT, amt INTEGER);
INSERT INTO m VALUES (1,'n',4),(2,'n',NULL),(2,'s',7),(3,'n',5),(5,'s',1),(5,'n',6),(8,'s',7);
''',
    'B': r'''SELECT day * 10 + (shop = 's') AS k,
       SUM(amt)   OVER (ORDER BY day RANGE BETWEEN 2 PRECEDING AND CURRENT ROW EXCLUDE CURRENT ROW) AS a,
       COUNT(amt) OVER (ORDER BY day GROUPS BETWEEN 1 PRECEDING AND 1 FOLLOWING EXCLUDE GROUP) AS b,
       DENSE_RANK() OVER (ORDER BY amt DESC) - RANK() OVER (PARTITION BY shop ORDER BY amt DESC) AS d
FROM m
ORDER BY k;
''',
}


@check('forge-c49')
def _(C):
    r = sql(C['A'], C['B'])
    rows = sql(C['A'], 'SELECT * FROM m')
    days = sorted({x[0] for x in rows})
    key = lambda v: -1 if v is None else v
    for i, (d, s, a) in enumerate(rows):
        near = [x[2] for j, x in enumerate(rows) if j != i and d - 2 <= x[0] <= d and x[2] is not None]
        g = days.index(d)
        cnt = sum(x[2] is not None and x[0] != d and abs(days.index(x[0]) - g) <= 1 for x in rows)
        dense = 1 + len({key(x[2]) for x in rows if key(x[2]) > key(a)})
        rank = 1 + sum(key(x[2]) > key(a) and x[1] == s for x in rows)
        assert [d * 10 + (s == 's'), sum(near) if near else None, cnt, dense - rank] in r
    return [x for x in r if x[0] in (20, 30, 81)]


# ---- forge-c50: recursive-graph-walk
CODE['forge-c50'] = {
    'A': r'''CREATE TABLE t(src TEXT, dst TEXT, amt INT, day INT);
INSERT INTO t VALUES
 ('a','b',100,1),('b','c',60,2),('c','a',30,3),('c','d',45,3),('d','a',90,4),
 ('b','a',50,4),('a','c',80,2),('c','b',41,5),('b','d',20,6),('d','b',70,5),
 ('a','d',25,3),('d','c',13,4),('c','a',7,6),('b','a',35,7),('d','a',10,7),
 ('c','e',22,4),('e','a',11,5),('e','d',20,6),('a','b',18,8),('b','e',9,9),
 ('e','a',5,10),('d','e',44,5);
''',
    '_Q': r'''WITH RECURSIVE w(start, path, at, amt, day, n) AS (
  SELECT src, src || dst, dst, amt, day, 1 FROM t
  UNION ALL
  SELECT w.start, w.path || t.dst, t.dst, t.amt, t.day, n + 1 FROM w JOIN t ON t.src = w.at
  WHERE w.at <> w.start AND t.day > w.day AND t.amt * 2 >= w.amt AND n < 5
    AND (t.dst = w.start OR instr(w.path, t.dst) = 0))
SELECT start, path, n FROM w WHERE at = start AND n >= 2
''',
}


@check('forge-c50')
def _(C):
    r = sql(C['A'], C['_Q'])
    e = sql(C['A'], 'SELECT * FROM t')
    n = []
    def grow(ch):
        if ch[-1][1] == ch[0][0]:
            n.append((ch[0][0], ch[0][0] + ''.join(x[1] for x in ch), len(ch)))
            return
        if len(ch) < 5:
            for x in e:
                if (x[0] == ch[-1][1] and x[3] > ch[-1][3] and 2 * x[2] >= ch[-1][2]
                        and x[1] not in [y[1] for y in ch]):
                    grow(ch + [x])
    for x in e:
        grow([x])
    assert sorted(map(tuple, r)) == sorted(n)
    top = max(x[2] for x in r)
    return [sum(x[0] == 'a' for x in r), len(r), min(x[1] for x in r if x[2] == top)]


# ---- forge-c51: null-logic
CODE['forge-c51'] = {
    'A': r'''CREATE TABLE p(id INT, x INT, y INT, s TEXT);
INSERT INTO p VALUES (1,3,NULL,'a'),(2,NULL,NULL,NULL),(3,0,5,''),(4,5,5,'B'),(5,NULL,0,'b'),(6,7,3,NULL),(7,3,8,'ab');
''',
    'B': r'''c1: NOT (x > 2 AND y > 2)
c2: (x IN (3, NULL)) IS NOT (y IN (5, 8))
c3: CASE x WHEN NULL THEN 1 WHEN y THEN 1 ELSE x END
c4: (SELECT MAX(q.y) FROM p q WHERE q.x = p.x) IS y
c5: x NOT IN (SELECT q.y FROM p q WHERE q.y > p.x)
c6: s || x > 'a' OR s COLLATE NOCASE = 'b'
c7: EXISTS (SELECT 1 FROM p q WHERE q.x <> p.x AND q.y = p.y) IS (y IS NOT NULL)
''',
}


@check('forge-c51')
def _(C):
    con = sql(C['A'])
    out = []
    for l in C['B'].strip().split('\n'):
        out.append(con.execute('SELECT COUNT(*) FROM p WHERE (%s)' % l.split(': ', 1)[1]).fetchone()[0])
    assert len(out) == 7
    return out


# ---- forge-c52: savepoint-sequence
CODE['forge-c52'] = {
    'A': r''' 1| CREATE TABLE a(k INTEGER PRIMARY KEY, v INTEGER NOT NULL CHECK (v < 100));
 2| INSERT INTO a VALUES (1, 10), (2, 20);
 3| SAVEPOINT s1;
 4| UPDATE a SET v = v + 1;
 5| SAVEPOINT s2;
 6| INSERT INTO a VALUES (3, 30), (4, 400), (5, 50);
 7| INSERT INTO a VALUES (3, 33);
 8| ROLLBACK TO s2;
 9| INSERT INTO a VALUES (6, 60);
10| RELEASE s1;
11| ROLLBACK TO s2;
12| BEGIN;
13| INSERT INTO a SELECT k + 1, v * 2 FROM a WHERE k <> 1;
14| SAVEPOINT x;
15| DELETE FROM a WHERE v > 50;
16| SAVEPOINT x;
17| INSERT OR REPLACE INTO a VALUES (2, 5), (8, 80);
18| BEGIN;
19| ROLLBACK TO x;
20| INSERT OR IGNORE INTO a VALUES (2, 7), (9, NULL), (10, 12);
21| RELEASE x;
22| ROLLBACK TO x;
23| INSERT INTO a VALUES (11, 13);
24| UPDATE OR ROLLBACK a SET v = v * 9 WHERE k IN (1, 11);
25| INSERT INTO a VALUES (12, 14);
26| COMMIT;
27| SAVEPOINT y;
28| UPDATE a SET k = k + 1 WHERE k >= 11;
29| INSERT INTO a VALUES (11, 1);
30| RELEASE y;
''',
}


@check('forge-c52')
def _(C):
    con = sqlite3.connect(':memory:', isolation_level=None)
    bad = []
    for i, l in enumerate(numbered(C['A']).strip().split('\n'), 1):
        try:
            con.execute(l)
        except sqlite3.Error:
            bad.append(i)
    assert not con.in_transaction
    return [*con.execute('SELECT COUNT(*), SUM(k), SUM(v) FROM a').fetchone(), bad]


# ---- forge-c53: triggers-and-cascades
CODE['forge-c53'] = {
    'A': r'''PRAGMA foreign_keys = ON;
PRAGMA recursive_triggers = OFF;
CREATE TABLE bin(id INTEGER PRIMARY KEY, up INTEGER REFERENCES bin(id), load INT DEFAULT 0);
CREATE TABLE item(id INTEGER PRIMARY KEY, bin INTEGER REFERENCES bin(id) ON DELETE SET NULL ON UPDATE CASCADE, w INT);
CREATE TABLE log(n INTEGER PRIMARY KEY, msg TEXT);
CREATE TRIGGER i1 AFTER INSERT ON item BEGIN
  UPDATE bin SET load = load + NEW.w WHERE id = NEW.bin;
  INSERT INTO log(msg) VALUES ('i' || NEW.id || ':' || (SELECT load FROM bin WHERE id = NEW.bin));
END;
CREATE TRIGGER u1 AFTER UPDATE OF load ON bin WHEN NEW.load > 10 AND NEW.up IS NOT NULL BEGIN
  INSERT INTO log(msg) VALUES ('full' || NEW.id);
  UPDATE item SET bin = NEW.up WHERE id = (SELECT id FROM item WHERE bin = NEW.id ORDER BY w DESC, id LIMIT 1);
END;
CREATE TRIGGER u2 AFTER UPDATE OF bin ON item WHEN NEW.bin IS NOT OLD.bin BEGIN
  INSERT INTO log(msg) VALUES ('m' || NEW.id || '>' || COALESCE(NEW.bin, '-'));
  UPDATE bin SET load = load - OLD.w WHERE id = OLD.bin;
  UPDATE bin SET load = load + NEW.w WHERE id = NEW.bin;
END;
CREATE TRIGGER d1 BEFORE DELETE ON bin BEGIN
  INSERT INTO log(msg) VALUES ('d' || OLD.id || '=' || OLD.load);
END;
INSERT INTO bin(id, up) VALUES (1, NULL), (2, 1), (3, 2), (4, 2);
INSERT INTO item VALUES (1, 3, 6), (2, 3, 3);
INSERT INTO item VALUES (3, 4, 9);
INSERT INTO item VALUES (4, 3, 5);
INSERT INTO item VALUES (5, 4, 2);
UPDATE item SET w = w + 1, bin = 3 WHERE id = 1;
UPDATE bin SET id = 9 WHERE id = 4;
DELETE FROM bin WHERE id = 3;
INSERT INTO log(msg) SELECT 'end' || group_concat(COALESCE(bin, '-'), '') FROM (SELECT bin FROM item ORDER BY id);
INSERT INTO log(msg) SELECT 'L' || load FROM bin ORDER BY id;
''',
}


@check('forge-c53')
def _(C):
    a = sql(C['A'], "SELECT group_concat(msg, ' ') FROM (SELECT msg FROM log ORDER BY n)")[0][0]
    return pick(a, *range(len(a.split()) - 7, len(a.split()) + 1))


# ---- forge-c54: pick-the-correct-query
CODE['forge-c54'] = {
    'A': r'''CREATE TABLE cust(id INTEGER PRIMARY KEY);
CREATE TABLE ord(id INTEGER PRIMARY KEY, cust INTEGER NOT NULL, ts INTEGER NOT NULL, status TEXT, price INTEGER);
''',
    'B': r'''-- A
SELECT c.id, o.price FROM cust c LEFT JOIN ord o ON o.cust = c.id AND o.status = 'paid'
 AND NOT EXISTS (SELECT 1 FROM ord x WHERE x.cust = c.id AND x.status = 'paid'
                 AND (x.ts > o.ts OR x.id > o.id));

-- B
SELECT id, price FROM (
  SELECT c.id, o.price, ROW_NUMBER() OVER (PARTITION BY c.id ORDER BY o.ts DESC, o.id DESC) AS rn
  FROM cust c LEFT JOIN ord o ON o.cust = c.id
  WHERE o.status = 'paid' OR o.id IS NULL)
WHERE rn = 1;

-- C
SELECT c.id, (SELECT o.price FROM ord o WHERE o.cust = c.id
              ORDER BY o.status IS 'paid' DESC, o.ts DESC, o.id DESC LIMIT 1) AS price
FROM cust c;

-- D
SELECT c.id, o.price FROM cust c LEFT JOIN ord o ON o.id =
 (SELECT x.id FROM ord x WHERE x.cust = c.id AND x.status = 'paid'
  AND NOT EXISTS (SELECT 1 FROM ord y WHERE y.cust = x.cust AND y.status = x.status
                  AND (y.ts, y.id) > (x.ts, x.id)));
''',
}


@check('forge-c54')
def _(C):
    qs = re.split(r'(?m)^-- ([A-D])\n', C['B'])[1:]
    con = sql(C['A'] + 'INSERT INTO cust VALUES (1),(2);')
    ok = {k: True for k in qs[::2]}
    opts = [(1, t, s, p) for t in (1, 2) for s in ('paid', 'new', None) for p in (5, None)] + [(2, 1, 'paid', 9)]
    for n in range(4):
        for rows in itertools.product(opts, repeat=n):
            if n == 3 and any(r[2] is None for r in rows):
                continue
            con.execute('DELETE FROM ord')
            rows = [(i + 1, r[0], r[1], r[2], r[3] and r[3] + i) for i, r in enumerate(rows)]
            con.executemany('INSERT INTO ord VALUES (?,?,?,?,?)', rows)
            want = []
            for c in (1, 2):
                paid = [r for r in rows if r[1] == c and r[3] == 'paid']
                want.append((c, max(paid, key=lambda r: (r[2], r[0]))[4] if paid else None))
            for k, q in zip(qs[::2], qs[1::2]):
                if ok[k] and sorted(con.execute(q).fetchall(), key=str) != want:
                    ok[k] = False
    return one(ok)


# ---- forge-c55: upsert-and-conflicts
CODE['forge-c55'] = {
    'A': r'''CREATE TABLE stock(
  sku TEXT PRIMARY KEY,
  slot INT UNIQUE,
  qty INT NOT NULL DEFAULT 1 CHECK (qty >= 0),
  rev INT DEFAULT 0,
  note TEXT GENERATED ALWAYS AS (sku || slot || CASE WHEN qty > 9 THEN '+' ELSE '' END) VIRTUAL
) WITHOUT ROWID;
INSERT INTO stock(sku, slot, qty) VALUES ('a', 1, 5), ('b', 2, 0), ('c', NULL, 12), ('d', 4, 3);

INSERT INTO stock(sku, slot, qty) VALUES ('a', 9, 4), ('e', 2, 7), ('a', 3, 1), ('f', NULL, 2), ('g', 4, 1)
  ON CONFLICT(sku) DO UPDATE SET qty = qty + excluded.qty, rev = rev + 1, slot = excluded.slot WHERE excluded.qty > rev
  ON CONFLICT(slot) DO UPDATE SET qty = excluded.qty * 2, slot = slot + 10
  RETURNING sku;

INSERT INTO stock(sku, slot, qty) SELECT sku, slot + 1, qty - 4 FROM stock WHERE slot IS NOT NULL ORDER BY sku DESC
  ON CONFLICT DO UPDATE SET qty = excluded.qty, rev = 50
  RETURNING qty;

INSERT INTO stock(sku, slot) SELECT 'g' || value, value FROM json_each('[4, 12, 7, 4]') WHERE true
  ON CONFLICT(slot) DO UPDATE SET rev = rev + 7, qty = max(qty, excluded.qty + length(excluded.sku))
  ON CONFLICT DO NOTHING
  RETURNING sku;
''',
}


@check('forge-c55')
def _(C):
    parts = C['A'].strip().split('\n\n')
    con = sql(parts[0])
    fails = []
    for p in parts[1:]:
        try:
            con.execute(p).fetchall()
            fails.append(0)
        except sqlite3.Error as e:
            fails.append(str(e))
    assert sum(map(bool, fails)) == 1 and 'constraint' in ''.join(map(str, fails)), fails
    r = [list(r) for r in con.execute('SELECT sku, qty, rev, note FROM stock ORDER BY sku')]
    return [len(r), sum(x[1] for x in r), sum(x[2] for x in r), [x[3] for x in r if x[3] is not None]]


# ---- forge-c56: gaps-and-islands
CODE['forge-c56'] = {
    'A': r'''INSERT INTO ping(dev, t, up) VALUES
('p', 3, 1), ('p', 10, 0), ('p', 12, 0), ('p', 15, 1), ('p', 17, 0), ('p', 18, 1), ('p', 21, 0), ('p', 24, 1),
('p', 55, 0), ('p', 58, 1), ('p', 59, 0),
('q', 0, 0), ('q', 2, 1), ('q', 4, 1), ('q', 5, 0), ('q', 6, 1), ('q', 30, 0), ('q', 33, 1), ('q', 35, 1), ('q', 36, 0), ('q', 37, 1),
('q', 40, 0), ('q', 41, 1), ('q', 43, 0), ('q', 44, 1),
('r', 7, 0), ('r', 9, 1), ('r', 11, 0), ('r', 12, 1), ('r', 14, 0), ('r', 15, 1), ('r', 56, 0);
''',
    '_Q': r'''WITH ch AS (SELECT dev, t, up, LAG(up) OVER (PARTITION BY dev ORDER BY t) p FROM ping),
     st AS (SELECT dev, t, up, LEAD(t, 1, 60) OVER (PARTITION BY dev ORDER BY t) e FROM ch WHERE p IS NULL OR p <> up),
     dn AS (SELECT dev, t, e, t - LAG(e) OVER (PARTITION BY dev ORDER BY t) AS gap FROM st WHERE up = 0),
     gr AS (SELECT dev, t, e, SUM(gap IS NULL OR gap >= 3) OVER (PARTITION BY dev ORDER BY t) g FROM dn)
SELECT dev, MIN(t), MAX(e) FROM gr GROUP BY dev, g HAVING MAX(e) - MIN(t) >= 4 ORDER BY dev, MIN(t)
''',
}


@check('forge-c56')
def _(C):
    con = sql('CREATE TABLE ping(dev TEXT, t INT, up INT);' + C['A'])
    r = [list(x) for x in con.execute(C['_Q'])]
    out = []
    for dev in 'pqr':
        ev = con.execute('SELECT t, up FROM ping WHERE dev = ? ORDER BY t', (dev,)).fetchall()
        state = []
        for i in range(60):
            past = [u for t, u in ev if t <= i]
            state.append(past[-1] if past else 2)
        # fill short recoveries that lie between two down minutes
        for i in range(60):
            if state[i] == 1 and i and state[i - 1] == 0:
                j = i
                while j < 60 and state[j] == 1:
                    j += 1
                if j < 60 and j - i < 3:
                    state[i:j] = [0] * (j - i)
        i = 0
        for k, g in itertools.groupby(state):
            n = len(list(g))
            if k == 0 and n >= 4:
                out.append([dev, i, i + n])
            i += n
    assert out == r, (out, r)
    return ' '.join('%s:%d-%d' % tuple(x) for x in r)


# ---- forge-c57: affinity-and-collation
CODE['forge-c57'] = {
    'A': r'''CREATE TABLE z(i INTEGER, r REAL, t TEXT COLLATE NOCASE, n NUMERIC, b BLOB);
INSERT INTO z VALUES ('12', '3', 07, '1e2', '5'), ('0x1A', 2, 'Abc', '7.50', 5), (3.0, '4x', 'aBC', ' 8 ', x'35'), (2.5, 1, 1.0, 'nan', 5.0);
''',
    'B': r'''1. SELECT group_concat(typeof(n), ',') FROM z;
2. SELECT COUNT(*) FROM z WHERE b = 5;
3. SELECT COUNT(DISTINCT t) + 10 * COUNT(DISTINCT b) + 100 * COUNT(DISTINCT t || '') FROM z;
4. SELECT group_concat(t, '/') FROM (SELECT t FROM z ORDER BY i DESC);
5. SELECT SUM(t < 5) FROM z;
6. SELECT SUM(i > '3') + 10 * SUM(+i > '3') FROM z;
7. SELECT MAX(r) || MIN(n) FROM z;
8. SELECT 7 / 2 || '' || 7 / 2.0 || '7' + 1;
9. SELECT CAST('12abc' AS INT) + '3.5xyz' + ('a' < 1) + (NULL IS NOT 1);
''',
}


@check('forge-c57')
def _(C):
    con = sql(C['A'])
    out = [con.execute(l.split('. ', 1)[1]).fetchone()[0] for l in C['B'].strip().split('\n')]
    assert len(out) == 9
    return out


# ---- forge-c58: smallest-breaking-rows
CODE['forge-c58'] = {
    'A': r'''CREATE TABLE s(g INT, x INT);
''',
    'B': r'''SELECT DISTINCT g FROM s AS o
WHERE x > 0 AND x >= (SELECT MAX(x) FROM s WHERE g = o.g);
''',
    'C': r'''SELECT g FROM s GROUP BY g
HAVING COUNT(*) FILTER (WHERE x = 0) < COUNT(x) AND SUM(x) > COUNT(*) - 1;
''',
}


@check('forge-c58')
def _(C):
    con = sql(C['A'])
    cells = [(g, x) for g in (1, 2) for x in (None, 0, 1, 2)]
    hits = {}
    for m in range(256):
        rows = [c for i, c in enumerate(cells) if m >> i & 1]
        con.execute('DELETE FROM s')
        con.executemany('INSERT INTO s VALUES (?,?)', rows)
        a = sorted(con.execute(C['B']).fetchall())
        b = sorted(con.execute(C['C']).fetchall())
        # check both by hand-written rules
        ra, rb = [], []
        for g in (1, 2):
            xs = [x for h, x in rows if h == g]
            v = [x for x in xs if x is not None]
            if v and max(v) > 0:
                ra.append((g,))
            if xs and v.count(0) < len(v) and sum(v) > len(xs) - 1:
                rb.append((g,))
        assert a == ra and b == rb
        if a != b:
            hits.setdefault(len(rows), []).append(rows)
    k = min(hits)
    return [k, len(hits[k]), sum(map(len, hits.values()))]


# ---- forge-c59: which-statements-fail
CODE['forge-c59'] = {
    'A': r''' 1| PRAGMA foreign_keys = ON;
 2| CREATE TABLE u(id INTEGER PRIMARY KEY, mail TEXT, gone INT, CHECK (length(mail) > 2));
 3| CREATE UNIQUE INDEX um ON u(lower(mail)) WHERE gone IS NULL;
 4| CREATE TABLE r(a INT, b INT, u INT REFERENCES u, PRIMARY KEY (a, b), UNIQUE (b, u));
 5| INSERT INTO u VALUES (1, 'ann', NULL), (2, 'Ann', 0), (3, NULL, NULL);
 6| INSERT INTO u VALUES (NULL, 'ANN', 1), (NULL, NULL, NULL);
 7| UPDATE u SET gone = NULL WHERE id = 2;
 8| INSERT INTO u(mail) VALUES ('bo');
 9| INSERT INTO r VALUES (1, 1, 1), (1, NULL, 1), (1, NULL, 1);
10| INSERT INTO r VALUES (2, 1, NULL), (3, 1, NULL);
11| INSERT INTO r VALUES (4, 1, 1);
12| DELETE FROM u WHERE id = 1;
13| UPDATE r SET u = 5 WHERE u = 1 AND b IS NULL;
14| UPDATE r SET u = 2 WHERE u = 1;
15| UPDATE u SET id = id + 10 WHERE id >= 3;
16| DELETE FROM u WHERE id = 1;
17| UPDATE u SET gone = NULL, mail = 'cat' WHERE id = 2;
18| INSERT INTO u VALUES (9, 'CAT', NULL) ON CONFLICT(id) DO NOTHING;
19| INSERT OR REPLACE INTO u VALUES (2, 'dog', 5);
20| INSERT INTO r(a, b, u) VALUES (7, 7, '2');
21| INSERT INTO r(a, b, u) SELECT a + 6, b + 6, u FROM r WHERE b = 1;
22| CREATE UNIQUE INDEX ru ON r(u) WHERE b > 1;
23| ALTER TABLE u DROP COLUMN gone;
24| DROP TABLE u;
''',
}


@check('forge-c59')
def _(C):
    con = sqlite3.connect(':memory:', isolation_level=None)
    bad = []
    for i, l in enumerate(numbered(C['A']).strip().split('\n'), 1):
        try:
            con.execute(l)
        except sqlite3.Error:
            bad.append(i)
    return bad


# ---- forge-c60: bill-of-materials-change
CODE['forge-c60'] = {
    'A': r'''CREATE TABLE bom(parent TEXT, part TEXT, qty INT);
INSERT INTO bom VALUES
 ('robot','arm',2),('robot','base',1),('robot','screw',9),
 ('arm','joint',3),('arm','motor',1),('arm','plate',6),
 ('joint','motor',1),('joint','screw',4),('joint','ring',5),
 ('base','motor',2),('base','plate',11),('base','joint',1),
 ('motor','coil',10),('motor','screw',2),('motor','ring',1),
 ('plate','sheet',1),('ring','sheet',1),('ring','screw',0);
''',
    'B': r'''WITH RECURSIVE need(part, n) AS (
  SELECT 'robot', 1
  UNION ALL
  SELECT bom.part, need.n * bom.qty FROM need JOIN bom ON bom.parent = need.part
)
SELECT part, SUM(n) FROM need
WHERE part NOT IN (SELECT parent FROM bom)
GROUP BY part ORDER BY part;
''',
}


@check('forge-c60')
def _(C):
    q = swap(C['B'], 'need.n * bom.qty', 'need.n * (bom.qty + CASE WHEN bom.qty > 4 THEN (bom.qty + 4) / 5 ELSE 0 END)')
    q = swap(q, 'bom.parent = need.part', "bom.parent = need.part AND need.part <> 'motor'")
    q = swap(q, 'WHERE part NOT IN (SELECT parent FROM bom)', "WHERE part = 'motor' OR part NOT IN (SELECT parent FROM bom)")
    r = sql(C['A'], q)
    bom = {}
    for p, c, n in sql(C['A'], 'SELECT * FROM bom'):
        bom.setdefault(p, []).append((c, n + (-(-n // 5) if n > 4 else 0)))
    bom.pop('motor')
    got = {}
    def walk(p, n):
        if p in bom:
            for c, k in bom[p]:
                walk(c, n * k)
        else:
            got[p] = got.get(p, 0) + n
    walk('robot', 1)
    assert r == [[k, got[k]] for k in sorted(got)]
    return r


def same(a, b):
    return type(a) is type(b) and json.dumps(a, sort_keys=True) == json.dumps(b, sort_keys=True)


def main():
    only = [a for a in sys.argv[1:] if a != '--dump']
    if '--dump' in sys.argv:
        out = {}
        for k, fn in CHECKS.items():
            if not only or k in only:
                try:
                    out[k] = json.loads(json.dumps(fn(CODE[k])))
                except Exception as e:
                    print('FAILED', k, type(e).__name__, e, file=sys.stderr)
        print(json.dumps(out))
        return 0
    here = os.path.dirname(os.path.abspath(__file__))
    cases = {c['id']: c for c in json.load(open(os.path.join(here, 'code.json'), encoding='utf-8'))}
    bad = []
    if set(cases) != set(CHECKS):
        bad.append('ids differ')
    for k, fn in CHECKS.items():
        try:
            got = json.loads(json.dumps(fn(CODE[k])))
            if not same(got, cases[k]['expect']):
                bad.append('%s: got %r, file has %r' % (k, got, cases[k]['expect']))
            for name, text in CODE[k].items():
                if not name.startswith('_') and text.strip('\n') not in cases[k]['prompt']:
                    bad.append('%s: block %s is not in the prompt' % (k, name))
        except Exception as e:
            bad.append('%s: %s %s' % (k, type(e).__name__, e))
    if bad:
        print('\n'.join(bad))
        return 1
    print('OK %d code questions verified' % len(CHECKS))
    return 0


if __name__ == '__main__':
    sys.exit(main())
