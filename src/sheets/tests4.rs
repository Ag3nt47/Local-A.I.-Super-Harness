//! More prompts from many hands, for the other kinds of problem.

use super::tests::{answers, defers};

const SHIP_1: &str = r#"Delivery charges (weight is in kg)
1. Start with the area charge: Metro $4.00, Suburb $6.50, Rural $11.00. This covers up to 3 kg.
2. For every kg above 3 kg add $0.70 in Metro and Suburb, or $1.80 in Rural. Round part of a kg up to a full kg.
3. If the order is rush, multiply the charge from steps 1 and 2 by 1.5.
4. If the order total is $100 or more, the delivery is free. This does not apply to rush orders or to Rural.
5. Add up all the charges.
6. Give the total with 2 decimals and no dollar sign. Give only that.

order,area,weight,total,rush
W01,Rural,3.0,25,no
W02,Metro,3.1,28,yes
W03,Suburb,3.1,99.99,no
W04,Rural,3.0,271,yes
W05,Metro,3.0,184,no
W06,Rural,3.1,99.99,no
W07,Suburb,3.1,191,no
W08,Suburb,3.6,21,no
W09,Metro,3.1,87,no
W10,Rural,9.9,100,no
W11,Rural,11.0,181,no"#;

const SHIP_2: &str = r#"I need to know what it's going to cost me to send these boxes. Zone One is $5.50, zone Two is $8.00 and zone Three is $14.00, and that's for anything up to 2 kg. Over that it's another $1.10 a kilo for One and Two and $2.60 a kilo for Three, and they always round up to the next whole kilo. Next_day costs double. If the value is $180 or more they send it for free, but only to One and Two and only if it's not next_day. Can I have the total to two decimal places, no dollar sign, and nothing else please.

box,zone,weight_kg,value,next_day
Q01,One,8.0,180,no
Q02,One,2.1,68,no
Q03,Two,5.4,156,no
Q04,Two,8.5,180,no
Q05,Three,7.7,179.99,no
Q06,One,2.1,359,yes
Q07,One,0.6,179.99,no
Q08,One,2.1,179.99,no
Q09,One,2.8,104,no
Q10,Two,2.1,134,no"#;

const SHIP_3: &str = r#"It was resolved that the cost of sending out the items in the table be reported. It was noted that the carrier charges $3.00 for Town, $4.50 for Valley and $8.00 for Moor, and that this pays for up to 2 kilograms. It was noted also that every kilogram above that, a part of a kilogram counting as a whole one, costs a further $0.50 for Town and Valley and $1.50 for Moor, and that for priority items the whole charge is multiplied by 1.5. It was reported that the carrier makes no charge for items with a value of $90 or more, except priority items and items for Moor, which are always charged. The clerk is to be given the total cost, to two decimal places, without a dollar sign and with no covering words.

item,district,kilograms,value,priority
M01,Valley,8.0,135,no
M02,Valley,4.0,68,no
M03,Moor,7.4,90,no
M04,Moor,3.0,48,no
M05,Valley,8.0,71,no
M06,Moor,2.1,89.99,no
M07,Town,1.6,207,no
M08,Valley,2.1,89.99,no
M09,Valley,2.1,36,no
M10,Town,5.0,88,yes
M11,Valley,4.1,90,yes"#;

const SHIP_4: &str = r#"Fwd: haulage quote

Send me the total haulage cost, 2 decimals, no currency sign, no extra text. Rates by band: Near $20.00, Mid $30.00, Far $50.00, each including 10 kg. Over 10 kg add $1.10 per kg for Near and Mid, $2.50 per kg for Far, part kg rounded up. Timed loads are 20% extra on the lot. Loads with an invoice of $800 or more are free, unless timed or Far.

load,band,weight_kg,invoice,timed
L01,Far,11.0,800,no
L02,Far,4.8,13,no
L03,Far,8.8,215,no
L04,Mid,3.3,799.99,yes
L05,Near,15.5,799.99,no
L06,Near,11.0,1634,no
L07,Far,12.0,799.99,no
L08,Mid,13.0,799.99,no
L09,Mid,10.0,800,yes
L10,Mid,10.0,800,yes
L11,Mid,10.1,686,no
L12,Mid,12.0,70,no"#;

