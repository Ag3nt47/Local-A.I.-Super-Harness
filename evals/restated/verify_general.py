#!/usr/bin/env python3
"""Recompute every expected answer in general.json from data typed in here.

Run from this folder:  python3 verify_general.py
Exits non-zero if any stored answer differs from the recomputed one, if a puzzle
does not have a single best answer, or if a table typed here is not the one that
appears in the question.
"""
import datetime as dt
import json
import math
import re
import sys
from fractions import Fraction as F
from pathlib import Path

HERE = Path(__file__).resolve().parent
CASES = {c['id']: c for c in json.loads((HERE / 'general.json').read_text(encoding='ascii'))}

calc = {}      # id -> recomputed answer
tables = {}    # id -> list of text blocks that must appear verbatim in the prompt


def rows(block, sep):
    out = []
    for line in block.strip('\n').split('\n'):
        out.append([cell.strip() for cell in line.split(sep)])
    return out


def num(x):
    """Fraction -> int when whole, else float (exact to cents)."""
    x = F(x)
    if x.denominator == 1:
        return int(x)
    assert (x * 100).denominator == 1, x
    return float(x)


def money(x):
    x = F(x)
    assert (x * 100).denominator == 1, x
    cents = int(x * 100)
    return '%d.%02d' % divmod(cents, 100)


def hm(s):
    h, m = s.split(':')
    return int(h) * 60 + int(m)


# ---------------------------------------------------------------- w01
PADDLERS = """
P1,Ffion,Aberlyn
P2,Jarek,Coldwater
P3,Sunita,Aberlyn
P4,Marlon,Penhale
P5,Ottoline,Coldwater
P6,Kenji,Strand End
P7,Bridie,Wickham Sands
"""
KIT = """
SK,Sea kayak,24
CN,Canoe,19
PB,Paddleboard,14
DS,Drysuit,9
"""
HIRES = """
H01,P3,SK,2,returned
H02,P1,DS,3,out
H03,P6,CN,1,void
H04,P2,PB,4,returned
H05,P5,SK,1,returned
H06,P4,CN,2,void
H07,P7,PB,2,out
H08,P1,CN,2,returned
H09,P6,SK,3,void
H10,P2,DS,5,out
H11,P3,PB,1,void
H12,P5,CN,3,returned
H13,P7,SK,1,returned
H14,P4,DS,2,returned
H15,P1,SK,1,out
H16,P2,CN,1,returned
"""
town = {r[0]: r[2] for r in rows(PADDLERS, ',')}
rate = {r[0]: int(r[2]) for r in rows(KIT, ',')}
tot = {t: 0 for t in town.values()}
for ref, who, kit, days, status in rows(HIRES, ','):
    assert status in ('returned', 'out', 'void')
    if status != 'void':
        tot[town[who]] += int(days) * rate[kit]
assert 0 in tot.values()
calc['general-w01'] = tot
tables['general-w01'] = [PADDLERS, KIT, HIRES]

# ---------------------------------------------------------------- w02
GUIDES = """
Katya | yes | 93 | 38 | 0
Dorje | yes | 77 | 44 | 1
Runa | yes | 68 | 53 | 0
Aksel | yes | 82 | 41 | 0
Mairead | yes | 86 | 46 | 1
Calum | no | 91 | 52 | 0
Hemi | yes | 77 | 44 | 0
Fabrizio | yes | 88 | 44 | 2
Oksana | yes | 82 | 41 | 0
Iona | yes | 70 | 49 | 1
Birgit | yes | 69 | 47 | 0
Edda | yes | 77 | 44 | 1
Nikolai | yes | 95 | 51 | 3
Leopold | yes | 74 | 41 | 1
Gunnhild | yes | 80 | 44 | 1
Jovan | no | 85 | 50 | 1
Pim | yes | 79 | 39 | 0
"""
g = [(n, c, int(f), int(t), int(i)) for n, c, f, t, i in rows(GUIDES, '|')]
keep = [r for r in g if r[1] == 'yes' and r[2] >= 70 and r[4] <= 1]
keep.sort(key=lambda r: (-r[3], -r[2], r[4], r[0]))
assert len({r[0] for r in g}) == len(g) and len(keep) >= 6
calc['general-w02'] = [r[0] for r in keep[:6]]
tables['general-w02'] = [GUIDES]

