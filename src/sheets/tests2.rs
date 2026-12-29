//! A second set: prompts worded as another writer would word them, and
//! prompts one edit away from those that must be left unanswered.

use super::solve;
use super::tests::answers;

/// One edit to a prompt that is answered must leave it unanswered.
fn defers(base: &str, from: &str, to: &str) {
    assert!(solve(base).is_some(), "deferred: {base}");
    assert!(base.contains(from), "edit does not apply: {from}");
    let prompt = base.replacen(from, to, 1);
    assert_eq!(solve(&prompt), None, "{prompt}");
}

const P_THIRD_DEPOT_BONUS: &str = "How much bonus did the drivers of each depot earn last week? A run's bonus is the number of drops times the rate for its route. To find the depot, look at the driver named on the run; to find the rate, look at the route. Skip runs marked void; approved and queued runs are counted. Depots that have drivers but earned nothing must be included with a value of 0. Respond with only a JSON object from depot to total bonus, each an integer.\n\nDrivers\nid | name | depot\nD1 | Gus | Quay\nD2 | Hana | Mill Lane\nD3 | Ivo | Quay\nD4 | Jo | Airfield\nD5 | Kit | Mill Lane\n\nRoutes\ncode | label | rate\nR7 | Ring road | 6\nR9 | Coast | 11\nR2 | Centre | 4\n\nRuns\nref | driver | route | drops | state\nU1 | D1 | R7 | 10 | approved\nU2 | D2 | R9 | 3 | queued\nU3 | D3 | R2 | 8 | void\nU4 | D4 | R9 | 2 | void\nU5 | D5 | R7 | 5 | approved\nU6 | D1 | R2 | 7 | queued\nU7 | D2 | R7 | 4 | void";

const P_THIRD_PILOTS: &str = "The harbour office is choosing pilots for the night rota. To qualify, a pilot must be certified, must have an accuracy of 90 or above, and must have no more than 1 incidents. Sort the qualifying pilots by crossings, most first. If crossings are tied, the higher accuracy goes first; if that is tied too, fewer incidents; and finally name in alphabetical order. Return the top three names as a JSON array, in rank order.\n\nname | certified | accuracy | crossings | incidents\nArlo | yes | 94 | 210 | 0\nBess | yes | 89 | 260 | 0\nCato | no | 97 | 255 | 0\nDara | yes | 92 | 240 | 1\nEgon | yes | 96 | 240 | 1\nFaye | yes | 92 | 240 | 0\nGlen | yes | 90 | 198 | 2\nHope | yes | 91 | 240 | 1\nIvan | yes | 93 | 225 | 1\nJuno | yes | 90 | 251 | 1";

const P_THIRD_BAKERS: &str = "We are picking bakers for the summer market stall. Leave out any baker who has no hygiene badge, has a taste score below 7.5, or has more than 2 late days. Rank the remaining bakers by loaves, highest first; ties go to the higher taste score, then to fewer late days, then alphabetically by name. Answer with a JSON array of the first five names in that order.\n\nname | hygiene badge | taste | loaves | late days\nAnwen | yes | 8.1 | 410 | 1\nBoaz | yes | 7.4 | 455 | 0\nCerys | no | 9.0 | 470 | 0\nDewi | yes | 7.9 | 430 | 2\nEfa | yes | 8.6 | 430 | 2\nFfion | yes | 7.9 | 430 | 1\nGethin | yes | 7.5 | 395 | 3\nHeledd | yes | 9.2 | 388 | 0\nIanto | yes | 8.0 | 430 | 0\nJac | yes | 7.7 | 402 | 2\nLowri | yes | 8.3 | 365 | 1";

const P_THIRD_HOTELS: &str = "A hotel group collected guest reviews for each of its hotels. Work out a review-weighted average stars figure per city: for every hotel multiply reviews by stars, total that over the city, and divide by the city's total reviews. Hotels with fewer than 25 reviews are ignored. Give each city's average to two decimal places. Which city has the highest average? Reply with one line like City 4.12.\n\nhotel,city,reviews,stars\nGrand,Leeds,120,4.1\nMews,Leeds,24,4.9\nArcade,Leeds,75,3.8\nDock,Hull,60,4.4\nSpire,Hull,31,3.9\nMinster,York,18,5.0\nWalls,York,90,4.2\nShambles,York,44,4.6\nFosse,York,25,3.5";

