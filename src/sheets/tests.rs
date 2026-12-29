use super::solve;

/// Expects an answer. JSON replies compare by value, so spacing and key order
/// do not matter; other replies compare as text.
fn answers(prompt: &str, want: &str) {
    let got = solve(prompt).unwrap_or_else(|| panic!("deferred: {prompt}"));
    if want.starts_with(['{', '[']) {
        let read = |text: &str| serde_json::from_str::<serde_json::Value>(text).ok();
        assert_eq!(read(&got), read(want), "{prompt}");
    } else {
        assert_eq!(got, want, "{prompt}");
    }
}

/// Applies edits to a prompt that is answered, then expects a deferral. An edit
/// with nothing to find appends its text; any other must change the prompt.
fn defers(base: &str, edits: &[(&str, &str)]) {
    let mut prompt = base.to_string();
    for (from, to) in edits {
        if from.is_empty() {
            prompt.push_str(to);
        } else {
            assert!(prompt.contains(from), "edit does not apply: {from}");
            prompt = prompt.replace(from, to);
        }
    }
    assert_eq!(solve(&prompt), None, "{prompt}");
}

#[test]
fn defers_on_unrelated_text() {
    assert_eq!(solve("What is the capital of France?"), None);
    assert_eq!(solve("Sort these names.\n\nname,age\nAda,3\nBo,4"), None);
    assert_eq!(solve(&"word ".repeat(1000)), None);
}

// Totals per group through lookup tables.

const TOWNS_DECIMAL_PRICES: &str = r#"The bakery co-op wants weekly sales by town. Each order's item gives the unit price and its customer gives the town. Only shipped and delivered orders count. An order's sales is quantity times unit price. Give just a JSON object mapping each town to its total sales. Leave out towns with no sales.

Customers
id,name,town
C1,Ada,Fenwick
C2,Bram,Oxley
C3,Cleo,Fenwick
C4,Dov,Stroud
C5,Esme,Oxley

Items
sku,label,unit price
RY,Rye loaf,4.50
SD,Sourdough,6.25
BG,Bagel box,9.00

Orders
no,customer,item,quantity,status
1,C1,RY,3,shipped
2,C2,SD,2,delivered
3,C3,BG,1,refunded
4,C4,RY,5,refunded
5,C5,BG,2,shipped
6,C1,SD,4,delivered
7,C2,RY,1,refunded
8,C3,SD,1,shipped"#;

const ONE_LOOKUP_PIPES: &str = r#"A cleaning firm is totalling revenue by region. Look up each visit's client for the region. Ignore void visits. A visit's revenue is hours times rate. A region with clients but no revenue must be listed with 0. Reply with only a JSON object mapping each region to its total revenue as a whole number.

Clients
id | name | region
K1 | Marsh Vets | North
K2 | Dell Farm | South
K3 | Pine Lodge | North
K4 | Elm Court | West

Visits
ref | client | hours | rate | state
V1 | K1 | 2 | 40 | done
V2 | K2 | 3 | 55 | done
V3 | K3 | 1 | 40 | void
V4 | K4 | 4 | 35 | void
V5 | K1 | 5 | 55 | billed
V6 | K2 | 2 | 35 | void
V7 | K3 | 6 | 40 | billed"#;

const REORDERED_QUARTERS: &str = r#"Our gym needs April session takings by quarter. Reply with a JSON object mapping each quarter to its total takings as a whole number. A reservation's takings is places times fee per place. Count confirmed and waitlisted reservations; ignore withdrawn ones. Look up each reservation's session for the fee per place and its patron for the quarter. A quarter that has patrons but no takings must appear with 0.

Patrons
id,name,district
P1,Ilse,Dockside
P2,Joss,Uptown
P3,Kai,Dockside
P4,Lena,Marsh End
P5,Milo,Uptown
P6,Nell,Canal Row
P7,Odo,Marsh End

Sessions
code,title,fee
YG,Yoga,12
SP,Spin,9
BX,Boxing,14
PL,Pilates,11
HT,Hiit,8

Reservations
ref,patron,session,places,state
R1,P1,YG,1,confirmed
R2,P2,SP,2,waitlisted
R3,P3,BX,1,confirmed
R4,P4,PL,3,withdrawn
R5,P5,HT,2,confirmed
R6,P6,YG,2,withdrawn
R7,P7,SP,1,withdrawn
R8,P1,BX,2,waitlisted
R9,P2,PL,1,confirmed
R10,P3,HT,4,withdrawn"#;

const REWORDED_QUARTERS: &str = r#"Our gym needs April session takings by quarter. For each reservation, look up its session to get the fee per place and its patron to get the quarter. Include confirmed and waitlisted reservations but not withdrawn ones. Takings for a reservation is places multiplied by fee per place. Quarters with patrons but no takings must still be listed with zero. Return only a JSON object keyed by quarter with total takings as values, as whole numbers.

Patrons
id,name,district
P1,Ilse,Dockside
P2,Joss,Uptown
P3,Kai,Dockside
P4,Lena,Marsh End
P5,Milo,Uptown
P6,Nell,Canal Row
P7,Odo,Marsh End

Sessions
code,title,fee
YG,Yoga,12
SP,Spin,9
BX,Boxing,14
PL,Pilates,11
HT,Hiit,8

Reservations
ref,patron,session,places,state
R1,P1,YG,1,confirmed
R2,P2,SP,2,waitlisted
R3,P3,BX,1,confirmed
R4,P4,PL,3,withdrawn
R5,P5,HT,2,confirmed
R6,P6,YG,2,withdrawn
R7,P7,SP,1,withdrawn
R8,P1,BX,2,waitlisted
R9,P2,PL,1,confirmed
R10,P3,HT,4,withdrawn"#;

const REWORDED_TOWNS: &str = r#"A bakery co-op wants its weekly sales broken down by town. Each order's item gives the unit price, and each order's customer gives the town. Shipped and delivered orders count; refunded orders do not count. Sales for an order equals quantity times unit price. Omit any town with no sales. Your answer should be only a JSON object mapping each town to its total sales.

Customers
id,name,town
C1,Ada,Fenwick
C2,Bram,Oxley
C3,Cleo,Fenwick
C4,Dov,Stroud
C5,Esme,Oxley

Items
sku,label,unit price
RY,Rye loaf,4.50
SD,Sourdough,6.25
BG,Bagel box,9.00

Orders
no,customer,item,quantity,status
1,C1,RY,3,shipped
2,C2,SD,2,delivered
3,C3,BG,1,refunded
4,C4,RY,5,refunded
5,C5,BG,2,shipped
6,C1,SD,4,delivered
7,C2,RY,1,refunded
8,C3,SD,1,shipped"#;

