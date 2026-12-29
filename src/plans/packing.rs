//! Choosing and packing whole items: fewest containers for a set of sizes,
//! fewest coins for an amount, and the most valuable load under a limit.
use super::read::{eat_bare, instructs, reply, ruled, Piece, Reply, Taken};
use super::{numbers, once, same_noun, Sentence};

const MAX_PACKED: usize = 15;
const MAX_AMOUNT: usize = 10_000;
const MAX_COINS: usize = 12;
const MAX_GOODS: usize = 24;
const MAX_LIMIT: usize = 2_000;

/// Words that may stand in any instruction to reply with a JSON array.
const ARRAY_WORDS: &[&str] = &[
    "please", "reply", "respond", "answer", "give", "write", "output", "return", "provide",
    "state", "list", "with", "in", "as", "only", "just", "the", "a", "an", "single", "your", "me",
    "is", "should", "be", "must", "to", "and", "it", "that", "of", "json", "array", "nothing",
    "else", "form", "sorted", "ordered", "arranged", "order", "them", "are", "which", "you",
];

/// Rule words of loading: what may not share a container, and what
/// comes first.
#[rustfmt::skip]
const LOADING: &[&str] = &[
    "alone", "separate", "separately", "apart", "fragile", "incompatible", "compatible", "mix",
    "mixed", "paired", "reserved", "priority", "urgent", "stack", "stacked", "upright", "fee",
    "spare", "toll", "exceeding", "exceed", "exceeds", "beyond", "overload", "overloading",
    "overloaded", "over",
];

// "A file cannot be split between cards", "No parcel may be divided", "Each
// parcel is either taken whole or left behind": every item stays whole.
fn kept_whole(piece: &mut Piece) -> bool {
    piece.eat_all(re!(
        r"\b(?:no [a-z]+ (?:may|can|is to|should|must) be|(?:cannot|can't|can not|may not|must not|must never|is not to|are not to|should not|will not|is never to|are never to) be|(?:is|are) never) (?:split|divided|spread|shared|broken|cut|separated|chopped|distributed)(?: up| in two| in half| into pieces| into parts| apart)?(?: (?:between|across|over|among|amongst) (?:two |several |different |more than one |multiple )?[a-z]+)?\b|\b(?:must|has to|have to|should) (?:stay|remain|be kept|go|be loaded|fit|be stored|sit|travel)(?: entirely| wholly| completely)? (?:whole|intact|in one piece|(?:on|in|onto|into|aboard) (?:one|a single)(?: [a-z]+)?)(?: (?:on|in|onto|into|aboard) (?:one|a single|the same)(?: [a-z]+)?)?(?: or (?:is |it is |be )?(?:left behind|left out|left|not at all|not taken|stays behind|omitted))?\b|\b(?:either )?(?:taken |loaded |packed |carried |chosen |bought |included |goes |go )?(?:whole|entire|in full|complete|entirely|as a whole) or (?:is |it is |be )?(?:left behind|left out|left|not at all|not taken|stays behind|omitted)\b|\bat most once\b|\bonly once\b|\bonce at most\b|\bno more than once\b|\ball or nothing\b|\bin one piece\b|\bindivisible\b|\b(?:stays?|kept|remains?) (?:whole|intact)\b"
    )) > 0
}

/// A number with the word after it, such as "80 GB" or "15-kg".
fn measure() -> &'static regex::Regex {
    re!(
        r"\b(?:(exactly|precisely|at most|at the most|up to|no more than|not more than|a maximum of|maximum of|as much as|a limit of|a capacity of|a total of|only|just|at least|at the least|a minimum of|minimum of|no less than|not less than|more than|less than|fewer than|over|under|above|below|about|around|roughly|nearly|almost|approximately) )?(\d{1,7})[ -]?([a-z]+)\b( exactly| precisely| at most| at the most)?"
    )
}

