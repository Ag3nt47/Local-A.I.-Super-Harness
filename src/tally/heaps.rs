//! A count known only by its limits and by what is left over when it is
//! grouped several ways, read loosely: every number is given its part (a
//! limit, a group size or a rest) by the words right next to it.
use super::scan::Scan;
use super::text::Reply;

/// The most candidates a search for the unknown count walks through.
const SPAN: u64 = 1_000_000;

/// Words after a number that make it what is left over.
#[rustfmt::skip]
const LEFT: &[&str] = &[
    "left", "over", "remain", "remains", "remaining", "remained", "spare", "extra", "stay",
    "stays", "behind", "unused", "leftover", "unplaced", "unpaired",
];

/// Whether "without a place" stands here: those are left over too.
fn placeless(scan: &Scan, at: usize) -> bool {
    scan.low(at) == "without"
        && scan.is(at + 1, &["a", "any"])
        && scan.is(
            at + 2,
            &["place", "seat", "spot", "partner", "group", "home"],
        )
}

/// A limit before the number at `at`: (is a lower limit, counts itself,
/// how many words say so).
fn limit(scan: &Scan, at: usize) -> Option<(bool, bool, usize)> {
    let lead = |words: &[&str]| at >= words.len() && scan.seq(at - words.len(), words);
    let any = |firsts: &[&str], rest: &[&str]| {
        firsts.iter().any(|first| {
            let mut words = vec![*first];
            words.extend(rest);
            lead(&words)
        })
    };
    // The longer wordings first: "no fewer than" holds "fewer than".
    if any(&["no", "not"], &["fewer", "than"]) || any(&["no", "not"], &["less", "than"]) {
        return Some((true, true, 3));
    }
    if any(&["no", "not"], &["more", "than"]) {
        return Some((false, true, 3));
    }
    if any(&["more", "greater", "bigger", "larger"], &["than"]) {
        return Some((true, false, 2));
    }
    if any(&["fewer", "less", "smaller"], &["than"]) {
        return Some((false, false, 2));
    }
    if lead(&["at", "least"]) {
        return Some((true, true, 2));
    }
    if lead(&["at", "most"]) {
        return Some((false, true, 2));
    }
    if any(&["over", "above", "exceeds", "exceeding"], &[]) {
        return Some((true, false, 1));
    }
    if any(&["under", "below"], &[]) {
        return Some((false, false, 1));
    }
    None
}

/// The limits as (first, last, whether the ends are open to
/// interpretation), taken out of the text.
fn limits(scan: &mut Scan) -> Option<(u64, u64, bool)> {
    let (mut low, mut high, mut loose) = (None, None, false);
    for at in 0..scan.toks.len() {
        let Some(value) = scan.num(at) else {
            continue;
        };
        if let Some((lower, counts, words)) = limit(scan, at) {
            let slot = if lower { &mut low } else { &mut high };
            let bound = match (lower, counts) {
                (_, true) => value,
                (true, false) => value.checked_add(1)?,
                (false, false) => value.checked_sub(1)?,
            };
            if slot.replace(bound).is_some() {
                return None;
            }
            scan.take_all(at - words..at + 1);
        } else if at > 0
            && ((scan.low(at - 1) == "between" && scan.low(at + 1) == "and")
                || (scan.low(at - 1) == "from"
                    && scan.low(at + 1) == "to"
                    && scan.num(at + 2).is_some()))
        {
            let other = scan.num(at + 2)?;
            if low.replace(value).is_some() || high.replace(other).is_some() {
                return None;
            }
            loose = true;
            scan.take_all(at - 1..at + 3);
        } else if scan.is(at + 1, &["<", "<="]) && scan.is(at + 3, &["<", "<="]) {
            // "1000 < N < 2000".
            let other = scan.num(at + 4)?;
            let bump = |sign: &str| u64::from(sign == "<");
            let first = value.checked_add(bump(scan.low(at + 1)))?;
            let last = other.checked_sub(bump(scan.low(at + 3)))?;
            if scan.low(at + 2).len() != 1
                || low.replace(first).is_some()
                || high.replace(last).is_some()
            {
                return None;
            }
            scan.take_all(at..at + 5);
        }
    }
    let (mut low, mut high) = (low?, high?);
    if loose {
        // The ends named again say whether they count: "not exactly 3000".
        let mut named = [false, false];
        for at in 0..scan.toks.len() {
            let Some(end) = scan.num(at).filter(|v| *v == low || *v == high) else {
                continue;
            };
            let start = scan.back(at);
            let denied = scan.denials(start..at);
            // "not 400 or 1400": the denial carries over an "or".
            let carried = at >= 2
                && scan.low(at - 1) == "or"
                && scan
                    .toks
                    .get(at - 2)
                    .is_some_and(|t| t.used && t.num.is_some());
            if denied.len() != 1 && !carried {
                return None;
            }
            let fillers = [
                "exactly",
                "including",
                "counting",
                "or",
                "equal",
                "to",
                "being",
            ];
            if !(start..at).all(|i| {
                denied.contains(&i)
                    || scan.is(i, &fillers)
                    || scan.toks.get(i).is_some_and(|t| t.used)
            }) {
                return None;
            }
            scan.take_all(start..at + 1);
            if let Some(slot) = named.get_mut(usize::from(end == high)) {
                *slot = true;
            }
        }
        // "Neither figure being the exact count".
        let neither = (0..scan.toks.len()).find(|at| {
            scan.low(*at) == "neither"
                && (at + 1..at + 7).any(|i| scan.is(i, &["exact", "exactly", "included"]))
        });
        if let Some(at) = neither {
            scan.take(at);
        }
        let open = neither.is_some()
            || named == [true, true]
            || scan.toks.iter().any(|tok| {
                !tok.used
                    && matches!(
                        tok.low.as_str(),
                        "exclusive" | "exclusively" | "strictly" | "excluded"
                    )
            });
        let shut = scan.toks.iter().any(|tok| {
            !tok.used && matches!(tok.low.as_str(), "inclusive" | "inclusively" | "included")
        });
        if named[0] != named[1] || (open && shut) {
            return None;
        }
        if open {
            (low, high) = (low.checked_add(1)?, high.checked_sub(1)?);
        }
        loose = !(open || shut);
        scan.take_words(&[
            "exclusive",
            "exclusively",
            "strictly",
            "excluded",
            "inclusive",
            "inclusively",
            "included",
            "both",
            "limits",
            "ends",
        ]);
    }
    Some((low, high, loose))
}