const P_THIRD_SCHOOLS: &str = "Inspectors graded every school in three counties. For each county, compute the mean grade weighted by pupils: sum pupils times grade across the county and divide by the county's total pupils. Leave out any school with fewer than 100 pupils. Round each county's mean to one decimal place. Which county has the best mean? Answer in the form County 6.4.\n\nschool,county,pupils,grade\nAbbey,Kent,240,6.5\nBrook,Kent,95,9.0\nCedar,Kent,410,7.0\nDale,Essex,130,8.5\nElm,Essex,305,6.0\nFord,Essex,99,9.5\nGlebe,Surrey,180,7.5\nHeath,Surrey,220,7.0\nIvy,Surrey,100,8.0";

const P_THIRD_GALLERIES: &str = "Museum visitors scored each gallery out of 5. For each wing, find the mean score weighted by visitors: multiply every gallery's visitors by its score, add these up for the wing, then divide by the wing's total visitors. Only galleries with at least 40 visitors count. Round each wing's result to two decimals. Which wing is rated lowest? Answer on one line, e.g. Wing 3.87.\n\ngallery | wing | visitors | score\nArmour | North | 85 | 4.2\nCoins | North | 39 | 2.1\nGlass | North | 140 | 3.6\nMaps | South | 52 | 3.9\nSilk | South | 66 | 4.4\nClocks | South | 12 | 1.0\nFossils | East | 200 | 4.0\nMasks | East | 40 | 3.1\nTiles | East | 77 | 4.8";

const P_THIRD_NIGHT_DESK: &str = "The night desk at Halvorsen Hostel needs someone present from 18:00 until 23:30. Here are tonight's shifts in no special order. Some of them overlap and some stretch beyond those hours. Where a shift ends at exactly the minute another begins, cover is unbroken. How many minutes of that period had nobody at the desk, and how many separate gaps does that make? Give the answer as minutes/gaps, like 15/1.\n\nEbba 20:00-21:15\nNils 17:30-18:50\nEbba 22:00-22:40\nSiv 19:05-20:00\nTor 21:10-21:45\nNils 22:40-23:10";

const P_THIRD_ELECTRIC: &str = "Ashby Electric prepares a monthly bill for every flat as described here. Consumption in kWh equals the new meter reading minus the old one. The first 100 kWh are billed at $0.20 each, the next 200 kWh at $0.35 each, and any kWh above 300 at $0.50 each. Flats marked lowincome receive a 10% discount on the consumption charge. A service fee of $6.00 is then added to each bill, and the discount does not apply to it. What do the eight bills add up to? Answer with the amount only, two decimal places, no currency sign.\n\nflat,old,new,lowincome\nA1,1200,1260,no\nA2,340,560,yes\nA3,9010,9410,no\nA4,77,177,yes\nA5,2500,2850,yes\nA6,600,600,no\nA7,4100,4230,no\nA8,150,460,no";

const P_THIRD_HEAT: &str = "Tolland Heat charges customers in bands. Units 1 to 50 cost $0.60 apiece, units 51 to 120 cost $0.90 apiece, and units beyond 120 cost $1.30 apiece. Units used are the latest reading minus the earlier reading. Any customer marked hardship has 30% taken off the unit charge. Every customer also pays a $12.00 connection fee that is never discounted. What is the grand total owed by the six customers? Give only the figure with two decimals and no dollar sign.\n\ncustomer | earlier | latest | hardship\nC1 | 880 | 910 | no\nC2 | 45 | 145 | yes\nC3 | 3000 | 3200 | no\nC4 | 512 | 572 | yes\nC5 | 60 | 180 | no\nC6 | 1500 | 1650 | yes";

