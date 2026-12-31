//! Digit puzzles read loosely: a code fixed by statements about its digits,
//! and a number in which letters stand for unknown digits. Each statement
//! is found by what it must contain (two places and a relation, a total, a
//! divisor) and everything left over has to be harmless.
use super::codes::form;
use super::cond::{self, Cmp, Cond, Pos, Test};
use super::figures::differ;
use super::scan::Scan;

/// A digit place named at `at`, counted from the left, and where the name
/// ends.
fn place(scan: &Scan, at: usize, length: usize) -> Option<(usize, usize)> {
    const ORDINALS: [&str; 6] = ["first", "second", "third", "fourth", "fifth", "sixth"];
    const SHORT: [&str; 6] = ["1st", "2nd", "3rd", "4th", "5th", "6th"];
    let low = scan.low(at);
    let mut end = at + 1;
    // "Digit three": a place, not a value.
    let numbered = (low == "digit")
        .then(|| scan.num(at + 1))
        .flatten()
        .filter(|_| scan.sent(at + 1) == scan.sent(at));
    if let Some(count) = numbered {
        let index = usize::try_from(count).ok()?.checked_sub(1)?;
        return (index < length).then_some((index, at + 2));
    }
    let index = if scan.seq(at, &["second", "to", "last"]) || scan.seq(at, &["next", "to", "last"])
    {
        end = at + 3;
        length.checked_sub(2)?
    } else if let Some(index) = ORDINALS.iter().position(|w| *w == low) {
        index
    } else if let Some(index) = SHORT.iter().position(|w| *w == low) {
        index
    } else {
        let from_right = match low {
            "last" | "final" | "units" | "ones" | "rightmost" => 0,
            "penultimate" | "tens" => 1,
            "hundreds" => 2,
            "thousands" => 3,
            "leftmost" | "leading" => length.checked_sub(1)?,
            _ => return None,
        };
        length.checked_sub(from_right + 1)?
    };
    if scan.is(
        end,
        &["digit", "number", "figure", "one", "place", "position"],
    ) {
        end += 1;
    } else if matches!(
        low,
        "ones" | "tens" | "units" | "hundreds" | "thousands" | "leading"
    ) {
        // "Four different ones": not the ones place without "digit".
        return None;
    }
    (index < length).then_some((index, end))
}

/// Skip the small words that may stand before a place.
fn article(scan: &Scan, mut at: usize) -> usize {
    while scan.is(
        at,
        &[
            "the", "its", "of", "that", "my", "than", "to", "value", "digit", "in",
        ],
    ) && !(scan.low(at) == "digit" && scan.num(at + 1).is_some())
    {
        at += 1;
    }
    at
}

