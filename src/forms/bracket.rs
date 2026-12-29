//! A seeded knockout traced round by round from a table of scores.

use super::read::{record_words, Hit, Page};
use super::{count, scaled, table, Doc, ASKING};

/// Who takes one side of a later-round match.
#[derive(Clone, Copy)]
enum Slot {
    Seed(usize),
    /// The winner of the opening match between two seeds.
    Winner(usize, usize),
}

struct Rules<'a> {
    size: usize,
    byes: Vec<usize>,
    /// Matches between two named seeds, in the order given.
    pairs: Vec<(usize, usize)>,
    /// Matches that take at least one winner of an earlier match.
    later: Vec<[Slot; 2]>,
    higher_wins: bool,
    /// On equal scores, whether the smaller seed number goes through.
    smaller_seed: Option<bool>,
    wants_both: bool,
    /// Reply pieces in order (true for the champion) and what joins them.
    reply: Vec<bool>,
    joiner: &'a str,
}

/// The words that set one side of a match against the other.
macro_rules! versus {
    () => {
        r"(?:v|vs|v\.|vs\.|versus|against|plays|faces|meets|takes on|playing|facing|meeting)"
    };
}

/// One side given as the winner of an opening match: two seed groups.
macro_rules! winner_of {
    () => {
        concat!(
            r"(?:(?:the )?(?:winner|victor|survivor) (?:of|from)|whoever (?:won|wins|came through|comes through|survives|survived)|whichever [a-z]+ (?:won|wins)|the [a-z]+ (?:who|that) (?:won|wins)) (?:the )?(?:(?:match|heat|tie|game|quarter-final) )?(?:seed )?(\d{1,2}) ",
            versus!(),
            r" (?:seed )?(\d{1,2})(?: (?:heat|match|tie|game|quarter-final))?"
        )
    };
}

const TIE_WORDS: &[&str] = &[
    "if", "when", "where", "whenever", "two", "score", "both", "set", "time", "case", "event",
    "match", "ends", "end", "finish", "finishes", "post", "record", "exactly", "total", "should",
    "race", "heat", "dead", "level", "then", "happen", "happens", "tied", "equal", "same",
];

const TABLE_WORDS: &[&str] = &[
    "table", "shows", "gives", "lists", "score", "scores", "reach", "reaches", "reached", "listed",
    "below", "time", "sets", "get", "gets", "played", "plays", "play", "recorded", "posts", "post",
    "column", "row", "make", "makes", "lap", "point", "would", "stage", "far", "enough",
];

pub(super) fn fits(doc: &Doc) -> bool {
    doc.rows
        .first()
        .is_some_and(|row| row.contains('|') && row.to_ascii_lowercase().contains("seed"))
}

fn seed(hit: &Hit, group: usize) -> Option<usize> {
    hit.get(group)?.parse().ok()
}

