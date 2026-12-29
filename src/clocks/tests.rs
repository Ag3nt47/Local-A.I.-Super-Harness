use super::solve;

#[track_caller]
fn answers(prompt: &str, want: &str) {
    assert_eq!(solve(prompt).as_deref(), Some(want), "{prompt}");
}

#[track_caller]
fn defers(prompt: &str) {
    assert_eq!(solve(prompt), None, "{prompt}");
}

#[test]
fn defers_on_unrelated_text() {
    defers("What is the capital of France?");
    defers("Give the time as HH:MM.");
    defers("Reply as YYYY-MM-DD and nothing else.");
    defers(&format!(
        "{} Give the time as HH:MM.",
        "At 07:00 the tank is empty. ".repeat(200)
    ));
    defers("Pipe X alone would fill an empty tank in 5 hours \u{2014} at what time is it full? Give the time as HH:MM.");
}

// A vessel fed and drained by switched devices: new names, values, counts and wording.
#[test]
fn cistern_answers() {
    answers(
        "Tap 1 alone can fill an empty vat in 3 hours and tap 2 alone can fill it in 6 hours. Outlet C alone would empty a full vat in 4 hours. The vat is empty at 09:00. At 09:00 tap 1 is switched on, tap 2 is off and outlet C is closed. Outlet C is opened at 10:00. At 09:30 tap 2 is switched on. Outlet C is closed at 10:30. At what time will the vat be full? Give the time as HH:MM.",
        "11:25",
    );
    answers(
        "Inlet P alone would fill an empty reservoir in 8 hours. The drain, when open with the inlet off, would empty a full reservoir in 12 hours. At 05:00 the reservoir is empty, inlet P is turned on and the drain is open. The drain is shut at 08:00. Inlet P stays on until the reservoir is full. At what time is the reservoir full? Use HH:MM only.",
        "15:00",
    );
    answers(
        "Pipe X alone would fill an empty tank in 4 hours, pipe Y in 6 hours and pipe Z in 12 hours. All flow rates are constant and simply add. At 06:00 the tank is empty and pipe X is turned on. Pipe Y is turned on at 07:00. Pipe Z is turned on at 07:30. All three pipes stay on until the tank is full. When is the tank full? Reply in 24-hour HH:MM only.",
        "08:35",
    );
    answers(
        "Pump A on its own would fill an empty pool in 9 hours, and pump B on its own would fill it in 6 hours. The outlet, when open with both pumps off, would empty a full pool in 12 hours. Flow rates are constant and simply add or subtract. At 06:00 the pool is empty, pump A is switched on and the outlet is closed. Pump B is switched on at 07:30. The outlet is open from 08:00 to 09:30 and closed at all other times. Both pumps stay on until the pool is full. At what time is the pool full? Answer as HH:MM.",
        "10:57",
    );
    answers(
        "Hose 1 fills an empty trough in 2 hours and hose 2 fills it in 3 hours. The plug takes 6 hours to empty a full trough. At 10:00 the trough is empty, hose 1 is turned on and the plug is closed. Hose 2 is also turned on at 10:30. The plug is opened at 10:45 and closed again at 11:15. Both hoses are left running until it is full. What time is the trough full? Give just the time, HH:MM.",
        "11:30",
    );
    answers(
        "Hose 1 fills an empty trough in 2 hours. At 10:00 the trough is empty and hose 1 is turned on. At what time is the trough full, as HH:MM?",
        "12:00",
    );
}

