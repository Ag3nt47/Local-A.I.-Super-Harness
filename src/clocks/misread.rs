//! Questions that keep nearly all the words of one the tools answer, but turn
//! on an exception, a range, a repeat, a subject that joins in, or a question
//! about something else. Reading past the difference gave a wrong answer, so
//! each of them must be left to the model.

use super::solve;

/// A question the tools answer, and its answer.
type Story = (&'static str, &'static str);

/// Each story is answered as it stands and declined once the part of it that
/// is named first is replaced by the part named second.
#[track_caller]
fn left(changes: &[(Story, &str, &str)]) {
    for ((story, answer), was, now) in changes {
        assert_eq!(solve(story).as_deref(), Some(*answer), "{story}");
        let changed = story.replace(was, now);
        assert_ne!(changed, *story, "nothing to change: {was}");
        assert_eq!(solve(&changed), None, "{changed}");
    }
}

const DESK: Story = ("A records office works Monday to Friday, except that it is closed on 25 December, 26 December and 1 January. A request handed in on Wednesday 17 December 2025 is answered on the 12th working day after the day it was handed in (the hand-in day itself is not counted). On what date is it answered? Reply as YYYY-MM-DD only.", "2026-01-07");
const LAB: Story = ("A glass studio works Monday to Friday, except that it is closed on 25 May, 26 May and 15 June. A lamp dropped off on Thursday 14 May 2026 is repaired on the 14th working day after the day it was dropped off (the drop-off day itself is not counted). On what date is it repaired? Reply as YYYY-MM-DD only.", "2026-06-05");
const GANG: Story = ("Working alone at a steady pace, Ana could tile a hall in 12 hours, Ben in 15 hours and Cy in 20 hours; when they work at the same time their paces simply add. All three start tiling the hall at 08:00. Cy leaves at 10:00. Ana and Ben work until the hall is finished. At what time is the tiling finished? Reply in 24-hour HH:MM only.", "14:00");
const CREW: Story = ("Working alone at a steady pace, Nadia could paint a fence in 8 hours, Otis in 12 hours and Pilar in 24 hours; when they work at the same time their paces simply add. All three start painting the fence at 07:30. Pilar leaves at 09:30. Nadia and Otis work until the fence is finished. At what time is the painting finished? Reply in 24-hour HH:MM only.", "11:54");
const RAILS: Story = ("Alder and Birchfield are 285 km apart by rail, with a separate track for each direction. A freight train leaves Alder at 09:00 for Birchfield at 60 km/h; it halts for 20 minutes at a siding 90 km from Alder and then carries on at 60 km/h. An express leaves Birchfield at 09:30 for Alder and runs at a constant 90 km/h without stopping. At what time do the two trains pass each other? Use HH:MM only.", "11:20");
const LINE: Story = ("Norcott and Eastlea are 310 km apart by rail, with a separate track for each direction. A goods train leaves Norcott at 13:00 for Eastlea at 50 km/h; it halts for 18 minutes at a loop 40 km from Norcott and then carries on at 50 km/h. A mail train leaves Eastlea at 13:30 for Norcott and runs at a constant 100 km/h without stopping. At what time do the two trains pass each other? Use HH:MM only.", "15:30");
const SLIP: Story = ("Two clocks, P and Q, are both set to the correct time at 06:00. From then on clock P gains exactly 12 minutes in every true hour and clock Q loses exactly 6 minutes in every true hour. At the instant P shows 12:00, Q is reset to the correct time. What does Q show at the instant P shows 18:00 that evening? Give the time as HH:MM.", "15:30");
const WALL: Story = ("Two wall clocks are both set to the correct time at 06:00. From then on clock P gains exactly 12 minutes in every true hour and clock Q loses exactly 6 minutes in every true hour, each at a steady rate. At the instant P shows 12:00 that same day, Q alone is reset to the correct time; it goes on losing time at the same rate as before. What does Q show at the instant P shows 22:00 that evening? Give the time as HH:MM.", "18:30");
const DIAL: Story = ("Two station clocks are both set to the correct time at 07:00. From then on clock R gains exactly 15 minutes in every true hour and clock S loses exactly 12 minutes in every true hour, each at a steady rate. At the instant R shows 12:00 that same day, S alone is reset to the correct time; it goes on losing time at the same rate as before. What does S show at the instant R shows 17:00 that evening? Give the time as HH:MM.", "14:12");
const TANK: Story = ("Pump A alone would fill an empty tank in 6 hours, and pump B alone would fill it in 4 hours. The drain, when open with both pumps off, would empty a full tank in 12 hours. All flow rates are constant and simply add or subtract. At 07:00 the tank is empty, pump A is turned on and the drain is shut. Pump B is turned on at 08:00. The drain is open from 09:00 until 10:00 and shut at all other times. Both pumps stay on until the tank is full. At what time is it full? Give the time as HH:MM.", "10:12");
const VAT: Story = ("Hose K alone would fill an empty vat in 5 hours, and hose L alone would fill it in 10 hours. The outlet, when open with both hoses off, would empty a full vat in 20 hours. All flow rates are constant and simply add or subtract. At 12:00 the vat is empty, hose K is turned on and the outlet is shut. Hose L is turned on at 13:00. The outlet is open from 14:00 until 15:00 and shut at all other times. Both hoses stay on until the vat is full. At what time is it full? Give the time as HH:MM.", "15:50");
const TRIP: Story = ("Lena flies from Port Arlo to Kessby and then on to Dunmere. Kessby's clocks are always 5 hours ahead of Port Arlo's, and Dunmere's clocks are always 3 hours behind Kessby's. Her first flight leaves Port Arlo at 21:50 on Friday, Port Arlo time, and lasts 6 hours 45 minutes. She then waits 2 hours 40 minutes in Kessby, and her second flight lasts 4 hours 55 minutes. What are the day and time in Dunmere when she lands there? Reply with just the full weekday and the 24-hour time, for example Monday 09:05.", "Saturday 14:10");
const TOUR: Story = ("Bruno flies from Halden to Mirrow and then on to Saltash. Mirrow's clocks are always 7 hours behind Halden's, and Saltash's clocks are always 2 hours ahead of Mirrow's. His first flight leaves Halden at 06:15 on Sunday, Halden time, and lasts 8 hours 10 minutes. He then waits 1 hour 25 minutes in Mirrow, and his second flight lasts 3 hours 30 minutes. What are the day and time in Saltash when he lands there? Reply with just the full weekday and the 24-hour time, for example Thursday 17:40.", "Sunday 14:20");
const YEARLY: Story = ("1 January 2027 falls on a Friday. A harvest fair is held every year on the third Sunday of September. Using the ordinary calendar (2028 is a leap year), on what date is the fair held in 2028? Reply as YYYY-MM-DD and nothing else.", "2028-09-17");
const REGATTA: Story = ("1 January 2031 falls on a Wednesday. A rowing regatta is held every year on the second Saturday of June. Using the ordinary calendar (2032 is a leap year), on what date is the regatta held in 2032? Reply as YYYY-MM-DD and nothing else.", "2032-06-12");
const HOPS: Story = ("Buses from Ashby to Brill leave at 07:05 and every 25 minutes after that, and take 40 minutes. Ferries from Brill to Corrin leave at 07:30 and every 45 minutes after that, and take 55 minutes. Trams from Corrin to Dale leave at 10 and 40 minutes past every hour and take 18 minutes. Changing from bus to ferry takes 6 minutes and changing from ferry to tram takes 4 minutes; a connection is caught if you are ready at or before its departure time. If you reach Ashby at 11:00, what is the earliest time you can arrive in Dale? Give the time as HH:MM.", "14:28");
const ROUTE: Story = ("Trains from Wick to Yarrow leave at 06:20 and every 35 minutes after that, and take 48 minutes. Boats from Yarrow to Zell leave at 06:00 and every 50 minutes after that, and take 65 minutes. Coaches from Zell to Arden leave at 12 and 42 minutes past every hour and take 22 minutes. Changing from train to boat takes 9 minutes and changing from boat to coach takes 7 minutes; a connection is caught if you are ready at or before its departure time. If you reach Wick at 09:00, what is the earliest time you can arrive in Arden? Give the time as HH:MM.", "12:34");