/// Whether the words before a measure make it an upper limit or an exact
/// amount, and not a lower limit or a rough figure.
fn firm(cue: Option<&str>) -> bool {
    #[rustfmt::skip]
    const LOOSE: [&str; 18] = [
        "at least", "at the least", "a minimum of", "minimum of", "no less than", "not less
        than", "more than", "less than", "fewer than", "over", "under", "above", "below",
        "about", "around", "roughly", "nearly", "almost",
    ];
    cue.is_none_or(|cue| {
        let cue = cue.to_ascii_lowercase();
        !LOOSE.contains(&cue.as_str()) && cue != "approximately"
    })
}

/// The one measure in the question, outside any list, that carries
/// `unit`, with the number of the sentence it stands in.
fn single<'a>(pieces: &mut [Piece<'a>], unit: &str) -> Option<(Taken<'a>, usize)> {
    let mut found = None;
    for (at, piece) in pieces.iter_mut().enumerate() {
        let same = |taken: &Taken| taken.get(3).is_some_and(|word| same_noun(word, unit));
        for taken in piece.take_where(measure(), same) {
            once(&mut found, (taken, at))?;
        }
    }
    found
}

/// A list of plain numbers with its unit and the few words before it,
/// which say what the numbers measure.
struct Listed<'a> {
    /// The sentence the list stands in.
    home: usize,
    numbers: Vec<u64>,
    unit: &'a str,
    of: Vec<String>,
}

/// "weights in kg: 4, 5 and 6": the unit named just before a list that
/// carries none itself.
fn unit_before(lead: &str) -> Option<&str> {
    let mut words = lead
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter(|word| !word.is_empty())
        .rev();
    let unit = words.next()?;
    (words.next()?.eq_ignore_ascii_case("in")).then_some(unit)
}

/// The one list of plain numbers in the question.
fn number_list<'a>(pieces: &mut [Piece<'a>]) -> Option<Listed<'a>> {
    let list = re!(r"\b((?:\d{1,6}(?:, and |, or | and | or |, ))+\d{1,6})(?:[ -]?([a-z]+)\b)?");
    let mut found = None;
    for (home, piece) in pieces.iter_mut().enumerate() {
        let mut from = 0;
        while let Some((taken, end)) = piece.take_from(list, from) {
            from = end;
            let listed = taken.get(1)?.replace(" or ", " and ");
            // The few words before the list say what it measures; they
            // stay standing for the later checks.
            let start = end.checked_sub(taken.get(0)?.len())?;
            let lead = piece.original(0..start);
            let of: Vec<String> = lead
                .split(|c: char| !c.is_ascii_alphabetic())
                .filter(|word| !word.is_empty())
                .rev()
                .take(4)
                .map(str::to_ascii_lowercase)
                .collect();
            once(
                &mut found,
                Listed {
                    home,
                    numbers: numbers(&listed)?,
                    unit: taken.get(2).or_else(|| unit_before(lead))?,
                    of,
                },
            )?;
        }
    }
    found
}

/// Fewest containers by trying every subset of items: each set of items is
/// scored by containers used and, among equals, the room left in the last.
fn pack(sizes: &[u64], room: u64) -> Option<u64> {
    let total = sizes.len();
    if total == 0 || total > MAX_PACKED || sizes.iter().any(|size| *size == 0 || *size > room) {
        return None;
    }
    let mut best: Vec<Option<(u64, u64)>> = vec![None; 1 << total];
    *best.first_mut()? = Some((1, 0));
    for set in 0..best.len() {
        let Some((used, filled)) = best.get(set).copied().flatten() else {
            continue;
        };
        for (at, size) in sizes.iter().enumerate() {
            if set & (1 << at) != 0 {
                continue;
            }
            let fits = filled.checked_add(*size).filter(|sum| *sum <= room);
            let next = match fits {
                Some(sum) => (used, sum),
                None => (used + 1, *size),
            };
            let slot = best.get_mut(set | 1 << at)?;
            if slot.is_none_or(|old| next < old) {
                *slot = Some(next);
            }
        }
    }
    best.last().copied().flatten().map(|(used, _)| used)
}