# ---------------------------------------------------------------- w03
ROUTES = """
R12,Northfield,84,71.5
R14,Northfield,22,93.0
R19,Northfield,40,78.0
R27,Northfield,61,69.5
R31,Canalbank,25,88.5
R33,Canalbank,96,70.0
R38,Canalbank,47,74.5
R42,Eastgate,58,76.0
R45,Eastgate,24,97.5
R46,Eastgate,35,73.5
R49,Eastgate,72,75.5
R53,Hollins,130,74.0
R57,Hollins,18,41.0
R58,Hollins,45,79.5
R60,Hollins,26,77.0
"""
agg = {}
for route, depot, n, mark in rows(ROUTES, ','):
    n = int(n)
    if n >= 25:
        a = agg.setdefault(depot, [F(0), 0])
        a[0] += n * F(mark)
        a[1] += n
means = {}
for d, (s, n) in agg.items():
    m = s / n
    assert (m * 1000) % 10 != 5, 'exact half at the third decimal'
    means[d] = F(round(m * 100), 100)
best = max(means.values())
top = [d for d in means if means[d] == best]
assert len(top) == 1, means
calc['general-w03'] = '%s %s' % (top[0], money(best))
tables['general-w03'] = [ROUTES]

# ---------------------------------------------------------------- w04
SHIFTS = """
Tobias 13:05-14:00
Wes 19:50-20:50
Noor 06:30-08:10
Signe 16:25-17:50
Kaito 21:20-22:00
Ayla 09:35-11:30
Wes 11:20-12:45
Noor 13:40-15:15
Kaito 05:50-06:20
Signe 18:30-20:05
Tobias 17:00-17:30
Wes 08:10-09:40
Ayla 15:15-16:00
"""
lo, hi = hm('06:45'), hm('21:15')
covered = [False] * (24 * 60)
for line in SHIFTS.strip().split('\n'):
    a, b = line.split()[1].split('-')
    for m in range(hm(a), hm(b)):
        covered[m] = True
empty = [m for m in range(lo, hi) if not covered[m]]
spells = sum(1 for i, m in enumerate(empty) if i == 0 or empty[i - 1] != m - 1)
calc['general-w04'] = '%d/%d' % (len(empty), spells)
tables['general-w04'] = [SHIFTS]

# ---------------------------------------------------------------- w05
METERS = """
E01,20418,20530,no
E02,8830,8980,yes
E03,15102,15375,no
E04,4467,4467,no
E05,31250,31650,yes
E06,9921,10407,no
E07,12044,12111,yes
E08,27705,28230,yes
E09,6388,6589,no
E10,18990,19141,no
E11,2256,2890,yes
"""
total = F(0)
for acct, before, after, hardship in rows(METERS, ','):
    used = int(after) - int(before)
    assert used >= 0
    energy = F(0)
    for unit in range(1, used + 1):        # price each kWh one at a time
        energy += F('0.16') if unit <= 150 else F('0.24') if unit <= 400 else F('0.36')
    if hardship == 'yes':
        energy *= F(3, 4)
    bill = energy + F('11.40')
    assert (bill * 100).denominator == 1
    total += bill
calc['general-w05'] = money(total)
tables['general-w05'] = [METERS]

# ---------------------------------------------------------------- w06
ORDERS = """
T01,Town,4.2,64,no
T02,Region,7.5,130,no
T03,Abroad,5.0,260,no
T04,Town,12.0,200,no
T05,Region,5.1,215,yes
T06,Abroad,9.4,88,yes
T07,Town,5.0,199.99,no
T08,Region,14.8,75,no
T09,Region,8.0,410,no
T10,Abroad,2.3,45,no
T11,Town,6.0,310,yes
T12,Town,10.3,120,yes
T13,Abroad,11.6,500,no
"""
BASE = {'Town': F('3.50'), 'Region': F('5.75'), 'Abroad': F('11.00')}
STEP = {'Town': F('0.90'), 'Region': F('0.90'), 'Abroad': F('1.75')}
total = F(0)
for ref, band, kg, value, rush in rows(ORDERS, ','):
    extra = max(0, math.ceil(F(kg) - 5))
    cost = BASE[band] + extra * STEP[band]
    if rush == 'yes':
        cost *= F('1.4')
    elif F(value) >= 200 and band != 'Abroad':
        cost = F(0)
    assert (cost * 100).denominator == 1
    total += cost