#[test]
fn an_exception_takes_away_what_it_names() {
    left(&[
        (DESK, "works Monday to Friday", "works every day but Sunday"),
        (
            GANG,
            "Cy leaves at 10:00. Ana and Ben work until the hall is finished.",
            "Everyone but Cy leaves at 10:00.",
        ),
        (LAB, "works Monday to Friday", "works every day but Monday"),
        (LAB, "works Monday to Friday", "works all week but Sunday"),
        (
            CREW,
            "Pilar leaves at 09:30. Nadia and Otis work until the fence is finished.",
            "Everybody but Pilar leaves at 09:30.",
        ),
        (
            CREW,
            "Pilar leaves at 09:30. Nadia and Otis work until the fence is finished.",
            "All but Otis leave at 09:30.",
        ),
    ]);
}

#[test]
fn a_span_of_days_is_not_its_two_ends() {
    left(&[
        (
            DESK,
            "closed on 25 December, 26 December and 1 January",
            "closed from 25 December to 1 January",
        ),
        (
            LAB,
            "closed on 25 May, 26 May and 15 June",
            "closed from 25 May to 15 June",
        ),
        (
            LAB,
            "closed on 25 May, 26 May and 15 June",
            "closed 25 May through 28 May",
        ),
        (
            LAB,
            "closed on 25 May, 26 May and 15 June",
            "closed between 25 May and 29 May",
        ),
        (
            LAB,
            "closed on 25 May, 26 May and 15 June",
            "closed 25 May - 29 May",
        ),
        (
            LAB,
            "closed on 25 May, 26 May and 15 June",
            "closed on 25 May or 26 May",
        ),
    ]);
}

