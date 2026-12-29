//! Prompts from many hands, each with edits that change its meaning.

use super::tests::{answers, defers};

const JOIN_1: &str = r#"I'd like to know what each gym owes its trainers. So, a session costs the hourly rate for that class times the hours, and it goes on the bill of the gym where the trainer works. Sessions that were done count, sessions that were moved count as well, but dropped sessions don't. I want every gym on the list, and if there's nothing to pay just put 0. Can I have that as a JSON object with the gym names and the amounts, and nothing else please.

Trainers
id,name,gym
T1,Nadia,Central
T2,Yara,Northside
T3,Cato,Southside
T4,Ugo,Northside
T5,Una,Northside
T6,Dov,Northside

Classes
code,class,rate
YO,Yoga,30
SP,Spin,24
BX,Boxing,36

Sessions
ref,trainer,class,hours,state
S01,T6,YO,1,done
S02,T5,SP,4,done
S03,T5,SP,2,dropped
S04,T1,BX,1,dropped
S05,T1,SP,3,dropped
S06,T3,BX,1,done
S07,T3,SP,4,dropped
S08,T2,YO,1,dropped
S09,T6,SP,4,moved
S10,T1,YO,1,dropped
S11,T6,SP,2,done
S12,T5,BX,4,moved
S13,T6,BX,3,moved
S14,T2,YO,2,moved"#;

const JOIN_2: &str = r#"Fwd: driver pay by hub

Send me a JSON object, hub to total pay, whole numbers, no extra text. Total pay for a hub is the pay for all runs by drivers based there. A run pays trips times the route's pay. Approved and pending runs both go in. Rejected runs stay out. Hubs with zero pay go in as 0.

Drivers
id | name | hub
D1 | Cleo | Bristol
D2 | Zofia | Luton
D3 | Hamid | Luton
D4 | Vera | Dover
D5 | Teo | Leeds

Routes
code | route | pay
N1 | North | 70
S1 | South | 55
W1 | West | 90

Runs
ref | driver | route | trips | state
X01 | D1 | S1 | 1 | pending
X02 | D2 | W1 | 2 | rejected
X03 | D5 | N1 | 3 | approved
X04 | D4 | N1 | 4 | rejected
X05 | D1 | W1 | 1 | rejected
X06 | D1 | W1 | 1 | pending
X07 | D1 | N1 | 3 | pending
X08 | D1 | N1 | 3 | rejected
X09 | D1 | S1 | 3 | approved
X10 | D3 | S1 | 1 | approved
X11 | D5 | S1 | 1 | approved
X12 | D5 | S1 | 5 | pending
X13 | D4 | N1 | 4 | rejected
X14 | D4 | W1 | 4 | rejected"#;

const JOIN_3: &str = r#"Crews
id,crew,region
C1,Mirek,Coast
C2,Alba,Forest
C3,Emre,Hills
C4,Una,Coast
C5,Dmitri,Hills
C6,Freya,Plain
C7,Farid,Hills

Jobs
code,job,rate
FN,Fencing,30
DR,Drainage,45
PT,Paint,25

Tickets
ref,crew,job,hours,state
T01,C4,FN,4,billed
T02,C6,FN,5,closed
T03,C2,FN,2,dropped
T04,C7,DR,4,closed
T05,C4,DR,2,billed
T06,C4,DR,3,closed
T07,C3,PT,2,billed
T08,C2,FN,3,dropped
T09,C6,DR,1,billed
T10,C7,PT,3,billed
T11,C7,FN,1,billed
T12,C3,FN,5,dropped
T13,C1,FN,4,dropped
T14,C3,DR,4,dropped

hey, so those three lists are crews, job types and last month's tickets. can you tell me what each region earned? a ticket earns hours x the rate for that job, and it counts for whichever region the crew is in. dropped tickets earned us nothing so pls leave them out, closed + billed are both good. if a region has nothing i still want to see it with a 0. just paste back a json object (region: total), don't write anything else"#;

const JOIN_4: &str = r#"TASK: sales by county
INPUT: Schools, Kits, Orders (below)
ORDER VALUE: qty * price of the kit
COUNTY OF AN ORDER: county of the school that placed it
INCLUDED: status shipped, status invoiced
EXCLUDED: status cancelled
COUNTIES WITHOUT SALES: include, value 0
OUTPUT: JSON object, county -> integer total; no other text