#[test]
fn join_answers_new_names_values_and_wording() {
    answers(TOWNS_DECIMAL_PRICES, r#"{"Fenwick": 44.75, "Oxley": 30.5}"#);
    answers(
        ONE_LOOKUP_PIPES,
        r#"{"North": 595, "South": 165, "West": 0}"#,
    );
    answers(
        REORDERED_QUARTERS,
        r#"{"Dockside": 54, "Uptown": 45, "Marsh End": 0, "Canal Row": 0}"#,
    );
    answers(
        REWORDED_QUARTERS,
        r#"{"Dockside": 54, "Uptown": 45, "Marsh End": 0, "Canal Row": 0}"#,
    );
    answers(REWORDED_TOWNS, r#"{"Fenwick": 44.75, "Oxley": 30.5}"#);
}

#[test]
fn join_defers_when_not_fully_understood() {
    // extra discount
    defers(
        REORDERED_QUARTERS,
        &[(
            "Count confirmed",
            "Reservations of three or more places get 10% off. Count confirmed",
        )],
    );
    // hypothetical
    defers(
        REORDERED_QUARTERS,
        &[(
            "A quarter that has",
            "Suppose R4 had been confirmed instead. A quarter that has",
        )],
    );
    // table reply
    defers(
        REORDERED_QUARTERS,
        &[(
            "Reply with a JSON object mapping each quarter to its total takings as a whole number.",
            "Reply with a markdown table of quarter and total takings.",
        )],
    );
    // unknown patron
    defers(REORDERED_QUARTERS, &[("R9,P2,PL", "R9,P9,PL")]);
    // zero rule missing
    defers(
        REORDERED_QUARTERS,
        &[(
            " A quarter that has patrons but no takings must appear with 0.",
            "",
        )],
    );
    // unmentioned state
    defers(
        REORDERED_QUARTERS,
        &[("R5,P5,HT,2,confirmed", "R5,P5,HT,2,disputed")],
    );
    // misspelt state
    defers(
        TOWNS_DECIMAL_PRICES,
        &[(
            "shipped and delivered orders",
            "shipped and delvered orders",
        )],
    );
}

// Filtering and ranking a table.

const PLUMBERS_TOP_THREE: &str = r#"A council is picking plumbers for a repairs contract. Keep only plumbers who are licensed, have a score of at least 8.0, and have fewer than 3 complaints. Sort the rest by jobs, highest first. Break ties by fewer complaints, then by higher score, then by name alphabetically. Give just a JSON array of the top three names in rank order.

name | licensed | score | jobs | complaints
Ansel | yes | 8.2 | 120 | 0
Bea | no | 9.5 | 160 | 0
Cyrus | yes | 7.9 | 150 | 1
Dita | yes | 8.0 | 150 | 1
Enzo | yes | 9.1 | 150 | 1
Fenn | yes | 8.8 | 141 | 4
Gia | yes | 8.4 | 141 | 2
Hale | yes | 8.4 | 141 | 1
Iris | yes | 9.0 | 120 | 0
Jude | yes | 8.0 | 150 | 3"#;

const RUNNERS_ASCENDING: &str = r#"The club is seeding a relay squad. Reply with a JSON array of the first four runners in rank order. Break ties by fewer penalties, then by higher age, then by runner A to Z. Rank the ones that remain by time, lowest first. Keep only runners who have at most 1 penalties and an age of 30 or more.

runner,club,time,penalties,age
Odile,Harriers,41.5,0,34
Piet,Striders,39.8,2,29
Quin,Harriers,41.5,1,41
Rhea,Striders,40.2,0,37
Sol,Harriers,40.2,0,52
Tam,Striders,43.0,0,26
Ugo,Harriers,39.9,1,33
Vera,Striders,41.5,0,30
Wim,Harriers,38.7,3,45
Xan,Striders,42.1,1,38
Yule,Harriers,40.2,1,27
Zia,Striders,41.5,0,48"#;

const CARS_DENIED_FLAG: &str = r#"We are choosing a fleet car. Keep only cars that are not recalled and have a price under 40000. Rank the rest by range, most first. Answer with a JSON array of the top two models, in rank order.

model | recalled | range | price
Kestrel | no | 410 | 31000
Lynx | yes | 520 | 45000
Merlin | no | 365 | 27500
Nomad | no | 480 | 39900
Orbit | no | 455 | 36000
Pulse | yes | 300 | 19000"#;

const REWORDED_PLUMBERS: &str = r#"A council is picking plumbers for a repairs contract. Only plumbers who are licensed, have a score of 8.0 or more, and have at most 2 complaints qualify. Rank the qualifying plumbers by jobs in descending order. Ties are broken by fewer complaints, then higher score, then name in alphabetical order. Respond with a JSON list of the names of the top three, in rank order.

name | licensed | score | jobs | complaints
Ansel | yes | 8.2 | 120 | 0
Bea | no | 9.5 | 160 | 0
Cyrus | yes | 7.9 | 150 | 1
Dita | yes | 8.0 | 150 | 1
Enzo | yes | 9.1 | 150 | 1
Fenn | yes | 8.8 | 141 | 4
Gia | yes | 8.4 | 141 | 2
Hale | yes | 8.4 | 141 | 1
Iris | yes | 9.0 | 120 | 0
Jude | yes | 8.0 | 150 | 3"#;

const REWORDED_RUNNERS: &str = r#"The club is seeding a relay squad. A runner qualifies only with no more than 1 penalties and an age of at least 30. Order the qualifying runners by time in ascending order; ties go to fewer penalties, then to higher age, then to runner A to Z. Output only a JSON array of the top 4 runners, in rank order, and nothing else.

runner,club,time,penalties,age
Odile,Harriers,41.5,0,34
Piet,Striders,39.8,2,29
Quin,Harriers,41.5,1,41
Rhea,Striders,40.2,0,37
Sol,Harriers,40.2,0,52
Tam,Striders,43.0,0,26
Ugo,Harriers,39.9,1,33
Vera,Striders,41.5,0,30
Wim,Harriers,38.7,3,45
Xan,Striders,42.1,1,38
Yule,Harriers,40.2,1,27
Zia,Striders,41.5,0,48"#;

#[test]
fn rank_answers_new_names_values_and_wording() {
    answers(PLUMBERS_TOP_THREE, r#"["Enzo", "Dita", "Hale"]"#);
    answers(RUNNERS_ASCENDING, r#"["Ugo", "Sol", "Rhea", "Zia"]"#);
    answers(CARS_DENIED_FLAG, r#"["Nomad", "Orbit"]"#);
    answers(REWORDED_PLUMBERS, r#"["Enzo", "Dita", "Hale"]"#);
    answers(REWORDED_RUNNERS, r#"["Ugo", "Sol", "Rhea", "Zia"]"#);
}

#[test]
fn rank_defers_when_not_fully_understood() {
    // extra rule
    defers(
        PLUMBERS_TOP_THREE,
        &[(
            "Sort the rest",
            "Plumbers based outside the borough lose 10 jobs. Sort the rest",
        )],
    );
    // or condition
    defers(
        PLUMBERS_TOP_THREE,
        &[(
            "have a score of at least 8.0, and",
            "have a score of at least 8.0 or more than 140 jobs, and",
        )],
    );
    // what if
    defers(
        PLUMBERS_TOP_THREE,
        &[("", "\n\nWhat if Bea were licensed?")],
    );
    // bottom form
    defers(
        PLUMBERS_TOP_THREE,
        &[(
            "the top three names in rank order",
            "the three lowest-ranked names",
        )],
    );
    // open tie
    defers(
        PLUMBERS_TOP_THREE,
        &[
            (", then by name alphabetically", ""),
            ("Dita | yes | 8.0 | 150 | 1", "Dita | yes | 9.1 | 150 | 1"),
        ],
    );
    // too few
    defers(PLUMBERS_TOP_THREE, &[("top three", "top nine")]);
    // stray word before column
    defers(
        PLUMBERS_TOP_THREE,
        &[(
            "have a score of at least 8.0",
            "have a verified score of at least 8.0",
        )],
    );
    // non ascii
    defers(PLUMBERS_TOP_THREE, &[("Ansel", "Ans\u{e9}l")]);
}

// Weighted means per group.

const ZONES_LOWEST_ONE_PLACE: &str = r#"A school trust tested pupils at every campus. For each zone compute the pupil-weighted average mark: sum pupils times mark across the zone's campuses, then divide by the zone's total pupils. Ignore campuses with fewer than 15 pupils. Round each zone's average to one decimal place. Which zone scores lowest? Reply with one line in the form Zone 61.3.

campus | zone | pupils | mark
Oak | East | 40 | 71.5
Elm | East | 12 | 90.0
Ash | East | 33 | 64.0
Fir | West | 28 | 69.5
Yew | West | 51 | 70.5
Bay | West | 9 | 20.0
Box | North | 30 | 68.0
Gum | North | 30 | 73.0
Tea | South | 26 | 66.5
Nim | South | 14 | 61.0
Kat | South | 44 | 70.0"#;

const REGIONS_THREE_PLACES: &str = r#"A hotel group polled guests at each site. Use only sites with more than 50 reviews. For each region work out the review-weighted mean rating. Which region has the highest mean? Round to three decimal places. Give just one line in the form Region 4.123.

site,region,reviews,rating
A1,Coast,120,3.75
A2,Coast,80,4.10
A3,Coast,45,4.95
B1,Inland,200,3.90
B2,Inland,50,4.40
B3,Inland,51,4.05"#;

const TEAMS_NO_FILTER: &str = r#"A league rated its depots. Round each team's mean to two decimal places. For each team, calculate the visit-weighted mean grade: add up visits times grade over the team's depots, then divide by the team's total visits. Which team scores highest? Answer with one line in the form Team 3.14.

depot,team,visits,grade
d1,Red,10,2.5
d2,Red,30,3.5
d3,Blue,20,3.0
d4,Blue,20,3.4
d5,Green,5,4.0
d6,Green,45,3.1
d7,Gold,25,3.3
d8,Gold,15,3.2
d9,Grey,60,3.25"#;

const REWORDED_ZONES: &str = r#"A school trust tested pupils at every campus. Only campuses with at least 15 pupils count. For each zone, find the average mark weighted by pupils. Round each zone's average to 1 decimal place. Which zone has the lowest average? Give just one line like Zone 61.3.

campus | zone | pupils | mark
Oak | East | 40 | 71.5
Elm | East | 12 | 90.0
Ash | East | 33 | 64.0
Fir | West | 28 | 69.5
Yew | West | 51 | 70.5
Bay | West | 9 | 20.0
Box | North | 30 | 68.0
Gum | North | 30 | 73.0
Tea | South | 26 | 66.5
Nim | South | 14 | 61.0
Kat | South | 44 | 70.0"#;

const NO_ROUNDED_TIE: &str = r#"A school trust tested pupils at every campus. For each zone compute the pupil-weighted average mark: sum pupils times mark across the zone's campuses, then divide by the zone's total pupils. Ignore campuses with fewer than 15 pupils. Round each zone's average to one decimal place. Which zone scores lowest? Reply with one line in the form Zone 61.3.

campus | zone | pupils | mark
Oak | East | 20 | 70.0
Elm | East | 20 | 71.0
Fir | West | 40 | 70.52
Box | North | 30 | 75.0"#;

#[test]
fn mean_answers_new_names_values_and_wording() {
    answers(ZONES_LOWEST_ONE_PLACE, "East 68.1");
    answers(REGIONS_THREE_PLACES, "Inland 3.930");
    answers(TEAMS_NO_FILTER, "Gold 3.26");
    answers(REWORDED_ZONES, "East 68.1");
}

#[test]
fn mean_defers_when_not_fully_understood() {
    // extra rule
    defers(
        ZONES_LOWEST_ONE_PLACE,
        &[(
            "Round each",
            "Campuses opened this year count half. Round each",
        )],
    );
    // median
    defers(
        ZONES_LOWEST_ONE_PLACE,
        &[(
            "Which zone scores lowest?",
            "Which zone has the median score?",
        )],
    );
    // places mismatch
    defers(ZONES_LOWEST_ONE_PLACE, &[("Zone 61.3", "Zone 61.34")]);
    // instead
    defers(
        ZONES_LOWEST_ONE_PLACE,
        &[("", "\n\nInstead of 15, use a cut-off of 30.")],
    );
    // rounded tie
    assert_eq!(solve(NO_ROUNDED_TIE), None);
}

// Gaps in coverage of a time window.

const BAY_GAPS: &str = r#"The loading bay at Corran Wharf must be covered from 07:00 to 18:00. Here are the bay shifts, in no particular order. Some overlap, and some run beyond bay hours. A shift that ends at the same minute another starts leaves no gap. How many minutes within bay hours was the bay uncovered, and in how many separate gaps? Reply as minutes/gaps, for example 30/1.

Mo 08:00-10:15
Ayla 06:30-07:10
Rex 10:15-11:00
Ayla 11:20-12:00
Jun 13:00-15:30
Mo 14:00-14:45
Pia 15:45-18:30
Rex 17:50-20:10"#;

const FULLY_COVERED: &str = r#"The help line needs to be staffed from 09:00 until 17:00. These are the phone sessions. Some overlap. How many minutes inside line hours was it unstaffed, and in how many stretches? Answer with minutes/stretches, e.g. 10/1.

Tess 09:00-09:50
Lior 09:50-12:30
Kofi 12:10-13:00
Tess 13:00-16:00
Bram 15:00-17:00"#;

const REVERSED_FORM_MANY_SLOTS: &str = r#"Reply as stretches/minutes, for example 2/45. The gallery floor at Pell House has to be attended from 06:00 until 22:00. These are today's floor sign-in slots, in no particular order. Some extend outside floor hours. How many minutes inside floor hours was the floor unattended, and in how many separate stretches?

Una Marsh 10:00-11:00
Viktor 12:00-12:30
Wren 05:00-06:00
Xavi 22:30-23:10
Una Marsh 16:00-19:00
Yusuf 18:00-21:59
Zed 11:00-11:01
Viktor 14:00-15:00
Wren 12:15-13:05
Xavi 06:45-08:00
Yusuf 08:00-08:30
Zed 09:30-10:10"#;

const REWORDED_BAY: &str = r#"The loading bay at Corran Wharf should be manned between 07:00 and 18:00. Below are the bay shifts. Some shifts may overlap. Some shifts may fall outside bay hours. For how many minutes during bay hours was the bay unmanned, and in how many distinct gaps? Give just minutes/gaps, such as 30/1.

Mo 08:00-10:15
Ayla 06:30-07:10
Rex 10:15-11:00
Ayla 11:20-12:00
Jun 13:00-15:30
Mo 14:00-14:45
Pia 15:45-18:30
Rex 17:50-20:10"#;

#[test]
fn cover_answers_new_names_values_and_wording() {
    answers(BAY_GAPS, "145/4");
    answers(FULLY_COVERED, "0/0");
    answers(REVERSED_FORM_MANY_SLOTS, "6/280");
    answers(REWORDED_BAY, "145/4");
}

#[test]
fn cover_defers_when_not_fully_understood() {
    // break rule
    defers(
        BAY_GAPS,
        &[(
            "How many",
            "Each shift includes an unpaid 15 minute break when nobody covers the bay. How many",
        )],
    );
    // backwards slot
    defers(BAY_GAPS, &[("Rex 10:15-11:00", "Rex 23:15-01:00")]);
    // longest gap
    defers(
        BAY_GAPS,
        &[(
            "Reply as minutes/gaps, for example 30/1.",
            "Reply with the longest gap in minutes.",
        )],
    );
    // suppose
    defers(
        BAY_GAPS,
        &[("How many", "Suppose Jun had stayed home. How many")],
    );
    // one minute gap rule
    defers(BAY_GAPS, &[("leaves no gap", "leaves a gap of one minute")]);
}

// Banded usage billing.

const GAS_THREE_BANDS: &str = r#"Dunmore Gas bills each flat for the quarter as follows. Usage in units is the latest meter reading minus the earlier one. The first 20 units cost $0.90 each, the next 30 (the 21st to the 50th) cost $1.40 each, and every unit beyond 50 costs $2.25. Flats marked pensioner get 15% off the usage cost. Every flat then pays a fixed $6.00 standing charge on top, which is never discounted. What is the total billed across all six flats? Reply with only the amount, two decimals, no currency sign.

flat,earlier,latest,pensioner
F1,300,318,no
F2,1250,1250,yes
F3,77,140,no
F4,4410,4464,yes
F5,900,908,yes
F6,2030,2071,no"#;

const POWER_FOUR_BANDS_SPLIT: &str = r#"Halden Power bills each unit for the month as follows. Every unit also pays a flat $12.75 service fee. Units marked staff get 50% off the usage cost. Consumption is the closing reading minus the opening reading. The first 12 kilowatt hours cost $0.30 each. The next 28 cost $0.45 each. The next 60 (the 41st to the 100th) cost $0.60 each. Every kilowatt hour beyond 100 costs $0.80. What is the total billed across all eight units? Give just the total with two decimals and no dollar sign.

unit | opening | closing | staff
U1 | 10 | 25 | no
U2 | 40 | 52 | no
U3 | 5 | 105 | yes
U4 | 300 | 341 | no
U5 | 18 | 18 | yes
U6 | 70 | 96 | yes
U7 | 220 | 285 | no
U8 | 9 | 31 | no"#;

const TWO_BANDS_NO_EXTRAS: &str = r#"Wexley Water bills each plot as follows. Usage in litres is the current reading minus the previous reading. The first 10 litres cost $2.00 each, and every litre beyond 10 costs $3.50. What is the total billed for all plots? Answer with the amount only, two decimals, no currency sign.

plot,previous,current,tenant
A,0,7,no
B,100,130,no
C,55,80,no"#;

const REWORDED_GAS: &str = r#"Dunmore Gas bills each flat for the quarter as follows. Consumption is the difference between the latest and earlier readings. The first 20 units are charged at $0.90 per unit, the next 30 are billed at $1.40 each, and any unit above 50 is charged at $2.25. Pensioner flats receive a 15% discount on the usage charge. Each flat also pays a flat $6.00 fee. How much is billed in total across all six flats? Return only the total, to two decimals, without a currency symbol.

flat,earlier,latest,pensioner
F1,300,318,no
F2,1250,1250,yes
F3,77,140,no
F4,4410,4464,yes
F5,900,908,yes
F6,2030,2071,no"#;

#[test]
fn tiers_answers_new_names_values_and_wording() {
    answers(GAS_THREE_BANDS, "253.62");
    answers(POWER_FOUR_BANDS_SPLIT, "197.70");
    answers(TWO_BANDS_NO_EXTRAS, "176.50");
    answers(REWORDED_GAS, "253.62");
}

#[test]
fn tiers_defers_when_not_fully_understood() {
    // late fee
    defers(
        GAS_THREE_BANDS,
        &[(
            "What is the total",
            "Flats in arrears pay a $5 penalty. What is the total",
        )],
    );
    // bad range
    defers(
        GAS_THREE_BANDS,
        &[("the 21st to the 50th", "the 21st to the 60th")],
    );
    // meter rollback
    defers(GAS_THREE_BANDS, &[("F3,77,140", "F3,177,140")]);
    // average
    defers(
        GAS_THREE_BANDS,
        &[(
            "What is the total billed across all six flats?",
            "What is the average bill per flat?",
        )],
    );
    // wrong count
    defers(GAS_THREE_BANDS, &[("all six flats", "all seven flats")]);
    // part cents
    defers(
        GAS_THREE_BANDS,
        &[("15% off", "12.5% off"), ("F4,4410,4464", "F4,4410,4411")],
    );
}

// Shipping charges by rule.

const PARCELS_THREE_REGIONS: &str = r#"Tidewater Plants needs the courier bill for this week's parcels. Apply these rules to each parcel, then add everything up.

1. Base charge by region: N $5.25, S $7.00, X $11.50.
2. The base covers the first 3 kg. Every extra kg, or part of a kg, above 3 kg costs $0.75 in regions N and S and $1.25 in region X.
3. Rush parcels pay 2 times the sum of rules 1 and 2.
4. A parcel with declared value of $60 or more ships free, but only if it is not rush and is in region N or S.

Reply with only the total courier charge, two decimals, no dollar sign.

parcel,region,weight_kg,declared_value,rush
P1,N,0.5,20,no
P2,S,4.2,75,no
P3,X,3.0,60,yes
P4,N,9.1,59.99,yes
P5,S,3.01,60,no
P6,X,12,200,no
P7,N,3,61,no
P8,S,2.9,10,yes"#;

const CRATES_FLAT_EXTRA_NO_FREE: &str = r#"Orrin Freight needs the haulage bill for today's crates. Apply the rules to every crate and then total them.

1. Base rate by depot: East $30.00, West $42.50.
2. The base covers up to 25 lb. Each additional lb above 25 lb costs $1.10.
3. Fragile crates are charged 1.2 times the sum of rules 1 and 2.

Give just the total haulage charge with two decimals and no currency sign.

crate | depot | weight lb | fragile
J1 | East | 10 | no
J2 | West | 26 | yes
J3 | East | 31 | yes
J4 | West | 25 | no
J5 | West | 40 | no"#;

const BOXES_RULES_REORDERED: &str = r#"Lumen Parts needs the delivery bill for these boxes. Apply the following rules to each box, then add up the charges.

1. A box with order total of $500 or more travels free, but only if it is not priority.
2. Base fee by band: Q $3.00, R $8.40.
3. Priority boxes pay 1.25 times the sum of rules 2 and 4.
4. The base covers the first 5 kg. Every additional kg, or part of a kg, over 5 kg costs $2.00 in band Q and $0.60 in band R.

Answer with the total delivery charge only, two decimals, no dollar sign.

box,band,kg,order total,priority
T1,Q,1.2,500,no
T2,R,2.5,499,no
T3,Q,7.75,20,no
T4,R,6,800,yes
T5,Q,0.1,500.00,yes
T6,R,5.01,1000,no
T7,Q,5,1,no"#;

const REWORDED_BOXES: &str = r#"Lumen Parts needs the delivery bill for these boxes. Base cost by band: Q $3.00 and R $8.40. The base fee covers up to 5 kg. Each further kg or part thereof beyond 5 kg costs $2.00 in band Q and $0.60 in band R. Priority boxes are charged 1.25 times the standard charge. A box with an order total of at least $500 is delivered free, but only if it is not priority. What is the total delivery charge for these boxes? Give just the total with two decimals and no currency sign.

box,band,kg,order total,priority
T1,Q,1.2,500,no
T2,R,2.5,499,no
T3,Q,7.75,20,no
T4,R,6,800,yes
T5,Q,0.1,500.00,yes
T6,R,5.01,1000,no
T7,Q,5,1,no"#;

#[test]
fn ship_answers_new_names_values_and_wording() {
    answers(PARCELS_THREE_REGIONS, "86.00");
    answers(CRATES_FLAT_EXTRA_NO_FREE, "227.74");
    answers(BOXES_RULES_REORDERED, "35.40");
    answers(REWORDED_BOXES, "35.40");
}

#[test]
fn ship_defers_when_not_fully_understood() {
    // fifth rule
    defers(
        PARCELS_THREE_REGIONS,
        &[(
            "\n\nReply with only",
            "\n5. Parcels over 8 kg need a $3.00 handling label.\n\nReply with only",
        )],
    );
    // unknown region
    defers(PARCELS_THREE_REGIONS, &[("P7,N,3", "P7,W,3")]);
    // wrong rule numbers
    defers(
        PARCELS_THREE_REGIONS,
        &[("the sum of rules 1 and 2", "the sum of rules 1 and 4")],
    );
    // dearest only
    defers(
        PARCELS_THREE_REGIONS,
        &[(
            "Reply with only the total courier charge, two decimals, no dollar sign.",
            "Reply with only the dearest single parcel charge, two decimals, no dollar sign.",
        )],
    );
    // missing zone rate
    defers(
        PARCELS_THREE_REGIONS,
        &[(
            "$0.75 in regions N and S and $1.25 in region X",
            "$0.75 in regions N and S",
        )],
    );
    // instead
    defers(
        PARCELS_THREE_REGIONS,
        &[(
            "\n\nReply with only",
            "\n\nNow suppose rule 3 used 3 times instead.\n\nReply with only",
        )],
    );
    // part unit unstated
    defers(
        CRATES_FLAT_EXTRA_NO_FREE,
        &[("J2 | West | 26", "J2 | West | 26.4")],
    );
}

// Late fees with a cap.

const LEAP_YEAR_CAP: &str = r#"Quillon Library adds late fees to hire invoices. An invoice paid on or before its due date has no fee. Otherwise count the days late (paid date minus due date). The fee is $3.00 for each of the first 7 days late plus $1.25 for each day after the seventh, but never more than 30% of the invoice amount. Invoices marked unpaid are treated as if paid on 2028-04-10. February 2028 has 29 days. What do all the late fees add up to? Reply with the amount only, two decimals, no currency sign.

invoice,amount,due,paid
L1,200,2028-02-20,2028-03-02
L2,80,2028-02-27,2028-02-27
L3,1000,2028-01-10,2028-03-15
L4,64,2028-03-01,unpaid
L5,350,2028-02-29,2028-03-03
L6,120,2028-03-20,2028-03-01"#;

const NO_CAP_YEAR_END: &str = r#"Marlow Marina adds late fees to berth bills. A bill paid on or before the due date incurs no late fee. Otherwise, count the days late (settled date minus due date). The late fee is $1.50 for each of the first 3 days, then $0.50 for every further day after the third. What is the total of all late fees? Give just the amount with two decimals and no currency sign.

bill | amount | due | settled
B1 | 90 | 2026-11-28 | 2026-12-03
B2 | 45 | 2026-12-30 | 2027-01-02
B3 | 300 | 2026-12-01 | 2026-11-30
B4 | 75.50 | 2026-10-31 | 2026-12-01"#;

const FIXED_CAP_REORDERED: &str = r#"Penrose Lockers adds late fees to rent invoices. Reply with the amount only, two decimals, no currency sign. The fee is never more than $35.00. Invoices marked open are treated as if paid on 2027-08-02. The fee is $2.00 for each of the first 10 days late plus $5.00 for each day after the 10th. Otherwise count the days late (paid date minus due date). An invoice paid on or before its due date has no fee. What do the late fees come to?

invoice,amount,due,paid
1,40,2027-06-30,2027-07-04
2,500,2027-07-15,open
3,18,2027-07-01,2027-07-20
4,60,2027-07-10,2027-07-10
5,250,2027-05-31,2027-07-31
6,999,2027-07-30,open
7,72,2027-07-20,2027-07-26"#;

const REWORDED_LIBRARY: &str = r#"Quillon Library adds late fees to hire invoices. An invoice paid on or before the due date attracts no fee. Days late is the paid date minus the due date. The late fee is $3.00 for each of the first seven days and $1.25 for every additional day beyond that. A fee is capped at 30% of the invoice amount. Invoices marked unpaid are treated as if they were paid on 2028-04-10. What is the sum of all late fees? Output only the figure, two decimals, no currency symbol.

invoice,amount,due,paid
L1,200,2028-02-20,2028-03-02
L2,80,2028-02-27,2028-02-27
L3,1000,2028-01-10,2028-03-15
L4,64,2028-03-01,unpaid
L5,350,2028-02-29,2028-03-03
L6,120,2028-03-20,2028-03-01"#;

#[test]
fn late_answers_new_names_values_and_wording() {
    answers(LEAP_YEAR_CAP, "147.70");
    answers(NO_CAP_YEAR_END, "28.50");
    answers(FIXED_CAP_REORDERED, "131.00");
    answers(REWORDED_LIBRARY, "147.70");
}

#[test]
fn late_defers_when_not_fully_understood() {
    // grace period
    defers(
        LEAP_YEAR_CAP,
        &[(
            "Otherwise count",
            "The first two days late are a grace period. Otherwise count",
        )],
    );
    // wrong calendar
    defers(
        LEAP_YEAR_CAP,
        &[("February 2028 has 29 days", "February 2028 has 28 days")],
    );
    // bad date
    defers(
        LEAP_YEAR_CAP,
        &[("2028-02-27,2028-02-27", "2028-02-27,2028-02-30")],
    );
    // ordinal mismatch
    defers(LEAP_YEAR_CAP, &[("after the seventh", "after the fifth")]);
    // largest
    defers(
        LEAP_YEAR_CAP,
        &[(
            "What do all the late fees add up to?",
            "Which invoice has the largest late fee?",
        )],
    );
    // unpaid without rule
    defers(
        LEAP_YEAR_CAP,
        &[(
            " Invoices marked unpaid are treated as if paid on 2028-04-10.",
            "",
        )],
    );
    // reversed subtraction
    defers(
        LEAP_YEAR_CAP,
        &[("(paid date minus due date)", "(due date minus paid date)")],
    );
}

// Charges by days held.

const MARCH_THREE_TIERS: &str = r#"Greyfriars Storage bills lockers by the day. March has 31 days. For each row below, the charge is the tier's monthly rate times the days held, divided by 31, where days held counts both the start day and the end day. A tenant with more than one row pays the sum of their rows. If a tenant's March total comes to less than $20, bill exactly $20 instead. Monthly rates: Shelf $62, Bay $155, Vault $310. Reply with only a JSON object mapping each tenant to their March bill in dollars, as numbers.

tenant,tier,start day,end day
Idris,Bay,1,31
Jo,Shelf,3,12
Jo,Bay,13,31
Kemal,Vault,10,19
Lux,Shelf,31,31
Mina,Vault,1,2
Mina,Shelf,3,4
Mina,Bay,5,5"#;

const FEBRUARY_NO_FLOOR: &str = r#"Brindle Studios bills rooms by the day. Monthly rates: Solo $140, Team $420. February has 28 days. Days held counts both the first day and the last day. For each row, the charge is the plan's monthly rate times the days held divided by 28. Give just a JSON object mapping each artist to their bill in dollars.

artist | plan | first day | last day
Ravi | Solo | 1 | 28
Suki | Team | 8 | 21
Theo | Solo | 15 | 28
Uli | Team | 1 | 7"#;

const SEPTEMBER_DECIMAL_FLOOR: &str = r#"Calder Labs bills benches by the day. September has 30 days. For each row below, the charge is the grade's monthly rate times the days held, divided by 30, where days held counts both the first day and the last day. Monthly rates: Std $240, Pro $600. If a user's total is below $75.50, bill $75.50 instead. A user with several rows pays the total of their rows. Answer with a JSON object mapping each user to their September bill in dollars, as numbers.

user,grade,first day,last day
Ona,Std,1,10
Ona,Pro,11,30
Pim,Pro,6,25
Quy,Std,30,30
Rae,Std,1,30
Sio,Pro,1,3
Sio,Std,4,6
Tuv,Pro,16,30
Uma,Std,2,4"#;

const REWORDED_SEPTEMBER: &str = r#"Calder Labs bills benches by the day. Monthly rates are: Std $240 and Pro $600. September has 30 days. For each row, the charge is the grade's monthly rate times the days held divided by 30. Days held counts both the first day and the last day. A user with multiple rows pays the sum of all their rows. If a user's September total is under $75.50, bill a flat $75.50 instead. Return only a JSON object that maps each user to the September total, as numbers.

user,grade,first day,last day
Ona,Std,1,10
Ona,Pro,11,30
Pim,Pro,6,25
Quy,Std,30,30
Rae,Std,1,30
Sio,Pro,1,3
Sio,Std,4,6
Tuv,Pro,16,30
Uma,Std,2,4"#;

#[test]
fn prorate_answers_new_names_values_and_wording() {
    answers(
        MARCH_THREE_TIERS,
        r#"{"Idris": 155, "Jo": 115, "Kemal": 100, "Lux": 20, "Mina": 29}"#,
    );
    answers(
        FEBRUARY_NO_FLOOR,
        r#"{"Ravi": 140, "Suki": 210, "Theo": 70, "Uli": 105}"#,
    );
    answers(
        SEPTEMBER_DECIMAL_FLOOR,
        r#"{"Ona": 480, "Pim": 400, "Quy": 75.5, "Rae": 240, "Sio": 84, "Tuv": 300, "Uma": 75.5}"#,
    );
    answers(
        REWORDED_SEPTEMBER,
        r#"{"Ona": 480, "Pim": 400, "Quy": 75.5, "Rae": 240, "Sio": 84, "Tuv": 300, "Uma": 75.5}"#,
    );
}

#[test]
fn prorate_defers_when_not_fully_understood() {
    // setup fee
    defers(
        MARCH_THREE_TIERS,
        &[(
            "Monthly rates:",
            "New tenants also pay a $15 set-up fee. Monthly rates:",
        )],
    );
    // wrong month length
    defers(
        MARCH_THREE_TIERS,
        &[
            ("March has 31 days", "March has 30 days"),
            ("divided by 31", "divided by 30"),
        ],
    );
    // unknown tier
    defers(MARCH_THREE_TIERS, &[("Kemal,Vault", "Kemal,Cage")]);
    // day out of range
    defers(MARCH_THREE_TIERS, &[("Lux,Shelf,31,31", "Lux,Shelf,31,32")]);
    // thirds of a cent
    defers(MARCH_THREE_TIERS, &[("Shelf $62", "Shelf $50")]);
    // whole dollars
    defers(
        MARCH_THREE_TIERS,
        &[("in dollars, as numbers", "rounded to whole dollars")],
    );
    // sum rule missing
    defers(
        MARCH_THREE_TIERS,
        &[(
            " A tenant with more than one row pays the sum of their rows.",
            "",
        )],
    );
}

// Stock reconciliation.

const THREE_ITEMS_NEW_CODES: &str = r#"Reconcile the supply cupboard at Wren Stationers. Start from the opening counts, apply the log from top to bottom, then compare the result with the shelf count. IN adds units, OUT removes them, BACK adds them back, LOST removes them, and SWAP x>y n takes n units out of item x and puts them into item y (used when stock was relabelled). Reply with only a JSON object containing just the items whose shelf count differs from the expected count, each mapped to shelf count minus expected count.

Opening: nib=40, pad=75, ink=22

Log:
IN nib 10
OUT pad 30
SWAP pad>ink 5
BACK pad 2
LOST ink 1
OUT nib 25
IN ink 12
OUT ink 20
SWAP nib>pad 4

Shelf count: nib=21, pad=45, ink=18"#;

const SEVEN_ITEMS_REVERSED_SIGN: &str = r#"Reconcile the stockroom at Fold Outfitters. ARRIVE adds stock, SOLD removes units, WASTE removes units, and SHIFT x>y n moves n units from item x to item y. Start with the opening count, then apply the log in order, and then compare the result against the floor count. Give just a JSON object holding only the items whose floor count differs from the expected count, each mapped to expected count minus floor count.

Opening: tee=300, cap=90, sock=410, belt=35, scarf=60, glove=88, tie=14

Log:
SOLD tee 120
SOLD sock 200
ARRIVE belt 15
SHIFT sock>glove 30
SOLD cap 41
WASTE scarf 3
ARRIVE tie 6
SOLD tie 20
SHIFT tee>cap 12
SOLD glove 100
ARRIVE tee 50
SOLD belt 9
WASTE sock 7
SOLD scarf 19

Floor count: tee=218, cap=61, sock=170, belt=41, scarf=38, glove=18, tie=1"#;

const ALL_MATCH_EMPTY_OBJECT: &str = r#"Reconcile the parts bin at Dray Motors. Start from the opening counts, apply the log line by line, then compare the result to the bin count. ADD adds units, and USE removes them. Reply with only a JSON object with just the items whose bin count differs from the expected count, each mapped to bin count minus expected count.

Opening: A7=5, B2=9

Log:
ADD A7 4
USE B2 9
USE A7 2

Bin count: A7=7, B2=0"#;

const REWORDED_CUPBOARD: &str = r#"Reconcile the supply cupboard at Wren Stationers. IN adds stock, OUT takes units off, BACK adds units, LOST deducts them, and SWAP x>y n moves n units from item x into item y. Start with the opening counts, apply the log in order and then compare the result against the shelf count. Output only a JSON object listing only the items whose shelf count differs from the expected value, each mapped to its shelf count minus the expected count.

Opening: nib=40, pad=75, ink=22

Log:
IN nib 10
OUT pad 30
SWAP pad>ink 5
BACK pad 2
LOST ink 1
OUT nib 25
IN ink 12
OUT ink 20
SWAP nib>pad 4

Shelf count: nib=21, pad=45, ink=18"#;

#[test]
fn stock_answers_new_names_values_and_wording() {
    answers(THREE_ITEMS_NEW_CODES, r#"{"pad": -1}"#);
    answers(SEVEN_ITEMS_REVERSED_SIGN, r#"{"sock": 3, "tie": -1}"#);
    answers(ALL_MATCH_EMPTY_OBJECT, r#"{}"#);
    answers(REWORDED_CUPBOARD, r#"{"pad": -1}"#);
}

#[test]
fn stock_defers_when_not_fully_understood() {
    // undefined code
    defers(THREE_ITEMS_NEW_CODES, &[("OUT nib 25", "LOAN nib 25")]);
    // unknown item
    defers(THREE_ITEMS_NEW_CODES, &[("IN ink 12", "IN gum 12")]);
    // extra rule
    defers(
        THREE_ITEMS_NEW_CODES,
        &[(
            "Reply with only",
            "Count every third OUT line twice. Reply with only",
        )],
    );
    // list form
    defers(THREE_ITEMS_NEW_CODES, &[("a JSON object containing just the items whose shelf count differs from the expected count, each mapped to shelf count minus expected count", "a JSON array of the items whose shelf count is wrong")]);
    // negative stock
    defers(THREE_ITEMS_NEW_CODES, &[("OUT ink 20", "OUT ink 200")]);
    // shelf item missing
    defers(
        THREE_ITEMS_NEW_CODES,
        &[(
            "Shelf count: nib=21, pad=45, ink=18",
            "Shelf count: nib=21, pad=45",
        )],
    );
    // instead
    defers(
        THREE_ITEMS_NEW_CODES,
        &[(
            "Reply with only",
            "Suppose the SWAP lines were skipped instead. Reply with only",
        )],
    );
}

// Merging matching rows.

const VOLUNTEERS_CHAIN: &str = r#"Tidy this volunteer list. Two rows are the same person if their emails are identical once upper and lower case are ignored, or if their phone numbers contain the same digits once every non-digit character is removed. A blank phone matches nothing. Names play no part. Matches chain: if row A matches row B and row B matches row C, all three are one person. Reply with a JSON array holding the lowest row number of each person, in ascending order.

row | name | email | phone
1 | Lena Fox | lena@fox.example | 0161 496 0001
2 | Sam Ode | sam.ode@post.example |
3 | L. Fox | LENA@FOX.EXAMPLE | 0161-496-0999
4 | Samuel Ode | s.ode@work.example | 01614960555
5 | Tia Wu | tia@wu.example | 0161 496 0555
6 | Raj Pal | raj@pal.example | (0161) 496 0777
7 | Lena F. | fox.l@other.example | 0161.496.0999
8 | Raj P. | Raj@Pal.Example |"#;

const EMAIL_ONLY_HIGHEST_DESCENDING: &str = r#"Clean up this guest book. Two rows are the same guest if their emails are identical once case is ignored. Phones play no part. Give just a JSON list of the highest row number for each guest, in descending order.

row,name,email,phone
10,Ivo,ivo@a.example,555 100
11,Ivo B,IVO@A.example,555 200
12,Cy,cy@b.example,555-100
13,Di,di@c.example,555300
14,Di M,di@c.EXAMPLE,555 300"#;

const PHONE_ONLY_TEN_ROWS: &str = r#"Tidy this contact sheet. Two rows are the same member if their phone numbers contain the same digits once all non-digit characters are removed. Emails play no part. Answer with a JSON array of the smallest row number of each member, sorted ascending.

row | name | email | phone
1 | A | a@x.example | +44 20 7946 0001
2 | B | b@x.example | +44 20 7946 0002
3 | C | c@x.example | +44 (20) 7946-0001
4 | D | d@x.example | 442079460002
5 | E | e@x.example | +44 20 7946 0003
6 | F | f@x.example | +44 20 7946 0001
7 | G | g@x.example | +44 20 7946 0004
8 | H | h@x.example | 44 20 7946 0004
9 | I | i@x.example | +44 20 7946 0005
10 | J | j@x.example | +44 20 7946 0003"#;

const REWORDED_VOLUNTEERS: &str = r#"Tidy this volunteer list. Two rows are the same person if their email addresses are the same, ignoring case, or if their phones hold the same digits after all non-digit characters have been stripped. An empty phone matches nothing. Names are ignored. Matches chain: if row A matches row B and row B matches row C, then all three are the same person. Return only a JSON list containing the smallest row number for each person, sorted ascending.

row | name | email | phone
1 | Lena Fox | lena@fox.example | 0161 496 0001
2 | Sam Ode | sam.ode@post.example |
3 | L. Fox | LENA@FOX.EXAMPLE | 0161-496-0999
4 | Samuel Ode | s.ode@work.example | 01614960555
5 | Tia Wu | tia@wu.example | 0161 496 0555
6 | Raj Pal | raj@pal.example | (0161) 496 0777
7 | Lena F. | fox.l@other.example | 0161.496.0999
8 | Raj P. | Raj@Pal.Example |"#;

#[test]
fn dedupe_answers_new_names_values_and_wording() {
    answers(VOLUNTEERS_CHAIN, r#"[1, 2, 4, 6]"#);
    answers(EMAIL_ONLY_HIGHEST_DESCENDING, r#"[14, 12, 11]"#);
    answers(PHONE_ONLY_TEN_ROWS, r#"[1, 2, 5, 7, 9]"#);
    answers(REWORDED_VOLUNTEERS, r#"[1, 2, 4, 6]"#);
}

#[test]
fn dedupe_defers_when_not_fully_understood() {
    // name rule
    defers(
        VOLUNTEERS_CHAIN,
        &[(
            "Names play no part.",
            "Rows also match when their names are spelled the same.",
        )],
    );
    // blank rule missing
    defers(VOLUNTEERS_CHAIN, &[(" A blank phone matches nothing.", "")]);
    // count form
    defers(VOLUNTEERS_CHAIN, &[("Reply with a JSON array holding the lowest row number of each person, in ascending order.", "Reply with the number of distinct people.")]);
    // chain rule when needed
    defers(VOLUNTEERS_CHAIN, &[(" Matches chain: if row A matches row B and row B matches row C, all three are one person.", "")]);
    // duplicate row numbers
    defers(VOLUNTEERS_CHAIN, &[("\n5 | Tia Wu", "\n4 | Tia Wu")]);
    // suppose
    defers(
        VOLUNTEERS_CHAIN,
        &[(
            "Reply with a JSON",
            "Suppose row 3 had no phone instead. Reply with a JSON",
        )],
    );
}

/// Cut-off and spliced prompts must never panic, whatever they return.
#[test]
fn fragments_do_not_panic() {
    let prompts = [
        TOWNS_DECIMAL_PRICES,
        ONE_LOOKUP_PIPES,
        REORDERED_QUARTERS,
        REWORDED_QUARTERS,
        REWORDED_TOWNS,
        PLUMBERS_TOP_THREE,
        RUNNERS_ASCENDING,
        CARS_DENIED_FLAG,
        REWORDED_PLUMBERS,
        REWORDED_RUNNERS,
        ZONES_LOWEST_ONE_PLACE,
        REGIONS_THREE_PLACES,
        TEAMS_NO_FILTER,
        REWORDED_ZONES,
        BAY_GAPS,
        FULLY_COVERED,
        REVERSED_FORM_MANY_SLOTS,
        REWORDED_BAY,
        GAS_THREE_BANDS,
        POWER_FOUR_BANDS_SPLIT,
        TWO_BANDS_NO_EXTRAS,
        REWORDED_GAS,
        PARCELS_THREE_REGIONS,
        CRATES_FLAT_EXTRA_NO_FREE,
        BOXES_RULES_REORDERED,
        REWORDED_BOXES,
        LEAP_YEAR_CAP,
        NO_CAP_YEAR_END,
        FIXED_CAP_REORDERED,
        REWORDED_LIBRARY,
        MARCH_THREE_TIERS,
        FEBRUARY_NO_FLOOR,
        SEPTEMBER_DECIMAL_FLOOR,
        REWORDED_SEPTEMBER,
        THREE_ITEMS_NEW_CODES,
        SEVEN_ITEMS_REVERSED_SIGN,
        ALL_MATCH_EMPTY_OBJECT,
        REWORDED_CUPBOARD,
        VOLUNTEERS_CHAIN,
        EMAIL_ONLY_HIGHEST_DESCENDING,
        PHONE_ONLY_TEN_ROWS,
        REWORDED_VOLUNTEERS,
    ];
    for prompt in prompts {
        for cut in (0..prompt.len()).step_by(3) {
            let (head, tail) = prompt.split_at(cut);
            let _ = solve(head);
            let _ = solve(tail);
            let _ = solve(&[tail, head].concat());
        }
    }
}
