//! A flat table regrouped into one JSON object of sorted arrays.

use super::{column, count, fields, label, list_items, request, set, Doc};
use serde_json::{Map, Value};

#[derive(Default)]
struct Rules<'a> {
    intro: bool,
    group: Option<&'a str>,
    /// Output keys in order, each with whether it is a number.
    keys: Option<Vec<(&'a str, bool)>>,
    /// Sort column, whether it sorts as text, and whether it descends.
    sort: Option<(&'a str, bool, bool)>,
    /// Filter column, value, and whether rows with that value are kept.
    filter: Option<(&'a str, &'a str, bool)>,
    drop_empty: bool,
    only_json: bool,
}

fn read_rules<'a>(doc: &Doc<'a>) -> Option<Rules<'a>> {
    let mut r = Rules::default();
    for s in doc.sentences() {
        if let Some(c) = re!(r"(?i)^(?:turn|convert|reformat|rewrite) this ([a-z ]+) (?:into|to|as) json(?: for ([a-z ]+))?$").captures(s) {
            let named = label(c.get(1)?.as_str()) && c.get(2).is_none_or(|m| label(m.as_str()));
            if std::mem::replace(&mut r.intro, true) || !named {
                return None;
            }
        } else if let Some(c) = re!(r"(?i)^(?:produce|build|make|output|return) (?:one|a single|a|an) (?:json )?object whose keys are (?:the )?([a-z]+) names$").captures(s) {
            set(&mut r.group, c.get(1)?.as_str())?;
        } else if let Some(c) = re!(r#"(?i)^each value is an array of objects with (?:exactly |just |only )?([a-z0-9]+) keys: (.+)$"#).captures(s) {
            let mut keys = Vec::new();
            for item in list_items(c.get(2)?.as_str()) {
                let k = re!(r#"(?i)^"([a-z_]+)" \(an? (string|number)\)$"#).captures(item)?;
                keys.push((k.get(1)?.as_str(), k.get(2)?.as_str().eq_ignore_ascii_case("number")));
            }
            if count(c.get(1)?.as_str()) != i64::try_from(keys.len()).ok() || keys.len() < 2 {
                return None;
            }
            set(&mut r.keys, keys)?;
        } else if let Some(c) = re!(r"(?i)^sort each array by ([a-z_]+),? (smallest first|lowest first|ascending|in ascending order|largest first|highest first|descending|in descending order|a to z|z to a)$").captures(s) {
            let how = c.get(2)?.as_str().to_ascii_lowercase();
            let text = how.contains(" to ");
            let down = ["largest", "highest", "descending", "in descending", "z to a"]
                .iter()
                .any(|word| how.starts_with(word));
            set(&mut r.sort, (c.get(1)?.as_str(), text, down))?;
        } else if let Some(c) = re!(r"(?i)^(leave out|omit|drop|exclude|keep only|include only) (?:everyone|anyone|every person|people|those|rows|entries) whose ([a-z_]+) is (anything other than |anything but |not |other than )?([a-z][a-z ]*?)(?:,? and (?:leave out|omit|drop|exclude) any ([a-z]+) that (?:ends up|is left) (?:with nobody|with no one|empty))?$").captures(s) {
            let keeping = c.get(1)?.as_str().to_ascii_lowercase().contains("only");
            let negated = c.get(3).is_some();
            if keeping && negated {
                return None;
            }
            set(&mut r.filter, (c.get(2)?.as_str(), c.get(4)?.as_str(), keeping || negated))?;
            if let Some(noun) = c.get(5) {
                empty_rule(&mut r, noun.as_str())?;
            }
        } else if let Some(c) = re!(r"(?i)^(?:leave out|omit|drop|exclude) any ([a-z]+) that (?:ends up|is left) (?:with nobody|with no one|empty)$").captures(s) {
            empty_rule(&mut r, c.get(1)?.as_str())?;
        } else if request(s).is_some_and(|body| re!(r"(?i)^the json(?: object)?$").is_match(body)) {
            r.only_json = true;
        } else {
            return None;
        }
    }
    Some(r)
}