#[test]
fn ship_answers_prompts_from_many_hands() {
    answers(SHIP_1, "115.45");
    answers(SHIP_2, "89.60");
    answers(SHIP_3, "74.75");
    answers(SHIP_4, "438.70");
}

#[test]
fn ship_defers_when_the_meaning_changes() {
    defers(
        SHIP_1,
        &[(
            "Round part of a kg up to a full kg.",
            "Round part of a kg down to a full kg.",
        )],
    );
    defers(
        SHIP_1,
        &[(
            "This does not apply to rush orders or to Rural.",
            "This does not apply to rush orders in Rural.",
        )],
    );
    defers(
        SHIP_2,
        &[("Next_day costs double.", "Next_day never costs double.")],
    );
    defers(
        SHIP_2,
        &[("they send it for free", "they send it for half")],
    );
    defers(
        SHIP_3,
        &[(
            "except priority items and items for Moor, which are always charged",
            "including priority items and items for Moor",
        )],
    );
    defers(
        SHIP_3,
        &[(
            "The clerk is to be given",
            "Two of the items go together in one box. The clerk is to be given",
        )],
    );
    defers(
        SHIP_4,
        &[(
            "Timed loads are 20% extra on the lot.",
            "Timed loads are 20% extra on the band rate only.",
        )],
    );
    defers(
        SHIP_1,
        &[(
            "Delivery charges (weight is ",
            "The big ones are done by somebody else. Delivery charges (weight is ",
        )],
    );
    defers(
        SHIP_2,
        &[(
            "ay costs double. If the value is $1",
            "ay costs double. On Fridays it is all cheaper. If the value is $1",
        )],
    );
    defers(SHIP_3, &[("", "\nOur friends get in for nothing.")]);
}

const LATE_1: &str = r#"Late rent charges
1. Count the days from the due date to the paid date. Paid on or before the due date means no charge.
2. If paid says not yet, use 2026-11-30 as the paid date.
3. The first 6 days late cost $3.00 a day. Every day after that costs $1.50.
4. A charge is never more than 10% of the rent.
5. Add up all the charges.
6. Give the total with 2 decimals and no dollar sign. Give only that.

tenant,rent,due,paid
N01,120,2026-10-23,not yet
N02,96,2026-10-23,2026-11-19
N03,410,2026-10-15,2026-10-12
N04,85,2026-10-06,2026-10-06
N05,360,2026-11-28,2026-11-30
N06,120,2026-11-17,2026-11-30
N07,120,2026-11-12,2026-11-11
N08,60,2026-11-11,2026-11-07
N09,300,2026-11-02,2026-11-08
N10,60,2026-10-20,2026-11-30"#;

const LATE_2: &str = r#"I'm trying to work out what we can charge for all the late payments. It's $5.00 a day for the first 10 days after the due date and $2.00 a day after that, but it can never go over 20% of the price of the job. If they paid on time or early there's nothing to charge. Some are still open, so for those pretend they were settled on 2027-02-28. Can I have the total to two decimal places, no dollar sign, and nothing else please.

job,price,due,settled
J01,85,2027-02-16,open
J02,210,2027-01-22,2027-02-19
J03,120,2027-01-31,2027-02-07
J04,250,2026-11-27,2026-11-27
J05,180,2027-01-19,2027-01-19
J06,210,2027-01-14,2027-02-12
J07,410,2026-12-01,2026-12-01
J08,60,2027-02-12,2027-02-28
J09,120,2026-11-21,2027-01-01
J10,410,2027-02-14,2027-02-28
J11,96,2026-11-27,open"#;

