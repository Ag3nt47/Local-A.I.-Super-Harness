//! Fair dice: the exact chance of an event, optionally given another, by
//! listing every equally likely outcome.
use super::clauses::test;
use super::cond::{prime, Cmp, Test};
use super::text::{cap, number, ordinal, small};

/// More outcomes than this would take too long to list.
pub(super) const OUTCOMES: u64 = 300_000;

/// What can be asked about one roll of all the dice.
pub(super) enum Event {
    Sum(Test),
    Product(Test),
    /// How many dice show one of the faces in the mask.
    Count(u32, Cmp, usize),
    /// How many different numbers show.
    Distinct(Cmp, usize),
    /// The largest number of dice sharing a number.
    Most(Cmp, usize),
    /// One die, counted from the first or (`true`) from the last.
    At(usize, bool, u32),
    /// Two dice compared.
    Order(usize, Cmp, usize),
    /// The highest (`true`) or lowest number shown.
    Extreme(bool, Test),
    All(Vec<Event>),
}

impl Event {
    pub(super) fn holds(&self, roll: &[u64]) -> Option<bool> {
        let shown = |mask: u32, face: u64| mask.checked_shr(face as u32).unwrap_or(0) & 1 == 1;
        let same = |face: &u64| roll.iter().filter(|f| *f == face).count();
        Some(match self {
            Event::Sum(check) => check.of(roll.iter().sum())?,
            Event::Product(check) => {
                let product = roll.iter().try_fold(1u64, |p, f| p.checked_mul(*f))?;
                check.of(product)?
            }
            Event::Count(mask, cmp, n) => {
                cmp.of(roll.iter().filter(|f| shown(*mask, **f)).count(), *n)
            }
            Event::Distinct(cmp, n) => {
                let firsts = roll.iter().enumerate();
                let kinds = firsts.filter(|(i, f)| !roll.iter().take(*i).any(|g| g == *f));
                cmp.of(kinds.count(), *n)
            }
            Event::Most(cmp, n) => cmp.of(roll.iter().map(same).max()?, *n),
            Event::At(place, back, mask) => {
                let at = if *back {
                    roll.len().checked_sub(place + 1)?
                } else {
                    *place
                };
                shown(*mask, *roll.get(at)?)
            }
            Event::Order(a, cmp, b) => cmp.of(roll.get(*a)?, roll.get(*b)?),
            Event::Extreme(top, check) => {
                let pick = if *top {
                    roll.iter().max()
                } else {
                    roll.iter().min()
                };
                check.of(*pick?)?
            }
            Event::All(parts) => {
                for part in parts {
                    if !part.holds(roll)? {
                        return Some(false);
                    }
                }
                true
            }
        })
    }
}

/// The faces a phrase such as "a 4", "an even number" or "more than 4"
/// allows, as a bit per face.
fn faces(words: &str, sides: u64) -> Option<u32> {
    let found = re!(
        "^(?:(?:an? )?(",
        num!(),
        ")(?: or (?:an? )?(",
        num!(),
        r"))?|an? (even|odd|prime) number|(?:a number |a value |a score )?",
        r"((?:greater|more|larger|higher|bigger|less|smaller|lower) than|at least|at most) (",
        num!(),
        "))$"
    )
    .captures(words)?;
    let mut mask = 0u32;
    for face in 1..=sides {
        let allowed = if found.get(1).is_some() {
            let other = found.get(2).map(|m| number(m.as_str()));
            number(cap(&found, 1))? == face || other == Some(Some(face))
        } else if found.get(3).is_some() {
            match cap(&found, 3) {
                "even" => face % 2 == 0,
                "odd" => face % 2 == 1,
                _ => prime(face)?,
            }
        } else {
            let bound = number(cap(&found, 5))?;
            match cap(&found, 4) {
                "at least" => face >= bound,
                "at most" => face <= bound,
                "less than" | "smaller than" | "lower than" => face < bound,
                _ => face > bound,
            }
        };
        if allowed {
            mask |= 1u32.checked_shl(u32::try_from(face).ok()?)?;
        }
    }
    // A face the dice do not have means the question was misread.
    let named = [found.get(1), found.get(2)];
    let real = |m: &regex::Match| number(m.as_str()).is_some_and(|f| (1..=sides).contains(&f));
    named.iter().flatten().all(real).then_some(mask)
}

