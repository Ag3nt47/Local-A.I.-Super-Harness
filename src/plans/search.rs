//! Counting and searching over small state spaces: monotone routes on a
//! grid with closed points, and the fewest moves to measure an amount with
//! unmarked jugs.
use super::read::{reply, Piece, Reply, TRAVEL};
use super::{once, same_noun, Sentence};

const MAX_BLOCKS: i64 = 40;
const MAX_STATES: usize = 40_000;

type Point = (i64, i64);

#[derive(Clone, Copy, PartialEq)]
enum Role {
    From,
    To,
    Shut,
}

/// The unit step a direction word stands for.
fn heading(word: &str) -> Option<Point> {
    let word = word.trim_end_matches("wards").trim_end_matches("ward");
    match word {
        "east" | "right" => Some((1, 0)),
        "west" | "left" => Some((-1, 0)),
        "north" | "up" => Some((0, 1)),
        "south" | "down" => Some((0, -1)),
        _ => None,
    }
}

// The steps a sentence allows, from direction words ("one block east") and
// from spelled-out moves ("from (x,y) to (x+1,y)"). Where both are given
// they must say the same thing, in the same order.
fn steps(piece: &mut Piece) -> Option<Vec<Point>> {
    let mut drawn: Vec<Point> = Vec::new();
    while let Some(found) = piece.take(re!(
        r"(?:\b(?:from|going from|moving from|taking (?:it|him|her|them) from|that is,?|i\.e\.,?) )?\(x, ?y\) ?(?:to|->|=>|becomes) ?\((?:x ?([+-]) ?1, ?y|x, ?y ?([+-]) ?1)\)"
    )) {
        let sign = |group: usize| found.get(group).map(|sign| if sign == "+" { 1 } else { -1 });
        drawn.push(match (sign(1), sign(2)) {
            (Some(dx), _) => (dx, 0),
            (_, Some(dy)) => (0, dy),
            _ => return None,
        });
    }
    let mut worded: Vec<Point> = Vec::new();
    while let Some(found) = piece.take(re!(
        r"\b(?:(?:exactly )?(?:one|a single|a|1) (?:block|unit|step|square|cell|point|space|place|position|intersection|street) )?(?:to the |towards the |due |further )?(east|eastwards?|right|rightwards?|north|northwards?|up|upwards?|west|westwards?|left|leftwards?|south|southwards?|down|downwards?)\b"
    )) {
        worded.push(heading(&found.get(1)?.to_ascii_lowercase())?);
    }
    piece.eat_all(re!(
        r"\b(?:exactly )?(?:one|a single|1) (?:block|unit|step|square|cell|point|space|place|position|intersection|street)\b|\bat a time\b|\b(?:on|at|with|in) (?:each|every) (?:step|move)\b|\b(?:each|every) (?:step|move|time)\b|\ba step\b"
    ));
    if !drawn.is_empty() && !worded.is_empty() && drawn != worded {
        return None;
    }
    Some(if drawn.is_empty() { worded } else { drawn })
}

