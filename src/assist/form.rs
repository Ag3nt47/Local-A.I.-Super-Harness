//! The lane `form`: which form of reply a question asks for, how to remind
//! the model of it, and how to read a value out of what it wrote. A misread
//! form can throw away a right answer, so forms are loose and everything
//! doubtful is left as it is.
use super::{Ask, Outcome, Text};
use serde_json::Value;

macro_rules! re {
    ($($pattern:expr),+ $(,)?) => {{
        static PATTERN: std::sync::LazyLock<crate::harness::pattern::Regex> =
            std::sync::LazyLock::new(|| {
                crate::harness::pattern::Regex::new(concat!($($pattern),+)).unwrap()
            });
        warmable!(PATTERN);
        &*PATTERN
    }};
}

#[path = "form/bare.rs"]
mod bare;
#[path = "form/read.rs"]
mod read;
#[cfg(test)]
#[path = "form/saved.rs"]
mod saved;
#[cfg(test)]
#[path = "form/tests.rs"]
mod tests;

pub use read::read;

/// The form a reply has to take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Form {
    /// One of these letters.
    Letter(Vec<char>),
    YesNo,
    Integer,
    Number,
    /// A number with this many decimal places.
    Decimal(u8),
    Fraction,
    /// `HH:MM`.
    Clock,
    /// `HH:MM:SS`.
    ClockSeconds,
    Date,
    /// One line of text.
    Line,
    Array,
    Object,
    /// JSON of a shape the question leaves open.
    Json,
}

impl Form {
    fn is_json(&self) -> bool {
        matches!(self, Self::Array | Self::Object | Self::Json)
    }

    /// What to add to the end of the question. Starts with a line break.
    pub fn reminder(&self) -> &'static str {
        if self.is_json() {
            "\nAnswer with the JSON only, on one line. No explanation, no code fence."
        } else {
            "\nAnswer only. No explanation."
        }
    }

    /// The form in words, for use inside a sentence.
    pub fn wanted(&self) -> &'static str {
        match self {
            Self::Letter(_) => "one letter",
            Self::YesNo => "yes or no",
            Self::Integer => "a whole number",
            Self::Number => "a number",
            Self::Decimal(1) => "a number with one decimal place",
            Self::Decimal(2) => "a number with two decimal places",
            Self::Decimal(3) => "a number with three decimal places",
            Self::Decimal(_) => "a number with the decimal places asked for",
            Self::Fraction => "a fraction a/b",
            Self::Clock => "HH:MM text",
            Self::ClockSeconds => "HH:MM:SS text",
            Self::Date => "YYYY-MM-DD text",
            Self::Line => "one line of text",
            Self::Array => "a list",
            Self::Object => "an object",
            Self::Json => "a JSON value",
        }
    }

    /// Whether the text is a value of this form as it stands.
    fn fits(&self, text: &str) -> bool {
        match self {
            Self::Letter(set) => {
                let mut chars = text.chars();
                chars.next().is_some_and(|c| set.contains(&c)) && chars.next().is_none()
            }
            Self::YesNo => text.eq_ignore_ascii_case("yes") || text.eq_ignore_ascii_case("no"),
            Self::Integer => re!(r"\A-?[0-9]+\z").is_match(text),
            Self::Number => re!(r"\A-?[0-9]+(?:\.[0-9]+)?\z").is_match(text),
            Self::Decimal(places) => {
                Self::Number.fits(text)
                    && text.split_once('.').map_or(0, |(_, tail)| tail.len())
                        == usize::from(*places)
            }
            Self::Fraction => re!(r"\A-?[0-9]+/0*[1-9][0-9]*\z").is_match(text),
            Self::Clock => re!(r"\A(?:[01][0-9]|2[0-3]):[0-5][0-9]\z").is_match(text),
            Self::ClockSeconds => {
                re!(r"\A(?:[01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9]\z").is_match(text)
            }
            Self::Date => is_date(text),
            Self::Line => !text.trim().is_empty() && !text.contains(['\n', '\r']),
            Self::Array => matches!(serde_json::from_str(text), Ok(Value::Array(_))),
            Self::Object => matches!(serde_json::from_str(text), Ok(Value::Object(_))),
            Self::Json => serde_json::from_str::<Value>(text).is_ok(),
        }
    }

    /// The model's value without its wrapping. `None` when it does not have
    /// the form, or when taking off the rest could lose something.
    pub fn bare(&self, reply: &str) -> Option<String> {
        let value = bare::value(self, reply)?;
        self.fits(&value).then_some(value)
    }

    /// A computed value in this form, given as text or as JSON. `None` when
    /// it does not fit. JSON stays the text it was, so that the order of the
    /// keys and a price like `128.50` survive.
    pub fn show(&self, value: &str, json: bool) -> Option<String> {
        let value = value.trim();
        if self.is_json() {
            return self.fits(value).then(|| value.to_owned());
        }
        let text = if json {
            match serde_json::from_str(value).ok()? {
                Value::String(text) => text.trim().to_owned(),
                Value::Number(_) | Value::Bool(_) => value.to_owned(),
                Value::Null | Value::Array(_) | Value::Object(_) => return None,
            }
        } else {
            value.to_owned()
        };
        let shown = match self {
            Self::Letter(_) => text.to_ascii_uppercase(),
            Self::Integer => places(&text, 0)?,
            Self::Decimal(count) => places(&text, usize::from(*count))?,
            _ => text,
        };
        self.fits(&shown).then_some(shown)
    }
}

/// `YYYY-MM-DD` for a day that the calendar has.
fn is_date(text: &str) -> bool {
    let Some(parts) = re!(r"\A([0-9]{4})-([0-9]{2})-([0-9]{2})\z").captures(text) else {
        return false;
    };
    let part = |at: usize| parts[at].parse::<u32>().unwrap_or(0);
    let (year, month, day) = (part(1), part(2), part(3));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    };
    (1..=days).contains(&day)
}

/// A plain number written with this many decimal places, when that takes no
/// rounding.
fn places(number: &str, count: usize) -> Option<String> {
    if !Form::Number.fits(number) {
        return None;
    }
    let (whole, tail) = number.split_once('.').unwrap_or((number, ""));
    let (kept, rest) = tail.split_at(tail.len().min(count));
    if rest.bytes().any(|b| b != b'0') {
        return None;
    }
    let point = if count > 0 { "." } else { "" };
    let shown = format!("{whole}{point}{kept:0<count$}");
    // A float below zero that is worth nothing: `-0.0`.
    let nothing = whole.starts_with('-') && shown.bytes().all(|b| b"-0.".contains(&b));
    Some(if nothing {
        shown[1..].to_owned()
    } else {
        shown
    })
}

/// Remind the model of the form, and unwrap a reply that was not cut off. It
/// spends no token of its own, so the room for the reply does not matter.
pub(super) fn offer(task: &str, form: &Form, _room: Option<u32>) -> Option<Ask> {
    let form = form.clone();
    let options = read::options(task);
    Some(Ask {
        lane: "form",
        text: Text::After(form.reminder().to_owned()),
        stop: &[],
        tokens: None,
        finish: Box::new(move |reply| {
            let bare = match &form {
                _ if reply.cut => None,
                Form::Letter(set) => bare::option(set, &options, reply.text),
                _ => form.bare(reply.text),
            };
            match bare {
                Some(value) if value != reply.text => Outcome::Shaped(value),
                _ => Outcome::Kept,
            }
        }),
    })
}
