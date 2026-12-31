//! Statements about what divides a number, read loosely: a word for
//! dividing, the list of numbers next to it, and how many of them count.
use super::cond::{Cmp, Cond};
use super::scan::Scan;

/// Verbs that throw numbers out rather than keep them.
pub(super) const DROPS: &[&str] = &[
    "away",
    "unless",
    "excluding",
    "exclude",
    "excludes",
    "except",
    "skip",
    "skips",
    "skipping",
    "discard",
    "discards",
    "discarding",
    "omit",
    "omits",
    "omitting",
    "ignoring",
    "ignore",
    "remove",
    "removes",
    "removing",
    "drop",
    "drops",
    "dropping",
    "reject",
    "rejects",
    "rejecting",
    "delete",
    "deletes",
    "strike",
    "cross",
];

/// What may stand between "divisible by" and the divisors.
#[rustfmt::skip]
const QUANT: &[&str] = &[
    "by", "of", "at", "least", "or", "more", "any", "either", "the", "numbers", "number",
    "following", "each", "all", "both", "every", "none", "neither", "only", "just", "precisely",
    "exactly", "some", "from", "these", "those", "them", "a", "an", "whole", "integer", "evenly",
    "one", "two", "three", "four", "five", "six", "is", "enough", "sufficient", "suffices",
    "several", "among", "values",
];

fn small(word: &str) -> Option<usize> {
    ["zero", "one", "two", "three", "four", "five", "six"]
        .iter()
        .position(|w| *w == word)
}

/// How many of `n` divisors must divide, from the words around the list.
fn quantity(words: &[&str], joiner: &str, n: usize, denied: bool) -> Option<(Cmp, usize)> {
    let has = |word: &str| words.contains(&word);
    let after = |cue: &[&str]| {
        let at = words.iter().position(|w| cue.contains(w))?;
        words.get(at + 1).and_then(|w| small(w))
    };
    // "At one of 6 and 9" has lost a word.
    if has("at") && !has("least") && !has("most") {
        return None;
    }
    let stated = if has("least") {
        Some((Cmp::Ge, after(&["least"])?))
    } else if let Some(count) = after(&["exactly", "only", "just", "precisely"]) {
        Some((Cmp::Eq, count))
    } else if let Some(at) = words.windows(2).position(|pair| pair == ["or", "more"]) {
        // "Two or more of".
        Some((Cmp::Ge, small(words.get(at.checked_sub(1)?)?)?))
    } else if words
        .iter()
        .any(|word| small(word).is_some_and(|count| count != 1 && count != n))
    {
        // "Two of 4, 6 and 9": at least, or exactly?
        return None;
    } else {
        None
    };
    if let Some((cmp, count)) = stated {
        // "Not at least one of" is not a plain way to say anything.
        return (!denied && n >= 2 && (1..=n).contains(&count)).then_some((cmp, count));
    }
    let any = has("any") || has("either") || has("some");
    let all = has("all") || has("each") || has("every") || has("both");
    let none = has("none") || has("neither");
    if has("both") && n != 2 {
        return None;
    }
    Some(match (denied, any, all, none) {
        (false, true, false, false) if n >= 2 => (Cmp::Ge, 1),
        (true, true, false, false) if n >= 2 => (Cmp::Eq, 0),
        (false, false, true, false) if n >= 2 && joiner != "or" => (Cmp::Eq, n),
        (false, false, false, true) if n >= 2 => (Cmp::Eq, 0),
        (false, false, false, false) => match (joiner, n) {
            (_, 1) => (Cmp::Eq, 1),
            ("or", _) => (Cmp::Ge, 1),
            ("and", _) => (Cmp::Eq, n),
            _ => return None,
        },
        (true, false, false, false) => match (joiner, n) {
            (_, 1) | ("or" | "nor", _) => (Cmp::Eq, 0),
            _ => return None,
        },
        _ => return None,
    })
}

/// Whether the words before a list say how many of its numbers count.
fn quantified(words: &[String]) -> bool {
    words.iter().any(|word| {
        small(word).is_some()
            || matches!(
                word.as_str(),
                "any" | "either" | "some" | "all" | "each" | "every" | "both" | "none" | "neither"
            )
    })
}

