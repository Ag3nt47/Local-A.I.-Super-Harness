#!/usr/bin/env python3
"""Recompute every expected answer of general.json from data typed in here.

Run from this folder:  python3 verify_general.py
Exits non-zero if any stored answer differs from the recomputed one, if a
puzzle has no single answer, or if a data block typed here is not the block
printed in the prompt.
"""
import json
import sys
from datetime import date, timedelta
from fractions import Fraction as F
from pathlib import Path

HERE = Path(__file__).resolve().parent
B = {}  # data blocks, exactly as they appear in the prompts


def rows(block, sep=",", header=True):
    lines = [ln for ln in block.split("\n") if ln.strip()]
    if header:
        lines = lines[1:]
    return [[c.strip() for c in ln.split(sep)] for ln in lines]


def num(x):
    """Fraction -> int when whole, else float with at most two decimals."""
    x = F(x)
    assert (x * 100).denominator == 1, "not a whole number of cents: %s" % x
    return int(x) if x.denominator == 1 else float(x)


def money(x):
    x = F(x)
    assert (x * 100).denominator == 1, "not a whole number of cents: %s" % x
    cents = int(x * 100)
    return "%d.%02d" % divmod(cents, 100)


def minutes(hhmm):
    h, m = hhmm.split(":")
    return int(h) * 60 + int(m)


def iso(s):
    y, m, d = map(int, s.split("-"))
    return date(y, m, d)


# ---------------------------------------------------------------- u01
B["u01_res"] = """ref,patron,show,tickets,status
R01,A3,MY,2,collected
R02,A1,PN,4,collected
R03,A6,RV,2,reserved
R04,A8,MY,3,refunded
R05,A5,YT,5,collected
R06,A2,PN,2,refunded
R07,A7,RV,1,collected
R08,A4,MY,2,reserved
R09,A9,PN,3,collected
R10,A1,RV,2,refunded
R11,A6,YT,6,collected
R12,A8,YT,2,refunded
R13,A3,PN,1,reserved
R14,A2,MY,1,collected
R15,A5,RV,3,refunded
R16,A4,YT,3,collected
R17,A7,MY,4,reserved
R18,A9,RV,2,collected"""
B["u01_shows"] = """code,show,ticket_price
PN,Pantomime,13
MY,Murder mystery,21
RV,Spring revue,17
YT,Youth showcase,8"""
B["u01_patrons"] = """id,name,ward
A1,Hester,Eastfield
A2,Ruben,Castle
A3,Yolanda,Priory
A4,Idris,Eastfield
A5,Margit,Weir Side
A6,Callum,Castle
A7,Shreya,Priory
A8,Otto,Abbey Meads
A9,Niamh,Weir Side"""


def u01():
    price = {r[0]: int(r[2]) for r in rows(B["u01_shows"])}
    ward = {r[0]: r[2] for r in rows(B["u01_patrons"])}
    out = {w: 0 for w in ward.values()}
    for ref, patron, show, n, status in rows(B["u01_res"]):
        assert status in ("collected", "reserved", "refunded")
        if status != "refunded":
            out[ward[patron]] += int(n) * price[show]
    assert 0 in out.values()
    return out


# ---------------------------------------------------------------- u02
B["u02"] = """name | clean licence | years | trips | cancellations
Agnes | yes | 6 | 214 | 0
Bartek | yes | 3 | 230 | 1
Chiara | no | 9 | 241 | 0
Dinesh | yes | 2 | 236 | 0
Elodie | yes | 4 | 214 | 0
Fergus | yes | 7 | 230 | 2
Gulnara | yes | 5 | 222 | 1
Hendrik | yes | 8 | 214 | 1
Ingeborg | yes | 3 | 222 | 0
Jomo | yes | 6 | 214 | 0
Kalinda | no | 4 | 229 | 1
Laszlo | yes | 5 | 222 | 1
Mairi | yes | 10 | 198 | 0
Nnamdi | yes | 3 | 207 | 1
Odette | yes | 12 | 222 | 3
Piotr | yes | 4 | 209 | 0"""


