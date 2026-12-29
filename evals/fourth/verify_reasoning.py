#!/usr/bin/env python3
"""Recompute every expected answer in reasoning.json from data typed in here.

Run from this folder:  python3 verify_reasoning.py
Exits non-zero if any stored answer differs from the recomputed one, if a puzzle
does not have exactly one solution, or if an optimisation question has a tie.
"""
import itertools
import json
import math
import sys
from collections import deque
from fractions import Fraction as F

CASES = {c["id"]: c for c in json.load(open("reasoning.json", encoding="utf-8"))}
RESULT = {}
FAIL = []


def hhmm(minutes):
    minutes = F(minutes)
    assert minutes.denominator == 1, "time is not a whole minute: %s" % minutes
    m = int(minutes)
    return "%02d:%02d" % (m // 60 % 24, m % 60)


def clock(s):
    h, m = s.split(":")
    return int(h) * 60 + int(m)


def answer(n, value, *tokens):
    """Record the recomputed value; tokens are figures that must be in the prompt."""
    cid = "reason-u%02d" % n
    RESULT[cid] = value
    prompt = CASES[cid]["prompt"]
    for t in tokens:
        if str(t) not in prompt:
            FAIL.append("%s: prompt lacks %r" % (cid, t))


def only(solutions, what):
    solutions = list(solutions)
    assert len(solutions) == 1, "%s: %d solutions" % (what, len(solutions))
    return solutions[0]


# u01 three ticket kinds -------------------------------------------------
sols = [(a, b, c) for a in range(161) for b in range(161 - a) for c in [160 - a - b]
        if 13 * a + 8 * b + 5 * c == 1542 and b == 2 * c - 4]
a, b, c = only(sols, "u01")
answer(1, {"standard": a, "student": b, "child": c}, 160, 1542, "$13", "$8", "$5", "4 fewer than double")

# u02 cheeses ------------------------------------------------------------
sols = [(x, y, z) for x in range(1, 43) for y in range(1, 43) for z in [42 - x - y]
        if z >= 1 and 3 * x + 7 * y + 12 * z == 260 and y < z]
answer(2, str(only(sols, "u02")[0]), 42, 260, "3, 7 or 12")

# u03 vat ----------------------------------------------------------------
left, right, waste = F(1, 14), F(1, 6), F(1, 12)          # vats per hour
events = [(clock("06:35"), left), (clock("07:50"), right), (clock("08:30"), -waste), (clock("09:20"), waste)]
level, rate, now = F(0), F(0), events[0][0]
for i, (t, change) in enumerate(events):
    level += rate * F(t - now, 60)
    assert 0 <= level < 1
    now, rate = t, rate + change
answer(3, hhmm(now + (1 - level) / rate * 60), "14 hours", "6 hours", "12 hours", "06:35", "07:50", "08:30", "09:20")

# u04 allotment ----------------------------------------------------------
bao, odette, rustam = F(1, 18), F(1, 12), F(1, 9)
steps = [("07:40", bao + odette + rustam), ("09:00", bao + odette), ("10:25", F(0)), ("11:00", bao), ("11:25", bao + odette)]
done = F(0)
for (t0, r), (t1, _) in zip(steps, steps[1:]):
    done += r * F(clock(t1) - clock(t0), 60)
assert done < 1
answer(4, hhmm(clock("11:25") + (1 - done) / (bao + odette) * 60), "18 hours", "12 hours", "9 hours", "07:40", "09:00", "10:25", "11:00", "11:25")

# u05 flights ------------------------------------------------------------
days = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
t = days.index("Wednesday") * 1440 + clock("18:40")       # Quillon minutes since Monday 00:00
t += 11 * 60 + 15 + 4 * 60 + 20 + 3 * 60 + 50              # flight, layover, flight
t += (-9 - 6) * 60                                         # Quillon -> Brask -> Tamsin Ferry clocks
answer(5, "%s %s" % (days[t // 1440 % 7], hhmm(t % 1440)), "9 hours behind", "6 hours behind", "18:40", "11 hours 15", "4 hours 20", "3 hours 50")

# u06 two clocks ---------------------------------------------------------
fast, slow = F(63, 60), F(56, 60)                          # displayed minutes per real minute
start = clock("07:15")
real_reset = start + (clock("12:30") - start) / fast
real_end = start + (clock("20:54") - start) / fast
answer(6, hhmm(real_reset + (real_end - real_reset) * slow), "3 minutes", "4 minutes", "07:15", "12:30", "20:54")

# u07 third Tuesday of June 2040 ------------------------------------------
wd = days.index("Saturday")                                # 1 January 2039
wd = (wd + 365) % 7                                        # 1 January 2040
wd = (wd + 31 + 29 + 31 + 30 + 31) % 7                     # 1 June 2040 (leap year)
day = 1 + (days.index("Tuesday") - wd) % 7 + 14
import datetime
assert datetime.date(2039, 1, 1).weekday() == days.index("Saturday")
assert datetime.date(2040, 6, day).weekday() == 1 and 15 <= day <= 21
answer(7, "2040-06-%02d" % day, "third Tuesday of June", "1 January 2039 is a Saturday")

# u08 working days -------------------------------------------------------
d = datetime.date(2033, 10, 20)
assert d.weekday() == 3                                    # Thursday
closed = {datetime.date(2033, 10, 28), datetime.date(2033, 11, 1), datetime.date(2033, 11, 11)}
count = 0
while count < 16:
    d += datetime.timedelta(days=1)
    if d.weekday() < 5 and d not in closed:
        count += 1
answer(8, d.isoformat(), "28 October, 1 November and 11 November", "Thursday 20 October 2033", "sixteen open days")

# u09 price chain --------------------------------------------------------
sols = [c for c in range(1, 2000)
        if F(c) * F(165, 100) * F(80, 100) * F(95, 100) * F(110, 100) == F(41382, 100)]
answer(9, str(only(sols, "u09")), "65%", "20%", "5%", "10%", "413.82")

# u10 mixture ------------------------------------------------------------
det = F(72 * 12, 100)
det = det - F(27 * 12, 100) + F(27 * 60, 100)
det = det - 12 * det / 72
pct = det / 72 * 100
assert pct.denominator == 1
answer(10, str(int(pct)), "72 litres", "12%", "27 litres", "60%", "12 litres")

# u11 evening classes ----------------------------------------------------
people = ["Callum", "Ingrid", "Mateo", "Noor", "Zofia"]
classes = ["pottery", "salsa", "coding", "welding", "fencing"]
places = ["library", "mill", "chapel", "depot", "arcade"]
sols = []
for cp in itertools.permutations(classes):
    cls = dict(zip(people, cp))
    for pp in itertools.permutations(places):
        at = dict(zip(people, pp))
        where = {cls[p]: at[p] for p in people}            # class -> building
        if (at["Noor"] == "arcade"
                and where["coding"] == "arcade" and where["pottery"] == "library"
                and at["Ingrid"] not in ("library", "chapel")
                and cls["Callum"] != "salsa"
                and cls["Mateo"] not in ("pottery", "salsa") and at["Mateo"] != "depot"
                and where["welding"] not in ("mill", "chapel")
                and where["fencing"] != "chapel"):
            sols.append(cls)
answer(11, only(sols, "u11"), *people, *classes, *places)

# u12 beach huts ---------------------------------------------------------
owners = ["Anouk", "Bashir", "Elodie", "Gideon", "Marit"]
colours = ["white", "blue", "red", "yellow", "green"]
sols = []
for op in itertools.permutations(range(1, 6)):
    hut = dict(zip(owners, op))
    for cp in itertools.permutations(range(1, 6)):
        col = dict(zip(colours, cp))
        if (col["red"] == 3
                and col["blue"] == hut["Elodie"] + 1
                and abs(hut["Elodie"] - col["yellow"]) == 3
                and col["white"] < col["yellow"]
                and abs(hut["Gideon"] - col["blue"]) == 1
                and hut["Anouk"] == hut["Bashir"] + 1):
            sols.append(sorted(owners, key=hut.get))
answer(12, only(sols, "u12"), *owners, *colours)

# u13 handing-in order ---------------------------------------------------
pupils = ["Aziz", "Carys", "Dmitri", "Hattie", "Lorcan", "Petra", "Yusra"]
sols = []
for perm in itertools.permutations(pupils):
    at = {p: i + 1 for i, p in enumerate(perm)}
    if (at["Hattie"] == at["Aziz"] + 1
            and abs(at["Hattie"] - at["Lorcan"]) == 4
            and abs(at["Carys"] - at["Dmitri"]) == 3
            and at["Petra"] >= 5 and at["Petra"] < at["Carys"]):
        sols.append(list(perm))
answer(13, only(sols, "u13"), *pupils, "Exactly three", "Exactly two", "last three")

# u14 truthful and liars -------------------------------------------------
names = ["Bruno", "Celia", "Dag", "Elif", "Farid", "Greta"]
sols = []
for bits in itertools.product([True, False], repeat=6):
    T = dict(zip(names, bits))                             # True = truthful
    liars = bits.count(False)
    claim = {
        "Bruno": liars == 3,
        "Celia": T["Dag"] == T["Elif"],
        "Dag": not T["Elif"] and not T["Greta"],
        "Elif": not T["Celia"],
        "Farid": not T["Bruno"] or not T["Celia"],
        "Greta": T["Bruno"] and not T["Celia"],
    }
    if all(claim[n] == T[n] for n in names):
        sols.append(sorted(n for n in names if not T[n]))
answer(14, only(sols, "u14"), *names, "exactly three")

# u15 raffle ticket ------------------------------------------------------
names = ["Hugh", "Imani", "Joaquin", "Kasia", "Leopold", "Mei"]
remarks = {
    "Hugh": lambda w: w in ("Imani", "Joaquin", "Kasia"),
    "Imani": lambda w: w in ("Kasia", "Mei"),
    "Joaquin": lambda w: w != "Joaquin",
    "Kasia": lambda w: w != "Hugh",
    "Leopold": lambda w: w in ("Joaquin", "Kasia"),
    "Mei": lambda w: w == "Joaquin",
}
answer(15, only([w for w in names if sum(r(w) for r in remarks.values()) == 1], "u15"), *names)

# u16 metro --------------------------------------------------------------
sections = {("Kelso", "Lund"): 15, ("Kelso", "Nairn"): 17, ("Lund", "Orme"): 5, ("Lund", "Shaw"): 9,
            ("Nairn", "Orme"): 7, ("Nairn", "Shaw"): 4, ("Orme", "Tibb"): 10, ("Shaw", "Tibb"): 6,
            ("Shaw", "Varna"): 12, ("Shaw", "Yew"): 19, ("Tibb", "Varna"): 4, ("Tibb", "Yew"): 14,
            ("Varna", "Yew"): 6}


def shortest(edges, src, dst):
    nodes = {x for e in edges for x in e}
    dist = {v: math.inf for v in nodes}
    dist[src] = 0
    for _ in nodes:                                        # Bellman-Ford
        for (u, v), w in edges.items():
            dist[v] = min(dist[v], dist[u] + w)
            dist[u] = min(dist[u], dist[v] + w)
    return dist[dst]


full = shortest(sections, "Kelso", "Yew")
shut = shortest({e: w for e, w in sections.items() if e != ("Nairn", "Shaw")}, "Kelso", "Yew")
import re
listed = {}
for line in CASES["reason-u16"]["prompt"].splitlines():
    m = re.match(r"From (\w+): (.*)\.$", line)
    if m:
        for v, w in re.findall(r"to (\w+) (\d+)", m.group(2)):
            listed[(m.group(1), v)] = int(w)
assert listed == sections, "u16: the prompt's list differs from the data typed here"
answer(16, {"full": full, "repairs": shut}, "Kelso to Yew", "between Nairn and Shaw")

# u17 stage crew ---------------------------------------------------------
jobs = {"truss": (5, []), "cabling": (3, []), "lights": (4, ["truss", "cabling"]),
        "speakers": (2, ["truss", "cabling"]), "drapes": (6, ["truss"]), "focusing": (7, ["lights"]),
        "tuning": (9, ["speakers"]), "backdrop": (4, ["drapes", "focusing"]),
        "run-through": (5, ["tuning", "backdrop"])}


def project(jobs):
    end = {}
    while len(end) < len(jobs):
        for j, (d, pre) in jobs.items():
            if j not in end and all(p in end for p in pre):
                end[j] = d + max([end[p] for p in pre], default=0)
    return max(end.values())


total = project(jobs)
extra = 0
while True:
    late = dict(jobs)
    late["drapes"] = (jobs["drapes"][0] + extra + 1, jobs["drapes"][1])
    if project(late) > total:
        break
    extra += 1
answer(17, {"hours": total, "margin": extra}, "truss (5 hours)", "cabling (3 hours)", "lights (4 hours)",
       "speakers (2 hours)", "drapes (6 hours)", "Focusing (7 hours)", "tuning (9 hours)",
       "backdrop (4 hours)", "run-through (5 hours)")

# u18 two fitters --------------------------------------------------------
dur = {"M1": 4, "M2": 2, "M3": 7, "M4": 4, "M5": 5, "M6": 5, "M7": 5, "M8": 7}
pre = {"M1": [], "M2": [], "M3": ["M1"], "M4": ["M3"], "M5": [], "M6": ["M4"], "M7": ["M2", "M4"], "M8": ["M3"]}


def by_orderings():
    # Every order consistent with the table; each job goes to the fitter free first.
    best = [sum(dur.values())]

    def rec(end, free):
        if len(end) == len(dur):
            best[0] = min(best[0], max(end.values()))
            return
        k = 0 if free[0] <= free[1] else 1
        for j in dur:
            if j in end or any(p not in end for p in pre[j]):
                continue
            start = max([free[k]] + [end[p] for p in pre[j]])
            if start + dur[j] >= best[0]:
                continue
            end[j] = start + dur[j]
            old, free[k] = free[k], end[j]
            rec(end, free)
            free[k] = old
            del end[j]
    rec({}, [0, 0])
    return best[0]


def by_events():
    # Search over moments: at time 0 and whenever a job ends, a free fitter may
    # start any ready job or stay idle until the next job ends.
    best = [sum(dur.values())]
    seen = {}

    def rec(now, done, running):                           # running: tuple of (end, job)
        if len(done) == len(dur):
            best[0] = min(best[0], now)
            return
        key = (done, running)
        if seen.get(key, math.inf) <= now:
            return
        seen[key] = now
        if now >= best[0]:
            return
        busy = {j for _, j in running}
        ready = [j for j in dur if j not in done and j not in busy and all(p in done for p in pre[j])]
        options = [()]
        idle = 2 - len(running)
        if idle >= 1:
            options += [(j,) for j in ready]
        if idle == 2:
            options += list(itertools.combinations(ready, 2))
        for choice in options:
            run = tuple(sorted(running + tuple((now + dur[j], j) for j in choice)))
            if not run:
                continue                                   # nobody working: pointless
            t = run[0][0]
            finished = frozenset(j for e, j in run if e == t)
            rec(t, done | finished, tuple(x for x in run if x[0] != t))
    rec(0, frozenset(), ())
    return best[0]


a, b = by_orderings(), by_events()
assert a == b, ("u18 methods disagree", a, b)
answer(18, str(a), *["%s | %d | %s" % (j, dur[j], ", ".join(pre[j]) or "-") for j in dur])

# u19 water mains --------------------------------------------------------
routes = {("Bexley", "Corfe"): 8, ("Bexley", "Elham"): 15, ("Corfe", "Dunster"): 20, ("Corfe", "Elham"): 16,
          ("Dunster", "Elham"): 19, ("Dunster", "Garsdale"): 9, ("Dunster", "Histon"): 12,
          ("Elham", "Garsdale"): 17, ("Elham", "Histon"): 4, ("Garsdale", "Histon"): 25,
          ("Histon", "Kirby"): 5, ("Histon", "Morley"): 6, ("Kirby", "Lydd"): 10, ("Lydd", "Morley"): 22}
villages = sorted({x for e in routes for x in e})
assert len(villages) == 9


def connected(edges):
    seen, todo = {villages[0]}, [villages[0]]
    while todo:
        u = todo.pop()
        for a_, b_ in edges:
            for x, y in ((a_, b_), (b_, a_)):
                if x == u and y not in seen:
                    seen.add(y)
                    todo.append(y)
    return len(seen) == len(villages)


must = ("Dunster", "Elham")
others = [e for e in routes if e != must]
best = min(sum(routes[e] for e in combo) + routes[must]
           for combo in itertools.combinations(others, 7) if connected(combo + (must,)))
free_best = min(sum(routes[e] for e in combo)
                for combo in itertools.combinations(list(routes), 8) if connected(combo))
assert free_best < best                                    # the forced route really costs something
answer(19, str(best), *["%s - %s: %d" % (u, v, w) for (u, v), w in routes.items()])

# u20 jars ---------------------------------------------------------------
jars = "JJJJHHCCC"                                          # by kind; index makes each jar distinct
count = 0
for perm in itertools.permutations(range(9)):
    jam = [i for i, p in enumerate(perm) if jars[p] == "J"]
    if jam[-1] - jam[0] != 3:
        continue
    h1, h2 = [i for i, p in enumerate(perm) if jars[p] == "H"]
    if abs(h1 - h2) != 1:
        count += 1
assert count == math.factorial(4) * (math.factorial(6) - 2 * math.factorial(5))
answer(20, str(count), "nine jars", "four jams, two honeys and three chutneys")

# u21 divisibility count -------------------------------------------------
answer(21, str(sum(1 for n in range(1, 1501) if (n % 9 == 0 or n % 12 == 0 or n % 20 == 0) and n % 8 != 0)),
       "1500", "by 9, by 12 or by 20", "by 8")

# u22 tiles --------------------------------------------------------------
answer(22, str(only([n for n in range(4001, 5000) if n % 9 == 7 and n % 11 == 2 and n % 13 == 5], "u22")),
       "piles of 9 there would be 7", "piles of 11 there would be 2", "piles of 13 there would be 5")

# u23 powers -------------------------------------------------------------
answer(23, str((5 ** 120 + 8 ** 120 + 13 ** 120) % 29), "5^120 + 8^120 + 13^120", "29")

# u24 PIN ----------------------------------------------------------------
sols = []
for n in range(10000):
    d = [int(ch) for ch in "%04d" % n]
    if len(set(d)) == 4 and d[1] == 3 * d[0] and d[2] == d[3] - 3 and sum(d) == 25:
        sols.append("%04d" % n)
answer(24, only(sols, "u24"), "add up to 25", "digit two is three times digit one", "digit three is 3 smaller than digit four")

# u25 serial number ------------------------------------------------------
sols = ["27%d91%d" % (x, y) for x in range(10) for y in range(10) if int("27%d91%d" % (x, y)) % 132 == 0]
answer(25, only(sols, "u25"), "27A91B", "132")

# u26 chocolates ---------------------------------------------------------
box = "D" * 7 + "M" * 4 + "W" * 5
hits = total = 0
for trio in itertools.combinations(range(16), 3):
    total += 1
    hits += len({box[i] for i in trio}) == 2
fr = F(hits, total)
answer(26, "%d/%d" % (fr.numerator, fr.denominator), "7 dark, 4 milk and 5 white", "three chocolates")

# u27 dice ---------------------------------------------------------------
rolls = [r for r in itertools.product(range(1, 7), repeat=3) if sum(r) == 13]
fr = F(sum(1 for r in rolls if 5 in r), len(rolls))
answer(27, "%d/%d" % (fr.numerator, fr.denominator), "total 13", "a 5 is showing")

# u28 sequence -----------------------------------------------------------
seq = [6, 11]
while len(seq) < 17:
    s = seq[-1] + seq[-2]
    seq.append(s // 2 if s % 2 == 0 else s + 7)
assert seq[2] == 24 and seq[3] == 42
answer(28, str(seq[16]), "6 and 11", "total plus 7", "17th")

# u29 moulding -----------------------------------------------------------
pieces = [46, 45, 42, 41, 37, 36, 35, 28, 26, 20, 13]
assert len(pieces) == 11


def fits(bins_allowed):
    loads = []

    def rec(i):
        if i == len(pieces):
            return True
        tried = set()
        for k in range(len(loads)):
            if loads[k] + pieces[i] <= 75 and loads[k] not in tried:
                tried.add(loads[k])
                loads[k] += pieces[i]
                if rec(i + 1):
                    return True
                loads[k] -= pieces[i]
        if len(loads) < bins_allowed:
            loads.append(pieces[i])
            if rec(i + 1):
                return True
            loads.pop()
        return False
    return rec(0)


need = next(k for k in range(1, 12) if fits(k))
answer(29, str(need), ", ".join(map(str, pieces[:-1])) + " and 13 cm", "75 cm")

# u30 coins --------------------------------------------------------------
pays = [[26] * a + [17] * b + [6] * c + [1] * (89 - 26 * a - 17 * b - 6 * c)
        for a in range(4) for b in range(6) for c in range(15) if 26 * a + 17 * b + 6 * c <= 89]
fewest = min(len(p) for p in pays)
answer(30, only([p for p in pays if len(p) == fewest], "u30"), "1, 6, 17 and 26", "exactly 89 credits")

# u31 coach --------------------------------------------------------------
miles = F(280) / F(16, 10)
cost = miles / 100 * 12 * 3 + F(280, 80) * 24
assert cost.denominator == 1
answer(31, str(int(cost)), "280 km", "80 km/h", "12 gallons for every 100 miles", "3.00 kroner", "24 kroner", "1.6 km")

# u32 coach and car ------------------------------------------------------
def coach_km(t):                                           # t = minutes after 00:00
    run = t - clock("09:15")
    reach = F(98, 84) * 60
    if run <= reach:
        return F(84) * run / 60
    return 98 + F(84) * max(F(0), run - reach - 25) / 60


def car_km(t):
    return 350 - F(126) * max(0, t - clock("09:55")) / 60


meet = [t for t in range(clock("09:15"), clock("15:00")) if coach_km(t) == car_km(t)]
before = [t for t in range(clock("09:15"), clock("15:00")) if coach_km(t) < car_km(t)]
assert len(meet) == 1 and max(before) == meet[0] - 1
answer(32, hhmm(meet[0]), "350 km", "09:15", "84 km/h", "25-minute", "98 km", "09:55", "126 km/h")

# u33 ratios -------------------------------------------------------------
sols = []
for k in range(1, 2000):
    s, g, c = 10 * k - 35, 7 * k - 8, 3 * k + 18
    if s > 0 and g > 0 and s * 6 == g * 7 and g * 4 == c * 6:
        sols.append(20 * k)
answer(33, str(only(sols, "u33")), "10 : 7 : 3", "35 tonnes", "8 tonnes", "18 tonnes", "7 : 6 : 4")

# u34 round table --------------------------------------------------------
players = ["Benno", "Rahel", "Sigrid", "Tomasz", "Ulrike", "Viktor", "Willa", "Xander"]
rest = [p for p in players if p != "Rahel"]
sols = []
for perm in itertools.permutations(rest):
    order = ["Rahel"] + list(perm)                         # clockwise
    seat = {p: i for i, p in enumerate(order)}
    cw = lambda x, y: (seat[y] - seat[x]) % 8              # steps clockwise from x to y
    if (cw("Viktor", "Willa") == 4
            and cw("Viktor", "Tomasz") == 3
            and cw("Sigrid", "Ulrike") == 1
            and cw("Benno", "Tomasz") in (1, 7)
            and cw("Viktor", "Xander") not in (1, 7)):
        sols.append(order)
answer(34, only(sols, "u34"), *players)

# u35 three legs ---------------------------------------------------------
def next_dep(first, every, ready):
    t = clock(first)
    while t < ready:
        t += every
    return t


best = None
for tram in range(clock("06:30"), clock("12:00"), 24):
    if tram < clock("07:50"):
        continue
    at_quay = tram + 41 + 7
    for hover in range(clock("07:05"), clock("14:00"), 36):
        if hover < at_quay:
            continue
        at_skerry = hover + 47 + 8
        for bus in [h * 60 + m for h in range(24) for m in (20, 50)]:
            if bus >= at_skerry:
                arrive = bus + 26
                best = arrive if best is None else min(best, arrive)
answer(35, hhmm(best), "06:30", "every 24", "41 minutes", "07:05", "every 36", "47 minutes", "20 and 50", "26 minutes", "Ebbing Quay needs 7 minutes", "Skerry needs 8 minutes", "07:50")

# u36 lattice routes -----------------------------------------------------
fenced = {(2, 1), (4, 3), (5, 1)}
routes_n = 0
for path in itertools.combinations(range(11), 6):          # which of the 11 moves go east
    x = y = 0
    ok = True
    for step in range(11):
        if step in path:
            x += 1
        else:
            y += 1
        if (x, y) in fenced:
            ok = False
            break
    routes_n += ok
answer(36, str(routes_n), "(6,5)", "(2,1), (4,3) or (5,1)")

# u37 digit count --------------------------------------------------------
answer(37, str(sum(1 for n in range(4000, 10000) if n % 2 == 0 and len(set(str(n))) == 4 and "3" in str(n))),
       "4000", "9999", "even", "digit 3")

# u38 round robin --------------------------------------------------------
clubs = ["Mariners", "Pilots", "Ravens", "Saxons"]
table = {"Mariners": 5, "Pilots": 4, "Ravens": 3, "Saxons": 2}
games = list(itertools.combinations(clubs, 2))
outcomes = set()
for res in itertools.product(("home", "draw", "away"), repeat=6):
    pts = dict.fromkeys(clubs, 0)
    for (h, a_), r in zip(games, res):
        if r == "home":
            pts[h] += 3
        elif r == "away":
            pts[a_] += 3
        else:
            pts[h] += 1
            pts[a_] += 1
    if pts == table:
        r = res[games.index(("Pilots", "Saxons"))]
        outcomes.add({"home": "Pilots", "away": "Saxons", "draw": "draw"}[r])
answer(38, only(outcomes, "u38"), "Ravens on 3", "Mariners on 5", "Saxons on 2", "Pilots on 4")

# u39 pails --------------------------------------------------------------
A, B = 9, 14
dist = {(0, 0): 0}
queue = deque([(0, 0)])
found = None
while queue and found is None:
    x, y = queue.popleft()
    if 3 in (x, y):
        found = dist[(x, y)]
        break
    p, q = min(x, B - y), min(y, A - x)
    for nxt in ((A, y), (x, B), (0, y), (x, 0), (x - p, y + p), (x + q, y - q)):
        if nxt not in dist:
            dist[nxt] = dist[(x, y)] + 1
            queue.append(nxt)
answer(39, str(found), "9 litres", "14 litres", "exactly 3 litres")

# u40 sledge -------------------------------------------------------------
gear = {"heater": (8, 39), "sonar": (6, 26), "medkit": (4, 19), "tarp": (4, 18),
        "winch": (8, 33), "beacon": (5, 22), "shovel": (5, 17), "drill": (6, 29)}
loads = []
for r in range(len(gear) + 1):
    for combo in itertools.combinations(sorted(gear), r):
        if sum(gear[g][0] for g in combo) <= 23:
            loads.append((sum(gear[g][1] for g in combo), list(combo)))
top = max(v for v, _ in loads)
answer(40, only([c for v, c in loads if v == top], "u40"), "23 kg", *["%s - %d - %d" % (g, w, v) for g, (w, v) in gear.items()])

# compare ----------------------------------------------------------------
assert len(CASES) == 40 and list(CASES) == ["reason-u%02d" % i for i in range(1, 41)], "ids"
for cid, case in CASES.items():
    if cid not in RESULT:
        FAIL.append("%s: not recomputed" % cid)
    elif type(RESULT[cid]) is not type(case["expect"]) or RESULT[cid] != case["expect"]:
        FAIL.append("%s: stored %r, recomputed %r" % (cid, case["expect"], RESULT[cid]))
    try:
        case["prompt"].encode("ascii")
    except UnicodeEncodeError:
        FAIL.append("%s: prompt is not ASCII" % cid)
    if len(case["prompt"].encode("utf-8")) > 4000:
        FAIL.append("%s: prompt longer than 4000 bytes" % cid)

if FAIL:
    print("\n".join(FAIL))
    print("FAILED: %d problem(s)" % len(FAIL))
    sys.exit(1)
print("OK: all 40 expected answers recomputed and equal")