/// A list of numbers starting at `at`: "6, 10 and 15", "10, by 14 or by 35".
/// Returns the numbers, the closing joiner and where the list ends.
///
/// `some` says that only so many of them count. Then "one of 6, 10 and 15 and
/// by 4" holds two tests, and where the first one ends is not certain.
fn list(scan: &mut Scan, at: usize, some: bool) -> Option<(Vec<u64>, &'static str, usize)> {
    let mut out = Vec::new();
    let mut joiner = "";
    let mut end = at;
    loop {
        out.push(scan.num(end)?);
        scan.take(end);
        end += 1;
        let mut next = end;
        let mut said = "";
        while next < end + 4 && scan.sent(next) == scan.sent(at) {
            match scan.low(next) {
                "or" => said = "or",
                "and" => said = "and",
                "nor" => said = "nor",
                "," | "by" | "of" => {}
                _ => break,
            }
            next += 1;
        }
        let digits = |scan: &Scan, at: usize| {
            scan.num(at).is_some() && scan.low(at).starts_with(|c: char| c.is_ascii_digit())
        };
        if next == end || !digits(scan, next) || out.len() >= 8 {
            break;
        }
        let again = (end..next).any(|i| scan.is(i, &["by", "of"]));
        if some && (again || (!joiner.is_empty() && !said.is_empty())) {
            return None;
        }
        if !said.is_empty() {
            // "4, 6 or 9 and 12" does not say how the parts combine.
            if !joiner.is_empty() && joiner != said {
                return None;
            }
            joiner = said;
        }
        scan.take_all(end..next);
        end = next;
    }
    (!out.contains(&0)).then_some((out, joiner, end))
}

/// Where "nothing is left over", said after a division, ends.
fn nothing(scan: &Scan, at: usize) -> Option<usize> {
    let left = if scan.low(at + 1) == "is" {
        at + 2
    } else {
        at + 1
    };
    let remains = scan.is(left, &["left", "remains", "remaining"]);
    (scan.low(at) == "nothing" && remains).then(|| {
        if scan.low(left + 1) == "over" {
            left + 2
        } else {
            left + 1
        }
    })
}