// A vessel fed and drained by switched devices: anything unaccounted for means no answer.
#[test]
fn cistern_defers_when_unsure() {
    defers("Inlet P alone would fill an empty reservoir in 8 hours. The drain, when open with the inlet off, would empty a full reservoir in 12 hours. At 05:00 the reservoir is empty, inlet P is turned on and the drain is open. The drain is shut at 08:00. Inlet P stays on until the reservoir is full. Suppose instead that the drain had stayed open. At what time is the reservoir full? Use HH:MM only.");
    defers("Tap 1 alone can fill an empty vat in 3 hours and tap 2 alone can fill it in 6 hours. Outlet C alone would empty a full vat in 4 hours. The vat is empty at 09:00. At 09:00 tap 1 is switched on, tap 2 is off and outlet C is closed. Outlet C is opened at 10:00. At 09:30 tap 2 is switched on. At 09:45 tap 1 is switched on. Outlet C is closed at 10:30. At what time will the vat be full? Give the time as HH:MM.");
    defers("Tap 1 alone can fill an empty vat in 3 hours and tap 2 alone can fill it in 6 hours. Outlet C alone would empty a full vat in 4 hours. The vat is empty at 09:00. At 09:00 tap 1 is switched on, tap 2 is off and outlet C is closed. Outlet C is opened at 10:00. At 09:30 tap 2 is switched on. Outlet C is closed at 10:30. At what time will the vat be full? Give the time in minutes after midnight.");
    defers("Tap 1 alone can fill an empty vat in 3 hours and tap 2 alone can fill it in 6 hours. Outlet C alone would empty a full vat in 4 hours. The vat is empty at 09:00. Outlet C lets twice as much through when the vat is more than half full. At 09:00 tap 1 is switched on, tap 2 is off and outlet C is closed. Outlet C is opened at 10:00. At 09:30 tap 2 is switched on. Outlet C is closed at 10:30. At what time will the vat be full? Give the time as HH:MM.");
    defers("Tap 1 alone can fill an empty vat in 7 hours and tap 2 alone can fill it in 6 hours. Outlet C alone would empty a full vat in 4 hours. The vat is empty at 09:00. At 09:00 tap 1 is switched on, tap 2 is off and outlet C is closed. Outlet C is opened at 10:00. At 09:30 tap 2 is switched on. Outlet C is closed at 10:30. At what time will the vat be full? Give the time as HH:MM.");
    defers("Inlet P alone would fill an empty reservoir in 8 hours. The drain, when open with the inlet off, would empty a full reservoir in 12 hours. At 05:00 the reservoir is half full, inlet P is turned on and the drain is open. The drain is shut at 08:00. Inlet P stays on until the reservoir is full. At what time is the reservoir full? Use HH:MM only.");
}

// People sharing one job: new names, values, counts and wording.
#[test]
fn crew_answers() {
    answers(
        "Working alone, Dana could paint a fence in 6 hours and Eli in 9 hours; their rates simply add when they work together. Both start painting the fence at 09:00. Eli takes a break from 10:00 to 11:00. At what time is the fence finished? Give the time as HH:MM.",
        "13:00",
    );
    answers(
        "Working alone at a steady pace, Fay could dig a trench in 10 hours, Gus in 12 hours, Hal in 15 hours and Ida in 30 hours; when they work together their paces add. Fay and Gus start digging at 07:00. Hal joins at 08:00 and Ida joins at 09:00. Gus stops for the day at 10:00. At what time is the trench done? Reply in 24-hour HH:MM only.",
        "11:25",
    );
    answers(
        "Working alone, Jo could mow a field in 4 hours. Kim alone would take 6 hours. Their rates add when they work together. Jo starts mowing the field at 13:00. At 14:00 Kim joins. At what time is the mowing finished? Use HH:MM only.",
        "15:48",
    );
    answers(
        "Working alone at a constant rate, Mia can paint a barn in 10 hours, Noel in 15 hours and Otto in 30 hours; when they work together their rates simply add. All three begin painting the barn at 07:00. Otto leaves for good at 09:00. Mia and Noel continue until 11:00, when both stop for lunch. Mia resumes at 11:30 and Noel resumes at 12:30, and from then on both work until the barn is finished. When is the painting finished? Give your answer in HH:MM format.",
        "13:30",
    );
    answers(
        "On their own, Pia could paint a shed in 8 hours, Quin in 8 hours and Rolf in 16 hours; their rates add when they work together. They start together at 08:00. Rolf leaves at 09:00 and does not return. Pia and Quin work on until 10:00, when they both break for lunch. Pia is back at 10:30 and Quin is back at 11:00, after which both work until the shed is finished. What time is the shed fully painted? Reply with only HH:MM.",
        "12:30",
    );
}