pub(super) fn bins(sentences: &[Sentence]) -> Option<String> {
    let mut pieces = Piece::all(sentences, LOADING);
    let Listed {
        numbers: sizes,
        unit,
        of: items,
        ..
    } = number_list(&mut pieces)?;
    let (room, home) = single(&mut pieces, unit)?;
    if !firm(room.get(1)) {
        return None;
    }
    let room: u64 = room.get(2)?.parse().ok()?;
    // The limit belongs to something that holds or carries.
    if !pieces.get(home)?.has(re!(
        r"\b(?:holds?|takes?|carry|carries|fits?|fit|capacity|room|loads?|limit|stores?|contains?|bears?|accommodates?|space|maximum)\b"
    )) {
        return None;
    }
    let (mut whole, mut answer, mut container) = (false, None, None);
    let mut counted: Vec<Vec<String>> = Vec::new();
    for piece in pieces.iter_mut() {
        if let Some(found) = reply(piece, &[]) {
            once(&mut answer, found)?;
            continue;
        }
        whole |= kept_whole(piece);
        // What is asked for: the fewest containers.
        let at_least = piece.eat_all(re!(r"\bat (?:the )?(?:very )?(?:least|minimum)\b")) > 0;
        if let Some(found) = piece.take(re!(
            r"\b(?:the )?(?:(?:smallest|least|minimum|fewest|lowest|minimal)(?: possible)? number of|fewest|minimum) ([a-z]+)\b"
        )) {
            once(&mut container, found.get(1)?.to_ascii_lowercase())?;
        } else if let Some(found) = piece.take(re!(r"\bhow many ([a-z]+)\b")) {
            // "How many boxes are needed" asks for no more than are needed.
            if !at_least
                && !piece.has(re!(
                    r"\b(?:needed|required|necessary|need|needs)\b|\bmust be used\b|\bdoes it take\b"
                ))
            {
                return None;
            }
            once(&mut container, found.get(1)?.to_ascii_lowercase())?;
        }
        piece.eat_all(re!(
            r"\bat the same time\b|\bat once\b|\bwhat(?:'s| is| will be)\b"
        ));
        for (value, after) in piece.counts() {
            if value != sizes.len() {
                return None;
            }
            counted.push(after);
        }
    }
    let container = container?;
    // The containers asked about are the ones the items go into, and every
    // stated count is a count of items.
    let known = pieces.iter().any(|piece| {
        !piece.question
            && piece.words().iter().any(|(_, word)| {
                same_noun(word, &container)
                    || word.ends_with(container.as_str())
                    || container
                        .strip_suffix('s')
                        .is_some_and(|one| word.ends_with(one))
            })
    });
    let of_items = counted
        .iter()
        .chain([&items])
        .all(|after| !after.iter().any(|noun| same_noun(noun, &container)));
    const ALLOW: &[&str] = &[
        "must", "each", "can", "may", "all", "only", "which", "every", "needed", "required",
        "need", "that", "some",
    ];
    if !known
        || !of_items
        || same_noun(&container, unit)
        || !matches!(answer, Some(Reply::Digits))
        || pieces.iter().any(|piece| !piece.clean(ALLOW))
    {
        return None;
    }
    let fewest = pack(&sizes, room)?;
    if !whole {
        // Nothing says the items stay whole, so the answer must be the
        // same when they may be divided.
        let sum = sizes
            .iter()
            .try_fold(0u64, |sum, size| sum.checked_add(*size))?;
        if sum.div_ceil(room) != fewest {
            return None;
        }
    }
    Some(fewest.to_string())
}

