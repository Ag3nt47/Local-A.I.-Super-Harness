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

/// Replace typographic punctuation by plain ASCII. Any other character
/// outside ASCII is not something a tool here reads.
pub(super) fn fold(task: &str) -> Option<String> {
    let mut out = String::with_capacity(task.len());
    let mut marks = task.chars().peekable();
    while let Some(mark) = marks.next() {
        match mark {
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201c}' | '\u{201d}' => out.push('"'),
            '\u{2212}' => out.push('-'),
            '\u{d7}' => out.push('*'),
            '\u{2022}' | '\u{b7}' => out.push('-'),
            '\u{2026}' => out.push_str("..."),
            '\u{2192}' => out.push_str("->"),
            '\u{2264}' => out.push_str("<="),
            '\u{2265}' => out.push_str(">="),
            '\u{a0}' | '\u{2009}' | '\u{202f}' => out.push(' '),
            // A dash set off by spaces is punctuation; otherwise a hyphen.
            '\u{2013}' | '\u{2014}' => {
                // Between two figures it is a minus sign or a span.
                let figure = |c: char| c.is_ascii_digit() || matches!(c, '(' | ')');
                let after = marks.clone().find(|c| !c.is_whitespace());
                if out.ends_with(' ')
                    && out.trim_end().ends_with(figure)
                    && after.is_some_and(figure)
                {
                    out.push('-');
                    continue;
                }
                let open = out.ends_with(' ') || mark == '\u{2014}';
                if open && marks.peek().is_none_or(|next| !next.is_ascii_digit()) {
                    let kept = out.trim_end().len();
                    out.truncate(kept);
                    out.push(',');
                    if marks.peek().is_some_and(|next| !next.is_whitespace()) {
                        out.push(' ');
                    }
                } else {
                    out.push('-');
                }
            }
            plain if plain.is_ascii() => out.push(plain),
            _ => return None,
        }
    }
    Some(out)
}

/// Read a sentence that only says how to reply. The words may come in any
/// order, but every one of them has to be about the form of the answer.
pub(super) fn reply(sentence: &str) -> Option<Reply> {
    #[rustfmt::skip]
    const VERBS: &[&str] = &[
        "reply", "answer", "respond", "give", "write", "type", "return", "provide", "state",
        "report", "enter", "output", "express", "present", "submit", "supply", "send",
    ];
    #[rustfmt::skip]
    const FILLERS: &[&str] = &[
        "please", "with", "in", "as", "using", "by", "just", "only", "simply", "solely", "purely",
        "the", "a", "an", "your", "my", "me", "it", "its", "this", "that", "single", "final",
        "whole", "plain", "bare", "exact", "should", "be", "must", "is", "to", "written",
        "expressed", "given", "form", "of", "like", "itself", "alone", "result", "value",
        "probability", "chance", "for", "and",
    ];
    const NUMERIC: &[&str] = &[
        "number",
        "integer",
        "numeral",
        "numerals",
        "count",
        "figure",
        "digits",
        "digit",
        "numeric",
        "numerical",
        "numerically",
    ];
    #[rustfmt::skip]
    const FRACTIONAL: &[&str] = &[
        "fraction", "a/b", "p/q", "m/n", "reduced", "simplified", "common", "simple", "proper",
        "irreducible", "lowest", "simplest", "terms", "fully", "completely",
    ];
    const CODES: &[&str] = &[
        "code",
        "pin",
        "combination",
        "string",
        "sequence",
        "password",
        "passcode",
    ];
    // What may follow "no" or "without": things the reply must leave out.
    #[rustfmt::skip]
    const LEFT_OUT: &[&str] = &[
        "any", "else", "other", "extra", "additional", "further", "text", "words", "word",
        "explanation", "explanations", "working", "workings", "units", "unit", "commentary",
        "comments", "punctuation", "spaces", "reasoning", "steps", "symbols", "or", "and",
    ];
    let words: Vec<&str> = sentence
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | ':' | ';' | '"'))
        .flat_map(|word| match word.split_once('-') {
            Some((count, "digit")) => [count, "digit"],
            _ => [word, ""],
        })
        .filter(|word| !word.is_empty())
        .collect();
    let (mut numeric, mut fractional, mut digits, mut told) = (false, false, None, false);
    let mut at = 0;
    while let Some(&word) = words.get(at) {
        let next = words.get(at + 1).copied().unwrap_or("");
        at += 1;
        if matches!(word, "no" | "without" | "nothing") {
            // The rest only lists what to leave out.
            if !words.iter().skip(at).all(|word| LEFT_OUT.contains(word)) {
                return None;
            }
            told = true;
            break;
        }
        if VERBS.contains(&word) || matches!(word, "only" | "just" | "alone" | "should" | "must") {
            told = true;
        }
        if word == "answer" || VERBS.contains(&word) || FILLERS.contains(&word) {
            continue;
        }
        if matches!(next, "digit" | "digits") && number(word).is_some() {
            digits = number(word);
        } else if NUMERIC.contains(&word) {
            // "The number of ..." would be a count of something else.
            if next == "of" {
                return None;
            }
            numeric = true;
        } else if FRACTIONAL.contains(&word) {
            fractional = true;
        } else if !(CODES.contains(&word) && digits.is_some()) {
            return None;
        }
    }
    if !told && words.len() > 3 {
        return None;
    }
    if fractional {
        (digits.is_none()).then_some(Reply::Fraction)
    } else if let Some(count) = digits {
        Some(Reply::Digits(count))
    } else {
        numeric.then_some(Reply::Number)
    }
}

