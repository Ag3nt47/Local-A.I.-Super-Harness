//! The remainder of a sum of large powers.
use super::text::{cut, number, words, Reply};
use super::Question;

/// Raise to a power under a modulus by repeated squaring.
fn raise(base: u64, exponent: u64, modulus: u64) -> u64 {
    let modulus = u128::from(modulus);
    let (mut result, mut square, mut left) = (1 % modulus, u128::from(base) % modulus, exponent);
    while left > 0 {
        if left & 1 == 1 {
            result = result * square % modulus;
        }
        square = square * square % modulus;
        left >>= 1;
    }
    u64::try_from(result).unwrap_or(0)
}

/// A sum of products of powers, reduced by a modulus. The true value is
/// tracked too while it fits, so a negative total can be refused.
pub(super) fn reduce(expression: &str, modulus: u64) -> Option<u64> {
    if !re!(r"^\d+(?: ?(?:\^|\*\*|\*|\+|-) ?\d+)*$").is_match(expression) {
        return None;
    }
    let plain = expression.replace(' ', "").replace("**", "^");
    let wide = u128::from(modulus);
    let (mut total, mut exact) = (0u128, Some(0i128));
    let mut start = 0;
    let mut ends: Vec<usize> = plain.match_indices(['+', '-']).map(|(at, _)| at).collect();
    ends.push(plain.len());
    for end in ends {
        let negative = start > 0 && plain.get(start - 1..start) == Some("-");
        let (mut term, mut value) = (1u128, Some(1i128));
        for factor in plain.get(start..end)?.split('*') {
            let mut parts = factor.split('^');
            let base = number(parts.next()?)?;
            let exponent = parts.next().map_or(Some(1), number)?;
            // A tower of powers is read differently by different people.
            if parts.next().is_some() || (base == 0 && exponent == 0) {
                return None;
            }
            term = term * u128::from(raise(base, exponent, modulus)) % wide;
            value = value.and_then(|v| {
                let power = i128::from(base).checked_pow(u32::try_from(exponent).ok()?)?;
                v.checked_mul(power)
            });
        }
        total = (total + if negative { wide - term } else { term }) % wide;
        exact = exact.and_then(|e| {
            if negative {
                e.checked_sub(value?)
            } else {
                e.checked_add(value?)
            }
        });
        start = end + 1;
    }
    // The remainder of a negative number has no single convention.
    if plain.contains('-') && !exact.is_some_and(|e| e >= 0) {
        return None;
    }
    u64::try_from(total).ok()
}

