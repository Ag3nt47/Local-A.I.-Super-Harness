use super::solve;
use serde_json::{json, Value};

/// The reply parsed as JSON, so spacing and key order do not matter.
fn reply(task: &str) -> Option<Value> {
    solve(task).map(|text| serde_json::from_str(&text).expect("reply is JSON"))
}

#[test]
fn defers_on_unrelated_text() {
    assert_eq!(solve("What is the capital of France?"), None);
    assert_eq!(solve("Convert 3 kg to grams.\n\n1 kg = 1000 g"), None);
    assert_eq!(solve("A win earns 3 points, a draw 1.\n\nWho won?"), None);
}

// ---- accepted weights per item ----

const SPICES: &str = "Add up the accepted weight for each spice on the intake list. Each row is spice ; weight, and some rows carry a third field DAMAGED - ignore those rows. Spice names differ only in case and extra spaces: treat them as the same spice and write each name in upper case with single spaces. Units can be in any case. Convert all weights to grams using 1 kg = 1000 g, 1 lb = 450 g and 1 oz = 30 g. Reply with just a JSON object mapping each spice to its total grams as integers.

Black  Pepper ; 1.5 kg
black pepper ; 2 lb
STAR ANISE ; 6 OZ
star  anise ; 250 g ; DAMAGED
Star Anise ; 0.4 KG";

#[test]
fn weights_fold_names_and_use_the_stated_factors() {
    assert_eq!(
        reply(SPICES),
        Some(json!({"BLACK PEPPER": 2400, "STAR ANISE": 580}))
    );
    // The factor comes from the sentence, not from the usual size of a pound.
    assert_eq!(
        reply(&SPICES.replace("1 lb = 450 g", "1 lb = 500 g")),
        Some(json!({"BLACK PEPPER": 2500, "STAR ANISE": 580}))
    );
}

#[test]
fn weights_in_another_target_unit_and_sentence_order() {
    let task = "Total the weight accepted per item from this receiving log. Units may be in any letter case. Each line is item | weight. Item names differ only in letter case and stray spaces: treat them as the same item and write each name in lower case with single spaces. Convert everything to ounces using 1 lb = 16 oz, 1 kg = 35.2 oz. Reply with a JSON object mapping item name to total ounces as whole numbers.

Fish Meal | 2.5 KG
fish meal | 3 lb
Kelp | 12 oz
KELP | 2.5 kg
bone  char | 5 Lb";
    assert_eq!(
        reply(task),
        Some(json!({"fish meal": 136, "kelp": 100, "bone char": 80}))
    );
}

const GRAINS: &str = "Sum the weights accepted per grain from the silo sheet. Each entry is grain ; weight. Some entries have a third field SPOILED - drop those entries completely. Convert every weight to grams using 1 kg = 1000 g. Answer with only a JSON object mapping each grain to its total grams.

millet ; 1.25 kg
barley ; 800 g
millet ; 300 g ; SPOILED
barley ; 0.2 kg
millet ; 50 g";

#[test]
fn weights_without_a_folding_rule() {
    assert_eq!(reply(GRAINS), Some(json!({"millet": 1300, "barley": 1000})));
}

#[test]
fn weights_defer_when_unsure() {
    // An extra rule the tool does not know.
    assert_eq!(
        solve(&GRAINS.replace("Answer with", "Ignore any entry under 100 g. Answer with")),
        None
    );
    // A hypothetical variant.
    assert_eq!(
        solve(&GRAINS.replace(
            "Answer with",
            "Suppose 1 kg were 900 g instead. Answer with"
        )),
        None
    );
    // A reply form the tool does not produce.
    assert_eq!(
        solve(&GRAINS.replace("a JSON object mapping", "a table mapping")),
        None
    );
    // A unit with no stated factor.
    assert_eq!(solve(&GRAINS.replace("50 g", "50 oz")), None);
    // A total that is not a whole number of grams.
    assert_eq!(solve(&GRAINS.replace("50 g", "50.5 g")), None);
    // An unknown third field.
    assert_eq!(solve(&GRAINS.replace("; SPOILED", "; LATE")), None);
    // A grain seen only on a dropped line could be zero or absent.
    assert_eq!(
        solve(&GRAINS.replace("millet ; 300 g ; SPOILED", "spelt ; 300 g ; SPOILED")),
        None
    );
    // Names that differ in case with no rule for folding them.
    assert_eq!(solve(&GRAINS.replace("barley ; 0.2", "Barley ; 0.2")), None);
}

// ---- first lockout ----

#[test]
fn lockout_with_other_tokens_field_order_and_window() {
    let task = "Here is the door-badge log; each row is account, time, result. An account gets locked as soon as its two most recent attempts are all DENIED and the oldest of those two was at most 90 seconds before the newest. A GRANTED counts as an attempt, so it resets a run of DENIEDs. Which account gets locked first, and when? Answer as HH:MM:SS account.

ines 14:00:05 DENIED
paulo 14:00:30 DENIED
ines 14:01:40 DENIED
paulo 14:01:50 GRANTED
paulo 14:02:10 DENIED
ines 14:03:20 DENIED
paulo 14:03:40 DENIED
ines 14:03:50 DENIED";
    assert_eq!(solve(task).as_deref(), Some("14:03:40 paulo"));
}

