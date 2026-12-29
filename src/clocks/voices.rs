//! Wordings written after the tools were finished, by several voices. Each is
//! answered as it stands and declined once one sentence or clause is added that
//! could change the story, wherever it is added.

use super::solve;

/// Sentences that would change any story.
const ANY: &[&str] = &[
    "Forget the middle one.",
    "Everything above is reversed.",
    "None of that happened.",
    "Give the one after that.",
    "Nothing is as it was.",
    "Do not include the first line.",
];

/// Clauses that take back the sentence they are hung on.
const TAILS: &[&str] = &[
    "or so they say",
    "but only for a while",
    "at first",
    "in the opposite order",
    "but nobody did",
];

#[track_caller]
fn checked(cases: &[(&str, &str)], own: &[&str]) {
    for (prompt, want) in cases {
        assert_eq!(solve(prompt).as_deref(), Some(*want), "{prompt}");
        // Where a sentence starts: a stop, a space and a capital letter.
        let bytes = prompt.as_bytes();
        let starts = (2..bytes.len()).filter(|i| matches!(bytes.get(i - 2..=*i), Some([b'.' | b'?', b' ', next]) if next.is_ascii_uppercase()));
        let ends: Vec<usize> = starts.clone().map(|i| i - 2).collect();
        for sentence in ANY.iter().chain(own) {
            assert_eq!(
                solve(&format!("{prompt} {sentence}")),
                None,
                "at the end: {sentence} {prompt}"
            );
            for at in starts.clone().step_by(3).chain([0]) {
                let changed = format!("{}{sentence} {}", &prompt[..at], &prompt[at..]);
                assert_eq!(solve(&changed), None, "{changed}");
            }
        }
        for tail in TAILS {
            for at in ends.iter().step_by(2) {
                let changed = format!("{} {tail}{}", &prompt[..*at], &prompt[*at..]);
                assert_eq!(solve(&changed), None, "{changed}");
            }
        }
    }
}

#[test]
fn cistern_voices() {
    checked(
        &[
            ("Imagine a rainwater butt with two inlets and one outlet. The east inlet, on its own, fills the empty butt in 9 hours. The west inlet, on its own, fills it in 6 hours. The outlet, on its own, empties a full butt in 30 hours. All three run at constant rates, and the rates add and subtract in the obvious way. At 11:10 the butt is empty, and you open the east inlet and the outlet together. You open the west inlet at 12:15 and shut the outlet at 13:15. Nothing else is touched. At what time does the butt become full? Answer with the time only, as HH:MM.", "15:40"),
            ("Trying to plan a pool fill. Main tap: 5 hours to fill the empty pool by itself. Second tap: 20 hours to fill the empty pool by itself. Drain: 20 hours to empty the full pool by itself. Rates don't change, and you just add the taps and take off the drain. The pool is empty at 07:30 and that's when I turn the main tap on; the drain is shut. Second tap goes on at 08:10. At 08:45 the drain gets opened by mistake, and I shut it at 09:15. Both taps stay on till the pool is full. What time will the pool be full? Give me just the time, HH:MM.", "11:44"),
            ("Two hoses and a siphon are connected to an aquarium. Used alone, the thick hose fills the aquarium from empty in 6 hours, and the thin hose does so in 10 hours. Used alone, the siphon empties the aquarium from full in 10 hours. All three work at constant rates that add together. At 08:15 the aquarium is empty; the thick hose is turned on and the siphon is already running. The thin hose is turned on at 08:50. The siphon is stopped at 09:00. Both hoses then run until the aquarium is full. When does that happen? Give only the time, in the form HH:MM.", "12:30"),
            ("The settling basin will be filled during the morning shift. The river intake alone would fill the basin in 12 hours; the mains supply alone would fill it in 3 hours; the sludge outlet alone would empty it in 6 hours. These rates do not vary and may be added or subtracted. At 12:00 the basin will be empty and the river intake will be opened, the sludge outlet being shut. The mains supply will be opened at 12:50. Between 13:00 and 14:05 the sludge outlet will be open. The river intake and the mains supply will not be closed before the basin is full. At what time will that be? Reply in the form HH:MM.", "15:30"),
            ("The reservoir at the test site is supplied by a primary pump and a backup pump, and it can be emptied through a scour valve. Filling the empty reservoir takes 20 hours with the primary pump alone and 5 hours with the backup pump alone. Emptying the full reservoir takes 12 hours with the scour valve alone. All flow rates are constant and additive. The primary pump will be started at 10:45 with the reservoir empty and the scour valve closed. The backup pump will be started at 12:25. The scour valve will be opened at 12:35 for a test and closed at 13:20. Both pumps will be kept running until the reservoir is full. State the time at which the reservoir will be full, in HH:MM format.", "16:20"),
        ],
        &["One of the pipes is blocked.", "The tank is then emptied.", "Rain falls into the tank.", "The rates change later."],
    );
}