// The numbered points of a sentence, each with the part it plays. A point
// takes its part from the nearest cue before it, a point joined to the one
// before by "and" shares its part, and a point with no cue before it is
// closed when the sentence goes on to say so.
fn points(piece: &mut Piece) -> Option<Vec<(Point, Role)>> {
    let shut = re!(
        r"\b(?:closed(?: off)?|blocked(?: off)?|shut|forbidden|off limits|off-limits|out of bounds|barred|banned|prohibited|impassable|unavailable|obstructed|walled off|fenced off|under repair|flooded|dug up|broken|removed|missing|unusable)\b|\b(?:may|can|must|should|will)(?: not| never) (?:be )?(?:entered|used|visited|crossed|passed|touched|stepped on|stand|step|land|go|enter|pass|visit|use|touch|cross|walk|move|stop)(?: on| through| onto| into| over| at)?(?: them| it| these| those)?\b|\bcannot (?:be )?(?:entered|used|visited|crossed|passed|stepped on|stand|step|enter|pass|visit|use|cross|walk|go)(?: on| through| onto| into| over| at)?(?: them| it)?\b|\bavoid(?:s|ing|ed)?\b|\bwithout (?:passing|going|stepping|moving|travelling|walking) (?:through|over|onto|on|into)\b|\b(?:obstacles?|holes?|walls?|hazards?|roadworks)\b"
    );
    let from = re!(
        r"\bfrom\b|\bstart(?:s|ing)?(?: out| off)?(?: at| in| on)?\b|\bbegin(?:s|ning)?(?: at| in| on)?\b|\bleav(?:es|ing)\b|\bsets? (?:off|out)\b|\borigin\b|\b(?:is|stands|sits|waits) (?:at|on)\b"
    );
    let to = re!(
        r"\bto\b|\breach(?:es|ing)?\b|\barriv(?:e|es|ing) at\b|\bend(?:s|ing)?(?: up)?(?: at| in| on)?\b|\bfinish(?:es|ing)?(?: at| in| on)?\b|\bdestination\b|\bgoal\b|\btarget\b|\btowards\b|\bbound for\b|\bhead(?:s|ing|ed)? for\b"
    );
    let spot = re!(r"\((-?\d{1,3}), ?(-?\d{1,3})\)");
    let low = piece.low().to_string();
    let mut out: Vec<(Point, Role)> = Vec::new();
    let mut spans = Vec::new();
    let mut before = 0;
    for found in spot.captures_iter(&low) {
        let all = found.get(0)?;
        let point = (
            found.get(1)?.as_str().parse().ok()?,
            found.get(2)?.as_str().parse().ok()?,
        );
        let gap = low.get(before..all.start())?;
        let last = |cue: &regex::Regex| cue.find_iter(gap).last().map(|m| before + m.start());
        let cues = [
            (last(from), Role::From),
            (last(to), Role::To),
            (last(shut), Role::Shut),
        ];
        let nearest = cues
            .into_iter()
            .filter_map(|(at, role)| Some((at?, role)))
            .max_by_key(|(at, _)| *at);
        let role = match (nearest, out.last()) {
            (Some((at, role)), _) => {
                // The cue is used up; "to" stays, being an ordinary word.
                let end = [from, to, shut]
                    .iter()
                    .find_map(|cue| cue.find_at(&low, at).filter(|m| m.start() == at))
                    .map_or(at, |m| m.end());
                spans.push(at..end);
                role
            }
            (None, Some((_, role))) if matches!(gap, ", " | " and " | ", and " | " or ") => *role,
            (None, _) if shut.is_match(low.get(all.end()..)?) => Role::Shut,
            _ => return None,
        };
        out.push((point, role));
        spans.push(all.range());
        before = all.end();
        if out.len() > 64 {
            return None;
        }
    }
    for span in spans {
        piece.cross(span);
    }
    if out.iter().any(|(_, role)| *role == Role::Shut) {
        piece.eat_all(shut);
    }
    Some(out)
}

