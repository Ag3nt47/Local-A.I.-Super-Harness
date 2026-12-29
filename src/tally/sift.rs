//! Counting the whole numbers of a range that pass a list of tests, read
//! loosely: the range and each test are found by what they must contain (a
//! pair of bounds, a divisor list, a digit) wherever they stand.
use super::cond::{self, Cond};
use super::divide::{divisions, DROPS};
use super::figures::digit_tests;
use super::plain::stem;
use super::scan::Scan;
use super::text::Reply;

/// More candidates than this would take too long to test one by one.
const SPAN: u64 = 100_000;

/// Whether one test hangs on another: "if it is odd, it must be divisible
/// by 3", "divisible by 6 if divisible by 4".
fn ties(scan: &Scan) -> bool {
    #[rustfmt::skip]
    const TESTS: &[&str] = &[
        "odd", "even", "divisible", "multiple", "multiples", "divides", "divide", "divided",
        "digit", "digits",
    ];
    (0..scan.toks.len())
        .filter(|at| scan.is(*at, &["if", "whenever"]))
        .any(|at| {
            let sentence = scan.bounds(scan.sent(at));
            let tests =
                |range: std::ops::Range<usize>| range.into_iter().any(|i| scan.is(i, TESTS));
            let must = (at..sentence.end).find(|i| {
                scan.is(*i, &["must", "should"])
                    || scan.seq(*i, &["has", "to"])
                    || scan.seq(*i, &["have", "to"])
            });
            let ends = scan.fore(at).min(sentence.end);
            let must = must.filter(|must| *must >= ends);
            tests(sentence.start..at) && tests(at..sentence.end)
                || must.is_some_and(|must| tests(at..must) && tests(must..sentence.end))
        })
}

