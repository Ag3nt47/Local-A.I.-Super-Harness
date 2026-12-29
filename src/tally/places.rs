//! Clauses about particular digits of a number: their sum, whether they
//! differ, and how the digit in one place relates to another.
use super::super::cond::{Cmp, Cond, Pos, Test};
use super::super::text::{cap, digit, eat, number, ordinal, small};
use super::{ordered, test};

fn place(word: &str) -> Option<Pos> {
    Some(match word {
        "last" | "final" | "units" | "ones" => Pos::Right(0),
        "tens" | "penultimate" | "second-to-last" | "second to last" | "second last"
        | "next-to-last" => Pos::Right(1),
        "hundreds" => Pos::Right(2),
        "thousands" => Pos::Right(3),
        "leading" => Pos::Left(0),
        "middle" => Pos::Middle,
        _ => Pos::Left(ordinal(word)?.checked_sub(1)?),
    })
}

fn bigger(word: &str) -> bool {
    !matches!(word, "less" | "fewer" | "smaller" | "lower")
}

/// An optional stated digit count, checked against the real length.
fn sized(count: &str, cond: Cond) -> Option<Vec<Cond>> {
    if count.is_empty() {
        return Some(vec![cond]);
    }
    Some(vec![Cond::Length(small(count)?), cond])
}