/// One statement that starts with a digit place: "the first digit is three
/// times the last digit". Returns the condition and where it ends.
fn relation(scan: &Scan, at: usize, length: usize) -> Option<(Cond, usize)> {
    let (first, mut next) = place(scan, at, length)?;
    let linear = |terms: Vec<(usize, i64)>, constant: i64| {
        let terms = terms
            .into_iter()
            .map(|(place, weight)| (Pos::Left(place), weight));
        Cond::Linear(terms.collect(), constant, Cmp::Eq)
    };
    if scan.low(next) == "exceeds" {
        let (second, after) = place(scan, article(scan, next + 1), length)?;
        let by = i64::try_from(scan.num(after + 1).filter(|_| scan.low(after) == "by")?).ok()?;
        return Some((linear(vec![(first, 1), (second, -1)], -by), after + 2));
    }
    let verbs = [
        "is", "equals", "equal", "to", "=", ":", "was", "be", "must", "always", "being",
    ];
    let mut said = false;
    while next < at + 6 && scan.is(next, &verbs) {
        said = true;
        next += 1;
    }
    // "The double of".
    if scan.low(next) == "the" && scan.is(next + 1, &["double", "triple", "half"]) {
        next += 1;
    }
    // "Second digit 3 greater than the third": no verb, but an amount.
    let amount = scan.num(next).is_some() || scan.is(next, &["twice", "double", "half", "triple"]);
    if !said && !amount {
        return None;
    }
    // A multiple: "twice", "three times", "3 x", "half".
    let times = match scan.low(next) {
        "twice" | "double" => Some((1, 2, next + 1)),
        "triple" | "treble" | "thrice" => Some((1, 3, next + 1)),
        "half" => Some((2, 1, next + 1)),
        _ => match (scan.num(next), scan.low(next + 1)) {
            (Some(k), "times" | "x" | "*") => Some((1, i64::try_from(k).ok()?, next + 2)),
            _ => None,
        },
    };
    if let Some((mine, theirs, mut after)) = times {
        // "Three times bigger than" is read two ways.
        if scan.is(
            after,
            &[
                "bigger", "larger", "greater", "more", "higher", "less", "smaller",
            ],
        ) {
            return None;
        }
        if scan.low(after) == "as" && scan.low(after + 2) == "as" {
            after += 3;
        }
        let (second, end) = place(scan, article(scan, after), length)?;
        return Some((linear(vec![(first, mine), (second, -theirs)], 0), end));
    }
    // A gap: "3 more than", "2 less than".
    if let Some(gap) = scan.num(next) {
        let gap = i64::try_from(gap).ok()?;
        let up = match scan.low(next + 1) {
            "more" | "greater" | "larger" | "bigger" | "higher" => true,
            "less" | "smaller" | "lower" | "fewer" => false,
            _ => return None,
        };
        if scan.low(next + 2) != "than" {
            return None;
        }
        let (second, end) = place(scan, article(scan, next + 2), length)?;
        let constant = if up { -gap } else { gap };
        return Some((linear(vec![(first, 1), (second, -1)], constant), end));
    }
    if scan.seq(next, &["the", "sum", "of"]) {
        let (second, after) = place(scan, article(scan, next + 3), length)?;
        if scan.low(after) != "and" {
            return None;
        }
        let (third, mut end) = place(scan, article(scan, after + 1), length)?;
        if scan.low(end) == "digits" {
            end += 1;
        }
        return Some((linear(vec![(first, 1), (second, -1), (third, -1)], 0), end));
    }
    if scan.is(next, &["odd", "even"]) {
        let test = Test::Even(scan.low(next) == "even");
        return Some((Cond::Digit(Pos::Left(first), test), next + 1));
    }
    // Another place, perhaps with something added: "fourth digit + 2".
    let same = if scan.seq(next, &["the", "same", "as"]) {
        next + 3
    } else {
        next
    };
    let (second, end) = place(scan, article(scan, same), length)?;
    let sign = match scan.low(end) {
        "+" | "plus" => -1,
        "-" | "minus" => 1,
        _ => return Some((linear(vec![(first, 1), (second, -1)], 0), end)),
    };
    let gap = i64::try_from(scan.num(end + 1)?).ok()?;
    Some((linear(vec![(first, 1), (second, -1)], sign * gap), end + 2))
}

/// A stated digit count, wherever one stands: "four-digit", "four digits".
fn stated(scan: &mut Scan) -> Option<Option<usize>> {
    let mut length = None;
    for at in 0..scan.toks.len() {
        let Some(count) = scan.num(at) else {
            continue;
        };
        // "No two digits the same" is no count.
        if count == 2 && at > 0 && scan.low(at - 1) == "no" {
            scan.take(at);
            continue;
        }
        let digits = scan.is(at + 1, &["digit", "digits"])
            || (scan.is(at + 1, &["different", "distinct"])
                && scan.is(at + 2, &["digit", "digits"]));
        if digits && scan.sent(at + 1) == scan.sent(at) {
            let count = usize::try_from(count).ok()?;
            if length
                .replace(count)
                .is_some_and(|earlier| earlier != count)
            {
                return None;
            }
            scan.take(at);
        }
    }
    // "Four different ones": the same count said of the digits again.
    for at in 0..scan.toks.len() {
        let again = scan.num(at).and_then(|n| usize::try_from(n).ok()) == length;
        let ones = ["ones", "figures", "numerals"];
        let said = scan.is(at + 1, &ones)
            || (scan.is(at + 1, &["different", "distinct"]) && scan.is(at + 2, &ones));
        if again && length.is_some() && said {
            scan.take(at);
        }
    }
    Some(length)
}

