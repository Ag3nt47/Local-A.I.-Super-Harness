//! The grammar of conditions on a number: a run of clauses joined by commas,
//! "and" or "but", each either a property of the number ("is divisible by
//! 9", "contains the digit 5") or of its digits ("its first digit is twice
//! its last digit").
use super::cond::{Cmp, Cond, Pos, Test};
use super::text::{cap, digit, eat, list, number, small};
use regex::Captures;

/// A named digit place.
macro_rules! place {
    () => {
        concat!(
            r"(second-to-last|second to last|second last|next-to-last|penultimate",
            r"|first|second|third|fourth|fifth|sixth|seventh|eighth|ninth|tenth",
            r"|last|final|middle|leading|units|ones|tens|hundreds|thousands)"
        )
    };
}

/// The ways a clause points back at the number that owns the digits.
macro_rules! of {
    () => {
        "(?:its|their|the|whose)"
    };
}

/// "its first digit".
macro_rules! pos {
    () => {
        concat!(of!(), " ", place!(), " digit")
    };
}

/// A second digit, where "digit" may be left out: "the second".
macro_rules! other {
    () => {
        concat!("(?:that of )?", of!(), " ", place!(), "(?: digit| one)?")
    };
}

macro_rules! adds {
    () => {
        r"(?:add up to|sum to|total|add to|have (?:a )?(?:sum|total) of)"
    };
}

#[path = "places.rs"]
mod places;
#[path = "tidy.rs"]
mod tidy;
pub(super) use tidy::tidy;

/// Read a phrase such as "at least 5", "even" or "a multiple of 3".
pub(super) fn test(words: &str) -> Option<Test> {
    let (lead, tail) = words.rsplit_once(' ').unwrap_or(("", words));
    let value = number(tail);
    Some(match (lead, tail) {
        ("divisible by" | "a multiple of" | "a whole multiple of" | "an multiple of", _) => {
            Test::Multiple(value.filter(|k| *k > 0)?)
        }
        ("at least", _) => Test::Is(Cmp::Ge, value?),
        ("at most", _) => Test::Is(Cmp::Le, value?),
        ("not", _) => Test::Is(Cmp::Ne, value?),
        ("equal to" | "exactly" | "", _) if value.is_some() => Test::Is(Cmp::Eq, value?),
        (_, "even") | ("an even", "number") => Test::Even(true),
        (_, "odd") | ("an odd", "number") => Test::Even(false),
        (_, "prime") | ("a prime", "number") => Test::Prime,
        (_, "square") | ("a square", "number") => Test::Square,
        (_, "cube") | ("a cube", "number") => Test::Cube,
        _ => {
            let over = lead.strip_suffix(" than")?;
            let cmp = if matches!(over, "less" | "smaller" | "lower" | "fewer") {
                Cmp::Lt
            } else {
                Cmp::Gt
            };
            Test::Is(cmp, value?)
        }
    })
}

/// How many of a list of divisors must divide the number.
fn divisors(found: &Captures) -> Option<Cond> {
    let negated = !cap(found, 1).is_empty();
    let (numbers, joiner) = list(cap(found, 5))?;
    if numbers.contains(&0) {
        return None;
    }
    let n = numbers.len();
    let (cmp, wanted) = if !cap(found, 6).is_empty() {
        let either = matches!(cap(found, 4), "" | "either" | "either of" | "any of");
        if negated || !cap(found, 2).is_empty() || !either || joiner != "or" || n != 2 {
            return None;
        }
        (Cmp::Eq, 1)
    } else if !cap(found, 2).is_empty() {
        let k = small(cap(found, 3))?;
        if negated || k > n || n < 2 || joiner == "nor" {
            return None;
        }
        match cap(found, 2) {
            "at least" => (Cmp::Ge, k),
            "at most" => (Cmp::Le, k),
            _ => (Cmp::Eq, k),
        }
    } else {
        match (cap(found, 4), joiner, negated) {
            // A bare "8, 18" does not say whether one or all must divide.
            ("", "", false) if n == 1 => (Cmp::Eq, 1),
            ("", "", true) if n == 1 => (Cmp::Eq, 0),
            ("", "and", false) => (Cmp::Eq, n),
            ("", "or", false) => (Cmp::Ge, 1),
            ("", "or", true) => (Cmp::Eq, 0),
            ("both", "and", false) if n == 2 => (Cmp::Eq, n),
            ("all" | "all of" | "each of" | "every one of", "and", false) => (Cmp::Eq, n),
            ("any" | "any of", "and" | "or", false) => (Cmp::Ge, 1),
            ("either" | "either of", "or", false) => (Cmp::Ge, 1),
            ("any" | "any of" | "either" | "either of", "or", true) => (Cmp::Eq, 0),
            ("any" | "any of", "and", true) => (Cmp::Eq, 0),
            ("neither" | "neither of", "nor", false) if n == 2 => (Cmp::Eq, 0),
            ("none of", "and" | "or", false) => (Cmp::Eq, 0),
            _ => return None,
        }
    };
    Some(Cond::Divides(numbers, cmp, wanted))
}