def u02():
    ok = []
    for name, lic, years, trips, canc in rows(B["u02"], "|"):
        years, trips, canc = int(years), int(trips), int(canc)
        if lic == "yes" and years >= 3 and canc <= 1:
            ok.append((-trips, canc, -years, name))
    ok.sort()
    assert len(set(ok)) == len(ok) and len({o[3] for o in ok}) == len(ok)
    return [o[3] for o in ok[:5]]


# ---------------------------------------------------------------- u03
B["u03"] = """class,school,entrants,mean
7A,Oakhurst,24,58.5
7B,Oakhurst,9,81.0
7F,Fenwick,31,63.5
7G,Fenwick,12,55.0
7L,Larchmont,18,67.0
7M,Marlpit,12,75.5
7T,Tideway,40,61.0
7U,Tideway,22,64.5
8A,Oakhurst,28,62.0
8B,Oakhurst,15,66.5
8F,Fenwick,8,90.5
8G,Fenwick,20,64.0
8L,Larchmont,26,59.5
8M,Larchmont,10,71.5
8N,Marlpit,33,58.0
8P,Marlpit,7,96.0
8T,Tideway,9,35.0"""


def u03():
    tot, cnt = {}, {}
    for cls, school, n, mean in rows(B["u03"]):
        n = int(n)
        if n >= 10:
            tot[school] = tot.get(school, 0) + n * F(mean)
            cnt[school] = cnt.get(school, 0) + n
    means = {s: tot[s] / cnt[s] for s in tot}
    shown = {}
    for s, m in means.items():
        scaled = m * 100
        assert (scaled * 2).denominator != 1 or scaled.denominator == 1, "half-way rounding"
        shown[s] = round(scaled) if scaled.denominator != 1 else int(scaled)
    best = max(shown.values())
    winners = [s for s in shown if shown[s] == best]
    assert len(winners) == 1, shown
    assert len(set(shown.values())) == len(shown)
    return "%s %d.%02d" % (winners[0], best // 100, best % 100)


# ---------------------------------------------------------------- u04
B["u04"] = """11:40-12:35 Mabel
09:30-10:50 Otis
14:10-15:20 Renske
08:20-09:00 Otis
10:50-11:25 Jaya
15:05-16:30 Mabel
12:20-13:10 Kwesi
17:20-18:15 Jaya
12:40-12:55 Renske
16:30-16:45 Kwesi
13:35-14:00 Otis"""


def u04():
    open_, close = minutes("09:15"), minutes("17:45")
    covered = [False] * (24 * 60)
    for span, _ in rows(B["u04"], " ", header=False):
        a, b = span.split("-")
        for t in range(minutes(a), minutes(b)):
            covered[t] = True
    empty = [not covered[t] for t in range(open_, close)]
    total = sum(empty)
    gaps = sum(1 for i, e in enumerate(empty) if e and (i == 0 or not empty[i - 1]))
    return "%d/%d" % (total, gaps)


# ---------------------------------------------------------------- u05
B["u05"] = """tenant,counter_start,counter_end,charity
K1,41260,41610,no
K2,8875,9375,yes
K3,120340,121590,no
K4,66010,66010,yes
K5,30455,32455,yes
K6,9920,12620,no
K7,54300,55200,yes
K8,17765,20915,yes"""


def u05():
    total = F(0)
    for tenant, a, b, charity in rows(B["u05"]):
        pages = int(b) - int(a)
        assert pages >= 0
        cost = F(0)
        for page in range(1, pages + 1):      # price page by page
            cost += F(6, 100) if page <= 500 else F(4, 100) if page <= 2000 else F(3, 100)
        if charity == "yes":
            cost = cost * F(9, 10)
        bill = cost + F(14)
        money(bill)                             # every bill is whole cents
        total += bill
    return money(total)


# ---------------------------------------------------------------- u06
B["u06"] = """order,destination,kg,order_total,signed_for
V01,Local,0.6,42,no
V02,National,1.0,149.99,no
V03,Overseas,2.4,75,no
V04,Local,3.0,150,no
V05,National,1.1,180,yes
V06,Overseas,1.0,320,no
V07,National,4.7,96,no
V08,Local,2.2,60,yes
V09,Overseas,3.5,210,yes
V10,National,6.0,410,no"""


def u06():
    base = {"Local": F("3.30"), "National": F("5.70"), "Overseas": F("10.50")}
    extra = {"Local": F("0.90"), "National": F("0.90"), "Overseas": F("1.70")}
    total = F(0)
    for order, dest, kg, value, signed in rows(B["u06"]):
        kg, value = F(kg), F(value)
        over = kg - 1
        steps = 0
        while steps < over:                     # ceiling without floats
            steps += 1
        charge = base[dest] + steps * extra[dest]
        if signed == "yes":
            charge = charge * F(6, 5)
        if value >= 150 and signed == "no" and dest != "Overseas":
            charge = F(0)
        money(charge)
        total += charge
    return money(total)


# ---------------------------------------------------------------- u07
B["u07"] = """invoice,amount,due,paid
L01,340,2027-06-07,2027-06-07
L02,125,2027-06-18,2027-06-30
L03,480,2027-06-25,2027-07-06
L04,900,2027-06-30,2027-07-31
L05,260,2027-07-12,2027-07-09
L06,75,2027-07-20,2027-07-22
L07,610,2027-07-15,not yet
L08,150,2027-06-10,2027-08-02
L09,220,2027-08-20,not yet
L10,58,2027-08-30,not yet
L11,410,2027-07-28,2027-08-11
L12,95,2027-08-03,2027-08-24"""


def u07():
    total = F(0)
    for inv, amount, due, paid in rows(B["u07"]):
        paid = date(2027, 8, 31) if paid == "not yet" else iso(paid)
        late = (paid - iso(due)).days
        fee = F(0)
        for day in range(1, late + 1):
            fee += F("1.50") if day <= 14 else F("0.60")
        fee = min(fee, F(amount) / 10)
        money(fee)
        total += fee
    return money(total)


# ---------------------------------------------------------------- u08
B["u08"] = """owner,livery,first,last
Aveline,Full,1,29
Burak,Grass,8,29
Clodagh,Stable,1,10
Clodagh,Full,11,29
Demetrius,Grass,18,29
Esme,Stable,24,29
Fenella,Full,3,7
Fenella,Grass,8,20
Gethin,Stable,15,21
Hoshi,Grass,1,13"""


def u08():
    price = {"Grass": F("130.50"), "Stable": F(261), "Full": F(406)}
    bills, used = {}, {}
    for owner, livery, first, last in rows(B["u08"]):
        first, last = int(first), int(last)
        assert 1 <= first <= last <= 29
        days = set(range(first, last + 1))
        assert not (used.setdefault(owner, set()) & days)
        used[owner] |= days
        bills[owner] = bills.get(owner, F(0)) + price[livery] * len(days) / 29
    out = {o: num(max(b, F(55))) for o, b in bills.items()}
    assert any(b < 55 for b in bills.values())
    return out


# ---------------------------------------------------------------- u09
B["u09_open"] = "binder=36, envelope=400, folder=75, highlighter=48, label=220, marker=58, toner=9"
B["u09_log"] = """USED 120 envelope
STOCKED 24 marker
USED 31 folder
DISCARDED 3 binder
REFILED 6 binder as folder
RESTORED 15 envelope
USED 4 toner
USED 19 marker
STOCKED 6 toner
USED 65 label
REFILED 10 highlighter as marker
USED 12 highlighter
DISCARDED 20 label
USED 8 binder
RESTORED 2 marker
USED 140 envelope
STOCKED 100 label
USED 27 marker
USED 17 folder
DISCARDED 1 toner
USED 3 toner"""
B["u09_count"] = "binder=19, envelope=150, folder=33, highlighter=29, label=235, marker=46, toner=7"


def u09():
    def pairs(s):
        return {k: int(v) for k, v in (p.split("=") for p in s.split(", "))}
    stock = pairs(B["u09_open"])
    for line in B["u09_log"].split("\n"):
        w = line.split()
        n = int(w[1])
        if w[0] in ("STOCKED", "RESTORED"):
            stock[w[2]] += n
        elif w[0] in ("USED", "DISCARDED"):
            stock[w[2]] -= n
        else:
            assert w[0] == "REFILED" and w[3] == "as"
            stock[w[2]] -= n
            stock[w[4]] += n
        assert min(stock.values()) >= 0
    count = pairs(B["u09_count"])
    assert count.keys() == stock.keys()
    return {k: count[k] - stock[k] for k in stock if count[k] != stock[k]}


# ---------------------------------------------------------------- u10
B["u10"] = """no | client | phone | email
1 | Wanjiru Kamau | 020 7946 0311 | wanjiru@kamau.example
2 | Stellan Berg | 07911 123401 | s.berg@mailhub.example
3 | W. Kamau | | W.Kamau@MailHub.example
4 | Roxana Dumitru | (020) 7946-0352 | roxana.d@mailhub.example
5 | Stellan B. | 07911-123-401 | stellan@bergfamily.example
6 | Hamish Auld | | hamish@mailhub.example
7 | Wanjiru K. | 02079460340 | w.kamau@mailhub.example
8 | Roxana Dumitru | 020 7946 0325 | Roxana.D@mailhub.example
9 | Hamish Auld | 07911 123477 | hamish.auld@mailhub.example
10 | Tevita Fifita | 020-7946-0340 | tevita@mailhub.example
11 | R. Dumitru | 020 7946 0352 | roxy@dumitru.example
12 | Leocadia Pinto | 07911 123460 | leo@pinto.example
13 | Wanjiru Kamau | 020.7946.0311 | wk@kamau.example
14 | Hamish A. | | Hamish@MailHub.example
15 | Leo Pinto | 07911 123406 | leocadia.pinto@mailhub.example
16 | Stellan Berg | | S.Berg@Mailhub.Example"""


def u10():
    recs = []
    for no, _, phone, email in rows(B["u10"], "|"):
        recs.append((int(no), "".join(c for c in phone if c.isdigit()), email.lower()))
    parent = {r[0]: r[0] for r in recs}

    def find(x):
        while parent[x] != x:
            x = parent[x]
        return x
    for a in recs:
        for b in recs:
            if a[0] < b[0] and (a[2] == b[2] or (a[1] and a[1] == b[1])):
                ra, rb = find(a[0]), find(b[0])
                parent[max(ra, rb)] = min(ra, rb)
    return sorted({find(r[0]) for r in recs})


# ---------------------------------------------------------------- u11
B["u11"] = """Taxi Fares / 24 EUR
client meals / 61.50 GBP
 RAIL TICKETS / 88 usd
Print  Shop / 15.50 eur
taxi  fares / 13 USD
Client Meals / 140 EUR / DISALLOWED
room hire / 250 GBP
RAIL TICKETS / 45.50 Eur
Taxi fares / 9.80 gbp
print shop / 32 USD
Room  Hire / 120 usd / DISALLOWED
CLIENT MEALS / 54 Usd
rail  tickets / 19.20 GBP
Print Shop / 7.50 EUR / DISALLOWED
client  meals / 73.50 EUR
ROOM HIRE / 95 eur"""


def u11():
    rate = {"gbp": 100, "eur": 86, "usd": 78}
    out = {}
    for line in B["u11"].split("\n"):
        parts = [p.strip() for p in line.split("/")]
        if len(parts) == 3:
            assert parts[2] == "DISALLOWED"
            continue
        name = " ".join(parts[0].lower().split())
        amount, cur = parts[1].split()
        pence = F(amount) * rate[cur.lower()]
        assert pence.denominator == 1
        out[name] = out.get(name, 0) + int(pence)
    return out


# ---------------------------------------------------------------- u12
B["u12"] = """station,time,result
ramp,07:02:10,DECLINED
roof,07:03:00,DECLINED
atrium,07:04:15,DECLINED
ramp,07:05:30,DECLINED
roof,07:06:20,DECLINED
street,07:07:40,APPROVED
roof,07:08:45,APPROVED
ramp,07:09:00,DECLINED
atrium,07:10:50,DECLINED
roof,07:11:15,DECLINED
ramp,07:12:40,DECLINED
roof,07:14:00,DECLINED
ramp,07:15:05,APPROVED
atrium,07:16:20,DECLINED
roof,07:17:30,DECLINED
street,07:18:10,DECLINED
ramp,07:19:00,DECLINED
roof,07:20:00,APPROVED
atrium,07:21:40,DECLINED
ramp,07:22:10,DECLINED
roof,07:23:00,DECLINED
street,07:24:25,APPROVED
ramp,07:25:30,DECLINED
roof,07:26:00,DECLINED
atrium,07:27:05,DECLINED
roof,07:28:10,DECLINED
ramp,07:29:20,DECLINED
roof,07:30:15,DECLINED
ramp,07:31:00,DECLINED
atrium,07:32:30,DECLINED"""


def u12():
    def secs(t):
        h, m, s = map(int, t.split(":"))
        return h * 3600 + m * 60 + s
    hist, locks = {}, []
    last = -1
    for station, t, result in rows(B["u12"]):
        assert secs(t) > last
        last = secs(t)
        h = hist.setdefault(station, [])
        h.append((secs(t), result))
        tail = h[-4:]
        if (len(tail) == 4 and all(r == "DECLINED" for _, r in tail)
                and tail[-1][0] - tail[0][0] <= 9 * 60
                and station not in [s for s, _ in locks]):
            locks.append((station, t))
    assert locks and (len(locks) == 1 or locks[0][1] != locks[1][1])
    # the window matters: ignoring it would give a different answer
    return "%s %s" % locks[0]


# ---------------------------------------------------------------- u13
B["u13"] = """vessel | pontoon | berth | licence
Kittiwake | East | 14 | current
Wild Rose | Mill Basin | 3 | lapsed
Petrel | South | 22 | current
Halcyon | East | 6 | current
Morwenna | Lock Cut | 41 | suspended
Sea Thrift | South | 9 | current
Dabchick | Mill Basin | 11 | applied
Osprey II | East | 19 | lapsed
Curlew | South | 17 | current
Gannet | East | 2 | current
Lady Maud | Lock Cut | 38 | current
Tern | Mill Basin | 7 | suspended
Avocet | South | 30 | applied
Saltwind | Lock Cut | 44 | current"""


def u13():
    out = {}
    for vessel, pontoon, berth, licence in rows(B["u13"], "|"):
        if licence == "current":
            out.setdefault(pontoon, []).append({"vessel": vessel, "berth": int(berth)})
    for v in out.values():
        v.sort(key=lambda o: o["berth"])
        assert len({o["berth"] for o in v}) == len(v)
    return out


# ---------------------------------------------------------------- u14
B["u14"] = """booking,start,end
C1,2028-02-07,2028-02-18
C2,2028-02-24,2028-03-08
C3,2028-03-11,2028-03-19
C4,2028-03-11,2028-03-13
C5,2028-03-27,2028-04-07
C6,2028-02-14,2028-04-14
C7,2028-02-29,2028-02-29"""


def u14():
    closed = {date(2028, 2, 18), date(2028, 3, 13), date(2028, 4, 5)}
    assert date(2028, 2, 1).weekday() == 1            # Tuesday, as the prompt says
    assert all(d.weekday() < 5 for d in closed)
    out = {}
    for code, a, b in rows(B["u14"]):
        d, n = iso(a), 0
        while d <= iso(b):
            if d.weekday() < 5 and d not in closed:
                n += 1
            d += timedelta(days=1)
        out[code] = n
    return out


# ---------------------------------------------------------------- u15
B["u15"] = """14.03.26 Parish Newsletter ~2.DOCX
02.11.25 Hall+Kitchen Bookings.XLSX
27.06.25 Fete Poster Draft ~1.Png
09.01.26 Flower Rota.Pdf
30.09.25 Bell+Tower Survey ~3.PDF
05.12.25 Carol Service Order.Odt
18.02.26 Gift Aid Claim ~12.csv
11.07.25 Organ Fund Accounts.XLS"""
B["u15_example"] = ("08.05.24 Old+Notes Final ~7.TXT", "2024-05-08-old-notes-final.txt")


def u15_rename(name):
    datepart, rest = name.split(" ", 1)
    dd, mm, yy = datepart.split(".")
    title, ext = rest.rsplit(".", 1)
    words = title.split(" ")
    if words[-1].startswith("~") and words[-1][1:].isdigit():
        words = words[:-1]
    title = "-".join(words).replace("+", "-").lower()
    return "20%s-%s-%s-%s.%s" % (yy, mm, dd, title, ext.lower())


def u15():
    assert u15_rename(B["u15_example"][0]) == B["u15_example"][1]
    names = [u15_rename(n) for n in B["u15"].split("\n")]
    assert len({n[:10] for n in names}) == len(names)
    return sorted(names)


# ---------------------------------------------------------------- u16
B["u16"] = """customer | membership | costume | due back
Florian Weiss | Individual | pirate captain coat | 2027-04-19
Adaeze Nwosu | Society | Victorian ball gown | 2027-04-02
Tamar Levi | Individual | lion suit | 2027-04-12
Jack Thornbury | Society | harlequin outfit | 2027-05-12
Sigrun Dahl | Society | wizard robe | 2027-04-05
Paulo Furtado | Individual | town crier uniform | 2027-04-27"""
B["u16_template"] = ("Reminder for {first name}: the {costume} was due in on {due date}, "
                     "{days} days ago. Late fee to date: ${fee}")


def u16():
    today = date(2027, 5, 10)
    per_day = {"Society": F("1.10"), "Individual": F("1.75")}
    late = []
    for customer, membership, costume, due in rows(B["u16"], "|"):
        late.append(((today - iso(due)).days, customer, membership, costume, iso(due)))
    late.sort(reverse=True)
    assert late[0][0] > late[1][0] > 0
    days, customer, membership, costume, due = late[0]
    fee = min(per_day[membership] * days, F(45))
    text = B["u16_template"]
    for key, value in (("{first name}", customer.split()[0]), ("{costume}", costume),
                       ("{due date}", "%02d/%02d/%04d" % (due.day, due.month, due.year)),
                       ("{days}", str(days)), ("{fee}", money(fee))):
        assert key in text
        text = text.replace(key, value)
    return text


# ---------------------------------------------------------------- u17
B["u17"] = """seed | player | quarter-final | semi-final | final
1 | Cordelia | 21 | 18 | 24
2 | Tadeusz | 17 | 22 | 20
3 | Obinna | 19 | 23 | 25
4 | Freya | 22 | 18 | 19
5 | Lazar | 20 | 20 | 21
6 | Mirabel | 18 | 25 | 17
7 | Anton | 16 | 21 | 23
8 | Xanthe | 19 | 15 | 22"""
B["u17_draw"] = """Quarter-final 1: seed 1 plays seed 6
Quarter-final 2: seed 3 plays seed 8
Quarter-final 3: seed 2 plays seed 5
Quarter-final 4: seed 4 plays seed 7
Semi-final 1: the winners of quarter-finals 1 and 4
Semi-final 2: the winners of quarter-finals 2 and 3
Final: the winners of the two semi-finals"""


def u17():
    name, score = {}, {}
    for seed, player, q, s, f in rows(B["u17"], "|"):
        name[int(seed)] = player
        score[int(seed)] = (int(q), int(s), int(f))

    def play(a, b, rnd):
        sa, sb = score[a][rnd], score[b][rnd]
        if sa != sb:
            return (a, b) if sa > sb else (b, a)
        return (max(a, b), min(a, b))          # level: higher seed number goes through
    q1, q2, q3, q4 = (play(1, 6, 0)[0], play(3, 8, 0)[0], play(2, 5, 0)[0], play(4, 7, 0)[0])
    s1 = play(q1, q4, 1)[0]
    s2 = play(q2, q3, 1)[0]
    champ, runner = play(s1, s2, 2)
    return "%s/%s" % (name[champ], name[runner])


# ---------------------------------------------------------------- u18
B["u18"] = """Pumas 4, Vipers 1
Jackdaws 2, Pumas 2
Pumas 3, Minnows 4
Bisons 0, Pumas 3
Storks 3, Vipers 3
Storks 5, Jackdaws 2
Minnows 3, Storks 3
Storks 2, Bisons 0
Vipers 2, Minnows 0
Bisons 1, Vipers 4
Jackdaws 3, Minnows 1
Bisons 2, Jackdaws 1"""


def u18():
    pts, gf, ga = {}, {}, {}
    seen = set()
    for line in B["u18"].split("\n"):
        left, right = line.split(", ")
        (a, x), (b, y) = left.rsplit(" ", 1), right.rsplit(" ", 1)
        x, y = int(x), int(y)
        assert frozenset((a, b)) not in seen
        seen.add(frozenset((a, b)))
        for t, f, g in ((a, x, y), (b, y, x)):
            gf[t] = gf.get(t, 0) + f
            ga[t] = ga.get(t, 0) + g
            p = 2 if f > g else 1 if f == g else 0
            if f - g >= 3:
                p += 1
            pts[t] = pts.get(t, 0) + p
    keys = {t: (-pts[t], -gf[t], ga[t], t) for t in pts}
    order = sorted(pts, key=keys.get)
    return [[t, pts[t]] for t in order]


# ---------------------------------------------------------------- u19
B["u19"] = """item | cost | paid by | shared by
Gas bill | 180 | Abena | all four
Broadband | 48 | Ravi | all four
Takeaway | 54 | Solveig | Solveig, Tomasz, Ravi
Window cleaner | 30 | Tomasz | Abena, Tomasz
Cinema tickets | 39 | Ravi | Abena, Solveig, Tomasz
Cleaning supplies | 28 | Abena | all four
Taxi home | 26 | Tomasz | Ravi, Solveig
Birthday cake | 33 | Solveig | Ravi, Abena, Solveig
Parking permit | 64 | Ravi | Ravi, Tomasz
Water bill | 132 | Tomasz | all four"""


def u19():
    people = ["Abena", "Ravi", "Solveig", "Tomasz"]
    net = {p: F(0) for p in people}
    for item, cost, payer, shared in rows(B["u19"], "|"):
        group = people if shared == "all four" else shared.split(", ")
        assert set(group) <= set(people) and len(set(group)) == len(group)
        net[payer] += int(cost)
        for p in group:
            net[p] -= F(int(cost), len(group))
    assert sum(net.values()) == 0
    return {p: num(v) for p, v in net.items()}


# ---------------------------------------------------------------- u20
B["u20"] = """worker,day,shift
Imogen,Mon,07:00-12:30
Imogen,Wed,07:00-15:20
Imogen,Sat,08:00-13:35
Imogen,Sun,09:00-14:00
Radek,Tue,06:30-14:50
Radek,Thu,06:30-12:00
Radek,Sun,08:00-16:20
Chanel,Mon,10:00-18:50
Chanel,Fri,10:00-15:00
Chanel,Sat,09:30-16:10
Osgar,Tue,12:00-18:05
Osgar,Fri,12:00-17:30
Osgar,Sat,07:00-11:15
Osgar,Sun,10:00-15:45"""


def u20():
    rate = {"Imogen": F("16.80"), "Radek": F("19.20"), "Chanel": F("21.60"), "Osgar": F("14.40")}
    pay = {w: F(0) for w in rate}
    for worker, day, shift in rows(B["u20"]):
        a, b = shift.split("-")
        mins = minutes(b) - minutes(a)
        assert mins > 0
        if mins > 330:
            mins -= 20
        hours = F(mins, 60)
        if day == "Sun":
            pay[worker] += hours * rate[worker] * F(3, 2)
        else:
            assert day in ("Mon", "Tue", "Wed", "Thu", "Fri", "Sat")
            basic = min(hours, F(6))
            pay[worker] += basic * rate[worker] + (hours - basic) * rate[worker] * F(5, 4)
    return {w: num(p) for w, p in pay.items()}


SOLVERS = [u01, u02, u03, u04, u05, u06, u07, u08, u09, u10,
           u11, u12, u13, u14, u15, u16, u17, u18, u19, u20]
KINDS = ["json", "json", "text", "text", "text", "text", "text", "json", "json", "json",
         "json", "text", "json", "json", "json", "text", "text", "json", "json", "json"]


def same(a, b):
    """Exact JSON equality: types matter, list order matters, key order does not."""
    if isinstance(a, dict) and isinstance(b, dict):
        return a.keys() == b.keys() and all(same(a[k], b[k]) for k in a)
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(same(x, y) for x, y in zip(a, b))
    if isinstance(a, bool) or isinstance(b, bool) or isinstance(a, (dict, list)) or isinstance(b, (dict, list)):
        return False
    return type(a) in (int, float, str) and type(b) in (int, float, str) and \
        isinstance(a, str) == isinstance(b, str) and a == b


def main():
    cases = json.loads((HERE / "general.json").read_text(encoding="utf-8"))
    bad = 0
    if len(cases) != 20:
        print("FAIL: expected 20 questions, found", len(cases))
        bad += 1
    for i, (case, solver, kind) in enumerate(zip(cases, SOLVERS, KINDS), 1):
        tag = "u%02d" % i
        problems = []
        if case.get("id") != "general-" + tag:
            problems.append("id is %r" % case.get("id"))
        if sorted(case) != ["expect", "id", "kind", "prompt"]:
            problems.append("fields are %r" % sorted(case))
        if case.get("kind") != kind:
            problems.append("kind is %r, want %r" % (case.get("kind"), kind))
        prompt = case.get("prompt", "")
        raw = prompt.encode("utf-8")
        if len(raw) > 4000 or any(c > 126 or (c < 32 and c != 10) for c in raw):
            problems.append("prompt too long or not plain ASCII")
        for key, block in B.items():
            if key.startswith(tag):
                for part in (block if isinstance(block, tuple) else (block,)):
                    if part not in prompt:
                        problems.append("data block %s is not in the prompt" % key)
        try:
            want = solver()
        except AssertionError as err:
            problems.append("solver check failed: %r" % (err,))
            want = None
        if want is not None and not same(case.get("expect"), want):
            problems.append("stored %r, recomputed %r" % (case.get("expect"), want))
        if problems:
            bad += 1
            print("FAIL general-%s: %s" % (tag, "; ".join(problems)))
        else:
            print("ok   general-%s  %s" % (tag, json.dumps(want)))
    if bad:
        print("%d problem(s)" % bad)
        sys.exit(1)
    print("all 20 stored answers match the recomputed ones")


if __name__ == "__main__":
    main()