/// Whether some statement is about another code than the one asked for:
/// "the old code's first digit", "Bob's last digit". Whatever tells a code
/// apart has to be said where the code is first named.
fn foreign(scan: &Scan) -> bool {
    #[rustfmt::skip]
    const CODES: &[&str] = &["code", "codes", "pin", "combination", "passcode", "password", "number", "key"];
    #[rustfmt::skip]
    const FREE: &[&str] = &[
        "the", "this", "that", "a", "an", "my", "our", "its", "which", "what", "digit", "digits",
        "whole", "full", "complete", "correct", "secret", "right", "is", "of", "and", "whose",
        "exact", "single", "final", "hidden", "actual",
    ];
    let Some(first) = (0..scan.toks.len()).find(|at| scan.is(*at, CODES)) else {
        return false;
    };
    let opening = scan.bounds(scan.sent(first)).end;
    let told = |word: &str| (0..opening).any(|i| scan.low(i) == word);
    (opening..scan.toks.len()).any(|at| {
        let Some(tok) = scan.toks.get(at) else {
            return false;
        };
        let owns = tok.raw.ends_with("'s")
            && !matches!(tok.low.as_str(), "what" | "that" | "it" | "here" | "there")
            && !CODES.contains(&tok.low.as_str())
            && !scan.is(at + 1, &["note", "hint", "clue", "message"]);
        let theirs = scan.is(at, &["his", "her", "their", "your"]) && !told(&tok.low);
        let marks = scan.is(at + 1, CODES)
            && scan.sent(at + 1) == scan.sent(at)
            && !tok.mark
            && !FREE.contains(&tok.low.as_str());
        (owns || theirs || marks) && !told(&tok.low)
    })
}

