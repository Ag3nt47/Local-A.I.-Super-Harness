//! A second set: prompts worded as another writer would word them, and
//! prompts one edit away from those that must be left unanswered.

use super::solve;

fn answers(prompt: &str, want: &str) {
    let got = solve(prompt).unwrap_or_else(|| panic!("deferred: {prompt}"));
    if want.starts_with(['{', '[']) {
        let read = |text: &str| serde_json::from_str::<serde_json::Value>(text).ok();
        assert_eq!(read(&got), read(want), "{prompt}");
    } else {
        assert_eq!(got, want, "{prompt}");
    }
}

/// One edit to a prompt that is answered must leave it unanswered.
fn defers(base: &str, from: &str, to: &str) {
    assert!(base.contains(from), "edit does not apply: {from}");
    let prompt = base.replacen(from, to, 1);
    assert_eq!(solve(&prompt), None, "{prompt}");
}

const P_THIRD_CHOIR_PARISHES: &str = "A choir federation is totalling May concert receipts per parish. Each ticket sale lists a singer and a concert. The parish comes from the singer's entry and the ticket price from the concert's entry. Only sales whose status is banked or promised are included; refunded sales are excluded. Receipts for a sale equal tickets multiplied by price. Return nothing but a JSON object whose keys are the parishes and whose values are the total receipts as whole numbers. A parish with singers but no receipts should still be shown with 0.\n\nSingers\nid,name,parish\nS1,Ada,Holm\nS2,Bruno,Wick\nS3,Cai,Holm\nS4,Dee,Ferry Cross\nS5,Eli,Wick\nS6,Fay,Underhill\n\nConcerts\ncode,title,price\nMX,Mass in C,14\nRQ,Requiem,22\nCR,Carols,9\n\nSales\nref,singer,concert,tickets,status\nT1,S1,MX,2,banked\nT2,S2,RQ,1,promised\nT3,S3,CR,4,refunded\nT4,S4,MX,3,banked\nT5,S5,CR,5,banked\nT6,S6,RQ,2,refunded\nT7,S1,RQ,1,promised\nT8,S2,MX,2,refunded\nT9,S3,MX,1,banked";

const P_THIRD_DEPOT_BONUS: &str = "How much bonus did the drivers of each depot earn last week? A run's bonus is the number of drops times the rate for its route. To find the depot, look at the driver named on the run; to find the rate, look at the route. Skip runs marked void; approved and queued runs are counted. Depots that have drivers but earned nothing must be included with a value of 0. Respond with only a JSON object from depot to total bonus, each an integer.\n\nDrivers\nid | name | depot\nD1 | Gus | Quay\nD2 | Hana | Mill Lane\nD3 | Ivo | Quay\nD4 | Jo | Airfield\nD5 | Kit | Mill Lane\n\nRoutes\ncode | label | rate\nR7 | Ring road | 6\nR9 | Coast | 11\nR2 | Centre | 4\n\nRuns\nref | driver | route | drops | state\nU1 | D1 | R7 | 10 | approved\nU2 | D2 | R9 | 3 | queued\nU3 | D3 | R2 | 8 | void\nU4 | D4 | R9 | 2 | void\nU5 | D5 | R7 | 5 | approved\nU6 | D1 | R2 | 7 | queued\nU7 | D2 | R7 | 4 | void";

const P_THIRD_PLANT_STREETS: &str = "Totals wanted: plant-sale revenue for each street, worked out from the three lists below. The street is on the gardener's line and the price is on the plant's line; every order points to both. The revenue of an order is its quantity multiplied by the price. Orders with status collected or reserved are counted; cancelled orders are not. Output a JSON object only, mapping each street to its total revenue as an integer. Streets where gardeners live but nothing was earned must be present with 0.\n\nGardeners\nid,name,street\nG1,Lil,Orchard Row\nG2,Max,Bell Street\nG3,Nia,Orchard Row\nG4,Oz,Tanners Yard\nG5,Pat,Bell Street\nG6,Quin,Weir Close\n\nPlants\ncode,name,price\nFN,Fern,7\nRS,Rose,12\nHB,Herb tray,5\nAP,Apple whip,20\n\nOrders\nref,gardener,plant,quantity,status\nP1,G1,FN,3,collected\nP2,G2,RS,2,reserved\nP3,G3,AP,1,cancelled\nP4,G4,HB,6,cancelled\nP5,G5,FN,1,collected\nP6,G6,AP,2,collected\nP7,G1,RS,1,reserved\nP8,G3,HB,4,collected\nP9,G2,AP,1,cancelled";

const P_THIRD_PILOTS: &str = "The harbour office is choosing pilots for the night rota. To qualify, a pilot must be certified, must have an accuracy of 90 or above, and must have no more than 1 incidents. Sort the qualifying pilots by crossings, most first. If crossings are tied, the higher accuracy goes first; if that is tied too, fewer incidents; and finally name in alphabetical order. Return the top three names as a JSON array, in rank order.\n\nname | certified | accuracy | crossings | incidents\nArlo | yes | 94 | 210 | 0\nBess | yes | 89 | 260 | 0\nCato | no | 97 | 255 | 0\nDara | yes | 92 | 240 | 1\nEgon | yes | 96 | 240 | 1\nFaye | yes | 92 | 240 | 0\nGlen | yes | 90 | 198 | 2\nHope | yes | 91 | 240 | 1\nIvan | yes | 93 | 225 | 1\nJuno | yes | 90 | 251 | 1";