const LATE_3: &str = r#"It was resolved that the charges for late rent be totalled. It was noted that no charge is made where the rent was paid on or before the due date, and that otherwise the charge is $1.00 a day for the first 14 days after the due date and $0.50 a day from the 15th day onwards. It was agreed that no charge exceed 25% of the rent. It was further agreed that rents which are still unpaid be treated as though they had been paid on 2026-10-31. The clerk is to be given the total of the charges, to two decimal places, without a dollar sign and with no covering words.

allotment,rent,due,paid
A01,300,2026-08-23,unpaid
A02,85,2026-10-28,2026-10-31
A03,520,2026-08-12,2026-08-25
A04,180,2026-08-30,unpaid
A05,410,2026-09-06,unpaid
A06,300,2026-10-18,2026-10-31
A07,60,2026-08-22,2026-10-04
A08,96,2026-08-25,2026-08-25
A09,150,2026-09-16,unpaid
A10,250,2026-07-27,2026-09-10"#;

const LATE_4: &str = r#"A library charges a fine when a book comes back late, and we want to know how much all the fines come to. First work out how many days late each book was by counting from the due date to the returned date. If it came back on time or early, there is no fine. For the first 10 days the fine is $0.20 a day. After that it is $0.10 for each extra day. A fine can't be more than 30% of the price of the book. Some books were lost, so they were never returned: for those, use 2027-06-30 as the returned date. Remember that April and June have 30 days and May has 31. Add up all the fines. Write just the total with 2 decimal places and no dollar sign.

book,price,due,returned
B01,96,2027-06-20,lost
B02,210,2027-06-08,2027-06-30
B03,520,2027-04-20,2027-05-04
B04,250,2027-04-28,2027-05-18
B05,96,2027-05-24,2027-06-30
B06,120,2027-06-08,lost
B07,180,2027-06-19,2027-06-19
B08,360,2027-04-21,2027-05-26
B09,120,2027-05-18,2027-06-30
B10,410,2027-04-24,2027-05-21"#;

#[test]
fn late_answers_prompts_from_many_hands() {
    answers(LATE_1, "63.60");
    answers(LATE_2, "238.20");
    answers(LATE_3, "217.00");
    answers(LATE_4, "32.00");
}

#[test]
fn late_defers_when_the_meaning_changes() {
    defers(LATE_1, &[("means no charge", "means one charge")]);
    defers(LATE_1, &[("never more than 10%", "never less than 10%")]);
    defers(
        LATE_2,
        &[(
            "nothing else please.",
            "nothing else please. We let the small jobs off.",
        )],
    );
    defers(
        LATE_2,
        &[(
            "first 10 days after the due date",
            "first 10 working days after the due date",
        )],
    );
    defers(
        LATE_3,
        &[("from the 15th day onwards", "from the 20th day onwards")],
    );
    defers(
        LATE_3,
        &[(
            "where the rent was paid on or before",
            "where the rent was not paid on or before",
        )],
    );
    defers(
        LATE_4,
        &[(
            "For the first 10 days the fine",
            "There are three days of grace. For the first 10 days the fine",
        )],
    );
    defers(
        LATE_1,
        &[(
            "Late rent charges\n1. Count t",
            "Weekends are not counted here. Late rent charges\n1. Count t",
        )],
    );
    defers(
        LATE_2,
        &[(
            "thing to charge. Some are still ope",
            "thing to charge. A week of grace was agreed later. Some are still ope",
        )],
    );
    defers(LATE_3, &[("", "\nShe has already paid half.")]);
}

const PRORATE_1: &str = r#"Hostel bills for June
1. June has 30 days.
2. The price for a full month is $450 for a Single, $690 for a Double and $1080 for a Suite.
3. For each line, count the days from from_day to to_day. Count both of those days.
4. Multiply the monthly price by the days and divide by 30.
5. If a guest has more than one line, add the lines together.
6. If a guest's bill is less than $60, change it to $60.
7. Give the bills as a JSON object, guest: amount. Give only the JSON.

guest,room,from_day,to_day
Carys,Double,1,30
Hugo,Double,1,19
Hugo,Suite,20,30
Rhea,Single,26,30
Una,Double,7,10
Viktor,Suite,6,11
Nell,Single,27,30
Nico,Single,27,30"#;

