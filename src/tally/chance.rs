//! Drawing from a container of things that differ by one attribute, such as
//! coloured marbles: the exact chance of an event over every ordered draw.
use super::cond::Cmp;
use super::text::{cap, fraction, ordinal, small, Reply};
use super::Question;

/// More ordered draws than this would take too long to walk through.
const WALKS: u64 = 100_000;

/// What can be asked about the kinds seen in one draw.
enum Event {
    /// How many different kinds turn up.
    Kinds(Cmp, usize),
    /// How many of one kind turn up.
    Count(usize, Cmp, usize),
    /// The largest number sharing a kind.
    Most(Cmp, usize),
    /// The kind at one place in the order of drawing; `true` counts from
    /// the last draw.
    At(usize, bool, usize),
    All(Vec<Event>),
}

impl Event {
    fn holds(&self, draw: &[usize], kinds: usize) -> bool {
        let count = |kind: usize| draw.iter().filter(|k| **k == kind).count();
        match self {
            Event::Kinds(cmp, n) => cmp.of((0..kinds).filter(|k| count(*k) > 0).count(), *n),
            Event::Count(kind, cmp, n) => cmp.of(count(*kind), *n),
            Event::Most(cmp, n) => cmp.of((0..kinds).map(count).max().unwrap_or(0), *n),
            Event::At(place, back, kind) => {
                let at = if *back {
                    draw.len().checked_sub(place + 1)
                } else {
                    Some(*place)
                };
                at.and_then(|at| draw.get(at)) == Some(kind)
            }
            Event::All(parts) => parts.iter().all(|part| part.holds(draw, kinds)),
        }
    }

    fn ordered(&self) -> bool {
        match self {
            Event::At(..) => true,
            Event::All(parts) => parts.iter().any(Event::ordered),
            _ => false,
        }
    }
}

/// The container's contents and the draw, as read from the question.
struct Urn<'a> {
    kinds: Vec<&'a str>,
    counts: Vec<u64>,
    /// The noun for the things drawn, in the plural.
    noun: &'a str,
    drawn: usize,
    replaced: bool,
    /// Drawn in one go, so there is no first or last.
    together: bool,
}

fn singular(noun: &str) -> &str {
    noun.strip_suffix('s').unwrap_or(noun)
}

/// "4 red, 5 blue and 3 green marbles" or "4 green tokens and 6 yellow tokens".
fn contents(list: &str) -> Option<(Vec<&str>, Vec<u64>, &str)> {
    let (mut kinds, mut counts, mut noun) = (Vec::new(), Vec::new(), "");
    let entries: Vec<&str> = list
        .split(", ")
        .flat_map(|part| part.split(" and "))
        .map(|part| part.trim_start_matches("and "))
        .collect();
    for (at, entry) in entries.iter().enumerate() {
        let found = re!("^(", num!(), r") ([a-z]+)(?: ([a-z]+))?$").captures(entry)?;
        let count = u64::try_from(small(cap(&found, 1))?).ok()?;
        let named = cap(&found, 3);
        if named.is_empty() {
            // Only the last entry has to carry the noun.
            if at + 1 == entries.len() {
                return None;
            }
        } else if noun.is_empty() || singular(noun) == singular(named) {
            if named.ends_with('s') || noun.is_empty() {
                noun = named;
            }
        } else {
            return None;
        }
        if count == 0 || kinds.contains(&cap(&found, 2)) {
            return None;
        }
        kinds.push(cap(&found, 2));
        counts.push(count);
    }
    ((2..=6).contains(&kinds.len()) && noun.ends_with('s')).then_some((kinds, counts, noun))
}

/// The manner of drawing: phrases after the verb, in any order.
fn manner(words: &str, urn: &mut Urn) -> Option<()> {
    let mut rest = words.trim();
    let (mut kept, mut back) = (false, false);
    while !rest.is_empty() {
        let found = re!(
            r"^,? ?(?:(without replacement|without putting (?:any|them|it) back)",
            r"|(together|at once|simultaneously|at the same time|in one go)|(with replacement)",
            r"|(?:uniformly )?at random|one after another|one at a time|one by one|in succession",
            r"|in turn|from (?:the|this) [a-z]+)"
        )
        .captures(rest)?;
        kept |= found.get(1).is_some() || found.get(2).is_some();
        urn.together |= found.get(2).is_some();
        back |= found.get(3).is_some();
        rest = rest.get(found.get(0)?.end()..)?.trim_start();
    }
    urn.replaced = back;
    // One draw is the same with or without replacement; otherwise the
    // question has to say which it is.
    (kept != back || (urn.drawn == 1 && !kept)).then_some(())
}

