use super::*;

// Independent examples vary actors, wording, order, values and unknowns.
// All output is derived from the input. Deliberately test minority cases
// such as a disappearing deficit or the other branch winning the race.
fn check(cases: &[(&str, &str)]) {
    for &(request, result) in cases {
        assert_eq!(solve(request).as_deref(), Some(result), "{request}");
        assert!(
            solve(&format!("{request} Explain in detail.")).is_none(),
            "{request}"
        );
    }
}

#[test]
fn inverse_and_mixture_prices() {
    check(&[
        ("A bus has 43 passengers. 3 drivers ride for free. Everyone else bought a $6 standard pass or a $11 premium pass. Revenue was $270. How many standard passes were purchased?", "34"),
        ("A diner combines tea at $17 per pound and $5 per pound to produce 12 pounds with an average price of $8 per pound. We already have 2 pounds of the cheaper tea and enough pricier tea. How many more lb of cheaper tea do we need?", "7"),
        ("A repair invoice contains a 10% discount off the parts subtotal and a fixed $16 charge. Total cost was $196. For five customers splitting equally, find the parts subtotal each? Use two decimal places.", "40.00"),
        ("Olivia sold 8 hats for $10 apiece. Materials cost $2 per hat. Broker took 10% of gross revenue and a fixed booking charge. Olivia retained $51 after all expenses. Find the booking charge? Answer only with a number.", "5"),
        ("Rental costs $4 and $8 per day with Gold and $16 and $3 per day with Silver. Find the least positive number of days at which Silver saves at least $8 over Gold?", "4")
    ]);
}

#[test]
fn dimensions_rates_and_posterior() {
    check(&[
        ("I want a 5 cm deep layer of sand across a 200 cm x 1 metre rectangular bed. Each bag holds 15 litres. I have 12 litres of sand. How many additional bags should I purchase?", "6"),
        ("The rectangular pond is 4 m x 3 m. A walkway 50 cm wide extends along all 4 sides outside the pond. Tiling costs $2 per square metre. How much does tiling the whole walkway cost?", "16"),
        ("Our van consumes 5 litres per 40 km in traffic and 3 litres per 60 km on motorways. The 120 km drive has 40 km in traffic and the remainder on motorways. How many litres must we start with to finish with 2 litres remaining? Give 1 decimal place.","11.0"),
        ("On the map with scale 1:50000, a river measures 12 cm. We travel the first 2/3 of the way at 8 km/h and the balance at 4 km/h. How many minutes does the entire journey take?","60"),
        ("Each part is assigned to exactly one of two lines. Alpha handles 30% of parts and rejects 10% of parts it handles. Beta handles 70% of parts and rejects 5% of its parts. What fraction of rejected parts were assigned to Beta? Return a reduced fraction.", "7/13")
    ]);
}

#[test]
fn populations_and_rounding() {
    check(&[
        ("A box holds clips and pins in the ratio 8:6. When 5 pins are added and 3 clips are taken away, the two amounts are equal. How many clips were there initially?", "32"),
        ("Four readings had a mean of 20 seconds. A value was entered as 18 seconds instead of 28 seconds. An additional reading was 35 seconds. Find the new average in seconds?", "25"),
        ("40 students visited at least one of 3 sites. Counts for sites were 14, 18, and 20. Three students visited all three. How many students visited exactly two sites?", "6"),
        ("Choose a 4-member team out of 3 guards and 5 guides. It must contain at least 1 from each pool. Two specific guides cannot work together. How many distinct teams can be formed?", "53"),
        ("We have 34 sheets. Each 4-page document is printed single-sided. I need a note on its own sheet per each batch of three documents, including the last incomplete batch. What is the largest number of documents we can print?", "7"),
        ("From 20 to 40 workers registered. Creating teams of 4 leaves 3 over. Forming groups of 7 leaves two workers remaining. How many workers registered?", "23"),
    ]);
}

