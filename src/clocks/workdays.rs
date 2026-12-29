//! Counting working days: the date of the n-th day an office is open after
//! a stated day, given its week and the dates on which it is closed.

use super::calendar::{civil, iso, weekday_of};
use super::common::Form;
use super::dates::{dated, pick};
use super::read::{grounded, scan, Found, Item, Kind, Line, Problem, Val};

/// Roles: `p` open, `c` closed, `k` counted, `x` left out, `A` after, `!` not.
const ROLES: &[(&str, char)] = &[
    ("works", 'p'),
    ("work", 'p'),
    ("is open", 'p'),
    ("are open", 'p'),
    ("open", 'p'),
    ("opens", 'p'),
    ("operates", 'p'),
    ("is staffed", 'p'),
    ("staffed", 'p'),
    ("trades", 'p'),
    ("working week", 'p'),
    ("working days are", 'p'),
    ("closed", 'c'),
    ("shut", 'c'),
    ("closes", 'c'),
    ("shuts", 'c'),
    ("does not open", 'c'),
    ("not open", 'c'),
    ("except", 'e'),
    ("except on", 'e'),
    ("except for", 'e'),
    ("excluding", 'e'),
    ("apart from", 'e'),
    ("other than", 'e'),
    ("but not", 'e'),
    ("holidays", 'c'),
    ("holiday", 'c'),
    ("not", '!'),
    ("never", '!'),
    ("counted", 'k'),
    ("count", 'k'),
    ("counts", 'k'),
    ("counting", 'k'),
    ("included", 'k'),
    ("include", 'k'),
    ("includes", 'k'),
    ("excluded", 'x'),
    ("left out", 'x'),
    ("ignored", 'x'),
    ("after", 'A'),
    ("following", 'A'),
    ("later", 'A'),
    ("handed in", ' '),
    ("hand-in", ' '),
    ("dropped off", ' '),
    ("one of", ' '),
];

/// "Monday to Friday" (`W`), or "the 12th working day" (`n`).
fn span(line: &Line, at: usize) -> Found {
    let kind = |i: usize| line.toks.get(i).map(|t| &t.kind);
    if let (Some(Kind::Day(from)), Some(Kind::Day(to))) = (kind(at), kind(at + 2)) {
        if matches!(
            line.text(at + 1),
            "to" | "through" | "until" | "till" | "thru"
        ) {
            return Some(('W', 3, Val::List(vec![*from, *to])));
        }
    }
    let n = match kind(at)? {
        Kind::Num(q) => q.whole()?,
        Kind::Ord(n) => *n,
        _ => return None,
    };
    let working = matches!(line.text(at + 1), "working" | "business");
    let days = matches!(line.text(at + 2), "day" | "days");
    (working && days).then_some(('n', 3, Val::N(n)))
}

