//! Exact decimals, counts in words and calendar dates.

use super::text::group;

/// Decimals are held as whole ten-thousandths so sums and products stay exact.
pub(super) const UNIT: i128 = 10_000;

/// A plain decimal with up to four places, as ten-thousandths.
pub(super) fn dec(s: &str) -> Option<i128> {
    let (whole, part) = s.split_once('.').unwrap_or((s, "0"));
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !digits(part) || whole.len() > 9 || part.len() > 4 {
        return None;
    }
    let mut part_value: i128 = part.parse().ok()?;
    for _ in part.len()..4 {
        part_value *= 10;
    }
    Some(whole.parse::<i128>().ok()? * UNIT + part_value)
}

pub(super) fn whole(s: &str) -> Option<i128> {
    (!s.is_empty() && s.len() <= 9 && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

const COUNTS: &str =
    "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen \
    fifteen sixteen seventeen eighteen nineteen twenty";
const ORDINALS: &str =
    "zeroth first second third fourth fifth sixth seventh eighth ninth tenth eleventh twelfth";

/// A count written in digits or as a word up to twenty.
pub(super) fn count(s: &str) -> Option<i128> {
    let lower = s.to_ascii_lowercase();
    match COUNTS.split(' ').position(|w| w == lower) {
        Some(n) => Some(n as i128),
        None => whole(s),
    }
}

/// An ordinal such as "fifth" or "25th".
pub(super) fn ordinal(s: &str) -> Option<i128> {
    let lower = s.to_ascii_lowercase();
    if let Some(n) = ORDINALS.split(' ').position(|w| w == lower) {
        return Some(n as i128);
    }
    let digits = lower.trim_end_matches(|c: char| c.is_ascii_lowercase());
    let n = whole(digits)?;
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    (lower.strip_prefix(digits)? == suffix).then_some(n)
}

/// The shortest decimal for a value in ten-thousandths.
pub(super) fn show(value: i128) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let size = value.unsigned_abs();
    let unit = UNIT.unsigned_abs();
    let part = format!("{:04}", size % unit);
    let part = part.trim_end_matches('0');
    if part.is_empty() {
        format!("{sign}{}", size / unit)
    } else {
        format!("{sign}{}.{part}", size / unit)
    }
}

/// A fixed number of decimals, for a value already scaled by that power of ten.
pub(super) fn fixed(scaled: i128, places: u32) -> Option<String> {
    if scaled < 0 || places > 4 {
        return None;
    }
    let unit = 10i128.checked_pow(places)?;
    if places == 0 {
        return Some(scaled.to_string());
    }
    Some(format!(
        "{}.{:0width$}",
        scaled / unit,
        scaled % unit,
        width = places as usize
    ))
}

/// Money with two decimals; `per_cent` is how many of the value's units make a cent.
/// Defers when the value is not a whole number of cents, since no rounding was stated.
pub(super) fn money(value: i128, per_cent: i128) -> Option<String> {
    if per_cent <= 0 || value < 0 || value % per_cent != 0 {
        return None;
    }
    fixed(value / per_cent, 2)
}

/// Rounds a non-negative ratio to the given places. An exact half defers:
/// conventions differ on which way it goes.
pub(super) fn round(top: i128, bottom: i128, places: u32) -> Option<i128> {
    if top < 0 || bottom <= 0 || places > 4 {
        return None;
    }
    let scaled = top.checked_mul(10i128.checked_pow(places)?)?;
    let (floor, twice) = (scaled / bottom, (scaled % bottom).checked_mul(2)?);
    match twice.cmp(&bottom) {
        std::cmp::Ordering::Less => Some(floor),
        std::cmp::Ordering::Greater => Some(floor + 1),
        std::cmp::Ordering::Equal => None,
    }
}

/// Days from 1970-01-01 for a valid calendar date.
pub(super) fn day_number(year: i128, month: i128, day: i128) -> Option<i128> {
    if !(1900..=2200).contains(&year) || day < 1 || day > month_days(year, month)? {
        return None;
    }
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

pub(super) fn month_days(year: i128, month: i128) -> Option<i128> {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    Some(match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    })
}

pub(super) fn month(name: &str) -> Option<i128> {
    const NAMES: [&str; 12] = [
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
    let lower = name.to_ascii_lowercase();
    NAMES
        .iter()
        .position(|n| *n == lower)
        .map(|i| i as i128 + 1)
}

/// An ISO date as a day number.
pub(super) fn date(s: &str) -> Option<i128> {
    let c = re!(r"(?-u)^(\d{4})-(\d{2})-(\d{2})$").captures(s)?;
    day_number(
        whole(group(&c, 1))?,
        whole(group(&c, 2))?,
        whole(group(&c, 3))?,
    )
}