#[test]
fn crew_voices() {
    checked(
        &[
            ("Two typists share the typing of a manuscript. Miss Pell, on her own, would need 15 hours for it; Mr Dray, on his own, would need 10 hours. Both type at an unchanging speed, and when both are typing their speeds add. Miss Pell starts at 08:10. Mr Dray starts at 09:25. Miss Pell stops at 10:45 to answer the telephone and starts again at 11:30, while Mr Dray types straight through. At what time is the manuscript finished? Give the time in the form HH:MM.", "15:13"),
            ("Hi all, need a finish time for the hedge trimming. Alone, Bertil would need 21 hours for the hedge, Signe 14 hours and Otto 14 hours. Steady pace each, and the paces add when they work side by side. All three started at 08:25. Otto knocked off at 10:35 and went home. Bertil and Signe stopped for lunch at 12:15. Bertil got back to work at 13:00, Signe at 13:35, and they both carried on until the hedge was finished. What time was that? Reply HH:MM.", "16:37"),
            ("Vera, Tomasz and Imogen have been hired to varnish the floor of a sports hall. Vera would take 24 hours to do the whole floor alone, Tomasz 24 hours, and Imogen 16 hours. They work at constant rates, and their rates add when they work at the same time. All three start at 09:20. Imogen leaves at 10:30 and does not come back. Vera and Tomasz both stop for lunch at 11:30. Vera starts again at 11:50 and Tomasz at 13:05, and they work until the floor is finished. At what time is the floor finished? Give the answer as HH:MM only.", "21:25"),
            ("Two technicians, Yusuf and Ingrid, are to calibrate a batch of instruments. Yusuf requires 15 hours to calibrate the batch unassisted; Ingrid requires 10 hours. Their rates of work are constant and additive. Yusuf will commence at 08:20. Ingrid will join him at 09:20. Yusuf will be absent between 10:40 and 11:10; Ingrid will work without interruption. When will the calibration be completed? Reply with the time only (HH:MM).", "15:08"),
            ("Scheduling question. Nadia, Piotr and Sol have to catalogue the library. Nadia could do the whole job in 16 hours by herself, Piotr would also take 16 hours, and Sol would take 14 hours. They each work at a constant rate, and working together their rates add. Everyone starts at 07:00. Sol gets pulled onto another project at 08:10 and doesn't come back. Nadia and Piotr break for a meeting at 09:15. Nadia is back on it at 09:30 and Piotr at 10:10, and they keep going until the library is catalogued. When are they finished? Just the time in HH:MM.", "14:55"),
        ],
        &["They then do the job again.", "One of them works slowly.", "The job is twice as big.", "Part of the work is already done."],
    );
}