// People sharing one job: anything unaccounted for means no answer.
#[test]
fn crew_defers_when_unsure() {
    defers("Working alone at a steady pace, Fay could dig a trench in 10 hours, Gus in 12 hours, Hal in 15 hours and Ida in 30 hours; when they work together their paces add. Fay and Gus start digging at 07:00. Hal joins at 08:00 and Ida joins at 09:00. Gus stops for the day at 10:00. Hal works at half his pace after 09:00. At what time is the trench done? Reply in 24-hour HH:MM only.");
    defers("Working alone, Dana could paint a fence in 6 hours and Eli in 9 hours; their rates simply add when they work together. Both start painting the fence at 09:00. Dana leaves for good at 10:00. Eli leaves for good at 11:00. At what time is the fence finished? Give the time as HH:MM.");
    defers("Working alone, Dana could paint a fence in 6 hours and Eli in 9 hours; their rates simply add when they work together. Both start painting the fence at 09:00. Eli takes a break from 10:00 to 11:00. What fraction of the fence is painted at 12:00? Give the time as HH:MM.");
    defers("Dana could paint a fence in 6 hours and Eli in 9 hours; their rates simply add when they work together. Both start painting the fence at 09:00. Eli takes a break from 10:00 to 11:00. At what time is the fence finished? Give the time as HH:MM.");
    defers("Working alone, Dana could paint a fence in 6 hours and Eli in 7 hours; their rates simply add when they work together. Both start painting the fence at 09:00. Eli takes a break from 10:00 to 11:00. At what time is the fence finished? Give the time as HH:MM.");
    defers("Working alone at a steady pace, Fay could dig a trench in 10 hours, Gus in 12 hours, Hal in 15 hours and Ida in 30 hours; when they work together their paces add. Fay and Gus start digging a second trench at 07:00. Hal joins at 08:00 and Ida joins at 09:00. Gus stops for the day at 10:00. At what time is the trench done? Reply in 24-hour HH:MM only.");
    defers("Working alone, Dana could paint a fence in 6 hours and Eli in 9 hours; their rates simply add when they work together. Both start painting the fence at 09:00. Eli takes a break from 10:00 to 11:00. If Eli had not taken a break, at what time would the fence be finished? Give the time as HH:MM.");
    defers("Working alone, Dana could paint a fence in 6 hours and Eli in 9 hours; their rates simply add when they work together. Both start painting the fence at 09:00. Eli takes a break from 10:00 to 11:00. At what time is the fence finished? Give the number of hours as a decimal.");
}

// Journeys across time zones: new names, values, counts and wording.
#[test]
fn zones_answers() {
    answers(
        "Omar flies from Tarn to Velden. Velden's clocks are always 7 hours behind Tarn's. His flight leaves Tarn at 23:15 on Sunday, Tarn time, and lasts 9 hours 20 minutes. What are the day and time in Velden when he lands there? Reply with just the full weekday and the 24-hour time, for example Monday 09:05.",
        "Monday 01:35",
    );
    answers(
        "Mira travels from Oslo Bay to Quenn, then to Rask and then on to Sable Point. Quenn is 2 hours ahead of Oslo Bay, Sable Point is 6 hours behind Rask, and Rask is 3 hours 30 minutes ahead of Quenn. Her first flight departs Oslo Bay on Wednesday at 18:40, local time, and takes 3 hours 50 minutes. She waits 1 hour 15 minutes in Quenn and her second flight takes 5 hours 5 minutes. She then waits 55 minutes in Rask, and her third flight lasts 7 hours 30 minutes. What is the local day and time in Sable Point when she lands there? Give just the full weekday and 24-hour time, e.g. Thursday 14:30.",
        "Thursday 12:45",
    );
    answers(
        "Ravi sails from Hask to Ilm and then on to Jorvik. Ilm's clocks are always 1 hour behind Hask's, and Jorvik's clocks are always 4 hours ahead of Ilm's. His first crossing leaves Hask at 05:30 on Monday, Hask time, and lasts 20 hours. He then waits 3 hours 10 minutes in Ilm, and his second crossing lasts 30 hours 45 minutes. What are the day and time in Hask when he arrives in Jorvik? Reply with just the full weekday and the 24-hour time, for example Monday 09:05.",
        "Wednesday 11:25",
    );
    answers(
        "Nadia flies from Castel to Brome and then on to Ferrow. Brome's clocks are always 8 hours behind Castel's, and Ferrow's clocks are always 2 hours ahead of Brome's. Her first flight leaves Castel at 02:25 on Tuesday, Castel time, and lasts 11 hours 50 minutes. She then waits 4 hours 5 minutes in Brome, and her second flight lasts 3 hours 15 minutes. What are the day and time in Ferrow when she lands there? Reply as Weekday HH:MM.",
        "Tuesday 15:35",
    );
    answers(
        "Tomas flies from Greywater to Lund and then on to Port Menna. Clocks in Lund run 4 hours behind those in Greywater, while Port Menna time is 9 hours ahead of Lund time. His first flight departs Greywater at 16:45 Thursday (Greywater time), taking 8 hours 10 minutes. After a layover of 1 hour 55 minutes in Lund, his second flight takes 12 hours 30 minutes. On what day and at what time, Port Menna time, does he land? Reply with the full weekday and the 24-hour time, like Monday 09:05.",
        "Friday 20:20",
    );
}

