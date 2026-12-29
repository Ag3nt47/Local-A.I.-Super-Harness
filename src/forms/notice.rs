//! A one-line notice template filled in for the longest-overdue record.

use super::{plain, table, Date, Doc, MONTHS};

/// How a date is written out, read off the worked example.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Style {
    pub(super) month_first: bool,
    pub(super) comma: bool,
    /// Whether a one-digit day gets a leading zero, when the example shows it.
    pub(super) padded: Option<bool>,
    /// Whether the month is cut to its first three letters.
    pub(super) short: bool,
    /// For a date all in digits: the mark between its parts, and whether
    /// a one-digit month gets a leading zero.
    pub(super) digits: Option<(char, Option<bool>)>,
}

pub(super) struct Rules<'a> {
    pub(super) today: Date,
    pub(super) style: Option<Style>,
    /// Cents per day for each named tier, or one rate for all when unnamed.
    pub(super) rates: Vec<(Option<&'a str>, i128)>,
    pub(super) tier_at: Option<usize>,
    pub(super) cap: Option<i128>,
    pub(super) two_decimals: bool,
}

pub(super) fn fits(doc: &Doc) -> bool {
    doc.prose.iter().flatten().any(|line| line.contains('{'))
        && doc
            .rows
            .first()
            .is_some_and(|row| row.contains(['|', ';', ',', '\t']))
}

fn write_date(date: Date, style: Style) -> Option<String> {
    let padded = |value: i64, pad: Option<bool>| match (value < 10, pad) {
        (true, Some(true)) => Some(format!("0{value}")),
        (true, None) => None,
        _ => Some(value.to_string()),
    };
    let day = padded(date.day, style.padded)?;
    if let Some((gap, month_padded)) = style.digits {
        let month = padded(date.month, month_padded)?;
        return Some(if style.month_first {
            format!("{month}{gap}{day}{gap}{}", date.year)
        } else {
            format!("{day}{gap}{month}{gap}{}", date.year)
        });
    }
    let month = *MONTHS.get(usize::try_from(date.month - 1).ok()?)?;
    let month = if style.short { month.get(..3)? } else { month };
    let comma = if style.comma { "," } else { "" };
    Some(if style.month_first {
        format!("{month} {day}{comma} {}", date.year)
    } else {
        format!("{day} {month} {}", date.year)
    })
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let (header, body) = table(&doc.rows)?;
    let is_date = |at: usize| {
        body.iter()
            .all(|row| row.get(at).is_some_and(|c| Date::iso(c).is_some()))
    };
    let date_at = (0..header.len()).find(|at| is_date(*at))?;
    if (0..header.len()).filter(|at| is_date(*at)).count() != 1 {
        return None;
    }
    let (template, person_at, r) = super::notice_roles::read(doc, &header, &body, date_at)?;
    // Longest overdue is the earliest date; a shared lead has no answer.
    let mut best: Option<(i64, Date, &Vec<&str>)> = None;
    let mut tied = false;
    for cells in &body {
        let due = Date::iso(cells.get(date_at)?)?;
        let days = r.today.number() - due.number();
        // Every record's tier must have a rate, not only the one chosen.
        if let Some(at) = r.tier_at {
            let tier = *cells.get(at)?;
            r.rates.iter().find(|(t, _)| *t == Some(tier))?;
        }
        match &best {
            Some((most, ..)) if days < *most => {}
            Some((most, ..)) if days == *most => tied = true,
            _ => {
                tied = false;
                best = Some((days, due, cells));
            }
        }
    }
    let (days, due, cells) = best?;
    if tied || days <= 0 {
        return None;
    }
    let rate = match r.tier_at {
        Some(at) => {
            let tier = *cells.get(at)?;
            r.rates.iter().find(|(t, _)| *t == Some(tier))?.1
        }
        None => r.rates.first()?.1,
    };
    let mut fine = rate.checked_mul(i128::from(days))?;
    if let Some(cap) = r.cap {
        fine = fine.min(cap);
    }
    let name: Vec<&str> = cells.get(person_at)?.split_whitespace().collect();
    let dated = plain(header.get(date_at)?);
    let dated = dated.strip_suffix(" date").unwrap_or(&dated).to_string();
    let mut out = String::new();
    let mut rest = template;
    let mut filled = 0;
    while let Some((before, after)) = rest.split_once('{') {
        let (key, after) = after.split_once('}')?;
        if before.contains('}') || key.contains('{') {
            return None;
        }
        out.push_str(before);
        let key = plain(key);
        let priced = before.ends_with('$');
        let column = (0..header.len()).find(|at| header.get(*at).is_some_and(|h| plain(h) == key));
        match key.as_str() {
            _ if priced => {
                let money = [
                    "fine",
                    "surcharge",
                    "interest",
                    "levy",
                    "charge",
                    "fee",
                    "penalty",
                    "amount",
                    "total",
                    "late charge",
                    "late fee",
                    "cost",
                    "sum",
                ];
                if !money.contains(&key.as_str()) || !r.two_decimals {
                    return None;
                }
                out.push_str(&format!("{}.{:02}", fine / 100, fine % 100));
            }
            "first name" | "given name" | "forename" | "last name" | "surname" | "family name" => {
                // One word could be either part of a name.
                if name.len() < 2 {
                    return None;
                }
                let part = if matches!(key.as_str(), "first name" | "given name" | "forename") {
                    name.first()
                } else {
                    name.last()
                };
                out.push_str(part?);
            }
            "days" | "days overdue" | "days late" | "number of days" | "day count" => {
                out.push_str(&days.to_string());
            }
            _ if key == "date" || key.strip_suffix(" date").unwrap_or(&key) == dated => {
                out.push_str(&write_date(due, r.style?)?);
            }
            "name" | "full name" if column.is_none() => out.push_str(&name.join(" ")),
            _ => {
                let at = column.filter(|at| *at != date_at)?;
                out.push_str(cells.get(at)?);
            }
        }
        filled += 1;
        rest = after;
    }
    if rest.contains('}') || filled == 0 {
        return None;
    }
    out.push_str(rest);
    Some(out)
}
