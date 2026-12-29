//! The unpaid break: how long it is and which shifts it is taken from.

use super::payroll::Rest;
use super::read::Page;
use super::roles::day_groups;
use super::scaled;

#[rustfmt::skip]
const BREAK_NOISE: &[&str] = &[
    "long", "lasting", "lasts", "taken", "off", "hour", "hours", "minute", "minutes", "shift",
    "shifts", "unpaid", "break", "breaks", "lunch", "pause", "rest", "each", "every", "all",
    "any", "if", "when", "where", "whenever", "but", "nothing", "without", "deduct", "deducted",
    "deduction", "deductions", "subtract", "subtracted", "minus", "less", "time", "times",
    "include", "includes", "included", "including", "loses", "exactly", "that", "only",
    "otherwise", "other", "more", "longer", "shorter", "length", "whole", "rule", "however",
    "must", "same", "free", "half", "left", "clocked", "taking", "don't", "doesn't", "isn't",
    "aren't", "under", "below", "at", "over", "above", "beyond", "exceeding", "exceed",
    "exceeds", "greater", "least",
];

/// A number of hours in minutes.
pub(super) fn hours_worth(text: &str) -> Option<i64> {
    let lower = text.to_ascii_lowercase();
    let (lower, half) = match lower.strip_suffix(" and a half") {
        Some(rest) => (rest, 30),
        None => (lower.as_str(), 0),
    };
    let ordinals = [
        "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth", "eleventh", "twelfth",
    ];
    let hundredths = if let Some(at) = ordinals.iter().position(|w| *w == lower) {
        i128::try_from(at + 4).ok()? * 100
    } else if let Some(n) = super::count(lower) {
        i128::from(n) * 100
    } else {
        scaled(lower, 2)?
    };
    let minutes = hundredths * 60;
    if minutes % 100 != 0 {
        return None;
    }
    i64::try_from(minutes / 100).ok()?.checked_add(half)
}

/// A stretch of time named in a rule about breaks.
struct Length {
    minutes: i64,
    start: usize,
    end: usize,
}

/// Every length of time in a text, "4 hours 30 minutes" being one.
fn lengths(text: &str) -> Option<Vec<Length>> {
    let mut out = Vec::new();
    for c in re!(r"(?i)\b(?:(\d{1,2}(?:\.\d{1,2})?|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)( and a half)?[- ]hours?(?:(?: and)? (\d{1,2}|ten|fifteen|twenty|thirty|forty-five)[- ]minutes?)?|(\d{1,3}|ten|fifteen|twenty|thirty|forty|forty-five|sixty)[- ]min(?:ute)?s?|(half an hour|half[- ]hour|a half hour)|((?:a |one )?quarter(?: of an|-| )hour)|(three[- ]quarters of an hour)|(an hour|one hour|one-hour|1-hour))\b").captures_iter(text) {
        let whole = c.get(0)?;
        let small = |m: &str| -> Option<i64> {
            Some(match m.to_ascii_lowercase().as_str() {
                "ten" => 10,
                "fifteen" => 15,
                "twenty" => 20,
                "thirty" => 30,
                "forty" => 40,
                "forty-five" => 45,
                "sixty" => 60,
                digits => digits.parse().ok()?,
            })
        };
        let minutes = if let Some(h) = c.get(1) {
            let half = if c.get(2).is_some() { 30 } else { 0 };
            let more = c.get(3).map_or(Some(0), |m| small(m.as_str()))?;
            hours_worth(h.as_str())? + half + more
        } else if let Some(m) = c.get(4) {
            small(m.as_str())?
        } else if c.get(5).is_some() {
            30
        } else if c.get(6).is_some() {
            15
        } else if c.get(7).is_some() {
            45
        } else {
            60
        };
        out.push(Length { minutes, start: whole.start(), end: whole.end() });
    }
    Some(out)
}

/// How a length is compared in the words around it.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Over,
    AtLeast,
    UpTo,
    Under,
}

fn side(text: &str, length: &Length) -> Option<Side> {
    let before = text.get(..length.start)?;
    let after = text.get(length.end..)?;
    let denied = re!(r"(?i)\b(?:no|not)(?: [a-z]+)? (?:longer|more|over)(?: than)?(?: [a-z]+)? ?$")
        .is_match(before);
    if denied {
        return Some(Side::UpTo);
    }
    if re!(r"(?i)^(?: exactly| long)?,? (?:or|and) (?:more|longer|over|above|upwards)\b")
        .is_match(after)
        || re!(r"(?i)\b(?:at least|not less than|no less than|reach(?:es|ing)?|minimum of) ?$")
            .is_match(before)
    {
        return Some(Side::AtLeast);
    }
    let inclusive = re!(r"(?i)^(?: exactly| long| in length)?,? (?:or|and) (?:less|under|shorter|fewer|below)\b|^(?: exactly)?,? or (?:a )?(?:shorter|less)").is_match(after);
    if inclusive || re!(r"(?i)\b(?:up to(?: and including)?|at most|at or (?:under|below)|exactly|maximum of) ?$").is_match(before) {
        return Some(Side::UpTo);
    }
    if re!(r"(?i)\b(?:longer than|more than|over|above|exceed(?:s|ing)?|in excess of|beyond|greater than|past)(?: the)? ?$").is_match(before) {
        return Some(Side::Over);
    }
    if re!(r"(?i)\b(?:shorter than|less than|under|below|fewer than) ?$").is_match(before) {
        return Some(Side::Under);
    }
    None
}