// Journeys across time zones: anything unaccounted for means no answer.
#[test]
fn zones_defers_when_unsure() {
    defers("Ravi sails from Hask to Ilm and then on to Jorvik. Ilm's clocks are always 1 hour behind Hask's, and Jorvik's clocks are always 4 hours ahead of Ilm's. Jorvik moves its clocks forward one hour while he is at sea. His first crossing leaves Hask at 05:30 on Monday, Hask time, and lasts 20 hours. He then waits 3 hours 10 minutes in Ilm, and his second crossing lasts 30 hours 45 minutes. What are the day and time in Hask when he arrives in Jorvik? Reply with just the full weekday and the 24-hour time, for example Monday 09:05.");
    defers("Ravi sails from Hask to Ilm and then on to Jorvik. Ilm's clocks are always 1 hour behind Hask's, and Jorvik's clocks are always 4 hours ahead of Ilm's. His first crossing leaves Hask at 05:30 on Monday, Hask time, and lasts 20 hours. His second crossing lasts 30 hours 45 minutes. What are the day and time in Hask when he arrives in Jorvik? Reply with just the full weekday and the 24-hour time, for example Monday 09:05.");
    defers("Ravi sails from Hask to Ilm and then on to Jorvik. Ilm's clocks are always 1 hour behind Hask's, and Jorvik's clocks are always 4 hours ahead of Ilm's. Jorvik's clocks are always 2 hours ahead of Hask's. His first crossing leaves Hask at 05:30 on Monday, Hask time, and lasts 20 hours. He then waits 3 hours 10 minutes in Ilm, and his second crossing lasts 30 hours 45 minutes. What are the day and time in Hask when he arrives in Jorvik? Reply with just the full weekday and the 24-hour time, for example Monday 09:05.");
    defers("Omar flies from Tarn to Velden. Velden's clocks are always 7 hours behind Tarn's. His flight leaves Tarn at 23:15 on Sunday, Tarn time, and lasts 9 hours 20 minutes. What are the day and time in Velden when he lands there? Reply with the weekday and the date as YYYY-MM-DD.");
    defers("Omar flies from Tarn to Velden. Velden's clocks are always 7 hours behind Tarn's. His flight leaves Tarn at 23:15 on Sunday, Velden time, and lasts 9 hours 20 minutes. What are the day and time in Velden when he lands there? Reply with just the full weekday and the 24-hour time, for example Monday 09:05.");
    defers("Omar flies from Tarn to Velden. Velden's clocks are always 7 hours behind Tarn's. His flight leaves Tarn at 23:15 on Sunday, Tarn time, and lasts 9 hours 20 minutes. What are the day and time in Velden when he lands there? Reply with just the 24-hour time and the full weekday, for example 09:05 Monday.");
    defers("Ravi sails from Hask to Ilm and then on to Jorvik. Ilm's clocks are always 1 hour behind Hask's, and Jorvik's clocks are always 4 hours ahead of Ilm's. His first crossing leaves Hask at 05:30 on Monday, Hask time, and lasts 20 hours. He then waits 3 hours 10 minutes in Ilm, and his second crossing lasts 30 hours 45 minutes. Suppose instead that the second crossing had left an hour late. What are the day and time in Hask when he arrives in Jorvik? Reply with just the full weekday and the 24-hour time, for example Monday 09:05.");
}

// Clocks that gain or lose: new names, values, counts and wording.
#[test]
fn drift_answers() {
    answers(
        "A kitchen clock is set to the correct time at 08:00. It loses 6 minutes every real hour at a steady rate. When it reads 17:00, what is the true time? Give the time as HH:MM.",
        "18:00",
    );
    answers(
        "Clocks M and N are both set to the correct time at 09:00. From then on clock M loses exactly 4 minutes in every true hour and clock N gains exactly 6 minutes in every true hour. What does N show when the correct time is 14:00? Use HH:MM only.",
        "14:30",
    );
    answers(
        "Three watches A, B and C are all set to the correct time at 07:00. From then on A gains 10 minutes per true hour, B loses 12 minutes per true hour and C gains 3 minutes per true hour. When the true time is 12:00, B is reset to the correct time. What does B show at the moment A shows 21:00? Give the time as HH:MM.",
        "17:36",
    );
    answers(
        "Two clocks, R and S, are both set to the correct time at 05:00. After that R gains exactly 4 minutes in each true hour while S loses exactly 6 minutes in each true hour. At the moment R shows 13:00 that same day, S alone is reset to the correct time; it carries on losing time at the same rate as before. What does S show at the moment R shows 21:00 that evening? Reply with just HH:MM.",
        "19:15",
    );
    answers(
        "Clock J and clock K are both set to the right time at 04:00. From then on J runs 12 minutes fast every true hour, while K runs 15 minutes slow every true hour. Only K is reset to the correct time at the moment when J shows 10:00, and it continues to lose time at the same rate. When J reads 16:00 that afternoon, what time does K show? Answer in HH:MM (24-hour).",
        "12:45",
    );
}