/// The remainder of an arithmetic expression with powers. The expression
/// and the divisor are found wherever they stand; every other word has to
/// belong to the small vocabulary such a question is asked in.
pub(super) fn power(question: &Question) -> Option<String> {
    #[rustfmt::skip]
    const PLAIN: &[&str] = &[
        "what", "which", "is", "the", "remainder", "when", "find", "compute", "calculate",
        "determine", "evaluate", "work", "out", "give", "state", "of", "left", "over", "obtained",
        "you", "we", "get", "do", "does", "one", "gets", "results", "resulting", "remains", "that",
        "upon", "on", "after", "division", "dividing", "divided", "by", "value", "sum", "number",
        "expression", "quantity", "total", "here", "where", "note", "in", "this", "question",
        "problem", "means", "mean", "denotes", "denote", "stands", "stand", "for", "represents",
        "indicates", "signifies", "raised", "to", "a", "power", "powers", "exponentiation",
        "exponent", "symbol", "sign", "caret", "operator", "notation", "as", "usual", "it", "and",
        "please", "be", "will", "there", "b", "x", "y", "th", "an", "are", "taking", "taken",
        "having", "has", "have", "been", "leave", "leaves",
    ];
    if !matches!(question.reply, None | Some(Reply::Number)) {
        return None;
    }
    let mut text = question.low.join(" ; ");
    if !["remainder", "mod", "digit"]
        .iter()
        .any(|cue| text.contains(cue))
    {
        return None;
    }
    // Powers and sums written in words become signs.
    for _ in 0..12 {
        let next = re!(
            r"(\d+) (?:raised )?to the (?:power|exponent)(?: of)? (\d+)\b",
            r"|(\d+) to the (\d+)(?:st|nd|rd|th)(?: power)?\b",
            r"|the (\d+)(?:st|nd|rd|th) power of (\d+)\b",
            r"|(\d) (plus|minus|times) (\d)"
        )
        .replace(&text, |found: &regex::Captures| {
            let at = |group: usize| found.get(group).map_or("", |m| m.as_str());
            if found.get(8).is_some() {
                let sign = match at(8) {
                    "plus" => "+",
                    "minus" => "-",
                    _ => "*",
                };
                format!("{} {sign} {}", at(7), at(9))
            } else if found.get(5).is_some() {
                format!("{}^{}", at(6), at(5))
            } else {
                format!(
                    "{}^{}",
                    at(1).to_string() + at(3),
                    at(2).to_string() + at(4)
                )
            }
        })
        .into_owned();
        if next == text {
            break;
        }
        text = next;
    }
    // Exactly one stretch of the text is arithmetic with a power in it.
    let spans =
        re!(r"\(?\d+(?: ?(?:\^|\*\*) ?\d+)?(?: ?(?:\+|-|\*) ?\d+(?: ?(?:\^|\*\*) ?\d+)?)*\)?")
            .find_iter(&text)
            .filter(|span| span.as_str().contains(['^', '*']));
    let mut spans = spans.map(|span| span.range());
    let mut range = spans.next()?;
    if spans.next().is_some() {
        return None;
    }
    // One pair of brackets around the whole expression changes nothing; a
    // lone bracket belongs to the sentence.
    let mut expression = text.get(range.clone())?;
    match (expression.starts_with('('), expression.ends_with(')')) {
        (true, false) => range.start += 1,
        (false, true) => range.end -= 1,
        _ => {}
    }
    expression = text.get(range.clone())?;
    let expression = expression
        .strip_prefix('(')
        .and_then(|inner| inner.strip_suffix(')'))
        .unwrap_or(expression)
        .to_string();
    text.replace_range(range, " expr ");
    text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    // "Let n = ..." gives the expression a name used later on.
    let name = cut(
        &mut text,
        re!(
            r"\b(?:let |define |set |put |call |(?:the|a) (?:number|integer|value) )?([b-hj-z]) ",
            r"(?:= ?|be |equal |equals |denote |denotes |is |stands for )expr\b"
        ),
        |found| Some(found.get(1)?.as_str().to_string()),
    );
    if let Some(name) = name {
        let mut uses = Vec::new();
        for (at, word) in text.match_indices(name.as_str()) {
            let alone = |c: Option<char>| c.is_none_or(|c| !c.is_ascii_alphanumeric());
            let (before, after) = (text.get(..at)?, text.get(at + word.len()..)?);
            if alone(before.chars().next_back()) && alone(after.chars().next()) {
                uses.push(at);
            }
        }
        let [at] = uses.as_slice() else {
            return None;
        };
        text.replace_range(*at..*at + name.len(), "expr");
    }
    // "Leave out ..." drops something; only a remainder is left.
    if re!(r"\bleaves? out\b").is_match(&text) {
        return None;
    }
    // The expression is what gets divided: "... expr is divided by 13",
    // "dividing expr by 13", "expr mod 13", "the last digit of expr".
    let found = cut(
        &mut text,
        re!(
            r"\b(?:(?:(?:when|if|after|once|of|for|from|that|does|do|will) )?",
            r"(?:the (?:sum|number|expression|quantity|value|total|result)(?: of)? )?expr,?",
            r"(?: (?:is|gets|being|leaves?|gives?|yields?|has|when|on|upon|after|it))* ",
            r"(?:divided|division|dividing) by (?P<a>\d+)\b",
            r"|(?:dividing|divide|divides|divided|division of) ",
            r"(?:the (?:sum|number|expression|quantity|value|total|result)(?: of)? )?",
            r"expr by (?P<b>\d+)\b",
            r"|expr,? \(?(?P<m>mod|modulo) (?P<c>\d+)\b\)?",
            r"|(?P<g>last|units|ones|final|rightmost) digit of ",
            r"(?:the (?:sum|number|expression|quantity|value|total|result)(?: of)? )?expr)"
        ),
        |found| {
            let digits = ["a", "b", "c"].iter().find_map(|group| found.name(group));
            let modulus = match digits {
                Some(digits) => number(digits.as_str())?,
                None => 10,
            };
            let said = found.name("m").or(found.name("g")).is_some();
            Some((modulus, said))
        },
    );
    let (modulus, said) = found?;
    if !(2..=1_000_000_000_000).contains(&modulus) {
        return None;
    }
    // Without "mod" or "last digit" the word "remainder" has to be there.
    if !said && !words(&text).any(|word| word == "remainder") {
        return None;
    }
    // A note on the power sign must use that sign and call it a power.
    let signs = ["^", "**", "a^b", "a**b", "x^y", "x**y"];
    let mut noted = false;
    for word in words(&text) {
        if signs.contains(&word) {
            if !expression.contains(word.trim_matches(|c: char| c.is_ascii_alphabetic())) {
                return None;
            }
            noted = true;
        } else if !PLAIN.contains(&word) {
            return None;
        }
    }
    let powers = ["power", "powers", "exponentiation", "exponent"];
    if noted != words(&text).any(|word| powers.contains(&word)) {
        return None;
    }
    reduce(expression.trim(), modulus).map(|value| value.to_string())
}