/// The rule that a group with no rows left is not listed.
fn empty_rule<'a>(r: &mut Rules<'a>, noun: &'a str) -> Option<()> {
    if r.drop_empty {
        return None;
    }
    r.drop_empty = true;
    // The noun must be the grouping column, whichever sentence came first.
    match r.group {
        Some(group) if !group.eq_ignore_ascii_case(noun) => None,
        Some(_) => Some(()),
        None => set(&mut r.group, noun),
    }
}

/// A plain whole number, so that it means the same as text and as a number.
fn whole(text: &str) -> Option<i64> {
    let plain = text.len() <= 15 && !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    (plain && (text == "0" || !text.starts_with('0'))).then(|| text.parse().ok())?
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let r = read_rules(doc)?;
    let (group, keys) = (r.group?, r.keys?);
    if !r.intro || !r.only_json {
        return None;
    }
    let (first, rest) = doc.rows.split_first()?;
    let header = fields(first, '|');
    let group_at = column(&header, group)?;
    let key_at: Vec<usize> = keys
        .iter()
        .map(|(k, _)| column(&header, k))
        .collect::<Option<_>>()?;
    let filter = match r.filter {
        Some((name, value, keep)) => Some((column(&header, name)?, value, keep)),
        None => None,
    };
    let sort = match r.sort {
        Some((name, text, down)) => Some((column(&header, name)?, text, down)),
        None => None,
    };
    if let Some((name, text, _)) = r.sort {
        // A declared number cannot sort as text, nor a string as a number.
        let declared = keys.iter().find(|(k, _)| k.eq_ignore_ascii_case(name));
        if declared.is_some_and(|(_, number)| *number == text) {
            return None;
        }
    }
    if let Some((at, value, _)) = filter {
        // A value no row carries is more likely a phrase read as a value.
        let seen = rest
            .iter()
            .any(|row| fields(row, '|').get(at) == Some(&value));
        if !seen {
            return None;
        }
    }
    // Each group keeps (sort key, object) in the order its rows appear.
    let mut groups: Vec<(&str, Vec<(SortKey, Value)>)> = Vec::new();
    for row in rest {
        let cells = fields(row, '|');
        if cells.len() != header.len() || cells.iter().any(|c| c.is_empty()) {
            return None;
        }
        let name = *cells.get(group_at)?;
        let slot = match groups.iter().position(|(g, _)| *g == name) {
            Some(i) => i,
            None => {
                // Names differing only in case may or may not be one group.
                if groups.iter().any(|(g, _)| g.eq_ignore_ascii_case(name)) {
                    return None;
                }
                groups.push((name, Vec::new()));
                groups.len() - 1
            }
        };
        if let Some((at, value, keep)) = filter {
            let cell = *cells.get(at)?;
            if cell != value && cell.eq_ignore_ascii_case(value) {
                return None;
            }
            if (cell == value) != keep {
                continue;
            }
        }
        let mut object = Map::new();
        for ((key, number), at) in keys.iter().zip(&key_at) {
            let cell = *cells.get(*at)?;
            let value = if *number {
                Value::from(whole(cell)?)
            } else {
                Value::from(cell)
            };
            object.insert((*key).to_string(), value);
        }
        let sort_key = match sort {
            Some((at, true, _)) => SortKey::Text(cells.get(at)?.to_ascii_lowercase()),
            Some((at, false, _)) => SortKey::Number(whole(cells.get(at)?)?),
            None => SortKey::Number(0),
        };
        groups
            .get_mut(slot)?
            .1
            .push((sort_key, Value::Object(object)));
    }
    let mut out = Map::new();
    for (name, mut members) in groups {
        if members.is_empty() {
            // Whether an empty group is listed must have been stated.
            if !r.drop_empty {
                return None;
            }
            continue;
        }
        if let Some((_, _, down)) = sort {
            members.sort_by(|a, b| a.0.cmp(&b.0));
            if members
                .windows(2)
                .any(|pair| matches!(pair, [a, b] if a.0 == b.0))
            {
                return None;
            }
            if down {
                members.reverse();
            }
        }
        out.insert(
            name.to_string(),
            Value::Array(members.into_iter().map(|(_, v)| v).collect()),
        );
    }
    if out.is_empty() {
        return None;
    }
    serde_json::to_string(&out).ok()
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum SortKey {
    Number(i64),
    Text(String),
}
