"""Enumerates the possibilities for every question of reasoning.json; each must have exactly one solution, the stored answer."""
import datetime as dt
import json
import os
import sys
from collections import Counter, deque
from fractions import Fraction as F
from itertools import combinations, permutations, product

HERE = os.path.dirname(os.path.abspath(__file__))


def hm(minutes):
    """Minutes after midnight, as HH:MM; must be a whole number of minutes."""
    minutes = F(minutes)
    assert minutes.denominator == 1
    return f'{int(minutes) // 60 % 24:02d}:{int(minutes) % 60:02d}'


def at(text):
    h, m = text.split(':')
    return int(h) * 60 + int(m)


def reach(events, goal=1):
    """Time at which the level reaches goal, for [(time, change of rate)]."""
    level, rate, now = F(0), F(0), None
    for t, change in sorted(events):
        if now is not None:
            if rate > 0 and level + rate * (t - now) >= goal:
                return now + (goal - level) / rate
            level += rate * (t - now)
        assert level >= 0
        now, rate = t, rate + change
    return now + (goal - level) / rate


def r01():
    return [{'rye': r, 'white': w, 'spelt': s} for s in range(96) for w in range(96 - s) for r in [95 - s - w]
            if 6 * r + 4 * w + 9 * s == 530 and w == 3 * s - 7]


def r02():
    return [str(a) for a in range(1, 28) for b in range(1, 28 - a) for c in [28 - a - b]
            if c >= 1 and 2 * a + 5 * b + 9 * c == 130 and c > b]


def r03():
    return [hm(reach([(at('13:10'), F(1, 360)), (at('14:00'), F(1, 540)),
                      (at('13:40'), F(-1, 720)), (at('14:50'), F(1, 720))]))]


def r04():
    ines, paul, rosa = F(1, 720), F(1, 360), F(1, 480)
    return [hm(reach([(at('06:40'), ines + paul + rosa), (at('07:46'), -rosa), (at('09:10'), -ines - paul),
                      (at('09:35'), ines), (at('10:20'), paul)]))]


def r05():
    start = dt.datetime(2027, 3, 3, 9, 25)  # a Wednesday, in Hallam time
    assert start.strftime('%A') == 'Wednesday'
    end = start + dt.timedelta(hours=11, minutes=50) + dt.timedelta(hours=4, minutes=15) + dt.timedelta(hours=8, minutes=35)
    return [(end + dt.timedelta(hours=-4 - 7)).strftime('%A %H:%M')]


def r06():
    start = at('05:00')

    def true_when_fast_shows(shown):
        return start + F(shown - start) * 60 / 64
    fix, end = true_when_fast_shows(at('13:00')), true_when_fast_shows(at('20:28'))
    return [hm(fix + (end - fix) * F(58, 60))]


def r07():
    assert dt.date(2032, 1, 1).strftime('%A') == 'Thursday'
    days = [dt.date(2033, 5, d) for d in range(1, 32)]
    return [max(d for d in days if d.weekday() == 0).isoformat()]


def r08():
    day, count = dt.date(2027, 3, 20), 0
    assert day.strftime('%A') == 'Saturday'
    while count < 13:
        day += dt.timedelta(1)
        count += day.weekday() not in (6, 0) and day not in (dt.date(2027, 3, 26), dt.date(2027, 4, 7))
    return [day.isoformat()]


def r09():
    return [str(c) for c in range(1, 2000) if c * F(160, 100) * F(80, 100) * F(95, 100) * F(110, 100) == F('167.20')]


def r10():
    salt = F(50) * 30 / 100
    salt = salt * F(30, 50) + 20 * F(60, 100)
    salt = salt * F(25, 50)
    share = salt / 50 * 100
    assert share.denominator == 1
    return [str(share)]


def r11():
    who = ['Bilal', 'Greta', 'Nuno', 'Sora']
    found = []
    for tools in permutations(['cello', 'drums', 'flute', 'piano']):
        for days in permutations(['Monday', 'Tuesday', 'Thursday', 'Friday']):
            t, d = dict(zip(who, tools)), dict(zip(who, days))
            on = dict(zip(tools, days))
            if (on['drums'] == 'Friday' and d['Greta'] == 'Tuesday' and t['Nuno'] not in ('cello', 'drums')
                    and on['piano'] not in ('Monday', 'Tuesday') and t['Sora'] not in ('drums', 'piano')
                    and d['Bilal'] != 'Thursday' and on['flute'] != 'Tuesday'):
                found.append(t)
    return found


