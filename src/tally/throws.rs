//! The chance of an event on fair dice, read loosely: the dice and their
//! sides, the total, the face looked for, and which of these is given.
use super::cond::{Cmp, Test};
use super::dice::{Event, OUTCOMES};
use super::luck::{amount, shows, ASKS};
use super::scan::{Scan, DENIALS};
use super::text::{fraction, Reply};

/// Whether a sentence states the total of this very roll as a fact: not as
/// a wish or a claim, not of another time or roll, and not of the faces
/// that nobody sees.
fn granted(scan: &Scan, sentence: std::ops::Range<usize>) -> bool {
    #[rustfmt::skip]
    const LEANS: &[&str] = &[
        "must", "can", "could", "may", "might", "would", "should", "will", "shall", "or", "plan", "plans", "planning", "required", "sought",
        "last", "once", "next", "again", "too", "also", "another", "other", "others", "second",
        "had", "table", "below", "down", "ask", "asks", "asked",
    ];
    #[rustfmt::skip]
    const OWNERS: &[&str] = &["his", "her", "their", "whose", "my", "your", "our"];
    let rolls = [
        "roll", "rolls", "rolled", "throws", "throw", "threw", "thrown", "tosses",
    ];
    let leans = sentence.clone().any(|at| {
        let low = scan.low(at);
        // "Once rolled": when, not another time.
        let rolled =
            low == "once" && (scan.is(at + 1, &rolls) || (at > 0 && scan.is(at - 1, &rolls)));
        (scan.is(at, LEANS) && !rolled) || DENIALS.contains(&low) || low.ends_with("n't")
    });
    // "Bob rolls too, and his sum is 13": a roller or an owner has to be
    // spoken of before, unless this sentence is the one with the dice.
    let intro = sentence.clone().any(|at| scan.is(at, &["dice", "die"]))
        && sentence.clone().any(|at| scan.is(at, &rolls))
        && sentence.start == 0;
    let actor = (0..sentence.start).any(|at| {
        let act = scan.is(at, &rolls)
            && at > 0
            && !scan.is(
                at - 1,
                &["are", "is", "were", "was", "get", "of", "be", "been"],
            );
        act || scan.is(
            at,
            &[
                "i", "we", "you", "he", "she", "they", "someone", "my", "your",
            ],
        )
    });
    let owned = sentence.clone().any(|at| scan.is(at, OWNERS));
    let roller = sentence.clone().any(|at| scan.is(at, &rolls));
    let stranger = sentence.clone().any(|at| {
        let Some(tok) = scan.toks.get(at) else {
            return false;
        };
        let name = !tok.mark && tok.raw.starts_with(|c: char| c.is_ascii_uppercase());
        let owns = tok.raw.ends_with("'s") || scan.is(at + 1, &rolls);
        let acts = owns || scan.is(at + 1, &["gets", "got", "has", "scores", "scored"]);
        let known = (0..at).any(|i| scan.low(i) == tok.low);
        name && acts && !known && !scan.shared(at)
    });
    // "The target sum", "the downward faces", "a sum of 9 wins"; but in "the
    // faces sum to 9" the sum is what the faces do.
    let sorts = |at: usize| {
        !scan.shared(at)
            && !scan.is(
                at,
                &[
                    "combined", "overall", "top", "upper", "upward", "shown", "rolled", "sided",
                    "faced", "fair", "honest", "unbiased", "ordinary", "standard", "faces",
                    "scores", "values",
                ],
            )
            && (scan.is(
                at + 1,
                &[
                    "sum", "total", "faces", "dice", "numbers", "scores", "score",
                ],
            ) || (at > 0 && scan.toks.get(at - 1).is_some_and(|tok| tok.num.is_some())))
    };
    // "The faces on the felt" are the hidden ones; "up to 9" and "is to be 9"
    // are no total.
    let aside = |at: usize| {
        (scan.low(at) == "side" && scan.is(at + 1, &["faces", "numbers"]))
            || (scan.low(at) == "on"
                && scan.is(at + 1, &["the", "a", "its", "their"])
                && !scan.is(at + 2, &["dice", "top", "three", "two", "four", "five"]))
            || scan.seq(at, &["is", "up"])
            || scan.seq(at, &["was", "up"])
            || scan.seq(at, &["to", "be"])
    };
    let odd = sentence.clone().any(aside)
        || sentence.clone().any(sorts)
        || !scan.vouched(sentence.clone());
    let leans = leans || odd;
    let other = !intro && (stranger || ((roller || owned) && !actor));
    !leans && !other
}