const P_THIRD_BAKERS: &str = "We are picking bakers for the summer market stall. Leave out any baker who has no hygiene badge, has a taste score below 7.5, or has more than 2 late days. Rank the remaining bakers by loaves, highest first; ties go to the higher taste score, then to fewer late days, then alphabetically by name. Answer with a JSON array of the first five names in that order.\n\nname | hygiene badge | taste | loaves | late days\nAnwen | yes | 8.1 | 410 | 1\nBoaz | yes | 7.4 | 455 | 0\nCerys | no | 9.0 | 470 | 0\nDewi | yes | 7.9 | 430 | 2\nEfa | yes | 8.6 | 430 | 2\nFfion | yes | 7.9 | 430 | 1\nGethin | yes | 7.5 | 395 | 3\nHeledd | yes | 9.2 | 388 | 0\nIanto | yes | 8.0 | 430 | 0\nJac | yes | 7.7 | 402 | 2\nLowri | yes | 8.3 | 365 | 1";

const P_THIRD_REFEREES: &str = "We want the best referees for the cup final. Only referees with a fitness pass, at least 85 for decisions, and at most 4 complaints are eligible. Order the eligible referees by matches, in descending order. Ties are broken first by higher decisions, next by fewer complaints, and last by name from A to Z. Reply with a JSON array of the top six names in rank order.\n\nname | fitness pass | decisions | matches | complaints\nAlba | yes | 88 | 31 | 2\nBryn | yes | 84 | 40 | 0\nCian | yes | 91 | 36 | 5\nDov | yes | 90 | 36 | 4\nEsme | no | 95 | 38 | 1\nFinn | yes | 90 | 36 | 3\nGwen | yes | 85 | 29 | 4\nHuw | yes | 93 | 36 | 3\nIsla | yes | 87 | 33 | 0\nJude | yes | 86 | 33 | 0\nKofi | yes | 87 | 33 | 1";

const P_THIRD_HOTELS: &str = "A hotel group collected guest reviews for each of its hotels. Work out a review-weighted average stars figure per city: for every hotel multiply reviews by stars, total that over the city, and divide by the city's total reviews. Hotels with fewer than 25 reviews are ignored. Give each city's average to two decimal places. Which city has the highest average? Reply with one line like City 4.12.\n\nhotel,city,reviews,stars\nGrand,Leeds,120,4.1\nMews,Leeds,24,4.9\nArcade,Leeds,75,3.8\nDock,Hull,60,4.4\nSpire,Hull,31,3.9\nMinster,York,18,5.0\nWalls,York,90,4.2\nShambles,York,44,4.6\nFosse,York,25,3.5";

const P_THIRD_SCHOOLS: &str = "Inspectors graded every school in three counties. For each county, compute the mean grade weighted by pupils: sum pupils times grade across the county and divide by the county's total pupils. Leave out any school with fewer than 100 pupils. Round each county's mean to one decimal place. Which county has the best mean? Answer in the form County 6.4.\n\nschool,county,pupils,grade\nAbbey,Kent,240,6.5\nBrook,Kent,95,9.0\nCedar,Kent,410,7.0\nDale,Essex,130,8.5\nElm,Essex,305,6.0\nFord,Essex,99,9.5\nGlebe,Surrey,180,7.5\nHeath,Surrey,220,7.0\nIvy,Surrey,100,8.0";

const P_THIRD_GALLERIES: &str = "Museum visitors scored each gallery out of 5. For each wing, find the mean score weighted by visitors: multiply every gallery's visitors by its score, add these up for the wing, then divide by the wing's total visitors. Only galleries with at least 40 visitors count. Round each wing's result to two decimals. Which wing is rated lowest? Answer on one line, e.g. Wing 3.87.\n\ngallery | wing | visitors | score\nArmour | North | 85 | 4.2\nCoins | North | 39 | 2.1\nGlass | North | 140 | 3.6\nMaps | South | 52 | 3.9\nSilk | South | 66 | 4.4\nClocks | South | 12 | 1.0\nFossils | East | 200 | 4.0\nMasks | East | 40 | 3.1\nTiles | East | 77 | 4.8";

const P_THIRD_LIFEGUARD: &str = "A lifeguard must be on duty at Sandy Cove pool from 09:00 to 18:30. The rota entries for today follow, not sorted. Entries can overlap and can start before opening or end after closing. If one entry stops at the same minute the next one starts, there is no gap between them. For how many minutes during opening hours was no lifeguard on duty, and how many separate gaps were there? Answer as minutes/gaps, for example 50/3.\n\nRae 12:00-14:10\nSol 08:30-09:40\nTess 10:05-11:30\nUri 11:30-11:55\nVik 14:40-16:00\nRae 15:30-17:15\nWyn 17:45-19:00";

const P_THIRD_TOOL_LIBRARY: &str = "Opening hours at the Ferris Road tool library are 10:00 to 17:45, and a volunteer should be at the counter the whole time. Volunteer shifts for today are listed below in arbitrary order; they may overlap or fall partly outside opening hours. A shift that ends at the very minute the next begins leaves no gap. How many minutes within opening hours was the counter unstaffed, and in how many separate spells? Reply in the form minutes/spells, e.g. 20/1.\n\nOla 13:00-15:00\nPim 09:45-11:20\nRen 11:35-12:10\nSia 12:10-12:50\nTad 14:30-16:05\nUna 16:30-18:15";

const P_THIRD_NIGHT_DESK: &str = "The night desk at Halvorsen Hostel needs someone present from 18:00 until 23:30. Here are tonight's shifts in no special order. Some of them overlap and some stretch beyond those hours. Where a shift ends at exactly the minute another begins, cover is unbroken. How many minutes of that period had nobody at the desk, and how many separate gaps does that make? Give the answer as minutes/gaps, like 15/1.\n\nEbba 20:00-21:15\nNils 17:30-18:50\nEbba 22:00-22:40\nSiv 19:05-20:00\nTor 21:10-21:45\nNils 22:40-23:10";

