//! Clean-up, reformatting and tabulation of small inline records.
//! A tool reads the whole question, defers on anything it cannot account
//! for and answers only in the reply form the question states.

/// A lazily compiled pattern that start-up preparation can compile early.
#[allow(unused_macros)]
macro_rules! re {
    ($pattern:expr) => {{
        static PATTERN: std::sync::LazyLock<crate::harness::pattern::Regex> =
            std::sync::LazyLock::new(|| crate::harness::pattern::Regex::new($pattern).unwrap());
        warmable!(PATTERN);
        &*PATTERN
    }};
}

/// A small count in digits or as a word, as one capture group.
macro_rules! num {
    () => {
        r"(\d{1,6}|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twenty)"
    };
}

/// A day of the week, full or short, as one capture group.
macro_rules! weekday {
    () => {
        r"(monday|tuesday|wednesday|thursday|friday|saturday|sunday|mon|tues|tue|wed|thurs|thur|thu|fri|sat|sun)"
    };
}

/// A month name as one capture group.
macro_rules! month {
    () => {
        r"(January|February|March|April|May|June|July|August|September|October|November|December)"
    };
}

#[path = "forms/bracket.rs"]
mod bracket;
#[path = "forms/bracket_roles.rs"]
mod bracket_roles;
#[path = "forms/expenses.rs"]
mod expenses;
#[path = "forms/expenses_roles.rs"]
mod expenses_roles;
#[path = "forms/idle.rs"]
mod idle;
#[path = "forms/layout.rs"]
mod layout;
use layout::Doc;
#[path = "forms/league.rs"]
mod league;
#[path = "forms/league_roles.rs"]
mod league_roles;
#[path = "forms/lockout.rs"]
mod lockout;
#[path = "forms/lockout_roles.rs"]
mod lockout_roles;
#[path = "forms/nested.rs"]
mod nested;
#[path = "forms/nested_roles.rs"]
mod nested_roles;
#[path = "forms/notice.rs"]
mod notice;
#[path = "forms/notice_date.rs"]
mod notice_date;
#[path = "forms/notice_roles.rs"]
mod notice_roles;
#[path = "forms/payroll.rs"]
mod payroll;
#[path = "forms/payroll_plans.rs"]
mod payroll_plans;
#[path = "forms/payroll_rest.rs"]
mod payroll_rest;
#[path = "forms/payroll_roles.rs"]
mod payroll_roles;
#[path = "forms/read.rs"]
mod read;
#[path = "forms/rename.rs"]
mod rename;
#[path = "forms/rename_roles.rs"]
mod rename_roles;
#[path = "forms/roles.rs"]
mod roles;
#[path = "forms/tidy.rs"]
mod tidy;
#[path = "forms/weights.rs"]
mod weights;
#[path = "forms/weights_roles.rs"]
mod weights_roles;
#[path = "forms/words.rs"]
mod words;
#[path = "forms/workdays.rs"]
mod workdays;
#[path = "forms/workdays_roles.rs"]
mod workdays_roles;

/// The trimmed fields of a delimiter-separated row.
fn fields(row: &str, delimiter: char) -> Vec<&str> {
    row.split(delimiter).map(str::trim).collect()
}

/// A small count written in digits or as a word.
fn count(word: &str) -> Option<i64> {
    const WORDS: &[&str] = &[
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
        "twenty",
    ];
    let word = word.to_ascii_lowercase();
    if let Some(at) = WORDS.iter().position(|w| *w == word) {
        return i64::try_from(at).ok();
    }
    if word.len() <= 6 && !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit()) {
        return word.parse().ok();
    }
    None
}

