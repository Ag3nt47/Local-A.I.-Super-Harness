//! Working days in inclusive date ranges, less stated holidays.

use super::{table, Date, Doc};

/// A range longer than this is not a job on a small schedule.
const MAX_SPAN: i64 = 3700;

#[rustfmt::skip]
const START_NAMES: &[&str] = &[
    "start", "starts", "first", "from", "begin", "begins", "beginning", "open", "opens", "out",
    "pickup", "arrival", "arrive", "checkin", "in",
];
#[rustfmt::skip]
const END_NAMES: &[&str] = &[
    "end", "ends", "last", "to", "finish", "until", "through", "close", "closes", "back",
    "return", "departure", "depart", "checkout", "due",
];

pub(super) fn fits(doc: &Doc) -> bool {
    doc.rows.get(1).is_some_and(|row| {
        row.len() >= 21 && re!(r"\d{4}-\d{2}-\d{2}\s*[,;|\t]\s*\d{4}-\d{2}-\d{2}").is_match(row)
    })
}

pub(super) struct Rules {
    /// Whether each weekday, Monday first, is worked.
    pub(super) week: [bool; 7],
    pub(super) holidays: Vec<Date>,
}

fn head_name(cell: &str) -> String {
    let lower = cell.to_ascii_lowercase();
    lower
        .strip_suffix(" date")
        .or(lower.strip_suffix("_date"))
        .unwrap_or(&lower)
        .to_string()
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let mut rows = doc.rows.clone();
    // Records from the first line on: the columns have no names.
    let first = rows.first()?;
    if re!(r"\d{4}-\d{2}-\d{2}").is_match(first) {
        let unnamed = [("|", "a|b|c"), (";", "a;b;c"), (",", "a,b,c")];
        let (_, header) = unnamed.into_iter().find(|(d, _)| first.contains(d))?;
        rows.insert(0, header);
    }
    let (header, body) = table(&rows)?;
    if header.len() != 3 {
        return None;
    }
    let is_date = |at: usize| {
        body.iter()
            .all(|row| row.get(at).is_some_and(|c| Date::iso(c).is_some()))
    };
    let dates: Vec<usize> = (0..3).filter(|at| is_date(*at)).collect();
    let [a, b] = dates.as_slice() else {
        return None;
    };
    let code_at = (0..3).find(|at| at != a && at != b)?;
    let mut years: Vec<i64> = Vec::new();
    for row in &body {
        for at in [*a, *b] {
            let year = Date::iso(row.get(at)?)?.year;
            if !years.contains(&year) {
                years.push(year);
            }
        }
    }
    let codes: Vec<&str> = body
        .iter()
        .filter_map(|row| row.get(code_at).copied())
        .collect();
    let r = super::workdays_roles::read_rules(doc, &codes, &years, &header, code_at)?;
    // Which date column starts a range: by its name, or failing that by
    // the dates themselves.
    let (name_a, name_b) = (head_name(header.get(*a)?), head_name(header.get(*b)?));
    let role = |name: &str| {
        if START_NAMES.contains(&name) {
            Some(true)
        } else if END_NAMES.contains(&name) {
            Some(false)
        } else {
            None
        }
    };
    let a_starts = match (role(&name_a), role(&name_b)) {
        (Some(x), Some(y)) if x == y => return None,
        (Some(x), _) => x,
        (None, Some(y)) => !y,
        (None, None) => {
            let pairs: Vec<(Date, Date)> = body
                .iter()
                .filter_map(|row| Some((Date::iso(row.get(*a)?)?, Date::iso(row.get(*b)?)?)))
                .collect();
            if pairs.iter().all(|(x, y)| x <= y) {
                true
            } else if pairs.iter().all(|(x, y)| y <= x) {
                false
            } else {
                return None;
            }
        }
    };
    let (start_at, end_at) = if a_starts { (*a, *b) } else { (*b, *a) };
    let holidays: Vec<i64> = r.holidays.iter().map(|d| d.number()).collect();
    let mut out = crate::harness::ordered::Object::new();
    for cells in &body {
        let code = *cells.get(code_at)?;
        let start = Date::iso(cells.get(start_at)?)?;
        let end = Date::iso(cells.get(end_at)?)?.number();
        let begin = start.number();
        if out.get(code).is_some() || end < begin || end - begin > MAX_SPAN {
            return None;
        }
        let mut weekday = start.weekday();
        let mut days = 0_i64;
        for day in begin..=end {
            if r.week.get(weekday).copied()? && !holidays.contains(&day) {
                days += 1;
            }
            weekday = (weekday + 1) % 7;
        }
        out.insert(code.to_string(), serde_json::Value::from(days));
    }
    Some(out.to_string())
}