calc['general-w06'] = money(total)
tables['general-w06'] = [ORDERS]

# ---------------------------------------------------------------- w07
RENTS = """
A01,120,2026-04-10,2026-04-10
A02,85,2026-04-24,2026-05-02
A03,300,2026-04-30,2026-05-12
A04,210,2026-05-05,2026-05-01
A05,440,2026-05-20,2026-06-23
A06,64,2026-05-31,2026-06-01
A07,175,2026-06-08,outstanding
A08,520,2026-04-15,2026-06-19
A09,96,2026-06-26,outstanding
A10,250,2026-05-14,2026-05-24
A11,150,2026-06-30,outstanding
"""
total = F(0)
for ref, amount, due, paid in rows(RENTS, ','):
    paid = dt.date(2026, 6, 30) if paid == 'outstanding' else dt.date.fromisoformat(paid)
    late = (paid - dt.date.fromisoformat(due)).days
    if late > 0:
        fee = F('2.50') * min(late, 10) + F('1.20') * max(late - 10, 0)
        total += min(fee, F(15, 100) * int(amount))
calc['general-w07'] = money(total)
tables['general-w07'] = [RENTS]

# ---------------------------------------------------------------- w08
UNITS = """
Calista,Room,1,31
Dov,Locker,10,31
Henrike,Bay,1,14
Henrike,Room,15,31
Ignace,Locker,1,31
Lowri,Bay,10,24
Lowri,Locker,25,31
Mateus,Bay,27,31
Sorrel,Room,3,9
Sorrel,Locker,10,15
"""
MONTHLY = {'Locker': F('77.50'), 'Bay': F(186), 'Room': F(341)}
bills = {}
for who, size, first, last in rows(UNITS, ','):
    nights = int(last) - int(first) + 1
    assert 1 <= nights <= 31
    bills[who] = bills.get(who, F(0)) + MONTHLY[size] * nights / 31
calc['general-w08'] = {w: num(max(v, F(60))) for w, v in bills.items()}
assert any(v < 60 for v in bills.values())
tables['general-w08'] = [UNITS]

# ---------------------------------------------------------------- w09
OPENING = dict(beaker=64, burette=18, clamp=40, flask=52, funnel=27, pipette=130, tongs=22)
LAB_LOG = """
ISSUE pipette 36
ARRIVE flask 24
BROKEN beaker 5
ISSUE clamp 12
RECODE flask=>beaker 10
HANDBACK pipette 8
ISSUE burette 6
ARRIVE tongs 12
ISSUE funnel 9
BROKEN flask 3
ISSUE beaker 21
RECODE funnel=>tongs 4
HANDBACK clamp 5
ISSUE pipette 44
ARRIVE burette 10
BROKEN pipette 7
ISSUE tongs 15
ISSUE flask 18
HANDBACK beaker 2
ISSUE clamp 9
"""
COUNTED = dict(beaker=50, burette=20, clamp=27, flask=45, funnel=13, pipette=51, tongs=24)
book = dict(OPENING)
for line in LAB_LOG.strip().split('\n'):
    op, what, n = line.split()
    n = int(n)
    if op in ('ARRIVE', 'HANDBACK'):
        book[what] += n
    elif op in ('ISSUE', 'BROKEN'):
        book[what] -= n
    else:
        assert op == 'RECODE'
        src, dst = what.split('=>')
        book[src] -= n
        book[dst] += n
    assert all(v >= 0 for v in book.values())
calc['general-w09'] = {k: COUNTED[k] - book[k] for k in book if COUNTED[k] != book[k]}
tables['general-w09'] = [
    LAB_LOG,
    'beaker=64, burette=18, clamp=40, flask=52, funnel=27, pipette=130, tongs=22',
    'beaker=50, burette=20, clamp=27, flask=45, funnel=13, pipette=51, tongs=24',
]