const PRORATE_2: &str = r#"It was resolved that berth charges for August be billed. It was noted that the charge for a full month is $186 for an Inner berth, $124 for an Outer berth and $310 for a Jetty berth. It was agreed that each member be charged for the days on which they held the berth, counting both the first day and the last day, at the monthly charge divided by 31, that being the number of days in August. It was agreed also that a member who held more than one berth in the month be sent one bill for the sum, and that no bill be for less than $35. The bills are to be supplied as a JSON object, with the member as the key and the amount in dollars as the value, and with no covering words.

member,berth,first,last
Priya,Inner,1,31
Vera,Inner,1,11
Vera,Outer,12,31
Hana,Inner,30,31
Rhea,Outer,3,8
Bodhi,Inner,26,31
Katya,Outer,10,19
Ada,Inner,26,31"#;

const PRORATE_3: &str = r#"Some children started or left the after-school club in the middle of April, so they only pay for part of the month. April has 30 days. A whole month costs $150 in Tadpoles, $210 in Frogs and $90 in Newts. To find what one line of the table costs, count the days from start to end, including the start day and the end day, multiply by the price for the month and divide by 30. If a child is on two lines, add the two costs together. The smallest amount anyone pays is $25, so if you get less than that, write 25. Write your answer as a JSON object with the children's names as keys and the amounts as values, and don't write anything else.

child,group,start,end
Bram,Tadpoles,1,30
Otis,Frogs,1,17
Otis,Tadpoles,18,30
Rhea,Tadpoles,29,30
Lior,Frogs,15,22
Pim,Newts,1,30
Emre,Newts,1,9
Emre,Tadpoles,10,30
Zofia,Newts,13,20"#;

const PRORATE_4: &str = r#"TASK: December bill per client
INPUT: table below
MONTHLY FEE: Bronze $124, Silver $217, Gold $403
DAYS IN MONTH: 31
DAYS CHARGED: end_day - start_day + 1
ROW CHARGE: monthly fee * days charged / 31
CLIENT BILL: sum of the client's row charges
MINIMUM BILL: $50
OUTPUT: JSON object, client -> bill as a number; no other text

client,tier,start_day,end_day
Orla,Silver,1,31
Greta,Silver,1,13
Greta,Gold,14,31
Otis,Bronze,29,31
Pim,Bronze,7,16
Una,Gold,7,12
Ivo,Silver,9,15
Priya,Bronze,1,31"#;

#[test]
fn prorate_answers_prompts_from_many_hands() {
    answers(
        PRORATE_1,
        r#"{"Carys": 690, "Hugo": 833, "Rhea": 75, "Una": 92, "Viktor": 216, "Nell": 60, "Nico": 60}"#,
    );
    answers(
        PRORATE_2,
        r#"{"Priya": 186, "Vera": 146, "Hana": 35, "Rhea": 35, "Bodhi": 36, "Katya": 40, "Ada": 36}"#,
    );
    answers(
        PRORATE_3,
        r#"{"Bram": 150, "Otis": 184, "Rhea": 25, "Lior": 56, "Pim": 90, "Emre": 132, "Zofia": 25}"#,
    );
    answers(
        PRORATE_4,
        r#"{"Orla": 217, "Greta": 325, "Otis": 50, "Pim": 50, "Una": 78, "Ivo": 50, "Priya": 124}"#,
    );
}

