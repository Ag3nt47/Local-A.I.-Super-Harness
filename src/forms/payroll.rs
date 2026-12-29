//! Weekly gross pay from clocked shifts, unpaid breaks and overtime rules.

use super::{
    cents_number, column, fields, label, list_items, request, scaled, set, weekday_index, Doc,
};

#[derive(Default)]
struct Rules<'a> {
    intro: bool,
    clocked: bool,
    /// A shift longer than this many minutes loses the break minutes.
    rest: Option<(i64, i64)>,
    /// The "or less has no deduction" hours, which must agree with the rule.
    no_rest: Option<i128>,
    /// Ordinary days as a weekday range, Monday being 0.
    week: Option<(usize, usize)>,
    /// Paid minutes at the plain rate, then the multiplier in hundredths.
    overtime: Option<(i64, i128)>,
    /// Days on which every paid hour earns a multiple, in hundredths.
    special: Vec<(usize, i128)>,
    /// A rule said not to apply on a special day, in hundredths.
    waived: Vec<i128>,
    rates: Vec<(&'a str, i128)>,
    reply: bool,
}

/// A pay multiple in hundredths.
fn multiple(text: &str) -> Option<i128> {
    let text = text.to_ascii_lowercase();
    let value = match text.as_str() {
        "twice" | "double" => 200,
        "triple" | "three times" => 300,
        "time and a half" | "one and a half times" => 150,
        other => scaled(other.strip_suffix(" times").unwrap_or(other), 2)?,
    };
    (100..=1000).contains(&value).then_some(value)
}

