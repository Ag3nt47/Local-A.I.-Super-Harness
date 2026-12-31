//! The remainder of a sum of large powers, read loosely: the powers are
//! the words written with a power sign, the divisor is the one other
//! number, and it has to follow "by" or "mod".
use super::powers::reduce;
use super::scan::Scan;
use super::text::Reply;

/// Words for raising to a power.
const POWERS: &[&str] = &[
    "power",
    "powers",
    "exponent",
    "exponentiation",
    "raised",
    "raising",
];

fn power(word: &str) -> bool {
    re!(r"^\d{1,9}(?:\^|\*\*)\d{1,9}$").is_match(word)
}

pub(super) fn solve(scan: &Scan) -> Option<String> {
    #[rustfmt::skip]
    const ALLOWED: &[&str] = &[
        "what", "how", "which", "when", "remainder", "divided", "dividing", "divide", "division",
        "left",
        "over", "power", "powers", "raised", "sum", "total", "number", "rest", "if", "there",
        "after", "divisor", "divides", "whole", "means",
        "take", "back", "equal", "modular", "arithmetic", "indicates", "upon", "far", "long",
        "huge", "big", "print", "exponentiation", "exponent", "exponents", "denotes", "denote",
        "sign", "symbol",
        "mean", "meaning", "raising", "raise", "caret", "stands", "stand", "expression",
        "operator", "notation", "add", "adding", "together", "easy", "mod", "leave", "leaves", "notes", "a",
        "b", "x", "y",
    ];
    if !matches!(scan.reply, None | Some(Reply::Number)) {
        return None;
    }
    let asks =
        scan.has(&["remainder", "rest", "mod", "modulo"]) || scan.find(&["left", "over"]).is_some();
    if !asks || scan.has(&["digit", "digits", "quotient"]) {
        return None;
    }
    let scan = &mut scan.clone();
    let terms: Vec<usize> = (0..scan.toks.len())
        .filter(|at| power(scan.low(*at)))
        .collect();
    if terms.len() < 2 || terms.len() > 8 {
        return None;
    }
    // A letter that stands for a power: "A = 5^75".
    let letter = |scan: &Scan, at: usize| {
        let tok = scan.toks.get(at)?;
        (tok.low.len() == 1 && tok.raw.bytes().all(|c| c.is_ascii_uppercase()))
            .then(|| tok.raw.clone())
    };
    let mut named: Vec<(String, String)> = Vec::new();
    for at in &terms {
        let name = at
            .checked_sub(2)
            .filter(|_| scan.low(at - 1) == "=")
            .and_then(|i| letter(scan, i));
        if let Some(name) = name {
            named.push((name, scan.low(*at).to_string()));
        }
    }
    // "Add and divide" misses a term; "add the remainder" adds more.
    let sums = (0..scan.toks.len())
        .filter(|at| scan.is(*at, &["add", "adding"]))
        .all(|at| {
            let what = if scan.low(at + 1) == "up" {
                at + 2
            } else {
                at + 1
            };
            // "Add one to 5^9 + 8^9" adds a term of its own.
            if (what..what + 3).any(|i| scan.is(i, &["one", "to"])) {
                return false;
            }
            let power_next =
                (what..what + 3).any(|i| power(scan.low(i)) || letter(scan, i).is_some());
            let all = scan.is(what, &["them", "these", "those", "all", "everything"])
                || (scan.low(what) == "the"
                    && (scan.num(what + 1).is_some()
                        || scan.is(what + 1, &["powers", "terms", "results"])));
            power_next || all
        });
    if !sums {
        return None;
    }
    let mut expression = String::new();
    // "The number after 5^9 + 8^9" is one more than the sum.
    let moved = [
        "after",
        "before",
        "following",
        "past",
        "beyond",
        "follows",
        "precedes",
    ];
    if terms.iter().any(|at| *at > 0 && scan.is(at - 1, &moved)) {
        return None;
    }
    let (&first, &last) = (terms.first()?, terms.last()?);
    if named.len() == terms.len() {
        // Every power has a name; the sum is written with the names.
        let sum = (0..scan.toks.len()).find(|at| {
            letter(scan, *at).is_some()
                && scan.is(at + 1, &["+", "plus"])
                && letter(scan, at + 2).is_some()
        })?;
        let mut at = sum;
        loop {
            let name = letter(scan, at)?;
            let term = named.iter().position(|(n, _)| *n == name)?;
            expression.push_str(&named.remove(term).1);
            scan.take(at);
            if !scan.is(at + 1, &["+", "plus"]) {
                break;
            }
            expression.push('+');
            scan.take(at + 1);
            at += 2;
        }
        if !named.is_empty() {
            return None;
        }
        for at in &terms {
            scan.take_all(at - 2..at + 1);
        }
    } else {
        // The powers stand in one run, joined by signs or by "add".
        let lead = first.saturating_sub(4)..first;
        let added = lead.clone().any(|i| scan.is(i, &["add", "adding", "sum"]))
            && !lead
                .clone()
                .any(|i| scan.toks.get(i).is_some_and(|tok| tok.mark));
        // "5^9, 8^9 and 11^9, add the three together".
        let after = last + 1..last + 4;
        let added = added
            || after.clone().any(|i| {
                scan.low(i) == "add"
                    && (i + 1..i + 5).any(|i| scan.is(i, &["together", "up"]))
                    && scan.is(i + 1, &["them", "the", "these", "those", "all"])
            });
        let mut at = first;
        let (mut less, mut implied) = (false, false);
        loop {
            expression.push_str(scan.low(at));
            scan.take(at);
            if at == last {
                break;
            }
            let mut next = at + 1;
            let mut sign = None;
            while next < at + 4 && !power(scan.low(next)) {
                let read = match scan.low(next) {
                    "+" | "plus" | "add" => Some('+'),
                    "-" | "minus" => Some('-'),
                    "," | "and" | "then" => None,
                    _ => return None,
                };
                // Two signs in a row mean a term went missing.
                if read.is_some() && sign.is_some() {
                    return None;
                }
                sign = sign.or(read);
                scan.take(next);
                next += 1;
            }
            // "Add up 5^9, 8^9 and 11^9": one word for all the signs.
            less |= sign == Some('-');
            implied |= sign.is_none();
            // "The sum of 5^9 - 8^9 and 11^9": the last sign is a guess.
            if less && implied {
                return None;
            }
            expression.push(sign.or(added.then_some('+'))?);
            if !power(scan.low(next)) {
                return None;
            }
            at = next;
        }
    }
    // "a^b means a multiplied by itself b times"; "if one divides ... by".
    for at in 0..scan.toks.len() {
        if scan.seq(at, &["multiplied", "by", "itself"])
            && scan
                .bounds(scan.sent(at))
                .any(|i| scan.is(i, &["a^b", "x^y", "a**b"]))
        {
            scan.take_all(scan.bounds(scan.sent(at)));
        }
        if scan.seq(at, &["one", "divides"]) || scan.seq(at, &["one", "divided"]) {
            scan.take(at);
        }
    }
    // "Which of the numbers 0 to 18": what remainders there can be.
    let whole = (0..scan.toks.len()).find(|at| {
        scan.low(*at) == "0"
            && scan.is(at + 1, &["to", "and", "through"])
            && scan.num(at + 2).is_some()
    });
    let most = whole.and_then(|at| scan.num(at + 2));
    if let Some(at) = whole {
        scan.take_all(at..at + 3);
    }
    // "The three powers": their count.
    for at in 0..scan.toks.len() {
        let count = scan.num(at).and_then(|n| usize::try_from(n).ok()) == Some(terms.len());
        let summed = at > 1 && scan.seq(at - 2, &["add", "the"]) && scan.low(at + 1) == "together";
        if count && (summed || scan.is(at + 1, &["powers", "numbers", "terms"])) {
            scan.take(at);
        }
    }
    // The one number left is the divisor.
    let rest: Vec<usize> = (0..scan.toks.len())
        .filter(|at| scan.num(*at).is_some() && !scan.seq(*at, &["one", "for"]))
        .collect();
    let [at] = rest.as_slice() else {
        return None;
    };
    let lead = at.checked_sub(1)?;
    let led = scan.is(lead, &["by", "mod", "modulo"])
        || (scan.low(lead) == ":" && lead > 0 && scan.is(lead - 1, &["by", "divisor", "modulus"]));
    let modulus = scan
        .num(*at)
        .filter(|m| led && (2..=1_000_000_000_000).contains(m))?;
    if most.is_some_and(|most| most + 1 != modulus) {
        return None;
    }
    scan.take(*at);
    // "The caret means exponent" names the sign.
    for at in 0..scan.toks.len() {
        if scan.low(at) == "caret" && scan.bounds(scan.sent(at)).any(|i| scan.is(i, POWERS)) {
            scan.take(at);
        }
    }
    // A note on the power sign has to call it a power.
    for at in 0..scan.toks.len() {
        if scan.toks.get(at).is_some_and(|tok| tok.used)
            || !matches!(
                scan.low(at),
                "^" | "**" | "a^b" | "x^y" | "a**b" | "x**y" | "="
            )
        {
            continue;
        }
        if scan.low(at) == "=" {
            scan.take(at);
            continue;
        }
        let noted = scan.bounds(scan.sent(at)).any(|i| scan.is(i, POWERS));
        if !noted
            || !expression.contains(scan.low(at).trim_matches(|c: char| c.is_ascii_alphabetic()))
        {
            return None;
        }
        scan.take(at);
    }
    if !scan.idle(ALLOWED) {
        return None;
    }
    reduce(&expression.replace("**", "^"), modulus).map(|value| value.to_string())
}
