#!/usr/bin/env python3
"""Independent re-computation of every answer in general.json.

Nothing is imported from build_general.py. Each solver reads only the data
lines of the finished prompt text (so a typo in a prompt shows up here) and
applies the rules as they are worded in that prompt.
"""
import json
import os
import re
import sys
from collections import defaultdict
from datetime import date, timedelta
from fractions import Fraction

HERE = os.path.dirname(os.path.abspath(__file__))
SOLVERS = {}


def solver(n):
    def deco(fn):
        SOLVERS['general-v%02d' % n] = fn
        return fn
    return deco


def blocks(prompt):
    """Paragraphs of the prompt (blank-line separated), each as a list of lines."""
    return [b.split('\n') for b in prompt.split('\n\n')]


def tail(prompt):
    return blocks(prompt)[-1]


def cents(text):
    return Fraction(text)


def clean(x):
    return int(x) if x == int(x) else round(float(x), 2)


def two(x):
    q = int(round(x * 100))
    assert Fraction(q, 100) == x, 'not exact to the cent: %r' % x
    return '%d.%02d' % divmod(q, 100)


def minutes(hhmm):
    h, m = hhmm.split(':')
    return 60 * int(h) + int(m)


@solver(1)
def s01(p):
    bl = blocks(p)
    riders, shops, signs = bl[-3], bl[-2], bl[-1]
    assert riders[0] == 'Riders' and shops[0] == 'Workshops' and signs[0] == 'Sign-ups'
    village, fee, takings = {}, {}, {}
    for line in riders[2:]:
        rid, _, v = line.split(',')
        village[rid] = v
        takings[v] = 0
    for line in shops[2:]:
        code, _, f = line.split(',')
        fee[code] = int(f)
    for line in signs[2:]:
        _, rid, code, places, status = line.split(',')
        assert status in ('settled', 'owing', 'withdrawn')
        if status in ('settled', 'owing'):
            takings[village[rid]] += int(places) * fee[code]
    return takings


@solver(2)
def s02(p):
    keep = []
    for line in tail(p)[1:]:
        name, aid, punct, sessions, complaints = [x.strip() for x in line.split('|')]
        if aid == 'yes' and int(punct) >= 92 and int(complaints) <= 3:
            keep.append((name, int(punct), int(sessions), int(complaints)))
    # stable multi-pass sort, least significant key first
    keep.sort(key=lambda r: r[0])
    keep.sort(key=lambda r: r[1], reverse=True)
    keep.sort(key=lambda r: r[3])
    keep.sort(key=lambda r: r[2], reverse=True)
    return [r[0] for r in keep[:4]]


@solver(3)
def s03(p):
    prod, count = defaultdict(Fraction), defaultdict(int)
    for line in tail(p)[1:]:
        _, region, n, avg = line.split(',')
        if int(n) < 30:
            continue
        prod[region] += int(n) * Fraction(avg)
        count[region] += int(n)
    scored = sorted(((prod[r] / count[r], r) for r in prod), reverse=True)
    assert scored[0][0] - scored[1][0] > Fraction(1, 100)
    return '%s %.2f' % (scored[0][1], float(scored[0][0]))


@solver(4)
def s04(p):
    opens, shuts = minutes('08:15'), minutes('20:30')
    spans = []
    for line in tail(p):
        m = re.fullmatch(r'\w+ (\d\d:\d\d)-(\d\d:\d\d)', line)
        a, b = max(minutes(m.group(1)), opens), min(minutes(m.group(2)), shuts)
        if a < b:
            spans.append((a, b))
    spans.sort()
    gaps, reach = [], opens
    for a, b in spans:          # sweep with interval merging
        if a > reach:
            gaps.append(a - reach)
        reach = max(reach, b)
    if reach < shuts:
        gaps.append(shuts - reach)
    return '%d/%d' % (sum(gaps), len(gaps))


@solver(5)
def s05(p):
    total = Fraction(0)
    for line in tail(p)[1:]:
        _, opening, closing, assist = line.split(',')
        units = int(closing) - int(opening)
        owed = Fraction(0)
        for u in range(1, units + 1):       # price unit by unit
            owed += Fraction('0.80') if u <= 20 else Fraction('1.40') if u <= 50 else Fraction('2.20')
        if assist == 'yes':
            owed -= owed * 15 / 100
        total += owed + Fraction('7.25')
    return two(total)