#[test]
fn lockout_strict_window_and_name_only_reply() {
    let task = "Below is today's VPN log; each line is time, result, user. A user is locked when its three most recent attempts are all FAIL and the oldest of those three happened less than 10 minutes before the newest. An OK is an attempt too, so it breaks a run of FAILs. Attempts by other users do not affect a user's run. Which user is locked first? Reply with only the user name.

09:00:00 FAIL bea
09:01:00 FAIL cyrus
09:05:00 FAIL bea
09:06:00 FAIL cyrus
09:10:00 FAIL bea
09:12:00 OK cyrus
09:13:00 FAIL dmitri
09:14:00 FAIL cyrus
09:15:00 FAIL dmitri
09:16:00 FAIL cyrus
09:20:00 FAIL bea
09:22:00 FAIL dmitri
09:23:00 FAIL cyrus";
    assert_eq!(solve(task).as_deref(), Some("dmitri"));
    // With the boundary included, the exact ten-minute run locks first.
    assert_eq!(
        solve(&task.replace("less than 10", "no more than 10")).as_deref(),
        Some("bea")
    );
}

const SIGN_INS: &str = "Below is this evening's sign-in log; each line is time, result, account. An account becomes locked at the moment its three most recent attempts are all FAIL and the oldest of those three happened no more than 4 minutes before the newest. An OK is an attempt too, so it breaks a run of FAILs. Lines belonging to other accounts have no effect on an account's run. Which account is locked first, and at what time? Reply as account HH:MM:SS.

19:00:00 FAIL nora
19:01:00 FAIL nora
19:02:00 FAIL quinn
19:05:30 FAIL nora
19:06:00 FAIL quinn
19:06:10 FAIL quinn
19:08:00 FAIL nora
19:09:00 FAIL quinn
19:09:20 FAIL nora";

#[test]
fn lockout_reads_the_window_from_the_rule() {
    assert_eq!(solve(SIGN_INS).as_deref(), Some("quinn 19:09:00"));
    assert_eq!(
        solve(&SIGN_INS.replace("4 minutes", "6 minutes")).as_deref(),
        Some("nora 19:05:30")
    );
    assert_eq!(
        solve(
            &SIGN_INS
                .replace("its three most", "its two most")
                .replace("those three", "those two")
        )
        .as_deref(),
        Some("nora 19:01:00")
    );
}

#[test]
fn lockout_defers_when_unsure() {
    // Nobody is ever locked.
    assert_eq!(solve(&SIGN_INS.replace("4 minutes", "1 minute")), None);
    // An extra rule.
    assert_eq!(
        solve(&SIGN_INS.replace(
            "Which account",
            "A locked account unlocks after 30 minutes. Which account"
        )),
        None
    );
    // A hypothetical variant.
    assert_eq!(
        solve(&SIGN_INS.replace(
            "Reply as",
            "What if the window were 6 minutes instead? Reply as"
        )),
        None
    );
    // A result the rules do not mention.
    assert_eq!(
        solve(&SIGN_INS.replace("19:02:00 FAIL", "19:02:00 TIMEOUT")),
        None
    );
    // A reply form the tool does not produce.
    assert_eq!(
        solve(&SIGN_INS.replace("Reply as account HH:MM:SS", "Reply as a JSON object")),
        None
    );
    // The run sizes in the rule disagree.
    assert_eq!(solve(&SIGN_INS.replace("those three", "those two")), None);
    // A log that runs backwards.
    assert_eq!(solve(&SIGN_INS.replace("19:08:00", "18:08:00")), None);
}

// ---- table to grouped JSON ----

#[test]
fn nested_three_keys_largest_first_and_a_dropped_value() {
    let task = r#"Convert this roster into JSON for the booking tool. Build a single object whose keys are the depot names. Each value is an array of objects with exactly three keys: "driver" (a string), "badge" (a number) and "shift" (a string). Sort each array by badge, largest first. Leave out everyone whose state is suspended. Reply with only the JSON.

driver | depot | badge | shift | state
Oksana | North | 212 | early | cleared
Femi | South | 105 | late | suspended
Luca | North | 230 | late | cleared
Hana | South | 118 | early | cleared
Wes | North | 201 | early | suspended"#;
    let got = solve(task).expect("answered");
    // Key order inside each object follows the order the keys were named.
    assert_eq!(
        got,
        r#"{"North":[{"driver":"Luca","badge":230,"shift":"late"},{"driver":"Oksana","badge":212,"shift":"early"}],"South":[{"driver":"Hana","badge":118,"shift":"early"}]}"#
    );
}

#[test]
fn nested_keep_only_text_sort_and_reordered_sentences() {
    let task = r#"Turn this volunteer sheet into JSON. Output nothing but the JSON. Produce one object whose keys are shift names. Each value is an array of objects with exactly two keys: "name" (a string) and "age" (a number). Keep only people whose role is steward. Drop any shift that ends up with nobody. Sort each array by name, A to Z.

name | shift | age | role
Zora | Dawn | 41 | steward
Abel | Dawn | 29 | steward
Mina | Dusk | 35 | cook
Cato | Noon | 52 | steward
Bryn | Dawn | 33 | cook"#;
    assert_eq!(
        reply(task),
        Some(json!({
            "Dawn": [{"name": "Abel", "age": 29}, {"name": "Zora", "age": 41}],
            "Noon": [{"name": "Cato", "age": 52}]
        }))
    );
}

const EXTENSIONS: &str = r#"Turn this extension list into JSON for the phone system. Produce one object whose keys are team names. Each value is an array of objects with exactly two keys: "name" (a string) and "ext" (a number). Sort each array by ext, smallest first. Leave out everyone whose status is anything other than active, and leave out any team that ends up with nobody. Output nothing but the JSON.

name | team | ext | status
Odile | Sales | 7020 | active
Marek | Sales | 7003 | active
Yara | Ops | 8111 | retired
Sven | Sales | 7011 | active
Lior | Ops | 8100 | on leave
Dana | Field | 9000 | active"#;