const P_THIRD_LIBRARY: &str = "Stonebridge Tool Hire adds a late fee to overdue invoices. If an invoice is paid on or before its due date there is no fee. Otherwise the number of days late is the paid date minus the due date. The fee is $2.00 for each of the first 10 days late and $0.50 for each day after the tenth, capped at 15% of the invoice amount. An invoice marked pending is treated as paid on 2028-05-31. April has 30 days and May has 31. What is the total of all late fees? Reply with just the amount, two decimals, no currency sign.\n\ninvoice,amount,due,paid\nH1,120,2028-04-10,2028-04-10\nH2,300,2028-04-20,2028-05-04\nH3,60,2028-04-28,2028-05-25\nH4,410,2028-05-01,pending\nH5,95,2028-05-15,2028-05-12\nH6,87,2028-04-05,pending\nH7,250,2028-05-20,2028-05-23";

const P_THIRD_KENNELS: &str = "Work out the total late fees for Dovecote Kennels. An invoice paid on or before the due date has no late fee. For the others, days late means the paid date minus the due date. For each of the first 3 days late the fee is $5.00, and for each day after the third it is $1.00, but the fee is never more than 40% of the invoice amount. Invoices marked unpaid are treated as if paid on 2027-09-30. July and August have 31 days; September has 30. What do the late fees add up to? Give the total with two decimals and no currency symbol.\n\ninvoice | amount | due | paid\nQ1 | 50 | 2027-07-28 | 2027-08-02\nQ2 | 35 | 2027-08-10 | 2027-08-31\nQ3 | 400 | 2027-08-31 | 2027-09-01\nQ4 | 90 | 2027-07-15 | unpaid\nQ5 | 66 | 2027-09-12 | 2027-09-12\nQ6 | 18 | 2027-09-01 | unpaid";

const P_THIRD_STORAGE: &str = "Hollin Yard rents storage units by the day. September has 30 days. Each row is charged the unit size's monthly rate times days rented, divided by 30; both the start day and the end day count as rented days. A tenant with several rows pays the sum of them. If a tenant's September total is less than $40, charge $40 instead. Monthly rates: Small $60, Medium $120, Large $210. Reply with only a JSON object mapping each tenant to their September bill in dollars, as numbers.\n\ntenant,size,start day,end day\nAnka,Medium,1,30\nBodhi,Small,10,22\nCleo,Large,1,15\nBodhi,Small,25,30\nDag,Small,3,9\nEnid,Large,16,30\nCleo,Small,16,30\nFitz,Medium,21,26";

const P_THIRD_STUDIOS: &str = "Wexcombe Studios charges for rooms by the day. Monthly prices: Booth $310, Suite $620, Hall $930. October has 31 days. The charge for a line is the room's monthly price multiplied by the days booked and divided by 31, where days booked counts both the first day and the last day. An artist with more than one line pays the total of their lines. An artist whose October total comes to less than $100 is billed exactly $100. Answer with a JSON object only, giving each artist's October bill in dollars as a number.\n\nartist | room | first day | last day\nImre | Suite | 1 | 31\nJolan | Booth | 5 | 9\nKaz | Hall | 12 | 20\nJolan | Booth | 28 | 31\nLior | Booth | 1 | 3\nMika | Suite | 15 | 31\nKaz | Booth | 21 | 31";

const P_THIRD_PANTRY: &str = "Check the pantry stock at Saffron Lane Cafe. Begin with the opening counts, run through the log in order, and compare what you get with the shelf count. IN adds units, USED removes them, FOUND adds them back, SPOILED removes them, and SWAP x>y n takes n units out of item x and puts them into item y (for mislabelled stock). Reply with only a JSON object containing just the items whose shelf count differs from the expected count, each mapped to shelf count minus expected count.\n\nOpening: flour=50, rice=34, salt=12, oats=20\n\nLog:\nIN flour 25\nUSED rice 9\nUSED flour 31\nSPOILED oats 4\nFOUND salt 2\nSWAP rice>oats 5\nUSED salt 6\nIN rice 12\nUSED oats 11\n\nShelf count: flour=44, rice=30, salt=8, oats=13";