pub(super) fn lattice(sentences: &[Sentence]) -> Option<String> {
    let mut pieces = Piece::all(sentences, TRAVEL);
    let (mut from, mut to, mut answer) = (None, None, None);
    let mut shut: Vec<Point> = Vec::new();
    let mut moves: Option<Vec<Point>> = None;
    let mut asked = 0;
    for piece in pieces.iter_mut() {
        if let Some(found) = reply(piece, &["routes", "paths", "ways"]) {
            once(&mut answer, found)?;
            continue;
        }
        let found = steps(piece)?;
        if !found.is_empty() {
            once(&mut moves, found)?;
        }
        let closed_before = shut.len();
        for (point, role) in points(piece)? {
            match role {
                Role::From => once(&mut from, point)?,
                Role::To => once(&mut to, point)?,
                Role::Shut if shut.contains(&point) => return None,
                Role::Shut => shut.push(point),
            }
        }
        // Scenery, and a closure said twice.
        piece.eat_all(re!(
            r"\bthrough (?:a|the) (?:grid|lattice|network|city|town|maze|board)\b|\b(?:so |and |which )?(?:the [a-z]+|it|you|he|she) (?:must|has to|needs to|should|have to) (?:avoid|go around|keep clear of|steer clear of|bypass) (?:them|it|these|those|both)\b"
        ));
        // What is asked for: how many routes there are.
        asked += piece.eat_all(re!(
            r"\b(?:how many|(?:the )?(?:total )?number of)(?: different| distinct| possible| such| valid| separate| unique| shortest| allowed)* (?:routes|paths|ways|walks|journeys|trips)\b"
        ));
        piece.eat_all(re!(
            r"\b(?:what(?:'s| is)|find|count|determine|compute|calculate|work out)\b"
        ));
        // A count stands beside the closed points it counts.
        for (value, _) in piece.counts() {
            if value != shut.len() || shut.len() == closed_before {
                return None;
            }
        }
    }
    const ALLOW: &[&str] = &[
        "every", "each", "only", "exactly", "can", "may", "must", "either", "all",
    ];
    if asked != 1
        || !matches!(answer, Some(Reply::Digits))
        || pieces.iter().any(|piece| !piece.clean(ALLOW))
    {
        return None;
    }
    let (from, to) = (from?, to?);
    // One step along each axis, towards the goal or not at all.
    let moves = moves?;
    let [first, second] = moves.as_slice() else {
        return None;
    };
    let (along_x, along_y) = match (first, second) {
        ((dx, 0), (0, dy)) | ((0, dy), (dx, 0)) => (*dx, *dy),
        _ => return None,
    };
    let wide = to.0.checked_sub(from.0)?.checked_mul(along_x)?;
    let high = to.1.checked_sub(from.1)?.checked_mul(along_y)?;
    let in_range = (0..=MAX_BLOCKS).contains(&wide) && (0..=MAX_BLOCKS).contains(&high);
    if !in_range || wide + high == 0 || shut.contains(&from) || shut.contains(&to) {
        return None;
    }
    // ways[x] holds the count for the point x steps along in the row being
    // filled; a closed point counts zero.
    let mut ways = vec![0u128; usize::try_from(wide).ok()? + 1];
    for y in 0..=high {
        let mut behind = 0u128;
        for (x, slot) in ways.iter_mut().enumerate() {
            let here = (
                from.0 + i64::try_from(x).ok()? * along_x,
                from.1 + y * along_y,
            );
            let count = if here == from {
                1
            } else if shut.contains(&here) {
                0
            } else {
                slot.checked_add(behind)?
            };
            *slot = count;
            behind = count;
        }
    }
    ways.last().map(u128::to_string)
}

/// Rule words of the jug problem: states and other kinds of move.
#[rustfmt::skip]
const JUG_WORDS: &[&str] = &[
    "empty", "emptied", "full", "count", "counts", "counted", "swap", "swaps", "exchange",
    "transfer", "marked", "marks", "mark", "spill", "spills", "lose", "loses", "leak", "leaks",
    "drink", "evaporates", "halfway", "partially", "quarter",
];

#[derive(Default)]
struct Moves {
    fill: bool,
    empty: bool,
    pour: bool,
}

// The list of allowed moves: every item must be a filling, an emptying or
// a pouring from one jug into another that stops when the first is empty
// or the second is full. Only the moves that are listed are searched.
fn moves(piece: &mut Piece) -> Option<Moves> {
    let low = piece.low().to_string();
    let start = match low.find(": ") {
        Some(colon) => colon + 2,
        None => {
            let lead =
                re!(r"\byou (?:may|can|are allowed to|are able to)(?: either| only)? |\bfill")
                    .find(&low)?;
            if lead.as_str().starts_with("fill") {
                lead.start()
            } else {
                lead.end()
            }
        }
    };
    let list = low.get(start..)?;
    let mut found = Moves::default();
    let mut stops = false;
    let mut pouring = false;
    for item in list.split([';', ',']) {
        let item = item.trim();
        let item = ["or ", "and ", "then ", "to "]
            .iter()
            .fold(item, |item, lead| item.strip_prefix(lead).unwrap_or(item));
        let verb = item.split(' ').next()?;
        let slot = match verb {
            "fill" | "filling" | "refill" | "refilling" => &mut found.fill,
            "pour" | "pouring" | "tip" | "tipping" | "empty" | "emptying" | "drain"
            | "draining" | "discard" | "discarding" | "dump" | "dumping"
                if !re!(r"\b(?:into|in to)\b").is_match(item) =>
            {
                &mut found.empty
            }
            "pour" | "pouring" | "tip" | "tipping" | "empty" | "emptying" | "decant"
            | "decanting" => {
                pouring = true;
                &mut found.pour
            }
            // The tail of a move, as in ", whichever happens first".
            "whichever" | "stopping" | "until" | "till" | "so" | "as" | "#" => {
                stops |= pouring && stop_rule(item);
                continue;
            }
            _ => return None,
        };
        if std::mem::replace(slot, true) {
            return None;
        }
        if pouring {
            stops |= stop_rule(item);
        }
        pouring = verb.starts_with("pour") && pouring;
    }
    // The words of the moves themselves are read; nothing else in the
    // list may use them.
    piece.eat_all(re!(
        r"\b(?:empty|emptying|empties|emptied|full|is empty or|or the)\b"
    ));
    (found.fill && found.pour && stops).then_some(found)
}