Schools
id | school | county
S1 | Nell | Essex
S2 | Mirek | Kent
S3 | Kira | Essex
S4 | Emre | Surrey
S5 | Zane | Kent

Kits
code | kit | price
RB | Robot | 55
CH | Chemistry | 32
OP | Optics | 18

Orders
ref | school | kit | qty | status
O01 | S1 | RB | 4 | invoiced
O02 | S1 | CH | 3 | shipped
O03 | S2 | CH | 5 | cancelled
O04 | S3 | RB | 1 | cancelled
O05 | S1 | RB | 1 | shipped
O06 | S4 | OP | 4 | cancelled
O07 | S2 | CH | 3 | invoiced
O08 | S3 | CH | 3 | shipped
O09 | S4 | OP | 5 | cancelled
O10 | S3 | CH | 3 | shipped
O11 | S3 | CH | 5 | invoiced
O12 | S3 | RB | 2 | shipped
O13 | S1 | RB | 1 | invoiced
O14 | S1 | RB | 3 | cancelled
O15 | S5 | OP | 3 | invoiced"#;

#[test]
fn join_answers_prompts_from_many_hands() {
    answers(
        JOIN_1,
        r#"{"Central": 0, "Northside": 582, "Southside": 36}"#,
    );
    answers(
        JOIN_2,
        r#"{"Bristol": 520, "Luton": 55, "Dover": 0, "Leeds": 540}"#,
    );
    answers(
        JOIN_3,
        r#"{"Coast": 345, "Forest": 0, "Hills": 335, "Plain": 195}"#,
    );
    answers(JOIN_4, r#"{"Essex": 888, "Kent": 150, "Surrey": 0}"#);
}

#[test]
fn join_defers_when_the_meaning_changes() {
    defers(
        JOIN_1,
        &[(
            "sessions that were moved count as well",
            "sessions that were moved count as half",
        )],
    );
    defers(
        JOIN_1,
        &[(
            "Can I have that",
            "Knock ten off each of them. Can I have that",
        )],
    );
    defers(
        JOIN_2,
        &[("Rejected runs stay out.", "Rejected runs do not stay out.")],
    );
    defers(
        JOIN_2,
        &[(
            "Hubs with zero pay go in as 0.",
            "Hubs with zero pay go in as 1.",
        )],
    );
    defers(
        JOIN_3,
        &[(
            "don't write anything else",
            "don't write anything else. we settled the last two by hand",
        )],
    );
    defers(
        JOIN_4,
        &[(
            "ORDER VALUE: qty * price of the kit",
            "ORDER VALUE: qty + price of the kit",
        )],
    );
    defers(
        JOIN_1,
        &[(
            "I'd like to know what each g",
            "Half of these belong to last week. I'd like to know what each g",
        )],
    );
    defers(
        JOIN_2,
        &[(
            "runs both go in. Rejected runs stay",
            "runs both go in. The first person has moved since. Rejected runs stay",
        )],
    );
    defers(JOIN_3, &[("", "\nOne of them paid twice.")]);
}

const RANK_1: &str = r#"Therapy dogs for the ward
1. Keep only the dogs that are vaccinated.
2. Remove any dog with a temperament score below 70.
3. Remove any dog with more than 3 incidents.
4. Sort the rest by visits, highest first.
5. If two dogs have the same visits, put the higher temperament first. If that is the same too, put the one with fewer incidents first, and after that go by name, A to Z.
6. Give the first 4 names as a JSON array. Give only the JSON.

name | vaccinated | temperament | visits | incidents
Wim | yes | 87 | 14 | 6
Uli | yes | 74 | 12 | 1
Lars | yes | 68 | 12 | 2
Suki | yes | 95 | 13 | 2
Roan | yes | 80 | 14 | 3
Vera | yes | 88 | 14 | 5
Ingrid | yes | 62 | 13 | 6
Ugo | no | 86 | 12 | 6
Ada | no | 67 | 14 | 1
Jonas | yes | 58 | 12 | 5
Finn | yes | 76 | 13 | 1
Kira | yes | 83 | 12 | 6
Zane | yes | 84 | 15 | 0"#;

const RANK_2: &str = r#"It was resolved to appoint three governors from the candidates in the table. It was agreed that candidates be resident, that they have an interview mark of no less than 65 and that they have no more than 2 absences. It was further agreed that the candidates who meet these conditions be placed in order of the meetings they have attended, the most coming first; that where two have attended the same number, the higher interview mark come first; that where those are equal also, the fewer absences come first; and that any candidates still level be placed in alphabetical order. The clerk is to be given the names of the first three as a JSON array, in order, with no covering words.

name | resident | interview | meetings | absences
Dmitri | yes | 72 | 20 | 1
Yara | yes | 64 | 21 | 0
Freya | yes | 60 | 22 | 0
Zane | yes | 76 | 20 | 0
Anwen | yes | 59 | 21 | 1
Bram | no | 83 | 20 | 0
Jonas | yes | 72 | 21 | 1
Sami | yes | 58 | 21 | 3
Jago | yes | 72 | 21 | 1
Carys | yes | 61 | 23 | 3
Mina | yes | 77 | 20 | 3
Ingrid | yes | 90 | 20 | 1
Alba | yes | 71 | 23 | 4"#;

const RANK_3: &str = r#"Fwd: supplier panel

Send me the top six suppliers, in order, as a JSON array of names, no extra text. To make the panel a supplier has to be certified, have uptime of 88 or higher and have had fewer than 5 incidents. Order is by sites, biggest number first. Equal on sites, go by uptime, highest first. Equal again, go by incidents, lowest first. Equal on everything, go alphabetically.

name | certified | uptime | sites | incidents
Alba | no | 97 | 30 | 3
Priya | yes | 92 | 32 | 1
Katya | yes | 88 | 32 | 6
Delia | yes | 97 | 33 | 1
Ingrid | yes | 82 | 33 | 0
Rhea | yes | 91 | 33 | 5
Gwen | yes | 80 | 31 | 1
Jago | yes | 99 | 32 | 3
Oona | yes | 91 | 33 | 3
Una | yes | 96 | 33 | 2
Dmitri | yes | 80 | 32 | 6
Yara | no | 92 | 31 | 0
Ines | yes | 96 | 32 | 4
Tove | yes | 94 | 30 | 0
Carys | yes | 85 | 30 | 3"#;

const RANK_4: &str = r#"name | licensed | stars | trips | cancellations
Ingrid | yes | 3.6 | 201 | 1
Hugo | no | 3.9 | 204 | 1
Dov | no | 3.6 | 201 | 1
Cleo | yes | 4.1 | 204 | 1
Uli | yes | 3.5 | 203 | 2
Orla | yes | 3.7 | 203 | 3
Delia | yes | 4.5 | 202 | 2
Bram | yes | 4.8 | 203 | 1
Gus | yes | 4.1 | 204 | 0
Jonas | yes | 3.9 | 200 | 3
Lars | no | 4.7 | 200 | 4
Gwen | yes | 4.1 | 200 | 1
Lior | yes | 4.2 | 200 | 3
Kofi | yes | 3.8 | 202 | 2

need 4 drivers for the wedding on saturday, best first. rules: has to be licensed, stars 4.0 or up, max 2 cancellations. then whoever's done the most trips. if it's a tie on trips go with fewer cancellations, then more stars, then just alphabetical by name. send me a json array of the 4 names and that's it"#;

#[test]
fn rank_answers_prompts_from_many_hands() {
    answers(RANK_1, r#"["Zane", "Roan", "Suki", "Finn"]"#);
    answers(RANK_2, r#"["Jago", "Jonas", "Ingrid"]"#);
    answers(
        RANK_3,
        r#"["Delia", "Una", "Oona", "Jago", "Ines", "Priya"]"#,
    );
    answers(RANK_4, r#"["Gus", "Cleo", "Bram", "Delia"]"#);
}

#[test]
fn rank_defers_when_the_meaning_changes() {
    defers(
        RANK_1,
        &[(
            "5. If two dogs",
            "Add a visit for each year of age.\n5. If two dogs",
        )],
    );
    defers(
        RANK_1,
        &[(
            "put the one with fewer incidents first, and after that",
            "put the one with more incidents last but one, and after that",
        )],
    );
    defers(
        RANK_2,
        &[("of no less than 65", "of no less than 65 or so")],
    );
    defers(
        RANK_2,
        &[(
            "in order, with no covering words",
            "in order, each with its mark",
        )],
    );
    defers(RANK_3, &[("Equal on sites, go by uptime, highest first. Equal again, go by incidents, lowest first.", "Equal again, go by incidents, lowest first. Equal on sites, go by uptime, highest first.")]);
    defers(
        RANK_1,
        &[(
            "Therapy dogs for the ward\n1.",
            "The names were mixed up. Therapy dogs for the ward\n1.",
        )],
    );
    defers(
        RANK_2,
        &[(
            "than 2 absences. It was further agr",
            "than 2 absences. Everyone who was ill gets another chance. It was further agr",
        )],
    );
    defers(RANK_3, &[("", "\nWhoever comes last is let off.")]);
}

const MEAN_1: &str = r#"Best town for bread
1. Remove bakeries with fewer than 60 reviews.
2. For each bakery, multiply stars by reviews.
3. For each town, add up the results of step 2 and divide by the total number of reviews in that town.
4. Find the town with the highest result.
5. Give the town and its result with 2 decimals, for example Oakham 4.12. Give only that.

bakery,town,reviews,stars
Emre,Ashby,399,3.8
Zofia,Ashby,89,3.9
Gus,Ashby,130,4.0
Carys,Ashby,229,3.6
Nadia,Ashby,143,2.8
Bodhi,Corby,369,4.5
Wim,Corby,37,5.0
Greta,Corby,283,3.0
Ingrid,Corby,274,2.6
Vera,Corby,147,3.6
Petra,Melton,334,2.1
Sami,Melton,298,3.2
Nell,Melton,215,3.4
Yara,Melton,172,3.5
Tariq,Melton,299,4.5"#;

const MEAN_2: &str = r#"It was resolved to award the plaque to the borough with the highest average score. It was agreed that the average for a borough be weighted by members, that is, that the score of each library be multiplied by its members, that these products be added together and that their total be divided by the total members of the borough's libraries. It was noted that libraries with fewer than 250 members are too small to be judged fairly and it was agreed that they be disregarded. The clerk is to be told the borough and its average, rounded to two decimal places, separated by a space and with no covering words, for example Hackney 6.42.

library,borough,members,score
Ugo,Barking,867,7.4
Tariq,Barking,890,3.6
Bodhi,Barking,500,8.1
Sami,Barking,145,4.7
Dov,Barking,503,8.7
Tove,Camden,548,7.5
Dmitri,Camden,308,6.6
Greta,Camden,884,6.2
Viktor,Camden,440,9.0
Jago,Camden,542,5.4
Priya,Ealing,681,5.8
Orla,Ealing,676,6.8
Cato,Ealing,620,6.3
Ada,Ealing,479,3.9
Anwen,Ealing,779,4.6"#;

const MEAN_3: &str = r#"Which school did best in the maths test? You can't just average the class marks, because the classes are different sizes, so you need a weighted average. For each school, multiply every class's mark by the number of pupils in the class and add up the answers. Then divide by the number of pupils in all of those classes together. Leave out any class with fewer than 15 pupils before you begin. Round your average to 2 decimal places. Write the name of the school, a space and the average, like this: Abbey 63.27. Don't write anything else.

class,school,pupils,mark
1A,Abbey,26,65.7
1B,Abbey,15,86.2
1C,Abbey,27,59.6
1D,Abbey,33,59.3
2A,Bridge,23,47.7
2B,Bridge,18,70.5
2C,Bridge,34,46.3
2D,Castle,12,67.9
3A,Castle,11,56.5
3B,Castle,23,48.1
3C,Castle,15,56.7
3D,Dene,25,71.7
4A,Dene,34,81.0
4B,Dene,13,84.4"#;

const MEAN_4: &str = r#"truck,depot,loads,mark
Ines,Alder,38,2.9
Teo,Alder,63,3.0
Nico,Alder,11,2.8
Ada,Birch,51,3.1
Zofia,Birch,32,2.3
Gus,Birch,70,2.7
Mina,Cedar,45,2.1
Signe,Cedar,87,4.3
Yusuf,Cedar,23,3.0
Greta,Cedar,45,4.4
Yara,Dogwood,82,4.2
Leon,Dogwood,42,2.2
Quinn,Dogwood,84,3.4
Hamid,Dogwood,28,3.5

which depot has the best mark on average? needs to be weighted by loads tho, i.e. add up loads x mark for the depot and divide by its total loads. trucks with less than 20 loads don't count. 2 decimals. just send the depot and the number with a space between, like: Alder 3.25"#;

#[test]
fn mean_answers_prompts_from_many_hands() {
    answers(MEAN_1, "Ashby 3.64");
    answers(MEAN_2, "Camden 6.80");
    answers(MEAN_3, "Dene 77.06");
    answers(MEAN_4, "Cedar 3.68");
}

#[test]
fn mean_defers_when_the_meaning_changes() {
    defers(
        MEAN_1,
        &[(
            "Remove bakeries with fewer than 60 reviews.",
            "Do not remove bakeries with fewer than 60 reviews.",
        )],
    );
    defers(
        MEAN_1,
        &[(
            "2. For each bakery, multiply stars",
            "2. For each bakery, take one off the stars and multiply stars",
        )],
    );
    defers(
        MEAN_2,
        &[(
            "Hackney 6.42.",
            "Hackney 6.42. The borough that won last year is not to win again.",
        )],
    );
    defers(
        MEAN_2,
        &[(
            "the borough with the highest average",
            "the borough with the second highest average",
        )],
    );
    defers(MEAN_3, &[("Leave out any class", "Leave in any class")]);
    defers(
        MEAN_3,
        &[("and add up the answers", "and add up the best two answers")],
    );
    defers(
        MEAN_4,
        &[("divide by its total loads", "divide by its trucks")],
    );
    defers(
        MEAN_1,
        &[(
            "Best town for bread\n1. Remov",
            "Some of these were counted twice. Best town for bread\n1. Remov",
        )],
    );
    defers(
        MEAN_2,
        &[(
            "ugh's libraries. It was noted that ",
            "ugh's libraries. The small ones are to be doubled. It was noted that ",
        )],
    );
    defers(MEAN_3, &[("", "\nTake one off for good luck.")]);
}

const COVER_1: &str = r#"I need to know how well the box office was covered on Friday. It's open from 10:00 to 22:30 and there should always be someone there. These are the shifts people worked, in any old order, and yes, some of them overlap and some start before we open. How many minutes was there nobody in the box office, and how many separate gaps was that? If one person finishes at the same time as the next one starts, that's fine, that's not a gap. Can I have it as minutes/gaps, like 25/1, and nothing else please.

Xavier 14:50 to 16:30
Viktor 17:15 to 18:20
Wanda 12:30 to 14:05
Uma 10:25 to 11:50
Uma 22:35 to 23:15
Viktor 09:15 to 10:05
Xavier 20:30 to 22:25
Wanda 08:50 to 09:20
Viktor 18:40 to 19:45"#;

const COVER_2: &str = r#"It was reported that the museum is open from 09:30 to 16:45 and that an attendant is meant to be on duty throughout. The attendants' hours for Saturday were laid before the meeting and are given below; it was noted that they are not in order, that some attendants were on duty together and that some hours fall outside opening time. It was agreed that where one attendant finishes at the moment another begins there is no break in attendance. The clerk was asked for how many minutes of opening time no attendant was on duty and how many separate breaks there were, and is to give the two figures as minutes/breaks, for example 40/2, with no covering words.

Agnes: 09:30 to 10:00
Edith: 13:30 to 15:25
Basil: 08:20 to 08:50
Denis: 15:25 to 17:00
Edith: 08:45 to 09:35
Edith: 11:40 to 13:05
Denis: 16:50 to 17:30
Denis: 09:25 to 11:00"#;

const COVER_3: &str = r#"The library wants a helper at the door from 08:00 to 15:30. Look at the list of helpers and their times and find the parts of the day when there was nobody at the door. Be careful, because the list isn't in time order and some of the times overlap. Some helpers also came early or stayed late, but only the time between 08:00 and 15:30 matters. If one helper leaves at the same minute as the next one arrives, that isn't a gap. Add up all the minutes with nobody at the door and count how many gaps there were. Write your answer as minutes, then a slash, then the number of gaps, like 20/1. Don't write anything else.

Vic 13:15-14:50
Umar 08:00-09:25
Tia 11:00-11:35
Vic 06:50-07:20
Vic 15:10-16:35
Vic 15:35-16:15
Tia 09:25-10:30
Tia 11:35-13:30"#;

const COVER_4: &str = r#"Kai 05:50-06:20
Oz 18:40-20:05
Mo 08:45-09:15
Oz 06:45-08:40
Mo 10:55-12:35
Kai 16:50-18:15
Liv 15:20-16:10
Kai 10:30-11:05
Kai 13:00-14:40
Oz 20:05-20:45
Nell 08:40-10:05

that's who was on the front gate yesterday. gate's supposed to be manned 07:00-20:00. how many minutes was it unmanned and how many separate gaps was that? people overlap sometimes, that's fine. if one person clocks off the same minute the next clocks on that's not a gap. ignore anything before 07:00 or after 20:00. answer like 35/2 (minutes/gaps), nothing else"#;

#[test]
fn cover_answers_prompts_from_many_hands() {
    answers(COVER_1, "220/7");
    answers(COVER_2, "65/2");
    answers(COVER_3, "50/2");
    answers(COVER_4, "155/5");
}

#[test]
fn cover_defers_when_the_meaning_changes() {
    defers(COVER_1, &[("was there nobody in", "was there somebody in")]);
    defers(COVER_1, &[("that's not a gap", "that's a gap")]);
    defers(
        COVER_2,
        &[(
            "how many separate breaks there were",
            "how long the longest break was",
        )],
    );
    defers(
        COVER_2,
        &[(
            "It was agreed that where",
            "It was agreed that the first ten minutes are for setting up. It was agreed that where",
        )],
    );
    defers(
        COVER_3,
        &[(
            "nobody at the door. Be careful",
            "fewer than two people at the door. Be careful",
        )],
    );
    defers(
        COVER_3,
        &[(
            "Don't write anything else.",
            "Don't write anything else. Tia was off sick that morning.",
        )],
    );
    defers(
        COVER_4,
        &[(
            "ignore anything before 07:00",
            "count anything before 07:00",
        )],
    );
    defers(
        COVER_1,
        &[(
            "I need to know how well the ",
            "The clock on the wall is ten minutes fast. I need to know how well the ",
        )],
    );
    defers(
        COVER_2,
        &[(
            "k in attendance. The clerk was aske",
            "k in attendance. Two people are needed after lunch. The clerk was aske",
        )],
    );
    defers(COVER_3, &[("", "\nThe first hour is never counted.")]);
}

const TIERS_1: &str = r#"Water bills
1. Units used = new_reading minus old_reading.
2. The first 40 units cost $0.60 each. The next 60 units cost $0.85 each. Units above 100 cost $1.10 each.
3. If the house is a pensioner's, take 25% off the cost of the units.
4. Add a fixed charge of $8.00 to every bill. The 25% is never taken off the fixed charge.
5. Add up all nine bills.
6. Give the total with 2 decimals and no dollar sign. Give only that.

house,old_reading,new_reading,pensioner
H01,4708,4808,yes
H02,3491,3531,yes
H03,1836,1844,yes
H04,8508,8508,no
H05,5605,5669,no
H06,1658,1658,yes
H07,477,527,no
H08,3497,3685,no
H09,3057,3213,yes"#;

const TIERS_2: &str = r#"I want one figure for what the campsite is owed for electricity. What each caravan used is the departure reading take away the arrival reading. We charge $0.25 a unit for the first 20, $0.40 a unit for the next 30, and $0.65 a unit for anything over 50. Members get 10% off that. Then there's a hook-up fee of $3.00 for every caravan, and that's always the full $3.00, members or not. Can I have the total for all ten to two decimal places, no dollar sign, and nothing else please.

caravan,arrival,departure,member
P01,4691,4691,no
P02,8135,8155,no
P03,5772,5789,no
P04,5529,5549,no
P05,2200,2236,yes
P06,4403,4488,no
P07,646,671,yes
P08,2999,3030,yes
P09,7708,7780,no
P10,7801,7851,yes"#;

const TIERS_3: &str = r#"It was resolved that the allotment water bills for the quarter be totalled for the accounts. It was noted that the water used on a plot is the June reading less the April reading. It was agreed that the charge be $0.80 a unit for the first 25 units, $1.00 a unit for the next 50 units and $1.20 a unit for any units beyond 75, and that plots with a concession pay half of that charge. It was further agreed that a standing charge of $6.50 be added to every bill, and that no concession be given on the standing charge. The clerk is to be given the total of all the bills, to two decimal places, without a dollar sign and with no covering words.

plot,reading_april,reading_june,concession
A01,3091,3116,no
A02,3138,3213,no
A03,7882,7932,no
A04,4161,4186,no
A05,7365,7440,yes
A06,2703,2713,no
A07,6482,6488,yes
A08,784,859,yes
A09,5596,5596,no"#;

const TIERS_4: &str = r#"Fwd: february electricity

Send me the total for all 11 sites, 2 decimals, no currency sign, no extra text. Units are feb minus jan. Rates per unit: $0.14 up to 500, $0.17 from 501 to 1000, $0.21 over 1000. Green sites get 5% off the unit cost. Every site pays a $15.00 network fee on top, no discount on that.

site,jan,feb,green
E01,6136,7136,yes
E02,7124,7362,no
E03,5951,6451,yes
E04,1111,1611,no
E05,1821,1821,yes
E06,7282,7282,yes
E07,1312,1312,yes
E08,5905,7746,no
E09,7531,8531,no
E10,8201,8373,no
E11,2644,3144,no"#;

#[test]
fn tiers_answers_prompts_from_many_hands() {
    answers(TIERS_1, "501.00");
    answers(TIERS_2, "155.62");
    answers(TIERS_3, "293.90");
    answers(TIERS_4, "1062.76");
}

#[test]
fn tiers_defers_when_the_meaning_changes() {
    defers(
        TIERS_1,
        &[(
            "new_reading minus old_reading",
            "old_reading minus new_reading",
        )],
    );
    defers(
        TIERS_1,
        &[(
            "is never taken off the fixed charge",
            "is taken off the fixed charge too",
        )],
    );
    defers(
        TIERS_2,
        &[(
            "that's always the full $3.00, members or not",
            "that's half of $3.00 for members",
        )],
    );
    defers(
        TIERS_2,
        &[(
            "Members get 10% off that.",
            "Members get 10% off that. The first caravan stays for free.",
        )],
    );
    defers(
        TIERS_3,
        &[(
            "plots with a concession pay half",
            "plots without a concession pay half",
        )],
    );
    defers(
        TIERS_3,
        &[(
            "The clerk is to be given the total",
            "The clerk is to be given the largest",
        )],
    );
    defers(
        TIERS_4,
        &[(
            "Units are feb minus jan.",
            "Units are feb minus jan. Ignore the last line.",
        )],
    );
    defers(
        TIERS_1,
        &[(
            "Water bills\n1. Units used = ",
            "Prices went up yesterday. Water bills\n1. Units used = ",
        )],
    );
    defers(
        TIERS_2,
        &[(
            "arrival reading. We charge $0.25 a ",
            "arrival reading. We let the old customers off. We charge $0.25 a ",
        )],
    );
    defers(TIERS_3, &[("", "\nAdd five for the post.")]);
}

/// A few small words behind a rule can change it.
#[test]
fn tails_behind_a_rule_defer() {
    let rules = [
        (RANK_1, "Remove any dog with more than 3 incidents"),
        (MEAN_1, "For each bakery, multiply stars by reviews"),
        (COVER_1, "there should always be someone there"),
        (TIERS_1, "The 25% is never taken off the fixed charge"),
        (
            JOIN_1,
            "and it goes on the bill of the gym where the trainer works",
        ),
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
