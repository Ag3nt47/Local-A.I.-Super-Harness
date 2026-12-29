//! Questions about records, in voices the other tests do not have, and
//! plain sentences that change them: each of those must be declined,
//! wherever it stands.

use super::solve;

/// The prompt with a sentence put before it, between two of its sentences,
/// before its records and after everything.
fn with(prompt: &str, sentence: &str) -> Vec<String> {
    let mut out = vec![
        format!("{sentence} {prompt}"),
        format!("{prompt}\n\n{sentence}"),
        prompt.replacen("\n\n", &format!("\n\n{sentence}\n\n"), 1),
    ];
    if let Some((head, tail)) = prompt.split_once(". ") {
        out.push(format!("{head}. {sentence} {tail}"));
    }
    out
}

fn declines(prompts: &[&str], edits: &[(usize, &str, &str)], sentences: &[&str]) {
    for (at, old, new) in edits {
        let prompt = prompts[*at];
        assert!(prompt.contains(old), "{old}");
        assert_eq!(solve(&prompt.replacen(old, new, 1)), None, "{new}");
    }
    for prompt in prompts {
        for sentence in sentences {
            for text in with(prompt, sentence) {
                assert_eq!(solve(&text), None, "{sentence}: {text}");
            }
        }
    }
}

fn answers(prompts: &[&str], expected: &[&str]) {
    assert_eq!(prompts.len(), expected.len());
    for (prompt, answer) in prompts.iter().zip(expected) {
        assert_eq!(solve(prompt).as_deref(), Some(*answer), "{prompt}");
    }
}

const WEIGHTS: &[&str] = &[
    r#"Hi Dana,

Could you tot up yesterday's baking supplies for me? The list is at the bottom: product, then the weight, with a slash in between. If a line ends in TORN BAG we sent it back, so please don't count it. Whoever typed this up was careless with capitals and spacing, so "Plain Flour" and "PLAIN  FLOUR" are one and the same product; please give each product once, all in small letters and with one space between words. Ignore whether the units are in capitals. I need grams throughout (a kilo is 1000 g, a pound 454 g, an ounce 28 g).

Send me back a JSON object with the products as keys and the grams, as whole numbers, as values. Nothing else, please.

Plain Flour / 3 kg
caster sugar / 24 oz
PLAIN  FLOUR / 2 lb
Icing Sugar / 750 g / TORN BAG
Caster  Sugar / 1.25 KG
cocoa powder / 400 G
plain flour / 12 OZ / TORN BAG
Cocoa Powder / 5 oz
icing sugar / 1 LB"#,
    r#"Add up the scrap metal delivery below, metal by metal, in grams.

NB: rows marked REJECT were sent back - leave them out of the totals.
NB: the names are typed inconsistently. Upper or lower case makes no difference, nor do extra spaces: "Copper Wire" and "COPPER  WIRE" are the same metal. Use lower case with single spaces in your answer.
NB: the same goes for the units, KG is just kg.

Conversions: 1 kg = 1000 g, 1 lb = 454 g, 1 oz = 28 g.

Give the answer as JSON: one object, metal name to total grams (integers). Don't write anything else.

Copper Wire, 12 kg
steel rod, 40 lb
COPPER  WIRE, 3 lb, REJECT
Copper wire, 850 g
Steel  Rod, 7.5 KG
Tin Foil, 22 OZ
tin foil, 1.2 kg
STEEL ROD, 5 LB, REJECT"#,
    r#"The total mass of each material received shall be stated in kilograms. Entries are recorded as material; mass, and an entry that has been refused carries the word CONDEMNED in a third field. Refused entries shall not be included in any total. Material names shall be compared without regard to letter case or repeated spaces, and shall be reported in lower case with single spaces. Unit symbols may appear in either case. For conversion, 1 t shall be taken as 1000 kg and 1 cwt as 50 kg. The result shall be a JSON object in which each material name is a key and its total in kilograms, a whole number, is the value. No other output is permitted.

Gravel; 2 t
sharp sand; 900 kg
GRAVEL; 14 cwt
Sharp  Sand; 1.5 T; CONDEMNED
Lime; 6 CWT
sharp sand; 1 cwt
lime; 250 KG
gravel; 640 kg; CONDEMNED"#,
    r#"How many centimetres of each kind of line do we have in the boathouse? The stock sheet is below: name / length, and in some cases a third entry. A piece marked FRAYED is not to be counted. The same line may have been written with different capitals or with extra spaces; it is still the same line, and in your answer the name should be all lowercase with single spaces. The units are written in either case. Work with 1 m = 100 cm, 1 yd = 91 cm and 1 ft = 30 cm. The answer should be a JSON object from name to total centimetres, in whole numbers, and nothing else.

Rope / 30 m
chain / 12 ft
ROPE / 45 ft
Steel Cable / 20 yd
chain / 4 M
rope / 10 yd / FRAYED
steel  cable / 800 cm
Chain / 2 YD / FRAYED"#,
];