@solver(6)
def s06(p):
    start = {'North': '5.50', 'South': '7.00', 'Islands': '12.00'}
    step = {'North': '1.25', 'South': '1.25', 'Islands': '2.50'}
    total = Fraction(0)
    for line in tail(p)[1:]:
        _, region, kg, worth, priority = line.split(',')
        grams = int(Fraction(kg) * 1000)
        extra_kg = 0 if grams <= 3000 else -((3000 - grams) // 1000)   # ceiling of the excess
        cost = Fraction(start[region]) + extra_kg * Fraction(step[region])
        if priority == 'yes':
            cost = cost * Fraction(16, 10)
        elif Fraction(worth) >= 120 and region != 'Islands':
            cost = Fraction(0)
        total += cost
    return two(total)


@solver(7)
def s07(p):
    total = Fraction(0)
    for line in tail(p)[1:]:
        _, amount, due, settled = line.split(',')
        if settled == 'open':
            settled = '2026-11-30'
        y1, m1, d1 = map(int, due.split('-'))
        y2, m2, d2 = map(int, settled.split('-'))
        late = date(y2, m2, d2).toordinal() - date(y1, m1, d1).toordinal()
        charge = Fraction(0)
        for day in range(1, late + 1):
            charge += Fraction(3) if day <= 7 else Fraction('1.75')
        total += min(charge, Fraction(int(amount), 5))
    return two(total)


@solver(8)
def s08(p):
    price = {'Dinghy': 182, 'Cruiser': 266, 'Yacht': 434}
    bill = {}
    for line in tail(p)[1:]:
        owner, berth, first, last = line.split(',')
        days = len(range(int(first), int(last) + 1))
        bill[owner] = bill.get(owner, 0) + Fraction(price[berth]) * days / 28
    return {o: clean(v if v >= 70 else Fraction(70)) for o, v in bill.items()}


@solver(9)
def s09(p):
    bl = blocks(p)
    start_line, moves, hand_line = bl[-3][0], bl[-2], bl[-1][0]
    assert start_line.startswith('Starting: ') and moves[0] == 'Movements:' and hand_line.startswith('Hand count: ')
    pairs = lambda text: {k: int(v) for k, v in re.findall(r'(\w+)=(\d+)', text)}
    have, hand = pairs(start_line), pairs(hand_line)
    for line in moves[1:]:
        m = re.fullmatch(r'RELABEL (\w+)->(\w+) (\d+)', line)
        if m:
            have[m.group(1)] -= int(m.group(3))
            have[m.group(2)] += int(m.group(3))
            continue
        verb, item, qty = line.split(' ')
        sign = {'DELIVERY': 1, 'REFUND': 1, 'SOLD': -1, 'DAMAGED': -1}[verb]
        have[item] += sign * int(qty)
    assert set(have) == set(hand)
    return {k: hand[k] - have[k] for k in hand if hand[k] != have[k]}


@solver(10)
def s10(p):
    entries = []
    for line in tail(p)[1:]:
        cells = [c.strip() for c in line.split('|')]
        assert len(cells) == 4
        entries.append((int(cells[0]), cells[2].casefold(), re.sub(r'\D', '', cells[3])))
    # flood fill over the "same entrant" graph
    group = {}
    for num, _, _ in entries:
        if num in group:
            continue
        group[num] = num
        todo = [num]
        while todo:
            cur = todo.pop()
            _, mail, phone = next(e for e in entries if e[0] == cur)
            for other, mail2, phone2 in entries:
                if other not in group and (mail == mail2 or (phone != '' and phone == phone2)):
                    group[other] = num
                    todo.append(other)
    return sorted({min(n for n in group if group[n] == g) for g in set(group.values())})


@solver(11)
def s11(p):
    per = {'l': 1000, 'ml': 1, 'gal': 3785, 'pt': 473}
    totals = {}
    for line in tail(p):
        if 'SENT BACK' in line:
            assert line.rstrip().endswith(', SENT BACK')
            continue
        m = re.fullmatch(r'\s*(.+?)\s*,\s*([\d.]+)\s+([A-Za-z]+)\s*', line)
        name = re.sub(r'\s+', ' ', m.group(1)).lower()
        amount = Fraction(m.group(2)) * per[m.group(3).lower()]
        assert amount.denominator == 1
        totals[name] = totals.get(name, 0) + int(amount)
    return totals


@solver(12)
def s12(p):
    streak = defaultdict(list)          # times of the current unbroken DENIED streak
    for line in tail(p):
        stamp, badge, outcome = line.split(' ')
        h, m, s = map(int, stamp.split(':'))
        now = h * 3600 + m * 60 + s
        if outcome == 'GRANTED':
            streak[badge] = []
            continue
        assert outcome == 'DENIED'
        streak[badge].append(now)
        if len(streak[badge]) >= 4 and now - streak[badge][-4] <= 15 * 60:
            return '%s %s' % (badge, stamp)
    return None


@solver(13)
def s13(p):
    grouped = defaultdict(list)
    for line in tail(p)[1:]:
        plate, park, bay, state = [c.strip() for c in line.split('|')]
        if state == 'valid':
            grouped[park].append((int(bay), plate))
    return {park: [{'plate': pl, 'bay': bay} for bay, pl in sorted(v)] for park, v in grouped.items()}


@solver(14)
def s14(p):
    shut = {'2026-09-21', '2026-10-12', '2026-11-11'}
    month_len = {9: 30, 10: 31, 11: 30}
    names = ['Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun', 'Mon']   # 2026-09-01 is a Tuesday

    def serial(iso):            # days since 2026-09-01, without the datetime module
        y, m, d = map(int, iso.split('-'))
        assert y == 2026
        return sum(month_len[k] for k in range(9, m)) + d - 1
    shut_serials = {serial(s) for s in shut}
    out = {}
    for line in tail(p)[1:]:
        code, first, last = line.split(',')
        out[code] = sum(1 for n in range(serial(first), serial(last) + 1)
                        if names[n % 7] not in ('Sat', 'Sun') and n not in shut_serials)
    # cross-check the hand-rolled calendar against datetime
    assert date(2026, 9, 1).strftime('%a') == 'Tue'
    assert all((date(2026, 9, 1) + timedelta(days=serial(s))).isoformat() == s for s in shut)
    return out


@solver(15)
def s15(p):
    renamed = []
    for old in tail(p):
        m = re.fullmatch(r'(\d\d)\.(\d\d)\.(\d{4}) (.+)\.(\w+)', old)
        month, day, year, title, ext = m.groups()
        title = re.sub(r' \[\d+\]', '', title)
        title = re.sub(r'[ -]', '_', title).lower()
        renamed.append(((int(year), int(month), int(day)),
                        '%s-%s-%s__%s.%s' % (year, month, day, title, ext.lower())))
    renamed.sort(key=lambda t: t[0], reverse=True)
    return [name for _, name in renamed]


@solver(16)
def s16(p):
    month_names = 'January February March April May June July August September October November December'.split()
    today = date(2026, 11, 23)
    worst = None
    for line in tail(p)[1:]:
        hirer, account, item, due = [c.strip() for c in line.split('|')]
        y, m, d = map(int, due.split('-'))
        late = (today - date(y, m, d)).days
        if worst is None or late > worst[0]:
            worst = (late, hirer, account, item, (y, m, d))
    late, hirer, account, item, (y, m, d) = worst
    per_day = {'Trade': Fraction('1.40'), 'Casual': Fraction('2.25')}[account]
    charge = min(late * per_day, Fraction(60))
    return ('Dear {0}, the {1} was due back on {2} {3}, {4}, which makes it {5} days late. Late charge so far: ${6}'
            .format(hirer.split(' ')[0], item, month_names[m - 1], d, y, late, two(charge)))


@solver(17)
def s17(p):
    time_of, name_of = {}, {}
    for line in tail(p)[1:]:
        seed, driver, heat, semi, final = [c.strip() for c in line.split('|')]
        name_of[int(seed)] = driver
        time_of[int(seed)] = {'heat': heat, 'semi': semi, 'final': final}

    def race(a, b, rnd):
        ta, tb = Fraction(time_of[a][rnd]), Fraction(time_of[b][rnd])
        if ta != tb:
            return a if ta < tb else b
        return max(a, b)
    assert time_of[1]['heat'] == 'bye' and time_of[2]['heat'] == 'bye'
    semi_a = race(1, race(4, 5, 'heat'), 'semi')
    semi_b = race(2, race(3, 6, 'heat'), 'semi')
    champ = race(semi_a, semi_b, 'final')
    loser = semi_a if champ == semi_b else semi_b
    return '%s/%s' % (name_of[champ], name_of[loser])


@solver(18)
def s18(p):
    pts, wins, diff = defaultdict(int), defaultdict(int), defaultdict(int)
    for line in tail(p):
        m = re.fullmatch(r'(\w+) (\d+)-(\d+) (\w+)', line)
        home, hg, ag, away = m.group(1), int(m.group(2)), int(m.group(3)), m.group(4)
        diff[home] += hg - ag
        diff[away] += ag - hg
        if hg == ag:
            pts[home] += 2
            pts[away] += 2
        else:
            winner, loser = (home, away) if hg > ag else (away, home)
            pts[winner] += 4
            wins[winner] += 1
            pts[loser] += 1 if abs(hg - ag) == 1 else 0
    teams = sorted(diff)                                    # A to Z
    teams.sort(key=lambda t: diff[t], reverse=True)
    teams.sort(key=lambda t: wins[t], reverse=True)
    teams.sort(key=lambda t: pts[t], reverse=True)
    return [[t, pts[t]] for t in teams]


@solver(19)
def s19(p):
    group = ['Anika', 'Bolaji', 'Cathal', 'Daisuke', 'Elif', 'Frode']
    paid = {g: Fraction(0) for g in group}
    owes = {g: Fraction(0) for g in group}
    for line in tail(p)[1:]:
        payer, dollars, among = [c.strip() for c in line.split('|')]
        sharers = group if among == 'all' else [s.strip() for s in among.split(',')]
        assert set(sharers) <= set(group) and len(set(sharers)) == len(sharers)
        paid[payer] += int(dollars)
        for s in sharers:
            owes[s] += Fraction(int(dollars), len(sharers))
    return {g: clean(paid[g] - owes[g]) for g in group}


@solver(20)
def s20(p):
    hourly = {'Ignatius': Fraction('16.00'), 'Marit': Fraction('19.20'), 'Deshawn': Fraction('20.80'),
              'Xiomara': Fraction('24.00')}
    gross = {}
    for line in tail(p)[1:]:
        name, day, start, finish = line.split(',')
        worked = minutes(finish) - minutes(start)
        paid = worked - 45 if worked > 5 * 60 else worked
        per_min = hourly[name] / 60
        if day in ('Sat', 'Sun'):
            amount = paid * per_min * Fraction(175, 100)
        else:
            assert day in ('Mon', 'Tue', 'Wed', 'Thu', 'Fri')
            normal = min(paid, 7 * 60)
            amount = normal * per_min + (paid - normal) * per_min * Fraction(3, 2)
        gross[name] = gross.get(name, 0) + amount
    return {k: clean(v) for k, v in gross.items()}


def main():
    tasks = json.load(open(os.path.join(HERE, 'general.json')))
    good = 0
    for t in tasks:
        got = SOLVERS[t['id']](t['prompt'])
        same = got == t['expect'] and type(got) is type(t['expect'])
        if isinstance(got, dict) and same:
            same = all(type(got[k]) is type(t['expect'][k]) for k in got)
        good += same
        print('%s %s %s' % (t['id'], 'ok ' if same else 'MISMATCH', json.dumps(got)))
        if not same:
            print('    file has: %s' % json.dumps(t['expect']))
    ids = [t['id'] for t in tasks]
    assert ids == ['general-v%02d' % i for i in range(1, 21)], ids
    print('general: %d of %d answers match the file' % (good, len(tasks)))
    return 0 if good == len(tasks) else 1


if __name__ == '__main__':
    sys.exit(main())