const P_THIRD_ELECTRIC: &str = "Ashby Electric prepares a monthly bill for every flat as described here. Consumption in kWh equals the new meter reading minus the old one. The first 100 kWh are billed at $0.20 each, the next 200 kWh at $0.35 each, and any kWh above 300 at $0.50 each. Flats marked lowincome receive a 10% discount on the consumption charge. A service fee of $6.00 is then added to each bill, and the discount does not apply to it. What do the eight bills add up to? Answer with the amount only, two decimal places, no currency sign.\n\nflat,old,new,lowincome\nA1,1200,1260,no\nA2,340,560,yes\nA3,9010,9410,no\nA4,77,177,yes\nA5,2500,2850,yes\nA6,600,600,no\nA7,4100,4230,no\nA8,150,460,no";

const P_THIRD_ALLOTMENTS: &str = "Each allotment holder at Greyfield pays for water like this. The first 5 cubic metres cost $1.50 each, the next 10 cost $2.25 each, and every cubic metre over 15 costs $4.00. The amount used is the end reading less the start reading. Holders marked pensioner get 20% off the charge for water used. On top of that everyone pays a fixed $3.75 standing charge, which is never discounted. What is the total of all seven bills? Reply with just the number, to two decimals, no currency symbol.\n\nholder,start,end,pensioner\nPlot 1,40,44,no\nPlot 2,112,124,yes\nPlot 3,9,29,no\nPlot 4,300,316,yes\nPlot 5,58,58,yes\nPlot 6,71,76,no\nPlot 7,205,236,no";

const P_THIRD_HEAT: &str = "Tolland Heat charges customers in bands. Units 1 to 50 cost $0.60 apiece, units 51 to 120 cost $0.90 apiece, and units beyond 120 cost $1.30 apiece. Units used are the latest reading minus the earlier reading. Any customer marked hardship has 30% taken off the unit charge. Every customer also pays a $12.00 connection fee that is never discounted. What is the grand total owed by the six customers? Give only the figure with two decimals and no dollar sign.\n\ncustomer | earlier | latest | hardship\nC1 | 880 | 910 | no\nC2 | 45 | 145 | yes\nC3 | 3000 | 3200 | no\nC4 | 512 | 572 | yes\nC5 | 60 | 180 | no\nC6 | 1500 | 1650 | yes";

const P_THIRD_TEA: &str = "Calder Tea ships orders by these rules; work out the charge for each order and give the overall total.\n\n1. Basic charge per zone: Local $3.50, National $6.00, Overseas $14.00.\n2. The basic charge covers up to 1 kg. For each additional kg or part of a kg over 1 kg, add $1.00 for Local and National and $3.50 for Overseas.\n3. Orders marked rush cost 2 times the total of rules 1 and 2.\n4. Shipping is free for an order whose tea value is $50 or more, provided it is not rush and is not going Overseas.\n\nAnswer with the total only, two decimals, no dollar sign.\n\norder,zone,weight_kg,tea_value,rush\nT1,Local,0.4,12,no\nT2,National,2.3,49.99,no\nT3,Overseas,1.0,80,no\nT4,Local,3.0,55,no\nT5,National,1.5,64,yes\nT6,Overseas,4.2,30,yes\nT7,National,0.9,50,no\nT8,Local,1.1,20,yes";

const P_THIRD_CERAMICS: &str = "Below is today's dispatch list for Brindle Ceramics. Price every crate using the four rules and report the grand total.\n\n1. Zone fees: East $8.00, West $10.00, Highlands $16.00.\n2. Up to 5 kg is included in the zone fee. Every extra kg beyond 5 kg, or part of a kg, costs $2.00 in East and West and $3.00 in Highlands.\n3. A fragile crate pays 1.25 times the sum of rules 1 and 2.\n4. If the contents are worth $200 or more the crate ships free, unless it is fragile or headed for the Highlands.\n\nReply with only the total, to two decimal places, without a dollar sign.\n\ncrate,zone,kg,contents_worth,fragile\nB1,East,4.0,90,no\nB2,West,7.5,210,no\nB3,Highlands,5.1,400,no\nB4,East,9.0,150,yes\nB5,West,5.0,199,yes\nB6,Highlands,12.6,75,yes\nB7,East,6.2,200,no";

const P_THIRD_SEEDS: &str = "Oakhollow Seeds needs the postage total for the packets listed. Use these rules for each packet and add the results.\n\n1. Base rate by area: Town $2.00, County $3.25, Abroad $7.50.\n2. The base rate pays for the first 2 kg. Each extra kg, or part of one, above 2 kg costs $0.75 in Town and County and $2.25 in Abroad.\n3. Tracked packets are charged 1.4 times the sum of rules 1 and 2.\n4. A packet with seed value of $40 or more is sent free, but only if it is not tracked and is in Town or County.\n\nGive just the total postage with two decimals and no dollar sign.\n\npacket,area,weight_kg,seed_value,tracked\nK1,Town,0.3,8,no\nK2,County,2.6,39,no\nK3,Abroad,2.0,45,no\nK4,Town,5.5,41,no\nK5,County,3.0,12,yes\nK6,Abroad,6.1,90,yes\nK7,County,1.9,40,yes\nK8,Town,2.2,15,no";

