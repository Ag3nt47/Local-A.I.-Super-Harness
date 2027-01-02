"""Recomputes every answer of general.json from the data in the prompt itself."""
import datetime as dt
import json
import math
import os
import re
import sys
from collections import defaultdict
from fractions import Fraction as F

HERE = os.path.dirname(os.path.abspath(__file__))


def table(text, header, sep=','):
    """The rows under the line equal to header, up to the next blank line."""
    lines = text.split('\n')
    assert lines.count(header) == 1
    keys = [k.strip() for k in header.split(sep)]
    rows = []
    for line in lines[lines.index(header) + 1:]:
        if not line.strip():
            break
        cells = [c.strip() for c in line.split(sep)]
        assert len(cells) == len(keys), line
        rows.append(dict(zip(keys, cells)))
    return rows


def money(x):
    x = F(x)
    cents = x * 100
    assert cents.denominator == 1, x
    return f'{int(cents) // 100}.{int(cents) % 100:02d}'


def number(x):
    x = F(x)
    money(abs(x))
    return int(x) if x.denominator == 1 else float(x)


def mins(t):
    h, m = t.split(':')
    return int(h) * 60 + int(m)


def g01(t):
    home = {r['id']: r['district'] for r in table(t, 'id,owner,district')}
    price = {r['type']: int(r['price']) for r in table(t, 'type,label,price')}
    out = {d: 0 for d in home.values()}
    for r in table(t, 'no,owner,type,walks,status'):
        assert r['status'] in ('done', 'booked', 'refunded')
        if r['status'] != 'refunded':
            out[home[r['owner']]] += int(r['walks']) * price[r['type']]
    return out


def g02(t):
    rows = [r for r in table(t, 'campsite,dogs,price,score,km_to_lake')
            if r['dogs'] == 'yes' and int(r['price']) <= 32 and F(r['score']) >= 8]
    rows.sort(key=lambda r: (F(r['km_to_lake']), int(r['price']), -F(r['score']), r['campsite']))
    return [r['campsite'] for r in rows[:5]]


def g03(t):
    votes, total = defaultdict(int), defaultdict(F)
    for r in table(t, 'screen | chain | votes | rating', '|'):
        if int(r['votes']) >= 30:
            votes[r['chain']] += int(r['votes'])
            total[r['chain']] += int(r['votes']) * F(r['rating'])
    means = sorted(((total[c] / votes[c], c) for c in votes), reverse=True)
    assert means[0][0] - means[1][0] > F(1, 100)
    assert (means[0][0] * 1000) % 10 != 5
    return f'{means[0][1]} {float(means[0][0]):.2f}'


def g04(t):
    lo, hi = 9 * 60, 18 * 60 + 30
    shifts = [(mins(a), mins(b)) for a, b in re.findall(r'^\w+ (\d\d:\d\d)-(\d\d:\d\d)$', t, re.M)]
    assert len(shifts) == 11
    empty = [m for m in range(lo, hi) if not any(a <= m < b for a, b in shifts)]
    return f'{len(empty)}/{sum(m - 1 not in empty for m in empty)}'


def g05(t):
    total = F(0)
    rows = table(t, 'customer,start,end,student')
    assert len(rows) == 9
    for r in rows:
        used = int(r['end']) - int(r['start'])
        cost = sum(F('0.50') if g <= 20 else F('0.35') if g <= 60 else F('0.15') for g in range(1, used + 1))
        total += cost * (F(7, 10) if r['student'] == 'yes' else 1) + F('7.25')
    return money(total)


def g06(t):
    total = F(0)
    rows = table(t, 'id,area,kg,order_total,same_day')
    assert len(rows) == 11
    for r in rows:
        far, rush = r['area'] == 'national', r['same_day'] == 'yes'
        if F(r['order_total']) >= 60 and not rush and not far:
            continue
        extra = max(0, math.ceil(F(r['kg']) - 3))
        cost = {'local': F(5), 'county': F(8), 'national': F('12.5')}[r['area']] + extra * (F('2.5') if far else F('1.2'))
        total += cost * (2 if rush else 1)
    return money(total)