/// Whether the number at `at` is a group size (`true`) or what is left
/// over (`false`), from the words next to it.
fn part(scan: &Scan, at: usize) -> Option<bool> {
    let tok = scan.toks.get(at)?;
    if tok.num.is_none() {
        return tok.group.map(|_| true);
    }
    let mut before = at;
    let skips = [
        "a", "an", "of", "is", "the", "was", "exactly", "being", ":", "be",
    ];
    while before > 0 && before + 3 > at && scan.is(before - 1, &skips) {
        before -= 1;
    }
    let told = before > 0
        && scan.sent(before - 1) == tok.sent
        && scan.is(
            before - 1,
            &["remainder", "leaves", "leave", "leaving", "rest", "left"],
        );
    // "The last page gets only 3": what the last group holds is the rest.
    let last = match (scan.back(at)..at).find(|i| scan.is(*i, &["last", "final"])) {
        // "The last tray needs 1 more" says what is missing instead.
        Some(from) => {
            #[rustfmt::skip]
            const HOLDS: &[&str] = &[
                "has", "had", "have", "holds", "held", "hold", "gets", "got", "get", "contains",
                "contained", "with", "is", "was", "are", "only", "just", "of", "would", "will",
                "exactly", "a", "the", "in", "there", "seats", "takes", "receives",
            ];
            // The first word is the group itself, "the last tray".
            if !(from + 2..at).all(|i| scan.is(i, HOLDS)) {
                return None;
            }
            true
        }
        None => false,
    };
    let mut after = at + 1;
    let mut left = false;
    let mut shared = scan.seq(at + 1, &["to", "a"])
        || scan.seq(at + 1, &["to", "each"])
        || scan.seq(at + 1, &["to", "every"])
        || scan.seq(at + 1, &["at", "a", "time"])
        || scan.is(at + 1, &["per", "each", "apiece"]);
    while after < at + 6 && scan.sent(after) == tok.sent {
        let next = scan.toks.get(after)?;
        if next.num.is_some() || next.group.is_some() || matches!(next.low.as_str(), ";" | ":") {
            break;
        }
        // "Rows of 7 left 4 over": the verb, not what is left.
        if next.low == "left" && scan.num(after + 1).is_some() {
            break;
        }
        // "4 seats left over", "3 places stay free": room, not people.
        #[rustfmt::skip]
        const ROOM: &[&str] = &[
            "seat", "seats", "place", "places", "spot", "spots", "space", "spaces", "slot", "slots",
            "gap", "gaps", "room", "short", "missing", "needed", "wanting", "lacking", "empty",
        ];
        let sought = scan.seq(after.saturating_sub(2), &["without", "a"])
            || scan.is(after - 1, &["a", "per", "each", "every", "the"]);
        if ROOM.contains(&next.low.as_str()) && !sought {
            return None;
        }
        left |= LEFT.contains(&next.low.as_str())
            || scan.seq(after, &["too", "many"])
            || placeless(scan, after);
        shared |= after < at + 4 && scan.is(after, &["each", "every", "per"]) && !left;
        after += 1;
    }
    let size = shared || (at > 0 && scan.is(at - 1, &["of", "by", "among", "into", "per"]));
    match (told || left || last, size && !told) {
        (true, false) => Some(false),
        (false, true) => Some(true),
        _ => None,
    }
}