const P_THIRD_VOLUNTEERS: &str = "Tidy this volunteer list. Two rows are the same volunteer if their emails are the same ignoring upper and lower case, or if their phone numbers have the same digits once all non-digit characters are removed. A blank phone matches nothing. Names are not used. Matches chain: if row A matches row B and row B matches row C, all three are one volunteer. Reply with a JSON array of the lowest row number for each volunteer, in ascending order.\n\nrow | name | email | phone\n1 | Mina Park | mina@park.example | 020 7946 0101\n2 | Otto Lenz | otto.lenz@mail.example |\n3 | M. Park | MINA@PARK.EXAMPLE | 020-7946-0555\n4 | Rosa Vidal | rosa@vidal.example | (020) 7946 0555\n5 | Otto L | olenz@work.example |\n6 | Sven Aas | sven@aas.example | 020 7946 0177\n7 | R Vidal | r.vidal@other.example | 02079460999\n8 | Sven A. | Sven@Aas.Example |\n9 | Tova Blum | tova@blum.example | 020.7946.0999";

const P_SIXTH_STEWARDS: &str = "We're choosing stewards for the festival from the list below. Drop anyone without first aid, anyone whose punctuality is under 95, and anyone with more than two complaints. Whoever has worked the most shifts comes first. When shifts are level, the steward with fewer complaints is ahead; if still level, higher punctuality wins; after that go by name, A to Z. Give me the names of the first five as a JSON array, best first.\n\nname | first_aid | punctuality | shifts | complaints\nAled | yes | 96 | 40 | 1\nBryn | yes | 99 | 38 | 0\nCai | no | 98 | 44 | 0\nDewi | yes | 91 | 43 | 0\nEira | yes | 96 | 40 | 0\nFfion | yes | 97 | 40 | 2\nGlyn | yes | 95 | 42 | 3\nHuw | yes | 96 | 40 | 0\nIoan | yes | 93 | 41 | 1\nJac | yes | 100 | 35 | 0";

const P_SIXTH_MUSEUM: &str = "Someone should be on the information desk whenever the museum is open, which is 09:00 to 19:00. Here's who signed in today (not in order, and a few shifts overlap or run past opening hours). If one shift finishes at the very minute the next one starts, that doesn't count as a gap. For how many minutes of the opening hours was nobody on the desk, and in how many separate gaps? Answer as minutes/gaps, e.g. 45/2.\n\nAnn 12:00-13:30\nBob 08:45-10:10\nCat 10:10-10:40\nAnn 14:00-16:20\nDan 11:15-12:20\nBob 16:20-17:00\nEve 17:25-19:40";

const P_SIXTH_TANNERY: &str = "Here are this quarter's meter readings for the flats on Tannery Row. A flat's usage is its new reading less its old reading, in units. Pricing is banded: $0.50 a unit for the first 20 units, $0.80 a unit for the next 40, and $1.20 a unit for anything over 60. Flats flagged as hardship get 25% off their usage cost. On top of that every flat pays a $9.00 standing charge, which the discount does not touch. Add up the bills for all six flats and give me just the total, two decimal places, no dollar sign.\n\nflat,old,new,hardship\nF1,700,725,no\nF2,1310,1390,yes\nF3,55,75,yes\nF4,4000,4130,no\nF5,920,920,no\nF6,260,320,yes";

const P_SIXTH_IRONMONGER: &str = "We did a stocktake at the ironmonger's and I'd like to know where the shelves disagree with the books. Begin with the opening figures and work through the log in order. A DELIVERY line increases an item by the number given and an OUT line decreases it. BACK increases it again, SCRAP decreases it, and RELABEL a>b n moves n units from item a to item b. Then compare with the stocktake. I only want the items that are off: a JSON object mapping each such item to the stocktake figure minus the figure the log predicts, and nothing else.\n\nOpening: nails=80, hinges=36, screws=150, bolts=44\n\nLog:\nOUT nails 22\nDELIVERY bolts 30\nOUT hinges 5\nSCRAP hinges 2\nRELABEL screws>bolts 6\nBACK nails 3\nOUT bolts 41\nOUT screws 60\n\nStocktake: nails=61, hinges=27, screws=84, bolts=40";