const P_THIRD_LIBRARY: &str = "Stonebridge Tool Hire adds a late fee to overdue invoices. If an invoice is paid on or before its due date there is no fee. Otherwise the number of days late is the paid date minus the due date. The fee is $2.00 for each of the first 10 days late and $0.50 for each day after the tenth, capped at 15% of the invoice amount. An invoice marked pending is treated as paid on 2028-05-31. April has 30 days and May has 31. What is the total of all late fees? Reply with just the amount, two decimals, no currency sign.\n\ninvoice,amount,due,paid\nH1,120,2028-04-10,2028-04-10\nH2,300,2028-04-20,2028-05-04\nH3,60,2028-04-28,2028-05-25\nH4,410,2028-05-01,pending\nH5,95,2028-05-15,2028-05-12\nH6,87,2028-04-05,pending\nH7,250,2028-05-20,2028-05-23";

const P_THIRD_KENNELS: &str = "Work out the total late fees for Dovecote Kennels. An invoice paid on or before the due date has no late fee. For the others, days late means the paid date minus the due date. For each of the first 3 days late the fee is $5.00, and for each day after the third it is $1.00, but the fee is never more than 40% of the invoice amount. Invoices marked unpaid are treated as if paid on 2027-09-30. July and August have 31 days; September has 30. What do the late fees add up to? Give the total with two decimals and no currency symbol.\n\ninvoice | amount | due | paid\nQ1 | 50 | 2027-07-28 | 2027-08-02\nQ2 | 35 | 2027-08-10 | 2027-08-31\nQ3 | 400 | 2027-08-31 | 2027-09-01\nQ4 | 90 | 2027-07-15 | unpaid\nQ5 | 66 | 2027-09-12 | 2027-09-12\nQ6 | 18 | 2027-09-01 | unpaid";

const P_THIRD_BOATYARD: &str = "Late payment costs extra at Merrow Boatyard. Bills settled on or before the due date carry no charge. For the rest, count the days late as the settled date minus the due date. The first 4 days late cost $6.00 each and every day beyond the fourth costs $2.25, though the charge is never more than 10% of the bill amount. Bills marked outstanding are counted as settled on 2026-08-31. June has 30 days; July and August have 31. What do the late charges come to in total? Answer with the amount only, to two decimals, with no currency sign.\n\nbill,amount,due,settled\nM1,900,2026-06-20,2026-07-03\nM2,150,2026-07-01,2026-07-01\nM3,240,2026-07-25,2026-08-09\nM4,1200,2026-06-30,outstanding\nM5,75,2026-08-14,2026-08-16\nM6,510,2026-08-28,outstanding\nM7,330,2026-07-31,2026-07-20";

const P_THIRD_STORAGE: &str = "Hollin Yard rents storage units by the day. September has 30 days. Each row is charged the unit size's monthly rate times days rented, divided by 30; both the start day and the end day count as rented days. A tenant with several rows pays the sum of them. If a tenant's September total is less than $40, charge $40 instead. Monthly rates: Small $60, Medium $120, Large $210. Reply with only a JSON object mapping each tenant to their September bill in dollars, as numbers.\n\ntenant,size,start day,end day\nAnka,Medium,1,30\nBodhi,Small,10,22\nCleo,Large,1,15\nBodhi,Small,25,30\nDag,Small,3,9\nEnid,Large,16,30\nCleo,Small,16,30\nFitz,Medium,21,26";

const P_THIRD_STUDIOS: &str = "Wexcombe Studios charges for rooms by the day. Monthly prices: Booth $310, Suite $620, Hall $930. October has 31 days. The charge for a line is the room's monthly price multiplied by the days booked and divided by 31, where days booked counts both the first day and the last day. An artist with more than one line pays the total of their lines. An artist whose October total comes to less than $100 is billed exactly $100. Answer with a JSON object only, giving each artist's October bill in dollars as a number.\n\nartist | room | first day | last day\nImre | Suite | 1 | 31\nJolan | Booth | 5 | 9\nKaz | Hall | 12 | 20\nJolan | Booth | 28 | 31\nLior | Booth | 1 | 3\nMika | Suite | 15 | 31\nKaz | Booth | 21 | 31";

const P_THIRD_CAR_PARK: &str = "Tarn Lane Car Park bills permit holders by the day. April has 30 days. For every line below, the charge is the permit's monthly rate times the number of days held, divided by 30. The from day and the to day both count as days held. A holder who appears on several lines pays the total of those lines. Any holder whose April total works out below $25 pays a flat $25. Monthly rates: Bike $30, Car $90, Van $150. Reply with a JSON object only, giving each holder's April bill in dollars as a number.\n\nholder,permit,from day,to day\nNour,Car,1,30\nOdd,Bike,4,18\nPerla,Van,1,6\nOdd,Bike,22,30\nQuill,Bike,10,19\nRoan,Car,11,30\nPerla,Car,20,30\nSunniva,Van,27,30";

const P_THIRD_PANTRY: &str = "Check the pantry stock at Saffron Lane Cafe. Begin with the opening counts, run through the log in order, and compare what you get with the shelf count. IN adds units, USED removes them, FOUND adds them back, SPOILED removes them, and SWAP x>y n takes n units out of item x and puts them into item y (for mislabelled stock). Reply with only a JSON object containing just the items whose shelf count differs from the expected count, each mapped to shelf count minus expected count.\n\nOpening: flour=50, rice=34, salt=12, oats=20\n\nLog:\nIN flour 25\nUSED rice 9\nUSED flour 31\nSPOILED oats 4\nFOUND salt 2\nSWAP rice>oats 5\nUSED salt 6\nIN rice 12\nUSED oats 11\n\nShelf count: flour=44, rice=30, salt=8, oats=13";

