//! Statements about the digits of a number, read loosely: odd or even, all
//! different, holding a digit.
use super::cond::{Cmp, Cond, Test};
use super::scan::Scan;

/// Whether the text says that all digits differ, in so many words or by
/// ruling out a repeat. The words that say so are taken out. `strict` asks
/// that the clause speak of digits. `None` when a clause about sameness
/// cannot be read with certainty.
pub(super) fn differ(scan: &mut Scan, strict: bool) -> Option<bool> {
    let mut found = false;
    for at in 0..scan.toks.len() {
        if scan.toks.get(at).is_some_and(|tok| tok.used || tok.mark) {
            continue;
        }
        let low = scan.low(at).to_string();
        // "At the same time" only joins two tests.
        if low == "same" && at >= 2 && scan.seq(at - 2, &["at", "the", "same", "time"]) {
            scan.take_all(at - 2..at + 2);
            continue;
        }
        let (start, end) = (scan.back(at), scan.fore(at));
        let about = !strict || (start..end).any(|i| scan.is(i, &["digit", "digits"]));
        match low.as_str() {
            "differ"
                if !(scan.is(at + 1, &["from", "and", ","])
                    || scan.sent(at + 1) != scan.sent(at)) => {}
            "different" | "distinct" | "unique" | "unequal" | "differ" => {
                if !about || !scan.denials(start..end).is_empty() {
                    return None;
                }
                scan.take(at);
                if scan.seq(at + 1, &["from", "one", "another"])
                    || scan.seq(at + 1, &["from", "each", "other"])
                {
                    scan.take_all(at + 1..at + 4);
                }
                if at > 0 && scan.is(at - 1, &["pairwise", "mutually"]) {
                    scan.take(at - 1);
                }
                found = true;
            }
            "repeat" | "repeats" | "repeated" | "repeating" | "twice" | "once" | "same"
            | "duplicate" | "duplicated" | "times" | "equal" | "alike" => {
                // "No two of them equal"; other equals are not about this.
                if matches!(low.as_str(), "equal" | "alike")
                    && !(start..at).any(|i| scan.seq(i, &["no", "two"]))
                {
                    continue;
                }
                let denied = scan.denials(start..end);
                // "two times", "more than once": only as part of a denial.
                let fits = match low.as_str() {
                    "times" => at > 0 && scan.low(at - 1) == "two",
                    "once" => at > 1 && scan.seq(at - 2, &["more", "than"]),
                    _ => true,
                };
                if !about || denied.len() != 1 || !fits {
                    return None;
                }
                // "Don't repeat every digit" still lets some repeat.
                if (at + 1..at + 3).any(|i| scan.is(i, &["every", "all", "each"])) {
                    return None;
                }
                for place in denied {
                    if scan.seq(place, &["no", "two"]) {
                        scan.take(place + 1);
                    }
                    scan.take(place);
                }
                scan.take(at);
                if low == "times" {
                    scan.take(at - 1);
                }
                if low == "once" {
                    scan.take_all(at - 2..at);
                }
                found = true;
            }
            _ => {}
        }
    }
    Some(found)
}