const P_SIXTH_MAILING: &str = "Our mailing list has people on it more than once. Two lines are the same person when the email addresses match (capital letters make no difference) or when the phone numbers match after you strip out anything that is not a digit. Don't compare names, and an empty phone never matches anything. This is transitive, so if line A matches line B and line B matches line C, then A, B and C are all one person. For every person keep the smallest line number, and send back those numbers as a JSON array sorted from low to high.\n\nline | name | email | phone\n1 | Nia Voss | nia@voss.example | 0161 496 0001\n2 | Owen Dale | owen@dale.example | 0161 496 0002\n3 | N Voss | NIA@VOSS.EXAMPLE |\n4 | Peg Rowe | peg@rowe.example | 0161-496-0002\n5 | Owen D | o.dale@dale.example |\n6 | Quin Mole | quin@mole.example | 0161 496 0003\n7 | Peg R | Peg@Rowe.Example | (0161) 496 0009\n8 | Rhys Lee | rhys@lee.example | 0161.496.0009";

/// Other wordings of totals per group through lookup tables.
#[test]
fn join_answers_a_third_wording() {
    answers(
        P_THIRD_DEPOT_BONUS,
        "{\"Quay\": 88, \"Mill Lane\": 63, \"Airfield\": 0}",
    );
}

/// A rule that was not read must stop the answer.
#[test]
fn join_defers_one_edit_away() {
    // join unread rule
    defers(
        P_THIRD_DEPOT_BONUS,
        "approved and queued runs are counted.",
        "approved and queued runs are counted. Runs on the Coast route earn double.",
    );
}

/// Other wordings of filtering and ranking a table.
#[test]
fn rank_answers_a_third_wording() {
    answers(P_THIRD_PILOTS, "[\"Juno\", \"Egon\", \"Faye\"]");
    answers(
        P_THIRD_BAKERS,
        "[\"Efa\", \"Ianto\", \"Ffion\", \"Dewi\", \"Anwen\"]",
    );
    answers(
        P_SIXTH_STEWARDS,
        "[\"Eira\", \"Huw\", \"Aled\", \"Ffion\", \"Bryn\"]",
    );
}

/// A rule that was not read must stop the answer.
#[test]
fn rank_defers_one_edit_away() {
    // rank extra rule
    defers(
        P_THIRD_PILOTS,
        "most first.",
        "most first. Pilots with an incident this year go to the bottom.",
    );
    // rank most last
    defers(
        P_THIRD_PILOTS,
        "by crossings, most first",
        "by crossings, most last",
    );
    // rank unused number
    defers(
        P_THIRD_PILOTS,
        "Return the top three names",
        "Looking only at the first 8 rows, return the top three names",
    );
    // rank assume
    defers(
        P_THIRD_PILOTS,
        "no more than 1 incidents.",
        "no more than 1 incidents. Assume Cato were certified.",
    );
    // rank or condition
    defers(
        P_THIRD_PILOTS,
        "must be certified, must have",
        "must be certified, or must have",
    );
}

/// Other wordings of weighted means per group.
#[test]
fn mean_answers_a_third_wording() {
    answers(P_THIRD_HOTELS, "Hull 4.23");
    answers(P_THIRD_SCHOOLS, "Surrey 7.4");
    answers(P_THIRD_GALLERIES, "North 3.83");
}

/// A rule that was not read must stop the answer.
#[test]
fn mean_defers_one_edit_away() {
    // mean extra rule
    defers(
        P_THIRD_HOTELS,
        "are ignored.",
        "are ignored. Hotels opened this year count double.",
    );
    // mean multiply total
    defers(
        P_THIRD_HOTELS,
        "divide by the city's total reviews",
        "multiply by the city's total reviews",
    );
    // mean unused number
    defers(
        P_THIRD_HOTELS,
        "to two decimal places.",
        "to two decimal places after adding 0.5.",
    );
    // mean what if
    defers(
        P_THIRD_HOTELS,
        "Which city has the highest average?",
        "Which city has the highest average? What would it be if Mews had 30 reviews?",
    );
    // mean round down
    defers(
        P_THIRD_HOTELS,
        "Give each city's average to two decimal places",
        "Give each city's average rounded down to two decimal places",
    );
}