/// Every statement about what divides the number, taken out of the text.
/// `None` when one of them cannot be read with certainty.
pub(super) fn divisions(scan: &mut Scan) -> Option<Vec<Cond>> {
    let mut out = Vec::new();
    // "99 goes into the number exactly".
    for at in 1..scan.toks.len() {
        let number = ["number", "integer", "it", "n", "total"];
        let into = scan.is(at, &["go", "goes"])
            && scan.num(at - 1).is_some()
            && (at + 1..at + 6).any(|i| scan.is(i, &number) && scan.sent(i) == scan.sent(at));
        if into
            && (scan.low(at + 1) == "into"
                || scan.seq(at + 1, &["evenly", "into"])
                || scan.seq(at + 1, &["exactly", "into"]))
        {
            if let Some(tok) = scan.toks.get_mut(at) {
                tok.low = "divides".to_string();
            }
        }
    }
    for at in 0..scan.toks.len() {
        let cue = scan.low(at).to_string();
        if scan.toks.get(at).is_some_and(|tok| tok.used) {
            continue;
        }
        // "Have 4, 6 or 9 as a divisor": the list comes first here too.
        let role = matches!(cue.as_str(), "divisor" | "divisors" | "factor" | "factors")
            && at >= 2
            && scan.low(at - 2) == "as"
            && scan.is(at - 1, &["a", "an", "its"]);
        let verb = role || matches!(cue.as_str(), "divides" | "divide");
        // "Dividing the number by 72 leaves no remainder".
        if matches!(cue.as_str(), "dividing" | "divided" | "divide") {
            let by =
                (at + 1..at + 5).find(|i| scan.low(*i) == "by" && scan.sent(*i) == scan.sent(at));
            let rest = by.map_or(0..0, |by| {
                by + 2..scan.bounds(scan.sent(at)).end.min(by + 9)
            });
            let clean = rest.clone().find(|i| {
                scan.seq(*i, &["no", "remainder"])
                    || scan.seq(*i, &["without", "remainder"])
                    || scan.seq(*i, &["no", "rest"])
                    || nothing(scan, *i).is_some()
            });
            let number = by.and_then(|by| scan.num(by + 1));
            if let (Some(by), Some(clean), Some(number)) = (by, clean, number) {
                let things = [
                    "the", "this", "that", "it", "number", "integer", "whole", "n", "is",
                ];
                if !(at + 1..by).all(|i| scan.is(i, &things)) {
                    return None;
                }
                let plain = [
                    "leaves", "leave", "gives", "there", "is", "with", "it", "and", "you", "get",
                    ",",
                ];
                let start = scan.back(at);
                if number == 0
                    || !(by + 2..clean).all(|i| scan.is(i, &plain))
                    || !scan.denials(start..at).is_empty()
                {
                    return None;
                }
                scan.take_all(at..nothing(scan, clean).unwrap_or(clean + 2));
                out.push(Cond::Divides(vec![number], Cmp::Eq, 1));
                continue;
            }
        }
        if !verb
            && !matches!(
                cue.as_str(),
                "divisible" | "multiple" | "multiples" | "divided"
            )
        {
            continue;
        }
        let start = scan.back(at);
        let mut words: Vec<String> = Vec::new();
        let mut first = at + 1;
        while first < at + 10 && scan.sent(first) == scan.sent(at) {
            let low = scan.low(first);
            let counts =
                small(low).is_some() && matches!(scan.low(first + 1), "of" | "or" | "number");
            if scan.num(first).is_some() && !counts {
                break;
            }
            if !(QUANT.contains(&low) || matches!(low, ":" | "(")) {
                break;
            }
            words.push(low.to_string());
            first += 1;
        }
        let (numbers, joiner, mut end, mut denied);
        // "Divides evenly by 88" is said of the number, like "divisible".
        let verb = verb && !words.iter().any(|word| word == "by");
        if scan.num(first).is_some() && !verb {
            // A denial belongs to the test it stands right before.
            if !scan.direct(start..at) {
                return None;
            }
            denied = scan.denials(start.max(at.saturating_sub(5))..at);
            let drops: Vec<usize> = (start.max(at.saturating_sub(8))..at)
                .filter(|i| scan.is(*i, DROPS))
                .collect();
            for drop in &drops {
                // "Throw away", "take away".
                let verbs = [
                    "throw", "throws", "thrown", "take", "takes", "taken", "toss", "cast",
                ];
                if scan.low(*drop) == "away" && *drop > 0 && scan.is(drop - 1, &verbs) {
                    scan.take(drop - 1);
                }
                // "Unless it is a multiple of 8, in which case it wins
                // nothing": the denial says the same again.
                if scan.is(*drop, &["unless", "except"]) {
                    let rest = first..scan.bounds(scan.sent(at)).end;
                    let next = rest.clone().skip(1).find(|i| {
                        scan.is(
                            *i,
                            &["divisible", "multiple", "multiples", "divided", "divides"],
                        )
                    });
                    let again = scan.denials(rest.start..next.unwrap_or(rest.end));
                    if let ([again], None) = (again.as_slice(), next) {
                        scan.take(*again);
                    }
                }
            }
            // "Not opened: any crate with a number divisible by 4."
            let head = scan.bounds(scan.sent(at)).start;
            if scan.low(head) == "not"
                && (head + 2..head + 4).any(|i| scan.low(i) == ":")
                && !denied.contains(&head)
            {
                if scan.toks.get(head).is_some_and(|tok| tok.used) {
                    return None;
                }
                denied.push(head);
            }
            denied.extend(drops);
            scan.take_all(at..first);
            (numbers, joiner, end) = list(scan, first, quantified(&words))?;
        } else if verb {
            // "at least one of 4, 6 and 10 divides it", "12 does not divide it".
            let mut last = if role { at - 2 } else { at };
            while !role && last > start && scan.num(last - 1).is_none() && last + 4 > at {
                last -= 1;
            }
            let mut from = last.checked_sub(1)?;
            scan.num(from)?;
            // The list may hold an "and", which ends a clause elsewhere.
            let start = scan.bounds(scan.sent(at)).start;
            while from > start {
                let before = scan.low(from - 1);
                if scan.num(from - 1).is_some() || matches!(before, "," | "or" | "and" | "nor") {
                    from -= 1;
                } else {
                    break;
                }
            }
            while scan.num(from).is_none() {
                from += 1;
            }
            let mut lead = from;
            while lead > start && lead + 6 > from && QUANT.contains(&scan.low(lead - 1)) {
                lead -= 1;
                words.insert(0, scan.low(lead).to_string());
            }
            denied = scan.denials(last..at);
            denied.extend(scan.denials(scan.back(lead)..lead));
            scan.take_all(lead..from);
            let read = list(scan, from, quantified(&words))?;
            if read.2 != last {
                return None;
            }
            (numbers, joiner) = (read.0, read.1);
            scan.take_all(last..at + 1);
            end = at + 1;
            // "... divides the number exactly".
            for after in end..(end + 6).min(scan.toks.len()) {
                if scan.is(after, &["exactly", "evenly"]) && scan.sent(after) == scan.sent(at) {
                    scan.take(after);
                }
            }
        } else {
            return None;
        }
        // "(at least one of the three)": a note on how the list is meant.
        if scan.low(end) == "(" {
            let close = (end + 1..end + 12).find(|i| scan.low(*i) == ")")?;
            let mut note = Vec::new();
            for inner in end + 1..close {
                let low = scan.low(inner);
                if !QUANT.contains(&low) {
                    return None;
                }
                // "of the three": the count has to be that of the list.
                let count = small(low).filter(|_| scan.is(inner - 1, &["the", "these", "those"]));
                if count.is_some_and(|count| count != numbers.len()) {
                    return None;
                }
                if count.is_none() {
                    note.push(low.to_string());
                }
            }
            // "One of them is enough" says that any will do.
            if note
                .iter()
                .any(|w| matches!(w.as_str(), "enough" | "sufficient" | "suffices" | "several"))
            {
                note.retain(|w| w != "one");
                note.push("any".to_string());
            }
            if note
                .iter()
                .any(|w| matches!(w.as_str(), "least" | "any" | "either" | "exactly"))
            {
                words.extend(note);
                scan.take_all(end..close + 1);
                end = close + 1;
            }
        }
        // "divisible by 99 without remainder" adds nothing.
        for tail in [
            &["without", "remainder"][..],
            &["without", "rest"],
            &["without", "a", "remainder"],
            &["with", "no", "remainder"],
            &["exactly"],
            &["evenly"],
        ] {
            if scan.seq(end, tail) {
                scan.take_all(end..end + tail.len());
            }
        }
        // "Numbers divisible by 8 are excluded".
        let mut out_at = end;
        while scan.is(
            out_at,
            &[
                "are", "is", "get", "gets", "be", "must", "will", "should", "then",
            ],
        ) {
            out_at += 1;
        }
        #[rustfmt::skip]
        let gone = [
            "excluded", "removed", "dropped", "discarded", "ignored", "skipped", "omitted",
            "rejected", "disregarded",
        ];
        if out_at > end && scan.sent(out_at) == scan.sent(at) && scan.is(out_at, &gone) {
            denied.push(out_at);
        }
        if denied.len() > 1 {
            return None;
        }
        for place in &denied {
            scan.take(*place);
        }
        scan.take(at);
        // "exactly divisible", "evenly divided": said of the division.
        if at > 0 && scan.is(at - 1, &["exactly", "evenly"]) {
            scan.take(at - 1);
        }
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let (cmp, count) = quantity(&words, joiner, numbers.len(), !denied.is_empty())?;
        out.push(Cond::Divides(numbers, cmp, count));
    }
    // "... but not by 9" goes on from a statement before it.
    for at in 0..scan.toks.len() {
        let goes_on = scan.low(at) == "not"
            && scan.toks.get(at).is_some_and(|tok| !tok.used)
            && scan.is(at + 1, &["by", "of"]);
        if !goes_on {
            continue;
        }
        if out.is_empty() {
            return None;
        }
        let first = if scan.low(at + 2) == ":" {
            at + 3
        } else {
            at + 2
        };
        let (numbers, joiner, _) = list(scan, first, false)?;
        if numbers.len() > 1 && joiner != "or" {
            return None;
        }
        scan.take_all(at..first);
        out.push(Cond::Divides(numbers, Cmp::Eq, 0));
    }
    Some(out)
}