#[test]
fn nested_filters_and_drops_empty_groups() {
    assert_eq!(
        reply(EXTENSIONS),
        Some(json!({
            "Sales": [
                {"name": "Marek", "ext": 7003},
                {"name": "Sven", "ext": 7011},
                {"name": "Odile", "ext": 7020}
            ],
            "Field": [{"name": "Dana", "ext": 9000}]
        }))
    );
    // The kept value is read from the rule.
    assert_eq!(
        reply(&EXTENSIONS.replace("other than active", "other than on leave")),
        Some(json!({"Ops": [{"name": "Lior", "ext": 8100}]}))
    );
}

#[test]
fn nested_defers_when_unsure() {
    // Two rows share a sort key, so their order is not determined.
    assert_eq!(solve(&EXTENSIONS.replace("7011", "7003")), None);
    // A group is emptied but nothing says whether to list it.
    assert_eq!(
        solve(&EXTENSIONS.replace(", and leave out any team that ends up with nobody", "")),
        None
    );
    // An extra requirement.
    assert_eq!(
        solve(&EXTENSIONS.replace(
            "Output nothing",
            "Also add a \"count\" key holding the team size. Output nothing"
        )),
        None
    );
    // A number with a leading zero does not survive as a JSON number.
    assert_eq!(solve(&EXTENSIONS.replace("7003", "0703")), None);
    // Another output format.
    assert_eq!(
        solve(&EXTENSIONS.replace("Output nothing but the JSON", "Output it as YAML")),
        None
    );
    // A key that is not a column.
    assert_eq!(
        solve(&EXTENSIONS.replace("\"ext\" (a number)", "\"desk\" (a number)")),
        None
    );
    // A status that matches only when case is ignored.
    assert_eq!(
        solve(&EXTENSIONS.replace(
            "Dana | Field | 9000 | active",
            "Dana | Field | 9000 | Active"
        )),
        None
    );
}

// ---- working days ----

#[test]
fn workdays_six_day_week_with_three_holidays() {
    let task = "Each booking below runs from its start date through its end date, both inclusive. Count the working days in each booking. A working day is any Monday to Saturday that is not one of the three depot holidays, 2025-12-25, 2025-12-26 and 2026-01-01. For reference, 2025-12-01 is a Monday. Reply with only a JSON object mapping each booking code to its number of working days.

booking,start,end
B7,2025-12-01,2025-12-31
B8,2025-12-24,2026-01-04
B9,2026-01-01,2026-01-01";
    assert_eq!(reply(task), Some(json!({"B7": 25, "B8": 7, "B9": 0})));
}

#[test]
fn workdays_without_holidays_and_with_swapped_columns() {
    let task = "Count the working days in each task. Each task listed runs from its start date to its end date, inclusive. A working day is any Monday to Friday. Reply with a JSON object mapping each task to its count of working days.

task,end,start
T-1,2024-03-08,2024-02-26
T-2,2024-02-29,2024-02-29
T-3,2025-01-05,2024-12-21
T-4,2024-06-02,2024-06-01";
    assert_eq!(
        reply(task),
        Some(json!({"T-1": 10, "T-2": 1, "T-3": 10, "T-4": 0}))
    );
}

const JOBS: &str = "Each job below runs from its start date through its end date, both included. Count the working days in each job. A working day is any Tuesday to Friday that is not the bank holiday, 2026-05-26. As a check, 2026-05-26 falls on a Tuesday. Reply with a JSON object mapping each job code to its number of working days.

job,start,end
J1,2026-05-18,2026-05-31
J2,2026-05-26,2026-05-26";

#[test]
fn workdays_short_week_with_one_holiday() {
    assert_eq!(reply(JOBS), Some(json!({"J1": 7, "J2": 0})));
    assert_eq!(
        reply(&JOBS.replace("Tuesday to Friday", "Monday to Friday")),
        Some(json!({"J1": 9, "J2": 0}))
    );
}

#[test]
fn workdays_defers_when_unsure() {
    // The stated weekday contradicts the calendar.
    assert_eq!(
        solve(&JOBS.replace("falls on a Tuesday", "falls on a Monday")),
        None
    );
    // A range that ends before it starts.
    assert_eq!(solve(&JOBS.replace("J1,2026-05-18", "J1,2026-06-18")), None);
    // An extra rule.
    assert_eq!(
        solve(&JOBS.replace("As a check", "Fridays count as half a day. As a check")),
        None
    );
    // The number of holidays does not match the list.
    assert_eq!(
        solve(&JOBS.replace(
            "the bank holiday, 2026-05-26",
            "one of the three bank holidays, 2026-05-26 and 2026-05-27"
        )),
        None
    );
    // The same code twice.
    assert_eq!(solve(&JOBS.replace("J2,", "J1,")), None);
    // A date that does not exist.
    assert_eq!(solve(&JOBS.replace("2026-05-31", "2026-05-32")), None);
    // An end date that is not counted.
    assert_eq!(
        solve(&JOBS.replace("both included", "end date excluded")),
        None
    );
    // Another reply form.
    assert_eq!(
        solve(&JOBS.replace(
            "a JSON object mapping each job code to its number of working days",
            "the total only"
        )),
        None
    );
}

// ---- file renaming ----

#[test]
fn rename_with_other_layouts_marks_and_newest_first() {
    let task = "Rename these exported files for the shared drive. For each file:
1. The name begins with a date written MM.DD.YYYY. Change it to YYYY-MM-DD.
2. Delete any copy marker - a number in brackets such as (7) - along with the space before it.
3. In the part between the date and the extension, replace every space with an underscore.
4. Make everything lowercase, including the extension.
5. Join the date and the rest with a single hyphen.
Example: 12.31.2024 Year End (2).CSV becomes 2024-12-31-year_end.csv
Reply with a JSON array of the new names, ordered from the newest date to the oldest.

03.15.2025 Team Photo (1).PNG
11.02.2024 Budget-Draft v3.Xlsx
01.09.2025 Meeting Notes (12).TXT";
    assert_eq!(
        reply(task),
        Some(json!([
            "2025-03-15-team_photo.png",
            "2025-01-09-meeting_notes.txt",
            "2024-11-02-budget-draft_v3.xlsx"
        ]))
    );
}