/// "until the first is empty or the second is full", in either order.
fn stop_rule(item: &str) -> bool {
    let dry = re!(
        r"\b(?:first|one|source|former|it) (?:one |[a-z]+ )?(?:is|runs|becomes|has been|has) (?:completely )?(?:empty|emptied|out|dry|nothing left|none left)\b"
    )
    .is_match(item);
    let brim = re!(
        r"\b(?:second|other|latter|destination|target|receiver) (?:one |[a-z]+ )?(?:is|becomes|has been|can take|has) (?:completely )?(?:full|filled|no more|no more room)\b"
    )
    .is_match(item);
    dry && brim
}

pub(super) fn jugs(sentences: &[Sentence]) -> Option<String> {
    let mut pieces = Piece::all(sentences, JUG_WORDS);
    let (mut answer, mut allowed, mut goal) = (None, None, None);
    let mut sizes: Vec<usize> = Vec::new();
    let mut units: Vec<String> = Vec::new();
    let mut nouns: Vec<String> = Vec::new();
    let (mut amount, mut chosen, mut emptied, mut all_empty) = (None, None, 0, false);
    let mut counted = Vec::new();
    // The sentences that define the moves and ask the question.
    let mut busy: Vec<usize> = Vec::new();
    for (at, piece) in pieces.iter_mut().enumerate() {
        if let Some(found) = reply(piece, &["moves", "steps", "actions", "operations", "turns"]) {
            once(&mut answer, found)?;
            continue;
        }
        // What is asked for: the fewest moves.
        let asks = piece.take(re!(
            r"\b(?:the )?(?:smallest|least|minimum|fewest|lowest|minimal)(?: possible)?(?: number of)? (moves|steps|actions|operations|turns)\b"
        ));
        if let Some(found) = asks {
            busy.push(at);
            once(&mut goal, found.get(1)?.to_ascii_lowercase())?;
            piece.eat_all(re!(r"\bwhat(?:'s| is| will be)\b"));
            // Which jug must hold the amount, if one is singled out.
            if let Some(found) = piece.take(re!(r"\b(?:the )?(\d{1,4})-([a-z]+) ([a-z]+)\b")) {
                once(&mut chosen, Some(found.get(1)?.parse::<usize>().ok()?))?;
                units.push(found.get(2)?.to_ascii_lowercase());
                nouns.push(found.get(3)?.to_ascii_lowercase());
            } else if let Some(found) = piece.take(re!(
                r"\b(?:the )?(larger|bigger|largest|biggest|smaller|smallest)(?: of the(?: two| three)?)? ([a-z]+)\b"
            )) {
                let big = !found.get(1)?.to_ascii_lowercase().starts_with("small");
                once(&mut chosen, None)?;
                nouns.push(found.get(2)?.to_ascii_lowercase());
                amount = Some((0, big));
            }
            let found = piece.take(re!(r"\b(?:exactly |precisely |just )?(\d{1,4}) ([a-z]+)\b"))?;
            let wanted: usize = found.get(1)?.parse().ok()?;
            units.push(found.get(2)?.to_ascii_lowercase());
            amount = Some((wanted, amount.is_none_or(|(_, big)| big)));
        } else {
            // The jugs and how they start out.
            all_empty |= piece.eat_all(re!(
                r"\b(?:both|all|all three|each)(?: of them| of which)?(?: are| is| start| starts| begin| begins)?(?: initially| at first| completely)? empty(?: at the start| at first| to begin with| to start with| initially)?\b|\b(?:two|three|both|all)(?: the)? empty\b|\binitially empty\b|\bempty (?:at the start|at first|to begin with|to start with|initially)\b|\b(?:start|starts|begin|begins) (?:out |off )?empty\b"
            )) > 0;
            while let Some(found) = piece.take(re!(
                r"\b(?:an? )?(?:(?:unmarked|plain|unlabelled|ungraduated),? )?(empty,? )?(?:(?:unmarked|plain|unlabelled|ungraduated) )?(\d{1,4})-([a-z]+) ([a-z]+)\b"
            )) {
                emptied += usize::from(found.get(1).is_some());
                sizes.push(found.get(2)?.parse().ok()?);
                units.push(found.get(3)?.to_ascii_lowercase());
                nouns.push(found.get(4)?.to_ascii_lowercase());
            }
            while let Some(found) = piece.take(re!(
                r"\b((?:\d{1,4}(?:, and | and |, ))*\d{1,4}) ([a-z]+)\b"
            )) {
                for size in super::numbers(found.get(1)?)? {
                    sizes.push(usize::try_from(size).ok()?);
                }
                units.push(found.get(2)?.to_ascii_lowercase());
            }
            piece.eat_all(re!(
                r"\bnext to\b|\b(?:neither|none)(?: of them| of which)? (?:with|has|having|bears|carries|carrying) (?:any )?(?:markings?|marks|graduations|scale)\b|\b(?:with no|without(?: any)?|with no kind of) (?:markings?|marks|graduations|scale)\b"
            ));
            if piece.has(re!(r"\bfill")) && piece.has(re!(r"\bpour")) {
                busy.push(at);
                once(&mut allowed, moves(piece)?)?;
            }
            piece.eat_all(re!(
                r"\beach(?: of these| one)?(?: actions?| steps?| operations?)? (?:counts as|is|costs) (?:one|a single) (?:move|step|action|operation|turn)\b"
            ));
        }
        for (value, after) in piece.counts() {
            if value != 1 {
                counted.push((at, value, after));
            }
        }
    }
    let (allowed, goal, (wanted, big)) = (allowed?, goal?, amount?);
    #[rustfmt::skip]
    const ALLOW: &[&str] = &[
        "one", "other", "another", "either", "any", "some", "both", "all", "each", "first",
        "second", "until", "whichever", "can", "may", "unlimited", "whole", "as", "before",
        "after", "needed", "required", "which", "when", "once",
    ];
    let unit = units.first()?;
    let noun = nouns.first();
    // Every jug starts empty, every count is a count of jugs, and the
    // moves counted are the moves defined.
    if !(all_empty || emptied == sizes.len())
        || !(2..=3).contains(&sizes.len())
        || sizes.contains(&0)
        || wanted == 0
        || !units.iter().all(|other| same_noun(unit, other))
        || !nouns
            .iter()
            .all(|other| noun.is_some_and(|noun| same_noun(noun, other)))
        || counted.iter().any(|(at, value, after)| {
            // "two unmarked jugs": a count of the jugs, where they are
            // introduced.
            let of_jugs = after
                .iter()
                .take(2)
                .any(|word| noun.is_none_or(|noun| same_noun(noun, word)));
            *value != sizes.len() || busy.contains(at) || !of_jugs
        })
        || !matches!(answer, Some(Reply::Digits))
        || pieces.iter().any(|piece| !piece.clean(ALLOW))
        || !pieces.iter().any(|piece| {
            !piece.question
                && piece
                    .original(0..piece.low().len())
                    .to_ascii_lowercase()
                    .contains(goal.trim_end_matches('s'))
        })
    {
        return None;
    }
    let sizes = &sizes;
    let target = match chosen {
        Some(Some(size)) => {
            let mut matching = (0..sizes.len()).filter(|at| sizes.get(*at) == Some(&size));
            let at = matching.next()?;
            if matching.next().is_some() {
                return None;
            }
            Some(at)
        }
        Some(None) => {
            let size = if big {
                sizes.iter().max()?
            } else {
                sizes.iter().min()?
            };
            let mut matching = (0..sizes.len()).filter(|at| sizes.get(*at) == Some(size));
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
            Some(at) => levels.get(at) == Some(&wanted),
            None => levels.contains(&wanted),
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