def r12():
    people = ['Anouk', 'Boris', 'Celia', 'Dmitri', 'Elif']
    found = []
    for p in permutations(range(1, 6)):
        a, b, c, d, e = p
        for cat, dog, owl, fox, hen in permutations(range(1, 6)):
            if (owl == 2 and b == fox + 1 and abs(a - e) == 1 and d in (1, 5) and dog < cat
                    and abs(hen - c) == 1 and a != cat and c > d and cat != 5 and e > a):
                found.append([people[p.index(i)] for i in range(1, 6)])
    return [list(x) for x in sorted(set(map(tuple, found)))]


def r13():
    names = ['Ravi', 'Tess', 'Ugo', 'Vera', 'Will', 'Yara']
    found = []
    for o in permutations(names):
        i = {n: o.index(n) for n in names}
        if (i['Tess'] < i['Ugo'] and i['Vera'] == i['Ravi'] + 1 and abs(i['Will'] - i['Ugo']) == 3
                and i['Yara'] not in (0, 5) and i['Ugo'] < i['Ravi'] and i['Will'] != 5 and abs(i['Tess'] - i['Ugo']) != 1):
            found.append(list(o))
    return found


def r14():
    found = []
    for gus, hal, ivy, jan, kit in product([True, False], repeat=5):
        lies = [gus, hal, ivy, jan, kit].count(False)
        if (gus == (hal != jan) and hal == (not ivy and not kit) and ivy == (lies >= 3)
                and jan == (not kit) and kit == (ivy != gus)):
            found.append([n for n, v in zip(['Gus', 'Hal', 'Ivy', 'Jan', 'Kit'], [gus, hal, ivy, jan, kit]) if not v])
    return found


def r15():
    found = []
    for x in ['Mo', 'Nia', 'Oscar', 'Petra', 'Quinn']:
        said = [x in ('Nia', 'Petra'), x == 'Oscar', x not in ('Mo', 'Oscar'), x != 'Quinn', x in ('Oscar', 'Mo')]
        if sum(said) == 1:
            found.append(x)
    return found


def shortest(roads, a, b):
    best = {a: 0}
    while True:
        new = dict(best)
        for (x, y), d in roads.items():
            for p, q in ((x, y), (y, x)):
                if p in new and new[p] + d < new.get(q, 10 ** 9):
                    new[q] = new[p] + d
        if new == best:
            return best[b]
        best = new


def r16():
    text = 'A-B 5, A-C 8, B-D 9, B-E 14, C-D 4, C-F 13, D-E 3, D-G 11, E-H 10, F-G 2, G-H 6'
    roads = {tuple(t.split()[0].split('-')): int(t.split()[1]) for t in text.split(', ')}
    cut = {k: v for k, v in roads.items() if k != ('D', 'E')}
    return [{'normal': shortest(roads, 'A', 'H'), 'blocked': shortest(cut, 'A', 'H')}]


def finish(tasks):
    ends = {}
    while len(ends) < len(tasks):
        for t, (d, before) in tasks.items():
            if t not in ends and all(b in ends for b in before):
                ends[t] = max([ends[b] for b in before], default=0) + d
    return max(ends.values())


def r17():
    tasks = {'permit': (5, []), 'design': (3, []), 'print': (4, ['design']), 'stage': (6, ['permit']),
             'lights': (2, ['stage']), 'sound': (3, ['stage']), 'tickets': (7, ['print']),
             'rehearsal': (2, ['lights', 'sound']), 'doors': (1, ['tickets', 'rehearsal'])}
    base = finish(tasks)
    slip = [x for x in range(50) if finish({**tasks, 'lights': (2 + x, ['stage'])}) == base]
    return [{'days': base, 'slip': max(slip)}]


def r18():
    time = {'wash': 2, 'peel': 4, 'chop': 3, 'boil': 7, 'fry': 5, 'bake': 6, 'sauce': 3, 'plate': 2}
    needs = {'peel': ['wash'], 'chop': ['wash'], 'boil': ['peel'], 'fry': ['chop'], 'sauce': ['chop'],
             'plate': ['boil', 'fry', 'sauce']}
    # search over states: finished jobs and the jobs running with their remaining time
    start = (frozenset(), frozenset())
    seen, layer, hours = {start}, [start], 0
    while True:
        begun = set()
        for done, running in layer:
            todo = [t for t in time if t not in done and t not in {r for r, _ in running}
                    and all(n in done for n in needs.get(t, []))]
            for k in range(3 - len(running)):
                for extra in combinations(todo, k):
                    begun.add((done, running | {(t, time[t]) for t in extra}))
        hours += 1
        layer = []
        for done, running in begun:
            state = (done | {t for t, left in running if left == 1}, frozenset((t, left - 1) for t, left in running if left > 1))
            if len(state[0]) == len(time):
                return [str(hours)]
            if state not in seen:
                seen.add(state)
                layer.append(state)


