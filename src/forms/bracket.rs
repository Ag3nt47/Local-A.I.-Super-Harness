//! A seeded knockout traced round by round from a table of scores.

use super::{column, count, fields, request, set, Doc};

#[derive(Default)]
struct Rules {
    size: Option<usize>,
    /// First-round pairings by seed, in the order given.
    opening: Option<(bool, Vec<(usize, usize)>)>,
    /// Semi-finals stated as pairs of first-round pairings.
    semis: Vec<[(usize, usize); 2]>,
    last: bool,
    higher_wins: Option<bool>,
    smaller_seed: Option<bool>,
    table: bool,
    wants_both: Option<bool>,
    /// Reply pieces in order (true for the champion) and what joins them.
    reply: Option<(Vec<bool>, String)>,
}

fn pair(text: &str) -> Option<(usize, usize)> {
    let c = re!(r"(?i)^(?:seed )?(\d{1,2}) (?:v|vs|versus|against|plays) (?:seed )?(\d{1,2})$")
        .captures(text)?;
    Some((
        c.get(1)?.as_str().parse().ok()?,
        c.get(2)?.as_str().parse().ok()?,
    ))
}

fn read_rules(doc: &Doc) -> Option<Rules> {
    let mut r = Rules::default();
    for s in doc.sentences() {
        if let Some(c) = re!(r"(?i)^([a-z0-9]+) (?:[a-z]+ )?(?:players|teams|entrants|competitors) are seeded 1 to (\d{1,2}) for a knockout(?: tournament| cup| event)?$").captures(s) {
            let size = count(c.get(1)?.as_str())?;
            if size != c.get(2)?.as_str().parse::<i64>().ok()? || (size != 4 && size != 8) {
                return None;
            }
            set(&mut r.size, usize::try_from(size).ok()?)?;
        } else if let Some(c) = re!(r"(?i)^(quarter|semi)-finals: (.+)$").captures(s) {
            let quarters = c.get(1)?.as_str().eq_ignore_ascii_case("quarter");
            let pairs = c.get(2)?.as_str().split(", ").map(pair);
            set(&mut r.opening, (quarters, pairs.collect::<Option<_>>()?))?;
        } else if let Some(c) = re!(r"(?i)^semi-final (?:[a-z0-9]+ )?is the winner of (.+?) (?:against|v|versus|playing) the winner of (.+)$").captures(s) {
            r.semis.push([pair(c.get(1)?.as_str())?, pair(c.get(2)?.as_str())?]);
        } else if re!(r"(?i)^the two semi-final winners (?:meet|play|face each other) in the final$").is_match(s) {
            if std::mem::replace(&mut r.last, true) {
                return None;
            }
        } else if let Some(c) = re!(r"(?i)^in every match each (?:player|team|side) posts the score listed for that round and the (higher|lower) score wins$").captures(s) {
            set(&mut r.higher_wins, c.get(1)?.as_str().eq_ignore_ascii_case("higher"))?;
        } else if let Some(c) = re!(r"(?i)^if the two scores are equal, the (?:player|team|side) with the (smaller|lower|larger|higher|bigger) seed number (?:goes through|wins|advances|progresses)$").captures(s) {
            let word = c.get(1)?.as_str().to_ascii_lowercase();
            set(&mut r.smaller_seed, word == "smaller" || word == "lower")?;
        } else if re!(r"(?i)^the table (?:shows|gives|lists) what each (?:player|team|side) scores in each round they reach$").is_match(s) {
            r.table = true;
        } else if let Some(c) = re!(r"(?i)^who wins the (?:tournament|knockout|cup|event)( and who loses the final)?$").captures(s) {
            set(&mut r.wants_both, c.get(1).is_some())?;
        } else if let Some(c) = request(s).and_then(|body| re!(r"(?i)^(champion|runner-up)( ?[/,;-] ?| and )(champion|runner-up)$").captures(body)) {
            let first = c.get(1)?.as_str().eq_ignore_ascii_case("champion");
            if first == c.get(3)?.as_str().eq_ignore_ascii_case("champion") {
                return None;
            }
            set(&mut r.reply, (vec![first, !first], c.get(2)?.as_str().to_string()))?;
        } else if request(s).is_some_and(|body| re!(r"(?i)^the (?:champion's name|name of the champion|winner's name|champion|name)$").is_match(body)) {
            set(&mut r.reply, (vec![true], String::new()))?;
        } else {
            return None;
        }
    }
    Some(r)
}