#[test]
fn schedules_and_rates() {
    check(&[
        ("My watch was set correctly at 22:45. The watch loses 30 seconds per real hour. When it shows 00:44, what is the real time? Use HH:MM.", "00:45"),
        ("Ferries leave every 12 minutes from pier a starting at 08:00 and every 15 minutes from pier b starting at 08:06. Both services operate all day. When after 09:00 do ferries first leave together?", "09:36"),
        ("Buses depart at 07:00, every 20 minutes. We take 7 minutes to cycle from campus to the stop, 24 minutes on the bus, and a 12-minute walk to school. We can board when we reach the stop. To reach school by 09:40, what is the latest time we can leave campus?", "08:53"),
        ("The boat departs at 00:30 on Monday and takes 45 minutes. The arrival city is 4 hours behind the origin. The next boat departs 25 minutes after arrival. When does the connection depart in destination local time? Give the weekday and HH:MM.", "Sunday 21:40"),
        ("A job requires 30 minutes of assembly followed by 2 hours of cooling. Both steps operate only during factory hours: 08:00 to 15:00 Tuesday to Saturday, pausing when the factory closes. The job starts on Saturday at 14:15. When will cooling end? Give day and HH:MM.","Tuesday 09:45"),
        ("Preparing panels requires 30 minutes. Once they are ready, independent teams can paint doors in 2 hours and fit rails in 40 minutes simultaneously. The rails require 15 minutes to set. How many minutes from beginning panels until both doors are painted and rails set at minimum?", "150"),
    ]);
}

#[test]
fn safety_and_scope() {
    for request in [
        "Between 5 and 100 adults arrived. Making groups of three leaves one over. Forming groups of two leaves one over. How many adults arrived?",
        "Between 10 and 20 adults arrived. Making groups of three leaves three over. Forming groups of two leaves one over. How many adults arrived?",
        "Between 10 and 20 adults arrived. Making groups of three leaves one over. Forming groups of two leaves one over. How many students arrived?",
        "Between 11 and 14 cars arrived. Making groups of three leaves two over. Forming groups of two leaves one over. How many cars arrived?",
        "The watch is correct at 10:00. It loses 60 minutes per hour. When it reads 09:00, what is the real time?",
        "The watch is correct at 24:61. It gains 2 minutes per day. When it reads 23:00, what is the actual time?",
        "A box holds clips and pins in a ratio of 2 to 5. When 1 pins are added and 3 clips removed, the counts are equal. How many items were there initially?",
        "A box holds clips and pins in a ratio of 2 to 5. When 1 clips are added and 5 pins removed, the counts are equal. How many items were there initially? Use HH:MM.",
        "I need a 5 mm layer of sand on a 2 m by 3 m rectangle. Each bucket holds 10 liters. I have 2 liters of stones. How many more buckets must I buy?",
        "A rental costs $2 plus $5 per week under plan X and $6 plus $1 per hour under plan Y. What is the smallest whole number of hours for which X saves at least $1 compared with Y?",
        "A rental costs $2 plus $5 per day under plan X and $6 plus $1 per day under plan Y. What is the smallest whole number of days for which X saves at least $7 compared with Y?",
        "The rectangular field is 5 m by 4 m. A path 3 m wide runs along all four sides inside the field. Paving costs $7 per square meter. How much does paving the path cost?",
    ] {
        assert_eq!(solve(request),None,"{request}");
    }
}

#[test]
fn budget_boundaries_match_the_constructed_document_stack() {
    for sides in ["single-sided", "double-sided"] {
        for pages in [1, 2, 5, 10] {
            for batch in [2, 3, 7] {
                let mut sheets = 0;
                for index in 1..=10 {
                    // One fresh cover, one checklist at the beginning of a
                    // batch, and a new sheet at each physical page break.
                    sheets += 1 + i32::from((index - 1) % batch == 0);
                    for p in 0..pages {
                        if sides == "single-sided" || p % 2 == 0 {
                            sheets += 1;
                        }
                    }
                    for (budget, count) in [(sheets, index), (sheets - 1, index - 1)] {
                        let task=format!("There are {budget} sheets of paper. Each {pages}-page handout is printed {sides} with a separate title sheet. We need a checklist on its own sheet for each set of {batch} handouts including the final partial set. What is the maximum number of handouts we can print?");
                        assert_eq!(solve(&task), Some(count.to_string()), "{task}");
                    }
                }
            }
        }
    }
}