/// Words that state a number, a rule, a negation, a condition or a second
/// request. One of them left unread means part of the question was not
/// understood.
pub(super) fn loaded(word: &str) -> bool {
    #[rustfmt::skip]
    const LOADED: &[&str] = &[
        "about", "above", "add", "added", "adding", "additional", "additionally", "adds",
        "adjacent", "after", "afterwards", "again", "alike", "all", "allowed", "almost", "alone",
        "already", "also", "alternate", "alternately", "alternating", "although", "another",
        "anti", "any", "anymore", "apart", "apiece", "approximately", "around", "arrive",
        "arrived", "arrives", "ascending", "assume", "assuming", "ate", "average", "avoid",
        "avoids", "back", "backward", "backwards", "barely", "before", "begin", "beginning",
        "begins", "below", "beside", "between", "beyond", "biased", "bigger", "biggest", "block",
        "both", "bottom", "bought", "bracelet", "breaks", "broke", "broken", "but", "buys", "can",
        "cannot", "carousel", "center", "centre", "chance", "change", "changed", "changes",
        "circle", "circular", "column", "condition", "conditions", "consecutive", "constraint",
        "contiguous", "copies", "copy", "could", "couple", "crooked", "cube", "cubed", "cycle",
        "cyclic", "decimal", "decreasing", "descending", "despite", "died", "dies", "differ",
        "difference", "different", "differing", "differs", "digit", "digits", "discard",
        "discarded", "discards", "disregard", "disregarding", "distinct", "distinguishable",
        "divided", "divisible", "divisor", "divisors", "double", "doubled", "dozen", "drop",
        "dropped", "drops", "duplicate", "duplicates", "each", "eaten", "eats", "either", "empty",
        "end", "ending", "ends", "equal", "equals", "escaped", "escapes", "even", "every",
        "exactly", "exceed", "exceeding", "exceeds", "except", "exclude", "excludes", "excluding",
        "expectation", "expected", "explain", "explanation", "extra", "factor", "factors", "fail",
        "fails", "false", "few", "fewer", "fewest", "finish", "finishes", "first", "forbidden",
        "front", "furthermore", "gain", "gained", "gains", "gave", "given", "gives", "greater",
        "greatest", "grid", "half", "halved", "halves", "hardly", "higher", "highest", "how",
        "however", "hundred", "hypothetically", "identical", "if", "ignore", "ignored", "ignoring",
        "imagine", "incorrect", "increasing", "indistinguishable", "initially", "inside",
        "instead", "interchangeable", "just", "justify", "lack", "lacking", "lacks", "larger",
        "largest", "last", "later", "leading", "least", "left", "leftover", "less", "likely",
        "lines", "loaded", "longer", "loop", "lose", "loses", "lost", "lower", "lowest", "many",
        "match", "matches", "matching", "maximum", "may", "maybe", "mean", "meanwhile", "median",
        "middle", "might", "million", "minimum", "minus", "mirror", "miss", "misses", "missing",
        "mistaken", "more", "moreover", "most", "much", "multiple", "multiples", "multiplied",
        "must", "nearest", "nearly", "necklace", "need", "needed", "needs", "negative", "neighbor",
        "neighbors", "neighbour", "neighbours", "neither", "never", "new", "next", "no", "nobody",
        "non", "nonadjacent", "none", "nonzero", "nor", "not", "nothing", "now", "odd", "odds",
        "often", "once", "only", "opposite", "or", "order", "originally", "other", "others",
        "otherwise", "outside", "over", "pair", "pairs", "palindrome", "palindromic", "per",
        "percent", "percentage", "perhaps", "plus", "possibly", "precisely", "pretend", "prevent",
        "previous", "prime", "probability", "probably", "product", "prove", "provided", "pseudo",
        "quarter", "quotient", "quotients", "racks", "random", "randomly", "rarely", "rather",
        "reflection", "reflections", "refuse", "refuses", "regardless", "remainder", "remaining",
        "remove", "removed", "removes", "repeat", "repeated", "repeating", "repeats", "repetition",
        "repetitions", "replace", "replaced", "replacement", "replacing", "required", "requires",
        "rest", "restore", "restored", "restores", "restriction", "return", "returned",
        "returning", "returns", "reversal", "reverse", "reversed", "rigged", "right", "ring",
        "rotation", "rotations", "roughly", "round", "rounded", "rows", "rule", "rules", "same",
        "scarcely", "second", "seldom", "sells", "semi", "separate", "separated", "several",
        "shelves", "short", "should", "show", "shy", "single", "smaller", "smallest", "sold",
        "some", "sometimes", "square", "squared", "start", "starting", "starts", "steals", "still",
        "stolen", "stop", "stops", "such", "sum", "suppose", "supposing", "swap", "swapped",
        "symmetric", "symmetry", "than", "then", "third", "thirds", "though", "thousand", "thrice",
        "times", "together", "top", "total", "touching", "trailing", "treble", "trick", "triple",
        "tripled", "twice", "twin", "un", "unbroken", "under", "unequal", "unfair", "unique",
        "unless", "unlike", "unordered", "until", "upside", "usually", "vanish", "vanished",
        "vertical", "weighted", "were", "what", "wheel", "when", "whenever", "which", "who",
        "whole", "whose", "why", "within", "without", "would", "wrong", "yet",
    ];
    word.bytes().any(|c| !c.is_ascii_lowercase() && c != b'\'')
        || word.ends_with("n't")
        || number(word).is_some()
        || ordinal(word).is_some()
        || plural(word).is_some()
        || LOADED.contains(&word)
}