#[test]
fn a_halt_that_repeats_is_not_one_halt() {
    left(&[
        (
            RAILS,
            "at a siding 90 km from Alder",
            "at a siding every 30 km from Alder",
        ),
        (
            LINE,
            "at a loop 40 km from Norcott",
            "at a loop every 40 km from Norcott",
        ),
        (
            LINE,
            "at a loop 40 km from Norcott",
            "at every loop 40 km from Norcott",
        ),
        (
            LINE,
            "at a loop 40 km from Norcott",
            "at each loop 40 km from Norcott",
        ),
        (
            LINE,
            "at a loop 40 km from Norcott",
            "every 40 km from Norcott",
        ),
        (
            RAILS,
            "halts for 20 minutes at a siding 90",
            "halts every 20 minutes at a siding 90",
        ),
    ]);
}

#[test]
fn a_day_put_back_is_not_a_day_off() {
    left(&[
        (
            DESK,
            "closed on 25 December, 26 December and 1 January",
            "closed on 25 December, 26 December but not 1 January",
        ),
        (
            LAB,
            "closed on 25 May, 26 May and 15 June",
            "closed on 25 May, 26 May but not 15 June",
        ),
        (
            LAB,
            "closed on 25 May, 26 May and 15 June",
            "closed on 25 May, 15 June but not 26 May",
        ),
        (
            LAB,
            "closed on 25 May, 26 May and 15 June",
            "closed on 25 May but not 26 May",
        ),
        (
            LAB,
            "closed on 25 May, 26 May and 15 June",
            "closed on 25 May and 26 May, not 1 June",
        ),
        (
            DESK,
            "closed on 25 December, 26 December and 1 January",
            "closed on 25 December and not on 26 December",
        ),
    ]);
}

#[test]
fn two_days_in_a_month_leave_the_date_open() {
    left(&[
        (YEARLY, "the third Sunday", "the first and third Sunday"),
        (
            REGATTA,
            "the second Saturday",
            "the first or second Saturday",
        ),
        (
            REGATTA,
            "the second Saturday",
            "the first and the second Saturday",
        ),
        (
            REGATTA,
            "the second Saturday",
            "both the first and second Saturday",
        ),
    ]);
}

