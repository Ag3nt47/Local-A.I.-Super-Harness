#!/usr/bin/env python3
"""Recompute every expected answer in reasoning.json from data typed in here.

Run from this folder:  python3 verify_reasoning.py
Each check_NN function solves question NN from scratch (enumeration, simulation or exact
arithmetic), asserts that puzzles have exactly one solution and that optimisation questions have a
single best answer, and returns (answer, facts).  `facts` are strings that must occur in the
stored prompt, so that the data solved here is the data the question actually states.
Exit status is non-zero if anything disagrees.
"""
import datetime as dt
import itertools
import json
import math
import sys
from collections import deque
from fractions import Fraction as F
from pathlib import Path

HERE = Path(__file__).resolve().parent
KINDS = ("json text text text text text text text text text json json json json text json json "
         "text text text text text text text text text text text text json text text text json "
         "text text text text text json").split()


def hm(minutes):
    minutes = F(minutes)
    assert minutes.denominator == 1, "time is not a whole minute: %s" % minutes
    m = int(minutes)
    return "%02d:%02d" % (m // 60 % 24, m % 60)


def t(text):
    h, m = text.split(":")
    return int(h) * 60 + int(m)


def only(items, what):
    items = list(items)
    assert len(items) == 1, "%s: expected exactly one, found %d" % (what, len(items))
    return items[0]


def reach_one(start, rate_at, breakpoints):
    """Time at which a quantity growing at the piecewise-constant rate_at(time) per minute
    first reaches 1, starting from 0 at `start`."""
    level, now = F(0), F(start)
    for nxt in sorted(b for b in breakpoints if b > start) + [None]:
        rate = rate_at(now)
        if rate > 0 and (nxt is None or now + (1 - level) / rate <= nxt):
            return now + (1 - level) / rate
        assert nxt is not None, "never reaches 1"
        level += rate * (nxt - now)
        assert 0 <= level < 1
        now = F(nxt)


# ---------------------------------------------------------------- 01-10
def check_01():
    total, money, price = 130, 947, dict(foot=4, cyclist=7, car=18)
    sols = [dict(foot=f, cyclist=c, car=total - f - c)
            for f in range(total + 1) for c in range(total + 1 - f)
            if 4 * f + 7 * c + 18 * (total - f - c) == money and 4 * (total - f - c) == c + 5]
    return only(sols, "fares"), ["130", "$947", "$4", "$7", "$18", "5 more"]


def check_02():
    n, weight = 36, 280
    sols = [(a, b, c) for a in range(1, n) for b in range(1, n) for c in [n - a - b]
            if c >= 1 and 3 * a + 8 * b + 14 * c == weight and c > b]
    assert len([1 for a in range(1, n) for b in range(1, n - a)
                if 3 * a + 8 * b + 14 * (n - a - b) == weight]) > 1  # the last clue matters
    return str(only(sols, "crates")[0]), ["36 crates", "3 kg, 8 kg and 14 kg", "280 kg",
                                          "14 kg size is more numerous than the 8 kg size"]


def check_03():
    red, green, sluice = F(1, 8 * 60), F(1, 12 * 60), F(1, 16 * 60)
    on_red, on_green, open_, shut = t("06:15"), t("07:35"), t("08:25"), t("09:05")

    def rate(now):
        return ((red if now >= on_red else 0) + (green if now >= on_green else 0)
                - (sluice if open_ <= now < shut else 0))
    full = reach_one(on_red, rate, [on_green, open_, shut])
    assert full > shut
    return hm(full), ["8 hours", "12 hours", "16 hours", "06:15", "07:35", "08:25", "09:05"]


def check_04():
    speed = dict(W=F(1, 600), S=F(1, 900), T=F(1, 720))
    begin, tove_leaves, pause = t("07:15"), t("08:45"), t("10:05")
    back = dict(W=t("10:30"), S=t("11:35"))

    def rate(now):
        r = 0
        if now < tove_leaves:
            r += speed["T"]
        for who in "WS":
            if now < pause or now >= back[who]:
                r += speed[who]
        return r
    done = reach_one(begin, rate, [tove_leaves, pause, back["W"], back["S"]])
    assert done > back["S"]
    return hm(done), ["Wanjiru 10 hours", "Stefan 15 hours", "Tove 12 hours",
                      "07:15", "08:45", "10:05", "10:30", "11:35"]


def check_05():
    days = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
    start = days.index("Sunday") * 1440 + t("22:40")             # Calder Point time
    travel = (7 * 60 + 10) + (3 * 60 + 25) + (6 * 60 + 50)
    arrive = start + travel + (6 + 3) * 60                         # Imbray is 6 + 3 hours ahead
    return "%s %s" % (days[arrive // 1440 % 7], hm(arrive % 1440)), [
        "6 hours ahead", "3 hours ahead", "22:40 on Sunday", "7 hours 10 minutes",
        "3 hours 25 minutes", "6 hours 50 minutes"]


def check_06():
    set_at, fast, slow = t("07:00"), F(60 + 6, 60), F(60 - 5, 60)   # watch minutes per real minute
    real_reset = set_at + (t("18:00") - set_at) / fast               # true time at the correction
    real_end = set_at + (t("22:30") - set_at) / fast
    steel = real_reset + (real_end - real_reset) * slow
    return hm(steel), ["07:00", "gaining exactly 6 minutes", "losing exactly 5 minutes",
                       "18:00", "22:30"]


def check_07():
    names = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
    # from the stated fact only: 1 Jan 2043 is a Thursday; 2043 has 365 days, 2044 is leap
    offset = 365 + 31 + 29 + 31 + 30 + 31 + 30 + 31 + 31 + 30   # 1 Jan 2043 -> 1 Oct 2044
    oct1 = (names.index("Thursday") + offset) % 7
    first_thursday = 1 + (names.index("Thursday") - oct1) % 7
    answer = "2044-10-%02d" % (first_thursday + 21)
    # cross-check against the real calendar
    assert dt.date(2043, 1, 1).strftime("%A") == "Thursday"
    d = dt.date.fromisoformat(answer)
    assert d.strftime("%A") == "Thursday" and 22 <= d.day <= 28
    return answer, ["fourth Thursday of October", "2043", "is a Thursday", "2044"]


def check_08():
    filed = dt.date(2030, 4, 16)
    assert filed.strftime("%A") == "Tuesday"
    shut = {dt.date(2030, 4, 19), dt.date(2030, 4, 22), dt.date(2030, 5, 1)}
    assert all(d.weekday() < 5 for d in shut)
    day, count = filed, 0
    while count < 14:
        day += dt.timedelta(days=1)
        if day.weekday() < 5 and day not in shut:
            count += 1
    return day.isoformat(), ["19 April, 22 April and 1 May", "Tuesday 16 April 2030", "14th"]


def check_09():
    paid = F("216.58")
    factor = F(125, 100) * F(70, 100) * F(85, 100) * F(112, 100)
    cost = paid / factor
    assert cost.denominator == 1
    assert only([c for c in range(1, 5000) if c * factor == paid], "cost") == cost
    return str(cost), ["25% more", "30%", "15%", "12%", "$216.58"]


def check_10():
    volume = 80
    conc = F(24, 100) * volume
    conc = conc - conc * F(30, volume) + F(80, 100) * 30
    conc = conc - conc * F(16, volume)
    pct = conc / volume * 100
    assert pct.denominator == 1
    return str(pct), ["80 litres", "24%", "30 litres", "80%", "16 litres"]


# ---------------------------------------------------------------- 11-15
def check_11():
    people = ["Amara", "Felix", "Hester", "Joss", "Tariq"]
    pets = ["parrot", "rabbit", "tortoise", "ferret", "goldfish"]
    crops = ["beans", "leeks", "kale", "plums", "mint"]
    sols = []
    for pp in itertools.permutations(pets):
        pet = dict(zip(people, pp))
        owner = {v: k for k, v in pet.items()}
        for cp in itertools.permutations(crops):
            crop = dict(zip(people, cp))
            if (crop["Hester"] == "plums"
                    and crop[owner["ferret"]] == "mint"
                    and crop[owner["tortoise"]] == "beans"
                    and pet["Felix"] != "rabbit"
                    and crop["Joss"] not in ("beans", "leeks")
                    and pet["Tariq"] not in ("goldfish", "rabbit", "tortoise")
                    and crop[owner["goldfish"]] != "plums"
                    and crop[owner["rabbit"]] not in ("kale", "plums")):
                sols.append(pet)
    return only(sols, "pets"), [
        "Plums are Hester's crop", "ferret lives with the person who grows mint",
        "tortoise lives with the person who grows beans", "Felix has no rabbit",
        "Joss grows neither beans nor leeks",
        "Tariq's pet is not the goldfish, not the rabbit and not the tortoise",
        "goldfish's owner does not grow plums", "rabbit's owner grows neither kale nor plums"]


def check_12():
    people = ["Corin", "Devi", "Farah", "Lukas", "Odile"]
    tools = ["lathe", "vice", "drill", "saw", "anvil"]
    sols = []
    for pp in itertools.permutations(range(1, 6)):
        at = dict(zip(people, pp))
        for tp in itertools.permutations(range(1, 6)):
            tool = dict(zip(tools, tp))
            if (at["Devi"] == tool["saw"] - 1
                    and at["Farah"] == tool["lathe"] + 1
                    and at["Lukas"] < at["Odile"]
                    and at["Odile"] not in (1, 5)
                    and abs(tool["anvil"] - tool["vice"]) == 3
                    and abs(tool["saw"] - tool["drill"]) == 1
                    and abs(tool["saw"] - tool["anvil"]) == 1):
                sols.append(sorted(people, key=at.get))
    return only(sols, "benches"), [
        "Devi's bench number is exactly one less than the number of the bench with the saw",
        "Farah's bench number is exactly one more than the number of the bench with the lathe",
        "Lukas has a lower bench number than Odile", "Odile is not at either end",
        "Exactly two benches lie between the bench with the anvil and the bench with the vice",
        "saw is adjacent to the bench with the drill and also adjacent to the bench with the anvil"]


def check_13():
    people = ["Bea", "Chidi", "Edda", "Marek", "Sunil", "Wren"]
    sols = []
    for order in itertools.permutations(people):
        p = {name: i + 1 for i, name in enumerate(order)}
        if (p["Chidi"] < p["Wren"]
                and abs(p["Chidi"] - p["Sunil"]) != 1
                and p["Marek"] != 6
                and abs(p["Edda"] - p["Wren"]) == 2
                and abs(p["Sunil"] - p["Wren"]) == 2
                and abs(p["Chidi"] - p["Marek"]) == 4):
            sols.append(list(order))
    return only(sols, "finish order"), [
        "Chidi beat Wren", "Chidi and Sunil did not finish in consecutive places",
        "Marek did not come last", "exactly one paddler between Edda and Wren",
        "exactly one paddler between Sunil and Wren",
        "Between Chidi and Marek there were exactly three paddlers"]


def check_14():
    people = ["Uma", "Viggo", "Wanda", "Xavi", "Yusuf", "Zelda"]
    sols = []
    for bits in itertools.product([True, False], repeat=6):
        honest = dict(zip(people, bits))
        said = dict(
            Uma=honest["Xavi"],
            Viggo=honest["Zelda"] != honest["Wanda"],
            Wanda=not honest["Viggo"],
            Xavi=honest["Uma"] == honest["Yusuf"],
            Yusuf=(not honest["Xavi"]) and (not honest["Wanda"]),
            Zelda=bits.count(False) == 3)
        if all(said[p] == honest[p] for p in people):
            sols.append(sorted(p for p in people if not honest[p]))
    return only(sols, "liars"), [
        'Uma: "Xavi is honest."', 'Viggo: "Zelda and Wanda are not of the same type."',
        'Wanda: "Viggo is a liar."', 'Xavi: "Uma and Yusuf are of the same type."',
        'Yusuf: "Xavi and Wanda are both liars."',
        'Zelda: "Among the six of us there are exactly three liars."']


def check_15():
    people = ["Pascal", "Quentin", "Renata", "Soraya", "Tobias", "Ulla"]
    sols = []
    for who in people:
        said = [who in ("Renata", "Ulla"), who == "Pascal", who in ("Quentin", "Tobias"),
                who != "Pascal", who in ("Quentin", "Ulla"), who in ("Pascal", "Renata")]
        if sum(said) == 1:
            sols.append(who)
    return only(sols, "culprit"), [
        'Pascal: "Renata or Ulla did it."', 'Quentin: "Pascal did it."',
        'Renata: "Quentin or Tobias did it."', 'Soraya: "Pascal did not do it."',
        'Tobias: "Quentin or Ulla did it."', 'Ulla: "Pascal or Renata did it."',
        "five of the six answers are false and just one is true"]


# ---------------------------------------------------------------- 16-19
def shortest(edges, a, b, removed=None):
    """Shortest a-b length by listing every simple path (checked against Bellman-Ford)."""
    edges = {k: v for k, v in edges.items() if k != removed}
    nodes = sorted({x for e in edges for x in e})
    best = [math.inf]

    def walk(path, length):
        if path[-1] == b:
            best[0] = min(best[0], length)
            return
        for n in nodes:
            e = frozenset((path[-1], n))
            if n not in path and e in edges:
                walk(path + [n], length + edges[e])
    walk([a], 0)
    dist = {n: math.inf for n in nodes}
    dist[a] = 0
    for _ in nodes:
        for e, w in edges.items():
            x, y = tuple(e)
            dist[x] = min(dist[x], dist[y] + w)
            dist[y] = min(dist[y], dist[x] + w)
    assert dist[b] == best[0] < math.inf
    return best[0]


def parse_edges(text):
    edges = {}
    for item in text.split(","):
        pair, w = item.split()
        a, b = pair.split("-")
        assert frozenset((a, b)) not in edges
        edges[frozenset((a, b))] = int(w)
    return edges


def check_16():
    listing = ("Aske-Burl 6,Aske-Combe 9,Aske-Dray 15,Burl-Combe 4,Burl-Ewell 13,Combe-Dray 5,"
               "Combe-Ewell 8,Combe-Fosse 12,Dray-Fosse 7,Ewell-Fosse 3,Ewell-Gill 10,"
               "Fosse-Gill 11,Fosse-Hythe 16,Gill-Hythe 5")
    edges = parse_edges(listing)
    assert len(edges) == 14 and len({x for e in edges for x in e}) == 8
    ans = {"any": shortest(edges, "Aske", "Hythe"),
           "washed_out": shortest(edges, "Aske", "Hythe", frozenset(("Ewell", "Gill")))}
    assert ans["washed_out"] > ans["any"]
    return ans, listing.split(",") + ["from Aske to Hythe", "Ewell-Gill track has been washed out"]


def project_length(dur, needs):
    finish = {}

    def fin(x):
        if x not in finish:
            finish[x] = dur[x] + max([fin(p) for p in needs[x]], default=0)
        return finish[x]
    return max(fin(x) for x in dur)


def check_17():
    spec = ["strip (3): none", "delivery (7): none", "wiring (4): strip", "plumbing (5): strip",
            "plaster (3): wiring, plumbing", "floor (2): plumbing", "units (6): delivery, plaster",
            "tiling (4): plaster, floor", "paint (3): units, tiling"]
    dur, needs = {}, {}
    for line in spec:
        head, tail = line.split(": ")
        name, d = head.split(" (")
        dur[name] = int(d.rstrip(")"))
        needs[name] = [] if tail == "none" else tail.split(", ")
    assert len(dur) == 9 and all(p in dur for ps in needs.values() for p in ps)
    base = project_length(dur, needs)
    spare = 0
    while project_length(dict(dur, floor=dur["floor"] + spare + 1), needs) == base:
        spare += 1
    return {"days": base, "spare": spare}, spec + ["floor activity overran"]


def two_worker_optimum(dur, needs):
    """Exact minimum makespan on two identical workers, non-preemptive, by two methods."""
    names = sorted(dur)
    # Method 1: search over decision points (a job may start only at time 0 or when a job ends).
    best = [sum(dur.values())]
    seen = {}

    def rec(now, done, running):
        if len(done) == len(names):
            best[0] = min(best[0], now)
            return
        if now >= best[0] or seen.get((done, running), math.inf) <= now:
            return
        seen[(done, running)] = now
        busy = {x for _, x in running}
        ready = [x for x in names if x not in done and x not in busy
                 and all(p in done for p in needs.get(x, ()))]
        free = 2 - len(running)
        options = [()]
        if free >= 1:
            options += [(x,) for x in ready]
        if free >= 2:
            options += list(itertools.combinations(ready, 2))
        for opt in sorted(options, key=len, reverse=True):
            run = tuple(sorted(running + tuple((now + dur[x], x) for x in opt)))
            if not run:
                continue
            nxt = run[0][0]
            rec(nxt, done | frozenset(x for e, x in run if e == nxt),
                tuple((e, x) for e, x in run if e != nxt))
    rec(0, frozenset(), ())

    # Method 2: every precedence-feasible priority list, each job placed as early as possible
    # (serial schedule generation; the resulting active schedules include an optimal one).
    best2 = math.inf
    horizon = sum(dur.values())
    for order in itertools.permutations(names):
        pos = {x: i for i, x in enumerate(order)}
        if any(pos[p] > pos[x] for x in names for p in needs.get(x, ())):
            continue
        load = [0] * (horizon + 1)
        end = {}
        for x in order:
            s = max([end[p] for p in needs.get(x, ())], default=0)
            while any(load[u] >= 2 for u in range(s, s + dur[x])):
                s += 1
            for u in range(s, s + dur[x]):
                load[u] += 1
            end[x] = s + dur[x]
        best2 = min(best2, max(end.values()))
    assert best[0] == best2, (best[0], best2)
    return best2


def check_18():
    # self-test of the solver on a tiny case with a known answer
    assert two_worker_optimum(dict(a=3, b=3, c=2), dict(c="ab")) == 5
    dur = dict(zip("ABCDEFGH", [2, 6, 3, 6, 2, 5, 7, 3]))
    needs = dict(C="AB", D="AB", E="B", G="B", F="C", H="CE")
    ans = two_worker_optimum(dur, needs)
    assert ans > max(project_length(dur, {x: needs.get(x, "") for x in dur}),
                     math.ceil(sum(dur.values()) / 2))   # neither easy bound is the answer
    return str(ans), ["2, 6, 3, 6, 2, 5, 7 and 3 hours", "C and D each require both A and B",
                      "E and G each require B", "F requires C", "H requires both C and E",
                      "Two technicians"]


def check_19():
    listing = ("Amber-Basalt 8,Amber-Coral 20,Amber-Flint 22,Basalt-Coral 15,Basalt-Flint 9,"
               "Basalt-Garnet 18,Coral-Jasper 11,Flint-Garnet 16,Flint-Onyx 10,Garnet-Jasper 12,"
               "Garnet-Onyx 19,Jasper-Onyx 13,Onyx-Quartz 14")
    edges = parse_edges(listing)
    nodes = sorted({x for e in edges for x in e})
    assert len(edges) == 13 and len(nodes) == 8
    forced = frozenset(("Amber", "Coral"))

    def connected(chosen):
        seen, todo = {nodes[0]}, [nodes[0]]
        while todo:
            x = todo.pop()
            for e in chosen:
                if x in e:
                    (y,) = e - {x}
                    if y not in seen:
                        seen.add(y)
                        todo.append(y)
        return len(seen) == len(nodes)
    costs, free = [], []
    for r in range(len(nodes) - 1, len(edges) + 1):       # any connecting set, not only trees
        for chosen in itertools.combinations(edges, r):
            if connected(chosen):
                c = sum(edges[e] for e in chosen)
                free.append(c)
                if forced in chosen:
                    costs.append(c)
    assert min(costs) > min(free)                          # the forced cable really costs extra
    # the prompt writes pairs across line breaks, so compare with whitespace-insensitive facts
    return str(min(costs)), [x.replace(" ", "\x00") for x in listing.split(",")] + [
        "Amber-Coral link is already signed"]


# ---------------------------------------------------------------- 20-28
def check_20():
    plants = ["F1", "F2", "F3", "O1", "O2", "C1", "C2", "C3"]
    count = 0
    for order in itertools.permutations(plants):
        ferns = [i for i, p in enumerate(order) if p[0] == "F"]
        orchids = [i for i, p in enumerate(order) if p[0] == "O"]
        if ferns[2] - ferns[0] == 2 and orchids[1] - orchids[0] != 1:
            count += 1
    assert count == math.factorial(6) * 6 - math.factorial(5) * 2 * 6
    return str(count), ["eight different potted plants", "three ferns, two orchids and three cacti"]


def check_21():
    count = sum(1 for n in range(1, 1401)
                if (n % 10 == 0 or n % 14 == 0 or n % 35 == 0) and n % 4 != 0)
    return str(count), ["1 <= n <= 1400", "divisible by 10, by 14 or by 35", "not divisible by 4"]


def check_22():
    n = only([n for n in range(3001, 4000) if n % 5 == 2 and n % 11 == 7 and n % 19 == 14],
             "bulbs")
    return str(n), ["between 3000 and 4000", "trays of 5 leaves 2", "Trays of 11 would leave 7",
                    "trays of 19 would leave 14"]


def check_23():
    slow = (3 ** 200 + 7 ** 200 + 12 ** 200) % 23
    assert slow == (pow(3, 200, 23) + pow(7, 200, 23) + pow(12, 200, 23)) % 23
    return str(slow), ["3^200 + 7^200 + 12^200", "divided by 23"]


def check_24():
    sols = []
    for code in itertools.product(range(10), repeat=4):
        if (len(set(code)) == 4 and sum(code) == 18 and code[0] == 4 * code[2]
                and code[3] == code[2] + 4):
            sols.append("".join(map(str, code)))
    return only(sols, "code"), ["no digit occurs twice", "gives 18",
                                "first digit is four times the third digit",
                                "fourth digit is 4 more than the third digit"]


def check_25():
    sols = [n for x in range(10) for y in range(10)
            for n in [int("4%d517%d" % (x, y))] if n % 72 == 0]
    return str(only(sols, "number")), ["4X517Y", "72 divides"]


def check_26():
    socks = ["black"] * 5 + ["white"] * 3 + ["grey"] * 6
    draws = list(itertools.combinations(range(len(socks)), 3))
    good = sum(1 for d in draws if len({socks[i] for i in d}) == 2)
    p = F(good, len(draws))
    return "%d/%d" % (p.numerator, p.denominator), ["14 loose socks", "5 black, 3 white and 6 grey",
                                                    "three socks"]


def check_27():
    rolls = [r for r in itertools.product(range(1, 7), repeat=3) if sum(r) == 9]
    p = F(sum(1 for r in rolls if 3 in r), len(rolls))
    return "%d/%d" % (p.numerator, p.denominator), ["three ordinary six-sided dice", "sum to 9",
                                                    "a 3 appears"]


def check_28():
    seq = [9, 4]
    while len(seq) < 19:
        total = seq[-1] + seq[-2]
        seq.append(total // 2 if total % 2 == 0 else total + 5)
    assert seq[2:4] == [18, 11]                      # the worked terms quoted in the prompt
    return str(seq[18]), ["with 9 and then 4", "an odd total has 5 added to it",
                          "an even total is halved", "18 comes third and 11 comes fourth",
                          "19th"]


# ---------------------------------------------------------------- 29-40
def fits(items, bins, cap):
    items = sorted(items, reverse=True)
    load = [0] * bins

    def place(i):
        if i == len(items):
            return True
        tried = set()
        for b in range(bins):
            if load[b] + items[i] <= cap and load[b] not in tried:
                tried.add(load[b])
                load[b] += items[i]
                if place(i + 1):
                    return True
                load[b] -= items[i]
        return False
    return place(0)


def check_29():
    plays, cap = [53, 51, 43, 42, 31, 29, 28, 26, 24, 16], 90
    need = next(k for k in range(1, len(plays) + 1) if fits(plays, k, cap))
    assert not fits(plays, need - 1, cap)
    # brute-force confirmation that one tape fewer is impossible
    assert not any(all(sum(p for p, b in zip(plays, assign) if b == k) <= cap
                       for k in range(need - 1))
                   for assign in itertools.product(range(need - 1), repeat=len(plays)))
    assert need > math.ceil(sum(plays) / cap)          # the simple volume bound is not enough
    return str(need), ["53, 51, 43, 42, 31, 29, 28, 26, 24 and 16 minutes", "90 minutes"]


def check_30():
    values, owed = [30, 13, 8, 1], 80
    ways = []
    for a in range(owed // 30 + 1):
        for b in range(owed // 13 + 1):
            for c in range(owed // 8 + 1):
                rest = owed - 30 * a - 13 * b - 8 * c
                if rest >= 0:
                    ways.append((a + b + c + rest, [30] * a + [13] * b + [8] * c + [1] * rest))
    fewest = min(n for n, _ in ways)
    coins = only([w for n, w in ways if n == fewest], "fewest-coin payment")
    return coins, ["1, 8, 13 and 30 skell", "exactly 80 skell"]


def check_31():
    miles, mph = 150, 60
    km = miles * F(16, 10)
    diesel = km / 100 * 35 * F(150, 100)
    wage = F(miles, mph) * 20
    total = diesel + wage
    assert total.denominator == 1
    return str(total), ["150 miles", "60 miles per hour", "35 litres", "100 km", "1.50 marks",
                        "20 marks per hour", "1.6 km"]


def check_32():
    length = 330
    g_start, g_speed, stop_at, wait = t("07:45"), F(75, 60), 55, 18
    p_start, p_speed = t("08:20"), F(120, 60)
    arrive_signal = g_start + stop_at / g_speed
    leave_signal = arrive_signal + wait

    def goods(now):                                   # km from Norwick
        if now <= arrive_signal:
            return max(F(0), (now - g_start) * g_speed)
        if now <= leave_signal:
            return F(stop_at)
        return stop_at + (now - leave_signal) * g_speed

    def passenger(now):                               # km from Norwick
        return length - max(F(0), (now - p_start) * p_speed)
    points = sorted({F(g_start), F(p_start), arrive_signal, leave_signal, F(24 * 60)})
    meets = []
    for a, b in zip(points, points[1:]):
        da, db = passenger(a) - goods(a), passenger(b) - goods(b)
        if da > 0 >= db:                              # the gap closes inside this linear piece
            meets.append(a + (b - a) * da / (da - db))
    meet = only(meets, "meeting time")
    assert goods(meet) == passenger(meet) and meet > leave_signal
    return hm(meet), ["330 km", "07:45", "75 km/h", "18 minutes", "55 km from Norwick", "08:20",
                      "120 km/h"]


def check_33():
    # (8k-26):(5k-20):(3k+14) = 7:4:5 ; solve each pair of terms for k and insist they agree
    k1 = F(4 * 26 - 7 * 20, 4 * 8 - 7 * 5)            # 4(8k-26) = 7(5k-20)
    k2 = F(5 * 20 + 4 * 14, 5 * 5 - 4 * 3)            # 5(5k-20) = 4(3k+14)
    assert k1 == k2 and k1 > 0
    after = (8 * k1 - 26, 5 * k1 - 20, 3 * k1 + 14)
    assert all(x > 0 for x in after) and after[0] / 7 == after[1] / 4 == after[2] / 5
    total = 16 * k1
    assert total.denominator == 1
    assert only([n for n in range(16, 5000, 16)
                 if (n // 2 - 26) * 4 == (5 * n // 16 - 20) * 7
                 and (5 * n // 16 - 20) * 5 == (3 * n // 16 + 14) * 4], "total") == total
    return str(total), ["8 : 5 : 3", "26 kg of the hay", "20 kg of the oats", "14 kg of barley",
                        "7 : 4 : 5"]


def check_34():
    people = ["Aldo", "Britt", "Cai", "Dunya", "Eamon", "Freya", "Goran", "Hilde"]
    sols = []
    for rest in itertools.permutations(people[1:]):
        ring = ["Aldo"] + list(rest)                  # ring[i] = person i places clockwise of Aldo
        seat = {p: i for i, p in enumerate(ring)}

        def beside(a, b):
            return (seat[a] - seat[b]) % 8 in (1, 7)
        if ((seat["Freya"] - seat["Aldo"]) % 8 == 4
                and (seat["Aldo"] - seat["Eamon"]) % 8 == 2
                and beside("Cai", "Eamon") and beside("Freya", "Goran")
                and beside("Goran", "Hilde") and not beside("Dunya", "Aldo")):
            sols.append(ring)
    return only(sols, "seating"), [
        "Freya is exactly opposite Aldo", "Aldo sits two places clockwise from Eamon",
        "Cai and Eamon are neighbours", "Freya and Goran are neighbours",
        "Goran and Hilde are neighbours", "Dunya is not a neighbour of Aldo"]


def check_35():
    coach = [t("06:40") + 35 * i for i in range(60) if t("06:40") + 35 * i < 1440]
    ferry = [t("07:10") + 40 * i for i in range(60) if t("07:10") + 40 * i < 1440]
    cable = sorted(h * 60 + m for h in range(24) for m in (15, 50))
    best = math.inf
    for c in coach:                                    # try every combination, keep the earliest
        if c < t("08:20"):
            continue
        for f in ferry:
            if f < c + 37 + 8:
                continue
            for k in cable:
                if k >= f + 45 + 6:
                    best = min(best, k + 22)
    return hm(best), ["08:20", "06:40", "every 35 minutes", "37 minutes", "07:10",
                      "every 40 minutes", "45 minutes", "15 and 50 minutes past", "22 minutes",
                      "8 minutes", "6 minutes"]


def check_36():
    goal, banned = (5, 5), {(1, 2), (3, 3), (4, 1)}
    ways = {}
    for x in range(goal[0] + 1):
        for y in range(goal[1] + 1):
            if (x, y) in banned:
                ways[x, y] = 0
            elif (x, y) == (0, 0):
                ways[x, y] = 1
            else:
                ways[x, y] = ways.get((x - 1, y), 0) + ways.get((x, y - 1), 0)
    brute = 0
    for ups in itertools.combinations(range(10), 5):  # which of the 10 steps go up
        x = y = 0
        ok = True
        for step in range(10):
            if step in ups:
                y += 1
            else:
                x += 1
            ok = ok and (x, y) not in banned
        brute += ok
    assert brute == ways[goal]
    return str(brute), ["(0,0)", "(5,5)", "(1,2), (3,3) and (4,1)"]


def check_37():
    count = sum(1 for n in range(3000, 9000)
                if n % 2 == 1 and len(set(str(n))) == 4 and "8" in str(n))
    return str(count), ["3000, 3001, and so on up to 8999", "odd", "all different", "an 8"]


def check_38():
    teams = ["Comets", "Dynamos", "Rovers", "Titans"]
    table = dict(Comets=3, Dynamos=7, Rovers=2, Titans=4)
    games = list(itertools.combinations(teams, 2))
    results = set()
    consistent = 0
    for outcome in itertools.product(("home", "draw", "away"), repeat=len(games)):
        pts = dict.fromkeys(teams, 0)
        for (a, b), o in zip(games, outcome):
            if o == "draw":
                pts[a] += 1
                pts[b] += 1
            else:
                pts[a if o == "home" else b] += 3
        if pts == table:
            consistent += 1
            o = outcome[games.index(("Dynamos", "Rovers"))]
            results.add("draw" if o == "draw" else ("Dynamos" if o == "home" else "Rovers"))
    assert consistent >= 1
    return only(results, "Dynamos v Rovers result"), ["Comets 3, Dynamos 7, Rovers 2, Titans 4",
                                                      "Dynamos v Rovers"]


def check_39():
    small, big, want = 8, 13, 7
    seen = {(0, 0): 0}
    queue = deque([(0, 0)])
    while queue:
        a, b = queue.popleft()
        if want in (a, b):
            return str(seen[a, b]), ["8 litres", "13 litres", "exactly 7 litres"]
        ab, ba = min(a, big - b), min(b, small - a)
        for nxt in [(small, b), (a, big), (0, b), (a, 0), (a - ab, b + ab), (a + ba, b - ba)]:
            if nxt not in seen:
                seen[nxt] = seen[a, b] + 1
                queue.append(nxt)
    raise AssertionError("target unreachable")


def check_40():
    gear = dict(flares=(6, 28), axe=(4, 19), harness=(8, 30), goggles=(3, 13), cooker=(7, 31),
                ladder=(4, 17), dinghy=(9, 34), boots=(5, 20))
    limit = 22
    scored = []
    for r in range(len(gear) + 1):
        for pick in itertools.combinations(sorted(gear), r):
            if sum(gear[g][0] for g in pick) <= limit:
                scored.append((sum(gear[g][1] for g in pick), list(pick)))
    top = max(s for s, _ in scored)
    best = only([p for s, p in scored if s == top], "best load")
    return sorted(best), ["22 kg"] + ["%s (%d kg, score %d)" % (g, w, s)
                                      for g, (w, s) in gear.items()]


# ---------------------------------------------------------------- driver
def squash(text):
    return " ".join(text.split())


def main():
    cases = json.loads((HERE / "reasoning.json").read_text(encoding="ascii"))
    problems = []
    if [c["id"] for c in cases] != ["reason-w%02d" % i for i in range(1, 41)]:
        problems.append("ids are not reason-w01 .. reason-w40 in order")
    if len({c["prompt"].casefold() for c in cases}) != len(cases):
        problems.append("duplicate prompt")
    for i, case in enumerate(cases, 1):
        tag = case.get("id", "#%d" % i)
        try:
            assert list(case) == ["id", "prompt", "kind", "expect"], "unexpected record fields"
            assert case["kind"] == KINDS[i - 1], "kind differs from the original question"
            assert len(case["prompt"].encode("ascii")) <= 4000
            answer, facts = globals()["check_%02d" % i]()
            flat = squash(case["prompt"])
            for fact in facts:
                if "\x00" in fact:                    # "A-B 7" items: allow any whitespace
                    ok = squash(fact.replace("\x00", " ")) in flat
                else:
                    ok = squash(fact) in flat
                assert ok, "prompt does not state: %r" % fact.replace("\x00", " ")
            assert type(answer) is type(case["expect"]) and answer == case["expect"], \
                "stored %r, recomputed %r" % (case["expect"], answer)
            if case["kind"] == "json":
                assert json.loads(json.dumps(answer)) == case["expect"]
            print("ok   %s  %s" % (tag, json.dumps(answer)))
        except AssertionError as err:
            problems.append("%s: %s" % (tag, err))
            print("FAIL %s  %s" % (tag, err))
    if problems:
        print("\n%d problem(s):" % len(problems))
        for p in problems:
            print("  " + p)
        return 1
    print("\nall %d expected answers recomputed and matched" % len(cases))
    return 0


if __name__ == "__main__":
    sys.exit(main())
