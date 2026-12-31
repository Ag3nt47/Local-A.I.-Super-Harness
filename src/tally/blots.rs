//! A number with letters for its unknown digits, read loosely: the one word
//! that mixes digits and capitals, and what divides it.
use super::codes::form;
use super::cond;
use super::divide::divisions;
use super::scan::Scan;

/// A number in which letters stand for unknown digits, fixed by what
/// divides it.
pub(super) fn solve(scan: &Scan) -> Option<String> {
    #[rustfmt::skip]
    const ALLOWED: &[&str] = &[
        "what", "which", "digit", "digits", "each", "both", "single", "whole", "number", "its",
        "given", "all", "there", "if", "restore", "restored", "missing", "replaced", "lost",
        "won", "hidden", "hiding", "hide", "hides", "only", "certain", "full", "complete", "fill",
        "restoring", "recover", "reconstruct", "blank", "blanks", "gap", "gaps",
    ];
    #[rustfmt::skip]
    const HEDGES: &[&str] = &[
        "may", "might", "could", "can", "possibly", "maybe", "perhaps", "necessarily", "possible",
        "allowed", "need", "needn't", "whether", "permitted", "ones",
    ];
    #[rustfmt::skip]
    const ALIKE: &[&str] = &[
        "same", "different", "distinct", "equal", "alike", "identical", "coincide", "differ",
        "unequal", "repeated", "twice",
    ];
    let mixed = |raw: &str| {
        (3..=12).contains(&raw.len())
            && raw
                .bytes()
                .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
            && raw.bytes().filter(u8::is_ascii_digit).count() >= 2
            && raw.bytes().any(|c| c.is_ascii_uppercase())
    };
    let mask = scan.toks.iter().find(|tok| mixed(&tok.raw))?.raw.clone();
    if scan
        .toks
        .iter()
        .any(|tok| mixed(&tok.raw) && tok.raw != mask)
    {
        return None;
    }
    // "It is a myth that 88 divides it" gives no divisor.
    let last = scan.toks.last().map_or(0, |tok| tok.sent);
    if (0..=last).any(|sent| !scan.asking(sent) && !scan.vouched(scan.bounds(sent))) {
        return None;
    }
    // "It could be divisible by 88": a guess, not a fact.
    let guessed = (0..scan.toks.len()).any(|at| {
        scan.is(at, &["could", "would", "might", "may", "should"])
            && scan.low(at + 1) == "be"
            && scan.is(at + 2, &["divisible", "a", "divided"])
    });
    if guessed {
        return None;
    }
    let mut letters: Vec<u8> = Vec::new();
    for symbol in mask.bytes().filter(u8::is_ascii_uppercase) {
        if !letters.contains(&symbol) {
            letters.push(symbol);
        }
    }
    if letters.len() > 4 || mask.starts_with('0') || !form(scan.reply, mask.len()) {
        return None;
    }
    let scan = &mut scan.clone();
    let named = |scan: &Scan, at: usize| {
        scan.toks
            .get(at)
            .is_some_and(|tok| tok.raw.len() == 1 && tok.raw.bytes().all(|c| letters.contains(&c)))
    };
    // The question has to be about the whole number, not about a letter.
    #[rustfmt::skip]
    const ASKS: &[&str] = &[
        "what", "which", "find", "determine", "restore", "recover", "give", "state", "work",
        "identify", "reconstruct", "complete", "fill", "figure", "name",
    ];
    // "Replace the letters by digits so that ...".
    let fills = scan.has(&["replace"]) && matches!(scan.reply, Some(super::text::Reply::Digits(_)));
    if fills {
        scan.take_words(&["replace"]);
    }
    let mut asked = fills;
    for at in 0..scan.toks.len() {
        // "In which G and H stand for digits" describes; it does not ask.
        let relative = at > 0
            && (scan.is(at - 1, &["in", "of", "for", "from", "with"])
                || (scan.low(at) == "which"
                    && scan.is(at - 1, &[",", ")"])
                    && !scan.bounds(scan.sent(at)).any(|i| scan.low(i) == "?")));
        if !scan.is(at, ASKS) || (scan.is(at, &["which", "what"]) && relative) {
            continue;
        }
        asked = true;
        for inner in at..scan.fore(at).min(at + 12) {
            let length = scan
                .num(inner.saturating_sub(1))
                .and_then(|n| usize::try_from(n).ok());
            let digits = scan.is(inner, &["digit", "digits"]) && length != Some(mask.len());
            if named(scan, inner) || digits {
                return None;
            }
        }
    }
    // "Serial number in full?": a question without a question word.
    let bare = !asked && scan.toks.last().is_some_and(|tok| tok.low == "?");
    if !asked && !bare {
        return None;
    }
    // "N = 9X30Y4": a name for the whole number.
    let mut name = None;
    for at in 2..scan.toks.len() {
        let letter = scan
            .toks
            .get(at - 2)
            .filter(|tok| tok.raw.len() == 1 && tok.raw.bytes().all(|c| c.is_ascii_uppercase()));
        if let (Some(letter), "=", true) = (
            letter,
            scan.low(at - 1),
            scan.toks.get(at).is_some_and(|tok| tok.raw == mask),
        ) {
            if letters.contains(letter.raw.as_bytes().first()?) {
                return None;
            }
            name = Some(letter.raw.clone());
            scan.take(at - 1);
        }
    }
    // The question may use what the number was called: "the total reads
    // 7M52N4 ... what was the total?"
    let shown = scan.toks.iter().position(|tok| tok.raw == mask)?;
    let called: Vec<String> = (scan.back(shown)..shown)
        .filter(|at| *at > 0 && scan.is(at - 1, &["the", "a", "an", "my", "his", "her", "our"]))
        .filter(|at| scan.toks.get(*at).is_some_and(|tok| tok.num.is_none()))
        .map(|at| scan.low(at).to_string())
        .collect();
    let mut things = vec![
        "number", "integer", "numeral", "code", "it", "digits", "blanks", "gaps",
    ];
    things.extend(name.as_deref());
    things.extend(called.iter().map(String::as_str));
    if !scan.asks_about(&things) {
        return None;
    }
    let called: Vec<&str> = called.iter().map(String::as_str).collect();
    scan.take_words(&called);
    // "Order number": a label, not an order to follow.
    for at in 0..scan.toks.len() {
        if scan.low(at) == "order"
            && (scan.is(at + 1, &["number", "numbers"]) || scan.seq(at + 1, &["is", "it"]))
        {
            scan.take(at);
        }
    }
    for at in 0..scan.toks.len() {
        let whole = scan
            .toks
            .get(at)
            .is_some_and(|tok| tok.raw == mask || Some(&tok.raw) == name.as_ref());
        if whole || named(scan, at) {
            scan.take(at);
        }
    }
    let conds = divisions(scan)?;
    if conds.is_empty() {
        return None;
    }
    // Counts of digits: of the whole number, or of the unknown ones.
    for at in 0..scan.toks.len() {
        let Some(count) = scan.num(at).and_then(|n| usize::try_from(n).ok()) else {
            continue;
        };
        let near = (at + 1..at + 4).any(|i| {
            scan.is(i, &["digit", "digits", "blanks", "gaps", "letters"])
                && scan.sent(i) == scan.sent(at)
        });
        // "The two may be equal": the unknown digits, by their number.
        let those =
            at > 0 && scan.is(at - 1, &["the", "these", "those"]) && scan.is(at + 1, HEDGES);
        // "The same digit or two different ones": a hedge, not a count.
        let hedge = count == 2 && at > 0 && scan.low(at - 1) == "or" && scan.is(at + 1, ALIKE);
        // "Six digits, two of which can no longer be read".
        let which = scan.seq(at + 1, &["of", "which"]) || scan.seq(at + 1, &["of", "them"]);
        // "Two digits are missing": it has to be as many as there are letters.
        let gone = [
            "missing",
            "unknown",
            "hidden",
            "gone",
            "lost",
            "illegible",
            "unreadable",
        ];
        if near
            && count != letters.len()
            && (at + 1..at + 4).any(|i| scan.is(i, &["are", "is"]) && scan.is(i + 1, &gone))
        {
            return None;
        }
        let unknown = count == letters.len() && (near || those || which || hedge);
        if unknown || (near && count == mask.len() && scan.is(at + 1, &["digit", "digits"])) {
            scan.take(at);
        }
    }
    // Whether the letters must differ: a hedge ("may or may not be the
    // same") leaves it open, a plain "different" settles it.
    let mut distinct = false;
    for at in 0..scan.toks.len() {
        if !scan.is(at, ALIKE) || scan.toks.get(at).is_some_and(|tok| tok.used) {
            continue;
        }
        // The remark runs from the start of its clause to the bracket or
        // sentence that ends it: "(possibly the same digit, possibly not)".
        let sentence = scan.bounds(scan.sent(at));
        let opens = |i: &usize| scan.toks.get(*i).is_some_and(|tok| tok.mark);
        let start = (sentence.start..at)
            .rev()
            .find(opens)
            .map_or(sentence.start, |i| i + 1);
        let end = (at..sentence.end)
            .find(|i| matches!(scan.low(*i), ")" | ";"))
            .unwrap_or(sentence.end);
        // "Need" and "necessarily" leave it open only when denied.
        let whether = scan.seq(at + 1, &["or", "not"]);
        let open = |i: usize| {
            let denied = i > 0 && !scan.denials(i - 1..i + 2).is_empty();
            scan.is(i, HEDGES) && (denied || !scan.is(i, &["need", "necessarily"]))
        };
        if whether || (start..end).any(open) {
            for inner in start..end {
                let low = scan.low(inner);
                let hedge = scan.is(inner, HEDGES) || scan.is(inner, ALIKE);
                // "Could even be the same".
                let even = low == "even" && inner > 0 && scan.is(inner - 1, HEDGES);
                if hedge
                    || even
                    || !scan.denials(inner..inner + 1).is_empty()
                    || matches!(low, "or" | "both")
                {
                    scan.take(inner);
                }
            }
        } else if scan.is(at, &["different", "distinct", "unequal"])
            && scan.denials(sentence).is_empty()
        {
            distinct = true;
            scan.take(at);
        } else {
            return None;
        }
    }
    if !scan.idle(ALLOWED) {
        return None;
    }
    let mask = mask.as_bytes();
    let mut answers: [Vec<u64>; 2] = [Vec::new(), Vec::new()];
    let mut digits = vec![0u8; mask.len()];
    let mut choice = vec![0u8; letters.len()];
    for code in 0..10u32.checked_pow(u32::try_from(letters.len()).ok()?)? {
        let mut rest = code;
        for slot in choice.iter_mut() {
            *slot = (rest % 10) as u8;
            rest /= 10;
        }
        let mut value = 0u64;
        for (slot, symbol) in digits.iter_mut().zip(mask) {
            *slot = if symbol.is_ascii_digit() {
                symbol - b'0'
            } else {
                let at = letters.iter().position(|c| c == symbol)?;
                choice.get(at).copied()?
            };
            value = value.checked_mul(10)?.checked_add(u64::from(*slot))?;
        }
        if digits.first() == Some(&0) || !cond::all(&conds, value, &digits)? {
            continue;
        }
        let apart = choice
            .iter()
            .enumerate()
            .all(|(i, d)| !choice.iter().take(i).any(|e| e == d));
        for (kind, answer) in answers.iter_mut().enumerate() {
            if (kind == 0 || apart) && answer.len() < 2 {
                answer.push(value);
            }
        }
    }
    let [free, apart] = answers;
    match if distinct {
        apart.as_slice()
    } else {
        free.as_slice()
    } {
        [only] => Some(only.to_string()),
        _ => None,
    }
}