def r19():
    text = ('Kiosk-Lake 6, Kiosk-Maze 11, Kiosk-Rose 15, Lake-Maze 8, Lake-Pond 9, Maze-Pond 12, Maze-Rose 7, '
            'Pond-Shed 13, Rose-Shed 10, Rose-Tower 16, Shed-Tower 5')
    links = [(t.split()[0].split('-'), int(t.split()[1])) for t in text.split(', ')]
    places = {p for l, _ in links for p in l}
    assert len(places) == 7
    totals = []
    for k in range(len(links) + 1):
        for chosen in combinations(links, k):
            if (['Kiosk', 'Rose'], 15) not in chosen:
                continue
            group = {'Kiosk'}
            for _ in places:
                for (a, b), _c in chosen:
                    if a in group or b in group:
                        group |= {a, b}
            if group == places:
                totals.append(sum(c for _, c in chosen))
    return [str(min(totals))]


def r20():
    flags = ['r1', 'r2', 'g1', 'g2', 'g3', 'g4', 'b1', 'b2']
    n = 0
    for o in permutations(flags):
        at_ = sorted(i for i, f in enumerate(o) if f[0] == 'g')
        n += at_[3] - at_[0] == 3 and abs(o.index('r1') - o.index('r2')) > 1
    return [str(n)]


def r21():
    return [str(sum(1 for n in range(1, 1201) if (n % 8 == 0 or n % 12 == 0 or n % 18 == 0) and n % 5))]


def r22():
    return [str(n) for n in range(2001, 3000) if n % 8 == 5 and n % 9 == 7 and n % 17 == 11]


def r23():
    return [str((2 ** 150 + 5 ** 150 + 7 ** 150) % 17)]


def r24():
    return [''.join(map(str, p)) for p in permutations(range(10), 4)
            if p[0] and sum(p) == 20 and p[1] == 2 * p[3] and p[0] == p[2] + 3]


def r25():
    return [str(n) for n in range(100000, 1000000) if n % 88 == 0 and str(n)[0] == '7' and str(n)[2:4] == '26' and str(n)[5] == '8'
            and str(n)[1] != '0' and str(n)[4] != '0']


def frac(hits, total):
    f = F(hits, total)
    return f'{f.numerator}/{f.denominator}'


def r26():
    draws = list(combinations('m' * 6 + 'c' * 4 + 't' * 5, 3))
    return [frac(sum(len(set(d)) == 2 for d in draws), len(draws))]


def r27():
    rolls = [r for r in product(range(1, 7), repeat=3) if sum(r) == 12]
    return [frac(sum(5 in r for r in rolls), len(rolls))]


