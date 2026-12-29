//! Counting and searching over small state spaces: monotone routes on a
//! street grid with closed corners, and the fewest moves to measure an
//! amount with unmarked jugs.
use super::{denied, entries, once, same_noun, wants_digits, Sentence};

const MAX_BLOCKS: i64 = 40;
const MAX_STATES: usize = 40_000;

type Point = (i64, i64);

fn point(x: &str, y: &str) -> Option<Point> {
    Some((x.parse().ok()?, y.parse().ok()?))
}

// "A courier walks on a street grid from the intersection (0,0) to the
// intersection (5,4)."
struct Walk<'a> {
    who: &'a str,
    from: Point,
    to: Point,
    /// Whether the sentence also gave the step rule.
    ruled: bool,
}

fn walk(sentence: &str) -> Option<Walk<'_>> {
    let found = re!(
        r"(?i)^an? ((?:[a-z]+ ){0,2}[a-z]+) (?:walks|travels|moves|drives|goes|cycles|rides|runs|crawls|steps) (?:on|along|through|across|over) (?:a|the) (?:street |city |square |road |town )?grid(?: of streets| of blocks)? from (?:the )?(?:(?:intersection|point|corner|junction|crossing|square|cell)(?: at)? )?\((-?\d{1,3}), ?(-?\d{1,3})\) to (?:the )?(?:(?:intersection|point|corner|junction|crossing|square|cell)(?: at)? )?\((-?\d{1,3}), ?(-?\d{1,3})\)$"
    )
    .captures(sentence)
    .or_else(|| {
        re!(
            r"(?i)^(?:on (?:a|the) (?:street |city |square |road |town )?grid,? )?an? ((?:[a-z]+ ){0,2}[a-z]+) (?:starts|begins|sets off|is) (?:at|from) (?:the )?(?:(?:intersection|point|corner|junction|crossing|square|cell)(?: at)? )?\((-?\d{1,3}), ?(-?\d{1,3})\) and (?:must|has to|wants to|needs to|is to) (?:reach|get to|arrive at|go to|travel to|end at) (?:the )?(?:(?:intersection|point|corner|junction|crossing|square|cell)(?: at)? )?\((-?\d{1,3}), ?(-?\d{1,3})\)(?:,? (?:moving|stepping|going|travelling|walking) only (?:one (?:block|unit|step|square|cell) )?(east|right|north|up) or (?:one (?:block|unit|step|square|cell) )?(east|right|north|up)(?: at a time| each (?:step|move)| at each step| on each move)?)?$"
        )
        .captures(sentence)
    })?;
    if denied(sentence) {
        return None;
    }
    // The second wording may state the step rule in the same sentence.
    let ruled = match (found.get(6), found.get(7)) {
        (Some(first), Some(second)) => {
            let along_x =
                |word: &str| ["east", "right"].contains(&word.to_ascii_lowercase().as_str());
            if along_x(first.as_str()) == along_x(second.as_str()) {
                return None;
            }
            true
        }
        _ => false,
    };
    Some(Walk {
        who: found.get(1)?.as_str(),
        from: point(found.get(2)?.as_str(), found.get(3)?.as_str())?,
        to: point(found.get(4)?.as_str(), found.get(5)?.as_str())?,
        ruled,
    })
}

// The step rule must allow exactly one block east and one block north, and
// any spelled-out coordinates must agree with that.
fn steps(sentence: &str) -> Option<()> {
    let found = re!(
        r"(?i)^(?:every|each) (?:step|move) (?:goes|is|moves|takes (?:it|him|her|them))(?: exactly)? one (?:block|unit|step|square|cell) (east|right|north|up)(?:,? from \(x, ?y\) to \((x\+1, ?y|x, ?y\+1)\),?)? or(?: exactly)?(?: one (?:block|unit|step|square|cell))? (east|right|north|up)(?:,? from \(x, ?y\) to \((x\+1, ?y|x, ?y\+1)\))?$"
    )
    .captures(sentence)
    .or_else(|| {
        re!(
            r"(?i)^(?:the [a-z ]+?|it|he|she) (?:may|can) (?:only )?(?:move|step|go|walk|travel) (?:only )?(?:one (?:block|unit|step|square|cell) )?(?:at a time,? )?(?:either )?(east|right|north|up)()? or (?:one (?:block|unit|step|square|cell) )?(east|right|north|up)()?(?: at each step| at a time)?$"
        )
        .captures(sentence)
    })?;
    let along_x = |group| {
        let word = found.get(group)?.as_str().to_ascii_lowercase();
        Some(word == "east" || word == "right")
    };
    let agrees = |group, x: bool| {
        found
            .get(group)
            .filter(|rule| !rule.as_str().is_empty())
            .is_none_or(|rule| rule.as_str().starts_with("x+") == x)
    };
    let (first, second) = (along_x(1)?, along_x(3)?);
    (first != second && agrees(2, first) && agrees(4, second)).then_some(())
}