/// Other wordings of gaps in coverage of a time window.
#[test]
fn cover_answers_a_third_wording() {
    answers(P_THIRD_NIGHT_DESK, "50/3");
    answers(P_SIXTH_MUSEUM, "90/3");
}

/// Other wordings of banded usage billing.
#[test]
fn tiers_answers_a_third_wording() {
    answers(P_THIRD_ELECTRIC, "502.80");
    answers(P_THIRD_HEAT, "552.20");
    answers(P_SIXTH_TANNERY, "282.50");
}

/// A rule that was not read must stop the answer.
#[test]
fn tiers_defers_one_edit_away() {
    // tiers extra discount
    defers(
        P_THIRD_ELECTRIC,
        "does not apply to it.",
        "does not apply to it. Bills over $100 get a further 5% off.",
    );
    // tiers last hundred
    defers(P_THIRD_ELECTRIC, "The first 100 kWh", "The last 100 kWh");
    // tiers unused number
    defers(
        P_THIRD_ELECTRIC,
        "the next 200 kWh at",
        "the next 200 kWh (at most 9 a day) at",
    );
    // tiers suppose
    defers(
        P_THIRD_ELECTRIC,
        "does not apply to it.",
        "does not apply to it. Suppose flat A3 were marked lowincome.",
    );
    // tiers fee per day
    defers(
        P_THIRD_ELECTRIC,
        "A service fee of $6.00 is then added to each bill",
        "A service fee of $6.00 per day is then added to each bill",
    );
}

/// Other wordings of late fees with a cap.
#[test]
fn late_answers_a_third_wording() {
    answers(P_THIRD_LIBRARY, "80.05");
    answers(P_THIRD_KENNELS, "79.20");
}

/// A rule that was not read must stop the answer.
#[test]
fn late_defers_one_edit_away() {
    // late exempt
    defers(
        P_THIRD_LIBRARY,
        "there is no fee.",
        "there is no fee. Invoices under $50 are exempt.",
    );
    // late plus share
    defers(
        P_THIRD_LIBRARY,
        "capped at 15% of the invoice amount",
        "plus 15% of the invoice amount",
    );
    // late grace
    defers(
        P_THIRD_LIBRARY,
        "is the paid date minus the due date",
        "is the paid date minus the due date, after a grace period of 2 days",
    );
    // late what if
    defers(
        P_THIRD_LIBRARY,
        "What is the total of all late fees?",
        "What is the total of all late fees? What would it be if H4 had been paid on time?",
    );
    // late backwards
    defers(
        P_THIRD_LIBRARY,
        "the paid date minus the due date",
        "the due date minus the paid date",
    );
    // late wrong month length
    defers(P_THIRD_LIBRARY, "April has 30 days", "April has 31 days");
}

/// Other wordings of charges by days held.
#[test]
fn prorate_answers_a_third_wording() {
    answers(
        P_THIRD_STORAGE,
        "{\"Anka\": 120, \"Bodhi\": 40, \"Cleo\": 135, \"Dag\": 40, \"Enid\": 105, \"Fitz\": 40}",
    );
    answers(
        P_THIRD_STUDIOS,
        "{\"Imre\": 620, \"Jolan\": 100, \"Kaz\": 380, \"Lior\": 100, \"Mika\": 340}",
    );
}

/// A rule that was not read must stop the answer.
#[test]
fn prorate_defers_one_edit_away() {
    // prorate free day
    defers(
        P_THIRD_STORAGE,
        "count as rented days.",
        "count as rented days. Tenants with a Large unit get the first day free.",
    );
    // prorate one end
    defers(
        P_THIRD_STORAGE,
        "both the start day and the end day count as rented days",
        "the start day counts as a rented day but the end day does not",
    );
    // prorate rounding
    defers(
        P_THIRD_STORAGE,
        "divided by 30;",
        "divided by 30 and rounded to the nearest 5;",
    );
    // prorate suppose
    defers(
        P_THIRD_STORAGE,
        "count as rented days.",
        "count as rented days. Suppose Dag had stayed until day 20.",
    );
    // prorate wrong month
    defers(
        P_THIRD_STORAGE,
        "September has 30 days",
        "September has 31 days",
    );
}

