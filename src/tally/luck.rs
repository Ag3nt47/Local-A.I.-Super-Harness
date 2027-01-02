//! Chances read loosely: a draw from counted kinds and a roll of fair dice.
//! The numbers are given their parts by the words next to them (a verb of
//! taking, a word for adding, "sided"), the event by its own few words, and
//! everything left over has to be harmless.
use super::chance::{walk, Event, Urn, WALKS};
use super::cond::Cmp;
use super::scan::{risky, Scan};
use super::text::{fraction, Reply};

pub(super) const ASKS: &[&str] = &[
    "probability",
    "chance",
    "chances",
    "likelihood",
    "likely",
    "probable",
];

/// How a count is meant: "exactly 2", "at least 2".
pub(super) fn amount(scan: &Scan, at: usize) -> Option<Cmp> {
    if at >= 2 && scan.seq(at - 2, &["at", "least"]) {
        Some(Cmp::Ge)
    } else if at >= 2 && scan.seq(at - 2, &["at", "most"]) {
        Some(Cmp::Le)
    } else if at >= 1 && scan.is(at - 1, &["exactly", "precisely", "just", "only"]) {
        Some(Cmp::Eq)
    } else {
        None
    }
}

/// A word without its plural ending.
fn one(word: &str) -> &str {
    word.strip_suffix('s').unwrap_or(word)
}

/// "Shows" said of what is seen, not as a request to show working.
pub(super) fn shows(scan: &Scan, at: usize) -> bool {
    let inside = at > 0 && scan.sent(at - 1) == scan.sent(at) && scan.low(at - 1) != "please";
    #[rustfmt::skip]
    let work = ["your", "all", "how", "that", "me", "working", "work", "steps", "every", "each", "why"];
    scan.is(at, &["show", "shows", "showing", "shown", "showed"])
        && inside
        && !scan.is(at + 1, &work)
}

/// A verb of taking things out, in any form.
fn takes(word: &str) -> bool {
    #[rustfmt::skip]
    const STEMS: &[&str] = &[
        "draw", "drew", "take", "taking", "took", "pick", "pull", "grab", "select", "remov",
        "choos", "chose", "steal", "stole", "withdr", "pluck", "snatch",
    ];
    !word.starts_with("drawer") && STEMS.iter().any(|stem| word.starts_with(stem))
}

/// Whether someone picks what they like instead of drawing at random.
pub(super) fn chosen(scan: &Scan) -> bool {
    let random = scan.has(&["random", "randomly", "blindly", "blindfolded"])
        || scan.find(&["without", "looking"]).is_some();
    let likes = [
        "like", "likes", "liked", "want", "wants", "wanted", "wish", "wishes", "needs", "loves",
        "best",
    ];
    let picks = |at: usize| {
        let low = scan.low(at);
        low.starts_with("choos") || low.starts_with("chose") && low != "chosen"
    };
    (0..scan.toks.len())
        .any(|at| !scan.asking(scan.sent(at)) && (scan.is(at, &likes) || (!random && picks(at))))
}