/// The fewest coins that make the amount, and that choice when no other
/// choice of as few coins exists.
fn change(values: &[u64], amount: usize) -> Option<(u32, Option<Vec<u64>>)> {
    if amount == 0 || amount > MAX_AMOUNT || values.is_empty() || values.len() > MAX_COINS {
        return None;
    }
    // fewest[a] is the least number of coins for a, with how many
    // different selections reach it (capped at two).
    let mut fewest: Vec<Option<(u32, u8)>> = vec![None; amount + 1];
    *fewest.first_mut()? = Some((0, 1));
    let mut took: Vec<Vec<bool>> = Vec::with_capacity(values.len());
    for (at, value) in values.iter().enumerate() {
        let value = usize::try_from(*value).ok().filter(|value| *value > 0)?;
        if values.iter().take(at).any(|other| *other as usize == value) {
            return None;
        }
        let mut used = vec![false; amount + 1];
        for sum in value..=amount {
            let Some((coins, ways)) = fewest.get(sum - value).copied().flatten() else {
                continue;
            };
            let with = (coins + 1, ways);
            let slot = fewest.get_mut(sum)?;
            match *slot {
                Some((old, _)) if old < with.0 => {}
                Some((old, other)) if old == with.0 => {
                    *slot = Some((old, other.saturating_add(ways).min(2)));
                }
                _ => {
                    *slot = Some(with);
                    *used.get_mut(sum)? = true;
                }
            }
        }
        took.push(used);
    }
    let (coins, ways) = fewest.last().copied().flatten()?;
    if ways != 1 {
        return Some((coins, None));
    }
    // With a single best selection there are no ties along the way back.
    let mut chosen = Vec::new();
    let mut left = amount;
    for (value, used) in values.iter().zip(&took).rev() {
        let value = *value as usize;
        while left >= value && *used.get(left)? {
            chosen.push(value as u64);
            left -= value;
        }
    }
    (left == 0 && chosen.len() == coins as usize).then_some((coins, Some(chosen)))
}

/// "largest first", "from smallest to largest", "in descending order":
/// whether the largest value comes first.
fn largest_first(piece: &mut Piece) -> Option<bool> {
    let down = piece.eat_all(re!(
        r"\b(?:the )?(?:largest|highest|biggest|greatest) (?:value |coin |one )?first\b|\b(?:from |going from )?(?:the )?(?:largest|highest|biggest|greatest)(?: value| coin)? (?:down )?to (?:the )?(?:smallest|lowest|least)\b|\b(?:in )?(?:descending|decreasing|falling)(?: order)?(?: of value)?\b|\b(?:the )?(?:smallest|lowest|least) (?:value |coin |one )?last\b|\bhigh to low\b"
    ));
    let up = piece.eat_all(re!(
        r"\b(?:the )?(?:smallest|lowest|least) (?:value |coin |one )?first\b|\b(?:from |going from )?(?:the )?(?:smallest|lowest|least)(?: value| coin)? (?:up )?to (?:the )?(?:largest|highest|biggest|greatest)\b|\b(?:in )?(?:ascending|increasing|rising)(?: order)?(?: of value)?\b|\b(?:the )?(?:largest|highest|biggest|greatest) (?:value |coin |one )?last\b|\blow to high\b"
    ));
    match (down, up) {
        (1, 0) => Some(true),
        (0, 1) => Some(false),
        _ => None,
    }
}

// "A JSON array of the coin values as numbers, largest first, repeating a
// value once for each coin of that value": the order, when the sentence is
// such an instruction and says that every coin gets its own entry.
fn coin_array(piece: &mut Piece) -> Option<bool> {
    if !instructs(piece) || !piece.has(re!(r"\bjson (?:array|list)\b")) {
        return None;
    }
    let each = piece.eat_all(re!(
        r"\b(?:once|one time|one entry|one item|one element|one number|an entry|an item) (?:for|per) (?:each |every )?(?:coin|one)(?: of that value| with that value| of that kind)?(?: used| handed over| paid| given)?\b|\b(?:per|for each|for every) coin(?: of that value)?(?: used| handed over| paid)?\b|\bas many times as (?:it is|that value is|the coin is|there are coins of that value)(?: used| handed over| paid)?\b|\beach time it is used\b|\bwith (?:repeats|repetition|repetitions|duplicates)\b"
    ));
    let coins = piece.eat_all(re!(
        r"\b(?:the )?(?:coins?|coin values|values of the coins|denominations)(?: used| handed over| paid| chosen| given)?\b"
    ));
    let order = largest_first(piece)?;
    eat_bare(piece);
    #[rustfmt::skip]
    const WORDS: &[&str] = &[
        "numbers", "number", "integers", "values", "value", "repeating", "repeated", "repeat",
        "listing", "listed", "including", "included", "include", "used", "so", "appears",
        "each", "every", "written", "given", "for", "once",
    ];
    let read = each > 0 && coins > 0 && piece.within(&[ARRAY_WORDS, WORDS]);
    read.then(|| {
        piece.cross_all();
        order
    })
}