def g07(t):
    total = F(0)
    for r in table(t, 'loan,value,due,returned'):
        back = '2028-03-15' if r['returned'] == 'not yet' else r['returned']
        late = (dt.date.fromisoformat(back) - dt.date.fromisoformat(r['due'])).days
        fee = sum(F('1.5') if d <= 7 else F(3) for d in range(1, late + 1))
        total += min(fee, F(r['value']) / 5)
    return money(total)


def g08(t):
    fee = {'Outdoor': 84, 'Covered': 135, 'Garage': 210}
    out = defaultdict(F)
    for r in table(t, 'name, space, from day, to day'):
        out[r['name']] += F(fee[r['space']] * (int(r['to day']) - int(r['from day']) + 1), 30)
    return {k: number(max(v, 40)) for k, v in out.items()}


def g09(t):
    def stock(label):
        line = re.search(label + r': (\w+=.*)', t).group(1)
        return {k: int(v) for k, v in re.findall(r'(\w+)=(\d+)', line)}
    have, count = stock('Opening stock was'), stock('Counted today')
    log = re.findall(r'^(IN|OUT|WASTE|BACK|SWAP) (\S+) (\d+)$', t, re.M)
    assert len(log) == 18 and have.keys() == count.keys()
    for what, item, n in log:
        if what == 'SWAP':
            a, b = item.split('>')
            have[a] -= int(n)
            have[b] += int(n)
        else:
            have[item] += int(n) * (1 if what in ('IN', 'BACK') else -1)
        assert min(have.values()) >= 0
    return {k: count[k] - have[k] for k in have if count[k] != have[k]}


def g10(t):
    rows = table(t, '#;name;email;phone', ';')
    group = {int(r['#']): int(r['#']) for r in rows}
    for _ in rows:
        for a in rows:
            for b in rows:
                pa, pb = (re.sub(r'\D', '', x['phone']) for x in (a, b))
                if a['email'].lower() == b['email'].lower() or (pa and pa == pb):
                    i, j = int(a['#']), int(b['#'])
                    group[i] = group[j] = min(group[i], group[j])
    return sorted(set(group.values()))


def g11(t):
    out, n = defaultdict(F), 0
    for name, size, unit, tail in re.findall(r'^([ \w]+?) +- ([\d.]+) (\w+)( - MOTHS)?$', t, re.M):
        n += 1
        if not tail:
            out[' '.join(name.lower().split())] += F(size) * {'m': 1, 'km': 1000, 'yd': F(9, 10)}[unit.lower()]
    assert n == 14 and all(v.denominator == 1 for v in out.values())
    return {k: int(v) for k, v in out.items()}


def g12(t):
    past = defaultdict(list)
    for clock, gate, result in re.findall(r'^(\d\d:\d\d:\d\d) (\w+) (GOOD|BAD)$', t, re.M):
        h, m, s = map(int, clock.split(':'))
        past[gate].append((h * 3600 + m * 60 + s, result))
        last = past[gate][-3:]
        if len(last) == 3 and all(r == 'BAD' for _, r in last) and last[2][0] - last[0][0] <= 300:
            return f'{gate} {clock}'


def g13(t):
    out = defaultdict(list)
    for r in table(t, 'code,department,seats,state'):
        if r['state'] == 'open':
            out[r['department']].append({'code': r['code'], 'seats': int(r['seats'])})
    for v in out.values():
        v.sort(key=lambda c: -c['seats'])
        assert len({c['seats'] for c in v}) == len(v)
    return dict(out)


def g14(t):
    assert dt.date(2028, 4, 1).strftime('%A') == 'Saturday'
    off = {dt.date(2028, 4, 14), dt.date(2028, 4, 17), dt.date(2028, 5, 1)}
    out = {}
    for r in table(t, 'request | first day | last day', '|'):
        a, b = (dt.date.fromisoformat(r[k]) for k in ('first day', 'last day'))
        days = [a + dt.timedelta(i) for i in range((b - a).days + 1)]
        out[r['request']] = sum(d.weekday() < 5 and d not in off for d in days)
    return out


def rename(name):
    mm, dd, yyyy, title, _, ext = re.fullmatch(r'(\d\d)-(\d\d)-(\d{4}) (.*?)( \[v\d+\])?\.(\w+)', name).groups()
    dt.date(int(yyyy), int(mm), int(dd))
    return f'{yyyy}.{mm}.{dd}-' + re.sub('[ -]', '_', title.lower()) + '.' + ext.lower()