// Clocks that gain or lose: anything unaccounted for means no answer.
#[test]
fn drift_defers_when_unsure() {
    defers("Two clocks, R and S, are both set to the correct time at 05:00. After that R gains exactly 4 minutes in each true hour while S loses exactly 6 minutes in each true hour. At the moment R shows 13:00 that same day, S alone is reset to the correct time and then put 10 minutes fast; it carries on losing time at the same rate as before. What does S show at the moment R shows 21:00 that evening? Reply with just HH:MM.");
    defers("Two clocks, R and S, are both set to the correct time at 05:00. After that R gains exactly 4 minutes in each hour shown on its own face while S loses exactly 6 minutes in each true hour. At the moment R shows 13:00 that same day, S alone is reset to the correct time; it carries on losing time at the same rate as before. What does S show at the moment R shows 21:00 that evening? Reply with just HH:MM.");
    defers("Two clocks, R and S, are both set to the correct time at 05:00. After that R gains exactly 4 minutes in each true hour while S loses exactly 6 minutes in each true hour. At the moment R shows 13:00 that same day, S alone is reset to the correct time; it carries on losing time at the same rate as before. What does S show at the moment R shows 04:00 the next morning? Reply with just HH:MM.");
    defers("Two clocks, R and S, are both set to the correct time at 05:00. After that R gains exactly 4 minutes in each true hour while S loses exactly 6 minutes in each true hour. At the moment R shows 13:00 that same day, S alone is reset to the correct time; it carries on losing time at the same rate as before. What does S show at the moment R shows 21:30 that evening? Reply with just HH:MM.");
    defers("Three watches A, B and C are all set to the correct time at 07:00. From then on A gains 10 minutes per true hour, B loses 12 minutes per true hour and C gains 3 minutes per true hour. When the true time is 12:00, B is reset to the correct time. How many minutes apart are A and B at the moment A shows 21:00? Give the time as HH:MM.");
    defers("Two clocks, R and S, are both set to the correct time at 05:00. After that R gains exactly 4 minutes in each true hour while S loses exactly 6 minutes in each true hour. At the moment R shows 13:00 that same day, S alone is reset to the correct time; it carries on losing time at the same rate as before. What does S show at the moment R shows 21:00 that evening? Reply with the number of minutes S is slow.");
}

// The n-th weekday of a month: new names, values, counts and wording.
#[test]
fn recurring_answers() {
    answers(
        "1 March 2030 is a Friday. The village regatta takes place each year on the last Saturday of July. On what date does the regatta take place in 2031? Reply as YYYY-MM-DD only.",
        "2031-07-26",
    );
    answers(
        "A book fair is held on the first Monday in October every year. December 25, 2026 falls on a Friday. Using the ordinary calendar, on what date is the fair held in 2025? Give only the date in YYYY-MM-DD format.",
        "2025-10-06",
    );
    answers(
        "2024-02-29 was a Thursday. A chess club meets every year on the fifth Thursday of February. 2024 is a leap year. On what date does the club meet in 2024? Reply as YYYY-MM-DD and nothing else.",
        "2024-02-29",
    );
    answers(
        "1 January 2031 falls on a Wednesday. A craft market takes place every year on the second Saturday of May. Using the ordinary calendar (2032 is a leap year), on what date does the market take place in 2032? Reply as YYYY-MM-DD and nothing else.",
        "2032-05-08",
    );
    answers(
        "Every year the lantern parade is held on the fourth Friday of November. January 1, 2030 is a Tuesday. Note that 2032 is a leap year. When is the parade held in 2032? Reply with only the date as YYYY-MM-DD.",
        "2032-11-26",
    );
}

// The n-th weekday of a month: anything unaccounted for means no answer.
#[test]
fn recurring_defers_when_unsure() {
    defers("2024-02-29 was a Thursday. A chess club meets every year on the fifth Thursday of February. On what date does the club meet in 2025? Reply as YYYY-MM-DD and nothing else.");
    defers("1 January 2031 falls on a Wednesday. A craft market takes place every year on the second Saturday of May. Using the ordinary calendar (2031 is a leap year), on what date does the market take place in 2032? Reply as YYYY-MM-DD and nothing else.");
    defers("1 January 2031 falls on a Wednesday. A craft market takes place every year on the second Saturday of May unless it rains. Using the ordinary calendar (2032 is a leap year), on what date does the market take place in 2032? Reply as YYYY-MM-DD and nothing else.");
    defers("1 January 2031 falls on a Wednesday. A craft market takes place every year on the second Saturday of May. Using the ordinary calendar (2032 is a leap year), on what date does the market take place in 2032? Reply with the weekday name only.");
    defers("1 January 2031 falls on a Wednesday. A craft market takes place every year on the second Saturday of May. Using the ordinary calendar (2032 is a leap year), on what date would the market take place in 2032 if it moved a week later? Reply as YYYY-MM-DD and nothing else.");
}

