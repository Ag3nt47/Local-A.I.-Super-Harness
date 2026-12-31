"""Recompute every answer in planning.json from the data typed below. Run inside this folder."""
import heapq
import itertools
import json
import math
import re
import sys
from collections import Counter, OrderedDict, defaultdict, deque
from fractions import Fraction
from functools import lru_cache


def rows(text, sep="|"):
    return [[x.strip() for x in line.split(sep)] for line in text.strip().splitlines() if line.strip()]


def names(text):
    """Comma or blank separated names; '-' and 'none' mean empty."""
    return [x for x in re.split(r"[,\s]+", text.strip()) if x and x not in ("-", "none")]


def ints(text):
    return [int(x) for x in re.findall(r"-?\d+", text)]


def clock(text):
    p = [int(x) for x in text.split(":")]
    return p[0] * 60 + p[1] if len(p) == 2 else p[0] * 3600 + p[1] * 60 + p[2]


def topo(pre):
    """Topological order of {node: predecessors}; raises on a cycle."""
    done, out = set(), []
    while len(out) < len(pre):
        ready = [n for n in pre if n not in done and all(p in done for p in pre[n])]
        assert ready, "cycle"
        done.update(ready)
        out += ready
    return out


def closure(start, nxt):
    seen, todo = set(start), list(start)
    while todo:
        for m in nxt.get(todo.pop(), ()):
            if m not in seen:
                seen.add(m)
                todo.append(m)
    return seen


def only(items):
    items = list(items)
    assert len(items) == 1, f"not unique: {items[:5]}"
    return items[0]


def best(pairs):
    """The value with the smallest key, which must be reached once."""
    pairs = sorted(pairs, key=lambda p: p[0])
    assert len(pairs) == 1 or pairs[0][0] != pairs[1][0], f"tie: {pairs[:3]}"
    return pairs[0][1]


def same(*values):
    assert all(v == values[0] for v in values), f"methods disagree: {values}"
    return values[0]