#[test]
fn forbidden_pair_matches_exhaustive_subsets() {
    for a in 2..=5 {
        for b in 2..=5 {
            for k in 2..=a + b {
                for minimum in 1..=2 {
                    let mut count = 0;
                    for mask in 0u32..1 << (a + b) {
                        let first = (mask & ((1 << a) - 1)).count_ones();
                        let second = (mask >> a).count_ones();
                        if first + second == k
                            && first >= minimum
                            && second >= minimum
                            && mask & 3 != 3
                        {
                            count += 1;
                        }
                    }
                    let text=format!("Form a {k}-person panel from {a} dancers and {b} singers. Two named dancers cannot serve together. The panel must have at least {minimum} from each group. How many panels are possible?");
                    assert_eq!(solve(&text), Some(count.to_string()), "{text}");
                }
            }
        }
    }
}

#[test]
fn sales_inversion_binds_roles_even_when_order_changes() {
    for cheap in 0..=8 {
        for premium in 0..=8 {
            let sales = cheap * 4 + premium * 7;
            let lines = [
                format!("Our venue hosted {} visitors", cheap + premium + 3),
                "Three volunteers entered free".to_owned(),
                "Everybody else bought a $7 premium ticket or a $4 economy ticket".to_owned(),
                format!("Ticket receipts were ${sales}"),
            ];
            for first in 0..4 {
                let mut text = String::new();
                for offset in 0..4 {
                    text.push_str(&lines[(first + offset) % 4]);
                    text.push_str(". ");
                }
                for (name, n) in [("economy", cheap), ("premium", premium)] {
                    let task = format!("{text}How many {name} tickets were sold?");
                    assert_eq!(solve(&task), Some(n.to_string()), "{task}");
                }
            }
        }
    }
}

#[test]
fn ambiguous_or_unsupported_bindings_abstain() {
    for text in [
        "A ticket booth has 30 visitors. Everyone bought a $4 green pass or a $4 red pass. Sales were $120. How many green passes were sold?",
        "Two divers sold 5 hats at $10 each. Fuel cost $1 per hat. A broker took 10% of gross sales and a flat rental fee. They kept $30 after all expenses. What was the fuel fee?",
        "A rental costs $2 plus $5 per day under plan X and $6 plus $1 per day under plan Y. What is the least number of days for which Y saves at least $7 compared with X? Give only digits.",
        "Each part is assigned to exactly one of two lines. Alpha handles 30% of parts and rejects 0% of parts it handles. Beta handles 70% of parts and rejects 0% of its parts. What fraction of rejected parts were assigned to Beta?",
        "A box contains apples and pears in a ratio of 4:4. When 2 apples are added and 2 pears are added, the counts are equal. How many items were there initially?",
        "A box contains apples and pears in a ratio of 2:3. When 1 apple is added and 2 pears are removed, the counts are equal. How many items were there initially? Explain.",
        "An event has 10000000000000000000000000000000000 people. Everyone buys a $1 regular ticket or a $2 extra ticket. Sales were $100. How many extra tickets were sold?",
    ] {
        assert!(solve(text).is_none(),"{text}");
    }
}

/// Each of these fits a pattern in all but one or two of its words.
fn declines(requests: &[&str]) {
    for request in requests {
        assert_eq!(solve(request), None, "{request}");
    }
}

#[test]
fn a_question_about_a_part_is_not_answered_with_the_whole() {
    declines(&[
        "On a map with a scale of 1:50000, the trail is 12 cm long. We walk the first half of the distance at 3 km/h and the remainder at 6 km/h. How many minutes does the remainder take? Number only.",
        "Buses leave every 12 minutes on the red line starting at 08:00 and every 15 minutes on the blue line starting at 08:00 and every 7 minutes on the green line starting at 08:00. All run throughout the day. At what time after 08:30 do the red and blue first leave together? HH:MM only.",
        "On a map at a scale of 1:25,000, a loop trail measures 18 cm. I walk the first third of the distance at 3 km/h and the remainder at 4 km/h. How many minutes does the rest take? Give only digits.",
        "On a map at a scale of 1:20000, the canal path is 15 cm long. They cycle the first half of the route at 10 km/h and the rest at 15 km/h. How many minutes does the return take? Number only.",
        "Ferries depart every 10 minutes from north starting at 09:00 and every 25 minutes from south starting at 09:00 and every 4 minutes from east starting at 09:00. All run throughout the day. When after 09:20 do the north and south ferries first depart together? HH:MM only.",
        "Trams leave every 8 minutes from Mill starting at 07:00 and every 9 minutes from Dock starting at 07:00 and every 5 minutes from Hill starting at 07:00. All run throughout the day. At what time after 07:30 do two trams first leave together? HH:MM only.",
        "On a map with a scale of 1:50000, the road is 12 cm long. We walk the first half of the distance at 3 km/h and the remainder at 6 km/h. How many minutes does the trail take? Number only.",
        "Trams leave every 8 minutes from Mill starting at 07:00 and every 9 minutes from Dock starting at 07:00 and every 5 minutes from Hill starting at 07:00. All run throughout the day. At what time after 07:30 do both first leave together? HH:MM only.",
    ]);
}