# ---------------------------------------------------------------- w10
TICKETS = """
1 | Halvor Nygaard | halvor@nygaard.example | 07700 900112
2 | Imelda Castellanos | imelda.c@inbox.example |
3 | Rashid Qureshi | rashid.q@inbox.example | 07700-900145
4 | H. Nygaard | h.nygaard@inbox.example | 07700 900 112
5 | Imelda C. | IMELDA.C@Inbox.example | 07700 900178
6 | Beatrix Lund | bea@lundstudio.example | (07700) 900133
7 | Rashid Q. | rq@qureshi.example | 07700 900145
8 | I. Castellanos | castellanos@family.example | 07700.900178
9 | Tobiah Mwangi | tobiah@inbox.example |
10 | Beatrix Lund | beatrix.lund@inbox.example | 07700 900131
11 | Tobiah Mwangi | t.mwangi@inbox.example |
12 | Halvor N. | Halvor@Nygaard.example |
13 | Yevgenia Sokol | y.sokol@inbox.example | 07700 900160
14 | Bea Lund | BEA@LundStudio.example | 07700 900131
15 | Jenny Sokol | jenny@sokol.example | 07700-900-160
16 | Rashid Qureshi | rashid.qureshi@inbox.example | 07700 900154
"""
people = []
for line in TICKETS.strip().split('\n'):
    no, _name, email, phone = [c.strip() for c in line.split('|')]
    people.append((int(no), email.lower(), re.sub(r'\D', '', phone)))
group = {no: no for no, _, _ in people}
changed = True
while changed:                               # relabel until nothing moves
    changed = False
    for a, ea, pa in people:
        for b, eb, pb in people:
            if a < b and (ea == eb or (pa and pa == pb)) and group[a] != group[b]:
                low = min(group[a], group[b])
                old = max(group[a], group[b])
                for k in group:
                    if group[k] == old:
                        group[k] = low
                changed = True
calc['general-w10'] = sorted(set(group.values()))
tables['general-w10'] = [TICKETS]

# ---------------------------------------------------------------- w11
OFFCUTS = """
Copper Pipe | 3.6 m
oak trim | 8 ft
 STEEL ROD | 450 mm
Pvc  Conduit | 12 M
copper  pipe | 3 yd
Oak Trim | 2.25 m | DAMAGED
steel rod | 5 FT
CEDAR BATTEN | 1.8 m
pvc conduit | 4 YD
Steel  Rod | 0.75 M
cedar batten | 14 ft | DAMAGED
COPPER PIPE | 1200 MM
Oak  Trim | 2 Yd
Cedar Batten | 6 Ft
pvc conduit | 2 ft
oak trim | 950 mm
"""
MM = {'mm': 1, 'm': 1000, 'yd': 914, 'ft': 305}
lengths = {}
for line in OFFCUTS.strip('\n').split('\n'):
    parts = [p.strip() for p in line.split('|')]
    if len(parts) == 3:
        assert parts[2] == 'DAMAGED'
        continue
    name = ' '.join(parts[0].lower().split())
    qty, unit = parts[1].split()
    mm = F(qty) * MM[unit.lower()]
    assert mm.denominator == 1
    lengths[name] = lengths.get(name, 0) + int(mm)
calc['general-w11'] = lengths
tables['general-w11'] = [OFFCUTS]

# ---------------------------------------------------------------- w12
KEYPAD = """
11:40:05 hadley WRONG
11:41:30 voss WRONG
11:42:10 hadley WRONG
11:43:00 quimby CORRECT
11:43:45 voss WRONG
11:45:20 hadley CORRECT
11:46:10 imre WRONG
11:47:50 voss WRONG
11:49:15 imre WRONG
11:50:40 hadley WRONG
11:51:05 quimby WRONG
11:52:30 voss CORRECT
11:53:25 imre WRONG
11:54:00 hadley WRONG
11:55:35 quimby WRONG
11:56:20 imre WRONG
11:57:10 hadley WRONG
11:58:45 quimby WRONG
11:59:30 imre WRONG
12:00:40 hadley WRONG
12:01:15 imre WRONG
12:02:00 hadley WRONG
12:03:10 quimby WRONG
"""
history = {}
blocked = []
prev = -1
for line in KEYPAD.strip().split('\n'):
    stamp, who, result = line.split()
    h, m, s = map(int, stamp.split(':'))
    t = h * 3600 + m * 60 + s
    assert t > prev
    prev = t
    history.setdefault(who, []).append((t, result))
    last = history[who][-3:]
    if (len(last) == 3 and all(r == 'WRONG' for _, r in last)
            and last[-1][0] - last[0][0] <= 6 * 60 and who not in [b[0] for b in blocked]):
        blocked.append((who, stamp))