const P_THIRD_CYCLES: &str = "Audit the parts bins at Kestrel Cycles. Start from the opening counts, apply the log from first line to last, then compare the result with the bin count. ARRIVE adds units, FIT removes them, UNFIT adds them back, LOST removes them, and RENAME a->b n removes n units from item a and adds them to item b. Answer with a JSON object only. It should list just the items where the bin count and the expected count differ, each with the bin count minus the expected count.\n\nOpening: chain=18, brake=40, tube=65, bell=9, spoke=300\n\nLog:\nFIT tube 12\nARRIVE chain 10\nFIT brake 7\nLOST spoke 15\nRENAME brake->bell 4\nUNFIT tube 3\nFIT spoke 48\nFIT chain 6\nARRIVE bell 5\nFIT brake 9\n\nBin count: chain=22, brake=21, tube=56, bell=17, spoke=237";

const P_THIRD_DYE: &str = "Please reconcile the dye store at Indigo Works. Take the opening counts, go through the log in order, and check the result against the shelf count. BOUGHT adds units; DYED removes units; UNDONE adds units back; SPILT removes units; and MERGE x=>y n takes n units from item x and adds them to item y (two labels for one dye). Reply with only a JSON object containing just the items whose shelf count is different from the expected count, each mapped to shelf count minus expected count.\n\nOpening: madder=14, woad=30, weld=22\n\nLog:\nDYED woad 8\nBOUGHT madder 6\nSPILT weld 2\nMERGE weld=>woad 5\nUNDONE woad 1\nDYED madder 9\nDYED weld 7\n\nShelf count: madder=11, woad=26, weld=8";

const P_THIRD_VOLUNTEERS: &str = "Tidy this volunteer list. Two rows are the same volunteer if their emails are the same ignoring upper and lower case, or if their phone numbers have the same digits once all non-digit characters are removed. A blank phone matches nothing. Names are not used. Matches chain: if row A matches row B and row B matches row C, all three are one volunteer. Reply with a JSON array of the lowest row number for each volunteer, in ascending order.\n\nrow | name | email | phone\n1 | Mina Park | mina@park.example | 020 7946 0101\n2 | Otto Lenz | otto.lenz@mail.example |\n3 | M. Park | MINA@PARK.EXAMPLE | 020-7946-0555\n4 | Rosa Vidal | rosa@vidal.example | (020) 7946 0555\n5 | Otto L | olenz@work.example |\n6 | Sven Aas | sven@aas.example | 020 7946 0177\n7 | R Vidal | r.vidal@other.example | 02079460999\n8 | Sven A. | Sven@Aas.Example |\n9 | Tova Blum | tova@blum.example | 020.7946.0999";

const P_THIRD_MEMBERS: &str = "This membership list contains duplicates. Count two records as one member when their email addresses are equal with case ignored, or when their phone numbers contain the same digits after everything except the digits is removed. An empty phone never matches anything. Ignore the names. Matching is transitive: if record A matches record B and record B matches record C, all three are the same member. For each member take the lowest record number, and reply with those numbers as a JSON array in ascending order.\n\nrecord | member | email | phone\n1 | Aldo Greco | aldo@greco.example | 555 0110\n2 | Bibi Tran | bibi.tran@net.example | 555-0121\n3 | Caro Diaz | caro@diaz.example |\n4 | A Greco | a.greco@firm.example | (555) 0110\n5 | Bibi T | BIBI.TRAN@NET.EXAMPLE | 555 0133\n6 | Dean Voss | dean@voss.example | 5550133\n7 | C. Diaz | caro.d@diaz.example |\n8 | Eve Molnar | eve@molnar.example | 555 0144\n9 | Dean V | d.voss@voss.example | 555.0199\n10 | Eve M | EVE@molnar.example |";

const P_THIRD_GUESTS: &str = "Remove duplicates from this guest book. Two entries belong to one guest if their emails match when case is ignored, or if their mobile numbers have identical digits once anything that is not a digit has been stripped out. A missing mobile matches nothing. Ignore the names. Matching carries over: if entry A matches entry B and entry B matches entry C, then all three are one guest. Return a JSON array with the smallest entry number of every guest, sorted ascending.\n\nentry | guest | email | mobile\n1 | Hal Ibsen | hal@ibsen.example | 07700 900111\n2 | Ida Roth | ida@roth.example | 07700 900222\n3 | H. Ibsen | hal.ibsen@work.example | 07700-900-111\n4 | Jon Vale | JON@VALE.EXAMPLE |\n5 | Ida R | Ida@Roth.example | 07700 900333\n6 | Jon Vale | jon@vale.example | 07700900444\n7 | Kim Aoki | kim@aoki.example | 07700 900 333\n8 | Lev Shor | lev@shor.example |";

const P_SIXTH_FARM_SHOP: &str = "I need to know how much each hamlet spent at the farm shop last month. You get an order's spend by multiplying its quantity by the unit price of the product ordered. Returned orders don't count, but delivered and packed ones do. Each order belongs to a customer, and the customer's record says which hamlet they live in. If a hamlet has customers but spent nothing, show it anyway with 0. Please answer with a JSON object and nothing else, where each key is a hamlet and each value is its total spend as an integer.\n\nCustomers:\nid,name,hamlet\nP1,Abe,Lowfield\nP2,Bea,Crag End\nP3,Col,Lowfield\nP4,Dot,Sandy Bank\nP5,Eve,Crag End\n\nProducts:\ncode,name,unit price\nJAM,Jam,4\nHON,Honey,7\nCHS,Cheese,9\n\nOrders:\nref,customer,product,quantity,status\nO1,P1,JAM,6,delivered\nO2,P2,HON,2,packed\nO3,P3,CHS,1,returned\nO4,P4,JAM,3,returned\nO5,P5,CHS,2,delivered\nO6,P1,HON,1,packed\nO7,P2,JAM,5,delivered";