# Data exactly as printed in the prompts; main() checks that each piece occurs there.
DATA = {
    'forge-p01': {
    },
    'forge-p02': {
        'tasks': """\
id | task | days | links
A | freeze ledger schema | 3 | -
B | provision new cluster | 7 | -
C | replicate history | 9 | A FS+1, B SS+4
D | rewrite posting service | 12 | A FS+0
E | contract tests | 5 | D SS+6
F | shadow traffic | 8 | C FS-2, D FS+0
G | fraud rules port | 10 | A SS+2
H | fraud rules sign-off | 2 | G FS+3, E FF+4
I | reconcile reports | 6 | F SS+3, H FS+0
J | load test | 4 | F FS-3, B FS+5
K | fix load findings | 5 | J SS+2
L | train support | 3 | I SS+1
M | go / no-go | 1 | I FS+1, K FS+0, L FF+2
N | cut over | 2 | M FS+2, H FS+6""",
    },
    'forge-p03': {
        'tasks': """\
task | skill | hours | after | rank
T1 | backend | 4 | - | 5
T2 | backend | 3 | - | 2
T3 | frontend | 5 | - | 1
T4 | backend | 6 | T2 | 9
T5 | backend | 2 | T1 | 3
T6 | frontend | 3 | T2 | 4
T7 | backend | 5 | T1, T2 | 7
T8 | QA | 2 | T3 | 6
T9 | QA | 4 | T5, T6 | 8
T10 | backend | 3 | T4, T5 | 1
T11 | frontend | 4 | T7, T3 | 2
T12 | QA | 3 | T10, T11 | 5
T13 | backend | 2 | T9 | 4
T14 | frontend | 2 | T9, T10 | 3
T15 | QA | 1 | T13, T14 | 9
T16 | backend | 4 | T8 | 6""",
    },
    'forge-p04': {
        'plan': """\
id | what | length | needs
A | auth token change | 4 | -
B | billing export | 2 | -
C | schema review | 1 | -
D | migration script | 3 | C
E | deploy migration to staging | window | D
F | auth integration test | 2 | A, E
G | billing test data | 3 | B
H | billing test run | 3 | G, E
I | release notes | 2 | B, C
J | deploy to staging | window | F, H
K | regression | 4 | J
L | docs translation | 5 | I
M | sign-off | 1 | K, L
N | deploy to production | window | M""",
    },
    'forge-p05': {
        'index': """\
web 5.1: core>=3.0, auth>=2.2,<3.0
web 5.0: core>=2.8, auth>=2.1, log>=1.9
web 4.9: core>=2.6,<3.0, auth>=1.8
web 4.7: core>=2.4,<2.9
core 3.1: log>=1.10, codec>=4.0
core 3.0: log>=1.9, codec>=3.5,<4.0
core 2.9: log>=1.8, codec>=3.4
core 2.8: codec>=3.2,<3.6
core 2.6: -
orm 7.4: core>=3.0, codec<4.0, log>=1.10
orm 7.3: core>=2.8, codec>=3.4
orm 7.1: core<2.9
orm 6.9: -
auth 3.0: codec>=4.0, log>=1.9
auth 2.4: codec>=3.6, core<3.0
auth 2.2: codec>=3.4, queue<1.5
auth 2.1: codec<3.6
auth 1.8: -
queue 1.6: core>=2.9, log<1.10
queue 1.5: log>=1.8, orm>=7.2
queue 1.4: log<1.10
queue 1.2: -
log 1.11: codec>=4.0
log 1.10: codec>=3.5
log 1.9: codec<4.0
log 1.8: -
codec 4.1: -
codec 4.0: -
codec 3.6: -
codec 3.5: -
codec 3.4: -
codec 3.2: -""",
    },
    'forge-p06': {
        'targets': """\
lib base | deps - | exports -
lib strings | deps base | exports base
lib proto_user | deps base | exports -
lib proto_order | deps proto_user | exports proto_user
lib config | deps strings | exports -
lib net | deps strings, config | exports strings
lib auth | deps net, proto_user | exports -
lib cart | deps proto_order, config | exports proto_order
lib pricing | deps cart, base | exports cart
lib search | deps net | exports net
lib render | deps search, strings | exports -
lib report | deps pricing, proto_user | exports pricing
lib mailer | deps report, auth | exports -
bin api | deps auth, cart
bin worker | deps mailer
bin crawler | deps search
bin admin | deps render, report
bin migrate | deps config, proto_user
bin fetch | deps net
bin tokens | deps auth""",
    },
    'forge-p07': {
        'imports': """\
app: api, settings, jobs
api: api.routes, auth
api.routes: catalog, orders.views, auth(l)
auth: settings, users
users: db, events(t), mail
db: settings, metrics
metrics: settings, app(t)
settings: env
env: app(l)
catalog: db, search
search: db, catalog(t), pricing
pricing: settings, orders.rules
orders: orders.model, mail
orders.model: db, users
orders.views: orders, pricing, auth
orders.rules: orders.model, promo
promo: catalog, stock
stock: db, search.index
search.index: metrics, stock(t), orders.rules
mail: settings, mail.templates
mail.templates: env, users(l)
jobs: stock, mail, orders, api(l)""",
    },
    'forge-p08': {
        'calls': """\
login: session_new, audit
session_new: token_sign, cache_put
refund: ledger_post, notify
ledger_post: db_tx, audit
checkout: price_cart, ledger_post, stock_hold
price_cart: tax_rate, coupon_apply
stock_hold: db_tx, cache_put
notify: template, queue_push
export_csv: ledger_read, template
ledger_read: db_tx
nightly: export_csv, stock_sweep
stock_sweep: stock_hold, queue_push
password_reset: token_sign, notify
invoice: tax_rate, ledger_read, template""",
        'tests': """\
t01 | 41 s | login
t02 | 67 s | refund
t03 | 128 s | checkout
t04 | 59 s | password_reset
t05 | 93 s | nightly
t06 | 38 s | invoice
t07 | 52 s | export_csv, login
t08 | 71 s | price_cart, notify
t09 | 45 s | stock_sweep
t10 | 34 s | ledger_post
t11 | 47 s | coupon_apply, session_new
t12 | 29 s | template, tax_rate""",
    },
    'forge-p09': {
        'regions': """\
region | load | capacity | fallback | patch minutes
ams | 40 | 95 | fra | 70
fra | 50 | 120 | ams | 20
lon | 35 | 80 | ams | 20
mad | 20 | 60 | lon | 60
nyc | 55 | 130 | ord | 60
ord | 40 | 110 | nyc | 70
sjc | 55 | 100 | ord | 15
gru | 25 | 60 | nyc | 70
sin | 30 | 85 | syd | 30
syd | 20 | 75 | sin | 20
bom | 35 | 65 | sin | 30""",
    },
    'forge-p10': {
        'nodes': """\
node | cpu | mem | zone | labels
n1 | 8 | 16 | a | ssd
n2 | 8 | 12 | a | -
n3 | 6 | 24 | b | ssd
n4 | 10 | 10 | b | -
n5 | 4 | 16 | c | ssd""",
        'pods': """\
pod | app | cpu | mem | needs
p1 | db | 3 | 8 | ssd
p2 | web | 2 | 2 | -
p3 | db | 3 | 8 | ssd
p4 | web | 2 | 2 | -
p5 | cache | 1 | 6 | -
p6 | web | 2 | 2 | -
p7 | batch | 4 | 3 | -
p8 | db | 3 | 8 | ssd
p9 | cache | 1 | 6 | -
p10 | web | 2 | 2 | -
p11 | api | 3 | 4 | -
p12 | batch | 4 | 3 | -
p13 | api | 3 | 4 | -
p14 | search | 2 | 7 | ssd""",
    },
    'forge-p11': {
        'sizes': 'a 30, b 25, c 20, d 15, e 40, f 10, g 35, h 5',
        'log': """\
0 GET a
4 GET b
9 GET c
13 GET a
18 GET d
22 GET f
27 GET b
31 GET e
36 GET c
40 GET a
45 GET f
49 DEL b
52 GET d
58 GET g
61 GET c
66 GET h
70 GET e
75 GET f
79 GET a
83 GET h
88 GET d
92 GET f
97 GET c
101 GET g
106 DEL a
108 GET h
113 GET b
117 GET e
122 GET f
128 GET d
131 GET c
137 GET h
142 GET b""",
    },
    'forge-p12': {
        'refs': """\
A B C D A E B F A C G B H A D I
C B A J E K C A F D L B C A M E
G A B N C D A H E B O F A C I D
B A P C G E A L B D C A J F B E""",
    },
    'forge-p13': {
        'requests': """\
r1 100 2
r2 250 3
r3 300 2
r4 420 1
r5 900 3
r6 950 1
r7 1300 2
r8 1800 4
r9 2100 1
r10 2150 2
r11 2600 3
r12 2700 1
r13 3300 2
r14 3350 5
r15 4000 1
r16 4100 2""",
    },
    'forge-p14': {
        'down': 'down from 11 up to but not including 35, and again from 43 up to but not including 60',
    },
    'forge-p15': {
        'programs': """\
T1: S(a) X(b) S(c) X(d) commit
T2: X(c) S(e) X(a) commit
T3: S(b) S(d) X(e) commit
T4: X(f) S(b) X(c) commit
T5: S(d) S(a) X(f) commit
T6: S(e) X(g) S(f) S(b) commit""",
    },
    'forge-p16': {
        'columns': """\
tenant 1/50 1/2
type 1/20 1/4
status 1/5 1/2
created 1/1000 1/10
user 1/4000 1/8
amount 1/500 1/5""",
        'queries': """\
Q1 | 300 | tenant,type | created | amount
Q2 | 120 | tenant,status | - | user
Q3 | 900 | user | created | -
Q4 | 40 | type | amount | tenant
Q5 | 60 | tenant | amount | status
Q6 | 25 | status,type | created | user
Q7 | 200 | tenant,user | - | status""",
        'indexes': """\
I1 | tenant,type,created | 30000000
I2 | tenant,type,created,amount | 41000000
I3 | tenant,status,user | 34000000
I4 | user,created | 22000000
I5 | type,amount,tenant | 33000000
I6 | tenant,amount,status | 35000000
I7 | status,type,created | 28000000
I8 | user,tenant,status | 30000000
I9 | type,status,created,user | 45000000
I10 | tenant,status | 20000000""",
    },
    'forge-p17': {
        'flags': """\
flag | default | rollout | salt | requires | blocked by
new_nav | off | 80 | 11 | - | -
fast_search | off | 60 | 47 | new_nav | -
pay_v2 | off | 70 | 5 | - | legacy_pay
legacy_pay | off | 25 | 63 | - | -
wallet | off | 50 | 29 | pay_v2 | -
address_book | on | 100 | 0 | - | old_forms
old_forms | off | 30 | 82 | - | new_nav
checkout_v3 | off | 90 | 71 | pay_v2, address_book | -
one_click | off | 65 | 38 | checkout_v3, wallet | fast_search""",
    },
    'forge-p18': {
        'matrix': """\
later/earlier | auth | bill | cart | docs | i18n | jobs | perf | ui
auth | 0 | 3 | 1 | 0 | 2 | 4 | 6 | 2
bill | 5 | 0 | 2 | 0 | 1 | 3 | 2 | 0
cart | 2 | 6 | 0 | 1 | 3 | 0 | 5 | 7
docs | 1 | 1 | 0 | 0 | 4 | 0 | 2 | 2
i18n | 0 | 2 | 6 | 5 | 0 | 1 | 0 | 8
jobs | 3 | 1 | 2 | 0 | 0 | 0 | 7 | 1
perf | 4 | 5 | 3 | 0 | 1 | 2 | 0 | 3
ui | 3 | 2 | 4 | 1 | 6 | 0 | 5 | 0""",
        'review': 'auth 4, bill 6, cart 5, docs 1, i18n 3, jobs 4, perf 5, ui 6',
    },
    'forge-p19': {
        'capacity': 'backend 21, frontend 16, QA 13',
        'stories': """\
story | value | backend | frontend | QA | epic | notes
S1 | 13 | 5 | 2 | 2 | search | -
S2 | 8 | 2 | 3 | 1 | search | needs S1
S3 | 21 | 8 | 3 | 4 | billing | -
S4 | 5 | 1 | 2 | 1 | billing | needs S3
S5 | 11 | 3 | 4 | 2 | profile | -
S6 | 9 | 4 | 0 | 2 | profile | needs S12
S7 | 14 | 4 | 5 | 3 | mobile | not together with S11
S8 | 6 | 0 | 4 | 1 | mobile | needs S7
S9 | 10 | 5 | 1 | 1 | infra | -
S10 | 4 | 2 | 0 | 0 | infra | needs S9
S11 | 16 | 6 | 4 | 3 | mobile | not together with S7
S12 | 3 | 1 | 1 | 1 | profile | -
S13 | 7 | 2 | 2 | 2 | search | needs S1 or S9
S14 | 12 | 6 | 2 | 3 | billing | needs S3 and S10""",
    },
    'forge-p20': {
        'projects': """\
project | n | changed issues
core | 1300 | numbers divisible by 3
web | 847 | numbers greater than 512
ios | 200 | all
docs | 99 | none
infra | 1001 | numbers divisible by 4 or by 10
legacy | 0 | none
data | 615 | odd numbers up to 301, and every number from 500 on""",
    },
    'forge-p21': {
        'links': """\
P-M1 broken from 20 to 26, and from 31 to 60
P-M2 broken from 11 to 16, and from 34 to 60
P-M3 broken from 14 to 19, and from 25 to 33
P-Q broken from 8 to 10, and from 29 to 60""",
    },
    'forge-p22': {
        'tree': '/ ; /eng ; /eng/api ; /eng/api/keys ; /eng/web ; /ops ; /ops/runbooks ; /ops/runbooks/db ; /hr ; /hr/pay ; /shared ; /shared/plans',
        'groups': """\
all: staff, contractors
staff: eng, ops, mara
eng: api, web
api: ben, chen
web: dora, ben
ops: emil, farah
contractors: gus, hana, web-ext
web-ext: ivo, dora
leads: chen, farah, mara""",
        'rules': """\
/ all deny
/ staff allow
/eng eng allow
/eng contractors deny
/eng/api web deny
/eng/api leads allow
/eng/api/keys api deny
/eng/api/keys ben allow
/eng/web web-ext allow
/eng/web dora deny
/ops staff deny
/ops ops allow
/ops/runbooks leads deny
/ops/runbooks mara allow
/ops/runbooks/db emil deny
/ops/runbooks/db ops allow
/hr all deny
/hr mara allow
/hr/pay leads allow
/shared contractors allow
/shared/plans contractors deny
/shared/plans hana allow
/shared/plans web allow""",
    },
    'forge-p23': {
        'load': """\
180 210 260 340 420 560
610 590 480 450 300 280
260 250 520 700 760 730
640 400 220 180 160 150
150 140 390 410 200 190""",
    },
    'forge-p24': {
        'shards': """\
shard | GB | now on | tenant
s1 | 41 | A | red
s2 | 37 | A | blue
s3 | 29 | A | green
s4 | 23 | A | red
s5 | 31 | B | green
s6 | 19 | B | blue
s7 | 26 | B | red
s8 | 44 | C | blue
s9 | 13 | C | green
s10 | 17 | D | red
s11 | 11 | D | blue""",
        'limits': 'A 85, B 85, C 80, D 75',
    },
    'forge-p25': {
        'people': """\
Priya | UTC+5:30 | Mon-Fri 09:00-18:00 local
Tomas | UTC+1 | Mon-Thu 08:00-16:30 local
Alicia | UTC-5 | Mon-Fri 07:00-15:00 local""",
        'blocked': """\
daily 02:00-03:15 backup
Mon 06:00-09:30 month-end close
Tue 07:45-08:30 board demo
Tue 13:00-15:00 marketing send
Wed 00:00-24:00 partner freeze
Thu 05:00-07:15 index rebuild
Thu 11:30-12:00 failover drill
Fri 10:00-24:00 weekend freeze""",
    },
    'forge-p26': {
        'packages': """\
package | version | depends on (* = re-exported)
tokens | 2.4.1 | -
icons | 0.9.3 | tokens
theme | 1.12.0 | tokens*
buttons | 3.0.7 | theme*, icons
forms | 0.14.2 | buttons, validate
validate | 1.1.9 | -
tables | 2.2.0 | theme, buttons*
charts | 0.3.8 | tables, icons*
layout | 1.0.4 | tokens
admin | 4.7.2 | forms, tables*, layout
portal | 0.21.0 | admin, charts
docs | 1.8.8 | portal, theme""",
        'changes': 'tokens feature; icons breaking; validate fix; tables fix; layout breaking',
    },
    'forge-p27': {
        'jobs': """\
job | system | minutes:seconds | needs
lint | linux | 1:50 | -
build[linux] | linux | 6:20 | -
build[mac] | mac | 9:05 | -
build[win] | windows | 8:40 | -
unit[linux] | linux | 4:10 | build[linux]
unit[mac] | mac | 5:30 | build[mac]
unit[win] | windows | 7:15 | build[win]
e2e[chrome] | linux | 11:45 | build[linux], lint
e2e[firefox] | linux | 12:30 | build[linux], lint
e2e[safari] | mac | 10:20 | build[mac], lint
bench | linux | 8:00 | unit[linux]
sign | mac | 2:25 | unit[mac], unit[win]
image | linux | 3:35 | unit[linux], e2e[chrome]
scan | linux | 5:05 | image
publish | linux | 1:15 | sign, scan, e2e[firefox], e2e[safari], bench""",
    },
    'forge-p28': {
        'tasks': """\
task | normal days | needs | can be shortened by at most | cost per day saved
A | 5 | - | 2 | 900
B | 8 | - | 3 | 400
C | 6 | A | 2 | 700
D | 9 | A, B | 3 | 1100
E | 4 | B | 1 | 300
F | 7 | C, D | 2 | 1500
G | 5 | D, E | 2 | 600
H | 10 | E | 4 | 350
I | 6 | F, G | 2 | 1300
J | 3 | G, H | 1 | 250
K | 4 | I, J | 1 | 2100""",
    },
    'forge-p29': {
        'messages': """\
message | arrives | processing seconds
1 | 0 | 47
2 | 3 | 15
3 | 31 | 31
4 | 32 | 31
5 | 46 | 18
6 | 84 | 33
7 | 122 | 9
8 | 150 | 41
9 | 157 | 5
10 | 178 | 47
11 | 185 | 9
12 | 192 | 41""",
    },
    'forge-p30': {
        'steps': """\
step | needs | duration | failed tries before success | compensation duration
reserve_stock | - | 120 | 1 | 90
check_fraud | - | 340 | 0 | none
hold_card | check_fraud | 210 | 2 | 160
create_label | reserve_stock | 180 | 0 | 70
book_courier | create_label | 260 | 3 | 240
grant_points | hold_card | 90 | 0 | 50
send_invoice | hold_card, create_label | 150 | 1 | 130
charge_card | hold_card, book_courier | 230 | 4 | 300
update_crm | grant_points | 560 | 3 | 110
notify_shop | send_invoice, book_courier | 1760 | 0 | 80""",
    },
    'forge-p31': {
        'flushes': """\
64 48 80 32
96 64 64 40
56 72 88 24
64 64 120 16
48 80 72 56
32 96 104 64
80 40 64 48
88 56 72 104
64 32 96 40
72 64""",
    },
    'forge-p32': {
        'logs': """\
S1: 1 1 2 2 4 4 6 6 6
S2: 1 1 2 2 4 4 6
S3: 1 1 2 2 3 3 3 3
S4: 1 1 2 2 4 4 4 4 4 4
S5: 1 1 2 2 4 4
S6: 1 1 2 2 4 5 5
S7: 1 1 2 2 4 4 6 6""",
    },
    'forge-p33': {
        'stages': """\
stage | reads | output GB | scratch GB
A | - | 6 | 3
B | - | 9 | 1
C | A | 2 | 8
D | A, B | 7 | 4
E | B | 3 | 10
F | C, E | 5 | 2
G | D | 1 | 12
H | D, F | 4 | 6
I | C, G | 8 | 1
J | E, H | 2 | 9
K | I, J | 3 | 3""",
    },
    'forge-p34': {
        'broken': '5, 11, 13, 14, 19',
    },
    'forge-p35': {
        'start': 'n1 40, n2 65, n3 30, n4 55, n5 40, n6 90, n7 35, n8 50, n9 45',
        'stop': 'o1 10, o2 30, o3 10, o4 20, o5 60, o6 10, o7 30, o8 10, o9 25',
    },
    'forge-p36': {
        'layers': """\
[defaults]
db.host = localhost
db.port = 5432
db.pool.min = 2
db.pool.max = db.pool.min * 5
cache.ttl = 300
cache.nodes = [c1, c2]
http.timeout = cache.ttl / 10
http.retries = 3
features = [search, export]
[region-eu]
db.host = eu-db
db.pool.min = 4
cache.nodes += [c3]
http.timeout = 45
features -= [export]
[env-staging]
unset http.timeout
cache.ttl = http.retries * 40
db.pool.max = db.pool.max + 6
features += [beta, export]
[team-payments]
db = {host: pay-db, port: 6000}
cache.nodes = cache.nodes minus [c1]
http.retries = 5
features -= [search]
[command-line]
db.pool.min = 7
cache.nodes += [c4, c2]
features += [beta, trace]""",
    },
    'forge-p37': {
        'crontab': """\
*/25 * * * * | 7 | metrics
5-59/20 0-11 * * * | 13 | feeds
30 */3 * * * | 52 | dump
12 1,4,5,16 * * * | 95 | reindex
0 2-6 * * * | 22 | thumbs
48 */2 * * * | 29 | mail
*/40 3-5,20-22 * * * | 18 | cleanup
17 3 * * * | 200 | backup
55 23 * * * | 40 | rotate""",
    },
    'forge-p38': {
        'files': """\
file | start (s) | size (MB) | limit (MB/s)
f1 | 0 | 900 | 60
f2 | 2 | 1500 | 100
f3 | 4 | 240 | 15
f4 | 7 | 640 | 100
f5 | 10 | 130 | 10
f6 | 14 | 450 | 45
f7 | 20 | 700 | 100""",
    },
    'forge-p39': {
        'pauses': """\
08:00-12:00 pause 6 s
12:00-13:30 pause 2 s
13:30-18:00 pause 11 s
18:00-22:00 pause 1 s
22:00-08:00 pause 0 s""",
    },
    'forge-p40': {
        'slots': """\
2000/8 2100/12 2050/9 1900/140 1800/260 1750/310
1900/45 2000/20 2100/14 2200/11 2150/70 2100/90
2050/85 2000/95 2100/60 2200/75 2250/12 2300/9
2250/10 2200/6 2100/64 2000/240 1900/230 1950/30
2000/11 2050/10 2100/8 2150/9 2100/7 2000/12""",
    },
}