// "The intersections (2,2) and (4,1) are closed and may not be entered."
fn closed(sentence: &str) -> Option<Vec<Point>> {
    let found = re!(
        r"(?i)^the (?:intersections?|points?|corners?|junctions?|crossings?|squares?|cells?)(?: at)? ((?:\(-?\d{1,3}, ?-?\d{1,3}\)(?:, and | and |, )?)+) (?:is|are) (?:closed|blocked|shut|off limits|out of bounds)(?:,? (?:and|so)(?: it| they)? (?:may|can|must) not be (?:entered|used|visited|crossed|passed through|stepped on))?$"
    )
    .captures(sentence)?;
    let points: Vec<Point> = re!(r"\((-?\d{1,3}), ?(-?\d{1,3})\)")
        .captures_iter(found.get(1)?.as_str())
        .filter_map(|at| point(at.get(1)?.as_str(), at.get(2)?.as_str()))
        .collect();
    (points.len() <= 64).then_some(points)
}

pub(super) fn lattice(sentences: &[Sentence]) -> Option<String> {
    let (mut trip, mut rule, mut shut, mut ask, mut digits) = (None, None, None, None, None);
    for sentence in sentences {
        let text = sentence.text;
        if sentence.question {
            let found = re!(
                r"(?i)^how many (?:different |distinct |possible )?(?:routes|paths|ways)(?: are there| are possible| exist| can the ([a-z ]+?) take| can (?:it|he|she) take| are open to the ([a-z ]+?))$"
            )
            .captures(text)?;
            once(
                &mut ask,
                found.get(1).or(found.get(2)).map(|who| who.as_str()),
            )?;
        } else if wants_digits(text) {
            once(&mut digits, ())?;
        } else if steps(text).is_some() {
            once(&mut rule, ())?;
        } else if let Some(found) = closed(text) {
            once(&mut shut, found)?;
        } else {
            once(&mut trip, walk(text)?)?;
        }
    }
    let (
        Walk {
            who,
            from,
            to,
            ruled,
        },
        asked,
    ) = (trip?, ask?);
    // The step rule is given once, in its own sentence or with the trip.
    if ruled == rule.is_some() {
        return None;
    }
    digits?;
    let shut = shut.unwrap_or_default();
    let (wide, high) = (to.0.checked_sub(from.0)?, to.1.checked_sub(from.1)?);
    let in_range = (0..=MAX_BLOCKS).contains(&wide) && (0..=MAX_BLOCKS).contains(&high);
    if !in_range
        || wide + high == 0
        || asked.is_some_and(|asked| !asked.eq_ignore_ascii_case(who))
        || shut.contains(&from)
        || shut.contains(&to)
    {
        return None;
    }
    // ways[x] holds the count for the corner x blocks east in the row
    // being filled; a closed corner counts zero.
    let mut ways = vec![0u128; usize::try_from(wide).ok()? + 1];
    for y in 0..=high {
        let mut west = 0u128;
        for (x, slot) in ways.iter_mut().enumerate() {
            let here = (from.0 + i64::try_from(x).ok()?, from.1 + y);
            let count = if here == from {
                1
            } else if shut.contains(&here) {
                0
            } else {
                slot.checked_add(west)?
            };
            *slot = count;
            west = count;
        }
    }
    ways.last().map(u128::to_string)
}

struct Jugs<'a> {
    sizes: Vec<usize>,
    unit: &'a str,
    noun: &'a str,
}

