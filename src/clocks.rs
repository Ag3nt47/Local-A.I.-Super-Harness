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
#[path = "clocks/drift.rs"]
mod drift;
#[path = "clocks/layout.rs"]
mod layout;
#[path = "clocks/rates.rs"]
mod rates;
#[path = "clocks/timetable.rs"]
mod timetable;
#[path = "clocks/trains.rs"]
mod trains;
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
    let lines = common::sentences(task)?;
    let has = |word: &str| lines.iter().any(|s| s.contains(word));
    // A telling phrase decides which tools are worth trying; a tool still
    // answers only when it accounts for every sentence.
    type Tool = fn(&[String]) -> Option<String>;
    let tools: [(bool, Tool); 8] = [
        (has(" fill") && has(" full"), rates::cistern),
        (
            has(" gains ") || has(" loses ") || has(" runs "),
            drift::drifting,
        ),
        (has(" ahead of ") || has(" behind "), zones::journey),
        (has(" working day"), dates::workdays),
        (has("yyyy-mm-dd") || has(" date"), dates::recurring),
        (
            has(" km") || has(" mile") || has("mph") || has(" kilomet"),
            trains::line,
        ),
        (has(" earliest "), timetable::connections),
        (has(" could ") || has(" can ") || has(" would "), crew::crew),
    ];
    tools
        .iter()
        .filter(|(likely, _)| *likely)
        .find_map(|(_, tool)| tool(&lines))
}

#[cfg(test)]
#[path = "clocks/tests.rs"]
mod tests;