/// The range as (first, last, whether the ends are open to interpretation).
fn range(scan: &mut Scan) -> Option<(u64, u64, bool)> {
    let rest: Vec<usize> = (0..scan.toks.len())
        .filter(|at| scan.num(*at).is_some() && scan.low(*at) != "one")
        .collect();
    let value = |scan: &Scan, k: usize| rest.get(k).and_then(|at| scan.num(*at));
    let (&first, &second) = (rest.first()?, rest.get(1).or(rest.first())?);
    // "Included" has to be said of the range: right after it, or of its
    // ends by name. "Multiples of 8 are excluded" is something else.
    let ends = |scan: &Scan, at: usize| {
        let close = at > second && at <= second + 5 && scan.sent(at) == scan.sent(second);
        let test = (second..at).any(|i| {
            scan.toks
                .get(i)
                .is_some_and(|tok| tok.num.is_some() && i != second && !rest.contains(&i))
        });
        let start = at.saturating_sub(5);
        let limits = (start..at).any(|i| {
            scan.is(i, &["both", "ends", "endpoints", "limits", "bounds"]) || rest.contains(&i)
        });
        let lead = at < first && first <= at + 3;
        (close && !test) || limits || lead
    };
    let said = |scan: &Scan, words: &[&str]| {
        (0..scan.toks.len()).any(|at| {
            scan.toks.get(at).is_some_and(|tok| !tok.used) && scan.is(at, words) && ends(scan, at)
        })
    };
    let shut = said(scan, &["inclusive", "inclusively", "included", "including"]);
    let open = said(scan, &["exclusive", "exclusively", "excluded", "strictly"]);
    if shut && open {
        return None;
    }
    let (low, high, mut loose);
    let mut used = 2;
    if rest.len() == 1 {
        // "Positive integers not exceeding 300": only the kind rules out zero.
        if !scan.has(&["positive", "natural", "counting"]) {
            return None;
        }
        let bound = value(scan, 0)?;
        let leads: [(&[&str], u64); 10] = [
            (&["not", "exceeding"], 0),
            (&["up", "to"], 0),
            (&["at", "most"], 0),
            (&["less", "than", "or", "equal", "to"], 0),
            (&["no", "greater", "than"], 0),
            (&["not", "greater", "than"], 0),
            (&["no", "more", "than"], 0),
            (&["less", "than"], 1),
            (&["below"], 1),
            (&["under"], 1),
        ];
        let (lead, less) = leads
            .iter()
            .find(|(words, _)| first >= words.len() && scan.seq(first - words.len(), words))?;
        high = bound.checked_sub(*less)?;
        scan.take_all(first - lead.len()..first + 1);
        (low, loose, used) = (1, false, 1);
    } else if scan.is(first + 1, &["<=", "<"])
        && scan.is(first + 3, &["<=", "<"])
        && first + 4 == second
    {
        low = value(scan, 0)?.checked_add(u64::from(scan.low(first + 1) == "<"))?;
        high = value(scan, 1)?.checked_sub(u64::from(scan.low(first + 3) == "<"))?;
        loose = false;
        scan.take_all(first..second + 1);
    } else if value(scan, 1) == value(scan, 0).and_then(|v| v.checked_add(1)) && rest.len() >= 3 {
        // "1, 2, 3, ..., 50": a run that starts at its first number.
        let third = value(scan, 2)? == value(scan, 1)?.checked_add(1)? && rest.len() >= 4;
        used = if third { 4 } else { 3 };
        let last = *rest.get(used - 1)?;
        #[rustfmt::skip]
        const RUN: &[&str] = &[",", "...", "and", "so", "on", "up", "to", "etc", "through", "until", "all", "the", "way"];
        if !(first..last).all(|at| scan.num(at).is_some() || scan.is(at, RUN)) {
            return None;
        }
        (low, high, loose) = (value(scan, 0)?, value(scan, used - 1)?, false);
        scan.take_all(first..last + 1);
    } else {
        #[rustfmt::skip]
        const LINKS: &[&str] = &["to", "through", "thru", "until", "till", "up", "and", "-", "upto", ":", "the", "number", "including"];
        if second - first > 5 || !(first + 1..second).all(|at| scan.is(at, LINKS)) {
            return None;
        }
        let between = (first.saturating_sub(3)..first).find(|at| scan.low(*at) == "between");
        // "Up to and including 9999".
        let through = (first + 1..second).any(|at| scan.seq(at, &["to", "and", "including"]));
        let joined = !through && (first + 1..second).any(|at| scan.low(at) == "and");
        if joined != between.is_some() {
            return None;
        }
        (low, high, loose) = (
            value(scan, 0)?,
            value(scan, 1)?,
            between.is_some() && !shut && !open,
        );
        if let Some(between) = between {
            scan.take(between);
        }
        scan.take_all(first..second + 1);
    }
    // The ends named again: "(3000 and 6999 are included)".
    let mut inside = [false, false];
    for at in rest.iter().skip(used) {
        let again = scan.num(*at).filter(|v| *v == low || *v == high);
        // "1440 is inside" says so for this end alone.
        let local = scan.seq(at + 1, &["is", "inside"]) || scan.seq(at + 1, &["is", "counted"]);
        if again.is_none() || !(shut || open || local) {
            return None;
        }
        if local {
            if let Some(slot) = inside.get_mut(usize::from(again == Some(high))) {
                *slot = true;
            }
            scan.take_all(at + 1..at + 3);
        }
        scan.take(*at);
    }
    if inside == [true, true] {
        loose = false;
    }
    if shut || open {
        loose = false;
        let words = [
            "inclusive",
            "inclusively",
            "included",
            "including",
            "exclusive",
            "exclusively",
            "excluded",
            "strictly",
        ];
        for at in 0..scan.toks.len() {
            if scan.is(at, &words) && ends(scan, at) {
                scan.take(at);
            }
        }
        scan.take_words(&["both", "ends", "endpoints", "limits"]);
    }
    // Said of something else: a rule this reader does not know.
    if scan
        .toks
        .iter()
        .any(|tok| !tok.used && tok.low == "included")
    {
        return None;
    }
    if open {
        return Some((low.checked_add(1)?, high.checked_sub(1)?, false));
    }
    Some((low, high, loose))
}

