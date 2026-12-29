//! A seeded knockout traced round by round from a table of scores.

use super::{scaled, table, Doc};

/// Who takes one side of a later-round match.
#[derive(Clone, Copy)]
pub(super) enum Slot {
    Seed(usize),
    /// The winner of the opening match between two seeds.
    Winner(usize, usize),
}

pub(super) struct Rules<'a> {
    pub(super) size: usize,
    pub(super) byes: Vec<usize>,
    /// Matches between two named seeds, in the order given.
    pub(super) pairs: Vec<(usize, usize)>,
    /// Matches that take at least one winner of an earlier match.
    pub(super) later: Vec<[Slot; 2]>,
    pub(super) higher_wins: bool,
    /// On equal scores, whether the smaller seed number goes through.
    pub(super) smaller_seed: Option<bool>,
    pub(super) wants_both: bool,
    /// Reply pieces in order (true for the champion) and what joins them.
    pub(super) reply: Vec<bool>,
    pub(super) joiner: &'a str,
}

pub(super) fn fits(doc: &Doc) -> bool {
    doc.rows.first().is_some_and(|row| {
        let row = row.to_ascii_lowercase();
        row.contains(['|', ';', ',', '\t']) && (row.contains("seed") || row.contains("rank"))
    })
}

struct Entrant<'a> {
    seed: usize,
    name: &'a str,
    /// Thousandths scored in each round, or nothing for a round sat out.
    scores: Vec<Option<i128>>,
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let (header, body) = table(&doc.rows)?;
    let seed_at = (0..header.len()).find(|at| {
        header.get(*at).is_some_and(|h| {
            matches!(
                h.to_ascii_lowercase().as_str(),
                "seed" | "seeding" | "seed number" | "rank" | "ranking" | "rank number"
            )
        })
    })?;
    // The name column is the one that never holds a score or a bye.
    let scoreish = |cell: &str| {
        scaled(cell, 3).is_some()
            || matches!(
                cell.to_ascii_lowercase().as_str(),
                "bye" | "-" | "n/a" | "none"
            )
    };
    let names: Vec<usize> = (0..header.len())
        .filter(|at| {
            *at != seed_at
                && body
                    .iter()
                    .all(|row| row.get(*at).is_some_and(|c| !scoreish(c)))
        })
        .collect();
    let [name_at] = names.as_slice() else {
        return None;
    };
    let round_at: Vec<usize> = (0..header.len())
        .filter(|at| at != name_at && *at != seed_at)
        .collect();
    let rounds = round_at.len();
    if !(2..=3).contains(&rounds) {
        return None;
    }
    let r = super::bracket_roles::read_rules(doc, body.len())?;
    if r.wants_both != (r.reply.len() == 2) || body.len() != r.size || r.size > 16 {
        return None;
    }
    let mut entrants: Vec<Entrant> = Vec::new();
    for cells in &body {
        let seed: usize = cells.get(seed_at)?.parse().ok()?;
        let name = *cells.get(*name_at)?;
        let scores: Vec<Option<i128>> = round_at
            .iter()
            .map(|at| cells.get(*at).and_then(|c| scaled(c, 3)))
            .collect();
        if !(1..=r.size).contains(&seed)
            || entrants.iter().any(|e| e.seed == seed || e.name == name)
        {
            return None;
        }
        entrants.push(Entrant { seed, name, scores });
    }
    let by_seed = |seed: usize| entrants.iter().find(|e| e.seed == seed);
    let play = |a: &'_ Entrant, b: &'_ Entrant, round: usize| -> Option<bool> {
        let (x, y) = ((*a.scores.get(round)?)?, (*b.scores.get(round)?)?);
        Some(if x == y {
            (a.seed < b.seed) == r.smaller_seed?
        } else {
            (x > y) == r.higher_wins
        })
    };
    // The opening round: every seed without a bye plays exactly once.
    let sits_out = |e: &Entrant| rounds == 3 && e.scores.first().is_some_and(Option::is_none);
    let mut waiting: Vec<usize> = entrants
        .iter()
        .filter(|e| sits_out(e))
        .map(|e| e.seed)
        .collect();
    let mut stated = r.byes.clone();
    waiting.sort_unstable();
    stated.sort_unstable();
    if !stated.is_empty() && stated != waiting {
        return None;
    }
    let mut used = vec![false; r.size + 1];
    let mut claim = |seed: usize| -> Option<()> {
        let slot = used.get_mut(seed).filter(|s| seed >= 1 && !**s)?;
        *slot = true;
        Some(())
    };
    let mut opening: Vec<((usize, usize), &Entrant)> = Vec::new();
    let mut semis: Vec<[Slot; 2]> = r.later.clone();
    for (a, b) in &r.pairs {
        claim(*a)?;
        claim(*b)?;
        let (x, y) = (by_seed(*a)?, by_seed(*b)?);
        match (rounds, sits_out(x), sits_out(y)) {
            (3, false, false) => {
                let winner = if play(x, y, 0)? { x } else { y };
                opening.push(((*a, *b), winner));
            }
            (3, true, true) | (2, ..) => semis.push([Slot::Seed(*a), Slot::Seed(*b)]),
            _ => return None,
        }
    }
    // The semi-finals: each opening winner and each late starter once.
    let [first, second] = semis.as_slice() else {
        return None;
    };
    let mut taken = vec![false; opening.len()];
    let mut finalists = Vec::new();
    let mut loser = None;
    for semi in [first, second] {
        let mut sides = Vec::new();
        for slot in semi {
            sides.push(match slot {
                Slot::Seed(seed) => {
                    if !r.pairs.iter().any(|(a, b)| a == seed || b == seed) {
                        claim(*seed)?;
                    }
                    let entrant = by_seed(*seed)?;
                    if rounds == 3 && !sits_out(entrant) {
                        return None;
                    }
                    entrant
                }
                Slot::Winner(a, b) => {
                    let at = opening
                        .iter()
                        .position(|(pair, _)| *pair == (*a, *b) || *pair == (*b, *a))?;
                    let slot = taken.get_mut(at).filter(|t| !**t)?;
                    *slot = true;
                    opening.get(at)?.1
                }
            });
        }
        let [a, b] = sides.as_slice() else {
            return None;
        };
        finalists.push(if play(a, b, rounds - 2)? { *a } else { *b });
    }
    if taken.iter().any(|t| !t) || used.iter().skip(1).any(|u| !u) {
        return None;
    }
    let [a, b] = finalists.as_slice() else {
        return None;
    };
    let champion = if play(a, b, rounds - 1)? { a } else { b };
    if r.reply.len() == 2 {
        loser = Some(if champion.seed == a.seed { b } else { a });
    }
    let parts: Vec<&str> = r
        .reply
        .iter()
        .map(|c| {
            if *c {
                Some(champion.name)
            } else {
                loser.map(|l| l.name)
            }
        })
        .collect::<Option<_>>()?;
    Some(parts.join(r.joiner))
}