assert len(blocked) >= 2      # someone else is blocked later, so "first" matters
calc['general-w12'] = '%s %s' % blocked[0]
tables['general-w12'] = [KEYPAD]

# ---------------------------------------------------------------- w13
PLOTS = """
Thackeray | Mill Race | 18 | paid
Okonkwo | Glebe Field | 7 | paid
Vasquez | Mill Race | 4 | overdue
Lindqvist | Station Bank | 112 | paid
Abernathy | Glebe Field | 23 | paid
Moreau | Quarry End | 9 | vacated
Szabo | Mill Race | 31 | paid
Finnegan | Station Bank | 105 | waived
Ito | Glebe Field | 15 | paid
Castellan | Quarry End | 2 | overdue
Baptiste | Station Bank | 120 | paid
Nakamura | Mill Race | 26 | vacated
Rosenthal | Mill Race | 9 | paid
Dlamini | Station Bank | 98 | paid
"""
sites = {}
for holder, site, plot, rent in rows(PLOTS, '|'):
    if rent == 'paid':
        sites.setdefault(site, []).append({'holder': holder, 'plot': int(plot)})
for v in sites.values():
    v.sort(key=lambda r: -r['plot'])
    assert len({r['plot'] for r in v}) == len(v)
calc['general-w13'] = sites
tables['general-w13'] = [PLOTS]

# ---------------------------------------------------------------- w14
CONTRACTS = """
K1,2027-10-04,2027-10-15
K2,2027-10-21,2027-11-03
K3,2027-10-30,2027-11-07
K4,2027-11-18,2027-11-22
K5,2027-11-20,2027-11-21
K6,2027-11-15,2027-12-24
K7,2027-12-06,2027-12-10
K8,2027-10-01,2027-10-01
"""
CLOSED = [dt.date(2027, 10, 25), dt.date(2027, 11, 19), dt.date(2027, 12, 8)]
assert dt.date(2027, 10, 1).weekday() == 4          # a Friday, as the question says
assert all(d.weekday() < 5 for d in CLOSED)
counts = {}
for code, a, b in rows(CONTRACTS, ','):
    d, end = dt.date.fromisoformat(a), dt.date.fromisoformat(b)
    n = 0
    while d <= end:
        if d.weekday() < 5 and d not in CLOSED:
            n += 1
        d += dt.timedelta(days=1)
    counts[code] = n
calc['general-w14'] = counts
tables['general-w14'] = [CONTRACTS]

# ---------------------------------------------------------------- w15
FILES = """
14032026 Kiln Log v1.2 #3.CSV
02112025 Glaze Recipes Final.DOCX
11022025 Studio Rules rev.B #1.Pdf
30092025 Open Day Poster.PNG
05012026 Members List #2.ODS
19122025 Insurance Cert 2025.26 #4.PDF
01062026 Wheel No.3 Service Notes.TXT
23042026 Clay Order.xlsx
07082025 Raku Firing Photos #10.Zip
"""
renamed = []
for line in FILES.strip().split('\n'):
    stamp, rest = line[:8], line[9:]
    assert line[8] == ' ' and stamp.isdigit()
    day, month, year = stamp[:2], stamp[2:4], stamp[4:]
    dt.date(int(year), int(month), int(day))
    title, ext = rest.rsplit('.', 1)
    title = re.sub(r' #\d+$', '', title)
    assert '#' not in title and '_' not in title and '-' not in title
    title = title.lower().replace(' ', '-').replace('.', '-')
    assert '--' not in title
    renamed.append(((year, month, day), '%s-%s-%s_%s.%s' % (year, month, day, title, ext.lower())))
assert len({k for k, _ in renamed}) == len(renamed)
calc['general-w15'] = [name for _, name in sorted(renamed)]
tables['general-w15'] = [FILES]
# the worked example in the question must follow the same rules
EXAMPLE_15 = ('09052024 Old Notes v0.9 #12.Md', '2024-05-09_old-notes-v0-9.md')