/// The kinds with their counts, and what the things are called: the numbers
/// that are neither the draw nor the event, perhaps with their total.
fn contents(
    scan: &mut Scan,
    drawn_at: usize,
    drawn: usize,
) -> Option<(Vec<String>, Vec<u64>, Vec<String>)> {
    let mut contents: Vec<usize> = Vec::new();
    // What the things are called: the word after the number drawn, or a
    // word that follows every other number.
    let follows = |word: &str, at: usize| {
        (at + 1..at + 4).any(|i| scan.low(i) == word && scan.sent(i) == scan.sent(at))
    };
    let others: Vec<usize> = (0..scan.toks.len())
        .filter(|at| scan.num(*at).is_some())
        .collect();
    let mut items = vec![one(scan.low(drawn_at + 1)).to_string()];
    if let Some(first) = others.first() {
        for at in first + 1..first + 4 {
            let word = scan.low(at).to_string();
            if word.len() > 2 && others.iter().all(|other| follows(&word, *other)) {
                items.push(one(&word).to_string());
            }
        }
    }
    let item = |scan: &Scan, i: usize| {
        items
            .iter()
            .any(|item| item.len() > 2 && item == one(scan.low(i)))
    };
    for at in 0..scan.toks.len() {
        let Some(value) = scan.num(at) else {
            continue;
        };
        // "The three marbles drawn", "among the three": the draw again.
        // A count of a kind never stands like that.
        let owner = at > 0
            && scan
                .toks
                .get(at - 1)
                .is_some_and(|tok| tok.raw.ends_with("'s"));
        #[rustfmt::skip]
        let the = owner || (at > 0 && scan.is(at - 1, &["the", "these", "those", "all", "my", "your", "her", "his", "their"]));
        let next = scan.toks.get(at + 1);
        let stands = next.is_none_or(|tok| {
            tok.mark
                || takes(&tok.low)
                || matches!(tok.low.as_str(), "are" | "show" | "have" | "were" | "turn")
        }) || item(scan, at + 1);
        if usize::try_from(value) == Ok(drawn) && at != drawn_at && the && stands {
            scan.take(at);
        } else {
            contents.push(at);
        }
    }
    let value = |at: &usize| scan.toks.get(*at).and_then(|tok| tok.num);

    let sum: u64 = contents.iter().filter_map(value).sum();
    if contents.len() >= 3 {
        // A number that is the sum of the others may be the total, if it
        // counts the things themselves or is called a total; said of a
        // kind it is a count that happens to match.
        let doubles = |at: &usize| value(at).is_some_and(|v| v.checked_mul(2) == Some(sum));
        if let Some(total) = contents.iter().position(doubles) {
            let at = *contents.get(total)?;
            let (start, end) = (scan.back(at), scan.fore(at));
            let called = (start..end).any(|i| {
                scan.is(i, &["total", "altogether", "overall"]) || scan.seq(i, &["in", "all"])
            });
            // Where the things are named after a count, if they are.
            let things = |at: usize| {
                (at + 1..at + 4)
                    .take_while(|i| {
                        scan.toks
                            .get(*i)
                            .is_some_and(|tok| !tok.mark && tok.num.is_none())
                    })
                    .find(|i| item(scan, *i))
            };
            let noun = things(at);
            let kind = noun.is_some_and(|i| scan.is(i + 1, &["are", "is", "were"]));
            // "8 counters", or "14 loose socks:" opening the list.
            let direct = noun == Some(at + 1) && !kind;
            let opens = total == 0 && noun.is_some_and(|i| scan.is(i + 1, &[":", "("]));
            if called || direct || opens {
                contents.remove(total);
                scan.take(at);
            } else if noun.is_some() && !contents.iter().all(|other| things(*other).is_some()) {
                // "8 green counters, 3 orange, 5 pink" reads both ways.
                return None;
            }
        }
    }
    // "15 chocolates in a box: 6 milk, 4 caramel and 5 truffle", where no
    // other word tells what the things are called: the first number counts
    // them all if a colon opens the list after it, or if its name alone is a
    // plural. It is left out if it is the sum, and otherwise nothing is sure.
    if let Some((first, rest)) = contents.split_first().filter(|(_, rest)| !rest.is_empty()) {
        let plural = |word: &str| word.len() > 3 && word.ends_with('s') && !word.ends_with("ss");
        let stop = rest.first().copied().unwrap_or(*first);
        let named = first + 1..stop;
        let colon = named.len() > 1
            && scan.toks.get(first + 1).is_some_and(|tok| !tok.mark)
            && named.clone().any(|i| scan.is(i, &[":", "("]))
            && scan.sent(*first) == scan.sent(stop);
        // The last of a list may carry the noun of all ("and 5 green ones").
        let bare = |at: &usize| !plural(scan.low(at + 1));
        let alone = plural(scan.low(first + 1)) && rest.iter().all(bare);
        let own = scan.num(*first).unwrap_or(0);
        let others = sum.checked_sub(own)?;
        // "15 mixed chocolates, 6 milk, 4 caramel and 5 truffle".
        let within = named
            .take_while(|i| scan.toks.get(*i).is_some_and(|tok| !tok.mark))
            .any(|i| plural(scan.low(i)));
        if colon || alone {
            if own != others || rest.len() < 2 {
                return None;
            }
            let first = *first;
            contents.remove(0);
            scan.take_all(first..first + 2);
        } else if within && own >= others && rest.len() > 1 {
            return None;
        }
    }
    // "14 loose socks: 5 black, 3 white and 4 grey": a total that is not
    // the sum of the kinds.
    let opened = contents.first().is_some_and(|first| {
        let end = (first + 1..first + 5).find(|i| scan.toks.get(*i).is_none_or(|tok| tok.mark));
        end.is_some_and(|end| {
            end > first + 1 && scan.is(end, &[":", "("]) && scan.sent(end) == scan.sent(*first)
        })
    });
    // "14 loose socks, 5 black, 3 white and 4 grey".
    let more = contents.first().is_some_and(|first| {
        let named =
            (first + 1..first + 4).any(|i| item(scan, i) && scan.sent(i) == scan.sent(*first));
        let own = scan.num(*first).unwrap_or(0);
        named
            && sum.checked_sub(own).is_some_and(|rest| own > rest)
            && !contents
                .iter()
                .skip(1)
                .all(|other| (other + 1..other + 4).any(|i| item(scan, i)))
    });
    if (opened || more) && contents.len() >= 3 {
        return None;
    }
    if !(2..=6).contains(&contents.len()) {
        return None;
    }
    // The counts stand together: one list in one sentence, or the rows of
    // a table one after another. A number elsewhere is something else.
    let listed = contents.windows(2).all(|pair| match pair {
        [a, b] => scan.sent(*a) == scan.sent(*b) && b - a <= 6,
        _ => false,
    });
    // "Red, 5 blue and 3 green beads": the first kind has lost its count.
    if let Some(first) = contents
        .first()
        .filter(|first| **first > 0 && scan.is(**first - 1, &[",", "and"]))
    {
        let start = scan.back(first - 1);
        let sets = ["in", "on", "inside", "at", "from", "for", "with", "there"];
        let total = (start..*first).any(|i| scan.toks.get(i).is_some_and(|tok| tok.num.is_some()));
        if !total && !scan.is(start, &sets) {
            return None;
        }
    }
    // "6 amber, 2 violet and teal beads": a kind without a count means the
    // list is not what it seems.
    let joins = |at: usize| scan.is(at, &[",", "and"]);
    // In "apples 5, pears 6" the names come first and nothing dangles.
    let labelled = contents
        .first()
        .is_some_and(|first| scan.toks.get(first + 1).is_none_or(|tok| tok.mark));
    for pair in contents.windows(2).filter(|_| !labelled) {
        let (Some(a), Some(b)) = (pair.first(), pair.get(1)) else {
            continue;
        };
        let first = (a + 1..*b).find(|at| joins(*at));
        if first.is_some_and(|first| listed && (first..*b).any(|at| !joins(at))) {
            return None;
        }
    }
    if let Some(last) = contents.last().filter(|_| listed && !labelled) {
        let and = (last + 1..last + 5)
            .find(|at| scan.low(*at) == "and" && scan.sent(*at) == scan.sent(*last));
        let dangling = and.is_some_and(|and| {
            let word = scan
                .toks
                .get(and + 1)
                .is_some_and(|tok| tok.num.is_none() && !tok.mark);
            let ends =
                (and + 2..and + 4).any(|at| item(scan, at) || scan.sent(at) != scan.sent(and));
            word && ends
        });
        if dangling {
            return None;
        }
    }
    // A row ends with its count ("red: 3") or begins with it ("7 red").
    let closes =
        |at: &usize| *at > 0 && scan.low(at - 1) == ":" && scan.sent(at + 1) != scan.sent(*at);
    let begins =
        |at: &usize| *at == 0 || scan.sent(at - 1) != scan.sent(*at) || scan.low(at - 1) == ":";
    let rows = contents.windows(2).all(|pair| match pair {
        [a, b] => scan.sent(*a).checked_add(1) == Some(scan.sent(*b)),
        _ => false,
    }) && (contents.iter().all(closes) || contents.iter().all(begins));
    if !listed && !rows {
        return None;
    }
    // Each count belongs to a kind named right after it, or right before
    // it in a table.
    let mut kinds: Vec<String> = Vec::new();
    let mut counts = Vec::new();
    for at in &contents {
        let mut next = at + 1;
        while scan.is(
            next,
            &["are", "is", "of", "them", "these", "were", "with", "in"],
        ) {
            next += 1;
        }
        let after = scan
            .toks
            .get(next)
            .filter(|tok| !tok.mark && tok.num.is_none() && tok.sent == scan.sent(*at));
        let name = match after {
            Some(tok) => {
                let name = tok.low.clone();
                scan.take(next);
                name
            }
            None => {
                let mut before = at.checked_sub(1)?;
                while scan.toks.get(before)?.mark {
                    before = before.checked_sub(1)?;
                }
                scan.low(before).to_string()
            }
        };
        let thing = items
            .iter()
            .any(|item| item.len() > 2 && item == one(&name));
        // A kind is called by a word of its own.
        #[rustfmt::skip]
        let small = [
            "and", "the", "with", "are", "plus", "also", "then", "from", "for", "has", "have",
            "contains", "holds", "there", "were", "was", "its", "that", "this", "them", "into",
        ];
        let word = name.len() >= 3
            && name.bytes().all(|c| c.is_ascii_lowercase())
            && !small.contains(&name.as_str());
        if !word || risky(&name) || thing || kinds.contains(&name) || scan.toks.get(*at)?.num? == 0
        {
            return None;
        }
        kinds.push(name);
        counts.push(scan.toks.get(*at)?.num?);
    }
    for at in contents {
        scan.take(at);
    }
    Some((kinds, counts, items))
}