#[test]
fn weights_in_other_voices() {
    answers(
        WEIGHTS,
        &[
            r#"{"plain flour":3908,"caster sugar":1922,"cocoa powder":540,"icing sugar":454}"#,
            r#"{"copper wire":12850,"steel rod":25660,"tin foil":1816}"#,
            r#"{"gravel":2700,"sharp sand":950,"lime":550}"#,
            r#"{"rope":4350,"chain":760,"steel cable":2620}"#,
        ],
    );
}

#[test]
fn weights_declines_what_it_cannot_place() {
    declines(
        WEIGHTS,
        &[
            (0, "please don't count it", "please do count it"),
            (1, "makes no difference", "makes a difference"),
            (2, "shall not be included", "shall not be excluded"),
            (
                3,
                "FRAYED is not to be counted",
                "FRAYED is to be counted twice",
            ),
            (3, "all lowercase", "all lowercase and all uppercase"),
        ],
        &[
            "The bags are weighed again at noon and it is that weight we use.",
            "Half of the lines were typed twice.",
            "My brother says the list is for two shops.",
            "Leave the small ones aside.",
        ],
    );
}

const LOCKOUT: &[&str] = &[
    r#"Goal: find the first gate to be closed and the time it was closed.
Input: ticket scans, one per line: time gate result.
Rules:
- A gate closes as soon as its 4 latest scans are all REJECTED, if the first of the 4 is no more than 3 minutes before the last.
- ACCEPTED scans are scans too and end a series of REJECTED ones.
- Each gate is considered separately.
Output: gate HH:MM:SS (one line, nothing else).

07:15:00 gate-2 REJECTED
07:15:20 gate-5 REJECTED
07:16:05 gate-2 REJECTED
07:16:50 gate-5 REJECTED
07:17:30 gate-2 ACCEPTED
07:18:00 gate-5 REJECTED
07:18:45 gate-2 REJECTED
07:19:10 gate-5 ACCEPTED
07:19:40 gate-2 REJECTED
07:20:15 gate-2 REJECTED
07:21:00 gate-2 REJECTED
07:21:20 gate-5 REJECTED"#,
    r#"ok so the app locks you out once your last 3 pin tries were all NOPE and all 3 happened within 2 minutes (exactly 2 minutes still counts). a YEP is a try too so it breaks the streak. everyone's tries are separate obviously. here's this morning's log, it's name,time,result. who got locked out first and when? just give me name HH:MM:SS

mo,08:10:05,NOPE
jess,08:10:40,NOPE
mo,08:11:15,NOPE
jess,08:12:05,YEP
mo,08:13:10,NOPE
jess,08:13:30,NOPE
jess,08:14:20,NOPE
mo,08:14:45,NOPE
jess,08:15:10,NOPE
mo,08:16:00,NOPE"#,
    r#"Per the access policy, a user account is disabled as soon as that user's three most recent login attempts are all BAD_PIN and all three took place within a span of 4 minutes or less. An attempt with result OK is still an attempt, so it breaks a sequence of BAD_PIN results. Accounts are evaluated independently of one another.

The log below lists time, user and result, in chronological order. Please identify the first account to be disabled and the time at which that happened. Reply with only the account and the time, formatted as: account HH:MM:SS

10:00:15 | ward3 | BAD_PIN
10:01:00 | ward7 | BAD_PIN
10:02:20 | ward3 | BAD_PIN
10:03:10 | ward7 | BAD_PIN
10:04:00 | ward3 | OK
10:05:45 | ward7 | BAD_PIN
10:06:30 | ward3 | BAD_PIN
10:07:00 | ward3 | BAD_PIN
10:08:15 | ward3 | BAD_PIN"#,
    r#"A website blocks a user when the user's last three attempts are all WRONG and no more than 3 minutes pass between the first of those three attempts and the third. A RIGHT attempt is also an attempt, so it interrupts a row of WRONG attempts. Attempts by one user have nothing to do with attempts by another user.

The attempts are listed below in time order. Each line shows the time, the user and the result.

Which user is blocked first, and at what time? Write only the user and the time, like this: user HH:MM:SS

08:00:10 ana WRONG
08:00:40 ben WRONG
08:01:30 ana WRONG
08:02:00 ben WRONG
08:02:20 ana RIGHT
08:02:50 ana WRONG
08:03:30 ana WRONG
08:04:45 ben WRONG
08:05:00 ana WRONG
08:06:10 ben WRONG"#,
];