def g15(t):
    old, new = re.search(r'instance, "(.*?)" becomes "(.*?)"', t).groups()
    assert rename(old) == new
    files = re.search(r'Files:\n(.*?)\n\n', t, re.S).group(1).split('\n')
    assert len(files) == 8 and len({f[:10] for f in files}) == 8
    return sorted(map(rename, files))


def g16(t):
    today = dt.date(2026, 9, 14)
    rows = table(t, 'name, magazine, format, ended')
    rows.sort(key=lambda r: r['ended'])
    assert rows[0]['ended'] < rows[1]['ended']
    r = rows[0]
    end = dt.date.fromisoformat(r['ended'])
    days = (today - end).days
    price = 12 * (F('4.5') if r['format'] == 'print' else F(3)) - min(F(days, 10), 5)
    return (f"Dear {r['name'].split()[0]}, your {r['magazine']} subscription ended on {end.day} {end.strftime('%B %Y')}, "
            f"{days} days ago. Renew now for ${money(price)}.")


def g17(t):
    rows = {r['robot']: r for r in table(t, 'robot,weight_kg,round1,semi,final')}

    def duel(a, b, stage):
        x, y = sorted((a, b), key=lambda n: (-int(rows[n][stage]), int(rows[n]['weight_kg'])))
        return x, y
    left = [duel(a, b, 'round1')[0] for a, b in re.findall(r'(\w+) v (\w+)', t.split('Semi-finals')[0])]
    assert len(left) == 4
    return '/'.join(duel(duel(*left[:2], 'semi')[0], duel(*left[2:], 'semi')[0], 'final'))


def g18(t):
    pts, diff, goals = defaultdict(int), defaultdict(int), defaultdict(int)
    games = re.findall(r'^(\w+) (\d)-(\d) (\w+)$', t, re.M)
    assert len({frozenset((a, b)) for a, _, _, b in games}) == len(games) == 10
    for a, x, y, b in games:
        x, y = int(x), int(y)
        for team, f, g in ((a, x, y), (b, y, x)):
            pts[team] += (2 if f > g else 1 if f == g else 0) + (g == 0)
            diff[team] += f - g
            goals[team] += f
    return [[n, pts[n]] for n in sorted(pts, key=lambda n: (-pts[n], -diff[n], -goals[n], n))]


def g19(t):
    people = ['Anya', 'Bruno', 'Cato', 'Delia', 'Emre', 'Fern']
    out = {p: F(0) for p in people}
    rows = re.findall(r'^(\w+), (\d+), (.+)$', t, re.M)
    assert len(rows) == 9
    for who, price, split in rows:
        group = people if split == 'all' else split.split(' + ')
        out[who] += int(price)
        for p in group:
            out[p] -= F(int(price), len(group))
    assert sum(out.values()) == 0
    return {p: number(v) for p, v in out.items()}


def g20(t):
    rate = {n: F(r) for n, r in re.findall(r'(\w+) \$(\d+\.\d\d)', t.split('\n')[0])}
    out = {n: F(0) for n in rate}
    rows = table(t, 'who day start end', ' ')
    assert len(rows) == 9 and len(rate) == 3
    for r in rows:
        long = mins(r['end']) - mins(r['start'])
        hours = F(long - (45 if long > 420 else 0), 60)
        if r['day'] == 'Sat':
            units = hours * F(5, 4)
        else:
            units = min(hours, 8) + max(hours - 8, 0) * F(3, 2)
        out[r['who']] += units * rate[r['who']]
    return {n: number(v) for n, v in out.items()}


def main():
    qs = json.load(open(os.path.join(HERE, 'general.json')))
    bad = [] if [q['id'] for q in qs] == [f'general-z{i:02d}' for i in range(1, 21)] else ['ids']
    for q in qs:
        if globals()['g' + q['id'][-2:]](q['prompt']) != q['expect']:
            bad.append(q['id'])
    print('general:', len(qs), 'questions,', 'DIFFERENCES ' + ' '.join(bad) if bad else 'all match')
    return bool(bad)


if __name__ == '__main__':
    sys.exit(main())
