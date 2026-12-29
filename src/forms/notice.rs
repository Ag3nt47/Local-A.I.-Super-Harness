//! A one-line notice template filled in for the longest-overdue record.

use super::{column, fields, list_items, scaled, set, split_sentences, Date, Doc, MONTHS};

/// How a date is written out, read off the worked example.
#[derive(Clone, Copy)]
struct Style {
    month_first: bool,
    /// Whether a one-digit day gets a leading zero, when the example shows it.
    padded: Option<bool>,
}

#[derive(Default)]
struct Rules<'a> {
    person: Option<&'a str>,
    today: Option<Date>,
    defined: Option<Date>,
    fill: bool,
    style: Option<Style>,
    /// Cents per day for each named tier, or one rate for all when unnamed.
    rates: Vec<(Option<&'a str>, i128)>,
    tier: Option<&'a str>,
    cap: Option<i128>,
}

fn read_rules<'a>(sentences: &[&'a str]) -> Option<Rules<'a>> {
    let mut r = Rules::default();
    for s in sentences {
        if let Some(c) = re!(r"(?i)^(?:draft|write|prepare|compose) the overdue notice for (?:whichever|the) ([a-z]+) below (?:who |that )?(?:has been|is) overdue the longest as of (\d{4}-\d{2}-\d{2})$").captures(s) {
            set(&mut r.person, c.get(1)?.as_str())?;
            set(&mut r.today, Date::iso(c.get(2)?.as_str())?)?;
        } else if let Some(c) = re!(r"(?i)^days overdue (?:is|are|equals|means) (\d{4}-\d{2}-\d{2}) minus the due date$").captures(s) {
            set(&mut r.defined, Date::iso(c.get(1)?.as_str())?)?;
        } else if re!(r"(?i)^(?:fill in|complete|fill out) (?:this|the) template(?: below)? and (?:reply|answer|respond) with (?:the completed text only|only the completed text|just the completed text)$").is_match(s) {
            if std::mem::replace(&mut r.fill, true) {
                return None;
            }
        } else if let Some(c) = re!(r"(?i)^write the due date as (day, full month name, year|full month name, day, year),? (?:for example|e\.g\.|such as|like) (.+)$").captures(s) {
            let month_first = c.get(1)?.as_str().to_ascii_lowercase().starts_with("full");
            let example = c.get(2)?.as_str();
            let e = if month_first {
                re!(r"^([A-Z][a-z]+) (\d{1,2}), \d{4}$").captures(example)?
            } else {
                re!(r"^(\d{1,2}) ([A-Z][a-z]+) \d{4}$").captures(example)?
            };
            let (month, day) = if month_first { (e.get(1)?, e.get(2)?) } else { (e.get(2)?, e.get(1)?) };
            if !MONTHS.contains(&month.as_str()) {
                return None;
            }
            let padded = match day.as_str().as_bytes() {
                [_] => Some(false),
                [b'0', _] => Some(true),
                _ => None,
            };
            set(&mut r.style, Style { month_first, padded })?;
        } else {
            let c = re!(r"(?i)^the fine is (.+?)(?:,? capped at \$(\d+(?:\.\d\d)?))?,? and (?:is )?always shown with two decimals$").captures(s)?;
            if !r.rates.is_empty() {
                return None;
            }
            for part in list_items(c.get(1)?.as_str()) {
                let p = re!(r"(?i)^\$(\d+(?:\.\d\d)?) (?:per|for each|a|for every) (?:overdue day|day overdue)(?: on the ([A-Za-z][A-Za-z ]*?) ([a-z]+))?$").captures(part)?;
                let tier = p.get(2).map(|m| m.as_str());
                if let Some(noun) = p.get(3) {
                    if r.tier.is_some_and(|t| !t.eq_ignore_ascii_case(noun.as_str())) {
                        return None;
                    }
                    r.tier = Some(noun.as_str());
                }
                if r.rates.iter().any(|(t, _)| *t == tier || t.is_none() || tier.is_none()) {
                    return None;
                }
                r.rates.push((tier, scaled(p.get(1)?.as_str(), 2)?));
            }
            if let Some(cap) = c.get(2) {
                r.cap = Some(scaled(cap.as_str(), 2)?);
            }
        }
    }
    Some(r)
}