#[test]
fn whoever_joins_in_is_not_forgotten() {
    left(&[
        (
            GANG,
            "Cy leaves at 10:00. Ana and Ben work until the hall is finished.",
            "Cy leaves at 10:00, and so does Ben.",
        ),
        (
            SLIP,
            "Q is reset to the correct time.",
            "Q is reset to the correct time. P is reset too.",
        ),
        (
            CREW,
            "Pilar leaves at 09:30. Nadia and Otis work until the fence is finished.",
            "Pilar leaves at 09:30, and so does Otis.",
        ),
        (
            CREW,
            "Pilar leaves at 09:30. Nadia and Otis work until the fence is finished.",
            "Pilar leaves at 09:30, as does Nadia.",
        ),
        (
            CREW,
            "Pilar leaves at 09:30. Nadia and Otis work until the fence is finished.",
            "Pilar leaves at 09:30, along with Otis.",
        ),
        (
            CREW,
            "Pilar leaves at 09:30. Nadia and Otis work until the fence is finished.",
            "Pilar leaves at 09:30, together with Nadia.",
        ),
        (
            SLIP,
            "Q is reset to the correct time.",
            "Q is reset to the correct time. So is P.",
        ),
        (
            SLIP,
            "Q is reset to the correct time.",
            "Q is reset to the correct time. P is too.",
        ),
    ]);
}

#[test]
fn two_jobs_take_longer_than_one() {
    left(&[
        (GANG, "tiling the hall at 08:00. Cy leaves at 10:00. Ana and Ben work until the hall is finished.", "tiling two such halls at 08:00. Cy leaves for good at 10:00. Ana and Ben carry on until 12:00, when both stop for lunch. Ana resumes at 12:30 and Ben resumes at 14:00, and from then on both work until the work is finished."),
        (CREW, "painting the fence at", "painting two such fences at"),
        (CREW, "painting the fence at", "painting three fences at"),
        (CREW, "painting the fence at", "painting a pair of fences at"),
        (GANG, "tiling the hall at", "tiling two halls at"),
    ]);
}

#[test]
fn a_train_that_stays_does_not_go_on() {
    left(&[
        (
            RAILS,
            "and then carries on at 60 km/h",
            "and then stays there",
        ),
        (
            LINE,
            "and then carries on at 50 km/h",
            "and then stays there",
        ),
        (
            LINE,
            "and then carries on at 50 km/h",
            "and then remains there",
        ),
        (LINE, "and then carries on at 50 km/h", "and stays there"),
        (
            LINE,
            "and then carries on at 50 km/h",
            "and then stops there",
        ),
        (
            LINE,
            "and then carries on at 50 km/h",
            "and then heads for Norcott at 50 km/h",
        ),
    ]);
}

#[test]
fn a_rate_told_with_others_running_is_not_its_own() {
    left(&[
        (
            TANK,
            "pump B alone would",
            "pump A and pump B together would",
        ),
        (TANK, "with both pumps off", "with both pumps on"),
        (
            VAT,
            "hose L alone would",
            "hose K and hose L together would",
        ),
        (VAT, "with both hoses off", "with both hoses on"),
        (VAT, "with both hoses off", "with both hoses running"),
        (
            VAT,
            "when open with both hoses off",
            "when open while both hoses run",
        ),
        (VAT, "with both hoses off", "with hose K on"),
    ]);
}

#[test]
fn an_hour_on_the_dial_is_not_a_true_hour() {
    left(&[
        (
            WALL,
            "clock P gains exactly 12 minutes in every true hour",
            "clock P gains exactly 12 minutes in every hour it shows",
        ),
        (
            DIAL,
            "clock R gains exactly 15 minutes in every true hour",
            "clock R gains exactly 15 minutes in every hour it shows",
        ),
        (
            DIAL,
            "clock R gains exactly 15 minutes in every true hour",
            "clock R gains exactly 15 minutes in every hour that it shows",
        ),
        (
            DIAL,
            "clock R gains exactly 15 minutes in every true hour",
            "clock R gains exactly 15 minutes in every hour of its own time",
        ),
        (
            SLIP,
            "clock Q loses exactly 6 minutes in every true hour",
            "clock Q loses exactly 6 minutes in every hour that P shows",
        ),
    ]);
}

#[test]
fn a_start_told_by_an_unlinked_clock_is_not_local() {
    left(&[
        (TRIP, "Friday, Port Arlo time,", "Friday, UTC,"),
        (TOUR, "Sunday, Halden time,", "Sunday, UTC,"),
        (TOUR, "Sunday, Halden time,", "Sunday, GMT,"),
        (TOUR, "Sunday, Halden time,", "Sunday, CET,"),
        (TOUR, "Sunday, Halden time,", "Sunday, Zulu,"),
        (
            TOUR,
            "Sunday, Halden time,",
            "Sunday by the clocks in Saltash,",
        ),
    ]);
}