/// The date of the n-th working day after a stated day, with listed closures.
pub(super) fn workdays(problem: &Problem) -> Option<String> {
    let lines = &problem.lines;
    let counted = |l: &Line| l.has_any(&["working", "business"]);
    if problem.form != Form::Date || !lines.iter().any(counted) {
        return None;
    }
    let mut week: Option<[bool; 7]> = None;
    let mut closed: Vec<(i128, Option<i128>)> = Vec::new();
    let (mut start, mut nth, mut asked) = (None, None, false);
    let mut restated = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let found = scan(line, ROLES, |at| span(line, at).or_else(|| dated(line, at)));
        found.safe(line, &[]).then_some(())?;
        let shape = found.shape.as_str();
        if line.asks {
            let wh =
                line.has_any(&["what", "which", "when"]) && line.has_any(&["date", "when", "day"]);
            let fits = shape.is_empty() && wh && !asked && grounded(lines, line, &found, &[]);
            asked = true;
            fits.then_some(())?;
            continue;
        }
        if shape.is_empty() {
            (index == 0).then_some(())?;
            continue;
        }
        let clauses = [
            re!(r"^p?W"),
            re!(r"^pw+"),
            re!(r"^ec*[MF]+c*|^c+[MF]+c*|^[MF]+c+"),
            re!(r"^Fw?"),
            re!(r"^nA"),
            re!(r"^!k#?"),
            re!(r"^x"),
        ];
        let mut at = 0;
        let mut before = None;
        while at < shape.len() {
            let rest = shape.get(at..)?;
            let (form, len) = clauses
                .iter()
                .enumerate()
                .find_map(|(f, r)| Some((f, r.find(rest)?.end())))?;
            let part = found.items.get(at..at + len)?;
            match form {
                0 | 1 => {
                    // Single days must be a plain list: "Mondays, Wednesdays and Fridays".
                    let days: Vec<&Item> = part.iter().filter(|m| m.kind == 'w').collect();
                    let listed = days.windows(2).all(|pair| match pair {
                        [a, b] => {
                            let comma = line.toks.get(a.at).is_some_and(|t| t.stop);
                            b.at == a.at + 2 && line.text(a.at + 1) == "and"
                                || b.at == a.at + 1 && comma
                        }
                        _ => false,
                    });
                    let loose = |at: usize| {
                        matches!(
                            line.text(at),
                            "to" | "through" | "until" | "till" | "thru" | "from"
                        )
                    };
                    let torn = days.first().is_some_and(|d| d.at > 0 && loose(d.at - 1))
                        || days.last().is_some_and(|d| loose(d.at + 1));
                    if !listed || torn {
                        return None;
                    }
                    let mut open = [false; 7];
                    if let Some(Val::List(ends)) = pick(part, 'W').map(|m| &m.val) {
                        let [from, to] = ends.as_slice() else {
                            return None;
                        };
                        let mut day = *from;
                        for _ in 0..7 {
                            *open.get_mut(usize::try_from(day).ok()?)? = true;
                            if day == *to {
                                break;
                            }
                            day = (day + 1) % 7;
                        }
                    }
                    for item in part.iter().filter(|m| m.kind == 'w') {
                        *open.get_mut(item.index()?)? = true;
                    }
                    if week.is_some() {
                        return None;
                    }
                    week = Some(open);
                }
                2 => {
                    // "Except on ..." needs the opening days it is an exception to.
                    if part.first().is_some_and(|m| m.kind == 'e') && !matches!(before, Some(0 | 1))
                    {
                        return None;
                    }
                    for item in part.iter().filter(|m| "MF".contains(m.kind)) {
                        let day = item.n()?;
                        closed.push(match item.kind {
                            'F' => {
                                let (y, m, d) = civil(day)?;
                                (m * 100 + d, Some(y))
                            }
                            _ => (day, None),
                        });
                    }
                }
                3 => {
                    let day = pick(part, 'F')?.n()?;
                    // "(a Friday)" after the date must be true of it.
                    let agrees = pick(part, 'w').is_none_or(|w| w.n() == Some(weekday_of(day)));
                    if start.is_some() || !agrees {
                        return None;
                    }
                    start = Some(day);
                }
                4 => {
                    if nth.is_some() {
                        return None;
                    }
                    nth = pick(part, 'n')?.n();
                }
                5 => restated.extend(pick(part, '#').map(|m| m.n())),
                _ => {}
            }
            before = Some(form);
            at += len;
        }
    }
    let (week, start, nth) = (week?, start?, nth?);
    // "... as one of the ten" must repeat the count.
    if !asked
        || restated.iter().any(|k| *k != Some(nth))
        || !(1..=2000).contains(&nth)
        || closed.len() > 40
    {
        return None;
    }
    let mut day = start;
    let mut left = nth;
    for _ in 0..20_000 {
        day += 1;
        let (year, month, on) = civil(day)?;
        let shut = closed
            .iter()
            .any(|(md, y)| *md == month * 100 + on && y.is_none_or(|y| y == year));
        if !shut && week.get(usize::try_from(weekday_of(day)).ok()?) == Some(&true) {
            left -= 1;
            if left == 0 {
                return iso(day);
            }
        }
    }
    None
}
