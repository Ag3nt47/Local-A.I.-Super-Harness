//! Dates as they are written in a sentence, and the question of which date
//! "the third Sunday of September" is in a year, counted on from a stated
//! weekday.

use super::calendar::{day_number, iso, leap, month_days, weekday_of};
use super::common::Form;
use super::read::{grounded, scan, Found, Item, Kind, Line, Problem, Val, EVERYDAY};

/// A date starting at a token: `F` with its year (a day number), `M` without
/// (month * 100 + day). A weekday written just before a full date must be
/// the right one, or the role is `?`.
pub(super) fn dated(line: &Line, at: usize) -> Found {
    let kind = |i: usize| line.toks.get(i).map(|t| &t.kind);
    let number = |i: usize| match kind(i) {
        Some(Kind::Num(q)) if line.text(i).len() <= 2 => q.whole(),
        Some(Kind::Ord(n)) => Some(*n),
        _ => None,
    };
    let year = |i: usize| match kind(i) {
        Some(Kind::Num(q)) if line.text(i).len() == 4 => q.whole(),
        _ => None,
    };
    let month = |i: usize| match kind(i) {
        Some(Kind::Month(m)) => Some(*m),
        _ => None,
    };
    let (claim, from) = match kind(at) {
        Some(Kind::Day(d)) if !line.text(at).ends_with('s') => (Some(*d), at + 1),
        _ => (None, at),
    };
    let full = |day: i128, end: usize| {
        let role = if claim.is_some_and(|d| d != weekday_of(day)) {
            '?'
        } else {
            'F'
        };
        Some((role, end - at, Val::N(day)))
    };
    if let Some(Kind::Iso(day)) = kind(from) {
        return full(*day, from + 1);
    }
    let named = match (line.text(from), line.text(from + 1), line.text(from + 2)) {
        ("christmas", "day", _) => Some((12, 25, 2)),
        ("christmas", "eve", _) => Some((12, 24, 2)),
        ("boxing", "day", _) => Some((12, 26, 2)),
        ("new", "year's", "day") => Some((1, 1, 3)),
        ("new", "year's", "eve") => Some((12, 31, 3)),
        _ => None,
    };
    let of = usize::from(line.text(from + 1) == "of");
    let (m, d, mut end) = if let Some((m, d, len)) = named {
        (m, d, from + len)
    } else if let (Some(d), Some(m)) = (number(from), month(from + 1 + of)) {
        (m, d, from + 2 + of)
    } else if let (Some(m), Some(d)) = (month(from), number(from + 1)) {
        (m, d, from + 2)
    } else {
        return None;
    };
    // 29 February is accepted without a year; a leap year stands in for it.
    (d >= 1 && d <= month_days(year(end).unwrap_or(2000), m)?).then_some(())?;
    if let Some(y) = year(end) {
        end += 1;
        return full(day_number(y, m, d)?, end);
    }
    claim
        .is_none()
        .then_some(('M', end - at, Val::N(m * 100 + d)))
}

/// A four-digit year standing by itself.
pub(super) fn year(line: &Line, at: usize) -> Found {
    match line.toks.get(at).map(|t| &t.kind) {
        Some(Kind::Num(q)) if line.text(at).len() == 4 => {
            let y = q.whole().filter(|y| (1583..=9999).contains(y))?;
            Some(('y', 1, Val::N(y)))
        }
        _ => None,
    }
}

/// "the third Sunday of September", "the last Friday in May": `R`.
fn rule(line: &Line, at: usize) -> Found {
    let kind = |i: usize| line.toks.get(i).map(|t| &t.kind);
    let nth = match kind(at) {
        Some(Kind::Ord(n)) if (1..=5).contains(n) => *n,
        _ if matches!(line.text(at), "last" | "final") => 0,
        _ => return None,
    };
    let Some(Kind::Day(day)) = kind(at + 1) else {
        return None;
    };
    let joined = matches!(line.text(at + 2), "of" | "in");
    let Some(Kind::Month(month)) = kind(at + 3).filter(|_| joined) else {
        return None;
    };
    Some(('R', 4, Val::List(vec![nth, *day, *month])))
}

const ROLES: &[(&str, char)] = &[
    ("gregorian", ' '),
    ("leap year", 'L'),
    ("leap", 'L'),
    ("not", '!'),
    ("every year", ' '),
    ("each year", ' '),
    ("once a year", ' '),
    ("a year", ' '),
    ("per year", ' '),
    ("of every year", ' '),
    ("of each year", ' '),
];

const CALENDARS: &[&str] = &[
    "ordinary",
    "usual",
    "standard",
    "gregorian",
    "normal",
    "regular",
    "common",
    "civil",
    "the",
    "western",
    "modern",
    "everyday",
];

const VOUCHED: &[&str] = &[
    "using",
    "ordinary",
    "usual",
    "standard",
    "gregorian",
    "normal",
    "calendar",
    "held",
    "place",
    "take",
    "takes",
    "fall",
    "falls",
    "happen",
    "happens",
    "occur",
    "occurs",
    "year",
    "leap",
    "regular",
    "applies",
    "given",
    "since",
    "because",
    "event",
    "celebrated",
    "run",
    "staged",
    "assuming",
    "assume",
    "annually",
    "annual",
    "yearly",
    "always",
    "knowing",
    "known",
    "if",
    "suppose",
    "supposing",
    "summer",
    "winter",
];