/// The chance of an event on the kinds seen when a few things are drawn
/// from counted kinds.
pub(super) fn solve(scan: &Scan) -> Option<String> {
    #[rustfmt::skip]
    const ALLOWED: &[&str] = &[
        "what", "how", "likely", "probability", "chance", "chances", "probable", "likelihood",
        "random", "randomly",
        "each", "any", "all", "there", "between", "total", "altogether", "which", "table",
        "big", "getting", "holding", "seeing", "seen", "found", "find", "turn", "turned",
        "comprise", "comprises",
        "put", "consist", "consists", "represented", "show", "drawn", "ending", "kind", "kinds",
    ];
    if scan.reply != Some(Reply::Fraction) || scan.has(&["dice", "die", "coin", "coins"]) {
        return None;
    }
    if !scan.has(ASKS) {
        return None;
    }
    let scan = &mut scan.clone();
    // "One after another", "one at a time": no count of anything.
    for at in 0..scan.toks.len() {
        for idiom in [
            &["one", "after", "another"][..],
            &["one", "after", "the", "other"],
            &["one", "at", "a", "time"],
            &["one", "by", "one"],
        ] {
            if scan.seq(at, idiom) {
                scan.take_all(at..at + idiom.len());
            }
        }
    }
    // "Each one she picks", "never bringing one back": a "one" that stands
    // for a thing. Where that is not plain it is left, and counts as a kind.
    for at in 0..scan.toks.len() {
        let free = scan.low(at) == "one" && scan.toks.get(at).is_some_and(|tok| !tok.used);
        let led = at > 0
            && scan.is(
                at - 1,
                &["each", "every", "any", "which", "another", "this", "that"],
            );
        let tail = scan.toks.get(at + 1).is_none_or(|tok| tok.mark)
            || scan.is(at + 1, &["back", "she", "he", "they", "at", "after", "by"]);
        if free && (led || tail) && amount(scan, at).is_none() {
            scan.take(at);
        }
    }
    // How many are taken: a number with a verb of taking right before it
    // ("pulls out three") or soon after it ("three socks are pulled").
    let mut drawn: Option<(usize, usize)> = None;
    for at in 0..scan.toks.len() {
        let Some(count) = scan.num(at).and_then(|n| usize::try_from(n).ok()) else {
            continue;
        };
        let same = |i: usize| {
            scan.sent(i) == scan.sent(at) && scan.toks.get(i).is_some_and(|t| t.num.is_none())
        };
        let fills = [
            "out", "up", "a", "the", "exactly", "just", "any", "of", "another",
        ];
        let before = (at.saturating_sub(3)..at)
            .rev()
            .take_while(|i| same(*i))
            .find(|i| !scan.is(*i, &fills))
            .is_some_and(|i| takes(scan.low(i)));
        let after = (at + 1..at + 5)
            .take_while(|i| same(*i) && !scan.is(*i, &["and", ",", ":"]))
            .any(|i| takes(scan.low(i)));
        // "Exactly two colours are drawn" is the event, not the draw.
        if !(before || after) || amount(scan, at).is_some() {
            continue;
        }
        // Two numbers that both look taken cannot be told apart.
        if drawn.is_some_and(|(_, earlier)| earlier != count) || !(1..=6).contains(&count) {
            return None;
        }
        drawn = drawn.or(Some((at, count)));
    }
    let (drawn_at, drawn) = drawn?;
    scan.take(drawn_at);
    for at in 0..scan.toks.len() {
        if takes(scan.low(at)) {
            scan.take(at);
        }
    }
    // The event: how many kinds are seen.
    let mut event = None;
    for at in 0..scan.toks.len() {
        let Some(cmp) = amount(scan, at) else {
            continue;
        };
        let Some(count) = scan.num(at) else {
            continue;
        };
        let mut noun = at + 1;
        if scan.is(noun, &["different", "distinct"]) {
            noun += 1;
        }
        if event.is_some() {
            return None;
        }
        event = Some((cmp, usize::try_from(count).ok()?, noun));
        let words = if cmp == Cmp::Eq { 1 } else { 2 };
        scan.take_all(at - words..noun);
    }
    if event.is_none() {
        // "All of the same colour", "all different colours".
        for at in 0..scan.toks.len() {
            let all = (at.saturating_sub(5)..at)
                .any(|i| scan.low(i) == "all" && scan.sent(i) == scan.sent(at));
            let plain = scan.denials(scan.back(at)..at).is_empty();
            if scan.low(at) == "same" && all && plain {
                event = Some((Cmp::Eq, 1, at + 1));
                scan.take(at);
            } else if scan.is(at, &["different", "distinct"])
                && all
                && plain
                && at + 1 < scan.toks.len()
            {
                event = Some((Cmp::Eq, drawn, at + 1));
                scan.take(at);
            }
            if event.is_some() {
                break;
            }
        }
    }
    let (cmp, count, noun) = event?;
    // "Along with a yellow one", "as well as some teal": a kind that has
    // no count.
    let more = (0..scan.toks.len()).any(|at| {
        scan.seq(at, &["along", "with"])
            || scan.seq(at, &["together", "with"])
            || scan.seq(at, &["as", "well"])
    });
    if more || scan.has(&["alongside", "including", "besides", "various"]) {
        return None;
    }
    let (kinds, counts, items) = contents(scan, drawn_at, drawn)?;
    // "Drawn from the red and navy ones": a kind named again, outside the
    // list, limits the draw or says something of that kind alone.
    let again = (0..scan.toks.len()).any(|at| {
        let free = scan.toks.get(at).is_some_and(|tok| !tok.used && !tok.mark);
        let listed = scan.toks.get(at + 1).is_some_and(|tok| tok.mark)
            && at > 0
            && scan.sent(at - 1) != scan.sent(at);
        free && !listed && kinds.iter().any(|kind| one(kind) == one(scan.low(at)))
    });
    // "By a magnet", "by weight": not every thing is as likely.
    let means = (0..scan.toks.len()).any(|at| {
        scan.low(at) == "by"
            && scan.toks.get(at).is_some_and(|tok| !tok.used)
            && !scan.seq(at, &["by", "chance"])
    });
    if again || means || chosen(scan) {
        return None;
    }
    let item = |scan: &Scan, i: usize| {
        items
            .iter()
            .any(|item| item.len() > 2 && item == one(scan.low(i)))
    };
    // The event has to be about an attribute, not about one kind or about
    // the things themselves.
    let attribute = scan.low(noun).to_string();
    // Red, blue and green things are not told apart by size.
    #[rustfmt::skip]
    const COLOURS: &[&str] = &[
        "red", "blue", "green", "yellow", "white", "black", "orange", "purple", "pink", "brown",
        "grey", "gray", "violet", "silver", "gold", "beige", "teal",
    ];
    let hues = [
        "colour",
        "color",
        "shade",
        "hue",
        "tint",
        "kind",
        "type",
        "sort",
        "variety",
        "varietie",
        "categorie",
    ];
    if kinds.iter().all(|kind| COLOURS.contains(&kind.as_str()))
        && !hues.contains(&attribute.trim_end_matches('s'))
    {
        return None;
    }
    let named = |word: &str| kinds.iter().any(|kind| one(kind) == one(word));
    if attribute.is_empty() || risky(&attribute) || named(&attribute) || item(scan, noun) {
        return None;
    }
    // "Exactly two are red" and "exactly two colours, red and blue" are
    // other questions: the attribute is a noun and no kind is named with it.
    let noun_like = attribute.len() >= 4 && attribute.bytes().all(|c| c.is_ascii_lowercase());
    let plural = count == 1 || attribute.ends_with('s');
    let tail =
        (noun + 1..noun + 7).take_while(|i| scan.toks.get(*i).is_some_and(|tok| tok.num.is_none()));
    if !noun_like || !plural || tail.into_iter().any(|i| named(scan.low(i))) {
        return None;
    }
    scan.take(noun);
    for at in 0..scan.toks.len() {
        // "5 blue flags": what the things are called, after the last kind.
        let ends =
            scan.toks.get(at + 1).is_none_or(|tok| tok.mark) || scan.sent(at + 1) != scan.sent(at);
        let after = at > 0 && ends && named(scan.low(at - 1));
        if (item(scan, at) || after) && scan.low(at).ends_with('s') {
            scan.take(at);
        }
    }
    // "(that is, not all the same and not all different)": a note that has
    // to say the same as the event.
    let mut notes = Vec::new();
    for at in 0..scan.toks.len() {
        if !scan.seq(at, &["not", "all"]) || scan.toks.get(at).is_some_and(|tok| tok.used) {
            continue;
        }
        let end = scan.fore(at);
        let note =
            (at + 2..end).find(|i| scan.is(*i, &["same", "different", "distinct", "alike"]))?;
        notes.push(matches!(scan.low(note), "same" | "alike"));
        scan.take_all(at..note + 1);
    }
    let most = drawn.min(kinds.len());
    for seen in 1..=most {
        let noted = notes
            .iter()
            .all(|same| if *same { seen > 1 } else { seen < drawn });
        if !notes.is_empty() && noted != cmp.of(seen, count) {
            return None;
        }
    }
    // How the draw is made: nothing goes back, or everything does.
    let mut kept = false;
    let mut back = false;
    for at in 0..scan.toks.len() {
        let low = scan.low(at);
        if low == "back" || low.starts_with("replac") || low.starts_with("return") {
            let denied = scan.denials(scan.back(at)..scan.fore(at));
            // "Replacement" by itself says neither with nor without.
            let bare = low == "replacement" && !(at > 0 && scan.low(at - 1) == "with");
            match denied.len() {
                0 if bare => return None,
                // "Putting one back" is not putting every one back.
                0 if low != "replacement"
                    && !scan
                        .bounds(scan.sent(at))
                        .any(|i| scan.is(i, &["each", "every", "before", "always"])) =>
                {
                    return None
                }
                0 => back = true,
                1 => kept = true,
                _ => return None,
            }
            for place in denied {
                scan.take(place);
            }
            scan.take(at);
        } else if matches!(
            low,
            "together" | "simultaneously" | "keeps" | "keeping" | "keep"
        ) {
            kept = true;
            scan.take(at);
        } else if scan.seq(at, &["at", "once"]) || scan.seq(at, &["at", "the", "same", "time"]) {
            kept = true;
            let words = if scan.low(at + 1) == "once" { 2 } else { 4 };
            scan.take_all(at..at + words);
        } else if scan.seq(at, &["without", "looking"]) {
            // Not looking is one way of drawing at random.
            scan.take_all(at..at + 2);
        } else if scan.seq(at, &["one", "after", "another"])
            || scan.seq(at, &["one", "after", "the", "other"])
        {
            scan.take_all(at..at + 4);
        } else if shows(scan, at) {
            scan.take(at);
        }
    }
    if kept == back || !scan.idle(ALLOWED) {
        return None;
    }
    let total: u64 = counts.iter().sum();
    let walks = u64::try_from(kinds.len())
        .ok()?
        .checked_pow(u32::try_from(drawn).ok()?)?;
    if walks > WALKS || count > most || (!back && u64::try_from(drawn).ok()? > total) {
        return None;
    }
    let urn = Urn {
        kinds: kinds.iter().map(String::as_str).collect(),
        counts: counts.clone(),
        noun: "",
        drawn,
        replaced: back,
        together: false,
    };
    let wanted = Event::Kinds(cmp, count);
    let (mut hits, mut base) = (0u128, 0u128);
    let mut left = counts;
    let size = kinds.len();
    walk(&urn, &mut left, &mut Vec::new(), 1, &mut |draw, weight| {
        base = base.checked_add(weight)?;
        if wanted.holds(draw, size) {
            hits = hits.checked_add(weight)?;
        }
        Some(())
    })?;
    fraction(hits, base)
}