/// A code fixed by statements about its digits.
pub(super) fn solve(scan: &Scan) -> Option<String> {
    #[rustfmt::skip]
    const ALLOWED: &[&str] = &[
        "what", "which", "digit", "digits", "all", "each", "every", "only", "this", "much", "few",
        "following", "these", "number", "given", "also", "its", "there", "rules", "conditions",
        "rule", "condition", "together", "when", "if", "died",
        "code", "pin", "passcode", "password", "combination", "key", "again", "entered", "typed",
        "opens", "open",
        "enter", "things", "looking", "look",
    ];
    if !scan.has(&["digit", "digits"]) || scan.find(&["how", "many"]).is_some() {
        return None;
    }
    #[rustfmt::skip]
    let asks = scan.has(&[
        "what", "which", "find", "determine", "identify", "work", "figure", "deduce", "can", "name",
        "tell", "give", "crack",
    ]);
    // Asking for the digits is asking for the code.
    if !asks && !matches!(scan.reply, Some(super::text::Reply::Digits(_))) {
        return None;
    }
    #[rustfmt::skip]
    let targets = [
        "code", "pin", "combination", "passcode", "password", "number", "key", "digits", "it",
        "sequence",
    ];
    if !scan.asks_about(&targets) {
        return None;
    }
    if foreign(scan) {
        return None;
    }
    let scan = &mut scan.clone();
    let length = stated(scan)??;
    if !(2..=6).contains(&length) || !form(scan.reply, length) {
        return None;
    }
    let last = scan.toks.last().map_or(0, |tok| tok.sent);
    let doubted = (0..=last)
        .filter(|sent| !scan.asking(*sent))
        .any(|sent| !scan.vouched(scan.bounds(sent)));
    if doubted {
        return None;
    }
    let mut conds = Vec::new();
    let mut at = 0;
    while at < scan.toks.len() {
        let free = scan.toks.get(at).is_some_and(|tok| !tok.used);
        if free && place(scan, at, length).is_some() {
            // "If the first digit is ..., the second is ...": a condition.
            let when = (scan.bounds(scan.sent(at)).start..at)
                .any(|i| scan.is(i, &["if", "unless", "whenever", "either"]));
            if when && !scan.asking(scan.sent(at)) {
                return None;
            }
            let (cond, end) = relation(scan, at, length)?;
            // A statement stops where a clause does.
            let stops = scan.toks.get(end).is_none_or(|tok| tok.mark)
                || scan.is(end, &["and", "but", "while", "whereas"])
                || scan.sent(end) != scan.sent(at);
            if !stops {
                return None;
            }
            conds.push(cond);
            scan.take_all(at..end);
            at = end;
        } else {
            at += 1;
        }
    }
    // The total of all digits: a word for adding and the number it leads to.
    #[rustfmt::skip]
    const ADDS: &[&str] = &[
        "sum", "sums", "add", "adds", "added", "adding", "total", "totals", "totalling",
        "totaling", "together",
    ];
    #[rustfmt::skip]
    const LEADS: &[&str] = &[
        "up", "to", "is", "of", "equals", "equal", "the", "digits", "digit", "its", "their", "all",
        ":", "gives", "give", "comes", "=", "i", "get", "we", "you", "they", "make", "makes",
        "them", "being", "a", "which", "whose", "that", "four", "three", "five", "six",
    ];
    let mut total = None;
    // "They come to 25 when added": the number comes first.
    for at in 2..scan.toks.len() {
        let when = scan.is(at + 1, &["when", "if"])
            && scan.low(at + 2) == "added"
            && scan.sent(at + 2) == scan.sent(at);
        let come = scan.low(at - 1) == "to" && scan.is(at - 2, &["come", "comes"])
            || scan.is(at - 1, &["give", "make"]);
        if let (Some(sum), true, true) = (scan.num(at), when, come) {
            if total.replace(sum).is_some() {
                return None;
            }
            scan.take_all(at - 2..at + 3);
        }
    }
    for at in 0..scan.toks.len() {
        if !scan.is(at, ADDS) || scan.toks.get(at).is_some_and(|tok| tok.used) {
            continue;
        }
        let mut end = at + 1;
        while end < at + 9 && scan.num(end).is_none() && scan.sent(end) == scan.sent(at) {
            let read = scan.toks.get(end).is_some_and(|tok| tok.used);
            // "Add them up and you get 12."
            let read =
                read || (scan.low(end) == "and" && scan.is(end + 1, &["you", "we", "get", "they"]));
            if !read && !scan.is(end, LEADS) && !scan.is(end, ADDS) {
                break;
            }
            end += 1;
        }
        let Some(sum) = scan.num(end).filter(|_| scan.sent(end) == scan.sent(at)) else {
            continue;
        };
        if total.replace(sum).is_some() {
            return None;
        }
        scan.take_all(at..end + 1);
    }
    if let Some(sum) = total {
        conds.push(Cond::Sum(Vec::new(), Test::Is(Cmp::Eq, sum)));
    }
    if differ(scan, false)? {
        conds.push(Cond::Different(None));
    }
    // "Which digits open it, in order?"
    for at in 2..scan.toks.len() {
        let closes =
            scan.sent(at + 1) != scan.sent(at) || scan.toks.get(at + 1).is_none_or(|tok| tok.mark);
        if scan.seq(at - 2, &[",", "in", "order"]) && closes && scan.asking(scan.sent(at)) {
            scan.take(at);
        }
    }
    // "Three things are known": a count of the statements, not a digit.
    for at in 0..scan.toks.len() {
        #[rustfmt::skip]
        let names = ["things", "clues", "facts", "hints", "rules", "conditions", "properties", "statements"];
        let named = (at + 1..at + 3).any(|i| scan.is(i, &names) && scan.sent(i) == scan.sent(at));
        if scan.num(at).is_some() && named {
            scan.take(at);
        }
    }
    if conds.len() < 2 || !scan.idle(ALLOWED) {
        return None;
    }
    let numeric = scan.has(&["number", "integer", "numeral"]);
    let total = 10u64.checked_pow(u32::try_from(length).ok()?)?;
    let mut found = Vec::new();
    let mut digits = vec![0u8; length];
    for value in 0..total {
        let mut rest = value;
        for slot in digits.iter_mut().rev() {
            *slot = (rest % 10) as u8;
            rest /= 10;
        }
        if cond::all(&conds, value, &digits)? {
            found.push(value);
            if found.len() > 2 {
                return None;
            }
        }
    }
    // Something called a number cannot start with zero; a code may. The
    // answer has to be the only one under the reading that applies.
    if numeric {
        found.retain(|value| *value >= total / 10);
    }
    match found.as_slice() {
        [only] => Some(format!("{only:0length$}")),
        _ => None,
    }
}