pub(super) fn solve(scan: &Scan) -> Option<String> {
    #[rustfmt::skip]
    const ALLOWED: &[&str] = &[
        "how", "many", "what", "often", "which", "whole", "all", "each", "every", "any", "also", "if",
        "when", "such", "there", "total", "digit", "digits", "from", "number", "numbers", "count",
        "following", "conditions", "condition", "tests", "rules", "exactly", "these", "its",
        "given", "some", "only", "provided", "providing",
        "consist", "consists", "keep", "kept", "years", "year", "look", "looking", "consider",
        "considered", "take", "taken",
        "remain", "left", "filter", "test", "survive", "survives", "include", "includes",
        "element", "elements", "member", "members",
    ];
    if !matches!(scan.reply, None | Some(Reply::Number)) {
        return None;
    }
    let asks = scan.find(&["how", "many"]).is_some()
        || scan.find(&["how", "often"]).is_some()
        || scan.has(&["count"])
        || scan.find(&["number", "of"]).is_some();
    // "How many digits do they have" counts something else.
    let digits = ["digit", "digits", "pairs", "times", "ways"];
    let other = (0..scan.toks.len()).any(|at| {
        (scan.seq(at, &["how", "many"]) || scan.seq(at, &["number", "of"]))
            && scan.is(at + 2, &digits)
    });
    if !asks || other {
        return None;
    }
    // "Cross out the multiples of 12. How many are crossed out?" asks for
    // the numbers that go, not for those that stay.
    let last = scan.toks.last().map_or(0, |tok| tok.sent);
    let gone = |at: usize| {
        DROPS
            .iter()
            .any(|drop| drop.len() > 3 && stem(drop) == stem(scan.low(at)))
    };
    let asked = (0..=last)
        .rev()
        .find(|sent| scan.asking(*sent))
        .map_or(0..0, |sent| scan.bounds(sent));
    let how = asked.clone().find(|at| scan.seq(*at, &["how", "many"]));
    let told = (0..asked.start).any(|at| scan.is(at, DROPS));
    if told && how.is_some_and(|how| (how..asked.end).any(gone)) {
        return None;
    }
    let scan = &mut scan.clone();
    // "Start with the whole numbers": the range, not a first digit.
    for at in 0..scan.toks.len() {
        if scan.seq(at, &["start", "with", "the"]) || scan.seq(at, &["start", "from", "the"]) {
            scan.take(at);
        }
    }
    let mut conds = divisions(scan)?;
    let groups = conds.len();
    digit_tests(scan, &mut conds)?;
    let tests = groups
        + conds
            .iter()
            .skip(groups)
            .filter(|c| !matches!(c, Cond::Length(_)))
            .count();
    if tests == 0 {
        return None;
    }
    // "All three of these conditions", "both of these hold".
    for at in 0..scan.toks.len() {
        let names = [
            "conditions",
            "tests",
            "rules",
            "properties",
            "requirements",
            "criteria",
            "things",
        ];
        let near = (at + 1..at + 4).any(|i| scan.is(i, &names) && scan.sent(i) == scan.sent(at));
        if let (Some(count), true) = (scan.num(at).filter(|count| *count <= 9), near) {
            if usize::try_from(count) != Ok(tests) {
                return None;
            }
            scan.take(at);
        }
        if scan.low(at) == "both" && scan.is(at + 1, &["of", "hold", "conditions", "tests"]) {
            if tests != 2 {
                return None;
            }
            scan.take(at);
        }
        // "I only keep", "we only look at": says nothing about the tests.
        if scan.low(at) == "only"
            && scan.is(
                at + 1,
                &["keep", "look", "consider", "count", "take", "need", "want"],
            )
        {
            scan.take(at);
        }
    }
    let (low, high, loose) = range(scan)?;
    // "Are triangular": a test this reader does not know. What follows
    // "are" or "is" has to be read, or be a word that tests nothing.
    #[rustfmt::skip]
    const PLAIN: &[&str] = &[
        "a", "an", "the", "there", "in", "on", "at", "to", "from", "of", "also", "all", "both",
        "each", "called", "asked", "made", "written", "shown", "given", "taken", "kept", "known",
        "put", "you", "we", "they", "it", "those", "these", "them", "such", "then", "now", "so",
        "exactly", "evenly", "only", "just", "what", "how", "being", "as", "going", "counted",
    ];
    for at in 0..scan.toks.len() {
        let Some(next) = scan.toks.get(at + 1) else {
            continue;
        };
        let plain = next.used
            || next.mark
            || PLAIN.contains(&next.low.as_str())
            || next.low.ends_with("ed")
            || next.low.ends_with("ing")
            // "A number is good when ...": a name for passing the tests.
            || scan.is(at + 2, &["when", "if", "whenever"]);
        if scan.is(at, &["are", "is", "be", "being"]) && !plain {
            return None;
        }
    }
    let unwhole = [
        "fraction",
        "fractions",
        "real",
        "rational",
        "irrational",
        "complex",
    ];
    if ties(scan) || scan.has(&unwhole) {
        return None;
    }
    // "Contain the digit" and no digit after it.
    let bare = (0..scan.toks.len()).any(|at| {
        scan.seq(at, &["the", "digit"]) && scan.toks.get(at + 2).is_none_or(|tok| tok.num.is_none())
    });
    if bare || !scan.idle(ALLOWED) || low > high || high - low >= SPAN {
        return None;
    }
    let mut buffer = [0u8; 20];
    let mut count = 0u64;
    for value in low..=high {
        if cond::all(&conds, value, cond::digits(value, &mut buffer))? {
            // An end that fits makes the reading of the range matter.
            if loose && (value == low || value == high) {
                return None;
            }
            count += 1;
        }
    }
    // Nothing at all usually means a test was misread.
    (count > 0).then(|| count.to_string())
}