def r28():
    s = [5, 11]
    while len(s) < 18:
        t = s[-1] + s[-2]
        s.append(t // 2 if t % 2 == 0 else t - 3)
    return [str(s[17])]


def r29():
    sizes, room = sorted([61, 58, 47, 45, 42, 39, 31, 28, 22, 17], reverse=True), 100

    def fits(i, bins, k):
        if i == len(sizes):
            return True
        for j in range(len(bins)):
            if bins[j] + sizes[i] <= room and fits(i + 1, bins[:j] + [bins[j] + sizes[i]] + bins[j + 1:], k):
                return True
        return len(bins) < k and fits(i + 1, bins + [sizes[i]], k)
    return [str(next(k for k in range(1, 11) if fits(0, [], k)))]


def r30():
    ways = [(a, b, c, d) for d in range(4) for c in range(7) for b in range(11) for a in [72 - 7 * b - 16 * c - 27 * d] if a >= 0]
    fewest = min(map(sum, ways))
    return [[27] * d + [16] * c + [7] * b + [1] * a for a, b, c, d in ways if a + b + c + d == fewest]


def r31():
    km = 125 * F('1.6')
    cost = km / 100 * 28 * F('1.75') + F(125, 50) * 22
    assert cost.denominator == 1
    return [str(cost)]


def r32():
    """Distances from Ferrow in km, checked at every whole minute; they can be equal only once."""
    def slow(t):
        run = F(t - at('10:10'))
        first = F(70, 84) * 60
        if run <= first:
            return max(run, 0) * F(84, 60)
        return 70 + max(run - first - 10, 0) * F(84, 60)

    def fast(t):
        return 291 - max(F(t - at('10:45')), 0) * F(108, 60)
    hits = [t for t in range(at('10:10'), at('15:00')) if slow(t) == fast(t)]
    return [hm(t) for t in hits]


def r33():
    return [str(14 * k) for k in range(1, 2000) for j in [F(7 * k - 24, 5)]
            if j > 0 and 4 * k - 8 == F(10, 3) * j and 3 * k + 12 == 4 * j]


def r34():
    names = ['Ola', 'Paz', 'Rui', 'Sam', 'Tia', 'Una']
    found = []
    for rest in permutations(names[1:]):
        o = ['Ola', *rest]  # clockwise from Ola
        i = o.index

        def gap(a, b):
            return min((i(a) - i(b)) % 6, (i(b) - i(a)) % 6)
        if gap('Rui', 'Tia') == 3 and gap('Ola', 'Una') != 1 and (i('Sam') - i('Ola')) % 6 == 2 and gap('Paz', 'Tia') == 1:
            found.append(o)
    return found


def r35():
    best = None
    for a in range(at('06:20'), at('20:00'), 20):
        for b in range(at('07:05'), at('20:00'), 50):
            for c in [h * 60 + m for h in range(24) for m in (5, 35)]:
                if a >= at('09:10') and b >= a + 34 + 5 and c >= b + 48 + 9:
                    best = min(best or 10 ** 9, c + 26)
    return [hm(best)]


def r36():
    n, todo = 0, [(0, 0)]
    while todo:
        x, y = todo.pop()
        if (x, y) == (6, 4):
            n += 1
        for p in ((x + 1, y), (x, y + 1)):
            if p[0] <= 6 and p[1] <= 4 and p not in ((3, 1), (4, 3)):
                todo.append(p)
    return [str(n)]


def r37():
    return [str(sum(1 for n in range(2000, 7000) if n % 5 == 0 and len(set(str(n))) == 4 and '3' in str(n)))]


def r38():
    teams = ['Herald', 'Mercury', 'Pioneer', 'Tribune']
    found = set()
    for res in product((3, 1, 0), repeat=6):
        pts = Counter({t: 0 for t in teams})
        games = list(combinations(teams, 2))
        for (a, b), r in zip(games, res):
            pts[a] += r
            pts[b] += {3: 0, 1: 1, 0: 3}[r]
        if pts == Counter({'Herald': 4, 'Mercury': 6, 'Pioneer': 1, 'Tribune': 5}):
            r = res[games.index(('Mercury', 'Tribune'))]
            found.add({3: 'Mercury', 0: 'Tribune', 1: 'draw'}[r])
    return sorted(found)


def r39():
    big = (5, 12)
    dist, todo = {(0, 0): 0}, deque([(0, 0)])
    while todo:
        s = a, b = todo.popleft()
        if 8 in s:
            return [str(dist[s])]
        p, q = min(a, big[1] - b), min(b, big[0] - a)
        for n in ((big[0], b), (a, big[1]), (0, b), (a, 0), (a - p, b + p), (a + q, b - q)):
            if n not in dist:
                dist[n] = dist[s] + 1
                todo.append(n)


def r40():
    things = {'puzzle': (5, 17), 'kite': (2, 8), 'globe': (8, 33), 'robot': (7, 27), 'drum': (6, 23), 'chess': (4, 15), 'yoyo': (1, 2)}
    sets = [c for k in range(8) for c in combinations(sorted(things), k) if sum(things[t][0] for t in c) <= 18]
    worth = [sum(things[t][1] for t in c) for c in sets]
    return [list(c) for c, w in zip(sets, worth) if w == max(worth)]


def main():
    qs = json.load(open(os.path.join(HERE, 'reasoning.json')))
    bad = [] if [q['id'] for q in qs] == [f'reason-z{i:02d}' for i in range(1, 41)] else ['ids']
    for q in qs:
        if globals()['r' + q['id'][-2:]]() != [q['expect']]:
            bad.append(q['id'])
    print('reasoning:', len(qs), 'questions,', 'DIFFERENCES ' + ' '.join(bad) if bad else 'all match')
    return bool(bad)


if __name__ == '__main__':
    sys.exit(main())