/// Replace the noun and the attribute word with fixed tokens so the event
/// patterns need not know them: "@" for the thing, "kind" for the attribute.
fn canon(text: &str, noun: &str) -> String {
    let words = text.split(' ').map(|word| {
        let (bare, mark) = match word.strip_suffix(',') {
            Some(bare) => (bare, ","),
            None => (word, ""),
        };
        let token = if bare == noun {
            "@s"
        } else if bare == singular(noun) {
            "@"
        } else {
            match bare {
                "colour" | "color" | "type" | "sort" => "kind",
                "colours" | "colors" | "types" | "sorts" => "kinds",
                "picked" | "chosen" | "taken" | "selected" | "removed" | "pulled" => "drawn",
                _ => bare,
            }
        };
        format!("{token}{mark}")
    });
    words.collect::<Vec<_>>().join(" ")
}

fn amount(word: &str) -> Cmp {
    match word {
        "at least" => Cmp::Ge,
        "at most" => Cmp::Le,
        _ => Cmp::Eq,
    }
}

/// One event without "and". The flag marks a plain "two are red", which
/// only reads as an exact count when the parts account for every draw.
fn single(text: &str, urn: &Urn) -> Option<(Event, bool)> {
    let kind = |word: &str| urn.kinds.iter().position(|k| *k == word);
    let whole = |word: &str| word.is_empty() || small(word) == Some(urn.drawn);
    if let Some(found) = re!(
        r"^(?:(?:the (?:(",
        num!(),
        r") )?@s(?: drawn)?|they) (?:shows?|are of|have|include|are in) )?",
        r"(exactly|at least|at most|only|precisely) (",
        num!(),
        r") (?:of the (?:",
        num!(),
        r" )?)?(?:different |distinct )?kinds?",
        r"(?: (?:appears?|shows? up|turns? up|(?:is|are) (?:present|represented|drawn|seen|found)))?",
        r"(?: among (?:the |those )?(?:(",
        num!(),
        r") )?(?:@s|them)(?: drawn)?| in the draw)?$"
    )
    .captures(text)
    {
        if !whole(cap(&found, 1)) || !whole(cap(&found, 4)) {
            return None;
        }
        let count = small(cap(&found, 3))?;
        return Some((Event::Kinds(amount(cap(&found, 2)), count), false));
    }
    if let Some(found) = re!(
        r"^(?:all|each of the|every one of the)(?: (",
        num!(),
        r"))? kinds? (?:appears?|shows? up|turns? up",
        r"|(?:is|are) (?:present|represented|drawn|seen|found))",
        r"(?: among (?:the |those )?(?:(",
        num!(),
        r") )?(?:@s|them)(?: drawn)?| in the draw)?$"
    )
    .captures(text)
    {
        let every = cap(&found, 1);
        if !(every.is_empty() || small(every) == Some(urn.kinds.len())) || !whole(cap(&found, 2)) {
            return None;
        }
        return Some((Event::Kinds(Cmp::Eq, urn.kinds.len()), false));
    }
    if let Some(found) = re!(
        r"^(?:(?:all|both)(?: (",
        num!(),
        r"))?(?: of them| of the @s| @s)?(?: drawn)?|they|the (?:(",
        num!(),
        r") )?@s(?: drawn)?) (?:are|have|show) (?:all |both )?(?:of )?",
        r"(?:(the same kind)|different kinds)$",
        r"|^(?:no two(?: of them| @s| of the @s)?(?: drawn)? (?:are|have|share) (?:of )?the same kind",
        r"|(?:exactly )?one(?: @)? of each kind is drawn",
        r"|there is (?:exactly )?one(?: @)? of each kind)$"
    )
    .captures(text)
    {
        if !whole(cap(&found, 1)) || !whole(cap(&found, 2)) {
            return None;
        }
        if text.contains("both") && urn.drawn != 2 {
            return None;
        }
        let each = text.contains("of each kind");
        if each && urn.drawn != urn.kinds.len() {
            return None;
        }
        let wanted = if found.get(3).is_some() { 1 } else { urn.drawn };
        return Some((Event::Kinds(Cmp::Eq, wanted), false));
    }
    if let Some(found) = re!(
        r"^(?:(all|both)(?: (",
        num!(),
        r"))?(?: of them| of the @s| @s)?(?: drawn)? (?:are|is) ([a-z]+)",
        r"|(?:they|the (?:(",
        num!(),
        r") )?@s(?: drawn)?) are (all|both) ([a-z]+))$"
    )
    .captures(text)
    {
        let (word, count, name) = if found.get(1).is_some() {
            (1, 2, 3)
        } else {
            (5, 4, 6)
        };
        if !whole(cap(&found, count)) || (cap(&found, word) == "both" && urn.drawn != 2) {
            return None;
        }
        let all = Event::Count(kind(cap(&found, name))?, Cmp::Eq, urn.drawn);
        return Some((all, false));
    }
    if let Some(found) = re!(
        r"^(?:(exactly|at least|at most|only|precisely) )?(",
        num!(),
        r")(?: of them| of the @s| @s?)?(?: drawn)? (?:is|are) ([a-z]+)$",
        r"|^(?:(exactly|at least|at most|only|precisely) )?(",
        num!(),
        r") ([a-z]+) @s? (?:is|are) drawn$"
    )
    .captures(text)
    {
        let (word, count, name) = if found.get(2).is_some() {
            (1, 2, 3)
        } else {
            (4, 5, 6)
        };
        let (word, count) = (cap(&found, word), small(cap(&found, count))?);
        let counted = Event::Count(kind(cap(&found, name))?, amount(word), count);
        return Some((counted, word.is_empty()));
    }
    if let Some(found) = re!(
        r"^(none|neither)(?: of them| of the @s| @)?(?: drawn)? (?:is|are) ([a-z]+)$",
        r"|^no ([a-z]+) @s? (?:is|are) drawn$"
    )
    .captures(text)
    {
        if cap(&found, 1) == "neither" && urn.drawn != 2 {
            return None;
        }
        let name = found.get(2).or(found.get(3))?.as_str();
        return Some((Event::Count(kind(name)?, Cmp::Eq, 0), false));
    }
    if let Some(found) = re!(
        r"^(at least|exactly) (",
        num!(),
        r")(?: of them| of the @s| @s)?(?: drawn)? (?:are|have|share) (?:of )?the same kind$"
    )
    .captures(text)
    {
        let count = small(cap(&found, 2))?;
        // "Exactly two the same" only has one reading among three draws.
        if count < 2 || (cap(&found, 1) == "exactly" && urn.drawn != 3) {
            return None;
        }
        return Some((Event::Most(amount(cap(&found, 1)), count), false));
    }
    let found =
        re!(r"^the (first|second|third|fourth|fifth|sixth|last)(?: @)?(?: drawn)? is ([a-z]+)$")
            .captures(text)?;
    let name = kind(cap(&found, 2))?;
    let placed = match cap(&found, 1) {
        "last" => Event::At(0, true, name),
        place => Event::At(ordinal(place)?.checked_sub(1)?, false, name),
    };
    Some((placed, false))
}

