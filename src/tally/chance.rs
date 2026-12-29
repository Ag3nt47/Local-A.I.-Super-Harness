//! Drawing from a container of things that differ by one attribute, such as
//! coloured marbles: the exact chance of an event over every ordered draw.
use super::cond::Cmp;
use super::text::{cap, cut, loaded, ordinal, small};

/// More ordered draws than this would take too long to walk through.
pub(super) const WALKS: u64 = 100_000;

/// What can be asked about the kinds seen in one draw.
pub(super) enum Event {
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
    pub(super) fn holds(&self, draw: &[usize], kinds: usize) -> bool {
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

    pub(super) fn ordered(&self) -> bool {
        match self {
            Event::At(..) => true,
            Event::All(parts) => parts.iter().any(Event::ordered),
            _ => false,
        }
    }
}

/// The container's contents and the draw, as read from the question.
pub(super) struct Urn<'a> {
    pub(super) kinds: Vec<&'a str>,
    pub(super) counts: Vec<u64>,
    /// The noun for the things drawn, in the plural.
    pub(super) noun: &'a str,
    pub(super) drawn: usize,
    pub(super) replaced: bool,
    /// Drawn in one go, so there is no first or last.
    pub(super) together: bool,
}

pub(super) fn singular(noun: &str) -> &str {
    noun.strip_suffix('s').unwrap_or(noun)
}

/// "4 red, 5 blue and 3 green marbles", "4 green tokens and 6 yellow
/// tokens" or "4 are red and 6 are yellow". The noun may be missing.
pub(super) fn contents(list: &str) -> Option<(Vec<&str>, Vec<u64>, &str)> {
    let (mut kinds, mut counts, mut noun) = (Vec::new(), Vec::new(), "");
    let entries = list
        .split(", ")
        .flat_map(|part| part.split(" and "))
        .map(|part| part.trim_start_matches("and "));
    for entry in entries {
        let found =
            re!("^(", num!(), r") (?:(?:are|is) )?([a-z]+)(?: ([a-z]+))?$").captures(entry)?;
        let count = u64::try_from(small(cap(&found, 1))?).ok()?;
        let named = cap(&found, 3);
        if !(named.is_empty() || noun.is_empty() || singular(noun) == singular(named)) {
            return None;
        }
        if !named.is_empty() && (named.ends_with('s') || noun.is_empty()) {
            noun = named;
        }
        let kind = cap(&found, 2);
        if count == 0 || kinds.contains(&kind) || loaded(kind) || loaded(named) {
            return None;
        }
        kinds.push(kind);
        counts.push(count);
    }
    (2..=6)
        .contains(&kinds.len())
        .then_some((kinds, counts, noun))
}

/// Take the phrases that say how the draw is made out of the text.
pub(super) fn manner(text: &mut String, urn: &mut Urn) -> Option<()> {
    let (mut kept, mut back) = (false, false);
    let pattern = re!(
        r"(?:,? and )?\b(?:(without replacement|with no replacement|no replacement",
        r"|without (?:putting|placing|returning) (?:any of them|any|them|it|each|either)(?: back)?",
        r"|without being (?:replaced|put back|returned)|not replaced",
        r"|none (?:is|are) (?:put back|replaced|returned)",
        r"|(?:(?:it|they|these|the first) )?(?:is|are) not (?:put back|replaced|returned)",
        r"|(?:does|do) not (?:put|place|return|replace) (?:any of them|any|them|it)(?: back)?)",
        r"|(together|at once|simultaneously|at the same time|in one go|in a single handful)",
        r"|(with replacement)|(?:uniformly )?at random|randomly|one after another",
        r"|one after the other|one at a time|one by one|in succession|in turn|successively)\b"
    );
    for _ in 0..8 {
        let Some([apart, together, returned]) = cut(text, pattern, |found| {
            Some([1, 2, 3].map(|group| found.get(group).is_some()))
        }) else {
            break;
        };
        kept |= apart || together;
        urn.together |= together;
        back |= returned;
    }
    urn.replaced = back;
    // One draw is the same with or without replacement; otherwise the
    // question has to say which it is.
    (kept != back || (urn.drawn == 1 && !kept)).then_some(())
}