pub(super) fn coins(sentences: &[Sentence]) -> Option<String> {
    let mut pieces = Piece::all(sentences, &[]);
    let mut order = None;
    for piece in pieces.iter_mut() {
        if let Some(found) = coin_array(piece) {
            once(&mut order, found)?;
        }
    }
    let Listed {
        home,
        numbers: values,
        unit,
        ..
    } = number_list(&mut pieces)?;
    // "coins of just four values: ...": a count beside the list is of it.
    for (value, _) in pieces.get_mut(home)?.counts() {
        if value != values.len() {
            return None;
        }
    }
    let (owed, _) = single(&mut pieces, unit)?;
    let amount: usize = owed.get(2)?.parse().ok()?;
    let near = |group: usize| {
        owed.get(group).is_some_and(|word| {
            ["exactly", "precisely"].contains(&word.trim().to_ascii_lowercase().as_str())
        })
    };
    // Without "exactly" or "no change" overpaying might be meant.
    let mut exact = near(1) || near(4);
    if owed.get(1).is_some() && !near(1) {
        return None;
    }
    let (mut fewest, mut which, mut answer) = (0, None, None);
    for piece in pieces.iter_mut() {
        if let Some(found) = reply(piece, &["coins"]) {
            once(&mut answer, found)?;
            continue;
        }
        exact |= piece.eat_all(re!(
            r"\bno change(?: is| can be| will be| may be)?(?: given| available| offered| returned| possible| due)?\b|\bwithout (?:any )?change\b|\bexact (?:amount|sum|money|fare|payment)\b|\bexactly\b|\bprecisely\b"
        )) > 0;
        fewest += piece.eat_all(re!(
            r"\b(?:the )?(?:fewest|smallest|least|minimum|lowest|minimal)(?: possible)?(?: number of)? coins(?: possible)?\b|\bas few coins as (?:possible|can be|you can|one can)\b|\bas few as possible\b"
        ));
        piece.eat_all(re!(
            r"\bany number of (?:each|every|any)(?: coin| kind| type| value| denomination)?\b|\bas many (?:coins )?(?:of (?:each|any) (?:kind|value|type|coin) )?as (?:needed|you like|required|necessary|wanted)\b|\bunlimited (?:supply|numbers?|quantities)\b"
        ));
        // What is asked for: the coins themselves or how many there are.
        let named = piece.eat(re!(
            r"\b(?:which|what) (?:coins|(?:set|combination|selection|collection) of coins)\b"
        )) || piece.eat(re!(
            r"^(?:list|name|give|state|identify|find|show) (?:the|those) coins(?: used| needed| paid| handed over)?$"
        ));
        let numbered = !named
            && (piece.eat(re!(r"\bhow many coins\b"))
                || (piece.question && piece.eat(re!(r"\bwhat(?:'s| is| will be)\b"))));
        if named || numbered {
            once(&mut which, named)?;
        }
    }
    const ALLOW: &[&str] = &[
        "only", "must", "can", "may", "all", "each", "needed", "required", "should",
    ];
    if !exact || fewest != 1 || pieces.iter().any(|piece| !piece.clean(ALLOW)) {
        return None;
    }
    let mut sorted = values;
    sorted.sort_unstable();
    let (fewest, chosen) = change(&sorted, amount)?;
    match (which?, answer, order) {
        (false, Some(Reply::Digits), None) => Some(fewest.to_string()),
        (true, None, Some(largest_first)) => {
            let mut chosen = chosen?;
            chosen.sort_unstable();
            if largest_first {
                chosen.reverse();
            }
            serde_json::to_string(&chosen).ok()
        }
        _ => None,
    }
}