fn event(text: &str, urn: &Urn) -> Option<Event> {
    let text = canon(text, urn.noun);
    let parts = match single(&text, urn) {
        Some(one) => vec![one],
        None => text
            .split(" and ")
            .map(|part| single(part.trim_end_matches(','), urn))
            .collect::<Option<Vec<_>>>()?,
    };
    if parts.len() > 6 {
        return None;
    }
    if parts.iter().any(|(_, bare)| *bare) {
        // Plain counts must be of different kinds and cover the whole draw.
        let mut seen = Vec::new();
        let mut total = 0;
        for (part, _) in &parts {
            let Event::Count(kind, Cmp::Eq, n) = part else {
                return None;
            };
            if seen.contains(kind) {
                return None;
            }
            seen.push(*kind);
            total += n;
        }
        if total != urn.drawn {
            return None;
        }
    }
    Some(Event::All(
        parts.into_iter().map(|(part, _)| part).collect(),
    ))
}

/// Walk every ordered draw, weighting each by the number of ways it arises.
fn walk(
    urn: &Urn,
    left: &mut Vec<u64>,
    draw: &mut Vec<usize>,
    weight: u128,
    tally: &mut dyn FnMut(&[usize], u128) -> Option<()>,
) -> Option<()> {
    if draw.len() == urn.drawn {
        return tally(draw, weight);
    }
    for kind in 0..left.len() {
        let ways = *left.get(kind)?;
        if ways == 0 {
            continue;
        }
        if !urn.replaced {
            *left.get_mut(kind)? -= 1;
        }
        draw.push(kind);
        let done = walk(
            urn,
            left,
            draw,
            weight.checked_mul(u128::from(ways))?,
            tally,
        );
        draw.pop();
        if !urn.replaced {
            *left.get_mut(kind)? += 1;
        }
        done?;
    }
    Some(())
}