// "You have an unmarked 7-litre jug and an unmarked 11-litre jug, both
// empty, and a tap." Every jug must be said to start empty.
fn jugs_owned(sentence: &str) -> Option<Jugs<'_>> {
    let found = re!(
        r"(?i)^(?:you have|you are given|there are|you own|he has|she has) (.+?)(,? (?:both|all|each)(?: of them)?(?: are)?(?: initially| at first)? empty(?: at the start| to begin with)?)?(?:,? and (?:a|an|a running|an endless|an unlimited) (?:tap|water tap|well|fountain|hose|pump|supply of water))?$"
    )
    .captures(sentence)?;
    let all_empty = found.get(2).is_some();
    let mut jugs: Option<Jugs> = None;
    for entry in entries(found.get(1)?.as_str()) {
        let jug = re!(
            r"(?i)^an? (?:(?:unmarked|plain|unlabelled) )?(empty )?(?:(?:unmarked|plain|unlabelled) )?(\d{1,4})[- ]([a-z]+) ([a-z]+)$"
        )
        .captures(entry)?;
        if !all_empty && jug.get(1).is_none() {
            return None;
        }
        let size: usize = jug.get(2)?.as_str().parse().ok()?;
        let (unit, noun) = (jug.get(3)?.as_str(), jug.get(4)?.as_str());
        let jugs = jugs.get_or_insert(Jugs {
            sizes: Vec::new(),
            unit,
            noun,
        });
        if size == 0 || !same_noun(jugs.unit, unit) || !same_noun(jugs.noun, noun) {
            return None;
        }
        jugs.sizes.push(size);
    }
    jugs.filter(|jugs| (2..=3).contains(&jugs.sizes.len()))
}

#[derive(Default)]
struct Moves<'a> {
    fill: bool,
    empty: bool,
    pour: bool,
    nouns: Vec<&'a str>,
}

impl<'a> Moves<'a> {
    fn one(&mut self, clause: &'a str) -> Option<()> {
        let clause = clause.trim();
        let clause = clause.strip_prefix("or ").unwrap_or(clause);
        let (slot, noun) = if let Some(found) = re!(
            r"(?i)^fill(?:ing)? (?:one|a|any|either) ([a-z]+)(?: to the brim| completely| to the top| right up| up)?(?: from the [a-z]+)?$"
        )
        .captures(clause)
        {
            (&mut self.fill, found.get(1)?)
        } else if let Some(found) = re!(
            r"(?i)^empty(?:ing)? (?:one|a|any|either) ([a-z]+)(?: completely| entirely| out)?(?: down the drain| onto the ground| on the ground| into the sink| away)?$"
        )
        .captures(clause)
        {
            (&mut self.empty, found.get(1)?)
        } else {
            let found = re!(
                r"(?i)^pour(?:ing)?(?: water)? from one ([a-z]+) (?:in)?to (?:the other|another)(?: one)? until (?:either )?(?:the first(?: one)? (?:is empty|runs out) or the second(?: one)? is full|the second(?: one)? is full or the first(?: one)? (?:is empty|runs out))(?:,? whichever (?:happens|comes|occurs) first)?$"
            )
            .captures(clause)?;
            (&mut self.pour, found.get(1)?)
        };
        if *slot {
            return None;
        }
        *slot = true;
        self.nouns.push(noun.as_str());
        Some(())
    }
}

// "One move is any one of these: fill ...; empty ...; or pour ...". The
// moves that are listed are the only ones searched.
fn moves(sentence: &str) -> Option<Moves<'_>> {
    let found = re!(
        r"(?i)^(?:(?:one|a|each) move is (?:any |exactly )?(?:one )?(?:of )?(?:these|the following)(?: actions| things| three)?: |(?:in (?:one|a|each|a single) move,? )?you (?:may|can)(?: either)? )(.+)$"
    )
    .captures(sentence)?;
    let list = found.get(1)?.as_str();
    let mut moves = Moves::default();
    // A move may itself contain a comma, so the longest run of pieces that
    // reads as one move is taken each time.
    let mut cuts: Vec<usize> = list.match_indices([';', ',']).map(|(at, _)| at).collect();
    if cuts.len() > 12 {
        return None;
    }
    cuts.push(list.len());
    let mut from = 0;
    while from < list.len() {
        let until = cuts
            .iter()
            .rev()
            .copied()
            .filter(|cut| *cut > from)
            .find(|cut| {
                list.get(from..*cut)
                    .is_some_and(|clause| moves.one(clause).is_some())
            })?;
        from = until + 1;
    }
    (moves.fill && moves.pour).then_some(moves)
}

struct Goal<'a> {
    /// The size of the jug that must hold the amount, if one is named.
    jug: Option<usize>,
    amount: usize,
    unit: &'a str,
    units: Option<&'a str>,
    noun: Option<&'a str>,
}