def q_p01(d):
    after = dict(C="AB", D="C", E="D", F="D", G="E", H="FG", I="H", J="I")
    heavy = set("DEFGH")

    def ok(w):
        p = {c: i for i, c in enumerate(w)}
        return (all(p[x] < p[t] for t in after for x in after[t])
                and (p["K"] < p["C"] or p["K"] > p["I"])
                and p["L"] - 1 in (p["D"], p["E"])
                and abs(p["K"] - p["J"]) > 1
                and not any(all(c in heavy for c in w[i:i + 4]) for i in range(9)))
    # Order the ten letters without K and L first, then put K and L everywhere.
    base = []

    def grow(w):
        if len(w) == 10:
            base.append(w)
        for c in "ABCDEFGHIJ":
            if c not in w and all(x in w for x in after.get(c, "")):
                grow(w + c)
    grow("")
    found = {v for w in base for i in range(11) for u in [w[:i] + "K" + w[i:]]
             for j in range(12) for v in [u[:j] + "L" + u[j:]] if ok(v)}
    # Second count: direct search with the rules checked step by step.
    out = []

    def step(w):
        if len(w) == 12:
            out.append(w)
            return
        for c in "ABCDEFGHIJKL":
            if c in w or any(x not in w for x in after.get(c, "")):
                continue
            if c == "K" and "C" in w and "I" not in w or c == "L" and w[-1:] not in ("D", "E"):
                continue
            if w and {w[-1], c} == {"K", "J"} or c in heavy and len(w) > 2 and set(w[-3:]) <= heavy:
                continue
            step(w + c)
    step("")
    assert sorted(out) == sorted(found)
    return dict(count=len(out), last=max(out))


def q_p02(d):
    T = {}
    for i, _, n, links in rows(d["tasks"])[1:]:
        T[i] = (int(n), [re.fullmatch(r"(\w) (FS|SS|FF)([+-]\d+)", x.strip()).groups()
                         for x in links.split(",") if x.strip() != "-"])

    def plan(push=None, by=0):
        s = {}
        for t in T:
            n, links = T[t]
            c = [0]
            for p, k, lag in links:
                lag = int(lag)
                c.append({"FS": s[p] + T[p][0] + lag, "SS": s[p] + lag, "FF": s[p] + T[p][0] + lag - n}[k])
            s[t] = max(c) + (by if t == push else 0)
        return s, max(s[t] + T[t][0] for t in T)
    s, end = plan()
    slack = {t: max(k for k in range(60) if plan(t, k)[1] <= end) for t in T}
    late = {t: end - T[t][0] for t in T}
    for t in reversed(T):
        for u in T:
            for p, k, lag in T[u][1]:
                if p == t:
                    lag, n, m = int(lag), T[t][0], T[u][0]
                    late[t] = min(late[t], late[u] - lag + {"FS": -n, "SS": 0, "FF": m - n}[k])
    same(slack, {t: late[t] - s[t] for t in T})
    return dict(end=end, G=slack["G"], K=slack["K"], zero=sum(v == 0 for v in slack.values()))


def q_p03(d):
    T = {r[0]: (r[1], int(r[2]), names(r[3]), int(r[4])) for r in rows(d["tasks"])[1:]}
    skill = dict(Ana="backend", Bo="backend", Cy="frontend", Di="QA")
    free, end, did, h = dict.fromkeys(skill, 0), {}, defaultdict(list), 0
    while len(end) < len(T):
        for who in ("Ana", "Bo", "Cy", "Di"):
            if free[who] > h or who == "Ana" and 11 <= h < 15:
                continue
            ready = [t for t in T if t not in end and T[t][0] == skill[who]
                     and all(end.get(p, 999) <= h for p in T[t][2])]
            for t in sorted(ready, key=lambda t: (-T[t][3], int(t[1:]))):
                n = T[t][1] + (who == "Bo")
                if who == "Ana" and h < 11 < h + n:
                    continue
                end[t] = free[who] = h + n
                did[who].append(t)
                break
        h += 1
    return dict(end=max(end.values()), bo=did["Bo"])


def q_p04(d):
    T = {r[0]: (r[2], names(r[3])) for r in rows(d["plan"])[1:]}
    work = [x for x in range(1, 200) if (x - 1) % 7 < 5 and x != 11]  # day 11 = Thursday, week 2

    def release(extra=None):
        fin = {}
        for t, (n, needs) in T.items():
            days = [x for x in work if x > max([fin[p] for p in needs], default=0)]
            if n == "window":
                fin[t] = next(x for x in days if (x - 1) % 7 in (1, 3))
            else:
                fin[t] = days[int(n) - 1 + 2 * (t == extra)]
        return fin["N"]
    r = release()
    return [t for t in T if T[t][0] != "window" and release(t) == r]


def ver(s):
    return tuple(int(x) for x in s.split("."))


def meets(v, spec):
    for op, w in re.findall(r"(>=|<=|<|>|==|!=)([\d.]+)", spec):
        a, b = ver(v), ver(w)
        if not {">=": a >= b, "<=": a <= b, "<": a < b, ">": a > b, "==": a == b, "!=": a != b}[op]:
            return False
    return True


def q_p05(d):
    I = defaultdict(dict)
    for line in d["index"].splitlines():
        head, req = line.split(": ")
        p, v = head.split()
        I[p][v] = [] if req == "-" else re.findall(r"([a-z]+)((?:[<>=]+[\d.]+,?)+)", req)
    order = ["orm", "web", "queue", "auth", "core", "log", "codec"]

    def ok(s):
        return (all(meets(s[q], r) for p in s for q, r in I[p][s[p]] if q in s)
                and s.get("queue") != "1.2"
                and not (s.get("web") == "5.1" and "log" in s and ver(s["log"]) < (1, 10)))
    good = [c for c in itertools.product(*(I[p] for p in order)) if ok(dict(zip(order, c)))]
    top = max(good, key=lambda c: [ver(v) for v in c])

    def solve(s):
        if len(s) == 7:
            return s
        p = order[len(s)]
        for v in sorted(I[p], key=ver, reverse=True):
            t = {**s, p: v}
            if ok(t):
                r = solve(t)
                if r:
                    return r
    s = same(solve({}), dict(zip(order, top)))
    return {k: s[k] for k in ("web", "core", "auth", "log", "codec")}


def q_p06(d):
    L, B = {}, {}
    for r in rows(d["targets"]):
        kind, n = r[0].split()
        deps = names(r[1][5:])
        if kind == "lib":
            L[n] = (deps, names(r[2][8:]))
            assert set(L[n][1]) <= set(deps)
        else:
            B[n] = deps
    iface, src = {"proto_order", "search"}, {"proto_order", "cart", "search"}
    visible = {n: bool(iface & closure([n], {k: v[1] for k, v in L.items()})) for n in L}
    comp = {n for n in L if n in src or any(visible[x] for x in L[n][0])}
    link = {b for b in B if b == "fetch" or comp & closure(B[b], {k: v[0] for k, v in L.items()})}
    return dict(lib=sorted(comp), bins=len(link))


def cycles(G):
    out = []
    order = sorted(G)

    def go(path):
        for m in G[path[-1]]:
            if m == path[0]:
                out.append(path[:])
            elif m > path[0] and m not in path:
                go(path + [m])
    for n in order:
        go([n])
    return out


def q_p07(d):
    G = {}
    for line in d["imports"].splitlines():
        m, imp = line.split(": ")
        G[m] = set()
        for x in names(imp):
            if not x.endswith(")"):
                G[m].add(x)
                if "." in x and x.split(".")[0] != m:
                    if m.split(".")[0] != x.split(".")[0]:
                        G[m].add(x.split(".")[0])
    assert all(x in G for v in G.values() for x in v)
    cyc = cycles(G)
    short = only(c for c in cyc if len(c) == min(map(len, cyc)))
    edges = [(a, b) for a in G for b in G[a]]
    a, b = only(e for e in edges if not cycles({x: G[x] - ({e[1]} if x == e[0] else set()) for x in G}))
    assert all(b == c[(c.index(a) + 1) % len(c)] for c in cyc)
    assert len(cyc) > 2
    return dict(cycle=short, cut=a + ">" + b)


def q_p08(d):
    G = {k: names(v) for k, v in (x.split(": ") for x in d["calls"].splitlines())}
    T = {r[0]: (int(r[1].split()[0]), closure(names(r[2]), G)) for r in rows(d["tests"])}
    touched = "token_sign coupon_apply queue_push ledger_read cache_put audit tax_rate template".split()
    fits = []
    for k in range(1, 13):
        for c in itertools.combinations(T, k):
            n = Counter(f for t in c for f in T[t][1])
            if (all(n[f] >= 1 for f in touched) and n["template"] > 1 and n["cache_put"] > 1
                    and not {"t07", "t09"} <= set(c)):
                fits.append((sum(T[t][0] for t in c), list(c)))
    c = best(fits)
    return dict(tests=c, seconds=sum(T[t][0] for t in c))


def q_p09(d):
    R = {r[0]: (int(r[1]), int(r[2]), r[3], int(r[4])) for r in rows(d["regions"])[1:]}

    def fits(w):
        extra = Counter()
        for r in w:
            extra[R[r][2]] += R[r][0]
        return (len(w) <= 4 and sum(extra.values()) <= 130 and not any(f in w for f in extra)
                and all(R[f][0] + extra[f] <= R[f][1] for f in extra))
    rest = [r for r in R if r != "syd"]
    assert fits(["syd"])
    waves = [frozenset(c) for k in (1, 2, 3, 4) for c in itertools.combinations(rest, k) if fits(c)]
    cost = {w: max(R[r][3] for r in w) for w in waves}

    @lru_cache(None)
    def plans(left):  # {number of waves: minutes}
        if not left:
            return {0: 0}
        first, out = min(left), {}
        for w in waves:
            if first in w and w <= left:
                for n, m in plans(left - w).items():
                    out[n + 1] = min(out.get(n + 1, 9999), m + cost[w])
        return out
    p = plans(frozenset(rest))
    # Second method: cheapest way to cover exactly, by growing sets of patched regions.
    reach = {(frozenset(), 0): 0}
    for left in range(len(rest)):
        for (s, n), m in list(reach.items()):
            if n == left:
                for w in waves:
                    if not w & s and m + cost[w] < reach.get((s | w, n + 1), 9999):
                        reach[s | w, n + 1] = m + cost[w]
    same(p, {n: m for (s, n), m in reach.items() if len(s) == len(rest)})
    k = min(p)
    return [k + 1, p[k] + 20, min(p.values()) + 20]


def q_p10(d):
    N = {r[0]: [int(r[1]), int(r[2]), r[3], r[4]] for r in rows(d["nodes"])[1:]}
    P = {r[0]: (r[1], int(r[2]), int(r[3]), r[4]) for r in rows(d["pods"])[1:]}
    at, pending = {}, []

    def room(n):
        mine = [P[p] for p in at if at[p] == n]
        return N[n][0] - sum(p[1] for p in mine), N[n][1] - sum(p[2] for p in mine)

    def place(p):
        app, cpu, mem, need = P[p]
        can = []
        for n in N:
            c, m = room(n)
            same_app = [q for q in at if P[q][0] == app]
            if (c >= cpu and m >= mem and need in ("-", N[n][3])
                    and not (app == "db" and any(at[q] == n for q in same_app))
                    and sum(N[at[q]][2] == N[n][2] for q in same_app) < 2):
                can.append((-c, -m, n))
        if can:
            at[p] = min(can)[2]
        return bool(can)
    for p in P:
        if not place(p):
            pending.append(p)
    moved = [p for p in P if at.get(p) == "n1"]
    for p in moved:
        del at[p]
    del N["n1"]
    pending += [p for p in moved if not place(p)]
    N["n6"] = [8, 20, "c", "ssd"]
    pending = [p for p in pending if not place(p)]
    key = lambda p: int(p[1:])
    return dict(n4=sorted((p for p in at if at[p] == "n4"), key=key),
                n6=sorted((p for p in at if at[p] == "n6"), key=key), pending=sorted(pending, key=key))


def q_p11(d):
    size = {k: int(v) for k, v in (x.split() for x in d["sizes"].split(","))}
    cache, hits, gone = OrderedDict(), 0, 0  # object -> store time, oldest use first
    for line in d["log"].splitlines():
        t, op, x = line.split()
        t = int(t)
        if op == "DEL":
            cache.pop(x, None)
        elif x in cache and t - cache[x] < 60:
            hits += 1
            cache.move_to_end(x)
        else:
            cache.pop(x, None)
            while sum(size[k] for k in cache) + size[x] > 100:
                dead = [k for k in cache if t - cache[k] >= 60]
                del cache[min(dead, key=cache.get) if dead else next(iter(cache))]
                gone += 1
            cache[x] = t
    return dict(hits=hits, evictions=gone, cache=list(cache))