/// The greatest total worth within the limit, and the goods that reach it
/// when exactly one selection does.
fn fill(goods: &[Good], limit: usize) -> Option<(u64, Option<Vec<usize>>)> {
    if limit == 0 || limit > MAX_LIMIT || goods.iter().any(|g| g.weight == 0 || g.worth == 0) {
        return None;
    }
    // rows[i][w]: best worth of a selection from the first i goods that
    // weighs exactly w, with how many selections reach it (capped at two).
    let mut rows: Vec<Vec<Option<(u64, u8)>>> = Vec::with_capacity(goods.len() + 1);
    let mut first = vec![None; limit + 1];
    *first.first_mut()? = Some((0, 1));
    rows.push(first);
    for good in goods {
        let before = rows.last()?;
        let mut row = before.clone();
        for weight in good.weight..=limit {
            let Some((worth, ways)) = before.get(weight - good.weight).copied().flatten() else {
                continue;
            };
            let with = (worth.checked_add(good.worth)?, ways);
            let slot = row.get_mut(weight)?;
            *slot = match *slot {
                Some((old, _)) if old > with.0 => continue,
                Some((old, other)) if old == with.0 => {
                    Some((old, other.saturating_add(ways).min(2)))
                }
                _ => Some(with),
            };
        }
        rows.push(row);
    }
    let last = rows.last()?;
    let best = last.iter().flatten().map(|(worth, _)| *worth).max()?;
    let mut tops = last.iter().enumerate().filter_map(|(weight, cell)| {
        cell.filter(|(worth, _)| *worth == best)
            .map(|c| (weight, c.1))
    });
    let (mut weight, ways) = tops.next()?;
    if ways != 1 || tops.next().is_some() {
        return Some((best, None));
    }
    // A single best selection leaves no ties when walking back.
    let mut chosen = Vec::new();
    for (at, good) in goods.iter().enumerate().rev() {
        let here = rows.get(at + 1)?.get(weight).copied().flatten()?;
        let without = rows.get(at)?.get(weight).copied().flatten();
        if without.is_none_or(|(worth, _)| worth != here.0) {
            chosen.push(at);
            weight = weight.checked_sub(good.weight)?;
        }
    }
    (weight == 0).then_some((best, Some(chosen)))
}

struct Good {
    name: String,
    weight: usize,
    worth: u64,
}