fn write_date(date: Date, style: Style) -> Option<String> {
    let month = MONTHS.get(usize::try_from(date.month - 1).ok()?)?;
    let day = match (date.day < 10, style.padded) {
        (true, Some(true)) => format!("0{}", date.day),
        (true, None) => return None,
        _ => date.day.to_string(),
    };
    Some(if style.month_first {
        format!("{month} {day}, {}", date.year)
    } else {
        format!("{day} {month} {}", date.year)
    })
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    // The template is the one rule paragraph with fields in braces.
    let mut template = None;
    let mut sentences = Vec::new();
    for block in &doc.prose {
        if block.iter().any(|line| line.contains('{')) {
            let [line] = block.as_slice() else {
                return None;
            };
            set(&mut template, *line)?;
        } else {
            for line in block {
                split_sentences(line, &mut sentences);
            }
        }
    }
    let template = template?;
    let r = read_rules(&sentences)?;
    let (person, today) = (r.person?, r.today?);
    if !r.fill || r.defined.is_some_and(|d| d != today) || r.rates.is_empty() {
        return None;
    }
    let (first, rest) = doc.rows.split_first()?;
    let header = fields(first, '|');
    let person_at = column(&header, person)?;
    let due_at = column(&header, "due").or_else(|| column(&header, "due date"))?;
    let tier_at = match r.tier {
        Some(noun) => Some(column(&header, noun)?),
        None => None,
    };
    // Longest overdue is the earliest due date; a shared lead has no answer.
    let mut best: Option<(i64, Date, Vec<&str>, i128)> = None;
    let mut tied = false;
    for row in rest {
        let cells = fields(row, '|');
        if cells.len() != header.len() || cells.iter().any(|c| c.is_empty()) {
            return None;
        }
        let due = Date::iso(cells.get(due_at)?)?;
        let days = today.number() - due.number();
        let rate = match tier_at {
            Some(at) => {
                let tier = *cells.get(at)?;
                r.rates
                    .iter()
                    .find(|(t, _)| *t == Some(tier))
                    .map(|(_, rate)| *rate)?
            }
            None => r.rates.first()?.1,
        };
        match &best {
            Some((most, ..)) if days < *most => {}
            Some((most, ..)) if days == *most => tied = true,
            _ => {
                tied = false;
                best = Some((days, due, cells, rate));
            }
        }
    }
    let (days, due, cells, rate) = best?;
    if tied || days <= 0 {
        return None;
    }
    let mut fine = rate.checked_mul(i128::from(days))?;
    if let Some(cap) = r.cap {
        fine = fine.min(cap);
    }
    let name: Vec<&str> = cells.get(person_at)?.split_whitespace().collect();
    let mut out = String::new();
    let mut rest = template;
    let mut filled = 0;
    while let Some((before, after)) = rest.split_once('{') {
        let (key, after) = after.split_once('}')?;
        if before.contains('}') || key.contains('{') {
            return None;
        }
        out.push_str(before);
        let key = key.trim().to_ascii_lowercase();
        match key.as_str() {
            "first name" | "last name" => {
                // One word could be either part of a name.
                if name.len() < 2 {
                    return None;
                }
                let part = if key.starts_with("first") {
                    name.first()
                } else {
                    name.last()
                };
                out.push_str(part?);
            }
            "name" | "full name" => out.push_str(&name.join(" ")),
            "days" | "days overdue" => out.push_str(&days.to_string()),
            "fine" => out.push_str(&format!("{}.{:02}", fine / 100, fine % 100)),
            "due date" => out.push_str(&write_date(due, r.style?)?),
            other => {
                let at = column(&header, other)?;
                if at == due_at {
                    return None;
                }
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