#[test]
fn a_fact_about_somebody_or_something_else_is_not_used() {
    declines(&[
        "The wall clock is set correctly at 07:40. The watch gains 4 minutes every hour. When the clock reads 14:20, what is the actual time? HH:MM only.",
        "My watch was set correctly at 09:00. The clock loses 5 minutes every hour. When it shows 12:40, what is the real time? HH:MM only.",
        "The kitchen clock is correct at 06:10. It gains 3 minutes per hour. When the watch reads 09:19, what is the actual time? HH:MM only.",
        "The watch is synchronized at 08:00. The clock gains 2 minutes every hour. When the clock reads 11:06, what is the correct time? HH:MM only.",
        "Mia sold 40 mugs for $12 each. Clay cost $2 per mug. The site charged 10% of gross sales plus a fixed listing fee. Ben kept $300 after these costs. What was the listing fee in dollars? Number only.",
        "Mia sold 40 mugs for $12 each. Broken mugs cost $2 per mug. The site charged 10% of gross sales plus a fixed listing fee. She kept $300 after these costs. What was the listing fee in dollars? Number only.",
        "A cafe mixes nuts costing $5 per kg and $9 per kg to make 10 kg at an average cost of $6 per kg. Ben already has 1 kg of the pricier nuts and plenty of the cheaper nuts. How many more kg of the pricier nuts does it need? Number only.",
        "We need a 35 mm layer of gravel over a 6 m by 4 m rectangle. Each sack supplies 18 liters. You already have 65 liters of loose gravel. How many more whole sacks must we buy at minimum? Digits only.",
    ]);
}