#[test]
fn prorate_defers_when_the_meaning_changes() {
    defers(
        PRORATE_1,
        &[("Count both of those days.", "Count neither of those days.")],
    );
    defers(PRORATE_1, &[("June has 30 days.", "June has 31 days.")]);
    defers(
        PRORATE_1,
        &[(
            "less than $60, change it to $60",
            "more than $60, change it to $60",
        )],
    );
    defers(
        PRORATE_2,
        &[(
            "be sent one bill for the sum",
            "be sent one bill for the larger",
        )],
    );
    defers(
        PRORATE_3,
        &[(
            "including the start day and the end day",
            "including the start day but not the end day",
        )],
    );
    defers(
        PRORATE_3,
        &[(
            "If a child is on two lines",
            "Brothers and sisters pay for one only. If a child is on two lines",
        )],
    );
    defers(
        PRORATE_4,
        &[("end_day - start_day + 1", "end_day - start_day")],
    );
    defers(
        PRORATE_1,
        &[(
            "Hostel bills for June\n1. Jun",
            "The first week is free. Hostel bills for June\n1. Jun",
        )],
    );
    defers(
        PRORATE_2,
        &[(
            "r a Jetty berth. It was agreed that",
            "r a Jetty berth. Dogs under a year cost less. It was agreed that",
        )],
    );
    defers(PRORATE_3, &[("", "\nRound it up in our favour.")]);
}

const STOCK_1: &str = r#"The paint store records every movement. A RECEIPT or a RETURN increases the stock of a colour, an ISSUE or a WASTE entry decreases it, and RECLASS a->b n transfers n tins from colour a to colour b. The expected stock is the opening stock after all movements. Compare it with the physical count. For each colour where the two differ, report the physical count minus the expected stock. Answer with a JSON object that contains only the colours that differ. Do not add any other text.

Opening stock: amber=55, cobalt=61, ivory=77, jade=178, ruby=124

Movements:
RECEIPT cobalt 24
ISSUE jade 17
RETURN ruby 27
WASTE ivory 3
RECLASS cobalt->ruby 7
RECEIPT ruby 6
RECEIPT amber 22
ISSUE amber 19
WASTE amber 30
RETURN ivory 15
RECEIPT amber 9
WASTE jade 1
RETURN ruby 22
RECLASS ruby->ivory 6
RECEIPT ruby 30
WASTE ivory 26

Physical count: amber=34, cobalt=75, ivory=69, jade=160, ruby=210"#;

const STOCK_2: &str = r#"Fwd: stock variances

Send me a JSON object, sku to variance, only skus with a variance, no extra text. Variance is counted minus book. Book is opening plus the log. RCV and RMA are plus, PICK and WOFF are minus, RECODE a->b n is n off a and onto b.

Opening: sku1=168, sku2=110, sku3=93, sku4=131, sku5=158, sku6=61
RCV sku4 10
PICK sku3 33
RECODE sku6->sku2 9
WOFF sku4 21
RCV sku4 36
WOFF sku6 2
WOFF sku4 9
RMA sku2 8
RECODE sku1->sku3 4
PICK sku5 26
RMA sku1 40
RMA sku5 3
RECODE sku2->sku6 8
RECODE sku4->sku1 12
RCV sku6 2
PICK sku4 34
PICK sku3 33
Counted: sku1=216, sku2=119, sku3=34, sku4=101, sku5=137, sku6=60"#;

const STOCK_3: &str = r#"start: mug=92, plate=192, bowl=42, jug=92, tray=83

ADD tray 2
SOLD plate 39
BROKE bowl 11
MIXUP tray->jug 9
BROKE mug 4
FOUND plate 3
BROKE mug 22
BROKE mug 15
FOUND bowl 22
BROKE mug 21
FOUND bowl 10
SOLD mug 11
SOLD tray 35
BROKE bowl 40
MIXUP bowl->mug 10

counted: mug=29, plate=156, bowl=13, jug=98, tray=39

ok so that's the cafe's crockery. ADD = new stuff came in, SOLD = sold, BROKE = smashed so it's gone, FOUND = turned up again so back in. MIXUP a->b n = n of a were really b, so take them off a and put them on b. which ones don't match what we counted? json object pls, item -> counted minus expected, only the ones that are off, nothing else"#;

const STOCK_4: &str = r#"TASK: list stock discrepancies
OPENING: panel=186, cable=173, clip=148, fuse=170
COUNT: panel=175, cable=152, clip=212, fuse=109
RECV: add
SHIP: subtract
RTN: add
LOSS: subtract
XFER x>y n: subtract n from x, add n to y
DISCREPANCY: count - expected
OUTPUT: JSON object, item -> discrepancy, only items with a discrepancy; no other text