#[test]
fn lockout_in_other_voices() {
    answers(
        LOCKOUT,
        &[
            r#"gate-2 07:21:00"#,
            r#"jess 08:15:10"#,
            r#"ward3 10:08:15"#,
            r#"ana 08:05:00"#,
        ],
    );
}

#[test]
fn lockout_declines_what_it_cannot_place() {
    declines(
        LOCKOUT,
        &[
            (
                3,
                "the user and the time, like",
                "the user and the time in Latin letters, like",
            ),
            (1, "exactly 2 minutes", "exactly 3 minutes"),
            (2, "independently of one another", "as if they were one"),
            (
                0,
                "- ACCEPTED scans are scans too and end",
                "- ACCEPTED scans are not scans and do not end",
            ),
            (3, "have nothing to do with", "have a bearing on"),
        ],
        &[
            "The clock was a minute fast all day.",
            "Two of the names belong to one person.",
            "The first line is only a test.",
            "We want the last one, not the first.",
        ],
    );
}

const NESTED: &[&str] = &[
    r#"Hi Priya,

The website people need our guide list as JSON. Could you convert the table below? They want one object, with the tours as the keys. For each tour there should be an array of objects, and each of those objects has just two keys, "guide" (string) and "badge" (number). The guides in a tour go in order of badge number, lowest first. Only confirmed guides, please. If a tour has no confirmed guides, leave the tour out completely.

Please paste back the JSON on its own.

guide | tour | badge | status
Ottoline | Castle | 208 | confirmed
Renzo | Harbour | 115 | confirmed
Maribel | Castle | 201 | cancelled
Idris | Old Town | 330 | confirmed
Saoirse | Harbour | 109 | confirmed
Kwame | Castle | 214 | confirmed
Birgit | Cathedral | 402 | cancelled
Lucien | Old Town | 325 | on hold"#,
    r#"Turn the porters' table into JSON.

Build ONE object. Keys: the wings. Value for each wing: an array of objects, one per porter, each with exactly two keys - "porter" (string) and "bleep" (number).
Order each array by bleep, from low to high.
Skip porters whose contract is agency.
NB: if that leaves a wing with no porters, do not list the wing at all.
Return the JSON and nothing but the JSON.

porter | wing | bleep | contract
Agnieszka | West | 41 | permanent
Bongani | East | 17 | permanent
Carmela | West | 38 | agency
Denholm | North | 22 | agency
Esi | East | 9 | permanent
Fergus | West | 35 | permanent
Greta | South | 50 | permanent"#,
    r#"The inventory below shall be converted to a single JSON object. The keys of the object shall be the laboratories. The value for each laboratory shall be an array of objects, each having the two keys "instrument" (a string) and "asset" (a number). Within an array, objects shall appear in ascending order of asset. Instruments whose condition is withdrawn shall not be included, and a laboratory for which no instruments remain shall be omitted. The reply shall consist of the JSON only.

instrument | laboratory | asset | condition
Balance | Physics | 3107 | serviceable
Oven | Chemistry | 2044 | serviceable
Oscilloscope | Physics | 3015 | withdrawn
Centrifuge | Biology | 1190 | withdrawn
Spectrometer | Chemistry | 2009 | serviceable
Laser | Physics | 3002 | serviceable"#,
    r#"What would the course list below look like as JSON, grouped by faculty? I need one object with a key for every faculty, and as its value an array of objects with the keys "course" (a string) and "seats" (a number). Only courses with the status open belong in it. In every array the course with the fewest seats comes first. A faculty without any open courses should not appear. Please answer with JSON and nothing besides.

course | faculty | seats | status
Botany | Science | 40 | open
Ethics | Arts | 25 | open
Drawing | Arts | 18 | closed
Optics | Science | 30 | open
Tax Law | Law | 60 | closed
Poetry | Arts | 22 | open"#,
];

