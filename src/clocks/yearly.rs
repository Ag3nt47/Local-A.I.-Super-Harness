//! Second reader for a yearly event on the nth weekday of a month, and the
//! shared reading of written dates.

use super::calendar::{day_number, iso, leap, month_days, weekday_of};
use super::common::Form;
use super::plain::{Leave, Page};
use super::read::Kind;

/// A written date at a token: month, day, the year if one is given, and
/// how many tokens it covers.
pub(super) fn dated(page: &Page, l: usize, i: usize) -> Option<(i128, i128, Option<i128>, usize)> {
    let kind = |k: usize| page.tok(l, i + k).map(|t| &t.kind);
    let small = |k: usize| match kind(k)? {
        Kind::Num(n) => n.whole().filter(|d| (1..=31).contains(d)),
        Kind::Ord(n) => Some(*n).filter(|d| (1..=31).contains(d)),
        _ => None,
    };
    let month = |k: usize| match kind(k)? {
        Kind::Month(m) => Some(*m),
        _ => None,
    };
    let year = |k: usize| match kind(k)? {
        Kind::Num(n) => n
            .whole()
            .filter(|y| (1583..=9999).contains(y) && page.text(l, i + k).len() == 4),
        _ => None,
    };
    // "New Year's Day 2043 (1 January)".
    if page.text(l, i) == "new" && page.text(l, i + 1) == "year's" && page.text(l, i + 2) == "day" {
        let of = usize::from(matches!(page.text(l, i + 3), "of" | "in"));
        let y = year(3 + of);
        let mut len = if y.is_some() { 4 + of } else { 3 };
        if small(len) == Some(1) && month(len + 1) == Some(1) {
            len += 2;
        }
        return Some((1, 1, y, len));
    }
    // "The first day of 2051".
    if small(0) == Some(1) && page.text(l, i + 1) == "day" && page.text(l, i + 2) == "of" {
        if let Some(y) = year(3) {
            return Some((1, 1, Some(y), 4));
        }
    }
    let (m, d, len) = if let (Some(d), Some(m)) = (small(0), month(1)) {
        (m, d, 2)
    } else if let (Some(d), "of", Some(m)) = (small(0), page.text(l, i + 1), month(2)) {
        (m, d, 3)
    } else if let (Some(m), Some(d)) = (month(0), small(1)) {
        (m, d, 2)
    } else {
        return None;
    };
    let y = year(len);
    (d <= month_days(y.unwrap_or(2000), m)?).then_some((m, d, y, len + usize::from(y.is_some())))
}

pub(super) const WORDS: &[&str] = &[
    "held",
    "holds",
    "hold",
    "falls",
    "fall",
    "fell",
    "occurs",
    "occur",
    "year",
    "years",
    "annual",
    "annually",
    "yearly",
    "calendar",
    "gregorian",
    "meets",
    "meet",
    "run",
    "runs",
    "gives",
    "gave",
    "applies",
    "apply",
    "applied",
    "leap",
    "event",
    "month",
    "weekday",
    "has",
    "lands",
    "land",
    "comes",
    "being",
    "written",
    "write",
    "reply",
    "requested",
    "general",
    "rules",
    "rule",
    "book",
    "hotel",
    "happens",
    "happen",
    "under",
    "reference",
    "carried",
    "namely",
    "closed",
    "standard",
];

/// "On what weekday is it held?" asks for no date.
pub(super) fn odd(page: &Page) -> bool {
    // "Every decade", "most years": not once in each year.
    let sparse = |l: &super::read::Line| {
        (0..l.toks.len()).any(|i| {
            let next = l.text(i + 1);
            matches!(l.text(i), "every" | "each")
                && matches!(
                    next,
                    "decade"
                        | "century"
                        | "leap"
                        | "month"
                        | "other"
                        | "even"
                        | "odd"
                        | "second"
                        | "third"
                        | "few"
                )
                || matches!(
                    l.text(i),
                    "most" | "some" | "many" | "certain" | "alternate" | "few"
                ) && next == "years"
        })
    };
    page.lines.iter().any(|l| {
        l.asks && l.has("weekday")
            || l.has_any(&["julian", "lunar", "hebrew", "islamic", "fiscal"])
            || sparse(l)
    })
}

