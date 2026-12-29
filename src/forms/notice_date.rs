//! The written form of the date in a notice, from an example, a pattern of
//! letters or a description.

use super::notice::Style;
use super::read::Page;
use super::{Date, MONTHS};

/// Words that describe the written form of the date.
#[rustfmt::skip]
const STYLE_NOISE: &[&str] = &[
    "first", "last", "then", "after", "before", "followed", "comma", "day", "month", "year",
    "full", "name", "number", "digit", "digits", "two-digit", "four-digit", "three-letter",
    "letter", "letters", "abbreviation", "abbreviated", "short", "numeric", "always", "must",
    "should", "leading", "zero", "padded", "month's", "months", "long", "all", "four", "two",
    "three", "one", "slash", "slashes", "separated", "space", "spaces", "single", "line",
    "every", "each", "also", "when", "where", "whole",
];

/// The month a name or its first three letters stands for, and whether
/// the name was cut short. None when the word could be either.
fn month_named(word: &str) -> Option<(i64, Option<bool>)> {
    let at = MONTHS
        .iter()
        .position(|m| *m == word || m.get(..3) == Some(word))?;
    let full = *MONTHS.get(at)?;
    let short = if full.len() == 3 {
        None
    } else {
        Some(word.len() == 3)
    };
    Some((i64::try_from(at + 1).ok()?, short))
}

/// Whether a one-digit number was written with a leading zero; None
/// when the number shown has two digits of its own.
fn padding(digits: &str) -> Option<bool> {
    match digits.as_bytes() {
        [_] => Some(false),
        [b'0', _] => Some(true),
        _ => None,
    }
}

/// Joins what two sources say about one yes-or-no point.
fn agree(a: Option<bool>, b: Option<bool>) -> Option<Option<bool>> {
    match (a, b) {
        (Some(x), Some(y)) if x != y => None,
        _ => Some(a.or(b)),
    }
}

/// One reading of the date's form: its sentence, the form, and whether
/// the month is known to be cut short.
type Found = (usize, Style, Option<bool>);

/// Adds one more sighting of the date's form; false when two disagree.
fn see(found: &mut Option<Found>, at: usize, style: Style, short_known: Option<bool>) -> bool {
    match found {
        Some((place, known, short)) => {
            let same = *place == at
                && known.month_first == style.month_first
                && known.comma == style.comma
                && known.digits.map(|d| d.0) == style.digits.map(|d| d.0);
            let Some(padded) = agree(known.padded, style.padded) else {
                return false;
            };
            let Some(named) = agree(*short, short_known) else {
                return false;
            };
            let month_pad = match (known.digits, style.digits) {
                (Some((_, a)), Some((_, b))) => match agree(a, b) {
                    Some(pad) => pad,
                    None => return false,
                },
                _ => None,
            };
            known.padded = padded;
            *short = named;
            if let Some((_, pad)) = &mut known.digits {
                *pad = month_pad;
            }
            same
        }
        None => {
            *found = Some((at, style, short_known));
            true
        }
    }
}