def lru_hits(refs, k):
    # Stack distance: a hit when fewer than k other pages came since the last use.
    n = 0
    for i, p in enumerate(refs):
        if p in refs[:i]:
            last = max(j for j in range(i) if refs[j] == p)
            n += len(set(refs[last + 1:i])) < k
    return n


def queue_hits(refs, k, touch):
    pool, n = [], 0
    for p in refs:
        if p in pool:
            n += 1
            if touch:
                pool.remove(p)
                pool.append(p)
        else:
            if len(pool) == k:
                pool.pop(0)
            pool.append(p)
    return n


def best_hits(refs, k):
    pool, n = set(), 0
    for i, p in enumerate(refs):
        if p in pool:
            n += 1
            continue
        if len(pool) == k:
            pool.remove(max(pool, key=lambda q: refs.index(q, i) if q in refs[i:] else 9999))
        pool.add(p)
    # Check against an exhaustive search over all victim choices.
    states = {frozenset(): 0}
    for p in refs:
        new = {}
        for s, h in states.items():
            if p in s:
                opts = [(s, h + 1)]
            elif len(s) < k:
                opts = [(s | {p}, h)]
            else:
                opts = [(s - {q} | {p}, h) for q in s]
            for u, g in opts:
                new[u] = max(new.get(u, -1), g)
        states = new
    return same(n, max(states.values()))


def q_p12(d):
    refs = d["refs"].split()
    for k in range(1, 20):
        same(lru_hits(refs, k), queue_hits(refs, k, True))
    k = next(k for k in range(1, 20) if lru_hits(refs, k) >= 24)
    return [k, best_hits(refs, k), queue_hits(refs, k, False)]


def q_p13(d):
    todo = []
    for line in d["requests"].splitlines():
        r, t, c = line.split()
        heapq.heappush(todo, (int(t), int(r[1:]), int(c), 1))
    tokens, tick, slow, lost, last = 6, 500, 0, [], None
    while todo:
        t, r, c, n = heapq.heappop(todo)
        while tick <= t:
            tokens, tick = min(6, tokens + 1), tick + 500
        if tokens >= c:
            tokens -= c
            slow = 0 if tokens else 300
            last = (r, t)
        elif n == 4:
            lost.append(r)
        else:
            heapq.heappush(todo, (t + 200 * 2 ** n + slow, r, c, n + 1))
    return dict(given_up=["r%d" % r for r in sorted(lost)], last="r%d" % last[0], at=last[1])


def q_p14(d):
    down = ints(d["down"])
    up = lambda t: not (down[0] <= t < down[1] or down[2] <= t < down[3])
    t, streak, opened, period, probe, sent, failed = 0, 0, 0, 8, False, 0, []
    for job in range(1, 13):
        t = max(t, 5 * (job - 1))
        for attempt in (1, 2, 3):
            if probe and t < opened + period:
                good = False
            else:
                sent += 1
                good = up(t)
                t += 1 if good else 3
                if good:
                    streak, probe, period = 0, False, 8
                elif probe:
                    opened, period = t, min(20, 2 * period)
                else:
                    streak += 1
                    if streak == 3:
                        opened, probe = t, True
            if good:
                break
            if attempt == 3:
                failed.append(job)
            else:
                t += 2 * attempt
    return dict(failed=failed, sent=sent, end=t)


def lock_sim(text, victim_key):
    prog = {}
    for line in text.splitlines():
        t, steps = line.split(": ")
        prog[t] = re.findall(r"([SX])\((\w)\)|(commit)", steps)
    held, queue = defaultdict(dict), defaultdict(list)  # object -> {txn: mode}, [(txn, mode)]
    pc, waiting, aborted, committed = dict.fromkeys(prog, 0), {}, [], []

    def clash(a, b):
        return "X" in (a, b)

    def free(t, o, mode, ahead):
        return not any(u != t and clash(mode, m) for u, m in [*held[o].items(), *ahead])

    def end(t):
        objs = {o for o in held if t in held[o]}
        for o in objs:
            del held[o][t]
        if t in waiting:
            o = waiting.pop(t)
            queue[o] = [q for q in queue[o] if q[0] != t]
            objs.add(o)
        for o in sorted(objs):
            while queue[o] and free(*[(u, o, m, []) for u, m in queue[o][:1]][0]):
                u, m = queue[o].pop(0)
                held[o][u] = "X" if "X" in (m, held[o].get(u)) else m
                del waiting[u]
                pc[u] += 1

    def graph():
        g = {}
        for t, o in waiting.items():
            i = [q[0] for q in queue[o]].index(t)
            mode = queue[o][i][1]
            g[t] = {u for u, m in [*held[o].items(), *queue[o][:i]] if u != t and clash(mode, m)}
        return g
    for _ in range(100):
        for t in prog:
            if t in aborted or t in committed or t in waiting:
                continue
            mode, o, com = prog[t][pc[t]]
            if com:
                committed.append(t)
                end(t)
                continue
            if free(t, o, mode, queue[o]):
                held[o][t] = "X" if "X" in (mode, held[o].get(t)) else mode
                pc[t] += 1
                continue
            queue[o].append((t, mode))
            waiting[t] = o
            while True:
                g = graph()
                loop = [u for u in g if u in closure(g[u], g)]
                if not loop:
                    break
                v = min(loop, key=lambda u: victim_key(u, sum(u in h for h in held.values())))
                aborted.append(v)
                end(v)
    assert len(aborted) + len(committed) == len(prog)
    return aborted, committed


def q_p15(d):
    a, c = lock_sim(d["programs"], lambda t, n: (n, -int(t[1:])))
    return dict(aborted=a, committed=c)


def q_p16(d):
    C = {}
    for line in d["columns"].splitlines():
        c, e, r = line.split()
        C[c] = (Fraction(e), Fraction(r))
    Q = [(int(r[1]), names(r[2]), names(r[3]), names(r[4])) for r in rows(d["queries"])]
    I = {r[0]: (names(r[1]), int(r[2])) for r in rows(d["indexes"])}
    N = 2000000

    def cost(q, cols):
        _, eq, rg, sel = q
        if cols[0] not in eq + rg:
            return N
        m = Fraction(N)
        for c in cols:
            if c in eq:
                m *= C[c][0]
            else:
                if c in rg:
                    m *= C[c][1]
                break
        return m if set(eq + rg + sel) <= set(cols) else 4 * m
    out = []
    for k in range(5):
        for s in itertools.combinations(I, k):
            tot = sum(I[i][1] for i in s) + sum(q[0] * min([N] + [cost(q, I[i][0]) for i in s]) for q in Q)
            out.append((tot, s))
    s = best(out)
    tot = min(out)[0]
    assert tot.denominator == 1
    return dict(indexes=list(s), total=int(tot))


def q_p17(d):
    F = {r[0]: (r[1], int(r[2]), int(r[3]), names(r[4]), names(r[5])) for r in rows(d["flags"])[1:]}

    def on(f, u):
        dflt, roll, salt, req, blk = F[f]
        own = dflt == "on" or (37 * u + salt) % 100 < roll
        if u % 10 == 0 and f in ("fast_search", "wallet"):
            own = f == "wallet"
        if 21 <= u <= 40 and f == "new_nav":
            own = False
        return own and all(on(x, u) for x in req) and not any(on(x, u) for x in blk)
    U = range(1, 101)
    return [sum(on("checkout_v3", u) for u in U), sum(on("one_click", u) for u in U),
            min(u for u in U if on("checkout_v3", u) and not on("wallet", u) and not on("new_nav", u))]


def q_p18(d):
    M = rows(d["matrix"])
    cols = M[0][1:]
    C = {(r[0], c): int(v) for r in M[1:] for c, v in zip(cols, r[1:])}
    R = {k: int(v) for k, v in (x.split() for x in d["review"].split(","))}

    def ok(o):
        return (o.index("auth") < o.index("cart") and o.index("ui") < o.index("docs")
                and 0 < o.index("perf") < 7 and o.index("bill") >= 2)

    def hours(o):
        return (sum(R.values()) + sum(C[o[j], o[i]] for j in range(8) for i in range(j))
                + (o[o.index("perf") + 1] != "docs"))
    order = best((hours(o), o) for o in itertools.permutations(cols) if ok(o))

    @lru_cache(None)
    def go(done, last):
        if len(done) == 8:
            return 0
        t = [999]
        for b in cols:
            if (b in done or b == "cart" and "auth" not in done or b == "docs" and "ui" not in done
                    or b == "perf" and len(done) in (0, 7) or b == "bill" and len(done) < 2):
                continue
            t.append(R[b] + sum(C[b, a] for a in done) + (last == "perf" and b != "docs")
                     + go(done | {b}, b))
        return min(t)
    return dict(order=list(order), hours=same(hours(order), go(frozenset(), "")))


def q_p19(d):
    be, fe, qa = ints(d["capacity"])
    S = {r[0]: [int(x) for x in r[1:5]] for r in rows(d["stories"])[1:]}
    out = []
    for m in range(1 << 14):
        s = {"S%d" % (i + 1) for i in range(14) if m >> i & 1}
        need = lambda a, *b: a not in s or set(b) <= s
        if not (need("S2", "S1") and need("S4", "S3") and need("S6", "S12") and need("S8", "S7")
                and need("S10", "S9") and need("S14", "S3", "S10")
                and ("S13" not in s or s & {"S1", "S9"}) and not {"S7", "S11"} <= s):
            continue
        v, b, f, q = (sum(S[x][i] for x in s) for i in range(4))
        if f <= fe and q <= qa and b <= be + min(4, fe - f) // 2:
            v += 6 * ({"S1", "S2", "S13"} <= s) + 5 * ({"S5", "S6", "S12"} <= s)
            out.append((-v, sorted(s, key=lambda x: int(x[1:]))))
    s = best(out)
    return dict(value=-min(out)[0], stories=s)


