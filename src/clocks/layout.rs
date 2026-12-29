//! The reply layouts the tools can produce, read from the closing instruction.

use super::calendar::{date, weekday};
use super::common::clock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Form {
    /// HH:MM
    Clock,
    /// YYYY-MM-DD
    Date,
    /// Weekday HH:MM
    DayClock,
}

const LEADS: [&str; 19] = [
    "give", "reply", "answer", "use", "respond", "write", "state", "express", "return", "output",
    "provide", "report", "format", "show", "present", "put", "enter", "supply", "submit",
];

/// Whether a word can open an instruction about the reply.
pub(super) fn leads(word: &str) -> bool {
    LEADS.contains(&word)
}
const FILLERS: &[&str] = &[
    "the",
    "your",
    "as",
    "in",
    "with",
    "only",
    "just",
    "it",
    "24-hour",
    "clock",
    "format",
    "form",
    "and",
    "nothing",
    "else",
    "a",
    "an",
    "single",
    "on",
    "using",
    "notation",
    "please",
    "answer",
    "reply",
    "result",
    "for",
    "is",
    "exactly",
    "by",
    "then",
    "followed",
    "iso",
    "example",
    "like",
    "such",
    "instance",
    "formatted",
    "written",
    "out",
    "style",
    "shape",
    "pattern",
    "layout",
    "expressed",
    "given",
    "shown",
    "spelled",
    "spelt",
    "local",
    "its",
    "be",
    "should",
    "must",
    "that",
    "this",
    "way",
    "precisely",
    "strictly",
    "solely",
    "purely",
    "simply",
    "nothing",
    "more",
    "but",
    "zero-padded",
    "final",
    "response",
    "to",
    "me",
];

/// The layout a closing instruction asks for, when it is one of ours.
pub(super) fn form(s: &str) -> Option<Form> {
    // "..., no other text" adds nothing to the layout.
    let s = re!(
        r"(?:,| and| with)? (?:no|without|without any) (?:other |extra |additional )?(?:text|words|explanation|commentary)$"
    )
    .replace(s, "");
    let words: Vec<&str> = s
        .split(' ')
        .map(|w| w.trim_matches(|c| matches!(c, ',' | '(' | ')' | ':')))
        .filter(|w| !w.is_empty())
        .collect();
    // "Your answer should be a time written as HH:MM" leads with its subject.
    let subject = matches!(
        words.as_slice(),
        [
            "your" | "the" | "my",
            "answer" | "reply" | "response" | "result" | "output",
            ..
        ]
    );
    let lead = match words.as_slice() {
        ["please", lead, ..] | [lead, ..] => lead,
        [] => return None,
    };
    if !subject && !LEADS.contains(lead) {
        return None;
    }
    let (mut clocks, mut dates, mut time, mut date_word) = (0, 0, None, false);
    let (mut day, mut day_noun, mut sample) = (None, false, None);
    let mut i = 1;
    while let Some(&word) = words.get(i) {
        match word {
            "hh:mm" => {
                clocks += 1;
                time = Some(i);
            }
            "yyyy-mm-dd" => dates += 1,
            "time" => time = time.or(Some(i)),
            "weekday" => day = day.or(Some(i)),
            "date" => date_word = true,
            "full" | "day" | "name" | "of" | "week" => day_noun = true,
            _ if FILLERS.contains(&word) => {}
            // A sample answer must have the very layout that is asked for.
            _ if sample.is_some() => return None,
            _ if weekday(word).is_some() => {
                let at = words.get(i + 1).copied().unwrap_or("");
                if at.len() != 5 || clock(at).is_none() {
                    return None;
                }
                sample = Some(Form::DayClock);
                i += 1;
            }
            _ if word.len() == 5 && clock(word).is_some() => sample = Some(Form::Clock),
            _ if word.len() == 10 && date(word).is_some() => sample = Some(Form::Date),
            _ => return None,
        }
        i += 1;
    }
    let bare = day.is_none() && !day_noun;
    let fits = |form: Form| sample.is_none_or(|s| s == form);
    // The layout is named ("HH:MM") or shown by a sample answer ("09:05").
    let shown = |form: Form, named: i32| named == 1 || (named == 0 && sample == Some(form));
    if shown(Form::Clock, clocks) && dates == 0 && bare && !date_word && fits(Form::Clock) {
        return Some(Form::Clock);
    }
    if shown(Form::Date, dates) && clocks == 0 && bare && time.is_none() && fits(Form::Date) {
        return Some(Form::Date);
    }
    // The weekday must be asked for before the time, as in "Monday 09:05".
    let timed = sample.is_some() || clocks == 1 || time.is_some();
    if dates == 0 && clocks <= 1 && !date_word && timed && fits(Form::DayClock) {
        let ordered = match (day, time) {
            (Some(day), Some(time)) => day < time,
            (Some(_), None) => true,
            (None, _) => sample.is_some() && clocks == 0,
        };
        if ordered {
            return Some(Form::DayClock);
        }
    }
    None
}