#[test]
fn nested_in_other_voices() {
    answers(
        NESTED,
        &[
            r#"{"Castle":[{"guide":"Ottoline","badge":208},{"guide":"Kwame","badge":214}],"Harbour":[{"guide":"Saoirse","badge":109},{"guide":"Renzo","badge":115}],"Old Town":[{"guide":"Idris","badge":330}]}"#,
            r#"{"West":[{"porter":"Fergus","bleep":35},{"porter":"Agnieszka","bleep":41}],"East":[{"porter":"Esi","bleep":9},{"porter":"Bongani","bleep":17}],"South":[{"porter":"Greta","bleep":50}]}"#,
            r#"{"Physics":[{"instrument":"Laser","asset":3002},{"instrument":"Balance","asset":3107}],"Chemistry":[{"instrument":"Spectrometer","asset":2009},{"instrument":"Oven","asset":2044}]}"#,
            r#"{"Science":[{"course":"Optics","seats":30},{"course":"Botany","seats":40}],"Arts":[{"course":"Poetry","seats":22},{"course":"Ethics","seats":25}]}"#,
        ],
    );
}

#[test]
fn nested_declines_what_it_cannot_place() {
    declines(
        NESTED,
        &[
            (1, "from low to high", "from low to high and one more"),
            (0, "leave the tour out", "leave no tour out"),
            (1, "do not list the wing", "still list the wing"),
            (
                2,
                "and a laboratory for which",
                "and no laboratory for which",
            ),
            (3, "should not appear", "should appear"),
        ],
        &[
            "Every number is one too high.",
            "Each line gives the name and the number of the line before.",
            "The names go in capitals.",
            "Put everyone in one group for now.",
            "The last line is from the old list.",
        ],
    );
}

const WORKDAYS: &[&str] = &[
    r#"Hi Lorna,

For the invoice I need to know how many working days went into each of the tasks below. Both the from date and the until date belong to the task. We work Monday to Friday, but not on Good Friday (2026-04-03) or Easter Monday (2026-04-06). In case it saves you looking it up: 2026-03-02 was a Monday, and March has 31 days.

Could you let me have a JSON object with the task codes and the number of working days for each? Only the JSON, thanks.

task,from,until
T1,2026-03-02,2026-03-13
T2,2026-03-14,2026-03-15
T3,2026-03-16,2026-04-07
T4,2026-04-03,2026-04-06
T5,2026-04-09,2026-04-09"#,
    r#"need to know how many days the ice cream van was out for each of these. it goes out every day except monday, and it was in the garage on 2025-07-12 and 2025-07-20 so don't count those. first and last day of each gig both count. (2025-07-01 was a tuesday if that helps, and july has 31 days.) json object, gig code -> number of days, that's it

gig,from,to
g1,2025-07-01,2025-07-06
g2,2025-07-05,2025-07-14
g3,2025-07-07,2025-07-07
g4,2025-07-19,2025-08-03"#,
    r#"On how many days was the museum open during each of the tours below? The museum opens from Wednesday to Sunday. It was closed on 2025-10-31 and 2025-11-01, whatever the day of the week. The first day and the last day of a tour are both part of it. You may use the fact that 2025-10-01 was a Wednesday and that October has 31 days. Give a JSON object that has the tours as keys and the numbers of open days as values.

tour,first day,last day
north,2025-10-02,2025-10-12
south,2025-10-13,2025-10-13
islands,2025-10-18,2025-11-02"#,
    r#"I need the number of working days for each of these jobs, start and end dates both included. We work Mon-Fri. We're off for Thanksgiving on 2025-11-27 and the day after, 2025-11-28, so skip those. FYI 2025-11-17 is a Monday. Send me a JSON object, job name -> number of days, that's it.

kitchen remodel | 2025-11-17 | 2025-12-02
deck repair | 2025-11-26 | 2025-12-01
roof patch | 2025-11-22 | 2025-11-28"#,
];

#[test]
fn workdays_in_other_voices() {
    answers(
        WORKDAYS,
        &[
            r#"{"T1":10,"T2":0,"T3":15,"T4":0,"T5":1}"#,
            r#"{"g1":6,"g2":7,"g3":0,"g4":13}"#,
            r#"{"north":9,"south":0,"islands":10}"#,
            r#"{"kitchen remodel":10,"deck repair":2,"roof patch":3}"#,
        ],
    );
}

#[test]
fn workdays_declines_what_it_cannot_place() {
    declines(
        WORKDAYS,
        &[
            (
                1,
                "every day except monday",
                "every day except monday and the first saturday",
            ),
            (
                3,
                "name -> number of days, that's it",
                "name -> number of days as a table",
            ),
            (0, "but not on", "but also on"),
            (1, "every day except monday", "no day except monday"),
            (2, "It was closed on", "It was open on"),
            (3, "so skip those", "so keep those"),
        ],
        &[
            "The Friday was a half day.",
            "We also came in on the first Sunday.",
            "The dates are one day late.",
            "Count the nights instead.",
        ],
    );
}