LOG
RECV fuse 33
XFER panel>clip 6
RTN panel 14
LOSS clip 4
SHIP fuse 33
XFER fuse>cable 6
RTN clip 36
SHIP panel 14
SHIP cable 26
SHIP fuse 7
LOSS fuse 12
RTN clip 26
SHIP fuse 10
SHIP fuse 26"#;

#[test]
fn stock_answers_prompts_from_many_hands() {
    answers(STOCK_1, r#"{"amber": -3, "cobalt": -3}"#);
    answers(STOCK_2, r#"{"sku3": 3, "sku5": 2}"#);
    answers(STOCK_3, r#"{"jug": -3, "tray": -2}"#);
    answers(STOCK_4, r#"{"panel": -5, "cable": -1}"#);
}

#[test]
fn stock_defers_when_the_meaning_changes() {
    defers(
        STOCK_1,
        &[(
            "the physical count minus the expected stock",
            "the expected stock divided by the physical count",
        )],
    );
    defers(
        STOCK_1,
        &[(
            "an ISSUE or a WASTE entry decreases it",
            "an ISSUE or a WASTE entry never decreases it",
        )],
    );
    defers(
        STOCK_1,
        &[(
            "Do not add any other text.",
            "Do not add any other text. The last two entries were made by mistake.",
        )],
    );
    defers(
        STOCK_2,
        &[("only skus with a variance", "only skus without a variance")],
    );
    defers(STOCK_2, &[("PICK and WOFF are minus", "PICK is minus")]);
    defers(
        STOCK_3,
        &[(
            "so take them off a and put them on b",
            "so take them off b and put them on a",
        )],
    );
    defers(
        STOCK_3,
        &[(
            "which ones don't match",
            "the jugs came in pairs. which ones don't match",
        )],
    );
    defers(
        STOCK_1,
        &[(
            "The paint store records ever",
            "The last move never happened. The paint store records ever",
        )],
    );
    defers(
        STOCK_2,
        &[(
            "nted minus book. Book is opening pl",
            "nted minus book. A box of ten counts as one. Book is opening pl",
        )],
    );
    defers(STOCK_3, &[("", "\nWe dropped two of them later.")]);
}

const DEDUPE_1: &str = r#"Two records belong to the same patient if their email addresses are equal, ignoring case, or if their phone numbers contain the same digits. An empty phone never matches. The patient column is not used for matching. The relation is transitive: records that are connected through other records belong to the same patient. For each patient, determine the smallest id. Answer with a JSON array of these ids in ascending order. Do not add any other text.

id | patient | email | phone
1 | Kofi Ferrow | kofi.ferrow@inbox.example |
2 | Ines Abara | ines.abara@inbox.example | 07327.340496
3 | Hana Holm | hana.holm@inbox.example | (07715) 907772
4 | Kofi Ferrow | kofi_ferrow@inbox.example |
5 | D. Tanaka | DOV.TANAKA@Inbox.EXAMPLE | 07923 630492
6 | Rafa Reyes | rafa.reyes@inbox.example | 07699.664288
7 | Pim Dunmore | pdunmore@inbox.example | (07782) 368842
8 | Dov Tanaka | dov.tanaka@inbox.example | 07302.455081
9 | Lars B. | lars@brandt.example | (07876) 367243
10 | Pim Dunmore | pim.dunmore@inbox.example | 07941-306773
11 | Hana H. | holm@home.example | 07062-380867
12 | H. Holm | HANA.HOLM@Inbox.EXAMPLE | (07062) 380867
13 | Oona Ilves | oona.ilves@inbox.example | 07032-667017
14 | Dov T. | tanaka@home.example | 07923-630492
15 | Lars Brandt | lars.brandt@inbox.example | (07876) 367243
16 | Rafa R. | rafa@reyes.example | 07699 664288
17 | Ines Abara | iabara@inbox.example | 07565-100888"#;

const DEDUPE_2: &str = r#"Fwd: duplicate accounts

Send me a JSON array of ids, ascending, one per real customer, no extra text. Take the lowest id for each customer. Same customer means same email, any case, or same mobile, digits only. Blank mobiles never match. Links chain across rows. The account column is not evidence of anything.

id | account | email | mobile
1 | Y. Marsh | YARA.MARSH@Inbox.EXAMPLE | (07383) 875653
2 | Farid Quist | farid.quist@inbox.example | 07742-515547
3 | Jude L. | jude@lindt.example | 07902885580
4 | Alba Brandt | abrandt@inbox.example | 07481.290632
5 | Gus Holm | gus.holm@inbox.example | 07245 259110
6 | Kira Okoye | kira_okoye@inbox.example |
7 | Kira Okoye | kira.okoye@inbox.example |
8 | G. Tanaka | GRETA.TANAKA@Inbox.EXAMPLE | (07726) 326740
9 | Bodhi D. | bodhi@dunmore.example | 07303896824
10 | Bodhi Dunmore | bodhi.dunmore@inbox.example | 07303 896824
11 | Alba Brandt | alba.brandt@inbox.example | (07078) 762577
12 | Greta T. | tanaka@home.example | 07726.326740
13 | Yara Marsh | yara.marsh@inbox.example | 07374 216045
14 | Priya Achebe | priya.achebe@inbox.example |
15 | Gus Holm | gholm@inbox.example | 07964513267
16 | Greta Tanaka | greta.tanaka@inbox.example | 07962245829
17 | Yara M. | marsh@home.example | 07383875653
18 | Priya Achebe | priya_achebe@inbox.example |
19 | Jude Lindt | jude.lindt@inbox.example | (07902) 885580"#;

const DEDUPE_3: &str = r#"TASK: deduplicate contacts
INPUT: table below
MATCH 1: same email, case-insensitive
MATCH 2: same phone, digits only
EMPTY PHONE: matches nothing
FULL_NAME: not used
MATCHES ARE TRANSITIVE: yes
KEEP: lowest record_id per person
OUTPUT: JSON array of record_id, ascending; no other text

record_id,full_name,email,phone
201,Mirek Dunmore,mirek.dunmore@inbox.example,07557 490923
202,Gwen B.,gwen@brandt.example,07371 558135
203,Tariq Reyes,tariq.reyes@inbox.example,07948443549
204,Tariq R.,reyes@home.example,(07542) 652941
205,Ines Abara,ines_abara@inbox.example,
206,Yusuf Ilves,yilves@inbox.example,07247.413886
207,Kofi Lindt,kofi.lindt@inbox.example,07796 911831
208,Zofia Voss,zofia.voss@inbox.example,07927-738645
209,Ugo Quist,ugo.quist@inbox.example,(07829) 824797
210,U. Quist,UGO.QUIST@Inbox.EXAMPLE,(07053) 181577
211,Zofia Voss,zvoss@inbox.example,07852.895785
212,Ines Abara,ines.abara@inbox.example,
213,Yusuf Ilves,yusuf.ilves@inbox.example,07831.195634
214,Gwen Brandt,gwen.brandt@inbox.example,07371.558135
215,Ugo Q.,quist@home.example,07053181577
216,Kofi L.,kofi@lindt.example,(07796) 911831
217,T. Reyes,TARIQ.REYES@Inbox.EXAMPLE,07542 652941"#;

const DEDUPE_4: &str = r#"Dear team,

We are about to post the newsletter and I do not want anybody to get it twice, so I need to know which entries in the list below are really the same supporter. Two entries are for the same supporter if they give the same email address, and it makes no difference whether it is written in capitals or small letters. They are also for the same supporter if they give the same telephone number, and here only the digits matter and not the way they are spaced or punctuated. Some entries have no telephone number, and that must not be taken as something they have in common. Please do not go by the supporter's name, as people write it differently every time. If one entry matches a second and that one matches a third, all of them are the same supporter.

For each supporter please take the entry with the lowest number, and send me those numbers as a JSON array, from the lowest to the highest, with no other text.

number | supporter | email | telephone
1 | Tove Okoye | tove.okoye@inbox.example | 07146 462437
2 | Elke L. | elke@lindt.example | 07204500927
3 | Uli Ferrow | uli.ferrow@inbox.example | 07448-544759
4 | Bram Voss | bram.voss@inbox.example | 07774264590
5 | Sami Reyes | sami.reyes@inbox.example |
6 | Greta Abara | gabara@inbox.example | 07138.519207
7 | Greta Abara | greta.abara@inbox.example | 07037 866117
8 | H. Ilves | HUGO.ILVES@Inbox.EXAMPLE | 07525 152224
9 | Dmitri Tanaka | dmitri.tanaka@inbox.example | (07768) 819774
10 | Uli F. | uli@ferrow.example | 07448544759
11 | Tove O. | okoye@home.example | 07000.992975
12 | Sami Reyes | sami_reyes@inbox.example |
13 | Elke Lindt | elke.lindt@inbox.example | (07204) 500927
14 | T. Okoye | TOVE.OKOYE@Inbox.EXAMPLE | (07000) 992975
15 | Dmitri Tanaka | dtanaka@inbox.example | 07450355682
16 | Hugo Ilves | hugo.ilves@inbox.example | 07049796770
17 | Hugo I. | ilves@home.example | (07525) 152224"#;

#[test]
fn dedupe_answers_prompts_from_many_hands() {
    answers(DEDUPE_1, "[1, 2, 3, 4, 5, 6, 7, 9, 10, 13, 17]");
    answers(DEDUPE_2, "[1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 14, 15, 18]");
    answers(
        DEDUPE_3,
        "[201, 202, 203, 205, 206, 207, 208, 209, 211, 212, 213]",
    );
    answers(DEDUPE_4, "[1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 15]");
}

#[test]
fn dedupe_defers_when_the_meaning_changes() {
    defers(
        DEDUPE_1,
        &[(
            "An empty phone never matches.",
            "An empty phone always matches.",
        )],
    );
    defers(
        DEDUPE_1,
        &[(
            "The relation is transitive",
            "The relation is not transitive",
        )],
    );
    defers(
        DEDUPE_2,
        &[("Links chain across rows.", "Links stop after one step.")],
    );
    defers(
        DEDUPE_2,
        &[(
            "Blank mobiles never match.",
            "Blank mobiles never match. People who moved away are gone.",
        )],
    );
    defers(
        DEDUPE_3,
        &[("same email, case-insensitive", "same email, case-sensitive")],
    );
    defers(DEDUPE_3, &[("FULL_NAME: not used", "FULL_NAME: used")]);
    defers(
        DEDUPE_1,
        &[(
            "Two records belong to the sa",
            "Twins share an address. Two records belong to the sa",
        )],
    );
    defers(
        DEDUPE_2,
        &[(
            "le, digits only. Blank mobiles neve",
            "le, digits only. The names have to match too. Blank mobiles neve",
        )],
    );
    defers(DEDUPE_3, &[("", "\nKeep the last one instead.")]);
}

/// A few small words behind a rule can change it.
#[test]
fn tails_behind_a_rule_defer() {
    let rules = [
        (
            SHIP_1,
            "If the order total is $100 or more, the delivery is free",
        ),
        (LATE_1, "A charge is never more than 10% of the rent"),
        (
            PRORATE_1,
            "Multiply the monthly price by the days and divide by 30",
        ),
        (STOCK_1, "Compare it with the physical count"),
        (DEDUPE_1, "An empty phone never matches"),
    ];
    let tails = [
        " for some",
        " as a rule",
        ", all but one",
        " or the one before it",
        " for left-handed people",
        " and add a stamp",
        " against my advice",
    ];
    for (base, rule) in rules {
        for tail in tails {
            defers(base, &[(rule, &format!("{rule}{tail}"))]);
        }
    }
}