#[test]
fn zones_voices() {
    checked(
        &[
            ("Granny is coming to visit us in Oakhaven. Her plane left Tirana Bay at 17:45 on Thursday by the clocks there and it takes 12 hours 40 minutes to get here. Our clocks in Oakhaven are 9 hours ahead of the ones in Tirana Bay. What day of the week and what time will it be here in Oakhaven when she arrives? Please answer like this: Monday 06:10.", "Friday 15:25"),
            ("Suppose you set out from Aldmere on Monday at 06:55, Aldmere time, on a direct flight to Port Vance lasting 11 hours 20 minutes. Port Vance time is 7 hours behind Aldmere time. When you step off the plane the moment it lands, what day and time is it in Port Vance? Use the full name of the day and the 24-hour clock, as in Wednesday 04:15.", "Monday 11:15"),
            ("The non-stop flight from Arkhaven to New Tolsta takes 14 hours 30 minutes. New Tolsta is 11 hours ahead of Arkhaven. If a flight takes off from Arkhaven at 13:25 local time on Monday, what will the local weekday and time be in New Tolsta when it lands? Give the weekday in full followed by the time in 24-hour form, for instance Friday 08:15.", "Tuesday 14:55"),
            ("The consignment will leave Brackwater by air on Saturday at 20:50, Brackwater time. The first flight, to Osterlin, will last 7 hours 5 minutes. The consignment will be held at Osterlin for 5 hours 25 minutes and will then be flown to Tamsin Bay, a flight of 9 hours 15 minutes. Osterlin is 3 hours behind Brackwater. Tamsin Bay is 5 hours behind Osterlin. On which weekday, and at what local time, will the consignment arrive at Tamsin Bay? Reply in the form Sunday 11:45.", "Sunday 10:35"),
            ("Your aunt is flying from Greywick to Santa Olmo by way of Ferrin. She leaves Greywick on Friday at 23:05 local time and reaches Ferrin 5 hours 50 minutes later. She spends 2 hours 35 minutes there and then flies on to Santa Olmo, which takes 7 hours 15 minutes. Ferrin is 2 hours behind Greywick, and Santa Olmo is 4 hours behind Ferrin. On what day of the week, and at what local time, will she arrive in Santa Olmo? Answer in the style Thursday 09:20.", "Saturday 08:45"),
        ],
        &["The first flight is missed.", "The clocks there are wrong.", "The flight is one day later.", "A day has 20 hours here."],
    );
}

#[test]
fn drift_voices() {
    checked(
        &[
            ("Two stage clocks, a red one and a blue one. The red clock gains 2 minutes an hour. The blue clock loses 15 minutes an hour. Our stagehand set both of them right at 08:30. When the red clock said 11:15 he set the blue clock right again and left the red one as it was. What does the blue clock say when the red clock says 12:45? I want HH:MM.", "12:15"),
            ("There are two clocks on the wall of the village bakery. The big clock gains 10 minutes in every hour and the small clock loses 2 minutes in every hour. The baker sets both of them right at 04:00. As soon as the big clock shows 07:00 he sets the small clock right, but he can't reach the big clock, so he leaves it as it is. The small clock carries on losing 2 minutes in every hour. What does the small clock show when the big clock shows 14:25? Write the time as HH:MM.", "12:43"),
            ("Suppose clock X runs fast, gaining 3 minutes each true hour, and clock Y runs slow, losing 12 minutes each true hour. You set both of them right at 05:00. Later, at the moment clock Y reads 07:50, you set clock X right again and do nothing to clock Y. Clock X still gains 3 minutes each true hour. What time does clock X read when clock Y reads 13:50? Give HH:MM.", "16:25"),
            ("Lab timers. Timer A and timer B were both synced to the correct time at 07:30. Timer A gains exactly 15 minutes in each true hour, timer B loses exactly 5 minutes in each true hour, always at the same rate. At the moment timer A read 16:15, only timer B was corrected to the true time, and it kept losing at its old rate. What did timer B read when timer A read 21:15 the same day? Answer in HH:MM.", "18:10"),
            ("Clock J gains 5 minutes in every true hour, and clock K loses 10 minutes in every true hour. Both are set correctly at 05:00. At the moment when clock K shows 09:20, clock J is set to the correct time again; clock K is not touched. Clock J continues to gain 5 minutes in every true hour. What time does clock J show at the moment when clock K shows 12:10? Give your answer as HH:MM.", "13:53"),
        ],
        &["The clocks are swapped.", "One of the clocks stops.", "The clocks run at the same rate.", "The first clock is never read."],
    );
}