const RENAME: &[&str] = &[
    r#"Goal: normalise file names.
Input: one file name per line.
Rules:
1. Date prefix: YYYYMMDD -> DD.MM.YYYY
2. Version tag, a number in square brackets like [2]: delete it and the space before it.
3. Case: everything lower case, extension too.
4. Title (the part after the date and before the extension): spaces and hyphens -> underscores.
5. Separator between date and title: a single hyphen.
Example: 20240229 My-Old File [3].Txt -> 29.02.2024-my_old_file.txt
Output: JSON array of the new names, newest date first.

20260311 Release-Notes Beta [2].MD
20251224 Error Log.TXT
20260105 Test-Plan [10].Docx
20260219 API-Guide Draft.PDF"#,
    r#"got a bunch of photos to rename. they all start with the date like MM-DD-YYYY and i want that as YYYYMMDD. some have a number in square brackets like [2], get rid of that and the space before it. everything lowercase, the extension too. spaces and dashes in the title (after the date, before the extension) should become underscores, and stick a single dash between the date and the title. so 01-31-2024 Snow Day-Hill [4].JPG turns into 20240131-snow_day_hill.jpg. send me a JSON array of the new names, newest first

07-22-2025 Beach Day-Sunset [2].JPG
07-04-2025 Fireworks.Jpeg
08-15-2025 Boat Trip-Harbour [12].PNG
06-30-2025 Garden Party.jpg"#,
    r#"Document names shall be brought into the standard form as follows.
(a) The date at the start of each name, written DDMMYYYY, shall be rewritten as YYYY-MM-DD.
(b) A revision mark, being a number in curly brackets such as {1}, shall be deleted together with the space preceding it.
(c) All letters, including those of the extension, shall be lower case.
(d) In the title, being the part between the date and the extension, each space and each underscore shall be replaced by a hyphen.
(e) The date and the title shall be joined by a single underscore.
Example: 09042024 Site Plan_East {2}.PDF becomes 2024-04-09_site-plan-east.pdf
The new names shall be returned as a JSON array in order of date, earliest first.

05012026 Fire Drill_Report {1}.DOCX
17112025 Lift Inspection.PDF
23022026 Roof Survey_North Wing {3}.Pdf
30092025 Boiler Log_Weekly.XLSX"#,
    r#"What should these recordings be called? The rules for the new names are as follows. Each old name opens with a date in the form DD_MM_YYYY, and in the new name that date is written YYYYMMDD. A take number, which looks like #3, is dropped together with the space before it. Everything is written in small letters, the extension as well. In the title, which is whatever stands between the date and the extension, every space and every hyphen turns into an underscore. Date and title are linked by one hyphen. By these rules 05_06_2024 Night-Rain Test #2.WAV becomes 20240605-night_rain_test.wav. Answer with a JSON array of the new names in order of date, the oldest first.

14_03_2026 Choir Practice-Hall #3.MP3
28_02_2026 Solo Take.WAV
07_12_2025 Carol-Night Live #11.Mp3
19_01_2026 Warm-Up.wav"#,
];

#[test]
fn rename_in_other_voices() {
    answers(
        RENAME,
        &[
            r#"["11.03.2026-release_notes_beta.md","19.02.2026-api_guide_draft.pdf","05.01.2026-test_plan.docx","24.12.2025-error_log.txt"]"#,
            r#"["20250815-boat_trip_harbour.png","20250722-beach_day_sunset.jpg","20250704-fireworks.jpeg","20250630-garden_party.jpg"]"#,
            r#"["2025-09-30_boiler-log-weekly.xlsx","2025-11-17_lift-inspection.pdf","2026-01-05_fire-drill-report.docx","2026-02-23_roof-survey-north-wing.pdf"]"#,
            r#"["20251207-carol_night_live.mp3","20260119-warm_up.wav","20260228-solo_take.wav","20260314-choir_practice_hall.mp3"]"#,
        ],
    );
}

#[test]
fn rename_declines_what_it_cannot_place() {
    declines(
        RENAME,
        &[
            (
                0,
                "spaces and hyphens -> underscores",
                "spaces and hyphens stay",
            ),
            (
                1,
                "should become underscores",
                "should not become underscores",
            ),
            (3, "the oldest first", "the oldest first and then reversed"),
            (2, "be deleted", "be kept"),
        ],
        &[
            "The dates are a year behind.",
            "Keep the first name as it is.",
            "The clock on the camera was wrong.",
            "Only the last two need this.",
        ],
    );
}