# ---------------------------------------------------------------- w16
LENSES = """
Greta Lindholm | Associate | 85mm portrait lens | 2027-07-02
Babajide Omotoso | Full | macro lens | 2027-06-28
Carys Pugh | Associate | fisheye lens | 2027-07-30
Dmitar Kovac | Full | 300mm telephoto lens | 2027-06-30
Noelani Kahale | Associate | tilt-shift lens | 2027-08-21
Ruairi Madden | Full | wide-angle zoom | 2027-07-15
"""
TODAY = dt.date(2027, 8, 18)
MONTHS = 'Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split()
late = []
for member, tier, lens, back in rows(LENSES, '|'):
    late.append(((TODAY - dt.date.fromisoformat(back)).days, member, tier, lens, dt.date.fromisoformat(back)))
late.sort(reverse=True)
assert late[0][0] > late[1][0] > 0
days, member, tier, lens, back = late[0]
owed = min(days * {'Full': F('0.45'), 'Associate': F('0.80')}[tier], F(20))
calc['general-w16'] = ('%s, the %s you borrowed should have come back on %02d %s %d; that was %d days ago. '
                       'You currently owe $%s.' % (member.split()[0], lens, back.day, MONTHS[back.month - 1],
                                                   back.year, days, money(owed)))
tables['general-w16'] = [LENSES]

# ---------------------------------------------------------------- w17
QUIZ = """
1 | Benedetta | - | 34 | 41
2 | Kwabena | 38 | 36 | 39
3 | Isidore | 35 | 40 | 37
4 | Philippa | 33 | 34 | 44
5 | Zoran | 31 | 37 | 30
6 | Makena | 35 | 31 | 45
7 | Torvald | 37 | 42 | 43
"""
q = {int(r[0]): (r[1], r[2], int(r[3]), int(r[4])) for r in rows(QUIZ, '|')}


def play(a, b, col):
    sa, sb = int(q[a][col]), int(q[b][col])
    if sa != sb:
        return a if sa > sb else b
    return max(a, b)                      # level scores: the larger ranking number goes on


semi_a = play(1, play(4, 5, 1), 2)
semi_b = play(play(2, 7, 1), play(3, 6, 1), 2)
champ = play(semi_a, semi_b, 3)
other = semi_b if champ == semi_a else semi_a
calc['general-w17'] = '%s/%s' % (q[champ][0], q[other][0])
tables['general-w17'] = [QUIZ]

# ---------------------------------------------------------------- w18
RESULTS = """
Marlins v Gannets: 2-3
Gannets v Plovers: 1-3
Gannets v Marlins: 1-0
Marlins v Plovers: 1-2
Shrikes v Marlins: 1-3
Plovers v Marlins: 2-1
Shrikes v Plovers: 0-0
Gannets v Shrikes: 1-1
Marlins v Shrikes: 0-0
Plovers v Shrikes: 1-1
Plovers v Gannets: 1-2
Shrikes v Gannets: 1-1
"""
st = {}
seen = set()
for line in RESULTS.strip().split('\n'):
    m = re.fullmatch(r'(\w+) v (\w+): (\d+)-(\d+)', line)
    home, away, hg, ag = m[1], m[2], int(m[3]), int(m[4])
    assert (home, away) not in seen
    seen.add((home, away))
    for t in (home, away):
        st.setdefault(t, dict(pts=0, gf=0, ga=0))
    st[home]['gf'] += hg; st[home]['ga'] += ag
    st[away]['gf'] += ag; st[away]['ga'] += hg
    if hg > ag:
        st[home]['pts'] += 3
    elif ag > hg:
        st[away]['pts'] += 4          # an away win is worth one more
    else:
        st[home]['pts'] += 1; st[away]['pts'] += 1
assert len(st) == 4 and len(seen) == 12
order = sorted(st, key=lambda t: (-st[t]['pts'], -(st[t]['gf'] - st[t]['ga']), st[t]['ga'], t))
calc['general-w18'] = [[t, st[t]['pts']] for t in order]
tables['general-w18'] = [RESULTS]

