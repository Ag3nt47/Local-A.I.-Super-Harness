//! A league table from match results, with bonus points and tie-breaks.

use super::{count, label, request, set, Doc};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq)]
enum Key {
    Points,
    Difference,
    Scored,
    Name,
}

#[derive(Default)]
struct Rules {
    intro: bool,
    /// Points for a win, a draw and a loss.
    award: Option<[i64; 3]>,
    /// Goals in one match that earn a bonus, and the bonus.
    bonus: Option<(i64, i64)>,
    order: Option<Vec<Key>>,
    layout: bool,
    reply: bool,
}

fn read_rules(doc: &Doc) -> Option<Rules> {
    let mut r = Rules::default();
    for s in doc.sentences() {
        if let Some(c) = re!(r"(?i)^(?:work out|build|produce|compute|draw up) the final (?:league )?table (?:of|for) (?:the|a|this) ([a-z -]+) from these results$").captures(s) {
            if std::mem::replace(&mut r.intro, true) || !label(c.get(1)?.as_str()) {
                return None;
            }
        } else if let Some(c) = re!(r"(?i)^a win (?:earns|is worth|gets|scores|gives) (\d{1,2}) points?, a draw (?:earns |is worth |gets )?(\d{1,2})(?: points?)?,? (?:and )?a (?:loss|defeat) (?:earns |is worth |gets )?(\d{1,2})(?: points?)?$").captures(s) {
            let n = |i: usize| c.get(i).and_then(|m| m.as_str().parse::<i64>().ok());
            set(&mut r.award, [n(1)?, n(2)?, n(3)?])?;
        } else if let Some(c) = re!(r"(?i)^(?:on top of that|in addition|also|additionally),? any team that scores (?:([a-z0-9]+) or more|at least ([a-z0-9]+)|more than ([a-z0-9]+)) goals in a (?:match|game) (?:gets|earns|receives) (\d{1,2}) bonus points?(?:,? (?:whatever|regardless of|win or lose|no matter) ?(?:the result)?)?$").captures(s) {
            let least = match (c.get(1), c.get(2), c.get(3)) {
                (Some(n), _, _) | (_, Some(n), _) => count(n.as_str())?,
                (_, _, Some(n)) => count(n.as_str())?.checked_add(1)?,
                _ => return None,
            };
            set(&mut r.bonus, (least, c.get(4)?.as_str().parse().ok()?))?;
        } else if let Some(c) = re!(r"(?i)^(?:order|rank|sort) the teams by (.+)$").captures(s) {
            let mut keys = Vec::new();
            for part in c.get(1)?.as_str().split(", then by ") {
                let key = if re!(r"(?i)^(?:total )?points$").is_match(part) {
                    Key::Points
                } else if re!(r"(?i)^goal difference(?: \(goals scored minus goals conceded\))?$").is_match(part) {
                    Key::Difference
                } else if re!(r"(?i)^goals scored$").is_match(part) {
                    Key::Scored
                } else if re!(r"(?i)^(?:team )?name,? (?:a to z|alphabetically|in alphabetical order)$").is_match(part) {
                    Key::Name
                } else {
                    return None;
                };
                if keys.contains(&key) {
                    return None;
                }
                keys.push(key);
            }
            if keys.first() != Some(&Key::Points) {
                return None;
            }
            set(&mut r.order, keys)?;
        } else if re!(r"(?i)^each (?:line|row|result) (?:reads|is|shows|gives) home team, home goals-away goals, away team$").is_match(s) {
            r.layout = true;
        } else {
            let c = re!(r"(?i)^a json array of \[team, points\] pairs,? from first place to last(?:,? (?:for example|e\.g\.|such as|like) (.+))?$").captures(request(s)?)?;
            if let Some(example) = c.get(1) {
                // The example must show the same shape as the reply.
                let shown: Vec<(String, i64)> = serde_json::from_str(example.as_str()).ok()?;
                if shown.is_empty() {
                    return None;
                }
            }
            if std::mem::replace(&mut r.reply, true) {
                return None;
            }
        }
    }
    Some(r)
}

#[derive(Default)]
struct Team<'a> {
    name: &'a str,
    points: i64,
    scored: i64,
    conceded: i64,
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let r = read_rules(doc)?;
    let ([win, draw, loss], order) = (r.award?, r.order?);
    if !r.intro || !r.layout || !r.reply {
        return None;
    }
    let mut teams: Vec<Team> = Vec::new();
    for row in &doc.rows {
        let c =
            re!(r"^([A-Za-z][A-Za-z0-9 .'&-]*?) (\d{1,3})-(\d{1,3}) ([A-Za-z][A-Za-z0-9 .'&-]*)$")
                .captures(row)?;
        // A score-like name would make the split of the line a guess.
        if re!(r" \d+-\d+ ").find_iter(row).count() != 1 {
            return None;
        }
        let (home, away) = (c.get(1)?.as_str().trim(), c.get(4)?.as_str().trim());
        let (hg, ag): (i64, i64) = (
            c.get(2)?.as_str().parse().ok()?,
            c.get(3)?.as_str().parse().ok()?,
        );
        if home.eq_ignore_ascii_case(away) {
            return None;
        }
        for (name, scored, conceded) in [(home, hg, ag), (away, ag, hg)] {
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
            if let Some((least, extra)) = r.bonus {
                if scored >= least {
                    team.points += extra;
                }
            }
            team.scored += scored;
            team.conceded += conceded;
        }
    }
    let rank = |a: &Team, b: &Team| {
        let mut result = std::cmp::Ordering::Equal;
        for key in &order {
            result = result.then_with(|| match key {
                Key::Points => b.points.cmp(&a.points),
                Key::Difference => (b.scored - b.conceded).cmp(&(a.scored - a.conceded)),
                Key::Scored => b.scored.cmp(&a.scored),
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