// Counting working days: new names, values, counts and wording.
#[test]
fn workdays_answers() {
    answers(
        "The passport desk is open Monday to Saturday, but closed on 1 May and 8 May. An application submitted on Thursday 24 April 2025 is processed on the 9th working day after the day it was submitted. On what date is it processed? Give only the date in YYYY-MM-DD format.",
        "2025-05-06",
    );
    answers(
        "A lab works Monday to Friday. A sample received on 3 March 2026 is tested 15 working days after the day it was received (the receipt day itself is not counted). On what date is it tested? Reply as YYYY-MM-DD only.",
        "2026-03-24",
    );
    answers(
        "A depot operates Tuesday through Saturday. It is closed on December 24, December 25 and January 1. A parcel dropped off on Friday, December 19, 2025 is released on the sixth working day after that day. On what date is the parcel released? Reply as YYYY-MM-DD and nothing else.",
        "2025-12-31",
    );
    answers(
        "A permit office works Monday to Friday, except that it is closed on 24 December, 25 December and 1 January. An application handed in on Thursday 18 December 2025 is decided on the 10th working day after the day it was handed in (the hand-in day itself is not counted). On what date is it decided? Give the date as YYYY-MM-DD.",
        "2026-01-06",
    );
    answers(
        "The licensing counter is open from Monday to Friday and is shut on 6 April and 1 May. A form lodged on 27 March 2026 (a Friday) is returned 20 working days later. The lodging day itself does not count. On which date is it returned? Reply as YYYY-MM-DD only.",
        "2026-04-27",
    );
}

// Counting working days: anything unaccounted for means no answer.
#[test]
fn workdays_defers_when_unsure() {
    defers("A permit office works Monday to Friday, except that it is closed on 24 December, 25 December and 1 January. An application handed in on Tuesday 18 December 2025 is decided on the 10th working day after the day it was handed in (the hand-in day itself is not counted). On what date is it decided? Give the date as YYYY-MM-DD.");
    defers("A permit office works Monday to Friday, except that it is closed on 24 December, 25 December and 1 January. An application handed in on Thursday 18 December 2025 is decided on the 10th working day after the day it was handed in (the hand-in day itself is counted as day one). On what date is it decided? Give the date as YYYY-MM-DD.");
    defers("A permit office works Monday to Friday, except that it is closed on 24 December, 25 December and 1 January. It also closes at noon on Fridays. An application handed in on Thursday 18 December 2025 is decided on the 10th working day after the day it was handed in (the hand-in day itself is not counted). On what date is it decided? Give the date as YYYY-MM-DD.");
    defers("A permit office works Monday to Friday, except that it is closed on 24 December, 25 December and 1 January. An application handed in on Thursday 18 December 2025 is decided on the 10th working day after the day it was handed in (the hand-in day itself is not counted). On what weekday is it decided? Reply with the full weekday name only.");
    defers("The passport desk is open Monday to Saturday, but closed on 1 May and 8 May. An application submitted on Thursday 24 April 2025 is processed on the 9th working day after the day it was submitted. On what date is it collected? Give only the date in YYYY-MM-DD format.");
    defers("The licensing counter is open from Monday to Friday and is shut on 6 April and 1 May. A form lodged on 27 March 2026 (a Friday) is returned on the 20th working day after the next day. On which date is it returned? Reply as YYYY-MM-DD only.");
}