fn goal(sentence: &str) -> Option<Goal<'_>> {
    let found = re!(
        r"(?i)^what is the (?:smallest|least|minimum|fewest|lowest) number of moves (?:after which|needed (?:so that|before|until)|required (?:so that|before|until)|it takes (?:so that|before|until)|to (?:make|have|leave|get)) (?:(?:one of the|either|one|a|some|any)|the (?P<size>\d{1,4})[- ](?P<v>[a-z]+)) (?P<noun>[a-z]+) (?:holds?|contains?|has|have) exactly (?P<amount>\d{1,4}) (?P<u>[a-z]+)(?: of water)?$"
    )
    .captures(sentence)
    .or_else(|| {
        re!(
            r"(?i)^what is the (?:smallest|least|minimum|fewest|lowest) number of moves (?:needed |required |it takes )?to (?:get|have|measure|measure out|obtain|leave|end up with) exactly (?P<amount>\d{1,4}) (?P<u>[a-z]+)(?: of water)?(?: in (?:(?:one of the|either|one|a|some|any)|the (?P<size>\d{1,4})[- ](?P<v>[a-z]+)) (?P<noun>[a-z]+))?$"
        )
        .captures(sentence)
    })?;
    Some(Goal {
        jug: match found.name("size") {
            Some(size) => Some(size.as_str().parse().ok()?),
            None => None,
        },
        amount: found.name("amount")?.as_str().parse().ok()?,
        unit: found.name("u")?.as_str(),
        units: found.name("v").map(|unit| unit.as_str()),
        noun: found.name("noun").map(|noun| noun.as_str()),
    })
}

pub(super) fn jugs(sentences: &[Sentence]) -> Option<String> {
    let (mut owned, mut allowed, mut ask, mut digits) = (None, None, None, None);
    let mut counted = None;
    for sentence in sentences {
        let text = sentence.text;
        if sentence.question {
            once(&mut ask, goal(text)?)?;
        } else if wants_digits(text) {
            once(&mut digits, ())?;
        } else if let Some(found) = moves(text) {
            once(&mut allowed, found)?;
        } else if re!(
            r"(?i)^each(?: of these| one)?(?: actions?| steps?| operations?)? (?:counts as|is|costs) (?:one|a single|1) move$"
        )
        .is_match(text)
        {
            once(&mut counted, ())?;
        } else {
            once(&mut owned, jugs_owned(text)?)?;
        }
    }
    let (owned, allowed, ask) = (owned?, allowed?, ask?);
    digits?;
    let mut nouns = allowed.nouns.clone();
    nouns.extend(ask.noun);
    let units = ask.units.is_none_or(|unit| same_noun(unit, owned.unit));
    if !nouns.iter().all(|noun| same_noun(noun, owned.noun))
        || !same_noun(ask.unit, owned.unit)
        || !units
        || ask.amount == 0
    {
        return None;
    }
    let sizes = &owned.sizes;
    let target = match ask.jug {
        Some(size) => {
            let mut matching = (0..sizes.len()).filter(|at| sizes.get(*at) == Some(&size));
            let at = matching.next()?;
            if matching.next().is_some() {
                return None;
            }
            Some(at)
        }
        None => None,
    };
    // A state is the amount in each jug, numbered in mixed radix.
    let mut states = 1usize;
    for size in sizes {
        states = states.checked_mul(size + 1)?;
    }
    if states > MAX_STATES {
        return None;
    }
    let code = |levels: &[usize]| {
        levels
            .iter()
            .zip(sizes)
            .fold(0usize, |code, (level, size)| code * (size + 1) + level)
    };
    let mut moves_to: Vec<Option<u32>> = vec![None; states];
    let mut queue = std::collections::VecDeque::new();
    let start = vec![0usize; sizes.len()];
    *moves_to.get_mut(code(&start))? = Some(0);
    queue.push_back(start);
    while let Some(levels) = queue.pop_front() {
        let so_far = moves_to.get(code(&levels)).copied().flatten()?;
        let reached = match target {
            Some(at) => levels.get(at) == Some(&ask.amount),
            None => levels.contains(&ask.amount),
        };
        if reached {
            return Some(so_far.to_string());
        }
        let mut next = Vec::new();
        for (at, (level, size)) in levels.iter().zip(sizes).enumerate() {
            if allowed.fill && level < size {
                let mut after = levels.clone();
                *after.get_mut(at)? = *size;
                next.push(after);
            }
            if allowed.empty && *level > 0 {
                let mut after = levels.clone();
                *after.get_mut(at)? = 0;
                next.push(after);
            }
            for (into, (other, room)) in levels.iter().zip(sizes).enumerate() {
                let moved = (*level).min(room.checked_sub(*other)?);
                if allowed.pour && into != at && moved > 0 {
                    let mut after = levels.clone();
                    *after.get_mut(at)? = level - moved;
                    *after.get_mut(into)? = other + moved;
                    next.push(after);
                }
            }
        }
        for after in next {
            let slot = moves_to.get_mut(code(&after))?;
            if slot.is_none() {
                *slot = Some(so_far + 1);
                queue.push_back(after);
            }
        }
    }
    None
}