pub(super) fn solve(question: &Question) -> Option<String> {
    let (ask, setup) = question.low.split_last()?;
    if !(ask.contains("probability") || ask.contains("chance"))
        || question.reply != Some(Reply::Fraction)
    {
        return None;
    }
    // The contents and the draw come as two sentences or as one that
    // starts "From a bag holding ...".
    let (list, draws) = match setup {
        [holds, draws] => {
            let found = re!(
                r"^(?:a|an|the|my|one) [a-z]+ (?:holds|contains|has) (.+?)",
                r"(?: and nothing else| only)?$",
                r"|^there are (.+) in (?:a|an|the|my) [a-z]+$",
                r"|^in (?:a|an|the|my) [a-z]+,? there are (.+)$"
            )
            .captures(holds)?;
            let list = found.get(1).or(found.get(2)).or(found.get(3))?;
            (list.as_str(), draws.as_str())
        }
        [joined] => {
            let found = re!(
                r"^from (?:a|an|the|my) [a-z]+ (?:holding|containing|of|with|that holds",
                r"|that contains|which holds|which contains) (.+?), (",
                num!(),
                r" (?:of the )?[a-z]+ (?:are|is|will be|were|was) .+)$"
            )
            .captures(joined)?;
            (found.get(1)?.as_str(), found.get(2)?.as_str())
        }
        _ => return None,
    };
    let (kinds, counts, noun) = contents(list)?;
    let mut urn = Urn {
        kinds,
        counts,
        noun,
        drawn: 0,
        replaced: false,
        together: false,
    };
    let found = re!(
        "^(?:(",
        num!(),
        r") (?:of the )?([a-z]+) (?:are|is|will be|were|was) (?:then )?",
        r"(?:drawn|taken|picked|chosen|selected|removed|pulled)(?: out)?",
        r"|(?:i|you|we|she|he|someone|[a-z]+) (?:draws?|takes?|picks?|pulls?|selects?|removes?)",
        r"(?: out)? (",
        num!(),
        r") (?:of the )?([a-z]+))( .+)?$"
    )
    .captures(draws)?;
    let (count, named) = if found.get(1).is_some() {
        (1, 2)
    } else {
        (3, 4)
    };
    urn.drawn = small(cap(&found, count))?;
    if singular(cap(&found, named)) != singular(urn.noun) || !(1..=6).contains(&urn.drawn) {
        return None;
    }
    manner(cap(&found, 5), &mut urn)?;
    let total: u64 = urn.counts.iter().sum();
    let walks = u64::try_from(urn.kinds.len())
        .ok()?
        .checked_pow(u32::try_from(urn.drawn).ok()?)?;
    if walks > WALKS || (!urn.replaced && u64::try_from(urn.drawn).ok()? > total) {
        return None;
    }
    let found = re!(
        r"^(?:given that (.+?), )?(?:what is|what's|find|calculate|determine|work out) ",
        r"the (?:probability|chance) that (.+?)(?:,? given that (.+))?$"
    )
    .captures(ask)?;
    let wanted = event(cap(&found, 2), &urn)?;
    let given = match (found.get(1), found.get(3)) {
        (Some(_), Some(_)) => return None,
        (Some(text), None) | (None, Some(text)) => Some(event(text.as_str(), &urn)?),
        (None, None) => None,
    };
    let ordered = wanted.ordered() || given.as_ref().is_some_and(Event::ordered);
    if ordered && urn.together {
        return None;
    }
    let (mut hits, mut base) = (0u128, 0u128);
    let kinds = urn.kinds.len();
    let mut left = urn.counts.clone();
    walk(&urn, &mut left, &mut Vec::new(), 1, &mut |draw, weight| {
        if given.as_ref().is_none_or(|g| g.holds(draw, kinds)) {
            base = base.checked_add(weight)?;
            if wanted.holds(draw, kinds) {
                hits = hits.checked_add(weight)?;
            }
        }
        Some(())
    })?;
    fraction(hits, base)
}
