//! Weekly gross pay from clocked shifts, unpaid breaks and overtime rules.

use super::{cents_number, table, weekday_index, Doc};

/// How the paid minutes of one shift are priced on a kind of day.
#[derive(Clone, Copy)]
pub(super) enum Plan {
    /// Every paid hour at this multiple of the rate, in hundredths.
    Flat(i128),
    /// Plain rate up to these paid minutes, then this multiple.
    Overtime(i64, i128),
}

/// A shift past this many minutes loses the break minutes; the flag says
/// whether a shift of exactly that length loses them too.
pub(super) struct Rest {
    pub(super) limit: i64,
    pub(super) at_limit: bool,
    pub(super) pause: i64,
}

pub(super) struct Rules<'a> {
    pub(super) rest: Option<Rest>,
    pub(super) plans: Vec<([bool; 7], Plan)>,
    pub(super) rates: Vec<(&'a str, i128)>,
}

/// Names of the column in which a shift opens.
#[rustfmt::skip]
pub(super) const IN_NAMES: &[&str] = &[
    "in", "start", "starts", "started", "begin", "begins", "began", "clock-in", "clock in",
    "from", "on", "arrive", "arrival", "arrived", "start time", "opens", "time in",
];
/// Names of the column in which a shift closes.
#[rustfmt::skip]
pub(super) const OUT_NAMES: &[&str] = &[
    "out", "finish", "finished", "end", "ends", "ended", "clock-out", "clock out", "to", "off",
    "leave", "left", "stop", "until", "end time", "closes", "time out",
];

pub(super) fn fits(doc: &Doc) -> bool {
    doc.rows.get(1).is_some_and(|row| {
        row.matches(':').count() == 2 && re!(r"\d{2}:\d{2}\s*[,;|\t]\s*\d{2}:\d{2}").is_match(row)
    })
}

/// Minutes since midnight for HH:MM.
fn clock(text: &str) -> Option<i64> {
    let c = re!(r"^(\d{2}):(\d{2})$").captures(text)?;
    let (h, m): (i64, i64) = (
        c.get(1)?.as_str().parse().ok()?,
        c.get(2)?.as_str().parse().ok()?,
    );
    (h < 24 && m < 60).then_some(h * 60 + m)
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let (header, body) = table(&doc.rows)?;
    if header.len() != 4 {
        return None;
    }
    let every = |at: usize, test: &dyn Fn(&str) -> bool| {
        body.iter().all(|row| row.get(at).is_some_and(|c| test(c)))
    };
    let clocks: Vec<usize> = (0..4)
        .filter(|at| every(*at, &|c| clock(c).is_some()))
        .collect();
    let days: Vec<usize> = (0..4)
        .filter(|at| every(*at, &|c| weekday_index(c).is_some()))
        .collect();
    let ([a, b], [day_at]) = (clocks.as_slice(), days.as_slice()) else {
        return None;
    };
    let who_at = (0..4).find(|at| at != a && at != b && at != day_at)?;
    // Which clock column opens a shift: by its name, else by the times.
    let role = |at: usize| {
        let name = header.get(at).map(|h| h.to_ascii_lowercase())?;
        if IN_NAMES.contains(&name.as_str()) {
            Some(true)
        } else if OUT_NAMES.contains(&name.as_str()) {
            Some(false)
        } else {
            None
        }
    };
    let a_opens = match (role(*a), role(*b)) {
        (Some(x), Some(y)) if x == y => return None,
        (Some(x), _) => x,
        (None, Some(y)) => !y,
        (None, None) => {
            let earlier = |x: usize, y: usize| {
                body.iter().all(|row| {
                    row.get(x).and_then(|c| clock(c)) < row.get(y).and_then(|c| clock(c))
                })
            };
            if earlier(*a, *b) {
                true
            } else if earlier(*b, *a) {
                false
            } else {
                return None;
            }
        }
    };
    let (in_at, out_at) = if a_opens { (*a, *b) } else { (*b, *a) };
    let mut workers: Vec<&str> = Vec::new();
    let mut seen: Vec<(&str, &str)> = Vec::new();
    for cells in &body {
        let (who, day) = (*cells.get(who_at)?, *cells.get(*day_at)?);
        // Two shifts on one day would raise the question which hours of
        // the day count as the first ones.
        if seen.contains(&(who, day)) || !re!(r"^[A-Z][A-Za-z' .-]*$").is_match(who) {
            return None;
        }
        seen.push((who, day));
        if !workers.contains(&who) {
            workers.push(who);
        }
    }
    let r = super::payroll_roles::read_rules(doc, &header, &workers)?;
    // Pay accrues in cent-minutes times hundredths: 6000 units to the cent.
    let mut totals: Vec<(&str, i128)> = Vec::new();
    for cells in &body {
        let who = *cells.get(who_at)?;
        let rate = r
            .rates
            .iter()
            .find(|(n, _)| *n == who)
            .map(|(_, rate)| *rate)?;
        let day = weekday_index(cells.get(*day_at)?)?;
        let mut minutes = clock(cells.get(out_at)?)? - clock(cells.get(in_at)?)?;
        if minutes <= 0 {
            return None;
        }
        if let Some(rest) = &r.rest {
            if minutes > rest.limit || (rest.at_limit && minutes == rest.limit) {
                minutes -= rest.pause;
            }
        }
        if minutes <= 0 {
            return None;
        }
        let (_, plan) = r
            .plans
            .iter()
            .find(|(week, _)| week.get(day).copied().unwrap_or(false))?;
        let weighted = match *plan {
            Plan::Overtime(plain, times) if minutes > plain => {
                i128::from(plain) * 100 + i128::from(minutes - plain) * times
            }
            Plan::Overtime(..) => i128::from(minutes) * 100,
            Plan::Flat(times) => i128::from(minutes) * times,
        };
        let earned = weighted.checked_mul(rate)?;
        match totals.iter_mut().find(|(n, _)| *n == who) {
            Some((_, sum)) => *sum = sum.checked_add(earned)?,
            None => totals.push((who, earned)),
        }
    }
    let mut out = crate::harness::ordered::Object::new();
    for (who, sum) in totals {
        // Fractions of a cent have no stated rounding.
        if sum % 6000 != 0 {
            return None;
        }
        out.insert(who.to_string(), cents_number(sum / 6000)?);
    }
    Some(out.to_string())
}