/// A clause whose subject is the number itself.
fn verbal(text: &str) -> Option<(Vec<Cond>, &str)> {
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:(?:is|are) )?(not )?(?:(?:exactly |evenly )?divisible by",
            r"|(?:an? |integer |whole-number |whole )*multiples? of) ",
            r"(?:(at least|exactly|at most|only) (",
            num!(),
            r") of |(both|all of|all|each of|every one of|any of|any|either of|either",
            r"|neither of|neither|none of) )?(?:the numbers )?",
            list!(),
            r"(,? but not (?:by )?both)?"
        ),
        text,
    ) {
        return Some((vec![divisors(&found)?], rest));
    }
    if let Some((found, rest)) = eat(rule!(r"not (?:by|of) ", list!()), text) {
        let (numbers, joiner) = list(cap(&found, 1))?;
        if numbers.contains(&0) || !matches!(joiner, "" | "or") {
            return None;
        }
        return Some((vec![Cond::Divides(numbers, Cmp::Eq, 0)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:is|are) (?:an? )?(even|odd|prime|(?:perfect )?squares?|(?:perfect )?cubes?",
            r"|palindromes?|palindromic)(?: numbers?| integers?)?"
        ),
        text,
    ) {
        let kind = cap(&found, 1).trim_start_matches("perfect ");
        let cond = match kind.trim_end_matches('s') {
            "even" => Cond::Value(Test::Even(true)),
            "odd" => Cond::Value(Test::Even(false)),
            "prime" => Cond::Value(Test::Prime),
            "square" => Cond::Value(Test::Square),
            "cube" => Cond::Value(Test::Cube),
            _ => Cond::Palindrome,
        };
        return Some((vec![cond], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:is|are) ((?:(?:greater|more|larger|bigger|higher|less|smaller|lower) than",
            r"|at least|at most) ",
            num!(),
            ")"
        ),
        text,
    ) {
        return Some((vec![Cond::Value(test(cap(&found, 1))?)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:has|have|uses?|contains?|(?:is|are) made (?:up )?(?:of|from)|consists? of) ",
            r"(?:exactly )?(all|",
            num!(),
            r") (?:different|distinct) digits(?:,? (?:whose sum is|that add up to",
            r"|which add up to|adding up to|that sum to|with (?:a )?sum(?: of)?) (",
            num!(),
            "))?"
        ),
        text,
    ) {
        let count = match cap(&found, 1) {
            "all" => None,
            n => Some(small(n)?),
        };
        let mut conds = vec![Cond::Different(count)];
        if found.get(2).is_some() {
            let sum = Test::Is(Cmp::Eq, number(cap(&found, 2))?);
            conds.push(Cond::Sum(Vec::new(), sum));
        }
        return Some((conds, rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:has|have|(?:is|are) made (?:up )?of|consists? of|(?:is|are)) (",
            num!(),
            r") digits(?: long)?"
        ),
        text,
    ) {
        return Some((vec![Cond::Long(small(cap(&found, 1))?)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:is|are) an? (",
            num!(),
            r")-digit (?:whole )?(?:number|integer)s?"
        ),
        text,
    ) {
        return Some((vec![Cond::Long(small(cap(&found, 1))?)], rest));
    }
    if let Some((_, rest)) = eat(
        rule!(
            r"(?:has|have|uses?|contains?) no (?:repeated|repeating|duplicate|duplicated|recurring) digits?",
            r"|(?:has|have) no digits? (?:repeated|repeating|duplicated|in common|that repeats?)",
            r"|(?:has|have) all (?:of )?(?:its |their |the )?digits (?:different|unequal)",
            r"|(?:has|have|uses?) (?:only )?(?:unique|non-repeating|unrepeated) digits",
            r"|repeats? no digits?",
            r"|(?:has|have) digits (?:that |which )?are all (?:different|distinct)",
            r"|(?:does not|do not|never) repeats? (?:a|any) digit",
            r"|(?:uses?|contains?) no digit (?:more than once|twice)"
        ),
        text,
    ) {
        return Some((vec![Cond::Different(None)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:(do not|does not) )?(?:contain|include|feature|use|have|ha)s? ",
            r"(?:(no|at least one|exactly one|at least|exactly)(?: (",
            num!(),
            r"))? )?(?:(the digit|digit|an?) )?",
            r"\b(\d|zero|one|two|three|four|five|six|seven|eight|nine)(?:'?s)?\b",
            r"(?: (?:appearing|occurring|showing up|present))?(?: (?:somewhere|anywhere))??",
            r"(?: as (?:a|one of (?:its|their|the)) digits?| among (?:its|their|the) digits",
            r"| in (?:it|them|its digits|their digits))?",
            r"(?: (somewhere|anywhere|at least once|at least twice|exactly once|only once",
            r"|exactly twice))?"
        ),
        text,
    ) {
        return Some((vec![contains(&found)?], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:the digit|digit|an?) (",
            digit!(),
            r") (?:(does not|do not|never) )?(?:appears?|occurs?|is present|shows up|is used",
            r"|features?)(?: (?:in|among) (?:it|them|its digits|their digits|the digits))?",
            r"(?: (somewhere|anywhere|at least once|at least twice|exactly once|only once",
            r"|exactly twice))?"
        ),
        text,
    ) {
        let d = digit(cap(&found, 1))?;
        let (cmp, n) = match (found.get(2).is_some(), cap(&found, 3)) {
            (true, "") => (Cmp::Eq, 0),
            (false, "" | "somewhere" | "anywhere" | "at least once") => (Cmp::Ge, 1),
            (false, "at least twice") => (Cmp::Ge, 2),
            (false, "exactly once" | "only once") => (Cmp::Eq, 1),
            (false, "exactly twice") => (Cmp::Eq, 2),
            _ => return None,
        };
        return Some((vec![Cond::Holds(d, cmp, n)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:(at least one|exactly one|one|none|exactly two|at least two) of ",
            r"(?:its|their|the) digits|(at least one|exactly one|no) digit) ",
            r"(?:is|are|equals) (?:an? |the digit )?(",
            digit!(),
            ")"
        ),
        text,
    ) {
        let amount = found.get(1).or(found.get(2))?.as_str();
        let (cmp, n) = match amount {
            "at least one" | "one" => (Cmp::Ge, 1),
            "exactly one" => (Cmp::Eq, 1),
            "exactly two" => (Cmp::Eq, 2),
            "at least two" => (Cmp::Ge, 2),
            _ => (Cmp::Eq, 0),
        };
        return Some((vec![Cond::Holds(digit(cap(&found, 3))?, cmp, n)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:has|have) (?:a )?(?:digit sum|sum of digits)(?: of| equal to| that is| which is)? ",
            test!()
        ),
        text,
    ) {
        return Some((vec![Cond::Sum(Vec::new(), test(cap(&found, 1))?)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:has|have) digits (?:that |which )?",
            adds!(),
            " (",
            num!(),
            ")"
        ),
        text,
    ) {
        let sum = Test::Is(Cmp::Eq, number(cap(&found, 1))?);
        return Some((vec![Cond::Sum(Vec::new(), sum)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:leaves?|gives?|has|have) (?:a )?remainder (?:of )?(",
            num!(),
            r") (?:when|on being|if|after being) divided by (",
            num!(),
            r")|leaves? (",
            num!(),
            r") (?:as (?:a |the )?remainder )?when divided by (",
            num!(),
            ")"
        ),
        text,
    ) {
        let (r, k) = if found.get(1).is_some() {
            (1, 2)
        } else {
            (3, 4)
        };
        let (r, k) = (number(cap(&found, r))?, number(cap(&found, k))?);
        return (r < k).then_some((vec![Cond::Remainder(k, r)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(end|begin|start)s? (?:in|with) (?:the digit |an? )?(",
            digit!(),
            r")(?: or (?:an? )?(",
            digit!(),
            "))?"
        ),
        text,
    ) {
        let side = if cap(&found, 1) == "end" {
            Pos::Right(0)
        } else {
            Pos::Left(0)
        };
        let mut allowed = vec![digit(cap(&found, 2))?];
        if found.get(3).is_some() {
            allowed.push(digit(cap(&found, 3))?);
        }
        return Some((vec![Cond::DigitIn(side, allowed)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:uses?|contains?|(?:is|are) (?:made|formed|built) (?:up )?(?:of|from|using|with)",
            r"|consists? of) (?:only )?the digits ",
            list!(),
            r",? (?:each )?(?:used )?(?:exactly )?once(?: each)?"
        ),
        text,
    ) {
        let (numbers, joiner) = list(cap(&found, 1))?;
        if joiner == "or" || joiner == "nor" {
            return None;
        }
        let wanted: Option<Vec<u8>> = numbers
            .iter()
            .map(|n| u8::try_from(*n).ok().filter(|d| *d <= 9))
            .collect();
        return Some((vec![Cond::Uses(wanted?)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:has|have) (?:its |their )?digits in (strictly )?",
            r"(increasing|ascending|rising|decreasing|descending|falling) order",
            r"(?: from left to right)?"
        ),
        text,
    ) {
        return Some((vec![ordered(cap(&found, 2), cap(&found, 1))], rest));
    }
    None
}

pub(super) fn ordered(direction: &str, strict: &str) -> Cond {
    Cond::Ordered {
        rising: matches!(direction, "increasing" | "ascending" | "rising"),
        strict: !strict.is_empty(),
    }
}

fn contains(found: &Captures) -> Option<Cond> {
    let negated = !cap(found, 1).is_empty();
    let (amount, count, marker, tail) =
        (cap(found, 2), cap(found, 3), cap(found, 4), cap(found, 6));
    let d = digit(cap(found, 5))?;
    // "contain five" could be a count of something; a digit needs a marker.
    let written = cap(found, 5).starts_with(|c: char| c.is_ascii_digit());
    if marker.is_empty() && amount.is_empty() && !written {
        return None;
    }
    let (cmp, n) = match (negated, amount, tail) {
        (true, "", "") => (Cmp::Eq, 0),
        (false, "no", "") => (Cmp::Eq, 0),
        (false, "", "" | "somewhere" | "anywhere" | "at least once") => (Cmp::Ge, 1),
        (false, "at least one", "") => (Cmp::Ge, 1),
        (false, "", "at least twice") => (Cmp::Ge, 2),
        (false, "", "exactly once" | "only once") => (Cmp::Eq, 1),
        (false, "exactly one", "") => (Cmp::Eq, 1),
        (false, "", "exactly twice") => (Cmp::Eq, 2),
        (false, "at least", "") => (Cmp::Ge, small(count)?),
        (false, "exactly", "") => (Cmp::Eq, small(count)?),
        _ => return None,
    };
    if matches!(amount, "at least" | "exactly") == count.is_empty() {
        return None;
    }
    Some(Cond::Holds(d, cmp, n))
}

/// Read a whole run of clauses. `subjects` are the ways the text may name
/// the number again, such as "it" or "the code".
pub(super) fn read(text: &str, subjects: &[&str]) -> Option<Vec<Cond>> {
    // Openers that only tie a clause to the number, and verb forms that
    // stand in for "have", "are" and "contain".
    const TIES: [&str; 8] = [
        "in which ",
        "where ",
        "such that ",
        "so that ",
        "for which ",
        "that ",
        "which ",
        "who ",
    ];
    const FORMS: [(&str, &str); 6] = [
        ("with ", "have "),
        ("having ", "have "),
        ("being ", "are "),
        ("containing ", "contain "),
        ("including ", "include "),
        ("using ", "use "),
    ];
    let mut rest = text.trim();
    let mut out = Vec::new();
    let mut held;
    loop {
        for tie in TIES {
            rest = rest.strip_prefix(tie).unwrap_or(rest);
        }
        for subject in subjects {
            if let Some(after) = rest.strip_prefix(subject).and_then(|r| r.strip_prefix(' ')) {
                rest = after;
                break;
            }
        }
        rest = rest.strip_prefix("also ").unwrap_or(rest);
        if let Some((form, verb)) = FORMS.iter().find(|(form, _)| rest.starts_with(form)) {
            held = format!("{verb}{}", rest.get(form.len()..)?);
            rest = &held;
        }
        // "but not by 6" only continues a clause about divisibility.
        let goes_on = rest.starts_with("not by ") || rest.starts_with("not of ");
        if goes_on && !matches!(out.last(), Some(Cond::Divides(..))) {
            return None;
        }
        let (conds, after) = verbal(rest).or_else(|| places::read(rest, out.last()))?;
        out.extend(conds);
        if after.is_empty() {
            return Some(out);
        }
        if out.len() > 12 {
            return None;
        }
        let after = [", and ", ", but ", "; and ", ", ", "; ", " and ", " but "]
            .iter()
            .find_map(|joiner| after.strip_prefix(joiner))?;
        // The text read so far is done with; keep an owned copy to go on.
        held = after.to_string();
        rest = &held;
    }
}