#[test]
fn rename_with_fewer_steps_keeps_case_and_order() {
    let task = "Rename these camera files. For every file:
1. Each file name starts with a date written YYYY_MM_DD. Rewrite it as DDMMYYYY.
2. In the part between the date and the extension, turn every space into a hyphen.
3. Join the date and the rest with a single underscore.
Reply with a JSON array of the new names, in the order given.

2023_07_04 Harbour Dusk.RAW
2021_12_25 Snow Day_Two.jpg";
    assert_eq!(
        reply(task),
        Some(json!([
            "04072023_Harbour-Dusk.RAW",
            "25122021_Snow-Day_Two.jpg"
        ]))
    );
}

const SCANS: &str = "Rename these scanned files for the archive. For each file:
1. The name starts with a date written DD-MM-YYYY. Rewrite it as YYYYMMDD.
2. Remove any copy marker - a number in parentheses such as (2) - together with the space in front of it.
3. Lowercase everything, including the extension.
4. In the part between the date and the extension, turn every space or underscore into a hyphen.
5. Join the date and the rest with a single underscore.
Example: 09-03-2024 Old_Name (11).DOC becomes 20240309_old-name.doc
Reply with a JSON array of the new names, ordered from the oldest date to the newest.

21-08-2025 Water Bill (3).PDF
02-08-2025 Tax_Return 2024.Pdf
29-02-2024 Leap Day_Memo (10) Signed.TXT";

#[test]
fn rename_sorts_by_date_and_strips_markers() {
    assert_eq!(
        reply(SCANS),
        Some(json!([
            "20240229_leap-day-memo-signed.txt",
            "20250802_tax-return-2024.pdf",
            "20250821_water-bill.pdf"
        ]))
    );
}

#[test]
fn rename_defers_when_unsure() {
    // The worked example disagrees with the steps.
    assert_eq!(
        solve(&SCANS.replace("20240309_old-name.doc", "20240309-old-name.doc")),
        None
    );
    // Two files share a date, so the order is not determined.
    assert_eq!(solve(&SCANS.replace("02-08-2025", "21-08-2025")), None);
    // A date that does not exist.
    assert_eq!(
        solve(&SCANS.replace("29-02-2024 Leap", "29-02-2025 Leap")),
        None
    );
    // An extra step.
    assert_eq!(
        solve(&SCANS.replace(
            "Example:",
            "6. Put the word final before the extension.\nExample:"
        )),
        None
    );
    // A bracket that is not a copy marker.
    assert_eq!(
        solve(&SCANS.replace("Water Bill (3)", "Water Bill (draft)")),
        None
    );
    // Steps listed in an order the fixed pipeline does not match.
    let swapped = SCANS
        .replace("2. Remove any copy marker - a number in parentheses such as (2) - together with the space in front of it.", "2. In the part between the date and the extension, turn every space or underscore into a hyphen.")
        .replace("4. In the part between the date and the extension, turn every space or underscore into a hyphen.", "4. Remove any copy marker - a number in parentheses such as (2) - together with the space in front of it.");
    assert_ne!(swapped, SCANS);
    assert_eq!(solve(&swapped), None);
    // Another reply form.
    assert_eq!(
        solve(&SCANS.replace(
            "a JSON array of the new names",
            "a numbered list of the new names"
        )),
        None
    );
}

// ---- overdue notice ----

#[test]
fn notice_month_first_with_one_flat_rate() {
    let task = "Write the overdue notice for the member below who is overdue the longest as of 2026-03-10. Complete the template below and reply with only the completed text:

Dear {member}, your copy of {item} ({code}) was due {due date}. That is {days} days ago, so you owe ${fine}.

Write the due date as full month name, day, year, for example March 3, 2027. The fine is $0.50 per overdue day and always shown with two decimals.

member | item | code | due
Alba Reyes | Cordless Drill | T-19 | 2026-02-20
Noor Haddad | Tile Cutter | T-02 | 2026-01-31
Pim Vos | Ladder | T-44 | 2026-03-12";
    assert_eq!(
        solve(task).as_deref(),
        Some("Dear Noor Haddad, your copy of Tile Cutter (T-02) was due January 31, 2026. That is 38 days ago, so you owe $19.00.")
    );
}

#[test]
fn notice_three_tiers_padded_day_and_last_name() {
    let task = "Draft the overdue notice for whichever renter below has been overdue the longest as of 2025-07-01. Days overdue is 2025-07-01 minus the due date. Fill in this template and reply with the completed text only:

{last name}, {first name}: {title} - due {due date}, {days} days late, fee ${fine} ({tier} tier)

Write the due date as day, full month name, year, for example 03 March 2027. The fine is $1.25 per overdue day on the Basic tier, $0.75 per overdue day on the Gold tier and $0.10 per overdue day on the Staff tier, capped at $40.00, and always shown with two decimals.

renter | tier | title | due
Ada Okafor | Gold | Kayak | 2025-06-05
Ben Hur Castillo | Basic | Tent | 2025-06-09
Cy Tran | Staff | Stove | 2025-06-06";
    assert_eq!(
        solve(task).as_deref(),
        Some("Okafor, Ada: Kayak - due 05 June 2025, 26 days late, fee $19.50 (Gold tier)")
    );
}

const LOANS: &str = "Draft the overdue notice for whichever borrower below has been overdue the longest as of 2028-02-15. Days overdue is 2028-02-15 minus the due date. Fill in this template and reply with the completed text only:

Hi {first name}, {title} was due on {due date} and is {days} days overdue. Fine so far: ${fine}

Write the due date as day, full month name, year, for example 3 March 2027. The fine is $0.40 per overdue day on the Standard plan and $0.15 per overdue day on the Plus plan, capped at $9.00, and always shown with two decimals.

borrower | plan | title | due
Wanjiru Kamau | Plus | Tide Tables | 2027-12-29
Elio Marchetti | Standard | Quiet Engines | 2028-01-30
Sigrid Aune | Standard | The Long Thaw | 2028-02-20";

#[test]
fn notice_reads_rates_and_cap_from_the_rule() {
    assert_eq!(
        solve(LOANS).as_deref(),
        Some("Hi Wanjiru, Tide Tables was due on 29 December 2027 and is 48 days overdue. Fine so far: $7.20")
    );
    // A lower cap now binds.
    assert_eq!(
        solve(&LOANS.replace("capped at $9.00", "capped at $5.50")).as_deref(),
        Some("Hi Wanjiru, Tide Tables was due on 29 December 2027 and is 48 days overdue. Fine so far: $5.50")
    );
    // A later due date hands the notice to the next borrower.
    assert_eq!(
        solve(&LOANS.replace("2027-12-29", "2028-02-01")).as_deref(),
        Some("Hi Elio, Quiet Engines was due on 30 January 2028 and is 16 days overdue. Fine so far: $6.40")
    );
}

#[test]
fn notice_defers_when_unsure() {
    // Two borrowers share the longest wait.
    assert_eq!(solve(&LOANS.replace("2028-01-30", "2027-12-29")), None);
    // A field the table does not have.
    assert_eq!(solve(&LOANS.replace("{title}", "{phone}")), None);
    // Nobody is overdue yet.
    assert_eq!(solve(&LOANS.replace("2028-02-15", "2027-11-15")), None);
    // A plan with no stated rate.
    assert_eq!(
        solve(&LOANS.replace("Kamau | Plus", "Kamau | Student")),
        None
    );
    // An extra rule.
    assert_eq!(
        solve(&LOANS.replace(
            "Write the due date",
            "Plus members get the first week free. Write the due date"
        )),
        None
    );
    // The two as-of dates disagree.
    assert_eq!(
        solve(&LOANS.replace("Days overdue is 2028-02-15", "Days overdue is 2028-02-16")),
        None
    );
    // A two-digit example day does not show how a one-digit day is written.
    assert_eq!(
        solve(
            &LOANS
                .replace("3 March 2027", "13 March 2027")
                .replace("2027-12-29", "2027-12-09")
        ),
        None
    );
}

// ---- seeded knockout ----

#[test]
fn bracket_of_four_where_low_scores_win() {
    let task = "Four golf players are seeded 1 to 4 for a knockout. Semi-finals: seed 1 v seed 4, seed 2 v seed 3. The two semi-final winners meet in the final. In every match each player posts the score listed for that round and the lower score wins. If the two scores are equal, the player with the larger seed number goes through. The table shows what each player scores in each round they reach. Who wins the tournament and who loses the final? Reply as Runner-up/Champion.

seed | player | semi | final
1 | Agnes | 70 | 68
2 | Boris | 69 | 71
3 | Chidi | 69 | 66
4 | Dalia | 72 | 60";
    assert_eq!(solve(task).as_deref(), Some("Agnes/Chidi"));
}

#[test]
fn bracket_with_other_pairings_and_champion_only() {
    let task = "Eight chess players are seeded 1 to 8 for a knockout. In every match each player posts the score listed for that round and the higher score wins. If the two scores are equal, the player with the lower seed number advances. Quarter-finals: seed 1 v seed 5, seed 2 v seed 6, seed 3 v seed 7, seed 4 v seed 8. Semi-final A is the winner of 1 v 5 against the winner of 3 v 7. Semi-final B is the winner of 2 v 6 against the winner of 4 v 8. The two semi-final winners meet in the final. The table lists what each player scores in each round they reach. Who wins the tournament? Reply with only the champion's name.

seed | player | quarter | semi | final
1 | Uma | 12 | 30 | 9
2 | Vik | 15 | 22 | 14
3 | Wim | 20 | 30 | 11
4 | Xan | 18 | 25 | 14
5 | Yul | 12 | 40 | 50
6 | Zed | 16 | 10 | 60
7 | Ari | 19 | 45 | 70
8 | Bo | 18 | 26 | 13";
    assert_eq!(solve(task).as_deref(), Some("Xan"));
}

const DARTS: &str = "Eight darts players are seeded 1 to 8 for a knockout. Quarter-finals: seed 1 v seed 8, seed 4 v seed 5, seed 2 v seed 7, seed 3 v seed 6. Semi-final A is the winner of 1 v 8 against the winner of 4 v 5. Semi-final B is the winner of 2 v 7 against the winner of 3 v 6. The two semi-final winners meet in the final. In every match each player posts the score listed for that round and the higher score wins. If the two scores are equal, the player with the smaller seed number goes through. The table shows what each player scores in each round they reach. Who wins the tournament and who loses the final? Reply as Champion/Runner-up.

seed | player | quarter | semi | final
1 | Hale | 60 | 77 | 88
2 | Ines | 91 | 64 | 80
3 | Joss | 85 | 90 | 79
4 | Kira | 70 | 77 | 91
5 | Lev | 70 | 99 | 99
6 | Mona | 85 | 95 | 60
7 | Nils | 90 | 99 | 99
8 | Oona | 61 | 50 | 85";