// The goods after the colon: "stove, 4 kg, worth 19 credits; tent, 7 kg,
// worth 31" or "tent (4 kg, value 12), stove (3 kg, value 9)". An entry
// has a name and two numbers, and the weight is the number that carries
// the unit of the limit.
fn stock(list: &str, unit: &str) -> Option<Vec<Good>> {
    const FILL: [&str; 24] = [
        "a", "an", "the", "and", "worth", "value", "valued", "at", "weighs", "weighing", "weight",
        "of", "is", "with", "selling", "for", "which", "that", "it", "its", "has", "mass",
        "weighing", "but",
    ];
    // Entries end at semicolons; without them, at the comma or "and"
    // after the second number.
    let mut groups: Vec<String> = Vec::new();
    for hard in list.split(';') {
        let mut group = String::new();
        for soft in hard.split(", ").flat_map(|part| part.split(" and ")) {
            let numbers = |text: &str| re!(r"\b\d+\b").find_iter(text).count();
            if numbers(&group) >= 2 && !group.is_empty() {
                groups.push(std::mem::take(&mut group));
            }
            group.push(' ');
            group.push_str(soft);
            if numbers(&group) > 2 {
                return None;
            }
        }
        groups.push(group);
    }
    let mut goods: Vec<Good> = Vec::new();
    let mut worth_units: Vec<String> = Vec::new();
    for group in groups {
        let measures: Vec<(u64, Option<&str>)> = re!(r"\b(\d{1,6})\b[ -]?([a-z]+)?")
            .captures_iter(&group)
            .filter_map(|found| {
                Some((
                    found.get(1)?.as_str().parse().ok()?,
                    found.get(2).map(|word| word.as_str()),
                ))
            })
            .collect();
        let [first, second] = measures.as_slice() else {
            return None;
        };
        let weighs = |measure: &(u64, Option<&str>)| {
            measure
                .1
                .is_some_and(|word| same_noun(&word.to_ascii_lowercase(), unit))
        };
        let (weight, worth) = match (weighs(first), weighs(second)) {
            (true, false) => (first, second),
            (false, true) => (second, first),
            _ => return None,
        };
        let worth_unit = worth
            .1
            .map(str::to_ascii_lowercase)
            .filter(|word| !FILL.contains(&word.as_str()));
        // What is left besides numbers, units and filler is the name.
        let mut name: Vec<&str> = Vec::new();
        let mut closed = false;
        for word in group.split(|c: char| !c.is_ascii_alphanumeric() && c != '\'') {
            let low = word.to_ascii_lowercase();
            let other = low.is_empty()
                || low.bytes().all(|b| b.is_ascii_digit())
                || FILL.contains(&low.as_str())
                || same_noun(&low, unit)
                || worth_unit.as_deref() == Some(low.as_str());
            match (other, name.is_empty()) {
                (true, false) => closed = true,
                (true, true) => {}
                (false, _) if closed || ruled(&low) || name.len() >= 3 => return None,
                (false, _) => name.push(word),
            }
        }
        if name.is_empty() || goods.len() >= MAX_GOODS {
            return None;
        }
        worth_units.extend(worth_unit);
        goods.push(Good {
            name: name.join(" "),
            weight: usize::try_from(weight.0).ok()?,
            worth: worth.0,
        });
    }
    let alike = worth_units
        .iter()
        .all(|other| worth_units.first() == Some(other));
    alike.then_some(goods)
}