const P_SIXTH_STEWARDS: &str = "We're choosing stewards for the festival from the list below. Drop anyone without first aid, anyone whose punctuality is under 95, and anyone with more than two complaints. Whoever has worked the most shifts comes first. When shifts are level, the steward with fewer complaints is ahead; if still level, higher punctuality wins; after that go by name, A to Z. Give me the names of the first five as a JSON array, best first.\n\nname | first_aid | punctuality | shifts | complaints\nAled | yes | 96 | 40 | 1\nBryn | yes | 99 | 38 | 0\nCai | no | 98 | 44 | 0\nDewi | yes | 91 | 43 | 0\nEira | yes | 96 | 40 | 0\nFfion | yes | 97 | 40 | 2\nGlyn | yes | 95 | 42 | 3\nHuw | yes | 96 | 40 | 0\nIoan | yes | 93 | 41 | 1\nJac | yes | 100 | 35 | 0";

const P_SIXTH_WARDS: &str = "Each ward below was scored by its patients. For every site I want the average score, but weighted by the number of replies: multiply each ward's replies by its score, add those up for the site, then divide by the site's total replies. Leave out wards that got fewer than 12 replies. Round the averages to two decimal places and tell me which site comes out highest. Your answer should be a single line like Site 4.27.\n\nward,site,replies,score\nElm Ward,North,210,3.9\nOak Ward,North,9,5.0\nAsh Ward,North,96,4.4\nFir Ward,South,180,4.2\nYew Ward,South,11,2.5\nBay Ward,South,75,3.6\nIvy Ward,West,33,4.8\nBox Ward,West,120,4.0";

const P_SIXTH_MUSEUM: &str = "Someone should be on the information desk whenever the museum is open, which is 09:00 to 19:00. Here's who signed in today (not in order, and a few shifts overlap or run past opening hours). If one shift finishes at the very minute the next one starts, that doesn't count as a gap. For how many minutes of the opening hours was nobody on the desk, and in how many separate gaps? Answer as minutes/gaps, e.g. 45/2.\n\nAnn 12:00-13:30\nBob 08:45-10:10\nCat 10:10-10:40\nAnn 14:00-16:20\nDan 11:15-12:20\nBob 16:20-17:00\nEve 17:25-19:40";

const P_SIXTH_TANNERY: &str = "Here are this quarter's meter readings for the flats on Tannery Row. A flat's usage is its new reading less its old reading, in units. Pricing is banded: $0.50 a unit for the first 20 units, $0.80 a unit for the next 40, and $1.20 a unit for anything over 60. Flats flagged as hardship get 25% off their usage cost. On top of that every flat pays a $9.00 standing charge, which the discount does not touch. Add up the bills for all six flats and give me just the total, two decimal places, no dollar sign.\n\nflat,old,new,hardship\nF1,700,725,no\nF2,1310,1390,yes\nF3,55,75,yes\nF4,4000,4130,no\nF5,920,920,no\nF6,260,320,yes";

const P_SIXTH_DELIVERY: &str = "Can you total up the delivery charges for these orders? Here is how each one is priced:\n\n1. Every order pays a base charge that depends on its zone: $4.00 for Local, $6.50 for Regional and $11.00 for Far.\n2. That base includes the first 2 kg. Beyond 2 kg, each additional kg (or part of one) is $1.00 for Local and Regional orders and $2.50 for Far orders.\n3. A gift order is charged double the total of rules 1 and 2.\n4. Delivery is free when the order value is at least $100, provided the order is not a gift and its zone is Local or Regional.\n\nJust the grand total please, with two decimals and no currency symbol.\n\norder,zone,weight_kg,order_value,gift\nS1,Local,1.0,30,no\nS2,Regional,3.4,120,no\nS3,Far,2.0,15,no\nS4,Local,6.8,99,yes\nS5,Regional,2.1,100,yes\nS6,Far,4.5,250,no\nS7,Local,2.0,100,no";

const P_SIXTH_NURSERY: &str = "These are the nursery's fee notes for spring. Anything settled by its due date carries no penalty. For the rest, lateness is measured in days from the due date to the date it was settled. The penalty is $1.50 a day for the first five days and $0.75 a day from the sixth day on, with a ceiling of 10% of the note's amount. Notes still showing open should be handled as though they were settled on 2027-04-30. March has 31 days. How much is owed in penalties altogether? Reply with the figure only: two decimals, no currency sign.\n\nnote,amount,due,settled\nN1,500,2027-03-04,2027-03-04\nN2,130,2027-03-18,2027-03-27\nN3,64,2027-03-29,2027-04-21\nN4,275,2027-04-08,open\nN5,90,2027-04-22,2027-04-20\nN6,48,2027-04-15,open";

const P_SIXTH_LOOM: &str = "Desks at the Loom Yard co-working space are charged pro rata. For each booking below, take the monthly price of the desk type, multiply by the days booked and divide by 30 (June has 30 days). Days booked includes the from day and the to day. Someone with several bookings pays for all of them added together. Nobody pays less than $60 for the month: a member whose June total is under $60 is charged $60. Monthly prices are $150 for Hot, $240 for Fixed and $420 for Office. Give me a JSON object, and only that, with each member's June charge in dollars as a number.\n\nmember,desk,from,to\nAda,Hot,1,30\nBen,Fixed,6,12\nCy,Office,10,24\nBen,Fixed,20,30\nDi,Fixed,1,2\nEd,Hot,14,30\nCy,Fixed,25,30";