#[test]
fn recurring_voices() {
    checked(
        &[
            ("Our family reunion is always on the last Sunday of June. My aunt has worked out that New Year's Day in 2031 is a Wednesday, and she says that 2032 will be a leap year. Going by the ordinary calendar, what date is the reunion in 2032? Write it as YYYY-MM-DD.", "2032-06-27"),
            ("A village holds its cheese-rolling contest on the first Monday of May every year. You are told that 1 January 2039 is a Saturday and that 2040 is a leap year. Work out the date of the contest in 2040, using the ordinary calendar. Write the date as YYYY-MM-DD.", "2040-05-07"),
            ("Does anyone know when the model railway show is in 2036? It runs every year on the last Saturday of November. 1 January 2035 is a Monday, and 2036 is a leap year (usual calendar rules). YYYY-MM-DD please, no extra text.", "2036-11-29"),
            ("Every year the bell of Saint Orwin is rung on the fourth Monday of October. You may use the fact that 1 January 2030 is a Tuesday and that 2032 is a leap year. On which date will the bell be rung in 2032? Write the date as YYYY-MM-DD.", "2032-10-25"),
            ("The annual general meeting is held on the third Thursday of April. 1 January 2044 is a Friday. 2044 is a leap year. State the date of the annual general meeting in 2045 in the format YYYY-MM-DD.", "2045-04-20"),
        ],
        &["This year it is a week later.", "The calendar is a day out.", "It is held twice.", "The rule changed that year."],
    );
}

#[test]
fn workdays_voices() {
    checked(
        &[
            ("Mum took Grandad's watch to the jeweller on Thursday 26 August 2027. The jeweller works Monday to Friday and he is closed on 30 August. He told her the watch would be ready on the 11th working day after the day she brought it in, and that day doesn't count. On what date will the watch be ready? The date as YYYY-MM-DD, please.", "2027-09-13"),
            ("A tailor who works Monday to Friday takes your measurements on Monday 22 March 2027 and promises the suit on the 9th working day after that day. His shop is closed on 26 March and 29 March. The day of the measurements is not counted. On which date will the suit be ready? Answer in the form YYYY-MM-DD.", "2027-04-06"),
            ("Dropped my car at the garage on Monday 21 August 2028. They only work weekdays, Monday to Friday, and they're also shut on 28 August. The car will be ready on the 7th working day after the drop-off day; the drop-off day isn't counted. Which date is that? Just YYYY-MM-DD.", "2028-08-31"),
            ("A translation agency receives a contract on Monday 6 July 2026 and must return it on the 17th working day after that. The agency's working days are Monday to Friday, but it does not work on 20 July or 21 July. The day on which the contract is received is not counted. Find the date on which the contract must be returned and write it as YYYY-MM-DD.", "2026-07-31"),
            ("Invoices are paid on the 12th working day after the day on which they are received. The accounts department works Monday to Friday and will be closed on 25 December, 26 December and 1 January. An invoice will be received on Wednesday 13 December 2028. The day of receipt is not counted. On what date will the invoice be paid? Reply with the date in YYYY-MM-DD format.", "2029-01-03"),
        ],
        &["The holidays do not count.", "The first day counts.", "Work on that day does not count.", "One more day is needed."],
    );
}