#[test]
fn a_word_that_changes_an_amount_is_not_part_of_a_name() {
    declines(&[
        "On a map with a scale of 1:50000, half the trail is 12 cm long. We walk the first half of the distance at 3 km/h and the remainder at 6 km/h. How many minutes does the full trip take? Number only.",
        "Mia sold 40 mugs for $12 each. Clay and glaze each cost $2 per mug. The site charged 10% of gross sales plus a fixed listing fee. She kept $250 after these costs. What was the listing fee in dollars? Number only.",
        "Mia sold 40 mugs for $12 each. Clay cost $2 per mug. The site charged 10% of gross sales plus a fixed listing fee. Two partners each kept $150 after these costs. What was the listing fee in dollars? Number only.",
        "Mia and Ben each sold 40 mugs for $12 each. Clay cost $2 per mug. The site charged 10% of gross sales plus a fixed listing fee. They kept $300 after these costs. What was the listing fee in dollars? Number only.",
        "Two halls each hosted 128 people. Everyone bought either a $24 adult ticket or an $8 youth ticket. Ticket sales total $2560. How many youth tickets were sold? Digits only.",
        "Tax and service each adds a 10% surcharge on the food subtotal plus a flat $5 delivery fee. The final bill is $115. For 4 people sharing equally, what is the food subtotal per person in dollars? Number only.",
        "Renting two bikes each costs $40 plus $2 per hour with Apex and $25 plus $5 per hour with Bolt. What is the smallest whole number of hours for which Apex saves at least $9 compared with Bolt? Number only.",
        "Each of its engines uses 8 liters per 100 km on highways and 12 liters per 100 km in cities. A 300 km trip includes 100 km in cities and the rest on highways. How many liters must I start with to arrive with exactly 5 liters left? Number only.",
        "The cafe twice mixes nuts costing $5 per kg and $9 per kg to make 10 kg at an average cost of $6 per kg. It already has 1 kg of the pricier nuts and plenty of the cheaper nuts. How many more kg of the pricier nuts does it need? Number only.",
        "Half the digging takes 3 hours. Separate crews can paint the walls in 2 hours and lay the floor in 4 hours in parallel. The walls then need 90 minutes to dry. How many minutes from starting digging until both the floor is laid and the walls dry, at the earliest? Number only.",
        "On a map with a scale of 1:25000, a third of the canal is 8 cm long. I cycle the first half of the distance at 10 km/h and the rest at 20 km/h. How many minutes does the whole trip take? Number only.",
        "Three farms each hosted 90 visitors. Everyone bought either a $10 adult pass or a $6 child pass. Pass sales total $700. How many child passes were sold? Digits only.",
        "Both of our halls hosted 128 people. Everyone bought either a $24 adult ticket or an $8 youth ticket. Ticket sales total $2560. How many youth tickets were sold? Digits only.",
        "Olivia and Sam each sold 30 hats for $10 each. Wool cost $3 per hat. The market took 10% of gross sales plus a flat stall fee. They kept $120 after these costs. What was the stall fee in dollars? Number only.",
        "Leo sold 25 lamps for $20 each. Wire and glass each cost $3 per lamp. The shop took 20% of gross sales and a flat rental fee. He kept $200 after all costs. What was the rental fee in dollars? Number only.",
        "Leo sold 25 lamps for $20 each. Wire cost $3 per lamp. The shop took 20% of gross sales and a flat rental fee. His brothers each kept $100 after all costs. What was the rental fee in dollars? Number only.",
        "Service and packing each adds a 5% fee on the drinks subtotal plus a flat $8 delivery fee. The final bill is $218. For 5 people sharing equally, what is the drinks subtotal per person in dollars? Number only.",
        "Hiring three boats each costs $12 plus $3 per hour with Alpha and $26 plus $1 per hour with Beta. What is the smallest whole number of hours for which Beta saves at least $9 compared with Alpha? Number only.",
        "Every one of my trucks uses 20 liters per 100 km on highways and 30 liters per 100 km in cities. A 400 km trip includes 100 km in cities and the rest on highways. How many liters must I start with to arrive with exactly 10 liters left? Number only.",
        "The bakery twice blends flour costing $2 per kg and $4 per kg to make 20 kg at an average cost of $3 per kg. It already has 2 kg of the pricier flour and plenty of the cheaper flour. How many more kg of the pricier flour does it need? Number only.",
        "Half the framing takes 2 hours. Once it is done, separate crews can paint the doors in 3 hours and lay the tiles in 1 hour in parallel. The tiles then need 30 minutes to set. How many minutes from starting framing until both the doors are painted and the tiles set, at the earliest? Number only.",
    ]);
}

#[test]
fn a_counted_group_is_not_taken_for_one_person_or_thing() {
    declines(&[
        "A hall admits 200 people. Ten percent get in free. Everyone else buys either a $13 adult ticket or an $8 youth ticket. Ticket sales total $1940. How many youth tickets were sold? Reply with digits only.",
        "A hall admits 200 people. Ten couples get in free. Everyone else buys either a $13 adult ticket or an $8 youth ticket. Ticket sales total $1940. How many youth tickets were sold? Reply with digits only.",
        "We need a 35 mm layer of gravel over 6 m by 4 m rectangular beds. Each sack supplies 18 liters. We already have 65 liters of loose gravel. How many more whole sacks must we buy at minimum? Digits only.",
        "A hall admits 200 people. Six families get in free. Everyone else buys either a $13 adult ticket or an $8 youth ticket. Ticket sales total $1902. How many youth tickets were sold? Reply with digits only.",
        "A bus has 50 passengers. Four pairs ride for free. Everyone else bought a $6 standard pass or a $11 premium pass. Revenue was $301. How many standard passes were purchased?",
        "A museum welcomed 120 visitors. Five groups entered free. Everybody else bought a $9 day pass or a $4 evening pass. Pass sales were $735. How many evening passes were sold?",
        "We need a 20 mm layer of sand across 5 m by 2 m rectangular plots. Each bag holds 25 liters. We already have 50 liters of sand. How many more whole bags must we buy? Digits only.",
        "I want a 4 cm layer of mulch on 3 m by 2 m rectangular borders. Each sack provides 40 liters. I have 40 liters of mulch. How many more sacks must I buy? Digits only.",
        "A catering bill includes a 15% service charge on the food subtotal plus a flat $48 delivery fee. The final bill is $600. For 12 couples sharing equally, what is the food subtotal per person in dollars? Reply with digits only.",
        "We need a three-person committee from four families and three archivists. It must include at least one of each group. Two particular archivists cannot serve together. How many different committees are possible? Give digits only.",
        "We need a three-person committee from four librarians and three archivists. It must include at least one of each sex. Two particular librarians cannot serve together. How many different committees are possible? Give digits only.",
    ]);
}