pub(super) fn yearly(page: &mut Page) -> Option<String> {
    // A "summer concert" is no change of the clocks here.
    for l in 0..page.lines.len() {
        for i in 0..page.lines.get(l).map_or(0, |x| x.toks.len()) {
            let season = matches!(page.text(l, i), "summer" | "winter" | "spring" | "autumn");
            if season && page.text(l, i + 1) != "time" {
                page.mark(l, i, 1);
            }
        }
    }
    if page.form != Form::Date {
        return None;
    }
    let mut rule = None;
    let mut anchors: Vec<i128> = Vec::new();
    let mut leaps: Vec<i128> = Vec::new();
    for l in 0..page.lines.len() {
        let n = page.lines.get(l)?.toks.len();
        let mut i = 0;
        while i < n {
            let kind = |k: usize| page.tok(l, k).map(|t| t.kind.clone());
            // "the fourth Thursday of October"
            let nth = match kind(i) {
                Some(Kind::Ord(k)) => Some(k),
                _ if page.text(l, i) == "last" => Some(0),
                _ => None,
            };
            if let (Some(nth), Some(Kind::Day(day)), "of" | "in", Some(Kind::Month(month))) =
                (nth, kind(i + 1), page.text(l, i + 2), kind(i + 3))
            {
                if rule.replace((nth, day, month)).is_some() {
                    return None;
                }
                page.mark(l, i, 4);
                i += 4;
                continue;
            }
            if let Some((m, d, Some(y), len)) = dated(page, l, i) {
                // The date must be said to be a weekday, and truly be it.
                let mut k = i + len;
                while matches!(
                    page.text(l, k),
                    "is" | "a" | "was" | "falls" | "fell" | "on" | "will" | "be" | "lands"
                ) {
                    k += 1;
                }
                let Some(Kind::Day(day)) = kind(k) else {
                    return None;
                };
                let number = day_number(y, m, d)?;
                (weekday_of(number) == day).then_some(())?;
                anchors.push(y);
                page.mark(l, i, k + 1 - i);
                i = k + 1;
                continue;
            }
            // "2041 and 2042 are both ordinary years".
            let kinds = matches!(page.text(l, i), "leap" | "ordinary" | "common" | "normal")
                && page.text(l, i + 1) == "years";
            if kinds {
                let mut k = i;
                let mut years: Vec<i128> = Vec::new();
                while let Some(back) = k.checked_sub(1) {
                    match (kind(back)?, page.text(l, back)) {
                        (Kind::Num(y), w) if w.len() == 4 => years.push(y.whole()?),
                        (_, "are" | "were" | "both" | "and") => {}
                        _ => break,
                    }
                    k = back;
                }
                let want = page.text(l, i) == "leap";
                if years.is_empty()
                    || years
                        .iter()
                        .any(|y| !(1583..=9999).contains(y) || leap(*y) != want)
                {
                    return None;
                }
                leaps.append(&mut years);
                page.mark(l, k, i + 2 - k);
                let whole = if want { "366" } else { "365" };
                if page.text(l, i + 2) == "of" && page.text(l, i + 3).starts_with(whole) {
                    page.mark(l, i + 2, 2);
                }
                i += 2;
                continue;
            }
            if page.text(l, i) == "leap" && page.text(l, i + 1) == "year" {
                // "2044 is a leap year", "2034 isn't a leap year".
                let mut k = i;
                let mut denied = false;
                let year = loop {
                    k = k.checked_sub(1)?;
                    match (kind(k)?, page.text(l, k)) {
                        (Kind::Num(y), _) => break y.whole()?,
                        (_, "not" | "isn't") => denied = !denied,
                        (_, "is" | "a" | "being" | "was" | "the" | "be" | "will" | "which") => {}
                        _ => return None,
                    }
                };
                // "Neither 2029 nor 2030 is a leap year".
                if page.text(l, k.wrapping_sub(1)) == "nor"
                    && page.text(l, k.wrapping_sub(3)) == "neither"
                {
                    let Kind::Num(other) = kind(k - 2)? else {
                        return None;
                    };
                    let other = other
                        .whole()
                        .filter(|y| (1583..=9999).contains(y) && !leap(*y))?;
                    denied.then_some(()).map_or(Some(()), |()| None)?;
                    denied = true;
                    leaps.push(other);
                    k -= 3;
                }
                ((1583..=9999).contains(&year) && leap(year) != denied).then_some(())?;
                leaps.push(year);
                page.mark(l, k, i + 2 - k);
            }
            i += 1;
        }
    }
    let (nth, day, month) = rule?;
    // "If 1 January 2033 is a Saturday, on what date ...": the condition is
    // a fact of the calendar, checked above.
    for l in 0..page.lines.len() {
        let asks = page.lines.get(l)?.asks;
        if asks && matches!(page.text(l, 0), "if" | "since" | "as") && page.marked(l, 1) {
            page.mark(l, 0, 1);
        }
    }
    // "Closed on one day of each year": how often, not how long.
    page.phrase(&["one day", "of", "each", "year"]);
    page.phrase(&["one day", "each", "year"]);
    page.phrase(&["one day", "a", "year"]);
    // "The jazz weekend": the occasion, in a sentence that states nothing.
    for l in 0..page.lines.len() {
        let n = page.lines.get(l)?.toks.len();
        if (0..n).all(|i| !page.marked(l, i) && page.tok(l, i).is_some_and(|t| t.word())) {
            for i in 1..n {
                if page.text(l, i) == "weekend" && !matches!(page.text(l, i - 1), "the" | "a") {
                    page.mark(l, i, 1);
                }
            }
        }
    }
    // The year asked about is the one that is not part of a stated fact.
    let mut target: Vec<i128> = Vec::new();
    for l in 0..page.lines.len() {
        for i in 0..page.lines.get(l)?.toks.len() {
            let free = !page.marked(l, i) && page.text(l, i).len() == 4;
            if let (true, Some(Kind::Num(y))) = (free, page.tok(l, i).map(|t| &t.kind)) {
                if let Some(y) = y.whole().filter(|y| (1583..=9999).contains(y)) {
                    target.push(y);
                    page.mark(l, i, 1);
                }
            }
        }
    }
    if target.is_empty() {
        target = leaps
            .iter()
            .copied()
            .filter(|y| !anchors.contains(y))
            .collect();
    }
    let year = *target.first()?;
    if target.iter().any(|y| *y != year) || anchors.len() > 2 {
        return None;
    }
    let leave = Leave {
        words: WORDS,
        strangers: true,
        kin: &[],
        echo: true,
        strict: false,
        early: &[],
    };
    page.settled(&leave).then_some(())?;
    let first = day_number(year, month, 1)?;
    let offset = (day - weekday_of(first)).rem_euclid(7);
    let days = month_days(year, month)?;
    let date = if nth == 0 {
        let mut d = 1 + offset;
        while d + 7 <= days {
            d += 7;
        }
        d
    } else {
        1 + offset + 7 * (nth - 1)
    };
    ((1..=5).contains(&nth) || nth == 0).then_some(())?;
    (date <= days).then_some(())?;
    iso(first + date - 1)
}