#[test]
fn bracket_traces_ties_by_the_stated_seed_rule() {
    assert_eq!(solve(DARTS).as_deref(), Some("Kira/Joss"));
    // Ties now favour the larger seed: Lev and Mona go through instead.
    // Semi A: Oona 50 v Lev 99; semi B: Ines 64 v Mona 95; final 99 v 60.
    assert_eq!(
        solve(&DARTS.replace("smaller seed number", "larger seed number")).as_deref(),
        Some("Lev/Mona")
    );
}

#[test]
fn bracket_defers_when_unsure() {
    // A tied match with no rule for ties.
    assert_eq!(
        solve(&DARTS.replace(
            " If the two scores are equal, the player with the smaller seed number goes through.",
            ""
        )),
        None
    );
    // A seed listed twice.
    assert_eq!(solve(&DARTS.replace("8 | Oona", "7 | Oona")), None);
    // An extra rule.
    assert_eq!(
        solve(&DARTS.replace(
            "The table shows",
            "The final is replayed if it is decided by one point. The table shows"
        )),
        None
    );
    // A reply the tool does not produce.
    assert_eq!(
        solve(&DARTS.replace("Reply as Champion/Runner-up", "Reply with the final score")),
        None
    );
    // A semi-final built from a pairing that was never played.
    assert_eq!(
        solve(&DARTS.replace("the winner of 4 v 5", "the winner of 4 v 6")),
        None
    );
    // The first round leaves a seed out.
    assert_eq!(
        solve(&DARTS.replace("seed 3 v seed 6", "seed 3 v seed 5")),
        None
    );
    // The question and the reply form disagree.
    assert_eq!(solve(&DARTS.replace(" and who loses the final", "")), None);
}

// ---- league table ----

#[test]
fn league_with_other_points_bonus_and_tie_breaks() {
    let task = r#"Build the final table of the quiz league from these results. A win is worth 2 points, a draw 1, a loss 0. In addition, any team that scores at least 3 goals in a match earns 2 bonus points, whatever the result. Rank the teams by points, then by goals scored, then by name A to Z. Each line reads home team, home goals-away goals, away team. Reply with a JSON array of [team, points] pairs from first place to last, for example [["X",6],["Y",1]].

Comets 3-3 Rovers
Rovers 1-0 Pilots
Pilots 4-2 Comets
Comets 2-0 Arrows
Arrows 3-1 Rovers
Pilots 1-1 Arrows"#;
    assert_eq!(
        reply(task),
        Some(json!([
            ["Comets", 5],
            ["Pilots", 5],
            ["Rovers", 5],
            ["Arrows", 5]
        ]))
    );
}

#[test]
fn league_without_bonus_and_with_two_word_names() {
    let task = "Work out the final table of the village league from these results. Each line reads home team, home goals-away goals, away team. Order the teams by points, then by goal difference, then by name alphabetically. A win earns 3 points, a draw 1, a loss 0. Reply with only a JSON array of [team, points] pairs from first place to last.

Red Kites 2-0 St Ives
St Ives 1-1 Mill Road
Mill Road 0-3 Red Kites
St Ives 2-1 Red Kites
Mill Road 2-2 St Ives
Red Kites 1-1 Mill Road";
    assert_eq!(
        reply(task),
        Some(json!([["Red Kites", 7], ["St Ives", 5], ["Mill Road", 3]]))
    );
}

const FIVES: &str = r#"Work out the final table of the five-a-side league from these results. A win earns 3 points, a draw 1, a loss 0. On top of that, any team that scores four or more goals in a match gets 1 bonus point, whatever the result. Order the teams by points, then by goal difference (goals scored minus goals conceded), then by goals scored, then by name A to Z. Each line reads home team, home goals-away goals, away team. Reply with a JSON array of [team, points] pairs from first place to last, for example [["A",9],["B",4]].

Wrens 4-4 Stoats
Pikes 2-0 Voles
Stoats 1-0 Pikes
Voles 3-2 Wrens
Wrens 5-1 Pikes
Stoats 0-0 Voles
Pikes 4-0 Stoats
Voles 1-2 Wrens"#;

#[test]
fn league_reads_the_bonus_threshold() {
    assert_eq!(
        reply(FIVES),
        Some(json!([
            ["Wrens", 9],
            ["Pikes", 7],
            ["Stoats", 6],
            ["Voles", 4]
        ]))
    );
    // At five goals only one bonus point is left: Wrens 8, Pikes 6, Stoats 5.
    assert_eq!(
        reply(&FIVES.replace("four or more", "five or more")),
        Some(json!([
            ["Wrens", 8],
            ["Pikes", 6],
            ["Stoats", 5],
            ["Voles", 4]
        ]))
    );
}

#[test]
fn league_defers_when_unsure() {
    // Level teams that the stated order cannot separate.
    let level = "Work out the final table of the pub league from these results. A win earns 3 points, a draw 1, a loss 0. Order the teams by points, then by goal difference. Each line reads home team, home goals-away goals, away team. Reply with a JSON array of [team, points] pairs from first place to last.

Owls 1-1 Hares
Hares 2-0 Moles
Owls 2-0 Moles";
    assert_eq!(solve(level), None);
    assert!(
        solve(&level.replace("goal difference.", "goal difference, then by name A to Z."))
            .is_some()
    );
    // A team listed against itself.
    assert_eq!(
        solve(&FIVES.replace("Pikes 2-0 Voles", "Pikes 2-0 Pikes")),
        None
    );
    // An extra rule.
    assert_eq!(
        solve(&FIVES.replace(
            "Order the teams",
            "Wrens are docked 3 points for a late start. Order the teams"
        )),
        None
    );
    // Another reply form.
    assert_eq!(
        solve(&FIVES.replace(
            "a JSON array of [team, points] pairs from first place to last",
            "a JSON object mapping team to points"
        )),
        None
    );
    // A hypothetical variant.
    assert_eq!(
        solve(&FIVES.replace(
            "Each line reads",
            "Suppose a win earned 2 points instead. Each line reads"
        )),
        None
    );
    // An unknown sort key.
    assert_eq!(
        solve(&FIVES.replace("then by goals scored,", "then by fair-play rating,")),
        None
    );
}