struct Entrant<'a> {
    seed: usize,
    name: &'a str,
    /// Scores for each round in playing order.
    scores: Vec<i64>,
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let r = read_rules(doc)?;
    let size = r.size?;
    let (quarters, opening) = r.opening?;
    let (reply, joiner) = r.reply?;
    let higher_wins = r.higher_wins?;
    if !r.last || !r.table || r.wants_both? != (reply.len() == 2) || quarters != (size == 8) {
        return None;
    }
    // Every seed plays exactly once in the first round.
    let mut seen = vec![false; size + 1];
    for (a, b) in &opening {
        for seed in [*a, *b] {
            let slot = seen.get_mut(seed).filter(|s| seed >= 1 && !**s)?;
            *slot = true;
        }
    }
    if opening.len() * 2 != size {
        return None;
    }
    // Order the first round so that neighbours meet in the next one.
    let order: Vec<(usize, usize)> = if quarters {
        let mut order = Vec::new();
        for semi in &r.semis {
            for wanted in semi {
                let found = opening
                    .iter()
                    .find(|p| **p == *wanted || (p.1, p.0) == *wanted)?;
                if order.contains(found) {
                    return None;
                }
                order.push(*found);
            }
        }
        if r.semis.len() != 2 {
            return None;
        }
        order
    } else if r.semis.is_empty() {
        opening
    } else {
        return None;
    };
    let (first, rest) = doc.rows.split_first()?;
    let header = fields(first, '|');
    let seed_at = column(&header, "seed")?;
    let name_at = ["player", "team", "name"]
        .iter()
        .find_map(|h| column(&header, h))?;
    let rounds: &[&[&str]] = if quarters {
        &[
            &["quarter", "quarter-final", "qf"],
            &["semi", "semi-final", "sf"],
            &["final"],
        ]
    } else {
        &[&["semi", "semi-final", "sf"], &["final"]]
    };
    let round_at: Vec<usize> = rounds
        .iter()
        .map(|names| names.iter().find_map(|h| column(&header, h)))
        .collect::<Option<_>>()?;
    if header.len() != rounds.len() + 2 || rest.len() != size {
        return None;
    }
    let mut entrants: Vec<Entrant> = Vec::new();
    for row in rest {
        let cells = fields(row, '|');
        if cells.len() != header.len() {
            return None;
        }
        let seed: usize = cells.get(seed_at)?.parse().ok()?;
        let name = *cells.get(name_at)?;
        let digits =
            |c: &str| !c.is_empty() && c.len() <= 6 && c.bytes().all(|b| b.is_ascii_digit());
        let scores: Vec<i64> = round_at
            .iter()
            .map(|at| {
                cells
                    .get(*at)
                    .filter(|c| digits(c))
                    .and_then(|c| c.parse().ok())
            })
            .collect::<Option<_>>()?;
        if !(1..=size).contains(&seed)
            || name.is_empty()
            || entrants.iter().any(|e| e.seed == seed || e.name == name)
        {
            return None;
        }
        entrants.push(Entrant { seed, name, scores });
    }
    let by_seed = |seed: usize| entrants.iter().find(|e| e.seed == seed);
    let mut field: Vec<&Entrant> = Vec::new();
    for (a, b) in order {
        field.push(by_seed(a)?);
        field.push(by_seed(b)?);
    }
    let mut loser = None;
    for round in 0..rounds.len() {
        let mut next = Vec::new();
        for pairing in field.chunks(2) {
            let [a, b] = pairing else { return None };
            let (x, y) = (*a.scores.get(round)?, *b.scores.get(round)?);
            let a_wins = if x == y {
                (a.seed < b.seed) == r.smaller_seed?
            } else {
                (x > y) == higher_wins
            };
            let (won, lost) = if a_wins { (a, b) } else { (b, a) };
            next.push(*won);
            loser = Some(*lost);
        }
        field = next;
    }
    let [champion] = field.as_slice() else {
        return None;
    };
    let parts: Vec<&str> = reply
        .iter()
        .map(|c| {
            if *c {
                Some(champion.name)
            } else {
                loser.map(|l| l.name)
            }
        })
        .collect::<Option<_>>()?;
    Some(parts.join(&joiner))
}