macro_rules! face {
    () => {
        r"(?:the (?:number|value|face|score) )?((?:an? )?[a-z0-9-]+(?: or (?:an? )?[a-z0-9-]+)?|an? [a-z]+ number|(?:a (?:number|value|score) )?(?:[a-z]+ than|at least|at most) [a-z0-9-]+)"
    };
}

/// "the three numbers shown", "the dice", "they".
macro_rules! shown {
    () => {
        concat!(
            r"(?:the (?:(",
            num!(),
            r") )?(?:top |upper |uppermost |upturned )?",
            r"(?:numbers|values|scores|faces|dice|results|rolls|outcomes)",
            r"(?: (?:on|of|from) the dice)?",
            r"(?: shown| rolled| showing| thrown| obtained| facing up| on top",
            r"| (?:that|which) (?:come|comes|came|show|shows|turn|turns) up| (?:that|which) (?:appear|show)",
            r"| (?:she|he|you|they|we|i) (?:gets?|rolls?|sees?|obtains?|throws?|got|rolled|threw))?",
            r"|they)"
        )
    };
}

fn amount(word: &str) -> Cmp {
    match word {
        "at least" => Cmp::Ge,
        "at most" => Cmp::Le,
        _ => Cmp::Eq,
    }
}

fn single(text: &str, dice: usize, sides: u64) -> Option<Event> {
    let whole = |word: &str| word.is_empty() || small(word) == Some(dice);
    if let Some(found) = re!(
        r"^(?:the (sum|total|product)(?: of ",
        shown!(),
        r")?|the (sum|total|product) (?:shown|rolled|score|showing)",
        r"|(?:their|the combined|the overall) (sum|total|product)) ",
        r"(?:is|equals|comes to) ",
        test!(),
        "$"
    )
    .captures(text)
    {
        if !whole(cap(&found, 2)) {
            return None;
        }
        let word = found.get(1).or(found.get(3)).or(found.get(4))?.as_str();
        let check = test(cap(&found, 5))?;
        return Some(if word == "product" {
            Event::Product(check)
        } else {
            Event::Sum(check)
        });
    }
    if let Some(found) = re!(
        "^",
        shown!(),
        r" (?:add up to|sum to|total|add to|have (?:a )?(?:sum|total) of|(multiply to",
        r"|have (?:a )?product of)) ",
        test!(),
        "$"
    )
    .captures(text)
    {
        if !whole(cap(&found, 1)) {
            return None;
        }
        let check = test(cap(&found, 3))?;
        return Some(if found.get(2).is_some() {
            Event::Product(check)
        } else {
            Event::Sum(check)
        });
    }
    if let Some(found) = re!(
        r"^(?:(at least|exactly|at most|only|precisely) (",
        num!(),
        r")|(none|neither|no)|(all|both|each|every)(?: (",
        num!(),
        r"))?)(?: of the (?:(",
        num!(),
        r") )?(?:dice|rolls|throws|scores|numbers|results|values|faces)",
        r"| of the (?:two|three|four|five|six)| of them| dice| die",
        r"| rolls?| throws?)? ",
        r"(?:shows?|is|are|lands? on|comes? up|turns? up) ",
        face!(),
        "$"
    )
    .captures(text)
    {
        if !whole(cap(&found, 5)) || !whole(cap(&found, 6)) {
            return None;
        }
        let duo = matches!(cap(&found, 3), "neither") || cap(&found, 4) == "both";
        if duo && dice != 2 {
            return None;
        }
        let mask = faces(cap(&found, 7), sides)?;
        let (cmp, count) = if found.get(1).is_some() {
            (amount(cap(&found, 1)), small(cap(&found, 2))?)
        } else if found.get(3).is_some() {
            (Cmp::Eq, 0)
        } else {
            (Cmp::Eq, dice)
        };
        return (count <= dice).then_some(Event::Count(mask, cmp, count));
    }
    // "A 4 appears on at least one die", "a 4 is rolled at least once".
    if let Some(found) = re!(
        "^(?:the (?:number|value|face|score) |an? )(",
        num!(),
        r") (?:appears?|shows?(?: up)?|turns? up|comes? up|is rolled|is showing|is shown",
        r"|is thrown|occurs?|is seen)(?: on (at least|exactly|at most) (",
        num!(),
        r")(?: of the(?: ",
        num!(),
        r")?)? (?:dice|die)| (at least once|exactly once|at least twice|exactly twice))?$"
    )
    .captures(text)
    {
        let mask = faces(cap(&found, 1), sides)?;
        let (cmp, count) = match (cap(&found, 2), cap(&found, 4)) {
            ("", "" | "at least once") => (Cmp::Ge, 1),
            ("", "exactly once") => (Cmp::Eq, 1),
            ("", "at least twice") => (Cmp::Ge, 2),
            ("", _) => (Cmp::Eq, 2),
            (word, _) => (amount(word), small(cap(&found, 3))?),
        };
        return (count <= dice).then_some(Event::Count(mask, cmp, count));
    }
    // "At least one 4 is rolled", "no 4 appears", "there are exactly two 4s".
    if let Some(found) = re!(
        r"^(?:there (?:is|are) )?(?:(at least|exactly|at most) (",
        num!(),
        r")|(no))(?: (?:number|face|value))? (",
        num!(),
        r")(?:'?s)?(?: (?:is|are) (?:rolled|shown|showing|thrown|seen)| appears?",
        r"| shows?(?: up)?| comes? up| turns? up)?",
        r"(?: (?:among|on|in) (?:them|the dice|the numbers(?: shown| rolled)?))?$"
    )
    .captures(text)
    {
        let mask = faces(cap(&found, 4), sides)?;
        let (cmp, count) = if found.get(3).is_some() {
            (Cmp::Eq, 0)
        } else {
            (amount(cap(&found, 1)), small(cap(&found, 2))?)
        };
        // A bare "at least one 4" with no verb is too thin to trust.
        let stated = text.starts_with("there ") || text.split(' ').count() > 4;
        return (stated && count <= dice).then_some(Event::Count(mask, cmp, count));
    }
    if let Some(found) = re!(
        r"^(?:(?:all|both)(?: (",
        num!(),
        r"))?(?: of the| of them)?(?: (?:dice|numbers|values|scores|faces|results|rolls))?",
        r"(?: shown| rolled)?|",
        shown!(),
        r") (?:are|show|have|give) (?:all )?(?:(different|distinct)|the same|equal|identical)",
        r"(?: numbers?| values?)?$",
        r"|^no two(?: of the)? (?:dice|numbers) (?:show |are )(?:the same|equal)(?: number)?$"
    )
    .captures(text)
    {
        if !whole(cap(&found, 1)) || !whole(cap(&found, 2)) {
            return None;
        }
        let all_differ = found.get(3).is_some() || text.starts_with("no two");
        return Some(Event::Distinct(Cmp::Eq, if all_differ { dice } else { 1 }));
    }
    if let Some(found) = re!(
        r"^(at least|exactly) (",
        num!(),
        r")(?: of the(?: ",
        num!(),
        r")? dice| of them| dice)? (?:show|are|have) (?:the same|equal)(?: numbers?| values?)?$"
    )
    .captures(text)
    {
        let count = small(cap(&found, 2))?;
        // "Exactly two the same" only has one reading among three dice.
        if count < 2 || count > dice || (cap(&found, 1) == "exactly" && dice != 3) {
            return None;
        }
        return Some(Event::Most(amount(cap(&found, 1)), count));
    }
    if let Some(found) = re!(
        r"^the (first|second|third|fourth|fifth|sixth|last) ",
        r"(?:die|roll|throw|number|result|toss|value|score|outcome)",
        r"(?: rolled| shown| thrown)? (?:shows|is|lands on|comes up|gives) ",
        face!(),
        "$"
    )
    .captures(text)
    {
        let mask = faces(cap(&found, 2), sides)?;
        return match cap(&found, 1) {
            "last" => Some(Event::At(0, true, mask)),
            place => {
                let at = ordinal(place)?.checked_sub(1)?;
                (at < dice).then_some(Event::At(at, false, mask))
            }
        };
    }
    if let Some(found) = re!(
        r"^the (first|second|third|fourth|fifth|sixth) ",
        r"(?:die|roll|throw|number|result|toss|value|score|outcome) (?:shows|is) ",
        r"(?:a )?(greater|larger|higher|bigger|smaller|lower|less)(?: number)? than ",
        r"the (first|second|third|fourth|fifth|sixth)",
        r"(?: die| roll| throw| number| one| result| toss| value| score| outcome)?$"
    )
    .captures(text)
    {
        let a = ordinal(cap(&found, 1))?.checked_sub(1)?;
        let b = ordinal(cap(&found, 3))?.checked_sub(1)?;
        let cmp = if matches!(cap(&found, 2), "smaller" | "lower" | "less") {
            Cmp::Lt
        } else {
            Cmp::Gt
        };
        return (a < dice && b < dice && a != b).then_some(Event::Order(a, cmp, b));
    }
    let found = re!(
        r"^the (?:(largest|highest|greatest|biggest|maximum)|smallest|lowest|least|minimum) ",
        r"(?:(?:number|value|score|roll|result|face)(?: shown| rolled| showing)?",
        r"|of the (?:numbers|values|scores|rolls|results|faces)(?: shown| rolled)?) ",
        r"(?:is|equals) ",
        test!(),
        "$"
    )
    .captures(text)?;
    Some(Event::Extreme(
        found.get(1).is_some(),
        test(cap(&found, 2))?,
    ))
}