/// Tests on the digits: odd or even, all different, holding a digit.
pub(super) fn digit_tests(scan: &mut Scan, out: &mut Vec<Cond>) -> Option<()> {
    for at in 0..scan.toks.len() {
        if scan.toks.get(at).is_some_and(|tok| tok.used || tok.mark) {
            continue;
        }
        let low = scan.low(at).to_string();
        let (start, end) = (scan.back(at), scan.fore(at));
        match low.as_str() {
            "odd" | "even" => {
                // "could even be" is not about parity.
                let hedges = ["or", "could", "may", "might", "can", "would"];
                if low == "even" && at > 0 && scan.is(at - 1, &hedges) {
                    return None;
                }
                // Said of the digits or of their sum it is another test.
                let parts = ["digit", "digits", "sum", "place", "places", "position"];
                // "An even number of digits", "an even count".
                if scan.is(at + 1, &["number", "count"])
                    && (scan.low(at + 1) == "count" || scan.low(at + 2) == "of")
                {
                    return None;
                }
                let near = at.saturating_sub(4).max(start)..(at + 2).min(end);
                if near.into_iter().any(|i| scan.is(i, &parts)) {
                    return None;
                }
                // "Not even", "isn't odd": only these deny an adjective.
                let denied: Vec<usize> = scan
                    .denials(start.max(at.saturating_sub(3))..at)
                    .into_iter()
                    .filter(|i| {
                        matches!(scan.low(*i), "not" | "never" | "non")
                            || scan.low(*i).ends_with("n't")
                    })
                    .collect();
                if denied.len() > 1 {
                    return None;
                }
                for place in &denied {
                    scan.take(*place);
                }
                scan.take(at);
                out.push(Cond::Value(Test::Even(
                    (low == "even") == denied.is_empty(),
                )));
            }
            _ => {}
        }
    }
    if differ(scan, true)? {
        out.push(Cond::Different(None));
    }
    // A single digit named as one: "the digit 5", "a 7", "an 8".
    for at in 1..scan.toks.len() {
        let Some(digit) = scan.num(at).filter(|d| *d <= 9) else {
            continue;
        };
        // "At least one 3" is a way to say "a 3".
        let some = at >= 3 && scan.seq(at - 3, &["at", "least", "one"]);
        // "One of its digits is 0".
        let is = at >= 5
            && (scan.seq(at - 5, &["one", "of", "its", "digits", "is"])
                || scan.seq(at - 5, &["one", "of", "the", "digits", "is"]));
        if is && at >= 7 && scan.seq(at - 7, &["at", "least"]) {
            scan.take_all(at - 7..at - 5);
        }
        let named =
            (some || is || scan.is(at - 1, &["digit", "a", "an"])) && scan.low(at).len() == 1;
        if !named {
            continue;
        }
        let start = scan.back(at);
        // Said of one place ("ends in a 7") it is another test.
        #[rustfmt::skip]
        let places = [
            "first", "last", "final", "units", "unit", "tens", "hundreds", "thousands", "leading",
            "leftmost", "rightmost", "middle", "begins", "begin", "beginning", "starts", "start",
            "starting", "ends", "end", "ending", "initial", "second", "third", "fourth",
        ];
        if (start..scan.fore(at)).any(|i| scan.is(i, &places)) {
            return None;
        }
        // The number has to hold the digit, in so many words: "resembles
        // the digit 6" is not that.
        #[rustfmt::skip]
        let holds = [
            "contain", "contains", "containing", "include", "includes", "including", "has", "have",
            "having", "with", "hold", "holds", "feature", "features", "use", "uses", "using",
            "show", "shows", "appear", "appears", "appearing", "occur", "occurs", "occurring",
            "present", "somewhere", "anywhere", "inside", "among", "in", "there", "without", "no",
            "is", "lack", "lacks", "contained", "included", "used",
        ];
        if !(start..scan.fore(at)).any(|i| scan.is(i, &holds)) {
            return None;
        }
        // "Only the digit 7", "each digit is an 8" speak of every digit, "a 7
        // followed by a 3" of where the digits stand, "more 7s" of how many.
        #[rustfmt::skip]
        let more = [
            "each", "every", "all", "only", "solely", "just", "exclusively", "entirely", "purely",
            "nothing", "but", "both", "any", "or", "nor", "followed", "follow", "follows",
            "following", "preceded", "precedes", "before", "after", "then", "next", "beside",
            "alongside", "adjacent", "immediately", "directly", "right", "left", "twice", "once",
            "times", "exactly", "more", "fewer", "less", "between", "together", "made",
            "formed", "built", "composed", "written", "alone", "throughout",
        ];
        // What limits the digit may open the next clause: "a 7, then a 3".
        let till = (scan.fore(at) + 4).min(scan.bounds(scan.sent(at)).end);
        let free = |i: usize| scan.toks.get(i).is_some_and(|tok| !tok.used);
        if (start..till).any(|i| free(i) && scan.is(i, &more)) {
            return None;
        }
        let denied = scan.denials(start.max(at.saturating_sub(6))..at);
        if denied.len() > 1 {
            return None;
        }
        for place in &denied {
            scan.take(*place);
        }
        scan.take(at);
        if some {
            scan.take_all(at - 3..at);
        }
        // "Has the digit 1 inside", "digit 6 present".
        if scan.is(at + 1, &["inside", "present"]) {
            scan.take(at + 1);
        }
        let cmp = if denied.is_empty() { Cmp::Ge } else { Cmp::Eq };
        out.push(Cond::Holds(
            u8::try_from(digit).ok()?,
            cmp,
            usize::from(denied.is_empty()),
        ));
    }
    // "four-digit numbers", "its four digits".
    for at in 0..scan.toks.len() {
        let digits = scan.is(at + 1, &["digit", "digits"])
            || (scan.is(at + 1, &["different", "distinct"])
                && scan.is(at + 2, &["digit", "digits"]));
        if let (Some(count), true) = (scan.num(at), digits) {
            out.push(Cond::Length(usize::try_from(count).ok()?));
            scan.take(at);
        }
    }
    Some(())
}
