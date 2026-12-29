//! Clock, calendar, work-rate and timetable problems with exact time arithmetic.
//! A tool reads the whole question, defers on anything it cannot account
//! for and answers only in the reply form the question states.

/// A lazily compiled pattern that start-up preparation can compile early.
macro_rules! re {
    ($pattern:literal) => {{
        static PATTERN: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($pattern).unwrap());
        warmable!(PATTERN);
        &*PATTERN
    }};
}

#[path = "clocks/calendar.rs"]
mod calendar;
#[path = "clocks/common.rs"]
mod common;
#[path = "clocks/crew.rs"]
mod crew;
#[path = "clocks/dates.rs"]
mod dates;
#[path = "clocks/devices.rs"]
mod devices;
#[path = "clocks/dials.rs"]
mod dials;
#[path = "clocks/drift.rs"]
mod drift;
#[path = "clocks/layout.rs"]
mod layout;
#[path = "clocks/motion.rs"]
mod motion;
#[path = "clocks/rates.rs"]
mod rates;
#[path = "clocks/read.rs"]
mod read;
#[path = "clocks/scan.rs"]
mod scan;
#[path = "clocks/shifts.rs"]
mod shifts;
#[path = "clocks/timetable.rs"]
mod timetable;
#[path = "clocks/trains.rs"]
mod trains;
#[path = "clocks/words.rs"]
mod words;
#[path = "clocks/workdays.rs"]
mod workdays;
#[path = "clocks/zones.rs"]
mod zones;

pub(super) fn solve(task: &str) -> Option<String> {
    // Every family works with clock times or asks for a date layout.
    let bytes = task.as_bytes();
    let timed = bytes.windows(4).any(|w| {
        matches!(w, [a, b':', c, d] if a.is_ascii_digit() && c.is_ascii_digit() && d.is_ascii_digit())
    });
    if !timed && !task.contains("YYYY") && !task.contains("yyyy") {
        return None;
    }
    let problem = read::read(task)?;
    // Each tool first looks for its own telling words, then answers only
    // when it can account for every sentence.
    type Tool = fn(&read::Problem) -> Option<String>;
    let tools: [Tool; 8] = [
        rates::cistern,
        crew::crew,
        zones::journey,
        drift::drifting,
        dates::recurring,
        workdays::workdays,
        trains::line,
        timetable::connections,
    ];
    tools.iter().find_map(|tool| tool(&problem))
}

#[cfg(test)]
#[path = "clocks/reworded.rs"]
mod reworded;
#[cfg(test)]
#[path = "clocks/tests.rs"]
mod tests;