def q_p20(d):
    rule = dict(core=lambda i: i % 3 == 0, web=lambda i: i > 512, ios=lambda i: True, docs=lambda i: False,
                infra=lambda i: i % 4 == 0 or i % 10 == 0, legacy=lambda i: False,
                data=lambda i: i % 2 and i <= 301 or i >= 500)
    calls = size = 0
    for name, n, _ in rows(d["projects"])[1:]:
        n, page = int(n), 0
        while True:
            ids = [i for i in range(100 * page + 1, 100 * page + 101) if i <= n]
            calls, size, page = calls + 1, size + 900 + 340 * len(ids), page + 1
            ch = [i for i in ids if rule[name](i)]
            for j in range(0, len(ch), 25):
                calls, size = calls + 1, size + 250 + 1600 * len(ch[j:j + 25])
            extra = sum(i % 40 == 0 for i in ch)
            calls, size = calls + extra, size + 700 * extra
            if len(ids) < 100:
                break
    return dict(calls=calls, bytes=size, minute=(calls - 1) // 60)


def q_p21(d):
    broken = {}
    for line in d["links"].splitlines():
        a, b, c, e = ints(line.split(" broken ")[1])
        broken[line.split()[0]] = lambda t, r=(a, b, c, e): r[0] <= t <= r[1] or r[2] <= t <= r[3]
    got = {m: [t for t in range(0, 61, 3) if not broken["P-" + m](t)] for m in ("M1", "M2", "M3")}
    suspect = lambda m, s: s >= max(t for t in got[m] if t <= s) + 7
    start = next(s for s in range(61) if sum(suspect(m, s) for m in got) >= 2)
    stop = next((s for s in range(200) if sum(any(s - 8 <= t <= s for t in got[m]) for m in got) < 2), None)
    refused = lost = 0
    for t in range(61):
        if t >= start + 4:
            continue
        if t >= stop:
            refused += 1
            continue
        u = t
        while u < 1000 and u <= 60 and broken["P-Q"](u):
            u += 1
        lost += u + 2 > start
    return dict(promoted=start + 4, refused=refused, lost=lost)


def q_p22(d):
    tree = [x.strip() for x in d["tree"].split(";")]
    G = {k: names(v) for k, v in (x.split(": ") for x in d["groups"].splitlines())}
    users = "ben chen dora emil farah gus hana ivo mara".split()
    member = {g: closure([g], G) & set(users) for g in G}
    R = defaultdict(list)
    for line in d["rules"].splitlines():
        f, who, eff = line.split()
        assert f in tree and (who in G or who in users)
        R[f].append((who, eff))

    def may(u, f):
        while True:
            own = [e for w, e in R[f] if w == u]
            if own:
                return own[0] == "allow"
            mine = [(member[w], e) for w, e in R[f] if w in G and u in member[w]]
            if mine:
                allow = [m for m, e in mine if e == "allow"]
                return bool(allow) and all(any(m > a for a in allow) for m, e in mine if e == "deny")
            if f == "/":
                return False
            f = f.rsplit("/", 1)[0] or "/"
    who = lambda f: [u for u in users if may(u, f)]
    return dict(pairs=sum(len(who(f)) for f in tree), plans=who("/shared/plans"), db=who("/ops/runbooks/db"))


def q_p23(d):
    load = ints(d["load"])
    ready, orders = 4, {}
    want, seen, over, drop = [], [], 0, 0
    for m, x in enumerate(load):
        ready += orders.get(m - 3, 0)
        seen.append(ready)
        over += x > 50 * ready
        drop += max(0, x - 50 * ready)
        want.append(min(20, max(3, -(-x // 35))))
        total = ready + sum(v for k, v in orders.items() if k > m - 3)
        if want[m] > total:
            orders[m] = min(5, want[m] - total)
        elif (want[m] < total and m >= 2 and not any(k >= m - 4 for k in orders)
              and max(want[m - 2:]) < total):
            ready = max(max(want[m - 2:]), ready - 4)
    assert len(load) == 30
    return dict(peak=max(seen), overloaded=over, dropped=drop, pod_minutes=sum(seen))


def q_p24(d):
    S = [(r[0], int(r[1]), r[2], r[3]) for r in rows(d["shards"])[1:]]
    cap = {k: int(v) for k, v in (x.split() for x in d["limits"].split(","))}
    N = "ABCD"

    def fits(n, held):
        c = Counter(S[i][3] for i in held)
        return (sum(S[i][1] for i in held) <= cap[n]
                and all(v == 1 or v == 2 and (n, t) == ("A", "red") for t, v in c.items())
                and not (n == "D" and c["green"]))
    out = []

    def go(i, held, moved):
        if i == len(S):
            if all(sum(S[j][1] for j in h) >= 50 for h in held.values()):
                out.append((moved, {S[j][0]: n for n in N for j in held[n] if S[j][2] != n}))
            return
        for n in N:
            h = held[n] + [i]
            if fits(n, h):
                go(i + 1, {**held, n: h}, moved + S[i][1] * (n != S[i][2]))
    go(0, dict.fromkeys(N, []), 0)
    m = best(out)
    # Second method: choose the content of each node as a set, node after node.
    sets = {n: [set(c) for k in range(1, 6) for c in itertools.combinations(range(11), k)
                if fits(n, c) and sum(S[i][1] for i in c) >= 50] for n in N}
    low = min(sum(S[i][1] for n, c in zip(N, (a, b, c, e)) for i in c if S[i][2] != n)
              for a in sets["A"] for b in sets["B"] if not a & b
              for c in sets["C"] if not c & (a | b)
              for e in [set(range(11)) - a - b - c] if e in sets["D"])
    return dict(moved_gb=same(low, min(out, key=lambda x: x[0])[0]), moves=dict(sorted(m.items(), key=lambda x: int(x[0][1:]))))


def q_p25(d):
    days = ["Mon", "Tue", "Wed", "Thu", "Fri"]
    span = lambda s: [clock(x) for x in s.split("-")]
    on = defaultdict(set)
    for name, zone, shift in rows(d["people"]):
        h, m = ints(zone.replace(":", " ")) if ":" in zone else (ints(zone)[0], 0)
        off = h * 60 + m
        dd, hh, _ = shift.split()
        a, b = span(hh)
        last = days.index(dd.split("-")[1])
        for k in range(last + 1):
            if (name, k) != ("Tomas", 2):
                on[name] |= set(range(k * 1440 + a - off, k * 1440 + b - off))
    bad = set()
    for line in d["blocked"].splitlines():
        w, hh = line.split()[:2]
        a, b = span(hh)
        for k in range(5) if w == "daily" else [days.index(w)]:
            bad |= set(range(k * 1440 + a, k * 1440 + b))
    ok = []
    for s in range(0, 5 * 1440 - 210 + 1, 15):
        t = range(s, s + 210)
        if (all(x in on["Priya"] for x in t[:60]) and not any(x in bad for x in t)
                and all(sum(x in v for v in on.values()) >= 2 for x in t)):
            ok.append(s)
    show = lambda s: "%s %02d:%02d" % (days[s // 1440], s % 1440 // 60, s % 60)
    return dict(earliest=show(ok[0]), latest=show(ok[-1]), count=len(ok))


def q_p26(d):
    P = {r[0]: (r[1], names(r[2])) for r in rows(d["packages"])[1:]}
    rank = ["none", "fix", "feature", "breaking"]
    own = dict(x.split() for x in d["changes"].split(";"))
    lev = {}
    for p in topo({k: [x.strip("*") for x in v[1]] for k, v in P.items()}):
        c = [rank.index(own.get(p, "none"))]
        for x in P[p][1]:
            q = lev[x.strip("*")]
            c.append(q if x.endswith("*") else int(q >= 2))
        lev[p] = max(c)

    def new(p):
        a, b, c = ver(P[p][0])
        k = lev[p] if a else {0: 0, 1: 1, 2: 1, 3: 2}[lev[p]]
        return ".".join(map(str, [(a, b, c), (a, b, c + 1), (a, b + 1, 0), (a + 1, 0, 0)][k]))
    return {p: new(p) for p in ("forms", "charts", "admin", "docs")}


def q_p27(d):
    J = {r[0]: (r[1], clock(r[2]) + (90 if r[1] == "windows" else 45), names(r[3])) for r in rows(d["jobs"])[1:]}
    price = dict(linux=8, windows=16, mac=80)
    cost = sum(-(-s // 60) * price[o] * (1 + (j == "e2e[firefox]")) for j, (o, s, _) in J.items())
    queue, run, done, failed, t = [j for j in J if not J[j][2]], [], {}, False, 0
    queued = set(queue)
    while len(done) < len(J):
        while queue and len(run) < 5:
            j = queue.pop(0)
            run.append((t + J[j][1], j))
        t = min(run)[0]
        again = []
        for e, j in [x for x in run if x[0] == t]:
            run.remove((e, j))
            if j == "e2e[firefox]" and not failed:
                failed = True
                again.append(j)
            else:
                done[j] = t
        fresh = [j for j in J if j not in queued and all(p in done for p in J[j][2])]
        assert not (again and fresh)
        queue += fresh + again
        queued |= set(fresh)
    return dict(cost=cost, end="%d:%02d" % divmod(done["publish"], 60))


def q_p28(d):
    T = {r[0]: (int(r[1]), names(r[2]), int(r[3]), int(r[4])) for r in rows(d["tasks"])[1:]}
    paths = []

    def walk(p):
        nxt = [t for t in T if p[-1] in T[t][1]]
        if not nxt:
            paths.append(p)
        for t in nxt:
            walk(p + [t])
    for t in T:
        if not T[t][1]:
            walk([t])
    out = []
    for cut in itertools.product(*(range(v[2] + 1) for v in T.values())):
        c = dict(zip(T, cut))
        if c["D"] + c["F"] > 4:
            continue
        if all(sum(T[t][0] - c[t] for t in p) <= 27 for p in paths):
            out.append((sum(T[t][3] * c[t] for t in T) + 500 * (c["I"] > 0), c))
    c = best(out)
    end = {}
    for t in T:
        end[t] = max([end[p] for p in T[t][1]], default=0) + T[t][0] - c[t]
    assert max(end.values()) <= 27
    return dict(cost=min(x[0] for x in out), cut={t: v for t, v in c.items() if v})


def q_p29(d):
    M = {int(r[0]): (int(r[1]), int(r[2])) for r in rows(d["messages"])[1:]}
    queue, hidden, gone = [], {}, set()
    job, idle, mails, last = {}, {1: 0, 2: 0}, Counter(), 0
    for s in range(2000):
        for w in (1, 2):
            if w in job and job[w][1] == s:
                m = job.pop(w)[0]
                mails[m] += 1
                last = s
                gone.add(m)
                hidden.pop(m, None)
                if m in queue:
                    queue.remove(m)
                idle[w] = s + 2
        for m in sorted(hidden):
            if hidden[m] == s:
                del hidden[m]
                queue.append(m)
        queue += [m for m in M if M[m][0] == s]
        for w in (1, 2):
            if w not in job and idle[w] <= s and queue:
                m = queue.pop(0)
                job[w] = (m, s + M[m][1])
                hidden[m] = s + 30
    assert len(gone) == len(M) and not job and not queue
    return dict(mails=sum(mails.values()), twice=[m for m in M if mails[m] > 1], last=last)


def q_p30(d):
    S = {r[0]: (names(r[1]), int(r[2]), int(r[3]), r[4]) for r in rows(d["steps"])[1:]}
    tries = {}  # step -> [(start, end, good)]
    for s in topo({k: v[0] for k, v in S.items()}):
        need, dur, bad, _ = S[s]
        if any(not tries[p] or not tries[p][-1][2] for p in need):
            tries[s] = []
            continue
        t = max([tries[p][-1][1] for p in need], default=0)
        tries[s] = []
        for n in range(4):
            tries[s].append((t, t + dur, n == bad))
            if n == bad:
                break
            t += dur + 100 * 2 ** n
    abort = min(v[-1][1] for v in tries.values() if v and not v[-1][2])
    live = {s: [x for x in v if x[0] < abort] for s, v in tries.items()}
    begin = max([abort] + [x[1] for v in live.values() for x in v])
    done = {s: v[-1][1] for s, v in live.items() if v and v[-1][2]}
    users = lambda s: {u for u in done if s in closure(S[u][0], {k: v[0] for k, v in S.items()})}
    end, start, t = {}, {}, begin
    todo = [s for s in done if S[s][3] != "none"]
    for s in done:
        if S[s][3] == "none":
            end[s] = 0
    while any(s not in start for s in todo):
        can = [s for s in todo if s not in start and all(end.get(u, 10 ** 9) <= t for u in users(s))]
        can.sort(key=lambda s: -done[s])
        while can and sum(start[s] <= t < end[s] for s in start) < 2:
            s = can.pop(0)
            assert all(done[s] != done[x] for x in can)
            start[s], end[s] = t, t + int(S[s][3])
        t = min([e for e in end.values() if e > t], default=t)
    last = only(s for s in start if start[s] == max(start.values()))
    return dict(begin=begin, end=max(end.values()), last=last)


def q_p31(d):
    l0, l1, l2, wrote, peak = [], [], Fraction(0), Fraction(0), Fraction(0)
    for x in ints(d["flushes"]):
        l0.append(Fraction(x))
        wrote += x
        peak = max(peak, sum(l0) + sum(l1) + l2)
        if len(l0) == 4:
            out = sum(l0) - min(l0) / 2
            wrote += out
            peak = max(peak, sum(l0) + sum(l1) + l2 + out)
            l0, l1 = [], l1 + [out]
        if len(l1) == 3:
            out = sum(l1) * 3 / 4 + l2
            wrote += out
            peak = max(peak, sum(l0) + sum(l1) + l2 + out)
            l1, l2 = [], out
    r = [wrote, l2, peak]
    assert all(x.denominator == 1 for x in r), r
    return [int(x) for x in r]


def q_p32(d):
    L = {}
    for line in d["logs"].splitlines():
        s, t = line.split(": ")
        L[s] = ints(t)
    key = lambda s: (L[s][-1], len(L[s]))
    votes = lambda c, up: sum(key(c) >= key(v) for v in up)
    a = [c for c in L if votes(c, L) >= 4]
    b = votes("S2", [s for s in L if s not in ("S3", "S4", "S7")])
    lead = L["S7"] + [8, 8]
    gone = 0
    for s in ("S2", "S3", "S5", "S6"):
        i = next((i for i, t in enumerate(L[s]) if i < len(lead) and lead[i] != t), len(L[s]))
        gone += len(L[s]) - i
        assert len(L[s]) <= len(lead)
    return dict(a=a, b=b, deleted=gone, commit=len(lead))


def q_p33(d):
    S = {r[0]: (names(r[1]), int(r[2]), int(r[3])) for r in rows(d["stages"])[1:]}
    use = lambda done, s: (sum(S[x][1] for x in done if any(x in S[y][0] for y in S if y not in done))
                           + S[s][1] + S[s][2])

    @lru_cache(None)
    def low(done):
        return min([max(use(done, s), low(done | {s})) for s in S if s not in done and set(S[s][0]) <= done],
                   default=0)
    peak = low(frozenset())
    all_orders = []

    def go(w, top):
        if len(w) == len(S):
            all_orders.append((top, w))
        for s in S:
            if s not in w and all(x in w for x in S[s][0]):
                go(w + s, max(top, use(w, s)))
    go("", 0)
    good = sorted(w for p, w in all_orders if p == min(all_orders)[0])
    same(peak, min(all_orders)[0])
    return dict(peak=peak, first=good[0], count=len(good))


def q_p34(d):
    broken = set(ints(d["broken"]))
    price = lambda c: 4 if c % 6 == 0 else 9 if c % 4 == 0 else 15

    @lru_cache(None)
    def worst(lo, hi):
        return min([price(c) + max(worst(lo, c), worst(c, hi)) for c in range(lo + 1, hi) if c not in broken],
                   default=0)

    @lru_cache(None)
    def mid(lo, hi):
        t = [c for c in range(lo + 1, hi) if c not in broken]
        if not t:
            return 0
        c = min(t, key=lambda c: (abs(2 * c - lo - hi), c))
        return price(c) + max(mid(lo, c), mid(c, hi))
    first = [c for c in range(1, 24) if c not in broken
             and price(c) + max(worst(0, c), worst(c, 24)) == worst(0, 24)]
    # Second method: which intervals can be settled within m minutes.
    m = next(m for m in range(999) if settled(0, 24, m, broken, price))
    return dict(best=same(worst(0, 24), m), first=first, middle=mid(0, 24))


@lru_cache(None)
def _settled(lo, hi, m, broken, prices):
    t = [c for c in range(lo + 1, hi) if c not in broken]
    return not t or any(prices[c] <= m and _settled(lo, c, m - prices[c], broken, prices)
                        and _settled(c, hi, m - prices[c], broken, prices) for c in t)


def settled(lo, hi, m, broken, price):
    return _settled(lo, hi, m, frozenset(broken), tuple(price(c) for c in range(hi + 1)))


def q_p35(d):
    up = [int(x.split()[1]) for x in d["start"].split(",")]
    down = [int(x.split()[1]) for x in d["stop"].split(",")]
    up[3] *= 2
    started, stopped, t = [], [], 0  # moments of availability / of being gone
    first = None
    while True:
        ready = sum(x <= t for x in started)
        exist = 9 - sum(x <= t for x in stopped) + len(started)
        while exist < 11 and len(started) < 9:
            started.append(t + up[len(started)])
            exist += 1
            if len(started) == 9:
                first = t
        while len(stopped) < 9 and 9 - len(stopped) + ready > 8:
            stopped.append(t + down[len(stopped)])
        later = [x for x in started + stopped if x > t]
        if not later:
            break
        t = min(later)
    return [first, max(started), max(stopped)]


def q_p36(d):
    hist = defaultdict(list)  # key -> stack of assignments
    lists = {}
    base = {}
    layer = None
    for line in d["layers"].splitlines():
        if line.startswith("["):
            layer = line
            continue
        if line.startswith("unset "):
            hist[line[6:]].pop()
            continue
        key, op, val = re.fullmatch(r"([\w.]+) (\+=|-=|=) (.*)", line).groups()
        if "[" in val:
            items = names(val[val.index("[") + 1:-1])
            if op == "+=":
                for x in items:
                    if x not in lists[key]:
                        lists[key].append(x)
            elif op == "-=" or "minus" in val:
                lists[key] = [x for x in lists[key] if x not in items]
            else:
                lists[key] = items
        elif val.startswith("{"):
            for pair in val[1:-1].split(","):
                k, v = pair.split(":")
                hist[key + "." + k.strip()].append(v.strip())
            for k in list(hist):
                if k.startswith("db.pool."):
                    hist[k] = [base[k]]
        else:
            if re.search(r"(?<![\w.])" + re.escape(key) + r"(?![\w.])", val):
                val = val.replace(key, "(" + hist[key][-1] + ")")
            hist[key].append(val)
            if layer == "[defaults]":
                base[key] = val

    def value(k):
        text = hist[k][-1]
        return eval(re.sub(r"[a-z]+(\.[a-z]+)+", lambda m: "(%s)" % value(m[0]), text))
    out = dict(max=value("db.pool.max"), timeout=value("http.timeout"),
               nodes=lists["cache.nodes"], features=lists["features"])
    assert out["max"] == int(out["max"]) and out["timeout"] == int(out["timeout"])
    return {k: int(v) if isinstance(v, float) else v for k, v in out.items()}


def field(text, size):
    out = set()
    for part in text.split(","):
        a, _, step = part.partition("/")
        lo, hi = (0, size - 1) if a == "*" else ints(a.replace("-", " ")) if "-" in a else (int(a), int(a))
        out |= set(range(lo, hi + 1, int(step or 1)))
    return out


def q_p37(d):
    use = [0] * 1440
    for expr, run, _ in rows(d["crontab"]):
        m, h = expr.split()[:2]
        for t in (60 * x + y for x in field(h, 24) for y in field(m, 60)):
            for k in range(int(run)):
                use[(t + k) % 1440] += 1
    top = max(use)
    return dict(max=top, first="%02d:%02d" % divmod(use.index(top), 60), minutes=sum(x >= 5 for x in use))


def fair(limits, total):
    rate, todo = {}, sorted(limits, key=limits.get)
    left = Fraction(total)
    while todo:
        f = todo.pop(0)
        rate[f] = min(Fraction(limits[f]), left / (len(todo) + 1))
        left -= rate[f]
    return rate


def q_p38(d):
    F = {r[0]: [int(x) for x in r[1:]] for r in rows(d["files"])[1:]}
    left, t, end = {f: Fraction(v[1]) for f, v in F.items()}, Fraction(0), {}
    marks = sorted({v[0] for v in F.values()} | {12, 18})
    while left:
        live = {f: F[f][2] for f in left if F[f][0] <= t and not (f == "f2" and 12 <= t < 18)}
        r = fair(live, 120)
        step = min([left[f] / r[f] for f in live] + [m - t for m in marks if m > t])
        t += step
        for f in live:
            left[f] -= r[f] * step
            if left[f] == 0:
                del left[f]
                end[f] = t
    assert len(set(end.values())) == len(end)
    return dict(order=sorted(end, key=end.get), end=int(max(end.values())))


def q_p39(d):
    ranges = []
    for line in d["pauses"].splitlines():
        r, _, p, _ = line.split()
        a, b = (clock(x) * 60 for x in r.split("-"))
        ranges.append((a, b, int(p)))
    H = 3600
    rows_left, t, n = 231000000, 9 * H, 0
    while rows_left > 0:
        size, dur = (80000, 7) if t >= 14 * H else (50000, 4)
        if t < 20 * H + 900 and t + dur > 20 * H:
            t = 20 * H + 900
        t += dur
        n += 1
        rows_left -= size
        end = t
        c = t % (24 * H)
        pause = only(p for a, b, p in ranges if (a <= c < b if a < b else c >= a or c < b))
        t += 90 if n % 100 == 0 else pause
    assert end < 24 * H
    return dict(batches=n, end="%02d:%02d:%02d" % (end // H, end % H // 60, end % 60))


def q_p40(d):
    S = [tuple(map(int, x.split("/"))) for x in d["slots"].split()]

    def burn(i, n):
        w = S[max(0, i - n + 1):i + 1]
        return Fraction(sum(e for _, e in w), sum(r for r, _ in w)) * 200
    page, ticket, was_p, was_t = [], [], False, False
    for i in range(len(S)):
        t = 600 + 5 * (i + 1)
        p = burn(i, 12) >= 6 and burn(i, 2) >= 6
        k = burn(i, 24) >= 5 and burn(i, 6) >= 3 and not p
        if p and not was_p and (not page or t - page[-1] >= 30):
            page.append(t)
        if k and not was_t:
            ticket.append(t)
        was_p, was_t = p, k
    show = lambda v: ["%02d:%02d" % divmod(t, 60) for t in v]
    return dict(page=show(page), tickets=len(ticket), left=80000 - sum(e for _, e in S))


# Second solutions (r_*), written separately from the first ones and in another style.

def r_p03(d):
    # Event driven: a heap of moments instead of hour steps.
    T = {int(r[0][1:]): (r[1], int(r[2]), [int(x[1:]) for x in names(r[3])], int(r[4])) for r in rows(d["tasks"])[1:]}
    end, bo, moments, staff = {}, [], [0, 11, 15], {"Ana": 0, "Bo": 0, "Cy": 0, "Di": 0}
    while moments:
        now = heapq.heappop(moments)
        for p, team in (("Ana", "backend"), ("Bo", "backend"), ("Cy", "frontend"), ("Di", "QA")):
            if staff[p] > now:
                continue
            todo = sorted((-T[t][3], t) for t in T if t not in end and T[t][0] == team
                          and all(q in end and end[q] <= now for q in T[t][2]))
            if p == "Ana" and now < 15:
                todo = [x for x in todo if now + T[x[1]][1] <= 11]
            if todo:
                t = todo[0][1]
                end[t] = staff[p] = now + T[t][1] + (1 if p == "Bo" else 0)
                heapq.heappush(moments, end[t])
                if p == "Bo":
                    bo.append("T%d" % t)
    return dict(end=max(end.values()), bo=bo)


def r_p04(d):
    # Day by day: every open task whose needs are met works on each working day.
    T = {r[0]: (r[2], names(r[3])) for r in rows(d["plan"])[1:]}

    def prod(x=None):
        left = {t: 1 if v[0] == "window" else int(v[0]) + (2 if t == x else 0) for t, v in T.items()}
        done, day = set(), 0
        while "N" not in done:
            wd = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][day % 7]
            if wd not in ("Sat", "Sun") and not (wd == "Thu" and day // 7 == 1):
                go = [t for t in T if t not in done and set(T[t][1]) <= done
                      and (T[t][0] != "window" or wd in ("Tue", "Thu"))]
                for t in go:
                    left[t] -= 1
                done |= {t for t in go if left[t] == 0}
            day += 1
        return day
    return sorted(t for t in T if T[t][0] != "window" and prod(t) == prod())


def r_p06(d):
    # Backwards by recursion instead of forward sets.
    lib = {r[0][4:]: (names(r[1].replace("deps", "")), names(r[2].replace("exports", "")))
           for r in rows(d["targets"]) if r[0].startswith("lib")}
    bins = {r[0][4:]: names(r[1].replace("deps", "")) for r in rows(d["targets"]) if r[0].startswith("bin")}
    shows = lambda x: x in ("proto_order", "search") or any(shows(y) for y in lib[x][1])
    redo = lambda x: x in ("proto_order", "cart", "search") or any(shows(y) for y in lib[x][0])
    touched = lambda x: redo(x) or any(touched(y) for y in lib[x][0])
    return dict(lib=sorted(filter(redo, lib)), bins=sum(b == "fetch" or any(map(touched, v)) for b, v in bins.items()))


def r_p10(d):
    free = {r[0]: [int(r[1]), int(r[2])] for r in rows(d["nodes"])[1:]}
    zone = {r[0]: r[3] for r in rows(d["nodes"])[1:]}
    ssd = {r[0] for r in rows(d["nodes"])[1:] if r[4] == "ssd"}
    pods = {int(r[0][1:]): (r[1], int(r[2]), int(r[3]), r[4] == "ssd") for r in rows(d["pods"])[1:]}
    in_zone, dbs, where, wait = Counter(), set(), {}, []

    def put(p):
        app, c, m, s = pods[p]
        pick = None
        for n in sorted(free):
            if free[n][0] < c or free[n][1] < m or s and n not in ssd or app == "db" and n in dbs:
                continue
            if in_zone[zone[n], app] >= 2:
                continue
            if pick is None or free[n] > free[pick]:
                pick = n
        if pick is None:
            wait.append(p)
            return
        free[pick][0] -= c
        free[pick][1] -= m
        in_zone[zone[pick], app] += 1
        where[p] = pick
        if app == "db":
            dbs.add(pick)
    for p in pods:
        put(p)
    old = sorted(p for p in where if where[p] == "n1")
    del free["n1"]
    for p in old:
        in_zone["a", pods[p][0]] -= 1
        del where[p]
    for p in old:
        put(p)
    free["n6"], zone["n6"] = [8, 20], "c"
    ssd.add("n6")
    again, wait[:] = wait[:], []
    for p in again:
        put(p)
    f = lambda n: ["p%d" % p for p in sorted(where) if where[p] == n]
    return dict(n4=f("n4"), n6=f("n6"), pending=["p%d" % p for p in sorted(wait)])


def r_p11(d):
    size = {x.split()[0]: int(x.split()[1]) for x in d["sizes"].split(",")}
    held = {}  # object -> [store time, last use]
    hits = ev = 0
    for line in d["log"].splitlines():
        t, op, x = line.split()
        t = int(t)
        if op == "GET" and x in held and t < held[x][0] + 60:
            held[x][1] = t
            hits += 1
            continue
        held.pop(x, 0)
        if op == "GET":
            while size[x] + sum(size[y] for y in held) > 100:
                # expired ones first by store time, then the others by last use
                y = min(held, key=lambda y: (0, held[y][0]) if held[y][0] + 60 <= t else (1, held[y][1]))
                del held[y]
                ev += 1
            held[x] = [t, t]
    return dict(hits=hits, evictions=ev, cache=sorted(held, key=lambda y: held[y][1]))


def r_p13(d):
    # Millisecond steps.
    due = defaultdict(list)
    for r, t, c in (x.split() for x in d["requests"].splitlines()):
        due[int(t)].append((int(r[1:]), int(c), 0))
    bucket, mark, lost, good = 6, False, [], []
    for ms in range(20001):
        if ms and ms % 500 == 0 and bucket < 6:
            bucket += 1
        for r, c, fails in sorted(due.pop(ms, [])):
            if bucket >= c:
                bucket -= c
                mark = bucket == 0
                good.append((r, ms))
            elif fails == 3:
                lost.append(r)
            else:
                due[ms + [400, 800, 1600][fails] + (300 if mark else 0)].append((r, c, fails + 1))
    assert not due
    return dict(given_up=["r%d" % r for r in sorted(lost)], last="r%d" % good[-1][0], at=good[-1][1])


def r_p14(d):
    a, b, c, e = ints(d["down"])
    down = {*range(a, b), *range(c, e)}
    breaker = dict(state="closed", fails=0, until=None, span=8)
    sent = 0

    def call(t):  # returns (ok, end time)
        nonlocal sent
        if breaker["state"] == "open":
            if t < breaker["until"]:
                return False, t
            breaker["state"] = "probe"
        sent += 1
        if t not in down:
            breaker.update(state="closed", fails=0, span=8)
            return True, t + 1
        t += 3
        breaker["fails"] += 1
        if breaker["state"] == "probe":
            breaker["span"] = min(2 * breaker["span"], 20)
            breaker.update(state="open", until=t + breaker["span"])
        elif breaker["fails"] == 3:
            breaker.update(state="open", until=t + breaker["span"])
        return False, t
    bad, t = [], 0
    for k in range(12):
        t = max(t, 5 * k)
        ok, t = call(t)
        for pause in (2, 4):
            if not ok:
                ok, t = call(t + pause)
        if not ok:
            bad.append(k + 1)
    return dict(failed=bad, sent=sent, end=t)


def r_p15(d):
    # One list of requests per object, in order; a request is granted when nothing before it conflicts.
    prog = {int(x[1]): re.findall(r"([SX])\((\w)\)", x) for x in d["programs"].splitlines()}
    line, pos, gone, aborted, committed = defaultdict(list), dict.fromkeys(prog, 0), set(), [], []

    def blockers(t, o):
        out = set()
        for u, m, ok in line[o]:
            if u == t:
                return out
            if "X" in (m, mine):
                out.add(u)

    def granted(o):  # recompute the grants from the front; nothing overtakes
        nonlocal mine
        for i, (u, m, ok) in enumerate(line[o]):
            if not ok:
                if any("X" in (m, m2) for _, m2, _ in line[o][:i]):
                    break
                line[o][i] = (u, m, True)
    mine = None

    def waits():
        nonlocal mine
        g = {}
        for o in line:
            for u, m, ok in line[o]:
                if not ok:
                    mine = m
                    g[u] = blockers(u, o)
        return g

    def leave(t):
        gone.add(t)
        for o in sorted(line):
            if any(x[0] == t for x in line[o]):
                line[o] = [x for x in line[o] if x[0] != t]
                granted(o)
    for _ in range(60):
        for t in prog:
            if t in gone or t in waits():
                continue
            if pos[t] == len(prog[t]):
                committed.append("T%d" % t)
                leave(t)
                continue
            m, o = prog[t][pos[t]]
            pos[t] += 1
            line[o].append((t, m, not any("X" in (m, m2) for _, m2, _ in line[o])))
            while True:
                g = waits()
                on = [u for u in g if u in closure(g[u], g)]
                if not on:
                    break
                locks = Counter(u for o in line for u, _, ok in line[o] if ok)
                v = sorted(on, key=lambda u: (locks[u], -u))[0]
                aborted.append("T%d" % v)
                leave(v)
    return dict(aborted=aborted, committed=committed)


def r_p17(d):
    s = {r[0]: int(r[3]) for r in rows(d["flags"])[1:]}
    roll = {r[0]: int(r[2]) for r in rows(d["flags"])[1:]}
    A, B, C = [], 0, []
    for u in range(1, 101):
        own = {f: (37 * u + s[f]) % 100 < roll[f] for f in s}
        staff = u % 10 == 0
        nav = own["new_nav"] and not 21 <= u <= 40
        fast = own["fast_search"] and nav and not staff
        pay = own["pay_v2"] and not own["legacy_pay"]
        wallet = (own["wallet"] or staff) and pay
        old = own["old_forms"] and not nav
        check = own["checkout_v3"] and pay and not old
        if check:
            A.append(u)
            if not wallet and not nav:
                C.append(u)
        B += own["one_click"] and check and wallet and not fast
    return [len(A), B, C[0]]


def r_p20(d):
    # Closed counts per page instead of a walk.
    test = dict(core=lambda i: not i % 3, web=lambda i: i >= 513, ios=lambda i: 1, docs=lambda i: 0,
                infra=lambda i: not i % 4 or not i % 10, legacy=lambda i: 0, data=lambda i: i > 499 or i < 302 and i % 2)
    calls = byte = 0
    for p, n, _ in rows(d["projects"])[1:]:
        n = int(n)
        per = Counter((i - 1) // 100 for i in range(1, n + 1) if test[p](i))
        att = len([i for i in range(40, n + 1, 40) if test[p](i)])
        lists, batches = n // 100 + 1, sum(math.ceil(v / 25) for v in per.values())
        calls += lists + batches + att
        byte += 900 * lists + 340 * n + 250 * batches + 1600 * sum(per.values()) + 700 * att
    return dict(calls=calls, bytes=byte, minute=math.ceil(calls / 60) - 1)


def r_p21(d):
    cut = {x.split()[0]: ints(x.split(" broken ")[1]) for x in d["links"].splitlines()}
    works = lambda l, t: not (cut[l][0] <= t <= cut[l][1] or cut[l][2] <= t <= cut[l][3])
    last, writing, begin, buffer, arrive, refused = dict.fromkeys("123", 0), True, None, [], {}, 0
    for t in range(61):
        if t % 3 == 0:
            for m in last:
                if works("P-M" + m, t):
                    last[m] = t
        if begin is None and sum(t - v >= 7 for v in last.values()) >= 2:
            begin = t
        if sum(t - v <= 8 for v in last.values()) < 2:
            writing = False
        if begin is not None and t >= begin + 4:
            continue
        if writing:
            buffer.append(t)
            arrive[t] = 999
        else:
            refused += 1
        if works("P-Q", t):
            for w in buffer:
                arrive[w] = t + 2
            buffer = []
    return dict(promoted=begin + 4, refused=refused, lost=sum(v > begin for v in arrive.values()))


def r_p22(d):
    G = {x.split(": ")[0]: names(x.split(": ")[1]) for x in d["groups"].splitlines()}
    flat = lambda g: frozenset(y for x in G[g] for y in (flat(x) if x in G else [x]))
    R = [x.split() for x in d["rules"].splitlines()]
    users = sorted(flat("all"))
    assert len(users) == 9

    def verdict(u, folder):
        parts = [p for p in folder.split("/") if p]
        for k in range(len(parts), -1, -1):
            here = [(w, e) for f, w, e in R if f == "/" + "/".join(parts[:k])]
            for w, e in here:
                if w == u:
                    return e == "allow"
            deny = [flat(w) for w, e in here if w in G and e == "deny" and u in flat(w)]
            allow = [flat(w) for w, e in here if w in G and e == "allow" and u in flat(w)]
            deny_left = [x for x in deny if not [a for a in allow if a < x]]
            if deny or allow:
                return not deny_left
        return False
    F = [x.strip() for x in d["tree"].split(";")]
    return dict(pairs=sum(verdict(u, f) for u in users for f in F),
                plans=[u for u in users if verdict(u, "/shared/plans")],
                db=[u for u in users if verdict(u, "/ops/runbooks/db")])


def r_p23(d):
    L = ints(d["load"])
    pods = [0] * 4  # the minute from which each pod is ready
    last_order, w, stat = -99, {}, []
    for m, x in enumerate(L):
        ready = sum(p <= m for p in pods)
        stat.append((ready, max(0, x - 50 * ready)))
        n = 3
        while n < 20 and 100 * x > 70 * 50 * n:
            n += 1
        w[m] = n
        if n > len(pods):
            k = min(5, n - len(pods))
            pods += [m + 3] * k
            last_order = m
        elif m > 1 and last_order < m - 4 and all(w[i] < len(pods) for i in (m, m - 1, m - 2)):
            pods = pods[:max(max(w[m], w[m - 1], w[m - 2]), len(pods) - 4)]
    return dict(peak=max(s[0] for s in stat), overloaded=sum(s[1] > 0 for s in stat),
                dropped=sum(s[1] for s in stat), pod_minutes=sum(s[0] for s in stat))


def r_p25(d):
    # Intervals in quarter hours since Monday 00:00 UTC, typed as the shifts read in UTC.
    q = lambda k, h, m=0: 96 * k + 4 * h + m // 15
    pr = [(q(k, 3, 30), q(k, 12, 30)) for k in range(5)]
    to = [(q(k, 7), q(k, 15, 30)) for k in (0, 1, 3)]
    al = [(q(k, 12), q(k, 20)) for k in range(5)]
    no = [(q(k, 2), q(k, 3, 15)) for k in range(5)] + [
        (q(0, 6), q(0, 9, 30)), (q(1, 7, 45), q(1, 8, 30)), (q(1, 13), q(1, 15)), (q(2, 0), q(3, 0)),
        (q(3, 5), q(3, 7, 15)), (q(3, 11, 30), q(3, 12)), (q(4, 10), q(5, 0))]
    inside = lambda x, v: any(a <= x < b for a, b in v)
    good = [s for s in range(480 - 13) if all(
        not inside(x, no) and inside(x, pr) + inside(x, to) + inside(x, al) > 1
        and (x >= s + 4 or inside(x, pr)) for x in range(s, s + 14))]
    show = lambda s: "%s %02d:%02d" % ("Mon Tue Wed Thu Fri".split()[s // 96], s % 96 // 4, s % 4 * 15)
    return dict(earliest=show(good[0]), latest=show(good[-1]), count=len(good))


def r_p26(d):
    P = {r[0]: (r[1], r[2]) for r in rows(d["packages"])[1:]}
    own = dict(x.split() for x in d["changes"].split("; "))
    level = {p: own.get(p, "none") for p in P}
    order = "none fix feature breaking".split()
    for _ in P:  # repeat until stable
        for p in P:
            for x in names(P[p][1]):
                l = level[x.rstrip("*")]
                if not x.endswith("*"):
                    l = "fix" if l in ("feature", "breaking") else "none"
                level[p] = max(level[p], l, key=order.index)
    out = {}
    for p in ("forms", "charts", "admin", "docs"):
        a, b, c = map(int, P[p][0].split("."))
        l = level[p]
        if a == 0:
            l = {"breaking": "feature", "feature": "fix"}.get(l, l)
        out[p] = {"none": f"{a}.{b}.{c}", "fix": f"{a}.{b}.{c + 1}", "feature": f"{a}.{b + 1}.0", "breaking": f"{a + 1}.0.0"}[l]
    return out


def r_p27(d):
    # Second by second.
    J = {}
    for name, sys_, t, need in rows(d["jobs"])[1:]:
        m, s = t.split(":")
        J[name] = [sys_, 60 * int(m) + int(s) + {"windows": 90}.get(sys_, 45), names(need)]
    wait, run, ok, seen, bill, t, tries = [], {}, set(), set(), 0, 0, 0
    while True:
        for j in [j for j in J if run.get(j) == t]:
            del run[j]
            if j == "e2e[firefox]" and tries == 1:
                wait.append(j)
            else:
                ok.add(j)
        for j in J:
            if j not in seen and set(J[j][2]) <= ok:
                seen.add(j)
                wait.append(j)
        while wait and len(run) < 5:
            j = wait.pop(0)
            tries += j == "e2e[firefox]"
            run[j] = t + J[j][1]
            bill += math.ceil(J[j][1] / 60) * {"linux": 8, "windows": 16, "mac": 80}[J[j][0]]
        if "publish" in ok:
            return dict(cost=bill, end=f"{t // 60}:{t % 60:02d}")
        t += 1


def r_p29(d):
    # Events in a heap: (second, kind, number) with kind 0 finish, 1 visible again, 2 arrival, 3 worker look.
    M = {int(r[0]): (int(r[1]), int(r[2])) for r in rows(d["messages"])[1:]}
    ev = [(a, 2, m, 0) for m, (a, _) in M.items()] + [(0, 3, 1, 0), (0, 3, 2, 0)]
    heapq.heapify(ev)
    line, dead, free, sent = [], set(), {1, 2}, []
    while ev:
        t, kind, x, y = heapq.heappop(ev)
        if kind == 0:  # x worker, y message
            sent.append((t, y))
            dead.add(y)
            free.add(-x)
            heapq.heappush(ev, (t + 2, 3, x, 0))
        elif kind in (1, 2):
            if x not in dead:
                line.append(x)
        else:
            free.discard(-x)
            free.add(x)
        line = [m for m in line if m not in dead]
        if ev and ev[0][0] == t:
            continue
        for w in (1, 2):
            if w in free and line:
                m = line.pop(0)
                free.remove(w)
                heapq.heappush(ev, (t + M[m][1], 0, w, m))
                heapq.heappush(ev, (t + 30, 1, m, 0))
    n = Counter(m for _, m in sent)
    return dict(mails=len(sent), twice=sorted(m for m in n if n[m] > 1), last=max(sent)[0])


def r_p30(d):
    # In steps of 10 ms.
    S = {r[0]: (names(r[1]), int(r[2]), int(r[3]), 0 if r[4] == "none" else int(r[4])) for r in rows(d["steps"])[1:]}
    ok, state, fails, abort, t = {}, {}, Counter(), None, 0
    while abort is None or any(k == "run" for k, _ in state.values()):
        for s, (k, e) in list(state.items()):
            if k == "run" and e == t:
                if fails[s] == S[s][2]:
                    ok[s] = t
                    del state[s]
                else:
                    fails[s] += 1
                    if fails[s] == 4:
                        abort = t
                        del state[s]
                    else:
                        state[s] = ("pause", t + {1: 100, 2: 200, 3: 400}[fails[s]])
        if abort is None:
            for s in S:
                if s not in ok and (state.get(s) == ("pause", t) or s not in state and all(p in ok for p in S[s][0])):
                    state[s] = ("run", t + S[s][1])
        if abort is not None and not any(k == "run" for k, _ in state.values()):
            break
        t += 10
    begin, undone, active, last = t, set(), {}, None
    chain = lambda s: {x for p in S[s][0] for x in {p} | chain(p)}
    while True:
        for s in [s for s in active if active[s] == t]:
            del active[s]
            undone.add(s)
        left = [s for s in ok if S[s][3] and s not in undone and s not in active]
        if not left and not active:
            return dict(begin=begin, end=t, last=last)
        for s in sorted(left, key=ok.get, reverse=True):
            if len(active) < 2 and all(u in undone or not S[u][3] for u in ok if s in chain(u)):
                active[s], last = t + S[s][3], s
        t += 10


def r_p31(d):
    # Scaled by 8 to stay in whole numbers.
    disk = {0: [], 1: [], 2: []}
    wrote = top = 0
    total = lambda: sum(map(sum, disk.values()))
    for x in ints(d["flushes"]):
        disk[0].append(8 * x)
        wrote += 8 * x
        top = max(top, total())
        if len(disk[0]) == 4:
            y = sum(disk[0]) - min(disk[0]) // 2
            wrote, top = wrote + y, max(top, total() + y)
            disk[0] = []
            disk[1].append(y)
            if len(disk[1]) == 3:
                assert sum(disk[1]) % 4 == 0
                z = sum(disk[2]) + sum(disk[1]) - sum(disk[1]) // 4
                wrote, top = wrote + z, max(top, total() + z)
                disk[1], disk[2] = [], [z]
    assert all(v % 8 == 0 for v in (wrote, disk[2][0], top))
    return [wrote // 8, disk[2][0] // 8, top // 8]


def r_p35(d):
    # Second by second.
    boot = [40, 65, 30, 110, 40, 90, 35, 50, 45]
    halt = [10, 30, 10, 20, 60, 10, 30, 10, 25]
    same([int(x.split()[1]) for x in d["start"].split(", ")], boot[:3] + [55] + boot[4:])
    same([int(x.split()[1]) for x in d["stop"].split(", ")], halt)
    old, dying, new, t, n9, full = 9, [], [], 0, None, None
    while True:
        if t in dying:
            gone = t
        dying = [x for x in dying if x > t]
        while old + len(dying) + len(new) < 11 and len(new) < 9:
            new.append(t + boot[len(new)])
            n9 = t if len(new) == 9 else n9
        up = sum(x <= t for x in new)
        while old and old + up >= 9:
            dying.append(t + halt[9 - old])
            old -= 1
        if full is None and up == 9:
            full = t
        if full is not None and not old and not dying:
            return [n9, full, gone]
        t += 1


def r_p36(d):
    # The statements typed again as Python, formulas as functions of the final configuration.
    low, high = lambda c: 2, lambda c: c["min"] * 5
    c = dict(min=low, max=high, ttl=lambda c: 300, retries=lambda c: 3)
    timeout = [lambda c: c["ttl"] / 10]
    nodes, feat = ["c1", "c2"], ["search", "export"]
    c["min"] = lambda c: 4
    nodes.append("c3")
    timeout.append(lambda c: 45)
    feat.remove("export")
    timeout.pop()
    c["ttl"] = lambda c: c["retries"] * 40
    before = c["max"]
    c["max"] = lambda c: before(c) + 6
    feat += ["beta", "export"]
    c["min"], c["max"] = low, high
    nodes.remove("c1")
    c["retries"] = lambda c: 5
    feat.remove("search")
    c["min"] = lambda c: 7
    nodes.append("c4")
    feat.append("trace")
    lazy = type("Lazy", (dict,), {"__getitem__": lambda s, k: dict.__getitem__(s, k)(s)})(c)
    return dict(max=lazy["max"], timeout=int(timeout[-1](lazy)), nodes=nodes, features=feat)


def r_p37(d):
    # Sweep over starts and ends of three days.
    on = {"metrics": [(h, m) for h in range(24) for m in (0, 25, 50)],
          "feeds": [(h, m) for h in range(12) for m in (5, 25, 45)],
          "dump": [(h, 30) for h in range(0, 24, 3)],
          "reindex": [(h, 12) for h in (1, 4, 5, 16)],
          "thumbs": [(h, 0) for h in range(2, 7)],
          "mail": [(h, 48) for h in range(0, 24, 2)],
          "cleanup": [(h, m) for h in (3, 4, 5, 20, 21, 22) for m in (0, 40)],
          "backup": [(3, 17)], "rotate": [(23, 55)]}
    step = Counter()
    for _, run, name in rows(d["crontab"]):
        for day in (0, 1, 2):
            for h, m in on[name]:
                step[1440 * day + 60 * h + m] += 1
                step[1440 * day + 60 * h + m + int(run)] -= 1
    n, day = 0, []
    for t in range(2880):
        n += step[t]
        if t >= 1440:
            day.append(n)
    t = day.index(max(day))
    return dict(max=max(day), first=f"{t // 60:02d}:{t % 60:02d}", minutes=len([x for x in day if x > 4]))


def r_p38(d):
    # Water level by bisection in floating point.
    F = [[r[0], *map(float, r[1:])] for r in rows(d["files"])[1:]]
    left, t, end = {f[0]: f[2] for f in F}, 0.0, []
    while left:
        run = {n: lim for n, s, _, lim in F if n in left and s <= t + 1e-9 and not (n == "f2" and 12 - 1e-9 <= t < 18 - 1e-9)}
        lo, hi = 0.0, 1000.0
        for _ in range(100):
            mid = (lo + hi) / 2
            lo, hi = (mid, hi) if sum(min(mid, v) for v in run.values()) < 120 else (lo, mid)
        rate = {n: min(lo, v) for n, v in run.items()}
        nxt = min([left[n] / rate[n] for n in run] + [m - t for m in (2, 4, 7, 10, 12, 14, 18, 20) if m > t + 1e-9])
        t += nxt
        for n in run:
            left[n] -= rate[n] * nxt
            if left[n] < 1e-6:
                del left[n]
                end.append((t, n))
    assert abs(end[-1][0] - round(end[-1][0])) > 1e-3
    return dict(order=[n for _, n in end], end=int(end[-1][0]))


def r_p39(d):
    sec = lambda h, m=0: 3600 * h + 60 * m
    assert "13:30-18:00 pause 11 s" in d["pauses"]
    now, done, n = sec(9), 0, 0
    while True:
        big = now >= sec(14)
        take = 7 if big else 4
        if sec(20) - take < now < sec(20, 15):
            now = sec(20, 15)
            continue
        now += take
        done += 80000 if big else 50000
        n += 1
        if done >= 231 * 10 ** 6:
            h, r = divmod(now, 3600)
            return dict(batches=n, end=f"{h:02d}:{r // 60:02d}:{r % 60:02d}")
        if n % 100:
            now += 6 if now < sec(12) else 2 if now < sec(13, 30) else 11 if now < sec(18) else 1 if now < sec(22) else 0
        else:
            now += 90


def r_p40(d):
    req, err = [], []
    for x in d["slots"].split():
        a, b = x.split("/")
        req.append(int(a))
        err.append(int(b))
    # burn >= k  <=>  200 * errors >= k * requests
    hot = lambda i, n, k: 200 * sum(err[:i + 1][-n:]) >= k * sum(req[:i + 1][-n:])
    page = [hot(i, 12, 6) and hot(i, 2, 6) for i in range(30)]
    tick = [hot(i, 24, 5) and hot(i, 6, 3) and not page[i] for i in range(30)]
    sent, last = [], -99
    for i in range(30):
        if page[i] and not (i and page[i - 1]) and i - last >= 6:
            sent.append(i)
            last = i
    stamp = lambda i: "%d:%02d" % (10 + (i + 1) // 12, (i + 1) % 12 * 5)
    return dict(page=[stamp(i) for i in sent],
                tickets=sum(tick[i] and not (i and tick[i - 1]) for i in range(30)), left=16000000 // 200 - sum(err))


def main():
    with open("planning.json", encoding="ascii") as f:
        cases = json.load(f)
    errors = []
    if [c["id"] for c in cases] != list(DATA):
        errors.append("ids differ")
    if len({c["prompt"] for c in cases}) != len(cases):
        errors.append("repeated prompt")
    for case in cases:
        data, at = DATA[case["id"]], 0
        for key, piece in data.items():
            at = case["prompt"].find(piece, at)
            if at < 0:
                errors.append(f"{case['id']}: data {key} is not in the prompt")
                break
            at += len(piece)
        for way in "qr":  # r_* is a second, separate solution where the first one has no check of its own
            solve = globals().get(way + "_" + case["id"].split("-")[1])
            if solve is None:
                continue
            try:
                got = json.loads(json.dumps(solve(data)))
            except Exception as e:
                errors.append(f"{case['id']} {way}: {type(e).__name__} {e}")
                continue
            if json.dumps(got, sort_keys=True) != json.dumps(case["expect"], sort_keys=True):
                errors.append(f"{case['id']} {way}: computed {got!r}, file has {case['expect']!r}")
    if errors:
        print("\n".join(errors))
        sys.exit(1)
    print(f"OK {len(cases)} planning answers recomputed")


if __name__ == "__main__":
    main()