/// The date of "the third Sunday of September" in a year, from a stated weekday.
pub(super) fn recurring(problem: &Problem) -> Option<String> {
    let lines = &problem.lines;
    let ruled = |l: &Line| (0..l.toks.len()).any(|i| rule(l, i).is_some());
    if problem.form != Form::Date || !lines.iter().any(ruled) {
        return None;
    }
    let (mut anchor, mut pattern, mut asked, mut described) = (None, None, None, None);
    for (index, line) in lines.iter().enumerate() {
        let found = scan(line, ROLES, |at| {
            rule(line, at)
                .or_else(|| dated(line, at))
                .or_else(|| year(line, at))
        });
        found
            .safe(
                line,
                &[
                    "since",
                    "assuming",
                    "assume",
                    "if",
                    "suppose",
                    "supposing",
                    "summer",
                    "winter",
                ],
            )
            .then_some(())?;
        // Only the everyday calendar is counted in.
        for (i, tok) in line.toks.iter().enumerate() {
            if tok.text.starts_with("calendar") && !CALENDARS.contains(&line.before(i)) {
                return None;
            }
        }
        let shape = found.shape.as_str();
        if shape.is_empty() {
            let known = index == 0 || line.has("calendar");
            (known && !line.asks).then_some(())?;
            continue;
        }
        if line.asks {
            let wh = line.has_any(&["what", "which", "when"]);
            // A question that states the rule itself names the event there:
            // one short run of new words is that name.
            let fresh: Vec<usize> = found
                .glue
                .iter()
                .copied()
                .filter(|i| !EVERYDAY.contains(&line.text(*i)) && !VOUCHED.contains(&line.text(*i)))
                .collect();
            let run =
                fresh.len() <= 3 && fresh.windows(2).all(|w| matches!(w, [a, b] if a + 1 == *b));
            let named = shape.contains('R') && run;
            (wh && (named || grounded(lines, line, &found, VOUCHED))).then_some(())?;
        }
        let clauses = [
            re!(r"^Fw"),
            re!(r"^wF"),
            re!(r"^R"),
            re!(r"^y!?L"),
            re!(r"^!?Ly"),
            re!(r"^y"),
            re!(r"^yMw|^Mwy"),
        ];
        // "In 2026, 1 January is a Thursday" gives the year apart from the day.
        let apart = |rest: &str| {
            clauses
                .get(6)
                .and_then(|r| r.find(rest))
                .map(|m| (6, m.end()))
        };
        let mut at = 0;
        while at < shape.len() {
            let rest = shape.get(at..)?;
            let (form, len) = apart(rest).or_else(|| {
                let fits = |(f, r): (usize, &&crate::harness::pattern::Regex)| {
                    Some((f, r.find(rest)?.end()))
                };
                clauses.iter().enumerate().find_map(fits)
            })?;
            let part = found.items.get(at..at + len)?;
            let pick = |kind: char| part.iter().find(|m| m.kind == kind);
            match form {
                0 | 1 => {
                    if anchor.is_some() {
                        return None;
                    }
                    anchor = Some((pick('F')?.n()?, pick('w')?.n()?));
                }
                6 => {
                    let (year, day) = (pick('y')?.n()?, pick('M')?.n()?);
                    if anchor.is_some() {
                        return None;
                    }
                    anchor = Some((day_number(year, day / 100, day % 100)?, pick('w')?.n()?));
                }
                2 => {
                    if pattern.is_some() {
                        return None;
                    }
                    pattern = Some(pick('R')?.clone());
                }
                3 | 4 => {
                    let stated = !part.iter().any(|m| m.kind == '!');
                    let year = pick('y')?.n()?;
                    (leap(year) == stated).then_some(())?;
                    // "... in 2032, a leap year?" also says which year is asked.
                    let placed = matches!(line.before(pick('y')?.at), "in" | "for" | "during");
                    if line.asks && placed {
                        described = Some(year);
                    }
                }
                _ => {
                    // The one bare year is the year the question is about.
                    if asked.is_some() || !line.asks {
                        return None;
                    }
                    asked = pick('y')?.n();
                }
            }
            at += len;
        }
    }
    let ((known, known_day), pattern, year) = (anchor?, pattern?, asked.or(described)?);
    let Val::List(parts) = &pattern.val else {
        return None;
    };
    let [nth, day, in_month] = parts.as_slice() else {
        return None;
    };
    let first = day_number(year, *in_month, 1)?;
    if (first - known).abs() > 150_000 {
        return None;
    }
    // Weekdays are counted on from the stated one, not looked up.
    let first_day = (known_day + first - known).rem_euclid(7);
    let length = month_days(year, *in_month)?;
    let earliest = 1 + (day - first_day).rem_euclid(7);
    let on = match nth {
        0 => earliest + 7 * ((length - earliest) / 7),
        n => earliest + 7 * (n - 1),
    };
    (on <= length).then_some(())?;
    iso(day_number(year, *in_month, on)?)
}

/// The value of the first item of a kind.
pub(super) fn pick(items: &[Item], kind: char) -> Option<&Item> {
    items.iter().find(|m| m.kind == kind)
}