/// Other wordings of stock reconciliation.
#[test]
fn stock_answers_a_third_wording() {
    answers(P_THIRD_PANTRY, "{\"rice\": -2, \"oats\": 3}");
    answers(P_SIXTH_IRONMONGER, "{\"hinges\": -2, \"bolts\": 1}");
}

/// A rule that was not read must stop the answer.
#[test]
fn stock_defers_one_edit_away() {
    // stock ignore item
    defers(
        P_THIRD_PANTRY,
        "(for mislabelled stock).",
        "(for mislabelled stock). Ignore any log line for salt.",
    );
    // stock doubles
    defers(P_THIRD_PANTRY, "USED removes them", "USED doubles them");
    // stock packs
    defers(
        P_THIRD_PANTRY,
        "IN adds units",
        "IN adds units in packs of 6",
    );
    // stock suppose
    defers(
        P_THIRD_PANTRY,
        "(for mislabelled stock).",
        "(for mislabelled stock). Suppose the last line had not happened.",
    );
    // stock plus
    defers(
        P_THIRD_PANTRY,
        "shelf count minus expected count",
        "shelf count plus expected count",
    );
}

/// Other wordings of merging matching rows.
#[test]
fn dedupe_answers_a_third_wording() {
    answers(P_THIRD_VOLUNTEERS, "[1, 2, 5, 6, 7]");
    answers(P_SIXTH_MAILING, "[1, 2, 5, 6]");
}

/// A rule that was not read must stop the answer.
#[test]
fn dedupe_defers_one_edit_away() {
    // dedupe names too
    defers(
        P_THIRD_VOLUNTEERS,
        "Names are not used.",
        "Names are not used. Rows with the same name are also the same volunteer.",
    );
    // dedupe and
    defers(
        P_THIRD_VOLUNTEERS,
        "or if their phone numbers",
        "and if their phone numbers",
    );
    // dedupe last four
    defers(
        P_THIRD_VOLUNTEERS,
        "the same digits",
        "the same last 4 digits",
    );
    // dedupe suppose
    defers(
        P_THIRD_VOLUNTEERS,
        "Names are not used.",
        "Names are not used. Suppose row 5 had a phone number.",
    );
    // dedupe second lowest
    defers(
        P_THIRD_VOLUNTEERS,
        "the lowest row number",
        "the second lowest row number",
    );
    // dedupe digits stripped
    defers(
        P_THIRD_VOLUNTEERS,
        "once all non-digit characters are removed",
        "once all digits are removed",
    );
}

/// Any cut of a prompt is either answered as before or left alone, and none
/// may panic.
#[test]
fn cut_prompts_do_not_panic() {
    let prompts = [
        P_THIRD_DEPOT_BONUS,
        P_THIRD_PILOTS,
        P_THIRD_BAKERS,
        P_THIRD_HOTELS,
        P_THIRD_SCHOOLS,
        P_THIRD_GALLERIES,
        P_THIRD_NIGHT_DESK,
        P_THIRD_ELECTRIC,
        P_THIRD_HEAT,
        P_THIRD_LIBRARY,
        P_THIRD_KENNELS,
        P_THIRD_STORAGE,
        P_THIRD_STUDIOS,
        P_THIRD_PANTRY,
        P_THIRD_VOLUNTEERS,
        P_SIXTH_STEWARDS,
        P_SIXTH_MUSEUM,
        P_SIXTH_TANNERY,
        P_SIXTH_IRONMONGER,
        P_SIXTH_MAILING,
    ];
    for prompt in prompts {
        for end in (0..prompt.len()).step_by(23) {
            if let Some(part) = prompt.get(..end) {
                let _ = solve(part);
            }
            if let Some(part) = prompt.get(end..) {
                let _ = solve(part);
            }
        }
    }
}