/// The words of a stretch of text, without punctuation. The mark left by
/// `cut` is not a word.
pub(super) fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| {
        c.is_whitespace() || matches!(c, ',' | ';' | ':' | '(' | ')' | '"' | '~' | '.' | '?' | '!')
    })
    .flat_map(|word| {
        // A hyphen joins two words; one at an edge is a minus sign or a
        // dash and stays, so that it is never lost from view.
        let joins = !(word.starts_with('-') || word.ends_with('-'));
        word.split(move |c| c == '-' && joins)
    })
    .map(|word| word.trim_matches('\''))
    .filter(|word| !word.is_empty())
}

/// Whether what is left of a stretch of text is harmless: no loaded word
/// other than the ones the caller expects there.
pub(super) fn idle(text: &str, allowed: &[&str]) -> bool {
    words(text).all(|word| allowed.contains(&word) || !loaded(word))
}

/// Whether the words before a list only lead up to it. A comma or "and"
/// right before it means the list began earlier, with an entry that was
/// not read, unless the words there are a plain lead-in such as "of these,".
pub(super) fn opens(before: &str) -> bool {
    #[rustfmt::skip]
    const LEADS: &[&str] = &[
        "of", "these", "them", "those", "which", "in", "total", "all", "altogether", "namely",
        "here", "there", "are", "is",
    ];
    let before = before.trim_end();
    if before.ends_with(" and") || before.ends_with(" or") {
        return false;
    }
    match before.strip_suffix(',') {
        Some(lead) => {
            let said: Vec<&str> = words(lead).collect();
            let last = said.iter().rev().take(3);
            !said.is_empty() && last.clone().all(|word| LEADS.contains(word))
        }
        None => true,
    }
}

/// Take the first match out of the text and hand it to `read`. A mark is
/// left behind so that later patterns cannot join the two sides. Nothing is
/// taken when the pattern is absent or `read` turns the match down.
pub(super) fn cut<T>(
    text: &mut String,
    pattern: &crate::harness::pattern::Regex,
    read: impl FnOnce(&regex::Captures) -> Option<T>,
) -> Option<T> {
    let found = pattern.captures(text)?;
    let range = found.get(0)?.range();
    let value = read(&found)?;
    text.replace_range(range, " ~ ");
    Some(value)
}

/// The text of a named group, or nothing when it took no part.
pub(super) fn named<'a>(found: &regex::Captures<'a>, group: &str) -> &'a str {
    found.name(group).map_or("", |m| m.as_str())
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
    pattern: &crate::harness::pattern::Regex,
    text: &'a str,
) -> Option<(regex::Captures<'a>, &'a str)> {
    let found = pattern.captures(text)?;
    let end = found.name("end")?.start();
    Some((found, text.get(end..)?))
}