// ---- shared costs ----

#[test]
fn expenses_three_people_with_cents() {
    let task = r#"Three housemates split a moving day: Anouk, Bashir and Chen. Each row lists who paid, the amount in dollars, and those the cost is shared among equally. The payer has a share only if named among them; "all" means all three. For each person, compute the net position: the total they paid minus the total of their shares. Answer with only a JSON object mapping each person to that net amount as a number.

payer | amount | shared among
Anouk | 90.60 | all
Bashir | 45 | Anouk, Chen
Chen | 30.30 | Bashir, Chen
Anouk | 12 | Bashir"#;
    assert_eq!(
        reply(task),
        Some(json!({"Anouk": 49.9, "Bashir": -12.35, "Chen": -37.55}))
    );
}

#[test]
fn expenses_four_people() {
    let task = r#"Four cousins shared a road trip: Odette, Rui, Sana and Tobias. Each line shows who paid, the amount in dollars, and the people the cost is divided between in equal parts. The payer takes a share only if listed among them; "everyone" means all four. For each person work out the net position: the total they paid minus the total of their shares. Reply with a JSON object mapping each of the four names to that net amount as a number (positive means the group owes them, negative means they owe).

paid by | amount | split between
Rui | 200 | everyone
Sana | 66 | Odette, Rui, Sana
Odette | 40 | Tobias, Rui
Tobias | 18.40 | Tobias, Sana
Rui | 10 | everyone"#;
    assert_eq!(
        reply(task),
        Some(json!({"Odette": -34.5, "Rui": 115.5, "Sana": -17.7, "Tobias": -63.3}))
    );
}

const CABIN: &str = r#"Five friends shared a lake house weekend: Imre, Lucia, Bao, Freya and Kwame. Each line shows who paid, the amount in dollars, and the people the cost is divided between in equal parts. The payer takes a share only if listed among them; "everyone" means all five. For each person work out the net position: the total they paid minus the total of their shares. Reply with a JSON object mapping each of the five names to that net amount as a number (positive means the group owes them, negative means they owe).

paid by | amount | split between
Imre | 300 | everyone
Lucia | 90 | Lucia, Bao, Freya
Bao | 44 | Imre, Kwame
Kwame | 125.50 | everyone
Freya | 64 | Freya, Imre, Lucia, Bao
Lucia | 27 | Kwame, Bao"#;

#[test]
fn expenses_five_people() {
    assert_eq!(
        reply(CABIN),
        Some(json!({"Imre": 176.9, "Lucia": -14.1, "Bao": -100.6, "Freya": -67.1, "Kwame": 4.9}))
    );
    // The sums balance, as any settlement must.
    let total: f64 = reply(CABIN)
        .and_then(|v| {
            v.as_object()
                .map(|o| o.values().filter_map(Value::as_f64).sum())
        })
        .unwrap_or(1.0);
    assert!(total.abs() < 1e-9);
}

#[test]
fn expenses_defers_when_unsure() {
    // A share that is not a whole number of cents.
    assert_eq!(solve(&CABIN.replace("Lucia | 90 |", "Lucia | 100 |")), None);
    // Someone who is not in the group.
    assert_eq!(solve(&CABIN.replace("Imre, Kwame", "Imre, Wendell")), None);
    // The head count disagrees with the names.
    assert_eq!(solve(&CABIN.replace("Five friends", "Six friends")), None);
    // A hypothetical variant.
    assert_eq!(
        solve(&CABIN.replace(
            "For each person",
            "Suppose Bao had paid nothing. For each person"
        )),
        None
    );
    // An extra rule.
    assert_eq!(
        solve(&CABIN.replace(
            "For each person",
            "Freya's shares are halved because she arrived late. For each person"
        )),
        None
    );
    // The same person listed twice on one line.
    assert_eq!(
        solve(&CABIN.replace("Lucia, Bao, Freya", "Lucia, Bao, Bao")),
        None
    );
    // A payer outside the split, with no rule saying whether they share.
    assert_eq!(
        solve(&CABIN.replace("The payer takes a share only if listed among them; ", "")),
        None
    );
    // Another reply form.
    assert_eq!(
        solve(&CABIN.replace("to that net amount as a number", "to who they should pay")),
        None
    );
}

// ---- gross pay ----

#[test]
fn payroll_with_other_thresholds_and_two_premium_days() {
    let task = "Work out this week's gross pay for the kiosk staff. For each shift, hours worked is clock-out minus clock-in. If a shift is longer than 5 hours, deduct an unpaid 45-minute break; a shift of 5 hours or less has no break. On Monday to Friday the first 7 paid hours of a shift earn the normal hourly rate and any paid hours beyond 7 in that shift earn 1.25 times the rate. On Saturday every paid hour earns 1.5 times the normal rate. On Sunday every paid hour earns triple the normal rate and the 1.25 rule does not apply. Hourly rates: Dov $20.00 and Elif $16.40. Reply with a JSON object mapping each worker to their gross pay for the week in dollars, as numbers.

worker,day,in,out
Dov,Mon,07:00,16:45
Dov,Sat,08:00,13:00
Dov,Sun,09:00,12:00
Elif,Wed,22:00,23:30
Elif,Fri,06:15,15:00
Elif,Sun,10:00,16:00";
    assert_eq!(reply(task), Some(json!({"Dov": 520, "Elif": 418.2})));
}