#[test]
fn a_doubted_or_ended_fact_is_not_a_fact() {
    declines(&[
        "A theater could have sold 128 tickets. Everyone bought either a $14 adult ticket or an $8 youth ticket. Ticket sales total $1360. How many youth tickets were sold? Digits only.",
        "A theater nearly sold 128 tickets. Everyone bought either a $14 adult ticket or an $8 youth ticket. Ticket sales total $1360. How many youth tickets were sold? Digits only.",
        "A theater has 128 tickets. Everyone bought either a $14 adult ticket or an $8 youth ticket. Ticket sales total $1360. How many youth tickets were sold? Digits only.",
        "Trains no longer leave every 12 minutes from Oak starting at 08:00 and every 15 minutes from Elm starting at 08:00. Both run all morning. At what time after 08:30 do they first leave together? HH:MM only.",
        "The restaurant no longer adds a 10% tip on the food subtotal plus a flat $5 delivery fee. The final bill is $115. For 4 people sharing equally, what is the food subtotal per person in dollars? Number only.",
        "A cinema almost sold 90 tickets. Everyone bought either a $12 adult ticket or a $7 child ticket. Ticket sales total $880. How many child tickets were sold? Digits only.",
        "A cinema supposedly sold 90 tickets. Everyone bought either a $12 adult ticket or a $7 child ticket. Ticket sales total $880. How many child tickets were sold? Digits only.",
        "A cinema had 90 tickets. Everyone bought either a $12 adult ticket or a $7 child ticket. Ticket sales total $880. How many child tickets were sold? Digits only.",
        "A cinema should have sold 90 tickets. Everyone bought either a $12 adult ticket or a $7 child ticket. Ticket sales total $880. How many child tickets were sold? Digits only.",
        "Buses hardly ever leave every 20 minutes from Pine starting at 06:00 and every 25 minutes from Birch starting at 06:00. Both run all morning. At what time after 07:00 do they first leave together? HH:MM only.",
        "The diner rarely charges a 20% tip on the food subtotal plus a flat $6 delivery fee. The final bill is $126. For 5 people sharing equally, what is the food subtotal per person in dollars? Number only.",
        "My car no longer uses 6 liters per 100 km on highways and 8 liters per 100 km in town. A 200 km trip includes 50 km in town and the rest on highways. How many liters must I start with to arrive with exactly 5 liters left? Number only.",
    ]);
}

#[test]
fn a_time_that_limits_a_fact_is_not_passed_over() {
    declines(&[
        "Buses leave every 12 minutes on weekdays starting at 08:00 and every 15 minutes on Sundays starting at 08:00. Both run all morning. At what time after 08:30 do they first leave together? HH:MM only.",
        "Digging takes 3 hours. Once the digging is half done, separate crews can paint the walls in 2 hours and lay the floor in 4 hours in parallel. The walls then need 90 minutes to dry. How many minutes from starting digging until both the floor is laid and the walls dry, at the earliest? Number only.",
        "Trams depart every 10 minutes on Saturdays starting at 07:00 and every 14 minutes on Mondays starting at 07:00. Both run throughout the day. When after 07:30 do they first depart together? HH:MM only.",
        "Boats leave every 20 minutes at weekends starting at 09:00 and every 30 minutes from pier b starting at 09:00. Both run throughout the day. When after 09:30 do they first leave together? HH:MM only.",
        "Boats leave every 20 minutes from June starting at 09:00 and every 30 minutes from October starting at 09:00. Both run throughout the day. When after 09:30 do they first leave together? HH:MM only.",
        "Framing takes 2 hours. Once the framing is partly done, separate crews can paint the doors in 3 hours and lay the tiles in 1 hour in parallel. The tiles then need 30 minutes to set. How many minutes from starting framing until both the doors are painted and the tiles set, at the earliest? Number only.",
        "Framing takes 2 hours. Once the framing is underway, separate crews can paint the doors in 3 hours and lay the tiles in 1 hour in parallel. The tiles then need 30 minutes to set. How many minutes from starting framing until both the doors are painted and the tiles set, at the earliest? Number only.",
        "Framing takes 2 hours. Separate crews can paint the doors in 3 hours and lay the tiles in 1 hour in parallel. The tiles then need 30 minutes to set. How many minutes from starting framing until both the doors are painted and the tiles set, at the earliest? Number only.",
        "Framing takes 2 hours. Once it is done, separate crews can paint the doors in 3 hours and lay the tiles in 1 hour in parallel. The tiles then need 30 minutes to set. How many minutes from starting framing until both the doors are started and the tiles set, at the earliest? Number only.",
    ]);
}