// Vehicles on one line: new names, values, counts and wording.
#[test]
fn trains_answers() {
    answers(
        "Morwell and Tynan are 150 miles apart by rail. A goods train leaves Morwell at 10:00 for Tynan at 40 mph. A passenger train leaves Tynan at 10:30 for Morwell at 60 mph. When do the two trains meet? Reply in 24-hour HH:MM only.",
        "11:48",
    );
    answers(
        "The line from Corby to Dunsfold is 240 km long. A stopping train leaves Corby at 08:00 for Dunsfold at 80 km/h. It stops for 15 minutes at a station 60 km from Corby and then continues at 90 km/h. It halts for 10 minutes at a junction 30 km from Dunsfold and then carries on at the same speed. At what time does the stopping train reach Dunsfold? Give the time as HH:MM.",
        "11:10",
    );
    answers(
        "An express leaves Farley at 07:15 for Greave and runs at a constant 120 km/h without stopping. Farley and Greave are 400 km apart, with a separate track for each direction. A local leaves Greave at 07:00 for Farley at 60 km/h; it waits for 30 minutes at a halt 60 km from Greave and then carries on at 80 km/h. At what time do the two trains pass each other? Use HH:MM only.",
        "09:27",
    );
    answers(
        "Corran and Delph are 320 km apart by rail, with a separate track for each direction. A goods train leaves Corran at 08:00 for Delph at 80 km/h; it halts for 30 minutes at a loop 120 km from Corran and then carries on at 80 km/h. An express leaves Delph at 08:45 for Corran and runs at a constant 100 km/h without stopping. At what time do the two trains pass each other? Use HH:MM only.",
        "10:25",
    );
    answers(
        "Corran and Delph are 320 km apart by rail, with a separate track for each direction. A goods train leaves Corran at 08:00 for Delph at 80 km/h; it halts for 30 minutes at a loop 120 km from Corran and then carries on at 80 km/h. An express leaves Delph at 08:45 for Corran and runs at a constant 100 km/h without stopping. At what time does the goods train reach Delph? Use HH:MM only.",
        "12:30",
    );
    answers(
        "Harlow is 360 km from Ives by rail. A mail train departs Harlow at 06:30 for Ives, travelling at a steady 90 km/h. After 135 km it stops for 24 minutes and then continues at the same speed. A railcar sets off from Ives at 07:00 for Harlow and runs at a speed of 72 km/h without stopping. What time does the railcar pass the mail train? Reply with only the time as HH:MM.",
        "09:10",
    );
}

// Vehicles on one line: anything unaccounted for means no answer.
#[test]
fn trains_defers_when_unsure() {
    defers("Corran and Delph are 320 km apart by rail, with a separate track for each direction. A goods train leaves Corran at 08:00 for Delph at 80 km/h; it halts for 30 minutes at a loop 120 km from Corran and then carries on at 80 km/h. An express leaves Corran at 08:45 for Delph and runs at a constant 100 km/h without stopping. At what time do the two trains pass each other? Use HH:MM only.");
    defers("Corran and Delph are 320 km apart by rail, with a separate track for each direction. A goods train leaves Corran at 08:00 for Delph at 80 km/h; it halts for 30 minutes at a loop 120 km from Corran and then carries on at 80 km/h. An express leaves Delph at 08:45 for Corran and runs at a constant 100 km/h without stopping. The express slows to 45 km/h for the last 30 km. At what time do the two trains pass each other? Use HH:MM only.");
    defers("Corran and Delph are 320 km apart by rail, with a separate track for each direction. A goods train leaves Corran at 08:00 for Delph at 80 km/h; it halts for 30 minutes at a loop 120 km from Corran and then carries on at 80 km/h. An express leaves Delph at 14:45 for Corran and runs at a constant 100 km/h without stopping. At what time do the two trains pass each other? Use HH:MM only.");
    defers("Corran and Delph are 320 km apart by rail, with a separate track for each direction. A goods train leaves Corran at 08:00 for Delph at 80 km/h; it halts for 30 minutes at a loop 120 km from Corran and then carries on at 80 km/h. An express leaves Delph at 08:45 for Corran and runs at a constant 100 km/h without stopping. How far from Corran do the two trains pass each other? Use HH:MM only.");
    defers("Corran and Delph are 320 km apart by rail, with a separate track for each direction. A goods train leaves Corran at 08:00 for Delph at 80 km/h; it halts for 30 minutes at a loop 120 km from Corran and then carries on at 80 km/h. An express leaves Delph at 08:45 for Corran and runs at a constant 75 km/h without stopping. At what time do the two trains pass each other? Use HH:MM only.");
    defers("Corran and Delph are 320 km apart by rail, with a separate track for each direction. A goods train leaves Corran at 08:00 for Delph at 80 km/h; it halts for 30 minutes at a loop 120 km from Corran and then carries on at 80 km/h. An express leaves Delph at 08:45 for Corran and runs at a constant 100 km/h without stopping. If the goods train had not halted, at what time would the two trains pass each other? Use HH:MM only.");
    defers("Corran and Delph are 320 km apart by rail, with a separate track for each direction. A goods train leaves Corran at 08:00 for Delph at 80 km/h; it halts for 30 minutes at a loop 120 km from Corran and then carries on at 80 km/h. An express leaves Delph at 08:45 for Corran and runs at a constant 100 km/h without stopping. At what time do the two trains pass each other? Give the number of minutes after 08:00.");
}

