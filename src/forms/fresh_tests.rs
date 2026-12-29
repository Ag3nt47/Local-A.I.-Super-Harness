//! Prompts written fresh, with new values and in other words than the
//! reader was first built from, and edits of them that change a rule and
//! so must be declined. Expected answers were worked out apart from the
//! reader, by hand or by separate code.

use super::solve;

// ---- weights ----

const WEIGHTS_A: &str = r#"A stockroom clerk needs the weight of each kind of feed that was actually taken in. The sheet below has one entry per row, written as feed | weight, and a row with a third field reading REFUSED must be left out altogether. The same feed may be typed with different capitals or with extra blanks; such spellings are one feed, and each name should come out in lower case with single spaces. The unit may be typed in upper or lower case. All weights are to be given in grams: there are 1000 g to the kg and 454 g to the lb. The reply should be a JSON object from feed name to the whole number of grams.

Layer Pellets | 4 kg
layer  pellets | 2 lb
GRIT | 300 g
Grit | 1 LB | REFUSED
 chick crumb | 1.5 Kg
Chick Crumb | 250 G
grit | 2 kg"#;

const WEIGHTS_B: &str = r#"How much of each cable did the warehouse actually receive? Every row below gives the cable and then a length, separated by a semicolon. Rows that end in a third field VOID are to be ignored. Cable names are sometimes capitalised differently or have extra spaces in them; those are the same cable, and names should be reported in lower case, single-spaced. Units are not always in the same letter case. Work in centimetres, where 1 m = 100 cm and 1 ft = 30 cm. Give a JSON object that maps each cable name to its total centimetres as whole numbers.

Twin Core; 12 m
twin  core; 10 ft
COAX; 250 cm
Coax; 3 M; VOID
coax; 4 FT"#;

const WEIGHTS_C: &str = r#"The bar manager wants one total per spirit, counting only bottles that were not returned. In the list, a line is the spirit followed by a volume, with a comma between them; a line whose third field is RETURNED is left out of the totals. Spirit names can differ in capital letters and in spacing, and should be merged and shown in upper case with a single space between words. Unit symbols may be written in any case. Totals are in millilitres (1 l = 1000 ml, 1 cl = 10 ml). The answer is a JSON object from spirit to total millilitres, as integers.

dry gin, 70 cl
Dry  Gin, 1 L
white rum, 700 ml, RETURNED
White Rum, 35 CL
DRY GIN, 500 ml, RETURNED"#;

const WEIGHTS_E: &str = r#"The spice stall keeps the stock sheet below, one line per jar: spice, then amount. Some lines end with a third field, DAMAGED, and those jars are not to be counted. Spice names are not always typed the same way - letter case and the number of spaces vary - so treat such variants as one spice and give its name in lower case with single spaces. Units can be in any case. Use these conversions: 1 kg = 1000 g and 1 lb = 454 g. What is the total, in grams, for each spice? Answer with a JSON object of spice name to grams (integers).

Black Pepper, 2 lb
black  pepper, 250 g
Cumin, 1 KG
CUMIN, 0.5 kg, DAMAGED
cumin, 100 G"#;

const WEIGHTS_F: &str = r#"Tally the paint in the storeroom by colour. Each row of the list is colour; quantity, and a row tagged EXPIRED after a second semicolon must be skipped. Colours are spelled with inconsistent capitals and spacing; merge them and write each colour in upper case with one space between words. Unit letters may be upper or lower case. Report millilitres, given that 1 l = 1000 ml. Reply with a JSON object mapping colour to millilitres as whole numbers.

Sky Blue; 2 l
sky  blue; 500 ML
RED; 750 ml; EXPIRED
Red; 1.5 L"#;