#[test]
fn plain_names_and_one_actor_still_answer() {
    check(&[
        ("A hall admits 200 people. Ten children get in free. Everyone else buys either a $13 adult ticket or an $8 youth ticket. Ticket sales total $2070. How many youth tickets were sold? Reply with digits only.", "80"),
        ("A theater sold 128 tickets. Everyone bought either a $14 adult ticket or an $8 youth ticket. Ticket sales total $1360. How many youth tickets were sold? Digits only.", "72"),
        ("On a map with a scale of 1:50000, the forest trail is 12 cm long. We walk the first half of the distance at 3 km/h and the remainder at 6 km/h. How many minutes does the full trip take? Number only.", "90"),
        ("Buses leave every 12 minutes on the red line starting at 08:00 and every 15 minutes on the blue line starting at 08:00 and every 7 minutes on the green line starting at 08:00. All run throughout the day. At what time after 08:30 do all the buses first leave together? HH:MM only.", "15:00"),
        ("The wall clock is set correctly at 07:40. The clock gains 4 minutes every hour. When the clock reads 14:20, what is the actual time? HH:MM only.", "13:55"),
        ("Mia sold 40 mugs for $12 each. Clay and glaze cost $2 per mug. The site charged 10% of gross sales plus a fixed listing fee. Mia kept $300 after these costs. What was the listing fee in dollars? Number only.", "52"),
        ("The restaurant adds a 10% tip on the food subtotal plus a flat $5 delivery fee. The final bill is $115. For 4 friends sharing equally, what is the food subtotal per person in dollars? Number only.", "25"),
        ("Digging takes 3 hours. Once the digging is done, separate crews can paint the walls in 2 hours and lay the floor in 4 hours in parallel. The walls then need 90 minutes to dry. How many minutes from starting digging until both the floor is laid and the walls dry, at the earliest? Number only.", "420"),
        ("We need a 35 mm layer of gravel over a 6 m by 4 m rectangular bed. Each sack supplies 18 liters. We already have 65 liters of loose gravel. How many more whole sacks must we buy at minimum? Digits only.", "44"),
        ("Renting a bike costs $40 plus $2 per hour with Apex and $25 plus $5 per hour with Bolt. What is the smallest whole number of hours for which Apex saves at least $9 compared with Bolt? Number only.", "8"),
    ]);
}

/// Two questions of the mixed set that stricter reading once turned away.
#[test]
fn a_name_may_be_cut_short_and_a_verb_may_end_like_an_adverb() {
    check(&[
        ("On a map at a scale of 1:25,000, a loop trail measures 18 cm. I walk the first third of the distance at 3 km/h and the remainder at 4 km/h. With no stops, how many minutes does the full loop take? Give only digits.", "75"),
        ("Setting up exhibit stands takes 25 minutes. Once they are up, separate crews can install lights in 40 minutes and apply labels in 30 minutes, working in parallel. The labels then need 15 minutes to dry. How many minutes from starting the stands until both the lights are installed and the labels dry, at the earliest? Give only digits.", "70"),
    ]);
    declines(&[
        "On a map at a scale of 1:25,000, a loop trail measures 18 cm. I walk the first third of the distance at 3 km/h and the remainder at 4 km/h. With no stops, how many minutes does the full road take? Give only digits.",
        "Setting up exhibit stands takes 25 minutes. Once they are up, separate crews can hardly install lights in 40 minutes and apply labels in 30 minutes, working in parallel. The labels then need 15 minutes to dry. How many minutes from starting the stands until both the lights are installed and the labels dry, at the earliest? Give only digits.",
    ]);
}