fn read_rules<'a>(doc: &Doc<'a>, noun: &str) -> Option<Rules<'a>> {
    let sentences = doc.sentences();
    let rows = doc.rows.get(1..)?;
    let mut page = Page::new(&sentences, record_words(rows), &[]);
    // How many entrants, twice over: as a count and as the seed range.
    let sized = page.take(re!(concat!(
        r"(?i)\b",
        num!(),
        r" (?:[a-z-]+,? ){0,3}?(?:are |is |were )?seeded (?:from )?1 (?:to|through|-) (\d{1,2})\b"
    )))?;
    // The words between the count and "seeded" may not deny it.
    if sized
        .get(0)?
        .to_ascii_lowercase()
        .split(' ')
        .any(|w| w == "not" || w == "never")
    {
        return None;
    }
    let size = usize::try_from(count(sized.get(1)?)?).ok()?;
    if sized.get(2)?.parse::<usize>().ok()? != size {
        return None;
    }
    // Seeds that start a round late.
    let mut byes = Vec::new();
    if let Some(hit) = page.take(re!(r"(?i)\bseeds? (\d{1,2})(?:, (\d{1,2}))?(?:,? and (\d{1,2}))? (?:each |both |all )?(?:skip|skips|sit out|sits out|miss|misses|get a bye|gets a bye|have a bye|has a bye|have byes|get byes|receive a bye|receives a bye|receive byes|are given a bye|is given a bye|are given byes|go straight|goes straight|advance directly|advances directly|start in|starts in|enter at|enters at|enter in|enters in|join at|joins at|join in|joins in)(?: (?:in|into|to|through|from|for|at))?(?: the)?(?: (?:opening|first|preliminary|quarter-final|quarter-finals|semi-final|semi-finals|next|second))?(?: (?:round|stage|heats|heat))?")) {
        for group in 1..=3 {
            if let Some(seed) = seed(&hit, group) {
                byes.push(seed);
            }
        }
    }
    // Later-round matches first, since they contain opening pairings.
    let mut later = Vec::new();
    for hit in page.all(re!(concat!(
        r"(?i)\b",
        winner_of!(),
        r" (?:",
        versus!(),
        r"|and) ",
        winner_of!()
    ))) {
        later.push((
            hit.at,
            hit.start(),
            [
                Slot::Winner(seed(&hit, 1)?, seed(&hit, 2)?),
                Slot::Winner(seed(&hit, 3)?, seed(&hit, 4)?),
            ],
        ));
    }
    for hit in page.all(re!(concat!(
        r"(?i)\b(?:(?:where|in which|when) )?(?:seed )?(\d{1,2}) ",
        versus!(),
        r" ",
        winner_of!()
    ))) {
        later.push((
            hit.at,
            hit.start(),
            [
                Slot::Seed(seed(&hit, 1)?),
                Slot::Winner(seed(&hit, 2)?, seed(&hit, 3)?),
            ],
        ));
    }
    for hit in page.all(re!(concat!(
        r"(?i)\b",
        winner_of!(),
        r" ",
        versus!(),
        r" (?:seed )?(\d{1,2})\b"
    ))) {
        later.push((
            hit.at,
            hit.start(),
            [
                Slot::Winner(seed(&hit, 1)?, seed(&hit, 2)?),
                Slot::Seed(seed(&hit, 3)?),
            ],
        ));
    }
    later.sort_by_key(|(at, start, _)| (*at, *start));
    let later: Vec<[Slot; 2]> = later.into_iter().map(|(_, _, slots)| slots).collect();
    let mut pairs = Vec::new();
    for hit in page.all(re!(concat!(
        r"(?i)\b(?:(?:where|in which|when) )?(?:seed )?(\d{1,2}) ",
        versus!(),
        r" (?:seed )?(\d{1,2})\b"
    ))) {
        pairs.push((seed(&hit, 1)?, seed(&hit, 2)?));
    }
    page.take(re!(r"(?i)\b(?:the )?(?:two |2 )?(?:semi-final|semifinal|semi)s? (?:winners|victors) (?:then )?(?:meet|play|face each other|contest|clash|compete|square off|go through to|go into|go on to|play off)(?: (?:in|for|each other in))?(?: the)? final\b"))
        .or_else(|| page.take(re!(r"(?i)\bthe final is (?:between|contested by|played by|played between) the (?:two )?(?:semi-final )?winners(?: of the (?:two )?semi-finals)?\b")))
        .or_else(|| page.take(re!(r"(?i)\bthe winners of the (?:two )?(?:semi-finals|semis) (?:then )?(?:meet|play|contest|clash)(?: (?:in|for|each other in))?(?: the)? final\b")));
    // Said another way, it is still only the two winners meeting.
    page.bag(
        &["final", "winner|victor|survivor"],
        &[
            "two",
            "semi-final",
            "semifinal",
            "semi",
            "then",
            "meet",
            "play",
            "contest",
            "face",
            "other",
            "each",
            "clash",
            "compete",
            "go",
            "through",
            "decide",
            "decided",
            "between",
            "played",
            "contested",
            "is",
            "title",
            "for",
            "both",
            "square",
            "off",
        ],
        &[],
        1,
    );
    page.all(re!(r"(?i)\b(?:and )?(?:in )?the (?:first|second|other|third|fourth|one|top|bottom)(?: (?:semi-final|semifinal|quarter-final|quarterfinal|match|heat|tie|game))?(?: is| pits| sees| has| will be| features)?(?: between)?\b,?"));
    // Round labels around the pairings carry nothing further.
    page.all(re!(r"(?i)\b(?:in )?(?:the )?(?:(?:first|second|other|top|bottom|opening) )?(?:semi-final|semifinal|quarter-final|quarterfinal|match|heat|tie|game)s? (?-i:[A-D])\b(?: is| pits| sees| has| will be| features|:|,)?"));
    // Nor does the name of the round the pairings belong to.
    page.all(re!(r"(?i),? ?\b(?:in|during|for) (?:the )?(?:round (?:one|two|three|1|2|3)|(?:first|second|third|opening|preliminary|next) round|quarter-finals?|semi-finals?|semis)\b,?(?: (?:where|in which|when)\b)?"));
    // Which score wins a match.
    let high = |word: &str| {
        matches!(
            word,
            "higher"
                | "highest"
                | "larger"
                | "largest"
                | "bigger"
                | "biggest"
                | "greater"
                | "greatest"
        )
    };
    let low = |word: &str| matches!(word, "lower" | "lowest" | "smaller" | "smallest");
    let scored = page.take(re!(r"(?i)\b(?:the )?(higher|highest|larger|largest|bigger|biggest|greater|greatest|lower|lowest|smaller|smallest|quicker|quickest|faster|fastest|shorter|shortest|slower|slowest|longer|longest)(?: \((lower|higher|smaller|larger|lowest|highest)\))? (score|time|total|number|figure|mark|result|tally|points?|lap time|value)s? (?:wins|goes through|advances|progresses|prevails|is the winner|moves on|gets through|takes it|takes the match|takes the race|goes on)\b"));
    // A count of things won, such as legs or frames, said with more or fewer.
    // The thing counted must be spoken of elsewhere too, and is never a seed.
    let counted = if scored.is_none() {
        let hit = page.take(re!(r"(?i)\b(?:the )?(more|most|fewer|fewest|less|least) ([a-z]+) (?:wins?|goes through|advances|progresses|prevails|is the winner|moves on|gets through|takes it|takes the match|goes on)(?: (?:the|a|each|every) (?:match|game|tie|round|contest|heat))?\b"))?;
        let thing = hit.get(2)?.to_ascii_lowercase();
        let barred = [
            "seed", "seeds", "number", "numbers", "rank", "ranks", "player", "players",
        ];
        let elsewhere = (0..page.len()).filter(|at| *at != hit.at).any(|at| {
            page.text(at)
                .to_ascii_lowercase()
                .split(|c: char| !c.is_ascii_alphabetic())
                .any(|word| word == thing)
        });
        if barred.contains(&thing.as_str()) || !elsewhere {
            return None;
        }
        let more = matches!(hit.get(1)?.to_ascii_lowercase().as_str(), "more" | "most");
        Some((more, thing))
    } else {
        None
    };
    let thing = counted.as_ref().map_or("", |(_, thing)| thing.as_str());
    let higher_wins = match (&counted, scored) {
        (Some((higher, _)), _) => *higher,
        (None, None) => return None,
        (None, Some(scored)) => {
            let word = scored.get(1)?.to_ascii_lowercase();
            let aside = scored.get(2).map(str::to_ascii_lowercase);
            let timed = scored.get(3)?.to_ascii_lowercase().ends_with("time");
            let quick = matches!(
                word.as_str(),
                "quicker" | "quickest" | "faster" | "fastest" | "shorter" | "shortest"
            );
            match aside.as_deref() {
                Some(aside) if high(&word) || low(&word) => {
                    if high(aside) != high(&word) {
                        return None;
                    }
                    high(&word)
                }
                Some(aside) if quick == low(aside) => high(aside),
                Some(_) => return None,
                None if high(&word) => true,
                None if low(&word) || (quick && timed) => false,
                None => return None,
            }
        }
    };
    // Which seed goes through when the scores are equal.
    let tie = page
        .take(re!(r"(?i),? ?\b(?:then )?(?:the )?(?:[a-z]+ )?(?:with|carrying|holding|having|who has|that has|of|bearing) the (smaller|lower|lowest|smallest|larger|higher|bigger|greater|highest|largest|biggest) seed number (?:goes through|wins|advances|progresses|prevails|moves on|gets through|takes it|is through|goes on|is the winner)\b"))
        .or_else(|| page.take(re!(r"(?i),? ?\b(?:then )?the (smaller|lower|lowest|smallest|larger|higher|bigger|greater|highest|largest|biggest)(?: seed number|[- ]numbered seed) (?:goes through|wins|advances|progresses|prevails|moves on|gets through|takes it|is through|goes on|is the winner)\b")))
        .or_else(|| page.take(re!(r"(?i),? ?\b(?:then )?the (?:better|stronger|top|higher|favoured|favored|senior|superior) \((smaller|lower|lowest|smallest)[- ]numbered\) seed (?:goes through|wins|advances|progresses|prevails|moves on|gets through|takes it|is through|goes on|is the winner)\b")));
    let smaller_seed = match tie {
        Some(hit) => {
            let need = ["equal|tie|tied|level|same|identical|draw|drawn|deadlock"];
            if !page.bag_in(hit.at, &need, TIE_WORDS, &[noun], 3) {
                return None;
            }
            Some(low(&hit.get(1)?.to_ascii_lowercase()))
        }
        None => None,
    };
    // The table is described; the question and reply form are read.
    while page
        .bag(&["round"], TABLE_WORDS, &[noun, thing], 2)
        .is_some()
    {}
    let asked = page
        .take(re!(r"(?i)\b(?:who|which [a-z]+) (?:wins|won|takes|lifts|claims|will win|ends up winning|comes out on top|is champion|becomes champion|is the champion)(?: the)?(?: (?:tournament|knockout|cup|event|title|trophy|competition|whole thing|championship))?(,? and who (?:loses|lost|is beaten in|is defeated in|falls in|goes out in|is runner-up|finishes second|is the losing finalist|comes second|is the beaten finalist)(?: (?:in )?the final)?)?"))
        .or_else(|| {
            page.take(re!(r"(?i)\b(?:name|give|identify|find|state|determine) the (?:champion|winner|tournament winner|overall winner)( and the (?:runner-up|losing finalist|beaten finalist|loser of the final))?"))
        })?;
    let wants_both = asked.has(1);
    let champion = |word: &str| {
        matches!(
            word.to_ascii_lowercase().as_str(),
            "champion" | "winner" | "victor" | "first"
        )
    };
    // The reply pattern is read wherever it sits; the words around it
    // must be the usual ones for asking.
    let around = [ASKING, &["name", "alone", "champion", "winner"]].concat();
    let shown = page.take(re!(r"(?i)\b(champion|winner|victor|first|runner-up|loser|second|losing finalist|beaten finalist)( ?[/,;|>-] ?)(champion|winner|victor|first|runner-up|loser|second|losing finalist|beaten finalist)\b"));
    let (reply, joiner) = match shown {
        Some(hit) => {
            let first = champion(hit.get(1)?);
            if first == champion(hit.get(3)?) || !page.bag_in(hit.at, &[], &around, &[noun], 1) {
                return None;
            }
            (vec![first, !first], hit.get(2)?)
        }
        None => {
            let need = [
                "reply|answer|respond|give|return|output|write|report|state|written|given|returned",
                "champion|winner|name",
            ];
            page.bag(&need, &around, &[noun], 0)?;
            (vec![true], "")
        }
    };
    page.settled().then_some(Rules {
        size,
        byes,
        pairs,
        later,
        higher_wins,
        smaller_seed,
        wants_both,
        reply,
        joiner,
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
                "seed" | "seeding" | "seed number"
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
    let r = read_rules(doc, &header.get(*name_at)?.to_ascii_lowercase())?;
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