#[test]
fn weights_reads_fresh_wordings() {
    assert_eq!(
        solve(WEIGHTS_A).as_deref(),
        Some(r#"{"layer pellets":4908,"grit":2300,"chick crumb":1750}"#)
    );
    assert_eq!(
        solve(WEIGHTS_B).as_deref(),
        Some(r#"{"twin core":1500,"coax":370}"#)
    );
    assert_eq!(
        solve(WEIGHTS_C).as_deref(),
        Some(r#"{"DRY GIN":1700,"WHITE RUM":350}"#)
    );
    assert_eq!(
        solve(WEIGHTS_E).as_deref(),
        Some(r#"{"black pepper":1158,"cumin":1100}"#)
    );
    assert_eq!(
        solve(WEIGHTS_F).as_deref(),
        Some(r#"{"SKY BLUE":2500,"RED":1500}"#)
    );
}

#[test]
fn weights_declines_edited_rules() {
    // An extra rule.
    assert!(WEIGHTS_A.contains(r#"The unit may be typed"#));
    assert_eq!(
        solve(&WEIGHTS_A.replace(
            r#"The unit may be typed"#,
            r#"Feeds weighing under 1 kg are counted twice. The unit may be typed"#
        )),
        None
    );
    // A changed rule word.
    assert!(WEIGHTS_A.contains(r#"must be left out altogether"#));
    assert_eq!(
        solve(&WEIGHTS_A.replace(r#"must be left out altogether"#, r#"must be counted twice"#)),
        None
    );
    // A number that nothing uses.
    assert!(WEIGHTS_A.contains(r#"454 g to the lb"#));
    assert_eq!(
        solve(&WEIGHTS_A.replace(
            r#"454 g to the lb"#,
            r#"454 g to the lb, and 5 sacks to the pallet"#
        )),
        None
    );
    // A hypothetical.
    assert!(WEIGHTS_A.contains(r#"The reply should be"#));
    assert_eq!(
        solve(&WEIGHTS_A.replace(
            r#"The reply should be"#,
            r#"What would the totals be if the refused rows were kept? The reply should be"#
        )),
        None
    );
    // A changed rule word.
    assert!(WEIGHTS_E.contains(r#"those jars are not to be counted"#));
    assert_eq!(
        solve(&WEIGHTS_E.replace(
            r#"those jars are not to be counted"#,
            r#"those jars are to be counted twice"#
        )),
        None
    );
}

// ---- lockout ----

const LOCKOUT_A: &str = r#"The night porter's keypad log is given below, one entry per row in the order code, time, outcome. A code is frozen as soon as its latest three entries are all REJECTED, provided that the first of those three came no more than 5 minutes before the last. An ACCEPTED entry is still an entry, so it ends a streak of REJECTED ones. Entries made with other codes do not affect a code's streak. The porter wants to know which code is frozen first and at what time. The answer should be written as code HH:MM:SS.

4471 22:00:10 REJECTED
9020 22:01:00 REJECTED
4471 22:02:30 REJECTED
9020 22:03:10 ACCEPTED
4471 22:05:40 REJECTED
9020 22:06:00 REJECTED
9020 22:07:15 REJECTED
4471 22:07:20 REJECTED
9020 22:08:00 REJECTED"#;

const LOCKOUT_B: &str = r#"This is the turnstile log for the staff gate. Each row holds a pass id, a time and a result. Two BLOCKED results in a row for the same pass, no more than 30 seconds apart, get that pass cancelled on the spot. A result of OPEN is also an attempt and resets the count of BLOCKED ones. Each pass is judged separately. Name the first pass to be cancelled and the time it happens, written as pass HH:MM:SS.

A7 06:00:00 BLOCKED
B2 06:00:10 BLOCKED
A7 06:00:45 BLOCKED
B2 06:00:46 OPEN
B2 06:00:50 BLOCKED
A7 06:01:05 BLOCKED
B2 06:01:10 BLOCKED"#;

const LOCKOUT_C: &str = r#"Below are the login attempts recorded this afternoon, one per line, in the order user, result, time. Once a user has three consecutive BAD attempts, with the first of the three less than 2 minutes before the last, that user is blocked. A GOOD attempt counts too and breaks the run of BAD ones. One user's attempts never affect another user's run. Which user is blocked first, and at what time? Give the answer as user HH:MM:SS.

kim BAD 13:00:00
lee BAD 13:00:30
kim BAD 13:01:00
lee BAD 13:01:10
lee GOOD 13:01:40
kim BAD 13:02:00
kim BAD 13:02:50"#;

const LOCKOUT_D: &str = r#"Server access log, one request per line: time, key, status. The moment a key's four latest requests are all REFUSED and no more than 60 seconds separate the first of them from the last, the key is revoked. An ALLOWED request is a request too, so it interrupts a run of REFUSED ones. Requests from other keys have no bearing on a key's run. Which key is revoked first, and when? Reply as key HH:MM:SS.

10:00:00 k1 REFUSED
10:00:10 k2 REFUSED
10:00:20 k1 REFUSED
10:00:30 k1 REFUSED
10:00:40 k2 ALLOWED
10:01:05 k1 REFUSED
10:01:15 k1 REFUSED"#;

const LOCKOUT_E: &str = r#"Below is a door-entry log (time, card, outcome). A card is blocked as soon as it has three DENIED outcomes in a row, as long as the first and the last of the three are no more than 2 minutes apart. A GRANTED outcome resets the count for that card. Each card is tracked on its own. Name the first card to be blocked and the time it happens, in the form card HH:MM:SS.

09:00:00 C7 DENIED
09:00:30 C9 DENIED
09:01:00 C7 DENIED
09:01:10 C9 GRANTED
09:02:30 C7 DENIED
09:03:00 C7 DENIED
09:03:10 C9 DENIED"#;

const LOCKOUT_F: &str = r#"Review the VPN log below. Every line shows a timestamp, a username and a result. Lock a user out the moment that user's last 3 results are all FAIL and those 3 fall within 90 seconds. A PASS counts as a result, so it ends any run of FAILs. Users do not affect one another. Who gets locked out first, and at what time? Answer in the form username HH:MM:SS.

14:00:00 ana FAIL
14:00:20 ben FAIL
14:00:50 ana FAIL
14:01:00 ben PASS
14:01:40 ana FAIL
14:02:00 ana FAIL"#;

#[test]
fn lockout_reads_fresh_wordings() {
    assert_eq!(solve(LOCKOUT_A).as_deref(), Some(r#"4471 22:07:20"#));
    assert_eq!(solve(LOCKOUT_B).as_deref(), Some(r#"A7 06:01:05"#));
    assert_eq!(solve(LOCKOUT_C).as_deref(), Some(r#"kim 13:02:50"#));
    assert_eq!(solve(LOCKOUT_D).as_deref(), Some(r#"k1 10:01:15"#));
    assert_eq!(solve(LOCKOUT_E).as_deref(), Some(r#"C7 09:03:00"#));
    assert_eq!(solve(LOCKOUT_F).as_deref(), Some(r#"ana 14:02:00"#));
}

#[test]
fn lockout_declines_edited_rules() {
    // An extra rule.
    assert!(LOCKOUT_A.contains(r#"The porter wants"#));
    assert_eq!(
        solve(&LOCKOUT_A.replace(
            r#"The porter wants"#,
            r#"A frozen code thaws after 10 minutes. The porter wants"#
        )),
        None
    );
    // A changed rule word.
    assert!(LOCKOUT_A.contains(r#"so it ends a streak"#));
    assert_eq!(
        solve(&LOCKOUT_A.replace(r#"so it ends a streak"#, r#"but it does not end a streak"#)),
        None
    );
    // A number that nothing uses.
    assert!(LOCKOUT_A.contains(r#"5 minutes before the last"#));
    assert_eq!(
        solve(&LOCKOUT_A.replace(
            r#"5 minutes before the last"#,
            r#"5 minutes before the last on any of 3 keypads"#
        )),
        None
    );
    // A hypothetical.
    assert!(LOCKOUT_A.contains(r#"The answer should be written"#));
    assert_eq!(
        solve(&LOCKOUT_A.replace(
            r#"The answer should be written"#,
            r#"Suppose the limit were 9 minutes instead. The answer should be written"#
        )),
        None
    );
    // A rule about other results turned round.
    assert!(LOCKOUT_D.contains(r#"so it interrupts a run"#));
    assert_eq!(
        solve(&LOCKOUT_D.replace(
            r#"so it interrupts a run"#,
            r#"but it does not interrupt a run"#
        )),
        None
    );
    // A limit on neighbours, not on the whole run.
    assert!(LOCKOUT_E.contains(r#"the first and the last of the three are"#));
    assert_eq!(
        solve(&LOCKOUT_E.replace(
            r#"the first and the last of the three are"#,
            r#"each one and the one before it are"#
        )),
        None
    );
    // A denial removed.
    assert!(LOCKOUT_F.contains(r#"Users do not affect one another"#));
    assert_eq!(
        solve(&LOCKOUT_F.replace(
            r#"Users do not affect one another"#,
            r#"Users affect one another"#
        )),
        None
    );
}

// ---- nested ----

const NESTED_A: &str = r#"The club secretary wants the roster below as JSON. It should be one object with a key for every squad. Each squad's value is an array of objects that have exactly the two keys "member" (a string) and "shirt" (a number), sorted by shirt in ascending order. Only members whose status is registered are kept, and a squad with no members left is omitted. Nothing except the JSON should be returned.

member | squad | shirt | status
Asha | Juniors | 12 | registered
Bo | Seniors | 4 | lapsed
Cleo | Juniors | 7 | registered
Dov | Veterans | 9 | lapsed
Esi | Seniors | 21 | registered
Finn | Juniors | 3 | pending"#;

const NESTED_B: &str = r#"Please restructure the stock list underneath as JSON. Group the rows by aisle: the answer is one object, and its keys are the aisle names. For every aisle give an array of objects, each with just the keys "sku" (string) and "qty" (number). The objects in an array go from the highest qty to the lowest. Rows where the flag is discontinued are dropped, and so is any aisle that has nothing left. Reply with the JSON alone.

sku | aisle | qty | flag
K-10 | Garden | 4 | current
K-11 | Paint | 9 | discontinued
K-12 | Garden | 15 | current
K-13 | Tools | 2 | current
K-14 | Paint | 1 | discontinued
K-15 | Tools | 8 | current"#;

const NESTED_C: &str = r#"The parts list below should be turned into a JSON object keyed by bin. Under every bin there is an array, and each of its entries is an object holding two keys only, "part" (a string) and "count" (a number). Arrange every array by count, largest first. Parts with a state of scrapped are left out; bins that end up empty are left out too. Only the JSON is wanted.

part | bin | count | state
bolt | B1 | 40 | ok
nut | B2 | 12 | scrapped
washer | B1 | 75 | ok
pin | B3 | 5 | ok
clip | B3 | 9 | scrapped"#;

const NESTED_D: &str = r#"Make JSON out of this booking sheet. The top level is an object with one key per room. Each room maps to an array of objects with exactly two keys, "guest" (a string) and "nights" (a number), ordered by nights, lowest first. Ignore bookings whose status is cancelled, and omit any room with no bookings left. Give only the JSON.

guest | room | nights | status
Abe | Fern | 3 | confirmed
Bea | Moss | 2 | cancelled
Cal | Fern | 1 | confirmed
Dot | Moss | 5 | cancelled"#;

const NESTED_E: &str = r#"Convert the roster below to JSON. I want a single object in which each key is a shift, and the value under it is a list of objects. Each object has the two keys "name" (string) and "age" (number). Within every list the objects are sorted by age, oldest first. People marked as absent in the status column must be left out, and a shift left with nobody should not appear at all. Output the JSON and nothing else.

name | shift | age | status
Ana | early | 31 | present
Bo | late | 45 | absent
Cy | early | 52 | present
Di | late | 28 | absent"#;

const NESTED_F: &str = r#"Below is a list of library books. Build a JSON object with one entry per genre; under each genre put an array of objects that have exactly the keys "title" (a string) and "year" (a number), sorted by year in descending order. Books whose condition is damaged do not belong in the output, and genres without any remaining books are omitted. Return just the JSON.

title | genre | year | condition
Dune | scifi | 1965 | good
Emma | classic | 1815 | damaged
Kindred | scifi | 1979 | good
Ulysses | classic | 1922 | damaged"#;

#[test]
fn nested_reads_fresh_wordings() {
    assert_eq!(
        solve(NESTED_A).as_deref(),
        Some(
            r#"{"Juniors":[{"member":"Cleo","shirt":7},{"member":"Asha","shirt":12}],"Seniors":[{"member":"Esi","shirt":21}]}"#
        )
    );
    assert_eq!(
        solve(NESTED_B).as_deref(),
        Some(
            r#"{"Garden":[{"sku":"K-12","qty":15},{"sku":"K-10","qty":4}],"Tools":[{"sku":"K-15","qty":8},{"sku":"K-13","qty":2}]}"#
        )
    );
    assert_eq!(
        solve(NESTED_C).as_deref(),
        Some(
            r#"{"B1":[{"part":"washer","count":75},{"part":"bolt","count":40}],"B3":[{"part":"pin","count":5}]}"#
        )
    );
    assert_eq!(
        solve(NESTED_D).as_deref(),
        Some(r#"{"Fern":[{"guest":"Cal","nights":1},{"guest":"Abe","nights":3}]}"#)
    );
    assert_eq!(
        solve(NESTED_E).as_deref(),
        Some(r#"{"early":[{"name":"Cy","age":52},{"name":"Ana","age":31}]}"#)
    );
    assert_eq!(
        solve(NESTED_F).as_deref(),
        Some(r#"{"scifi":[{"title":"Kindred","year":1979},{"title":"Dune","year":1965}]}"#)
    );
}

#[test]
fn nested_declines_edited_rules() {
    // An extra rule.
    assert!(NESTED_A.contains(r#"Nothing except"#));
    assert_eq!(
        solve(&NESTED_A.replace(
            r#"Nothing except"#,
            r#"Shirt numbers above 20 are shown as 0. Nothing except"#
        )),
        None
    );
    // A changed rule word.
    assert!(NESTED_A.contains(r#"in ascending order"#));
    assert_eq!(
        solve(&NESTED_A.replace(r#"in ascending order"#, r#"in no particular order"#)),
        None
    );
    // A number that nothing uses.
    assert!(NESTED_A.contains(r#"Only members whose"#));
    assert_eq!(
        solve(&NESTED_A.replace(r#"Only members whose"#, r#"Only the first 2 members whose"#)),
        None
    );
    // A hypothetical.
    assert!(NESTED_A.contains(r#"Nothing except"#));
    assert_eq!(
        solve(&NESTED_A.replace(
            r#"Nothing except"#,
            r#"How would the result change if lapsed members were kept? Nothing except"#
        )),
        None
    );
    // A key lost from the list.
    assert!(NESTED_B.contains(r#""qty" (number)"#));
    assert_eq!(
        solve(&NESTED_B.replace(r#""qty" (number)"#, r#"(number)"#)),
        None
    );
    // A direction left half said.
    assert!(NESTED_C.contains(r#"largest first"#));
    assert_eq!(
        solve(&NESTED_C.replace(r#"largest first"#, r#"largest"#)),
        None
    );
    // A denial added to the verb.
    assert!(NESTED_E.contains(r#"must be left out"#));
    assert_eq!(
        solve(&NESTED_E.replace(r#"must be left out"#, r#"must not be left out"#)),
        None
    );
    // A denial removed.
    assert!(NESTED_F.contains(r#"do not belong in the output"#));
    assert_eq!(
        solve(&NESTED_F.replace(r#"do not belong in the output"#, r#"belong in the output"#)),
        None
    );
}

// ---- workdays ----

const WORKDAYS_A: &str = r#"A school office is counting teaching days. Each course in the table lasts from its opening date up to and including its closing date. Teaching days are the days from Monday to Thursday, apart from two closure days, 2025-03-17 and 2025-04-21. As a calendar check, 2025-03-03 was a Monday, and March has 31 days. The office wants a JSON object giving the number of teaching days for each course code.

course,opens,closes
C1,2025-03-03,2025-03-14
C2,2025-03-12,2025-03-27
C3,2025-03-28,2025-04-22"#;

const WORKDAYS_B: &str = r#"For each loan in the table, how many business days does it span? A loan covers every day from its start date to its end date, and the start and end dates both count. Only Monday to Friday are business days, and 2026-02-16 is a bank holiday, so it is not one. Note that 2026-02-02 is a Monday and that February has 28 days. Return a JSON object with the loan ids as keys and the day counts as values.

loan,start,end
L1,2026-02-02,2026-02-13
L2,2026-02-10,2026-03-03
L3,2026-02-27,2026-03-06"#;

const WORKDAYS_C: &str = r#"Count the lesson days in each term below. A term runs from its begin date to its finish date inclusive. Lesson days are Monday to Friday. The school is closed on 2027-03-08 and 2027-03-15, and those two days are not lesson days. 2027-03-01 is a Monday. Give a JSON object mapping each term code to its number of lesson days.

term,begin,finish
T1,2027-03-01,2027-03-05
T2,2027-03-04,2027-03-16"#;

const WORKDAYS_D: &str = r#"Each rota below starts on its from date and ends on its to date; count both of those days. How many shift days does each rota have? Shift days are Tuesday to Saturday, except the public holiday 2026-06-19. 2026-06-01 is a Monday. Reply with a JSON object mapping each rota to its number of shift days.

rota,from,to
A,2026-06-01,2026-06-12
B,2026-06-10,2026-06-23"#;

const WORKDAYS_E: &str = r#"For every booking in the table, count the working days between its start and its end, with both of those dates counted. Working days are Mondays to Thursdays only. The office is also shut on 2025-04-21, a holiday. For reference, 2025-04-01 is a Tuesday. Answer with a JSON object that maps booking to count.

booking,start,end
B1,2025-04-01,2025-04-10
B2,2025-04-18,2025-04-24"#;

const WORKDAYS_F: &str = r#"How many delivery days fall inside each window below? A window runs from its open date to its close date and includes both. Deliveries happen Monday to Saturday. No deliveries are made on 2025-12-25 and 2025-12-26. Note: 2025-12-22 is a Monday. Give a JSON object keyed by window with the number of delivery days.

window,open,close
W1,2025-12-22,2025-12-28
W2,2025-12-24,2025-12-31"#;

#[test]
fn workdays_reads_fresh_wordings() {
    assert_eq!(
        solve(WORKDAYS_A).as_deref(),
        Some(r#"{"C1":8,"C2":9,"C3":13}"#)
    );
    assert_eq!(
        solve(WORKDAYS_B).as_deref(),
        Some(r#"{"L1":10,"L2":15,"L3":6}"#)
    );
    assert_eq!(solve(WORKDAYS_C).as_deref(), Some(r#"{"T1":5,"T2":7}"#));
    assert_eq!(solve(WORKDAYS_D).as_deref(), Some(r#"{"A":9,"B":9}"#));
    assert_eq!(solve(WORKDAYS_E).as_deref(), Some(r#"{"B1":7,"B2":3}"#));
    assert_eq!(solve(WORKDAYS_F).as_deref(), Some(r#"{"W1":4,"W2":5}"#));
}

#[test]
fn workdays_declines_edited_rules() {
    // An extra rule.
    assert!(WORKDAYS_A.contains(r#"As a calendar check"#));
    assert_eq!(
        solve(&WORKDAYS_A.replace(
            r#"As a calendar check"#,
            r#"Half days on Thursdays count as half. As a calendar check"#
        )),
        None
    );
    // A changed rule word.
    assert!(WORKDAYS_A.contains(r#"up to and including"#));
    assert_eq!(
        solve(&WORKDAYS_A.replace(r#"up to and including"#, r#"up to but not including"#)),
        None
    );
    // A number that nothing uses.
    assert!(WORKDAYS_A.contains(r#"apart from two closure days"#));
    assert_eq!(
        solve(&WORKDAYS_A.replace(
            r#"apart from two closure days"#,
            r#"apart from 3 training days and two closure days"#
        )),
        None
    );
    // A hypothetical.
    assert!(WORKDAYS_A.contains(r#"The office wants"#));
    assert_eq!(
        solve(&WORKDAYS_A.replace(
            r#"The office wants"#,
            r#"If Fridays were teaching days too, what would the counts be? The office wants"#
        )),
        None
    );
    // A count that does not match the dates.
    assert!(WORKDAYS_C.contains(r#"those two days"#));
    assert_eq!(
        solve(&WORKDAYS_C.replace(r#"those two days"#, r#"those three days"#)),
        None
    );
    // A consequence turned round.
    assert!(WORKDAYS_B.contains(r#"so it is not one"#));
    assert_eq!(
        solve(&WORKDAYS_B.replace(r#"so it is not one"#, r#"so it is one"#)),
        None
    );
    // A denial removed.
    assert!(WORKDAYS_F.contains(r#"No deliveries are made on"#));
    assert_eq!(
        solve(&WORKDAYS_F.replace(
            r#"No deliveries are made on"#,
            r#"Deliveries are also made on"#
        )),
        None
    );
}

// ---- rename ----

const RENAME_A: &str = r#"The photo desk is tidying its uploads. Each file is to be renamed in these steps:
1. A file name begins with a date in the form YYYY_MM_DD; it becomes DD.MM.YYYY.
2. Any version tag, a number in curly braces like {3}, is removed along with the space before it.
3. All letters are made upper case, extension included.
4. Between the date and the extension, each space or hyphen is replaced by an underscore.
5. The date and the remainder are joined by a single hyphen.
Example: 2023_04_09 beach-day {2}.jpg becomes 09.04.2023-BEACH_DAY.JPG
The desk wants a JSON array of the new names, from the earliest date to the latest.

2024_11_02 team photo {1}.png
2023_01_15 Harbour-at dusk.JPEG
2024_02_29 award night-final {12}.Tif"#;

const RENAME_B: &str = r#"The lab's instrument exports have to be renamed. Apply these steps to every file name:
1. The name starts with a date written as DD.MM.YYYY; write it as YYYY-MM-DD instead.
2. Take out any run counter, which is a number in parentheses like (3), and the space in front of it.
3. Convert the whole name to lower case, extension too.
4. Replace every space in the part between the date and the extension with a hyphen.
5. Use one underscore to join the date to the rest.
For example, 05.03.2022 Mass Spec (2).CSV becomes 2022-03-05_mass-spec.csv
Return the new names as a JSON array, newest date first.

14.06.2025 Blank Run (1).CSV
02.01.2025 Calib Curve.XLSX
30.11.2025 pH Log (10).Txt"#;

const RENAME_C: &str = r#"Tidy up the names of these voice memos as follows.
1. Each name begins with a date in the form MM-DD-YYYY, which is changed to YYYY.MM.DD.
2. A take number in square brackets, for example [4], is removed along with the space before it.
3. The whole name, extension included, is put in lower case.
4. Spaces between the date and the extension become underscores.
5. A single hyphen goes between the date and the rest.
Example: 03-15-2024 Band Practice [2].M4A becomes 2024.03.15-band_practice.m4a
Reply with a JSON array of the new names, earliest date first.

12-01-2025 Intro Riff [1].WAV
02-20-2025 Drum Loop.Mp3"#;

const RENAME_D: &str = r#"Rename the scans below.
1. The date at the start of each name is in DD_MM_YYYY form; change it to YYYYMMDD.
2. Strip any page marker, i.e. a number in angle brackets such as <3>, together with the space before it.
3. Put everything in lower case, the extension as well.
4. Turn each space in the part between the date and the extension into a dot.
5. Join the date and the rest with a single underscore.
Example: 09_10_2023 Tax Form <1>.PDF becomes 20231009_tax.form.pdf
Reply with a JSON array of the new names, oldest date first.

21_03_2024 Bank Letter <2>.PDF
05_03_2024 Gas Bill.Png"#;

const RENAME_E: &str = r#"These photo files need new names. Apply the rules in order.
1. Each name begins with a date written MM-DD-YYYY. Rewrite it as YYYY_MM_DD.
2. A version tag - a number inside curly braces, for instance {2} - is deleted, along with the space in front of it.
3. Every letter becomes upper case, including the extension.
4. Spaces in the part between the date and the extension become hyphens.
5. A single underscore joins the date to the rest.
Example: 03-09-2024 Beach Day {1}.jpg becomes 2024_03_09_BEACH-DAY.JPG
Give the new names as a JSON array, in the order the files are listed.

12-25-2023 Family Dinner.png
07-04-2024 Fire Works {3}.Jpeg"#;

const RENAME_F: &str = r#"Clean up these report names. Steps:
1. The date at the front is YYYY.MM.DD; make it DD-MM-YYYY.
2. Drop any revision marker (a number in square brackets like [2]) and the space before it.
3. Lowercase everything, the extension too.
4. Replace each space between the date and the extension with an underscore.
5. Put a single hyphen between the date and the rest.
Example: 2024.01.05 Sales Report [3].XLSX becomes 05-01-2024-sales_report.xlsx
List the new names in a JSON array, newest date first.

2023.11.30 Audit Notes.DOCX
2024.02.14 Budget Plan [1].Pdf"#;

#[test]
fn rename_reads_fresh_wordings() {
    assert_eq!(
        solve(RENAME_A).as_deref(),
        Some(
            r#"["15.01.2023-HARBOUR_AT_DUSK.JPEG","29.02.2024-AWARD_NIGHT_FINAL.TIF","02.11.2024-TEAM_PHOTO.PNG"]"#
        )
    );
    assert_eq!(
        solve(RENAME_B).as_deref(),
        Some(
            r#"["2025-11-30_ph-log.txt","2025-06-14_blank-run.csv","2025-01-02_calib-curve.xlsx"]"#
        )
    );
    assert_eq!(
        solve(RENAME_C).as_deref(),
        Some(r#"["2025.02.20-drum_loop.mp3","2025.12.01-intro_riff.wav"]"#)
    );
    assert_eq!(
        solve(RENAME_D).as_deref(),
        Some(r#"["20240305_gas.bill.png","20240321_bank.letter.pdf"]"#)
    );
    assert_eq!(
        solve(RENAME_E).as_deref(),
        Some(r#"["2023_12_25_FAMILY-DINNER.PNG","2024_07_04_FIRE-WORKS.JPEG"]"#)
    );
    assert_eq!(
        solve(RENAME_F).as_deref(),
        Some(r#"["14-02-2024-budget_plan.pdf","30-11-2023-audit_notes.docx"]"#)
    );
}

#[test]
fn rename_declines_edited_rules() {
    // An extra step.
    assert!(RENAME_A.contains(
        r#"
Example:"#
    ));
    assert_eq!(
        solve(&RENAME_A.replace(
            r#"
Example:"#,
            r#"
6. Drop the year from the date.
Example:"#
        )),
        None
    );
    // A changed rule word.
    assert!(RENAME_A.contains(r#"is removed along with the space before it"#));
    assert_eq!(
        solve(&RENAME_A.replace(
            r#"is removed along with the space before it"#,
            r#"is kept but moved to the front"#
        )),
        None
    );
    // A condition on a step.
    assert!(RENAME_A.contains(r#"joined by a single hyphen"#));
    assert_eq!(
        solve(&RENAME_A.replace(
            r#"joined by a single hyphen"#,
            r#"joined by a single hyphen unless the name has more than 20 characters"#
        )),
        None
    );
    // A hypothetical.
    assert!(RENAME_A.contains(r#"The desk wants"#));
    assert_eq!(
        solve(&RENAME_A.replace(
            r#"The desk wants"#,
            r#"Imagine step 3 were skipped. The desk wants"#
        )),
        None
    );
    // Two marks run together.
    assert!(RENAME_A.contains(r#"each space or hyphen is replaced"#));
    assert_eq!(
        solve(&RENAME_A.replace(
            r#"each space or hyphen is replaced"#,
            r#"each space hyphen is replaced"#
        )),
        None
    );
}

// ---- notice ----

const NOTICE_A: &str = r#"The gym's front desk needs a reminder for the member on the list whose locker fee has been unpaid for the most days, counting up to 2025-06-30. Days unpaid means 2025-06-30 minus the fee date. The template is below and only the completed text should be returned:

{first name}, your locker fee fell due on {fee date} and has been unpaid for {days} days. Penalty to date: ${penalty}

The fee date is to be shown as day, full month name, year, e.g. 7 January 2024. The penalty is $0.50 per day unpaid for Gold members and $0.75 per day unpaid for Basic members, to a maximum of $20.00, always with two decimals.

member | tier | fee date
Yusuf Okoro | Gold | 2025-05-12
Marta Lindqvist | Basic | 2025-06-02
Dai Evans | Basic | 2025-05-28"#;

const NOTICE_B: &str = r#"A boat-hire shop wants to chase the customer in the table below whose boat is the most overdue on 2026-07-10. The days overdue are counted as 2026-07-10 minus the due date. Use the following template, filled in, as the whole reply:

Hello {first name}, your {boat} should have been back on {due date}; that is {days} days ago. You currently owe ${fee}

Dates are written month name first, then the day and the year, as in March 4 2025. The fee is $1.50 for every day overdue, up to a maximum of $30.00, and is shown to two decimal places.

customer | boat | due
Hanne Vik | kayak | 2026-07-01
Otis Brandt | paddleboard | 2026-06-18
Lucia Ferri | canoe | 2026-06-25"#;

const NOTICE_C: &str = r#"Write a payment reminder to the tenant below whose rent has been outstanding the longest; today is 2027-02-10. Days outstanding is 2027-02-10 minus the rent date. Reply with only this template, completed:

{name}: rent due {rent date} is now {days} days outstanding. Surcharge: ${surcharge}

The rent date is written as day, full month name, year (for example 9 June 2026). The surcharge is $2.00 per day outstanding and is always shown with two decimals.

tenant | rent date
Aiko Mori | 2027-01-20
Ben Okafor | 2027-01-05
Cara Diaz | 2027-02-01"#;

const NOTICE_D: &str = r#"Prepare a reminder for the renter in the table who is the most days overdue as of 2025-09-10. Days overdue = 2025-09-10 minus the due date. Fill in the template below and return just the filled-in text:

{name}, the {tool} was due {due date} ({days} days ago). Fee: ${fee}

Show the due date as full month name, day, comma, year, e.g. May 5, 2024. The fee is $0.80 per day overdue, capped at $15.00, shown with two decimals.

renter | tool | due
Mo Salah | drill | 2025-09-01
Jo Park | ladder | 2025-08-20"#;

const NOTICE_E: &str = r#"Write a late-return message for the member in the table with the greatest number of days late on 2026-03-20, where days late = 2026-03-20 minus the due date. Complete this template and send back only the completed text:

Dear {member}, "{book}" was due on {due date}. It is now {days} days late and the fine is ${fine}.

The due date should read like 5 January 2026 (day, month name in full, year). Fines are $0.25 per day late, never more than $10.00, and always have two decimal places.

member | book | due
Ines Cruz | Dune | 2026-02-01
Raj Patel | Emma | 2026-03-01"#;

const NOTICE_F: &str = r#"Using the table, prepare a reminder for the tenant whose rent has been unpaid for the longest time as of 2025-05-15. The number of days unpaid is 2025-05-15 minus the due date. Return the template below with every placeholder filled in, and nothing else:

{tenant}: your rent was due on {due date}, {days} days ago. Late fee: ${fee}

Write the due date as month name, day, year - for example April 3, 2025. The late fee is $2.00 for each day unpaid, capped at $50.00, shown with two decimals.

tenant | flat | due
Omar Haddad | 2B | 2025-05-01
Lena Fischer | 4A | 2025-04-10"#;

#[test]
fn notice_reads_fresh_wordings() {
    assert_eq!(
        solve(NOTICE_A).as_deref(),
        Some(
            r#"Yusuf, your locker fee fell due on 12 May 2025 and has been unpaid for 49 days. Penalty to date: $20.00"#
        )
    );
    assert_eq!(
        solve(NOTICE_B).as_deref(),
        Some(
            r#"Hello Otis, your paddleboard should have been back on June 18 2026; that is 22 days ago. You currently owe $30.00"#
        )
    );
    assert_eq!(
        solve(NOTICE_C).as_deref(),
        Some(
            r#"Ben Okafor: rent due 5 January 2027 is now 36 days outstanding. Surcharge: $72.00"#
        )
    );
    assert_eq!(
        solve(NOTICE_D).as_deref(),
        Some(r#"Jo Park, the ladder was due August 20, 2025 (21 days ago). Fee: $15.00"#)
    );
    assert_eq!(
        solve(NOTICE_E).as_deref(),
        Some(
            r#"Dear Ines Cruz, "Dune" was due on 1 February 2026. It is now 47 days late and the fine is $10.00."#
        )
    );
    assert_eq!(
        solve(NOTICE_F).as_deref(),
        Some(r#"Lena Fischer: your rent was due on April 10, 2025, 35 days ago. Late fee: $50.00"#)
    );
}

#[test]
fn notice_declines_edited_rules() {
    // An extra rule.
    assert!(NOTICE_A.contains(r#"The fee date is to be shown"#));
    assert_eq!(
        solve(&NOTICE_A.replace(
            r#"The fee date is to be shown"#,
            r#"Members who joined before 2020 are exempt. The fee date is to be shown"#
        )),
        None
    );
    // A changed rule word.
    assert!(NOTICE_A.contains(r#"for the most days"#));
    assert_eq!(
        solve(&NOTICE_A.replace(r#"for the most days"#, r#"for the fewest days"#)),
        None
    );
    // A number that nothing uses.
    assert!(NOTICE_A.contains(r#"to a maximum of $20.00"#));
    assert_eq!(
        solve(&NOTICE_A.replace(
            r#"to a maximum of $20.00"#,
            r#"to a maximum of $20.00 plus a flat $3.00 handling fee"#
        )),
        None
    );
    // A hypothetical.
    assert!(NOTICE_A.contains(r#"The template is below"#));
    assert_eq!(
        solve(&NOTICE_A.replace(
            r#"The template is below"#,
            r#"Suppose today were a week later. The template is below"#
        )),
        None
    );
    // An order that the example contradicts.
    assert!(NOTICE_B.contains(r#"month name first"#));
    assert_eq!(
        solve(&NOTICE_B.replace(r#"month name first"#, r#"month name last"#)),
        None
    );
    // A superlative turned round.
    assert!(NOTICE_D.contains(r#"the most days overdue"#));
    assert_eq!(
        solve(&NOTICE_D.replace(r#"the most days overdue"#, r#"the fewest days overdue"#)),
        None
    );
    // A cap turned into a floor.
    assert!(NOTICE_E.contains(r#"never more than $10.00"#));
    assert_eq!(
        solve(&NOTICE_E.replace(r#"never more than $10.00"#, r#"never less than $10.00"#)),
        None
    );
}

// ---- bracket ----

const BRACKET_A: &str = r#"Four chess players are seeded 1 to 4 for a small knockout. In the semi-finals seed 1 meets seed 4 and seed 2 meets seed 3; the two winners then play the final. The table gives each player's score in every round reached, and in any match the lower score wins. Should the scores be level, the player with the larger seed number advances. The organiser asks who wins the tournament and who loses the final, answered as Champion/Runner-up.

seed | player | semi | final
1 | Idris | 31 | 28
2 | Petra | 40 | 35
3 | Soren | 40 | 22
4 | Uma | 29 | 28"#;

const BRACKET_B: &str = r#"A quiz cup has eight teams, seeded 1 to 8. In the quarter-finals seed 1 plays seed 8, seed 4 plays seed 5, seed 2 plays seed 7 and seed 3 plays seed 6. The first semi-final is between the winner of 1 v 8 and the winner of 4 v 5, and the second is between the winner of 2 v 7 and the winner of 3 v 6; the final is between the two semi-final winners. The table lists every team's score in each round it plays. The team with the higher score wins a match, and if the scores are level the team with the lower seed number goes through. Which team wins the cup? Reply with the team name only.

seed | team | quarter | semi | final
1 | Aces | 10 | 12 | 9
2 | Bolts | 8 | 11 | 14
3 | Colts | 7 | 9 | 0
4 | Dukes | 11 | 12 | 13
5 | Eels | 11 | 0 | 0
6 | Foxes | 9 | 10 | 11
7 | Gulls | 6 | 0 | 0
8 | Hawks | 3 | 0 | 0"#;

const BRACKET_C: &str = r#"Four archers are seeded 1 to 4. Semi-finals: seed 1 v seed 4 and seed 2 v seed 3; the winners of the semi-finals meet in the final. The table gives the points each archer scores in each round reached. In each match the higher score wins; if two scores are equal, the archer with the higher seed number goes through. Who wins the tournament, and who is runner-up? Reply as Winner / Runner-up.

seed | archer | semi | final
1 | Ines | 55 | 50
2 | Jarrah | 58 | 61
3 | Kaito | 58 | 60
4 | Liv | 49 | 0"#;

const BRACKET_D: &str = r#"Four curling rinks, seeded 1 to 4, play a knockout: seed 1 against seed 4 and seed 2 against seed 3 in the semi-finals, then the two winners in the final. The table lists each rink's score in every round it reaches. The higher score wins a game; on equal scores the rink with the smaller seed number wins. Who wins the knockout and who loses the final? Answer as Champion/Runner-up.

seed | rink | semi | final
1 | Arran | 6 | 4
2 | Bute | 5 | 7
3 | Coll | 5 | 0
4 | Dura | 3 | 0"#;

const BRACKET_E: &str = r#"A darts knockout has four players, seeded 1 to 4. In the semi-finals seed 1 meets seed 4 and seed 2 meets seed 3; the final is between the two semi-final winners. The table shows the legs won by each player in each round played. More legs wins the match. If the legs are level, the better (lower-numbered) seed advances. Name the champion and the beaten finalist, written as champion, runner-up.

seed | player | semi-final | final
1 | Kay | 3 | 2
2 | Lee | 4 | 5
3 | Moe | 4 | -
4 | Nat | 1 | -"#;

const BRACKET_F: &str = r#"Six chess players are seeded 1 to 6 for a knockout. Seeds 1 and 2 get a bye in round one, where seed 3 plays seed 6 and seed 4 plays seed 5. In the semi-finals seed 1 plays the winner of 4 v 5 and seed 2 plays the winner of 3 v 6. The semi-final winners meet in the final. The table lists each player's score in each round they play. The higher score wins; if scores are equal, the player with the lower seed number goes through. Who wins the tournament, and who is runner-up? Reply as: winner, runner-up.

seed | player | round one | semi-final | final
1 | Ada | - | 2 | 1
2 | Bob | - | 3 | 3
3 | Cat | 4 | 3 | -
4 | Dan | 2 | - | -
5 | Eve | 5 | 1 | -
6 | Fay | 4 | - | -"#;

#[test]
fn bracket_reads_fresh_wordings() {
    assert_eq!(solve(BRACKET_A).as_deref(), Some(r#"Soren/Uma"#));
    assert_eq!(solve(BRACKET_B).as_deref(), Some(r#"Bolts"#));
    assert_eq!(solve(BRACKET_C).as_deref(), Some(r#"Kaito / Ines"#));
    assert_eq!(solve(BRACKET_D).as_deref(), Some(r#"Bute/Arran"#));
    assert_eq!(solve(BRACKET_E).as_deref(), Some(r#"Lee, Kay"#));
    assert_eq!(solve(BRACKET_F).as_deref(), Some(r#"Bob, Ada"#));
}

#[test]
fn bracket_declines_edited_rules() {
    // An extra rule.
    assert!(BRACKET_A.contains(r#"The organiser asks"#));
    assert_eq!(
        solve(&BRACKET_A.replace(
            r#"The organiser asks"#,
            r#"A player who scores under 25 is disqualified. The organiser asks"#
        )),
        None
    );
    // A changed rule word.
    assert!(BRACKET_A.contains(r#"the lower score wins"#));
    assert_eq!(
        solve(&BRACKET_A.replace(r#"the lower score wins"#, r#"the better score wins"#)),
        None
    );
    // A number that nothing uses.
    assert!(BRACKET_A.contains(r#"are seeded 1 to 4"#));
    assert_eq!(
        solve(&BRACKET_A.replace(r#"are seeded 1 to 4"#, r#"are seeded 1 to 4 in 2 pools"#)),
        None
    );
    // A hypothetical.
    assert!(BRACKET_A.contains(r#"The organiser asks"#));
    assert_eq!(
        solve(&BRACKET_A.replace(
            r#"The organiser asks"#,
            r#"Had seed 4 withdrawn, seed 1 would get a bye. The organiser asks"#
        )),
        None
    );
    // A tie rule turned round.
    assert!(BRACKET_D.contains(r#"the rink with the smaller seed number wins"#));
    assert_eq!(
        solve(&BRACKET_D.replace(
            r#"the rink with the smaller seed number wins"#,
            r#"the rink with the smaller seed number loses"#
        )),
        None
    );
    // An aside that contradicts its word.
    assert!(BRACKET_E.contains(r#"the better (lower-numbered) seed"#));
    assert_eq!(
        solve(&BRACKET_E.replace(
            r#"the better (lower-numbered) seed"#,
            r#"the better (higher-numbered) seed"#
        )),
        None
    );
}

// ---- league ----

const LEAGUE_A: &str = r#"The table of a four-team netball league is needed from the results listed. Teams get 2 points for a win and 1 for a draw; a loss brings nothing. In addition, a side that wins by 10 or more goals receives 1 bonus point. Teams are ranked by points, then goal difference (goals scored minus goals conceded), then goals scored. Each line has the home team, home goals-away goals, then the away team. The answer should be a JSON array of [team, points] pairs, leaders first.

Comets 31-20 Jets
Sparks 18-18 Flames
Jets 25-24 Sparks
Flames 12-30 Comets
Comets 22-23 Sparks
Jets 27-19 Flames"#;

const LEAGUE_B: &str = r#"Here are the results of a three-team hockey league; the standings are wanted. Three points are awarded for a win, one for a draw and nothing for a defeat. Also, a team that loses by a single goal gets a bonus point. Sort the standings by points; if teams are level, the one with more goals scored comes first, and after that names go in alphabetical order. A result line is written home team, home goals-away goals, away team. Reply with a JSON array in which each element is [team, points], best team first.

Larks 2-1 Finches
Swifts 0-0 Larks
Finches 3-1 Swifts
Larks 1-4 Swifts
Finches 2-2 Larks
Swifts 1-2 Finches"#;

const LEAGUE_C: &str = r#"These are the results of a three-team futsal league. Each line shows the home team, then home goals-away goals, then the away team. A win is worth 3 points and a draw is worth 1; a defeat is worth nothing. Order the table by points, then by goal difference (goals scored minus goals conceded). Reply with a JSON array of [team, points] pairs, top team first.

Reds 2-0 Blues
Blues 1-1 Greens
Greens 0-3 Reds
Blues 2-1 Reds"#;

const LEAGUE_D: &str = r#"Compile the league table from these scores. Wins are worth 3 points, draws 1 and losses 0. Teams are ordered by points and then by goals scored. Each line is home team, home goals-away goals, away team. Reply with a JSON array of [team, points] pairs from first place to last.

Elms 1-0 Oaks
Oaks 2-2 Yews
Yews 0-1 Elms
Oaks 3-0 Elms"#;

const LEAGUE_E: &str = r#"Four clubs played the matches listed below. Points: 2 for a win, 1 for a draw, none for a defeat. Rank the clubs by points; where points are equal the club with the better goal difference is placed higher, and if that is equal too, the club that scored more goals. Each line gives home club, score (home-away), away club. Return a JSON list of [club, points], best first.

Ash 2-1 Elm
Oak 0-0 Fir
Elm 3-0 Oak
Fir 1-2 Ash
Ash 1-1 Oak
Elm 2-2 Fir"#;

const LEAGUE_F: &str = r#"Work out the standings for this three-team league. A win is worth 3 points and a draw 1 point; a defeat earns nothing. A team also gets 1 bonus point for scoring 3 or more goals in a match. Sort by points, then goal difference, then goals scored. Results are written as home team, home goals-away goals, away team. Reply with a JSON array of [team, points] pairs, highest first.

Kites 3-1 Owls
Owls 2-2 Rooks
Rooks 0-1 Kites
Kites 0-3 Owls"#;

#[test]
fn league_reads_fresh_wordings() {
    assert_eq!(
        solve(LEAGUE_A).as_deref(),
        Some(r#"[["Comets",6],["Jets",4],["Sparks",3],["Flames",1]]"#)
    );
    assert_eq!(
        solve(LEAGUE_B).as_deref(),
        Some(r#"[["Finches",8],["Swifts",5],["Larks",5]]"#)
    );
    assert_eq!(
        solve(LEAGUE_C).as_deref(),
        Some(r#"[["Reds",6],["Blues",4],["Greens",1]]"#)
    );
    assert_eq!(
        solve(LEAGUE_D).as_deref(),
        Some(r#"[["Elms",6],["Oaks",4],["Yews",1]]"#)
    );
    assert_eq!(
        solve(LEAGUE_E).as_deref(),
        Some(r#"[["Ash",5],["Elm",3],["Fir",2],["Oak",2]]"#)
    );
    assert_eq!(
        solve(LEAGUE_F).as_deref(),
        Some(r#"[["Kites",7],["Owls",5],["Rooks",1]]"#)
    );
}

#[test]
fn league_declines_edited_rules() {
    // An extra rule.
    assert!(LEAGUE_A.contains(r#"Teams are ranked"#));
    assert_eq!(
        solve(&LEAGUE_A.replace(
            r#"Teams are ranked"#,
            r#"A team that fields an ineligible player loses 3 points. Teams are ranked"#
        )),
        None
    );
    // A changed rule word.
    assert!(LEAGUE_A.contains(r#"then goals scored"#));
    assert_eq!(
        solve(&LEAGUE_A.replace(r#"then goals scored"#, r#"then fewest goals scored"#)),
        None
    );
    // A number that nothing uses.
    assert!(LEAGUE_A.contains(r#"receives 1 bonus point"#));
    assert_eq!(
        solve(&LEAGUE_A.replace(
            r#"receives 1 bonus point"#,
            r#"receives 1 bonus point up to a limit of 2 per season"#
        )),
        None
    );
    // A hypothetical.
    assert!(LEAGUE_A.contains(r#"The answer should be"#));
    assert_eq!(
        solve(&LEAGUE_A.replace(
            r#"The answer should be"#,
            r#"What if a win were worth 3 points? The answer should be"#
        )),
        None
    );
    // A ranking key cut short.
    assert!(LEAGUE_B.contains(r#"more goals scored"#));
    assert_eq!(
        solve(&LEAGUE_B.replace(r#"more goals scored"#, r#"more scored"#)),
        None
    );
    // A ranking key turned round.
    assert!(LEAGUE_D.contains(r#"then by goals scored"#));
    assert_eq!(
        solve(&LEAGUE_D.replace(r#"then by goals scored"#, r#"then by fewest goals scored"#)),
        None
    );
    // A ranking key turned round.
    assert!(LEAGUE_E.contains(r#"the club that scored more goals"#));
    assert_eq!(
        solve(&LEAGUE_E.replace(
            r#"the club that scored more goals"#,
            r#"the club that scored fewer goals"#
        )),
        None
    );
    // A different feat.
    assert!(LEAGUE_F.contains(r#"for scoring 3 or more goals"#));
    assert_eq!(
        solve(&LEAGUE_F.replace(
            r#"for scoring 3 or more goals"#,
            r#"for conceding 3 or more goals"#
        )),
        None
    );
}

// ---- expenses ----

const EXPENSES_A: &str = r#"Four housemates (Wanjiru, Pavel, Odile and Hemi) kept a list of shared bills. A line gives the payer, the amount in dollars and the people among whom the bill is split equally; "house" means all four. A payer is counted in the split only when named in it. The balance of each housemate is what they paid minus their shares of the bills. The answer should be a JSON object with each of the four names and that balance as a number; positive means the others owe them, negative means they owe.

payer | amount | split
Wanjiru | 120 | house
Pavel | 45 | Pavel, Odile, Hemi
Odile | 64 | Wanjiru, Hemi
Hemi | 30 | house
Pavel | 18 | Wanjiru, Odile"#;

const EXPENSES_B: &str = r#"Rue, Sol and Tam went on a road trip and logged what they spent. Every row has the person who paid, the dollars paid, and the people sharing that cost in equal shares. If the payer's name is not among the sharers, the payer takes no share of it. "all" means all three of them. What is each traveller's net balance, meaning the amount paid minus that traveller's shares? Return a JSON object from name to balance as a number; a positive balance means the traveller is owed money, a negative one that the traveller owes.

paid by | dollars | shared by
Rue | 90 | all
Sol | 30 | Rue, Tam
Tam | 12 | Sol, Tam"#;

const EXPENSES_C: &str = r#"Three flatmates, Ada, Bix and Cy, are settling up. Each row lists who paid, the amount in dollars and who shares it; shares are always equal. A payer who is not listed among the sharers does not share that cost. "all" means all three. Each flatmate's net is the total paid minus the total of that flatmate's shares. Reply with a JSON object mapping each of the three names to the net as a number (positive: the others owe them; negative: they owe).

payer | amount | shared by
Ada | 60 | all
Bix | 30 | Ada, Cy
Cy | 9 | all"#;

const EXPENSES_D: &str = r#"Ivy, Jun and Kofi shared some costs on holiday. In each line: who paid | amount in dollars | who the cost is split between, in equal parts. The payer shares a cost only if listed among them. "everyone" means all three. Work out the net position of each person, the total they paid minus the total of their shares. Reply with a JSON object mapping each name to that net amount as a number.

paid by | amount | split between
Ivy | 90 | everyone
Jun | 40 | Ivy, Kofi"#;

const EXPENSES_E: &str = r#"Mia, Noor, Otto and Pia ran a stall together and each paid for some supplies. The table lists the payer, the cost in dollars and the people the cost is shared by; every share of a cost is the same size. Someone who paid but is not named in the last column carries none of that cost. "all" stands for the four of them. For each person, give paid minus owed (so a positive figure means the others owe that person). Answer as a JSON object, name to number.

payer | cost | shared by
Mia | 80 | all
Noor | 30 | Mia, Otto
Otto | 12 | Otto, Pia, Noor"#;

const EXPENSES_F: &str = r#"Three roommates - Ali, Bea and Cho - keep a list of shared purchases. Each line has the buyer, the price in dollars, and who the purchase is for; the price is divided evenly among those people. The buyer takes a share only when the buyer's name is on that list. "everyone" means all three roommates. Calculate each roommate's balance as amount paid minus amount owed. Give the answer as a JSON object from name to balance, as numbers.

buyer | price | for
Ali | 60 | everyone
Bea | 30 | Ali, Cho
Cho | 9 | Bea"#;

#[test]
fn expenses_reads_fresh_wordings() {
    assert_eq!(
        solve(EXPENSES_A).as_deref(),
        Some(r#"{"Wanjiru":41.5,"Pavel":10.5,"Odile":2.5,"Hemi":-54.5}"#)
    );
    assert_eq!(
        solve(EXPENSES_B).as_deref(),
        Some(r#"{"Rue":45,"Sol":-6,"Tam":-39}"#)
    );
    assert_eq!(
        solve(EXPENSES_C).as_deref(),
        Some(r#"{"Ada":22,"Bix":7,"Cy":-29}"#)
    );
    assert_eq!(
        solve(EXPENSES_D).as_deref(),
        Some(r#"{"Ivy":40,"Jun":10,"Kofi":-50}"#)
    );
    assert_eq!(
        solve(EXPENSES_E).as_deref(),
        Some(r#"{"Mia":45,"Noor":6,"Otto":-27,"Pia":-24}"#)
    );
    assert_eq!(
        solve(EXPENSES_F).as_deref(),
        Some(r#"{"Ali":25,"Bea":1,"Cho":-26}"#)
    );
}

#[test]
fn expenses_declines_edited_rules() {
    // An extra rule.
    assert!(EXPENSES_A.contains(r#"The balance of each"#));
    assert_eq!(
        solve(&EXPENSES_A.replace(
            r#"The balance of each"#,
            r#"Bills over 100 dollars are split by income instead. The balance of each"#
        )),
        None
    );
    // A changed rule word.
    assert!(EXPENSES_A.contains(r#"is split equally"#));
    assert_eq!(
        solve(&EXPENSES_A.replace(r#"is split equally"#, r#"is split unequally"#)),
        None
    );
    // A number that nothing uses.
    assert!(EXPENSES_A.contains(r#""house" means all four"#));
    assert_eq!(
        solve(&EXPENSES_A.replace(
            r#""house" means all four"#,
            r#""house" means all four plus 2 guests"#
        )),
        None
    );
    // A hypothetical.
    assert!(EXPENSES_A.contains(r#"The answer should be"#));
    assert_eq!(
        solve(&EXPENSES_A.replace(
            r#"The answer should be"#,
            r#"Assume Hemi had paid nothing. The answer should be"#
        )),
        None
    );
    // The balance defined the other way.
    assert!(EXPENSES_D.contains(r#"the total they paid minus the total of their shares"#));
    assert_eq!(
        solve(&EXPENSES_D.replace(
            r#"the total they paid minus the total of their shares"#,
            r#"the total of their shares minus the total they paid"#
        )),
        None
    );
    // A changed rule word.
    assert!(EXPENSES_E.contains(r#"carries none of that cost"#));
    assert_eq!(
        solve(&EXPENSES_E.replace(
            r#"carries none of that cost"#,
            r#"carries half of that cost"#
        )),
        None
    );
    // A changed rule word.
    assert!(EXPENSES_F.contains(r#"only when"#));
    assert_eq!(
        solve(&EXPENSES_F.replace(r#"only when"#, r#"even when"#)),
        None
    );
}

// ---- payroll ----

const PAYROLL_A: &str = r#"The cafe manager is working out the week's gross pay. A shift's length is the finish time minus the start time. Shifts over 4 hours have a 20-minute unpaid break taken off; a shift of 4 hours or less has nothing taken off. From Monday to Friday the first 6 paid hours of a shift are paid at the normal hourly rate and paid hours beyond 6 at 1.25 times the rate. On Saturday and Sunday every paid hour is paid at double the normal rate. Hourly rates: Leoni $15.00, Tariq $22.50. The manager wants a JSON object of each worker's gross pay for the week in dollars, as numbers.

worker,day,start,finish
Leoni,Mon,07:00,11:00
Leoni,Tue,07:00,14:20
Leoni,Sat,08:00,12:30
Tariq,Wed,12:00,19:00
Tariq,Sun,09:00,12:00
Tariq,Fri,06:00,09:40"#;

const PAYROLL_B: &str = r#"What did each member of the kitchen staff earn, gross, this week? The time worked on a shift is the end time minus the start time. A 60-minute unpaid break is deducted from every shift that runs for more than 5 hours. From Monday to Sunday, the first 8 paid hours of a shift are paid at the normal rate, and paid hours beyond 8 are paid at time and a half. The hourly rates are: Noor $20.00, Emeka $18.00. Answer with a JSON object that gives each person's gross pay in dollars as a number.

staff,day,start,end
Noor,Mon,08:00,17:00
Noor,Thu,08:00,12:00
Emeka,Tue,10:00,21:30
Emeka,Sat,09:00,15:00"#;

const PAYROLL_C: &str = r#"Work out each courier's gross pay for the week from the shifts below. Hours on a shift are the out time minus the in time. Shifts longer than 6 hours have 30 minutes deducted as an unpaid break. On weekdays the first 8 paid hours of a shift are paid at the normal hourly rate and paid hours beyond 8 are paid at 1.5 times the rate. On Saturday and Sunday every paid hour is paid at twice the normal rate. Hourly rates: Pia $10.00, Raj $12.00. Reply with a JSON object mapping each courier to gross pay in dollars, as a number.

courier,day,in,out
Pia,Mon,08:00,18:30
Pia,Sat,09:00,13:00
Raj,Fri,07:00,13:00
Raj,Sun,10:00,17:00"#;

const PAYROLL_D: &str = r#"Compute weekly gross pay per driver. Hours worked on a shift is clock-out minus clock-in. If a shift is longer than 5 hours, take off an unpaid 30-minute break. On Monday to Friday every paid hour earns the normal rate. On Saturday and Sunday every paid hour earns 1.5 times the normal rate. Hourly rates: Uma $20.00, Vik $16.00. Reply with a JSON object mapping each driver to gross pay in dollars, as numbers.

driver,day,in,out
Uma,Mon,09:00,15:30
Uma,Sat,10:00,14:00
Vik,Sun,08:00,14:30"#;

const PAYROLL_E: &str = r#"Find each cleaner's gross pay for the week. A shift's hours are its finish time minus its start time. Any shift of more than 6 hours has a 30-minute unpaid break removed; shorter shifts have none. Weekday hours (Monday to Friday) are paid at the base rate. Weekend hours (Saturday and Sunday) are paid at double the base rate. Base rates per hour: Gus $15.00, Hal $22.00. Give a JSON object mapping each cleaner to their pay in dollars as a number.

cleaner,day,start,finish
Gus,Tue,08:00,15:00
Gus,Sun,09:00,12:00
Hal,Fri,10:00,16:00
Hal,Sat,07:00,14:30"#;

const PAYROLL_F: &str = r#"Calculate gross weekly pay for each guard. Time worked on a shift is the end time minus the start time. Shifts longer than 5 hours include an unpaid 30-minute break, which is deducted. Monday to Friday: the first 8 paid hours of a shift are paid at the normal rate and any paid hours beyond 8 at 1.5 times the normal rate. Saturday and Sunday: all paid hours are paid at twice the normal rate. Hourly rates: Ian $18.00, Joy $24.00. Reply with a JSON object mapping each guard to gross pay in dollars, as numbers.

guard,day,start,end
Ian,Mon,08:00,18:30
Ian,Sun,10:00,14:00
Joy,Wed,09:00,14:00
Joy,Sat,08:00,15:30"#;

#[test]
fn payroll_reads_fresh_wordings() {
    assert_eq!(
        solve(PAYROLL_A).as_deref(),
        Some(r#"{"Leoni":293.75,"Tariq":371.25}"#)
    );
    assert_eq!(
        solve(PAYROLL_B).as_deref(),
        Some(r#"{"Noor":240,"Emeka":301.5}"#)
    );
    assert_eq!(
        solve(PAYROLL_C).as_deref(),
        Some(r#"{"Pia":190,"Raj":228}"#)
    );
    assert_eq!(
        solve(PAYROLL_D).as_deref(),
        Some(r#"{"Uma":240,"Vik":144}"#)
    );
    assert_eq!(
        solve(PAYROLL_E).as_deref(),
        Some(r#"{"Gus":187.5,"Hal":440}"#)
    );
    assert_eq!(
        solve(PAYROLL_F).as_deref(),
        Some(r#"{"Ian":342,"Joy":456}"#)
    );
}

#[test]
fn payroll_declines_edited_rules() {
    // An extra rule.
    assert!(PAYROLL_A.contains(r#"Hourly rates:"#));
    assert_eq!(
        solve(&PAYROLL_A.replace(
            r#"Hourly rates:"#,
            r#"Shifts starting before 06:00 earn a $5.00 bonus. Hourly rates:"#
        )),
        None
    );
    // A changed rule word.
    assert!(PAYROLL_A.contains(r#"at double the normal rate"#));
    assert_eq!(
        solve(&PAYROLL_A.replace(r#"at double the normal rate"#, r#"at half the normal rate"#)),
        None
    );
    // A number that nothing uses.
    assert!(PAYROLL_A.contains(r#"beyond 6 at 1.25 times the rate"#));
    assert_eq!(
        solve(&PAYROLL_A.replace(
            r#"beyond 6 at 1.25 times the rate"#,
            r#"beyond 6 at 1.25 times the rate for up to 3 hours"#
        )),
        None
    );
    // A hypothetical.
    assert!(PAYROLL_A.contains(r#"The manager wants"#));
    assert_eq!(
        solve(&PAYROLL_A.replace(
            r#"The manager wants"#,
            r#"If the break were paid, what would change? The manager wants"#
        )),
        None
    );
    // A multiplier turned into a divisor.
    assert!(PAYROLL_D.contains(r#"1.5 times the normal rate"#));
    assert_eq!(
        solve(&PAYROLL_D.replace(
            r#"1.5 times the normal rate"#,
            r#"1.5 divided by the normal rate"#
        )),
        None
    );
    // An extra deduction.
    assert!(PAYROLL_E.contains(r#"shorter shifts have none"#));
    assert_eq!(
        solve(&PAYROLL_E.replace(
            r#"shorter shifts have none"#,
            r#"shorter shifts have 15 minutes removed"#
        )),
        None
    );
    // A break that is paid.
    assert!(PAYROLL_F.contains(r#"include an unpaid 30-minute break, which is deducted"#));
    assert_eq!(
        solve(&PAYROLL_F.replace(
            r#"include an unpaid 30-minute break, which is deducted"#,
            r#"include a paid 30-minute break"#
        )),
        None
    );
}

const WEIGHTS_D: &str = r#"From the goods-in sheet, work out the total weight of every seed type that passed inspection. Lines are written seed / weight; where a line has a third field FAILED, do not count it. The same seed can show up with different capitalisation or doubled spaces - treat these as one seed and print the name in lower case with single spaces. Unit symbols are case-insensitive. Give all totals in grams (1 kg = 1000 g; 1 oz = 28 g). Respond with a JSON object: seed name to total grams, whole numbers.

Chia / 2 kg
chia / 10 OZ
FLAX / 1.5 kg / FAILED
Flax  Gold / 300 g
flax gold / 0.2 KG"#;

#[test]
fn weights_declines_an_item_seen_only_on_a_skipped_line() {
    // Whether such an item is listed as zero or left out is not said.
    assert_eq!(solve(WEIGHTS_D), None);
    let fixed = WEIGHTS_D.replace("FLAX / 1.5 kg / FAILED", "Chia / 1.5 kg / FAILED");
    assert_eq!(
        solve(&fixed).as_deref(),
        Some(r#"{"chia":2280,"flax gold":500}"#)
    );
    // Units said to be told apart by case are not folded together.
    assert_eq!(
        solve(&fixed.replace("case-insensitive", "case-sensitive")),
        None
    );
    assert_eq!(
        solve(&fixed.replace("are case-insensitive", "are not case-insensitive")),
        None
    );
}