pub(super) fn knapsack(sentences: &[Sentence]) -> Option<String> {
    let mut pieces = Piece::all(sentences, LOADING);
    // The goods stand after a colon; the limit is the one measure elsewhere.
    let home = pieces.iter().position(|piece| {
        piece
            .low()
            .split_once(": ")
            .is_some_and(|(_, list)| re!(r"\d+[^\d]+\d+[^\d]+\d+[^\d]+\d+").is_match(list))
    })?;
    let mut limit = None;
    for (at, piece) in pieces.iter_mut().enumerate() {
        if at != home {
            for taken in piece.take_where(measure(), |_| true) {
                once(&mut limit, taken)?;
            }
        }
    }
    let limit = limit?;
    let unit = limit.get(3)?.to_ascii_lowercase();
    let capped = firm(limit.get(1))
        && limit.get(1).is_none_or(|cue| {
            let cue = cue.to_ascii_lowercase();
            !cue.starts_with("exactly") && !cue.starts_with("precisely")
        });
    let room: usize = limit.get(2)?.parse().ok()?;
    let piece = pieces.get_mut(home)?;
    let start = piece.low().find(": ")? + 2;
    let end = piece.low().len();
    let goods = stock(piece.original(start..end), &unit)?;
    piece.cross(start..end);
    let names: Vec<String> = goods.iter().map(|good| good.name.clone()).collect();
    let (mut whole, mut answer, mut listed) = (false, None, false);
    let (mut best, mut which, mut heads) = (0, None, 0);
    let mut nouns: Vec<String> = Vec::new();
    for pass in [false, true] {
        for piece in pieces.iter_mut() {
            if instructs(piece) != pass {
                continue;
            }
            if pass {
                // A JSON array of the chosen names in alphabetical order.
                if piece.has(re!(r"\bjson (?:array|list)\b"))
                    && piece.has(re!(r"\bnames?\b"))
                    && piece.eat(re!(
                        r"\b(?:in |into |by )?alphabetical(?:ly)?(?: order)?\b|\bsorted alphabetically\b|\balphabetically\b"
                    ))
                {
                    eat_bare(piece);
                    const WORDS: &[&str] = &[
                        "names", "name", "chosen", "selected", "taken", "picked", "loaded",
                        "their", "strings", "items", "ones", "carried", "packed", "included",
                    ];
                    let own: Vec<&str> = nouns.iter().map(String::as_str).collect();
                    if listed || !piece.within(&[ARRAY_WORDS, WORDS, &own]) {
                        return None;
                    }
                    listed = true;
                    piece.cross_all();
                } else if let Some(found) = reply(piece, &[]) {
                    once(&mut answer, found)?;
                }
                continue;
            }
            whole |= kept_whole(piece);
            // What is asked for: the selection worth the most.
            best += piece.eat_all(re!(
                r"\b(?:the )?(?:greatest|highest|largest|maximum|most|biggest|best)(?: possible)?(?: total| combined| overall)? (?:worth|value)\b|\b(?:is |are |be )?worth (?:the )?most(?: in total| overall| altogether)?\b|\b(?:the )?most valuable\b|\bmaximi[sz]es? (?:the )?(?:total )?(?:worth|value)\b"
            ));
            if let Some(found) = piece.take(re!(
                r"\bwhich (?:(?:set|selection|choice|combination|group|collection|subset|bundle|mix) of )?([a-z]+)\b"
            )) {
                let noun = found.get(1)?.to_ascii_lowercase();
                nouns.push(noun.clone());
                nouns.push(noun.trim_end_matches('s').to_string());
                once(&mut which, true)?;
            }
            heads += piece.eat_all(re!(r"\bwhat(?:'s| is| will be)\b|\bhow much\b"));
            piece.eat_all(re!(
                r"\b(?:without|while not|and not|not) (?:the [a-z]+ |it |its weight )?(?:exceeding|going over|breaking|passing|overloading|going beyond|being over)\b|\b(?:while |and |yet )?(?:staying|keeping|remaining|fitting|stays|keeps|fits|stay|keep|fit) (?:within|under|inside)\b|\b(?:the|that|its|this|[a-z]+'s) (?:weight |load |carrying |size )?(?:limit|capacity|allowance|maximum)\b|\bin total\b|\btotal\b"
            ));
            for (value, after) in piece.counts() {
                if value != goods.len() {
                    return None;
                }
                nouns.extend(after.into_iter().take(1));
            }
        }
    }
    const ALLOW: &[&str] = &[
        "can", "must", "each", "every", "all", "only", "may", "either", "that", "which", "should",
    ];
    let named_once = names.iter().enumerate().all(|(at, name)| {
        names
            .iter()
            .skip(at + 1)
            .all(|other| !other.eq_ignore_ascii_case(name))
    });
    let quoted = pieces.iter().any(|piece| {
        piece
            .words()
            .iter()
            .any(|(_, word)| names.iter().any(|name| name.eq_ignore_ascii_case(word)))
    });
    if !capped
        || !whole
        || best != 1
        || !named_once
        || quoted
        || pieces.iter().any(|piece| !piece.clean(ALLOW))
    {
        return None;
    }
    let (most, chosen) = fill(&goods, room)?;
    match (which, answer, listed) {
        (None, Some(Reply::Digits), false) if heads == 1 => Some(most.to_string()),
        (Some(true), None, true) if heads == 0 => {
            let mut chosen: Vec<&str> = chosen?
                .into_iter()
                .filter_map(|at| goods.get(at).map(|good| good.name.as_str()))
                .collect();
            if chosen.is_empty() {
                return None;
            }
            chosen.sort_by_key(|name| name.to_ascii_lowercase());
            serde_json::to_string(&chosen).ok()
        }
        _ => None,
    }
}