/// The chance of an event on fair dice, perhaps given another.
pub(super) fn solve(scan: &Scan) -> Option<String> {
    #[rustfmt::skip]
    const ALLOWED: &[&str] = &[
        "what", "how", "likely", "probability", "chance", "chances", "probable", "likelihood",
        "given", "if", "when",
        "all", "each", "total", "sum", "conditional", "suppose", "together", "there", "which",
        "fair", "basis", "report", "evidence", "seen", "see", "dice", "die", "roll", "rolls",
        "rolled", "throw", "throws", "thrown", "tossed",
        "face", "faces", "score", "scores", "show", "shows", "landed", "lands", "peeks", "settle",
    ];
    #[rustfmt::skip]
    const FAIR: &[&str] = &[
        "fair", "ordinary", "standard", "normal", "unbiased", "regular", "usual", "honest",
    ];
    if scan.reply != Some(Reply::Fraction) || !scan.has(&["dice", "die"]) || !scan.has(FAIR) {
        return None;
    }
    let asked = (0..scan.toks.len()).find(|at| scan.is(*at, ASKS))?;
    let scan = &mut scan.clone();
    let mut sides = None;
    for at in 0..scan.toks.len() {
        let faces = scan.seq(at + 1, &["faces", "each"])
            || (at > 0 && scan.low(at - 1) == "with" && scan.low(at + 1) == "faces");
        if let (Some(count), true) = (
            scan.num(at),
            faces || scan.is(at + 1, &["sided", "sides", "faced"]),
        ) {
            if sides.replace(count).is_some_and(|earlier| earlier != count) {
                return None;
            }
            scan.take(at);
        }
    }
    let sides = sides.unwrap_or(6);
    // How many dice: a number with only words about the dice up to "dice".
    let mut dice = None;
    for at in 0..scan.toks.len() {
        let Some(count) = scan.num(at) else {
            continue;
        };
        let mut next = at + 1;
        while next < at + 7
            && (scan.is(next, FAIR)
                || scan.is(next, &["sided", "sides", "identical", "cubical", ",", "("])
                || scan.toks.get(next).is_some_and(|t| t.used))
        {
            next += 1;
        }
        let labelled = at >= 2 && scan.low(at - 1) == ":" && scan.is(at - 2, &["dice"]);
        // "At least one die" counts dice in the event, not on the table.
        let counted = match scan.low(next) {
            "dice" => count >= 2,
            "die" => count == 1,
            _ => false,
        };
        let open = scan.seq(at + 1, &["or", "more"]) || scan.seq(at + 1, &["or", "fewer"]);
        if (counted && amount(scan, at).is_none() && !open) || labelled {
            dice = Some(usize::try_from(count).ok()?);
            scan.take(at);
            break;
        }
    }
    let dice = dice?;
    let outcomes = sides.checked_pow(u32::try_from(dice).ok()?)?;
    if !(1..=8).contains(&dice) || !(2..=20).contains(&sides) || outcomes > OUTCOMES {
        return None;
    }
    // "The three numbers shown" names the dice again.
    for at in 0..scan.toks.len() {
        #[rustfmt::skip]
        let shown = ["numbers", "faces", "dice", "scores", "outcomes", "results", "values", "rolls", "throws"];
        let again = scan.num(at).and_then(|n| usize::try_from(n).ok()) == Some(dice);
        if again && (at + 1..at + 3).any(|i| scan.is(i, &shown) && scan.sent(i) == scan.sent(at)) {
            scan.take(at);
        }
    }
    // "The red dice": some of them, not all.
    #[rustfmt::skip]
    const OURS: &[&str] = &[
        "the", "my", "your", "his", "her", "their", "our", "these", "those", "of", "all", "any",
        "each", "every", "a", "single", "with", "rolled", "thrown", "and", "when", "if", "two",
        "sided", "faced", "identical", "cubical",
    ];
    for at in 1..scan.toks.len() {
        let told = scan
            .toks
            .get(at - 1)
            .is_none_or(|tok| tok.used || tok.mark || tok.num.is_some());
        if scan.is(at, &["dice", "die"])
            && !told
            && !scan.is(at - 1, OURS)
            && !scan.is(at - 1, FAIR)
        {
            return None;
        }
    }
    // The stretch that states the event: from the question word to the end
    // of its sentence, or to the word that turns to what is known.
    let sentence = scan.bounds(scan.sent(asked));
    let turn = (asked..sentence.end).find(|at| {
        scan.is(
            *at,
            &[
                "given", "if", "knowing", "when", "provided", "assuming", "since",
            ],
        )
    });
    let asks = |at: usize| (asked..turn.unwrap_or(sentence.end)).contains(&at);
    let mut events: Vec<(Event, bool)> = Vec::new();
    // A total: a word for adding and the number it leads to.
    #[rustfmt::skip]
    const ADDS: &[&str] = &[
        "sum", "sums", "summed", "total", "totals", "totalled", "totaled", "add", "adds", "added",
        "adding", "together",
    ];
    #[rustfmt::skip]
    const SHIFTS: &[&str] = &[
        "least", "most", "more", "less", "than", "greater", "fewer", "over", "under", "above",
        "below", "not", "or", "even", "odd", "between", "exceeds", "multiple", "divisible",
    ];
    for at in 0..scan.toks.len() {
        if !scan.is(at, ADDS) {
            continue;
        }
        let Some(end) = (at + 1..at + 9).find(|i| scan.num(*i).is_some()) else {
            continue;
        };
        // The words between only lead up to the number. Any other word there
        // may say "more than" in its own way: "the sum beats 11".
        #[rustfmt::skip]
        const UP: &[&str] = &[
            "is", "was", "are", "were", "be", "to", "up", "of", "equals", "equal", "=", ":",
            "comes", "came", "come", "exactly", "precisely", "the", "a", "all", "both", "its",
            "their", "dice", "faces", "numbers", "scores", "values", "points", "pips", "spots",
            "shown", "rolled", "thrown", "reported", "given", "score", "makes", "made", "gives",
            "gave", "turned", "out", "being", "on", "three", "two", "four", "five", "and",
            "together", "sum", "total", "result", "you", "we", "get", "them", "these", "those",
            "been", "has", "have", "that", "which", "just",
        ];
        let leads = (at + 1..end).all(|i| scan.is(i, UP) && !scan.is(i, SHIFTS));
        if scan.sent(end) != scan.sent(at) || !leads {
            continue;
        }
        if events
            .iter()
            .any(|(event, _)| matches!(event, Event::Sum(_)))
        {
            return None;
        }
        if !asks(end) && !granted(scan, scan.bounds(scan.sent(at))) {
            return None;
        }
        events.push((Event::Sum(Test::Is(Cmp::Eq, scan.num(end)?)), asks(end)));
        scan.take(at);
        scan.take(end);
    }
    // "I rolled 10 altogether": the total before its word.
    for at in 0..scan.toks.len() {
        let after = scan.low(at + 1) == "altogether"
            || scan.seq(at + 1, &["in", "total"])
            || scan.seq(at + 1, &["in", "all"]);
        let rolled = (scan.back(at)..at)
            .any(|i| scan.is(i, &["rolled", "roll", "rolls", "threw", "got", "scored"]));
        let total = scan
            .num(at)
            .filter(|n| after && rolled && usize::try_from(*n) != Ok(dice));
        let Some(total) = total.filter(|_| {
            amount(scan, at).is_none() && !(scan.back(at)..at).any(|i| scan.is(i, SHIFTS))
        }) else {
            continue;
        };
        if events
            .iter()
            .any(|(event, _)| matches!(event, Event::Sum(_)))
        {
            return None;
        }
        if !asks(at) && !granted(scan, scan.bounds(scan.sent(at))) {
            return None;
        }
        events.push((Event::Sum(Test::Is(Cmp::Eq, total)), asks(at)));
        scan.take_all(at..at + 2);
    }
    // How many dice show a face: the count first, then the face.
    let mut stated = None;
    for at in 0..scan.toks.len() {
        let Some(count) = scan.num(at).and_then(|n| usize::try_from(n).ok()) else {
            continue;
        };
        let cmp = match amount(scan, at) {
            Some(cmp) => {
                let words = if cmp == Cmp::Eq { 1 } else { 2 };
                scan.take_all(at.saturating_sub(words)..at);
                cmp
            }
            None if at > 0 && scan.low(at - 1) == "minimum" => {
                scan.take(at - 1);
                Cmp::Ge
            }
            None if scan.seq(at + 1, &["or", "more"]) => {
                scan.take_all(at + 1..at + 3);
                Cmp::Ge
            }
            None => continue,
        };
        if stated.replace((cmp, count, at)).is_some() {
            return None;
        }
        scan.take(at);
    }
    // "I will reveal one fact": no face.
    let faces: Vec<usize> = (0..scan.toks.len())
        .filter(|at| scan.num(*at).is_some())
        .filter(|at| {
            scan.low(*at) != "one"
                || !scan.is(
                    at + 1,
                    &["fact", "thing", "clue", "hint", "roll", "throw", "go"],
                )
        })
        .collect();
    match faces.as_slice() {
        [] if stated.is_none() => {}
        [at] => {
            let face = scan.num(*at).filter(|face| (1..=sides).contains(face))?;
            let (start, end) = (scan.back(*at), scan.fore(*at));
            // The face has to be seen: "shows a 5", "a 6 is rolled".
            #[rustfmt::skip]
            const SEEN: &[&str] = &[
                "show", "shows", "showing", "showed", "shown", "land", "lands", "landed", "landing",
                "come", "comes", "came", "turn", "turns", "turned", "appear", "appears", "appeared",
                "display", "displays", "is", "are", "was", "were", "be", "being", "rolled", "thrown",
                "roll", "rolls", "on", "face", "faces", "get", "gets", "got", "see", "seen", "has",
                "have", "gives", "among", "include", "includes", "contain", "contains",
            ];
            if !(start..end).any(|i| scan.is(i, SEEN)) {
                return None;
            }
            let (cmp, count) = match stated {
                Some((cmp, count, said)) => {
                    // The count and the face are said in one breath.
                    if asks(said) != asks(*at) || scan.sent(said) != scan.sent(*at) {
                        return None;
                    }
                    (cmp, count)
                }
                None => {
                    let every = (start..end).any(|i| scan.is(i, &["all", "each", "every", "both"]));
                    let none = (start..end)
                        .filter(|i| scan.is(*i, &["no", "none", "neither"]))
                        .count();
                    let any = (start..end).any(|i| scan.low(i) == "any");
                    let plain = *at > 0 && scan.is(*at - 1, &["a", "an"]);
                    match (every, none, any, plain) {
                        (true, 0, false, _) => (Cmp::Eq, dice),
                        (false, 1, false, _) => (Cmp::Eq, 0),
                        (false, 0, true, _) | (false, 0, false, true) => (Cmp::Ge, 1),
                        _ => return None,
                    }
                }
            };
            // A denial next to a stated count is not read.
            let sentence = scan.bounds(scan.sent(*at));
            let denied = scan.denials(sentence.clone());
            let expected = usize::from(stated.is_none() && cmp == Cmp::Eq && count == 0);
            if denied.len() != expected || count > dice {
                return None;
            }
            for place in denied {
                scan.take(place);
            }
            for inner in sentence {
                if scan.is(inner, &["any", "every", "both"]) {
                    scan.take(inner);
                }
            }
            let mask = 1u32.checked_shl(u32::try_from(face).ok()?)?;
            events.push((Event::Count(mask, cmp, count), asks(*at)));
            scan.take(*at);
        }
        _ => return None,
    }
    for at in 0..scan.toks.len() {
        // "Hidden under a cup": where the dice lie.
        if scan.seq(at, &["hidden", "under"])
            || scan.seq(at, &["under", "a"])
            || scan.seq(at, &["under", "the"])
        {
            scan.take(at);
        }
        let thrown = scan.is(at, &["throw", "throws"]) && !scan.is(at + 1, &["away", "out"]);
        // "Told only that the faces sum to 9": nothing else is known.
        // "Rolled once": how the numbers came about.
        if scan.low(at) == "once" && at > 0 && scan.is(at - 1, &["rolled", "thrown", ","]) {
            scan.take(at);
        }
        let merely = scan.low(at) == "only" && scan.is(at + 1, &["that", "this"]);
        if shows(scan, at) || thrown || merely {
            scan.take(at);
        }
    }
    // "Given that total" with no total stated leaves the question open.
    let summed = events
        .iter()
        .any(|(event, _)| matches!(event, Event::Sum(_)));
    let hangs = scan
        .toks
        .iter()
        .any(|tok| !tok.used && matches!(tok.low.as_str(), "total" | "sum" | "sums"));
    if hangs && !summed {
        return None;
    }
    let (wanted, given): (Vec<_>, Vec<_>) = events.into_iter().partition(|(_, asked)| *asked);
    // "With this information" and none given.
    #[rustfmt::skip]
    let points = scan.has(&["information", "announcement", "report", "told", "knowing", "known", "know", "given"]);
    if points && given.is_empty() {
        return None;
    }
    if wanted.len() != 1 || !scan.idle(ALLOWED) {
        return None;
    }
    let wanted = Event::All(wanted.into_iter().map(|(event, _)| event).collect());
    let given = Event::All(given.into_iter().map(|(event, _)| event).collect());
    let (mut hits, mut base) = (0u128, 0u128);
    let mut roll = vec![1u64; dice];
    for _ in 0..outcomes {
        if given.holds(&roll)? {
            base += 1;
            hits += u128::from(wanted.holds(&roll)?);
        }
        // Step to the next outcome like an odometer.
        for face in roll.iter_mut().rev() {
            if *face < sides {
                *face += 1;
                break;
            }
            *face = 1;
        }
    }
    fraction(hits, base)
}