fn read_rules<'a>(doc: &Doc<'a>) -> Option<Rules<'a>> {
    let mut r = Rules::default();
    for s in doc.sentences() {
        if let Some(c) = re!(r"(?i)^(?:calculate|work out|compute|find) this week's gross pay for (?:the|each of the|our) ([a-z ]+)$").captures(s) {
            if std::mem::replace(&mut r.intro, true) || !label(c.get(1)?.as_str()) {
                return None;
            }
        } else if re!(r"(?i)^for each shift,? hours worked (?:is|are|equals) clock-out minus clock-in$").is_match(s) {
            r.clocked = true;
        } else if let Some(c) = re!(r"(?i)^if a shift (?:is|lasts|runs) (?:longer|more) than (\d{1,2}(?:\.\d{1,2})?) hours,? (?:take off|deduct|subtract|remove) an unpaid (\d{1,3})-minute break$").captures(s) {
            let limit = scaled(c.get(1)?.as_str(), 2)?.checked_mul(60)?;
            if limit % 100 != 0 {
                return None;
            }
            set(&mut r.rest, (i64::try_from(limit / 100).ok()?, c.get(2)?.as_str().parse().ok()?))?;
        } else if let Some(c) = re!(r"(?i)^a shift of (?:exactly )?(\d{1,2}(?:\.\d{1,2})?) hours or (?:less|shorter|under) has no (?:deduction|break)$").captures(s) {
            set(&mut r.no_rest, scaled(c.get(1)?.as_str(), 2)?.checked_mul(60)?)?;
        } else if let Some(c) = re!(r"(?i)^on ([a-z]+) (?:to|through) ([a-z]+),? the first (\d{1,2}) paid hours of a shift earn the (?:normal|usual|standard|base) (?:hourly )?rate and any paid hours (?:beyond|over|past|after) (\d{1,2}) in that shift earn (.+?) (?:the|that) (?:normal |usual |standard |base )?rate$").captures(s) {
            let (from, to) = (weekday_index(c.get(1)?.as_str())?, weekday_index(c.get(2)?.as_str())?);
            let hours: i64 = c.get(3)?.as_str().parse().ok()?;
            if from > to || c.get(3)?.as_str() != c.get(4)?.as_str() {
                return None;
            }
            set(&mut r.week, (from, to))?;
            set(&mut r.overtime, (hours * 60, multiple(c.get(5)?.as_str())?))?;
        } else if let Some(c) = re!(r"(?i)^on ([a-z]+) (?:to|through) ([a-z]+),? every paid hour earns the (?:normal|usual|standard|base) (?:hourly )?rate$").captures(s) {
            let (from, to) = (weekday_index(c.get(1)?.as_str())?, weekday_index(c.get(2)?.as_str())?);
            if from > to {
                return None;
            }
            set(&mut r.week, (from, to))?;
        } else if let Some(c) = re!(r"(?i)^on ([a-z]+),? every paid hour earns (.+?) the (?:normal|usual|standard|base) (?:hourly )?rate(?:,? and the (\d(?:\.\d{1,2})?)(?: times|x)? rule does not apply)?$").captures(s) {
            let day = weekday_index(c.get(1)?.as_str())?;
            if r.special.iter().any(|(d, _)| *d == day) {
                return None;
            }
            r.special.push((day, multiple(c.get(2)?.as_str())?));
            if let Some(rule) = c.get(3) {
                r.waived.push(scaled(rule.as_str(), 2)?);
            }
        } else if let Some(c) = re!(r"(?i)^hourly rates(?: are)?:? (.+)$").captures(s) {
            if !r.rates.is_empty() {
                return None;
            }
            for item in list_items(c.get(1)?.as_str()) {
                let p = re!(r"^([A-Z][A-Za-z'-]*) \$(\d{1,4}(?:\.\d\d)?)$").captures(item)?;
                let name = p.get(1)?.as_str();
                if r.rates.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
                    return None;
                }
                r.rates.push((name, scaled(p.get(2)?.as_str(), 2)?));
            }
        } else if request(s).is_some_and(|body| re!(r"(?i)^a json object mapping each (?:worker|employee|person|name) to their gross pay for the week in dollars,? as numbers$").is_match(body)) {
            if std::mem::replace(&mut r.reply, true) {
                return None;
            }
        } else {
            return None;
        }
    }
    Some(r)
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
    let r = read_rules(doc)?;
    let (from, to) = r.week?;
    if !r.intro || !r.clocked || !r.reply || r.rates.is_empty() {
        return None;
    }
    if r.special.iter().any(|(day, _)| (from..=to).contains(day)) {
        return None;
    }
    // A waived rule must be the overtime rule actually stated.
    if r.waived
        .iter()
        .any(|w| r.overtime.is_none_or(|(_, m)| m != *w))
    {
        return None;
    }
    if let (Some(same), Some((limit, _))) = (r.no_rest, r.rest) {
        if same != i128::from(limit) * 100 {
            return None;
        }
    }
    if r.no_rest.is_some() && r.rest.is_none() {
        return None;
    }
    let (first, rest) = doc.rows.split_first()?;
    let header = fields(first, ',');
    let any = |names: &[&str]| names.iter().find_map(|n| column(&header, n));
    let who_at = any(&["worker", "employee", "name", "person"])?;
    let day_at = any(&["day"])?;
    let in_at = any(&["in", "clock-in", "start"])?;
    let out_at = any(&["out", "clock-out", "end"])?;
    if header.len() != 4 {
        return None;
    }
    // Pay accrues in cent-minutes times hundredths: 6000 units to the cent.
    let mut totals: Vec<(&str, i128)> = Vec::new();
    for row in rest {
        let cells = fields(row, ',');
        if cells.len() != 4 {
            return None;
        }
        let who = *cells.get(who_at)?;
        let rate = r
            .rates
            .iter()
            .find(|(n, _)| *n == who)
            .map(|(_, rate)| *rate)?;
        let day = weekday_index(cells.get(day_at)?)?;
        let mut minutes = clock(cells.get(out_at)?)? - clock(cells.get(in_at)?)?;
        if minutes <= 0 {
            return None;
        }
        if let Some((limit, pause)) = r.rest {
            if minutes > limit {
                minutes -= pause;
            }
        }
        if minutes <= 0 {
            return None;
        }
        let weighted = if let Some((_, times)) = r.special.iter().find(|(d, _)| *d == day) {
            i128::from(minutes) * times
        } else if (from..=to).contains(&day) {
            match r.overtime {
                Some((plain, times)) if minutes > plain => {
                    i128::from(plain) * 100 + i128::from(minutes - plain) * times
                }
                _ => i128::from(minutes) * 100,
            }
        } else {
            return None;
        };
        let earned = weighted.checked_mul(rate)?;
        match totals.iter_mut().find(|(n, _)| *n == who) {
            Some((_, sum)) => *sum = sum.checked_add(earned)?,
            None => totals.push((who, earned)),
        }
    }
    // A listed worker with no shifts might be wanted as zero or left out.
    if totals.len() != r.rates.len() {
        return None;
    }
    let mut out = serde_json::Map::new();
    for (who, sum) in totals {
        // Fractions of a cent have no stated rounding.
        if sum % 6000 != 0 {
            return None;
        }
        out.insert(who.to_string(), cents_number(sum / 6000)?);
    }
    serde_json::to_string(&out).ok()
}