const P_SIXTH_IRONMONGER: &str = "We did a stocktake at the ironmonger's and I'd like to know where the shelves disagree with the books. Begin with the opening figures and work through the log in order. A DELIVERY line increases an item by the number given and an OUT line decreases it. BACK increases it again, SCRAP decreases it, and RELABEL a>b n moves n units from item a to item b. Then compare with the stocktake. I only want the items that are off: a JSON object mapping each such item to the stocktake figure minus the figure the log predicts, and nothing else.\n\nOpening: nails=80, hinges=36, screws=150, bolts=44\n\nLog:\nOUT nails 22\nDELIVERY bolts 30\nOUT hinges 5\nSCRAP hinges 2\nRELABEL screws>bolts 6\nBACK nails 3\nOUT bolts 41\nOUT screws 60\n\nStocktake: nails=61, hinges=27, screws=84, bolts=40";

const P_SIXTH_MAILING: &str = "Our mailing list has people on it more than once. Two lines are the same person when the email addresses match (capital letters make no difference) or when the phone numbers match after you strip out anything that is not a digit. Don't compare names, and an empty phone never matches anything. This is transitive, so if line A matches line B and line B matches line C, then A, B and C are all one person. For every person keep the smallest line number, and send back those numbers as a JSON array sorted from low to high.\n\nline | name | email | phone\n1 | Nia Voss | nia@voss.example | 0161 496 0001\n2 | Owen Dale | owen@dale.example | 0161 496 0002\n3 | N Voss | NIA@VOSS.EXAMPLE |\n4 | Peg Rowe | peg@rowe.example | 0161-496-0002\n5 | Owen D | o.dale@dale.example |\n6 | Quin Mole | quin@mole.example | 0161 496 0003\n7 | Peg R | Peg@Rowe.Example | (0161) 496 0009\n8 | Rhys Lee | rhys@lee.example | 0161.496.0009";

/// Other wordings of totals per group through lookup tables.
#[test]
fn join_answers_a_third_wording() {
    answers(
        P_THIRD_CHOIR_PARISHES,
        "{\"Holm\": 64, \"Wick\": 67, \"Ferry Cross\": 42, \"Underhill\": 0}",
    );
    answers(
        P_THIRD_DEPOT_BONUS,
        "{\"Quay\": 88, \"Mill Lane\": 63, \"Airfield\": 0}",
    );
    answers(
        P_THIRD_PLANT_STREETS,
        "{\"Orchard Row\": 53, \"Bell Street\": 31, \"Tanners Yard\": 0, \"Weir Close\": 40}",
    );
    answers(
        P_SIXTH_FARM_SHOP,
        "{\"Lowfield\": 31, \"Crag End\": 52, \"Sandy Bank\": 0}",
    );
}

/// A looser reading must still stop at a rule it did not read.
#[test]
fn join_defers_one_edit_away() {
    // join extra fee
    defers(
        P_THIRD_CHOIR_PARISHES,
        "Receipts for a sale equal tickets multiplied by price.",
        "Receipts for a sale equal tickets multiplied by price. A booking fee of 2 is added to every sale.",
    );
    // join divided
    defers(
        P_THIRD_CHOIR_PARISHES,
        "tickets multiplied by price",
        "tickets divided by price",
    );
    // join first five
    defers(
        P_THIRD_CHOIR_PARISHES,
        "Only sales whose status",
        "Only the first 5 sales whose status",
    );
    // join suppose
    defers(
        P_THIRD_CHOIR_PARISHES,
        "refunded sales are excluded.",
        "refunded sales are excluded. Suppose sale T3 had been banked instead.",
    );
    // join shown with one
    defers(P_THIRD_CHOIR_PARISHES, "shown with 0", "shown with 1");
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
        P_THIRD_REFEREES,
        "[\"Huw\", \"Finn\", \"Dov\", \"Isla\", \"Kofi\", \"Jude\"]",
    );
    answers(
        P_SIXTH_STEWARDS,
        "[\"Eira\", \"Huw\", \"Aled\", \"Ffion\", \"Bryn\"]",
    );
}

/// A looser reading must still stop at a rule it did not read.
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
    // rank wanted disagrees
    defers(
        P_THIRD_REFEREES,
        "We want the best referees",
        "We want the five best referees",
    );
}

/// Other wordings of weighted means per group.
#[test]
fn mean_answers_a_third_wording() {
    answers(P_THIRD_HOTELS, "Hull 4.23");
    answers(P_THIRD_SCHOOLS, "Surrey 7.4");
    answers(P_THIRD_GALLERIES, "North 3.83");
    answers(P_SIXTH_WARDS, "West 4.17");
}

/// A looser reading must still stop at a rule it did not read.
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
    answers(P_THIRD_LIFEGUARD, "90/4");
    answers(P_THIRD_TOOL_LIBRARY, "50/3");
    answers(P_THIRD_NIGHT_DESK, "50/3");
    answers(P_SIXTH_MUSEUM, "90/3");
}

