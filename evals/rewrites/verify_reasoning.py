#!/usr/bin/env python3
"""Independent recomputation of the 40 answers in reasoning.json.

Every answer is derived here by brute force or exact arithmetic, with a
uniqueness check where the reply names a particular solution.  List-like data
(roads, durations, parcels) is parsed out of the prompt text itself; other
parameters are stated here and asserted to appear in the prompt.
Run:  python3 verify_reasoning.py
"""
import datetime
import itertools
import json
import os
import re
import sys
from collections import deque
from fractions import Fraction as F

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = json.load(open(os.path.join(HERE, "reasoning.json")))
PROMPT = {int(d["id"][-2:]): d["prompt"] for d in DATA}


def need(n, *parts):
    """Assert that each parameter string really occurs in prompt n."""
    for p in parts:
        assert p in PROMPT[n], "prompt %d lacks %r" % (n, p)


def hhmm(minutes):
    assert minutes == int(minutes)
    minutes = int(minutes)
    return "%02d:%02d" % (minutes // 60 % 24, minutes % 60)


def one(seq):
    seq = list(seq)
    assert len(seq) == 1, "expected exactly one solution, got %d" % len(seq)
    return seq[0]


# ---------------------------------------------------------------- 1..10
def q1():
    need(1, "140 seats", "$11", "$7", "$4", "$1230", "eight fewer than three times")
    s = one((a, c, g) for a in range(141) for c in range(141 - a) for g in [140 - a - c]
            if 11 * a + 7 * c + 4 * g == 1230 and c == 3 * g - 8)
    return {"stalls": s[0], "circle": s[1], "gallery": s[2]}


def q2():
    need(2, "Forty parcels", "2 kg, 5 kg or 13 kg", "196 kg", "13 kg parcels outnumber the 5 kg")
    sols = [(a, b, c) for a in range(1, 41) for b in range(1, 41) for c in [40 - a - b]
            if c >= 1 and 2 * a + 5 * b + 13 * c == 196 and c > b]
    return str(one({s[0] for s in sols}))


def q3():
    need(3, "10 hours", "15 hours", "12 hours", "05:30", "06:15", "06:45", "07:15")
    level, t = F(0), 5 * 60 + 30
    while True:  # one-minute exact steps
        rate = F(1, 10 * 60)
        if t >= 6 * 60 + 15:
            rate += F(1, 15 * 60)
        if 6 * 60 + 45 <= t < 7 * 60 + 15:
            rate -= F(1, 12 * 60)
        if level + rate >= 1:
            return hhmm(t + (1 - level) / rate)
        level += rate
        t += 1


def q4():
    need(4, "14 hours", "21 hours", "Finn 6 hours", "06:30", "07:15", "08:15", "08:45", "09:05")
    done, t = F(0), 6 * 60 + 30
    while True:
        rate = F(0)
        if t < 8 * 60 + 15 or t >= 8 * 60 + 45:
            rate += F(1, 14 * 60)     # Dara
        if t < 8 * 60 + 15 or t >= 9 * 60 + 5:
            rate += F(1, 21 * 60)     # Emil
        if t < 7 * 60 + 15:
            rate += F(1, 6 * 60)      # Finn
        if rate and done + rate >= 1:
            return hhmm(t + (1 - done) / rate)
        done += rate
        t += 1


def q5():
    need(5, "4 hours behind those in Harlow Bay", "8 hours ahead of those in Sennick", "23:15 on Tuesday",
         "7 hours 35 minutes", "3 hours 50 minutes", "9 hours 45 minutes")
    days = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
    t = 1 * 1440 + 23 * 60 + 15                    # Harlow Bay local, minutes from Monday 00:00
    t += 7 * 60 + 35 + 3 * 60 + 50 + 9 * 60 + 45   # elapsed
    t += (-4 + 8) * 60                             # Harlow Bay -> Sennick -> Marrow clocks
    return "%s %s" % (days[t // 1440 % 7], hhmm(t % 1440))


def q6():
    need(6, "05:00", "gaining exactly 4 minutes", "losing exactly 6 minutes", "13:00", "21:00")
    fast, slow, start = F(64, 60), F(54, 60), 5 * 60
    real_reset = start + (13 * 60 - start) / fast
    real_end = start + (21 * 60 - start) / fast
    return hhmm(real_reset + (real_end - real_reset) * slow)


def q7():
    need(7, "second Saturday of August", "1 January 2031 is a Wednesday", "2032")
    names = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
    wd = names.index("Wednesday")                  # 1 Jan 2031
    wd = (wd + 365) % 7                            # 1 Jan 2032 (2031 is not a leap year)
    months = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]   # 2032 leap
    wd_aug1 = (wd + sum(months[:7])) % 7
    sats = [d for d in range(1, 32) if (wd_aug1 + d - 1) % 7 == names.index("Saturday")]
    ans = datetime.date(2032, 8, sats[1])
    assert datetime.date(2031, 1, 1).weekday() == 2 and ans.weekday() == 5
    return ans.isoformat()


def q8():
    need(8, "24 December, 31 December and 3 January", "Thursday 16 December 2027", "10th working day")
    d = datetime.date(2027, 12, 16)
    assert d.weekday() == 3
    left = 10
    while left:
        d += datetime.timedelta(days=1)
        if d.weekday() < 5 and (d.month, d.day) not in {(12, 24), (12, 31), (1, 3)}:
            left -= 1
    return d.isoformat()


def q9():
    need(9, "60% more", "reduced by 15%", "20% off", "5% sales tax", "$199.92")
    k = F(160, 100) * F(85, 100) * F(80, 100) * F(105, 100)
    return str(one(c for c in range(1, 100001) if c * k == F(19992, 100)))


def q10():
    need(10, "60 litres", "20% cordial", "18 litres", "70% cordial", "12 litres")
    cordial = F(60) * F(20, 100)
    cordial = cordial - 18 * cordial / 60 + 18 * F(70, 100)
    cordial = cordial - 12 * cordial / 60
    pct = cordial / 60 * 100
    assert pct.denominator == 1
    return str(pct.numerator)


# ---------------------------------------------------------------- 11..15
def q11():
    people = ["Tessa", "Ulrich", "Vera", "Wim", "Yara"]
    inst = ["flute", "cello", "drums", "harp", "banjo"]
    drink = ["tea", "cocoa", "cider", "milk", "juice"]
    need(11, *people + inst + drink)
    sols = []
    for pi in itertools.permutations(inst):
        I = dict(zip(people, pi))
        for pd in itertools.permutations(drink):
            D = dict(zip(people, pd))
            by_i = {I[p]: D[p] for p in people}     # instrument -> drink
            by_d = {D[p]: I[p] for p in people}     # drink -> instrument
            if (D["Vera"] == "milk"
                    and by_i["drums"] == "tea"
                    and by_d["cider"] == "harp"
                    and I["Tessa"] not in ("flute", "drums")
                    and I["Wim"] != "harp" and D["Wim"] != "tea"
                    and I["Yara"] != "harp" and D["Yara"] not in ("tea", "cocoa")
                    and by_d["cocoa"] not in ("cello", "flute")
                    and by_i["flute"] != "juice"):
                sols.append((I, D))
    return one(sols)[0]


def q12():
    people = ["Greta", "Hugo", "Inez", "Jonas", "Kira"]
    goods = ["honey", "candles", "pottery", "wool", "spices"]
    need(12, *people + goods[:3] + ["wool", "spices", "candle"])
    sols = []
    for pp in itertools.permutations(range(1, 6)):
        P = dict(zip(people, pp))
        for pg in itertools.permutations(range(1, 6)):
            G = dict(zip(goods, pg))
            if (G["honey"] == 2
                    and P["Hugo"] == G["pottery"] + 1
                    and P["Inez"] > P["Hugo"]
                    and P["Jonas"] + P["Hugo"] == 5
                    and P["Kira"] % 2 == 1
                    and abs(G["wool"] - G["candles"]) == 3
                    and abs(G["wool"] - P["Greta"]) == 1):
                sols.append((P, G))
    P = one(sols)[0]
    return sorted(people, key=P.get)


def q13():
    riders = ["Lars", "Mona", "Nico", "Opal", "Pete", "Rosa", "Stan"]
    need(13, *riders)
    sols = []
    for perm in itertools.permutations(riders):
        pos = {r: i for i, r in enumerate(perm)}
        if (pos["Rosa"] < pos["Lars"] < pos["Stan"] < pos["Pete"]
                and pos["Opal"] == pos["Pete"] + 1
                and abs(pos["Nico"] - pos["Stan"]) == 2
                and abs(pos["Lars"] - pos["Pete"]) == 3):
            sols.append(list(perm))
    return one(sols)


def q14():
    g = ["Kofi", "Liv", "Milo", "Nadia", "Oskar", "Petra"]
    need(14, *g)
    sols = []
    for bits in itertools.product([True, False], repeat=6):   # True = truth-teller
        t = dict(zip(g, bits))
        said = {
            "Kofi": t["Oskar"],
            "Liv": list(bits).count(False) == 4,
            "Milo": t["Nadia"] and not t["Liv"],
            "Nadia": t["Liv"] == t["Petra"],
            "Oskar": t["Petra"],
            "Petra": not t["Nadia"],
        }
        if all(said[x] == t[x] for x in g):
            sols.append(sorted(x for x in g if not t[x]))
    return one(sols)


def q15():
    h = ["Agnes", "Boris", "Carla", "Deepak", "Enid", "Faisal"]
    need(15, *h)
    sols = []
    for c in h:
        said = [c in ("Boris", "Faisal"), c in ("Deepak", "Faisal"), c == "Deepak",
                c != "Deepak", c in ("Boris", "Carla", "Deepak"), c != "Agnes"]
        if sum(said) == 1:
            sols.append(c)
    return one(sols)


# ---------------------------------------------------------------- 16..19
def parse_edges(n):
    e = {(a, b): int(w) for a, b, w in re.findall(r"([A-Z][a-z]+)-([A-Z][a-z]+) (\d+)", PROMPT[n])}
    return e


def all_simple_paths(edges, s, t):
    adj = {}
    for (a, b), w in edges.items():
        adj.setdefault(a, []).append((b, w))
        adj.setdefault(b, []).append((a, w))
    out = []

    def rec(u, seen, cost):
        if u == t:
            out.append(cost)
            return
        for v, w in adj.get(u, []):
            if v not in seen:
                rec(v, seen | {v}, cost + w)
    rec(s, {s}, 0)
    return out


def q16():
    e = parse_edges(16)
    assert len(e) == 11 and len({x for k in e for x in k}) == 7
    need(16, "from Penn to Wick", "Salt-Thorpe lane is flooded")
    closed = {k: v for k, v in e.items() if k != ("Salt", "Thorpe")}
    assert len(closed) == 10
    return {"normal": min(all_simple_paths(e, "Penn", "Wick")),
            "flooded": min(all_simple_paths(closed, "Penn", "Wick"))}


def parse_durations(n, letters):
    seg = re.search(r":((?: [A-Z] \d+,?)+)\.", PROMPT[n]).group(1)
    d = {a: int(b) for a, b in re.findall(r"([A-Z]) (\d+)", seg)}
    assert sorted(d) == sorted(letters), d
    return d


def parse_deps(n, verb):
    deps = {}
    for t, rest in re.findall(r"\b([A-Z]) %s ([A-Z](?: and [A-Z])?)[;.]" % verb, PROMPT[n]):
        deps[t] = rest.split(" and ")
    return deps


def project_length(dur, deps):
    memo = {}

    def fin(t):
        if t not in memo:
            memo[t] = dur[t] + max([fin(d) for d in deps.get(t, [])], default=0)
        return memo[t]
    return max(fin(t) for t in dur)


def q17():
    dur = parse_durations(17, "JKLMNPQR")
    deps = parse_deps(17, "relies on")
    assert deps == {"L": ["J"], "M": ["J", "K"], "N": ["K"], "P": ["L", "M"], "Q": ["M", "N"], "R": ["P", "Q"]}, deps
    need(17, "job M by itself")
    base = project_length(dur, deps)
    slack = 0
    while project_length(dict(dur, M=dur["M"] + slack + 1), deps) == base:
        slack += 1
    return {"weeks": base, "slack": slack}


def two_worker_list_schedules(dur, deps):
    """Serial schedule generation over every precedence-feasible order (all active schedules)."""
    tasks = list(dur)
    best = None
    for order in itertools.permutations(tasks):
        pos = {t: i for i, t in enumerate(order)}
        if any(pos[d] > pos[t] for t in tasks for d in deps.get(t, [])):
            continue
        st = {}
        for t in order:
            est = max([st[d] + dur[d] for d in deps.get(t, [])], default=0)
            for s in sorted({est} | {st[x] + dur[x] for x in st if st[x] + dur[x] > est}):
                marks = [s] + [st[x] for x in st if s < st[x] < s + dur[t]]
                if all(sum(1 for x in st if st[x] <= m < st[x] + dur[x]) < 2 for m in marks):
                    st[t] = s
                    break
        span = max(st[t] + dur[t] for t in tasks)
        best = span if best is None else min(best, span)
    return best


def two_worker_state_search(dur, deps):
    """Second exact method: at each event time start any subset of ready jobs on free fitters."""
    tasks = sorted(dur)
    best = [sum(dur.values())]
    seen = {}

    def rec(time, done, running):  # running: tuple of (finish, task)
        if len(done) == len(tasks):
            best[0] = min(best[0], time)
            return
        if time >= best[0]:
            return
        key = (done, running)
        if seen.get(key, 10 ** 9) <= time:
            return
        seen[key] = time
        busy = {t for _, t in running}
        ready = [t for t in tasks if t not in done and t not in busy
                 and all(d in done for d in deps.get(t, []))]
        free = 2 - len(running)
        for k in range(min(free, len(ready)), -1, -1):
            for pick in itertools.combinations(ready, k):
                run2 = tuple(sorted(running + tuple((time + dur[t], t) for t in pick)))
                if not run2:
                    continue
                nxt = run2[0][0]
                finished = frozenset(t for f, t in run2 if f == nxt)
                rec(nxt, done | finished, tuple(x for x in run2 if x[0] != nxt))
    rec(0, frozenset(), ())
    return best[0]


def q18():
    dur = parse_durations(18, "KLMNPRST")
    deps = parse_deps(18, "needs")
    assert deps == {"M": ["L"], "N": ["K", "L"], "P": ["K", "M"], "R": ["L"], "S": ["N", "R"], "T": ["L"]}, deps
    need(18, "two fitters")
    a = two_worker_list_schedules(dur, deps)
    b = two_worker_state_search(dur, deps)
    assert a == b, (a, b)
    assert a >= max(project_length(dur, deps), -(-sum(dur.values()) // 2))
    return str(a)


def q19():
    e = parse_edges(19)
    nodes = sorted({x for k in e for x in k})
    assert len(e) == 12 and len(nodes) == 8
    need(19, "Lark-Osprey path be built")
    forced = ("Lark", "Osprey")
    others = [k for k in e if k != forced]
    best = None
    for mask in range(1 << len(others)):
        chosen = [forced] + [others[i] for i in range(len(others)) if mask >> i & 1]
        comp = {n: n for n in nodes}

        def find(x):
            while comp[x] != x:
                x = comp[x]
            return x
        for a, b in chosen:
            comp[find(a)] = find(b)
        if len({find(n) for n in nodes}) == 1:
            c = sum(e[k] for k in chosen)
            best = c if best is None else min(best, c)
    return str(best)


# ---------------------------------------------------------------- 20..28
def q20():
    need(20, "Eight different", "four portraits, two maps and two sketches")
    items = ["p1", "p2", "p3", "p4", "m1", "m2", "s1", "s2"]
    count = 0
    for perm in itertools.permutations(items):
        pos = {x: i for i, x in enumerate(perm)}
        pp = sorted(pos[x] for x in ("p1", "p2", "p3", "p4"))
        if pp[3] - pp[0] == 3 and abs(pos["m1"] - pos["m2"]) != 1:
            count += 1
    return str(count)


def q21():
    need(21, "1 to 1200", "8, 12 and 18", "multiples of 9")
    return str(sum(1 for n in range(1, 1201) if (n % 8 == 0 or n % 12 == 0 or n % 18 == 0) and n % 9 != 0))


def q22():
    need(22, "more than 1500 but fewer than 2500", "eights, 5", "nines, 2", "seventeens, 6")
    return str(one(n for n in range(1501, 2500) if n % 8 == 5 and n % 9 == 2 and n % 17 == 6))


def q23():
    need(23, "6^95 + 10^95 + 11^95", "divided by 17")
    return str((6 ** 95 + 10 ** 95 + 11 ** 95) % 17)


def q24():
    need(24, "total 21", "third digit is double the first", "last digit is 1 more than the second")
    sols = []
    for n in range(10000):
        s = "%04d" % n
        a, b, c, d = map(int, s)
        if len(set(s)) == 4 and a + b + c + d == 21 and c == 2 * a and d == b + 1:
            sols.append(s)
    return one(sols)


def q25():
    need(25, "31P9Q6", "multiple of 88")
    return one(s for p in "0123456789" for q in "0123456789"
               for s in ["31%s9%s6" % (p, q)] if int(s) % 88 == 0)


def q26():
    need(26, "6 amber", "2 violet", "7 teal", "Three beads")
    beads = ["a"] * 6 + ["v"] * 2 + ["t"] * 7
    draws = list(itertools.combinations(range(len(beads)), 3))
    good = sum(1 for d in draws if len({beads[i] for i in d}) == 2)
    f = F(good, len(draws))
    return "%d/%d" % (f.numerator, f.denominator)


def q27():
    need(27, "Three fair six-sided dice", "is 12", "shows a 3")
    rolls = [r for r in itertools.product(range(1, 7), repeat=3) if sum(r) == 12]
    f = F(sum(1 for r in rolls if 3 in r), len(rolls))
    return "%d/%d" % (f.numerator, f.denominator)


def q28():
    need(28, "are 7 and 2", "half of it", "sum plus 3", "third term 12 and the fourth term 7", "18th term")
    s = [7, 2]
    while len(s) < 18:
        t = s[-1] + s[-2]
        s.append(t // 2 if t % 2 == 0 else t + 3)
    assert s[2] == 12 and s[3] == 7
    return str(s[17])


# ---------------------------------------------------------------- 29..33
def q29():
    seg = re.search(r"weigh ([\d, and]+) kg", PROMPT[29]).group(1)
    w = [int(x) for x in re.findall(r"\d+", seg)]
    assert len(w) == 9
    need(29, "at most 65 kg")
    cap = 65
    for k in range(1, 10):
        for assign in itertools.product(range(k), repeat=len(w)):
            loads = [0] * k
            for wi, b in zip(w, assign):
                loads[b] += wi
            if max(loads) <= cap:
                return str(k)


def q30():
    need(30, "1, 7, 16 and 24 pips", "exactly 85 pips")
    coins = [24, 16, 7, 1]
    sols = []
    for a in range(85 // 24 + 1):
        for b in range(85 // 16 + 1):
            for c in range(85 // 7 + 1):
                rest = 85 - 24 * a - 16 * b - 7 * c
                if rest >= 0:
                    sols.append((a + b + c + rest, [24] * a + [16] * b + [7] * c + [1] * rest))
    fewest = min(n for n, _ in sols)
    return one(s for n, s in sols if n == fewest)


def q31():
    need(31, "175 miles", "50 miles per hour", "20 litres of fuel for every 100 km", "1.50 florins", "16 florins", "1.6 km")
    km = F(175) * F(16, 10)
    total = km / 100 * 20 * F(150, 100) + F(175, 50) * 16
    assert total.denominator == 1
    return str(total.numerator)


def q32():
    need(32, "240 km apart", "08:10", "72 km/h", "72 km out of Holm", "24 minutes", "08:50", "112 km/h")
    t0 = 8 * 60 + 10
    reach_halt = t0 + F(72, 72) * 60

    def slow(t):                                   # km from Holm
        if t <= reach_halt:
            return F(72, 60) * (t - t0)
        if t <= reach_halt + 24:
            return F(72)
        return 72 + F(72, 60) * (t - reach_halt - 24)

    def fast(t):                                   # km from Holm
        return 240 - F(112, 60) * max(0, t - (8 * 60 + 50))
    gap = lambda t: fast(t) - slow(t)
    t = t0
    while gap(t + 1) > 0:                          # gap is non-increasing
        t += 1
    # exact crossing inside minute [t, t+1] (linear there)
    g0, g1 = gap(F(t)), gap(F(t + 1))
    cross = t + g0 / (g0 - g1)
    assert gap(cross) == 0
    return hhmm(cross)


def q33():
    need(33, "7 : 5 : 3", "24 litres of white", "12 litres of grey", "9 litres of blue", "9 : 7 : 6")
    sols = []
    for k1000 in range(1, 200001):                 # start amounts 7k,5k,3k with k in steps of 0.001
        k = F(k1000, 1000)
        w, g, b = 7 * k - 24, 5 * k - 12, 3 * k + 9
        if w > 0 and g > 0 and w * 7 == g * 9 and g * 6 == b * 7:
            sols.append(15 * k)
    total = one(sols)
    assert total.denominator == 1
    return str(total.numerator)


# ---------------------------------------------------------------- 34..40
def q34():
    names = ["Ilse", "Jarek", "Kaya", "Leif", "Maud", "Nadim", "Orla", "Piotr"]
    need(34, *names)
    sols = []
    for perm in itertools.permutations(names[1:]):
        order = ["Ilse"] + list(perm)              # clockwise
        s = {n: i for i, n in enumerate(order)}
        cw = lambda a, b: (s[a] - s[b]) % 8 == 1   # a immediately clockwise from b
        nxt = lambda a, b: (s[a] - s[b]) % 8 in (1, 7)
        if (cw("Leif", "Nadim") and cw("Jarek", "Maud")
                and (s["Piotr"] - s["Leif"]) % 8 == 4
                and not nxt("Leif", "Ilse") and not nxt("Orla", "Ilse") and not nxt("Piotr", "Ilse")
                and not nxt("Orla", "Jarek")):
            sols.append(order)
    return one(sols)


def q35():
    need(35, "06:50", "every 20 minutes", "35 minutes", "07:20", "every 30 minutes", "52 minutes",
         "17 and 47 minutes past", "24 minutes", "7 minutes", "5 minutes", "08:05")
    trams = range(6 * 60 + 50, 24 * 60, 20)
    trains = range(7 * 60 + 20, 24 * 60, 30)
    boats = sorted(h * 60 + m for h in range(24) for m in (17, 47))
    best = None
    for a in trams:
        if a < 8 * 60 + 5:
            continue
        for b in trains:
            if b < a + 35 + 7:
                continue
            for c in boats:
                if c < b + 52 + 5:
                    continue
                best = c + 24 if best is None else min(best, c + 24)
    return hhmm(best)


def q36():
    need(36, "(0,0) to (6,4)", "(3,1), (2,3) and (5,2)")
    blocked = {(3, 1), (2, 3), (5, 2)}
    count = 0
    for ups in itertools.combinations(range(10), 4):
        x = y = 0
        ok = True
        for i in range(10):
            if i in ups:
                y += 1
            else:
                x += 1
            if (x, y) in blocked:
                ok = False
                break
        count += ok and (x, y) == (6, 4)
    return str(count)


def q37():
    need(37, "4000 to 8999", "odd", "no repeated digit", "digit 2")
    return str(sum(1 for n in range(4000, 9000) if n % 2 == 1 and len(set(str(n))) == 4 and "2" in str(n)))


def q38():
    teams = ["Falcons", "Herons", "Otters", "Wolves"]
    need(38, "Falcons had 6 points, Herons 5, Otters 4 and Wolves 1", "between Falcons and Herons")
    target = {"Falcons": 6, "Herons": 5, "Otters": 4, "Wolves": 1}
    games = list(itertools.combinations(teams, 2))
    outcomes = set()
    for res in itertools.product((0, 1, 2), repeat=len(games)):   # 0 first wins, 1 draw, 2 second wins
        pts = dict.fromkeys(teams, 0)
        for (a, b), r in zip(games, res):
            if r == 0:
                pts[a] += 3
            elif r == 2:
                pts[b] += 3
            else:
                pts[a] += 1
                pts[b] += 1
        if pts == target:
            r = res[games.index(("Falcons", "Herons"))]
            outcomes.add(["Falcons", "draw", "Herons"][r])
    return one(outcomes)


def q39():
    need(39, "9 litres", "13 litres", "exactly 3 litres")
    A, B, goal = 9, 13, 3
    dist = {(0, 0): 0}
    q = deque([(0, 0)])
    while q:
        x, y = q.popleft()
        if goal in (x, y):
            return str(dist[(x, y)])
        p, r = min(x, B - y), min(y, A - x)
        for s in [(A, y), (x, B), (0, y), (x, 0), (x - p, y + p), (x + r, y - r)]:
            if s not in dist:
                dist[s] = dist[(x, y)] + 1
                q.append(s)


def q40():
    items = {n: (int(w), int(v)) for n, w, v in
             re.findall(r"([a-z]+), (\d+) kg, worth (\d+)", PROMPT[40])}
    assert len(items) == 8, items
    need(40, "no more than 20 kg")
    scored = []
    names = sorted(items)
    for r in range(len(names) + 1):
        for sub in itertools.combinations(names, r):
            if sum(items[n][0] for n in sub) <= 20:
                scored.append((sum(items[n][1] for n in sub), list(sub)))
    top = max(v for v, _ in scored)
    return one(s for v, s in scored if v == top)


# ---------------------------------------------------------------- driver
SOURCE = os.path.join(HERE, "..", "crucible", "reasoning.json")


def check_layout():
    """Same field layout and grading fields as the matching original (if it is readable here)."""
    if not os.path.exists(SOURCE):
        return
    src = json.load(open(SOURCE))
    assert len(src) == len(DATA)
    for o, v in zip(src, DATA):
        assert list(o) == list(v), (o["id"], list(v))
        assert o["id"].replace("-x", "-v") == v["id"]
        for k in o:
            if k not in ("id", "prompt", "expect"):
                assert o[k] == v[k], (v["id"], k)
        assert type(o["expect"]) is type(v["expect"]), v["id"]
        assert o["prompt"] != v["prompt"]


def main():
    assert len(DATA) == 40
    check_layout()
    ok = 0
    for n, item in enumerate(DATA, 1):
        assert item["id"] == "reason-v%02d" % n, item["id"]
        p = item["prompt"]
        assert len(p) < 1500 and all(ord(ch) < 128 for ch in p), "prompt %d size/ascii" % n
        got = globals()["q%d" % n]()
        exp = item["expect"]
        same = got == exp and type(got) is type(exp)
        ok += same
        print("%s %s computed=%s expect=%s" % ("ok  " if same else "FAIL", item["id"],
                                                 json.dumps(got), json.dumps(exp)))
    print("%d/40 recomputed answers match reasoning.json" % ok)
    return 0 if ok == 40 else 1


if __name__ == "__main__":
    sys.exit(main())