#[test]
fn trains_voices() {
    checked(
        &[
            ("The train round. It is 255 km from Tolby to Marsk. The Tolby train sets out for Marsk at 09:35 at 75 km/h, but it stops for 5 minutes when it has gone 62 km. The Marsk train sets out for Tolby at 10:30 at 100 km/h and never stops. There are two tracks. When do the two trains meet? HH:MM.", "11:36"),
            ("The distance by rail from Wick End to Saltburn Cross is 220 km. A goods train leaves Wick End at 10:30 at 60 km/h, but 41 km from Wick End it is held for 30 minutes before going on at 60 km/h. A passenger train also leaves at 10:30, from Saltburn Cross, and comes the other way at 140 km/h with no stops. Each train has its own track. When do they meet? Answer with HH:MM only.", "11:45"),
            ("Help with a puzzle: it's 380 km by rail from Tolland to Merrow, with a track for each direction. The steam special leaves Tolland at 08:50 heading for Merrow at 80 km/h, but has to wait 7 minutes at a crossing 103 km from Tolland before continuing at 80 km/h. The express leaves Merrow at 09:40 heading for Tolland at a steady 96 km/h, non-stop. At what time do the trains meet? Answer HH:MM only.", "11:30"),
            ("The railway from Pryor's Landing to Wexcombe is 385 km long. A freight train leaves Pryor's Landing at 08:35 and runs at a constant 75 km/h, apart from a 13-minute halt at Hobb Lane, which is 116 km from Pryor's Landing. An express leaves Wexcombe at 08:15 and runs at a constant 80 km/h, with no halts. They travel towards each other on parallel tracks. At what time do they meet? Give the time only, as HH:MM.", "11:00"),
            ("Rail movement summary. Line: Corrie to Stanhope, 360 km, one track in each direction. Northbound service: departs Corrie 09:05, speed 50 km/h, 13-minute stop 42 km from Corrie, then 50 km/h to Stanhope. Southbound service: departs Stanhope 09:30, speed 100 km/h, no stops. Required: the time at which the two services pass. Format: HH:MM.", "11:50"),
        ],
        &["The first train is late.", "The line is closed.", "The train turns back.", "Both trains stop twice."],
    );
}

#[test]
fn timetable_voices() {
    checked(
        &[
            ("The travel round. You must get from Mossley to Kirk Vale. First take the tram to Dunholm: trams go every 18 minutes from 06:12 and take 25 minutes. Then take the bus to Kirk Vale: buses go every 30 minutes from 06:20 and take 41 minutes. You need 6 minutes to walk from the tram to the bus, and a bus that leaves the very minute you arrive can be caught. You are at the tram stop in Mossley at 08:20. What is the earliest you can be in Kirk Vale? HH:MM.", "10:01"),
            ("My aunt lives in Farley End and getting there is an adventure. The first bus from Copsewood to Ripton is at 07:00 and there is one every 35 minutes after that; it takes 27 minutes. From Ripton you take the train to Hythe Cross, at 07:15 and every 20 minutes after that, which takes 38 minutes. From Hythe Cross you take the ferry to Farley End, at 20 and 50 minutes past every hour, which takes 18 minutes. You need 4 minutes to change from the bus to the train and 9 minutes to change from the train to the ferry. If you are ready when something leaves, you can catch it. I shall be at the bus stop in Copsewood at 10:05. What is the earliest time I can be in Farley End? HH:MM is fine.", "12:38"),
            ("It is 10:40 and you are standing on the pier at Skerry. A ferry goes from Skerry to Holm at 15 and 50 minutes past every hour; the crossing lasts 32 minutes. From Holm a bus goes to Tarrant at 5, 25 and 45 minutes past every hour; the drive lasts 38 minutes. You need 8 minutes to walk from the ferry to the bus stop. If you arrive exactly when something is leaving, you still catch it. How early can you be in Tarrant? Give the time as HH:MM.", "12:23"),
            ("What's the earliest I can be in Sandwick? I'll be at the bus stop in Corby Green at 09:25. Buses from Corby Green to Lyle go at 06:15 and every 35 minutes after that and take 28 minutes. Trains from Lyle to Sandwick go at 06:50 and every 25 minutes after that and take 47 minutes. It takes me 9 minutes to change from the bus to the train, and I can catch a train if I'm there at or before the time it leaves. HH:MM only please.", "11:22"),
            ("To reach the island of Skarra from Inverly, one takes a coach to Port Neath and then a ferry to Skarra. Coaches leave Inverly at 07 and 37 minutes past each hour and take 41 minutes to reach Port Neath. Ferries leave Port Neath at 20 minutes past each hour and take 55 minutes to reach Skarra. Getting from the coach to the ferry takes 10 minutes. A passenger who is ready exactly at a departure time can still board. If you are at the coach stop in Inverly at 11:15, what is the earliest time you can be in Skarra? Give the time as HH:MM.", "14:15"),
        ],
        &["The last service is cancelled.", "The bus is late.", "You miss the first one.", "The next one is missed."],
    );
}
