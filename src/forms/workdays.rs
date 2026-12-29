//! Working days in inclusive date ranges, less stated holidays.

use super::{column, count, fields, list_items, request, set, weekday_index, Date, Doc};

/// A range longer than this is not a job on a small schedule.
const MAX_SPAN: i64 = 3700;

#[derive(Default)]
struct Rules<'a> {
    nouns: Vec<&'a str>,
    inclusive: bool,
    asked: bool,
    /// First and last working weekday, Monday being 0.
    week: Option<(usize, usize)>,
    holidays: Vec<Date>,
    reply: bool,
}

fn read_rules<'a>(doc: &Doc<'a>) -> Option<Rules<'a>> {
    let mut r = Rules::default();
    for s in doc.sentences() {
        if let Some(c) = re!(r"(?i)^each ([a-z]+) (?:below |listed )?(?:runs|lasts|goes) from its start date (?:through|to|until|up to) its end date,? (?:both included|both inclusive|inclusive|both dates included|including both)$").captures(s) {
            if std::mem::replace(&mut r.inclusive, true) {
                return None;
            }
            r.nouns.push(c.get(1)?.as_str());
        } else if let Some(c) = re!(r"(?i)^(?:count|work out|find) the (?:number of )?working days in each ([a-z]+)$").captures(s) {
            if std::mem::replace(&mut r.asked, true) {
                return None;
            }
            r.nouns.push(c.get(1)?.as_str());
        } else if let Some(c) = re!(r"(?i)^a working day is any (?:day from )?([a-z]+) (?:to|through) ([a-z]+)(?: that is not (.+))?$").captures(s) {
            let (from, to) = (weekday_index(c.get(1)?.as_str())?, weekday_index(c.get(2)?.as_str())?);
            if from > to {
                return None;
            }
            set(&mut r.week, (from, to))?;
            if let Some(rest) = c.get(3) {
                let h = re!(r"(?i)^(?:one of the ([a-z0-9]+) (?:[a-z]+ )?holidays|(an?|the) (?:[a-z]+ )?holiday)(?:,| on| which is|:) (.+)$").captures(rest.as_str())?;
                for item in list_items(h.get(3)?.as_str()) {
                    let day = Date::iso(item)?;
                    if r.holidays.contains(&day) {
                        return None;
                    }
                    r.holidays.push(day);
                }
                let stated = match h.get(1) {
                    Some(n) => count(n.as_str())?,
                    None => 1,
                };
                if i64::try_from(r.holidays.len()).ok() != Some(stated) {
                    return None;
                }
            }
        } else if let Some(c) = re!(r"(?i)^(?:for reference|note that|as a check),? (\d{4}-\d{2}-\d{2}) (?:is|falls on) a ([a-z]+)$").captures(s) {
            // A stated weekday that the calendar contradicts voids the question.
            if Date::iso(c.get(1)?.as_str())?.weekday() != weekday_index(c.get(2)?.as_str())? {
                return None;
            }
        } else {
            let c = re!(r"(?i)^a json object mapping each ([a-z]+)(?: code| name| id)? to its (?:number|count) of working days$").captures(request(s)?)?;
            if std::mem::replace(&mut r.reply, true) {
                return None;
            }
            r.nouns.push(c.get(1)?.as_str());
        }
    }
    Some(r)
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let r = read_rules(doc)?;
    let (from, to) = r.week?;
    let one_noun = r
        .nouns
        .iter()
        .all(|n| r.nouns.first().is_some_and(|f| f.eq_ignore_ascii_case(n)));
    if !r.inclusive || !r.asked || !r.reply || !one_noun {
        return None;
    }
    let (first, rest) = doc.rows.split_first()?;
    let header = fields(first, ',');
    if header.len() != 3 {
        return None;
    }
    let find = |a: &str, b: &str| column(&header, a).or_else(|| column(&header, b));
    let (start_at, end_at) = (find("start", "start date")?, find("end", "end date")?);
    let code_at = (0..3).find(|i| *i != start_at && *i != end_at)?;
    let holidays: Vec<i64> = r.holidays.iter().map(|d| d.number()).collect();
    let mut out = serde_json::Map::new();
    for row in rest {
        let cells = fields(row, ',');
        if cells.len() != 3 {
            return None;
        }
        let code = *cells.get(code_at)?;
        let start = Date::iso(cells.get(start_at)?)?;
        let end = Date::iso(cells.get(end_at)?)?.number();
        let begin = start.number();
        if code.is_empty() || out.contains_key(code) || end < begin || end - begin > MAX_SPAN {
            return None;
        }
        let mut weekday = start.weekday();
        let mut days = 0_i64;
        for day in begin..=end {
            if (from..=to).contains(&weekday) && !holidays.contains(&day) {
                days += 1;
            }
            weekday = (weekday + 1) % 7;
        }
        out.insert(code.to_string(), serde_json::Value::from(days));
    }
    serde_json::to_string(&out).ok()
}
