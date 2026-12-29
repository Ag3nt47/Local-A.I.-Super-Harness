//! Weekday and month names and Gregorian day arithmetic.

use super::common::{digits, ordinal};

pub(super) const WEEKDAYS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];
const WEEKDAY_TITLES: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// Monday is 0.
pub(super) fn weekday(s: &str) -> Option<i128> {
    i128::try_from(WEEKDAYS.iter().position(|d| *d == s)?).ok()
}

pub(super) fn weekday_title(index: i128) -> Option<&'static str> {
    WEEKDAY_TITLES
        .get(usize::try_from(index.rem_euclid(7)).ok()?)
        .copied()
}

/// January is 1.
pub(super) fn month(s: &str) -> Option<i128> {
    i128::try_from(MONTHS.iter().position(|m| *m == s)? + 1).ok()
}

pub(super) fn leap(year: i128) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

pub(super) fn month_days(year: i128, month: i128) -> Option<i128> {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
        4 | 6 | 9 | 11 => Some(30),
        2 => Some(if leap(year) { 29 } else { 28 }),
        _ => None,
    }
}

/// Days since 1970-01-01 in the Gregorian calendar, for a real date.
pub(super) fn day_number(year: i128, month: i128, day: i128) -> Option<i128> {
    if !(1583..=9999).contains(&year) || day < 1 || day > month_days(year, month)? {
        return None;
    }
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// The date for a day number, as year, month, day.
pub(super) fn civil(number: i128) -> Option<(i128, i128, i128)> {
    if number.abs() > 4_000_000 {
        return None;
    }
    let z = number + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i128::from(month <= 2);
    Some((year, month, day))
}

/// Monday is 0; day number 0 was a Thursday.
pub(super) fn weekday_of(number: i128) -> i128 {
    (number + 3).rem_euclid(7)
}

pub(super) fn iso(number: i128) -> Option<String> {
    let (y, m, d) = civil(number)?;
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

fn day_of_month(s: &str) -> Option<i128> {
    digits(s, 2)
        .or_else(|| ordinal(s).filter(|_| s.as_bytes().first().is_some_and(u8::is_ascii_digit)))
}

/// A day and month, with the year when one is written.
pub(super) fn day_month(s: &str) -> Option<(i128, i128, Option<i128>)> {
    let named = match s {
        "christmas day" => Some((12, 25)),
        "boxing day" => Some((12, 26)),
        "new year's day" => Some((1, 1)),
        _ => None,
    };
    if let Some((m, d)) = named {
        return Some((m, d, None));
    }
    let words: Vec<&str> = s.split(' ').map(|w| w.trim_end_matches(',')).collect();
    let year = |y: &str| digits(y, 4).filter(|_| y.len() == 4);
    let (m, d, y) = match words.as_slice() {
        [d, m] | [d, "of", m] if month(m).is_some() => (month(m)?, day_of_month(d)?, None),
        [m, d] => (month(m)?, day_of_month(d)?, None),
        [d, m, y] | [d, "of", m, y] if month(m).is_some() => {
            (month(m)?, day_of_month(d)?, Some(year(y)?))
        }
        [m, d, y] => (month(m)?, day_of_month(d)?, Some(year(y)?)),
        _ => return None,
    };
    // 29 February is accepted without a year; a leap year stands in for it.
    (d >= 1 && d <= month_days(y.unwrap_or(2000), m)?).then_some((m, d, y))
}

/// A full date as a day number.
pub(super) fn date(s: &str) -> Option<i128> {
    let parts: Vec<&str> = s.split('-').collect();
    if let [y, m, d] = parts.as_slice() {
        if y.len() == 4 && m.len() == 2 && d.len() == 2 {
            return day_number(digits(y, 4)?, digits(m, 2)?, digits(d, 2)?);
        }
    }
    let (m, d, y) = day_month(s)?;
    day_number(y?, m, d)
}