/// Replace the noun and the attribute word with fixed tokens so the event
/// patterns need not know them: "@" for the thing, "kind" for the
/// attribute. Other ways of saying "exactly", "different", "drawn" and
/// "appear" are folded into those words.
pub(super) fn canon(text: &str, noun: &str) -> String {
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
                "colour" | "color" | "type" | "sort" | "flavour" | "flavor" | "shade" | "hue"
                | "variety" => "kind",
                "colours" | "colors" | "types" | "sorts" | "flavours" | "flavors" | "shades"
                | "hues" | "varieties" => "kinds",
                "picked" | "chosen" | "taken" | "selected" | "removed" | "pulled" | "withdrawn" => {
                    "drawn"
                }
                "precisely" | "just" => "exactly",
                "distinct" => "different",
                "amongst" | "between" => "among",
                _ => bare,
            }
        };
        format!("{token}{mark}")
    });
    let text = words.collect::<Vec<_>>().join(" ");
    let text =
        re!(r"\b(?:shows? up|turns? up|occurs?|(?:is|are) (?:present|represented|seen|found))\b")
            .replace_all(&text, "appear");
    re!(r"\bappears\b")
        .replace_all(&text, "appear")
        .into_owned()
}

/// "among the three marbles drawn", "between them", "in total". One group:
/// the stated number of things drawn.
macro_rules! tail {
    () => {
        concat!(
            r"(?: among (?:the |those |these |her |his |their |my |your )?(?:(",
            num!(),
            r") )?(?:@s|them)(?: drawn)?| in the draw| in total| altogether| overall)?"
        )
    };
}

fn amount(word: &str) -> Cmp {
    match word {
        "at least" => Cmp::Ge,
        "at most" => Cmp::Le,
        _ => Cmp::Eq,
    }
}

/// "The probability of drawing exactly two red marbles": turn what is
/// drawn into the statement it stands for.
pub(super) fn drawing(text: &str) -> Option<String> {
    let parts = text.split(" and ").map(|part| {
        let part = part.trim_end_matches(',');
        if let Some(found) = re!(
            "^(?:(exactly|at least|at most|only) )?(",
            num!(),
            r") ([a-z]+) @s?$"
        )
        .captures(part)
        {
            let lead = match cap(&found, 1) {
                "" => String::new(),
                word => format!("{word} "),
            };
            return Some(format!("{lead}{} are {}", cap(&found, 2), cap(&found, 3)));
        }
        if let Some(found) = re!(r"^no ([a-z]+) @s?$").captures(part) {
            return Some(format!("none are {}", cap(&found, 1)));
        }
        if let Some(found) = re!(
            r"^(?:@s (?:of|in|with) )?((?:exactly|at least|at most|only) ",
            num!(),
            r" (?:different )?kinds?)$"
        )
        .captures(part)
        {
            return Some(cap(&found, 1).to_string());
        }
        if re!(r"^(?:only )?@s (?:of|in|with) (?:the same|one|a single) kind$").is_match(part) {
            return Some("they are the same kind".to_string());
        }
        None
    });
    Some(parts.collect::<Option<Vec<_>>>()?.join(" and "))
}

/// One event without "and". The flag marks a plain "two are red", which
/// only reads as an exact count when the parts account for every draw.
fn single(text: &str, urn: &Urn) -> Option<(Event, bool)> {
    let kind = |word: &str| urn.kinds.iter().position(|k| *k == word);
    let whole = |word: &str| word.is_empty() || small(word) == Some(urn.drawn);
    if let Some(found) = re!(
        r"^(?:(?:there (?:are|is)|you (?:get|see|have)|we (?:get|see|have)) ",
        r"|(?:(?:the|these|those|her|his|their|my|your|[a-z]+'s) (?:(",
        num!(),
        r") )?(?:drawn )?@s(?: drawn)?|they) (?:shows?|are of|are|have|include|are in|display",
        r"|come in|comes in|consist of|contain|feature|cover|span|represent|belong to) )?",
        r"(exactly|at least|at most|only) (",
        num!(),
        r") (?:of the (?:(",
        num!(),
        r") )?)?(?:different )?kinds?(?: appear| (?:is|are) drawn)?",
        tail!(),
        "$"
    )
    .captures(text)
    {
        let every = cap(&found, 4);
        if !whole(cap(&found, 1))
            || !whole(cap(&found, 5))
            || !(every.is_empty() || small(every) == Some(urn.kinds.len()))
        {
            return None;
        }
        let count = small(cap(&found, 3))?;
        return Some((Event::Kinds(amount(cap(&found, 2)), count), false));
    }
    if let Some(found) = re!(
        r"^(?:all|each of the|every one of the)(?: (",
        num!(),
        r"))? kinds? (?:appear|are drawn)",
        tail!(),
        "$"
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

pub(super) fn event(text: &str, urn: &Urn) -> Option<Event> {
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
pub(super) fn walk(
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
