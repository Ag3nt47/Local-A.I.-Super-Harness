//! Shared reading helpers: sentences, number words, reply forms, fractions.

/// The largest number any tool reads from a question.
const LIMIT: u64 = 1_000_000_000_000;

/// Split at sentence ends. A full stop inside a number does not end one.
pub(super) fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut marks = text.char_indices().peekable();
    while let Some((at, mark)) = marks.next() {
        if !matches!(mark, '.' | '?' | '!') {
            continue;
        }
        let mut end = at + 1;
        while let Some(&(next, '"' | ')' | '\'')) = marks.peek() {
            end = next + 1;
            marks.next();
        }
        if marks.peek().is_some_and(|&(_, c)| !c.is_whitespace()) {
            continue;
        }
        if let Some(piece) = text.get(start..at) {
            let closers = text.get(at + 1..end).unwrap_or("");
            // Keep a closing bracket with its sentence so groups stay whole.
            let piece = if closers.contains(')') {
                text.get(start..end).unwrap_or(piece)
            } else {
                piece
            };
            let piece = piece.trim().trim_end_matches(['.', '?', '!']);
            if !piece.is_empty() {
                out.push(piece);
            }
        }
        start = end;
    }
    if let Some(tail) = text.get(start..).map(str::trim) {
        if !tail.is_empty() {
            out.push(tail);
        }
    }
    out
}

fn unit(word: &str) -> Option<u64> {
    const UNITS: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    (0u64..)
        .zip(UNITS)
        .find_map(|(n, w)| (w == word).then_some(n))
}

fn tens(word: &str) -> Option<u64> {
    const TENS: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    (2u64..)
        .zip(TENS)
        .find_map(|(n, w)| (w == word).then_some(n * 10))
}

/// A whole number written in digits (commas allowed) or as a word.
pub(super) fn number(word: &str) -> Option<u64> {
    let word = word.trim();
    if word.starts_with(|c: char| c.is_ascii_digit()) {
        let plain: String = word.chars().filter(|c| *c != ',').collect();
        if plain.len() > 13 {
            return None;
        }
        return plain.parse().ok().filter(|n| *n <= LIMIT);
    }
    match word.split_once('-') {
        Some((ten, one)) => Some(tens(ten)? + unit(one).filter(|n| (1..=9).contains(n))?),
        None => unit(word).or_else(|| tens(word)),
    }
}

/// A number small enough to count things with.
pub(super) fn small(word: &str) -> Option<usize> {
    number(word)
        .filter(|n| *n <= 1000)
        .and_then(|n| usize::try_from(n).ok())
}

/// A single decimal digit.
pub(super) fn digit(word: &str) -> Option<u8> {
    number(word)
        .filter(|n| *n <= 9)
        .and_then(|n| u8::try_from(n).ok())
}

/// "first" is 1, "tenth" is 10.
pub(super) fn ordinal(word: &str) -> Option<usize> {
    const ORDINALS: [&str; 10] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth",
    ];
    (1usize..)
        .zip(ORDINALS)
        .find_map(|(n, w)| (w == word).then_some(n))
}

/// A group size named as a plural: "sevens" is 7, "twenties" is 20.
pub(super) fn plural(word: &str) -> Option<u64> {
    let stem = word.strip_suffix('s')?;
    number(stem)
        .or_else(|| number(stem.strip_suffix('e')?))
        .or_else(|| number(&format!("{}y", stem.strip_suffix("ie")?)))
        .filter(|n| *n >= 2)
}

/// The numbers of a list such as "6, 10 and 15", with its closing joiner.
pub(super) fn list(text: &str) -> Option<(Vec<u64>, &'static str)> {
    let mut joiner = "";
    let mut out = Vec::new();
    for word in text.split([',', ' ']).filter(|w| !w.is_empty()) {
        match word {
            "and" => joiner = "and",
            "or" => joiner = "or",
            "nor" => joiner = "nor",
            _ => out.push(number(word)?),
        }
    }
    (!out.is_empty() && out.len() <= 12).then_some((out, joiner))
}

/// The form the answer has to take.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Reply {
    Number,
    /// A stated count of digits, as in "the four digits".
    Digits(u64),
    Fraction,
}

/// Read a sentence that only says how to reply.
pub(super) fn reply(sentence: &str) -> Option<Reply> {
    let found = re!(
        r"^(?:please )?(?:(?:reply|answer|respond|give|write|type|return|provide|state|report|enter",
        r"|output|express|use|show)(?: me| it| your answer| the answer| the probability",
        r"| the result| your reply)? )?(?:(?:with|in|as|using|just|only|simply) )*",
        r"(?:(?:the|a|an|one|your) )?(?:(?:single|final|whole|plain|bare) )*",
        r"(?:(number|integer|count|numeral|digits?)|(",
        num!(),
        r") digits",
        r"|((?:fully |completely )?(?:(?:reduced|simplified|common|simple|proper|irreducible) )?",
        r"fraction(?: (?:reduced |written |expressed )?(?:in|to) (?:its )?",
        r"(?:lowest|simplest|reduced) (?:terms|form))?",
        r"(?:(?:,? (?:in|of) the form(?: of)?| as| like| written as)? a/b)?|a/b))",
        r"(?: only| alone)?(?:,? (?:and |with )?nothing else)?$"
    )
    .captures(sentence)?;
    if found.get(1).is_some() {
        Some(Reply::Number)
    } else if let Some(count) = found.get(2) {
        Some(Reply::Digits(number(count.as_str())?))
    } else {
        Some(Reply::Fraction)
    }
}

fn gcd(a: u128, b: u128) -> u128 {
    let (mut a, mut b) = (a, b);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// A chance strictly between 0 and 1 as a reduced fraction. A certain or
/// impossible event usually means the question was misread, so it defers.
pub(super) fn fraction(hits: u128, total: u128) -> Option<String> {
    if hits == 0 || hits >= total {
        return None;
    }
    let common = gcd(hits, total);
    Some(format!("{}/{}", hits / common, total / common))
}

/// The text of a capture group, or nothing when it took no part.
pub(super) fn cap<'a>(found: &regex::Captures<'a>, group: usize) -> &'a str {
    found.get(group).map_or("", |m| m.as_str())
}

/// Match a `rule!` pattern at the start of the text and return what follows
/// the clause it read.
pub(super) fn eat<'a>(
    pattern: &regex::Regex,
    text: &'a str,
) -> Option<(regex::Captures<'a>, &'a str)> {
    let found = pattern.captures(text)?;
    let end = found.name("end")?.start();
    Some((found, text.get(end..)?))
}