/// Fold other tenses and other words for "exactly" and "shows" into the
/// wording the event patterns know.
fn tidy(text: &str) -> String {
    let swaps: [(&crate::harness::pattern::Regex, &str); 11] = [
        (re!(r"\bone or more\b"), "at least one"),
        (re!(r"\b(?:precisely|just)\b"), "exactly"),
        (re!(r"\bwas\b"), "is"),
        (re!(r"\bwere\b"), "are"),
        (re!(r"\b(?:showed|displayed|displays)\b"), "shows"),
        (re!(r"\bdisplay\b"), "show"),
        (re!(r"\b(?:came|turned) up\b"), "comes up"),
        (re!(r"\blanded on\b"), "lands on"),
        (
            re!(
                r"^(?:it is (?:known|given|found|seen|observed|noted) that|(?:you|we) (?:are told|know|learn|see|observe|find) that",
                r"|(?:you|we) are told|it turns out that|are told that|is told that) "
            ),
            "",
        ),
        (re!(r"\bdistinct\b"), "different"),
        (re!(r"\bfaces showing\b"), "faces"),
    ];
    let mut text = text.trim().trim_end_matches(',').to_string();
    for (pattern, with) in swaps {
        if pattern.is_match(&text) {
            text = pattern.replace_all(&text, with).into_owned();
        }
    }
    text
}

pub(super) fn event(text: &str, dice: usize, sides: u64) -> Option<Event> {
    let text = tidy(text);
    if let Some(one) = single(&text, dice, sides) {
        return Some(one);
    }
    let parts: Option<Vec<Event>> = text
        .split(" and ")
        .map(|part| single(part.trim_end_matches(','), dice, sides))
        .collect();
    parts.filter(|parts| parts.len() <= 6).map(Event::All)
}