/// The written form of the date: an example, a pattern of letters, or
/// both, held against the words around them.
pub(super) fn read_style(page: &mut Page, dated: &str) -> Option<Option<Style>> {
    let mut found: Option<Found> = None;
    // A date in words: day and month in either order, then the year.
    for hit in page.all(re!(
        r"\b(?:(\d{1,2}) ([A-Z][a-z]{2,8})|([A-Z][a-z]{2,8}) (\d{1,2}))(,?) (\d{4})\b"
    )) {
        let month_first = hit.has(3);
        let (day, month) = if month_first {
            (hit.get(4)?, hit.get(3)?)
        } else {
            (hit.get(1)?, hit.get(2)?)
        };
        let (month, short) = month_named(month)?;
        Date::new(hit.get(6)?.parse().ok()?, month, day.parse().ok()?)?;
        let comma = hit.get(5) == Some(",");
        // A comma is only read after the day.
        if comma && !month_first {
            return None;
        }
        let style = Style {
            month_first,
            comma,
            padded: padding(day),
            short: false,
            digits: None,
        };
        if !see(&mut found, hit.at, style, short) {
            return None;
        }
    }
    // A date all in digits; which part is the day is settled below.
    let mut numeric: Option<(usize, i64, i64)> = None;
    for hit in page.all(re!(r"\b(\d{1,2})([/.])(\d{1,2})([/.])(\d{4})\b")) {
        if hit.get(2) != hit.get(4) || numeric.is_some() || found.is_some() {
            return None;
        }
        let gap = hit.get(2)?.chars().next()?;
        let (a, b) = (hit.get(1)?, hit.get(3)?);
        numeric = Some((hit.at, a.parse().ok()?, b.parse().ok()?));
        // Held as day first until the pattern or the words say otherwise.
        let style = Style {
            month_first: false,
            comma: false,
            padded: padding(a),
            short: false,
            digits: Some((gap, padding(b))),
        };
        found = Some((hit.at, style, None));
    }
    // A pattern of letters such as DD/MM/YYYY or Month D, YYYY.
    let mut lettered = false;
    for hit in page.all(re!(
        r"\b(?:(DD?)([ /.])(MM?|Mon|Month|MMMM?)|(MM?|Mon|Month|MMMM?)([ /.])(DD?))(,?)([ /.])YYYY\b"
    )) {
        let month_first = hit.has(4);
        let (day, month, gap) = if month_first {
            (hit.get(6)?, hit.get(4)?, hit.get(5)?)
        } else {
            (hit.get(1)?, hit.get(3)?, hit.get(2)?)
        };
        let comma = hit.get(7) == Some(",");
        if gap != hit.get(8)? || (comma && !month_first) {
            return None;
        }
        let digits = matches!(month, "M" | "MM");
        if digits == (gap == " ") || (digits && comma) {
            return None;
        }
        let style = Style {
            month_first,
            comma,
            padded: Some(day.len() == 2),
            short: false,
            digits: digits.then_some((gap.chars().next()?, Some(month.len() == 2))),
        };
        let short = (!digits).then_some(matches!(month, "Mon" | "MMM"));
        // The pattern settles the order of an example in digits.
        if let (Some((_, a, b)), Some((_, known, _))) = (numeric, &mut found) {
            if month_first {
                let (day_pad, month_pad) = (known.digits?.1, known.padded);
                known.month_first = true;
                known.padded = day_pad;
                known.digits = Some((known.digits?.0, month_pad));
                if a > 12 {
                    return None;
                }
            } else if b > 12 {
                return None;
            }
        }
        if !see(&mut found, hit.at, style, short) {
            return None;
        }
        lettered = true;
    }
    let Some((at, mut style, mut short)) = found else {
        return Some(None);
    };
    // The words around must tell the same story.
    let said = page.text(at).to_ascii_lowercase();
    let spot = |word: &str| {
        re!(r"[a-z]+")
            .find_iter(&said)
            .position(|m| m.as_str() == word)
    };
    if let Some((_, a, b)) = numeric.filter(|_| !lettered) {
        // Digits alone do not say which part is the day.
        let by_words = match (spot("day"), spot("month")) {
            (Some(day), Some(month)) => Some(month < day),
            _ => None,
        };
        let by_size = match (a > 12, b > 12) {
            (true, false) => Some(false),
            (false, true) => Some(true),
            (true, true) => return None,
            _ => None,
        };
        let month_first = agree(by_words, by_size)??;
        if month_first {
            let (day_pad, month_pad) = (style.digits?.1, style.padded);
            style.month_first = true;
            style.padded = day_pad;
            style.digits = Some((style.digits?.0, month_pad));
        }
    }
    if let (Some(day), Some(month)) = (spot("day"), spot("month")) {
        if (month < day) != style.month_first {
            return None;
        }
    }
    if spot("year").is_some_and(|y| spot("month").is_some_and(|m| y < m)) {
        return None;
    }
    for placed in re!(r"\b(day|month|year)(?: name| number| part)?(?: comes| goes| is| written| placed| put)? (first|last)\b")
        .captures_iter(&said)
    {
        let part = placed.get(1).map_or("", |m| m.as_str());
        let first = placed.get(2).is_some_and(|m| m.as_str() == "first");
        let fits = match (part, first) {
            ("month", true) => style.month_first,
            ("day", true) => !style.month_first,
            ("year", false) => true,
            _ => false,
        };
        if !fits {
            return None;
        }
    }
    // How the month is written, in words.
    let cut = re!(r"\bthree[- ]letter\b|\babbreviat|\bshort(?:ened)? (?:form|name|month)\b|\bfirst three letters\b").is_match(&said);
    let whole = re!(r"\b(?:full|whole|complete|long|unabbreviated)\b|\b(?:spelled|spelt|written) out\b|\bin full\b|\bin words\b").is_match(&said);
    if style.digits.is_some() {
        if cut || whole {
            return None;
        }
    } else {
        let worded = match (cut, whole) {
            (true, true) => return None,
            (true, false) => Some(true),
            (false, true) => Some(false),
            _ => None,
        };
        short = agree(short, worded)?;
        // With nothing said, a name of more than three letters is whole.
        style.short = short?;
    }
    if re!(r"\bcomma\b").is_match(&said) && !style.comma {
        return None;
    }
    if re!(r"\b(?:two|2)[- ]digit year\b|\byear (?:as|with|in) (?:two|2) digits\b").is_match(&said)
    {
        return None;
    }
    // Leading zeros, in words.
    let bare = re!(
        r"\b(?:no|without(?: a| any)?|drop(?:ping)? the|omit(?:ting)? the) (?:leading |extra )?(?:zero(?:s|es)?|padding)\b"
    );
    let zeroed = re!(
        r"\b(?:two|2)[- ]digit (day|month)\b|\b(day|month)(?: number)? (?:as|with|in|using) (?:two|2) digits\b|\b(?:with|keep(?:ing)?|has|have|gets?|add(?:ing)?|using|use) (?:a |the )?leading zero\b|\bzero[- ]padded\b"
    );
    let mut worded: Option<bool> = None;
    if let Some(m) = bare.find(&said) {
        page.mark(at, m.start(), m.end());
        worded = Some(false);
    }
    for c in zeroed.captures_iter(&said) {
        let whole = c.get(0)?;
        if !page.is_unread(at, whole.start(), whole.end()) {
            continue;
        }
        if worded == Some(false) {
            return None;
        }
        match c.get(1).or(c.get(2)).map(|m| m.as_str()) {
            Some("month") => {
                let (gap, pad) = style.digits?;
                style.digits = Some((gap, agree(pad, Some(true))?));
            }
            _ => worded = Some(true),
        }
    }
    style.padded = agree(style.padded, worded)?;
    // The sentence must be about the date on the record.
    let about =
        re!(r"\bdates?\b").is_match(&said) || dated.split(' ').all(|word| said.contains(word));
    if !about {
        return None;
    }
    page.excuse(at, STYLE_NOISE);
    let more: Vec<&str> = dated.split(' ').collect();
    page.excuse(at, &more);
    Some(Some(style))
}
