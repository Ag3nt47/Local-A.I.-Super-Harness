//! A flat table regrouped into one JSON object of sorted arrays.

use super::{table, Doc};
use crate::harness::ordered::Object;
use serde_json::Value;

pub(super) fn fits(doc: &Doc) -> bool {
    doc.rows.len() >= 2
        && doc
            .prose
            .iter()
            .flatten()
            .any(|line| line.contains('"') && line.contains("JSON") || line.contains('"'))
        && doc.prose.iter().flatten().any(|line| line.contains("JSON"))
}

pub(super) struct Rules<'a> {
    pub(super) group: usize,
    /// Output keys in order: name, column and whether it is a number.
    pub(super) keys: Vec<(&'a str, usize, bool)>,
    /// Sort column and whether it descends.
    pub(super) sort: Option<(usize, bool)>,
    /// Filter column, value, and whether rows with that value are kept.
    pub(super) filter: Option<(usize, &'a str, bool)>,
    pub(super) drop_empty: bool,
}

/// A plain whole number, so that it means the same as text and as a number.
fn whole(text: &str) -> Option<i64> {
    let plain = text.len() <= 15 && !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    (plain && (text == "0" || !text.starts_with('0'))).then(|| text.parse().ok())?
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum SortKey {
    Number(i64),
    Text(String),
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let (header, body) = table(&doc.rows)?;
    let r = super::nested_roles::read_rules(doc, &header, &body)?;
    // A column sorts as numbers when it is declared a number or holds only
    // whole numbers, and as text otherwise.
    let numeric = |at: usize| {
        r.keys.iter().find(|(_, k, _)| *k == at).map_or_else(
            || {
                body.iter()
                    .all(|row| row.get(at).is_some_and(|c| whole(c).is_some()))
            },
            |(_, _, number)| *number,
        )
    };
    // Each group keeps (sort key, object) in the order its rows appear.
    let mut groups: Vec<(&str, Vec<(SortKey, Object)>)> = Vec::new();
    let mut emptied = false;
    let mut seen: Vec<&str> = Vec::new();
    for cells in &body {
        let name = *cells.get(r.group)?;
        if !seen.contains(&name) {
            // Names differing only in case may or may not be one group.
            if seen.iter().any(|g| g.eq_ignore_ascii_case(name)) {
                return None;
            }
            seen.push(name);
        }
        if let Some((at, value, keep)) = r.filter {
            let cell = *cells.get(at)?;
            if cell != value && cell.eq_ignore_ascii_case(value) {
                return None;
            }
            if (cell == value) != keep {
                continue;
            }
        }
        let mut object = Object::new();
        for (key, at, number) in &r.keys {
            let cell = *cells.get(*at)?;
            let value = if *number {
                Value::from(whole(cell)?)
            } else {
                Value::from(cell)
            };
            object.insert((*key).to_string(), value);
        }
        let sort_key = match r.sort {
            Some((at, _)) if numeric(at) => SortKey::Number(whole(cells.get(at)?)?),
            Some((at, _)) => SortKey::Text(cells.get(at)?.to_ascii_lowercase()),
            None => SortKey::Number(0),
        };
        let slot = match groups.iter().position(|(g, _)| *g == name) {
            Some(i) => i,
            None => {
                groups.push((name, Vec::new()));
                groups.len() - 1
            }
        };
        groups.get_mut(slot)?.1.push((sort_key, object));
    }
    emptied |= groups.len() != seen.len();
    // Whether an empty group is listed must have been stated.
    if emptied && !r.drop_empty {
        return None;
    }
    let mut out = Object::of();
    for (name, mut members) in groups {
        if let Some((_, down)) = r.sort {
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
            format!(
                "[{}]",
                members
                    .iter()
                    .map(|(_, v)| v.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            ),
        );
    }
    if out.is_empty() {
        return None;
    }
    Some(out.to_string())
}