# ---------------------------------------------------------------- w19
WALKERS = ['Aroha', 'Bertrand', 'Chiamaka', 'Dusan', 'Eilidh', 'Faisal', 'Greetje']
COSTS = """
420 | Aroha | everybody
96 | Dusan | Dusan, Faisal, Greetje
75 | Chiamaka | Aroha, Bertrand, Eilidh, Faisal, Greetje
252 | Eilidh | everybody
64 | Bertrand | Bertrand, Chiamaka
90 | Faisal | Aroha, Dusan, Eilidh
161 | Bertrand | everybody
120 | Greetje | Greetje, Aroha, Chiamaka, Dusan
54 | Aroha | Chiamaka, Eilidh
132 | Dusan | Bertrand, Dusan, Eilidh, Faisal, Chiamaka, Greetje
48 | Faisal | Faisal, Bertrand, Greetje
"""
net = {w: F(0) for w in WALKERS}
for cost, payer, sharers in rows(COSTS, '|'):
    names = WALKERS if sharers == 'everybody' else [s.strip() for s in sharers.split(',')]
    assert len(set(names)) == len(names) and set(names) <= set(WALKERS) and payer in WALKERS
    net[payer] += int(cost)
    for n in names:
        net[n] -= F(int(cost), len(names))
assert sum(net.values()) == 0
calc['general-w19'] = {w: num(v) for w, v in net.items()}
tables['general-w19'] = [COSTS]

# ---------------------------------------------------------------- w20
ROTA = """
Bronagh,Mon,07:00,11:30
Bronagh,Wed,06:30,15:00
Bronagh,Fri,07:00,11:45
Cyprian,Tue,09:00,19:15
Cyprian,Sat,08:00,16:00
Leilani,Mon,08:00,18:00
Leilani,Tue,12:00,16:30
Leilani,Sun,10:00,17:45
Thibault,Mon,06:00,10:00
Thibault,Wed,05:45,14:15
Thibault,Thu,05:45,10:30
Thibault,Fri,06:00,17:00
Zofia,Mon,12:00,20:30
Zofia,Tue,13:00,21:00
Zofia,Sat,13:15,18:00
"""
HOURLY = {'Bronagh': F('16.80'), 'Cyprian': F('20.00'), 'Leilani': F('22.40'),
          'Thibault': F('18.40'), 'Zofia': F('24.80')}
pay = {}
for who, day, a, b in rows(ROTA, ','):
    minutes = hm(b) - hm(a)
    assert minutes > 0
    if minutes > 270:                      # longer than four and a half hours
        minutes -= 15
    hours = F(minutes, 60)
    if day == 'Mon':
        earned = hours * HOURLY[who] * 2
    else:
        normal = min(hours, F(15, 2))
        earned = normal * HOURLY[who] + (hours - normal) * HOURLY[who] * F(3, 2)
    pay[who] = pay.get(who, F(0)) + earned
calc['general-w20'] = {w: num(v) for w, v in pay.items()}
tables['general-w20'] = [ROTA]

# ================================================================ checks
def same(a, b):
    if isinstance(a, dict) and isinstance(b, dict):
        return a.keys() == b.keys() and all(same(a[k], b[k]) for k in a)
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(same(x, y) for x, y in zip(a, b))
    return isinstance(a, bool) == isinstance(b, bool) and type(a) in (int, float, str) \
        and type(b) in (int, float, str) and a == b


def main():
    if '--show' in sys.argv:
        for k in sorted(calc):
            print(k, json.dumps(calc[k]))
        return 0
    bad = 0
    ids = ['general-w%02d' % i for i in range(1, 21)]
    if list(CASES) != ids or sorted(calc) != ids:
        print('FAIL: ids are not general-w01 .. general-w20 in order')
        bad += 1
    for cid in ids:
        case = CASES.get(cid)
        if case is None:
            continue
        problems = []
        if not same(case['expect'], calc[cid]):
            problems.append('stored %r, recomputed %r' % (case['expect'], calc[cid]))
        prompt = case['prompt']
        for block in tables[cid]:
            if block.strip('\n') not in prompt:
                problems.append('table typed in the checker is not in the prompt: %r' % block.strip('\n')[:40])
        if not prompt.isascii() or len(prompt.encode()) > 4000:
            problems.append('prompt is not plain ASCII of at most 4000 bytes')
        if cid == 'general-w15' and not all(part in prompt for part in EXAMPLE_15):
            problems.append('worked example differs from the checker')
        if problems:
            bad += 1
            print('FAIL', cid, '; '.join(problems))
        else:
            print('ok  ', cid, json.dumps(calc[cid]))
    print('%d of %d answers confirmed' % (len(ids) - bad, len(ids)))
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main())