#[test]
fn payroll_without_breaks_or_overtime() {
    let task = "Calculate this week's gross pay for the stall crew. Hourly rates: Gus $15.50, Hoa $22. On Saturday every paid hour earns double the normal rate. On Monday to Friday every paid hour earns the normal hourly rate. For each shift, hours worked is clock-out minus clock-in. Reply with only a JSON object mapping each employee to their gross pay for the week in dollars, as numbers.

employee,day,start,end
Gus,Monday,09:00,17:00
Gus,Tuesday,09:00,13:00
Hoa,Friday,12:00,20:30
Hoa,Saturday,10:00,14:00";
    assert_eq!(reply(task), Some(json!({"Gus": 186, "Hoa": 363})));
}

const BAKERY: &str = "Calculate this week's gross pay for the bakery crew. For each shift, hours worked is clock-out minus clock-in. If a shift is longer than 6 hours, take off an unpaid 30-minute break; a shift of exactly 6 hours or less has no deduction. On Monday to Saturday the first 8 paid hours of a shift earn the normal hourly rate and any paid hours beyond 8 in that shift earn 1.5 times the rate. On Sunday every paid hour earns twice the normal rate and the 1.5 rule does not apply. Hourly rates: Marit $19.00, Osei $24.00, Pia $16.80. Reply with only a JSON object mapping each worker to their gross pay for the week in dollars, as numbers.

worker,day,in,out
Marit,Mon,05:00,14:00
Marit,Thu,05:00,11:00
Marit,Sun,06:00,13:00
Osei,Tue,04:00,16:30
Osei,Sat,05:30,11:45
Pia,Wed,06:00,12:15
Pia,Sun,07:00,10:00";

#[test]
fn payroll_applies_break_then_overtime() {
    assert_eq!(
        reply(BAKERY),
        Some(json!({"Marit": 527.25, "Osei": 474, "Pia": 197.4}))
    );
}

#[test]
fn payroll_defers_when_unsure() {
    // A shift that ends before it starts.
    assert_eq!(solve(&BAKERY.replace("05:00,11:00", "23:00,05:00")), None);
    // A worker with no stated rate.
    assert_eq!(solve(&BAKERY.replace("Pia,Wed", "Quentin,Wed")), None);
    // A day no pay rule covers.
    assert_eq!(
        solve(&BAKERY.replace("On Monday to Saturday", "On Monday to Friday")),
        None
    );
    // Pay that is not a whole number of cents.
    assert_eq!(solve(&BAKERY.replace("Pia $16.80", "Pia $16.85")), None);
    // An extra rule.
    assert_eq!(
        solve(&BAKERY.replace(
            "Hourly rates",
            "Anyone paid for over 20 hours gets a $25 bonus. Hourly rates"
        )),
        None
    );
    // The break rule and its restatement disagree.
    assert_eq!(
        solve(&BAKERY.replace("exactly 6 hours or less", "exactly 5 hours or less")),
        None
    );
    // The waived rule is not the overtime rule that was stated.
    assert_eq!(
        solve(&BAKERY.replace("the 1.5 rule does not", "the 1.25 rule does not")),
        None
    );
    // A hypothetical variant.
    assert_eq!(
        solve(&BAKERY.replace(
            "Reply with only",
            "What would it be if Sunday paid triple instead? Reply with only"
        )),
        None
    );
    // Another reply form.
    assert_eq!(solve(&BAKERY.replace("a JSON object mapping each worker to their gross pay for the week in dollars, as numbers", "the total wage bill")), None);
}

// ---- shared reading ----

#[test]
fn never_panics_on_fragments() {
    for task in [
        SPICES, SIGN_INS, EXTENSIONS, JOBS, SCANS, LOANS, DARTS, FIVES, CABIN, BAKERY,
    ] {
        for end in (0..task.len()).step_by(7) {
            let _ = solve(&task[..end]);
            let _ = solve(&task[end..]);
        }
    }
}

#[test]
fn accepts_other_ways_of_asking_for_the_reply() {
    let payroll = reply(BAKERY);
    assert!(payroll.is_some());
    assert_eq!(
        reply(&BAKERY.replace("Reply with only", "Give just")),
        payroll
    );
    let league = reply(FIVES);
    assert!(league.is_some());
    assert_eq!(
        reply(&FIVES.replace("Reply with a", "Return only a")),
        league
    );
    assert_eq!(
        solve(&SIGN_INS.replace(
            "Reply as account HH:MM:SS",
            "Answer in the format HH:MM:SS account"
        ))
        .as_deref(),
        Some("19:09:00 quinn")
    );
    assert_eq!(
        solve(&DARTS.replace(
            "Reply as Champion/Runner-up",
            "Respond as Runner-up, Champion"
        ))
        .as_deref(),
        Some("Joss, Kira")
    );
    assert_eq!(
        reply(&EXTENSIONS.replace("Output nothing but the JSON", "Return just the JSON")),
        reply(EXTENSIONS)
    );
}

#[test]
fn defers_when_a_condition_hides_in_a_naming_phrase() {
    assert_eq!(
        solve(&GRAINS.replace(
            "from the silo sheet",
            "from the silo sheet but only for millet"
        )),
        None
    );
    assert_eq!(
        solve(&CABIN.replace("a lake house weekend", "a lake house weekend without Bao")),
        None
    );
    assert_eq!(
        solve(&BAKERY.replace("for the bakery crew", "for the bakery crew except Pia")),
        None
    );
    assert_eq!(
        solve(&FIVES.replace(
            "the five-a-side league",
            "the five-a-side league excluding Voles"
        )),
        None
    );
    // A filter phrase that is not a value any row carries.
    assert_eq!(
        solve(&EXTENSIONS.replace("other than active", "other than active or retired")),
        None
    );
}