#[test]
fn a_time_that_is_only_a_bound_is_not_a_start() {
    left(&[
        (TANK, "on at 08:00", "on after 08:00"),
        (VAT, "on at 13:00", "on after 13:00"),
        (CREW, "leaves at 09:30", "leaves after 09:30"),
        (GANG, "leaves at 10:00", "leaves after 10:00"),
    ]);
}

#[test]
fn a_question_about_something_else_is_not_answered() {
    left(&[
        (
            YEARLY,
            "on what date is the fair held in 2028?",
            "on what date is Christmas Day in 2028?",
        ),
        (
            GANG,
            "At what time is the tiling finished?",
            "At what time does Cy finish?",
        ),
        (
            RAILS,
            "At what time do the two trains pass each other?",
            "At what time does the express pass the siding?",
        ),
        (
            TRIP,
            "What are the day and time in Dunmere when she lands there?",
            "What are the day and time in Kessby when she arrives there?",
        ),
        (
            TRIP,
            "What are the day and time in Dunmere when she lands there?",
            "What are the day and time in Dunmere when she boards her second flight?",
        ),
        (
            REGATTA,
            "on what date is the regatta held in 2032?",
            "on what date is the harvest fair in 2032?",
        ),
        (
            CREW,
            "At what time is the painting finished?",
            "At what time does Pilar finish?",
        ),
        (
            CREW,
            "At what time is the painting finished?",
            "At what time is Otis finished?",
        ),
        (
            LINE,
            "At what time do the two trains pass each other?",
            "At what time does the mail train pass the loop?",
        ),
        (
            LINE,
            "At what time do the two trains pass each other?",
            "At what time does the goods train pass the loop?",
        ),
        (
            TOUR,
            "What are the day and time in Saltash when he lands there?",
            "What are the day and time in Mirrow when he lands there?",
        ),
        (
            TOUR,
            "What are the day and time in Saltash when he lands there?",
            "What are the day and time in Mirrow when he arrives?",
        ),
        (
            TOUR,
            "What are the day and time in Saltash when he lands there?",
            "What are the day and time in Saltash when he boards his second flight?",
        ),
        (
            TOUR,
            "What are the day and time in Saltash when he lands there?",
            "What are the day and time in Saltash when his second flight leaves?",
        ),
    ]);
}

#[test]
fn a_journey_begins_where_the_traveller_stands() {
    left(&[
        (HOPS, "reach Ashby at 11:00", "reach the tram stop at 11:00"),
        (HOPS, "reach Ashby at 11:00", "must be in Dale by 12:00"),
        (
            ROUTE,
            "reach Wick at 09:00",
            "reach the coach stop at 09:00",
        ),
        (ROUTE, "reach Wick at 09:00", "reach the boat pier at 09:00"),
        (ROUTE, "reach Wick at 09:00", "must be in Arden by 12:00"),
        (ROUTE, "reach Wick at 09:00", "want to be in Arden at 12:00"),
        (ROUTE, "reach Wick at 09:00", "have to be in Arden by 13:00"),
        (ROUTE, "reach Wick at 09:00", "are due in Arden at 12:00"),
    ]);
}

#[test]
fn a_reply_layout_the_tool_cannot_write_is_left_alone() {
    left(&[
        (TRIP, "Monday 09:05", "Monday, 09:05"),
        (
            TANK,
            "Give the time as HH:MM.",
            "Reply in the form Answer: HH:MM.",
        ),
        (TOUR, "Thursday 17:40", "Thursday, 17:40"),
        (TOUR, "Thursday 17:40", "Thursday - 17:40"),
        (TOUR, "Thursday 17:40", "THURSDAY 17:40"),
        (
            VAT,
            "Give the time as HH:MM.",
            "Reply in the form Time: HH:MM.",
        ),
        (
            VAT,
            "Give the time as HH:MM.",
            "Reply in the form Full: HH:MM.",
        ),
        (
            LAB,
            "Reply as YYYY-MM-DD only.",
            "Reply in the form Date: YYYY-MM-DD.",
        ),
        (CREW, "Reply in 24-hour HH:MM only.", "Reply as [HH:MM]."),
    ]);
}