pub(super) fn solve(scan: &Scan) -> Option<String> {
    #[rustfmt::skip]
    const ALLOWED: &[&str] = &[
        "how", "many", "what", "which", "when", "if", "whenever", "would", "were", "there", "each",
        "every", "all", "exactly", "precisely", "total", "some", "left", "over", "remainder",
        "remaining", "extra", "spare", "rest", "number", "divided", "division", "dividing",
        "divide", "equally", "but", "leftover", "too", "whole", "last", "only", "just", "match",
        "instead", "ordered", "sorted", "own", "live", "contain", "hold",
        "leave", "leaves", "leaving", "boxed", "packed", "laid", "laying", "lay", "sorting", "lined",
        "lining", "stacked", "stacking", "arranged", "arranging", "put", "putting", "placed",
        "seated", "seat", "seating", "grouped", "grouping", "shared", "sharing", "bundled",
        "packing", "bagged", "bagging", "crated", "bottled", "batched", "shelved", "shelving", "loaded", "standing", "filled", "counting",
    ];
    if !matches!(scan.reply, None | Some(Reply::Number)) {
        return None;
    }
    let over = scan.has(LEFT)
        || scan.find(&["too", "many"]).is_some()
        || (0..scan.toks.len()).any(|at| placeless(scan, at));
    if !over && !scan.has(&["remainder", "leaves", "leave", "leaving", "rest", "mod"]) {
        return None;
    }
    let scan = &mut scan.clone();
    let (low, high, loose) = limits(scan)?;
    // "n mod 9 = 5".
    let mut groups = Vec::new();
    for at in 0..scan.toks.len() {
        if !scan.is(at, &["mod", "modulo"]) || !scan.is(at + 2, &["=", "is", "equals"]) {
            continue;
        }
        let (size, over) = (scan.num(at + 1)?, scan.num(at + 3)?);
        if size < 2 || over >= size {
            return None;
        }
        groups.push((size, over));
        scan.take_all(at..at + 4);
    }
    // What is left: sizes and rests, two by two in reading order.
    let rest: Vec<usize> = (0..scan.toks.len())
        .filter(|at| {
            let tok = scan.toks.get(*at);
            tok.is_some_and(|tok| !tok.used && (tok.num.is_some() || tok.group.is_some()))
        })
        .filter(|at| scan.low(*at) != "one" || part(scan, *at).is_some())
        .collect();
    if rest.len() + 2 * groups.len() < 4 || rest.len() > 16 || rest.len() % 2 == 1 {
        return None;
    }
    let mut nouns = Vec::new();
    let mut units: Vec<String> = Vec::new();
    for pair in rest.chunks(2) {
        let (&a, &b) = (pair.first()?, pair.get(1)?);
        let (size, over) = match (part(scan, a)?, part(scan, b)?) {
            (true, false) => (a, b),
            (false, true) => (b, a),
            _ => return None,
        };
        let value = |at: usize| scan.toks.get(at).and_then(|tok| tok.num.or(tok.group));
        let (size_value, over_value) = (value(size)?, value(over)?);
        if size_value < 2 || over_value >= size_value {
            return None;
        }
        // "trays of 5": the word for a group, which the question must not
        // be about.
        let plural = |at: usize| {
            scan.low(at).len() > 3
                && scan.low(at).ends_with('s')
                && scan.denials(at..at + 1).is_empty()
        };
        if size >= 2 && scan.low(size - 1) == "of" && plural(size - 2) {
            nouns.push(size - 2);
        }
        // "8 on each page", "13 to a page": the group again.
        for at in size + 1..size + 5 {
            if scan.is(at, &["each", "every", "per", "a", "an"])
                && scan.sent(at + 1) == scan.sent(size)
            {
                units.push(scan.low(at + 1).trim_end_matches('s').to_string());
                break;
            }
        }
        groups.push((size_value, over_value));
    }
    let grouped: Vec<usize> = rest.iter().map(|at| scan.sent(*at)).collect();
    // "2 boxes are left over": a group, not what goes in it.
    let boxes = rest.iter().any(|at| {
        let noun = scan.low(at + 1).trim_end_matches('s');
        nouns
            .iter()
            .any(|i| scan.low(*i).trim_end_matches('s') == noun)
    });
    // "Ann's eggs" are some of them, unless Ann was spoken of before.
    let first = rest.first().map_or(0, |at| scan.sent(*at));
    let begin = scan.bounds(first).start;
    let owned = (begin..scan.toks.len()).any(|at| {
        let name = scan.toks.get(at);
        name.is_some_and(|tok| tok.raw.ends_with("'s"))
            && !scan.asking(scan.sent(at))
            && !(0..begin).any(|i| scan.low(i) == scan.low(at))
            && scan.toks.iter().any(|tok| tok.sent < first && tok.used)
    });
    if boxes || owned {
        return None;
    }
    for at in rest {
        scan.take(at);
    }
    for at in 0..scan.toks.len() {
        if placeless(scan, at) {
            scan.take_all(at..at + 3);
        }
    }
    // What is asked for: the word after "how many", or after "number of"
    // in a sentence that asks.
    let asked_at = (0..scan.toks.len()).find(|at| {
        scan.seq(*at, &["how", "many"])
            || (scan.seq(*at, &["number", "of"]) && scan.asking(scan.sent(*at)))
    });
    let asked = asked_at.map(|at| scan.low(at + 2).to_string());
    let nouns: Vec<String> = nouns.iter().map(|at| scan.low(*at).to_string()).collect();
    // Whatever a group is called, the word only names it.
    for at in 0..scan.toks.len() {
        if nouns.iter().any(|noun| noun == scan.low(at)) {
            scan.take(at);
        }
    }
    // "Tickets sold: more than 3000": a heading, not something that happens.
    for at in 0..scan.toks.len() {
        let marked = scan.toks.get(at + 1).is_some_and(|tok| tok.mark);
        // "I bought a bag of sweets with more than 500 in it".
        let more = scan.is(
            at + 2,
            &[
                "few", "couple", "lot", "dozen", "further", "extra", "second", "new",
            ],
        ) || (at..at + 9).any(|i| scan.low(i) == "more" && scan.low(i + 1) != "than");
        let whole = scan.is(at + 1, &["a", "an", "the"]) && !more;
        if scan.is(at, &["sold", "bought"]) && (marked || (whole && scan.low(at) == "bought")) {
            scan.take(at);
        }
    }
    // What is counted is named somewhere besides the question.
    let counted: Vec<String> = (0..scan.toks.len())
        .filter(|at| asked_at.is_some_and(|asked| *at != asked + 2))
        .map(|at| scan.low(at).trim_end_matches('s').to_string())
        .collect();
    let verbs = [
        "are", "is", "were", "was", "do", "does", "did", "have", "has", "there", "in", "of", "can",
        "could", "would", "might",
    ];
    let asks = match asked {
        // "How many nuts" about a crate of bolts is another question.
        Some(word) => {
            !nouns.contains(&word)
                && !units.iter().any(|unit| unit == word.trim_end_matches('s'))
                && (verbs.contains(&word.as_str())
                    || counted
                        .iter()
                        .any(|noun| noun == word.trim_end_matches('s')))
        }
        None => scan.has(&[
            "what",
            "find",
            "determine",
            "calculate",
            "compute",
            "identify",
            "which",
        ]),
    };
    // "The girls leave 5 over" does not count the pupils: what is grouped has
    // to be what is asked for, or a word for it all.
    let asked = asked_at.map(|at| scan.low(at + 2).trim_end_matches('s').to_string());
    let other = (0..scan.toks.len())
        .filter(|at| grouped.contains(&scan.sent(*at)) && !scan.asking(scan.sent(*at)))
        .any(|at| {
            let low = scan.low(at).trim_end_matches('s');
            let group = nouns.iter().any(|noun| noun.trim_end_matches('s') == low)
                || units.iter().any(|unit| unit == low);
            let own = asked.as_deref().is_some_and(|word| word == low);
            let sets = at > 1
                && scan.is(at - 1, &["a", "an", "the", "our"])
                && scan.is(at - 2, &["in", "on", "at", "into", "of"]);
            // A thing that is spoken of: "the girls", "boys in rows of 6".
            let begins = at == 0 || scan.sent(at - 1) != scan.sent(at);
            let led = if begins {
                scan.low(at).ends_with('s')
            } else {
                scan.is(
                    at - 1,
                    &[
                        "the", "those", "these", "all", "her", "his", "their", "my", "only",
                    ],
                )
            };
            asked.is_some() && led && !group && !own && !sets && scan.thing(at, ALLOWED)
        });
    if !asks || other || !scan.idle(ALLOWED) {
        return None;
    }
    let (step, over) = groups.iter().copied().max()?;
    if low > high || (high - low) / step >= SPAN {
        return None;
    }
    // Walk the candidates of the largest group size only.
    let mut value = low.checked_add((over + step - low % step) % step)?;
    let mut found = None;
    while value <= high {
        if groups.iter().all(|(k, r)| value % k == *r) {
            // An end of "between a and b" may or may not count.
            if found.is_some() || (loose && (value == low || value == high)) {
                return None;
            }
            found = Some(value);
        }
        value = value.checked_add(step)?;
    }
    found.map(|value| value.to_string())
}
