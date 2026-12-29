//! Fair dice: the exact chance of an event, optionally given another, by
//! listing every equally likely outcome.
use super::clauses::test;
use super::cond::{prime, Cmp, Test};
use super::text::{cap, fraction, number, ordinal, small, Reply};
use super::Question;

/// More outcomes than this would take too long to list.
const OUTCOMES: u64 = 300_000;

/// What can be asked about one roll of all the dice.
enum Event {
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
    fn holds(&self, roll: &[u64]) -> Option<bool> {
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
        r"((?:an? )?[a-z0-9-]+(?: or (?:an? )?[a-z0-9-]+)?|an? [a-z]+ number|(?:a (?:number|value|score) )?(?:[a-z]+ than|at least|at most) [a-z0-9-]+)"
    };
}

/// "the three numbers shown", "the dice", "they".
macro_rules! shown {
    () => {
        concat!(
            r"(?:the (?:(",
            num!(),
            r") )?(?:numbers|values|scores|faces|dice|results|rolls)",
            r"(?: shown| rolled| showing| thrown| obtained)?|they)"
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
        r")?|the (sum|total|product) (?:shown|rolled|score)|their (sum|total|product)) ",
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
        r" (?:add up to|sum to|total|add to|have (?:a )?(?:sum|total) of) (",
        num!(),
        ")$"
    )
    .captures(text)
    {
        if !whole(cap(&found, 1)) {
            return None;
        }
        return Some(Event::Sum(Test::Is(Cmp::Eq, number(cap(&found, 2))?)));
    }
    if let Some(found) = re!(
        r"^(?:(at least|exactly|at most|only|precisely) (",
        num!(),
        r")|(none|neither|no)|(all|both|each|every)(?: (",
        num!(),
        r"))?)(?: of the (?:(",
        num!(),
        r") )?dice| of them| dice| die)? (?:shows?|is|are|lands? on|comes? up) ",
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
    if let Some(found) = re!(
        r"^(?:(?:all|both)(?: (",
        num!(),
        r"))?(?: of the)? (?:dice|numbers|values|scores|faces)(?: shown| rolled)?|",
        shown!(),
        r") (?:are|show) (?:all )?(?:(different|distinct)|the same|equal|identical)",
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
        r"^the (first|second|third|fourth|fifth|sixth|last) (?:die|roll|throw|number)",
        r"(?: rolled| shown| thrown)? (?:shows|is|lands on|comes up) ",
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
        r"^the (first|second|third|fourth|fifth|sixth) (?:die|roll|throw|number) (?:shows|is) ",
        r"(?:a )?(greater|larger|higher|bigger|smaller|lower|less)(?: number)? than ",
        r"the (first|second|third|fourth|fifth|sixth)(?: die| roll| throw| number| one)?$"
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
        r"(?:number|value|score|roll)(?: shown| rolled)? (?:is|equals) ",
        test!(),
        "$"
    )
    .captures(text)?;
    Some(Event::Extreme(
        found.get(1).is_some(),
        test(cap(&found, 2))?,
    ))
}

fn event(text: &str, dice: usize, sides: u64) -> Option<Event> {
    if let Some(one) = single(text, dice, sides) {
        return Some(one);
    }
    let parts: Option<Vec<Event>> = text
        .split(" and ")
        .map(|part| single(part.trim_end_matches(','), dice, sides))
        .collect();
    parts.filter(|parts| parts.len() <= 6).map(Event::All)
}

pub(super) fn solve(question: &Question) -> Option<String> {
    let [setup, ask] = question.low.as_slice() else {
        return None;
    };
    if !(setup.contains("dice") || setup.contains(" die ")) {
        return None;
    }
    if question.reply != Some(Reply::Fraction) {
        return None;
    }
    let found = re!(
        r"^(?:(",
        num!(),
        r") ((?:fair |standard |ordinary |unbiased |regular |normal )+)(?:(",
        num!(),
        r")-sided )?dice are (?:rolled|thrown|tossed)",
        r"(?: once| together| at once| simultaneously| at the same time)?(?:,? and (.+))?",
        r"|(?:a|one) (?:single )?((?:fair |standard |ordinary |unbiased |regular |normal )+)(?:(",
        num!(),
        r")-sided )?(?:die|dice) is (?:rolled|thrown|tossed) (twice|(",
        num!(),
        ") times))$"
    )
    .captures(setup)?;
    let (dice, sides) = if found.get(1).is_some() {
        (small(cap(&found, 1))?, cap(&found, 3))
    } else if cap(&found, 7) == "twice" {
        (2, cap(&found, 6))
    } else {
        (small(cap(&found, 8))?, cap(&found, 6))
    };
    // "... are rolled and the numbers shown total 10" states what is known.
    let known = found.get(4).map(|m| m.as_str());
    let sides = if sides.is_empty() { 6 } else { number(sides)? };
    let outcomes = sides.checked_pow(u32::try_from(dice).ok()?)?;
    if !(1..=8).contains(&dice) || !(2..=20).contains(&sides) || outcomes > OUTCOMES {
        return None;
    }
    let found = re!(
        r"^(?:given that (.+?), )?(?:what is|what's|find|calculate|determine|work out) ",
        r"the (?:probability|chance) that (.+?)(?:,? given that (.+))?$"
    )
    .captures(ask)?;
    let wanted = event(cap(&found, 2), dice, sides)?;
    let given = match (known, found.get(1), found.get(3)) {
        (None, None, None) => None,
        (Some(text), None, None) => Some(event(text, dice, sides)?),
        (None, Some(text), None) | (None, None, Some(text)) => {
            Some(event(text.as_str(), dice, sides)?)
        }
        _ => return None,
    };
    let (mut hits, mut base) = (0u128, 0u128);
    let mut roll = vec![1u64; dice];
    for _ in 0..outcomes {
        let counted = match &given {
            Some(given) => given.holds(&roll)?,
            None => true,
        };
        if counted {
            base += 1;
            hits += u128::from(wanted.holds(&roll)?);
        }
        // Step to the next outcome like an odometer.
        for face in roll.iter_mut().rev() {
            if *face < sides {
                *face += 1;
                break;
            }
            *face = 1;
        }
    }
    fraction(hits, base)
}