// Chains of timetabled services: new names, values, counts and wording.
#[test]
fn timetable_answers() {
    answers(
        "Coaches from Elm to Fen leave at 06:10 and every 30 minutes after that, and take 50 minutes. Trains from Fen to Garth leave at 5, 25 and 45 minutes past every hour and take 35 minutes. Changing from coach to train takes 8 minutes; a connection is caught if you are ready at or before its departure time. If you reach Elm at 09:15, what is the earliest time you can arrive in Garth? Give the time as HH:MM.",
        "11:20",
    );
    answers(
        "Trams from Aln to Bix leave every 12 minutes from 05:00 and take 20 minutes. Buses from Bix to Cray leave at 05:30 and every 40 minutes thereafter, and take 45 minutes. Ferries from Cray to Dorn leave on the hour and take 30 minutes. Shuttles from Dorn to Esk leave at 15 and 45 minutes past each hour and take 10 minutes. Each change takes 5 minutes. A connection is caught if you are ready at or before its departure time. You reach the Aln tram stop at 07:03. What is the earliest time you can reach Esk? Use HH:MM only.",
        "09:55",
    );
    answers(
        "Boats from Pell to Quay leave at 07:30 and every 45 minutes after that, and take 55 minutes. Changing from bus to boat takes 6 minutes. Buses from Orr to Pell leave at 07:05 and every 25 minutes after that, and take 40 minutes. If you get to Orr at 06:00, what is the earliest time you can get to Quay? Reply in 24-hour HH:MM only.",
        "09:10",
    );
    answers(
        "Trains from Wick to Yarrow leave at 06:20 and every 35 minutes after that, and take 48 minutes. Boats from Yarrow to Zell leave at 06:00 and every 50 minutes after that, and take 65 minutes. Buses from Zell to Arden leave at 12 and 42 minutes past every hour and take 22 minutes. Changing from train to boat takes 9 minutes and changing from boat to bus takes 7 minutes; a connection is caught if you are ready at or before its departure time. If you reach the Wick train station at 07:10, what is the earliest time you can arrive in Arden? Reply with HH:MM only, no other text.",
        "10:04",
    );
    answers(
        "Buses leave Marsh for Nook at 06:15 and every 20 minutes after that, and take 33 minutes. Trams leave Nook for Oake on the hour and take 21 minutes. It takes 4 minutes to change from bus to tram. You can board a service that leaves at the exact minute you are ready. Starting from Marsh at 07:00, what is the earliest you can reach Oake? Give just HH:MM.",
        "08:21",
    );
}

// Chains of timetabled services: anything unaccounted for means no answer.
#[test]
fn timetable_defers_when_unsure() {
    defers("Boats from Pell to Quay leave at 07:30 and every 45 minutes after that, and take 55 minutes. Changing from bus to boat takes 5 minutes. Buses from Orr to Pell leave at 07:05 and every 25 minutes after that, and take 40 minutes. If you get to Orr at 07:10, what is the earliest time you can get to Quay? Reply in 24-hour HH:MM only.");
    defers("Coaches from Elm to Fen leave at 06:10 and every 30 minutes after that, and take 50 minutes. Trains from Fen to Garth leave at 5, 25 and 45 minutes past every hour and take 35 minutes. The last train leaves at 10:25. Changing from coach to train takes 8 minutes; a connection is caught if you are ready at or before its departure time. If you reach Elm at 09:15, what is the earliest time you can arrive in Garth? Give the time as HH:MM.");
    defers("Coaches from Elm to Fen leave at 06:10 and every 30 minutes after that, and take 50 minutes. Trains from Fen to Garth leave at 5, 25 and 45 minutes past every hour and take 35 minutes. Changing from coach to train takes 8 minutes; a connection is caught if you are ready at or before its departure time. If you must be in Garth by 12:00, what is the latest time you can leave Elm? Give the time as HH:MM.");
    defers("Coaches from Elm to Fen leave at 06:10 and every 30 minutes after that, and take 50 minutes. Trains from Fen to Garth leave at 5, 25 and 45 minutes past every hour and take 35 minutes. Trams from Elm to Fen leave at 06:00 and every 10 minutes after that, and take 70 minutes. Changing from coach to train takes 8 minutes; a connection is caught if you are ready at or before its departure time. If you reach Elm at 09:15, what is the earliest time you can arrive in Garth? Give the time as HH:MM.");
    defers("Coaches from Elm to Fen leave at 06:10 and every 30 minutes after that, and take 50 minutes. Trains from Fen to Garth leave at 5, 25 and 45 minutes past every hour and take 35 minutes. Changing from coach to train takes 8 minutes; a connection is caught if you are ready at or before its departure time. If you reach Elm at 09:15, what is the earliest time you can arrive in Garth? Give the number of minutes the trip takes.");
}
