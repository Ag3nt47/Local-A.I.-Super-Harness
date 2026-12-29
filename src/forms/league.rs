//! A league table from match results, with bonus points and tie-breaks.

use super::{count, Doc};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Key {
    Points,
    Wins,
    Difference,
    Scored,
    Conceded,
    Name,
}

/// What a team must do in one match to earn extra points.
#[derive(Clone, Copy)]
pub(super) enum Feat {
    /// Score at least this many goals.
    Scored(i64),
    /// Lose by a margin in this range.
    LostBy(i64, i64),
    /// Win by at least this margin.
    WonBy(i64),
}

pub(super) struct Rules {
    /// Points for a win, a draw and a loss.
    pub(super) award: [i64; 3],
    /// The same for the visiting side, when it is rewarded differently.
    pub(super) away: Option<[i64; 3]>,
    pub(super) bonuses: Vec<(Feat, i64)>,
    pub(super) order: Vec<Key>,
    pub(super) teams: Option<usize>,
}

/// One result line: home side, its goals, the visitors' goals, visitors.
pub(super) fn result(row: &str) -> Option<(&str, i64, i64, &str)> {
    let lined =
        re!(r"^([A-Za-z][A-Za-z0-9 .'&-]*?) (\d{1,3}) ?- ?(\d{1,3}) ([A-Za-z][A-Za-z0-9 .'&-]*)$");
    let listed = re!(
        r"^([A-Za-z][A-Za-z0-9 .'&-]*?) (?:v|vs|v\.|vs\.|versus) ([A-Za-z][A-Za-z0-9 .'&-]*?):? (\d{1,3}) ?- ?(\d{1,3})$"
    );
    // A score-like name would make the split of the line a guess.
    if re!(r" \d+ ?- ?\d+(?: |$)").find_iter(row).count() != 1 {
        return None;
    }
    let (home, hg, ag, away) = if let Some(c) = lined.captures(row) {
        (c.get(1)?, c.get(2)?, c.get(3)?, c.get(4)?)
    } else {
        let c = listed.captures(row)?;
        (c.get(1)?, c.get(3)?, c.get(4)?, c.get(2)?)
    };
    Some((
        home.as_str().trim(),
        hg.as_str().parse().ok()?,
        ag.as_str().parse().ok()?,
        away.as_str().trim(),
    ))
}

pub(super) fn fits(doc: &Doc) -> bool {
    doc.rows
        .first()
        .is_some_and(|row| row.contains('-') && result(row).is_some())
}

pub(super) fn amount(word: &str) -> Option<i64> {
    match word.to_ascii_lowercase().as_str() {
        "a" | "an" => Some(1),
        "none" | "nothing" | "nil" | "no" => Some(0),
        other => count(other),
    }
}

#[derive(Default)]
struct Team<'a> {
    name: &'a str,
    points: i64,
    wins: i64,
    scored: i64,
    conceded: i64,
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let r = super::league_roles::read_rules(doc)?;
    let mut teams: Vec<Team> = Vec::new();
    for row in &doc.rows {
        let (home, hg, ag, away) = result(row)?;
        if home.eq_ignore_ascii_case(away) {
            return None;
        }
        let sides = [
            (home, hg, ag, r.award),
            (away, ag, hg, r.away.unwrap_or(r.award)),
        ];
        for (name, scored, conceded, [win, draw, loss]) in sides {
            let slot = match teams.iter().position(|t| t.name == name) {
                Some(i) => i,
                None => {
                    // The same name in another letter case is ambiguous.
                    if teams.iter().any(|t| t.name.eq_ignore_ascii_case(name)) {
                        return None;
                    }
                    teams.push(Team {
                        name,
                        ..Team::default()
                    });
                    teams.len() - 1
                }
            };
            let team = teams.get_mut(slot)?;
            team.points += match scored.cmp(&conceded) {
                std::cmp::Ordering::Greater => win,
                std::cmp::Ordering::Equal => draw,
                std::cmp::Ordering::Less => loss,
            };
            team.wins += i64::from(scored > conceded);
            for (feat, extra) in &r.bonuses {
                let done = match *feat {
                    Feat::Scored(least) => scored >= least,
                    Feat::LostBy(least, most) => (least..=most).contains(&(conceded - scored)),
                    Feat::WonBy(least) => scored - conceded >= least,
                };
                if done {
                    team.points += extra;
                }
            }
            team.scored += scored;
            team.conceded += conceded;
        }
    }
    if r.teams.is_some_and(|n| n != teams.len()) {
        return None;
    }
    let rank = |a: &Team, b: &Team| {
        let mut result = std::cmp::Ordering::Equal;
        for key in &r.order {
            result = result.then_with(|| match key {
                Key::Points => b.points.cmp(&a.points),
                Key::Wins => b.wins.cmp(&a.wins),
                Key::Difference => (b.scored - b.conceded).cmp(&(a.scored - a.conceded)),
                Key::Scored => b.scored.cmp(&a.scored),
                Key::Conceded => a.conceded.cmp(&b.conceded),
                Key::Name => a
                    .name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase()),
            });
        }
        result
    };
    teams.sort_by(rank);
    // Teams the stated order cannot separate leave the table undefined.
    if teams
        .windows(2)
        .any(|pair| matches!(pair, [a, b] if rank(a, b).is_eq()))
    {
        return None;
    }
    let table: Vec<Value> = teams
        .iter()
        .map(|t| Value::Array(vec![Value::from(t.name), Value::from(t.points)]))
        .collect();
    serde_json::to_string(&table).ok()
}