/// A clause whose subject is one or more digits of the number.
/// `earlier` is the clause just before, which decides whether a clause
/// with no subject of its own can be about the digits.
pub(super) fn read<'a>(text: &'a str, earlier: Option<&Cond>) -> Option<(Vec<Cond>, &'a str)> {
    let about_digits = matches!(
        earlier,
        Some(Cond::Long(_) | Cond::Different(_) | Cond::Product(_) | Cond::Ordered { .. })
    ) || matches!(earlier, Some(Cond::Sum(places, _)) if places.is_empty());
    if about_digits {
        if let Some((found, rest)) = eat(
            rule!(
                r"(?:(?:they|these|which|all of them) )?",
                adds!(),
                " (",
                num!(),
                r")|all (?:of them )?(different|distinct)"
            ),
            text,
        ) {
            let cond = if found.get(2).is_some() {
                Cond::Different(None)
            } else {
                Cond::Sum(Vec::new(), Test::Is(Cmp::Eq, number(cap(&found, 1))?))
            };
            return Some((vec![cond], rest));
        }
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:all (?:of )?)?",
            of!(),
            r"(?: (",
            num!(),
            r"))? digits ",
            adds!(),
            " (",
            num!(),
            ")"
        ),
        text,
    ) {
        let sum = Test::Is(Cmp::Eq, number(cap(&found, 2))?);
        return Some((sized(cap(&found, 1), Cond::Sum(Vec::new(), sum))?, rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"the (sum|total|product) of (?:all (?:of )?)?",
            of!(),
            r"(?: (",
            num!(),
            r"))? digits (?:is|equals|comes to) ",
            test!()
        ),
        text,
    ) {
        let check = test(cap(&found, 3))?;
        let cond = if cap(&found, 1) == "product" {
            Cond::Product(check)
        } else {
            Cond::Sum(Vec::new(), check)
        };
        return Some((sized(cap(&found, 2), cond)?, rest));
    }
    if let Some((found, rest)) = eat(rule!(of!(), r" digit sum (?:is|equals) ", test!()), text) {
        return Some((vec![Cond::Sum(Vec::new(), test(cap(&found, 1))?)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:all (?:of )?)?(?:",
            of!(),
            r" )?(?:(",
            num!(),
            r") )?digits are (?:all )?(?:pairwise |mutually )?(?:different|distinct|unequal)",
            r"(?: from (?:each other|one another))?",
            r"|(?:each|every) digit is (?:different|distinct|unique)",
            r"(?: from (?:the|all the) (?:others|rest))?"
        ),
        text,
    ) {
        return Some((sized(cap(&found, 1), Cond::Different(None))?, rest));
    }
    if let Some((_, rest)) = eat(
        rule!(
            r"no digit (?:is repeated|repeats|is used twice|is the same as another",
            r"|(?:is used|appears|occurs|is repeated|shows up) (?:more than once|twice))",
            r"|none of ",
            of!(),
            r" digits (?:is repeated|repeats?|are repeated|(?:is|are) the same)",
            r"|no two (?:of ",
            of!(),
            r" )?digits are (?:the same|equal|alike)"
        ),
        text,
    ) {
        return Some((vec![Cond::Different(None)], rest));
    }
    if let Some((found, rest)) = eat(rule!(pos!(), " (?:is|equals) ", test!()), text) {
        let cond = Cond::Digit(place(cap(&found, 1))?, test(cap(&found, 2))?);
        return Some((vec![cond], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            pos!(),
            r" (?:is|equals) (twice|double|triple|treble|half|one half|a half|a third|one third",
            r"|a quarter|one quarter|(",
            num!(),
            r") times) (?:of )?",
            other!()
        ),
        text,
    ) {
        let (a, b) = (place(cap(&found, 1))?, place(cap(&found, 4))?);
        // (p, q): p times this digit equals q times the other.
        let (p, q) = match cap(&found, 2) {
            "twice" | "double" => (1, 2),
            "triple" | "treble" => (1, 3),
            "half" | "one half" | "a half" => (2, 1),
            "a third" | "one third" => (3, 1),
            "a quarter" | "one quarter" => (4, 1),
            _ => (1, i64::try_from(number(cap(&found, 3))?).ok()?),
        };
        return Some((vec![Cond::Linear(vec![(a, p), (b, -q)], 0, Cmp::Eq)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            pos!(),
            " is (",
            num!(),
            r") (more|greater|larger|bigger|higher|less|fewer|smaller|lower) than ",
            other!(),
            "|",
            pos!(),
            r" exceeds ",
            other!(),
            " by (",
            num!(),
            ")"
        ),
        text,
    ) {
        let (a, b, k, up) = if found.get(1).is_some() {
            (1, 4, 2, bigger(cap(&found, 3)))
        } else {
            (5, 6, 7, true)
        };
        let (a, b) = (place(cap(&found, a))?, place(cap(&found, b))?);
        let k = i64::try_from(number(cap(&found, k))?).ok()?;
        let constant = if up { -k } else { k };
        let cond = Cond::Linear(vec![(a, 1), (b, -1)], constant, Cmp::Eq);
        return Some((vec![cond], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            pos!(),
            r" (?:is|equals) ",
            other!(),
            r" (plus|minus|increased by|decreased by|reduced by) (",
            num!(),
            r")|",
            pos!(),
            r" is (greater|larger|bigger|higher|more|less|smaller|lower|fewer) than ",
            other!(),
            " by (",
            num!(),
            ")"
        ),
        text,
    ) {
        let (a, b, k, up) = if found.get(1).is_some() {
            let up = matches!(cap(&found, 3), "plus" | "increased by");
            (1, 2, 4, up)
        } else {
            (5, 7, 8, bigger(cap(&found, 6)))
        };
        let (a, b) = (place(cap(&found, a))?, place(cap(&found, b))?);
        let k = i64::try_from(number(cap(&found, k))?).ok()?;
        let constant = if up { -k } else { k };
        let cond = Cond::Linear(vec![(a, 1), (b, -1)], constant, Cmp::Eq);
        return Some((vec![cond], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            pos!(),
            r" is (greater|larger|bigger|higher|more|less|smaller|lower) than ",
            other!()
        ),
        text,
    ) {
        let (a, b) = (place(cap(&found, 1))?, place(cap(&found, 3))?);
        let cmp = if bigger(cap(&found, 2)) {
            Cmp::Gt
        } else {
            Cmp::Lt
        };
        return Some((vec![Cond::Linear(vec![(a, 1), (b, -1)], 0, cmp)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            pos!(),
            r" (?:(is equal to|equals|is the same as|matches|is identical to)",
            r"|is different from|differs from|is not equal to|is not the same as) ",
            other!(),
            "|",
            pos!(),
            " and ",
            other!(),
            r" are (?:the same|equal|identical)"
        ),
        text,
    ) {
        let (a, b, cmp) = if found.get(1).is_some() {
            let same = found.get(2).is_some();
            (1, 3, if same { Cmp::Eq } else { Cmp::Ne })
        } else {
            (4, 5, Cmp::Eq)
        };
        let (a, b) = (place(cap(&found, a))?, place(cap(&found, b))?);
        return Some((vec![Cond::Linear(vec![(a, 1), (b, -1)], 0, cmp)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            pos!(),
            r" (?:is|equals) the sum of (?:",
            other!(),
            " and ",
            other!(),
            "|",
            of!(),
            r" ",
            place!(),
            " and ",
            place!(),
            " digits)"
        ),
        text,
    ) {
        let (b, c) = if found.get(2).is_some() {
            (2, 3)
        } else {
            (4, 5)
        };
        let terms = vec![
            (place(cap(&found, 1))?, 1),
            (place(cap(&found, b))?, -1),
            (place(cap(&found, c))?, -1),
        ];
        return Some((vec![Cond::Linear(terms, 0, Cmp::Eq)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"the sum of (?:",
            pos!(),
            " and ",
            other!(),
            "|",
            of!(),
            r" ",
            place!(),
            " and ",
            place!(),
            r" digits) (?:is|equals) ",
            test!()
        ),
        text,
    ) {
        let (a, b) = if found.get(1).is_some() {
            (1, 2)
        } else {
            (3, 4)
        };
        let places = vec![place(cap(&found, a))?, place(cap(&found, b))?];
        return Some((vec![Cond::Sum(places, test(cap(&found, 5))?)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            "(?:",
            pos!(),
            " and ",
            other!(),
            "|",
            of!(),
            r" ",
            place!(),
            " and ",
            place!(),
            r" digits) (?:(differ by)|",
            adds!(),
            ") (",
            num!(),
            ")"
        ),
        text,
    ) {
        let (a, b) = if found.get(1).is_some() {
            (1, 2)
        } else {
            (3, 4)
        };
        let (a, b) = (place(cap(&found, a))?, place(cap(&found, b))?);
        let k = number(cap(&found, 6))?;
        let cond = if found.get(5).is_some() {
            Cond::Gap(a, b, k)
        } else {
            Cond::Sum(vec![a, b], Test::Is(Cmp::Eq, k))
        };
        return Some((vec![cond], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"the difference between ",
            pos!(),
            " and ",
            other!(),
            r" (?:is|equals) (",
            num!(),
            ")"
        ),
        text,
    ) {
        let (a, b) = (place(cap(&found, 1))?, place(cap(&found, 2))?);
        return Some((vec![Cond::Gap(a, b, number(cap(&found, 3))?)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            "(?:the sum of ",
            of!(),
            r" (first|last) (two|three|four) digits (?:is|equals)|",
            of!(),
            r" (first|last) (two|three|four) digits ",
            adds!(),
            ") ",
            test!()
        ),
        text,
    ) {
        let (side, count) = if found.get(1).is_some() {
            (1, 2)
        } else {
            (3, 4)
        };
        let count = small(cap(&found, count))?;
        let first = cap(&found, side) == "first";
        let places = (0..count)
            .map(|i| if first { Pos::Left(i) } else { Pos::Right(i) })
            .collect();
        return Some((vec![Cond::Sum(places, test(cap(&found, 5))?)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            "the (",
            digit!(),
            r") (?:comes|is|appears|sits|stands|lies) ",
            r"(?:(immediately|directly|right|just|somewhere|anywhere) )?",
            r"(before|after|to the left of|to the right of|ahead of|behind) the (",
            digit!(),
            ")"
        ),
        text,
    ) {
        let (a, b) = (digit(cap(&found, 1))?, digit(cap(&found, 4))?);
        let adjacent = matches!(
            cap(&found, 2),
            "immediately" | "directly" | "right" | "just"
        );
        let first = matches!(cap(&found, 3), "before" | "to the left of" | "ahead of");
        let cond = if first {
            Cond::Before(a, b, adjacent)
        } else {
            Cond::Before(b, a, adjacent)
        };
        return (a != b).then_some((vec![cond], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            of!(),
            r" digits (?:are|appear|run|go|read) in (strictly )?",
            r"(increasing|ascending|rising|decreasing|descending|falling) order",
            r"(?: from left to right)?"
        ),
        text,
    ) {
        return Some((vec![ordered(cap(&found, 2), cap(&found, 1))], rest));
    }
    None
}