/// Whether a clause says that nothing is taken off.
fn spares(clause: &str) -> bool {
    re!(r"(?i)\b(?:nothing|none|no (?:deduction|break|deductions|breaks|unpaid|such|time|pause|rest|reduction)|(?:not|n't|never) (?:\w+ )?(?:deducted|reduced|docked|include|have|has|lose|contain|apply|subtracted|shortened|taken|get|affected|any)|in full|unaffected|left alone|without (?:a |any )?(?:break|deduction)|as (?:it is|they are)|unchanged)\b").is_match(clause)
}

/// The unpaid break, from the sentences that speak of one.
pub(super) fn read_rest(page: &mut Page) -> Option<Option<Rest>> {
    let speaks = re!(
        r"(?i)\b(?:breaks?|lunch|meal|tea|pause|unpaid|deduct(?:ed|s|ion|ions)?|subtract(?:ed)?|take off|taken (?:off|away|out|from)|takes? (?:off|away)|taking off|docked?|knocked? off|comes? off|los(?:e|es)|remov(?:e|ed|es)|paid in full|(?:minutes?'?|an?|of|for|unpaid|no|meal) rest|rest (?:break|period|pause)s?|(?:shorter|other) (?:shifts|ones)|(?:have|has|get|gets) none)\b"
    );
    let priced = re!(
        r"(?i)\$|\b(?:rates?|twice|double|overtime|triple|time[- ]and[- ]a[- ]half)\b|\btimes (?:the|that|their)\b"
    );
    let mut limit: Option<(i64, bool)> = None;
    let mut pause: Option<i64> = None;
    let mut restated: Vec<(i64, Side)> = Vec::new();
    let mut spoken = Vec::new();
    let mut unpaid = false;
    for at in 0..page.len() {
        let text = page.text(at);
        if page.touched(at) || !speaks.is_match(text) || priced.is_match(text) {
            continue;
        }
        if !day_groups(text).is_empty() {
            return None;
        }
        spoken.push(at);
        let all = lengths(text)?;
        unpaid |= re!(r"(?i)\b(?:unpaid|(?:not|n't|never)(?: be| get)? pa(?:id|y)(?: for)?|without pay|deduct(?:ed|s|ion|ions)?|subtract(?:ed)?|tak(?:e|en|es|ing)(?: [a-z0-9]+){0,4} (?:off|away|out)|taken from|docked?|knocked? off|comes? off|los(?:e|es)|remov(?:e|ed|es))\b").is_match(text);
        if re!(r"(?i)\b(?:(?:is|are|counts? as) (?:fully |still )?paid|an? paid (?:[0-9a-z-]+ ){0,2}(?:break|lunch|pause|rest)|paid (?:break|lunch|pause|rest))\b").is_match(text)
            && !re!(r"(?i)\bpaid in full\b").is_match(text)
        {
            return None;
        }
        let brief =
            re!(r"(?i)\b(?:shorter (?:shifts?|ones)|or (?:less|shorter|under|fewer)|otherwise)\b")
                .is_match(text);
        if brief && !spares(text) && !re!(r"(?i)\bpaid in full\b").is_match(text) {
            return None;
        }
        // Clause by clause: what is taken off long shifts and what is
        // said of the others.
        let mut start = 0;
        let mut cuts: Vec<(usize, usize)> = re!(r", | but | and |: | - ")
            .find_iter(text)
            .map(|m| (m.start(), m.end()))
            .filter(|(from, to)| !all.iter().any(|l| l.start < *to && *from < l.end))
            // "5 hours, or shorter" is one clause.
            .filter(|(_, to)| !re!(r"(?i)^(?:or|and) (?:less|under|shorter|fewer|more|longer)\b|^(?:less|under|shorter|fewer|longer|more)\b").is_match(text.get(*to..).unwrap_or("")))
            .collect();
        cuts.push((text.len(), text.len()));
        let mut last: Option<Side> = None;
        for (end, next) in cuts {
            let clause = text.get(start..end)?;
            let from = start;
            start = next;
            let mut sided = None;
            for length in all.iter().filter(|l| from <= l.start && l.end <= end) {
                match side(text, length) {
                    Some(way) => {
                        if sided.replace(way).is_some() {
                            return None;
                        }
                        match way {
                            Side::Over | Side::AtLeast => {
                                let rule = (length.minutes, way == Side::AtLeast);
                                if limit.is_some_and(|known| known != rule) {
                                    return None;
                                }
                                limit = Some(rule);
                            }
                            _ => restated.push((length.minutes, way)),
                        }
                    }
                    None => {
                        if pause.is_some_and(|known| known != length.minutes) {
                            return None;
                        }
                        pause = Some(length.minutes);
                    }
                }
                page.mark(at, length.start, length.end);
            }
            last = sided.or(last);
            // Long shifts lose time and short ones do not, never the
            // other way about.
            let short = re!(r"(?i)\b(?:shorter|other|otherwise)\b").is_match(clause)
                || matches!(last, Some(Side::UpTo | Side::Under));
            if spares(clause) && !short {
                return None;
            }
            let bare = all
                .iter()
                .any(|l| from <= l.start && l.end <= end && side(text, l).is_none());
            if bare && matches!(last, Some(Side::UpTo | Side::Under)) {
                return None;
            }
        }
    }
    for at in &spoken {
        page.all_in(*at, speaks);
        page.excuse(*at, BREAK_NOISE);
    }
    match (limit, pause) {
        (Some((limit, at_limit)), Some(pause)) if unpaid => {
            // The rule told from the other side must be the same rule.
            let agrees = restated
                .iter()
                .all(|(minutes, way)| *minutes == limit && (*way == Side::Under || !at_limit));
            (agrees && pause < limit && pause <= 90).then_some(Some(Rest {
                limit,
                at_limit,
                pause,
            }))
        }
        (None, None) if spoken.is_empty() => Some(None),
        _ => None,
    }
}