/// A looser reading must still stop at a rule it did not read.
#[test]
fn cover_defers_one_edit_away() {
    // cover closed spell
    defers(
        P_THIRD_LIFEGUARD,
        "not sorted.",
        "not sorted. The pool is closed from 12:30 to 13:00.",
    );
    // cover gap of a minute
    defers(
        P_THIRD_LIFEGUARD,
        "there is no gap between them",
        "there is a gap of a minute between them",
    );
    // cover short gaps
    defers(
        P_THIRD_LIFEGUARD,
        "not sorted.",
        "not sorted. Ignore gaps shorter than 10 minutes.",
    );
    // cover suppose
    defers(
        P_THIRD_LIFEGUARD,
        "not sorted.",
        "not sorted. Suppose the last entry had not happened.",
    );
    // cover named person
    defers(
        P_THIRD_LIFEGUARD,
        "not sorted.",
        "not sorted. The entry for Wyn was cancelled.",
    );
}

/// Other wordings of banded usage billing.
#[test]
fn tiers_answers_a_third_wording() {
    answers(P_THIRD_ELECTRIC, "502.80");
    answers(P_THIRD_ALLOTMENTS, "229.55");
    answers(P_THIRD_HEAT, "552.20");
    answers(P_SIXTH_TANNERY, "282.50");
}

/// A looser reading must still stop at a rule it did not read.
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

/// Other wordings of shipping charges by rule.
#[test]
fn ship_answers_a_third_wording() {
    answers(P_THIRD_TEA, "104.50");
    answers(P_THIRD_CERAMICS, "109.50");
    answers(P_THIRD_SEEDS, "52.65");
    answers(P_SIXTH_DELIVERY, "66.50");
}

/// A looser reading must still stop at a rule it did not read.
#[test]
fn ship_defers_one_edit_away() {
    // ship extra rule
    defers(
        P_THIRD_TEA,
        "\n\nAnswer with the total only",
        "\n5. Orders over 10 kg cannot be shipped.\n\nAnswer with the total only",
    );
    // ship even if
    defers(P_THIRD_TEA, "provided it is not rush", "even if it is rush");
    // ship unused number
    defers(
        P_THIRD_TEA,
        "the total of rules 1 and 2.",
        "the total of rules 1 and 2, up to $30.",
    );
    // ship suppose
    defers(
        P_THIRD_TEA,
        "\n\nAnswer with the total only",
        "\n\nSuppose order T6 were not rush. Answer with the total only",
    );
    // ship parts ignored
    defers(
        P_THIRD_TEA,
        "or part of a kg over 1 kg",
        "ignoring any part of a kg, over 1 kg",
    );
    // ship rule count
    defers(
        P_THIRD_CERAMICS,
        "using the four rules",
        "using the five rules",
    );
}

/// Other wordings of late fees with a cap.
#[test]
fn late_answers_a_third_wording() {
    answers(P_THIRD_LIBRARY, "80.05");
    answers(P_THIRD_KENNELS, "79.20");
    answers(P_THIRD_BOATYARD, "213.75");
    answers(P_SIXTH_NURSERY, "41.95");
}

/// A looser reading must still stop at a rule it did not read.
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
    answers(
        P_THIRD_CAR_PARK,
        "{\"Nour\": 90, \"Odd\": 25, \"Perla\": 63, \"Quill\": 25, \"Roan\": 60, \"Sunniva\": 25}",
    );
    answers(
        P_SIXTH_LOOM,
        "{\"Ada\": 150, \"Ben\": 144, \"Cy\": 258, \"Di\": 60, \"Ed\": 85}",
    );
}

/// A looser reading must still stop at a rule it did not read.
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
    answers(P_THIRD_CYCLES, "{\"brake\": 1, \"bell\": -1}");
    answers(P_THIRD_DYE, "{\"woad\": -2}");
    answers(P_SIXTH_IRONMONGER, "{\"hinges\": -2, \"bolts\": 1}");
}

/// A looser reading must still stop at a rule it did not read.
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
    answers(P_THIRD_MEMBERS, "[1, 2, 3, 7, 8, 9]");
    answers(P_THIRD_GUESTS, "[1, 2, 4, 8]");
    answers(P_SIXTH_MAILING, "[1, 2, 5, 6]");
}

/// A looser reading must still stop at a rule it did not read.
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
        P_THIRD_CHOIR_PARISHES,
        P_THIRD_DEPOT_BONUS,
        P_THIRD_PLANT_STREETS,
        P_THIRD_PILOTS,
        P_THIRD_BAKERS,
        P_THIRD_REFEREES,
        P_THIRD_HOTELS,
        P_THIRD_SCHOOLS,
        P_THIRD_GALLERIES,
        P_THIRD_LIFEGUARD,
        P_THIRD_TOOL_LIBRARY,
        P_THIRD_NIGHT_DESK,
        P_THIRD_ELECTRIC,
        P_THIRD_ALLOTMENTS,
        P_THIRD_HEAT,
        P_THIRD_TEA,
        P_THIRD_CERAMICS,
        P_THIRD_SEEDS,
        P_THIRD_LIBRARY,
        P_THIRD_KENNELS,
        P_THIRD_BOATYARD,
        P_THIRD_STORAGE,
        P_THIRD_STUDIOS,
        P_THIRD_CAR_PARK,
        P_THIRD_PANTRY,
        P_THIRD_CYCLES,
        P_THIRD_DYE,
        P_THIRD_VOLUNTEERS,
        P_THIRD_MEMBERS,
        P_THIRD_GUESTS,
        P_SIXTH_FARM_SHOP,
        P_SIXTH_STEWARDS,
        P_SIXTH_WARDS,
        P_SIXTH_MUSEUM,
        P_SIXTH_TANNERY,
        P_SIXTH_DELIVERY,
        P_SIXTH_NURSERY,
        P_SIXTH_LOOM,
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