/// A non-negative decimal as an integer number of 10^-places units.
fn scaled(text: &str, places: u32) -> Option<i128> {
    let (whole, frac) = text.split_once('.').unwrap_or((text, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || whole.len() > 9 || !digits(whole) || !digits(frac) {
        return None;
    }
    if frac.len() > places as usize || (frac.is_empty() && text.contains('.')) {
        return None;
    }
    let mut value: i128 = whole.parse().ok()?;
    let mut rest: i128 = if frac.is_empty() {
        0
    } else {
        frac.parse().ok()?
    };
    for _ in frac.len()..places as usize {
        rest = rest.checked_mul(10)?;
    }
    for _ in 0..places {
        value = value.checked_mul(10)?;
    }
    value.checked_add(rest)
}

/// A whole number of cents as the shortest JSON number of dollars.
fn cents_number(cents: i128) -> Option<serde_json::Value> {
    if cents % 100 == 0 {
        return Some(serde_json::Value::from(i64::try_from(cents / 100).ok()?));
    }
    let cents = i64::try_from(cents).ok()?;
    if cents.abs() > 1_000_000_000_000 {
        return None;
    }
    serde_json::Number::from_f64(cents as f64 / 100.0).map(serde_json::Value::Number)
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const WEEKDAYS: &[&str] = &[
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

/// Monday is 0. Accepts a full name or a usual short form.
fn weekday_index(name: &str) -> Option<usize> {
    let name = name.to_ascii_lowercase();
    WEEKDAYS
        .iter()
        .position(|day| *day == name || ((3..=5).contains(&name.len()) && day.starts_with(&name)))
}

/// A calendar date that exists in the Gregorian calendar.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Date {
    year: i64,
    month: i64,
    day: i64,
}

impl Date {
    fn new(year: i64, month: i64, day: i64) -> Option<Self> {
        if !(1600..=9999).contains(&year) || !(1..=12).contains(&month) {
            return None;
        }
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let length = match month {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        (1..=length)
            .contains(&day)
            .then_some(Self { year, month, day })
    }

    /// Reads YYYY-MM-DD.
    fn iso(text: &str) -> Option<Self> {
        let c = re!(r"^(\d{4})-(\d{2})-(\d{2})$").captures(text)?;
        Self::new(
            c.get(1)?.as_str().parse().ok()?,
            c.get(2)?.as_str().parse().ok()?,
            c.get(3)?.as_str().parse().ok()?,
        )
    }

    /// Days since 1970-01-01.
    fn number(self) -> i64 {
        let y = if self.month <= 2 {
            self.year - 1
        } else {
            self.year
        };
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400);
        let shifted = (self.month + 9) % 12;
        let doy = (153 * shifted + 2) / 5 + self.day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// Monday is 0.
    fn weekday(self) -> usize {
        usize::try_from((self.number() + 3).rem_euclid(7)).unwrap_or(0)
    }
}

/// Whether a month has the stated number of days. February is checked
/// against the years the records span.
fn month_has(name: &str, days: i64, years: &[i64]) -> bool {
    let Some(at) = MONTHS.iter().position(|m| m.eq_ignore_ascii_case(name)) else {
        return false;
    };
    let month = i64::try_from(at + 1).unwrap_or(0);
    !years.is_empty()
        && years.iter().all(|year| {
            Date::new(*year, month, days).is_some() && Date::new(*year, month, days + 1).is_none()
        })
}

/// As `calendar_agrees`, giving the sentences such facts were read from.
fn calendar_places(page: &mut read::Page, years: &[i64]) -> Option<Vec<usize>> {
    let mut places = Vec::new();
    let weekdays = page.all(re!(concat!(
        r"(?i)\b(\d{4}-\d{2}-\d{2}) (?:is|was|falls on|fell on|lands on|will be|being) an? ",
        weekday!(),
        r"\b"
    )));
    for hit in weekdays {
        let stated = hit.get(2).and_then(weekday_index);
        let actual = hit.get(1).and_then(Date::iso).map(Date::weekday);
        if stated.is_none() || stated != actual {
            return None;
        }
        places.push(hit.at);
    }
    // The same fact with the date written out: day, month and year.
    let written = page.all(re!(concat!(
        r"\b(?:(\d{1,2})(?:st|nd|rd|th)? (?:of )?",
        month!(),
        r"|",
        month!(),
        r" (\d{1,2})(?:st|nd|rd|th)?,?) (\d{4}) (?:is|was|falls on|fell on|lands on|will be|being) an? (?i:",
        weekday!(),
        r")\b"
    )));
    for hit in written {
        let day = hit.get(1).or(hit.get(4))?.parse::<i64>().ok()?;
        let name = hit.get(2).or(hit.get(3))?;
        let month = i64::try_from(MONTHS.iter().position(|m| *m == name)? + 1).ok()?;
        let date = Date::new(hit.get(5)?.parse().ok()?, month, day)?;
        if hit.get(6).and_then(weekday_index) != Some(date.weekday()) {
            return None;
        }
        places.push(hit.at);
    }
    let dated = page.all(re!(concat!(
        r"\b",
        month!(),
        r" (\d{4}) (?:has|had|having|with|contains|lasts|is) (\d{2})(?: days)?(?: long)?\b"
    )));
    for hit in dated {
        let year = hit.get(2)?.parse::<i64>().ok()?;
        let days = hit.get(3)?.parse::<i64>().ok()?;
        if !month_has(hit.get(1)?, days, &[year]) {
            return None;
        }
        places.push(hit.at);
    }
    let lengths = page.all(re!(
        r"\b((?:(?:January|February|March|April|May|June|July|August|September|October|November|December)(?:, and |, | and )?)+) (?:each )?(?:has|have|having|with|contains?|lasts?|is|are) (\d{2})(?: days)?(?: long)?(?: each)?\b"
    ));
    for hit in lengths {
        let days = hit.get(2).and_then(|d| d.parse::<i64>().ok())?;
        for name in hit
            .get(1)
            .unwrap_or("")
            .split(|c: char| !c.is_ascii_alphabetic())
        {
            let month = MONTHS.contains(&name);
            if !(name.is_empty() || name == "and" || month && month_has(name, days, years)) {
                return None;
            }
        }
        places.push(hit.at);
    }
    places.dedup();
    Some(places)
}

/// A header row and the rows under it, cut at the one delimiter that
/// gives every row the same number of fields.
fn table<'a>(rows: &[&'a str]) -> Option<(Vec<&'a str>, Vec<Vec<&'a str>>)> {
    let (first, rest) = rows.split_first()?;
    let delimiter = ['|', '\t', ';', ',']
        .into_iter()
        .find(|d| first.contains(*d))?;
    let header = fields(first, delimiter);
    let mut body = Vec::new();
    for row in rest {
        let cells = fields(row, delimiter);
        if cells.len() != header.len() || cells.iter().any(|c| c.is_empty()) {
            return None;
        }
        body.push(cells);
    }
    let named = header.iter().all(|h| {
        !h.is_empty()
            && h.bytes()
                .all(|b| b.is_ascii_alphabetic() || b" _-".contains(&b))
            // Rounds and the like may be numbered: "round 1".
            || re!(r"^[A-Za-z]{3,}[ _]?\d$").is_match(h)
    });
    (named && header.len() >= 2 && !body.is_empty()).then_some((header, body))
}

/// A header or phrase reduced to bare lower-case words for comparison.
fn plain(text: &str) -> String {
    text.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn solve(task: &str) -> Option<String> {
    if task.len() > 4096 || !task.is_ascii() || !task.contains("\n\n") {
        return None;
    }
    let raw = Doc::read(task)?;
    let prose = tidy::prose(&raw);
    let doc = Doc {
        prose: prose
            .iter()
            .map(|block| block.iter().map(String::as_str).collect())
            .collect(),
        rows: raw.rows.clone(),
    };
    type Tool = (fn(&Doc) -> bool, fn(&Doc) -> Option<String>);
    let tools: [Tool; 10] = [
        (rename::fits, rename::solve),
        (notice::fits, notice::solve),
        (lockout::fits, lockout::solve),
        (league::fits, league::solve),
        (workdays::fits, workdays::solve),
        (payroll::fits, payroll::solve),
        (bracket::fits, bracket::solve),
        (expenses::fits, expenses::solve),
        (nested::fits, nested::solve),
        (weights::fits, weights::solve),
    ];
    tools
        .iter()
        .filter(|(fits, _)| fits(&doc))
        .find_map(|(_, tool)| tool(&doc))
}

#[cfg(test)]
#[path = "forms/fresh_tests.rs"]
mod fresh_tests;
#[cfg(test)]
#[path = "forms/tests.rs"]
mod tests;
#[cfg(test)]
#[path = "forms/voice_sum_tests.rs"]
mod voice_sum_tests;
#[cfg(test)]
#[path = "forms/voice_tests.rs"]
mod voice_tests;
